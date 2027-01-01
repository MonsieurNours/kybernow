//! KyberNow Link OS à l'écran : le démarrage, le premier réglage, les réglages du boîtier, le clavier. Tout l'écran est à
//! lui tant qu'il est ouvert ([`Ui::case`]). Ce qui se choisit part à l'app ([`Order::Case`]) ; ici, seulement le foyer, le
//! clavier et la lumière du bloc.

use super::{Event, Key, Order, Ui, bloc};
use crate::cristal::{Html, Id, NONE, Window, set_picture};
use crate::html;
use crate::vues::boitier::{self as vue, Facts, Keyboard, Rubric, Step};
use crate::vues::{self, Stage};
use kybernow_rules::block::Place;

/// La place du bloc de l'accueil, au salon : celle de l'image du démarrage.
pub(super) const SPOT: Place = Place { x: 384.0, y: 326.0, side: 440.0 };
const GLIDE: f64 = 420.0;
/// Le bloc éteint, redessiné à chaque avancée de son trait.
const OFF: &str = "boitier/eteint";

/// Où en est le boîtier.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Now {
    /// L'image du démarrage, et ce qu'elle dit (« Recherche du réseau… »).
    #[default]
    Boot,
    Setup(Step),
    /// Les réglages, par-dessus l'accueil.
    Settings,
    /// Écran noir ; le moindre geste réveille.
    Asleep,
}

#[derive(Clone, Debug, Default)]
pub struct Case {
    pub now: Now,
    pub said: String,
    pub facts: Facts,
    /// La rubrique ouverte.
    pub at: usize,
    pub keyboard: Option<Keyboard>,
    /// « redem » ou « arret » : la question posée.
    pub sure: Option<&'static str>,
    /// L'ancienne page s'efface pendant que la neuve entre.
    ghost: Option<(Html, f64)>,
    passing: Option<(f64, bool)>,
    since: f64,
    /// Le trait du bloc : d'où, jusqu'où, depuis quand.
    light: (f64, f64, f64),
    /// Ce que montre l'image du bloc : son trait, sa taille.
    drawn: (u32, u32),
    /// Le foyer de la page, sous le clavier ou la question.
    kept: String,
}

/// Ce qui prend le foyer en arrivant sur une page.
fn first(s: Step, f: &Facts) -> String {
    match s {
        Step::Language => format!("l-{}", if crate::i18n::english() { "en" } else { "fr" }),
        Step::Place => format!("u-{}", f.desk as u8),
        Step::Wifi if !f.wifi.is_empty() => "w-0".into(),
        Step::Wifi | Step::Offline => "encore".into(),
        Step::Phone => "retourwifi".into(),
        Step::Computer if f.network.is_none() => "reseau".into(),
        Step::Computer if f.near.is_empty() => "finir".into(),
        Step::Computer => vue::near_id(0, &f.near[0]),
        Step::Compare => "annule".into(),
        Step::Empty => "ajoute".into(),
        Step::Controller | Step::Cable => "suite".into(),
    }
}

/// L'élément suivant dans une direction. De haut en bas, la rangée la plus proche d'abord : une ligne pleine largeur ne se
/// saute pas.
fn next(win: &Window, here: Id, l: &[Id], dx: i32, dy: i32) -> Id {
    let Some(a) = win.rect(here).filter(|_| dy != 0) else { return win.neighbour(here, l, dx, dy) };
    let gap = |r: [f32; 4]| if dy > 0 { r[1] - (a[1] + a[3]) } else { a[1] - (r[1] + r[3]) };
    let rows: Vec<(Id, [f32; 4])> = l.iter().filter(|n| **n != here).filter_map(|n| Some((*n, win.rect(*n)?))).filter(|(_, r)| gap(*r) > -8.0).collect();
    let near = rows.iter().map(|(_, r)| gap(*r)).fold(f32::INFINITY, f32::min);
    let side = |r: [f32; 4]| (r[0] - (a[0] + a[2])).max(a[0] - (r[0] + r[2])).max(0.0) * 4.0 + (r[0] - a[0]).abs().min((r[0] + r[2] / 2.0 - a[0] - a[2] / 2.0).abs());
    rows.into_iter().filter(|(_, r)| gap(*r) < near + 24.0).min_by(|x, y| side(x.1).total_cmp(&side(y.1))).map_or(NONE, |x| x.0)
}

