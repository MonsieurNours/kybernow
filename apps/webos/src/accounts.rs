//! Comptes KyberNow, côté interface (sans le cœur : les captures et les essais se font sans le téléviseur ni Kyber).
//! Contrat : docs/comptes.md (lot 3) ; textes : docs/link-ui.md, « Comptes KyberNow » (les erreurs et les pastilles
//! d'origine viennent du cœur, `kybernow_core::account`, par le pilote).
//!
//! - **Se connecter** : par un **code** (`Screen::Account`) : trois étapes, le code en chasse fixe, son QR code, « En
//!   attente de votre téléphone… Le code change dans {n} min. » ; le pilote attend l'approbation
//!   (`account::tv_wait`) et redemande un code échu de lui-même ; refusé, « Nouveau code ». Le relais est dit
//!   (« Relais : {relais} ») ; « Un autre relais… » ouvre le champ « Relais », au pavé de la télécommande.
//!   « Continuer » vérifie d'abord le relais tapé (`account::probe`, docs/relais-prive-et-sso.md, 1) : « Vérification… »,
//!   puis le code s'il a des comptes, sinon l'état du cœur (et son aide) ou le refus sous le champ.
//! - **Relais privé** (appareils approuvés, docs/relais-prive-et-sso.md, 3) : un relais sans comptes qui attend l'accord
//!   de son gestionnaire (`RelayProbe::approval`) met « Demander l'accès » à la place de « Continuer »
//!   (`account::request_access`, sur un fil) ; puis le texte du cœur (« En attente de l'accord du gestionnaire… Code de
//!   l'appareil : {code}. »), relu toutes les 5 s pendant 10 minutes au plus tant que l'écran reste ouvert
//!   (`account::access_status`, `poll_access` à chaque tour de la boucle), jusqu'à « Accès accordé. » ou le refus.
//!   Réglages de l'app › Comptes, en bas : « Code de cet appareil : {code} » et son aide (la clé de l'appareil est
//!   réglée par le pilote au lancement).
//! - **Dernier relais** (docs/relais-prive-et-sso.md, 5) : le relais du dernier compte connecté est retenu sur ce
//!   téléviseur (`AppSettings::last_relay`, jamais synchronisé), à chaque connexion réussie. Sans compte, s'il n'est pas
//!   share.kybernow.app, « Connecter un compte » devient « Se connecter à {relais} » partout et le code se demande tout
//!   de suite à ce relais ; « Un autre relais… » reste sur l'écran du code.
//! - **Accueil** : sans ordinateur, « Retrouvez vos ordinateurs » et « Connecter un compte » ; avec des
//!   comptes, leurs ordinateurs sont des ordinateurs de l'accueil comme les autres (`Store::account_hosts`), avec une
//!   pastille d'origine (`AccountsUi::origins`, calculée par le pilote avec `account::merge` et `origin`).
//! - **Réglages de l'app › Comptes** : chaque compte (nom, e-mail, relais), « Gérer le compte » (la page du compte en
//!   QR code), « Se déconnecter » (confirmé), « Ajouter un compte ». L'app ne crée ni ne supprime de compte.
//! - **Bouton du compte** (docs/link-ui.md, « Sans compte, ensuite ») : avec un compte, il reste en haut de l'accueil,
//!   montre son nom et ouvre un menu (une rubrique par compte) : « Changer de compte » (déconnecté sans confirmation,
//!   puis le code sur le même relais), « Gérer le compte » (le QR code de la page du compte), « Se déconnecter »
//!   (confirmé).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::app::{Action, App, Dialog, Nav, Screen, Setting, Target};
use crate::i18n::{english, tr};
use crate::model::{KnAccount, KnComputer};

/// Les étapes de l'écran des comptes (`Screen::Account`).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum AccountStep {
    /// Le code et son QR code.
    #[default]
    Code,
    /// « Un autre relais » : le champ « Relais », « Continuer », « Annuler ».
    OtherRelay,
    /// « Gérer le compte » : le QR code de la page du compte (clé du compte).
    Manage(String),
    /// Le compte vient d'être connecté (son nom) : ses ordinateurs arrivent.
    Done(String),
}

/// La vérification d'un relais tapé, à « Continuer » (`account::probe` du cœur, textes du cœur).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum RelayCheck {
    /// Pas encore vérifié (ou le champ a changé depuis) : rien sous le champ.
    #[default]
    None,
    /// « Vérification… » : jusqu'à la réponse du relais.
    Checking,
    /// Le relais a répondu sans comptes : « Relais joint · version {version} · sans comptes » et l'aide.
    Reached(RelayProbeUi),
    /// « Le relais ne répond pas. », « Ce n'est pas un relais KyberNow. », « Adresse du relais illisible. ».
    Failed(String),
}

/// Ce qu'un relais dit de lui (`account::RelayProbe` du cœur, avec ses textes : l'interface se compile sans lui).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelayProbeUi {
    /// Les comptes KyberNow : le code peut s'afficher.
    pub accounts: bool,
    /// Appareils approuvés (`RelayProbe::approval`) : sans comptes, « Demander l'accès ».
    pub approval: bool,
    /// `RelayProbe::status`.
    pub status: String,
    /// `RelayProbe::help` : seulement sans comptes.
    pub help: Option<String>,
}

/// « Vérification… » (`account::probe_checking_text` du cœur, recopié : l'interface se compile sans lui).
pub fn checking_text() -> &'static str {
    tr("Vérification…", "Checking…")
}

/// Une demande d'accès à un relais à appareils approuvés (`account::AccessRequest` du cœur : l'interface se compile
/// sans lui) : le relais, le code de cet appareil, la décision du gestionnaire (`pending`, `accepted`, `denied`).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct AccessRequestUi {
    pub relay: String,
    pub code: String,
    pub status: String,
}

impl AccessRequestUi {
    /// Le gestionnaire a décidé : plus rien à relire.
    pub fn decided(&self) -> bool {
        matches!(self.status.as_str(), "accepted" | "denied")
    }
}

/// « Demander l'accès » (relais privé sans comptes).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum AccessUi {
    /// Pas encore demandé : le bouton.
    #[default]
    None,
    /// La demande part : le bouton attend.
    Sending,
    /// La réponse du relais, et son texte du cœur (`AccessRequest::text`) : l'attente, « Accès accordé. » ou le refus.
    Request { request: AccessRequestUi, text: String },
    /// La demande n'est pas partie (texte du cœur) : le bouton revient.
    Failed(String),
}

/// La demande d'accès est relue toutes les 5 s…
pub const ACCESS_EVERY: Duration = Duration::from_secs(5);
/// … pendant 10 minutes au plus ; ensuite, « Demander l'accès » revient.
pub const ACCESS_FOR: Duration = Duration::from_secs(600);

/// « Demander l'accès » (`account::request_access_label` du cœur, par son catalogue : l'interface se compile sans lui).
pub fn request_access_label() -> String {
    crate::i18n::core_text("account.access_request", &[])
}

/// « Code de cet appareil : {code} » et son aide (`account::device_code_texts` du cœur, par son catalogue).
pub fn device_code_texts(code: &str) -> (String, String) {
    (crate::i18n::core_text("account.device_code", &[("code", code)]), crate::i18n::core_text("account.device_code_help", &[]))
}

