//! Une fenêtre vivante : l'écran du moment, ce que le pointeur survole, le foyer, le défilement, le mouvement. L'app lui
//! donne un gabarit et l'heure ; elle rend les cadres redessinés, et ne refait que ce qui a changé.

use super::anime::{self, Anim};
use super::couches;
use super::css::{Live, Pseudo, Selector, selector};
use super::dom::{Dom, Html, Id, NONE};
use super::mise::{self, Page, Screen, Styler};
use super::peint::{self, Frame, Scene, Surface};
use std::collections::{HashMap, HashSet};

/// Une zone défile vers `to` ; `from`, `start` : le défilement doux en cours.
#[derive(Clone, Copy, Debug, Default)]
struct Scroll {
    from: (f32, f32),
    to: (f32, f32),
    start: f64,
}

const SCROLL_MS: f64 = 220.0;
/// Au-delà, un mouvement se voit saccader ; et combien d'images de suite avant de s'en passer : moins quand le geste
/// d'avant n'a pas suivi non plus.
const SLOW_MS: f64 = 45.0;
const SLOW_RUN: u32 = 4;
const SLOW_AGAIN: u32 = 2;
/// Un écran qui vient de s'arrêter se redessine à la lettre par morceaux de cette surface, un par image : un geste qui
/// arrive entre-temps n'attend pas.
const FINE: i64 = 1 << 18;
/// Ce que les couches gardent d'un geste à l'autre, en octets.
const KEPT: usize = 16 << 20;

impl Scroll {
    fn at(&self, now: f64) -> (f32, f32) {
        let t = ((now - self.start) / SCROLL_MS).clamp(0.0, 1.0) as f32;
        let e = 1.0 - (1.0 - t).powi(3);
        (self.from.0 + (self.to.0 - self.from.0) * e, self.from.1 + (self.to.1 - self.from.1) * e)
    }
}

pub struct Window {
    pub styler: Styler,
    pub surface: Surface,
    pub scene: Scene,
    pub dom: Dom,
    pub page: Option<Page>,
    pub anim: Anim,
    uid: u64,
    keys: Vec<u64>,
    screen: Screen,
    html: String,
    live: Live,
    hover: u64,
    press: u64,
    focus: u64,
    ring: bool,
    pointer: Option<(f32, f32)>,
    scrolls: HashMap<u64, Scroll>,
    /// Place d'avant, place voulue, début du glissement.
    marks: HashMap<u64, ([f32; 4], [f32; 4], f64)>,
    sliding: bool,
    fresh: bool,
    moving: bool,
    drawn: bool,
    /// Dessinés pendant un mouvement, à refaire.
    rough: Vec<Frame>,
    /// L'image d'avant était celle d'un mouvement, et les éléments qui avaient leur couche.
    quick: bool,
    held: HashSet<u64>,
    /// La scène gardée est celle d'un mouvement : des couches, à refaire pour dessiner à la lettre.
    posed: bool,
    /// Un défilement vient d'être posé ; les images que l'on connaissait.
    rolled: bool,
    pictures: u64,
    learned: u64,
    /// Quelque chose a bougé depuis le dernier arrêt.
    moved: bool,
    pub exact: Exact,
    /// Images d'un mouvement trop longues, de suite, mise en page comprise ; au bout de quelques-unes, le geste en cours se
    /// passe de mouvement (Raspberry Pi 3) : l'écran d'arrivée vient tout de suite. Le geste suivant réessaie.
    slow: u32,
    patience: u32,
    /// Ce que la mise en page de cette image a déjà coûté, en millisecondes.
    spent: f64,
    /// Ce que coûte une image, dit par l'essai ; `None` : mesuré.
    cost: Option<f64>,
    /// Le mouvement ne se coupe jamais (mesures, essais).
    pub keep_moving: bool,
    /// Pose la classe `vu` sur l'élément qui a le foyer.
    pub mark_focus: bool,
}

/// Quand un écran se dessine à la lettre : une fois arrêté (l'app), ou à chaque image (le banc).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exact {
    Settled,
    Always,
}

impl Window {
    pub fn new(css: &str, screen: Screen) -> Window {
        Window {
            styler: Styler::new(css),
            surface: blank(screen),
            scene: Scene::default(),
            dom: Dom::default(),
            page: None,
            anim: Anim::default(),
            uid: { thread_local!(static N: std::cell::Cell<u64> = const { std::cell::Cell::new(0) }); N.set(N.get() + 1); N.get() },
            keys: Vec::new(),
            screen,
            html: String::new(),
            live: Live::default(),
            hover: 0,
            press: 0,
            focus: 0,
            ring: false,
            pointer: None,
            scrolls: HashMap::new(),
            marks: HashMap::new(),
            sliding: false,
            fresh: false,
            moving: false,
            drawn: false,
            rough: Vec::new(),
            quick: false,
            posed: false,
            held: HashSet::new(),
            rolled: false,
            moved: false,
            pictures: 0, learned: 0,
            exact: Exact::Settled,
            slow: 0,
            patience: SLOW_RUN,
            spent: 0.0,
            cost: cfg!(test).then_some(0.0),
            keep_moving: false,
            mark_focus: false,
        }
    }

