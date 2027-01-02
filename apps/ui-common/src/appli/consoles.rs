//! Les consoles PlayStation à l'écran : la page d'une console, sa connexion, ses réglages, et les feuilles qui s'ouvrent
//! par-dessus (associer, comptes, envoyer, recevoir). Ce qui se sait est dans [`World::playstation`] ; ce qui se demande
//! part en [`ConsoleAsk`] ; l'app répond par [`Ui::signed_in`], [`Ui::paired`], [`Ui::sent`], [`Ui::receiving`]…

use super::{Kind, Mode, Order, Ui, bloc};
use crate::cristal::{Html, Id, NONE, Window};
use crate::textes::{tx, txv};
use crate::vues::accueil::{Layer, Steps as Shown};
use crate::vues::consoles::{self as vue, Console, Consoles, Entry, Near, Power, Sheet, Snag};
use crate::vues::consoles_reglages::{self as reglages, BUTTONS, Look, Prefs, Section, range_of};
use crate::vues::pret::clock;
use crate::vues::{Place as Device, Tint};
use kybernow_rules::block::{Place, Shape};
use kybernow_rules::steps::Route;

/// Ce que l'écran demande à l'app pour une console. `console`, `account` : leurs identifiants.
#[derive(Clone, Debug, PartialEq)]
pub enum ConsoleAsk {
    /// Une partie avec ce compte, en réveillant la console s'il le faut. La suite : [`Ui::stage`], [`Ui::first_image`].
    Play { console: String, account: String },
    /// La chercher de nouveau.
    Search { console: String },
    /// Le compte de la prochaine partie.
    Account { console: String, account: String },
    Hdr { console: String, on: bool },
    /// Ses réglages ont changé : les nouveaux sont dans [`World::playstation`].
    ///
    /// [`World::playstation`]: super::World::playstation
    Prefs { console: String },
    /// La prochaine touche, ou le prochain bouton de la souris, est pour cette action ([`Ui::heard`]).
    Listen { console: String, button: &'static str, at: usize },
    StopListening,
    DefaultKeys { console: String },
    /// Ouvrir la page de Sony ; puis l'adresse où elle a mené, collée ici.
    SignIn,
    SignedInAt { address: String },
    /// Un compte saisi à la main.
    ByHand { id: String, name: String },
    Pair { console: String, account: String, code: String },
    Rename { account: String, name: String },
    RemoveAccount { account: String },
    /// Ne plus jouer sur cette console avec ce compte ; ou l'oublier.
    Unpair { console: String, account: String },
    Forget { console: String },
    /// La liste, ou « Envoyer », est ouverte : tenir à jour les consoles et les appareils du réseau. Faux : c'est fini.
    Look(bool),
    Send { device: String, code: String },
    /// Attendre un envoi : l'app donne le code ([`Ui::receiving`]). Faux : ne plus attendre.
    Receive(bool),
    /// Essayer la manette.
    TryPad,
}

/// La page montrée.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum At {
    #[default]
    Home,
    Joining,
    /// La partie est finie ; vrai : la console se met en veille.
    Over(bool),
    Settings,
}

#[derive(Clone, Debug, Default)]
pub struct ConsolePage {
    /// La console montrée.
    pub console: String,
    pub at: At,
    /// Une connexion ou une partie sur cette console est en cours.
    pub playing: bool,
    asleep: bool,
    searching: bool,
    pub sheet: Sheet,
    pub entry: Entry,
    /// Le compte choisi pour l'association ; à « Envoyer », l'appareil.
    pub account: String,
    look: Look,
    /// La feuille vient de changer.
    change: Option<(f64, bool)>,
    /// Le code affiché vaut jusque-là.
    pub ends: Option<f64>,
    /// Le curseur que l'on tire.
    pub(super) drag: Option<String>,
}

const FIRST: &str = ".sf .q-pave .t-it\n.sf .g-dr input,.sf .g-dr .bt.pr:not([disabled]),.sf .g-dr .sf-li,.sf .g-cp input,.sf .g-cp .bt:not([disabled]),.sf .g-cp .sf-li\n.sf .bt:not([disabled])";
const HOME: &str = ".l-act .bt:not([disabled])\n.g-tl .t-it";