impl Ui {
    /// L'image du démarrage, le bloc éteint à sa place.
    pub fn case_boot(&mut self, said: String) {
        let facts = self.case.take().map(|c| c.facts).unwrap_or_default();
        self.close_all();
        self.case = Some(Case { said, facts, since: self.now, ..Case::default() });
        self.case_light(0.0, 0.0);
    }

    /// Une page du premier réglage. `back` : on revient en arrière.
    pub fn case_step(&mut self, s: Step, facts: Facts, back: bool) {
        let (body, from) = (self.body.clone(), self.case_beam());
        let passed = matches!(self.case, Some(Case { now: Now::Setup(_), .. })) && !self.reduced;
        let want = first(s, &facts);
        self.close_all();
        self.case = Some(Case { now: Now::Setup(s), facts, since: self.now, ghost: passed.then(|| (body, self.now)), passing: passed.then_some((self.now, back)), kept: want.clone(), ..Case::default() });
        self.case_light(if passed { from } else { s.beam() }, s.beam());
        self.want = Some(format!("[data-id={want}]"));
    }

    /// Les réglages du boîtier, sur une rubrique.
    pub fn case_settings(&mut self, facts: Facts, rubric: Option<&str>) {
        let at = rubric.and_then(|r| vue::rubrics(&facts).iter().position(|x| x.id == r)).unwrap_or(0);
        let id = vue::rubrics(&facts)[at].id;
        self.close_all();
        self.case = Some(Case { now: Now::Settings, facts, at, since: self.now, kept: format!("r-{id}"), ..Case::default() });
        self.want = Some(format!("[data-id=r-{id}]"));
    }

    pub fn case_sleep(&mut self) {
        let facts = self.case.take().map(|c| c.facts).unwrap_or_default();
        self.case = Some(Case { now: Now::Asleep, facts, since: self.now, ..Case::default() });
        self.sound("back");
    }

    /// Ce que l'app sait a changé ; la page reste, le foyer aussi s'il existe encore.
    pub fn case_facts(&mut self, change: impl FnOnce(&mut Facts)) {
        let Some(c) = &mut self.case else { return };
        let (pad, near, wifi) = (c.facts.pad.is_some(), c.facts.near.is_empty(), c.facts.wifi.is_empty());
        change(&mut c.facts);
        // Ce que l'on attendait est là : le foyer y va.
        let arrived = match c.now {
            Now::Setup(Step::Controller) => !pad && c.facts.pad.is_some(),
            Now::Setup(Step::Computer) => near && !c.facts.near.is_empty(),
            Now::Setup(Step::Wifi) => wifi && !c.facts.wifi.is_empty(),
            _ => false,
        };
        if arrived && c.keyboard.is_none() && let Now::Setup(s) = c.now {
            self.sound("key");
            let id = first(s, &self.case.as_ref().unwrap().facts);
            self.want = Some(format!("[data-id={id}]"));
        }
    }

    pub fn case_keyboard(&mut self, k: Keyboard) {
        let id = vue::keys(&k)[0].chars().next().unwrap_or('a');
        if let Some(c) = &mut self.case { (c.keyboard, c.since) = (Some(k), self.now) }
        self.want = Some(format!(".kb [data-id=\"k-{id}\"]"));
    }

    /// Ce qui a été tapé est refusé : le clavier reste, et le dit.
    pub fn case_refused(&mut self, why: String) {
        if let Some(k) = self.case.as_mut().and_then(|c| c.keyboard.as_mut()) { (k.wrong, k.help) = (true, why) }
        self.sound("snag");
    }

    /// Le boîtier rend l'écran : le bloc s'allume, l'accueil est prêt.
    pub fn case_done(&mut self) {
        if self.case.take().is_some() {
            self.go_home();
            self.settle();
            self.dawn();
            self.want = Some(self.main().into());
        }
    }

    pub fn case_step_now(&self) -> Option<Step> {
        match self.case.as_ref()?.now { Now::Setup(s) => Some(s), _ => None }
    }

