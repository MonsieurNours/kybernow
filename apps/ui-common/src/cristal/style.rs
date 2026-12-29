//! Du texte des feuilles aux valeurs : héritage, variables, longueurs, couleurs, dégradés, ombres. Tout est compté en
//! pixels réels : une longueur de maquette est multipliée par l'échelle de l'écran avant la mise en page, comme le fait
//! un navigateur, pour que chaque bord tombe sur un pixel.

use super::css::{Decl, split, words};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use taffy::prelude::*;
use taffy::{AlignContent, AlignItems, CalcHandle, GridTemplateComponent, GridTemplateRepetition, Overflow, Point, RepetitionCount, TrackSizingFunction};

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    pub const CLEAR: Rgba = Rgba { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };
    pub const fn hex(v: u32) -> Rgba {
        Rgba { r: (v >> 16 & 255) as f32 / 255.0, g: (v >> 8 & 255) as f32 / 255.0, b: (v & 255) as f32 / 255.0, a: 1.0 }
    }
    pub fn fade(self, k: f32) -> Rgba {
        Rgba { a: self.a * k, ..self }
    }
    pub fn mix(self, o: Rgba, t: f32) -> Rgba {
        let a = self.a + (o.a - self.a) * t;
        if a <= 0.0 {
            return Rgba::CLEAR;
        }
        let m = |x: f32, y: f32| (x * self.a * (1.0 - t) + y * o.a * t) / a;
        Rgba { r: m(self.r, o.r), g: m(self.g, o.g), b: m(self.b, o.b), a }
    }
    pub fn bytes(self) -> [u8; 4] {
        let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        [c(self.r), c(self.g), c(self.b), c(self.a)]
    }
}

/// Une longueur : pixels, part d'une référence, ou un calcul des deux.
#[derive(Clone, Debug, PartialEq)]
pub enum Len {
    Px(f32),
    Pct(f32),
    Sum(Box<Len>, Box<Len>, f32),
    Times(Box<Len>, f32),
    Min(Vec<Len>),
    Max(Vec<Len>),
}

impl Len {
    pub const ZERO: Len = Len::Px(0.0);
    pub fn get(&self, basis: f32) -> f32 {
        match self {
            Len::Px(v) => *v,
            Len::Pct(p) => p * basis,
            Len::Sum(a, b, k) => a.get(basis) + b.get(basis) * k,
            Len::Times(a, k) => a.get(basis) * k,
            Len::Min(l) => l.iter().map(|x| x.get(basis)).fold(f32::INFINITY, f32::min),
            Len::Max(l) => l.iter().map(|x| x.get(basis)).fold(f32::NEG_INFINITY, f32::max),
        }
    }
    fn has_pct(&self) -> bool {
        match self {
            Len::Px(_) => false,
            Len::Pct(_) => true,
            Len::Sum(a, b, _) => a.has_pct() || b.has_pct(),
            Len::Times(a, _) => a.has_pct(),
            Len::Min(l) | Len::Max(l) => l.iter().any(Len::has_pct),
        }
    }
}

thread_local! {
    // Les calculs qui attendent la taille du parent : taffy n'en garde qu'un numéro.
    static CALCS: RefCell<Vec<Len>> = const { RefCell::new(Vec::new()) };
}

pub fn calc_value(h: CalcHandle, basis: f32) -> f32 {
    CALCS.with_borrow(|c| grid64(c[(h.to_bits() as usize >> 3) - 1].get(basis)))
}

