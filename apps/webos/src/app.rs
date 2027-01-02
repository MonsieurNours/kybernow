//! L'état de l'interface et ce que font les touches : sans rien du
//! téléviseur (ni SDL, ni cœur), pour que les écrans se dessinent aussi sur
//! l'ordinateur de développement (captures, `scripts/preview.sh`).
//!
//! Chaque élément qu'on peut choisir est une `Target` ; les écrans les
//! inscrivent avec leur rectangle à chaque dessin. Les flèches vont à la plus
//! proche dans leur direction (navigation spatiale, comme au focus des
//! téléviseurs), le pointeur de la Magic Remote à celle qu'il survole. Les
//! choix rendent des `Action`, que le pilote du téléviseur (`device`) exécute.

pub use kybernow_ui::pairing::PairEnd;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use tiny_skia::Pixmap;

use crate::i18n::{english, tr};
use crate::model::{Host, Profile, Store, WakeTarget};
pub use kybernow_ui::lend::{LendAvail, LendState, LendSlotUi, LendLive, BorrowSource, BorrowUi, waiting_for, ask_host, LendSteam, lend_duration_label, LendHostState, LendNoticeKind, LendRequestUi, LendHostView, LendOp, InviteUi, invitation_added_notice, BorrowSessionUi, LendCodeUi, LEND_DURATIONS, LEND_DURATION_DEFAULT};
pub use kybernow_ui::share::{relay_wait, ShareRelay, ShareRole, ShareAvail, ShareGuest, guests_label, guest_title, ShareMove, watch_stop_word, watch_title, ShareQuality, requests_label, watch_word, watch_screen_word};
// Pour les captures et les essais (`preview.rs`).
#[cfg(any(test, not(feature = "device")))]
pub use kybernow_ui::lend::time_left_label;
#[cfg(any(test, not(feature = "device")))]
pub use kybernow_ui::share::{RELAY_LINK_WAIT, app_label, duration_label};

/// Un rectangle à l'écran (1920 × 1080).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }

    fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

/// Une touche de navigation : télécommande, manette (menu), clavier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    Left,
    Right,
    Ok,
    Back,
    /// Bouton Y / △ de la manette, ou le bouton … de la télécommande : options.
    Options,
    /// Touche verte de la télécommande : « Rejoindre avec un code » (KyberNow Share).
    Join,
    /// X de la manette : ajouter un ordinateur ; ☰ : réglages de l'app ; L1 et R1 : profil précédent, suivant (l'accueil).
    Add,
    Menu,
    PrevTab,
    NextTab,
    Char(char),
    Erase,
}

/// État d'un ordinateur vu sur le réseau (sondage d'Admin).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Online {
    #[default]
    Unknown,
    Online,
    /// Absent du réseau, joignable par le relais (« Hors de chez vous », docs/relais.md).
    Away,
    Offline,
}

/// Par où passe une session (`RouteTransport` du cœur) : « Direct », « Par le relais », « Par le relais (TCP) »
/// (repli quand l'UDP ne passe pas : bon pour regarder, moins pour jouer).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PathKind {
    #[default]
    Direct,
    Relay,
    RelayTcp,
    /// Hors de chez soi, d'un appareil à l'autre (docs/connexion-directe.md).
    DirectAway,
}

impl PathKind {
    /// La ligne « Chemin » des statistiques (docs/link-ui.md, « Hors de chez vous »).
    pub fn label(self) -> &'static str {
        match self {
            PathKind::Direct => tr("Direct", "Direct"),
            PathKind::Relay => tr("Par le relais", "Via the relay"),
            PathKind::RelayTcp => tr("Par le relais (TCP)", "Via the relay (TCP)"),
            PathKind::DirectAway => tr("Connexion directe", "Direct connection"),
        }
    }

    /// Par le relais, quel que soit le transport : la tuile « Par le relais ».
    pub fn via_relay(self) -> bool {
        self != PathKind::Direct
    }

    /// Le nom gardé dans « Dernière session » : `direct`, `relay`, `relay_tcp`.
    pub fn as_str(self) -> &'static str {
        match self {
            PathKind::Direct => "direct",
            PathKind::Relay => "relay",
            PathKind::RelayTcp => "relay_tcp",
            PathKind::DirectAway => "direct_away",
        }
    }
}

/// Le chemin d'une session tel que `Platform::on_route` le donne : le transport et les allers-retours (ms)
/// téléviseur ↔ relais et relais ↔ Station, quand ils sont mesurés.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct RouteUi {
    pub kind: PathKind,
    pub rtt_client: Option<f64>,
    pub rtt_station: Option<f64>,
}

impl RouteUi {
    /// L'aller-retour de bout en bout par le relais, en ms (téléviseur ↔ relais, puis relais ↔ Station).
    pub fn total_ms(&self) -> Option<f64> {
        Some(self.rtt_client? + self.rtt_station?)
    }
}

/// Ce qu'on sait d'un ordinateur depuis le dernier sondage.
#[derive(Clone, Debug, Default)]
pub struct HostLive {
    /// Il prend cet appareil comme écran (docs/ecran-en-plus.md), et un autre pendant une session.
    pub near: kybernow_ui::near::Able,
    pub online: Online,
    /// La Station sait créer un écran virtuel (`None` : pas encore sondée).
    pub virtual_display: Option<bool>,
    /// Gardée d'un sondage à l'autre, même hors ligne.
    pub station: StationKnown,
    pub problem: Option<Problem>,
    /// Compte créé pour cet appareil par le code, d'après Admin (`None` :
    /// Admin ne le dit pas ; sur ce téléviseur, tout compte vient du code).
    pub own_device: Option<bool>,
    /// Ce que ce téléviseur peut régler de l'ordinateur, sur ce réseau.
    pub rights: Option<crate::computer::Rights>,
    /// KyberNow Share : ce que « Partager » peut faire avec cet ordinateur (`Info::share`) ; `None` : pas
    /// encore su.
    pub share: Option<ShareAvail>,
    /// Prêt de l'ordinateur : ce que « Prêter l'ordinateur… » peut faire (`Info::lend`), et, hors session, la vue du
    /// prêt quand il est activé (l'accueil dit « Prêté à {prénom} » et propose « Reprendre l'ordinateur »).
    pub lend: Option<LendAvail>,
    pub lend_view: Option<LendHostView>,
    /// Le HDR que la Station propose (`info.hdr`) ; `None` : pas encore sondée.
    pub hdr: Option<StationHdr>,
    /// L'ordinateur ne crée pas les manettes de l'appareil (`gamepads` de `GET /api/stream/info`, Station Mac tant
    /// qu'Apple n'a pas accordé son droit) : « Manettes indisponibles sur cet ordinateur » (docs/link-ui.md).
    pub pads_unavailable: bool,
    /// Elle sait créer une DualSense ; `None` : elle ne le dit pas.
    pub dualsense: Option<bool>,
    /// Mise à jour des Stations : le bandeau, la puce et l'avis, calculés par la couche appareil avec le cœur
    /// (`station_offer`) à chaque tour de boucle.
    pub offer: crate::station_offer::StationOffer,
    /// Hors de chez soi, la Station laisse cet appareil la mettre à jour (`station_offer::look_away`).
    pub far_update: bool,
}

/// Le HDR que la Station annonce (`GET /api/stream/info` : `hdr: { available, reason }`), miroir de celui du cœur
/// (l'interface seule n'a pas le cœur).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StationHdr {
    Available,
    /// Station d'avant le HDR, ou Admin réglé sur « Jamais » (`reason: "off"`).
    Off,
    /// Windows d'avant Windows 11 24H2.
    Windows,
    /// Encodeur sans 10 bits.
    Encoder,
    /// Sans écran virtuel, l'écran du PC est en SDR (`reason: "display"`).
    Display,
}

/// Pourquoi la puce « HDR » est inactive, la première raison qui s'applique (docs/hdr.md, « Quand le HDR n'est pas
/// possible » ; textes : docs/link-ui.md, « HDR »).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HdrReason {
    Station,
    Windows,
    Encoder,
    Format,
    Decoder,
    PcDisplay,
}

impl HdrReason {
    pub fn text(self) -> &'static str {
        match self {
            HdrReason::Station => tr("L'ordinateur ne propose pas le HDR.", "The computer doesn't offer HDR."),
            HdrReason::Windows => tr("Le HDR demande Windows 11 24H2 sur l'ordinateur.", "HDR needs Windows 11 24H2 on the computer."),
            HdrReason::Encoder => tr("La carte graphique de l'ordinateur ne fait pas le HDR.", "The computer's graphics card doesn't do HDR."),
            HdrReason::Format => tr("Le HDR demande le format HEVC ou AV1.", "HDR needs the HEVC or AV1 format."),
            HdrReason::Decoder => tr("Cet appareil ne décode pas le HDR.", "This device can't decode HDR."),
            HdrReason::PcDisplay => tr("L'écran de l'ordinateur n'est pas en HDR.", "The computer's display isn't in HDR."),
        }
    }
}

/// La puce « HDR » d'un ordinateur : son choix (`HostSettings::hdr`), et la raison quand elle est inactive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HdrUi {
    pub on: bool,
    pub reason: Option<HdrReason>,
}

impl HdrUi {
    pub fn available(&self) -> bool {
        self.reason.is_none()
    }

    /// Ce que la session demandera : la puce active et allumée.
    pub fn lit(&self) -> bool {
        self.on && self.available()
    }

    /// L'aide : la raison quand elle est inactive.
    pub fn help(&self) -> &'static str {
        self.reason.map(HdrReason::text).unwrap_or_else(hdr_help)
    }
}

/// « Couleurs plus riches et lumières plus vives, sur cet écran HDR. »
pub fn hdr_help() -> &'static str {
    tr("Couleurs plus riches et lumières plus vives, sur cet écran HDR.", "Richer colours and brighter highlights, on this HDR screen.")
}

/// La rubrique Image : l'aide du réglage « HDR ».
pub fn hdr_setting_help() -> &'static str {
    tr(
        "Couleurs plus riches et lumières plus vives, sur cet écran HDR. Le texte net (4:4:4) n'existe pas en HDR.",
        "Richer colours and brighter highlights, on this HDR screen. Sharp text (4:4:4) doesn't exist in HDR.",
    )
}

/// La Station, pour la rubrique « Station » (`Info::station` du cœur).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StationLive {
    pub version: String,
    /// Une version plus récente, signée par KyberNow, est publiée.
    pub update_available: bool,
    pub update_version: Option<String>,
    /// … et elle s'installe depuis un appareil.
    pub installable: bool,
    /// … ou elle s'installe avec l'installateur, sur l'ordinateur.
    pub requires_setup: bool,
    pub installing: bool,
    pub restarting: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum StationKnown {
    /// Pas encore sondée.
    #[default]
    Unknown,
    /// Station 0.4.9 ou plus ancienne (`info` sans `station`), avec la
    /// version d'Admin si elle la donne : ni redémarrage ni mise à jour d'ici.
    Old(Option<String>),
    Info(StationLive),
}

/// Ce qu'Admin refuse au sondage, dit sous le nom de l'ordinateur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// Compte refusé (401) : retiré dans Admin.
    Refused,
    /// Certificat changé : Station réinstallée.
    Reinstalled,
}

/// Un sondage d'Admin (`GET /api/stream/info`).
#[derive(Clone, Debug, Default)]
pub struct Polled {
    /// Ce qu'elle sait faire des appareils proches ; `None` : elle n'a pas répondu.
    pub near: Option<kybernow_ui::near::Able>,
    pub online: bool,
    /// Absent du réseau, mais le relais le dit connecté : « Hors de chez vous » (jamais avec `online`).
    pub away: bool,
    /// Le relais que la Station donne (`info.relay`), à garder pour l'ordinateur ; `None` : pas de relais réglé chez
    /// lui (sans réponse, `online` faux : rien ne change).
    pub relay: Option<crate::model::HostRelay>,
    pub os: Option<String>,
    pub gpu: Option<String>,
    pub av1: bool,
    pub virtual_display: Option<bool>,
    pub station: StationKnown,
    pub problem: Option<Problem>,
    /// Les cartes réseau pour le réveil (vide avec une Station 0.4.9).
    pub wake: Vec<WakeTarget>,
    pub own_device: Option<bool>,
    pub rights: Option<crate::computer::Rights>,
    pub share: Option<ShareAvail>,
    pub lend: Option<LendAvail>,
    pub lend_view: Option<LendHostView>,
    /// Le HDR que la Station propose (`Off` pour une Station d'avant le HDR).
    pub hdr: Option<StationHdr>,
    /// L'ordinateur ne crée pas les manettes (`Info::gamepads_available` faux).
    pub pads_unavailable: bool,
    /// Elle sait créer une DualSense ; `None` : elle ne le dit pas.
    pub dualsense: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StationOp {
    Restart,
    Update,
}

/// Refus d'un redémarrage ou d'une mise à jour (`StationError` du cœur).
#[derive(Clone, Debug, PartialEq)]
pub enum StationRefusal {
    /// Un appareil est en session (son nom, si Admin le donne).
    InSession(Option<String>),
    TooSoon,
    /// Station 0.4.9 ou plus ancienne.
    Unsupported,
    RequiresSetup,
    /// Coupé, la demande de mise à jour partie (`StationError::may_have_started`).
    Cut,
    /// Le message d'Admin ou du cœur : rien à installer, déjà en cours, injoignable…
    Other(String),
}

/// Où en est un redémarrage ou une mise à jour de la Station.
#[derive(Clone, Debug, PartialEq)]
pub enum StationPhase {
    Idle,
    /// Demande envoyée. Pour une mise à jour, Admin télécharge et vérifie le
    /// paquet avant de répondre (quelques minutes au plus).
    Asking(StationOp),
    /// Acceptée : la Station s'arrête, puis revient (sondée toutes les 2 s) ;
    /// `down` : vue arrêtée ; `target` : la version attendue.
    Waiting { op: StationOp, since: Instant, down: bool, target: Option<String> },
}

/// La rubrique Station d'un ordinateur : l'opération en cours et le dernier message.
#[derive(Clone, Debug)]
pub struct StationUi {
    pub host: String,
    pub phase: StationPhase,
    pub message: Option<String>,
    /// Le message est celui d'un retour réussi (« La Station a redémarré. », « KyberNow Station {v} est en place. »).
    pub done: bool,
}

/// Fenêtre de confirmation, par-dessus les réglages.
#[derive(Clone, Debug, PartialEq)]
pub enum Dialog {
    /// « Retirer {nom} de cet appareil ? »
    Remove { host: String, name: String },
    /// Un appareil est en session : redémarrer ou mettre à jour quand même.
    Force { host: String, op: StationOp, device: String },
    /// Prêt de l'ordinateur : « Rendre l'ordinateur à {hôte} ? » (la session d'emprunt).
    GiveBack { host: String },
    /// Comptes KyberNow : « Se déconnecter de {compte} ? » (la clé du compte, son nom).
    SignOut { account: String, name: String },
    /// Accueil et compte KyberNow : « Hors de chez vous ? », sur « Se connecter » d'un ordinateur appairé absent du
    /// réseau, sans compte (`crate::welcome`).
    Away { host: String, name: String },
    /// Un réglage de l'ordinateur que sa Station demande de confirmer : ce qu'elle en dit, et la même demande.
    Computer { host: String, text: String, path: String, body: serde_json::Value },
}

/// Attente au plus du retour de la Station : redémarrage, mise à jour.
const RESTART_WAIT: u64 = 180;
const UPDATE_WAIT: u64 = 300;
/// Après un réveil, l'ordinateur est sondé toutes les 2 s, 2 min au plus.
pub const WAKE_WAIT: u64 = 120;
/// Une session finie d'ailleurs : le temps de savoir si l'ordinateur vient d'être prêté.
const ELSEWHERE_WAIT: u64 = 12;

/// Une Station trouvée sur le réseau (mDNS `_kybernow._tcp`), pas encore ajoutée.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub name: String,
    pub address: String,
    pub port: u16,
    pub fingerprint: Option<String>,
}

impl Found {
    /// Ce qui désigne cet ordinateur dans une liste qui change : son empreinte, sinon son adresse.
    pub fn key(&self) -> String {
        self.fingerprint.clone().unwrap_or_else(|| format!("{}:{}", self.address, self.port))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum NetKind {
    #[default]
    Unknown,
    Ethernet,
    Wifi,
}

/// Le réseau du téléviseur.
#[derive(Clone, Debug, Default)]
pub struct NetInfo {
    pub kind: NetKind,
    /// Vitesse du lien en Mbit/s (Ethernet : 100 sur les LG).
    pub link_mbps: Option<u32>,
    /// Le réseau du moment, tel que le profil Auto le garde avec son test (`Device::network` du cœur) : « Ethernet »,
    /// le nom du Wi-Fi, ou rien (inconnu).
    pub name: Option<String>,
}

impl NetInfo {
    /// Plafond de débit de la session : la prise Ethernet des LG s'arrête à
    /// 100 Mbit/s (environ 93 utiles), le décodeur à 95.
    pub fn cap_mbps(&self) -> u32 {
        match self.kind {
            NetKind::Ethernet if self.link_mbps.unwrap_or(100) <= 100 => 80,
            _ => 95,
        }
    }
}

/// Ce que sait faire ce téléviseur.
#[derive(Clone, Debug)]
pub struct TvInfo {
    pub model: String,
    pub webos: String,
    pub panel: (u32, u32),
    pub refresh: u32,
    /// Le décodeur du téléviseur (NDL) est là.
    pub decoder: bool,
    pub av1: bool,
    /// Sortie multicanal de NDL : 0 inconnue, 1 impossible, 2 pas d'appareil
    /// multicanal branché, 3 Sortie son numérique pas en Pass-Through, 4 prête.
    pub multichannel: u8,
    /// L'écran du téléviseur est HDR, d'après webOS (`crate::hdr::CONFIGS`) : sans lui, aucune trace du HDR.
    pub hdr: bool,
    /// Le décodeur passe la dalle en HDR (`NDL_DirectVideoSetHDRInfo`) et lit le HEVC Main 10.
    pub hdr_decoder: bool,
}

impl Default for TvInfo {
    fn default() -> Self {
        Self { model: "LG".into(), webos: String::new(), panel: (3840, 2160), refresh: 120, decoder: true, av1: true, multichannel: 0, hdr: true, hdr_decoder: true }
    }
}

/// Une manette branchée (SDL GameController).
#[derive(Clone, Debug, Default)]
pub struct PadInfo {
    /// Joueur (0 à 3).
    pub slot: usize,
    pub name: String,
    pub rumble: bool,
    pub trigger_rumble: bool,
    /// Boutons tenus (bits dans l'ordre de SDL : A, B, X, Y, Back, Guide,
    /// Start, sticks, L1, R1, croix).
    pub buttons: u32,
    /// Sticks et gâchettes (−32768 à 32767).
    pub axes: [i16; 6],
    pub battery: Option<String>,
    /// Moteurs en marche (essai), pour les jauges : 0 à 1.
    pub motors: (f32, f32),
}

/// Étape d'une session, vue par l'interface.
#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    Preparing,
    Connecting,
    /// Dernier recours de la connexion : le cœur redémarre la Station, puis
    /// reprend la connexion du début.
    StationRestarting,
    FirstImages,
    Streaming,
    Reconnecting { attempt: u32, max: u32 },
    Ending,
    Ended { error: Option<String> },
}

/// Mesures de la dernière seconde.
#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub latency_ms: Option<f64>,
    pub fps: f64,
    pub mbps: f64,
    pub lost: u32,
    pub mode: String,
    pub codec: String,
    /// L'image est en HDR : « HDR » après le format.
    pub hdr: bool,
    /// Le trajet d'une image (ms) : capture, encodage, envoi, réseau, décodage, affichage ; `None` : « — ».
    pub path: [Option<f64>; 6],
    /// Les trente dernières secondes : latence, débit.
    pub history: Vec<f64>,
    pub bitrate_history: Vec<f64>,
    /// Le débit demandé, celui du profil ; vrai : le réseau l'a fait baisser.
    pub aim: Option<(u32, u32, bool)>,
    pub rtt_ms: Option<f64>,
    /// La part des images mesurées, en pour cent.
    pub measured: Option<f64>,
    /// Depuis le début de la session : images perdues, paquets perdus, images clés.
    pub session_lost: (u64, u64),
    pub session_keys: u64,
}

impl Stats {
    /// Cette seconde, à la suite de celles d'avant.
    pub fn after(mut self, before: Option<&Stats>, lost: (u32, u32, u32)) -> Stats {
        let keep = |l: &[f64], v: Option<f64>| {
            let mut l = l.to_vec();
            l.extend(v);
            let extra = l.len().saturating_sub(30);
            l.drain(..extra);
            l
        };
        let none = Stats::default();
        let b = before.unwrap_or(&none);
        self.history = keep(&b.history, self.latency_ms);
        self.bitrate_history = keep(&b.bitrate_history, Some(self.mbps));
        self.session_lost = (b.session_lost.0 + u64::from(lost.0), b.session_lost.1 + u64::from(lost.1));
        self.session_keys = b.session_keys + u64::from(lost.2);
        self
    }
}

/// « Vous êtes toujours là ? » (`IdleNotice` du cœur), déjà écrit pour cette personne.
#[derive(Clone, Debug, PartialEq)]
pub struct IdleUi {
    pub id: u64,
    pub title: String,
    pub text: String,
    pub stay: String,
    /// « Il reste {time} ».
    pub left: String,
    /// Secondes avant la fin, comptées depuis `at` ; `None` : elle attend l'enregistrement. `of` : au départ de l'avis.
    pub ends_in: Option<u64>,
    pub of: u64,
    pub at: Instant,
    /// La personne est prévenue de cet envoi-ci : le cœur le sait.
    pub warned: bool,
}

impl IdleUi {
    /// Les secondes qui restent, maintenant.
    pub fn secs(&self) -> Option<u64> {
        self.ends_in.map(|s| s.saturating_sub(self.at.elapsed().as_secs()))
    }
}

/// La fin d'une session inactive : ce qui se dit, et « Revenir » (`None` : l'ordinateur prêté est rendu).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdleEndUi {
    pub text: String,
    pub come_back: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuItem {
    Resume,
    Profile(Profile),
    /// « HDR », cochable, près du profil (écran HDR seulement ; hôte et emprunt).
    Hdr,
    RemoteMouse,
    PadMouse,
    Keys,
    /// « Raccourcis » (docs/link-ui.md, « Raccourcis ») : la liste, plein écran par-dessus le menu ; Retour y revient.
    Shortcuts,
    Stats,
    Gamepads,
    /// KyberNow Share : « Partager » (hôte).
    Share,
    /// KyberNow Share, invité : « Qualité de l'image » (la tuile montre la qualité reçue ; ouvre les cinq choix).
    Quality,
    /// Regarder, avec plusieurs écrans : « Écran » (la tuile montre l'écran regardé ; ouvre la liste).
    Screen,
    /// Par le relais : la tuile « Par le relais » (le chemin ; rien à choisir).
    Route,
    /// Prêt de l'ordinateur, hôte : « Prêter l'ordinateur… ».
    Lend,
    /// Prêt de l'ordinateur, emprunt : « Rendre l'ordinateur » (après sa confirmation).
    GiveBack,
    /// Enregistrement de la session : « Enregistrer » / « Arrêter l'enregistrement » (hôte) ; inactive pour un invité.
    Record,
    Settings,
    /// Console PlayStation : « Couper le son » / « Rétablir le son », « Mettre la console en veille ».
    Mute,
    ConsoleSleep,
    Disconnect,
}

/// Une entrée du menu Touches : son nom, son indication (en petit dessous ; aucune pour « Échap ») et les touches
/// envoyées (scancodes de Windows, comme sur Android).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub name: (&'static str, &'static str),
    pub hint: Option<(&'static str, &'static str)>,
    pub keys: &'static [u16],
}

impl Shortcut {
    pub fn name(&self) -> &'static str {
        tr(self.name.0, self.name.1)
    }

    pub fn hint(&self) -> Option<&'static str> {
        self.hint.map(|(fr, en)| tr(fr, en))
    }
}

const fn key(fr: &'static str, en: &'static str, hint: Option<(&'static str, &'static str)>, keys: &'static [u16]) -> Shortcut {
    Shortcut { name: (fr, en), hint, keys }
}

/// Le menu Touches face à un PC (docs/link-ui.md, « Touches ») : dix entrées, dans cet ordre. Les polices du
/// téléviseur n'ont pas le signe ⊞ : « Windows » à sa place, comme l'app Linux.
pub const SHORTCUTS: [Shortcut; 10] = [
    key("Ctrl + Alt + Suppr", "Ctrl + Alt + Del", Some(("verrouiller, changer", "lock, switch user")), &[0x1D, 0x38, 0xE053]),
    key("Touche Windows seule", "Windows key alone", Some(("menu Démarrer", "Start menu")), &[0xE05B]),
    key("Alt + Tab", "Alt + Tab", Some(("changer d'app", "switch apps")), &[0x38, 0x0F]),
    key("Impr. écran", "Print Screen", Some(("capture", "screenshot")), &[0xE037]),
    key("Windows + D", "Windows + D", Some(("bureau", "desktop")), &[0xE05B, 0x20]),
    key("Windows + L", "Windows + L", Some(("verrouiller", "lock")), &[0xE05B, 0x26]),
    key("Alt + F4", "Alt + F4", Some(("fermer la fenêtre", "close the window")), &[0x38, 0x3E]),
    key("Échap", "Esc", None, &[0x01]),
    key("Gestionnaire des tâches", "Task Manager", Some(("Ctrl + Maj + Échap", "Ctrl + Shift + Esc")), &[0x1D, 0x2A, 0x01]),
    key("F11", "F11", Some(("plein écran", "full screen")), &[0x57]),
];

/// Le même menu face à une Station Mac (docs/link-ui.md, « Face à une Station Mac ») : la touche ⊞ y est ⌘. Les
/// polices du téléviseur n'ont pas les signes ⌘ ⇥ ⌃ ⌥ ⇧ : les noms des touches à leur place. Ces touches partent
/// telles quelles, sans l'échange de « Ctrl agit comme ⌘ ».
pub const MAC_SHORTCUTS: [Shortcut; 5] = [
    key("Cmd + Tab", "Cmd + Tab", Some(("changer d'app", "switch apps")), &[0xE05B, 0x0F]),
    key("Cmd + Espace", "Cmd + Space", Some(("Spotlight", "Spotlight")), &[0xE05B, 0x39]),
    key("Ctrl + Cmd + Q", "Ctrl + Cmd + Q", Some(("verrouiller", "lock")), &[0x1D, 0xE05B, 0x10]),
    key("Maj + Cmd + 5", "Shift + Cmd + 5", Some(("capture", "screenshot")), &[0x2A, 0xE05B, 0x06]),
    key("Option + Cmd + Échap", "Option + Cmd + Esc", Some(("forcer à quitter", "force quit")), &[0x38, 0xE05B, 0x01]),
];

/// Les raccourcis du menu Touches : ceux d'un PC, ou ceux du Mac face à une Station Mac.
pub fn shortcuts(mac: bool) -> &'static [Shortcut] {
    if mac { &MAC_SHORTCUTS } else { &SHORTCUTS }
}

/// La Station est un Mac (« Face à une Station Mac ») : la règle de toutes les apps (`rules::station`).
pub use kybernow_rules::station::station_is_mac;

/// L'avis bref des manettes indisponibles (docs/link-ui.md), montré avec l'icône de manette.
pub fn pads_unavailable_notice() -> &'static str {
    tr("Manettes indisponibles sur cet ordinateur.", "Controllers unavailable on this computer.")
}

// MARK: - KyberNow Share (docs/kybernow-share.md, textes : docs/link-ui.md, « Partage »)


/// Le partage ouvert d'une session d'hôte (`ShareState` du cœur) : le code à six chiffres, le lien des
/// apps (`kybernow://join?…`, celui du QR code), l'adresse du client web (« Copier le lien ») et les
/// invités. Quatre au plus.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ShareView {
    pub code: String,
    pub link: String,
    pub web: String,
    /// Le relais du partage (`None` : pas de relais réglé, ou une Station antérieure). Joint : `link` et `web`
    /// sont ceux du relais (`relay` et `sid`), le partage se rejoint aussi hors de chez soi.
    pub relay: Option<ShareRelay>,
    /// Quand l'app a vu ce code « en préparation » chez le relais pour la première fois (`ShareRelay::Connecting`,
    /// `App::share_reply` et `App::share_guests` le gardent tant que le code reste le même) : l'attente du lien du
    /// relais compte à partir de là, `RELAY_LINK_WAIT` au plus.
    pub relay_since: Option<Instant>,
    /// Les invités acceptés, puis les demandes en attente (`ShareGuest::pending`) : les boutons visent un indice
    /// de cette liste.
    pub guests: Vec<ShareGuest>,
}



impl ShareView {
    /// Les demandes en attente (indice dans `guests`, invité), dans l'ordre d'arrivée.
    pub fn requests(&self) -> Vec<(usize, &ShareGuest)> {
        self.guests.iter().enumerate().filter(|(_, g)| g.pending).collect()
    }

    /// Les invités acceptés (indice dans `guests`, invité).
    pub fn accepted(&self) -> Vec<(usize, &ShareGuest)> {
        self.guests.iter().enumerate().filter(|(_, g)| !g.pending).collect()
    }

    /// Les quatre places sont prises : « Accepter » est inactif (« Quatre invités au plus. »), « Refuser » reste.
    /// Une demande n'a pas de place tant qu'elle n'est pas acceptée.
    pub fn full(&self) -> bool {
        self.accepted().len() >= MAX_GUESTS
    }

    /// Le relais est joint : le partage se rejoint aussi hors de chez soi.
    pub fn relay_joined(&self) -> bool {
        self.relay == Some(ShareRelay::Joined)
    }

    /// L'aide du panneau, selon le relais (docs/link-ui.md, « Partage »).
    pub fn help(&self) -> &'static str {
        if self.relay_joined() {
            tr(
                "Sur le même réseau ou ailleurs : « Rejoindre avec un code » dans KyberNow Link, ou ce lien dans un navigateur. Hors de chez vous, vous acceptez chaque invité.",
                "On the same network or elsewhere: “Join with a code” in KyberNow Link, or this link in a browser. Away from home, you accept each guest.",
            )
        } else {
            tr(
                "Sur le même réseau : « Rejoindre avec un code » dans KyberNow Link, ou ce lien dans un navigateur.",
                "On the same network: “Join with a code” in KyberNow Link, or this link in a browser.",
            )
        }
    }

    /// Le lien du relais se prépare et l'app l'attend encore (`RELAY_LINK_WAIT` au plus depuis qu'elle a vu ce
    /// code en préparation) : le QR code et l'adresse attendent.
    pub fn relay_preparing(&self) -> bool {
        relay_wait::preparing(self.relay, self.relay_since)
    }

    /// L'attente du lien du relais court encore, ou vient de finir : l'écran se redessine jusqu'à un peu après
    /// `RELAY_LINK_WAIT` (l'indicateur d'attente bat, puis le lien du réseau et « Pas encore joignable… » s'affichent).
    pub fn relay_wait_redraw(&self) -> bool {
        relay_wait::redraw(self.relay, self.relay_since)
    }

    /// Sous l'aide du même réseau, pendant que le lien du relais se prépare (avec l'indicateur d'attente).
    pub fn relay_wait_text(&self) -> Option<&'static str> {
        relay_wait::wait_text(self.relay, self.relay_since)
    }

    /// Sous l'aide du même réseau, quand le relais est réglé mais injoignable, ou que son lien s'est fait attendre
    /// plus de `RELAY_LINK_WAIT`.
    pub fn relay_down_text(&self) -> Option<&'static str> {
        relay_wait::down_text(self.relay, self.relay_since)
    }

    /// Garde le moment où l'app a vu ce code en préparation pour la première fois (`before` : le partage d'avant).
    pub fn keep_relay_since(&mut self, before: Option<&ShareView>) {
        self.relay_since = relay_wait::keep_since(self.relay, self.relay_since, before.filter(|b| b.code == self.code).and_then(|b| b.relay_since));
    }
}


pub use kybernow_rules::limits::MAX_GUESTS;

