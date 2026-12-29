//! Les deux côtés de la coupe, dans les réglages de l'image : ce que montre l'ordinateur, et ce que l'on en reçoit avec ces
//! réglages. La seconde passe par ce que ferait la vidéo : couleurs réduites, blocs de 8 points, moins de points. Une idée de
//! l'effet, jamais une mesure ; rien n'est recalculé tant que rien ne change.

use crate::cristal::{Html, Screen, Window, peint, set_picture};
use crate::vues::{CRISP, HERE, Image, PLAIN, SOFT, density};
use std::cell::RefCell;
use tiny_skia::Pixmap;

/// Ce qui décide des images dessinées.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// L'image d'exemple ; le texte à sa place.
    pub sample: String,
    pub text: bool,
    /// Taille du cadre, en points.
    pub size: (u32, u32),
    pub image: Image,
    pub screen: (u32, u32),
}

/// L'agrandissement : une image plus petite que l'écran, étirée ou rendue plus nette.
#[derive(Clone, Debug, PartialEq)]
pub struct Upscale {
    pub sample: String,
    pub size: (u32, u32),
    pub on: bool,
    pub sharpness: u32,
    pub text: bool,
    /// Le cadre de la télé, qui montre une plus grande part de l'image.
    pub tv: bool,
}

thread_local! {
    static DRAWN: RefCell<(Option<(Look, bool)>, Option<Upscale>)> = const { RefCell::new((None, None)) };
}

/// Refait les deux images de la comparaison si quelque chose a changé.
pub fn compare(l: &Look, tv: bool) {
    let key = Some((l.clone(), tv));
    if DRAWN.with_borrow(|d| d.0 == key) { return }
    let Some(s) = source(&l.sample, l.text, l.size, tv) else { return };
    let (w, h) = (l.size.0 * 2, l.size.1 * 2);
    set_picture(PLAIN, Some(cubic(&s, w, h)));
    let bpp = density(&l.image);
    let quality = (-0.03 + (bpp.max(0.006) / 0.006).log2() * 0.125).clamp(0.03, 0.98);
    let i = &l.image;
    let shrink = if i.window { 1.0 } else { ((i.width * i.height) as f32 / (l.screen.0 * l.screen.1).max(1) as f32).sqrt().min(1.0) };
    set_picture(HERE, Some(cubic(&received(&s, quality, i.colours == 1, shrink * if l.text { 1.0 } else { 0.8 }, shrink < 0.97), w, h)));
    DRAWN.with_borrow_mut(|d| d.0 = key);
}

pub fn upscale(u: &Upscale) {
    if DRAWN.with_borrow(|d| d.1.as_ref() == Some(u)) { return }
    let Some(s) = source(&u.sample, u.text, u.size, u.tv) else { return };
    let (w, h) = (u.size.0 * 2, u.size.1 * 2);
    let k = if u.text { 0.8 } else { 0.5 };
    let small = halved(&s, (s.width() as f32 * k) as u32, (s.height() as f32 * k) as u32);
    let soft = linear(&small, [0.0, 0.0, small.width() as f32, small.height() as f32], w, h);
    let mut crisp = if u.on { cubic(&small, w, h) } else { soft.clone() };
    if u.on { sharpen(&mut crisp, 0.35 + u.sharpness as f32 / 100.0 * 2.6) }
    set_picture(SOFT, Some(soft));
    set_picture(CRISP, Some(crisp));
    DRAWN.with_borrow_mut(|d| d.1 = Some(u.clone()));
}

/// Un morceau de l'image d'exemple, ou une page de texte.
fn source(sample: &str, text: bool, size: (u32, u32), tv: bool) -> Option<Pixmap> {
    if text { return page((size.0 as f32 * 0.62).round() as u32, (size.1 as f32 * 0.62).round() as u32) }
    // Sans dernière image de l'ordinateur : un paysage à nous.
    let p = peint::load_picture(sample).unwrap_or_else(landscape);
    let (iw, ih) = (p.width() as f32, p.height() as f32);
    if tv {
        let (w, h) = ((size.0 as f32 * 0.7).round() as u32, (size.1 as f32 * 0.7).round() as u32);
        let l = iw * 0.56;
        let t = l * h as f32 / w as f32;
        return Some(linear(&p, [iw * 0.17, ih - t - ih * 0.02, l, t], w, h));
    }
    let k = iw / 1920.0;
    Some(linear(&p, [330.0 * k, 470.0 * k, size.0 as f32 * 1.7 * k, size.1 as f32 * 1.7 * k], size.0, size.1))
}