fn calc_handle(l: &Len) -> CalcHandle {
    CALCS.with_borrow_mut(|c| {
        let i = c.iter().position(|x| x == l).unwrap_or_else(|| {
            c.push(l.clone());
            c.len() - 1
        });
        CalcHandle::from_bits(((i + 1) << 3) as _)
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineHeight {
    Normal,
    Times(f32),
    Px(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FontSpec {
    /// Martian Mono, sinon Archivo.
    pub mono: bool,
    pub size: f32,
    pub weight: f32,
    pub width: f32,
    /// Penchée, en degrés.
    pub slant: f32,
    pub tabular: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disp {
    None,
    Block,
    Inline,
    InlineBlock,
    Flex,
    InlineFlex,
    Grid,
    InlineGrid,
    Contents,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrap {
    Normal,
    Balance,
    Pretty,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    Normal,
    NoWrap,
    Pre,
    PreWrap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    AsIs,
    Upper,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shadow {
    pub inset: bool,
    pub x: f32,
    pub y: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: Rgba,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Image {
    Url(Rc<str>),
    Linear { angle: f32, corner: Option<(f32, f32)>, stops: Vec<Stop>, repeat: bool },
    Radial { shape: RadialSize, at: (Len, Len), stops: Vec<Stop> },
}

#[derive(Clone, Debug, PartialEq)]
pub enum RadialSize {
    ClosestSide(bool),
    FarthestCorner(bool),
    Explicit(Len, Len),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    pub color: Rgba,
    pub at: Option<Len>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BgSize {
    Auto,
    Cover,
    Contain,
    Size(Option<Len>, Option<Len>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub image: Image,
    pub size: BgSize,
    pub pos: (Len, Len),
    pub repeat: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Transform {
    Move(Len, Len),
    Scale(f32, f32),
    Rotate(f32),
    Skew(f32, f32),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Filter {
    Blur(f32),
    Brightness(f32),
    Grayscale(f32),
    Saturate(f32),
    Contrast(f32),
    Opacity(f32),
    Hue(f32),
    Drop(Shadow),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Clip {
    Polygon(Vec<(Len, Len)>),
    Inset([Len; 4], Len),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    Fill,
    Cover,
    Contain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    None,
    Solid,
    Dashed,
    Dotted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blend {
    Normal,
    Multiply,
    Screen,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Valign {
    Baseline,
    Middle,
    Top,
    Bottom,
    Raise(f32),
}

/// Le contour ou le fond d'un tracé SVG.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    None,
    Color(Rgba),
}

/// Une animation ou une transition demandée par la feuille.
#[derive(Clone, Debug, PartialEq)]
pub struct Motion {
    pub name: Rc<str>,
    pub ms: f32,
    pub delay: f32,
    pub ease: [f32; 4],
    /// Zéro : sans fin.
    pub count: f32,
    pub alternate: bool,
    /// À l'envers.
    pub reverse: bool,
    pub fill_back: bool,
    pub fill_forward: bool,
}

pub type Vars = Rc<HashMap<Rc<str>, Rc<str>>>;

/// Les valeurs d'un élément.
#[derive(Clone, Debug)]
pub struct Computed {
    pub id: u32,
    /// L'empreinte de ce qui compte pour la mise en page : une couleur qui change ne déplace rien.
    pub shape: u64,
    // hérité
    pub vars: Vars,
    pub color: Rgba,
    pub font: FontSpec,
    pub line_height: LineHeight,
    pub spacing: f32,
    pub align: TextAlign,
    pub wrap: Wrap,
    pub space: Space,
    pub anywhere: bool,
    pub case: Case,
    pub visible: bool,
    pub text_shadow: Rc<[Shadow]>,
    pub fill: Ink,
    pub fill_opacity: f32,
    pub stroke: Ink,
    pub stroke_width: f32,
    pub round_cap: bool,
    pub round_join: bool,
    pub dashes: Rc<[f32]>,
    pub dash_offset: f32,
    pub anchor: TextAlign,
    pub fixed_stroke: bool,
    pub hit: bool,
    /// La couleur d'une case cochée.
    pub accent: Rgba,
    // propre à l'élément
    pub disp: Disp,
    pub lay: Style,
    pub positioned: bool,
    pub sticky: bool,
    /// Où un élément collant s'arrête.
    pub stick_top: f32,
    pub background: Rgba,
    pub layers: Rc<[Layer]>,
    pub border: [(Line, Rgba); 4],
    pub radius: [(Len, Len); 4],
    pub shadow: Rc<[Shadow]>,
    pub opacity: f32,
    pub transform: Rc<[Transform]>,
    pub origin: (Len, Len),
    pub translate: Option<(Len, Len)>,
    pub rotate: f32,
    pub scale: (f32, f32),
    pub filter: Rc<[Filter]>,
    pub backdrop: Rc<[Filter]>,
    pub clip: Option<Rc<Clip>>,
    pub mask: Option<Rc<Layer>>,
    /// Le bas d'une zone qui défile s'estompe sur cette hauteur, tant qu'il reste à lire (`-kn-estompe`).
    pub fade: f32,
    pub blend: Blend,
    pub isolate: bool,
    pub fit: Fit,
    pub fit_at: (Len, Len),
    pub z: Option<i32>,
    pub order: i32,
    pub outline: Option<(f32, Rgba, f32)>,
    pub content: Option<Rc<str>>,
    /// Ce qui dépasse encore malgré `overflow:clip`.
    pub clip_margin: f32,
    pub ellipsis: bool,
    pub underline: bool,
    pub struck: bool,
    /// L'épaisseur de ces traits ; 0 : celle de la police.
    pub line_width: f32,
    pub valign: Valign,
    pub container: Option<Rc<str>>,
    pub animations: Rc<[Motion]>,
    pub transitions: Rc<[Motion]>,
}

pub const INK: Rgba = Rgba { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };

impl Computed {
    pub fn root(k: f32) -> Computed {
        Computed {
            id: 0,
            shape: 0,
            vars: Rc::default(),
            color: INK,
            font: FontSpec { mono: false, size: 16.0 * k, weight: 400.0, width: 100.0, slant: 0.0, tabular: false },
            line_height: LineHeight::Normal,
            spacing: 0.0,
            align: TextAlign::Left,
            wrap: Wrap::Normal,
            space: Space::Normal,
            anywhere: false,
            case: Case::AsIs,
            visible: true,
            text_shadow: Rc::from([]),
            fill: Ink::Color(INK),
            fill_opacity: 1.0,
            stroke: Ink::None,
            stroke_width: 1.0,
            round_cap: false,
            round_join: false,
            dashes: Rc::from([]),
            dash_offset: 0.0,
            anchor: TextAlign::Left,
            fixed_stroke: false,
            accent: Rgba::hex(0x6D5BFF),
            hit: true,
            ..Computed::fresh()
        }
    }

    fn fresh() -> Computed {
        let zero = || (Len::ZERO, Len::ZERO);
        let half = || (Len::Pct(0.5), Len::Pct(0.5));
        Computed {
            id: 0,
            shape: 0,
            vars: Rc::default(),
            color: INK,
            font: FontSpec { mono: false, size: 16.0, weight: 400.0, width: 100.0, slant: 0.0, tabular: false },
            line_height: LineHeight::Normal,
            spacing: 0.0,
            align: TextAlign::Left,
            wrap: Wrap::Normal,
            space: Space::Normal,
            anywhere: false,
            case: Case::AsIs,
            visible: true,
            text_shadow: Rc::from([]),
            fill: Ink::None,
            fill_opacity: 1.0,
            stroke: Ink::None,
            stroke_width: 1.0,
            round_cap: false,
            round_join: false,
            dashes: Rc::from([]),
            dash_offset: 0.0,
            anchor: TextAlign::Left,
            fixed_stroke: false,
            accent: Rgba::hex(0x6D5BFF),
            hit: true,
            disp: Disp::Inline,
            // Les maquettes posent `*{box-sizing:border-box}` : l'essai du navigateur le dit, la feuille aussi.
            lay: Style { box_sizing: BoxSizing::ContentBox, position: Position::Static, ..Style::DEFAULT },
            positioned: false,
            sticky: false,
            stick_top: 0.0,
            background: Rgba::CLEAR,
            layers: Rc::from([]),
            border: [(Line::None, INK); 4],
            radius: [zero(), zero(), zero(), zero()],
            shadow: Rc::from([]),
            opacity: 1.0,
            transform: Rc::from([]),
            origin: half(),
            translate: None,
            rotate: 0.0,
            scale: (1.0, 1.0),
            filter: Rc::from([]),
            backdrop: Rc::from([]),
            clip: None,
            mask: None,
            fade: 0.0,
            blend: Blend::Normal,
            isolate: false,
            fit: Fit::Fill,
            fit_at: half(),
            z: None,
            order: 0,
            outline: None,
            content: None,
            clip_margin: 0.0,
            ellipsis: false,
            underline: false,
            struck: false,
            line_width: 0.0,
            valign: Valign::Baseline,
            container: None,
            animations: Rc::from([]),
            transitions: Rc::from([]),
        }
    }

    /// Ce qu'un enfant reçoit avant ses propres règles.
    pub fn inherit(&self) -> Computed {
        let f = Computed::fresh();
        Computed {
            id: 0,
            shape: 0,
            disp: f.disp,
            lay: f.lay,
            positioned: false,
            sticky: false,
            stick_top: 0.0,
            background: f.background,
            layers: f.layers,
            border: [(Line::None, self.color); 4],
            radius: f.radius,
            shadow: f.shadow,
            opacity: 1.0,
            transform: f.transform,
            origin: f.origin,
            translate: None,
            rotate: 0.0,
            scale: (1.0, 1.0),
            filter: f.filter,
            backdrop: f.backdrop,
            clip: None,
            mask: None,
            fade: 0.0,
            blend: Blend::Normal,
            isolate: false,
            fit: f.fit,
            fit_at: f.fit_at,
            z: None,
            order: 0,
            outline: None,
            content: None,
            clip_margin: 0.0,
            ellipsis: false,
            underline: false,
            struck: false,
            line_width: 0.0,
            valign: Valign::Baseline,
            container: None,
            animations: f.animations,
            transitions: f.transitions,
            ..self.clone()
        }
    }

    pub fn seal(&mut self) {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        format!("{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}", self.lay, self.disp, self.font, self.line_height, self.spacing, self.align, self.wrap, self.space, self.anywhere, self.case, self.ellipsis, self.valign, self.container, self.positioned).hash(&mut h);
        self.shape = h.finish();
    }

    /// Un élément qui a son propre plan de dessin (CSS, « contexte d'empilement »).
    pub fn stacks(&self) -> bool {
        self.z.is_some() && (self.positioned || self.order != 0)
            || self.opacity < 1.0
            || !self.transform.is_empty()
            || self.translate.is_some()
            || self.rotate != 0.0
            || self.scale != (1.0, 1.0)
            || !self.filter.is_empty()
            || !self.backdrop.is_empty()
            || self.clip.is_some()
            || self.mask.is_some()
            || self.isolate
            || self.blend != Blend::Normal
    }

    pub fn moved(&self) -> bool {
        !self.transform.is_empty() || self.translate.is_some() || self.rotate != 0.0 || self.scale != (1.0, 1.0)
    }
}

/// De quoi compter une longueur.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Units {
    /// Pixels réels par point de maquette.
    pub k: f32,
    pub em: f32,
    /// La largeur du zéro (`ch`).
    pub ch: f32,
    /// Un centième de la largeur du conteneur (`cqw`), et de la fenêtre.
    pub cqw: f32,
    pub vw: f32,
    pub vh: f32,
}

/// Remplace `var(--x, repli)`.
pub fn resolve_vars(v: &str, vars: &HashMap<Rc<str>, Rc<str>>) -> Option<String> {
    let mut o = String::with_capacity(v.len() + 16);
    let mut r = v;
    while let Some(i) = r.find("var(") {
        o.push_str(&r[..i]);
        let mut depth = 0;
        let end = r[i..].char_indices().find_map(|(j, c)| {
            depth += match c { '(' => 1, ')' => -1, _ => 0 };
            (c == ')' && depth == 0).then_some(i + j)
        })?;
        let inner = &r[i + 4..end];
        let (name, fallback) = match split(inner, ',').as_slice() {
            [n] => (n.trim(), None),
            [n, ..] => (n.trim(), Some(inner[n.len() + 1..].trim())),
            [] => return None,
        };
        match vars.get(name) {
            Some(x) if !x.contains("var(") => o.push_str(x),
            Some(x) => o.push_str(&resolve_vars(x, vars)?),
            None => o.push_str(&resolve_vars(fallback?, vars)?),
        }
        r = &r[end + 1..];
    }
    o.push_str(r);
    Some(o)
}

fn args<'a>(v: &'a str, f: &str) -> Option<&'a str> {
    v.strip_prefix(f)?.strip_prefix('(')?.strip_suffix(')')
}

fn number(v: &str) -> Option<f32> {
    v.trim().parse().ok()
}

/// Un nombre, ou un pourcentage ramené à 1, ou un calcul sans longueur.
fn ratio(v: &str) -> Option<f32> {
    let v = v.trim();
    if let Some(p) = v.strip_suffix('%') {
        return Some(number(p)? / 100.0);
    }
    number(v).or_else(|| match length(v, &Units { k: 1.0, em: 1.0, ch: 0.5, cqw: 0.0, vw: 0.0, vh: 0.0 })? {
        Len::Px(v) => Some(v),
        l => Some(l.get(1.0)),
    })
}

pub fn length(v: &str, u: &Units) -> Option<Len> {
    let v = v.trim();
    if let Some(a) = args(v, "calc") {
        return sum(a, u);
    }
    if let Some(a) = args(v, "min") {
        return Some(fold(Len::Min(split(a, ',').into_iter().map(|x| sum(x, u)).collect::<Option<_>>()?)));
    }
    if let Some(a) = args(v, "max") {
        return Some(fold(Len::Max(split(a, ',').into_iter().map(|x| sum(x, u)).collect::<Option<_>>()?)));
    }
    if let Some(a) = args(v, "clamp") {
        let l = split(a, ',').into_iter().map(|x| sum(x, u)).collect::<Option<Vec<_>>>()?;
        let [lo, mid, hi] = <[Len; 3]>::try_from(l).ok()?;
        return Some(fold(Len::Max(vec![lo, Len::Min(vec![mid, hi])])));
    }
    if v.starts_with('(') && v.ends_with(')') {
        return sum(&v[1..v.len() - 1], u);
    }
    let end = v.char_indices().find(|(i, c)| !(c.is_ascii_digit() || *c == '.' || (*i == 0 && matches!(c, '-' | '+')) || (*c == 'e' && v[i + 1..].starts_with(['-', '+']) && !v[*i..].starts_with("em")))).map_or(v.len(), |(i, _)| i);
    let n = number(&v[..end])?;
    Some(Len::Px(match &v[end..] {
        "px" => n * u.k,
        "" => n,
        "%" => return Some(Len::Pct(n / 100.0)),
        "em" => n * u.em,
        "rem" => n * 16.0 * u.k,
        "ch" => n * u.ch,
        "cqw" | "cqi" => n * u.cqw,
        "vw" => n * u.vw,
        "vh" | "dvh" | "svh" => n * u.vh,
        _ => return None,
    }))
}

/// Un calcul sans part du parent devient un nombre de pixels.
fn fold(l: Len) -> Len {
    if l.has_pct() { l } else { Len::Px(l.get(0.0)) }
}

fn sum(v: &str, u: &Units) -> Option<Len> {
    let w = words(v);
    let mut i = 0;
    let term = |i: &mut usize| -> Option<Len> {
        // Un produit : `a*b/c`, collé ou espacé.
        let mut t = w.get(*i)?.to_string();
        *i += 1;
        while let Some(n) = w.get(*i).filter(|n| n.starts_with(['*', '/']) || t.ends_with(['*', '/'])) {
            t.push_str(n);
            *i += 1;
        }
        product(&t, u)
    };
    let mut a = term(&mut i)?;
    while i < w.len() {
        let k = match w[i] { "+" => 1.0, "-" => -1.0, _ => return None };
        i += 1;
        a = fold(Len::Sum(Box::new(a), Box::new(term(&mut i)?), k));
    }
    Some(a)
}

fn product(t: &str, u: &Units) -> Option<Len> {
    let mut acc: Option<Len> = None;
    let mut plain = 1.0f32;
    for (n, m) in split(t, '*').into_iter().enumerate() {
        let mut d = split(m, '/').into_iter();
        let head = d.next()?.trim();
        let l = length(head, u)?;
        let unitless = number(head).is_some();
        match (&acc, unitless) {
            (_, true) => plain *= l.get(0.0),
            (None, _) => acc = Some(l),
            // Deux longueurs : l'une vient d'un calcul sans unité.
            (Some(_), _) => plain *= l.get(0.0),
        }
        for x in d {
            plain /= ratio(x)?;
        }
        let _ = n;
    }
    Some(match acc {
        None => Len::Px(plain),
        Some(l) if plain == 1.0 => l,
        Some(l) => fold(Len::Times(Box::new(l), plain)),
    })
}

pub fn color(v: &str, current: Rgba) -> Option<Rgba> {
    let v = v.trim();
    if let Some(h) = v.strip_prefix('#') {
        let n = u32::from_str_radix(h, 16).ok()?;
        let wide = |n: u32, i: u32| (n >> (4 * i) & 15) * 17;
        return Some(match h.len() {
            3 => Rgba::hex(wide(n, 2) << 16 | wide(n, 1) << 8 | wide(n, 0)),
            4 => Rgba { a: wide(n, 0) as f32 / 255.0, ..Rgba::hex(wide(n, 3) << 16 | wide(n, 2) << 8 | wide(n, 1)) },
            6 => Rgba::hex(n),
            8 => Rgba { a: (n & 255) as f32 / 255.0, ..Rgba::hex(n >> 8) },
            _ => return None,
        });
    }
    if let Some(a) = args(v, "rgb").or_else(|| args(v, "rgba")) {
        let (c, alpha) = match a.split_once('/') { Some((c, x)) => (c, ratio(x)?), None => (a, 1.0) };
        let c = c.replace(',', " ");
        let n: Vec<f32> = words(&c).into_iter().map(ratio).collect::<Option<_>>()?;
        return Some(Rgba { r: n.first()? / 255.0, g: n.get(1)? / 255.0, b: n.get(2)? / 255.0, a: n.get(3).copied().unwrap_or(alpha) });
    }
    if let Some(a) = args(v, "color-mix") {
        let p = split(a, ',');
        let part = |s: &str| -> Option<(Rgba, Option<f32>)> {
            let w = words(s);
            let pct = w.iter().find(|x| x.ends_with('%') || x.starts_with("calc(")).and_then(|x| ratio(x));
            let c = w.iter().find(|x| !(x.ends_with('%') || x.starts_with("calc(")))?;
            Some((color(c, current)?, pct))
        };
        let ((a, pa), (b, pb)) = (part(p.get(1)?)?, part(p.get(2)?)?);
        let (pa, pb) = match (pa, pb) { (Some(x), Some(y)) => (x, y), (Some(x), None) => (x, 1.0 - x), (None, Some(y)) => (1.0 - y, y), _ => (0.5, 0.5) };
        let m = a.mix(b, pb / (pa + pb));
        return Some(m.fade((pa + pb).min(1.0)));
    }
    Some(match v.to_ascii_lowercase().as_str() {
        "transparent" => Rgba::CLEAR,
        "currentcolor" => current,
        "white" => Rgba::hex(0xFFFFFF),
        "black" => INK,
        "red" => Rgba::hex(0xFF0000),
        _ => return None,
    })
}

pub fn ease(v: &str) -> [f32; 4] {
    if let Some(a) = args(v, "cubic-bezier") {
        let n: Vec<f32> = a.split(',').filter_map(number).collect();
        if let [a, b, c, d] = n[..] {
            return [a, b, c, d];
        }
    }
    match v {
        "linear" => [0.0, 0.0, 1.0, 1.0],
        "ease-in" => [0.42, 0.0, 1.0, 1.0],
        "ease-out" => [0.0, 0.0, 0.58, 1.0],
        "ease-in-out" => [0.42, 0.0, 0.58, 1.0],
        _ => [0.25, 0.1, 0.25, 1.0],
    }
}

fn time(v: &str) -> Option<f32> {
    if let Some(n) = v.strip_suffix("ms") { number(n) } else { v.strip_suffix('s').and_then(number).map(|s| s * 1000.0) }
}

fn motion(v: &str) -> Motion {
    let mut m = Motion { name: "all".into(), ms: 0.0, delay: 0.0, ease: ease("ease"), count: 1.0, alternate: false, reverse: false, fill_back: false, fill_forward: false };
    let mut times = 0;
    for w in words(v) {
        if let Some(t) = time(w) {
            if times == 0 { m.ms = t } else { m.delay = t }
            times += 1;
        } else if w.starts_with("cubic-bezier") || w.starts_with("ease") || w == "linear" {
            m.ease = ease(w);
        } else if let Some(n) = number(w) {
            m.count = n;
        } else {
            match w {
                "infinite" => m.count = 0.0,
                "alternate" => m.alternate = true,
                "reverse" => m.reverse = true,
                "backwards" => m.fill_back = true,
                "forwards" => m.fill_forward = true,
                "both" => (m.fill_back, m.fill_forward) = (true, true),
                "normal" | "running" => {}
                n => m.name = n.into(),
            }
        }
    }
    m
}

pub fn shadows(v: &str, u: &Units, current: Rgba) -> Option<Rc<[Shadow]>> {
    if v == "none" {
        return Some(Rc::from([]));
    }
    split(v, ',')
        .into_iter()
        .map(|one| {
            let mut s = Shadow { inset: false, x: 0.0, y: 0.0, blur: 0.0, spread: 0.0, color: current };
            let mut n = Vec::new();
            for w in words(one) {
                if w == "inset" {
                    s.inset = true;
                } else if let Some(l) = length(w, u) {
                    n.push(l.get(0.0));
                } else {
                    s.color = color(w, current)?;
                }
            }
            s.x = *n.first()?;
            s.y = *n.get(1)?;
            s.blur = n.get(2).copied().unwrap_or(0.0);
            s.spread = n.get(3).copied().unwrap_or(0.0);
            Some(s)
        })
        .collect::<Option<Vec<_>>>()
        .map(Rc::from)
}

fn stops(l: &[&str], u: &Units, current: Rgba) -> Option<Vec<Stop>> {
    let mut o = Vec::new();
    for s in l {
        let w = words(s);
        let c = color(w.first()?, current)?;
        if w.len() == 1 {
            o.push(Stop { color: c, at: None });
        }
        for p in &w[1..] {
            o.push(Stop { color: c, at: Some(length(p, u)?) });
        }
    }
    Some(o)
}

fn position(v: &str, u: &Units) -> Option<(Len, Len)> {
    let w = words(v);
    let one = |x: &str| match x { "left" | "top" => Some(Len::ZERO), "right" | "bottom" => Some(Len::Pct(1.0)), "center" => Some(Len::Pct(0.5)), x => length(x, u) };
    Some(match w[..] {
        [a] if matches!(a, "top" | "bottom") => (Len::Pct(0.5), one(a)?),
        [a] => (one(a)?, Len::Pct(0.5)),
        [a, b] if matches!(a, "top" | "bottom") || matches!(b, "left" | "right") => (one(b)?, one(a)?),
        [a, b] => (one(a)?, one(b)?),
        // `right 14px center`
        [a, d, b] => (if a == "right" { Len::Sum(Box::new(Len::Pct(1.0)), Box::new(length(d, u)?), -1.0) } else { length(d, u)? }, one(b)?),
        _ => return None,
    })
}

pub fn image(v: &str, u: &Units, current: Rgba) -> Option<Image> {
    if let Some(a) = args(v, "url") {
        return Some(Image::Url(a.trim_matches(['"', '\'']).into()));
    }
    let repeat = v.starts_with("repeating-");
    let v = v.trim_start_matches("repeating-");
    if let Some(a) = args(v, "linear-gradient") {
        let l = split(a, ',');
        let first = l[0].trim();
        let (mut angle, mut corner, mut skip) = (180.0, None, 0);
        if let Some(d) = first.strip_suffix("deg").and_then(number) {
            (angle, skip) = (d, 1);
        } else if let Some(to) = first.strip_prefix("to ") {
            skip = 1;
            let (x, y) = (if to.contains("right") { 1.0 } else if to.contains("left") { -1.0 } else { 0.0 }, if to.contains("bottom") { 1.0 } else if to.contains("top") { -1.0 } else { 0.0 });
            if x != 0.0 && y != 0.0 { corner = Some((x, y)) } else { angle = if x > 0.0 { 90.0 } else if x < 0.0 { 270.0 } else if y < 0.0 { 0.0 } else { 180.0 } }
        }
        return Some(Image::Linear { angle, corner, stops: stops(&l[skip..], u, current)?, repeat });
    }
    if let Some(a) = args(v, "radial-gradient") {
        let l = split(a, ',');
        let first = l[0].trim();
        let is_shape = color(words(first).first()?, current).is_none();
        let (mut shape, mut at) = (RadialSize::FarthestCorner(false), (Len::Pct(0.5), Len::Pct(0.5)));
        if is_shape {
            let (s, p) = first.split_once("at ").unwrap_or((first, ""));
            if !p.is_empty() {
                at = position(p, u)?;
            }
            let w = words(s);
            let circle = w.contains(&"circle");
            let n: Vec<Len> = w.iter().filter_map(|x| length(x, u)).collect();
            shape = match n.as_slice() {
                [a] => RadialSize::Explicit(a.clone(), a.clone()),
                [a, b] => RadialSize::Explicit(a.clone(), b.clone()),
                _ if w.contains(&"closest-side") => RadialSize::ClosestSide(circle),
                _ => RadialSize::FarthestCorner(circle),
            };
        }
        return Some(Image::Radial { shape, at, stops: stops(&l[is_shape as usize..], u, current)? });
    }
    None
}

fn background(c: &mut Computed, v: &str, u: &Units) -> bool {
    c.background = Rgba::CLEAR;
    let mut layers = Vec::new();
    if v != "none" {
        for one in split(v, ',') {
            let mut l = Layer { image: Image::Url("".into()), size: BgSize::Auto, pos: (Len::ZERO, Len::ZERO), repeat: true };
            let (mut img, mut pos, mut size) = (false, String::new(), String::new());
            let one = one.replace("/ ", "/").replace(" /", "/");
            for w in words(&one) {
                if let Some(i) = image(w, u, c.color) {
                    l.image = i;
                    img = true;
                } else if let Some(x) = color(w, c.color) {
                    c.background = x;
                } else if w == "no-repeat" {
                    l.repeat = false;
                } else if let Some((p, s)) = w.split_once('/') {
                    pos = format!("{pos} {p}");
                    size = s.into();
                } else if w != "none" && !size.is_empty() {
                    size = format!("{size} {w}");
                } else if w != "none" {
                    pos = format!("{pos} {w}");
                }
            }
            if !size.is_empty() { l.size = bg_size(&size, u) }
            if !pos.trim().is_empty() {
                match position(&pos, u) { Some(p) => l.pos = p, None => return false }
            }
            // Une place ou une taille sans image vaut pour l'image posée par une autre règle.
            if img || l.size != BgSize::Auto || !pos.trim().is_empty() || !l.repeat {
                layers.push(l);
            }
        }
    }
    c.layers = layers.into();
    true
}

fn bg_size(v: &str, u: &Units) -> BgSize {
    match v {
        "cover" => BgSize::Cover,
        "contain" => BgSize::Contain,
        v => {
            let w = words(v);
            BgSize::Size(w.first().and_then(|x| length(x, u)), w.get(1).and_then(|x| length(x, u)))
        }
    }
}

fn transforms(v: &str, u: &Units) -> Option<Rc<[Transform]>> {
    if v == "none" {
        return Some(Rc::from([]));
    }
    let mut o = Vec::new();
    for w in words(&v.replace(") ", ")\u{1}").replace(", ", ",").replace('\u{1}', " ")) {
        let i = w.find('(')?;
        let a = split(&w[i + 1..w.len() - 1], ',');
        let deg = |s: &str| s.trim().strip_suffix("deg").and_then(number).or_else(|| s.trim().strip_suffix("turn").and_then(number).map(|t| t * 360.0)).or(number(s).filter(|n| *n == 0.0));
        o.push(match &w[..i] {
            "translate" => Transform::Move(length(a[0], u)?, a.get(1).map_or(Some(Len::ZERO), |y| length(y, u))?),
            "translateX" => Transform::Move(length(a[0], u)?, Len::ZERO),
            "translateY" => Transform::Move(Len::ZERO, length(a[0], u)?),
            "scale" => Transform::Scale(ratio(a[0])?, ratio(a.get(1).unwrap_or(&a[0]))?),
            "scaleX" => Transform::Scale(ratio(a[0])?, 1.0),
            "scaleY" => Transform::Scale(1.0, ratio(a[0])?),
            "rotate" => Transform::Rotate(deg(a[0])?),
            "skewX" => Transform::Skew(deg(a[0])?, 0.0),
            "skewY" => Transform::Skew(0.0, deg(a[0])?),
            // Le relief appartient au bloc, dessiné par la carte graphique.
            "translateZ" | "perspective" | "rotateY" | "rotateX" => continue,
            _ => return None,
        });
    }
    Some(o.into())
}

fn filters(v: &str, u: &Units, current: Rgba) -> Option<Rc<[Filter]>> {
    if v == "none" {
        return Some(Rc::from([]));
    }
    words(v)
        .into_iter()
        .map(|w| {
            let i = w.find('(')?;
            let a = &w[i + 1..w.len() - 1];
            Some(match &w[..i] {
                "blur" => Filter::Blur(length(a, u)?.get(0.0)),
                "brightness" => Filter::Brightness(ratio(a)?),
                "grayscale" => Filter::Grayscale(if a.is_empty() { 1.0 } else { ratio(a)? }),
                "saturate" => Filter::Saturate(ratio(a)?),
                "contrast" => Filter::Contrast(ratio(a)?),
                "opacity" => Filter::Opacity(ratio(a)?),
                "hue-rotate" => Filter::Hue(number(a.trim_end_matches("deg"))?),
                "drop-shadow" => Filter::Drop(shadows(a, u, current)?.first()?.clone()),
                _ => return None,
            })
        })
        .collect::<Option<Vec<_>>>()
        .map(Rc::from)
}

fn clip_path(v: &str, u: &Units) -> Option<Option<Rc<Clip>>> {
    if v == "none" {
        return Some(None);
    }
    if let Some(a) = args(v, "polygon") {
        let p = split(a, ',').into_iter().map(|p| { let w = words(p); Some((length(w.first()?, u)?, length(w.get(1)?, u)?)) }).collect::<Option<Vec<_>>>()?;
        return Some(Some(Rc::new(Clip::Polygon(p))));
    }
    let a = args(v, "inset")?;
    let (a, r) = a.split_once("round").unwrap_or((a, "0px"));
    Some(Some(Rc::new(Clip::Inset(sides(a, u)?, length(r, u)?))))
}

/// Une à quatre valeurs, dans l'ordre haut, droite, bas, gauche.
fn sides(v: &str, u: &Units) -> Option<[Len; 4]> {
    let l = words(v).into_iter().map(|w| length(w, u)).collect::<Option<Vec<_>>>()?;
    let g = |i: usize| l[i].clone();
    Some(match l.len() {
        1 => [g(0), g(0), g(0), g(0)],
        2 => [g(0), g(1), g(0), g(1)],
        3 => [g(0), g(1), g(2), g(1)],
        4 => [g(0), g(1), g(2), g(3)],
        _ => return None,
    })
}

/// Un navigateur range ses longueurs en 64es de pixel, au-dessous : les sommes tombent justes, et une rangée ne se coupe
/// jamais pour une poussière.
fn grid64(v: f32) -> f32 {
    (v * 64.0).trunc() / 64.0
}

fn lp(l: &Len) -> LengthPercentage {
    match l {
        Len::Px(v) => LengthPercentage::length(grid64(*v)),
        Len::Pct(p) => LengthPercentage::percent(*p),
        l => LengthPercentage::calc(calc_handle(l)),
    }
}
fn lpa(v: &str, u: &Units) -> Option<LengthPercentageAuto> {
    Some(match v {
        "auto" | "none" => LengthPercentageAuto::auto(),
        v => match length(v, u)? {
            Len::Px(v) => LengthPercentageAuto::length(grid64(v)),
            Len::Pct(p) => LengthPercentageAuto::percent(p),
            l => LengthPercentageAuto::calc(calc_handle(&l)),
        },
    })
}
fn dim(v: &str, u: &Units) -> Option<Dimension> {
    Some(match v {
        "auto" => Dimension::auto(),
        "max-content" => Dimension::max_content(),
        "min-content" => Dimension::min_content(),
        "fit-content" => Dimension::fit_content(),
        v => match length(v, u)? {
            Len::Px(v) => Dimension::length(grid64(v.max(0.0))),
            Len::Pct(p) => Dimension::percent(p),
            l => Dimension::calc(calc_handle(&l)),
        },
    })
}
/// Une taille minimale ou maximale.
fn bound(v: &str, u: &Units) -> Option<LengthPercentageAuto> {
    match v {
        "none" | "auto" | "max-content" | "min-content" => Some(LengthPercentageAuto::auto()),
        v => lpa(v, u),
    }
}

fn track(v: &str, u: &Units) -> Option<TrackSizingFunction> {
    let v = v.trim();
    if let Some(f) = v.strip_suffix("fr").and_then(number) {
        return Some(minmax(MinTrackSizingFunction::auto(), MaxTrackSizingFunction::fr(f)));
    }
    if let Some(a) = args(v, "minmax") {
        let p = split(a, ',');
        let lo = match p[0].trim() { "auto" => MinTrackSizingFunction::auto(), "min-content" => MinTrackSizingFunction::min_content(), "max-content" => MinTrackSizingFunction::max_content(), x => match length(x, u)? { Len::Px(v) => MinTrackSizingFunction::length(v), Len::Pct(p) => MinTrackSizingFunction::percent(p), _ => return None } };
        let x = p.get(1)?.trim();
        let hi = match x { "auto" => MaxTrackSizingFunction::auto(), "min-content" => MaxTrackSizingFunction::min_content(), "max-content" => MaxTrackSizingFunction::max_content(), _ if x.ends_with("fr") => MaxTrackSizingFunction::fr(number(&x[..x.len() - 2])?), x => match length(x, u)? { Len::Px(v) => MaxTrackSizingFunction::length(v), Len::Pct(p) => MaxTrackSizingFunction::percent(p), _ => return None } };
        return Some(minmax(lo, hi));
    }
    Some(match v {
        "auto" => auto(),
        "min-content" => min_content(),
        "max-content" => max_content(),
        v => match length(v, u)? {
            Len::Px(v) => taffy::style_helpers::length(v),
            Len::Pct(p) => percent(p),
            l => minmax(MinTrackSizingFunction::calc(calc_handle(&l)), MaxTrackSizingFunction::calc(calc_handle(&l))),
        },
    })
}

fn tracks(v: &str, u: &Units) -> Option<Vec<GridTemplateComponent<String>>> {
    let mut o = Vec::new();
    if v == "none" {
        return Some(o);
    }
    for w in words(&v.replace(", ", ",")) {
        if let Some(a) = args(w, "repeat") {
            let (n, t) = a.split_once(',')?;
            let list = words(t).into_iter().map(|t| track(t, u)).collect::<Option<Vec<_>>>()?;
            match n.trim() {
                "auto-fill" | "auto-fit" => o.push(GridTemplateComponent::Repeat(GridTemplateRepetition { count: if n.trim() == "auto-fill" { RepetitionCount::AutoFill } else { RepetitionCount::AutoFit }, tracks: list, line_names: Vec::new() })),
                n => (0..n.parse::<usize>().ok()?).for_each(|_| o.extend(list.iter().map(|t| GridTemplateComponent::Single(*t)))),
            }
        } else {
            o.push(GridTemplateComponent::Single(track(w, u)?));
        }
    }
    Some(o)
}

fn placement(v: &str) -> Option<taffy::Line<GridPlacement>> {
    let one = |s: &str| -> Option<GridPlacement> {
        let s = s.trim();
        if s == "auto" {
            return Some(GridPlacement::Auto);
        }
        if let Some(n) = s.strip_prefix("span ") {
            return Some(GridPlacement::from_span(n.trim().parse().ok()?));
        }
        Some(GridPlacement::from_line_index(s.parse().ok()?))
    };
    let mut p = v.split('/');
    let start = one(p.next()?)?;
    Some(taffy::Line { start, end: p.next().map_or(Some(GridPlacement::Auto), one)? })
}

fn items(v: &str) -> Option<AlignItems> {
    Some(match v {
        "center" => AlignItems::CENTER,
        "start" | "self-start" | "left" => AlignItems::START,
        "end" | "self-end" | "right" => AlignItems::END,
        "flex-start" => AlignItems::FLEX_START,
        "flex-end" => AlignItems::FLEX_END,
        "baseline" | "first baseline" => AlignItems::BASELINE,
        "stretch" => AlignItems::STRETCH,
        "normal" => AlignItems::NORMAL,
        _ => return None,
    })
}
fn content(v: &str) -> Option<AlignContent> {
    Some(match v {
        "center" => AlignContent::CENTER,
        "start" | "left" => AlignContent::START,
        "end" | "right" => AlignContent::END,
        "flex-start" => AlignContent::FLEX_START,
        "flex-end" => AlignContent::FLEX_END,
        "space-between" => AlignContent::SPACE_BETWEEN,
        "space-around" => AlignContent::SPACE_AROUND,
        "space-evenly" => AlignContent::SPACE_EVENLY,
        "stretch" => AlignContent::STRETCH,
        "normal" => AlignContent::NORMAL,
        _ => return None,
    })
}

fn overflow(v: &str) -> Option<Overflow> {
    Some(match v { "visible" => Overflow::Visible, "hidden" => Overflow::Hidden, "clip" => Overflow::Clip, "auto" | "scroll" => Overflow::Scroll, _ => return None })
}

fn line_style(v: &str) -> Option<Line> {
    Some(match v { "solid" => Line::Solid, "dashed" => Line::Dashed, "dotted" => Line::Dotted, "none" | "hidden" => Line::None, _ => return None })
}

fn weight(v: &str) -> Option<f32> {
    match v { "normal" => Some(400.0), "bold" => Some(700.0), v => number(v) }
}
fn slant(v: &str) -> Option<f32> {
    Some(match v { "normal" => 0.0, "italic" | "oblique" => 14.0, // Nos polices n'ont pas d'italique : un navigateur les penche, jamais vers l'arrière.
        v => v.strip_prefix("oblique ")?.strip_suffix("deg").and_then(number)?.max(0.0) })
}
fn stretch(v: &str) -> Option<f32> {
    if v == "normal" { Some(100.0) } else { v.strip_suffix('%').and_then(number) }
}
fn line_height(v: &str, u: &Units) -> Option<LineHeight> {
    Some(if v == "normal" { LineHeight::Normal } else if let Some(n) = number(v) { LineHeight::Times(n) } else { LineHeight::Px(grid64(length(v, u)?.get(u.em))) })
}
fn font_size(v: &str, u: &Units, parent: f32) -> Option<f32> {
    match v { "smaller" => Some(parent / 1.2), "inherit" => Some(parent), v => length(v, &Units { em: parent, ..*u }).map(|l| l.get(parent)) }
}

/// Applique les déclarations d'un élément, de la plus faible à la plus forte. `none` : ce qui n'a pas été compris.
pub fn compute(parent: &Computed, tag_defaults: fn(&mut Computed), decls: &[&Decl], mut u: Units, unknown: &mut Vec<String>) -> Computed {
    let mut c = parent.inherit();
    // `all:unset` efface ce qui le précède, réglages de la balise compris.
    let decls = match decls.iter().rposition(|d| &*d.prop == "all") {
        Some(i) => &decls[i + 1..],
        None => {
            tag_defaults(&mut c);
            decls
        }
    };
    // 1. les variables
    if decls.iter().any(|d| d.prop.starts_with("--")) {
        let mut vars = (*parent.vars).clone();
        for d in decls.iter().filter(|d| d.prop.starts_with("--")) {
            let v = match &*d.value { "inherit" => parent.vars.get(&d.prop).cloned(), v => resolve_vars(v, &vars).map(Rc::from) };
            match v { Some(v) => { vars.insert(d.prop.clone(), v); } None => { vars.remove(&d.prop); } }
        }
        // Une variable peut en lire une autre posée après elle sur le même élément.
        for d in decls.iter().filter(|d| d.prop.starts_with("--") && d.value.contains("var(")) {
            if let Some(v) = resolve_vars(&d.value, &vars) {
                vars.insert(d.prop.clone(), v.into());
            }
        }
        c.vars = Rc::new(vars);
    }
    let vars = c.vars.clone();
    let real = |d: &Decl| -> Option<Rc<str>> { if d.value.contains("var(") { resolve_vars(&d.value, &vars).map(Rc::from) } else { Some(d.value.clone()) } };
    // 2. la taille des lettres, puis la couleur : le reste s'y rapporte
    for d in decls {
        match &*d.prop {
            "font-size" => if let Some(s) = real(d).and_then(|v| font_size(&v, &u, parent.font.size)) { c.font.size = s },
            "font" => if let Some(v) = real(d) {
                if &*v == "inherit" {
                    c.font = parent.font;
                    c.line_height = parent.line_height;
                } else {
                    font(&mut c, &v, &u, parent);
                }
            },
            _ => {}
        }
    }
    u.em = c.font.size;
    for d in decls.iter().filter(|d| &*d.prop == "color") {
        if let Some(v) = real(d) {
            c.color = if &*v == "inherit" { parent.color } else { color(&v, parent.color).unwrap_or(c.color) };
        }
    }
    c.border = c.border.map(|b| (b.0, c.color));
    // 3. le reste, dans l'ordre
    for d in decls {
        if d.prop.starts_with("--") {
            continue;
        }
        let Some(v) = real(d) else { continue };
        if &*d.prop == "font" {
            // La police entière, à son rang : elle efface la graisse d'une règle plus faible, pas la taille déjà trouvée.
            let size = c.font.size;
            if &*v == "inherit" { (c.font, c.line_height) = (parent.font, parent.line_height) } else { font(&mut c, &v, &Units { em: parent.font.size, ..u }, parent) }
            c.font.size = size;
            continue;
        }
        if apply(&mut c, parent, &d.prop, &v, &u).is_none() {
            unknown.push(format!("{}:{v}", d.prop));
        }
    }
    // Une largeur en `ch` attend la police définitive de l'élément.
    let last = |d: &Decl| decls.iter().rev().find(|o| o.prop == d.prop).is_some_and(|o| std::ptr::eq(*o, d));
    let late: Vec<&&Decl> = decls.iter().filter(|d| last(d) && d.value.contains("ch") && !d.prop.starts_with("--") && d.value.split(|c: char| !c.is_alphanumeric() && c != '.').any(|w| w.strip_suffix("ch").is_some_and(|n| n.parse::<f32>().is_ok()))).collect();
    if !late.is_empty() {
        // Le zéro ordinaire de la police, même quand les chiffres sont à chasse fixe.
        u.ch = super::lettres::shape(&FontSpec { tabular: false, ..c.font }, false, "0").first().map_or(0.5, |g| g.advance) * c.font.size;
        for d in late {
            if let Some(v) = real(d) {
                apply(&mut c, parent, &d.prop, &v, &u);
            }
        }
    }
    // Ce qui bouge ou se filtre sert de repère aux enfants placés, comme un élément placé.
    if c.lay.position == Position::Static && (c.moved() || !c.filter.is_empty() || c.container.is_some()) {
        c.lay.position = Position::Relative;
    }
    if c.sticky {
        let top = c.lay.inset.top.into_raw();
        c.stick_top = if top.is_auto() { 0.0 } else { top.value() };
        c.lay.inset = taffy::Rect { left: auto(), right: auto(), top: auto(), bottom: auto() };
    }
    if c.lay.position != Position::Static {
        c.positioned = true;
    }
    for (i, b) in c.border.iter().enumerate() {
        if b.0 == Line::None {
            match i { 0 => c.lay.border.top = zero(), 1 => c.lay.border.right = zero(), 2 => c.lay.border.bottom = zero(), _ => c.lay.border.left = zero() }
        }
    }
    c
}

/// Quelques déclarations de plus sur des valeurs déjà calculées : l'étape d'une animation.
pub fn over(base: &Computed, decls: &[Decl], u: Units) -> Computed {
    let mut c = base.clone();
    for d in decls.iter().filter(|d| !d.prop.starts_with("--") && !d.prop.starts_with("animation")) {
        let v = if d.value.contains("var(") { resolve_vars(&d.value, &base.vars).map(Rc::from) } else { Some(d.value.clone()) };
        if let Some(v) = v {
            apply(&mut c, base, &d.prop, &v, &u);
        }
    }
    c
}

/// `font: 500 12px/1 var(--mono)`
fn font(c: &mut Computed, v: &str, u: &Units, parent: &Computed) {
    c.font = FontSpec { tabular: false, size: c.font.size, mono: false, weight: 400.0, width: 100.0, slant: 0.0 };
    c.line_height = LineHeight::Normal;
    let mut sized = false;
    let v = v.replace(" / ", "/");
    for w in words(&v) {
        if sized {
            c.font.mono |= w.contains("Martian");
            continue;
        }
        if let Some(n) = weight(w) {
            c.font.weight = n;
        } else {
            let (s, lh) = match super::css::split(w, '/')[..] { [s, l] => (s, Some(l)), _ => (w, None) };
            if let Some(s) = font_size(s, u, parent.font.size) {
                c.font.size = s;
                sized = true;
                if let Some(l) = lh.and_then(|l| line_height(l, &Units { em: s, ..*u })) {
                    c.line_height = l;
                }
            }
        }
    }
}

fn apply(c: &mut Computed, parent: &Computed, prop: &str, v: &str, u: &Units) -> Option<()> {
    let px = |v: &str| length(v, u).map(|l| l.get(0.0));
    if v == "inherit" {
        match prop {
            "color" | "font" | "font-size" => {}
            "border-radius" => c.radius = parent.radius.clone(),
            "background" => { c.background = parent.background; c.layers = parent.layers.clone() }
            "text-align" => c.align = parent.align,
            "font-weight" => c.font.weight = parent.font.weight,
            "font-stretch" => c.font.width = parent.font.width,
            "letter-spacing" => c.spacing = parent.spacing,
            "line-height" => c.line_height = parent.line_height,
            "text-wrap" => c.wrap = parent.wrap,
            "white-space" => c.space = parent.space,
            _ => return None,
        }
        return Some(());
    }
    macro_rules! rect { ($field:expr, $f:expr) => {{ let w = words(v); let g = |i: usize| $f(w[i], u); $field = match w.len() { 1 => taffy::Rect { top: g(0)?, right: g(0)?, bottom: g(0)?, left: g(0)? }, 2 => taffy::Rect { top: g(0)?, right: g(1)?, bottom: g(0)?, left: g(1)? }, 3 => taffy::Rect { top: g(0)?, right: g(1)?, bottom: g(2)?, left: g(1)? }, 4 => taffy::Rect { top: g(0)?, right: g(1)?, bottom: g(2)?, left: g(3)? }, _ => return None }; }}; }
    let pad = |v: &str, u: &Units| length(v, u).map(|l| lp(&l));
    let l = &mut c.lay;
    match prop {
        "color" | "font-size" | "font" | "all" => {}
        "display" => {
            c.disp = match v { "none" => Disp::None, "block" | "list-item" | "table" => Disp::Block, "inline" => Disp::Inline, "inline-block" => Disp::InlineBlock, "flex" => Disp::Flex, "inline-flex" => Disp::InlineFlex, "grid" => Disp::Grid, "inline-grid" => Disp::InlineGrid, "contents" => Disp::Contents, _ => return None }
        }
        "position" => { c.sticky = v == "sticky"; l.position = match v { "static" => Position::Static, "relative" | "sticky" => Position::Relative, "absolute" => Position::Absolute, "fixed" => Position::Fixed, _ => return None } }
        "width" => l.size.width = dim(v, u)?,
        "height" => l.size.height = dim(v, u)?,
        "min-width" => l.min_size.width = bound(v, u)?,
        "min-height" => l.min_size.height = bound(v, u)?,
        "max-width" => l.max_size.width = bound(v, u)?,
        "max-height" => l.max_size.height = bound(v, u)?,
        "aspect-ratio" => l.aspect_ratio = if v == "auto" { None } else { Some(match v.split_once('/') { Some((a, b)) => number(a)? / number(b)?, None => number(v)? }) },
        "top" => l.inset.top = lpa(v, u)?,
        "right" => l.inset.right = lpa(v, u)?,
        "bottom" => l.inset.bottom = lpa(v, u)?,
        "left" => l.inset.left = lpa(v, u)?,
        "inset" => rect!(l.inset, lpa),
        "margin" => rect!(l.margin, lpa),
        "margin-top" => l.margin.top = lpa(v, u)?,
        "margin-right" => l.margin.right = lpa(v, u)?,
        "margin-bottom" => l.margin.bottom = lpa(v, u)?,
        "margin-left" => l.margin.left = lpa(v, u)?,
        "margin-inline" => { let w = words(v); l.margin.left = lpa(w[0], u)?; l.margin.right = lpa(w.last()?, u)? }
        "margin-block" => { let w = words(v); l.margin.top = lpa(w[0], u)?; l.margin.bottom = lpa(w.last()?, u)? }
        "padding" => rect!(l.padding, pad),
        "padding-top" => l.padding.top = pad(v, u)?,
        "padding-right" => l.padding.right = pad(v, u)?,
        "padding-bottom" => l.padding.bottom = pad(v, u)?,
        "padding-left" => l.padding.left = pad(v, u)?,
        "padding-inline" => { let w = words(v); l.padding.left = pad(w[0], u)?; l.padding.right = pad(w.last()?, u)? }
        "padding-block" => { let w = words(v); l.padding.top = pad(w[0], u)?; l.padding.bottom = pad(w.last()?, u)? }
        "box-sizing" => l.box_sizing = if v == "border-box" { BoxSizing::BorderBox } else { BoxSizing::ContentBox },
        "overflow" => { let w = words(v); let (x, y) = (overflow(w[0])?, overflow(w.last()?)?); l.overflow = Point { x, y } }
        "overflow-x" => { l.overflow.x = overflow(v)?; if l.overflow.y == Overflow::Visible && l.overflow.x == Overflow::Scroll { l.overflow.y = Overflow::Scroll } }
        "overflow-y" => { l.overflow.y = overflow(v)?; if l.overflow.x == Overflow::Visible && l.overflow.y == Overflow::Scroll { l.overflow.x = Overflow::Scroll } }
        "gap" => { let w = words(v); l.gap = Size { height: pad(w[0], u)?, width: pad(w.last()?, u)? } }
        "column-gap" => l.gap.width = pad(v, u)?,
        "row-gap" => l.gap.height = pad(v, u)?,
        "align-items" => l.align_items = items(v)?,
        "align-self" => l.align_self = if v == "auto" { None } else { Some(items(v)?) },
        "align-content" => l.align_content = content(v)?,
        "justify-items" => l.justify_items = items(v)?,
        "justify-self" => l.justify_self = if v == "auto" { None } else { Some(items(v)?) },
        "justify-content" => l.justify_content = content(v)?,
        "place-items" => { let w = words(v); l.align_items = items(w[0])?; l.justify_items = items(w.last()?)? }
        "place-content" => { let w = words(v); l.align_content = content(w[0])?; l.justify_content = content(w.last()?)? }
        "place-self" => { let w = words(v); l.align_self = Some(items(w[0])?); l.justify_self = Some(items(w.last()?)?) }
        "flex-direction" => l.flex_direction = match v { "row" => FlexDirection::Row, "column" => FlexDirection::Column, "row-reverse" => FlexDirection::RowReverse, "column-reverse" => FlexDirection::ColumnReverse, _ => return None },
        "flex-wrap" => l.flex_wrap = match v { "wrap" => FlexWrap::Wrap, "nowrap" => FlexWrap::NoWrap, "wrap-reverse" => FlexWrap::WrapReverse, _ => return None },
        "flex-grow" => l.flex_grow = number(v)?,
        "flex-shrink" => l.flex_shrink = number(v)?,
        "flex-basis" => l.flex_basis = dim(v, u)?,
        "flex" => {
            let w = words(v);
            (l.flex_grow, l.flex_shrink, l.flex_basis) = match w[..] {
                ["none"] => (0.0, 0.0, Dimension::auto()),
                ["auto"] => (1.0, 1.0, Dimension::auto()),
                [g] if number(g).is_some() => (number(g)?, 1.0, Dimension::percent(0.0)),
                [b] => (1.0, 1.0, dim(b, u)?),
                [g, s] if number(s).is_some() => (number(g)?, number(s)?, Dimension::percent(0.0)),
                [g, b] => (number(g)?, 1.0, dim(b, u)?),
                [g, s, b] => (number(g)?, number(s)?, dim(b, u)?),
                _ => return None,
            }
        }
        "order" => c.order = v.parse().ok()?,
        "grid-template-columns" => l.grid_template_columns = tracks(v, u)?,
        "grid-template-rows" => l.grid_template_rows = tracks(v, u)?,
        "grid-template" => { let (r, k) = v.split_once('/')?; l.grid_template_rows = tracks(r.trim(), u)?; l.grid_template_columns = tracks(k.trim(), u)? }
        "grid-auto-rows" => l.grid_auto_rows = words(v).into_iter().map(|t| track(t, u)).collect::<Option<_>>()?,
        "grid-auto-columns" => l.grid_auto_columns = words(v).into_iter().map(|t| track(t, u)).collect::<Option<_>>()?,
        "grid-auto-flow" => l.grid_auto_flow = match v { "row" => GridAutoFlow::Row, "column" => GridAutoFlow::Column, "dense" | "row dense" => GridAutoFlow::RowDense, _ => return None },
        "grid-column" => l.grid_column = placement(v)?,
        "grid-row" => l.grid_row = placement(v)?,
        "grid-area" => {
            let p: Vec<&str> = v.split('/').collect();
            let at = |a: Option<&&str>, b: Option<&&str>| placement(&format!("{}/{}", a.unwrap_or(&"auto").trim(), b.unwrap_or(&"auto").trim()));
            l.grid_row = at(p.first(), p.get(2))?;
            l.grid_column = at(p.get(1), p.get(3))?;
        }
        "border" | "border-top" | "border-right" | "border-bottom" | "border-left" | "border-block" | "border-inline" => {
            let (mut wd, mut st, mut co) = (3.0 * u.k, Line::None, c.color);
            for w in words(v) {
                if let Some(s) = line_style(w) { st = s } else if let Some(n) = px(w) { wd = n } else { co = color(w, c.color)? }
            }
            if st == Line::None {
                wd = 0.0;
            }
            // Un trait garde au moins un pixel, et tombe sur un nombre entier de pixels.
            let wd = LengthPercentage::length(if wd > 0.0 { wd.floor().max(1.0) } else { 0.0 });
            for (i, on) in [matches!(prop, "border" | "border-top" | "border-block"), matches!(prop, "border" | "border-right" | "border-inline"), matches!(prop, "border" | "border-bottom" | "border-block"), matches!(prop, "border" | "border-left" | "border-inline")].into_iter().enumerate() {
                if on {
                    c.border[i] = (st, co);
                    match i { 0 => l.border.top = wd, 1 => l.border.right = wd, 2 => l.border.bottom = wd, _ => l.border.left = wd }
                }
            }
        }
        "border-color" => {
            let k = words(v).into_iter().map(|w| color(w, c.color)).collect::<Option<Vec<_>>>()?;
            (0..4).for_each(|i| c.border[i].1 = k[match k.len() { 1 => 0, 2 => i % 2, 3 => [0, 1, 2, 1][i], _ => i }]);
        }
        "border-top-color" => c.border[0].1 = color(v, c.color)?,
        "border-style" => { let s = line_style(v)?; c.border.iter_mut().for_each(|b| b.0 = s) }
        "border-top-style" => c.border[0].0 = line_style(v)?,
        "border-width" => { let s = sides(v, u)?; let g = |i: usize| LengthPercentage::length({ let w: f32 = s[i].get(0.0); if w > 0.0 { w.floor().max(1.0) } else { 0.0 } }); l.border = taffy::Rect { top: g(0), right: g(1), bottom: g(2), left: g(3) } }
        "border-top-width" => l.border.top = LengthPercentage::length(px(v)?.floor()),
        "border-collapse" | "border-spacing" => {}
        "border-radius" => {
            let (h, y) = v.split_once('/').unwrap_or((v, v));
            let four = |s: &str| -> Option<[Len; 4]> { let s = sides(s, u)?; Some(s) };
            let (h, y) = (four(h)?, four(y)?);
            c.radius = std::array::from_fn(|i| (h[i].clone(), y[i].clone()));
        }
        "border-top-left-radius" => { let r = length(v, u)?; c.radius[0] = (r.clone(), r) }
        "border-top-right-radius" => { let r = length(v, u)?; c.radius[1] = (r.clone(), r) }
        "border-bottom-right-radius" => { let r = length(v, u)?; c.radius[2] = (r.clone(), r) }
        "border-bottom-left-radius" => { let r = length(v, u)?; c.radius[3] = (r.clone(), r) }
        "background" => return background(c, v, u).then_some(()),
        "background-color" => c.background = color(v, c.color)?,
        "background-image" => c.layers = if v == "none" { Rc::from([]) } else { { // Chaque image reprend la place et la taille de celle du même rang.
            let old = c.layers.clone();
            let at = |i: usize| if old.is_empty() { None } else { Some(&old[i % old.len()]) };
            split(v, ',').into_iter().enumerate().map(|(n, i)| Some(Layer { image: image(i.trim(), u, c.color)?, size: at(n).map_or(BgSize::Auto, |l| l.size.clone()), pos: at(n).map_or((Len::ZERO, Len::ZERO), |l| l.pos.clone()), repeat: at(n).is_none_or(|l| l.repeat) })).collect::<Option<Vec<_>>>()?.into()
        } },
        "background-size" => c.layers = c.layers.iter().map(|l| Layer { size: bg_size(v, u), ..l.clone() }).collect(),
        "background-position" => { let p = split(v, ',').into_iter().map(|p| position(p.trim(), u)).collect::<Option<Vec<_>>>()?; c.layers = c.layers.iter().enumerate().map(|(i, l)| Layer { pos: p[i % p.len()].clone(), ..l.clone() }).collect() }
        "background-repeat" => c.layers = c.layers.iter().map(|l| Layer { repeat: v == "repeat", ..l.clone() }).collect(),
        "background-clip" => {}
        "box-shadow" => c.shadow = shadows(v, u, c.color)?,
        "text-shadow" => c.text_shadow = shadows(v, u, c.color)?,
        "opacity" => c.opacity = ratio(v)?.clamp(0.0, 1.0),
        "visibility" => c.visible = v == "visible",
        "transform" => c.transform = transforms(v, u)?,
        "transform-origin" => { let w = words(v); c.origin = position(&w[..w.len().min(2)].join(" "), u)? }
        "translate" => c.translate = if v == "none" { None } else { let w = words(v); Some((length(w[0], u)?, w.get(1).map_or(Some(Len::ZERO), |y| length(y, u))?)) },
        "rotate" => c.rotate = if v == "none" { 0.0 } else { number(v.trim_end_matches("deg"))? },
        "scale" => { let w = words(v); c.scale = if v == "none" { (1.0, 1.0) } else { (ratio(w[0])?, ratio(w.last()?)?) } }
        "filter" => c.filter = filters(v, u, c.color)?,
        "backdrop-filter" => c.backdrop = filters(v, u, c.color)?,
        "clip-path" => c.clip = clip_path(v, u)?,
        "mask" | "mask-image" => {
            let i = words(v).into_iter().find_map(|w| image(w, u, c.color));
            c.mask = if v == "none" { None } else { Some(Rc::new(Layer { image: i?, size: BgSize::Auto, pos: (Len::ZERO, Len::ZERO), repeat: false })) }
        }
        "-kn-estompe" => c.fade = px(v)?,
        "mix-blend-mode" => c.blend = match v { "multiply" => Blend::Multiply, "screen" | "plus-lighter" => Blend::Screen, _ => Blend::Normal },
        "isolation" => c.isolate = v == "isolate",
        "object-fit" => c.fit = match v { "cover" => Fit::Cover, "contain" => Fit::Contain, _ => Fit::Fill },
        "object-position" => c.fit_at = position(v, u)?,
        "z-index" => c.z = if v == "auto" { None } else { Some(v.parse().ok()?) },
        "outline" => {
            let old = c.outline.map_or(0.0, |o| o.2);
            let (mut w, mut k, mut st) = (0.0, c.color, false);
            for x in words(v) {
                if x == "none" { continue } else if line_style(x).is_some() { st = true } else if let Some(n) = px(x) { w = n } else { k = color(x, c.color)? }
            }
            c.outline = (st && w > 0.0).then_some((w, k, old));
        }
        "outline-offset" => if let Some(o) = &mut c.outline { o.2 = px(v)? },
        "outline-color" => if let Some(o) = &mut c.outline { o.1 = color(v, c.color)? },
        "content" => c.content = Some(if v == "none" || v == "normal" { return { c.content = None; Some(()) } } else { split(v, ' ').into_iter().map(|w| w.trim_matches(['"', '\''])).collect::<String>().into() }),
        "overflow-clip-margin" => c.clip_margin = px(v)?,
        "text-overflow" => c.ellipsis = v == "ellipsis",
        "text-decoration" | "text-decoration-line" => { c.underline = v.contains("underline"); c.struck = v.contains("line-through") }
        "text-decoration-thickness" => c.line_width = if v == "auto" { 0.0 } else { px(v)? },
        "vertical-align" => c.valign = match v { "baseline" => Valign::Baseline, "middle" => Valign::Middle, "top" | "text-top" => Valign::Top, "bottom" | "text-bottom" => Valign::Bottom, v => Valign::Raise(length(v, u)?.get(0.0)) },
        "font-weight" => c.font.weight = weight(v)?,
        "font-stretch" => c.font.width = stretch(v)?,
        "font-style" => c.font.slant = slant(v)?,
        "font-family" => c.font.mono = v.contains("Martian") || v.contains("monospace") && !v.contains("Archivo"),
        "font-variant-numeric" => c.font.tabular = v.contains("tabular"),
        "line-height" => c.line_height = line_height(v, u)?,
        "letter-spacing" => c.spacing = if v == "normal" { 0.0 } else { px(v)? },
        "text-align" => c.align = match v { "left" | "start" => TextAlign::Left, "center" => TextAlign::Center, "right" | "end" => TextAlign::Right, _ => return None },
        "text-wrap" => c.wrap = match v { "balance" => Wrap::Balance, "pretty" => Wrap::Pretty, _ => { if v == "nowrap" { c.space = Space::NoWrap } Wrap::Normal } },
        "white-space" => c.space = match v { "nowrap" => Space::NoWrap, "pre" => Space::Pre, "pre-wrap" | "pre-line" => Space::PreWrap, _ => Space::Normal },
        "overflow-wrap" | "word-break" => c.anywhere = matches!(v, "anywhere" | "break-word" | "break-all"),
        "text-transform" => c.case = if v == "uppercase" { Case::Upper } else { Case::AsIs },
        "fill" => c.fill = if v == "none" { Ink::None } else { Ink::Color(color(v, c.color)?) },
        "stroke" => c.stroke = if v == "none" { Ink::None } else { Ink::Color(color(v, c.color)?) },
        "fill-opacity" => c.fill_opacity = ratio(v)?,
        // Dans un dessin, les longueurs sont dans son propre repère.
        "stroke-width" => c.stroke_width = length(v, &Units { k: 1.0, ..*u })?.get(0.0),
        "stroke-linecap" => c.round_cap = v == "round",
        "stroke-linejoin" => c.round_join = v == "round",
        "stroke-dasharray" => c.dashes = if v == "none" { Rc::from([]) } else { v.split([' ', ',']).filter(|x| !x.is_empty()).map(|x| number(x.trim_end_matches("px"))).collect::<Option<Vec<_>>>()?.into() },
        "stroke-dashoffset" => c.dash_offset = number(v.trim_end_matches("px"))?,
        "accent-color" => c.accent = color(v, c.color)?,
        "vector-effect" => c.fixed_stroke = v == "non-scaling-stroke",
        "text-anchor" => c.anchor = match v { "middle" => TextAlign::Center, "end" => TextAlign::Right, _ => TextAlign::Left },
        "pointer-events" => c.hit = v != "none",
        "container-type" => c.container = if v == "normal" { None } else { Some(c.container.clone().unwrap_or_default()) },
        "container-name" => c.container = Some(v.into()),
        "container" => { let (n, t) = v.split_once('/').unwrap_or((v, "")); c.container = (!t.is_empty()).then(|| n.trim().into()) }
        "animation" => c.animations = if v == "none" { Rc::from([]) } else { split(v, ',').into_iter().map(motion).collect() },
        "animation-delay" => { let t = time(v)?; c.animations = c.animations.iter().map(|m| Motion { delay: t, ..m.clone() }).collect() }
        "animation-duration" => { let t = time(v)?; c.animations = c.animations.iter().map(|m| Motion { ms: t, ..m.clone() }).collect() }
        "animation-name" => c.animations = if v == "none" { Rc::from([]) } else { c.animations.iter().map(|m| Motion { name: v.into(), ..m.clone() }).collect() },
        "animation-direction" => c.animations = c.animations.iter().map(|m| Motion { alternate: v.starts_with("alternate"), reverse: v.ends_with("reverse"), ..m.clone() }).collect(),
        "animation-timing-function" => { let e = ease(v); c.animations = c.animations.iter().map(|m| Motion { ease: e, ..m.clone() }).collect() }
        "animation-iteration-count" => { let n = if v == "infinite" { 0.0 } else { number(v)? }; c.animations = c.animations.iter().map(|m| Motion { count: n, ..m.clone() }).collect() }
        "transition" => c.transitions = if v == "none" { Rc::from([]) } else { split(v, ',').into_iter().map(motion).collect() },
        "transition-duration" | "transition-delay" => {}
        // Sans effet sur l'image, ou propre aux pages.
        "cursor" | "user-select" | "touch-action" | "scrollbar-width" | "scrollbar-color" | "will-change" | "contain" | "list-style" | "caret-color" | "color-scheme" | "resize" | "hyphens" | "backface-visibility" | "transform-style" | "perspective" | "overscroll-behavior" | "scroll-behavior" | "scroll-snap-type" | "scroll-snap-align" | "scroll-margin-top" | "scroll-margin" | "text-underline-offset" | "text-decoration-color" | "appearance" | "counter-reset" | "counter-increment" | "font-feature-settings" | "text-rendering" | "columns" | "break-inside" | "scroll-padding" | "background-attachment" => {}
        p if p.starts_with("-webkit-") => {}
        _ => return None,
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const U: Units = Units { k: 2.0, em: 10.0, ch: 5.0, cqw: 3.0, vw: 1.0, vh: 1.0 };

    #[test]
    fn un_fond_a_deux_dimensions() {
        let size = |v: &str| { let mut c = Computed::root(1.0); assert!(background(&mut c, v, &U)); c.layers[0].size.clone() };
        assert_eq!(size("linear-gradient(red,red) 0 0/300% 50% no-repeat"), BgSize::Size(length("300%", &U), length("50%", &U)));
        assert_eq!(size("linear-gradient(red,red) center/10px no-repeat"), BgSize::Size(length("10px", &U), None));
    }

    #[test]
    fn longueurs() {
        assert_eq!(length("12px", &U), Some(Len::Px(24.0)));
        assert_eq!(length("1.5em", &U), Some(Len::Px(15.0)));
        assert_eq!(length("calc(3px*2 + 1em/2)", &U), Some(Len::Px(17.0)));
        assert_eq!(length("calc(100% - 40px)", &U).unwrap().get(200.0), 120.0);
        assert_eq!(length("calc(var*1)", &U), None);
        assert_eq!(length("clamp(10px,50%,30px)", &U).unwrap().get(100.0), 50.0);
        assert_eq!(length("max(.26em,9px)", &U), Some(Len::Px(18.0)));
        assert_eq!(length("calc(var(--t)/-2)".replace("var(--t)", "8px").as_str(), &U), Some(Len::Px(-8.0)));
    }

    #[test]
    fn couleurs_et_variables() {
        let c = |v| color(v, INK).unwrap().bytes();
        assert_eq!(c("#fff"), [255, 255, 255, 255]);
        assert_eq!(c("rgb(5 7 10/.5)"), [5, 7, 10, 128]);
        assert_eq!(c("rgb(calc(255*.5) calc(255*.5) 0)"), [128, 128, 0, 255]);
        assert_eq!(c("color-mix(in srgb,#ffffff 8%,transparent)"), [255, 255, 255, 20]);
        assert_eq!(c("color-mix(in srgb,#ffffff 50%,#000)"), [128, 128, 128, 255]);
        let v: HashMap<Rc<str>, Rc<str>> = [("--a".into(), "var(--b)".into()), ("--b".into(), "3px".into())].into();
        assert_eq!(resolve_vars("0 var(--a) var(--c,1px)", &v).unwrap(), "0 3px 1px");
        assert_eq!(resolve_vars("var(--c)", &v), None);
    }

    #[test]
    fn la_police_entiere_garde_son_rang() {
        let d = |p: &str, v: &str| Decl { prop: p.into(), value: v.into(), important: false };
        let l = [d("font-weight", "640"), d("font", "400 27px/20px \"Martian Mono\""), d("font-size", "30px")];
        let c = compute(&Computed::root(1.0), |_| {}, &l.iter().collect::<Vec<_>>(), Units { k: 1.0, ..U }, &mut Vec::new());
        assert_eq!((c.font.weight, c.font.size, c.font.mono, c.line_height), (400.0, 30.0, true, LineHeight::Px(20.0)));
        let l = [d("font", "400 27px/1 Archivo"), d("font-weight", "640")];
        let c = compute(&Computed::root(1.0), |_| {}, &l.iter().collect::<Vec<_>>(), Units { k: 1.0, ..U }, &mut Vec::new());
        assert_eq!((c.font.weight, c.font.size), (640.0, 27.0));
    }

    #[test]
    fn ombres_et_degrades() {
        let s = shadows("0 0 0 1px rgb(1 2 3/.5),inset 0 2px 4px #fff", &U, INK).unwrap();
        assert_eq!((s.len(), s[0].spread, s[1].inset, s[1].blur), (2, 2.0, true, 8.0));
        let Some(Image::Linear { angle, stops, .. }) = image("linear-gradient(315deg,transparent 7px,#fff 7.6px)", &U, INK) else { panic!() };
        assert_eq!((angle, stops.len(), stops[1].at.clone()), (315.0, 2, Some(Len::Px(15.2))));
        // Chaque couche a sa place ; `font` remet les chiffres à leur largeur propre.
        let mut c = Computed::root(1.0);
        background(&mut c, "linear-gradient(#000,#fff),linear-gradient(#fff,#000)", &U);
        let up = c.clone();
        apply(&mut c, &up, "background-position", "100% 0,0 0", &U);
        assert_eq!((c.layers[0].pos.0.clone(), c.layers[1].pos.0.clone()), (Len::Pct(1.0), Len::Px(0.0)));
        c.font.tabular = true;
        font(&mut c, "400 15px Archivo", &U, &up);
        assert!(!c.font.tabular);
    }
}
