//! Remplissage par aire exacte. `tiny-skia` lisse sur quatre lignes par pixel : un trait fin des pictogrammes tombait à un
//! quart de teinte près. Ici, chaque pixel reçoit la part qu'il couvre vraiment, et l'intérieur d'une forme se peint par
//! suites, sans parcourir de masque : un grand panneau ne coûte que ses bords.

use super::peint::Frame;
use tiny_skia::{Path, PathSegment, Point, Transform};

/// Un tracé en segments, dans le repère de l'écran.
pub fn flatten(p: &Path, t: Transform) -> Vec<[f32; 4]> {
    let mut o = Vec::with_capacity(p.points().len() * 4);
    let m = |q: Point| { let mut q = q; t.map_point(&mut q); (q.x, q.y) };
    let (mut at, mut start) = ((0f32, 0f32), (0f32, 0f32));
    let mut to = |at: &mut (f32, f32), b: (f32, f32)| {
        if *at != b {
            o.push([at.0, at.1, b.0, b.1]);
            *at = b;
        }
    };
    for s in p.segments() {
        match s {
            PathSegment::MoveTo(q) => {
                to(&mut at, start);
                at = m(q);
                start = at;
            }
            PathSegment::LineTo(q) => to(&mut at, m(q)),
            PathSegment::QuadTo(b, c) => {
                let (a, b, c) = (at, m(b), m(c));
                let d = (a.0 - 2.0 * b.0 + c.0).hypot(a.1 - 2.0 * b.1 + c.1);
                let n = ((d * 5.0).sqrt().ceil() as u32).clamp(1, 64);
                for i in 1..=n {
                    let t = i as f32 / n as f32;
                    let s = 1.0 - t;
                    to(&mut at, (s * s * a.0 + 2.0 * s * t * b.0 + t * t * c.0, s * s * a.1 + 2.0 * s * t * b.1 + t * t * c.1));
                }
            }
            PathSegment::CubicTo(b, c, e) => {
                let (a, b, c, e) = (at, m(b), m(c), m(e));
                let d = (a.0 - 2.0 * b.0 + c.0).hypot(a.1 - 2.0 * b.1 + c.1).max((b.0 - 2.0 * c.0 + e.0).hypot(b.1 - 2.0 * c.1 + e.1));
                let n = ((d * 15.0).sqrt().ceil() as u32).clamp(1, 96);
                for i in 1..=n {
                    let t = i as f32 / n as f32;
                    let s = 1.0 - t;
                    let f = |a: f32, b: f32, c: f32, e: f32| s * s * s * a + 3.0 * s * s * t * b + 3.0 * s * t * t * c + t * t * t * e;
                    to(&mut at, (f(a.0, b.0, c.0, e.0), f(a.1, b.1, c.1, e.1)));
                }
            }
            PathSegment::Close => to(&mut at, start),
        }
    }
    to(&mut at, start);
    o
}

/// Parcourt les pixels couverts : `emit(y, x0, x1, couverture)`, dans `clip`.
pub fn spans(lines: &[[f32; 4]], even_odd: bool, clip: &Frame, mut emit: impl FnMut(i32, i32, i32, u8)) {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for l in lines {
        x0 = x0.min(l[0]).min(l[2]);
        x1 = x1.max(l[0]).max(l[2]);
        y0 = y0.min(l[1]).min(l[3]);
        y1 = y1.max(l[1]).max(l[3]);
    }
    if lines.is_empty() || !(x0 + x1 + y0 + y1).is_finite() {
        return;
    }
    let (top, bottom) = ((y0.floor().max(clip.y0 as f32)) as i32, (y1.ceil().min(clip.y1 as f32)) as i32);
    // À gauche du cadre, un bord compte encore ; à droite, plus rien.
    let left = x0.floor().max(clip.x0 as f32 - 1.0);
    let right = x1.ceil().min(clip.x1 as f32 + 1.0);
    if top >= bottom || left >= right {
        return;
    }
    let w = (right - left) as usize;
    // Les segments, rangés par première ligne.
    let mut order: Vec<(i32, [f32; 4], f32)> = lines
        .iter()
        .filter(|l| l[1] != l[3])
        .map(|l| if l[1] < l[3] { (0, *l, 1.0) } else { (0, [l[2], l[3], l[0], l[1]], -1.0) })
        .filter(|(_, l, _)| l[3] > top as f32 && l[1] < bottom as f32)
        .map(|(_, l, d)| ((l[1].floor() as i32).max(top), l, d))
        .collect();
    order.sort_unstable_by_key(|s| s.0);
    let mut acc = vec![0f32; w + 3];
    let mut hit: Vec<u32> = Vec::new();
    let mut live: Vec<usize> = Vec::new();
    let mut next = 0;
    let wf = w as f32;
    for y in top..bottom {
        while next < order.len() && order[next].0 <= y {
            live.push(next);
            next += 1;
        }
        live.retain(|i| order[*i].1[3] > y as f32);
        hit.clear();
        let fy = y as f32;
        for &i in &live {
            let (_, l, dir) = &order[i];
            let k = (l[2] - l[0]) / (l[3] - l[1]);
            let (a, b) = (l[1].max(fy), l[3].min(fy + 1.0));
            if b <= a {
                continue;
            }
            let (xa, xb) = (l[0] + (a - l[1]) * k - left, l[0] + (b - l[1]) * k - left);
            // Hors du cadre, le bord se plaque sur son côté.
            edge(&mut acc, &mut hit, xa, xb, (b - a) * dir, wf);
        }
        if hit.is_empty() {
            continue;
        }
        hit.sort_unstable();
        hit.dedup();
        let mut sum = 0.0f32;
        let mut run = (0i32, 0i32, 0u8);
        let mut flush = |r: (i32, i32, u8)| {
            if r.2 > 0 {
                let (a, b) = ((r.0 + left as i32).max(clip.x0), (r.1 + left as i32).min(clip.x1));
                if a < b {
                    emit(y, a, b, r.2);
                }
            }
        };
        for (n, &i) in hit.iter().enumerate() {
            sum += acc[i as usize];
            acc[i as usize] = 0.0;
            let v = if even_odd { let m = sum.abs() % 2.0; if m > 1.0 { 2.0 - m } else { m } } else { sum.abs().min(1.0) };
            let c = (v * 255.0 + 0.5) as u8;
            let end = hit.get(n + 1).map_or(w as i32, |j| *j as i32);
            let i = i as i32;
            if run.2 == c && run.1 == i {
                run.1 = end;
            } else {
                flush(run);
                run = (i, end, c);
            }
        }
        flush(run);
    }
}

