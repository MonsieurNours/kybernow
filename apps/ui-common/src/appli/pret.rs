//! Le prêt à l'écran : la vue montrée, ce qui s'y tape, et ce qui se demande à l'app ([`LoanAsk`]). L'app décide de la
//! suite, sauf ce qui ne regarde que l'écran : ouvrir ou fermer une fenêtre, choisir une app du lanceur, confirmer.

use super::parcours::GUARD;
use super::{Mode, Order, Ui, bloc};
use crate::cristal::{Html, NONE, Window};
use crate::vues::Place as Device;
use crate::vues::consoles::digits;
use crate::vues::dispo::{Fonction, has};
use crate::vues::pret::{self as vue, Loan, Shown, View};
use kybernow_rules::block::Place;

/// Ce que l'écran demande à l'app pour un prêt.
#[derive(Clone, Debug, PartialEq)]
pub enum LoanAsk {
    // L'ami.
    /// Emprunter avec le compte que l'hôte a donné. `remember` : garder le mot de passe.
    Borrow { login: String, password: String, remember: bool },
    /// Demander à l'hôte, qui s'en sert ; ne plus attendre.
    Ask,
    StopAsking,
    /// Rejoindre avec un code de prêt.
    Join { code: String },
    /// Garder l'ordinateur d'un lien reçu, d'une adresse, d'une invitation.
    Keep,
    Add { address: String, login: String, password: String },
    Invitation { password: String },
    /// Regarder cet écran ; ne plus regarder.
    Watch { screen: usize },
    StopWatching,
    /// Ouvrir une app permise.
    Open { app: String },
    GiveBack,
    /// Revenir après une coupure.
    ComeBack,
    // L'hôte.
    /// « Prêter l'ordinateur » vient de s'ouvrir.
    Prepare,
    /// `duration` : 1 h, 2 h, 4 h, sans limite ; `own_steam` : le compte Steam de l'hôte.
    Create { duration: usize, own_steam: bool },
    CancelCode,
    CopyLink,
    Accept,
    Decline,
    /// Le créneau est annoncé : compris, ou pas cette fois.
    SlotSeen,
    NotThisTime,
    TakeBack,
    TakeBackNow,
    Connect,
    Wake,
    /// L'avis ou la fin a été lu, la fenêtre s'est fermée.
    Close,
    /// Envoyer le journal de l'app : la connexion n'a pas abouti.
    Log,
}

#[derive(Clone, Debug, Default)]
pub struct LoanPage {
    pub view: View,
    pub loan: Loan,
    /// La vue est là depuis, avec cette demande.
    since: f64,
    request: String,
}

/// Le temps de lire « Bonne partie » avant l'image.
pub(super) const WELCOME: f64 = 1500.0;

const FIRST: &str = ".h-dia input,.h-dia .bt:not([disabled])\n.h-ui .bt.pr:not([disabled])\n.h-ecs button\n.h-ui .bt:not([disabled])";