/// Le sous-titre de la tuile « Partager » du menu, et si la tuile est allumée (le partage est ouvert) : « 2 invités »
/// dès qu'il y a un invité accepté (« 1 demande · 2 invités » quand des demandes attendent l'hôte, une demande
/// n'étant pas un invité) ; sinon, le partage ouvert, son code (« 123 456 ») ; sinon « Code et QR code ».
pub fn share_tile(share: Option<&ShareView>) -> (String, bool) {
    match share {
        Some(v) if !v.requests().is_empty() => {
            let asking = requests_label(v.requests().len());
            let sub = if v.accepted().is_empty() { asking } else { format!("{asking} · {}", guests_label(v.accepted().len())) };
            (sub, true)
        }
        Some(v) if !v.accepted().is_empty() => (guests_label(v.accepted().len()), true),
        Some(v) => (format_code(&v.code), true),
        None => (tr("Code et QR code", "Code and QR code").to_string(), false),
    }
}

/// « 123 456 » : le code d'un partage ou d'un prêt ; « 02:14 », « 1:02:14 » : le temps d'un enregistrement.
pub use kybernow_rules::format::{format_code, recording_clock};

/// Ce que fait l'hôte dans le panneau de son partage.
#[derive(Clone, Debug, PartialEq)]
pub enum ShareOp {
    /// « Partager » : ouvre le partage de l'écran principal.
    Open,
    /// « Nouveau code » : les invités déjà là restent.
    NewCode,
    /// Un droit donné ou repris (« Donner les manettes », « Reprendre le clavier et la souris »…) : le rôle voulu.
    Role(String, ShareRole),
    /// « Retirer ».
    Kick(String),
    /// « Accepter » une demande venue par le relais.
    Accept(String),
    /// « Refuser » une demande venue par le relais.
    Refuse(String),
    /// « Arrêter le partage » : tout le monde sort.
    Close,
}

// MARK: - Prêt de l'ordinateur (docs/pret.md ; textes : docs/link-ui.md, « Prêt de l'ordinateur »)

// MARK: - Enregistrement de la session (docs/enregistrement.md ; textes : docs/link-ui.md, « Enregistrement de la session »)

/// Les textes de l'enregistrement pour les tuiles, donnés par le cœur (`RecordingState::ui_json`) dans la langue de l'app.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct RecordingTexts {
    pub record: String,
    pub stop: String,
    pub on_computer: String,
    pub guest_pill: String,
    pub guest_tooltip: String,
    pub disabled: String,
}

/// L'enregistrement de la session, tel que le dit le cœur (`Platform::on_recording`, ou la réponse de
/// `Console::recording`) : miroir de `kybernow_core::recording::RecordingState` (l'interface seule n'a pas le cœur).
/// Absent (`SessionUi::recording` nul) : la Station n'enregistre pas, pas de tuile.
#[derive(Clone, Debug)]
pub struct RecordingUi {
    /// Permis dans Admin (sinon la tuile est estompée et donne la raison en avis).
    pub allowed: bool,
    pub active: bool,
    /// Un invité du partage : il voit, sans rien pouvoir lancer ni arrêter.
    pub guest: bool,
    /// Secondes écoulées sur la Station quand l'état est arrivé, et quand : le temps se compte ensuite ici.
    pub elapsed: u64,
    pub since: Instant,
    pub texts: RecordingTexts,
}

impl RecordingUi {
    /// Secondes écoulées depuis le début, maintenant.
    pub fn secs(&self) -> u64 {
        if self.active { self.elapsed + self.since.elapsed().as_secs() } else { 0 }
    }

    /// « 02:14 », « 1:02:14 » (comme `kybernow_core::recording::clock`).
    pub fn clock(&self) -> String {
        recording_clock(self.secs())
    }

    /// Le menu à tuiles : (titre, sous-titre) ; « Enregistrer » / « Sur l'ordinateur », pendant « Arrêter
    /// l'enregistrement » / « 02:14 » ; un invité : « Enregistrement » / « {nom} enregistre la session. ».
    pub fn tile(&self) -> (String, String) {
        if self.guest {
            (self.texts.guest_pill.clone(), self.texts.guest_tooltip.clone())
        } else if self.active {
            (self.texts.stop.clone(), self.clock())
        } else {
            (self.texts.record.clone(), self.texts.on_computer.clone())
        }
    }

    /// Coupé dans Admin (et rien en cours) : la tuile est estompée et donne la raison en avis.
    pub fn blocked(&self) -> bool {
        !self.guest && !self.allowed && !self.active
    }
}


/// Le formulaire « Ajouter un ordinateur » › « Avec un compte d'ami » : la Station du réseau, l'identifiant, le mot de
/// passe, « Retenir le mot de passe ». `editing` : un ordinateur emprunté dont le mot de passe n'est pas retenu (il est
/// redemandé pour « Emprunter »).
#[derive(Clone, Debug)]
pub struct FriendForm {
    /// La Station choisie (indice dans `App::found`).
    pub station: usize,
    pub login: String,
    pub password: String,
    pub remember: bool,
    pub field: FriendField,
    pub shift: bool,
    pub busy: bool,
    pub message: Option<String>,
    pub editing: Option<String>,
    /// Ouvert par un lien d'invitation (paramètre de lancement) : sa Station (pas de choix parmi celles du réseau),
    /// l'identifiant donné, le prénom de l'hôte pour le titre.
    pub invite: Option<InviteUi>,
    /// L'adresse tapée, d'un ordinateur que le réseau n'annonce pas.
    pub address: String,
    /// La Station à qui le compte ira, une fois son empreinte connue.
    pub to: Option<FriendTo>,
    /// L'empreinte connue, ou donnée par le lien ou l'annonce : une autre arrête tout ; la même se compare quand même.
    pub claimed: Option<String>,
}

#[cfg(test)]
impl FriendForm {
    pub fn fill(&mut self, login: &str, password: &str) {
        (self.login, self.password) = (login.into(), password.into());
    }
}

/// Une Station et son relais.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FriendTo {
    pub address: String,
    pub port: u16,
    pub relay: Option<String>,
    pub sid: Option<String>,
}

fn nothing_answers() -> String {
    kybernow_ui::textes::tx("link.start.address.nothingAnswersAtThisAddress").into()
}

impl Default for FriendForm {
    fn default() -> Self {
        Self { claimed: None, station: 0, login: String::new(), password: String::new(), remember: true, field: FriendField::Login, shift: false, busy: false, message: None, editing: None, invite: None, address: String::new(), to: None }
    }
}

/// L'empreinte d'Admin d'une invitation (`InviteCheck` du cœur).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InviteSeen {
    Known(String),
    Compare(String),
    Wrong,
    Silent,
}

/// Invitations (docs/invitations.md) : « Rejoindre avec un code » est tombé sur un code d'invitation
/// (`ShareError::Invite` du cœur). L'écran « Ajouter {ordinateur} » demande le mot de passe donné avec le code ;
/// `invite::redeem` ajoute l'ordinateur comme un ordinateur appairé, sans que personne ait à l'accepter. Le code
/// lui-même (la Station, le chemin) reste au pilote (`device::jobs`) : l'interface n'a pas le cœur.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InvitationForm {
    /// Le nom de l'ordinateur que dit la Station ; vide pour une Station qui ne le dit pas.
    pub computer: String,
    /// L'empreinte d'Admin, comparée ou déjà connue : sans elle, le mot de passe ne part pas.
    pub compared: Option<String>,
    /// Le mot de passe tapé (majuscules, espaces et tirets ne comptent pas pour la Station).
    pub password: String,
    /// Majuscule du pavé des lettres, pour la touche suivante.
    pub shift: bool,
    /// « Afficher » : le mot de passe en clair ; masqué (des points) sinon.
    pub reveal: bool,
    /// « Ajout de {ordinateur}… » : le mot de passe est parti (15 s au plus).
    pub busy: bool,
    /// Le refus, sous le champ (`InviteError::text` du cœur).
    pub message: Option<String>,
    /// Numéro de l'essai : une réponse d'un essai abandonné (« Annuler », Retour) ne change pas l'écran.
    pub attempt: u32,
}

impl InvitationForm {
    /// Le mot de passe d'une invitation : douze signes, tirets et espaces en plus ; 64 au plus.
    pub const MAX: usize = 64;

    /// Le titre : « Ajouter {ordinateur} » ; sans nom, « Ajouter l'ordinateur » (docs/link-ui.md, « Invitations »).
    pub fn title(&self) -> String {
        match self.computer.trim() {
            "" => tr("Ajouter l'ordinateur", "Add the computer").into(),
            n if crate::i18n::english() => format!("Add {n}"),
            n => format!("Ajouter {n}"),
        }
    }

    /// Pendant l'appel : « Ajout de {ordinateur}… » (« Ajout d'Atelier… »).
    pub fn adding(&self) -> String {
        match self.computer.trim() {
            "" => tr("Ajout de l'ordinateur…", "Adding the computer…").into(),
            n if crate::i18n::english() => format!("Adding {n}…"),
            n => format!("Ajout {}…", crate::i18n::de(n)),
        }
    }

    /// « Ajouter l'ordinateur » peut partir : un mot de passe tapé, pas d'appel en cours.
    pub fn ready(&self) -> bool {
        !self.busy && self.password.chars().any(|c| !c.is_whitespace() && c != '-')
    }
}

/// Le lien d'un partage (`kybernow://join?…`, `share::JoinLink` du cœur) : « Rejoindre un partage », code rempli, vers
/// la seule Station du lien (et son relais).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct JoinLinkUi {
    pub address: String,
    pub port: u16,
    pub fingerprint: Option<String>,
    pub code: String,
    pub relay: Option<String>,
    pub sid: Option<String>,
}

/// Un lien `kybernow://` donné au lancement de l'app (paramètres de lancement de webOS).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkUi {
    /// Un lien d'invitation : l'ajout « Avec un compte d'ami », identifiant rempli.
    Invite(InviteUi),
    /// Un lien de partage : « Rejoindre un partage », code rempli.
    Join(JoinLinkUi),
    /// Un lien d'invitation illisible : « Ce lien d'invitation est illisible. »
    BadInvite,
}

/// « Retirer l'ordinateur de {hôte} de cet appareil ? » (élidé : « d'Hugo »), “Remove {host}'s computer from this
/// device?” : la confirmation de « Retirer cet ordinateur ».
pub fn remove_borrowed_question(host: &str) -> String {
    if crate::i18n::english() { format!("Remove {host}'s computer from this device?") } else { format!("Retirer l'ordinateur {} de cet appareil ?", crate::i18n::de(host)) }
}

/// Le champ que la saisie du compte d'ami remplit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FriendField {
    Login,
    Password,
}



/// Ce que l'invité tient de sa session (une session d'invité n'a pas d'ordinateur dans la liste de l'appareil).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuestUi {
    /// Le nom de l'ordinateur qui partage.
    pub computer: String,
    pub role: ShareRole,
    /// La « Qualité de l'image » choisie (celle de « Rejoindre », puis celle du menu).
    pub quality: ShareQuality,
    /// La qualité reçue (« 1080p · 60 Hz »), telle que `Platform::on_share_image` la donne ; `None` tant que
    /// Kyber n'en sait pas la taille : le menu ne la montre alors pas.
    pub image: Option<String>,
    /// Regarder (droit « Regarder » d'un compte) : l'invité est entré par la carte de l'ordinateur, sans code.
    pub watch: Option<WatchUi>,
}

impl GuestUi {
    /// Ce que montre la tuile du menu : la qualité reçue quand on la connaît, sinon le choix (« Auto »).
    pub fn shown(&self) -> &str {
        self.image.as_deref().unwrap_or(self.quality.label())
    }
}

/// Regarder (docs/comptes.md, « Regarder… » ; mécanique : docs/kybernow-share.md, « Regarder avec un compte » ; textes :
/// docs/link-ui.md, lignes « Regarder… » de « Comptes KyberNow ») : qui regarde est un invité spectateur du partage de
/// l'ordinateur ; son menu est celui d'un invité, avec « Arrêter de regarder » et, avec plusieurs écrans, « Écran ».
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct WatchUi {
    /// L'ordinateur de l'accueil regardé (`Host::id`).
    pub host: String,
    /// Les écrans de l'ordinateur : (identifiant, « Écran 1 — 3840 × 2160 » de `WatchScreen::label`), le principal
    /// d'abord.
    pub screens: Vec<(u32, String)>,
    /// « Écran » se montre (`ShareWatch::menu` : plusieurs écrans, et un partage dont l'écran se change).
    pub menu: bool,
    /// L'écran regardé (`Session::watch_display`, qui suit aussi le choix d'un autre spectateur).
    pub display: u32,
}

impl WatchUi {
    /// Le libellé de l'écran regardé (la tuile du menu) ; « Écran » tant qu'on ne le connaît pas.
    pub fn shown(&self) -> String {
        self.screens.iter().find(|(id, _)| *id == self.display).map(|(_, l)| l.clone()).unwrap_or_else(|| watch_screen_word().into())
    }
}

/// « Regarder… » / “Watch…” : le temps d'entrer dans le partage.
pub fn watch_waiting_word() -> &'static str {
    tr("Regarder…", "Watch…")
}

/// Le champ que la saisie de « Rejoindre un partage » remplit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinField {
    /// Le code à six chiffres.
    Code,
    /// « Votre prénom ».
    Name,
}

/// L'écran « Rejoindre un partage » : le code, le prénom (proposé : le nom de l'appareil, retenu), la
/// « Qualité de l'image » (« Auto » proposé, retenue aussi), la recherche en cours et ce que le cœur a répondu.
#[derive(Clone, Debug)]
pub struct JoinState {
    /// Les chiffres tapés, six au plus.
    pub code: String,
    pub name: String,
    /// « Qualité de l'image » : sous le prénom, cinq choix (`Target::JoinQuality`).
    pub quality: ShareQuality,
    pub field: JoinField,
    /// Majuscule du pavé des lettres (manette), pour la touche suivante.
    pub shift: bool,
    /// « Recherche du partage… » : le code est parti aux ordinateurs du réseau et au relais.
    pub busy: bool,
    /// « En attente de l'accord de l'hôte… » : la demande est partie par le relais, l'hôte n'a pas répondu
    /// (« Annuler » la retire). Toujours avec `busy`.
    pub waiting: bool,
    /// Prêt de l'ordinateur : le code est celui d'un prêt, l'app emprunte (« Préparation de l'ordinateur… »).
    pub lending: bool,
    /// « Revenir » a refait l'emprunt : son code, refusé, veut dire que le prêt a fini.
    pub returning: bool,
    /// Prêt de l'ordinateur : l'emprunt attend l'accord de l'hôte, dont c'est le prénom (« En attente de {hôte}… »).
    pub wait_host: Option<String>,
    /// Le refus du cœur (« Aucun partage avec ce code. Demandez-en un nouveau, ou ouvrez le lien ou le QR code de la personne qui vous invite. »…).
    pub message: Option<String>,
    /// Ouvert par un lien de partage : le code part à sa seule Station (et à son relais), tant que le code tapé est le
    /// sien.
    pub link: Option<JoinLinkUi>,
    /// Numéro de la recherche : une réponse d'une recherche abandonnée n'ouvre rien.
    pub attempt: u32,
    pub started: Instant,
}

impl JoinState {
    pub fn new() -> Self {
        Self { code: String::new(), name: String::new(), quality: ShareQuality::Auto, field: JoinField::Code, shift: false, busy: false, waiting: false, lending: false, returning: false, wait_host: None, message: None, link: None, attempt: 0, started: Instant::now() }
    }

    /// Six chiffres et un prénom : « Rejoindre » peut partir.
    pub fn ready(&self) -> bool {
        self.code.len() == 6 && !self.name.trim().is_empty()
    }
}

impl Default for JoinState {
    fn default() -> Self {
        Self::new()
    }
}

/// Les prénoms ne dépassent pas cette longueur.
pub const NAME_MAX: usize = 24;

/// L'interface de la session.
#[derive(Clone, Debug)]
pub struct SessionUi {
    pub host: String,
    pub name: String,
    pub profile: Profile,
    pub phase: Phase,
    /// L'image est arrivée au moins une fois : une fin d'erreur avant elle
    /// est un échec de la connexion.
    pub streamed: bool,
    pub menu: bool,
    pub keys: bool,
    pub stats: Option<Stats>,
    pub show_stats: bool,
    pub remote_mouse: bool,
    pub pad_mouse: bool,
    /// Capsule passagère (manette branchée, mode changé…).
    pub notice: Option<(String, Instant)>,
    /// Rappeler le mode jeu de la télé (dans le menu).
    pub game_hint: bool,
    pub started: Instant,
    /// KyberNow Share, session d'hôte : le partage ouvert (`None` : pas de partage), son panneau montré, une
    /// demande à Admin en cours, et ce qu'Admin a refusé.
    pub share: Option<ShareView>,
    pub share_panel: bool,
    /// Regarder : le panneau « Écran » (la liste des écrans), ouvert par sa tuile du menu.
    pub watch_panel: bool,
    pub share_busy: bool,
    pub share_error: Option<String>,
    /// « Partager » choisi avant la première réponse d'Admin (`Info::share` pas encore connue) : le panneau attend
    /// cette réponse, puis ouvre le partage ou dit pourquoi il ne peut pas (`App::share_known`).
    pub share_wait: bool,
    /// Quand le partage s'est ouvert, et quand l'hôte l'a arrêté : un signe de vie parti avant ne le défait pas
    /// (`None` : un partage fermé) ni ne le rouvre (comme l'app Mac).
    pub share_opened: Option<Instant>,
    pub share_closed: Option<Instant>,
    /// KyberNow Share, session d'invité : l'ordinateur qui partage et le rôle donné par l'hôte.
    pub guest: Option<GuestUi>,
    /// Le chemin de la session (`Platform::on_route`, au départ puis quand il change) ; `None` tant que le cœur
    /// n'a rien dit : direct.
    pub route: Option<RouteUi>,
    /// La connexion directe hors de chez soi (`Platform::on_direct`) : la phrase du cœur, et si l'interrupteur sert ;
    /// `None` : sur le réseau, ou avec une Station d'avant.
    pub direct: Option<(String, bool)>,
    /// Prêt de l'ordinateur, session d'hôte : la vue du prêt (`Platform::on_lend`, réponses d'Admin), le panneau
    /// « Prêter l'ordinateur… » montré, une demande à Admin en cours, ce qu'Admin a refusé, la durée (indice dans
    /// `LEND_DURATIONS`) et le compte Steam choisis.
    pub lend: Option<LendHostView>,
    pub lend_panel: bool,
    pub lend_busy: bool,
    pub lend_error: Option<String>,
    /// L'hôte vient d'accepter : la session se ferme pour l'ami.
    pub lend_accepted: bool,
    pub lend_duration: usize,
    pub lend_steam: LendSteam,
    /// Prêt de l'ordinateur, session d'emprunt : l'ordinateur d'un ami (« Prêté par {hôte} »).
    pub borrow: Option<BorrowSessionUi>,
    /// Ce téléviseur est un écran de l'ordinateur (docs/ecran-en-plus.md) : à sa droite.
    pub near: Option<bool>,
    /// « HDR » dans le menu (`None` : pas de HDR proposé, écran SDR ou invité) : la puce de l'ordinateur.
    pub hdr: Option<HdrUi>,
    /// Une partie sur une console PlayStation (`host` vaut alors `ps:<host_id>`, jamais un ordinateur).
    pub ps: Option<crate::ps::PsSessionUi>,
    /// « Manettes indisponibles sur cet ordinateur. » a été dit dans cette session (une fois par session).
    pub pads_unavailable_said: bool,
    /// Profil Auto : le bandeau « Autre réseau que celui du test » (montré depuis cet instant, 8 s ou la croix), et
    /// s'il a déjà été décidé pour cette session (une fois, à la première image).
    pub auto_banner: Option<Instant>,
    pub auto_checked: bool,
    /// L'enregistrement de la session (`Platform::on_recording`) ; `None` : la Station n'enregistre pas (pas de
    /// tuile). `recording_busy` : une demande à Admin en cours (une à la fois).
    pub recording: Option<RecordingUi>,
    pub recording_busy: bool,
    /// « Raccourcis » (docs/link-ui.md, « Raccourcis ») : la liste ouverte depuis sa tuile (le menu reste dessous, Retour
    /// y revient) ; l'avis bref de la première image (une fois par session, jamais après une reconnexion) et depuis quand
    /// il se voit.
    pub shortcuts: bool,
    pub shortcuts_reminded: bool,
    pub reminder: Option<(kybernow_ui::shortcuts::Reminder, Instant)>,
    /// La Station a redémarré pendant cette connexion : si l'image n'arrive toujours pas, l'échec le dit.
    pub restarted: bool,
    /// Les commandes de la 0.90 (`crystal_session`) ont pris les touches : rien ne va à l'ordinateur ; et le menu demandé,
    /// qu'elles ouvrent au prochain tour.
    pub held: bool,
    pub menu_asked: bool,
    /// Le son coupé ici, les vibrations coupées, l'image allégée : le temps de la session.
    pub muted: bool,
    pub no_rumble: bool,
    /// « Manette vue par les jeux » (`kybernow_ui::pad_view`), donné au cœur à chaque changement ; et ce qu'il répond.
    pub pads_seen: &'static str,
    pub pads_report: serde_json::Value,
    pub light: bool,
    /// La session d'un autre appareil vient ici (docs/envoyer.md) : elle est encore à lui, puis n'est pas venue.
    pub passing: bool,
    pub not_passed: bool,
    /// Elle est partie chez cet appareil.
    pub gone_to: Option<String>,
    /// Finie d'ici : « Se déconnecter », « Annuler », « Rendre l'ordinateur ». Sinon, et depuis quand, d'ailleurs.
    pub quit: bool,
    pub elsewhere: Option<Instant>,
    /// Prêté, peut-être : sa page attend la réponse de la Station, au plus tard à cette heure.
    pub lend_wait: Option<Instant>,
    /// Une session que personne n'utilise : l'avis, puis la fin.
    pub idle: Option<IdleUi>,
    pub idle_end: Option<IdleEndUi>,
}

impl SessionUi {
    /// Une session qui démarre : la connexion commence.
    pub fn new(host: &str, name: &str, profile: Profile, game_hint: bool) -> Self {
        Self {
            host: host.into(),
            name: name.into(),
            profile,
            phase: Phase::Preparing,
            streamed: false,
            menu: false,
            keys: false,
            stats: None,
            show_stats: false,
            remote_mouse: false,
            pad_mouse: false,
            notice: None,
            game_hint,
            started: Instant::now(),
            share: None,
            share_panel: false,
            watch_panel: false,
            share_busy: false,
            share_error: None,
            share_wait: false,
            share_opened: None,
            share_closed: None,
            guest: None,
            route: None,
            direct: None,
            lend: None,
            lend_panel: false,
            lend_busy: false,
            lend_error: None,
            lend_accepted: false,
            lend_duration: LEND_DURATION_DEFAULT,
            lend_steam: LendSteam::Friend,
            borrow: None,
            near: None,
            hdr: None,
            ps: None,
            pads_unavailable_said: false,
            auto_banner: None,
            auto_checked: false,
            recording: None,
            recording_busy: false,
            shortcuts: false,
            shortcuts_reminded: false,
            reminder: None,
            restarted: false,
            held: false,
            menu_asked: false,
            muted: false,
            no_rumble: false,
            pads_seen: kybernow_ui::pad_view::AUTO,
            pads_report: serde_json::Value::Null,
            light: false,
            quit: false,
            elsewhere: None,
            passing: false,
            not_passed: false,
            gone_to: None,
            lend_wait: None,
            idle: None,
            idle_end: None,
        }
    }

    /// Une session d'emprunt, sur l'ordinateur d'un ami (« Ordinateur de {hôte} »), jamais dans la liste des ordinateurs.
    pub fn borrower(key: &str, b: BorrowSessionUi) -> Self {
        let mut s = Self::new(key, &crate::model::borrowed_title(&b.host), Profile::Jeu, false);
        s.borrow = Some(b);
        s
    }

    /// Il n'en reste qu'une page : partie ailleurs, ou jamais venue. L'appareil peut de nouveau recevoir.
    pub fn passed(&self) -> bool {
        (self.not_passed || self.gone_to.is_some()) && matches!(self.phase, Phase::Ended { .. })
    }

    /// Un état reçu ne change rien à l'écran. Après « Annuler » ou « Se déconnecter », seule la fin compte : des premières images
    /// déjà en route ne rouvrent pas la session. Finie d'ailleurs, l'image reste jusqu'à la raison.
    pub fn deaf_to(&self, ending: bool, ended: bool) -> bool {
        !ended && if self.quit { !ending } else { ending && self.streamed && self.ps.is_none() && !self.visitor() }
    }

    /// Une session sur l'ordinateur de quelqu'un d'autre (invité d'un partage, emprunt) : ni profil, ni réglages, ni
    /// « Partager », ni « Prêter l'ordinateur… ».
    pub fn visitor(&self) -> bool {
        self.guest.is_some() || self.borrow.is_some() || self.near.is_some()
    }

    /// L'ancien panneau refermé avant la réponse d'Admin : le partage qui l'attendait n'ouvre rien.
    fn share_forget(&mut self) {
        if std::mem::take(&mut self.share_wait) {
            self.share_busy = false;
        }
    }

    /// Par où passe la session : « Direct » tant que le cœur n'a pas dit autre chose.
    pub fn path(&self) -> PathKind {
        self.route.map(|r| r.kind).unwrap_or_default()
    }

    /// La session passe par le relais : la tuile « Par le relais » du menu.
    pub fn via_relay(&self) -> bool {
        self.path().via_relay()
    }

    /// Une session d'invité d'un partage (« Invité sur Atelier ») : arrivé en spectateur, jamais dans la
    /// liste des ordinateurs (`key` : une clé propre à la session, que le magasin ne connaît pas).
    pub fn guest(key: &str, computer: &str, role: ShareRole) -> Self {
        let mut s = Self::new(key, &guest_title(computer), Profile::Jeu, false);
        s.guest = Some(GuestUi { computer: computer.into(), role, quality: ShareQuality::Auto, image: None, watch: None });
        s
    }

    /// Une session de qui regarde (« Regarder Atelier ») : un invité spectateur du partage de l'ordinateur, avec ses
    /// écrans (`watch`).
    pub fn watcher(key: &str, computer: &str, role: ShareRole, watch: WatchUi) -> Self {
        let mut s = Self::guest(key, computer, role);
        s.name = watch_title(computer);
        if let Some(g) = s.guest.as_mut() {
            g.watch = Some(watch);
        }
        s
    }

    /// Regarder : la session est celle de qui regarde un ordinateur d'un compte.
    pub fn watch(&self) -> Option<&WatchUi> {
        self.guest.as_ref().and_then(|g| g.watch.as_ref())
    }

    /// « Écran » se montre (menu) : plusieurs écrans, et un partage dont l'écran se change.
    pub fn watch_menu(&self) -> bool {
        self.watch().is_some_and(|w| w.menu)
    }

    /// Ce que dit la tuile rouge d'un invité : « Arrêter de regarder », sinon « Quitter le partage ».
    pub fn leave_label(&self) -> &'static str {
        if self.watch().is_some() { watch_stop_word() } else { tr("Quitter le partage", "Leave") }
    }

    /// Le rôle de l'invité ; `None` pour une session d'hôte.
    pub fn role(&self) -> Option<ShareRole> {
        self.guest.as_ref().map(|g| g.role)
    }

    /// Clavier, souris et Magic Remote en souris vont à l'ordinateur : une session d'hôte, ou un joueur à qui
    /// le clavier et la souris sont donnés.
    pub fn keyboard_mouse(&self) -> bool {
        self.guest.as_ref().is_none_or(|g| g.role.kbm())
    }
}

/// Étapes de l'ajout d'un ordinateur.
#[derive(Clone, Debug, PartialEq)]
pub enum AddStep {
    /// Les ordinateurs du réseau et les autres façons d'ajouter : rien n'est demandé à personne tant que l'on n'a pas choisi.
    List,
    /// L'ordinateur vient d'être ajouté (son identifiant).
    Added(String),
    /// Le code à six chiffres, présenté à chaque Station trouvée.
    Code,
    /// Prêt de l'ordinateur : « Avec un compte d'ami » (une Station du réseau, l'identifiant, le mot de passe).
    Friend,
    /// Invitations : « Ajouter {ordinateur} », le mot de passe donné avec le code d'invitation.
    Invitation,
    /// Adresse et port d'Admin, au pavé.
    Address,
    /// Empreinte du certificat à comparer avec celle d'Admin.
    Verify { address: String, port: u16, fingerprint: String },
    /// La même comparaison, avant que le mot de passe d'un compte d'ami parte.
    FriendVerify { address: String, port: u16, fingerprint: String },
    /// Invitations : l'empreinte d'Admin à comparer avant que le mot de passe parte.
    InviteVerify { fingerprint: String },
    /// « Je ne suis pas devant l'ordinateur » : la même comparaison, avant que le mot de passe d'Admin se demande.
    AwayVerify { address: String, port: u16, fingerprint: String },
    /// Comparée : l'identifiant et le mot de passe choisis à l'installation.
    Access { address: String, port: u16, fingerprint: String },
}

#[derive(Clone, Debug)]
pub struct AddState {
    pub step: AddStep,
    pub code: String,
    /// Stations à qui le code a été présenté : (nom, adresse).
    pub asked: Vec<(String, String)>,
    /// L'adresse et le nom du seul ordinateur à qui le code est destiné.
    pub only: Option<String>,
    /// Ajouté par son adresse : l'adresse, le port et l'empreinte vérifiés, pour lui demander un nouveau code.
    pub verified: Option<(String, u16, String)>,
    pub name: String,
    /// La demande n'a pas abouti : refusée, expirée, sans réponse. `message` dit pourquoi.
    pub declined: bool,
    /// Pas refusée : personne n'a répondu à temps.
    pub expired: bool,
    /// L'empreinte n'est pas la même que dans Admin.
    pub differs: bool,
    pub away: crate::away::Away,
    pub address: String,
    pub message: Option<String>,
    pub busy: bool,
}

/// Une ligne de réglage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    Resolution,
    Fps,
    Codec,
    /// « HDR » (écran HDR seulement).
    Hdr,
    /// « Régler le HDR de cet écran… », sous « HDR » (Réglages › Image).
    HdrCalibrate,
    /// Réglages de l'app : « Réglage du HDR » (écran HDR seulement).
    HdrCalibration,
    Bitrate,
    /// « Débit adaptatif » (carte « Débit », docs/link-ui.md).
    Adaptive,
    GameHint,
    Audio,
    /// Manette vue par l'ordinateur : Xbox 360 ou fidèle.
    Gamepad,
    Combo,
    BackMenu,
    /// « Ctrl agit comme ⌘ » (face à une Station Mac seulement).
    CtrlCommand,
    Transport,
    Reconnect,
    /// Redémarrer la Station, la mettre à jour.
    Restart,
    Update,
    Remove,
    Language,
    /// Mises à jour : stables, ou aussi les bêtas.
    UpdateChannel,
    /// Ouvre l'écran de test des manettes.
    Pads,
    /// Réglages de l'app › Comptes (comptes KyberNow) : « Gérer le compte », « Se déconnecter » (indice dans
    /// `Store::accounts`), « Ajouter un compte » (ou « Se connecter à un compte KyberNow » sans compte).
    AccountManage(u8),
    AccountSignOut(u8),
    AccountAdd,
    /// Réglages de l'app › Comptes : « Revoir l'accueil ».
    WelcomeAgain,
    /// Réglages de l'app › À propos : « Envoyer le journal » (`crate::log_send`).
    SendLog,
    /// Réglages de l'app › Raccourcis : « Voir les raccourcis » (la liste) et « Rappel à chaque session ».
    ShortcutsSee,
    ShortcutsReminder,
}

impl Setting {
    /// Une ligne qui agit (OK) au lieu de changer de valeur (gauche, droite).
    pub fn is_action(self) -> bool {
        matches!(self, Setting::Restart | Setting::Update | Setting::Remove | Setting::Pads | Setting::HdrCalibrate | Setting::HdrCalibration | Setting::AccountManage(_) | Setting::AccountSignOut(_) | Setting::AccountAdd | Setting::WelcomeAgain | Setting::SendLog | Setting::ShortcutsSee)
    }
}