    /// Pour les essais : chaque image coûte ce temps, quelle que soit la charge de la machine qui les joue.
    pub fn lagging(&mut self, ms: f64) {
        self.cost = Some(ms);
    }

    pub fn screen(&self) -> Screen {
        self.screen
    }

    pub fn resize(&mut self, screen: Screen) {
        if self.screen != screen {
            self.surface = blank(screen);
            self.screen = screen;
            self.drawn = false;
            self.rough.clear();
            self.html.clear();
        }
    }

    /// Tout sera redessiné et renvoyé à l'écran (contexte graphique perdu).
    pub fn forget(&mut self) {
        self.drawn = false;
        self.html.clear();
    }

    /// Un écran neuf : ni foyer, ni défilement, ni mouvement en cours. Les styles déjà calculés restent.
    pub fn reset(&mut self) {
        let mut old = std::mem::replace(self, Window::new("", self.screen));
        std::mem::swap(&mut self.styler, &mut old.styler);
        (self.exact, self.patience, self.mark_focus, self.keep_moving, self.cost) = (old.exact, old.patience, old.mark_focus, old.keep_moving, old.cost);
    }

    /// Une autre image est attendue, sans qu'il se passe rien.
    pub fn moving(&self) -> bool {
        // Une image qui se lit arrivera bientôt.
        self.moving || super::galerie::waiting()
    }

    /// L'appareil ne suit pas : ce geste finit sans mouvement.
    pub fn calm(&self) -> bool {
        !self.keep_moving && self.slow >= self.patience
    }

    fn id_of(&self, key: u64) -> Id {
        if key == 0 { NONE } else { self.keys.iter().position(|k| *k == key).unwrap_or(NONE) }
    }

    /// Dessine l'écran à cette heure ; rend les cadres redessinés.
    pub fn draw(&mut self, html: &Html, now: f64) -> Vec<Frame> {
        self.lay(html, now);
        self.paint(now)
    }

    /// Met l'écran en page. Rien n'est refait si rien n'a changé.
    pub fn lay(&mut self, html: &Html, now: f64) {
        super::step!(Parse);
        let begun = std::time::Instant::now();
        super::lettres::set_scale(self.screen.k);
        super::galerie::arrived();
        let learned = super::galerie::learned();
        self.fresh |= std::mem::replace(&mut self.learned, learned) != learned;
        if self.html != html.0 {
            self.html.clone_from(&html.0);
            self.dom = Dom::parse(&html.0);
            self.keys = anime::keys(&self.dom);
            self.fresh = true;
        }
        let live = Live { hover: self.id_of(self.hover), active: self.id_of(self.press), focus: self.id_of(self.focus), ring: self.ring };
        self.fresh |= live.hover != self.live.hover || live.active != self.live.active || live.focus != self.live.focus || live.ring != self.live.ring;
        self.live = live;
        if self.mark_focus {
            // Une télécommande ne survole rien : l'élément choisi porte la classe des maquettes.
            let vu = super::dom::name("vu");
            for (i, n) in self.dom.nodes.iter_mut().enumerate().filter(|(_, n)| n.attr("data-tenu").is_none()) {
                n.classes.retain(|c| *c != vu);
                // Éteint, il garde le foyer : grisé et cerclé.
                if i == live.focus { n.classes.push(vu) }
            }
        }
        self.roll(now);
        if self.fresh || self.page.is_none() || !self.drawn || self.sliding {
            for _ in 0..2 {
                self.mark(now, false);
                self.page = Some(mise::lay(&self.styler, &self.dom, &self.live, self.screen, &|n| peint::size_of(n).map(|(w, h)| (w as f32, h as f32)), if self.drawn { self.page.as_ref() } else { None }));
                if !self.mark(now, true) { break }
            }
        }
        self.spent += begun.elapsed().as_secs_f64() * 1e3;
        super::step!(Html);
    }

