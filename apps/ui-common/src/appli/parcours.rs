//! Un parcours à l'écran : la vue montrée, ce qui s'y tape. L'app décide de la suite ([`Order::Step`]) et change la vue ;
//! ici, seulement ce qui ne regarde que l'écran : montrer le mot de passe, déplier un détail, un chiffre de plus.

use super::{Mode, Order, Ui, bloc};
use crate::cristal::{NONE, Window};
use crate::vues::Place as Device;
use crate::vues::parcours::{Form, Page, Size, View, page};
use kybernow_rules::block::Place;

#[derive(Clone, Debug, Default)]
pub struct Journey {
    pub view: View,
    pub form: Form,
    /// Les ordinateurs montrés, et depuis quand.
    shown: Vec<String>,
    since: f64,
}

/// Le temps de voir qu'une page, ou sa liste, vient de changer : un clic parti avant n'y choisit rien.
pub(super) const GUARD: f64 = 500.0;

fn ids(f: &Form) -> Vec<String> {
    f.found.iter().map(|c| c.id.clone()).collect()
}

impl Ui {
    /// Montre une vue. `back` : on revient en arrière, le contenu entre de la gauche.
    pub fn show_step(&mut self, view: View, form: Form, back: bool) {
        let from = self.journey.is_some().then(|| self.body.clone());
        self.close_all();
        let shown = ids(&form);
        // L'accès est accepté, ou la demande échoue.
        if from.is_some() { match view {
            View::A9 | View::D3 => self.sound("key"),
            View::A3 | View::D4 | View::J3 | View::J4 => self.sound("snag"),
            _ => {}
        } }
        self.journey = Some(Journey { view, form, shown, since: self.now });
        self.mode = Mode::Journey;
        self.ghost = from.filter(|_| !self.reduced).map(|b| (b, self.now));
        self.passing = Some((self.now, back));
        // Au bureau, rien n'est choisi d'avance pour qui se sert de la souris ; Entrée reste au bouton principal.
        self.want = (!self.desk() || self.keyboard).then(|| FIRST.into());
        self.light(true);
    }

    /// La vue est là d'emblée, sans passage.
    pub fn still_step(&mut self) {
        (self.ghost, self.passing) = (None, None);
        self.light(false);
    }

    /// Le clavier (ou la télécommande) a servi en dernier : ce qui est choisi se voit.
    pub fn set_keyboard(&mut self, on: bool) {
        self.keyboard = on;
    }

    /// Ce qui se lit a changé, la vue reste.
    pub fn step_form(&mut self) -> Option<&mut Form> {
        self.journey.as_mut().map(|j| &mut j.form)
    }
    pub fn step(&self) -> Option<View> {
        self.journey.as_ref().filter(|_| self.mode == Mode::Journey).map(|j| j.view)
    }
    /// Depuis quand cette page est à l'écran : refaite, elle repart de zéro.
    pub fn step_since(&self) -> Option<f64> {
        self.journey.as_ref().map(|j| j.since)
    }
    /// La même page dit autre chose, sur place. Son geste change de sens : ce qui était parti pour l'ancien attend.
    pub fn reword_step(&mut self, told: Option<crate::vues::parcours::Told>) {
        let now = self.now;
        let Some(j) = self.journey.as_mut().filter(|j| j.form.told != told) else { return };
        let acts = |t: &Option<crate::vues::parcours::Told>| t.iter().flat_map(|t| &t.acts).map(|a| (a.act, a.label.clone())).collect::<Vec<_>>();
        if acts(&j.form.told) != acts(&told) { j.since = now }
        j.form.told = told;
    }
    /// Ce qui a été tapé ne convient pas : l'erreur se lit, et le champ reprend la main.
    pub fn step_failed(&mut self, error: String) {
        let Some(j) = &mut self.journey else { return };
        (j.form.searching, j.form.error) = (false, error);
        self.want = Some(".q-in input,.q-saisie input\n.q-pave .t-it".into());
    }
    /// Le parcours est fini : l'accueil revient.
    pub fn leave_steps(&mut self) {
        if self.journey.take().is_some() {
            self.mode = Mode::Home;
            self.settle();
            self.block.join(320.0);
            self.block.move_to(bloc::home(self.place, self.size, self.wide()), 480.0);
            self.block.beam(0.0, 320.0);
            self.block.set_behind(1.0, 480.0);
            self.want = Some(self.main().into());
        }
    }

    /// La liste a changé : ce qui se choisit attend un peu.
    pub(super) fn watch_list(&mut self) {
        let now = self.now;
        if let Some(j) = &mut self.journey {
            let l = ids(&j.form);
            if l != j.shown { (j.shown, j.since) = (l, now) }
        }
    }

    /// Vrai : ce choix arrive trop tôt pour avoir été voulu. Un retour passe toujours.
    pub(super) fn too_soon(&self, name: &str, value: &str) -> bool {
        self.journey.as_ref().is_some_and(|j| {
            let picks = match j.view {
                View::A1 | View::V1 | View::B3 => !matches!(name, "retour" | "accueil" | "va"),
                View::A6 => (name, value) == ("va", "a8"),
                // Une session finie ou ratée : reprendre la main, ou recommencer, se choisit après l'avoir lu.
                // Refusé ou expiré : un nouveau code se demande de même.
                _ => matches!(name, "relier" | "reprendreici" | "revenir" | "redemande" | "joindre" | "nouveaucode") || (name, value) == ("va", "a2"),
            };
            picks && self.now - j.since < GUARD
        })
    }

