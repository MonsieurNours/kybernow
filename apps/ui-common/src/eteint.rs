//! Le bloc éteint de KyberNow Link OS, et son trait qui avance : l'image du démarrage (Plymouth), du premier réglage et de
//! l'essai d'une version. Une seule fonction la dessine, pour que rien ne bouge quand l'app prend la suite du système.

use crate::images::brand;
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};

/// Ce que le bloc demande autour de lui pour sa lueur, en parts de son côté.
pub const AROUND: f32 = 0.1;

/// La moitié de plâtre, en parts du côté (`SIL_G` des maquettes).
const PLASTER: [(f32, f32); 24] = [(0.010, 0.915), (0.010, 0.110), (0.011, 0.101), (0.015, 0.086), (0.020, 0.073), (0.027, 0.059), (0.048, 0.036), (0.058, 0.029), (0.071, 0.023), (0.082, 0.019), (0.097, 0.016), (0.228, 0.014), (0.605, 0.012), (0.897, 0.012), (0.915, 0.014), (0.928, 0.016), (0.941, 0.019), (0.961, 0.026), (0.963, 0.029), (0.033, 0.966), (0.031, 0.965), (0.025, 0.956), (0.019, 0.945), (0.015, 0.934)];

/// La moitié de cristal (`SIL_D`).
const CRYSTAL: [(f32, f32); 21] = [(0.966, 0.034), (0.976, 0.053), (0.981, 0.066), (0.984, 0.076), (0.988, 0.090), (0.990, 0.143), (0.991, 0.750), (0.991, 0.897), (0.990, 0.911), (0.988, 0.925), (0.980, 0.942), (0.974, 0.952), (0.956, 0.971), (0.938, 0.981), (0.928, 0.983), (0.877, 0.984), (0.269, 0.983), (0.088, 0.981), (0.053, 0.977), (0.042, 0.973), (0.038, 0.970)];

fn outline(l: &[(f32, f32)], side: f32, pad: f32, k: f32) -> Option<tiny_skia::Path> {
    let mut b = tiny_skia::PathBuilder::new();
    for (i, (x, y)) in l.iter().enumerate() {
        let at = |v: f32| pad + (0.5 + (v - 0.5) * k) * side;
        if i == 0 { b.move_to(at(*x), at(*y)) } else { b.line_to(at(*x), at(*y)) }
    }
    b.close();
    b.finish()
}

/// L'épaisseur du bloc, derrière ses deux faces : elle ne se voit qu'à la coupe.
fn sides(o: &mut Pixmap, side: f32, pad: f32, grey: [[u8; 3]; 2], glass: [u8; 3]) {
    use tiny_skia::{Color, FillRule, GradientStop, LinearGradient, Paint, Point, Shader, SpreadMode};
    let c = |[r, g, b]: [u8; 3]| Color::from_rgba8(r, g, b, 255);
    for i in (1..=6).rev() {
        let k = 3.4 / (3.4 + 0.026 * i as f32);
        let front = LinearGradient::new(Point::from_xy(0.0, pad), Point::from_xy(0.0, pad + side), vec![GradientStop::new(0.0, c(grey[0])), GradientStop::new(1.0, c(grey[1]))], SpreadMode::Pad, Transform::identity());
        for (l, shader) in [(&PLASTER[..], front.unwrap_or(Shader::SolidColor(Color::BLACK))), (&CRYSTAL[..], Shader::SolidColor(c(glass)))] {
            if let Some(p) = outline(l, side, pad, k) { o.fill_path(&p, &Paint { shader, anti_alias: true, ..Paint::default() }, FillRule::Winding, Transform::identity(), None) }
        }
    }
}

/// Le fond ne passe pas entre les deux faces, dont les bords adoucis se touchent sans se couvrir.
fn seam(o: &mut Pixmap, side: f32, pad: f32, [r, g, b]: [u8; 3]) {
    let at = |v: f32| pad + v * side;
    let mut l = tiny_skia::PathBuilder::new();
    // Au milieu des deux bords de la coupe.
    l.move_to(at(0.9605), at(0.0355));
    l.line_to(at(0.0395), at(0.964));
    let Some(l) = l.finish() else { return };
    let paint = tiny_skia::Paint { shader: tiny_skia::Shader::SolidColor(tiny_skia::Color::from_rgba8(r, g, b, 255)), anti_alias: true, ..Default::default() };
    o.stroke_path(&l, &paint, &tiny_skia::Stroke { width: side * 0.0062 + 1.2, ..Default::default() }, Transform::identity(), None);
}

/// L'intégrale de la courbe en cloche, de −∞ à `x` écarts.
fn bell(x: f32) -> f32 {
    let t = 1.0 / (1.0 + 0.231_641_9 * x.abs());
    let d = 0.398_942_3 * (-x * x / 2.0).exp();
    let p = d * t * (0.319_381_53 + t * (-0.356_563_78 + t * (1.781_477_9 + t * (-1.821_256 + t * 1.330_274_4))));
    if x > 0.0 { 1.0 - p } else { p }
}