/// Une rubrique des réglages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Picture,
    Sound,
    /// Manettes et Magic Remote, vues par l'ordinateur.
    Controls,
    Network,
    /// Dernière session et cet ordinateur.
    Statistics,
    /// Admin, redémarrer, mettre à jour, compte, retirer.
    Station,
    /// Réglages de l'app : langue, téléviseur, réseau du téléviseur, version.
    Tv,
    /// Réglages de l'app : manettes branchées et leur test.
    Gamepads,
    /// Réglages de l'app : les comptes KyberNow.
    Accounts,
    /// Réglages de l'app : la version, les versions proposées, le journal (en dernier, docs/link-ui.md).
    About,
    /// Réglages de l'app : « Voir les raccourcis », « Rappel à chaque session » (docs/link-ui.md, « Raccourcis »).
    Shortcuts,
}

impl Section {
    pub fn label(self) -> &'static str {
        match self {
            Section::Picture => tr("Image", "Picture"),
            Section::Sound => tr("Son", "Sound"),
            Section::Controls => tr("Commandes", "Controls"),
            Section::Network => tr("Réseau", "Network"),
            Section::Statistics => tr("Statistiques", "Statistics"),
            Section::Station => "Station",
            Section::Tv => tr("Ce téléviseur", "This TV"),
            Section::Gamepads => tr("Manettes", "Controllers"),
            Section::Accounts => tr("Comptes", "Accounts"),
            Section::About => tr("À propos", "About"),
            Section::Shortcuts => crate::shortcuts::entry_label(),
        }
    }
}

/// Réglages de l'ordinateur choisi (docs/link-ui.md : six rubriques, dans cet ordre).
pub const HOST_SECTIONS: [Section; 6] = [Section::Picture, Section::Sound, Section::Controls, Section::Network, Section::Statistics, Section::Station];
/// Réglages de l'app sur ce téléviseur, même sans ordinateur.
pub const APP_SECTIONS: [Section; 5] = [Section::Tv, Section::Accounts, Section::Gamepads, Section::Shortcuts, Section::About];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Home,
    Add,
    /// KyberNow Share : « Rejoindre un partage » (code et prénom).
    Join,
    Settings,
    Gamepads,
    Session,
    /// « Réglage du HDR » : les quatre mires.
    HdrCalibration,
    /// « Ajouter un ordinateur ou une console » › « PlayStation » : comptes, consoles, recevoir, associer.
    PlayStation,
    /// « Réglages de {nom} » d'une console.
    PsSettings,
    /// Comptes KyberNow : le code (et « Un autre relais »), « Gérer le compte ».
    Account,
    /// Profil Auto : le panneau du test (ses quatre étapes, le résumé, l'échec).
    AutoTest,
    /// Accueil au premier lancement : trois écrans (`crate::welcome`).
    Welcome,
    /// « Envoyer le journal » : préparation, envoi, QR code (`crate::log_send`).
    LogSend,
}

/// Ce qu'on peut choisir.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Connect,
    Chip(Profile),
    /// La puce « HDR » de l'ordinateur choisi (à côté du profil), ou de l'ordinateur emprunté (« Emprunter »).
    HdrChip,
    Host(usize),
    Found(usize),
    AddCard,
    /// « Rejoindre avec un code » sur l'accueil.
    JoinCard,
    HostSettings,
    /// Réglages de l'app (bouton de l'accueil).
    AppSettings,
    AddFound(usize),
    AddByAddress,
    Key(char),
    KeyErase,
    KeyOk,
    /// Majuscule du pavé des lettres (le prénom d'un invité).
    KeyShift,
    /// KyberNow Share, invité : les champs de « Rejoindre un partage » et le bouton « Rejoindre ».
    JoinCode,
    JoinName,
    JoinGo,
    /// KyberNow Share, invité : « Qualité de l'image », à « Rejoindre » (les cinq choix sous le prénom).
    JoinQuality(ShareQuality),
    /// « Annuler » : retire la demande en attente de l'accord de l'hôte.
    JoinCancel,
    /// Un des cinq choix du panneau « Qualité de l'image » d'une session d'invité.
    QualityPick(ShareQuality),
    /// Regarder : « Regarder » à côté de « Réglages » sur la carte (avec les deux droits ; seul, c'est le bouton
    /// principal) ; un écran du panneau « Écran » (son identifiant).
    Watch,
    ScreenPick(u32),
    /// KyberNow Share, hôte : le panneau du partage (les deux droits d'un invité : manettes, clavier et souris,
    /// retirer, nouveau code, arrêter, fermer).
    SharePads(usize),
    ShareKbm(usize),
    ShareKick(usize),
    /// « Accepter » et « Refuser » une demande (indice dans `ShareView::guests`).
    ShareAccept(usize),
    ShareRefuse(usize),
    ShareNewCode,
    ShareStop,
    ShareClose,
    /// Prêt de l'ordinateur, ami : la carte d'un ordinateur emprunté (indice dans `Store::borrowed`), « Emprunter »,
    /// « Annuler » pendant l'attente, « Retirer cet ordinateur ».
    Borrowed(usize),
    Borrow,
    BorrowCancel,
    BorrowRemove,
    /// « Ajouter un ordinateur » › « Avec un compte d'ami » : le bouton, la Station, les deux champs, « Retenir le mot
    /// de passe », « Ajouter ».
    AddFriend,
    FriendStation(usize),
    FriendLogin,
    FriendPassword,
    FriendRemember,
    FriendGo,
    /// Invitations : le champ « Mot de passe », « Afficher » / « Masquer », « Ajouter l'ordinateur », « Annuler ».
    InvitationPassword,
    InvitationReveal,
    InvitationGo,
    InvitationCancel,
    /// La fin d'une session d'emprunt sans le prêt : « Revenir ».
    ComeBack,
    /// Prêt de l'ordinateur, hôte : le panneau (durée, compte Steam, « Créer un code », « Annuler le code », accepter
    /// ou refuser une demande, fermer).
    LendDuration(usize),
    LendSteamPick(LendSteam),
    LendCreate,
    LendCancelCode,
    LendAccept(usize),
    LendRefuse(usize),
    LendClose,
    /// Sur l'accueil de l'ordinateur prêté : « Reprendre l'ordinateur », « Reprendre tout de suite ».
    TakeBack,
    TakeBackNow,
    VerifyOk,
    VerifyNo,
    /// « Réglage du HDR » : moins, plus, « Retour », « Suivant » (« Terminer » à la dernière étape), « Annuler »,
    /// « Revenir au réglage automatique ».
    CalLess,
    CalMore,
    CalPrevious,
    CalNext,
    CalCancel,
    CalAuto,
    Section(usize),
    Setting(Setting),
    Pad(usize),
    PadTest(u8),
    Menu(MenuItem),
    Shortcut(usize),
    /// La liste des raccourcis : sa croix « Fermer les raccourcis », une de ses lignes (rien à choisir : le focus va de
    /// ligne en ligne).
    ShortcutsClose,
    ShortcutsRow(usize),
    CancelConnect,
    HintDismiss,
    /// Boutons de la fenêtre de confirmation : agir, annuler.
    DialogOk,
    DialogCancel,
    Back,
    /// L'espace du pavé des lettres (nom d'un compte PSN, clavier de la console).
    KeySpace,
    /// Les écrans des consoles PlayStation (`crate::ps`).
    Ps(crate::ps::PsTarget),
    /// Comptes KyberNow (`crate::accounts`) : « Se connecter à un compte KyberNow » ; sur l'écran du code « Un autre
    /// relais… », « Nouveau code », « Retour » ; « Un autre relais » : le champ « Relais », « Continuer », « Annuler ».
    AccountSignIn,
    AccountOtherRelay,
    AccountNewCode,
    AccountBack,
    AccountRelayField,
    AccountRelayGo,
    AccountRelayCancel,
    /// Le bouton du compte avec un compte (son nom) : son menu ; dans le menu, pour le compte de ce rang, « Changer de
    /// compte », « Gérer le compte », « Se déconnecter ».
    AccountMenu,
    AccountMenuSwitch(u8),
    AccountMenuManage(u8),
    AccountMenuSignOut(u8),
    /// « Envoyer le journal » : « Terminé », et « Nouveau QR code » ou « Réessayer ».
    LogDone,
    LogAgain,
    /// Profil Auto (docs/link-ui.md, « Profil Auto et débit adaptatif ») : dans le panneau du test, « Appliquer »,
    /// « Annuler », « Refaire le test » et « Réessayer » ; « Refaire le test » des réglages de l'ordinateur ; le
    /// bandeau « Autre réseau que celui du test » de la session, son bouton et sa croix.
    AutoApply,
    AutoCancel,
    AutoAgain,
    AutoRetry,
    AutoRetest,
    AutoBannerAgain,
    AutoBannerClose,
    /// Accueil et compte KyberNow (`crate::welcome`) : « Passer » (« Plus tard » à l'écran 3), « Continuer » (« Continuer
    /// sans compte » à l'écran 2) ; la carte du compte de la rangée (« Connecter un compte », sa croix) ; le bandeau
    /// après un appairage (« Connecter un compte », « Plus tard »).
    WelcomeSkip,
    WelcomeNext,
    WelcomeCardConnect,
    WelcomeCardClose,
    WelcomePairedConnect,
    WelcomePairedLater,
    /// Mise à jour des Stations : le bandeau de l'accueil (« Mettre à jour » ou « Réessayer », « Plus tard ») ; l'avis
    /// après une mise à jour de l'app (le bouton principal, « Plus tard » ou « Fermer », « Mettre à jour » d'une ligne).
    OfferUpdate,
    OfferLater,
    NoticeMain,
    NoticeLater,
    NoticeRow(usize),
}

/// Ce que l'app demande au pilote du téléviseur.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Connect { host: String, profile: Profile },
    Save,
    /// Présenter le code aux Stations trouvées à qui il ne l'a pas encore été.
    StartPairing,
    StopPairing,
    PairAddress { address: String, port: u16, fingerprint: String },
    Probe { address: String, port: u16 },
    Wake(String),
    /// Sonder un ordinateur tout de suite.
    Poll(String),
    /// Redémarrer ou mettre à jour la Station ; `force` : même si un appareil
    /// est en session.
    Station { host: String, op: StationOp, force: bool },
    /// KyberNow Share, invité : le code part à la Station qui l'a créé (`share::join_anywhere`), avec la
    /// « Qualité de l'image » choisie (pour « Auto », la sortie du téléviseur et ce que son décodeur suit).
    JoinShare { code: String, name: String, quality: ShareQuality },
    /// KyberNow Share, invité : « Annuler » (ou Retour) pendant l'attente de l'accord de l'hôte : la demande est retirée.
    JoinCancel,
    /// KyberNow Share, invité : la « Qualité de l'image » changée en session (`Session::set_share_quality`, sans
    /// rien relancer de la session).
    ShareQuality(ShareQuality),
    /// Regarder (droit « Regarder » d'un compte) : `share::watch_account` pour cet ordinateur de l'accueil, puis la
    /// session d'invité ; un refus revient en avis (`App::watch_failed`).
    Watch { host: String },
    /// Regarder : un autre écran de l'ordinateur (`Session::watch_screen`).
    WatchScreen(u32),
    /// KyberNow Share, hôte : une demande à Admin pour le partage de la session.
    Share(ShareOp),
    /// Prêt de l'ordinateur, ami : emprunter l'ordinateur emprunté `id` avec ce mot de passe (`lend::borrow`).
    Borrow { id: String, password: String },
    /// « Annuler » pendant l'attente de l'accord de l'hôte (`lend::cancel`).
    BorrowCancel,
    /// « Revenir » : le même emprunt, refait, suivi sous cette source.
    ComeBack(BorrowSource),
    /// « Rendre l'ordinateur » (après sa confirmation) : `Session::give_back`.
    GiveBack,
    /// « Avec un compte d'ami » : le compte vérifié par `lend::status`, puis gardé ; `editing` : un ordinateur déjà
    /// emprunté dont le mot de passe est redemandé.
    /// `relay` et `sid` : le relais de la Station (lien d'invitation), gardés avec l'ordinateur emprunté. L'empreinte est
    /// toujours connue : le mot de passe ne part qu'à cette Station.
    FriendAdd { address: String, port: u16, fingerprint: String, relay: Option<String>, sid: Option<String>, login: String, password: String, remember: bool, editing: Option<String> },
    /// L'empreinte de cette Station, à comparer avant que le compte d'ami parte.
    FriendProbe { address: String, port: u16 },
    /// L'empreinte de l'ordinateur à ajouter sans être devant ; rien ne lui est envoyé.
    AwayProbe { address: String, port: u16 },
    /// Son identifiant et son mot de passe Admin, à l'ordinateur qui a cette empreinte.
    SignIn { attempt: u32, name: String, address: String, port: u16, fingerprint: String, user: String, password: String },
    /// Un emprunt coupé (l'ordinateur d'un ami, son identifiant) : le prêt tient-il encore ?
    LoanCheck(String),
    /// Relire le prêt d'un ordinateur à soi, avant d'y ouvrir un titre.
    Reread(String),
    /// Les appareils proches : un appel au cœur, hors du fil de l'interface.
    Near(kybernow_ui::near::Ask),
    /// Ce téléviseur devient un écran de cet ordinateur : ce que le cœur a rendu, pour ouvrir sa session.
    OpenDisplay { computer: String, right: bool, opened: serde_json::Value },
    /// La session d'un autre appareil vient ici.
    OpenPassage { computer: String, opened: serde_json::Value },
    /// La liste des appareils prêts se regarde, ou non.
    NearLook(bool),
    /// L'écran en plus se retire : ce qui est appuyé se relâche.
    NearRelease,
    /// L'app part pendant qu'une session vient ici : elle reste à l'autre appareil. Déjà prise, elle continue comme une autre.
    NearGiveUp,
    /// Invitations : le mot de passe pour le code d'invitation gardé par le pilote (`invite::redeem`), suivi sous ce
    /// numéro d'essai.
    RedeemInvite { attempt: u32, compared: String, password: String },
    /// Invitations : l'empreinte d'Admin, avant que le mot de passe parte. `hosts` : adresse, port et empreinte des
    /// ordinateurs déjà là.
    InviteLook { attempt: u32, hosts: Vec<(String, u16, String)> },
    /// Prêt de l'ordinateur, hôte, en session : une demande à Admin (code, demandes).
    Lend(LendOp),
    /// Prêt de l'ordinateur, hôte, sur l'accueil : « Reprendre l'ordinateur ».
    LendHome { host: String, op: LendOp },
    /// La vue du prêt, relue : le lien d'un code neuf se prépare.
    LendLook(String),
    /// La session de l'hôte a fini : l'ordinateur est-il prêté ? `expected` : un prêt s'annonçait, on lui laisse 3 s.
    LendAfter { host: String, expected: bool },
    /// Enregistrement de la session, hôte : lancer (`true`) ou arrêter (`Console::recording`, hors du fil de l'interface).
    Recording(bool),
    Rumble { pad: usize, low: u16, high: u16, triggers: bool },
    Shortcut(Vec<u16>),
    /// « Connexion directe » changée pour cet ordinateur : sa session la prend tout de suite, sans arrêter l'image.
    Direct(String, bool),
    /// « Ctrl agit comme ⌘ » changé pour l'ordinateur de la session : elle le prend tout de suite.
    ControlAsCommand(bool),
    SetProfile(Profile),
    /// L'interrupteur « HDR » du menu de session.
    SetHdr(bool),
    /// « Réglage du HDR » : la mire à montrer en HDR par le décodeur du téléviseur (étape, palier) ; `None` : plus
    /// de mire.
    Mire(Option<(crate::mires::Step, usize)>),
    RemoteMouse(bool),
    PadMouse(bool),
    ReleaseAll,
    Disconnect,
    CancelConnect,
    Language,
    /// Chercher une mise à jour maintenant.
    CheckUpdate,
    /// Consoles PlayStation (`crate::ps`).
    Ps(crate::ps::PsAction),
    /// Comptes KyberNow : un code pour ce relais (vide : le relais public) et l'attente de son approbation
    /// (`account::tv_code`, `tv_wait`), suivis sous ce numéro ; « Retour » l'abandonne (`AccountCancel`).
    AccountCode { attempt: u32, relay: String },
    AccountCancel,
    /// « Un autre relais… » : le relais tapé est joint (`account::probe`), sa réponse suivie sous ce numéro.
    AccountProbe { seq: u32, relay: String },
    /// « Demander l'accès » à un relais privé (`account::request_access`) ; la réponse suivie sous ces numéros.
    AccountRequestAccess { attempt: u32, seq: u32, relay: String },
    /// La demande d'accès relue (`account::access_status`), toutes les 5 s pendant 10 minutes au plus.
    AccountAccessStatus { attempt: u32, seq: u32, request: crate::accounts::AccessRequestUi },
    /// « Se déconnecter » : la session d'appareil fermée chez le relais (`account::sign_out`) ; le compte est déjà oublié.
    AccountSignOut(crate::model::KnAccount),
    /// L'étoile d'un titre, hors du fil de l'interface.
    Favourite { host: String, title: String, on: bool },
    /// Les ordinateurs des comptes redemandés au relais (`account::computers`) ; l'accueil refait (`account::merge`).
    AccountsRefresh,
    AccountsSync,
    /// « Envoyer le journal » (`crate::log_send`) : le journal lu, chiffré et déposé sur `relay` (vide : le relais
    /// public) par le cœur, sous ce numéro, `device` dans son en-tête ; puis l'état du dépôt relu, et le dépôt pas
    /// encore ouvert retiré (« Terminé »).
    LogSend { attempt: u32, relay: String, device: String },
    LogCheck { attempt: u32, relay: String, id: String, owner: String },
    LogDiscard { relay: String, id: String, owner: String },
    /// Profil Auto : le test des conditions pour cet ordinateur (`autotest::run` du cœur, sur un fil à part), suivi
    /// sous ce numéro ; « Annuler » l'arrête (`AutoCancel`).
    AutoTest { host: String, attempt: u32 },
    AutoCancel,
    /// Les réglages de l'ordinateur, lus et changés par sa Station (`device::computer`).
    Computer { host: String, ask: crate::computer::Ask },
    /// « Couper le son ici ».
    Mute(bool),
    /// L'image de la session d'après ses réglages, définition et fréquence comprises ; vrai : 1080p à 60 Hz au plus.
    Light(bool),
    /// La personne est là ; elle a l'avis d'inactivité de ce numéro sous les yeux.
    Stay,
    IdleWarned(u64),
    Quit,
}

/// Où en est la recherche de mise à jour.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum UpdateState {
    #[default]
    Unknown,
    Checking,
    UpToDate,
    /// Plus récente, signée : version, canal (`stable`, `beta`), page de la version.
    Available { version: String, channel: String, page: String },
    Failed(String),
}

pub struct App {
    pub store: Store,
    pub screen: Screen,
    pub focus: Target,
    /// Les éléments choisissables du dernier dessin.
    pub hits: Vec<(Target, Rect)>,
    /// L'écran du dernier dessin (et une confirmation ouverte ?), pour `hits`.
    pub hits_for: Option<(Screen, bool)>,
    /// Pointeur de la Magic Remote (hors session), s'il est montré.
    pub pointer: Option<(f32, f32)>,
    pub live: HashMap<String, HostLive>,
    /// Image de chaque ordinateur : son aperçu d'Admin.
    pub images: HashMap<String, Pixmap>,
    pub found: Vec<Found>,
    pub tv: TvInfo,
    pub net: NetInfo,
    pub pads: Vec<PadInfo>,
    pub add: AddState,
    pub section: usize,
    /// Écran des réglages : ceux de l'app (vrai) ou de l'ordinateur choisi.
    pub settings_global: bool,
    /// La rubrique où s'ouvrent les réglages de la 0.90 ; vide : leur liste.
    pub settings_page: &'static str,
    /// Les réglages de chaque ordinateur, tels que sa Station les donne ; celui dont le QR code d'Admin est montré.
    pub desks: HashMap<String, crate::computer::Desk>,
    pub admin_code: Option<String>,
    /// Confirmation ouverte par-dessus les réglages.
    pub dialog: Option<Dialog>,
    /// Redémarrage ou mise à jour de la Station, pour un ordinateur à la fois.
    pub station: Option<StationUi>,
    /// Mise à jour des Stations (docs/link-ui.md) : d'où vient `station` (réglages, bandeau de l'accueil, avis), et
    /// l'avis après une mise à jour de l'app, en plein écran par-dessus l'accueil.
    pub station_origin: crate::station_offer::Origin,
    pub station_notice: Option<crate::station_offer::StationNotice>,
    /// Réveil envoyé à cet ordinateur : « Réveil de l'ordinateur… » jusqu'à
    /// ce qu'il soit en ligne (`WAKE_WAIT` au plus).
    pub waking: Option<(String, Instant)>,
    /// La demande de réveil de cet ordinateur : le texte de l'attente, et celui
    /// d'un ordinateur qui ne revient pas (textes du cœur, docs/reveil.md).
    pub wake_note: Option<(String, String, String)>,
    /// Regarder : l'ordinateur dont l'entrée est demandée (`Action::Watch`), jusqu'à la réponse.
    pub watch_pending: Option<String>,
    pub pad_selected: usize,
    pub session: Option<SessionUi>,
    /// « Voir les raccourcis » : la liste par-dessus les réglages de l'app ; son défilement (des réglages comme de la
    /// session) et ce que son dessin en a mesuré.
    pub shortcuts_settings: bool,
    pub shortcuts_scroll: f32,
    pub shortcuts_view: std::cell::RefCell<crate::shortcuts::ShortcutsView>,
    pub toast: Option<(String, Instant)>,
    /// L'enregistrement demandé ici a vraiment commencé : « Clap », une fois.
    pub clap: bool,
    pub version: &'static str,
    pub update: UpdateState,
    /// L'écran d'où l'on vient (Réglages et Manettes ouverts depuis la session).
    pub back_to: Screen,
    /// KyberNow Share : l'écran « Rejoindre un partage ».
    pub join: JoinState,
    /// Prêt de l'ordinateur, ami : l'état de chaque ordinateur emprunté (`lend::status`), l'emprunt lancé depuis
    /// l'accueil, les mots de passe non retenus (le temps du lancement), le formulaire du compte d'ami.
    pub lend_live: HashMap<String, LendLive>,
    pub borrow: BorrowUi,
    pub lend_passwords: HashMap<String, String>,
    /// Les ordinateurs d'amis dont le mot de passe est refusé : il ne repart plus tout seul.
    pub lend_refused: std::collections::HashSet<String>,
    /// Prêt, hôte : une demande faite de l'accueil attend la réponse d'Admin ; ce qu'il a refusé à la dernière ;
    /// `lend_home_answer` : c'était une réponse à une demande, sa fenêtre le dit.
    pub lend_home_busy: bool,
    pub lend_home_error: Option<String>,
    pub lend_home_answer: bool,
    /// Combien de demandes sont parties : une vue relue avant la dernière ne compte plus.
    pub lend_asked: u32,
    pub friend: FriendForm,
    /// Invitations : l'écran « Ajouter {ordinateur} ».
    pub invitation: InvitationForm,
    /// Le lien donné au lancement : il s'ouvre quand l'app est sur ses écrans, sans session (`App::poll_link`).
    pub pending_link: Option<LinkUi>,
    /// « Réglage du HDR » ouvert.
    pub calibration: Option<CalibrationUi>,
    /// Consoles PlayStation : trouvées, leur état, l'écran d'ajout, leurs réglages.
    pub ps: crate::ps::PsUi,
    /// Comptes KyberNow : la connexion en cours, les pastilles d'origine de l'accueil.
    pub accounts: crate::accounts::AccountsUi,
    /// « Envoyer le journal » : l'écran ouvert, et le numéro du dernier envoi.
    pub log: Option<crate::log_send::LogSendUi>,
    pub log_attempt: u32,
    /// Profil Auto : le panneau du test ouvert, le numéro du dernier test lancé, et l'ordinateur dont le test s'ouvrira
    /// à la fin de la session (« Refaire le test » du bandeau, Auto choisi sans résultat dans le menu).
    pub auto: Option<crate::autotest::AutoTestUi>,
    pub auto_attempt: u32,
    pub auto_after: Option<String>,
    /// Accueil et compte KyberNow : l'écran de l'accueil ouvert, le bandeau après un appairage.
    pub welcome: crate::welcome::WelcomeUi,
    /// Jeux et apps de chaque ordinateur (docs/titres.md) : la rangée de l'accueil, et le titre à ouvrir avec la prochaine
    /// session.
    pub titles: HashMap<String, Vec<kybernow_ui::titles::TitleRow>>,
    pub shelves: HashMap<String, kybernow_ui::titles::Shown>,
    pub title_wanted: Option<(String, String)>,
    /// L'ordinateur relu avant d'ouvrir le titre qui attendait son réveil, et s'il répond.
    pub reread: Option<(String, bool)>,
    /// Les appareils proches ; et l'écran qui se retire, quand il l'a dit.
    pub near: kybernow_ui::near::Center,
    pub near_leaves: Option<Instant>,
    /// Les réglages de l'app sont ouverts : les accords ont été relus.
    pub near_reads: bool,
    /// L'app n'est plus à l'écran (`App::near_hide`).
    pub near_hidden: bool,
    /// Par où chacun se joint (`App::near_far`).
    pub near_paths: HashMap<String, bool>,
}

/// L'écran « Réglage du HDR » (docs/hdr.md) : l'étape, le palier choisi à chaque étape, et où revenir.
#[derive(Clone, Debug, PartialEq)]
pub struct CalibrationUi {
    pub step: usize,
    pub idx: [usize; 4],
    /// Ouvert depuis les réglages de l'app (vrai) ou de l'ordinateur ; la ligne qui l'a ouvert.
    pub global: bool,
    pub from: Setting,
}

impl CalibrationUi {
    pub fn step(&self) -> crate::mires::Step {
        crate::mires::Step::ALL[self.step.min(3)]
    }

    pub fn mire(&self) -> Action {
        Action::Mire(Some((self.step(), self.idx[self.step.min(3)])))
    }
}

/// Réglages de l'app : l'état du « Réglage du HDR ».
pub fn calibration_state(l: Option<&crate::model::Luminance>) -> &'static str {
    if l.is_some() { tr("Réglé à l'œil", "Calibrated by eye") } else { tr("Automatique", "Automatic") }
}

impl App {
    pub fn new(store: Store) -> Self {
        Self {
            near: kybernow_ui::near::Center::with_given(&store.app.near),
            store,
            screen: Screen::Home,
            focus: Target::Connect,
            hits: Vec::new(),
            hits_for: None,
            pointer: None,
            live: HashMap::new(),
            images: HashMap::new(),
            found: Vec::new(),
            tv: TvInfo::default(),
            net: NetInfo::default(),
            pads: Vec::new(),
            add: AddState { step: AddStep::Code, code: String::new(), asked: Vec::new(), only: None, verified: None, name: String::new(), declined: false, expired: false, differs: false, away: Default::default(), address: String::new(), message: None, busy: false },
            section: 0,
            settings_global: false,
            settings_page: "",
            desks: HashMap::new(),
            admin_code: None,
            dialog: None,
            station: None,
            station_origin: Default::default(),
            station_notice: None,
            waking: None,
            wake_note: None,
            watch_pending: None,
            pad_selected: 0,
            session: None,
            shortcuts_settings: false,
            shortcuts_scroll: 0.0,
            shortcuts_view: Default::default(),
            toast: None,
            clap: false,
            version: env!("CARGO_PKG_VERSION"),
            update: UpdateState::Unknown,
            back_to: Screen::Home,
            join: JoinState::new(),
            lend_live: HashMap::new(),
            borrow: BorrowUi::default(),
            lend_passwords: HashMap::new(),
            lend_refused: Default::default(),
            lend_home_busy: false,
            lend_home_error: None,
            lend_home_answer: false,
            lend_asked: 0,
            friend: FriendForm::default(),
            invitation: InvitationForm::default(),
            pending_link: None,
            calibration: None,
            ps: crate::ps::PsUi::default(),
            accounts: crate::accounts::AccountsUi::default(),
            log: None,
            log_attempt: 0,
            auto: None,
            auto_attempt: 0,
            auto_after: None,
            welcome: crate::welcome::WelcomeUi::default(),
            titles: HashMap::new(),
            shelves: HashMap::new(),
            title_wanted: None,
            reread: None,
            near_leaves: None,
            near_reads: false,
            near_hidden: false,
            near_paths: HashMap::new(),
        }
    }

    /// Un lien `kybernow://` donné au lancement : un lien d'invitation ouvre l'ajout « Avec un compte d'ami »
    /// (identifiant rempli, titre « {hôte} vous prête son ordinateur. ») ; un lien de partage, « Rejoindre un partage »
    /// (code rempli) ; un lien d'invitation illisible le dit en avis. Pendant une session, il attend qu'elle finisse.
    #[cfg(any(test, not(feature = "device")))]
    pub fn open_link(&mut self, link: LinkUi) -> Vec<Action> {
        self.pending_link = Some(link);
        self.poll_link()
    }

    /// Le lien en attente s'ouvre si l'app est sur ses écrans, sans session ni confirmation ouverte.
    pub fn poll_link(&mut self) -> Vec<Action> {
        let ready = self.session.is_none() && self.dialog.is_none() && matches!(self.screen, Screen::Home | Screen::Add | Screen::Join | Screen::Settings | Screen::Gamepads);
        if !ready {
            return Vec::new();
        }
        let Some(link) = self.pending_link.take() else { return Vec::new() };
        match link {
            LinkUi::BadInvite => {
                self.toast(tr("Ce lien d'invitation est illisible.", "This invitation link can't be read."));
                Vec::new()
            }
            LinkUi::Invite(mut inv) => {
                match self.trusted(&inv.address, inv.port, &inv.login, inv.fingerprint.take()) {
                    Ok(fp) => inv.fingerprint = fp,
                    Err(why) => {
                        self.toast(why);
                        return Vec::new();
                    }
                }
                let field = if inv.login.is_empty() { FriendField::Login } else { FriendField::Password };
                self.friend = FriendForm { login: inv.login.clone(), field, invite: Some(inv), ..FriendForm::default() };
                self.add.step = AddStep::Friend;
                self.add.message = None;
                self.go(Screen::Add);
                Vec::new()
            }
            LinkUi::Join(link) => {
                let acts = self.start_join();
                self.join.code = link.code.clone();
                self.join.link = Some(link);
                if self.join.ready() {
                    self.join.field = JoinField::Name;
                    self.focus = Target::JoinGo;
                }
                acts
            }
        }
    }

    /// L'ordinateur choisi sur l'accueil.
    pub fn selected(&self) -> Option<&Host> {
        // Un ordinateur emprunté choisi : pas d'ordinateur appairé (l'accueil montre sa carte à lui).
        if self.selected_borrowed().is_some() || self.selected_console().is_some() {
            return None;
        }
        let id = self.store.selected.as_deref();
        id.and_then(|id| self.store.host(id)).or_else(|| self.store.hosts.first())
    }

    /// L'ordinateur emprunté choisi sur l'accueil.
    pub fn selected_borrowed(&self) -> Option<&crate::model::Borrowed> {
        self.store.selected.as_deref().and_then(|id| self.store.borrowed(id))
    }

    /// « Avec un compte d'ami » : l'identifiant ou le mot de passe est en cours de saisie.
    pub fn typing_friend(&self) -> bool {
        self.screen == Screen::Add && self.add.step == AddStep::Friend
    }

    /// Invitations : le mot de passe de « Ajouter {ordinateur} » est en cours de saisie.
    pub fn typing_invitation(&self) -> bool {
        self.screen == Screen::Add && self.add.step == AddStep::Invitation
    }

    /// Les Stations trouvées qui ne sont pas déjà ajoutées.
    pub fn new_found(&self) -> Vec<&Found> {
        // Un ordinateur d'un compte annoncé sur le réseau est déjà là : même empreinte d'Admin.
        let norm = |s: &str| s.trim().to_ascii_lowercase();
        let of_account = |f: &Found| f.fingerprint.as_deref().is_some_and(|fp| self.store.account_hosts.iter().filter_map(|a| self.store.host(&a.id)).any(|h| h.fingerprint.as_deref().is_some_and(|hf| norm(hf) == norm(fp))));
        self.found.iter().filter(|f| !self.store.hosts.iter().any(|h| h.address == f.address && h.port == f.port) && !of_account(f)).collect()
    }