    /// Un repère se pose sous l'élément choisi de son groupe, et y glisse. `look` : relire où est cet élément ; vrai s'il a bougé.
    fn mark(&mut self, now: f64, look: bool) -> bool {
        let class = super::dom::name("m-repere");
        let k = self.screen.k;
        let mut moved = false;
        if !look { self.sliding = false }
        let list: Vec<Id> = (0..self.dom.nodes.len()).filter(|i| self.dom.nodes[*i].classes.contains(&class)).collect();
        for i in list {
            let group = self.dom.nodes[i].parent;
            let key = self.keys[i];
            if look {
                let chosen = |n: &super::dom::Node| ["aria-checked", "aria-selected", "aria-pressed", "aria-expanded"].iter().any(|a| n.attr(a) == Some("true")) || n.attr("aria-current").is_some_and(|v| v != "false") || n.attr("data-la").is_some();
                let on = (i + 1..self.dom.nodes.len()).find(|n| !self.dom.nodes[*n].is_text() && chosen(&self.dom.nodes[*n]) && self.within(*n, group));
                let page = self.page.as_ref().unwrap();
                let at = |n: Id| page.tree.boxes.iter().find(|b| b.node == n && b.pseudo == Pseudo::None);
                let (Some(on), Some(g)) = (on.and_then(at), at(group)) else { moved |= self.marks.remove(&key).is_some(); continue };
                // Au point entier, comme le mesurent les maquettes.
                let r = [(on.x - g.x - g.layout.border.left) / k, (on.y - g.y - g.layout.border.top) / k, on.w() / k, on.h() / k].map(f32::round);
                match self.marks.get(&key).copied() {
                    Some((_, to, _)) if to.iter().zip(&r).all(|(a, b)| (a - b).abs() < 0.01) => {}
                    Some(m) if !self.screen.reduced && !self.calm() => { self.marks.insert(key, (slide(m, now), r, now)); moved = true }
                    _ => { self.marks.insert(key, (r, r, 0.0)); moved = true }
                }
            } else if let Some(m) = self.marks.get(&key).copied() {
                let r = slide(m, now);
                self.sliding |= r != m.1;
                let a = &mut self.dom.nodes[i].attrs;
                a.retain(|(k, _)| k != "style" && k != "hidden");
                a.push(("style".into(), format!("width:{}px;height:{}px;translate:{}px {}px", r[2], r[3], r[0], r[1])));
            } else if self.dom.nodes[i].attr("hidden").is_none() {
                self.dom.nodes[i].attrs.push(("hidden".into(), String::new()));
            }
        }
        moved
    }

    /// Dessine ce qui a changé.
    pub fn paint(&mut self, now: f64) -> Vec<Frame> {
        super::step!(Scene);
        let begun = std::time::Instant::now();
        let rolling = self.scrolls.values().any(|s| now - s.start < SCROLL_MS && s.from != s.to);
        let settled = self.exact == Exact::Settled;
        let pictures = peint::pictures_changed();
        let mut cuts = Vec::new();
        let mut before = Scene::default();
        let (mut quick, mut carried) = (false, false);
        // Rien n'a bougé depuis l'image d'avant : sa scène vaut encore.
        if !self.drawn || self.fresh || self.anim.moving || rolling || self.sliding || self.quick || self.posed || self.rolled || pictures != self.pictures {
            let (dom, k) = (&self.dom, self.screen.k);
            self.page.as_mut().expect("rien à dessiner").tree.stick(|b| dom.nodes.get(b.node).and_then(|n| n.attr("data-haut")).and_then(|v| v.parse::<f32>().ok()).map_or(0.0, |v| (v * k).clamp(0.0, b.overflow().1.max(0.0).round()).round()));
            let page = self.page.as_ref().expect("rien à dessiner");
            let screen = Screen { reduced: self.screen.reduced || self.calm(), ..self.screen };
            self.anim.prepare(&self.dom, page, &self.styler.sheet, &self.keys, screen, now, std::mem::take(&mut self.fresh), !self.screen.reduced);
            quick = settled && (self.anim.moving || rolling);
            // L'image qui suit un mouvement rend chaque couche à sa place ; les suivantes redessinent à la lettre.
            carried = quick || settled && self.quick;
            let roll: Vec<u64> = self.scrolls.iter().filter(|(_, s)| now - s.start < SCROLL_MS && s.from != s.to).map(|(k, _)| *k).collect();
            let scene = peint::scene_of(&self.dom, page, self.screen, &self.anim, peint::Moving { window: self.uid, keys: &self.keys, on: carried, held: &self.held, rolling: &roll });
            let all = self.surface.frame();
            cuts = if self.drawn { scene.damage(&self.scene, all) } else { vec![all] };
            self.held = if carried { scene.held.clone() } else { HashSet::new() };
            before = std::mem::replace(&mut self.scene, scene);
        }
        (self.rolled, self.pictures, self.quick, self.posed) = (rolling, pictures, quick, carried);
        super::step!(Draw);
        if carried {
            self.rough = peint::tidy(self.rough.drain(..).chain(cuts.iter().copied()), 6);
        } else if !self.rough.is_empty() {
            self.rough.retain(|f| !cuts.iter().any(|c| c.cut(f) == *f));
            if let Some(f) = self.rough.pop() {
                let h = ((FINE / f.w().max(1) as i64) as i32).max(32);
                if f.h() > h * 5 / 4 { self.rough.push(Frame { y0: f.y0 + h, ..f }) }
                cuts.push(if f.h() > h * 5 / 4 { Frame { y1: f.y0 + h, ..f } } else { f });
            }
        }
        couches::begin(carried);
        peint::set_quick(carried);
        if carried {
            self.held.extend(couches::compose(&mut self.surface, &self.scene.ops, &before.ops, &cuts, self.uid));
        } else {
            for f in &cuts {
                if let Some(mut s) = Surface::new(*f) {
                    s.draw(&self.scene.ops);
                    self.surface.copy(&s, *f);
                }
            }
        }
        if carried { couches::keep(self.uid, &self.held) } else { couches::rest(self.uid, KEPT) }
        super::step!(Html);
        self.moving = self.anim.moving || rolling || self.sliding || carried || !self.rough.is_empty();
        self.drawn = true;
        let spent = std::mem::take(&mut self.spent) + begun.elapsed().as_secs_f64() * 1e3;
        let spent = self.cost.unwrap_or(spent);
        if settled && self.anim.moving && !self.calm() {
            self.slow = if spent > SLOW_MS { self.slow + 1 } else { 0 };
        } else if !self.anim.moving && !self.moving {
            // Arrêté : le geste suivant réessaie, avec moins de patience si celui-ci n'a pas suivi.
            if self.calm() { self.patience = SLOW_AGAIN } else if self.moved { self.patience = SLOW_RUN }
            (self.slow, self.moved) = (0, false);
        }
        self.moved |= self.anim.moving;
        // Ce qui est sous le pointeur a pu changer sans qu'il bouge.
        if let Some(p) = self.pointer { self.point(Some(p)); }
        cuts
    }

