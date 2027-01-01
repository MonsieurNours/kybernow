//! Comptes KyberNow, côté interface (sans le cœur ni SDL : les captures et les essais se font sans Kyber).
//! Contrat : docs/comptes.md (lot 3) ; textes : docs/link-ui.md, « Comptes KyberNow » (les erreurs et les pastilles
//! d'origine viennent du cœur, `kybernow_core::account`, par le pilote).
//!
//! - **Se connecter** : au salon, sur le Steam Deck et sur KyberNow Link OS, par un **code** (`Screen::Account`,
//!   `AccountStep::Code`) : trois étapes, le code en chasse fixe, son QR code, « En attente de votre téléphone… Le
//!   code change dans {n} min. » ; le pilote attend l'approbation (`account::tv_wait`) et redemande un code échu de
//!   lui-même. Sur le bureau, par la **page du relais dans le navigateur** (`account::sign_in`) : le relais revient à
//!   `kybernow://compte?…`, que le gestionnaire de liens déjà déclaré (.desktop, Flatpak : `x-scheme-handler/kybernow`)
//!   donne à l'app ouverte (`device/link.rs`), comme les liens de partage et d'invitation ; l'écran dit « Connexion au
//!   compte… » en attendant. Le code reste le chemin du salon : en mode Jeu de SteamOS un navigateur s'ouvre mal, et
//!   Link OS n'en a pas.
//! - **Plusieurs relais** : « Ajouter un compte » demande d'abord le relais (`share.kybernow.app` proposé, « Un autre
//!   relais… ») ; l'écran du code le montre (« Relais : {relais} ») et propose d'en changer.
//! - **« Un autre relais… » vérifié** (docs/relais-prive-et-sso.md, 1) : 450 ms après la dernière touche, le pilote
//!   joint le relais (`account::probe`, sur un fil) ; sous le champ « Vérification… », puis l'état du cœur. « Continuer »
//!   n'est actif que pour un relais qui a des comptes : au salon, le code ne s'affiche donc qu'après la vérification.
//! - **Relais privé** (appareils approuvés, docs/relais-prive-et-sso.md, 3) : un relais sans comptes qui attend l'accord
//!   de son gestionnaire (`RelayProbe::approval`) met « Demander l'accès » à la place de « Continuer »
//!   (`account::request_access`, sur un fil) ; puis le texte du cœur (« En attente de l'accord du gestionnaire… Code de
//!   l'appareil : {code}. »), relu toutes les 5 s pendant 10 minutes au plus tant que l'écran reste ouvert
//!   (`account::access_status`), jusqu'à « Accès accordé. » ou le refus. Réglages de l'app › Comptes, en bas : « Code de
//!   cet appareil : {code} » et son aide (la clé de l'appareil est réglée par le pilote au lancement).
//! - **Bouton du compte** (docs/link-ui.md, « Sans compte, ensuite ») : avec un compte, il reste en haut de l'accueil,
//!   montre son nom et ouvre un menu (une rubrique par compte) : « Changer de compte » (déconnecté sans confirmation,
//!   puis la connexion sur le même relais : `account::sign_in_switching` au bureau, le code au salon), « Gérer le
//!   compte », « Se déconnecter » (confirmé).
//! - **Accueil** : sans ordinateur, « Retrouvez vos ordinateurs » et « Connecter un compte » ; avec des
//!   comptes, leurs ordinateurs sont des ordinateurs de l'accueil comme les autres (`Store::account_hosts`), avec une
//!   pastille d'origine (`AccountsUi::origins`, calculée par le pilote avec `account::merge` et `origin`).
//! - **Dernier relais** (docs/relais-prive-et-sso.md, 5) : le relais du dernier compte connecté est retenu sur cet
//!   appareil (`AppSettings::last_relay`, jamais synchronisé), à chaque connexion réussie. Sans compte, s'il n'est pas
//!   share.kybernow.app, « Connecter un compte » devient « Se connecter à {relais} » partout (accueil vide, bouton du
//!   compte, accueil en trois écrans, carte, bandeau, « Hors de chez vous ? », réglages) et la connexion part tout de
//!   suite sur ce relais (la page du relais au bureau, le code au salon), sans le choix du relais ; « Un autre
//!   relais… » reste à portée : sur l'écran du code au salon, à côté du bouton (accueil vide, réglages) au bureau,
//!   qui ouvre le choix du relais (« share.kybernow.app » proposé).
//! - **Réglages de l'app › Comptes** : chaque compte (nom, e-mail, relais), « Gérer le compte » (la page du compte :
//!   le navigateur sur le bureau, un QR code au salon), « Se déconnecter » (confirmé), « Ajouter un compte ». L'app ne
//!   crée ni ne supprime de compte.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::app::{Action, App, ButtonStyle, Confirm, Nav, Row, RowKind, Screen, Setting, Target};
use crate::i18n::{english, tr};
use crate::model::{KnAccount, KnComputer};

/// Les étapes de l'écran des comptes (`Screen::Account`).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum AccountStep {
    /// Le code de téléviseur et son QR code (salon, Deck, Link OS).
    #[default]
    Code,
    /// « Ajouter un compte » sur le bureau : le relais d'abord (« share.kybernow.app », « Un autre relais… »).
    Relay,
    /// « Un autre relais » : le champ « Relais », « Continuer », « Annuler ».
    OtherRelay,
    /// Bureau : la page du relais est ouverte dans le navigateur, « Connexion au compte… ».
    Browser,
    /// « Gérer le compte » au salon : le QR code de la page du compte (clé du compte).
    Manage(String),
    /// Le compte vient d'être connecté (son nom) : ses ordinateurs arrivent.
    Done(String),
}

/// La vérification d'un relais tapé (« Un autre relais… », `account::probe` du cœur, textes du cœur).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum RelayCheck {
    /// Champ vide : rien sous le champ.
    #[default]
    None,
    /// « Vérification… » : de la frappe jusqu'à la réponse du relais.
    Checking,
    /// Le relais a répondu : « Relais joint · version {version} · comptes activés » (ou « · sans comptes », avec l'aide).
    Reached(RelayProbeUi),
    /// « Le relais ne répond pas. », « Ce n'est pas un relais KyberNow. », « Adresse du relais illisible. ».
    Failed(String),
}

/// Ce qu'un relais dit de lui (`account::RelayProbe` du cœur, avec ses textes : l'interface se compile sans lui).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelayProbeUi {
    /// Les comptes KyberNow : « Continuer » est actif.
    pub accounts: bool,
    /// Appareils approuvés (`RelayProbe::approval`) : sans comptes, « Demander l'accès ».
    pub approval: bool,
    /// `RelayProbe::status`.
    pub status: String,
    /// `RelayProbe::help` : seulement sans comptes.
    pub help: Option<String>,
}

/// Le délai après la dernière touche avant de joindre le relais (comme l'installateur de la Station).
pub const RELAY_CHECK_DELAY: Duration = Duration::from_millis(450);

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

/// « Vérification… » (`account::probe_checking_text` du cœur, recopié : l'interface se compile sans lui).
pub fn checking_text() -> &'static str {
    tr("Vérification…", "Checking…")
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
    /// Échéance (secondes Unix de l'appareil).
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
    /// Abandonnée (« Retour », « Annuler » dans la page du relais) : rien à dire.
    Cancelled,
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
    /// Le code a été refusé sur le téléphone.
    pub denied: bool,
    /// Relais privé : « Demander l'accès » est expliqué avant d'être envoyé.
    pub asking: bool,
    /// Un code est demandé au relais (ou la page du relais se prépare).
    pub busy: bool,
    /// Un refus du relais (relais muet, trop d'essais…), sous le code.
    pub message: Option<String>,
    /// « Un autre relais » : le champ, et le refus dessous.
    pub field: String,
    pub field_message: Option<String>,
    /// Le relais vient du champ : un refus y ramène.
    pub typed: bool,
    /// « Un autre relais » : ce que dit le relais tapé ; `check_at` : quand le joindre (450 ms après la dernière
    /// touche) ; `check_seq` : le numéro de la vérification en cours (une réponse plus ancienne est écartée).
    pub check: RelayCheck,
    pub check_at: Option<Instant>,
    pub check_seq: u32,
    /// « Demander l'accès » à un relais privé : la demande et son texte ; `access_seq` : le numéro de la demande (une
    /// réponse plus ancienne, ou d'avant une touche, est écartée) ; `access_until` : la fin des relectures (10 minutes) ;
    /// `access_next` : la prochaine relecture ; `access_polling` : une relecture est en route.
    pub access: AccessUi,
    pub access_seq: u32,
    pub access_until: Option<Instant>,
    pub access_next: Option<Instant>,
    pub access_polling: bool,
    /// « Changer de compte » : la page du relais ne reprend pas la personne déjà connectée (`sign_in_switching`).
    pub switching: bool,
    /// Le numéro de la demande en cours : une réponse plus ancienne est écartée.
    pub attempt: u32,
    /// L'écran d'où l'on vient (l'accueil, les réglages de l'app ou de l'appareil).
    pub back_to: Option<Screen>,
}