impl Ui {
    pub fn consoles(&self) -> &Consoles {
        &self.world.playstation
    }
    pub fn console(&self) -> Option<&Console> {
        let id = &self.ps.console;
        self.world.playstation.list.iter().find(|c| c.id == *id)
    }
    fn console_mut(&mut self) -> Option<&mut Console> {
        let id = &self.ps.console;
        self.world.playstation.list.iter_mut().find(|c| c.id == *id)
    }

    /// Montre une console.
    pub fn show_console(&mut self, id: &str) {
        self.close_all();
        (self.journey, self.loan) = (None, None);
        self.ps = ConsolePage { console: id.into(), ..ConsolePage::default() };
        (self.mode, self.entered) = (Mode::Console, Some(self.now));
        self.settle_console(!self.reduced);
        // Au bureau, rien n'est choisi d'avance.
        self.want = (!self.desk()).then(|| HOME.into());
    }

    /// Comptes et consoles, ou une autre feuille, par-dessus ce qui est montré.
    pub fn open_consoles(&mut self, s: Sheet) {
        self.show_sheet(s, false);
    }

    /// La feuille ouverte.
    pub fn console_sheet(&self) -> Option<Sheet> {
        self.on_sheet().then_some(self.ps.sheet)
    }
    pub fn close_consoles(&mut self) {
        for k in [Kind::Sheet, Kind::Player] { if self.top() == Some(k) { self.close(k) } }
    }
    /// « Réessayer » attend une réponse.
    pub fn console_searching(&self) -> bool {
        self.ps.searching
    }
    /// Les réglages se ferment.
    pub fn close_console_settings(&mut self) {
        if self.ps.at == At::Settings { self.console_act("accueil", ""); }
    }
    /// La connexion n'aura pas lieu : la console revient, sans rien dire.
    pub fn console_left(&mut self) {
        self.leave_joining();
    }

    /// Les réglages de la console montrée, à cette rubrique, sans passage.
    pub fn open_console_settings(&mut self, section: &str) {
        (self.ps.at, self.ps.look) = (At::Settings, Look { section: Section::of(section), ..Look::default() });
    }
    /// Ce que l'app peut préparer avant d'ouvrir une feuille.
    pub fn console_page(&mut self) -> &mut ConsolePage {
        &mut self.ps
    }

    /// La stèle, à sa place, et sa dernière image derrière elle.
    pub(super) fn settle_console(&mut self, glide: bool) {
        let Some(c) = self.console() else { return };
        let (dark, picture) = (c.power.dark() && c.power != Power::Searching, c.picture.clone());
        self.block.set_look(Shape::Stele, bloc::tint(Tint::Rubis));
        self.block.set_alive(!dark);
        self.block.set_behind(1.0, 0.0);
        self.backdrop = picture;
        let to = self.stele();
        if glide { self.block.move_to(to, 480.0) } else { self.block.set_place(to) }
    }
    pub(super) fn stele(&self) -> Place {
        let p = if self.place == Device::Desk { Place { x: 300.0, y: 340.0, side: 430.0 } } else { Place { x: 480.0, y: 500.0, side: 640.0 } };
        bloc::inside(self.place, self.size, p)
    }

    pub(super) fn route(&self) -> Route {
        if !self.ps.playing { Route::Computer } else if self.ps.asleep { Route::ConsoleAsleep } else { Route::Console }
    }
    /// La page d'une console a l'écran, ou sa connexion.
    pub(super) fn on_console(&self) -> bool {
        self.mode == Mode::Console || self.ps.playing && self.mode == Mode::Connecting
    }
    /// Une feuille des consoles est au-dessus.
    pub(super) fn on_sheet(&self) -> bool {
        self.top() == Some(Kind::Sheet)
    }

    // MARK: Ce que l'app rapporte

