//! Les lettres : mise en forme (HarfBuzz en Rust), dessin des contours et cache. Les deux polices de la charte sont
//! variables : chaque graisse et chaque largeur des maquettes est exacte, sans fichier de plus.

use super::style::FontSpec;
use harfrust::{Buffer, Feature, Font, ShapeOptions, ShaperFont, Tag};
use ttf_parser::{Face, GlyphId, OutlineBuilder};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

const ARCHIVO: &[u8] = include_bytes!("../../../../brand/v3/fonts/Archivo-wdth-wght.ttf");
const MARTIAN: &[u8] = include_bytes!("../../../../brand/v3/fonts/MartianMono-wdth-wght.ttf");

/// Une lettre mise en forme. Les longueurs sont en cadratins : elles valent pour toutes les tailles.
#[derive(Clone, Copy, Debug)]
pub struct Glyph {
    pub id: u16,
    /// D'une police du système : la charte n'a pas ce caractère ([`fallback`]). 0 : une des nôtres.
    pub font: u8,
    /// Octet du texte où commence sa grappe.
    pub at: u32,
    pub advance: f32,
    pub x: f32,
    pub y: f32,
}

impl Glyph {
    /// La lettre et sa police, en un nombre : ce que le dessin garde.
    pub fn code(&self) -> u32 {
        (self.font as u32) << 16 | self.id as u32
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct FaceKey {
    mono: bool,
    weight: u16,
    width: u16,
    other: u8,
}

/// Les longueurs d'une mise en forme sont en 64es d'unité : une graisse intermédiaire a des chasses fractionnaires.
const FINE: i32 = 64;

struct Loaded {
    face: Face<'static>,
    shaper: ShaperFont<'static, 'static>,
    em: f32,
    ascent: f32,
    descent: f32,
    x_height: f32,
    cap: f32,
}

/// Une lettre dessinée : couverture de 0 à 255.
pub struct Bitmap {
    pub left: i32,
    pub top: i32,
    pub w: u32,
    pub h: u32,
    pub cover: Vec<u8>,
}

#[derive(PartialEq, Eq, Hash, Clone, Copy)]
struct BitmapKey {
    face: FaceKey,
    glyph: u16,
    size: u32,
    /// Quart de pixel où elle commence.
    part: u8,
    slant: i16,
}

type Shapes = HashMap<(FaceKey, bool, bool, Rc<str>), Rc<[Glyph]>>;

#[derive(Default)]
struct Store {
    faces: HashMap<FaceKey, Rc<Loaded>>,
    shapes: Shapes,
    old_shapes: Shapes,
    bitmaps: HashMap<BitmapKey, Rc<Bitmap>>,
    old_bitmaps: HashMap<BitmapKey, Rc<Bitmap>>,
}

thread_local! {
    static STORE: RefCell<Store> = RefCell::default();
}

/// Entrées gardées par génération : une génération pleine devient « l'ancienne », rien n'est vidé d'un coup.
const GENERATION: usize = 3000;

fn key(f: &FontSpec) -> FaceKey {
    let (lo, hi, a, b) = if f.mono { (100.0, 800.0, 75.0, 112.5) } else { (100.0, 900.0, 62.0, 125.0) };
    FaceKey { mono: f.mono, weight: f.weight.clamp(lo, hi).round() as u16, width: (f.width.clamp(a, b) * 10.0).round() as u16, other: 0 }
}

fn face(k: FaceKey) -> Rc<Loaded> {
    if let Some(f) = STORE.with_borrow(|s| s.faces.get(&k).cloned()) {
        return f;
    }
    let data = match k.other { 0 if k.mono => MARTIAN, 0 => ARCHIVO, n => FOUND.with_borrow(|f| f.fonts[n as usize - 1].0) };
    let axes = [("wght", k.weight as f32), ("wdth", k.width as f32 / 10.0)];
    let index = if k.other == 0 { 0 } else { FOUND.with_borrow(|f| f.fonts[k.other as usize - 1].1) };
    let mut face = Face::parse(data, index).expect("police de la charte illisible");
    for (tag, v) in axes {
        face.set_variation(ttf_parser::Tag::from_bytes(tag.as_bytes().try_into().unwrap()), v);
    }
    // Une police par graisse et largeur de la charte, gardée jusqu'à la fin : quelques dizaines en tout.
    let font: &'static Font = Box::leak(Box::new(Font::new(data, index).expect("police de la charte illisible").instance_builder().variations(axes).build()));
    let em = face.units_per_em() as f32;
    let f = Rc::new(Loaded {
        em,
        ascent: face.ascender() as f32 / em,
        descent: -face.descender() as f32 / em,
        x_height: face.x_height().unwrap_or(500) as f32 / em,
        cap: face.capital_height().unwrap_or(700) as f32 / em,
        shaper: ShaperFont::new(font).with_scale(em as i32 * FINE),
        face,
    });
    STORE.with_borrow_mut(|s| s.faces.insert(k, f.clone()));
    f
}

/// Hauteurs d'une police à cette taille, arrondies au pixel comme dans un navigateur : `(au-dessus, au-dessous)`.
pub fn metrics(f: &FontSpec) -> (f32, f32) {
    let l = face(key(f));
    let g = GRID.get();
    ((l.ascent * f.size / g).round() * g, (l.descent * f.size / g).round() * g)
}

/// Les polices du système déjà ouvertes, et celle qui a chaque caractère demandé.
#[derive(Default)]
struct Found {
    fonts: Vec<(&'static [u8], u32)>,
    chars: HashMap<char, u8>,
    /// Les fichiers pas encore ouverts, les plus complets d'abord.
    files: Option<Vec<std::path::PathBuf>>,
}

thread_local! {
    static FOUND: RefCell<Found> = RefCell::default();
}

/// Les polices du système, dans l'ordre où les essayer. Celles d'un Flatpak sont dans `/run/host`.
fn system_fonts() -> Vec<std::path::PathBuf> {
    let home = std::env::var("HOME").map(|h| format!("{h}/.local/share/fonts")).unwrap_or_default();
    let mut todo: Vec<std::path::PathBuf> = ["/usr/share/fonts", "/run/host/fonts", "/run/host/user-fonts", "/usr/local/share/fonts", home.as_str(), "/System/Library/Fonts"].iter().filter(|d| !d.is_empty()).map(Into::into).collect();
    let mut all = Vec::new();
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten().take(2000) {
            let p = e.path();
            if e.file_type().is_ok_and(|t| t.is_dir()) { todo.push(p) } else if p.extension().is_some_and(|x| ["ttf", "otf", "ttc"].iter().any(|k| x.eq_ignore_ascii_case(k))) { all.push(p) }
        }
    }
    let rank = |p: &std::path::PathBuf| {
        let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        let known = ["notosans-regular", "notosans[", "dejavusans.", "notosanscjk", "notosansarabic", "notosanssymbols", "applesymbols", "apple symbols", "sfns", "liberationsans-regular"].iter().position(|k| n.contains(k)).unwrap_or(20);
        (known, ["bold", "italic", "mono", "serif", "emoji", "condensed", "light", "thin", "black"].iter().filter(|x| n.contains(*x)).count(), n)
    };
    all.sort_by_key(rank);
    all.truncate(120);
    all
}

/// Un nom en grec, en arabe, en japonais, un signe que la charte n'a pas : la première police du système qui l'a. 0 :
/// aucune, et la case vide de la charte se voit.
fn fallback(c: char) -> u8 {
    FOUND.with_borrow_mut(|f| {
        if let Some(n) = f.chars.get(&c) {
            return *n;
        }
        let owns = |d: &[u8], i: u32| Face::parse(d, i).is_ok_and(|x| x.glyph_index(c).is_some_and(|g| x.glyph_bounding_box(g).is_some()));
        let mut n = f.fonts.iter().position(|(d, i)| owns(d, *i)).map_or(0, |i| i as u8 + 1);
        let files = f.files.get_or_insert_with(system_fonts);
        let mut i = 0;
        while n == 0 && i < files.len() && f.fonts.len() < 12 {
            if let Some(d) = std::fs::read(&files[i]).ok().filter(|d| owns(d, 0)) {
                files.remove(i);
                f.fonts.push((Box::leak(d.into_boxed_slice()), 0));
                n = f.fonts.len() as u8;
            } else {
                i += 1;
            }
        }
        f.chars.insert(c, n);
        n
    })
}

thread_local! {
    static GRID: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

/// Un écran agrandi ou réduit d'un facteur qui n'est pas entier garde la mise en page des maquettes : les hauteurs de ligne
/// s'arrondissent en points, puis se multiplient. Au pixel, quinze lignes finissaient deux pixels trop haut.
pub fn set_scale(k: f32) {
    GRID.set(if k.fract().abs() < 1e-3 { 1.0 } else { k });
}

pub fn x_height(f: &FontSpec) -> f32 {
    face(key(f)).x_height * f.size
}

pub fn cap_height(f: &FontSpec) -> f32 {
    face(key(f)).cap * f.size
}

/// Met un texte en forme. `apart` : lettres espacées, donc sans ligatures.
pub fn shape(f: &FontSpec, apart: bool, text: &str) -> Rc<[Glyph]> {
    let k = (key(f), f.tabular, apart, Rc::<str>::from(text));
    if let Some(g) = STORE.with_borrow_mut(|s| {
        s.shapes.get(&k).cloned().or_else(|| {
            let g = s.old_shapes.remove(&k)?;
            s.shapes.insert(k.clone(), g.clone());
            Some(g)
        })
    }) {
        return g;
    }
    let l = face(k.0);
    let on = |t: &[u8; 4], v: u32| Feature::new(Tag::new(t), v, ..);
    let mut features = Vec::new();
    if f.tabular {
        features.extend([on(b"tnum", 1), on(b"lnum", 1)]);
    }
    if apart {
        features.extend([on(b"liga", 0), on(b"clig", 0)]);
    }
    let em = l.em * FINE as f32;
    // L'espace fine insécable manque à la police (docs/i18n.md) : elle coupe le texte en morceaux, comme dans un
    // navigateur, et vaut une espace resserrée.
    const THIN: char = '\u{202F}';
    let mut g: Vec<Glyph> = Vec::new();
    let mut run = |from: usize, to: usize, font: u8| {
        if from == to {
            return;
        }
        let o = if font == 0 { l.clone() } else { face(FaceKey { other: font, ..k.0 }) };
        let em = o.em * FINE as f32;
        let mut b = Buffer::new();
        for (i, c) in text[from..to].char_indices() {
            b.push(c as u32, (from + i) as u32);
        }
        b.guess_segment_properties();
        if harfrust::shape(&o.shaper, &mut b, ShapeOptions::new().features(&features)).is_ok() {
            g.extend(b.glyph_infos().iter().zip(b.glyph_positions()).map(|(i, p)| Glyph { id: i.glyph_id as u16, font, at: i.cluster, advance: p.x_advance as f32 / em, x: p.x_offset as f32 / em, y: p.y_offset as f32 / em }));
        }
    };
    let (mut from, mut font) = (0, 0);
    let mut thin = Vec::new();
    for (i, c) in text.char_indices() {
        if c == THIN {
            run(from, i, font);
            (from, font) = (i + THIN.len_utf8(), 0);
            thin.push(i as u32);
            continue;
        }
        // Une espace, un accent posé à part suivent la police d'avant.
        let f = if c.is_ascii() || l.face.glyph_index(c).is_some() { if c == ' ' { font } else { 0 } } else { fallback(c) };
        if f != font {
            run(from, i, font);
            (from, font) = (i, f);
        }
    }
    run(from, text.len(), font);
    if !thin.is_empty() {
        let id = l.face.glyph_index(' ').unwrap_or_default();
        let advance = l.shaper.glyph_h_advance(harfrust::GlyphId::new(id.0 as u32)) as f32 / em * if f.mono { 1.0 } else { 0.6 };
        g.extend(thin.into_iter().map(|at| Glyph { id: id.0, font: 0, at, advance, x: 0.0, y: 0.0 }));
        g.sort_by_key(|g| g.at);
    }
    let g: Rc<[Glyph]> = g.into();
    STORE.with_borrow_mut(|s| {
        if s.shapes.len() >= GENERATION {
            s.old_shapes = std::mem::take(&mut s.shapes);
        }
        s.shapes.insert(k, g.clone());
    });
    g
}

/// Le dessin d'une lettre, commencé à `part` quarts de pixel.
pub fn bitmap(f: &FontSpec, code: u32, part: u8) -> Rc<Bitmap> {
    let glyph = code as u16;
    let k = BitmapKey { face: FaceKey { other: (code >> 16) as u8, ..key(f) }, glyph, size: f.size.to_bits(), part, slant: (f.slant * 10.0) as i16 };
    if let Some(b) = STORE.with_borrow_mut(|s| {
        s.bitmaps.get(&k).cloned().or_else(|| {
            let b = s.old_bitmaps.remove(&k)?;
            s.bitmaps.insert(k, b.clone());
            Some(b)
        })
    }) {
        return b;
    }
    let l = face(k.face);
    let mut o = Outline { k: f.size / l.em, dx: part as f32 / 4.0, lean: if f.slant == 0.0 { 0.0 } else { (f.slant.abs()).to_radians().tan() }, ..Outline::default() };
    l.face.outline_glyph(GlyphId(glyph), &mut o);
    let b = Rc::new(fill(&o.lines));
    STORE.with_borrow_mut(|s| {
        if s.bitmaps.len() >= GENERATION {
            s.old_bitmaps = std::mem::take(&mut s.bitmaps);
        }
        s.bitmaps.insert(k, b.clone());
    });
    b
}

/// Le contour d'une lettre en segments, y vers le bas, la ligne de base à zéro.
pub fn outline(f: &FontSpec, code: u32) -> Vec<[f32; 4]> {
    let (l, glyph) = (face(FaceKey { other: (code >> 16) as u8, ..key(f) }), code as u16);
    let mut o = Outline { k: f.size / l.em, lean: f.slant.abs().to_radians().tan(), ..Outline::default() };
    l.face.outline_glyph(GlyphId(glyph), &mut o);
    o.lines
}

#[derive(Default)]
struct Outline {
    k: f32,
    dx: f32,
    lean: f32,
    start: (f32, f32),
    at: (f32, f32),
    lines: Vec<[f32; 4]>,
}

impl Outline {
    fn p(&self, x: f32, y: f32) -> (f32, f32) {
        (x * self.k + y * self.k * self.lean + self.dx, -y * self.k)
    }
    fn to(&mut self, p: (f32, f32)) {
        if p != self.at {
            self.lines.push([self.at.0, self.at.1, p.0, p.1]);
            self.at = p;
        }
    }
}

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.at = self.p(x, y);
        self.start = self.at;
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.to(self.p(x, y));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (a, b, c) = (self.at, self.p(x1, y1), self.p(x, y));
        // Assez de segments pour que l'écart reste sous un vingtième de pixel.
        let d = ((a.0 - 2.0 * b.0 + c.0).powi(2) + (a.1 - 2.0 * b.1 + c.1).powi(2)).sqrt();
        let n = ((d * 5.0).sqrt().ceil() as u32).clamp(1, 24);
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let s = 1.0 - t;
            self.to((s * s * a.0 + 2.0 * s * t * b.0 + t * t * c.0, s * s * a.1 + 2.0 * s * t * b.1 + t * t * c.1));
        }
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (a, b, c, d) = (self.at, self.p(x1, y1), self.p(x2, y2), self.p(x, y));
        for i in 1..=12 {
            let t = i as f32 / 12.0;
            let s = 1.0 - t;
            let m = |a: f32, b: f32, c: f32, d: f32| s * s * s * a + 3.0 * s * s * t * b + 3.0 * s * t * t * c + t * t * t * d;
            self.to((m(a.0, b.0, c.0, d.0), m(a.1, b.1, c.1, d.1)));
        }
    }
    fn close(&mut self) {
        self.to(self.start);
    }
}