    /// Pose le défilement de chaque zone sur son élément.
    fn roll(&mut self, now: f64) {
        for (key, s) in &self.scrolls {
            let Some(i) = self.keys.iter().position(|k| k == key) else { continue };
            let (x, y) = s.at(now);
            let a = &mut self.dom.nodes[i].attrs;
            a.retain(|(k, _)| k != "data-haut" && k != "data-gauche");
            a.push(("data-haut".into(), y.to_string()));
            a.push(("data-gauche".into(), x.to_string()));
        }
    }

    #[cfg(test)]
    pub fn live(&self) -> &Live {
        &self.live
    }

    /// Combien de pixels séparent l'écran, obtenu image après image, du même écran dessiné d'un coup (essais).
    #[cfg(any(test, feature = "vitrine"))]
    pub fn apart(&self) -> usize {
        peint::set_quick(false);
        couches::begin(false);
        let mut s = blank(self.screen);
        s.draw(&self.scene.ops);
        s.pix.data().chunks_exact(4).zip(self.surface.pix.data().chunks_exact(4)).filter(|(a, b)| a != b).count()
    }

    // MARK: Pointeur

    pub fn pointer(&self) -> Option<(f32, f32)> {
        self.pointer
    }

    /// L'élément qui répond sous ce point, en pixels réels.
    pub fn under(&self, x: f32, y: f32) -> Id {
        let within = |r: &[f32; 4]| x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3];
        self.scene.spots.iter().rev().find(|s| within(&s.seen) && within(&s.rect) && s.seen[2] > 0.0 && !self.inert(s.node)).map_or(NONE, |s| s.node)
    }

    /// Le pointeur bouge ; vrai si l'écran change.
    pub fn point(&mut self, at: Option<(f32, f32)>) -> bool {
        self.pointer = at;
        let n = at.map_or(NONE, |(x, y)| self.under(x, y));
        let k = if n == NONE { 0 } else { self.keys[n] };
        std::mem::replace(&mut self.hover, k) != k
    }

    pub fn press(&mut self, on: bool) {
        self.press = if on { self.hover } else { 0 };
    }

    pub fn hovered(&self) -> Id {
        self.id_of(self.hover)
    }

    /// Fait défiler la zone sous le pointeur ; vrai si elle bouge.
    pub fn wheel(&mut self, x: f32, y: f32, by: (f32, f32), now: f64) -> bool {
        let k = self.screen.k;
        let Some((n, _, over)) = self.scene.scrolls.iter().rev().find(|(_, r, o)| x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3] && (o.0 > 0.0 && by.0 != 0.0 || o.1 > 0.0 && by.1 != 0.0)).cloned() else { return false };
        let to = self.scrolls.get(&self.keys[n]).map_or((0.0, 0.0), |s| s.to);
        self.scroll_to(n, ((to.0 + by.0).clamp(0.0, over.0 / k), (to.1 + by.1).clamp(0.0, over.1 / k)), Some(now))
    }

    /// Place le défilement d'une zone, en points ; `now` : en douceur.
    pub fn scroll_to(&mut self, n: Id, to: (f32, f32), now: Option<f64>) -> bool {
        let e = self.scrolls.entry(self.keys[n]).or_default();
        if e.to == to {
            return false;
        }
        let from = now.map_or(to, |t| e.at(t));
        *e = Scroll { from, to, start: now.unwrap_or(0.0) };
        self.rolled = true;
        true
    }

    /// Où en est le défilement d'une zone, en points.
    pub fn scrolled(&self, n: Id) -> (f32, f32) {
        let (mx, my) = self.page.as_ref().and_then(|p| p.tree.boxes.iter().find(|b| b.node == n && b.pseudo == Pseudo::None)).map_or((0.0, 0.0), |b| b.overflow());
        let k = self.screen.k;
        self.scrolls.get(&self.keys[n]).map_or((0.0, 0.0), |s| (s.to.0.clamp(0.0, mx.max(0.0).round() / k), s.to.1.clamp(0.0, my.max(0.0).round() / k)))
    }

    /// À quelle hauteur est un élément dans ce qui défile, en points, où que l'on en soit.
    pub fn depth(&self, n: Id, zone: Id) -> Option<f32> {
        let page = self.page.as_ref()?;
        let at = |n: Id| page.tree.boxes.iter().find(|b| b.node == n && b.pseudo == Pseudo::None);
        Some((at(n)?.y - at(zone)?.y) / self.screen.k)
    }

    /// La taille d'un élément, en points.
    pub fn size(&self, n: Id) -> Option<(f32, f32)> {
        let k = self.screen.k;
        self.page.as_ref()?.tree.boxes.iter().find(|b| b.node == n && b.pseudo == Pseudo::None).map(|b| (b.w() / k, b.h() / k))
    }

    /// Dans une partie sans effet (`inert`) : ni pointeur, ni clavier.
    pub fn inert(&self, mut n: Id) -> bool {
        while n != NONE {
            if self.dom.nodes[n].attr("inert").is_some() { return true }
            n = self.dom.nodes[n].parent;
        }
        false
    }

    // MARK: Foyer

    pub fn focused(&self) -> Id {
        self.id_of(self.focus)
    }
    pub fn ring(&self) -> bool {
        self.ring
    }
    pub fn set_focus(&mut self, n: Id, ring: bool) {
        self.focus = if n == NONE { 0 } else { self.keys[n] };
        self.ring = ring;
    }

    /// Tout le texte de l'écran, une espace entre deux morceaux : pour les essais.
    pub fn text(&self) -> String {
        self.dom.nodes.iter().filter(|n| n.is_text()).map(|n| n.text.trim()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ")
    }

    /// Le premier élément qui répond à ce sélecteur.
    pub fn find(&self, q: &str) -> Id {
        self.find_in(q, 0)
    }
    pub fn find_in(&self, q: &str, root: Id) -> Id {
        self.all(q, root).into_iter().next().unwrap_or(NONE)
    }
    pub fn all(&self, q: &str, root: Id) -> Vec<Id> {
        let l: Vec<Selector> = super::css::split(q, ',').iter().filter_map(|s| selector(s.trim())).collect();
        (root..self.dom.nodes.len()).filter(|i| !self.dom.nodes[*i].is_text() && self.within(*i, root) && l.iter().any(|s| self.styler.sheet.hits(&self.dom, *i, s))).collect()
    }
    pub fn within(&self, mut n: Id, root: Id) -> bool {
        while n != NONE {
            if n == root {
                return true;
            }
            n = self.dom.nodes[n].parent;
        }
        false
    }

    /// Ce que Tab parcourt sous `root`, dans l'ordre de lecture.
    pub fn stops(&self, root: Id) -> Vec<Id> {
        let page = self.page.as_ref();
        (0..self.dom.nodes.len())
            .filter(|i| {
                let n = &self.dom.nodes[*i];
                let on = matches!(n.tag.as_str(), "button" | "input" | "a" | "textarea") && n.attr("disabled").is_none() && n.attr("tabindex") != Some("-1")
                    // Un seul arrêt par groupe de choix : les flèches vont de l'un à l'autre.
                    && !(n.attr("role") == Some("radio") && n.attr("aria-checked") == Some("false"));
                on && self.within(*i, root) && !self.inert(*i) && page.is_some_and(|p| p.tree.boxes.iter().any(|b| b.node == *i))
            })
            .collect()
    }

    /// Le cadre d'un élément à l'écran, en points.
    pub fn rect(&self, n: Id) -> Option<[f32; 4]> {
        let k = self.screen.k;
        self.scene.spots.iter().rev().find(|s| s.node == n).map(|s| s.rect).or_else(|| self.page.as_ref()?.tree.boxes.iter().find(|b| b.node == n && b.pseudo == Pseudo::None).map(|b| [b.x, b.y, b.w(), b.h()])).map(|r| r.map(|v| v / k))
    }

    /// Ce qui manque au foyer pour être entier à l'écran : `None`, rien (essais, vitrine).
    pub fn cut_short(&self) -> Option<String> {
        self.cut_short_at(self.focused())
    }
    pub fn cut_short_at(&self, n: Id) -> Option<String> {
        if n == NONE { return Some("aucun foyer".into()) }
        let x = &self.dom.nodes[n];
        let name = format!("« {} »", x.attr("data-id").or(x.attr("data-v")).or(x.attr("data-a")).unwrap_or(&x.tag));
        let Some(s) = self.scene.spots.iter().rev().find(|s| s.node == n) else { return Some(format!("{name} n'est pas dessiné")) };
        let (r, v) = (s.rect, s.seen);
        let whole = r[0] >= -1.5 && r[1] >= -1.5 && r[0] + r[2] <= self.screen.w + 1.5 && r[1] + r[3] <= self.screen.h + 1.5
            && v[0] <= r[0] + 1.5 && v[1] <= r[1] + 1.5 && v[0] + v[2] >= r[0] + r[2] - 1.5 && v[1] + v[3] >= r[1] + r[3] - 1.5;
        (!whole).then(|| format!("{name} coupé : {:?}, visible {:?}", r.map(f32::round), v.map(f32::round)))
    }

    /// La place d'un élément dans la mise en page du moment, en points, sans ses transformations ni aucun défilement :
    /// connue avant d'être dessinée.
    pub fn laid(&self, n: Id) -> Option<[f32; 4]> {
        let k = self.screen.k;
        self.page.as_ref()?.tree.boxes.iter().find(|b| b.node == n && b.pseudo == Pseudo::None).map(|b| [b.x, b.y, b.w(), b.h()].map(|v| v / k))
    }

    /// Le texte d'un élément est-il coupé ? À un point près, comme le mesurent les maquettes.
    pub fn overflows(&self, n: Id) -> bool {
        let Some(page) = &self.page else { return false };
        let l = &page.tree.boxes;
        let Some(b) = l.iter().find(|b| b.node == n && b.pseudo == Pseudo::None) else { return false };
        let need = std::iter::once(b).chain(b.kids.iter().map(|k| &l[*k])).filter_map(|b| if let mise::Kind::Flow(f) = &b.kind { Some(f.widths().0) } else { None }).fold(0.0, f32::max);
        (need / self.screen.k).round() > (b.content().0 / self.screen.k).round() + 1.0
    }

    /// De combien une zone peut descendre, en points.
    pub fn room(&self, n: Id) -> f32 {
        self.page.as_ref().and_then(|p| p.tree.boxes.iter().find(|b| b.node == n && b.pseudo == Pseudo::None)).map_or(0.0, |b| b.reach().1 / self.screen.k)
    }

    /// De combien une zone est descendue, en points.
    pub fn scrolled_down(&self, n: Id) -> f32 {
        self.keys.get(n).and_then(|k| self.scrolls.get(k)).map_or(0.0, |s| s.to.1)
    }

    /// Le voisin d'un élément dans une direction : le plus proche, en restant dans la rangée si elle continue.
    pub fn neighbour(&self, from: Id, list: &[Id], dx: i32, dy: i32) -> Id {
        let Some(c) = self.rect(from) else { return NONE };
        let cx = c[0] + c[2] / 2.0;
        let (mut best, mut d0) = (NONE, 1e9f32);
        for &n in list.iter().filter(|n| **n != from) {
            let Some(r) = self.rect(n).filter(|r| r[2] > 0.0) else { continue };
            let (cr, cb, rr, rb) = (c[0] + c[2], c[1] + c[3], r[0] + r[2], r[1] + r[3]);
            let ahead = if dx != 0 { if dx > 0 { r[0] - cr } else { c[0] - rr } } else if dy > 0 { r[1] - cb } else { c[1] - rb };
            if ahead < -6.0 {
                continue;
            }
            let aside = if dx != 0 { ((r[1] + r[3] / 2.0 - c[1] - c[3] / 2.0).abs() - (r[3] + c[3]) / 2.0).max(0.0) } else { (r[0] - cr).max(c[0] - rr).max(0.0) };
            if dx != 0 && aside > 2.0 {
                continue;
            }
            let d = ahead + aside * if dy != 0 { 0.35 } else { 3.0 } + if dx != 0 { 0.0 } else { (r[0] + r[2] / 2.0 - cx).abs() * 0.05 };
            if d < d0 {
                (best, d0) = (n, d);
            }
        }
        best
    }

    /// Un élément dans sa rangée, sans son glissement : place, largeur, largeur visible, largeur entière, et s'il est le
    /// premier. En points.
    pub fn in_row(&self, n: Id, row: Id) -> Option<(f32, f32, f32, f32, bool)> {
        let page = self.page.as_ref()?;
        let at = |n: Id| page.tree.boxes.iter().find(|b| b.node == n && b.pseudo == Pseudo::None);
        let (b, g) = (at(n)?, at(row)?);
        let p = at(self.dom.nodes[row].parent)?;
        let k = self.screen.k;
        let end = self.dom.elements(row).filter_map(at).map(|b| b.x + b.w() - g.x).fold(g.w(), f32::max);
        Some(((b.x - g.x) / k, b.w() / k, p.content().0 / k, end / k, self.dom.elements(row).next() == Some(n)))
    }

    /// Un des éléments de cette rangée se montre-t-il à cette hauteur, en points ?
    pub fn row_at(&self, row: Id, y: f32) -> bool {
        let y = y * self.screen.k;
        self.dom.elements(row).any(|n| self.scene.spots.iter().any(|s| s.node == n && (s.rect[1]..s.rect[1] + s.rect[3]).contains(&y)))
    }

    /// Fait défiler ce qu'il faut pour qu'un élément se voie ; `above`, `below` : la place gardée autour, en
    /// points.
    pub fn reveal(&mut self, n: Id, above: f32, below: f32, now: Option<f64>) -> bool {
        let Some(page) = self.page.as_ref() else { return false };
        let at = |n: Id| page.tree.boxes.iter().find(|b| b.node == n && b.pseudo == Pseudo::None);
        let Some(b) = at(n) else { return false };
        let k = self.screen.k;
        let Some((z, _, over)) = self.scene.scrolls.iter().rev().find(|(z, ..)| self.within(n, *z)).cloned() else { return false };
        let Some(o) = at(z) else { return false };
        // Au point entier, comme le mesurent les maquettes.
        let (top, h, hold) = (((b.y - o.y) / k).round(), (b.h() / k).round(), (o.h() / k).round());
        let cur = self.scrolls.get(&self.keys[z]).map_or(0.0, |s| s.to.1);
        let to = if top - above < cur { top - above } else if top + h + below > cur + hold { top + h + below - hold } else { return false };
        self.scroll_to(z, (0.0, to.clamp(0.0, over.1 / k)), now)
    }

    /// Ce qu'un élément demande : le sien, ou celui du parent qui le porte.
    pub fn act(&self, mut n: Id) -> Option<(String, String)> {
        if self.inert(n) { return None }
        while n != NONE {
            let x = &self.dom.nodes[n];
            if x.attr("disabled").is_some() {
                return None;
            }
            if let Some(a) = x.attr("data-a") {
                return Some((a.to_string(), x.attr("data-v").unwrap_or("").to_string()));
            }
            n = x.parent;
        }
        None
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        couches::rest(self.uid, 0);
    }
}

