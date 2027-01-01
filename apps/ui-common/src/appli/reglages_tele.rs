//! Les réglages à la télé : trois niveaux, un seul élément visé, tout aux flèches et à OK. Un interrupteur bascule tout de
//! suite ; un choix se valide ; le débit et la netteté se règlent à gauche et à droite.

use super::reglages::{Change, Page, Value};
use super::{Event, Key, Mode, Ui};
use crate::comparaison::{self, Look, Upscale};
use crate::cristal::{Html, NONE, Window};
use crate::textes::tx;
use crate::vues::manettes::Sheet;
use crate::vues::accueil::Computer;
use crate::vues::reglages::{ComputerSettings, Control, Rising, Row};
use crate::vues::reglages_tele::{GLASS, Log, Tele, TvView, slides};
use std::collections::HashMap;

#[derive(Clone, Debug, Default)]
pub(super) struct TvPages {
    pub machine: String,
    pub on: Tele,
    /// L'élément visé, là où l'on était passé.
    memory: HashMap<String, String>,
    turn: Option<(f64, bool, Html)>,
    qr: Option<(String, u32)>,
}

const NOTICE: f64 = 1700.0;
/// Les débits où s'arrête le curseur.
const STOPS: [u32; 27] = [5, 10, 15, 20, 25, 30, 40, 50, 60, 70, 80, 90, 100, 120, 150, 200, 250, 300, 400, 500, 650, 800, 1000, 1250, 1500, 2000, 2500];
/// La place de la liste, et ce qui doit rester en vue au-dessus et au-dessous de l'élément visé.
const LIST_TOP: f32 = 206.0;

impl Ui {
    pub(super) fn open_tele(&mut self, page: Page) -> bool {
        let (machine, app, section) = match page { Page::Computer(m, s) => (m, false, s), Page::App(s) => (String::new(), true, s) };
        let list = if app { &self.world.app.sections } else { match self.sheet(&machine) { Some(s) => &s.sections, None => return false } };
        let Some(first) = list.first().map(|s| s.key) else { return false };
        let known = list.iter().any(|s| s.key == section);
        let on = Tele { app, level: known as u8, section: if known { section } else { first }.into(), ..Tele::default() };
        if !app { self.select(&machine) }
        self.close_all();
        self.toast = None;
        self.tele = Some(TvPages { machine: machine.clone(), on, turn: (!self.reduced).then(|| (self.now, false, Html::default())), ..TvPages::default() });
        self.mode = Mode::Settings;
        self.point_to(None);
        self.change(Change::Opened { computer: (!app).then_some(machine) });
        true
    }

    /// Ouvre un niveau précis, sans mouvement : un lien, une app relancée, la vitrine. `row` : l'élément visé.
    pub fn show_settings(&mut self, page: Page, level: u8, section: &str, row: &str) {
        if !self.open_settings(page) { return }
        let Some(p) = &mut self.tele else { return };
        (p.on.level, p.on.section) = (level, section.into());
        self.point_to((!row.is_empty()).then(|| row.to_string()));
        self.still_settings();
    }
    /// La page est là d'emblée, sans passage.
    pub fn still_settings(&mut self) {
        if let Some(p) = &mut self.tele { p.turn = None }
    }

    pub(super) fn tele_view<T>(&self, f: impl FnOnce(TvView) -> T) -> Option<T> {
        let p = self.tele.as_ref()?;
        let (none, m) = (ComputerSettings::default(), self.world.machines.iter().find(|m| m.id == p.machine));
        let who = m.map_or_else(Computer::default, |m| Computer { id: m.id.clone(), name: m.name.clone(), os: m.os.clone(), tint: m.tint, state: m.state.clone(), ..Computer::default() });
        Some(f(TvView { who: &who, set: self.sheet(&p.machine).unwrap_or(&none), own: &self.world.app, on: &p.on, qr: p.qr.as_ref() }))
    }
    pub(super) fn tele_html(&self) -> Html {
        let turn = self.tele.as_ref().and_then(|p| p.turn.clone());
        self.tele_view(|v| v.html(turn)).unwrap_or_default()
    }

