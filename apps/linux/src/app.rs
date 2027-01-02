//! L'état de l'interface et ce que font les touches, sans SDL ni cœur : les
//! écrans se dessinent aussi sans l'app (captures, `kybernow --preview`).
//!
//! Trois interfaces, d'après les maquettes (https://claude.ai/artifact/MgBJNBJ4WEMFvVB6Ujfxhc) :
//! **bureau** (fenêtre, souris et clavier), **portable** (Steam Deck et
//! consoles sous gamescope, 1280 × 800, à la manette) et **salon** (SteamOS
//! au téléviseur, à trois mètres). Chaque élément qu'on peut choisir est une
//! `Target` ; les écrans les inscrivent avec leur rectangle à chaque dessin.
//! Les flèches vont au plus proche dans leur direction (navigation spatiale),
//! la souris à ce qu'elle survole. Les choix rendent des `Action`, que le
//! pilote (`device`) exécute.

pub use kybernow_ui::pairing::PairEnd;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tiny_skia::Pixmap;

use kybernow_rules::address::{ADMIN_PORT, admin_url, host_for_url, parse_address, ADDRESS_EXAMPLE};
use kybernow_rules::fingerprint;
use kybernow_rules::format::{format_code, recording_clock};
use kybernow_rules::limits::{clamp_manual_mbps, manual_mbps, Device, MAX_GUESTS};
use kybernow_rules::upscale::Cuts;

use kybernow_ui::definitions;
use crate::i18n::{english, tr};
use crate::journal::{JournalDone, JournalStep};
use crate::model::{Host, Profile, Store};
pub use kybernow_ui::lend::{LendAvail, LendState, LendSlotUi, LendLive, BorrowSource, BorrowUi, waiting_for, ask_host, time_left_label, LendSteam, lend_duration_label, LendHostState, LendNoticeKind, LendRequestUi, LendHostView, LendOp, InviteUi, invitation_added_notice, BorrowSessionUi, LendCodeUi, LEND_DURATIONS, LEND_DURATION_DEFAULT};
pub use kybernow_ui::share::{relay_wait, RELAY_LINK_WAIT, ShareRelay, ShareRole, ShareAvail, ShareGuest, app_label, duration_label, guests_label, guest_title, ShareMove, watch_stop_word, watch_title, ShareQuality, requests_label, watch_word, watch_screen_word};

/// Un rectangle, en points de l'interface (ceux des maquettes).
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

/// L'interface, d'après l'écran et le compositeur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Fenêtre de bureau, souris et clavier (maquettes « Bureau »).
    Desktop,
    /// Steam Deck et consoles portables, à la manette (maquettes « Steam Deck »).
    Handheld,
    /// SteamOS au téléviseur, à la manette, à trois mètres (maquettes « salon »).
    Tv,
}

impl Layout {
    pub fn console(self) -> bool {
        self != Layout::Desktop
    }
}

/// Une touche de navigation : manette, clavier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    Left,
    Right,
    Ok,
    Back,
    /// Y : réglages de l'ordinateur.
    Options,
    /// X : ajouter un ordinateur.
    Add,
    /// Sélection (⧉) : « Rejoindre avec un code » (KyberNow Share).
    Join,
    /// L1 / R1 : profil précédent, suivant (accueil) ; rubrique (réglages).
    PrevTab,
    NextTab,
    /// Start (☰) : réglages de l'app.
    Menu,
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

/// Une erreur dite sous le nom de l'ordinateur, à l'accueil (docs/link-ui.md, « Accueil »).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostError {
    /// Admin refuse le compte de l'appareil (401).
    PasswordRefused,
    /// Le certificat d'Admin n'est plus celui de l'appairage : la Station a été réinstallée.
    Reinstalled,
}

impl HostError {
    pub fn text(self) -> &'static str {
        match self {
            HostError::PasswordRefused => tr("Mot de passe refusé : mettez-le à jour dans les réglages.", "Password refused: update it in the settings."),
            HostError::Reinstalled => tr("La Station a été réinstallée : vérifiez son empreinte dans les réglages.", "The Station was reinstalled: check its fingerprint in the settings."),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct HostLive {
    pub online: Online,
    /// L'erreur de la dernière sonde, dite sous le nom (mot de passe refusé, Station réinstallée).
    pub error: Option<HostError>,
    /// La Station a un écran virtuel (`None` : pas encore su).
    pub virtual_display: Option<bool>,
    /// La Station, depuis sa dernière réponse (`None` : jamais répondu).
    pub station: Option<StationLive>,
    /// Ce que cet appareil peut régler de l'ordinateur (`None` : jamais répondu).
    pub rights: Option<crate::computer::Rights>,
    /// Le compte de cet appareil a été créé par l'appairage par code (Admin
    /// 0.5.0 et suivantes ; `None` : Admin ne le dit pas).
    pub own_device: Option<bool>,
    /// Écrans que la Station sait créer (`virtual_display.max_screens` de
    /// `GET /api/stream/info`, multi-écrans) ; `None` : pas encore su, ou une
    /// Station antérieure, qui n'en crée qu'un.
    pub max_screens: Option<usize>,
    /// Il prend cet appareil comme écran (docs/ecran-en-plus.md), et un autre pendant une session.
    pub near: kybernow_ui::near::Able,
    /// KyberNow Share : ce que « Partager » peut faire avec cet ordinateur
    /// (`Info::share`) ; `None` : pas encore su.
    pub share: Option<ShareAvail>,
    /// Prêt de l'ordinateur : ce que « Prêter l'ordinateur… » peut faire (`Info::lend`) ; `None` : pas encore su.
    pub lend: Option<LendAvail>,
    /// Prêt de l'ordinateur, hors session : la vue du prêt (`Console::lend_state`), sondée quand le prêt est activé :
    /// l'accueil dit « Prêté à {prénom} » et propose « Reprendre l'ordinateur ».
    pub lend_view: Option<LendHostView>,
    /// L'ordinateur ne crée pas les manettes de l'appareil (`gamepads` de `GET /api/stream/info`, Station Mac tant
    /// qu'Apple n'a pas accordé son droit) : « Manettes indisponibles sur cet ordinateur » (docs/link-ui.md).
    pub pads_unavailable: bool,
    /// Le HDR que la Station propose (`info.hdr`) ; `None` : pas encore sondée.
    pub hdr: Option<StationHdr>,
    /// Mise à jour des Stations : le bandeau, la puce et l'avis, calculés par la couche appareil avec le cœur
    /// (`station_offer`) à chaque tour de boucle.
    pub offer: crate::station_offer::StationOffer,
    /// Hors de chez soi, la Station laisse cet appareil la mettre à jour (`station_offer::look_away`).
    pub far_update: bool,
}

// MARK: - HDR (docs/hdr.md ; textes : docs/link-ui.md, « HDR »)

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
    /// Sans écran virtuel, l'écran du PC est en SDR.
    Display,
}

/// Pourquoi la puce « HDR » est inactive, la première raison qui s'applique, dans l'ordre du cœur
/// (`profile::hdr_block` : la Station, puis le format, puis le décodeur).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HdrReason {
    Station,
    Windows,
    Encoder,
    PcDisplay,
    Format,
    Decoder,
}

impl HdrReason {
    pub fn text(self) -> &'static str {
        match self {
            HdrReason::Station => tr("L'ordinateur ne propose pas le HDR.", "The computer doesn't offer HDR."),
            HdrReason::Windows => tr("Le HDR demande Windows 11 24H2 sur l'ordinateur.", "HDR needs Windows 11 24H2 on the computer."),
            HdrReason::Encoder => tr("La carte graphique de l'ordinateur ne fait pas le HDR.", "The computer's graphics card doesn't do HDR."),
            HdrReason::PcDisplay => tr("L'écran de l'ordinateur n'est pas en HDR.", "The computer's display isn't in HDR."),
            HdrReason::Format => tr("Le HDR demande le format HEVC ou AV1.", "HDR needs the HEVC or AV1 format."),
            HdrReason::Decoder => tr("Cet appareil ne décode pas le HDR.", "This device can't decode HDR."),
        }
    }
}

/// La puce « HDR » d'un ordinateur (ou d'une console) : son choix, et la raison quand elle est inactive.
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

/// « Texte net (4:4:4) » inactif avec le HDR allumé.
pub fn hdr_no_444() -> &'static str {
    tr("Le HDR n'existe pas en 4:4:4.", "HDR doesn't exist in 4:4:4.")
}

/// « HDR, allumé » / « HDR, éteint » : l'état de la puce, dit au survol.
pub fn hdr_state_label(on: bool) -> &'static str {
    if on { tr("HDR, allumé", "HDR, on") } else { tr("HDR, éteint", "HDR, off") }
}

/// Multi-écrans (docs/multi-ecrans.md) : ce que la session prendra pour
/// l'ordinateur choisi, calculé par la couche appareil avec le cœur (le même
/// calcul que la session : réglage « Écrans », profil, définition sur mesure,
/// écran virtuel, écrans de l'appareil et ce que la Station sait créer).
/// L'accueil et la ligne « Écrans » des réglages le lisent.
#[derive(Clone, Debug, PartialEq)]
pub struct ScreensPlan {
    /// Écrans pris : 1 (« Cet écran »), ou au moins 2.
    pub count: usize,
    /// Le réglage « Écrans » se change ; sinon il est inactif, sur « Cet écran ».
    pub enabled: bool,
    /// La valeur que les réglages montrent : 0 Auto, 1 Cet écran, 2 Tous les écrans.
    pub shown: usize,
}

impl Default for ScreensPlan {
    fn default() -> Self {
        Self { count: 1, enabled: true, shown: 0 }
    }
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

    /// Par le relais, quel que soit le transport : la puce « Par le relais ».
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
/// appareil ↔ relais et relais ↔ Station, quand ils sont mesurés.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct RouteUi {
    pub kind: PathKind,
    pub rtt_client: Option<f64>,
    pub rtt_station: Option<f64>,
}

impl RouteUi {
    /// L'aller-retour de bout en bout par le relais, en ms (appareil ↔ relais, puis relais ↔ Station).
    pub fn total_ms(&self) -> Option<f64> {
        Some(self.rtt_client? + self.rtt_station?)
    }
}

/// La Station d'un ordinateur, d'après `GET /api/stream/info` (cœur :
/// `Info::station`, absent avant la 0.5.0).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StationLive {
    /// Version de la Station (celle d'Admin), vide si elle ne la dit pas.
    pub version: String,
    /// La Station se redémarre et se met à jour depuis un appareil (0.5.0 et suivantes).
    pub supported: bool,
    /// Une version plus récente est publiée.
    pub available: bool,
    pub update_version: Option<String>,
    /// Elle s'installe depuis un appareil.
    pub installable: bool,
    /// Elle s'installe sur l'ordinateur, avec l'installateur.
    pub requires_setup: bool,
    pub installing: bool,
    pub restarting: bool,
    /// Le compte de cet appareil ne la redémarre pas (`Info::can_restart`).
    pub no_restart: bool,
    /// Elle sait créer une DualSense ; `None` : elle ne le dit pas.
    pub dualsense: Option<bool>,
}

impl StationLive {
    /// « Redémarrer la Station » a un sens d'ici : elle connaît la commande, et cet appareil en a le droit.
    pub fn can_restart(&self) -> bool {
        self.supported && !self.no_restart
    }

    /// Une mise à jour à lancer depuis cet appareil : sa version.
    pub fn installable_version(&self) -> Option<&str> {
        (self.supported && self.available && self.installable && !self.requires_setup).then(|| self.update_version.as_deref().unwrap_or(""))
    }
}

/// Redémarrer ou mettre à jour la Station.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StationKind {
    Restart,
    Update,
}

/// Où en est un redémarrage ou une mise à jour de la Station.
#[derive(Clone, Debug, PartialEq)]
pub enum StationStep {
    /// La demande est partie (une mise à jour : Admin télécharge et vérifie d'abord).
    Asking,
    /// Admin a accepté : la Station s'arrête puis revient ; l'app la sonde
    /// toutes les 2 s. `target` : la version attendue (mise à jour).
    Waiting { since: Instant, target: Option<String>, saw_down: bool },
    Done(String),
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct StationOp {
    pub host: String,
    pub kind: StationKind,
    pub step: StationStep,
}

impl StationOp {
    pub fn busy(&self) -> bool {
        matches!(self.step, StationStep::Asking | StationStep::Waiting { .. })
    }
}

/// Un refus d'Admin, pour l'interface (cœur : `StationError`).
#[derive(Clone, Debug, PartialEq)]
pub enum StationRefusal {
    /// Un appareil est en session (son nom, si Admin le donne).
    InSession(Option<String>),
    TooSoon,
    RequiresSetup,
    /// Station 0.4.9 ou plus ancienne.
    Unsupported,
    /// Coupé, la demande de mise à jour partie (`StationError::may_have_started`).
    Cut,
    /// Le reste, avec le message d'Admin ou du cœur.
    Other(String),
}

/// Une confirmation par-dessus les réglages.
#[derive(Clone, Debug, PartialEq)]
pub enum Confirm {
    /// Retirer l'ordinateur de cet appareil.
    Remove { host: String, name: String },
    /// Un appareil est en session : recommencer avec `force` coupe sa session.
    Force { host: String, kind: StationKind, device: String },
    /// Prêt de l'ordinateur : « Rendre l'ordinateur à {hôte} ? » (la session d'emprunt `session`).
    GiveBack { session: SessionId, host: String },
    /// Consoles PlayStation : « Retirer le compte {nom} et ses {n} consoles ? ».
    RemovePsAccount { account: String, name: String, consoles: usize },
    /// Comptes KyberNow : « Se déconnecter de {compte} ? » (la clé du compte, son nom).
    SignOut { account: String, name: String },
    /// Un réglage de l'ordinateur que la Station veut voir confirmé (`text`) : la même demande, refaite.
    Computer { host: String, text: String, path: String, body: serde_json::Value },
}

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

/// Le réseau de cet appareil.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NetInfo {
    pub kind: NetKind,
    /// Vitesse du lien en Mbit/s (Ethernet), ou débit du Wi-Fi.
    pub link_mbps: Option<u32>,
    /// Bande du Wi-Fi (« 5 GHz »).
    pub band: Option<String>,
    /// Le nom du Wi-Fi en service (NetworkManager ; `None` sans nmcli) : le réseau du test du profil Auto.
    pub ssid: Option<String>,
    /// L'adresse de l'appareil sur son réseau ; vide : aucune.
    pub address: String,
}

/// Ce que sait faire cet appareil (Réglages de l'app › « Cet appareil »).
#[derive(Clone, Debug)]
pub struct Machine {
    /// « Fedora Linux 42 », « SteamOS 3.7 ».
    pub os: String,
    /// Bureau : « GNOME 48, Wayland », « gamescope ».
    pub desktop: String,
    /// « Steam Deck OLED », nom du produit (DMI), ou vide.
    pub model: String,
    /// La carte graphique (pilote VA-API ou DRM).
    pub gpu: String,
    /// Décodés par la carte graphique (VA-API).
    pub hw_h264: bool,
    pub hw_hevc: bool,
    pub hw_av1: bool,
    /// HEVC 4:4:4 décodé par la carte (Intel récentes) ; sinon le processeur.
    pub hw_hevc444: bool,
    /// Cet appareil sait agrandir l'image d'un ordinateur (`device::upscaler::capable`) ; jamais un Raspberry Pi.
    pub upscales: bool,
    /// VA-API présent.
    pub vaapi: bool,
    /// PyroWave décodé par la carte graphique (Vulkan), d'après la sonde du lancement (docs/pyrowave-client-linux.md) :
    /// faux pendant la sonde, sur le Raspberry Pi et sans Vulkan 1.3 qui convienne.
    pub pyrowave: bool,
    /// Écran : définition et fréquence (celles de la fenêtre).
    pub display: (u32, u32),
    pub refresh: u32,
    pub display_name: String,
    /// L'écran branché annonce la fréquence variable (DRM `vrr_capable`) ;
    /// `None` : on ne sait pas (pas de DRM lisible).
    pub vrr: Option<bool>,
    /// Sortie son : voies, nom et fréquence (Hz, 0 : inconnue).
    pub audio_channels: u32,
    pub audio_name: String,
    pub audio_rate: u32,
    /// Batterie : pourcentage, sur secteur ou non.
    pub battery: Option<(u32, bool)>,
    /// Un Raspberry Pi (arbre des périphériques), avec ce qu'il décode par V4L2.
    pub pi: Option<Pi>,
    /// Température du processeur (°C), lue toutes les quelques secondes (Pi).
    pub temp_c: Option<f32>,
    /// Modes de l'écran branché, lus par DRM : fréquence la plus haute en
    /// 1080p, et le plus grand mode (largeur, hauteur, fréquence) ; 0 : inconnus.
    pub max_hz_1080p: u32,
    pub max_mode: (u32, u32, u32),
}

/// Un Raspberry Pi : modèle court, génération (famille de la puce), mémoire,
/// décodeurs V4L2 présents (`/sys/class/video4linux`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pi {
    /// « Raspberry Pi 5 », « Raspberry Pi 400 », « Compute Module 5 », « Raspberry Pi Zero 2 W ».
    pub model: String,
    /// 5 : BCM2712 (Pi 5, 500, CM5) ; 4 : BCM2711 (Pi 4, 400, CM4) ; 3 : BCM2837 (Pi 3, Zero 2 W) ; 0 : plus ancien ou inconnu.
    pub generation: u8,
    /// Mémoire vive, en Go (arrondie).
    pub ram_gb: u32,
    /// Décodeur H.264 `bcm2835-codec` (Pi 3 et 4 ; absent du Pi 5).
    pub v4l2_h264: bool,
    /// Décodeur HEVC `rpivid` ou `rpi-hevc-dec` (Pi 4 et 5), API V4L2 « request ».
    pub v4l2_hevc: bool,
}

impl Pi {
    /// La plus grande hauteur d'image que la sortie HDMI du Pi affiche : 4K
    /// (Pi 4 et 5, HDMI 2.0, 60 Hz) ; 1080p pour les plus anciens (HDMI 1.4).
    pub fn max_height(&self) -> u32 {
        if self.generation >= 4 { 2160 } else { 1080 }
    }

    /// La fréquence la plus haute que le Pi sort à cette hauteur : 4K et 1440p
    /// à 60 Hz ; 1080p à 120 Hz sur les Pi 4 et 5 (bande passante HDMI 2.0, pas
    /// encore vérifié sur une carte), 60 Hz avant.
    pub fn max_hz(&self, height: u32) -> u32 {
        if height <= 1080 && self.generation >= 4 { 120 } else { 60 }
    }

    /// « HDMI 2.0 » / « HDMI 1.4 ».
    pub fn hdmi(&self) -> &'static str {
        if self.generation >= 4 { "HDMI 2.0" } else { "HDMI 1.4" }
    }

    /// Le nom de la carte graphique de la puce : « VideoCore VII ».
    pub fn gpu(&self) -> &'static str {
        match self.generation {
            5 => "VideoCore VII",
            4 => "VideoCore VI",
            _ => "VideoCore IV",
        }
    }
}

impl Default for Machine {
    fn default() -> Self {
        Self {
            os: "Linux".into(),
            desktop: String::new(),
            model: String::new(),
            gpu: String::new(),
            hw_h264: true,
            hw_hevc: true,
            hw_av1: false,
            hw_hevc444: false,
            upscales: true,
            vaapi: true,
            pyrowave: false,
            display: (1280, 800),
            refresh: 60,
            display_name: String::new(),
            vrr: None,
            audio_channels: 2,
            audio_name: "PipeWire".into(),
            audio_rate: 0,
            battery: None,
            pi: None,
            temp_c: None,
            max_hz_1080p: 0,
            max_mode: (0, 0, 0),
        }
    }
}

/// Les définitions proposées, en hauteur ; 0 : comme cet écran.
pub const HEIGHTS: [u32; 6] = [0, 2160, 1440, 1080, 800, 720];

impl Machine {
    pub fn on_battery(&self) -> bool {
        self.battery.is_some_and(|(_, ac)| !ac)
    }

    /// Les formats décodés, pour les profils : H.264 et HEVC par la carte ou
    /// le processeur ; AV1 par la carte seulement (FFmpeg est compilé sans
    /// décodeur AV1 logiciel).
    pub fn decodes(&self, codec: &str) -> bool {
        match codec {
            "h264" => true,
            // HEVC : par la carte, sinon par le processeur.
            "hevc" => true,
            "av1" => self.hw_av1,
            _ => true,
        }
    }

    /// Un décodeur matériel existe (VA-API, ou V4L2 sur le Pi).
    pub fn hw_any(&self) -> bool {
        self.hw_h264 || self.hw_hevc || self.hw_av1
    }

    /// Le décodeur matériel de chaque format que la session prend (H.264, HEVC, AV1) : VA-API, ou V4L2 sur le Pi
    /// (H.264, HEVC ; pas d'AV1).
    pub fn hw_decoders(&self) -> [bool; 3] {
        let hw = self.vaapi || self.pi.is_some();
        [self.hw_h264 && hw, self.hw_hevc && hw, self.hw_av1 && self.vaapi]
    }

    /// Le décodeur matériel à ouvrir (`kn_decoder_open`) : 1 VA-API, 2 V4L2 (Raspberry Pi sans VA-API).
    pub fn hw_backend(&self) -> i32 {
        if self.pi.is_some() && !self.vaapi { 2 } else { 1 }
    }

    /// Le nom du décodeur matériel, pour les étiquettes : « carte graphique », « décodeur du Pi ».
    pub fn hw_name(&self) -> &'static str {
        if self.pi.is_some() { tr("décodeur du Pi", "Pi decoder") } else { tr("carte graphique", "graphics card") }
    }

    /// La plus grande hauteur d'image que cet appareil affiche (Pi : sa sortie HDMI).
    pub fn max_height(&self) -> u32 {
        self.pi.as_ref().map(|p| p.max_height()).unwrap_or(u32::MAX)
    }

    /// La fréquence la plus haute possible pour une hauteur d'image : sur le
    /// Pi, celle de sa sortie, bornée par ce que l'écran annonce en 1080p
    /// (DRM) ; ailleurs, celle de l'écran (au moins 60).
    pub fn max_hz(&self, height: u32) -> u32 {
        match &self.pi {
            Some(p) => {
                let hz = p.max_hz(height);
                if height <= 1080 && self.max_hz_1080p > 0 { hz.min(self.max_hz_1080p.max(self.refresh)) } else { hz.min(self.refresh.max(60)) }
            }
            None => {
                let mut hz = self.refresh.max(60);
                if height <= 1080 {
                    hz = hz.max(self.max_hz_1080p);
                }
                hz
            }
        }
    }

    /// « 1080p », « 4K », « 800p ».
    pub fn height_label(h: u32) -> String {
        if h >= 2160 { "4K".into() } else { format!("{h}p") }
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
    FirstImages,
    Streaming,
    Reconnecting { attempt: u32, max: u32 },
    /// Dernier recours de la connexion : le cœur redémarre la Station, puis
    /// reprend du début (« La Station redémarre… »).
    StationRestarting,
    Ending,
    Ended { error: Option<String> },
}

/// Statistiques de la dernière seconde (barre, menu de session).
#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub latency_ms: Option<f64>,
    pub fps: f64,
    pub mbps: f64,
    pub lost: u32,
    pub mode: String,
    pub decoder: String,
    /// Son : le tampon et la sortie (ms), ligne « Son » des statistiques.
    pub audio: Option<(f64, f64)>,
    /// Les 30 dernières secondes des pertes : images perdues, paquets perdus, images clés demandées (« Pertes · 30 s »).
    pub losses: Vec<(u32, u32, u32)>,
    /// Depuis le début de la session : images et paquets perdus (« Session : 12 images, 40 paquets »).
    pub session_lost: (u64, u64),
    /// Aller-retour réseau (ms), ligne « Réseau ».
    pub rtt_ms: Option<f64>,
    /// Part des images montrées dont la latence est mesurée (%), ligne « Mesures ».
    pub measured: Option<f64>,
    /// Latences des dernières secondes (courbe de la barre).
    pub history: Vec<f64>,
    /// Le trajet d'une image (docs/link-ui.md, « Statistiques ») : capture, encodage, envoi, réseau, décodage,
    /// affichage, en ms (médianes de la seconde) ; `None` : pas de mesure (« — »). Voir [`Stats::stages`].
    pub stages: [Option<f64>; 6],
    /// Un écran au moins de l'image est en HDR (`Second::hdr`) : « HDR » après le format.
    pub hdr: bool,
    /// Images envoyées par l'ordinateur jamais montrées pendant la seconde (`Second::lost_frames`) : « Images
    /// perdues » des statistiques en PyroWave, en part des images (avec `fps`).
    pub lost_frames: u32,
    /// PyroWave (docs/pyrowave.md) : la définition ramenée (`Second::lowered`), déjà dite par le cœur
    /// (`Lowered::text` : « Définition ramenée à 1920 × 1080 pour tenir dans 300 Mbit/s. ») ; ligne des
    /// Statistiques. Un texte : l'interface se compile sans le cœur (captures).
    pub lowered: Option<String>,
    /// Le débit des 30 dernières secondes, en Mbit/s, et le débit visé de chacune (`Second::target`, `None` : pas
    /// de débit visé cette seconde) : la courbe « Débit » et son trait (docs/link-ui.md, « Statistiques »).
    pub bitrate_history: Vec<(f64, Option<f64>)>,
    /// La ligne « Débit visé » sous « Débit » : son libellé et son texte, déjà dits par le cœur
    /// (`TargetBitrate::label`, `text` : « 42 / 60 Mbit/s · baissé, réseau saturé »). `None` : pas de ligne.
    pub target: Option<(String, String)>,
    /// Le même, en Mbit/s : demandé, celui du profil ou du réglage, et s'il a baissé parce que le réseau sature.
    pub aim: Option<(u32, u32, bool)>,
    /// Images clés demandées depuis le début de la session.
    pub session_keys: u64,
}

impl Stats {
    /// Les pertes d'une seconde (images, paquets, images clés) ajoutées aux 30 dernières.
    pub fn push_losses(history: &mut Vec<(u32, u32, u32)>, second: (u32, u32, u32)) {
        history.push(second);
        if history.len() > 30 {
            history.remove(0);
        }
    }

    /// La seconde `mbps` (et son débit visé) ajoutée à la courbe du débit, 30 secondes au plus.
    pub fn push_bitrate(history: &mut Vec<(f64, Option<f64>)>, mbps: f64, target: Option<f64>) {
        history.push((mbps, target));
        if history.len() > 30 {
            history.remove(0);
        }
    }

    /// Les six étapes : celles de l'ordinateur (`Second::chain`) quand il les envoie ; sinon, l'appareil garde
    /// ses propres temps de décodage et d'affichage (`local`, médianes de la seconde, comme sur Mac).
    pub fn stages(chain: Option<[f64; 6]>, local: Option<(f64, f64)>) -> [Option<f64>; 6] {
        match (chain, local) {
            (Some(c), _) => c.map(Some),
            (None, Some((decode, display))) => [None, None, None, None, Some(decode), Some(display)],
            (None, None) => [None; 6],
        }
    }

    /// Médianes des temps de décodage et d'affichage mesurés par l'appareil pendant la seconde (`None` sans
    /// image montrée).
    pub fn local_medians(samples: &[(f64, f64)]) -> Option<(f64, f64)> {
        let median = |mut v: Vec<f64>| {
            v.sort_by(f64::total_cmp);
            let n = v.len();
            if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 }
        };
        if samples.is_empty() {
            return None;
        }
        Some((median(samples.iter().map(|s| s.0).collect()), median(samples.iter().map(|s| s.1).collect())))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuItem {
    Resume,
    Profile(Profile),
    /// « HDR », cochable, près du profil (écran HDR ; hôte et emprunt).
    Hdr,
    Sound,
    /// « Micro » (seulement avec un micro sur l'appareil) : l'allume ou le coupe ; sous-titre « Envoyé », « Coupé »,
    /// « Envoi… » ; estompé, il dit la raison en capsule.
    Mic,
    PadMouse,
    /// « Stylet » (docs/link-ui.md, « Stylet : Pression / Souris ») : bascule ; sous-titre « Pression » ou « Souris ».
    /// Seulement quand la ligne de la barre se montre (`SessionUi::pen_shown`).
    Pen,
    Keyboard,
    Keys,
    /// « Raccourcis » (docs/link-ui.md, « Raccourcis ») : la liste, par-dessus le menu ; B y revient.
    Shortcuts,
    Stats,
    Light,
    Gamepads,
    /// KyberNow Share : « Partager » (hôte).
    Share,
    /// KyberNow Share, invité : « Qualité de l'image » (la tuile montre la qualité reçue ; ouvre les cinq choix).
    Quality,
    /// Regarder, avec plusieurs écrans : « Écran » (la tuile montre l'écran regardé ; ouvre la liste).
    Screen,
    /// Par le relais : la tuile « Par le relais » (le chemin ; rien à choisir).
    Route,
    /// PyroWave en Wi-Fi ou hors de chez soi : la tuile (la puce de la barre) qui fait « Passer en HEVC ».
    PyroWaveHevc,
    /// Prêt de l'ordinateur, hôte : « Prêter l'ordinateur… ».
    Lend,
    /// Prêt de l'ordinateur, session d'emprunt : « Rendre l'ordinateur » (après sa confirmation).
    GiveBack,
    /// Enregistrement de la session : « Enregistrer » / « Arrêter l'enregistrement » (hôte) ; inactive pour un invité.
    Record,
    /// Partie sur une console PlayStation : « Réglages de {nom} », « Mettre la console en veille ».
    PsSettings,
    PsRest,
    Disconnect,
}

/// Les choix du menu de la souris de la barre, comme le réglage « Souris » : la valeur gardée, le nom.
pub const MOUSE_MODES: [(&str, (&str, &str)); 3] = [("auto", ("Auto", "Auto")), ("desktop", ("Souris du bureau", "Desktop mouse")), ("game", ("Souris des jeux", "Game mouse"))];

/// L'infobulle de la souris de la barre (docs/link-ui.md).
pub fn mouse_tooltip() -> String {
    let k = shortcut_text('M');
    if english() {
        format!("Mouse: Auto switches to the game mouse when a game is full screen on the computer ({k} switches)")
    } else {
        format!("Souris : Auto passe en souris des jeux quand un jeu est en plein écran sur l'ordinateur ({k} bascule)")
    }
}

/// Une entrée du menu « Touches » : son nom, son indication (en petit dessous, ou après « : » dans un menu sans
/// seconde ligne ; vide : aucune), en français et en anglais, et les touches envoyées (scancodes de Windows, comme
/// sur Android).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub name: (&'static str, &'static str),
    pub hint: (&'static str, &'static str),
    pub keys: &'static [u16],
}

impl Shortcut {
    pub fn name(&self) -> &'static str {
        tr(self.name.0, self.name.1)
    }

    pub fn hint(&self) -> &'static str {
        tr(self.hint.0, self.hint.1)
    }

    /// Sur une ligne : « Alt + Tab : changer d'app ».
    pub fn inline(&self) -> String {
        match self.hint() {
            "" => self.name().to_string(),
            h => format!("{}{} {h}", self.name(), tr(" :", ":")),
        }
    }
}

const fn key(name: (&'static str, &'static str), hint: (&'static str, &'static str), keys: &'static [u16]) -> Shortcut {
    Shortcut { name, hint, keys }
}

/// Le menu « Touches » (docs/link-ui.md, barre de session) : dix entrées, dans cet ordre, les quatre premières
/// celles de toutes les apps. La police de l'app n'a pas le signe ⊞ : « Windows » à sa place.
pub const SHORTCUTS: [Shortcut; 10] = [
    key(("Ctrl + Alt + Suppr", "Ctrl + Alt + Del"), ("verrouiller, changer", "lock, switch user"), &[0x1D, 0x38, 0xE053]),
    key(("Touche Windows seule", "Windows key alone"), ("menu Démarrer", "Start menu"), &[0xE05B]),
    key(("Alt + Tab", "Alt + Tab"), ("changer d'app", "switch apps"), &[0x38, 0x0F]),
    key(("Impr. écran", "Print Screen"), ("capture", "screenshot"), &[0xE037]),
    key(("Windows + D", "Windows + D"), ("bureau", "desktop"), &[0xE05B, 0x20]),
    key(("Windows + L", "Windows + L"), ("verrouiller", "lock"), &[0xE05B, 0x26]),
    key(("Alt + F4", "Alt + F4"), ("fermer la fenêtre", "close the window"), &[0x38, 0x3E]),
    key(("Échap", "Esc"), ("", ""), &[0x01]),
    key(("Gestionnaire des tâches", "Task Manager"), ("Ctrl + Maj + Échap", "Ctrl + Shift + Esc"), &[0x1D, 0x2A, 0x01]),
    key(("F11", "F11"), ("plein écran", "full screen"), &[0x57]),
];

/// Le même menu face à une Station Mac (docs/link-ui.md, « Face à une Station Mac ») : la touche ⊞ y est ⌘.
/// Ces touches partent telles quelles, sans l'échange de « Ctrl agit comme ⌘ ».
pub const MAC_SHORTCUTS: [Shortcut; 5] = [
    key(("⌘ ⇥", "⌘ ⇥"), ("changer d'app", "switch app"), &[0xE05B, 0x0F]),
    key(("⌘ Espace", "⌘ Space"), ("Spotlight", "Spotlight"), &[0xE05B, 0x39]),
    key(("⌃ ⌘ Q", "⌃ ⌘ Q"), ("verrouiller", "lock"), &[0x1D, 0xE05B, 0x10]),
    key(("⇧ ⌘ 5", "⇧ ⌘ 5"), ("capture", "screenshot"), &[0x2A, 0xE05B, 0x06]),
    key(("⌥ ⌘ Échap", "⌥ ⌘ Esc"), ("forcer à quitter", "force quit"), &[0x38, 0xE05B, 0x01]),
];

/// Les raccourcis du menu Touches : ceux d'un PC, ou ceux du Mac face à une Station Mac.
pub fn shortcuts(mac: bool) -> &'static [Shortcut] {
    if mac { &MAC_SHORTCUTS } else { &SHORTCUTS }
}

/// Profil Auto : le test demandé pendant une session (« Refaire le test », Auto sans test) attend sa fin, l'avis le dit
/// (docs/link-ui.md, « Profil Auto et débit adaptatif »).
pub fn autotest_later_notice() -> &'static str {
    tr("Le test se fera à la fin de la session.", "The test will run when the session ends.")
}

/// L'avis bref des manettes indisponibles (docs/link-ui.md), montré avec l'icône de manette.
pub fn pads_unavailable_notice() -> &'static str {
    tr("Manettes indisponibles sur cet ordinateur.", "Controllers unavailable on this computer.")
}

/// La Station est un Mac (« Face à une Station Mac ») : la règle de toutes les apps (`rules::station`).
pub use kybernow_rules::station::station_is_mac;

/// Menu déroulant de la barre de session (bureau).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarMenu {
    Profile,
    Keys,
    /// Les autres ordinateurs (plusieurs ordinateurs à la fois, docs/plusieurs-ordinateurs.md).
    Computers,
    /// KyberNow Share : le panneau de l'hôte (code, QR code, invités).
    Share,
    /// KyberNow Share, invité : « Qualité de l'image » (les cinq choix).
    Quality,
    /// Regarder, avec plusieurs écrans : « Écran » (un écran par ligne).
    Screen,
    /// Prêt de l'ordinateur : le panneau « Prêter l'ordinateur… » (durée, compte Steam, code, demandes).
    Lend,
    /// La caméra de l'appareil : l'allumer ou l'éteindre, puis les webcams (docs/webcam.md).
    Camera,
    /// La souris : « Auto », « Souris du bureau », « Souris des jeux », le réglage de l'ordinateur coché.
    Mouse,
    /// « Plus » (barre étroite) : les commandes qui ne tiennent plus dans la barre.
    More,
}

/// L'état de la caméra de l'appareil dans une session (docs/link-ui.md, « Caméra de l'appareil »).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraState {
    Off,
    /// « Caméra… » : la webcam s'ouvre, l'ordinateur n'a pas encore répondu.
    Starting,
    /// Le voyant : l'ordinateur la reçoit.
    Sending,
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
    /// « Laisser les invités parler » (docs/micro.md) : leur micro arrive sur l'ordinateur ; `None` : Station d'avant
    /// le micro, pas d'interrupteur.
    pub guests_speak: Option<bool>,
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

    /// « 2 invités », à partir d'un invité accepté (jamais « 0 invité ») : la pastille de la barre. Une demande n'y compte pas.
    pub fn guests_pill(&self) -> Option<String> {
        Some(self.accepted().len()).filter(|n| *n > 0).map(guests_label)
    }

    /// « 1 demande », « 2 demandes », seulement quand il y en a : la pastille des demandes en attente.
    pub fn requests_pill(&self) -> Option<String> {
        Some(self.requests().len()).filter(|n| *n > 0).map(requests_label)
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
                "Sur le même réseau ou ailleurs : « Rejoindre avec un code » dans KyberNow Link, ou ce lien dans un navigateur. Hors de chez vous, vous acceptez chaque invité.",
                "On the same network or elsewhere: “Join with a code” in KyberNow Link, or this link in a browser. Away from home, you accept each guest.",
            )
        } else {
            tr(
                "Sur le même réseau : « Rejoindre avec un code » dans KyberNow Link, ou ce lien dans un navigateur.",
                "On the same network: “Join with a code” in KyberNow Link, or this link in a browser.",
            )
        }
    }

    /// Le lien du relais se prépare et l'app l'attend encore (`RELAY_LINK_WAIT` au plus depuis qu'elle a vu ce
    /// code en préparation) : « Copier le lien » est inactif et le QR code attend.
    pub fn relay_preparing(&self) -> bool {
        relay_wait::preparing(self.relay, self.relay_since)
    }

    /// L'attente du lien du relais court encore, ou vient de finir : la fenêtre se redessine jusqu'à un peu après
    /// `RELAY_LINK_WAIT` (le cercle d'attente tourne, puis le lien du réseau et « Pas encore joignable… » s'affichent).
    pub fn relay_wait_redraw(&self) -> bool {
        relay_wait::redraw(self.relay, self.relay_since)
    }

    /// Sous l'aide du même réseau, pendant que le lien du relais se prépare (avec le cercle d'attente).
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
    /// « Laisser les invités parler » allumé ou coupé : tout de suite pour les invités déjà là.
    Speak(bool),
}

// MARK: - Prêt de l'ordinateur (docs/pret.md ; textes : docs/link-ui.md, « Prêt de l'ordinateur »)

fn nothing_answers() -> String {
    kybernow_ui::textes::tx("link.start.address.nothingAnswersAtThisAddress").into()
}

/// « Retirer l'ordinateur de {hôte} de cet appareil ? » (élidé : « d'Hugo »), “Remove {host}'s computer from this device?” :
/// la confirmation de « Retirer cet ordinateur ».
pub fn remove_borrowed_question(host: &str) -> String {
    if crate::i18n::english() { format!("Remove {host}'s computer from this device?") } else { format!("Retirer l'ordinateur {} de cet appareil ?", crate::i18n::de(host)) }
}




// MARK: - Enregistrement de la session (docs/enregistrement.md ; textes : docs/link-ui.md, « Enregistrement de la session »)

/// Un raccourci de l'app (Ctrl+Alt+Maj + lettre, docs/link-ui.md), tel qu'il s'écrit dans les infobulles.
pub fn shortcut_text(letter: char) -> String {
    format!("{}{letter}", tr("Ctrl+Alt+Maj+", "Ctrl+Alt+Shift+"))
}

/// Le raccourci de l'enregistrement, tel qu'il s'écrit dans les infobulles.
pub fn recording_shortcut() -> String {
    shortcut_text('R')
}

/// Les textes de l'enregistrement, donnés par le cœur (`RecordingState::ui_json`) dans la langue de l'app :
/// `{time}` reste à remplir (`pill`, chaque seconde) ; les infobulles ont déjà leur raccourci.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct RecordingTexts {
    pub record: String,
    pub pill: String,
    pub record_tooltip: String,
    pub stop_tooltip: String,
    pub stop: String,
    pub on_computer: String,
    pub guest_pill: String,
    pub guest_tooltip: String,
    pub disabled: String,
}

/// L'enregistrement de la session, tel que le dit le cœur (`Platform::on_recording`, ou la réponse de
/// `Console::recording`) : miroir de `kybernow_core::recording::RecordingState` (l'interface seule n'a pas le cœur).
/// Absent (`SessionUi::recording` nul) : la Station n'enregistre pas, ni bouton, ni pastille, ni tuile.
#[derive(Clone, Debug)]
pub struct RecordingUi {
    /// Permis dans Admin (sinon le bouton est estompé, avec la raison).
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

    /// Le bouton de l'hôte : « Enregistrer », ou la pastille « Enregistrement · 02:14 » ; un invité : « Enregistrement ».
    pub fn label(&self) -> String {
        if self.guest {
            self.texts.guest_pill.clone()
        } else if self.active {
            self.texts.pill.replace("{time}", &self.clock())
        } else {
            self.texts.record.clone()
        }
    }

    /// L'infobulle : arrêter, lancer, la raison quand c'est coupé dans Admin ; un invité : « {nom} enregistre la session. »
    pub fn tooltip(&self) -> &str {
        if self.guest {
            &self.texts.guest_tooltip
        } else if self.active {
            &self.texts.stop_tooltip
        } else if !self.allowed {
            &self.texts.disabled
        } else {
            &self.texts.record_tooltip
        }
    }

    /// Menus à tuiles : (titre, sous-titre) ; un invité : « Enregistrement », « {nom} enregistre la session. ».
    pub fn tile(&self) -> (String, String) {
        if self.guest {
            (self.texts.guest_pill.clone(), self.texts.guest_tooltip.clone())
        } else if self.active {
            (self.texts.stop.clone(), self.clock())
        } else {
            (self.texts.record.clone(), self.texts.on_computer.clone())
        }
    }

    /// Coupé dans Admin (et rien en cours) : estompé ; à la souris inactif, ailleurs la raison en avis.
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
    /// Ouvert par un lien d'invitation : sa Station (pas de choix parmi celles du réseau), l'identifiant donné, le
    /// prénom de l'hôte pour le titre.
    pub invite: Option<InviteUi>,
    /// L'adresse tapée, d'un ordinateur que le réseau n'annonce pas.
    pub address: String,
    /// La Station à qui le compte ira, une fois son empreinte connue.
    pub to: Option<FriendTo>,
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

impl Default for FriendForm {
    fn default() -> Self {
        Self { station: 0, login: String::new(), password: String::new(), remember: true, field: FriendField::Login, shift: false, busy: false, message: None, editing: None, invite: None, address: String::new(), to: None }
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
    /// Majuscule du pavé des lettres (manette), pour la touche suivante.
    pub shift: bool,
    /// « Afficher » : le mot de passe en clair ; masqué (des points) sinon.
    pub reveal: bool,
    /// « Ajout de {ordinateur}… » : le mot de passe est parti (15 s au plus).
    pub busy: bool,
    /// Le refus, sous le champ (`InviteError::text` du cœur).
    pub message: Option<String>,
    /// Numéro de l'essai : une réponse d'un essai abandonné (« Annuler », retour) ne change pas l'écran.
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

/// Un lien `kybernow://` ouvert avec l'app (passé à son lancement, ou transmis à l'app déjà ouverte).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkUi {
    /// Un lien d'invitation : l'ajout « Avec un compte d'ami », identifiant rempli.
    Invite(InviteUi),
    /// Un lien de partage : « Rejoindre un partage », code rempli.
    Join(JoinLinkUi),
    /// Un lien d'invitation illisible : « Ce lien d'invitation est illisible. »
    BadInvite,
    /// Le lien ou le QR code d'Admin : il remplit l'adresse, et rien d'autre.
    Admin { address: String, port: u16, fingerprint: Option<String> },
    /// Comptes KyberNow : le retour de la page du relais (`kybernow://compte?code=…&etat=…`), à échanger contre la
    /// session d'appareil (bureau).
    Account(String),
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
    /// La « Qualité de l'image » choisie (celle de « Rejoindre », puis celle de la barre).
    pub quality: ShareQuality,
    /// La qualité reçue (« 1080p · 60 Hz »), telle que `Platform::on_share_image` la donne ; `None` tant que
    /// Kyber n'en sait pas la taille : la barre ne la montre alors pas.
    pub image: Option<String>,
    /// Regarder (droit « Regarder » d'un compte) : l'invité est entré par la carte de l'ordinateur, sans code.
    pub watch: Option<WatchUi>,
}

/// Regarder (docs/comptes.md, « Regarder… » ; textes : docs/link-ui.md, lignes « Regarder… » de « Comptes
/// KyberNow ») : qui regarde est un invité spectateur du partage de l'ordinateur ; sa barre est celle d'un invité, avec
/// « Arrêter de regarder » et, avec plusieurs écrans, « Écran ».
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct WatchUi {
    /// L'ordinateur de l'accueil regardé (`Host::id`) : « Regarder » sur sa carte ramène à cette session.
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

impl GuestUi {
    /// Ce que montrent la puce de la barre et la tuile du menu : la qualité reçue quand on la connaît, sinon le
    /// choix (« Auto »).
    pub fn shown(&self) -> &str {
        self.image.as_deref().unwrap_or(self.quality.label())
    }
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
    /// Toujours avec `busy`.
    pub lending: bool,
    /// « Revenir » a refait l'emprunt : son code, refusé, veut dire que le prêt a fini.
    pub returning: bool,
    /// Prêt de l'ordinateur : l'emprunt attend l'accord de l'hôte, dont c'est le prénom (« En attente de {hôte}… »,
    /// avec `waiting`).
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

/// Identifiant d'une session de l'app : il croît à chaque session ouverte et ne se réutilise
/// pas (un événement qui arrive après la fin d'une session ne vise jamais la suivante).
pub type SessionId = u32;

/// Les valeurs de « Mode immersif », dans l'ordre du réglage.
pub const IMMERSIVE: [&str; 3] = ["fullscreen", "always", "never"];

/// Les valeurs du « Menu de session », dans l'ordre du réglage (`account::settings::MENU` du cœur, recopié :
/// l'interface se compile sans lui) : la barre en haut, le bouton flottant.
pub const MENU: [&str; 2] = ["bar", "button"];

/// Le bouton flottant (docs/link-ui.md, « Bouton flottant ») : son diamètre et sa place de départ (16 points des bords
/// haut et gauche), en points.
pub const FLOAT_BUTTON: f32 = 36.0;
pub const FLOAT_BUTTON_MARGIN: f32 = 16.0;

/// Le bouton flottant dont le coin haut gauche est en `x, y`, ramené dans une image de `w` × `h` points.
pub fn float_button_clamped(x: f32, y: f32, w: f32, h: f32) -> Rect {
    let x = x.min(w - FLOAT_BUTTON).max(0.0);
    let y = y.min(h - FLOAT_BUTTON).max(0.0);
    Rect::new(x, y, FLOAT_BUTTON, FLOAT_BUTTON)
}

/// Ordinateurs en session en même temps, au plus (docs/plusieurs-ordinateurs.md).
pub const MAX_SESSIONS: usize = 4;

/// L'interface d'une session. L'app en tient une liste (`App::sessions`, dans l'ordre
/// d'ouverture) et une session active (`App::session()`), celle de la fenêtre au premier plan.
#[derive(Clone, Debug)]
pub struct SessionUi {
    pub id: SessionId,
    pub host: String,
    pub name: String,
    pub profile: Profile,
    pub phase: Phase,
    /// Menu de session (manette, tuiles).
    pub menu: bool,
    /// L'agrandissement s'est coupé tout seul ; la personne vient de le rallumer (`device::follow_upscale`).
    pub upscale_cut: bool,
    pub upscale_again: bool,
    pub keys: bool,
    pub stats: Option<Stats>,
    pub show_stats: bool,
    /// L'étape du trajet d'une image sous le pointeur : son aide, à côté des statistiques (bureau, Deck).
    pub stats_help: Option<usize>,
    pub pad_mouse: bool,
    pub muted: bool,
    pub light: bool,
    /// Souris des jeux (relative) en ce moment.
    pub relative: bool,
    /// Barre de session (bureau) montrée, et son menu ouvert.
    pub bar: bool,
    pub bar_menu: Option<BarMenu>,
    /// La barre ouverte par le bouton flottant : le bouton (points de la fenêtre principale de la session), à côté
    /// duquel elle s'ouvre en colonne (docs/link-ui.md, « Bouton flottant », « Clic ») ; `None` : la barre est en haut.
    pub bar_anchor: Option<Rect>,
    /// La colonne du bouton flottant défile (plus haute que l'image) : la première commande montrée, en lignes.
    pub bar_scroll: usize,
    /// Capsule passagère (manette branchée, mode changé…).
    pub notice: Option<(String, Instant)>,
    pub started: Instant,
    /// Déconnexion demandée : l'accueil revient en fondu sous « Déconnexion… ».
    pub ending_since: Option<Instant>,
    /// La première image : l'image seule à partir d'elle ; sans elle, une
    /// fin sur erreur est un échec de la connexion.
    pub opened_at: Option<Instant>,
    /// La première image, réduite : la plongée s'ouvre dessus quand l'ordinateur n'en a pas encore laissé.
    pub first_picture: Option<std::sync::Arc<tiny_skia::Pixmap>>,
    /// La taille des images de l'écran principal : la plongée finit là où la vidéo se pose.
    pub picture_size: Option<(u32, u32)>,
    /// Écrans pris par la session (multi-écrans), tels que le cœur les a
    /// annoncés : 1 tant qu'il ne l'a pas fait. Le même compte partout : les
    /// statistiques de la barre, la dernière session (docs/link-ui.md,
    /// « Statistiques »), comme `screenCount` sur Mac ; les écrans que
    /// l'ordinateur n'a pas pu créer n'y sont pas.
    pub screens: usize,
    /// Écrans attendus : ceux du plan du cœur au départ, au changement de
    /// profil ou d'écrans de l'appareil, puis ceux que le cœur annonce (pris et
    /// non créés : une fenêtre chacun). « Préparation des écrans » en dépend.
    pub expected_screens: usize,
    /// « Garder le son » (bouton du haut-parleur de la barre) : la session reste audible
    /// même quand elle n'est pas active. Éteint par défaut, pour la session en cours.
    pub keep_sound: bool,
    /// Caméra de l'appareil (docs/webcam.md) : l'ordinateur la propose pour cette image ; son état (éteinte,
    /// allumage en cours, envoyée : le voyant, en pause) ; les webcams de l'appareil (chemin, nom) et celle choisie.
    pub camera_offered: bool,
    pub camera: CameraState,
    pub cameras: Vec<(String, String)>,
    pub camera_current: Option<String>,
    /// La ligne « Caméra » des statistiques (« 1280 × 720 · 30 i/s · H.264 · 1,4 Mbit/s »).
    pub camera_line: Option<String>,
    /// La fenêtre de la session est en plein écran (« Plein écran » de la barre).
    pub fullscreen: bool,
    /// KyberNow Share, session d'hôte : le partage ouvert (`None` : pas de partage), le panneau montré
    /// (à la manette ; au bureau, c'est le menu `BarMenu::Share` de la barre), une demande à Admin en cours,
    /// l'adresse du client web copiée (réussie ou non : le panneau le dit un instant), et ce qu'Admin a refusé.
    pub share: Option<ShareView>,
    pub share_panel: bool,
    /// Regarder, à la manette : le panneau « Écran » (la liste des écrans), ouvert par sa tuile du menu.
    pub watch_panel: bool,
    pub share_busy: bool,
    pub share_copied: Option<(Instant, bool)>,
    pub share_error: Option<String>,
    /// « Partager » choisi avant la première réponse d'Admin (`Info::share` pas encore connue) : le panneau
    /// attend cette réponse, puis ouvre le partage ou dit pourquoi il ne peut pas (`App::share_known`).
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
    /// `None` : rien à en montrer.
    pub direct: Option<(String, bool)>,
    /// Prêt de l'ordinateur, session d'hôte : la vue du prêt (`Platform::on_lend`, et les réponses d'Admin : code,
    /// demandes), le panneau « Prêter l'ordinateur… » montré (à la manette ; au bureau, le menu `BarMenu::Lend`), une
    /// demande à Admin en cours, ce qu'Admin a refusé, la durée (indice dans `LEND_DURATIONS`) et le compte Steam
    /// choisis, et le lien copié.
    pub lend: Option<LendHostView>,
    pub lend_panel: bool,
    pub lend_busy: bool,
    pub lend_error: Option<String>,
    /// L'hôte vient d'accepter : la session se ferme pour l'ami.
    pub lend_accepted: bool,
    pub lend_duration: usize,
    pub lend_steam: LendSteam,
    pub lend_copied: Option<(Instant, bool)>,
    /// Prêt de l'ordinateur, session d'emprunt : l'ordinateur d'un ami (« Prêté par {hôte} »).
    pub borrow: Option<BorrowSessionUi>,
    /// Cet appareil est un écran de l'ordinateur (docs/ecran-en-plus.md) : à sa droite.
    pub near: Option<bool>,
    /// Une partie sur une console PlayStation (`crate::ps`) : la même session, avec ce qui a du sens pour une console.
    pub console: Option<crate::ps::PsSessionUi>,
    /// « Manettes indisponibles sur cet ordinateur. » a été dit dans cette session (une fois par session).
    pub pads_unavailable_said: bool,
    /// « HDR » dans la barre et le menu (`None` : pas de HDR proposé, écran SDR ou invité) : la puce de l'ordinateur.
    pub hdr: Option<HdrUi>,
    /// PyroWave (docs/link-ui.md, « PyroWave ») : cet appareil joint l'ordinateur par câble (`system::wired_to`, au
    /// début de la session) ; le bandeau du début (montré depuis, et déjà montré une fois) ; « Passer en HEVC »
    /// choisi (pour cette session seulement). La définition ramenée est dans `Stats::lowered`.
    pub pw_wired: bool,
    pub pw_banner: Option<Instant>,
    pub pw_banner_seen: bool,
    pub pw_hevc: bool,
    /// Le réseau sature en PyroWave (avis `PyroWaveStrained` du cœur, une fois par session) : le même bandeau, titré
    /// « Le réseau sature », et la tuile « Passer en HEVC », par câble aussi.
    pub pw_strained: bool,
    /// Profil Auto (docs/link-ui.md, « Profil Auto et débit adaptatif ») : le bandeau « Autre réseau que celui du
    /// test », montré depuis (8 s, ou la croix) ; le réseau a été comparé à celui du test (une fois par session).
    pub auto_banner: Option<Instant>,
    pub auto_checked: bool,
    /// L'enregistrement de la session (`Platform::on_recording`) ; `None` : la Station n'enregistre pas (rien à
    /// montrer). `recording_busy` : une demande à Admin en cours (une à la fois).
    pub recording: Option<RecordingUi>,
    pub recording_busy: bool,
    /// « Micro » (docs/micro.md) : `None` sans micro sur l'appareil (ni puce, ni tuile) et pour une partie sur une
    /// console ; sinon le choix retenu pour cet ordinateur et l'état dit par le cœur.
    pub mic: Option<crate::micro::MicView>,
    /// « Stylet : Pression / Souris » de la session (`pressure`, `mouse` : `crate::pen`), le choix retenu pour
    /// l'ordinateur (un invité part en « Pression ») ; le pilote le donne au cœur (`Session::set_pen_mode`) dès
    /// qu'il change.
    pub pen: String,
    /// La ligne « Stylet » du menu « Souris » (et sa tuile) se montre : `PenChoice::shown` du cœur, tenu par le
    /// pilote (un stylet a servi ou l'appareil en a un, et l'ordinateur reçoit le stylet).
    pub pen_shown: bool,
    /// « Raccourcis » (docs/link-ui.md, « Raccourcis ») : la liste ouverte sur l'image (raccourci, barre, tuile ;
    /// ouverte depuis la tuile, le menu reste dessous et B y revient) ; l'avis bref de la première image (une fois par
    /// session, jamais après une reconnexion ni un changement d'écrans) et depuis quand il se voit.
    pub shortcuts: bool,
    pub shortcuts_reminded: bool,
    pub reminder: Option<(kybernow_ui::shortcuts::Reminder, Instant)>,
    /// Une des trois premières sessions avec cet ordinateur : l'avis dit où est le menu.
    pub first_steps: bool,
    /// La Station a redémarré pendant cette connexion : si l'image n'arrive toujours pas, l'échec le dit.
    pub restarted: bool,
    /// Les commandes de la 0.90 (`crystal_session`) tiennent cette session ; quelque chose d'ouvert prend les touches et le
    /// pointeur ; ce que l'app leur demande (un raccourci, la combinaison de la manette).
    pub crystal: bool,
    pub held: bool,
    pub asks: Vec<Ask>,
    /// Session inactive (docs/sessions-inactives.md) : l'avis en cours, et pourquoi la session s'est fermée.
    pub idle: Option<IdleUi>,
    /// « Comme la fenêtre » (docs/ecran-fenetre.md) : cette session peut suivre sa fenêtre (la première, au bureau, sur un
    /// ordinateur à soi) ; elle la suit ; ce que le cœur propose, demande ou annonce.
    pub can_follow: bool,
    pub follows: bool,
    pub follow: Option<crate::window_follow::Shown>,
    pub idle_end: Option<IdleEndUi>,
    /// La session d'un autre appareil vient ici (docs/envoyer.md) : elle est encore à lui, puis n'est pas venue.
    pub passing: bool,
    pub not_passed: bool,
    /// Elle est partie chez cet appareil.
    pub gone_to: Option<String>,
    /// On l'a quittée ici : sa fin est voulue.
    pub quit: bool,
    /// Un autre appareil a pris la main, ou Admin y a mis fin.
    pub elsewhere: bool,
    /// Finie d'ailleurs : prêté, peut-être. Sa page attend la réponse de la Station, au plus tard à cette heure.
    pub lend_wait: Option<Instant>,
    /// Sur l'ordinateur de quelqu'un d'autre, ce qui se choisit vaut pour cette session seulement.
    pub own: Own,
    /// Les vibrations sont coupées pour cette session.
    pub no_rumble: bool,
    /// « Manette vue par les jeux » (`kybernow_ui::pad_view`), donné au cœur à chaque changement ; et ce qu'il répond.
    pub pads_seen: &'static str,
    pub pads_report: serde_json::Value,
}

/// Ce que l'app demande aux commandes de la session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Ouvrir ou fermer le menu.
    Menu,
    /// Ctrl + Alt + Maj et cette touche.
    Key(char),
}

/// « Vous êtes toujours là ? » (`IdleNotice` du cœur), déjà écrit pour cette personne.
#[derive(Clone, Debug, PartialEq)]
pub struct IdleUi {
    pub id: u64,
    pub title: String,
    /// Le titre quand la session n'est pas celle que l'on regarde.
    pub away: String,
    pub text: String,
    pub stay: String,
    /// « Il reste {time} ».
    pub left: String,
    /// Secondes avant la fin, comptées depuis `at` ; `None` : elle attend l'enregistrement. `of` : au départ de l'avis.
    pub ends_in: Option<u64>,
    pub of: u64,
    pub visible: bool,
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

/// Les choix d'un invité ou d'un ami : l'app ne garde rien de cet ordinateur.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Own {
    pub mouse: Option<String>,
    pub immersive: Option<String>,
    pub menu: Option<String>,
    pub button: Option<[f32; 2]>,
}

impl SessionUi {
    /// Le bandeau « Autre réseau que celui du test » se voit (le bandeau PyroWave passe devant).
    pub fn auto_banner_visible(&self) -> bool {
        !self.pw_banner_visible() && self.auto_banner.is_some_and(|t| t.elapsed() < Duration::from_secs(crate::autotest::BANNER_SECONDS))
    }

    /// L'image est en PyroWave (le décodeur le dit) et risque de saccader : Wi-Fi ou relais. La puce ambre de la
    /// barre, le bandeau et la tuile « Passer en HEVC » en dépendent. Jamais pour un invité (il prend l'image de l'hôte).
    pub fn pyrowave_risk(&self) -> Option<crate::pyrowave::Risk> {
        let pw = self.stats.as_ref().is_some_and(|s| s.decoder == "PyroWave");
        if !pw || self.pw_hevc || self.guest.is_some() {
            return None;
        }
        crate::pyrowave::Risk::of(self.via_relay(), self.pw_wired)
    }

    /// Le bandeau du début de session : une fois, dès la première seconde en PyroWave à risque ; 8 s, ou la croix.
    pub fn pyrowave_seen(&mut self) {
        if !self.pw_banner_seen && self.pyrowave_risk().is_some() {
            self.pw_banner_seen = true;
            self.pw_banner = Some(Instant::now());
        }
    }

    /// Le cœur dit que le réseau sature en PyroWave (`Notice::PyroWaveStrained`) : le bandeau revient, titré
    /// « Le réseau sature », 8 s ou la croix. Rien après « Passer en HEVC » ni pour un invité.
    pub fn pyrowave_strained(&mut self) {
        if self.pw_hevc || self.guest.is_some() {
            return;
        }
        self.pw_strained = true;
        self.pw_banner_seen = true;
        self.pw_banner = Some(Instant::now());
    }

    /// Le titre du bandeau PyroWave : « Le réseau sature » après l'avis du cœur, sinon la puce (Wi-Fi, relais).
    /// `None` : pas de bandeau ni de tuile (pas en PyroWave, « Passer en HEVC » déjà choisi, invité, câble sans souci).
    pub fn pw_banner_title(&self) -> Option<&'static str> {
        if self.pw_strained && self.pyrowave_on() {
            return Some(crate::pyrowave::strained_title());
        }
        self.pyrowave_risk().map(|r| r.chip())
    }

    /// La tuile du menu qui fait « Passer en HEVC » : la puce de la barre (Wi-Fi, relais), sinon « Le réseau sature ».
    pub fn pw_tile_title(&self) -> Option<&'static str> {
        self.pyrowave_risk().map(|r| r.chip()).or_else(|| self.pw_banner_title())
    }

    /// L'image est en PyroWave pour l'hôte, sans « Passer en HEVC ».
    fn pyrowave_on(&self) -> bool {
        self.stats.as_ref().is_some_and(|s| s.decoder == "PyroWave") && !self.pw_hevc && self.guest.is_none()
    }

    pub fn pw_banner_visible(&self) -> bool {
        self.pw_banner_title().is_some() && self.pw_banner.is_some_and(|t| t.elapsed() < Duration::from_secs(crate::pyrowave::BANNER_SECONDS))
    }

    /// Une session qui démarre : la connexion commence.
    pub fn new(id: SessionId, host: &str, name: &str, profile: Profile, light: bool, relative: bool, expected_screens: usize) -> Self {
        Self {
            id,
            host: host.into(),
            name: name.into(),
            profile,
            phase: Phase::Preparing,
            menu: false,
            upscale_cut: false,
            upscale_again: false,
            keys: false,
            stats: None,
            show_stats: false,
            stats_help: None,
            pad_mouse: false,
            muted: false,
            light,
            relative,
            bar: false,
            bar_menu: None,
            bar_anchor: None,
            bar_scroll: 0,
            notice: None,
            started: Instant::now(),
            ending_since: None,
            opened_at: None,
            first_picture: None,
            picture_size: None,
            screens: 1,
            expected_screens,
            keep_sound: false,
            camera_offered: false,
            camera: CameraState::Off,
            cameras: Vec::new(),
            camera_current: None,
            camera_line: None,
            fullscreen: false,
            share: None,
            share_panel: false,
            watch_panel: false,
            share_busy: false,
            share_copied: None,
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
            lend_copied: None,
            borrow: None,
            near: None,
            console: None,
            pads_unavailable_said: false,
            hdr: None,
            pw_wired: true,
            pw_banner: None,
            pw_banner_seen: false,
            pw_hevc: false,
            pw_strained: false,
            auto_banner: None,
            auto_checked: false,
            recording: None,
            recording_busy: false,
            mic: None,
            pen: crate::pen::PRESSURE.into(),
            pen_shown: false,
            shortcuts: false,
            shortcuts_reminded: false,
            reminder: None,
            first_steps: false,
            restarted: false,
            crystal: false,
            held: false,
            asks: Vec::new(),
            idle: None,
            can_follow: false,
            follows: false,
            follow: None,
            idle_end: None,
            quit: false,
            elsewhere: false,
            passing: false,
            not_passed: false,
            gone_to: None,
            lend_wait: None,
            own: Own::default(),
            no_rumble: false,
            pads_seen: kybernow_ui::pad_view::AUTO,
            pads_report: serde_json::Value::Null,
        }
    }

    /// Une session d'emprunt, sur l'ordinateur d'un ami (« Ordinateur de {hôte} ») : jamais dans la liste des
    /// ordinateurs (`key` : l'ordinateur emprunté, ou une clé propre à la session pour un code).
    pub fn borrower(id: SessionId, key: &str, b: BorrowSessionUi) -> Self {
        let mut s = Self::new(id, key, &crate::model::borrowed_title(&b.host), Profile::Jeu, false, false, 1);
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
        !ended && if self.quit { !ending } else { ending && self.opened_at.is_some() && !self.visitor() }
    }

    /// Une session sur l'ordinateur de quelqu'un d'autre (invité d'un partage, ou emprunt) : ni profil, ni réglages,
    /// ni « Partager », ni « Prêter l'ordinateur… ».
    pub fn visitor(&self) -> bool {
        self.guest.is_some() || self.borrow.is_some() || self.near.is_some() || self.console.is_some()
    }

    /// Un panneau du prêt est montré par-dessus l'image.
    pub fn lend_overlay(&self) -> bool {
        self.lend_panel || self.bar_menu == Some(BarMenu::Lend)
    }

    /// Par où passe la session : « Direct » tant que le cœur n'a pas dit autre chose.
    pub fn path(&self) -> PathKind {
        self.route.map(|r| r.kind).unwrap_or_default()
    }

    /// La session passe par le relais : la puce « Par le relais » (barre, tuile).
    pub fn via_relay(&self) -> bool {
        self.path().via_relay()
    }

    /// Une session d'invité d'un partage (« Invité sur Atelier ») : arrivé en spectateur, jamais dans la
    /// liste des ordinateurs (`key` : une clé propre à la session, que le magasin ne connaît pas).
    pub fn guest(id: SessionId, key: &str, computer: &str, role: ShareRole) -> Self {
        let mut s = Self::new(id, key, &guest_title(computer), Profile::Jeu, false, false, 1);
        s.guest = Some(GuestUi { computer: computer.into(), role, quality: ShareQuality::Auto, image: None, watch: None });
        s
    }

    /// Une session de qui regarde (« Regarder Atelier ») : un invité spectateur du partage de l'ordinateur, avec ses
    /// écrans (`watch`).
    pub fn watcher(id: SessionId, key: &str, computer: &str, role: ShareRole, watch: WatchUi) -> Self {
        let mut s = Self::guest(id, key, computer, role);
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

    /// « Écran » se montre (barre, menu) : plusieurs écrans, et un partage dont l'écran se change.
    pub fn watch_menu(&self) -> bool {
        self.watch().is_some_and(|w| w.menu)
    }

    /// Ce que dit le bouton rouge d'un invité : « Arrêter de regarder », sinon « Quitter le partage ».
    pub fn leave_label(&self) -> &'static str {
        if self.watch().is_some() { watch_stop_word() } else { tr("Quitter le partage", "Leave") }
    }

    /// Le rôle de l'invité ; `None` pour une session d'hôte.
    pub fn role(&self) -> Option<ShareRole> {
        self.guest.as_ref().map(|g| g.role)
    }

    /// Clavier et souris vont à l'ordinateur : une session d'hôte, ou un joueur à qui ils sont donnés.
    pub fn keyboard_mouse(&self) -> bool {
        self.guest.as_ref().is_none_or(|g| g.role.kbm())
    }

    /// L'interface a la main : un menu, un panneau ou un menu déroulant de la barre est ouvert par-dessus
    /// l'image. Clavier, manette et souris vont alors à l'interface (navigation, Échap), jamais à
    /// l'ordinateur ; la souris des jeux est rendue et le mode immersif rend le clavier au système
    /// (docs/link-ui.md). La seule règle de l'app : `device/mod.rs` ne teste rien d'autre.
    pub fn ui_owns_input(&self) -> bool {
        self.panel_open() || self.bar_menu.is_some()
    }

    /// Le menu de session, le clavier de « Touches » ou un panneau (Partager, Prêter, Écran) : l'image est
    /// couverte. Un menu déroulant de la barre n'en est pas un : la souris garde le chemin de l'image, qui tient
    /// la barre ouverte et referme le menu au clic à côté (rien ne part alors à l'ordinateur).
    pub fn panel_open(&self) -> bool {
        self.held || self.menu || self.keys || self.share_panel || self.lend_panel || self.watch_panel || self.shortcuts
    }

    /// Un panneau du partage est montré par-dessus l'image.
    pub fn share_overlay(&self) -> bool {
        self.share_panel || self.bar_menu == Some(BarMenu::Share)
    }

    /// La session est en cours : pas finie. Une session finie sur une erreur reste dans la liste avec son
    /// message, jusqu'à « Fermer », mais le cœur l'a désinscrite : elle ne compte plus (limite de quatre,
    /// « Garder le son », « Afficher » du menu « Ordinateurs »).
    pub fn running(&self) -> bool {
        !matches!(self.phase, Phase::Ended { .. })
    }

    /// « Statistiques » : la barre (un clic sur les mesures), le menu, Ctrl+Alt+Maj + S.
    /// Ctrl+Alt+Maj+C, « Allumer la caméra » / « Éteindre la caméra » (seulement si l'ordinateur la propose).
    pub fn toggle_camera(&mut self) -> Vec<Action> {
        if !self.camera_offered {
            return Vec::new();
        }
        if self.camera == CameraState::Off {
            self.camera = CameraState::Starting;
            vec![Action::CameraOn(self.id, self.camera_current.clone())]
        } else {
            self.camera = CameraState::Off;
            self.camera_line = None;
            vec![Action::CameraOff(self.id)]
        }
    }

    pub fn toggle_stats(&mut self) {
        self.show_stats = !self.show_stats;
        self.stats_help = None;
    }

    /// La session est à plusieurs écrans (une fenêtre plein écran chacun) : pas de « Plein
    /// écran ». Comme `multiScreen` sur Mac.
    pub fn multi(&self) -> bool {
        self.screens >= 2 || self.expected_screens >= 2
    }
}

/// Étapes de l'ajout d'un ordinateur.
#[derive(Clone, Debug, PartialEq)]
pub enum AddStep {
    /// Les ordinateurs du réseau et les autres façons d'ajouter : rien n'est demandé à personne tant que l'on n'a pas choisi.
    List,
    /// Le lien d'Admin, collé.
    Link,
    /// L'ordinateur vient d'être ajouté (son identifiant).
    Added(String),
    /// Le code à six chiffres, présenté à chaque Station trouvée.
    Code,
    /// Prêt de l'ordinateur : « Avec un compte d'ami » (une Station du réseau, l'identifiant, le mot de passe).
    Friend,
    /// Invitations : « Ajouter {ordinateur} », le mot de passe donné avec le code d'invitation.
    Invitation,
    /// Adresse et port d'Admin, au clavier ou au pavé.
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
    /// L'adresse MAC de l'ordinateur choisi, pour le réveil par le réseau
    /// (Réglages de l'ordinateur › Réseau) : même champ et même pavé, en
    /// hexadécimal.
    Mac,
    /// L'onglet « PlayStation » et ses étapes (comptes, association, envoi entre appareils).
    Ps(crate::ps::PsStep),
}

#[derive(Clone, Debug)]
pub struct AddState {
    pub step: AddStep,
    pub code: String,
    /// Stations à qui le code a été présenté : (nom, adresse).
    pub asked: Vec<(String, String)>,
    /// L'adresse du seul ordinateur à qui montrer le code : celui que l'on a choisi. `None` : à personne.
    pub only: Option<String>,
    /// Ajouté par son adresse : l'adresse, le port et l'empreinte vérifiés, pour lui demander un nouveau code.
    pub verified: Option<(String, u16, String)>,
    /// Le nom de l'ordinateur choisi.
    pub name: String,
    /// La demande n'a pas abouti : refusée, expirée, sans réponse. `message` dit pourquoi.
    pub declined: bool,
    /// Pas refusée : personne n'a répondu à temps.
    pub expired: bool,
    /// L'empreinte n'est pas la même que dans Admin.
    pub differs: bool,
    pub away: crate::away::Away,
    /// Le lien collé.
    pub link: String,
    /// L'empreinte du lien d'Admin qui a rempli l'adresse : l'ordinateur vu d'ici doit la présenter, et se compare quand même.
    pub claimed: Option<(String, u16, String)>,
    pub address: String,
    /// L'adresse MAC en cours de saisie (`AddStep::Mac`).
    pub mac: String,
    pub message: Option<String>,
    pub busy: bool,
    pub started: Instant,
}

/// Une ligne de réglage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    /// Ouvre un titre de l'ordinateur choisi (`crate::titles`).
    Title(u16),
    Profile,
    /// Profil Auto : « Refaire le test » (son aide : « Choisi par le test du {date} ({réseau}). »).
    AutoRetest,
    /// « Débit adaptatif » (carte « Débit »).
    Adaptive,
    /// « Micro » de la rubrique Son (le même interrupteur que celui de la session, retenu pour cet ordinateur).
    Mic,
    /// Réglages de l'app : « Micro » (celui du système ou un micro de l'appareil) et « Réduire l'écho et le bruit ».
    MicDevice,
    MicEcho,
    Resolution,
    /// Écrans pris par la session : Auto, Cet écran, Tous les écrans (bureau seulement).
    Displays,
    Fps,
    Codec,
    Yuv444,
    /// « HDR » (écran HDR seulement).
    Hdr,
    Display,
    Bitrate,
    VirtualDisplay,
    BatteryLight,
    Audio,
    Xbox360,
    Combo,
    /// « Ctrl agit comme ⌘ » (face à une Station Mac seulement).
    CtrlCommand,
    /// « Mode immersif » : En plein écran, Toujours, Jamais.
    Immersive,
    /// « Menu de session » : Barre en haut, Bouton flottant (docs/link-ui.md, « Bouton flottant »).
    Menu,
    Pads,
    Mouse,
    /// « Stylet » : Pression, Souris (docs/link-ui.md, « Stylet : Pression / Souris »).
    Pen,
    Clipboard,
    /// « Définition de la caméra » (docs/webcam.md) : 720p ou 1080p.
    Camera,
    Reliable,
    Reconnect,
    /// L'adresse MAC de l'ordinateur (réveil par le réseau).
    WakeMac,
    Remove,
    /// Station : ouvrir Admin dans le navigateur, redémarrer, mettre à jour.
    StationAdmin,
    StationRestart,
    StationUpdate,
    /// Une ligne d'information (Statistiques, Compte) : rien à choisir.
    Info,
    Language,
    Interface,
    UpdateChannel,
    CheckUpdate,
    KeepImage,
    /// « Envoyer le journal » (Réglages de l'app › À propos, docs/link-ui.md).
    SendLog,
    /// KyberNow Link OS (réglages de l'appareil).
    OsUsage,
    OsWifi,
    OsBtPair,
    /// Link OS › Langue : « Pays », « Fuseau horaire » (docs/link-ui.md, « KyberNow Link OS : langue, pays et fuseau »).
    OsCountry,
    OsTimezone,
    OsHdmi,
    OsCec,
    OsAutoUpdate,
    OsSsh,
    OsReboot,
    OsPoweroff,
    OsUpdateApply,
    OsUpdateLater,
    OsRollback,
    OsStandby,
    OsInfo,
    /// Réglages d'une console PlayStation : image, plein écran, disposition du clavier et de la souris (une ligne
    /// par action de la manette, `crate::ps::ACTIONS`), intensités de la DualSense.
    PsResolution,
    PsFps,
    PsBitrate,
    PsCodec,
    PsFullscreen,
    /// « Agrandir l'image à la taille de l'écran », et sa netteté.
    PsUpscale,
    PsSharpness,
    PsBind(u8),
    PsMouseStick,
    PsSensitivity,
    PsCurve,
    PsDeadzone,
    PsInvertY,
    PsDefaultLayout,
    PsRumble,
    PsTriggers,
    /// Réglages de l'app › Comptes (comptes KyberNow) : « Gérer le compte », « Se déconnecter » (indice dans
    /// `Store::accounts`), « Ajouter un compte » (ou « Connecter un compte » sans compte).
    AccountManage(u8),
    AccountSignOut(u8),
    AccountAdd,
    /// Sans compte, avec un dernier relais (au bureau) : « Un autre relais… » sous « Se connecter à {relais} » ; le
    /// choix du relais.
    AccountOtherRelay,
    /// « Synchroniser les réglages des ordinateurs » (avec un compte connecté).
    SyncSettings,
    /// « Revoir l'accueil » (Réglages de l'app › Comptes) : l'accueil en trois écrans.
    WelcomeAgain,
    /// Réglages de l'app › Raccourcis : « Rappel à chaque session ».
    ShortcutsReminder,
}

/// Une rubrique des réglages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Profile,
    Picture,
    Sound,
    /// Manettes, souris, clavier, presse-papiers.
    Controls,
    Network,
    /// La dernière session et ce que la Station dit de l'ordinateur.
    Statistics,
    /// Admin, redémarrer, mettre à jour, compte, retirer.
    Station,
    /// Réglages de l'app.
    App,
    Gamepads,
    /// KyberNow Link OS : réglages de l'appareil.
    OsUsage,
    OsNetwork,
    OsControllers,
    OsScreen,
    OsSound,
    OsUpdate,
    OsLanguage,
    OsAdvanced,
    /// Réglages d'une console PlayStation.
    PsPicture,
    PsControls,
    /// Réglages de l'app (et de l'appareil sur KyberNow Link OS) › Comptes : les comptes KyberNow.
    Accounts,
    /// Réglages de l'app (et de l'appareil sur KyberNow Link OS) › Raccourcis (docs/link-ui.md, « Raccourcis »).
    Shortcuts,
    /// Les jeux et les apps de l'ordinateur (docs/titres.md, `crate::titles`).
    Titles,
}

impl Section {
    pub fn label(self) -> &'static str {
        match self {
            Section::Profile => tr("Profil", "Profile"),
            Section::Picture => tr("Image", "Picture"),
            Section::Sound => tr("Son", "Sound"),
            Section::Controls => tr("Commandes", "Controls"),
            Section::Network => tr("Réseau", "Network"),
            Section::Statistics => tr("Statistiques", "Statistics"),
            Section::Station => "Station",
            Section::App => tr("KyberNow Link", "KyberNow Link"),
            Section::Gamepads => tr("Manettes", "Controllers"),
            Section::OsUsage => tr("Usage", "Use"),
            Section::OsNetwork => tr("Réseau", "Network"),
            Section::OsControllers => tr("Manettes", "Controllers"),
            Section::OsScreen => tr("Écran", "Screen"),
            Section::OsSound => tr("Son", "Sound"),
            Section::OsUpdate => tr("Mise à jour", "Update"),
            Section::OsLanguage => tr("Langue", "Language"),
            Section::OsAdvanced => tr("Avancé", "Advanced"),
            Section::PsPicture => tr("Image", "Picture"),
            Section::PsControls => tr("Commandes", "Controls"),
            Section::Accounts => tr("Comptes", "Accounts"),
            Section::Shortcuts => crate::shortcuts::entry_label(),
            Section::Titles => tr("Jeux et apps", "Games and apps"),
        }
    }
}

/// Les rubriques des réglages de l'appareil (KyberNow Link OS), dans l'ordre de la maquette.
pub const OS_SECTIONS: [Section; 10] = [Section::OsUsage, Section::OsNetwork, Section::OsControllers, Section::OsScreen, Section::OsSound, Section::OsUpdate, Section::OsLanguage, Section::Accounts, Section::Shortcuts, Section::OsAdvanced];

/// Ce que l'app demande à KyberNow Link OS.
#[derive(Clone, Debug, PartialEq)]
pub enum OsAction {
    /// Bluetooth à l'écoute : les manettes qui se présentent sont acceptées.
    BtListen(bool),
    WifiScan,
    WifiConnect { ssid: String, password: String },
    /// Le premier démarrage est fini (usage choisi, interface appliquée).
    SetupDone,
    Status,
    /// Télécharger l'image publiée, puis l'écrire dans l'autre emplacement.
    UpdateDownload,
    UpdateApply,
    Rollback,
    Ssh(bool),
    Reboot,
    Poweroff,
    /// Veille (vrai) ou réveil : le téléviseur suit par HDMI-CEC si le réglage le permet.
    Standby(bool),
    /// HDMI-CEC allumé (le nom annoncé au téléviseur) ou coupé (l'adresse CEC rendue).
    Cec(bool),
    /// Mode HDMI pour le prochain démarrage.
    Hdmi(String),
    /// Le pays, le fuseau et le clavier (`country::request`) : le Wi-Fi, l'heure et le clavier le suivent.
    Locale(String),
}

/// Les crans du menu « Débit » (Mbit/s), gardés entre les bornes du débit réglé à la main.
const BITRATE_STEPS: [u32; 18] = [10, 20, 30, 40, 50, 60, 80, 100, 150, 200, 300, 400, 500, 800, 1000, 1500, 2000, 2500];

/// Débits proposés (Mbit/s, 0 : celui du profil, « Auto ») : les crans entre les bornes du débit réglé à la main de
/// `kybernow_rules::limits::manual_mbps` (docs/link-ui.md, « Libellés des réglages ») : 500 au plus en HEVC, AV1 et
/// H.264, 2 500 en PyroWave.
pub fn bitrates(pyrowave: bool) -> Vec<u32> {
    let (lo, hi) = manual_mbps(Device::Computer, pyrowave);
    std::iter::once(0).chain(BITRATE_STEPS.into_iter().filter(|b| (lo..=hi).contains(b))).collect()
}

/// Un débit (Mbit/s, 0 : Auto) ramené aux bornes de ce format, puis au cran le plus proche du menu.
pub fn snap_mbps(m: u32, pyrowave: bool) -> u32 {
    if m == 0 {
        return 0;
    }
    let m = clamp_manual_mbps(m, Device::Computer, pyrowave);
    bitrates(pyrowave).into_iter().filter(|b| *b > 0).min_by_key(|b| b.abs_diff(m)).unwrap_or(m)
}

/// Les rubriques des réglages d'un ordinateur (docs/link-ui.md) : le profil en
/// tête, puis les six rubriques communes à toutes les apps Link.
pub const HOST_SECTIONS: [Section; 7] = [Section::Profile, Section::Picture, Section::Sound, Section::Controls, Section::Network, Section::Statistics, Section::Station];
pub const APP_SECTIONS: [Section; 4] = [Section::App, Section::Accounts, Section::Shortcuts, Section::Gamepads];

/// La forme d'une ligne de réglage.
#[derive(Clone, Debug, PartialEq)]
pub enum RowKind {
    /// Valeurs au choix (segments sur le bureau, ‹ valeur › à la manette) ;
    /// `tags` : une étiquette par valeur, s'il y en a (« décodeur du Pi », « processeur »).
    Choice { options: Vec<String>, current: usize, disabled: Vec<bool>, tags: Vec<Option<Tag>> },
    Toggle(bool),
    /// Ouvre un écran ou lance quelque chose (la valeur à droite, « › »).
    Action(String),
    /// Un bouton qui dit ce qu'il fait (« Redémarrer la Station ») : sur le
    /// bureau, le bouton puis l'aide ; à la manette, son texte en libellé.
    Button { text: String, style: ButtonStyle },
    /// Information seule.
    Info(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonStyle {
    Ghost,
    Primary,
    /// Retirer l'ordinateur.
    Danger,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub setting: Setting,
    pub label: String,
    pub hint: String,
    pub kind: RowKind,
    pub enabled: bool,
    /// Étiquette au bout de l'aide (« processeur » sur la ligne 4:4:4).
    pub tag: Option<Tag>,
}

/// Une étiquette sur une valeur : qui fait le travail (la carte ou le
/// décodeur du Pi, le processeur) ou une précision (« 1080p »).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub text: String,
    pub kind: TagKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagKind {
    /// Décodeur matériel (Spectre).
    Hw,
    /// Processeur (ambre).
    Cpu,
    /// Précision neutre.
    Note,
}

impl Tag {
    pub fn hw(text: &str) -> Option<Tag> {
        Some(Tag { text: text.into(), kind: TagKind::Hw })
    }
    pub fn cpu() -> Option<Tag> {
        Some(Tag { text: tr("processeur", "processor").into(), kind: TagKind::Cpu })
    }
    pub fn note(text: &str) -> Option<Tag> {
        Some(Tag { text: text.into(), kind: TagKind::Note })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// Lancement animé (interfaces console, et KyberNow Link OS).
    Launch,
    Home,
    Add,
    /// KyberNow Share : « Rejoindre un partage » (code et prénom).
    Join,
    Settings,
    Gamepads,
    Session,
    /// KyberNow Link OS : premier démarrage (manette, langue, réseau, usage, ordinateur).
    Setup,
    /// KyberNow Link OS : réglages de l'appareil.
    Device,
    /// KyberNow Link OS : veille (écran éteint ; une touche réveille).
    Standby,
    /// Comptes KyberNow : se connecter (le code, ou la page du relais), un autre relais, gérer le compte au salon.
    Account,
    /// L'accueil au premier lancement, en trois écrans (`crate::welcome`, `App::welcome.step`).
    Welcome,
}

/// KyberNow Link OS : les étapes du premier démarrage, dans l'ordre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupStep {
    Controller,
    Language,
    Network,
    Usage,
    Computer,
}

impl SetupStep {
    pub const ALL: [SetupStep; 5] = [SetupStep::Controller, SetupStep::Language, SetupStep::Network, SetupStep::Usage, SetupStep::Computer];
}

/// Une manette vue par Bluetooth (association, connexion).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BtDevice {
    pub mac: String,
    pub name: String,
    pub paired: bool,
    pub connected: bool,
}

/// Un réseau Wi-Fi vu par NetworkManager.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WifiNet {
    pub ssid: String,
    /// 0 à 100.
    pub signal: u8,
    pub secured: bool,
    pub active: bool,
}

/// Le premier démarrage (et les écrans Manette et Réseau rouverts depuis les
/// réglages de l'appareil : `active` faux).
#[derive(Clone, Debug)]
pub struct SetupState {
    /// Le premier démarrage complet (sinon une étape seule, depuis les réglages).
    pub active: bool,
    pub step: SetupStep,
    pub bt: Vec<BtDevice>,
    pub bt_listening: bool,
    pub wifi: Vec<WifiNet>,
    pub wifi_scanning: bool,
    /// Le Wi-Fi demandé alors qu'un câble est branché.
    pub by_wifi: bool,
    /// Réseau choisi (mot de passe en cours de saisie).
    pub wifi_pick: Option<usize>,
    pub password: String,
    pub shift: bool,
    pub net_message: Option<String>,
    pub net_busy: bool,
    /// 0 : English, 1 : Français.
    pub lang: usize,
    /// 0 : salon, 1 : bureau.
    pub usage: usize,
    /// Le pays et le fuseau de l'écran Langue ; le pays suit la langue tant qu'on ne l'a pas choisi.
    pub country: &'static crate::country::Country,
    pub zone: &'static str,
    pub country_chosen: bool,
}

impl Default for SetupState {
    fn default() -> Self {
        Self { active: false, step: SetupStep::Controller, bt: Vec::new(), bt_listening: false, wifi: Vec::new(), wifi_scanning: false, by_wifi: false, wifi_pick: None, password: String::new(), shift: false, net_message: None, net_busy: false, lang: 1, usage: 0, country: crate::country::for_language("fr"), zone: crate::country::for_language("fr").zones[0], country_chosen: false }
    }
}

/// Ce que l'app sait de KyberNow Link OS (`kybernow-os-update status`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OsInfo {
    pub version: String,
    /// « A » ou « B », et l'autre.
    pub slot: String,
    pub other: String,
    pub other_version: String,
    /// Le tryboot A/B existe (Pi 4 et 5).
    pub ab: bool,
    /// Un essai est en cours (version qui attend d'être inscrite).
    pub pending: String,
    /// Une mise à jour essayée qui n'a pas démarré (version), l'appareil est revenu à la sienne.
    pub failed: String,
    pub tryboot: bool,
    pub ssh: bool,
    pub built: String,
}

/// La mise à jour de l'OS : téléchargement de l'image, puis écriture.
#[derive(Clone, Debug, Default)]
pub struct OsUpdate {
    /// (reçu, total) pendant le téléchargement.
    pub downloading: Option<(u64, u64)>,
    /// L'image téléchargée et vérifiée, prête à écrire.
    pub ready: Option<std::path::PathBuf>,
    pub applying: bool,
    pub error: Option<String>,
}

/// Ce qu'on peut choisir.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Connect,
    Chip(Profile),
    /// « Personnalisé » sur l'accueil : ouvre les réglages de l'ordinateur.
    CustomChip,
    /// La puce « HDR » de l'ordinateur choisi, à côté du profil (aussi d'un ordinateur emprunté, d'une console).
    HdrChip,
    Host(usize),
    Found(usize),
    AddCard,
    /// « Rejoindre avec un code » sur l'accueil.
    JoinCard,
    Wake,
    /// Hors ligne, sans adresse MAC : sonder l'ordinateur à nouveau.
    Retry,
    HostSettings,
    /// Les deux boutons d'une confirmation : faire, annuler.
    ConfirmYes,
    ConfirmNo,
    /// Réglages de l'app.
    AppSettings,
    AddFound(usize),
    AddByAddress,
    Key(char),
    KeyErase,
    KeyOk,
    VerifyOk,
    VerifyNo,
    Section(usize),
    Setting(Setting),
    /// Une valeur précise d'un réglage (segments du bureau).
    Choice(Setting, usize),
    Pad(usize),
    PadTest(u8),
    Menu(MenuItem),
    Shortcut(usize),
    CancelConnect,
    Back,
    /// Fenêtre (bureau) : réduire, agrandir, fermer.
    WinMinimize,
    WinMaximize,
    WinClose,
    /// Barre de session (bureau).
    BarProfile,
    /// « HDR », cochable, près du profil (écran HDR seulement).
    BarHdr,
    /// Le bandeau PyroWave du début de session : « Passer en HEVC » et sa croix.
    PwHevc,
    PwClose,
    /// Le bandeau « Autre réseau que celui du test » (profil Auto) : « Refaire le test » et sa croix.
    AutoBannerRetest,
    AutoBannerClose,
    /// Le panneau du test du profil Auto : « Appliquer », « Annuler », « Refaire le test », « Réessayer ».
    AutoApply,
    AutoCancel,
    AutoRetry,
    BarPick(Profile),
    BarKeys,
    BarShortcut(usize),
    BarMouse,
    /// Le menu de la souris : « Auto », « Souris du bureau », « Souris des jeux » (`MOUSE_MODES`).
    BarMousePick(usize),
    /// Sous les choix de la souris, la ligne « Stylet » : « Pression », « Souris » (`crate::pen::MODES`).
    BarPenPick(usize),
    /// Le bouton du panneau « Envoyer le journal » ; « Terminé », à côté de « Télécharger le journal ».
    JournalButton,
    JournalDone,
    /// La pastille « Presse-papiers » (sans action) ; « Plus » (barre étroite).
    BarClipboard,
    BarMore,
    /// La caméra : le bouton de la barre (son menu), « Allumer / Éteindre la caméra », une webcam de la liste.
    BarCamera,
    BarCameraToggle,
    BarCameraPick(usize),
    /// Les mesures de la barre (latence, courbe, image) : un clic ouvre ou ferme « Statistiques ».
    BarStats,
    /// La croix du panneau « Statistiques » : « Fermer les statistiques ».
    StatsClose,
    /// « Raccourcis » (docs/link-ui.md, « Raccourcis ») : le bouton de la barre (et de la barre d'une partie), la croix
    /// « Fermer les raccourcis » de la liste, une de ses lignes (rien à choisir : le focus va de ligne en ligne).
    BarShortcuts,
    ShortcutsClose,
    ShortcutsRow(usize),
    BarFullscreen,
    BarQuit,
    /// Plusieurs ordinateurs : le menu « Ordinateurs » de la barre, l'un des ordinateurs
    /// (indice dans `Store::hosts`), et le bouton du haut-parleur (« Garder le son »).
    BarComputers,
    BarComputer(usize),
    BarSound,
    /// « Micro » de la barre (seulement avec un micro sur l'appareil).
    BarMic,
    /// KyberNow Share, invité : les champs de « Rejoindre un partage » et le bouton « Rejoindre ».
    JoinCode,
    JoinName,
    JoinGo,
    /// KyberNow Share, invité : « Qualité de l'image », à « Rejoindre » (les cinq choix sous le prénom).
    JoinQuality(ShareQuality),
    /// « Annuler » : retire la demande en attente de l'accord de l'hôte.
    JoinCancel,
    /// La puce de la barre d'un invité (la qualité reçue) et son menu ; un choix de ce menu, ou du panneau à la
    /// manette.
    BarQuality,
    QualityPick(ShareQuality),
    /// Regarder : « Regarder » dans le menu de l'ordinateur (avec les deux droits ; seul, c'est le bouton principal) ;
    /// « Écran » dans la barre, et un écran de son menu ou du panneau à la manette (son identifiant).
    Watch,
    BarScreen,
    ScreenPick(u32),
    /// KyberNow Share, hôte : « Partager » dans la barre ; le panneau (copier le lien, les deux droits d'un
    /// invité : manettes, clavier et souris, retirer ; nouveau code, arrêter, fermer).
    BarShare,
    /// Les pastilles « n invités » et « n demandes » à côté de « Partager » : chacune son arrêt au clavier (un
    /// seul anneau à la fois), la même action que « Partager ».
    BarSharePill,
    BarShareRequests,
    ShareCopy,
    SharePads(usize),
    ShareKbm(usize),
    ShareKick(usize),
    /// « Accepter » et « Refuser » une demande (indice dans `ShareView::guests`).
    ShareAccept(usize),
    ShareRefuse(usize),
    ShareNewCode,
    /// « Laisser les invités parler » (Station qui le connaît).
    ShareSpeak,
    ShareStop,
    ShareClose,
    /// Prêt de l'ordinateur, ami : la carte d'un ordinateur emprunté (indice dans `Store::borrowed`), « Emprunter »
    /// (ou « Demander à {hôte} »), « Annuler » pendant l'attente, « Retirer cet ordinateur ».
    Borrowed(usize),
    Borrow,
    BorrowCancel,
    BorrowRemove,
    /// « Ajouter un ordinateur » › « Avec un compte d'ami » : le bouton, la Station (indice dans les Stations
    /// trouvées), les deux champs, « Retenir le mot de passe », « Ajouter ».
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
    /// La fin d'une session d'emprunt sans le prêt (fenêtre fermée, réseau perdu) : « Revenir ».
    ComeBack,
    /// « Rendre l'ordinateur » dans la barre d'une session d'emprunt.
    BarGiveBack,
    /// Prêt de l'ordinateur, hôte : « Prêter l'ordinateur… » dans la barre ; le panneau (durée, compte Steam,
    /// « Créer un code », copier le lien, « Annuler le code », accepter ou refuser une demande, fermer).
    BarLend,
    /// Enregistrement de la session, hôte : « Enregistrer » dans la barre, puis la pastille « Enregistrement · 02:14 »
    /// (un clic l'arrête).
    BarRecord,
    LendDuration(usize),
    LendSteamPick(LendSteam),
    LendCreate,
    LendCopy,
    LendCancelCode,
    LendAccept(usize),
    LendRefuse(usize),
    LendClose,
    /// Sur l'accueil de l'ordinateur prêté : « Reprendre l'ordinateur », puis « Reprendre tout de suite ».
    TakeBack,
    TakeBackNow,
    /// Une mise à jour est publiée : sa page.
    UpdateNotice,
    /// KyberNow Link OS : premier démarrage.
    SetupContinue,
    SetupSkip,
    SetupLang(usize),
    SetupUsage(usize),
    /// L'écran Langue de Link OS : « Pays » et « Fuseau horaire » (‹ › pour changer).
    SetupCountry,
    SetupZone,
    SetupWifi(usize),
    SetupRescan,
    KeyShift,
    /// KyberNow Link OS : rubrique des réglages de l'appareil.
    DeviceSection(usize),
    /// Consoles PlayStation (`crate::ps`) : la carte d'une console associée, d'une console du réseau pas encore
    /// associée (accueil ; onglet PlayStation : `PsTabFound`, et « Associer avec un autre compte »).
    Console(usize),
    PsFound(usize),
    PsTabFound(usize),
    PsPairOther(usize),
    /// Accueil : « Jouer » (ou « Réveiller et jouer »), « Associer », la puce du compte et ses choix, « Réglages »,
    /// « Auto » / « Personnalisé ».
    PsPlay,
    PsRetry,
    PsPair,
    PsAccountChip,
    PsAccountPick(usize),
    PsSettings,
    PsCustomChip,
    /// L'onglet PlayStation de la fenêtre d'ajout et ses étapes : « Ajouter un compte », « Renommer », « Retirer »,
    /// « Avec quel compte ? » (un compte, ou un nouveau), « Se connecter à PlayStation Network », « Saisir
    /// l'identifiant à la main », « Recevoir d'un autre appareil », « Nouveau code », un appareil où envoyer, un
    /// champ, le bouton de l'étape.
    AddPs,
    PsAddAccount,
    PsAccountRename(usize),
    PsAccountRemove(usize),
    PsWhich(usize),
    PsWhichNew,
    PsSignIn,
    PsByHand,
    PsReceive,
    PsNewCode,
    PsSendTo(usize),
    PsField(u8),
    PsGo,
    /// Barre de la partie : « Statistiques », « Couper le son », « Réglages de {nom} », « Mettre la console en veille ».
    BarPsStats,
    BarPsMute,
    BarPsSettings,
    BarPsRest,
    /// Comptes KyberNow (`crate::accounts`) : « Connecter un compte » ; sur l'écran du code « Un autre
    /// relais… », « Nouveau code », « Retour » ; le relais d'abord (« share.kybernow.app ») ; « Un autre relais » : le
    /// champ « Relais », « Continuer », « Annuler ».
    AccountSignIn,
    AccountOtherRelay,
    /// Dernier relais, sur l'accueil vide au bureau : « Un autre relais… » à côté de « Se connecter à {relais} » (le
    /// choix du relais).
    AccountChooseRelay,
    AccountNewCode,
    AccountBack,
    AccountRelayDefault,
    AccountRelayField,
    AccountRelayGo,
    AccountRelayCancel,
    /// Le menu du bouton du compte (accueil, avec un compte), pour le compte de ce rang : « Changer de compte »,
    /// « Gérer le compte », « Se déconnecter ».
    AccountMenuSwitch(u8),
    AccountMenuManage(u8),
    AccountMenuSignOut(u8),
    /// Accueil et compte KyberNow (`crate::welcome`) : l'accueil en trois écrans (« Passer » ou « Plus tard »,
    /// « Continuer », « Connecter un compte », « Créer un compte », « Continuer sans compte », « Ajouter » d'un
    /// ordinateur du réseau, « Rejoindre avec un code », le lien de la Station) ; le bouton du compte en haut de
    /// l'accueil ; la carte du compte (ses deux boutons, sa croix) ; le bandeau après un appairage ; la fenêtre
    /// « Hors de chez vous ? ».
    WelcomeSkip,
    WelcomeNext,
    WelcomeSignIn,
    WelcomeSignUp,
    WelcomeNoAccount,
    WelcomeFound(usize),
    WelcomeJoin,
    WelcomeDownload,
    AccountTop,
    CardSignIn,
    CardSignUp,
    CardClose,
    PairedSignIn,
    PairedLater,
    AwayLater,
    AwaySignUp,
    AwaySignIn,
    /// Mise à jour des Stations : le bandeau de l'accueil (« Mettre à jour » ou « Réessayer », « Plus tard ») ; l'avis
    /// après une mise à jour de l'app (le bouton principal, « Plus tard » ou « Fermer », « Mettre à jour » d'une ligne).
    OfferUpdate,
    OfferLater,
    NoticeMain,
    NoticeLater,
    NoticeRow(usize),
}

/// Ce que l'app demande au pilote. Une action de session porte l'identifiant de sa session :
/// elle vise celle-là même si la session active a changé entre-temps (une session qui se
/// termine au même instant ne fait pas déconnecter la suivante).
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Connect { host: String, profile: Profile },
    /// Plusieurs ordinateurs : la fenêtre de cette session passe devant et devient active
    /// (« Afficher », « Se connecter » sur un ordinateur déjà en session).
    ShowSession(SessionId),
    /// « Ordinateur suivant » : la fenêtre de la session suivante, dans l'ordre d'ouverture.
    NextSession,
    Save,
    /// Présenter le code aux Stations trouvées (et à `address`, si donnée).
    StartPairing,
    StopPairing,
    /// « Coller » : le lien du presse-papiers ; puis le lien, à lire.
    PasteLink,
    PastedLink(String),
    PairAddress { address: String, port: u16, fingerprint: String },
    Probe { address: String, port: u16 },
    Wake(String),
    /// Un réglage de l'ordinateur, demandé à sa Station (`computer`, hors du fil de l'interface).
    Computer { host: String, ask: crate::computer::Ask },
    /// Sonder les ordinateurs maintenant (Réessayer).
    Poll,
    /// Redémarrer ou mettre à jour la Station de cet ordinateur ; `force` :
    /// même si un appareil est en session.
    Station { host: String, kind: StationKind, force: bool },
    /// KyberNow Share, invité : le code part à la Station qui l'a créé (`share::join_anywhere`), avec la
    /// « Qualité de l'image » choisie (pour « Auto », l'écran de la fenêtre et ce que le décodeur suit).
    JoinShare { code: String, name: String, quality: ShareQuality },
    /// KyberNow Share, invité : « Annuler » (ou retour) pendant l'attente de l'accord de l'hôte : la demande est retirée.
    JoinCancel,
    /// KyberNow Share, invité : la « Qualité de l'image » changée en session (`Session::set_share_quality`,
    /// sans rien relancer de la session).
    ShareQuality(SessionId, ShareQuality),
    /// Regarder (droit « Regarder » d'un compte) : `share::watch_account` pour cet ordinateur de l'accueil, puis la
    /// session d'invité ; un refus revient en avis (`App::watch_failed`).
    Watch { host: String },
    /// Regarder : un autre écran de l'ordinateur (`Session::watch_screen`).
    WatchScreen(SessionId, u32),
    /// KyberNow Share, hôte : une demande à Admin pour le partage de cette session.
    Share(SessionId, ShareOp),
    /// Prêt de l'ordinateur, ami : emprunter l'ordinateur emprunté `id` avec ce mot de passe (`lend::borrow`).
    Borrow { id: String, password: String },
    /// « Annuler » pendant l'attente de l'accord de l'hôte (`lend::cancel`).
    BorrowCancel,
    /// « Revenir » : le même emprunt, refait (`lend::borrow`, 15 min après une fin sans le prêt), suivi sous cette source.
    ComeBack(BorrowSource),
    /// « Rendre l'ordinateur » (après sa confirmation) : `Session::give_back`.
    GiveBack(SessionId),
    /// « Avec un compte d'ami » : la carte de l'ordinateur d'après `lend::status` (identifiant et mot de passe
    /// vérifiés), puis gardée ; `editing` : un ordinateur déjà emprunté dont le mot de passe est redemandé.
    /// `relay` et `sid` : le relais de la Station (lien d'invitation), gardés avec l'ordinateur emprunté. L'empreinte est
    /// toujours connue : le mot de passe ne part qu'à cette Station.
    FriendAdd { address: String, port: u16, fingerprint: String, relay: Option<String>, sid: Option<String>, login: String, password: String, remember: bool, editing: Option<String> },
    /// L'empreinte de cette Station, à comparer avant que le compte d'ami parte.
    FriendProbe { address: String, port: u16 },
    /// L'empreinte de l'ordinateur à ajouter sans être devant ; rien ne lui est envoyé.
    AwayProbe { address: String, port: u16 },
    /// Son identifiant et son mot de passe Admin, à l'ordinateur qui a cette empreinte.
    SignIn { attempt: u32, name: String, address: String, port: u16, fingerprint: String, user: String, password: String },
    /// Un emprunt coupé : le prêt tient-il encore ?
    LoanCheck { session: SessionId, borrowed: String },
    /// Relire le prêt d'un ordinateur à soi, avant d'y ouvrir un titre.
    Reread(String),
    /// Les appareils proches : un appel au cœur, hors du fil de l'interface.
    Near(kybernow_ui::near::Ask),
    /// Cet appareil devient un écran de cet ordinateur : ce que le cœur a rendu, pour ouvrir sa session.
    OpenDisplay { computer: String, right: bool, opened: serde_json::Value },
    /// La session d'un autre appareil vient ici.
    OpenPassage { computer: String, opened: serde_json::Value },
    /// La liste des appareils prêts se regarde, ou non.
    NearLook(bool),
    /// L'écran en plus se retire : ce qui est appuyé se relâche.
    NearRelease,
    /// L'app part pendant qu'une session vient ici : elle reste à l'autre appareil. Déjà prise, elle continue comme une autre.
    NearGiveUp(SessionId),
    /// Invitations : le mot de passe pour le code d'invitation gardé par le pilote (`invite::redeem`), suivi sous ce
    /// numéro d'essai.
    RedeemInvite { attempt: u32, compared: String, password: String },
    /// Invitations : l'empreinte d'Admin, avant que le mot de passe parte. `hosts` : adresse, port et empreinte des
    /// ordinateurs déjà là.
    InviteLook { attempt: u32, hosts: Vec<(String, u16, String)> },
    /// Prêt de l'ordinateur, hôte, en session : une demande à Admin (code, demandes).
    Lend(SessionId, LendOp),
    /// Prêt de l'ordinateur, hôte, sur l'accueil : « Reprendre l'ordinateur » de cet ordinateur.
    LendHome { host: String, op: LendOp },
    /// La vue du prêt, relue : le lien d'un code neuf se prépare.
    LendLook(String),
    /// La session de l'hôte a fini : l'ordinateur est-il prêté ? `expected` : un prêt s'annonçait, on lui laisse 3 s.
    LendAfter { host: String, expected: bool },
    /// Enregistrement de la session, hôte : lancer (`true`) ou arrêter (`Console::recording`, hors du fil de l'interface).
    Recording(SessionId, bool),
    /// Copier ce texte (le lien du partage) dans le presse-papiers du système.
    CopyText(String),
    /// La saisie de texte de SDL, sans le clavier de Steam (« Rejoindre un partage »).
    TextInput,
    Rumble { pad: usize, low: u16, high: u16, triggers: bool },
    Shortcut(SessionId, Vec<u16>),
    /// « Ctrl agit comme ⌘ » changé pour cet ordinateur : ses sessions le prennent tout de suite.
    ControlAsCommand(String, bool),
    /// « Connexion directe » changée pour cet ordinateur : ses sessions la prennent tout de suite, sans arrêter l'image.
    Direct(String, bool),
    SetProfile(SessionId, Profile),
    /// L'interrupteur « HDR » de la barre ou du menu de session (`Session::set_hdr`).
    SetHdr(SessionId, bool),
    /// « Passer en HEVC » (bandeau PyroWave, tuile du menu) : l'image repart en HEVC, pour cette session seulement.
    PyroWaveToHevc(SessionId),
    /// Profil Auto : le test des conditions vers cet ordinateur (`autotest::run` du cœur, sur un fil), suivi sous ce
    /// numéro ; son avancement et son résultat reviennent par `App::autotest_progress` et `App::autotest_done`.
    AutoTest { host: String, attempt: u32 },
    /// « Annuler » pendant le test : il s'arrête (le profil d'avant reste).
    AutoTestCancel,
    PadMouse(SessionId, bool),
    /// Le son coupé depuis le menu de session.
    Mute(SessionId, bool),
    /// « Micro » allumé ou coupé pour cette session (`Session::set_microphone`) ; la capture suit l'état du cœur.
    SetMic(SessionId, bool),
    /// Le micro choisi ou « Réduire l'écho et le bruit » ont changé (Réglages de l'app) : les captures en cours se
    /// rouvrent avec eux.
    MicConfig,
    /// « Garder le son » : la session reste audible quand elle n'est pas active.
    KeepSound(SessionId, bool),
    /// La caméra de l'appareil (docs/webcam.md) : allumée sur cette webcam (`None` : celle choisie avant, sinon la
    /// première), ou éteinte.
    CameraOn(SessionId, Option<String>),
    CameraOff(SessionId),
    /// La webcam choisie dans la liste : gardée pour l'appareil (pas par ordinateur).
    CameraPick(String),
    Light(SessionId, bool),
    /// Souris des jeux ou du bureau (barre, Ctrl+Alt+Maj+M).
    ToggleMouse(SessionId),
    /// La souris choisie dans la barre (`auto`, `desktop`, `game`), tout de suite.
    SetMouse(SessionId, String),
    /// Plein écran de la fenêtre d'une session ; `None` : la fenêtre de l'app, hors session.
    ToggleFullscreen(Option<SessionId>),
    /// Clavier de Steam (`steam://open/keyboard`), ou saisie de texte de SDL ; la session
    /// dont c'est le clavier, `None` pour l'ajout d'un ordinateur.
    OpenKeyboard(Option<SessionId>),
    ReleaseAll(SessionId),
    /// Session inactive : « Rester », ou un geste que l'ordinateur ne voit pas (`Session::stay`) ; l'avis `1` est affiché
    /// (`Session::idle_warned`) ; une notification du système.
    Stay(SessionId),
    /// « Adapter l'écran », « Adapter » (vrai) ou « Garder » (`Session::follow_answer`).
    FitWindow(SessionId, bool),
    IdleWarned(SessionId, u64),
    Notify { session: SessionId, idle: u64, title: String, text: String },
    /// « Écrans affichés » changé en session : le cœur refait le plan des écrans.
    Displays(SessionId),
    /// « Presse-papiers partagé » changé en session.
    Clipboard(SessionId, bool),
    Disconnect(SessionId),
    CancelConnect(SessionId),
    Language,
    Interface,
    CheckUpdate,
    /// « Envoyer le journal » : au bureau, l'e-mail (sinon « Télécharger le journal ») ; ailleurs, le dépôt et son QR code.
    SendLog,
    /// « Télécharger le journal » (au bureau, sans app d'e-mail) : enregistrer ce fichier temporaire.
    DownloadLog(String),
    /// Ce fichier temporaire du journal ne sert plus : effacé.
    DiscardLog(String),
    /// Le panneau du journal fermé (« Terminé ») : le dépôt pas encore ouvert est retiré.
    JournalClose,
    OpenUrl(String),
    /// L'étoile d'un titre (`titles::Store::set_favourite`, hors du fil de l'interface).
    Favourite { host: String, title: String, on: bool },
    Minimize,
    Maximize,
    Quit,
    /// KyberNow Link OS.
    Os(OsAction),
    /// Consoles PlayStation.
    Ps(crate::ps::PsAction),
    /// Comptes KyberNow : un code pour ce relais (vide : le relais public) et l'attente de son approbation
    /// (`account::tv_code`, `tv_wait`), suivis sous ce numéro ; « Retour » l'abandonne (`AccountCancel`).
    AccountCode { attempt: u32, relay: String },
    AccountCancel,
    /// Bureau : la page de connexion du relais dans le navigateur (`account::sign_in`) ; le retour
    /// `kybernow://compte?…` arrive par les liens (`AccountCallback`, `account::finish_sign_in`).
    AccountBrowser { attempt: u32, relay: String },
    /// « Changer de compte » au bureau : la même page, qui ne reprend pas la personne déjà connectée dans le navigateur
    /// (`account::sign_in_switching`).
    AccountSwitch { attempt: u32, relay: String },
    /// « Un autre relais… » : le relais tapé est joint (`account::probe`), sa réponse suivie sous ce numéro.
    AccountProbe { seq: u32, relay: String },
    /// « Demander l'accès » à un relais privé (`account::request_access`) ; la réponse suivie sous ces numéros.
    AccountRequestAccess { attempt: u32, seq: u32, relay: String },
    /// La demande d'accès relue (`account::access_status`), toutes les 5 s pendant 10 minutes au plus.
    AccountAccessStatus { attempt: u32, seq: u32, request: crate::accounts::AccessRequestUi },
    AccountCallback(String),
    /// « Se déconnecter » : la session d'appareil fermée chez le relais (`account::sign_out`) ; le compte est déjà oublié.
    AccountSignOut(crate::model::KnAccount),
    /// Les ordinateurs des comptes redemandés au relais (`account::computers`) ; l'accueil refait (`account::merge`).
    AccountsRefresh,
    AccountsSync,
}

/// Fermer une fenêtre de session déconnecte son ordinateur ; sans session, c'est la fenêtre
/// principale : l'app se ferme.
pub fn window_close_action(session: Option<SessionId>) -> Action {
    session.map_or(Action::Quit, Action::Disconnect)
}

/// Où en est la recherche de mise à jour.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum UpdateState {
    #[default]
    Unknown,
    Checking,
    UpToDate,
    /// Plus récente, signée : version, canal (`stable`, `beta`), page de la
    /// version ; le fichier publié pour cette installation (adresse,
    /// empreinte, taille), que l'OS télécharge.
    Available { version: String, channel: String, page: String, file: String, url: String, sha256: String, size: u64 },
    Failed(String),
}

/// La rubrique des réglages du bureau, telle que dessinée : elle défile entre `top` (sous la barre de titre) et
/// `bottom`, à droite de `left` (la colonne des rubriques ne défile pas) ; `max` : le défilement au plus.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SettingsView {
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub max: f32,
}

impl Default for SettingsView {
    fn default() -> Self {
        Self { top: 0.0, bottom: f32::MAX, left: f32::MAX, max: f32::MAX }
    }
}

pub struct App {
    pub store: Store,
    /// Les profils où cet appareil n'a pas suivi l'agrandissement, pour les sessions et les réglages ; gardés dans
    /// `AppSettings::upscale_cuts` par [`App::keep_cuts`].
    pub cuts: Arc<Cuts>,
    cuts_changed: Arc<Mutex<Option<Vec<String>>>>,
    pub layout: Layout,
    pub screen: Screen,
    pub focus: Target,
    /// Les éléments choisissables du dernier dessin.
    pub hits: Vec<(Target, Rect)>,
    /// Pointeur (souris, pavé tactile), en points de l'interface.
    pub pointer: Option<(f32, f32)>,
    /// Le focus se voit : navigation à la manette ou au clavier depuis le
    /// dernier mouvement de souris (bureau).
    pub keyboard_focus: bool,
    pub live: HashMap<String, HostLive>,
    /// Les réglages de chaque ordinateur, tels que sa Station les donne.
    pub desks: HashMap<String, crate::computer::Desk>,
    /// Image de chaque ordinateur (dernière session, sinon aperçu d'Admin).
    pub images: HashMap<String, Pixmap>,
    /// D'où vient l'image : dernière session (vrai) ou aperçu d'Admin.
    pub image_is_last: HashMap<String, bool>,
    pub found: Vec<Found>,
    pub machine: Machine,
    /// HDR (docs/hdr.md) : l'écran de la fenêtre de l'app est HDR et l'app sait l'afficher (bureau Wayland avec la
    /// gestion des couleurs, `device::hdr_wl`) : ses valeurs. `None` : écran SDR, ou pas de voie du HDR (X11,
    /// gamescope, KyberNow Link OS) : aucune trace du HDR (ni puce, ni réglage, ni ligne de barre).
    pub screen_hdr: Option<crate::hdr::Luminance>,
    pub net: NetInfo,
    pub pads: Vec<PadInfo>,
    /// Les micros de l'appareil (noms de SDL) ; vide : pas de micro, rien ne parle du micro (Pi sans micro USB).
    pub mics: Vec<String>,
    pub add: AddState,
    pub section: usize,
    /// Écran des réglages : de l'app (vrai) ou de l'ordinateur choisi.
    pub settings_global: bool,
    /// Défilement des réglages (bureau), en points.
    pub scroll: f32,
    /// Ce que le dernier dessin des réglages (bureau) a mesuré : la zone visible et le défilement possible.
    pub settings_view: std::cell::Cell<SettingsView>,
    pub pad_selected: usize,
    /// Les sessions en cours, dans l'ordre d'ouverture (une seule sur le Steam Deck, au salon
    /// et sur KyberNow Link OS : `multi_sessions`), et celle de la fenêtre au premier plan.
    /// `App::session()` rend la session active : la barre, le menu et les raccourcis la visent.
    /// Qui est active, c'est le registre du cœur (`kybernow_core::focus`) qui le dit : la couche
    /// appareil recopie ici sa réponse (`device::focus::sync`), l'interface ne la décide pas.
    pub sessions: Vec<SessionUi>,
    pub active: Option<SessionId>,
    /// Les sessions déjà actives, la plus récente en dernier : qui reprend la main quand la
    /// session active se termine, tant que le cœur n'a pas répondu (comme lui, `focus::unregister`).
    history: Vec<SessionId>,
    next_session: SessionId,
    pub toast: Option<(String, Instant)>,
    /// L'enregistrement demandé ici a vraiment commencé : « Clap », une fois.
    pub clap: bool,
    /// La touche en cours vient d'une manette, pas du clavier.
    pub by_pad: bool,
    pub version: &'static str,
    pub update: UpdateState,
    /// L'écran d'où l'on vient (Réglages et Manettes ouverts depuis la session).
    pub back_to: Screen,
    /// Début du lancement animé, de l'arrivée d'un écran.
    pub launched: Instant,
    pub screen_since: Instant,
    /// Fenêtre plein écran, agrandie (bureau).
    pub fullscreen: bool,
    pub maximized: bool,
    /// Contraste fort et textes agrandis, demandés par le bureau.
    pub desk_contrast: bool,
    pub desk_text: f32,
    /// Moins d'animations (demandé par le bureau, ou `KYBERNOW_REDUCE_MOTION=1`).
    pub reduce_motion: bool,
    /// Le nom de cet appareil pour Admin (« Steam Deck », nom de la machine).
    pub device_name: String,
    /// KyberNow Link OS : ce que l'app sait de l'OS (`None` ailleurs).
    /// Le bureau est en thème clair.
    pub desk_light: bool,
    pub os: Option<OsInfo>,
    pub setup: SetupState,
    /// Rubrique des réglages de l'appareil.
    pub device_section: usize,
    pub os_update: OsUpdate,
    /// Au lancement sur l'OS : ce qui se prépare encore (libellé, avancement 0 à 1) ;
    /// la scène du lancement tient tant que c'est là.
    pub os_loading: Option<(String, f32)>,
    /// Veille : écran éteint.
    pub standby: bool,
    /// Une confirmation ouverte par-dessus les réglages.
    pub confirm: Option<Confirm>,
    /// Profil Auto : le panneau du test ouvert (par-dessus l'accueil ou les réglages), le numéro du dernier test, le
    /// focus à rendre à sa fermeture, et l'ordinateur dont le test s'ouvrira après la session (« Refaire le test »
    /// du bandeau, Auto choisi en session sans test gardé).
    pub autotest: Option<crate::autotest::Panel>,
    /// « Envoyer le journal » : le panneau et son étape (QR code, ou e-mail/téléchargement au bureau) ;
    /// `journal_preparing` garde la ligne des réglages pendant la préparation au bureau.
    pub journal: Option<JournalStep>,
    /// Admin de cet ordinateur, en QR code, par-dessus la page.
    pub admin_code: Option<String>,
    /// La rubrique demandée (par la recherche, un raccourci, l'accueil), sous sa clé dans les écrans de la 0.90 ; vide : la
    /// première.
    pub settings_page: &'static str,
    pub journal_preparing: bool,
    /// Le numéro de l'envoi en cours, que son fil rend avec ses réponses : celles d'un envoi fermé ne touchent plus le
    /// panneau (`journal_step`, `journal_done`).
    pub journal_id: u64,
    /// Les titres de chaque ordinateur (docs/titres.md).
    pub titles: HashMap<String, Vec<crate::titles::TitleRow>>,
    /// Leur rangée à l'accueil : cachée, en lecture, vide ou prête.
    pub shelves: HashMap<String, crate::titles::Shown>,
    /// Ce que cette liste ne montre pas (trop de titres), par ordinateur.
    pub title_notes: HashMap<String, String>,
    /// Le titre à ouvrir avec la prochaine session de cet ordinateur.
    pub title_wanted: Option<(String, crate::titles::TitleRow)>,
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
    pub shortcuts_scroll: f32,
    pub shortcuts_view: std::cell::RefCell<crate::shortcuts::ShortcutsView>,
    /// Un clavier a servi (au salon, sur le Deck, sur KyberNow Link OS) : la liste montre aussi ses raccourcis.
    pub keyboard_used: bool,
    pub autotest_attempt: u32,
    pub autotest_back: Option<Target>,
    pub autotest_pending: Option<String>,
    /// Le dernier redémarrage ou la dernière mise à jour de la Station demandés.
    pub station_op: Option<StationOp>,
    /// Mise à jour des Stations (docs/link-ui.md) : d'où vient `station_op` (réglages, bandeau de l'accueil, avis), et
    /// l'avis après une mise à jour de l'app, ouvert par-dessus l'accueil.
    pub station_origin: crate::station_offer::Origin,
    pub station_notice: Option<crate::station_offer::StationNotice>,
    /// Le réveil envoyé à un ordinateur, et quand : l'accueil dit « Réveil de
    /// l'ordinateur… » et l'app le sonde toutes les 2 s, 2 min au plus.
    pub waking: Option<(String, Instant)>,
    /// La demande de réveil de cet ordinateur : le texte de l'attente, et celui
    /// d'un ordinateur qui ne revient pas (textes du cœur, docs/reveil.md).
    pub wake_note: Option<(String, String, String)>,
    /// Regarder : l'ordinateur dont l'entrée est demandée (`Action::Watch`), jusqu'à la réponse.
    pub watch_pending: Option<String>,
    /// La session vers cet ordinateur attend ses réglages, relus par le compte : la page de connexion reste, et s'annule.
    pub opening: Option<String>,
    /// Multi-écrans : ce que la session prendra pour l'ordinateur choisi
    /// (rempli par la couche appareil à chaque tour de boucle).
    pub screens_plan: ScreensPlan,
    /// KyberNow Share : l'écran « Rejoindre un partage ».
    pub join: JoinState,
    /// Prêt de l'ordinateur, ami : l'état de chaque ordinateur emprunté (`lend::status`), l'emprunt lancé depuis
    /// l'accueil, les mots de passe non retenus (le temps du lancement), le formulaire du compte d'ami.
    pub lend_live: HashMap<String, LendLive>,
    /// Prêt, hôte : une demande faite de l'accueil attend la réponse d'Admin.
    pub lend_home_busy: bool,
    /// Ce qu'Admin a refusé à la dernière ; `lend_home_answer` : c'était une réponse à une demande, sa fenêtre le dit.
    pub lend_home_error: Option<String>,
    pub lend_home_answer: bool,
    /// Combien de demandes sont parties : une vue relue avant la dernière ne compte plus.
    pub lend_asked: u32,
    pub borrow: BorrowUi,
    /// Les ordinateurs d'amis dont le mot de passe est refusé : il ne repart plus tout seul.
    pub lend_refused: std::collections::HashSet<String>,
    pub lend_passwords: HashMap<String, String>,
    pub friend: FriendForm,
    /// Invitations : l'écran « Ajouter {ordinateur} ».
    pub invitation: InvitationForm,
    /// Un lien `kybernow://` reçu pendant une session (ou le lancement, le premier démarrage) : il s'ouvre quand
    /// l'app revient à ses écrans (`App::poll_link`).
    pub pending_link: Option<LinkUi>,
    /// Consoles PlayStation : trouvées, état, onglet de l'ajout, disposition en cours de saisie.
    pub ps: crate::ps::PsUi,
    /// Comptes KyberNow : la connexion en cours, les pastilles d'origine de l'accueil.
    pub accounts: crate::accounts::AccountsUi,
    /// Accueil et compte KyberNow : l'écran de l'accueil, le bandeau après un appairage, « Hors de chez vous ? ».
    pub welcome: crate::welcome::WelcomeUi,
}

impl App {
    /// L'app prend tous les écrans de l'appareil : interface de bureau, hors
    /// KyberNow Link OS (le Steam Deck, le salon et l'OS restent sur un écran).
    pub fn multi_screens(&self) -> bool {
        self.layout == Layout::Desktop && !self.is_os()
    }

    /// « Comme la fenêtre » est choisi pour cet ordinateur, et cette interface a une fenêtre à suivre : au bureau, comme
    /// les plusieurs écrans. Ailleurs, l'image garde la taille de l'écran.
    pub fn follows_window(&self, h: &Host) -> bool {
        h.settings.follow_window && self.multi_screens()
    }

    /// La définition choisie est celle d'un seul écran : une taille donnée, ou celle de la fenêtre.
    pub fn one_size(&self, h: &Host) -> bool {
        h.settings.resolution != 0 || self.follows_window(h)
    }

    /// L'app tient plusieurs ordinateurs à la fois, une fenêtre chacun : interface de bureau,
    /// hors KyberNow Link OS (le Steam Deck, le salon et l'OS gardent une session), la même
    /// garde que `multi_screens` (docs/plusieurs-ordinateurs.md).
    pub fn multi_sessions(&self) -> bool {
        self.multi_screens()
    }

    // MARK: - Les sessions

    /// La session active : celle de la fenêtre au premier plan.
    pub fn session(&self) -> Option<&SessionUi> {
        self.session_by(self.active?)
    }

    pub fn session_mut(&mut self) -> Option<&mut SessionUi> {
        Self::active_in(&mut self.sessions, self.active)
    }

    /// La session active, en n'empruntant que la liste : le reste de l'app (`focus`, `screen`)
    /// reste libre pendant qu'on la modifie.
    fn active_in(sessions: &mut [SessionUi], active: Option<SessionId>) -> Option<&mut SessionUi> {
        let id = active?;
        sessions.iter_mut().find(|s| s.id == id)
    }

    /// « Mode immersif » de l'ordinateur d'une session (`fullscreen`, `always`, `never`) ; un invité, sans
    /// réglages de l'ordinateur : `fullscreen`.
    pub fn immersive_of(&self, id: SessionId) -> &str {
        self.session_by(id).map_or("fullscreen", |s| self.store.host(&s.host).map_or(s.own.immersive.as_deref().unwrap_or("fullscreen"), |h| h.settings.immersive.as_str()))
    }

    /// « Menu de session » de l'ordinateur d'une session (`bar`, `button`) ; un invité, sans réglages de
    /// l'ordinateur : `bar`.
    pub fn menu_of(&self, id: SessionId) -> &str {
        self.session_by(id).map_or(MENU[0], |s| self.store.host(&s.host).map_or(s.own.menu.as_deref().unwrap_or(MENU[0]), |h| h.settings.menu.as_str()))
    }

    /// Le bouton flottant remplace le geste du bord haut pour cette session : au bureau, « Bouton flottant » choisi
    /// pour son ordinateur, hors d'une partie sur une console PlayStation (sa barre garde le geste du bord haut).
    pub fn floating_button(&self, s: &SessionUi) -> bool {
        self.layout == Layout::Desktop && s.console.is_none() && self.menu_of(s.id) == MENU[1]
    }

    /// La place du bouton flottant dans une image de `w` × `h` points (docs/link-ui.md, « Bouton flottant ») : la place
    /// gardée pour l'ordinateur (fractions de l'image), sinon en haut à gauche à 16 points des bords ; toujours
    /// ramenée dans l'image.
    pub fn floating_button_rect(&self, s: &SessionUi, w: f32, h: f32) -> Rect {
        let at = self.store.host(&s.host).and_then(|h| h.settings.menu_button);
        let (x, y) = at.map_or((FLOAT_BUTTON_MARGIN, FLOAT_BUTTON_MARGIN), |[fx, fy]| (fx * w, fy * h));
        float_button_clamped(x, y, w, h)
    }

    pub fn session_by(&self, id: SessionId) -> Option<&SessionUi> {
        self.sessions.iter().find(|s| s.id == id)
    }

    pub fn session_by_mut(&mut self, id: SessionId) -> Option<&mut SessionUi> {
        self.sessions.iter_mut().find(|s| s.id == id)
    }

    /// La session de cet ordinateur, s'il est déjà en session (jamais deux fois le même) : une session
    /// finie sur une erreur n'y est plus, on peut s'y reconnecter.
    pub fn session_of_host(&self, host: &str) -> Option<&SessionUi> {
        self.sessions.iter().find(|s| s.host == host && s.running())
    }

    /// Les sessions en cours (voir `SessionUi::running`) : celles que compte le registre du cœur.
    pub fn running_sessions(&self) -> usize {
        self.sessions.iter().filter(|s| s.running()).count()
    }

    /// L'identifiant de la session active.
    pub fn active_id(&self) -> Option<SessionId> {
        self.session().map(|s| s.id)
    }

    /// Quatre ordinateurs sont déjà en session : « Se connecter » est inactif. Les sessions finies sur une
    /// erreur, dont le message attend « Fermer », ne comptent pas.
    pub fn sessions_full(&self) -> bool {
        self.running_sessions() >= MAX_SESSIONS
    }

    /// Un identifiant pour la session qui va s'ouvrir.
    pub fn new_session_id(&mut self) -> SessionId {
        let id = self.next_session;
        self.next_session += 1;
        id
    }

    /// Une session de plus : elle est ajoutée à la fin (ordre d'ouverture) et devient active.
    pub fn open_session(&mut self, ui: SessionUi) {
        let id = ui.id;
        self.sessions.push(ui);
        self.activate_session(id);
    }

    /// Les captures d'écran et les essais : cette session seule, et active (ou aucune).
    #[cfg(any(test, not(feature = "device")))]
    pub fn set_session(&mut self, ui: Option<SessionUi>) {
        self.sessions.clear();
        self.history.clear();
        self.active = None;
        if let Some(ui) = ui {
            self.open_session(ui);
        }
    }

    /// La session `id` devient la session active (sa fenêtre est au premier plan). Rend vrai
    /// si la session active a changé. La barre de celle qu'on quitte se referme ; un écran
    /// ouvert par-dessus la session (les manettes) revient à la session.
    pub fn activate_session(&mut self, id: SessionId) -> bool {
        if self.session_by(id).is_none() || self.active == Some(id) {
            return false;
        }
        if let Some(prev) = self.session_mut() {
            prev.bar = false;
            prev.bar_menu = None;
        }
        self.active = Some(id);
        self.history.retain(|h| *h != id);
        self.history.push(id);
        if self.screen != Screen::Session {
            self.screen = Screen::Session;
            self.back_to = Screen::Home;
        }
        self.focus = Target::Menu(MenuItem::Resume);
        true
    }

    /// La session `id` est finie et sa fenêtre fermée : elle sort de la liste. Si c'était
    /// l'active, la dernière qui l'a été reprend la main (sinon la première). Rend vrai si la
    /// session active a changé.
    pub fn close_session(&mut self, id: SessionId) -> bool {
        self.sessions.retain(|s| s.id != id);
        self.history.retain(|h| *h != id);
        if self.active.is_some_and(|a| self.session_by(a).is_some()) {
            return false;
        }
        self.active = self.history.last().copied().or_else(|| self.sessions.first().map(|s| s.id));
        if self.active.is_some() && self.screen != Screen::Session {
            self.screen = Screen::Session;
            self.back_to = Screen::Home;
        }
        true
    }

    /// L'écran virtuel de la Station de cet ordinateur est utilisable : pilote en
    /// place, déclenchement actif (`virtual_display.available` de `GET
    /// /api/stream/info`) ; inconnu tant qu'elle n'a pas répondu : oui.
    pub fn virtual_display_available(&self, h: &Host) -> bool {
        self.live.get(&h.id).and_then(|l| l.virtual_display) != Some(false)
    }

    /// L'écran virtuel compte pour cette session : demandé (réglage de l'ordinateur)
    /// **et** utilisable sur la Station, la règle du cœur (`Screens::choice`).
    pub fn virtual_display_usable(&self, h: &Host) -> bool {
        h.settings.virtual_display && self.virtual_display_available(h)
    }

    /// Les coupures ont changé : à enregistrer.
    pub fn keep_cuts(&mut self) -> bool {
        let Some(cuts) = self.cuts_changed.lock().unwrap_or_else(|e| e.into_inner()).take() else { return false };
        self.store.app.upscale_cuts = cuts;
        true
    }

    pub fn new(store: Store, layout: Layout) -> Self {
        let cuts_changed: Arc<Mutex<Option<Vec<String>>>> = Arc::default();
        let to = cuts_changed.clone();
        Self {
            near: kybernow_ui::near::Center::with_given(&store.app.near),
            cuts: Arc::new(Cuts::new(store.app.upscale_cuts.iter().cloned(), move |c| *to.lock().unwrap_or_else(|e| e.into_inner()) = Some(c))),
            cuts_changed,
            store,
            layout,
            screen: if layout.console() { Screen::Launch } else { Screen::Home },
            focus: Target::Connect,
            hits: Vec::new(),
            pointer: None,
            keyboard_focus: layout.console(),
            live: HashMap::new(),
            desks: HashMap::new(),
            images: HashMap::new(),
            image_is_last: HashMap::new(),
            found: Vec::new(),
            machine: Machine::default(),
            screen_hdr: None,
            net: NetInfo::default(),
            pads: Vec::new(),
            mics: Vec::new(),
            add: AddState { claimed: None,
                step: AddStep::Code,
                code: String::new(),
                asked: Vec::new(),
                only: None,
                verified: None,
                name: String::new(),
                declined: false,
                expired: false,
                differs: false, away: Default::default(),
                link: String::new(),
                address: String::new(),
                mac: String::new(),
                message: None,
                busy: false,
                started: Instant::now(),
            },
            section: 0,
            settings_global: false,
            scroll: 0.0,
            settings_view: std::cell::Cell::new(SettingsView::default()),
            pad_selected: 0,
            sessions: Vec::new(),
            active: None,
            history: Vec::new(),
            next_session: 1,
            toast: None,
            clap: false,
            by_pad: false,
            version: env!("CARGO_PKG_VERSION"),
            update: UpdateState::Unknown,
            back_to: Screen::Home,
            launched: Instant::now(),
            screen_since: Instant::now(),
            fullscreen: false,
            maximized: false,
            desk_contrast: false,
            desk_text: 1.0,
            reduce_motion: false,
            device_name: String::new(),
            os: None,
            desk_light: false,
            setup: SetupState::default(),
            device_section: 0,
            os_update: OsUpdate::default(),
            os_loading: None,
            standby: false,
            confirm: None,
            autotest: None,
            journal: None,
            journal_preparing: false,
            journal_id: 0,
            admin_code: None,
            settings_page: "",
            titles: HashMap::new(),
            shelves: HashMap::new(),
            title_notes: HashMap::new(),
            title_wanted: None,
            reread: None,
            near_leaves: None,
            near_reads: false,
            near_hidden: false,
            near_paths: HashMap::new(),
            shortcuts_scroll: 0.0,
            shortcuts_view: Default::default(),
            keyboard_used: false,
            autotest_attempt: 0,
            autotest_back: None,
            autotest_pending: None,
            station_op: None,
            station_origin: Default::default(),
            station_notice: None,
            waking: None,
            wake_note: None,
            watch_pending: None,
            opening: None,
            screens_plan: ScreensPlan::default(),
            join: JoinState::new(),
            lend_home_busy: false,
            lend_home_error: None,
            lend_home_answer: false,
            lend_asked: 0,
            lend_refused: Default::default(),
            lend_live: HashMap::new(),
            borrow: BorrowUi::default(),
            lend_passwords: HashMap::new(),
            friend: FriendForm::default(),
            invitation: InvitationForm::default(),
            pending_link: None,
            ps: crate::ps::PsUi::default(),
            accounts: crate::accounts::AccountsUi::default(),
            welcome: crate::welcome::WelcomeUi::default(),
        }
    }

    /// Un lien `kybernow://` ouvert avec l'app (son lancement, ou l'app déjà ouverte qui le reçoit) : un lien
    /// d'invitation ouvre l'ajout « Avec un compte d'ami » (identifiant rempli, titre « {hôte} vous prête son
    /// ordinateur. ») ; un lien de partage, « Rejoindre un partage » (code rempli) ; un lien d'invitation illisible le
    /// dit en avis. Pendant une session (ou le lancement), il attend que l'app revienne à ses écrans.
    pub fn open_link(&mut self, link: LinkUi) -> Vec<Action> {
        self.pending_link = Some(link);
        self.poll_link()
    }

    /// Le lien en attente s'ouvre si l'app est sur ses écrans, sans session ni premier démarrage.
    pub fn poll_link(&mut self) -> Vec<Action> {
        // Le retour de la page du relais n'attend pas : le code qu'il porte ne vaut que 5 minutes.
        if let Some(LinkUi::Account(url)) = &self.pending_link {
            let url = url.clone();
            self.pending_link = None;
            return vec![Action::AccountCallback(url)];
        }
        // Le test Auto, « Hors de chez vous ? » et l'avis de mise à jour des Stations prennent la navigation : le lien
        // attend qu'ils soient fermés (sinon il s'ouvre sous eux et la saisie part dans le vide, LINAPP-22).
        let ready = self.sessions.is_empty() && !self.setup.active && self.confirm.is_none() && self.autotest.is_none() && self.welcome.away.is_none() && self.station_notice.is_none() && matches!(self.screen, Screen::Home | Screen::Add | Screen::Join | Screen::Settings | Screen::Gamepads | Screen::Account | Screen::Welcome);
        if !ready {
            return Vec::new();
        }
        let Some(link) = self.pending_link.take() else { return Vec::new() };
        // La connexion qui attendait les réglages du compte cède la place.
        self.opening = None;
        match link {
            LinkUi::BadInvite => {
                self.toast(tr("Ce lien d'invitation est illisible.", "This invitation link can't be read."));
                Vec::new()
            }
            LinkUi::Account(url) => vec![Action::AccountCallback(url)],
            LinkUi::Admin { address, port, fingerprint } => {
                let mut acts = if self.screen == Screen::Add { vec![Action::StopPairing] } else { Vec::new() };
                acts.extend(self.activate(Target::AddByAddress).into_iter().filter(|a| !matches!(a, Action::OpenKeyboard(_))));
                (self.add.address, self.add.busy, self.add.differs) = (format!("{}:{port}", kybernow_rules::address::host_for_url(&address)), false, false);
                self.add.claimed = fingerprint.map(|f| (address, port, f));
                acts
            }
            LinkUi::Invite(mut inv) => {
                // Une demande d'ajout en cours s'arrête : son code ne reste pas montré là-bas.
                let stop = (self.screen == Screen::Add).then_some(Action::StopPairing);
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
                stop.into_iter().chain([Action::TextInput]).collect()
            }
            LinkUi::Join(link) => {
                // Une recherche en cours (ou une attente de l'hôte) est abandonnée, comme au retour de l'écran.
                let acts: Vec<Action> = if self.screen == Screen::Join && self.join.waiting { vec![if self.join.lending { Action::BorrowCancel } else { Action::JoinCancel }] } else { Vec::new() };
                let mut acts = acts;
                if self.screen == Screen::Add { acts.push(Action::StopPairing) }
                acts.extend(self.start_join());
                self.join.code = link.code.clone();
                self.join.link = Some(link);
                if self.join.ready() {
                    self.focus = if self.layout.console() { Target::JoinGo } else { Target::JoinName };
                    self.join.field = JoinField::Name;
                }
                acts
            }
        }
    }

    /// Le thème de l'app : celui choisi dans ses réglages, sinon celui du bureau.
    pub fn light(&self) -> bool {
        match self.store.app.appearance.as_str() { "light" => true, "dark" => false, _ => self.desk_light }
    }

    /// KyberNow Link OS.
    pub fn is_os(&self) -> bool {
        self.os.is_some()
    }

    /// Sur l'OS : le premier démarrage, depuis sa première étape.
    pub fn start_setup(&mut self) {
        self.setup = SetupState { active: true, lang: if crate::i18n::english() { 0 } else { 1 }, ..SetupState::default() };
        self.go(Screen::Setup);
    }

    /// Un écran du premier démarrage seul (Manette, Réseau), depuis les réglages de l'appareil.
    pub fn open_setup_step(&mut self, step: SetupStep) {
        self.setup.active = false;
        self.setup.step = step;
        self.setup.wifi_pick = None;
        self.setup.password.clear();
        self.setup.net_message = None;
        self.back_to = Screen::Device;
        self.go(Screen::Setup);
    }

    pub fn open_device_settings(&mut self, from: Screen) {
        self.back_to = from;
        self.scroll = 0.0;
        self.go(Screen::Device);
    }

    /// Les rubriques des réglages de l'appareil.
    pub fn device_section(&self) -> Section {
        OS_SECTIONS[self.device_section.min(OS_SECTIONS.len() - 1)]
    }

    /// L'ordinateur choisi sur l'accueil.
    pub fn selected(&self) -> Option<&Host> {
        let id = self.store.selected.as_deref();
        // Un ordinateur emprunté ou une console choisis : pas d'ordinateur appairé (l'accueil montre leur carte).
        if self.selected_borrowed().is_some() || self.selected_console().is_some() {
            return None;
        }
        id.and_then(|id| self.store.host(id)).or_else(|| self.store.hosts.first())
    }

    pub fn selected_index(&self) -> Option<usize> {
        let id = self.selected()?.id.clone();
        self.store.hosts.iter().position(|h| h.id == id)
    }

    /// Les Stations trouvées qui ne sont pas déjà ajoutées.
    pub fn new_found(&self) -> Vec<&Found> {
        // Un ordinateur d'un compte annoncé sur le réseau est déjà là : même empreinte d'Admin.
        let of_account = |f: &Found| self.store.account_hosts.iter().filter_map(|a| self.store.host(&a.id)).any(|h| fingerprint::same_opt(h.fingerprint.as_deref(), f.fingerprint.as_deref()));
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
        if !self.settings_global && self.selected_console().is_some() {
            return self.ps_sections();
        }
        if self.settings_global {
            &APP_SECTIONS
        } else if self.selected_titles().is_empty() {
            &HOST_SECTIONS
        } else {
            &crate::titles::SECTIONS
        }
    }

    pub fn current_section(&self) -> Section {
        let s = self.sections();
        s[self.section.min(s.len() - 1)]
    }

    /// La première rubrique de la colonne du bureau : le profil y est une
    /// rangée de boutons à part, les réglages commencent à Image.
    pub fn first_desktop_section(&self) -> usize {
        if self.layout == Layout::Desktop && !self.settings_global && self.selected_console().is_none() { 1 } else { 0 }
    }

    pub fn open_settings(&mut self, global: bool, from: Screen) {
        self.settings_global = global;
        self.settings_page = "";
        self.section = self.first_desktop_section();
        self.scroll = 0.0;
        self.back_to = from;
        self.confirm = None;
        // Un redémarrage fini (ou raté) ne se raconte plus en rouvrant les réglages.
        if self.station_op.as_ref().is_some_and(|o| !o.busy()) {
            self.station_op = None;
        }
        self.go(Screen::Settings);
    }

    /// Ouvre une rubrique des réglages de l'ordinateur choisi.
    pub fn open_host_section(&mut self, section: Section, from: Screen) {
        self.open_settings(false, from);
        self.settings_page = crate::crystal_settings::page_of(section);
        if let Some(i) = self.sections().iter().position(|s| *s == section) {
            self.section = i;
            self.focus = Target::Section(i);
            if self.layout == Layout::Desktop {
                self.focus = self.first_setting().map(Target::Setting).unwrap_or(Target::Back);
            }
        }
    }

    /// Ouvre une rubrique des réglages de l'app.
    pub fn open_app_section(&mut self, section: Section) {
        self.open_settings(true, Screen::Home);
        self.settings_page = crate::crystal_settings::page_of(section);
        if let Some(i) = APP_SECTIONS.iter().position(|s| *s == section) {
            self.section = i;
        }
    }

    pub fn toast(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now()));
    }

    pub fn go(&mut self, screen: Screen) {
        self.screen = screen;
        self.accounts.menu = false;
        self.screen_since = Instant::now();
        self.focus = match screen {
            Screen::Launch | Screen::Home if self.selected_borrowed().is_some() => Target::Borrow,
            Screen::Launch | Screen::Home if self.selected_console().is_some() => Target::PsPlay,
            Screen::Launch | Screen::Home => {
                if self.store.hosts.is_empty() {
                    // Sans ordinateur : « Connecter un compte » d'abord (sur Link OS, l'ajout reste le premier pas).
                    if !self.new_found().is_empty() {
                        Target::Found(0)
                    } else if self.store.borrowed.is_empty() && self.store.ps_consoles.is_empty() {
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
                AddStep::List | AddStep::Link | AddStep::Added(_) => Target::Back,
                AddStep::Address | AddStep::Mac => Target::KeyOk,
                AddStep::Verify { .. } | AddStep::FriendVerify { .. } | AddStep::InviteVerify { .. } | AddStep::AwayVerify { .. } => Target::VerifyOk,
                AddStep::Access { .. } => Target::Back,
                AddStep::Friend => match (self.layout.console(), self.friend.field) {
                    (false, FriendField::Login) => Target::FriendLogin,
                    (false, FriendField::Password) => Target::FriendPassword,
                    (true, _) => Target::Key('q'),
                },
                AddStep::Invitation => {
                    if self.layout.console() { Target::Key('1') } else { Target::InvitationPassword }
                }
                AddStep::Ps(ref step) => {
                    use crate::ps::PsStep;
                    match step {
                        PsStep::Tab => {
                            if self.store.ps_accounts.is_empty() { Target::PsAddAccount } else if self.ps.found.is_empty() { Target::PsReceive } else { Target::PsTabFound(0) }
                        }
                        PsStep::WhichAccount { .. } => Target::PsWhich(0),
                        PsStep::Account { .. } => {
                            if self.layout == Layout::Desktop { Target::PsSignIn } else { Target::PsReceive }
                        }
                        PsStep::Receive => Target::Back,
                        _ if self.layout.console() => Target::Key('1'),
                        _ => Target::PsField(0),
                    }
                }
            },
            Screen::Join => match (self.layout.console(), self.join.field) {
                (false, JoinField::Code) => Target::JoinCode,
                (false, JoinField::Name) => Target::JoinName,
                (true, JoinField::Code) => Target::Key('1'),
                (true, JoinField::Name) => Target::Key('q'),
            },
            Screen::Settings => {
                if self.layout == Layout::Desktop {
                    self.first_setting().map(Target::Setting).unwrap_or(Target::Back)
                } else {
                    Target::Section(self.section)
                }
            }
            Screen::Gamepads => Target::Pad(self.pad_selected.min(self.pads.len().saturating_sub(1))),
            Screen::Session => Target::Menu(MenuItem::Resume),
            Screen::Setup => match self.setup.step {
                SetupStep::Controller => Target::SetupContinue,
                SetupStep::Language => Target::SetupLang(self.setup.lang),
                SetupStep::Network => {
                    if self.setup.wifi_pick.is_some() {
                        Target::KeyOk
                    } else if self.net.kind == NetKind::Ethernet {
                        Target::SetupContinue
                    } else if self.setup.wifi.is_empty() {
                        Target::SetupRescan
                    } else {
                        Target::SetupWifi(0)
                    }
                }
                SetupStep::Usage => Target::SetupUsage(self.setup.usage),
                SetupStep::Computer => Target::SetupContinue,
            },
            Screen::Device => Target::DeviceSection(self.device_section),
            Screen::Standby => Target::Back,
            Screen::Account => self.account_focus(),
            Screen::Welcome => self.welcome_focus(),
        };
    }

    fn first_setting(&self) -> Option<Setting> {
        self.rows(self.current_section()).into_iter().find(|r| r.enabled && !matches!(r.kind, RowKind::Info(_))).map(|r| r.setting)
    }

    fn first_device_setting(&self) -> Option<Setting> {
        let s = self.device_section();
        if s == Section::OsUpdate {
            return Some(if self.os.as_ref().is_some_and(|o| !o.pending.is_empty()) || matches!(self.update, UpdateState::Available { .. }) { Setting::OsUpdateApply } else { Setting::OsAutoUpdate });
        }
        self.rows(s).into_iter().find(|r| r.enabled && !matches!(r.kind, RowKind::Info(_))).map(|r| r.setting)
    }

    /// Le focus est sur une valeur au choix ou un interrupteur (‹ › les changent).
    fn focus_adjustable(&self) -> bool {
        let Target::Setting(s) = self.focus else { return false };
        if s == Setting::OsAutoUpdate {
            return true;
        }
        self.sections_open_first().into_iter().flat_map(|sec| self.rows(sec)).any(|r| r.setting == s && matches!(r.kind, RowKind::Choice { .. } | RowKind::Toggle(_)))
    }

    /// Les rubriques où chercher un réglage, celle qui est ouverte d'abord : un ‹ › n'y reconstruit d'habitude que
    /// ses lignes (la recherche s'arrête au premier trouvé), plus celles de toutes les rubriques (LINAPP-36).
    fn sections_open_first(&self) -> Vec<Section> {
        let (secs, open): (&[Section], Section) = if self.screen == Screen::Device {
            (&OS_SECTIONS, OS_SECTIONS[self.device_section.min(OS_SECTIONS.len() - 1)])
        } else {
            (self.sections(), self.current_section())
        };
        std::iter::once(open).chain(secs.iter().copied().filter(|s| *s != open)).collect()
    }

    /// Choisit un profil pour un ordinateur : ce qui s'en écartait (format,
    /// débit, 4:4:4 en Jeu, transport fiable hors Bureau) revient au profil.
    pub fn set_profile(&mut self, id: &str, p: Profile) {
        if let Some(h) = self.store.host_mut(id) {
            h.settings.pick_profile(p);
        }
        if p == Profile::Auto {
            self.apply_auto_mode(id);
        }
    }

    /// Un profil choisi hors session (accueil, réglages, L1/R1) : Auto sans test gardé pour cet ordinateur ouvre le
    /// panneau du test (le profil d'avant reste jusqu'à « Appliquer ») ; avec un test gardé, ses réglages tout de suite.
    pub fn choose_profile(&mut self, id: &str, p: Profile) -> Vec<Action> {
        if p == Profile::Auto && self.store.host(id).is_some_and(|h| h.settings.auto_view().is_none()) {
            return self.open_autotest(id);
        }
        self.set_profile(id, p);
        vec![Action::Save]
    }

    // MARK: - Profil Auto

    /// Le réseau du moment, tel que le test le garde (docs/profil-auto.md) : « Ethernet », le nom du Wi-Fi (« Wi-Fi »
    /// sans NetworkManager) ; `None` : pas de réseau connu.
    pub fn network_name(&self) -> Option<String> {
        match self.net.kind {
            NetKind::Ethernet => Some("Ethernet".into()),
            NetKind::Wifi => Some(self.net.ssid.clone().unwrap_or_else(|| "Wi-Fi".into())),
            NetKind::Unknown => None,
        }
    }

    /// Ouvre le panneau du test pour cet ordinateur et lance le test (« Refaire le test » aussi). En session, le test
    /// attend la fin de la session (il mesurerait le réseau et le décodeur occupés par l'image).
    pub fn open_autotest(&mut self, id: &str) -> Vec<Action> {
        let Some(name) = self.store.host(id).map(|h| h.name.clone()) else { return Vec::new() };
        if self.sessions.iter().any(Self::counts) {
            self.autotest_pending = Some(id.to_string());
            self.toast(autotest_later_notice());
            return Vec::new();
        }
        self.autotest_attempt += 1;
        let attempt = self.autotest_attempt;
        if self.autotest.is_none() {
            self.autotest_back = Some(self.focus);
        }
        self.autotest = Some(crate::autotest::Panel { host: id.to_string(), name, attempt, state: crate::autotest::State::Running(crate::autotest::waiting_steps()) });
        self.focus = Target::AutoCancel;
        vec![Action::AutoTest { host: id.to_string(), attempt }]
    }

    /// Une session compte pour l'attente du test : en cours (pas finie sur une erreur).
    fn counts(s: &SessionUi) -> bool {
        s.running()
    }

    /// Le test demandé pendant une session s'ouvre quand l'app revient à l'accueil ou aux réglages, sans session.
    pub fn poll_autotest(&mut self) -> Vec<Action> {
        let ready = !self.sessions.iter().any(Self::counts) && self.confirm.is_none() && self.autotest.is_none() && matches!(self.screen, Screen::Home | Screen::Settings);
        if !ready {
            return Vec::new();
        }
        let Some(id) = self.autotest_pending.take() else { return Vec::new() };
        self.open_autotest(&id)
    }

    /// L'avancement du test (les étapes, déjà traduites par le cœur).
    pub fn autotest_progress(&mut self, attempt: u32, steps: Vec<crate::autotest::Step>) {
        if let Some(p) = self.autotest.as_mut().filter(|p| p.attempt == attempt && matches!(p.state, crate::autotest::State::Running(_))) {
            p.state = crate::autotest::State::Running(steps);
        }
    }

    /// La fin du test : « Réglages proposés » (focus sur « Appliquer »), ou l'échec (focus sur « Réessayer »).
    /// `Ok` : les choix, le résultat (JSON d'`AutoResult`) et le plafond de l'encodeur à garder si l'on applique.
    pub fn autotest_done(&mut self, attempt: u32, result: Result<(Vec<crate::autotest::Choice>, serde_json::Value, Option<u32>), String>) {
        let Some(p) = self.autotest.as_mut().filter(|p| p.attempt == attempt) else { return };
        match result {
            Ok((choices, result, encoder_max)) => {
                p.state = crate::autotest::State::Done { choices, result, encoder_max };
                self.focus = Target::AutoApply;
            }
            Err(e) => {
                p.state = crate::autotest::State::Failed(e);
                self.focus = Target::AutoRetry;
            }
        }
    }

    /// Ferme le panneau du test ; le focus revient sur ce qui l'a ouvert.
    fn close_autotest(&mut self) {
        self.autotest = None;
        if let Some(t) = self.autotest_back.take() {
            self.focus = t;
        }
    }

    /// « Appliquer » : le résultat gardé pour cet ordinateur, Auto devient son profil avec ces réglages (et la
    /// définition et la fréquence choisies). Le plafond de l'encodeur ne change qu'ici, avec un nouveau résultat :
    /// remettre Auto avec le résultat déjà gardé (`set_profile`) n'y touche pas (celui d'une session est plus récent).
    fn autotest_apply(&mut self) -> Vec<Action> {
        let Some(p) = self.autotest.clone() else { return Vec::new() };
        let crate::autotest::State::Done { result, encoder_max, .. } = p.state else { return Vec::new() };
        if let Some(h) = self.store.host_mut(&p.host) {
            h.settings.auto = Some(result);
            h.settings.encoder_max = encoder_max;
        }
        self.set_profile(&p.host, Profile::Auto);
        self.close_autotest();
        vec![Action::Save]
    }

    /// La définition et la fréquence du test gardé, posées dans les réglages de l'ordinateur : « Comme cet écran »
    /// quand c'est celle de l'écran, sinon la hauteur et la fréquence choisies (la plus proche des valeurs proposées).
    fn apply_auto_mode(&mut self, id: &str) {
        let (display, refresh) = (self.machine.display, self.machine.refresh);
        let Some(h) = self.store.host_mut(id) else { return };
        let Some(a) = h.settings.auto_view() else { return };
        if a.height > 0 {
            h.settings.set_size(0, if a.height >= display.1 { 0 } else { [2160u32, 1440, 1080, 800, 720].into_iter().find(|r| *r <= a.height).unwrap_or(720) });
        }
        if a.refresh > 0 {
            h.settings.fps = if a.refresh >= refresh { 0 } else { [144u32, 120, 90, 60, 30].into_iter().find(|f| *f <= a.refresh).unwrap_or(30) };
        }
    }

    /// L'encodeur de l'ordinateur a refusé l'image au départ (`Notice::EncoderCeiling` du cœur) : le débit où la
    /// session a dû redescendre devient le plafond de cet ordinateur (gardé, renvoyé aux sessions suivantes). Rien à
    /// l'écran. `true` : le plafond a changé (à enregistrer). Un ordinateur emprunté ou d'un partage n'a pas de
    /// réglages ici : rien.
    pub fn encoder_ceiling(&mut self, id: SessionId, mbps: u32) -> bool {
        let Some(host) = self.session_by(id).map(|s| s.host.clone()) else { return false };
        let Some(h) = self.store.host_mut(&host) else { return false };
        if h.settings.encoder_max == Some(mbps) {
            return false;
        }
        log::info!("{} : plafond de l'encodeur {mbps} Mbit/s par écran", h.name);
        h.settings.encoder_max = Some(mbps);
        true
    }

    /// Le début d'une session en profil Auto : son réseau (le relais, ou celui de cet appareil) comparé à celui du
    /// test ; différent, le bandeau « Autre réseau que celui du test » (une fois par session, 8 s ou la croix).
    pub fn auto_network_check(&mut self, id: SessionId) {
        let network = self.network_name();
        let Some(s) = self.sessions.iter().find(|s| s.id == id) else { return };
        if s.auto_checked || s.visitor() || s.profile != Profile::Auto {
            return;
        }
        let current = if s.via_relay() { Some("relay".to_string()) } else { network };
        let other = self.store.host(&s.host).and_then(|h| h.settings.auto_view()).is_some_and(|a| !a.same_network(current.as_deref()));
        let Some(s) = self.session_by_mut(id) else { return };
        s.auto_checked = true;
        if other {
            s.auto_banner = Some(Instant::now());
        }
    }

    /// L'adresse MAC de l'ordinateur est en cours de saisie.
    pub fn typing_mac(&self) -> bool {
        self.screen == Screen::Add && self.add.step == AddStep::Mac
    }

    /// Le mot de passe d'un réseau Wi-Fi est en cours de saisie.
    pub fn typing_password(&self) -> bool {
        self.screen == Screen::Setup && self.setup.step == SetupStep::Network && self.setup.wifi_pick.is_some()
    }

    /// « Rejoindre un partage » : le code ou le prénom est en cours de saisie.
    pub fn typing_join(&self) -> bool {
        self.screen == Screen::Join
    }

    /// « Avec un compte d'ami » : l'identifiant ou le mot de passe est en cours de saisie.
    pub fn typing_friend(&self) -> bool {
        self.screen == Screen::Add && self.add.step == AddStep::Friend
    }

    /// Invitations : le mot de passe de « Ajouter {ordinateur} » est en cours de saisie.
    pub fn typing_invitation(&self) -> bool {
        self.screen == Screen::Add && self.add.step == AddStep::Invitation
    }

    /// L'ordinateur emprunté choisi sur l'accueil (`Store::selected` désigne un ordinateur appairé, ou emprunté).
    pub fn selected_borrowed(&self) -> Option<&crate::model::Borrowed> {
        self.store.selected.as_deref().and_then(|id| self.store.borrowed(id))
    }

    /// Les ordinateurs de l'accueil, dans l'ordre de la rangée : appairés, puis empruntés.
    fn home_ids(&self) -> Vec<String> {
        self.store.hosts.iter().map(|h| h.id.clone()).chain(self.store.borrowed.iter().map(|b| b.id.clone())).chain(self.store.ps_consoles.iter().map(|c| format!("{}{}", crate::ps::SELECTED, c.host_id))).collect()
    }

    /// L'étape suivante du premier démarrage (ou la fin de l'étape seule).
    fn setup_next(&mut self) -> Vec<Action> {
        let mut acts = Vec::new();
        if !self.setup.active {
            if self.setup.step == SetupStep::Controller {
                acts.push(Action::Os(OsAction::BtListen(false)));
            }
            self.open_device_settings(Screen::Home);
            return acts;
        }
        match self.setup.step {
            SetupStep::Controller => {
                acts.push(Action::Os(OsAction::BtListen(false)));
                self.setup.step = SetupStep::Language;
            }
            SetupStep::Language => {
                self.store.app.language = if self.setup.lang == 0 { "en".into() } else { "fr".into() };
                acts.push(Action::Language);
                // Le pays : le Wi-Fi, l'heure et le clavier le suivent.
                acts.extend(self.set_country(self.setup.country.code, self.setup.zone));
                acts.push(Action::Save);
                self.setup.step = SetupStep::Network;
                if self.net.kind != NetKind::Ethernet {
                    self.setup.wifi_scanning = true;
                    acts.push(Action::Os(OsAction::WifiScan));
                }
            }
            SetupStep::Network => {
                self.setup.wifi_pick = None;
                self.setup.step = SetupStep::Usage;
            }
            SetupStep::Usage => {
                self.store.app.interface = if self.setup.usage == 0 { "tv".into() } else { "desktop".into() };
                acts.push(Action::Save);
                // L'ordinateur : ceux du réseau, puis le code à comparer pour celui que l'on choisit.
                self.setup.step = SetupStep::Computer;
                self.go(Screen::Setup);
                acts.extend(self.setup_ask_code());
                return acts;
            }
            SetupStep::Computer => {
                return self.finish_setup();
            }
        }
        self.go(Screen::Setup);
        acts
    }

    /// Le code du compte, demandé en arrivant sur la dernière étape ; sans réseau, rien à demander.
    pub fn setup_ask_code(&mut self) -> Vec<Action> {
        if self.net.kind == NetKind::Unknown || self.has_accounts() { return Vec::new() }
        let relay = self.last_relay().unwrap_or_default().to_string();
        self.accounts.flow = crate::accounts::AccountFlow { attempt: self.accounts.flow.attempt + 1, back_to: Some(Screen::Setup), ..Default::default() };
        self.account_start(relay, false)
    }

    /// Fin du premier démarrage : l'usage choisi s'applique, l'accueil.
    pub fn finish_setup(&mut self) -> Vec<Action> {
        self.setup.active = false;
        self.store.app.os_setup_done = true;
        self.home_or_welcome();
        vec![Action::Save, Action::Interface, Action::Os(OsAction::SetupDone), Action::StopPairing, Action::AccountCancel]
    }

    /// Fin du lancement animé : l'accueil prend la main (ou, la première fois, l'accueil en trois écrans).
    pub fn launch_done(&mut self) {
        if self.screen == Screen::Launch {
            if self.is_os() && !self.store.app.os_setup_done {
                self.start_setup();
            } else {
                self.home_or_welcome();
            }
        }
    }

    /// Souris déplacée : le focus suit ce qu'elle survole.
    pub fn pointer_moved(&mut self, x: f32, y: f32) -> bool {
        let changed = self.pointer != Some((x, y));
        self.pointer = Some((x, y));
        if self.layout == Layout::Desktop {
            self.keyboard_focus = false;
        }
        if let Some((t, _)) = self.hits.iter().rev().find(|(t, r)| r.contains(x, y) && !self.under_settings_title(t, r))
            && self.focus != *t
        {
            self.focus = *t;
            return true;
        }
        changed
    }

    /// Clic : choisit ce qui est dessous.
    pub fn pointer_click(&mut self, x: f32, y: f32) -> Vec<Action> {
        if let Some((t, _)) = self.hits.iter().rev().find(|(t, r)| r.contains(x, y) && !self.under_settings_title(t, r)).copied() {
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
            return Vec::new();
        }
        // Un clic hors de la barre ferme son menu.
        if let Some(s) = self.session_mut() {
            s.bar_menu = None;
        }
        Vec::new()
    }

    /// Molette (réglages du bureau) : entre le haut de la rubrique et sa fin.
    pub fn wheel(&mut self, dy: f32) {
        if self.shortcuts_open() {
            self.shortcuts_wheel(dy);
            return;
        }
        if self.screen == Screen::Settings {
            self.scroll = (self.scroll - dy * 48.0).min(self.settings_view.get().max).max(0.0);
        }
    }

    /// Un champ de la rubrique passé sous la barre de titre (réglages du bureau), sous l'en-tête ou la légende (à la
    /// manette) : ni survolé ni cliqué. Les boutons de la barre elle-même (Retour, Fermer…) restent actifs.
    fn under_settings_title(&self, t: &Target, r: &Rect) -> bool {
        let v = self.settings_view.get();
        self.screen == Screen::Settings
            && matches!(*t, Target::Setting(_) | Target::Choice(..))
            && r.x >= v.left
            && (r.y < v.top || r.y >= v.bottom)
    }

    /// Au clavier et à la manette, la rubrique défile jusqu'à l'élément qui a le focus.
    fn scroll_to_focus(&mut self) {
        if self.screen != Screen::Settings {
            return;
        }
        let v = self.settings_view.get();
        let Some(r) = self.hits.iter().find(|(t, _)| *t == self.focus).map(|(_, r)| *r).filter(|r| r.x >= v.left) else { return };
        let margin = 16.0;
        let mut s = self.scroll;
        if r.y < v.top + margin {
            s -= v.top + margin - r.y;
        } else if r.y + r.h > v.bottom - margin {
            s += r.y + r.h - (v.bottom - margin);
        }
        self.scroll = s.min(v.max).max(0.0);
    }

    /// Une touche de navigation.
    pub fn nav(&mut self, n: Nav) -> Vec<Action> {
        let actions = self.nav_inner(n);
        self.scroll_to_focus();
        actions
    }

    fn nav_inner(&mut self, n: Nav) -> Vec<Action> {
        self.keyboard_focus = true;
        if self.screen == Screen::Launch {
            if matches!(n, Nav::Ok | Nav::Back) {
                self.launch_done();
            }
            return Vec::new();
        }
        // Une confirmation ouverte : ses deux boutons, B l'annule.
        if self.confirm.is_some() {
            match n {
                Nav::Ok => {
                    let t = self.focus;
                    return self.activate(t);
                }
                Nav::Back => return self.activate(Target::ConfirmNo),
                Nav::Up | Nav::Down | Nav::Left | Nav::Right => self.move_focus(n),
                _ => {}
            }
            return Vec::new();
        }
        // La liste des raccourcis : le focus de ligne en ligne, B ou Échap la ferme.
        if let Some(acts) = self.shortcuts_nav(n) {
            return acts;
        }
        // « Hors de chez vous ? » : ses trois boutons, B vaut « Pas maintenant ».
        if let Some(acts) = self.welcome_nav(n) {
            return acts;
        }
        // Le menu du bouton du compte : ses lignes, B le ferme.
        if let Some(acts) = self.account_menu_nav(n) {
            return acts;
        }
        // L'avis « … a aussi une mise à jour » : ses boutons, B vaut « Plus tard ».
        if self.station_notice.is_some() && self.screen == Screen::Home {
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
        if self.screen == Screen::Home {
            let in_row = |t: Target| matches!(t, Target::Connect | Target::Chip(_) | Target::CustomChip | Target::HdrChip | Target::HostSettings | Target::Watch);
            // La rangée passée sur deux lignes (fenêtre étroite) : la flèche bas mène d'abord à sa seconde ligne.
            let cur = self.hits.iter().find(|(t, _)| *t == self.focus).map(|(_, r)| *r);
            let below = cur.is_some_and(|c| self.hits.iter().any(|(t, r)| in_row(*t) && r.y >= c.y + c.h));
            let row = in_row(self.focus) && !below;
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
        // L'écran Langue de Link OS : ‹ › changent le pays et le fuseau.
        if self.screen == Screen::Setup && matches!(self.focus, Target::SetupCountry | Target::SetupZone) && matches!(n, Nav::Left | Nav::Right) {
            let dir = if n == Nav::Left { -1 } else { 1 };
            return if self.focus == Target::SetupCountry { self.setup_country(dir) } else { self.setup_zone(dir) };
        }
        // Le panneau du journal : ses boutons, B le ferme.
        if let Some(step) = &self.journal {
            let two = step.downloadable().is_some();
            match n {
                Nav::Back => return self.close_journal(),
                Nav::Ok => return self.activate(if two && self.focus == Target::JournalDone { Target::JournalDone } else { Target::JournalButton }),
                Nav::Right if two => self.focus = Target::JournalDone,
                _ => self.focus = Target::JournalButton,
            }
            return Vec::new();
        }
        // Le panneau du test du profil Auto : ses boutons, B l'annule (le test s'arrête).
        if self.autotest.is_some() {
            match n {
                Nav::Ok => {
                    let t = self.focus;
                    return self.activate(t);
                }
                Nav::Back => return self.activate(Target::AutoCancel),
                Nav::Up | Nav::Down | Nav::Left | Nav::Right => self.move_focus(n),
                _ => {}
            }
            return Vec::new();
        }
        if let Some(acts) = self.ps_nav(n) {
            return acts;
        }
        if let Some(acts) = self.account_nav(n) {
            return acts;
        }
        match n {
            // « Rejoindre un partage » : Entrée dans un champ passe au suivant, ou rejoint quand tout est donné.
            Nav::Ok if self.screen == Screen::Join && matches!(self.focus, Target::JoinCode | Target::JoinName) => {
                if self.join.ready() {
                    return self.activate(Target::JoinGo);
                }
                let (field, focus) = if self.focus == Target::JoinCode { (JoinField::Name, Target::JoinName) } else { (JoinField::Code, Target::JoinCode) };
                self.join.field = field;
                self.focus = focus;
                Vec::new()
            }
            // « Avec un compte d'ami » : Entrée dans l'identifiant passe au mot de passe, dans le mot de passe ajoute.
            Nav::Ok if self.typing_friend() && matches!(self.focus, Target::FriendLogin | Target::FriendPassword) => {
                if self.focus == Target::FriendLogin && self.friend.editing.is_none() {
                    self.friend.field = FriendField::Password;
                    self.focus = Target::FriendPassword;
                    return Vec::new();
                }
                self.activate(Target::FriendGo)
            }
            // Invitations : Entrée dans le champ ajoute l'ordinateur.
            Nav::Ok if self.typing_invitation() && self.focus == Target::InvitationPassword => self.activate(Target::InvitationGo),
            Nav::Ok => {
                let t = self.focus;
                self.activate(t)
            }
            Nav::Back => self.back(),
            Nav::Join => {
                if self.screen == Screen::Home {
                    return self.activate(Target::JoinCard);
                }
                Vec::new()
            }
            Nav::Options => {
                if self.screen == Screen::Home && !self.store.hosts.is_empty() {
                    return self.activate(Target::HostSettings);
                }
                if self.screen == Screen::Add && self.add.step == AddStep::Code {
                    return self.activate(Target::AddByAddress);
                }
                Vec::new()
            }
            Nav::Add => {
                if self.screen == Screen::Home {
                    return self.activate(Target::AddCard);
                }
                Vec::new()
            }
            Nav::Menu => {
                if self.screen == Screen::Home {
                    // Sur l'OS, ☰ ouvre les réglages de l'appareil (la langue y est une rubrique).
                    if self.is_os() {
                        self.open_device_settings(Screen::Home);
                        return vec![Action::Os(OsAction::Status)];
                    }
                    return self.activate(Target::AppSettings);
                }
                Vec::new()
            }
            Nav::PrevTab | Nav::NextTab => {
                let dir = if n == Nav::NextTab { 1 } else { -1 };
                match self.screen {
                    Screen::Home => {
                        let Some(h) = self.selected().map(|h| (h.id.clone(), h.settings.profile)) else { return Vec::new() };
                        let i = Profile::ALL.iter().position(|p| *p == h.1).unwrap_or(0);
                        let p = Profile::ALL[cycle(i, Profile::ALL.len(), dir)];
                        self.choose_profile(&h.0, p)
                    }
                    Screen::Device => {
                        self.device_section = cycle(self.device_section, OS_SECTIONS.len(), dir);
                        self.scroll = 0.0;
                        self.focus = Target::DeviceSection(self.device_section);
                        Vec::new()
                    }
                    Screen::Settings => {
                        let first = self.first_desktop_section();
                        let n = self.sections().len() - first;
                        self.section = first + cycle(self.section.saturating_sub(first), n, dir);
                        self.scroll = 0.0;
                        self.focus = Target::Section(self.section);
                        Vec::new()
                    }
                    _ => Vec::new(),
                }
            }
            Nav::Char(c) => {
                if self.screen == Screen::Add && matches!(self.add.step, AddStep::Address | AddStep::Mac) || self.typing_password() || self.typing_join() || self.typing_friend() || self.typing_invitation() {
                    return self.activate(Target::Key(c));
                }
                Vec::new()
            }
            Nav::Erase => {
                if self.screen == Screen::Add && matches!(self.add.step, AddStep::Address | AddStep::Mac) || self.typing_password() || self.typing_join() || self.typing_friend() || self.typing_invitation() {
                    return self.activate(Target::KeyErase);
                }
                Vec::new()
            }
            // ‹ › changent une valeur ou un interrupteur ; sur un bouton, ils déplacent le focus.
            Nav::Left | Nav::Right if self.layout.console() && self.focus_adjustable() => {
                let Target::Setting(s) = self.focus else { return Vec::new() };
                self.adjust(s, if n == Nav::Right { 1 } else { -1 })
            }
            Nav::Left | Nav::Right if self.screen == Screen::Home && matches!(self.focus, Target::Connect | Target::Wake | Target::Retry | Target::Borrow | Target::TakeBack | Target::PsPlay | Target::PsRetry | Target::PsPair) && self.layout.console() && self.home_ids().len() > 1 => {
                // Accueil à la manette : ‹ › changent d'ordinateur (les ordinateurs empruntés à la suite).
                let ids = self.home_ids();
                let current = self.selected_borrowed().map(|b| b.id.clone()).or_else(|| self.selected().map(|h| h.id.clone())).or_else(|| self.selected_console().map(|c| format!("{}{}", crate::ps::SELECTED, c.host_id)));
                let i = current.and_then(|c| ids.iter().position(|id| *id == c)).unwrap_or(0);
                let j = cycle(i, ids.len(), if n == Nav::Right { 1 } else { -1 });
                self.store.selected = Some(ids[j].clone());
                self.ps.account_menu = false;
                self.focus = if self.selected_borrowed().is_some() {
                    Target::Borrow
                } else if self.selected_console().is_some() {
                    Target::PsPlay
                } else {
                    Target::Connect
                };
                vec![Action::Save]
            }
            _ => {
                self.move_focus(n);
                self.follow_join_field();
                Vec::new()
            }
        }
    }

    /// « Rejoindre un partage » : le champ que le focus atteint avec les flèches devient celui où l'on tape
    /// (au pavé, le pavé change : chiffres pour le code, lettres pour le prénom).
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
        match self.screen {
            Screen::Launch => {
                self.launch_done();
                Vec::new()
            }
            Screen::Home => {
                if self.layout.console() {
                    vec![Action::Quit]
                } else {
                    Vec::new()
                }
            }
            Screen::Add if matches!(self.add.step, AddStep::Ps(_)) => self.ps_back().unwrap_or_default(),
            Screen::Add => match self.add.step {
                // Le premier réglage d'un boîtier : la liste, puis l'étape d'avant.
                AddStep::Code if self.setup.active => {
                    self.go(Screen::Setup);
                    vec![Action::StopPairing]
                }
                AddStep::Code => {
                    self.add.step = AddStep::List;
                    self.go(Screen::Add);
                    vec![Action::StopPairing]
                }
                AddStep::List | AddStep::Added(_) => {
                    self.go(Screen::Home);
                    Vec::new()
                }
                AddStep::Mac => {
                    self.leave_mac();
                    Vec::new()
                }
                // Le compte d'ami : retour à l'ajout par code ; un mot de passe redemandé pour « Emprunter » : l'accueil.
                AddStep::Friend if self.friend.editing.is_some() || self.friend.invite.is_some() || self.setup.active => {
                    self.friend = FriendForm::default();
                    self.add.step = AddStep::Code;
                    if self.setup.active {
                        self.go(Screen::Add);
                        return Vec::new();
                    }
                    self.go(Screen::Home);
                    vec![Action::StopPairing]
                }
                // Invitations : retour à « Rejoindre un partage », le code toujours là.
                AddStep::Invitation | AddStep::InviteVerify { .. } => {
                    self.invitation_cancel();
                    Vec::new()
                }
                _ => {
                    if let AddStep::FriendVerify { .. } = self.add.step { self.friend = FriendForm::default() }
                    self.add.away = self.add.away.forgotten();
                    self.add.step = AddStep::List;
                    (self.add.message, self.add.busy, self.add.differs, self.friend.busy) = (None, false, false, false);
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
            Screen::Standby => {
                self.standby = false;
                self.go(Screen::Home);
                vec![Action::Os(OsAction::Standby(false))]
            }
            Screen::Setup => {
                // Un mot de passe en cours : revenir à la liste ; une étape seule : les réglages ;
                // le premier démarrage : l'étape précédente (la première ne recule pas).
                if self.setup.wifi_pick.is_some() {
                    self.setup.wifi_pick = None;
                    self.setup.net_message = None;
                    self.go(Screen::Setup);
                    return Vec::new();
                }
                if !self.setup.active {
                    let stop = if self.setup.step == SetupStep::Controller { vec![Action::Os(OsAction::BtListen(false))] } else { Vec::new() };
                    self.open_device_settings(Screen::Home);
                    return stop;
                }
                let i = SetupStep::ALL.iter().position(|s| *s == self.setup.step).unwrap_or(0);
                if i > 0 {
                    self.setup.step = SetupStep::ALL[i - 1];
                    let mut acts = Vec::new();
                    if self.setup.step == SetupStep::Controller {
                        acts.push(Action::Os(OsAction::BtListen(true)));
                    }
                    self.go(Screen::Setup);
                    return acts;
                }
                Vec::new()
            }
            Screen::Device => {
                if matches!(self.focus, Target::Setting(_) | Target::Choice(..)) {
                    self.focus = Target::DeviceSection(self.device_section);
                    return Vec::new();
                }
                let to = self.back_to;
                self.back_to = Screen::Home;
                if to == Screen::Session && self.session().is_some() {
                    self.screen = Screen::Session;
                    self.focus = Target::Menu(MenuItem::Resume);
                } else {
                    self.go(Screen::Home);
                }
                Vec::new()
            }
            Screen::Settings | Screen::Gamepads => {
                if self.screen == Screen::Settings && self.layout.console() && matches!(self.focus, Target::Setting(_) | Target::Choice(..)) {
                    self.focus = Target::Section(self.section);
                    return Vec::new();
                }
                let to = self.back_to;
                self.back_to = Screen::Home;
                if to == Screen::Session && self.session().is_some() {
                    self.screen = Screen::Session;
                    // Un invité à qui l'hôte a repris les manettes n'a plus la tuile : le focus revient sur « Reprendre ».
                    let pads = self.session().and_then(|s| s.role()).is_none_or(|r| r.pads());
                    self.focus = Target::Menu(if pads { MenuItem::Gamepads } else { MenuItem::Resume });
                } else if to == Screen::Settings && self.screen == Screen::Gamepads {
                    self.screen = Screen::Settings;
                    self.focus = Target::Setting(Setting::Pads);
                } else {
                    self.go(Screen::Home);
                }
                Vec::new()
            }
            Screen::Session => self.session_back(),
            Screen::Account => self.account_back(),
            Screen::Welcome => self.welcome_back(),
        }
    }

    /// Retour en session : ouvre ou ferme le menu.
    pub fn session_back(&mut self) -> Vec<Action> {
        let Some(s) = Self::active_in(&mut self.sessions, self.active) else { return Vec::new() };
        let id = s.id;
        match s.phase {
            Phase::Preparing | Phase::Connecting | Phase::StationRestarting | Phase::FirstImages => vec![Action::CancelConnect(id)],
            Phase::Ended { .. } => {
                // La session finie sur une erreur se ferme ; la dernière ramène l'accueil.
                self.close_session(id);
                if self.sessions.is_empty() {
                    self.go(Screen::Home);
                }
                Vec::new()
            }
            _ => {
                // La liste des raccourcis : ouverte depuis la tuile, B revient au menu ; sinon à l'image.
                if s.shortcuts {
                    s.shortcuts = false;
                    if s.menu {
                        self.focus = Target::Menu(MenuItem::Shortcuts);
                    }
                    return Vec::new();
                }
                if s.keys {
                    s.keys = false;
                    self.focus = Target::Menu(MenuItem::Keys);
                    return Vec::new();
                }
                // Le panneau du prêt se referme sur l'image, comme celui du partage.
                if s.lend_overlay() {
                    s.lend_panel = false;
                    if s.bar_menu == Some(BarMenu::Lend) {
                        s.bar_menu = None;
                    }
                    return Vec::new();
                }
                // Regarder : la liste des écrans (à la manette) revient au menu d'où elle s'ouvre.
                if s.watch_panel {
                    s.watch_panel = false;
                    s.menu = true;
                    self.focus = Target::Menu(MenuItem::Screen);
                    return Vec::new();
                }
                // Le panneau du partage se referme sur l'image (il s'ouvre depuis le menu, ou la barre).
                if s.share_overlay() {
                    // Le panneau de la qualité de l'image d'un invité (à la manette) revient au menu d'où il s'ouvre.
                    let quality = s.share_panel && s.guest.is_some();
                    s.share_panel = false;
                    if s.bar_menu == Some(BarMenu::Share) {
                        s.bar_menu = None;
                    }
                    if quality {
                        s.menu = true;
                        self.focus = Target::Menu(MenuItem::Quality);
                    }
                    return Vec::new();
                }
                // Un menu déroulant de la barre (Profil, Ordinateurs, Caméra, Touches…) se referme seul, la barre reste.
                if s.bar_menu.is_some() {
                    s.bar_menu = None;
                    return Vec::new();
                }
                s.menu = !s.menu;
                if s.menu {
                    self.focus = Target::Menu(MenuItem::Resume);
                    vec![Action::ReleaseAll(id)]
                } else {
                    Vec::new()
                }
            }
        }
    }

    /// Demande quelque chose aux commandes de cette session, dès que son image est là.
    pub fn ask(&mut self, id: SessionId, a: Ask) {
        if let Some(s) = self.session_by_mut(id).filter(|s| s.opened_at.is_some() && matches!(s.phase, Phase::Streaming | Phase::Reconnecting { .. })) {
            s.asks.push(a);
        }
    }

    pub fn activate(&mut self, t: Target) -> Vec<Action> {
        if let Some(acts) = self.shortcuts_activate(t) {
            return acts;
        }
        if let Some(acts) = self.welcome_activate(t) {
            return acts;
        }
        if let Some(acts) = self.account_activate(t) {
            return acts;
        }
        if let Some(acts) = self.ps_activate(t) {
            return acts;
        }
        match t {
            Target::Connect => {
                let Some(h) = self.selected() else { return Vec::new() };
                // L'ordinateur est prêté : le bouton principal est « Reprendre l'ordinateur ».
                if self.host_lent(&h.id) {
                    return self.activate(Target::TakeBack);
                }
                // Droit « Regarder » seul : le bouton principal est « Regarder ».
                if self.host_watch_only(&h.id) {
                    let id = h.id.clone();
                    return self.watch(&id);
                }
                let profile = h.settings.profile;
                vec![Action::Connect { host: h.id.clone(), profile }]
            }
            Target::Watch => {
                let Some(id) = self.selected().map(|h| h.id.clone()) else { return Vec::new() };
                self.watch(&id)
            }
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
                let c = Confirm::Remove { host: b.id.clone(), name: b.title() };
                self.open_confirm(c);
                Vec::new()
            }
            Target::AddFriend => {
                self.friend = FriendForm::default();
                self.add.step = AddStep::Friend;
                self.add.message = None;
                self.go(Screen::Add);
                vec![Action::TextInput]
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
            Target::BarGiveBack => self.give_back_ask(),
            Target::BarLend => self.lend_button(false),
            Target::BarRecord => self.recording_toggle(false),
            Target::LendDuration(i) => {
                if let Some(s) = self.session_mut() {
                    s.lend_duration = i.min(LEND_DURATIONS.len() - 1);
                }
                Vec::new()
            }
            Target::LendSteamPick(st) => {
                if let Some(s) = self.session_mut() {
                    s.lend_steam = st;
                }
                Vec::new()
            }
            Target::LendCreate => {
                let Some(s) = self.session() else { return Vec::new() };
                let (id, op) = (s.id, LendOp::Code(LEND_DURATIONS[s.lend_duration.min(LEND_DURATIONS.len() - 1)], s.lend_steam));
                // L'avertissement de confiance est dit jusqu'au premier code créé.
                if !self.store.app.lend_warned {
                    self.store.app.lend_warned = true;
                    let mut acts = self.lend_op(id, op);
                    acts.push(Action::Save);
                    return acts;
                }
                self.lend_op(id, op)
            }
            Target::LendCancelCode => match self.active_id() {
                Some(id) => self.lend_op(id, LendOp::CancelCode),
                None => Vec::new(),
            },
            Target::LendAccept(i) | Target::LendRefuse(i) => {
                let accept = matches!(t, Target::LendAccept(_));
                let Some((id, request, steam)) = self.session().and_then(|s| s.lend.as_ref().and_then(|v| v.requests.get(i)).filter(|r| accept || !r.slot).map(|r| (s.id, r.id.clone(), r.steam))) else { return Vec::new() };
                self.lend_op(id, LendOp::Answer(request, accept, steam))
            }
            // « Copier le lien » copie l'adresse du client web du code ; le QR code porte le lien des apps. Retenu tant
            // que le lien du relais se prépare.
            Target::LendCopy => match self.session().and_then(|s| s.lend.as_ref().and_then(|v| v.code.as_ref()).filter(|c| !c.relay_preparing()).map(|c| (s.id, c.web.clone()))) {
                Some((id, web)) => {
                    if let Some(s) = self.session_by_mut(id) {
                        s.lend_copied = Some((Instant::now(), true));
                    }
                    vec![Action::CopyText(web)]
                }
                None => Vec::new(),
            },
            Target::LendClose => {
                if let Some(s) = self.session_mut() {
                    s.lend_panel = false;
                    if s.bar_menu == Some(BarMenu::Lend) {
                        s.bar_menu = None;
                    }
                }
                Vec::new()
            }
            Target::TakeBack | Target::TakeBackNow => {
                let Some(h) = self.selected() else { return Vec::new() };
                let id = h.id.clone();
                let now = t == Target::TakeBackNow;
                vec![Action::LendHome { host: id, op: LendOp::TakeBack(now) }]
            }
            Target::Chip(p) => {
                let Some(id) = self.selected().map(|h| h.id.clone()) else { return Vec::new() };
                self.choose_profile(&id, p)
            }
            Target::AutoApply => self.autotest_apply(),
            Target::AutoCancel => {
                let running = self.autotest.as_ref().is_some_and(|p| matches!(p.state, crate::autotest::State::Running(_)));
                self.close_autotest();
                if running { vec![Action::AutoTestCancel] } else { Vec::new() }
            }
            Target::AutoRetry => {
                let Some(id) = self.autotest.as_ref().map(|p| p.host.clone()) else { return Vec::new() };
                self.open_autotest(&id)
            }
            Target::AutoBannerRetest => {
                let Some(s) = self.session_mut() else { return Vec::new() };
                s.auto_banner = None;
                // Ouvert après la session : le test mesurerait un réseau et un décodeur occupés par l'image. L'avis le dit.
                s.notice = Some((autotest_later_notice().into(), Instant::now()));
                let host = s.host.clone();
                self.autotest_pending = Some(host);
                Vec::new()
            }
            Target::AutoBannerClose => {
                if let Some(s) = self.session_mut() {
                    s.auto_banner = None;
                }
                Vec::new()
            }
            Target::CustomChip => {
                self.open_settings(false, Screen::Home);
                Vec::new()
            }
            Target::HdrChip => self.toggle_hdr(),
            Target::Retry => {
                if let Some(id) = self.selected().map(|h| h.id.clone()) {
                    self.live.entry(id).or_default().online = Online::Unknown;
                }
                vec![Action::Poll]
            }
            Target::ConfirmNo => {
                self.close_confirm();
                Vec::new()
            }
            Target::ConfirmYes => self.confirmed(),
            Target::OfferUpdate => self.banner_update(),
            Target::OfferLater => self.banner_later(),
            Target::NoticeMain => self.notice_main(),
            Target::NoticeLater => self.notice_later(),
            Target::NoticeRow(i) => self.notice_row(i),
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
                self.add.only = Some(f.address.clone());
                self.add.asked.clear();
                self.add.name = f.name.clone();
                vec![Action::StopPairing, Action::StartPairing]
            }
            // Ouvrir la page ne demande rien à personne : le code attend que l'on choisisse un ordinateur.
            Target::AddCard => {
                self.start_add();
                self.add.step = AddStep::List;
                Vec::new()
            }
            Target::JoinCard => self.start_join(),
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
            Target::BarShare | Target::BarSharePill | Target::BarShareRequests => self.share_button(false),
            // « Copier le lien » copie l'adresse du client web (`web`) ; le QR code porte le lien des apps.
            // Le lien du relais se prépare : rien à copier encore (le bouton est inactif).
            Target::ShareCopy => match self.session().and_then(|s| s.share.as_ref().filter(|v| !v.relay_preparing()).map(|v| (s.id, v.web.clone()))) {
                Some((id, web)) => {
                    if let Some(s) = self.session_by_mut(id) {
                        s.share_copied = Some((Instant::now(), true));
                    }
                    vec![Action::CopyText(web)]
                }
                None => Vec::new(),
            },
            Target::SharePads(i) => self.share_guest_move(i, ShareMove::Pads),
            Target::ShareKbm(i) => self.share_guest_move(i, ShareMove::Kbm),
            Target::ShareAccept(i) => self.share_answer(i, true),
            Target::ShareRefuse(i) => self.share_answer(i, false),
            Target::ShareKick(i) => {
                let Some((id, guest)) = self.session().and_then(|s| s.share.as_ref().and_then(|v| v.guests.get(i)).map(|g| (s.id, g.id.clone()))) else { return Vec::new() };
                self.share_op(id, ShareOp::Kick(guest))
            }
            Target::ShareNewCode => match self.active_id() {
                Some(id) => self.share_op(id, ShareOp::NewCode),
                None => Vec::new(),
            },
            Target::ShareSpeak => match self.session().and_then(|s| s.share.as_ref().and_then(|v| v.guests_speak).map(|on| (s.id, on))) {
                Some((id, on)) => self.share_op(id, ShareOp::Speak(!on)),
                None => Vec::new(),
            },
            Target::ShareStop => match self.active_id() {
                Some(id) => self.share_op(id, ShareOp::Close),
                None => Vec::new(),
            },
            Target::ShareClose => {
                if let Some(s) = self.session_mut() {
                    s.share_panel = false;
                    if s.bar_menu == Some(BarMenu::Share) {
                        s.bar_menu = None;
                    }
                }
                Vec::new()
            }
            Target::AddByAddress => {
                self.add.step = AddStep::Address;
                self.add.message = None;
                self.go(Screen::Add);
                vec![Action::OpenKeyboard(None)]
            }
            Target::Key(c) if self.typing_join() => {
                self.join_type(c);
                Vec::new()
            }
            Target::KeyErase if self.typing_join() => {
                if !self.join.busy {
                    match self.join.field {
                        JoinField::Code => self.join.code.pop(),
                        JoinField::Name => self.join.name.pop(),
                    };
                    self.join.message = None;
                }
                Vec::new()
            }
            Target::KeyShift if self.typing_join() => {
                self.join.shift = !self.join.shift;
                Vec::new()
            }
            Target::Key(c) => {
                if self.typing_password() {
                    if self.setup.password.chars().count() < 63 {
                        let c = if self.setup.shift { c.to_uppercase().next().unwrap_or(c) } else { c };
                        self.setup.password.push(c);
                        self.setup.shift = false;
                    }
                } else if self.typing_mac() {
                    if (c.is_ascii_hexdigit() || matches!(c, ':' | '-')) && self.add.mac.len() < 17 {
                        self.add.mac.push(if c == '-' { ':' } else { c.to_ascii_uppercase() });
                        self.add.message = None;
                    }
                } else if self.add.address.len() < 60 {
                    self.add.address.push(c);
                }
                Vec::new()
            }
            Target::KeyErase => {
                if self.typing_password() {
                    self.setup.password.pop();
                } else if self.typing_mac() {
                    self.add.mac.pop();
                } else {
                    self.add.address.pop();
                }
                Vec::new()
            }
            Target::KeyShift => {
                self.setup.shift = !self.setup.shift;
                Vec::new()
            }
            Target::KeyOk if self.typing_password() => {
                let Some(i) = self.setup.wifi_pick else { return Vec::new() };
                let Some(n) = self.setup.wifi.get(i) else { return Vec::new() };
                let ssid = n.ssid.clone();
                self.setup.net_busy = true;
                self.setup.net_message = Some(format!("{} {ssid}…", tr("Connexion à", "Connecting to")));
                self.focus = Target::KeyOk;
                vec![Action::Os(OsAction::WifiConnect { ssid, password: self.setup.password.clone() })]
            }
            Target::KeyOk if self.typing_mac() => {
                // Douze chiffres hexadécimaux, séparés ou non ; vide : plus de réveil.
                let hex: String = self.add.mac.chars().filter(char::is_ascii_hexdigit).collect();
                if !hex.is_empty() && hex.len() != 12 {
                    self.add.message = Some(tr("Six paires de chiffres hexadécimaux, par exemple 3C:7C:3F:12:AB:CD", "Six pairs of hexadecimal digits, for example 3C:7C:3F:12:AB:CD").into());
                    return Vec::new();
                }
                let mac = (!hex.is_empty()).then(|| hex.as_bytes().chunks(2).map(|p| String::from_utf8_lossy(p).into_owned()).collect::<Vec<_>>().join(":"));
                let Some(id) = self.selected().map(|h| h.id.clone()) else { return Vec::new() };
                if let Some(h) = self.store.host_mut(&id) {
                    h.mac = mac;
                }
                self.leave_mac();
                vec![Action::Save]
            }
            Target::SetupContinue => self.setup_next(),
            Target::SetupSkip => {
                // Le réseau : passer (Ethernet plus tard, ou le Wi-Fi depuis les réglages).
                if self.setup.step == SetupStep::Network {
                    self.setup.wifi_pick = None;
                    return self.setup_next();
                }
                Vec::new()
            }
            // Une carte (langue, usage) : la choisir, c'est continuer (A « Choisir »).
            Target::SetupLang(i) => {
                self.setup_lang(i);
                self.setup_next()
            }
            Target::SetupCountry => self.setup_country(1),
            Target::SetupZone => self.setup_zone(1),
            Target::SetupUsage(i) => {
                self.setup.usage = i;
                self.setup_next()
            }
            Target::SetupWifi(i) => {
                let Some(n) = self.setup.wifi.get(i).cloned() else { return Vec::new() };
                if n.active {
                    return self.setup_next();
                }
                self.setup.password.clear();
                self.setup.shift = false;
                self.setup.net_message = None;
                if n.secured {
                    self.setup.wifi_pick = Some(i);
                    self.focus = Target::Key('a');
                    Vec::new()
                } else {
                    self.setup.net_busy = true;
                    self.setup.net_message = Some(format!("{} {}…", tr("Connexion à", "Connecting to"), n.ssid));
                    vec![Action::Os(OsAction::WifiConnect { ssid: n.ssid, password: String::new() })]
                }
            }
            Target::SetupRescan => {
                self.setup.wifi_scanning = true;
                self.setup.net_message = None;
                vec![Action::Os(OsAction::WifiScan)]
            }
            Target::DeviceSection(i) => {
                self.device_section = i.min(OS_SECTIONS.len() - 1);
                self.scroll = 0.0;
                if let Some(s) = self.first_device_setting() {
                    self.focus = Target::Setting(s);
                }
                Vec::new()
            }
            Target::KeyOk => {
                let a = self.add.address.trim().to_string();
                match parse_address(&a, None) {
                    Some((address, port)) => {
                        self.add.busy = true;
                        self.add.message = Some(tr("Connexion à Admin…", "Reaching Admin…").into());
                        vec![Action::Probe { address, port }]
                    }
                    // Une adresse seule : une console PlayStation, peut-être (par un VPN, ou depuis un autre réseau).
                    None if a.parse::<std::net::Ipv4Addr>().is_ok() => {
                        self.add.busy = true;
                        self.add.message = Some(tr("Recherche…", "Searching…").into());
                        vec![Action::Probe { address: a, port: 0 }]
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
                self.add.started = Instant::now();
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
            Target::Wake => {
                let Some(id) = self.selected().filter(|h| h.can_wake()).map(|h| h.id.clone()) else { return Vec::new() };
                self.waking = Some((id.clone(), Instant::now()));
                self.wake_note = None;
                vec![Action::Wake(id)]
            }
            Target::HostSettings => {
                if self.selected().is_none() {
                    return Vec::new();
                }
                self.open_settings(false, Screen::Home);
                Vec::new()
            }
            Target::AppSettings => {
                if self.is_os() {
                    self.open_device_settings(Screen::Home);
                    return vec![Action::Os(OsAction::Status)];
                }
                self.open_settings(true, Screen::Home);
                Vec::new()
            }
            Target::Section(i) => {
                self.section = i;
                self.scroll = 0.0;
                if self.layout.console()
                    && let Some(s) = self.first_setting()
                {
                    self.focus = Target::Setting(s);
                }
                Vec::new()
            }
            Target::Setting(s) => self.adjust(s, 1),
            Target::Choice(s, i) => self.choose(s, i),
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
            Target::Shortcut(i) | Target::BarShortcut(i) => {
                let mac = self.session().is_some_and(|s| self.session_mac(s));
                let Some(keys) = shortcuts(mac).get(i).map(|k| k.keys.to_vec()) else { return Vec::new() };
                let Some(s) = self.session_mut() else { return Vec::new() };
                s.keys = false;
                s.menu = false;
                s.bar_menu = None;
                vec![Action::Shortcut(s.id, keys)]
            }
            Target::CancelConnect => self.active_id().map(|id| vec![Action::CancelConnect(id)]).unwrap_or_default(),
            Target::Back => self.back(),
            Target::WinMinimize => vec![Action::Minimize],
            Target::WinMaximize => vec![Action::Maximize],
            Target::WinClose => vec![Action::Quit],
            Target::BarProfile => self.toggle_bar_menu(BarMenu::Profile),
            Target::BarHdr => self.session_hdr(false),
            Target::PwHevc => self.pyrowave_to_hevc(),
            Target::PwClose => {
                if let Some(s) = self.session_mut() {
                    s.pw_banner = None;
                }
                Vec::new()
            }
            Target::BarKeys => self.toggle_bar_menu(BarMenu::Keys),
            Target::BarComputers => self.toggle_bar_menu(BarMenu::Computers),
            Target::BarQuality => self.toggle_bar_menu(BarMenu::Quality),
            Target::QualityPick(q) => self.quality_pick(q),
            Target::BarScreen => self.toggle_bar_menu(BarMenu::Screen),
            Target::ScreenPick(display) => self.screen_pick(display),
            Target::BarComputer(i) => self.bar_computer(i),
            Target::BarPick(p) => {
                if p == Profile::Auto && self.session_auto_pending() {
                    if let Some(s) = self.session_mut() {
                        s.bar_menu = None;
                    }
                    return Vec::new();
                }
                let Some(s) = self.session_mut() else { return Vec::new() };
                s.profile = p;
                s.bar_menu = None;
                let id = s.id;
                self.remember_profile(p);
                vec![Action::SetProfile(id, p), Action::Save]
            }
            // Une partie sur une console : « Prendre la souris » (une bascule) ; une session d'ordinateur : le menu.
            Target::BarMouse if self.session().is_some_and(|s| s.console.is_some()) => self.active_id().map(|id| vec![Action::ToggleMouse(id)]).unwrap_or_default(),
            Target::BarMouse => self.toggle_bar_menu(BarMenu::Mouse),
            Target::BarMousePick(i) => self.pick_mouse(i),
            Target::BarPenPick(i) => self.pick_pen(i),
            // Le bouton du panneau du journal : l'enregistrement au bureau, un nouvel envoi, ou la fermeture. Pendant
            // l'enregistrement, il n'y en a pas.
            Target::JournalButton => match &self.journal {
                None | Some(JournalStep::Saving { .. }) => Vec::new(),
                Some(step) => match step.downloadable() {
                    Some(path) => {
                        let path = path.to_string();
                        self.journal = Some(JournalStep::Saving { path: path.clone() });
                        vec![Action::DownloadLog(path)]
                    }
                    None if step.retries() => self.send_log(),
                    None => self.close_journal(),
                },
            },
            Target::JournalDone => self.close_journal(),
            Target::BarMore => self.toggle_bar_menu(BarMenu::More),
            Target::BarClipboard => Vec::new(),
            Target::BarCamera => self.toggle_bar_menu(BarMenu::Camera),
            Target::BarCameraToggle => {
                let Some(s) = self.session_mut() else { return Vec::new() };
                s.bar_menu = None;
                s.toggle_camera()
            }
            Target::BarCameraPick(i) => {
                let Some(s) = self.session_mut() else { return Vec::new() };
                s.bar_menu = None;
                let Some((path, _)) = s.cameras.get(i).cloned() else { return Vec::new() };
                s.camera_current = Some(path.clone());
                let mut v = vec![Action::CameraPick(path.clone())];
                if s.camera != CameraState::Off {
                    v.push(Action::CameraOn(s.id, Some(path)));
                }
                v
            }
            Target::BarStats | Target::StatsClose => {
                if let Some(s) = self.session_mut() {
                    s.toggle_stats();
                }
                Vec::new()
            }
            Target::BarFullscreen => self.active_id().map(|id| vec![Action::ToggleFullscreen(Some(id))]).unwrap_or_default(),
            Target::BarSound => {
                let Some(s) = self.session_mut() else { return Vec::new() };
                s.keep_sound = !s.keep_sound;
                vec![Action::KeepSound(s.id, s.keep_sound)]
            }
            // Estompé (l'ordinateur ne le prend pas) : inactif à la souris, la raison est son infobulle.
            Target::BarMic => self.active_id().map(|id| self.toggle_mic(id, false)).unwrap_or_default(),
            Target::BarQuit => self.active_id().map(|id| vec![Action::Disconnect(id)]).unwrap_or_default(),
            Target::UpdateNotice => match &self.update {
                UpdateState::Available { page, .. } => vec![Action::OpenUrl(page.clone())],
                _ => Vec::new(),
            },
            // Les cibles des consoles qui ne visent plus rien (`ps_activate` les a vues).
            _ => Vec::new(),
        }
    }

    /// Le profil choisi en session est gardé pour cet ordinateur.
    /// Auto choisi en session (barre, menu) sans test gardé pour cet ordinateur : le profil ne change pas, le panneau
    /// du test s'ouvrira après la session, l'avis « Le test se fera à la fin de la session. » le dit. Rend vrai dans ce cas.
    pub fn session_auto_pending(&mut self) -> bool {
        let Some(host) = self.session().map(|s| s.host.clone()) else { return false };
        if self.store.host(&host).is_none_or(|h| h.settings.auto_view().is_some()) {
            return false;
        }
        self.autotest_pending = Some(host);
        if let Some(s) = self.session_mut() {
            s.notice = Some((autotest_later_notice().into(), Instant::now()));
        }
        true
    }

    fn remember_profile(&mut self, p: Profile) {
        if let Some(id) = self.session().map(|s| s.host.clone()) {
            self.set_profile(&id, p);
        }
    }

    /// « Envoyer le journal » : le panneau s'ouvre sur « Préparation du journal… », pour le QR code comme au bureau.
    pub fn send_log(&mut self) -> Vec<Action> {
        let qr = self.journal_by_qr();
        if !qr && self.journal_preparing {
            return Vec::new();
        }
        self.journal = Some(JournalStep::Preparing);
        self.journal_id += 1;
        self.focus = Target::JournalButton;
        if !qr {
            self.journal_preparing = true;
        }
        vec![Action::SendLog]
    }

    /// Le journal passe par un QR code : pas de fenêtre d'e-mail à ouvrir (Steam Deck en mode Jeu, salon, KyberNow
    /// Link OS).
    pub fn journal_by_qr(&self) -> bool {
        self.layout.console() || self.is_os()
    }

    /// La ligne « Envoyer le journal » (À propos) : le bouton et son aide ; au bureau, pendant la préparation, « Préparation
    /// du journal… » à sa place.
    pub fn journal_row(&self) -> Row {
        let qr = self.journal_by_qr();
        let kind = if self.journal_preparing { RowKind::Info(crate::journal::preparing().into()) } else { RowKind::Button { text: crate::journal::title().into(), style: ButtonStyle::Ghost } };
        Row { setting: Setting::SendLog, label: crate::journal::title().into(), hint: crate::journal::help(qr).into(), kind, enabled: true, tag: None }
    }

    /// L'étape suivante de l'envoi `id`, par QR code ; rien si le panneau est fermé ou sert à un autre envoi.
    #[cfg_attr(not(feature = "device"), allow(dead_code))]
    pub fn journal_step(&mut self, id: u64, step: JournalStep) {
        if id == self.journal_id && self.journal.is_some() {
            self.journal = Some(step);
        }
    }

    /// Le résultat de l'envoi `id`, au bureau. Le panneau fermé entre-temps (ou rouvert pour un autre envoi) reste comme
    /// il est : un avis dit où le journal est enregistré, ou pourquoi il ne l'est pas, et le fichier temporaire est effacé.
    #[cfg_attr(not(feature = "device"), allow(dead_code))]
    pub fn journal_done(&mut self, id: u64, done: JournalDone) -> Vec<Action> {
        if id != self.journal_id || self.journal.is_none() {
            if let (JournalDone::Saved(_) | JournalDone::SaveFailed { .. }, Some(n)) = (&done, done.notice()) {
                self.toast(n);
            }
            return done.leftover().map(|p| Action::DiscardLog(p.into())).into_iter().collect();
        }
        self.journal_preparing = false;
        self.focus = Target::JournalButton;
        let notice = done.notice();
        self.journal = Some(match done {
            JournalDone::Download(path) | JournalDone::Cancelled { path } => JournalStep::Download { path },
            JournalDone::Saved(path) => JournalStep::Saved { path },
            JournalDone::SaveFailed { path, reason } => JournalStep::SaveFailed { path, reason },
            JournalDone::Email | JournalDone::Failed(_) => {
                self.journal_closed();
                if let Some(n) = notice {
                    self.toast(n);
                }
                return Vec::new();
            }
        });
        Vec::new()
    }

    /// « Terminé », Échap : le panneau se ferme, le dépôt pas encore ouvert est retiré (le pilote) et le fichier
    /// temporaire effacé (pendant l'enregistrement, à sa fin : `journal_done`).
    pub(crate) fn close_journal(&mut self) -> Vec<Action> {
        let discard = self.journal.as_ref().and_then(|s| s.downloadable()).map(|p| Action::DiscardLog(p.into()));
        self.journal_closed();
        std::iter::once(Action::JournalClose).chain(discard).collect()
    }

    fn journal_closed(&mut self) {
        self.journal = None;
        self.journal_preparing = false;
        self.focus = Target::Setting(Setting::SendLog);
    }

    /// L'écran Langue de Link OS : la langue choisie propose son pays, tant qu'on n'en a pas choisi un.
    pub fn setup_lang(&mut self, i: usize) {
        self.setup.lang = i;
        if !self.setup.country_chosen {
            let c = crate::country::for_language(if i == 0 { "en" } else { "fr" });
            self.setup.country = c;
            self.setup.zone = c.zones[0];
        }
    }

    /// « Pays » de l'écran Langue : le suivant (`dir` 1) ou le précédent (-1) ; son premier fuseau.
    pub fn setup_country(&mut self, dir: i32) -> Vec<Action> {
        let all = crate::country::COUNTRIES;
        let i = all.iter().position(|c| c.code == self.setup.country.code).unwrap_or(0);
        let c = &all[cycle(i, all.len(), dir)];
        self.setup.country = c;
        self.setup.zone = c.zones[0];
        self.setup.country_chosen = true;
        Vec::new()
    }

    /// « Fuseau horaire » de l'écran Langue (pays à plusieurs fuseaux).
    pub fn setup_zone(&mut self, dir: i32) -> Vec<Action> {
        let zones = self.setup.country.zones;
        let i = zones.iter().position(|z| *z == self.setup.zone).unwrap_or(0);
        self.setup.zone = zones[cycle(i, zones.len(), dir)];
        Vec::new()
    }

    /// Le pays de l'appareil (Link OS) : celui choisi, sinon celui de la langue.
    pub fn os_country(&self) -> &'static crate::country::Country {
        crate::country::by_code(&self.store.app.os_country).unwrap_or_else(|| crate::country::for_language(if english() { "en" } else { "fr" }))
    }

    /// Le pays et le fuseau de l'appareil (Link OS) : gardés, et donnés au système (`kybernow-os-ctl locale`).
    fn set_country(&mut self, code: &str, zone: &str) -> Vec<Action> {
        let Some(c) = crate::country::by_code(code) else { return Vec::new() };
        let zone = crate::country::zone(c, zone);
        self.store.app.os_country = c.code.into();
        self.store.app.os_timezone = zone.into();
        vec![Action::Os(OsAction::Locale(crate::country::request(c, zone))), Action::Save]
    }

    /// Le menu de la souris de la barre : le choix s'applique tout de suite et reste pour cet ordinateur, comme le
    /// réglage « Souris » de la rubrique Commandes (docs/link-ui.md, barre de session).
    pub fn pick_mouse(&mut self, i: usize) -> Vec<Action> {
        let Some(mode) = MOUSE_MODES.get(i).map(|m| m.0) else { return Vec::new() };
        let Some(s) = self.session_mut() else { return Vec::new() };
        s.bar_menu = None;
        let (id, host) = (s.id, s.host.clone());
        let mut actions = vec![Action::SetMouse(id, mode.to_string())];
        if let Some(h) = self.store.host_mut(&host) {
            h.settings.mouse = mode.to_string();
            actions.push(Action::Save);
        } else if let Some(s) = self.session_mut() {
            s.own.mouse = Some(mode.to_string());
        }
        actions
    }

    /// La ligne « Stylet » du menu de la souris : le choix s'applique tout de suite et reste pour cet ordinateur, comme
    /// le réglage « Stylet » de la rubrique Commandes ; le menu se ferme.
    pub fn pick_pen(&mut self, i: usize) -> Vec<Action> {
        let Some(mode) = crate::pen::MODES.get(i).copied() else { return Vec::new() };
        let Some(s) = self.session_mut() else { return Vec::new() };
        s.bar_menu = None;
        let id = s.id;
        self.set_pen(id, mode, false)
    }

    /// Le réglage de la souris de l'ordinateur d'une session (`auto`, `desktop`, `game`) ; « Auto » sans réglage
    /// (invité, emprunt).
    pub fn mouse_setting<'a>(&'a self, s: &'a SessionUi) -> &'a str {
        self.store.host(&s.host).map_or(s.own.mouse.as_deref().unwrap_or("auto"), |h| h.settings.mouse.as_str())
    }

    /// Le presse-papiers est partagé avec l'ordinateur de cette session (le réglage de l'ordinateur ; jamais pour un
    /// invité ni un emprunt).
    pub fn clipboard_shared(&self, s: &SessionUi) -> bool {
        s.guest.is_none() && s.borrow.is_none() && self.store.host(&s.host).is_some_and(|h| h.settings.clipboard)
    }

    /// Ouvre un menu déroulant de la barre, ou le ferme s'il est déjà ouvert.
    fn toggle_bar_menu(&mut self, menu: BarMenu) -> Vec<Action> {
        if let Some(s) = self.session_mut() {
            s.bar_menu = if s.bar_menu == Some(menu) { None } else { Some(menu) };
        }
        Vec::new()
    }

    /// Un ordinateur du menu « Ordinateurs » de la barre. Déjà en session : sa fenêtre passe
    /// devant. Hors ligne : il se réveille (ou se sonde à nouveau) comme sur l'accueil. Sinon
    /// une session de plus s'ouvre, dans une fenêtre, tant qu'il y a de la place.
    fn bar_computer(&mut self, i: usize) -> Vec<Action> {
        let Some(id) = self.store.hosts.get(i).map(|h| h.id.clone()) else { return Vec::new() };
        self.open_computer(&id)
    }

    pub fn open_computer(&mut self, id: &str) -> Vec<Action> {
        let Some(h) = self.store.host(id) else { return Vec::new() };
        let (id, profile, can_wake) = (h.id.clone(), h.settings.profile, h.can_wake());
        // Une ligne inactive (réveil en cours, quatre sessions) laisse le menu ouvert.
        let offline = self.live.get(&id).is_some_and(|l| l.online == Online::Offline);
        let known = self.session_of_host(&id).map(|s| s.id);
        if known.is_none() && ((offline && can_wake && self.is_waking(&id)) || (!offline && self.sessions_full())) {
            return Vec::new();
        }
        if let Some(s) = self.session_mut() {
            s.bar_menu = None;
        }
        if let Some(session) = known {
            return vec![Action::ShowSession(session)];
        }
        if !offline && self.host_watch_only(&id) {
            return self.watch(&id);
        }
        if offline {
            if !can_wake {
                self.live.entry(id).or_default().online = Online::Unknown;
                return vec![Action::Poll];
            }
            self.waking = Some((id.clone(), Instant::now()));
            self.wake_note = None;
            return vec![Action::Wake(id)];
        }
        vec![Action::Connect { host: id, profile }]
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

    /// « Regarder » dans le menu de l'ordinateur : les deux droits (le droit seul, c'est le bouton principal).
    pub fn watch_in_menu(&self, id: &str) -> bool {
        self.host_can_watch(id) && !self.host_watch_only(id)
    }

    /// La session de qui regarde cet ordinateur, en cours.
    pub fn watch_session(&self, host: &str) -> Option<SessionId> {
        self.sessions.iter().find(|s| s.running() && s.watch().is_some_and(|w| w.host == host)).map(|s| s.id)
    }

    /// L'entrée est demandée pour cet ordinateur : le bouton dit « Regarder… » jusqu'à la réponse.
    pub fn watch_waiting(&self, host: &str) -> bool {
        self.watch_pending.as_deref() == Some(host)
    }

    /// « Regarder » : l'ordinateur déjà regardé passe devant ; sinon le pilote entre dans son partage
    /// (`share::watch_account`, sur le réseau d'abord, puis par le relais). Une demande en cours n'est pas refaite.
    pub fn watch(&mut self, host: &str) -> Vec<Action> {
        if let Some(id) = self.watch_session(host) {
            return vec![Action::ShowSession(id)];
        }
        if !self.host_can_watch(host) || self.watch_pending.is_some() {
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
        self.screen == Screen::Home && self.store.selected.as_deref() == Some(host) && self.sessions.is_empty()
    }

    /// Un refus (`ShareError::text` du cœur : prêté, partage coupé, Station trop ancienne, texte d'Admin) : en avis
    /// bref, l'accueil reste tel quel.
    pub fn watch_failed(&mut self, host: &str, message: String) {
        if std::mem::take(&mut self.watch_pending).as_deref() == Some(host) {
            self.toast(message);
        }
    }

    /// Un écran choisi (menu de la barre, ou panneau à la manette) : demandé à la Station, qui relance l'image ; la
    /// coche suit tout de suite (`Session::watch_display` la corrige si la Station refuse). Le menu ou le panneau se
    /// ferme ; l'écran déjà regardé ne demande rien.
    pub fn screen_pick(&mut self, display: u32) -> Vec<Action> {
        let Some(s) = self.session_mut() else { return Vec::new() };
        let id = s.id;
        s.bar_menu = None;
        s.watch_panel = false;
        let Some(w) = s.guest.as_mut().and_then(|g| g.watch.as_mut()) else { return Vec::new() };
        if w.display == display || !w.screens.iter().any(|(i, _)| *i == display) {
            return Vec::new();
        }
        w.display = display;
        vec![Action::WatchScreen(id, display)]
    }

    /// L'écran regardé, d'après le cœur (`Session::watch_display`, qui suit aussi le choix d'un autre spectateur).
    pub fn watch_display(&mut self, id: SessionId, display: Option<u32>) {
        let Some(d) = display else { return };
        if let Some(w) = self.session_by_mut(id).and_then(|s| s.guest.as_mut()).and_then(|g| g.watch.as_mut()) {
            w.display = d;
        }
    }

    // MARK: - KyberNow Share

    /// « Rejoindre avec un code » : l'écran du code, du prénom (proposé : celui de la dernière fois, sinon le nom de
    /// cet appareil) et de la « Qualité de l'image » (celle de la dernière fois, sinon « Auto »).
    fn start_join(&mut self) -> Vec<Action> {
        let kept = self.store.app.share_name.trim();
        let name: String = if kept.is_empty() { self.device_name.trim() } else { kept }.chars().take(NAME_MAX).collect();
        let quality = ShareQuality::parse(&self.store.app.share_quality);
        self.join = JoinState { name, quality, attempt: self.join.attempt + 1, ..JoinState::new() };
        self.go(Screen::Join);
        vec![Action::TextInput]
    }

    /// Une lettre ou un chiffre pour le champ de « Rejoindre un partage » : les chiffres du code (six au
    /// plus), le prénom (un caractère imprimable, `NAME_MAX` au plus). À la manette, le sixième chiffre
    /// porte le focus sur « Rejoindre ».
    fn join_type(&mut self, c: char) {
        if self.join.busy {
            return;
        }
        match self.join.field {
            JoinField::Code => {
                if c.is_ascii_digit() && self.join.code.len() < 6 {
                    self.join.code.push(c);
                    self.join.message = None;
                    if self.join.code.len() == 6 && self.layout.console() && self.join.ready() {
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
            let field = if self.join.code.len() < 6 { JoinField::Code } else { JoinField::Name };
            self.join.field = field;
            self.focus = match (self.layout.console(), field) {
                (false, JoinField::Code) => Target::JoinCode,
                (false, JoinField::Name) => Target::JoinName,
                (true, JoinField::Code) => Target::Key('1'),
                (true, JoinField::Name) => Target::Key('q'),
            };
            return Vec::new();
        }
        self.join.busy = true;
        self.join.waiting = false;
        self.join.lending = false;
        self.join.returning = false;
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

    /// Ce que « Partager » peut faire avec l'ordinateur de cette session (`None` : pas encore su).
    pub fn share_avail(&self, s: &SessionUi) -> Option<ShareAvail> {
        self.live.get(&s.host).and_then(|l| l.share)
    }

    /// « Partager » : le bouton de la barre (`menu` faux : à la souris) ou la tuile du menu (`menu` : à la
    /// manette ou au toucher). Il ouvre le partage de l'écran principal (une demande à Admin) et son panneau,
    /// ou, déjà ouvert, le panneau. Partage impossible (Station trop ancienne, partage coupé) : à la souris le
    /// bouton est inactif (estompé, la raison est son infobulle) ; à la manette la tuile se choisit et ouvre le
    /// panneau réduit à la raison. Tant qu'Admin n'a pas dit ce que l'ordinateur permet, le panneau attend sa
    /// réponse (`share_known`) au lieu de laisser un bouton muet.
    pub(crate) fn share_button(&mut self, menu: bool) -> Vec<Action> {
        let Some(s) = self.session() else { return Vec::new() };
        if s.guest.is_some() {
            return Vec::new();
        }
        let (id, open, shown) = (s.id, s.share.is_some(), s.share_overlay());
        let avail = self.share_avail(s);
        let blocked = avail.is_some_and(|a| a != ShareAvail::Available);
        if blocked && !menu && !shown {
            return Vec::new();
        }
        // Un panneau par-dessus l'image à la manette (et sur une interface de console) ; au bureau, à la souris,
        // le menu de la barre.
        let overlay = menu || self.layout.console();
        let Some(s) = self.session_mut() else { return Vec::new() };
        if shown {
            s.share_panel = false;
            s.bar_menu = None;
            return Vec::new();
        }
        s.share_error = None;
        s.bar_menu = None;
        if overlay {
            s.share_panel = true;
        } else {
            s.bar_menu = Some(BarMenu::Share);
        }
        let mut acts = if overlay { vec![Action::ReleaseAll(id)] } else { Vec::new() };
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
                acts.push(Action::Share(id, ShareOp::Open));
            } else {
                s.share_wait = true;
                acts.push(Action::Poll);
            }
        }
        self.focus = focus;
        acts
    }

    /// Admin a répondu à un sondage de l'ordinateur `host` : les sessions dont le panneau de « Partager »
    /// attendait cette réponse ouvrent le partage, ou disent pourquoi elles ne le peuvent pas (le panneau se
    /// réduit à la raison). Sans réponse (ordinateur injoignable), la demande part quand même : le refus qui
    /// revient dit pourquoi. Un panneau refermé entre-temps n'ouvre rien.
    pub fn share_known(&mut self, host: &str) -> Vec<Action> {
        let avail = self.live.get(host).and_then(|l| l.share);
        let mut acts = Vec::new();
        for s in self.sessions.iter_mut().filter(|s| s.host == host && s.share_wait) {
            s.share_wait = false;
            if !s.share_overlay() && !s.crystal || avail.is_some_and(|a| a != ShareAvail::Available) {
                s.share_busy = false;
            } else {
                acts.push(Action::Share(s.id, ShareOp::Open));
            }
        }
        acts
    }

    /// Une demande de l'hôte à Admin : « Nouveau code », « Retirer », « Arrêter le partage », un rôle.
    pub fn share_op(&mut self, id: SessionId, op: ShareOp) -> Vec<Action> {
        let Some(s) = self.session_by_mut(id) else { return Vec::new() };
        if s.share_busy {
            return Vec::new();
        }
        s.share_busy = true;
        s.share_error = None;
        vec![Action::Share(id, op)]
    }

    /// Un des deux boutons de l'invité `i` : son droit basculé (donné ou repris), l'autre tel quel. Le rôle voulu
    /// se calcule d'après celui qui est montré : `share_op` ne laisse partir qu'une demande à la fois, jusqu'à la
    /// réponse d'Admin, sinon deux clics rapides sur les deux droits s'annuleraient.
    fn share_guest_move(&mut self, i: usize, m: ShareMove) -> Vec<Action> {
        let Some((id, guest)) = self.session().and_then(|s| s.share.as_ref().and_then(|v| v.guests.get(i)).map(|g| (s.id, g.clone()))) else { return Vec::new() };
        self.share_op(id, ShareOp::Role(guest.id, m.toggled(guest.role)))
    }

    /// « Accepter » ou « Refuser » la demande `i` (indice dans `ShareView::guests`) : une demande à Admin, la
    /// réponse revient avec le partage tel qu'il est (`share_reply`).
    pub fn share_answer(&mut self, i: usize, accept: bool) -> Vec<Action> {
        let Some((id, guest)) = self.session().and_then(|s| s.share.as_ref().and_then(|v| v.guests.get(i)).filter(|g| g.pending).map(|g| (s.id, g.id.clone()))) else { return Vec::new() };
        // Les quatre places sont prises : « Accepter » est inactif, seul « Refuser » répond à la demande.
        if accept && self.session().and_then(|s| s.share.as_ref()).is_some_and(ShareView::full) {
            return Vec::new();
        }
        self.share_op(id, if accept { ShareOp::Accept(guest) } else { ShareOp::Refuse(guest) })
    }

    /// Une demande qui arrive pendant la session : l'avis bref « {prénom} demande à rejoindre. », sauf quand le
    /// panneau est ouvert (il la montre).
    fn notice_requests(&mut self, id: SessionId, before: Option<&ShareView>) {
        let Some(s) = self.session_by_mut(id) else { return };
        let known = |gid: &str| before.is_some_and(|v| v.guests.iter().any(|g| g.id == gid));
        let fresh = s.share.as_ref().and_then(|v| v.guests.iter().find(|g| g.pending && !known(&g.id)).map(ShareGuest::request_notice));
        if let Some(text) = fresh.filter(|_| !s.share_overlay()) {
            s.notice = Some((text, Instant::now()));
        }
    }

    /// La réponse d'Admin à une demande de l'hôte : le partage tel qu'il est maintenant (`None` : fermé),
    /// ou ce qu'Admin a refusé.
    pub fn share_reply(&mut self, id: SessionId, r: Result<Option<ShareView>, String>) {
        let (console, active) = (self.layout.console(), self.active);
        let Some(s) = self.session_by_mut(id) else { return };
        s.share_busy = false;
        let focus_panel = s.share_overlay();
        match r {
            Ok(view) => {
                let first = s.share.is_none() && view.is_some();
                if view.is_none() {
                    s.share_panel = false;
                    if s.bar_menu == Some(BarMenu::Share) {
                        s.bar_menu = None;
                    }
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
                if first && focus_panel && console && active == Some(id) {
                    self.focus = Target::ShareNewCode;
                }
                self.notice_requests(id, before.as_ref());
            }
            Err(e) => s.share_error = Some(e),
        }
    }

    /// Le signe de vie de l'hôte porte la liste des invités (`Platform::on_guests`). Un signe de vie parti avant
    /// une réponse d'Admin ne la défait pas : ni un partage qu'on vient d'ouvrir (fermé pendant 8 s au plus), ni
    /// un partage qu'on vient d'arrêter (rouvert pendant 3 s au plus), comme l'app Mac.
    pub fn share_guests(&mut self, id: SessionId, view: Option<ShareView>) {
        let Some(s) = self.session_by_mut(id) else { return };
        match &view {
            None if s.share_busy || s.share_opened.is_some_and(|t| t.elapsed() < Duration::from_secs(8)) => return,
            Some(_) if s.share_closed.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) => return,
            _ => {}
        }
        if view.is_none() {
            s.share_panel = false;
            if s.bar_menu == Some(BarMenu::Share) {
                s.bar_menu = None;
            }
            s.share_opened = None;
        } else if s.share.is_none() {
            s.share_opened = Some(Instant::now());
        }
        let mut view = view;
        if let Some(v) = view.as_mut() {
            v.keep_relay_since(s.share.as_ref());
        }
        let before = std::mem::replace(&mut s.share, view);
        self.notice_requests(id, before.as_ref());
    }

    /// Un choix de « Qualité de l'image » en session (menu de la barre, ou panneau à la manette) : retenu pour la
    /// fois suivante, et demandé à la Station (l'image de l'invité seulement est relancée, jamais celle de l'hôte).
    /// Le menu ou le panneau se ferme ; choisir la qualité déjà en place ne demande rien.
    pub fn quality_pick(&mut self, q: ShareQuality) -> Vec<Action> {
        let Some(s) = self.session_mut() else { return Vec::new() };
        let id = s.id;
        let Some(g) = s.guest.as_mut() else { return Vec::new() };
        let changed = g.quality != q;
        g.quality = q;
        s.bar_menu = None;
        s.share_panel = false;
        if !changed {
            return Vec::new();
        }
        self.store.app.share_quality = q.as_str().into();
        vec![Action::ShareQuality(id, q), Action::Save]
    }

    /// L'image que l'invité reçoit (`Platform::on_share_image`, au départ puis à chaque changement) : sa qualité,
    /// que la barre et le menu montrent quand Kyber en sait la taille (`label` nul sinon), et l'avis bref de la
    /// Station s'il y en a un (« Image allégée pour suivre. »).
    /// Caméra de l'appareil (docs/webcam.md) : l'ordinateur la propose pour cette image, ou plus ; les webcams de
    /// l'appareil et celle choisie. Le flux qui revient la relance de lui-même (le cœur).
    pub fn camera_offer(&mut self, id: SessionId, offered: bool, cameras: Vec<(String, String)>, chosen: Option<String>) -> Vec<Action> {
        // L'ordinateur l'a proposée : son réglage apparaît dans les réglages de l'ordinateur.
        let mut actions = Vec::new();
        if offered && let Some(host) = self.session_by(id).map(|s| s.host.clone()) && let Some(h) = self.store.hosts.iter_mut().find(|h| h.id == host) && !h.settings.camera_seen {
            h.settings.camera_seen = true;
            actions.push(Action::Save);
        }
        let Some(s) = self.session_by_mut(id) else { return actions };
        s.camera_offered = offered;
        if offered {
            s.camera_current = chosen.filter(|c| cameras.iter().any(|(p, _)| p == c)).or_else(|| cameras.first().map(|(p, _)| p.clone()));
            s.cameras = cameras;
        } else if s.bar_menu == Some(BarMenu::Camera) {
            s.bar_menu = None;
        }
        actions
    }

    /// La caméra allumée attend encore la réponse de l'ordinateur (« Caméra… ») depuis plus que le délai du cœur
    /// (`camera::ANSWER_WAIT`, vérifié par le pilote) : elle s'éteint, avec l'avis du cœur (`notice`). Rend vrai si
    /// c'est le cas (le pilote l'arrête).
    pub fn camera_unanswered(&mut self, id: SessionId, notice: String) -> bool {
        let Some(s) = self.session_by_mut(id) else { return false };
        if s.camera != CameraState::Starting {
            return false;
        }
        s.camera = CameraState::Off;
        s.camera_line = None;
        s.notice = Some((notice, Instant::now()));
        true
    }

    /// L'état de la caméra (réponse de l'ordinateur), sa ligne des statistiques, et l'avis d'un refus ou d'un
    /// problème de l'appareil (capsule de la session).
    pub fn camera_state(&mut self, id: SessionId, state: CameraState, line: Option<String>, notice: Option<String>) {
        let Some(s) = self.session_by_mut(id) else { return };
        s.camera = state;
        s.camera_line = if state == CameraState::Off { None } else { line };
        if let Some(text) = notice {
            s.notice = Some((text, Instant::now()));
        }
    }

    pub fn share_image(&mut self, id: SessionId, label: Option<String>, notice: Option<String>) {
        let Some(s) = self.session_by_mut(id) else { return };
        let Some(g) = s.guest.as_mut() else { return };
        g.image = label;
        if let Some(text) = notice {
            s.notice = Some((text, Instant::now()));
        }
    }

    /// Le rôle de l'invité a changé (au départ, `previous` nul ; puis par l'hôte) : l'avis bref, et ce que
    /// le rôle n'ouvre plus se ferme (touches, souris, menus).
    pub fn share_role_changed(&mut self, id: SessionId, role: ShareRole, previous: Option<ShareRole>) {
        let active = self.active;
        let Some(s) = self.session_by_mut(id) else { return };
        let Some(g) = s.guest.as_mut() else { return };
        g.role = role;
        if let Some(text) = role.notice(previous) {
            s.notice = Some((text.into(), Instant::now()));
        }
        // La souris des jeux se rend dans la boucle de l'appareil (`session_tick`), qui seule règle SDL.
        if !role.kbm() {
            s.keys = false;
            if s.bar_menu == Some(BarMenu::Keys) {
                s.bar_menu = None;
            }
            if s.pad_mouse {
                s.pad_mouse = false;
            }
        }
        if s.menu && active == Some(id) {
            self.focus = Target::Menu(MenuItem::Resume);
        }
    }

    // MARK: - Confirmations et Station

    /// Ferme la confirmation ; le focus revient sur ce qui l'a ouverte.
    fn close_confirm(&mut self) {
        let back = match self.confirm.take() {
            // Retirer un ordinateur emprunté (accueil), rendre l'ordinateur (session) : le focus revient à leur bouton.
            Some(Confirm::Remove { host, .. }) if self.store.borrowed(&host).is_some() => {
                self.focus = Target::BorrowRemove;
                return;
            }
            Some(Confirm::GiveBack { .. }) => {
                self.focus = if self.layout.console() { Target::Menu(MenuItem::Resume) } else { Target::BarGiveBack };
                return;
            }
            Some(Confirm::RemovePsAccount { account, .. }) => {
                self.focus = self.store.ps_accounts.iter().position(|a| a.id == account).map(Target::PsAccountRemove).unwrap_or(Target::PsAddAccount);
                return;
            }
            Some(Confirm::Remove { .. }) => Setting::Remove,
            // Depuis le menu du compte (accueil) : le focus revient au bouton du compte.
            Some(Confirm::SignOut { .. }) if self.screen == Screen::Home => {
                self.focus = Target::AccountTop;
                return;
            }
            Some(Confirm::Computer { .. }) => Setting::Info,
            Some(Confirm::SignOut { account, .. }) => Setting::AccountSignOut(self.store.accounts.iter().position(|a| a.key() == account).unwrap_or(0) as u8),
            Some(Confirm::Force { kind: StationKind::Update, .. }) if self.station_origin == crate::station_offer::Origin::Banner => {
                self.focus = Target::Connect;
                return;
            }
            Some(Confirm::Force { kind: StationKind::Update, .. }) => Setting::StationUpdate,
            _ => Setting::StationRestart,
        };
        self.focus = Target::Setting(back);
    }

    fn open_confirm(&mut self, c: Confirm) {
        self.confirm = Some(c);
        // Annuler a le focus : deux appuis sur A ne retirent rien par mégarde.
        self.focus = Target::ConfirmNo;
    }

    fn confirmed(&mut self) -> Vec<Action> {
        match self.confirm.take() {
            Some(Confirm::GiveBack { session, .. }) => {
                self.focus = Target::Menu(MenuItem::Resume);
                vec![Action::GiveBack(session)]
            }
            Some(Confirm::RemovePsAccount { account, .. }) => self.ps_remove_account(&account),
            Some(Confirm::SignOut { account, .. }) => self.account_sign_out(&account),
            Some(Confirm::Computer { host, path, mut body, .. }) => {
                body["confirm"] = true.into();
                vec![Action::Computer { host, ask: crate::computer::Ask::Call { method: "PUT", path, body: Some(body) } }]
            }
            Some(Confirm::Remove { host, name }) => {
                self.store.remove(&host);
                self.live.remove(&host);
                self.images.remove(&host);
                Store::drop_images(&host, true);
                self.desks.remove(&host);
                self.lend_live.remove(&host);
                self.lend_passwords.remove(&host);
                self.lend_refused.remove(&host);
                self.toast(format!("{name} {}", tr("est retiré de cet appareil", "is removed from this device")));
                self.go(Screen::Home);
                vec![Action::Save]
            }
            Some(Confirm::Force { host, kind, .. }) => {
                self.focus = if self.station_origin == crate::station_offer::Origin::Banner && kind == StationKind::Update {
                    Target::Connect
                } else {
                    Target::Setting(if kind == StationKind::Update { Setting::StationUpdate } else { Setting::StationRestart })
                };
                self.start_station(host, kind, true)
            }
            None => Vec::new(),
        }
    }

    /// La Station de l'ordinateur choisi, si elle a répondu.
    pub fn station(&self, id: &str) -> Option<&StationLive> {
        self.live.get(id).and_then(|l| l.station.as_ref())
    }

    /// Par le relais : l'ordinateur n'est joignable que par lui (« Hors de chez vous »), ou une de ses sessions y
    /// passe (puce « Par le relais »). Admin refuse alors le redémarrage et la mise à jour de la Station : l'app ne les
    /// propose pas, et dit pourquoi (`STATION_VIA_RELAY`).
    pub fn station_via_relay(&self, id: &str) -> bool {
        self.live.get(id).is_some_and(|l| l.online == Online::Away) || self.sessions.iter().any(|s| s.host == id && s.guest.is_none() && s.via_relay())
    }

    /// Redémarrer ou mettre à jour la Station se peut : elle répond (sur le réseau, jamais par le relais), elle le
    /// connaît, rien n'est déjà en cours.
    pub fn station_ready(&self, id: &str) -> bool {
        let online = self.live.get(id).is_some_and(|l| l.online == Online::Online);
        let busy = self.station_op.as_ref().is_some_and(|o| o.busy());
        online && !busy && !self.station_via_relay(id) && self.station(id).is_some_and(|s| s.supported && !s.installing && !s.restarting)
    }

    /// Mettre à jour la Station se peut : de même, et hors de chez soi quand elle laisse cet appareil le faire.
    pub fn update_ready(&self, id: &str) -> bool {
        let far = self.live.get(id).is_some_and(|l| l.online == Online::Away && l.far_update) && self.station_op.as_ref().is_none_or(|o| !o.busy());
        self.station_ready(id) || far && self.station(id).is_some_and(|s| s.supported && !s.installing && !s.restarting)
    }

    /// Une mise à jour lancée de loin : la Station vient d'être relue par le relais. En place, elle le dit ; sinon on attend.
    pub fn station_seen_from_afar(&mut self, id: &str) {
        let Some(version) = self.station(id).filter(|s| !s.installing && !s.restarting).map(|s| s.version.clone()) else { return };
        let Some(op) = self.station_op.as_mut().filter(|o| o.host == id && o.kind == StationKind::Update) else { return };
        if let StationStep::Waiting { target: Some(t), .. } = &op.step && *t == version {
            op.step = StationStep::Done(format!("KyberNow Station {version} {}", tr("est en place.", "is installed.")));
        }
    }

    /// La Station refuse la lecture d'une mise à jour lancée de loin : le suivi s'arrête, sans redemander.
    pub fn station_refused_from_afar(&mut self, id: &str) {
        if self.station_waiting() == Some(id) && let Some(op) = self.station_op.as_mut() {
            op.step = StationStep::Failed(kybernow_ui::station_offer::follow_refused());
        }
    }

    pub(crate) fn start_station(&mut self, host: String, kind: StationKind, force: bool) -> Vec<Action> {
        self.station_op = Some(StationOp { host: host.clone(), kind, step: StationStep::Asking });
        vec![Action::Station { host, kind, force }]
    }

    /// La réponse d'Admin à un redémarrage ou une mise à jour : accepté (la
    /// version visée), ou refusé.
    pub fn station_reply(&mut self, host: &str, kind: StationKind, r: Result<Option<String>, StationRefusal>) {
        if self.station_op.as_ref().is_none_or(|o| o.host != host || o.kind != kind) {
            return;
        }
        // Coupé en chemin : la Station a pu s'y mettre, la version annoncée s'attend.
        let r = if r == Err(StationRefusal::Cut) { Ok(None) } else { r };
        // Lancée par l'avis : un refus reste sur sa ligne.
        if self.notice_refused(host, &r) {
            return;
        }
        let step = match r {
            Ok(version) => {
                let target = version.filter(|v| !v.is_empty()).or_else(|| self.station(host).and_then(|s| s.update_version.clone()));
                StationStep::Waiting { since: Instant::now(), target: if kind == StationKind::Update { target } else { None }, saw_down: false }
            }
            Err(StationRefusal::InSession(device)) => {
                self.station_op = None;
                let device = device.filter(|d| !d.is_empty()).unwrap_or_else(|| tr("Un appareil", "A device").into());
                self.open_confirm(Confirm::Force { host: host.into(), kind, device });
                return;
            }
            Err(StationRefusal::TooSoon) => StationStep::Failed(tr("La Station vient de redémarrer. Réessayez dans une minute.", "The Station has just restarted. Try again in a minute.").into()),
            Err(StationRefusal::RequiresSetup) => {
                let v = self.station(host).and_then(|s| s.update_version.clone()).unwrap_or_default();
                StationStep::Failed(requires_setup_text(&v))
            }
            Err(StationRefusal::Unsupported) => StationStep::Failed(too_old_text().into()),
            Err(StationRefusal::Cut) => return,
            Err(StationRefusal::Other(m)) => StationStep::Failed(m),
        };
        if let Some(o) = self.station_op.as_mut() {
            o.step = step;
        }
    }

    /// Un réveil est en cours pour cet ordinateur (2 min au plus).
    pub fn is_waking(&self, id: &str) -> bool {
        self.waking.as_ref().is_some_and(|(h, t)| h == id && t.elapsed().as_secs() < 120)
    }

    /// Les autres ordinateurs « Hors de chez vous » : le réveil d'un ordinateur se leur demande par le relais.
    pub fn away_hosts(&self, but: &str) -> Vec<Host> {
        self.store.hosts.iter().filter(|h| h.id != but && self.live.get(&h.id).is_some_and(|l| l.online == Online::Away)).cloned().collect()
    }

    /// Hors ligne, après « Réveiller l'ordinateur » : à la place de la phrase du profil.
    pub fn wake_note(&self, id: &str) -> Option<&str> {
        let (_, text, silent) = self.wake_note.as_ref().filter(|(h, ..)| h == id)?;
        let offline = self.live.get(id).is_some_and(|l| l.online == Online::Offline);
        offline.then_some(if self.is_waking(id) { text } else { silent })
    }

    /// L'ordinateur qu'on réveille, sondé toutes les 2 s.
    pub fn waking_host(&self) -> Option<&str> {
        self.waking.as_ref().filter(|(_, t)| t.elapsed().as_secs() < 120).map(|(h, _)| h.as_str())
    }

    /// L'ordinateur dont l'app attend le retour de la Station (sondé toutes les 2 s).
    pub fn station_waiting(&self) -> Option<&str> {
        self.station_op.as_ref().filter(|o| matches!(o.step, StationStep::Waiting { .. })).map(|o| o.host.as_str())
    }

    /// Une réponse (ou un silence) de la Station attendue : revenue, à la
    /// bonne version pour une mise à jour ; trop longtemps absente.
    pub fn station_progress(&mut self, id: &str) {
        let online = self.live.get(id).is_some_and(|l| l.online == Online::Online);
        let st = self.station(id).cloned();
        let Some(op) = self.station_op.as_mut().filter(|o| o.host == id) else { return };
        let StationStep::Waiting { since, target, saw_down } = &mut op.step else { return };
        let elapsed = since.elapsed().as_secs();
        let busy = st.as_ref().is_none_or(|s| s.restarting || s.installing);
        if !online || busy {
            *saw_down = true;
        }
        let late = if op.kind == StationKind::Update { 600 } else { 180 };
        let step = match (op.kind, online && !busy, st) {
            (StationKind::Restart, true, _) if *saw_down || elapsed >= 20 => Some(StationStep::Done(tr("La Station a redémarré.", "The Station has restarted.").into())),
            (StationKind::Update, true, Some(s)) if target.as_deref().is_some_and(|t| t == s.version) || (target.is_none() && *saw_down) => {
                Some(StationStep::Done(format!("{} {} {}", tr("KyberNow Station", "KyberNow Station"), s.version, tr("est en place.", "is installed."))))
            }
            (StationKind::Update, true, Some(_)) if *saw_down && elapsed >= 120 => Some(StationStep::Failed(tr("La mise à jour n'a pas abouti. Ouvrez Admin pour en savoir plus.", "The update did not complete. Open Admin to find out more.").into())),
            _ if elapsed >= late => Some(StationStep::Failed(tr("La Station tarde à revenir. Ouvrez Admin pour en savoir plus.", "The Station is taking a while to come back. Open Admin to find out more.").into())),
            _ => None,
        };
        if let Some(s) = step {
            op.step = s;
        }
    }

    pub fn start_add(&mut self) {
        self.add = AddState { claimed: None,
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
            link: String::new(),
            address: self.add.address.clone(),
            mac: String::new(),
            message: None,
            busy: false,
            started: Instant::now(),
        };
        self.go(Screen::Add);
    }

    /// Fin de la saisie de l'adresse MAC : retour aux réglages de l'ordinateur, sur sa ligne.
    fn leave_mac(&mut self) {
        self.add.step = AddStep::Code;
        self.add.message = None;
        self.screen = Screen::Settings;
        self.screen_since = Instant::now();
        self.focus = Target::Setting(Setting::WakeMac);
    }

    /// L'ordinateur de la session ne crée pas les manettes : l'avis bref, une fois par session, à l'arrivée de
    /// l'image si une manette est branchée (`pads`), sinon quand la première se branche (docs/link-ui.md, « Manettes
    /// indisponibles »). Jamais pour un invité, un emprunt ou une console (l'app ne lit pas leur `/api/stream/info`).
    pub fn pads_unavailable_notice(&mut self, id: SessionId, pads: usize) {
        let Some(s) = self.session_by(id) else { return };
        let unavailable = self.live.get(&s.host).is_some_and(|l| l.pads_unavailable);
        if !unavailable || s.visitor() || s.pads_unavailable_said || s.opened_at.is_none() || pads == 0 {
            return;
        }
        let Some(s) = self.session_by_mut(id) else { return };
        s.pads_unavailable_said = true;
        s.notice = Some((pads_unavailable_notice().into(), Instant::now()));
    }

    /// L'ordinateur de cette session est une Station Mac (`os` gardé pour chaque ordinateur) : le menu Touches
    /// propose celles du Mac. Un invité, un emprunt ou une console : jamais (l'app ne connaît pas leur système).
    pub fn session_mac(&self, s: &SessionUi) -> bool {
        !s.visitor() && self.store.host(&s.host).and_then(|h| h.os.as_deref()).is_some_and(station_is_mac)
    }

    fn menu(&mut self, item: MenuItem) -> Vec<Action> {
        match item {
            MenuItem::PsSettings => return self.activate(Target::BarPsSettings),
            MenuItem::PsRest => return self.activate(Target::BarPsRest),
            MenuItem::Profile(Profile::Auto) if self.session_auto_pending() => {
                if let Some(s) = self.session_mut() {
                    s.menu = false;
                }
                return Vec::new();
            }
            _ => {}
        }
        let Some(s) = Self::active_in(&mut self.sessions, self.active) else { return Vec::new() };
        let id = s.id;
        match item {
            MenuItem::Resume => {
                s.menu = false;
                Vec::new()
            }
            MenuItem::Profile(p) => {
                s.profile = p;
                s.menu = false;
                self.remember_profile(p);
                vec![Action::SetProfile(id, p), Action::Save]
            }
            MenuItem::Hdr => self.session_hdr(true),
            MenuItem::PyroWaveHevc => {
                s.menu = false;
                self.pyrowave_to_hevc()
            }
            MenuItem::Sound => {
                s.muted = !s.muted;
                vec![Action::Mute(id, s.muted)]
            }
            // À la manette, estompé, il reste choisissable : la raison en capsule.
            MenuItem::Mic => self.toggle_mic(id, true),
            // La tuile bascule et dit le nouveau choix dans son sous-titre ; le menu reste ouvert.
            MenuItem::Pen => self.toggle_pen(id, false),
            MenuItem::PadMouse => {
                s.pad_mouse = !s.pad_mouse;
                s.menu = false;
                vec![Action::PadMouse(id, s.pad_mouse)]
            }
            MenuItem::Keyboard => {
                s.menu = false;
                vec![Action::OpenKeyboard(Some(id))]
            }
            MenuItem::Keys => {
                s.keys = true;
                self.focus = Target::Shortcut(0);
                Vec::new()
            }
            // « Raccourcis » : la liste par-dessus le menu, qui reste dessous (B y revient).
            MenuItem::Shortcuts => {
                s.shortcuts = true;
                self.shortcuts_scroll = 0.0;
                self.focus = Target::ShortcutsRow(0);
                Vec::new()
            }
            MenuItem::Stats => {
                s.toggle_stats();
                s.menu = false;
                Vec::new()
            }
            MenuItem::Light => {
                s.light = !s.light;
                s.menu = false;
                vec![Action::Light(id, s.light)]
            }
            MenuItem::Gamepads => {
                self.back_to = Screen::Session;
                self.go(Screen::Gamepads);
                Vec::new()
            }
            // « Partager » : le menu se ferme, le panneau du partage s'ouvre sur l'image.
            MenuItem::Share => {
                s.menu = false;
                self.share_button(true)
            }
            // « Qualité de l'image » (invité) : le menu se ferme, les cinq choix s'ouvrent sur l'image ; B revient au menu.
            MenuItem::Quality => {
                let Some(q) = s.guest.as_ref().map(|g| g.quality) else { return Vec::new() };
                s.menu = false;
                s.share_panel = true;
                self.focus = Target::QualityPick(q);
                vec![Action::ReleaseAll(id)]
            }
            // « Écran » (qui regarde, plusieurs écrans) : le menu se ferme, la liste s'ouvre sur l'image ; B revient au menu.
            MenuItem::Screen => {
                let Some(display) = s.watch().map(|w| w.display) else { return Vec::new() };
                s.menu = false;
                s.watch_panel = true;
                self.focus = Target::ScreenPick(display);
                vec![Action::ReleaseAll(id)]
            }
            // « Par le relais » : le chemin de la session, rien à choisir.
            MenuItem::Route => Vec::new(),
            // « Prêter l'ordinateur… » : le menu se ferme, le panneau du prêt s'ouvre sur l'image.
            MenuItem::Lend => {
                s.menu = false;
                self.lend_button(true)
            }
            MenuItem::GiveBack => self.give_back_ask(),
            MenuItem::Record => self.recording_toggle(true),
            MenuItem::PsSettings | MenuItem::PsRest => Vec::new(),
            MenuItem::Disconnect => vec![Action::Disconnect(id)],
        }
    }

    // MARK: - Prêt de l'ordinateur

    /// L'ordinateur appairé `id` est prêté (vu sur l'accueil, hors session) : « Reprendre l'ordinateur ».
    pub fn host_lent(&self, id: &str) -> bool {
        self.live.get(id).and_then(|l| l.lend_view.as_ref()).is_some_and(LendHostView::lent)
    }

    /// Ce que « Prêter l'ordinateur… » peut faire avec l'ordinateur de cette session (`None` : pas encore su).
    pub fn lend_avail(&self, s: &SessionUi) -> Option<LendAvail> {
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
        vec![Action::TextInput]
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
        if fp.is_none() || fingerprint::same_opt(Some(known), fp.as_deref()) { return Ok(Some(known.clone())) }
        Err(kybernow_ui::lend::other_station(&b.host))
    }

    /// « Emprunter » (ou « Demander à {hôte} ») sur la carte de l'ordinateur emprunté choisi. Sans mot de passe retenu
    /// ni donné depuis le lancement, le formulaire du compte d'ami le redemande.
    fn borrow_go(&mut self) -> Vec<Action> {
        let Some(b) = self.selected_borrowed().cloned() else { return Vec::new() };
        if self.borrow.busy && self.borrow.id == b.id {
            return Vec::new();
        }
        let state = self.lend_live.get(&b.id).and_then(|l| l.state);
        if state.is_some_and(|s| !s.borrowable()) {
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

    /// L'emprunt est refusé (ou la Station ne répond pas) : le texte du cœur, sous « Rejoindre » ou sur la carte.
    /// Le mot de passe d'un compte refusé : sa fenêtre, tout de suite. Un code refusé au retour : le prêt a fini.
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
    /// l'écran : le pilote garde alors le code et ouvre la saisie de texte.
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
                self.invitation_failed_now(nothing_answers());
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

    /// « Annuler » (ou retour) : « Rejoindre un partage » revient, son code toujours là ; une réponse en route ne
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
    pub fn invitation_added(&mut self, attempt: u32, host: Host) -> Vec<Action> {
        let name = host.name.clone();
        let id = self.store.put_known(host);
        self.toast(invitation_added_notice(&name));
        if self.invitation_current(attempt) {
            self.invitation = InvitationForm { attempt: self.invitation.attempt, ..InvitationForm::default() };
            self.join = JoinState { name: self.join.name.clone(), quality: self.join.quality, attempt: self.join.attempt, ..JoinState::new() };
            self.add.step = AddStep::Code;
            self.store.selected = Some(id);
            self.go(Screen::Home);
        }
        vec![Action::Save, Action::Poll]
    }

    /// Le mot de passe est refusé (ou la Station ne répond pas) : le texte, sous le champ.
    pub fn invitation_failed(&mut self, attempt: u32, message: String) {
        if self.invitation_current(attempt) { self.invitation_failed_now(message) }
    }

    fn invitation_failed_now(&mut self, message: String) {
        self.invitation.busy = false;
        self.invitation.message = Some(message);
        if !self.layout.console() {
            self.focus = Target::InvitationPassword;
        }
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
    /// choisie (`lend::status`), qui les vérifie et dit le prénom de l'hôte et l'état de l'ordinateur.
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
            (None, None) => self.found.get(f.station).map(|s| (to(&s.address, s.port, &None, &None), s.fingerprint.clone())).or_else(|| parse_address(typed, Some(ADMIN_PORT)).map(|(a, p)| (to(&a, p, &None, &None), None))),
        };
        let Some((target, fp)) = target else {
            self.friend.message = Some(if typed.is_empty() { tr("Aucune Station trouvée sur ce réseau pour l'instant.", "No Station found on this network yet.").into() } else { nothing_answers() });
            return Vec::new();
        };
        if f.login.trim().is_empty() || f.password.is_empty() {
            let field = if f.login.trim().is_empty() { FriendField::Login } else { FriendField::Password };
            self.friend.field = field;
            self.focus = match (self.layout.console(), field) {
                (false, FriendField::Login) => Target::FriendLogin,
                (false, FriendField::Password) => Target::FriendPassword,
                (true, _) => Target::Key('q'),
            };
            return Vec::new();
        }
        let fp = match self.trusted(&target.address, target.port, f.login.trim(), fp) {
            Ok(fp) => fp,
            Err(why) => {
                (self.friend.busy, self.friend.message) = (false, Some(why));
                return Vec::new();
            }
        };
        // Ni un lien ni l'annonce du réseau ne suffisent : l'empreinte se compare une fois, sauf celle d'un ordinateur déjà connu.
        let sure = f.editing.is_some() || self.store.borrowed_like(&target.address, target.port, f.login.trim(), fp.as_deref()).is_some_and(|b| b.fingerprint.is_some());
        let (address, port) = (target.address.clone(), target.port);
        (self.friend.to, self.friend.busy, self.friend.message) = (Some(target), true, None);
        match fp.filter(|_| sure) {
            Some(fp) => self.friend_send(fp),
            None => vec![Action::FriendProbe { address, port }],
        }
    }

    /// L'identifiant et le mot de passe partent, à la Station qui a cette empreinte et à aucune autre.
    fn friend_send(&mut self, fingerprint: String) -> Vec<Action> {
        let f = &mut self.friend;
        let Some(FriendTo { address, port, relay, sid }) = f.to.clone() else { return Vec::new() };
        (f.busy, f.message) = (true, None);
        vec![Action::FriendAdd { address, port, fingerprint, relay, sid, login: f.login.trim().to_string(), password: f.password.clone(), remember: f.remember, editing: f.editing.clone() }]
    }

    /// L'empreinte que présente la Station (`None` : elle ne répond pas) : à comparer à l'œil. Rien n'est encore parti.
    pub fn friend_probed(&mut self, address: String, port: u16, fingerprint: Option<String>) {
        if !self.friend_waited() || !self.friend.to.as_ref().is_some_and(|t| t.address == address && t.port == port) { return }
        // Hors de portée, un lien qui passe par le relais : l'empreinte à comparer est celle que le relais exigera.
        let link = self.friend.invite.as_ref().filter(|_| self.friend.editing.is_none());
        let announced = self.found.get(self.friend.station).filter(|_| link.is_none() && self.friend.editing.is_none()).and_then(|s| s.fingerprint.clone());
        let away = link.filter(|i| i.relay.is_some() && i.sid.is_some()).and_then(|i| i.fingerprint.clone());
        let differs = link.and_then(|i| i.fingerprint.as_deref()).or(announced.as_deref()).zip(fingerprint.as_deref()).is_some_and(|(said, seen)| !fingerprint::same_opt(Some(said), Some(seen)));
        let Some(fingerprint) = fingerprint.or(away) else { return self.friend_failed(nothing_answers()) };
        self.friend.busy = false;
        if differs { self.friend.password.clear() }
        self.add.step = AddStep::FriendVerify { address, port, fingerprint };
        (self.add.message, self.add.differs) = (None, differs);
        self.go(Screen::Add);
    }

    /// La réponse sur un compte d'ami est encore attendue : sa page n'a pas été quittée.
    fn friend_waited(&self) -> bool {
        self.screen == Screen::Add && self.add.step == AddStep::Friend && self.friend.busy
    }

    /// L'ordinateur à cette adresse a répondu : son empreinte se compare à l'œil, qu'un lien l'ait donnée ou non. Une autre
    /// que celle du lien, ou que celle de l'ordinateur déjà connu là, arrête tout.
    pub fn probed(&mut self, address: String, port: u16, answer: Result<String, String>) {
        if !self.probe_waited(&address, port) { return }
        self.add.busy = false;
        let fingerprint = match answer {
            Ok(fp) => fp,
            Err(why) => return self.add.message = Some(why),
        };
        let claimed = self.add.claimed.as_ref().filter(|c| c.0 == address && c.1 == port).map(|c| c.2.clone());
        if claimed.is_some() && !kybernow_rules::fingerprint::same_opt(claimed.as_deref(), Some(&fingerprint)) {
            self.add.message = Some(tr("L'ordinateur qui répond à cette adresse n'est pas celui du lien. Ouvrez Admin sur l'ordinateur voulu et copiez son lien de nouveau.", "The computer answering at this address isn't the one in the link. Open Admin on the computer you want and copy its link again.").into());
            return;
        }
        (self.add.step, self.add.message) = (AddStep::Verify { address, port, fingerprint }, None);
        self.go(Screen::Add);
    }

    /// Le code attend la réponse d'un autre ordinateur que celui qui vient d'accepter : une demande d'avant a abouti trop tard.
    pub fn asks_another(&self, host: &crate::model::Host) -> bool {
        let asked = self.add.verified.as_ref().map(|v| &v.0).or(self.add.only.as_ref());
        self.add.step == AddStep::Code && !self.add.declined && asked.is_some_and(|a| *a != host.address)
    }

    /// Admin a accepté le code. Encore sur la page qui l'attend : l'ordinateur est ajouté, et la page le dit. Partis ailleurs
    /// entre-temps : il est gardé, un mot le dit, et rien ne change d'écran.
    pub fn pair_accepted(&mut self, host: crate::model::Host) {
        if !self.asks_another(&host) && (self.setup.active || self.sessions.is_empty() && self.screen == Screen::Add && matches!(self.add.step, AddStep::Code | AddStep::Verify { .. } | AddStep::Access { .. })) {
            self.paired(host);
            return;
        }
        let name = host.name.clone();
        self.store.put_known(host);
        self.toast(format!("{name} {}", tr("est ajouté", "added")));
    }

    /// La réponse d'une adresse est encore attendue : la page n'a pas été quittée, ni l'adresse changée.
    pub fn probe_waited(&self, address: &str, port: u16) -> bool {
        let typed = self.add.address.trim();
        self.screen == Screen::Add && self.add.step == AddStep::Address && self.add.busy && parse_address(typed, None).map_or(typed == address, |(a, p)| a == address && p == port)
    }

    /// La Station a reconnu le compte d'ami : l'ordinateur est gardé (son mot de passe s'il est retenu, sinon le temps
    /// du lancement) et choisi sur l'accueil ; un mot de passe redemandé lance « Emprunter » aussitôt.
    pub fn friend_added(&mut self, b: crate::model::Borrowed, live: LendLive, password: String) -> Vec<Action> {
        // Quitté entre-temps : rien ne s'ajoute, rien ne s'emprunte.
        if !self.friend_waited() { return Vec::new() }
        self.friend.busy = false;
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
    pub fn friend_failed(&mut self, message: String) {
        if !self.friend_waited() { return }
        self.friend.busy = false;
        self.friend.message = Some(message);
    }

    /// « Rendre l'ordinateur » : la confirmation « Rendre l'ordinateur à {hôte} ? ».
    fn give_back_ask(&mut self) -> Vec<Action> {
        let Some(s) = self.session_mut() else { return Vec::new() };
        let Some(b) = &s.borrow else { return Vec::new() };
        let c = Confirm::GiveBack { session: s.id, host: b.host.clone() };
        s.menu = false;
        s.bar_menu = None;
        let id = s.id;
        self.open_confirm(c);
        vec![Action::ReleaseAll(id)]
    }

    /// « Revenir » sur la carte de fin d'une session d'emprunt : la session se ferme, le même emprunt repart
    /// (« Préparation de l'ordinateur… » sur l'écran d'où il venait).
    fn come_back(&mut self) -> Vec<Action> {
        let Some(s) = self.session() else { return Vec::new() };
        let Some(b) = s.borrow.clone() else { return Vec::new() };
        let id = s.id;
        self.close_session(id);
        match &b.source {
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
            }
            BorrowSource::Account { id: bid, .. } => {
                self.store.selected = Some(bid.clone());
                // Son mot de passe a été refusé depuis : il se redemande, l'ancien ne repart pas.
                if self.sessions.is_empty() && self.lend_refused.contains(bid) && let Some(b) = self.store.borrowed(bid).cloned() {
                    return self.ask_password(&b, None);
                }
                self.borrow = BorrowUi { id: bid.clone(), busy: true, attempt: self.borrow.attempt + 1, ..BorrowUi::default() };
                self.go(Screen::Home);
            }
        }
        if !self.sessions.is_empty() {
            // D'autres sessions continuent : l'écran revient à elles, l'emprunt se suit sur l'accueil (rien ne s'y perd).
            self.screen = Screen::Session;
        }
        let source = match &b.source {
            BorrowSource::Code { .. } => BorrowSource::Code { attempt: self.join.attempt },
            BorrowSource::Account { id, .. } => BorrowSource::Account { id: id.clone(), attempt: self.borrow.attempt },
        };
        vec![Action::ComeBack(source)]
    }

    /// Le préavis de 2 minutes d'une session d'emprunt : l'avis, et le temps restant de la barre suit l'heure de la fin.
    pub fn lend_notice(&mut self, id: SessionId, text: String, at: u64) {
        let Some(s) = self.session_by_mut(id) else { return };
        if let Some(b) = s.borrow.as_mut() {
            b.notice = Some(at);
        }
        s.notice = Some((text, Instant::now()));
    }

    /// Le prêt a fini la session d'emprunt (« {hôte} a repris l'ordinateur. »…) : la carte de fin n'offre pas de revenir.
    pub fn lend_ended(&mut self, id: SessionId, text: String) {
        if let Some(b) = self.session_by_mut(id).and_then(|s| s.borrow.as_mut()) {
            b.ended_by_lend = true;
            b.end_text = Some(text).filter(|t| !t.is_empty());
        }
    }

    /// Le prêt de cet emprunt coupé a fini : on ne peut plus y revenir.
    pub fn loan_over(&mut self, id: SessionId) {
        let Some(s) = self.session_by_mut(id).filter(|s| matches!(s.phase, Phase::Ended { error: Some(_) })) else { return };
        if s.borrow.as_ref().is_none_or(|b| b.ended_by_lend) { return }
        let text = crate::i18n::core_text("lend.end_over", &[]);
        s.phase = Phase::Ended { error: Some(text.clone()) };
        self.lend_ended(id, text);
    }

    /// La session de l'hôte `id` finit sans erreur : ce qu'il faut demander à la Station avant d'en dire la raison.
    pub fn lend_after(&self, id: SessionId) -> Option<Action> {
        let s = self.session_by(id).filter(|s| !s.visitor() && s.idle_end.is_none())?;
        if self.lend_avail(s).is_some_and(|a| a != LendAvail::Available) { return None }
        let expected = s.lend_accepted || s.lend.as_ref().is_some_and(|v| v.state != LendHostState::Free || v.code.is_some() || v.notice.is_some() || !v.requests.is_empty());
        Some(Action::LendAfter { host: s.host.clone(), expected })
    }

    /// La session `id` finit sans erreur, sans qu'on l'ait quittée ici : finie d'ailleurs. Rien à dire à qui n'a pas vu
    /// l'image, ni à un invité ou à un ami, dont la fin a sa propre phrase.
    pub fn ended_elsewhere(&mut self, id: SessionId) -> Option<String> {
        let s = self.session_by_mut(id).filter(|s| !s.quit && s.opened_at.is_some() && !s.visitor() && s.idle_end.is_none())?;
        s.elsewhere = true;
        Some(kybernow_ui::textes::tx("session.openElsewhere.anotherDeviceTookOverOr").into())
    }

    /// La vue du prêt, relue. `asked` : combien de demandes étaient parties avant elle.
    pub fn lend_seen(&mut self, host: &str, asked: u32, mut v: LendHostView) {
        if self.lend_home_busy || asked != self.lend_asked { return }
        for s in self.sessions.iter_mut().filter(|s| s.host == host) { s.lend_wait = None }
        let Some(live) = self.live.get_mut(host) else { return };
        v.keep_relay_since(live.lend_view.as_ref());
        let lent = v.state != LendHostState::Free;
        live.lend_view = Some(v);
        // Ni un autre appareil, ni Admin : l'ordinateur est prêté, et l'accueil le dit.
        if lent && let Some(id) = self.sessions.iter().find(|s| s.elsewhere && s.host == host).map(|s| s.id) {
            self.close_session(id);
            if self.sessions.is_empty() { self.go(Screen::Home) }
        }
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

    /// « Prêter l'ordinateur… » : le bouton de la barre (`menu` faux, à la souris) ou la tuile du menu. Il ouvre le
    /// panneau du prêt ; le prêt impossible (Station trop ancienne, prêt coupé), le panneau se réduit à la raison.
    fn lend_button(&mut self, menu: bool) -> Vec<Action> {
        let Some(s) = self.session() else { return Vec::new() };
        if s.visitor() {
            return Vec::new();
        }
        let (id, shown) = (s.id, s.lend_overlay());
        let overlay = menu || self.layout.console();
        let first_request = s.lend.as_ref().is_some_and(|v| !v.requests.is_empty());
        let has_code = s.lend.as_ref().is_some_and(|v| v.code.is_some());
        let blocked = self.lend_avail(s).is_some_and(|a| a != LendAvail::Available);
        let Some(s) = self.session_mut() else { return Vec::new() };
        if shown {
            s.lend_panel = false;
            s.bar_menu = None;
            return Vec::new();
        }
        s.lend_error = None;
        s.bar_menu = None;
        if overlay {
            s.lend_panel = true;
        } else {
            s.bar_menu = Some(BarMenu::Lend);
        }
        self.focus = if blocked {
            Target::LendClose
        } else if first_request {
            Target::LendAccept(0)
        } else if has_code {
            Target::LendCancelCode
        } else {
            Target::LendCreate
        };
        if overlay { vec![Action::ReleaseAll(id)] } else { Vec::new() }
    }

    /// Une demande de l'hôte à Admin pour le prêt (une à la fois, jusqu'à la réponse).
    pub fn lend_op(&mut self, id: SessionId, op: LendOp) -> Vec<Action> {
        let Some(s) = self.session_by_mut(id) else { return Vec::new() };
        if s.lend_busy {
            return Vec::new();
        }
        s.lend_busy = true;
        s.lend_error = None;
        s.lend_accepted |= matches!(op, LendOp::Answer(_, true, _));
        vec![Action::Lend(id, op)]
    }

    /// Les demandes nouvelles et le créneau qui commence : l'avis bref (« Léa veut emprunter l'ordinateur. »), sauf
    /// quand le panneau du prêt est ouvert (il les montre).
    fn notice_lend(&mut self, id: SessionId, before: Option<&LendHostView>) {
        let Some(s) = self.session_by_mut(id) else { return };
        let Some(v) = &s.lend else { return };
        let known = |rid: &str| before.is_some_and(|b| b.requests.iter().any(|r| r.id == rid));
        let fresh = v.requests.iter().find(|r| !known(&r.id)).map(LendRequestUi::line);
        let slot = v.slot_notice().filter(|_| before.is_none_or(|b| b.notice != v.notice));
        if let Some(text) = fresh.filter(|_| !s.lend_overlay()).or(slot) {
            s.notice = Some((text, Instant::now()));
        }
    }

    /// La réponse d'Admin à une demande du prêt (la vue telle qu'elle est maintenant), ou ce qu'Admin a refusé.
    pub fn lend_reply(&mut self, id: SessionId, r: Result<LendHostView, String>) {
        let Some(s) = self.session_by_mut(id) else { return };
        s.lend_busy = false;
        match r {
            Ok(mut v) => {
                v.keep_relay_since(s.lend.as_ref());
                let before = s.lend.replace(v);
                // La première réponse porte la durée réglée sur l'ordinateur ; ensuite, celle que l'on a choisie reste.
                if before.is_none() { s.lend_duration = s.lend.as_ref().map_or(LEND_DURATION_DEFAULT, LendHostView::duration) }
                s.lend_error = None;
                // Un code créé : le focus va à « Annuler le code » (à la manette, dans le panneau ouvert).
                let created = before.as_ref().is_none_or(|b| b.code.is_none()) && s.lend.as_ref().is_some_and(|v| v.code.is_some());
                if created && s.lend_overlay() && self.active == Some(id) {
                    self.focus = Target::LendCancelCode;
                }
                self.notice_lend(id, before.as_ref());
            }
            Err(e) => (s.lend_error, s.lend_accepted) = (Some(e), false),
        }
    }

    /// La vue du prêt du signe de vie de l'hôte (`Platform::on_lend`), quand elle change ; `None` : rien à dire.
    pub fn lend_changed(&mut self, id: SessionId, view: Option<LendHostView>) {
        let Some(s) = self.session_by_mut(id) else { return };
        if s.lend_busy {
            return;
        }
        let mut view = view;
        if let Some(v) = view.as_mut() {
            v.keep_relay_since(s.lend.as_ref());
        }
        let before = std::mem::replace(&mut s.lend, view);
        if before.is_none() && let Some(v) = &s.lend { s.lend_duration = v.duration() }
        self.notice_lend(id, before.as_ref());
    }

    // MARK: - Enregistrement de la session

    /// L'enregistrement tel que le dit le cœur (`Platform::on_recording`, quand il change) et l'avis bref à montrer
    /// (« Enregistrement lancé sur l'ordinateur. », « {nom} enregistre la session. »…). Un emprunt n'en montre rien.
    pub fn recording_changed(&mut self, id: SessionId, state: RecordingUi, notice: Option<String>) {
        let Some(s) = self.session_by_mut(id) else { return };
        if s.borrow.is_some() || s.console.is_some() {
            return;
        }
        s.recording = Some(state);
        if let Some(text) = notice {
            s.notice = Some((text, Instant::now()));
        }
    }

    /// Lancer ou arrêter (hôte) : le bouton ou la pastille de la barre (`menu` faux, à la souris), la tuile du menu
    /// ou Ctrl+Alt+Maj+R. Coupé dans Admin : rien à la souris (la raison est l'infobulle), la raison en avis
    /// ailleurs. Un invité, ou une Station qui n'enregistre pas : rien.
    pub fn recording_toggle(&mut self, menu: bool) -> Vec<Action> {
        let Some(s) = self.session_mut() else { return Vec::new() };
        if s.visitor() {
            return Vec::new();
        }
        let Some((blocked, active, disabled)) = s.recording.as_ref().map(|r| (r.blocked(), r.active, r.texts.disabled.clone())) else { return Vec::new() };
        if blocked {
            if menu {
                s.menu = false;
                s.notice = Some((disabled, Instant::now()));
            }
            return Vec::new();
        }
        if s.recording_busy {
            return Vec::new();
        }
        let record = !active;
        s.recording_busy = true;
        if menu {
            s.menu = false;
        }
        vec![Action::Recording(s.id, record)]
    }

    /// La réponse d'Admin : l'état tel qu'il est maintenant (l'avis vient du signe de vie qui suit), ou le refus,
    /// en avis bref (« PyroWave et AV1 ne s'enregistrent pas : passez en HEVC ou H.264. »…).
    pub fn recording_reply(&mut self, id: SessionId, r: Result<Option<RecordingUi>, String>) {
        let Some(s) = self.session_by_mut(id) else { return };
        let running = |s: &SessionUi| s.recording.as_ref().is_some_and(|r| r.active);
        let asked = std::mem::take(&mut s.recording_busy) && !running(s);
        match r {
            Ok(Some(state)) => s.recording = Some(state),
            Ok(None) => {}
            Err(text) => s.notice = Some((text, Instant::now())),
        }
        if asked && running(s) { self.clap = true }
    }

    /// Une session montre l'enregistrement en cours dans un dessin qui bouge (barre ouverte, menu) : la fenêtre se
    /// redessine (le temps, chaque seconde ; le rond qui bat).
    pub fn recording_redraw(&self) -> bool {
        self.sessions.iter().any(|s| s.recording.as_ref().is_some_and(|r| r.active) && (s.bar || s.menu))
    }

    /// La réponse d'Admin à « Reprendre l'ordinateur » depuis l'accueil : la vue du prêt de l'ordinateur, ou le refus.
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

    // MARK: - Réglages

    /// Les lignes d'une rubrique, pour les trois interfaces.
    pub fn rows(&self, section: Section) -> Vec<Row> {
        if matches!(section, Section::PsPicture | Section::PsControls) {
            return self.ps_rows(section);
        }
        let m = &self.machine;
        let choice = |setting, label: &str, hint: String, options: Vec<String>, current: usize, disabled: Vec<bool>| Row {
            setting,
            label: label.to_string(),
            hint,
            kind: RowKind::Choice { options, current, disabled, tags: Vec::new() },
            enabled: true,
            tag: None,
        };
        let toggle = |setting, label: &str, hint: String, on: bool| Row { setting, label: label.to_string(), hint, kind: RowKind::Toggle(on), enabled: true, tag: None };
        let info = |label: &str, hint: String, value: String| Row { setting: Setting::Info, label: label.to_string(), hint, kind: RowKind::Info(value), enabled: true, tag: None };
        let button = |setting, text: &str, hint: String, style: ButtonStyle, enabled: bool| Row { setting, label: text.to_string(), hint, kind: RowKind::Button { text: text.to_string(), style }, enabled, tag: None };
        if section == Section::App {
            let lang = ["auto", "fr", "en"].iter().position(|v| *v == self.store.app.language).unwrap_or(0);
            let iface = ["auto", "desktop", "handheld", "tv"].iter().position(|v| *v == self.store.app.interface).unwrap_or(0);
            let update = match &self.update {
                UpdateState::Unknown => String::new(),
                UpdateState::Checking => tr("Recherche…", "Checking…").into(),
                UpdateState::UpToDate => tr("À jour", "Up to date").into(),
                UpdateState::Available { version, .. } => format!("{} {version} {}", tr("Version", "Version"), tr("disponible", "available")),
                UpdateState::Failed(e) => e.clone(),
            };
            let mut rows = vec![
                choice(
                    Setting::Interface,
                    tr("Interface", "Interface"),
                    tr("Auto : console en mode Jeu de SteamOS, bureau ailleurs.", "Auto: console in SteamOS Gaming Mode, desktop elsewhere.").into(),
                    vec!["Auto".into(), tr("Bureau", "Desktop").into(), tr("Portable", "Handheld").into(), tr("Salon", "Living room").into()],
                    iface,
                    vec![false; 4],
                ),
                choice(Setting::Language, tr("Langue", "Language"), tr("Auto : celle du système.", "Auto: the system's.").into(), vec!["Auto".into(), "Français".into(), "English".into()], lang, vec![false; 3]),
                choice(
                    Setting::UpdateChannel,
                    tr("Versions proposées", "Offered versions"),
                    if flatpak() {
                        tr("Le Flatpak ne se met pas à jour seul : l'app prévient quand une version est publiée.", "The Flatpak does not update itself: the app tells you when a version is published.").into()
                    } else {
                        tr("Le paquet .deb ne se met pas à jour seul : l'app prévient quand une version est publiée.", "The .deb package does not update itself: the app tells you when a version is published.").into()
                    },
                    vec![tr("Stables", "Stable").into(), tr("Aussi les bêtas", "Betas too").into()],
                    self.store.app.beta as usize,
                    vec![false; 2],
                ),
                Row { setting: Setting::CheckUpdate, label: format!("KyberNow Link {}", self.version), hint: update, kind: RowKind::Action(tr("Chercher", "Check").into()), enabled: true, tag: None },
            ];
            // « Micro » et « Réduire l'écho et le bruit », après l'interface (l'app n'a pas de « Son »).
            let at = rows.iter().position(|r| r.setting == Setting::Interface).map_or(rows.len(), |i| i + 1);
            for (k, r) in self.mic_app_rows().into_iter().enumerate() {
                rows.insert(at + k, r);
            }
            // À propos, en dernier : « Envoyer le journal ».
            rows.push(self.journal_row());
            return rows;
        }
        if section == Section::Accounts {
            return self.account_rows();
        }
        if section == Section::Shortcuts {
            return self.shortcuts_rows();
        }
        if section == Section::Gamepads {
            let n = self.pads.len();
            let hint = if n == 0 {
                tr("Aucune manette : branchez-la, ou associez-la en Bluetooth.", "No controller: plug it in, or pair it over Bluetooth.").to_string()
            } else {
                self.pads.iter().map(|p| format!("{}{} {}", tr("J", "P"), p.slot + 1, p.name)).collect::<Vec<_>>().join(" · ")
            };
            return vec![Row { setting: Setting::Pads, label: tr("Tester les manettes", "Test the controllers").into(), hint, kind: RowKind::Action(format!("{n}")), enabled: true, tag: None }];
        }
        if let Some(rows) = self.os_rows(section) {
            return rows;
        }
        let Some(h) = self.selected() else { return Vec::new() };
        let st = &h.settings;
        match section {
            Section::Profile => {
                let custom = st.custom();
                let mut options: Vec<String> = Profile::ALL.iter().map(|p| crate::ui::profile_label(*p).to_string()).collect();
                let mut disabled = vec![false; Profile::ALL.len()];
                // « Personnalisé » se lit, ne se choisit pas : il vient des réglages.
                if custom {
                    options.push(tr("Personnalisé", "Custom").into());
                    disabled.push(true);
                }
                let current = if custom { Profile::ALL.len() } else { Profile::ALL.iter().position(|p| *p == st.profile).unwrap_or(0) };
                let mut rows = vec![choice(Setting::Profile, tr("Profil", "Profile"), profile_phrase((!custom).then_some(st.profile)).into(), options, current, disabled)];
                rows.extend(self.auto_retest_row(st));
                rows
            }
            Section::Picture => {
                let (_, dh) = m.display;
                let pi = m.pi.as_ref();
                let (res, res_at) = definitions::choices(&HEIGHTS, m.display, (st.resolution_width, st.resolution));
                let res_labels: Vec<String> = res.iter().map(|r| if r.1 == 0 { format!("{} · {}", tr("Comme cet écran", "Match this display"), Machine::height_label(dh)) } else { definitions::label(*r) }).collect();
                // Au-delà de ce que la sortie affiche (Pi 3 : 1080p), grisé.
                let res_off: Vec<bool> = res.iter().map(|r| r.1 > m.max_height()).collect();
                let height = if st.resolution == 0 { dh } else { st.resolution };
                let fps = [0u32, 30, 60, 90, 120, 144];
                let fps_labels: Vec<String> = fps.iter().map(|f| if *f == 0 { format!("{} · {} Hz", tr("Comme cet écran", "Match this display"), m.refresh) } else { format!("{f} Hz") }).collect();
                let fps_off: Vec<bool> = fps.iter().map(|f| *f != 0 && *f > m.max_hz(height)).collect();
                // Sur le Pi, 120 Hz n'existe qu'en 1080p : l'étiquette le dit.
                let fps_tags: Vec<Option<Tag>> = fps.iter().map(|f| if pi.is_some_and(|p| p.generation >= 4) && *f == 120 { Tag::note("1080p") } else { None }).collect();
                // PyroWave : seulement si l'ordinateur le propose (ou s'il était déjà choisi : sa raison le dit).
                let pw_shown = h.pyrowave || st.codec == "pyrowave";
                let mut codecs = vec!["auto", "hevc", "h264", "av1"];
                let mut codec_labels: Vec<String> = vec!["Auto".into(), "HEVC".into(), "H.264".into(), "AV1".into()];
                if pw_shown {
                    codecs.push("pyrowave");
                    codec_labels.push("PyroWave".into());
                }
                let pw = self.codec_for(h) == "pyrowave";
                let hevc = self.codec_for(h) == "hevc" || pw;
                let hdr = self.hdr_ui(h);
                let hdr_lit = hdr.is_some_and(|u| u.lit());
                let codec_off: Vec<bool> = codecs.iter().map(|c| *c != "auto" && if *c == "pyrowave" { !(m.pyrowave && h.pyrowave) } else { !m.decodes(c) }).collect();
                let who = |hw: bool| if hw { Tag::hw(m.hw_name()) } else { Tag::cpu() };
                let mut codec_tags = vec![None, who(m.hw_hevc), who(m.hw_h264), if m.hw_av1 { Tag::hw(m.hw_name()) } else { None }];
                if pw_shown {
                    // Décodé par la carte graphique, sur le Pi aussi (V3D, pas son décodeur vidéo).
                    codec_tags.push(m.pyrowave.then(|| Tag::hw(tr("carte graphique", "graphics card"))).flatten());
                }
                let display = ["auto", "vsync", "immediate", "vrr"];
                let vrr_hint = match (pi, m.vrr) {
                    (Some(_), _) => tr("La sortie HDMI du Pi n'a pas de fréquence variable. Immédiat : chaque image dès qu'elle est décodée.", "The Pi's HDMI output has no variable refresh. Immediate: each frame as soon as it is decoded."),
                    (None, Some(true)) => tr("Fréquence variable : l'écran suit le rythme des images. Immédiat : l'image peut se déchirer.", "Variable refresh: the screen follows the pace of the frames. Immediate: the picture may tear."),
                    (None, Some(false)) => tr("Cet écran n'annonce pas la fréquence variable. Immédiat : chaque image dès qu'elle est décodée.", "This screen does not announce variable refresh. Immediate: each frame as soon as it is decoded."),
                    (None, None) => tr("Fréquence variable : quand l'écran et le système la permettent.", "Variable refresh: when the screen and the system allow it."),
                };
                let rates = bitrates(st.codec == "pyrowave");
                let br_labels: Vec<String> = rates.iter().map(|b| if *b == 0 { "Auto".into() } else { format!("{b} Mbit/s") }).collect();
                let (res_hint, fps_hint, codec_hint) = picture_hints(m);
                let (codec_hint, codec_warn) = self.pyrowave_codec_hint(h, codec_hint, pw_shown);
                let res_row = choice(Setting::Resolution, tr("Définition", "Resolution"), res_hint, res_labels, res_at, res_off);
                let mut fps_row = choice(Setting::Fps, tr("Fréquence", "Refresh rate"), fps_hint, fps_labels, fps.iter().position(|v| *v == st.fps).unwrap_or(0), fps_off);
                if let RowKind::Choice { tags, .. } = &mut fps_row.kind {
                    *tags = fps_tags;
                }
                let mut codec_row = choice(Setting::Codec, tr("Format vidéo", "Video format"), codec_hint, codec_labels, codecs.iter().position(|v| *v == st.codec).unwrap_or(0), codec_off);
                if let RowKind::Choice { tags, .. } = &mut codec_row.kind {
                    *tags = codec_tags;
                }
                // PyroWave en Wi-Fi ou par le relais : l'avertissement suit l'aide, la puce ambre le signale.
                codec_row.tag = codec_warn.map(|r| Tag { text: match r {
                    crate::pyrowave::Risk::Wifi => "Wi-Fi".into(),
                    crate::pyrowave::Risk::Relay => tr("hors de chez vous", "away from home").into(),
                }, kind: TagKind::Cpu });
                let mut rows = vec![
                    res_row,
                    fps_row,
                    toggle(
                        Setting::VirtualDisplay,
                        tr("Écran virtuel", "Virtual display"),
                        tr(
                            "L'ordinateur crée un écran à la taille de cet appareil pendant la session ; les siens s'éteignent, puis reviennent à la fin.",
                            "The computer creates a display sized for this device during the session; its own displays switch off, then come back at the end.",
                        )
                        .into(),
                        st.virtual_display,
                    ),
                    codec_row,
                    // Le HDR allumé : le 4:4:4 n'existe pas, la ligne est inactive avec sa raison.
                    if hdr_lit {
                        Row { setting: Setting::Yuv444, label: tr("Texte net (4:4:4)", "Sharp text (4:4:4)").into(), hint: hdr_no_444().into(), kind: RowKind::Toggle(false), enabled: false, tag: None }
                    } else {
                        Row {
                            setting: Setting::Yuv444,
                            label: tr("Texte net (4:4:4)", "Sharp text (4:4:4)").into(),
                            hint: if pw { crate::pyrowave::yuv444_help().into() } else { yuv444_hint(m, hevc) },
                            kind: RowKind::Toggle(st.yuv444 && hevc),
                            enabled: hevc,
                            tag: if hevc { who(m.hw_hevc444) } else { None },
                        }
                    },
                    choice(Setting::Bitrate, tr("Débit", "Bitrate"), tr("Auto : il suit la définition, la fréquence et le profil.", "Auto: it follows the resolution, the refresh rate and the profile.").into(), br_labels, rates.iter().position(|v| *v == st.mbps).unwrap_or(0), vec![false; rates.len()]),
                    // Profil Auto : sous le débit, « Choisi par le test du {date} ({réseau}). » et « Refaire le test ».
                    // Puis « Débit adaptatif » (docs/link-ui.md, « Profil Auto et débit adaptatif »).
                    toggle(Setting::Adaptive, crate::autotest::adaptive(), crate::autotest::adaptive_help(pw), st.adaptive),
                    choice(
                        Setting::Display,
                        tr("Affichage des images", "Frame display"),
                        vrr_hint.into(),
                        vec!["Auto".into(), tr("Synchronisé", "Synced").into(), tr("Immédiat", "Immediate").into(), tr("Fréquence variable", "Variable refresh").into()],
                        display.iter().position(|v| *v == st.display).unwrap_or(0),
                        vec![false, false, false, m.vrr == Some(false) || pi.is_some()],
                    ),
                    // « Garder la dernière image » (docs/link-ui.md, rubrique Image) : pour cet ordinateur.
                    toggle(Setting::KeepImage, tr("Garder la dernière image", "Keep the last image"), tr("L'accueil montre la dernière image de la session de cet ordinateur.", "The home screen shows the last image of this computer's session.").into(), st.keep_last_image),
                ];
                // « HDR », après le texte net, seulement sur un écran HDR ; inactif avec la raison de la puce.
                if let Some(u) = hdr {
                    let at = rows.iter().position(|r| r.setting == Setting::Yuv444).map_or(rows.len(), |i| i + 1);
                    rows.insert(at, Row { setting: Setting::Hdr, label: "HDR".into(), hint: if u.available() { hdr_setting_help() } else { u.help() }.into(), kind: RowKind::Toggle(u.lit()), enabled: u.available(), tag: None });
                }
                if let Some(r) = self.auto_retest_row(st) {
                    let at = rows.iter().position(|r| r.setting == Setting::Adaptive).unwrap_or(rows.len());
                    rows.insert(at, r);
                }
                // Écrans, sous Définition (multi-écrans : le bureau seulement).
                if self.multi_screens() {
                    rows.insert(1, self.displays_row(h));
                }
                if m.battery.is_some() {
                    rows.push(toggle(Setting::BatteryLight, tr("Alléger sur batterie", "Lighter on battery"), tr("Sur batterie : 60 images par seconde au plus, débit réduit.", "On battery: 60 frames per second at most, lower bitrate.").into(), st.battery_light));
                }
                rows
            }
            Section::Sound => {
                let audio = ["auto", "stereo", "5.1", "7.1", "computer"];
                let off: Vec<bool> = audio.iter().map(|a| (*a == "5.1" && m.audio_channels < 6) || (*a == "7.1" && m.audio_channels < 8)).collect();
                let mut rows = vec![choice(
                    Setting::Audio,
                    tr("Son", "Sound"),
                    format!("{} ({}, {} {}).", tr("Auto suit la sortie de cet appareil", "Auto follows this device's output"), m.audio_name, m.audio_channels, tr("voies", "channels")),
                    vec!["Auto".into(), tr("Stéréo", "Stereo").into(), "5.1".into(), "7.1".into(), tr("Sur l'ordinateur", "On the computer").into()],
                    audio.iter().position(|v| *v == st.audio).unwrap_or(0),
                    off,
                )];
                // « Micro » : le même interrupteur que celui de la session, retenu pour cet ordinateur ; absent sans
                // micro sur l'appareil.
                if self.has_mic() {
                    rows.push(toggle(Setting::Mic, crate::micro::label_on(), crate::micro::setting_help().into(), st.mic));
                }
                rows
            }
            Section::Controls => {
                let mut rows = vec![
                    choice(
                        Setting::Xbox360,
                        kybernow_ui::textes::tx("settings.setting.manette.label"),
                        kybernow_ui::textes::txv("settings.setting.manette.help", &[("n", &h.name)]),
                        (0..3).map(|i| kybernow_ui::textes::tx(&format!("settings.value.manette.{i}")).to_string()).collect(),
                        kybernow_ui::pad_view::at(st.pads_seen()),
                        vec![false; 3],
                    ),
                    toggle(Setting::Combo, "L1 + R1 + Start + Select", tr("Tenus ensemble, ils ouvrent le menu de session.", "Held together, they open the session menu.").into(), st.combo),
                    choice(
                        Setting::Mouse,
                        tr("Souris", "Mouse"),
                        tr("Auto : souris des jeux quand un jeu en plein écran cache le pointeur de l'ordinateur.", "Auto: game mouse when a full-screen game hides the computer's pointer.").into(),
                        vec!["Auto".into(), tr("Souris du bureau", "Desktop mouse").into(), tr("Souris des jeux", "Game mouse").into()],
                        ["auto", "desktop", "game"].iter().position(|v| *v == st.mouse).unwrap_or(0),
                        vec![false; 3],
                    ),
                    // « Stylet » : montré même sans stylet branché (docs/link-ui.md).
                    choice(Setting::Pen, crate::pen::title().as_str(), crate::pen::help(), crate::pen::labels(), crate::pen::index(&st.pen), vec![false; 2]),
                    choice(
                        Setting::Immersive,
                        tr("Mode immersif", "Immersive mode"),
                        tr(
                            "Alt+Tab, la touche Windows et les autres raccourcis du système vont à l'ordinateur. Ctrl+Alt+Maj + lettre reste à l'app.",
                            "Alt+Tab, the Windows key and the system's other shortcuts go to the computer. Ctrl+Alt+Shift + letter stays with the app.",
                        )
                        .into(),
                        vec![tr("En plein écran", "In full screen").into(), tr("Toujours", "Always").into(), tr("Jamais", "Never").into()],
                        IMMERSIVE.iter().position(|v| *v == st.immersive).unwrap_or(0),
                        vec![false; 3],
                    ),
                    toggle(Setting::Clipboard, tr("Presse-papiers partagé", "Shared clipboard"), tr("Le texte copié passe dans les deux sens.", "Copied text goes both ways.").into(), st.clipboard),
                ];
                // « Menu de session », juste sous « Mode immersif » : au bureau seulement (la barre ne s'ouvre au
                // pointeur qu'au bureau ; le Deck et le salon ont le menu à la manette).
                if self.layout == Layout::Desktop {
                    let at = rows.iter().position(|r| r.setting == Setting::Immersive).map_or(rows.len(), |i| i + 1);
                    rows.insert(
                        at,
                        choice(
                            Setting::Menu,
                            tr("Menu de session", "Session menu"),
                            tr(
                                "Bouton flottant : une pastille que vous placez où vous voulez ; un clic ouvre la barre de session. Le bord haut n'ouvre plus rien.",
                                "Floating button: a small button you place wherever you like; a click opens the session bar. The top edge no longer opens anything.",
                            )
                            .into(),
                            vec![tr("Barre en haut", "Top bar").into(), tr("Bouton flottant", "Floating button").into()],
                            MENU.iter().position(|v| *v == st.menu).unwrap_or(0),
                            vec![false; 2],
                        ),
                    );
                }
                // La caméra de l'appareil (docs/webcam.md) : une fois que l'ordinateur l'a proposée.
                if st.camera_seen {
                    rows.push(choice(
                        Setting::Camera,
                        tr("Définition de la caméra", "Camera resolution"),
                        tr(
                            "30 images par seconde. En 1080p, la caméra demande environ 4 Mbit/s vers l'ordinateur.",
                            "30 frames per second. In 1080p, the camera needs about 4 Mbit/s towards the computer.",
                        )
                        .into(),
                        vec!["720p".into(), "1080p".into()],
                        st.camera_1080 as usize,
                        vec![false; 2],
                    ));
                }
                // Face à une Station Mac seulement, allumé tant qu'on ne l'a pas éteint (docs/link-ui.md).
                if h.os.as_deref().is_some_and(station_is_mac) {
                    rows.push(toggle(
                        Setting::CtrlCommand,
                        tr("Ctrl agit comme ⌘", "Ctrl acts as ⌘"),
                        tr(
                            "Copier, coller et les autres raccourcis du Mac avec Ctrl, comme sur un PC. La touche Windows devient ⌃.",
                            "Copy, paste and the Mac's other shortcuts with Ctrl, as on a PC. The Windows key becomes ⌃.",
                        )
                        .into(),
                        st.ctrl_command.unwrap_or(true),
                    ));
                }
                rows
            }
            Section::Network => vec![
                choice(
                    Setting::Reliable,
                    tr("Transport de l'image", "Picture transport"),
                    tr("Rapide convient au réseau local et au jeu. Fiable renvoie ce qui se perd, au prix d'un peu de délai.", "Fast suits your home network and gaming. Reliable resends what gets lost, at the cost of a little delay.").into(),
                    vec![tr("Rapide", "Fast").into(), tr("Fiable", "Reliable").into()],
                    st.reliable as usize,
                    vec![false; 2],
                ),
                toggle(Setting::Reconnect, tr("Reconnexion automatique", "Reconnect automatically"), tr("Quand le réseau coupe pendant une session.", "When the network drops during a session.").into(), st.reconnect),
                {
                    // La carte apprise d'Admin (Ethernet d'abord), sinon la MAC saisie.
                    let help = tr("Allume l'ordinateur à distance quand il est en veille. Il faut aussi l'autoriser sur l'ordinateur (Admin › Système).", "Turns the computer on remotely when it is asleep. It must also be allowed on the computer (Admin › System).");
                    let (value, hint) = match (h.wake.first(), &h.mac) {
                        (Some(card), _) => (tr("Prêt", "Ready"), format!("{}. {help}", card.mac)),
                        (None, Some(m)) => (tr("Prêt", "Ready"), format!("{m} ({}). {help}", tr("saisie", "entered by hand"))),
                        (None, None) => ("", format!("{} {help}", tr("Pas encore d'adresse : connectez-vous une fois à cet ordinateur.", "No address yet: connect to this computer once."))),
                    };
                    info(tr("Réveil par le réseau", "Wake on LAN"), hint, value.into())
                },
                Row {
                    setting: Setting::WakeMac,
                    label: tr("Adresse MAC à la main", "MAC address by hand").into(),
                    hint: tr("Réglage avancé, si la Station ne donne pas la carte réseau de l'ordinateur.", "Advanced setting, if the Station does not give the computer's network card.").into(),
                    kind: RowKind::Action(match &h.mac {
                        Some(m) => m.clone(),
                        None => tr("Saisir", "Enter").into(),
                    }),
                    enabled: true,
                    tag: None,
                },
            ],
            Section::Titles => self.title_rows(),
            Section::Statistics => {
                let dash = || "—".to_string();
                vec![
                    info(tr("Système", "System"), String::new(), h.os.clone().unwrap_or_else(dash)),
                    info(tr("Carte graphique", "Graphics card"), String::new(), h.gpu.clone().unwrap_or_else(dash)),
                    info(tr("Adresse", "Address"), String::new(), if h.address.is_empty() { dash() } else { format!("{}:{}", host_for_url(&h.address), h.port) }),
                    info(tr("Empreinte", "Fingerprint"), String::new(), h.fingerprint.as_deref().map(fingerprint::short).filter(|f| !f.is_empty()).unwrap_or_else(dash)),
                ]
            }
            Section::Station => {
                let ready = self.station_ready(&h.id);
                let mut rows = Vec::new();
                // Admin : un lien au bureau ; à la manette et sur KyberNow Link OS, un QR code (ui/station.rs).
                if !self.admin_by_qr() {
                    rows.push(button(
                        Setting::StationAdmin,
                        tr("Ouvrir Admin", "Open Admin"),
                        tr(
                            "Admin s'ouvre dans votre navigateur et demande son mot de passe. Le navigateur peut signaler le certificat : la Station signe elle-même sa connexion, c'est normal.",
                            "Admin opens in your browser and asks for its password. The browser may warn about the certificate: the Station signs its own connection, this is expected.",
                        )
                        .into(),
                        ButtonStyle::Ghost,
                        true,
                    ));
                }
                if self.station_via_relay(&h.id) {
                    // Par le relais, Admin refuse le redémarrage et la mise à jour : à la place des deux lignes, la raison.
                    rows.push(info(station_via_relay_text(), String::new(), String::new()));
                } else {
                    rows.push(button(Setting::StationRestart, tr("Redémarrer la Station", "Restart the Station"), tr("Environ 30 secondes. Une session en cours sera coupée.", "About 30 seconds. A session in progress will be cut off.").into(), ButtonStyle::Ghost, ready));
                    if let Some(v) = self.station(&h.id).and_then(|s| s.installable_version()) {
                        rows.push(button(
                            Setting::StationUpdate,
                            tr("Mettre à jour la Station", "Update the Station"),
                            format!("{} {v}. {}", tr("Version", "Version"), tr("Environ une minute. Une session en cours sera coupée.", "About a minute. A session in progress will be cut off.")),
                            ButtonStyle::Primary,
                            ready,
                        ));
                    }
                }
                // Un ordinateur d'un compte KyberNow : le compte qui le donne ; il quitte l'appareil avec le compte
                // (Réglages de l'app › Comptes), pas d'ici.
                if let Some(link) = self.store.account_host(&h.id) {
                    let who = self.store.account(&link.account).map(|a| a.label()).unwrap_or_default();
                    rows.push(info(tr("Compte KyberNow", "KyberNow account"), crate::model::relay_label(&link.relay), who));
                    return rows;
                }
                // L'ajout par code donne à cet appareil son propre compte ; Admin 0.5.0 le confirme (`own_device`).
                let own = self.live.get(&h.id).and_then(|l| l.own_device).unwrap_or(true);
                let account_hint = if own { tr("Accès propre à cet appareil", "This device's own access") } else { "" };
                rows.push(info(tr("Compte", "Account"), account_hint.into(), h.user.clone()));
                rows.push(button(Setting::Remove, tr("Retirer cet ordinateur", "Remove this computer"), tr("Cet appareil l'oublie. Son accès se retire dans Admin, Appareils Link.", "This device forgets it. Its access is removed in Admin, Link devices.").into(), ButtonStyle::Danger, true));
                rows
            }
            _ => Vec::new(),
        }
    }

    /// La ligne « Écrans » de la rubrique Image (docs/link-ui.md) : Auto, Cet
    /// écran, Tous les écrans ; inactive, sur « Cet écran », avec une définition
    /// sur mesure ou sans écran virtuel (`screens_plan`, du cœur). L'aide : celle
    /// d'Auto quand la ligne est active, celle de la définition sur mesure quand
    /// elle l'est ; sans écran virtuel, la ligne grisée n'a pas d'aide (comme sur
    /// Mac : elle se suffit, l'écran virtuel a sa propre ligne).
    fn displays_row(&self, h: &Host) -> Row {
        let plan = &self.screens_plan;
        let hint = if self.one_size(h) {
            tr("Avec une définition sur mesure, la session prend un seul écran.", "With a custom resolution, the session takes a single display.")
        } else if plan.enabled {
            tr(
                "Auto : tous les écrans de cet appareil en Bureau et Max, un seul en Jeu et en Personnalisé. Chaque écran reçoit un écran de l'ordinateur, placé de la même façon.",
                "Auto: all of this device's displays in Desktop and Max, one in Game and Custom. Each display gets a display on the computer, laid out the same way.",
            )
        } else {
            ""
        };
        Row {
            setting: Setting::Displays,
            label: tr("Écrans", "Displays").into(),
            hint: hint.into(),
            kind: RowKind::Choice {
                options: vec!["Auto".into(), tr("Cet écran", "This display").into(), tr("Tous les écrans", "All displays").into()],
                current: plan.shown.min(2),
                // Inactive : la valeur montrée, « Cet écran », ne se change pas ; les autres sont barrées.
                disabled: (0..3).map(|i| !plan.enabled && i != plan.shown.min(2)).collect(),
                tags: Vec::new(),
            },
            enabled: plan.enabled,
            tag: None,
        }
    }

    /// Admin s'ouvre par un QR code (manette, KyberNow Link OS) plutôt que
    /// dans un navigateur de cet appareil : en mode Jeu de SteamOS
    /// (gamescope), un navigateur s'ouvre mal ; Link OS n'en a pas.
    pub fn admin_by_qr(&self) -> bool {
        self.layout.console() || self.is_os()
    }

    /// Les lignes des réglages de l'appareil (KyberNow Link OS) ; `None` pour
    /// les autres rubriques. La mise à jour a son propre panneau (`ui/device.rs`).
    fn os_rows(&self, section: Section) -> Option<Vec<Row>> {
        let choice = |setting, label: &str, hint: String, options: Vec<String>, current: usize, disabled: Vec<bool>| Row { setting, label: label.to_string(), hint, kind: RowKind::Choice { options, current, disabled, tags: Vec::new() }, enabled: true, tag: None };
        let toggle = |setting, label: &str, hint: String, on: bool| Row { setting, label: label.to_string(), hint, kind: RowKind::Toggle(on), enabled: true, tag: None };
        let action = |setting, label: &str, hint: String, verb: &str| Row { setting, label: label.to_string(), hint, kind: RowKind::Action(verb.to_string()), enabled: true, tag: None };
        let info = |label: &str, hint: String, value: String| Row { setting: Setting::OsInfo, label: label.to_string(), hint, kind: RowKind::Info(value), enabled: true, tag: None };
        let a = &self.store.app;
        let m = &self.machine;
        let rows = match section {
            Section::OsUsage => vec![choice(
                Setting::OsUsage,
                tr("Usage de ce Raspberry Pi", "What this Raspberry Pi is for"),
                tr("Salon : au téléviseur, à la manette · Bureau : écran, clavier et souris · Start tenu trois secondes bascule", "Living room: on a TV, with a controller · Desktop: screen, keyboard and mouse · Start held three seconds switches").into(),
                vec![tr("Salon", "Living room").into(), tr("Bureau", "Desktop").into()],
                (a.interface == "desktop") as usize,
                vec![false; 2],
            )],
            Section::OsNetwork => {
                let state = match self.net.kind {
                    NetKind::Ethernet => match self.net.link_mbps {
                        Some(mb) => format!("Ethernet · {}", crate::ui::gbit_label(mb)),
                        None => "Ethernet".into(),
                    },
                    NetKind::Wifi => match &self.net.band {
                        Some(b) => format!("Wi-Fi · {b}"),
                        None => "Wi-Fi".into(),
                    },
                    NetKind::Unknown => tr("Pas de réseau", "No network").into(),
                };
                vec![
                    info(tr("Liaison", "Link"), tr("Ethernet dès qu'un câble est branché ; le Wi-Fi sinon", "Ethernet as soon as a cable is plugged in; Wi-Fi otherwise").into(), state),
                    action(Setting::OsWifi, tr("Réseau Wi-Fi", "Wi-Fi network"), tr("La liste des réseaux, le mot de passe à la manette", "The list of networks, the password with the controller").into(), tr("Choisir", "Choose")),
                ]
            }
            Section::OsControllers => {
                let mut v: Vec<Row> = self.pads.iter().map(|p| info(&format!("{} {}", tr("Joueur", "Player"), p.slot + 1), p.battery.clone().unwrap_or_default(), p.name.clone())).collect();
                if v.is_empty() {
                    v.push(info(tr("Aucune manette", "No controller"), tr("Branchez-la en USB, ou associez-la", "Plug it in over USB, or pair it").into(), String::new()));
                }
                v.push(action(Setting::OsBtPair, tr("Associer une manette", "Pair a controller"), tr("Bluetooth à l'écoute : la manette en mode association est acceptée sans code", "Bluetooth listening: a controller in pairing mode is accepted without a code").into(), tr("Associer", "Pair")));
                v.push(action(Setting::Pads, tr("Tester les manettes", "Test the controllers"), tr("Boutons, sticks, vibrations", "Buttons, sticks, rumble").into(), &format!("{}", self.pads.len())));
                v
            }
            Section::OsScreen => {
                let modes = ["auto", "2160p60", "1080p120", "1080p60"];
                let labels = vec!["Auto".into(), "4K · 60 Hz".into(), "1080p · 120 Hz".into(), "1080p · 60 Hz".into()];
                let off = vec![false, m.max_height() < 2160, m.max_hz(1080) < 120, false];
                vec![
                    choice(Setting::OsHdmi, tr("Sortie HDMI", "HDMI output"), tr("Au prochain démarrage · Auto : le mode que le téléviseur préfère", "At the next boot · Auto: the mode the TV prefers").into(), labels, modes.iter().position(|v| *v == a.os_hdmi).unwrap_or(0), off),
                    toggle(Setting::OsCec, "HDMI-CEC", tr("Nom annoncé, télécommande, veille et réveil du téléviseur avec l'appareil", "Name announced, remote, TV standby and wake with the device").into(), a.os_cec),
                    info(tr("Écran", "Screen"), m.display_name.clone(), format!("{} × {} · {} Hz", m.display.0, m.display.1, m.refresh)),
                ]
            }
            Section::OsSound => {
                let mut v = vec![
                    info(tr("Sortie", "Output"), tr("La première prise HDMI de la puce", "The chip's first HDMI socket").into(), format!("HDMI · {} {}", m.audio_channels, tr("voies", "channels"))),
                    info(tr("Par ordinateur", "Per computer"), tr("Stéréo, 5.1 ou 7.1 : Réglages de l'ordinateur › Son", "Stereo, 5.1 or 7.1: Computer settings › Sound").into(), String::new()),
                ];
                // Un micro USB branché : son choix et « Réduire l'écho et le bruit ».
                v.extend(self.mic_app_rows());
                v
            }
            Section::OsUpdate => Vec::new(),
            Section::OsLanguage => {
                let lang = ["auto", "fr", "en"].iter().position(|v| *v == a.language).unwrap_or(0);
                let mut v = vec![choice(Setting::Language, tr("Langue", "Language"), tr("Auto : celle du système", "Auto: the system's").into(), vec!["Auto".into(), "Français".into(), "English".into()], lang, vec![false; 3])];
                // « Pays » (et « Fuseau horaire » pour un pays qui en a plusieurs) : le Wi-Fi, l'heure et le clavier le suivent.
                let c = self.os_country();
                let all = crate::country::COUNTRIES;
                let ci = all.iter().position(|x| x.code == c.code).unwrap_or(0);
                v.push(choice(Setting::OsCountry, crate::country::country_label(), crate::country::help().into(), all.iter().map(|x| x.name().to_string()).collect(), ci, vec![false; all.len()]));
                if c.zones.len() > 1 {
                    let zone = crate::country::zone(c, &a.os_timezone);
                    let zi = c.zones.iter().position(|z| *z == zone).unwrap_or(0);
                    v.push(choice(Setting::OsTimezone, crate::country::zone_title(), String::new(), c.zones.iter().map(|z| crate::country::zone_label(z)).collect(), zi, vec![false; c.zones.len()]));
                }
                v
            }
            Section::OsAdvanced => {
                let o = self.os.clone().unwrap_or_default();
                vec![
                    toggle(Setting::OsSsh, "SSH", tr("Compte kybernow, par clé : kybernow-ssh.pub déposé sur la carte", "kybernow account, by key: kybernow-ssh.pub dropped on the card").into(), o.ssh),
                    action(Setting::OsReboot, tr("Redémarrer", "Restart"), tr("Le Raspberry Pi redémarre sur le système en cours", "The Raspberry Pi restarts on the current system").into(), tr("Redémarrer", "Restart")),
                    action(Setting::OsPoweroff, tr("Éteindre", "Shut down"), tr("Arrêt complet ; le bouton du Pi 5 rallume", "Full shutdown; the Pi 5's button turns it back on").into(), tr("Éteindre", "Shut down")),
                    info("KyberNow Link OS", format!("{} · {} {}", o.built, tr("emplacement", "slot"), o.slot), o.version),
                    self.journal_row(),
                ]
            }
            _ => return None,
        };
        Some(rows)
    }

    /// Change un réglage (gauche / droite, ou OK pour la valeur suivante).
    pub fn adjust(&mut self, s: Setting, dir: i32) -> Vec<Action> {
        let row = self.sections_open_first().into_iter().flat_map(|sec| self.rows(sec)).find(|r| r.setting == s && !matches!(r.kind, RowKind::Info(_)));
        if let Some(row) = row
            && let RowKind::Choice { options, current, disabled, .. } = &row.kind
        {
            // La valeur suivante qui n'est pas indisponible.
            let n = options.len();
            let mut i = *current;
            for _ in 0..n {
                i = cycle(i, n, dir);
                if !disabled.get(i).copied().unwrap_or(false) {
                    break;
                }
            }
            return self.choose(s, i);
        }
        self.choose(s, usize::MAX)
    }

    /// Choisit la valeur `i` d'un réglage (`usize::MAX` : basculer, ou l'action).
    pub(crate) fn choose(&mut self, s: Setting, i: usize) -> Vec<Action> {
        if let Some(acts) = self.ps_choose(s, i) {
            return acts;
        }
        if let Some(acts) = self.account_choose(s) {
            return acts;
        }
        if let Some(acts) = self.shortcuts_choose(s) {
            return acts;
        }
        match s {
            Setting::Pads => {
                self.back_to = Screen::Settings;
                self.go(Screen::Gamepads);
                return Vec::new();
            }
            Setting::CheckUpdate => return vec![Action::CheckUpdate],
            Setting::SendLog => return self.send_log(),
            Setting::UpdateChannel => {
                self.store.app.beta = if i == usize::MAX { !self.store.app.beta } else { i == 1 };
                return vec![Action::Save, Action::CheckUpdate];
            }
            Setting::Language => {
                let order = ["auto", "fr", "en"];
                self.store.app.language = order[i.min(2)].into();
                return vec![Action::Language, Action::Save];
            }
            Setting::Interface => {
                let order = ["auto", "desktop", "handheld", "tv"];
                self.store.app.interface = order[i.min(3)].into();
                return vec![Action::Interface, Action::Save];
            }
            Setting::MicDevice => return self.choose_mic_device(i),
            Setting::MicEcho => {
                self.store.app.mic_echo = !self.store.app.mic_echo;
                return vec![Action::Save, Action::MicConfig];
            }
            // KyberNow Link OS.
            Setting::OsUsage => {
                let desktop = if i == usize::MAX { self.store.app.interface != "desktop" } else { i == 1 };
                self.store.app.interface = if desktop { "desktop".into() } else { "tv".into() };
                return vec![Action::Save, Action::Interface];
            }
            Setting::OsCountry => {
                let all = crate::country::COUNTRIES;
                let cur = all.iter().position(|x| x.code == self.os_country().code).unwrap_or(0);
                let i = if i == usize::MAX { (cur + 1) % all.len() } else { i.min(all.len() - 1) };
                return self.set_country(all[i].code, "");
            }
            Setting::OsTimezone => {
                let c = self.os_country();
                let cur = c.zones.iter().position(|z| *z == crate::country::zone(c, &self.store.app.os_timezone)).unwrap_or(0);
                let i = if i == usize::MAX { (cur + 1) % c.zones.len() } else { i.min(c.zones.len() - 1) };
                return self.set_country(c.code, c.zones[i]);
            }
            Setting::OsHdmi => {
                let modes = ["auto", "2160p60", "1080p120", "1080p60"];
                let cur = modes.iter().position(|m| *m == self.store.app.os_hdmi).unwrap_or(0);
                let i = if i == usize::MAX { (cur + 1) % modes.len() } else { i.min(modes.len() - 1) };
                self.store.app.os_hdmi = modes[i].into();
                return vec![Action::Save, Action::Os(OsAction::Hdmi(modes[i].into()))];
            }
            Setting::OsCec => {
                self.store.app.os_cec = !self.store.app.os_cec;
                return vec![Action::Save, Action::Os(OsAction::Cec(self.store.app.os_cec))];
            }
            Setting::OsAutoUpdate => {
                self.store.app.os_auto_update = !self.store.app.os_auto_update;
                return vec![Action::Save];
            }
            Setting::OsSsh => {
                let on = !self.os.as_ref().is_some_and(|o| o.ssh);
                if let Some(o) = self.os.as_mut() {
                    o.ssh = on;
                }
                return vec![Action::Os(OsAction::Ssh(on))];
            }
            Setting::OsReboot => return vec![Action::Os(OsAction::Reboot)],
            Setting::OsPoweroff => return vec![Action::Os(OsAction::Poweroff)],
            Setting::OsStandby => {
                self.standby = true;
                self.go(Screen::Standby);
                return vec![Action::Os(OsAction::Standby(true))];
            }
            Setting::OsUpdateApply => {
                // Une seule écriture à la fois (un double appui ne lance pas deux « apply »).
                if self.os_update.applying {
                    return Vec::new();
                }
                if self.os_update.ready.is_some() {
                    self.os_update.applying = true;
                    return vec![Action::Os(OsAction::UpdateApply)];
                }
                if matches!(self.update, UpdateState::Available { .. }) && self.os_update.downloading.is_none() {
                    self.os_update.error = None;
                    self.os_update.downloading = Some((0, 0));
                    return vec![Action::Os(OsAction::UpdateDownload)];
                }
                return Vec::new();
            }
            Setting::OsUpdateLater => {
                // Rien ne s'installe sans « Redémarrer sur la … » (Réglages de l'appareil › Mise à jour).
                self.toast(tr("La mise à jour attend ici : rien ne s'installe sans vous", "The update waits here: nothing installs without you"));
                return Vec::new();
            }
            Setting::OsRollback => {
                if self.os_update.applying {
                    return Vec::new();
                }
                self.os_update.applying = true;
                return vec![Action::Os(OsAction::Rollback)];
            }
            Setting::OsWifi => {
                self.open_setup_step(SetupStep::Network);
                self.setup.wifi_scanning = true;
                return vec![Action::Os(OsAction::WifiScan)];
            }
            Setting::OsBtPair => {
                self.open_setup_step(SetupStep::Controller);
                return vec![Action::Os(OsAction::BtListen(true))];
            }
            Setting::OsInfo => return Vec::new(),
            _ => {}
        }
        let Some(id) = self.selected().map(|h| h.id.clone()) else { return Vec::new() };
        if s == Setting::WakeMac {
            self.add.mac = self.store.host(&id).and_then(|h| h.mac.clone()).unwrap_or_default();
            self.add.step = AddStep::Mac;
            self.add.message = None;
            self.add.busy = false;
            self.go(Screen::Add);
            return vec![Action::OpenKeyboard(None)];
        }
        match s {
            Setting::Remove => {
                let name = self.store.host(&id).map(|h| h.name.clone()).unwrap_or_default();
                self.open_confirm(Confirm::Remove { host: id, name });
                return Vec::new();
            }
            Setting::StationAdmin => {
                let Some(h) = self.store.host(&id) else { return Vec::new() };
                return vec![Action::OpenUrl(admin_url(&h.address, h.port))];
            }
            Setting::Title(i) => return self.open_title(i as usize),
            Setting::StationRestart => {
                self.station_origin = crate::station_offer::Origin::Settings;
                return if self.station_ready(&id) && self.station(&id).is_some_and(StationLive::can_restart) { self.start_station(id, StationKind::Restart, false) } else { Vec::new() };
            }
            Setting::StationUpdate => {
                let installable = self.station(&id).and_then(|s| s.installable_version()).is_some();
                if installable && self.update_ready(&id) {
                    self.station_origin = crate::station_offer::Origin::Settings;
                    return self.start_station(id, StationKind::Update, false);
                }
                return Vec::new();
            }
            Setting::Info => return Vec::new(),
            Setting::Profile => {
                // Valeur suivante (‹ ›, A) ; « Personnalisé » (la dernière) ne se choisit pas.
                if i < Profile::ALL.len() {
                    return self.choose_profile(&id, Profile::ALL[i]);
                }
                return Vec::new();
            }
            Setting::AutoRetest => return self.open_autotest(&id),
            _ => {}
        }
        let enabled = self.screens_plan.enabled;
        let display = self.machine.display;
        // « HDR » inactif (sa raison) : rien à changer ; allumé, le texte net est inactif.
        let hdr = self.selected().and_then(|h| self.hdr_ui(h));
        if (s == Setting::Hdr && !hdr.is_some_and(|u| u.available())) || (s == Setting::Yuv444 && hdr.is_some_and(|u| u.lit())) {
            return Vec::new();
        }
        let Some(h) = self.store.host_mut(&id) else { return Vec::new() };
        let st = &mut h.settings;
        let pick = |opts: &[&str], i: usize| opts[i.min(opts.len() - 1)].to_string();
        match s {
            Setting::Resolution => {
                let (l, _) = definitions::choices(&HEIGHTS, display, (st.resolution_width, st.resolution));
                let (w, h) = l[i.min(l.len() - 1)];
                st.set_size(w, h);
            }
            // Inactif (définition sur mesure, sans écran virtuel) : rien à changer.
            // Ne rend pas le profil « Personnalisé » : `custom()` ne le regarde pas.
            Setting::Displays if enabled => st.displays = pick(&["auto", "this", "all"], i),
            Setting::Fps => st.fps = [0u32, 30, 60, 90, 120, 144][i.min(5)],
            Setting::Codec => {
                let was_pyrowave = st.codec == "pyrowave";
                st.codec = pick(&["auto", "hevc", "h264", "av1", "pyrowave"], i);
                // En quittant PyroWave, un débit choisi passe à celui de HEVC au plus (règle commune,
                // `HEVC_AFTER_PYROWAVE_MBPS`) ; hors de PyroWave, il revient dans les bornes du format.
                if was_pyrowave && st.codec != "pyrowave" && st.mbps > 0 {
                    st.mbps = kybernow_rules::limits::mbps_after_pyrowave(st.mbps);
                }
                st.mbps = snap_mbps(st.mbps, st.codec == "pyrowave");
            }
            Setting::Display => st.display = pick(&["auto", "vsync", "immediate", "vrr"], i),
            Setting::KeepImage => {
                st.keep_last_image = !st.keep_last_image;
                // Coupé : la dernière image s'efface tout de suite.
                if !st.keep_last_image && self.image_is_last.remove(&h.id) == Some(true) { self.images.remove(&h.id); }
                if !st.keep_last_image { Store::drop_images(&h.id, false) }
            }
            Setting::Bitrate => {
                let rates = bitrates(st.codec == "pyrowave");
                st.mbps = rates[i.min(rates.len() - 1)];
            }
            Setting::Audio => st.audio = pick(&["auto", "stereo", "5.1", "7.1", "computer"], i),
            Setting::Mouse => st.mouse = pick(&["auto", "desktop", "game"], i),
            // Vaut tout de suite pour une session de cet ordinateur (rien ne relance l'image).
            Setting::Pen => {
                let mode = if i == usize::MAX { crate::pen::toggled(&st.pen) } else { crate::pen::MODES[i.min(1)] };
                st.pen = mode.to_string();
                self.pen_setting_changed(&id, mode);
            }
            // Vaut tout de suite : les fenêtres de session suivent le réglage (`device::sync_keyboard_grab`).
            Setting::Immersive => st.immersive = pick(&IMMERSIVE, i),
            // Vaut tout de suite, en session aussi : le bouton ou le bord haut se lisent à chaque dessin (`menu_of`).
            Setting::Menu => st.menu = pick(&MENU, i),
            Setting::Camera => st.camera_1080 = i == 1,
            // Vaut tout de suite, en session aussi.
            Setting::Xbox360 => {
                let k = kybernow_ui::pad_view::of(if i == usize::MAX { (kybernow_ui::pad_view::at(st.pads_seen()) + 1) % 3 } else { i });
                st.see_pads(k);
                for s in self.sessions.iter_mut().filter(|s| s.host == id && s.guest.is_none()) { s.pads_seen = k }
            }
            Setting::Reliable => st.reliable = if i == usize::MAX { !st.reliable } else { i == 1 },
            Setting::VirtualDisplay => st.virtual_display = !st.virtual_display,
            Setting::BatteryLight => st.battery_light = !st.battery_light,
            Setting::Combo => st.combo = !st.combo,
            // Vaut tout de suite pour les sessions de cet ordinateur.
            Setting::CtrlCommand => {
                let on = !st.ctrl_command.unwrap_or(true);
                st.ctrl_command = Some(on);
                return vec![Action::Save, Action::ControlAsCommand(id, on)];
            }
            Setting::Clipboard => st.clipboard = !st.clipboard,
            // Vaut tout de suite pour les sessions de cet ordinateur (rien ne relance l'image).
            Setting::Mic => {
                st.mic = !st.mic;
                let on = st.mic;
                return self.mic_setting_changed(&id, on);
            }
            Setting::Reconnect => st.reconnect = !st.reconnect,
            Setting::Yuv444 => st.yuv444 = !st.yuv444,
            Setting::Hdr => st.hdr = !st.hdr,
            // Ne rend pas le profil « Personnalisé » (`custom()` ne le regarde pas) ; vaut pour la session suivante.
            Setting::Adaptive => st.adaptive = !st.adaptive,
            _ => {}
        }
        vec![Action::Save]
    }

    // MARK: - Session

    /// Le mode que la session demandera : définition et fréquence (« comme
    /// cet écran », ou la hauteur choisie, à la largeur de cet écran).
    pub fn session_mode(&self, h: &Host) -> (u32, u32, u32) {
        self.mode_for(h, self.machine.display, self.machine.refresh)
    }

    /// « Comme la fenêtre » : le mode pour une image de cette taille, en pixels, à la fréquence de l'écran.
    pub fn window_mode(&self, h: &Host, image: (u32, u32)) -> (u32, u32, u32) {
        let even = (image.0.max(640) / 2 * 2, image.1.max(480) / 2 * 2);
        (even.0, even.1, self.mode_for(h, even, self.machine.refresh).2)
    }

    /// Le mode pour une surface de `display` pixels rafraîchie à `refresh` Hz : l'écran de
    /// l'appareil (`session_mode`), ou la fenêtre d'une session de plus (plusieurs ordinateurs :
    /// l'écran de l'ordinateur prend la taille de sa fenêtre, `screens::extra_session_window`).
    /// « Comme cet écran » : cette surface ; une hauteur choisie : à sa largeur.
    pub fn mode_for(&self, h: &Host, display: (u32, u32), refresh: u32) -> (u32, u32, u32) {
        let (pw, ph) = display;
        let (pw, ph) = (pw.max(640), ph.max(480));
        let height = if h.settings.resolution == 0 { ph } else { h.settings.resolution };
        let width = if h.settings.resolution != 0 && h.settings.resolution_width != 0 { h.settings.resolution_width } else { ((height as u64 * pw as u64 / ph as u64) as u32) & !1 };
        let mut fps = if h.settings.fps == 0 { refresh.max(30) } else { h.settings.fps };
        if h.settings.battery_light && self.machine.on_battery() {
            fps = fps.min(60);
        }
        (width, height, fps)
    }

    // MARK: - Micro

    /// L'appareil a un micro : la puce, la tuile et les réglages du micro se montrent.
    pub fn has_mic(&self) -> bool {
        !self.mics.is_empty()
    }

    /// « Micro » d'une session qui démarre : le choix retenu pour cet ordinateur (hôte, ordinateur emprunté ; un
    /// invité part coupé) ; `None` sans micro sur l'appareil. Le pilote en fait le `MicUi` du cœur.
    pub fn mic_choice(&self, host: &str, guest: bool) -> Option<bool> {
        if !self.has_mic() {
            return None;
        }
        Some(!guest && (self.store.host(host).map(|h| h.settings.mic).or_else(|| self.store.borrowed(host).map(|b| b.mic)).unwrap_or(false)))
    }

    /// Retient le choix « Micro » pour l'ordinateur de cette session (hôte, ordinateur emprunté ; rien pour un
    /// invité, qui repart coupé).
    fn remember_mic(&mut self, key: &str, on: bool) {
        if let Some(h) = self.store.host_mut(key) {
            h.settings.mic = on;
        } else if let Some(b) = self.store.borrowed.iter_mut().find(|b| b.id == key) {
            b.mic = on;
        }
    }

    /// La vue du micro d'une session, refaite par le pilote (`MicUi::ui_json` du cœur), et l'avis bref qu'il rend
    /// (« Micro envoyé à {nom}. »).
    pub fn set_mic(&mut self, id: SessionId, view: crate::micro::MicView, notice: Option<String>) {
        let Some(s) = self.session_by_mut(id) else { return };
        s.mic = Some(view);
        if let Some(n) = notice {
            s.notice = Some((n, Instant::now()));
        }
    }

    /// « Micro » de la barre, de la tuile ou de Ctrl+Alt+Maj+V : l'allume ou le coupe (le pilote le dit au `MicUi`
    /// du cœur et à la session), et le retient pour cet ordinateur ; rien ne relance l'image. L'ordinateur ne le prend
    /// pas : rien ne change ; `notify` (manette, raccourci) dit la raison en capsule, la souris l'a déjà en infobulle.
    pub fn toggle_mic(&mut self, id: SessionId, notify: bool) -> Vec<Action> {
        let Some(s) = self.session_by_mut(id) else { return Vec::new() };
        let Some(m) = s.mic.as_ref() else { return Vec::new() };
        if let Some(r) = m.reason.clone() {
            if notify {
                s.notice = Some((r, Instant::now()));
            }
            return Vec::new();
        }
        let on = !m.on;
        let key = s.host.clone();
        if s.guest.is_some() {
            return vec![Action::SetMic(id, on)];
        }
        self.remember_mic(&key, on);
        vec![Action::SetMic(id, on), Action::Save]
    }

    /// L'appareil n'a pas donné son micro (la capture ne s'ouvre pas) : « Micro » reste coupé (le pilote le dit au
    /// `MicUi` du cœur, `denied`), avec l'avis, et le choix retenu coupé.
    pub fn mic_denied(&mut self, id: SessionId) -> Vec<Action> {
        let Some(s) = self.session_by_mut(id) else { return Vec::new() };
        s.notice = Some((crate::micro::no_access().into(), Instant::now()));
        let (key, guest) = (s.host.clone(), s.guest.is_some());
        if guest {
            return Vec::new();
        }
        self.remember_mic(&key, false);
        vec![Action::Save]
    }

    /// Les lignes du micro des Réglages de l'app : « Micro » (« Celui du système », puis les micros de l'appareil),
    /// « Réduire l'écho et le bruit ». Rien sans micro.
    fn mic_app_rows(&self) -> Vec<Row> {
        if !self.has_mic() {
            return Vec::new();
        }
        let a = &self.store.app;
        let mut options = vec![crate::micro::system_default().to_string()];
        options.extend(self.mics.iter().cloned());
        let n = options.len();
        vec![
            Row {
                setting: Setting::MicDevice,
                label: crate::micro::app_setting().into(),
                hint: String::new(),
                kind: RowKind::Choice { options, current: crate::micro::device_index(&a.mic_device, &self.mics), disabled: vec![false; n], tags: Vec::new() },
                enabled: true,
                tag: None,
            },
            Row { setting: Setting::MicEcho, label: crate::micro::echo().into(), hint: crate::micro::echo_help().into(), kind: RowKind::Toggle(a.mic_echo), enabled: true, tag: None },
        ]
    }

    /// Réglages de l'app : le micro choisi (indice : 0 celui du système, puis la liste ; `usize::MAX` : le suivant).
    fn choose_mic_device(&mut self, i: usize) -> Vec<Action> {
        let cur = crate::micro::device_index(&self.store.app.mic_device, &self.mics);
        let n = self.mics.len() + 1;
        let i = if i == usize::MAX { (cur + 1) % n } else { i.min(n - 1) };
        self.store.app.mic_device = if i == 0 { String::new() } else { self.mics[i - 1].clone() };
        vec![Action::Save, Action::MicConfig]
    }

    /// Le réglage « Micro » de la rubrique Son changé : les sessions de cet ordinateur le prennent tout de suite.
    fn mic_setting_changed(&mut self, host: &str, on: bool) -> Vec<Action> {
        let mut actions = vec![Action::Save];
        let ids: Vec<SessionId> = self.sessions.iter().filter(|s| s.host == host && s.running() && s.guest.is_none()).map(|s| s.id).collect();
        for id in ids {
            if self.session_by(id).and_then(|s| s.mic.as_ref()).is_some_and(|m| m.reason.is_none() && m.on != on) {
                actions.push(Action::SetMic(id, on));
            }
        }
        actions
    }

    // MARK: - Stylet

    /// « Stylet » d'une session qui démarre (docs/link-ui.md, « Stylet : Pression / Souris ») : le choix retenu pour
    /// cet ordinateur (hôte, ordinateur emprunté) ; un invité part en « Pression ». Le pilote le donne au cœur
    /// (`Session::set_pen_mode`).
    pub fn pen_choice(&self, host: &str, guest: bool) -> &'static str {
        if guest {
            return crate::pen::PRESSURE;
        }
        match (self.store.host(host), self.store.borrowed(host)) {
            (Some(h), _) => crate::pen::parse(&h.settings.pen),
            (None, Some(b)) if b.pen_mouse => crate::pen::MOUSE,
            _ => crate::pen::PRESSURE,
        }
    }

    /// Le stylet de la session passe à `mode` (`pressure`, `mouse`) : retenu pour l'ordinateur (hôte, ordinateur
    /// emprunté ; pas pour un invité, qui repart en « Pression ») ; le pilote le donne au cœur au tour suivant.
    /// `notify` (raccourci) : l'avis bref « Stylet : souris » / « Stylet : pression ». Rien pour une partie sur une
    /// console.
    pub fn set_pen(&mut self, id: SessionId, mode: &str, notify: bool) -> Vec<Action> {
        let Some(s) = self.session_by_mut(id) else { return Vec::new() };
        if s.console.is_some() {
            return Vec::new();
        }
        let mode = crate::pen::parse(mode);
        s.pen = mode.to_string();
        if notify {
            s.notice = Some((crate::pen::notice(mode), Instant::now()));
        }
        let (key, guest) = (s.host.clone(), s.guest.is_some());
        if guest {
            return Vec::new();
        }
        if let Some(h) = self.store.host_mut(&key) {
            h.settings.pen = mode.to_string();
        } else if let Some(b) = self.store.borrowed.iter_mut().find(|b| b.id == key) {
            b.pen_mouse = mode == crate::pen::MOUSE;
        } else {
            return Vec::new();
        }
        vec![Action::Save]
    }

    /// La tuile « Stylet » et Ctrl+Alt+Maj+P : l'autre choix (voir [`App::set_pen`]).
    pub fn toggle_pen(&mut self, id: SessionId, notify: bool) -> Vec<Action> {
        let Some(mode) = self.session_by(id).map(|s| crate::pen::toggled(&s.pen)) else { return Vec::new() };
        self.set_pen(id, mode, notify)
    }

    /// Le réglage « Stylet » de cet ordinateur a changé (rubrique Commandes, réglages synchronisés reçus) : ses
    /// sessions le prennent tout de suite (un invité garde le sien).
    pub fn pen_setting_changed(&mut self, host: &str, mode: &str) {
        for s in self.sessions.iter_mut().filter(|s| s.host == host && s.guest.is_none() && s.console.is_none()) {
            s.pen = crate::pen::parse(mode).to_string();
        }
    }

    /// « Manette vue par les jeux » d'une session qui s'ouvre ; un invité ou un ami part en « Auto ».
    pub fn pads_seen(&self, host: &str, guest: bool) -> &'static str {
        self.store.host(host).filter(|_| !guest).map_or(kybernow_ui::pad_view::AUTO, |h| h.settings.pads_seen())
    }

    // MARK: - HDR

    /// « HDR » de la barre (`from_menu` : du menu à la manette, qui se ferme) : le même choix que la puce et le
    /// réglage, gardé pour cet ordinateur ; le changer relance l'image (étape « Premières images »). Inactif : la
    /// raison, en capsule.
    fn session_hdr(&mut self, from_menu: bool) -> Vec<Action> {
        let Some(s) = Self::active_in(&mut self.sessions, self.active) else { return Vec::new() };
        let Some(hdr) = s.hdr else { return Vec::new() };
        if let Some(r) = hdr.reason {
            s.notice = Some((r.text().into(), Instant::now()));
            return Vec::new();
        }
        let on = !hdr.on;
        s.hdr = Some(HdrUi { on, reason: None });
        if from_menu {
            s.menu = false;
        }
        let (id, key) = (s.id, s.host.clone());
        if let Some(h) = self.store.host_mut(&key) {
            h.settings.hdr = on;
        } else if let Some(b) = self.store.borrowed.iter_mut().find(|b| b.id == key) {
            b.hdr_off = !on;
        }
        vec![Action::SetHdr(id, on), Action::Save]
    }

    /// La puce « HDR » de cet ordinateur ; `None` sur un écran SDR (aucune trace du HDR). Miroir de
    /// `profile::hdr_state` du cœur : la Station, puis le format choisi à la main, puis le décodeur (le processeur
    /// décode toujours le HEVC Main 10 : seul un AV1 sans carte qui le décode compterait, et il n'est pas proposé).
    pub fn hdr_ui(&self, h: &Host) -> Option<HdrUi> {
        self.screen_hdr?;
        let station = self.live.get(&h.id).and_then(|l| l.hdr);
        let reason = match station {
            // Pas encore sondée : le choix, sans raison (la session tranche).
            None | Some(StationHdr::Available) => None,
            Some(StationHdr::Off) => Some(HdrReason::Station),
            Some(StationHdr::Windows) => Some(HdrReason::Windows),
            Some(StationHdr::Encoder) => Some(HdrReason::Encoder),
            Some(StationHdr::Display) => Some(HdrReason::PcDisplay),
        }
        .or((h.settings.codec == "h264").then_some(HdrReason::Format))
        .or((!self.machine.decodes("hevc") && !self.machine.decodes("av1")).then_some(HdrReason::Decoder));
        Some(HdrUi { on: h.settings.hdr, reason })
    }

    /// La session demandera le HDR à cet ordinateur.
    pub fn hdr_on(&self, h: &Host) -> bool {
        self.hdr_ui(h).is_some_and(|u| u.lit())
    }

    /// La puce « HDR » d'un ordinateur emprunté (prêt de l'ordinateur) : rien ne dit avant l'emprunt ce que la Station
    /// de l'ami propose, la session tranche.
    pub fn borrowed_hdr_ui(&self, id: &str) -> Option<HdrUi> {
        self.screen_hdr?;
        let on = self.store.borrowed(id).is_none_or(|b| !b.hdr_off);
        Some(HdrUi { on, reason: None })
    }

    pub fn borrowed_hdr_on(&self, id: &str) -> bool {
        self.borrowed_hdr_ui(id).is_some_and(|u| u.lit())
    }

    /// La puce « HDR » d'une console PlayStation : une PS5 sur un écran HDR ; inactive si le format est réglé sur
    /// H.264 (« Sans HDR. »).
    pub fn ps_hdr_ui(&self, c: &crate::model::PsConsole) -> Option<HdrUi> {
        if self.screen_hdr.is_none() || c.ps4() {
            return None;
        }
        Some(HdrUi { on: !c.hdr_off, reason: (c.settings.codec == "h264").then_some(HdrReason::Format) })
    }

    /// La puce « HDR » de l'accueil : allume ou éteint le HDR de l'ordinateur choisi (emprunté, ou de la console) ;
    /// inactive, sa raison en capsule.
    fn toggle_hdr(&mut self) -> Vec<Action> {
        if let Some(c) = self.selected_console() {
            let Some(ui) = self.ps_hdr_ui(c) else { return Vec::new() };
            if let Some(r) = ui.reason {
                self.toast(r.text());
                return Vec::new();
            }
            let id = c.host_id.clone();
            if let Some(c) = self.store.ps_consoles.iter_mut().find(|c| c.host_id == id) {
                c.hdr_off = !c.hdr_off;
            }
            return vec![Action::Save];
        }
        if let Some(id) = self.selected_borrowed().map(|b| b.id.clone()) {
            if self.borrowed_hdr_ui(&id).is_none() {
                return Vec::new();
            }
            if let Some(b) = self.store.borrowed.iter_mut().find(|b| b.id == id) {
                b.hdr_off = !b.hdr_off;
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

    /// « Passer en HEVC » : l'image de la session active repart en HEVC (le choix de l'ordinateur ne change pas).
    pub fn pyrowave_to_hevc(&mut self) -> Vec<Action> {
        let Some(s) = self.session_mut() else { return Vec::new() };
        if s.pw_banner_title().is_none() {
            return Vec::new();
        }
        s.pw_hevc = true;
        s.pw_banner = None;
        vec![Action::PyroWaveToHevc(s.id)]
    }

    /// Le format d'une session : HEVC après « Passer en HEVC », sinon celui de l'ordinateur (`codec_for`).
    pub fn session_codec(&self, id: SessionId, h: &Host) -> &'static str {
        if self.session_by(id).is_some_and(|s| s.pw_hevc) { "hevc" } else { self.codec_for(h) }
    }

    /// PyroWave dans « Format vidéo » (docs/link-ui.md, « PyroWave ») : l'aide selon le choix, et le risque à
    /// signaler (Wi-Fi, relais) quand il est choisi. Par câble : l'interface réseau active de cet appareil
    /// (la session, elle, regarde la route vers l'ordinateur : `system::wired_to`).
    pub fn pyrowave_codec_hint(&self, h: &Host, base: String, shown: bool) -> (String, Option<crate::pyrowave::Risk>) {
        use crate::pyrowave as pw;
        let m = &self.machine;
        let who = match &m.pi {
            Some(p) => pw::Decoder::Pi { generation: p.generation, link_os: self.os.is_some() },
            None => pw::Decoder::Device,
        };
        let reason = pw::unavailable(&h.name, h.pyrowave, m.pyrowave, who);
        match h.settings.codec.as_str() {
            "pyrowave" => match reason {
                Some(r) => (r, None),
                None => {
                    let risk = pw::Risk::of(self.station_via_relay(&h.id), self.net.kind == NetKind::Ethernet);
                    let help = match risk {
                        Some(r) => format!("{} {}", pw::chosen_help(), r.warning()),
                        None => pw::chosen_help().into(),
                    };
                    (help, risk)
                }
            },
            "auto" if reason.is_none() => {
                // PyroWave par câble : Max, et Auto quand le test l'a choisi ; Jeu et Bureau restent en HEVC.
                let takes = match h.settings.profile {
                    Profile::Max => true,
                    Profile::Auto => h.settings.auto_view().is_some_and(|a| a.codec == "pyrowave"),
                    _ => false,
                };
                (pw::auto_help(self.net.kind == NetKind::Ethernet && !self.station_via_relay(&h.id), takes).into(), None)
            }
            // Proposé par l'ordinateur, pas décodé ici : la raison de la valeur inactive après l'aide.
            _ if shown && reason.is_some() => (format!("{base} {}", reason.unwrap_or_default()), None),
            _ => (base, None),
        }
    }

    /// Le format choisi : celui demandé s'il est décodé (AV1 : si l'ordinateur
    /// l'encode aussi), sinon HEVC, que la carte ou le processeur décode.
    /// Profil Auto (pas « Personnalisé ») avec son test gardé : « Refaire le test », avec pour aide « Choisi par le
    /// test du {date} ({réseau}). » (rubrique Profil, et sous « Débit »).
    pub fn auto_retest_row(&self, st: &crate::model::HostSettings) -> Option<Row> {
        if st.profile != Profile::Auto || st.custom() {
            return None;
        }
        let a = st.auto_view()?;
        let text = crate::autotest::again();
        Some(Row {
            setting: Setting::AutoRetest,
            label: text.into(),
            hint: crate::autotest::chosen_by(a.at, a.network.as_deref()),
            kind: RowKind::Button { text: text.into(), style: ButtonStyle::Ghost },
            enabled: true,
            tag: None,
        })
    }

    /// Profil Auto (format sur « Auto ») : le format choisi par le test, aux mêmes conditions ; PyroWave reste
    /// PyroWave (le cœur le prend par câble seulement, sinon HEVC au débit du test : `profile::pyrowave_format`).
    pub fn codec_for(&self, h: &Host) -> &'static str {
        let m = &self.machine;
        let hevc_ok = m.decodes("hevc");
        let auto = (h.settings.profile == Profile::Auto && h.settings.codec == "auto").then(|| h.settings.auto_view()).flatten();
        let codec = auto.as_ref().map_or(h.settings.codec.as_str(), |a| a.codec.as_str());
        match codec {
            "h264" => "h264",
            "av1" if m.decodes("av1") && h.av1 => "av1",
            // PyroWave : décodé ici (sonde) et proposé par l'ordinateur (`info.pyrowave`) ; sinon HEVC.
            "pyrowave" if m.pyrowave && h.pyrowave => "pyrowave",
            "hevc" if hevc_ok => "hevc",
            _ if hevc_ok => "hevc",
            _ => "h264",
        }
    }
}

/// Les aides des lignes Écran, Fréquence et Format, selon la machine : sur le
/// Pi, ce que sa sortie HDMI et ses décodeurs permettent ; ailleurs, VA-API.
fn picture_hints(m: &Machine) -> (String, String, String) {
    let Some(p) = &m.pi else {
        let screen = tr("La définition de l'image que l'ordinateur envoie.", "The resolution of the picture the computer sends.").to_string();
        let fps = tr("Les images par seconde demandées à l'ordinateur.", "The frames per second asked of the computer.").to_string();
        let codec = if m.vaapi && m.hw_any() {
            format!("{} {}. {}", tr("La carte graphique de cet appareil décode :", "This device's graphics card decodes:"), decoders_label(m), tr("Sans elle, le processeur décode H.264 et HEVC.", "Without it, the processor decodes H.264 and HEVC."))
        } else {
            tr("La carte graphique de cet appareil ne décode rien : le processeur décode H.264 et HEVC.", "This device's graphics card decodes nothing: the processor decodes H.264 and HEVC.").into()
        };
        return (screen, fps, codec);
    };
    let screen = match p.generation {
        5 => tr("4K seulement en HEVC, décodé par le Pi. Au-delà de 1080p, le H.264 passe par le processeur et saccade.", "4K in HEVC only, decoded by the Pi. Above 1080p, H.264 goes through the CPU and stutters.").to_string(),
        4 => tr("4K en HEVC, 1080p en H.264 : les deux par le décodeur du Pi.", "4K in HEVC, 1080p in H.264: both by the Pi's decoder.").to_string(),
        _ => tr("1080p au plus (HDMI 1.4), en H.264 par le décodeur du Pi.", "1080p at most (HDMI 1.4), in H.264 by the Pi's decoder.").to_string(),
    };
    let fps = if p.generation >= 4 {
        if m.max_hz_1080p >= 120 {
            format!(
                "{} {} {}",
                tr("L'écran annonce 1080p à", "The screen announces 1080p at"),
                format!("{} Hz ;", m.max_hz_1080p),
                tr("le Pi ne sort pas la 4K au-delà de 60 Hz. Pas de fréquence variable sur cette sortie.", "the Pi does not output 4K above 60 Hz. No variable refresh on this output.")
            )
        } else {
            tr("Le Pi sort la 4K à 60 Hz au plus, et le 1080p à 120 Hz si l'écran l'annonce. Pas de fréquence variable sur cette sortie.", "The Pi outputs 4K at 60 Hz at most, and 1080p at 120 Hz when the screen announces it. No variable refresh on this output.").to_string()
        }
    } else {
        tr("60 Hz au plus sur la sortie HDMI de ce Pi ; 30 Hz en H.264 décodé par la puce.", "60 Hz at most on this Pi's HDMI output; 30 Hz for H.264 decoded by the chip.").to_string()
    };
    let codec = match p.generation {
        5 => tr("HEVC : jusqu'à 4K à 60 Hz, en 4:2:0. H.264 : 1080p à 60 Hz au plus, par les quatre cœurs. AV1 : rien ne le décode ici.", "HEVC: up to 4K at 60 Hz, 4:2:0. H.264: 1080p at 60 Hz at most, on the four cores. AV1: nothing decodes it here.").to_string(),
        4 => tr("HEVC jusqu'à 4K à 60 Hz et H.264 jusqu'à 1080p à 60 Hz, tous deux par le décodeur du Pi. AV1 : rien ne le décode ici.", "HEVC up to 4K at 60 Hz and H.264 up to 1080p at 60 Hz, both by the Pi's decoder. AV1: nothing decodes it here.").to_string(),
        _ => tr("H.264 par le décodeur du Pi, 1080p à 30 Hz au plus. HEVC par le processeur : 720p. AV1 : non.", "H.264 by the Pi's decoder, 1080p at 30 Hz at most. HEVC on the CPU: 720p. AV1: no.").to_string(),
    };
    (screen, fps, codec)
}

/// Ce que dit la ligne 4:4:4 : ce qu'elle apporte, et sur le Pi ce qu'il en coûte.
fn yuv444_hint(m: &Machine, hevc: bool) -> String {
    let base = tr("Couleurs complètes : le texte reste net, au prix d'un débit plus élevé.", "Full colour: text stays sharp, at the cost of a higher bitrate.");
    if !hevc {
        format!("{base} {}", tr("En HEVC seulement.", "HEVC only."))
    } else if m.pi.is_some() {
        format!("{base} {}", tr("Sur ce Pi, le processeur décode : 1080p au plus.", "On this Pi, the processor decodes: 1080p at most."))
    } else {
        base.into()
    }
}

/// « La version 0.5.1 s'installe sur l'ordinateur, avec KyberNow-Station-Setup.exe. »
pub fn requires_setup_text(v: &str) -> String {
    format!("{} {v} {}", tr("La version", "Version"), tr("s'installe sur l'ordinateur, avec KyberNow-Station-Setup.exe.", "installs on the computer, with KyberNow-Station-Setup.exe."))
}

/// Par le relais (hors de chez soi, ou une session de l'ordinateur y passe) : Admin refuse le redémarrage et la mise
/// à jour de la Station, l'app ne les propose pas et dit pourquoi.
pub fn station_via_relay_text() -> &'static str {
    tr(
        "Hors de chez vous, l'app ne peut ni redémarrer ni mettre à jour la Station.",
        "Away from home, the app can neither restart nor update the Station.",
    )
}

/// Une Station 0.4.9 ou plus ancienne : ni redémarrage ni mise à jour depuis un appareil.
pub fn too_old_text() -> &'static str {
    tr("Pour redémarrer ou mettre à jour la Station depuis cet appareil, mettez-la d'abord à jour depuis Admin.", "To restart or update the Station from this device, first update it from Admin.")
}

/// La phrase d'un profil (`None` : Personnalisé).
pub fn profile_phrase(p: Option<Profile>) -> &'static str {
    match p {
        Some(Profile::Jeu) => tr("La réactivité d'abord, pour jouer.", "Responsiveness first, for gaming."),
        Some(Profile::Bureau) => tr("Un texte net, pour travailler.", "Sharp text, for work."),
        Some(Profile::Max) => tr("La meilleure image que cet appareil affiche.", "The best picture this device can show."),
        Some(Profile::Auto) => crate::autotest::phrase(),
        None => tr("Vos propres réglages.", "Your own settings."),
    }
}

fn decoders_label(m: &Machine) -> String {
    let mut v = Vec::new();
    if m.hw_h264 {
        v.push("H.264");
    }
    if m.hw_hevc {
        v.push("HEVC");
    }
    if m.hw_av1 {
        v.push("AV1");
    }
    if v.is_empty() { tr("aucun", "none").into() } else { v.join(", ") }
}

/// L'app tourne dans le bac à sable Flatpak (sinon : paquet .deb ou binaire).
pub fn flatpak() -> bool {
    std::path::Path::new("/.flatpak-info").exists()
}

fn cycle(i: usize, n: usize, dir: i32) -> usize {
    ((i as i32 + dir).rem_euclid(n as i32)) as usize
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn frame_path_stages() {
        // L'ordinateur envoie ses mesures : les six étapes viennent de lui.
        let chain = [0.9, 3.4, 0.6, 1.3, 2.1, 5.3];
        assert_eq!(Stats::stages(Some(chain), Some((4.0, 9.0))), chain.map(Some));
        // Sans elles, l'appareil garde ses temps de décodage et d'affichage ; le reste est « — ».
        assert_eq!(Stats::stages(None, Some((2.0, 6.5))), [None, None, None, None, Some(2.0), Some(6.5)]);
        assert_eq!(Stats::stages(None, None), [None; 6]);
        assert_eq!(Stats::local_medians(&[]), None);
        assert_eq!(Stats::local_medians(&[(3.0, 9.0), (1.0, 5.0), (2.0, 7.0)]), Some((2.0, 7.0)));
        assert_eq!(Stats::local_medians(&[(1.0, 4.0), (2.0, 6.0)]), Some((1.5, 5.0)));
    }

    #[test]
    fn spatial_navigation() {
        let mut app = App::new(Store::default(), Layout::Handheld);
        app.screen = Screen::Home;
        app.hits = vec![
            (Target::Connect, Rect::new(100.0, 100.0, 200.0, 80.0)),
            (Target::Chip(Profile::Jeu), Rect::new(340.0, 110.0, 100.0, 60.0)),
            (Target::AddCard, Rect::new(100.0, 600.0, 200.0, 200.0)),
        ];
        app.focus = Target::Chip(Profile::Jeu);
        app.nav(Nav::Left);
        assert_eq!(app.focus, Target::Connect);
        app.nav(Nav::Down);
        assert_eq!(app.focus, Target::AddCard);
    }

    pub(crate) fn host() -> Host {
        Host {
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
            pyrowave: false,
            mac: None,
            wake: Vec::new(),
            relay: None,
            settings: Default::default(),
            last: None,
            tint: String::new(),
        }
    }

    /// La puce « HDR » (docs/link-ui.md, « HDR ») : aucune trace sur un écran SDR, allumée par défaut, inactive avec la
    /// première raison qui s'applique (la Station, puis le format), gardée pour l'ordinateur sans le rendre
    /// « Personnalisé » ; « en HDR » sur la ligne de l'écran ; « Texte net (4:4:4) » inactif avec le HDR allumé ; la
    /// barre, le menu, l'emprunt et la console.
    #[test]
    fn hdr_chip_and_rules() {
        crate::i18n::force_english(false);
        let mut store = Store::default();
        store.hosts.push(host());
        store.selected = Some("a".into());
        let mut app = App::new(store, Layout::Desktop);
        assert_eq!(app.hdr_ui(&app.store.hosts[0]), None, "écran SDR : pas de puce");
        assert!(app.activate(Target::HdrChip).is_empty());
        app.screen_hdr = Some(crate::hdr::Luminance::default());
        let u = app.hdr_ui(&app.store.hosts[0]).unwrap();
        assert!(u.on && u.lit() && u.help() == hdr_help());
        // La Station passe avant le format.
        app.store.hosts[0].settings.codec = "h264".into();
        app.live.insert("a".into(), HostLive { hdr: Some(StationHdr::Windows), ..Default::default() });
        assert_eq!(app.hdr_ui(&app.store.hosts[0]).unwrap().help(), "Le HDR demande Windows 11 24H2 sur l'ordinateur.");
        app.live.get_mut("a").unwrap().hdr = Some(StationHdr::Display);
        assert_eq!(app.hdr_ui(&app.store.hosts[0]).unwrap().reason, Some(HdrReason::PcDisplay));
        app.live.get_mut("a").unwrap().hdr = Some(StationHdr::Available);
        assert_eq!(app.hdr_ui(&app.store.hosts[0]).unwrap().help(), "Le HDR demande le format HEVC ou AV1.");
        // Inactive : la puce ne change rien, elle dit sa raison.
        assert!(app.activate(Target::HdrChip).is_empty());
        assert!(app.store.hosts[0].settings.hdr);
        assert_eq!(app.toast.as_ref().map(|t| t.0.as_str()), Some("Le HDR demande le format HEVC ou AV1."));
        app.store.hosts[0].settings.codec = "auto".into();
        // Le texte net est inactif, sa ligne dit pourquoi ; « HDR » vient juste après.
        let rows = app.rows(Section::Picture);
        let i = rows.iter().position(|r| r.setting == Setting::Yuv444).unwrap();
        assert!(!rows[i].enabled && rows[i].hint == hdr_no_444());
        assert_eq!(rows[i + 1].setting, Setting::Hdr);
        assert!(app.activate(Target::Setting(Setting::Yuv444)).is_empty(), "4:4:4 inactif avec le HDR");
        // Éteinte depuis l'accueil : gardé pour l'ordinateur, sans « Personnalisé » ; le texte net revient.
        assert_eq!(app.activate(Target::HdrChip), vec![Action::Save]);
        assert!(!app.store.hosts[0].settings.hdr && !app.hdr_on(&app.store.hosts[0]));
        assert!(!app.store.hosts[0].settings.custom());
        assert!(app.rows(Section::Picture).iter().any(|r| r.setting == Setting::Yuv444 && r.enabled));
        // Un fichier d'avant le HDR : allumé.
        let old: crate::model::HostSettings = serde_json::from_str("{}").unwrap();
        assert!(old.hdr);
        // En session : « HDR » de la barre relance l'image et garde le choix.
        let mut s = SessionUi::new(1, "a", "A", Profile::Jeu, false, false, 1);
        s.hdr = app.hdr_ui(&app.store.hosts[0]);
        app.open_session(s);
        assert_eq!(app.activate(Target::BarHdr), vec![Action::SetHdr(1, true), Action::Save]);
        assert!(app.store.hosts[0].settings.hdr);
        app.set_session(None);
        // L'emprunt et la console PS5 ont leur puce ; la PS4 n'en a pas.
        assert!(app.borrowed_hdr_ui("lend:x").is_some_and(|u| u.lit()));
        let mut c = crate::model::PsConsole { model: "PS5".into(), ..Default::default() };
        assert!(app.ps_hdr_ui(&c).is_some_and(|u| u.lit()));
        c.settings.codec = "h264".into();
        assert_eq!(app.ps_hdr_ui(&c).unwrap().reason, Some(HdrReason::Format));
        c.model = "PS4".into();
        assert_eq!(app.ps_hdr_ui(&c), None);
    }

    #[test]
    fn mode_follows_screen() {
        let mut app = App::new(Store::default(), Layout::Handheld);
        app.machine.display = (1280, 800);
        app.machine.refresh = 90;
        let mut h = host();
        assert_eq!(app.session_mode(&h), (1280, 800, 90));
        app.machine.battery = Some((40, false));
        assert_eq!(app.session_mode(&h), (1280, 800, 60));
        h.settings.resolution = 1080;
        h.settings.fps = 120;
        h.settings.battery_light = false;
        assert_eq!(app.session_mode(&h), (1728, 1080, 120));
    }

    #[test]
    fn codec_follows_decoders() {
        let mut app = App::new(Store::default(), Layout::Desktop);
        let mut h = host();
        app.machine.hw_av1 = false;
        h.settings.codec = "av1".into();
        assert_eq!(app.codec_for(&h), "hevc");
        app.machine.hw_av1 = true;
        assert_eq!(app.codec_for(&h), "av1");
        // Sans HEVC par la carte, le processeur le décode.
        app.machine.hw_hevc = false;
        h.settings.codec = "auto".into();
        assert_eq!(app.codec_for(&h), "hevc");
        h.settings.codec = "h264".into();
        assert_eq!(app.codec_for(&h), "h264");
    }

    #[test]
    fn wake_mac() {
        let mut app = App::new(Store::default(), Layout::Handheld);
        app.store.hosts.push(host());
        app.open_settings(false, Screen::Home);
        assert_eq!(app.choose(Setting::WakeMac, usize::MAX), vec![Action::OpenKeyboard(None)]);
        assert!(app.typing_mac());
        // Minuscules, tirets, caractères hors hexadécimal : remis en forme.
        for c in "3c-7c-3fz12ab".chars() {
            app.nav(Nav::Char(c));
        }
        app.activate(Target::KeyOk);
        assert!(app.add.message.is_some(), "dix chiffres : refusé");
        for c in "cd".chars() {
            app.nav(Nav::Char(c));
        }
        assert_eq!(app.activate(Target::KeyOk), vec![Action::Save]);
        assert_eq!(app.selected().unwrap().mac.as_deref(), Some("3C:7C:3F:12:AB:CD"));
        assert_eq!((app.screen, app.focus), (Screen::Settings, Target::Setting(Setting::WakeMac)));
        // Vide : plus de réveil.
        app.choose(Setting::WakeMac, usize::MAX);
        while !app.add.mac.is_empty() {
            app.nav(Nav::Erase);
        }
        app.activate(Target::KeyOk);
        assert_eq!(app.selected().unwrap().mac, None);
    }

    #[test]
    fn settings_choices_skip_disabled() {
        let mut app = App::new(Store::default(), Layout::Handheld);
        app.store.hosts.push(host());
        app.machine.hw_av1 = false;
        app.settings_global = false;
        app.section = 1; // Image
        app.adjust(Setting::Codec, 1); // auto → hevc
        assert_eq!(app.selected().unwrap().settings.codec, "hevc");
        app.adjust(Setting::Codec, 1); // → h264
        app.adjust(Setting::Codec, 1); // av1 indisponible → auto
        assert_eq!(app.selected().unwrap().settings.codec, "auto");
    }

    /// PyroWave dans « Format vidéo » (docs/link-ui.md, « PyroWave ») : la valeur seulement si l'ordinateur le
    /// propose, inactive avec sa raison si cet appareil ne le décode pas ; les aides selon le choix et le câble.
    #[test]
    fn pyrowave_dans_format_video() {
        crate::i18n::force_english(false);
        let mut app = App::new(Store::default(), Layout::Handheld);
        app.store.hosts.push(host());
        app.machine.hw_av1 = false;
        app.settings_global = false;
        app.section = 1; // Image
        let codec_row = |app: &App| app.rows(Section::Picture).into_iter().find(|r| r.setting == Setting::Codec).unwrap();
        let options = |r: &Row| match &r.kind {
            RowKind::Choice { options, disabled, .. } => (options.clone(), disabled.clone()),
            _ => unreachable!(),
        };
        // L'ordinateur ne le propose pas : pas de valeur.
        assert_eq!(options(&codec_row(&app)).0.len(), 4);
        // Proposé, pas décodé ici : la valeur inactive, et sa raison dans l'aide.
        app.store.hosts[0].pyrowave = true;
        let (o, d) = options(&codec_row(&app));
        assert_eq!((o[4].as_str(), d[4]), ("PyroWave", true));
        assert!(codec_row(&app).hint.ends_with("Cet appareil ne sait pas décoder PyroWave."));
        // Décodé : « Auto » dit ce qu'il prendra, selon le câble et le profil (Jeu et Bureau restent en HEVC, Max le
        // prend par câble).
        app.machine.pyrowave = true;
        app.net.kind = NetKind::Ethernet;
        assert_eq!(codec_row(&app).hint, crate::pyrowave::auto_help(true, false));
        assert_eq!(codec_row(&app).hint, "Auto : HEVC. PyroWave est pris par Max et Auto, quand cet appareil est relié par câble.");
        app.store.hosts[0].settings.profile = Profile::Max;
        assert_eq!(codec_row(&app).hint, crate::pyrowave::auto_help(true, true));
        app.store.hosts[0].settings.profile = Profile::Jeu;
        app.net.kind = NetKind::Wifi;
        assert_eq!(codec_row(&app).hint, crate::pyrowave::auto_help(false, false));
        // Choisi en Wi-Fi : l'aide, l'avertissement, la puce ambre ; le format de la session.
        app.store.hosts[0].settings.codec = "pyrowave".into();
        let r = codec_row(&app);
        assert!(r.hint.starts_with(crate::pyrowave::chosen_help()) && r.hint.ends_with(crate::pyrowave::Risk::Wifi.warning()));
        assert_eq!(r.tag.map(|t| t.kind), Some(TagKind::Cpu));
        assert_eq!(app.codec_for(&app.store.hosts[0]), "pyrowave");
        // Le texte net vaut avec PyroWave (son aide à lui).
        let yuv = app.rows(Section::Picture).into_iter().find(|r| r.setting == Setting::Yuv444).unwrap();
        assert!(yuv.enabled);
        assert_eq!(yuv.hint, crate::pyrowave::yuv444_help());
        // L'ordinateur ne le propose plus : la raison à son nom, et HEVC en session.
        app.store.hosts[0].pyrowave = false;
        assert_eq!(codec_row(&app).hint, format!("{} ne propose pas PyroWave.", app.store.hosts[0].name));
        assert_eq!(app.codec_for(&app.store.hosts[0]), "hevc");
        // Les valeurs se parcourent jusqu'à PyroWave quand il est possible.
        app.store.hosts[0].pyrowave = true;
        app.store.hosts[0].settings.codec = "h264".into();
        app.adjust(Setting::Codec, 1); // h264 → (av1 indisponible) → pyrowave
        assert_eq!(app.selected().unwrap().settings.codec, "pyrowave");
    }

    /// En session : la puce et le bandeau seulement en PyroWave, en Wi-Fi ou par le relais ; « Passer en HEVC » les
    /// retire et relance l'image en HEVC pour la session.
    #[test]
    fn pyrowave_en_session() {
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.store.hosts.push(host());
        let mut s = SessionUi::new(1, "a", "A", Profile::Jeu, false, false, 1);
        s.phase = Phase::Streaming;
        s.stats = Some(Stats { decoder: "VA-API HEVC".into(), ..Default::default() });
        s.pw_wired = false;
        s.pyrowave_seen();
        assert!(s.pyrowave_risk().is_none() && !s.pw_banner_visible());
        s.stats = Some(Stats { decoder: "PyroWave".into(), ..Default::default() });
        s.pyrowave_seen();
        assert_eq!(s.pyrowave_risk(), Some(crate::pyrowave::Risk::Wifi));
        assert!(s.pw_banner_visible());
        app.set_session(Some(s));
        assert_eq!(app.activate(Target::PwHevc), vec![Action::PyroWaveToHevc(1)]);
        let s = app.session().unwrap();
        assert!(s.pw_hevc && s.pyrowave_risk().is_none() && !s.pw_banner_visible());
        assert_eq!(app.session_codec(1, &app.store.hosts[0]), "hevc");
        // Par câble : rien à dire.
        let mut s = SessionUi::new(2, "a", "A", Profile::Jeu, false, false, 1);
        s.stats = Some(Stats { decoder: "PyroWave".into(), ..Default::default() });
        s.pyrowave_seen();
        assert!(s.pyrowave_risk().is_none() && !s.pw_banner_seen);
        // Par câble, le réseau sature (avis du cœur) : le bandeau « Le réseau sature » et « Passer en HEVC ».
        crate::i18n::force_english(false);
        s.pyrowave_strained();
        assert_eq!(s.pw_banner_title(), Some("Le réseau sature"));
        assert_eq!(s.pw_tile_title(), Some("Le réseau sature"));
        assert!(s.pw_banner_visible());
        app.set_session(Some(s));
        assert_eq!(app.activate(Target::PwHevc), vec![Action::PyroWaveToHevc(2)]);
        let s = app.session().unwrap();
        assert!(s.pw_hevc && s.pw_banner_title().is_none() && !s.pw_banner_visible());
        // En Wi-Fi : le bandeau prend le titre « Le réseau sature », la tuile garde la puce.
        let mut s = SessionUi::new(3, "a", "A", Profile::Jeu, false, false, 1);
        s.stats = Some(Stats { decoder: "PyroWave".into(), ..Default::default() });
        s.pw_wired = false;
        s.pyrowave_strained();
        assert_eq!(s.pw_banner_title(), Some("Le réseau sature"));
        assert_eq!(s.pw_tile_title(), Some("PyroWave en Wi-Fi"));
    }

    fn online(app: &mut App, id: &str, station: Option<StationLive>) {
        let l = app.live.entry(id.into()).or_default();
        l.online = Online::Online;
        l.station = station;
    }

    #[test]
    fn remove_asks_first() {
        let mut app = App::new(Store::default(), Layout::Handheld);
        app.store.hosts.push(host());
        app.open_host_section(Section::Station, Screen::Home);
        app.focus = Target::Setting(Setting::Remove);
        // ‹ › ne déclenchent pas un bouton.
        app.hits = vec![(Target::Setting(Setting::Remove), Rect::new(0.0, 0.0, 10.0, 10.0))];
        app.nav(Nav::Right);
        assert!(app.confirm.is_none() && app.store.hosts.len() == 1);
        assert!(app.nav(Nav::Ok).is_empty());
        assert!(matches!(app.confirm, Some(Confirm::Remove { .. })));
        assert_eq!(app.focus, Target::ConfirmNo);
        app.nav(Nav::Back);
        assert!(app.confirm.is_none() && app.store.hosts.len() == 1);
        app.activate(Target::Setting(Setting::Remove));
        assert_eq!(app.activate(Target::ConfirmYes), vec![Action::Save]);
        assert!(app.store.hosts.is_empty());
        assert_eq!(app.screen, Screen::Home);
    }

    #[test]
    fn station_restart_flow() {
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.store.hosts.push(host());
        // Station ancienne : rien ne part.
        online(&mut app, "a", Some(StationLive { version: "0.4.9".into(), ..Default::default() }));
        assert!(app.activate(Target::Setting(Setting::StationRestart)).is_empty());
        online(&mut app, "a", Some(StationLive { version: "0.5.0".into(), supported: true, ..Default::default() }));
        let acts = app.activate(Target::Setting(Setting::StationRestart));
        assert_eq!(acts, vec![Action::Station { host: "a".into(), kind: StationKind::Restart, force: false }]);
        // Un appareil est en session : confirmation, puis « quand même ».
        app.station_reply("a", StationKind::Restart, Err(StationRefusal::InSession(Some("iPad".into()))));
        assert!(matches!(&app.confirm, Some(Confirm::Force { device, .. }) if device == "iPad"));
        let acts = app.activate(Target::ConfirmYes);
        assert_eq!(acts, vec![Action::Station { host: "a".into(), kind: StationKind::Restart, force: true }]);
        app.station_reply("a", StationKind::Restart, Ok(None));
        assert_eq!(app.station_waiting(), Some("a"));
        // Partie, puis revenue.
        app.live.get_mut("a").unwrap().online = Online::Offline;
        app.station_progress("a");
        online(&mut app, "a", Some(StationLive { version: "0.5.0".into(), supported: true, ..Default::default() }));
        app.station_progress("a");
        assert!(matches!(app.station_op.as_ref().map(|o| &o.step), Some(StationStep::Done(_))));
        assert_eq!(app.station_waiting(), None);
    }

    /// Mise à jour des Stations, le bandeau de l'accueil : le flux des réglages (confirmation, suivi), l'avis bref à
    /// la fin ; « Plus tard » gardé pour cet ordinateur et cette version.
    #[test]
    fn station_banner_flow() {
        use crate::station_offer::{HomeBanner, OfferBanner};
        crate::i18n::force_english(false);
        let mut app = App::new(Store::default(), Layout::Tv);
        app.screen = Screen::Home;
        app.store.hosts.push(host());
        let st = StationLive { version: "0.11.2".into(), supported: true, available: true, installable: true, update_version: Some("0.11.3".into()), ..Default::default() };
        online(&mut app, "a", Some(st));
        app.live.get_mut("a").unwrap().offer.banner = OfferBanner::Update("0.11.3".into());
        assert_eq!(app.home_banner("a"), Some(HomeBanner::Update("0.11.3".into())));
        // La flèche bas depuis « Se connecter » prend le bandeau.
        app.focus = Target::Connect;
        app.nav(Nav::Down);
        assert_eq!(app.focus, Target::OfferUpdate);
        app.nav(Nav::Up);
        assert_eq!(app.focus, Target::Connect);
        let acts = app.activate(Target::OfferUpdate);
        assert_eq!(acts, vec![Action::Station { host: "a".into(), kind: StationKind::Update, force: false }]);
        assert_eq!(app.home_banner("a"), Some(HomeBanner::Busy));
        // Un appareil est en session : la confirmation des réglages, puis « quand même ».
        app.station_reply("a", StationKind::Update, Err(StationRefusal::InSession(Some("iPad".into()))));
        assert!(matches!(&app.confirm, Some(Confirm::Force { device, .. }) if device == "iPad"));
        assert_eq!(app.activate(Target::ConfirmYes), vec![Action::Station { host: "a".into(), kind: StationKind::Update, force: true }]);
        assert_eq!(app.focus, Target::Connect);
        app.station_reply("a", StationKind::Update, Ok(Some("0.11.3".into())));
        online(&mut app, "a", Some(StationLive { version: "0.11.3".into(), supported: true, ..Default::default() }));
        app.station_progress("a");
        assert!(app.offer_tick().is_empty());
        assert!(app.station_op.is_none());
        assert_eq!(app.toast.as_ref().map(|(m, _)| m.as_str()), Some("KyberNow Station 0.11.3 est en place."));
        assert_eq!(app.home_banner("a"), None);

        // Un échec : son texte, « Réessayer » et « Plus tard ».
        online(&mut app, "a", Some(StationLive { version: "0.11.3".into(), supported: true, available: true, installable: true, update_version: Some("0.11.4".into()), ..Default::default() }));
        app.live.get_mut("a").unwrap().offer.banner = OfferBanner::Update("0.11.4".into());
        app.activate(Target::OfferUpdate);
        app.station_reply("a", StationKind::Update, Err(StationRefusal::TooSoon));
        assert!(matches!(app.home_banner("a"), Some(HomeBanner::Failed(m)) if m.contains("Réessayez dans une minute")));
        assert_eq!(app.activate(Target::OfferLater), vec![Action::Save]);
        let m = &app.store.station_offers["a"];
        assert_eq!(m.snoozed_version.as_deref(), Some("0.11.4"));
        assert!(m.snoozed_at > 0);
        assert_eq!(app.home_banner("a"), None);
        assert!(app.station_op.is_none());
    }

    /// L'avis après une mise à jour de l'app : « Tout mettre à jour » l'une après l'autre ; un appareil en session
    /// reste sur sa ligne (« Mettre à jour quand même ») ; « Plus tard » vaut pour celles qui ne sont pas à jour.
    #[test]
    fn station_notice_flow() {
        use crate::station_offer::RowState;
        crate::i18n::force_english(false);
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.screen = Screen::Home;
        app.store.hosts.push(host());
        app.store.hosts.push(Host { id: "b".into(), name: "B".into(), ..host() });
        let st = StationLive { version: "0.11.2".into(), supported: true, available: true, installable: true, update_version: Some("0.11.3".into()), ..Default::default() };
        online(&mut app, "a", Some(st.clone()));
        online(&mut app, "b", Some(st));
        assert!(app.can_show_station_notice());
        app.open_station_notice(vec![("a".into(), "A".into(), "0.11.3".into()), ("b".into(), "B".into(), "0.11.3".into())], "0.11.3");
        assert_eq!(app.focus, Target::NoticeMain);
        let n = app.station_notice.as_ref().unwrap();
        assert_eq!(n.title(), "Vos Stations aussi ont une mise à jour");
        assert_eq!(n.main_label(), Some("Tout mettre à jour"));
        assert_eq!(app.activate(Target::NoticeMain), vec![Action::Station { host: "a".into(), kind: StationKind::Update, force: false }]);
        // A : un appareil en session, sans la confirmation ; B part ensuite.
        app.station_reply("a", StationKind::Update, Err(StationRefusal::InSession(Some("iPad".into()))));
        assert!(app.confirm.is_none());
        assert_eq!(app.offer_tick(), vec![Action::Station { host: "b".into(), kind: StationKind::Update, force: false }]);
        app.station_reply("b", StationKind::Update, Ok(Some("0.11.3".into())));
        online(&mut app, "b", Some(StationLive { version: "0.11.3".into(), supported: true, ..Default::default() }));
        app.station_progress("b");
        assert!(app.offer_tick().is_empty());
        let n = app.station_notice.as_ref().unwrap();
        assert_eq!(n.rows[0].state, RowState::Refused("iPad".into()));
        assert_eq!(n.rows[1].state, RowState::Done);
        assert_eq!(n.later_label(), "Plus tard");
        // « Mettre à jour quand même » sur la ligne de A.
        assert_eq!(app.activate(Target::NoticeRow(0)), vec![Action::Station { host: "a".into(), kind: StationKind::Update, force: true }]);
        app.station_reply("a", StationKind::Update, Err(StationRefusal::Other("Échec".into())));
        app.offer_tick();
        // « Plus tard » : A remise à plus tard, pas B (à jour).
        assert_eq!(app.nav(Nav::Back), vec![Action::Save]);
        assert!(app.station_notice.is_none());
        assert_eq!(app.store.station_offers.get("a").and_then(|m| m.snoozed_version.as_deref()), Some("0.11.3"));
        assert!(!app.store.station_offers.contains_key("b"));
    }

    #[test]
    fn station_update_waits_for_version() {
        let mut app = App::new(Store::default(), Layout::Handheld);
        app.store.hosts.push(host());
        let mut st = StationLive { version: "0.5.0".into(), supported: true, available: true, installable: true, update_version: Some("0.5.1".into()), ..Default::default() };
        online(&mut app, "a", Some(st.clone()));
        let acts = app.activate(Target::Setting(Setting::StationUpdate));
        assert_eq!(acts, vec![Action::Station { host: "a".into(), kind: StationKind::Update, force: false }]);
        app.station_reply("a", StationKind::Update, Ok(Some("0.5.1".into())));
        st.installing = true;
        online(&mut app, "a", Some(st.clone()));
        app.station_progress("a");
        assert_eq!(app.station_waiting(), Some("a"));
        st = StationLive { version: "0.5.1".into(), supported: true, ..Default::default() };
        online(&mut app, "a", Some(st));
        app.station_progress("a");
        assert!(matches!(app.station_op.as_ref().map(|o| &o.step), Some(StationStep::Done(m)) if m.contains("0.5.1")));
        // Trop tôt : le texte du contrat.
        app.station_op = None;
        online(&mut app, "a", Some(StationLive { version: "0.5.1".into(), supported: true, ..Default::default() }));
        app.activate(Target::Setting(Setting::StationRestart));
        app.station_reply("a", StationKind::Restart, Err(StationRefusal::TooSoon));
        assert!(matches!(app.station_op.as_ref().map(|o| &o.step), Some(StationStep::Failed(_))));
    }

    /// Par le relais (hors de chez soi, ou une session de l'ordinateur y passe), ni redémarrage ni mise à jour de la
    /// Station : Admin les refuse. La raison prend la place des deux lignes ; rien ne part.
    #[test]
    fn no_station_restart_or_update_through_the_relay() {
        crate::i18n::force_english(false);
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.store.hosts.push(host());
        let st = StationLive { version: "0.5.0".into(), supported: true, available: true, installable: true, update_version: Some("0.5.1".into()), ..Default::default() };
        online(&mut app, "a", Some(st));
        // Les lignes de la rubrique Station qui concernent le redémarrage et la mise à jour : les deux boutons, ou, à
        // leur place, la raison (une ligne d'information).
        let station_rows = |app: &App| {
            app.rows(Section::Station).into_iter().filter(|r| matches!(r.setting, Setting::StationRestart | Setting::StationUpdate) || r.label == station_via_relay_text()).map(|r| (r.setting, r.enabled)).collect::<Vec<_>>()
        };
        // Sur le réseau, sans session par le relais : les deux boutons sont là.
        assert!(app.station_ready("a") && !app.station_via_relay("a"));
        assert_eq!(station_rows(&app), [(Setting::StationRestart, true), (Setting::StationUpdate, true)]);
        // Une session de l'ordinateur passe par le relais (puce « Par le relais ») : la raison à la place des deux boutons.
        let id = open(&mut app, "a");
        app.session_by_mut(id).unwrap().route = Some(RouteUi { kind: PathKind::Relay, rtt_client: Some(18.0), rtt_station: Some(2.5) });
        assert!(app.station_via_relay("a") && !app.station_ready("a"));
        assert_eq!(station_rows(&app), [(Setting::Info, true)]);
        assert!(app.activate(Target::Setting(Setting::StationRestart)).is_empty() && app.activate(Target::Setting(Setting::StationUpdate)).is_empty());
        // La session repasse par le réseau : de nouveau possibles.
        app.session_by_mut(id).unwrap().route = Some(RouteUi::default());
        assert!(app.station_ready("a"));
        assert_eq!(station_rows(&app).len(), 2);
        // Hors de chez soi (l'ordinateur ne répond que par le relais) : de même.
        app.live.get_mut("a").unwrap().online = Online::Away;
        assert!(app.station_via_relay("a") && !app.station_ready("a"));
        assert_eq!(station_rows(&app), [(Setting::Info, true)]);
        assert!(app.activate(Target::Setting(Setting::StationRestart)).is_empty());
        // La raison, dans les deux langues.
        assert_eq!(station_via_relay_text(), "Hors de chez vous, l'app ne peut ni redémarrer ni mettre à jour la Station.");
        crate::i18n::force_english(true);
        assert_eq!(station_via_relay_text(), "Away from home, the app can neither restart nor update the Station.");
        crate::i18n::force_english(false);
    }

    /// Les quatre places prises, « Accepter » est inactif (« Refuser » répond encore) ; en dessous, il répond.
    #[test]
    fn accept_is_inactive_when_the_four_places_are_taken() {
        crate::i18n::force_english(false);
        let mut app = desk();
        let a = open(&mut app, "a");
        let guest = |id: &str, pending: bool| ShareGuest { id: id.into(), name: id.to_uppercase(), app: "ios".into(), pending, via_relay: pending, ..Default::default() };
        let view = |guests: Vec<ShareGuest>| ShareView { code: "482917".into(), link: "kybernow://join?x".into(), web: "https://share.kybernow.app/j/482917".into(), relay: Some(ShareRelay::Joined), relay_since: None, guests, guests_speak: None };
        // Trois invités et une demande : il reste une place.
        app.share_reply(a, Ok(Some(view(vec![guest("g1", false), guest("g2", false), guest("g3", false), guest("r1", true)]))));
        assert!(!app.session().unwrap().share.as_ref().unwrap().full());
        assert_eq!(app.activate(Target::ShareAccept(3)), vec![Action::Share(a, ShareOp::Accept("r1".into()))]);
        // Quatre invités et une demande : « Accepter » ne part pas, « Refuser » oui ; le focus commence sur « Refuser ».
        app.share_reply(a, Ok(Some(view(vec![guest("g1", false), guest("g2", false), guest("g3", false), guest("g4", false), guest("r1", true)]))));
        assert!(app.session().unwrap().share.as_ref().unwrap().full());
        assert!(app.activate(Target::ShareAccept(4)).is_empty(), "plus de place");
        assert_eq!(app.activate(Target::ShareRefuse(4)), vec![Action::Share(a, ShareOp::Refuse("r1".into()))]);
        app.share_reply(a, Ok(Some(view(vec![guest("g1", false), guest("g2", false), guest("g3", false), guest("g4", false), guest("r1", true)]))));
        assert!(app.activate(Target::BarShare).is_empty());
        assert_eq!(app.focus, Target::ShareRefuse(4), "« Accepter » est inactif : le focus commence sur « Refuser »");
    }

    #[test]
    fn custom_profile() {
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.store.hosts.push(host());
        assert!(!app.selected().unwrap().settings.custom());
        app.store.hosts[0].settings.mbps = 80;
        assert!(app.selected().unwrap().settings.custom());
        // Choisir un profil y revient.
        app.activate(Target::Chip(Profile::Max));
        let st = &app.selected().unwrap().settings;
        assert!(!st.custom() && st.profile == Profile::Max && st.mbps == 0);
    }

    /// Un résultat du test comme le cœur le garde (`AutoResult`, les champs que l'interface lit).
    fn auto_result(codec: &str, height: u32, refresh: u32, network: &str) -> serde_json::Value {
        serde_json::json!({ "at": 1_795_000_000u64, "network": network, "codec": codec, "yuv444": true, "width": height * 16 / 9, "height": height, "refresh": refresh, "mbps": 300, "mode_mbps": 420, "reliable": false, "station": "A" })
    }

    /// Profil Auto (docs/profil-auto.md) : sans test gardé, le choisir ouvre le panneau du test (le profil d'avant
    /// reste) ; « Annuler » l'arrête ; la fin propose ses réglages ; « Appliquer » garde le résultat, met Auto et la
    /// définition et la fréquence du test ; avec un test gardé, Auto s'applique tout de suite.
    #[test]
    fn profil_auto_et_son_test() {
        crate::i18n::force_english(false);
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.store.hosts.push(host());
        app.machine.display = (3840, 2160);
        app.machine.refresh = 120;
        // Sans test : le panneau, le test part, le profil ne change pas.
        let acts = app.activate(Target::Chip(Profile::Auto));
        assert_eq!(acts, vec![Action::AutoTest { host: "a".into(), attempt: 1 }]);
        assert_eq!(app.selected().unwrap().settings.profile, Profile::Jeu);
        assert_eq!(app.autotest.as_ref().map(|p| p.state.clone()), Some(crate::autotest::State::Running(crate::autotest::waiting_steps())));
        assert_eq!(app.focus, Target::AutoCancel);
        // « Annuler » : le test s'arrête, rien ne change.
        assert_eq!(app.nav(Nav::Back), vec![Action::AutoTestCancel]);
        assert!(app.autotest.is_none());
        assert_eq!(app.selected().unwrap().settings.profile, Profile::Jeu);
        // Refait : un nouveau numéro ; l'avancement et la fin d'un test annulé sont ignorés.
        let acts = app.activate(Target::Chip(Profile::Auto));
        assert_eq!(acts, vec![Action::AutoTest { host: "a".into(), attempt: 2 }]);
        app.autotest_done(1, Err("vieux".into()));
        assert!(matches!(app.autotest.as_ref().unwrap().state, crate::autotest::State::Running(_)));
        let steps = vec![crate::autotest::Step { title: "Liaison".into(), state: crate::autotest::StepState::Done("Câble".into()) }];
        app.autotest_progress(2, steps.clone());
        assert_eq!(app.autotest.as_ref().unwrap().state, crate::autotest::State::Running(steps));
        // Échec : « Réessayer » relance.
        app.autotest_done(2, Err("Le test n'a pas pu joindre A.".into()));
        assert_eq!(app.focus, Target::AutoRetry);
        assert_eq!(app.activate(Target::AutoRetry), vec![Action::AutoTest { host: "a".into(), attempt: 3 }]);
        // Fin : « Réglages proposés », puis « Appliquer » (1440p à 60 Hz sur un écran 4K à 120 Hz).
        let choices = vec![crate::autotest::Choice { title: "Format vidéo".into(), value: "HEVC".into(), reason: "PyroWave demande un câble".into() }];
        // Le plafond de l'encodeur qui l'accompagne (`AutoResult::next_encoder_max`, calculé par le pilote) est gardé.
        app.autotest_done(3, Ok((choices, auto_result("hevc", 1440, 60, "Maison"), Some(200))));
        assert_eq!(app.focus, Target::AutoApply);
        assert_eq!(app.activate(Target::AutoApply), vec![Action::Save]);
        assert!(app.autotest.is_none());
        let st = &app.selected().unwrap().settings;
        assert_eq!((st.profile, st.resolution, st.fps, st.yuv444, st.reliable), (Profile::Auto, 1440, 60, true, false));
        assert_eq!(st.encoder_max, Some(200));
        // Une session trouve ensuite un plafond plus bas : remettre Auto avec le résultat gardé n'y touche pas.
        assert!(!st.custom());
        assert_eq!(app.codec_for(app.selected().unwrap()), "hevc");
        // « Débit adaptatif » ne rend pas « Personnalisé » ; le débit choisi, si.
        app.store.hosts[0].settings.adaptive = false;
        assert!(!app.store.hosts[0].settings.custom());
        // Un autre profil, puis Auto à nouveau : tout de suite, sans test (la définition revient à celle du test).
        app.store.hosts[0].settings.encoder_max = Some(150);
        app.activate(Target::Chip(Profile::Bureau));
        app.store.hosts[0].settings.resolution = 0;
        assert_eq!(app.activate(Target::Chip(Profile::Auto)), vec![Action::Save]);
        assert!(app.autotest.is_none());
        let st = &app.selected().unwrap().settings;
        assert_eq!((st.profile, st.resolution, st.fps, st.encoder_max), (Profile::Auto, 1440, 60, Some(150)));
        // La rubrique Image : « Refaire le test » avec la date et le réseau du test, puis « Débit adaptatif ».
        let rows = app.rows(Section::Picture);
        let i = rows.iter().position(|r| r.setting == Setting::AutoRetest).expect("Refaire le test");
        assert_eq!(rows[i + 1].setting, Setting::Adaptive);
        assert_eq!(rows[i - 1].setting, Setting::Bitrate);
        assert!(rows[i].hint.starts_with("Choisi par le test du ") && rows[i].hint.ends_with(" (Maison)."), "{}", rows[i].hint);
        assert_eq!(rows[i + 1].kind, RowKind::Toggle(false));
        assert_eq!(rows[i + 1].hint, "Baisse le débit quand le réseau sature, puis le remonte. Coupé, le débit ne bouge jamais.");
        app.choose(Setting::Adaptive, usize::MAX);
        assert!(app.store.hosts[0].settings.adaptive);
        // « Refaire le test » : le panneau.
        assert_eq!(app.choose(Setting::AutoRetest, usize::MAX), vec![Action::AutoTest { host: "a".into(), attempt: 4 }]);
        // Un format choisi rend « Personnalisé » : plus de ligne du test.
        app.autotest = None;
        app.store.hosts[0].settings.mbps = 80;
        assert!(app.rows(Section::Picture).iter().all(|r| r.setting != Setting::AutoRetest));
    }

    /// Le format d'Auto : PyroWave quand le test l'a choisi (le cœur le garde par câble seulement) ; l'aide de
    /// « Format vidéo » le dit.
    #[test]
    fn profil_auto_et_pyrowave() {
        crate::i18n::force_english(false);
        let mut app = App::new(Store::default(), Layout::Desktop);
        let mut h = host();
        h.pyrowave = true;
        h.settings.auto = Some(auto_result("pyrowave", 2160, 120, "Ethernet"));
        h.settings.pick_profile(Profile::Auto);
        app.store.hosts.push(h);
        app.machine.pyrowave = true;
        app.net.kind = NetKind::Ethernet;
        assert_eq!(app.codec_for(&app.store.hosts[0]), "pyrowave");
        let codec = app.rows(Section::Picture).into_iter().find(|r| r.setting == Setting::Codec).unwrap();
        assert_eq!(codec.hint, crate::pyrowave::auto_help(true, true));
        // L'aide de « Débit adaptatif » en PyroWave.
        let adaptive = app.rows(Section::Picture).into_iter().find(|r| r.setting == Setting::Adaptive).unwrap();
        assert!(adaptive.hint.ends_with("En PyroWave, il est en pause : la définition baisse à la place."));
        // Le décodeur ne le sait plus : HEVC.
        app.machine.pyrowave = false;
        assert_eq!(app.codec_for(&app.store.hosts[0]), "hevc");
    }

    /// En session : Auto sans test ne change pas le profil, le test s'ouvre après la session ; le bandeau « Autre réseau
    /// que celui du test » au début d'une session sur un autre réseau, et « Refaire le test » l'ouvre après la session.
    #[test]
    fn profil_auto_en_session() {
        crate::i18n::force_english(false);
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.store.hosts.push(host());
        app.net.kind = NetKind::Wifi;
        app.net.ssid = Some("Maison".into());
        let mut s = SessionUi::new(1, "a", "A", Profile::Jeu, false, false, 1);
        s.phase = Phase::Streaming;
        app.sessions.push(s);
        app.active = Some(1);
        app.screen = Screen::Session;
        assert!(app.activate(Target::BarPick(Profile::Auto)).is_empty());
        assert_eq!(app.session().unwrap().profile, Profile::Jeu);
        assert_eq!(app.autotest_pending.as_deref(), Some("a"));
        let notice = |app: &App| app.session().and_then(|s| s.notice.as_ref()).map(|n| n.0.clone());
        assert_eq!(notice(&app).as_deref(), Some("Le test se fera à la fin de la session."));
        app.session_mut().unwrap().notice = None;
        assert!(app.poll_autotest().is_empty(), "pas pendant la session");
        // Le même réseau que le test : pas de bandeau.
        app.store.hosts[0].settings.auto = Some(auto_result("hevc", 2160, 60, "Maison"));
        app.store.hosts[0].settings.pick_profile(Profile::Auto);
        app.session_by_mut(1).unwrap().profile = Profile::Auto;
        app.auto_network_check(1);
        assert!(!app.session().unwrap().auto_banner_visible());
        // Un autre réseau : le bandeau, une fois.
        let mut s = SessionUi::new(2, "a", "A", Profile::Auto, false, false, 1);
        s.phase = Phase::Streaming;
        app.sessions.push(s);
        app.active = Some(2);
        app.net.ssid = Some("Bureau".into());
        app.auto_network_check(2);
        assert!(app.session().unwrap().auto_banner_visible());
        assert!(app.activate(Target::AutoBannerRetest).is_empty());
        assert!(!app.session().unwrap().auto_banner_visible());
        assert_eq!(notice(&app).as_deref(), Some("Le test se fera à la fin de la session."));
        // « Refaire le test » des réglages pendant la session : l'avis en toast.
        assert!(app.open_autotest("a").is_empty());
        assert_eq!(app.toast.as_ref().map(|t| t.0.as_str()), Some("Le test se fera à la fin de la session."));
        // La session finie, à l'accueil : le panneau s'ouvre.
        app.sessions.clear();
        app.active = None;
        app.screen = Screen::Home;
        assert_eq!(app.poll_autotest(), vec![Action::AutoTest { host: "a".into(), attempt: 1 }]);
        assert!(app.autotest_pending.is_none());
    }

    /// L'encodeur de l'ordinateur refuse l'image au départ (`Notice::EncoderCeiling`) : le débit où la session a dû
    /// redescendre devient le plafond de cet ordinateur, gardé (à enregistrer une fois) ; pas d'avis à l'écran ; un
    /// ordinateur sans réglages ici (emprunté, partage) n'en garde pas. Un fichier d'avant n'en a pas.
    #[test]
    fn plafond_de_l_encodeur() {
        let old: crate::model::HostSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(old.encoder_max, None);
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.store.hosts.push(host());
        let mut s = SessionUi::new(1, "a", "A", Profile::Jeu, false, false, 1);
        s.phase = Phase::Streaming;
        app.sessions.push(s);
        app.active = Some(1);
        assert!(app.encoder_ceiling(1, 250));
        assert_eq!(app.store.hosts[0].settings.encoder_max, Some(250));
        assert!(!app.encoder_ceiling(1, 250), "le même : rien à enregistrer");
        assert!(app.encoder_ceiling(1, 200));
        assert_eq!(app.store.hosts[0].settings.encoder_max, Some(200));
        assert!(app.session().unwrap().notice.is_none());
        // Gardé dans le fichier, relu tel quel ; hors du profil (jamais « Personnalisé »).
        let json = serde_json::to_value(&app.store.hosts[0].settings).unwrap();
        assert_eq!(json["encoder_max"], 200);
        let back: crate::model::HostSettings = serde_json::from_value(json).unwrap();
        assert_eq!(back.encoder_max, Some(200));
        assert!(!back.custom());
        // Une session d'un ordinateur inconnu ici, ou finie : rien.
        app.sessions.push(SessionUi::new(2, "zz", "Z", Profile::Jeu, false, false, 1));
        assert!(!app.encoder_ceiling(2, 100));
        assert!(!app.encoder_ceiling(9, 100));
    }

    #[test]
    fn last_session_of_0_4() {
        // Un fichier écrit par la 0.4.x : ni fréquence ni format à part.
        let old: crate::model::LastSession = serde_json::from_str(r#"{"median":6.8,"p95":9.4,"seconds":4320,"mode":"1920 × 1200 · HEVC","mbps":38.0,"at":1}"#).unwrap();
        assert_eq!((old.hz, old.codec.as_str()), (0, ""));
        assert_eq!(old.transmitted(), "1920 × 1200 · HEVC · 38 Mbit/s");
        let new = crate::model::LastSession { mode: "2560 × 1440".into(), hz: 120, codec: "HEVC".into(), mbps: 80.0, ..Default::default() };
        assert_eq!(new.transmitted(), "2560 × 1440 · 120 Hz · HEVC · 80 Mbit/s");
    }

    #[test]
    fn admin_address() {
        // L'adresse vient de `kybernow_rules::address::admin_url` ; le QR code de Réglages › Station la prend.
        assert!(qrcodegen::QrCode::encode_text(&admin_url("fe80::1", 9443), qrcodegen::QrCodeEcc::Medium).is_ok());
    }

    #[test]
    fn wake_or_retry() {
        let mut app = App::new(Store::default(), Layout::Handheld);
        app.store.hosts.push(host());
        app.live.entry("a".into()).or_default().online = Online::Offline;
        // Ni carte apprise ni MAC saisie : rien à envoyer.
        assert!(app.activate(Target::Wake).is_empty());
        app.store.hosts[0].wake.push(crate::model::WakeCard { mac: "3C:7C:3F:12:AB:CD".into(), ..Default::default() });
        assert_eq!(app.activate(Target::Wake), vec![Action::Wake("a".into())]);
        assert!(app.is_waking("a"));
        assert_eq!(app.waking_host(), Some("a"));
        // Pendant la connexion, le redémarrage de la Station s'annule comme le reste.
        let id = app.new_session_id();
        let mut s = SessionUi::new(id, "a", "A", Profile::Jeu, false, false, 1);
        s.phase = Phase::StationRestarting;
        app.open_session(s);
        assert_eq!(app.session_back(), vec![Action::CancelConnect(id)]);
    }

    /// Les lignes de la rubrique Image : « Écrans » juste sous « Définition »,
    /// au bureau seulement (le Deck, le salon et l'OS restent sur un écran).
    #[test]
    fn displays_row_follows_the_core() {
        let labels = |app: &App| app.rows(Section::Picture).iter().map(|r| r.label.clone()).collect::<Vec<_>>();
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.store.hosts.push(host());
        crate::i18n::force_english(false);
        let l = labels(&app);
        assert_eq!(&l[..3], ["Définition", "Écrans", "Fréquence"], "{l:?}");
        // Actif : les trois valeurs, Auto d'abord ; Auto par défaut.
        let row = app.rows(Section::Picture).into_iter().find(|r| r.setting == Setting::Displays).unwrap();
        assert!(row.enabled);
        let RowKind::Choice { options, current, disabled, .. } = &row.kind else { panic!("pas des valeurs au choix") };
        assert_eq!(options, &["Auto", "Cet écran", "Tous les écrans"]);
        assert_eq!((*current, disabled.iter().any(|d| *d)), (0, false));
        assert!(row.hint.starts_with("Auto : tous les écrans de cet appareil en Bureau et Max, un seul en Jeu et en Personnalisé."), "{}", row.hint);
        // Choisir une valeur la garde, sans rendre le profil « Personnalisé ».
        app.activate(Target::Choice(Setting::Displays, 2));
        assert_eq!(app.selected().unwrap().settings.displays, "all");
        assert!(!app.selected().unwrap().settings.custom());
        app.activate(Target::Choice(Setting::Displays, 1));
        assert_eq!(app.selected().unwrap().settings.displays, "this");
        // Inactif (le cœur le dit : définition sur mesure, sans écran virtuel) : la valeur montrée, rien à changer.
        app.screens_plan = ScreensPlan { count: 1, enabled: false, shown: 1 };
        app.store.hosts[0].settings.resolution = 1080;
        let row = app.rows(Section::Picture).into_iter().find(|r| r.setting == Setting::Displays).unwrap();
        assert!(!row.enabled);
        assert_eq!(row.hint, "Avec une définition sur mesure, la session prend un seul écran.");
        let RowKind::Choice { current, disabled, .. } = &row.kind else { panic!() };
        assert_eq!((*current, disabled.clone()), (1, vec![true, false, true]));
        // Inactif faute d'écran virtuel (réglage coupé, Station sans pilote) : la ligne grisée sur
        // « Cet écran », sans aide (pas celle d'Auto, qui ne vaut pas), comme sur Mac.
        app.store.hosts[0].settings.resolution = 0;
        let row = app.rows(Section::Picture).into_iter().find(|r| r.setting == Setting::Displays).unwrap();
        assert!(!row.enabled);
        assert_eq!(row.hint, "", "pas d'aide quand la ligne est inactive sans écran virtuel");
        let RowKind::Choice { current, disabled, .. } = &row.kind else { panic!() };
        assert_eq!((*current, disabled.clone()), (1, vec![true, false, true]));
        // Une définition sur mesure garde son aide, écran virtuel ou non.
        app.store.hosts[0].settings.resolution = 1080;
        let row = app.rows(Section::Picture).into_iter().find(|r| r.setting == Setting::Displays).unwrap();
        assert_eq!(row.hint, "Avec une définition sur mesure, la session prend un seul écran.");
        app.store.hosts[0].settings.resolution = 0;
        // Actif de nouveau : l'aide d'Auto.
        app.screens_plan = ScreensPlan::default();
        let row = app.rows(Section::Picture).into_iter().find(|r| r.setting == Setting::Displays).unwrap();
        assert!(row.enabled && row.hint.starts_with("Auto : tous les écrans"));
        app.screens_plan = ScreensPlan { count: 1, enabled: false, shown: 1 };
        app.store.hosts[0].settings.resolution = 1080;
        app.store.hosts[0].settings.displays = "all".into();
        app.activate(Target::Choice(Setting::Displays, 0));
        assert_eq!(app.selected().unwrap().settings.displays, "all", "inactif : le réglage ne bouge pas");
        // Anglais.
        crate::i18n::force_english(true);
        let row = app.rows(Section::Picture).into_iter().find(|r| r.setting == Setting::Displays).unwrap();
        assert_eq!((row.label.as_str(), row.hint.as_str()), ("Displays", "With a custom resolution, the session takes a single display."));
        crate::i18n::force_english(false);
        // Les autres interfaces n'ont pas la ligne.
        for layout in [Layout::Handheld, Layout::Tv] {
            let mut app = App::new(Store::default(), layout);
            app.store.hosts.push(host());
            assert!(!app.rows(Section::Picture).iter().any(|r| r.setting == Setting::Displays));
        }
    }

    #[test]
    fn last_session_with_several_displays() {
        crate::i18n::force_english(false);
        let one = crate::model::LastSession { mode: "3840 × 2160".into(), hz: 160, codec: "HEVC".into(), mbps: 120.0, screens: 1, ..Default::default() };
        assert_eq!(one.transmitted(), "3840 × 2160 · 160 Hz · HEVC · 120 Mbit/s");
        let three = crate::model::LastSession { screens: 3, ..one.clone() };
        assert_eq!(three.transmitted(), "3 écrans · 3840 × 2160 · 160 Hz · HEVC · 120 Mbit/s");
        crate::i18n::force_english(true);
        assert_eq!(three.transmitted(), "3 displays · 3840 × 2160 · 160 Hz · HEVC · 120 Mbit/s");
        crate::i18n::force_english(false);
        // Un fichier d'avant le multi-écrans : un seul écran.
        let old: crate::model::LastSession = serde_json::from_str(r#"{"median":6.8,"p95":9.4,"seconds":4320,"mode":"1920 × 1200","hz":120,"codec":"HEVC","mbps":38.0,"at":1}"#).unwrap();
        assert_eq!(old.screens, 0);
        assert_eq!(old.transmitted(), "1920 × 1200 · 120 Hz · HEVC · 38 Mbit/s");
    }

    // MARK: - Plusieurs ordinateurs (docs/plusieurs-ordinateurs.md)

    /// Un bureau avec cinq ordinateurs (a à e) ; chacun en ligne.
    fn desk() -> App {
        let mut app = App::new(Store::default(), Layout::Desktop);
        for id in ["a", "b", "c", "d", "e"] {
            app.store.hosts.push(Host { id: id.into(), name: id.to_uppercase(), ..host() });
            app.live.entry(id.into()).or_default().online = Online::Online;
        }
        app
    }

    fn open(app: &mut App, host: &str) -> SessionId {
        let id = app.new_session_id();
        let mut s = SessionUi::new(id, host, &host.to_uppercase(), Profile::Bureau, false, false, 1);
        s.phase = Phase::Streaming;
        app.open_session(s);
        id
    }

    /// « L'interface a la main » (LINAPP-04 à 06) : chaque panneau ouvert depuis le menu (Prêter, Écran,
    /// Partager), le clavier de « Touches » et chaque menu déroulant de la barre gardent l'entrée ; Échap
    /// (`session_back`) referme un menu déroulant sans ouvrir le menu de session.
    #[test]
    fn ui_owns_input_while_a_panel_is_open() {
        let mut app = desk();
        let a = open(&mut app, "a");
        assert!(!app.session_by(a).unwrap().ui_owns_input(), "à l'image : l'ordinateur a la main");
        app.session_back();
        assert!(app.session_by(a).unwrap().menu && app.session_by(a).unwrap().ui_owns_input(), "menu de session");
        for set in [
            (|s: &mut SessionUi| s.lend_panel = true) as fn(&mut SessionUi),
            |s| s.watch_panel = true,
            |s| s.share_panel = true,
            |s| s.keys = true,
            |s| s.bar_menu = Some(BarMenu::Camera),
        ] {
            let s = app.session_by_mut(a).unwrap();
            s.menu = false;
            set(s);
            assert!(s.ui_owns_input(), "panneau ouvert depuis le menu, menu refermé");
            *s = { let mut n = SessionUi::new(a, "a", "A", Profile::Bureau, false, false, 1); n.phase = Phase::Streaming; n };
        }
        let s = app.session_by_mut(a).unwrap();
        s.bar = true;
        s.bar_menu = Some(BarMenu::Camera);
        app.session_back();
        let s = app.session_by(a).unwrap();
        assert!(s.bar_menu.is_none() && !s.menu && s.bar, "Échap referme le menu déroulant, pas plus");
        assert!(!s.ui_owns_input());
    }

    /// La caméra de l'appareil (docs/link-ui.md, « Caméra de l'appareil ») : rien tant que l'ordinateur ne la
    /// propose pas ; puis le menu l'allume (sur la webcam choisie), une autre webcam se prend sans éteindre,
    /// l'ordinateur dit quand elle part (voyant), un refus l'éteint avec son avis, et la proposition retirée
    /// ferme le menu.
    #[test]
    fn camera_follows_the_computer() {
        let mut app = desk();
        let a = open(&mut app, "a");
        assert!(app.session_by_mut(a).unwrap().toggle_camera().is_empty(), "pas proposée : rien");
        let cams = vec![("/dev/video0".to_string(), "Intégrée".to_string()), ("/dev/video2".to_string(), "Logitech C920".to_string())];
        assert_eq!(app.camera_offer(a, true, cams, Some("/dev/video2".into())), vec![Action::Save], "le réglage apparaît");
        assert_eq!(app.session_by(a).unwrap().camera_current.as_deref(), Some("/dev/video2"));
        assert!(app.activate(Target::BarCamera).is_empty());
        assert_eq!(app.session_by(a).unwrap().bar_menu, Some(BarMenu::Camera));
        assert_eq!(app.activate(Target::BarCameraToggle), vec![Action::CameraOn(a, Some("/dev/video2".into()))]);
        assert_eq!(app.session_by(a).unwrap().camera, CameraState::Starting);
        app.camera_state(a, CameraState::Sending, Some("1280 × 720 · 30 i/s · H.264 · 1,4 Mbit/s".into()), None);
        app.activate(Target::BarCamera);
        assert_eq!(
            app.activate(Target::BarCameraPick(0)),
            vec![Action::CameraPick("/dev/video0".into()), Action::CameraOn(a, Some("/dev/video0".into()))]
        );
        app.camera_state(a, CameraState::Off, Some("ignorée".into()), Some("Pixel envoie déjà sa caméra à A.".into()));
        let s = app.session_by(a).unwrap();
        assert!(s.camera == CameraState::Off && s.camera_line.is_none());
        assert_eq!(s.notice.as_ref().map(|n| n.0.as_str()), Some("Pixel envoie déjà sa caméra à A."));
        app.activate(Target::BarCamera);
        assert!(app.camera_offer(a, false, Vec::new(), None).is_empty());
        assert_eq!(app.session_by(a).unwrap().bar_menu, None);
        assert_eq!(app.session_by_mut(a).unwrap().toggle_camera(), Vec::<Action>::new());
    }

    /// « Garder le son » (bouton du haut-parleur) s'allume et s'éteint pour la session de la barre et
    /// l'annonce avec son identifiant ; « Couper le son » du menu de session est un autre choix. Qui est
    /// active, et qui s'entend, c'est le registre du cœur (`device::focus`).
    #[test]
    fn keep_sound_belongs_to_the_session_of_the_bar() {
        let mut app = desk();
        let (a, b) = (open(&mut app, "a"), open(&mut app, "b"));
        assert_eq!(app.active, Some(b), "la session ouverte devient active");
        assert_eq!(app.activate(Target::BarSound), vec![Action::KeepSound(b, true)]);
        app.activate_session(a);
        assert!(app.session_by(b).unwrap().keep_sound && !app.session_by(a).unwrap().keep_sound);
        assert_eq!(app.activate(Target::BarSound), vec![Action::KeepSound(a, true)]);
        assert_eq!(app.activate(Target::BarSound), vec![Action::KeepSound(a, false)]);
        assert_eq!(app.activate(Target::Menu(MenuItem::Sound)), vec![Action::Mute(a, true)]);
        assert!(app.session_by(a).unwrap().muted && !app.session_by(a).unwrap().keep_sound);
    }

    /// Le mode d'une session de plus est la surface de sa fenêtre, à la fréquence de son écran ;
    /// une définition choisie garde la largeur de la fenêtre ; sur batterie, « Alléger » plafonne à 60.
    #[test]
    fn an_extra_session_takes_its_window_size() {
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.machine.display = (3840, 2160);
        app.machine.refresh = 144;
        let mut h = host();
        // La fenêtre : deux tiers d'un écran 4K, en pixels.
        assert_eq!(app.mode_for(&h, (2560, 1440), 144), (2560, 1440, 144));
        assert_eq!(app.session_mode(&h), (3840, 2160, 144), "l'écran de l'appareil n'a pas changé");
        h.settings.resolution = 1080;
        assert_eq!(app.mode_for(&h, (2560, 1440), 144), (1920, 1080, 144));
        h.settings.fps = 90;
        assert_eq!(app.mode_for(&h, (2560, 1440), 144).2, 90);
        h.settings.fps = 0;
        app.machine.battery = Some((50, false));
        assert_eq!(app.mode_for(&h, (2560, 1440), 144).2, 60);
    }

    /// Quand la session active se termine, celle qui l'a été en dernier reprend la main (comme
    /// dans le registre du cœur, qui a le dernier mot) ; la dernière fermée laisse l'app sans
    /// session active.
    #[test]
    fn the_last_active_session_takes_over() {
        let mut app = desk();
        let (a, b, c) = (open(&mut app, "a"), open(&mut app, "b"), open(&mut app, "c"));
        app.activate_session(a);
        app.activate_session(c);
        // L'ordre des activations : b, a, c. c se termine : a reprend la main.
        assert!(app.close_session(c));
        assert_eq!(app.active, Some(a));
        // Une session qui n'est pas active se termine : la session active ne change pas.
        assert!(!app.close_session(b));
        assert_eq!(app.active, Some(a));
        assert!(app.close_session(a));
        assert_eq!((app.active, app.sessions.len()), (None, 0));
        // Un identifiant ne sert qu'une fois : le suivant n'est jamais celui d'une session finie.
        let d = open(&mut app, "d");
        assert!(d > c);
        // Activer une session qui n'existe plus ne change rien.
        assert!(!app.activate_session(a) && app.active == Some(d));
    }

    /// La barre d'une session qu'on quitte se ferme ; un écran ouvert par-dessus la session (les
    /// manettes) revient à la session de la fenêtre qui prend la main.
    #[test]
    fn switching_closes_the_bar_and_brings_back_the_session() {
        let mut app = desk();
        let (a, b) = (open(&mut app, "a"), open(&mut app, "b"));
        app.activate_session(a);
        {
            let s = app.session_mut().unwrap();
            s.bar = true;
            s.bar_menu = Some(BarMenu::Computers);
        }
        app.screen = Screen::Gamepads;
        app.back_to = Screen::Session;
        assert!(app.activate_session(b));
        assert!(app.session_by(a).is_some_and(|s| !s.bar && s.bar_menu.is_none()));
        assert_eq!((app.screen, app.back_to), (Screen::Session, Screen::Home));
    }

    /// Le menu « Ordinateurs » : un clic ouvre une session de plus (en ligne), réveille (hors ligne), ou
    /// remet la fenêtre devant (déjà en session) ; quatre ordinateurs au plus ; le même jamais deux fois.
    #[test]
    fn the_computers_menu_connects_wakes_or_shows() {
        let mut app = desk();
        app.store.hosts[2].wake.push(crate::model::WakeCard { mac: "3C:7C:3F:12:AB:CD".into(), ..Default::default() });
        let a = open(&mut app, "a");
        // En ligne, pas encore en session : une session de plus, avec le profil de l'ordinateur.
        app.session_mut().unwrap().bar_menu = Some(BarMenu::Computers);
        assert_eq!(app.activate(Target::BarComputer(1)), vec![Action::Connect { host: "b".into(), profile: Profile::Jeu }]);
        assert!(app.session().unwrap().bar_menu.is_none(), "le menu se referme");
        let b = open(&mut app, "b");
        // Déjà en session : sa fenêtre passe devant, sans nouvelle session.
        assert_eq!(app.activate(Target::BarComputer(0)), vec![Action::ShowSession(a)]);
        assert_eq!(app.activate(Target::BarComputer(1)), vec![Action::ShowSession(b)]);
        // Hors ligne avec une carte apprise : le réveil, comme l'accueil ; pendant le réveil, rien de plus.
        app.live.get_mut("c").unwrap().online = Online::Offline;
        assert_eq!(app.activate(Target::BarComputer(2)), vec![Action::Wake("c".into())]);
        assert!(app.is_waking("c"));
        app.session_mut().unwrap().bar_menu = Some(BarMenu::Computers);
        assert!(app.activate(Target::BarComputer(2)).is_empty());
        assert_eq!(app.session().unwrap().bar_menu, Some(BarMenu::Computers), "une ligne inactive laisse le menu ouvert");
        // Hors ligne sans adresse : « Réessayer ».
        app.live.get_mut("d").unwrap().online = Online::Offline;
        assert_eq!(app.activate(Target::BarComputer(3)), vec![Action::Poll]);
        // Quatre au plus : le quatrième s'ouvre, le cinquième est refusé (« Se connecter » inactif).
        app.live.get_mut("c").unwrap().online = Online::Online;
        app.live.get_mut("d").unwrap().online = Online::Online;
        app.waking = None;
        open(&mut app, "c");
        assert_eq!(app.activate(Target::BarComputer(4)), vec![Action::Connect { host: "e".into(), profile: Profile::Jeu }]);
        open(&mut app, "d");
        assert!(app.sessions_full());
        app.session_mut().unwrap().bar_menu = Some(BarMenu::Computers);
        assert!(app.activate(Target::BarComputer(4)).is_empty());
        assert_eq!(app.session().unwrap().bar_menu, Some(BarMenu::Computers));
        // Les sessions déjà ouvertes s'affichent toujours.
        assert_eq!(app.activate(Target::BarComputer(0)), vec![Action::ShowSession(a)]);
    }

    /// Une session finie sur une erreur garde son message dans sa fenêtre jusqu'à « Fermer », mais le cœur l'a
    /// désinscrite : elle ne compte plus pour la limite de quatre, ni pour « Afficher » (on peut se reconnecter à
    /// cet ordinateur), ni pour le seuil de « Garder le son » (deux sessions en cours).
    #[test]
    fn un_essai_ne_cherche_rien_sur_le_reseau() {
        use kybernow_ui::pairing::hides_network;
        assert!(hides_network(Some("1")) && hides_network(Some("oui")));
        assert!(!hides_network(None) && !hides_network(Some("0")) && !hides_network(Some("")));
    }

    #[test]
    fn a_failed_session_no_longer_counts() {
        let mut app = desk();
        let ids: Vec<SessionId> = ["a", "b", "c", "d"].iter().map(|h| open(&mut app, h)).collect();
        assert!(app.sessions_full() && app.running_sessions() == 4);
        assert!(app.activate(Target::BarComputer(4)).is_empty(), "quatre en cours : « Se connecter » est inactif");
        app.session_by_mut(ids[3]).unwrap().phase = Phase::Ended { error: Some("Un autre appareil a pris la main".into()) };
        assert!(!app.sessions_full() && app.running_sessions() == 3 && app.sessions.len() == 4);
        assert!(app.session_of_host("d").is_none() && app.session_of_host("c").is_some());
        assert_eq!(app.activate(Target::BarComputer(4)), vec![Action::Connect { host: "e".into(), profile: Profile::Jeu }]);
        // On peut se reconnecter à l'ordinateur dont la session a échoué ; le message n'est pas « Afficher ».
        app.activate_session(ids[0]);
        assert_eq!(app.activate(Target::BarComputer(3)), vec![Action::Connect { host: "d".into(), profile: Profile::Jeu }]);
        // Deux sessions en cours, dont une finie : une seule compte, pas de « Garder le son ».
        let mut app = desk();
        let (a, b) = (open(&mut app, "a"), open(&mut app, "b"));
        assert_eq!(app.running_sessions(), 2);
        app.session_by_mut(a).unwrap().phase = Phase::Ended { error: Some("coupée".into()) };
        assert_eq!((app.running_sessions(), app.active), (1, Some(b)));
        // Un identifiant ne sert jamais deux fois : la session finie garde le sien tant qu'elle est dans la liste.
        assert!(app.session_by(a).is_some_and(|s| !s.running()));
    }

    /// Face à une Station Mac (docs/link-ui.md) : le menu Touches propose les touches du Mac, envoyées telles
    /// quelles ; un invité garde celles d'un PC ; « Ctrl agit comme ⌘ » n'est dans Commandes que face à un Mac,
    /// allumé tant qu'on ne l'a pas éteint, gardé pour l'ordinateur et donné tout de suite à ses sessions.
    #[test]
    fn keys_and_ctrl_command_with_a_mac() {
        crate::i18n::force_english(false);
        let mut app = desk();
        app.store.hosts[0].os = Some("macOS 26.1".into());
        app.store.hosts[1].os = Some("Windows 11 Pro".into());
        let (a, b) = (open(&mut app, "a"), open(&mut app, "b"));
        assert!(app.session_mac(app.session_by(a).unwrap()));
        assert!(!app.session_mac(app.session_by(b).unwrap()));
        assert_eq!(app.activate(Target::Shortcut(0)), vec![Action::Shortcut(b, SHORTCUTS[0].keys.to_vec())]);
        app.activate_session(a);
        assert_eq!(app.activate(Target::BarShortcut(0)), vec![Action::Shortcut(a, vec![0xE05B, 0x0F])], "⌘ ⇥");
        assert_eq!(app.activate(Target::BarShortcut(4)), vec![Action::Shortcut(a, vec![0x38, 0xE05B, 0x01])], "⌥ ⌘ Échap");
        assert!(app.activate(Target::Shortcut(5)).is_empty(), "le menu du Mac n'a que cinq touches");
        // Un invité ne connaît pas le système de l'ordinateur : le menu d'un PC.
        let g = app.new_session_id();
        app.open_session(SessionUi::guest(g, "a", "A", ShareRole::Kbm));
        assert!(!app.session_mac(app.session_by(g).unwrap()));
        // Le réglage, face au Mac seulement.
        app.store.selected = Some("a".into());
        let row = app.rows(Section::Controls).into_iter().find(|r| r.setting == Setting::CtrlCommand).expect("face à un Mac");
        assert_eq!((row.label.as_str(), &row.kind), ("Ctrl agit comme ⌘", &RowKind::Toggle(true)));
        assert_eq!(app.activate(Target::Setting(Setting::CtrlCommand)), vec![Action::Save, Action::ControlAsCommand("a".into(), false)]);
        assert_eq!(app.store.hosts[0].settings.ctrl_command, Some(false));
        assert_eq!(app.activate(Target::Setting(Setting::CtrlCommand)), vec![Action::Save, Action::ControlAsCommand("a".into(), true)]);
        app.store.selected = Some("b".into());
        assert!(!app.rows(Section::Controls).iter().any(|r| r.setting == Setting::CtrlCommand));
    }

    /// Manettes indisponibles sur l'ordinateur (docs/link-ui.md) : l'avis bref une fois par session, quand l'image
    /// est là et qu'une manette est branchée ; jamais pour un ordinateur qui les crée, ni pour un invité.
    #[test]
    fn pads_unavailable_said_once_per_session() {
        crate::i18n::force_english(false);
        let mut app = desk();
        app.live.get_mut("a").unwrap().pads_unavailable = true;
        let a = open(&mut app, "a");
        let said = |app: &App, id| app.session_by(id).unwrap().notice.as_ref().map(|n| n.0.clone());
        app.pads_unavailable_notice(a, 1);
        assert_eq!(said(&app, a), None, "pas encore d'image");
        app.session_by_mut(a).unwrap().opened_at = Some(Instant::now());
        app.pads_unavailable_notice(a, 0);
        assert_eq!(said(&app, a), None, "aucune manette branchée");
        app.pads_unavailable_notice(a, 1);
        assert_eq!(said(&app, a).as_deref(), Some("Manettes indisponibles sur cet ordinateur."));
        app.session_by_mut(a).unwrap().notice = None;
        app.pads_unavailable_notice(a, 2);
        assert_eq!(said(&app, a), None, "une fois par session");
        let b = open(&mut app, "b");
        app.session_by_mut(b).unwrap().opened_at = Some(Instant::now());
        app.pads_unavailable_notice(b, 1);
        assert_eq!(said(&app, b), None, "l'ordinateur b crée les manettes");
        let g = app.new_session_id();
        let mut guest = SessionUi::guest(g, "a", "A", ShareRole::Player);
        guest.opened_at = Some(Instant::now());
        app.open_session(guest);
        app.pads_unavailable_notice(g, 1);
        assert_eq!(said(&app, g), None, "un invité ne le voit pas");
    }

    /// « Stylet : Pression / Souris » (docs/link-ui.md) : « Pression » la première fois ; la ligne du menu de la souris,
    /// la tuile et Ctrl+Alt+Maj+P changent la session et le retiennent pour l'ordinateur (un invité part en
    /// « Pression », un ordinateur emprunté garde le sien) ; le raccourci le dit en avis bref ; le réglage de la rubrique
    /// Commandes (toujours là) vaut tout de suite pour la session.
    #[test]
    fn pen_pressure_or_mouse() {
        crate::i18n::force_english(false);
        let mut app = desk();
        let a = open(&mut app, "a");
        assert_eq!(app.session_by(a).unwrap().pen, "pressure");
        assert_eq!(app.pen_choice("a", false), "pressure");
        // La ligne « Stylet » du menu de la souris : tout de suite, retenu, le menu se ferme.
        assert!(app.activate(Target::BarMouse).is_empty());
        assert_eq!(app.activate(Target::BarPenPick(1)), vec![Action::Save]);
        assert_eq!(app.session_by(a).unwrap().bar_menu, None);
        assert_eq!(app.session_by(a).unwrap().pen, "mouse");
        assert_eq!(app.store.host("a").unwrap().settings.pen, "mouse");
        assert_eq!(app.pen_choice("a", false), "mouse");
        assert_eq!(app.pen_choice("a", true), "pressure", "un invité part en « Pression »");
        // Le raccourci : l'autre choix, avec l'avis bref.
        assert_eq!(app.toggle_pen(a, true), vec![Action::Save]);
        let s = app.session_by(a).unwrap();
        assert_eq!((s.pen.as_str(), s.notice.as_ref().map(|n| n.0.as_str())), ("pressure", Some("Stylet\u{202f}: pression")));
        // La tuile : bascule sans avis (son sous-titre le dit).
        app.session_by_mut(a).unwrap().notice = None;
        app.session_by_mut(a).unwrap().menu = true;
        assert_eq!(app.activate(Target::Menu(MenuItem::Pen)), vec![Action::Save]);
        assert!(app.session_by(a).unwrap().notice.is_none());
        assert_eq!(app.store.host("a").unwrap().settings.pen, "mouse");
        // Réglages de l'ordinateur, rubrique Commandes : « Stylet », ses deux choix, son aide, juste après la souris.
        let rows = app.rows(Section::Controls);
        let i = rows.iter().position(|r| r.setting == Setting::Pen).expect("Stylet");
        assert_eq!(rows[i - 1].setting, Setting::Mouse);
        assert_eq!(rows[i].label, "Stylet");
        assert!(rows[i].hint.starts_with("Pression\u{202f}: le stylet arrive comme un vrai stylet"));
        assert!(matches!(&rows[i].kind, RowKind::Choice { options, current: 1, .. } if *options == vec!["Pression".to_string(), "Souris".to_string()]));
        assert_eq!(app.choose(Setting::Pen, 0), vec![Action::Save]);
        assert_eq!(app.session_by(a).unwrap().pen, "pressure", "la session le prend tout de suite");
        app.choose(Setting::Pen, usize::MAX);
        assert_eq!((app.store.host("a").unwrap().settings.pen.as_str(), app.session_by(a).unwrap().pen.as_str()), ("mouse", "mouse"));
        // Un ordinateur emprunté garde le sien.
        app.store.borrowed.push(crate::model::Borrowed { id: "lend:m".into(), pen_mouse: true, ..Default::default() });
        assert_eq!(app.pen_choice("lend:m", false), "mouse");
    }

    /// Le Steam Deck, le salon et KyberNow Link OS gardent une session ; le bureau en tient plusieurs.
    #[test]
    fn only_the_desktop_keeps_several_computers() {
        assert!(App::new(Store::default(), Layout::Desktop).multi_sessions());
        assert!(!App::new(Store::default(), Layout::Handheld).multi_sessions());
        assert!(!App::new(Store::default(), Layout::Tv).multi_sessions());
        let mut os = App::new(Store::default(), Layout::Desktop);
        os.os = Some(OsInfo::default());
        assert!(!os.multi_sessions(), "KyberNow Link OS en usage bureau : une session");
    }

    /// Les actions de session portent leur session : une action partie d'une session qui n'est plus
    /// l'active (ou qui n'existe plus) ne vise jamais la suivante.
    #[test]
    fn session_actions_name_their_session() {
        let mut app = desk();
        let (a, b) = (open(&mut app, "a"), open(&mut app, "b"));
        assert_eq!(app.activate(Target::BarQuit), vec![Action::Disconnect(b)]);
        app.activate_session(a);
        assert_eq!(app.activate(Target::BarQuit), vec![Action::Disconnect(a)]);
        // La souris de la barre : un menu ; le choix part tout de suite et reste pour l'ordinateur.
        assert!(app.activate(Target::BarMouse).is_empty());
        assert_eq!(app.session_by(a).unwrap().bar_menu, Some(BarMenu::Mouse));
        assert_eq!(app.activate(Target::BarMousePick(2)).first(), Some(&Action::SetMouse(a, "game".into())));
        assert_eq!(app.session_by(a).unwrap().bar_menu, None);
        assert!(app.activate(Target::BarClipboard).is_empty(), "la pastille n'a pas d'action");
        assert_eq!(app.activate(Target::BarFullscreen), vec![Action::ToggleFullscreen(Some(a))]);
        assert_eq!(app.activate(Target::BarPick(Profile::Max)), vec![Action::SetProfile(a, Profile::Max), Action::Save]);
        assert_eq!(app.activate(Target::Shortcut(0)).first(), Some(&Action::Shortcut(a, SHORTCUTS[0].keys.to_vec())));
        assert_eq!(app.activate(Target::Menu(MenuItem::Sound)), vec![Action::Mute(a, true)]);
        // Une session finie sur une erreur : « Retour » la ferme, la dernière ramène l'accueil.
        app.session_by_mut(b).unwrap().phase = Phase::Ended { error: Some("coupée".into()) };
        app.activate_session(b);
        assert!(app.session_back().is_empty());
        assert_eq!((app.active, app.screen), (Some(a), Screen::Session), "une autre session reste : pas d'accueil");
        app.session_mut().unwrap().phase = Phase::Ended { error: Some("coupée".into()) };
        assert!(app.session_back().is_empty());
        assert_eq!((app.active, app.screen, app.sessions.len()), (None, Screen::Home, 0));
    }

    // MARK: - KyberNow Share (docs/kybernow-share.md)

    /// « Rejoindre avec un code » : l'écran s'ouvre sur le prénom proposé (le nom de l'appareil, puis celui de la
    /// fois d'avant), les chiffres se tapent (six au plus, rien d'autre), « Rejoindre » ne part qu'avec six
    /// chiffres et un prénom, et retient le prénom ; le refus du cœur s'affiche sous les champs ; B abandonne la
    /// recherche.
    #[test]
    fn joining_a_share_by_code() {
        crate::i18n::force_english(false);
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.device_name = "fedora-bureau".into();
        app.go(Screen::Home);
        assert_eq!(app.activate(Target::JoinCard), vec![Action::TextInput]);
        assert_eq!((app.screen, app.join.name.as_str(), app.join.field, app.focus), (Screen::Join, "fedora-bureau", JoinField::Code, Target::JoinCode));
        // Les chiffres du code ; une lettre n'y entre pas, le prénom la prend.
        for c in "48a29 17x3".chars() {
            app.nav(Nav::Char(c));
        }
        assert_eq!(app.join.code, "482917");
        // « Rejoindre » sans prénom : le focus va au prénom, rien ne part.
        app.join.name.clear();
        assert!(app.activate(Target::JoinGo).is_empty());
        assert_eq!((app.join.field, app.focus, app.join.busy), (JoinField::Name, Target::JoinName, false));
        for c in "Léa".chars() {
            app.nav(Nav::Char(c));
        }
        assert_eq!(app.join.name, "Léa");
        app.nav(Nav::Erase);
        app.nav(Nav::Char('a'));
        // Entrée dans le prénom, avec tout donné : « Rejoindre ».
        let acts = app.nav(Nav::Ok);
        assert_eq!(acts, vec![Action::Save, Action::JoinShare { code: "482917".into(), name: "Léa".into(), quality: ShareQuality::Auto }]);
        assert!(app.join.busy && app.store.app.share_name == "Léa");
        assert!(app.activate(Target::JoinGo).is_empty(), "une recherche à la fois");
        // Le refus du cœur, pour cette recherche seulement.
        let attempt = app.join.attempt;
        app.join_failed(attempt + 1, "autre".into());
        assert!(app.join.busy && app.join.message.is_none());
        app.join_failed(attempt, "Aucun partage avec ce code. Demandez-en un nouveau, ou ouvrez le lien ou le QR code de la personne qui vous invite.".into());
        assert!(!app.join.busy && app.join.message.as_deref() == Some("Aucun partage avec ce code. Demandez-en un nouveau, ou ouvrez le lien ou le QR code de la personne qui vous invite."));
        // Taper efface le message ; B abandonne : l'accueil, et la recherche en vol n'ouvre plus rien.
        app.nav(Nav::Erase);
        app.join.busy = true;
        assert!(app.join_current(attempt));
        app.nav(Nav::Back);
        assert!(app.screen == Screen::Home && !app.join_current(attempt));
        // La fois suivante : le prénom retenu.
        app.activate(Target::JoinCard);
        assert_eq!(app.join.name, "Léa");
    }

    /// « Qualité de l'image » à « Rejoindre » : « Auto » est proposé, les cinq choix se prennent (clavier, pavé, souris),
    /// le choix est retenu avec le prénom (`kybernow.json`) et revient la fois suivante ; il part avec « Rejoindre » ;
    /// pendant la recherche, il ne change plus ; un nom inconnu du fichier se lit « Auto ».
    #[test]
    fn joining_a_share_with_a_picture_quality() {
        crate::i18n::force_english(false);
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.device_name = "fedora-bureau".into();
        app.go(Screen::Home);
        app.activate(Target::JoinCard);
        assert_eq!(app.join.quality, ShareQuality::Auto, "« Auto » proposé");
        assert_eq!(ShareQuality::ALL.map(ShareQuality::label), ["Auto", "Comme l'hôte", "4K · 60 Hz", "1080p · 60 Hz", "720p · 30 Hz"]);
        crate::i18n::force_english(true);
        assert_eq!(ShareQuality::ALL.map(ShareQuality::label), ["Auto", "Same as host", "4K · 60 Hz", "1080p · 60 Hz", "720p · 30 Hz"]);
        crate::i18n::force_english(false);
        assert_eq!(ShareQuality::ALL.map(ShareQuality::as_str), ["auto", "host", "2160p60", "1080p60", "720p30"], "les noms de l'échange avec Admin, dans l'ordre des choix");
        for q in ShareQuality::ALL {
            assert!(app.activate(Target::JoinQuality(q)).is_empty());
            assert_eq!(app.join.quality, q);
            assert_eq!(ShareQuality::parse(q.as_str()), q, "le nom retenu se relit");
        }
        assert_eq!((ShareQuality::parse(""), ShareQuality::parse("4k240")), (ShareQuality::Auto, ShareQuality::Auto));
        // Le choix part avec le code et le prénom, et il est retenu.
        app.activate(Target::JoinQuality(ShareQuality::P720_30));
        for c in "482917".chars() {
            app.nav(Nav::Char(c));
        }
        let acts = app.activate(Target::JoinGo);
        assert_eq!(acts, vec![Action::Save, Action::JoinShare { code: "482917".into(), name: "fedora-bureau".into(), quality: ShareQuality::P720_30 }]);
        assert_eq!(app.store.app.share_quality, "720p30");
        // Pendant la recherche, le choix ne bouge plus.
        app.activate(Target::JoinQuality(ShareQuality::Host));
        assert_eq!(app.join.quality, ShareQuality::P720_30);
        // La fois suivante : le choix retenu, et un fichier à la main avec un nom inconnu : « Auto ».
        app.nav(Nav::Back);
        app.activate(Target::JoinCard);
        assert_eq!(app.join.quality, ShareQuality::P720_30);
        app.nav(Nav::Back);
        app.store.app.share_quality = "4k240".into();
        app.activate(Target::JoinCard);
        assert_eq!(app.join.quality, ShareQuality::Auto);
    }

    /// « 4K · 60 Hz » à « Rejoindre » : placé entre « Comme l'hôte » et « 1080p · 60 Hz », il part avec le code
    /// (`2160p60` dans `kybernow.json`) et revient la fois suivante.
    #[test]
    fn joining_a_share_in_4k() {
        crate::i18n::force_english(false);
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.device_name = "fedora-bureau".into();
        app.go(Screen::Home);
        app.activate(Target::JoinCard);
        assert_eq!(ShareQuality::ALL.iter().position(|q| *q == ShareQuality::P2160_60), Some(2), "après « Comme l'hôte »");
        assert!(app.activate(Target::JoinQuality(ShareQuality::P2160_60)).is_empty());
        assert_eq!(app.join.quality, ShareQuality::P2160_60);
        for c in "482917".chars() {
            app.nav(Nav::Char(c));
        }
        let acts = app.activate(Target::JoinGo);
        assert_eq!(acts, vec![Action::Save, Action::JoinShare { code: "482917".into(), name: "fedora-bureau".into(), quality: ShareQuality::P2160_60 }]);
        assert_eq!(app.store.app.share_quality, "2160p60");
        app.nav(Nav::Back);
        app.activate(Target::JoinCard);
        assert_eq!(app.join.quality, ShareQuality::P2160_60, "retenu pour la fois suivante");
        assert_eq!(ShareQuality::parse("2160p60"), ShareQuality::P2160_60);
    }

    #[test]
    fn window_close_quits_the_app_or_disconnects_its_session() {
        assert_eq!(window_close_action(None), Action::Quit);
        assert_eq!(window_close_action(Some(7)), Action::Disconnect(7));
    }

    /// Les réglages de l'app et d'un ordinateur gardent un Retour et une croix cliquables, en fenêtre
    /// comme en plein écran ; les champs qui passent sous la barre ne prennent pas leurs clics.
    #[test]
    fn settings_back_and_close_stay_clickable() {
        for global in [true, false] {
            for fullscreen in [false, true] {
                let mut store = Store::default();
                if !global {
                    store.hosts.push(host());
                    store.selected = Some("a".into());
                }
                let mut app = App::new(store, Layout::Desktop);
                app.fullscreen = fullscreen;
                app.open_settings(global, Screen::Home);
                let mut cv = crate::ui::canvas::Canvas::new();
                cv.resize(960, 400, 1.0);
                app.hits = crate::ui::draw(&app, &mut cv);
                let back = app.hits.iter().find(|(t, _)| *t == Target::Back).map(|(_, r)| *r).expect("Retour visible");
                let (x, y) = back.center();
                assert!(app.pointer_click(x, y).is_empty(), "global={global}, fullscreen={fullscreen}");
                assert_eq!(app.screen, Screen::Home, "global={global}, fullscreen={fullscreen}");

                app.open_settings(global, Screen::Home);
                app.hits = crate::ui::draw(&app, &mut cv);
                let close = app.hits.iter().find(|(t, _)| *t == Target::WinClose).map(|(_, r)| *r).expect("Fermer visible");
                let (x, y) = close.center();
                assert_eq!(app.pointer_click(x, y), vec![Action::Quit], "global={global}, fullscreen={fullscreen}");
            }
        }
    }

    /// LINAPP-21 : les réglages du bureau défilent jusqu'à leur fin, pas plus ; au clavier, le focus ne sort pas
    /// de l'écran ; une ligne passée sous la barre de titre ne se clique pas.
    #[test]
    fn settings_scroll_is_bounded_and_follows_focus() {
        crate::i18n::force_english(false);
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.open_settings(true, Screen::Home);
        let mut cv = crate::ui::canvas::Canvas::new();
        cv.resize(960, 400, 1.0);
        app.hits = crate::ui::draw(&app, &mut cv);
        let max = app.settings_view.get().max;
        assert!(max > 0.0 && max < 10_000.0, "une rubrique plus haute que la fenêtre ({max})");
        for _ in 0..200 {
            app.wheel(-1.0);
        }
        assert_eq!(app.scroll, max, "la molette s'arrête à la fin");
        app.hits = crate::ui::draw(&app, &mut cv);
        let v = app.settings_view.get();
        // Une ligne sous la barre de titre : ni survol ni clic.
        if let Some((_, r)) = app.hits.iter().find(|(t, r)| matches!(t, Target::Setting(_)) && r.x >= v.left && r.y + r.h < v.top) {
            let (x, y) = (r.x + 4.0, r.y + 2.0);
            assert!(app.pointer_click(x, y).is_empty());
        }
        // Au clavier, de haut en bas : le focus reste dans la zone visible.
        app.scroll = 0.0;
        app.hits = crate::ui::draw(&app, &mut cv);
        app.focus = app.hits.iter().find(|(t, r)| matches!(t, Target::Setting(_)) && r.x >= v.left).map(|(t, _)| *t).unwrap();
        for _ in 0..30 {
            app.nav(Nav::Down);
            app.hits = crate::ui::draw(&app, &mut cv);
            let v = app.settings_view.get();
            if let Some((_, r)) = app.hits.iter().find(|(t, _)| *t == app.focus).filter(|(_, r)| r.x >= v.left) {
                assert!(r.y >= v.top - 0.5 && r.y + r.h <= v.bottom + 0.5, "{:?} visible ({} à {}, vue {} à {})", app.focus, r.y, r.y + r.h, v.top, v.bottom);
            }
        }
        assert!(app.scroll > 0.0, "la rubrique a défilé jusqu'au focus");
    }

    /// Au pavé, les flèches vont du prénom aux cinq choix de « Qualité de l'image », puis à « Rejoindre » : rien n'est
    /// atteint sans eux.
    #[test]
    fn picture_quality_is_reached_with_the_pad() {
        crate::i18n::force_english(false);
        for (layout, size) in [(Layout::Handheld, (1280, 800)), (Layout::Tv, (1920, 1080)), (Layout::Desktop, (1280, 800))] {
            let mut app = App::new(Store::default(), layout);
            app.go(Screen::Home);
            app.activate(Target::JoinCard);
            let mut cv = crate::ui::canvas::Canvas::new();
            cv.resize(size.0, size.1, 1.0);
            app.hits = crate::ui::draw(&app, &mut cv);
            let quality: Vec<Rect> = ShareQuality::ALL.iter().map(|q| app.hits.iter().find(|(t, _)| *t == Target::JoinQuality(*q)).expect("un choix").1).collect();
            assert!(quality.windows(2).all(|w| w[0].x + w[0].w <= w[1].x + 0.5 && (w[0].y - w[1].y).abs() < 0.5), "{layout:?} : cinq choix sur une ligne");
            let name = app.hits.iter().find(|(t, _)| *t == Target::JoinName).unwrap().1;
            let go = app.hits.iter().find(|(t, _)| *t == Target::JoinGo).unwrap().1;
            assert!(name.y + name.h <= quality[0].y && quality[0].y + quality[0].h <= go.y, "{layout:?} : sous le prénom, au-dessus de « Rejoindre »");
            app.focus = Target::JoinName;
            app.nav(Nav::Down);
            assert!(matches!(app.focus, Target::JoinQuality(_)), "{layout:?} : {:?}", app.focus);
            app.focus = Target::JoinQuality(ShareQuality::Auto);
            app.nav(Nav::Right);
            assert_eq!(app.focus, Target::JoinQuality(ShareQuality::Host), "{layout:?}");
            app.nav(Nav::Ok);
            assert_eq!(app.join.quality, ShareQuality::Host, "{layout:?} : Entrée choisit");
            app.nav(Nav::Right);
            assert_eq!(app.focus, Target::JoinQuality(ShareQuality::P2160_60), "{layout:?} : « 4K · 60 Hz » après « Comme l'hôte »");
            app.nav(Nav::Right);
            assert_eq!(app.focus, Target::JoinQuality(ShareQuality::P1080_60), "{layout:?}");
            app.nav(Nav::Left);
            app.nav(Nav::Ok);
            assert_eq!(app.join.quality, ShareQuality::P2160_60, "{layout:?}");
            app.nav(Nav::Down);
            assert_eq!(app.focus, Target::JoinGo, "{layout:?}");
        }
    }

    /// La qualité de l'image en session : la barre et la tuile montrent la qualité reçue (le choix tant que Kyber ne la
    /// donne pas) ; un choix part à la Station, est retenu, ferme le menu ; le même choix ne demande rien ; à la manette,
    /// la tuile ouvre les cinq choix et B revient au menu ; l'avis de la Station s'affiche en capsule.
    #[test]
    fn picture_quality_in_a_guest_session() {
        crate::i18n::force_english(false);
        let mut app = desk();
        let id = app.new_session_id();
        app.open_session(SessionUi::guest(id, "share:g1", "Atelier", ShareRole::Spectator));
        app.session_mut().unwrap().phase = Phase::Streaming;
        let shown = |app: &App| app.session().unwrap().guest.as_ref().unwrap().shown().to_string();
        assert_eq!(shown(&app), "Auto", "la qualité reçue n'est pas connue : le choix");
        app.share_image(id, Some("1080p · 60 Hz".into()), None);
        assert_eq!(shown(&app), "1080p · 60 Hz");
        assert!(app.session().unwrap().notice.is_none());
        // Le menu de la barre : s'ouvre et se ferme à la puce ; un choix part à la Station et se retient.
        assert!(app.activate(Target::BarQuality).is_empty());
        assert_eq!(app.session().unwrap().bar_menu, Some(BarMenu::Quality));
        let acts = app.activate(Target::QualityPick(ShareQuality::P720_30));
        assert_eq!(acts, vec![Action::ShareQuality(id, ShareQuality::P720_30), Action::Save]);
        assert_eq!((app.session().unwrap().bar_menu, app.store.app.share_quality.as_str()), (None, "720p30"));
        assert_eq!(app.session().unwrap().guest.as_ref().unwrap().quality, ShareQuality::P720_30);
        // La Station répond : la qualité reçue ; l'avis bref arrive avec.
        app.share_image(id, Some("720p · 30 Hz".into()), Some("Picture lightened to keep up.".into()));
        assert_eq!(shown(&app), "720p · 30 Hz");
        assert_eq!(app.session().unwrap().notice.as_ref().map(|n| n.0.as_str()), Some("Picture lightened to keep up."));
        // « 4K · 60 Hz » en cours de session : il part à la Station, est retenu, et la qualité reçue le dit.
        app.activate(Target::BarQuality);
        let acts = app.activate(Target::QualityPick(ShareQuality::P2160_60));
        assert_eq!(acts, vec![Action::ShareQuality(id, ShareQuality::P2160_60), Action::Save]);
        assert_eq!(app.store.app.share_quality, "2160p60");
        app.share_image(id, Some("4K · 60 Hz".into()), None);
        assert_eq!(shown(&app), "4K · 60 Hz");
        app.activate(Target::BarQuality);
        app.activate(Target::QualityPick(ShareQuality::P720_30));
        app.share_image(id, Some("720p · 30 Hz".into()), None);
        // Kyber ne sait plus la taille : plus de qualité reçue, le choix se montre.
        app.share_image(id, None, None);
        assert!(app.session().unwrap().guest.as_ref().unwrap().image.is_none());
        assert_eq!(shown(&app), "720p · 30 Hz");
        app.activate(Target::BarQuality);
        assert!(app.activate(Target::QualityPick(ShareQuality::P720_30)).is_empty(), "le même choix : rien à demander");
        assert!(app.session().unwrap().bar_menu.is_none());
        // Une session d'hôte n'a pas ce choix.
        open(&mut app, "a");
        assert_ne!(app.active, Some(id));
        assert!(app.activate(Target::QualityPick(ShareQuality::Host)).is_empty());
        app.activate_session(id);
        // À la manette : la tuile du menu ouvre les cinq choix sur l'image ; B revient au menu ; un choix revient à l'image.
        app.layout = Layout::Handheld;
        app.session_mut().unwrap().menu = true;
        assert_eq!(app.activate(Target::Menu(MenuItem::Quality)), vec![Action::ReleaseAll(id)]);
        let s = app.session().unwrap();
        assert!(s.share_panel && !s.menu);
        assert_eq!(app.focus, Target::QualityPick(ShareQuality::P720_30), "le focus sur le choix en place");
        assert!(app.session_back().is_empty());
        let s = app.session().unwrap();
        assert!(!s.share_panel && s.menu, "B revient au menu");
        assert_eq!(app.focus, Target::Menu(MenuItem::Quality));
        app.activate(Target::Menu(MenuItem::Quality));
        let acts = app.activate(Target::QualityPick(ShareQuality::Host));
        assert_eq!(acts, vec![Action::ShareQuality(id, ShareQuality::Host), Action::Save]);
        let s = app.session().unwrap();
        assert!(!s.share_panel && !s.menu, "le choix revient à l'image");
        // Un événement d'une session qui n'existe plus ne fait rien.
        app.share_image(id + 99, Some("1080p · 60 Hz".into()), Some("x".into()));
    }

    /// Le panneau de l'hôte dit la qualité d'un invité entre son app et la durée, seulement quand c'est une image à part.
    #[test]
    fn a_guest_line_tells_its_picture_quality() {
        crate::i18n::force_english(false);
        let g = ShareGuest { id: "g".into(), name: "Léa".into(), role: ShareRole::Spectator, app: "ios".into(), since: Some(1_000), quality: Some("720p · 30 Hz".into()), ..Default::default() };
        assert_eq!(g.meta(1_000 + 4 * 60), "iPhone ou iPad · 720p · 30 Hz · depuis 4 min");
        assert_eq!(ShareGuest { quality: None, ..g.clone() }.meta(1_000 + 4 * 60), "iPhone ou iPad · depuis 4 min", "l'image de l'hôte : rien");
        assert_eq!(ShareGuest { since: None, ..g.clone() }.meta(5), "iPhone ou iPad · 720p · 30 Hz");
        crate::i18n::force_english(true);
        assert_eq!(g.meta(1_000 + 4 * 60), "iPhone or iPad · 720p · 30 Hz · for 4 min");
        crate::i18n::force_english(false);
    }

    /// Au pavé (Deck, salon, Link OS) : les chiffres du code puis, le sixième tapé, le focus va à « Rejoindre » ; le
    /// pavé des lettres sert au prénom (majuscule d'une touche) ; le Select (⧉) ouvre l'écran depuis l'accueil.
    #[test]
    fn joining_a_share_on_a_pad() {
        crate::i18n::force_english(false);
        let mut app = App::new(Store::default(), Layout::Handheld);
        app.device_name = "Steam Deck".into();
        app.go(Screen::Home);
        assert_eq!(app.nav(Nav::Join), vec![Action::TextInput]);
        assert_eq!((app.screen, app.focus), (Screen::Join, Target::Key('1')));
        for c in "123456".chars() {
            app.activate(Target::Key(c));
        }
        assert_eq!((app.join.code.as_str(), app.focus), ("123456", Target::JoinGo));
        // Le prénom : le champ prend le pavé des lettres ; la majuscule ne vaut que pour la touche suivante.
        app.activate(Target::JoinName);
        assert_eq!(app.join.field, JoinField::Name);
        app.join.name.clear();
        app.activate(Target::KeyShift);
        app.activate(Target::Key('é'));
        app.activate(Target::Key('m'));
        assert_eq!(app.join.name, "Ém");
        let long = "x".repeat(40);
        for c in long.chars() {
            app.activate(Target::Key(c));
        }
        assert_eq!(app.join.name.chars().count(), NAME_MAX);
        app.activate(Target::KeyErase);
        assert_eq!(app.join.name.chars().count(), NAME_MAX - 1);
        // Hors de l'accueil, Select ne fait rien.
        assert!(app.nav(Nav::Join).is_empty());
    }

    /// Une Station qui ne partage pas : à la souris « Partager » est inactif (rien ne part, sa raison est l'infobulle) ; à
    /// la manette la tuile se choisit et ouvre le panneau réduit à la raison ; avant la première réponse d'Admin, le
    /// panneau attend cette réponse (jamais un bouton muet). Avec un partage possible, il ouvre le panneau et demande
    /// l'ouverture à Admin, une fois ; le panneau déjà ouvert se referme au second clic.
    #[test]
    fn share_button_of_the_host() {
        crate::i18n::force_english(false);
        let mut app = desk();
        let a = open(&mut app, "a");
        // Sans réponse d'Admin : le panneau s'ouvre et attend, Admin est sondé de nouveau.
        assert_eq!(app.activate(Target::BarShare), vec![Action::Poll]);
        let s = app.session().unwrap();
        assert!(s.share_wait && s.share_busy && s.bar_menu == Some(BarMenu::Share));
        // Ordinateur injoignable (rien de neuf) : la demande part quand même, son refus dira pourquoi.
        assert_eq!(app.share_known("a"), vec![Action::Share(a, ShareOp::Open)]);
        assert!(!app.session().unwrap().share_wait && app.session().unwrap().share_busy);
        app.share_reply(a, Err("Admin injoignable".into()));
        assert_eq!(app.session().unwrap().share_error.as_deref(), Some("Admin injoignable"));
        // Plus rien n'attend : une autre réponse n'ouvre rien.
        assert!(app.share_known("a").is_empty());
        // Le panneau refermé pendant l'attente n'ouvre rien non plus.
        assert!(app.activate(Target::BarShare).is_empty() && app.session().unwrap().bar_menu.is_none());
        assert_eq!(app.activate(Target::BarShare), vec![Action::Poll]);
        assert!(app.activate(Target::BarShare).is_empty());
        assert!(app.session().unwrap().share_wait && app.session().unwrap().bar_menu.is_none());
        assert!(app.share_known("a").is_empty() && !app.session().unwrap().share_busy);
        // La réponse dit que le partage est impossible : le panneau se réduit à la raison, rien ne part.
        app.live.get_mut("a").unwrap().share = Some(ShareAvail::Unsupported);
        let s = app.session_mut().unwrap();
        (s.share_wait, s.share_busy, s.bar_menu) = (true, true, Some(BarMenu::Share));
        assert!(app.share_known("a").is_empty());
        assert!(!app.session().unwrap().share_busy && app.session().unwrap().bar_menu == Some(BarMenu::Share));
        app.session_mut().unwrap().bar_menu = None;
        // À la souris, « Partager » impossible est inactif : ni panneau, ni capsule.
        assert!(app.activate(Target::BarShare).is_empty());
        let s = app.session().unwrap();
        assert!(s.bar_menu.is_none() && s.notice.is_none() && !s.share_busy);
        app.live.get_mut("a").unwrap().share = Some(ShareAvail::Disabled);
        assert!(app.activate(Target::BarShare).is_empty());
        assert!(app.session().unwrap().bar_menu.is_none() && app.session().unwrap().notice.is_none());
        // À la manette (la tuile du menu), il se choisit : le panneau s'ouvre, réduit à la raison ; B le referme.
        app.session_mut().unwrap().menu = true;
        assert_eq!(app.activate(Target::Menu(MenuItem::Share)), vec![Action::ReleaseAll(a)]);
        let s = app.session().unwrap();
        assert!(s.share_panel && !s.menu && !s.share_busy && s.share.is_none() && s.bar_menu.is_none());
        assert!(app.session_back().is_empty() && !app.session().unwrap().share_panel);
        assert!(!app.session().unwrap().menu, "B ferme le panneau, il ne rouvre pas le menu");
        // Disponible : le menu de la barre s'ouvre, Admin ouvre le partage.
        app.live.get_mut("a").unwrap().share = Some(ShareAvail::Available);
        assert_eq!(app.activate(Target::BarShare), vec![Action::Share(a, ShareOp::Open)]);
        let s = app.session().unwrap();
        assert!(s.share_busy && s.bar_menu == Some(BarMenu::Share));
        // Une demande à la fois.
        assert!(app.activate(Target::ShareNewCode).is_empty());
        let view = ShareView { code: "482917".into(), link: "kybernow://join?x".into(), web: "https://h:1/link/?join=482917".into(), relay: None, relay_since: None, guests: vec![ShareGuest { id: "g1".into(), name: "Léa".into(), role: ShareRole::Spectator, app: "ios".into(), since: Some(1), quality: None, ..Default::default() }], guests_speak: None };
        app.share_reply(a, Ok(Some(view.clone())));
        assert!(!app.session().unwrap().share_busy && app.session().unwrap().share.is_some());
        // Ses invités : deux droits indépendants, chacun donné ou repris sans toucher à l'autre, puis « Retirer ».
        let with = |role| ShareView { guests: vec![ShareGuest { role, ..view.guests[0].clone() }], ..view.clone() };
        let ask = |app: &mut App, t: Target, role: ShareRole| {
            assert_eq!(app.activate(t), vec![Action::Share(a, ShareOp::Role("g1".into(), role))], "{t:?}");
            app.share_reply(a, Ok(Some(with(role))));
        };
        // Une seule demande à la fois, jusqu'à la réponse d'Admin : le rôle voulu se calcule d'après celui qui est
        // montré, deux clics rapides sur les deux droits s'annuleraient sinon (Spectator → Kbm écraserait Player).
        assert_eq!(app.activate(Target::SharePads(0)), vec![Action::Share(a, ShareOp::Role("g1".into(), ShareRole::Player))]);
        assert!(app.activate(Target::ShareKbm(0)).is_empty() && app.activate(Target::SharePads(0)).is_empty() && app.activate(Target::ShareKick(0)).is_empty());
        app.share_reply(a, Ok(Some(with(ShareRole::Player)))); // les manettes données
        ask(&mut app, Target::ShareKbm(0), ShareRole::PlayerKbm); // puis le clavier et la souris, les manettes gardées
        ask(&mut app, Target::SharePads(0), ShareRole::Kbm); // les manettes reprises, le clavier et la souris gardés
        ask(&mut app, Target::SharePads(0), ShareRole::PlayerKbm); // rendues
        ask(&mut app, Target::ShareKbm(0), ShareRole::Player); // le clavier et la souris repris, les manettes gardées
        ask(&mut app, Target::SharePads(0), ShareRole::Spectator); // plus aucun droit
        ask(&mut app, Target::ShareKbm(0), ShareRole::Kbm); // le clavier et la souris seuls, sans passer par les manettes
        ask(&mut app, Target::ShareKbm(0), ShareRole::Spectator);
        app.share_reply(a, Ok(Some(view.clone())));
        assert_eq!(app.activate(Target::ShareKick(0)), vec![Action::Share(a, ShareOp::Kick("g1".into()))]);
        app.share_reply(a, Ok(Some(ShareView { guests: Vec::new(), ..view.clone() })));
        assert_eq!(app.activate(Target::ShareNewCode), vec![Action::Share(a, ShareOp::NewCode)]);
        app.share_reply(a, Ok(Some(ShareView { code: "111222".into(), ..view.clone() })));
        // « Copier le lien » : l'adresse du client web, jamais le lien des apps.
        assert_eq!(app.activate(Target::ShareCopy), vec![Action::CopyText("https://h:1/link/?join=482917".into())]);
        // Le lien du relais en préparation : rien à copier ; l'app garde le moment où elle a vu ce code en préparation
        // (les signes de vie suivants ne relancent pas l'attente), un nouveau code la relance.
        app.share_guests(a, Some(ShareView { code: "111222".into(), relay: Some(ShareRelay::Connecting), ..view.clone() }));
        let since = app.session().unwrap().share.as_ref().unwrap().relay_since;
        assert!(since.is_some() && app.activate(Target::ShareCopy).is_empty());
        app.share_guests(a, Some(ShareView { code: "111222".into(), relay: Some(ShareRelay::Connecting), ..view.clone() }));
        assert_eq!(app.session().unwrap().share.as_ref().unwrap().relay_since, since);
        app.share_reply(a, Ok(Some(ShareView { code: "333444".into(), relay: Some(ShareRelay::Connecting), ..view.clone() })));
        assert!(app.session().unwrap().share.as_ref().unwrap().relay_since.is_some());
        app.share_reply(a, Ok(Some(ShareView { code: "111222".into(), ..view.clone() })));
        // Le panneau se ferme et se rouvre sans redemander l'ouverture ; « Arrêter le partage » le ferme.
        assert!(app.activate(Target::BarShare).is_empty() && app.session().unwrap().bar_menu.is_none());
        assert!(app.activate(Target::BarShare).is_empty() && app.session().unwrap().bar_menu == Some(BarMenu::Share));
        assert_eq!(app.activate(Target::ShareStop), vec![Action::Share(a, ShareOp::Close)]);
        app.share_reply(a, Ok(None));
        assert!(app.session().unwrap().share.is_none() && app.session().unwrap().bar_menu.is_none());
        // Un refus d'Admin reste dans le panneau.
        assert!(!app.activate(Target::BarShare).is_empty());
        app.share_reply(a, Err("Aucun partage en cours.".into()));
        assert_eq!(app.session().unwrap().share_error.as_deref(), Some("Aucun partage en cours."));
    }

    /// À la manette, « Partager » est une tuile du menu : le panneau prend l'image, B le referme ; la liste des
    /// invités du signe de vie le met à jour ; un signe de vie parti avant l'ouverture ne la défait pas.
    #[test]
    fn share_panel_on_a_pad() {
        let mut app = App::new(Store::default(), Layout::Handheld);
        app.store.hosts.push(Host { id: "a".into(), name: "A".into(), ..host() });
        app.live.entry("a".into()).or_default().online = Online::Online;
        app.live.get_mut("a").unwrap().share = Some(ShareAvail::Available);
        let a = open(&mut app, "a");
        app.session_mut().unwrap().menu = true;
        let acts = app.activate(Target::Menu(MenuItem::Share));
        assert_eq!(acts, vec![Action::ReleaseAll(a), Action::Share(a, ShareOp::Open)]);
        let s = app.session().unwrap();
        assert!(s.share_panel && !s.menu && s.share_busy);
        app.share_guests(a, None);
        assert!(app.session().unwrap().share_panel, "le signe de vie d'avant l'ouverture");
        app.share_reply(a, Ok(Some(ShareView { code: "123456".into(), ..Default::default() })));
        assert_eq!(app.focus, Target::ShareNewCode);
        app.share_guests(a, Some(ShareView { code: "123456".into(), guests: vec![ShareGuest { id: "g".into(), name: "Tom".into(), role: ShareRole::Spectator, app: "web".into(), since: None, quality: None, ..Default::default() }], ..Default::default() }));
        assert_eq!(app.session().unwrap().share.as_ref().map(|v| v.guests.len()), Some(1));
        // B referme le panneau ; l'image reprend (pas le menu).
        assert!(app.session_back().is_empty());
        let s = app.session().unwrap();
        assert!(!s.share_panel && !s.menu);
        // Un signe de vie parti avant l'ouverture, arrivé juste après : il ne la défait pas (8 s).
        app.session_mut().unwrap().share_panel = true;
        app.share_guests(a, None);
        assert!(app.session().unwrap().share_panel && app.session().unwrap().share.is_some());
        // Le partage fermé par ailleurs (Admin), longtemps après son ouverture : le panneau se ferme.
        app.session_mut().unwrap().share_opened = Some(Instant::now() - Duration::from_secs(9));
        app.share_guests(a, None);
        assert!(!app.session().unwrap().share_panel && app.session().unwrap().share.is_none());
        // « Arrêter le partage » : un signe de vie parti avant ne le rouvre pas (3 s), un plus tardif oui.
        let view = ShareView { code: "123456".into(), ..Default::default() };
        app.share_reply(a, Ok(Some(view.clone())));
        app.share_reply(a, Ok(None));
        app.share_guests(a, Some(view.clone()));
        assert!(app.session().unwrap().share.is_none(), "la réponse d'avant l'arrêt ne rouvre rien");
        app.session_mut().unwrap().share_closed = Some(Instant::now() - Duration::from_secs(4));
        app.share_guests(a, Some(view));
        assert!(app.session().unwrap().share.is_some());
    }

    /// Une session d'invité : titrée « Invité sur … », jamais dans la liste des ordinateurs, elle compte pour la limite de
    /// quatre ; le clavier et la souris seulement avec ce rôle ; l'avis du rôle changé ; ni profil ni « Partager ».
    #[test]
    fn a_guest_session() {
        crate::i18n::force_english(false);
        let mut app = desk();
        let id = app.new_session_id();
        app.open_session(SessionUi::guest(id, "share:g1", "Atelier", ShareRole::Spectator));
        let s = app.session().unwrap();
        assert_eq!((s.name.as_str(), s.role(), s.keyboard_mouse()), ("Invité sur Atelier", Some(ShareRole::Spectator), false));
        assert!(app.store.hosts.iter().all(|h| h.id != s.host) && app.session_of_host("a").is_none());
        // Elle compte : trois autres ordinateurs la remplissent.
        for h in ["a", "b", "c"] {
            open(&mut app, h);
        }
        assert!(app.sessions_full());
        app.activate_session(id);
        // Pas de « Partager » ni de profil pour un invité.
        assert!(app.activate(Target::BarShare).is_empty() && app.session().unwrap().bar_menu.is_none());
        // Le rôle change : l'avis, et ce que le rôle n'ouvre plus se ferme.
        let notice = |app: &App| app.session().unwrap().notice.as_ref().map(|n| n.0.clone());
        app.share_role_changed(id, ShareRole::Player, Some(ShareRole::Spectator));
        assert_eq!(notice(&app).as_deref(), Some("Vous pouvez jouer à la manette."));
        assert!(!app.session().unwrap().keyboard_mouse());
        // Le clavier et la souris donnés par-dessus les manettes : un avis pour le droit donné seulement.
        app.share_role_changed(id, ShareRole::PlayerKbm, Some(ShareRole::Player));
        assert_eq!(notice(&app).as_deref(), Some("Vous avez le clavier et la souris."));
        assert!(app.session().unwrap().keyboard_mouse());
        app.session_mut().unwrap().keys = true;
        app.session_mut().unwrap().relative = true;
        app.session_mut().unwrap().pad_mouse = true;
        // Les manettes reprises : le clavier et la souris restent ouverts (touches, manette en souris).
        app.share_role_changed(id, ShareRole::Kbm, Some(ShareRole::PlayerKbm));
        let s = app.session().unwrap();
        assert_eq!(notice(&app).as_deref(), Some("Les manettes sont reprises."));
        assert!(s.keys && s.pad_mouse && s.keyboard_mouse());
        // Les manettes rendues, puis le clavier et la souris repris : ce qu'ils ouvraient se ferme.
        app.share_role_changed(id, ShareRole::PlayerKbm, Some(ShareRole::Kbm));
        assert_eq!(notice(&app).as_deref(), Some("Vous pouvez jouer à la manette."));
        app.share_role_changed(id, ShareRole::Player, Some(ShareRole::PlayerKbm));
        let s = app.session().unwrap();
        assert_eq!(notice(&app).as_deref(), Some("Le clavier et la souris sont repris."));
        assert!(!s.keys && !s.pad_mouse && !s.keyboard_mouse());
        // Plus aucun droit : « Vous regardez de nouveau. » à la place de l'avis de reprise.
        app.share_role_changed(id, ShareRole::Spectator, Some(ShareRole::Player));
        assert_eq!(notice(&app).as_deref(), Some("Vous regardez de nouveau."));
        // Les quatre rôles, de l'un à l'autre : un seul avis ; les deux droits changés d'un coup, le droit donné
        // avant le droit repris, les manettes avant le clavier et la souris ; plus aucun droit : « Vous regardez
        // de nouveau. » à la place de l'avis de reprise.
        use ShareRole::{Kbm, Player, PlayerKbm, Spectator};
        let said = |to: ShareRole, from: ShareRole| to.notice(Some(from));
        assert_eq!(said(Player, Spectator), Some("Vous pouvez jouer à la manette."));
        assert_eq!(said(Kbm, Spectator), Some("Vous avez le clavier et la souris."));
        assert_eq!(said(PlayerKbm, Spectator), Some("Vous pouvez jouer à la manette."), "deux droits donnés : les manettes d'abord");
        assert_eq!(said(PlayerKbm, Kbm), Some("Vous pouvez jouer à la manette."));
        assert_eq!(said(PlayerKbm, Player), Some("Vous avez le clavier et la souris."));
        assert_eq!(said(Kbm, Player), Some("Vous avez le clavier et la souris."), "un droit donné, un repris : le donné d'abord");
        assert_eq!(said(Player, Kbm), Some("Vous pouvez jouer à la manette."), "un droit donné, un repris : le donné d'abord");
        assert_eq!(said(Spectator, Player), Some("Vous regardez de nouveau."));
        assert_eq!(said(Spectator, Kbm), Some("Vous regardez de nouveau."));
        assert_eq!(said(Spectator, PlayerKbm), Some("Vous regardez de nouveau."), "deux droits repris : plus aucun, un seul avis");
        assert_eq!(said(Kbm, PlayerKbm), Some("Les manettes sont reprises."));
        assert_eq!(said(Player, PlayerKbm), Some("Le clavier et la souris sont repris."));
        // Le rôle de départ (avant la connexion) et un rôle inchangé n'ont pas d'avis.
        assert_eq!(Spectator.notice(None), None);
        for r in [Spectator, Player, Kbm, PlayerKbm] {
            assert_eq!(r.notice(Some(r)), None);
        }
        crate::i18n::force_english(true);
        assert_eq!(said(Player, Spectator), Some("You can play with a controller."));
        assert_eq!(said(Kbm, Spectator), Some("You have the keyboard and mouse."));
        assert_eq!(said(Spectator, Player), Some("You are watching again."));
        assert_eq!(said(Kbm, PlayerKbm), Some("The controllers were taken back."));
        assert_eq!(said(Player, PlayerKbm), Some("The keyboard and mouse were taken back."));
        crate::i18n::force_english(false);
        // Les deux droits, mots pour mots : « Joueur » dès qu'il y en a un.
        assert_eq!([Spectator, Player, Kbm, PlayerKbm].map(|r| (r.label(), r.pads(), r.kbm(), r.plays())), [("Spectateur", false, false, false), ("Joueur", true, false, true), ("Joueur", false, true, true), ("Joueur", true, true, true)]);
        for (pads, kbm) in [(false, false), (true, false), (false, true), (true, true)] {
            let r = ShareRole::of(pads, kbm);
            assert_eq!((r.pads(), r.kbm()), (pads, kbm));
            for on in [false, true] {
                assert_eq!((r.with_pads(on).pads(), r.with_pads(on).kbm()), (on, kbm), "{r:?} : les manettes, le clavier et la souris tels quels");
                assert_eq!((r.with_kbm(on).pads(), r.with_kbm(on).kbm()), (pads, on), "{r:?} : le clavier et la souris, les manettes telles quelles");
            }
        }
        // Quitter le partage : « Se déconnecter », pour sa session.
        assert_eq!(app.activate(Target::BarQuit), vec![Action::Disconnect(id)]);
    }

    /// Les mots du panneau : durée, app, pastille, code.
    #[test]
    fn share_words() {
        crate::i18n::force_english(false);
        assert_eq!(duration_label(0), "moins d'une minute");
        assert_eq!(duration_label(59), "moins d'une minute");
        assert_eq!(duration_label(60), "1 min");
        assert_eq!(duration_label(3 * 60 + 40), "3 min");
        assert_eq!(duration_label(59 * 60 + 59), "59 min");
        assert_eq!(duration_label(3600), "1 h 00");
        assert_eq!(duration_label(3600 + 12 * 60), "1 h 12");
        assert_eq!(duration_label(2 * 3600 + 5 * 60), "2 h 05");
        assert_eq!(app_label("ios"), "iPhone ou iPad");
        assert_eq!(app_label("webos"), "Téléviseur LG");
        assert_eq!(app_label("web"), "Navigateur");
        assert_eq!(app_label("tvos"), "Apple TV");
        assert_eq!(app_label("plan9"), "plan9");
        assert_eq!((guests_label(0), guests_label(1), guests_label(2)), ("0 invité".to_string(), "1 invité".to_string(), "2 invités".to_string()));
        // Le sous-titre de la tuile « Partager » : les invités, sinon le code, sinon « Code et QR code ».
        let view = |n: usize| ShareView { code: "482917".into(), guests: (0..n).map(|i| ShareGuest { id: format!("g{i}"), name: "Léa".into(), ..Default::default() }).collect(), ..Default::default() };
        assert_eq!(share_tile(None), ("Code et QR code".to_string(), false));
        assert_eq!(share_tile(Some(&view(0))), ("482 917".to_string(), true));
        assert_eq!(share_tile(Some(&view(1))), ("1 invité".to_string(), true));
        assert_eq!(share_tile(Some(&view(3))), ("3 invités".to_string(), true));
        let g = ShareGuest { id: "g".into(), name: "Léa".into(), role: ShareRole::PlayerKbm, app: "ios".into(), since: Some(1_000), quality: None, ..Default::default() };
        assert_eq!(g.line(), "Léa · Joueur, clavier et souris");
        assert_eq!(g.meta(1_000 + 4 * 60), "iPhone ou iPad · depuis 4 min");
        assert_eq!(g.meta(1_000 + 20), "iPhone ou iPad · depuis moins d'une minute");
        // Une horloge de l'appareil en retard sur celle de la Station : jamais de durée négative.
        assert_eq!(g.meta(1_000 - 90), "iPhone ou iPad · depuis moins d'une minute");
        // Rien de lisible : l'app seule.
        assert_eq!(ShareGuest { since: None, ..g.clone() }.meta(5), "iPhone ou iPad");
        assert_eq!(ShareGuest { since: Some(0), ..g }.meta(5), "iPhone ou iPad");
        crate::i18n::force_english(true);
        assert_eq!(
            (duration_label(20), duration_label(3 * 60), duration_label(3600 + 12 * 60), guests_label(1), guests_label(3), app_label("webos")),
            ("under a minute".to_string(), "3 min".to_string(), "1 h 12".to_string(), "1 guest".to_string(), "3 guests".to_string(), "LG TV".to_string())
        );
        assert_eq!(ShareGuest { id: "g".into(), name: "Léa".into(), role: ShareRole::Player, app: "web".into(), since: Some(100), quality: None, ..Default::default() }.meta(100 + 20), "Browser · for under a minute");
        assert_eq!(
            [ShareRole::Spectator, ShareRole::Player, ShareRole::Kbm, ShareRole::PlayerKbm].map(|r| r.long_label()),
            ["Spectator", "Player", "Keyboard and mouse", "Player, keyboard and mouse"]
        );
        // Actions sur un invité : deux droits indépendants, chacun donné ou repris, jamais « Faire jouer » ni « Faire regarder ».
        let labels = |r: ShareRole| ShareMove::ALL.map(|m| m.label(r));
        assert_eq!(labels(ShareRole::Spectator), ["Give controllers", "Give keyboard and mouse"]);
        assert_eq!(labels(ShareRole::Player), ["Take back controllers", "Give keyboard and mouse"]);
        assert_eq!(labels(ShareRole::Kbm), ["Give controllers", "Take back keyboard and mouse"]);
        assert_eq!(labels(ShareRole::PlayerKbm), ["Take back controllers", "Take back keyboard and mouse"]);
        crate::i18n::force_english(false);
        assert_eq!(labels(ShareRole::Spectator), ["Donner les manettes", "Donner le clavier et la souris"]);
        assert_eq!(labels(ShareRole::Player), ["Reprendre les manettes", "Donner le clavier et la souris"]);
        assert_eq!(labels(ShareRole::Kbm), ["Donner les manettes", "Reprendre le clavier et la souris"]);
        assert_eq!(labels(ShareRole::PlayerKbm), ["Reprendre les manettes", "Reprendre le clavier et la souris"]);
        // Les libellés d'un invité : « Léa · Spectateur », « · Joueur », « · Clavier et souris », « · Joueur, clavier et souris ».
        let lines = [ShareRole::Spectator, ShareRole::Player, ShareRole::Kbm, ShareRole::PlayerKbm].map(|role| ShareGuest { name: "Léa".into(), role, ..Default::default() }.line());
        assert_eq!(lines, ["Léa · Spectateur", "Léa · Joueur", "Léa · Clavier et souris", "Léa · Joueur, clavier et souris"]);
        crate::i18n::force_english(false);
    }

    // MARK: - Le relais (docs/relais.md, textes : docs/link-ui.md, « Hors de chez vous »)

    /// Rejoindre hors de chez soi : le code part, l'hôte n'a pas répondu (« En attente de l'accord de l'hôte… »,
    /// « Annuler »), puis l'invité entre ou la raison s'affiche ; « Annuler » et B retirent la demande ; une réponse
    /// d'une recherche abandonnée n'ouvre rien.
    #[test]
    fn joining_a_share_through_the_relay() {
        crate::i18n::force_english(false);
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.go(Screen::Home);
        app.activate(Target::JoinCard);
        app.join.code = "482917".into();
        app.join.name = "Léa".into();
        let acts = app.activate(Target::JoinGo);
        assert_eq!(acts.last(), Some(&Action::JoinShare { code: "482917".into(), name: "Léa".into(), quality: ShareQuality::Auto }));
        let attempt = app.join.attempt;
        // Le relais a transmis la demande : l'attente, avec « Annuler » (le focus y va, « Rejoindre » est inactif).
        app.join_pending(attempt + 1);
        assert!(!app.join.waiting, "la demande d'une autre recherche n'attend rien ici");
        app.join_pending(attempt);
        assert!(app.join.busy && app.join.waiting);
        assert_eq!(app.focus, Target::JoinCancel);
        assert!(app.activate(Target::JoinGo).is_empty(), "une demande à la fois");
        // « Annuler » : la demande est retirée, l'écran est prêt pour un autre essai, la réponse tardive n'ouvre rien.
        assert_eq!(app.activate(Target::JoinCancel), vec![Action::JoinCancel]);
        assert!(!app.join.busy && !app.join.waiting && app.join.message.is_none());
        assert!(!app.join_current(attempt), "la demande retirée n'ouvre plus rien");
        assert_eq!(app.screen, Screen::Join);
        assert!(app.activate(Target::JoinCancel).is_empty(), "rien à annuler");
        // L'hôte refuse (ou ne répond pas) : le texte s'affiche sous les champs, l'attente s'arrête.
        app.activate(Target::JoinGo);
        let attempt = app.join.attempt;
        app.join_pending(attempt);
        app.join_failed(attempt, "L'hôte a refusé.".into());
        assert!(!app.join.busy && !app.join.waiting);
        assert_eq!(app.join.message.as_deref(), Some("L'hôte a refusé."));
        // B pendant l'attente : l'accueil, et la demande est retirée.
        app.activate(Target::JoinGo);
        let attempt = app.join.attempt;
        app.join_pending(attempt);
        assert_eq!(app.nav(Nav::Back), vec![Action::JoinCancel]);
        assert!(app.screen == Screen::Home && !app.join.waiting && !app.join_current(attempt));
        // B pendant une simple recherche : rien à retirer.
        app.activate(Target::JoinCard);
        app.join.code = "482917".into();
        app.join.name = "Léa".into();
        app.activate(Target::JoinGo);
        assert!(app.nav(Nav::Back).is_empty());
    }

    /// Les textes du relais, en français et en anglais : l'attente, le chemin, la pastille des demandes, la ligne d'un
    /// invité et d'une demande, l'aide du panneau selon le relais.
    #[test]
    fn the_words_of_the_relay() {
        for (en, away, relay, tcp, path, one, two, wants, from, help_lan, help_relay, down) in [
            (
                false,
                "Hors de chez vous",
                "Par le relais",
                "Par le relais (TCP)",
                "Direct",
                "1 demande",
                "2 demandes",
                "Tom demande à rejoindre",
                "Android · hors de chez vous",
                "Sur le même réseau : « Rejoindre avec un code » dans KyberNow Link, ou ce lien dans un navigateur.",
                "Sur le même réseau ou ailleurs : « Rejoindre avec un code » dans KyberNow Link, ou ce lien dans un navigateur. Hors de chez vous, vous acceptez chaque invité.",
                "Pas encore joignable hors de chez vous.",
            ),
            (
                true,
                "Away from home",
                "Via the relay",
                "Via the relay (TCP)",
                "Direct",
                "1 request",
                "2 requests",
                "Tom wants to join",
                "Android · away from home",
                "On the same network: “Join with a code” in KyberNow Link, or this link in a browser.",
                "On the same network or elsewhere: “Join with a code” in KyberNow Link, or this link in a browser. Away from home, you accept each guest.",
                "Not reachable away from home yet.",
            ),
        ] {
            crate::i18n::force_english(en);
            assert_eq!((PathKind::Relay.label(), PathKind::RelayTcp.label(), PathKind::Direct.label()), (relay, tcp, path));
            assert_eq!((requests_label(1), requests_label(2)), (one.to_string(), two.to_string()));
            let tom = ShareGuest { id: "g".into(), name: "Tom".into(), app: "android".into(), pending: true, via_relay: true, ..Default::default() };
            assert_eq!((tom.request_line().as_str(), tom.request_meta().as_str()), (wants, from));
            // L'avis bref de la demande qui arrive : la même phrase, avec son point.
            assert_eq!(tom.request_notice(), format!("{wants}."));
            let view = |relay| ShareView { code: "482917".into(), relay, ..Default::default() };
            assert_eq!(view(None).help(), help_lan);
            assert_eq!(view(Some(ShareRelay::Unreachable)).help(), help_lan);
            assert_eq!(view(Some(ShareRelay::Joined)).help(), help_relay);
            assert_eq!((view(None).relay_down_text(), view(Some(ShareRelay::Joined)).relay_down_text(), view(Some(ShareRelay::Unreachable)).relay_down_text()), (None, None, Some(down)));
            // Le lien du relais en préparation : l'aide du même réseau et la ligne d'attente, puis, l'attente passée,
            // comme un relais injoignable.
            let wait = if en { "Getting the away-from-home link ready…" } else { "Préparation du lien hors de chez vous…" };
            let soon = ShareView { relay_since: Some(Instant::now()), ..view(Some(ShareRelay::Connecting)) };
            assert_eq!((soon.help(), soon.relay_wait_text(), soon.relay_down_text(), soon.relay_preparing()), (help_lan, Some(wait), None, true));
            let late = ShareView { relay_since: Instant::now().checked_sub(RELAY_LINK_WAIT + Duration::from_secs(1)), ..soon.clone() };
            assert_eq!((late.help(), late.relay_wait_text(), late.relay_down_text(), late.relay_preparing(), late.relay_wait_redraw()), (help_lan, None, Some(down), false, false));
            let _ = away;
        }
        // « hors de chez vous » après l'app d'un invité venu par le relais, avec sa durée.
        crate::i18n::force_english(false);
        let g = ShareGuest { id: "g".into(), name: "Léa".into(), app: "ios".into(), since: Some(1_000), via_relay: true, ..Default::default() };
        assert_eq!(g.meta(1_000 + 3 * 60), "iPhone ou iPad · hors de chez vous · depuis 3 min");
        assert_eq!(ShareGuest { via_relay: false, ..g }.meta(1_000 + 3 * 60), "iPhone ou iPad · depuis 3 min");
        crate::i18n::force_english(false);
    }

    /// L'accueil : un ordinateur absent du réseau mais connecté au relais se dit « Hors de chez vous » ; il se joint
    /// comme un ordinateur en ligne (« Se connecter »), pas comme un ordinateur hors ligne (réveil, « Réessayer »).
    #[test]
    fn a_computer_away_from_home_can_be_connected() {
        let mut app = desk();
        app.live.get_mut("a").unwrap().online = Online::Away;
        app.store.selected = Some("a".into());
        let acts = app.activate(Target::Connect);
        assert_eq!(acts, vec![Action::Connect { host: "a".into(), profile: Profile::Jeu }]);
        // Dans le menu « Ordinateurs » de la barre : « Se connecter », pas « Réveiller ».
        let b = open(&mut app, "b");
        app.live.get_mut("a").unwrap().online = Online::Away;
        let i = app.store.hosts.iter().position(|h| h.id == "a").unwrap();
        app.session_mut().unwrap().bar_menu = Some(BarMenu::Computers);
        assert_eq!(app.activate(Target::BarComputer(i)), vec![Action::Connect { host: "a".into(), profile: Profile::Jeu }]);
        let _ = b;
    }

    /// Une session par le relais : « Direct » tant que le cœur n'a rien dit, puis son chemin (puce « Par le relais »,
    /// ligne « Chemin », « Par le relais (TCP) » au repli).
    #[test]
    fn the_path_of_a_session() {
        let mut app = desk();
        let a = open(&mut app, "a");
        let s = app.session().unwrap();
        assert_eq!((s.path(), s.via_relay()), (PathKind::Direct, false));
        let route = RouteUi { kind: PathKind::Relay, rtt_client: Some(18.0), rtt_station: Some(2.5) };
        app.session_by_mut(a).unwrap().route = Some(route);
        let s = app.session().unwrap();
        assert_eq!((s.path().label(), s.via_relay(), s.route.and_then(|r| r.total_ms())), ("Par le relais", true, Some(20.5)));
        app.session_by_mut(a).unwrap().route = Some(RouteUi { kind: PathKind::RelayTcp, ..route });
        assert_eq!(app.session().unwrap().path().label(), "Par le relais (TCP)");
        app.session_by_mut(a).unwrap().route = Some(RouteUi::default());
        assert!(!app.session().unwrap().via_relay());
        assert_eq!((PathKind::Direct.as_str(), PathKind::Relay.as_str(), PathKind::RelayTcp.as_str()), ("direct", "relay", "relay_tcp"));
    }

    /// Le panneau de l'hôte : les demandes venues par le relais sont à part des invités (elles ne comptent pas dans
    /// « 2 invités » ni dans la limite de quatre) ; « Accepter » et « Refuser » visent la demande, pas un invité ; une
    /// demande qui arrive pendant la session se signale d'un avis bref (sauf panneau ouvert).
    #[test]
    fn requests_through_the_relay() {
        crate::i18n::force_english(false);
        let mut app = desk();
        let a = open(&mut app, "a");
        let guest = |id: &str, name: &str, pending: bool| ShareGuest { id: id.into(), name: name.into(), app: "ios".into(), pending, via_relay: pending, ..Default::default() };
        let view = |guests: Vec<ShareGuest>| ShareView { code: "482917".into(), link: "kybernow://join?x".into(), web: "https://h:1/j/482917".into(), relay: Some(ShareRelay::Joined), relay_since: None, guests, guests_speak: None };
        app.share_reply(a, Ok(Some(view(Vec::new()))));
        // Une demande arrive avec le signe de vie : l'avis bref, pas de panneau ouvert.
        app.share_guests(a, Some(view(vec![guest("g1", "Léa", false), guest("g2", "Tom", true)])));
        let s = app.session().unwrap();
        assert_eq!(s.notice.as_ref().map(|(t, _)| t.as_str()), Some("Tom demande à rejoindre."));
        let v = s.share.as_ref().unwrap();
        assert_eq!((v.requests().len(), v.accepted().len()), (1, 1));
        assert_eq!(share_tile(s.share.as_ref()), ("1 demande · 1 invité".to_string(), true), "une demande n'est pas un invité");
        assert_eq!(share_tile(Some(&view(vec![guest("g2", "Tom", true)]))), ("1 demande".to_string(), true));
        assert_eq!(share_tile(Some(&view(vec![guest("g1", "Léa", false)]))), ("1 invité".to_string(), true));
        // Les demandes d'abord : « 1 demande · 2 invités » (menus à tuiles : salon, Deck).
        let mixed = view(vec![guest("g1", "Léa", false), guest("g3", "Eva", false), guest("g2", "Tom", true)]);
        assert_eq!(share_tile(Some(&mixed)), ("1 demande · 2 invités".to_string(), true));
        crate::i18n::force_english(true);
        assert_eq!(share_tile(Some(&mixed)), ("1 request · 2 guests".to_string(), true));
        crate::i18n::force_english(false);
        // Le même signe de vie un peu plus tard : pas de second avis pour la même demande.
        app.session_mut().unwrap().notice = None;
        app.share_guests(a, Some(view(vec![guest("g1", "Léa", false), guest("g2", "Tom", true)])));
        assert!(app.session().unwrap().notice.is_none());
        // Le panneau montré : la demande y est, pas d'avis par-dessus ; le focus commence sur « Accepter ».
        app.session_mut().unwrap().bar_menu = Some(BarMenu::Share);
        app.share_guests(a, Some(view(vec![guest("g1", "Léa", false), guest("g2", "Tom", true), guest("g3", "Eva", true)])));
        assert!(app.session().unwrap().notice.is_none(), "le panneau la montre");
        app.session_mut().unwrap().bar_menu = None;
        assert!(app.activate(Target::BarShare).is_empty());
        assert_eq!(app.focus, Target::ShareAccept(1), "la première demande");
        // « Accepter » et « Refuser » : une demande à Admin, une à la fois ; l'indice vise la liste complète.
        assert_eq!(app.activate(Target::ShareAccept(1)), vec![Action::Share(a, ShareOp::Accept("g2".into()))]);
        assert!(app.activate(Target::ShareRefuse(2)).is_empty(), "une demande à la fois");
        app.share_reply(a, Ok(Some(view(vec![guest("g1", "Léa", false), guest("g2", "Tom", false), guest("g3", "Eva", true)]))));
        assert_eq!(app.activate(Target::ShareRefuse(2)), vec![Action::Share(a, ShareOp::Refuse("g3".into()))]);
        // Un invité déjà accepté n'est pas une demande : rien ne part.
        app.share_reply(a, Ok(Some(view(vec![guest("g1", "Léa", false), guest("g2", "Tom", false)]))));
        assert!(app.activate(Target::ShareAccept(1)).is_empty() && app.activate(Target::ShareRefuse(0)).is_empty());
        // La barre dit les demandes à côté des invités, seulement quand il y en a.
        let pills = |guests: Vec<ShareGuest>| {
            let v = view(guests);
            (v.guests_pill(), v.requests_pill())
        };
        assert_eq!(pills(vec![guest("g1", "Léa", false), guest("g2", "Tom", true), guest("g3", "Eva", true)]), (Some("1 invité".to_string()), Some("2 demandes".to_string())));
        assert_eq!(pills(vec![guest("g1", "Léa", false)]), (Some("1 invité".to_string()), None));
        assert_eq!(pills(vec![guest("g2", "Tom", true)]), (None, Some("1 demande".to_string())));
        assert_eq!(pills(Vec::new()), (None, None));
    }

    // MARK: - Prêt de l'ordinateur

    fn lent_by_matthieu(remember: bool) -> crate::model::Borrowed {
        crate::model::Borrowed { id: "lend:m".into(), host: "Matthieu".into(), computer: "PC-SALON".into(), address: "192.168.1.42".into(), port: 24811, fingerprint: Some("sha256:aa".into()), login: "lea".into(), password: if remember { "secret".into() } else { String::new() }, remember, ..Default::default() }
    }

    /// Les textes du prêt (docs/link-ui.md, « Prêt de l'ordinateur »), en français et en anglais.
    #[test]
    fn lend_words() {
        crate::i18n::force_english(false);
        assert_eq!(crate::model::borrowed_title("Matthieu"), "Ordinateur de Matthieu");
        assert_eq!(crate::model::borrowed_title("Hugo"), "Ordinateur d'Hugo");
        assert_eq!(time_left_label(80 * 60), "Encore 1 h 20");
        assert_eq!(time_left_label(65 * 60 - 30), "Encore 1 h 05");
        assert_eq!(time_left_label(2 * 3600), "Encore 2 h");
        assert_eq!(time_left_label(42 * 60), "Encore 42 min");
        assert_eq!(time_left_label(20), "Encore moins d'une minute");
        assert_eq!(waiting_for("Matthieu"), "En attente de Matthieu…");
        assert_eq!(ask_host("Matthieu"), "Demander à Matthieu");
        assert_eq!(lend_duration_label(Some(7200)), "2 heures");
        assert_eq!(lend_duration_label(Some(3600)), "1 heure");
        assert_eq!(lend_duration_label(None), "Jusqu'à ce que je reprenne");
        let b = BorrowSessionUi::new("Matthieu", "PC-SALON", None, BorrowSource::Code { attempt: 1 });
        assert_eq!((b.lent_by(), b.time_left(0)), ("Prêté par Matthieu".to_string(), "Jusqu'à ce que Matthieu reprenne".to_string()));
        let r = LendRequestUi { id: "r".into(), name: "Léa".into(), app: "android".into(), via_relay: true, ..Default::default() };
        assert_eq!((r.line(), r.meta()), ("Léa veut emprunter l'ordinateur.".to_string(), "Android · hors de chez vous".to_string()));
        let v = LendHostView { state: LendHostState::Lent, borrower: Some(("Léa".into(), None)), notice: Some((LendNoticeKind::TakenBack, 1102)), ..Default::default() };
        assert_eq!(v.lent_line().as_deref(), Some("Prêté à Léa"));
        assert_eq!(v.taking_back(1000).as_deref(), Some("Reprise dans 1:42"));
        crate::i18n::force_english(true);
        assert_eq!(crate::model::borrowed_title("Matthieu"), "Matthieu's computer");
        assert_eq!(time_left_label(80 * 60), "1 h 20 left");
        assert_eq!(time_left_label(59 * 60 + 30), "1 h left");
        assert_eq!(time_left_label(20), "Less than a minute left");
        assert_eq!(LendState::Lent.label(), "Lent to someone else");
        crate::i18n::force_english(false);
    }

    /// « Rejoindre avec un code » tombe sur un code de prêt : « Préparation de l'ordinateur… », puis « En attente de
    /// {hôte}… » avec « Annuler » (qui retire la demande d'emprunt, pas celle d'un partage), puis le refus du cœur.
    #[test]
    fn a_lend_code_from_join() {
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.join = JoinState { code: "731402".into(), name: "Léa".into(), ..JoinState::new() };
        app.go(Screen::Join);
        let acts = app.activate(Target::JoinGo);
        assert!(acts.iter().any(|a| matches!(a, Action::JoinShare { .. })));
        let attempt = app.join.attempt;
        assert!(app.join_lending(attempt));
        let source = BorrowSource::Code { attempt };
        assert!(app.borrow_current(&source));
        app.borrow_pending(&source, "Matthieu");
        assert_eq!((app.join.waiting, app.join.wait_host.as_deref(), app.focus), (true, Some("Matthieu"), Target::JoinCancel));
        assert_eq!(app.activate(Target::JoinCancel), vec![Action::BorrowCancel]);
        assert!(!app.borrow_current(&source), "une demande annulée n'ouvre plus rien");
        // Un autre essai, refusé.
        app.activate(Target::JoinGo);
        let attempt = app.join.attempt;
        app.join_lending(attempt);
        app.borrow_failed(&BorrowSource::Code { attempt }, "Matthieu a refusé.".into());
        assert_eq!((app.join.busy, app.join.lending, app.join.message.as_deref()), (false, false, Some("Matthieu a refusé.")));
    }

    /// Invitations (docs/invitations.md) : « Rejoindre avec un code » tombe sur un code d'invitation. « Ajouter
    /// {ordinateur} » demande le mot de passe ; « Ajouter l'ordinateur » est inactif tant que le champ est vide ; le
    /// refus va sous le champ ; « Annuler » ramène à « Rejoindre un partage » et une réponse tardive ne change plus
    /// l'écran ; la réussite garde l'ordinateur, le choisit sur l'accueil et le dit.
    #[test]
    fn an_invite_code_from_join() {
        crate::i18n::force_english(false);
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.join = JoinState { code: "123456".into(), name: "Léa".into(), ..JoinState::new() };
        app.go(Screen::Join);
        app.activate(Target::JoinGo);
        let attempt = app.join.attempt;
        assert!(!app.join_invited(attempt + 1, "PC du salon"), "une autre recherche n'ouvre rien");
        assert!(app.join_invited(attempt, "PC du salon"));
        assert_eq!((app.screen, app.add.step.clone(), app.focus, app.join.busy), (Screen::Add, AddStep::Invitation, Target::InvitationPassword, false));
        assert_eq!((app.invitation.title(), app.invitation.adding()), ("Ajouter PC du salon".to_string(), "Ajout de PC du salon…".to_string()));
        assert!(app.activate(Target::InvitationGo).is_empty(), "inactif tant que le champ est vide");
        for c in "k7mq-p2xa".chars() {
            app.nav(Nav::Char(c));
        }
        app.nav(Nav::Erase);
        assert_eq!(app.invitation.password, "k7mq-p2x");
        assert!(!app.invitation.reveal, "masqué d'abord");
        app.activate(Target::InvitationReveal);
        assert!(app.invitation.reveal);
        app.focus = Target::InvitationPassword;
        let acts = app.nav(Nav::Ok);
        let first = app.invitation.attempt;
        assert_eq!(acts, vec![Action::InviteLook { attempt: first, hosts: Vec::new() }], "l'empreinte d'abord");
        assert!(app.invitation_looked(first, InviteSeen::Compare("sha256:aa".into())).is_empty());
        assert!(matches!(&app.add.step, AddStep::InviteVerify { .. }) && app.focus == Target::VerifyOk);
        let acts = app.activate(Target::VerifyOk);
        let first = app.invitation.attempt;
        assert_eq!(acts, vec![Action::RedeemInvite { attempt: first, compared: "sha256:aa".into(), password: "k7mq-p2x".into() }]);
        assert!(app.activate(Target::InvitationGo).is_empty(), "un seul appel à la fois");
        app.invitation_failed(first, "Mot de passe refusé.".into());
        assert_eq!((app.invitation.busy, app.invitation.message.as_deref()), (false, Some("Mot de passe refusé.")));
        app.nav(Nav::Char('3'));
        assert_eq!(app.invitation.message, None, "taper efface le refus");
        // « Annuler » pendant l'appel : retour à « Rejoindre un partage », la réponse n'y change rien.
        app.activate(Target::InvitationGo);
        let second = app.invitation.attempt;
        app.activate(Target::InvitationCancel);
        assert_eq!((app.screen, app.join.code.as_str()), (Screen::Join, "123456"));
        app.invitation_failed(second, "Mot de passe refusé.".into());
        assert_eq!(app.invitation.message, None);
        // Un autre essai, réussi : l'ordinateur est gardé, choisi, et l'avis le dit.
        app.activate(Target::JoinGo);
        let attempt = app.join.attempt;
        assert!(app.join_invited(attempt, ""));
        assert_eq!(app.invitation.title(), "Ajouter l'ordinateur");
        for c in "k7mqp2xa9fz3".chars() {
            app.activate(Target::Key(c));
        }
        // Une autre empreinte que celle attendue : rien ne part, le mot de passe s'oublie.
        let typed = app.invitation.clone();
        app.activate(Target::InvitationGo);
        assert!(app.invitation_looked(app.invitation.attempt, InviteSeen::Wrong).is_empty());
        assert!(app.add.differs && app.invitation.password.is_empty() && app.activate(Target::VerifyOk).is_empty());
        (app.invitation, app.add.step, app.add.differs) = (typed, AddStep::Invitation, false);
        app.activate(Target::InvitationGo);
        // Déjà connue de cet appareil : rien à comparer.
        let acts = app.invitation_looked(app.invitation.attempt, InviteSeen::Known("sha256:aa".into()));
        assert!(matches!(&acts[..], [Action::RedeemInvite { compared, .. }] if compared == "sha256:aa"));
        let third = app.invitation.attempt;
        let invited = Host { id: "n".into(), name: "PC du salon".into(), address: "192.168.1.20".into(), port: 47990, fingerprint: Some("sha256:aa".into()), user: "Deck-ab12".into(), password: "s".into(), relay: Some(crate::model::HostRelay { server: "share.kybernow.app".into(), id: "abcd".into(), remote_access: true }), ..host() };
        assert_eq!(app.invitation_added(third, invited), vec![Action::Save, Action::Poll]);
        assert_eq!((app.screen, app.store.selected.as_deref(), app.store.hosts.len()), (Screen::Home, Some("n"), 1));
        assert_eq!(app.toast.as_ref().map(|t| t.0.as_str()), Some("PC du salon est ajouté."));
        assert!(app.join.code.is_empty() && app.join.name == "Léa");
        crate::i18n::force_english(true);
        assert_eq!(invitation_added_notice("PC"), "PC has been added.");
        assert_eq!(InvitationForm { computer: "PC".into(), ..InvitationForm::default() }.title(), "Add PC");
        crate::i18n::force_english(false);
    }

    /// Le même ordinateur ajouté de nouveau par une invitation (même empreinte d'Admin, même ailleurs) prend le nouvel
    /// accès, sans doublon ; ses réglages restent.
    #[test]
    fn an_invited_computer_is_not_added_twice() {
        let mut store = Store::default();
        let mut old = Host { fingerprint: Some("sha256:aa".into()), ..host() };
        old.settings.hdr = false;
        store.hosts.push(old);
        let again = Host { id: "n".into(), address: "192.168.1.20".into(), port: 47990, fingerprint: Some("sha256:aa".into()), user: "Deck-ab12".into(), ..host() };
        assert_eq!(store.put_known(again), "a");
        assert_eq!(store.hosts.len(), 1);
        assert_eq!((store.hosts[0].address.as_str(), store.hosts[0].user.as_str(), store.hosts[0].settings.hdr), ("192.168.1.20", "Deck-ab12", false));
        let other = Host { id: "o".into(), address: "10.0.0.9".into(), fingerprint: Some("sha256:bb".into()), ..host() };
        assert_eq!(store.put_known(other), "o");
        assert_eq!(store.hosts.len(), 2);
    }

    /// La carte d'un ordinateur emprunté : « Emprunter » part avec le mot de passe retenu ; sans lui, le formulaire du
    /// compte d'ami le redemande ; un ordinateur prêté à quelqu'un d'autre ne s'emprunte pas.
    #[test]
    fn borrowing_a_friend_computer() {
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.store.borrowed.push(lent_by_matthieu(true));
        assert_eq!(app.activate(Target::Borrowed(0)), vec![Action::Save]);
        assert!(app.selected().is_none(), "un ordinateur emprunté n'est pas un ordinateur appairé");
        app.go(Screen::Home);
        assert_eq!(app.focus, Target::Borrow);
        app.lend_live.insert("lend:m".into(), LendLive { state: Some(LendState::Lent), slot: None });
        assert!(app.activate(Target::Borrow).is_empty());
        app.lend_live.insert("lend:m".into(), LendLive { state: Some(LendState::Busy), slot: None });
        assert_eq!(app.activate(Target::Borrow), vec![Action::Borrow { id: "lend:m".into(), password: "secret".into() }]);
        let source = app.borrow_source();
        app.borrow_pending(&source, "Matthieu");
        assert_eq!((app.borrow.waiting, app.focus), (true, Target::BorrowCancel));
        assert_eq!(app.activate(Target::BorrowCancel), vec![Action::BorrowCancel]);
        // Sans mot de passe retenu : il est redemandé, puis « Emprunter » part.
        app.store.borrowed[0] = lent_by_matthieu(false);
        app.activate(Target::Borrow);
        assert_eq!((app.screen, app.add.step.clone(), app.friend.editing.as_deref()), (Screen::Add, AddStep::Friend, Some("lend:m")));
        for c in "secret".chars() {
            app.nav(Nav::Char(c));
        }
        let acts = app.activate(Target::FriendGo);
        assert!(matches!(&acts[..], [Action::FriendAdd { login, password, remember: false, editing: Some(_), .. }] if login == "lea" && password == "secret"));
        let acts = app.friend_added(lent_by_matthieu(false), LendLive { state: Some(LendState::Free), slot: None }, "secret".into());
        assert!(acts.contains(&Action::Borrow { id: "lend:m".into(), password: "secret".into() }));
        assert!(app.store.borrowed[0].password.is_empty(), "un mot de passe non retenu n'est pas écrit");
    }

    /// Une session d'emprunt : « Rendre l'ordinateur » demande sa confirmation, puis rend ; la fin sans le prêt laisse
    /// « Revenir », qui refait le même emprunt.
    #[test]
    fn giving_back_and_coming_back() {
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.store.borrowed.push(lent_by_matthieu(true));
        let id = app.new_session_id();
        let mut s = SessionUi::borrower(id, "lend:m", BorrowSessionUi::new("Matthieu", "PC-SALON", None, BorrowSource::Account { id: "lend:m".into(), attempt: 1 }));
        s.phase = Phase::Streaming;
        app.open_session(s);
        assert!(app.session().unwrap().visitor());
        app.activate(Target::BarGiveBack);
        assert_eq!(app.confirm, Some(Confirm::GiveBack { session: id, host: "Matthieu".into() }));
        assert_eq!(app.focus, Target::ConfirmNo);
        assert_eq!(app.activate(Target::ConfirmYes), vec![Action::GiveBack(id)]);
        // La fin sans le prêt (réseau perdu) : « Revenir ».
        if let Some(s) = app.session_mut() {
            s.phase = Phase::Ended { error: Some("L'ordinateur prêté ne répond plus.".into()) };
        }
        let acts = app.activate(Target::ComeBack);
        assert!(matches!(&acts[..], [Action::ComeBack(BorrowSource::Account { id, .. })] if id == "lend:m"));
        assert!(app.sessions.is_empty() && app.screen == Screen::Home && app.borrow.busy);
    }

    /// L'enregistrement d'essai, avec les textes français de link-ui.
    pub(crate) fn recording_sample(allowed: bool, active: bool, guest: bool, elapsed: u64) -> RecordingUi {
        RecordingUi {
            allowed,
            active,
            guest,
            elapsed,
            since: Instant::now(),
            texts: RecordingTexts {
                record: "Enregistrer".into(),
                pill: "Enregistrement · {time}".into(),
                record_tooltip: "Enregistrer la session sur l'ordinateur (Ctrl+Alt+Maj+R)".into(),
                stop_tooltip: "Arrêter l'enregistrement (Ctrl+Alt+Maj+R)".into(),
                stop: "Arrêter l'enregistrement".into(),
                on_computer: "Sur l'ordinateur".into(),
                guest_pill: "Enregistrement".into(),
                guest_tooltip: "Bureau enregistre la session.".into(),
                disabled: "L'enregistrement est coupé sur cet ordinateur (Admin › Enregistrements).".into(),
            },
        }
    }

    /// L'enregistrement : rien sans `recording` ; lancer et arrêter (barre, tuile), une demande à la fois, le refus
    /// en avis ; coupé dans Admin : rien à la souris, la raison en avis à la tuile ; un invité ne fait rien.
    #[test]
    fn recording_from_the_session() {
        let mut app = desk();
        let id = open(&mut app, "a");
        assert!(app.activate(Target::BarRecord).is_empty(), "Station qui n'enregistre pas");
        app.recording_changed(id, recording_sample(true, false, false, 0), None);
        assert_eq!(app.activate(Target::BarRecord), vec![Action::Recording(id, true)]);
        assert!(app.activate(Target::BarRecord).is_empty(), "une demande à la fois");
        app.recording_reply(id, Err("PyroWave et AV1 ne s'enregistrent pas : passez en HEVC ou H.264.".into()));
        assert_eq!(app.session().unwrap().notice.as_ref().map(|n| n.0.as_str()), Some("PyroWave et AV1 ne s'enregistrent pas : passez en HEVC ou H.264."));
        app.recording_reply(id, Ok(Some(recording_sample(true, true, false, 134))));
        let r = app.session().unwrap().recording.clone().unwrap();
        assert_eq!((r.label(), r.tile()), ("Enregistrement · 02:14".to_string(), ("Arrêter l'enregistrement".to_string(), "02:14".to_string())));
        assert_eq!(r.tooltip(), "Arrêter l'enregistrement (Ctrl+Alt+Maj+R)");
        app.recording_changed(id, recording_sample(true, true, false, 134), Some("Enregistrement lancé sur l'ordinateur.".into()));
        assert_eq!(app.session().unwrap().notice.as_ref().map(|n| n.0.as_str()), Some("Enregistrement lancé sur l'ordinateur."));
        app.session_mut().unwrap().menu = true;
        assert_eq!(app.activate(Target::Menu(MenuItem::Record)), vec![Action::Recording(id, false)]);
        assert!(!app.session().unwrap().menu);
        // Coupé dans Admin.
        app.recording_reply(id, Ok(Some(recording_sample(false, false, false, 0))));
        assert!(app.activate(Target::BarRecord).is_empty());
        assert!(app.activate(Target::Menu(MenuItem::Record)).is_empty());
        assert_eq!(app.session().unwrap().notice.as_ref().map(|n| n.0.as_str()), Some("L'enregistrement est coupé sur cet ordinateur (Admin › Enregistrements)."));
        // Un invité voit, sans rien lancer.
        let guest = recording_sample(true, true, true, 5);
        assert_eq!((guest.label(), guest.tooltip()), ("Enregistrement".to_string(), "Bureau enregistre la session."));
    }

    /// L'hôte : « Prêter l'ordinateur… » ouvre le panneau (réduit à la raison avec une Station trop ancienne), « Créer un
    /// code » part avec la durée et le compte Steam choisis (l'avertissement n'est plus dit ensuite), « Accepter » une
    /// demande garde le compte Steam qu'elle propose ; l'accueil de l'ordinateur prêté reprend l'ordinateur.
    #[test]
    fn lending_from_the_session() {
        let mut app = desk();
        let id = open(&mut app, "a");
        app.live.entry("a".into()).or_default().lend = Some(LendAvail::Available);
        app.activate(Target::BarLend);
        assert_eq!((app.session().unwrap().bar_menu, app.focus), (Some(BarMenu::Lend), Target::LendCreate));
        app.activate(Target::LendDuration(3));
        app.activate(Target::LendSteamPick(LendSteam::Host));
        let acts = app.activate(Target::LendCreate);
        assert_eq!(acts, vec![Action::Lend(id, LendOp::Code(None, LendSteam::Host)), Action::Save]);
        assert!(app.store.app.lend_warned);
        assert!(app.activate(Target::LendCreate).is_empty(), "une demande à la fois");
        let view = LendHostView { enabled: true, requests: vec![LendRequestUi { id: "r1".into(), name: "Léa".into(), app: "ios".into(), steam: LendSteam::Friend, ..Default::default() }], ..Default::default() };
        app.lend_reply(id, Ok(view));
        assert_eq!(app.activate(Target::LendAccept(0)), vec![Action::Lend(id, LendOp::Answer("r1".into(), true, LendSteam::Friend))]);
        // Station trop ancienne.
        app.live.entry("a".into()).or_default().lend = Some(LendAvail::Unsupported);
        assert_eq!(LendAvail::Unsupported.text(), Some("Le prêt demande KyberNow Station 0.9.0 ou plus récente."));
        // L'accueil de l'ordinateur prêté : « Reprendre l'ordinateur ».
        app.close_session(id);
        app.store.selected = Some("a".into());
        app.live.entry("a".into()).or_default().lend_view = Some(LendHostView { state: LendHostState::Lent, borrower: Some(("Léa".into(), None)), ..Default::default() });
        assert_eq!(app.activate(Target::Connect), vec![Action::LendHome { host: "a".into(), op: LendOp::TakeBack(false) }]);
        assert_eq!(app.activate(Target::TakeBackNow), vec![Action::LendHome { host: "a".into(), op: LendOp::TakeBack(true) }]);
    }

    /// Un lien d'invitation ouvre l'ajout « Avec un compte d'ami » : titre avec le prénom de l'hôte, identifiant rempli,
    /// sa Station et son relais partent avec « Ajouter » ; retour : l'accueil. Pendant une session, il attend la fin ;
    /// un lien illisible le dit en avis.
    #[test]
    fn an_invitation_link() {
        crate::i18n::force_english(false);
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.go(Screen::Home);
        let inv = InviteUi { address: "192.168.1.42".into(), port: 24811, fingerprint: Some("sha256:aa".into()), login: "lea".into(), relay: Some("share.kybernow.app".into()), sid: Some("abcdefghijklmnopqrstuvwxyz".into()), name: Some("Hugo".into()) };
        assert_eq!(inv.title(), "Hugo vous prête son ordinateur.");
        assert_eq!(InviteUi { name: None, ..inv.clone() }.title(), "Avec un compte d'ami");
        assert_eq!(app.open_link(LinkUi::Invite(inv.clone())), vec![Action::TextInput]);
        assert_eq!((app.screen, app.add.step.clone(), app.friend.login.as_str(), app.friend.field), (Screen::Add, AddStep::Friend, "lea", FriendField::Password));
        for c in "secret".chars() {
            app.nav(Nav::Char(c));
        }
        let acts = app.activate(Target::FriendGo);
        // L'empreinte du lien ne suffit pas : celle vue d'ici se compare avant que le mot de passe parte.
        assert_eq!(acts, vec![Action::FriendProbe { address: "192.168.1.42".into(), port: 24811 }]);
        let asked = app.friend.clone();
        app.friend_probed("192.168.1.42".into(), 24811, Some("sha256:aa".into()));
        assert!(matches!(&app.add.step, AddStep::FriendVerify { .. }) && !app.add.differs);
        let acts = app.activate(Target::VerifyOk);
        assert!(matches!(&acts[..], [Action::FriendAdd { address, relay: Some(_), sid: Some(_), login, editing: None, .. }] if address == "192.168.1.42" && login == "lea"), "{acts:?}");
        // Une autre que celle du lien : rien ne part, et le mot de passe s'oublie.
        (app.friend, app.add.step) = (asked.clone(), AddStep::Friend);
        app.friend_probed("192.168.1.42".into(), 24811, Some("sha256:bb".into()));
        assert!(app.add.differs && app.friend.password.is_empty());
        assert_eq!(app.activate(Target::VerifyOk), Vec::new());
        // Hors de chez soi : celle que le relais exigera, à comparer aussi.
        (app.friend, app.add.step) = (asked, AddStep::Friend);
        app.friend_probed("192.168.1.42".into(), 24811, None);
        assert!(matches!(&app.add.step, AddStep::FriendVerify { fingerprint, .. } if fingerprint == "sha256:aa") && !app.add.differs);
        (app.friend.busy, app.add.step) = (false, AddStep::Friend);
        app.back();
        assert_eq!(app.screen, Screen::Home);
        // Pendant une session : le lien attend.
        let id = app.new_session_id();
        let mut s = SessionUi::borrower(id, "lend:m", BorrowSessionUi::new("Matthieu", "PC-SALON", None, BorrowSource::Code { attempt: 1 }));
        s.phase = Phase::Streaming;
        app.open_session(s);
        assert!(app.open_link(LinkUi::Invite(inv.clone())).is_empty());
        assert!(app.pending_link.is_some() && app.screen == Screen::Session);
        app.close_session(id);
        app.go(Screen::Home);
        assert_eq!(app.poll_link(), vec![Action::TextInput]);
        assert!(app.pending_link.is_none() && app.friend.invite.is_some());
        // « Hors de chez vous ? » ouvert : le lien attend sa fermeture (LINAPP-22).
        app.go(Screen::Home);
        app.welcome.away = Some(crate::welcome::AwayHint { host: "a".into(), name: "A".into(), then: Target::Connect });
        assert!(app.open_link(LinkUi::Invite(inv.clone())).is_empty());
        assert!(app.poll_link().is_empty() && app.pending_link.is_some());
        app.welcome.away = None;
        assert_eq!(app.poll_link(), vec![Action::TextInput]);
        // Illisible.
        app.go(Screen::Home);
        app.open_link(LinkUi::BadInvite);
        assert_eq!(app.toast.as_ref().map(|(t, _)| t.as_str()), Some("Ce lien d'invitation est illisible."));
    }

    /// Un lien de partage : « Rejoindre un partage », code rempli ; il garde sa Station tant que le code est le sien.
    #[test]
    fn a_share_link() {
        let mut app = App::new(Store::default(), Layout::Desktop);
        app.device_name = "fedora-bureau".into();
        app.go(Screen::Home);
        let link = JoinLinkUi { address: "192.168.1.42".into(), port: 24811, code: "482917".into(), ..JoinLinkUi::default() };
        app.open_link(LinkUi::Join(link.clone()));
        assert_eq!((app.screen, app.join.code.as_str(), app.join.link.as_ref()), (Screen::Join, "482917", Some(&link)));
        assert!(app.activate(Target::JoinGo).iter().any(|a| matches!(a, Action::JoinShare { code, .. } if code == "482917")));
    }

    /// Les textes ajoutés à la réunion des apps (docs/link-ui.md, « Textes des apps ») ; la demande d'un créneau ne se
    /// refuse pas ; le code de prêt attend le lien du relais comme le partage.
    #[test]
    fn lend_app_words_and_relay() {
        crate::i18n::force_english(false);
        assert_eq!(remove_borrowed_question("Hugo"), "Retirer l'ordinateur d'Hugo de cet appareil ?");
        assert_eq!(remove_borrowed_question("Matthieu"), "Retirer l'ordinateur de Matthieu de cet appareil ?");
        assert_eq!(LendAvail::Impossible.text(), Some("Le prêt n'est pas possible sur cet ordinateur."));
        assert_eq!(LendAvail::Off.text(), Some("Le prêt est coupé dans Admin (page « Prêt »)."));
        let slot = LendRequestUi { id: "r1".into(), name: "Hugo".into(), app: "ios".into(), slot: true, ..Default::default() };
        assert_eq!(slot.line(), "Créneau d'Hugo : l'ordinateur lui est prêté dans 2 min.");
        crate::i18n::force_english(true);
        assert_eq!(remove_borrowed_question("Hugo"), "Remove Hugo's computer from this device?");
        assert_eq!(LendAvail::Impossible.text(), Some("Lending isn't possible on this computer."));
        crate::i18n::force_english(false);
        let mut app = desk();
        let id = open(&mut app, "a");
        app.live.entry("a".into()).or_default().lend = Some(LendAvail::Available);
        app.lend_reply(id, Ok(LendHostView { enabled: true, requests: vec![slot], ..Default::default() }));
        assert!(app.activate(Target::LendRefuse(0)).is_empty(), "un créneau ne se refuse pas");
        assert!(!app.activate(Target::LendAccept(0)).is_empty());
        app.lend_reply(id, Err(String::new()));
        // Le lien du relais en préparation : la copie attend, puis le lien du réseau ; le moment est gardé tant que le code reste le même.
        let code = |relay| LendCodeUi { code: "731402".into(), web: "https://h:1/link/?join=731402".into(), relay, ..Default::default() };
        app.lend_reply(id, Ok(LendHostView { enabled: true, code: Some(code(Some(ShareRelay::Connecting))), ..Default::default() }));
        let c = app.session().unwrap().lend.as_ref().unwrap().code.clone().unwrap();
        assert!(c.relay_preparing() && c.relay_since.is_some());
        assert_eq!(c.relay_wait_text(), Some("Préparation du lien hors de chez vous…"));
        assert!(app.activate(Target::LendCopy).is_empty(), "« Copier le lien » attend le lien du relais");
        app.lend_changed(id, Some(LendHostView { enabled: true, code: Some(code(Some(ShareRelay::Connecting))), ..Default::default() }));
        assert_eq!(app.session().unwrap().lend.as_ref().unwrap().code.as_ref().unwrap().relay_since, c.relay_since);
        let late = LendCodeUi { relay_since: Instant::now().checked_sub(RELAY_LINK_WAIT + Duration::from_secs(1)), ..c };
        assert_eq!((late.relay_preparing(), late.relay_wait_text(), late.relay_down_text()), (false, None, Some("Pas encore joignable hors de chez vous.")));
        app.lend_changed(id, Some(LendHostView { enabled: true, code: Some(code(Some(ShareRelay::Joined))), ..Default::default() }));
        assert_eq!(app.activate(Target::LendCopy), vec![Action::CopyText("https://h:1/link/?join=731402".into())]);
    }
}

/// La cible du bouton « Donner » / « Reprendre » d'un droit (`ShareMove`) pour l'invité `i`.
pub fn share_move_target(m: ShareMove, i: usize) -> Target {
    match m {
        ShareMove::Pads => Target::SharePads(i),
        ShareMove::Kbm => Target::ShareKbm(i),
    }
}