/// Le libellé du bouton du compte avec un compte : son nom (le premier ; « +{n} » pour les autres), raccourci.
pub fn account_button_label(accounts: &[KnAccount]) -> String {
    let Some(first) = accounts.first() else { return String::new() };
    let mut name = first.label();
    if name.chars().count() > 24 {
        name = format!("{}…", name.chars().take(23).collect::<String>().trim_end());
    }
    if accounts.len() > 1 { format!("{name} +{}", accounts.len() - 1) } else { name }
}

/// Un code de téléviseur à afficher (`account::TvCode` du cœur, sans le jeton de la demande).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TvCodeUi {
    /// `KQ7M-4XPA`.
    pub code: String,
    /// `share.kybernow.app/tv`, à écrire à l'écran.
    pub url_label: String,
    /// La page avec le code : le QR code.
    pub url_complete: String,
    /// Le relais (forme normale).
    pub relay: String,
    /// Échéance (secondes Unix du téléviseur).
    pub expires_at: u64,
}

impl TvCodeUi {
    /// Minutes avant l'échéance, arrondies au-dessus (au moins 1 tant qu'il vaut) : « Le code change dans {n} min. ».
    pub fn minutes_left(&self, now: u64) -> u64 {
        if now >= self.expires_at { 0 } else { (self.expires_at - now).div_ceil(60).max(1) }
    }
}

/// Pourquoi une connexion n'aboutit pas, vu de l'interface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignInFail {
    /// « Ce n'est pas moi » sur le téléphone : « Connexion refusée sur le téléphone. » et « Nouveau code ».
    Denied,
    /// Le texte du cœur (`AccountError::text`).
    Message(String),
}

/// La connexion en cours (écran `Screen::Account`).
#[derive(Clone, Debug, Default)]
pub struct AccountFlow {
    pub step: AccountStep,
    /// Le relais choisi (forme normale, ou telle que tapée) ; vide : `share.kybernow.app`.
    pub relay: String,
    pub code: Option<TvCodeUi>,
    pub denied: bool,
    /// Relais privé : « Demander l'accès » est expliqué avant d'être envoyé.
    pub asking: bool,
    /// Un code est demandé au relais.
    pub busy: bool,
    /// Un refus du relais (relais muet, trop d'essais…), à la place du code.
    pub message: Option<String>,
    /// « Un autre relais » : le champ, et le refus dessous.
    pub field: String,
    pub field_message: Option<String>,
    /// Le relais vient du champ : un refus y ramène.
    pub typed: bool,
    /// « Un autre relais » : ce que dit le relais tapé, et le numéro de la vérification en cours (une réponse plus
    /// ancienne, ou d'avant une touche, est écartée).
    pub check: RelayCheck,
    pub check_seq: u32,
    /// « Demander l'accès » à un relais privé : la demande et son texte ; `access_seq` : le numéro de la demande (une
    /// réponse plus ancienne, ou d'avant une touche, est écartée) ; `access_until` : la fin des relectures (10 minutes) ;
    /// `access_next` : la prochaine relecture ; `access_polling` : une relecture est en route.
    pub access: AccessUi,
    pub access_seq: u32,
    pub access_until: Option<Instant>,
    pub access_next: Option<Instant>,
    pub access_polling: bool,
    /// Le numéro de la demande en cours : une réponse plus ancienne est écartée.
    pub attempt: u32,
    /// L'écran d'où l'on vient (l'accueil, les réglages de l'app).
    pub back_to: Option<Screen>,
}

impl AccountFlow {
    /// La demande d'accès oubliée (un autre relais, l'écran rouvert) : une réponse en route est écartée.
    fn forget_access(&mut self) {
        self.access = AccessUi::None;
        self.access_seq += 1;
        self.access_until = None;
        self.access_next = None;
        self.access_polling = false;
    }
}

/// Les comptes vus par l'interface.
#[derive(Clone, Debug, Default)]
pub struct AccountsUi {
    pub flow: AccountFlow,
    /// La pastille d'origine de chaque ordinateur de l'accueil (`Host::id`), calculée par le pilote.
    pub origins: HashMap<String, String>,
    /// Le menu du bouton du compte est ouvert (accueil, avec un compte).
    pub menu: bool,
    /// Le code de cet appareil (« KQ7M-4XPA », `relay::device_code` du cœur, posé par le pilote au lancement) : en bas de
    /// Réglages › Comptes ; `None` sans clé.
    pub device_code: Option<String>,
}

/// « Connecté à {compte}. »
pub fn signed_in_notice(account: &str) -> String {
    if english() { format!("Signed in to {account}.") } else { format!("Connecté à {account}.") }
}

/// « Se déconnecter de {compte} ? »
pub fn sign_out_question(account: &str) -> String {
    if english() { format!("Sign out of {account}?") } else { format!("Se déconnecter de {account} ?") }
}

/// « Relais : {relais} ».
pub fn relay_line(relay: &str) -> String {
    format!("{} {}", tr("Relais :", "Relay:"), crate::model::relay_label(relay))
}

/// « En attente de votre téléphone… Le code change dans {n} min. »
pub fn waiting_line(minutes: u64) -> String {
    if english() { format!("Waiting for your phone… The code changes in {minutes} min.") } else { format!("En attente de votre téléphone… Le code change dans {minutes} min.") }
}

/// « ou ouvrez {adresse} et entrez le code, »
pub fn open_step(address: &str) -> String {
    if english() { format!("or open {address} and enter the code,") } else { format!("ou ouvrez {address} et entrez le code,") }
}

/// L'aide sous « Connecter un compte » (un téléviseur : le code).
pub fn sign_in_help() -> &'static str {
    tr("Un code s'affiche : vous l'approuvez depuis votre téléphone.", "A code appears: you approve it from your phone.")
}

/// Dernier relais : le relais retenu, s'il n'est pas share.kybernow.app (comparés sous la forme qu'on montre : sans
/// casse, sans le port 443 ni l'empreinte) ; `None` : rien de retenu, ou le relais public.
pub fn other_than_default(remembered: &str) -> Option<&str> {
    let r = remembered.trim();
    if r.split('#').next().unwrap_or_default().trim().is_empty() {
        return None;
    }
    (!crate::model::relay_label(r).eq_ignore_ascii_case(crate::model::DEFAULT_RELAY)).then_some(r)
}

/// « Se connecter à {relais} » : l'adresse telle qu'on la montre, port compris (sans l'empreinte).
pub fn sign_in_to(relay: &str) -> String {
    let r = crate::model::relay_label(relay);
    if english() { format!("Sign in to {r}") } else { format!("Se connecter à {r}") }
}

/// L'aide de la rubrique « Comptes ».
pub fn accounts_help() -> &'static str {
    tr("Créer un compte, changer son mot de passe ou le supprimer : sur la page du compte.", "Create an account, change its password or delete it: on the account's page.")
}

/// Le plus long relais qu'on tape.
const RELAY_MAX: usize = 200;

impl App {
    /// Le champ « Relais » attend des lettres.
    pub fn typing_relay(&self) -> bool {
        self.screen == Screen::Account && self.accounts.flow.step == AccountStep::OtherRelay
    }

