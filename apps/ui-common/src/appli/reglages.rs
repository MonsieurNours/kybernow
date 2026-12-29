//! Les réglages à l'écran, sur un ordinateur : la page ouverte, la recherche, les menus, les curseurs, les questions, le test
//! du profil Auto. Ce qui est choisi se voit tout de suite et part à l'app ([`Change`]) ; elle répond en mettant à jour
//! [`World::sheets`] et [`World::app`].

use super::{Event, Key, Mode, Order, Ui, bloc};
use crate::comparaison::{self, Look, Upscale};
use crate::cristal::{Html, Id, NONE, Window};
use crate::vues::accueil::Computer;
use crate::vues::reglages::{AppSettings, ComputerSettings, Control, Menu, Row, Shown, Test, Update, View};
use crate::vues::{Place as Device, first_cut, held_cut, mbps_at, slot_of};
use kybernow_rules::block::Place;
use kybernow_rules::motion::Curve;

/// Une valeur choisie.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// Le rang d'un choix, 0 ou 1, un débit en Mbit/s, un pourcentage.
    Number(usize),
    Text(String),
    /// Une définition sur mesure.
    Size(u32, u32),
    /// Celle du profil, ou celle de l'app.
    Auto,
    /// Celle d'un appareil : ce qui s'ouvre au début de sa session.
    For { device: usize, value: usize, other: Option<String> },
}

/// Ce que les réglages demandent à l'app. `computer` : l'ordinateur ; `None` : l'app elle-même.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// Cette page s'ouvre : c'est le moment de demander à la Station ce qu'elle sait.
    Opened { computer: Option<String> },
    Closed,
    /// Un réglage change. Les clés sont celles de [`Row`], et `taille` (définition sur mesure), `nom`, `teinte`.
    Set { computer: Option<String>, key: String, value: Value },
    /// Une action : `partager`, `reveille`, `essai`, `tester`, `applique`…
    Act { computer: Option<String>, name: String, value: String },
}

