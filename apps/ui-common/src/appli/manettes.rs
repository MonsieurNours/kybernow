//! Les manettes à l'écran : les places, l'essai de chaque touche, le réglage du HDR, le test du profil Auto en grand. L'app
//! donne ce qu'elle voit ([`Ui::pads`], [`Ui::touched`]) ; elle reçoit ce qui est demandé ([`Pads`]).

use super::{Event, Key, Mode, Order, Ui};
use crate::autotest::{Choice, Step};
use crate::cristal::{Id, NONE, Window};
use crate::vues::manettes::{Board, LIGHTS, MOST, Pad, Sheet, StickAsk, Told, Touch};

/// Ce que cet écran demande à l'app.
#[derive(Clone, Debug, PartialEq)]
pub enum Pads {
    /// Fait vibrer cette manette.
    Rumble(usize),
    /// L'essai commence : les touches ne pilotent plus l'app ; ou il finit.
    Trial(bool),
    /// Un des quatre réglages de lumière bouge : la mire le suit.
    Light { step: usize, at: u32 },
    /// Le réglage du HDR est fini ; `None` : retour à celui de l'écran.
    Calibrated(Option<[u32; 4]>),
    /// Le test du profil Auto : (re)commencer, abandonner, appliquer.
    Test,
    CancelTest,
    ApplyTest,
    /// La page se referme.
    Closed,
}

/// Tenu une seconde, Retour finit l'essai.
const LEAVE: f64 = 1000.0;
/// Ce que garde la trace d'un stick.
const TRAIL: usize = 46;

#[derive(Clone, Debug, Default)]
pub(super) struct PadPage {
    pub board: Board,
    /// La page d'où l'on vient : une console a ses réglages à elle.
    under: Option<Mode>,
    /// Depuis quand le bouton Retour est tenu.
    leaving: Option<f64>,
    /// Le réglage du HDR, ouvert depuis les réglages : Retour et la fin y ramènent, sans passer par les manettes.
    direct: bool,
    /// Ce qui avait le foyer à l'accueil d'une télé.
    from: String,
    /// La page a changé d'elle-même, à cet instant : un appui déjà parti n'y choisit rien.
    changed: Option<f64>,
}

