//! Les réglages d'une console portable et d'un boîtier, et le clavier à l'écran. À gauche les rubriques, à droite la page :
//! gauche et droite changent une valeur, OK bascule ou agit, Retour revient à la rubrique puis referme.

use super::reglages::{Change, Page, Value};
use super::{Event, Key, Kind, Mode, Order, Ui};
use crate::cristal::{Html, NONE, Window};
use crate::textes::tx;
use crate::vues::accueil::Layer;
use crate::vues::manette::{Button, Pad};
use crate::vues::reglages::{Control, Section};
use crate::vues::reglages_salon::{Halves, Keys, Room, Sheet, appliance, handheld, keyboard, rows_of};

/// De quoi l'on parle.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum About {
    Computer(String),
    /// L'app, sur une console portable.
    App,
    /// Le boîtier KyberNow Link OS.
    Box,
}

#[derive(Clone, Debug)]
pub(super) struct SalonPages {
    pub about: About,
    room: Room,
    since: f64,
    turn: Option<(f64, bool, Html)>,
}

impl SalonPages {
    pub fn focus(&self) -> &String {
        &self.room.focus
    }
}

/// Une question avant d'éteindre ou de redémarrer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sure {
    Restart,
    PowerOff,
}

impl Ui {
    fn salon_sections(&self) -> Vec<Section> {
        match self.salon.as_ref().map(|p| &p.about) {
            Some(About::Computer(id)) => self.sheet(id).map_or(Vec::new(), |s| s.sections.clone()),
            Some(About::App) => handheld(&self.world.handheld),
            Some(About::Box) => self.world.appliance.as_ref().map_or(Vec::new(), appliance),
            None => Vec::new(),
        }
    }
    pub(super) fn open_salon(&mut self, page: Page) -> bool {
        let (about, section) = match page { Page::Computer(m, s) => (About::Computer(m), s), Page::App(s) => (About::App, s) };
        self.show_salon(about, section)
    }
    /// Les réglages du boîtier (KyberNow Link OS). Faux : cet appareil n'en est pas un.
    pub fn open_box(&mut self, section: &str) -> bool {
        self.world.appliance.is_some() && self.show_salon(About::Box, section)
    }
    fn show_salon(&mut self, about: About, section: &str) -> bool {
        let before = self.salon.take();
        let (now, computer) = (self.now, if let About::Computer(m) = &about { Some(m.clone()) } else { None });
        self.salon = Some(SalonPages { about, room: Room::default(), since: now, turn: None });
        let l = self.salon_sections();
        let Some(first) = l.iter().find(|s| s.key == section).or(l.first()).map(|s| s.key) else { self.salon = before; return false };
        if let Some(m) = &computer { let m = m.clone(); self.select(&m) }
        self.close_all();
        self.toast = None;
        self.salon.as_mut().unwrap().room = Room { section: first.into(), focus: format!("r-{first}") };
        self.mode = Mode::Settings;
        self.want = Some(format!("[data-id=\"r-{first}\"]"));
        self.change(Change::Opened { computer });
        true
    }

    fn salon_sheet<T>(&self, l: &[Section], f: impl FnOnce(Sheet) -> T) -> Option<T> {
        let p = self.salon.as_ref()?;
        let a = self.world.appliance.as_ref();
        let m = self.machine();
        let own = &self.world.app;
        let (title, sub, vars): (String, String, Vec<(&str, &str)>) = match &p.about {
            About::Computer(id) => (m.name.clone(), format!("{} · {}", tx("linkos.legend.yourComputer"), m.os), {
                let mut v = vec![("n", m.name.as_str()), ("moi", own.device.as_str()), ("lemoi", own.device_inline.as_str())];
                if let Some(s) = self.sheet(id) { v.extend(s.vars.iter().map(|(k, v)| (*k, v.as_str()))) }
                v
            }),
            About::App => (tx("linkos.handheldSettings.appSettings").into(), format!("KyberNow Link {}", self.world.handheld.version), Vec::new()),
            About::Box => (tx("linkos.boxSettings.boxSettings").into(), a.map_or(String::new(), |a| format!("{} · KyberNow Link OS {}", a.name, a.version)), Vec::new()),
        };
        let screen = self.sheet(&m.id).map_or((0, 0, 0), |s| s.picture.screen);
        let (w, h, hz) = (screen.0.to_string(), screen.1.to_string(), screen.2.to_string());
        let mut vars = vars;
        vars.extend([("l", w.as_str()), ("h", h.as_str()), ("hz", hz.as_str())]);
        let none = Halves::None;
        Some(f(Sheet { title: &title, sub: &sub, sections: l, vars: &vars, room: &p.room, halves: a.map_or(&none, |a| &a.halves), pad: self.pad.unwrap_or(Pad::Deck) }))
    }
    pub(super) fn salon_html(&self) -> Html {
        let l = self.salon_sections();
        let (since, turn) = self.salon.as_ref().map_or((0.0, None), |p| (p.since, p.turn.clone()));
        self.salon_sheet(&l, |s| s.html(since, turn)).unwrap_or_default()
    }