/// Ce que couvre un trait flou : de `a` à `b`, flouté de `s`.
fn cover(x: f32, a: f32, b: f32, s: f32) -> f32 {
    if s <= 0.0 { ((x + 0.5).min(b) - (x - 0.5).max(a)).max(0.0) } else { bell((b - x) / s) - bell((a - x) / s) }
}

/// Le bloc de côté `side`, en pixels, sur fond transparent, au milieu d'une image plus grande de [`AROUND`] de chaque bord.
/// `beam` : de 0 à 1, ce que le trait a déjà parcouru.
pub fn picture(side: f32, beam: f32) -> Option<Pixmap> {
    draw(side, Some(beam), true)
}

/// Le même sans aucun trait : l'image du système, avant que l'app ne s'allume. `dark` : le thème.
pub fn off(side: f32, dark: bool) -> Option<Pixmap> {
    draw(side, None, dark)
}

fn draw(side: f32, beam: Option<f32>, dark: bool) -> Option<Pixmap> {
    let pad = (side * AROUND).ceil();
    let size = (side + 2.0 * pad).ceil() as u32;
    let mut o = Pixmap::new(size, size)?;
    let lay = |o: &mut Pixmap, name: &str, light: f32| -> Option<()> {
        let mut p = brand(name)?;
        for c in p.pixels_mut() {
            let v = |x: u8| (x as f32 * light) as u8;
            *c = tiny_skia::PremultipliedColorU8::from_rgba(v(c.red()), v(c.green()), v(c.blue()), c.alpha())?;
        }
        // Divisée par deux tant qu'elle est bien trop grande : rien ne scintille.
        while p.width() as f32 >= side * 2.0 {
            let mut h = Pixmap::new(p.width() / 2, p.height() / 2)?;
            h.draw_pixmap(0, 0, p.as_ref(), &PixmapPaint { quality: FilterQuality::Bilinear, ..PixmapPaint::default() }, Transform::from_scale(0.5, 0.5), None);
            p = h;
        }
        let k = side / p.width() as f32;
        o.draw_pixmap(0, 0, p.as_ref(), &PixmapPaint { quality: FilterQuality::Bicubic, ..PixmapPaint::default() }, Transform::from_scale(k, k).post_translate(pad, pad), None);
        Some(())
    };
    let (grey, glass) = match (beam.is_some(), dark) {
        (true, _) => ([[174, 180, 187], [111, 118, 126]], [42, 26, 114]),
        (false, true) => ([[51, 55, 60]; 2], [11, 10, 18]),
        (false, false) => ([[163, 173, 179]; 2], [60, 59, 72]),
    };
    sides(&mut o, side, pad, grey, glass);
    // Sur fond sombre, la coupe reste noire, comme dans les maquettes.
    if beam.is_none() && !dark { seam(&mut o, side, pad, grey[0]) }
    lay(&mut o, if dark { "g-nuit" } else { "g-jour" }, if dark { 0.42 } else { 0.8 })?;
    if let Some(b) = beam { glow(&mut o, side, pad, b) }
    lay(&mut o, if dark { "d-eteint-nuit" } else { "d-eteint-jour" }, 1.0)?;
    if let Some(b) = beam { line(&mut o, side, pad, b) }
    Some(o)
}

/// La lueur du trait sur le plâtre.
fn glow(o: &mut Pixmap, side: f32, pad: f32, beam: f32) {
    if beam <= 0.0 { return }
    let Some(path) = outline(&PLASTER, side, pad, 1.0) else { return };
    let c = |r, g, b, a: f32| tiny_skia::Color::from_rgba8(r, g, b, (a * beam * 0.5 * 255.0) as u8);
    let stop = |at, c| tiny_skia::GradientStop::new(at, c);
    let Some(shader) = tiny_skia::LinearGradient::new(
        tiny_skia::Point::from_xy(pad, pad),
        tiny_skia::Point::from_xy(pad + side, pad + side),
        vec![stop(0.35, c(128, 92, 255, 0.0)), stop(0.42, c(128, 92, 255, 0.13)), stop(0.486, c(140, 100, 255, 0.5)), stop(0.5, c(196, 172, 255, 0.86))],
        tiny_skia::SpreadMode::Pad,
        Transform::identity(),
    ) else { return };
    o.fill_path(&path, &tiny_skia::Paint { shader, anti_alias: true, ..tiny_skia::Paint::default() }, tiny_skia::FillRule::Winding, Transform::identity(), None);
}