    /// Une partie lancée ailleurs que sur cet écran.
    pub fn joining_console(&mut self, id: &str) {
        let asleep = self.world.playstation.list.iter().any(|c| c.id == id && c.power == Power::Rest);
        self.close_all();
        self.journey = None;
        self.ps = ConsolePage { console: id.into(), playing: true, asleep, at: At::Joining, ..ConsolePage::default() };
        self.settle_console(false);
        self.block.set_alive(true);
        self.start_steps();
    }

    /// La partie est finie. `rest` : la console se met en veille.
    pub fn console_over(&mut self, rest: bool) {
        self.block.close(Some(self.stele()));
        self.sound("back");
        (self.mode, self.ps.playing, self.ps.at) = (Mode::Console, false, At::Over(rest));
        if rest { self.block.set_alive(false) }
        self.want = Some(HOME.into());
    }

    /// La connexion n'a pas abouti : la page de la console revient, et dit pourquoi.
    pub fn console_failed(&mut self, text: String) {
        self.sound("snag");
        self.leave_joining();
        if let Some(c) = self.console_mut() { c.said = Some(text) }
    }
    pub(super) fn leave_joining(&mut self) {
        self.block.close(Some(self.stele()));
        (self.mode, self.ps.playing, self.ps.at) = (Mode::Console, false, At::Home);
        self.settle_console(true);
        self.want = Some(HOME.into());
    }

    /// Le compte Sony est connu (son identifiant dans l'app, son nom), ou n'a pas pu être lu.
    pub fn signed_in(&mut self, account: Result<(String, String), Snag>) {
        self.ps.entry.busy = false;
        match account {
            Ok((id, name)) => {
                (self.ps.account, self.ps.entry.account) = (id, name);
                self.sound("key");
                self.show_sheet(if self.ps.console.is_empty() { Sheet::List } else { Sheet::Code }, false)
            }
            Err(s) => { self.ps.entry.snag = Some(s); self.sound("snag"); if self.ps.sheet != Sheet::Wait || !self.world.playstation.browser { self.show_sheet(Sheet::SignIn, true) } }
        }
    }

    /// L'association est faite, ou non. `None` : la console refuse ce compte.
    pub fn paired(&mut self, r: Result<(), Option<Snag>>) {
        self.ps.entry.busy = false;
        match r {
            Ok(()) => { self.sound("key"); self.show_sheet(Sheet::Paired, false) }
            Err(None) => self.show_sheet(Sheet::Refused, false),
            Err(s) => { self.ps.entry.snag = s; self.sound("snag"); self.want = Some(FIRST.into()) }
        }
    }

    pub fn sent(&mut self, r: Result<(), Snag>) {
        self.ps.entry.busy = false;
        match r {
            Ok(()) => self.show_sheet(Sheet::Sent, false),
            Err(s) => { self.ps.entry.snag = Some(s); self.sound("snag"); self.want = Some(FIRST.into()) }
        }
    }

    /// Le code de cet appareil, et combien de temps il vaut ; `None` : il a expiré.
    pub fn receiving(&mut self, code: Option<(String, f64)>) {
        self.ps.ends = Some(code.as_ref().map_or(self.now, |c| self.now + c.1));
        self.ps.entry.shown = code.map_or(String::new(), |c| c.0);
    }
    /// Reçu : combien de comptes et de consoles, et la première qui est prête (identifiant, nom).
    pub fn received(&mut self, accounts: usize, consoles: usize, ready: Option<(String, String)>) {
        self.ps.entry.got = (accounts, consoles);
        if let Some((id, name)) = ready { (self.ps.console, self.ps.entry.ready) = (id, name) }
        self.sound("key");
        self.show_sheet(Sheet::Received, false);
    }