    fn where_(&self) -> String {
        let Some(p) = &self.tele else { return String::new() };
        format!("{}|{}{}", p.on.app as u8, if p.on.level == 0 { "" } else { &p.on.section }, if p.on.level == 2 { &p.on.row } else { "" })
    }
    /// Vise un élément ; sans rien dire, celui que l'on avait laissé là, le choix en cours, ou le premier.
    pub(super) fn point_to(&mut self, id: Option<String>) {
        let l = self.targets();
        let kept = self.tele.as_ref().and_then(|p| p.memory.get(&self.where_()).cloned());
        let chosen = self.tele.as_ref().filter(|p| p.on.level == 2 && !slides(&p.on.row)).and_then(|p| self.tele_view(|v| v.row(&p.on.row).map(|r| format!("o{}", r.at()))).flatten());
        let id = [id, kept, chosen].into_iter().flatten().find(|i| l.contains(i)).or_else(|| l.first().cloned()).unwrap_or_default();
        let at = self.where_();
        let Some(p) = &mut self.tele else { return };
        p.memory.insert(at, id.clone());
        p.on.focus = id;
        if p.on.level == 0 && p.on.log.is_none() { p.on.section = p.on.focus.clone() }
    }
    /// Ce que l'on peut viser, de haut en bas.
    fn targets(&self) -> Vec<String> {
        let Some(p) = &self.tele else { return Vec::new() };
        let own = |l: &[&str]| l.iter().map(|x| x.to_string()).collect::<Vec<String>>();
        if let Some(l) = &p.on.log {
            return own(match l { Log::Inside => &["voir", "annuler"], Log::Preparing | Log::Sending => &["annuler"], Log::Code(_) | Log::Opened | Log::OldRelay | Log::TooMany => &["fini"], Log::Expired => &["nouveau", "annuler"], Log::NoRelay => &["encore", "annuler"] });
        }
        self.tele_view(|v| match p.on.level {
            0 => v.sections().iter().map(|s| s.key.to_string()).collect(),
            _ if v.section().is_some_and(|s| v.locked(s).is_some()) => own(if v.off() { &["reveiller", "retour"] } else { &["retour"] }),
            1 => v.rows().map(|r| r.key.to_string()).collect(),
            _ => match v.row(&p.on.row) {
                Some(r) if slides(r.key) => own(if r.key == "debit" && v.set.picture.mbps_by_hand { &["reg", "debauto"] } else { &["reg"] }),
                Some(r) => (0..v.options(r).len()).map(|i| format!("o{i}")).collect(),
                None => Vec::new(),
            },
        }).unwrap_or_default()
    }

    /// Change de niveau : l'ancienne liste s'efface, la neuve entre.
    fn step_to(&mut self, back: bool, level: u8, focus: Option<String>) {
        let old = self.tele_view(|v| v.leaving());
        let (now, still) = (self.now, self.reduced);
        let Some(p) = &mut self.tele else { return };
        p.turn = old.filter(|_| !still).map(|h| (now, back, h));
        (p.on.level, p.on.shift) = (level, 0.0);
        self.point_to(focus);
    }
    fn notice(&mut self, x: &str) {
        let now = self.now;
        if let Some(p) = &mut self.tele { p.on.notice = Some((x.into(), now, false)) }
    }
    fn tele_computer(&self) -> Option<String> {
        self.tele.as_ref().filter(|p| !p.on.app).map(|p| p.machine.clone())
    }
    fn tele_ask(&mut self, name: &str, value: &str) {
        let computer = self.tele_computer();
        self.change(Change::Act { computer, name: name.into(), value: value.into() });
    }
    fn tele_put(&mut self, key: &str, value: Value) {
        let computer = self.tele_computer();
        self.change(Change::Set { computer, key: key.into(), value });
    }
    fn tele_row(&mut self, key: &str) -> Option<&mut Row> {
        let p = self.tele.as_ref()?;
        if p.on.app { return self.world.app.row_mut(key) }
        let id = p.machine.clone();
        self.sheet_mut(&id)?.row_mut(key)
    }

