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
    // Une police du système d'une seule graisse ne se charge qu'une fois.
    let fixed = k.other != 0 && !FOUND.with_borrow(|f| f.fonts[k.other as usize - 1].varies);
    let k = if fixed { FaceKey { mono: false, weight: 400, width: 1000, ..k } } else { k };
    if let Some(f) = STORE.with_borrow(|s| s.faces.get(&k).cloned()) {
        return f;
    }
    let data = match k.other { 0 if k.mono => MARTIAN, 0 => ARCHIVO, n => FOUND.with_borrow(|f| f.fonts[n as usize - 1].data) };
    let axes = [("wght", k.weight as f32), ("wdth", k.width as f32 / 10.0)];
    let mut face = Face::parse(data, 0).expect("police de la charte illisible");
    for (tag, v) in axes {
        face.set_variation(ttf_parser::Tag::from_bytes(tag.as_bytes().try_into().unwrap()), v);
    }
    // Une police par graisse et largeur de la charte, gardée jusqu'à la fin : quelques dizaines en tout.
    let font: &'static Font = Box::leak(Box::new(Font::new(data, 0).expect("police de la charte illisible").instance_builder().variations(axes).build()));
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

/// Une police du système : son fichier projeté en mémoire (seules les pages lues sont chargées, et le système peut les
/// reprendre), et sait-elle changer de graisse.
struct Other {
    data: &'static [u8],
    face: Face<'static>,
    varies: bool,
}

impl Other {
    fn has(&self, c: char) -> bool {
        draws(&self.face, c)
    }
}

/// A-t-elle ce caractère, avec un contour ? Une police d'émojis en images n'en a pas.
fn draws(f: &Face, c: char) -> bool {
    f.glyph_index(c).is_some_and(|g| f.glyph_bounding_box(g).is_some())
}

/// Les polices du système ouvertes, et celle qui sert à chaque écriture.
#[derive(Default)]
struct Found {
    fonts: Vec<Other>,
    /// Par écriture : sa police (0 : pas encore trouvée), et combien de fois tous les fichiers ont été parcourus en vain.
    blocks: HashMap<u32, (u8, u8)>,
    /// Les fichiers pas encore ouverts, les plus complets d'abord.
    files: Option<Vec<std::path::PathBuf>>,
}

/// Douze polices au plus restent ouvertes, et une écriture introuvable ne fait pas relire tous les fichiers à chaque nom.
const OPEN: usize = 12;
const SCANS: u8 = 2;

/// L'écriture d'un caractère : un nom entier garde la même police, même si une autre a aussi ces lettres.
fn block(c: char) -> u32 {
    match c as u32 {
        0x0370..=0x03FF | 0x1F00..=0x1FFF => 1,
        0x0400..=0x052F | 0x1C80..=0x1C8F | 0x2DE0..=0x2DFF | 0xA640..=0xA69F => 2,
        0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF => 3,
        0x1100..=0x11FF | 0x3130..=0x318F | 0xA960..=0xA97F | 0xAC00..=0xD7FF => 4,
        0x2E80..=0x312F | 0x3190..=0xA4CF | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFFEF | 0x20000..=0x3FFFF => 5,
        c => 16 + (c >> 7),
    }
}

/// Projette un fichier. Rien n'est lu tant que l'on n'y regarde pas.
fn mapped(p: &std::path::Path) -> Option<&'static [u8]> {
    use std::os::fd::AsRawFd;
    let f = std::fs::File::open(p).ok()?;
    let n = usize::try_from(f.metadata().ok()?.len()).ok().filter(|n| *n > 0)?;
    // SAFETY: une projection privée, en lecture seule, d'un fichier ouvert ; elle vit jusqu'à `unmapped`, ou toujours.
    let at = unsafe { libc::mmap(std::ptr::null_mut(), n, libc::PROT_READ, libc::MAP_PRIVATE, f.as_raw_fd(), 0) };
    (at != libc::MAP_FAILED).then(|| unsafe { std::slice::from_raw_parts(at as *const u8, n) })
}

