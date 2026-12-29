//! Les couches : ce qui bouge d'un bloc (une page qui descend, une tuile qui grandit, une surface qui s'ouvre, une zone
//! qui défile) se dessine une fois sur sa propre feuille, puis se pose à sa place du moment. Une image d'un mouvement ne
//! coûte plus que cette pose, et ce qui change vraiment dedans.
//!
//! Une pose est arrondie au pixel, ou étirée : l'écran arrêté, lui, se redessine toujours à la lettre
//! ([`super::fenetre::Window::paint`]). Une zone qui défile fait exception : son défilement est en pixels entiers, elle est
//! exacte dans les deux cas.

use super::aire;
use super::peint::{Frame, Op, Scene, Surface, What};
use super::pixels::{blend_row, stretch};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use tiny_skia::{Path, Transform};

/// Un morceau d'écran dessiné à sa place arrêtée, posé ailleurs par `m`.
#[derive(Clone)]
pub struct Couche {
    /// La fenêtre, l'élément.
    pub id: (u64, u64),
    pub ops: Rc<[Op]>,
    pub m: Transform,
    pub opacity: f32,
    pub clip: Option<Rc<Path>>,
    /// Ce que l'on en voit, dans son repère, et ce qu'elle a en tout.
    pub need: Frame,
    pub full: Frame,
    /// Elle regarde ce qui est dessous (un verre, un mélange) : pas de feuille à part.
    pub flat: bool,
    /// Elle ne bouge pas en ce moment : ce qu'elle contient se dessine sans feuille.
    pub still: bool,
}

struct Sheet {
    ops: Rc<[Op]>,
    surface: Surface,
    stamp: u64,
}

thread_local! {
    static SHEETS: RefCell<HashMap<(u64, u64), Sheet>> = RefCell::default();
    static STAMP: Cell<u64> = const { Cell::new(0) };
    static MOVING: Cell<bool> = const { Cell::new(false) };
}

/// Une image commence. `moving` : les couches ont leur feuille ; sinon tout se dessine à la lettre.
pub fn begin(moving: bool) {
    STAMP.set(STAMP.get() + 1);
    MOVING.set(moving);
}

/// Rend les feuilles de cette fenêtre qui ne servent plus.
pub fn keep(window: u64, held: &HashSet<u64>) {
    SHEETS.with_borrow_mut(|s| s.retain(|k, _| k.0 != window || held.contains(&k.1)));
}

/// L'écran est arrêté : les feuilles les plus récentes restent, pour le geste d'après, dans la limite de `most` octets.
pub fn rest(window: u64, most: usize) {
    // Un fil qui finit a déjà rendu les siennes.
    let _ = SHEETS.try_with(|s| {
        let mut s = s.borrow_mut();
        let mut l: Vec<_> = s.iter().filter(|(k, _)| k.0 == window).map(|(k, v)| (v.stamp, v.surface.pix.data().len(), *k)).collect();
        l.sort_unstable_by_key(|x| std::cmp::Reverse(x.0));
        let mut sum = 0;
        for (_, n, k) in l {
            sum += n;
            if sum > most { s.remove(&k); }
        }
    });
}

/// Les octets des feuilles gardées.
pub fn bytes() -> usize {
    SHEETS.with_borrow(|s| s.values().map(|s| s.surface.pix.data().len()).sum())
}

/// Un simple déplacement ?
pub fn slides(m: &Transform) -> bool {
    m.sx == 1.0 && m.sy == 1.0 && m.kx == 0.0 && m.ky == 0.0
}

/// Un cadre, par une matrice sans rotation.
pub fn map(m: &Transform, f: &Frame) -> Frame {
    if f.is_empty() { return Frame::EMPTY }
    if slides(m) {
        let (x, y) = (m.tx.round() as i32, m.ty.round() as i32);
        return Frame { x0: f.x0 + x, y0: f.y0 + y, x1: f.x1 + x, y1: f.y1 + y };
    }
    let g = |v: i32, s: f32, t: f32| v as f32 * s + t;
    Frame { x0: g(f.x0, m.sx, m.tx).floor() as i32, y0: g(f.y0, m.sy, m.ty).floor() as i32, x1: g(f.x1, m.sx, m.tx).ceil() as i32, y1: g(f.y1, m.sy, m.ty).ceil() as i32 }
}

impl Couche {
    /// À sa place, entière : la même chose que ce qu'elle contient, dessiné sans elle.
    pub fn home(&self) -> bool {
        slides(&self.m) && self.m.tx == 0.0 && self.m.ty == 0.0 && self.opacity >= 1.0 && self.clip.is_none()
    }
    pub fn back(&self, f: &Frame) -> Frame {
        self.m.invert().map_or(self.full, |i| map(&i, f))
    }
    /// Deux couches qui ne diffèrent que par ce qu'elles contiennent.
    pub fn posed_like(&self, o: &Couche) -> bool {
        self.id == o.id && self.m == o.m && self.opacity == o.opacity && self.clip == o.clip
    }

