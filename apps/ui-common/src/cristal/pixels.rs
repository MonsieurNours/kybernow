//! Le travail pixel par pixel : poser, teinter, étirer, flouter. Chaque boucle est écrite pour que le compilateur en traite
//! plusieurs à la fois (NEON sur un Raspberry Pi et une télé) ; rien ici ne sait ce qu'il dessine.

use super::peint::Frame;
use super::style::Filter;
use tiny_skia::{Mask, Pixmap, PixmapPaint, Transform};

/// Une image de moitié.
pub fn half(q: &Pixmap) -> Option<Pixmap> {
    let (nw, nh, sw) = ((q.width() as usize / 2).max(1), (q.height() as usize / 2).max(1), q.width() as usize * 4);
    let mut n = Pixmap::new(nw as u32, nh as u32)?;
    if q.width() % 2 == 0 && q.height() % 2 == 0 {
        // Le cas courant : la moyenne de quatre pixels.
        let mut sum = vec![0u16; sw];
        for (y, row) in n.data_mut().chunks_exact_mut(nw * 4).enumerate() {
            let (a, b) = q.data()[2 * y * sw..][..2 * sw].split_at(sw);
            sum.iter_mut().zip(a.iter().zip(b)).for_each(|(s, (a, b))| *s = *a as u16 + *b as u16);
            for (d, s) in row.chunks_exact_mut(4).zip(sum.chunks_exact(8)) { for c in 0..4 { d[c] = ((s[c] + s[c + 4] + 2) >> 2) as u8 } }
        }
        return Some(n);
    }
    // Une dimension impaire se lit trois par trois (1, 2, 1), comme le fait Skia : aucune rangée n'est perdue.
    let taps = |len: u32, i: usize| if len == 1 { [(0, 4u32), (0, 0), (0, 0)] } else if len % 2 == 1 { [(2 * i, 1), (2 * i + 1, 2), (2 * i + 2, 1)] } else { [(2 * i, 2), (2 * i + 1, 2), (2 * i, 0)] };
    for (y, row) in n.data_mut().chunks_exact_mut(nw * 4).enumerate() {
        let lines = taps(q.height(), y).map(|(l, k)| (&q.data()[l * sw..][..sw], k));
        for (x, d) in row.chunks_exact_mut(4).enumerate() {
            let cols = taps(q.width(), x);
            for c in 0..4 {
                let v: u32 = lines.iter().map(|(r, ky)| ky * cols.iter().map(|(x, kx)| r[x * 4 + c] as u32 * kx).sum::<u32>()).sum();
                d[c] = ((v + 8) >> 4) as u8;
            }
        }
    }
    Some(n)
}

