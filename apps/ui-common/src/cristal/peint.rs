//! Des boîtes à l'image. Un écran devient d'abord une liste de gestes ([`Op`]), chacun avec son cadre et sa signature ;
//! d'une image à l'autre, seuls les cadres dont la signature change sont redessinés ([`Scene::damage`]).

use super::aire;
use super::couches::{self, Couche};
use super::css::Pseudo;
use super::dom::{Dom, Id, NONE};
use super::lettres;
use super::lignes::Item;
use super::mise::{Kind, Page, Screen};
use super::pixels::{blend_row, blur_edges, blur_mask, blur_pix, filter, half, over, stretch, tint_row};
use super::style::{BgSize, Blend, Clip, Computed, Filter, Fit, FontSpec, Image, Ink, Layer, Len, Line, RadialSize, Rgba, Shadow, Stop, TextAlign, Transform as Move};
use super::trait_svg;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use taffy::Overflow;
use tiny_skia::{BlendMode, FillRule, FilterQuality, GradientStop, Mask, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Shader, SpreadMode, Stroke, StrokeDash, Transform};

/// Un cadre en pixels réels, bords compris à gauche et en haut.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Frame {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Frame {
    pub const EMPTY: Frame = Frame { x0: 0, y0: 0, x1: 0, y1: 0 };
    pub fn is_empty(&self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }
    pub fn w(&self) -> i32 {
        (self.x1 - self.x0).max(0)
    }
    pub fn h(&self) -> i32 {
        (self.y1 - self.y0).max(0)
    }
    pub fn cut(&self, o: &Frame) -> Frame {
        let f = Frame { x0: self.x0.max(o.x0), y0: self.y0.max(o.y0), x1: self.x1.min(o.x1), y1: self.y1.min(o.y1) };
        if f.is_empty() { Frame::EMPTY } else { f }
    }
    pub fn join(&self, o: &Frame) -> Frame {
        if self.is_empty() { *o } else if o.is_empty() { *self } else { Frame { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) } }
    }
    pub fn grow(&self, d: i32) -> Frame {
        Frame { x0: self.x0 - d, y0: self.y0 - d, x1: self.x1 + d, y1: self.y1 + d }
    }
    fn of(r: tiny_skia::Rect, pad: f32) -> Frame {
        Frame { x0: (r.left() - pad).floor() as i32, y0: (r.top() - pad).floor() as i32, x1: (r.right() + pad).ceil() as i32, y1: (r.bottom() + pad).ceil() as i32 }
    }
    pub fn area(&self) -> i64 {
        self.w() as i64 * self.h() as i64
    }
}

/// Un rectangle et ses quatre coins (rayons en x et y).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub r: [(f32, f32); 4],
}

impl Round {
    fn plain(&self) -> bool {
        self.r.iter().all(|r| r.0 <= 0.0 || r.1 <= 0.0)
    }
    /// Agrandi (ou rétréci) de `d`, coins compris.
    fn grow(&self, d: f32) -> Round {
        let g = |r: f32| if r <= 0.0 { 0.0 } else { (r + d).max(0.0) };
        Round { x: self.x - d, y: self.y - d, w: (self.w + 2.0 * d).max(0.0), h: (self.h + 2.0 * d).max(0.0), r: self.r.map(|(a, b)| (g(a), g(b))) }
    }
    fn trace(&self, pb: &mut PathBuilder) {
        let Round { x, y, w, h, r } = *self;
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        if self.plain() {
            if let Some(q) = tiny_skia::Rect::from_xywh(x, y, w, h) {
                pb.push_rect(q);
            }
            return;
        }
        const K: f32 = 0.447_715_2;
        let [(ax, ay), (bx, by), (cx, cy), (dx, dy)] = r;
        pb.move_to(x + ax, y);
        pb.line_to(x + w - bx, y);
        pb.cubic_to(x + w - bx * K, y, x + w, y + by * K, x + w, y + by);
        pb.line_to(x + w, y + h - cy);
        pb.cubic_to(x + w, y + h - cy * K, x + w - cx * K, y + h, x + w - cx, y + h);
        pb.line_to(x + dx, y + h);
        pb.cubic_to(x + dx * K, y + h, x, y + h - dy * K, x, y + h - dy);
        pb.line_to(x, y + ay);
        pb.cubic_to(x, y + ay * K, x + ax * K, y, x + ax, y);
        pb.close();
    }
    fn path(&self) -> Option<Path> {
        let mut pb = PathBuilder::new();
        self.trace(&mut pb);
        pb.finish()
    }
}

#[derive(Clone)]
pub enum What {
    /// Une forme pleine : couleur ou dégradé.
    Fill { path: Rc<Path>, ink: Fill, even_odd: bool, sharp: bool },
    Stroke { path: Rc<Path>, color: Rgba, stroke: Stroke },
    /// Un trou dans l'interface (`data-trou`) : ce qui est dessous, le bloc de la carte graphique, se voit là.
    Hole { shape: Rc<Path>, clip: Option<Rc<Path>>, opacity: f32 },
    /// Une image déjà à sa taille, dans une forme.
    Picture { name: Rc<str>, dst: [f32; 4], shape: Rc<Path> },
    Text { font: FontSpec, glyphs: Rc<[(u32, f32, f32)]>, color: Rgba },
    /// L'ombre d'un texte.
    Haze { font: FontSpec, glyphs: Rc<[(u32, f32, f32)]>, color: Rgba, blur: f32 },
    /// L'ombre d'une boîte ; `hole` : ce qu'elle ne recouvre pas.
    Shadow { shape: Round, blur: f32, color: Rgba, hole: Option<Round>, inset: Option<Round> },
    /// Un verre : ce qui est déjà peint dessous, filtré. Sans fond sous l'interface (une session, le bloc), c'est la carte
    /// graphique qui le fait ([`Scene::glass`]).
    Glass { shape: Rc<Path>, filters: Rc<[Filter]> },
    Group(Group),
    /// Ce qui bouge d'un bloc.
    Couche(Couche),
}

#[derive(Clone)]
pub enum Fill {
    Color(Rgba),
    Linear { from: (f32, f32), to: (f32, f32), stops: Rc<[(f32, Rgba)]>, repeat: bool },
    Radial { at: (f32, f32), r: (f32, f32), stops: Rc<[(f32, Rgba)]> },
}

#[derive(Clone)]
pub struct Group {
    pub ops: Rc<[Op]>,
    pub opacity: f32,
    pub clip: Option<Rc<Path>>,
    /// Le découpage est un rectangle posé sur les pixels.
    pub square: bool,
    pub filters: Rc<[Filter]>,
    pub blend: bool,
    pub multiply: bool,
    pub mask: Option<(Fill, Rc<Path>)>,
    pub isolated: bool,
}

impl Default for Group {
    fn default() -> Group {
        Group { ops: Rc::from([]), opacity: 1.0, clip: None, square: false, filters: Rc::from([]), blend: false, multiply: false, mask: None, isolated: false }
    }
}

#[derive(Clone)]
pub struct Op {
    pub frame: Frame,
    pub sig: u64,
    pub t: Transform,
    pub what: What,
}

/// Ce qui répond au pointeur, à la manette et au lecteur d'écran.
#[derive(Clone, Debug)]
pub struct Spot {
    pub node: Id,
    pub rect: [f32; 4],
    /// La partie visible (défilement).
    pub seen: [f32; 4],
}

/// Un verre : le fond qu'il faut flouter sous lui, par la carte graphique ou d'avance.
#[derive(Clone, Debug)]
pub struct Glass {
    pub node: Id,
    pub rect: [f32; 4],
    pub blur: f32,
    pub path: Option<Rc<Path>>,
}

#[derive(Default)]
pub struct Scene {
    pub ops: Vec<Op>,
    pub spots: Vec<Spot>,
    pub glass: Vec<Glass>,
    /// Zones qui défilent : élément, cadre, dépassement en x et y, en pixels réels.
    pub scrolls: Vec<(Id, [f32; 4], (f32, f32))>,
    /// Les éléments qui ont leur couche.
    pub held: HashSet<u64>,
}

/// Une horloge d'animation : ce qu'un élément montre en plus de son style, à cet instant.
pub trait Tweak {
    fn style(&self, node: Id, pseudo: Pseudo, base: &Rc<Computed>) -> Option<Rc<Computed>>;
}
pub struct Still;
impl Tweak for Still {
    fn style(&self, _: Id, _: Pseudo, _: &Rc<Computed>) -> Option<Rc<Computed>> {
        None
    }
}

/// Comment une fenêtre veut son image : les noms de ses éléments ([`super::anime::keys`]), et ce qui bouge d'un bloc.
#[derive(Clone, Copy)]
pub struct Moving<'a> {
    pub window: u64,
    pub keys: &'a [u64],
    /// En mouvement : ce qui bouge a sa couche.
    pub on: bool,
    /// Ce qui l'avait à l'image d'avant la garde.
    pub held: &'a HashSet<u64>,
    /// Les zones qui défilent en ce moment.
    pub rolling: &'a [u64],
}

struct Walk<'a> {
    moving: Moving<'a>,
    d: &'a Dom,
    p: &'a Page,
    screen: Screen,
    tweak: &'a dyn Tweak,
    scene: Scene,
    clip: [f32; 4],
    /// La zone qui défile : son bord haut, son défilement.
    scroller: (f32, f32),
    /// Les trous de l'écran : percés en dernier, à travers tout.
    holes: Vec<(Rc<Path>, Option<Rc<Path>>, f32)>,
    clipping: bool,
}

/// L'écran entier en gestes.
pub fn scene(d: &Dom, p: &Page, screen: Screen, tweak: &dyn Tweak) -> Scene {
    scene_of(d, p, screen, tweak, Moving { window: 0, keys: &[], on: false, held: &HashSet::new(), rolling: &[] })
}

pub fn scene_of(d: &Dom, p: &Page, screen: Screen, tweak: &dyn Tweak, moving: Moving) -> Scene {
    let mut w = Walk { moving, d, p, screen, tweak, scene: Scene::default(), clip: [0.0, 0.0, screen.w, screen.h], scroller: (0.0, 0.0), clipping: false, holes: Vec::new() };
    let mut ops = Vec::new();
    w.boxed(0, Transform::identity(), &mut ops);
    for (shape, clip, opacity) in std::mem::take(&mut w.holes) {
        let frame = frame_of(&shape, Transform::identity(), 0.0);
        let sig = clip.iter().fold(Sig::new(11).path(&shape).f(&[opacity]), |s, c| s.path(c));
        ops.push(Op { frame, sig: sig.0, t: Transform::identity(), what: What::Hole { shape, clip, opacity } });
    }
    w.scene.ops = ops;
    w.scene
}

fn snap(x: f32, y: f32, w: f32, h: f32) -> (f32, f32, f32, f32) {
    let (a, b) = (x.round(), y.round());
    (a, b, (x + w).round() - a, (y + h).round() - b)
}

fn opt(p: Option<Path>) -> Option<Rc<Path>> {
    p.map(Rc::new)
}

fn frame_of(p: &Path, t: Transform, pad: f32) -> Frame {
    p.clone().transform(t).map_or(Frame::EMPTY, |p| Frame::of(p.bounds(), pad))
}

struct Sig(u64);
impl Sig {
    fn new(kind: u8) -> Sig {
        Sig(0xcbf2_9ce4_8422_2325 ^ kind as u64)
    }
    fn f(mut self, v: &[f32]) -> Sig {
        for x in v {
            self.0 = (self.0 ^ x.to_bits() as u64).wrapping_mul(0x0100_0000_01b3).rotate_left(23);
        }
        self
    }
    fn n(mut self, v: u64) -> Sig {
        self.0 = (self.0 ^ v).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29);
        self
    }
    fn c(self, c: Rgba) -> Sig {
        self.f(&[c.r, c.g, c.b, c.a])
    }
    fn path(self, p: &Path) -> Sig {
        let mut s = self.n(p.verbs().len() as u64);
        for q in p.points() {
            s = s.f(&[q.x, q.y]);
        }
        s
    }
    fn s(self, t: &str) -> Sig {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        t.hash(&mut h);
        self.n(h.finish())
    }
    fn fill(self, i: &Fill) -> Sig {
        match i {
            Fill::Color(c) => self.c(*c),
            Fill::Linear { from, to, stops, repeat } => stops.iter().fold(self.n(1 + *repeat as u64).f(&[from.0, from.1, to.0, to.1]), |s, (p, c)| s.f(&[*p]).c(*c)),
            Fill::Radial { at, r, stops } => stops.iter().fold(self.n(3).f(&[at.0, at.1, r.0, r.1]), |s, (p, c)| s.f(&[*p]).c(*c)),
        }
    }
    fn t(self, t: Transform) -> u64 {
        self.f(&[t.sx, t.kx, t.ky, t.sy, t.tx, t.ty]).0
    }
}

pub fn fill_op(out: &mut Vec<Op>, path: Option<Rc<Path>>, ink: Fill, t: Transform, even_odd: bool, sharp: bool) {
    let Some(path) = path else { return };
    if let Fill::Color(c) = &ink && c.a <= 0.0 {
        return;
    }
    let frame = frame_of(&path, t, 0.0);
    let sig = Sig::new(1).path(&path).fill(&ink).n(even_odd as u64).t(t);
    out.push(Op { frame, sig, t, what: What::Fill { path, ink, even_odd, sharp } });
}

/// Un voile seul : son opacité vaut dans sa couleur, sans feuille à part.
fn faded(o: &Op, k: f32) -> Option<Op> {
    let What::Fill { path, ink: Fill::Color(c), even_odd, sharp } = &o.what else { return None };
    let ink = Fill::Color(c.fade(k));
    let sig = Sig::new(1).path(path).fill(&ink).n(*even_odd as u64).t(o.t);
    Some(Op { frame: o.frame, sig, t: o.t, what: What::Fill { path: path.clone(), ink, even_odd: *even_odd, sharp: *sharp } })
}

fn group_op(out: &mut Vec<Op>, g: Group, t: Transform) {
    if g.ops.is_empty() || g.opacity <= 0.0 {
        return;
    }
    if let ([o], true, None, None, false, false) = (&*g.ops, g.filters.is_empty(), &g.clip, &g.mask, g.blend, g.multiply) && let Some(o) = faded(o, g.opacity) {
        return out.push(o);
    }
    let mut f = g.ops.iter().fold(Frame::EMPTY, |f, o| f.join(&o.frame));
    let mut s = g.ops.iter().fold(Sig::new(2), |s, o| s.n(o.sig)).f(&[g.opacity]).n(g.blend as u64 + 2 * g.multiply as u64 + 4 * g.isolated as u64);
    for x in g.filters.iter() {
        s = s.s(&format!("{x:?}"));
        match x {
            Filter::Blur(b) => f = f.grow((b * 3.0).ceil() as i32),
            Filter::Drop(d) => {
                let pad = (d.blur * 3.0).ceil() as i32;
                let (x, y) = (d.x.round() as i32, d.y.round() as i32);
                f = f.join(&Frame { x0: f.x0 + x - pad, y0: f.y0 + y - pad, x1: f.x1 + x + pad, y1: f.y1 + y + pad });
            }
            _ => {}
        }
    }
    if let Some(c) = &g.clip {
        s = s.path(c);
        f = f.cut(&frame_of(c, Transform::identity(), 0.0));
    }
    if let Some((i, p)) = &g.mask {
        s = s.fill(i).path(p);
        f = f.cut(&frame_of(p, Transform::identity(), 0.0));
    }
    if !f.is_empty() {
        out.push(Op { frame: f, sig: s.0, t, what: What::Group(g) });
    }
}

/// Les couleurs d'un dégradé, à leur place : ce que la feuille ne dit pas se répartit, et les passages vers une couleur
/// plus transparente se comptent comme dans un navigateur (couleurs multipliées par leur opacité).
fn spread(stops: &[Stop], len: f32) -> Rc<[(f32, Rgba)]> {
    let n = stops.len();
    let mut at: Vec<Option<f32>> = stops.iter().map(|s| s.at.as_ref().map(|l| if len > 0.0 { l.get(len) / len } else { 0.0 })).collect();
    if n == 0 {
        return Rc::from([]);
    }
    at[0].get_or_insert(0.0);
    at[n - 1].get_or_insert(1.0);
    let mut hi = f32::MIN;
    for a in at.iter_mut().flatten() {
        hi = hi.max(*a);
        *a = hi;
    }
    let mut i = 0;
    while i < n {
        if at[i].is_none() {
            let e = (i..n).find(|j| at[*j].is_some()).unwrap();
            let (a, b) = (at[i - 1].unwrap(), at[e].unwrap());
            for (k, slot) in at.iter_mut().enumerate().take(e).skip(i) {
                *slot = Some(a + (b - a) * (k - i + 1) as f32 / (e - i + 1) as f32);
            }
            i = e;
        }
        i += 1;
    }
    let mut o = Vec::new();
    for i in 0..n {
        let (a, c) = (at[i].unwrap(), stops[i].color);
        if i > 0 {
            let (b, d) = (at[i - 1].unwrap(), stops[i - 1].color);
            if a - b > 1e-5 && (c.a - d.a).abs() > 1e-4 {
                for k in 1..12 {
                    let t = k as f32 / 12.0;
                    o.push((b + (a - b) * t, d.mix(c, t)));
                }
            }
        }
        o.push((a, c));
    }
    // Une extrémité entièrement transparente prend la couleur de sa voisine.
    for i in 0..o.len() {
        if o[i].1.a <= 0.0 {
            let near = (i + 1..o.len()).chain((0..i).rev()).map(|j| o[j].1).find(|c| c.a > 0.0);
            if let Some(c) = near {
                o[i].1 = Rgba { a: 0.0, ..c };
            }
        }
    }
    o.into()
}

fn gradient(i: &Image, x: f32, y: f32, w: f32, h: f32) -> Option<Fill> {
    match i {
        Image::Url(_) => None,
        Image::Linear { angle, corner, stops, repeat } => {
            let a = match corner {
                // Vers un coin : la ligne à mi-chemin passe par les deux autres coins.
                Some((cx, cy)) => (cx * h).atan2(-cy * w),
                None => angle.to_radians(),
            };
            let (s, c) = a.sin_cos();
            let l = (w * s).abs() + (h * c).abs();
            let (mx, my) = (x + w / 2.0, y + h / 2.0);
            let (dx, dy) = (s * l / 2.0, -c * l / 2.0);
            Some(Fill::Linear { from: (mx - dx, my - dy), to: (mx + dx, my + dy), stops: spread(stops, l), repeat: *repeat })
        }
        Image::Radial { shape, at, stops } => {
            let (cx, cy) = (at.0.get(w), at.1.get(h));
            let (l, r, t, b) = (cx.abs(), (w - cx).abs(), cy.abs(), (h - cy).abs());
            let (rx, ry) = match shape {
                RadialSize::Explicit(a, b) => (a.get(w), b.get(h)),
                RadialSize::ClosestSide(false) => (l.min(r), t.min(b)),
                RadialSize::ClosestSide(true) => { let m = l.min(r).min(t).min(b); (m, m) }
                RadialSize::FarthestCorner(true) => { let m = l.max(r).hypot(t.max(b)); (m, m) }
                RadialSize::FarthestCorner(false) => { let k = std::f32::consts::SQRT_2; (l.max(r) * k, t.max(b) * k) }
            };
            Some(Fill::Radial { at: (x + cx, y + cy), r: (rx.max(0.01), ry.max(0.01)), stops: spread(stops, rx) })
        }
    }
}