    /// L'action qui attend sa touche ([`BUTTONS`]) et sa place. L'app prend alors la prochaine touche elle-même.
    pub fn listening(&self) -> Option<(&'static str, usize)> {
        self.ps.look.listening.map(|(b, n)| (BUTTONS[b].id, n))
    }
    /// La touche est prise : ses nouveaux réglages sont dans [`super::World::playstation`]. `moved` : elle servait à autre
    /// chose, sous ce nom et pour ce bouton.
    pub fn heard(&mut self, moved: Option<(String, &str)>) {
        self.ps.look.listening = None;
        self.sound("notch");
        if let Some((key, button)) = moved && let Some(b) = BUTTONS.iter().find(|b| b.id == button) {
            self.say("clavier2", txv("games.settings.wasOnItHasMoved", &[("t", &key), ("x", b.name())]));
        }
    }
    /// Un bouton du clavier est enfoncé pendant que ses touches sont à l'écran : il s'allume sur le dessin.
    pub fn aim_button(&mut self, button: &str) {
        if self.ps.at == At::Settings { self.ps.look.aimed = BUTTONS.iter().position(|b| b.id == button) }
    }

    // MARK: Ce qui est demandé

    fn ask_console(&mut self, a: ConsoleAsk) {
        self.orders.push(Order::Console(a));
    }

    /// Une feuille prend la place de l'autre, ou s'ouvre. `back` : on revient.
    pub(super) fn show_sheet(&mut self, s: Sheet, back: bool) {
        let look = |s: Sheet| matches!(s, Sheet::List | Sheet::Send | Sheet::SendCode);
        let open = self.on_sheet();
        let was = self.ps.sheet;
        if open && was == Sheet::Receive && s != Sheet::Receive { self.ask_console(ConsoleAsk::Receive(false)) }
        if look(s) != (open && look(was)) { self.ask_console(ConsoleAsk::Look(look(s))) }
        self.ps.sheet = s;
        if open { self.ps.change = Some((self.now, back)) } else {
            self.ps.change = None;
            self.open(Kind::Sheet, "");
        }
        self.want = Some(FIRST.into());
    }
    /// La feuille se ferme : ce qu'elle attendait s'arrête.
    pub(super) fn sheet_closed(&mut self) {
        match self.ps.sheet { Sheet::Receive => self.ask_console(ConsoleAsk::Receive(false)), Sheet::List | Sheet::Send | Sheet::SendCode => self.ask_console(ConsoleAsk::Look(false)), _ => {} }
        self.ps.ends = None;
    }

    fn pair(&mut self) {
        self.ps.entry = Entry::default();
        let n = vue::free_accounts(self.console(), &self.world.playstation).count();
        self.show_sheet(if n > 0 { Sheet::Which } else { Sheet::SignIn }, false);
    }

    fn play(&mut self) {
        let Some(c) = self.console() else { return };
        let (console, account) = (c.id.clone(), c.accounts.get(c.account).map_or(String::new(), |a| a.id.clone()));
        let asleep = c.power == Power::Rest || self.ps.at == At::Over(true);
        self.joining_console(&console);
        self.ps.asleep = asleep;
        self.start_steps();
        if let Some(c) = self.console_mut() { c.said = None }
        self.ask_console(ConsoleAsk::Play { console, account });
    }

    /// Change un réglage de la console montrée, et le dit à l'app.
    fn prefs(&mut self, change: impl FnOnce(&mut Prefs)) {
        let Some(c) = self.console_mut() else { return };
        change(&mut c.prefs);
        let console = c.id.clone();
        self.ask_console(ConsoleAsk::Prefs { console });
        self.sound("notch");
    }