    /// Ce que l'on voit sur le réseau. L'ordre ne change pas sous les doigts : chacun garde sa place, les nouveaux vont à la fin.
    pub fn set_found(&mut self, mut list: Vec<Found>) {
        list.sort_by_key(|f| (f.name.to_lowercase(), f.key()));
        list.sort_by_key(|f| self.found.iter().position(|o| o.key() == f.key()).unwrap_or(usize::MAX));
        self.found = list;
    }

    /// La place, maintenant, de l'ordinateur désigné par `key` ([`Found::key`]) ; `None` : il n'est plus là.
    pub fn found_at(&self, key: &str) -> Option<usize> {
        self.new_found().iter().position(|f| f.key() == key)
    }

    /// La demande est faite : son code se montre, si sa page l'attend encore.
    pub fn pair_asked(&mut self, address: &str, code: String) {
        if self.awaits(address) { self.add.code = code }
    }

    /// Une Station d'avant la 0.90 : son empreinte se compare avant qu'un code parte (`VerifyOk` demande de nouveau).
    pub fn pair_compare(&mut self, address: String, port: u16, fingerprint: String) {
        if !self.awaits(&address) { return }
        (self.add.step, self.add.differs, self.add.message) = (AddStep::Verify { address, port, fingerprint }, false, None);
        self.go(Screen::Add);
    }

    fn awaits(&self, address: &str) -> bool {
        let asked = self.add.verified.as_ref().map(|v| &v.0).or(self.add.only.as_ref());
        self.add.step == AddStep::Code && !self.add.declined && asked.is_some_and(|a| a == address)
    }

    /// La demande d'ajout s'arrête : refusée ou expirée, sa page le dit ; sinon la liste revient, avec la raison.
    pub fn pair_failed(&mut self, end: PairEnd) {
        if self.add.step != AddStep::Code { return }
        let text = end.text();
        if matches!(end, PairEnd::Refused | PairEnd::Expired) {
            (self.add.declined, self.add.expired, self.add.message) = (true, end == PairEnd::Expired, Some(text));
        } else {
            self.toast(text);
            self.add.step = AddStep::List;
            self.add.message = None;
        }
    }