/// La part d'un segment dans une ligne de pixels, ajoutée au cumul.
fn edge(acc: &mut [f32], hit: &mut Vec<u32>, xa: f32, xb: f32, d: f32, w: f32) {
    let (a, b) = if xa < xb { (xa, xb) } else { (xb, xa) };
    if b <= 0.0 {
        acc[0] += d;
        hit.push(0);
        return;
    }
    if a >= w {
        return;
    }
    if a < 0.0 || b > w {
        // À cheval sur un côté : ce qui dépasse se plaque, le reste se compte normalement.
        let s = d / (b - a);
        if a < 0.0 {
            acc[0] += -a * s;
            hit.push(0);
        }
        let (c, e) = (a.max(0.0), b.min(w));
        if e > c {
            edge(acc, hit, c, e, (e - c) * s, w);
        }
        return;
    }
    let (f0, c1) = (a.floor(), b.ceil());
    let (i0, i1) = (f0 as usize, c1 as usize);
    if i1 <= i0 + 1 {
        let m = 0.5 * (a + b) - f0;
        acc[i0] += d - d * m;
        acc[i0 + 1] += d * m;
        hit.extend([i0 as u32, i0 as u32 + 1]);
        return;
    }
    let s = 1.0 / (b - a);
    let u = a - f0;
    let v0 = 0.5 * s * (1.0 - u) * (1.0 - u);
    let t = b - c1 + 1.0;
    let vm = 0.5 * s * t * t;
    acc[i0] += d * v0;
    if i1 == i0 + 2 {
        acc[i0 + 1] += d * (1.0 - v0 - vm);
    } else {
        let v1 = s * (1.5 - u);
        acc[i0 + 1] += d * (v1 - v0);
        for x in &mut acc[i0 + 2..i1 - 1] {
            *x += d * s;
        }
        acc[i1 - 1] += d * (1.0 - (v1 + (i1 - i0 - 3) as f32 * s) - vm);
    }
    acc[i1] += d * vm;
    hit.extend(i0 as u32..=i1 as u32);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cover(lines: &[[f32; 4]], eo: bool, f: Frame) -> Vec<u8> {
        let mut o = vec![0u8; (f.w() * f.h()) as usize];
        spans(lines, eo, &f, |y, a, b, c| (a..b).for_each(|x| o[((y - f.y0) * f.w() + x - f.x0) as usize] = c));
        o
    }

    #[test]
    fn un_carre_et_un_anneau() {
        let sq = |a: f32, b: f32| vec![[a, a, b, a], [b, a, b, b], [b, b, a, b], [a, b, a, a]];
        let f = Frame { x0: 0, y0: 0, x1: 4, y1: 2 };
        assert_eq!(cover(&sq(0.5, 2.5), false, f), [64, 128, 64, 0, 128, 255, 128, 0]);
        let ring: Vec<_> = sq(0.0, 4.0).into_iter().chain(sq(1.0, 3.0)).collect();
        assert_eq!(cover(&ring, true, f), [255, 255, 255, 255, 255, 0, 0, 255]);
        // Coupé par le cadre : les mêmes valeurs.
        assert_eq!(cover(&sq(-3.5, 2.5), false, f), [255, 255, 128, 0, 255, 255, 128, 0]);
        assert_eq!(cover(&sq(-3.5, 2.5), false, Frame { x0: 2, y0: 0, x1: 4, y1: 1 }), [128, 0]);
    }

    #[test]
    fn une_diagonale_coupee_ne_change_pas() {
        let t = [[-5.0, 0.0, 9.0, 6.0], [9.0, 6.0, -5.0, 6.0], [-5.0, 6.0, -5.0, 0.0]];
        let big = Frame { x0: -6, y0: 0, x1: 12, y1: 6 };
        let small = Frame { x0: 1, y0: 1, x1: 6, y1: 5 };
        let (a, b) = (cover(&t, false, big), cover(&t, false, small));
        for y in 1..5 { for x in 1..6 { assert!(a[((y) * 18 + x + 6) as usize].abs_diff(b[((y - 1) * 5 + x - 1) as usize]) <= 1); } }
    }
}