impl Walk<'_> {
    fn style(&self, i: usize) -> Rc<Computed> {
        let b = &self.p.tree.boxes[i];
        if b.node == NONE { b.style.clone() } else { self.tweak.style(b.node, b.pseudo, &b.style).unwrap_or_else(|| b.style.clone()) }
    }

    fn matrix(&self, s: &Computed, x: f32, y: f32, w: f32, h: f32, t: Transform) -> Transform {
        if !s.moved() {
            return t;
        }
        let (ox, oy) = (x + s.origin.0.get(w), y + s.origin.1.get(h));
        let mut m = Transform::from_translate(ox, oy);
        if let Some((a, b)) = &s.translate {
            m = m.pre_translate(a.get(w), b.get(h));
        }
        if s.rotate != 0.0 {
            m = m.pre_concat(Transform::from_rotate(s.rotate));
        }
        m = m.pre_scale(s.scale.0, s.scale.1);
        for v in s.transform.iter() {
            m = match v {
                Move::Move(a, b) => m.pre_translate(a.get(w), b.get(h)),
                Move::Scale(a, b) => m.pre_scale(*a, *b),
                Move::Rotate(a) => m.pre_concat(Transform::from_rotate(*a)),
                Move::Skew(a, b) => m.pre_concat(Transform::from_skew(a.to_radians().tan(), b.to_radians().tan())),
            };
        }
        t.pre_concat(m.pre_translate(-ox, -oy))
    }

    /// Une boîte et tout ce qu'elle contient.
    fn boxed(&mut self, i: usize, t: Transform, out: &mut Vec<Op>) {
        let b = &self.p.tree.boxes[i];
        let s = self.style(i);
        let (y, h) = (b.y, b.h());
        let mut t = t;
        if s.sticky && self.scroller.1 > 0.0 {
            // Collé au haut de la zone tant que son parent est là.
            let p = &self.p.tree.boxes[b.holder];
            let room = (p.floor() - y - h).max(0.0);
            t = t.pre_translate(0.0, (self.scroller.0 + self.scroller.1 + s.stick_top - y).clamp(0.0, room).round());
        }
        if !(self.moving.on && self.carried(i, &s, t, out)) { self.body(i, &s, t, out) }
    }

    fn key(&self, n: Id, pseudo: Pseudo) -> u64 {
        (self.moving.keys.get(n).copied().unwrap_or(n as u64) ^ pseudo as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
    }

    /// Ce qui bouge d'un bloc devient une couche : dessinée à sa place arrêtée, posée à celle du moment. Faux : rien ne
    /// bouge, ou d'une façon qu'une couche ne sait pas suivre (une rotation, un filtre).
    fn carried(&mut self, i: usize, s: &Rc<Computed>, t: Transform, out: &mut Vec<Op>) -> bool {
        let b = &self.p.tree.boxes[i];
        if b.node == NONE { return false }
        let base = &b.style;
        let cut = s.clip != base.clip;
        let moves = !Rc::ptr_eq(s, base) && (cut || s.opacity != base.opacity || s.translate != base.translate || s.transform != base.transform || s.rotate != base.rotate || s.scale != base.scale);
        let key = self.key(b.node, b.pseudo);
        let kept = self.moving.held.contains(&key);
        if !moves && !kept || !s.filter.is_empty() || !base.filter.is_empty() || s.blend != Blend::Normal || s.mask.is_some() { return false }
        if kept { self.scene.held.insert(key); }
        if s.opacity <= 0.0 { return false }
        let (x, y, w, h) = (b.x, b.y, b.w(), b.h());
        let calm = Rc::new(Computed { translate: base.translate.clone(), transform: base.transform.clone(), rotate: base.rotate, scale: base.scale, opacity: 1.0, clip: if cut { None } else { base.clip.clone() }, ..(**s).clone() });
        let (now, rest) = (self.matrix(s, x, y, w, h, t), self.matrix(&calm, x, y, w, h, t));
        let Some(mut m) = rest.invert().map(|r| now.pre_concat(r)) else { return false };
        let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
        if !near(m.kx, 0.0) || !near(m.ky, 0.0) || !(0.2..5.0).contains(&m.sx) || !(0.2..5.0).contains(&m.sy) { return false }
        (m.kx, m.ky) = (0.0, 0.0);
        // Un déplacement se pose au pixel : moins d'un pixel plus loin, rien n'a changé.
        if near(m.sx, 1.0) && near(m.sy, 1.0) { m = Transform::from_translate((now.tx - rest.tx).round(), (now.ty - rest.ty).round()) }
        let clip = if cut { match s.clip.as_deref().map(|c| self.clipped(c, x, y, w, h, now)) { Some(None) => return true, c => c.flatten() } } else { None };
        let plain = couches::slides(&m) && s.opacity >= 1.0 && clip.is_none();
        self.couche(key, false, m, s.opacity, clip, plain, out, |me, held| me.body(i, &calm, t, held))
    }

    /// Une couche et ce qu'elle contient, dessiné par `f` dans son repère. Faux : elle regarde dessous, et `plain` dit
    /// qu'elle ne peut pas alors être posée ainsi.
    #[allow(clippy::too_many_arguments)]
    fn couche(&mut self, key: u64, still: bool, m: Transform, opacity: f32, clip: Option<Rc<Path>>, plain: bool, out: &mut Vec<Op>, f: impl FnOnce(&mut Self, &mut Vec<Op>)) -> bool {
        let Some(back) = m.invert() else { return false };
        let from = (self.scene.spots.len(), self.scene.glass.len(), self.scene.scrolls.len(), self.holes.len());
        let seen = self.clip;
        self.clip = mapped(back, seen);
        let mut held = Vec::new();
        f(self, &mut held);
        let view = std::mem::replace(&mut self.clip, seen);
        let flat = couches::looks_under(&held);
        if flat && !plain || !held.is_empty() && held.iter().all(leans) {
            self.scene.spots.truncate(from.0);
            self.scene.glass.truncate(from.1);
            self.scene.scrolls.truncate(from.2);
            self.holes.truncate(from.3);
            return false;
        }
        let there = |p: &Rc<Path>| (**p).clone().transform(m).map(Rc::new);
        for s in &mut self.scene.spots[from.0..] { (s.rect, s.seen) = (mapped(m, s.rect), meet(mapped(m, s.seen), seen)) }
        for g in &mut self.scene.glass[from.1..] { (g.rect, g.path) = (mapped(m, g.rect), g.path.as_ref().and_then(there)) }
        for z in &mut self.scene.scrolls[from.2..] { z.1 = meet(mapped(m, z.1), seen) }
        for h in &mut self.holes[from.3..] {
            if let Some(p) = there(&h.0) { h.0 = p }
            (h.1, h.2) = (h.1.as_ref().and_then(there).or_else(|| clip.clone()), h.2 * opacity);
        }
        if let ([o], None) = (&held[..], &clip) && couches::slides(&m) && m.tx == 0.0 && m.ty == 0.0 && let Some(o) = faded(o, opacity) {
            out.push(o);
            return true;
        }
        if !still { self.scene.held.insert(key); }
        let full = held.iter().fold(Frame::EMPTY, |f, o| f.join(&o.frame));
        if full.is_empty() { return true }
        // Un bord vide : étirée, elle ne laisse pas de traînée.
        let full = full.grow(1);
        let need = full.cut(&Frame { x0: view[0].floor() as i32 - 1, y0: view[1].floor() as i32 - 1, x1: (view[0] + view[2]).ceil() as i32 + 1, y1: (view[1] + view[3]).ceil() as i32 + 1 });
        let screen = Frame { x0: seen[0].floor() as i32, y0: seen[1].floor() as i32, x1: (seen[0] + seen[2]).ceil() as i32, y1: (seen[1] + seen[3]).ceil() as i32 };
        let mut frame = couches::map(&m, &need).cut(&screen);
        if let Some(c) = &clip { frame = frame.cut(&frame_of(c, Transform::identity(), 0.0)) }
        if frame.is_empty() { return true }
        let sig = clip.iter().fold(held.iter().fold(Sig::new(12).n(key), |s, o| s.n(o.sig)).f(&[opacity]), |s, c| s.path(c)).t(m);
        out.push(Op { frame, sig, t: Transform::identity(), what: What::Couche(Couche { id: (self.moving.window, key), ops: held.into(), m, opacity, clip, need, full, flat, still }) });
        true
    }

    fn body(&mut self, i: usize, s: &Rc<Computed>, t: Transform, out: &mut Vec<Op>) {
        let b = &self.p.tree.boxes[i];
        let (x, y, w, h) = (b.x, b.y, b.w(), b.h());
        let t = self.matrix(s, x, y, w, h, t);
        let clips = s.lay.overflow.x != Overflow::Visible || s.lay.overflow.y != Overflow::Visible;
        let grouped = s.opacity < 1.0 || !s.filter.is_empty() || s.clip.is_some() || s.mask.is_some() || self.fading(i, s) > 0.0 || s.blend != Blend::Normal || s.isolate && self.blends(i);
        if s.visible && s.opacity > 0.0 {
            self.pane(i, s, t, out);
        }
        let before = self.holes.len();
        if s.visible && b.node != NONE && b.pseudo == Pseudo::None && self.d.nodes[b.node].attr("data-trou").is_some() {
            let (x, y, w, h) = snap(x, y, w, h);
            let r = Round { x, y, w, h, r: self.radii(s, w, h) };
            if let Some(p) = opt(r.path().and_then(|p| p.transform(t))) { self.holes.push((p, None, 1.0)) }
        }
        let mut inner = Vec::new();
        let into: &mut Vec<Op> = if grouped { &mut inner } else { out };
        if s.visible {
            self.ground(i, s, t, into);
        }
        let kept = self.clip;
        if clips && !b.kids.is_empty() | b.lines.is_some() {
            let mut held = Vec::new();
            let bd = &b.layout.border;
            let (cx, cy, cw, ch) = snap(x + bd.left, y + bd.top, w - bd.left - bd.right, h - bd.top - bd.bottom);
            let r = self.radii(s, w, h);
            let r = Round { x: cx, y: cy, w: cw, h: ch, r: [(r[0].0 - bd.left, r[0].1 - bd.top), (r[1].0 - bd.right, r[1].1 - bd.top), (r[2].0 - bd.right, r[2].1 - bd.bottom), (r[3].0 - bd.left, r[3].1 - bd.bottom)].map(|(a, b)| (a.max(0.0), b.max(0.0))) };
            let m = if s.lay.overflow.x == Overflow::Clip { s.clip_margin } else { 0.0 };
            let (r, cx, cy, cw, ch) = if m > 0.0 { (r.grow(m), cx - m, cy - m, cw + 2.0 * m, ch + 2.0 * m) } else { (r, cx, cy, cw, ch) };
            let (sx, sy) = self.scroll(i);
            let seen = mapped(t, [cx, cy, cw, ch]);
            self.clip = meet(self.clip, seen);
            if b.node != NONE && (s.lay.overflow.x == Overflow::Scroll || s.lay.overflow.y == Overflow::Scroll) {
                self.scene.scrolls.push((b.node, seen, b.reach()));
            }
            let outer = std::mem::replace(&mut self.scroller, (cy + b.layout.padding.top, sy));
            let straight = t.sx == 1.0 && t.sy == 1.0 && t.kx == 0.0 && t.ky == 0.0 && t.tx.fract() == 0.0 && t.ty.fract() == 0.0;
            let reach = b.reach();
            let scrolls = s.lay.overflow.x == Overflow::Scroll || s.lay.overflow.y == Overflow::Scroll;
            if straight && scrolls && b.node != NONE && (reach.0 > 0.0 || reach.1 > 0.0) {
                // Ce qui défile garde son propre repère : le défilement, entier, n'y change rien.
                let key = self.key(b.node, b.pseudo) ^ 1;
                let still = !self.moving.held.contains(&key) && !self.moving.rolling.contains(&self.moving.keys.get(b.node).copied().unwrap_or(0));
                self.couche(key, still, Transform::from_translate(-sx, -sy), 1.0, None, true, &mut held, |me, held| me.content(i, s, t, held));
            } else {
                self.content(i, s, t.pre_translate(-sx, -sy), &mut held);
            }
            self.scroller = outer;
            // Rien ne dépasse des coins : le découpage ne servirait à rien.
            let edge = Frame { x0: cx as i32, y0: cy as i32, x1: (cx + cw) as i32, y1: (cy + ch) as i32 };
            let big = r.r.iter().fold(0f32, |m, v| m.max(v.0).max(v.1));
            let safe = Frame { x0: edge.x0 + t.tx as i32, y0: edge.y0 + t.ty as i32, x1: edge.x1 + t.tx as i32, y1: edge.y1 + t.ty as i32 };
            let within = straight && held.iter().all(|o| o.frame.is_empty() || o.frame.x0 >= safe.x0 && o.frame.x1 <= safe.x1 && o.frame.y0 >= safe.y0 && o.frame.y1 <= safe.y1 && corner_free(&o.frame, &safe, big));
            if within {
                into.append(&mut held);
            } else if let Some(p) = r.path().and_then(|p| p.transform(t)) {
                group_op(into, Group { ops: held.into(), opacity: 1.0, clip: Some(Rc::new(p)), square: straight && r.plain(), ..Group::default() }, Transform::identity());
            }
        } else {
            self.content(i, s, t, into);
        }
        self.clip = kept;
        if s.visible && let Some((ow, c, off)) = s.outline {
            let (x, y, w, h) = snap(x, y, w, h);
            let base = Round { x, y, w, h, r: self.radii(s, w, h) };
            let (a, b) = (base.grow(off + ow), base.grow(off));
            fill_op(into, ring(&a, &b), Fill::Color(c), t, true, false);
        }
        if !grouped {
            return;
        }
        let path = |r: Round| r.path().and_then(|p| p.transform(t)).map(Rc::new);
        let clip = s.clip.as_deref().map(|c| self.clipped(c, x, y, w, h, t));
        let clip = match clip { Some(None) if matches!(s.clip.as_deref(), Some(Clip::Polygon(_))) => return, c => c.flatten() };
        if matches!(s.clip.as_deref(), Some(Clip::Inset(..))) && clip.is_none() {
            return;
        }
        for h in &mut self.holes[before..] {
            (h.1, h.2) = (h.1.take().or_else(|| clip.clone()), h.2 * s.opacity);
        }
        let fade = self.fading(i, s);
        let faded = (fade > 0.0).then(|| Image::Linear { angle: 180.0, corner: None, repeat: false, stops: vec![Stop { color: Rgba::hex(0), at: Some(Len::Px(h - fade)) }, Stop { color: Rgba::CLEAR, at: Some(Len::Px(h)) }] });
        let mask = s.mask.as_deref().map(|l| &l.image).or(faded.as_ref()).and_then(|l| Some((gradient(l, x, y, w, h)?, path(Round { x, y, w, h, r: [(0.0, 0.0); 4] })?)));
        group_op(out, Group { ops: inner.into(), opacity: s.opacity, clip, square: false, filters: s.filter.clone(), blend: s.blend != Blend::Normal, multiply: s.blend == Blend::Multiply, mask, isolated: true }, t);
    }

    /// Le verre d'un élément : peint avant son groupe, qui, lui, part d'une feuille vide.
    fn pane(&mut self, i: usize, s: &Rc<Computed>, t: Transform, out: &mut Vec<Op>) {
        let b = &self.p.tree.boxes[i];
        let (fx, fy, fw, fh) = (b.x, b.y, b.w(), b.h());
        let (x, y, w, h) = snap(fx, fy, fw, fh);
        let shape = Round { x, y, w, h, r: self.radii(s, w, h) };
        if !s.backdrop.is_empty() {
            let blur = s.backdrop.iter().map(|f| if let Filter::Blur(b) = f { *b } else { 0.0 }).fold(0.0, f32::max);
            // Le découpage de l'élément vaut aussi pour son verre.
            let cut = s.clip.as_deref().and_then(|c| if let (Clip::Polygon(q), false) = (c, shape.plain()) { opt(rounded_cut(&shape, &q.iter().map(|(a, b)| (fx + a.get(fw), fy + b.get(fh))).collect::<Vec<_>>()).and_then(|p| p.transform(t))) } else { self.clipped(c, fx, fy, fw, fh, t) }).or_else(|| opt(shape.path().and_then(|p| p.transform(t))));
            self.scene.glass.push(Glass { node: b.node, rect: mapped(t, [x, y, w, h]), blur, path: cut.clone() });
            if let Some(p) = cut {
                let frame = frame_of(&p, Transform::identity(), 0.0);
                let sig = s.backdrop.iter().fold(Sig::new(8).path(&p), |g, f| g.s(&format!("{f:?}"))).0;
                out.push(Op { frame, sig, t: Transform::identity(), what: What::Glass { shape: p, filters: s.backdrop.clone() } });
            }
        }
    }

    fn clipped(&self, c: &Clip, x: f32, y: f32, w: f32, h: f32, t: Transform) -> Option<Rc<Path>> {
        match c {
            Clip::Polygon(p) => {
                let mut pb = PathBuilder::new();
                for (n, (a, b)) in p.iter().enumerate() {
                    let q = (x + a.get(w), y + b.get(h));
                    if n == 0 { pb.move_to(q.0, q.1) } else { pb.line_to(q.0, q.1) }
                }
                pb.close();
                opt(pb.finish().and_then(|p| p.transform(t)))
            }
            Clip::Inset(v, r) => { let r = r.get(w); opt(Round { x: x + v[3].get(w), y: y + v[0].get(h), w: w - v[1].get(w) - v[3].get(w), h: h - v[0].get(h) - v[2].get(h), r: [(r, r); 4] }.path().and_then(|p| p.transform(t))) }
        }
    }

    /// Un enfant se mélange-t-il à son fond ? Sinon, isoler ne change rien.
    fn blends(&self, i: usize) -> bool {
        self.p.tree.boxes[i].kids.iter().any(|k| self.p.tree.boxes[*k].style.blend != Blend::Normal || self.blends(*k))
    }

    fn scroll(&self, i: usize) -> (f32, f32) {
        let b = &self.p.tree.boxes[i];
        if b.node == NONE {
            return (0.0, 0.0);
        }
        let g = |a: &str| self.d.nodes[b.node].attr(a).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0) * self.screen.k;
        let (mx, my) = b.reach();
        (g("data-gauche").clamp(0.0, mx.max(0.0)).round(), g("data-haut").clamp(0.0, my.max(0.0)).round())
    }

    /// La hauteur estompée en bas d'une zone : entière jusqu'à 85 % du chemin, puis nulle à la fin. Rien à lire : rien.
    fn fading(&self, i: usize, s: &Computed) -> f32 {
        if s.fade <= 0.0 { return 0.0 }
        let over = self.p.tree.boxes[i].reach().1;
        if over < 1.0 { return 0.0 }
        s.fade * ((1.0 - self.scroll(i).1 / over) / 0.15).clamp(0.0, 1.0)
    }

    fn radii(&self, s: &Computed, w: f32, h: f32) -> [(f32, f32); 4] {
        let mut r: [(f32, f32); 4] = std::array::from_fn(|i| (s.radius[i].0.get(w).max(0.0), s.radius[i].1.get(h).max(0.0)));
        // Des rayons trop grands se réduisent ensemble.
        let k = [(r[0].0 + r[1].0, w), (r[3].0 + r[2].0, w), (r[0].1 + r[3].1, h), (r[1].1 + r[2].1, h)].iter().filter(|(a, _)| *a > 0.0).map(|(a, b)| b / a).fold(1.0f32, f32::min);
        if k < 1.0 {
            r = r.map(|(a, b)| (a * k, b * k));
        }
        r
    }

    /// Ombres, fond, bords.
    fn ground(&mut self, i: usize, s: &Rc<Computed>, t: Transform, out: &mut Vec<Op>) {
        let b = &self.p.tree.boxes[i];
        let (fx, fy, fw, fh) = (b.x, b.y, b.w(), b.h());
        if b.node != NONE && b.pseudo == Pseudo::None {
            let n = &self.d.nodes[b.node];
            if s.hit && (n.attr("data-a").is_some() || n.attr("role").is_some() || matches!(n.tag.as_str(), "button" | "input" | "h1" | "h2" | "h3" | "a")) {
                let rect = mapped(t, [fx, fy, fw, fh]);
                self.scene.spots.push(Spot { node: b.node, rect, seen: meet(rect, self.clip) });
            }
        }
        let (x, y, w, h) = snap(fx, fy, fw, fh);
        let shape = Round { x, y, w, h, r: self.radii(s, w, h) };
        for sh in s.shadow.iter().rev().filter(|v| !v.inset) {
            shadow(out, &shape, sh, t, false);
        }
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let bd = b.layout.border;
        let edged = s.border.iter().any(|b| b.0 != Line::None && b.1.a > 0.0) && bd.left + bd.right + bd.top + bd.bottom > 0.0;
        let path = opt(shape.path());
        fill_op(out, path.clone(), Fill::Color(s.background), t, false, shape.plain());
        for l in s.layers.iter().rev() {
            self.layer(l, &shape, &path, t, out);
        }
        if let Kind::Picture(..) = b.kind {
            self.picture(i, s, t, out);
        }
        if let Kind::Check(on) = b.kind {
            self.check(on, s, &Round { x, y, w, h, r: [(0.0, 0.0); 4] }, t, out);
        }
        if let Kind::Slider(track, thumb) = &b.kind {
            self.slider(i, track, thumb, t, out);
        }
        for sh in s.shadow.iter().rev().filter(|v| v.inset) {
            let hole = Round { x: x + bd.left, y: y + bd.top, w: w - bd.left - bd.right, h: h - bd.top - bd.bottom, r: shape.r };
            shadow(out, &hole, sh, t, true);
        }
        if edged {
            self.border(s, &shape, [bd.top, bd.right, bd.bottom, bd.left], t, out);
        }
    }

    /// Une case à cocher, comme la dessine un navigateur : 13 points, deux de rayon, la coche à la même échelle.
    fn check(&self, on: bool, s: &Computed, o: &Round, t: Transform, out: &mut Vec<Op>) {
        let k = o.w.min(o.h) / 13.0;
        let r = Round { r: [(2.0 * k, 2.0 * k); 4], ..*o };
        if !on {
            fill_op(out, ring(&r, &r.grow(-k)), Fill::Color(Rgba::hex(0x767676)), t, true, false);
            return;
        }
        fill_op(out, opt(r.path()), Fill::Color(s.accent), t, false, false);
        let mut pb = PathBuilder::new();
        pb.move_to(o.x + 3.2 * k, o.y + 6.9 * k);
        pb.line_to(o.x + 5.4 * k, o.y + 9.2 * k);
        pb.line_to(o.x + 9.9 * k, o.y + 3.7 * k);
        if let Some(p) = opt(pb.finish()) {
            stroke_op(out, p, Rgba::hex(0xFFFFFF), Stroke { width: 1.9 * k, ..Stroke::default() }, t);
        }
    }

    /// Un curseur : sa piste, puis son bouton à la place de sa valeur.
    fn slider(&self, i: usize, track: &Rc<Computed>, thumb: &Rc<Computed>, t: Transform, out: &mut Vec<Op>) {
        let b = &self.p.tree.boxes[i];
        let l = &b.layout;
        let (x, y, (w, h)) = (b.x + l.border.left + l.padding.left, b.y + l.border.top + l.padding.top, b.content());
        let n = &self.d.nodes[b.node];
        let g = |a: &str, d: f32| n.attr(a).and_then(|v| v.parse::<f32>().ok()).unwrap_or(d);
        let (lo, hi) = (g("min", 0.0), g("max", 100.0));
        let part = ((g("data-valeur", g("value", lo)) - lo) / (hi - lo).max(1e-6)).clamp(0.0, 1.0);
        let size = |s: &Computed, d: (f32, f32)| {
            let v = |v: taffy::Dimension, d: f32| { let v = v.into_raw(); if v.is_auto() { d } else { v.value() } };
            (v(s.lay.size.width, d.0), v(s.lay.size.height, d.1))
        };
        let mut one = |s: &Rc<Computed>, x: f32, y: f32, w: f32, h: f32| {
            let (x, y, w, h) = snap(x, y, w, h);
            let o = Round { x, y, w, h, r: self.radii(s, w, h) };
            s.shadow.iter().rev().filter(|v| !v.inset).for_each(|v| shadow(out, &o, v, t, false));
            let p = opt(o.path());
            fill_op(out, p.clone(), Fill::Color(s.background), t, false, o.plain());
            s.layers.iter().rev().for_each(|l| self.layer(l, &o, &p, t, out));
            s.shadow.iter().rev().filter(|v| v.inset).for_each(|v| shadow(out, &o, v, t, true));
        };
        let (_, th) = size(track, (w, h));
        let top = y + (h - th) / 2.0;
        one(track, x, top, w, th);
        let (bw, bh) = size(thumb, (16.0, 16.0));
        let m = thumb.lay.margin.top.into_raw();
        one(thumb, x + (w - bw) * part, if m.is_auto() || m.value() == 0.0 { y + (h - bh) / 2.0 } else { top + m.value() }, bw, bh);
    }

    fn border(&self, s: &Computed, o: &Round, bw: [f32; 4], t: Transform, out: &mut Vec<Op>) {
        let same = s.border.iter().all(|b| *b == s.border[0]) && bw.iter().all(|w| *w == bw[0]);
        if same && s.border[0].0 == Line::Solid {
            fill_op(out, ring(o, &o.grow(-bw[0])), Fill::Color(s.border[0].1), t, true, false);
            return;
        }
        if same && s.border[0].0 != Line::None {
            // Des tirets, comme les trace un navigateur : deux épaisseurs pleines, une à deux vides.
            let m = o.grow(-bw[0] / 2.0);
            let (l, dot) = (m.path().map_or(0.0, |p| measure(&p)), s.border[0].0 == Line::Dotted);
            let on = if dot { 0.01 } else { bw[0] * if bw[0] >= 3.0 { 2.0 } else { 3.0 } };
            let gap = if dot { bw[0] * 2.0 } else { bw[0] * if bw[0] >= 3.0 { 1.0 } else { 2.0 } };
            let n = (l / (on + gap)).round().max(1.0);
            let k = l / n / (on + gap);
            if let Some(p) = opt(m.path()) {
                let stroke = Stroke { width: bw[0], dash: StrokeDash::new(vec![on * k, gap * k], 0.0), line_cap: if dot { tiny_skia::LineCap::Round } else { tiny_skia::LineCap::Butt }, ..Stroke::default() };
                stroke_op(out, p, s.border[0].1, stroke, t);
            }
            return;
        }
        let (x, y, w, h) = (o.x, o.y, o.w, o.h);
        // Des bords épais et de couleurs différentes se rejoignent en biais : sans rien dedans, ce sont des triangles.
        if o.plain() && bw.iter().all(|b| *b > 1.0) && s.border.iter().all(|b| b.0 == Line::Solid) {
            let (a, b) = ([(x, y), (x + w, y), (x + w, y + h), (x, y + h)], [(x + bw[3], y + bw[0]), (x + w - bw[1], y + bw[0]), (x + w - bw[1], y + h - bw[2]), (x + bw[3], y + h - bw[2])]);
            let mut done = [false; 4];
            for i in 0..4 {
                if done[i] { continue }
                let mut pb = PathBuilder::new();
                // Deux côtés de même couleur se dessinent ensemble : pas de couture entre eux.
                for j in (i..4).filter(|j| s.border[*j].1 == s.border[i].1) {
                    done[j] = true;
                    let n = (j + 1) % 4;
                    pb.move_to(a[j].0, a[j].1);
                    for p in [a[n], b[n], b[j]] { pb.line_to(p.0, p.1) }
                    pb.close();
                }
                fill_op(out, opt(pb.finish()), Fill::Color(s.border[i].1), t, false, false);
            }
            return;
        }
        for (i, r) in [[x, y, w, bw[0]], [x + w - bw[1], y, bw[1], h], [x, y + h - bw[2], w, bw[2]], [x, y, bw[3], h]].into_iter().enumerate() {
            let (line, c) = s.border[i];
            if line == Line::None || r[2] <= 0.0 || r[3] <= 0.0 {
                continue;
            }
            if line != Line::Solid {
                let across = i % 2 == 0;
                let mut pb = PathBuilder::new();
                if across { pb.move_to(r[0], r[1] + r[3] / 2.0); pb.line_to(r[0] + r[2], r[1] + r[3] / 2.0) } else { pb.move_to(r[0] + r[2] / 2.0, r[1]); pb.line_to(r[0] + r[2] / 2.0, r[1] + r[3]) }
                if let Some(p) = opt(pb.finish()) {
                    // Le vide s'ajuste pour que le trait commence et finisse par un tiret, comme dans un navigateur.
                    let b = bw[i];
                    let (on, gap) = if b >= 3.0 { (b * 2.0, b) } else { (b * 3.0, b * 2.0) };
                    let l = if across { r[2] } else { r[3] };
                    let n = ((l + gap) / (on + gap)).floor();
                    let (few, many) = ((l - n * on) / (n - 1.0), (l - (n + 1.0) * on) / n);
                    let gap = if n < 2.0 { gap } else if many <= 0.0 || (few - gap).abs() < (many - gap).abs() { few } else { many };
                    stroke_op(out, p, c, Stroke { width: b, dash: StrokeDash::new(vec![on, gap], 0.0), ..Stroke::default() }, t);
                }
                continue;
            }
            // Un trait plus fin qu'un pixel (écran réduit) garde sa légèreté : un pixel, plus clair.
            let c = if bw[i] <= 1.0 && self.screen.k < 1.0 { Rgba { a: c.a * self.screen.k.sqrt(), ..c } } else { c };
            // Un seul bord, ou des bords droits : un rectangle posé sur les pixels, découpé par les coins ronds.
            let q = opt(tiny_skia::Rect::from_xywh(r[0], r[1], r[2], r[3]).map(PathBuilder::from_rect));
            if o.plain() {
                fill_op(out, q, Fill::Color(c), t, false, true);
            } else {
                let mut inner = Vec::new();
                fill_op(&mut inner, q, Fill::Color(c), t, false, true);
                group_op(out, Group { ops: inner.into(), opacity: 1.0, clip: o.path().and_then(|p| p.transform(t)).map(Rc::new), ..Group::default() }, t);
            }
        }
    }

    fn layer(&self, l: &Layer, o: &Round, path: &Option<Rc<Path>>, t: Transform, out: &mut Vec<Op>) {
        let natural = if let Image::Url(u) = &l.image { size_of(u).map(|(w, h)| (w as f32 * self.screen.k, h as f32 * self.screen.k)) } else { None };
        let (w, h) = match (&l.size, natural) {
            (BgSize::Size(a, b), n) => {
                let r = n.map_or(o.w / o.h.max(0.01), |(w, h)| w / h.max(0.01));
                match (a, b) {
                    (Some(a), Some(b)) => (a.get(o.w), b.get(o.h)),
                    (Some(a), None) => (a.get(o.w), if n.is_some() { a.get(o.w) / r } else { o.h }),
                    (None, Some(b)) => (if n.is_some() { b.get(o.h) * r } else { o.w }, b.get(o.h)),
                    _ => n.unwrap_or((o.w, o.h)),
                }
            }
            (BgSize::Cover, Some((w, h))) => { let k = (o.w / w).max(o.h / h); (w * k, h * k) }
            (BgSize::Contain, Some((w, h))) => { // Le côté qui ne remplit pas tombe sur un pixel entier.
                let k = (o.w / w).min(o.h / h); ((w * k).round().max(1.0), (h * k).round().max(1.0)) }
            (_, Some(n)) => n,
            _ => (o.w, o.h),
        };
        let (dx, dy) = (l.pos.0.get(o.w - w), l.pos.1.get(o.h - h));
        // Plus grande que son cadre et sans répétition, une image se décale au pixel.
        let set = |d: f32| if d < 0.0 && !l.repeat { d.round() } else { d };
        let (dx, dy) = if l.size == BgSize::Contain { (dx.round(), dy.round()) } else { (set(dx), set(dy)) };
        let one = |x: f32, y: f32, out: &mut Vec<Op>| {
            if let Image::Url(u) = &l.image {
                if let Some(p) = path {
                    picture_op(out, u.clone(), [o.x + x, o.y + y, w, h], p.clone(), t);
                }
            } else if let Some(g) = gradient(&l.image, o.x + x, o.y + y, w, h) {
                let whole = (w - o.w).abs() < 0.5 && (h - o.h).abs() < 0.5 && x.abs() < 0.5 && y.abs() < 0.5;
                let covers = x <= 0.0 && y <= 0.0 && x + w >= o.w && y + h >= o.h;
                let inside = x >= 0.0 && y >= 0.0 && x + w <= o.w && y + h <= o.h;
                let tile = || opt(Round { x: o.x + x, y: o.y + y, w, h, r: [(0.0, 0.0); 4] }.path());
                if whole || covers || path.is_none() { fill_op(out, path.clone(), g, t, false, o.plain()) } else if inside { fill_op(out, tile(), g, t, false, o.plain()) } else {
                    // Une image qui dépasse sa boîte s'arrête à son bord.
                    let mut held = Vec::new();
                    fill_op(&mut held, tile(), g, t, false, false);
                    group_op(out, Group { ops: held.into(), opacity: 1.0, clip: path.as_ref().and_then(|p| (**p).clone().transform(t)).map(Rc::new), ..Group::default() }, t);
                }
            }
        };
        if l.repeat && w > 0.5 && h > 0.5 && (w < o.w - 0.5 || h < o.h - 0.5) {
            let (mut y, x0) = (dy.rem_euclid(h) - h, dx.rem_euclid(w) - w);
            while y < o.h {
                let mut x = x0;
                while x < o.w {
                    if x + w > 0.0 && y + h > 0.0 {
                        one(x, y, out);
                    }
                    x += w;
                }
                y += h;
            }
        } else {
            one(dx, dy, out);
        }
    }

    fn picture(&mut self, i: usize, s: &Rc<Computed>, t: Transform, out: &mut Vec<Op>) {
        let b = &self.p.tree.boxes[i];
        let l = &b.layout;
        let (x, y, w, h) = (b.x + l.border.left + l.padding.left, b.y + l.border.top + l.padding.top, b.content().0, b.content().1);
        let n = &self.d.nodes[b.node];
        match n.tag.as_str() {
            "svg" => self.drawing(b.node, s, x, y, w, h, t, out),
            "img" => {
                let src: Rc<str> = n.attr("src").unwrap_or("").into();
                let Some((iw, ih)) = size_of(&src) else { return };
                let (sx, sy, sw, sh) = snap(x, y, w, h);
                if sw <= 0.0 || sh <= 0.0 {
                    return;
                }
                let (iw, ih) = (iw as f32, ih as f32);
                let k = match s.fit { Fit::Cover => (w / iw).max(h / ih), Fit::Contain => (w / iw).min(h / ih), Fit::Fill => 0.0 };
                let (dw, dh) = if k > 0.0 { (iw * k, ih * k) } else { (sw, sh) };
                // La place de l'image entière tombe elle aussi sur les pixels.
                let (dx, dy, dw, dh) = snap(x + s.fit_at.0.get(w - dw), y + s.fit_at.1.get(h - dh), dw, dh);
                let dst = [dx, dy, dw, dh];
                let mut shape = Round { x: sx, y: sy, w: sw, h: sh, r: self.radii(s, sw, sh) };
                if s.fit == Fit::Contain {
                    // Entière, elle laisse des bandes : rien ne s'y étire.
                    let (x1, y1) = ((sx + sw).min(dx + dw), (sy + sh).min(dy + dh));
                    (shape.x, shape.y) = (sx.max(dx), sy.max(dy));
                    (shape.w, shape.h) = ((x1 - shape.x).max(0.0), (y1 - shape.y).max(0.0));
                }
                if let Some(p) = opt(shape.path()) {
                    picture_op(out, src, dst, p, t);
                }
            }
            _ => {}
        }
    }

    /// Un dessin SVG.
    #[allow(clippy::too_many_arguments)]
    fn drawing(&mut self, n: Id, s: &Rc<Computed>, x: f32, y: f32, w: f32, h: f32, t: Transform, out: &mut Vec<Op>) {
        let v: Vec<f32> = self.d.nodes[n].attr("viewBox").map(|v| v.split([' ', ',']).filter_map(|n| n.parse().ok()).collect()).unwrap_or_default();
        // Le coin du dessin se pose sur un pixel, comme dans un navigateur ; sa taille ne change pas.
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        // Au 64e près, comme lui : une poussière de calcul ne change pas de pixel.
        let on = |v: f32| ((v * 64.0).round() / 64.0 + 0.001).round();
        let (x, y) = (on(x), on(y));
        let m = if let [vx, vy, vw, vh] = v[..] {
            if self.d.nodes[n].attr("preserveAspectRatio") == Some("none") {
                Transform::from_row(w / vw, 0.0, 0.0, h / vh, x - vx * w / vw, y - vy * h / vh)
            } else {
                // `xMidYMin slice` : le dessin remplit la place, son haut reste en vue.
                let fit = self.d.nodes[n].attr("preserveAspectRatio").unwrap_or("");
                let k = if fit.ends_with("slice") { (w / vw).max(h / vh) } else { (w / vw).min(h / vh) };
                let part = |min: &str, max: &str| if fit.contains(min) { 0.0 } else if fit.contains(max) { 1.0 } else { 0.5 };
                Transform::from_row(k, 0.0, 0.0, k, x + (w - vw * k) * part("xMin", "xMax") - vx * k, y + (h - vh * k) * part("YMin", "YMax") - vy * k)
            }
        } else {
            Transform::from_row(self.screen.k, 0.0, 0.0, self.screen.k, x, y)
        };
        let kids: Vec<Id> = self.d.elements(n).collect();
        // Des coins ronds coupent aussi le dessin.
        let r = self.radii(s, w, h);
        let mut held = Vec::new();
        for k in kids {
            self.shape(k, t.pre_concat(m), &mut held);
        }
        if r.iter().all(|r| r.0 <= 0.0) { out.append(&mut held) } else {
            group_op(out, Group { ops: held.into(), opacity: 1.0, clip: opt(Round { x, y, w, h, r }.path().and_then(|p| p.transform(t))), ..Group::default() }, t);
        }
    }

    fn shape(&mut self, n: Id, t: Transform, out: &mut Vec<Op>) {
        let Some(base) = self.p.styles[n].clone() else { return };
        let s = self.tweak.style(n, Pseudo::None, &base).unwrap_or(base);
        if s.disp == super::style::Disp::None {
            return;
        }
        let x = &self.d.nodes[n];
        let a = |k: &str| x.attr(k).and_then(|v| v.trim_end_matches("px").parse::<f32>().ok()).unwrap_or(0.0);
        let before = t;
        let mut t = t;
        if let Some(m) = x.attr("transform") {
            t = t.pre_concat(svg_matrix(m));
        }
        // Un découpage décrit dans le dessin lui-même.
        if let Some(id) = x.attr("clip-path").and_then(|v| v.strip_prefix("url(#")).and_then(|v| v.strip_suffix(')')) {
            let c = self.d.nodes.iter().position(|n| n.attr("id") == Some(id)).and_then(|n| self.d.elements(n).next());
            let clip = c.and_then(|c| self.d.nodes[c].attr("d")).and_then(trait_svg::path).and_then(|p| p.transform(t)).map(Rc::new);
            if clip.is_some() && !self.clipping {
                self.clipping = true;
                let mut held = Vec::new();
                self.shape(n, before, &mut held);
                self.clipping = false;
                return group_op(out, Group { ops: held.into(), opacity: 1.0, clip, ..Group::default() }, t);
            }
        }
        let points = |p: &str| { let n: Vec<f32> = p.split([' ', ',', '\n']).filter_map(|v| v.parse().ok()).collect(); n.chunks_exact(2).map(|c| (c[0], c[1])).collect::<Vec<_>>() };
        let poly = |p: Vec<(f32, f32)>, close: bool| {
            let mut pb = PathBuilder::new();
            for (i, q) in p.iter().enumerate() { if i == 0 { pb.move_to(q.0, q.1) } else { pb.line_to(q.0, q.1) } }
            if close { pb.close() }
            pb.finish()
        };
        let path = match x.tag.as_str() {
            "path" => x.attr("d").and_then(trait_svg::path),
            "rect" => {
                let r = if x.attr("rx").is_some() { a("rx") } else { a("ry") };
                let (w, h) = (a("width"), a("height"));
                let r = r.min(w / 2.0).min(h / 2.0);
                Round { x: a("x"), y: a("y"), w, h, r: [(r, r); 4] }.path()
            }
            "circle" => PathBuilder::from_circle(a("cx"), a("cy"), a("r")),
            "ellipse" => tiny_skia::Rect::from_xywh(a("cx") - a("rx"), a("cy") - a("ry"), 2.0 * a("rx"), 2.0 * a("ry")).and_then(PathBuilder::from_oval),
            "line" => poly(vec![(a("x1"), a("y1")), (a("x2"), a("y2"))], false),
            "polyline" => x.attr("points").and_then(|p| poly(points(p), false)),
            "polygon" => x.attr("points").and_then(|p| poly(points(p), true)),
            _ => None,
        };
        if s.moved() {
            // Dans un dessin, `px` veut dire « une unité du dessin », et l'origine est celle du dessin.
            let k = 1.0 / self.screen.k;
            let mut m = Transform::identity();
            let (ox, oy) = (s.origin.0.get(0.0) * k, s.origin.1.get(0.0) * k);
            m = m.pre_translate(ox, oy);
            if let Some((a, b)) = &s.translate { m = m.pre_translate(a.get(0.0) * k, b.get(0.0) * k) }
            for v in s.transform.iter() {
                m = match v { Move::Move(a, b) => m.pre_translate(a.get(0.0) * k, b.get(0.0) * k), Move::Scale(a, b) => m.pre_scale(*a, *b), Move::Rotate(a) => m.pre_concat(Transform::from_rotate(*a)), Move::Skew(a, b) => m.pre_concat(Transform::from_skew(a.to_radians().tan(), b.to_radians().tan())) };
            }
            t = t.pre_concat(m.pre_translate(-ox, -oy));
        }
        let mut own = Vec::new();
        if let Some(p) = path.map(Rc::new) && s.visible {
            if let Ink::Color(c) = s.fill && x.tag != "line" {
                fill_op(&mut own, Some(p.clone()), Fill::Color(c.fade(s.fill_opacity)), t, x.attr("fill-rule") == Some("evenodd"), false);
            }
            if let Ink::Color(c) = s.stroke && s.stroke_width > 0.0 {
                let width = s.stroke_width;
                // Un cercle au trait fin se trace à sa taille réelle : ses lignes brisées en dépendent.
                let round = (x.tag == "circle" && t.kx == 0.0 && t.ky == 0.0 && t.sx == t.sy && width * t.sx < 1.0 && s.dashes.is_empty()).then(|| PathBuilder::from_circle(a("cx") * t.sx + t.tx, a("cy") * t.sy + t.ty, a("r") * t.sx)).flatten();
                let (p, t, width) = match round { Some(q) => (Rc::new(q), Transform::identity(), width * t.sx), None => (p, t, width) };
                let dash = if s.dashes.is_empty() { None } else { let mut d = s.dashes.to_vec(); if d.len() % 2 == 1 { d.extend_from_within(..) } StrokeDash::new(dashes(d, x, &p), s.dash_offset * path_scale(x, &p)) };
                let stroke = Stroke { width, line_cap: if s.round_cap { tiny_skia::LineCap::Round } else { tiny_skia::LineCap::Butt }, line_join: if s.round_join { tiny_skia::LineJoin::Round } else { tiny_skia::LineJoin::Miter }, miter_limit: 4.0, dash };
                let fixed = s.fixed_stroke || x.attr("vector-effect") == Some("non-scaling-stroke");
                match if fixed { (*p).clone().transform(t.post_scale(1.0 / self.screen.k, 1.0 / self.screen.k)) } else { None } {
                    // L'épaisseur et les tirets se comptent à l'écran, pas dans le dessin étiré.
                    Some(q) => stroke_op(&mut own, Rc::new(q), c, stroke, Transform::from_scale(self.screen.k, self.screen.k)),
                    None => stroke_op(&mut own, p, c, stroke, t),
                }
            }
        }
        if x.tag == "text" && s.visible {
            let text = self.d.text_of(n);
            let k = 1.0 / self.screen.k;
            let f = FontSpec { size: s.font.size * k, ..s.font };
            let g = lettres::shape(&f, s.spacing != 0.0, text.trim());
            let w: f32 = g.iter().map(|g| g.advance * f.size + s.spacing * k).sum();
            let mut pen = a("x") - match s.anchor { TextAlign::Left => 0.0, TextAlign::Center => w / 2.0, TextAlign::Right => w };
            let mut o = Vec::new();
            for q in g.iter() { o.push((q.code(), pen + q.x * f.size, a("y") - q.y * f.size)); pen += q.advance * f.size + s.spacing * k }
            if let Ink::Color(c) = s.fill { text_op(&mut own, f, o.into(), c, t) }
        }
        let kids: Vec<Id> = self.d.elements(n).collect();
        for k in kids {
            self.shape(k, t, &mut own);
        }
        if s.opacity < 1.0 || !s.filter.is_empty() {
            group_op(out, Group { ops: own.into(), opacity: s.opacity, filters: s.filter.clone(), isolated: true, ..Group::default() }, t);
        } else {
            out.append(&mut own);
        }
    }

    /// Ce que la boîte contient, dans l'ordre du dessin.
    fn content(&mut self, i: usize, s: &Rc<Computed>, t: Transform, out: &mut Vec<Op>) {
        let b = &self.p.tree.boxes[i];
        let kids = b.kids.clone();
        let flex = matches!(b.kind, Kind::Flex | Kind::Grid);
        let mut late: Vec<(i32, usize)> = Vec::new();
        let mut early = Vec::new();
        for &k in &kids {
            let c = self.style(k);
            let z = if c.positioned || flex { c.z } else { None };
            if z.is_some_and(|z| z < 0) {
                early.push((z.unwrap(), k));
            } else if c.positioned || c.stacks() || z.is_some() {
                late.push((z.unwrap_or(0), k));
            } else if let Some(z) = self.p.tree.boxes[k].kids.iter().filter_map(|n| { let c = self.style(*n); c.z.filter(|z| *z > 0 && c.positioned) }).max() {
                // Il ne fait que porter un élément qui passe devant : c'est parmi ses voisins que celui-ci se range.
                late.push((z, k));
            }
        }
        early.sort_by_key(|k| k.0);
        for (_, k) in &early {
            self.boxed(*k, t, out);
        }
        for &k in &kids {
            if !early.iter().chain(&late).any(|(_, x)| *x == k) {
                self.boxed(k, t, out);
            }
        }
        if s.visible {
            self.words(i, t, out);
        }
        late.sort_by_key(|k| k.0);
        for (_, k) in late {
            self.boxed(k, t, out);
        }
    }

    fn words(&mut self, i: usize, t: Transform, out: &mut Vec<Op>) {
        let b = &self.p.tree.boxes[i];
        let (Kind::Flow(f), Some(lines)) = (&b.kind, &b.lines) else { return };
        let l = &b.layout;
        let (x0, y0) = (b.x + l.border.left + l.padding.left, b.y + l.border.top + l.padding.top + b.inset_top);
        // Les fonds des éléments en ligne, puis les lettres.
        for line in &lines.lines {
            let mut open: Vec<(usize, f32)> = Vec::new();
            for p in &line.pieces {
                match &f.items[p.item] {
                    Item::Open { .. } => open.push((p.item, p.x)),
                    Item::Close { .. } => {
                        if let Some((o, x)) = open.pop() {
                            self.inline_ground(&f.items[o], x0 + x, x0 + p.x + p.w, y0 + line.base, t, out);
                        }
                    }
                    _ => {}
                }
            }
            let end = line.pieces.last().map_or(0.0, |p| p.x + p.w);
            for (o, x) in open {
                self.inline_ground(&f.items[o], x0 + x, x0 + end, y0 + line.base, t, out);
            }
        }
        let mut under = vec![(b.style.underline, b.style.struck)];
        for line in &lines.lines {
            for p in &line.pieces {
                match &f.items[p.item] {
                    Item::Open { style, .. } => { let u = *under.last().unwrap(); under.push((style.underline || u.0, style.struck || u.1)) }
                    Item::Close { .. } => { under.pop(); }
                    Item::Text { style, glyphs, node, .. } => {
                        if !style.visible {
                            continue;
                        }
                        let n = *node;
                        let up = if n != NONE { self.d.nodes[n].parent } else { NONE };
                        let style = if up != NONE && self.d.nodes[n].is_text() { self.tweak.style(up, Pseudo::None, style).unwrap_or_else(|| style.clone()) } else { style.clone() };
                        let size = style.font.size;
                        // La ligne de base tombe sur un pixel de la mise en page, avant tout agrandissement : règle de Chrome.
                        let (mut pen, y) = (x0 + p.x, (y0 + p.y).round());
                        let mut o = Vec::new();
                        let dots;
                        let list: &[lettres::Glyph] = if p.dots { dots = lettres::shape(&style.font, false, "…"); &dots } else { &glyphs[p.glyphs.0 as usize..p.glyphs.1 as usize] };
                        for (j, g) in list.iter().enumerate() {
                            o.push((g.code(), pen + g.x * size, y - g.y * size));
                            pen += g.advance * size + if list.get(j + 1).is_none_or(|n| n.at != g.at) { style.spacing } else { 0.0 };
                        }
                        let o: Rc<[(u32, f32, f32)]> = o.into();
                        for sh in style.text_shadow.iter().rev() {
                            haze_op(out, style.font, &o, sh, t);
                        }
                        text_op(out, style.font, o, style.color, t);
                        let (line, struck) = *under.last().unwrap();
                        // Souligné : 0,22 cadratin sous la ligne ; barré : à mi-hauteur des minuscules.
                        for (on, dy, w) in [(line, size * 0.22, self.screen.k), (struck, -lettres::x_height(&style.font) * 0.5 - size * 0.05, if style.line_width > 0.0 { style.line_width } else { (size * 0.1).max(self.screen.k) })] {
                            if on {
                                let (ux, uy, uw, _) = snap(x0 + p.x, y + dy, p.w, 1.0);
                                fill_op(out, opt(tiny_skia::Rect::from_xywh(ux, uy, uw, w.round().max(1.0)).map(PathBuilder::from_rect)), Fill::Color(style.color), t, false, true);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn inline_ground(&mut self, it: &Item, x: f32, end: f32, base: f32, t: Transform, out: &mut Vec<Op>) {
        let Item::Open { style: s, node } = it else { return };
        let (a, d) = lettres::metrics(&s.font);
        let g = |v: taffy::CompactLength| if v.is_auto() { 0.0 } else { v.value() };
        let l = &s.lay;
        let (ml, mr) = (g(l.margin.left.into_raw()), g(l.margin.right.into_raw()));
        let (pt, pb) = (g(l.padding.top.into_raw()) + g(l.border.top.into_raw()), g(l.padding.bottom.into_raw()) + g(l.border.bottom.into_raw()));
        let r = [x + ml, base - a - pt, end - x - ml - mr, a + d + pt + pb];
        if *node != NONE {
            let n = &self.d.nodes[*node];
            if s.hit && (n.attr("data-a").is_some() || matches!(n.tag.as_str(), "a" | "button")) {
                let rect = mapped(t, r);
                self.scene.spots.push(Spot { node: *node, rect, seen: meet(rect, self.clip) });
            }
        }
        if !s.visible {
            return;
        }
        let (x, y, w, h) = snap(r[0], r[1], r[2], r[3]);
        let shape = Round { x, y, w, h, r: self.radii(s, w, h) };
        for sh in s.shadow.iter().rev().filter(|v| !v.inset) {
            shadow(out, &shape, sh, t, false);
        }
        fill_op(out, opt(shape.path()), Fill::Color(s.background), t, false, shape.plain());
        for v in s.layers.iter().rev() {
            self.layer(v, &shape, &opt(shape.path()), t, out);
        }
        for sh in s.shadow.iter().rev().filter(|v| v.inset) {
            shadow(out, &shape, sh, t, true);
        }
    }
}

thread_local! {
    static PICTURES: RefCell<Pictures> = RefCell::default();
}

/// `pathLength` : les tirets se comptent en parts du tracé.
fn path_scale(x: &super::dom::Node, p: &Path) -> f32 {
    match x.attr("pathLength").and_then(|v| v.parse::<f32>().ok()) {
        Some(n) if n > 0.0 => measure(p) / n,
        _ => 1.0,
    }
}
fn dashes(d: Vec<f32>, x: &super::dom::Node, p: &Path) -> Vec<f32> {
    let k = path_scale(x, p);
    d.into_iter().map(|v| (v * k).max(0.001)).collect()
}
fn measure(p: &Path) -> f32 {
    use tiny_skia::PathSegment::*;
    let (mut l, mut a, mut s) = (0.0, tiny_skia::Point::zero(), tiny_skia::Point::zero());
    let d = |a: tiny_skia::Point, b: tiny_skia::Point| (a.x - b.x).hypot(a.y - b.y);
    for g in p.segments() {
        match g {
            MoveTo(q) => (a, s) = (q, q),
            LineTo(q) => { l += d(a, q); a = q }
            QuadTo(b, c) => { let mut o = a; for i in 1..=16 { let t = i as f32 / 16.0; let m = 1.0 - t; let q = tiny_skia::Point::from_xy(m * m * a.x + 2.0 * m * t * b.x + t * t * c.x, m * m * a.y + 2.0 * m * t * b.y + t * t * c.y); l += d(o, q); o = q } a = c }
            CubicTo(b, c, e) => { let mut o = a; for i in 1..=24 { let t = i as f32 / 24.0; let m = 1.0 - t; let f = |a: f32, b: f32, c: f32, e: f32| m * m * m * a + 3.0 * m * m * t * b + 3.0 * m * t * t * c + t * t * t * e; let q = tiny_skia::Point::from_xy(f(a.x, b.x, c.x, e.x), f(a.y, b.y, c.y, e.y)); l += d(o, q); o = q } a = e }
            Close => { l += d(a, s); a = s }
        }
    }
    l
}

fn svg_matrix(v: &str) -> Transform {
    let mut t = Transform::identity();
    for f in v.split(')') {
        let Some((n, a)) = f.split_once('(') else { continue };
        let a: Vec<f32> = a.split([' ', ',']).filter_map(|x| x.parse().ok()).collect();
        let g = |i: usize| a.get(i).copied();
        t = match n.trim_matches([' ', ',']) {
            "translate" => t.pre_translate(g(0).unwrap_or(0.0), g(1).unwrap_or(0.0)),
            "scale" => { let x = g(0).unwrap_or(1.0); t.pre_scale(x, g(1).unwrap_or(x)) }
            "rotate" => t.pre_concat(Transform::from_rotate_at(g(0).unwrap_or(0.0), g(1).unwrap_or(0.0), g(2).unwrap_or(0.0))),
            "matrix" if a.len() == 6 => t.pre_concat(Transform::from_row(a[0], a[1], a[2], a[3], a[4], a[5])),
            _ => t,
        };
    }
    t
}

fn mapped(t: Transform, r: [f32; 4]) -> [f32; 4] {
    let mut p = [tiny_skia::Point::from_xy(r[0], r[1]), tiny_skia::Point::from_xy(r[0] + r[2], r[1]), tiny_skia::Point::from_xy(r[0], r[1] + r[3]), tiny_skia::Point::from_xy(r[0] + r[2], r[1] + r[3])];
    t.map_points(&mut p);
    let f = |g: fn(&tiny_skia::Point) -> f32, m: fn(f32, f32) -> f32| p.iter().map(g).reduce(m).unwrap();
    let (x0, y0) = (f(|p| p.x, f32::min), f(|p| p.y, f32::min));
    [x0, y0, f(|p| p.x, f32::max) - x0, f(|p| p.y, f32::max) - y0]
}

fn meet(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let (x, y) = (a[0].max(b[0]), a[1].max(b[1]));
    [x, y, ((a[0] + a[2]).min(b[0] + b[2]) - x).max(0.0), ((a[1] + a[3]).min(b[1] + b[3]) - y).max(0.0)]
}

fn corner_free(f: &Frame, e: &Frame, r: f32) -> bool {
    // Le carré où la courbe du coin s'écarte du bord.
    let r = (r * 0.3).ceil() as i32;
    r == 0 || !((f.x0 < e.x0 + r || f.x1 > e.x1 - r) && (f.y0 < e.y0 + r || f.y1 > e.y1 - r))
}

fn ring(a: &Round, b: &Round) -> Option<Rc<Path>> {
    let mut pb = PathBuilder::new();
    a.trace(&mut pb);
    b.trace(&mut pb);
    opt(pb.finish())
}

/// Une boîte aux coins ronds, coupée par un contour sans creux : le verre s'arrête aux deux.
fn rounded_cut(o: &Round, by: &[(f32, f32)]) -> Option<Path> {
    let mut l: Vec<(f32, f32)> = Vec::new();
    let (x1, y1) = (o.x + o.w, o.y + o.h);
    let corners = [(o.x, o.y, 180.0f32), (x1, o.y, 270.0), (x1, y1, 0.0), (o.x, y1, 90.0)];
    for ((x, y, from), (rx, ry)) in corners.into_iter().zip(o.r) {
        let c = (if x == o.x { x + rx } else { x - rx }, if y == o.y { y + ry } else { y - ry });
        for i in 0..=12 {
            let a = (from + 7.5 * i as f32).to_radians();
            l.push((c.0 + rx * a.cos(), c.1 + ry * a.sin()));
        }
    }
    let turn: f32 = (0..by.len()).map(|i| { let (a, b) = (by[i], by[(i + 1) % by.len()]); a.0 * b.1 - b.0 * a.1 }).sum();
    for i in 0..by.len() {
        let (a, b) = (by[i], by[(i + 1) % by.len()]);
        let side = |p: (f32, f32)| ((b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)) * turn.signum();
        let mut k = Vec::with_capacity(l.len() + 1);
        for j in 0..l.len() {
            let (p, q) = (l[j], l[(j + 1) % l.len()]);
            let (u, v) = (side(p), side(q));
            if u >= 0.0 { k.push(p) }
            if (u < 0.0) != (v < 0.0) { let t = u / (u - v); k.push((p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t)) }
        }
        l = k;
    }
    let mut pb = PathBuilder::new();
    for (i, p) in l.iter().enumerate() { if i == 0 { pb.move_to(p.0, p.1) } else { pb.line_to(p.0, p.1) } }
    pb.close();
    pb.finish()
}

fn stroke_op(out: &mut Vec<Op>, path: Rc<Path>, color: Rgba, stroke: Stroke, t: Transform) {
    if color.a <= 0.0 {
        return;
    }
    let pad = stroke.width * t.sx.hypot(t.ky).max(t.sy.hypot(t.kx)) * if stroke.line_join == tiny_skia::LineJoin::Miter { 2.0 } else { 0.5 } + 1.0;
    let frame = frame_of(&path, t, pad);
    let d = stroke.dash.as_ref().map(|d| format!("{d:?}")).unwrap_or_default();
    let sig = Sig::new(3).path(&path).c(color).f(&[stroke.width]).n(stroke.line_cap as u64 * 2 + stroke.line_join as u64).s(&d).t(t);
    out.push(Op { frame, sig, t, what: What::Stroke { path, color, stroke } });
}

fn picture_op(out: &mut Vec<Op>, name: Rc<str>, dst: [f32; 4], shape: Rc<Path>, t: Transform) {
    let frame = frame_of(&shape, t, 0.0);
    let ready = size_of(&name).is_some() as u64 + (PICTURES.with_borrow(|p| p.versions.get(&*name).copied().unwrap_or(0)) << 1);
    let sig = Sig::new(4).s(&name).n(ready).f(&dst).path(&shape).t(t);
    out.push(Op { frame, sig, t, what: What::Picture { name, dst, shape } });
}

fn text_frame(f: &FontSpec, g: &[(u32, f32, f32)], t: Transform, pad: f32) -> Frame {
    let (Some(a), Some(b)) = (g.first(), g.last()) else { return Frame::EMPTY };
    let m = mapped(t, [a.1 - f.size * 0.4, a.2 - f.size * 1.15, b.1 - a.1 + f.size * 2.2, f.size * 1.6]);
    Frame { x0: (m[0] - pad).floor() as i32, y0: (m[1] - pad).floor() as i32, x1: (m[0] + m[2] + pad).ceil() as i32, y1: (m[1] + m[3] + pad).ceil() as i32 }
}
fn text_sig(k: u8, f: &FontSpec, g: &[(u32, f32, f32)], c: Rgba) -> Sig {
    g.iter().fold(Sig::new(k).f(&[f.size, f.weight, f.width, f.slant]).n(f.mono as u64).c(c), |s, g| s.n(g.0 as u64).f(&[g.1, g.2]))
}

fn text_op(out: &mut Vec<Op>, font: FontSpec, glyphs: Rc<[(u32, f32, f32)]>, color: Rgba, t: Transform) {
    if color.a <= 0.0 || glyphs.is_empty() {
        return;
    }
    let (frame, sig) = (text_frame(&font, &glyphs, t, 1.0), text_sig(5, &font, &glyphs, color).t(t));
    out.push(Op { frame, sig, t, what: What::Text { font, glyphs, color } });
}

fn haze_op(out: &mut Vec<Op>, font: FontSpec, g: &Rc<[(u32, f32, f32)]>, s: &Shadow, t: Transform) {
    if s.color.a <= 0.0 || g.is_empty() {
        return;
    }
    let glyphs: Rc<[(u32, f32, f32)]> = g.iter().map(|g| (g.0, g.1 + s.x, g.2 + s.y)).collect();
    let (frame, sig) = (text_frame(&font, &glyphs, t, s.blur * 1.5 + 1.0), text_sig(6, &font, &glyphs, s.color).f(&[s.blur]).t(t));
    out.push(Op { frame, sig, t, what: What::Haze { font, glyphs, color: s.color, blur: s.blur } });
}

fn shadow(out: &mut Vec<Op>, o: &Round, s: &Shadow, t: Transform, inset: bool) {
    if s.color.a <= 0.0 {
        return;
    }
    let mut m = o.grow(if inset { -s.spread } else { s.spread });
    if inset && s.spread < 0.0 {
        m.r = o.r;
    }
    (m.x, m.y) = (m.x + s.x, m.y + s.y);
    if s.blur <= 0.0 {
        // Sans flou : un anneau net.
        let mut inner = Vec::new();
        if inset {
            if s.x == 0.0 && s.y == 0.0 {
                return fill_op(out, ring(o, &m), Fill::Color(s.color), t, true, false);
            }
            // Décalée : ce qui reste de la boîte hors du trou, sans déborder.
            let far = Round { x: o.x - 4000.0, y: o.y - 4000.0, w: o.w + 8000.0, h: o.h + 8000.0, r: [(0.0, 0.0); 4] };
            fill_op(&mut inner, ring(&far, &m), Fill::Color(s.color), t, true, false);
            return group_op(out, Group { ops: inner.into(), opacity: 1.0, clip: o.path().and_then(|p| p.transform(t)).map(Rc::new), ..Group::default() }, t);
        }
        if s.x == 0.0 && s.y == 0.0 && s.spread > 0.0 {
            return fill_op(out, ring(&m, o), Fill::Color(s.color), t, true, false);
        }
        // Décalée : ce qui dépasse de la boîte.
        let far = Round { x: o.x - 4000.0, y: o.y - 4000.0, w: o.w + 8000.0, h: o.h + 8000.0, r: [(0.0, 0.0); 4] };
        fill_op(&mut inner, ring(&far, o), Fill::Color(s.color), t, true, false);
        return group_op(out, Group { ops: inner.into(), opacity: 1.0, clip: m.path().and_then(|p| p.transform(t)).map(Rc::new), ..Group::default() }, t);
    }
    let pad = s.blur * 1.5 + 2.0;
    let around = if inset { *o } else { m };
    let r = mapped(t, [around.x - pad, around.y - pad, around.w + 2.0 * pad, around.h + 2.0 * pad]);
    let frame = Frame { x0: r[0].floor() as i32, y0: r[1].floor() as i32, x1: (r[0] + r[2]).ceil() as i32, y1: (r[1] + r[3]).ceil() as i32 };
    let sig = |r: &Round, s: Sig| r.r.iter().fold(s.f(&[r.x, r.y, r.w, r.h]), |s, c| s.f(&[c.0, c.1]));
    let sg = sig(o, sig(&m, Sig::new(7).c(s.color).f(&[s.blur]).n(inset as u64))).t(t);
    out.push(Op { frame, sig: sg, t, what: What::Shadow { shape: m, blur: s.blur, color: s.color, hole: (!inset).then_some(*o), inset: inset.then_some(*o) } });
}

thread_local! {
    static QUICK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Une image d'un mouvement : quelques calculs se font au pixel près. L'image d'arrivée est toujours exacte.
pub fn set_quick(on: bool) {
    QUICK.set(on);
}

/// Des calculs gardés tant qu'ils servent, les moins récents rendus les premiers. Leur nom ne dit pas où ils se posent : le
/// même texte, la même ombre servent partout.
pub(super) struct Kept<T> {
    list: HashMap<(u64, i32, i32), (Rc<T>, usize, u64)>,
    bytes: usize,
    clock: u64,
}
impl<T> Default for Kept<T> {
    fn default() -> Self {
        Kept { list: HashMap::new(), bytes: 0, clock: 0 }
    }
}
impl<T> Kept<T> {
    fn get(&mut self, k: &(u64, i32, i32)) -> Option<Rc<T>> {
        self.clock += 1;
        let e = self.list.get_mut(k)?;
        e.2 = self.clock;
        Some(e.0.clone())
    }
    fn put(&mut self, k: (u64, i32, i32), v: Rc<T>, bytes: usize, most: usize) {
        self.clock += 1;
        if let Some(e) = self.list.insert(k, (v, bytes, self.clock)) { self.bytes -= e.1 }
        self.bytes += bytes;
        if self.bytes > most {
            // D'un coup jusqu'aux trois quarts : le tri ne revient pas à chaque ajout.
            let mut l: Vec<_> = self.list.iter().map(|(k, e)| (e.2, e.1, *k)).collect();
            l.sort_unstable_by_key(|e| e.0);
            for (_, n, k) in l {
                if self.bytes <= most / 4 * 3 || self.list.len() < 2 { break }
                self.list.remove(&k);
                self.bytes -= n;
            }
        }
    }
}

/// Les images connues, et celles déjà mises à leur taille.
#[derive(Default)]
struct Pictures {
    sizes: HashMap<Rc<str>, Option<(u32, u32)>>,
    whole: HashMap<Rc<str>, Rc<Pixmap>>,
    versions: HashMap<Rc<str>, u64>,
    changes: u64,
    halves: Vec<((Rc<str>, u32), Rc<Pixmap>)>,
    layers: Kept<Pixmap>,
    covers: Kept<Mask>,
    loader: Option<Rc<dyn Fn(&str) -> Option<Pixmap>>>,
    /// Celles que `loader` a lues, de la plus ancienne à la plus récente : au-delà d'une vingtaine, elles se relisent.
    read: std::collections::VecDeque<Rc<str>>,
}

/// D'où viennent les images : un nom, une image prémultipliée.
pub fn set_loader(f: impl Fn(&str) -> Option<Pixmap> + 'static) {
    PICTURES.with_borrow_mut(|p| {
        *p = Pictures::default();
        p.loader = Some(Rc::new(f));
    });
}

/// Pose ou remplace une image (dernière image d'un ordinateur, jaquette reçue).
pub fn set_picture(name: &str, p: Option<Pixmap>) {
    PICTURES.with_borrow_mut(|s| {
        s.halves.retain(|((n, _), _)| &**n != name);
        *s.versions.entry(name.into()).or_default() += 1;
        s.changes += 1;
        s.sizes.insert(name.into(), p.as_ref().map(|p| (p.width(), p.height())));
        match p { Some(p) => { s.whole.insert(name.into(), Rc::new(p)); } None => { s.whole.remove(name); } }
    });
}

/// Une image que l'app dessine elle-même, refaite seulement quand `key` change.
pub fn set_picture_once(name: &str, key: u32, draw: impl FnOnce() -> Option<Pixmap>) {
    thread_local!(static KEYS: RefCell<HashMap<String, u32>> = RefCell::default());
    if KEYS.with_borrow_mut(|k| k.insert(name.into(), key)) != Some(key) { set_picture(name, draw()) }
}

fn whole(name: &str) -> Option<Rc<Pixmap>> {
    if let Some(p) = PICTURES.with_borrow(|s| s.whole.get(name).cloned()) {
        return Some(p);
    }
    let l = PICTURES.with_borrow(|s| s.loader.clone())?;
    let p = Rc::new(l(name)?);
    PICTURES.with_borrow_mut(|s| {
        s.whole.insert(name.into(), p.clone());
        s.read.push_back(name.into());
        if s.read.len() > 24 && let Some(old) = s.read.pop_front() { s.whole.remove(&old); }
    });
    Some(p)
}

/// Change chaque fois que l'image de ce nom est remplacée.
pub fn version_of(name: &str) -> u64 {
    PICTURES.with_borrow(|s| s.versions.get(name).copied().unwrap_or(0))
}

/// Change chaque fois qu'une image est posée ou remplacée.
pub fn pictures_changed() -> u64 {
    PICTURES.with_borrow(|s| s.changes)
}

/// Une image entière, par son nom.
pub fn load_picture(name: &str) -> Option<Rc<Pixmap>> {
    whole(name)
}

pub fn size_of(name: &str) -> Option<(u32, u32)> {
    if let Some(s) = PICTURES.with_borrow(|s| s.sizes.get(name).copied()) {
        return s;
    }
    let s = whole(name).map(|p| (p.width(), p.height()));
    PICTURES.with_borrow_mut(|p| p.sizes.insert(name.into(), s));
    s
}

/// Une image réduite `level` fois de moitié, comme Chrome la prépare : sa taille s'arrondit au-dessus, et elle se tire de
/// la moitié exacte la plus proche. Mesuré sur les maquettes : tout autre filtre s'écarte davantage.
fn reduced(name: &Rc<str>, level: u32) -> Option<Rc<Pixmap>> {
    let (w, h) = size_of(name)?;
    let (tw, th) = (w.div_ceil(1 << level), h.div_ceil(1 << level));
    let base = (0.5 * ((w as f64 / tw as f64).log2() + (h as f64 / th as f64).log2()) + 1e-9).floor() as u32;
    keep((name.clone(), level), || {
        let q = halved(name, base)?;
        if (q.width(), q.height()) == (tw, th) { Some(q) } else { stretch(&q, Transform::from_scale(tw as f32 / q.width() as f32, th as f32 / q.height() as f32), Frame { x0: 0, y0: 0, x1: tw as i32, y1: th as i32 }).map(Rc::new) }
    })
}

/// Des moitiés successives.
fn halved(name: &Rc<str>, level: u32) -> Option<Rc<Pixmap>> {
    if level == 0 {
        return whole(name);
    }
    // Rangées à part des images préparées.
    keep((name.clone(), 100 + level), || half(&*halved(name, level - 1)?).map(Rc::new))
}

fn keep(key: (Rc<str>, u32), make: impl FnOnce() -> Option<Rc<Pixmap>>) -> Option<Rc<Pixmap>> {
    if let Some(p) = PICTURES.with_borrow(|s| s.halves.iter().find(|(k, _)| *k == key).map(|e| e.1.clone())) {
        return Some(p);
    }
    let p = make()?;
    PICTURES.with_borrow_mut(|s| {
        s.halves.push((key, p.clone()));
        while s.halves.len() > 64 || s.halves.iter().map(|(_, p)| p.data().len()).sum::<usize>() > 12 << 20 && s.halves.len() > 4 {
            s.halves.remove(0);
        }
    });
    Some(p)
}

/// Une image à sa place dans l'écran, comme les navigateurs la réduisent : par moitiés tant que l'on reste au-dessus de
/// la taille voulue, puis une interpolation à la position exacte.
fn sample(name: &Rc<str>, dst: &[f32; 4], t: Transform, f: Frame) -> Option<Pixmap> {
    let (w, h) = size_of(name)?;
    let (kx, ky) = (dst[2] * t.sx.hypot(t.ky) / w as f32, dst[3] * t.sy.hypot(t.kx) / h as f32);
    if kx <= 0.0 || ky <= 0.0 {
        return None;
    }
    let level = (1.0 / kx.max(ky)).log2().floor().max(0.0) as u32;
    let q = reduced(name, level)?;
    stretch(&q, t.pre_translate(dst[0], dst[1]).pre_scale(dst[2] / q.width() as f32, dst[3] / q.height() as f32), f)
}

/// Une copie à une autre taille (image rangée dans un fichier, vignette).
pub fn resize(p: &Pixmap, w: u32, h: u32) -> Option<Pixmap> {
    set_picture("\u{1}copie", Some(p.clone()));
    let o = sample(&"\u{1}copie".into(), &[0.0, 0.0, w as f32, h as f32], Transform::identity(), Frame { x0: 0, y0: 0, x1: w as i32, y1: h as i32 });
    set_picture("\u{1}copie", None);
    o
}

/// Une image où l'on dessine, posée à `(ox, oy)` dans l'écran.
pub struct Surface {
    pub pix: Pixmap,
    pub ox: i32,
    pub oy: i32,
}

impl Surface {
    pub fn new(f: Frame) -> Option<Surface> {
        Some(Surface { pix: Pixmap::new(f.w() as u32, f.h() as u32)?, ox: f.x0, oy: f.y0 })
    }
    pub fn frame(&self) -> Frame {
        Frame { x0: self.ox, y0: self.oy, x1: self.ox + self.pix.width() as i32, y1: self.oy + self.pix.height() as i32 }
    }
    fn at(&self, t: Transform) -> Transform {
        t.post_translate(-self.ox as f32, -self.oy as f32)
    }

    /// Copie une zone d'une autre surface.
    pub fn copy(&mut self, from: &Surface, f: Frame) {
        let f = f.cut(&self.frame()).cut(&from.frame());
        let (dw, sw) = (self.pix.width() as usize * 4, from.pix.width() as usize * 4);
        let n = f.w() as usize * 4;
        for y in f.y0..f.y1 {
            let d = (y - self.oy) as usize * dw + (f.x0 - self.ox) as usize * 4;
            let s = (y - from.oy) as usize * sw + (f.x0 - from.ox) as usize * 4;
            self.pix.data_mut()[d..d + n].copy_from_slice(&from.pix.data()[s..s + n]);
        }
    }

    pub fn draw(&mut self, ops: &[Op]) {
        let f = self.frame();
        // Ce qu'un fond plein recouvre entièrement ne se dessine pas.
        let from = ops.iter().rposition(|o| covers(o, &f)).unwrap_or(0);
        for o in &ops[from..] {
            if !o.frame.cut(&f).is_empty() {
                self.op(o);
            }
        }
    }

    fn op(&mut self, o: &Op) {
        match &o.what {
            What::Fill { path, ink, even_odd, sharp } => {
                self.fill(&if *sharp { aire::flatten(path, o.t) } else { edges(path, o.t) }, *even_odd, ink, o.t);
            }
            What::Stroke { path, color, stroke } => {
                // Le trait devient une forme, dans le repère du dessin, assez finement pour l'échelle de l'écran.
                let at = o.t.sx.hypot(o.t.ky);
                let k = at.max(1.0);
                // Plus fin qu'un pixel, un navigateur ne remplit pas une forme : il trace un fil d'un pixel, plus clair.
                if stroke.width * at <= 1.0 && stroke.width * o.t.sy.hypot(o.t.kx) <= 1.0 {
                    // Sur sa propre feuille : coupé par le bord d'une zone redessinée, un fil se décalerait.
                    let Some(mut own) = Surface::new(o.frame) else { return };
                    let t = own.at(o.t);
                    own.pix.stroke_path(path, &paint(&Fill::Color(*color), true), stroke, t, None);
                    let f = o.frame;
                    let Some(r) = tiny_skia::Rect::from_ltrb(f.x0 as f32, f.y0 as f32, f.x1 as f32, f.y1 as f32) else { return };
                    self.lay(&own.pix, f, f.cut(&self.frame()), &aire::flatten(&PathBuilder::from_rect(r), Transform::identity()), false);
                    return;
                }
                // Des tirets tous hors du trait : rien à peindre.
                let p = match &stroke.dash { Some(d) => path.dash(d, k), None => Some((**path).clone()) };
                // Plus fin qu'un pixel, un navigateur trace une ligne d'un pixel, plus claire d'autant.
                if stroke.width * (o.t.sx.hypot(o.t.ky) + o.t.sy.hypot(o.t.kx)) / 2.0 < 1.0 {
                    let thin = Stroke { dash: None, ..stroke.clone() };
                    if let Some(p) = p { self.pix.stroke_path(&p, &paint(&Fill::Color(*color), true), &thin, o.t.post_translate(-self.ox as f32, -self.oy as f32), None) }
                    return;
                }
                if let Some(s) = p.and_then(|p| p.stroke(stroke, k)) {
                    self.fill(&edges(&s, o.t), false, &Fill::Color(*color), o.t);
                }
            }
            What::Hole { shape, clip, opacity } => {
                let t = self.at(Transform::identity());
                let mask = clip.as_ref().and_then(|c| { let mut m = Mask::new(self.pix.width(), self.pix.height())?; m.fill_path(c, FillRule::Winding, true, t); Some(m) });
                let mut p = paint(&Fill::Color(Rgba { a: *opacity, ..Rgba::hex(0) }), true);
                p.blend_mode = BlendMode::DestinationOut;
                self.pix.fill_path(shape, &p, FillRule::Winding, t, mask.as_ref());
            }
            What::Picture { name, dst, shape } => {
                let straight = o.t.kx == 0.0 && o.t.ky == 0.0;
                // En plein mouvement, l'image déjà réduite est posée au pixel près ; à l'arrivée, elle se recalcule.
                let t = if QUICK.get() && straight { Transform { tx: o.t.tx.round(), ty: o.t.ty.round(), ..o.t } } else { o.t };
                let at = if t == o.t { o.frame } else { frame_of(shape, t, 0.0) };
                let f = at.cut(&o.frame).cut(&self.frame());
                let p = if straight {
                    // Le même dessin à toute place entière : les nombres se comptent depuis son coin.
                    let (x, y) = (dst[0] * t.sx + t.tx, dst[1] * t.sy + t.ty);
                    let (bx, by) = (x.floor() as i32, y.floor() as i32);
                    let own = [fine(x - bx as f32), fine(y - by as f32), dst[2] * t.sx, dst[3] * t.sy];
                    let r = Frame { x0: at.x0 - bx, y0: at.y0 - by, x1: at.x1 - bx, y1: at.y1 - by };
                    let sig = Sig::new(9).s(name).n(version_of(name)).f(&own).n(r.x0 as u64 ^ (r.y0 as u64) << 32).0;
                    layer(sig, r, || sample(name, &own, Transform::identity(), r))
                } else {
                    layer(o.sig, at, || sample(name, dst, t, at))
                };
                if let Some(p) = p { self.lay(&p, at, f, &aire::flatten(shape, t), false) }
            }
            What::Text { font, glyphs, color } => self.glyphs(font, glyphs, *color, o.t),
            What::Haze { font, glyphs, color, blur } if upright(o.t) => {
                // Calculé une fois, gardé, quelle que soit la place du texte : ses lettres tombent toujours au quart de pixel.
                let l = placed(glyphs, o.t);
                let (bx, by) = (l[0].1.div_euclid(4), l[0].2);
                let (r, sigma) = (Frame { x0: o.frame.x0 - bx, y0: o.frame.y0 - by, x1: o.frame.x1 - bx, y1: o.frame.y1 - by }, blur / 2.0 * o.t.sx);
                let f = FontSpec { size: font.size * o.t.sx, ..*font };
                let sig = l.iter().fold(Sig::new(6).f(&[f.size, f.weight, f.width, f.slant, sigma]).n(f.mono as u64).n(r.x0 as u64 ^ (r.y0 as u64) << 32), |s, g| s.n(g.0 as u64 | ((g.1 - bx * 4) as u32 as u64) << 32).n((g.2 - by) as u64)).0;
                let c = cover(sig, r.w(), r.h(), || {
                    let mut m = Mask::new(r.w() as u32, r.h() as u32)?;
                    let w = r.w();
                    for &(id, x, y) in &l {
                        let q = x - bx * 4;
                        let b = lettres::bitmap(&f, id, q.rem_euclid(4) as u8);
                        let (x, y) = (q.div_euclid(4) + b.left - r.x0, y - by + b.top - r.y0);
                        for j in (-y).max(0)..(b.h as i32).min(r.h() - y) {
                            for i in (-x).max(0)..(b.w as i32).min(w - x) {
                                let (a, d) = (b.cover[(j * b.w as i32 + i) as usize] as u32, &mut m.data_mut()[((y + j) * w + x + i) as usize]);
                                *d = (a + *d as u32 * (255 - a) / 255) as u8;
                            }
                        }
                    }
                    blur_mask(&mut m, sigma);
                    Some(m)
                });
                if let Some(c) = c { self.tint(&c, o.frame, *color) }
            }
            What::Haze { font, glyphs, color, blur } => {
                let l = layer(o.sig, o.frame, || {
                    let mut s = Surface::new(o.frame)?;
                    s.glyphs(font, glyphs, Rgba { a: 1.0, ..*color }, o.t);
                    blur_pix(&mut s.pix, blur / 2.0 * o.t.sx.hypot(o.t.ky));
                    Some(s.pix)
                });
                if let Some(p) = l {
                    self.put(&p, o.frame, color.a, BlendMode::SourceOver);
                }
            }
            What::Shadow { shape, blur, color, hole, inset } => self.shadow(shape, *blur, *color, hole.as_ref(), inset.as_ref(), o.t),
            What::Glass { shape, filters } => {
                let f = o.frame.cut(&self.frame());
                let pad = filters.iter().map(|x| if let Filter::Blur(b) = x { (b * 3.0).ceil() as i32 } else { 0 }).max().unwrap_or(0);
                let from = f.grow(pad).cut(&self.frame());
                let Some(mut s) = Surface::new(from) else { return };
                s.copy(self, from);
                for x in filters.iter() {
                    match x { Filter::Blur(b) => blur_edges(&mut s.pix, *b), x => filter(&mut s.pix, x) }
                }
                self.lay(&s.pix, from, f, &aire::flatten(shape, Transform::identity()), false);
            }
            What::Group(g) => self.group(g, o),
            What::Couche(c) => self.couche(&o.frame, c),
        }
    }

    /// Peint une forme déjà mise en segments.
    fn fill(&mut self, lines: &[[f32; 4]], even_odd: bool, ink: &Fill, t: Transform) {
        let Fill::Color(c) = ink else {
            if upright(t) && let Some(p) = self.shade(lines, ink, t) {
                let (p, at) = p;
                return self.lay(&p, at, at.cut(&self.frame()), lines, even_odd);
            }
            let f = lines.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, l| (b.0.min(l[0]).min(l[2]), b.1.min(l[1]).min(l[3]), b.2.max(l[0]).max(l[2]), b.3.max(l[1]).max(l[3])));
            let f = Frame { x0: f.0.floor() as i32, y0: f.1.floor() as i32, x1: f.2.ceil() as i32, y1: f.3.ceil() as i32 }.cut(&self.frame());
            let Some(mut s) = Surface::new(f) else { return };
            if let Some(r) = tiny_skia::Rect::from_xywh(0.0, 0.0, f.w() as f32, f.h() as f32) {
                let mut p = paint(ink, false);
                p.shader.transform(s.at(t));
                s.pix.fill_rect(r, &p, Transform::identity(), None);
            }
            return self.lay(&s.pix, f, f, lines, even_odd);
        };
        let (frame, ox, oy, w) = (self.frame(), self.ox, self.oy, self.pix.width() as usize);
        let k = [c.r, c.g, c.b].map(|v| v.clamp(0.0, 1.0) * 255.0);
        let a = c.a.clamp(0.0, 1.0);
        let data = self.pix.data_mut();
        aire::spans(lines, even_odd, &frame, |y, x0, x1, cov| {
            let row = (y - oy) as usize * w;
            let d = &mut data[(row + (x0 - ox) as usize) * 4..(row + (x1 - ox) as usize) * 4];
            let a = a * cov as f32 / 255.0;
            let src = [k[0] * a, k[1] * a, k[2] * a, 255.0 * a].map(|v| (v + 0.5) as u32);
            if src[3] >= 255 {
                let q = src.map(|v| v as u8);
                d.chunks_exact_mut(4).for_each(|d| d.copy_from_slice(&q));
                return;
            }
            over(d, src.map(|v| v as u8));
        });
    }

    /// Un dégradé, gardé quelle que soit sa place. Trop grand, il se calcule où il se voit.
    fn shade(&self, lines: &[[f32; 4]], ink: &Fill, t: Transform) -> Option<(Rc<Pixmap>, Frame)> {
        let b = lines.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, l| (b.0.min(l[0]).min(l[2]), b.1.min(l[1]).min(l[3]), b.2.max(l[0]).max(l[2]), b.3.max(l[1]).max(l[3])));
        let f = Frame { x0: b.0.floor() as i32, y0: b.1.floor() as i32, x1: b.2.ceil() as i32, y1: b.3.ceil() as i32 };
        if f.is_empty() || f.area() > 1 << 20 { return None }
        let p = |(x, y): (f32, f32)| (fine(x * t.sx + t.tx - f.x0 as f32), fine(y * t.sy + t.ty - f.y0 as f32));
        let ink = match ink {
            Fill::Linear { from, to, stops, repeat } => Fill::Linear { from: p(*from), to: p(*to), stops: stops.clone(), repeat: *repeat },
            Fill::Radial { at, r, stops } => Fill::Radial { at: p(*at), r: (r.0 * t.sx, r.1 * t.sy), stops: stops.clone() },
            Fill::Color(_) => return None,
        };
        let own = Frame { x0: 0, y0: 0, x1: f.w(), y1: f.h() };
        let l = layer(Sig::new(10).fill(&ink).0, own, || {
            let mut s = Surface::new(own)?;
            s.pix.fill_rect(tiny_skia::Rect::from_xywh(0.0, 0.0, f.w() as f32, f.h() as f32)?, &paint(&ink, false), Transform::identity(), None);
            Some(s.pix)
        })?;
        Some((l, f))
    }

    /// Une couleur selon une couverture posée en `at`.
    fn tint(&mut self, m: &Mask, at: Frame, color: Rgba) {
        let c = at.cut(&self.frame());
        let (w, mw, n) = (self.pix.width() as usize, m.width() as usize, c.w() as usize);
        let ([r, g, b, _], alpha) = (color.bytes(), (color.a * 256.0).round() as u32);
        for y in c.y0..c.y1 {
            let d = ((y - self.oy) as usize * w + (c.x0 - self.ox) as usize) * 4;
            let s = (y - at.y0) as usize * mw + (c.x0 - at.x0) as usize;
            tint_row(&mut self.pix.data_mut()[d..d + n * 4], &m.data()[s..s + n], [r, g, b], alpha);
        }
    }

    /// Pose une image, découpée par une forme.
    fn lay(&mut self, s: &Pixmap, at: Frame, clip: Frame, lines: &[[f32; 4]], even_odd: bool) {
        self.lay_faded(s, at, clip, lines, even_odd, 255);
    }

    pub(super) fn lay_faded(&mut self, s: &Pixmap, at: Frame, clip: Frame, lines: &[[f32; 4]], even_odd: bool, opacity: u32) {
        let (ox, oy, w, sw) = (self.ox, self.oy, self.pix.width() as usize, s.width() as usize);
        let (data, src) = (self.pix.data_mut(), s.data());
        aire::spans(lines, even_odd, &clip, |y, x0, x1, cov| {
            let (a, b) = ((y - oy) as usize * w, (y - at.y0) as usize * sw);
            let d = &mut data[(a + (x0 - ox) as usize) * 4..(a + (x1 - ox) as usize) * 4];
            let q = &src[(b + (x0 - at.x0) as usize) * 4..(b + (x1 - at.x0) as usize) * 4];
            blend_row(d, q, (cov as u32 * opacity + 127) / 255);
        });
    }

    fn put(&mut self, p: &Pixmap, f: Frame, opacity: f32, blend: BlendMode) {
        if blend == BlendMode::SourceOver {
            let c = f.cut(&self.frame());
            if c.is_empty() { return }
            let (w, sw, n) = (self.pix.width() as usize, p.width() as usize, c.w() as usize * 4);
            let k = (opacity.clamp(0.0, 1.0) * 255.0).round() as u32;
            for y in c.y0..c.y1 {
                let a = ((y - self.oy) as usize * w + (c.x0 - self.ox) as usize) * 4;
                let b = ((y - f.y0) as usize * sw + (c.x0 - f.x0) as usize) * 4;
                blend_row(&mut self.pix.data_mut()[a..a + n], &p.data()[b..b + n], k);
            }
            return;
        }
        self.pix.draw_pixmap(f.x0 - self.ox, f.y0 - self.oy, p.as_ref(), &PixmapPaint { opacity, blend_mode: blend, quality: FilterQuality::Nearest }, Transform::identity(), None);
    }

    fn group(&mut self, g: &Group, o: &Op) {
        let f = o.frame.cut(&self.frame());
        if f.is_empty() {
            return;
        }
        let mask = |f: Frame, p: &Path| -> Option<Mask> {
            exact_mask(p, f)
        };
        if !g.isolated && g.clip.as_ref().is_none_or(|c| within(c, &self.frame())) {
            // Loin des bords du découpage : il n'y a rien à découper.
            return self.draw(&g.ops);
        }
        if !g.isolated {
            // Un simple découpage : on dessine sur une copie, et l'on rend ce qui est dedans.
            let Some(mut s) = Surface::new(f) else { return };
            s.copy(self, f);
            s.draw(&g.ops);
            match &g.clip {
                Some(p) if !g.square => {
                    let Some(m) = mask(f, p) else { return };
                    self.blend_in(&s, &m);
                }
                _ => self.copy(&s, f),
            }
            return;
        }
        let blurry = !g.filters.is_empty();
        if let (false, Some(p), None, false, false) = (blurry, &g.clip, &g.mask, g.blend, g.multiply) {
            // Découpé, sans filtre : seul ce qui reste dans la découpe est calculé et posé.
            let Some(mut s) = Surface::new(f) else { return };
            s.draw(&g.ops);
            self.lay_faded(&s.pix, f, f, &aire::flatten(p, Transform::identity()), false, (g.opacity.clamp(0.0, 1.0) * 255.0).round() as u32);
            return;
        }
        // Un groupe filtré se calcule entier, une fois.
        let whole = if blurry { o.frame } else { f };
        let make = || {
            let mut inner = whole;
            for x in g.filters.iter() {
                if let Filter::Blur(b) = x { inner = inner.grow((b * 3.0) as i32) }
            }
            let mut s = Surface::new(inner)?;
            s.draw(&g.ops);
            for x in g.filters.iter() {
                filter(&mut s.pix, x);
            }
            if inner != whole {
                let mut c = Surface::new(whole)?;
                c.copy(&s, whole);
                s = c;
            }
            if let Some(p) = &g.clip {
                s.pix.apply_mask(&mask(whole, p)?);
            }
            if let Some((ink, p)) = &g.mask {
                let mut m = Surface::new(whole)?;
                m.pix.fill_path(p, &paint(ink, true), FillRule::Winding, m.at(Transform::identity()), None);
                let a = m.pix.data();
                s.pix.data_mut().chunks_exact_mut(4).zip(a.chunks_exact(4)).for_each(|(d, a)| d.iter_mut().for_each(|v| *v = (*v as u32 * a[3] as u32 / 255) as u8));
            }
            Some(s.pix)
        };
        let coarse = if QUICK.get() && g.mask.is_none() && (g.clip.is_none() || !g.blend && !g.multiply) { self.coarse(g, o.sig, whole, f) } else { None };
        if let Some(p) = coarse {
            if let (Some(c), false, false) = (&g.clip, g.blend, g.multiply) {
                return self.lay(&p, f, f, &aire::flatten(c, Transform::identity()), false);
            }
            return self.put(&p, f, 1.0, if g.multiply { BlendMode::Multiply } else if g.blend { BlendMode::Screen } else { BlendMode::SourceOver });
        }
        let p = if blurry { layer(o.sig, whole, make) } else { make().map(Rc::new) };
        if let Some(p) = p {
            self.put(&p, whole, g.opacity, if g.multiply { BlendMode::Multiply } else if g.blend { BlendMode::Screen } else { BlendMode::SourceOver });
        }
    }

    /// Un grand flou en plein mouvement : calculé sur une image quatre fois plus petite, puis étiré. Rien ne s'y voit.
    fn coarse(&self, g: &Group, sig: u64, whole: Frame, f: Frame) -> Option<Pixmap> {
        #[allow(non_snake_case)]
        let N: i32 = match &*g.filters { [Filter::Blur(b), ..] if *b < 6.0 => 2, _ => 4 };
        let k = 1.0 / N as f32;
        let small = |f: Frame, pad: i32| Frame { x0: f.x0.div_euclid(N) - pad, y0: f.y0.div_euclid(N) - pad, x1: (f.x1 + N - 1).div_euclid(N) + pad, y1: (f.y1 + N - 1).div_euclid(N) + pad };
        let back = |s: &Surface| stretch(&s.pix, Transform::from_scale(N as f32, N as f32).pre_translate(s.ox as f32, s.oy as f32), f);
        match &*g.filters {
            [Filter::Blur(b), rest @ ..] if *b >= 2.0 && whole.area() < 1 << 23 && rest.iter().all(|x| !matches!(x, Filter::Blur(_) | Filter::Drop(_))) => {
                // Petite, l'image floue se garde entière : chaque morceau de l'écran y puise.
                let own = small(whole, (b * 3.0 * k).ceil() as i32);
                let p = layer(Sig(sig).n(N as u64).0, own, || {
                    let ops: Vec<Op> = g.ops.iter().map(|o| shrunk(o, k)).collect::<Option<_>>()?;
                    let mut s = Surface::new(own)?;
                    s.draw(&ops);
                    blur_pix(&mut s.pix, b * k);
                    rest.iter().for_each(|x| filter(&mut s.pix, x));
                    // Son opacité s'y compte déjà : posée, elle ne coûte plus rien.
                    if g.opacity < 1.0 { filter(&mut s.pix, &Filter::Opacity(g.opacity)) }
                    Some(s.pix)
                })?;
                stretch(&p, Transform::from_scale(N as f32, N as f32).pre_translate(own.x0 as f32, own.y0 as f32), f)
            }
            [Filter::Drop(d)] if d.blur >= 6.0 => {
                let mut top = Surface::new(whole)?;
                top.draw(&g.ops);
                let pad = (d.blur * 3.0 * k).ceil() as i32;
                let (dx, dy) = (d.x.round() as i32, d.y.round() as i32);
                let mut s = Surface::new(small(f, pad))?;
                let w = s.pix.width() as usize;
                let (sw, [cr, cg, cb, a]) = (top.pix.width() as usize, d.color.bytes());
                let (ox, oy) = (s.ox, s.oy);
                let t = top.pix.data();
                for (i, q) in s.pix.data_mut().chunks_exact_mut(4).enumerate() {
                    let (x, y) = ((ox + (i % w) as i32) * N - dx - whole.x0, (oy + (i / w) as i32) * N - dy - whole.y0);
                    let mut sum = 0;
                    for j in y.max(0)..(y + N).min(whole.h()) { for i in x.max(0)..(x + N).min(whole.w()) { sum += t[(j as usize * sw + i as usize) * 4 + 3] as u32 } }
                    let v = sum * a as u32 / (N * N) as u32 / 255;
                    q.copy_from_slice(&[(cr as u32 * v / 255) as u8, (cg as u32 * v / 255) as u8, (cb as u32 * v / 255) as u8, v as u8]);
                }
                blur_pix(&mut s.pix, d.blur * k);
                let mut o = Surface { pix: back(&s)?, ox: f.x0, oy: f.y0 };
                o.put(&top.pix, whole, 1.0, BlendMode::SourceOver);
                if g.opacity < 1.0 { filter(&mut o.pix, &Filter::Opacity(g.opacity)) }
                Some(o.pix)
            }
            _ => None,
        }
    }

    /// Mêle `s` à ce qui est là, selon la couverture du masque.
    fn blend_in(&mut self, s: &Surface, m: &Mask) {
        let f = s.frame();
        let w = self.pix.width() as usize;
        let n = f.w() as usize;
        for y in 0..f.h() as usize {
            let d0 = ((f.y0 - self.oy) as usize + y) * w + (f.x0 - self.ox) as usize;
            let (cov, src) = (&m.data()[y * n..][..n], &s.pix.data()[y * n * 4..][..n * 4]);
            let dst = &mut self.pix.data_mut()[d0 * 4..][..n * 4];
            for x in 0..n {
                match cov[x] {
                    0 => {}
                    255 => dst[x * 4..x * 4 + 4].copy_from_slice(&src[x * 4..x * 4 + 4]),
                    c => (0..4).for_each(|k| { let i = x * 4 + k; dst[i] = ((src[i] as u32 * c as u32 + dst[i] as u32 * (255 - c as u32) + 127) / 255) as u8 }),
                }
            }
        }
    }

    fn glyphs(&mut self, font: &FontSpec, glyphs: &[(u32, f32, f32)], color: Rgba, t: Transform) {
        if !upright(t) {
            // Tournées ou étirées : par leur contour.
            let mut pb = PathBuilder::new();
            for &(id, x, y) in glyphs {
                let mut at = (f32::NAN, f32::NAN);
                for l in lettres::outline(font, id) {
                    if (l[0], l[1]) != at { pb.move_to(l[0] + x, l[1] + y) }
                    pb.line_to(l[2] + x, l[3] + y);
                    at = (l[2], l[3]);
                }
            }
            if let Some(p) = pb.finish() {
                self.fill(&aire::flatten(&p, t), false, &Fill::Color(color), t);
            }
            return;
        }
        let f = FontSpec { size: font.size * t.sx, ..*font };
        let [r, g, b, _] = color.bytes();
        let alpha = (color.a * 256.0).round() as u32;
        for (id, q, py) in placed(glyphs, t) {
            let (ix, part) = (q.div_euclid(4), q.rem_euclid(4) as u8);
            let m = lettres::bitmap(&f, id, part);
            self.cover(&m, ix + m.left - self.ox, py + m.top - self.oy, [r, g, b], alpha);
        }
    }

    fn cover(&mut self, m: &lettres::Bitmap, x: i32, y: i32, c: [u8; 3], alpha: u32) {
        let (pw, ph) = (self.pix.width() as i32, self.pix.height() as i32);
        let (x0, x1) = (x.max(0), (x + m.w as i32).min(pw));
        if x0 >= x1 {
            return;
        }
        let data = self.pix.data_mut();
        for row in (-y).max(0)..(m.h as i32).min(ph - y) {
            let src = &m.cover[(row as usize * m.w as usize) + (x0 - x) as usize..][..(x1 - x0) as usize];
            let d = &mut data[((y + row) as usize * pw as usize + x0 as usize) * 4..][..src.len() * 4];
            tint_row(d, src, c, alpha);
        }
    }

    /// La lueur d'un trait dont les bouts sont hors du cadre (le front de lumière) : elle ne dépend que de la distance au
    /// trait. Faux : le trait est trop court, il faut la calculer en entier.
    fn line_shadow(&mut self, o: &Round, sigma: f32, color: Rgba, hole: Option<&Round>, t: Transform) -> bool {
        let k = t.sx.hypot(t.ky);
        let f = self.frame();
        let mut c = tiny_skia::Point::from_xy(o.x + o.w / 2.0, o.y + o.h / 2.0);
        t.map_point(&mut c);
        // Le long du trait (u), et en travers (v).
        let (ux, uy) = (t.sx / k, t.ky / k);
        let (half, thick) = (o.w * k / 2.0, o.h * k / 2.0);
        let empty = hole.map_or(-1.0, |h| h.h * k / 2.0);
        let reach = sigma * 3.0 + thick;
        let across = |x: f32, y: f32| (y - c.y) * ux - (x - c.x) * uy;
        let along = |x: f32, y: f32| (x - c.x) * ux + (y - c.y) * uy;
        let (x0, y0, x1, y1) = (f.x0 as f32, f.y0 as f32, f.x1 as f32, f.y1 as f32);
        if [(x0, y0), (x1, y0), (x0, y1), (x1, y1)].iter().any(|(x, y)| along(*x, *y).abs() > half - 3.0 * sigma) || uy.abs() < 0.05 {
            return false;
        }
        // Le profil d'une bande floutée, au huitième de pixel.
        const N: f32 = 8.0;
        let step = |d: f32| { let z = d / (sigma.max(0.05) * std::f32::consts::SQRT_2); let a = z.abs(); let u = 1.0 / (1.0 + 0.3275911 * a); let e = 1.0 - (((((1.061_405_4 * u - 1.453_152) * u) + 1.421_413_7) * u - 0.284_496_74) * u + 0.254_829_6) * u * (-a * a).exp(); 0.5 * (1.0 + e.copysign(z)) };
        let alpha = color.a * 255.0;
        let ramp: Vec<u32> = (0..=(reach * N) as usize + 1).map(|i| { let d = i as f32 / N; let out = (d - empty + 0.5).clamp(0.0, 1.0); ((step(d + thick) - step(d - thick)) * out * alpha * 257.0 + 0.5) as u32 }).collect();
        let [r, g, b, _] = color.bytes();
        let (pw, ox, oy) = (self.pix.width() as usize, self.ox, self.oy);
        let data = self.pix.data_mut();
        for y in f.y0..f.y1 {
            // Où cette ligne croise la bande.
            let yc = y as f32 + 0.5;
            let mid = c.x + (yc - c.y) * ux / uy;
            let w = reach / uy.abs();
            let (a, z) = (((mid - w).floor() as i32).max(f.x0), ((mid + w).ceil() as i32).min(f.x1));
            for x in a..z {
                let d = across(x as f32 + 0.5, yc).abs() * N;
                let Some(&a) = ramp.get(d as usize) else { continue };
                if a == 0 { continue }
                let i = ((y - oy) as usize * pw + (x - ox) as usize) * 4;
                let inv = 65535 - a;
                for (d, c) in data[i..i + 4].iter_mut().zip([r, g, b, 255]) { *d = ((c as u32 * a + *d as u32 * inv + 32767) / 65535) as u8 }
            }
        }
        true
    }

    /// L'ombre d'une boîte tournée : sa forme entière, floutée.
    fn turned_shadow(&mut self, o: &Round, sigma: f32, color: Rgba, hole: Option<&Round>, inset: Option<&Round>, t: Transform) {
        let pad = (sigma * 3.0).ceil() as i32 + 1;
        let Some(p) = o.path() else { return };
        if inset.is_none() && o.plain() && self.line_shadow(o, sigma, color, hole, t) {
            return;
        }
        let f = frame_of(&p, t, 0.0).grow(pad).cut(&self.frame().grow(pad));
        let mask = |r: &Round| r.path().and_then(|p| p.transform(t)).and_then(|p| exact_mask(&p, f));
        let Some(mut m) = mask(o) else { return };
        blur_mask(&mut m, sigma);
        let (hole, inset) = (hole.and_then(mask), inset.and_then(mask));
        let Some(mut s) = Surface::new(f) else { return };
        let c = [color.r, color.g, color.b, 1.0];
        for (i, d) in s.pix.data_mut().chunks_exact_mut(4).enumerate() {
            let mut a = m.data()[i] as f32 / 255.0;
            if let Some(c) = &inset { a = (1.0 - a) * c.data()[i] as f32 / 255.0 }
            if let Some(c) = &hole { a *= 1.0 - c.data()[i] as f32 / 255.0 }
            a *= color.a;
            for (d, c) in d.iter_mut().zip(c) { *d = (c * a * 255.0 + 0.5) as u8 }
        }
        self.put(&s.pix, f, 1.0, BlendMode::SourceOver);
    }

    fn shadow(&mut self, o: &Round, blur: f32, color: Rgba, hole: Option<&Round>, inset: Option<&Round>, t: Transform) {
        // Étirée d'un seul côté, l'ombre garde le flou du plus grand.
        let k = t.sx.hypot(t.ky).max(t.sy.hypot(t.kx));
        let sigma = blur / 2.0 * k;
        if t.kx != 0.0 || t.ky != 0.0 {
            return self.turned_shadow(o, sigma, color, hole, inset, t);
        }
        let big = |r: &Round| Round { x: r.x * t.sx + t.tx, y: r.y * t.sy + t.ty, w: r.w * t.sx, h: r.h * t.sy, r: r.r.map(|(a, b)| (a * k, b * k)) };
        let (o, hole, inset) = (big(o), hole.map(&big), inset.map(&big));
        // Neuf morceaux : seuls les coins sont calculés, le milieu s'étire. Une ombre ne dépend plus de la taille.
        let pad = (sigma * 3.0).ceil() + 1.0;
        let rm = o.r.iter().fold(0f32, |m, v| m.max(v.0).max(v.1));
        let edge = (rm + 2.0 * pad).ceil();
        let (x0, y0) = (o.x.round(), o.y.round());
        let (w, h) = ((o.x + o.w).round() - x0, (o.y + o.h).round() - y0);
        let (cw, ch) = (w.min(2.0 * edge + 1.0), h.min(2.0 * edge + 1.0));
        if cw <= 0.0 || ch <= 0.0 {
            return;
        }
        let key = o.r.iter().fold(Sig::new(7).f(&[cw, ch, sigma]), |s, r| s.f(&[r.0, r.1])).0;
        let m = cover(key, (cw + 2.0 * pad) as i32, (ch + 2.0 * pad) as i32, || {
            let mut m = exact_mask(&Round { x: pad, y: pad, w: cw, h: ch, r: o.r }.path()?, Frame { x0: 0, y0: 0, x1: (cw + 2.0 * pad) as i32, y1: (ch + 2.0 * pad) as i32 })?;
            blur_mask(&mut m, sigma);
            Some(m)
        });
        let Some(m) = m else { return };
        let (mw, mh) = (m.width() as i32, m.height() as i32);
        let area = inset.as_ref().unwrap_or(&o);
        let p = if inset.is_some() { 0.0 } else { pad };
        let f = Frame { x0: (area.x - p).floor() as i32, y0: (area.y - p).floor() as i32, x1: (area.x + area.w + p).ceil() as i32, y1: (area.y + area.h + p).ceil() as i32 }.cut(&self.frame());
        if f.is_empty() {
            return;
        }
        let cut = |r: &Round| { exact_mask(&r.path()?, f) };
        // Le cœur de la boîte reste vide : sur ces lignes, l'ombre ne se parcourt que de part et d'autre.
        let core = hole.as_ref().map_or(Frame::EMPTY, |h| { let r = h.r.iter().fold(0f32, |m, v| m.max(v.0).max(v.1)) + 1.0; Frame { x0: (h.x + 1.0).ceil() as i32, y0: (h.y + r).ceil() as i32, x1: (h.x + h.w - 1.0).floor() as i32, y1: (h.y + h.h - r).floor() as i32 } }).cut(&f);
        let (hole, inset) = (hole.as_ref().and_then(cut), inset.as_ref().and_then(cut));
        // D'un pixel de l'écran à celui du modèle : les bords tels quels, le milieu pris au centre.
        let pick = |v: i32, from: f32, len: f32, n: i32, c: f32| { let i = v - (from - pad) as i32; let total = (len + 2.0 * pad) as i32; if len <= c { i } else if i < n / 2 { i } else if i >= total - n / 2 { n - (total - i) } else { n / 2 } };
        let columns: Vec<i32> = (f.x0..f.x1).map(|x| pick(x, x0, w, mw, cw)).collect();
        let [r, g, b, _] = color.bytes();
        let alpha = (color.a * 256.0).round() as u32;
        let (pw, n) = (self.pix.width() as usize, f.w() as usize);
        let (mut line, mut held, mut cover) = (vec![0u8; n], i32::MIN, vec![0u8; n]);
        for y in f.y0..f.y1 {
            let my = pick(y, y0, h, mh, ch);
            // Les lignes du milieu sont toutes la même.
            if my != held {
                held = my;
                if (0..mh).contains(&my) { let m = &m.data()[(my * mw) as usize..][..mw as usize]; line.iter_mut().zip(&columns).for_each(|(l, x)| *l = m.get(*x as usize).copied().unwrap_or(0)) } else { line.fill(0) }
            }
            let row = (y - f.y0) as usize * n;
            cover.copy_from_slice(&line);
            if let Some(c) = &inset { cover.iter_mut().zip(&c.data()[row..]).for_each(|(a, c)| *a = ((255 - *a as u32) * *c as u32 / 255) as u8) }
            if let Some(c) = &hole { cover.iter_mut().zip(&c.data()[row..]).for_each(|(a, c)| *a = (*a as u32 * (255 - *c as u32) / 255) as u8) }
            let at = ((y - self.oy) as usize * pw + (f.x0 - self.ox) as usize) * 4;
            let d = &mut self.pix.data_mut()[at..at + n * 4];
            if y >= core.y0 && y < core.y1 {
                let (from, to) = ((core.x0 - f.x0) as usize, (core.x1 - f.x0) as usize);
                tint_row(&mut d[..from * 4], &cover[..from], [r, g, b], alpha);
                tint_row(&mut d[to * 4..], &cover[to..], [r, g, b], alpha);
            } else {
                tint_row(d, &cover, [r, g, b], alpha);
            }
        }
    }
}

/// Le même geste, sur une image `k` fois plus grande. Rien pour ce qui a son propre repère.
fn shrunk(o: &Op, k: f32) -> Option<Op> {
    let m = Transform::from_scale(k, k);
    let path = |p: &Rc<Path>| (**p).clone().transform(m).map(Rc::new);
    let what = match &o.what {
        What::Hole { .. } | What::Glass { .. } | What::Couche(_) => return None,
        What::Group(g) => {
            if g.mask.is_some() { return None }
            let filters = g.filters.iter().map(|f| match f { Filter::Blur(b) => Filter::Blur(b * k), Filter::Drop(d) => Filter::Drop(Shadow { x: d.x * k, y: d.y * k, blur: d.blur * k, ..d.clone() }), f => f.clone() }).collect();
            let clip = match &g.clip { Some(c) => Some(path(c)?), None => None };
            What::Group(Group { ops: g.ops.iter().map(|o| shrunk(o, k)).collect::<Option<Vec<_>>>()?.into(), clip, square: false, filters, ..g.clone() })
        }
        w => w.clone(),
    };
    let f = |v: i32| v as f32 * k;
    Some(Op { frame: Frame { x0: f(o.frame.x0).floor() as i32, y0: f(o.frame.y0).floor() as i32, x1: f(o.frame.x1).ceil() as i32, y1: f(o.frame.y1).ceil() as i32 }, sig: Sig(o.sig).f(&[k]).0, t: o.t.post_concat(m), what })
}

/// Ce geste cache-t-il tout ce cadre ?
fn covers(o: &Op, f: &Frame) -> bool {
    if o.frame.cut(f) != *f { return false }
    match &o.what {
        What::Fill { path, ink: Fill::Color(c), .. } if c.a >= 1.0 && upright(o.t) => {
            // Le cadre revient dans le repère de la boîte.
            let (k, x, y) = (1.0 / o.t.sx, o.t.tx, o.t.ty);
            boxed_in(path, [(f.x0 as f32 - x) * k, (f.y0 as f32 - y) * k, (f.x1 as f32 - x) * k, (f.y1 as f32 - y) * k])
        }
        What::Group(g) if g.opacity >= 1.0 && g.filters.is_empty() && g.mask.is_none() && !g.blend && !g.multiply => g.clip.as_ref().is_none_or(|c| within(c, f)) && g.ops.iter().any(|o| covers(o, f)),
        What::Couche(c) if c.opacity >= 1.0 && couches::slides(&c.m) && c.clip.as_ref().is_none_or(|c| within(c, f)) => { let b = c.back(f); c.ops.iter().any(|o| covers(o, &b)) }
        _ => false,
    }
}

/// Ce cadre est-il à l'intérieur d'une boîte aux coins ronds, loin de ses coins ? Tout autre tracé : non.
fn boxed_in(path: &Path, f: [f32; 4]) -> bool {
    let b = path.bounds();
    if f[0] < b.left() || f[1] < b.top() || f[2] > b.right() || f[3] > b.bottom() { return false }
    let r = path.points().iter().try_fold(0f32, |r, p| {
        let (x, y) = ((p.x - b.left()).min(b.right() - p.x), (p.y - b.top()).min(b.bottom() - p.y));
        (x.min(y) == 0.0).then(|| r.max(if y == 0.0 { x } else { y }))
    });
    // Un seul contour : un anneau a un trou.
    let Some(r) = r.filter(|r| *r * 2.0 < b.width().min(b.height()) && path.segments().filter(|s| matches!(s, tiny_skia::PathSegment::MoveTo(_))).count() == 1) else { return false };
    f[0] >= b.left() + r && f[2] <= b.right() - r || f[1] >= b.top() + r && f[3] <= b.bottom() - r
}

fn within(p: &Path, f: &Frame) -> bool {
    boxed_in(p, [f.x0 as f32, f.y0 as f32, f.x1 as f32, f.y1 as f32]) || holds(p, f)
}

/// Un contour droit et sans creux contient-il ce cadre ?
fn holds(p: &Path, f: &Frame) -> bool {
    let l = aire::flatten(p, Transform::identity());
    if l.len() > 12 { return false }
    let turn: f32 = l.iter().map(|l| l[0] * l[3] - l[2] * l[1]).sum();
    [(f.x0, f.y0), (f.x1, f.y0), (f.x1, f.y1), (f.x0, f.y1)].iter().all(|&(x, y)| l.iter().all(|l| ((l[2] - l[0]) * (y as f32 - l[1]) - (l[3] - l[1]) * (x as f32 - l[0])) * turn.signum() >= 0.0))
}

/// Ni tournées ni étirées.
fn upright(t: Transform) -> bool {
    t.kx == 0.0 && t.ky == 0.0 && (t.sx - t.sy).abs() <= 1e-4 && t.sx > 0.0
}

/// Où tombe chaque lettre : au quart de pixel en largeur, au pixel en hauteur.
fn placed(glyphs: &[(u32, f32, f32)], t: Transform) -> Vec<(u32, i32, i32)> {
    glyphs.iter().map(|&(id, x, y)| (id, ((x * t.sx + t.tx) * 4.0).round() as i32, (y * t.sy + t.ty).round() as i32)).collect()
}

/// Les bords d'une forme, comme les pose Skia (donc Chrome) : la hauteur de chaque sommet se cale au quart de pixel, sauf
/// pour un rectangle droit ; une courbe se coupe en peu de morceaux, que l'œil ne voit pas, mais qui se retrouvent ici.
fn edges(p: &Path, t: Transform) -> Vec<[f32; 4]> {
    use tiny_skia::{PathSegment as S, Point};
    let b = p.bounds();
    let straight = p.points().len() <= 5 && t.kx == 0.0 && t.ky == 0.0 && p.points().iter().all(|q| (q.x == b.left() || q.x == b.right()) && (q.y == b.top() || q.y == b.bottom()));
    if straight { return aire::flatten(p, t) }
    let q = |y: f32| (y * 4.0).round() / 4.0;
    let m = |mut p: Point| { t.map_point(&mut p); (p.x, p.y) };
    let mut o: Vec<[f32; 4]> = Vec::with_capacity(p.points().len() * 3);
    let (mut at, mut start) = ((0f32, 0f32), (0f32, 0f32));
    let line = |o: &mut Vec<[f32; 4]>, a: (f32, f32), b: (f32, f32)| if q(a.1) != q(b.1) { o.push([a.0, q(a.1), b.0, q(b.1)]) };
    for s in p.segments() {
        match s {
            S::MoveTo(p) => { line(&mut o, at, start); at = m(p); start = at }
            S::LineTo(p) => { let b = m(p); line(&mut o, at, b); at = b }
            S::QuadTo(b, c) => { let (b, c) = (m(b), m(c)); curve(&mut o, &[at, b, c]); at = c }
            S::CubicTo(b, c, d) => { let (b, c, d) = (m(b), m(c), m(d)); curve(&mut o, &[at, b, c, d]); at = d }
            S::Close => { line(&mut o, at, start); at = start }
        }
    }
    line(&mut o, at, start);
    o
}

/// Une courbe, coupée là où elle change de sens en hauteur, puis en deux, quatre, huit morceaux selon sa flèche.
fn curve(o: &mut Vec<[f32; 4]>, p: &[(f32, f32)]) {
    let y = |i: usize| p[i].1;
    let mut cuts = vec![0.0f32];
    if p.len() == 3 {
        let d = y(0) - 2.0 * y(1) + y(2);
        if d != 0.0 { cuts.push((y(0) - y(1)) / d) }
    } else {
        let (a, b, c) = (y(3) - y(0) + 3.0 * (y(1) - y(2)), 2.0 * (y(0) - 2.0 * y(1) + y(2)), y(1) - y(0));
        if a.abs() < 1e-6 { if b != 0.0 { cuts.push(-c / b) } } else {
            let d = b * b - 4.0 * a * c;
            if d > 0.0 { let r = d.sqrt(); let (u, v) = ((-b - r) / (2.0 * a), (-b + r) / (2.0 * a)); cuts.push(u.min(v)); cuts.push(u.max(v)) }
        }
    }
    cuts.retain(|t| *t >= 0.0 && *t < 1.0);
    cuts.push(1.0);
    for w in cuts.windows(2) {
        if w[1] - w[0] < 1e-5 { continue }
        let mut c = piece(p, w[0], w[1]);
        let down = c[0].1 <= c[c.len() - 1].1;
        if !down { c.reverse() }
        let k = |v: f32| (v * 256.0) as i64;
        let bend = |f: &dyn Fn(usize) -> f32| if c.len() == 3 { (2 * k(f(1)) - k(f(0)) - k(f(2))) >> 2 } else {
            let (a, b, d, e) = (k(f(0)), k(f(1)), k(f(2)), k(f(3)));
            (((a * 8 - b * 15 + 6 * d + e) * 19) >> 9).abs().max((((a + 6 * b - d * 15 + e * 8) * 19) >> 9).abs())
        };
        let (dx, dy) = (bend(&|i| c[i].0).abs(), bend(&|i| c[i].1).abs());
        let far = ((dx.max(dy) + dx.min(dy) / 2 + 16) >> 5) as u32;
        let shift = ((32 - far.leading_zeros()) / 2 + (c.len() == 4) as u32).clamp(1, 6);
        let n = 1u32 << shift;
        let q = |y: f32| (y * 4.0).round() / 4.0;
        let end = q(c[c.len() - 1].1);
        // Le premier sommet se cale, et entraîne les suivants.
        let shift_y = q(c[0].1) - c[0].1;
        let (mut from, mut old) = ((c[0].0, q(c[0].1)), c[0]);
        for i in 1..=n {
            let new = if i == n { c[c.len() - 1] } else { let p = point(&c, i as f32 / n as f32); (p.0, p.1 + shift_y) };
            let mut to = (new.0, q(new.1).min(end));
            // Un long morceau s'arrête sur une ligne entière.
            if c.len() == 3 && i < n && new.1 - old.1 >= 2.0 {
                let y = new.1.round().min(end);
                if new.1 != from.1 { to = (new.0 - (new.0 - from.0) / (new.1 - from.1) * (new.1 - y), y) }
            }
            old = new;
            if to.1 <= from.1 && i < n { continue }
            if to.1 > from.1 { o.push(if down { [from.0, from.1, to.0, to.1] } else { [to.0, to.1, from.0, from.1] }) }
            from = to;
        }
    }
}
fn point(p: &[(f32, f32)], t: f32) -> (f32, f32) {
    let s = 1.0 - t;
    let k: &[f32] = &if p.len() == 3 { [s * s, 2.0 * s * t, t * t, 0.0] } else { [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t] };
    p.iter().zip(k).fold((0.0, 0.0), |a, (p, k)| (a.0 + p.0 * k, a.1 + p.1 * k))
}
/// Le morceau d'une courbe entre deux instants.
fn piece(p: &[(f32, f32)], a: f32, b: f32) -> Vec<(f32, f32)> {
    if a == 0.0 && b == 1.0 { return p.to_vec() }
    let mix = |p: (f32, f32), q: (f32, f32), t: f32| (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t);
    // Un point de contrôle est la forme polaire de la courbe : `b` pris autant de fois que son rang, `a` le reste.
    (0..p.len()).map(|i| {
        let mut l = p.to_vec();
        for r in 0..p.len() - 1 { let t = if r < i { b } else { a }; l = l.windows(2).map(|w| mix(w[0], w[1], t)).collect() }
        l[0]
    }).collect()
}

/// La couverture d'une forme, pixel par pixel.
fn exact_mask(p: &Path, f: Frame) -> Option<Mask> {
    let mut m = Mask::new(f.w() as u32, f.h() as u32)?;
    let w = f.w() as usize;
    let d = m.data_mut();
    aire::spans(&aire::flatten(p, Transform::identity()), false, &f, |y, a, b, c| d[(y - f.y0) as usize * w + (a - f.x0) as usize..(y - f.y0) as usize * w + (b - f.x0) as usize].fill(c));
    Some(m)
}

/// Un calque coûteux (image à sa taille, dégradé, flou), gardé tant qu'il sert.
fn layer(sig: u64, f: Frame, make: impl FnOnce() -> Option<Pixmap>) -> Option<Rc<Pixmap>> {
    let k = (sig, f.w(), f.h());
    if let Some(p) = PICTURES.with_borrow_mut(|s| s.layers.get(&k)) { return Some(p) }
    let p = Rc::new(make()?);
    PICTURES.with_borrow_mut(|s| s.layers.put(k, p.clone(), p.data().len(), 24 << 20));
    Some(p)
}

/// De même pour une couverture : une ombre, un halo.
fn cover(sig: u64, w: i32, h: i32, make: impl FnOnce() -> Option<Mask>) -> Option<Rc<Mask>> {
    let k = (sig, w, h);
    if let Some(p) = PICTURES.with_borrow_mut(|s| s.covers.get(&k)) { return Some(p) }
    let p = Rc::new(make()?);
    PICTURES.with_borrow_mut(|s| s.covers.put(k, p.clone(), p.data().len(), 8 << 20));
    Some(p)
}

/// Un nombre au 256e : une même place se retrouve d'un bout à l'autre de l'écran, sans la poussière des calculs.
fn fine(v: f32) -> f32 {
    (v * 256.0).round() / 256.0
}

fn paint(i: &Fill, aa: bool) -> Paint<'static> {
    let col = |c: Rgba| tiny_skia::Color::from_rgba(c.r.clamp(0.0, 1.0), c.g.clamp(0.0, 1.0), c.b.clamp(0.0, 1.0), c.a.clamp(0.0, 1.0)).unwrap_or(tiny_skia::Color::TRANSPARENT);
    let list = |s: &[(f32, Rgba)], a: f32, b: f32| s.iter().map(|(p, c)| GradientStop::new((p - a) / (b - a).max(1e-6), col(*c))).collect::<Vec<_>>();
    let shader = match i {
        Fill::Color(c) => Some(Shader::SolidColor(col(*c))),
        Fill::Linear { from, to, stops, repeat } => {
            // Les places hors de 0 à 1 (longueurs en pixels) déplacent les deux bouts du dégradé.
            let (a, b) = (stops.first().map_or(0.0, |s| s.0.min(0.0)), stops.last().map_or(1.0, |s| s.0.max(1.0)));
            let (a, b) = if *repeat { (stops[0].0, stops[stops.len() - 1].0) } else { (a, b) };
            let at = |t: f32| tiny_skia::Point::from_xy(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            tiny_skia::LinearGradient::new(at(a), at(b), list(stops, a, b), if *repeat { SpreadMode::Repeat } else { SpreadMode::Pad }, Transform::identity())
        }
        Fill::Radial { at, r, stops } => {
            let b = stops.last().map_or(1.0, |s| s.0.max(1.0));
            let c = tiny_skia::Point::from_xy(0.0, 0.0);
            tiny_skia::RadialGradient::new(c, c, b, list(stops, 0.0, b), SpreadMode::Pad, Transform::from_row(r.0, 0.0, 0.0, r.1, at.0, at.1))
        }
    };
    // Un dégradé se calcule en nombres à virgule : en entiers, chaque voile superposé éclaircit d'un niveau.
    Paint { force_hq_pipeline: !matches!(i, Fill::Color(_)), shader: shader.unwrap_or(Shader::SolidColor(tiny_skia::Color::TRANSPARENT)), anti_alias: aa, ..Paint::default() }
}

impl Scene {
    /// Ce qui a changé depuis l'image d'avant : quelques cadres, à redessiner et à renvoyer à l'écran.
    pub fn damage(&self, before: &Scene, all: Frame) -> Vec<Frame> {
        Scene::between(&before.ops, &self.ops, all)
    }

    pub(super) fn between(before: &[Op], now: &[Op], all: Frame) -> Vec<Frame> {
        let mut o = Vec::new();
        differ(before, now, &all, &mut o);
        // Un verre montre ce qui est dessous : dès qu'un pixel change sous lui, ou près de lui, il se refait entier.
        let mut glass = Vec::new();
        panes(now, &mut glass);
        for (f, pad) in glass {
            if o.iter().any(|c| !c.cut(&f.grow(pad)).is_empty()) {
                o.push(f.grow(pad));
            }
        }
        tidy(o.into_iter().map(|f| f.cut(&all)), CUTS)
    }
}

/// Des cadres qui se touchent n'en font qu'un, si cela n'ajoute presque rien ; jamais plus de `most`.
pub(super) fn tidy(l: impl IntoIterator<Item = Frame>, most: usize) -> Vec<Frame> {
    let mut out: Vec<Frame> = Vec::new();
    for f in l.into_iter().filter(|f| !f.is_empty()) {
        let mut f = f;
        while let Some(i) = out.iter().position(|q| { let j = q.join(&f); j.area() <= (q.area() + f.area()) * 5 / 4 }) {
            f = f.join(&out.swap_remove(i));
        }
        out.push(f);
    }
    while out.len() > most {
        let f = out.pop().unwrap();
        let i = (0..out.len()).min_by_key(|i| out[*i].join(&f).area() - out[*i].area()).unwrap();
        out[i] = out[i].join(&f);
    }
    out
}

fn panes(ops: &[Op], out: &mut Vec<(Frame, i32)>) {
    for o in ops {
        match &o.what {
            What::Glass { filters, .. } => out.push((o.frame, filters.iter().map(|x| if let Filter::Blur(b) = x { (b * 3.0).ceil() as i32 } else { 0 }).max().unwrap_or(0))),
            What::Group(g) => panes(&g.ops, out),
            What::Couche(c) if c.flat => {
                let mut l = Vec::new();
                panes(&c.ops, &mut l);
                out.extend(l.into_iter().map(|(f, p)| (couches::map(&c.m, &f).cut(&o.frame), p)));
            }
            _ => {}
        }
    }
}

fn differ(a: &[Op], b: &[Op], clip: &Frame, out: &mut Vec<Frame>) {
    let same = |x: &Op, y: &Op| x.sig == y.sig && x.frame == y.frame;
    let (mut p, mut q) = (Vec::with_capacity(a.len()), Vec::with_capacity(b.len()));
    couches::plain(a, &mut p);
    couches::plain(b, &mut q);
    let head = p.iter().zip(&q).take_while(|(x, y)| same(x, y)).count();
    let tail = p[head..].iter().rev().zip(q[head..].iter().rev()).take_while(|(x, y)| same(x, y)).count();
    let (a, b) = (&p[head..p.len() - tail], &q[head..q.len() - tail]);
    if a.len() == b.len() {
        a.iter().zip(b).filter(|(x, y)| !same(x, y)).for_each(|(x, y)| pair(x, y, clip, out));
        return;
    }
    // Une couche que l'on retrouve ne se refait pas pour ce qui est venu à côté d'elle.
    let twin = |x: &Op, l: &[&Op]| if let What::Couche(c) = &x.what { l.iter().position(|y| matches!(&y.what, What::Couche(d) if c.id == d.id)) } else { None };
    let (mut a, mut b) = (a.to_vec(), b.to_vec());
    let mut i = 0;
    while i < a.len() {
        if let Some(j) = twin(a[i], &b) { let (x, y) = (a.remove(i), b.remove(j)); if !same(x, y) { pair(x, y, clip, out) } } else { i += 1 }
    }
    let known: HashSet<(u64, i32, i32)> = b.iter().map(|o| (o.sig, o.frame.x0, o.frame.y0)).collect();
    let old: HashSet<(u64, i32, i32)> = a.iter().map(|o| (o.sig, o.frame.x0, o.frame.y0)).collect();
    a.iter().filter(|o| !known.contains(&(o.sig, o.frame.x0, o.frame.y0))).for_each(|o| parts(o, clip, out));
    b.iter().filter(|o| !old.contains(&(o.sig, o.frame.x0, o.frame.y0))).for_each(|o| parts(o, clip, out));
}

/// Ce qui change d'un geste à celui qui a pris sa place.
fn pair(x: &Op, y: &Op, clip: &Frame, out: &mut Vec<Frame>) {
    match (&x.what, &y.what) {
        (What::Group(g), What::Group(h)) if g.filters.is_empty() && h.filters.is_empty() && g.opacity == h.opacity && g.mask.is_none() && h.mask.is_none() && g.clip == h.clip => {
            let c = x.frame.join(&y.frame).cut(clip);
            differ(&g.ops, &h.ops, &c, out);
        }
        (What::Couche(g), What::Couche(h)) if g.posed_like(h) => {
            let c = x.frame.join(&y.frame).cut(clip);
            let mut l = Vec::new();
            differ(&g.ops, &h.ops, &h.back(&c), &mut l);
            out.extend(l.into_iter().map(|f| couches::map(&h.m, &if couches::slides(&h.m) { f } else { f.grow(1) }).cut(&c)));
        }
        (What::Couche(g), What::Couche(h)) if g.id == h.id && g.m == h.m && g.opacity == h.opacity && g.clip.is_some() && h.clip.is_some() => {
            // Seule sa découpe avance : la bande entre l'ancienne et la neuve, et ce qui change dedans.
            let c = x.frame.join(&y.frame).cut(clip);
            let mut l = Vec::new();
            differ(&g.ops, &h.ops, &h.back(&c), &mut l);
            out.extend(l.into_iter().map(|f| couches::map(&h.m, &if couches::slides(&h.m) { f } else { f.grow(1) }).cut(&y.frame).cut(clip)));
            let (p, q) = (aire::flatten(g.clip.as_ref().unwrap(), Transform::identity()), aire::flatten(h.clip.as_ref().unwrap(), Transform::identity()));
            slabs(&c, out, |a, b| {
                let (u, v) = (reach(&p, a, b), reach(&q, a, b));
                match (u, v) {
                    (Some(u), Some(v)) => {
                        // De chaque côté, d'un bord extrême à l'autre des deux découpes dans cette bande.
                        let (l, r) = ((u.0.min(v.0), u.1.max(v.1)), (u.2.min(v.2), u.3.max(v.3)));
                        [(u.0 != v.0 || u.1 != v.1).then_some(l), (u.2 != v.2 || u.3 != v.3).then_some(r)]
                    }
                    (u, v) => [u.or(v).map(|r| (r.0, r.3)), None],
                }
            });
        }
        _ => { parts(x, clip, out); parts(y, clip, out) }
    }
}

/// Des cadres à redessiner, au plus : deux fois les bandes d'un écran.
const CUTS: usize = 48;
/// La hauteur d'une bande, et la surface en dessous de laquelle un cadre entier suffit.
const SLAB: i32 = 48;
const LARGE: i64 = 1 << 17;

/// Un cadre en bandes : `f` dit, pour celle qui va de `a` à `b`, d'où à où elle change (deux morceaux au plus).
fn slabs(all: &Frame, out: &mut Vec<Frame>, f: impl Fn(f32, f32) -> [Option<(f32, f32)>; 2]) {
    let mut y = all.y0;
    while y < all.y1 {
        let z = (y + SLAB).min(all.y1);
        for (a, b) in f(y as f32, z as f32).into_iter().flatten() {
            out.push(Frame { x0: a.floor() as i32 - 1, y0: y, x1: b.ceil() as i32 + 1, y1: z }.cut(all));
        }
        y = z;
    }
}

/// Entre deux hauteurs, d'où à où vont le bord gauche et le bord droit d'un contour sans creux.
fn reach(p: &[[f32; 4]], a: f32, b: f32) -> Option<(f32, f32, f32, f32)> {
    let at = |l: &[f32; 4], y: f32| if l[3] == l[1] { l[0] } else { l[0] + (l[2] - l[0]) * ((y - l[1]) / (l[3] - l[1])).clamp(0.0, 1.0) };
    // Le bord droit et le bord gauche à chaque hauteur où quelque chose tourne.
    let mut ys = vec![a, b];
    ys.extend(p.iter().flat_map(|l| [l[1], l[3]]).filter(|y| *y > a && *y < b));
    let mut o: Option<(f32, f32, f32, f32)> = None;
    for y in ys {
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for l in p.iter().filter(|l| l[1].min(l[3]) <= y && l[1].max(l[3]) >= y) {
            let (u, v) = if l[1] == l[3] { (l[0], l[2]) } else { let x = at(l, y); (x, x) };
            lo = lo.min(u).min(v);
            hi = hi.max(u).max(v);
        }
        if lo <= hi { o = Some(o.map_or((lo, lo, hi, hi), |r| (r.0.min(lo), r.1.max(lo), r.2.min(hi), r.3.max(hi)))) } else {
            // Le contour finit ici : la bande entière est en jeu.
            continue;
        }
    }
    // Il commence ou finit dans la bande : ses deux bords s'y rejoignent, tout ce qu'il y a est en jeu.
    let (top, bottom) = p.iter().fold((f32::MAX, f32::MIN), |t, l| (t.0.min(l[1]).min(l[3]), t.1.max(l[1]).max(l[3])));
    o.map(|r| if top > a || bottom < b { (r.0, r.3, r.0, r.3) } else { r })
}

/// Un trait penché : son cadre est presque vide.
fn leans(o: &Op) -> bool {
    match &o.what { What::Group(g) => g.ops.iter().all(leans), _ => o.t.kx != 0.0 || o.t.ky != 0.0 }
}

/// Le cadre d'un geste ; un long trait penché (le front de lumière) en bandes, le long de ce qu'il couvre vraiment.
fn parts(o: &Op, clip: &Frame, out: &mut Vec<Frame>) {
    let f = o.frame.cut(clip);
    let turned = |path: Option<Path>| path.and_then(|p| p.transform(o.t)).map(|p| aire::flatten(&p, Transform::identity()));
    let shape = if f.area() < LARGE || o.t.kx == 0.0 && o.t.ky == 0.0 { None } else {
        match &o.what {
            What::Shadow { shape, blur, inset: None, .. } => turned(Round { r: [(0.0, 0.0); 4], ..shape.grow(blur * 1.5 + 2.0) }.path()),
            What::Fill { path, .. } => turned(Some((**path).clone())),
            _ => None,
        }
    };
    if let (true, What::Group(Group { ops, filters, .. })) = (f.area() >= LARGE, &o.what) && ops.len() <= 4 && filters.is_empty() && ops.iter().all(leans) {
        return ops.iter().for_each(|o| parts(o, &f, out));
    }
    match shape {
        Some(p) => slabs(&f, out, |a, b| [reach(&p, a, b).map(|r| (r.0, r.3)), None]),
        None => out.push(f),
    }
}