/// Le trait au repos, à peine visible, et la partie parcourue avec ses halos.
fn line(o: &mut Pixmap, side: f32, pad: f32, beam: f32) {
    let (x0, y0, long) = (pad + side * 0.0365, pad + side * 0.9677, side * 1.3096);
    let (sin, cos) = (-45.26f32).to_radians().sin_cos();
    let (rest, lit) = ((side * 0.0042).max(1.4), (side * 0.0095).max(2.0));
    // Épaisseur, longueur, flou, couleur, opacité : du dessous au-dessus.
    let mut l: Vec<(f32, f32, f32, [f32; 3], f32)> = vec![(rest, long, side * 0.003, [154.0, 140.0, 255.0], 0.12), (rest, long, 0.0, [244.0, 241.0, 255.0], 0.12)];
    if beam > 0.0 {
        let n = long * beam;
        l.extend([(lit, n, side * 0.03, [109.0, 91.0, 255.0], 1.0), (lit, n, side * 0.011, [154.0, 140.0, 255.0], 1.0), (lit, n, side * 0.004, [244.0, 241.0, 255.0], 1.0), (lit, n, 0.0, [249.0, 247.0, 255.0], 1.0)]);
    }
    let reach = lit / 2.0 + side * 0.09;
    let w = o.width() as usize;
    for (i, p) in o.pixels_mut().iter_mut().enumerate() {
        let (x, y) = ((i % w) as f32 + 0.5 - x0, (i / w) as f32 + 0.5 - y0);
        let (u, v) = (x * cos + y * sin, y * cos - x * sin - side * 0.0008);
        if v.abs() > reach { continue }
        let mut c = [p.red() as f32, p.green() as f32, p.blue() as f32, p.alpha() as f32];
        for (t, n, s, color, a) in &l {
            // Le trait parcouru est le trait entier, comprimé dans sa longueur : son halo se resserre avec lui.
            let s = if *t == lit { s * beam.sqrt() } else { *s };
            let k = (cover(v, -t / 2.0, t / 2.0, s) * cover(u, 0.0, *n, s)).clamp(0.0, 1.0) * a;
            for j in 0..3 { c[j] = c[j] * (1.0 - k) + color[j] * k }
            c[3] = c[3] * (1.0 - k) + 255.0 * k;
        }
        let q = |v: f32| (v + 0.5) as u8;
        let a = q(c[3]);
        *p = tiny_skia::PremultipliedColorU8::from_rgba(q(c[0]).min(a), q(c[1]).min(a), q(c[2]).min(a), a).unwrap();
    }
}

/// L'image du démarrage, plein écran : le bloc éteint à la place qu'il a dans l'accueil, sur le fond de l'app. Celle de
/// Plymouth et celle du lanceur de la LG en sont tirées.
///
/// `os` : KyberNow Link OS, dont le bloc attend un peu plus petit, comme pendant tout le premier réglage.
pub fn boot(w: u32, h: u32, os: bool) -> Option<Pixmap> {
    let mut o = Pixmap::new(w, h)?;
    o.fill(tiny_skia::Color::from_rgba8(5, 7, 10, 255));
    let k = (w as f32 / 1920.0).min(h as f32 / 1080.0);
    let (y, side) = if os { (326.0, 440.0 * k) } else { (322.0, 457.6 * k) };
    let pad = (side * AROUND).ceil();
    let at = |v: f32, whole: u32, whole0: f32| ((whole as f32 - whole0 * k) / 2.0 + v * k - side / 2.0 - pad).round() as i32;
    o.draw_pixmap(at(384.0, w, 1920.0), at(y, h, 1080.0), if os { picture(side, 0.0)? } else { off(side, true)? }.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    Some(o)
}

#[cfg(test)]
mod tests {
    /// Entre le plâtre et le cristal, rien ne laisse voir ce qui est derrière.
    #[test]
    fn la_coupe_ne_laisse_rien_passer() {
        for (side, dark) in [(288.0, false), (457.6, false), (613.0, false)] {
            let p = super::off(side, dark).unwrap();
            let pad = (side * super::AROUND).ceil();
            for n in 10..90 {
                let v = n as f32 / 100.0;
                let (y, x0) = ((pad + v * side) as u32, pad + (0.9966 + (v - 0.1) * 0.008 - v) * side);
                for x in (x0 - 6.0) as u32..(x0 + 6.0) as u32 { assert!(p.pixel(x, y).unwrap().alpha() > 235, "{side} {dark} : {x}, {y}") }
            }
        }
    }

    /// Le trait allumé avance ; rien ne déborde du cadre donné.
    #[test]
    fn le_trait_avance() {
        let light = |b: f32| super::picture(220.0, b).unwrap().pixels().iter().map(|p| p.red() as u64).sum::<u64>();
        let (none, half, whole) = (light(0.0), light(0.5), light(1.0));
        assert!(none < half && half < whole);
        let p = super::boot(960, 540, true).unwrap();
        assert_eq!((p.pixel(0, 0).unwrap().red(), p.pixel(959, 539).unwrap().blue()), (5, 10));
    }
}