/// Une image posée par une matrice, interpolée.
pub fn stretch(q: &Pixmap, m: Transform, f: Frame) -> Option<Pixmap> {
    let (sw, sh) = (q.width() as usize, q.height() as usize);
    let i = m.invert()?;
    let mut o = Pixmap::new(f.w() as u32, f.h() as u32)?;
    let tap = |v: f32, s: usize| { let c = (v - 0.5).clamp(0.0, (s - 1) as f32); let a = c as usize; (a, (a + 1).min(s - 1), ((c - a as f32) * 256.0) as u32) };
    let row = |y: usize| &q.data()[y * sw * 4..][..sw * 4];
    let line = f.w() as usize * 4;
    if i.kx == 0.0 && i.ky == 0.0 {
        // Droite : chaque rangée de l'image se resserre en largeur une fois, puis deux se mêlent.
        let cols: Vec<(u32, u32, u16)> = (0..f.w()).map(|x| { let (a, b, k) = tap((f.x0 + x) as f32 * i.sx + 0.5 * i.sx + i.tx, sw); (a as u32 * 4, b as u32 * 4, k as u16) }).collect();
        // Tant que l'on avance d'un pixel à la fois, des suites entières se lisent d'un trait.
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for (x, c) in cols.iter().enumerate() {
            let on = x > 0 && c.0 == cols[x - 1].0 + 4 && c.1 == c.0 + 4;
            match runs.last_mut() { Some(r) if on && cols[r.0].1 == cols[r.0].0 + 4 => r.1 = x + 1, _ => runs.push((x, x + 1)) }
        }
        let long = runs.len() * 6 < cols.len();
        let part: Vec<u16> = if long { cols.iter().flat_map(|c| [c.2; 4]).collect() } else { Vec::new() };
        let across = |y: usize, o: &mut [u16]| {
            let r = row(y);
            if long {
                for &(x, end) in &runs {
                    let n = (end - x) * 4;
                    let (a, b) = (&r[cols[x].0 as usize..][..n], &r[cols[x].1 as usize..][..n]);
                    for (((d, a), b), k) in o[x * 4..][..n].iter_mut().zip(a).zip(b).zip(&part[x * 4..][..n]) { *d = *a as u16 * (256 - k) + *b as u16 * k }
                }
                return;
            }
            for (d, &(a, b, k)) in o.chunks_exact_mut(4).zip(&cols) {
                let (p, q): (&[u8; 4], &[u8; 4]) = (r[a as usize..][..4].try_into().unwrap(), r[b as usize..][..4].try_into().unwrap());
                for c in 0..4 { d[c] = p[c] as u16 * (256 - k) + q[c] as u16 * k }
            }
        };
        let mut held = [(usize::MAX, vec![0u16; line]), (usize::MAX, vec![0u16; line])];
        for (y, d) in o.data_mut().chunks_exact_mut(line).enumerate() {
            let (y0, y1, fy) = tap((f.y0 + y as i32) as f32 * i.sy + 0.5 * i.sy + i.ty, sh);
            if held[0].0 != y0 {
                held.swap(0, 1);
                if held[0].0 != y0 { across(y0, &mut held[0].1); held[0].0 = y0 }
            }
            if held[1].0 != y1 && y1 != y0 { across(y1, &mut held[1].1); held[1].0 = y1 }
            let (a, b) = (&held[0].1, if y1 == y0 { &held[0].1 } else { &held[1].1 });
            let g = 256 - fy;
            for ((d, a), b) in d.iter_mut().zip(a).zip(b) { *d = ((*a as u32 * g + *b as u32 * fy + 32768) >> 16) as u8 }
        }
    } else {
        let mix = |d: &mut [u8], (x0, x1, fx): (usize, usize, u32), a: &[u8], b: &[u8], fy: u32| {
            for c in 0..4 {
                let m = |r: &[u8]| r[x0 * 4 + c] as u32 * (256 - fx) + r[x1 * 4 + c] as u32 * fx;
                d[c] = ((m(a) * (256 - fy) + m(b) * fy + 32768) >> 16) as u8;
            }
        };
        for (y, d) in o.data_mut().chunks_exact_mut(line).enumerate() {
            for (x, d) in d.chunks_exact_mut(4).enumerate() {
                let mut p = tiny_skia::Point::from_xy((f.x0 + x as i32) as f32 + 0.5, (f.y0 + y as i32) as f32 + 0.5);
                i.map_point(&mut p);
                let (y0, y1, fy) = tap(p.y, sh);
                mix(d, tap(p.x, sw), row(y0), row(y1), fy);
            }
        }
    }
    Some(o)
}

