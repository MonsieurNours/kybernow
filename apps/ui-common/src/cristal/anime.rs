//! Le mouvement d'un écran : transitions et animations de la feuille, et les gestes communs (`docs/mouvement.md`), dont le
//! calcul vient de `kybernow_rules::motion`. Une image demande, élément par élément, ce qu'il montre à cet instant ; rien
//! n'est remis en page.
//!
//! Un gabarit demande un geste par ses attributs : `data-mouv` (le geste), `data-t` (son début, en millisecondes de l'app),
//! `data-de` (la commande dont il naît : `a=menu`, `id=tout`), `data-items` (ce qui entre au passage), `data-sens` (1 ou -1),
//! `data-dx`, `data-retard`.

use super::css::{Pseudo, Sheet, selector};
use super::dom::{Dom, Id, NONE};
use super::mise::{Page, Screen};
use super::peint::Tweak;
use super::style::{self, Clip, Computed, Filter, Ink, Len, Motion, Rgba, Shadow, Transform, Units};
use kybernow_rules::motion::{self, Area, Curve, Direction, Front, Resume};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// Le nom d'un élément d'une image à l'autre : sa place chez son parent, ou ce qu'il demande.
pub fn keys(d: &Dom) -> Vec<u64> {
    let mut out: Vec<u64> = Vec::with_capacity(d.nodes.len());
    let mut seen: HashMap<(u64, u64), u32> = HashMap::new();
    for n in &d.nodes {
        if n.parent == NONE {
            out.push(1);
            continue;
        }
        let up = out[n.parent];
        let mut h = std::collections::hash_map::DefaultHasher::new();
        n.kind.hash(&mut h);
        match (n.attr("data-id"), n.attr("data-a")) {
            (Some(i), _) => i.hash(&mut h),
            (_, Some(a)) => (a, n.attr("data-v")).hash(&mut h),
            _ => {
                n.attr("data-k").hash(&mut h);
                n.classes.first().hash(&mut h);
            }
        }
        let own = h.finish();
        let nth = seen.entry((up, own)).or_insert(0);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (up, own, *nth).hash(&mut h);
        *nth += 1;
        out.push(h.finish());
    }
    out
}

struct Track {
    start: f64,
    from: Rc<Computed>,
    to: Rc<Computed>,
}

enum Plan {
    Front { front: Front, items: Vec<(Id, motion::Entrance)>, fresh: bool },
    Items(Vec<(Id, motion::Entrance)>),
    None,
}

struct Gesture {
    kind: String,
    start: f64,
    plan: Plan,
}

#[derive(Default)]
pub struct Anim {
    before: HashMap<(u64, Pseudo), Rc<Computed>>,
    tracks: HashMap<(u64, Pseudo), Track>,
    born: HashMap<(u64, Pseudo, Rc<str>), f64>,
    gestures: HashMap<u64, Gesture>,
    shown: HashMap<(Id, Pseudo), Rc<Computed>>,
    /// Quelque chose bouge encore : une autre image est attendue.
    pub moving: bool,
}

impl Tweak for Anim {
    fn style(&self, node: Id, pseudo: Pseudo, _: &Rc<Computed>) -> Option<Rc<Computed>> {
        self.shown.get(&(node, pseudo)).cloned()
    }
}

fn area(b: &super::mise::Bx, from: (f32, f32), k: f32) -> Area {
    Area { x: ((b.x - from.0) / k) as f64, y: ((b.y - from.1) / k) as f64, width: (b.w() / k) as f64, height: (b.h() / k) as f64 }
}

fn curve(e: [f32; 4]) -> Curve {
    Curve { x1: e[0] as f64, y1: e[1] as f64, x2: e[2] as f64, y2: e[3] as f64 }
}

/// Les éléments d'un dessin qui ont un mouvement dans la feuille.
fn strokes<'a>(d: &Dom, p: &'a Page) -> Vec<(Id, &'a Rc<Computed>)> {
    let mut inside = vec![false; d.nodes.len()];
    let mut out = Vec::new();
    for (i, n) in d.nodes.iter().enumerate().filter(|(_, n)| n.parent != NONE) {
        inside[i] = inside[n.parent] || d.nodes[n.parent].tag == "svg";
        if inside[i] && let Some(s) = p.styles[i].as_ref().filter(|s| !s.animations.is_empty() || !s.transitions.is_empty()) { out.push((i, s)) }
    }
    out
}