impl Ui {
    /// Montre un moment du prêt. Le même moment : ce qui se lit a changé, rien ne bouge.
    pub fn show_loan(&mut self, view: View, loan: Loan) {
        // Le lanceur est dans l'image, tant que la Station le montre elle-même.
        let view = if view == View::Launcher && !has(Fonction::Lanceur) { View::Playing } else { view };
        let before = self.loan.as_ref().filter(|_| self.mode == Mode::Lend).map(|p| (p.view, p.since));
        let same = before.is_some_and(|b| b.0 == view);
        let picture = loan.picture.clone();
        let request = if same { self.loan.as_ref().map(|p| p.request.clone()).unwrap_or_default() } else { loan.request.clone() };
        self.loan = Some(LoanPage { view, loan, since: if same { before.unwrap().1 } else { self.now }, request });
        if same { return }
        // Une demande arrive ; l'accès est accepté ; ce que l'on a demandé échoue.
        let waited = before.is_some_and(|b| b.0 == View::Waiting);
        match view {
            View::Request | View::Slot | View::NoticeRequest | View::NoticeSlot => self.sound("knock"),
            View::Preparing | View::Arriving if waited => self.sound("key"),
            View::Declined | View::Silent | View::Cancelled | View::Dropped => self.sound("snag"),
            _ => {}
        }
        self.close_all();
        self.journey = None;
        self.ps.playing = false;
        self.mode = Mode::Lend;
        // Une fenêtre s'ouvre ou se ferme sur la même page : la page, elle, ne bouge pas.
        let still = view.full() || before.is_none_or(|b| b.0.dialog() || view.dialog() || b.0.full());
        if still { (self.ghost, self.passing) = (None, None) } else { self.pass((view as u8) < before.map_or(0, |b| b.0 as u8)) }
        let list = view == View::Launcher;
        self.want = (list || !self.desk() || self.keyboard || view.dialog()).then(|| if list { self.tile() } else { FIRST.into() });
        // Le bouton « Annuler » d'une arrivée qui dure.
        if view == View::Arriving { self.later(vue::PATIENCE + 1.0, super::Later::Look) }
        if view.over_video() { return }
        if self.block.beam_and_opening().1 > 0.0 { if view != View::Dropped { self.sound("back") } self.block.close(None) }
        self.backdrop = picture;
        self.block.set_look(Default::default(), bloc::tint(self.loan.as_ref().unwrap().loan.tint));
        self.block.set_behind(1.0, 0.0);
        self.block.set_alive(!view.dark());
        self.block.beam(0.0, 0.0);
        self.block.lean_to(0.0, 0.0, false);
        let to = self.loan_place();
        if before.is_some_and(|b| !b.0.full()) { self.block.move_to(to, 480.0) } else { self.block.set_place(to) }
    }

    pub(super) fn loan_place(&self) -> Place {
        if self.desk() { return bloc::inside(self.place, self.size, Place { x: 296.0, y: 330.0, side: 420.0 }) }
        let z = vue::scale(self.place, self.size) as f64;
        Place { x: 300.0 * z, y: 300.0 * z, side: 390.0 * z }
    }

    /// Ce qui se lit a changé, la vue reste.
    pub fn loan_mut(&mut self) -> Option<&mut Loan> {
        self.loan.as_mut().map(|p| &mut p.loan)
    }
    pub fn loan_view(&self) -> Option<View> {
        self.loan.as_ref().filter(|_| self.mode == Mode::Lend).map(|p| p.view)
    }
    /// Montre la page du prêt, ou la met à jour : ce que l'on tape et ce que l'on a choisi restent. `told` : le refus déjà dit.
    pub fn follow_loan(&mut self, v: View, mut l: Loan, told: &mut Option<String>) {
        let refused = matches!(v, View::Password | View::Add | View::Invitation).then(|| l.told.take()).flatten().filter(|_| !l.busy);
        if self.loan_view() != Some(v) {
            *told = None;
            self.show_loan(v, l);
        } else if let Some(o) = self.loan_mut() {
            // Une seconde comptée d'un côté ou de l'autre ne fait pas sauter le décompte.
            if v == View::Request && o.request == l.request || o.ends.zip(l.ends).is_some_and(|(a, b)| (b - a).abs() < 2000.0) { l.ends = o.ends }
            if v == View::Add && o.near.is_empty() && o.address.is_empty() { o.address = l.address.clone() }
            *o = Loan {
                login: std::mem::take(&mut o.login),
                password: std::mem::take(&mut o.password),
                address: std::mem::take(&mut o.address),
                reveal: o.reveal,
                remember: o.remember,
                duration: if o.duration == o.proposed { l.proposed } else { o.duration },
                steam: o.steam,
                wrong: o.wrong,
                told: if l.told.is_some() { l.told.take() } else { o.told.take() },
                ready: o.ready,
                ..l
            };
            if o.busy { *told = None }
        }
        if refused.is_some() && refused != *told {
            *told = refused.clone();
            self.loan_wrong(refused);
        }
    }