    /// OK, sur cet élément.
    pub fn choose_tv(&mut self, id: &str) {
        let Some(p) = &self.tele else { return };
        let (level, section, row) = (p.on.level, p.on.section.clone(), p.on.row.clone());
        if p.on.log.is_some() {
            self.sound("notch");
            if matches!(id, "voir" | "nouveau" | "encore") {
                self.log_state(Log::Preparing);
                self.tele_ask("journal", "envoyer");
            } else {
                self.tele_back();
            }
            return;
        }
        if level == 0 {
            self.tele.as_mut().unwrap().on.section = id.into();
            self.sound("notch");
            self.step_to(false, 1, None);
            return;
        }
        match id {
            "retour" => return self.tele_back(),
            "reveiller" => {
                let w = self.sheet(&self.tele.as_ref().unwrap().machine).and_then(|s| s.asleep.clone()).unwrap_or_default();
                if matches!(w.state, Rising::Sending | Rising::Waiting) { return }
                self.sound("notch");
                return self.tele_ask("reveille", &format!("{}|{}", w.who_id, w.by.map_or(String::new(), |b| b.0)));
            }
            _ => {}
        }
        if level == 1 { return self.choose_row(id) }
        if id == "debauto" {
            self.tele_put("debit", Value::Auto);
            self.settled(&row);
            return;
        }
        if slides(&row) {
            let v = self.tele.as_ref().unwrap().on.slider;
            if let Some(r) = self.tele_row(&row) { r.set(v as usize) }
            self.tele_put(&row, Value::Number(v as usize));
            self.settled(&row);
            return;
        }
        let Some(i) = id.strip_prefix('o').and_then(|i| i.parse::<usize>().ok()) else { return };
        let _ = section;
        let Some(r) = self.tele_row(&row) else { return };
        if r.why_not(i).is_some() { return self.sound("snag") }
        if row == "profil" && self.tele_view(|v| v.set.picture.profiles[i.min(3)].is_none()).unwrap_or(false) {
            // Auto se teste d'abord ; il s'applique à la fin.
            self.tele.as_mut().unwrap().on.test = Some(0);
            return self.tele_ask("tester", "applique");
        }
        self.tele_row(&row).unwrap().set(i);
        if row == "profil" {
            let id = self.tele.as_ref().unwrap().machine.clone();
            if let Some(s) = self.sheet_mut(&id) { (s.picture.profile, s.picture.changed) = (i, 0) }
            if let Some(m) = self.world.machines.iter_mut().find(|m| m.id == id) { m.profile = Some(i) }
        }
        self.tele_put(&row, if row == "ouvrir" { Value::For { device: 0, value: i, other: None } } else { Value::Number(i) });
        self.settled(&row);
    }
    /// C'est choisi : on revient au réglage, et un mot le dit.
    fn settled(&mut self, row: &str) {
        self.sound("notch");
        self.step_to(true, 1, Some(row.into()));
        self.notice(tx("settings.saved"));
    }

    /// Cette ligne mène à une page de plus.
    fn opens(&self, id: &str) -> bool {
        self.tele_view(|v| v.row(id).is_some_and(|r| matches!(r.control, Control::Choice { .. } | Control::Slider { .. } | Control::Text(_)) || matches!(id, "manettes" | "hdrcal" | "journal"))).unwrap_or(false)
    }
    fn choose_row(&mut self, id: &str) {
        let dead = self.tele_view(|v| v.row(id).is_none_or(|r| v.dead(r))).unwrap_or(true);
        if dead { return self.sound("snag") }
        let Some(r) = self.tele_row(id) else { return };
        match r.control.clone() {
            Control::Switch(on) => {
                r.set(!on as usize);
                self.sound("notch");
                self.tele_put(id, if matches!(id, "fermer" | "saufbureau") { Value::For { device: 0, value: !on as usize, other: None } } else { Value::Number(!on as usize) });
            }
            Control::Choice { .. } | Control::Slider { .. } => {
                let at = r.at() as u32;
                let p = self.tele.as_mut().unwrap();
                (p.on.row, p.on.slider) = (id.into(), at);
                self.sound("notch");
                p_forget(self);
                self.step_to(false, 2, None);
            }
            Control::Action { busy: Some(_), .. } => {}
            Control::Text(now) => {
                let (what, title) = (r.key, r.label());
                self.open_keys(super::Keyboard { what, title, text: now, max: 80, ..Default::default() });
            }
            Control::Action { .. } if id == "journal" => self.open_log(Log::Inside),
            // Ces deux pages sont ici.
            Control::Action { .. } if matches!(id, "manettes" | "hdrcal") => {
                self.sound("notch");
                self.tele_ask(id, "0");
                let pads = self.world.pads.clone();
                self.open_pads(if id == "hdrcal" { Sheet::Light(1) } else { Sheet::List }, pads);
            }
            Control::Action { .. } => { self.sound("notch"); self.tele_ask(id, "0") }
            _ => {}
        }
    }