    /// Vrai : la commande était pour une console.
    pub(super) fn console_act(&mut self, name: &str, value: &str) -> bool {
        if self.top().is_some_and(|k| !matches!(k, Kind::Sheet | Kind::Player)) { return false }
        let id = self.ps.console.clone();
        let number = || value.parse::<usize>().unwrap_or(0);
        match name {
            "sfFerme" => return false,
            "champ" => {}
            "jouer" => self.play(),
            "annuler" => self.cancel(),
            "accueil" => {
                let from = self.ps.at;
                self.ps.at = At::Home;
                self.ps.look = Look::default();
                self.settle_console(false);
                if from == At::Settings { self.pass(true) }
                self.want = Some(HOME.into());
            }
            "reessaie" => { self.ps.searching = true; self.ask_console(ConsoleAsk::Search { console: id }) }
            "quel" => { self.open(Kind::Player, "a=quel"); self.want = Some(".sf.menu button".into()) }
            "compte" => { let i = number(); self.close(Kind::Player); self.account(i) }
            "comptesuivant" => if let Some(c) = self.console() { let i = (c.account + 1) % c.accounts.len().max(1); self.account(i) },
            "hdr" => {
                let Some(c) = self.console_mut() else { return true };
                let on = !c.hdr.unwrap_or(false);
                c.hdr = Some(on);
                self.sound("notch");
                self.ask_console(ConsoleAsk::Hdr { console: id, on });
            }
            "pc" => if let Some(i) = self.place_of(value) { self.leave_for(i) },
            "console" => self.show_console(&value.to_string()),
            // Associer
            "associer" => { if self.top() == Some(Kind::Player) { self.close(Kind::Player) } self.pair() }
            "associercelle" => { self.ps.console = value.into(); self.pair() }
            "vaqui" => { self.ps.entry.snag = None; self.show_sheet(Sheet::Which, true) }
            "vasony" => { let back = self.ps.sheet == Sheet::ByHand; self.ps.entry.snag = None; self.show_sheet(Sheet::SignIn, back) }
            "alamain" => self.show_sheet(Sheet::ByHand, false),
            "ajoutcompte" => { (self.ps.entry, self.ps.console) = (Entry::default(), String::new()); self.show_sheet(Sheet::SignIn, false) }
            "prend" => {
                let name = self.world.playstation.accounts.iter().find(|a| a.id == value).map_or(String::new(), |a| a.name.clone());
                self.ps.entry = Entry { account: name, ..Entry::default() };
                self.ps.account = value.into();
                self.show_sheet(Sheet::Code, false);
            }
            "sony" => { self.ps.entry.snag = None; self.ask_console(ConsoleAsk::SignIn); if self.ps.sheet != Sheet::Wait { self.show_sheet(Sheet::Wait, false) } }
            "adrok" => { self.ps.entry.busy = true; let address = self.ps.entry.address.trim().to_string(); self.ask_console(ConsoleAsk::SignedInAt { address }) }
            "mainok" => {
                let (id, name) = (self.ps.entry.id.trim().to_string(), self.ps.entry.name.trim().to_string());
                if id.is_empty() { self.want = Some(FIRST.into()); return true }
                self.ps.entry.busy = true;
                self.ask_console(ConsoleAsk::ByHand { id, name });
            }
            "codeok" => { self.ps.entry.busy = true; let (account, code) = (self.ps.account.clone(), vue::digits(&self.ps.entry.code)); self.ask_console(ConsoleAsk::Pair { console: id, account, code }) }
            "chiffre" => {
                let field = if self.ps.sheet == Sheet::Code { "code" } else { "code6" };
                self.console_text(field, |t| if value == "<" { t.pop(); } else { t.push_str(value) });
                if vue::digits(&self.ps.entry.code).len() == 8 { self.want = Some(".sf .bt.pr".into()) }
                self.sound("notch");
            }
            // Comptes et consoles
            "ajouter" => self.orders.push(Order::Page { name: "ajouter", value: String::new() }),
            "reglagesapp" => self.orders.push(Order::Page { name: "reglages", value: String::new() }),
            "adresse" => self.orders.push(Order::Page { name: "console.adresse", value: String::new() }),
            "liste" => self.show_sheet(Sheet::List, self.on_sheet()),
            "renommer" | "retirecompte" => {
                let next = if name == "renommer" { Sheet::Rename } else { Sheet::Remove };
                let name = self.world.playstation.accounts.iter().find(|a| a.id == value).map_or(String::new(), |a| a.name.clone());
                self.ps.entry = Entry { renamed: value.into(), name, ..Entry::default() };
                self.show_sheet(next, false);
            }
            "renommeok" => {
                let (account, name) = (self.ps.entry.renamed.clone(), self.ps.entry.name.trim().to_string());
                if let Some(a) = self.world.playstation.accounts.iter_mut().find(|a| a.id == account) { a.name.clone_from(&name) }
                self.ask_console(ConsoleAsk::Rename { account, name });
                self.show_sheet(Sheet::List, true);
            }
            "retirecompteok" => {
                let account = self.ps.entry.renamed.clone();
                self.ask_console(ConsoleAsk::RemoveAccount { account });
                self.show_sheet(Sheet::List, true);
            }
            "envoyer" => { let back = self.ps.sheet == Sheet::SendCode; self.ps.entry = Entry::default(); self.show_sheet(Sheet::Send, back) }
            "versa" => {
                let name = self.world.playstation.devices.iter().find(|d| d.id == value).map_or(String::new(), |d| d.name.clone());
                (self.ps.entry, self.ps.account) = (Entry { device: name, ..Entry::default() }, value.into());
                self.show_sheet(Sheet::SendCode, false);
            }
            "envoieok" => { self.ps.entry.busy = true; let (device, code) = (self.ps.account.clone(), vue::digits(&self.ps.entry.code)); self.ask_console(ConsoleAsk::Send { device, code }) }
            "recevoir" => {
                (self.ps.entry, self.ps.ends) = (Entry { alone: !self.on_sheet(), ..Entry::default() }, None);
                self.ask_console(ConsoleAsk::Receive(true));
                if !(self.on_sheet() && self.ps.sheet == Sheet::Receive) { self.show_sheet(Sheet::Receive, false) }
            }
            // Réglages
            // La télé a les siens, avec ceux de l'app.
            "reglages" if self.place != Device::Desk => self.orders.push(Order::Page { name: "console.reglages", value: id }),
            "reglages" => {
                self.ps.at = At::Settings;
                self.ps.look = Look { section: Section::of(value), ..Look::default() };
                self.pass(false);
                self.want = Some(".g-ru[aria-current=true]".into());
            }
            "rub" => {
                let s = Section::of(value);
                if s == self.ps.look.section { return true }
                let back = (s as u8) < self.ps.look.section as u8;
                self.stop_listening();
                self.ps.look = Look { section: s, change: Some((self.now, back)), ..Look::default() };
            }
            "def" => { let v = number(); self.prefs(|p| (p.definition, p.bitrate) = (v, 0)) }
            "hz" => { let v = number(); self.prefs(|p| p.rate = v) }
            "debitauto" => self.prefs(|p| p.bitrate = 0),
            "format" => { let v = number(); self.prefs(|p| p.format = v) }
            "react" => { let v = number(); self.prefs(|p| p.response = v) }
            "bascule" => self.prefs(|p| {
                if value == "agr" && p.stretched { return }
                let v = match value { "plein" => &mut p.full, "agr" => { p.held = None; &mut p.upscale } "souris" => &mut p.mouse_stick, _ => &mut p.invert };
                *v = !*v;
            }),
            "curseur" => {}
            "cle" => {
                let (b, n) = value.split_once('|').map_or((0, 0), |(b, n)| (b.parse().unwrap_or(0), n.parse().unwrap_or(0)));
                (self.ps.look.listening, self.ps.look.aimed) = (Some((b, n)), Some(b));
                self.ask_console(ConsoleAsk::Listen { console: id, button: BUTTONS[b].id, at: n });
            }
            "defaut" => { self.stop_listening(); self.ask_console(ConsoleAsk::DefaultKeys { console: id }); self.say("ok", tx("games.settings.defaultLayout").into()) }
            "essai" => self.ask_console(ConsoleAsk::TryPad),
            "dissocier" => self.ask_console(ConsoleAsk::Unpair { console: id, account: value.into() }),
            "retirer" => { self.ps.look.sure = true; self.want = Some(".g-sur .bt".into()) }
            "retirenon" => { self.ps.look.sure = false; self.want = Some("[data-a=retirer]".into()) }
            "retireoui" => { self.ask_console(ConsoleAsk::Forget { console: id }); self.go_home() }
            _ => return false,
        }
        true
    }