    /// Les rubriques de l'écran des réglages ouvert.
    pub fn sections(&self) -> &'static [Section] {
        if self.settings_global { &APP_SECTIONS } else { &HOST_SECTIONS }
    }

    /// La rubrique ouverte.
    pub fn current_section(&self) -> Section {
        let s = self.sections();
        s[self.section.min(s.len() - 1)]
    }

    /// Ouvre les réglages : ceux de l'app, ou ceux de l'ordinateur choisi.
    pub fn open_settings(&mut self, global: bool, from: Screen) {
        self.settings_global = global;
        self.section = 0;
        self.settings_page = "";
        self.dialog = None;
        self.back_to = from;
        self.go(Screen::Settings);
    }

    /// Ouvre une rubrique des réglages de l'app, ou de l'ordinateur choisi.
    pub fn open_section(&mut self, global: bool, section: Section) -> Vec<Action> {
        self.open_settings(global, Screen::Home);
        if let Some(i) = self.sections().iter().position(|s| *s == section) {
            self.section = i;
        }
        Vec::new()
    }

    /// Le titre à ouvrir avec la session de cet ordinateur : une seule fois.
    pub fn take_title(&mut self, host: &str) -> Option<kybernow_ui::titles::TitleRow> {
        let (h, id) = self.title_wanted.take()?;
        (h == host).then(|| self.titles.get(host)?.iter().find(|t| t.id == id).cloned()).flatten()
    }

    pub fn toast(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now()));
    }

    pub fn go(&mut self, screen: Screen) {
        self.screen = screen;
        self.accounts.menu = false;
        self.focus = self.focus_of(screen);
    }

    /// Le focus d'arrivée sur un écran.
    fn focus_of(&self, screen: Screen) -> Target {
        match screen {
            Screen::Home if self.selected_borrowed().is_some() => Target::Borrow,
            Screen::Home if self.selected_console().is_some() => Target::Ps(crate::ps::PsTarget::Primary),
            Screen::Home => {
                if self.store.hosts.is_empty() {
                    // Sans ordinateur : « Se connecter à un compte KyberNow » d'abord.
                    if !self.new_found().is_empty() {
                        Target::Found(0)
                    } else if self.store.borrowed.is_empty() && self.store.playstation.consoles.is_empty() {
                        Target::AccountSignIn
                    } else {
                        Target::AddCard
                    }
                } else {
                    Target::Connect
                }
            }
            Screen::Add => match self.add.step {
                AddStep::Code => {
                    if self.new_found().is_empty() { Target::AddByAddress } else { Target::AddFound(0) }
                }
                AddStep::List | AddStep::Added(_) => Target::Back,
                AddStep::Address => Target::Key('1'),
                AddStep::Verify { .. } | AddStep::FriendVerify { .. } | AddStep::InviteVerify { .. } | AddStep::AwayVerify { .. } => Target::VerifyOk,
                AddStep::Access { .. } => Target::Back,
                AddStep::Friend => Target::Key('q'),
                AddStep::Invitation => Target::Key('1'),
            },
            Screen::Join => match self.join.field {
                JoinField::Code => Target::Key('1'),
                JoinField::Name => Target::Key('q'),
            },
            Screen::Settings => Target::Section(self.section),
            Screen::Gamepads => Target::Pad(self.pad_selected.min(self.pads.len().saturating_sub(1))),
            Screen::Session => Target::Menu(MenuItem::Resume),
            Screen::HdrCalibration => Target::CalNext,
            Screen::PlayStation => Target::Ps(crate::ps::PsTarget::AddAccount),
            Screen::PsSettings => Target::Ps(crate::ps::PsTarget::Section(self.ps.section)),
            Screen::Account => self.account_focus(),
            Screen::AutoTest => self.auto_focus(),
            Screen::Welcome => self.welcome_focus(),
            Screen::LogSend => self.log_focus(),
        }
    }

    /// La réponse de « Par adresse » (jusqu'à 5 s) : prise seulement si l'écran l'attend encore (WEBOS-13) ; repartie
    /// ailleurs entre-temps (une session ouverte…), elle n'ouvre plus Ajouter par-dessus.
    pub fn probed(&mut self, address: String, port: u16, fingerprint: Result<String, String>) {
        let waiting = self.add.busy && self.screen == Screen::Add && self.add.step == AddStep::Address;
        self.add.busy = false;
        if !waiting {
            return;
        }
        match fingerprint {
            Ok(fp) => {
                self.add.step = AddStep::Verify { address, port, fingerprint: fp };
                self.add.message = None;
                self.go(Screen::Add);
            }
            Err(e) => self.add.message = Some(e),
        }
    }

    /// Pointeur de la Magic Remote déplacé : le focus suit ce qu'il survole.
    /// Rend vrai si le focus a changé (WEBOS-20 : le dessin ne montre que lui ; le pointeur est celui du système).
    pub fn pointer_moved(&mut self, x: f32, y: f32) -> bool {
        self.pointer = Some((x, y));
        if let Some((t, _)) = self.hits.iter().rev().find(|(_, r)| r.contains(x, y))
            && self.focus != *t
        {
            self.focus = *t;
            return true;
        }
        false
    }

    /// Clic du pointeur : choisit ce qui est dessous.
    pub fn pointer_click(&mut self, x: f32, y: f32) -> Vec<Action> {
        if let Some((t, _)) = self.hits.iter().rev().find(|(_, r)| r.contains(x, y)).copied() {
            self.focus = t;
            return self.activate(t);
        }
        // Un clic à côté de la liste des raccourcis la ferme (dedans, il ne fait rien).
        if self.shortcuts_open() {
            if !self.shortcuts_view.borrow().panel.contains(x, y) {
                self.close_shortcuts();
            }
            return Vec::new();
        }
        // Un clic hors du menu du compte le ferme.
        if self.account_menu_open() {
            self.account_menu_close();
        }
        Vec::new()
    }

    /// Une touche de navigation.
    pub fn nav(&mut self, n: Nav) -> Vec<Action> {
        self.pointer = None;
        // La liste des raccourcis : le focus de ligne en ligne, Retour la ferme.
        if let Some(acts) = self.shortcuts_nav(n) {
            return acts;
        }
        // Le menu du bouton du compte : ses lignes, Retour le ferme.
        if let Some(acts) = self.account_menu_nav(n) {
            return acts;
        }
        // L'avis « … a aussi une mise à jour », en plein écran : ses boutons, Retour vaut « Plus tard ».
        if self.station_notice.is_some() && self.screen == Screen::Home && self.dialog.is_none() {
            match n {
                Nav::Ok => {
                    let t = self.focus;
                    return self.activate(t);
                }
                Nav::Back => return self.activate(Target::NoticeLater),
                Nav::Up | Nav::Down | Nav::Left | Nav::Right => self.move_focus(n),
                _ => {}
            }
            return Vec::new();
        }
        // Le bandeau de la mise à jour de la Station se prend à la flèche bas depuis « Se connecter » et la rangée des
        // profils ; la flèche haut y revient.
        if self.screen == Screen::Home && self.dialog.is_none() {
            let row = matches!(self.focus, Target::Connect | Target::Chip(_) | Target::HdrChip | Target::HostSettings | Target::Watch);
            match (n, self.banner_target()) {
                (Nav::Down, Some(t)) if row => {
                    self.focus = t;
                    return Vec::new();
                }
                (Nav::Up, Some(_)) if matches!(self.focus, Target::OfferUpdate | Target::OfferLater) => {
                    self.focus = Target::Connect;
                    return Vec::new();
                }
                _ => {}
            }
        }
        if let Some(acts) = self.account_nav(n) {
            return acts;
        }
        match n {
            // « Rejoindre un partage » : OK dans un champ passe au suivant, ou rejoint quand tout est donné.
            Nav::Ok if self.screen == Screen::Join && matches!(self.focus, Target::JoinCode | Target::JoinName) => {
                if self.join.ready() {
                    return self.activate(Target::JoinGo);
                }
                let (field, focus) = if self.focus == Target::JoinCode { (JoinField::Name, Target::JoinName) } else { (JoinField::Code, Target::JoinCode) };
                self.join.field = field;
                self.focus = focus;
                Vec::new()
            }
            // Invitations : OK dans le champ ajoute l'ordinateur.
            Nav::Ok if self.typing_invitation() && self.focus == Target::InvitationPassword => self.activate(Target::InvitationGo),
            // Le focus n'est pas à l'écran (une confirmation fermée qui le rend à une ligne d'un autre écran…) : OK le
            // ramène sur le premier élément au lieu d'activer ce qu'on ne voit pas (WEBOS-12). Seulement si le dernier
            // dessin est celui de cet écran : un OK dans la même rafale d'événements qu'un changement d'écran garde
            // son effet.
            Nav::Ok if self.hits_for == Some((self.screen, self.dialog.is_some())) && !self.hits.is_empty() && !self.hits.iter().any(|(t, _)| *t == self.focus) => {
                self.focus = self.hits[0].0;
                Vec::new()
            }
            Nav::Ok => {
                let t = self.focus;
                self.activate(t)
            }
            Nav::Back => self.back(),
            Nav::Options => {
                if self.screen == Screen::Home && self.selected_console().is_some() {
                    return self.activate(Target::Ps(crate::ps::PsTarget::Gear));
                }
                if self.screen == Screen::Home && !self.store.hosts.is_empty() {
                    return self.activate(Target::HostSettings);
                }
                Vec::new()
            }
            Nav::Join => {
                if self.screen == Screen::Home {
                    return self.activate(Target::JoinCard);
                }
                Vec::new()
            }
            Nav::Char(c) => {
                if self.ps_typing() || self.ps_keyboard_open() {
                    return self.ps_key(if c == ' ' { Target::KeySpace } else { Target::Key(c) });
                }
                if self.screen == Screen::Add && self.add.step == AddStep::Address || self.screen == Screen::Join || self.typing_friend() || self.typing_invitation() {
                    return self.activate(Target::Key(c));
                }
                Vec::new()
            }
            Nav::Erase => {
                if self.ps_typing() || self.ps_keyboard_open() {
                    return self.ps_key(Target::KeyErase);
                }
                if self.screen == Screen::Add && self.add.step == AddStep::Address || self.screen == Screen::Join || self.typing_friend() || self.typing_invitation() {
                    return self.activate(Target::KeyErase);
                }
                Vec::new()
            }
            // « Réglage du HDR » : gauche et droite font varier la valeur, où que soit le focus.
            Nav::Left | Nav::Right if self.screen == Screen::HdrCalibration => self.calibration_change(if n == Nav::Right { 1 } else { -1 }),
            Nav::Left | Nav::Right if matches!(self.focus, Target::Ps(crate::ps::PsTarget::Setting(s)) if !s.is_action()) => {
                let Target::Ps(crate::ps::PsTarget::Setting(s)) = self.focus else { return Vec::new() };
                self.ps_adjust(s, if n == Nav::Right { 1 } else { -1 })
            }
            Nav::Right if matches!(self.focus, Target::Ps(crate::ps::PsTarget::Setting(_))) => Vec::new(),
            Nav::Left | Nav::Right if matches!(self.focus, Target::Setting(s) if !s.is_action()) => {
                let Target::Setting(s) = self.focus else { return Vec::new() };
                self.adjust(s, if n == Nav::Right { 1 } else { -1 })
            }
            // Une ligne qui agit : à gauche, les rubriques ; rien à droite.
            Nav::Right if matches!(self.focus, Target::Setting(_)) => Vec::new(),
            Nav::Left if matches!(self.focus, Target::Pad(_)) => Vec::new(),
            _ => {
                self.move_focus(n);
                self.follow_join_field();
                Vec::new()
            }
        }
    }

    /// Navigation spatiale : l'élément le plus proche dans la direction.
    pub(crate) fn move_focus(&mut self, n: Nav) {
        let Some(cur) = self.hits.iter().find(|(t, _)| *t == self.focus).map(|(_, r)| *r) else {
            if let Some((t, _)) = self.hits.first() {
                self.focus = *t;
            }
            return;
        };
        let (cx, cy) = cur.center();
        let mut best: Option<(f32, Target)> = None;
        for (t, r) in &self.hits {
            if *t == self.focus {
                continue;
            }
            let (x, y) = r.center();
            let (dx, dy) = (x - cx, y - cy);
            // Dans la bonne direction, et franchement (pas un voisin de la même rangée).
            let (along, across, overlap) = match n {
                Nav::Right => (r.x - (cur.x + cur.w) + 1.0, dy, r.y < cur.y + cur.h && r.y + r.h > cur.y),
                Nav::Left => (cur.x - (r.x + r.w) + 1.0, dy, r.y < cur.y + cur.h && r.y + r.h > cur.y),
                Nav::Down => (r.y - (cur.y + cur.h) + 1.0, dx, r.x < cur.x + cur.w && r.x + r.w > cur.x),
                Nav::Up => (cur.y - (r.y + r.h) + 1.0, dx, r.x < cur.x + cur.w && r.x + r.w > cur.x),
                _ => return,
            };
            if along <= 0.0 {
                continue;
            }
            // Les éléments alignés passent devant ; l'écart de travers compte plus que la distance.
            let score = along + across.abs() * if overlap { 0.3 } else { 2.0 } + if overlap { 0.0 } else { 400.0 };
            if best.is_none_or(|(s, _)| score < s) {
                best = Some((score, *t));
            }
        }
        if let Some((_, t)) = best {
            self.focus = t;
        }
    }

    pub fn back(&mut self) -> Vec<Action> {
        if matches!(self.screen, Screen::PlayStation | Screen::PsSettings) {
            return self.ps_back();
        }
        // Le choix du compte d'une console, ouvert sous sa puce : Retour le referme.
        if self.screen == Screen::Home && self.ps.account_menu {
            self.ps.account_menu = false;
            self.focus = Target::Ps(crate::ps::PsTarget::AccountChip);
            return Vec::new();
        }
        // Une confirmation par-dessus l'accueil ou la session : Retour l'annule.
        if self.dialog.is_some() && matches!(self.screen, Screen::Home | Screen::Session) {
            self.close_dialog();
            return Vec::new();
        }
        match self.screen {
            // Un emprunt en préparation ou qui attend l'accord de l'hôte : Retour l'annule d'abord, comme « Annuler »
            // (WEBOS-11) ; l'hôte ne garde pas la demande d'un téléviseur parti.
            Screen::Home if self.borrow.waiting => self.borrow_cancel(),
            Screen::Home if self.borrow.busy => {
                self.borrow.attempt += 1;
                self.borrow.busy = false;
                self.focus = Target::Borrow;
                vec![Action::BorrowCancel]
            }
            Screen::Home => vec![Action::Quit],
            Screen::Add => match self.add.step {
                AddStep::Code => {
                    self.add.step = AddStep::List;
                    self.go(Screen::Add);
                    vec![Action::StopPairing]
                }
                AddStep::List | AddStep::Added(_) => {
                    self.go(Screen::Home);
                    Vec::new()
                }
                // Un mot de passe redemandé pour « Emprunter » : retour à l'accueil.
                AddStep::Friend if self.friend.editing.is_some() || self.friend.invite.is_some() => {
                    self.friend = FriendForm::default();
                    self.add.step = AddStep::Code;
                    self.go(Screen::Home);
                    vec![Action::StopPairing]
                }
                // Invitations : retour à « Rejoindre avec un code », le code toujours là.
                AddStep::Invitation | AddStep::InviteVerify { .. } => {
                    self.invitation_cancel();
                    Vec::new()
                }
                _ => {
                    if let AddStep::FriendVerify { .. } = self.add.step { self.friend = FriendForm::default() }
                    self.add.away = self.add.away.forgotten();
                    self.add.step = AddStep::List;
                    (self.add.message, self.add.busy, self.add.differs) = (None, false, false);
                    self.go(Screen::Add);
                    Vec::new()
                }
            },
            // Une recherche en cours est abandonnée : sa réponse n'ouvrira rien (elle repart de la Station).
            Screen::Join => {
                let (waiting, lending) = (self.join.waiting, self.join.lending);
                self.join.attempt += 1;
                self.join.busy = false;
                self.join.waiting = false;
                self.join.lending = false;
                self.join.wait_host = None;
                self.go(Screen::Home);
                match (waiting, lending) {
                    (true, true) => vec![Action::BorrowCancel],
                    (true, false) => vec![Action::JoinCancel],
                    _ => Vec::new(),
                }
            }
            Screen::Settings | Screen::Gamepads => {
                if self.screen == Screen::Settings && self.dialog.is_some() {
                    self.close_dialog();
                    return Vec::new();
                }
                if self.screen == Screen::Settings && matches!(self.focus, Target::Setting(_)) {
                    self.focus = Target::Section(self.section);
                    return Vec::new();
                }
                let to = self.back_to;
                self.back_to = Screen::Home;
                if to == Screen::Session && self.session.is_some() {
                    // Un invité à qui l'hôte a repris les manettes n'a plus la tuile : le focus revient sur « Reprendre ».
                    let pads = self.session.as_ref().and_then(|s| s.role()).is_none_or(|r| r.pads());
                    let item = if self.screen == Screen::Settings { MenuItem::Settings } else if pads { MenuItem::Gamepads } else { MenuItem::Resume };
                    self.screen = Screen::Session;
                    self.focus = Target::Menu(item);
                } else if to == Screen::Settings && self.screen == Screen::Gamepads {
                    self.back_to = Screen::Home;
                    self.screen = Screen::Settings;
                    self.focus = Target::Setting(Setting::Pads);
                } else {
                    self.go(Screen::Home);
                }
                Vec::new()
            }
            Screen::Session => self.session_back(),
            // Retour : l'étape d'avant ; à la première, comme « Annuler ».
            Screen::HdrCalibration => {
                if self.calibration.as_ref().is_some_and(|c| c.step > 0) { self.activate(Target::CalPrevious) } else { self.activate(Target::CalCancel) }
            }
            Screen::PlayStation | Screen::PsSettings => self.ps_back(),
            Screen::Account => self.account_back(),
            // Le panneau du test : comme « Annuler » (le profil d'avant reste).
            Screen::AutoTest => self.activate(Target::AutoCancel),
            Screen::Welcome => self.welcome_back(),
            Screen::LogSend => self.log_done(),
        }
    }

    /// Ouvre « Réglage du HDR » (Réglages de l'app, ou le lien de Réglages › Image) sur les valeurs gardées pour cet
    /// écran, sinon les automatiques ; la première mire passe en HDR.
    fn open_calibration(&mut self, from: Setting) -> Vec<Action> {
        if !self.tv.hdr {
            return Vec::new();
        }
        let l = self.store.app.hdr_luminance.unwrap_or_default();
        let c = CalibrationUi { step: 0, idx: crate::mires::indices(&l), global: self.settings_global, from };
        let mire = c.mire();
        self.calibration = Some(c);
        self.go(Screen::HdrCalibration);
        vec![mire]
    }

    /// Gauche ou droite : le palier d'à côté.
    fn calibration_change(&mut self, dir: i32) -> Vec<Action> {
        let Some(c) = self.calibration.as_mut() else { return Vec::new() };
        let n = crate::mires::values(c.step()).len();
        let i = &mut c.idx[c.step];
        let next = (*i as i32 + dir).clamp(0, n.saturating_sub(1) as i32) as usize;
        if next == *i {
            return Vec::new();
        }
        *i = next;
        vec![c.mire()]
    }

    /// Ferme « Réglage du HDR » : retour à la ligne qui l'a ouvert, plus de mire.
    fn close_calibration(&mut self) -> Vec<Action> {
        let Some(c) = self.calibration.take() else { return Vec::new() };
        self.settings_global = c.global;
        self.screen = Screen::Settings;
        self.focus = Target::Setting(c.from);
        vec![Action::Mire(None)]
    }

    /// Retour en session : ouvre ou ferme le menu.
    pub fn session_back(&mut self) -> Vec<Action> {
        let Some(s) = self.session.as_mut() else { return Vec::new() };
        match s.phase {
            Phase::Preparing | Phase::Connecting | Phase::StationRestarting | Phase::FirstImages => vec![Action::CancelConnect],
            Phase::Ended { .. } => {
                self.session = None;
                self.go(Screen::Home);
                Vec::new()
            }
            _ => {
                // Le clavier de la console : Retour l'annule.
                if s.ps.as_ref().is_some_and(|p| p.keyboard.is_some()) {
                    return self.ps_keyboard_close(false);
                }
                // La liste des raccourcis revient au menu d'où elle s'ouvre.
                if s.shortcuts {
                    s.shortcuts = false;
                    self.focus = Target::Menu(MenuItem::Shortcuts);
                    return Vec::new();
                }
                if s.keys {
                    s.keys = false;
                    self.focus = Target::Menu(MenuItem::Keys);
                    return Vec::new();
                }
                // Regarder : la liste des écrans revient au menu d'où elle s'ouvre.
                if s.watch_panel {
                    s.watch_panel = false;
                    s.menu = true;
                    self.focus = Target::Menu(MenuItem::Screen);
                    return Vec::new();
                }
                // Le panneau du prêt se referme sur l'image, comme celui du partage.
                if s.lend_panel {
                    s.lend_panel = false;
                    return Vec::new();
                }
                // Le panneau du partage se referme sur l'image (il s'ouvre depuis le menu).
                if s.share_panel {
                    // Le panneau de la qualité de l'image d'un invité revient au menu d'où il s'ouvre.
                    let quality = s.guest.is_some();
                    s.share_panel = false;
                    s.share_forget();
                    if quality {
                        s.menu = true;
                        self.focus = Target::Menu(MenuItem::Quality);
                    }
                    return Vec::new();
                }
                s.menu = !s.menu;
                if s.menu {
                    self.focus = Target::Menu(MenuItem::Resume);
                    vec![Action::ReleaseAll]
                } else {
                    Vec::new()
                }
            }
        }
    }

    /// Le menu de session demandé (bouton Retour, combinaison de la manette) : les commandes de la 0.90 l'ouvrent, ou
    /// donnent d'abord le choix à l'avis qui attend. Une partie sur une console garde sa barre.
    pub fn ask_menu(&mut self) -> Vec<Action> {
        match self.session.as_mut() {
            Some(s) if s.ps.is_none() => {
                s.menu_asked |= s.streamed && matches!(s.phase, Phase::Streaming | Phase::Reconnecting { .. });
                Vec::new()
            }
            _ => self.open_menu(),
        }
    }

    /// La session finit sans erreur, sans qu'on l'ait quittée ici : finie d'ailleurs. Rien à dire à qui n'a pas vu l'image,
    /// ni à un invité ou à un ami, dont la fin a sa propre phrase, ni après une partie sur une console.
    pub fn ended_elsewhere(&mut self) -> Option<String> {
        let s = self.session.as_mut().filter(|s| !s.quit && s.streamed && !s.visitor() && s.ps.is_none() && s.idle_end.is_none())?;
        s.elsewhere = Some(Instant::now());
        let host = s.host.clone();
        let lends = self.live.get(&host).is_some_and(|l| l.lend == Some(LendAvail::Available) || l.lend_view.is_some());
        if let Some(s) = self.session.as_mut().filter(|_| lends) { s.lend_wait = Some(Instant::now() + std::time::Duration::from_secs(3)) }
        Some(kybernow_ui::textes::tx("session.openElsewhere.anotherDeviceTookOverOr").into())
    }

    /// Le jeu a l'écran : ni menu, ni dialogue, ni clavier par-dessus.
    pub fn in_game(&self) -> bool {
        self.screen == Screen::Session
            && self.dialog.is_none()
            && self.session.as_ref().is_some_and(|s| s.ps.is_none() && !s.held && !s.menu && !s.keys && !s.share_panel && s.streamed && matches!(s.phase, Phase::Streaming | Phase::Reconnecting { .. }))
    }

    /// Capteurs et pavé tactile d'une manette vont au jeu : pas quand elle pilote le pointeur.
    pub fn pads_play(&self) -> bool {
        self.in_game() && self.session.as_ref().is_some_and(|s| !s.pad_mouse)
    }

    /// Ouvre le menu de session (bouton Retour, combinaison de la manette).
    pub fn open_menu(&mut self) -> Vec<Action> {
        if let Some(s) = self.session.as_mut()
            && !s.menu
            && !s.share_panel
            && !s.lend_panel
            && !s.watch_panel
            && matches!(s.phase, Phase::Streaming | Phase::Reconnecting { .. })
        {
            s.menu = true;
            s.keys = false;
            self.screen = Screen::Session;
            self.focus = Target::Menu(MenuItem::Resume);
            return vec![Action::ReleaseAll];
        }
        Vec::new()
    }

    pub fn activate(&mut self, t: Target) -> Vec<Action> {
        // Le pavé de l'écran PlayStation et du clavier de la console.
        if matches!(t, Target::Key(_) | Target::KeyErase | Target::KeyOk | Target::KeyShift | Target::KeySpace) && (self.ps_typing() || self.ps_keyboard_open()) {
            return self.ps_key(t);
        }
        match t {
            Target::Ps(t) => return self.ps_activate(t),
            Target::KeySpace => return Vec::new(),
            _ => {}
        }
        if let Some(acts) = self.shortcuts_activate(t) {
            return acts;
        }
        if let Some(acts) = self.welcome_activate(t) {
            return acts;
        }
        if let Some(acts) = self.account_activate(t) {
            return acts;
        }
        if let Some(acts) = self.log_activate(t) {
            return acts;
        }
        match t {
            // Le bouton principal : se connecter ; hors ligne, réveiller
            // l'ordinateur (adresse MAC connue) ou le sonder de nouveau.
            Target::Connect => {
                let Some(h) = self.selected() else { return Vec::new() };
                let id = h.id.clone();
                // L'ordinateur est prêté : le bouton principal est « Reprendre l'ordinateur ».
                if self.host_lent(&id) {
                    return self.activate(Target::TakeBack);
                }
                if self.live.get(&id).is_some_and(|l| l.online == Online::Offline) {
                    // Sans compte, un ordinateur appairé absent du réseau : « Hors de chez vous ? » d'abord.
                    if let Some(acts) = self.away_hint(&id) {
                        return acts;
                    }
                    if self.store.host(&id).is_some_and(Host::can_wake) {
                        self.waking = Some((id.clone(), Instant::now()));
                        self.wake_note = None;
                        return vec![Action::Wake(id)];
                    }
                    self.live.entry(id.clone()).or_default().online = Online::Unknown;
                    return vec![Action::Poll(id)];
                }
                // Droit « Regarder » seul : le bouton principal est « Regarder ».
                if self.host_watch_only(&id) {
                    return self.watch(&id);
                }
                let profile = h.settings.profile;
                vec![Action::Connect { host: id, profile }]
            }
            Target::Watch => {
                let Some(id) = self.selected().map(|h| h.id.clone()) else { return Vec::new() };
                self.watch(&id)
            }
            // Auto : ses réglages gardés tout de suite, ou le panneau du test sans résultat gardé.
            Target::Chip(Profile::Auto) => {
                let Some(id) = self.selected().map(|h| h.id.clone()) else { return Vec::new() };
                self.choose_auto(&id)
            }
            Target::Chip(p) => {
                let Some(id) = self.selected().map(|h| h.id.clone()) else { return Vec::new() };
                if let Some(h) = self.store.host_mut(&id) {
                    h.settings.apply(p);
                }
                vec![Action::Save]
            }
            Target::AutoApply | Target::AutoCancel | Target::AutoAgain | Target::AutoRetry | Target::AutoRetest | Target::AutoBannerAgain | Target::AutoBannerClose => self.auto_activate(t),
            Target::HdrChip => self.toggle_hdr(),
            Target::CalLess => self.calibration_change(-1),
            Target::CalMore => self.calibration_change(1),
            Target::CalPrevious => {
                let Some(c) = self.calibration.as_mut() else { return Vec::new() };
                c.step = c.step.saturating_sub(1);
                self.focus = Target::CalNext;
                vec![c.mire()]
            }
            Target::CalNext => {
                let Some(c) = self.calibration.as_mut() else { return Vec::new() };
                if c.step < 3 {
                    c.step += 1;
                    if c.step == 1 {
                        // Le plein écran part de la luminosité maximale choisie (il ne la dépasse pas).
                        c.idx[1] = c.idx[1].min(c.idx[0]);
                    }
                    return vec![c.mire()];
                }
                // « Terminer » : les valeurs sont gardées pour cet écran et valent pour la session suivante.
                self.store.app.hdr_luminance = Some(crate::mires::luminance(&c.idx));
                let mut actions = self.close_calibration();
                if self.session.is_some() {
                    self.toast(tr("Le réglage vaudra à la prochaine session.", "The calibration will apply from the next session."));
                }
                actions.push(Action::Save);
                actions
            }
            Target::CalCancel => self.close_calibration(),
            Target::CalAuto => {
                self.store.app.hdr_luminance = None;
                let mut actions = self.close_calibration();
                actions.push(Action::Save);
                actions
            }
            Target::Host(i) => {
                let Some(h) = self.store.hosts.get(i) else { return Vec::new() };
                let id = h.id.clone();
                if self.store.selected.as_deref() == Some(&id) {
                    self.focus = Target::Connect;
                    return Vec::new();
                }
                self.store.selected = Some(id);
                vec![Action::Save]
            }
            Target::Found(i) | Target::AddFound(i) => {
                let Some(f) = self.new_found().get(i).map(|f| (*f).clone()) else { return Vec::new() };
                self.start_add();
                // Le code n'est montré qu'à l'ordinateur choisi.
                (self.add.only, self.add.name) = (Some(f.address.clone()), f.name.clone());
                vec![Action::StopPairing, Action::StartPairing]
            }
            Target::AddCard => {
                self.start_add();
                self.add.step = AddStep::List;
                Vec::new()
            }
            Target::JoinCard => self.start_join(),
            Target::Borrowed(i) => {
                let Some(id) = self.store.borrowed.get(i).map(|b| b.id.clone()) else { return Vec::new() };
                if self.store.selected.as_deref() == Some(&id) {
                    self.focus = Target::Borrow;
                    return Vec::new();
                }
                self.store.selected = Some(id);
                vec![Action::Save]
            }
            Target::Borrow => self.borrow_go(),
            Target::BorrowCancel => self.borrow_cancel(),
            Target::BorrowRemove => {
                let Some(b) = self.selected_borrowed() else { return Vec::new() };
                self.dialog = Some(Dialog::Remove { host: b.id.clone(), name: b.title() });
                self.focus = Target::DialogCancel;
                Vec::new()
            }
            Target::AddFriend => {
                self.friend = FriendForm::default();
                self.add.step = AddStep::Friend;
                self.add.message = None;
                self.go(Screen::Add);
                Vec::new()
            }
            Target::FriendStation(i) => {
                if !self.friend.busy {
                    self.friend.station = i;
                    self.friend.message = None;
                }
                Vec::new()
            }
            Target::FriendLogin => {
                if self.friend.editing.is_none() {
                    self.friend.field = FriendField::Login;
                }
                Vec::new()
            }
            Target::FriendPassword => {
                self.friend.field = FriendField::Password;
                Vec::new()
            }
            Target::FriendRemember => {
                if !self.friend.busy {
                    self.friend.remember = !self.friend.remember;
                }
                Vec::new()
            }
            Target::FriendGo => self.friend_go(),
            Target::InvitationPassword => Vec::new(),
            Target::InvitationReveal => {
                self.invitation.reveal = !self.invitation.reveal;
                Vec::new()
            }
            Target::InvitationGo => self.invitation_go(),
            Target::InvitationCancel => {
                self.invitation_cancel();
                Vec::new()
            }
            Target::Key(c) if self.typing_invitation() => {
                self.invitation_type(c);
                Vec::new()
            }
            Target::KeyErase if self.typing_invitation() => {
                if !self.invitation.busy {
                    self.invitation.password.pop();
                    self.invitation.message = None;
                }
                Vec::new()
            }
            Target::KeyShift if self.typing_invitation() => {
                self.invitation.shift = !self.invitation.shift;
                Vec::new()
            }
            Target::Key(c) if self.typing_friend() => {
                self.friend_type(c);
                Vec::new()
            }
            Target::KeyErase if self.typing_friend() => {
                if !self.friend.busy {
                    match self.friend.field {
                        FriendField::Login => self.friend.login.pop(),
                        FriendField::Password => self.friend.password.pop(),
                    };
                    self.friend.message = None;
                }
                Vec::new()
            }
            Target::KeyShift if self.typing_friend() => {
                self.friend.shift = !self.friend.shift;
                Vec::new()
            }
            Target::ComeBack => self.come_back(),
            Target::LendDuration(i) => {
                if let Some(s) = self.session.as_mut() {
                    s.lend_duration = i.min(LEND_DURATIONS.len() - 1);
                }
                Vec::new()
            }
            Target::LendSteamPick(st) => {
                if let Some(s) = self.session.as_mut() {
                    s.lend_steam = st;
                }
                Vec::new()
            }
            Target::LendCreate => {
                let Some(s) = self.session.as_ref() else { return Vec::new() };
                let op = LendOp::Code(LEND_DURATIONS[s.lend_duration.min(LEND_DURATIONS.len() - 1)], s.lend_steam);
                // L'avertissement de confiance est dit jusqu'au premier code créé.
                let mut acts = self.lend_op(op);
                if !acts.is_empty() && !self.store.app.lend_warned {
                    self.store.app.lend_warned = true;
                    acts.push(Action::Save);
                }
                acts
            }
            Target::LendCancelCode => self.lend_op(LendOp::CancelCode),
            Target::LendAccept(i) | Target::LendRefuse(i) => {
                let accept = matches!(t, Target::LendAccept(_));
                let Some((request, steam)) = self.session.as_ref().and_then(|s| s.lend.as_ref()).and_then(|v| v.requests.get(i)).filter(|r| accept || !r.slot).map(|r| (r.id.clone(), r.steam)) else { return Vec::new() };
                self.lend_op(LendOp::Answer(request, accept, steam))
            }
            Target::LendClose => {
                if let Some(s) = self.session.as_mut() {
                    s.lend_panel = false;
                }
                Vec::new()
            }
            Target::TakeBack | Target::TakeBackNow => {
                let Some(id) = self.selected().map(|h| h.id.clone()) else { return Vec::new() };
                self.lend_at_home(&id, LendOp::TakeBack(t == Target::TakeBackNow))
            }
            Target::JoinCode => {
                self.join.field = JoinField::Code;
                Vec::new()
            }
            Target::JoinName => {
                self.join.field = JoinField::Name;
                Vec::new()
            }
            Target::JoinGo => self.join_go(),
            // « Annuler » : la demande en attente de l'hôte est retirée ; l'écran reste, prêt pour un autre essai.
            Target::JoinCancel => self.join_cancel(),
            // « Qualité de l'image », sous le prénom : un des cinq choix (retenu au « Rejoindre »).
            Target::JoinQuality(q) => {
                if !self.join.busy {
                    self.join.quality = q;
                    self.join.message = None;
                }
                Vec::new()
            }
            Target::QualityPick(q) => self.quality_pick(q),
            Target::ScreenPick(display) => self.screen_pick(display),
            Target::SharePads(i) => self.share_guest_move(i, ShareMove::Pads),
            Target::ShareKbm(i) => self.share_guest_move(i, ShareMove::Kbm),
            Target::ShareAccept(i) => self.share_answer(i, true),
            Target::ShareRefuse(i) => self.share_answer(i, false),
            Target::ShareKick(i) => {
                let Some(guest) = self.session.as_ref().and_then(|s| s.share.as_ref()).and_then(|v| v.guests.get(i)).map(|g| g.id.clone()) else { return Vec::new() };
                self.share_op(ShareOp::Kick(guest))
            }
            Target::ShareNewCode => self.share_op(ShareOp::NewCode),
            Target::ShareStop => self.share_op(ShareOp::Close),
            Target::ShareClose => {
                if let Some(s) = self.session.as_mut() {
                    s.share_panel = false;
                    s.share_forget();
                }
                Vec::new()
            }
            Target::KeyShift => {
                self.join.shift = !self.join.shift;
                Vec::new()
            }
            Target::Key(c) if self.screen == Screen::Join => {
                self.join_type(c);
                Vec::new()
            }
            Target::KeyErase if self.screen == Screen::Join => {
                if !self.join.busy {
                    match self.join.field {
                        JoinField::Code => self.join.code.pop(),
                        JoinField::Name => self.join.name.pop(),
                    };
                    self.join.message = None;
                }
                Vec::new()
            }
            Target::AddByAddress => {
                self.add.step = AddStep::Address;
                self.add.message = None;
                self.go(Screen::Add);
                Vec::new()
            }
            Target::Key(c) => {
                if self.add.address.len() < 40 {
                    self.add.address.push(c);
                }
                Vec::new()
            }
            Target::KeyErase => {
                self.add.address.pop();
                Vec::new()
            }
            Target::KeyOk => {
                let a = self.add.address.trim().to_string();
                match parse_address(&a) {
                    // Une adresse IPv4 : une console PlayStation y est cherchée d'abord (1,5 s), puis la Station
                    // (docs/link-ui.md, « Consoles PlayStation », « Par adresse »).
                    Some((address, port)) if address.parse::<std::net::Ipv4Addr>().is_ok() => {
                        self.add.busy = true;
                        self.add.message = Some(tr("Recherche…", "Searching…").into());
                        vec![Action::Ps(crate::ps::PsAction::ProbeAddress { address, then_station: Some(port) })]
                    }
                    Some((address, port)) => {
                        self.add.busy = true;
                        self.add.message = Some(tr("Connexion à Admin…", "Reaching Admin…").into());
                        vec![Action::Probe { address, port }]
                    }
                    // Une adresse seule : une console.
                    None if a.parse::<std::net::Ipv4Addr>().is_ok() => {
                        self.add.busy = true;
                        self.add.message = Some(tr("Recherche…", "Searching…").into());
                        vec![Action::Ps(crate::ps::PsAction::ProbeAddress { address: a, then_station: None })]
                    }
                    None => {
                        self.add.message = Some(format!("{} {ADDRESS_EXAMPLE}", tr("Adresse et port d'Admin, par exemple", "Admin address and port, for example")));
                        Vec::new()
                    }
                }
            }
            Target::VerifyOk => {
                // Une autre empreinte que celle attendue : rien ne la confirme.
                if self.add.differs { return Vec::new() }
                if let AddStep::FriendVerify { fingerprint, .. } = self.add.step.clone() {
                    self.add.step = AddStep::Friend;
                    self.go(Screen::Add);
                    return self.friend_send(fingerprint);
                }
                if let AddStep::AwayVerify { .. } = self.add.step {
                    self.away_compared();
                    return Vec::new();
                }
                if let AddStep::InviteVerify { fingerprint } = self.add.step.clone() {
                    self.invitation.compared = Some(fingerprint);
                    self.add.step = AddStep::Invitation;
                    self.go(Screen::Add);
                    return self.invitation_go();
                }
                let AddStep::Verify { address, port, fingerprint } = self.add.step.clone() else { return Vec::new() };
                self.add.step = AddStep::Code;
                self.add.code.clear();
                let name = self.found.iter().find(|f| f.address == address).map_or_else(|| address.clone(), |f| f.name.clone());
                (self.add.name, self.add.declined, self.add.expired, self.add.message) = (name, false, false, None);
                (self.add.only, self.add.verified) = (None, Some((address.clone(), port, fingerprint.clone())));
                self.add.asked.clear();
                self.go(Screen::Add);
                vec![Action::PairAddress { address, port, fingerprint }]
            }
            Target::VerifyNo => {
                if let AddStep::FriendVerify { .. } | AddStep::InviteVerify { .. } = self.add.step { return self.back() }
                self.add.step = AddStep::Address;
                self.go(Screen::Add);
                Vec::new()
            }
            Target::HostSettings => {
                if self.selected().is_none() {
                    return Vec::new();
                }
                self.open_settings(false, Screen::Home);
                Vec::new()
            }
            Target::AppSettings => {
                self.open_settings(true, Screen::Home);
                Vec::new()
            }
            Target::Section(i) => {
                self.section = i;
                if let Some((t, _)) = self.hits.iter().find(|(t, _)| matches!(t, Target::Setting(_))) {
                    self.focus = *t;
                }
                Vec::new()
            }
            Target::Setting(s) => self.adjust(s, 1),
            Target::Pad(i) => {
                self.pad_selected = i;
                Vec::new()
            }
            Target::PadTest(m) => {
                let pad = self.pad_selected;
                let triggers = m == 3;
                let (low, high) = match m {
                    0 => (0xC000, 0),
                    1 => (0, 0xC000),
                    _ => (0xC000, 0xC000),
                };
                vec![Action::Rumble { pad, low, high, triggers }]
            }
            Target::Menu(item) => self.menu(item),
            Target::Shortcut(i) => {
                let Some(keys) = shortcuts(self.session_mac()).get(i).map(|k| k.keys.to_vec()) else { return Vec::new() };
                if let Some(s) = self.session.as_mut() {
                    s.keys = false;
                    s.menu = false;
                }
                vec![Action::Shortcut(keys)]
            }
            Target::CancelConnect => vec![Action::CancelConnect],
            Target::DialogOk => match self.dialog.take() {
                Some(Dialog::Remove { host, name }) => {
                    self.store.remove(&host);
                    self.lend_live.remove(&host);
                    self.lend_passwords.remove(&host);
                    self.lend_refused.remove(&host);
                    if self.station.as_ref().is_some_and(|s| s.host == host) {
                        self.station = None;
                    }
                    self.toast(format!("{name} {}", tr("est retiré de ce téléviseur", "removed from this TV")));
                    self.go(Screen::Home);
                    vec![Action::Save]
                }
                Some(Dialog::Force { host, op, .. }) => {
                    // Depuis le bandeau de l'accueil : le focus y revient.
                    if self.station_origin == crate::station_offer::Origin::Banner && op == StationOp::Update {
                        self.focus = Target::Connect;
                    }
                    self.station_ask(&host, op, true)
                }
                Some(Dialog::GiveBack { .. }) => {
                    self.focus = Target::Menu(MenuItem::Resume);
                    vec![Action::GiveBack]
                }
                Some(Dialog::SignOut { account, .. }) => self.account_sign_out(&account),
                Some(Dialog::Away { .. }) => self.account_sign_in(Screen::Home),
                Some(Dialog::Computer { host, path, mut body, .. }) => {
                    body["confirm"] = true.into();
                    vec![Action::Computer { host, ask: crate::computer::Ask::Call { method: "PUT", path, body: Some(body) } }]
                }
                None => Vec::new(),
            },
            Target::DialogCancel => {
                self.close_dialog();
                Vec::new()
            }
            Target::OfferUpdate => self.banner_update(),
            Target::OfferLater => self.banner_later(),
            Target::NoticeMain => self.notice_main(),
            Target::NoticeLater => self.notice_later(),
            Target::NoticeRow(i) => self.notice_row(i),
            // La croix et les lignes de la liste des raccourcis (`shortcuts_activate`, plus haut).
            Target::ShortcutsClose | Target::ShortcutsRow(_) => Vec::new(),
            Target::HintDismiss => {
                let Some(id) = self.session.as_ref().map(|s| s.host.clone()) else { return Vec::new() };
                if let Some(s) = self.session.as_mut() {
                    s.game_hint = false;
                }
                if let Some(h) = self.store.host_mut(&id) {
                    h.settings.game_mode_hint = false;
                }
                self.focus = Target::Menu(MenuItem::Resume);
                vec![Action::Save]
            }
            Target::Back => self.back(),
            Target::KeySpace | Target::Ps(_) => Vec::new(),
            // Comptes KyberNow : `account_activate`, plus haut.
            Target::AccountSignIn
            | Target::AccountOtherRelay
            | Target::AccountNewCode
            | Target::AccountBack
            | Target::AccountRelayField
            | Target::AccountRelayGo
            | Target::AccountRelayCancel
            | Target::AccountMenu
            | Target::AccountMenuSwitch(_)
            | Target::AccountMenuManage(_)
            | Target::AccountMenuSignOut(_) => Vec::new(),
            // « Envoyer le journal » : `log_activate`, plus haut.
            Target::LogDone | Target::LogAgain => Vec::new(),
            // Accueil et compte KyberNow : `welcome_activate`, plus haut.
            Target::WelcomeSkip | Target::WelcomeNext | Target::WelcomeCardConnect | Target::WelcomeCardClose | Target::WelcomePairedConnect | Target::WelcomePairedLater => Vec::new(),
        }
    }

    // MARK: - Regarder

    /// Droit « Regarder » sur cet ordinateur de l'accueil (un ordinateur d'un compte).
    pub fn host_can_watch(&self, id: &str) -> bool {
        self.store.account_computer(id).is_some_and(crate::model::KnComputer::can_watch)
    }

    /// Droit « Regarder » seul : la carte propose « Regarder » à la place de « Se connecter ».
    pub fn host_watch_only(&self, id: &str) -> bool {
        self.store.account_computer(id).is_some_and(crate::model::KnComputer::watch_only)
    }

    /// « Regarder » à côté de « Réglages » : les deux droits (le droit seul, c'est le bouton principal).
    pub fn watch_in_menu(&self, id: &str) -> bool {
        self.host_can_watch(id) && !self.host_watch_only(id)
    }

    /// L'entrée est demandée pour cet ordinateur : le bouton dit « Regarder… » jusqu'à la réponse.
    pub fn watch_waiting(&self, host: &str) -> bool {
        self.watch_pending.as_deref() == Some(host)
    }

    /// « Regarder » : le pilote entre dans le partage de l'ordinateur (`share::watch_account`, sur le réseau d'abord,
    /// puis par le relais). Une demande en cours n'est pas refaite ; pendant une session, rien.
    pub fn watch(&mut self, host: &str) -> Vec<Action> {
        if !self.host_can_watch(host) || self.watch_pending.is_some() || self.session.is_some() {
            return Vec::new();
        }
        self.watch_pending = Some(host.into());
        vec![Action::Watch { host: host.into() }]
    }

    /// La réponse est arrivée pour cet ordinateur : la demande est finie. Rend vrai si c'était celle qu'on attendait
    /// (sinon, l'invité entré entre-temps repart).
    pub fn watch_answered(&mut self, host: &str) -> bool {
        if !self.watch_waiting(host) {
            return false;
        }
        self.watch_pending = None;
        // Ailleurs entre-temps, ou une session ouverte : rien ne s'ouvre tout seul.
        self.screen == Screen::Home && self.store.selected.as_deref() == Some(host) && self.session.is_none()
    }

    /// Le code attend la réponse d'un autre ordinateur que celui qui vient d'accepter : une demande d'avant a abouti trop tard.
    pub fn asks_another(&self, host: &Host) -> bool {
        let asked = self.add.verified.as_ref().map(|v| &v.0).or(self.add.only.as_ref());
        self.add.step == AddStep::Code && !self.add.declined && asked.is_some_and(|a| *a != host.address)
    }

    /// Admin a accepté le code. Encore sur la page qui l'attend : l'ordinateur est ajouté, et la page le dit. Partis ailleurs
    /// entre-temps : il est gardé, un mot le dit, et rien ne change d'écran.
    pub fn pair_accepted(&mut self, host: Host) {
        let (name, other) = (host.name.clone(), self.asks_another(&host));
        let id = self.store.put_known(host);
        // Sans compte : le bandeau « Retrouvez-le aussi hors de chez vous… », une fois (crate::welcome).
        self.after_pairing(&id);
        if !other && self.screen == Screen::Add && self.session.is_none() && matches!(self.add.step, AddStep::Code | AddStep::Verify { .. } | AddStep::Access { .. }) {
            self.store.selected = Some(id.clone());
            self.add.step = AddStep::Added(id);
            self.go(Screen::Add);
        } else {
            self.toast(format!("{name} {}", tr("est ajouté", "added")));
        }
        self.store.save();
    }

    /// Un refus (`ShareError::text` du cœur : prêté, partage coupé, Station trop ancienne, texte d'Admin) : en avis
    /// bref, l'accueil reste tel quel.
    pub fn watch_failed(&mut self, host: &str, message: String) {
        if std::mem::take(&mut self.watch_pending).as_deref() == Some(host) {
            self.toast(message);
        }
    }

    /// Un écran choisi dans le panneau « Écran » : demandé à la Station, qui relance l'image ; la coche suit tout de
    /// suite (`Session::watch_display` la corrige si la Station refuse). Le panneau se ferme ; l'écran déjà regardé ne
    /// demande rien.
    pub fn screen_pick(&mut self, display: u32) -> Vec<Action> {
        let Some(s) = self.session.as_mut() else { return Vec::new() };
        s.watch_panel = false;
        let Some(w) = s.guest.as_mut().and_then(|g| g.watch.as_mut()) else { return Vec::new() };
        if w.display == display || !w.screens.iter().any(|(i, _)| *i == display) {
            return Vec::new();
        }
        w.display = display;
        vec![Action::WatchScreen(display)]
    }

    /// L'écran regardé, d'après le cœur (`Session::watch_display`, qui suit aussi le choix d'un autre spectateur).
    pub fn watch_display(&mut self, display: Option<u32>) {
        let Some(d) = display else { return };
        if let Some(w) = self.session.as_mut().and_then(|s| s.guest.as_mut()).and_then(|g| g.watch.as_mut()) {
            w.display = d;
        }
    }

    // MARK: - KyberNow Share

    /// Le prénom proposé à l'invité : le nom de ce téléviseur pour Admin (« LG OLED83G2 »).
    pub fn device_name(&self) -> String {
        format!("LG {}", self.tv.model)
    }

    /// « Rejoindre avec un code » : l'écran du code, du prénom (proposé : celui de la dernière fois, sinon le nom de
    /// ce téléviseur) et de la « Qualité de l'image » (celle de la dernière fois, sinon « Auto »).
    fn start_join(&mut self) -> Vec<Action> {
        let kept = self.store.app.share_name.trim().to_string();
        let proposed = self.device_name();
        let name: String = if kept.is_empty() { proposed.trim() } else { kept.as_str() }.chars().take(NAME_MAX).collect();
        let quality = ShareQuality::parse(&self.store.app.share_quality);
        self.join = JoinState { name, quality, attempt: self.join.attempt + 1, ..JoinState::new() };
        self.go(Screen::Join);
        Vec::new()
    }

    /// Une lettre ou un chiffre pour le champ de « Rejoindre un partage » : les chiffres du code (six au
    /// plus), le prénom (un caractère imprimable, `NAME_MAX` au plus). Le sixième chiffre porte le focus
    /// sur « Rejoindre ».
    fn join_type(&mut self, c: char) {
        if self.join.busy {
            return;
        }
        match self.join.field {
            JoinField::Code => {
                if c.is_ascii_digit() && self.join.code.len() < 6 {
                    self.join.code.push(c);
                    self.join.message = None;
                    if self.join.code.len() == 6 && self.join.ready() {
                        self.focus = Target::JoinGo;
                    }
                }
            }
            JoinField::Name => {
                if !c.is_control() && self.join.name.chars().count() < NAME_MAX {
                    let c = if self.join.shift { c.to_uppercase().next().unwrap_or(c) } else { c };
                    self.join.name.push(c);
                    self.join.shift = false;
                    self.join.message = None;
                }
            }
        }
    }

    /// « Rejoindre » : le code part aux ordinateurs du réseau ; sans les six chiffres ou sans prénom, le
    /// focus va au champ qui manque. Le prénom est retenu pour la fois suivante.
    fn join_go(&mut self) -> Vec<Action> {
        if self.join.busy {
            return Vec::new();
        }
        if !self.join.ready() {
            let (field, focus) = if self.join.code.len() < 6 { (JoinField::Code, Target::Key('1')) } else { (JoinField::Name, Target::Key('q')) };
            self.join.field = field;
            self.focus = focus;
            return Vec::new();
        }
        self.join.busy = true;
        self.join.returning = false;
        self.join.waiting = false;
        self.join.lending = false;
        self.join.wait_host = None;
        self.join.message = None;
        self.join.started = Instant::now();
        let name = self.join.name.trim().to_string();
        self.store.app.share_name = name.clone();
        let quality = self.join.quality;
        self.store.app.share_quality = quality.as_str().into();
        vec![Action::Save, Action::JoinShare { code: self.join.code.clone(), name, quality }]
    }

    /// Le cœur n'a trouvé aucun partage (ou l'a refusé) : le texte du cœur, sous les champs.
    pub fn join_failed(&mut self, attempt: u32, message: String) {
        if self.screen != Screen::Join || self.join.attempt != attempt || !self.join.busy {
            return;
        }
        self.join.busy = false;
        self.join.waiting = false;
        self.join.lending = false;
        self.join.wait_host = None;
        self.join.message = Some(message);
    }

    /// Le code est parti par le relais et l'hôte n'a pas encore répondu : « En attente de l'accord de l'hôte… »,
    /// avec « Annuler ». `Joined` suit si l'hôte accepte, sinon `join_failed` (« L'hôte a refusé. », « L'hôte n'a
    /// pas répondu. »).
    pub fn join_pending(&mut self, attempt: u32) {
        if !self.join_current(attempt) {
            return;
        }
        self.join.waiting = true;
        self.join.started = Instant::now();
        self.focus = Target::JoinCancel;
    }

    /// « Annuler » : la demande est retirée (`share::cancel`), l'écran redevient celui du départ.
    fn join_cancel(&mut self) -> Vec<Action> {
        if !self.join.waiting {
            return Vec::new();
        }
        let lending = self.join.lending;
        self.join.attempt += 1;
        self.join.busy = false;
        self.join.waiting = false;
        self.join.lending = false;
        self.join.wait_host = None;
        self.join.message = None;
        self.focus = Target::JoinGo;
        vec![if lending { Action::BorrowCancel } else { Action::JoinCancel }]
    }

    /// La recherche `attempt` est toujours celle de l'écran : sa réponse ouvre la session.
    pub fn join_current(&self, attempt: u32) -> bool {
        self.screen == Screen::Join && self.join.attempt == attempt && self.join.busy
    }

    /// « Rejoindre un partage » : le champ que le focus atteint avec la croix devient celui où l'on tape
    /// (le pavé change : chiffres pour le code, lettres pour le prénom).
    fn follow_join_field(&mut self) {
        if self.screen != Screen::Join {
            return;
        }
        match self.focus {
            Target::JoinCode => self.join.field = JoinField::Code,
            Target::JoinName => self.join.field = JoinField::Name,
            _ => {}
        }
    }

    /// Ce que « Partager » peut faire avec l'ordinateur de la session (`None` : pas encore su).
    pub fn share_avail(&self) -> Option<ShareAvail> {
        let s = self.session.as_ref()?;
        self.live.get(&s.host).and_then(|l| l.share)
    }

    /// « Partager » (tuile du menu de session) : il ouvre le partage de l'écran principal (une demande à Admin) et
    /// son panneau, ou, déjà ouvert, le panneau. Partage impossible (Station trop ancienne, partage coupé) : la
    /// tuile est estompée mais se choisit, et le panneau qu'elle ouvre est réduit à la raison. Tant qu'Admin n'a pas
    /// dit ce que l'ordinateur permet, le panneau attend sa réponse (`share_known`) au lieu de laisser une tuile muette.
    fn share_button(&mut self) -> Vec<Action> {
        let Some(s) = self.session.as_ref() else { return Vec::new() };
        if s.guest.is_some() {
            return Vec::new();
        }
        let (open, shown) = (s.share.is_some(), s.share_panel);
        let avail = self.share_avail();
        let blocked = avail.is_some_and(|a| a != ShareAvail::Available);
        let Some(s) = self.session.as_mut() else { return Vec::new() };
        if shown {
            s.share_panel = false;
            s.share_forget();
            return Vec::new();
        }
        s.share_error = None;
        s.share_panel = true;
        s.menu = false;
        let mut acts = vec![Action::ReleaseAll];
        // Des demandes attendent l'hôte : le focus commence sur la première « Accepter » (« Refuser » quand les quatre
        // places sont prises : « Accepter » est alors inactif).
        let first_request = s.share.as_ref().and_then(|v| v.requests().first().map(|(i, _)| *i));
        let full = s.share.as_ref().is_some_and(ShareView::full);
        let focus = match first_request {
            Some(i) if full => Target::ShareRefuse(i),
            Some(i) => Target::ShareAccept(i),
            None if open => Target::ShareNewCode,
            None => Target::ShareClose,
        };
        if !open && !blocked {
            s.share_busy = true;
            if avail.is_some() {
                acts.push(Action::Share(ShareOp::Open));
            } else {
                s.share_wait = true;
                acts.push(Action::Poll(s.host.clone()));
            }
        }
        self.focus = focus;
        acts
    }

    /// Admin a répondu à un sondage de l'ordinateur `host` : la session dont le panneau de « Partager » attendait
    /// cette réponse ouvre le partage, ou dit pourquoi elle ne le peut pas (le panneau se réduit à la raison).
    /// Sans réponse (ordinateur injoignable), la demande part quand même : le refus qui revient dit pourquoi.
    pub fn share_known(&mut self, host: &str) -> Vec<Action> {
        let avail = self.live.get(host).and_then(|l| l.share);
        let Some(s) = self.session.as_mut().filter(|s| s.host == host && s.share_wait) else { return Vec::new() };
        s.share_wait = false;
        if avail.is_some_and(|a| a != ShareAvail::Available) {
            s.share_busy = false;
            return Vec::new();
        }
        vec![Action::Share(ShareOp::Open)]
    }

    /// Une demande de l'hôte à Admin : « Nouveau code », « Retirer », « Arrêter le partage », un rôle.
    pub fn share_op(&mut self, op: ShareOp) -> Vec<Action> {
        let Some(s) = self.session.as_mut() else { return Vec::new() };
        if s.share_busy {
            return Vec::new();
        }
        s.share_busy = true;
        s.share_error = None;
        vec![Action::Share(op)]
    }

    /// Un des deux boutons de l'invité `i` : son droit basculé (donné ou repris), l'autre tel quel. Le rôle voulu
    /// se calcule d'après celui qui est montré : `share_op` ne laisse partir qu'une demande à la fois, jusqu'à la
    /// réponse d'Admin, sinon deux clics rapides sur les deux droits s'annuleraient.
    fn share_guest_move(&mut self, i: usize, m: ShareMove) -> Vec<Action> {
        let Some(guest) = self.session.as_ref().and_then(|s| s.share.as_ref()).and_then(|v| v.guests.get(i)).cloned() else { return Vec::new() };
        self.share_op(ShareOp::Role(guest.id, m.toggled(guest.role)))
    }

    /// « Accepter » ou « Refuser » la demande `i` (indice dans `ShareView::guests`) : une demande à Admin, la
    /// réponse revient avec le partage tel qu'il est (`share_reply`).
    pub fn share_answer(&mut self, i: usize, accept: bool) -> Vec<Action> {
        let Some(guest) = self.session.as_ref().and_then(|s| s.share.as_ref()).and_then(|v| v.guests.get(i)).filter(|g| g.pending).map(|g| g.id.clone()) else { return Vec::new() };
        // Les quatre places sont prises : « Accepter » est inactif, seul « Refuser » répond à la demande.
        if accept && self.session.as_ref().and_then(|s| s.share.as_ref()).is_some_and(ShareView::full) {
            return Vec::new();
        }
        self.share_op(if accept { ShareOp::Accept(guest) } else { ShareOp::Refuse(guest) })
    }

    /// Une demande qui arrive pendant la session : l'avis bref « {prénom} demande à rejoindre. », sauf quand le
    /// panneau est ouvert (il la montre).
    fn notice_requests(&mut self, before: Option<&ShareView>) {
        let Some(s) = self.session.as_mut() else { return };
        let known = |gid: &str| before.is_some_and(|v| v.guests.iter().any(|g| g.id == gid));
        let fresh = s.share.as_ref().and_then(|v| v.guests.iter().find(|g| g.pending && !known(&g.id)).map(ShareGuest::request_notice));
        if let Some(text) = fresh.filter(|_| !s.share_panel) {
            s.notice = Some((text, Instant::now()));
        }
    }

    /// La réponse d'Admin à une demande de l'hôte : le partage tel qu'il est maintenant (`None` : fermé),
    /// ou ce qu'Admin a refusé.
    pub fn share_reply(&mut self, r: Result<Option<ShareView>, String>) {
        let Some(s) = self.session.as_mut() else { return };
        s.share_busy = false;
        let shown = s.share_panel;
        match r {
            Ok(view) => {
                let first = s.share.is_none() && view.is_some();
                if view.is_none() {
                    s.share_panel = false;
                    s.share_opened = None;
                    s.share_closed = Some(Instant::now());
                } else if first {
                    s.share_opened = Some(Instant::now());
                    s.share_closed = None;
                }
                let mut view = view;
                if let Some(v) = view.as_mut() {
                    v.keep_relay_since(s.share.as_ref());
                }
                let before = std::mem::replace(&mut s.share, view);
                s.share_error = None;
                if first && shown {
                    self.focus = Target::ShareNewCode;
                }
                self.notice_requests(before.as_ref());
            }
            Err(e) => s.share_error = Some(e),
        }
    }

    /// Le signe de vie de l'hôte porte la liste des invités (`Platform::on_guests`). Un signe de vie parti avant
    /// une réponse d'Admin ne la défait pas : ni un partage qu'on vient d'ouvrir (fermé pendant 8 s au plus), ni
    /// un partage qu'on vient d'arrêter (rouvert pendant 3 s au plus), comme l'app Mac.
    pub fn share_guests(&mut self, view: Option<ShareView>) {
        let Some(s) = self.session.as_mut() else { return };
        match &view {
            None if s.share_busy || s.share_opened.is_some_and(|t| t.elapsed() < Duration::from_secs(8)) => return,
            Some(_) if s.share_closed.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) => return,
            _ => {}
        }
        if view.is_none() {
            s.share_panel = false;
            s.share_opened = None;
        } else if s.share.is_none() {
            s.share_opened = Some(Instant::now());
        }
        let mut view = view;
        if let Some(v) = view.as_mut() {
            v.keep_relay_since(s.share.as_ref());
        }
        let before = std::mem::replace(&mut s.share, view);
        self.notice_requests(before.as_ref());
    }

    /// Un choix de « Qualité de l'image » en session (panneau ouvert depuis le menu) : retenu pour la fois suivante,
    /// et demandé à la Station (l'image de l'invité seulement est relancée, jamais celle de l'hôte). Le panneau se
    /// ferme ; choisir la qualité déjà en place ne demande rien.
    pub fn quality_pick(&mut self, q: ShareQuality) -> Vec<Action> {
        let Some(s) = self.session.as_mut() else { return Vec::new() };
        let Some(g) = s.guest.as_mut() else { return Vec::new() };
        let changed = g.quality != q;
        g.quality = q;
        s.share_panel = false;
        if !changed {
            return Vec::new();
        }
        self.store.app.share_quality = q.as_str().into();
        vec![Action::ShareQuality(q), Action::Save]
    }

    /// L'image que l'invité reçoit (`Platform::on_share_image`, au départ puis à chaque changement) : sa qualité,
    /// que la tuile du menu montre quand Kyber en sait la taille (`label` nul sinon), et l'avis bref de la
    /// Station s'il y en a un (« Image allégée pour suivre. »).
    pub fn share_image(&mut self, label: Option<String>, notice: Option<String>) {
        let Some(s) = self.session.as_mut() else { return };
        let Some(g) = s.guest.as_mut() else { return };
        g.image = label;
        if let Some(text) = notice {
            s.notice = Some((text, Instant::now()));
        }
    }

    /// Le rôle de l'invité a changé (au départ, `previous` nul ; puis par l'hôte) : l'avis bref, et ce que
    /// le rôle n'ouvre plus se ferme (touches, Magic Remote et manette en souris).
    pub fn share_role_changed(&mut self, role: ShareRole, previous: Option<ShareRole>) {
        let Some(s) = self.session.as_mut() else { return };
        let Some(g) = s.guest.as_mut() else { return };
        g.role = role;
        if let Some(text) = role.notice(previous) {
            s.notice = Some((text.into(), Instant::now()));
        }
        if !role.kbm() {
            s.keys = false;
            s.remote_mouse = false;
            s.pad_mouse = false;
        }
        if s.menu {
            self.focus = Target::Menu(MenuItem::Resume);
        }
    }

    // MARK: - Prêt de l'ordinateur

    /// L'ordinateur appairé `id` est prêté (vu sur l'accueil, hors session) : « Reprendre l'ordinateur ».
    pub fn host_lent(&self, id: &str) -> bool {
        self.live.get(id).and_then(|l| l.lend_view.as_ref()).is_some_and(LendHostView::lent)
    }

    /// Ce que « Prêter l'ordinateur… » peut faire avec l'ordinateur de la session (`None` : pas encore su).
    pub fn lend_avail(&self) -> Option<LendAvail> {
        let s = self.session.as_ref()?;
        self.live.get(&s.host).and_then(|l| l.lend)
    }

    /// Le mot de passe de cet ordinateur, s'il peut partir tout seul : connu, pas refusé, vers une Station dont l'empreinte
    /// est retenue.
    pub fn lend_password(&self, b: &crate::model::Borrowed) -> Option<String> {
        if b.fingerprint.is_none() || self.lend_refused.contains(&b.id) { return None }
        self.lend_known(b)
    }
    fn lend_known(&self, b: &crate::model::Borrowed) -> Option<String> {
        if b.remember { Some(b.password.clone()) } else { self.lend_passwords.get(&b.id).cloned() }.filter(|p| !p.is_empty())
    }

    /// La fenêtre du mot de passe de cet ordinateur ; `why` : celui d'avant est refusé.
    fn ask_password(&mut self, b: &crate::model::Borrowed, why: Option<String>) -> Vec<Action> {
        self.friend = FriendForm { login: b.login.clone(), remember: b.remember, field: FriendField::Password, editing: Some(b.id.clone()), message: why, ..FriendForm::default() };
        self.add.step = AddStep::Friend;
        self.go(Screen::Add);
        Vec::new()
    }

    /// L'état de l'ordinateur d'un ami, relu. `refused` : la Station refuse ce mot de passe.
    pub fn borrowed_seen(&mut self, id: &str, live: LendLive, refused: Option<String>) {
        // Retiré, ou son mot de passe a changé pendant l'attente : cette réponse ne le regarde plus.
        let Some(b) = self.store.borrowed(id) else { return };
        if refused.is_some() {
            if refused != self.lend_known(b) { return }
            self.lend_refused.insert(id.into());
        }
        self.lend_live.insert(id.into(), live);
    }

    /// L'empreinte à exiger de cette Station pour ce compte. Celle que l'app connaît ne change jamais : un lien ou une
    /// annonce qui en donne une autre est refusé, avec la raison.
    fn trusted(&self, address: &str, port: u16, login: &str, fp: Option<String>) -> Result<Option<String>, String> {
        let Some(b) = self.store.borrowed_like(address, port, login, fp.as_deref()) else { return Ok(fp) };
        let Some(known) = &b.fingerprint else { return Ok(fp) };
        if fp.is_none() || kybernow_rules::fingerprint::same_opt(Some(known), fp.as_deref()) { return Ok(Some(known.clone())) }
        Err(kybernow_ui::lend::other_station(&b.host))
    }

    /// « Emprunter » (ou « Demander à {hôte} », « Revenir ») sur la carte de l'ordinateur emprunté choisi. Sans mot de
    /// passe retenu ni donné depuis le lancement, le formulaire du compte d'ami le redemande.
    fn borrow_go(&mut self) -> Vec<Action> {
        let Some(b) = self.selected_borrowed().cloned() else { return Vec::new() };
        if self.borrow.busy && self.borrow.id == b.id {
            return Vec::new();
        }
        if self.lend_live.get(&b.id).and_then(|l| l.state).is_some_and(|s| !s.borrowable()) {
            return Vec::new();
        }
        let Some(password) = self.lend_password(&b) else { return self.ask_password(&b, None) };
        let attempt = self.borrow.attempt + 1;
        self.borrow = BorrowUi { id: b.id.clone(), busy: true, attempt, ..BorrowUi::default() };
        vec![Action::Borrow { id: b.id, password }]
    }

    /// « Annuler » pendant l'attente de l'accord de l'hôte (accueil) : la demande est retirée.
    fn borrow_cancel(&mut self) -> Vec<Action> {
        if !self.borrow.waiting {
            return Vec::new();
        }
        self.borrow.attempt += 1;
        self.borrow.busy = false;
        self.borrow.waiting = false;
        self.focus = Target::Borrow;
        vec![Action::BorrowCancel]
    }

    /// L'emprunt `source` est toujours celui de l'écran : sa réponse ouvre la session.
    pub fn borrow_current(&self, source: &BorrowSource) -> bool {
        match source {
            BorrowSource::Code { attempt } => self.join_current(*attempt) && self.join.lending,
            BorrowSource::Account { id, attempt } => self.borrow.busy && self.borrow.id == *id && self.borrow.attempt == *attempt,
        }
    }

    /// La source de l'emprunt en cours depuis l'accueil.
    pub fn borrow_source(&self) -> BorrowSource {
        BorrowSource::Account { id: self.borrow.id.clone(), attempt: self.borrow.attempt }
    }

    /// L'emprunt attend l'accord de l'hôte : « En attente de {hôte}… » et « Annuler ».
    pub fn borrow_pending(&mut self, source: &BorrowSource, host: &str) {
        if !self.borrow_current(source) {
            return;
        }
        match source {
            BorrowSource::Code { .. } => {
                self.join.waiting = true;
                self.join.wait_host = Some(host.to_string());
                self.join.started = Instant::now();
                self.focus = Target::JoinCancel;
            }
            BorrowSource::Account { .. } => {
                self.borrow.waiting = true;
                self.borrow.started = Instant::now();
                if self.screen == Screen::Home {
                    self.focus = Target::BorrowCancel;
                }
            }
        }
    }

    /// L'emprunt est refusé : le texte du cœur, sous « Rejoindre » ou sur la carte. Le mot de passe d'un compte refusé : sa
    /// fenêtre, tout de suite. Un code refusé au retour : le prêt a fini.
    pub fn borrow_failed(&mut self, source: &BorrowSource, message: String) -> Vec<Action> {
        if !self.borrow_current(source) {
            return Vec::new();
        }
        match source {
            BorrowSource::Code { attempt } => {
                let over = self.join.returning && message == crate::i18n::core_text("lend.no_code", &[]);
                self.join_failed(*attempt, if over { crate::i18n::core_text("lend.end_over", &[]) } else { message });
            }
            BorrowSource::Account { id, .. } => {
                self.borrow.busy = false;
                self.borrow.waiting = false;
                let refused = message == crate::i18n::core_text("lend.bad_credentials", &[]);
                if refused { self.lend_refused.insert(id.clone()); }
                if refused && self.screen == Screen::Home && let Some(b) = self.store.borrowed(id).cloned() {
                    self.borrow.message = None;
                    return self.ask_password(&b, Some(message));
                }
                self.borrow.message = Some(message);
                if self.screen == Screen::Home {
                    self.focus = Target::Borrow;
                }
            }
        }
        Vec::new()
    }

    /// L'emprunt est accordé : la session va s'ouvrir, l'attente s'efface.
    pub fn borrow_done(&mut self, source: &BorrowSource) {
        match source {
            BorrowSource::Code { .. } => {
                self.join.busy = false;
                self.join.waiting = false;
                self.join.lending = false;
                self.join.wait_host = None;
            }
            BorrowSource::Account { .. } => {
                self.borrow.busy = false;
                self.borrow.waiting = false;
                self.borrow.message = None;
            }
        }
    }

    /// « Rejoindre avec un code » est tombé sur un code de prêt (`ShareError::Lend`) : l'app emprunte
    /// (« Préparation de l'ordinateur… »). Rend vrai si la recherche est toujours celle de l'écran.
    pub fn join_lending(&mut self, attempt: u32) -> bool {
        if !self.join_current(attempt) {
            return false;
        }
        self.join.lending = true;
        self.join.started = Instant::now();
        true
    }

    // MARK: - Invitations

    /// « Rejoindre avec un code » est tombé sur un code d'invitation (`ShareError::Invite`) : l'écran « Ajouter
    /// {ordinateur} » demande le mot de passe (docs/invitations.md). Rend vrai si la recherche est toujours celle de
    /// l'écran : le pilote garde alors le code.
    pub fn join_invited(&mut self, attempt: u32, computer: &str) -> bool {
        if !self.join_current(attempt) {
            return false;
        }
        self.join.busy = false;
        self.join.waiting = false;
        self.join.lending = false;
        self.join.wait_host = None;
        self.join.message = None;
        self.invitation = InvitationForm { computer: computer.trim().to_string(), attempt: self.invitation.attempt + 1, ..InvitationForm::default() };
        self.add.step = AddStep::Invitation;
        self.add.message = None;
        self.go(Screen::Add);
        true
    }

    /// Une lettre pour le mot de passe de l'invitation, 64 au plus.
    fn invitation_type(&mut self, c: char) {
        if self.invitation.busy || c.is_control() {
            return;
        }
        let c = if self.invitation.shift { c.to_uppercase().next().unwrap_or(c) } else { c };
        if self.invitation.password.chars().count() < InvitationForm::MAX {
            self.invitation.password.push(c);
            self.invitation.shift = false;
            self.invitation.message = None;
        }
    }

    /// « Ajouter l'ordinateur » (inactif tant que le champ est vide) : « Ajout de {ordinateur}… », le mot de passe part
    /// à la Station (`invite::redeem`).
    fn invitation_go(&mut self) -> Vec<Action> {
        if !self.invitation.ready() {
            return Vec::new();
        }
        self.invitation.attempt += 1;
        self.invitation.busy = true;
        self.invitation.message = None;
        let attempt = self.invitation.attempt;
        match self.invitation.compared.clone() {
            Some(compared) => vec![Action::RedeemInvite { attempt, compared, password: self.invitation.password.clone() }],
            None => vec![Action::InviteLook { attempt, hosts: self.store.hosts.iter().filter_map(|h| h.fingerprint.clone().map(|f| (h.address.clone(), h.port, f))).collect() }],
        }
    }

    /// L'empreinte d'Admin, vue d'ici ou exigée par le relais : déjà connue, le mot de passe part ; sinon elle se compare,
    /// et une autre que celle attendue arrête tout.
    pub fn invitation_looked(&mut self, attempt: u32, seen: InviteSeen) -> Vec<Action> {
        if !self.invitation_current(attempt) { return Vec::new() }
        self.invitation.busy = false;
        let (fingerprint, differs) = match seen {
            InviteSeen::Silent => {
                self.invitation.message = Some(nothing_answers());
                return Vec::new();
            }
            InviteSeen::Known(f) => {
                self.invitation.compared = Some(f);
                return self.invitation_go();
            }
            InviteSeen::Compare(f) => (f, false),
            InviteSeen::Wrong => (String::new(), true),
        };
        if differs { self.invitation.password.clear() }
        self.add.step = AddStep::InviteVerify { fingerprint };
        (self.add.message, self.add.differs) = (None, differs);
        self.go(Screen::Add);
        Vec::new()
    }

    /// « Annuler » (ou Retour) : « Rejoindre avec un code » revient, son code toujours là ; une réponse en route ne
    /// change plus l'écran.
    fn invitation_cancel(&mut self) {
        let attempt = self.invitation.attempt + 1;
        self.invitation = InvitationForm { attempt, ..InvitationForm::default() };
        self.add.step = AddStep::Code;
        self.go(Screen::Join);
    }

    /// L'essai `attempt` est toujours celui de l'écran « Ajouter {ordinateur} ».
    pub fn invitation_current(&self, attempt: u32) -> bool {
        self.typing_invitation() && self.invitation.busy && self.invitation.attempt == attempt
    }

    /// Le mot de passe est bon : l'ordinateur est gardé comme un ordinateur appairé (le même ordinateur déjà là, même
    /// empreinte d'Admin, prend le nouvel accès), choisi sur l'accueil, « {ordinateur} est ajouté. ». Un essai
    /// abandonné entre-temps garde quand même l'ordinateur (son compte existe déjà sur la Station), sans changer
    /// d'écran.
    pub fn invitation_added(&mut self, attempt: u32, host: crate::model::Host) -> Vec<Action> {
        let name = host.name.clone();
        let id = self.store.put_known(host);
        self.toast(invitation_added_notice(&name));
        if self.invitation_current(attempt) {
            self.invitation = InvitationForm { attempt: self.invitation.attempt, ..InvitationForm::default() };
            self.join = JoinState { name: self.join.name.clone(), quality: self.join.quality, attempt: self.join.attempt, ..JoinState::new() };
            self.add.step = AddStep::Code;
            self.store.selected = Some(id.clone());
            self.go(Screen::Home);
        }
        vec![Action::Save, Action::Poll(id)]
    }

    /// Le mot de passe est refusé (ou la Station ne répond pas) : le texte, sous le champ.
    pub fn invitation_failed(&mut self, attempt: u32, message: String) {
        if !self.invitation_current(attempt) {
            return;
        }
        self.invitation.busy = false;
        self.invitation.message = Some(message);
    }

    /// Une lettre pour le champ du compte d'ami (identifiant, mot de passe), 64 au plus.
    fn friend_type(&mut self, c: char) {
        if self.friend.busy || c.is_control() {
            return;
        }
        let c = if self.friend.shift { c.to_uppercase().next().unwrap_or(c) } else { c };
        let field = match self.friend.field {
            FriendField::Login if self.friend.editing.is_none() => &mut self.friend.login,
            FriendField::Login => return,
            FriendField::Password => &mut self.friend.password,
        };
        if field.chars().count() < 64 {
            field.push(c);
            self.friend.shift = false;
            self.friend.message = None;
        }
    }

    /// « Ajouter » (ou « Emprunter », mot de passe redemandé) : l'identifiant et le mot de passe partent à la Station
    /// choisie (`lend::status`).
    fn friend_go(&mut self) -> Vec<Action> {
        if self.friend.busy {
            return Vec::new();
        }
        let f = self.friend.clone();
        let to = |address: &str, port: u16, relay: &Option<String>, sid: &Option<String>| FriendTo { address: address.into(), port, relay: relay.clone(), sid: sid.clone() };
        let typed = f.address.trim();
        let target = match (&f.editing, &f.invite) {
            (Some(id), _) => self.store.borrowed(id).map(|b| (to(&b.address, b.port, &b.relay, &b.sid), b.fingerprint.clone())),
            (None, Some(inv)) => Some((to(&inv.address, inv.port, &inv.relay, &inv.sid), inv.fingerprint.clone())),
            (None, None) => self.found.get(f.station).map(|s| (to(&s.address, s.port, &None, &None), s.fingerprint.clone())).or_else(|| kybernow_rules::address::parse_address(typed, Some(kybernow_rules::address::ADMIN_PORT)).map(|(a, p)| (to(&a, p, &None, &None), None))),
        };
        let Some((target, fp)) = target else {
            self.friend.message = Some(if typed.is_empty() { tr("Aucune Station trouvée sur ce réseau pour l'instant.", "No Station found on this network yet.").into() } else { nothing_answers() });
            return Vec::new();
        };
        if f.login.trim().is_empty() || f.password.is_empty() {
            self.friend.field = if f.login.trim().is_empty() { FriendField::Login } else { FriendField::Password };
            self.focus = Target::Key('q');
            return Vec::new();
        }
        let fp = match self.trusted(&target.address, target.port, f.login.trim(), fp) {
            Ok(fp) => fp,
            Err(why) => {
                (self.friend.busy, self.friend.message) = (false, Some(why));
                return Vec::new();
            }
        };
        let (address, port) = (target.address.clone(), target.port);
        (self.friend.to, self.friend.claimed, self.friend.busy, self.friend.message) = (Some(target), fp.clone(), true, None);
        let known = self.store.borrowed_like(&address, port, f.login.trim(), fp.as_deref()).is_some_and(|b| b.fingerprint.is_some());
        match fp.filter(|_| f.editing.is_some() || known) {
            // Un ordinateur déjà ajouté : son empreinte a été comparée ce jour-là, et rien ne part à une autre.
            Some(fp) => self.friend_send(fp),
            // Un lien remplit la page, il ne fait pas foi.
            None => vec![Action::FriendProbe { address, port }],
        }
    }

    /// L'empreinte que présente la Station (`None` : elle ne répond pas) : à comparer à l'œil, lien ou pas. Rien n'est
    /// encore parti.
    pub fn friend_probed(&mut self, address: String, port: u16, fingerprint: Option<String>) {
        let asked = self.typing_friend() && self.friend.busy;
        if !asked || !self.friend.to.as_ref().is_some_and(|t| t.address == address && t.port == port) { return }
        let claimed = self.friend.claimed.clone();
        let fingerprint = match (fingerprint, &claimed) {
            (Some(seen), _) => seen,
            // Hors de portée : le relais n'ouvrira que vers la Station qui a l'empreinte du lien. C'est elle que l'on compare.
            (None, Some(c)) if self.friend.to.as_ref().is_some_and(|t| t.relay.is_some() && t.sid.is_some()) => c.clone(),
            (None, _) => return self.friend_failed(nothing_answers()),
        };
        self.friend.busy = false;
        // Une autre que celle attendue : la page le dit, le mot de passe s'oublie, rien ne part.
        let differs = claimed.is_some() && !kybernow_rules::fingerprint::same_opt(claimed.as_deref(), Some(&fingerprint));
        if differs { self.friend.password.clear() }
        self.add.step = AddStep::FriendVerify { address, port, fingerprint };
        (self.add.message, self.add.differs) = (None, differs);
        self.go(Screen::Add);
    }

    /// L'identifiant et le mot de passe partent, à la Station qui a cette empreinte et à aucune autre.
    fn friend_send(&mut self, fingerprint: String) -> Vec<Action> {
        let f = &mut self.friend;
        let Some(FriendTo { address, port, relay, sid }) = f.to.clone() else { return Vec::new() };
        (f.busy, f.message) = (true, None);
        vec![Action::FriendAdd { address, port, fingerprint, relay, sid, login: f.login.trim().to_string(), password: f.password.clone(), remember: f.remember, editing: f.editing.clone() }]
    }

    /// La Station a reconnu le compte d'ami : l'ordinateur est gardé et choisi sur l'accueil ; un mot de passe
    /// redemandé lance « Emprunter » aussitôt.
    pub fn friend_added(&mut self, b: crate::model::Borrowed, live: LendLive, password: String) -> Vec<Action> {
        // Quitté entre-temps : rien ne s'ajoute, rien ne s'emprunte.
        if !self.friend_waited() { return Vec::new() }
        let editing = self.friend.editing.is_some();
        let name = b.title();
        let id = self.store.put_borrowed(b);
        self.lend_passwords.insert(id.clone(), password);
        self.lend_refused.remove(&id);
        self.lend_live.insert(id.clone(), live);
        self.store.selected = Some(id);
        self.friend = FriendForm::default();
        self.add.step = AddStep::Code;
        self.go(Screen::Home);
        let mut acts = vec![Action::Save, Action::StopPairing];
        if editing {
            acts.extend(self.borrow_go());
        } else {
            self.toast(format!("{name} {}", tr("est ajouté", "added")));
        }
        acts
    }

    /// La Station a refusé le compte d'ami (ou ne répond pas) : le texte, sous les champs.
    /// La réponse sur un compte d'ami est encore attendue : sa page n'a pas été quittée.
    fn friend_waited(&self) -> bool {
        self.screen == Screen::Add && self.add.step == AddStep::Friend && self.friend.busy
    }

    pub fn friend_failed(&mut self, message: String) {
        if !self.friend_waited() { return }
        self.friend.busy = false;
        self.friend.message = Some(message);
    }

    /// « Revenir » sur la carte de fin d'une session d'emprunt : la session se ferme, le même emprunt repart sur l'écran
    /// d'où il venait (« Préparation de l'ordinateur… »).
    fn come_back(&mut self) -> Vec<Action> {
        let Some(b) = self.session.as_ref().and_then(|s| s.borrow.clone()) else { return Vec::new() };
        self.session = None;
        let source = match &b.source {
            BorrowSource::Code { .. } => {
                self.join.attempt += 1;
                self.join.busy = true;
                self.join.lending = true;
                self.join.returning = true;
                self.join.waiting = false;
                self.join.wait_host = None;
                self.join.message = None;
                self.join.started = Instant::now();
                self.go(Screen::Join);
                self.focus = Target::JoinGo;
                BorrowSource::Code { attempt: self.join.attempt }
            }
            BorrowSource::Account { id, .. } => {
                self.store.selected = Some(id.clone());
                // Son mot de passe a été refusé depuis : il se redemande, l'ancien ne repart pas.
                if self.lend_refused.contains(id) && let Some(b) = self.store.borrowed(id).cloned() {
                    return self.ask_password(&b, None);
                }
                self.borrow = BorrowUi { id: id.clone(), busy: true, attempt: self.borrow.attempt + 1, ..BorrowUi::default() };
                self.go(Screen::Home);
                BorrowSource::Account { id: id.clone(), attempt: self.borrow.attempt }
            }
        };
        vec![Action::ComeBack(source)]
    }

    /// Le préavis de 2 minutes d'une session d'emprunt : l'avis, et le temps restant suit l'heure de la fin.
    pub fn lend_notice(&mut self, text: String, at: u64) {
        let Some(s) = self.session.as_mut() else { return };
        if let Some(b) = s.borrow.as_mut() {
            b.notice = Some(at);
        }
        s.notice = Some((text, Instant::now()));
    }

    /// Le prêt a fini la session d'emprunt : la carte de fin n'offre pas de revenir ; le texte d'une fin voulue
    /// (« Vous avez rendu l'ordinateur. ») se dit en avis sur l'accueil.
    pub fn lend_ended(&mut self, text: String) {
        if let Some(b) = self.session.as_mut().and_then(|s| s.borrow.as_mut()) {
            b.ended_by_lend = true;
            b.end_text = Some(text).filter(|t| !t.is_empty());
        }
    }

    /// Le prêt de l'emprunt coupé que montre l'écran a fini : on ne peut plus y revenir.
    pub fn loan_over(&mut self) {
        let Some(s) = self.session.as_mut().filter(|s| matches!(s.phase, Phase::Ended { error: Some(_) })) else { return };
        if s.borrow.as_ref().is_none_or(|b| b.ended_by_lend) { return }
        let text = crate::i18n::core_text("lend.end_over", &[]);
        s.phase = Phase::Ended { error: Some(text.clone()) };
        self.lend_ended(text);
    }

    /// Le prêt de l'emprunt coupé de cet ordinateur a fini, dit sa Station.
    pub fn loan_checked(&mut self, borrowed: &str) {
        let of = self.session.as_ref().and_then(|s| s.borrow.as_ref()).is_some_and(|b| matches!(&b.source, BorrowSource::Account { id, .. } if id == borrowed));
        if of { self.loan_over() }
    }

    /// La session de l'hôte finit sans erreur : ce qu'il faut demander à la Station avant d'en dire la raison.
    pub fn lend_after(&self) -> Option<Action> {
        let s = self.session.as_ref().filter(|s| !s.visitor() && s.ps.is_none())?;
        if self.lend_avail().is_some_and(|a| a != LendAvail::Available) { return None }
        let expected = s.lend_accepted || s.lend.as_ref().is_some_and(|v| v.state != LendHostState::Free || v.code.is_some() || v.notice.is_some() || !v.requests.is_empty());
        Some(Action::LendAfter { host: s.host.clone(), expected })
    }

    /// La vue du prêt, relue. `asked` : combien de demandes étaient parties avant elle.
    pub fn lend_seen(&mut self, host: &str, asked: u32, mut v: LendHostView) {
        if self.lend_home_busy || asked != self.lend_asked { return }
        let Some(live) = self.live.get_mut(host) else { return };
        v.keep_relay_since(live.lend_view.as_ref());
        live.lend_view = Some(v);
    }

    /// Celle du sondage d'Admin. Une vue manquée ne dit rien : celle d'avant reste.
    pub fn lend_reread(&mut self, host: &str, r: Result<Option<LendHostView>, ()>) {
        self.reread = Some((host.into(), r.is_ok()));
        if let Ok(Some(v)) = r { self.lend_polled(host, Some(LendAvail::Available), Some(v)) }
    }

    pub fn lend_polled(&mut self, host: &str, avail: Option<LendAvail>, v: Option<LendHostView>) {
        let asked = self.lend_asked;
        match v {
            Some(v) => self.lend_seen(host, asked, v),
            None if avail == Some(LendAvail::Available) => {}
            None => if let Some(l) = self.live.get_mut(host) { l.lend_view = None },
        }
    }

    /// Une demande de l'hôte depuis l'accueil, une à la fois.
    pub fn lend_at_home(&mut self, host: &str, op: LendOp) -> Vec<Action> {
        if self.lend_home_busy { return Vec::new() }
        self.lend_home_busy = true;
        (self.lend_home_answer, self.lend_home_error) = (matches!(op, LendOp::Answer(..)), None);
        self.lend_asked += 1;
        vec![Action::LendHome { host: host.into(), op }]
    }

    /// « Prêter l'ordinateur… » (tuile du menu) : le panneau du prêt ; le prêt impossible (Station trop ancienne,
    /// prêt coupé), il se réduit à la raison.
    fn lend_button(&mut self) -> Vec<Action> {
        let blocked = self.lend_avail().is_some_and(|a| a != LendAvail::Available);
        let Some(s) = self.session.as_mut() else { return Vec::new() };
        if s.visitor() {
            return Vec::new();
        }
        s.menu = false;
        s.lend_panel = true;
        s.lend_error = None;
        let first_request = s.lend.as_ref().is_some_and(|v| !v.requests.is_empty());
        let has_code = s.lend.as_ref().is_some_and(|v| v.code.is_some());
        self.focus = if blocked {
            Target::LendClose
        } else if first_request {
            Target::LendAccept(0)
        } else if has_code {
            Target::LendCancelCode
        } else {
            Target::LendCreate
        };
        vec![Action::ReleaseAll]
    }

    /// Une demande de l'hôte à Admin pour le prêt (une à la fois, jusqu'à la réponse).
    pub fn lend_op(&mut self, op: LendOp) -> Vec<Action> {
        let Some(s) = self.session.as_mut() else { return Vec::new() };
        if s.lend_busy {
            return Vec::new();
        }
        s.lend_busy = true;
        s.lend_error = None;
        s.lend_accepted |= matches!(op, LendOp::Answer(_, true, _));
        vec![Action::Lend(op)]
    }

    /// Les demandes nouvelles et le créneau qui commence : l'avis bref, sauf quand le panneau du prêt les montre.
    fn notice_lend(&mut self, before: Option<&LendHostView>) {
        let Some(s) = self.session.as_mut() else { return };
        let Some(v) = &s.lend else { return };
        let known = |rid: &str| before.is_some_and(|b| b.requests.iter().any(|r| r.id == rid));
        let fresh = v.requests.iter().find(|r| !known(&r.id)).map(LendRequestUi::line);
        let slot = v.slot_notice().filter(|_| before.is_none_or(|b| b.notice != v.notice));
        if let Some(text) = fresh.filter(|_| !s.lend_panel).or(slot) {
            s.notice = Some((text, Instant::now()));
        }
    }

    /// La réponse d'Admin à une demande du prêt, ou ce qu'Admin a refusé.
    pub fn lend_reply(&mut self, r: Result<LendHostView, String>) {
        let Some(s) = self.session.as_mut() else { return };
        s.lend_busy = false;
        match r {
            Ok(mut v) => {
                v.keep_relay_since(s.lend.as_ref());
                let before = s.lend.replace(v);
                // La première réponse porte la durée réglée sur l'ordinateur ; ensuite, celle que l'on a choisie reste.
                if before.is_none() { s.lend_duration = s.lend.as_ref().map_or(LEND_DURATION_DEFAULT, LendHostView::duration) }
                s.lend_error = None;
                let created = before.as_ref().is_none_or(|b| b.code.is_none()) && s.lend.as_ref().is_some_and(|v| v.code.is_some());
                if created && s.lend_panel {
                    self.focus = Target::LendCancelCode;
                }
                self.notice_lend(before.as_ref());
            }
            Err(e) => (s.lend_error, s.lend_accepted) = (Some(e), false),
        }
    }

    /// La vue du prêt du signe de vie de l'hôte (`Platform::on_lend`), quand elle change.
    pub fn lend_changed(&mut self, view: Option<LendHostView>) {
        let Some(s) = self.session.as_mut() else { return };
        if s.lend_busy {
            return;
        }
        let mut view = view;
        if let Some(v) = view.as_mut() {
            v.keep_relay_since(s.lend.as_ref());
        }
        let before = std::mem::replace(&mut s.lend, view);
        if before.is_none() && let Some(v) = &s.lend { s.lend_duration = v.duration() }
        self.notice_lend(before.as_ref());
    }

    // MARK: - Enregistrement de la session

    /// L'enregistrement tel que le dit le cœur (`Platform::on_recording`, quand il change) et l'avis bref à montrer
    /// (« Enregistrement lancé sur l'ordinateur. », « {nom} enregistre la session. »…). Un emprunt n'en montre rien.
    pub fn recording_changed(&mut self, state: RecordingUi, notice: Option<String>) {
        let Some(s) = self.session.as_mut() else { return };
        if s.borrow.is_some() || s.ps.is_some() {
            return;
        }
        s.recording = Some(state);
        if let Some(text) = notice {
            s.notice = Some((text, Instant::now()));
        }
    }

    /// La tuile « Enregistrer » / « Arrêter l'enregistrement » (hôte) : le menu se ferme et la demande part. Coupé
    /// dans Admin : la raison en avis. Un invité, ou une Station qui n'enregistre pas : rien.
    pub fn recording_toggle(&mut self) -> Vec<Action> {
        let Some(s) = self.session.as_mut() else { return Vec::new() };
        if s.visitor() {
            return Vec::new();
        }
        let Some((blocked, active, disabled)) = s.recording.as_ref().map(|r| (r.blocked(), r.active, r.texts.disabled.clone())) else { return Vec::new() };
        s.menu = false;
        if blocked {
            s.notice = Some((disabled, Instant::now()));
            return Vec::new();
        }
        if s.recording_busy {
            return Vec::new();
        }
        s.recording_busy = true;
        vec![Action::Recording(!active)]
    }

    /// La réponse d'Admin : l'état tel qu'il est maintenant (l'avis vient du signe de vie qui suit), ou le refus,
    /// en avis bref (« PyroWave et AV1 ne s'enregistrent pas : passez en HEVC ou H.264. »…).
    pub fn recording_reply(&mut self, r: Result<Option<RecordingUi>, String>) {
        let Some(s) = self.session.as_mut() else { return };
        let running = |s: &SessionUi| s.recording.as_ref().is_some_and(|r| r.active);
        let asked = std::mem::take(&mut s.recording_busy) && !running(s);
        match r {
            Ok(Some(state)) => s.recording = Some(state),
            Ok(None) => {}
            Err(text) => s.notice = Some((text, Instant::now())),
        }
        if asked && running(s) { self.clap = true }
    }

    /// Le menu ouvert pendant un enregistrement : la seconde de son temps (la tuile se redessine quand elle change).
    pub fn recording_tick(&self) -> Option<u64> {
        let s = self.session.as_ref().filter(|s| s.menu)?;
        s.recording.as_ref().filter(|r| r.active).map(RecordingUi::secs)
    }

    /// La réponse d'Admin à « Reprendre l'ordinateur » depuis l'accueil.
    pub fn lend_home_reply(&mut self, host: &str, r: Result<LendHostView, String>) {
        self.lend_home_busy = false;
        let answer = std::mem::take(&mut self.lend_home_answer);
        self.lend_home_error = r.as_ref().err().cloned();
        match r {
            Ok(mut v) => {
                v.keep_relay_since(self.live.get(host).and_then(|l| l.lend_view.as_ref()));
                self.live.entry(host.to_string()).or_default().lend_view = Some(v);
            }
            // Une réponse pas partie se lit dans la fenêtre de la demande, qui reste.
            Err(_) if answer => {}
            Err(e) => self.toast(e),
        }
    }

    /// Les ordinateurs trouvés à qui le code est encore à présenter : celui que l'on a choisi, et lui seul. Ajouté par son
    /// adresse, ou personne de choisi : aucun.
    pub fn to_ask(&self) -> Vec<&Found> {
        let Some(only) = &self.add.only else { return Vec::new() };
        self.new_found().into_iter().filter(|f| f.address == *only && !self.add.asked.iter().any(|(_, a)| *a == f.address)).collect()
    }

    pub fn start_add(&mut self) {
        self.add = AddState {
            step: AddStep::Code,
            code: String::new(),
            asked: Vec::new(),
            only: None,
            verified: None,
            name: String::new(),
            declined: false,
            expired: false,
            differs: false,
            away: self.add.away.forgotten(),
            address: self.add.address.clone(),
            message: None,
            busy: false,
        };
        self.go(Screen::Add);
    }

    /// L'ordinateur de la session est une Station Mac (`os` gardé pour chaque ordinateur) : le menu Touches propose
    /// celles du Mac. Un invité, un emprunt ou une console : jamais (l'app ne connaît pas leur système).
    pub fn session_mac(&self) -> bool {
        self.session.as_ref().is_some_and(|s| !s.visitor() && s.ps.is_none() && self.store.host(&s.host).and_then(|h| h.os.as_deref()).is_some_and(station_is_mac))
    }

    /// L'ordinateur de la session ne crée pas les manettes : l'avis bref, une fois par session, à l'arrivée de
    /// l'image si une manette est branchée (`pads`), sinon quand la première se branche (docs/link-ui.md, « Manettes
    /// indisponibles »). Jamais pour un invité, un emprunt ou une console (l'app ne lit pas leur `/api/stream/info`).
    pub fn pads_unavailable_notice(&mut self, pads: usize) {
        let Some(s) = self.session.as_ref() else { return };
        let unavailable = self.live.get(&s.host).is_some_and(|l| l.pads_unavailable);
        if !unavailable || s.visitor() || s.ps.is_some() || s.pads_unavailable_said || !s.streamed || pads == 0 {
            return;
        }
        let Some(s) = self.session.as_mut() else { return };
        s.pads_unavailable_said = true;
        s.notice = Some((pads_unavailable_notice().into(), Instant::now()));
    }

    fn menu(&mut self, item: MenuItem) -> Vec<Action> {
        let Some(s) = self.session.as_mut() else { return Vec::new() };
        match item {
            MenuItem::Resume => {
                s.menu = false;
                Vec::new()
            }
            // Auto sans résultat gardé : le test ne peut pas se faire en session (le décodeur du téléviseur est pris) ; son
            // panneau s'ouvrira à la fin de la session.
            MenuItem::Profile(Profile::Auto) if self.store.host(&s.host).is_none_or(|h| h.settings.auto_brief().is_none()) => {
                s.menu = false;
                self.auto_after = Some(s.host.clone());
                Vec::new()
            }
            MenuItem::Profile(p) => {
                s.profile = p;
                s.menu = false;
                vec![Action::SetProfile(p)]
            }
            MenuItem::Hdr => {
                let Some(hdr) = s.hdr else { return Vec::new() };
                // Inactive : la raison, en capsule ; le menu reste ouvert.
                if let Some(r) = hdr.reason {
                    s.notice = Some((r.text().into(), Instant::now()));
                    return Vec::new();
                }
                let on = !hdr.on;
                s.hdr = Some(HdrUi { on, reason: None });
                s.menu = false;
                // Le même choix que la puce et le réglage : gardé pour cet ordinateur.
                let key = s.host.clone();
                if let Some(h) = self.store.host_mut(&key) {
                    h.settings.hdr = on;
                } else if let Some(b) = self.store.borrowed.iter_mut().find(|b| b.id == key) {
                    b.hdr = on;
                }
                vec![Action::SetHdr(on), Action::Save]
            }
            MenuItem::RemoteMouse => {
                s.remote_mouse = !s.remote_mouse;
                s.menu = false;
                vec![Action::RemoteMouse(s.remote_mouse)]
            }
            MenuItem::PadMouse => {
                s.pad_mouse = !s.pad_mouse;
                s.menu = false;
                vec![Action::PadMouse(s.pad_mouse)]
            }
            MenuItem::Keys => {
                s.keys = true;
                self.focus = Target::Shortcut(0);
                Vec::new()
            }
            // « Raccourcis » : la liste plein écran par-dessus le menu, qui reste dessous (Retour y revient).
            MenuItem::Shortcuts => {
                s.shortcuts = true;
                self.shortcuts_scroll = 0.0;
                self.focus = Target::ShortcutsRow(0);
                Vec::new()
            }
            MenuItem::Stats => {
                s.show_stats = !s.show_stats;
                s.menu = false;
                Vec::new()
            }
            MenuItem::Gamepads => {
                self.back_to = Screen::Session;
                self.go(Screen::Gamepads);
                Vec::new()
            }
            MenuItem::Settings => {
                // Une console : ses réglages à elle.
                if let Some(id) = s.ps.as_ref().map(|p| p.host_id.clone()) {
                    self.ps_open_settings(&id, Screen::Session);
                    return Vec::new();
                }
                self.open_settings(false, Screen::Session);
                Vec::new()
            }
            // « Partager » : le menu se ferme, le panneau du partage s'ouvre sur l'image.
            MenuItem::Share => self.share_button(),
            // « Qualité de l'image » (invité) : le menu se ferme, les cinq choix s'ouvrent sur l'image ; Retour revient au menu.
            MenuItem::Quality => {
                let Some(q) = s.guest.as_ref().map(|g| g.quality) else { return Vec::new() };
                s.menu = false;
                s.share_panel = true;
                self.focus = Target::QualityPick(q);
                vec![Action::ReleaseAll]
            }
            // « Écran » (qui regarde, plusieurs écrans) : le menu se ferme, la liste s'ouvre sur l'image ; Retour revient au menu.
            MenuItem::Screen => {
                let Some(display) = s.watch().map(|w| w.display) else { return Vec::new() };
                s.menu = false;
                s.watch_panel = true;
                self.focus = Target::ScreenPick(display);
                vec![Action::ReleaseAll]
            }
            // « Par le relais » : le chemin de la session, rien à choisir.
            MenuItem::Route => Vec::new(),
            // « Prêter l'ordinateur… » : le menu se ferme, le panneau du prêt s'ouvre sur l'image.
            MenuItem::Lend => self.lend_button(),
            MenuItem::Record => self.recording_toggle(),
            // « Rendre l'ordinateur » : sa confirmation.
            MenuItem::GiveBack => {
                let Some(host) = s.borrow.as_ref().map(|b| b.host.clone()) else { return Vec::new() };
                // Le menu reste dessous : « Annuler » y revient.
                self.dialog = Some(Dialog::GiveBack { host });
                self.focus = Target::DialogCancel;
                vec![Action::ReleaseAll]
            }
            MenuItem::Mute => {
                let Some(p) = s.ps.as_mut() else { return Vec::new() };
                p.muted = !p.muted;
                s.menu = false;
                vec![Action::Ps(crate::ps::PsAction::Mute(p.muted))]
            }
            MenuItem::ConsoleSleep => {
                s.menu = false;
                self.ps.resting = true;
                vec![Action::Ps(crate::ps::PsAction::Sleep)]
            }
            MenuItem::Disconnect => vec![Action::Disconnect],
        }
    }

    /// Les captures et les essais : un réglage choisi comme avec OK.
    #[cfg(any(test, not(feature = "device")))]
    pub fn adjust_for_preview(&mut self, s: Setting) -> Vec<Action> {
        self.adjust(s, 1)
    }

    /// Change un réglage (gauche / droite, ou OK pour la valeur suivante).
    fn adjust(&mut self, s: Setting, dir: i32) -> Vec<Action> {
        if matches!(s, Setting::HdrCalibrate | Setting::HdrCalibration) {
            return self.open_calibration(s);
        }
        if s == Setting::Pads {
            self.back_to = Screen::Settings;
            self.go(Screen::Gamepads);
            return Vec::new();
        }
        if s == Setting::SendLog {
            return self.log_send();
        }
        if let Some(acts) = self.shortcuts_adjust(s) {
            return acts;
        }
        if s == Setting::WelcomeAgain {
            return self.open_welcome();
        }
        if s == Setting::UpdateChannel {
            self.store.app.beta = !self.store.app.beta;
            return vec![Action::Save, Action::CheckUpdate];
        }
        if let Some(acts) = self.account_adjust(s) {
            return acts;
        }
        if s == Setting::Language {
            let order = ["auto", "fr", "en"];
            let i = order.iter().position(|v| *v == self.store.app.language).unwrap_or(0);
            self.store.app.language = order[cycle(i, order.len(), dir)].into();
            return vec![Action::Language, Action::Save];
        }
        let Some((id, name)) = self.selected().map(|h| (h.id.clone(), h.name.clone())) else { return Vec::new() };
        match s {
            Setting::Remove => {
                self.dialog = Some(Dialog::Remove { host: id, name });
                self.focus = Target::DialogCancel;
                return Vec::new();
            }
            Setting::Restart => {
                self.station_origin = crate::station_offer::Origin::Settings;
                return self.station_ask(&id, StationOp::Restart, false);
            }
            Setting::Update => {
                self.station_origin = crate::station_offer::Origin::Settings;
                return self.station_ask(&id, StationOp::Update, false);
            }
            _ => {}
        }
        let panel_h = self.tv.panel.1;
        let hdr_ok = self.selected().and_then(|h| self.hdr_ui(h)).is_some_and(|u| u.available());
        let Some(h) = self.store.host_mut(&id) else { return Vec::new() };
        let st = &mut h.settings;
        match s {
            Setting::Resolution => {
                let mut opts = vec![0u32, 2160, 1440, 1080, 720];
                opts.retain(|v| *v == 0 || *v <= panel_h.max(1080));
                let i = opts.iter().position(|v| *v == st.resolution).unwrap_or(0);
                st.resolution = opts[cycle(i, opts.len(), dir)];
            }
            Setting::Fps => {
                let opts = [0u32, 30, 60, 120];
                let i = opts.iter().position(|v| *v == st.fps).unwrap_or(0);
                st.fps = opts[cycle(i, opts.len(), dir)];
            }
            Setting::Codec => {
                let opts = ["auto", "hevc", "h264", "av1"];
                let i = opts.iter().position(|v| *v == st.codec).unwrap_or(0);
                st.codec = opts[cycle(i, opts.len(), dir)].into();
            }
            Setting::Bitrate => {
                let opts = bitrate_choices();
                let i = opts.iter().position(|v| *v == st.mbps).unwrap_or(0);
                st.mbps = opts[cycle(i, opts.len(), dir)];
            }
            Setting::Audio => {
                let opts = ["auto", "stereo", "dolby", "surround", "computer"];
                let i = opts.iter().position(|v| *v == st.audio).unwrap_or(0);
                st.audio = opts[cycle(i, opts.len(), dir)].into();
            }
            Setting::GameHint => st.game_mode_hint = !st.game_mode_hint,
            // Le débit adaptatif ne fait pas passer en « Personnalisé ».
            Setting::Adaptive => st.adaptive = !st.adaptive,
            Setting::Hdr => {
                if !hdr_ok {
                    return Vec::new();
                }
                st.hdr = !st.hdr;
            }
            Setting::Gamepad => {
                let i = cycle(kybernow_ui::pad_view::at(st.pads_seen()), 3, dir);
                let k = kybernow_ui::pad_view::of(i);
                st.see_pads(k);
                // Vaut tout de suite, en session aussi.
                if let Some(s) = self.session.as_mut().filter(|s| s.host == id && !s.visitor()) { s.pads_seen = k }
            }
            Setting::Combo => st.combo = !st.combo,
            Setting::BackMenu => st.back_opens_menu = !st.back_opens_menu,
            // Face à une Station Mac seulement ; vaut tout de suite pour la session de cet ordinateur.
            Setting::CtrlCommand => {
                if !h.os.as_deref().is_some_and(station_is_mac) {
                    return Vec::new();
                }
                let on = !st.ctrl_command.unwrap_or(true);
                st.ctrl_command = Some(on);
                let live = self.session.as_ref().is_some_and(|s| s.host == id && !s.visitor());
                return if live { vec![Action::Save, Action::ControlAsCommand(on)] } else { vec![Action::Save] };
            }
            Setting::Reconnect => st.reconnect = !st.reconnect,
            // Rapide ou Fiable ; le choix du profil n'est pas un écart.
            Setting::Transport => {
                let reliable = !st.reliable_transport();
                let t = if reliable == st.profile_reliable() { "" } else if reliable { "reliable" } else { "fast" };
                st.set_transport(t);
            }
            Setting::Remove | Setting::Restart | Setting::Update | Setting::Language | Setting::Pads | Setting::UpdateChannel | Setting::HdrCalibrate | Setting::HdrCalibration | Setting::AccountManage(_) | Setting::AccountSignOut(_) | Setting::AccountAdd | Setting::WelcomeAgain | Setting::SendLog | Setting::ShortcutsSee | Setting::ShortcutsReminder => {}
        }
        vec![Action::Save]
    }

    /// Ferme la confirmation ; le focus revient à la ligne qui l'a ouverte.
    fn close_dialog(&mut self) {
        if self.banner_dialog() {
            self.dialog = None;
            self.focus = Target::Connect;
            return;
        }
        self.focus = match self.dialog.take() {
            // Rendre l'ordinateur, retirer un ordinateur emprunté : le focus revient à leur bouton.
            Some(Dialog::GiveBack { .. }) => Target::Menu(MenuItem::Resume),
            Some(Dialog::Remove { host, .. }) if self.store.borrowed(&host).is_some() => Target::BorrowRemove,
            // Ouverte par la réponse de la Station, quel que soit l'écran : la ligne des Réglages seulement s'ils sont là.
            Some(Dialog::Force { .. }) if self.screen != Screen::Settings => self.focus_of(self.screen),
            Some(Dialog::Force { op: StationOp::Restart, .. }) => Target::Setting(Setting::Restart),
            Some(Dialog::Force { op: StationOp::Update, .. }) => Target::Setting(Setting::Update),
            // Depuis le menu du compte (accueil) : le focus revient au bouton du compte.
            Some(Dialog::SignOut { .. }) if self.screen == Screen::Home => self.account_top_target(),
            Some(Dialog::SignOut { account, .. }) => Target::Setting(Setting::AccountSignOut(self.store.accounts.iter().position(|a| a.key() == account).unwrap_or(0) as u8)),
            Some(Dialog::Away { .. }) => Target::Connect,
            Some(Dialog::Computer { .. }) => Target::Section(self.section),
            _ => Target::Setting(Setting::Remove),
        };
    }

    /// Par le relais : l'ordinateur n'est joignable que par lui (« Hors de chez vous »), ou sa session y passe (tuile
    /// « Par le relais »). Admin refuse alors le redémarrage et la mise à jour de la Station : l'app ne les propose pas,
    /// et dit pourquoi (`station_via_relay_text`).
    pub fn station_via_relay(&self, host: &str) -> bool {
        self.live.get(host).is_some_and(|l| l.online == Online::Away) || self.session.as_ref().is_some_and(|s| s.host == host && s.guest.is_none() && s.via_relay())
    }

    /// Demande un redémarrage ou une mise à jour de la Station.
    pub(crate) fn station_ask(&mut self, host: &str, op: StationOp, force: bool) -> Vec<Action> {
        if self.station.as_ref().is_some_and(|s| s.host == host && s.phase != StationPhase::Idle) || self.station_via_relay(host) && !(op == StationOp::Update && self.live.get(host).is_some_and(|l| l.far_update)) {
            return Vec::new();
        }
        self.station = Some(StationUi { host: host.into(), phase: StationPhase::Asking(op), message: None, done: false });
        // Les lignes d'action laissent la place à l'état : le focus revient à la rubrique.
        if self.screen == Screen::Settings {
            self.focus = Target::Section(self.section);
        }
        vec![Action::Station { host: host.into(), op, force }]
    }

    /// La réponse d'Admin : acceptée (avec la version visée pour une mise à
    /// jour), ou refusée.
    pub fn station_answer(&mut self, host: &str, op: StationOp, r: Result<Option<String>, StationRefusal>) {
        // Lancée par l'avis : un refus reste sur sa ligne.
        if self.station.as_ref().is_some_and(|s| s.host == host) && op == StationOp::Update && self.notice_refused(host, &r) {
            return;
        }
        let setup_version = match self.live.get(host).map(|l| &l.station) {
            Some(StationKnown::Info(st)) => st.update_version.clone(),
            _ => None,
        };
        let Some(ui) = self.station.as_mut().filter(|s| s.host == host) else { return };
        ui.phase = StationPhase::Idle;
        match r {
            // Coupé en chemin : la Station a pu s'y mettre, la version annoncée s'attend.
            Err(StationRefusal::Cut) => ui.phase = StationPhase::Waiting { op, since: Instant::now(), down: false, target: setup_version },
            Ok(target) => ui.phase = StationPhase::Waiting { op, since: Instant::now(), down: false, target: target.filter(|v| !v.is_empty()) },
            Err(StationRefusal::InSession(device)) => {
                let device = device.unwrap_or_else(|| tr("Un appareil", "A device").into());
                self.dialog = Some(Dialog::Force { host: host.into(), op, device });
                self.focus = Target::DialogCancel;
            }
            Err(StationRefusal::TooSoon) => ui.message = Some(tr("La Station vient de redémarrer. Réessayez dans une minute.", "The Station has just restarted. Try again in a minute.").into()),
            Err(StationRefusal::Unsupported) => ui.message = Some(station_too_old().into()),
            Err(StationRefusal::RequiresSetup) => ui.message = Some(setup_version.map(|v| setup_text(&v)).unwrap_or_else(|| tr("Cette version s'installe sur l'ordinateur, avec KyberNow-Station-Setup.exe.", "This version installs on the computer, with KyberNow-Station-Setup.exe.").into())),
            Err(StationRefusal::Other(m)) => ui.message = Some(m),
        }
    }

    /// L'ordinateur dont la Station redémarre ou se met à jour : sondé plus souvent.
    pub fn station_waiting(&self) -> Option<&str> {
        self.station.as_ref().filter(|s| matches!(s.phase, StationPhase::Waiting { .. })).map(|s| s.host.as_str())
    }

    /// Les autres ordinateurs « Hors de chez vous » : le réveil d'un ordinateur se leur demande par le relais.
    pub fn away_hosts(&self, but: &str) -> Vec<Host> {
        self.store.hosts.iter().filter(|h| h.id != but && self.live.get(&h.id).is_some_and(|l| l.online == Online::Away)).cloned().collect()
    }

    /// Hors ligne, après « Réveiller l'ordinateur » : à la place de la phrase du profil.
    pub fn wake_note(&self, id: &str) -> Option<&str> {
        let (_, text, silent) = self.wake_note.as_ref().filter(|(h, ..)| h == id)?;
        let offline = self.live.get(id).is_some_and(|l| l.online == Online::Offline);
        offline.then_some(if self.waking() == Some(id) { text } else { silent })
    }

    /// L'ordinateur qu'on réveille, tant qu'on l'attend (`WAKE_WAIT` au plus).
    pub fn waking(&self) -> Option<&str> {
        self.waking.as_ref().filter(|(_, at)| at.elapsed().as_secs() < WAKE_WAIT).map(|(id, _)| id.as_str())
    }

    /// Les ordinateurs à sonder toutes les 2 s : Station qui revient, ordinateur qui se réveille.
    pub fn fast_poll(&self) -> Vec<String> {
        // Finie d'ailleurs : prêté, peut-être, et la Station le dira.
        let ended = self.session.as_ref().filter(|s| s.elsewhere.is_some_and(|t| t.elapsed().as_secs() < ELSEWHERE_WAIT)).map(|s| s.host.as_str());
        let mut ids: Vec<String> = self.station_waiting().into_iter().chain(self.waking()).chain(ended).map(str::to_string).collect();
        ids.dedup();
        ids
    }

    /// Un sondage d'Admin : état, système, Station ; suit le retour de la
    /// Station après un redémarrage ou une mise à jour.
    pub fn polled(&mut self, id: &str, p: Polled) -> bool {
        // Ordinateur retiré pendant la sonde : rien n'est recréé pour lui (WEBOS-17).
        if self.store.host(id).is_none() {
            return false;
        }
        let entry = self.live.entry(id.to_string()).or_default();
        entry.online = if p.online {
            Online::Online
        } else if p.away {
            Online::Away
        } else {
            Online::Offline
        };
        entry.problem = p.problem;
        // Hors de chez soi, ce qu'elle a dit sur le réseau vaut encore.
        entry.near = p.near.or(p.away.then_some(entry.near)).unwrap_or_default();
        if p.online {
            entry.virtual_display = p.virtual_display;
            entry.station = p.station.clone();
            entry.own_device = p.own_device;
            entry.rights = p.rights;
            entry.share = p.share;
            entry.lend = p.lend;
            entry.hdr = p.hdr;
            entry.pads_unavailable = p.pads_unavailable;
            entry.dualsense = p.dualsense;
            // Réveillé : le bouton redevient « Se connecter ».
            if self.waking.as_ref().is_some_and(|(w, _)| w == id) {
                self.waking = None;
            }
            self.lend_polled(id, p.lend, p.lend_view.clone());
        }
        // Un sondage parti avant la fin ne répond pas à la question.
        if let Some(s) = self.session.as_mut().filter(|s| s.host == id && s.elsewhere.is_some_and(|t| t.elapsed().as_millis() > 500)) { s.lend_wait = None }
        // Ni un autre appareil, ni Admin : l'ordinateur est prêté, et l'accueil le dit.
        if p.lend_view.as_ref().is_some_and(|v| v.state != LendHostState::Free) && self.session.as_ref().is_some_and(|s| s.elsewhere.is_some() && s.host == id) {
            self.session = None;
            self.go(Screen::Home);
        }
        let mut save = false;
        if p.online
            && let Some(h) = self.store.host_mut(id)
        {
            save = h.os != p.os || h.gpu != p.gpu || h.av1 != p.av1 || h.relay != p.relay;
            // Le relais de l'ordinateur : celui que sa Station donne, gardé pour le joindre hors de chez soi.
            h.relay = p.relay;
            h.os = p.os.or(h.os.take());
            h.gpu = p.gpu.or(h.gpu.take());
            h.av1 = p.av1;
            // Les cartes pour le réveil : les dernières données, gardées si Admin n'en donne plus.
            if !p.wake.is_empty() && h.wake != p.wake {
                h.wake = p.wake;
                save = true;
            }
        }
        let mut done: Option<String> = None;
        let mut ok = false;
        if let Some(ui) = self.station.as_mut().filter(|s| s.host == id)
            && let StationPhase::Waiting { op, since, down, target } = &mut ui.phase
        {
            if !p.online {
                *down = true;
            } else if let StationKnown::Info(st) = &p.station {
                match op {
                    StationOp::Restart if *down && !st.restarting => {
                        done = Some(tr("La Station a redémarré.", "The Station has restarted.").into());
                        ok = true;
                    }
                    StationOp::Update if !st.installing && (target.as_deref() == Some(st.version.as_str()) || (*down && target.is_none())) => {
                        done = Some(if english() { format!("KyberNow Station {} is installed.", st.version) } else { format!("KyberNow Station {} est en place.", st.version) });
                        ok = true;
                    }
                    StationOp::Update if *down && !st.installing && !st.restarting => {
                        done = Some(tr("La mise à jour n'a pas abouti. Ouvrez Admin pour en savoir plus.", "The update did not complete. Open Admin to find out more.").into());
                    }
                    _ => {}
                }
            }
            let wait = if *op == StationOp::Restart { RESTART_WAIT } else { UPDATE_WAIT };
            if done.is_none() && since.elapsed().as_secs() > wait {
                done = Some(tr("La Station tarde à revenir. Ouvrez Admin pour en savoir plus.", "The Station is taking a while to come back. Open Admin to find out more.").into());
            }
            if let Some(m) = &done {
                ui.phase = StationPhase::Idle;
                ui.message = Some(m.clone());
                ui.done = ok;
            }
        }
        // L'avis bref, hors des réglages (et hors de l'avis des mises à jour, dont la ligne le dit).
        if let Some(m) = done
            && self.screen != Screen::Settings
            && self.station_notice.is_none()
        {
            self.toast(m);
        }
        save
    }

    /// L'écran que la session créera ou utilisera, comme `session_mode` :
    /// docs/link-ui.md, Accueil.
    pub fn screen_line(&self, h: &Host) -> String {
        if self.live.get(&h.id).and_then(|l| l.virtual_display) == Some(false) {
            return tr("Les écrans de l'ordinateur, tels quels", "The computer's own displays, as they are").into();
        }
        let (w, hh, fps) = self.session_mode(h);
        let sized = h.settings.resolution == 0;
        let line = match (english(), sized) {
            (false, true) => format!("Écran de {w} × {hh} à {fps} Hz, à la taille de cet écran"),
            (false, false) => format!("Écran de {w} × {hh} à {fps} Hz"),
            (true, true) => format!("{w} × {hh} display at {fps} Hz, sized for this screen"),
            (true, false) => format!("{w} × {hh} display at {fps} Hz"),
        };
        if self.hdr_on(h) { format!("{line}{}", tr(", en HDR", ", in HDR")) } else { line }
    }

    /// La puce « HDR » de cet ordinateur ; `None` sur un écran SDR (aucune trace du HDR). Miroir de
    /// `profile::hdr_block` du cœur (l'interface seule n'a pas le cœur) : ce que la Station dit, puis le format
    /// choisi, puis le décodeur.
    pub fn hdr_ui(&self, h: &Host) -> Option<HdrUi> {
        if !self.tv.hdr {
            return None;
        }
        let station = self.live.get(&h.id).and_then(|l| l.hdr);
        let reason = match station {
            // Pas encore sondée : le dernier choix, sans raison (la session tranche).
            None | Some(StationHdr::Available) => None,
            Some(StationHdr::Off) => Some(HdrReason::Station),
            Some(StationHdr::Windows) => Some(HdrReason::Windows),
            Some(StationHdr::Encoder) => Some(HdrReason::Encoder),
            Some(StationHdr::Display) => Some(HdrReason::PcDisplay),
        }
        .or((h.settings.codec == "h264").then_some(HdrReason::Format))
        .or((!self.tv.hdr_decoder).then_some(HdrReason::Decoder));
        Some(HdrUi { on: h.settings.hdr, reason })
    }

    /// La session demandera le HDR à cet ordinateur.
    pub fn hdr_on(&self, h: &Host) -> bool {
        self.hdr_ui(h).is_some_and(|u| u.lit())
    }

    /// La puce « HDR » d'un ordinateur emprunté (prêt de l'ordinateur) : rien ne dit avant l'emprunt ce que la Station
    /// de l'ami propose, la session tranche ; seul le décodeur peut l'éteindre d'avance.
    pub fn borrowed_hdr_ui(&self, id: &str) -> Option<HdrUi> {
        if !self.tv.hdr {
            return None;
        }
        let on = self.store.borrowed(id).is_none_or(|b| b.hdr);
        Some(HdrUi { on, reason: (!self.tv.hdr_decoder).then_some(HdrReason::Decoder) })
    }

    pub fn borrowed_hdr_on(&self, id: &str) -> bool {
        self.borrowed_hdr_ui(id).is_some_and(|u| u.lit())
    }

    /// La puce « HDR » de l'accueil : allume ou éteint le HDR de l'ordinateur choisi (ou emprunté) ; inactive, sa
    /// raison en capsule.
    fn toggle_hdr(&mut self) -> Vec<Action> {
        if let Some(id) = self.selected_borrowed().map(|b| b.id.clone()) {
            let Some(ui) = self.borrowed_hdr_ui(&id) else { return Vec::new() };
            if let Some(r) = ui.reason {
                self.toast(r.text());
                return Vec::new();
            }
            if let Some(b) = self.store.borrowed.iter_mut().find(|b| b.id == id) {
                b.hdr = !b.hdr;
            }
            return vec![Action::Save];
        }
        let Some(h) = self.selected() else { return Vec::new() };
        let Some(ui) = self.hdr_ui(h) else { return Vec::new() };
        if let Some(r) = ui.reason {
            self.toast(r.text());
            return Vec::new();
        }
        let id = h.id.clone();
        if let Some(h) = self.store.host_mut(&id) {
            h.settings.hdr = !h.settings.hdr;
        }
        vec![Action::Save]
    }

    /// Le mode que la session demandera : définition et fréquence.
    pub fn session_mode(&self, h: &Host) -> (u32, u32, u32) {
        let (pw, ph) = self.tv.panel;
        let height = if h.settings.resolution == 0 { ph } else { h.settings.resolution.min(ph.max(720)) };
        let width = (height as u64 * pw as u64 / ph.max(1) as u64) as u32 & !1;
        let fps = if h.settings.fps == 0 { self.tv.refresh.max(60) } else { h.settings.fps };
        (width, height, fps)
    }

    /// Le format choisi pour un ordinateur : HEVC d'office (AV1 seulement
    /// jusqu'à 60 i/s : les LG le montrent à 60 au-delà).
    pub fn codec_for(&self, h: &Host) -> &'static str {
        let (_, _, fps) = self.session_mode(h);
        // Auto : le format choisi par le test (HEVC sur un téléviseur qui le décode).
        let auto = (h.settings.profile == Profile::Auto && h.settings.codec == "auto").then(|| h.settings.auto_brief()).flatten();
        let codec = auto.as_ref().map(|b| b.codec.as_str()).unwrap_or(h.settings.codec.as_str());
        match codec {
            "h264" => "h264",
            "av1" if self.tv.av1 && h.av1 && fps <= 60 => "av1",
            _ => "hevc",
        }
    }
}