/// Des pixels par-dessus d'autres, à l'opacité `k` (sur 255). Écrit pour que le compilateur en traite quatre à la fois.
pub fn blend_row(d: &mut [u8], s: &[u8], k: u32) {
    if k == 0 {
        return;
    }
    const CLEAR: u128 = 0;
    const SOLID: u128 = 0xFF00_0000_FF00_0000_FF00_0000_FF00_0000;
    // Une part de 255, arrondie.
    let part = |v: u16| (v + 128 + ((v + 128) >> 8)) >> 8;
    let whole = |d: &mut [u8; 16], s: &[u8; 16]| {
        let mut o = [0u16; 16];
        for i in 0..16 { o[i] = d[i] as u16 * (255 - s[i | 3] as u16) }
        for i in 0..16 { d[i] = (s[i] as u16 + part(o[i])).min(255) as u8 }
    };
    let k = k as u16;
    let faded = |d: &mut [u8; 16], s: &[u8; 16]| {
        let mut q = [0u8; 16];
        for i in 0..16 { q[i] = part(s[i] as u16 * k) as u8 }
        whole(d, &q);
    };
    let four = |d: &mut [u8; 16], s: &[u8; 16]| {
        let v = u128::from_ne_bytes(*s);
        if v == CLEAR { return }
        if k == 255 { if v & u128::from_le(SOLID) == u128::from_le(SOLID) { *d = *s } else { whole(d, s) } } else { faded(d, s) }
    };
    let n = d.len() / 16 * 16;
    let (d, dt) = d.split_at_mut(n);
    let (s, st) = s.split_at(n);
    let (mut dw, mut sw) = (d.chunks_exact_mut(64), s.chunks_exact(64));
    for (d, s) in (&mut dw).zip(&mut sw) {
        // Vide ou plein, seize pixels d'un coup.
        let s: &[u8; 64] = s.try_into().unwrap();
        let (mut any, mut all) = (0u8, 255u8);
        for i in 0..64 { any |= s[i]; all &= s[i] | if i & 3 == 3 { 0 } else { 255 } }
        if any == 0 { continue }
        if k == 255 && all == 255 { d.copy_from_slice(s); continue }
        for (d, s) in d.chunks_exact_mut(16).zip(s.chunks_exact(16)) { four(d.try_into().unwrap(), s.try_into().unwrap()) }
    }
    for (d, s) in dw.into_remainder().chunks_exact_mut(16).zip(sw.remainder().chunks_exact(16)) { four(d.try_into().unwrap(), s.try_into().unwrap()) }
    if !dt.is_empty() {
        let (mut a, mut b) = ([0u8; 16], [0u8; 16]);
        a[..dt.len()].copy_from_slice(dt);
        b[..st.len()].copy_from_slice(st);
        four(&mut a, &b);
        dt.copy_from_slice(&a[..dt.len()]);
    }
}

/// Une couleur (déjà multipliée par son opacité) par-dessus une suite de pixels. Écrit pour que le compilateur en traite
/// seize à la fois : c'est le plus gros du travail d'un grand voile.
pub fn over(d: &mut [u8], src: [u8; 4]) {
    let inv = 255 - src[3] as u16;
    let ink: [u8; 16] = std::array::from_fn(|i| src[i % 4]);
    let four = |d: &mut [u8; 16]| {
        let mut o = [0u16; 16];
        for i in 0..16 { o[i] = d[i] as u16 * inv + 128 }
        for i in 0..16 { d[i] = ink[i].saturating_add(((o[i] + (o[i] >> 8)) >> 8) as u8) }
    };
    let n = d.len() / 16 * 16;
    let (d, tail) = d.split_at_mut(n);
    for d in d.chunks_exact_mut(16) { four(d.try_into().unwrap()) }
    if !tail.is_empty() {
        let mut t = [0u8; 16];
        t[..tail.len()].copy_from_slice(tail);
        four(&mut t);
        tail.copy_from_slice(&t[..tail.len()]);
    }
}

/// Opacité pleine quand une couverture (255) multiplie une opacité (256).
pub const FULL: u32 = 255 * 256;