    /// Ce qui a été tapé est refusé. `said` : la phrase du cœur, à la place de celle de la vue.
    pub fn loan_wrong(&mut self, said: Option<String>) {
        let Some(l) = self.loan_mut() else { return };
        (l.wrong, l.busy, l.told) = (true, false, said);
        self.sound("snag");
        self.want = Some(".h-mdp input\n.h-dia input".into());
    }
    /// La première image de l'emprunt est là : on souhaite une bonne partie, puis la session a l'écran.
    pub fn loan_ready(&mut self) {
        let Some(l) = self.loan_mut() else { return };
        l.ready = true;
        self.sound("pass");
        self.later(if self.reduced { 500.0 } else { WELCOME }, super::Later::Session);
    }
    /// Le prêt n'a plus rien à montrer : la session garde l'écran, ou l'accueil revient.
    pub fn leave_loan(&mut self) {
        let Some(p) = self.loan.take() else { return };
        if self.mode != Mode::Lend { return }
        self.loan_held = false;
        if p.view.over_video() { self.mode = Mode::Session } else { self.go_home() }
    }

    /// Une autre demande a pris la place de la première : ses réponses attendent un peu, elles aussi.
    pub(super) fn watch_loan(&mut self) {
        let now = self.now;
        if let Some(p) = self.loan.as_mut().filter(|p| p.request != p.loan.request) { (p.request, p.since) = (p.loan.request.clone(), now) }
    }

    fn lend(&mut self, a: LoanAsk) {
        self.orders.push(Order::Lend(a));
    }
    fn show_moment(&mut self, v: View) {
        let Some(mut l) = self.loan.as_ref().map(|p| p.loan.clone()) else { return };
        (l.wrong, l.reveal, l.told) = (false, false, None);
        self.show_loan(v, l);
    }

    /// Une commande du prêt venue d'ailleurs que de l'écran : le menu de la session demande à rendre l'ordinateur.
    pub fn loan_ask(&mut self, name: &str) {
        self.loan_act(name, "");
    }