/// Par le relais (hors de chez soi, ou la session de l'ordinateur y passe) : Admin refuse le redémarrage et la mise à
/// jour de la Station, l'app ne les propose pas et dit pourquoi.
pub fn station_via_relay_text() -> &'static str {
    tr(
        "Hors de chez vous, l'app ne peut ni redémarrer ni mettre à jour la Station.",
        "Away from home, the app can neither restart nor update the Station.",
    )
}

/// « Station trop ancienne » : docs/link-ui.md, Station.
pub fn station_too_old() -> &'static str {
    tr(
        "Pour redémarrer ou mettre à jour la Station depuis cet appareil, mettez-la d'abord à jour depuis Admin.",
        "To restart or update the Station from this device, first update it from Admin.",
    )
}

/// Une version de la Station qui s'installe avec l'installateur.
pub fn setup_text(v: &str) -> String {
    if english() {
        format!("Version {v} installs on the computer, with KyberNow-Station-Setup.exe.")
    } else {
        format!("La version {v} s'installe sur l'ordinateur, avec KyberNow-Station-Setup.exe.")
    }
}

/// L'adresse d'Admin à ouvrir dans un navigateur (le QR code de la rubrique Station), crochets IPv6 une seule fois ;
/// l'adresse tapée dans « Par adresse » (`192.168.1.20:9443`, `[fe80::1]:9443`), port exigé : sans port, une IPv4
/// seule est une console PlayStation.
pub use kybernow_rules::address::{admin_url, ADDRESS_EXAMPLE};