impl Anim {
    /// Prépare une image. `fresh` : l'écran vient d'être remis en page ; sinon seule l'heure a changé.
    ///
    /// `steps` : même sans mouvement, la lumière d'une connexion continue de passer, sur une machine trop lente pour le reste.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(&mut self, d: &Dom, p: &Page, sheet: &Sheet, keys: &[u64], screen: Screen, now: f64, fresh: bool, steps: bool) {
        self.shown.clear();
        self.moving = false;
        if screen.reduced {
            self.tracks.clear();
            self.gestures.clear();
            self.fades(d, p, now);
            if steps { self.lights(d, p, sheet, screen, now) }
            return;
        }
        // Les traits d'un dessin n'ont pas de boîte, mais ils bougent comme les autres.
        let drawn = strokes(d, p);
        if fresh {
            self.changes(p, &drawn, keys, now);
            self.plans(d, p, sheet, keys, screen, now);
        }
        for (node, pseudo, style) in p.tree.boxes.iter().filter(|b| b.node != NONE).map(|b| (b.node, b.pseudo, &b.style)).chain(drawn.iter().map(|(n, s)| (*n, Pseudo::None, *s))) {
            let key = (keys[node], pseudo);
            let mut cur: Option<Rc<Computed>> = None;
            if let Some(t) = self.tracks.get(&key) {
                let (c, done) = at(t, now);
                if done {
                    self.tracks.remove(&key);
                } else {
                    self.moving = true;
                    cur = Some(Rc::new(c));
                }
            }
            for m in style.animations.iter().filter(|m| m.ms > 0.0) {
                let Some(frames) = sheet.keyframes.get(&*m.name) else { continue };
                // La lumière d'une connexion passe partout à la même heure.
                let start = if m.name.starts_with("cx-") { 0.0 } else { *self.born.entry((key.0, key.1, m.name.clone())).or_insert(now) };
                let base = cur.clone().unwrap_or_else(|| style.clone());
                let (c, more) = play(m, frames, &base, screen, now - start);
                self.moving |= more;
                if let Some(c) = c {
                    cur = Some(Rc::new(c));
                }
            }
            if let Some(c) = cur {
                self.shown.insert((node, pseudo), c);
            }
        }
        self.gestures(d, p, keys, screen, now);
    }

    /// La seule lumière d'une étape en cours : elle dit que rien n'est figé.
    fn lights(&mut self, d: &Dom, p: &Page, sheet: &Sheet, screen: Screen, now: f64) {
        for (node, style) in p.tree.boxes.iter().filter(|b| b.node != NONE && b.pseudo == Pseudo::None).map(|b| (b.node, &b.style)).chain(strokes(d, p)) {
            for m in style.animations.iter().filter(|m| m.ms > 0.0 && m.name.starts_with("cx-")) {
                let Some(frames) = sheet.keyframes.get(&*m.name) else { continue };
                if let (Some(c), more) = play(m, frames, style, screen, now) {
                    self.moving |= more;
                    self.shown.insert((node, Pseudo::None), Rc::new(c));
                }
            }
        }
    }

    /// Mouvement réduit : un voile et une surface apparaissent en fondu, sans rien déplacer.
    fn fades(&mut self, d: &Dom, p: &Page, now: f64) {
        for b in p.tree.boxes.iter().filter(|b| b.node != NONE && b.pseudo == Pseudo::None) {
            let n = &d.nodes[b.node];
            let Some(kind) = n.attr("data-mouv") else { continue };
            let ms = now - n.attr("data-t").and_then(|t| t.parse().ok()).unwrap_or(0.0);
            let a = match kind {
                "ouvre" | "voile" if ms < 120.0 => ms / 120.0,
                "ferme" | "devoile" => 1.0 - (ms / 90.0).min(1.0),
                _ => continue,
            };
            self.moving |= ms < 120.0;
            let s = Rc::new(Computed { opacity: b.style.opacity * a.max(0.0) as f32, ..(*b.style).clone() });
            self.shown.insert((b.node, b.pseudo), s);
        }
    }

    fn changes(&mut self, p: &Page, drawn: &[(Id, &Rc<Computed>)], keys: &[u64], now: f64) {
        let mut seen = HashMap::with_capacity(self.before.len());
        let mut alive = std::collections::HashSet::new();
        for (node, pseudo, style) in p.tree.boxes.iter().filter(|b| b.node != NONE).map(|b| (b.node, b.pseudo, &b.style)).chain(drawn.iter().map(|(n, s)| (*n, Pseudo::None, *s))) {
            let key = (keys[node], pseudo);
            for m in style.animations.iter() {
                alive.insert((key.0, key.1, m.name.clone()));
            }
            if style.transitions.is_empty() {
                continue;
            }
            if let Some(old) = self.before.get(&key).filter(|o| o.id != style.id) {
                let from = self.tracks.get(&key).map_or_else(|| old.clone(), |t| Rc::new(at(t, now).0));
                if style.transitions.iter().any(|m| m.ms > 0.0 && differs(&from, style, &m.name)) {
                    self.tracks.insert(key, Track { start: now, from, to: style.clone() });
                } else {
                    self.tracks.remove(&key);
                }
            }
            seen.insert(key, style.clone());
        }
        self.tracks.retain(|k, _| seen.contains_key(k));
        self.born.retain(|k, _| alive.contains(k));
        self.before = seen;
    }

    fn plans(&mut self, d: &Dom, p: &Page, sheet: &Sheet, keys: &[u64], screen: Screen, now: f64) {
        let mut alive = std::collections::HashSet::new();
        for (i, n) in d.nodes.iter().enumerate() {
            let Some(kind) = n.attr("data-mouv") else { continue };
            let Some(b) = p.tree.boxes.iter().find(|b| b.node == i && b.pseudo == Pseudo::None) else { continue };
            let start: f64 = n.attr("data-t").and_then(|t| t.parse().ok()).unwrap_or(0.0);
            alive.insert(keys[i]);
            let old = self.gestures.get(&keys[i]);
            if old.is_some_and(|g| g.kind == kind && g.start == start) {
                continue;
            }
            let k = screen.k;
            let resume: Option<Resume> = old.and_then(|g| match &g.plan {
                Plan::Front { front, .. } if !front.is_done_at(now - g.start) => Some(front.resume_at(start.max(g.start) - g.start)),
                _ => None,
            });
            let from = (b.x, b.y);
            let command = n.attr("data-de").and_then(|q| d.nodes.iter().position(|x| wanted(x, q))).and_then(|c| p.tree.boxes.iter().find(|b| b.node == c)).map(|c| area(c, from, k));
            let co: f64 = n.attr("data-co").and_then(|v| v.parse().ok()).unwrap_or(0.0);
            let (w, h) = ((b.w() / k) as f64, (b.h() / k) as f64);
            let items = || -> Vec<Id> {
                let q: Vec<_> = n.attr("data-items").map(|q| super::css::split(q, ',').into_iter().filter_map(|s| selector(s.trim())).collect()).unwrap_or_default();
                let inside = |mut x: Id| { while x != NONE { if x == i { return true } x = d.nodes[x].parent } false };
                (i + 1..d.nodes.len())
                    .filter(|x| !d.nodes[*x].is_text() && inside(*x))
                    .filter(|x| !["m-front", "m-fantome"].iter().any(|c| d.nodes[*x].has_class(c)))
                    .filter(|x| if n.attr("data-items").is_some() { q.iter().any(|q| sheet.hits(d, *x, q)) } else { d.nodes[*x].parent == i })
                    .take(40)
                    .collect()
            };
            let sens = if n.attr("data-sens") == Some("-1") { Direction::Back } else { Direction::Forward };
            let num = |a: &str, z: f64| n.attr(a).and_then(|v| v.parse().ok()).unwrap_or(z);
            let boxed = |x: Id| p.tree.boxes.iter().find(|b| b.node == x && b.pseudo == Pseudo::None);
            let plan = match kind {
                "ouvre" => {
                    let front = Front::open(w, h, co, command, resume, None);
                    let l = if resume.is_none() { items().into_iter().filter_map(|x| Some((x, front.item(area(boxed(x)?, from, k))))).collect() } else { Vec::new() };
                    Plan::Front { front, items: l, fresh: resume.is_none() }
                }
                "ferme" => Plan::Front { front: Front::close(w, h, co, command, resume), items: Vec::new(), fresh: false },
                "passe" => Plan::Items(items().into_iter().enumerate().filter_map(|(j, x)| Some((x, motion::swap_item(j, sens)?))).collect()),
                "cascade" => Plan::Items(items().into_iter().enumerate().filter_map(|(j, x)| Some((x, motion::cascade_item(j, sens, num("data-dx", 14.0), num("data-retard", 0.0))?))).collect()),
                _ => Plan::None,
            };
            self.gestures.insert(keys[i], Gesture { kind: kind.into(), start, plan });
        }
        self.gestures.retain(|k, _| alive.contains(k));
    }

    fn put(&mut self, p: &Page, n: Id, pseudo: Pseudo, f: impl FnOnce(&mut Computed)) {
        let Some(base) = self.shown.get(&(n, pseudo)).cloned().or_else(|| p.tree.boxes.iter().find(|b| b.node == n && b.pseudo == pseudo).map(|b| b.style.clone())) else { return };
        let mut c = (*base).clone();
        f(&mut c);
        self.shown.insert((n, pseudo), Rc::new(c));
    }

    fn gestures(&mut self, d: &Dom, p: &Page, keys: &[u64], screen: Screen, now: f64) {
        let k = screen.k;
        let list: Vec<Id> = (0..d.nodes.len()).filter(|i| d.nodes[*i].attr("data-mouv").is_some()).collect();
        for i in list {
            let Some(g) = self.gestures.remove(&keys[i]) else { continue };
            let ms = now - g.start;
            let enter = |me: &mut Anim, l: &[(Id, motion::Entrance)]| {
                for (x, e) in l {
                    let (a, s) = e.at(ms.max(0.0));
                    if a < 1.0 {
                        me.moving = true;
                        me.put(p, *x, Pseudo::None, |c| {
                            c.opacity *= a as f32;
                            c.translate = Some(shift(&c.translate, s.x as f32 * k, s.y as f32 * k));
                        });
                    }
                }
            };
            match (&g.plan, g.kind.as_str()) {
                (Plan::Front { front, items, fresh }, _) => {
                    if front.is_done_at(ms) && front.opening {
                        if *fresh { enter(self, items) }
                        if let Some(f) = d.elements(i).find(|x| d.nodes[*x].has_class("m-front")) {
                            self.put(p, f, Pseudo::None, |c| c.opacity = 0.0);
                        }
                    } else {
                        self.moving |= !front.is_done_at(ms);
                        let dist = front.distance_at(ms);
                        let poly = front.clip(dist).map(|q| (Len::Px(q.x as f32 * k), Len::Px(q.y as f32 * k)));
                        let fade = if front.opening { 1.0 } else { front.fade_at(ms) as f32 };
                        self.put(p, i, Pseudo::None, |c| {
                            c.clip = Some(Rc::new(Clip::Polygon(poly.to_vec())));
                            c.opacity *= fade;
                        });
                        if let Some(f) = d.elements(i).find(|x| d.nodes[*x].has_class("m-front")) {
                            let e = (dist / 2.0 - 1.0) as f32 * k;
                            let (w, h) = (front.width as f32 * k, front.height as f32 * k);
                            let (x, y) = if front.from_end { (w - e, h - e) } else { (e, e) };
                            let a = front.fade_at(ms) as f32;
                            self.put(p, f, Pseudo::None, |c| c.opacity = a);
                            self.put(p, f, Pseudo::Before, |c| c.transform = Rc::from([Transform::Move(Len::Px(x), Len::Px(y)), Transform::Rotate(-45.0)]));
                        }
                        if *fresh { enter(self, items) }
                    }
                }
                (Plan::Items(l), _) => enter(self, l),
                (_, "fantome") => {
                    let back = if d.nodes[i].attr("data-sens") == Some("-1") { Direction::Back } else { Direction::Forward };
                    let (a, s) = motion::swap_leaving_at(ms, back);
                    self.moving |= a > 0.0;
                    self.put(p, i, Pseudo::None, |c| { c.opacity = a as f32; c.translate = Some((Len::Px(s.x as f32 * k), Len::Px(s.y as f32 * k))) });
                }
                (_, "grandit") => {
                    let v: Vec<f32> = d.nodes[i].attr("data-de").unwrap_or("").split(' ').filter_map(|v| v.parse().ok()).collect();
                    let t = (ms / 560.0).clamp(0.0, 1.0);
                    let e = Curve { x1: 0.3, y1: 0.1, x2: 0.1, y2: 1.0 }.at(t) as f32;
                    self.moving |= t < 1.0;
                    if let [x, y, w, h] = v[..] {
                        let (sw, sh) = (screen.w / k, screen.h / k);
                        let r = |a: f32| Len::Px(a * (1.0 - e) * k);
                        self.put(p, i, Pseudo::None, |c| {
                            c.clip = Some(Rc::new(Clip::Inset([r(y), r(sw - x - w), r(sh - y - h), r(x)], r(12.0))));
                            c.scale = (1.0 + 0.04 * e, 1.0 + 0.04 * e);
                            // L'opacité a son palier au milieu ; la courbe vaut pour tout le geste.
                            c.filter = Rc::from([Filter::Blur(10.0 * e * k), Filter::Brightness(1.0 - 0.5 * e)]);
                            c.opacity = if e < 0.55 { 1.0 - 0.1 * e / 0.55 } else { 0.9 * (1.0 - e) / 0.45 };
                        });
                    }
                }
                (_, "envol") => {
                    // De la jaquette au triangle du cristal : les quatre coins glissent, celui du haut gauche rejoint la coupe.
                    let num = |a: &str| -> Vec<f32> { d.nodes[i].attr(a).unwrap_or("").split(' ').filter_map(|v| v.parse().ok()).collect() };
                    let Some(b) = p.tree.boxes.iter().find(|b| b.node == i) else { self.gestures.insert(keys[i], g); continue };
                    let (l, t, s) = (b.x / k, b.y / k, b.w() / k);
                    let dropped = num("data-fin").first().map(|v| now - *v as f64);
                    let e = Curve { x1: 0.4, y1: 0.0, x2: 0.1, y2: 1.0 }.at((ms - dropped.unwrap_or(0.0)) / 430.0) as f32;
                    let a = match dropped { Some(d) => 1.0 - d / 120.0, None => 1.0 - (ms - 430.0).max(0.0) / 220.0 }.clamp(0.0, 1.0) as f32;
                    self.moving |= a > 0.0;
                    if let [x, y, w, h] = num("data-de")[..] {
                        let (zx, zy) = (num2(w / s, 1.0, e), num2(h / s, 1.0, e));
                        const A: [(f32, f32); 5] = [(0.0, 0.0), (1.0, 0.0), (1.0, 0.99), (0.99, 1.0), (0.0, 1.0)];
                        const B: [(f32, f32); 5] = [(0.5, 0.5), (0.97, 0.04), (0.97, 0.87), (0.87, 0.97), (0.04, 0.97)];
                        let clip = (0..5).map(|j| (Len::Pct(num2(A[j].0, B[j].0, e)), Len::Pct(num2(A[j].1, B[j].1, e)))).collect();
                        self.put(p, i, Pseudo::None, |c| {
                            c.opacity = a;
                            c.origin = (Len::ZERO, Len::ZERO);
                            c.transform = Rc::from([Transform::Move(Len::Px((x - l) * (1.0 - e) * k), Len::Px((y - t) * (1.0 - e) * k)), Transform::Scale(zx, zy)]);
                            c.clip = Some(Rc::new(Clip::Polygon(clip)));
                        });
                        // L'image garde ses proportions pendant que la boîte change de forme.
                        if let Some(im) = d.elements(i).next() {
                            let r = d.nodes[im].attr("src").and_then(super::peint::size_of).map_or(1.0, |(w, h)| w as f32 / h.max(1) as f32);
                            let f = zx / zy;
                            self.put(p, im, Pseudo::None, |c| c.transform = Rc::from([Transform::Scale((r / f).max(1.0), (f / r).max(1.0))]));
                        }
                    }
                }
                (_, "voile") => if ms < 180.0 { self.moving = true; self.put(p, i, Pseudo::None, |c| c.opacity *= (ms / 180.0).max(0.0) as f32) },
                (_, "devoile") => { self.moving |= ms < 170.0; self.put(p, i, Pseudo::None, |c| c.opacity *= (1.0 - ms / 170.0).max(0.0) as f32) }
                _ => {}
            }
            self.gestures.insert(keys[i], g);
        }
    }

}