    /// Vrai : la commande était pour le prêt.
    pub(super) fn loan_act(&mut self, name: &str, value: &str) -> bool {
        if self.mode != Mode::Lend || self.top().is_some() { return false }
        let Some(p) = &mut self.loan else { return false };
        let v = p.view;
        let l = &mut p.loan;
        let i = value.parse::<usize>().unwrap_or(0);
        // Une demande arrive sans prévenir : un appui déjà parti n'y répond pas.
        // « Revenir », après un prêt coupé : l'appui était pour le jeu.
        if name == "revenir" && self.now < p.since + GUARD { return true }
        if matches!(v, View::Request | View::Slot | View::NoticeRequest | View::NoticeSlot) && self.now < p.since + GUARD { return true }
        match name {
            "champ" => {}
            "station" => if let Some(n) = l.near.get(i) { (l.address, l.wrong, l.told) = (n.1.clone(), false, None); self.sound("notch") },
            "oeil" => { l.reveal = !l.reveal; self.sound("notch") }
            "retenir" => { l.remember = !l.remember; self.sound("notch") }
            "duree" => { l.duration = i; self.sound("notch") }
            "steam" => { l.steam = i; self.sound("notch") }
            // L'ami
            "emprunter" if l.password.is_empty() || !l.remember => self.show_moment(View::Password),
            "emprunter" | "mdpok" => {
                l.busy = true;
                let a = LoanAsk::Borrow { login: l.login.trim().into(), password: l.password.clone(), remember: l.remember };
                self.lend(a)
            }
            "demander" => self.lend(LoanAsk::Ask),
            "annuler" => self.lend(LoanAsk::StopAsking),
            "codeok" => {
                let code = digits(&l.typed);
                if code.len() < 6 { self.want = Some(FIRST.into()); return true }
                l.busy = true;
                self.lend(LoanAsk::Join { code })
            }
            "ajoute" => {
                l.busy = true;
                let a = if v == View::Add { LoanAsk::Add { address: l.address.trim().into(), login: l.login.trim().into(), password: l.password.clone() } } else { LoanAsk::Keep };
                self.lend(a)
            }
            "invok" => {
                if l.password.chars().filter(|c| c.is_alphanumeric()).count() < 12 { self.loan_wrong(None); return true }
                l.busy = true;
                let password = l.password.clone();
                self.lend(LoanAsk::Invitation { password })
            }
            "ecran" => { l.screen = i; self.sound("notch"); self.lend(LoanAsk::Watch { screen: i }) }
            "arreter" => self.lend(LoanAsk::StopWatching),
            "lance" => {
                let Some(app) = l.apps.get(i).map(|a| a.title.id.clone()) else { return true };
                (l.at, l.opening) = (i, true);
                self.sound("notch");
                self.lend(LoanAsk::Open { app })
            }
            "rendre" => { l.sure = true; p.since = self.now; self.want = Some(FIRST.into()); self.sound("notch") }
            "garder" => { l.sure = false; self.want = Some(self.tile()) }
            "ouirendre" => self.lend(LoanAsk::GiveBack),
            "journal" => self.lend(LoanAsk::Log),
            "revenir" => { l.busy = true; self.lend(LoanAsk::ComeBack) }
            // L'hôte
            "preter" => { self.lend(LoanAsk::Prepare); self.show_moment(View::NewCode) }
            "creer" => { l.busy = true; let a = LoanAsk::Create { duration: l.duration, own_steam: l.steam == 1 }; self.lend(a) }
            "annulercode" => { self.lend(LoanAsk::CancelCode); self.show_moment(View::Home) }
            "copier" => { l.copied = true; self.sound("notch"); self.lend(LoanAsk::CopyLink) }
            "accepter" => self.lend(LoanAsk::Accept),
            "refuser" => self.lend(LoanAsk::Decline),
            "compris" => {
                self.lend(if v == View::NoticeCancelled { LoanAsk::Close } else { LoanAsk::SlotSeen });
                if v.over_video() { self.leave_loan() } else { self.show_moment(View::Home) }
            }
            "pasfois" => self.lend(LoanAsk::NotThisTime),
            "reprendre" => self.lend(LoanAsk::TakeBack),
            "toutdesuite" => self.lend(LoanAsk::TakeBackNow),
            "connecter" => self.lend(LoanAsk::Connect),
            "reveiller" => self.lend(LoanAsk::Wake),
            "fermer" => {
                self.lend(LoanAsk::Close);
                match v {
                    View::Password | View::Declined | View::Silent | View::Cancelled => self.show_moment(View::Free),
                    View::NewCode | View::HasCode | View::Request | View::Slot => self.show_moment(View::Home),
                    _ => self.leave_loan(),
                }
            }
            _ => return false,
        }
        true
    }

    /// Échap, Retour, B.
    pub(super) fn loan_back(&mut self) -> bool {
        let Some(v) = self.loan_view().filter(|_| self.top().is_none()) else { return false };
        let sure = self.loan.as_ref().is_some_and(|p| p.loan.sure);
        match v {
            View::Launcher if sure => { self.loan_act("garder", ""); }
            View::Launcher => { self.loan_act("rendre", ""); }
            View::Arriving if self.loan.as_ref().is_some_and(|p| !p.loan.ready) => { self.loan_act("annuler", ""); }
            View::Waiting | View::Preparing => { self.loan_act("annuler", ""); }
            // Une demande et un créneau attendent une vraie réponse ; une image, une arrivée ne se quittent pas ainsi.
            View::Request | View::Slot | View::NoticeRequest | View::NoticeSlot | View::Playing | View::Arriving => {}
            View::Watching => { self.loan_act("arreter", ""); }
            View::NoticeCancelled => { self.loan_act("compris", ""); }
            _ if v.dialog() || v.full() || self.place != Device::Desk => { self.loan_act("fermer", ""); }
            _ => {}
        }
        true
    }