    /// Le trait du bloc éteint avance jusqu'à `beam`. Le bloc vivant attend dessous, à la même place.
    fn case_light(&mut self, from: f64, beam: f64) {
        self.block.set_place(bloc::inside(self.place, self.size, SPOT));
        self.block.lean_to(0.0, 0.0, false);
        if let Some(c) = &mut self.case { c.light = (from, beam, self.now) }
    }

    /// Le trait du bloc avance encore.
    pub(super) fn case_moving(&self) -> bool {
        self.case.as_ref().is_some_and(|c| c.light.0 != c.light.1 && self.now - c.light.2 < GLIDE + 20.0)
    }

    /// Où en est le trait, à cette heure.
    fn case_beam(&self) -> f64 {
        let Some((a, b, t)) = self.case.as_ref().map(|c| c.light) else { return 0.0 };
        let p = ((self.now - t) / GLIDE).clamp(0.0, 1.0);
        let e = kybernow_rules::motion::Curve { x1: 0.3, y1: 0.0, x2: 0.5, y2: 1.0 }.at(p);
        a + (b - a) * e
    }

    /// Le bloc éteint, redessiné quand son trait a bougé.
    fn case_block(&mut self) -> Html {
        let k = self.scale as f32;
        let beam = (self.case_beam() * 440.0).round() / 440.0;
        let side = SPOT.side as f32;
        let key = ((beam * 1e4) as u32, (side * k * 100.0) as u32);
        let Some(c) = &mut self.case else { return Html::default() };
        if c.drawn != key {
            c.drawn = key;
            set_picture(OFF, crate::eteint::picture(side * k, beam as f32));
        }
        let at = bloc::inside(self.place, self.size, SPOT);
        let whole = ((side * k * crate::eteint::AROUND).ceil() * 2.0 + side * k).ceil() / k;
        let pad = (side * k * crate::eteint::AROUND).ceil() / k;
        html!("<img class=\"lo-bl\" src=\"{}\" style=\"left:{}px;top:{}px;width:{}px;height:{}px\"></img>", OFF, at.x as f32 - side / 2.0 - pad, at.y as f32 - side / 2.0 - pad, whole, whole)
    }