    /// Un compte au moins est connecté : les pastilles d'origine se montrent.
    pub fn has_accounts(&self) -> bool {
        !self.store.accounts.is_empty()
    }

    /// La pastille d'origine d'un ordinateur de l'accueil, quand un compte est connecté.
    pub fn origin(&self, host: &str) -> Option<&str> {
        self.has_accounts().then(|| self.accounts.origins.get(host).map(String::as_str)).flatten().filter(|s| !s.is_empty())
    }

    /// Dernier relais (docs/relais-prive-et-sso.md, 5) : sans compte connecté, le relais retenu s'il n'est pas
    /// share.kybernow.app ; « Connecter un compte » y mène alors tout droit.
    pub fn last_relay(&self) -> Option<&str> {
        if self.has_accounts() { None } else { other_than_default(&self.store.app.last_relay) }
    }

    /// Le bouton principal sans compte : « Connecter un compte », ou « Se connecter à {relais} » (dernier relais).
    pub fn connect_label(&self) -> String {
        match self.last_relay() {
            Some(r) => sign_in_to(r),
            None => crate::welcome::connect_account().to_string(),
        }
    }

    /// « Connecter un compte » (accueil, réglages) : l'écran du code, sur le relais public ; « Se connecter à
    /// {relais} » : sur le dernier relais (« Un autre relais… » reste sur l'écran du code).
    pub fn account_sign_in(&mut self, from: Screen) -> Vec<Action> {
        let relay = self.last_relay().unwrap_or_default().to_string();
        self.accounts.flow = AccountFlow { attempt: self.accounts.flow.attempt + 1, back_to: Some(from), ..AccountFlow::default() };
        self.account_start(relay, false)
    }

    /// Un code part vers `relay` (vide : le relais public).
    pub fn account_start(&mut self, relay: String, typed: bool) -> Vec<Action> {
        let f = &mut self.accounts.flow;
        f.attempt += 1;
        f.relay = relay.clone();
        f.typed = typed;
        f.code = None;
        f.denied = false;
        f.message = None;
        f.field_message = None;
        f.busy = true;
        f.step = AccountStep::Code;
        let attempt = f.attempt;
        self.go(Screen::Account);
        vec![Action::AccountCode { attempt, relay }]
    }

    /// La réponse à la demande d'un code (et chaque nouveau code, quand le précédent est échu) ; un refus du relais.
    pub fn account_code(&mut self, attempt: u32, r: Result<TvCodeUi, String>) {
        // L'écran du code, ou la carte du code de l'accueil (écran 2, `crate::welcome`).
        let shown = self.screen == Screen::Account || self.welcome_code_shown();
        let f = &mut self.accounts.flow;
        if f.attempt != attempt || !shown || f.step != AccountStep::Code {
            return;
        }
        f.busy = false;
        match r {
            Ok(code) => {
                f.relay = code.relay.clone();
                f.code = Some(code);
                f.denied = false;
                f.message = None;
            }
            // Un relais tapé qui ne va pas : retour au champ, le refus dessous.
            Err(m) if f.typed => {
                f.step = AccountStep::OtherRelay;
                f.field_message = Some(m);
                self.go(Screen::Account);
            }
            Err(m) => {
                f.code = None;
                f.message = Some(m);
                self.focus = Target::AccountNewCode;
            }
        }
    }

    /// La connexion a abouti ou non. Réussie, le compte est gardé, « Connecté à {compte}. », ses ordinateurs arrivent.
    pub fn account_signed_in(&mut self, attempt: u32, r: Result<KnAccount, SignInFail>) -> Vec<Action> {
        let shown = self.screen == Screen::Account || self.welcome_code_shown();
        let current = shown && self.accounts.flow.attempt == attempt && self.accounts.flow.step == AccountStep::Code;
        match r {
            // Annulé entre-temps : l'accès ouvert chez le relais se referme, et rien n'est gardé.
            Ok(a) if self.accounts.flow.attempt != attempt => vec![Action::AccountSignOut(a)],
            Ok(a) => {
                let label = a.label();
                self.toast(signed_in_notice(&label));
                // Dernier relais : retenu à chaque connexion réussie (sur share.kybernow.app, le bouton redevient
                // « Connecter un compte »).
                self.store.app.last_relay = a.relay.clone();
                self.store.put_account(a);
                // Sur l'accueil : vu, l'écran 3 est passé.
                if current && !self.welcome_signed_in() {
                    // Ouverte depuis l'accueil : une page dit que les ordinateurs arrivent. Depuis les réglages, on y revient.
                    if self.accounts.flow.back_to == Some(Screen::Settings) {
                        self.account_leave();
                    } else {
                        self.accounts.flow = AccountFlow { step: AccountStep::Done(label), attempt: self.accounts.flow.attempt + 1, back_to: Some(Screen::Home), ..AccountFlow::default() };
                        self.go(Screen::Account);
                    }
                }
                vec![Action::Save, Action::AccountsRefresh]
            }
            Err(_) if !current => Vec::new(),
            Err(SignInFail::Denied) => {
                let f = &mut self.accounts.flow;
                f.busy = false;
                f.code = None;
                f.denied = true;
                f.message = None;
                self.focus = Target::AccountNewCode;
                Vec::new()
            }
            Err(SignInFail::Message(m)) => {
                let f = &mut self.accounts.flow;
                f.busy = false;
                f.code = None;
                f.message = Some(m);
                self.focus = Target::AccountNewCode;
                Vec::new()
            }
        }
    }

    /// La liste des ordinateurs d'un compte, arrivée du relais (empreintes déjà gardées par le pilote).
    pub fn account_computers(&mut self, key: &str, list: Vec<KnComputer>) {
        if self.store.account(key).is_none() {
            return;
        }
        self.store.account_computers.retain(|c| c.account != key);
        self.store.account_computers.extend(list);
    }

    /// La session d'appareil d'un compte est fermée : le compte est oublié, ses ordinateurs quittent l'accueil,
    /// `message` le dit (« Ce compte a été déconnecté de cet appareil : reconnectez-vous. », du cœur).
    pub fn account_signed_out(&mut self, key: &str, message: String) -> Vec<Action> {
        if self.store.account(key).is_none() {
            return Vec::new();
        }
        self.forget_account(key);
        self.toast(message);
        vec![Action::Save, Action::AccountsSync]
    }

    /// Un ordinateur du compte que le relais ne connaît plus : il quitte l'accueil, `message` le dit.
    pub fn account_unknown_computer(&mut self, host: &str, message: String) -> Vec<Action> {
        let Some(link) = self.store.account_host(host).cloned() else { return Vec::new() };
        self.store.account_computers.retain(|c| !(c.relay == link.relay && c.station == link.station));
        self.toast(message);
        vec![Action::Save, Action::AccountsSync]
    }

    fn forget_account(&mut self, key: &str) {
        for id in self.store.forget_account(key) {
            self.live.remove(&id);
            self.images.remove(&id);
            self.accounts.origins.remove(&id);
        }
    }