    /// Un élément prend le foyer ; viser une rubrique montre sa page.
    pub(super) fn salon_land(&mut self, id: &str) {
        let now = self.now;
        let Some(p) = &self.salon else { return };
        if p.room.focus == id { return }
        if let Some(s) = id.strip_prefix("r-").filter(|s| *s != p.room.section) {
            let l = self.salon_sections();
            let rank = |k: &str| l.iter().position(|x| x.key == k).unwrap_or(0);
            let back = rank(s) < rank(&p.room.section);
            let old = self.salon_sheet(&l, |x| x.page()).filter(|_| !self.reduced);
            let p = self.salon.as_mut().unwrap();
            p.turn = old.map(|h| (now, back, h));
            p.room.section = s.into();
            self.salon_top = true;
        }
        self.salon.as_mut().unwrap().room.focus = id.into();
    }
    fn salon_go(&mut self, n: usize, win: &mut Window) {
        if n == NONE { return }
        self.sound("notch");
        self.land(n, win);
    }

    /// OK sur un élément. `step` : 1, ou -1 vers la gauche.
    pub(super) fn salon_act(&mut self, id: &str, step: i32, win: &Window) {
        if id.starts_with("r-") {
            self.salon_land(id);
            let n = win.find(".sp-d .t-it");
            // La page vient peut-être de changer : son premier élément prendra le foyer.
            if n != NONE { self.want = Some(".sp-d .t-it".into()) }
            return;
        }
        let l = self.salon_sections();
        let Some(r) = l.iter().flat_map(|s| &s.rows).find(|r| r.key == id) else {
            // Les deux boutons d'une version prête.
            match id { "majtard" => self.close_settings(), _ => self.salon_ask(id, "") }
            return;
        };
        let key = r.key;
        match &r.control {
            Control::Choice { on, .. } => {
                let n = r.words().len() as i32;
                self.sound("notch");
                // Une liste que l'app tient seule (pays, fuseau) : elle avance ou recule.
                if n < 2 { return self.salon_ask(key, if step > 0 { "1" } else { "-1" }) }
                // Un choix impossible se saute.
                let mut to = *on as i32;
                for _ in 0..n { to = (to + step + n) % n; if r.why_not(to as usize).is_none() { break } }
                self.salon_set(key, to as usize);
            }
            Control::Switch(on) => { let v = !on as usize; self.sound("notch"); self.salon_set(key, v) }
            Control::Action { .. } => {
                self.sound("notch");
                match key {
                    "nom" => { let name = self.world.appliance.as_ref().map_or(String::new(), |a| a.name.clone()); self.open_keys(Keys { what: "nom", title: tx("linkos.place.nameOfTheBox").into(), text: name, reveal: true, most: 24, ..Keys::default() }) }
                    "redemarrer" => self.ask_sure(Sure::Restart),
                    "arret" => self.ask_sure(Sure::PowerOff),
                    "vers" => { self.say("pad", tx("linkos.handheldSettings.theConsoleOpensItsOwn").into()); self.salon_ask(key, "") }
                    _ => self.salon_ask(key, ""),
                }
            }
            _ => {}
        }
    }
    fn salon_computer(&self) -> Option<String> {
        match self.salon.as_ref().map(|p| &p.about) { Some(About::Computer(m)) => Some(m.clone()), _ => None }
    }
    fn salon_ask(&mut self, name: &str, value: &str) {
        let computer = self.salon_computer();
        self.change(Change::Act { computer, name: name.into(), value: value.into() });
    }
    fn salon_set(&mut self, key: &str, v: usize) {
        let computer = self.salon_computer();
        if let Some(r) = computer.as_ref().and_then(|c| self.sheet_mut(c)).and_then(|s| s.row_mut(key)) { r.set(v) }
        let on = v == 1;
        let box_ = self.salon.as_ref().is_some_and(|p| p.about == About::Box);
        match (box_, key, &mut self.world.appliance) {
            (false, "interface", _) => self.world.handheld.interface = v,
            (false, "reprise", _) => self.world.handheld.resume = on,
            (true, "usage", Some(a)) => a.usage = v,
            (true, "mode", Some(a)) => a.mode = v,
            (true, "cec", Some(a)) => a.cec = on,
            (true, "voies", Some(a)) => a.voices = v,
            (true, "allumage", Some(a)) => a.chime = on,
            (true, "majauto", Some(a)) => a.automatic = on,
            (true, "ssh", Some(a)) => a.ssh = on,
            _ => {}
        }
        self.change(Change::Set { computer, key: key.into(), value: Value::Number(v) });
    }