impl Ui {
    /// Ouvre les manettes, ou une de leurs pages.
    pub fn open_pads(&mut self, sheet: Sheet, pads: Vec<Option<Pad>>) {
        self.close_all();
        let computer = self.machine().name.clone();
        let calibrates = self.world.app.sections.iter().any(|s| s.rows.iter().any(|r| r.key == "hdrcal")) || self.world.app.sections.is_empty();
        let adjusts = sheet == Sheet::Adjust;
        let direct = matches!(sheet, Sheet::Light(_)) && self.mode == Mode::Settings;
        self.pads = Some(PadPage { direct, board: Board { sheet, pads, computer, calibrates, ..Board::default() }, under: Some(self.mode).filter(|m| *m == Mode::Console), leaving: None, changed: None, from: if self.mode == Mode::Home && !self.desk() { self.focus.clone() } else { String::new() } });
        self.mode = Mode::Settings;
        self.pads_focus(if adjusts { PRIMARY } else { FIRST });
    }
    /// La page des manettes a l'écran : elle est dessinée pour 1920 × 1080, même au bureau.
    pub fn on_pads(&self) -> bool {
        self.mode == Mode::Settings && self.pads.is_some()
    }
    /// Une manette s'essaie : ses boutons ne pilotent plus rien.
    pub fn trying_pad(&self) -> bool {
        self.pads.as_ref().is_some_and(|p| p.board.sheet == Sheet::Try)
    }
    /// La mire du HDR est montrée par l'appareil, sous l'interface.
    pub fn sees_through(&self) -> bool {
        self.mode == Mode::Settings && self.pads.as_ref().is_some_and(|p| p.board.sees_through())
    }
    /// L'app referme la page : le test est fini, ou une session s'ouvre.
    pub fn close_pads(&mut self) {
        if self.pads.is_some() { self.pads_back(); self.orders.retain(|o| !matches!(o, Order::Pads(_) | Order::Settings(_))) }
    }
    /// L'état de cet écran, à mettre à jour quand une manette arrive, part ou s'use.
    pub fn pads(&mut self) -> Option<&mut Board> {
        self.pads.as_mut().map(|p| &mut p.board)
    }
    /// On essaie un stick : il ne fait plus passer d'un bouton à l'autre, la croix et la télécommande si.
    pub fn holds_sticks(&self) -> bool {
        self.on_pads() && self.pads.as_ref().is_some_and(|p| matches!(p.board.sheet, Sheet::Measure | Sheet::Adjust))
    }
    /// La manette dont il faut suivre les sticks, tant que la page la montre.
    pub fn follows_sticks(&self) -> Option<usize> {
        let b = &self.pads.as_ref().filter(|_| self.on_pads())?.board;
        (matches!(b.sheet, Sheet::List | Sheet::Measure | Sheet::Adjust) && b.pads.get(b.on).is_some_and(Option::is_some)).then_some(b.on)
    }
    /// Une autre manette, ou plus aucune : retour à la liste. `one_pad` : ses réglages sont à elle seule.
    pub fn sticks_of(&mut self, one_pad: bool) {
        let Some(p) = &mut self.pads else { return };
        let here = p.board.stick.here;
        p.board.stick = crate::vues::manettes::Stick { one_pad, here, ..Default::default() };
        if matches!(p.board.sheet, Sheet::Measure | Sheet::Adjust) {
            p.changed = Some(self.now);
            self.pads_sheet(Sheet::List);
        }
    }
    /// Ce que le cœur vient d'en dire.
    /// `heard` : la position du stick choisi est connue.
    pub fn sticks_told(&mut self, heard: bool, t: Told) {
        let now = self.now;
        let Some(p) = &mut self.pads else { return };
        let before = p.board.stick.told.drifts;
        let b = &mut p.board;
        (b.stick.told, b.stick.heard) = (t, heard);
        b.stick.grew |= t.grew == Some(b.stick.side);
        match b.sheet {
            Sheet::Measure => {
                b.stick.held |= t.held;
                if let Some(worn) = t.measured {
                    b.stick.worn = worn;
                    p.changed = Some(now);
                    self.pads_sheet(Sheet::Adjust);
                }
            }
            Sheet::List if before != t.drifts => p.changed = Some(now),
            _ => {}
        }
    }
    /// Revient à la liste ; la mesure en cours s'arrête.
    fn sticks_leave(&mut self) {
        let Some(p) = &mut self.pads else { return };
        let s = &mut p.board.stick;
        if p.board.sheet == Sheet::Measure { s.asks.push(StickAsk::Cancel) }
        (s.choice, s.worn, s.held, s.grew) = (false, false, false, false);
        self.pads_sheet(Sheet::List);
    }
    fn stick_zone(&mut self, f: impl FnOnce(u8) -> u8) {
        let now = self.now;
        let Some(p) = &mut self.pads else { return };
        if p.changed.is_some_and(|t| now < t + super::parcours::GUARD) { return }
        let s = &mut p.board.stick;
        let z = f(s.zone()).min(MOST);
        s.told.zones[s.side] = z;
        s.grew = false;
        s.asks.push(StickAsk::Zone(s.side, z));
    }
    pub(super) fn pads_leaving(&self) -> bool {
        self.pads.as_ref().is_some_and(|p| p.leaving.is_some() || matches!(p.board.sheet, Sheet::Measure | Sheet::Adjust))
    }
    fn pads_focus(&mut self, q: &str) {
        self.want = Some(q.into());
    }

    /// Ce que fait la manette choisie, à chaque image.
    pub fn touched(&mut self, t: Touch) {
        let now = self.now;
        let Some(p) = &mut self.pads else { return };
        for i in 0..2 {
            let l = &mut p.board.trail[i];
            l.push((t.sticks[i * 2], t.sticks[i * 2 + 1]));
            if l.len() > TRAIL { l.remove(0); }
        }
        if p.board.sheet == Sheet::Try {
            let before = p.board.tried.len();
            for k in t.held.iter().copied().chain((t.l2 > 0.9).then_some("l2")).chain((t.r2 > 0.9).then_some("r2")) {
                if !p.board.tried.contains(&k) { p.board.tried.push(k) }
            }
            let new = p.board.tried.len() != before;
            if t.held.contains(&"rond") { p.leaving.get_or_insert(now); } else { p.leaving = None }
            p.board.touch = t;
            if new { self.sound("notch") }
        } else {
            p.board.touch = t;
        }
    }

    /// Le test du profil Auto avance ; `offer` : il est fini, voici ce qu'il propose.
    pub fn auto_test(&mut self, steps: Vec<Step>, offer: Option<Vec<Choice>>) {
        let Some(p) = &mut self.pads else { return };
        let done = offer.is_some() && !matches!(&p.board.sheet, Sheet::Auto { offer: Some(_), .. });
        p.board.sheet = Sheet::Auto { steps, offer };
        if done { self.pads_focus(".g-ar .t-it") }
    }
    pub fn auto_failed(&mut self) {
        if let Some(p) = &mut self.pads { p.board.sheet = Sheet::Failed; self.pads_focus(FIRST) }
    }