/// `a=menu`, `a=profil|1`, `id=tout`
fn wanted(n: &super::dom::Node, q: &str) -> bool {
    match q.split_once('=') {
        Some(("id", v)) => n.attr("data-id") == Some(v),
        Some(("a", v)) => match v.split_once('|') { Some((a, v)) => n.attr("data-a") == Some(a) && n.attr("data-v") == Some(v), None => n.attr("data-a") == Some(v) },
        _ => false,
    }
}

fn shift(t: &Option<(Len, Len)>, x: f32, y: f32) -> (Len, Len) {
    let add = |l: Len, v: f32| match l { Len::Px(a) => Len::Px(a + v), l => Len::Sum(Box::new(l), Box::new(Len::Px(v)), 1.0) };
    match t { Some((a, b)) => (add(a.clone(), x), add(b.clone(), y)), None => (Len::Px(x), Len::Px(y)) }
}

fn at(t: &Track, now: f64) -> (Computed, bool) {
    let mut c = (*t.to).clone();
    let mut done = true;
    for m in t.to.transitions.iter().filter(|m| m.ms > 0.0) {
        let p = ((now - t.start) as f32 - m.delay) / m.ms;
        if p >= 1.0 {
            continue;
        }
        done = false;
        let q = if p <= 0.0 { 0.0 } else { curve(m.ease).at(p as f64) as f32 };
        blend(&mut c, &t.from, &t.to, q, &m.name);
    }
    (c, done)
}