    /// Le journal : ce qu'il contient, puis où en est son envoi. L'app le dit à mesure.
    pub fn open_log(&mut self, l: Log) {
        let Some(p) = &mut self.tele else { return };
        (p.on.section, p.on.row) = ("appareil".into(), "journal".into());
        let old = self.tele_view(|v| v.leaving());
        let now = self.now;
        let still = self.reduced;
        let p = self.tele.as_mut().unwrap();
        p.turn = old.filter(|_| !still).map(|h| (now, false, h));
        (p.on.level, p.on.log, p.on.shift) = (2, Some(l), 0.0);
        self.point_to(None);
    }
    pub fn log_state(&mut self, l: Log) {
        let Some(old) = self.tele.as_mut().and_then(|p| p.on.log.as_mut()) else { return };
        // Les minutes du code passent sans que la page change.
        if std::mem::discriminant(old) == std::mem::discriminant(&l) { *old = l } else { self.open_log(l) }
    }
    /// Le QR code à montrer : son tracé, son côté en modules.
    pub fn log_code(&mut self, qr: Option<(String, u32)>) {
        if let Some(p) = &mut self.tele { p.qr = qr }
    }
    /// Un geste fini, dit brièvement : « Vous avez la dernière version ».
    pub fn settings_say(&mut self, x: &str) {
        self.notice(x)
    }
    /// Auto vient d'être choisi à la télé : son test est dans la page.
    pub fn tv_testing(&self) -> bool {
        self.tele.as_ref().is_some_and(|p| p.on.test.is_some())
    }
    /// Le test Auto est fini et appliqué.
    pub fn test_done(&mut self) {
        let Some(p) = self.tele.as_mut().filter(|p| p.on.test.is_some()) else { return };
        p.on.test = None;
        self.sound("lamp");
        self.step_to(true, 1, Some("profil".into()));
        self.notice(tx("settings.tv.chosenByTheTestJust"));
    }

    pub(super) fn tele_back(&mut self) {
        let Some(p) = &mut self.tele else { return };
        if p.on.test.take().is_some() { self.tele_ask("annuletest", ""); return }
        let (level, row, section) = (p.on.level, p.on.row.clone(), p.on.section.clone());
        if p.on.log.take().is_some() {
            self.tele_ask("journal", "annuler");
            self.step_to(true, 1, Some("journal".into()));
            return;
        }
        if level == 0 { return self.close_settings() }
        self.sound("back");
        self.step_to(true, level - 1, Some(if level == 2 { row } else { section }));
    }

    /// Le curseur avance d'un cran.
    fn glide(&mut self, up: bool) {
        let Some(p) = &self.tele else { return };
        let (key, v) = (p.on.row.clone(), p.on.slider);
        let max = self.tele_view(|v| match v.row(&key).map(|r| &r.control) { Some(Control::Slider { max, .. }) => *max, _ => 100 }).unwrap_or(100);
        let to = if key == "debit" {
            // Le plus haut de l'appareil, même entre deux arrêts.
            if up { STOPS.iter().find(|s| **s > v && **s <= max).copied().or((v < max).then_some(max)) } else { STOPS.iter().rev().find(|s| **s < v).copied() }.unwrap_or(v)
        } else if up { (v + 5).min(100) } else { v.saturating_sub(5) };
        self.tele.as_mut().unwrap().on.slider = to;
        self.sound("notch");
    }

    /// Vrai : le geste est traité ici.
    pub(super) fn tele_event(&mut self, e: &Event, win: &mut Window) -> bool {
        match *e {
            Event::Key { key, repeat, .. } => { self.tele_key(key, repeat); true }
            Event::Move(x, y) => {
                // Un pointeur (télécommande à visée) choisit ce qu'il survole.
                win.point(Some((x, y)));
                let n = win.hovered();
                if let Some(id) = win.dom.nodes.get(n).and_then(|n| n.attr("data-id")).map(String::from) && self.targets().contains(&id) { self.point_to(Some(id)) }
                true
            }
            Event::Text(_) | Event::Second(..) | Event::KeyUp(_) => true,
            _ => false,
        }
    }