    /// Sa feuille, à jour.
    fn sheet(&self) -> Option<Sheet> {
        let stamp = STAMP.get();
        let old = SHEETS.with_borrow_mut(|s| s.remove(&self.id));
        let Some(mut k) = old else {
            let mut surface = Surface::new(self.need)?;
            surface.draw(&self.ops);
            return Some(Sheet { ops: self.ops.clone(), surface, stamp });
        };
        if k.stamp == stamp { return Some(k) }
        k.stamp = stamp;
        let had = k.surface.frame();
        let mut cuts = if Rc::ptr_eq(&k.ops, &self.ops) { Vec::new() } else { Scene::between(&k.ops, &self.ops, had) };
        if had.cut(&self.need) != self.need {
            // Elle avance : ce qui se voyait déjà reste, seules les bandes neuves se dessinent. Un peu d'avance évite de
            // tout recopier à chaque image.
            let (w, h) = ((self.need.w() / 8).max(64), (self.need.h() / 8).max(64));
            let n = &self.need;
            let win = Frame { x0: n.x0 - if n.x0 < had.x0 { w } else { 0 }, y0: n.y0 - if n.y0 < had.y0 { h } else { 0 }, x1: n.x1 + if n.x1 > had.x1 { w } else { 0 }, y1: n.y1 + if n.y1 > had.y1 { h } else { 0 } }.cut(&self.full);
            let mut s = Surface::new(win)?;
            let both = had.cut(&win);
            s.copy(&k.surface, both);
            k.surface = s;
            cuts = cuts.into_iter().map(|c| c.cut(&both)).filter(|c| !c.is_empty()).collect();
            if both.is_empty() { cuts.push(win) } else {
                cuts.extend([Frame { y1: both.y0, ..win }, Frame { y0: both.y1, ..win }, Frame { x1: both.x0, y0: both.y0, y1: both.y1, ..win }, Frame { x0: both.x1, y0: both.y0, y1: both.y1, ..win }].into_iter().filter(|f| !f.is_empty()));
            }
        }
        for f in cuts {
            let mut s = Surface::new(f)?;
            s.draw(&self.ops);
            k.surface.copy(&s, f);
        }
        k.ops = self.ops.clone();
        Some(k)
    }
}

impl Surface {
    /// Pose une couche.
    pub(super) fn couche(&mut self, at: &Frame, c: &Couche) {
        let f = at.cut(&self.frame());
        if f.is_empty() { return }
        let (dx, dy) = (c.m.tx.round() as i32, c.m.ty.round() as i32);
        if !MOVING.get() || c.flat || c.still {
            // À la lettre, dans le repère de la couche : seule l'origine de la feuille change.
            let inside = |s: &mut Surface| {
                (s.ox, s.oy) = (s.ox - dx, s.oy - dy);
                s.draw(&c.ops);
                (s.ox, s.oy) = (s.ox + dx, s.oy + dy);
            };
            if f == self.frame() { return inside(self) }
            let Some(mut s) = Surface::new(f) else { return };
            s.copy(self, f);
            inside(&mut s);
            return self.copy(&s, f);
        }
        let Some(k) = c.sheet() else { return };
        let opacity = (c.opacity.clamp(0.0, 1.0) * 255.0).round() as u32;
        let own = k.surface.frame();
        if slides(&c.m) {
            self.pose(&k.surface.pix, map(&c.m, &own), f, c.clip.as_deref(), opacity);
        } else if let Some(p) = stretch(&k.surface.pix, c.m.pre_translate(own.x0 as f32, own.y0 as f32), f) {
            self.pose(&p, f, f, c.clip.as_deref(), opacity);
        }
        SHEETS.with_borrow_mut(|s| s.insert(c.id, k));
    }

    /// Des pixels à la place `at`, dans le cadre `f`, découpés ou non.
    fn pose(&mut self, p: &tiny_skia::Pixmap, at: Frame, f: Frame, clip: Option<&Path>, opacity: u32) {
        let f = f.cut(&at);
        if f.is_empty() { return }
        if let Some(c) = clip {
            return self.lay_faded(p, at, f, &aire::flatten(c, Transform::identity()), false, opacity);
        }
        let (w, sw, n) = (self.pix.width() as usize, p.width() as usize, f.w() as usize * 4);
        let (ox, oy) = (self.ox, self.oy);
        for y in f.y0..f.y1 {
            let a = ((y - oy) as usize * w + (f.x0 - ox) as usize) * 4;
            let b = ((y - at.y0) as usize * sw + (f.x0 - at.x0) as usize) * 4;
            blend_row(&mut self.pix.data_mut()[a..a + n], &p.data()[b..b + n], opacity);
        }
    }
}