    /// Les ordinateurs des comptes à l'accueil (`added` d'`account::merge`, par le pilote), et les pastilles.
    pub fn set_account_hosts(&mut self, added: &[KnComputer], origins: HashMap<String, String>) {
        for id in self.store.sync_account_hosts(added) {
            self.live.remove(&id);
            self.images.remove(&id);
        }
        self.accounts.origins = origins;
    }

    /// L'écran des comptes se referme : retour d'où l'on vient.
    fn account_leave(&mut self) {
        let to = self.accounts.flow.back_to.take().unwrap_or(Screen::Home);
        let attempt = self.accounts.flow.attempt + 1;
        self.accounts.flow = AccountFlow { attempt, ..AccountFlow::default() };
        if to == Screen::Settings {
            self.screen = Screen::Settings;
            self.focus = Target::Setting(Setting::AccountAdd);
        } else {
            self.go(Screen::Home);
        }
    }

    /// Retour sur l'écran des comptes.
    pub fn account_back(&mut self) -> Vec<Action> {
        match self.accounts.flow.step {
            // Retour au code (le précédent est abandonné : on en redemande un, au relais d'avant).
            AccountStep::OtherRelay => {
                let relay = if self.accounts.flow.typed { String::new() } else { self.accounts.flow.relay.clone() };
                self.account_start(relay, false)
            }
            AccountStep::Code => {
                self.account_leave();
                vec![Action::AccountCancel]
            }
            AccountStep::Manage(_) | AccountStep::Done(_) => {
                self.account_leave();
                Vec::new()
            }
        }
    }

    /// Le focus en arrivant sur l'écran des comptes.
    pub fn account_focus(&self) -> Target {
        let f = &self.accounts.flow;
        match f.step {
            AccountStep::Code if f.denied || f.message.is_some() => Target::AccountNewCode,
            AccountStep::OtherRelay => Target::Key('1'),
            _ => Target::AccountBack,
        }
    }

    /// La télécommande et un clavier branché sur le champ « Relais » (`None` : rien de particulier).
    pub fn account_nav(&mut self, n: Nav) -> Option<Vec<Action>> {
        if !self.typing_relay() {
            return None;
        }
        match n {
            Nav::Char(c) => {
                self.relay_type(c);
                Some(Vec::new())
            }
            Nav::Erase => {
                self.accounts.flow.field.pop();
                self.relay_edited();
                Some(Vec::new())
            }
            _ => None,
        }
    }

    /// Une lettre pour le champ « Relais » : l'adresse d'un relais (lettres, chiffres, `.`, `:`, `-`, `[`, `]`, `#`).
    fn relay_type(&mut self, c: char) {
        let c = c.to_ascii_lowercase();
        let f = &mut self.accounts.flow;
        if (c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-' | '[' | ']' | '#' | '_')) && f.field.chars().count() < RELAY_MAX {
            f.field.push(c);
            self.relay_edited();
        }
    }

    /// Le champ « Relais » a changé : ce qu'on en savait ne vaut plus (une réponse en route est écartée).
    pub fn relay_edited(&mut self) {
        let f = &mut self.accounts.flow;
        f.field_message = None;
        f.check = RelayCheck::None;
        f.check_seq += 1;
        f.forget_access();
    }

    /// « Continuer » (inactif tant que le champ est vide) : le relais tapé est d'abord vérifié (`account::probe`, par
    /// le pilote) ; le code ne s'affiche que s'il a des comptes.
    pub fn relay_go(&mut self) -> Vec<Action> {
        // Relais privé sans comptes : le même bouton demande l'accès.
        if self.access_offered() {
            return self.request_access();
        }
        let relay = self.accounts.flow.field.trim().to_string();
        let f = &mut self.accounts.flow;
        if relay.is_empty() || f.check == RelayCheck::Checking {
            return Vec::new();
        }
        f.field_message = None;
        f.check = RelayCheck::Checking;
        f.check_seq += 1;
        vec![Action::AccountProbe { seq: f.check_seq, relay }]
    }

    /// La réponse du relais tapé (`Err` : le texte du refus, du cœur) : avec des comptes, le code ; sinon l'état du
    /// relais et son aide, ou le refus, sous le champ. Une réponse d'avant une touche est écartée.
    pub fn account_probed(&mut self, seq: u32, r: Result<RelayProbeUi, String>) -> Vec<Action> {
        if seq != self.accounts.flow.check_seq || !self.typing_relay() {
            return Vec::new();
        }
        let f = &mut self.accounts.flow;
        match r {
            Ok(p) if p.accounts => {
                f.check = RelayCheck::None;
                let relay = f.field.trim().to_string();
                self.account_start(relay, true)
            }
            Ok(p) => {
                f.check = RelayCheck::Reached(p);
                Vec::new()
            }
            Err(m) => {
                f.check = RelayCheck::Failed(m);
                Vec::new()
            }
        }
    }

    /// « Un autre relais… » : le champ, vide ; l'attente du code en cours est abandonnée.
    fn other_relay(&mut self) -> Vec<Action> {
        let f = &mut self.accounts.flow;
        f.step = AccountStep::OtherRelay;
        f.attempt += 1;
        f.busy = false;
        f.field.clear();
        f.field_message = None;
        f.check = RelayCheck::None;
        f.check_seq += 1;
        f.forget_access();
        self.go(Screen::Account);
        vec![Action::AccountCancel]
    }

    /// Relais privé : le relais tapé, vérifié, n'a pas de comptes mais des appareils approuvés : « Demander l'accès » à
    /// la place de « Continuer ».
    pub fn access_offered(&self) -> bool {
        let f = &self.accounts.flow;
        f.field_message.is_none() && matches!(&f.check, RelayCheck::Reached(p) if !p.accounts && p.approval)
    }

    /// La demande attend l'accord du gestionnaire, et elle est encore relue (10 minutes au plus).
    pub fn access_waiting(&self) -> bool {
        let f = &self.accounts.flow;
        matches!(&f.access, AccessUi::Request { request, .. } if !request.decided()) && f.access_until.is_some_and(|t| Instant::now() < t)
    }

    /// « Demander l'accès » est actif : pas encore demandé, refusé à l'envoi, ou plus relu (10 minutes passées).
    pub fn access_can_request(&self) -> bool {
        self.access_offered()
            && match &self.accounts.flow.access {
                AccessUi::None | AccessUi::Failed(_) => true,
                AccessUi::Sending => false,
                AccessUi::Request { request, .. } => !request.decided() && !self.access_waiting(),
            }
    }

    /// « Demander l'accès » : la demande part (`account::request_access`, par le pilote).
    fn request_access(&mut self) -> Vec<Action> {
        if !self.access_can_request() {
            return Vec::new();
        }
        let f = &mut self.accounts.flow;
        f.forget_access();
        f.access = AccessUi::Sending;
        vec![Action::AccountRequestAccess { attempt: f.attempt, seq: f.access_seq, relay: f.field.trim().to_string() }]
    }