/// Remplit des contours par aire exacte (méthode de font-rs) : aucun échantillonnage, donc un lissage aussi fin que
/// celui des navigateurs.
pub fn fill(lines: &[[f32; 4]]) -> Bitmap {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for l in lines {
        x0 = x0.min(l[0]).min(l[2]);
        x1 = x1.max(l[0]).max(l[2]);
        y0 = y0.min(l[1]).min(l[3]);
        y1 = y1.max(l[1]).max(l[3]);
    }
    if lines.is_empty() || x1 - x0 > 4096.0 || y1 - y0 > 4096.0 {
        return Bitmap { left: 0, top: 0, w: 0, h: 0, cover: Vec::new() };
    }
    let (left, top) = (x0.floor(), y0.floor());
    let (w, h) = ((x1.ceil() - left) as usize + 1, (y1.ceil() - top) as usize);
    let mut a = vec![0f32; w * h + 2];
    for l in lines {
        let (dir, p0, p1) = if l[1] < l[3] { (1.0, (l[0] - left, l[1] - top), (l[2] - left, l[3] - top)) } else { (-1.0, (l[2] - left, l[3] - top), (l[0] - left, l[1] - top)) };
        if p0.1 == p1.1 {
            continue;
        }
        let dxdy = (p1.0 - p0.0) / (p1.1 - p0.1);
        let mut x = p0.0;
        for y in p0.1 as usize..h.min(p1.1.ceil() as usize) {
            let row = y * w;
            let dy = ((y + 1) as f32).min(p1.1) - (y as f32).max(p0.1);
            let xn = x + dxdy * dy;
            let d = dy * dir;
            let (a0, a1) = if x < xn { (x, xn) } else { (xn, x) };
            let (f0, i0) = (a0.floor(), a0.floor() as usize);
            let c1 = a1.ceil();
            let i1 = c1 as usize;
            if i1 <= i0 + 1 {
                let m = 0.5 * (x + xn) - f0;
                a[row + i0] += d - d * m;
                a[row + i0 + 1] += d * m;
            } else {
                let s = 1.0 / (a1 - a0);
                let u = a0 - f0;
                let v0 = 0.5 * s * (1.0 - u) * (1.0 - u);
                let t = a1 - c1 + 1.0;
                let vm = 0.5 * s * t * t;
                a[row + i0] += d * v0;
                if i1 == i0 + 2 {
                    a[row + i0 + 1] += d * (1.0 - v0 - vm);
                } else {
                    let v1 = s * (1.5 - u);
                    a[row + i0 + 1] += d * (v1 - v0);
                    for i in i0 + 2..i1 - 1 {
                        a[row + i] += d * s;
                    }
                    let v2 = v1 + (i1 - i0 - 3) as f32 * s;
                    a[row + i1 - 1] += d * (1.0 - v2 - vm);
                }
                a[row + i1] += d * vm;
            }
            x = xn;
        }
    }
    let mut cover = vec![0u8; w * h];
    for y in 0..h {
        let mut sum = 0.0;
        for x in 0..w {
            sum += a[y * w + x];
            cover[y * w + x] = (sum.abs().min(1.0) * 255.0 + 0.5) as u8;
        }
    }
    Bitmap { left: left as i32, top: top as i32, w: w as u32, h: h as u32, cover }
}