/// Une teinte posée selon une couverture : `alpha` sur 256.
pub fn tint_row(d: &mut [u8], cover: &[u8], [r, g, b]: [u8; 3], alpha: u32) {
    let ink = [r as u32, g as u32, b as u32, 255];
    let four = |d: &mut [u8; 16], c: &[u8; 4]| {
        let mut a = [0u32; 16];
        for i in 0..16 { a[i] = c[i >> 2] as u32 * alpha }
        for i in 0..16 {
            // Une division par 255 × 256, sans division.
            let v = (ink[i & 3] * a[i] + d[i] as u32 * (FULL - a[i]) + FULL / 2) >> 8;
            d[i] = ((v + 1 + ((v + 1) >> 8)) >> 8) as u8;
        }
    };
    let n = d.len() / 16;
    for (d, c) in d.chunks_exact_mut(16).zip(cover.chunks_exact(4)) {
        let c: &[u8; 4] = c.try_into().unwrap();
        if *c != [0; 4] { four(d.try_into().unwrap(), c) }
    }
    let (d, c) = (&mut d[n * 16..], &cover[n * 4..]);
    if !d.is_empty() {
        let (mut t, mut k) = ([0u8; 16], [0u8; 4]);
        t[..d.len()].copy_from_slice(d);
        k[..c.len()].copy_from_slice(c);
        four(&mut t, &k);
        d.copy_from_slice(&t[..d.len()]);
    }
}

fn kernel(sigma: f32) -> Vec<f32> {
    let r = (sigma * 3.0).ceil() as i32;
    let v: Vec<f32> = (-r..=r).map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp()).collect();
    let s: f32 = v.iter().sum();
    v.into_iter().map(|x| x / s).collect()
}

/// Flou gaussien d'un plan de `ch` canaux, en deux passes. Au-delà de quatre pixels, trois moyennes glissantes le
/// remplacent : même forme, coût constant.
fn blur_plane(d: &mut [u8], w: usize, h: usize, ch: usize, sigma: f32, fast: bool) {
    if sigma < 0.05 || w == 0 || h == 0 {
        return;
    }
    if sigma >= 4.0 || fast && sigma >= 0.8 {
        let ideal = (sigma * 3.0 * (std::f32::consts::TAU).sqrt() / 4.0 + 0.5).floor() as usize;
        let boxes = if ideal % 2 == 1 { [(ideal / 2, ideal / 2); 3] } else { [(ideal / 2, ideal / 2 - 1), (ideal / 2 - 1, ideal / 2), (ideal / 2, ideal / 2)] };
        if ch == 4 { across::<4>(d, w, &boxes) } else { across::<1>(d, w, &boxes) }
        // De haut en bas, des lignes entières à la fois : la mémoire se lit dans l'ordre.
        let n = w * ch;
        let mut src = vec![0u8; d.len()];
        let mut sum = vec![0u32; n];
        for (before, after) in boxes {
            src.copy_from_slice(d);
            let mean = Mean::of(before + after + 1);
            sum.fill(0);
            for y in 0..h.min(after) { sum.iter_mut().zip(&src[y * n..][..n]).for_each(|(s, v)| *s += *v as u32) }
            let none = vec![0u8; n];
            for y in 0..h {
                let more = if y + after < h { &src[(y + after) * n..][..n] } else { &none[..] };
                let less = if y > before { &src[(y - before - 1) * n..][..n] } else { &none[..] };
                sum.iter_mut().zip(more.iter().zip(less)).for_each(|(s, (a, b))| *s = s.wrapping_add(*a as u32).wrapping_sub(*b as u32));
                mean.row(&mut d[y * n..][..n], &sum);
            }
        }
        return;
    }
    // Le noyau passe une fois par poids, sur toute la rangée : les sommes restent dans le même ordre.
    let k = kernel(sigma);
    let r = k.len() / 2;
    let n = w * ch;
    let (mut line, mut sum) = (vec![0f32; n], vec![0f32; n]);
    for row in d.chunks_exact_mut(n) {
        if row.iter().all(|v| *v == 0) { continue }
        line.iter_mut().zip(row.iter()).for_each(|(l, v)| *l = *v as f32);
        sum.fill(0.0);
        for (j, k) in k.iter().enumerate() {
            // Le pixel lu est `j - r` plus loin.
            let (to, from) = if j < r { ((r - j) * ch, 0) } else { (0, (j - r) * ch) };
            if to < n && from < n { sum[to..].iter_mut().zip(&line[from..]).for_each(|(s, l)| *s += l * k) }
        }
        row.iter_mut().zip(&sum).for_each(|(d, s)| *d = (s + 0.5) as u8);
    }
    let src = d.to_vec();
    for (y, row) in d.chunks_exact_mut(n).enumerate() {
        sum.fill(0.0);
        for (j, k) in k.iter().enumerate() {
            let p = y + j;
            if p >= r && p - r < h { sum.iter_mut().zip(&src[(p - r) * n..][..n]).for_each(|(s, v)| *s += *v as f32 * k) }
        }
        row.iter_mut().zip(&sum).for_each(|(d, s)| *d = (s + 0.5) as u8);
    }
}