    /// De la console à un ordinateur de la liste.
    fn leave_for(&mut self, i: usize) {
        self.ps = ConsolePage::default();
        self.show(i, None);
        self.want = Some(self.main().into());
    }

    fn account(&mut self, i: usize) {
        let Some(c) = self.console_mut() else { return };
        c.account = i.min(c.accounts.len().saturating_sub(1));
        let (console, account) = (c.id.clone(), c.accounts.get(c.account).map_or(String::new(), |a| a.id.clone()));
        self.ask_console(ConsoleAsk::Account { console, account });
        self.sound("notch");
    }

    pub(super) fn stop_listening(&mut self) {
        if self.ps.look.listening.take().is_some() { self.ask_console(ConsoleAsk::StopListening) }
    }

    /// La console a répondu, ou non, à « Réessayer ».
    pub fn searched(&mut self) {
        self.ps.searching = false;
        self.settle_console(false);
        if let Some(t) = self.console().map(|c| c.power.text().to_string()) { self.say("ok", t) }
    }

    /// Échap, Retour, B. Vrai : c'était pour une console.
    pub(super) fn console_back(&mut self) -> bool {
        if self.mode != Mode::Console || self.top().is_some() { return false }
        if self.ps.look.listening.is_some() { self.stop_listening() } else if self.ps.at == At::Settings || matches!(self.ps.at, At::Over(_)) { self.console_act("accueil", ""); } else if self.place != Device::Desk && let Some((i, _)) = self.near().first() { self.leave_for(*i) }
        true
    }