fn play(m: &Motion, frames: &[super::css::Frame], base: &Computed, screen: Screen, ms: f64) -> (Option<Computed>, bool) {
    let t = (ms as f32 - m.delay) / m.ms;
    if t < 0.0 && !m.fill_back {
        return (None, true);
    }
    let over = m.count > 0.0 && t >= m.count;
    if over && !m.fill_forward {
        return (None, false);
    }
    let t = t.max(0.0);
    let (round, mut part) = if over { (m.count - 1.0, 1.0) } else { (t.floor(), t.fract()) };
    if (m.alternate && round as i64 % 2 == 1) != m.reverse {
        part = 1.0 - part;
    }
    let mut stops: Vec<(f32, &[super::css::Decl])> = frames.iter().flat_map(|f| f.at.iter().map(|a| (*a, &*f.decls))).collect();
    stops.sort_by(|a, b| a.0.total_cmp(&b.0));
    if stops.first().is_none_or(|s| s.0 > 0.0) { stops.insert(0, (0.0, &[])) }
    if stops.last().is_none_or(|s| s.0 < 1.0) { stops.push((1.0, &[])) }
    let i = stops.windows(2).position(|w| part >= w[0].0 && part <= w[1].0 && w[1].0 > w[0].0).unwrap_or(stops.len() - 2);
    let (a, b) = (&stops[i], &stops[i + 1]);
    let ease = a.1.iter().find(|d| &*d.prop == "animation-timing-function").map_or(m.ease, |d| style::ease(&d.value));
    let q = curve(ease).at(((part - a.0) / (b.0 - a.0)) as f64) as f32;
    let k = screen.k;
    let u = Units { k, em: base.font.size, ch: 0.5 * base.font.size, cqw: screen.w / 100.0, vw: screen.w / 100.0, vh: screen.h / 100.0 };
    let (from, to) = (style::over(base, a.1, u), style::over(base, b.1, u));
    let mut c = to.clone();
    blend(&mut c, &from, &to, q, "all");
    (Some(c), !over)
}