/// Les comptes vus par l'interface.
#[derive(Clone, Debug, Default)]
pub struct AccountsUi {
    pub flow: AccountFlow,
    /// La pastille d'origine de chaque ordinateur de l'accueil (`Host::id`), calculée par le pilote
    /// (`AccountComputer::origin`, `origin_paired`) ; vide sans compte connecté (pas de pastille).
    pub origins: HashMap<String, String>,
    /// Réglages synchronisés : ce qui a été lu, appliqué ou envoyé pour chaque ordinateur de l'accueil, la base des
    /// comparaisons qui disent quoi envoyer (`crate::synced`).
    pub sync_base: HashMap<String, crate::synced::Tracked>,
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
    if english() { format!("Sign out of {account}?") } else { format!("Se déconnecter de {account} ?") }
}

/// « Relais : {relais} ».
pub fn relay_line(relay: &str) -> String {
    format!("{} {}", tr("Relais :", "Relay:"), crate::model::relay_label(relay))
}

/// « En attente de votre téléphone… Le code change dans {n} min. »
pub fn waiting_line(minutes: u64) -> String {
    if english() { format!("Waiting for your phone… The code changes in {minutes} min.") } else { format!("En attente de votre téléphone… Le code change dans {minutes} min.") }
}

/// « ou ouvrez {adresse} et entrez le code, »
pub fn open_step(address: &str) -> String {
    if english() { format!("or open {address} and enter the code,") } else { format!("ou ouvrez {address} et entrez le code,") }
}

/// L'aide sous « Connecter un compte » : la page du relais (bureau) ou le code (salon).
pub fn sign_in_help(by_code: bool) -> &'static str {
    if by_code {
        tr("Un code s'affiche : vous l'approuvez depuis votre téléphone.", "A code appears: you approve it from your phone.")
    } else {
        tr(
            "La page du relais s'ouvre : mot de passe, passkey ou double authentification s'y font, jamais dans l'app. Pas encore de compte : « Créer un compte » sur cette page.",
            "The relay's page opens: password, passkey or two-factor authentication happen there, never in the app. No account yet: “Create an account” on that page.",
        )
    }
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

/// « Un autre relais… ».
pub fn another_relay_label() -> &'static str {
    tr("Un autre relais…", "Another relay…")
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

/// Le plus long relais qu'on tape.
const RELAY_MAX: usize = 200;

impl App {
    /// La connexion se fait par un code (salon, Steam Deck, KyberNow Link OS), sinon par la page du relais dans le
    /// navigateur (bureau).
    pub fn sign_in_by_code(&self) -> bool {
        self.layout.console() || self.is_os()
    }

    /// Le champ « Relais » attend des lettres.
    pub fn typing_relay(&self) -> bool {
        self.screen == Screen::Account && self.accounts.flow.step == AccountStep::OtherRelay
    }

    /// Le code se montre : l'écran des comptes, ou l'écran 2 de l'accueil au salon (la carte du code à droite).
    pub fn code_screen(&self) -> bool {
        self.screen == Screen::Account || self.welcome_code() || self.setup_code()
    }