    pub(super) fn step_page(&self) -> Option<Page> {
        self.journey.as_ref().map(|j| page(j.view, &j.form, self.place))
    }

    /// La lumière du bloc suit la vue. `glide` : il rejoint sa place en glissant.
    pub(super) fn light(&mut self, glide: bool) {
        let Some(p) = self.step_page() else { return };
        let s = p.scene;
        self.block.set_behind(if s.picture { 1.0 } else { 0.0 }, if glide { 480.0 } else { 0.0 });
        let (x, y, side) = match (self.place == Device::Desk, s.size) {
            (true, Size::Small) => (232.0, 404.0, 300.0),
            (true, _) => (296.0, 404.0, 400.0),
            (false, Size::Small) => (400.0, 548.0, 480.0),
            (false, _) => (440.0, 548.0, 600.0),
        };
        let place = bloc::inside(self.place, self.size, Place { x, y, side });
        if glide { self.block.move_to(place, 480.0) } else { self.block.set_place(place) }
        self.block.set_life(s.life, if glide { 480.0 } else { 0.0 });
        self.block.lean_to(0.0, 0.0, false);
        if let Some(j) = self.journey.as_ref().filter(|j| j.view == View::C1) {
            self.block.step(j.form.steps.at as u32 + 1, 3);
            return;
        }
        // Le bloc entrouvert de la bienvenue se rejoint en la quittant.
        if s.open > 0.0 { self.block.pose(s.beam, s.open) } else {
            self.block.join(if glide { 480.0 } else { 0.0 });
            self.block.beam(s.beam, if glide { 480.0 } else { 0.0 }) }
    }

    /// Vrai : l'app n'a rien à faire.
    pub(super) fn step_act(&mut self, name: &str, value: &str) -> bool {
        let Some(j) = &mut self.journey else { return true };
        match name {
            "champ" => {}
            "voir" => j.form.reveal = !j.form.reveal,
            "det" => j.form.detail = !j.form.detail,
            "chiffre" => {
                j.form.error.clear();
                if value == "<" { j.form.code.pop(); } else if j.form.code.len() < 6 { j.form.code.push_str(value) }
                if j.form.code.len() == 6 { self.want = Some("[data-a=joinok]".into()) }
                self.orders.push(Order::Typed("code"));
            }
            "qual" => j.form.quality = value.parse().unwrap_or(0),
            _ => return false,
        }
        self.sound("notch");
        true
    }

    /// Le champ où l'on tape.
    pub(super) fn step_field(&self, win: &Window) -> Option<String> {
        let n = win.focused();
        (n != NONE && (matches!(self.mode, Mode::Journey | Mode::Lend) || self.on_sheet())).then(|| win.dom.nodes[n].attr("data-ch").map(String::from)).flatten()
    }

    /// Remplit un champ d'un coup : un texte collé, un code lu.
    pub fn fill_step(&mut self, field: &str, text: &str) {
        self.step_text(field, |t| *t = text.to_string());
    }

    /// Ce qu'un champ contient déjà.
    pub(super) fn step_value(&self, field: &str) -> String {
        if self.on_sheet() {
            let e = &self.ps.entry;
            return match field { "id" => &e.id, "nom" => &e.name, "adr" => &e.address, _ => &e.code }.clone();
        }
        if let Some(l) = self.loan.as_ref().filter(|_| self.mode == Mode::Lend).map(|p| &p.loan) {
            return match field { "id" => &l.login, "mdp" => &l.password, "adr" => &l.address, _ => &l.typed }.clone();
        }
        let Some(f) = self.journey.as_ref().map(|j| &j.form) else { return String::new() };
        match field { "u" => &f.user, "p" => &f.password, "adr" => &f.address, "lien" => &f.link, "rel" => &f.relay, "prenom" => &f.first_name, "code" => &f.code, _ => return String::new() }.clone()
    }

    pub(super) fn step_text(&mut self, field: &str, change: impl FnOnce(&mut String)) {
        if self.on_sheet() { return self.console_text(field, change) }
        if self.mode == Mode::Lend { return self.loan_text(field, change) }
        let Some(j) = &mut self.journey else { return };
        self.keyboard = true;
        let f = &mut j.form;
        let (t, name) = match field {
            "u" => (&mut f.user, "u"),
            "p" => (&mut f.password, "p"),
            "adr" => (&mut f.address, "adr"),
            "lien" => (&mut f.link, "lien"),
            "rel" => (&mut f.relay, "rel"),
            "prenom" => (&mut f.first_name, "prenom"),
            "code" => (&mut f.code, "code"),
            _ => return,
        };
        change(t);
        if name == "code" {
            t.retain(|c| c.is_ascii_digit());
            t.truncate(6);
        } else if t.chars().count() > 400 {
            *t = t.chars().take(400).collect();
        }
        f.error.clear();
        f.wrong = false;
        self.orders.push(Order::Typed(name));
    }
}

/// Ce qui prend le foyer en arrivant : le bouton principal, un champ, une ligne, un autre bouton.
pub(super) const FIRST: &str = ".q-col .t-it.pr:not([disabled]),.q-col .bt.pr:not([disabled])\n.q-pave .t-it\n.q-in input,.q-saisie input\n.q-li:not([disabled])\n.q-col .t-it:not([disabled])\n.q-col .bt:not([disabled])";