/// Des crêtes au crépuscule, et de l'herbe : de grands aplats, un bord net, et des détails fins qui bougent dans un jeu.
fn landscape() -> std::rc::Rc<Pixmap> {
    use tiny_skia::{Color, FillRule, GradientStop, LinearGradient, Paint, PathBuilder, Point, Rect, SpreadMode, Stroke, Transform};
    thread_local!(static DONE: std::rc::Rc<Pixmap> = {
        let (w, h) = (1920.0f32, 1080.0f32);
        let mut p = Pixmap::new(w as u32, h as u32).unwrap();
        let c = |r: u8, g: u8, b: u8| Color::from_rgba8(r, g, b, 255);
        let paint = |c: Color| { let mut p = Paint::default(); p.set_color(c); p.anti_alias = true; p };
        let sky = [(0.0, c(22, 24, 64)), (0.45, c(92, 62, 150)), (0.75, c(238, 134, 110))].map(|(t, c)| GradientStop::new(t, c)).to_vec();
        let shader = LinearGradient::new(Point::from_xy(0.0, 0.0), Point::from_xy(0.0, h), sky, SpreadMode::Pad, Transform::identity()).unwrap();
        p.fill_rect(Rect::from_xywh(0.0, 0.0, w, h).unwrap(), &Paint { shader, ..Paint::default() }, Transform::identity(), None);
        p.fill_path(&PathBuilder::from_circle(760.0, 640.0, 70.0).unwrap(), &paint(c(255, 226, 170)), FillRule::Winding, Transform::identity(), None);
        // Toujours le même : aucun hasard.
        let mut seed = 7u32;
        let mut next = move || { seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345); (seed >> 16 & 0x7fff) as f32 / 32767.0 };
        for (y, tall, color) in [(690.0, 130.0, c(74, 58, 128)), (800.0, 120.0, c(44, 40, 92)), (900.0, 70.0, c(20, 34, 48))] {
            let mut b = PathBuilder::new();
            b.move_to(0.0, h);
            let mut x = 0.0;
            while x <= w + 40.0 { b.line_to(x, y - tall * (0.5 + 0.5 * (x / 170.0 + y).sin()) - next() * tall * 0.45); x += 14.0 + next() * 34.0 }
            b.line_to(w + 60.0, h);
            b.close();
            p.fill_path(&b.finish().unwrap(), &paint(color), FillRule::Winding, Transform::identity(), None);
        }
        for i in 0..900 {
            let (x, tall) = (i as f32 * 2.2 - 20.0 + next() * 6.0, 40.0 + next() * 110.0);
            let mut b = PathBuilder::new();
            b.move_to(x, h);
            b.quad_to(x + 4.0, h - tall * 0.6, x + next() * 30.0 - 8.0, h - tall);
            let k = next();
            p.stroke_path(&b.finish().unwrap(), &paint(c((40.0 + k * 60.0) as u8, (96.0 + k * 110.0) as u8, (70.0 + k * 40.0) as u8)), &Stroke { width: 1.6, ..Stroke::default() }, Transform::identity(), None);
        }
        std::rc::Rc::new(p)
    });
    DONE.with(Clone::clone)
}

/// Du haut du carré d'une lettre d'Archivo à sa base, et deux espaces, pour une taille de 1.
const ASCENT: f32 = 0.807;
const INDENT: f32 = 0.42;