    /// KyberNow Link OS : le code du compte se montre à côté des ordinateurs trouvés, à la fin du premier réglage.
    pub fn setup_code(&self) -> bool {
        self.setup.active && self.screen == Screen::Setup && self.setup.step == crate::app::SetupStep::Computer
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
            None => crate::welcome::connect_label().to_string(),
        }
    }

    /// « Connecter un compte » (accueil vide, bouton et carte du compte, réglages) : un code au salon, la page du relais
    /// (`share.kybernow.app`) sur le bureau ; « Se connecter à {relais} » : le même, sur le dernier relais.
    pub fn account_sign_in(&mut self, from: Screen) -> Vec<Action> {
        let back_to = Some(self.accounts.flow.back_to.unwrap_or(from));
        let relay = self.last_relay().unwrap_or_default().to_string();
        self.accounts.flow = AccountFlow { attempt: self.accounts.flow.attempt + 1, back_to, ..AccountFlow::default() };
        self.account_start(relay, false)
    }

    /// « Ajouter un compte » (réglages) : sans compte, la connexion sur le relais courant (public ou dernier
    /// utilisé), « Un autre relais… » à côté pour en choisir un ; avec un compte, le code au salon et le relais
    /// d'abord sur le bureau.
    pub fn account_add(&mut self) -> Vec<Action> {
        let from = self.screen;
        if self.store.accounts.is_empty() || self.sign_in_by_code() {
            return self.account_sign_in(from);
        }
        self.account_relay_choice(from)
    }

    /// « Un autre relais… » à côté de « Se connecter à {relais} » : au bureau, le choix du relais (« share.kybernow.app »
    /// proposé, « Un autre relais… ») ; au salon, le champ « Relais ».
    pub fn account_relay_choice(&mut self, from: Screen) -> Vec<Action> {
        let back_to = Some(self.accounts.flow.back_to.unwrap_or(from));
        self.accounts.flow = AccountFlow { step: AccountStep::Relay, attempt: self.accounts.flow.attempt + 1, back_to, ..AccountFlow::default() };
        if self.sign_in_by_code() {
            return self.other_relay();
        }
        self.go(Screen::Account);
        Vec::new()
    }

    /// La connexion part vers `relay` (vide : le relais public) : un code, ou la page du relais.
    pub fn account_start(&mut self, relay: String, typed: bool) -> Vec<Action> {
        let by_code = self.sign_in_by_code();
        let f = &mut self.accounts.flow;
        f.attempt += 1;
        f.relay = relay.clone();
        f.typed = typed;
        f.code = None;
        f.denied = false;
        f.message = None;
        f.field_message = None;
        f.busy = true;
        f.step = if by_code { AccountStep::Code } else { AccountStep::Browser };
        let attempt = f.attempt;
        // Au salon, l'écran 2 de l'accueil montre le code lui-même : on y reste.
        if !self.welcome_code() && !self.setup_code() {
            self.go(Screen::Account);
        }
        if by_code {
            vec![Action::AccountCode { attempt, relay }]
        } else if self.accounts.flow.switching {
            vec![Action::AccountSwitch { attempt, relay }]
        } else {
            vec![Action::AccountBrowser { attempt, relay }]
        }
    }

    /// La réponse à la demande d'un code (et chaque nouveau code, quand le précédent est échu) ; un refus du relais.
    pub fn account_code(&mut self, attempt: u32, r: Result<TvCodeUi, String>) {
        let f = &mut self.accounts.flow;
        if f.attempt != attempt || f.step != AccountStep::Code {
            return;
        }
        if !self.code_screen() {
            return;
        }
        let f = &mut self.accounts.flow;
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

    /// Bureau : la page du relais n'a pas pu s'ouvrir (adresse du relais illisible) : le refus.
    pub fn account_browser_failed(&mut self, attempt: u32, message: String) {
        let f = &mut self.accounts.flow;
        if f.attempt != attempt || self.screen != Screen::Account {
            return;
        }
        f.busy = false;
        if f.typed {
            f.step = AccountStep::OtherRelay;
            f.field_message = Some(message);
            self.go(Screen::Account);
        } else {
            f.message = Some(message);
        }
    }

    /// La connexion a abouti (code approuvé, retour de la page du relais) ou non. Réussie, le compte est gardé, « Connecté à {compte}. », ses ordinateurs arrivent.
    pub fn account_signed_in(&mut self, attempt: u32, r: Result<KnAccount, SignInFail>) -> Vec<Action> {
        let current = self.code_screen() && self.accounts.flow.attempt == attempt && matches!(self.accounts.flow.step, AccountStep::Code | AccountStep::Browser);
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
                // Depuis l'accueil en trois écrans : il est fini, son écran 3 est passé (les ordinateurs du compte
                // arrivent).
                let from_welcome = self.screen == Screen::Welcome || self.accounts.flow.back_to == Some(Screen::Welcome);
                if from_welcome {
                    self.store.app.welcome.welcome_done();
                    self.accounts.flow.back_to = Some(Screen::Home);
                }
                // Au premier réglage d'un boîtier : ses ordinateurs arrivent, le réglage est fini.
                if self.setup_code() {
                    self.accounts.flow = AccountFlow { attempt: self.accounts.flow.attempt + 1, ..AccountFlow::default() };
                    let mut acts = self.finish_setup();
                    acts.push(Action::AccountsRefresh);
                    return acts;
                }
                if current || (self.screen == Screen::Account && self.accounts.flow.step == AccountStep::Browser) {
                    // Ouverte depuis l'accueil : une page dit que les ordinateurs arrivent. Depuis les réglages, on y revient.
                    if matches!(self.accounts.flow.back_to, Some(Screen::Home) | None) && self.sessions.is_empty() {
                        self.accounts.flow = AccountFlow { step: AccountStep::Done(label), attempt: self.accounts.flow.attempt + 1, back_to: Some(Screen::Home), ..AccountFlow::default() };
                        self.go(Screen::Account);
                    } else {
                        self.account_leave();
                    }
                } else if self.screen == Screen::Welcome {
                    self.accounts.flow = AccountFlow { attempt: self.accounts.flow.attempt + 1, ..AccountFlow::default() };
                    self.go(Screen::Home);
                }
                vec![Action::Save, Action::AccountsRefresh]
            }
            Err(_) if !current => Vec::new(),
            Err(SignInFail::Cancelled) => {
                // Bureau : « Annuler » dans la page du relais, rien ne change (l'écran revient d'où il vient).
                if self.accounts.flow.step == AccountStep::Browser {
                    self.account_leave();
                }
                Vec::new()
            }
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

    /// La liste des ordinateurs d'un compte, arrivée du relais (empreintes déjà gardées par le pilote) : elle remplace
    /// la précédente. Le pilote refait ensuite l'accueil (`account::merge`).
    pub fn account_computers(&mut self, key: &str, list: Vec<KnComputer>) {
        if self.store.account(key).is_none() {
            return;
        }
        self.store.account_computers.retain(|c| c.account != key);
        self.store.account_computers.extend(list);
    }

    /// La session d'appareil d'un compte est fermée (page du compte, nouveau mot de passe) : le compte est oublié, ses
    /// ordinateurs quittent l'accueil, et `message` le dit (« Ce compte a été déconnecté de cet appareil :
    /// reconnectez-vous. », du cœur).
    pub fn account_signed_out(&mut self, key: &str, message: String) -> Vec<Action> {
        if self.store.account(key).is_none() {
            return Vec::new();
        }
        self.forget_account(key);
        self.toast(message);
        vec![Action::Save, Action::AccountsSync]
    }

    /// Un ordinateur du compte que le relais ne connaît plus (`unknown_station`) : il quitte l'accueil, `message` le
    /// dit (« Cet ordinateur n'est plus sur votre compte. »).
    pub fn account_unknown_computer(&mut self, host: &str, message: String) -> Vec<Action> {
        let Some(link) = self.store.account_host(host).cloned() else { return Vec::new() };
        self.store.account_computers.retain(|c| !(c.relay == link.relay && c.station == link.station));
        self.toast(message);
        vec![Action::Save, Action::AccountsSync]
    }

    /// Le compte et ses ordinateurs quittent l'appareil (ceux qui sont appairés restent).
    fn forget_account(&mut self, key: &str) {
        for id in self.store.forget_account(key) {
            self.live.remove(&id);
            self.images.remove(&id);
            crate::model::Store::drop_images(&id, true);
            self.accounts.origins.remove(&id);
        }
    }

    /// Les ordinateurs des comptes à l'accueil (`added` d'`account::merge`, par le pilote), et les pastilles.
    pub fn set_account_hosts(&mut self, added: &[KnComputer], origins: HashMap<String, String>) {
        for id in self.store.sync_account_hosts(added) {
            self.live.remove(&id);
            self.images.remove(&id);
            crate::model::Store::drop_images(&id, true);
        }
        self.accounts.origins = origins;
    }

    /// L'écran des comptes se referme : retour d'où l'on vient.
    pub fn account_leave(&mut self) {
        let to = self.accounts.flow.back_to.take().unwrap_or(Screen::Home);
        let attempt = self.accounts.flow.attempt + 1;
        self.accounts.flow = AccountFlow { attempt, ..AccountFlow::default() };
        match to {
            // Annulée depuis l'écran 2 de l'accueil : on y revient.
            Screen::Welcome => self.go(Screen::Welcome),
            Screen::Settings => {
                self.screen = Screen::Settings;
                self.screen_since = std::time::Instant::now();
                self.focus = Target::Setting(Setting::AccountAdd);
            }
            Screen::Device => {
                self.screen = Screen::Device;
                self.screen_since = std::time::Instant::now();
                self.focus = Target::Setting(Setting::AccountAdd);
            }
            _ => self.go(Screen::Home),
        }
    }

    /// Retour (B, Échap) sur l'écran des comptes.
    pub fn account_back(&mut self) -> Vec<Action> {
        match self.accounts.flow.step.clone() {
            AccountStep::OtherRelay => {
                // Retour au code (le précédent est abandonné : on en redemande un), ou au choix du relais.
                if self.sign_in_by_code() {
                    let relay = if self.accounts.flow.typed { String::new() } else { self.accounts.flow.relay.clone() };
                    self.account_start(relay, false)
                } else {
                    self.accounts.flow.step = AccountStep::Relay;
                    self.accounts.flow.field_message = None;
                    self.go(Screen::Account);
                    Vec::new()
                }
            }
            AccountStep::Code | AccountStep::Browser => {
                self.account_leave();
                vec![Action::AccountCancel]
            }
            AccountStep::Relay | AccountStep::Manage(_) | AccountStep::Done(_) => {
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
            AccountStep::Relay => Target::AccountRelayDefault,
            AccountStep::OtherRelay if self.layout.console() => Target::Key('1'),
            AccountStep::OtherRelay => Target::AccountRelayField,
            _ => Target::AccountBack,
        }
    }

    /// La manette et le clavier sur l'écran des comptes (`None` : ailleurs, ou rien de particulier).
    pub fn account_nav(&mut self, n: Nav) -> Option<Vec<Action>> {
        if !self.typing_relay() || self.confirm.is_some() {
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
            Nav::Ok if self.focus == Target::AccountRelayField => Some(self.relay_go()),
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

    /// Le champ « Relais » a changé : la vérification repart, 450 ms après la dernière touche (une réponse en route est
    /// écartée) ; vide, rien sous le champ.
    pub fn relay_edited(&mut self) {
        let f = &mut self.accounts.flow;
        f.field_message = None;
        f.check_seq += 1;
        // Un autre relais : la demande d'accès d'avant ne vaut plus (sa réponse en route est écartée).
        f.access = AccessUi::None;
        f.access_seq += 1;
        f.access_until = None;
        f.access_next = None;
        f.access_polling = false;
        if f.field.trim().is_empty() {
            f.check = RelayCheck::None;
            f.check_at = None;
        } else {
            f.check = RelayCheck::Checking;
            f.check_at = Some(Instant::now() + RELAY_CHECK_DELAY);
        }
    }

    /// À chaque tour de la boucle : le délai après la dernière touche est passé, le relais tapé est joint
    /// (`account::probe`, par le pilote).
    pub fn poll_relay_check(&mut self) -> Vec<Action> {
        if !self.typing_relay() {
            return Vec::new();
        }
        let f = &mut self.accounts.flow;
        match f.check_at {
            Some(at) if Instant::now() >= at => {
                f.check_at = None;
                vec![Action::AccountProbe { seq: f.check_seq, relay: f.field.trim().to_string() }]
            }
            _ => self.poll_access(),
        }
    }

    /// Relais privé : le relais tapé, vérifié, n'a pas de comptes mais des appareils approuvés : « Demander l'accès » à
    /// la place de « Continuer ».
    pub fn access_offered(&self) -> bool {
        let f = &self.accounts.flow;
        f.check_at.is_none() && f.field_message.is_none() && matches!(&f.check, RelayCheck::Reached(p) if !p.accounts && p.approval)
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
        f.access = AccessUi::Sending;
        f.access_seq += 1;
        f.access_until = None;
        f.access_next = None;
        f.access_polling = false;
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

    /// Toutes les 5 s, tant que l'écran reste ouvert et 10 minutes au plus : la demande d'accès est relue
    /// (`account::access_status`, par le pilote).
    fn poll_access(&mut self) -> Vec<Action> {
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

    /// La réponse du relais tapé (`Err` : le texte du refus, du cœur) ; une réponse d'avant la dernière touche est
    /// écartée.
    pub fn account_probed(&mut self, seq: u32, r: Result<RelayProbeUi, String>) {
        let f = &mut self.accounts.flow;
        if seq != f.check_seq || f.check_at.is_some() || f.step != AccountStep::OtherRelay {
            return;
        }
        f.check = match r {
            Ok(p) => RelayCheck::Reached(p),
            Err(m) => RelayCheck::Failed(m),
        };
    }

    /// « Continuer » est actif : le relais tapé a répondu, et il a des comptes.
    pub fn relay_ready(&self) -> bool {
        let f = &self.accounts.flow;
        f.check_at.is_none() && matches!(&f.check, RelayCheck::Reached(p) if p.accounts)
    }

    /// « Continuer » (inactif tant que le relais tapé n'est pas vérifié, avec des comptes) : la connexion part vers ce
    /// relais ; un refus ramène au champ.
    pub fn relay_go(&mut self) -> Vec<Action> {
        // Relais privé sans comptes : le même bouton demande l'accès.
        if self.access_offered() {
            return self.request_access();
        }
        let relay = self.accounts.flow.field.trim().to_string();
        if relay.is_empty() || !self.relay_ready() {
            return Vec::new();
        }
        self.account_start(relay, true)
    }

    /// L'adresse d'un relais tapée dans les réglages : sa page la vérifie, puis « Continuer ».
    pub fn account_relay_typed(&mut self, relay: &str) -> Vec<Action> {
        let from = self.screen;
        self.accounts.flow = AccountFlow { attempt: self.accounts.flow.attempt + 1, back_to: Some(from), ..AccountFlow::default() };
        let acts = self.other_relay();
        self.accounts.flow.field = relay.trim().chars().take(RELAY_MAX).collect();
        self.relay_edited();
        acts
    }

    /// « Un autre relais… » : le champ, vide ; un code en attente est abandonné.
    fn other_relay(&mut self) -> Vec<Action> {
        let waiting = self.accounts.flow.step == AccountStep::Code;
        let f = &mut self.accounts.flow;
        f.step = AccountStep::OtherRelay;
        f.attempt += 1;
        f.busy = false;
        f.field.clear();
        f.field_message = None;
        f.check = RelayCheck::None;
        f.check_at = None;
        f.check_seq += 1;
        f.access = AccessUi::None;
        f.access_seq += 1;
        f.access_until = None;
        f.access_next = None;
        f.access_polling = false;
        self.go(Screen::Account);
        let mut acts = vec![Action::TextInput];
        if waiting {
            acts.insert(0, Action::AccountCancel);
        }
        acts
    }

    /// Ce que font les éléments de l'écran des comptes et de l'accueil vide (`None` : une autre cible).
    pub fn account_activate(&mut self, t: Target) -> Option<Vec<Action>> {
        Some(match t {
            Target::AccountSignIn => {
                let from = if matches!(self.screen, Screen::Settings | Screen::Device) { self.screen } else { Screen::Home };
                self.accounts.flow.back_to = None;
                self.account_sign_in(from)
            }
            Target::AccountOtherRelay => self.other_relay(),
            Target::AccountChooseRelay => {
                let from = if matches!(self.screen, Screen::Settings | Screen::Device) { self.screen } else { Screen::Home };
                self.accounts.flow.back_to = None;
                self.account_relay_choice(from)
            }
            Target::AccountNewCode => {
                let relay = self.accounts.flow.relay.clone();
                self.account_start(relay, false)
            }
            Target::AccountBack => self.account_back(),
            Target::AccountRelayDefault => self.account_start(String::new(), false),
            Target::AccountRelayField => Vec::new(),
            Target::AccountRelayGo => self.relay_go(),
            Target::AccountRelayCancel => self.account_back(),
            Target::Key(c) if self.typing_relay() => {
                self.relay_type(c);
                Vec::new()
            }
            Target::KeyErase if self.typing_relay() => {
                self.accounts.flow.field.pop();
                self.relay_edited();
                Vec::new()
            }
            // Le menu du bouton du compte (accueil).
            Target::AccountMenuSwitch(i) => {
                self.accounts.menu = false;
                self.account_switch(i as usize)
            }
            Target::AccountMenuManage(i) => {
                self.accounts.menu = false;
                self.focus = Target::AccountTop;
                self.account_choose(Setting::AccountManage(i)).unwrap_or_default()
            }
            Target::AccountMenuSignOut(i) => {
                self.accounts.menu = false;
                self.account_choose(Setting::AccountSignOut(i)).unwrap_or_default()
            }
            _ => return None,
        })
    }

    /// Le menu du bouton du compte se voit : l'accueil, avec un compte, sans autre fenêtre par-dessus.
    pub fn account_menu_open(&self) -> bool {
        self.accounts.menu && self.screen == Screen::Home && self.has_accounts() && self.confirm.is_none()
    }

    /// Le bouton du compte en haut de l'accueil : sans compte, la connexion ; avec un compte, son menu.
    pub fn account_top(&mut self) -> Vec<Action> {
        if !self.has_accounts() {
            self.accounts.flow.back_to = None;
            return self.account_sign_in(Screen::Home);
        }
        self.accounts.menu = true;
        self.focus = Target::AccountMenuSwitch(0);
        Vec::new()
    }

    /// Le menu du compte ferme : le focus revient au bouton.
    pub fn account_menu_close(&mut self) {
        self.accounts.menu = false;
        self.focus = Target::AccountTop;
    }

    /// La manette et le clavier pendant le menu du compte (`None` : il n'est pas ouvert) : ses lignes, B le ferme.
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

    /// « Changer de compte » : déconnecté sans confirmation (l'action dit déjà ce qu'elle fait), puis tout de suite la
    /// connexion sur le même relais : la page du relais qui ne reprend pas la personne d'avant (`sign_in_switching`),
    /// ou le code au salon.
    pub fn account_switch(&mut self, i: usize) -> Vec<Action> {
        let Some(a) = self.store.accounts.get(i).cloned() else { return Vec::new() };
        let mut acts = self.account_sign_out(&a.key());
        self.accounts.flow = AccountFlow { attempt: self.accounts.flow.attempt + 1, back_to: Some(Screen::Home), switching: true, ..AccountFlow::default() };
        acts.extend(self.account_start(a.relay.clone(), false));
        acts
    }

    /// Réglages › Comptes : « Gérer le compte », « Se déconnecter », « Ajouter un compte » (`None` : un autre réglage).
    pub fn account_choose(&mut self, s: Setting) -> Option<Vec<Action>> {
        Some(match s {
            Setting::AccountManage(i) => {
                let Some(a) = self.store.accounts.get(i as usize).cloned() else { return Some(Vec::new()) };
                // Au salon et sur Link OS, pas de navigateur : la page du compte en QR code.
                if self.admin_by_qr() {
                    let from = self.screen;
                    self.accounts.flow = AccountFlow { step: AccountStep::Manage(a.key()), attempt: self.accounts.flow.attempt + 1, back_to: Some(from), ..AccountFlow::default() };
                    self.go(Screen::Account);
                    Vec::new()
                } else {
                    vec![Action::OpenUrl(a.console())]
                }
            }
            Setting::AccountSignOut(i) => {
                if let Some(a) = self.store.accounts.get(i as usize) {
                    let c = Confirm::SignOut { account: a.key(), name: a.label() };
                    self.confirm = Some(c);
                    self.focus = Target::ConfirmNo;
                }
                Vec::new()
            }
            Setting::AccountAdd => self.account_add(),
            Setting::AccountOtherRelay => {
                self.accounts.flow.back_to = None;
                self.account_relay_choice(self.screen)
            }
            // « Revoir l'accueil » : ses trois écrans, depuis le premier.
            Setting::WelcomeAgain => {
                self.open_welcome();
                Vec::new()
            }
            // Rallumé : les réglages du relais sont relus (ce qui est plus récent s'applique).
            Setting::SyncSettings => {
                self.store.app.sync_settings = !self.store.app.sync_settings;
                if self.store.app.sync_settings { vec![Action::Save, Action::AccountsRefresh] } else { vec![Action::Save] }
            }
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
            Target::AccountTop
        } else {
            Target::Setting(if self.store.accounts.is_empty() { Setting::AccountAdd } else { Setting::AccountSignOut(0) })
        };
        vec![Action::AccountSignOut(a), Action::Save, Action::AccountsSync]
    }

    /// Les lignes de Réglages › Comptes.
    pub fn account_rows(&self) -> Vec<Row> {
        let row = |setting, label: String, hint: String, kind| Row { setting, label, hint, kind, enabled: true, tag: None };
        let button = |setting, text: &str, style| row(setting, text.to_string(), String::new(), RowKind::Button { text: text.to_string(), style });
        let mut rows = Vec::new();
        if self.store.accounts.is_empty() {
            rows.push(row(Setting::Info, tr("Aucun compte.", "No account.").into(), String::new(), RowKind::Info(String::new())));
            let text = self.connect_label();
            rows.push(row(Setting::AccountAdd, text.clone(), sign_in_help(self.sign_in_by_code()).into(), RowKind::Button { text, style: ButtonStyle::Primary }));
            // Le choix du relais reste toujours à portée, sur le relais public comme sur un relais retenu.
            let other = another_relay_label();
            rows.push(row(Setting::AccountOtherRelay, other.into(), String::new(), RowKind::Button { text: other.into(), style: ButtonStyle::Ghost }));
            rows.push(crate::welcome::again_row());
            rows.extend(self.device_code_row());
            return rows;
        }
        for (i, a) in self.store.accounts.iter().enumerate().take(u8::MAX as usize) {
            let email = if a.account.name.trim().is_empty() { String::new() } else { a.account.email.clone() };
            rows.push(row(Setting::Info, a.label(), email, RowKind::Info(a.relay_label())));
            rows.push(button(Setting::AccountManage(i as u8), tr("Gérer le compte", "Manage account"), ButtonStyle::Ghost));
            rows.push(button(Setting::AccountSignOut(i as u8), tr("Se déconnecter", "Sign out"), ButtonStyle::Danger));
        }
        // Réglages synchronisés : allumé par défaut, gardé sur cet appareil.
        rows.push(row(Setting::SyncSettings, sync_settings_title().into(), sync_settings_help().into(), RowKind::Toggle(self.store.app.sync_settings)));
        let text = tr("Ajouter un compte", "Add an account");
        rows.push(row(Setting::AccountAdd, text.into(), accounts_help().into(), RowKind::Button { text: text.into(), style: ButtonStyle::Ghost }));
        rows.push(crate::welcome::again_row());
        rows.extend(self.device_code_row());
        rows
    }

    /// En bas de Réglages › Comptes : « Code de cet appareil : {code} » et son aide (relais privé) ; rien sans clé.
    fn device_code_row(&self) -> Option<Row> {
        let (label, hint) = device_code_texts(self.accounts.device_code.as_deref()?);
        Some(Row { setting: Setting::Info, label, hint, kind: RowKind::Info(String::new()), enabled: true, tag: None })
    }

    /// Le compte de la page « Gérer le compte » (au salon).
    pub fn managed_account(&self) -> Option<&KnAccount> {
        match &self.accounts.flow.step {
            AccountStep::Manage(key) => self.store.account(key),
            _ => None,
        }
    }
}

/// « Synchroniser les réglages des ordinateurs » (`account::sync_settings_texts` du cœur, recopié : l'interface se
/// compile sans lui).
pub fn sync_settings_title() -> &'static str {
    tr("Synchroniser les réglages des ordinateurs", "Sync computer settings")
}

/// L'aide de l'interrupteur des réglages synchronisés.
pub fn sync_settings_help() -> &'static str {
    tr(
        "Le profil, le format, le débit, le HDR et le mode immersif de chaque ordinateur vous suivent sur vos appareils.",
        "Each computer's profile, format, bitrate, HDR and immersive mode follow you on your devices.",
    )
}

/// L'aide de la rubrique « Comptes ».
pub fn accounts_help() -> &'static str {
    tr("Créer un compte, changer son mot de passe ou le supprimer : sur la page du compte.", "Create an account, change its password or delete it: on the account's page.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Layout;
    use crate::model::{KnUser, Store};

    fn lea() -> KnAccount {
        KnAccount { relay: "share.kybernow.app".into(), token: "secret".into(), account: KnUser { id: "acc_lea".into(), name: "Léa Martin".into(), email: "lea@exemple.org".into() }, ..Default::default() }
    }

    fn computer(station: &str, name: &str, fp: &str) -> KnComputer {
        KnComputer { account: lea().key(), relay: "share.kybernow.app".into(), station: station.into(), name: name.into(), mine: true, admin_fp: Some(fp.into()), ..Default::default() }
    }

    fn tv() -> App {
        crate::i18n::force_english(false);
        App::new(Store::default(), Layout::Tv)
    }

    #[test]
    fn signing_in_by_code() {
        let mut app = tv();
        app.go(Screen::Home);
        let acts = app.activate(Target::AccountSignIn);
        assert_eq!(app.screen, Screen::Account);
        assert_eq!(app.accounts.flow.step, AccountStep::Code);
        let attempt = app.accounts.flow.attempt;
        assert_eq!(acts, vec![Action::AccountCode { attempt, relay: String::new() }]);
        // Un code arrive ; un code d'une demande abandonnée est écarté.
        let code = TvCodeUi { code: "KQ7M-4XPA".into(), url_label: "share.kybernow.app/tv".into(), url_complete: "https://share.kybernow.app/compte/appareil?code=KQ7M-4XPA".into(), relay: "share.kybernow.app".into(), expires_at: 1_000 + 600 };
        app.account_code(attempt - 1, Ok(TvCodeUi { code: "AAAA-BBBB".into(), ..code.clone() }));
        assert!(app.accounts.flow.code.is_none());
        app.account_code(attempt, Ok(code.clone()));
        assert_eq!(app.accounts.flow.code.as_ref().map(|c| c.code.as_str()), Some("KQ7M-4XPA"));
        assert_eq!(code.minutes_left(1_000), 10);
        assert_eq!(code.minutes_left(1_000 + 541), 1);
        assert_eq!(waiting_line(10), "En attente de votre téléphone… Le code change dans 10 min.");
        // Refusé sur le téléphone : « Nouveau code ».
        app.account_signed_in(attempt, Err(SignInFail::Denied));
        assert!(app.accounts.flow.denied && app.focus == Target::AccountNewCode);
        let acts = app.activate(Target::AccountNewCode);
        let attempt = app.accounts.flow.attempt;
        assert_eq!(acts, vec![Action::AccountCode { attempt, relay: "share.kybernow.app".into() }]);
        assert!(!app.accounts.flow.denied);
        // Approuvé : le compte est gardé, l'accueil revient, ses ordinateurs sont demandés.
        let acts = app.account_signed_in(attempt, Ok(lea()));
        assert_eq!(acts, vec![Action::Save, Action::AccountsRefresh]);
        assert!(matches!(&app.accounts.flow.step, AccountStep::Done(w) if w == "Léa Martin"), "une page dit que ses ordinateurs arrivent");
        app.back();
        assert_eq!(app.screen, Screen::Home);
        assert_eq!(app.store.accounts.len(), 1);
        assert_eq!(app.toast.as_ref().map(|t| t.0.as_str()), Some("Connecté à Léa Martin."));
    }

    #[test]
    fn another_relay() {
        let mut app = tv();
        app.go(Screen::Home);
        app.activate(Target::AccountSignIn);
        let acts = app.activate(Target::AccountOtherRelay);
        assert_eq!(acts, vec![Action::AccountCancel, Action::TextInput]);
        assert!(app.typing_relay());
        assert_eq!(app.focus, Target::Key('1'));
        for c in "Relais.Exemple.org:9443".chars() {
            app.nav(Nav::Char(c));
        }
        assert_eq!(app.accounts.flow.field, "relais.exemple.org:9443");
        // Vérifié pendant la frappe : « Vérification… », « Continuer » inactif ; 450 ms après la dernière touche, le
        // relais est joint.
        assert_eq!(app.accounts.flow.check, RelayCheck::Checking);
        app.focus = Target::AccountRelayField;
        assert!(app.nav(Nav::Ok).is_empty(), "pas encore vérifié");
        assert!(app.poll_relay_check().is_empty(), "le délai court encore");
        app.accounts.flow.check_at = Some(Instant::now());
        let acts = app.poll_relay_check();
        let seq = app.accounts.flow.check_seq;
        assert_eq!(acts, vec![Action::AccountProbe { seq, relay: "relais.exemple.org:9443".into() }]);
        assert!(app.poll_relay_check().is_empty(), "une fois");
        // Une réponse d'avant la dernière touche est écartée.
        app.account_probed(seq - 1, Err("Le relais ne répond pas.".into()));
        assert_eq!(app.accounts.flow.check, RelayCheck::Checking);
        // Sans comptes : l'état et l'aide du cœur, « Continuer » inactif.
        let none = RelayProbeUi { accounts: false, approval: false, status: "Relais joint · version 0.11.11 · sans comptes".into(), help: Some("Ce relais n'a pas de comptes KyberNow.".into()) };
        app.account_probed(seq, Ok(none));
        assert!(!app.relay_ready());
        assert!(app.nav(Nav::Ok).is_empty());
        // Avec des comptes : « Continuer », et le code (au salon, il ne s'affiche qu'après la vérification).
        let ok = RelayProbeUi { accounts: true, approval: false, status: "Relais joint · version 0.11.11 · comptes activés".into(), help: None };
        app.account_probed(seq, Ok(ok));
        assert!(app.relay_ready());
        let acts = app.nav(Nav::Ok);
        let attempt = app.accounts.flow.attempt;
        assert_eq!(acts, vec![Action::AccountCode { attempt, relay: "relais.exemple.org:9443".into() }]);
        // Un relais sans comptes : retour au champ, le refus dessous.
        app.account_code(attempt, Err("Ce relais n'a pas de comptes KyberNow.".into()));
        assert_eq!(app.accounts.flow.step, AccountStep::OtherRelay);
        assert_eq!(app.accounts.flow.field_message.as_deref(), Some("Ce relais n'a pas de comptes KyberNow."));
        // Retour : un nouveau code du relais public.
        let acts = app.back();
        assert!(matches!(&acts[..], [Action::AccountCode { relay, .. }] if relay.is_empty()));
        // Retour encore : l'accueil, l'attente abandonnée.
        assert_eq!(app.back(), vec![Action::AccountCancel]);
        assert_eq!(app.screen, Screen::Home);
    }

    #[test]
    fn typing_restarts_the_check() {
        let mut app = tv();
        app.go(Screen::Home);
        app.activate(Target::AccountSignIn);
        app.activate(Target::AccountOtherRelay);
        assert_eq!(app.accounts.flow.check, RelayCheck::None);
        app.nav(Nav::Char('a'));
        let seq = app.accounts.flow.check_seq;
        app.accounts.flow.check_at = Some(Instant::now());
        app.poll_relay_check();
        // Une touche de plus pendant la vérification : la réponse en route est écartée, la vérification repart.
        app.nav(Nav::Char('b'));
        app.account_probed(seq, Ok(RelayProbeUi { accounts: true, approval: false, status: String::new(), help: None }));
        assert!(!app.relay_ready() && app.accounts.flow.check == RelayCheck::Checking);
        // Effacé jusqu'au bout : rien sous le champ.
        app.nav(Nav::Erase);
        app.activate(Target::KeyErase);
        assert_eq!((app.accounts.flow.check.clone(), app.accounts.flow.check_at), (RelayCheck::None, None));
        // Un refus du relais : son texte.
        app.nav(Nav::Char('x'));
        app.accounts.flow.check_at = Some(Instant::now());
        app.poll_relay_check();
        let seq = app.accounts.flow.check_seq;
        app.account_probed(seq, Err("Ce n'est pas un relais KyberNow.".into()));
        assert_eq!(app.accounts.flow.check, RelayCheck::Failed("Ce n'est pas un relais KyberNow.".into()));
        assert!(!app.relay_ready());
    }

    /// Relais privé (appareils approuvés), sans comptes : « Demander l'accès » à la place de « Continuer », la demande,
    /// ses relectures toutes les 5 s (10 minutes au plus, tant que l'écran reste ouvert), jusqu'à la décision.
    #[test]
    fn private_relay_request_access() {
        let mut app = tv();
        app.go(Screen::Home);
        app.activate(Target::AccountSignIn);
        app.activate(Target::AccountOtherRelay);
        for c in "prive.exemple.org".chars() {
            app.nav(Nav::Char(c));
        }
        app.accounts.flow.check_at = Some(Instant::now());
        app.poll_relay_check();
        let seq = app.accounts.flow.check_seq;
        let private = RelayProbeUi { accounts: false, approval: true, status: "Relais joint · version 0.11.12 · sans comptes".into(), help: Some("Ce relais n'a pas de comptes KyberNow.".into()) };
        app.account_probed(seq, Ok(private));
        assert!(app.access_offered() && app.access_can_request() && !app.relay_ready());
        // « Demander l'accès » : le bouton principal (A sur le champ aussi) ; une fois.
        app.focus = Target::AccountRelayGo;
        let acts = app.nav(Nav::Ok);
        let (attempt, aseq) = (app.accounts.flow.attempt, app.accounts.flow.access_seq);
        assert_eq!(acts, vec![Action::AccountRequestAccess { attempt, seq: aseq, relay: "prive.exemple.org".into() }]);
        assert_eq!(app.accounts.flow.access, AccessUi::Sending);
        assert!(!app.access_can_request() && app.nav(Nav::Ok).is_empty());
        // Le relais note la demande : le texte du cœur, relu 5 s plus tard.
        let pending = AccessRequestUi { relay: "prive.exemple.org".into(), code: "KQ7M-4XPA".into(), status: "pending".into() };
        let waiting = "En attente de l'accord du gestionnaire… Code de l'appareil : KQ7M-4XPA.".to_string();
        app.account_access(attempt, aseq - 1, Ok((pending.clone(), "ancienne".into())));
        assert_eq!(app.accounts.flow.access, AccessUi::Sending, "une réponse plus ancienne est écartée");
        app.account_access(attempt, aseq, Ok((pending.clone(), waiting.clone())));
        assert_eq!(app.accounts.flow.access, AccessUi::Request { request: pending.clone(), text: waiting.clone() });
        assert!(app.access_waiting() && !app.access_can_request());
        assert!(app.poll_relay_check().is_empty(), "pas avant 5 s");
        app.accounts.flow.access_next = Some(Instant::now());
        assert_eq!(app.poll_relay_check(), vec![Action::AccountAccessStatus { attempt, seq: aseq, request: pending.clone() }]);
        assert!(app.poll_relay_check().is_empty(), "une relecture à la fois");
        // Un relais muet un moment : l'attente continue.
        app.account_access(attempt, aseq, Err("Le relais ne répond pas.".into()));
        assert!(matches!(app.accounts.flow.access, AccessUi::Request { .. }) && app.accounts.flow.access_next.is_some());
        // Dix minutes passées : plus de relecture, « Demander l'accès » revient.
        app.accounts.flow.access_next = Some(Instant::now());
        app.accounts.flow.access_until = Some(Instant::now());
        assert!(app.poll_relay_check().is_empty());
        assert!(!app.access_waiting() && app.access_can_request());
        // Redemandé, puis accepté : « Accès accordé. », plus de relecture.
        app.activate(Target::AccountRelayGo);
        let aseq = app.accounts.flow.access_seq;
        app.account_access(attempt, aseq, Ok((pending.clone(), waiting.clone())));
        app.accounts.flow.access_next = Some(Instant::now());
        let acts = app.poll_relay_check();
        assert_eq!(acts.len(), 1);
        let accepted = AccessRequestUi { status: "accepted".into(), ..pending.clone() };
        app.account_access(attempt, aseq, Ok((accepted, "Accès accordé.".into())));
        assert!(!app.access_waiting() && !app.access_can_request() && app.accounts.flow.access_next.is_none());
        assert!(app.poll_relay_check().is_empty());
        // Une touche : un autre relais, la demande d'avant oubliée.
        app.nav(Nav::Char('x'));
        assert_eq!(app.accounts.flow.access, AccessUi::None);
        assert!(!app.access_offered());
        // Quitter l'écran pendant l'attente arrête les relectures ; une réponse en route est écartée.
        app.accounts.flow.check_at = None;
        app.accounts.flow.check = RelayCheck::Reached(RelayProbeUi { accounts: false, approval: true, status: String::new(), help: None });
        app.activate(Target::AccountRelayGo);
        let (attempt, aseq) = (app.accounts.flow.attempt, app.accounts.flow.access_seq);
        app.account_access(attempt, aseq, Ok((pending.clone(), waiting.clone())));
        app.back();
        assert!(!app.typing_relay());
        app.accounts.flow.access_next = Some(Instant::now());
        assert!(app.poll_relay_check().is_empty());
        app.activate(Target::AccountOtherRelay);
        assert_eq!(app.accounts.flow.access, AccessUi::None);
        app.account_access(attempt, aseq, Ok((pending, waiting)));
        assert_eq!(app.accounts.flow.access, AccessUi::None);
        // Refusé à l'envoi : le texte du cœur, et le bouton revient.
        let mut app = tv();
        app.activate(Target::AccountSignIn);
        app.activate(Target::AccountOtherRelay);
        app.nav(Nav::Char('p'));
        app.accounts.flow.check_at = None;
        app.accounts.flow.check = RelayCheck::Reached(RelayProbeUi { accounts: false, approval: true, status: String::new(), help: None });
        app.activate(Target::AccountRelayGo);
        let (attempt, aseq) = (app.accounts.flow.attempt, app.accounts.flow.access_seq);
        app.account_access(attempt, aseq, Err("Le relais ne répond pas.".into()));
        assert_eq!(app.accounts.flow.access, AccessUi::Failed("Le relais ne répond pas.".into()));
        assert!(app.access_can_request());
        // Sans appareils approuvés : « Continuer », inactif, comme avant.
        app.accounts.flow.check = RelayCheck::Reached(RelayProbeUi { accounts: false, approval: false, status: String::new(), help: None });
        assert!(!app.access_offered() && app.activate(Target::AccountRelayGo).is_empty());
    }

    /// Réglages › Comptes : « Code de cet appareil : {code} » et son aide en bas, avec la clé de l'appareil ; rien sans.
    #[test]
    fn the_device_code_row() {
        let mut app = tv();
        assert!(app.account_rows().iter().all(|r| !r.label.starts_with("Code de cet appareil")));
        app.accounts.device_code = Some("KQ7M-4XPA".into());
        let rows = app.account_rows();
        let last = rows.last().unwrap();
        // Le texte du cœur (espace fine insécable devant les deux-points).
        assert_eq!((last.label.as_str(), last.setting), ("Code de cet appareil\u{202f}: KQ7M-4XPA", Setting::Info));
        assert!(last.hint.starts_with("Pour un relais privé") && last.hint.ends_with("avant d'accepter cet appareil."));
        assert!(matches!(&last.kind, RowKind::Info(v) if v.is_empty()));
        app.store.put_account(lea());
        assert_eq!(app.account_rows().last().map(|r| r.label.clone()), Some("Code de cet appareil\u{202f}: KQ7M-4XPA".into()));
        crate::i18n::force_english(true);
        assert_eq!(app.account_rows().last().map(|r| r.label.clone()), Some("Code of this device: KQ7M-4XPA".into()));
        assert_eq!(request_access_label(), "Request access");
        crate::i18n::force_english(false);
        assert_eq!(request_access_label(), "Demander l'accès");
    }

    #[test]
    fn the_account_button_menu() {
        crate::i18n::force_english(false);
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.go(Screen::Home);
        assert!(app.account_button_visible());
        // Sans compte : la connexion.
        assert!(matches!(&app.activate(Target::AccountTop)[..], [Action::AccountBrowser { .. }]));
        app.back();
        app.go(Screen::Home);
        app.store.put_account(lea());
        assert!(app.account_button_visible(), "avec un compte, il reste");
        assert_eq!(account_button_label(&app.store.accounts), "Léa Martin");
        // Avec un compte : le menu ; B le ferme.
        assert!(app.activate(Target::AccountTop).is_empty());
        assert!(app.account_menu_open());
        assert_eq!(app.focus, Target::AccountMenuSwitch(0));
        app.nav(Nav::Back);
        assert!(!app.account_menu_open());
        assert_eq!(app.focus, Target::AccountTop);
        // « Gérer le compte » au bureau : la page du compte dans le navigateur.
        app.activate(Target::AccountTop);
        assert_eq!(app.activate(Target::AccountMenuManage(0)), vec![Action::OpenUrl("https://share.kybernow.app/compte".into())]);
        assert!(!app.account_menu_open());
        // « Se déconnecter » : la confirmation de toujours, sur l'accueil ; annulée, le focus revient au bouton.
        app.activate(Target::AccountTop);
        app.activate(Target::AccountMenuSignOut(0));
        assert_eq!(app.confirm, Some(Confirm::SignOut { account: lea().key(), name: "Léa Martin".into() }));
        app.activate(Target::ConfirmNo);
        assert_eq!((app.screen, app.focus), (Screen::Home, Target::AccountTop));
        // « Changer de compte » : déconnecté sans confirmation, puis la page du relais qui ne reprend pas la personne
        // d'avant, sur le même relais.
        app.activate(Target::AccountTop);
        let acts = app.activate(Target::AccountMenuSwitch(0));
        let attempt = app.accounts.flow.attempt;
        assert!(app.confirm.is_none() && app.store.accounts.is_empty());
        assert!(matches!(&acts[..], [Action::AccountSignOut(a), Action::Save, Action::AccountsSync, Action::AccountSwitch { attempt: n, relay }] if a.token == "secret" && *n == attempt && relay == "share.kybernow.app"));
        assert_eq!((app.screen, app.accounts.flow.step.clone()), (Screen::Account, AccountStep::Browser));
        // Plusieurs comptes : le premier nommé, « +1 ».
        let hugo = KnAccount { relay: "relais.exemple.org:9443".into(), account: KnUser { id: "acc_2".into(), email: "hugo@exemple.org".into(), ..Default::default() }, ..Default::default() };
        assert_eq!(account_button_label(&[lea(), hugo]), "Léa Martin +1");
    }

    #[test]
    fn switching_account_by_code() {
        let mut app = tv();
        let other = KnAccount { relay: "relais.exemple.org:9443".into(), token: "t2".into(), account: KnUser { id: "acc_2".into(), name: "Hugo".into(), ..Default::default() }, ..Default::default() };
        app.store.put_account(lea());
        app.store.put_account(other);
        app.go(Screen::Home);
        app.activate(Target::AccountTop);
        // Au salon, « Gérer le compte » : le QR code de la page du compte, puis l'accueil.
        app.activate(Target::AccountMenuManage(1));
        assert_eq!(app.managed_account().map(|a| a.console()), Some("https://relais.exemple.org:9443/compte".into()));
        app.back();
        assert_eq!(app.screen, Screen::Home);
        // « Changer de compte » du second : le code, sur son relais.
        app.activate(Target::AccountTop);
        let acts = app.activate(Target::AccountMenuSwitch(1));
        let attempt = app.accounts.flow.attempt;
        assert!(matches!(&acts[..], [Action::AccountSignOut(a), Action::Save, Action::AccountsSync, Action::AccountCode { attempt: n, relay }] if a.token == "t2" && *n == attempt && relay == "relais.exemple.org:9443"));
        assert_eq!(app.store.accounts.len(), 1);
        assert_eq!((app.screen, app.accounts.flow.step.clone()), (Screen::Account, AccountStep::Code));
    }

    #[test]
    fn signing_in_on_the_desktop() {
        crate::i18n::force_english(false);
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.go(Screen::Home);
        // Dès le relais public, l'accueil propose le choix d'un autre relais.
        let mut cv = crate::ui::canvas::Canvas::new();
        cv.resize(1280, 800, 1.0);
        let hits = crate::ui::draw(&app, &mut cv);
        assert!(hits.iter().any(|(t, _)| *t == Target::AccountChooseRelay));
        let acts = app.activate(Target::AccountSignIn);
        let attempt = app.accounts.flow.attempt;
        assert_eq!(acts, vec![Action::AccountBrowser { attempt, relay: String::new() }]);
        assert_eq!(app.accounts.flow.step, AccountStep::Browser);
        // « Annuler » dans la page du relais : l'accueil, tel quel.
        app.account_signed_in(attempt, Err(SignInFail::Cancelled));
        assert_eq!(app.screen, Screen::Home);
        assert!(app.store.accounts.is_empty());
        // Sans compte, le bouton principal ouvre le relais public ; « Un autre relais… » ouvre le choix.
        app.open_settings(true, Screen::Home);
        let acts = app.account_choose(Setting::AccountAdd).unwrap();
        let attempt = app.accounts.flow.attempt;
        assert_eq!(acts, vec![Action::AccountBrowser { attempt, relay: String::new() }]);
        app.back();
        assert_eq!(app.screen, Screen::Settings);
        assert!(app.account_choose(Setting::AccountOtherRelay).unwrap().is_empty());
        assert_eq!((app.screen, app.accounts.flow.step.clone()), (Screen::Account, AccountStep::Relay));
        let acts = app.activate(Target::AccountRelayDefault);
        assert!(matches!(&acts[..], [Action::AccountBrowser { relay, .. }] if relay.is_empty()));
        // Le retour de la page (lien `kybernow://compte`) arrive : connecté, retour aux réglages.
        let attempt = app.accounts.flow.attempt;
        app.account_signed_in(attempt, Ok(lea()));
        assert_eq!(app.screen, Screen::Settings);
        assert_eq!(app.focus, Target::Setting(Setting::AccountAdd));
    }

    /// Dernier relais (docs/relais-prive-et-sso.md, 5) : retenu à chaque connexion réussie ; sans compte, hors de
    /// share.kybernow.app, « Se connecter à {relais} » mène tout droit à ce relais, « Un autre relais… » au choix du
    /// relais ; une connexion sur share.kybernow.app rend « Connecter un compte ».
    #[test]
    fn last_relay_on_the_desktop() {
        crate::i18n::force_english(false);
        assert_eq!(other_than_default(""), None);
        assert_eq!(other_than_default("share.kybernow.app"), None);
        assert_eq!(other_than_default(" SHARE.KyberNow.app:443 "), None, "même relais, autre écriture");
        assert_eq!(other_than_default("relais.exemple.org:9443#sha256:abcd"), Some("relais.exemple.org:9443#sha256:abcd"));
        assert_eq!(sign_in_to("relais.exemple.org:9443#sha256:abcd"), "Se connecter à relais.exemple.org:9443");
        crate::i18n::force_english(true);
        assert_eq!(sign_in_to("relais.exemple.org:9443"), "Sign in to relais.exemple.org:9443");
        crate::i18n::force_english(false);
        let hugo = KnAccount { relay: "relais.exemple.org:9443".into(), token: "t".into(), account: KnUser { id: "acc_2".into(), name: "Hugo".into(), ..Default::default() }, ..Default::default() };
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.go(Screen::Home);
        assert_eq!(app.connect_label(), "Connecter un compte");
        // Connecté par « Un autre relais… » : le relais est retenu (gardé dans le fichier, jamais synchronisé).
        app.open_settings(true, Screen::Home);
        app.account_choose(Setting::AccountOtherRelay);
        app.activate(Target::AccountOtherRelay);
        let attempt = app.accounts.flow.attempt;
        let acts = app.account_signed_in(attempt, Ok(hugo.clone()));
        assert!(acts.contains(&Action::Save));
        assert_eq!(app.store.app.last_relay, "relais.exemple.org:9443");
        assert_eq!(serde_json::to_value(&app.store.app).unwrap()["last_relay"], "relais.exemple.org:9443");
        // Avec un compte : le bouton du compte montre son nom, rien ne change.
        assert_eq!(app.last_relay(), None);
        // Déconnecté : « Se connecter à relais.exemple.org:9443 », qui ouvre la page de ce relais tout droit.
        app.account_sign_out(&hugo.key());
        app.go(Screen::Home);
        assert_eq!(app.connect_label(), "Se connecter à relais.exemple.org:9443");
        let acts = app.activate(Target::AccountSignIn);
        let attempt = app.accounts.flow.attempt;
        assert_eq!(acts, vec![Action::AccountBrowser { attempt, relay: "relais.exemple.org:9443".into() }]);
        assert_eq!(app.accounts.flow.step, AccountStep::Browser);
        app.account_signed_in(attempt, Err(SignInFail::Cancelled));
        assert_eq!(app.screen, Screen::Home);
        // Le bouton du compte, la carte : le même relais.
        assert!(matches!(&app.activate(Target::AccountTop)[..], [Action::AccountBrowser { relay, .. }] if relay == "relais.exemple.org:9443"));
        app.back();
        // Réglages › Comptes : « Se connecter à … » tout droit, et « Un autre relais… » dessous : le choix du relais.
        app.open_settings(true, Screen::Home);
        let rows = app.account_rows();
        assert_eq!((rows[1].setting, rows[1].label.as_str()), (Setting::AccountAdd, "Se connecter à relais.exemple.org:9443"));
        assert_eq!((rows[2].setting, rows[2].label.as_str()), (Setting::AccountOtherRelay, "Un autre relais…"));
        assert!(matches!(&app.account_choose(Setting::AccountAdd).unwrap()[..], [Action::AccountBrowser { relay, .. }] if relay == "relais.exemple.org:9443"));
        app.back();
        assert_eq!(app.screen, Screen::Settings);
        assert!(app.account_choose(Setting::AccountOtherRelay).unwrap().is_empty());
        assert_eq!((app.screen, app.accounts.flow.step.clone()), (Screen::Account, AccountStep::Relay));
        app.back();
        assert_eq!(app.screen, Screen::Settings);
        // L'accueil vide : « Un autre relais… » à côté ; le choix du relais propose share.kybernow.app.
        app.go(Screen::Home);
        app.activate(Target::AccountChooseRelay);
        assert_eq!((app.screen, app.accounts.flow.step.clone()), (Screen::Account, AccountStep::Relay));
        let acts = app.activate(Target::AccountRelayDefault);
        let attempt = app.accounts.flow.attempt;
        assert!(matches!(&acts[..], [Action::AccountBrowser { relay, .. }] if relay.is_empty()));
        // Connecté sur share.kybernow.app : le relais retenu est remplacé, le bouton redevient « Connecter un compte ».
        app.account_signed_in(attempt, Ok(lea()));
        assert_eq!(app.store.app.last_relay, "share.kybernow.app");
        app.account_sign_out(&lea().key());
        assert_eq!(app.connect_label(), "Connecter un compte");
        assert_eq!(app.account_rows().iter().filter(|r| r.setting == Setting::AccountOtherRelay).count(), 1);
    }

    /// Dernier relais au salon : le code se demande à ce relais (écran des comptes et écran 2 de l'accueil),
    /// « Un autre relais… » reste sur l'écran du code et dans les réglages.
    #[test]
    fn last_relay_by_code() {
        let mut app = tv();
        app.store.app.last_relay = "relais.exemple.org:9443".into();
        app.go(Screen::Home);
        let acts = app.activate(Target::AccountSignIn);
        let attempt = app.accounts.flow.attempt;
        assert_eq!(acts, vec![Action::AccountCode { attempt, relay: "relais.exemple.org:9443".into() }]);
        assert_eq!(relay_line(&app.accounts.flow.relay), "Relais\u{202f}: relais.exemple.org:9443");
        // « Un autre relais… » puis « Retour » : le code du relais d'avant.
        app.activate(Target::AccountOtherRelay);
        assert_eq!(app.accounts.flow.step, AccountStep::OtherRelay);
        assert!(matches!(&app.back()[..], [Action::AccountCode { relay, .. }] if relay == "relais.exemple.org:9443"));
        app.back();
        assert_eq!(app.account_rows().iter().filter(|r| r.setting == Setting::AccountOtherRelay).count(), 1);
        // L'écran 2 de l'accueil : le code de ce relais.
        app.open_welcome();
        let acts = app.activate(Target::WelcomeNext);
        assert!(matches!(&acts[..], [Action::AccountCode { relay, .. }] if relay == "relais.exemple.org:9443"));
    }

    #[test]
    fn computers_of_the_account_on_the_home_screen() {
        let mut app = tv();
        app.store.put_account(lea());
        let a = computer("st_aaaa", "Tour du salon", "sha256:AA");
        let b = computer("st_bbbb", "Atelier", "sha256:BB");
        app.account_computers(&lea().key(), vec![a.clone(), b.clone()]);
        let origins: HashMap<String, String> = HashMap::new();
        app.set_account_hosts(&[a.clone(), b.clone()], origins);
        assert_eq!(app.store.hosts.len(), 2);
        assert!(app.store.hosts.iter().all(|h| h.user.is_empty() && h.password.is_empty() && h.address.is_empty()));
        let id = app.store.account_hosts[0].id.clone();
        // La même liste : mêmes identifiants (réglages et dernière session gardés).
        app.store.host_mut(&id).unwrap().settings.profile = crate::model::Profile::Max;
        app.set_account_hosts(&[a.clone(), b.clone()], HashMap::new());
        assert_eq!(app.store.host(&id).map(|h| h.settings.profile), Some(crate::model::Profile::Max));
        // Vu sur le réseau (même empreinte) : son adresse ; absent : plus d'adresse.
        assert!(app.store.locate_account_hosts(&[("192.168.1.20".into(), 47990, Some("sha256:aa".into()))]));
        assert_eq!(app.store.host(&id).map(|h| (h.address.as_str(), h.port)), Some(("192.168.1.20", 47990)));
        assert!(app.store.locate_account_hosts(&[]));
        assert_eq!(app.store.host(&id).map(|h| h.address.as_str()), Some(""));
        // L'adresse où il a répondu est gardée (docs/comptes.md, « Sur le réseau ou « Hors de chez vous » »), au JSON.
        assert_eq!(app.store.account_hosts[0].lan, "https://192.168.1.20:47990");
        assert!(serde_json::to_string(&app.store.account_hosts[0]).unwrap().contains(r#""lan":"https://192.168.1.20:47990""#));
        // Joint à une adresse connue sans la découverte : elle devient la sienne, et la découverte ne la lui retire pas.
        assert!(app.store.reached_account_host(&id, Some(("192.168.1.42".into(), 9443))));
        assert_eq!(app.store.host(&id).map(|h| (h.address.as_str(), h.port)), Some(("192.168.1.42", 9443)));
        assert_eq!(app.store.account_hosts[0].lan, "https://192.168.1.42:9443");
        assert!(!app.store.locate_account_hosts(&[]));
        assert_eq!(app.store.host(&id).map(|h| h.address.as_str()), Some("192.168.1.42"));
        // Plus de réponse là : il perd l'adresse, la gardée reste (le PC peut être éteint).
        assert!(app.store.reached_account_host(&id, None));
        assert_eq!(app.store.host(&id).map(|h| h.address.as_str()), Some(""));
        assert_eq!(app.store.account_hosts[0].lan, "https://192.168.1.42:9443");
        assert!(!app.store.reached_account_host(&id, None));
        // L'ordinateur n'est plus sur le compte : il quitte l'accueil.
        let acts = app.account_unknown_computer(&id, "Cet ordinateur n'est plus sur votre compte.".into());
        assert_eq!(acts, vec![Action::Save, Action::AccountsSync]);
        assert_eq!(app.store.account_computers, vec![b.clone()]);
        app.set_account_hosts(std::slice::from_ref(&b), HashMap::new());
        assert!(app.store.host(&id).is_none());
        // La session d'appareil fermée : le compte et ses ordinateurs partent.
        let acts = app.account_signed_out(&lea().key(), "Ce compte a été déconnecté de cet appareil : reconnectez-vous.".into());
        assert_eq!(acts, vec![Action::Save, Action::AccountsSync]);
        assert!(app.store.accounts.is_empty() && app.store.hosts.is_empty() && app.store.account_hosts.is_empty());
    }

    #[test]
    fn the_accounts_section() {
        let mut app = tv();
        app.open_settings(true, Screen::Home);
        let rows = app.account_rows();
        assert_eq!(rows[0].label, "Aucun compte.");
        assert_eq!(rows[1].setting, Setting::AccountAdd);
        assert_eq!(rows[2].setting, Setting::AccountOtherRelay);
        app.store.put_account(lea());
        app.store.put_account(KnAccount { relay: "relais.exemple.org:9443#sha256:abcd".into(), account: KnUser { id: "acc_2".into(), email: "hugo@exemple.org".into(), ..Default::default() }, ..Default::default() });
        let rows = app.account_rows();
        assert_eq!((rows[0].label.as_str(), rows[0].hint.as_str()), ("Léa Martin", "lea@exemple.org"));
        assert_eq!(rows[0].kind, RowKind::Info("share.kybernow.app".into()));
        assert_eq!((rows[3].label.as_str(), rows[3].kind.clone()), ("hugo@exemple.org", RowKind::Info("relais.exemple.org:9443".into())));
        assert_eq!(rows.iter().rev().nth(1).map(|r| r.setting), Some(Setting::AccountAdd));
        // « Gérer le compte » au salon : le QR code de la page du compte.
        app.account_choose(Setting::AccountManage(1));
        assert_eq!(app.managed_account().map(|a| a.console()), Some("https://relais.exemple.org:9443/compte".into()));
        app.back();
        assert_eq!(app.screen, Screen::Settings);
        // « Se déconnecter », confirmé.
        app.account_choose(Setting::AccountSignOut(0));
        assert_eq!(app.confirm, Some(Confirm::SignOut { account: lea().key(), name: "Léa Martin".into() }));
        let acts = app.activate(Target::ConfirmYes);
        assert!(matches!(&acts[..], [Action::AccountSignOut(a), Action::Save, Action::AccountsSync] if a.token == "secret"));
        assert_eq!(app.store.accounts.len(), 1);
        assert_eq!(sign_out_question("Léa Martin"), "Se déconnecter de Léa Martin ?");
    }

    #[test]
    fn origin_badges_only_with_an_account() {
        let mut app = tv();
        app.accounts.origins.insert("a".into(), "Appairé".into());
        assert_eq!(app.origin("a"), None);
        app.store.put_account(lea());
        assert_eq!(app.origin("a"), Some("Appairé"));
    }

    #[test]
    fn the_token_stays_out_of_the_logs() {
        assert!(!format!("{:?}", lea()).contains("secret"));
        let json = serde_json::to_value(lea()).unwrap();
        assert_eq!(json["token"], "secret", "gardé entier dans le fichier");
        assert_eq!(crate::model::relay_label("relais.exemple.org:443"), "relais.exemple.org");
    }
}