/// Les gestes d'une liste, ceux des couches à leur place compris : ce que l'on compare d'une image à l'autre.
pub fn plain<'a>(ops: &'a [Op], out: &mut Vec<&'a Op>) {
    for o in ops {
        match &o.what {
            What::Couche(c) if c.home() => plain(&c.ops, out),
            _ => out.push(o),
        }
    }
}

/// Le numéro des feuilles de ce qui ne bouge pas ([`compose`]) ; aucun élément n'a ce nom.
const STILL: u64 = 0xF1E1_D000_0000_0000;

/// Une image d'un mouvement. Ce qui est resté pareil entre deux choses qui bougent (la page sous une surface qui s'ouvre)
/// garde lui aussi sa feuille, si la redessiner coûte plus que la poser. Rend les noms de ces feuilles.
pub fn compose(onto: &mut Surface, now: &[Op], before: &[Op], cuts: &[Frame], window: u64) -> Vec<u64> {
    let area: i64 = cuts.iter().map(Frame::area).sum();
    let mut names = Vec::new();
    let mut plan: Vec<Op> = Vec::new();
    if area > 1 << 17 {
        let known: HashSet<(u64, Frame)> = before.iter().map(|o| (o.sig, o.frame)).collect();
        let all = cuts.iter().fold(Frame::EMPTY, |a, b| a.join(b));
        let mut run: Vec<Op> = Vec::new();
        let mut close = |run: &mut Vec<Op>, plan: &mut Vec<Op>| {
            let full = run.iter().fold(Frame::EMPTY, |f, o| f.join(&o.frame));
            let need = full.cut(&all);
            let (cost, posed) = cuts.iter().fold((0, 0), |s, c| (s.0 + run.iter().map(|o| weight(o, c)).sum::<i64>(), s.1 + need.cut(c).area()));
            if cost > posed * 3 / 2 && !looks_under(run) {
                let key = STILL + names.len() as u64;
                names.push(key);
                let ops: Rc<[Op]> = std::mem::take(run).into();
                plan.push(Op { frame: need, sig: 0, t: Transform::identity(), what: What::Couche(Couche { id: (window, key), ops, m: Transform::identity(), opacity: 1.0, clip: None, need, full, flat: false, still: false }) });
            } else {
                plan.append(run);
            }
        };
        for o in now {
            if known.contains(&(o.sig, o.frame)) { run.push(o.clone()) } else {
                close(&mut run, &mut plan);
                plan.push(o.clone());
            }
        }
        close(&mut run, &mut plan);
    }
    let ops = if plan.is_empty() { now } else { &plan };
    // Par carreaux qui tiennent dans le cache d'un petit processeur : plusieurs couches s'y posent l'une sur l'autre sans
    // relire l'écran, et ce qu'un fond plein recouvre dans un carreau ne s'y dessine pas.
    let (tw, th) = if area > 1 << 17 { (256, 128) } else { (i32::MAX / 2, i32::MAX / 2) };
    for c in cuts {
        let mut y = c.y0;
        while y < c.y1 {
            let mut x = c.x0;
            while x < c.x1 {
                let f = Frame { x0: x, y0: y, x1: (x + tw).min(c.x1), y1: (y + th).min(c.y1) };
                if let Some(mut s) = Surface::new(f) {
                    s.draw(ops);
                    onto.copy(&s, f);
                }
                x = f.x1;
            }
            y = (y + th).min(c.y1);
        }
    }
    names
}

/// Ce que coûte un geste dans un cadre, à peu près, en instructions : assez pour choisir, sans plus.
fn weight(o: &Op, f: &Frame) -> i64 {
    let a = o.frame.cut(f).area();
    match &o.what {
        _ if a == 0 => 0,
        What::Fill { ink: super::peint::Fill::Color(c), .. } => if c.a >= 1.0 { a } else { a * 4 },
        What::Fill { .. } | What::Haze { .. } | What::Shadow { .. } => a * 10,
        What::Group(g) => a * 10 + g.ops.iter().map(|o| weight(o, f)).sum::<i64>(),
        _ => a * 4,
    }
}

/// Une couche qui en contient regarde-t-elle dessous ?
pub fn looks_under(ops: &[Op]) -> bool {
    ops.iter().any(|o| match &o.what {
        What::Glass { .. } => true,
        What::Group(g) => g.blend || g.multiply || !g.isolated && looks_under(&g.ops),
        What::Couche(c) => c.flat,
        _ => false,
    })
}