    // MARK: Champs et curseurs

    pub(super) fn console_text(&mut self, field: &str, change: impl FnOnce(&mut String)) {
        let e = &mut self.ps.entry;
        let t = match field { "id" => &mut e.id, "nom" => &mut e.name, "adr" => &mut e.address, "code" | "code6" => &mut e.code, _ => return };
        change(t);
        if field.starts_with("code") {
            t.retain(|c| c.is_ascii_digit());
            t.truncate(if field == "code" { 8 } else { 6 });
        } else if t.chars().count() > 2000 {
            *t = t.chars().take(2000).collect();
        }
        e.snag = None;
        self.keyboard = true;
    }

    fn slide_to(&mut self, key: &str, v: f32) {
        let (min, max, step) = range_of(key);
        let v = (((v.clamp(min, max) - min) / step).round() * step + min).clamp(min, max);
        let Some(c) = self.console() else { return };
        let before = c.prefs.clone();
        let mut p = before.clone();
        match key { "debit" => p.bitrate = v as u32, "nette" => p.sharp = v as u32, "sens" => p.sensitivity = (v * 10.0).round() / 10.0, "incl" => p.tilt = v as u32, "vib" => p.rumble = v as u32, _ => p.triggers = v as u32 }
        if p != before { self.prefs(|q| *q = p) }
    }
    fn value_of(&self, key: &str) -> f32 {
        let Some(p) = self.console().map(|c| &c.prefs) else { return 0.0 };
        match key { "debit" => p.mbit() as f32, "nette" => p.sharp as f32, "sens" => p.sensitivity, "incl" => p.tilt as f32, "vib" => p.rumble as f32, _ => p.triggers as f32 }
    }
    /// Un curseur suit le pointeur tant qu'il est tenu. `x` : sa place à l'écran, en pixels réels ; `press` : on vient de le prendre.
    pub(super) fn drag(&mut self, x: f32, press: bool, win: &mut Window) {
        if self.mode != Mode::Console || self.top().is_some() { return }
        if press { self.ps.drag = win.act(win.hovered()).filter(|a| a.0 == "curseur").map(|a| a.1) }
        let Some(key) = self.ps.drag.clone() else { return };
        let n = win.find(&format!("input[data-v=\"{key}\"]"));
        if press && n != NONE { win.set_focus(n, false) }
        let Some(r) = win.rect(n) else { return };
        let (min, max, _) = range_of(&key);
        // Le milieu du bouton du curseur va d'un bord à l'autre, moins sa demi-largeur.
        let share = (x / win.screen().k - r[0] - 9.0) / (r[2] - 18.0);
        self.slide_to(&key, min + share.clamp(0.0, 1.0) * (max - min));
    }
    pub(super) fn dropped(&mut self) -> bool {
        self.ps.drag.take().is_some()
    }
    /// Une flèche sur un curseur. Vrai : c'en était un.
    pub(super) fn nudge(&mut self, here: Id, forward: bool, win: &Window) -> bool {
        if here == NONE || self.mode != Mode::Console { return false }
        let Some((a, key)) = win.act(here) else { return false };
        if a != "curseur" { return false }
        let step = range_of(&key).2;
        let v = self.value_of(&key);
        self.slide_to(&key, if forward { v + step } else { v - step });
        true
    }
    /// Survoler une ligne, ou un bouton du dessin, l'allume dans l'autre.
    pub(super) fn aim(&mut self, n: Id, win: &mut Window) {
        if self.mode != Mode::Console || self.ps.at != At::Settings || self.ps.look.section != Section::Controls || self.ps.look.listening.is_some() { return }
        let mut m = n;
        while m != NONE {
            let x = &win.dom.nodes[m];
            if let Some(i) = x.attr("data-k").and_then(|k| k.parse().ok()) { self.ps.look.aimed = Some(i); return }
            if let Some(b) = x.attr("data-b") {
                let i = BUTTONS.iter().position(|x| x.drawn == b);
                self.ps.look.aimed = i;
                let row = i.map_or(NONE, |i| win.find(&format!(".g-lt li[data-k=\"{i}\"]")));
                if row != NONE { win.reveal(row, 80.0, 80.0, Some(self.now)); }
                return;
            }
            m = x.parent;
        }
    }