/// Un tableur, en petites lettres de couleur : ce qui souffre le plus des couleurs réduites.
fn page(w: u32, h: u32) -> Option<Pixmap> {
    const ROWS: [(&str, &str, &str, &str); 7] = [("#ff5a5a", "Budget 2027", "#8a99a3", "v3"), ("#5cc8e8", "Montage", "#e3edf0", "12 400"), ("#ffd166", "Lumière", "#e3edf0", "3 850"), ("#ff7ad9", "Voix", "#e3edf0", "1 200"), ("#7dff9a", "Musique", "#e3edf0", "2 600"), ("#ff8a5a", "Total", "#ffffff", "20 050"), ("#9a8cff", "Reste", "#e3edf0", "4 950")];
    // Des mots de dessin : contrairement au texte d'une page, ils ne se posent pas sur un pixel entier.
    let mut words = String::new();
    let mut put = |x: f32, y: f32, color: &str, size: f32, weight: u32, s: &str| words += &format!("<text x=\"{x}\" y=\"{}\" style=\"fill:{color};font:{weight} {size}px Archivo\">{s}</text>", y + size * ASCENT);
    for (i, (a, b, c, d)) in ROWS.iter().enumerate() {
        let y = 27.0 + i as f32 * 15.5;
        put(8.0, y, a, 10.5, 600, b);
        put(w as f32 * 0.42 + INDENT * 10.5, y, c, 10.5, 600, d);
    }
    for (i, s) in ["Rouge", "Vif", "Net"].iter().enumerate() {
        put(w as f32 * 0.73, 31.0 + i as f32 * 20.0, "#ff4d6d", 14.0, 700, s);
    }
    let grounds = format!("<rect x=\"0\" y=\"0\" width=\"{w}\" height=\"{h}\" fill=\"#10151c\"></rect><rect x=\"0\" y=\"0\" width=\"{w}\" height=\"24\" fill=\"#1a212b\"></rect><rect x=\"{}\" y=\"24\" width=\"{}\" height=\"{h}\" fill=\"#7a1f3d\"></rect>", w as f32 * 0.7, w as f32 * 0.3);
    let t = format!("<svg style=\"position:absolute;left:0;top:0;width:{w}px;height:{h}px\" viewBox=\"0 0 {w} {h}\">{grounds}{words}</svg>");
    let mut win = Window::new("*{box-sizing:border-box}html,body{display:block;position:absolute;inset:0}", Screen { w: w as f32, h: h as f32, k: 1.0, reduced: true });
    win.exact = crate::cristal::Exact::Always;
    win.draw(&Html(format!("<html><body>{t}</body></html>")), 0.0);
    Some(win.surface.pix.clone())
}

/// Ce que la vidéo rend d'une image : `quality` de 0 à 1, `full` : couleurs entières (4:4:4), `shrink` : la part des points envoyés.
fn received(s: &Pixmap, quality: f32, full: bool, shrink: f32, smaller: bool) -> Pixmap {
    let (w, h) = (s.width() as usize, s.height() as usize);
    let mut p = s.clone();
    if smaller {
        let (a, b) = (((w as f32 * shrink) as u32).max(20), ((h as f32 * shrink) as u32).max(14));
        let small = linear(s, [0.0, 0.0, w as f32, h as f32], a, b);
        p = linear(&small, [0.0, 0.0, a as f32, b as f32], w as u32, h as u32);
    }
    let n = w * h;
    let (mut y, mut cb, mut cr) = (vec![0f32; n], vec![0f32; n], vec![0f32; n]);
    for (i, c) in p.data().chunks_exact(4).enumerate() {
        let (r, g, b) = (c[0] as f32, c[1] as f32, c[2] as f32);
        y[i] = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        (cb[i], cr[i]) = (b - y[i], r - y[i]);
    }
    // Les couleurs partent à une définition moindre, davantage encore quand le débit manque.
    let step = if quality < 0.2 { 6 } else if quality < 0.45 { 4 } else if full { 1 } else { 2 };
    if step > 1 {
        for c in [&mut cb, &mut cr] {
            for by in (0..h).step_by(step) {
                for bx in (0..w).step_by(step) {
                    let (ey, ex) = ((by + step).min(h), (bx + step).min(w));
                    let mut t = 0.0;
                    for v in by..ey { t += c[v * w + bx..v * w + ex].iter().sum::<f32>() }
                    t /= ((ey - by) * (ex - bx)) as f32;
                    for v in by..ey { c[v * w + bx..v * w + ex].fill(t) }
                }
            }
        }
    }
    if quality < 0.9 { blocks(&mut y, w, h, (quality * 100.0 + 0.5) as i32) }
    for (i, c) in p.data_mut().chunks_exact_mut(4).enumerate() {
        let (r, b) = (y[i] + cr[i], y[i] + cb[i]);
        let g = (y[i] - 0.2126 * r - 0.0722 * b) / 0.7152;
        (c[0], c[1], c[2]) = (byte(r), byte(g), byte(b));
    }
    p
}