    /// La réponse à « Demander l'accès » ou à une relecture (`Ok` : la demande et le texte du cœur ; `Err` : le texte du
    /// refus). Écartée si l'écran a changé, ou le champ, depuis la demande.
    pub fn account_access(&mut self, attempt: u32, seq: u32, r: Result<(AccessRequestUi, String), String>) {
        if !self.typing_relay() {
            return;
        }
        let f = &mut self.accounts.flow;
        if attempt != f.attempt || seq != f.access_seq {
            return;
        }
        f.access_polling = false;
        let now = Instant::now();
        match r {
            Ok((request, text)) => {
                if f.access_until.is_none() {
                    f.access_until = Some(now + ACCESS_FOR);
                }
                f.access_next = (!request.decided()).then_some(now + ACCESS_EVERY);
                f.access = AccessUi::Request { request, text };
            }
            Err(m) => match &f.access {
                // Pendant les relectures, un relais muet un moment ne change rien : la suivante dira.
                AccessUi::Request { request, .. } if !request.decided() => f.access_next = Some(now + ACCESS_EVERY),
                _ => f.access = AccessUi::Failed(m),
            },
        }
    }

    /// À chaque tour de la boucle : toutes les 5 s, tant que l'écran reste ouvert et 10 minutes au plus, la demande
    /// d'accès est relue (`account::access_status`, par le pilote).
    pub fn poll_access(&mut self) -> Vec<Action> {
        if !self.typing_relay() {
            return Vec::new();
        }
        let now = Instant::now();
        let f = &mut self.accounts.flow;
        let AccessUi::Request { request, .. } = &f.access else { return Vec::new() };
        match (f.access_next, f.access_until) {
            (Some(next), Some(until)) if !f.access_polling && now >= next && now < until => {
                f.access_polling = true;
                f.access_next = None;
                vec![Action::AccountAccessStatus { attempt: f.attempt, seq: f.access_seq, request: request.clone() }]
            }
            _ => Vec::new(),
        }
    }

    /// Ce que font les éléments de l'écran des comptes et de l'accueil vide (`None` : une autre cible).
    pub fn account_activate(&mut self, t: Target) -> Option<Vec<Action>> {
        Some(match t {
            Target::AccountSignIn => {
                let from = if self.screen == Screen::Settings { Screen::Settings } else { Screen::Home };
                self.account_sign_in(from)
            }
            Target::AccountOtherRelay => self.other_relay(),
            Target::AccountNewCode => {
                let relay = self.accounts.flow.relay.clone();
                self.account_start(relay, false)
            }
            Target::AccountBack | Target::AccountRelayCancel => self.account_back(),
            Target::AccountRelayField => Vec::new(),
            Target::AccountRelayGo => self.relay_go(),
            Target::KeyOk if self.typing_relay() => self.relay_go(),
            Target::Key(c) if self.typing_relay() => {
                self.relay_type(c);
                Vec::new()
            }
            Target::KeyErase if self.typing_relay() => {
                self.accounts.flow.field.pop();
                self.relay_edited();
                Vec::new()
            }
            // Le bouton du compte avec un compte, et son menu (accueil).
            Target::AccountMenu => {
                self.accounts.menu = true;
                self.focus = Target::AccountMenuSwitch(0);
                Vec::new()
            }
            Target::AccountMenuSwitch(i) => {
                self.accounts.menu = false;
                self.account_switch(i as usize)
            }
            Target::AccountMenuManage(i) => {
                self.accounts.menu = false;
                let Some(a) = self.store.accounts.get(i as usize).cloned() else { return Some(Vec::new()) };
                self.accounts.flow = AccountFlow { step: AccountStep::Manage(a.key()), attempt: self.accounts.flow.attempt + 1, back_to: Some(Screen::Home), ..AccountFlow::default() };
                self.go(Screen::Account);
                Vec::new()
            }
            Target::AccountMenuSignOut(i) => {
                self.accounts.menu = false;
                self.focus = Target::AccountMenu;
                self.account_adjust(Setting::AccountSignOut(i)).unwrap_or_default()
            }
            _ => return None,
        })
    }

    /// Le menu du bouton du compte se voit : l'accueil, avec un compte, sans confirmation par-dessus.
    pub fn account_menu_open(&self) -> bool {
        self.accounts.menu && self.screen == Screen::Home && self.has_accounts() && self.dialog.is_none()
    }

    /// Le menu du compte ferme : le focus revient au bouton.
    pub fn account_menu_close(&mut self) {
        self.accounts.menu = false;
        self.focus = Target::AccountMenu;
    }

    /// La télécommande pendant le menu du compte (`None` : il n'est pas ouvert) : ses lignes, Retour le ferme.
    pub fn account_menu_nav(&mut self, n: Nav) -> Option<Vec<Action>> {
        if !self.account_menu_open() {
            return None;
        }
        Some(match n {
            Nav::Ok => {
                let t = self.focus;
                self.activate(t)
            }
            Nav::Back => {
                self.account_menu_close();
                Vec::new()
            }
            Nav::Up | Nav::Down | Nav::Left | Nav::Right => {
                self.move_focus(n);
                Vec::new()
            }
            _ => Vec::new(),
        })
    }

    /// « Changer de compte » : déconnecté sans confirmation (l'action dit déjà ce qu'elle fait), puis tout de suite le
    /// code sur le même relais.
    pub fn account_switch(&mut self, i: usize) -> Vec<Action> {
        let Some(a) = self.store.accounts.get(i).cloned() else { return Vec::new() };
        let mut acts = self.account_sign_out(&a.key());
        self.accounts.flow = AccountFlow { attempt: self.accounts.flow.attempt + 1, back_to: Some(Screen::Home), ..AccountFlow::default() };
        acts.extend(self.account_start(a.relay.clone(), false));
        acts
    }

    /// Réglages › Comptes : « Gérer le compte », « Se déconnecter », « Ajouter un compte » (`None` : un autre réglage).
    pub fn account_adjust(&mut self, s: Setting) -> Option<Vec<Action>> {
        Some(match s {
            Setting::AccountManage(i) => {
                let Some(a) = self.store.accounts.get(i as usize).cloned() else { return Some(Vec::new()) };
                // Pas de navigateur sur le téléviseur : la page du compte en QR code.
                self.accounts.flow = AccountFlow { step: AccountStep::Manage(a.key()), attempt: self.accounts.flow.attempt + 1, back_to: Some(Screen::Settings), ..AccountFlow::default() };
                self.go(Screen::Account);
                Vec::new()
            }
            Setting::AccountSignOut(i) => {
                if let Some(a) = self.store.accounts.get(i as usize) {
                    self.dialog = Some(Dialog::SignOut { account: a.key(), name: a.label() });
                    self.focus = Target::DialogCancel;
                }
                Vec::new()
            }
            // « Ajouter un compte » : le relais est dit sur l'écran du code, « Un autre relais… » en change.
            Setting::AccountAdd => self.account_sign_in(Screen::Settings),
            _ => return None,
        })
    }

    /// « Se déconnecter » confirmé : la session d'appareil est fermée chez le relais (`account::sign_out`) et le
    /// compte oublié tout de suite, même si le relais ne répond pas.
    pub fn account_sign_out(&mut self, key: &str) -> Vec<Action> {
        let Some(a) = self.store.account(key).cloned() else { return Vec::new() };
        self.forget_account(key);
        // Depuis le menu du compte (accueil) : le focus revient au bouton du compte.
        self.focus = if self.screen == Screen::Home {
            self.account_top_target()
        } else {
            Target::Setting(if self.store.accounts.is_empty() { Setting::AccountAdd } else { Setting::AccountSignOut(0) })
        };
        vec![Action::AccountSignOut(a), Action::Save, Action::AccountsSync]
    }