/// Ce que l'on ouvre.
#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    /// « Votre ordinateur », et sa rubrique.
    Computer(String, &'static str),
    /// « Réglages de l'app ».
    App(&'static str),
}

impl Page {
    fn from(app: bool, machine: String, section: &'static str) -> Page {
        if app { Page::App(section) } else { Page::Computer(machine, section) }
    }
}

/// Les pages de réglages d'un ordinateur.
#[derive(Clone, Debug, Default)]
pub(super) struct Pages {
    pub machine: String,
    pub on: Shown,
    /// La page vient de changer : quand, en revenant ou non, et celle qui s'efface.
    turn: Option<(f64, bool, Html)>,
    /// Ce que le doigt tient : un curseur, une coupe.
    held: Option<Held>,
    /// Où la page doit défiler dès qu'elle est dessinée.
    scroll: Option<Scroll>,
    saved_at: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
    Slider(&'static str),
    Cut(usize),
}

#[derive(Clone, Debug, PartialEq)]
enum Scroll {
    Top,
    /// Cette ligne, à tant de points du haut.
    Row(String, f32),
}

const SAVED: f64 = 1500.0;
/// La flèche qui a servi à ouvrir garde sa place : un menu naît au-dessous de sa commande, ou au-dessus.
const MENU_ROW: f32 = 44.0;
/// Le bloc du test, dans sa boîte.
const TEST_BLOCK: Place = Place { x: 190.0, y: 250.0, side: 236.0 };
const TEST_BOX: (f32, f32) = (940.0, 560.0);
const TEST_PANE: f32 = 390.0;
/// Le trait avance d'un cinquième par étape, puis le cristal s'entrouvre sur ce qui est proposé.
const TEST_STEP: f64 = 620.0;
const TEST_OPEN: f64 = 0.4;

impl Ui {
    /// Ouvre une page de réglages. Faux : l'app n'a rien dit de cet ordinateur.
    pub fn open_settings(&mut self, page: Page) -> bool {
        let (machine, app, section) = match page {
            Page::Computer(m, s) => (m, false, s),
            Page::App(s) => (String::new(), true, s),
        };
        if self.place == Device::Deck { return self.open_salon(Page::from(app, machine, section)) }
        if self.place == Device::Tv { return self.open_tele(Page::from(app, machine, section)) }
        if !app && !self.world.sheets.iter().any(|s| s.0 == machine) || app && self.world.app.sections.is_empty() { return false }
        if !app { self.select(&machine) }
        self.close_all();
        self.toast = None;
        let first = if app { &self.world.app.sections } else { &self.sheet(&machine).unwrap().sections };
        let section = if section.is_empty() || section != "fiche" && !first.iter().any(|s| s.key == section) { first.first().map_or("", |s| s.key) } else { section };
        let view = !app && self.sheet(&machine).is_some_and(|s| s.picture.profile == 1);
        self.pages = Some(Pages {
            machine: machine.clone(),
            on: Shown { app, section: section.into(), view: view as usize, cut: [first_cut(346.0, 226.0), first_cut(540.0, 158.0)], ..Shown::default() },
            turn: (!self.reduced).then(|| (self.now, false, Html::default())),
            ..Pages::default()
        });
        self.mode = Mode::Settings;
        self.ghost = None;
        self.change(Change::Opened { computer: (!app).then_some(machine) });
        true
    }

    /// La page ouverte : l'ordinateur (`None` : l'app) et sa rubrique.
    pub fn settings_page(&self) -> Option<(Option<&str>, &str)> {
        self.pages.as_ref().filter(|_| self.mode == Mode::Settings).map(|p| ((!p.on.app).then_some(p.machine.as_str()), p.on.section.as_str()))
    }

    pub fn close_settings(&mut self) {
        if let Some(p) = self.salon.take() {
            self.change(Change::Closed);
            (self.mode, self.entered) = (Mode::Home, Some(self.now));
            self.settle();
            self.focus = if matches!(p.about, super::reglages_salon::About::Computer(_)) { "computer" } else { "settings" }.into();
            self.want = Some(format!("[data-id={}]", self.focus));
            return;
        }
        if self.pads.take().is_some() && self.tele.is_none() && self.pages.is_none() {
            (self.mode, self.entered) = (Mode::Home, Some(self.now));
            self.settle();
            self.want = Some(self.main().into());
            return;
        }
        if let Some(p) = self.tele.take() {
            self.change(Change::Closed);
            (self.mode, self.entered) = (Mode::Home, Some(self.now));
            self.settle();
            self.focus = if p.on.app { "settings" } else { "computer" }.into();
            self.want = Some(format!("[data-id={}]", self.focus));
            return;
        }
        let Some(p) = self.pages.take() else { return };
        self.change(Change::Closed);
        self.block.set_fixed(false);
        self.block.set_pictures(false);
        self.end_test();
        self.block.set_behind(1.0, 0.0);
        self.block.set_place(bloc::home(self.place, self.size, self.wide()));
        self.mode = Mode::Home;
        self.entered = Some(self.now);
        self.settle();
        self.want = Some(if p.on.app { "[data-a=menu]" } else { "[data-a=reglages]" }.into());
    }

    pub fn sheet(&self, id: &str) -> Option<&ComputerSettings> {
        self.world.sheets.iter().find(|s| s.0 == id).map(|s| &s.1)
    }
    pub fn sheet_mut(&mut self, id: &str) -> Option<&mut ComputerSettings> {
        self.world.sheets.iter_mut().find(|s| s.0 == id).map(|s| &mut s.1)
    }

    pub(super) fn change(&mut self, c: Change) {
        self.orders.push(Order::Settings(c));
    }
    fn computer(&self) -> Option<String> {
        self.pages.as_ref().filter(|p| !p.on.app).map(|p| p.machine.clone())
    }
    fn ask(&mut self, name: &str, value: &str) {
        let computer = self.computer();
        self.change(Change::Act { computer, name: name.into(), value: value.into() });
    }
    fn put(&mut self, key: &str, value: Value) {
        let computer = self.computer();
        self.change(Change::Set { computer, key: key.into(), value });
        self.saved();
    }
    /// « Enregistré », le temps de le lire.
    fn saved(&mut self) {
        self.sound("notch");
        let now = self.now;
        if let Some(p) = &mut self.pages { (p.on.saved, p.saved_at) = (Some(true), now) }
    }

    fn row_mut(&mut self, key: &str) -> Option<&mut Row> {
        let p = self.pages.as_ref()?;
        let sections = if p.on.app { &mut self.world.app.sections } else { let id = p.machine.clone(); &mut self.world.sheets.iter_mut().find(|s| s.0 == id)?.1.sections };
        sections.iter_mut().flat_map(|s| &mut s.rows).find(|r| r.key == key)
    }
    /// L'ordinateur dont on règle quelque chose.
    fn mine(&mut self) -> Option<&mut ComputerSettings> {
        let id = self.pages.as_ref()?.machine.clone();
        self.sheet_mut(&id)
    }

    pub(super) fn pages_view<T>(&self, f: impl FnOnce(View) -> T) -> Option<T> {
        let p = self.pages.as_ref()?;
        let (none, m) = (ComputerSettings::default(), self.world.machines.iter().find(|m| m.id == p.machine));
        let who = m.map_or_else(Computer::default, |m| Computer { id: m.id.clone(), name: m.name.clone(), os: m.os.clone(), tint: m.tint, state: m.state.clone(), ..Computer::default() });
        Some(f(View { who: &who, set: self.sheet(&p.machine).unwrap_or(&none), own: &self.world.app, on: &p.on }))
    }

    pub(super) fn pages_html(&self) -> Html {
        let turn = self.pages.as_ref().and_then(|p| p.turn.clone());
        self.pages_view(|v| v.html(turn)).unwrap_or_default()
    }

    // MARK: Aller d'une page à l'autre

    fn turn_to(&mut self, section: &str) {
        let Some(p) = &self.pages else { return };
        if p.on.section == section { return }
        let list: &[_] = if p.on.app { &self.world.app.sections } else { self.sheet(&p.machine).map_or(&[], |s| &s.sections) };
        let rank = |k: &str| list.iter().position(|s| s.key == k).map_or(-1, |i| i as i32);
        let back = rank(section) < rank(&p.on.section);
        self.turn(back);
        let p = self.pages.as_mut().unwrap();
        p.on.section = section.into();
        (p.on.confirm, p.on.aimed, p.on.source, p.on.every_title, p.on.typing) = (None, None, None, false, None);
        self.sound("notch");
    }
    /// L'ancienne page s'efface, la neuve entre.
    fn turn(&mut self, back: bool) {
        let old = self.pages_view(|v| v.leaving());
        let (now, still) = (self.now, self.reduced);
        let Some(p) = &mut self.pages else { return };
        p.turn = old.filter(|_| !still).map(|h| (now, back, h));
        (p.on.menu, p.on.badge) = (None, None);
        p.scroll = Some(Scroll::Top);
    }

    fn open_menu(&mut self, of: &str, words: Vec<String>, on: Option<usize>, button: Id, win: &Window) {
        let now = self.now;
        let Some(p) = &mut self.pages else { return };
        if p.on.menu.as_ref().is_some_and(|m| m.of == of && !m.closing) { p.on.menu.as_mut().unwrap().closing = true; p.on.menu.as_mut().unwrap().since = now; return }
        let (Some(b), Some(f)) = (win.rect(button), win.rect(win.find(".rg-feuille"))) else { return };
        let page = win.rect(win.find(".rg-page")).unwrap_or([0.0, 0.0, 1e4, 1e4]);
        let h = words.len() as f32 * MENU_ROW + 10.0;
        let below = b[1] + b[3] + 6.0;
        let above = below + h + 6.0 > page[1] + page[3] && b[1] - h - 12.0 > page[1];
        let y = if above { b[1] - 6.0 - h } else { below };
        let x = b[0] - f[0];
        p.on.menu = Some(Menu { of: of.into(), words, on, at: [x, y - f[1], b[2]], since: now, closing: false });
        self.want = Some(".rg-menu [aria-checked=true],.rg-menu button".into());
    }
    fn close_menu(&mut self) {
        let now = self.now;
        let Some(m) = self.pages.as_mut().and_then(|p| p.on.menu.as_mut()).filter(|m| !m.closing) else { return };
        (m.closing, m.since) = (true, now);
        self.want = Some(match m.of.split_once('|') { Some((a, v)) => format!("[data-a={a}][data-v=\"{v}\"]"), None => format!("[data-a={}]", m.of) });
    }
    fn close_badge(&mut self) {
        let now = self.now;
        if let Some(b) = self.pages.as_mut().and_then(|p| p.on.badge.as_mut()).filter(|b| !b.1) { *b = (now, true) }
    }

    // MARK: Le test du profil Auto

    fn start_test(&mut self) {
        let now = self.now;
        let Some(p) = &mut self.pages else { return };
        let since = p.on.test.as_ref().filter(|t| !t.closing).map_or(now, |t| t.since);
        p.on.test = Some(Test { since, ..Test::default() });
        self.want = Some(".rg-test .bt".into());
        self.block.set_fixed(true);
        self.block.set_pictures(true);
        self.block.set_behind(0.0, 0.0);
        if let Some(s) = self.mine().and_then(|s| s.picture.sample.clone()) { self.backdrop = Some(s) }
        self.block.set_life(1.0, 0.0);
        self.block.lean_to(0.0, 0.0, true);
        self.block.pose(0.0, 0.0);
        self.place_test();
        self.block.beam(0.2, TEST_STEP);
        self.ask("tester", "");
    }
    /// Le bloc reprend tout l'écran.
    fn end_test(&mut self) {
        self.block.set_surface(self.size.0 as f64, self.size.1 as f64, self.scale);
        self.block.pose(0.0, 0.0);
    }
    /// Où dessiner le bloc quand il n'a pas tout l'écran, en points : dans la boîte du test. L'interface y est percée.
    pub fn block_area(&self) -> Option<[f32; 4]> {
        self.pages.as_ref().filter(|p| self.mode == Mode::Settings && p.on.test.is_some())?;
        Some([(self.size.0 - TEST_BOX.0) / 2.0, (self.size.1 - TEST_BOX.1) / 2.0, TEST_PANE, TEST_BOX.1])
    }
    fn place_test(&mut self) {
        self.block.set_surface(TEST_PANE as f64, TEST_BOX.1 as f64, self.scale);
        self.block.set_place(TEST_BLOCK);
    }
    /// L'étape `at` est en cours ; ce que la précédente a mesuré.
    pub fn test_step(&mut self, at: usize, measured: Vec<String>) {
        if let Some(t) = self.tele.as_mut().and_then(|p| p.on.test.as_mut()) { *t = at.min(4); return }
        let Some(t) = self.pages.as_mut().and_then(|p| p.on.test.as_mut()).filter(|t| !t.closing) else { return };
        if t.at != at { self.block.beam((at + 1).min(5) as f64 / 5.0, TEST_STEP) }
        (t.at, t.measured) = (at.min(4), measured);
    }
    /// Le test est fini : ce qu'il propose, le réglage, la valeur, pourquoi. Rien ne change avant « Appliquer ».
    pub fn test_offer(&mut self, offer: Vec<(String, String, String)>) {
        let now = self.now;
        let Some(t) = self.pages.as_mut().and_then(|p| p.on.test.as_mut()).filter(|t| !t.closing) else { return };
        (t.at, t.offer, t.turned) = (5, offer, Some(now));
        self.sound("lamp");
        self.want = Some(".rg-test .bt.pr".into());
    }
    /// Il n'a pas pu finir, ou l'on annule.
    pub fn close_test(&mut self) {
        let now = self.now;
        let Some(t) = self.pages.as_mut().and_then(|p| p.on.test.as_mut()).filter(|t| !t.closing) else { return };
        (t.closing, t.since) = (true, now);
        self.want = Some("[data-a=tester]".into());
    }
    pub fn testing(&self) -> bool {
        self.pages.as_ref().and_then(|p| p.on.test.as_ref()).is_some_and(|t| !t.closing)
    }

    // MARK: Ce qui est choisi

    pub(super) fn pages_act(&mut self, name: &str, value: &str, win: &Window, on: Id) {
        if win.dom.nodes.get(on).is_some_and(|n| n.attr("aria-disabled") == Some("true")) { return }
        let Some(p) = &mut self.pages else { return };
        let two = value.split_once('|');
        match name {
            "retour" => self.close_settings(),
            "cherche" | "champ" | "curseur" | "coupe" => {}
            "effacer" => { p.on.query.clear(); self.want = Some(".rg-q input".into()) }
            "rub" => { let v = value.to_string(); self.turn_to(&v) }
            "aller" => if let Some((s, r)) = two {
                p.on.query.clear();
                self.turn_to(s);
                let now = self.now;
                let p = self.pages.as_mut().unwrap();
                (p.on.aimed, p.scroll) = (Some((r.into(), now)), Some(Scroll::Row(r.into(), 260.0)));
                self.want = Some(format!("[data-l=\"{r}\"] button:not([tabindex=\"-1\"]),[data-l=\"{r}\"] input"));
            },
            "badge" => match p.on.badge { Some((_, false)) => self.close_badge(), _ => p.on.badge = Some((self.now, false)) },
            "bascule" => {
                let key = value.to_string();
                if matches!(key.as_str(), "fermer" | "saufbureau") {
                    let d = p.on.device;
                    let Some(l) = self.mine().and_then(|s| s.launches.get_mut(d)) else { return };
                    let f = if key == "fermer" { &mut l.close } else { &mut l.not_desktop };
                    *f = !*f;
                    let v = *f as usize;
                    self.put(&key, Value::For { device: d, value: v, other: None });
                    return;
                }
                let Some(r) = self.row_mut(&key) else { return };
                let v = 1 - r.at().min(1);
                r.set(v);
                self.put(&key, Value::Number(v));
            }
            "val" => if let Some((key, Ok(i))) = two.map(|(k, i)| (k.to_string(), i.parse::<usize>())) { self.choose(&key, i) },
            "format" => { let i = ["auto", "hevc", "h264", "av1", "pyrowave"].iter().position(|k| *k == value).unwrap_or(0); self.choose("codec", i) }
            "profil" => {
                let i: usize = value.parse().unwrap_or(0);
                if self.mine().is_some_and(|s| s.picture.profiles[i.min(3)].is_none()) { self.start_test(); return }
                self.pages.as_mut().unwrap().on.view = (i == 1) as usize;
                if let Some(s) = self.mine() { (s.picture.profile, s.picture.changed) = (i, 0) }
                let id = self.pages.as_ref().unwrap().machine.clone();
                if let Some(m) = self.world.machines.iter_mut().find(|m| m.id == id) { m.profile = Some(i) }
                self.put("profil", Value::Number(i));
            }
            "revenir" => self.put("profil", Value::Auto),
            "debitauto" => self.put("debit", Value::Auto),
            "sur" => if let Some((w, h)) = value.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))) { self.resize_to(w, h) },
            "tester" => self.start_test(),
            "annuletest" => { self.close_test(); self.ask("annuletest", "") }
            "applique" => { self.close_test(); self.pages.as_mut().unwrap().scroll = Some(Scroll::Top); self.ask("applique", ""); self.saved() }
            "dev" => { p.on.device = value.parse().unwrap_or(0); self.sound("notch") }
            "filtre" => { p.on.source = (!value.is_empty()).then(|| value.to_string()); p.on.every_title = false; self.sound("notch") }
            "tout" => p.on.every_title = !p.on.every_title,
            "favori" | "montrer" => {
                let show = name == "montrer";
                if let Some(t) = self.mine().and_then(|s| s.found.iter_mut().find(|t| t.title.id == value)) {
                    // Un favori se montre ; caché, un titre n'est plus un favori.
                    if show { t.shown = !t.shown; t.title.favourite &= t.shown } else { t.title.favourite = !t.title.favourite; t.shown |= t.title.favourite }
                }
                self.ask(name, value);
                self.saved();
            }
            "role" => {
                let i: usize = value.parse().unwrap_or(0);
                let role = self.mine().and_then(|s| s.sharing.as_ref()).and_then(|s| s.guests.get(i)).map(|g| g.role);
                self.open_menu(&format!("role|{i}"), crate::textes::list("settings.guests.roles").into_iter().map(String::from).collect(), role, on, win);
            }
            "autre" => {
                let d = p.on.device;
                let Some(s) = self.mine() else { return };
                let l: Vec<String> = s.found.iter().take(7).map(|t| t.title.name.clone()).collect();
                let at = s.launches.get(d).filter(|x| x.app == 3).and_then(|x| l.iter().position(|n| Some(n) == x.other.as_ref()));
                self.open_menu("autre", l, at, on, win);
            }
            "ajapp" => { let l = self.mine().map_or(Vec::new(), |s| s.loan.more.clone()); self.open_menu("ajapp", l, None, on, win) }
            "pris" => self.taken_from_menu(value.parse().unwrap_or(0)),
            "conf" => p.on.confirm = (!value.is_empty()).then(|| value.to_string()),
            "retire" | "sortir" | "efface" => { p.on.confirm = None; self.ask(name, value); if name == "efface" { self.sound("snag") } }
            "teinte" => self.put("teinte", Value::Text(value.into())),
            "relais" => {
                p.on.relay_open = !p.on.relay_open;
                self.want = p.on.relay_open.then(|| "[data-ch=relais]".into());
                self.world.app.relay = Default::default();
            }
            "relaisok" => { let t = p.on.relay_text.trim().to_string(); self.ask("relaisok", &t) }
            "fait" => match two {
                Some(("titrespret", _)) => self.turn_to("pret"),
                Some(("testpad", _)) => p.on.pad_open = !p.on.pad_open,
                Some((key, i)) => {
                    let (key, i) = (key.to_string(), i.parse::<usize>().unwrap_or(0));
                    // Un bouton qui travaille n'en lance pas un second.
                    if self.pages_view(|v| v.find(&key).is_some_and(|r| matches!(r.control, Control::Action { busy: Some(_), .. }))).unwrap_or(false) { return }
                    if key == "version" && self.mine().is_some_and(|s| matches!(s.update, Update::Checking | Update::Running)) { return }
                    self.sound("notch");
                    self.ask(&key, &i.to_string());
                }
                None => self.ask(value, ""),
            },
            // Tout le reste ne regarde que l'app : partager, prêter, réveiller, Admin, un compte…
            _ => self.ask(name, value),
        }
    }

    fn choose(&mut self, key: &str, i: usize) {
        let Some(p) = &mut self.pages else { return };
        match key {
            "vue" => { p.on.view = i; self.sound("notch"); return }
            "lance" => {
                let d = p.on.device;
                if let Some(l) = self.mine().and_then(|s| s.launches.get_mut(d)) { l.app = i }
                self.put("ouvrir", Value::For { device: d, value: i, other: None });
                return;
            }
            _ => {}
        }
        let Some(r) = self.row_mut(key) else { self.ask(key, &i.to_string()); return };
        if r.why_not(i).is_some() || r.at() == i && matches!(key, "menu" | "langue" | "apparence") { return }
        r.set(i);
        if key == "couleurs" { self.pages.as_mut().unwrap().on.view = (i == 1) as usize }
        self.put(key, Value::Number(i));
    }

    fn taken_from_menu(&mut self, i: usize) {
        let Some(m) = self.pages.as_ref().and_then(|p| p.on.menu.clone()) else { return };
        let d = self.pages.as_ref().unwrap().on.device;
        self.close_menu();
        let word = m.words.get(i).cloned().unwrap_or_default();
        match m.of.split_once('|') {
            Some((_, who)) => {
                if let Some(g) = self.mine().and_then(|s| s.sharing.as_mut()).and_then(|s| s.guests.get_mut(who.parse().unwrap_or(0))) { g.role = i }
                self.ask("role", &format!("{who}|{i}"));
            }
            None if m.of == "autre" => {
                if let Some(l) = self.mine().and_then(|s| s.launches.get_mut(d)) { (l.app, l.other) = (3, Some(word.clone())) }
                self.put("ouvrir", Value::For { device: d, value: 3, other: Some(word) });
                return;
            }
            None => self.ask("ajapp", &word),
        }
        self.saved();
    }

    fn resize_to(&mut self, w: u32, h: u32) {
        // Des nombres pairs, dans ce qu'un encodeur accepte.
        let (w, h) = (w.clamp(640, 7680) & !1, h.clamp(360, 4320) & !1);
        if let Some(s) = self.mine() { s.picture.custom = (w, h) }
        self.put("taille", Value::Size(w, h));
    }

    // MARK: Curseurs, coupe, texte

    /// Pose un curseur à cette place (0 à 1000 pour le débit, 0 à 100 pour la netteté). `done` : lâché.
    pub fn slide(&mut self, key: &str, slot: u32, done: bool) {
        let Some(r) = self.row_mut(key) else { return };
        let Control::Slider { max, .. } = r.control else { return };
        let v = if key == "debit" { mbps_at(slot, max) } else { (slot.min(100) + 2) / 5 * 5 };
        let moved = r.at() as u32 != v;
        r.set(v as usize);
        if key == "debit" && let Some(s) = self.mine() {
            s.picture.now.mbps = v;
            s.picture.mbps_by_hand = v != s.picture.now.auto_mbps;
        }
        if moved { let computer = self.computer(); self.change(Change::Set { computer, key: key.into(), value: Value::Number(v as usize) }) }
        if done { self.saved() }
    }

    /// Le pointeur tient quelque chose, ou vient de le prendre.
    fn drag(&mut self, x: f32, y: f32, win: &Window, done: bool) {
        let Some(h) = self.pages.as_ref().and_then(|p| p.held) else { return };
        let k = win.screen().k;
        let (x, y) = (x / k, y / k);
        match h {
            Held::Slider(key) => {
                let Some(r) = win.rect(win.find(&format!("[data-a=curseur][data-v={key}]"))) else { return };
                // La poignée fait 22 points : son milieu va d'un bord à l'autre.
                let part = ((x - r[0] - 11.0) / (r[2] - 22.0)).clamp(0.0, 1.0);
                self.slide(key, (part * if key == "debit" { 1000.0 } else { 100.0 }).round() as u32, done);
            }
            Held::Cut(i) => {
                let Some(r) = win.rect(win.find(&format!(".vitre[data-v=\"{i}\"]"))) else { return };
                self.pages.as_mut().unwrap().on.cut[i] = held_cut(x - r[0] + y - r[1], r[2], r[3]);
            }
        }
        if done { self.pages.as_mut().unwrap().held = None }
    }

    /// Vrai : le geste est traité ici.
    pub(super) fn pages_event(&mut self, e: &Event, win: &mut Window) -> bool {
        match *e {
            Event::Down(x, y) => {
                self.keyboard = false;
                win.point(Some((x, y)));
                let n = win.hovered();
                let inside = |q: &str| { let mut m = n; while m != NONE { if win.find_in(q, m) == m { return true } m = win.dom.nodes[m].parent } false };
                if !inside(".rg-menu") && !win.act(n).is_some_and(|a| matches!(a.0.as_str(), "role" | "autre" | "ajapp")) { self.close_menu() }
                if !inside(".o-conf") { self.close_badge() }
                let held = win.act(n).and_then(|(a, v)| match (a.as_str(), v.as_str()) {
                    ("curseur", "debit") => Some(Held::Slider("debit")),
                    ("curseur", _) => Some(Held::Slider("nettete")),
                    ("coupe", v) => Some(Held::Cut((v == "1") as usize)),
                    _ => None,
                });
                if held.is_some() { self.pages.as_mut().unwrap().held = held; win.set_focus(n, false); self.drag(x, y, win, false); return true }
                false
            }
            Event::Move(x, y) if self.pages.as_ref().is_some_and(|p| p.held.is_some()) => { self.drag(x, y, win, false); true }
            Event::Up(x, y) if self.pages.as_ref().is_some_and(|p| p.held.is_some()) => { self.drag(x, y, win, true); true }
            Event::Text(ref t) => { let t: String = t.chars().filter(|c| !c.is_control()).collect(); self.write(win, |s| s.push_str(&t)); true }
            Event::Key { key, ctrl, repeat, .. } => { self.keyboard = true; self.pages_key(key, ctrl, repeat, win) }
            _ => false,
        }
    }

    /// Change le texte du champ choisi ; sans champ, la recherche.
    fn write(&mut self, win: &mut Window, change: impl FnOnce(&mut String)) {
        let n = win.focused();
        let field = win.dom.nodes.get(n).and_then(|n| n.attr("data-ch")).unwrap_or("").to_string();
        let now = win.dom.nodes.get(n).and_then(|n| n.attr("data-valeur")).unwrap_or("").to_string();
        let Some(p) = &mut self.pages else { return };
        match field.as_str() {
            "q" => { change(&mut p.on.query); let l = p.on.query.chars().take(80).collect(); p.on.query = l }
            "relais" => { change(&mut p.on.relay_text); self.world.app.relay = Default::default() }
            "nom" | "largeur" | "hauteur" => {
                let k = match field.as_str() { "nom" => "nom", "largeur" => "largeur", _ => "hauteur" };
                let mut t = now;
                change(&mut t);
                if k == "nom" { t = t.chars().take(40).collect() } else { t.retain(|c| c.is_ascii_digit()); t.truncate(4) }
                p.on.typing = Some((k, t));
            }
            _ => {}
        }
    }

    /// Ce qui s'écrivait est fini : Entrée, ou le foyer s'en va.
    pub(super) fn pages_written(&mut self) {
        let Some((k, t)) = self.pages.as_mut().and_then(|p| p.on.typing.take()) else { return };
        if k == "nom" {
            if t.trim().is_empty() { return }
            let id = self.pages.as_ref().unwrap().machine.clone();
            if let Some(m) = self.world.machines.iter_mut().find(|m| m.id == id) { m.name = t.trim().into() }
            self.put("nom", Value::Text(t.trim().into()));
            return;
        }
        let Some((w, h)) = self.mine().map(|s| s.picture.custom) else { return };
        let v = t.parse().unwrap_or(0);
        if k == "largeur" { self.resize_to(v, h) } else { self.resize_to(w, v) }
    }

    fn pages_key(&mut self, k: Key, ctrl: bool, repeat: bool, win: &mut Window) -> bool {
        let here = win.focused();
        let attr = |a: &str| win.dom.nodes.get(here).and_then(|n| n.attr(a)).unwrap_or("").to_string();
        let (act, field) = (attr("data-a"), attr("data-ch"));
        let now = self.now;
        if ctrl {
            // Ctrl+F : la recherche des réglages.
            if k == Key::Char('f') { self.want = Some(".rg-q input".into()) }
            return true;
        }
        let testing = self.testing();
        let Some(p) = &mut self.pages else { return false };
        let menu = p.on.menu.as_ref().is_some_and(|m| !m.closing);
        match k {
            Key::Escape => {
                if testing { self.close_test(); self.ask("annuletest", "") }
                else if menu { self.close_menu() }
                else if !p.on.query.is_empty() { p.on.query.clear(); self.want = Some(".rg-q input".into()) }
                else if p.on.badge.is_some_and(|b| !b.1) { self.close_badge(); self.want = Some("[data-a=badge]".into()) }
                else { self.close_settings() }
                true
            }
            Key::Tab if menu => { self.close_menu(); true }
            Key::Tab => { self.pages_written(); false }
            Key::Back if !field.is_empty() => { self.write(win, |s| { s.pop(); }); true }
            Key::Enter if field == "q" => { let n = win.find(".rg-trouve button"); if n != NONE { self.fire(n, win) } true }
            Key::Down if field == "q" => { let n = win.find(".rg-rail nav button"); if n != NONE { win.set_focus(n, true) } true }
            Key::Enter if field == "relais" => { self.pages_act("relaisok", "", win, NONE); true }
            Key::Enter if !field.is_empty() => { self.pages_written(); true }
            Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End if act == "curseur" => {
                let up = matches!(k, Key::Right | Key::Up);
                let key = attr("data-v");
                let Some(Control::Slider { at, max }) = self.row_mut(&key).map(|r| r.control.clone()) else { return true };
                let slot = |v: u32| if key == "debit" { slot_of(v, max) } else { v };
                let to = match k { Key::Home => 0, Key::End => 1000, _ if up => at + 5, _ => at.saturating_sub(5).max(if key == "debit" { 5 } else { 0 }) };
                // Une flèche vaut 5 ; tenue, elle va plus vite.
                let to = if repeat && !matches!(k, Key::Home | Key::End) { if up { to + to / 20 } else { to - to / 20 } } else { to };
                self.slide(&key, if matches!(k, Key::Home | Key::End) { to } else { slot(to.min(max)) }, true);
                true
            }
            Key::Left | Key::Right | Key::Up | Key::Down if act == "coupe" => {
                let i = (attr("data-v") == "1") as usize;
                let r = win.rect(win.find(&format!(".vitre[data-v=\"{i}\"]"))).unwrap_or([0.0, 0.0, 346.0, 226.0]);
                p.on.cut[i] = held_cut(p.on.cut[i] + if matches!(k, Key::Right | Key::Down) { 20.0 } else { -20.0 }, r[2], r[3]);
                true
            }
            Key::Up | Key::Down | Key::Home | Key::End => {
                let up = |q: &str| { let mut n = here; while n != NONE { if win.find_in(q, n) == n { return n } n = win.dom.nodes[n].parent } NONE };
                for q in [".rg-menu", ".rg-rail nav"] {
                    let g = up(q);
                    if g == NONE { continue }
                    let l = win.all("button", g);
                    let i = l.iter().position(|n| *n == here).unwrap_or(0);
                    let j = match k { Key::Home => 0, Key::End => l.len() - 1, Key::Down => (i + 1) % l.len(), _ => (i + l.len() - 1) % l.len() };
                    win.set_focus(l[j], true);
                    win.reveal(l[j], 8.0, 8.0, Some(now));
                    return true;
                }
                false
            }
            _ => false,
        }
    }

    /// Où Tab tourne : dans le test, s'il est ouvert.
    pub(super) fn pages_root(&self, win: &Window) -> Id {
        if self.testing() { let n = win.find(".rg-test"); if n != NONE { return n } }
        0
    }

    // MARK: L'heure et le dessin

    pub(super) fn pages_tick(&mut self) {
        let now = self.now;
        let Some(p) = &mut self.pages else { return };
        if p.on.saved == Some(true) && now - p.saved_at >= SAVED { p.on.saved = Some(false) }
        if p.turn.as_ref().is_some_and(|t| now - t.0 > 700.0) { p.turn = None }
        if p.on.menu.as_ref().is_some_and(|m| m.closing && now - m.since > 200.0) { p.on.menu = None }
        if p.on.badge.is_some_and(|b| b.1 && now - b.0 > 200.0) { p.on.badge = None }
        if p.on.aimed.as_ref().is_some_and(|a| now - a.1 > 2600.0) { p.on.aimed = None }
        if let Some(t) = &p.on.test {
            if t.closing && now - t.since > 200.0 { p.on.test = None; self.end_test() } else if let Some(at) = t.turned {
                // Le cristal s'entrouvre sur l'image.
                let e = if self.reduced { 1.0 } else { Curve { x1: 0.5, y1: 0.04, x2: 0.36, y2: 1.0 }.at(((now - at) / TEST_STEP).clamp(0.0, 1.0)) };
                if self.block.beam_and_opening().1 < TEST_OPEN { self.block.pose(1.0, TEST_OPEN * e) }
            }
        }
    }

    /// Dans combien de temps la page change sans geste.
    pub(super) fn pages_next(&self) -> f64 {
        let Some(p) = &self.pages else { return f64::INFINITY };
        let mut t = f64::INFINITY;
        if p.on.saved == Some(true) { t = t.min(p.saved_at + SAVED) }
        if let Some(x) = &p.turn { t = t.min(x.0 + 700.0) }
        if let Some(m) = p.on.menu.as_ref().filter(|m| m.closing) { t = t.min(m.since + 200.0) }
        if let Some(x) = &p.on.test { if x.closing { t = t.min(x.since + 200.0) } else if x.turned.is_some_and(|a| self.now - a < TEST_STEP) { t = self.now } }
        t
    }

    /// Les images de la comparaison suivent les réglages.
    pub(super) fn pages_pictures(&self) {
        let Some(p) = self.pages.as_ref().filter(|p| !p.on.app && p.on.section == "image") else { return };
        let Some(s) = self.sheet(&p.machine) else { return };
        let Some(sample) = s.picture.sample.clone() else { return };
        let i = &s.picture;
        comparaison::compare(&Look { sample: sample.clone(), text: p.on.view == 1, size: (346, 226), image: i.now, screen: (i.screen.0, i.screen.1) }, false);
        let at = |k: &str| s.sections.iter().flat_map(|s| &s.rows).find(|r| r.key == k).map_or(0, Row::at);
        comparaison::upscale(&Upscale { sample, size: (540, 158), on: at("agrandir") == 1, sharpness: at("nettete") as u32, text: p.on.view == 1, tv: false });
    }

    /// Une page qui vient d'être mise en place défile où il faut ; un menu plus large que sa commande reste dans la page.
    pub(super) fn pages_scroll(&mut self, win: &mut Window) {
        if let Some(m) = self.pages.as_mut().and_then(|p| p.on.menu.as_mut()) && let (Some(r), Some(f)) = (win.rect(win.find(".rg-menu")), win.rect(win.find(".rg-feuille"))) {
            m.at[0] = m.at[0].min((f[2] - r[2]).round()).max(0.0);
        }
        let Some(s) = self.pages.as_mut().and_then(|p| p.scroll.take()) else { return };
        let page = win.find(".rg-page");
        if page == NONE { return }
        match s {
            Scroll::Top => { win.scroll_to(page, (0.0, 0.0), None); }
            Scroll::Row(key, above) => {
                let Some(y) = win.depth(win.find(&format!("[data-l=\"{key}\"]")), page) else { return };
                win.scroll_to(page, (0.0, (y - above).max(0.0)), None);
            }
        }
    }

    pub(super) fn settings_place(&mut self) {
        if self.testing() && self.place == Device::Desk { self.place_test() }
    }
}

impl AppSettings {
    pub fn row_mut(&mut self, key: &str) -> Option<&mut Row> {
        self.sections.iter_mut().flat_map(|s| &mut s.rows).find(|r| r.key == key)
    }
}
impl ComputerSettings {
    pub fn row_mut(&mut self, key: &str) -> Option<&mut Row> {
        self.sections.iter_mut().flat_map(|s| &mut s.rows).find(|r| r.key == key)
    }
    pub fn at(&self, key: &str) -> usize {
        self.sections.iter().flat_map(|s| &s.rows).find(|r| r.key == key).map_or(0, Row::at)
    }
}