/// `192.168.1.20:9443` → adresse et port ; `None` sans port (TRANS-35 : `fe80::1` n'est pas l'hôte `fe80:` au port 1).
pub fn parse_address(s: &str) -> Option<(String, u16)> {
    kybernow_rules::address::parse_address(s, None)
}

/// Les choix de « Débit » : Auto (0), puis de 20 à 80 Mbit/s par 10 et le plus haut du téléviseur
/// (`rules::limits::manual_mbps`, 95 : son décodeur), quel que soit le format (pas de PyroWave sur LG).
pub fn bitrate_choices() -> Vec<u32> {
    let (_, max) = kybernow_rules::limits::manual_mbps(kybernow_rules::limits::Device::LgTv, false);
    std::iter::once(0).chain((20..max).step_by(10)).chain(std::iter::once(max)).collect()
}

fn cycle(i: usize, n: usize, dir: i32) -> usize {
    ((i as i32 + dir).rem_euclid(n as i32)) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Les polices du téléviseur ont chaque signe du menu Touches (ni ⊞ ni ⌘ : les noms des touches à leur place).
    #[test]
    fn shortcuts_are_drawable() {
        let fonts = [&include_bytes!("../assets/fonts/archivo-semibold.ttf")[..], &include_bytes!("../assets/fonts/archivo-regular.ttf")[..]];
        for bytes in fonts {
            let font = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()).unwrap();
            for k in SHORTCUTS.iter().chain(MAC_SHORTCUTS.iter()) {
                let texts = [k.name.0, k.name.1].into_iter().chain(k.hint.into_iter().flat_map(|(fr, en)| [fr, en]));
                for t in texts {
                    assert!(t.chars().all(|c| font.lookup_glyph_index(c) != 0), "signe absent des polices : {t}");
                }
            }
        }
        assert_eq!(SHORTCUTS.len(), 10);
        assert_eq!(SHORTCUTS[0].name(), "Ctrl + Alt + Suppr");
    }

    #[test]
    fn bitrates() {
        assert_eq!(bitrate_choices(), vec![0, 20, 30, 40, 50, 60, 70, 80, 90, 95]);
    }

    #[test]
    fn address() {
        assert_eq!(parse_address("192.168.1.20:24811"), Some(("192.168.1.20".into(), 24811)));
        assert_eq!(parse_address("192.168.1.20"), None);
        assert_eq!(parse_address(":24811"), None);
        assert_eq!(parse_address("[fe80::1]:24811"), Some(("fe80::1".into(), 24811)));
        assert_eq!(parse_address("fe80::1"), None);
        assert_eq!(parse_address("[fe80::1]"), None);
        assert_eq!(parse_address("pc.local:24811"), Some(("pc.local".into(), 24811)));
        // Plus fort que la copie d'avant : une IPv4 entre crochets n'est pas une adresse.
        assert_eq!(parse_address("[192.168.1.20]:24811"), None);
    }

    /// WEBOS-11 : Retour sur l'accueil annule d'abord une demande d'emprunt en attente, au lieu de quitter l'app.
    #[test]
    fn back_cancels_a_pending_borrow() {
        let mut app = App::new(Store::default());
        app.screen = Screen::Home;
        app.borrow.waiting = true;
        assert_eq!(app.nav(Nav::Back), vec![Action::BorrowCancel]);
        assert!(!app.borrow.waiting);
        app.borrow.busy = true;
        assert_eq!(app.nav(Nav::Back), vec![Action::BorrowCancel]);
        assert_eq!(app.nav(Nav::Back), vec![Action::Quit]);
    }

    /// WEBOS-13 : une réponse tardive de « Par adresse » n'ouvre pas Ajouter hors de l'écran qui l'attend.
    #[test]
    fn late_probe_ignored() {
        let mut app = App::new(Store::default());
        app.screen = Screen::Add;
        app.add.step = AddStep::Address;
        app.add.busy = true;
        app.screen = Screen::Session;
        app.probed("192.168.1.2".into(), 24811, Ok("sha256:aa".into()));
        assert_eq!(app.screen, Screen::Session);
        assert!(!app.add.busy);
        app.screen = Screen::Add;
        app.add.busy = true;
        app.probed("192.168.1.2".into(), 24811, Ok("sha256:aa".into()));
        assert!(matches!(app.add.step, AddStep::Verify { .. }));
    }

    /// Une réponse arrivée après « Retour » garde ce qui est acquis et ne change pas d'écran.
    #[test]
    fn late_answers_keep_the_screen() {
        let new = |id: &str| Host { id: id.into(), name: "Salon".into(), address: "192.0.2.60".into(), fingerprint: Some("CC:03".into()), ..demo_host() };
        let mut app = App::new(Store::default());
        app.screen = Screen::Settings;
        app.pair_accepted(new("neuf"));
        assert!(app.screen == Screen::Settings && app.store.hosts.len() == 1 && app.store.selected.as_deref() != Some("neuf"));
        // Encore sur la page : elle le dit.
        let mut app = App::new(Store::default());
        (app.screen, app.add.step) = (Screen::Add, AddStep::Code);
        app.pair_accepted(new("neuf"));
        assert!(app.screen == Screen::Add && matches!(app.add.step, AddStep::Added(_)) && app.store.selected.is_some());
        // Un autre a été demandé depuis : sa demande continue, et la page ne dit pas que le premier est celui-là.
        let mut two = App::new(Store::default());
        (two.screen, two.add.step, two.add.only) = (Screen::Add, AddStep::Code, Some("192.0.2.61".into()));
        assert!(two.asks_another(&new("neuf")));
        two.pair_accepted(new("neuf"));
        assert!(two.add.step == AddStep::Code && two.store.hosts.len() == 1 && two.store.selected.is_none());
        two.add.only = Some("192.0.2.60".into());
        assert!(!two.asks_another(&new("neuf")));
        // « Regarder » : seulement si l'accueil montre encore cet ordinateur.
        let id = app.store.selected.clone().unwrap();
        for (screen, opens) in [(Screen::Home, true), (Screen::Settings, false)] {
            (app.screen, app.watch_pending) = (screen, Some(id.clone()));
            assert_eq!(app.watch_answered(&id), opens);
            assert!(app.watch_pending.is_none());
        }
        // Une console associée après « Retour » : gardée, sans revenir à l'accueil.
        app.screen = Screen::Settings;
        let p = crate::ps::PsPairing { host_id: "BB".into(), name: "PS5".into(), model: "PS5".into(), address: "192.0.2.61".into(), target: "ps5".into(), account: Some("x".into()) };
        app.ps_paired(&p, serde_json::json!({}));
        assert!(app.screen == Screen::Settings && app.store.playstation.console("BB").is_some() && app.store.selected.as_deref() == Some(id.as_str()));
        // Un compte approuvé après « Retour » : rien n'est gardé, l'accès se referme.
        let late = app.accounts.flow.attempt.wrapping_sub(1);
        let acts = app.account_signed_in(late, Ok(Default::default()));
        assert!(matches!(acts[..], [Action::AccountSignOut(_)]) && app.store.accounts.is_empty());
    }

    /// WEBOS-12 : OK sur un focus absent de l'écran dessiné le ramène sur le premier élément, sans rien activer.
    #[test]
    fn ok_on_a_focus_not_on_screen() {
        let mut app = App::new(Store::default());
        app.screen = Screen::Home;
        app.hits = vec![(Target::AddCard, Rect::new(100.0, 600.0, 200.0, 200.0))];
        app.hits_for = Some((Screen::Home, false));
        app.focus = Target::Setting(Setting::Restart);
        assert!(app.nav(Nav::Ok).is_empty());
        assert_eq!(app.focus, Target::AddCard);
        // Dessin d'un autre écran : le focus n'est pas jugé d'après lui.
        app.hits_for = Some((Screen::Settings, false));
        app.focus = Target::Setting(Setting::Restart);
        app.nav(Nav::Ok);
        assert_ne!(app.focus, Target::AddCard);
    }

    #[test]
    fn spatial_navigation() {
        let mut app = App::new(Store::default());
        app.hits = vec![
            (Target::Connect, Rect::new(100.0, 100.0, 200.0, 80.0)),
            (Target::Chip(Profile::Jeu), Rect::new(340.0, 110.0, 100.0, 60.0)),
            (Target::AddCard, Rect::new(100.0, 600.0, 200.0, 200.0)),
        ];
        app.focus = Target::Connect;
        app.nav(Nav::Right);
        assert_eq!(app.focus, Target::Chip(Profile::Jeu));
        app.nav(Nav::Down);
        assert_eq!(app.focus, Target::AddCard);
        app.nav(Nav::Up);
        assert!(matches!(app.focus, Target::Connect | Target::Chip(_)));
    }

    fn demo_host() -> Host {
        Host {
            id: "a".into(),
            name: "A".into(),
            address: "192.168.1.20".into(),
            port: 24811,
            fingerprint: None,
            user: String::new(),
            password: String::new(),
            os: None,
            gpu: None,
            av1: true,
            mac: None,
            wake: Vec::new(),
            relay: None,
            settings: Default::default(),
            last: None,
        }
    }

    fn info(version: &str) -> Polled {
        Polled { online: true, station: StationKnown::Info(StationLive { version: version.into(), ..Default::default() }), ..Default::default() }
    }

    /// Face à une Station Mac (docs/link-ui.md) : le menu Touches propose les touches du Mac, envoyées telles
    /// quelles ; un invité garde celles d'un PC ; « Ctrl agit comme ⌘ » ne se règle que face à un Mac, allumé tant
    /// qu'on ne l'a pas éteint, gardé pour l'ordinateur et donné tout de suite à sa session.
    #[test]
    fn keys_and_ctrl_command_with_a_mac() {
        crate::i18n::force_english(false);
        let mut app = App::new(Store::default());
        app.store.hosts.push(Host { os: Some("macOS 26.1".into()), ..demo_host() });
        app.store.hosts.push(Host { id: "b".into(), name: "B".into(), os: Some("Windows 11 Pro".into()), ..demo_host() });
        app.session = Some(SessionUi::new("a", "A", Profile::Jeu, false));
        assert!(app.session_mac());
        assert_eq!(app.activate(Target::Shortcut(0)), vec![Action::Shortcut(vec![0xE05B, 0x0F])], "⌘ ⇥");
        assert_eq!(app.activate(Target::Shortcut(4)), vec![Action::Shortcut(vec![0x38, 0xE05B, 0x01])], "⌥ ⌘ Échap");
        assert!(app.activate(Target::Shortcut(5)).is_empty(), "le menu du Mac n'a que cinq touches");
        app.session = Some(SessionUi::new("b", "B", Profile::Jeu, false));
        assert!(!app.session_mac());
        assert_eq!(app.activate(Target::Shortcut(0)), vec![Action::Shortcut(SHORTCUTS[0].keys.to_vec())]);
        // Un invité ne connaît pas le système de l'ordinateur : le menu d'un PC.
        app.session = Some(SessionUi::guest("a", "A", ShareRole::Kbm));
        assert!(!app.session_mac());
        // Le réglage : face au Mac seulement, donné à sa session.
        app.session = Some(SessionUi::new("a", "A", Profile::Jeu, false));
        app.store.selected = Some("a".into());
        assert_eq!(app.adjust(Setting::CtrlCommand, 1), vec![Action::Save, Action::ControlAsCommand(false)]);
        assert_eq!(app.store.hosts[0].settings.ctrl_command, Some(false));
        app.session = None;
        assert_eq!(app.adjust(Setting::CtrlCommand, 1), vec![Action::Save], "hors session, gardé seulement");
        assert_eq!(app.store.hosts[0].settings.ctrl_command, Some(true));
        app.store.selected = Some("b".into());
        assert!(app.adjust(Setting::CtrlCommand, 1).is_empty(), "face à un PC, pas de réglage");
        assert_eq!(app.store.hosts[1].settings.ctrl_command, None);
    }

    /// Manettes indisponibles sur l'ordinateur (docs/link-ui.md) : gardé au sondage, l'avis bref une fois par
    /// session quand l'image est là et qu'une manette est branchée ; jamais pour un invité.
    #[test]
    fn pads_unavailable_said_once_per_session() {
        crate::i18n::force_english(false);
        let mut app = App::new(Store::default());
        app.store.hosts.push(demo_host());
        app.polled("a", Polled { pads_unavailable: true, ..info("0.9.5") });
        assert!(app.live["a"].pads_unavailable);
        let said = |app: &App| app.session.as_ref().unwrap().notice.as_ref().map(|n| n.0.clone());
        app.session = Some(SessionUi::new("a", "A", Profile::Jeu, false));
        app.pads_unavailable_notice(1);
        assert_eq!(said(&app), None, "pas encore d'image");
        app.session.as_mut().unwrap().streamed = true;
        app.pads_unavailable_notice(0);
        assert_eq!(said(&app), None, "aucune manette branchée");
        app.pads_unavailable_notice(1);
        assert_eq!(said(&app).as_deref(), Some("Manettes indisponibles sur cet ordinateur."));
        app.session.as_mut().unwrap().notice = None;
        app.pads_unavailable_notice(2);
        assert_eq!(said(&app), None, "une fois par session");
        let mut guest = SessionUi::guest("a", "A", ShareRole::Player);
        guest.streamed = true;
        app.session = Some(guest);
        app.pads_unavailable_notice(1);
        assert_eq!(said(&app), None, "un invité ne le voit pas");
        // Une Station qui crée les manettes.
        app.polled("a", info("0.9.5"));
        assert!(!app.live["a"].pads_unavailable);
    }

    #[test]
    fn admin_address() {
        assert_eq!(admin_url("192.168.1.20", 24811), "https://192.168.1.20:24811/");
        assert_eq!(admin_url("fe80::1", 9443), "https://[fe80::1]:9443/");
        assert_eq!(admin_url("[fe80::1]", 9443), "https://[fe80::1]:9443/");
    }

    #[test]
    fn custom_profile_and_transport() {
        let mut app = App::new(Store::default());
        app.store.hosts.push(demo_host());
        let h = &app.store.hosts[0].settings;
        assert!(!h.is_custom() && !h.reliable_transport());
        // Fiable en Jeu : un écart ; revenir à Rapide n'en est plus un.
        app.adjust(Setting::Transport, 1);
        let h = &app.store.hosts[0].settings;
        assert!(h.is_custom() && h.reliable_transport() && h.reliable);
        app.adjust(Setting::Transport, 1);
        assert!(!app.store.hosts[0].settings.is_custom());
        // Bureau : fiable d'office ; Rapide est un écart, effacé par le choix d'un profil.
        app.activate(Target::Chip(Profile::Bureau));
        assert!(app.store.hosts[0].settings.reliable_transport());
        app.adjust(Setting::Transport, 1);
        assert!(app.store.hosts[0].settings.is_custom() && !app.store.hosts[0].settings.reliable_transport());
        app.store.hosts[0].settings.mbps = 40;
        app.activate(Target::Chip(Profile::Max));
        let h = &app.store.hosts[0].settings;
        assert!(!h.is_custom() && h.profile == Profile::Max && h.mbps == 0);
    }

    #[test]
    fn screen_line_follows_the_session() {
        crate::i18n::set_english(false);
        let mut app = App::new(Store::default());
        app.tv.panel = (3840, 2160);
        app.tv.refresh = 120;
        let mut h = demo_host();
        app.tv.hdr = false;
        assert_eq!(app.screen_line(&h), "Écran de 3840 × 2160 à 120 Hz, à la taille de cet écran");
        // Écran HDR, HDR allumé et proposé : « en HDR ».
        app.tv.hdr = true;
        assert_eq!(app.screen_line(&h), "Écran de 3840 × 2160 à 120 Hz, à la taille de cet écran, en HDR");
        h.settings.hdr = false;
        assert_eq!(app.screen_line(&h), "Écran de 3840 × 2160 à 120 Hz, à la taille de cet écran");
        app.tv.hdr = false;
        h.settings.resolution = 1080;
        h.settings.fps = 60;
        assert_eq!(app.screen_line(&h), "Écran de 1920 × 1080 à 60 Hz");
        app.live.insert("a".into(), HostLive { online: Online::Online, virtual_display: Some(false), ..Default::default() });
        assert_eq!(app.screen_line(&h), "Les écrans de l'ordinateur, tels quels");
    }

    /// « Réglage du HDR » : ouvert depuis les réglages de l'app sur les valeurs automatiques, gauche et droite changent
    /// la mire, « Terminer » garde les valeurs pour cet écran, « Revenir au réglage automatique » les retire.
    #[test]
    fn hdr_calibration() {
        use crate::mires::Step;
        crate::i18n::set_english(false);
        let mut app = App::new(Store::default());
        app.open_settings(true, Screen::Home);
        assert_eq!(app.activate(Target::Setting(Setting::HdrCalibration)), vec![Action::Mire(Some((Step::Peak, 13)))]);
        assert_eq!(app.screen, Screen::HdrCalibration);
        assert_eq!(app.nav(Nav::Right), vec![Action::Mire(Some((Step::Peak, 14)))]);
        app.activate(Target::CalNext);
        // Le plein écran ne dépasse pas le maximum choisi.
        assert_eq!(app.calibration.as_ref().unwrap().idx[1], 13);
        app.activate(Target::CalNext);
        app.nav(Nav::Right);
        assert_eq!(app.activate(Target::CalNext), vec![Action::Mire(Some((Step::White, 6)))]);
        let done = app.activate(Target::CalNext);
        assert_eq!(done, vec![Action::Mire(None), Action::Save]);
        assert_eq!((app.screen, app.focus), (Screen::Settings, Target::Setting(Setting::HdrCalibration)));
        let l = app.store.app.hdr_luminance.unwrap();
        assert_eq!((l.max, l.full_frame, l.min, l.sdr_white), (1100.0, 1000.0, 0.005, 200.0));
        assert_eq!(calibration_state(app.store.app.hdr_luminance.as_ref()), "Réglé à l'œil");
        // Rouvert sur les valeurs gardées ; Retour à la première étape : comme « Annuler ».
        assert_eq!(app.activate(Target::Setting(Setting::HdrCalibration)), vec![Action::Mire(Some((Step::Peak, 14)))]);
        assert_eq!(app.nav(Nav::Back), vec![Action::Mire(None)]);
        assert!(app.store.app.hdr_luminance.is_some());
        app.activate(Target::Setting(Setting::HdrCalibration));
        assert_eq!(app.activate(Target::CalAuto), vec![Action::Mire(None), Action::Save]);
        assert_eq!(app.store.app.hdr_luminance, None);
        // Écran SDR : pas de réglage.
        app.tv.hdr = false;
        assert!(app.activate(Target::Setting(Setting::HdrCalibration)).is_empty());
    }

    /// La puce « HDR » : cachée sur un écran SDR, allumée par défaut, inactive avec la première raison qui s'applique
    /// (docs/hdr.md), gardée pour l'ordinateur, sans faire passer le profil en « Personnalisé ».
    #[test]
    fn hdr_chip() {
        crate::i18n::set_english(false);
        let mut store = Store::default();
        store.hosts.push(demo_host());
        store.selected = Some("a".into());
        let mut app = App::new(store);
        app.tv.hdr = false;
        assert_eq!(app.hdr_ui(&app.store.hosts[0]), None);
        app.tv.hdr = true;
        let u = app.hdr_ui(&app.store.hosts[0]).unwrap();
        assert!(u.on && u.lit() && u.available());
        // Ordre des raisons : Station, puis format, puis décodeur.
        app.tv.hdr_decoder = false;
        app.store.hosts[0].settings.codec = "h264".into();
        app.live.insert("a".into(), HostLive { online: Online::Online, hdr: Some(StationHdr::Windows), ..Default::default() });
        assert_eq!(app.hdr_ui(&app.store.hosts[0]).unwrap().reason, Some(HdrReason::Windows));
        app.live.get_mut("a").unwrap().hdr = Some(StationHdr::Available);
        assert_eq!(app.hdr_ui(&app.store.hosts[0]).unwrap().help(), "Le HDR demande le format HEVC ou AV1.");
        app.store.hosts[0].settings.codec = "auto".into();
        assert_eq!(app.hdr_ui(&app.store.hosts[0]).unwrap().reason, Some(HdrReason::Decoder));
        // Inactive : la puce ne change rien, elle dit sa raison.
        assert!(app.activate(Target::HdrChip).is_empty());
        assert!(app.store.hosts[0].settings.hdr);
        app.tv.hdr_decoder = true;
        assert_eq!(app.activate(Target::HdrChip), vec![Action::Save]);
        assert!(!app.store.hosts[0].settings.hdr && !app.hdr_on(&app.store.hosts[0]));
        assert!(!app.store.hosts[0].settings.is_custom());
        // Un fichier d'avant le HDR : allumé.
        let old: crate::model::HostSettings = serde_json::from_str("{}").unwrap();
        assert!(old.hdr);
    }

    #[test]
    fn station_restart_and_update() {
        crate::i18n::set_english(false);
        let mut app = App::new(Store::default());
        app.store.hosts.push(demo_host());
        app.screen = Screen::Settings;
        app.polled("a", info("0.5.0"));

        // Redémarrage : un appareil en session, puis « quand même ».
        let a = app.adjust(Setting::Restart, 1);
        assert_eq!(a, vec![Action::Station { host: "a".into(), op: StationOp::Restart, force: false }]);
        app.station_answer("a", StationOp::Restart, Err(StationRefusal::InSession(Some("Pixel 9".into()))));
        assert!(matches!(&app.dialog, Some(Dialog::Force { device, .. }) if device == "Pixel 9"));
        let a = app.activate(Target::DialogOk);
        assert_eq!(a, vec![Action::Station { host: "a".into(), op: StationOp::Restart, force: true }]);
        app.station_answer("a", StationOp::Restart, Ok(None));
        assert_eq!(app.station_waiting(), Some("a"));
        // Encore là (pas encore arrêtée), puis arrêtée, puis revenue.
        app.polled("a", info("0.5.0"));
        assert_eq!(app.station_waiting(), Some("a"));
        app.polled("a", Polled::default());
        app.polled("a", info("0.5.0"));
        assert_eq!(app.station_waiting(), None);
        assert_eq!(app.station.as_ref().and_then(|s| s.message.as_deref()), Some("La Station a redémarré."));

        // Mise à jour : finie quand la Station revient dans la version visée.
        app.adjust(Setting::Update, 1);
        app.station_answer("a", StationOp::Update, Ok(Some("0.5.1".into())));
        app.polled("a", Polled::default());
        app.polled("a", info("0.5.1"));
        assert_eq!(app.station.as_ref().and_then(|s| s.message.as_deref()), Some("KyberNow Station 0.5.1 est en place."));

        // Trop tôt, Station trop ancienne : un message, rien en cours.
        app.adjust(Setting::Restart, 1);
        app.station_answer("a", StationOp::Restart, Err(StationRefusal::TooSoon));
        assert!(app.station.as_ref().is_some_and(|s| s.phase == StationPhase::Idle && s.message.as_deref() == Some("La Station vient de redémarrer. Réessayez dans une minute.")));
        app.adjust(Setting::Restart, 1);
        app.station_answer("a", StationOp::Restart, Err(StationRefusal::Unsupported));
        assert_eq!(app.station.as_ref().and_then(|s| s.message.as_deref()), Some(station_too_old()));
    }

    /// Une Station 0.11.2 qui annonce la 0.11.3, installable.
    fn offered(version: &str) -> Polled {
        Polled { online: true, station: StationKnown::Info(StationLive { version: version.into(), update_available: true, update_version: Some("0.11.3".into()), installable: true, ..Default::default() }), ..Default::default() }
    }

    /// Mise à jour des Stations, le bandeau de l'accueil : la flèche bas depuis « Se connecter », le flux des réglages
    /// (confirmation, suivi, avis bref) ; « Plus tard » gardé pour cet ordinateur et cette version.
    #[test]
    fn station_banner_flow() {
        use crate::station_offer::{HomeBanner, OfferBanner};
        crate::i18n::force_english(false);
        let mut app = App::new(Store::default());
        app.store.hosts.push(demo_host());
        app.polled("a", offered("0.11.2"));
        app.live.get_mut("a").unwrap().offer.banner = OfferBanner::Update("0.11.3".into());
        assert_eq!(app.home_banner("a"), Some(HomeBanner::Update("0.11.3".into())));
        app.focus = Target::Connect;
        app.nav(Nav::Down);
        assert_eq!(app.focus, Target::OfferUpdate);
        app.nav(Nav::Up);
        assert_eq!(app.focus, Target::Connect);
        assert_eq!(app.activate(Target::OfferUpdate), vec![Action::Station { host: "a".into(), op: StationOp::Update, force: false }]);
        assert_eq!(app.home_banner("a"), Some(HomeBanner::Busy));
        app.station_answer("a", StationOp::Update, Err(StationRefusal::InSession(Some("Pixel 9".into()))));
        assert!(matches!(&app.dialog, Some(Dialog::Force { .. })));
        assert_eq!(app.activate(Target::DialogOk), vec![Action::Station { host: "a".into(), op: StationOp::Update, force: true }]);
        assert_eq!(app.focus, Target::Connect);
        app.station_answer("a", StationOp::Update, Ok(Some("0.11.3".into())));
        app.polled("a", Polled::default());
        app.polled("a", info("0.11.3"));
        assert_eq!(app.toast.as_ref().map(|(m, _)| m.as_str()), Some("KyberNow Station 0.11.3 est en place."));
        assert!(app.offer_tick().is_empty());
        assert!(app.station.is_none());
        assert_eq!(app.home_banner("a"), None);

        // Un échec : son texte, « Réessayer » et « Plus tard ».
        app.polled("a", offered("0.11.2"));
        app.live.get_mut("a").unwrap().offer.banner = OfferBanner::Update("0.11.3".into());
        app.activate(Target::OfferUpdate);
        app.station_answer("a", StationOp::Update, Err(StationRefusal::TooSoon));
        assert!(matches!(app.home_banner("a"), Some(HomeBanner::Failed(m)) if m.contains("Réessayez dans une minute")));
        assert_eq!(app.activate(Target::OfferLater), vec![Action::Save]);
        assert_eq!(app.store.station_offers["a"].snoozed_version.as_deref(), Some("0.11.3"));
        assert_eq!(app.home_banner("a"), None);
        assert!(app.station.is_none());
    }

    /// L'avis après une mise à jour de l'app : « Tout mettre à jour » l'une après l'autre ; un appareil en session
    /// reste sur sa ligne ; Retour vaut « Plus tard » pour celles qui ne sont pas à jour.
    #[test]
    fn station_notice_flow() {
        use crate::station_offer::RowState;
        crate::i18n::force_english(false);
        let mut app = App::new(Store::default());
        app.store.hosts.push(demo_host());
        app.store.hosts.push(Host { id: "b".into(), name: "B".into(), ..demo_host() });
        app.polled("a", offered("0.11.2"));
        app.polled("b", offered("0.11.2"));
        assert!(app.can_show_station_notice());
        app.open_station_notice(vec![("a".into(), "A".into(), "0.11.3".into()), ("b".into(), "B".into(), "0.11.3".into())], "0.11.3");
        assert_eq!(app.focus, Target::NoticeMain);
        assert_eq!(app.nav(Nav::Ok), vec![Action::Station { host: "a".into(), op: StationOp::Update, force: false }]);
        app.station_answer("a", StationOp::Update, Err(StationRefusal::InSession(Some("Pixel 9".into()))));
        assert!(app.dialog.is_none());
        assert_eq!(app.offer_tick(), vec![Action::Station { host: "b".into(), op: StationOp::Update, force: false }]);
        app.station_answer("b", StationOp::Update, Ok(Some("0.11.3".into())));
        app.polled("b", Polled::default());
        app.polled("b", info("0.11.3"));
        // La ligne le dit : pas d'avis bref par-dessus.
        assert!(app.toast.is_none());
        assert!(app.offer_tick().is_empty());
        let n = app.station_notice.as_ref().unwrap();
        assert_eq!(n.rows[0].state, RowState::Refused("Pixel 9".into()));
        assert_eq!(n.rows[1].state, RowState::Done);
        assert_eq!(app.activate(Target::NoticeRow(0)), vec![Action::Station { host: "a".into(), op: StationOp::Update, force: true }]);
        app.station_answer("a", StationOp::Update, Err(StationRefusal::Other("Échec".into())));
        app.offer_tick();
        assert!(matches!(&app.station_notice.as_ref().unwrap().rows[0].state, RowState::Failed(m) if m == "Échec"));
        assert_eq!(app.nav(Nav::Back), vec![Action::Save]);
        assert!(app.station_notice.is_none());
        assert_eq!(app.store.station_offers.get("a").and_then(|m| m.snoozed_version.as_deref()), Some("0.11.3"));
        assert!(!app.store.station_offers.contains_key("b"));
    }

    #[test]
    fn wake_targets_kept_and_used() {
        let mut app = App::new(Store::default());
        app.store.hosts.push(demo_host());
        // « Hors de chez vous ? » déjà dit aujourd'hui (sans compte, crate::welcome) : le réveil de toujours.
        app.store.welcome.away_hint.push(("a".into(), crate::model::now_secs()));
        let target = WakeTarget { mac: "3c:7c:3f:12:ab:cd".into(), ..Default::default() };
        // Hors ligne sans cible : « Réessayer » sonde de nouveau.
        app.polled("a", Polled::default());
        assert_eq!(app.activate(Target::Connect), vec![Action::Poll("a".into())]);
        // Les cibles d'Admin sont gardées, même si un sondage suivant n'en donne pas.
        assert!(app.polled("a", Polled { online: true, wake: vec![target.clone()], ..Default::default() }));
        app.polled("a", Polled { online: true, ..Default::default() });
        assert_eq!(app.store.hosts[0].wake, vec![target]);
        // Hors ligne avec des cibles : réveil, puis sondé souvent jusqu'au retour.
        app.polled("a", Polled::default());
        assert_eq!(app.activate(Target::Connect), vec![Action::Wake("a".into())]);
        assert_eq!(app.fast_poll(), vec!["a".to_string()]);
        app.polled("a", Polled::default());
        assert_eq!(app.waking(), Some("a"));
        app.polled("a", Polled { online: true, ..Default::default() });
        assert!(app.waking().is_none() && app.fast_poll().is_empty());
    }

    #[test]
    fn remove_asks_first() {
        let mut app = App::new(Store::default());
        app.store.hosts.push(demo_host());
        app.screen = Screen::Settings;
        app.adjust(Setting::Remove, 1);
        assert_eq!(app.store.hosts.len(), 1);
        assert_eq!(app.focus, Target::DialogCancel);
        app.nav(Nav::Back);
        assert!(app.dialog.is_none() && app.store.hosts.len() == 1);
        assert_eq!(app.focus, Target::Setting(Setting::Remove));
        app.adjust(Setting::Remove, 1);
        app.activate(Target::DialogOk);
        assert!(app.store.hosts.is_empty() && app.screen == Screen::Home);
    }

    #[test]
    fn mode_follows_panel() {
        let mut app = App::new(Store::default());
        app.tv.panel = (3840, 2160);
        app.tv.refresh = 120;
        let mut h = Host {
            id: "a".into(),
            name: "A".into(),
            address: "x".into(),
            port: 1,
            fingerprint: None,
            user: String::new(),
            password: String::new(),
            os: None,
            gpu: None,
            av1: true,
            mac: None,
            wake: Vec::new(),
            relay: None,
            settings: Default::default(),
            last: None,
        };
        assert_eq!(app.session_mode(&h), (3840, 2160, 120));
        assert_eq!(app.codec_for(&h), "hevc");
        h.settings.fps = 30;
        h.settings.resolution = 1080;
        assert_eq!(app.session_mode(&h), (1920, 1080, 30));
        h.settings.codec = "av1".into();
        assert_eq!(app.codec_for(&h), "av1");
        h.settings.fps = 120;
        assert_eq!(app.codec_for(&h), "hevc");
    }
}

/// La cible du bouton « Donner » / « Reprendre » d'un droit (`ShareMove`) pour l'invité `i`.
pub fn share_move_target(m: ShareMove, i: usize) -> Target {
    match m {
        ShareMove::Pads => Target::SharePads(i),
        ShareMove::Kbm => Target::ShareKbm(i),
    }
}