/// Les moyennes glissantes de chaque rangée, ses canaux ensemble : des sommes depuis le début de la rangée, dont la
/// différence donne chaque moyenne, plusieurs à la fois.
fn across<const C: usize>(d: &mut [u8], w: usize, boxes: &[(usize, usize); 3]) {
    let mut sums = vec![0u32; (w + 1) * C];
    let mut diff: Vec<u32> = Vec::with_capacity(w * C);
    for row in d.chunks_exact_mut(w * C) {
        // Une rangée vide le reste.
        if row.iter().all(|v| *v == 0) { continue }
        for &(before, after) in boxes {
            let mut sum = [0u32; C];
            for (s, v) in sums[C..].chunks_exact_mut(C).zip(row.chunks_exact(C)) {
                for c in 0..C { sum[c] += v[c] as u32; s[c] = sum[c] }
            }
            let mean = Mean::of(before + after + 1);
            // Les bords s'arrêtent à la rangée ; entre eux, tout se lit d'un trait.
            let (a, b) = (before.min(w), w.saturating_sub(after).max(before.min(w)));
            for i in (0..a).chain(b..w) {
                for c in 0..C { row[i * C + c] = mean.one(sums[(i + after + 1).min(w) * C + c] - sums[i.saturating_sub(before) * C + c]) }
            }
            let n = (b - a) * C;
            let (hi, lo) = (&sums[((a + after + 1).min(w)) * C..], &sums[(a - before.min(a)) * C..]);
            diff.clear();
            diff.extend(hi.iter().zip(lo).take(n).map(|(h, l)| h.wrapping_sub(*l)));
            mean.row(&mut row[a * C..][..n], &diff);
        }
    }
}

/// Diviser une somme de `size` octets par leur nombre, en arrondissant, sans division.
struct Mean {
    size: u32,
    by: u32,
    shift: u32,
}

impl Mean {
    fn of(size: usize) -> Mean {
        let size = size as u32;
        // Exact jusqu'à 128 valeurs : le produit tient alors dans 32 bits.
        let shift = 8 + 2 * (32 - (size - 1).leading_zeros());
        Mean { size, by: if size <= 128 { (1u64 << shift).div_ceil(size as u64) as u32 } else { 0 }, shift }
    }
    fn one(&self, sum: u32) -> u8 {
        ((sum + self.size / 2) / self.size) as u8
    }
    fn row(&self, d: &mut [u8], sums: &[u32]) {
        let (half, by, shift) = (self.size / 2, self.by, self.shift);
        if by == 0 { return d.iter_mut().zip(sums).for_each(|(d, s)| *d = self.one(*s)) }
        let n = d.len() / 16 * 16;
        for (d, s) in d.chunks_exact_mut(16).zip(sums.chunks_exact(16)) {
            let (d, s): (&mut [u8; 16], &[u32; 16]) = (d.try_into().unwrap(), s.try_into().unwrap());
            for i in 0..16 { d[i] = (s[i].wrapping_add(half).wrapping_mul(by) >> shift) as u8 }
        }
        d[n..].iter_mut().zip(&sums[n..]).for_each(|(d, s)| *d = self.one(*s));
    }
}