    pub(super) fn tele_key(&mut self, k: Key, repeat: bool) {
        let Some(p) = &self.tele else { return };
        let (focus, level) = (p.on.focus.clone(), p.on.level);
        let sliding = level == 2 && p.on.log.is_none() && slides(&p.on.row) && focus == "reg";
        match k {
            Key::Escape | Key::Back => self.tele_back(),
            Key::Enter if !repeat => self.choose_tv(&focus),
            Key::Left if sliding => self.glide(false),
            Key::Right if sliding => self.glide(true),
            Key::Left if !repeat => self.tele_back(),
            // À droite, on entre dans une rubrique ou un choix ; ce qui agit (réveiller, redémarrer, retirer) attend OK.
            Key::Right if !repeat && (level == 0 || level == 1 && self.opens(&focus)) => self.choose_tv(&focus),
            Key::Up | Key::Down => {
                let l = self.targets();
                let i = l.iter().position(|x| *x == focus).unwrap_or(0);
                let j = if k == Key::Down { i + 1 } else { i.wrapping_sub(1) };
                if let Some(x) = l.get(j) { self.sound("notch"); self.point_to(Some(x.clone())) }
            }
            _ => {}
        }
    }

    /// La liste avance pour que l'élément visé reste entier, avec ce qui l'entoure.
    pub(super) fn tele_follow(&mut self, win: &Window) {
        let Some(p) = &self.tele else { return };
        let (list, frame) = (win.find(".h-li"), win.find(".h-cadre"));
        let n = win.find_in(&format!("[data-id=\"{}\"]", p.on.focus), if list == NONE { 0 } else { list });
        let (Some(y), Some(size), Some(whole)) = (win.depth(n, list), win.size(n), win.size(list)) else { return };
        let hold = win.size(frame).map_or(self.size.1 - LIST_TOP, |s| s.1);
        let most = (whole.1 - hold + 8.0).max(0.0);
        let first = self.targets().first() == Some(&p.on.focus);
        let mut z = p.on.shift;
        if y - z < 70.0 { z = y - if first { 200.0 } else { 90.0 } }
        if y + size.1 - z > hold - 130.0 { z = y + size.1 - hold + 140.0 }
        let z = z.clamp(0.0, most);
        let p = self.tele.as_mut().unwrap();
        (p.on.shift, p.on.more) = (z, (z > 4.0, z < most - 4.0));
    }

    pub(super) fn tele_tick(&mut self) {
        let now = self.now;
        let Some(p) = &mut self.tele else { return };
        if p.turn.as_ref().is_some_and(|t| now - t.0 > 700.0) { p.turn = None }
        match &mut p.on.notice {
            Some((_, at, closing @ false)) if now - *at >= NOTICE => (*at, *closing) = (now, true),
            Some((_, at, true)) if now - *at > 200.0 => p.on.notice = None,
            _ => {}
        }
    }
    pub(super) fn tele_next(&self) -> f64 {
        let Some(p) = &self.tele else { return f64::INFINITY };
        let a = p.on.notice.as_ref().map_or(f64::INFINITY, |n| n.1 + if n.2 { 200.0 } else { NOTICE });
        p.turn.as_ref().map_or(a, |t| a.min(t.0 + 700.0))
    }

    pub(super) fn tele_pictures(&self) {
        self.tele_view(|v| {
            if !v.compares() { return }
            let sample = v.set.picture.sample.clone().unwrap_or_default();
            let at = |k: &str| v.row(k).map_or(0, Row::at);
            if v.shows_upscale() {
                let (key, k) = v.aimed();
                let pick = |x: &str| k.filter(|_| key == x).unwrap_or(at(x));
                comparaison::upscale(&Upscale { sample, size: GLASS, on: pick("agrandir") == 1, sharpness: pick("nettete") as u32, text: false, tv: true });
            } else {
                let s = v.set.picture.screen;
                comparaison::compare(&Look { sample, text: v.shows_text(), size: GLASS, image: v.picture(), screen: (s.0, s.1) }, true);
            }
        });
    }
}

/// Entrer dans un réglage revient sur son choix du moment, pas sur le dernier regardé.
fn p_forget(u: &mut Ui) {
    let Some(p) = &mut u.tele else { return };
    let k = format!("{}|{}{}", p.on.app as u8, p.on.section, p.on.row);
    p.memory.remove(&k);
}