/// La police sait-elle dessiner ce caractère ?
pub fn has(f: &FontSpec, c: char) -> bool {
    c == '\u{202F}' || face(key(f)).face.glyph_index(c).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: FontSpec = FontSpec { mono: false, size: 16.0, weight: 400.0, width: 100.0, slant: 0.0, tabular: true };

    #[test]
    fn une_aire_exacte() {
        let b = fill(&[[0.5, 0.5, 2.5, 0.5], [2.5, 0.5, 2.5, 2.0], [2.5, 2.0, 0.5, 2.0], [0.5, 2.0, 0.5, 0.5]]);
        assert_eq!((b.left, b.top, b.h), (0, 0, 2));
        assert_eq!(b.cover[..3], [64, 128, 64]);
        assert_eq!(b.cover[b.w as usize..][..3], [128, 255, 128]);
    }

    #[test]
    fn les_graisses_different_et_les_chiffres_ont_la_meme_largeur() {
        let w = |f: &FontSpec, s: &str| shape(f, false, s).iter().map(|g| g.advance).sum::<f32>() * f.size;
        assert!(w(&FontSpec { weight: 700.0, ..F }, "KyberNow") > w(&F, "KyberNow"));
        assert!(w(&FontSpec { width: 125.0, ..F }, "KyberNow") > 1.15 * w(&F, "KyberNow"));
        assert!((w(&F, "111") - w(&F, "888")).abs() < 0.01);
        assert_eq!(metrics(&F), (14.0, 3.0));
    }

    #[test]
    fn un_nom_d_un_autre_alphabet_prend_une_police_du_systeme() {
        let f = FontSpec { mono: false, size: 20.0, weight: 400.0, width: 100.0, slant: 0.0, tabular: false };
        let g = shape(&f, false, "PC 居間 α!");
        assert_eq!((g[0].font, g.last().unwrap().font), (0, 0), "le latin garde la charte");
        // Sans aucune police du système (une compilation dans un conteneur), la case vide de la charte reste.
        if let Some(k) = g.iter().find(|g| g.font != 0) {
            assert!(k.advance > 0.3 && bitmap(&f, k.code(), 0).w > 4, "{k:?}");
        }
        assert!(g.windows(2).all(|w| w[0].at <= w[1].at));
    }
}