pub fn blur_mask(m: &mut Mask, sigma: f32) {
    let (w, h) = (m.width() as usize, m.height() as usize);
    blur_plane(m.data_mut(), w, h, 1, sigma, false);
}
pub fn blur_pix(p: &mut Pixmap, sigma: f32) {
    let (w, h) = (p.width() as usize, p.height() as usize);
    blur_plane(p.data_mut(), w, h, 4, sigma, false);
}
/// Un flou à peu près : les moyennes glissantes dès le premier pixel (une image d'un mouvement).
pub fn blur_fast(p: &mut Pixmap, sigma: f32) {
    let (w, h) = (p.width() as usize, p.height() as usize);
    blur_plane(p.data_mut(), w, h, 4, sigma, true);
}

/// Flou d'un fond : les bords se prolongent, au lieu de s'éteindre.
pub fn blur_edges(p: &mut Pixmap, sigma: f32) {
    let pad = (sigma * 3.0).ceil() as usize;
    let (w, h) = (p.width() as usize, p.height() as usize);
    let Some(mut o) = Pixmap::new((w + 2 * pad) as u32, (h + 2 * pad) as u32) else { return };
    let ow = w + 2 * pad;
    for (y, row) in o.data_mut().chunks_exact_mut(ow * 4).enumerate() {
        let src = &p.data()[y.saturating_sub(pad).min(h - 1) * w * 4..][..w * 4];
        for (x, d) in row.chunks_exact_mut(4).enumerate() {
            d.copy_from_slice(&src[x.saturating_sub(pad).min(w - 1) * 4..][..4]);
        }
    }
    blur_pix(&mut o, sigma);
    for (y, row) in p.data_mut().chunks_exact_mut(w * 4).enumerate() {
        row.copy_from_slice(&o.data()[((y + pad) * ow + pad) * 4..][..w * 4]);
    }
}