    /// Le bouton du compte de l'accueil : avec un compte, son menu ; sans, la connexion.
    pub fn account_top_target(&self) -> Target {
        if self.has_accounts() { Target::AccountMenu } else { Target::AccountSignIn }
    }

    /// Le compte de la page « Gérer le compte ».
    pub fn managed_account(&self) -> Option<&KnAccount> {
        match &self.accounts.flow.step {
            AccountStep::Manage(key) => self.store.account(key),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{KnUser, Store};

    fn lea() -> KnAccount {
        KnAccount { relay: "share.kybernow.app".into(), token: "secret".into(), account: KnUser { id: "acc_lea".into(), name: "Léa Martin".into(), email: "lea@exemple.org".into() }, ..Default::default() }
    }

    fn computer(station: &str, name: &str, fp: &str) -> KnComputer {
        KnComputer { account: lea().key(), relay: "share.kybernow.app".into(), station: station.into(), name: name.into(), mine: true, admin_fp: Some(fp.into()), ..Default::default() }
    }

    fn tv() -> App {
        crate::i18n::force_english(false);
        App::new(Store::default())
    }

    #[test]
    fn signing_in_by_code() {
        let mut app = tv();
        app.go(Screen::Home);
        assert_eq!(app.focus, Target::AccountSignIn, "sans ordinateur, le compte d'abord");
        let acts = app.activate(Target::AccountSignIn);
        assert_eq!(app.screen, Screen::Account);
        let attempt = app.accounts.flow.attempt;
        assert_eq!(acts, vec![Action::AccountCode { attempt, relay: String::new() }]);
        let code = TvCodeUi { code: "KQ7M-4XPA".into(), url_label: "share.kybernow.app/tv".into(), url_complete: "https://share.kybernow.app/compte/appareil?code=KQ7M-4XPA".into(), relay: "share.kybernow.app".into(), expires_at: 1_600 };
        app.account_code(attempt - 1, Ok(code.clone()));
        assert!(app.accounts.flow.code.is_none(), "une demande abandonnée est écartée");
        app.account_code(attempt, Ok(code.clone()));
        assert_eq!(code.minutes_left(1_000), 10);
        app.account_signed_in(attempt, Err(SignInFail::Denied));
        assert!(app.accounts.flow.denied && app.focus == Target::AccountNewCode);
        let acts = app.activate(Target::AccountNewCode);
        let attempt = app.accounts.flow.attempt;
        assert_eq!(acts, vec![Action::AccountCode { attempt, relay: "share.kybernow.app".into() }]);
        let acts = app.account_signed_in(attempt, Ok(lea()));
        assert_eq!(acts, vec![Action::Save, Action::AccountsRefresh]);
        assert!(matches!(&app.accounts.flow.step, AccountStep::Done(_)), "une page dit que ses ordinateurs arrivent");
        app.back();
        assert_eq!(app.screen, Screen::Home);
        assert_eq!(app.toast.as_ref().map(|t| t.0.as_str()), Some("Connecté à Léa Martin."));
    }

    #[test]
    fn another_relay() {
        let mut app = tv();
        app.activate(Target::AccountSignIn);
        assert_eq!(app.activate(Target::AccountOtherRelay), vec![Action::AccountCancel]);
        assert!(app.typing_relay());
        for c in "Relais.Exemple.org:9443".chars() {
            app.nav(Nav::Char(c));
        }
        assert_eq!(app.accounts.flow.field, "relais.exemple.org:9443");
        // « Continuer » : le relais est d'abord vérifié (« Vérification… »), une fois.
        let acts = app.activate(Target::AccountRelayGo);
        let seq = app.accounts.flow.check_seq;
        assert_eq!(acts, vec![Action::AccountProbe { seq, relay: "relais.exemple.org:9443".into() }]);
        assert_eq!(app.accounts.flow.check, RelayCheck::Checking);
        assert!(app.activate(Target::KeyOk).is_empty(), "déjà en cours");
        // Sans comptes : l'état et l'aide du cœur sous le champ, pas de code.
        let none = RelayProbeUi { accounts: false, approval: false, status: "Relais joint · version 0.11.11 · sans comptes".into(), help: Some("Ce relais n'a pas de comptes KyberNow.".into()) };
        assert!(app.account_probed(seq, Ok(none.clone())).is_empty());
        assert_eq!((app.screen, app.accounts.flow.check.clone()), (Screen::Account, RelayCheck::Reached(none)));
        // Un refus : son texte ; une réponse d'avant une touche est écartée.
        let acts = app.activate(Target::AccountRelayGo);
        assert_eq!(acts.len(), 1);
        let seq = app.accounts.flow.check_seq;
        app.account_probed(seq, Err("Ce n'est pas un relais KyberNow.".into()));
        assert_eq!(app.accounts.flow.check, RelayCheck::Failed("Ce n'est pas un relais KyberNow.".into()));
        app.activate(Target::AccountRelayGo);
        let seq = app.accounts.flow.check_seq;
        app.nav(Nav::Erase);
        app.nav(Nav::Char('3'));
        assert!(app.account_probed(seq, Ok(RelayProbeUi { accounts: true, approval: false, status: String::new(), help: None })).is_empty());
        assert_eq!(app.accounts.flow.check, RelayCheck::None);
        // Avec des comptes : le code.
        app.activate(Target::AccountRelayGo);
        let seq = app.accounts.flow.check_seq;
        let acts = app.account_probed(seq, Ok(RelayProbeUi { accounts: true, approval: false, status: String::new(), help: None }));
        let attempt = app.accounts.flow.attempt;
        assert_eq!(acts, vec![Action::AccountCode { attempt, relay: "relais.exemple.org:9443".into() }]);
        app.account_code(attempt, Err("Le relais ne répond pas.".into()));
        assert_eq!(app.accounts.flow.step, AccountStep::OtherRelay);
        assert_eq!(app.accounts.flow.field_message.as_deref(), Some("Le relais ne répond pas."));
        let acts = app.activate(Target::AccountBack);
        assert!(matches!(&acts[..], [Action::AccountCode { relay, .. }] if relay.is_empty()));
        assert_eq!(app.activate(Target::AccountBack), vec![Action::AccountCancel]);
        assert_eq!(app.screen, Screen::Home);
    }

    /// Dernier relais (docs/relais-prive-et-sso.md, 5) : retenu à chaque connexion réussie ; sans compte, hors de
    /// share.kybernow.app, « Se connecter à {relais} » demande le code à ce relais (accueil, bouton du compte,
    /// réglages, écran 2 de l'accueil) ; « Un autre relais… » reste sur l'écran du code ; une connexion sur
    /// share.kybernow.app rend « Connecter un compte ».
    #[test]
    fn last_relay() {
        assert_eq!(other_than_default(""), None);
        assert_eq!(other_than_default("share.kybernow.app"), None);
        assert_eq!(other_than_default(" SHARE.KyberNow.app:443 "), None, "même relais, autre écriture");
        assert_eq!(other_than_default("relais.exemple.org:9443#sha256:abcd"), Some("relais.exemple.org:9443#sha256:abcd"));
        let mut app = tv();
        assert_eq!(sign_in_to("relais.exemple.org:9443#sha256:abcd"), "Se connecter à relais.exemple.org:9443");
        crate::i18n::force_english(true);
        assert_eq!(sign_in_to("relais.exemple.org:9443"), "Sign in to relais.exemple.org:9443");
        crate::i18n::force_english(false);
        app.go(Screen::Home);
        assert_eq!(app.connect_label(), "Connecter un compte");
        // Connecté par « Un autre relais… » : le relais est retenu (gardé dans le fichier, jamais synchronisé).
        let hugo = KnAccount { relay: "relais.exemple.org:9443".into(), token: "t".into(), account: KnUser { id: "acc_2".into(), name: "Hugo".into(), ..Default::default() }, ..Default::default() };
        app.activate(Target::AccountSignIn);
        let attempt = app.accounts.flow.attempt;
        assert!(app.account_signed_in(attempt, Ok(hugo.clone())).contains(&Action::Save));
        assert_eq!(app.store.app.last_relay, "relais.exemple.org:9443");
        assert_eq!(serde_json::to_value(&app.store.app).unwrap()["last_relay"], "relais.exemple.org:9443");
        assert_eq!(app.last_relay(), None, "avec un compte, rien ne change");
        // Déconnecté : « Se connecter à relais.exemple.org:9443 », le code de ce relais tout droit.
        app.account_sign_out(&hugo.key());
        app.go(Screen::Home);
        assert_eq!(app.connect_label(), "Se connecter à relais.exemple.org:9443");
        let acts = app.activate(Target::AccountSignIn);
        let attempt = app.accounts.flow.attempt;
        assert_eq!(acts, vec![Action::AccountCode { attempt, relay: "relais.exemple.org:9443".into() }]);
        assert!(relay_line(&app.accounts.flow.relay).ends_with(": relais.exemple.org:9443"));
        // « Un autre relais… » puis Retour : le code du relais d'avant.
        app.activate(Target::AccountOtherRelay);
        assert!(app.typing_relay());
        assert!(matches!(&app.activate(Target::AccountBack)[..], [Action::AccountCode { relay, .. }] if relay == "relais.exemple.org:9443"));
        app.activate(Target::AccountBack);
        // Réglages : la même ligne, le même relais.
        assert!(matches!(&app.account_adjust(Setting::AccountAdd).unwrap()[..], [Action::AccountCode { relay, .. }] if relay == "relais.exemple.org:9443"));
        app.activate(Target::AccountBack);
        // L'écran 2 de l'accueil : le code de ce relais.
        app.open_welcome();
        let acts = app.activate(Target::WelcomeNext);
        assert!(matches!(&acts[..], [Action::AccountCode { relay, .. }] if relay == "relais.exemple.org:9443"));
        // Connecté sur share.kybernow.app : remplacé, « Connecter un compte » revient.
        let attempt = app.accounts.flow.attempt;
        app.account_signed_in(attempt, Ok(lea()));
        assert_eq!(app.store.app.last_relay, "share.kybernow.app");
        app.account_sign_out(&lea().key());
        assert_eq!(app.connect_label(), "Connecter un compte");
    }

    /// Relais privé (appareils approuvés), sans comptes : « Continuer » le vérifie, puis « Demander l'accès » à sa place
    /// (OK du pavé aussi) ; la demande, ses relectures toutes les 5 s (10 minutes au plus, tant que l'écran reste
    /// ouvert), jusqu'à la décision.
    #[test]
    fn private_relay_request_access() {
        let mut app = tv();
        app.activate(Target::AccountSignIn);
        app.activate(Target::AccountOtherRelay);
        for c in "prive.exemple.org".chars() {
            app.nav(Nav::Char(c));
        }
        app.activate(Target::AccountRelayGo);
        let seq = app.accounts.flow.check_seq;
        let private = RelayProbeUi { accounts: false, approval: true, status: "Relais joint · version 0.11.12 · sans comptes".into(), help: Some("Ce relais n'a pas de comptes KyberNow.".into()) };
        assert!(app.account_probed(seq, Ok(private)).is_empty());
        assert!(app.access_offered() && app.access_can_request());
        // « Demander l'accès » : OK du pavé ; une fois.
        let acts = app.activate(Target::KeyOk);
        let (attempt, aseq) = (app.accounts.flow.attempt, app.accounts.flow.access_seq);
        assert_eq!(acts, vec![Action::AccountRequestAccess { attempt, seq: aseq, relay: "prive.exemple.org".into() }]);
        assert_eq!(app.accounts.flow.access, AccessUi::Sending);
        assert!(app.activate(Target::AccountRelayGo).is_empty());
        // Le relais note la demande : le texte du cœur, relu 5 s plus tard.
        let pending = AccessRequestUi { relay: "prive.exemple.org".into(), code: "KQ7M-4XPA".into(), status: "pending".into() };
        let waiting = "En attente de l'accord du gestionnaire… Code de l'appareil : KQ7M-4XPA.".to_string();
        app.account_access(attempt, aseq - 1, Ok((pending.clone(), "ancienne".into())));
        assert_eq!(app.accounts.flow.access, AccessUi::Sending, "une réponse plus ancienne est écartée");
        app.account_access(attempt, aseq, Ok((pending.clone(), waiting.clone())));
        assert!(app.access_waiting() && !app.access_can_request());
        assert!(app.poll_access().is_empty(), "pas avant 5 s");
        app.accounts.flow.access_next = Some(Instant::now());
        assert_eq!(app.poll_access(), vec![Action::AccountAccessStatus { attempt, seq: aseq, request: pending.clone() }]);
        assert!(app.poll_access().is_empty(), "une relecture à la fois");
        app.account_access(attempt, aseq, Err("Le relais ne répond pas.".into()));
        assert!(matches!(app.accounts.flow.access, AccessUi::Request { .. }) && app.accounts.flow.access_next.is_some());
        // Dix minutes passées : plus de relecture, « Demander l'accès » revient.
        app.accounts.flow.access_next = Some(Instant::now());
        app.accounts.flow.access_until = Some(Instant::now());
        assert!(app.poll_access().is_empty() && app.access_can_request());
        // Redemandé, puis refusé : le texte du refus, plus de relecture ni de bouton.
        app.activate(Target::AccountRelayGo);
        let aseq = app.accounts.flow.access_seq;
        app.account_access(attempt, aseq, Ok((pending.clone(), waiting.clone())));
        let denied = AccessRequestUi { status: "denied".into(), ..pending.clone() };
        app.account_access(attempt, aseq, Ok((denied, "Le gestionnaire de ce relais a refusé cet appareil.".into())));
        assert!(!app.access_waiting() && !app.access_can_request() && app.poll_access().is_empty());
        // Quitter l'écran pendant l'attente arrête les relectures ; une réponse en route est écartée.
        app.nav(Nav::Char('x'));
        assert_eq!(app.accounts.flow.access, AccessUi::None);
        app.activate(Target::AccountRelayGo);
        let seq = app.accounts.flow.check_seq;
        app.account_probed(seq, Ok(RelayProbeUi { accounts: false, approval: true, status: String::new(), help: None }));
        app.activate(Target::AccountRelayGo);
        let aseq = app.accounts.flow.access_seq;
        app.account_access(attempt, aseq, Ok((pending.clone(), waiting.clone())));
        app.activate(Target::AccountBack);
        assert!(!app.typing_relay());
        app.accounts.flow.access_next = Some(Instant::now());
        assert!(app.poll_access().is_empty());
        app.activate(Target::AccountOtherRelay);
        app.account_access(attempt, aseq, Ok((pending, waiting)));
        assert_eq!(app.accounts.flow.access, AccessUi::None);
        // Sans appareils approuvés : « Continuer » revérifie, comme avant.
        app.nav(Nav::Char('p'));
        app.activate(Target::AccountRelayGo);
        let seq = app.accounts.flow.check_seq;
        app.account_probed(seq, Ok(RelayProbeUi { accounts: false, approval: false, status: String::new(), help: None }));
        assert!(!app.access_offered());
        assert!(matches!(&app.activate(Target::AccountRelayGo)[..], [Action::AccountProbe { .. }]));
    }

    #[test]
    fn the_account_button_menu() {
        let mut app = tv();
        let hugo = KnAccount { relay: "relais.exemple.org:9443".into(), token: "t2".into(), account: KnUser { id: "acc_2".into(), name: "Hugo".into(), ..Default::default() }, ..Default::default() };
        app.store.put_account(lea());
        app.store.put_account(hugo.clone());
        app.go(Screen::Home);
        assert_eq!(account_button_label(&app.store.accounts), "Léa Martin +1");
        // Le menu ; Retour le ferme.
        app.activate(Target::AccountMenu);
        assert!(app.account_menu_open() && app.focus == Target::AccountMenuSwitch(0));
        app.nav(Nav::Back);
        assert!(!app.account_menu_open() && app.focus == Target::AccountMenu);
        // « Gérer le compte » : le QR code de la page du compte, puis l'accueil.
        app.activate(Target::AccountMenu);
        app.activate(Target::AccountMenuManage(1));
        assert_eq!(app.managed_account().map(|a| a.console()), Some("https://relais.exemple.org:9443/compte".into()));
        app.activate(Target::AccountBack);
        assert_eq!(app.screen, Screen::Home);
        // « Se déconnecter » : la confirmation de toujours ; annulée, le focus revient au bouton.
        app.activate(Target::AccountMenu);
        app.activate(Target::AccountMenuSignOut(0));
        assert_eq!(app.dialog, Some(Dialog::SignOut { account: lea().key(), name: "Léa Martin".into() }));
        app.activate(Target::DialogCancel);
        assert_eq!((app.screen, app.focus), (Screen::Home, Target::AccountMenu));
        // « Changer de compte » : déconnecté sans confirmation, puis le code sur le même relais.
        app.activate(Target::AccountMenu);
        let acts = app.activate(Target::AccountMenuSwitch(1));
        let attempt = app.accounts.flow.attempt;
        assert!(app.dialog.is_none() && app.store.accounts.len() == 1);
        assert!(matches!(&acts[..], [Action::AccountSignOut(a), Action::Save, Action::AccountsSync, Action::AccountCode { attempt: n, relay }] if a.token == "t2" && *n == attempt && relay == "relais.exemple.org:9443"));
        assert_eq!((app.screen, app.accounts.flow.step.clone()), (Screen::Account, AccountStep::Code));
        // Retour : l'accueil.
        app.activate(Target::AccountBack);
        assert_eq!(app.screen, Screen::Home);
    }

    #[test]
    fn computers_of_the_account() {
        let mut app = tv();
        app.store.put_account(lea());
        let a = computer("st_aaaa", "Tour du salon", "sha256:AA");
        app.account_computers(&lea().key(), vec![a.clone()]);
        app.set_account_hosts(std::slice::from_ref(&a), HashMap::new());
        let id = app.store.account_hosts[0].id.clone();
        assert!(app.store.host(&id).is_some_and(|h| h.user.is_empty() && h.fingerprint.as_deref() == Some("sha256:AA")));
        assert!(app.store.locate_account_hosts(&[("10.0.0.2".into(), 47990, Some("SHA256:aa".into()))]));
        assert_eq!(app.store.host(&id).map(|h| h.address.as_str()), Some("10.0.0.2"));
        // L'adresse où il a répondu est gardée (docs/comptes.md, « Sur le réseau ou « Hors de chez vous » »).
        assert_eq!(app.store.account_hosts[0].lan, "https://10.0.0.2:47990");
        // La découverte ne le voit plus : par le relais seulement, la gardée reste.
        assert!(app.store.locate_account_hosts(&[]));
        assert_eq!(app.store.host(&id).map(|h| h.address.as_str()), Some(""));
        // Joint à une adresse connue sans la découverte : elle devient la sienne, et la découverte ne la lui retire pas.
        assert!(app.store.reached_account_host(&id, Some(("10.0.0.7".into(), 9443))));
        assert_eq!(app.store.host(&id).map(|h| (h.address.as_str(), h.port)), Some(("10.0.0.7", 9443)));
        assert!(!app.store.locate_account_hosts(&[]));
        assert_eq!(app.store.account_hosts[0].lan, "https://10.0.0.7:9443");
        // Plus de réponse là : il perd l'adresse, la gardée reste.
        assert!(app.store.reached_account_host(&id, None));
        assert_eq!(app.store.host(&id).map(|h| h.address.as_str()), Some(""));
        assert_eq!(app.store.account_hosts[0].lan, "https://10.0.0.7:9443");
        // Une autre écriture de la même empreinte (règle commune) : vu.
        assert!(app.store.locate_account_hosts(&[("10.0.0.2".into(), 47990, Some("aa".into()))]));
        assert_eq!(app.account_unknown_computer(&id, "x".into()), vec![Action::Save, Action::AccountsSync]);
        assert!(app.store.account_computers.is_empty());
        app.set_account_hosts(&[], HashMap::new());
        assert!(app.store.hosts.is_empty());
        app.account_signed_out(&lea().key(), "Ce compte a été déconnecté de cet appareil : reconnectez-vous.".into());
        assert!(app.store.accounts.is_empty());
    }

    #[test]
    fn manage_and_sign_out() {
        let mut app = tv();
        app.store.put_account(lea());
        app.open_settings(true, Screen::Home);
        app.account_adjust(Setting::AccountManage(0));
        assert_eq!(app.managed_account().map(|a| a.console()), Some("https://share.kybernow.app/compte".into()));
        app.activate(Target::AccountBack);
        assert_eq!(app.screen, Screen::Settings);
        app.account_adjust(Setting::AccountSignOut(0));
        assert_eq!(app.dialog, Some(Dialog::SignOut { account: lea().key(), name: "Léa Martin".into() }));
        let acts = app.activate(Target::DialogOk);
        assert!(matches!(&acts[..], [Action::AccountSignOut(a), Action::Save, Action::AccountsSync] if a.token == "secret"));
        assert!(app.store.accounts.is_empty());
        assert!(!format!("{:?}", lea()).contains("secret"));
    }
}