    /// Retour : de la page à sa rubrique, puis dehors.
    fn salon_back(&mut self, win: &mut Window) {
        let Some(p) = &self.salon else { return };
        if p.room.focus.starts_with("r-") { self.sound("back"); return self.close_settings() }
        let n = win.find(&format!("[data-id=\"r-{}\"]", p.room.section));
        self.salon_go(n, win);
    }

    pub(super) fn salon_event(&mut self, e: &Event, win: &mut Window) -> bool {
        if self.top().is_some() { return self.layer_event(e, win) }
        match *e {
            Event::Key { key: Key::Escape | Key::Back, .. } => self.salon_back(win),
            Event::Key { key: Key::Enter | Key::Space, repeat: false, .. } => { let id = self.salon.as_ref().unwrap().room.focus.clone(); self.salon_act(&id, 1, win) }
            Event::Key { key: k @ (Key::Left | Key::Right | Key::Up | Key::Down), .. } => {
                let (dx, dy) = match k { Key::Left => (-1, 0), Key::Right => (1, 0), Key::Up => (0, -1), _ => (0, 1) };
                let p = self.salon.as_ref().unwrap();
                let (id, section) = (p.room.focus.clone(), p.room.section.clone());
                let here = win.find(&format!("[data-id=\"{id}\"]"));
                if here == NONE { return true }
                if id.starts_with("r-") {
                    let n = if dx > 0 { win.find(".sp-d .t-it") } else if dy != 0 { win.neighbour(here, &win.all(".sp-r .t-it", 0), 0, dy) } else { NONE };
                    self.salon_go(n, win);
                    return true;
                }
                if dx != 0 && self.salon_sections().iter().flat_map(|s| &s.rows).any(|r| r.key == id && matches!(r.control, Control::Choice { .. })) {
                    self.salon_act(&id, dx, win);
                    return true;
                }
                let mut n = win.neighbour(here, &win.all(".sp-d .t-it", 0), dx, dy);
                if n == NONE && dx < 0 { n = win.find(&format!("[data-id=\"r-{section}\"]")) }
                self.salon_go(n, win);
            }
            Event::Move(x, y) => {
                win.point(Some((x, y)));
                let n = win.hovered();
                if win.dom.nodes.get(n).is_some_and(|n| n.has_class("t-it")) && n != win.focused() { self.land(n, win) }
            }
            Event::Text(_) | Event::Second(..) | Event::KeyUp(_) => {}
            _ => return false,
        }
        true
    }

    /// Une surface est ouverte par-dessus : le clavier à l'écran, une question.
    pub(super) fn layer_event(&mut self, e: &Event, win: &mut Window) -> bool {
        let keys = self.top() == Some(Kind::Keys);
        match e {
            Event::Text(t) if keys => { for c in t.chars().filter(|c| !c.is_control()) { self.key_typed(&c.to_string()) } true }
            Event::Key { key: Key::Back, .. } if keys => { self.key_typed("<"); true }
            Event::Key { key: Key::Escape | Key::Back, .. } => { if let Some(k) = self.top() { self.close(k) } true }
            Event::Key { key: Key::Enter, repeat: false, .. } => { let n = win.focused(); if n != NONE { self.fire(n, win) } true }
            Event::Key { key: k @ (Key::Left | Key::Right | Key::Up | Key::Down), .. } => {
                let (dx, dy) = match k { Key::Left => (-1, 0), Key::Right => (1, 0), Key::Up => (0, -1), _ => (0, 1) };
                self.walk(dx, dy, win);
                true
            }
            Event::Key { .. } | Event::KeyUp(_) => true,
            _ => false,
        }
    }

    pub(super) fn salon_tick(&mut self) {
        let now = self.now;
        if let Some(p) = &mut self.salon && p.turn.as_ref().is_some_and(|t| now - t.0 > 700.0) { p.turn = None }
    }
    /// La page de droite revient en haut quand la rubrique change.
    pub(super) fn salon_follow(&mut self, win: &mut Window) {
        if self.salon.is_some() && std::mem::take(&mut self.salon_top) {
            let n = win.find(".sp-d");
            if n != NONE { win.scroll_to(n, (0.0, 0.0), None); }
        }
    }

    // MARK: Une question