fn byte(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

/// Les blocs de 8 points d'une compression : ce que chaque fréquence garde, selon la qualité (1 à 100).
fn blocks(y: &mut [f32], w: usize, h: usize, quality: i32) {
    const Q: [i32; 64] = [16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56, 14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99];
    let q = quality.clamp(1, 100);
    let scale = if q < 50 { 5000 / q } else { 200 - 2 * q };
    let table: [f32; 64] = std::array::from_fn(|i| ((Q[i] * scale + 50) / 100).clamp(1, 255) as f32);
    let cos: [[f32; 8]; 8] = std::array::from_fn(|u| std::array::from_fn(|x| ((2 * x + 1) as f32 * u as f32 * std::f32::consts::PI / 16.0).cos() * if u == 0 { 0.125f32.sqrt() } else { 0.5 }));
    for by in (0..h).step_by(8) {
        for bx in (0..w).step_by(8) {
            let at = |i: usize, j: usize| (by + j).min(h - 1) * w + (bx + i).min(w - 1);
            let b: [f32; 64] = std::array::from_fn(|k| y[at(k % 8, k / 8)].round() - 128.0);
            let mut t = [0f32; 64];
            for j in 0..8 { for u in 0..8 { t[j * 8 + u] = (0..8).map(|i| b[j * 8 + i] * cos[u][i]).sum() } }
            let mut f = [0f32; 64];
            for v in 0..8 { for u in 0..8 { let c: f32 = (0..8).map(|j| t[j * 8 + u] * cos[v][j]).sum(); f[v * 8 + u] = (c / table[v * 8 + u]).round() * table[v * 8 + u] } }
            for j in 0..8 { for u in 0..8 { t[j * 8 + u] = (0..8).map(|v| f[v * 8 + u] * cos[v][j]).sum() } }
            for j in 0..8usize.min(h - by) { for i in 0..8usize.min(w - bx) { let c: f32 = (0..8).map(|u| t[j * 8 + u] * cos[u][i]).sum(); y[(by + j) * w + bx + i] = (c + 128.0).round().clamp(0.0, 255.0) } }
        }
    }
}

/// Un morceau d'une image à une autre taille, point par point entre voisins.
fn linear(p: &Pixmap, from: [f32; 4], w: u32, h: u32) -> Pixmap {
    let mut o = Pixmap::new(w.max(1), h.max(1)).expect("image");
    let (pw, ph, d) = (p.width() as i32, p.height() as i32, p.data());
    let (kx, ky) = (from[2] / w as f32, from[3] / h as f32);
    let px = |x: i32, y: i32| ((y.clamp(0, ph - 1) * pw + x.clamp(0, pw - 1)) * 4) as usize;
    for (y, row) in o.data_mut().chunks_exact_mut(w as usize * 4).enumerate() {
        let sy = from[1] + (y as f32 + 0.5) * ky - 0.5;
        let (y0, fy) = (sy.floor(), sy - sy.floor());
        for (x, c) in row.chunks_exact_mut(4).enumerate() {
            let sx = from[0] + (x as f32 + 0.5) * kx - 0.5;
            let (x0, fx) = (sx.floor(), sx - sx.floor());
            let q = [px(x0 as i32, y0 as i32), px(x0 as i32 + 1, y0 as i32), px(x0 as i32, y0 as i32 + 1), px(x0 as i32 + 1, y0 as i32 + 1)];
            for (i, v) in c.iter_mut().enumerate() {
                let g = |k: usize| d[q[k] + i] as f32;
                *v = byte((g(0) * (1.0 - fx) + g(1) * fx) * (1.0 - fy) + (g(2) * (1.0 - fx) + g(3) * fx) * fy);
            }
        }
    }
    o
}

/// La même image en plus grand, sans marches ni flou : la courbe de Catmull-Rom, celle d'un navigateur.
fn cubic(p: &Pixmap, w: u32, h: u32) -> Pixmap {
    let (pw, ph) = (p.width() as usize, p.height() as usize);
    let weights = |n: u32, from: usize| -> Vec<([usize; 4], [f32; 4])> {
        (0..n).map(|i| {
            let s = (i as f32 + 0.5) * from as f32 / n as f32 - 0.5;
            let (b, t) = (s.floor() as i32, s - s.floor());
            let at = std::array::from_fn(|k| (b + k as i32 - 1).clamp(0, from as i32 - 1) as usize);
            (at, [-0.5 * t + t * t - 0.5 * t * t * t, 1.0 - 2.5 * t * t + 1.5 * t * t * t, 0.5 * t + 2.0 * t * t - 1.5 * t * t * t, -0.5 * t * t + 0.5 * t * t * t])
        }).collect()
    };
    let (wx, wy) = (weights(w, pw), weights(h, ph));
    // En largeur, puis en hauteur.
    let mut mid = vec![0f32; w as usize * ph * 3];
    for y in 0..ph {
        let row = &p.data()[y * pw * 4..];
        for (x, (at, k)) in wx.iter().enumerate() {
            for c in 0..3 { mid[(y * w as usize + x) * 3 + c] = (0..4).map(|i| row[at[i] * 4 + c] as f32 * k[i]).sum() }
        }
    }
    let mut o = Pixmap::new(w, h).expect("image");
    for (y, row) in o.data_mut().chunks_exact_mut(w as usize * 4).enumerate() {
        let (at, k) = &wy[y];
        for x in 0..w as usize {
            for c in 0..3 { row[x * 4 + c] = byte((0..4).map(|i| mid[(at[i] * w as usize + x) * 3 + c] * k[i]).sum()) }
            row[x * 4 + 3] = 255;
        }
    }
    o
}

/// Une image deux fois plus petite : la moyenne de ses points.
fn halved(p: &Pixmap, w: u32, h: u32) -> Pixmap {
    linear(p, [0.0, 0.0, p.width() as f32, p.height() as f32], w, h)
}

/// Accentue ce qui se détache de ses voisins, à deux distances.
fn sharpen(p: &mut Pixmap, m: f32) {
    let (w, h) = (p.width() as usize, p.height() as usize);
    let s = p.data().to_vec();
    let l = w * 4;
    let d = p.data_mut();
    for y in 3..h - 3 {
        for u in 12..l - 12 {
            if u & 3 == 3 { continue }
            let o = y * l + u;
            let near = [o - 12, o + 12, o - 3 * l, o + 3 * l, o - 4, o + 4, o - l, o + l].iter().map(|i| s[*i] as f32).sum::<f32>() / 8.0;
            d[o] = byte(s[o] as f32 + m * (s[o] as f32 - near));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stripes() -> Pixmap {
        let mut p = Pixmap::new(32, 16).unwrap();
        for (i, c) in p.data_mut().chunks_exact_mut(4).enumerate() { c.copy_from_slice(if i % 32 % 3 < 1 { &[250, 20, 20, 255] } else { &[20, 20, 60, 255] }) }
        p
    }

    #[test]
    fn moins_de_debit_abime_davantage() {
        let s = stripes();
        let far = |q: f32, full: bool| received(&s, q, full, 1.0, false).data().iter().zip(s.data()).map(|(a, b)| (*a as i32 - *b as i32).pow(2) as i64).sum::<i64>();
        assert!(far(0.95, true) < far(0.6, true));
        assert!(far(0.6, true) < far(0.1, true));
        // Le texte net garde les couleurs entières.
        assert!(far(0.95, true) < far(0.95, false));
    }

    #[test]
    fn les_tailles_et_les_bords_tiennent() {
        let s = stripes();
        let c = cubic(&s, 64, 32);
        assert_eq!((c.width(), c.height()), (64, 32));
        let flat = { let mut p = Pixmap::new(9, 9).unwrap(); p.fill(tiny_skia::Color::from_rgba8(90, 120, 30, 255)); p };
        for p in [cubic(&flat, 30, 17), linear(&flat, [0.0, 0.0, 9.0, 9.0], 4, 5), received(&flat, 0.5, false, 0.8, true)] {
            assert!(p.data().chunks(4).all(|c| c.iter().zip([90, 120, 30, 255]).all(|(a, b)| (*a as i32 - b).abs() <= 2)), "une couleur unie le reste");
        }
    }
}