pub fn filter(p: &mut Pixmap, f: &Filter) {
    let mut each = |g: &dyn Fn([f32; 3]) -> [f32; 3]| {
        for q in p.data_mut().chunks_exact_mut(4).filter(|q| q[3] > 0) {
            let a = q[3] as f32;
            let c = g([q[0] as f32 / a, q[1] as f32 / a, q[2] as f32 / a]);
            (0..3).for_each(|i| q[i] = (c[i].clamp(0.0, 1.0) * a + 0.5) as u8);
        }
    };
    match f {
        Filter::Blur(b) => blur_pix(p, *b),
        Filter::Brightness(k) => each(&|c| c.map(|v| v * k)),
        Filter::Contrast(k) => each(&|c| c.map(|v| (v - 0.5) * k + 0.5)),
        Filter::Grayscale(k) => { let s = 1.0 - k.min(1.0); each(&|[r, g, b]| [(0.2126 + 0.7874 * s) * r + (0.7152 - 0.7152 * s) * g + (0.0722 - 0.0722 * s) * b, (0.2126 - 0.2126 * s) * r + (0.7152 + 0.2848 * s) * g + (0.0722 - 0.0722 * s) * b, (0.2126 - 0.2126 * s) * r + (0.7152 - 0.7152 * s) * g + (0.0722 + 0.9278 * s) * b]) }
        Filter::Saturate(s) => each(&|[r, g, b]| [(0.213 + 0.787 * s) * r + (0.715 - 0.715 * s) * g + (0.072 - 0.072 * s) * b, (0.213 - 0.213 * s) * r + (0.715 + 0.285 * s) * g + (0.072 - 0.072 * s) * b, (0.213 - 0.213 * s) * r + (0.715 - 0.715 * s) * g + (0.072 + 0.928 * s) * b]),
        Filter::Hue(d) => { let (s, c) = d.to_radians().sin_cos(); each(&|[r, g, b]| [(0.213 + c * 0.787 - s * 0.213) * r + (0.715 - c * 0.715 - s * 0.715) * g + (0.072 - c * 0.072 + s * 0.928) * b, (0.213 - c * 0.213 + s * 0.143) * r + (0.715 + c * 0.285 + s * 0.140) * g + (0.072 - c * 0.072 - s * 0.283) * b, (0.213 - c * 0.213 - s * 0.787) * r + (0.715 - c * 0.715 + s * 0.715) * g + (0.072 + c * 0.928 + s * 0.072) * b]) }
        Filter::Opacity(k) => p.data_mut().iter_mut().for_each(|v| *v = (*v as f32 * k + 0.5) as u8),
        Filter::Drop(s) => {
            let Some(mut o) = Pixmap::new(p.width(), p.height()) else { return };
            // Ici le flou est l'écart type lui-même, contrairement à celui d'une ombre de boîte.
            let [r, g, b, a] = s.color.bytes();
            for (d, q) in o.data_mut().chunks_exact_mut(4).zip(p.data().chunks_exact(4)) {
                let v = q[3] as u32 * a as u32 / 255;
                d.copy_from_slice(&[(r as u32 * v / 255) as u8, (g as u32 * v / 255) as u8, (b as u32 * v / 255) as u8, v as u8]);
            }
            blur_pix(&mut o, s.blur);
            let Some(mut n) = Pixmap::new(p.width(), p.height()) else { return };
            let q = PixmapPaint::default();
            n.draw_pixmap(s.x.round() as i32, s.y.round() as i32, o.as_ref(), &q, Transform::identity(), None);
            n.draw_pixmap(0, 0, p.as_ref(), &q, Transform::identity(), None);
            *p = n;
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    /// Les boucles qui en traitent plusieurs à la fois, contre leur définition, un pixel à la fois.
    #[test]
    fn les_boucles_rapides_ne_changent_rien() {
        let mut seed = 7u32;
        let mut any = move || { seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (seed >> 24) as u8 };
        for w in [1usize, 3, 5, 16, 17, 37, 64, 90, 131] {
            // Prémultiplié, avec des suites vides et pleines.
            let src: Vec<u8> = (0..w).flat_map(|i| { let a = match i / 20 % 3 { 0 => 0, 1 => 255, _ => any() }; let m = |v: u8| (v as u32 * a as u32 / 255) as u8; [m(any()), m(any()), m(any()), a] }).collect();
            let dst: Vec<u8> = (0..w * 4).map(|_| any()).collect();
            let part = |v: u32| (v + 128 + ((v + 128) >> 8)) >> 8;
            for k in [0u32, 1, 90, 254, 255] {
                let mut d = dst.clone();
                blend_row(&mut d, &src, k);
                for i in 0..w * 4 {
                    let q = |v: u8| if k == 255 { v as u32 } else { part(v as u32 * k) };
                    let want = if k == 0 { dst[i] as u32 } else { (q(src[i]) + part(dst[i] as u32 * (255 - q(src[i | 3])))).min(255) };
                    assert_eq!(d[i] as u32, want, "pose, {w} pixels, {k}");
                }
            }
            let cover: Vec<u8> = (0..w).map(|_| any()).collect();
            for alpha in [0u32, 77, 256] {
                let mut d = dst.clone();
                tint_row(&mut d, &cover, [200, 100, 3], alpha);
                for i in 0..w * 4 {
                    let a = cover[i / 4] as u32 * alpha;
                    assert_eq!(d[i] as u32, ([200, 100, 3, 255][i & 3] * a + dst[i] as u32 * (FULL - a) + FULL / 2) / FULL, "teinte");
                }
            }
            for &(before, after) in &[(0usize, 0usize), (3, 3), (9, 8), (40, 40), (70, 69)] {
                let mut d = dst.clone();
                across::<4>(&mut d, w, &[(before, after), (0, 0), (0, 0)]);
                let size = (before + after + 1) as u32;
                for i in 0..w * 4 {
                    let sum: u32 = (0..w).filter(|x| x + before >= i / 4 && *x <= i / 4 + after).map(|x| dst[x * 4 + i % 4] as u32).sum();
                    assert_eq!(d[i] as u32, (sum + size / 2) / size, "moyenne, {w} pixels, {before} {after}");
                }
            }
        }
        for size in 1..=300usize {
            let m = Mean::of(size);
            let l: Vec<u32> = (0..64).map(|i| i * 255 * size as u32 / 63).chain((0..64).map(|i| i * size as u32 + size as u32 / 2)).collect();
            let mut o = vec![0u8; l.len()];
            m.row(&mut o, &l);
            for (o, s) in o.iter().zip(&l) { assert_eq!(*o as u32, (s + size as u32 / 2) / size as u32, "moyenne de {size}") }
        }
        // Une image paire : la moyenne de quatre pixels, comme la règle générale.
        let p = super::super::cout::cover(4, 34, 22);
        let h = half(&p).unwrap();
        for (x, y) in [(0u32, 0u32), (16, 10), (7, 3)] {
            let at = |x: u32, y: u32, c: usize| p.data()[((y * 34 + x) * 4) as usize + c] as u32;
            for c in 0..4 { assert_eq!(h.data()[((y * 17 + x) * 4) as usize + c] as u32, (at(2 * x, 2 * y, c) + at(2 * x + 1, 2 * y, c) + at(2 * x, 2 * y + 1, c) + at(2 * x + 1, 2 * y + 1, c) + 2) / 4) }
        }
    }

    /// Le temps de chaque travail, par million de pixels : `cargo test --release … -- --ignored --nocapture vitesse`.
    #[test]
    #[ignore = "mesure"]
    fn vitesse() {
        let (w, h) = (1000usize, 1000usize);
        let src: Vec<u8> = (0..w * h).flat_map(|i| { let a = (i * 7 % 256) as u8; [a / 2, a / 3, a / 5, a] }).collect();
        let solid: Vec<u8> = (0..w * h).flat_map(|i| [i as u8, 3, 9, 255]).collect();
        let cover: Vec<u8> = (0..w * h).map(|i| (i % 255) as u8).collect();
        let mut d = solid.clone();
        let mut time = |what: &str, f: &mut dyn FnMut(&mut [u8])| {
            let best = (0..9).map(|_| { let t = super::super::cout::clock(); f(&mut d); super::super::cout::clock() - t }).fold(f64::MAX, f64::min);
            println!("{what:34}{best:7.3} ms");
        };
        time("copie", &mut |d| d.copy_from_slice(&src));
        time("feuille neuve", &mut |_| { std::hint::black_box(Pixmap::new(w as u32, h as u32)); });
        time("pose, translucide", &mut |d| d.chunks_exact_mut(w * 4).zip(src.chunks_exact(w * 4)).for_each(|(d, s)| blend_row(d, s, 255)));
        time("pose, à moitié", &mut |d| d.chunks_exact_mut(w * 4).zip(src.chunks_exact(w * 4)).for_each(|(d, s)| blend_row(d, s, 128)));
        time("pose, opaque", &mut |d| d.chunks_exact_mut(w * 4).zip(solid.chunks_exact(w * 4)).for_each(|(d, s)| blend_row(d, s, 255)));
        time("voile", &mut |d| over(d, [5, 6, 7, 90]));
        time("teinte", &mut |d| d.chunks_exact_mut(w * 4).zip(cover.chunks_exact(w)).for_each(|(d, c)| tint_row(d, c, [5, 6, 7], 256)));
        let p = Pixmap::from_vec(src.clone(), tiny_skia::IntSize::from_wh(w as u32, h as u32).unwrap()).unwrap();
        let f = Frame { x0: 0, y0: 0, x1: w as i32, y1: h as i32 };
        time("étirée", &mut |_| { std::hint::black_box(stretch(&p, Transform::from_scale(1.03, 1.03), f)); });
        time("floue, 2,5", &mut |_| { let mut q = p.clone(); blur_pix(&mut q, 2.5); });
        time("floue, 14", &mut |_| { let mut q = p.clone(); blur_pix(&mut q, 14.0); });
    }
}