    fn ask_pads(&mut self, p: Pads) {
        self.orders.push(Order::Pads(p));
    }
    fn pads_sheet(&mut self, s: Sheet) {
        let first = if s == Sheet::Adjust { PRIMARY } else { FIRST };
        if let Some(p) = &mut self.pads { p.board.sheet = s }
        self.pads_focus(first);
    }
    fn end_trial(&mut self) {
        let Some(p) = &mut self.pads else { return };
        (p.board.sheet, p.board.leaving, p.leaving) = (Sheet::List, 0.0, None);
        self.ask_pads(Pads::Trial(false));
        self.pads_focus("[data-id=essai]");
    }

    pub(super) fn pads_act(&mut self, id: &str) {
        let now = self.now;
        let Some(p) = &mut self.pads else { return };
        if p.changed.is_some_and(|t| now < t + super::parcours::GUARD) { return }
        let s = &mut p.board.stick;
        match id {
            "mesurer" => {
                if p.board.sheet == Sheet::List { (s.side, s.choice) = (s.told.drifts.unwrap_or(0), false) }
                (s.worn, s.held, s.grew, s.told.done) = (false, false, false, 0.0);
                s.asks.push(StickAsk::Measure(s.side));
                self.pads_sheet(Sheet::Measure);
            }
            // Celui qui est corrigé d'abord.
            "sticks" => {
                (s.side, s.choice, s.worn, s.grew) = ((s.told.zones[0] == 0 && s.told.zones[1] > 0) as usize, true, false, false);
                self.pads_sheet(Sheet::Adjust);
            }
            "stickg" | "stickd" => (s.side, s.worn, s.grew) = ((id == "stickd") as usize, false, false),
            "finiz" => self.sticks_leave(),
            "avantz" => {
                let stays = s.choice;
                self.stick_zone(|_| 0);
                if stays { self.pads_focus(PRIMARY) } else { self.sticks_leave() }
            }
            "essai" => { p.board.sheet = Sheet::Try; p.board.tried.clear(); self.ask_pads(Pads::Trial(true)) }
            "vibre" => { let i = p.board.on; self.ask_pads(Pads::Rumble(i)) }
            "hdr" => self.pads_sheet(Sheet::Light(1)),
            "suivant" => {
                let Sheet::Light(n) = p.board.sheet else { return };
                let l = p.board.lights;
                self.sound("notch");
                if n == 4 { self.ask_pads(Pads::Calibrated(Some(l))) }
                self.pads_sheet(Sheet::Light(n + 1));
            }
            "recule" => { let Sheet::Light(n) = p.board.sheet else { return }; self.pads_sheet(if n == 1 { Sheet::List } else { Sheet::Light(n - 1) }) }
            "refait" => { p.board.lights = p.board.real.as_ref().map_or(LIGHTS, |r| r.start); self.pads_sheet(Sheet::Light(1)) }
            "autohdr" => { self.ask_pads(Pads::Calibrated(None)); self.lights_off() }
            "fini" => self.lights_off(),
            "encoreauto" => self.ask_pads(Pads::Test),
            "annuleauto" => { self.ask_pads(Pads::CancelTest); self.pads_back() }
            "applique" => { self.ask_pads(Pads::ApplyTest); self.pads_back() }
            id => if let Some(i) = id.strip_prefix('j').and_then(|i| i.parse().ok()) { p.board.on = i }
        }
    }
    /// Le réglage du HDR est quitté : les manettes, ou les réglages dont il vient.
    fn lights_off(&mut self) {
        let Some(p) = self.pads.as_mut() else { return };
        if !p.direct { return self.pads_sheet(Sheet::List) }
        p.board.sheet = Sheet::List;
        self.pads_back();
    }
    /// Retour : une étape en arrière, puis la page d'avant.
    fn pads_back(&mut self) {
        let Some(p) = &self.pads else { return };
        match p.board.sheet {
            Sheet::Try => self.end_trial(),
            Sheet::Measure | Sheet::Adjust => self.sticks_leave(),
            Sheet::Light(n @ 2..=4) => self.pads_sheet(Sheet::Light(n - 1)),
            Sheet::Light(_) => self.lights_off(),
            _ => {
                // Les réglages, s'ils étaient ouverts dessous ; sinon l'accueil.
                if let Some(m) = p.under {
                    (self.pads, self.mode) = (None, m);
                    self.want = Some("[data-a=essai]".into());
                } else if self.tele.is_none() && self.pages.is_none() && self.salon.is_none() {
                    // Le foyer revient d'où l'on venait : au profil Auto, après son test.
                    let from = p.from.clone();
                    self.close_settings();
                    if self.mode == Mode::Home && !from.is_empty() { (self.want, self.focus) = (Some(format!("[data-id=\"{from}\"]")), from) }
                } else {
                    self.pads = None;
                    self.want = self.salon.as_ref().map(|p| format!("[data-id=\"{}\"]", p.focus()));
                }
                self.ask_pads(Pads::Closed);
            }
        }
    }