    fn ask_sure(&mut self, s: Sure) {
        self.sure = Some(s);
        self.open(Kind::Sure, "");
        self.focus_layer("sureNon");
    }
    pub(super) fn sure_layer(&self) -> Layer {
        use crate::html;
        use crate::vues::accueil::item_text;
        let k = |k: &str| tx(&format!("linkos.boxSettings.{k}"));
        let (title, text, yes, main) = match self.sure { Some(Sure::Restart) | None => ("restartTheBox", "itComesBackByItself", "restart", "pr"), Some(Sure::PowerOff) => ("powerOffTheBox2", "toSwitchItBackOn", "powerOff", "") };
        Layer { class: "dia".into(), veil: true, body: html!("<h2>{}</h2><p>{}</p><div class=\"sf-bts\">{}{}</div>", k(title), k(text), item_text("sureOui", k(yes), main, &self.layer_focus), item_text("sureNon", k("cancel"), "", &self.layer_focus)) }
    }
    pub(super) fn sure_act(&mut self, id: &str) {
        let s = self.sure;
        self.close(Kind::Sure);
        if id == "sureOui" { self.salon_ask(if s == Some(Sure::PowerOff) { "arret" } else { "redemarrer" }, "") }
    }

    // MARK: Le clavier à l'écran

    /// Ouvre le clavier. À la fin, l'app reçoit [`Order::Keys`], sauf pour une recherche, qui s'ouvre d'elle-même.
    pub fn open_keys(&mut self, k: Keys) {
        let first = if k.digits { "k-1".to_string() } else { format!("k-{}", rows_of(&k)[0].chars().next().unwrap_or('a')) };
        self.keys = Some(k);
        self.open(Kind::Keys, "");
        self.focus_layer(&first);
    }
    /// Chercher un titre, sur une console qui n'a pas de clavier.
    pub fn type_search(&mut self) {
        let query = self.query.clone();
        self.open_keys(Keys { what: "recherche", title: tx("link.titles.chercher").into(), text: query, reveal: true, most: 80, ..Keys::default() });
    }
    /// Ce qui a été tapé ne convient pas : le clavier reste, l'erreur se lit.
    pub fn keys_failed(&mut self, error: String) {
        if let Some(k) = &mut self.keys { k.error = Some(error); self.sound("snag") }
    }
    pub(super) fn keys_layer(&self) -> Layer {
        let k = self.keys.clone().unwrap_or_default();
        keyboard(&Keys { focus: self.layer_focus.clone(), ..k }, self.pad.unwrap_or(Pad::Xbox))
    }
    fn key_typed(&mut self, c: &str) {
        let Some(k) = &mut self.keys else { return };
        k.error = None;
        if c == "<" { k.text.pop(); } else {
            if k.digits && !c.chars().all(|c| c.is_ascii_digit()) { return }
            if k.most > 0 && k.text.chars().filter(|c| !c.is_whitespace()).count() >= k.most { return }
            k.text.push_str(c);
        }
        self.sound("notch");
    }
    fn keys_done(&mut self) {
        let Some(k) = self.keys.clone() else { return };
        self.close(Kind::Keys);
        if k.what == "recherche" {
            self.open_all();
            self.query = k.text;
            return;
        }
        if k.what == "nom" && !k.text.trim().is_empty() && let Some(a) = &mut self.world.appliance { a.name = k.text.trim().into() }
        self.orders.push(Order::Keys { what: k.what, text: k.text });
    }
    pub(super) fn keys_act(&mut self, id: &str) {
        let Some(k) = &mut self.keys else { return };
        match id {
            "k_eff" => self.key_typed("<"),
            "k_esp" => self.key_typed(" "),
            "k_maj" => k.upper = !k.upper,
            "k_num" => k.numbers = !k.numbers,
            "k_voir" => k.reveal = !k.reveal,
            "k_ok" => self.keys_done(),
            id => if let Some(c) = id.strip_prefix("k-") {
                // Une majuscule ne vaut que pour une lettre.
                let c: String = if std::mem::take(&mut k.upper) { c.to_uppercase() } else { c.into() };
                self.key_typed(&c);
            }
        }
    }

    /// Un bouton de la manette que les flèches, OK et Retour ne disent pas.
    pub fn pad_button(&mut self, b: Button, win: &mut Window) {
        if self.top() == Some(Kind::Keys) {
            match b { Button::X => self.key_typed("<"), Button::Y => if let Some(k) = &mut self.keys && !k.digits { k.upper = !k.upper }, Button::Start => self.keys_done(), _ => {} }
            return;
        }
        if self.mode == Mode::Settings {
            if b == Button::Start && self.salon.is_some() { self.close_settings() }
            return;
        }
        if self.top().is_some() { return }
        let v = match b { Button::A => "A", Button::B => return, Button::X => "X", Button::Y => "Y", Button::Sides => "R1", Button::Start => "start", Button::Select => "select", Button::Guide => "guide" };
        self.act("lg", v, win, NONE);
    }
}