fn slide(m: ([f32; 4], [f32; 4], f64), now: f64) -> [f32; 4] {
    let t = kybernow_rules::motion::marker(0.0, 1.0);
    if m.0 == m.1 || now - m.2 >= t.duration { return m.1 }
    let e = t.at(now - m.2) as f32;
    std::array::from_fn(|i| m.0[i] + (m.1[i] - m.0[i]) * e)
}

fn blank(s: Screen) -> Surface {
    Surface::new(Frame { x0: 0, y0: 0, x1: s.w.max(1.0) as i32, y1: s.h.max(1.0) as i32 }).expect("écran vide")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une page de 200 × 200, sans marge.
    fn page(css: &str, body: &str) -> Window {
        let mut w = Window::new(&format!("html,body{{margin:0;padding:0;display:block}}{css}"), Screen { w: 200.0, h: 200.0, k: 1.0, reduced: true });
        w.exact = Exact::Always;
        w.draw(&Html(format!("<html><body>{body}</body></html>")), 0.0);
        w
    }
    fn dot(w: &Window, x: usize, y: usize) -> [u8; 4] {
        let i = (y * 200 + x) * 4;
        w.surface.pix.data()[i..i + 4].try_into().unwrap()
    }

    #[test]
    fn une_partie_inerte_ne_repond_pas() {
        let w = page("", "<div inert=\"\"><button data-a=\"un\">Un</button></div><button data-a=\"deux\">Deux</button>");
        let (a, b) = (w.find("[data-a=un]"), w.find("[data-a=deux]"));
        assert!(w.inert(a) && !w.inert(b));
        assert_eq!((w.act(a), w.act(b).map(|a| a.0)), (None, Some("deux".to_string())));
    }

    #[test]
    fn un_titre_colle_en_haut_de_sa_page() {
        let html = "<div class=\"p\"><div class=\"t\"></div><div class=\"c\"></div></div>";
        let mut w = page(".p{height:100px;overflow-y:auto;display:block}.t{position:sticky;top:0;height:20px;background:#f00;display:block}.c{height:300.4px;display:block}", html);
        let p = w.find(".p");
        w.scroll_to(p, (0.0, 150.0), None);
        w.draw(&Html(format!("<html><body>{html}</body></html>")), 1.0);
        assert_eq!(w.scrolled(p).1, 150.0);
        assert_eq!((dot(&w, 5, 0), dot(&w, 5, 19), dot(&w, 5, 21)[0]), ([255, 0, 0, 255], [255, 0, 0, 255], 0));
        // Le bout de la page tombe sur un pixel : 320,4 points, moins les 100 de la fenêtre.
        w.scroll_to(p, (0.0, 9999.0), None);
        w.draw(&Html(format!("<html><body>{html}</body></html>")), 2.0);
        assert_eq!(w.scrolled(p).1, 220.0);
    }

    /// Un geste : la boîte glisse. Combien d'images de mouvement avant qu'il s'arrête ?
    fn slid(w: &mut Window, to: f32, now: &mut f64) -> usize {
        let html = Html(format!("<html><body><div class=\"b\" style=\"transform:translateX({to}px)\"></div></body></html>"));
        let mut n = 0;
        for _ in 0..80 {
            *now += 1000.0 / 60.0;
            w.draw(&html, *now);
            if !w.moving() { break }
            n += w.anim.moving as usize;
        }
        assert!(!w.moving() && dot(w, to as usize + 5, 5) == [255, 0, 0, 255] && dot(w, 199, 5)[3] == 0, "arrivée");
        n
    }

    #[test]
    fn un_appareil_lent_reessaie_au_geste_suivant() {
        let mut w = Window::new("html,body{margin:0;padding:0;display:block}.b{width:20px;height:20px;background:#f00;transition:transform .3s linear}", Screen { w: 200.0, h: 200.0, k: 1.0, reduced: false });
        let mut now = 0.0;
        slid(&mut w, 0.0, &mut now);
        w.lagging(200.0);
        assert_eq!(slid(&mut w, 100.0, &mut now), SLOW_RUN as usize, "quatre images lentes, puis l'arrivée");
        assert_eq!(slid(&mut w, 0.0, &mut now), SLOW_AGAIN as usize, "un second essai, plus court");
        // La machine respire : le mouvement revient, en entier.
        w.lagging(0.0);
        assert!(slid(&mut w, 100.0, &mut now) >= 17);
        w.lagging(200.0);
        assert_eq!(slid(&mut w, 0.0, &mut now), SLOW_RUN as usize);
    }

    #[test]
    fn la_mise_en_page_compte_dans_la_mesure() {
        let mut w = page(".b{width:10px}", "<div class=\"b\"></div>");
        w.lay(&Html("<html><body><div class=\"b\">x</div></body></html>".into()), 1.0);
        assert!(w.spent > 0.0);
        w.paint(1.0);
        assert_eq!(w.spent, 0.0);
    }

    #[test]
    fn un_trou_laisse_voir_dessous() {
        let w = page(".f{position:absolute;inset:0;background:#123456}.t{position:absolute;left:50px;top:50px;width:40px;height:40px}", "<div class=\"f\"></div><div class=\"t\" data-trou=\"\"></div>");
        assert_eq!((dot(&w, 10, 10)[3], dot(&w, 70, 70)[3], dot(&w, 95, 70)[3]), (255, 0, 255));
    }

    #[test]
    fn un_fond_deplace_s_arrete_au_bord_de_sa_boite() {
        let w = page(".b{position:absolute;left:50px;top:50px;width:40px;height:40px;background:linear-gradient(#0f0,#0f0) 20px 0/40px 40px no-repeat}", "<div class=\"b\"></div>");
        assert_eq!((dot(&w, 60, 60)[3], dot(&w, 80, 60)[3], dot(&w, 100, 60)[3]), (0, 255, 0));
    }

    #[test]
    fn un_bouton_vise_se_marque() {
        let mut w = page(".t-it{width:10px;height:10px}", "<button class=\"t-it\"></button>");
        w.mark_focus = true;
        w.set_focus(w.find(".t-it"), true);
        w.draw(&Html("<html><body><button class=\"t-it\"></button></body></html>".into()), 1.0);
        assert_ne!(w.find(".t-it.vu"), NONE);
    }
}