fn unmapped(d: &'static [u8]) {
    // SAFETY: vient de `mapped`, et personne ne l'a gardé.
    unsafe { libc::munmap(d.as_ptr() as *mut libc::c_void, d.len()) };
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
        let known = ["notosans-regular", "notosans[", "dejavusans.", "notosanscjk", "droidsansfallback", "notosansarabic", "notosanssymbols", "applesymbols", "apple symbols", "sfns", "liberationsans-regular"].iter().position(|k| n.contains(k)).unwrap_or(20);
        (known, ["bold", "italic", "mono", "serif", "emoji", "condensed", "light", "thin", "black"].iter().filter(|x| n.contains(*x)).count(), n)
    };
    all.sort_by_key(rank);
    all.truncate(120);
    all
}

/// Un nom en grec, en arabe, en japonais, un signe que la charte n'a pas : la première police du système qui l'a. 0 :
/// aucune ([`shows`]).
fn fallback(c: char) -> u8 {
    FOUND.with_borrow_mut(|f| {
        let b = block(c);
        let (font, scans) = f.blocks.get(&b).copied().unwrap_or_default();
        if font != 0 && f.fonts[font as usize - 1].has(c) { return font }
        let mut n = f.fonts.iter().position(|o| o.has(c)).map_or(0, |i| i as u8 + 1);
        let look = n == 0 && scans < SCANS && f.fonts.len() < OPEN;
        if look {
            let files = f.files.get_or_insert_with(system_fonts);
            for i in 0..files.len() {
                let Some(data) = mapped(&files[i]) else { continue };
                match Face::parse(data, 0) {
                    Ok(face) if draws(&face, c) => {
                        files.remove(i);
                        f.fonts.push(Other { data, varies: face.is_variable(), face });
                        n = f.fonts.len() as u8;
                        break;
                    }
                    _ => unmapped(data),
                }
            }
        }
        f.blocks.insert(b, (if font != 0 { font } else { n }, scans + (look && n == 0) as u8));
        n
    })
}

/// Ce qui ne se dessine pas seul : jointures, variantes, sens d'écriture.
fn silent(c: char) -> bool {
    matches!(c as u32, 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0x20E3 | 0xFE00..=0xFE0F | 0xFEFF | 0x1F3FB..=0x1F3FF | 0xE0000..=0xE01EF)
}

/// Ce caractère peut-il se montrer ? Sinon il s'enlève du texte : un nom avec un émoji se lit sans lui, sans case vide.
pub fn shows(f: &FontSpec, c: char) -> bool {
    // Une jointure compte dans un nom persan ou hindi ; elle suit la police de ses voisines.
    c.is_ascii() || matches!(c, '\u{200C}' | '\u{200D}' | '\u{202F}' | '\u{AD}') || !silent(c) && (face(key(f)).face.glyph_index(c).is_some() || fallback(c) != 0)
}