    // MARK: L'écran

    fn near(&self) -> Vec<Near> {
        self.world.machines.iter().enumerate().filter(|(_, m)| !m.console && !m.door && m.list == 0).take(2).map(|(i, m)| (i, m.card())).collect()
    }

    /// L'intérieur de la page.
    pub(super) fn console_body(&self) -> Html {
        let Some(c) = self.console() else { return Html::default() };
        let all = self.consoles();
        let mode = self.console_mode();
        if self.mode == Mode::Connecting {
            let h = vue::joining(c, self.ps.asleep, &Shown { at: self.step, slow: self.slow, restarting: self.restarting, light: None }, self.place);
            return if self.desk() { vue::frame(mode, h) } else { h };
        }
        vue::frame(mode, match self.ps.at {
            At::Settings => reglages::page(c, &self.ps.look),
            At::Over(rest) => vue::over(rest, self.place),
            _ if self.place == Device::Desk => vue::desk(c, all, &self.near(), self.ps.searching),
            _ => vue::tv(c, all, &self.near(), self.ps.searching),
        })
    }
    pub(super) fn console_mode(&self) -> &'static str {
        match (self.mode, self.ps.at) { (Mode::Connecting, _) => "connexion", (_, At::Settings) => "reglages", (_, At::Over(_)) => "fin", _ => "accueil" }
    }

    pub(super) fn sheet_layer(&self) -> Layer {
        let mut e = self.ps.entry.clone();
        e.left = self.ps.ends.filter(|t| *t > self.now).map_or(String::new(), |t| clock(((t - self.now) / 1000.0).ceil() as u32));
        // Tant que l'app n'a pas donné de code, la place reste.
        if e.shown.is_empty() && self.ps.ends.is_none() { e.left = "5:00".into() }
        vue::sheet(self.ps.sheet, self.console(), self.consoles(), &e, self.place, self.ps.change)
    }
    pub(super) fn player_layer(&self) -> Layer {
        self.console().map_or_else(|| vue::accounts_menu(&Console::default()), vue::accounts_menu)
    }
}