    /// La tuile choisie du lanceur.
    fn tile(&self) -> String {
        format!(".h-tu[data-v=\"{}\"]\n.h-lan footer .bt", self.loan.as_ref().map_or(0, |p| p.loan.at))
    }
    /// Les flèches du lanceur : d'une app à l'autre, et vers « Rendre l'ordinateur ». Vrai : c'était pour lui.
    pub(super) fn walk_launcher(&mut self, dx: i32, dy: i32, win: &mut Window) -> bool {
        let Some(p) = self.loan.as_mut().filter(|p| p.view == View::Launcher && !p.loan.opening) else { return false };
        let here = win.focused();
        if p.loan.sure {
            let l = win.all(".h-dia .bt", 0);
            let i = l.iter().position(|n| *n == here).unwrap_or(0);
            // D'un bouton à l'autre, sans tourner en rond.
            if let Some(n) = l.get(i.saturating_add_signed((dx + dy) as isize).min(l.len().saturating_sub(1))).filter(|n| **n != here) { win.set_focus(*n, true) } else { return true }
        } else if dy > 0 {
            let n = win.find(".h-lan footer .bt");
            if n != NONE { win.set_focus(n, true) }
        } else if dy < 0 || win.act(here).is_none_or(|a| a.0 != "lance") {
            self.want = Some(self.tile())
        } else {
            p.loan.at = p.loan.at.saturating_add_signed(dx as isize).min(p.loan.apps.len().saturating_sub(1));
            self.want = Some(self.tile())
        }
        self.sound("notch");
        true
    }
    /// L'app survolée du lanceur est choisie.
    pub(super) fn hover_launcher(&mut self, win: &Window) {
        let i = win.act(win.hovered()).filter(|a| a.0 == "lance").and_then(|a| a.1.parse().ok());
        if let (Some(i), Some(p)) = (i, self.loan.as_mut().filter(|p| p.view == View::Launcher && !p.loan.sure && !p.loan.opening)) && p.loan.at != i {
            p.loan.at = i;
            self.want = Some(self.tile());
        }
    }

    pub(super) fn loan_text(&mut self, field: &str, change: impl FnOnce(&mut String)) {
        let Some(l) = self.loan_mut() else { return };
        let t = match field { "id" => &mut l.login, "mdp" => &mut l.password, "adr" => &mut l.address, "code" => &mut l.typed, _ => return };
        change(t);
        if field == "code" {
            t.retain(|c| c.is_ascii_digit());
            t.truncate(6);
        } else if t.chars().count() > 400 {
            *t = t.chars().take(400).collect();
        }
        (l.wrong, l.told) = (false, None);
        self.keyboard = true;
    }

    /// Quand ce qui se décompte à l'écran finit.
    pub(super) fn counting(&self) -> Option<f64> {
        if self.on_sheet() { return self.ps.ends.filter(|e| *e > self.now) }
        self.loan.as_ref().filter(|_| self.mode == Mode::Lend).and_then(|p| p.loan.ends).filter(|e| *e > self.now)
    }

    fn loan_shown(&self) -> Option<(Shown, &Loan)> {
        self.loan.as_ref().map(|p| (Shown { view: p.view, now: self.now, since: p.since, place: self.place, pad: self.pad }, &p.loan))
    }
    pub(super) fn loan_body(&self) -> Html {
        self.loan_shown().map_or(Html::default(), |(s, l)| vue::inner(s, l))
    }
    /// `over` : les commandes de la session, quand la vue est posée sur elle.
    pub(super) fn loan_stage(&self, open: bool, body: Html, over: Option<Html>) -> Html {
        self.loan_shown().map_or(Html::default(), |(s, _)| vue::stage(s, self.dark, self.size, if self.desk() { bloc::margin(self.place, self.size) } else { (0.0, 0.0) }, open, body, over.or_else(|| self.typing_html())))
    }
}