fn group(name: &str, g: &str) -> bool {
    name == "all" || name == g || name == "background-color" && g == "background"
}

fn differs(a: &Computed, b: &Computed, name: &str) -> bool {
    let g = |x: &str| group(name, x);
    g("background") && a.background != b.background
        || g("color") && a.color != b.color
        || g("opacity") && a.opacity != b.opacity
        || g("transform") && a.transform != b.transform
        || g("translate") && a.translate != b.translate
        || g("rotate") && a.rotate != b.rotate
        || g("scale") && a.scale != b.scale
        || g("filter") && a.filter != b.filter
        || g("box-shadow") && a.shadow != b.shadow
        || g("clip-path") && a.clip != b.clip
        || g("fill") && a.fill != b.fill
        || g("fill-opacity") && a.fill_opacity != b.fill_opacity
        || g("stroke") && a.stroke != b.stroke
        || g("stroke-dashoffset") && a.dash_offset != b.dash_offset
        || g("border-color") && a.border != b.border
}

fn num2(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn num(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn len(a: &Len, b: &Len, t: f32) -> Len {
    match (a, b) {
        (Len::Px(a), Len::Px(b)) => Len::Px(num(*a, *b, t)),
        (Len::Pct(a), Len::Pct(b)) => Len::Pct(num(*a, *b, t)),
        _ => Len::Sum(Box::new(Len::Times(Box::new(a.clone()), 1.0 - t)), Box::new(b.clone()), t),
    }
}
fn ink(a: &Ink, b: &Ink, t: f32) -> Ink {
    match (a, b) { (Ink::Color(a), Ink::Color(b)) => Ink::Color(a.mix(*b, t)), _ => if t < 0.5 { *a } else { *b } }
}

/// Ce que valent les propriétés `name` entre `a` et `b`.
fn blend(c: &mut Computed, a: &Computed, b: &Computed, t: f32, name: &str) {
    let g = |x: &str| group(name, x);
    if g("background") { c.background = a.background.mix(b.background, t) }
    if g("background") && a.layers.len() == b.layers.len() && a.layers.iter().zip(b.layers.iter()).any(|(p, q)| p.pos != q.pos) {
        c.layers = a.layers.iter().zip(b.layers.iter()).map(|(p, q)| super::style::Layer { pos: (len(&p.pos.0, &q.pos.0, t), len(&p.pos.1, &q.pos.1, t)), ..q.clone() }).collect();
    }
    if g("color") { c.color = a.color.mix(b.color, t) }
    if g("background-position") && a.layers != b.layers && a.layers.len() == b.layers.len() {
        c.layers = b.layers.iter().zip(a.layers.iter()).map(|(q, p)| super::style::Layer { pos: (len(&p.pos.0, &q.pos.0, t), len(&p.pos.1, &q.pos.1, t)), ..q.clone() }).collect();
    }
    if g("opacity") { c.opacity = num(a.opacity, b.opacity, t).clamp(0.0, 1.0) }
    if g("rotate") { c.rotate = num(a.rotate, b.rotate, t) }
    if g("scale") { c.scale = (num(a.scale.0, b.scale.0, t), num(a.scale.1, b.scale.1, t)) }
    if g("fill-opacity") { c.fill_opacity = num(a.fill_opacity, b.fill_opacity, t) }
    if g("stroke-dashoffset") { c.dash_offset = num(a.dash_offset, b.dash_offset, t) }
    if g("fill") { c.fill = ink(&a.fill, &b.fill, t) }
    if g("stroke") { c.stroke = ink(&a.stroke, &b.stroke, t) }
    if g("border-color") { c.border = std::array::from_fn(|i| (b.border[i].0, a.border[i].1.mix(b.border[i].1, t))) }
    if g("translate") && a.translate != b.translate {
        let z = (Len::ZERO, Len::ZERO);
        let (p, q) = (a.translate.as_ref().unwrap_or(&z), b.translate.as_ref().unwrap_or(&z));
        c.translate = Some((len(&p.0, &q.0, t), len(&p.1, &q.1, t)));
    }
    if g("transform") && a.transform != b.transform { c.transform = moves(&a.transform, &b.transform, t) }
    if g("filter") && a.filter != b.filter { c.filter = filters(&a.filter, &b.filter, t) }
    if g("box-shadow") && a.shadow != b.shadow { c.shadow = shades(&a.shadow, &b.shadow, t) }
    if g("clip-path") && a.clip != b.clip {
        c.clip = match (a.clip.as_deref(), b.clip.as_deref()) {
            (Some(Clip::Polygon(p)), Some(Clip::Polygon(q))) if p.len() == q.len() => Some(Rc::new(Clip::Polygon(p.iter().zip(q).map(|(p, q)| (len(&p.0, &q.0, t), len(&p.1, &q.1, t))).collect()))),
            (Some(Clip::Inset(p, r)), Some(Clip::Inset(q, s))) => Some(Rc::new(Clip::Inset(std::array::from_fn(|i| len(&p[i], &q[i], t)), len(r, s, t)))),
            _ => if t < 0.5 { a.clip.clone() } else { b.clip.clone() },
        }
    }
}

fn moves(a: &[Transform], b: &[Transform], t: f32) -> Rc<[Transform]> {
    let none = |m: &Transform| match m { Transform::Move(..) => Transform::Move(Len::ZERO, Len::ZERO), Transform::Scale(..) => Transform::Scale(1.0, 1.0), Transform::Rotate(_) => Transform::Rotate(0.0), Transform::Skew(..) => Transform::Skew(0.0, 0.0) };
    (0..a.len().max(b.len())).map(|i| {
        let p = a.get(i).cloned().unwrap_or_else(|| none(&b[i]));
        let q = b.get(i).cloned().unwrap_or_else(|| none(&a[i]));
        match (&p, &q) {
            (Transform::Move(x, y), Transform::Move(z, w)) => Transform::Move(len(x, z, t), len(y, w, t)),
            (Transform::Scale(x, y), Transform::Scale(z, w)) => Transform::Scale(num(*x, *z, t), num(*y, *w, t)),
            (Transform::Rotate(x), Transform::Rotate(y)) => Transform::Rotate(num(*x, *y, t)),
            (Transform::Skew(x, y), Transform::Skew(z, w)) => Transform::Skew(num(*x, *z, t), num(*y, *w, t)),
            _ => if t < 0.5 { p } else { q },
        }
    }).collect()
}

fn filters(a: &[Filter], b: &[Filter], t: f32) -> Rc<[Filter]> {
    let none = |f: &Filter| match f { Filter::Blur(_) => Filter::Blur(0.0), Filter::Brightness(_) => Filter::Brightness(1.0), Filter::Grayscale(_) => Filter::Grayscale(0.0), Filter::Saturate(_) => Filter::Saturate(1.0), Filter::Contrast(_) => Filter::Contrast(1.0), Filter::Opacity(_) => Filter::Opacity(1.0), Filter::Hue(_) => Filter::Hue(0.0), Filter::Drop(s) => Filter::Drop(Shadow { color: Rgba::CLEAR, ..s.clone() }) };
    (0..a.len().max(b.len())).map(|i| {
        let p = a.get(i).cloned().unwrap_or_else(|| none(&b[i]));
        let q = b.get(i).cloned().unwrap_or_else(|| none(&a[i]));
        macro_rules! m { ($($k:ident)*) => { match (&p, &q) { $((Filter::$k(x), Filter::$k(y)) => Filter::$k(num(*x, *y, t)),)* (Filter::Drop(x), Filter::Drop(y)) => Filter::Drop(shade(x, y, t)), _ => if t < 0.5 { p } else { q } } } }
        m!(Blur Brightness Grayscale Saturate Contrast Opacity Hue)
    }).collect()
}

fn shade(a: &Shadow, b: &Shadow, t: f32) -> Shadow {
    Shadow { inset: b.inset, x: num(a.x, b.x, t), y: num(a.y, b.y, t), blur: num(a.blur, b.blur, t), spread: num(a.spread, b.spread, t), color: a.color.mix(b.color, t) }
}
fn shades(a: &[Shadow], b: &[Shadow], t: f32) -> Rc<[Shadow]> {
    let none = |s: &Shadow| Shadow { inset: s.inset, x: 0.0, y: 0.0, blur: 0.0, spread: 0.0, color: Rgba::CLEAR };
    (0..a.len().max(b.len())).map(|i| {
        let p = a.get(i).cloned().unwrap_or_else(|| none(&b[i]));
        let q = b.get(i).cloned().unwrap_or_else(|| none(&a[i]));
        if p.inset != q.inset { if t < 0.5 { p } else { q } } else { shade(&p, &q, t) }
    }).collect()
}