    pub(super) fn pads_event(&mut self, e: &Event, win: &mut Window) -> bool {
        let here = win.focused();
        let id = |win: &Window, n: Id| win.dom.nodes.get(n).and_then(|n| n.attr("data-id")).unwrap_or("").to_string();
        match *e {
            Event::Key { key: Key::Escape | Key::Back, .. } => self.pads_back(),
            Event::Key { key: Key::Enter | Key::Space, repeat: false, .. } => { let id = id(win, here); self.pads_act(&id) }
            Event::Key { key: k @ (Key::Left | Key::Right | Key::Up | Key::Down), .. } => {
                if self.pads.as_ref().is_some_and(|p| p.board.sheet == Sheet::Try) { return true }
                let (dx, dy) = match k { Key::Left => (-1, 0), Key::Right => (1, 0), Key::Up => (0, -1), _ => (0, 1) };
                let now = id(win, here);
                if now == "lumiere" && dx != 0 { self.pads_nudge(dx); return true }
                if now == "cercle" && dx != 0 { self.stick_zone(|z| z.saturating_add_signed(dx as i8)); return true }
                let main = if self.pads.as_ref().is_some_and(|p| p.board.stick.told.drifts.is_some()) { "mesurer" } else { "essai" };
                let l = win.all(".g-mu .t-it,.g-hc", 0);
                let to = |q: &str| win.find(q);
                let n = if here == NONE || !l.contains(&here) { l.first().copied().unwrap_or(NONE) }
                    else if now == "lumiere" && dy > 0 { to("[data-id=suivant]") }
                    else if now == "cercle" && dy > 0 { to(PRIMARY) }
                    else if (now.starts_with('j') || now == "sticks") && dx > 0 { to(&format!("[data-id={main}]")) }
                    else if now == main && dx < 0 && win.find(".g-pp.actif") != NONE { to(".g-pp.actif") }
                    else { win.neighbour(here, &l, dx, dy) };
                if n != NONE { win.set_focus(n, true); self.sound("notch") }
            }
            Event::Move(x, y) => { win.point(Some((x, y))); let n = win.hovered(); if win.dom.nodes.get(n).is_some_and(|n| n.has_class("t-it")) { win.set_focus(n, true) } }
            Event::Down(x, y) => {
                win.point(Some((x, y)));
                let n = win.hovered();
                if id(win, n) == "cercle" && let Some(r) = win.rect(n) {
                    let part = ((x / win.screen().k - r[0]) / r[2]).clamp(0.0, 1.0);
                    self.stick_zone(|_| (part * MOST as f32).round() as u8);
                }
                if id(win, n) == "lumiere" && let Some(r) = win.rect(n) {
                    let part = ((x / win.screen().k - r[0]) / r[2]).clamp(0.0, 1.0);
                    self.pads_light(|_| (part * 100.0).round() as u32);
                }
                return false;
            }
            Event::Up(..) | Event::Choose(_) | Event::Leave | Event::Wheel { .. } => return false,
            _ => {}
        }
        true
    }
    /// Un cran du curseur : deux pour cent, ou le palier d'à côté.
    fn pads_nudge(&mut self, dx: i32) {
        let Some((Sheet::Light(n @ 1..=4), Some(r))) = self.pads.as_ref().map(|p| (p.board.sheet.clone(), p.board.real.clone())) else { return self.pads_light(|v| v.saturating_add_signed(dx * 2)) };
        self.pads_light(|v| r.place(n, r.level(n, v).saturating_add_signed(dx as isize)))
    }
    fn pads_light(&mut self, f: impl FnOnce(u32) -> u32) {
        let Some(p) = &mut self.pads else { return };
        let Sheet::Light(n @ 1..=4) = p.board.sheet else { return };
        let v = &mut p.board.lights[n - 1];
        *v = f(*v).min(100);
        let at = *v;
        self.ask_pads(Pads::Light { step: n, at });
    }

    pub(super) fn pads_tick(&mut self) {
        let now = self.now;
        let Some(p) = &mut self.pads else { return };
        p.board.leaving = p.leaving.map_or(0.0, |t| ((now - t) / LEAVE).clamp(0.0, 1.0) as f32);
        if p.board.leaving >= 1.0 { self.end_trial() }
    }
}

/// Ce que prend le foyer quand la barre n'est pas le premier geste.
const PRIMARY: &str = ".g-mu .t-it.pr";
pub(super) const FIRST: &str = ".g-hc,.g-mu .t-it.pr,.g-mu .t-it";