/// Reste-t-il quelque chose à lire de ce texte sur cet appareil ? Faux : aucune de ses lettres n'a de police.
pub fn readable(t: &str) -> bool {
    let f = FontSpec { mono: false, size: 16.0, weight: 400.0, width: 100.0, slant: 0.0, tabular: false };
    t.chars().any(|c| c.is_ascii_graphic() || !c.is_whitespace() && !c.is_ascii() && !silent(c) && shows(&f, c))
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
        // Une espace, une jointure suivent la police d'avant.
        let joins = matches!(c, '\u{200C}' | '\u{200D}') && font != 0;
        let f = if c == ' ' || joins { font } else if c.is_ascii() || l.face.glyph_index(c).is_some() { 0 } else { fallback(c) };
        if f == 0 && !c.is_ascii() && l.face.glyph_index(c).is_none() {
            // Personne ne l'a : il disparaît.
            run(from, i, font);
            (from, font) = (i + c.len_utf8(), font);
            continue;
        }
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

    /// Le texte d'un nom, une fois ôté ce qui ne peut pas se montrer.
    fn read(name: &str) -> String {
        let root = Rc::new(super::super::style::Computed::root(1.0));
        let f = super::super::lignes::Flow::new(root.clone(), vec![super::super::lignes::Raw::Text(root, name.into(), 0)]);
        f.items.iter().filter_map(|i| if let super::super::lignes::Item::Text { text, .. } = i { Some(text.to_string()) } else { None }).collect()
    }

    fn names() {
        let f = FontSpec { size: 20.0, tabular: false, ..F };
        for name in ["PC 居間 !", "ПК Анны", "Salon 🎮 PC", "👨‍👩‍👧 Famille", "Bureau ☕️"] {
            let g = shape(&f, false, name);
            // Aucune case vide : toute lettre est une vraie, de la charte ou du système.
            assert!(g.iter().all(|g| g.id != 0), "{name} : {g:?}");
            assert!(g.windows(2).all(|w| w[0].at <= w[1].at));
            let t = read(name);
            assert!(!t.contains("  ") && t.trim() == t && t.chars().filter(|c| !matches!(c, '\u{200D}')).all(|c| shows(&f, c)), "{name} : « {t} »");
        }
        assert_eq!(read("Été à l’Œuvre"), "Été à l’Œuvre");
    }

    #[test]
    fn un_nom_d_un_autre_alphabet_prend_une_police_du_systeme() {
        names();
        let f = FontSpec { size: 20.0, tabular: false, ..F };
        // Sans aucune police du système (une compilation dans un conteneur), rien de plus à voir.
        if fallback('居') != 0 {
            let g = shape(&f, false, "PC 居間 !");
            assert_eq!((g[0].font, g.last().unwrap().font, read("PC 居間 !").as_str()), (0, 0, "PC 居間 !"), "le latin garde la charte");
            let k = g.iter().find(|g| g.font != 0).unwrap();
            assert!(k.advance > 0.3 && bitmap(&f, k.code(), 0).w > 4, "{k:?}");
            // La même police pour toute l'écriture, sans une entrée par caractère.
            let n = FOUND.with_borrow(|f| f.blocks.len());
            assert_eq!((fallback('間'), FOUND.with_borrow(|f| f.blocks.len())), (k.font, n));
        }
        assert!(FOUND.with_borrow(|f| f.fonts.len()) <= OPEN);
    }

    #[test]
    #[ignore = "mesure"]
    fn vitesse_des_polices() {
        for c in ['Ж', '居', '間', '\u{1F9FF}', '\u{1FAE8}'] {
            let t = std::time::Instant::now();
            println!("{c} : police {}, {:.2} ms", fallback(c), t.elapsed().as_secs_f64() * 1e3);
        }
    }

    #[test]
    fn sans_aucune_police_du_systeme() {
        FOUND.with_borrow_mut(|f| f.files = Some(Vec::new()));
        names();
        assert!(readable("Salon 🎮") && readable("Été") && !readable("🎮") && !readable("居間") && !readable(" "));
        assert_eq!((read("Salon 🎮 PC"), read("🎮 PC"), read("PC 🎮"), read("PC 居間")), ("Salon PC".into(), "PC".into(), "PC".into(), "PC".into()));
    }

    #[test]
    fn un_caractere_introuvable_ne_relit_pas_tous_les_fichiers() {
        // Un fichier illisible par nom : combien de fois sont-ils parcourus ?
        FOUND.with_borrow_mut(|f| f.files = Some(vec!["/dev/null".into()]));
        for c in '\u{1F600}'..='\u{1F640}' { assert_eq!(fallback(c), 0) }
        assert_eq!(FOUND.with_borrow(|f| f.blocks.values().map(|b| b.1).max()), Some(SCANS));
    }
}