    pub(super) fn case_html(&mut self) -> Html {
        let p = self.pad.unwrap_or_default();
        let block = matches!(self.case.as_ref().map(|c| &c.now), Some(Now::Boot | Now::Setup(_))).then(|| self.case_block());
        let margin = bloc::margin(self.place, self.size);
        let c = self.case.as_mut().unwrap();
        let now = self.now;
        let said = (c.now == Now::Boot && !c.said.is_empty()).then(|| html!("<p class=\"lo-et\" role=\"status\">{}</p>", c.said));
        if c.ghost.as_ref().is_some_and(|g| now - g.1 >= 90.0) { c.ghost = None }
        if c.passing.is_some_and(|p| now - p.0 > 700.0) { c.passing = None }
        let mut body = match &c.now {
            Now::Boot => Html::default(),
            Now::Setup(s) => html!("<div class=\"sf lo-fl\">{}</div>", vue::flow(*s, &c.facts)),
            Now::Settings => {
                let l = vue::rubrics(&c.facts);
                html!("<div class=\"sf sp\">{}</div>", vue::settings(crate::textes::tx("linkos.boxSettings.boxSettings"), &[&c.facts.name[..], &format!("KyberNow Link OS {}", c.facts.version)].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" · "), &l, c.at))
            }
            Now::Asleep => html!("<div class=\"sf lo-no\"></div>"),
        }
        .0;
        // L'étape d'avant s'efface pendant que la neuve entre.
        if matches!(c.now, Now::Setup(_)) {
            self.body = Html(body.clone());
            if let Some((t, back)) = c.passing { body = body.replacen("<div ", &format!("<div data-mouv=\"passe\" data-t=\"{t}\" data-sens=\"{}\" data-items=\"none\" ", if back { -1 } else { 1 }), 1) }
if let Some((h, t)) = &c.ghost {
                let inner = h.0.split_once('>').map_or("", |x| x.1);
                body.truncate(body.rfind("</div>").unwrap_or(body.len()));
                body += &html!("<div class=\"m-fantome\" data-mouv=\"fantome\" data-t=\"{}\" data-sens=\"{}\">{}</div></div>", t, if c.passing.is_some_and(|p| p.1) { "-1" } else { "1" }, Html(inner.strip_suffix("</div>").unwrap_or(inner).to_string())).0;
            }
        }
        // Sous un clavier ou une question, ce qui avait le foyer se voit encore.
        if (c.keyboard.is_some() || c.sure.is_some()) && let Some(i) = body.find(&format!("\" data-id=\"{}\"", c.kept)) { body.insert_str(i, " vu\" data-tenu=\"") }
        let over = |class: &str, h: Html| html!("<div class=\"sf-v\" data-mouv=\"voile\" data-t=\"{}\"></div><div class=\"sf {}\" data-mouv=\"ouvre\" data-t=\"{}\" data-items=\"none\">{}</div>", c.since, class, c.since, h);
        if let Some(k) = &c.keyboard { body += &over(if k.digits { "dia kb court" } else { "dia kb" }, vue::keyboard(k, p)).0 }
        if let Some(k) = c.sure { body += &over("dia", vue::confirm(k)).0 }
        let now_ = c.now.clone();
        if let Some(o) = self.over() { body += &html!("<div class=\"g-tele\">{}</div>", o).0 }
        let hints = match &now_ { Now::Setup(s) => Some(vue::legend_of(Some(*s), p)), Now::Settings => Some(vue::legend_of(None, p)), _ => None };
        vues::stage(Stage { place: self.place, dark: true, tint: Default::default(), block: None, scene: "tv", body: html!("{}<div class=\"sf-c\">{}{}</div>", block.map(|b| html!("<div class=\"lo-en vie\">{}{}</div>", b, said)), Html(body), hints), journey: None, legend: true, class: "", margin })
    }

    fn case_order(&mut self, act: &str, value: &str) {
        self.orders.push(Order::Case { act: act.into(), value: value.into() });
    }

    /// La page où l'on est : le clavier, la question, ou ce qui est dessous.
    fn case_root(&self, win: &Window) -> Id {
        win.all(".sf", 0).last().copied().unwrap_or(0)
    }

    pub(super) fn case_event(&mut self, e: Event, win: &mut Window) {
        let Some(c) = &self.case else { return };
        if c.now == Now::Asleep {
            if matches!(e, Event::Down(..) | Event::Key { .. } | Event::Choose(_)) { self.sound("lamp"); self.case_order("reveille", "") }
            return;
        }
        match e {
            Event::Move(x, y) => {
                win.point(Some((x, y)));
                let n = win.hovered();
                if n != NONE && win.dom.nodes[n].has_class("t-it") { self.case_land(n, win) }
            }
            // Le doigt arrive déjà en gestes de souris (`Ui::event`).
            Event::Finger(t, x, y) => if let Some(e) = self.finger(t, x, y, win) { self.case_event(e, win) },
            Event::Leave => { win.point(None); }
            Event::Down(x, y) => { win.point(Some((x, y))); win.press(true) }
            Event::Up(x, y) => { win.point(Some((x, y))); win.press(false); let n = win.hovered(); self.case_pick(n, win) }
            Event::Second(..) | Event::KeyUp(_) => {}
            Event::Wheel { x, y, dx, dy } => { win.wheel(x, y, (dx, dy), self.now); }
            Event::Choose(q) => { let n = win.find_in(&q, self.case_root(win)); self.case_pick(n, win) }
            Event::Text(t) => for ch in t.chars().filter(|c| !c.is_control()) { self.case_type(ch) },
            Event::Key { key, repeat, .. } => match key {
                Key::Back if self.case.as_ref().is_some_and(|c| c.keyboard.is_some()) => self.case_erase(),
                Key::Escape | Key::Back => self.case_back(win),
                Key::Enter if !repeat => { let n = win.focused(); self.case_pick(n, win) }
                Key::Left => self.case_walk(-1, 0, win),
                Key::Right => self.case_walk(1, 0, win),
                Key::Up => self.case_walk(0, -1, win),
                Key::Down => self.case_walk(0, 1, win),
                _ => {}
            },
        }
    }

    /// X : effacer ; Y : majuscule ; Start : continuer, ou fermer les réglages.
    pub fn case_button(&mut self, b: crate::vues::manette::Button) {
        use crate::vues::manette::Button;
        let Some(c) = &mut self.case else { return };
        match (b, &mut c.keyboard) {
            (Button::X, Some(_)) => self.case_erase(),
            (Button::Y, Some(k)) if !k.digits => k.upper = !k.upper,
            (Button::Start, Some(_)) => self.case_typed(),
            (Button::Start, None) if c.now == Now::Settings && c.sure.is_none() => self.case_order("ferme", ""),
            _ => {}
        }
    }

    fn case_type(&mut self, ch: char) {
        let Some(k) = self.case.as_mut().and_then(|c| c.keyboard.as_mut()) else { return };
        k.put(ch);
        self.sound("notch");
    }
    fn case_erase(&mut self) {
        let Some(k) = self.case.as_mut().and_then(|c| c.keyboard.as_mut()) else { return };
        k.erase();
        self.sound("notch");
    }
    fn case_typed(&mut self) {
        let Some(k) = self.case.as_ref().and_then(|c| c.keyboard.as_ref()) else { return };
        let (what, text) = (k.what, k.text.clone());
        self.case_order(what, &text);
    }

    fn case_back(&mut self, win: &mut Window) {
        self.sound("back");
        let Some(c) = &mut self.case else { return };
        let typing = c.keyboard.take().is_some();
        if typing || c.sure.take().is_some() {
            self.want = Some(format!("[data-id=\"{}\"]", c.kept));
            // L'app oublie ce qu'elle demandait.
            if typing { self.case_order("clavier", "") }
            return;
        }
        let list = win.find(".sp-r .actif");
        if c.now == Now::Settings && list != NONE && !win.within(win.focused(), win.find(".sp-r")) {
            self.case_land(list, win);
            return;
        }
        let act = if c.now == Now::Settings { "ferme" } else { "retour" };
        self.case_order(act, "");
    }

    /// Le clavier et la question se ferment, une fois ce qu'ils demandaient fait.
    pub fn case_close(&mut self) {
        if let Some(c) = &mut self.case {
            (c.keyboard, c.sure) = (None, None);
            self.want = Some(format!("[data-id=\"{}\"]", c.kept));
        }
    }

    fn case_land(&mut self, n: Id, win: &mut Window) {
        win.set_focus(n, true);
        win.reveal(n, 40.0, 40.0, Some(self.now));
        let id = win.dom.nodes[n].attr("data-id").unwrap_or("").to_string();
        let Some(c) = &mut self.case else { return };
        if c.keyboard.is_some() || c.sure.is_some() { return }
        // Une rubrique qui prend le foyer montre sa page.
        if let Some(r) = id.strip_prefix("r-") && let Some(i) = vue::rubrics(&c.facts).iter().position(|x: &Rubric| x.id == r) && i != c.at {
            c.at = i;
            self.orders.push(Order::Case { act: "rubrique".into(), value: r.into() });
        }
        c.kept = id;
    }

    fn case_walk(&mut self, dx: i32, dy: i32, win: &mut Window) {
        let (root, here) = (self.case_root(win), win.focused());
        let old = win.find_in(".m-fantome", root);
        let l: Vec<Id> = win.all(".t-it", root).into_iter().filter(|n| old == NONE || !win.within(*n, old)).collect();
        if here == NONE || !win.within(here, root) { if let Some(n) = l.first() { self.case_land(*n, win) } return }
        let id = win.dom.nodes[here].attr("data-id").unwrap_or("").to_string();
        // Une valeur se change de gauche à droite, sans quitter sa ligne.
        if dx != 0 && win.dom.nodes[here].attr("data-lr").is_some() {
            self.sound("notch");
            self.case_order(&id, if dx > 0 { "+" } else { "-" });
            return;
        }
        let (list, page) = (win.find_in(".sp-r", root), win.find_in(".sp-d", root));
        let to = if list != NONE && page != NONE {
            let inside = win.within(here, list);
            match (inside, dx) {
                (true, 1) => win.find_in(".t-it", page),
                (true, -1) => NONE,
                (true, _) => next(win, here, &win.all(".t-it", list), 0, dy),
                _ => { let n = next(win, here, &win.all(".t-it", page), dx, dy); if n == NONE && dx < 0 { win.find_in(".actif", list) } else { n } }
            }
        } else {
            next(win, here, &l, dx, dy)
        };
        if to != NONE { self.sound("notch"); self.case_land(to, win) }
    }

    fn case_pick(&mut self, mut n: Id, win: &mut Window) {
        while n != NONE && win.dom.nodes[n].attr("data-id").is_none() { n = win.dom.nodes[n].parent }
        if n == NONE { return }
        let root = self.case_root(win);
        if !win.within(n, root) { return }
        let id = win.dom.nodes[n].attr("data-id").unwrap_or("").to_string();
        self.case_land(n, win);
        let Some(c) = &mut self.case else { return };
        if let Some(k) = &mut c.keyboard {
            if k.press(&id) == super::clavier::Press::Done { self.case_typed() } else { self.sound("notch") }
            return;
        }
        if let Some(k) = c.sure {
            if id == "oui" { self.case_order(k, "oui") } else { self.case_close() }
            return;
        }
        if id.starts_with("r-") {
            let m = win.find_in(".sp-d .t-it", root);
            if m != NONE { self.sound("notch"); self.case_land(m, win) }
            return;
        }
        // Éteindre et redémarrer se confirment ; « Annuler » a le foyer.
        if let Some(k) = ["redem", "arret"].into_iter().find(|k| *k == id) {
            (c.sure, c.since) = (Some(k), self.now);
            self.want = Some(".dia [data-id=non]".into());
            return;
        }
        self.case_order(&id, if win.dom.nodes[n].attr("data-lr").is_some() { "+" } else { "" });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::Touch;
    use crate::appli::World;
    use crate::cristal::Screen;
    use crate::vues::boitier::{Near, Slots, Wifi};
    use crate::vues::{Place as Device, SHEET};

    fn facts() -> Facts {
        Facts { name: "Salon".into(), version: "0.90".into(), other: "0.91".into(), slots: Slots::Ready, updates: true, network: Some("Câble".into()), wifi: vec![Wifi { name: "Maison".into(), bars: 3, locked: true }], near: vec![Near { name: "PC".into(), ..Near::default() }], ssh: Some(false), cec: Some(true), ..Facts::default() }
    }
    fn open() -> (Ui, Window) {
        crate::i18n::force_english(false);
        (Ui::new(Device::Tv, (1920.0, 1080.0), World::default()), Window::new(SHEET, Screen { w: 1920.0, h: 1080.0, k: 1.0, reduced: true }))
    }
    fn go(ui: &mut Ui, win: &mut Window) -> Vec<(String, String)> {
        ui.update(win, ui.now() + 16.0);
        std::mem::take(&mut ui.orders).into_iter().filter_map(|o| if let Order::Case { act, value } = o { Some((act, value)) } else { None }).collect()
    }
    fn press(ui: &mut Ui, win: &mut Window, k: Key) -> Vec<(String, String)> {
        let now = ui.now();
        ui.event(Event::Key { key: k, ctrl: false, shift: false, repeat: false }, win, now);
        go(ui, win)
    }
    fn at(win: &Window) -> String {
        win.dom.nodes.get(win.focused()).and_then(|n| n.attr("data-id")).unwrap_or("").to_string()
    }

    #[test]
    fn le_premier_reglage_se_fait_a_la_croix() {
        let (mut ui, mut win) = open();
        ui.case_step(Step::Controller, facts(), false);
        go(&mut ui, &mut win);
        assert_eq!(press(&mut ui, &mut win, Key::Enter), [("suite".to_string(), String::new())]);
        ui.case_step(Step::Language, facts(), false);
        go(&mut ui, &mut win);
        assert_eq!(at(&win), "l-fr");
        press(&mut ui, &mut win, Key::Down);
        assert_eq!(at(&win), "pays");
        assert_eq!(press(&mut ui, &mut win, Key::Right), [("pays".to_string(), "+".to_string())]);
        assert_eq!(press(&mut ui, &mut win, Key::Escape), [("retour".to_string(), String::new())]);
    }

    /// Huit voisins, vingt réseaux : la liste défile et suit le foyer, « Plus tard » reste à l'écran.
    #[test]
    fn une_longue_liste_defile() {
        let near = (0..8).map(|i| Near { key: format!("n{i}"), name: format!("Voisin {i}"), ..Near::default() }).collect();
        let wifi = (0..20).map(|i| Wifi { name: format!("Réseau {i}"), bars: 3, locked: true }).collect();
        for (step, f, zone, last, out) in [(Step::Computer, Facts { near, ..facts() }, ".lo-or .lo-li", "o-n7", "finir"), (Step::Wifi, Facts { wifi, network: None, ..facts() }, ".lo-wi", "w-19", "encore")] {
            let (mut ui, mut win) = open();
            ui.case_step(step, f, false);
            go(&mut ui, &mut win);
            let inside = |win: &Window, id: &str| {
                let (r, b) = (win.rect(win.find(zone)).unwrap(), win.rect(win.find(&format!("[data-id=\"{id}\"]"))).unwrap());
                b[1] >= r[1] - 1.0 && b[1] + b[3] <= r[1] + r[3] + 1.0
            };
            let shown = |win: &Window| { let b = win.rect(win.find(&format!("[data-id=\"{out}\"]"))).unwrap(); b[1] + b[3] <= 1080.0 };
            assert!(shown(&win) && !inside(&win, last), "{step:?}");
            for _ in 0..24 {
                press(&mut ui, &mut win, Key::Down);
                let end = ui.now() + 600.0;
                ui.update(&mut win, end);
                win.paint(end);
                let id = at(&win);
                if id.starts_with("o-") || id.starts_with("w-") { assert!(inside(&win, &id), "{step:?} : {id}") }
                if id == last { break }
            }
            assert_eq!(at(&win), last);
            assert!(shown(&win));
            let r = win.rect(win.find(zone)).unwrap();
            for (k, dy) in [(Touch::Down, 0.0), (Touch::Move, 60.0), (Touch::Move, 200.0), (Touch::Up, 200.0)] { ui.event(Event::Finger(k, r[0] + 50.0, r[1] + 80.0 + dy), &mut win, ui.now()) }
            assert!(go(&mut ui, &mut win).is_empty());
            let end = ui.now() + 600.0;
            ui.update(&mut win, end);
            win.paint(end);
            assert!(!inside(&win, last), "{step:?} : au doigt");
        }
    }

    #[test]
    fn un_mot_de_passe_se_tape_et_se_refuse() {
        let (mut ui, mut win) = open();
        ui.case_step(Step::Wifi, facts(), false);
        go(&mut ui, &mut win);
        ui.case_keyboard(Keyboard { what: "mdp", secret: true, ..Keyboard::default() });
        go(&mut ui, &mut win);
        assert_eq!(at(&win), "k-a");
        press(&mut ui, &mut win, Key::Enter);
        press(&mut ui, &mut win, Key::Right);
        press(&mut ui, &mut win, Key::Enter);
        ui.case_button(crate::vues::manette::Button::Start);
        assert_eq!(go(&mut ui, &mut win), [("mdp".to_string(), "az".to_string())]);
        ui.case_refused("Refusé".into());
        go(&mut ui, &mut win);
        assert!(win.text().contains("Refusé"));
        // Retour ferme le clavier, pas la page.
        assert_eq!(press(&mut ui, &mut win, Key::Escape), [("clavier".to_string(), String::new())]);
        assert_eq!((at(&win), ui.case_step_now()), ("w-0".to_string(), Some(Step::Wifi)));
    }

    #[test]
    fn les_reglages_changent_de_page_et_redemander_avant_d_eteindre() {
        let (mut ui, mut win) = open();
        ui.case_settings(facts(), Some("maj"));
        go(&mut ui, &mut win);
        assert_eq!(at(&win), "r-maj");
        press(&mut ui, &mut win, Key::Right);
        assert_eq!(at(&win), "majgo");
        assert_eq!(press(&mut ui, &mut win, Key::Enter), [("majgo".to_string(), String::new())]);
        press(&mut ui, &mut win, Key::Escape);
        assert_eq!(at(&win), "r-maj");
        for _ in 0..4 { press(&mut ui, &mut win, Key::Down); }
        assert_eq!(at(&win), "r-eteindre");
        press(&mut ui, &mut win, Key::Right);
        press(&mut ui, &mut win, Key::Down);
        press(&mut ui, &mut win, Key::Down);
        assert!(press(&mut ui, &mut win, Key::Enter).is_empty(), "éteindre se confirme");
        assert_eq!(at(&win), "non");
        press(&mut ui, &mut win, Key::Left);
        assert_eq!(press(&mut ui, &mut win, Key::Enter), [("arret".to_string(), "oui".to_string())]);
    }
}
