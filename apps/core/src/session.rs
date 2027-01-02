//! Une session : préparation par la console (écran virtuel, son), connexion à
//! Kyber, choix de l'écran, image et son vers l'app, signal de vie, reprise
//! après une perte, fin propre ; et la continuité de l'image : image clé
//! redemandée puis flux relancé, repli quand aucune image ne vient, taille
//! de l'écran de l'ordinateur suivie, politique de mode (« Remettre »),
//! adaptation à un nouveau mode de l'écran de l'appareil ; en dernier
//! recours, la Station redémarrée pendant la connexion (voir
//! [`Recovery::restart_station`]). Multi-écrans
//! ([`Session::start_with_screens`], docs/multi-ecrans.md) : un écran
//! virtuel par écran de l'appareil, une entrée vidéo par écran. Plusieurs
//! ordinateurs à la fois ([`Session::set_active`], [`Session::set_muted`],
//! [`crate::focus`], docs/plusieurs-ordinateurs.md) : la session tient son
//! état « active » et « son coupé » d'un démarrage de l'image à l'autre et
//! l'applique à chaque chaîne d'entrées et moteur de son de la plateforme.
//! KyberNow Share ([`SessionRole`], docs/kybernow-share.md) : une session
//! d'invité rejoint par `share_join` au lieu de `prepare`, se connecte à
//! Kyber avec le jeton de la Station, reçoit l'écran qu'elle donne, ne
//! change jamais rien sur l'ordinateur ([`HostOnly`]) et part par
//! `share_leave` ; ses entrées suivent son rôle. Une session d'hôte reçoit
//! la liste de ses invités ([`Platform::on_guests`]).
//!
//! Tout se décide sur un fil dédié ; les événements de Kyber, le signal de vie
//! et les demandes de l'app lui arrivent par un canal.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use kyclient::{
    AudioProtocol, AudioSessionConfig, AuthCredentials, Client, ConnectConfig, ConnectFailedReason,
    DataPlaneConfig, Display, Event, EventSink, InputSessionConfig, KymuxConfig, StopReason,
    StreamerPipelineEventType, StreamingSessionConfig, VideoPlayerConfig,
    VideoProtocol, VideoSessionConfig,
};
use kynput_rs::{ControlEvent, InputTarget, Pipeline};
use kyvlcplayer::WindowHandle;

use crate::audio::AudioEngine;
use crate::input::{InputPipeline, InputRights};
use crate::journal::{self, Label, jinfo as info, jwarn as warn};

use crate::console::{
    Console, ConsoleError, DeviceInfo, Heartbeat, HeartbeatReply, Mode, PrepareRequest, Prepared,
    ScreenMode, StationError, FollowAsk, ResizeAbility, ResizeState, Resized,
};
use crate::i18n::{self, Lang};
use crate::follow::{Follow, How, Limits, Pending, Reason, Size, Step};
use crate::idle::{IdleEnd, IdleNotice, IdleReply, IdleReport, IdleWho, JUST_ACTED};
use crate::adaptive::{AdaptiveBitrate, Load, RepairShare, TargetBitrate, TargetInputs, REPAIR_BUDGET};
use crate::latency::{LatencyTracker, Second};
use crate::media::{Packet, PacketHandler, StreamEnd, StreamLife, StreamLoss, packet_sink_watched};
use crate::profile::{Capabilities, Codec, HdrLuminance, SettingsJson, StreamSettings};
use crate::relay::DIRECT_PROBE;
use crate::screens::{self, PlannedScreen, Screens};
use crate::share::{self, Found, ShareBeat, ShareDisplay, ShareEnd, ShareError, ShareImage, ShareJoined, ShareQuality, ShareRole, ShareState};
#[cfg(test)]
use crate::share::ShareGuest;

/// Reprise de l'image par le cœur (apps Apple, Android, Linux, webOS). Par
/// défaut (Windows), la plateforme tient elle-même ses veilles et appelle
/// [`Session::request_keyframe`] et [`Session::no_image`] ; le dernier
/// recours ([`Self::restart_station`]) vaut pour toutes.
#[derive(Debug, Clone)]
pub struct Recovery {
    /// Le cœur veille lui-même à la première image (4 s après le démarrage du
    /// flux, d'après [`Session::frame_displayed`]) et aux images clés
    /// ([`Session::keyframe_lost`] : redemandée toutes les 300 ms, flux relancé
    /// à 1,5 s).
    pub watch_image: bool,
    /// Sans image : le flux est d'abord allégé, pour cette session seulement
    /// (débit ramené à ce plafond, en bit/s, puis 4:2:0), avant d'être relancé.
    pub fallback_bitrate: Option<u32>,
    /// Dernier recours de la connexion (vrai par défaut) : Admin a répondu,
    /// mais l'image n'arrive pas malgré les réparations ci-dessus, ou la
    /// connexion à Kyber échoue. La Station est alors redémarrée une fois,
    /// sans couper la session d'un autre appareil, attendue (90 s au plus),
    /// puis la session reprend du début. Jamais une fois la première image
    /// montrée. Faux : la session échoue tout de suite (ligne de commande,
    /// bancs d'essai).
    pub restart_station: bool,
}

impl Default for Recovery {
    fn default() -> Self {
        Self { watch_image: false, fallback_bitrate: None, restart_station: true }
    }
}

/// Le rôle de la session (KyberNow Share, docs/kybernow-share.md).
#[derive(Clone, Debug, Default)]
pub enum SessionRole {
    /// La session de l'appareil, comme toujours : `prepare`, écran virtuel,
    /// signe de vie, fin dite à Admin ; elle peut partager son écran.
    #[default]
    Host,
    /// Un invité d'un partage : spectateur ou joueur, selon la Station.
    Guest(Box<GuestParams>),
    /// L'ami qui emprunte l'ordinateur (docs/pret.md) : pas de `prepare`
    /// (l'écran virtuel est déjà fait à la taille de l'appareil), Kyber avec
    /// le jeton renouvelé par le signe de vie du prêt, clavier, souris et
    /// manettes sans presse-papiers ; rien ne change sur l'ordinateur.
    Borrower(Box<BorrowerParams>),
    /// Cet appareil reçoit une image à part (docs/ecran-en-plus.md) : il est
    /// devenu un écran de l'ordinateur. L'écran est fait par
    /// [`Console::near_open`] ; clavier, souris, toucher et stylet, sans son,
    /// manettes ni presse-papiers. L'appareil s'authentifie avec son compte.
    Near(Box<crate::near::Opened>),
    /// La session d'un autre appareil vient à celui-ci (docs/envoyer.md) :
    /// son image d'abord ; affichée, c'est une session d'hôte ordinaire
    /// ([`SessionParams::passage`]).
    Passage(Box<crate::near::Opened>),
}

/// Ce qu'une session d'emprunt tient de [`crate::lend::borrow`] (ou de
/// [`crate::lend::wait`]).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct BorrowerParams {
    /// La réponse de `borrow`, telle quelle ([`crate::lend::Loan::borrowed`]).
    pub borrowed: crate::lend::Borrowed,
}

/// Ce qu'une session d'invité tient de « Rejoindre » ([`share::join`]).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct GuestParams {
    /// La réponse de `share_join`, telle quelle.
    pub joined: ShareJoined,
    /// Ce que l'appareil décode : le format de l'image de l'hôte est vérifié
    /// avant l'image ([`share::guest_format`] : le sien, ou un format lisible).
    #[serde(default)]
    pub capabilities: Capabilities,
}

/// Ce qu'il faut pour ouvrir une session.
#[derive(Clone)]
pub struct SessionParams {
    pub console_host: String,
    pub console_port: u16,
    pub user: String,
    pub password: String,
    /// Empreinte attendue du certificat de la console.
    pub console_fingerprint: Option<String>,
    pub device: DeviceInfo,
    /// Mode demandé pour l'écran de l'ordinateur (celui de l'appareil).
    pub mode: Mode,
    /// 0 : son laissé sur l'ordinateur.
    pub audio_channels: u16,
    pub virtual_display: bool,
    pub settings: StreamSettings,
    pub auto_reconnect: bool,
    /// Manettes vues par l'ordinateur comme des Xbox 360 (sinon fidèles :
    /// DualShock 4 pour une manette Sony).
    pub gamepad_xbox360: bool,
    /// « Manette vue par les jeux » dès la première manette annoncée ;
    /// `None` : `gamepad_xbox360` décide. En session : [`Session::set_pad_view`].
    pub pad_view: Option<crate::input::PadView>,
    pub clipboard: bool,
    pub recovery: Recovery,
    /// Hôte (par défaut) ou invité d'un partage. Un invité ne se sert ni de
    /// `user` et `password` (jeton de la Station), ni de `mode` et
    /// `virtual_display` (l'écran du partage), ni du format de `settings`
    /// (celui de l'hôte), ni de `clipboard` (jamais pour un invité) ;
    /// `console_host`, `console_port` et `console_fingerprint` sont ceux de
    /// la Station qui partage ([`Found::target`]).
    pub role: SessionRole,
    /// Par où joindre l'ordinateur (docs/relais.md) : sur son réseau (par
    /// défaut), par le relais, ou d'abord en direct puis par le relais.
    pub route: Route,
    /// HDR (docs/hdr.md) : l'écran de l'appareil d'une session à un écran est
    /// HDR (à plusieurs écrans : [`crate::screens::DeviceScreen::hdr`]). Un
    /// invité reçoit le HDR seulement si son écran l'est ; en session, un
    /// changement passe par [`Session::screen_hdr_changed`].
    pub screen_hdr: bool,
    /// Les valeurs HDR de cet écran (docs/hdr.md, « Réglage du HDR ») ; à
    /// plusieurs écrans : [`crate::screens::DeviceScreen::luminance`].
    /// Absentes : [`HdrLuminance::default`].
    pub screen_luminance: Option<HdrLuminance>,
    /// Ce que l'appareil décode (le HDR demande `hdr`) ; absent : celles de
    /// `screens` (multi-écrans) ou de l'invité, sinon l'app répond du
    /// décodeur (elle ne demande le HDR que s'il le lit).
    pub capabilities: Option<Capabilities>,
    /// Un ordinateur d'un compte KyberNow (docs/comptes.md) : Admin est
    /// appelé avec le jeton d'accès du relais (renouvelé toutes les 4
    /// minutes), Kyber joint avec le jeton de Kyber que donne `prepare` ;
    /// `user` et `password` ne servent pas.
    pub account: Option<crate::account::AccessParams>,
    /// Le titre choisi à l'accueil (docs/titres.md) : son identifiant
    /// ([`crate::titles::Title::id`]). Il s'ouvre au début de la session, à la
    /// place de l'app « Au début de la session » ; une reprise ne le rouvre
    /// pas. Ce qu'il devient : [`Platform::on_title`].
    pub title: Option<String>,
    /// « Connexion directe hors de chez vous » de cet ordinateur, sur cet
    /// appareil (docs/connexion-directe.md) : éteinte au départ. Sans effet
    /// pour un invité ou un ami, ni sur le réseau de l'ordinateur.
    pub direct: bool,
}

/// Par où une session joint l'ordinateur (docs/relais.md). Par le relais,
/// les empreintes d'Admin et de Kyber sont obligatoires : jamais de premier
/// contact. `KYBERNOW_RELAY=force` fait passer `Auto(Some(_))` par le relais,
/// `off` le coupe.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Route {
    /// Sur le réseau de l'ordinateur, comme toujours.
    #[default]
    Direct,
    /// Toujours par ce relais.
    Relay(crate::relay::RelayRoute),
    /// `info` en direct (1,5 s) ; sans réponse du réseau, par le relais
    /// (`info.relay` gardé par l'app). Une empreinte d'Admin changée n'y
    /// passe jamais : l'erreur reste.
    Auto(Option<crate::relay::RelayRoute>),
}


/// Débit quand l'image n'est plus regardée, en bit/s, selon l'appareil
/// (TRANS-40 : 20 Mbit/s sur Mac et PC, 8 sur iPhone, iPad et Apple TV, 2
/// sur Android et LG) : [`Session::set_background`].
pub use kybernow_rules::limits::{Device, background_bitrate};

/// Le plafond de [`Session::set_background`].
fn background_cap(background: bool, device: Device) -> Option<u32> {
    background.then(|| background_bitrate(device))
}

impl SessionParams {
    /// Les paramètres d'une session d'invité, d'après la Station trouvée par
    /// [`share::join`] : `settings` (le profil de l'app : transport ; format
    /// de repli tant que l'image de l'hôte n'a pas démarré), `capabilities`
    /// (format vérifié), `audio_channels` (0 : pas de son sur l'appareil).
    /// Les autres champs sont ceux d'une session ordinaire, à ajuster par
    /// l'app (`recovery`, `gamepad_xbox360`, `auto_reconnect`).
    pub fn guest(found: &Found, device: DeviceInfo, settings: StreamSettings, capabilities: Capabilities, audio_channels: u16) -> Self {
        let d = found.joined.display;
        SessionParams {
            console_host: found.target.host.clone(),
            console_port: found.target.port,
            user: String::new(),
            password: String::new(),
            console_fingerprint: found.target.fingerprint.clone(),
            device,
            mode: Mode { width: d.width, height: d.height, refresh: d.refresh },
            audio_channels,
            virtual_display: false,
            settings,
            auto_reconnect: true,
            gamepad_xbox360: true,
            pad_view: None,
            clipboard: false,
            recovery: Recovery::default(),
            role: SessionRole::Guest(Box::new(GuestParams { joined: found.joined.clone(), capabilities })),
            // Venu par le relais : il y reste (la route voyage avec `joined`).
            route: found.joined.route.clone().map_or(Route::Direct, Route::Relay),
            screen_hdr: false,
            screen_luminance: None,
            capabilities: None,
            account: None,
            title: None,
            direct: false,
        }
    }

    pub fn is_guest(&self) -> bool {
        matches!(self.role, SessionRole::Guest(_))
    }

    /// Une session d'emprunt, pour le prêt `loan` ([`crate::lend::borrow`],
    /// [`crate::lend::wait`]) : `settings` (le profil de l'app, Jeu par
    /// défaut), `audio_channels` (0 : pas de son). Kyber passe par le relais
    /// si l'emprunt y est passé (la route voyage avec `borrowed`).
    pub fn borrower(loan: &crate::lend::Loan, device: DeviceInfo, settings: StreamSettings, audio_channels: u16) -> Self {
        let d = loan.borrowed.display;
        SessionParams {
            console_host: loan.target.host.clone(),
            console_port: loan.target.port,
            user: String::new(),
            password: String::new(),
            console_fingerprint: loan.target.fingerprint.clone(),
            device,
            mode: Mode { width: d.width, height: d.height, refresh: d.refresh },
            audio_channels,
            virtual_display: false,
            settings,
            auto_reconnect: true,
            gamepad_xbox360: true,
            pad_view: None,
            clipboard: false,
            recovery: Recovery::default(),
            role: SessionRole::Borrower(Box::new(BorrowerParams { borrowed: loan.borrowed.clone() })),
            route: loan.borrowed.route.clone().map_or(Route::Direct, Route::Relay),
            screen_hdr: false,
            screen_luminance: None,
            capabilities: None,
            account: None,
            title: None,
            direct: false,
        }
    }

    /// Les paramètres de l'appareil devenu un écran : ceux d'une session
    /// ordinaire de cet ordinateur (`host` : adresse, compte, route, profil),
    /// avec l'écran que la Station vient de faire. PyroWave et le HDR n'y
    /// sont pas encore.
    pub fn near(host: SessionParams, opened: crate::near::Opened) -> Self {
        let d = opened.display;
        let mut settings = host.settings.clone();
        settings.hdr = false;
        if settings.codec == Codec::PyroWave {
            settings.codec = Codec::Hevc;
        }
        SessionParams {
            mode: Mode { width: d.width, height: d.height, refresh: d.refresh },
            audio_channels: 0,
            virtual_display: false,
            settings,
            clipboard: false,
            screen_hdr: false,
            screen_luminance: None,
            title: None,
            role: SessionRole::Near(Box::new(opened)),
            ..host
        }
    }

    /// Prendre la suite de la session qu'un autre appareil envoie ou laisse
    /// (docs/envoyer.md) : une session d'hôte (`host` : les réglages
    /// ordinaires de cet ordinateur sur cet appareil), qui commence par
    /// l'image de l'autre. Où elle en est : [`Platform::on_passage`].
    pub fn passage(host: SessionParams, opened: crate::near::Opened) -> Self {
        SessionParams { title: None, role: SessionRole::Passage(Box::new(opened)), ..host }
    }

    /// Regarder, depuis l'accueil, la session qu'un autre appareil a en cours
    /// (docs/envoyer.md) : son image telle qu'elle est, et rien d'autre. Sa fin
    /// vient par [`Platform::on_near_end`]. `None` : cet appareil ne lit pas ce format.
    pub fn live(host: SessionParams, opened: crate::near::Opened) -> Option<Self> {
        let caps = host.capabilities.unwrap_or(Capabilities { hevc: true, ..Capabilities::default() });
        let (codec, yuv444) = opened.image.as_ref()?.read_by(caps)?;
        Some(Self::look(&host, opened, codec, yuv444))
    }

    /// Le spectateur du passage `opened` : l'image de l'hôte telle qu'elle est.
    fn look(host: &SessionParams, opened: crate::near::Opened, codec: Codec, yuv444: bool) -> Self {
        let hdr = opened.display.hdr && opened.image.as_ref().is_some_and(|i| i.hdr);
        let mut p = SessionParams::near(host.clone(), opened);
        (p.settings.codec, p.settings.yuv444, p.settings.hdr) = (codec, yuv444, hdr);
        p.screen_hdr = host.screen_hdr;
        p.screen_luminance = host.screen_luminance;
        // Les veilles sont celles de la session ; un échec se dit, et rien ne se répare.
        p.recovery = Recovery { watch_image: false, restart_station: false, ..p.recovery };
        p
    }

    pub fn is_near(&self) -> bool {
        matches!(self.role, SessionRole::Near(_))
    }

    pub fn is_borrower(&self) -> bool {
        matches!(self.role, SessionRole::Borrower(_))
    }

    /// Les paramètres en JSON, comme les donnent les ponts des apps
    /// (`kn_session_start`, JNI) : `console_host`, `console_port`, `user`,
    /// `password`, `console_fingerprint`, `device`, `mode`, `audio_channels`,
    /// `virtual_display`, `settings`, `auto_reconnect`, `gamepad_xbox360`,
    /// `pad_view` (`auto`, `dualsense`, `xbox`, `asis`), `clipboard`, `recovery`, et `screens` (multi-écrans, rendu à part pour
    /// [`Session::start_with_screens`]), `screen_hdr`, `screen_luminance` et `capabilities`
    /// (HDR, docs/hdr.md), `account` (un ordinateur d'un compte KyberNow :
    /// `{"account": <le compte, jeton compris>, "station": "<identifiant>"}`,
    /// `user` et `password` alors facultatifs) ; pour un invité, `guest` :
    /// `{"joined": <réponse de share_join>, "capabilities": {hevc, hevc444,
    /// av1}}` (`user`, `password` et `mode` sont alors facultatifs) ; pour
    /// l'ami qui emprunte l'ordinateur, `borrower` : `{"borrowed": <réponse
    /// de borrow>}` (de même).
    pub fn from_json(json: &str) -> Result<(SessionParams, Option<Screens>), String> {
        let wire: ParamsJson = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let settings = wire.settings.settings()?;
        let role = match (wire.guest, wire.borrower) {
            (Some(g), _) => SessionRole::Guest(Box::new(g)),
            (None, Some(b)) => SessionRole::Borrower(Box::new(b)),
            (None, None) => SessionRole::Host,
        };
        let near = wire.near;
        let mode = match (wire.mode, &role) {
            (Some(m), _) => m,
            (None, SessionRole::Guest(g)) => {
                let d = g.joined.display;
                Mode { width: d.width, height: d.height, refresh: d.refresh }
            }
            (None, SessionRole::Borrower(b)) => {
                let d = b.borrowed.display;
                Mode { width: d.width, height: d.height, refresh: d.refresh }
            }
            (None, _) if near.is_some() => near.as_ref().map(|o| Mode { width: o.display.width, height: o.display.height, refresh: o.display.refresh }).unwrap(),
            (None, _) => return Err("mode absent".into()),
        };
        let route = match (wire.route.as_deref(), wire.relay) {
            (Some("relay"), Some(r)) => Route::Relay(r),
            (Some("relay"), None) => return Err("route par le relais sans relais".into()),
            (Some("direct"), _) => Route::Direct,
            (Some("auto"), r) | (None, r @ Some(_)) => Route::Auto(r),
            (None, None) => Route::Direct,
            (Some(other), _) => return Err(format!("route inconnue : {other}")),
        };
        let params = SessionParams {
            console_host: wire.console_host,
            console_port: wire.console_port,
            user: wire.user,
            password: wire.password,
            console_fingerprint: wire.console_fingerprint.filter(|f| !f.is_empty()),
            device: wire.device,
            mode,
            audio_channels: wire.audio_channels,
            virtual_display: wire.virtual_display,
            settings,
            auto_reconnect: wire.auto_reconnect,
            gamepad_xbox360: wire.gamepad_xbox360,
            pad_view: wire.pad_view.as_deref().map(|v| crate::input::PadView::parse(v).unwrap_or_default()),
            clipboard: wire.clipboard,
            recovery: Recovery {
                watch_image: wire.recovery.watch_image,
                fallback_bitrate: wire.recovery.fallback_bitrate,
                restart_station: wire.recovery.restart_station,
            },
            role,
            route,
            screen_hdr: wire.screen_hdr,
            screen_luminance: wire.screen_luminance,
            capabilities: wire.capabilities,
            account: wire.account,
            title: wire.title.filter(|t| !t.is_empty()),
            direct: wire.direct,
        };
        Ok(match near {
            Some(opened) if opened.what == crate::near::What::Live => (SessionParams::live(params, opened).ok_or("format illisible")?, None),
            Some(opened) if opened.moves() => (SessionParams::passage(params, opened), None),
            Some(opened) => (SessionParams::near(params, opened), None),
            None => (params, wire.screens),
        })
    }
}

#[derive(serde::Deserialize)]
struct RecoveryJson {
    #[serde(default)]
    watch_image: bool,
    /// Plafond du repli, en bit/s (comme `Recovery::fallback_bitrate`).
    fallback_bitrate: Option<u32>,
    /// Dernier recours (`Recovery::restart_station`) : vrai si absent.
    #[serde(default = "yes")]
    restart_station: bool,
}

impl Default for RecoveryJson {
    fn default() -> Self {
        Self { watch_image: false, fallback_bitrate: None, restart_station: true }
    }
}

#[derive(serde::Deserialize)]
struct ParamsJson {
    console_host: String,
    console_port: u16,
    #[serde(default)]
    user: String,
    #[serde(default)]
    password: String,
    console_fingerprint: Option<String>,
    device: DeviceInfo,
    #[serde(default)]
    mode: Option<Mode>,
    #[serde(default)]
    audio_channels: u16,
    #[serde(default = "yes")]
    virtual_display: bool,
    settings: SettingsJson,
    /// « Connexion directe hors de chez vous » ([`SessionParams::direct`]).
    #[serde(default)]
    direct: bool,
    #[serde(default = "yes")]
    auto_reconnect: bool,
    #[serde(default = "yes")]
    gamepad_xbox360: bool,
    #[serde(default)]
    pad_view: Option<String>,
    #[serde(default = "yes")]
    clipboard: bool,
    #[serde(default)]
    recovery: RecoveryJson,
    #[serde(default)]
    screens: Option<Screens>,
    #[serde(default)]
    guest: Option<GuestParams>,
    /// Une session d'emprunt : `{"borrowed": <réponse de borrow>}`.
    #[serde(default)]
    borrower: Option<BorrowerParams>,
    /// Cet appareil devient un écran : la réponse de `near_open`.
    #[serde(default)]
    near: Option<crate::near::Opened>,
    /// `direct`, `relay`, `auto` (absent : `auto` avec `relay`, sinon direct).
    #[serde(default)]
    route: Option<String>,
    #[serde(default)]
    relay: Option<crate::relay::RelayRoute>,
    /// HDR : l'écran de l'appareil (session à un écran, invité) est HDR.
    #[serde(default)]
    screen_hdr: bool,
    /// Ses valeurs HDR (`{max, full_frame, min, sdr_white}`, nits).
    #[serde(default)]
    screen_luminance: Option<HdrLuminance>,
    /// Ce que l'appareil décode (`{hevc, hevc444, av1, hdr}`).
    #[serde(default)]
    capabilities: Option<Capabilities>,
    #[serde(default)]
    account: Option<crate::account::AccessParams>,
    /// Le titre choisi à l'accueil (docs/titres.md).
    #[serde(default)]
    title: Option<String>,
}

fn yes() -> bool {
    true
}

/// Ce que la console confirme en fin de session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndReport {
    pub display_restored: bool,
    pub audio_restored: bool,
    /// Erreur de la console, ou console injoignable.
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Preparing,
    Connecting,
    FirstImages,
    Streaming,
    Reconnecting { attempt: u32, max: u32 },
    /// Dernier recours de la connexion ([`Recovery::restart_station`]) : la
    /// Station redémarre, l'écran de connexion affiche « La Station
    /// redémarre… » jusqu'à l'état suivant (`Preparing` si elle revient,
    /// `Ending` puis `Ended` sinon). Une app qui ne le montre pas encore reste
    /// sur l'étape « Connexion ».
    StationRestarting,
    Ending,
    /// Fin de session ; `error` dit pourquoi si elle n'était pas voulue.
    Ended { error: Option<String>, report: Option<EndReport> },
}

/// Ce que la session montre dans une capsule ou dans la barre (sans texte :
/// la plateforme le traduit).
#[derive(Debug, Clone, PartialEq)]
pub enum Notice {
    /// « L'image a été relancée. »
    Relaunched,
    /// L'écran affiché a changé de taille sur l'ordinateur ; `back` : revenu
    /// au mode du départ.
    ModeChanged { width: u32, height: u32, back: bool },
    /// Flux allégé pour cette session : 1 = débit plafonné, 2 = 4:2:0.
    Fallback { level: u8, bitrate_mbps: u32 },
    /// Adaptation à un nouveau mode de l'écran de l'appareil : demandée, faite, refusée.
    Adapting { width: u32, height: u32 },
    Adapted { width: u32, height: u32 },
    AdaptFailed { error: String },
    /// « Remettre W × H » à proposer dans la barre (`None` : plus rien à proposer).
    RestoreOffer { mode: Option<Mode> },
    /// « L'ordinateur n'a pas pu passer en HDR : image en SDR. »
    /// ([`crate::profile::hdr_refused_text`]) : Windows a refusé le HDR d'un
    /// écran virtuel ; une fois par session.
    HdrRefused,
    /// PyroWave (docs/pyrowave.md, « Définition ramenée ») : la définition
    /// demandée à l'ordinateur est ramenée pour tenir dans le plafond de
    /// débit (`Some` : bandeau « Définition ramenée à {l} × {h} pour tenir
    /// dans {n} Mbit/s. », [`crate::pyrowave::Lowered::text`]), ou revenue à
    /// celle de l'appareil (`None` : bandeau retiré). Aussi dans
    /// [`Second::lowered`] (Statistiques).
    ResolutionLowered { lowered: Option<crate::pyrowave::Lowered> },
    /// PyroWave (docs/debit-automatique.md) : le réseau sature depuis
    /// [`PYROWAVE_STRAIN`] secondes. Bandeau « Le réseau sature » avec
    /// « Passer en HEVC » ; une fois par session, pour l'hôte seulement.
    PyroWaveStrained,
    /// L'encodeur de l'ordinateur a refusé l'image au départ et le débit a
    /// dû redescendre jusqu'à `mbps` (Mbit/s par écran) : l'app le garde
    /// comme plafond de cet ordinateur (`StreamSettings::encoder_max`,
    /// docs/profil-auto.md). Une fois par session, à la première image.
    EncoderCeiling { mbps: u32 },
}

/// PyroWave : secondes chargées d'affilée avant [`Notice::PyroWaveStrained`].
pub const PYROWAVE_STRAIN: u8 = 5;

/// Multi-écrans : un écran de l'ordinateur pris par la session, et l'écran
/// de l'appareil auquel il va.
#[derive(Debug, Clone, PartialEq)]
pub struct StreamScreen {
    /// Index de l'écran de l'appareil dans [`Screens::list`].
    pub screen: usize,
    /// L'écran de l'ordinateur tel que Kyber l'annonce : `id` (le
    /// `display_id` des positions de souris et du pointeur), taille en pixels
    /// (repère des entrées de cet écran), position sur le bureau de Windows.
    pub display: Display,
    /// Fréquence de l'écran virtuel (appliquée par la Station).
    pub refresh: u32,
    /// L'écran principal de Windows (le premier de la liste).
    pub primary: bool,
}

/// Ce que la plateforme fournit et reçoit (fenêtre, décodeurs, entrées).
pub trait Platform: Send + Sync {
    fn window_handle(&self) -> WindowHandle;
    fn video_handler(&self) -> Arc<dyn PacketHandler>;
    /// `None` : pas de son sur l'appareil.
    fn audio_handler(&self) -> Option<Arc<dyn PacketHandler>>;
    /// Appelée à chaque démarrage de l'image, après [`Self::on_display`].
    fn input_pipeline(&self) -> Pipeline;
    fn on_status(&self, status: &Status);
    /// L'écran de l'ordinateur affiché (repère des entrées) ; aussi quand sa
    /// taille change.
    fn on_display(&self, display: &Display);
    /// Les écrans annoncés par Kyber (choix dans la barre, sans écran virtuel).
    fn on_displays(&self, _displays: &[Display]) {}
    /// Mode de l'écran de la session (préparé, adapté, changé par l'ordinateur),
    /// et si c'est un écran virtuel (choix d'un écran dans la barre sinon).
    fn on_mode(&self, _mode: Mode, _virtual_display: bool) {}
    /// L'image vient d'être demandée à Kyber (entrées reliées à sa session).
    fn on_stream_started(&self) {}
    /// L'app sait envoyer la caméra de l'appareil (docs/webcam.md) : le
    /// cœur la demande à l'ordinateur à chaque départ de l'image (jamais pour
    /// un invité d'un partage).
    fn sends_camera(&self) -> bool {
        false
    }
    /// L'ordinateur propose la caméra pour cette image, ou plus (image
    /// relancée, arrêtée) : l'entrée « Caméra » apparaît ou disparaît ; une
    /// caméra allumée repart d'elle-même quand le flux revient
    /// ([`crate::camera::CameraLink`]).
    fn on_camera_offer(&self, _offered: bool) {}
    /// L'appareil n'a pas de clavier physique et sait ouvrir le sien
    /// (téléphone, tablette ; docs/clavier-automatique.md) : le cœur demande
    /// à l'ordinateur le type du champ qui a le clavier, à chaque départ de
    /// l'image. `false` aussi quand le réglage « Ouvrir le clavier tout
    /// seul » est coupé : l'ordinateur ne lit alors rien.
    fn opens_keyboard(&self) -> bool {
        false
    }
    /// Le clavier de l'appareil à ouvrir (ou ses touches à changer), ou à
    /// refermer : un champ de l'ordinateur vient d'être visé, ou quitté.
    fn on_keyboard(&self, _order: crate::rules::keyboard::Order) {}
    /// L'image vient d'être arrêtée (relance, fin).
    fn on_stream_stopped(&self) {}
    fn on_input_connected(&self) {}
    /// Latence médiane de la dernière seconde.
    fn on_latency(&self, _ms: Option<f64>) {}
    /// Mesures de la dernière seconde (barre, panneau des mesures).
    fn on_second(&self, _second: &Second) {}
    /// Un jeu est en plein écran sur l'ordinateur (souris Auto).
    fn on_game_fullscreen(&self, _game: bool) {}
    fn on_notice(&self, _notice: &Notice) {}
    /// PyroWave n'a pas pu démarrer sur l'appareil ([`Session::pyrowave_failed`]) :
    /// l'image repart en `codec`, pour cette session ; `text` est l'avis bref
    /// de link-ui, à montrer une fois (« Image en HEVC : PyroWave n'a pas pu
    /// démarrer sur cet appareil. »). Une méthode à part plutôt qu'une
    /// variante de [`Notice`], que les ponts lisent de façon exhaustive.
    fn on_pyrowave_fallback(&self, _codec: Codec, _text: &str) {}
    /// Où en est le titre choisi à l'accueil (docs/titres.md), à chaque
    /// changement ; le texte : [`crate::titles::Progress::text`].
    fn on_title(&self, _progress: &crate::titles::Progress) {}
    /// L'image est revenue dans un autre format ou une autre définition, que
    /// le décodeur de l'appareil suit ([`Session::decoder_fallback`]) : `text`,
    /// l'avis bref de link-ui, une fois, avec la première image.
    fn on_decoder_fallback(&self, _text: &str) {}
    /// Le son ou l'image s'est arrêté : `text`, l'avis bref. « Reconnexion… »
    /// si la relance se voit, ou, si elle n'y a rien fait, ce qui manque
    /// désormais, une fois. L'autre moitié et les commandes continuent.
    fn on_stream_lost(&self, _text: &str) {}
    /// Le micro de l'appareil (docs/micro.md) : à chaque changement d'état.
    /// L'app capte tant que [`crate::micro::MicState::capturing`] et donne
    /// ses échantillons à [`Session::push_microphone`]. Jamais appelé sans
    /// [`crate::micro::set_device_has_microphone`].
    fn on_microphone(&self, _state: crate::micro::MicState) {}
    /// HDR (docs/hdr.md) : à chaque démarrage de l'image (après `on_display`
    /// et `on_screens`, avant `input_pipeline`), quels écrans sont en HDR,
    /// dans l'ordre des écrans du flux (`on_screens`, le principal en
    /// premier ; un seul élément pour une session à un écran) : le rendu de
    /// ces écrans passe en PQ / BT.2020 (10 bits), les autres en SDR.
    fn on_hdr(&self, _hdr: &[bool]) {}
    /// L'écran en plus est fini, et l'ordinateur l'a voulu (docs/ecran-en-plus.md) :
    /// l'image se referme, sans message d'échec.
    fn on_near_end(&self, _end: crate::near::End) {}
    /// Un passage vers cet appareil ([`SessionParams::passage`]) avance. Après
    /// `Failed`, la session finit, sans rien avoir changé chez l'autre.
    fn on_passage(&self, _step: &crate::passage::Step) {}
    /// La session continue sur un autre appareil : dit avant que l'image
    /// s'arrête (l'app garde la dernière). Elle finit ensuite, sans échec, et
    /// ne se reconnecte pas.
    fn on_moved(&self, _moved: &crate::near::Moved) {}
    /// Juste avant [`Status::Ending`] : la raison de la fin quand elle
    /// n'était pas voulue (la même que celle de [`Status::Ended`], qui suit
    /// après la fin dite à Admin), `None` sinon. Une app y voit tout de suite
    /// que c'est un échec (plusieurs ordinateurs : la fenêtre d'une session
    /// suivante montre « Fermer ») ; sans rien ici, rien ne change.
    /// `Status::Ending` reste sans champ, pour ne pas casser les apps qui le
    /// filtrent par son nom.
    fn on_ending(&self, _error: Option<&str>) {}

    // Multi-écrans ([`Session::start_with_screens`]) : rien à faire pour une
    // app qui n'ouvre que des sessions à un écran.

    /// Le gestionnaire des paquets d'image de l'écran `screen` de l'appareil
    /// (index dans [`Screens::list`]) : un par flux, comme `video_handler`.
    fn screen_video_handler(&self, _screen: usize) -> Arc<dyn PacketHandler> {
        self.video_handler()
    }
    /// Les écrans pris par la session, principal en premier, chacun avec son
    /// écran de l'appareil : à chaque démarrage de l'image (après
    /// [`Self::on_display`], qui donne toujours l'écran principal, et avant
    /// [`Self::input_pipeline`]), et quand la taille de l'un d'eux change.
    /// `not_created` : les écrans de l'appareil du plan que l'ordinateur n'a
    /// pas pu créer (refusés par la Station, ou jamais annoncés par Kyber) ;
    /// leur fenêtre garde le fond de la connexion avec « L'ordinateur n'a pas
    /// pu créer cet écran. » (docs/link-ui.md). Un écran du plan absent des
    /// deux listes : la Station ne gère qu'un écran (ou n'a pas créé l'écran
    /// principal) et la session se fait sur l'écran principal seul.
    fn on_screens(&self, _screens: &[StreamScreen], _not_created: &[usize]) {}

    // KyberNow Share (docs/kybernow-share.md) : rien à faire pour une app
    // qui ne partage pas encore.

    /// Session d'hôte : le partage ouvert et ses invités, tels que le dit le
    /// signe de vie (champ `share`) ; `None` : pas de partage (ou Station
    /// antérieure). Appelée quand cela change (le premier signe de vie qui
    /// en porte un, chaque arrivée, départ ou rôle changé, la fin).
    fn on_guests(&self, _share: Option<&ShareState>) {}
    /// Session d'invité : son rôle au départ (`previous` nul, avant la
    /// connexion à Kyber), puis à chaque changement par l'hôte (avis bref de
    /// link-ui : « Vous pouvez jouer à la manette. », « Les manettes sont
    /// reprises. », « Vous avez le clavier et la souris. », « Le clavier et
    /// la souris sont repris. », « Vous regardez de nouveau. »). Les entrées
    /// le suivent déjà ; un passage entre deux rôles qui ont chacun une
    /// chaîne d'entrées ne relance pas l'image.
    fn on_share_role(&self, _role: ShareRole, _previous: Option<ShareRole>) {}
    /// Session d'invité : c'est le partage qui la finit (arrêté, retiré,
    /// format illisible), juste avant [`Self::on_ending`] ; `text` : le texte
    /// de cette fin dans la langue de l'app (link-ui), qui est aussi la
    /// raison de la fin. Jamais « Reprendre la main ».
    fn on_share_end(&self, _end: &ShareEnd, _text: &str) {}
    /// Session d'invité : l'image qu'il reçoit (`join`, puis quand elle
    /// change : signe de vie, [`Session::set_share_quality`]), et celle d'avant
    /// (`None` au départ) ; `notice` : l'avis bref à montrer, dans la langue
    /// de l'app (« Image allégée pour suivre. », « L'ordinateur ne peut pas
    /// faire une image de plus : vous recevez {qualité}. », voir
    /// [`ShareImage::notice`]), `None` s'il n'y a rien à dire. La barre montre
    /// la qualité reçue ([`ShareImage::label`]).
    fn on_share_image(&self, _image: &ShareImage, _previous: Option<&ShareImage>, _notice: Option<&str>) {}

    /// Par où passe la session (docs/relais.md) : au début (après la
    /// connexion à Admin), puis quand il change par le relais (repli TCP,
    /// allers-retours, toutes les 5 s au plus). Puce « Par le relais » dans
    /// la barre, ligne « Chemin » des statistiques, `route` de la « Dernière
    /// session ».
    fn on_route(&self, _route: &crate::relay::RouteInfo) {}
    /// La connexion directe hors de chez soi, à chaque changement
    /// (docs/connexion-directe.md) : l'interrupteur des statistiques et sa
    /// phrase ([`crate::direct::DirectState::text`]). Jamais appelé sur le
    /// réseau, ni face à une Station d'avant.
    fn on_direct(&self, _state: crate::direct::DirectState) {}
    /// L'avis bref du changement de chemin, dans la langue de l'app, une fois
    /// par session chacun : « Connexion directe : l'image arrive {n} ms plus
    /// tôt. », « La session passe par le relais. »
    fn on_direct_notice(&self, _text: &str) {}
    /// Par le relais : la session finit parce que l'ordinateur n'est pas
    /// joignable hors de chez soi, juste avant [`Self::on_ending`] :
    /// [`RelayError::AccessOff`](crate::relay::RelayError::AccessOff) (accès
    /// coupé dans Admin), `StationOffline` (éteint ou en veille),
    /// `Unreachable` (relais muet). `text` : le texte de link-ui avec le nom
    /// de l'ordinateur ([`Session::set_name`], sans nom sinon), qui est aussi
    /// la raison de la fin. L'app choisit ce qu'elle montre (état de
    /// l'accueil, « Réessayer ») par l'erreur ou son code, jamais par le texte.
    fn on_relay_error(&self, _error: &crate::relay::RelayError, _text: &str) {}
    /// Session d'emprunt (docs/pret.md) : le préavis de 2 minutes (l'hôte
    /// reprend l'ordinateur, la durée ou le créneau finit), quand il arrive ;
    /// `text` : l'avis de link-ui (« {hôte} reprend l'ordinateur dans 2 min :
    /// sauvegardez votre partie. »), `notice.at` : l'heure de la fin.
    fn on_lend_notice(&self, _notice: &crate::lend::LendNotice, _text: &str) {}
    /// Session d'emprunt : le prêt finit la session, juste avant
    /// [`Self::on_ending`] ; `text` : la raison de link-ui (« {hôte} a repris
    /// l'ordinateur. », « Le prêt est terminé. », « Votre créneau est
    /// terminé. », « Le prêt s'est arrêté. »). [`crate::lend::LendEnd::Left`]
    /// (rendu depuis le lanceur) est une fin voulue, sans erreur, avec « Vous
    /// avez rendu l'ordinateur. » pour la carte de fin ; rendu par
    /// [`Session::give_back`], la session finit sans cet appel. Une autre fin
    /// d'emprunt sans cet appel (fenêtre fermée, réseau perdu) laisse revenir
    /// pendant 15 min ([`crate::lend::COME_BACK`]).
    fn on_lend_end(&self, _end: crate::lend::LendEnd, _text: &str) {}
    /// Session d'hôte : la vue du prêt de l'ordinateur, telle que la dit le
    /// signe de vie (champ `lend`) ; `None` : rien à dire (ni code, ni
    /// demande, ni prêt). Appelée quand elle change.
    fn on_lend(&self, _lend: Option<&crate::lend::LendView>) {}

    /// L'enregistrement de la session (docs/enregistrement.md), hôte comme
    /// invité, tel que le dit le signe de vie : au premier qui en porte un,
    /// puis quand il change (lancé, arrêté, coupé dans Admin ; jamais pour
    /// le temps qui passe : la plateforme le compte, chaque seconde, par
    /// [`crate::recording::RecordingState::clock`]). `notice` : l'avis bref
    /// de link-ui à montrer, dans la langue de l'app ; `computer` : pour un
    /// invité, le nom de l'ordinateur (« {nom} enregistre la session. »),
    /// `None` pour l'hôte. Une Station qui n'enregistre pas n'appelle
    /// jamais : ni bouton ni pastille.
    fn on_recording(&self, _state: &crate::recording::RecordingState, _notice: Option<&str>, _computer: Option<&str>) {}

    /// L'app sait montrer « Vous êtes toujours là ? » et « Rester »
    /// ([`Self::on_idle`]), et dire la fin ([`Self::on_idle_end`]). `false` :
    /// la Station n'est pas prévenue et ne ferme jamais cette session.
    fn warns_idle(&self) -> bool {
        false
    }
    /// Sessions inactives (docs/sessions-inactives.md) : l'avis à montrer
    /// (redit à chaque signe de vie, pour recaler le décompte), ou `None`,
    /// l'enlever. N'importe quelle action le lève ; « Rester » appelle
    /// [`Session::stay`].
    ///
    /// Le décompte n'avance qu'une fois la personne prévenue, et c'est l'app
    /// qui le dit, à chaque appel, par [`Session::idle_warned`] :
    /// - session à l'écran (`visible`) : l'avis affiché dessus, barre et menus
    ///   fermés ;
    /// - session derrière une autre : le même avis, avec `away` pour titre,
    ///   au-dessus de la session que la personne regarde ;
    /// - app cachée ou en arrière-plan : une notification du système, ou une
    ///   marque sur l'app. L'avis est là au retour.
    fn on_idle(&self, _notice: Option<&crate::idle::IdleNotice>) {}
    /// La session se ferme faute d'activité, juste avant [`Self::on_share_end`]
    /// ou [`Self::on_lend_end`], et [`Self::on_ending`] : montrer ce texte et
    /// « Revenir », jamais une panne.
    fn on_idle_end(&self, _end: &crate::idle::IdleEnd) {}
    /// « Comme la fenêtre » (docs/ecran-fenetre.md) : ce que l'app propose,
    /// demande ou annonce. L'image se fige pendant le changement ; l'app garde
    /// la dernière jusqu'à la suivante, sans écran de connexion.
    fn on_follow(&self, _notice: &FollowNotice) {}
}

/// La fenêtre telle que l'app l'a dite en dernier.
#[derive(Debug, Clone, Copy, Default)]
struct WindowSeen {
    size: Option<Size>,
    full_screen: bool,
}

/// Ce que l'app montre quand l'écran suit la fenêtre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FollowNotice {
    /// L'écran est à refaire : « Adapter l'écran », dans un avis discret et
    /// dans le panneau Image ([`Session::follow_answer`]). Refermer l'avis
    /// n'est pas une réponse : le panneau garde la commande.
    Offer { size: Size },
    /// Ce changement gêne quelque chose : « Adapter l'écran à cette fenêtre ? ».
    Question { size: Size, reasons: Vec<Reason> },
    /// Plus rien à proposer ni à demander.
    Cleared,
    /// L'ordinateur a gardé `kept`. `stopped` : deux échecs de suite, l'écran
    /// ne suit plus la fenêtre pendant cette session.
    Failed { kept: Size, stopped: bool },
}

impl FollowNotice {
    /// Le titre d'une question ; une proposition n'en a pas.
    pub fn title(&self, lang: Lang) -> Option<String> {
        matches!(self, FollowNotice::Question { .. }).then(|| i18n::tr(lang, "follow.question", &[]))
    }

    /// Les boutons, celui qui accepte en dernier.
    pub fn buttons(&self, lang: Lang) -> Vec<String> {
        let keys: &[&str] = match self {
            FollowNotice::Offer { .. } => &["follow.adapt"],
            FollowNotice::Question { .. } => &["follow.keep", "follow.match"],
            _ => &[],
        };
        keys.iter().map(|k| i18n::tr(lang, k, &[])).collect()
    }

    /// Le texte de l'avis (`None` : à retirer).
    pub fn text(&self, lang: Lang) -> Option<String> {
        let tr = |key: &str| i18n::tr(lang, key, &[]);
        Some(match self {
            FollowNotice::Offer { .. } => tr("follow.offer"),
            FollowNotice::Question { reasons, .. } => {
                let why = |r: &Reason| match r {
                    Reason::Game => tr("follow.game"),
                    Reason::Recording => tr("follow.recording"),
                    Reason::Guests => tr("follow.guests"),
                };
                reasons.iter().map(why).collect::<Vec<_>>().join(" ")
            }
            FollowNotice::Failed { kept, .. } => i18n::tr(lang, "follow.failed", &[("width", &kept.width.to_string()), ("height", &kept.height.to_string())]),
            FollowNotice::Cleared => return None,
        })
    }
}

/// Ce que le signe de vie dit de l'image. Cachée, l'app n'en montre pas : elle
/// ne dit rien, et une Station Mac ne rallume pas ses écrans pour autant.
fn picture_report(seen: bool, hidden: bool) -> Option<bool> {
    (seen || !hidden).then_some(seen)
}

/// Ce qu'une session d'invité ne fait jamais : chaque appel à Admin ou à
/// Kyber qui change l'ordinateur passe par [`Worker::host_only`], qui le
/// ferme pour un invité (et le note, pour les tests).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum HostOnly {
    /// `POST /api/stream/prepare` (écran virtuel, son, mode).
    Prepare,
    /// `POST /api/stream/heartbeat`.
    Heartbeat,
    /// `GET /api/stream/foreground`.
    Foreground,
    /// Écran virtuel refait à un autre mode.
    Adapt,
    /// Session refaite (écrans de l'appareil, profil).
    Replan,
    /// « Remettre » le mode de l'ordinateur.
    RestoreMode,
    /// Débit de l'image de l'hôte (un invité règle celui de son image à
    /// part seulement : Kyber le borne).
    Bitrate,
    /// Image allégée (débit, 4:2:0).
    Fallback,
    /// Redémarrage de la Station en dernier recours.
    StationRestart,
    /// `POST /api/stream/end` (écrans et son rétablis).
    End,
    /// Un autre écran de l'ordinateur.
    PickDisplay,
    /// Un autre profil.
    Settings,
}

/// Paquets d'un écran d'une session à plusieurs écrans : note les premières
/// données du flux (une image clé ne se demande jamais avant, voir
/// `Worker::request_keyframe`).
struct ScreenSink {
    inner: Arc<dyn PacketHandler>,
    first_data: Arc<AtomicBool>,
}

impl ScreenSink {
    fn note(&self, packet: &Packet<'_>) {
        if matches!(packet, Packet::Media { .. }) && !self.first_data.load(Ordering::Relaxed) {
            self.first_data.store(true, Ordering::Relaxed);
        }
    }
}

impl PacketHandler for ScreenSink {
    fn packet(&self, packet: Packet<'_>) {
        self.note(&packet);
        self.inner.packet(packet);
    }

    fn packet_from(&self, source_id: u32, packet: Packet<'_>) {
        self.note(&packet);
        self.inner.packet_from(source_id, packet);
    }
}

enum Msg {
    Event(Event),
    Stop,
    Fail(Failure),
    KeyframeNeeded,
    KeyframeLost,
    KeyframeRecovered,
    NoImage,
    /// Réponse du signal de vie.
    Beat(HeartbeatReply),
    /// L'interrupteur « Connexion directe ».
    SetDirect(bool),
    /// Une action a levé « Vous êtes toujours là ? ».
    Here,
    /// Un titre choisi alors que la session est ouverte, puis la réponse.
    OpenTitle(String),
    TitleAsked(Option<crate::titles::Progress>),
    /// Réponse du signe de vie d'un invité.
    ShareBeat(ShareBeat),
    /// La Station ne connaît plus l'invité (partage fermé, invité retiré).
    ShareGone(ShareEnd),
    /// « Qualité de l'image » choisie par l'invité.
    ShareQuality(ShareQuality),
    /// L'image de l'invité, répondue par `POST /api/share/quality`.
    ShareImage(ShareImage),
    /// Regarder : « Écran » choisi dans la barre (identifiant de Kyber).
    WatchScreen(u32),
    /// Réponse du signe de vie d'un emprunt.
    LendBeat(crate::lend::LendBeat),
    /// La Station ne connaît plus le prêt.
    LendGone(crate::lend::LendEnd),
    /// « Rendre l'ordinateur ».
    GiveBack,
    /// Réponse du signe de vie d'un écran en plus ; `None` : la Station ne le
    /// connaît plus.
    NearBeat(Option<crate::near::NearBeat>),
    /// Le spectateur d'un passage s'est arrêté ; pourquoi, si la Station l'a dit.
    LookEnded(Option<crate::near::End>),
    /// Autre profil pendant la session.
    Settings(StreamSettings),
    /// Plafond de débit (fenêtre occultée) ; `None` : plus de plafond.
    BitrateCap(Option<u32>),
    /// PyroWave : le débit du lien a changé ([`Session::set_link_mbps`]).
    LinkMbps,
    /// PyroWave : le décodeur de l'app ne s'ouvre pas ([`Session::pyrowave_failed`]).
    PyroWaveFailed,
    /// Le décodeur de l'app essaie autre chose ([`Session::decoder_retrying`]).
    DecoderRetrying(bool),
    /// Le format ou la définition qu'il faut à l'appareil ([`Session::decoder_fallback`]).
    DecoderFallback(crate::decoder::Fallback),
    /// Plus rien à essayer ([`Session::decoder_failed`]).
    DecoderFailed(bool),
    /// Taille des images décodées par l'app.
    DecodedSize(u32, u32),
    /// Écran choisi dans la barre.
    PickDisplay(u32),
    /// Nouveau mode pour l'écran de l'ordinateur (écran de l'appareil changé).
    SetMode(Mode),
    /// Multi-écrans : les écrans de l'appareil ont changé.
    SetScreens(Screens),
    /// « Remettre » : le mode du départ redemandé à la console.
    RestoreMode,
    /// « Comme la fenêtre » choisi ou quitté ([`Session::follow`]).
    Follow,
    Window(Size),
    WindowDragging(bool),
    WindowFullScreen(bool),
    FollowAnswer(bool),
    /// Un jeu est-il ouvert ? Demandé avant d'arrêter l'image (`true` : l'écran
    /// est à refaire).
    FollowChecked(Size, bool, bool),
    /// Réponse de `POST /api/stream/resize`.
    Resized(Mode, Result<Resized, String>),
    /// Réponses de la console, depuis un fil d'appel (avec les nouveaux
    /// écrans de l'appareil et leur plan quand ce sont eux qui ont changé).
    Adapted(Mode, Option<(Screens, Vec<PlannedScreen>)>, Result<Prepared, String>),
    ModeRestored,
    /// Le choix « HDR » changé en session (barre, menu).
    SetHdr(bool),
    /// Un écran de l'appareil (index dans [`Screens::list`], 0 pour une
    /// session à un écran) gagne ou perd le HDR, ou change de valeurs.
    ScreenHdr(usize, bool, Option<HdrLuminance>),
    /// Réponse de `POST /api/stream/hdr` : numéro de la demande, la demande
    /// (écrans de l'appareil, HDR voulu, valeurs), HDR obtenu.
    HdrApplied(u64, HdrAsk, Result<Vec<bool>, String>),
    /// Un appel de la mise en route (`Worker::step`) a répondu (son numéro).
    StepDone(u64),
}

/// Une demande `POST /api/stream/hdr` : écrans de l'appareil dans l'ordre de
/// `prepare`, HDR voulu et valeurs envoyées pour chacun.
#[derive(Debug, Clone, PartialEq)]
struct HdrAsk {
    order: Vec<usize>,
    wanted: Vec<bool>,
    luminance: Vec<Option<HdrLuminance>>,
}

/// Les événements d'un client Kyber, tant que sa tentative de connexion vit
/// (ceux d'un client arrêté avant un redémarrage de la Station ne comptent plus).
struct Events {
    tx: Mutex<Sender<Msg>>,
    alive: Arc<AtomicBool>,
}

impl EventSink for Events {
    fn on_event(&self, event: &Event) {
        // Appelé sous le verrou de Kyber : on ne fait que transmettre.
        if self.alive.load(Ordering::Relaxed) {
            let _ = self.tx.lock().unwrap().send(Msg::Event(event.clone()));
        }
    }
}

/// Ce que la session reçoit, et que l'on relance à part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Half {
    Sound,
    /// L'image de l'écran principal.
    Image,
    /// Un écran secondaire (multi-écrans).
    Others,
}

const HALVES: [Half; 3] = [Half::Sound, Half::Image, Half::Others];

/// La vie des flux en cours, et ce qui a déjà été fait pour chacun.
struct Lives {
    sound: Option<Arc<StreamLife>>,
    /// Un par écran, le principal d'abord.
    images: Vec<Arc<StreamLife>>,
    /// La connexion de Kyber tient : sans elle, tous les flux finissent.
    linked: bool,
    /// Depuis quand chacun est vu mort, et combien de fois il était alors
    /// reparti seul.
    since: [Option<(Instant, u32)>; 3],
    /// Déjà relancé ; déjà dit. Pour toute la session.
    revived: [bool; 3],
    told: [bool; 3],
    /// La relance en cours : son heure, et si « Reconnexion… » est dit.
    restarted: Option<(Instant, bool)>,
    /// L'image était là quand nous l'avons coupée pour relancer : tant qu'elle
    /// n'est pas revenue, son absence ne dit rien du débit ni de l'encodeur.
    spare: bool,
}

/// Attente avant de croire un flux mort : un arrêt demandé, ou une coupure du
/// réseau, se dit dans l'intervalle.
const DEAD_AFTER: Duration = Duration::from_secs(1);
/// Tout est mort à la fois : plutôt la connexion, que Kyber met plus longtemps
/// à constater.
const ALL_DEAD_AFTER: Duration = Duration::from_secs(6);

impl Default for Lives {
    fn default() -> Self {
        Self { sound: None, images: Vec::new(), linked: true, since: [None; 3], revived: [false; 3], told: [false; 3], restarted: None, spare: false }
    }
}

impl Lives {
    fn sound(&mut self) -> Arc<StreamLife> {
        self.sound.insert(Arc::default()).clone()
    }

    fn images(&mut self, count: usize) -> Vec<Arc<StreamLife>> {
        self.images = (0..count).map(|_| Arc::default()).collect();
        self.images.clone()
    }

    /// Le flux s'arrête parce qu'on le demande, ou un autre commence.
    fn forget(&mut self) {
        self.sound = None;
        self.images.clear();
        self.since = [None; 3];
    }

    fn of(&self, half: Half) -> &[Arc<StreamLife>] {
        match half {
            Half::Sound => self.sound.as_slice(),
            Half::Image => &self.images[..self.images.len().min(1)],
            Half::Others => self.images.get(1..).unwrap_or_default(),
        }
    }

    /// Le flux à traiter : à relancer (vrai), ou à dire (faux).
    fn check(&mut self, now: Instant) -> Option<(Half, (bool, StreamEnd))> {
        if !self.linked {
            return None;
        }
        // Un son jamais commencé ne vit pas : un ordinateur qui n'en envoie
        // pas a droit à la même attente que les autres.
        let alive = self.sound.iter().chain(&self.images).any(|l| l.begun() && l.end().is_none());
        let wait = if alive { DEAD_AFTER } else { ALL_DEAD_AFTER };
        for (i, half) in HALVES.into_iter().enumerate() {
            let Some((end, back)) = self.of(half).iter().find_map(|l| l.end().map(|e| (e, l.recoveries()))) else {
                self.since[i] = None;
                continue;
            };
            // Reparti seul entre-temps : l'attente recommence.
            let since = match self.since[i] {
                Some((at, seen)) if seen == back => at,
                _ => self.since[i].insert((now, back)).0,
            };
            if self.told[i] || now.saturating_duration_since(since) < wait {
                continue;
            }
            if self.revived[i] {
                self.told[i] = true;
                return Some((half, (false, end)));
            }
            self.revived[i] = true;
            return Some((half, (true, end)));
        }
        None
    }
}

/// Ce qu'un redémarrage de la Station peut réparer (voir [`restart_wanted`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cause {
    /// L'image n'arrive pas malgré les réparations de la session (image clé,
    /// flux relancé, repli), ou Kyber la refuse.
    NoImage,
    /// La connexion à Kyber échoue, après ses propres essais.
    Kyber,
}

/// Échec d'une tentative de connexion : la raison montrée à l'utilisateur
/// (langue de l'app), et ce qu'un redémarrage de la Station pourrait réparer
/// (`None` : rien, la session échoue comme elle est).
#[derive(Debug, Clone, PartialEq)]
struct Failure {
    text: String,
    cause: Option<Cause>,
    /// Par le relais : l'erreur typée ([`Platform::on_relay_error`]).
    relay: Option<crate::relay::RelayError>,
}

impl Failure {
    fn no_image(text: String) -> Self {
        Self { text, cause: Some(Cause::NoImage), relay: None }
    }

    fn kyber(text: String) -> Self {
        Self { text, cause: Some(Cause::Kyber), relay: None }
    }

    /// Le relais ne sert pas : le texte de link-ui avec le nom de l'ordinateur
    /// (`name` vide : sans nom). Jamais de redémarrage de la Station.
    fn relay(error: crate::relay::RelayError, name: &str) -> Self {
        Self { text: error.text(i18n::current(), Some(name)), cause: None, relay: Some(error) }
    }
}

/// Une erreur ordinaire (Admin, compte, certificat, erreur locale) : jamais
/// de redémarrage de la Station.
impl From<String> for Failure {
    fn from(text: String) -> Self {
        Self { text, cause: None, relay: None }
    }
}

/// Kyber refuse la connexion : réseau, délai, erreur du serveur ou du
/// protocole se réparent en redémarrant la Station. Pas le compte (Admin
/// redémarre déjà Kyber pour les comptes en attente quand personne d'autre ne
/// s'en sert : le refaire couperait quelqu'un), ni le certificat, ni une
/// erreur de configuration de l'appareil.
fn connect_failed_cause(reason: ConnectFailedReason) -> Option<Cause> {
    match reason {
        ConnectFailedReason::NetworkError
        | ConnectFailedReason::TimedOut
        | ConnectFailedReason::ServerError
        | ConnectFailedReason::WebSocketFailed
        | ConnectFailedReason::ProtocolFailed => Some(Cause::Kyber),
        _ => None,
    }
}

/// Kyber s'arrête de lui-même : connexion fermée ou muette, réparable ; une
/// erreur de décodage de l'appareil, non.
fn stopped_cause(reason: StopReason) -> Option<Cause> {
    match reason {
        StopReason::ControlPlaneClosed | StopReason::ControlPlaneTimeout => Some(Cause::Kyber),
        _ => None,
    }
}

/// Où en est la tentative de connexion quand elle échoue.
#[derive(Debug, Clone, Copy)]
struct Attempt {
    /// [`Recovery::restart_station`].
    enabled: bool,
    /// Admin a répondu : `prepare` a réussi.
    prepared: bool,
    /// Une image a été montrée : la session était établie.
    shown: bool,
    /// Admin a demandé la fin (depuis Admin, ou un autre appareil prend la main).
    end_requested: bool,
    /// La Station a déjà été redémarrée pour cette connexion.
    restarted: bool,
}

/// Le dernier recours s'applique-t-il ? Seulement pour un échec qu'un
/// redémarrage répare, quand Admin a répondu, avant toute image, sans fin
/// demandée par Admin, et une seule fois par connexion. Une session établie
/// garde ses propres reprises (reconnexion, relances).
fn restart_wanted(cause: Option<Cause>, a: Attempt) -> bool {
    cause.is_some() && a.enabled && a.prepared && !a.shown && !a.end_requested && !a.restarted
}

/// Mise en route (docs/link-ui.md, « Connexion ») : chaque appel bloquant
/// (Admin, relais) passe par [`Worker::step`], borné à son propre délai plus
/// cette marge (la résolution du nom n'a pas de délai), et « Annuler » coupe
/// l'attente tout de suite.
const STEP_MARGIN: Duration = Duration::from_secs(5);
/// L'annonce par Kyber d'un écran à sa nouvelle taille. Passé ce temps,
/// l'image revient sur l'écran qu'il annonce.
const SIZE_WAIT: Duration = Duration::from_secs(2);
/// La même, pour un écran refait.
const REBUILT_WAIT: Duration = Duration::from_secs(3);
/// `prepare` : le délai d'Admin ([`Console::prepare`]).
const PREPARE_WITHIN: Duration = Duration::from_secs(40);
/// `info` : le délai d'Admin ([`Console::info`]).
const INFO_WITHIN: Duration = Duration::from_secs(4);
/// Le tunnel du relais : relais joint (TCP, QUIC, poignée de main), puis la
/// Station attendue 3 s.
const RELAY_OPEN_WITHIN: Duration = Duration::from_secs(30);
/// Kyber prévenu de la fin (`disconnect_and_stop`, sans délai dans
/// kyclient) : au-delà, la fin continue sans lui.
const KYBER_STOP_WITHIN: Duration = Duration::from_secs(5);
/// La session de Kyber d'un compte, d'un invité ou d'un emprunt est prolongée
/// à ce rythme au plus (son jeton vaut 2 minutes).
const KYBER_RENEW_EVERY: Duration = Duration::from_secs(30);

/// Préparations demandées par ce processus, par Admin (`hôte:port`) : une
/// fin dite en retard (après un appel abandonné, ou par une session que l'app
/// a cessé d'attendre) ne finit jamais la session plus récente du même
/// appareil sur le même ordinateur.
fn prepares() -> &'static Mutex<HashMap<String, u64>> {
    static PREPARES: OnceLock<Mutex<HashMap<String, u64>>> = OnceLock::new();
    PREPARES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Une préparation de plus vers cet Admin : son numéro.
fn prepare_started(admin: &str) -> u64 {
    let mut all = prepares().lock().unwrap();
    let n = all.entry(admin.to_string()).or_insert(0);
    *n += 1;
    *n
}

/// Le numéro de la dernière préparation vers cet Admin (0 : aucune).
fn last_prepare(admin: &str) -> u64 {
    prepares().lock().unwrap().get(admin).copied().unwrap_or(0)
}

/// Un appel de la mise en route coupé avant sa réponse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cut {
    /// « Annuler » (ou la fin de la session demandée par l'app).
    Cancelled,
    /// Pas de réponse dans le délai (en secondes).
    Late(u64),
}

/// Retour de la Station après un redémarrage de dernier recours : `info`
/// toutes les 2 s, 90 s au plus.
const STATION_POLL: Duration = Duration::from_secs(2);
const STATION_BACK_WITHIN: Duration = Duration::from_secs(90);

/// Ce que le dernier recours demande à Admin (une fausse console dans les tests).
trait StationAdmin {
    /// `POST /api/stream/station/restart` ; `device_id` nomme l'appareil dans le fil d'Admin.
    fn restart(&self, device_id: &str, force: bool) -> Result<(), StationError>;
    /// Admin répond, et la Station a fini de redémarrer.
    fn back(&self) -> bool;
}

impl StationAdmin for Console {
    fn restart(&self, device_id: &str, force: bool) -> Result<(), StationError> {
        self.station_restart(Some(device_id), force)
    }

    fn back(&self) -> bool {
        // `station` absent : rien ne dit qu'elle redémarre encore.
        self.info().is_ok_and(|i| !i.station.is_some_and(|s| s.restarting))
    }
}

/// Issue du redémarrage de dernier recours.
#[derive(Debug)]
enum Repair {
    /// Admin refuse : un autre appareil est en session, trop tôt, Station
    /// trop ancienne, ou erreur. La session échoue comme elle est.
    Refused(StationError),
    /// La Station est revenue : la connexion reprend du début.
    Back,
    /// Pas revenue dans le délai.
    Late,
    /// L'utilisateur a annulé pendant l'attente.
    Cancelled,
}

/// Redémarre la Station, jamais au détriment d'un autre appareil (`force`
/// faux : Admin refuse s'il en a un en session), puis attend son retour :
/// `back` toutes les `poll`, `within` au plus. `restarting` : le redémarrage
/// est accepté (la plateforme l'affiche). `stop(d)` attend au plus `d` et dit
/// si l'utilisateur annule.
fn repair(
    admin: &dyn StationAdmin,
    device_id: &str,
    poll: Duration,
    within: Duration,
    restarting: impl FnOnce(),
    mut stop: impl FnMut(Duration) -> bool,
) -> Repair {
    if let Err(e) = admin.restart(device_id, false) {
        return Repair::Refused(e);
    }
    restarting();
    let deadline = Instant::now() + within;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Repair::Late;
        }
        if stop(poll.min(left)) {
            return Repair::Cancelled;
        }
        if admin.back() {
            return Repair::Back;
        }
    }
}

/// Échec de la tentative qui suit le redémarrage : s'il est de ceux que le
/// redémarrage devait réparer, la raison dit qu'il n'a pas suffi.
fn after_restart(f: Failure) -> Failure {
    match f.cause {
        Some(_) => Failure { text: t("session.after_station_restart", &[("reason", &f.text)]), cause: f.cause, relay: None },
        None => f,
    }
}

/// Le signe de vie d'un invité refusé : 404 (`unknown_guest`), la Station
/// ne le connaît plus (partage fermé, ou retrait passé depuis plus de 60 s :
/// avant, elle répond 200 avec la fin). Le reste (503 `unavailable` : Kyber
/// sans clé de jetons ; réseau) est passager : on réessaie.
fn share_gone(status: u16) -> Option<ShareEnd> {
    (status == 404).then_some(ShareEnd::Stopped)
}

/// Le signe de vie d'un emprunt refusé : la Station ne connaît plus ce prêt
/// (jeton refusé, prêt fini depuis plus de 15 min). Le reste est passager.
fn lend_gone(status: u16) -> bool {
    matches!(status, 401 | 403 | 404 | 410)
}

/// Un signe de vie d'invité ou d'emprunteur, au plus.
const BEAT_WITHIN: Duration = Duration::from_secs(10);

fn idle_report(p: &crate::input::Presence) -> IdleReport {
    // L'avis d'abord : une action entre les deux ne passerait pas inaperçue.
    let shown = p.confirmed();
    IdleReport { ms: p.idle().as_millis() as u64, shown }
}

/// Sans signe de vie réussi pendant ce délai, la Station a fait sortir
/// l'invité (docs/kybernow-share.md).
const GUEST_BEAT_LIMIT: Duration = Duration::from_secs(20);

/// Ce que fait le fil du signe de vie d'un invité d'une réponse.
#[derive(Debug, PartialEq)]
enum BeatOutcome {
    /// La réponse, au fil de session.
    Reply(ShareBeat),
    /// La Station ne connaît plus l'invité.
    Gone(ShareEnd),
    /// Passager (503, réseau) : nouvel essai au prochain signe de vie.
    Retry,
    /// Passager depuis [`GUEST_BEAT_LIMIT`] : la session finit (« le
    /// partage ne répond plus »).
    Lost,
}

/// `since_ok` : depuis le dernier signe de vie réussi (ou le départ).
fn beat_outcome(r: Result<ShareBeat, ConsoleError>, since_ok: Duration) -> BeatOutcome {
    match r {
        Ok(b) => BeatOutcome::Reply(b),
        Err(ConsoleError::Http { status, .. }) if share_gone(status).is_some() => BeatOutcome::Gone(share_gone(status).expect("fin")),
        Err(_) if since_ok >= GUEST_BEAT_LIMIT => BeatOutcome::Lost,
        Err(_) => BeatOutcome::Retry,
    }
}

/// Un changement de qualité d'image d'un invité : `call` le demande à Admin ;
/// refusé parce que trop rapproché (plus d'un par seconde), il est réessayé
/// une fois après le délai (`sleep`), si `still_wanted` (session en cours, et
/// rien de plus récent demandé). Rien n'est rendu à l'app en cas d'échec :
/// l'image reçue reste dite par le signe de vie.
fn ask_quality(
    mut call: impl FnMut() -> Result<ShareImage, crate::console::QualityRefusal>,
    mut sleep: impl FnMut(Duration),
    still_wanted: impl Fn() -> bool,
) -> Option<ShareImage> {
    use crate::console::QualityRefusal;
    for attempt in 0..2 {
        match call() {
            Ok(image) => return Some(image),
            Err(QualityRefusal::TooSoon(wait)) if attempt == 0 => {
                info!("qualité d'image : trop tôt, nouvel essai dans {} s", wait.as_secs());
                sleep(wait);
                if !still_wanted() {
                    info!("qualité d'image : une autre a été demandée entre-temps");
                    return None;
                }
            }
            Err(QualityRefusal::TooSoon(_)) => warn!("qualité d'image pas changée : toujours trop tôt"),
            Err(QualityRefusal::Failed(e)) => {
                warn!("qualité d'image pas changée : {}", e.text(Lang::Fr));
                return None;
            }
        }
    }
    None
}

/// Le chemin regardé de nouveau toutes les 5 s (par le relais).
const ROUTE_CHECK: Duration = Duration::from_secs(5);

/// Le relais à prendre pour cette route, ou `None` : sur le réseau
/// ([`crate::relay::choose`]).
fn choose_route(
    route: &Route,
    mode: crate::relay::RelayMode,
    probe: impl FnOnce() -> Result<(), ConsoleError>,
) -> Result<Option<crate::relay::RelayRoute>, Failure> {
    let (direct, relay) = match route {
        Route::Direct | Route::Auto(None) => (true, None),
        Route::Relay(r) => (false, Some(r)),
        Route::Auto(Some(r)) => (true, Some(r)),
    };
    match crate::relay::choose(mode, direct, relay.is_some(), probe) {
        Ok(crate::relay::Way::Direct) => Ok(None),
        Ok(crate::relay::Way::Relay) => Ok(relay.cloned()),
        Err(e) => Err(e.to_string().into()),
    }
}

/// Par le relais, l'empreinte d'Admin est obligatoire, et doit être celle
/// que l'appareil connaît de l'ordinateur.
fn check_relay_fingerprint(known: Option<&str>, route: &crate::relay::RelayRoute) -> Result<(), Failure> {
    if route.admin_fp.trim().is_empty() {
        return Err(t("relay.no_fingerprint", &[]).into());
    }
    match known {
        Some(k) if !k.trim().is_empty() && !kybernow_rules::fingerprint::same(k, &route.admin_fp) => Err(t("relay.fingerprint_mismatch", &[]).into()),
        _ => Ok(()),
    }
}

/// La console d'un invité ou d'un emprunteur (COEUR-37) : Admin de la
/// Station sur le réseau, ou par le relais (`relay`), épinglé sur
/// l'empreinte de la route, qui doit être celle que l'appareil connaît.
fn guest_console(p: &SessionParams, relay: Option<crate::relay::RelayRoute>) -> Result<Arc<Console>, Failure> {
    Ok(match relay {
        None => Arc::new(Console::guest(&p.console_host, p.console_port, p.console_fingerprint.clone())),
        Some(r) => {
            check_relay_fingerprint(p.console_fingerprint.as_deref(), &r)?;
            Arc::new(Console::guest(&p.console_host, p.console_port, Some(r.admin_fp.clone())).with_relay(Some(r)))
        }
    })
}

/// L'écran d'un invité dans la liste de Kyber : celui que la Station donne
/// (`id`), ou le seul écran utilisable que Kyber annonce (il ne laisse à un
/// invité que l'écran du partage).
fn share_display(id: u32, displays: &[Display]) -> Option<Display> {
    let list: Vec<&Display> = displays.iter().filter(|d| usable(d)).collect();
    list.iter().find(|d| d.id == id).or(if list.len() == 1 { list.first() } else { None }).map(|d| (*d).clone())
}

/// Un écran secondaire sans données au bout de ce délai, alors que le
/// principal en reçoit, est retiré de la session.
const MUTED_AFTER: Duration = Duration::from_secs(4);

/// Les écrans de l'appareil des flux secondaires restés sans données, quand
/// le principal en reçoit (vide sinon : le principal a ses propres règles).
fn muted_streams(streams: &[StreamScreen], first_data: &[Arc<AtomicBool>]) -> Vec<usize> {
    let has = |k: usize| first_data.get(k).is_some_and(|f| f.load(Ordering::Relaxed));
    if streams.len() < 2 || !has(0) {
        return Vec::new();
    }
    (1..streams.len()).filter(|&k| !has(k)).map(|k| streams[k].screen).collect()
}

/// Écrans en place d'après la réponse de la Station : pour chaque écran du
/// plan créé (même ordre que la demande), l'écran de l'appareil et ce qui est
/// appliqué. Vide sans multi-écrans, avec une Station qui ne gère qu'un écran
/// (pas de `screens` dans la réponse), ou si l'écran principal manque.
fn targets(plan: &[PlannedScreen], prepared: &Prepared) -> Vec<(usize, ScreenMode)> {
    if plan.is_empty() {
        return Vec::new();
    }
    let Some(list) = &prepared.screens else { return Vec::new() };
    let out: Vec<(usize, ScreenMode)> =
        list.iter().zip(plan).filter_map(|(m, p)| m.map(|m| (p.device, ScreenMode { primary: p.primary, ..m }))).collect();
    if out.iter().any(|(_, m)| m.primary) { out } else { Vec::new() }
}

/// PyroWave (docs/pyrowave.md) : le mode et le plan demandés à la Station,
/// ramenés pour tenir dans `ceiling` Mbit/s ([`crate::pyrowave::fit`]) ;
/// `None` s'ils y tiennent. Plusieurs écrans : la même échelle pour tous
/// (celle de l'écran principal), positions comprises, pour que les écrans
/// restent bord à bord ; `mode` devient celui du premier écran du plan.
fn pyrowave_request(mode: Mode, plan: &[PlannedScreen], yuv444: bool, ceiling: u32) -> Option<(Mode, Vec<PlannedScreen>, crate::pyrowave::Lowered)> {
    if plan.is_empty() {
        let (modes, lowered) = crate::pyrowave::lowered(&[mode], 0, yuv444, ceiling)?;
        return Some((modes[0], Vec::new(), lowered));
    }
    let primary = plan.iter().position(|p| p.primary).unwrap_or(0);
    let modes: Vec<Mode> = plan.iter().map(|p| p.mode).collect();
    let (fitted, lowered) = crate::pyrowave::lowered(&modes, primary, yuv444, ceiling)?;
    let (from, to) = (plan[primary].mode, fitted[primary]);
    let kx = f64::from(to.width) / f64::from(from.width.max(1));
    let ky = f64::from(to.height) / f64::from(from.height.max(1));
    let lowered_plan: Vec<PlannedScreen> = plan
        .iter()
        .zip(&fitted)
        .map(|(p, m)| PlannedScreen { mode: *m, x: (f64::from(p.x) * kx).round() as i32, y: (f64::from(p.y) * ky).round() as i32, ..*p })
        .collect();
    Some((lowered_plan[0].mode, lowered_plan, lowered))
}

/// PyroWave : le débit de la session d'après celui du profil `b` (bit/s) :
/// un profil reçoit au moins `needed` (Mbit/s), et rien ne dépasse
/// `ceiling` (Mbit/s).
fn pyrowave_session_bitrate(b: u32, profile: bool, needed: u32, ceiling: Option<u32>) -> u32 {
    let mut b = b;
    if profile {
        b = b.max(needed.saturating_mul(1_000_000));
    }
    if let Some(cap) = ceiling {
        b = b.min(cap.saturating_mul(1_000_000));
    }
    b
}

/// Multi-écrans : chaque écran en place retrouvé dans la liste de Kyber par
/// sa position et sa taille (à défaut, par sa taille seule si un seul écran
/// libre l'a), principal en premier ; ceux qui n'y sont pas encore manquent.
fn match_screens(targets: &[(usize, ScreenMode)], displays: &[Display]) -> Vec<StreamScreen> {
    let list: Vec<&Display> = displays.iter().filter(|d| usable(d)).collect();
    let mut used: Vec<u32> = Vec::new();
    let mut found: Vec<Option<StreamScreen>> = vec![None; targets.len()];
    let screen = |device: usize, m: &ScreenMode, d: &Display| StreamScreen { screen: device, display: d.clone(), refresh: m.refresh, primary: m.primary };
    for (k, (device, m)) in targets.iter().enumerate() {
        if let Some(d) =
            list.iter().find(|d| !used.contains(&d.id) && d.x == m.x && d.y == m.y && d.width as u32 == m.width && d.height as u32 == m.height)
        {
            used.push(d.id);
            found[k] = Some(screen(*device, m, d));
        }
    }
    for (k, (device, m)) in targets.iter().enumerate() {
        if found[k].is_some() {
            continue;
        }
        let same: Vec<&&Display> = list.iter().filter(|d| !used.contains(&d.id) && d.width as u32 == m.width && d.height as u32 == m.height).collect();
        if let [d] = same.as_slice() {
            used.push(d.id);
            found[k] = Some(screen(*device, m, d));
        }
    }
    let mut out: Vec<StreamScreen> = found.into_iter().flatten().collect();
    out.sort_by_key(|s| !s.primary);
    out
}

/// Écrans de l'appareil que l'ordinateur n'a pas pu créer : les écrans
/// retirés parce que muets, et ceux du plan restés sans flux quand la
/// Station en a créé plusieurs (refusés, ou jamais annoncés par Kyber).
/// Station à un écran, ou principal seul accepté : rien d'autre, la session
/// est sur l'écran principal seul (les fenêtres des autres ne s'ouvrent pas).
fn not_created(plan: &[PlannedScreen], targets: &[(usize, ScreenMode)], streams: &[StreamScreen], muted: &[usize]) -> Vec<usize> {
    let mut out: Vec<usize> = muted.to_vec();
    if targets.len() > 1 {
        out.extend(plan.iter().map(|p| p.device).filter(|d| !streams.iter().any(|s| s.screen == *d)));
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Le plan d'une session multi-écrans pour ce profil (`params`), sans les
/// écrans retirés : vide quand la session ne prend qu'un écran
/// ([`screens::session_plan`]).
fn wanted_plan(screens: &Screens, params: &SessionParams, excluded: &[usize]) -> Vec<PlannedScreen> {
    if screens::session_plan_for(screens, &params.settings, params.virtual_display).is_none() {
        return Vec::new();
    }
    screens::plan_excluding(screens, params.settings.codec, excluded)
}

/// Plusieurs ordinateurs à la fois : ce que la session tient d'un démarrage
/// de l'image à l'autre (active ou non, son coupé ou non, le nom de
/// l'ordinateur au journal) et ce à quoi elle l'applique : la chaîne
/// d'entrées de l'image en cours (créée par la plateforme dans
/// [`Platform::input_pipeline`], retrouvée par le cœur) et les moteurs de son
/// (celui que rend [`Platform::audio_handler`], ou donnés par
/// [`Session::attach_audio`]).
pub(crate) struct FocusState {
    active: AtomicBool,
    muted: AtomicBool,
    /// « Couper le son ici » : demandé par la personne, à part de la session en arrière-plan.
    silent: AtomicBool,
    /// KyberNow Share : ce que les chaînes d'entrées laissent partir (tout
    /// pour un hôte).
    rights: Mutex<InputRights>,
    label: Arc<Label>,
    input: Mutex<Weak<InputPipeline>>,
    audio: Mutex<Vec<Weak<AudioEngine>>>,
}

impl FocusState {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self {
            active: AtomicBool::new(true),
            muted: AtomicBool::new(false),
            silent: AtomicBool::new(false),
            rights: Mutex::new(InputRights::ALL),
            label: Label::new(),
            input: Mutex::new(Weak::new()),
            audio: Mutex::new(Vec::new()),
        })
    }

    pub(crate) fn set_active(&self, active: bool) {
        // Sous le verrou de la chaîne : une chaîne qui arrive en même temps
        // reçoit la nouvelle valeur.
        let input = self.input.lock().unwrap();
        if self.active.swap(active, Ordering::SeqCst) != active {
            log::info!("{}session {}", self.label.prefix(), if active { "active" } else { "en arrière-plan" });
        }
        if let Some(i) = input.upgrade() {
            i.set_active(active);
        }
    }

    pub(crate) fn is_active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }

    pub(crate) fn set_muted(&self, muted: bool) {
        self.sound(&self.muted, muted, "son");
    }

    pub(crate) fn set_silent(&self, silent: bool) {
        self.sound(&self.silent, silent, "son demandé");
    }

    /// Une raison de couper le son change : il se tait tant qu'il en reste une.
    fn sound(&self, why: &AtomicBool, off: bool, what: &str) {
        let mut audio = self.audio.lock().unwrap();
        if why.swap(off, Ordering::SeqCst) != off {
            log::info!("{}{what} {}", self.label.prefix(), if off { "coupé" } else { "rendu" });
        }
        audio.retain(|w| w.strong_count() > 0);
        for engine in audio.iter().filter_map(Weak::upgrade) {
            engine.set_muted(self.quiet());
        }
    }

    fn quiet(&self) -> bool {
        self.is_muted() || self.is_silent()
    }

    pub(crate) fn is_silent(&self) -> bool {
        self.silent.load(Ordering::SeqCst)
    }

    pub(crate) fn is_muted(&self) -> bool {
        self.muted.load(Ordering::SeqCst)
    }

    /// Les droits des chaînes d'entrées de la session (KyberNow Share),
    /// appliqués à la chaîne en cours et à chaque chaîne suivante.
    pub(crate) fn set_rights(&self, rights: InputRights) {
        let input = self.input.lock().unwrap();
        *self.rights.lock().unwrap() = rights;
        if let Some(i) = input.upgrade() {
            i.set_rights(rights);
        }
    }

    pub(crate) fn rights(&self) -> InputRights {
        *self.rights.lock().unwrap()
    }

    pub(crate) fn label(&self) -> &Arc<Label> {
        &self.label
    }

    /// La chaîne d'entrées d'un démarrage de l'image : elle prend l'état de
    /// la session, reçoit les manettes du lecteur du cœur, et ses lignes du
    /// journal portent le nom de l'ordinateur.
    pub(crate) fn attach_input(&self, input: &Arc<InputPipeline>) {
        if !Arc::ptr_eq(input.label(), &self.label) && input.label().name().is_empty() {
            input.label().set(&self.label.name());
        }
        {
            let mut slot = self.input.lock().unwrap();
            input.set_rights(self.rights());
            input.set_active(self.is_active());
            *slot = Arc::downgrade(input);
        }
        crate::gamepads::global().attach(input);
    }

    /// Un moteur de son de la session : il prend l'état « son coupé ».
    pub(crate) fn attach_audio(&self, engine: &Arc<AudioEngine>) {
        let mut audio = self.audio.lock().unwrap();
        engine.set_muted(self.quiet());
        audio.retain(|w| w.strong_count() > 0);
        if !audio.iter().any(|w| w.as_ptr() == Arc::as_ptr(engine)) {
            audio.push(Arc::downgrade(engine));
        }
    }
}

pub struct Session {
    tx: Mutex<Sender<Msg>>,
    latency: Arc<LatencyTracker>,
    has_image: Arc<AtomicBool>,
    hidden: Arc<AtomicBool>,
    thread: Mutex<Option<JoinHandle<()>>>,
    focus: Arc<FocusState>,
    hdr_used: Arc<AtomicBool>,
    /// PyroWave : débit du lien donné par l'app, en Mbit/s (0 : inconnu).
    follow: Arc<Mutex<Option<FollowAsk>>>,
    window: Arc<Mutex<WindowSeen>>,
    link_mbps: Arc<AtomicU32>,
    /// Regarder : l'écran regardé (identifiant de Kyber ; 0 : pas une
    /// session de qui regarde, ou pas encore connu).
    watch_display: Arc<AtomicU32>,
    /// Le micro de l'appareil (docs/micro.md), partagé avec la session.
    microphone: Arc<crate::micro::Microphone>,
    /// La caméra de l'appareil vers l'ordinateur (docs/webcam.md).
    camera: Arc<crate::camera::CameraLink>,
    /// « Stylet : Pression / Souris » de l'ordinateur, partagé avec la session.
    pen: Arc<crate::input::pen::PenSwitch>,
    /// « Manette vue par les jeux », partagé avec la session.
    pads: Arc<crate::input::pad_view::PadSwitch>,
    /// Le clavier de l'appareil (docs/clavier-automatique.md), partagé avec la session.
    keyboard: Arc<crate::keyboard::KeyboardLink>,
    /// L'écran en plus de l'ordinateur ([`Session::set_extra_display`]).
    extra_display: Arc<AtomicU32>,
    /// La personne est là (docs/sessions-inactives.md), partagé avec la session.
    presence: Arc<crate::input::Presence>,
    /// L'image affichée est encore celle du spectateur d'un passage.
    borrowed: Arc<crate::passage::Borrowed>,
}

impl Session {
    /// Une session à un écran (celui de `params.mode`).
    pub fn start(params: SessionParams, platform: Arc<dyn Platform>) -> Arc<Session> {
        Self::launch(params, None, platform)
    }

    /// Une session d'une app qui gère le multi-écrans (docs/multi-ecrans.md) :
    /// le cœur décide du nombre d'écrans d'après `screens` (réglage, écrans
    /// que la Station sait créer) et le profil de la session
    /// ([`crate::screens::session_plan`]), au départ et quand le profil change
    /// ([`Self::set_settings`]). Plusieurs écrans : un écran virtuel par écran
    /// (quatre au plus, disposés comme sur l'appareil), une entrée vidéo par
    /// écran. Un seul : la session à un écran sur « Cet écran »
    /// (`screens.current`, au mode `params.mode`). Dans les deux cas, la
    /// plateforme reçoit les écrans pris par [`Platform::on_screens`] et les
    /// paquets de chacun par [`Platform::screen_video_handler`].
    pub fn start_with_screens(params: SessionParams, screens: Screens, platform: Arc<dyn Platform>) -> Arc<Session> {
        Self::launch(params, Some(screens), platform)
    }

    fn launch(params: SessionParams, screens: Option<Screens>, platform: Arc<dyn Platform>) -> Arc<Session> {
        crate::ffi::install_panic_hook();
        let (tx, rx) = mpsc::channel();
        let latency = Arc::new(LatencyTracker::new());
        let has_image = Arc::new(AtomicBool::new(false));
        let hidden = Arc::new(AtomicBool::new(false));
        let focus = FocusState::new();
        let worker = Worker::new(params, screens, platform, tx.clone(), rx, latency.clone(), has_image.clone(), hidden.clone(), focus.clone());
        let hdr_used = worker.hdr_used.clone();
        let link_mbps = worker.link_mbps.clone();
        let follow = worker.follow_ask.clone();
        let window = worker.window.clone();
        let watch_display = worker.watch_display.clone();
        let microphone = worker.microphone.clone();
        let camera = worker.camera.clone();
        let pen = worker.pen.clone();
        let pads = worker.pads.clone();
        let keyboard = worker.keyboard.clone();
        let extra_display = worker.extra_display.clone();
        keyboard.set_enabled(worker.platform.opens_keyboard());
        let presence = worker.presence.clone();
        let borrowed = worker.borrowed.clone();
        let here = tx.clone();
        presence.on_here(move || {
            let _ = here.send(Msg::Here);
        });
        let guard_platform = worker.platform.clone();
        let label = focus.label().clone();
        let thread = std::thread::Builder::new()
            .name("kybernow-session".into())
            .spawn(move || {
                // Les lignes du journal de la session portent le nom de son ordinateur.
                journal::enter(label);
                // Les images de l'accueil attendent la fin.
                let _playing = crate::titles::in_session();
                // Une panique ne doit pas laisser l'app attendre une fin qui
                // ne viendrait jamais.
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| worker.run())).is_err() {
                    guard_platform.on_status(&Status::Ended {
                        error: Some(t("session.internal", &[])),
                        report: None,
                    });
                }
            })
            .expect("fil de session");
        Arc::new(Session {
            tx: Mutex::new(tx),
            latency,
            has_image,
            hidden,
            thread: Mutex::new(Some(thread)),
            focus,
            hdr_used,
            link_mbps,
            follow,
            window,
            watch_display,
            microphone,
            camera,
            pen,
            pads,
            keyboard,
            extra_display,
            presence,
            borrowed,
        })
    }

    /// « Rester », et toute action de la personne que la chaîne d'entrées ne
    /// voit pas : la barre et les menus de la session, ou une touche, un clic
    /// et un toucher de qui regarde sans jouer (docs/sessions-inactives.md).
    pub fn stay(&self) {
        self.presence.act();
    }

    /// La personne est prévenue de l'avis `id` : affiché, ou, la session pas
    /// à l'écran, dit autrement ([`Platform::on_idle`]). Jamais avant : la
    /// Station ne ferme la session qu'après deux minutes ainsi confirmées.
    /// Session montrée, cachée, ou image qui repart : à redire à l'appel suivant.
    pub fn idle_warned(&self, id: u64) {
        self.presence.warned(id);
    }

    // Le clavier de l'appareil (docs/clavier-automatique.md) : une app qui
    // rend `true` à [`Platform::opens_keyboard`].

    /// L'ouverture automatique allumée ou coupée en cours de session : le
    /// réglage, ou un clavier physique branché ou débranché. Un clavier déjà
    /// ouvert le reste.
    pub fn set_auto_keyboard(&self, on: bool) {
        self.keyboard.set_enabled(on);
    }

    /// Un autre appareil est devenu un écran de l'ordinateur
    /// (docs/ecran-en-plus.md) : son numéro chez Kyber
    /// ([`crate::near::News::extra`]), ou 0. Le pointeur qui y passe est alors
    /// caché ici, puis revient.
    pub fn set_extra_display(&self, display: u32) {
        self.extra_display.store(display, Ordering::Relaxed);
    }

    /// La personne a ouvert ou replié le clavier elle-même ; aussi un
    /// clavier demandé par [`Platform::on_keyboard`] que l'app n'a pas pu
    /// ouvrir (`false`).
    pub fn keyboard_by_hand(&self, open: bool) {
        self.keyboard.by_hand(open);
    }

    /// Clavier ouvert, un toucher sur l'image : `true`, il va à l'ordinateur
    /// (qui dira s'il a quitté le champ) ; `false`, il replie le clavier.
    pub fn keyboard_tap_goes_through(&self) -> bool {
        self.keyboard.tap_goes_through()
    }

    /// « ABC » sur le pavé du code PIN : le clavier entier, s'il y a lieu.
    pub fn keyboard_letters(&self) -> Option<crate::rules::keyboard::Order> {
        self.keyboard.letters()
    }

    /// Micro de l'appareil allumé (`true`) ou coupé (docs/micro.md) : le
    /// choix retenu par l'app pour cet ordinateur, donné au départ et à
    /// chaque changement (barre, tuile, réglage). Coupé par défaut. Rien ne
    /// relance l'image : le micro est déjà proposé à l'ordinateur.
    pub fn set_microphone(&self, on: bool) {
        self.microphone.set_enabled(on);
    }

    pub fn microphone(&self) -> crate::micro::MicState {
        self.microphone.state()
    }

    /// « Stylet : Pression / Souris » (docs/link-ui.md, « Stylet ») : le
    /// choix retenu par l'app pour cet ordinateur, donné au départ et à
    /// chaque changement (barre, tuile, raccourci, réglage). Pression par
    /// défaut ; en « Souris », [`crate::input::InputPipeline::pen_on`] rend
    /// `false` et l'app envoie le stylet comme une souris.
    pub fn set_pen_mode(&self, mode: crate::input::PenMode) {
        self.pen.set(mode);
    }

    pub fn pen_mode(&self) -> crate::input::PenMode {
        self.pen.mode()
    }

    /// « Manette vue par les jeux : Auto, DualSense, Xbox »
    /// (docs/dualsense.md) : le choix retenu pour cet ordinateur, donné au
    /// départ et à chaque changement ; en session, une manette dont l'annonce
    /// change se reconnecte un instant. Tant que l'app ne le donne pas,
    /// [`SessionParams::gamepad_xbox360`] décide (Xbox, ou fidèle).
    pub fn set_pad_view(&self, view: crate::input::PadView) {
        self.pads.set(view);
    }

    /// L'ordinateur sait créer une DualSense ([`crate::console::Info::creates_dualsense`]),
    /// quand l'app a déjà lu son annonce : « Auto » est juste dès le
    /// branchement. Sans cela, l'annonce de l'ordinateur en session corrige.
    pub fn set_pad_station(&self, dualsense: bool) {
        self.pads.set_station(dualsense);
    }

    /// Ce que les jeux voient de chaque manette, et ce qui marche ainsi.
    pub fn pad_choice(&self) -> crate::input::PadChoice {
        self.pads.choice()
    }

    /// La ligne « Stylet » de la barre (et la tuile) : montrée quand un
    /// stylet a servi ou que l'appareil en a un (`device_has_pen`), et que
    /// l'ordinateur le reçoit.
    pub fn pen_choice(&self, device_has_pen: bool) -> crate::input::PenChoice {
        self.pen.choice(device_has_pen)
    }

    /// Des échantillons du micro, mono, à `rate` Hz (n'importe quelle
    /// fréquence ; depuis le fil de capture de l'app, sans attente). Jetés
    /// micro coupé ou tant que l'ordinateur ne le prend pas.
    pub fn push_microphone(&self, samples: &[f32], rate: u32) {
        self.microphone.push(samples, rate);
    }

    /// La caméra de l'appareil vers l'ordinateur de cette session
    /// ([`crate::camera`]).
    pub fn camera(&self) -> Arc<crate::camera::CameraLink> {
        self.camera.clone()
    }

    // Plusieurs ordinateurs à la fois (docs/plusieurs-ordinateurs.md). Le
    // registre `crate::focus` s'en sert ; une app à une session n'a rien à
    // appeler : elle est active, son son n'est pas coupé.

    /// La session devient active (`true`) ou passe derrière une autre. Pas
    /// active : rien ne part de l'appareil vers son ordinateur (clavier,
    /// souris, texte, touches et axes des manettes), ce qu'elle tenait est
    /// relâché, ses manettes sont mises au repos, la souris relative est
    /// coupée, le presse-papiers est en pause (rien lu sur l'appareil, rien
    /// écrit dessus) et les vibrations sont ignorées. De nouveau active : le
    /// contenu du presse-papiers de l'appareil est renvoyé à l'ordinateur.
    /// Valable pour toute la session : la chaîne d'entrées de chaque
    /// démarrage de l'image prend cet état. Active par défaut.
    pub fn set_active(&self, active: bool) {
        if self.focus.is_active() != active {
            self.presence.warned(0);
        }
        self.focus.set_active(active);
    }

    pub fn is_active(&self) -> bool {
        self.focus.is_active()
    }

    /// Son de la session coupé (`true`) ou rendu, avec un fondu de 20 ms ; il
    /// continue d'être décodé et revient sans décalage. Valable pour toute la
    /// session : chaque moteur de son (celui que rend
    /// [`Platform::audio_handler`] quand c'est un [`AudioEngine`], ou un
    /// gestionnaire qui le rend par `PacketHandler::audio_engine`, ou celui
    /// donné à [`Self::attach_audio`]) prend cet état. Pas coupé par défaut.
    pub fn set_muted(&self, muted: bool) {
        self.focus.set_muted(muted);
    }

    pub fn is_muted(&self) -> bool {
        self.focus.is_muted()
    }

    /// « Couper le son ici » : cet appareil se tait pour cette session, l'ordinateur continue de jouer. À part
    /// de [`Self::set_muted`], que le registre des sessions change quand une autre passe devant.
    pub fn set_silent(&self, silent: bool) {
        self.focus.set_silent(silent);
    }

    pub fn is_silent(&self) -> bool {
        self.focus.is_silent()
    }

    /// Un moteur de son de la session que le cœur ne voit pas passer (le pont
    /// Apple : le son va à Swift, qui le donne à son `KnAudio`) : il suivra
    /// [`Self::set_muted`]. Sans effet s'il est déjà connu.
    pub fn attach_audio(&self, engine: &Arc<AudioEngine>) {
        self.focus.attach_audio(engine);
    }

    pub fn name(&self) -> String {
        self.focus.label().name()
    }

    pub(crate) fn focus_state(&self) -> Arc<FocusState> {
        self.focus.clone()
    }

    fn send(&self, msg: Msg) {
        let _ = self.tx.lock().unwrap_or_else(|e| e.into_inner()).send(msg);
    }

    /// Ouvre un titre de l'accueil dans cette session, déjà ouverte
    /// (docs/titres.md) ; la suite vient par [`Platform::on_title`], comme pour
    /// [`SessionParams::title`]. La Station dit si cet appareil en a le droit ;
    /// un invité, un emprunt : [`crate::titles::State::Unknown`].
    pub fn open_title(&self, id: &str) {
        // La personne est là : elle vient de choisir.
        self.stay();
        self.send(Msg::OpenTitle(id.to_string()));
    }

    /// Demande la fin de la session (sans attendre).
    pub fn stop(&self) {
        self.send(Msg::Stop);
    }
}

/// Le dernier `Arc<Session>` lâché sans `stop()` : la session s'arrête quand
/// même (le fil de session tient son propre émetteur du canal, il ne voyait
/// jamais la fin du canal, COEUR-29). Un second `Stop` après `stop()` est
/// sans effet.
impl Drop for Session {
    fn drop(&mut self) {
        self.send(Msg::Stop);
    }
}

impl Session {

    /// Une image clé est demandée une fois (plateforme qui tient sa propre veille).
    pub fn request_keyframe(&self) {
        self.send(Msg::KeyframeNeeded);
    }

    /// KyberNow Share, session d'invité : la « Qualité de l'image » changée
    /// (`POST /api/share/quality`, sur un fil d'appel ; avec « Auto », le
    /// `auto` mesuré à `join`, gardé dans `joined.auto`) ; Kyber relance
    /// l'image de l'invité seulement, la session n'a rien à relancer. L'image reçue
    /// arrive par [`Platform::on_share_image`]. Sans effet pour un hôte.
    pub fn set_share_quality(&self, quality: ShareQuality) {
        self.send(Msg::ShareQuality(quality));
    }

    /// Regarder (docs/comptes.md) : « Écran » de la barre, `display` étant
    /// l'identifiant d'un écran de `joined.watch.screens`
    /// ([`crate::share::WatchScreen::id`]). La Station change l'écran du
    /// partage ouvert pour regarder (`POST /api/share/watch/display`), puis la
    /// session se reconnecte à Kyber sur cet écran (étapes « Premières
    /// images », [`Platform::on_mode`] avec sa taille), sans fin de session.
    /// Un refus (partage dont l'écran ne se change pas, écran débranché, plus
    /// d'un changement par seconde) laisse l'écran tel quel, noté au journal.
    /// Sans effet hors d'une session de qui regarde, ou si
    /// `joined.watch.switch` est faux.
    pub fn watch_screen(&self, display: u32) {
        self.send(Msg::WatchScreen(display));
    }

    /// Regarder : l'écran regardé maintenant (à cocher dans « Écran ») ;
    /// `None` hors d'une session de qui regarde. Il change aussi quand un
    /// autre spectateur du même partage en choisit un autre.
    pub fn watch_display(&self) -> Option<u32> {
        Some(self.watch_display.load(Ordering::Relaxed)).filter(|id| *id != 0)
    }

    /// Session d'emprunt : « Rendre l'ordinateur » (après sa confirmation,
    /// « Rendre l'ordinateur à {hôte} ? ») : le prêt finit pour de bon
    /// (`POST /api/lend/leave`), puis la session, sans erreur. Fermer la
    /// session ([`Self::stop`]) ne rend pas l'ordinateur : l'ami peut revenir
    /// pendant 15 min. Sans effet hors d'une session d'emprunt.
    pub fn give_back(&self) {
        self.send(Msg::GiveBack);
    }

    /// Le décodeur a perdu une image de référence : le cœur demande une image
    /// clé toutes les 300 ms jusqu'à [`Self::keyframe_recovered`], et relance
    /// le flux au bout de 1,5 s (ordinateur sans le correctif d'image clé).
    pub fn keyframe_lost(&self) {
        self.send(Msg::KeyframeLost);
    }

    pub fn keyframe_recovered(&self) {
        self.send(Msg::KeyframeRecovered);
    }

    /// Aucune image depuis le démarrage du flux : il est relancé (ce qui
    /// relance aussi le service vidéo de Kyber sur l'ordinateur), trois fois
    /// au plus, puis la session s'arrête avec la raison (avant la première
    /// image : après le dernier recours, voir [`Recovery::restart_station`]).
    pub fn no_image(&self) {
        self.send(Msg::NoImage);
    }

    /// Le décodeur PyroWave de l'app ne s'ouvre pas sur cet appareil
    /// (WINAPP-11 : périphérique graphique sans ce qu'il faut, partage
    /// refusé) : la session passe, pour elle seulement, au format de repli de
    /// l'appareil (`profile::pyrowave_fallback` : HEVC, sinon AV1, sinon
    /// H.264) et relance l'image, comme « Passer en HEVC ». À dire une fois,
    /// après avoir retenu l'échec ; sans effet hors PyroWave ou pour un
    /// invité (qui lit le format de l'hôte).
    pub fn pyrowave_failed(&self) {
        self.send(Msg::PyroWaveFailed);
    }

    /// Les images arrivent, mais le décodeur de l'appareil n'en montre aucune
    /// et l'app en essaie une autre ouverture ([`crate::decoder::Ladder`]) :
    /// la veille « aucune image en 4 s » repart, et l'absence d'image sur ce
    /// flux-ci ne sera pas reprochée à l'ordinateur, sauf si l'appareil a déjà
    /// affiché ce format (`decoded_before`, [`crate::decoder::Ladder::decoded_before`]).
    pub fn decoder_retrying(&self, decoded_before: bool) {
        self.send(Msg::DecoderRetrying(decoded_before));
    }

    /// Ce que la session doit changer pour que l'appareil décode
    /// ([`crate::decoder::Ladder::fallback`]) : l'image en H.264, ou une
    /// définition que le décodeur logiciel suit. Pour cette session seulement,
    /// les réglages ne changent pas ; un autre « Format vidéo » choisi ensuite
    /// l'annule. Dit avant la première image (ce que l'appareil a retenu), il
    /// sert dès le premier flux, sans avis.
    pub fn decoder_fallback(&self, fallback: crate::decoder::Fallback) {
        self.send(Msg::DecoderFallback(fallback));
    }

    /// Aucun décodeur de l'appareil n'affiche l'image : la session finit avec
    /// la raison et un autre format à essayer ([`crate::decoder::failed_text`]).
    /// S'il a déjà affiché ce format (`decoded_before`), ce sont peut-être les
    /// images de l'ordinateur qui ne se décodent plus : la Station est d'abord
    /// redémarrée, une fois, comme pour une image qui n'arrive pas.
    pub fn decoder_failed(&self, decoded_before: bool) {
        self.send(Msg::DecoderFailed(decoded_before));
    }

    /// Change de profil pendant la session (barre) : nouveau débit sur-le-champ,
    /// ou flux relancé si le format, le 4:4:4 ou le transport changent.
    pub fn set_settings(&self, settings: StreamSettings) {
        self.send(Msg::Settings(settings));
    }

    /// Le choix « HDR » changé en session (barre, menu de l'icône ;
    /// docs/hdr.md) : la Station passe les écrans virtuels en HDR ou en SDR
    /// (`POST /api/stream/hdr`), puis l'image des écrans touchés est relancée
    /// (étape « Premières images ») ; rien ne change si aucun écran de
    /// l'appareil n'est HDR, ou si le HDR n'est pas possible. Sans effet pour
    /// un invité (son HDR suit son écran) ; l'ami d'un prêt a la barre d'un
    /// hôte. Un changement de profil ([`Self::set_settings`]) garde ce choix.
    pub fn set_hdr(&self, hdr: bool) {
        self.send(Msg::SetHdr(hdr));
    }

    /// « Connexion directe » allumée ou éteinte pendant la session : tout de
    /// suite, sans arrêter l'image (docs/connexion-directe.md).
    pub fn set_direct(&self, on: bool) {
        self.send(Msg::SetDirect(on));
    }

    /// L'écran de l'appareil `screen` (index dans [`Screens::list`] ; 0 pour
    /// une session à un écran) gagne ou perd le HDR (fenêtre glissée sur un
    /// écran SDR, téléviseur qui coupe le HDR) : l'image de cet écran repasse
    /// en SDR, puis en HDR quand il le redevient, sans message ; le choix
    /// « HDR » reste. `luminance` : les valeurs HDR de l'écran où l'image se
    /// trouve maintenant (`None` : par défaut), données à la Station avec le
    /// HDR (la fenêtre a pu passer sur un autre écran HDR) ; des valeurs
    /// changées seules les redonnent aussi à la Station.
    pub fn screen_hdr_changed(&self, screen: usize, hdr: bool, luminance: Option<HdrLuminance>) {
        self.send(Msg::ScreenHdr(screen, hdr, luminance));
    }

    /// Un écran au moins a été en HDR pendant la session (« HDR » de la
    /// dernière session, docs/link-ui.md, Statistiques).
    pub fn hdr_used(&self) -> bool {
        self.hdr_used.load(Ordering::Relaxed)
    }

    /// Plafond de débit le temps que la fenêtre est occultée ; `None` le retire.
    pub fn set_bitrate_cap(&self, cap: Option<u32>) {
        self.send(Msg::BitrateCap(cap));
    }

    /// PyroWave (docs/pyrowave.md, « Définition ramenée ») : le débit que
    /// l'app sait tenir vers l'ordinateur, en Mbit/s (`None` : inconnu) —
    /// vitesse du lien (Ethernet, Wi-Fi), ou débit mesuré. Une valeur stable :
    /// chaque changement qui change la définition refait l'écran virtuel.
    /// Donné de préférence juste après [`Self::start`] (lu au premier
    /// `prepare`) ; ensuite, la définition suit si elle doit changer. Il
    /// entre dans le plafond avec le « Débit maximal » de la Station et le
    /// débit réglé à la main ; sans effet hors PyroWave.
    pub fn set_link_mbps(&self, mbps: Option<u32>) {
        let v = mbps.unwrap_or(0);
        if self.link_mbps.swap(v, Ordering::Relaxed) != v {
            self.send(Msg::LinkMbps);
        }
    }

    /// L'app a figé l'image (arrière-plan, fenêtre cachée) : aucune image
    /// n'est montrée, et ce n'est pas une panne. La veille « aucune image en
    /// 4 s » attend le retour au lieu de relancer le flux puis de couper.
    pub fn set_hidden(&self, hidden: bool) {
        if self.hidden.swap(hidden, Ordering::Relaxed) != hidden {
            // Vu autrement, l'avis se confirme de nouveau.
            self.presence.warned(0);
        }
    }

    /// L'image n'est plus regardée (fenêtre cachée ou réduite, app en
    /// arrière-plan), puis l'est de nouveau (TRANS-40) : le débit est
    /// plafonné à [`background_bitrate`] de cet appareil (`device`), et
    /// l'image figée n'est pas une panne ([`Self::set_hidden`]) ; au retour,
    /// les deux sont rendus. Les touches tenues restent à relâcher par l'app
    /// (sa chaîne d'entrées). Une image encore montrée ailleurs (écran
    /// externe d'un iPhone) n'est pas en arrière-plan.
    pub fn set_background(&self, background: bool, device: Device) {
        self.set_hidden(background);
        self.set_bitrate_cap(background_cap(background, device));
    }

    /// Taille des images décodées par l'app : un changement en cours de flux
    /// dit que l'ordinateur a changé de mode (voir `decoded`).
    pub fn decoded_size(&self, width: u32, height: u32) {
        self.send(Msg::DecodedSize(width, height));
    }

    /// Sans écran virtuel : afficher un autre écran de l'ordinateur.
    pub fn pick_display(&self, id: u32) {
        self.send(Msg::PickDisplay(id));
    }

    /// L'écran de l'appareil a changé de mode : la console refait l'écran
    /// virtuel à ce mode, puis l'image repart dessus.
    pub fn set_mode(&self, mode: Mode) {
        self.send(Msg::SetMode(mode));
    }

    /// « Comme la fenêtre » : l'écran de l'ordinateur suit la fenêtre
    /// (docs/ecran-fenetre.md) ; `None` : il garde sa taille. Donné de
    /// préférence juste après [`Self::start`] (lu au premier `prepare`, qui
    /// réserve la plus grande taille), avec un seul écran (`custom_resolution`
    /// de [`Screens`]) et la taille de la fenêtre pour mode.
    pub fn follow(&self, ask: Option<FollowAsk>) {
        if std::mem::replace(&mut *self.follow.lock().unwrap(), ask) != ask {
            self.send(Msg::Follow);
        }
    }

    /// La zone de l'image dans la fenêtre, en pixels, à chaque changement.
    pub fn window_size(&self, width: u32, height: u32) {
        let size = Size { width, height };
        self.window.lock().unwrap().size = Some(size);
        self.send(Msg::Window(size));
    }

    /// La souris prend, puis lâche le bord de la fenêtre. Sans cet appel, la
    /// fin du geste se déduit d'une fenêtre qui ne bouge plus.
    pub fn window_dragging(&self, on: bool) {
        self.send(Msg::WindowDragging(on));
    }

    /// En plein écran, l'écran de l'ordinateur garde sa taille.
    pub fn window_full_screen(&self, on: bool) {
        self.window.lock().unwrap().full_screen = on;
        self.send(Msg::WindowFullScreen(on));
    }

    /// « Adapter l'écran » ([`FollowNotice::Offer`]), ou la réponse à
    /// [`FollowNotice::Question`].
    pub fn follow_answer(&self, yes: bool) {
        self.send(Msg::FollowAnswer(yes));
    }

    /// « Remettre » : la console remet le mode demandé au début de la session.
    pub fn restore_mode(&self) {
        self.send(Msg::RestoreMode);
    }

    /// Multi-écrans : les écrans de l'appareil ont changé (branché,
    /// débranché, disposition ou recopie changée) : la session se refait
    /// avec eux, sans revenir à l'accueil (sans effet si le plan est le
    /// même, ni sur une session ouverte par [`Self::start`]).
    pub fn set_screens(&self, screens: Screens) {
        self.send(Msg::SetScreens(screens));
    }

    /// Image `pts` reçue, décodée puis montrée (µs, horloge
    /// [`crate::latency::now_micros`]) : latence, et première image du flux.
    /// Multi-écrans : seulement pour l'écran principal.
    pub fn frame_displayed(&self, pts: u64, received: i64, decoded: i64, at: i64) {
        if !self.borrowed.shown() {
            self.has_image.store(true, Ordering::Relaxed);
        }
        self.presence.image_shown();
        self.latency.frame_displayed(pts, received, decoded, at);
    }

    pub fn latency(&self) -> Arc<LatencyTracker> {
        self.latency.clone()
    }

    /// Attend la fin du fil de session (console prévenue).
    pub fn wait(&self) {
        if let Some(t) = self.thread.lock().unwrap().take() {
            let _ = t.join();
        }
    }
}

/// Ce que devient un écran en plus que Kyber vient de fermer.
enum NearPause {
    /// Pas suspendu : fini, ou la liaison est perdue.
    None,
    /// Il était suspendu, et sa place l'attend.
    Back,
    /// La personne a arrêté pendant l'attente.
    Stopped,
}

/// Suspendu, l'app redemande à la Station à ce rythme.
const NEAR_PAUSE_ASK: Duration = Duration::from_millis(400);

/// Le spectateur d'un passage ne donne à l'app que son image.
struct LookPlatform {
    app: Arc<dyn Platform>,
    gate: Arc<crate::passage::Gate>,
    tx: Mutex<Sender<Msg>>,
    end: Mutex<Option<crate::near::End>>,
}

impl Platform for LookPlatform {
    fn window_handle(&self) -> WindowHandle {
        self.app.window_handle()
    }
    fn video_handler(&self) -> Arc<dyn PacketHandler> {
        self.gate.look()
    }
    fn audio_handler(&self) -> Option<Arc<dyn PacketHandler>> {
        None
    }
    fn input_pipeline(&self) -> Pipeline {
        unreachable!("un spectateur n'a pas de chaîne d'entrées")
    }
    fn on_display(&self, display: &Display) {
        self.app.on_display(display);
    }
    fn on_hdr(&self, hdr: &[bool]) {
        self.app.on_hdr(hdr);
    }
    fn on_near_end(&self, end: crate::near::End) {
        *self.end.lock().unwrap() = Some(end);
    }
    fn on_status(&self, status: &Status) {
        if let Status::Ended { .. } = status {
            let _ = self.tx.lock().unwrap().send(Msg::LookEnded(*self.end.lock().unwrap()));
        }
    }
}

/// `take` sans réponse se redemande : la session est peut-être déjà passée.
const TAKE_TRIES: u32 = 3;
const TAKE_WITHIN: Duration = Duration::from_secs(4);
/// La connexion d'hôte commence par une image clé : sans elle, redemandée à ce rythme.
const FIRST_KEYFRAME: Duration = Duration::from_millis(400);

struct Worker {
    params: SessionParams,
    platform: Arc<dyn Platform>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    latency: Arc<LatencyTracker>,
    has_image: Arc<AtomicBool>,
    /// Image figée par l'app ([`Session::set_hidden`]).
    hidden: Arc<AtomicBool>,
    console: Option<Arc<Console>>,
    client: Option<Arc<Client>>,
    prepared: Option<Prepared>,
    /// Mode demandé à la console (redemandé si l'écran virtuel disparaît ;
    /// change avec l'adaptation à l'écran de l'appareil).
    requested: Mode,
    /// Mode de l'écran de la session (obtenu de la console, puis suivi quand
    /// l'ordinateur en change) : pour le débit et l'étiquette de la barre.
    stream_mode: Mode,
    displays: Vec<Display>,
    streaming: Option<Display>,
    last_shown: Option<Display>,
    /// Chaîne d'entrées de l'image en cours (relâchement général à la fin).
    pipeline: Option<Pipeline>,
    /// Attente que Kyber n'annonce plus que l'écran virtuel.
    wait_until: Option<Instant>,
    /// Démarrage de l'image prévu (relance).
    start_at: Option<Instant>,
    retries: u32,
    /// Relances faute d'image d'affilée (une image montrée remet le compte à
    /// zéro, `watch_image`).
    no_image: u32,
    /// Dernier écran redemandé parce que la console le disait parti.
    last_restore: Option<Instant>,
    /// Profil et règle de mode annoncés par le signal de vie (ils peuvent changer en session).
    profile_label: Arc<Mutex<(String, String)>>,
    last_retry: Option<Instant>,
    /// Débit redescendu par écran (Mbit/s) après une image refusée au
    /// départ (docs/profil-auto.md, « L'encodeur de l'ordinateur »).
    encoder_step: Option<u32>,
    /// `encoder_step` à dire à l'app dès la première image (`Notice::EncoderCeiling`).
    ceiling_pending: bool,
    reconnected_at: Option<Instant>,
    restored_after_reconnect: bool,
    ending: bool,
    last_latency: Arc<Mutex<Option<f64>>>,
    device_id: String,
    alive: Arc<AtomicBool>,
    /// Repli de cette session : 1 = débit plafonné, 2 = 4:2:0 en plus ; et
    /// celui du flux en cours (Kyber relance l'ancien après une reconnexion).
    fallback: u8,
    streaming_fallback: u8,
    /// Première image attendue jusqu'à cet instant.
    image_deadline: Option<Instant>,
    last_stall_restart: Option<Instant>,
    /// Image clé demandée (première demande, dernière demande).
    keyframe: Option<(Instant, Instant)>,
    /// Taille de l'écran de l'ordinateur dans le repère des entrées, celle des
    /// dernières images décodées, et celle que la liste de Kyber donne à l'écran.
    host_size: (u32, u32),
    frame_size: Option<(u32, u32)>,
    list_size: (u32, u32),
    bitrate_cap: Option<u32>,
    /// Débit automatique (docs/debit-automatique.md) : part du débit du
    /// profil que le réseau laisse passer.
    adaptive: AdaptiveBitrate,
    /// Réparation des images comptée dans le débit demandé (canal de retour,
    /// docs/canal-de-retour.md), rapportée à l'image ; `None` sans canal.
    repair: Option<f64>,
    /// La même, seconde par seconde : le débit n'est redemandé que quand il
    /// bouge assez.
    repair_share: RepairShare,
    /// PyroWave : secondes chargées d'affilée, et l'avis déjà donné.
    pyrowave_strain: u8,
    pyrowave_strain_told: bool,
    /// Écran choisi dans la barre, tant qu'il existe.
    picked: Option<u32>,
    /// « Remettre W × H » proposé en ce moment.
    restore_offer: Option<Mode>,
    last_mode_restore: Option<Instant>,
    /// Après « Remettre » : la proposition revient si rien n'a changé.
    mode_restore_until: Option<Instant>,
    mode_restoring: bool,
    /// Écran virtuel en cours de recréation à un autre mode.
    adapting: bool,
    /// Capsule à montrer au prochain démarrage de l'image.
    pending_notice: Option<Notice>,
    relaunched: bool,
    /// Admin a répondu à `prepare` pendant cette tentative.
    prepared_ok: bool,
    /// Le titre est parti avec un premier `prepare` accepté.
    title_asked: bool,
    last_title: Option<crate::titles::Progress>,
    /// Admin a demandé la fin de la session (signal de vie).
    end_requested: bool,
    /// La Station a été redémarrée pour cette connexion (une fois au plus).
    station_restarted: bool,
    /// Fin déjà dite à Admin avant le redémarrage de la Station, quand la
    /// session s'arrête là (refus, retard, annulation).
    end_report: Option<EndReport>,
    /// Multi-écrans : les écrans de l'appareil (`None` : session à un écran,
    /// API d'avant) et les écrans virtuels à demander (le principal en
    /// premier ; `screens` n'est envoyé qu'à partir de deux).
    screens: Option<Screens>,
    plan: Vec<PlannedScreen>,
    /// Écrans en place d'après la Station : écran de l'appareil, mode et
    /// position (vide : Station à un écran, ou pas de multi-écrans).
    targets: Vec<(usize, ScreenMode)>,
    /// Écrans du flux en cours (principal en premier) et leurs premières données.
    streams: Vec<StreamScreen>,
    first_data: Vec<Arc<AtomicBool>>,
    /// Pertes de l'image d'une session à un écran (docs/reprise-apres-perte.md) :
    /// la reprise sans image clé part de la dernière image reçue avant elles.
    stream_loss: Option<Arc<StreamLoss>>,
    /// Le son et l'image en cours, s'ils vivent encore ([`Worker::watch_streams`]).
    lives: Lives,
    keyframe_held_logged: bool,
    /// Écrans de l'appareil arrivés pendant une adaptation.
    pending_screens: Option<Screens>,
    /// Mode d'une session à un écran (« Cet écran ») : `params.mode`, puis
    /// celui d'une adaptation ; repris quand le plan revient à un écran.
    single_mode: Mode,
    /// La Station a préparé la session sans écran virtuel, ou sans `screens`
    /// (Station à un écran) : un seul écran, « Cet écran », pour toute la
    /// session (le plan reste vide, même si le profil ou les écrans changent).
    station_single: bool,
    /// Une session refaite demandée pendant une préparation en cours
    /// (adaptation ou autre session refaite) : lancée à sa fin ; et si Kyber
    /// devra être reconnecté.
    pending_replan: Option<bool>,
    /// Écrans de l'appareil retirés en session : muets (ils restent « non
    /// créés » pour la plateforme), ou refusés par Kyber au démarrage.
    excluded: Vec<usize>,
    muted: Vec<usize>,
    /// Nouvel essai avec l'écran principal seul déjà fait (refus de Kyber).
    primary_only_tried: bool,
    /// Kyber à reconnecter une fois la Station préparée (après son refus).
    reconnect_after_prepare: bool,
    /// Quand regarder si un écran secondaire est resté muet.
    mute_check_at: Option<Instant>,
    /// Plusieurs ordinateurs : état « active » et « son coupé » de la session.
    focus: Arc<FocusState>,
    /// KyberNow Share : l'invité (`None` : session d'hôte), son rôle en
    /// cours, la fin que le partage a décidée, ce qui lui a été refusé.
    guest: Option<GuestParams>,
    share_role: ShareRole,
    share_end: Option<(ShareEnd, String)>,
    refused: Mutex<HashSet<HostOnly>>,
    /// L'image en cours a une chaîne d'entrées (un spectateur n'en a pas).
    stream_input: bool,
    /// Invité reconnecté à Kyber pour un autre écran du partage : l'arrêt
    /// demandé par le cœur lui-même n'est pas une coupure.
    share_reconnecting: bool,
    /// Le dernier renouvellement de la session de Kyber (`renew_session`) :
    /// voir [`Worker::renew_kyber`].
    kyber_renewed_at: Option<Instant>,
    /// Par le relais : le tunnel (tenu toute la session), le dernier chemin
    /// dit à la plateforme et quand le regarder de nouveau.
    relay_tunnel: Option<crate::relay::RelayTunnel>,
    /// La connexion directe hors de chez soi, tenue tant que la session dure.
    direct: Option<Arc<crate::direct::Pilot>>,
    direct_said: Option<crate::direct::DirectState>,
    direct_notices: crate::direct::Notices,
    /// Le point d'écoute de Kyber de cette session dans ce tunnel, tenu tant qu'elle dure.
    relay_kyber: Option<Arc<kybernow_tunnel::LocalListener>>,
    last_route: Option<crate::relay::RouteInfo>,
    /// L'image passe en direct, au dernier regard.
    in_direct: bool,
    /// Le chemin vient de changer : la seconde en cours est à cheval.
    path_moved: bool,
    route_check_at: Option<Instant>,
    /// L'image que l'invité reçoit, d'après la Station.
    share_image: Option<ShareImage>,
    /// Changements de qualité demandés (le dernier gagne).
    quality_asked: Arc<std::sync::atomic::AtomicU64>,
    /// Session d'hôte : le partage du dernier signe de vie.
    last_share: Option<ShareState>,
    /// Session d'hôte : la vue du prêt du dernier signe de vie.
    last_lend: Option<crate::lend::LendView>,
    /// L'enregistrement, tel que le dit le dernier signe de vie.
    last_recording: Option<crate::recording::RecordingState>,
    /// Session d'emprunt : la réponse de `borrow` (jeton de Kyber à jour).
    borrow: Option<crate::lend::Borrowed>,
    /// Cet appareil est un écran de l'ordinateur, et pourquoi c'est fini.
    near: Option<crate::near::Opened>,
    near_end: Option<crate::near::End>,
    /// L'écran en plus est suspendu : fermer Kyber ne le retire pas.
    near_waits: bool,
    /// Il revient : l'app reste sur « Reconnexion » jusqu'à son image.
    quiet_start: bool,
    /// Le spectateur d'un passage, jusqu'à l'image de la connexion d'hôte.
    look: Option<crate::passage::Look>,
    borrowed: Arc<crate::passage::Borrowed>,
    /// Annulé pendant que la session passait : elle ne finit pas avec nous.
    leaves_it: bool,
    /// Après un passage : l'écran prendra la taille de cet appareil.
    fits: bool,
    /// Écoute « la session est partie ailleurs » ([`crate::near::listen`]).
    ear: Option<Arc<crate::near::Ear>>,
    /// Le préavis en cours, la fin dite par le prêt (et son texte), et si
    /// l'ami rend l'ordinateur.
    lend_notice: Option<crate::lend::LendNotice>,
    lend_end: Option<(crate::lend::LendEnd, String)>,
    giving_back: bool,
    /// HDR (docs/hdr.md) : ce que la Station annonce (`GET /api/stream/info`,
    /// lu au début d'une session d'hôte quand un écran de l'appareil est HDR).
    station_hdr: Option<crate::console::HdrInfo>,
    /// PyroWave (docs/pyrowave.md) : la Station le propose (`info.pyrowave.available`,
    /// lu au début d'une session d'hôte quand il peut servir).
    station_pyrowave: bool,
    /// PyroWave : le décodeur de l'app ne s'ouvre pas sur cet appareil
    /// ([`Session::pyrowave_failed`]) : le format de repli pour le reste de
    /// la session.
    pyrowave_failed: bool,
    /// Ce qu'il faut au décodeur de l'appareil ([`Session::decoder_fallback`]).
    decoder_fallback: crate::decoder::Fallback,
    /// Les images de ce flux arrivent, c'est le décodeur de l'appareil qui
    /// n'en montre pas ; `true` : il a pourtant déjà affiché ce format. `None`
    /// à chaque nouveau flux : la Station peut être en faute sur celui-là.
    decoder_trouble: Option<bool>,
    /// L'avis du repli, montré avec la première image.
    decoder_notice: Option<String>,
    /// PyroWave : « Débit maximal » de la Station (`info.pyrowave.max_mbps`).
    station_pyrowave_max: Option<u32>,
    /// PyroWave : débit du lien donné par l'app (0 : inconnu), partagé avec
    /// [`Session`].
    /// « Comme la fenêtre » : ce que l'app demande ([`Session::follow`]).
    follow_ask: Arc<Mutex<Option<FollowAsk>>>,
    window: Arc<Mutex<WindowSeen>>,
    follow: Option<Follow>,
    /// Le changement en cours est celui de la fenêtre.
    following: bool,
    follow_checking: bool,
    /// Ce changement refait l'écran.
    rebuilding: bool,
    /// L'écran reprend sa taille d'avant, après un échec.
    follow_back: bool,
    /// La définition choisie par la personne, pas encore demandée ([`Self::adapt`]).
    pending_mode: Option<Mode>,
    /// Taille que Kyber doit annoncer avant que l'image reparte.
    size_awaited: Option<((u32, u32), Instant)>,
    link_mbps: Arc<AtomicU32>,
    /// Regarder : l'écran regardé ([`Session::watch_display`]).
    watch_display: Arc<AtomicU32>,
    /// Le clavier de l'appareil (docs/clavier-automatique.md), partagé avec [`Session`].
    keyboard: Arc<crate::keyboard::KeyboardLink>,
    /// L'écran en plus de l'ordinateur ([`Session::set_extra_display`]).
    extra_display: Arc<AtomicU32>,
    presence: Arc<crate::input::Presence>,
    /// « Vous êtes toujours là ? » est à l'écran.
    idle_notice: bool,
    /// La Station ferme la session faute d'activité.
    idle_end: Option<IdleEnd>,
    /// Le micro de l'appareil, partagé avec [`Session`].
    microphone: Arc<crate::micro::Microphone>,
    /// PyroWave : la définition ramenée en place (docs/pyrowave.md).
    lowered: Option<crate::pyrowave::Lowered>,
    /// Une adaptation pour la définition ramenée est en cours : pas d'avis
    /// « Écran virtuel » à sa fin (l'avis de la définition suffit).
    refitting: bool,
    /// HDR obtenu de la Station, par écran de l'appareil (index dans
    /// [`Screens::list`], 0 pour une session à un écran), et les valeurs HDR
    /// données avec lui.
    hdr_obtained: Vec<bool>,
    hdr_luminance: Vec<Option<HdrLuminance>>,
    /// HDR de chaque écran du flux en cours (dans l'ordre de `streams`), et le
    /// format qui l'accompagne.
    stream_hdr: Vec<bool>,
    stream_format: Option<(Codec, bool)>,
    /// Avis « L'ordinateur n'a pas pu passer en HDR » déjà donné.
    hdr_noticed: bool,
    /// Demandes `POST /api/stream/hdr` : la dernière seule compte.
    hdr_asked: u64,
    /// Un changement de HDR attend la fin d'une préparation en cours.
    hdr_pending: bool,
    /// Un écran au moins a été en HDR pendant la session.
    hdr_used: Arc<AtomicBool>,
    /// La caméra de l'appareil (docs/webcam.md).
    camera: Arc<crate::camera::CameraLink>,
    /// « Stylet : Pression / Souris », partagé avec [`Session`].
    pen: Arc<crate::input::pen::PenSwitch>,
    /// « Manette vue par les jeux », partagé avec [`Session`].
    pads: Arc<crate::input::pad_view::PadSwitch>,
    /// La fin a été demandée pendant un appel de la mise en route
    /// ([`Worker::step`]) : la tentative s'arrête sans échec.
    cancelled: bool,
    /// Numéro du dernier appel de la mise en route.
    step_seq: u64,
    /// L'appel de la mise en route abandonné (annulé, ou sans réponse dans son
    /// délai), qui finit seul : la fin dite à Admin l'attend, sur un fil à part.
    inflight: Option<JoinHandle<()>>,
    /// Préparations lancées en cours de session (adaptation, écrans, retour
    /// du mode) : la fin dite à Admin les attend aussi (COEUR-13).
    prepares: Vec<JoinHandle<()>>,
    /// Numéro de la dernière préparation de cette session ([`prepare_started`]) ;
    /// 0 avant la première.
    prepare_no: u64,
}

/// Kyber prévenu de la fin (`disconnect_and_stop`), `within` au plus :
/// kyclient attend sans délai que sa boucle traite l'ordre, et elle peut
/// être prise par une connexion qui ne répond pas. Au-delà, la fin
/// continue ; le fil d'appel garde le client jusqu'à sa réponse.
fn stop_kyber(client: Arc<Client>, within: Duration) {
    let (tx, rx) = mpsc::channel();
    let spawned = std::thread::Builder::new().name("kybernow-kyber-stop".into()).spawn(move || {
        let _ = client.disconnect_and_stop(true);
        let _ = tx.send(());
    });
    if let Err(e) = spawned {
        warn!("Kyber : fil de fin refusé ({e})");
        return;
    }
    if rx.recv_timeout(within).is_err() {
        warn!("Kyber : pas de réponse à la fin en {} s, la session finit sans lui", within.as_secs());
    }
}

/// Raison d'une fin de session, dans la langue de l'app (montrée à l'utilisateur).
fn t(key: &str, params: &[(&str, &str)]) -> String {
    i18n::tr(i18n::current(), key, params)
}

fn usable(d: &Display) -> bool {
    d.width > 0 && d.height > 0
}

/// Le fil de session a paniqué (COEUR-12) : `run` ne finit pas, mais le
/// `Worker` est lâché pendant le déroulement. Les fils de fond (signal de vie,
/// premier plan) s'arrêtent, et la fin est dite à Admin sur un fil à part,
/// pour que le PC ne garde pas son écran virtuel jusqu'à l'expiration du
/// signal de vie. Une fin normale (`finish`, `release`) a déjà tout fait.
impl Drop for Worker {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Relaxed);
        if !std::thread::panicking() || self.ending || self.visitor() {
            return;
        }
        let Some(console) = self.console.clone() else { return };
        let device_id = self.device_id.clone();
        let label = self.focus.label().clone();
        let spawned = std::thread::Builder::new().name("kybernow-end".into()).spawn(move || {
            journal::enter(label);
            match console.end(&device_id, None) {
                Ok(_) => info!("fin dite à Admin après une erreur interne de la session"),
                Err(e) => warn!("fin de session, après une erreur interne : {}", e.text(Lang::Fr)),
            }
        });
        if let Err(e) = spawned {
            warn!("fin de session : fil refusé ({e})");
        }
    }
}

impl Worker {
    #[allow(clippy::too_many_arguments)]
    fn new(
        params: SessionParams,
        screens: Option<Screens>,
        platform: Arc<dyn Platform>,
        tx: Sender<Msg>,
        rx: Receiver<Msg>,
        latency: Arc<LatencyTracker>,
        has_image: Arc<AtomicBool>,
        hidden: Arc<AtomicBool>,
        focus: Arc<FocusState>,
    ) -> Self {
        let profile_label = Arc::new(Mutex::new((params.settings.label().to_string(), params.settings.mode_policy().to_string())));
        let guest = match &params.role {
            SessionRole::Guest(g) => Some((**g).clone()),
            _ => None,
        };
        let borrow = match &params.role {
            SessionRole::Borrower(b) => Some(b.borrowed.clone()),
            _ => None,
        };
        let near = match &params.role {
            SessionRole::Near(o) => Some((**o).clone()),
            _ => None,
        };
        let share_role = guest.as_ref().map(|g| g.joined.role).unwrap_or_default();
        if guest.is_some() {
            // Un invité n'a d'entrées que selon son rôle, jamais le presse-papiers.
            focus.set_rights(share_role.rights());
        }
        if borrow.is_some() {
            // L'ami qui emprunte : clavier, souris et manettes (rôle `player_kbm`
            // de Kyber), jamais le presse-papiers.
            focus.set_rights(ShareRole::PlayerKbm.rights());
        }
        if near.is_some() {
            focus.set_rights(ShareRole::Kbm.rights());
        }
        // Un invité : l'écran du partage, jamais de plan ; un emprunt : l'écran
        // virtuel fait pour lui.
        let plan = match (&screens, &guest, &borrow) {
            (Some(s), None, None) if near.is_none() => wanted_plan(s, &params, &[]),
            _ => Vec::new(),
        };
        // Le mode de l'écran principal, d'après le plan.
        let mode = plan.first().map_or(params.mode, |p| p.mode);
        let single_mode = params.mode;
        let pads = Arc::new(crate::input::pad_view::PadSwitch::default());
        pads.set_fallback(params.gamepad_xbox360);
        if let Some(view) = params.pad_view {
            pads.set(view);
        }
        Worker {
            requested: mode,
            stream_mode: mode,
            device_id: params.device.id.clone(),
            params,
            platform,
            tx,
            rx,
            latency,
            has_image,
            hidden,
            console: None,
            client: None,
            prepared: None,
            displays: Vec::new(),
            streaming: None,
            last_shown: None,
            pipeline: None,
            wait_until: None,
            start_at: None,
            retries: 0,
            encoder_step: None,
            ceiling_pending: false,
            no_image: 0,
            last_restore: None,
            profile_label,
            last_retry: None,
            reconnected_at: None,
            restored_after_reconnect: false,
            ending: false,
            last_latency: Arc::new(Mutex::new(None)),
            alive: Arc::new(AtomicBool::new(true)),
            fallback: 0,
            streaming_fallback: 0,
            image_deadline: None,
            last_stall_restart: None,
            keyframe: None,
            host_size: (0, 0),
            frame_size: None,
            list_size: (0, 0),
            bitrate_cap: None,
            adaptive: AdaptiveBitrate::new(),
            repair: None,
            repair_share: RepairShare::default(),
            pyrowave_strain: 0,
            pyrowave_strain_told: false,
            picked: None,
            restore_offer: None,
            last_mode_restore: None,
            mode_restore_until: None,
            mode_restoring: false,
            adapting: false,
            pending_notice: None,
            relaunched: false,
            prepared_ok: false,
            title_asked: false,
            last_title: None,
            end_requested: false,
            station_restarted: false,
            end_report: None,
            screens,
            plan,
            targets: Vec::new(),
            streams: Vec::new(),
            first_data: Vec::new(),
            stream_loss: None,
            lives: Lives::default(),
            keyframe_held_logged: false,
            pending_screens: None,
            single_mode,
            station_single: guest.is_some() || near.is_some(),
            pending_replan: None,
            excluded: Vec::new(),
            muted: Vec::new(),
            primary_only_tried: false,
            reconnect_after_prepare: false,
            mute_check_at: None,
            focus,
            share_role,
            share_end: None,
            refused: Mutex::new(HashSet::new()),
            stream_input: false,
            share_reconnecting: false,
            kyber_renewed_at: None,
            relay_tunnel: None,
            direct: None,
            direct_said: None,
            direct_notices: Default::default(),
            relay_kyber: None,
            last_route: None,
            in_direct: false,
            path_moved: false,
            route_check_at: None,
            share_image: None,
            quality_asked: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            last_share: None,
            last_lend: None,
            last_recording: None,
            borrow,
            near,
            near_end: None,
            near_waits: false,
            look: None,
            borrowed: Arc::default(),
            leaves_it: false,
            fits: false,
            ear: None,
            quiet_start: false,
            lend_notice: None,
            lend_end: None,
            giving_back: false,
            guest,
            station_hdr: None,
            station_pyrowave: false,
            pyrowave_failed: false,
            decoder_fallback: crate::decoder::Fallback::default(),
            decoder_trouble: None,
            decoder_notice: None,
            station_pyrowave_max: None,
            link_mbps: Arc::new(AtomicU32::new(0)),
            follow_ask: Arc::default(),
            window: Arc::default(),
            follow: None,
            following: false,
            follow_checking: false,
            rebuilding: false,
            follow_back: false,
            pending_mode: None,
            size_awaited: None,
            watch_display: Arc::new(AtomicU32::new(0)),
            microphone: crate::micro::Microphone::new(),
            keyboard: crate::keyboard::KeyboardLink::new(),
            extra_display: Arc::default(),
            presence: crate::input::Presence::new(Arc::new(crate::input::MonotonicClock::new())),
            idle_notice: false,
            idle_end: None,
            lowered: None,
            refitting: false,
            hdr_obtained: Vec::new(),
            hdr_luminance: Vec::new(),
            stream_hdr: Vec::new(),
            stream_format: None,
            hdr_noticed: false,
            hdr_asked: 0,
            hdr_pending: false,
            hdr_used: Arc::new(AtomicBool::new(false)),
            camera: Arc::new(crate::camera::CameraLink::new()),
            pen: Arc::default(),
            pads,
            cancelled: false,
            step_seq: 0,
            inflight: None,
            prepares: Vec::new(),
            prepare_no: 0,
        }
    }

    fn run(mut self) {
        let mut failure = self.attempt();
        while failure.is_some() {
            match self.near_pause() {
                NearPause::Back => failure = self.attempt(),
                NearPause::Stopped => failure = None,
                NearPause::None => break,
            }
        }
        let failure = match failure {
            Some(f) if self.restart_wanted(&f) => self.last_resort(f),
            other => other,
        };
        let failure = failure.map(|f| self.share_reason(f)).map(|f| self.lend_reason(f)).and_then(|f| self.near_reason(f));
        if let Some(Failure { text, relay: Some(e), .. }) = &failure {
            self.platform.on_relay_error(e, text);
        }
        // La caméra s'éteint avec la session.
        self.camera.stop();
        self.camera_offer(None);
        self.microphone.set_uplink(None, false);
        self.finish(failure.map(|f| f.text));
    }

    /// Le relais ne sert pas : l'échec typé, avec le nom de l'ordinateur
    /// (celui de la session, ou, pour un invité, celui que donne le partage).
    fn relay_failure(&self, error: crate::relay::RelayError) -> Failure {
        let mut name = self.focus.label().name();
        if name.trim().is_empty() {
            name = self.guest.as_ref().map(|g| g.joined.computer.clone()).or_else(|| self.borrow.as_ref().map(|b| b.computer.clone())).unwrap_or_default();
        }
        Failure::relay(error, &name)
    }

    /// Une erreur d'Admin pendant la mise en route : par le relais, l'échec
    /// typé (accès coupé, ordinateur absent, relais muet) ; sinon son texte.
    fn console_failure(&self, error: ConsoleError) -> Failure {
        match error {
            ConsoleError::Relay(e) => self.relay_failure(e),
            other => other.to_string().into(),
        }
    }

    /// Session d'invité qui échoue sans que le partage l'ait dit (Kyber coupé
    /// par Admin quand l'hôte retire l'invité ou arrête le partage, avant le
    /// signe de vie suivant) : la Station est interrogée une fois, vite ; si
    /// c'est le partage qui a fini, sa raison remplace celle de Kyber.
    fn share_reason(&mut self, f: Failure) -> Failure {
        if self.share_end.is_some() {
            return f;
        }
        let (Some(g), Some(console)) = (self.guest.clone(), self.console.clone()) else { return f };
        let end = match console.share_beat_within(&g.joined.guest, &g.joined.secret, None, Duration::from_secs(3)) {
            Ok(b) => {
                self.on_idle_reply(b.idle);
                b.end
            }
            Err(ConsoleError::Http { status, .. }) => share_gone(status),
            Err(_) => None,
        };
        match end {
            Some(end) => {
                info!("la session finit par le partage ({})", f.text);
                self.share_ended(end)
            }
            None => f,
        }
    }

    /// Une tentative de connexion : préparation, Kyber, puis la session
    /// jusqu'à sa fin ; `None` : fin voulue (app, Admin).
    fn attempt(&mut self) -> Option<Failure> {
        let failure = match self.open() {
            Ok(()) => self.event_loop(),
            Err(e) => Some(e),
        };
        // Annulée pendant un appel de la mise en route : une fin voulue.
        if self.cancelled { None } else { failure }
    }

    /// Un appel bloquant de la mise en route (Admin, relais) sur un fil à
    /// part, pendant que le fil de la session reste à l'écoute de son canal :
    /// « Annuler » (`Msg::Stop`) coupe l'attente tout de suite, et sans réponse
    /// dans `within`, l'appel est abandonné ([`Cut::Late`]). L'appel abandonné
    /// finit seul, dans ses propres délais ; la fin dite à Admin l'attend
    /// ([`Self::release`]). Les autres messages arrivés pendant l'attente sont
    /// rendus au canal, dans leur ordre.
    fn step<T: Send + 'static>(&mut self, what: &str, within: Duration, call: impl FnOnce() -> T + Send + 'static) -> Result<T, Cut> {
        if self.cancelled {
            return Err(Cut::Cancelled);
        }
        self.step_seq += 1;
        let n = self.step_seq;
        let slot = Arc::new(Mutex::new(None));
        let (out, tx, label) = (slot.clone(), self.tx.clone(), self.focus.label().clone());
        let handle = std::thread::Builder::new()
            .name("kybernow-step".into())
            .spawn(move || {
                journal::enter(label);
                let value = call();
                *out.lock().unwrap() = Some(value);
                let _ = tx.send(Msg::StepDone(n));
            })
            .expect("fil d'appel de la mise en route");
        let until = Instant::now() + within;
        let mut held = Vec::new();
        let result = loop {
            match self.rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(Msg::StepDone(m)) if m == n => {
                    let _ = handle.join();
                    match slot.lock().unwrap().take() {
                        Some(value) => break Ok(value),
                        None => break Err(Cut::Late(within.as_secs())),
                    }
                }
                // La réponse tardive d'un appel déjà abandonné.
                Ok(Msg::StepDone(_)) => {}
                Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => {
                    info!("{what} : annulé pendant l'attente");
                    self.cancelled = true;
                    self.inflight = Some(handle);
                    break Err(Cut::Cancelled);
                }
                Ok(msg) => held.push(msg),
                Err(RecvTimeoutError::Timeout) => {
                    warn!("{what} : pas de réponse en {} s, abandonné", within.as_secs());
                    self.inflight = Some(handle);
                    break Err(Cut::Late(within.as_secs()));
                }
            }
        };
        for msg in held {
            let _ = self.tx.send(msg);
        }
        result
    }

    /// Un appel coupé : l'échec à dire (rien ne s'affiche pour une annulation,
    /// la tentative finissant sans échec, voir [`Self::attempt`]).
    fn cut_failure(&self, cut: Cut) -> Failure {
        match cut {
            Cut::Cancelled => String::from("annulée").into(),
            Cut::Late(seconds) => t("session.admin_silent", &[("seconds", &seconds.to_string())]).into(),
        }
    }

    /// KyberNow Share : vrai pour une session d'hôte ; pour un invité,
    /// l'action est fermée (et notée) : il ne change jamais l'ordinateur.
    fn host_only(&self, action: HostOnly) -> bool {
        if !self.visitor() {
            return true;
        }
        if self.refused.lock().unwrap().insert(action) {
            info!("{} : {action:?} jamais demandé à l'ordinateur", if self.borrow.is_some() { "emprunt" } else if self.near.is_some() { "écran en plus" } else { "invité" });
        }
        false
    }

    /// Un invité du partage, ou l'ami qui emprunte : ni `prepare`, ni signe
    /// de vie d'hôte, ni changement de l'ordinateur, ni redémarrage.
    fn visitor(&self) -> bool {
        self.guest.is_some() || self.borrow.is_some() || self.near.is_some()
    }

    /// Le spectateur d'un passage : l'image, et rien d'autre.
    fn looks(&self) -> bool {
        self.near.as_ref().is_some_and(crate::near::Opened::looks)
    }

    /// L'image demande une chaîne d'entrées : un hôte, ou un invité joueur
    /// (un spectateur n'en a aucune).
    fn wants_input(&self) -> bool {
        !self.looks() && (self.guest.is_none() || self.share_role.plays())
    }

    /// Le presse-papiers partagé, jamais pour un invité.
    fn input_clipboard(&self) -> bool {
        self.params.clipboard && !self.visitor()
    }

    /// Un invité venu regarder avec son compte ([`crate::share::watch`]).
    fn watching(&self) -> bool {
        self.guest.as_ref().is_some_and(|g| g.joined.watch.is_some())
    }

    /// {hôte} des textes du partage.
    fn share_host(&self) -> String {
        self.guest.as_ref().map(|g| g.joined.host_name().to_string()).unwrap_or_default()
    }

    /// Le partage finit la session d'un invité : la raison (texte de link-ui).
    fn share_ended(&mut self, end: ShareEnd) -> Failure {
        // Qui regarde : « {hôte} vous a retiré. » (docs/link-ui.md, « Regarder, fin et refus »).
        let text = match end {
            ShareEnd::Idle => self.idle_ended().text(i18n::current()),
            _ if self.watching() => end.text_watching(i18n::current(), &self.share_host()),
            _ => end.text(i18n::current(), &self.share_host()),
        };
        info!("partage : {}", end.text(Lang::Fr, &self.share_host()));
        self.share_end = Some((end, text.clone()));
        text.into()
    }

    fn restart_wanted(&self, f: &Failure) -> bool {
        restart_wanted(
            f.cause,
            Attempt {
                enabled: self.params.recovery.restart_station && !self.visitor(),
                prepared: self.prepared_ok,
                shown: self.shown(),
                end_requested: self.end_requested,
                restarted: self.station_restarted,
            },
        )
    }

    /// Une image a été montrée pendant cette connexion : la session est établie.
    fn shown(&self) -> bool {
        self.latency.any_displayed() || self.has_image.load(Ordering::Relaxed)
    }

    /// Dernier recours de la connexion ([`Recovery::restart_station`]) : la
    /// tentative est close chez Admin (sinon il compterait cet appareil comme
    /// en session et refuserait), la Station redémarrée et attendue, puis la
    /// session refaite depuis le début (écran virtuel recréé), une fois.
    fn last_resort(&mut self, first: Failure) -> Option<Failure> {
        if !self.host_only(HostOnly::StationRestart) {
            return Some(first);
        }
        warn!("connexion sans issue ({}) : redémarrage de la Station en dernier recours", first.text);
        self.station_restarted = true;
        let Some((report, answered)) = self.release(true) else { return Some(first) };
        self.end_report = Some(report);
        if !answered {
            warn!("Admin ne répond plus : la Station n'est pas redémarrée");
            return Some(first);
        }
        // Annulé entre-temps : rien n'est redémarré.
        if self.stop_requested(Duration::ZERO) {
            return None;
        }
        let console = self.console.clone().expect("console");
        let device_id = self.device_id.clone();
        let platform = self.platform.clone();
        let restarting = || {
            info!("session : {:?}", Status::StationRestarting);
            platform.on_status(&Status::StationRestarting);
        };
        match repair(&*console, &device_id, STATION_POLL, STATION_BACK_WITHIN, restarting, |d| self.stop_requested(d)) {
            Repair::Refused(e) => {
                warn!("la Station n'est pas redémarrée : {}", e.text(Lang::Fr));
                Some(first)
            }
            Repair::Cancelled => None,
            Repair::Late => {
                warn!("la Station n'est pas revenue en {} s", STATION_BACK_WITHIN.as_secs());
                Some(t("session.station_not_back", &[]).into())
            }
            Repair::Back => {
                info!("la Station est revenue : la connexion reprend du début");
                self.renew();
                let failure = self.attempt()?;
                // Établie puis perdue plus tard : la raison telle quelle.
                Some(if self.shown() { failure } else { after_restart(failure) })
            }
        }
    }

    /// Attend au plus `wait` une demande de fin pendant le dernier recours
    /// (`Duration::ZERO` : seulement ce qui est déjà arrivé). Le reste de la
    /// tentative close est écarté ; les réglages, le HDR, les écrans et le
    /// mode changés entre-temps sont gardés pour la suivante.
    fn stop_requested(&mut self, wait: Duration) -> bool {
        let until = Instant::now() + wait;
        loop {
            match self.rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => return true,
                Ok(Msg::Beat(r)) if r.end => {
                    self.end_requested = true;
                    return true;
                }
                Ok(Msg::Settings(s)) => self.params.settings = s,
                Ok(Msg::OpenTitle(id)) => self.ask_title(id),
                Ok(Msg::TitleAsked(progress)) => self.title_changed(progress),
                Ok(Msg::BitrateCap(cap)) => self.bitrate_cap = cap,
                // L'état que reprend la tentative suivante (`renew` clone
                // `params` et `screens`) : HDR, écrans, mode (COEUR-14). Un
                // écran de Kyber choisi ne vaut que pour la connexion close.
                Ok(Msg::SetHdr(hdr)) if self.guest.is_none() => self.params.settings.hdr = hdr,
                Ok(Msg::SetDirect(on)) => self.params.direct = on,
                Ok(Msg::ScreenHdr(screen, hdr, luminance)) => match self.screens.as_mut() {
                    Some(list) => {
                        if let Some(d) = list.list.get_mut(screen) {
                            d.hdr = hdr;
                            d.luminance = luminance;
                        }
                    }
                    None => {
                        self.params.screen_hdr = hdr;
                        self.params.screen_luminance = luminance;
                    }
                },
                Ok(Msg::SetScreens(screens)) if self.multi() => self.screens = Some(screens),
                Ok(Msg::SetMode(mode)) if self.plan.is_empty() => self.params.mode = mode,
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => return false,
            }
        }
    }

    /// Nouvelle tentative après le retour de la Station : tout ce qui tenait
    /// à la précédente repart de zéro (mêmes paramètres, plateforme, canal,
    /// mesures ; plafond de débit de la fenêtre gardé).
    fn renew(&mut self) {
        // Le micro et la caméra sont ceux que tient `Session` (et l'app) :
        // gardés d'une tentative à l'autre (COEUR-04), leur flux montant
        // retiré (la nouvelle image en donnera un neuf).
        self.camera_offer(None);
        self.microphone.set_uplink(None, false);
        // La tentative close a déjà tout rendu (`release`).
        self.ending = true;
        let rx = std::mem::replace(&mut self.rx, mpsc::channel().1);
        let mut next = Worker::new(
            self.params.clone(),
            self.screens.clone(),
            self.platform.clone(),
            self.tx.clone(),
            rx,
            self.latency.clone(),
            self.has_image.clone(),
            self.hidden.clone(),
            self.focus.clone(),
        );
        next.bitrate_cap = self.bitrate_cap;
        next.adaptive = self.adaptive.clone();
        next.adaptive.new_path();
        next.pyrowave_strain_told = self.pyrowave_strain_told;
        next.station_restarted = true;
        next.title_asked = self.title_asked;
        next.last_title = self.last_title.clone();
        next.hdr_used = self.hdr_used.clone();
        next.hdr_noticed = self.hdr_noticed;
        next.link_mbps = self.link_mbps.clone();
        next.follow_ask = self.follow_ask.clone();
        next.window = self.window.clone();
        next.watch_display = self.watch_display.clone();
        next.lowered = self.lowered;
        next.microphone = self.microphone.clone();
        next.camera = self.camera.clone();
        next.pen = self.pen.clone();
        next.pads = self.pads.clone();
        next.keyboard = self.keyboard.clone();
        next.extra_display = self.extra_display.clone();
        next.presence = self.presence.clone();
        next.idle_notice = self.idle_notice;
        *self = next;
    }

    fn status(&self, s: Status) {
        info!("session : {s:?}");
        if self.quiet_start && matches!(s, Status::Preparing | Status::Connecting | Status::FirstImages) {
            return;
        }
        self.platform.on_status(&s);
    }

    fn notice(&self, n: Notice) {
        info!("avis : {n:?}");
        self.platform.on_notice(&n);
    }

    fn prepare_request(&self, mode: Mode, mode_policy: Option<&str>) -> PrepareRequest {
        self.prepare_request_with(mode, mode_policy, &self.plan)
    }

    /// `plan` : les écrans virtuels demandés (vide : session à un écran, sans
    /// `screens` ; `mode` est sinon celui du principal). Un plan d'un seul
    /// écran (les autres retirés en session) part avec `screens` à une entrée.
    fn prepare_request_with(&self, mode: Mode, mode_policy: Option<&str>, plan: &[PlannedScreen]) -> PrepareRequest {
        // PyroWave : la définition ramenée pour tenir dans le plafond.
        let lowered = self.pyrowave_lowering(mode, plan);
        let (mode, plan) = match &lowered {
            Some((m, p, l)) => {
                info!("PyroWave : définition demandée ramenée à {}×{} à {} Hz pour tenir dans {} Mbit/s", l.width, l.height, l.refresh, l.mbps);
                (*m, if plan.is_empty() { plan } else { p.as_slice() })
            }
            None => (mode, plan),
        };
        let p = &self.params;
        // Un seul verrou : le prendre deux fois dans la même expression bloquait le fil.
        let (label, policy) = self.profile_label.lock().unwrap().clone();
        PrepareRequest {
            width: mode.width,
            height: mode.height,
            refresh: mode.refresh,
            audio_channels: p.audio_channels,
            virtual_display: p.virtual_display,
            device: p.device.clone(),
            profile: Some(label),
            mode_policy: Some(mode_policy.map_or(policy, str::to_string)),
            screens: (!plan.is_empty()).then(|| {
                plan.iter()
                    .map(|p| crate::console::ScreenMode { hdr: self.wants_hdr(p.device), luminance: self.luminance_for(p.device), ..p.request() })
                    .collect()
            }),
            hdr: self.wants_hdr(plan.first().map_or_else(|| self.primary_screen(), |p| p.device)),
            luminance: self.luminance_for(plan.first().map_or_else(|| self.primary_screen(), |p| p.device)),
            title: p.title.clone().filter(|_| !self.title_asked),
            title_opened: self.title_asked,
            // La personne n'a demandé que la première.
            resume: self.prepared_ok || self.station_restarted,
            follow: self.follow_ask.lock().unwrap().filter(|_| plan.is_empty()),
        }
    }

    /// Admin de cette session, pour [`prepare_started`].
    fn admin_key(&self) -> String {
        format!("{}:{}", self.params.console_host, self.params.console_port)
    }

    fn prepare(&mut self) -> Result<(), Failure> {
        if !self.host_only(HostOnly::Prepare) {
            return Ok(());
        }
        let console = self.console.clone().expect("console");
        let req = self.prepare_request(self.requested, None);
        self.prepare_no = prepare_started(&self.admin_key());
        let prepared = self
            .step("préparation de l'écran (prepare)", PREPARE_WITHIN + STEP_MARGIN, move || console.prepare(&req))
            .map_err(|cut| self.cut_failure(cut))?;
        // Partie ailleurs pendant une coupure ou une veille : une fin, pas un échec.
        if let Err(ConsoleError::Moved(moved)) = &prepared {
            self.moved(moved);
            self.cancelled = true;
            let _ = self.tx.send(Msg::Stop);
        }
        let prepared = prepared.map_err(|e| self.console_failure(e))?;
        info!(
            "console : écran {:?}, son {:?}, port {:?}",
            prepared.applied, prepared.audio_channels, prepared.kyber_port
        );
        self.prepared_ok = true;
        self.title_asked |= self.params.title.is_some();
        self.title_changed(prepared.title.clone());
        self.apply_prepared(prepared);
        Ok(())
    }

    fn apply_prepared(&mut self, prepared: Prepared) {
        // HDR : les écrans dans l'ordre de la demande (avant qu'une Station à
        // un écran ne ramène la session à « Cet écran »).
        let hdr_order = self.session_screens();
        // PyroWave : la définition ramenée qui vient d'être demandée (la
        // même règle que `prepare_request_with`) ; sans écran virtuel, la
        // Station n'en tient pas compte.
        let lowering = if prepared.virtual_display { self.pyrowave_lowering(self.requested, &self.plan) } else { None };
        if let Some(m) = prepared.applied {
            self.stream_mode = m;
        } else {
            self.stream_mode = lowering.as_ref().map_or(self.requested, |l| l.0);
        }
        self.set_lowered(lowering.map(|l| l.2));
        self.platform.on_mode(self.stream_mode, prepared.virtual_display);
        // Préparée sans écran virtuel (pilote absent, déclenchement coupé) ou
        // sans `screens` (Station à un écran) : un seul écran, « Cet écran »,
        // comme une session à un écran, pour le reste de la session.
        if !self.plan.is_empty() && (!prepared.virtual_display || prepared.screens.is_none()) {
            info!(
                "la Station a préparé {} : session sur un écran",
                if prepared.virtual_display { "un seul écran" } else { "sans écran virtuel" }
            );
            self.station_single = true;
            self.plan.clear();
        }
        self.targets = targets(&self.plan, &prepared);
        if !self.plan.is_empty() {
            match &prepared.screens {
                None => {}
                Some(_) if self.targets.is_empty() => warn!("la Station n'a pas créé l'écran principal : session à un écran"),
                Some(list) => info!("écrans en place : {} sur {} ({:?})", self.targets.len(), list.len(), self.targets),
            }
        }
        if !self.visitor() {
            self.apply_prepared_hdr(&hdr_order, &prepared);
        }
        self.prepared = Some(prepared);
    }

    /// Le HDR obtenu de `prepare` pour chaque écran de la demande (`order`,
    /// écrans de l'appareil). Un écran refusé passe l'image en SDR ; avec un
    /// écran virtuel, l'avis « L'ordinateur n'a pas pu passer en HDR » (une
    /// fois) ; sans écran virtuel, la Station répond le HDR de l'écran du PC.
    fn apply_prepared_hdr(&mut self, order: &[usize], prepared: &Prepared) {
        let wanted: Vec<bool> = order.iter().map(|&d| self.wants_hdr(d)).collect();
        let got: Vec<bool> = wanted.iter().enumerate().map(|(i, w)| *w && prepared.hdr.get(i).copied().unwrap_or(false)).collect();
        self.hdr_obtained.clear();
        // Station à un écran ou sans écran virtuel : la session est revenue
        // à un seul écran, celui du premier de la demande.
        let now = self.session_screens();
        let order: Vec<usize> = if now.len() < order.len() { now } else { order.to_vec() };
        for (i, &d) in order.iter().enumerate() {
            let g = got.get(i).copied().unwrap_or(false);
            let lum = if g { self.luminance_for(d) } else { None };
            self.set_obtained(d, g, lum);
        }
        if wanted.iter().any(|w| *w) {
            info!("HDR : demandé {wanted:?}, obtenu {:?} (Station : {:?})", prepared.hdr, got);
        }
        if prepared.virtual_display && wanted.iter().zip(&got).any(|(w, g)| *w && !*g) {
            self.hdr_refused();
        }
    }

    /// Les écrans de l'appareil de la session, dans l'ordre de `prepare` :
    /// ceux du plan (le principal en premier), sinon l'écran de la session à
    /// un écran.
    fn session_screens(&self) -> Vec<usize> {
        if self.plan.is_empty() { vec![self.primary_screen()] } else { self.plan.iter().map(|p| p.device).collect() }
    }

    /// Ce que l'appareil décode : celles de la session, de `screens`, de
    /// l'invité ; `None` : l'app répond du décodeur.
    fn capabilities(&self) -> Option<Capabilities> {
        self.params
            .capabilities
            .or_else(|| self.screens.as_ref().and_then(|s| s.capabilities))
            .or_else(|| self.guest.as_ref().map(|g| g.capabilities))
    }

    /// L'écran de l'appareil `screen` est HDR.
    fn device_hdr(&self, screen: usize) -> bool {
        match &self.screens {
            Some(s) => s.list.get(screen).is_some_and(|d| d.hdr),
            None => self.params.screen_hdr,
        }
    }

    /// Les valeurs HDR de l'écran de l'appareil `screen`, bornées
    /// (absentes : par défaut).
    fn device_luminance(&self, screen: usize) -> HdrLuminance {
        let value = match &self.screens {
            Some(s) => s.list.get(screen).and_then(|d| d.luminance),
            None => self.params.screen_luminance,
        };
        HdrLuminance::of(value)
    }

    /// Les valeurs à envoyer à la Station pour cet écran : avec le HDR
    /// demandé seulement.
    fn luminance_for(&self, screen: usize) -> Option<HdrLuminance> {
        self.wants_hdr(screen).then(|| self.device_luminance(screen))
    }

    /// Le choix « HDR » est allumé et possible ([`crate::profile::hdr_block`]) :
    /// Station (lue au début d'une session d'hôte ; l'ami d'un prêt ne la lit
    /// pas : Kyber repasse en SDR ce qu'il ne peut pas faire), format, décodeur.
    fn hdr_allowed(&self) -> bool {
        if !self.params.settings.hdr || self.guest.is_some() || self.near.is_some() || self.decoder_fallback.h264 {
            return false;
        }
        let lent = crate::console::HdrInfo { available: true, reason: None };
        let station = if self.borrow.is_some() { Some(&lent) } else { self.station_hdr.as_ref() };
        let caps = self.capabilities().unwrap_or(Capabilities { hdr: true, ..Capabilities::default() });
        crate::profile::hdr_block(station, &self.params.settings, caps).is_none()
    }

    /// Le HDR est à demander pour l'écran de l'appareil `screen`.
    fn wants_hdr(&self, screen: usize) -> bool {
        self.hdr_allowed() && self.device_hdr(screen)
    }

    fn obtained(&self, screen: usize) -> bool {
        self.hdr_obtained.get(screen).copied().unwrap_or(false)
    }

    /// Les valeurs données à la Station avec le HDR obtenu pour cet écran.
    fn sent_luminance(&self, screen: usize) -> Option<HdrLuminance> {
        self.hdr_luminance.get(screen).copied().flatten()
    }

    fn set_obtained(&mut self, screen: usize, hdr: bool, luminance: Option<HdrLuminance>) {
        if self.hdr_obtained.len() <= screen {
            self.hdr_obtained.resize(screen + 1, false);
            self.hdr_luminance.resize(screen + 1, None);
        }
        self.hdr_obtained[screen] = hdr;
        self.hdr_luminance[screen] = if hdr { luminance } else { None };
    }

    /// La demande à faire à la Station pour le HDR voulu maintenant.
    fn hdr_ask(&self) -> HdrAsk {
        let order = self.session_screens();
        let wanted: Vec<bool> = order.iter().map(|&d| self.wants_hdr(d)).collect();
        let luminance = order.iter().map(|&d| self.luminance_for(d)).collect();
        HdrAsk { order, wanted, luminance }
    }

    /// Le format de l'image passe en HDR (4:2:0, HEVC ou AV1) : un écran au
    /// moins en HDR (obtenu de la Station ; pour l'ami d'un prêt, demandé).
    fn hdr_format_on(&self) -> bool {
        if self.guest.is_some() {
            return false;
        }
        let screens = self.session_screens();
        if self.borrow.is_some() {
            return screens.iter().any(|&d| self.wants_hdr(d));
        }
        screens.iter().any(|&d| self.obtained(d))
    }

    /// L'image de l'écran de l'appareil `screen` part en HDR : hôte, ce que
    /// la Station a obtenu ; ami d'un prêt, le HDR que la Station a mis sur
    /// son écran ([`Self::apply_borrowed_hdr`]) ; invité, son
    /// écran et son décodeur, sur l'image de l'hôte en HEVC ou AV1 4:2:0 (Kyber
    /// lui fait sinon une image à part en SDR). Jamais en H.264 ni en 4:4:4.
    fn stream_hdr_for(&self, screen: usize, s: &StreamSettings) -> bool {
        if s.codec == Codec::H264 || s.yuv444 {
            return false;
        }
        if self.guest.is_some() {
            return self.params.screen_hdr && self.capabilities().is_some_and(|c| c.hdr);
        }
        self.obtained(screen)
    }

    /// Ami d'un prêt : le HDR que la Station a mis sur son écran (`display.hdr`
    /// de `borrow`), pour l'écran de la session, et seulement s'il l'a voulu.
    /// Le premier flux part ainsi au bon format : demandé en SDR sur un écran
    /// HDR, Kyber le capte en HDR et le ramène en SDR (correctif 0022) ; un
    /// souhait que la Station n'a pas suivi n'est jamais lu en HDR.
    fn apply_borrowed_hdr(&mut self, display_hdr: bool) {
        let screen = self.primary_screen();
        let wanted = self.wants_hdr(screen);
        let got = display_hdr && wanted;
        self.hdr_obtained.clear();
        self.hdr_luminance.clear();
        let lum = if got { self.luminance_for(screen) } else { None };
        self.set_obtained(screen, got, lum);
        if wanted || display_hdr {
            info!("HDR de l'emprunt : demandé {wanted}, écran de la Station en HDR : {display_hdr}, image en HDR : {got}");
        }
    }

    /// « L'ordinateur n'a pas pu passer en HDR : image en SDR. », une fois.
    fn hdr_refused(&mut self) {
        if !std::mem::replace(&mut self.hdr_noticed, true) {
            self.notice(Notice::HdrRefused);
        }
    }

    /// Lit ce que la Station annonce du HDR et de PyroWave, au début d'une
    /// session d'hôte dont un écran de l'appareil est HDR, ou qui pourrait
    /// prendre PyroWave (choisi, ou « Auto » par câble). Sinon la session
    /// n'attend rien, et les manettes l'apprennent à côté ([`ask_pads`]).
    fn read_station_hdr(&mut self, console: &Arc<Console>) -> Result<(), Failure> {
        let any_hdr = match &self.screens {
            Some(s) => s.list.iter().any(|d| d.hdr),
            None => self.params.screen_hdr,
        };
        let s = &self.params.settings;
        let pyrowave = crate::profile::PYROWAVE_KYBER
            && self.guest.is_none()
            && self.capabilities().is_some_and(|c| c.pyrowave)
            && (s.codec == Codec::PyroWave || (s.profile.is_some_and(|p| p.takes_pyrowave()) && s.wired));
        if !any_hdr && !pyrowave {
            ask_pads(console.clone(), self.pads.clone());
            return Ok(());
        }
        let c = console.clone();
        match self.step("HDR de la Station", INFO_WITHIN + STEP_MARGIN, move || c.info()) {
            Ok(Ok(i)) => {
                info!("HDR de la Station : {:?} ; PyroWave : {:?}", i.hdr, i.pyrowave);
                self.pads.set_station(i.creates_dualsense());
                self.station_pyrowave = i.pyrowave_offered();
                self.station_pyrowave_max = i.pyrowave.as_ref().and_then(|p| p.max_mbps);
                if any_hdr {
                    self.station_hdr = i.hdr;
                }
            }
            Ok(Err(e)) => warn!("HDR : annonce de la Station illisible ({e}) : SDR"),
            Err(Cut::Late(_)) => warn!("HDR : annonce de la Station sans réponse : SDR"),
            Err(cut) => return Err(self.cut_failure(cut)),
        }
        Ok(())
    }

    /// Le choix « HDR » ou le HDR d'un écran de l'appareil a changé : la
    /// Station passe ses écrans virtuels au HDR voulu (`POST /api/stream/hdr`,
    /// sur un fil d'appel), puis l'image est relancée si elle change. L'ami
    /// d'un prêt ne demande rien à la Station.
    fn hdr_changed(&mut self) {
        if self.visitor() {
            self.restart_if_hdr_changed();
            return;
        }
        if self.adapting {
            self.hdr_pending = true;
            return;
        }
        let ask = self.hdr_ask();
        // Ce que la Station a déjà : même HDR, mêmes valeurs pour les écrans en HDR.
        let current = HdrAsk {
            order: ask.order.clone(),
            wanted: ask.order.iter().map(|&d| self.obtained(d)).collect(),
            luminance: ask.order.iter().map(|&d| self.sent_luminance(d)).collect(),
        };
        let Some(console) = self.console.clone().filter(|_| self.prepared_ok && ask != current) else {
            // Rien à demander à la Station (même HDR, ou pas encore préparée) ;
            // le format peut tout de même changer (choix éteint ou rallumé).
            self.restart_if_hdr_changed();
            return;
        };
        self.hdr_asked += 1;
        let asked = self.hdr_asked;
        info!("HDR : {:?} demandé à la Station (écrans {:?}, valeurs {:?})", ask.wanted, ask.order, ask.luminance);
        let device = self.device_id.clone();
        let tx = self.tx.clone();
        let label = journal::current();
        std::thread::Builder::new()
            .name("kybernow-hdr".into())
            .spawn(move || {
                journal::resume(label);
                let r = console.stream_hdr(&device, &ask.wanted, &ask.luminance).map_err(|e| e.to_string());
                let _ = tx.send(Msg::HdrApplied(asked, ask, r));
            })
            .expect("fil du HDR");
    }

    /// Réponse de `POST /api/stream/hdr`. Refusée (Station d'avant le HDR,
    /// appareil plus en session) : un écran qui ne veut plus le HDR passe en
    /// SDR, les autres restent comme ils étaient.
    fn hdr_applied(&mut self, asked: u64, ask: HdrAsk, result: Result<Vec<bool>, String>) {
        if asked != self.hdr_asked {
            return;
        }
        let HdrAsk { order, wanted, luminance } = ask;
        match result {
            Ok(got) => {
                info!("HDR : obtenu {got:?}");
                let mut refused = false;
                for (i, &d) in order.iter().enumerate() {
                    let g = wanted[i] && got.get(i).copied().unwrap_or(false);
                    refused |= wanted[i] && !g;
                    self.set_obtained(d, g, luminance[i]);
                }
                if refused && self.virtual_display() {
                    self.hdr_refused();
                }
            }
            Err(e) => {
                warn!("HDR : la Station refuse le changement ({e})");
                for (i, &d) in order.iter().enumerate() {
                    let keep = self.obtained(d) && wanted[i];
                    let lum = self.sent_luminance(d);
                    self.set_obtained(d, keep, lum);
                }
            }
        }
        self.restart_if_hdr_changed();
    }

    /// L'image en cours est relancée si son HDR ou son format changent.
    fn restart_if_hdr_changed(&mut self) {
        if self.streaming.is_none() {
            return;
        }
        let s = self.effective();
        let flags: Vec<bool> = self.streams.iter().map(|st| self.stream_hdr_for(st.screen, &s)).collect();
        if flags != self.stream_hdr || self.stream_format != Some((s.codec, s.yuv444)) {
            info!("HDR : image relancée ({:?} → {flags:?})", self.stream_hdr);
            self.restart_streaming(Duration::from_millis(300));
        }
    }

    /// Session ouverte par [`Session::start_with_screens`].
    fn multi(&self) -> bool {
        self.screens.is_some()
    }

    /// Les écrans du flux à la plateforme, avec ceux que l'ordinateur n'a
    /// pas pu créer (écrans du plan sans flux, quand la Station gère le
    /// multi-écrans).
    fn announce_screens(&self) {
        let not_created = not_created(&self.plan, &self.targets, &self.streams, &self.muted);
        if !not_created.is_empty() {
            info!("écrans que l'ordinateur n'a pas pu créer : {not_created:?}");
        }
        self.platform.on_screens(&self.streams, &not_created);
    }

    /// L'écran de l'appareil de l'écran principal de la session (index dans
    /// [`Screens::list`]) : celui du plan, ou « Cet écran » pour une session
    /// à un écran.
    fn primary_screen(&self) -> usize {
        self.plan.first().map(|p| p.device).or_else(|| self.screens.as_ref().map(Screens::current)).unwrap_or(0)
    }

    /// Le plan voulu pour ces écrans de l'appareil, avec le profil de la
    /// session et sans les écrans retirés.
    fn wanted_plan(&self, screens: &Screens) -> Vec<PlannedScreen> {
        if self.station_single {
            return Vec::new();
        }
        wanted_plan(screens, &self.params, &self.excluded)
    }

    /// Mode obtenu de la console au début de la session (ou après une adaptation).
    fn prepared_size(&self) -> Option<(u32, u32)> {
        self.prepared.as_ref().and_then(|p| p.applied).map(|m| (m.width, m.height))
    }

    fn virtual_display(&self) -> bool {
        self.prepared.as_ref().is_some_and(|p| p.virtual_display)
    }

    fn open(&mut self) -> Result<(), Failure> {
        if self.guest.is_some() {
            return self.open_guest();
        }
        if self.borrow.is_some() {
            return self.open_borrow();
        }
        if self.near.is_some() {
            return self.open_near();
        }
        self.status(Status::Preparing);
        // L'image de l'autre appareil se prépare pendant que le chemin s'ouvre.
        let mut unread = None;
        if let SessionRole::Passage(o) = self.params.role.clone() {
            if self.passage_format(&o).is_some() {
                self.start_look(*o)?;
            } else {
                unread = Some(o.near);
            }
        }
        let p = self.params.clone();
        // Un ordinateur d'un compte KyberNow : le jeton d'accès du relais,
        // partagé par la sonde et la console de la session.
        let access = p.account.clone().map(crate::account::StationAccess::new);
        // Demandé avant la sonde du réseau : un relais lent ne passe pas pour
        // un réseau muet, et une session d'appareil fermée se dit tout de suite.
        if let Some(a) = access.clone() {
            match self.step("jeton d'accès du relais", Duration::from_secs(12), move || a.token().map(|_| ())) {
                Ok(Ok(())) => {}
                Ok(Err(e)) => return Err(self.console_failure(ConsoleError::Account(e))),
                Err(c) => return Err(self.cut_failure(c)),
            }
        }
        let console_for = |pinned: Option<String>| match &access {
            Some(a) => Console::account(&p.console_host, p.console_port, a.clone(), pinned),
            None => Console::new(&p.console_host, p.console_port, &p.user, &p.password, pinned),
        };
        let direct = Arc::new(console_for(p.console_fingerprint.clone()));
        // Par où passer : le réseau, ou le relais (docs/relais.md). La sonde
        // passe par `step` : « Annuler » la coupe aussi.
        let mut cut = None;
        let probe = || {
            let d = direct.clone();
            match self.step("sonde du réseau", DIRECT_PROBE + STEP_MARGIN, move || d.info_within(DIRECT_PROBE).map(|_| ())) {
                Ok(r) => r,
                Err(c) => {
                    cut = Some(c);
                    Err(ConsoleError::Network(String::from("pas de réponse")))
                }
            }
        };
        let relay = choose_route(&p.route, crate::relay::RelayMode::current(), probe);
        if cut == Some(Cut::Cancelled) {
            return Err(self.cut_failure(Cut::Cancelled));
        }
        let relay = relay?;
        let console = match relay {
            None => direct,
            Some(r) => {
                check_relay_fingerprint(p.console_fingerprint.as_deref(), &r)?;
                Arc::new(console_for(Some(r.admin_fp.clone())).with_relay(Some(r)))
            }
        };
        self.console = Some(console.clone());
        self.open_relay(&console)?;
        // Un format connu seulement à l'ouverture, et que cet appareil ne lit
        // pas : la Station le sait dès qu'elle est jointe, sans attendre dix secondes.
        if let Some(near) = unread {
            self.tell_unreadable(&console, near);
            return Err(self.passage_failed(t("near.take_format", &[])));
        }
        self.read_station_hdr(&console)?;
        match self.params.role.clone() {
            SessionRole::Passage(o) => self.take_over(&console, &o)?,
            _ => self.prepare()?,
        }
        self.listen_moves(&console);
        let prepared = self.prepared.clone().expect("prepare");

        self.status(Status::Connecting);
        self.start_direct(&console, prepared.direct.as_ref());
        let (kyber_host, kyber_port) = self.kyber_endpoint(&console, prepared.kyber_host.as_deref(), prepared.kyber_port.unwrap_or(8080), prepared.holder.clone())?;
        let mut config = ConnectConfig {
            host: kyber_host,
            port: kyber_port,
            tls_host: None,
            verify_mode: None,
            credentials: match (&prepared.kyber_token, &p.account) {
                // Un compte KyberNow : le jeton de Kyber d'Admin, jamais de compte Kyber.
                (Some(k), _) => {
                    info!("compte KyberNow : Kyber joint sous {}", k.user);
                    AuthCredentials::Jwt { token: k.token.clone() }
                }
                (None, Some(_)) => return Err(t("session.account_no_kyber_token", &[]).into()),
                (None, None) => AuthCredentials::Basic {
                    username: p.user.clone(),
                    password: p.password.clone(),
                },
            },
            auto_reconnection: p.auto_reconnect,
        };
        match &prepared.kyber_fingerprint {
            Some(fp) => config.set_tls_fingerprint(fp).map_err(|e| e.to_string())?,
            // Par le relais : jamais de premier contact.
            None if self.relay_tunnel.is_some() => return Err(t("relay.no_fingerprint", &[]).into()),
            // Console d'avant 0.2.8 : certificat retenu au premier contact.
            None => config.enable_tofu_auto_accept().map_err(|e| e.to_string())?,
        }
        self.connect_kyber(config)?;

        self.spawn_heartbeat(prepared.heartbeat_seconds);
        self.spawn_foreground();
        Ok(())
    }

    /// « Je ne lis pas ce format », sur un fil à part : la session finit sans
    /// attendre une Station qui se tait.
    fn tell_unreadable(&self, console: &Arc<Console>, near: String) {
        let (console, label) = (console.clone(), self.focus.label().clone());
        let spawned = std::thread::Builder::new().name("kybernow-end".into()).spawn(move || {
            journal::enter(label);
            if let Err(e) = console.near_unreadable(&near) {
                warn!("passage : format refusé, pas dit ({})", e.text(Lang::Fr));
            }
        });
        if let Err(e) = spawned {
            warn!("passage : fil refusé ({e})");
        }
    }

    /// Le format dans lequel regarder ce passage ; `None` : illisible ici.
    fn passage_format(&self, o: &crate::near::Opened) -> Option<(Codec, bool)> {
        let caps = self.capabilities().unwrap_or(Capabilities { hevc: true, ..Capabilities::default() });
        o.image.as_ref().map_or(Some((Codec::Hevc, false)), |i| i.read_by(caps))
    }

    /// Le spectateur d'un passage ; rien ne s'ouvre si cet appareil ne lit pas
    /// l'image en cours.
    fn start_look(&mut self, o: crate::near::Opened) -> Result<(), Failure> {
        info!("la session de {} vient ici : son image d'abord", o.computer);
        self.platform.on_passage(&crate::passage::Step::Watching);
        let Some((codec, yuv444)) = self.passage_format(&o) else {
            return Err(self.passage_failed(t("near.take_format", &[])));
        };
        // La connexion d'hôte demandera le même format : un seul encodage.
        (self.params.settings.codec, self.params.settings.yuv444) = (codec, yuv444);
        let gate = crate::passage::Gate::new(self.platform.video_handler());
        self.borrowed.begin(gate.clone());
        let platform = LookPlatform { app: self.platform.clone(), gate: gate.clone(), tx: Mutex::new(self.tx.clone()), end: Mutex::default() };
        let until = Instant::now() + Duration::from_secs(o.take_within.unwrap_or(10));
        let session = Session::start(SessionParams::look(&self.params, o, codec, yuv444), Arc::new(platform));
        self.look = Some(crate::passage::Look { session, gate, until, over: false, asked: Instant::now() });
        Ok(())
    }

    fn passage_failed(&mut self, text: String) -> Failure {
        self.look = None;
        self.borrowed.end();
        self.platform.on_passage(&crate::passage::Step::Failed(text.clone()));
        text.into()
    }

    /// L'image est affichée : la session passe à cet appareil. Avant cela,
    /// rien n'a changé chez l'autre.
    fn take_over(&mut self, console: &Arc<Console>, o: &crate::near::Opened) -> Result<(), Failure> {
        let gone = || t("near.session_gone", &[]);
        let late = || t("near.take_failed_here", &[("computer", &o.computer), ("from", &o.from)]);
        let (mut held, mut unreadable) = (Vec::new(), false);
        let lost = loop {
            let Some(look) = &self.look else { break Some(late()) };
            if self.borrowed.seen() {
                break None;
            }
            if Instant::now() >= look.until {
                break Some(late());
            }
            match self.rx.recv_timeout(Duration::from_millis(10)) {
                Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => {
                    self.cancelled = true;
                    self.look = None;
                    return Err(self.cut_failure(Cut::Cancelled));
                }
                Ok(Msg::LookEnded(end)) => break Some(if end == Some(crate::near::End::Session) { gone() } else { late() }),
                Ok(Msg::KeyframeNeeded) => look.session.request_keyframe(),
                Ok(Msg::KeyframeLost) => look.session.keyframe_lost(),
                Ok(Msg::KeyframeRecovered) => look.session.keyframe_recovered(),
                Ok(Msg::DecoderFailed(_) | Msg::PyroWaveFailed | Msg::DecoderFallback(_)) => {
                    unreadable = true;
                    break Some(t("near.take_format", &[]));
                }
                Ok(msg) => held.push(msg),
                Err(RecvTimeoutError::Timeout) => {}
            }
        };
        for msg in held {
            let _ = self.tx.send(msg);
        }
        if let Some(text) = lost {
            if unreadable {
                self.tell_unreadable(console, o.near.clone());
            }
            return Err(self.passage_failed(text));
        }
        let req = PrepareRequest { title: None, title_opened: false, resume: false, ..self.prepare_request(self.requested, None) };
        self.prepare_no = prepare_started(&self.admin_key());
        let (c, ask) = (console.clone(), o.clone());
        let taken = self.step("passage de la session (take)", TAKE_WITHIN * TAKE_TRIES + STEP_MARGIN, move || {
            let mut tries = 1;
            loop {
                match c.near_take(&ask, &req, TAKE_WITHIN) {
                    Err(crate::near::NearError::Other(e)) if tries < TAKE_TRIES => {
                        warn!("passage : {} (nouvel essai)", e.text(Lang::Fr));
                        tries += 1;
                        std::thread::sleep(Duration::from_millis(300));
                    }
                    other => return other,
                }
            }
        });
        let prepared = match taken {
            Ok(Ok(p)) => p,
            Ok(Err(e)) => {
                warn!("passage refusé : {}", e.text(Lang::Fr));
                return Err(self.passage_failed(if e.kind() == "no_session" { gone() } else { late() }));
            }
            // Elle est peut-être déjà ici : ne pas la finir pour autant. Sans
            // signe de vie, l'autre appareil peut la reprendre, tout encore ouvert.
            Err(Cut::Cancelled) => {
                self.leaves_it = true;
                return Err(self.cut_failure(Cut::Cancelled));
            }
            Err(_) => {
                self.leaves_it = true;
                return Err(self.passage_failed(late()));
            }
        };
        info!("la session est à cet appareil : écran {:?}, son {:?}", prepared.applied, prepared.audio_channels);
        self.params.role = SessionRole::Host;
        self.prepared_ok = true;
        // Ce qui est ouvert sur l'ordinateur le reste ; rien ne se rouvre.
        self.title_asked = true;
        self.fits = prepared.virtual_display;
        self.apply_prepared(prepared);
        self.platform.on_passage(&crate::passage::Step::Taken);
        // L'image est déjà là : la connexion d'hôte s'ouvre sans rien montrer.
        self.status(Status::Streaming);
        self.quiet_start = true;
        Ok(())
    }

    /// La connexion d'hôte a l'image : le spectateur se ferme, et l'écran
    /// prend la taille de cet appareil s'il le peut sans être refait.
    fn settle_passage(&mut self) {
        if self.look.as_ref().is_some_and(|l| l.gate.turned()) {
            info!("l'image vient de la connexion de cet appareil");
            self.look = None;
            self.borrowed.end();
            self.quiet_start = false;
        }
        // Sa première image clé s'est perdue en route : rien d'autre ne le dirait.
        if self.streaming.is_some()
            && let Some(look) = self.look.as_mut().filter(|l| l.asked.elapsed() >= FIRST_KEYFRAME)
        {
            look.asked = Instant::now();
            self.ask_keyframe();
        }
        let ready = self.fits && self.look.is_none() && self.streaming.is_some() && !self.adapting && self.has_image.load(Ordering::Relaxed);
        if !ready {
            return;
        }
        self.fits = false;
        let Some(p) = self.prepared.as_ref().filter(|_| self.follow_ask.lock().unwrap().is_none()) else { return };
        let size = Size { width: self.requested.width, height: self.requested.height };
        let known = p.resize == ResizeAbility::Live || p.sizes.contains(&(size.width, size.height));
        if known && self.prepared_size() != Some((size.width, size.height)) {
            self.single_mode.refresh = self.requested.refresh;
            self.follow_to(size, false, false);
        }
    }

    /// Une attente d'appareils proches qui apprend le départ de la session
    /// avance le signe de vie : c'est lui qui le confirme.
    fn listen_moves(&mut self, console: &Arc<Console>) {
        let Some(fingerprint) = console.fingerprint_seen() else { return };
        let presence = self.presence.clone();
        let ear: Arc<crate::near::Ear> = Arc::new(move || presence.hurry());
        crate::near::listen(&fingerprint, &ear);
        self.ear = Some(ear);
    }

    /// La session est chez un autre : dit à l'app avant que l'image s'arrête.
    fn moved(&mut self, moved: &crate::near::Moved) {
        info!("la session continue sur {}", moved.to.label());
        self.end_requested = true;
        self.platform.on_moved(moved);
    }

    /// Session d'invité : rien n'est préparé sur l'ordinateur. Le format de
    /// l'image de l'hôte est vérifié, l'écran du partage pris pour mode, puis
    /// Kyber est joint avec le jeton de la Station et l'empreinte qu'elle
    /// donne (jamais de premier contact), et le signe de vie de l'invité démarre.
    fn open_guest(&mut self) -> Result<(), Failure> {
        let g = self.guest.clone().expect("invité");
        let j = &g.joined;
        info!(
            "invité sur {} (partage de {}), {:?}, écran {} ({}×{})",
            j.computer,
            j.host_name(),
            j.role,
            j.display.id,
            j.display.width,
            j.display.height
        );
        self.status(Status::Preparing);
        let p = self.params.clone();
        // Venu par le relais (ou route donnée) : Admin et Kyber par le tunnel.
        let relay = match &p.route {
            Route::Relay(r) => Some(r.clone()),
            _ => j.route.clone(),
        };
        let console = guest_console(&p, relay)?;
        self.console = Some(console.clone());
        self.open_relay(&console)?;
        // Le format de l'hôte s'il est lisible ici (en 4:2:0 sans son 4:4:4),
        // sinon un format lisible : Kyber fait alors une image à part.
        match share::guest_format(j.codec.as_deref(), j.yuv444, g.capabilities) {
            Ok(Some((codec, yuv444))) => {
                if j.codec() != Some(codec) || yuv444 != j.yuv444 {
                    info!("format de l'hôte {:?} (4:4:4 {}) : {} {} demandé", j.codec, j.yuv444, codec.label(), if yuv444 { "4:4:4" } else { "4:2:0" });
                }
                self.params.settings.codec = codec;
                self.params.settings.yuv444 = yuv444;
            }
            // Image pas encore démarrée chez l'hôte : le format de l'app, en 4:2:0.
            Ok(None) => self.params.settings.yuv444 = false,
            Err(ShareError::Unreadable { format }) => return Err(self.share_ended(ShareEnd::Unreadable { format })),
            Err(e) => return Err(e.to_string().into()),
        }
        let Some(fingerprint) = j.kyber.fingerprint.clone().filter(|f| !f.is_empty()) else {
            return Err(t("share.no_kyber_fingerprint", &[]).into());
        };
        let d = j.display;
        let mode = Mode { width: d.width, height: d.height, refresh: d.refresh.max(1) };
        self.requested = mode;
        self.single_mode = mode;
        self.apply_prepared(Prepared {
            virtual_display: false,
            applied: (d.width > 0 && d.height > 0).then_some(mode),
            audio_channels: None,
            kyber_port: Some(j.kyber.port),
            kyber_host: None,
            heartbeat_seconds: j.beat.max(1),
            kyber_fingerprint: Some(fingerprint.clone()),
            screens: None,
            hdr: Vec::new(),
            kyber_token: None,
            holder: None,
            title: None,
            resize: ResizeAbility::None,
            sizes: Vec::new(),
            direct: None,
            displays_on: false,
        });
        if j.watch.is_some() {
            self.watch_display.store(d.id, Ordering::Relaxed);
        }
        self.platform.on_share_role(self.share_role, None);
        if let Some(image) = j.image.clone() {
            self.share_image_changed(image);
        }

        self.status(Status::Connecting);
        let (kyber_host, kyber_port) = self.kyber_endpoint(&console, None, j.kyber.port, j.kyber.holder.clone())?;
        let mut config = ConnectConfig {
            host: kyber_host,
            port: kyber_port,
            tls_host: None,
            verify_mode: None,
            credentials: AuthCredentials::Jwt { token: j.kyber.token.clone() },
            auto_reconnection: p.auto_reconnect,
        };
        config.set_tls_fingerprint(&fingerprint).map_err(|e| e.to_string())?;
        self.connect_kyber(config)?;
        self.spawn_share_beat(j.beat.max(1));
        Ok(())
    }

    /// Session d'emprunt (docs/pret.md) : la Station a déjà fait l'écran
    /// virtuel et passé la session en mode console ; rien à préparer. Admin
    /// et Kyber sur le réseau, ou par le relais si l'emprunt y est passé.
    fn open_borrow(&mut self) -> Result<(), Failure> {
        let b = self.borrow.clone().expect("emprunt");
        info!("emprunt de {} (prêté par {}), écran {} ({}×{} à {} Hz), fin {:?}", b.computer, b.host_name(), b.display.id, b.display.width, b.display.height, b.display.refresh, b.until);
        self.status(Status::Preparing);
        let p = self.params.clone();
        let relay = match &p.route {
            Route::Relay(r) => Some(r.clone()),
            _ => b.route.clone(),
        };
        let console = guest_console(&p, relay)?;
        self.console = Some(console.clone());
        self.open_relay(&console)?;
        // Jamais de premier contact avec Kyber.
        let Some(fingerprint) = b.kyber.fingerprint.clone().filter(|f| !f.is_empty()) else {
            return Err(t("share.no_kyber_fingerprint", &[]).into());
        };
        let d = b.display;
        let mode = Mode { width: d.width, height: d.height, refresh: d.refresh.max(1) };
        self.requested = mode;
        self.single_mode = mode;
        self.apply_prepared(Prepared {
            virtual_display: false,
            applied: (d.width > 0 && d.height > 0).then_some(mode),
            audio_channels: None,
            kyber_port: Some(b.kyber.port),
            kyber_host: None,
            heartbeat_seconds: b.beat.max(1),
            kyber_fingerprint: Some(fingerprint.clone()),
            screens: None,
            hdr: vec![d.hdr],
            kyber_token: None,
            holder: None,
            title: None,
            resize: ResizeAbility::None,
            sizes: Vec::new(),
            direct: None,
            displays_on: false,
        });
        self.apply_borrowed_hdr(d.hdr);

        self.status(Status::Connecting);
        let (kyber_host, kyber_port) = self.kyber_endpoint(&console, None, b.kyber.port, b.kyber.holder.clone())?;
        let mut config = ConnectConfig {
            host: kyber_host,
            port: kyber_port,
            tls_host: None,
            verify_mode: None,
            credentials: AuthCredentials::Jwt { token: b.kyber.token.clone() },
            auto_reconnection: p.auto_reconnect,
        };
        config.set_tls_fingerprint(&fingerprint).map_err(|e| e.to_string())?;
        self.connect_kyber(config)?;
        self.spawn_lend_beat(b.beat.max(1));
        Ok(())
    }

    /// Cet appareil est devenu un écran (docs/ecran-en-plus.md) : l'écran est
    /// déjà fait. Admin est joint comme pour une session ordinaire (compte de
    /// l'appareil, réseau ou relais), Kyber avec le jeton de cet écran.
    fn open_near(&mut self) -> Result<(), Failure> {
        let o = self.near.clone().expect("écran en plus");
        info!("écran en plus de {} : {} × {} à {} Hz", o.computer, o.display.width, o.display.height, o.display.refresh);
        self.status(Status::Preparing);
        let p = self.params.clone();
        let pinned = p.console_fingerprint.clone();
        let console = match p.account.clone().map(crate::account::StationAccess::new) {
            Some(a) => Console::account(&p.console_host, p.console_port, a, pinned),
            None => Console::new(&p.console_host, p.console_port, &p.user, &p.password, pinned),
        };
        let relay = match &p.route {
            Route::Direct => None,
            Route::Relay(r) => Some(r.clone()),
            // L'écran vient d'être demandé par un de ces deux chemins : le réseau s'il répond.
            Route::Auto(r) => r.clone().filter(|_| !console.answers_within(DIRECT_PROBE)),
        };
        let console = Arc::new(console.with_relay(relay));
        self.console = Some(console.clone());
        self.open_relay(&console)?;
        let Some(fingerprint) = o.kyber.fingerprint.clone().filter(|f| !f.is_empty()) else {
            return Err(t("share.no_kyber_fingerprint", &[]).into());
        };
        let mode = Mode { width: o.display.width, height: o.display.height, refresh: o.display.refresh.max(1) };
        self.requested = mode;
        self.single_mode = mode;
        self.apply_prepared(Prepared {
            virtual_display: false,
            applied: Some(mode),
            audio_channels: None,
            kyber_port: Some(o.kyber.port),
            kyber_host: None,
            heartbeat_seconds: o.beat.max(1),
            kyber_fingerprint: Some(fingerprint.clone()),
            screens: None,
            hdr: vec![false],
            kyber_token: None,
            holder: None,
            title: None,
            resize: ResizeAbility::None,
            sizes: Vec::new(),
            // Réseau local ou relais, jamais la connexion directe.
            direct: None,
            displays_on: false,
        });
        if self.looks() {
            self.apply_borrowed_hdr(o.display.hdr);
        }
        self.status(Status::Connecting);
        let (kyber_host, kyber_port) = self.kyber_endpoint(&console, None, o.kyber.port, o.kyber.holder.clone())?;
        let mut config = ConnectConfig {
            host: kyber_host,
            port: kyber_port,
            tls_host: None,
            verify_mode: None,
            credentials: AuthCredentials::Jwt { token: o.kyber.token.clone() },
            auto_reconnection: p.auto_reconnect,
        };
        config.set_tls_fingerprint(&fingerprint).map_err(|e| e.to_string())?;
        self.connect_kyber(config)?;
        self.spawn_near_beat(o);
        Ok(())
    }

    /// Signe de vie d'un écran en plus : jeton de Kyber, fin. La Station le
    /// retire après 20 s sans nouvelles ; la session finit alors aussi.
    fn spawn_near_beat(&self, o: crate::near::Opened) {
        let console = self.console.clone().expect("console");
        let tx = self.tx.clone();
        let seconds = o.beat.max(1);
        self.spawn_guest_beat(
            "kybernow-ecran",
            seconds,
            move |_| {
                Ok(match console.near_beat(&o, BEAT_WITHIN) {
                    Ok(beat) => Ok(Some(beat)),
                    Err(crate::near::NearError::Refused { code, .. }) if code == "unknown" => Ok(None),
                    Err(e) => Err(e),
                })
                .and_then(|r: Result<_, crate::near::NearError>| r.map_err(|e| ConsoleError::Network(e.text(Lang::Fr))))
            },
            move |reply, since_ok| match reply {
                Ok(beat) => {
                    let end = beat.as_ref().is_none_or(|b| b.end.is_some());
                    let _ = tx.send(Msg::NearBeat(beat));
                    end
                }
                Err(e) if since_ok >= GUEST_BEAT_LIMIT => {
                    warn!("écran en plus : sans réponse depuis {} s ({})", GUEST_BEAT_LIMIT.as_secs(), e.text(Lang::Fr));
                    let _ = tx.send(Msg::Fail(t("near.lost", &[]).into()));
                    true
                }
                Err(e) => {
                    warn!("écran en plus : {} (nouvel essai)", e.text(Lang::Fr));
                    false
                }
            },
        );
    }

    /// Vrai : l'ordinateur a fini, ce n'est pas un échec.
    fn on_near_beat(&mut self, beat: Option<crate::near::NearBeat>) -> bool {
        let end = beat.as_ref().map_or(Some(crate::near::End::Stopped), |b| b.end);
        if let Some(end) = end {
            info!("écran en plus : fin {end:?}");
            self.near_end = Some(end);
            return true;
        }
        if let Some(token) = beat.and_then(|b| b.token).filter(|t| !t.is_empty()) {
            if let Some(o) = self.near.as_mut() {
                o.kyber.token = token.clone();
            }
            self.renew_kyber(token);
        }
        false
    }

    /// Kyber s'est fermé avant que la Station ait dit pourquoi : elle est
    /// interrogée une fois. Finie par l'ordinateur, la session n'échoue pas.
    fn near_reason(&mut self, f: Failure) -> Option<Failure> {
        if self.near_end.is_none()
            && let (Some(o), Some(console)) = (self.near.clone(), self.console.clone())
        {
            self.near_end = match console.near_beat(&o, Duration::from_secs(3)) {
                Ok(b) => b.end,
                Err(crate::near::NearError::Refused { code, .. }) if code == "unknown" => Some(crate::near::End::Stopped),
                Err(_) => None,
            };
        }
        self.near_end.is_none().then_some(f)
    }

    /// Écran en plus fermé par Kyber : seulement suspendu ? Une session s'ouvre
    /// sur l'ordinateur, et la Station attend de savoir si c'est celle de la
    /// même personne (docs/ecran-en-plus.md). L'écran virtuel reste : l'app
    /// attend aussi, puis reprend, sans avoir rien rendu.
    fn near_pause(&mut self) -> NearPause {
        let (Some(o), Some(console)) = (self.near.clone(), self.console.clone()) else { return NearPause::None };
        if self.near_end.is_some() || !console.near_beat(&o, Duration::from_secs(3)).is_ok_and(|b| b.wait) {
            return NearPause::None;
        }
        info!("écran en plus suspendu : une session s'ouvre sur l'ordinateur");
        self.status(Status::Reconnecting { attempt: 1, max: 1 });
        self.near_waits = true;
        let _ = self.release(true);
        self.near_waits = false;
        let mut lost = 0;
        loop {
            if self.stop_requested(NEAR_PAUSE_ASK) {
                return NearPause::Stopped;
            }
            match console.near_beat(&o, Duration::from_secs(3)) {
                Ok(b) if b.wait => lost = 0,
                Ok(b) if b.end.is_some() => {
                    self.near_end = b.end;
                    return NearPause::None;
                }
                Ok(b) => {
                    if let (SessionRole::Near(o), Some(token)) = (&mut self.params.role, b.token) {
                        o.kyber.token = token;
                    }
                    info!("écran en plus : il revient");
                    self.renew();
                    self.quiet_start = true;
                    return NearPause::Back;
                }
                Err(e) => {
                    lost += 1;
                    warn!("écran en plus suspendu : {}", e.text(Lang::Fr));
                    if lost >= 3 {
                        return NearPause::None;
                    }
                }
            }
        }
    }

    /// Rejoint Kyber (hôte, invité, emprunt : COEUR-37) : client créé avec
    /// les mesures de latence et les événements de la session, gardé, puis
    /// connecté. Le fournisseur de chiffrement par défaut de rustls est posé
    /// d'abord (`kyclient::init_crypto` échoue s'il l'est déjà, à la deuxième
    /// session par exemple).
    fn connect_kyber(&mut self, config: ConnectConfig) -> Result<(), Failure> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let client = Client::new(config, true).map_err(|e| format!("Kyber : {e}"))?;
        let tracker = self.latency.clone();
        client.set_metrics_callback(Some(Box::new(move |m| tracker.on_metric(&m))));
        client.get_event_manager().add_event_sink(Box::new(Events {
            tx: Mutex::new(self.tx.clone()),
            alive: self.alive.clone(),
        }));
        let client = Arc::new(client);
        self.client = Some(client.clone());
        client.connect().map_err(|e| format!("Kyber : {e}"))?;
        Ok(())
    }

    /// Signe de vie de l'emprunt, toutes les `seconds` : jeton de Kyber,
    /// préavis, fin. Une Station qui ne connaît plus le prêt (401, 403, 404)
    /// finit la session ; une Station injoignable est réessayée, 20 s au plus
    /// (après, la Station arrête l'image : la session finit, et l'ami peut
    /// revenir pendant 15 min par `borrow`).
    fn spawn_lend_beat(&self, seconds: u64) {
        let Some(b) = self.borrow.clone() else { return };
        let console = self.console.clone().expect("console");
        let tx = self.tx.clone();
        self.spawn_guest_beat(
            "kybernow-pret",
            seconds,
            move |idle| console.lend_beat_within(&b.lend, &b.secret, idle, BEAT_WITHIN),
            move |reply, since_ok| match reply {
                Ok(beat) => {
                    let end = beat.end.is_some();
                    let _ = tx.send(Msg::LendBeat(beat));
                    end
                }
                Err(ConsoleError::Http { status, .. }) if lend_gone(status) => {
                    warn!("signe de vie de l'emprunt : la Station ne connaît plus le prêt ({status})");
                    let _ = tx.send(Msg::LendGone(crate::lend::LendEnd::Stopped));
                    true
                }
                Err(e) if since_ok >= GUEST_BEAT_LIMIT => {
                    warn!("signe de vie de l'emprunt : sans réponse depuis {} s ({})", GUEST_BEAT_LIMIT.as_secs(), e.text(Lang::Fr));
                    let _ = tx.send(Msg::Fail(t("lend.lost", &[]).into()));
                    true
                }
                Err(e) => {
                    warn!("signe de vie de l'emprunt : {} (nouvel essai)", e.text(Lang::Fr));
                    false
                }
            },
        );
    }

    /// Fil du signe de vie d'un invité ou d'un emprunteur (COEUR-37) :
    /// toutes les `seconds`, `call` tant que la session vit ; `handle` reçoit
    /// la réponse et le temps depuis la dernière réussie (ou le départ), et
    /// rend vrai pour arrêter le fil. Le nom de l'ordinateur reste au journal.
    fn spawn_guest_beat<T: Send + 'static>(
        &self,
        thread: &str,
        seconds: u64,
        mut call: impl FnMut(Option<IdleReport>) -> Result<T, ConsoleError> + Send + 'static,
        mut handle: impl FnMut(Result<T, ConsoleError>, Duration) -> bool + Send + 'static,
    ) {
        let alive = self.alive.clone();
        let (presence, warns) = (self.presence.clone(), self.platform.warns_idle());
        let label = journal::current();
        std::thread::Builder::new()
            .name(thread.into())
            .spawn(move || {
                journal::resume(label);
                let mut last_ok = Instant::now();
                loop {
                    presence.nap(Duration::from_secs(seconds));
                    if !alive.load(Ordering::Relaxed) {
                        return;
                    }
                    let reply = call(warns.then(|| idle_report(&presence)));
                    if !alive.load(Ordering::Relaxed) {
                        return;
                    }
                    let ok = reply.is_ok();
                    if handle(reply, last_ok.elapsed()) {
                        return;
                    }
                    if ok {
                        last_ok = Instant::now();
                    }
                }
            })
            .expect("fil du signe de vie");
    }

    /// Réponse du signe de vie de l'emprunt : le jeton de Kyber renouvelé, le
    /// préavis, la fin. `Some(None)` : fin voulue (rendu) ; `Some(Some(_))` :
    /// la session finit par le prêt ; `None` : elle continue.
    fn on_lend_beat(&mut self, b: crate::lend::LendBeat) -> Option<Option<Failure>> {
        self.on_idle_reply(b.idle);
        if let Some(end) = b.end {
            return Some(self.lend_ended(end));
        }
        if let Some(token) = b.token.filter(|t| !t.is_empty()) {
            if let Some(borrow) = self.borrow.as_mut() {
                borrow.kyber.token = token.clone();
            }
            self.renew_kyber(token);
        }
        if let Some(borrow) = self.borrow.as_mut()
            && borrow.until != b.until
        {
            info!("prêt : fin prévue {:?} → {:?}", borrow.until, b.until);
            borrow.until = b.until;
        }
        if b.notice.is_some() && b.notice != self.lend_notice {
            let notice = b.notice.expect("préavis");
            let host = self.borrow.as_ref().map(|b| b.host_name().to_string()).unwrap_or_default();
            info!("prêt : préavis {:?}, fin à {}", notice.reason, notice.at);
            self.platform.on_lend_notice(&notice, &notice.text(i18n::current(), &host));
        }
        self.lend_notice = b.notice;
        if b.title.is_some() {
            self.title_asked = true;
            self.title_changed(b.title);
        }
        None
    }

    /// Le prêt finit la session : sa raison (texte de link-ui), ou rien pour
    /// l'ordinateur rendu (fin voulue).
    fn lend_ended(&mut self, end: crate::lend::LendEnd) -> Option<Failure> {
        let host = self.borrow.as_ref().map(|b| b.host_name().to_string()).unwrap_or_default();
        let text = match end {
            crate::lend::LendEnd::Idle => self.idle_ended().text(i18n::current()),
            _ => end.text(i18n::current(), &host),
        };
        info!("prêt : fin {end:?}");
        self.lend_end = Some((end, text.clone()));
        end.is_failure().then(|| text.into())
    }

    /// Session d'emprunt qui échoue sans que le prêt l'ait dit (Kyber coupé
    /// par la Station à la fin) : la Station est interrogée une fois, vite ;
    /// si c'est le prêt qui a fini, sa raison remplace celle de Kyber.
    fn lend_reason(&mut self, f: Failure) -> Failure {
        if self.lend_end.is_some() {
            return f;
        }
        let (Some(b), Some(console)) = (self.borrow.clone(), self.console.clone()) else { return f };
        let end = match console.lend_beat_within(&b.lend, &b.secret, None, Duration::from_secs(3)) {
            Ok(beat) => {
                self.on_idle_reply(beat.idle);
                beat.end
            }
            Err(ConsoleError::Http { status, .. }) if lend_gone(status) => Some(crate::lend::LendEnd::Stopped),
            Err(_) => None,
        };
        match end {
            Some(end) => {
                info!("la session finit par le prêt ({})", f.text);
                self.lend_ended(end).unwrap_or(f)
            }
            None => f,
        }
    }

    /// Par le relais : le tunnel ouvert tout de suite (raison claire s'il ne
    /// s'ouvre pas), tenu pour toute la session ; le chemin dit à la
    /// plateforme, puis regardé toutes les 5 s. Sans relais : « Direct ».
    fn open_relay(&mut self, console: &Arc<Console>) -> Result<(), Failure> {
        if console.relay().is_some() {
            let c = console.clone();
            let opened = self.step("tunnel du relais", RELAY_OPEN_WITHIN, move || c.relay_tunnel()).map_err(|cut| self.cut_failure(cut))?;
            let Some(r) = opened else { return Ok(()) };
            let tunnel = r.map_err(|e| self.relay_failure(e))?;
            info!("par le relais {} vers {}", tunnel.route().server, tunnel.route().station);
            self.relay_tunnel = Some(tunnel);
            self.route_check_at = Some(Instant::now() + ROUTE_CHECK);
        }
        self.announce_route();
        Ok(())
    }

    /// La connexion directe hors de chez soi : cherchée pendant que la session
    /// s'ouvre par le relais, sans rien attendre. Une Station d'avant (`None`) :
    /// rien, pas même la limite de taille des paquets.
    fn start_direct(&mut self, console: &Arc<Console>, info: Option<&crate::direct::DirectInfo>) {
        let (Some(tunnel), Some(info)) = (&self.relay_tunnel, info) else { return };
        tunnel.cap_packets();
        if !info.allowed {
            info!("connexion directe : pas permise ({})", info.reason.as_deref().unwrap_or("?"));
        }
        self.direct = Some(tunnel.direct(console.clone(), self.direct_wanted(), info.allowed()));
        self.follow_direct();
    }

    /// PyroWave reste sur le relais : ses débits ne laissent aucune marge.
    fn direct_wanted(&self) -> bool {
        self.params.direct && self.effective().codec != Codec::PyroWave
    }

    /// Ce que devient la connexion directe : l'état, le chemin, l'avis.
    fn follow_direct(&mut self) {
        let wanted = self.direct_wanted();
        let Some(pilot) = &self.direct else { return };
        pilot.set(wanted);
        let state = if self.params.direct && !wanted { crate::direct::DirectState::PyroWave } else { pilot.state() };
        // Tout de suite, dans les deux sens : l'état du pilote ne suit qu'ensuite.
        let direct = self.relay_tunnel.as_ref().is_some_and(|t| t.in_direct());
        if std::mem::replace(&mut self.in_direct, direct) != direct {
            self.announce_route();
        }
        if self.direct_said == Some(state) {
            return;
        }
        self.direct_said = Some(state);
        self.platform.on_direct(state);
        let text = self.direct_notices.state(state, i18n::current());
        self.announce_route();
        if let Some(text) = text {
            self.platform.on_direct_notice(&text);
        }
    }

    /// Où kyclient joint Kyber : par le relais, le point d'écoute du tunnel
    /// sur la boucle locale (TCP et UDP, même numéro) ; sinon l'adresse
    /// préférée de la Station (`kyber_host` de `prepare`), ou celle d'Admin,
    /// avec le port donné par Admin. `holder` : par le relais, à qui sont ces flux.
    fn kyber_endpoint(&mut self, console: &Console, preferred: Option<&str>, port: u16, holder: Option<String>) -> Result<(String, u16), Failure> {
        match &self.relay_tunnel {
            None => match preferred {
                Some(host) if host != console.host() => {
                    info!("image par l'adresse préférée de l'ordinateur : {host} (Admin : {})", console.host());
                    Ok((host.to_string(), port))
                }
                _ => Ok((console.host().to_string(), port)),
            },
            Some(t) => {
                let l = t.kyber(port, holder).map_err(|e| self.relay_failure(e))?;
                let port = l.port();
                self.relay_kyber = Some(l);
                Ok(("127.0.0.1".to_string(), port))
            }
        }
    }

    /// Le flux de la caméra de l'image en cours (`None` : plus d'image) ;
    /// l'app l'apprend quand l'offre change.
    fn camera_offer(&mut self, uplink: Option<kyclient::uplink::Uplink>) {
        if self.camera.set_uplink(uplink) {
            self.platform.on_camera_offer(self.camera.offered());
        }
    }

    /// Le chemin à la plateforme quand il change (arrondi à 0,5 ms).
    fn announce_route(&mut self) {
        self.camera.set_relay(self.relay_tunnel.is_some());
        let route = match &self.relay_tunnel {
            Some(t) => t.route_info().rounded(),
            None => crate::relay::RouteInfo::direct(),
        };
        if self.last_route.as_ref() == Some(&route) {
            return;
        }
        if self.last_route.as_ref().is_none_or(|r| r.transport != route.transport) {
            info!("chemin : {}", route.transport.label(Lang::Fr));
            // Un aller-retour plus long n'est pas un réseau chargé.
            self.adaptive.new_path();
            self.path_moved = self.last_route.is_some();
        }
        self.last_route = Some(route.clone());
        self.platform.on_route(&route);
    }

    /// Signe de vie de l'invité, toutes les `seconds` : rôle, jeton de Kyber,
    /// écran, fin. Une Station qui ne connaît plus l'invité (404) finit la
    /// session ; une Station indisponible (503 : Kyber sans clé de jetons) ou
    /// injoignable est réessayée, 20 s au plus (voir [`beat_outcome`]).
    fn spawn_share_beat(&self, seconds: u64) {
        let Some(g) = self.guest.clone() else { return };
        let console = self.console.clone().expect("console");
        let tx = self.tx.clone();
        self.spawn_guest_beat(
            "kybernow-partage",
            seconds,
            move |idle| console.share_beat_within(&g.joined.guest, &g.joined.secret, idle, BEAT_WITHIN),
            move |reply, since_ok| {
                let failed = reply.as_ref().err().map(|e| e.text(Lang::Fr));
                match beat_outcome(reply, since_ok) {
                    BeatOutcome::Reply(b) => {
                        let end = b.end.is_some();
                        let _ = tx.send(Msg::ShareBeat(b));
                        end
                    }
                    BeatOutcome::Gone(end) => {
                        warn!("signe de vie de l'invité : la Station ne le connaît plus");
                        let _ = tx.send(Msg::ShareGone(end));
                        true
                    }
                    BeatOutcome::Retry => {
                        warn!("signe de vie de l'invité : {} (nouvel essai)", failed.unwrap_or_default());
                        false
                    }
                    BeatOutcome::Lost => {
                        warn!("signe de vie de l'invité : sans réponse depuis {} s", GUEST_BEAT_LIMIT.as_secs());
                        let _ = tx.send(Msg::Fail(t("share.lost", &[]).into()));
                        true
                    }
                }
            },
        );
    }

    /// Réponse du signe de vie de l'invité : la fin, le jeton de Kyber
    /// renouvelé (pour ses reconnexions), le rôle changé par l'hôte.
    fn on_share_beat(&mut self, b: ShareBeat) -> Option<Failure> {
        self.on_idle_reply(b.idle);
        // Une fin : rien d'autre (le jeton est nul).
        if let Some(end) = b.end {
            return Some(self.share_ended(end));
        }
        if let Some(token) = b.token.filter(|t| !t.is_empty()) {
            if let Some(g) = self.guest.as_mut() {
                g.joined.kyber.token = token.clone();
            }
            self.renew_kyber(token);
        }
        let mut open_inputs = false;
        if b.role != self.share_role {
            let previous = std::mem::replace(&mut self.share_role, b.role);
            info!("partage : rôle {previous:?} → {:?}", b.role);
            self.focus.set_rights(b.role.rights());
            self.platform.on_share_role(b.role, Some(previous));
            // Un spectateur devient joueur : ses entrées s'ouvrent avec une
            // image neuve (Kyber les ouvre au démarrage de l'image).
            open_inputs = b.role.plays() && !self.stream_input && self.streaming.is_some();
        }
        if let Some(image) = b.image {
            self.share_image_changed(image);
        }
        // L'enregistrement de l'hôte : l'invité le voit.
        if let Some(rec) = b.recording {
            let computer = self.guest.as_ref().map(|g| g.joined.computer.clone()).unwrap_or_default();
            self.recording_changed(rec, crate::recording::Viewer::Guest(&computer));
        }
        let current = self.guest.as_ref().map(|g| g.joined.display.id);
        match b.display {
            // L'écran partagé a changé (refait par l'hôte) : Kyber ne change
            // l'écran d'une session qu'à une nouvelle connexion.
            Some(d) if Some(d.id) != current && d.id != 0 => self.switch_share_display(d),
            _ if open_inputs => {
                info!("partage : entrées ouvertes, image relancée");
                self.restart_streaming(Duration::from_millis(300));
            }
            _ => {}
        }
        None
    }

    /// L'écran du partage a changé : l'invité quitte sa session de Kyber et
    /// s'y reconnecte avec le jeton du dernier signe de vie (il porte le
    /// nouvel écran) ; l'image repart sur le nouvel écran (`on_screens`,
    /// premières images, image), sans fin de session.
    fn switch_share_display(&mut self, d: ShareDisplay) {
        let Some(g) = self.guest.as_mut() else { return };
        info!("partage : nouvel écran {} ({}×{}), reconnexion à Kyber", d.id, d.width, d.height);
        g.joined.display = d;
        if g.joined.watch.is_some() {
            self.watch_display.store(d.id, Ordering::Relaxed);
        }
        let token = g.joined.kyber.token.clone();
        let mode = Mode { width: d.width, height: d.height, refresh: d.refresh.max(1) };
        self.requested = mode;
        self.single_mode = mode;
        self.stream_mode = mode;
        if let Some(p) = self.prepared.as_mut() {
            p.applied = (d.width > 0 && d.height > 0).then_some(mode);
        }
        self.platform.on_mode(mode, false);
        self.stop_streaming();
        self.start_at = None;
        self.wait_until = None;
        self.keyframe = None;
        // La liste revient avec la connexion.
        self.displays.clear();
        self.share_reconnecting = true;
        if let Some(c) = &self.client {
            let _ = c.disconnect();
            let _ = c.update_credentials(AuthCredentials::Jwt { token });
            if let Err(e) = c.connect() {
                let _ = self.tx.send(Msg::Fail(Failure::kyber(t("session.connect_failed", &[("reason", &e.to_string())]))));
            }
        }
    }

    /// L'image de l'invité a changé (ou arrive) : à la plateforme, avec l'avis.
    fn share_image_changed(&mut self, image: ShareImage) {
        if self.share_image.as_ref() == Some(&image) {
            return;
        }
        let previous = self.share_image.replace(image.clone());
        info!(
            "partage : image {} demandée, reçue {} ({}, {:?}{})",
            image.quality.as_str(),
            image.size().map_or_else(|| "pas encore sue".to_string(), |(w, h, f)| format!("{w}×{h} à {f} Hz")),
            match image.follows_host {
                Some(true) => "celle de l'hôte",
                Some(false) => "à part",
                None => "?",
            },
            image.reason,
            image.codec.as_ref().map(|c| format!(", {c}")).unwrap_or_default()
        );
        let notice = image.notice(previous.as_ref(), i18n::current());
        self.platform.on_share_image(&image, previous.as_ref(), notice.as_deref());
    }

    /// « Qualité de l'image » choisie par l'invité : dite à la Station sur un
    /// fil d'appel ; l'image reçue revient par le fil de session.
    fn ask_share_quality(&mut self, quality: ShareQuality) {
        let (Some(g), Some(console)) = (self.guest.clone(), self.console.clone()) else {
            info!("qualité d'image d'invité demandée hors d'une session d'invité : ignorée");
            return;
        };
        info!("partage : qualité {} demandée", quality.as_str());
        // Le dernier choix de l'invité gagne : une demande refusée (trop
        // tôt) n'est réessayée que si aucune autre n'est venue entre-temps.
        let ticket = self.quality_asked.fetch_add(1, Ordering::SeqCst) + 1;
        let latest = self.quality_asked.clone();
        let alive = self.alive.clone();
        let tx = self.tx.clone();
        let label = journal::current();
        std::thread::Builder::new()
            .name("kybernow-qualite".into())
            .spawn(move || {
                journal::resume(label);
                // Avec « Auto », ce que l'appareil a mesuré à `join`.
                let image = ask_quality(
                    || console.share_quality_or_wait(&g.joined.guest, &g.joined.secret, quality, g.joined.auto.as_ref()),
                    std::thread::sleep,
                    || alive.load(Ordering::Relaxed) && latest.load(Ordering::SeqCst) == ticket,
                );
                if let Some(image) = image {
                    let _ = tx.send(Msg::ShareImage(image));
                }
            })
            .expect("fil de la qualité");
    }

    /// Regarder : « Écran » choisi (sur un fil d'appel) ; la réponse arrive
    /// comme un signe de vie ([`Self::on_share_beat`] : jeton, puis nouvel
    /// écran et reconnexion).
    fn ask_watch_screen(&mut self, display: u32) {
        let (Some(g), Some(console)) = (self.guest.clone(), self.console.clone()) else {
            info!("écran à regarder demandé hors d'une session d'invité : ignoré");
            return;
        };
        if !g.joined.watch.as_ref().is_some_and(|w| w.switch) {
            info!("écran à regarder demandé, mais l'écran de ce partage ne se change pas : ignoré");
            return;
        }
        if g.joined.display.id == display {
            return;
        }
        info!("regarder : écran {display} demandé");
        let tx = self.tx.clone();
        let alive = self.alive.clone();
        let label = journal::current();
        std::thread::Builder::new()
            .name("kybernow-ecran".into())
            .spawn(move || {
                journal::resume(label);
                match console.share_watch_display(&g.joined.guest, &g.joined.secret, display) {
                    Ok(beat) if alive.load(Ordering::Relaxed) => {
                        let _ = tx.send(Msg::ShareBeat(beat));
                    }
                    Ok(_) => {}
                    Err(e) => warn!("regarder : écran {display} refusé ({})", e.text(Lang::Fr)),
                }
            })
            .expect("fil de l'écran");
    }

    /// L'invité reçoit une image à part (à lui ou à ceux de même qualité),
    /// et la Station le sait : il peut en régler le débit et y demander des
    /// images clés sans attendre. Tant que ce n'est pas su : l'image de l'hôte.
    fn own_image(&self) -> bool {
        self.guest.is_some() && self.share_image.as_ref().is_some_and(ShareImage::own)
    }

    /// Image clé : redemandée toutes les `.0`, flux relancé au bout de `.1`.
    /// Un invité sur l'image de l'hôte : toutes les 2 s (Kyber les espace et
    /// y voit un retard), relance à 5 s ; sur son image à part : comme un
    /// hôte, relance à 5 s (chaque relance le réabonne à l'image).
    fn keyframe_timing(&self) -> (Duration, Duration) {
        match (&self.guest, self.own_image()) {
            (None, _) => (Duration::from_millis(300), Duration::from_millis(1500)),
            (Some(_), true) => (Duration::from_millis(300), Duration::from_secs(5)),
            (Some(_), false) => (Duration::from_secs(2), Duration::from_secs(5)),
        }
    }

    fn spawn_heartbeat(&self, seconds: u64) {
        if !self.host_only(HostOnly::Heartbeat) {
            return;
        }
        let console = self.console.clone().expect("console");
        let tx = self.tx.clone();
        let hb = Heartbeat {
            device_id: self.device_id.clone(),
            picture: None,
            latency_ms: None,
            profile: Some(self.params.settings.label().to_string()),
            mode_policy: Some(self.params.settings.mode_policy().to_string()),
            idle: None,
        };
        let (presence, warns) = (self.presence.clone(), self.platform.warns_idle());
        let latency = self.last_latency.clone();
        let (has_image, hidden) = (self.has_image.clone(), self.hidden.clone());
        let profile = self.profile_label.clone();
        let alive = self.alive.clone();
        let label = journal::current();
        std::thread::Builder::new()
            .name("kybernow-heartbeat".into())
            .spawn(move || {
                journal::resume(label);
                let mut told = false;
                loop {
                    // La première image se dit tout de suite : sans elle, une
                    // Station Mac rallume ses écrans.
                    let until = Instant::now() + Duration::from_secs(seconds);
                    while !told && !has_image.load(Ordering::Relaxed) && alive.load(Ordering::Relaxed) && Instant::now() < until {
                        std::thread::sleep(Duration::from_millis(250));
                    }
                    if told || !has_image.load(Ordering::Relaxed) {
                        presence.nap(until.saturating_duration_since(Instant::now()));
                    }
                    if !alive.load(Ordering::Relaxed) {
                        return;
                    }
                    let mut hb = hb.clone();
                    hb.picture = picture_report(has_image.load(Ordering::Relaxed), hidden.load(Ordering::Relaxed));
                    told |= hb.picture == Some(true);
                    hb.latency_ms = latency.lock().unwrap().map(|l| (l * 10.0).round() / 10.0);
                    let (label, policy) = profile.lock().unwrap().clone();
                    hb.profile = Some(label);
                    hb.mode_policy = Some(policy);
                    hb.idle = warns.then(|| idle_report(&presence));
                    let reply = console.heartbeat(&hb);
                    // Tentative close pendant l'appel (redémarrage de la Station) : réponse périmée.
                    if !alive.load(Ordering::Relaxed) {
                        return;
                    }
                    match reply {
                        Ok(r) => {
                            let end = r.end;
                            let _ = tx.send(Msg::Beat(r));
                            if end {
                                return;
                            }
                        }
                        Err(e) => warn!("signal de vie : {}", e.text(Lang::Fr)),
                    }
                }
            })
            .expect("fil du signal de vie");
    }

    fn spawn_foreground(&self) {
        if !self.host_only(HostOnly::Foreground) {
            return;
        }
        let console = self.console.clone().expect("console");
        let platform = self.platform.clone();
        let alive = self.alive.clone();
        let label = journal::current();
        std::thread::Builder::new()
            .name("kybernow-foreground".into())
            .spawn(move || {
                journal::resume(label);
                let mut last = None;
                loop {
                    std::thread::sleep(Duration::from_secs(1));
                    if !alive.load(Ordering::Relaxed) {
                        return;
                    }
                    let answer = console.foreground();
                    // L'appel a pu durer (jeton renouvelé) : pas de rappel à
                    // l'app après la fin de la session (COEUR-22).
                    if !alive.load(Ordering::Relaxed) {
                        return;
                    }
                    if let Ok(f) = answer {
                        let game = f.known && f.game;
                        if last != Some(game) {
                            info!(
                                "ordinateur : {}",
                                if game { "jeu en plein écran" } else { "pas de jeu en plein écran" }
                            );
                            platform.on_game_fullscreen(game);
                            last = Some(game);
                        }
                    }
                }
            })
            .expect("fil du premier plan");
    }

    /// Réglages du flux en cours : ceux de la session, moins le repli.
    fn effective(&self) -> StreamSettings {
        let mut s = self.params.settings.clone();
        if self.guest.is_none() {
            let caps = self.capabilities().unwrap_or_default();
            s = crate::profile::pyrowave_format(&s, caps, self.station_pyrowave && !self.pyrowave_failed, self.relay_tunnel.is_some());
        }
        if self.fallback >= 2 {
            s.yuv444 = false;
        }
        if self.hdr_format_on() {
            s = crate::profile::hdr_format(&s, self.capabilities().unwrap_or(Capabilities { hevc: true, ..Capabilities::default() }));
        }
        // Après le HDR (qui voudrait le HEVC) : l'image repasse en SDR avec lui (`hdr_allowed`).
        if self.decoder_fallback.h264 && self.guest.is_none() && s.codec != Codec::PyroWave {
            s.codec = Codec::H264;
            s.yuv444 = false;
        }
        s
    }

    /// [`Session::pyrowave_failed`] : vrai si le format change (l'image est
    /// à relancer).
    fn on_pyrowave_failed(&mut self) -> bool {
        if self.pyrowave_failed || self.guest.is_some() || self.effective().codec != Codec::PyroWave {
            return false;
        }
        self.pyrowave_failed = true;
        let to = self.effective();
        warn!("PyroWave : le décodeur de l'appareil ne s'ouvre pas, {} pour le reste de la session", to.codec.label());
        self.platform.on_pyrowave_fallback(to.codec, &crate::pyrowave::fallback_text(to.codec, i18n::current()));
        true
    }

    /// [`Session::decoder_fallback`] : le format, et la définition (écran
    /// virtuel de l'hôte), relancent l'image quand ils changent.
    fn on_decoder_fallback(&mut self, f: crate::decoder::Fallback) {
        if f == self.decoder_fallback {
            return;
        }
        let (before, was) = (self.effective().codec, self.decoder_fallback);
        self.decoder_fallback = f;
        let after = self.effective().codec;
        warn!("décodeur de l'appareil : {f:?}, image en {} pour la session", after.label());
        if self.streaming.is_none() {
            // Retenu d'une session d'avant : dès le premier flux, sans avis.
            return;
        }
        if after != before {
            self.decoder_notice = Some(crate::decoder::fallback_text(before, i18n::current()));
        }
        if let Some(level) = f.level.filter(|_| f.level != was.level) {
            let mode = crate::decoder::software_mode(self.requested, level);
            if mode != self.requested && self.plan.is_empty() && self.host_only(HostOnly::Adapt) && !self.adapting && self.virtual_display() {
                self.decoder_notice.get_or_insert_with(|| t("share.image_lag", &[]));
                self.readapt(mode, false);
                return;
            }
        }
        // Déjà à la portée d'un décodeur logiciel : l'app l'a ouvert sur ce flux.
        if after == before && f.level == Some(0) {
            return;
        }
        self.restart_streaming(Duration::from_millis(300));
        if after != before && self.obtained(self.primary_screen()) {
            // Le H.264 n'a pas de HDR : la Station remet l'écran en SDR.
            self.hdr_changed();
        }
    }

    /// La fin quand le décodeur de l'appareil n'affiche rien. Rien qu'un
    /// redémarrage de la Station réparerait, sauf s'il a déjà affiché ce
    /// format : elle est alors redémarrée, une fois.
    fn decoder_failure(&self, decoded_before: bool) -> Failure {
        let cause = (decoded_before && !self.station_restarted).then_some(Cause::NoImage);
        Failure { text: self.decoder_failure_text(), cause, relay: None }
    }

    fn decoder_failure_text(&self) -> String {
        let mut tried = vec![{
            let mut asked = self.params.settings.codec;
            if asked == Codec::PyroWave {
                asked = crate::profile::pyrowave_fallback(self.capabilities().unwrap_or_default());
            }
            asked
        }];
        let now = self.effective().codec;
        if !tried.contains(&now) {
            tried.push(now);
        }
        // Un invité lit le format de l'hôte : rien à choisir chez lui.
        if self.guest.is_some() {
            return t("share.unreadable", &[("format", now.label())]);
        }
        crate::decoder::failed_text(&tried, self.capabilities().unwrap_or_default(), i18n::current())
    }

    /// Débit du profil pour le flux en cours : sur la somme des pixels par
    /// seconde des écrans quand il y en a plusieurs.
    fn profile_bitrate(&self) -> u32 {
        // Format effectif : PyroWave a son propre débit de base.
        let settings = self.effective();
        if self.streams.len() > 1 {
            let rate: f64 = self
                .streams
                .iter()
                .map(|s| f64::from(s.display.width.max(0)) * f64::from(s.display.height.max(0)) * f64::from(s.refresh.max(1)))
                .sum();
            return settings.bitrate_for_pixel_rate(rate);
        }
        // Un invité sur son image à part : le débit de cette image.
        if self.own_image()
            && let Some((w, h, f)) = self.share_image.as_ref().and_then(ShareImage::size)
        {
            return settings.bitrate(w, h, f);
        }
        let m = self.stream_mode;
        settings.bitrate(m.width, m.height, m.refresh)
    }

    /// Débit adaptatif : l'interrupteur des réglages (`settings.adaptive`,
    /// profil comme débit réglé à la main), sur l'image de l'hôte ; l'image
    /// à part d'un invité est ajustée par la Station (correctif 0020).
    /// En pause en PyroWave : son image a besoin de tout son débit, et la
    /// définition ramenée l'ajuste déjà au lien ([`Self::watch_pyrowave`]).
    fn auto_bitrate(&self) -> bool {
        self.params.settings.adaptive && !self.visitor() && self.effective().codec != Codec::PyroWave
    }

    fn effective_bitrate(&self) -> u32 {
        self.target_bitrate().bitrate
    }

    /// Le débit demandé à l'ordinateur et ce qui le fixe (Statistiques,
    /// « Débit visé ») : débit du profil (PyroWave : celui dont l'image a
    /// besoin), débit automatique, repli, plafond de l'app, dans cet ordre.
    fn target_bitrate(&self) -> TargetBitrate {
        let base = self.pyrowave_bitrate(self.profile_bitrate());
        let encoder_cap = self.encoder_cap();
        let capped = encoder_cap.map_or(base, |c| base.min(c));
        let auto = self.auto_bitrate();
        let fallback_cap = if self.fallback >= 1 { self.params.recovery.fallback_bitrate } else { None };
        TargetBitrate::compute(TargetInputs {
            base,
            adaptive: auto.then(|| self.adaptive.bitrate(capped)),
            encoder_cap,
            fallback_cap,
            app_cap: self.bitrate_cap,
            manual: !self.params.settings.adaptive,
            pyrowave_paused: !auto
                && self.params.settings.adaptive
                && !self.visitor()
                && self.effective().codec == Codec::PyroWave,
            repair_pm: self.repair.map(|r| (r * 1000.0).round() as u32),
        })
    }

    /// Plafond de l'encodeur de l'ordinateur pour le flux en cours, en bit/s
    /// (tous les écrans) : le plus bas du plafond gardé par l'app
    /// (`StreamSettings::encoder_max`) et du débit redescendu pendant la
    /// session. Jamais en PyroWave (ses propres plafonds).
    fn encoder_cap(&self) -> Option<u32> {
        if self.effective().codec == Codec::PyroWave {
            return None;
        }
        let per_screen = match (self.params.settings.encoder_max, self.encoder_step) {
            (Some(a), Some(b)) => a.min(b),
            (a, b) => a.or(b)?,
        };
        Some(encoder_cap_of(per_screen, self.streams.len()))
    }

    /// Image refusée au départ : 50 Mbit/s de moins par écran, 50 au plus
    /// bas (docs/profil-auto.md, « L'encodeur de l'ordinateur »). `None` :
    /// déjà au plus bas, PyroWave, ou un invité sur l'image de l'hôte.
    fn step_encoder_down(&mut self) -> Option<u32> {
        if self.visitor() || self.effective().codec == Codec::PyroWave {
            return None;
        }
        let screens = self.streams.len().max(1) as u32;
        let now = TargetBitrate::mbps(self.effective_bitrate()) / screens;
        let next = now.checked_sub(ENCODER_STEP_MBPS).filter(|&n| n >= ENCODER_STEP_MBPS)?;
        self.encoder_step = Some(next);
        self.ceiling_pending = true;
        Some(next)
    }

    /// Le débit visé de la seconde, pour les Statistiques : seulement quand
    /// la session règle le débit de l'image en cours (pas un invité sur
    /// l'image de l'hôte) et que l'image passe.
    fn stats_target(&self) -> Option<TargetBitrate> {
        if self.streaming.is_none() || self.guest.is_some() && !self.own_image() {
            return None;
        }
        Some(self.target_bitrate())
    }

    /// PyroWave (docs/pyrowave.md) : un profil reçoit au moins le débit
    /// dont l'image a besoin ([`crate::pyrowave::needed_mbps`], netteté
    /// pleine), jamais plus que le plafond de la session : la définition a
    /// été ramenée pour y tenir. Inchangé hors PyroWave.
    fn pyrowave_bitrate(&self, b: u32) -> u32 {
        let s = self.effective();
        if s.codec != Codec::PyroWave || self.guest.is_some() {
            return b;
        }
        let modes: Vec<Mode> = if self.streams.len() > 1 {
            self.streams
                .iter()
                .map(|st| Mode { width: st.display.width.max(0) as u32, height: st.display.height.max(0) as u32, refresh: st.refresh })
                .collect()
        } else {
            vec![self.stream_mode]
        };
        pyrowave_session_bitrate(b, s.profile.is_some(), crate::pyrowave::needed_mbps(&modes, s.yuv444), self.pyrowave_ceiling())
    }

    /// Le plafond PyroWave de la session, en Mbit/s
    /// ([`crate::pyrowave::ceiling`]) : « Débit maximal » de la Station, débit
    /// du lien donné par l'app, débit réglé à la main (format sans profil).
    /// `None` hors PyroWave, pour un invité ou un emprunt, ou sans plafond connu.
    fn pyrowave_ceiling(&self) -> Option<u32> {
        if self.visitor() {
            return None;
        }
        let s = self.effective();
        if s.codec != Codec::PyroWave {
            return None;
        }
        let link = self.link_mbps.load(Ordering::Relaxed);
        crate::pyrowave::ceiling(self.station_pyrowave_max, (link > 0).then_some(link), s.profile.is_none().then_some(s.mbps))
    }

    /// PyroWave : le mode et le plan à demander à la Station pour `mode` et
    /// `plan` (ceux de l'appareil), ramenés pour tenir dans le plafond ;
    /// `None` s'ils y tiennent, hors PyroWave ou sans écran virtuel.
    fn pyrowave_lowering(&self, mode: Mode, plan: &[PlannedScreen]) -> Option<(Mode, Vec<PlannedScreen>, crate::pyrowave::Lowered)> {
        if !self.params.virtual_display {
            return None;
        }
        let ceiling = self.pyrowave_ceiling()?;
        pyrowave_request(mode, plan, self.effective().yuv444, ceiling)
    }

    /// La définition ramenée en place : l'avis aux apps quand elle change.
    fn set_lowered(&mut self, lowered: Option<crate::pyrowave::Lowered>) {
        if self.lowered != lowered {
            self.lowered = lowered;
            self.notice(Notice::ResolutionLowered { lowered });
        }
    }

    /// PyroWave : le plafond ou le format a changé. Si la définition à
    /// demander n'est plus celle en place, l'écran virtuel est refait
    /// (comme une adaptation, ou la session refaite à plusieurs écrans) ;
    /// `true` dans ce cas. Si seul le plafond change, l'avis le dit.
    fn refit_pyrowave(&mut self) -> bool {
        if self.visitor() || self.pyrowave_ceiling().is_none() && self.lowered.is_none() {
            return false;
        }
        if !self.host_only(HostOnly::Adapt) || self.streaming.is_none() || self.adapting || !self.virtual_display() {
            return false;
        }
        let want = self.pyrowave_lowering(self.requested, &self.plan).map(|l| l.2);
        let dims = |l: Option<crate::pyrowave::Lowered>| l.map(|l| (l.width, l.height, l.refresh));
        if dims(want) == dims(self.lowered) {
            self.set_lowered(want);
            return false;
        }
        info!("PyroWave : plafond ou format changé, définition redemandée ({:?} → {:?})", dims(self.lowered), dims(want));
        self.refitting = true;
        if self.plan.is_empty() {
            self.readapt(self.requested, false);
        } else {
            self.replan(false);
        }
        true
    }

    /// La seconde où le chemin a changé ne se juge pas : elle mêle les deux
    /// allers-retours, et celui d'avant, gardé pour repos, ferait passer le
    /// nouveau chemin pour un réseau chargé.
    fn judge_second(&mut self, second: &Second) {
        if std::mem::take(&mut self.path_moved) {
            self.adaptive.new_path();
        } else {
            self.adapt_bitrate(second);
        }
    }

    /// Une seconde de plus pour le débit automatique. En pause quand l'app
    /// plafonne le débit (fenêtre cachée, arrière-plan) : ce qui passe alors
    /// ne dit rien du réseau.
    fn adapt_bitrate(&mut self, second: &Second) {
        self.watch_pyrowave(second);
        if !self.auto_bitrate() || self.streaming.is_none() || self.bitrate_cap.is_some() || self.hidden.load(Ordering::Relaxed) {
            return;
        }
        let need = self.profile_bitrate();
        let before = self.adaptive.bitrate(need);
        if self.adaptive.second(second, need).is_some() {
            let after = self.adaptive.bitrate(need);
            if after != before {
                info!(
                    "débit automatique : {} → {} Mb/s (profil {} Mb/s, aller-retour {} ms, {} paquets perdus)",
                    before / 1_000_000,
                    after / 1_000_000,
                    need / 1_000_000,
                    second.rtt_ms.map_or("?".to_string(), |r| format!("{r:.0}")),
                    second.lost_packets,
                );
                self.apply_bitrate();
            }
        }
    }

    /// Canal de retour : la réparation que la Station envoie. Au-delà de la
    /// part que le profil lui laisse (30 %), le débit demandé baisse
    /// d'autant ([`TargetInputs::repair_pm`]) ; redemandé quand il bouge de
    /// 5 % ou plus, ou quand la réparation tient de nouveau dans sa part.
    fn follow_repair(&mut self, second: &Second) {
        let Some((sent, aimed)) = second.feedback.and_then(|f| Some((f.repair_ratio?, f.repair_aimed))) else {
            return;
        };
        let share = self.repair_share.second(sent, aimed);
        let last = self.repair;
        let before = self.effective_bitrate();
        self.repair = Some(share);
        let after = self.effective_bitrate();
        let back = share <= REPAIR_BUDGET && last.is_some_and(|l| l > REPAIR_BUDGET);
        if after != before && (back || after.abs_diff(before) as f64 >= f64::from(before.max(1)) * 0.05) {
            info!("réparation des images à {:.0} % : débit {} → {} Mb/s", share * 100.0, before / 1_000_000, after / 1_000_000);
            self.apply_bitrate();
        } else if after != before {
            // Trop peu pour le redemander : le débit en place reste le bon.
            self.repair = last;
        }
    }

    /// PyroWave : le débit automatique est en pause, mais le réseau reste
    /// observé. Chargé [`PYROWAVE_STRAIN`] secondes d'affilée, l'avis
    /// [`Notice::PyroWaveStrained`] propose de passer en HEVC, une fois.
    fn watch_pyrowave(&mut self, second: &Second) {
        if self.pyrowave_strain_told
            || self.visitor()
            || self.streaming.is_none()
            || self.bitrate_cap.is_some()
            || self.hidden.load(Ordering::Relaxed)
            || self.effective().codec != Codec::PyroWave
        {
            self.pyrowave_strain = 0;
            return;
        }
        match self.adaptive.watch(second) {
            Load::Loaded | Load::Heavy => self.pyrowave_strain += 1,
            Load::Clean | Load::Light => self.pyrowave_strain = 0,
            Load::Unknown => {}
        }
        if self.pyrowave_strain >= PYROWAVE_STRAIN {
            info!("PyroWave : le réseau sature depuis {PYROWAVE_STRAIN} s, « Passer en HEVC » proposé");
            self.pyrowave_strain_told = true;
            self.pyrowave_strain = 0;
            self.notice(Notice::PyroWaveStrained);
        }
    }

    fn apply_bitrate(&self) {
        // Débit de l'image de l'hôte : réservé à l'hôte ; un invité règle
        // celui de son image à part (Kyber le borne).
        if !self.own_image() && !self.host_only(HostOnly::Bitrate) {
            return;
        }
        if self.streaming.is_some() {
            if let Some(c) = &self.client {
                let _ = c.set_bitrate(self.effective_bitrate());
            }
        }
    }

    fn event_loop(&mut self) -> Option<Failure> {
        let mut next_second = Instant::now() + Duration::from_secs(1);
        loop {
            match self.rx.recv_timeout(Duration::from_millis(100)) {
                Ok(Msg::Stop) => return None,
                Ok(Msg::Fail(e)) => return Some(e),
                Ok(Msg::KeyframeNeeded) => self.request_keyframe(),
                Ok(Msg::KeyframeLost) => {
                    if self.keyframe.is_none() && self.streaming.is_some() {
                        let now = Instant::now();
                        self.keyframe = Some((now, now));
                        // D'abord une reprise sans image clé ; la veille
                        // redemande ensuite une image clé (`watch_image`).
                        if !self.repair() {
                            self.request_keyframe();
                        }
                    }
                }
                Ok(Msg::KeyframeRecovered) => {
                    if let Some((asked, _)) = self.keyframe.take() {
                        info!("image reprise en {} ms", asked.elapsed().as_millis());
                    }
                }
                Ok(Msg::Settings(_)) if !self.host_only(HostOnly::Settings) => {}
                Ok(Msg::PickDisplay(_)) if !self.host_only(HostOnly::PickDisplay) => {}
                Ok(Msg::Settings(mut s)) => {
                    let before = self.effective();
                    // Le HDR est un choix à part (`set_hdr`) : un profil le garde.
                    s.hdr = self.params.settings.hdr;
                    // Un autre format choisi à la main : celui de l'appareil repart de zéro.
                    if s.codec != self.params.settings.codec {
                        self.decoder_fallback = crate::decoder::Fallback::default();
                    }
                    self.params.settings = s.clone();
                    // Profil choisi à la main : le repli de la session repart de zéro,
                    // le débit automatique aussi.
                    self.fallback = 0;
                    self.lives.spare = false;
                    self.adaptive = AdaptiveBitrate::new();
                    *self.profile_label.lock().unwrap() = (s.label().to_string(), s.mode_policy().to_string());
                    // Multi-écrans : le nombre d'écrans suit le profil tout de suite.
                    if let Some(screens) = self.screens.clone()
                        && self.wanted_plan(&screens) != self.plan
                    {
                        info!("profil : {} (le nombre d'écrans change)", s.label());
                        self.refresh_restore_offer();
                        self.replan(false);
                        continue;
                    }
                    let after = self.effective();
                    let restart = before.codec != after.codec || before.yuv444 != after.yuv444 || before.reliable != after.reliable;
                    info!("profil : {} ({})", s.label(), if restart { "flux relancé" } else { "débit seul" });
                    self.refresh_restore_offer();
                    // PyroWave : un autre format ou débit peut changer la
                    // définition ramenée (l'écran virtuel est alors refait).
                    if self.refit_pyrowave() {
                        continue;
                    }
                    if self.streaming.is_some() {
                        if restart {
                            self.restart_streaming(Duration::from_millis(300));
                        } else {
                            self.apply_bitrate();
                        }
                    }
                }
                Ok(Msg::BitrateCap(cap)) => {
                    self.bitrate_cap = cap;
                    self.apply_bitrate();
                }
                Ok(Msg::PyroWaveFailed) => {
                    if self.on_pyrowave_failed() && !self.refit_pyrowave() && self.streaming.is_some() {
                        self.restart_streaming(Duration::from_millis(300));
                    }
                }
                Ok(Msg::LinkMbps) => {
                    if !self.refit_pyrowave() {
                        self.apply_bitrate();
                    }
                }
                Ok(Msg::DecoderRetrying(decoded_before)) => {
                    self.decoder_trouble = Some(decoded_before);
                    // Rouvert par l'app, il attend une image clé : pas une perte à réparer.
                    self.keyframe = None;
                    if self.image_deadline.is_some() {
                        self.image_deadline = Some(Instant::now() + Duration::from_secs(4));
                    }
                }
                Ok(Msg::DecoderFallback(f)) => self.on_decoder_fallback(f),
                Ok(Msg::DecoderFailed(decoded_before)) => return Some(self.decoder_failure(decoded_before)),
                Ok(Msg::DecodedSize(w, h)) => self.decoded(w, h),
                Ok(Msg::PickDisplay(id)) => {
                    if self.streaming.as_ref().map(|d| d.id) != Some(id) {
                        self.picked = Some(id);
                        self.restart_streaming(Duration::from_millis(300));
                    }
                }
                Ok(Msg::SetMode(mode)) => self.adapt(mode),
                Ok(Msg::Follow) => self.follow_chosen(),
                Ok(Msg::Window(size)) => {
                    if self.follow.as_mut().is_some_and(|f| f.window(size, Instant::now())) {
                        self.platform.on_follow(&FollowNotice::Cleared);
                    }
                }
                Ok(Msg::WindowDragging(on)) => {
                    if let Some(f) = self.follow.as_mut() {
                        f.dragging(on, Instant::now());
                    }
                }
                Ok(Msg::WindowFullScreen(on)) => {
                    if self.follow.as_mut().is_some_and(|f| f.full_screen(on)) {
                        self.platform.on_follow(&FollowNotice::Cleared);
                    }
                }
                Ok(Msg::FollowAnswer(yes)) => {
                    if let Some(f) = self.follow.as_mut() {
                        f.answer(yes, Instant::now());
                    }
                }
                Ok(Msg::FollowChecked(size, rebuild, game)) => self.follow_checked(size, rebuild, game),
                Ok(Msg::Resized(mode, result)) => self.resized(mode, result),
                Ok(Msg::SetDirect(on)) => {
                    self.params.direct = on;
                    self.follow_direct();
                }
                Ok(Msg::SetHdr(hdr)) => {
                    if self.guest.is_none() && self.params.settings.hdr != hdr {
                        info!("HDR {}", if hdr { "allumé" } else { "éteint" });
                        self.params.settings.hdr = hdr;
                        self.hdr_changed();
                    }
                }
                Ok(Msg::ScreenHdr(screen, hdr, luminance)) => {
                    let before = (self.device_hdr(screen), self.device_luminance(screen));
                    match self.screens.as_mut() {
                        Some(list) => {
                            if let Some(d) = list.list.get_mut(screen) {
                                d.hdr = hdr;
                                d.luminance = luminance;
                            }
                        }
                        None => {
                            self.params.screen_hdr = hdr;
                            self.params.screen_luminance = luminance;
                        }
                    }
                    if before != (self.device_hdr(screen), self.device_luminance(screen)) {
                        info!("écran {screen} de l'appareil : {} {:?}", if hdr { "HDR" } else { "SDR" }, luminance);
                        self.hdr_changed();
                    }
                }
                Ok(Msg::HdrApplied(asked, ask, result)) => self.hdr_applied(asked, ask, result),
                Ok(Msg::SetScreens(screens)) => self.change_screens(screens),
                Ok(Msg::Adapted(mode, screens, result)) => self.adapted(mode, screens, result),
                Ok(Msg::RestoreMode) => self.start_restore_mode(),
                Ok(Msg::ModeRestored) => {
                    self.mode_restoring = false;
                    // La console peut répondre sans avoir rien remis (mode
                    // refusé, jeu qui insiste) : si l'image n'est pas revenue,
                    // le bouton revient.
                    self.mode_restore_until = Some(Instant::now() + Duration::from_secs(6));
                }
                Ok(Msg::Beat(reply)) => {
                    if let Some(e) = self.on_beat(reply) {
                        return Some(e);
                    }
                }
                Ok(Msg::OpenTitle(id)) => self.ask_title(id),
                Ok(Msg::TitleAsked(progress)) => self.title_changed(progress),
                Ok(Msg::ShareBeat(beat)) => {
                    if let Some(e) = self.on_share_beat(beat) {
                        return Some(e);
                    }
                }
                Ok(Msg::Here) => self.idle_gone(),
                Ok(Msg::ShareGone(end)) => return Some(self.share_ended(end)),
                Ok(Msg::LendBeat(beat)) => {
                    if let Some(end) = self.on_lend_beat(beat) {
                        return end;
                    }
                }
                Ok(Msg::LendGone(end)) => return self.lend_ended(end),
                Ok(Msg::NearBeat(beat)) => {
                    if self.on_near_beat(beat) {
                        return None;
                    }
                }
                // Après le passage : la connexion d'hôte donne ou donnera l'image.
                Ok(Msg::LookEnded(_)) => {
                    if let Some(look) = &mut self.look {
                        look.over = true;
                    }
                }
                Ok(Msg::GiveBack) if self.borrow.is_some() => {
                    info!("« Rendre l'ordinateur »");
                    self.giving_back = true;
                    return None;
                }
                Ok(Msg::GiveBack) => info!("« Rendre l'ordinateur » hors d'un emprunt : ignoré"),
                Ok(Msg::ShareQuality(quality)) => self.ask_share_quality(quality),
                Ok(Msg::WatchScreen(display)) => self.ask_watch_screen(display),
                Ok(Msg::ShareImage(image)) => self.share_image_changed(image),
                Ok(Msg::NoImage) => {
                    if let Some(e) = self.no_image_restart() {
                        return Some(e);
                    }
                }
                // La réponse tardive d'un appel de la mise en route abandonné.
                Ok(Msg::StepDone(_)) => {}
                Ok(Msg::Event(e)) => {
                    if let Some(err) = self.on_event(e) {
                        return Some(err);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return None,
            }
            let now = Instant::now();
            self.settle_passage();
            self.watch_restart(now);
            self.settle_mode();
            self.follow_window(now);
            if self.streaming.is_none() {
                if let Some(at) = self.start_at {
                    if now >= at {
                        self.start_at = None;
                        self.choose_display(true);
                    }
                } else if let Some(until) = self.wait_until {
                    if now >= until {
                        self.choose_display(true);
                    }
                }
            } else if self.watch_streams(now) {
                // Une moitié morte : le flux repart, sa veille aussi.
            } else {
                self.image_back();
                if self.params.recovery.watch_image
                    && let Some(e) = self.watch_image(now)
                {
                    return Some(e);
                }
            }
            if self.decoder_notice.is_some() && self.streaming.is_some() && self.has_image.load(Ordering::Relaxed)
                && let Some(text) = self.decoder_notice.take()
            {
                self.platform.on_decoder_fallback(&text);
            }
            if self.ceiling_pending && self.streaming.is_some() && self.has_image.load(Ordering::Relaxed) {
                self.ceiling_pending = false;
                if let Some(mbps) = self.encoder_step {
                    info!("plafond de l'encodeur trouvé : {mbps} Mbit/s par écran");
                    self.notice(Notice::EncoderCeiling { mbps });
                }
            }
            if self.mute_check_at.is_some_and(|at| now >= at) {
                self.mute_check_at = None;
                self.check_muted();
            }
            if let Some(until) = self.mode_restore_until {
                if now >= until {
                    self.mode_restore_until = None;
                    self.refresh_restore_offer();
                }
            }
            self.follow_direct();
            if self.route_check_at.is_some_and(|at| now >= at) {
                self.route_check_at = Some(now + ROUTE_CHECK);
                self.announce_route();
            }
            if crate::micro::device_has_microphone()
                && let Some(state) = self.microphone.changed()
            {
                self.platform.on_microphone(state);
            }
            if now >= next_second {
                // Après un appel bloquant (retour du mode, jusqu'à 45 s) : une
                // seule « seconde », pas une rafale pour le temps perdu (COEUR-23).
                next_second = (next_second + Duration::from_secs(1)).max(now);
                let mut second = self.latency.drain();
                second.hdr = self.streaming.is_some() && self.stream_hdr.iter().any(|h| *h);
                second.lowered = self.lowered;
                second.target = self.stats_target();
                if let (Some(d), Some(t)) = (&self.direct, &second.target) {
                    d.bitrate(t.bitrate);
                }
                *self.last_latency.lock().unwrap() = second.latency_ms;
                self.platform.on_latency(second.latency_ms);
                if self.direct.is_some()
                    && let Some(text) = self.direct_notices.second(second.latency_ms, i18n::current())
                {
                    self.platform.on_direct_notice(&text);
                }
                self.follow_repair(&second);
                self.judge_second(&second);
                self.platform.on_second(&second);
            }
        }
    }

    /// Perte d'image venue du réseau : l'ordinateur répare à partir de la
    /// dernière image reçue avant elle, sans image clé s'il le peut
    /// (docs/reprise-apres-perte.md) ; l'image qui répare porte une marque
    /// sur laquelle le décodeur reprend. Faux quand seule une image clé
    /// répare : plusieurs écrans, rien reçu avant la perte, perte qui ne vient
    /// pas du réseau (décodeur en erreur, image écartée par l'app).
    fn repair(&mut self) -> bool {
        let Some(Some(last)) = self.stream_loss.as_ref().and_then(|l| l.loss_point()) else {
            return false;
        };
        let Some(c) = &self.client else { return false };
        info!("image perdue après le pts {last} : reprise demandée");
        c.recover(last).is_ok()
    }

    fn request_keyframe(&mut self) {
        if let Some(look) = self.look.as_ref().filter(|l| !l.gate.turned() && !l.over) {
            return look.session.request_keyframe();
        }
        self.ask_keyframe();
    }

    /// L'image clé de cette connexion-ci.
    fn ask_keyframe(&mut self) {
        // Un invité aussi : permise sur son image à part, espacée par Kyber
        // sur l'image de l'hôte (voir `keyframe_timing`).
        // Plusieurs flux : Kyber demande l'image clé à tous à la fois, et une
        // demande avant les premières données d'un flux laisse son encodeur
        // muet. On attend donc que chacun ait reçu quelque chose (il commence
        // par une image clé) ; la veille redemande toutes les 300 ms.
        if self.streams.len() > 1
            && let Some(i) = self.first_data.iter().position(|f| !f.load(Ordering::Relaxed))
        {
            if !self.keyframe_held_logged {
                self.keyframe_held_logged = true;
                info!("image clé pas encore demandée : l'écran {} n'a encore rien reçu", self.streams[i].screen);
            }
            return;
        }
        if let Some(c) = &self.client {
            self.latency.keyframe_requested();
            let _ = c.request_keyframe();
        }
    }

    /// Une image est là : les relances sans image repartent de zéro, que la veille soit au cœur ou à l'app. Trois de
    /// suite au plus, pas trois sur toute la session (une relance de temps en temps finissait par l'arrêter).
    fn image_back(&mut self) {
        if !self.has_image.load(Ordering::Relaxed) {
            return;
        }
        self.decoder_trouble = None;
        if self.no_image > 0 {
            info!("image revenue après {} relance(s) sans image", self.no_image);
            self.no_image = 0;
        }
    }

    /// Le fil du son ou de l'image est mort en pleine session : le flux est
    /// relancé une fois (Kyber ne relance pas l'un sans l'autre), et s'il
    /// retombe, la personne le sait et l'autre moitié continue. Vrai : relancé.
    fn watch_streams(&mut self, now: Instant) -> bool {
        let Some((half, act)) = self.lives.check(now) else { return false };
        let (name, key) = match half {
            Half::Sound => ("son", Some("session.sound_lost")),
            Half::Image => ("image", Some("session.image_lost")),
            // Les autres écrans vont bien : ce n'est pas « l'image ».
            Half::Others => ("image d'un écran secondaire", None),
        };
        let why = match act.1 {
            StreamEnd::Closed => "plus rien à lire chez Kyber, sans arrêt demandé",
            StreamEnd::Fell => "panique du fil de Kyber qui le lit",
            StreamEnd::Panicked => "panique de son gestionnaire à chaque paquet",
        };
        if act.0 {
            warn!("{name} arrêté en pleine session ({why}) : flux relancé, une fois");
            self.last_stall_restart = Some(now);
            self.restart_streaming(Duration::from_millis(300));
            // L'image part avec le son : sa durée d'absence se mesure d'ici.
            self.lives.spare |= self.has_image.load(Ordering::Relaxed);
            self.has_image.store(false, Ordering::Relaxed);
            self.lives.restarted = Some((now, false));
            return true;
        }
        warn!("{name} arrêté de nouveau ({why}) : pas d'autre relance, la session continue sans");
        if let Some(key) = key {
            self.platform.on_stream_lost(&t(key, &[]));
        }
        false
    }

    /// La relance de [`Worker::watch_streams`] : combien de temps l'image a
    /// manqué, au journal ; au-delà d'une seconde, la personne le sait.
    fn watch_restart(&mut self, now: Instant) {
        if self.lives.spare && self.has_image.load(Ordering::Relaxed) {
            self.lives.spare = false;
        }
        let Some((at, told)) = self.lives.restarted else { return };
        let missing = now.saturating_duration_since(at);
        if self.has_image.load(Ordering::Relaxed) {
            self.lives.restarted = None;
            info!("flux relancé : image absente {} ms", missing.as_millis());
            if told {
                self.notice(Notice::Relaunched);
            }
        } else if !told && missing >= Duration::from_secs(1) && !self.hidden.load(Ordering::Relaxed) {
            self.lives.restarted = Some((at, true));
            self.platform.on_stream_lost(&t("session.reconnecting", &[]));
        }
    }

    /// Veilles du cœur (`watch_image`) : première image en 4 s, image clé en
    /// 1,5 s (redemandée toutes les 300 ms ; un invité : `keyframe_timing`).
    fn watch_image(&mut self, now: Instant) -> Option<Failure> {
        if self.hidden.load(Ordering::Relaxed) && self.image_deadline.is_some() {
            // Rien n'est montré tant que l'app a figé l'image : 4 s de nouveau au retour.
            self.image_deadline = Some(now + Duration::from_secs(4));
        }
        if self.has_image.load(Ordering::Relaxed) {
            self.image_deadline = None;
        } else if let Some(deadline) = self.image_deadline {
            if now >= deadline {
                self.image_deadline = None;
                warn!("aucune image en 4 s");
                if !self.degrade() {
                    return self.no_image_restart();
                }
            }
        }
        if let Some((asked, last)) = self.keyframe {
            let (repeat, relaunch) = self.keyframe_timing();
            if asked.elapsed() > relaunch {
                self.keyframe = None;
                warn!("pas d'image clé en {} ms : relance du flux", relaunch.as_millis());
                // Jamais d'image depuis le démarrage : le flux est trop lourd, on l'allège.
                if !self.has_image.load(Ordering::Relaxed) && self.degrade() {
                    return None;
                }
                // Ordinateur sans le correctif d'image clé : un flux neuf repart sur une image clé.
                if self.last_stall_restart.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) {
                    self.last_stall_restart = Some(now);
                    self.restart_streaming(Duration::from_millis(300));
                }
            } else if last.elapsed() >= repeat {
                self.keyframe = Some((asked, now));
                self.request_keyframe();
            }
        }
        None
    }

    /// Allège le flux d'un cran (débit, puis 4:2:0) et le relance. Faux s'il
    /// n'y a plus rien à alléger.
    fn degrade(&mut self) -> bool {
        if !self.host_only(HostOnly::Fallback) {
            return false;
        }
        if self.lives.spare {
            info!("pas d'image après notre propre relance : le débit reste");
            return false;
        }
        let Some(cap) = self.params.recovery.fallback_bitrate else { return false };
        let mut next = self.fallback + 1;
        // Cran sans effet (débit déjà bas) : on passe au suivant.
        if next == 1 && self.profile_bitrate() <= cap {
            next = 2;
        }
        if next == 2 && !self.params.settings.yuv444 {
            next = 3;
        }
        if next > 2 {
            return false;
        }
        self.fallback = next;
        warn!(
            "pas d'image : repli {next} ({})",
            if next == 1 { format!("débit {} Mb/s", cap / 1_000_000) } else { "4:2:0".to_string() }
        );
        self.notice(Notice::Fallback { level: next, bitrate_mbps: cap / 1_000_000 });
        self.last_stall_restart = Some(Instant::now());
        self.restart_streaming(Duration::from_millis(300));
        true
    }

    fn no_image_restart(&mut self) -> Option<Failure> {
        if self.streaming.is_some() && self.start_at.is_none() {
            self.no_image += 1;
            if self.no_image > 3 {
                if let Some(decoded_before) = self.decoder_trouble {
                    return Some(self.decoder_failure(decoded_before));
                }
                return Some(Failure::no_image(t("session.no_image", &[])));
            }
            warn!("aucune image : flux relancé ({}/3)", self.no_image);
            self.restart_streaming(Duration::from_millis(500));
        }
        None
    }

    /// Un état de l'enregistrement : la plateforme le reçoit quand il change,
    /// avec l'avis bref de link-ui.
    fn recording_changed(&mut self, rec: crate::recording::RecordingState, viewer: crate::recording::Viewer<'_>) {
        if self.last_recording.as_ref() == Some(&rec) {
            // Le même : seul le temps de la Station est repris (il fait foi).
            self.last_recording = Some(rec);
            return;
        }
        let notice = crate::recording::notice(self.last_recording.as_ref(), &rec, viewer, i18n::current());
        info!(
            "enregistrement : {}{}",
            if rec.active { "en cours" } else { "arrêté" },
            if rec.allowed { "" } else { " (coupé dans Admin)" }
        );
        let computer = match viewer {
            crate::recording::Viewer::Guest(name) => Some(name),
            crate::recording::Viewer::Host => None,
        };
        self.platform.on_recording(&rec, notice.as_deref(), computer);
        self.last_recording = Some(rec);
    }

    /// Un jeton de Kyber neuf (signe de vie d'un compte, d'un invité, d'un
    /// emprunt). Kyber donne à ces sessions l'échéance de leur jeton (2
    /// minutes) et tue une session échue (`session::expiration`) : remplacer le
    /// jeton en mémoire (`update_credentials`) ne la prolongeait pas, et la
    /// session était coupée toutes les 2 minutes (signalé le 02/12/2026, app
    /// Windows par le relais avec un compte). Le jeton est donc présenté à
    /// Kyber (`renew_session`, `POST /session/renew`), au plus une fois toutes
    /// les 30 secondes : une Station dont le Kyber refuserait le
    /// renouvellement fait reconnecter le client, pas à chaque signe de vie.
    fn renew_kyber(&mut self, token: String) {
        let Some(c) = &self.client else { return };
        let due = self.kyber_renewed_at.is_none_or(|at| at.elapsed() >= KYBER_RENEW_EVERY);
        let credentials = AuthCredentials::Jwt { token };
        let r = if due {
            self.kyber_renewed_at = Some(Instant::now());
            c.renew_session(credentials)
        } else {
            c.update_credentials(credentials)
        };
        if let Err(e) = r {
            warn!("jeton de Kyber pas renouvelé : {e}");
        }
    }

    /// Le titre choisi à l'accueil : dit à l'app quand il change.
    fn title_changed(&mut self, now: Option<crate::titles::Progress>) {
        if let Some(p) = now
            && self.title_asked
            && self.last_title.as_ref() != Some(&p)
        {
            info!("titre : {}", p.state.key());
            self.platform.on_title(&p);
            self.last_title = Some(p);
        }
    }

    /// Un titre choisi pendant la session : demandé à la Station hors de ce fil.
    fn ask_title(&mut self, id: String) {
        self.last_title = None;
        // Le titre du début ne revient pas à la reprise, celui-ci non plus.
        self.title_asked = true;
        let Some(console) = self.console.clone().filter(|_| self.host_only(HostOnly::Prepare)) else {
            self.title_changed(Some(crate::titles::Progress { state: crate::titles::State::Unknown, launcher: None }));
            return;
        };
        let (tx, device) = (self.tx.clone(), self.device_id.clone());
        let ask = move || {
            let progress = console.open_title(&id, &device).unwrap_or_else(|e| {
                warn!("titre pas demandé : {}", e.text(Lang::Fr));
                Some(crate::titles::Progress { state: crate::titles::State::Failed, launcher: None })
            });
            let _ = tx.send(Msg::TitleAsked(progress));
        };
        if std::thread::Builder::new().name("kybernow-titre".into()).spawn(ask).is_err() {
            self.title_changed(Some(crate::titles::Progress { state: crate::titles::State::Failed, launcher: None }));
        }
    }

    fn on_beat(&mut self, r: HeartbeatReply) -> Option<Failure> {
        if let (Some(pilot), Some(info)) = (&self.direct, &r.direct) {
            pilot.allow(info.allowed());
        }
        // Un compte KyberNow : un jeton de Kyber neuf, qui prolonge la session.
        // Une session reçue d'un autre appareil aussi : son nom n'a pas de mot de passe.
        if let Some(k) = r.kyber_token.as_ref().filter(|k| !k.token.is_empty()) {
            self.renew_kyber(k.token.clone());
        }
        // KyberNow Share : les invités de cet hôte, quand ils changent.
        if r.share != self.last_share {
            self.last_share = r.share.clone();
            if let Some(s) = &self.last_share {
                info!("partage : {} invité(s){}", s.guests.len(), if s.open { "" } else { ", fermé" });
            }
            self.platform.on_guests(self.last_share.as_ref());
        }
        // Le prêt de l'ordinateur : sa vue, quand elle change.
        if r.lend != self.last_lend {
            self.last_lend = r.lend.clone();
            if let Some(l) = &self.last_lend {
                info!("prêt : {:?}, {} demande(s){}", l.state, l.requests.len(), if l.code.is_some() { ", code en cours" } else { "" });
            }
            self.platform.on_lend(self.last_lend.as_ref());
        }
        self.title_changed(r.title.clone());
        // L'enregistrement : l'hôte le lance et l'arrête.
        if let Some(rec) = r.recording {
            self.recording_changed(rec, crate::recording::Viewer::Host);
        }
        self.on_idle_reply(r.idle);
        if r.end {
            if let Some(moved) = &r.moved {
                self.moved(moved);
            }
            info!("la console met fin à la session");
            self.end_requested = true;
            let _ = self.tx.send(Msg::Stop);
            return None;
        }
        if r.active == Some(false) {
            // Redemandé, au plus une fois toutes les 30 s.
            let recent = self.last_restore.is_some_and(|t| t.elapsed() < Duration::from_secs(30));
            if self.virtual_display() && self.streaming.is_some() && !self.adapting && !recent {
                info!("la console n'a plus d'écran virtuel : redemandé");
                self.last_restore = Some(Instant::now());
                self.stop_streaming();
                if let Err(e) = self.restore_screen() {
                    return Some(e.into());
                }
            }
            return None;
        }
        // Politique « remettre » (profil Bureau, ou réglage de la console) :
        // la console remet elle-même le mode. Si le signal de vie dit encore
        // un autre mode (console d'avant cette politique, remise refusée),
        // on le redemande, au plus une fois toutes les 30 s. En « suivre », rien.
        let policy = r.mode_policy.clone().unwrap_or_else(|| self.profile_label.lock().unwrap().1.clone());
        if policy == "restore" && self.virtual_display() && self.streaming.is_some() && !self.adapting && r.active == Some(true) {
            if let (Some(mode), Some(size)) = (r.mode, self.prepared_size()) {
                if (mode.width, mode.height) != size
                    && self.last_mode_restore.is_none_or(|t| t.elapsed() > Duration::from_secs(30))
                {
                    self.last_mode_restore = Some(Instant::now());
                    info!(
                        "signal de vie : écran de l'ordinateur en {}×{}, {}×{} redemandé",
                        mode.width, mode.height, size.0, size.1
                    );
                    self.start_restore_mode();
                }
            }
        }
        None
    }

    /// Sessions inactives : ce que la Station répond à chaque signe de vie.
    fn on_idle_reply(&mut self, reply: Option<IdleReply>) {
        if !self.platform.warns_idle() {
            return;
        }
        match reply {
            Some(r) if r.ended => {
                self.idle_end = Some(self.idle_ends(Some(r.minutes).filter(|m| *m > 0)));
            }
            // Une réponse partie avant l'action qui vient de lever l'avis : la
            // suivante dira qu'il n'a plus lieu d'être.
            //
            // Session à l'écran mais sans image (reconnexion), l'avis ne se
            // verrait pas : la Station attend.
            Some(r) if r.id != 0 && self.presence.idle() >= JUST_ACTED && (self.has_image.load(Ordering::Relaxed) || !self.on_screen()) => {
                let notice = IdleNotice {
                    id: r.id,
                    who: self.idle_who(),
                    host: self.idle_host(),
                    idle_minutes: self.presence.idle().as_secs() / 60,
                    ends_in: r.ends_in.filter(|_| !r.held),
                    visible: self.on_screen(),
                    computer: self.focus.label().name(),
                };
                if self.presence.notice() != Some(r.id) {
                    info!("session inactive : avis donné à l'app{}", if r.held { ", la fin attend l'enregistrement" } else { "" });
                }
                // Avant de le montrer : une action pendant ce temps le lève.
                self.presence.notify(r.id);
                self.idle_notice = true;
                self.platform.on_idle(Some(&notice));
            }
            _ => self.idle_gone(),
        }
    }

    fn idle_gone(&mut self) {
        self.presence.notify(0);
        if std::mem::take(&mut self.idle_notice) {
            self.platform.on_idle(None);
        }
    }

    /// La personne a cette session sous les yeux : ni derrière une autre, ni
    /// dans une app cachée.
    fn on_screen(&self) -> bool {
        self.focus.is_active() && !self.hidden.load(Ordering::Relaxed)
    }

    fn idle_who(&self) -> IdleWho {
        match () {
            _ if self.borrow.is_some() => IdleWho::Borrower,
            _ if self.watching() => IdleWho::Watcher,
            _ if self.guest.is_some() => IdleWho::Guest,
            _ => IdleWho::Host,
        }
    }

    /// {hôte} des textes : qui prête ou partage.
    fn idle_host(&self) -> String {
        self.borrow.as_ref().map_or_else(|| self.share_host(), |b| b.host_name().to_string())
    }

    fn idle_ends(&self, minutes: Option<u32>) -> IdleEnd {
        IdleEnd { who: self.idle_who(), host: self.idle_host(), minutes }
    }

    /// La fin du partage ou du prêt dit « faute d'activité » : avec sa durée si
    /// la Station l'a donnée.
    fn idle_ended(&mut self) -> IdleEnd {
        let end = self.idle_ends(None);
        self.idle_end.get_or_insert(end).clone()
    }

    fn on_event(&mut self, event: Event) -> Option<Failure> {
        match event {
            Event::ControlPlaneConnected { displays } => {
                self.share_reconnecting = false;
                self.displays_changed(displays);
            }
            Event::DisplayListUpdated { displays } => self.displays_changed(displays),
            Event::ControlPlaneConnectFailed { reason } => {
                let text = match reason {
                    // Compte d'appareil tout juste créé par la console : Kyber
                    // ne le lit qu'à son démarrage, que la console reporte
                    // pendant une session.
                    // Invité : le jeton de la Station refusé (expiré, invité retiré).
                    ConnectFailedReason::Unauthorized if self.guest.is_some() => t("share.unauthorized", &[]),
                    ConnectFailedReason::Unauthorized if self.borrow.is_some() => t("lend.unauthorized", &[]),
                    ConnectFailedReason::Unauthorized => t("session.unauthorized", &[]),
                    ConnectFailedReason::TlsVerificationFailed => t("session.tls", &[]),
                    other => t("session.connect_failed", &[("reason", &format!("{other:?}"))]),
                };
                return Some(Failure { text, cause: connect_failed_cause(reason), relay: None });
            }
            Event::DataPlaneConnectFailed => return Some(Failure::kyber(t("session.stream_failed", &[]))),
            Event::StreamingStarted => {
                self.latency.reset();
                let uplink = self.client.as_ref().and_then(|c| c.uplink(crate::camera::KIND));
                self.camera_offer(uplink);
                if crate::micro::device_has_microphone() {
                    let mic = self.client.as_ref().and_then(|c| c.uplink(crate::micro::KIND));
                    self.microphone.set_uplink(mic, true);
                }
                // `retries` n'est pas remis à zéro ici : une image refusée
                // juste après chaque départ relançait le flux sans fin
                // (« Reconnexion » en boucle) ; il repart après 30 s sans relance.
                if let Some(n) = self.pending_notice.take() {
                    self.relaunched = false;
                    self.notice(n);
                } else if self.relaunched {
                    self.relaunched = false;
                    self.notice(Notice::Relaunched);
                }
                self.status(Status::Streaming);
            }
            // Kyber se déconnecte lui-même après cet échec : un nouvel essai
            // annoncerait « image démarrée » sans connexion (écran noir).
            Event::StreamingStartFailed => {
                // Plusieurs écrans refusés par Kyber (403, sans dire lequel) :
                // nouvel essai avec l'écran principal seul.
                if self.streams.len() > 1 && !self.primary_only_tried && self.screens.is_some() {
                    warn!("Kyber refuse l'image sur plusieurs écrans : nouvel essai avec l'écran principal seul");
                    self.primary_only_tried = true;
                    let others: Vec<usize> = self.plan.iter().skip(1).map(|p| p.device).collect();
                    self.excluded.extend(others);
                    self.replan(true);
                    return None;
                }
                return Some(Failure::no_image(t("session.image_refused", &[])));
            }
            Event::StreamerPipelineEvent { type_, event, .. } => {
                if event == StreamerPipelineEventType::Error {
                    return self.pipeline_failed(&format!("{type_:?}"));
                }
            }
            Event::Reconnecting { attempt, max_attempts } => {
                // Une relance prévue tomberait sur la reconnexion : c'est
                // « reconnected » qui relancera l'image.
                self.start_at = None;
                self.keyframe = None;
                // Les flux finissent avec la connexion : ce n'est pas une panne à eux.
                self.lives.linked = false;
                self.lives.restarted = None;
                self.status(Status::Reconnecting {
                    attempt,
                    max: max_attempts,
                });
            }
            Event::Reconnected {
                should_restart_streaming,
            } => {
                self.reconnected_at = Some(Instant::now());
                self.lives.linked = true;
                self.lives.since = [None; 3];
                self.restored_after_reconnect = false;
                if should_restart_streaming {
                    // Kyber a pu redémarrer, l'écran virtuel parti avec lui.
                    self.streaming = None;
                    if let Err(e) = self.restore_screen() {
                        return Some(e.into());
                    }
                } else if self.streaming.is_none() {
                    // Image arrêtée par l'app juste avant la coupure (relance
                    // après une image clé perdue) : Kyber ne la relance pas, l'app si.
                    info!("reconnecté sans image : relance");
                    self.choose_display(false);
                } else if self.streaming_fallback != self.fallback {
                    // Repli décidé pendant la coupure : Kyber a relancé l'ancien flux.
                    self.restart_streaming(Duration::from_millis(300));
                } else {
                    self.status(Status::Streaming);
                }
            }
            Event::ReconnectionFailed => return Some(Failure::kyber(t("session.not_responding", &[]))),
            // L'invité quitte sa session de Kyber pour un autre écran du partage.
            Event::Stopped { reason: StopReason::Requested } if self.share_reconnecting => {
                info!("Kyber : ancienne session de l'invité close");
            }
            Event::Stopped { reason } => {
                if !self.ending {
                    let text = t("session.interrupted", &[("reason", &format!("{reason:?}"))]);
                    return Some(Failure { text, cause: stopped_cause(reason), relay: None });
                }
            }
            Event::InputServiceConnected => self.platform.on_input_connected(),
            // Rien au journal : le type du champ non plus.
            Event::TextField(field) => {
                if let Some(order) = self.keyboard.hears(crate::keyboard::said(&field)) {
                    self.platform.on_keyboard(order);
                }
            }
            _ => {}
        }
        None
    }

    /// Erreur de la chaîne d'image (`kind` : son étage) : écran redemandé
    /// juste après une reconnexion ; sans image encore sur ce flux, débit
    /// redescendu de 50 Mbit/s (`step_encoder_down`), puis flux allégé
    /// (`degrade`) ; sinon image relancée (3 fois au plus, le compte
    /// repart après 30 s sans relance).
    fn pipeline_failed(&mut self, kind: &str) -> Option<Failure> {
        warn!("{}", i18n::tr(Lang::Fr, "session.pipeline", &[("kind", kind)]));
        if self.adapting {
            info!("image refusée pendant que l'écran virtuel revient : on attend");
            return None;
        }
        if let Some(at) = self.reconnected_at {
            if at.elapsed() < Duration::from_secs(15) && !self.restored_after_reconnect {
                self.restored_after_reconnect = true;
                self.stop_streaming();
                return self.restore_screen().err().map(Failure::from);
            }
        }
        // Jamais d'image sur ce flux : l'encodeur de l'ordinateur le refuse
        // sans doute (HEVC à 593 Mbit/s en 4K 160 Hz, 0.11.2) ; relancé tel
        // quel, il retombe aussitôt. Le débit redescend de 50 Mbit/s par
        // écran, puis le flux est allégé comme sans image en 4 s.
        if !self.has_image.load(Ordering::Relaxed) {
            if !self.lives.spare && let Some(mbps) = self.step_encoder_down() {
                warn!("image refusée au départ : débit ramené à {mbps} Mbit/s par écran");
                self.last_retry = Some(Instant::now());
                self.relaunched = true;
                self.restart_streaming(Duration::from_secs(1));
                return None;
            }
            if self.degrade() {
                return None;
            }
        }
        if self.last_retry.is_some_and(|t| t.elapsed() > Duration::from_secs(30)) {
            self.retries = 0;
        }
        if self.retries >= 3 {
            return Some(Failure::no_image(t("session.pipeline", &[("kind", kind)])));
        }
        self.retries += 1;
        self.last_retry = Some(Instant::now());
        self.relaunched = true;
        self.restart_streaming(Duration::from_secs(1));
        None
    }

    /// Redemande l'écran virtuel à la console (sans effet s'il est toujours
    /// là), attend que Kyber l'annonce, puis relance l'image dessus.
    fn restore_screen(&mut self) -> Result<(), String> {
        self.status(Status::Connecting);
        self.prepare().map_err(|f| f.text)?;
        self.wait_until = Some(Instant::now() + Duration::from_secs(3));
        self.choose_display(false);
        Ok(())
    }

    /// Adaptation à un nouveau mode de l'écran de l'appareil : l'écran virtuel
    /// est refait à ce mode par la console (sur un fil d'appel), puis l'image
    /// repart dessus comme après une reconnexion.
    ///
    /// La dernière demande gagne : pendant un autre changement, elle attend sa
    /// fin. L'app reçoit toujours une réponse (`Adapted` ou `AdaptFailed`).
    fn adapt(&mut self, mode: Mode) {
        if !self.host_only(HostOnly::Adapt) {
            return;
        }
        self.pending_mode = Some(mode);
        self.settle_mode();
    }

    /// La définition choisie, dès que l'image est là et que rien ne change.
    fn settle_mode(&mut self) {
        if self.pending_mode.is_none() || self.adapting || self.streaming.is_none() || self.console.is_none() {
            return;
        }
        let Some(mode) = self.pending_mode.take() else { return };
        let refused = if !self.plan.is_empty() {
            "session.mode_screens"
        } else if !self.virtual_display() {
            "session.mode_physical"
        } else {
            return self.readapt(mode, true);
        };
        info!("définition {}×{} refusée : {}", mode.width, mode.height, i18n::tr(Lang::Fr, refused, &[]));
        self.notice(Notice::AdaptFailed { error: t(refused, &[]) });
    }

    /// [`Self::adapt`] ; `announce` : l'avis « adaptation demandée » (pas
    /// pour la définition ramenée de PyroWave, qui a le sien).
    fn readapt(&mut self, mode: Mode, announce: bool) {
        if !self.host_only(HostOnly::Adapt) {
            return;
        }
        let Some(console) = self.console.clone() else { return };
        if !self.plan.is_empty() {
            info!("multi-écrans : un nouveau mode passe par la liste des écrans (set_screens)");
            return;
        }
        if self.adapting || self.streaming.is_none() || !self.virtual_display() {
            return;
        }
        info!(
            "adaptation à l'écran de l'appareil : écran virtuel redemandé en {}×{} à {} Hz",
            mode.width, mode.height, mode.refresh
        );
        if announce {
            self.notice(Notice::Adapting { width: mode.width, height: mode.height });
        }
        self.stop_streaming();
        self.ask_screen(console, mode);
    }

    /// L'écran virtuel refait à `mode`, l'image déjà arrêtée.
    fn ask_screen(&mut self, console: Arc<Console>, mode: Mode) {
        self.adapting = true;
        self.last_restore = Some(Instant::now());
        let req = self.prepare_request(mode, None);
        let tx = self.tx.clone();
        self.spawn_prepare(move || {
            let r = console.prepare(&req).map_err(|e| e.to_string());
            let _ = tx.send(Msg::Adapted(mode, None, r));
        });
    }

    // MARK: « Comme la fenêtre » (docs/ecran-fenetre.md)

    /// Choisi au début de la session, en cours de route, ou quitté.
    fn follow_chosen(&mut self) {
        let ask = *self.follow_ask.lock().unwrap();
        if self.follow.take().is_some_and(|f| f.pending().is_some()) {
            self.platform.on_follow(&FollowNotice::Cleared);
        }
        let Some(ask) = ask.filter(|_| self.host_only(HostOnly::Adapt)) else { return };
        info!("l'écran de l'ordinateur suit la fenêtre ({} × {} au plus, échelle {})", ask.max_width, ask.max_height, ask.scale);
        let mut follow = Follow::new(self.follow_limits(ask), self.screen_now());
        follow.screen_is(self.screen_asked(), self.screen_now());
        // Ce que l'app a dit pendant la connexion.
        let seen = *self.window.lock().unwrap();
        follow.full_screen(seen.full_screen);
        if let Some(size) = seen.size {
            follow.window(size, Instant::now());
        }
        self.follow = Some(follow);
    }

    fn follow_limits(&self, ask: FollowAsk) -> Limits {
        let mut max = Size { width: ask.max_width, height: ask.max_height };
        if self.params.settings.codec == Codec::H264 {
            max = Size { width: max.width.min(4096), height: max.height.min(4096) };
        }
        Limits { max, scale: ask.scale.clamp(1, 2), how: if self.resizes_live() { How::Live } else { How::OnRequest } }
    }

    fn resizes_live(&self) -> bool {
        self.prepared.as_ref().is_some_and(|p| p.resize == ResizeAbility::Live)
    }

    /// Le mode demandé à l'ordinateur pour l'écran en place.
    fn screen_asked(&self) -> Size {
        Size { width: self.single_mode.width, height: self.single_mode.height }
    }

    fn screen_now(&self) -> Size {
        let (width, height) = self.prepared_size().unwrap_or((self.single_mode.width, self.single_mode.height));
        Size { width, height }
    }

    /// Un tour de la règle, l'image à l'écran et rien d'autre en cours.
    fn follow_window(&mut self, now: Instant) {
        if self.follow.is_none() && self.follow_ask.lock().unwrap().is_some() && self.streaming.is_some() && !self.visitor() {
            self.follow_chosen();
        }
        let ready = self.follow.is_some()
            && self.pending_mode.is_none()
            && !self.follow_checking
            && !self.adapting
            && !self.mode_restoring
            && self.streaming.is_some()
            && self.has_image.load(Ordering::Relaxed)
            && self.plan.is_empty()
            && self.prepared.as_ref().is_some_and(|p| p.virtual_display && p.resize != ResizeAbility::None);
        if !ready {
            return;
        }
        let limits = (*self.follow_ask.lock().unwrap()).map(|a| self.follow_limits(a));
        let known: Vec<Size> = self.prepared.as_ref().map(|p| p.sizes.iter().map(|&(width, height)| Size { width, height }).collect()).unwrap_or_default();
        let Some(f) = self.follow.as_mut() else { return };
        if let Some(limits) = limits {
            f.set_limits(limits, &known);
        }
        let (size, rebuild, agreed) = match f.due(now) {
            Step::Go { size, rebuild, agreed } => (size, rebuild, agreed),
            Step::Offer => {
                let size = f.pending().and_then(|p| if let Pending::Offer(s) = p { Some(*s) } else { None });
                if let Some(size) = size {
                    info!("« Adapter l'écran » proposé : {} × {}", size.width, size.height);
                    self.platform.on_follow(&FollowNotice::Offer { size });
                }
                return;
            }
            Step::Idle | Step::In(_) => return,
        };
        if agreed {
            return self.follow_to(size, rebuild, true);
        }
        // Un jeu se demande avant d'arrêter l'image : elle continue si la
        // réponse est non. Sans réponse claire (bureau qui ne dit pas ses
        // fenêtres), le profil Jeu ou un titre lancé d'ici comptent pour un jeu.
        let Some(console) = self.console.clone() else { return };
        let unsure = self.title_asked || self.params.settings.profile == Some(crate::profile::Profile::Jeu);
        let tx = self.tx.clone();
        self.follow_checking = true;
        self.spawn_prepare(move || {
            let game = match console.foreground() {
                Ok(f) if f.known => f.game,
                _ => unsure,
            };
            let _ = tx.send(Msg::FollowChecked(size, rebuild, game));
        });
    }

    fn follow_checked(&mut self, size: Size, rebuild: bool, game: bool) {
        self.follow_checking = false;
        let mut reasons = Vec::new();
        if game {
            reasons.push(Reason::Game);
        }
        // Refaire l'écran prend quelques secondes : un enregistrement finit
        // après 3 s sans image (docs/enregistrement.md), un invité la perd.
        if rebuild && self.last_recording.as_ref().is_some_and(|r| r.active) {
            reasons.push(Reason::Recording);
        }
        if rebuild && self.last_share.as_ref().is_some_and(|s| s.open && s.guests.iter().any(|g| !g.pending)) {
            reasons.push(Reason::Guests);
        }
        if reasons.is_empty() {
            return self.follow_to(size, rebuild, false);
        }
        self.follow_question(size, reasons);
    }

    fn follow_question(&mut self, size: Size, reasons: Vec<Reason>) {
        let Some(f) = self.follow.as_mut() else { return };
        if f.ask(reasons.clone(), Instant::now()) {
            info!("changement de taille à confirmer : {reasons:?}");
            self.platform.on_follow(&FollowNotice::Question { size, reasons });
        }
    }

    /// L'écran de l'ordinateur passe à `size` : en direct, ou refait.
    fn follow_to(&mut self, size: Size, rebuild: bool, agreed: bool) {
        let mode = Mode { width: size.width, height: size.height, refresh: self.single_mode.refresh };
        let console = self.console.clone().filter(|_| self.streaming.is_some() && !self.adapting);
        let Some(console) = console else {
            if let Some(f) = self.follow.as_mut() {
                f.postponed(Instant::now());
            }
            return;
        };
        info!("l'écran suit la fenêtre : {} × {} demandé{}", size.width, size.height, if rebuild { ", écran refait" } else { "" });
        self.following = true;
        self.stop_streaming();
        self.rebuilding = rebuild;
        if rebuild {
            return self.ask_screen(console, mode);
        }
        self.adapting = true;
        // La même règle que `prepare` : PyroWave peut ramener la définition.
        let req = self.prepare_request(mode, None);
        let asked = Mode { width: req.width, height: req.height, refresh: req.refresh };
        let tx = self.tx.clone();
        self.spawn_prepare(move || {
            let r = console.stream_resize(&req.device.id, asked, agreed).map_err(|e| e.to_string());
            let _ = tx.send(Msg::Resized(mode, r));
        });
    }

    fn resized(&mut self, mode: Mode, result: Result<Resized, String>) {
        let answer = result.unwrap_or_else(|e| Resized { error: Some(e), ..Resized::default() });
        match (answer.state, self.prepared.clone()) {
            (ResizeState::Changed, Some(mut p)) => {
                p.applied = answer.applied.or(Some(mode));
                self.adapted(mode, None, Ok(p));
            }
            (ResizeState::Rebuild, Some(mut p)) => {
                // La Station ne l'avait pas dit : jamais refait sans demander.
                info!("cet écran ne change pas en direct : proposé à la personne");
                p.resize = ResizeAbility::OnRequest;
                p.sizes.clear();
                self.prepared = Some(p);
                self.following = false;
                if let Some(f) = self.follow.as_mut() {
                    f.postponed(Instant::now());
                }
                self.adapted_same();
            }
            (ResizeState::Game, _) => {
                // Un jeu ouvert entre la question et la demande : l'image reprend.
                self.following = false;
                self.follow_question(Size { width: mode.width, height: mode.height }, vec![Reason::Game]);
                self.adapted_same();
            }
            _ => self.adapted(mode, None, Err(answer.error.unwrap_or_default())),
        }
    }

    /// Rien n'a changé sur l'ordinateur : l'image reprend.
    fn adapted_same(&mut self) {
        self.adapting = false;
        self.wait_until = Some(Instant::now() + Duration::from_secs(6));
        self.choose_display(false);
    }

    /// Le changement a échoué ou réussi : la règle le sait, l'app aussi s'il
    /// a échoué. Vrai si c'est l'écran suivi qui changeait.
    fn follow_settled(&mut self, ok: bool) -> bool {
        if !std::mem::take(&mut self.following) {
            let (asked, screen) = (self.screen_asked(), self.screen_now());
            if let Some(f) = self.follow.as_mut() {
                f.screen_is(asked, screen);
            }
            return false;
        }
        let kept = self.screen_now();
        let now = Instant::now();
        let Some(f) = self.follow.as_mut() else { return true };
        if ok {
            f.changed(kept, now);
        } else {
            let stopped = f.failed(now);
            self.platform.on_follow(&FollowNotice::Failed { kept, stopped });
        }
        true
    }

    /// Une préparation en cours de session, sur un fil à part (le journal au
    /// nom de la session), suivie par [`Self::release`] : la fin dite à Admin
    /// ne la précède jamais (sinon Admin recréerait l'écran virtuel après la
    /// fin, COEUR-13).
    fn spawn_prepare(&mut self, call: impl FnOnce() + Send + 'static) {
        self.prepares.retain(|h| !h.is_finished());
        let label = self.focus.label().clone();
        let spawned = std::thread::Builder::new().name("kybernow-prepare".into()).spawn(move || {
            journal::enter(label);
            call();
        });
        match spawned {
            Ok(handle) => self.prepares.push(handle),
            Err(e) => {
                warn!("préparation : fil refusé ({e})");
                let _ = self.tx.send(Msg::Fail(t("session.internal", &[]).into()));
            }
        }
    }

    /// Multi-écrans : les écrans de l'appareil ont changé. La console refait
    /// les écrans virtuels d'après le nouveau plan (sur un fil d'appel), puis
    /// l'image repart dessus, comme pour une adaptation.
    fn change_screens(&mut self, screens: Screens) {
        if !self.multi() {
            info!("écrans de l'appareil donnés à une session à un écran : ignorés");
            return;
        }
        if self.adapting {
            self.pending_screens = Some(screens);
            return;
        }
        let old = self.screens.replace(screens.clone()).unwrap_or_default();
        // Le HDR d'un écran seul a changé : pas d'autres écrans pour autant.
        let hdr_moved = old.list.iter().map(|d| (d.hdr, d.luminance)).ne(screens.list.iter().map(|d| (d.hdr, d.luminance)));
        if !screens::same_screens(&old.list, &screens.list) {
            // D'autres écrans : les index d'avant ne veulent plus rien dire.
            self.excluded.clear();
            self.muted.clear();
            self.primary_only_tried = false;
        }
        let plan = self.wanted_plan(&screens);
        if plan == self.plan {
            // Même plan. À un écran, la fenêtre a pu changer d'écran : l'image
            // continue dans sa fenêtre, et l'écran du flux suit « Cet écran »
            // (sans quoi une réannonce, une taille changée par exemple,
            // nommerait l'ancien écran et l'app y ouvrirait une fenêtre).
            if plan.is_empty() && self.streams.len() == 1 && self.streams[0].screen != screens.current() {
                info!("l'image suit la fenêtre sur l'écran {} de l'appareil", screens.current());
                self.streams[0].screen = screens.current();
                self.announce_screens();
                // Son HDR suit l'écran où elle est.
                self.hdr_changed();
            } else if hdr_moved {
                self.hdr_changed();
            }
            return;
        }
        info!("écrans de l'appareil changés : la session se refait");
        self.replan(false);
    }

    /// Refait la session d'après le plan voulu (écrans de l'appareil ou
    /// profil changés, écran retiré) : la connexion reprend à sa première
    /// étape sur l'écran principal (docs/link-ui.md), sans capsule ; la
    /// console refait les écrans (sur un fil d'appel), puis l'image repart.
    /// `reconnect` : Kyber s'est déconnecté (refus au démarrage), il est
    /// reconnecté une fois la Station prête.
    fn replan(&mut self, reconnect: bool) {
        if !self.host_only(HostOnly::Replan) {
            return;
        }
        // Une préparation est en cours (adaptation, autre session refaite) :
        // celle-ci attend sa fin, jamais deux à la fois.
        if self.adapting {
            self.pending_replan = Some(self.pending_replan.unwrap_or(false) || reconnect);
            return;
        }
        let Some(screens) = self.screens.clone() else { return };
        let Some(console) = self.console.clone() else { return };
        let plan = self.wanted_plan(&screens);
        if !self.virtual_display() {
            // Sans écran virtuel, un seul écran : rien à refaire.
            self.plan = plan;
            return;
        }
        let mode = plan.first().map_or(self.single_mode, |p| p.mode);
        info!(
            "session refaite : {} (mode {}×{} à {} Hz)",
            if plan.is_empty() { "un écran".to_string() } else { format!("{} écran(s)", plan.len()) },
            mode.width,
            mode.height,
            mode.refresh
        );
        self.status(Status::Preparing);
        self.stop_streaming();
        self.start_at = None;
        self.adapting = true;
        self.reconnect_after_prepare = reconnect;
        self.last_restore = Some(Instant::now());
        let req = self.prepare_request_with(mode, None, &plan);
        let tx = self.tx.clone();
        self.spawn_prepare(move || {
            let r = console.prepare(&req).map_err(|e| e.to_string());
            let _ = tx.send(Msg::Adapted(mode, Some((screens, plan)), r));
        });
    }

    fn adapted(&mut self, mode: Mode, screens: Option<(Screens, Vec<PlannedScreen>)>, result: Result<Prepared, String>) {
        self.adapting = false;
        let refitting = std::mem::take(&mut self.refitting);
        match result {
            Ok(p) => {
                let screens_changed = screens.is_some();
                if let Some((s, plan)) = screens {
                    self.screens = Some(s);
                    self.plan = plan;
                }
                self.requested = mode;
                if !screens_changed {
                    self.single_mode = mode;
                    // Kyber annonce l'écran un instant après. Refait, il est
                    // d'abord absent de sa liste : l'image repartirait sur
                    // l'écran de l'ordinateur, refusé, et la session finirait.
                    let until = Instant::now() + if self.following && !self.rebuilding { SIZE_WAIT } else { REBUILT_WAIT };
                    self.size_awaited = p.applied.filter(|_| p.virtual_display).map(|m| ((m.width, m.height), until));
                }
                self.apply_prepared(p);
                if screens_changed {
                    self.status(Status::Connecting);
                    if std::mem::take(&mut self.reconnect_after_prepare) {
                        // Kyber s'est déconnecté après son refus : la liste de
                        // ses écrans revient avec la connexion.
                        self.displays.clear();
                        if let Some(c) = &self.client
                            && let Err(e) = c.connect()
                        {
                            let _ = self.tx.send(Msg::Fail(Failure::kyber(t("session.connect_failed", &[("reason", &e.to_string())]))));
                            return;
                        }
                    }
                } else if !self.follow_settled(true) && !refitting && !std::mem::take(&mut self.follow_back) {
                    let m = self.stream_mode;
                    self.pending_notice = Some(Notice::Adapted { width: m.width, height: m.height });
                }
            }
            Err(e) if screens.is_some() => {
                // La connexion avait repris à sa première étape : comme au
                // départ, un refus d'Admin met fin à la session avec sa raison.
                warn!("écrans de l'appareil refusés : {e}");
                let _ = self.tx.send(Msg::Fail(e.into()));
                return;
            }
            Err(e) => {
                // L'ancien mode reste celui à redemander (reconnexion, écran virtuel perdu).
                warn!("adaptation refusée : {e}");
                if !self.follow_settled(false) {
                    self.follow_back = false;
                    self.notice(Notice::AdaptFailed { error: e });
                } else if std::mem::take(&mut self.rebuilding)
                    && let Some(console) = self.console.clone()
                {
                    // Refait, et manqué : l'écran d'avant n'est plus là.
                    info!("l'écran reprend sa taille d'avant");
                    self.follow_back = true;
                    return self.ask_screen(console, self.single_mode);
                }
            }
        }
        self.refresh_restore_offer();
        // Kyber annonce l'écran recréé quelques instants après la console.
        self.wait_until = Some(Instant::now() + Duration::from_secs(6));
        self.choose_display(false);
        if let Some(next) = self.pending_screens.take() {
            self.change_screens(next);
        }
        if std::mem::take(&mut self.hdr_pending) {
            self.hdr_changed();
        }
        if let Some(reconnect) = self.pending_replan.take()
            && (reconnect || self.wanted_plan(&self.screens.clone().unwrap_or_default()) != self.plan)
        {
            self.replan(reconnect);
        }
    }

    /// « Remettre » : la console remet le mode demandé au début de la session.
    fn start_restore_mode(&mut self) {
        if !self.host_only(HostOnly::RestoreMode) {
            return;
        }
        let Some(console) = self.console.clone() else { return };
        if self.mode_restoring || self.streaming.is_none() {
            return;
        }
        self.mode_restoring = true;
        if self.restore_offer.take().is_some() {
            self.notice(Notice::RestoreOffer { mode: None });
        }
        let r = self.requested;
        info!("mode de l'ordinateur : retour à {}×{} demandé", r.width, r.height);
        let req = self.prepare_request(r, Some("restore"));
        let tx = self.tx.clone();
        self.spawn_prepare(move || {
            if let Err(e) = console.prepare(&req) {
                warn!("mode de l'ordinateur pas remis : {}", e.text(Lang::Fr));
            }
            let _ = tx.send(Msg::ModeRestored);
        });
    }

    /// Profil Bureau avec l'écran virtuel : remettre la taille de l'appareil.
    fn refresh_restore_offer(&mut self) {
        let offer = match (self.params.settings.profile, self.prepared.as_ref().and_then(|p| p.applied)) {
            (Some(crate::profile::Profile::Bureau), Some(m))
                // La fenêtre vient de changer l'écran : Kyber va l'annoncer.
                if self.size_awaited.is_none() && self.virtual_display() && (m.width, m.height) != self.host_size && self.host_size != (0, 0) =>
            {
                Some(m)
            }
            _ => None,
        };
        if offer != self.restore_offer {
            self.restore_offer = offer;
            self.notice(Notice::RestoreOffer { mode: offer });
        }
    }

    // MARK: taille de l'écran de l'ordinateur

    /// Images d'une autre taille (txproto recrée l'encodeur quand le mode de
    /// l'écran change, le décodeur suit les nouveaux SPS/PPS) : les positions
    /// de souris se calent sur elles, avant même que Kyber annonce la liste.
    /// Seul un *changement* de taille compte : la première image peut être
    /// à l'échelle (encodeur limité, libavconv), la liste reste alors la
    /// référence.
    fn decoded(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        // Un invité reçoit une image à sa mesure (plus petite que l'écran de
        // l'ordinateur) : seule la liste de Kyber dit la taille de l'écran,
        // repère de ses positions de souris.
        if self.guest.is_some() {
            self.frame_size = Some((width, height));
            return;
        }
        let Some(previous) = self.frame_size else {
            self.frame_size = Some((width, height));
            return;
        };
        if previous == (width, height) {
            return;
        }
        self.frame_size = Some((width, height));
        // Quelques pixels d'écart : l'alignement de l'encodeur (2234 → 2240
        // lignes), pas un changement de mode.
        let (hw, hh) = self.host_size;
        if width.abs_diff(hw) <= 16 && height.abs_diff(hh) <= 16 {
            return;
        }
        self.set_host_size(width, height, "image décodée");
    }

    /// Taille que la liste de Kyber donne à l'écran affiché. Quand elle
    /// change, elle fait foi : avec libavconv, l'image garde sa taille de
    /// départ (mise à l'échelle) alors que les positions suivent l'écran.
    fn display_resized(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 || self.list_size == (width, height) {
            return;
        }
        self.list_size = (width, height);
        self.set_host_size(width, height, "liste des écrans");
    }

    fn set_host_size(&mut self, width: u32, height: u32, source: &str) {
        if self.streaming.is_none() || self.host_size == (width, height) {
            return;
        }
        info!(
            "écran de l'ordinateur : {}×{} → {}×{} ({source})",
            self.host_size.0, self.host_size.1, width, height
        );
        self.host_size = (width, height);
        self.stream_mode.width = width;
        self.stream_mode.height = height;
        if let Some(d) = self.streaming.as_mut() {
            d.width = width as i32;
            d.height = height as i32;
            let d = d.clone();
            self.platform.on_display(&d);
            if let Some(first) = self.streams.first_mut() {
                first.display = d;
                if self.multi() {
                    self.announce_screens();
                }
            }
        }
        self.platform.on_mode(self.stream_mode, self.virtual_display());
        self.apply_bitrate();
        self.refresh_restore_offer();
        let back = self.prepared_size() == Some((width, height));
        self.notice(Notice::ModeChanged { width, height, back });
    }

    fn displays_changed(&mut self, displays: Vec<Display>) {
        info!("écrans de l'ordinateur : {displays:?}");
        self.displays = displays;
        self.platform.on_displays(&self.displays);
        if let Some(cur) = self.streaming.clone() {
            match self.displays.iter().find(|d| d.id == cur.id) {
                Some(d) if usable(d) => {
                    let d = d.clone();
                    self.display_resized(d.width as u32, d.height as u32);
                    self.secondary_displays_changed();
                }
                _ => {
                    // Écran affiché disparu : l'image repart sur un autre.
                    self.restart_streaming(Duration::from_millis(300));
                }
            }
        } else if self.start_at.is_none() {
            self.choose_display(false);
        }
    }

    /// Multi-écrans : les autres écrans du flux dans la liste à jour de Kyber.
    /// Un écran disparu relance l'image (sur les écrans qui restent) ; un
    /// écran d'une autre taille est redonné à la plateforme (repère des entrées).
    fn secondary_displays_changed(&mut self) {
        // Un écran en place annoncé après le démarrage de l'image (Kyber en
        // retard sur le délai) : l'image repart sur tous.
        if !self.targets.is_empty() && self.streams.len() < self.targets.len() && self.matched_screens().len() == self.targets.len() {
            info!("tous les écrans de la session sont annoncés : image relancée sur chacun");
            self.restart_streaming(Duration::from_millis(300));
            return;
        }
        if self.streams.len() < 2 {
            return;
        }
        let mut changed = false;
        for k in 1..self.streams.len() {
            let id = self.streams[k].display.id;
            match self.displays.iter().find(|d| d.id == id) {
                Some(d) if usable(d) => {
                    let s = &mut self.streams[k];
                    if (s.display.width, s.display.height) != (d.width, d.height) {
                        info!("écran {} de l'ordinateur : {}×{} → {}×{}", s.screen, s.display.width, s.display.height, d.width, d.height);
                        s.display = d.clone();
                        changed = true;
                    }
                }
                _ => {
                    info!("un écran de la session a disparu de la liste de Kyber : image relancée");
                    self.restart_streaming(Duration::from_millis(300));
                    return;
                }
            }
        }
        if changed {
            self.announce_screens();
            self.apply_bitrate();
        }
    }

    fn matched_screens(&self) -> Vec<StreamScreen> {
        match_screens(&self.targets, &self.displays)
    }

    /// Avec l'écran virtuel, attend (6 s au plus) que Kyber n'annonce plus que
    /// lui, puis démarre l'image sur le meilleur écran. Multi-écrans : attend
    /// (même délai) que Kyber annonce tous les écrans en place, puis démarre
    /// l'image sur ceux qui sont là.
    fn choose_display(&mut self, deadline_passed: bool) {
        if self.adapting {
            return;
        }
        if self.visitor() {
            return self.choose_share_display(deadline_passed);
        }
        let usable_count = self.displays.iter().filter(|d| usable(d)).count();
        if usable_count == 0 {
            if self.wait_until.is_none() {
                // Aucun écran utilisable dans la liste (Kyber n'annonce que des
                // écrans 0 × 0) : on attend 6 s qu'il en vienne un, puis la
                // session échoue au lieu de rester sur « Connexion ».
                self.wait_until = Some(Instant::now() + Duration::from_secs(6));
            } else if deadline_passed {
                self.wait_until = None;
                let _ = self.tx.send(Msg::Fail(Failure::no_image(t("session.no_display", &[]))));
            }
            return;
        }
        if !self.targets.is_empty() {
            let found = self.matched_screens();
            if found.len() < self.targets.len() && !deadline_passed {
                if self.wait_until.is_none() {
                    self.wait_until = Some(Instant::now() + Duration::from_secs(6));
                }
                return;
            }
            self.wait_until = None;
            if found.first().is_some_and(|s| s.primary) {
                if found.len() < self.targets.len() {
                    warn!("{} écran(s) sur {} annoncé(s) par Kyber : image sur ceux-là", found.len(), self.targets.len());
                }
                self.start_streams(found);
            } else if let Some(d) = self.best_display() {
                warn!("écran principal introuvable dans la liste de Kyber : image sur un écran");
                self.start_streaming(d);
            }
            return;
        }
        // Écran changé ou refait : Kyber doit l'annoncer à sa nouvelle taille.
        if let Some(((w, h), until)) = self.size_awaited {
            let seen = self.displays.iter().any(|d| (d.width.unsigned_abs(), d.height.unsigned_abs()) == (w, h));
            if !seen && !deadline_passed && Instant::now() < until {
                self.wait_until = Some(self.wait_until.map_or(until, |w| w.min(until)));
                return;
            }
            if !seen {
                warn!("Kyber n'annonce pas l'écran en {w} × {h}");
            }
            self.size_awaited = None;
        }
        if self.virtual_display() && usable_count != 1 && !deadline_passed && !self.session_display_known() {
            if self.wait_until.is_none() {
                self.wait_until = Some(Instant::now() + Duration::from_secs(6));
            }
            return;
        }
        self.wait_until = None;
        if let Some(d) = self.best_display() {
            self.start_streaming(d);
        }
    }

    /// Session d'invité, ou d'emprunt : l'écran que la Station donne (Kyber ne
    /// laisse que lui), attendu 6 s au plus ; à défaut le seul écran que Kyber
    /// annonce.
    fn choose_share_display(&mut self, deadline_passed: bool) {
        let Some(id) = self.guest.as_ref().map(|g| g.joined.display.id).or_else(|| self.borrow.as_ref().map(|b| b.display.id)).or_else(|| self.near.as_ref().map(|o| o.display.id)) else { return };
        match share_display(id, &self.displays) {
            Some(d) => {
                self.wait_until = None;
                if d.id != id {
                    info!("écran du partage annoncé sous le numéro {} (attendu : {id})", d.id);
                }
                self.start_streaming(d);
            }
            None if !deadline_passed => {
                if self.wait_until.is_none() {
                    self.wait_until = Some(Instant::now() + Duration::from_secs(6));
                }
            }
            None => {
                self.wait_until = None;
                let _ = self.tx.send(Msg::Fail(Failure::no_image(t("share.display_missing", &[]))));
            }
        }
    }

    /// Station Mac dont les écrans sont restés allumés : celui de la session
    /// se reconnaît sans attendre : en haut à gauche, à sa taille.
    fn session_display_known(&self) -> bool {
        self.prepared.as_ref().is_some_and(|p| p.displays_on)
            && self.prepared_size().is_some_and(|(w, h)| self.displays.iter().any(|d| (d.x, d.y) == (0, 0) && (d.width.unsigned_abs(), d.height.unsigned_abs()) == (w, h)))
    }

    fn best_display(&self) -> Option<Display> {
        let list: Vec<&Display> = self.displays.iter().filter(|d| usable(d)).collect();
        if let Some(id) = self.picked {
            if let Some(d) = list.iter().find(|d| d.id == id) {
                return Some((*d).clone());
            }
        }
        if list.len() == 1 {
            return Some(list[0].clone());
        }
        // L'écran affiché revenu sous un autre numéro (câble rebranché, écran
        // recréé) : même place et même taille. Kyber connaît le nom de l'écran
        // mais kyclient ne le transmet pas, d'où la géométrie.
        if let Some(last) = &self.last_shown {
            if let Some(d) = list.iter().find(|d| {
                d.x == last.x && d.y == last.y && d.width == last.width && d.height == last.height
            }) {
                return Some((*d).clone());
            }
        }
        if let Some((w, h)) = self.prepared_size() {
            let same: Vec<&&Display> = list
                .iter()
                .filter(|d| d.width as u32 == w && d.height as u32 == h)
                .collect();
            // L'écran virtuel est placé en haut à gauche du bureau.
            if let Some(d) = same.iter().find(|d| d.x == 0 && d.y == 0).or(same.first()) {
                return Some((**d).clone());
            }
        }
        list.iter()
            .find(|d| d.x == 0 && d.y == 0)
            .or(list.first())
            .map(|d| (*d).clone())
    }

    /// Image sur un écran de l'ordinateur (session à un écran, ou Station
    /// qui n'en gère qu'un : l'écran principal de l'appareil).
    fn start_streaming(&mut self, display: Display) {
        let screen = StreamScreen { screen: self.primary_screen(), display, refresh: self.stream_mode.refresh, primary: true };
        self.start_streams(vec![screen]);
    }

    /// Image sur ces écrans de l'ordinateur, le principal en premier : une
    /// entrée vidéo par écran dans la session de Kyber.
    fn start_streams(&mut self, screens: Vec<StreamScreen>) {
        let Some(client) = self.client.clone() else { return };
        let Some(display) = screens.first().map(|s| s.display.clone()) else { return };
        let s = self.effective();
        self.host_size = (display.width as u32, display.height as u32);
        self.list_size = self.host_size;
        self.frame_size = None;
        self.stream_mode.width = self.host_size.0;
        self.stream_mode.height = self.host_size.1;
        self.streams = screens;
        self.first_data = self.streams.iter().map(|_| Arc::new(AtomicBool::new(false))).collect();
        self.lives.forget();
        self.stream_loss = (self.streams.len() == 1).then(|| Arc::new(StreamLoss::default()));
        self.keyframe_held_logged = false;
        self.mute_check_at = (self.streams.len() > 1).then(|| Instant::now() + MUTED_AFTER);
        let bitrate = self.effective_bitrate();
        if self.streams.len() > 1 {
            let others: Vec<String> = self.streams[1..]
                .iter()
                .map(|s| format!("écran {} ({}×{} à {} Hz, en {},{})", s.display.id, s.display.width, s.display.height, s.refresh, s.display.x, s.display.y))
                .collect();
            info!("image sur {} écrans : principal {}, puis {}", self.streams.len(), display.id, others.join(", "));
        }
        let hdr: Vec<bool> = self.streams.iter().map(|st| self.stream_hdr_for(st.screen, &s)).collect();
        info!(
            "image : écran {} ({}×{}), {} {}{}, {} Mbit/s, {}{}",
            display.id,
            display.width,
            display.height,
            s.codec.label(),
            if s.yuv444 { "4:4:4" } else { "4:2:0" },
            if hdr.iter().any(|h| *h) { format!(", HDR {hdr:?}") } else { String::new() },
            bitrate / 1_000_000,
            if s.reliable { "fiable" } else { "rapide" },
            if self.fallback > 0 { format!(" (repli {})", self.fallback) } else { String::new() }
        );
        let audio_wanted = self.prepared.as_ref().and_then(|p| p.audio_channels).unwrap_or(0) > 0
            || self.params.audio_channels > 0;
        let audio = if audio_wanted {
            self.platform.audio_handler().map(|h| {
                // Son coupé ou non (plusieurs ordinateurs) : le moteur derrière
                // le gestionnaire prend l'état de la session.
                if let Some(engine) = h.clone().audio_engine() {
                    self.focus.attach_audio(&engine);
                }
                AudioSessionConfig {
                    audio_buffer: None,
                    packet_sink: Some(packet_sink_watched(h, None, self.lives.sound())),
                }
            })
        } else {
            None
        };
        self.platform.on_display(&display);
        let multi = self.multi();
        if multi {
            self.announce_screens();
        }
        if hdr.iter().any(|h| *h) {
            self.hdr_used.store(true, Ordering::Relaxed);
        }
        self.platform.on_hdr(&hdr);
        self.stream_hdr = hdr.clone();
        self.stream_format = Some((s.codec, s.yuv444));
        // La plateforme crée sa chaîne d'entrées ici (sur ce fil) et n'en rend
        // que la chaîne kynput : le cœur la retrouve pour lui donner l'état de
        // la session (active ou non), ses droits (invité) et les manettes de
        // son lecteur. Un spectateur n'en a pas : aucune entrée demandée à
        // Kyber, rien de branché au lecteur de manettes.
        let wants_input = self.wants_input();
        let input_config = if wants_input {
            let (pipeline, input) = crate::input::pipeline::created_during(|| self.platform.input_pipeline());
            if let Some(input) = &input {
                self.focus.attach_input(input);
                self.pen.attach(input);
                self.pads.attach(input);
                input.attach_keyboard(self.keyboard.clone());
                input.attach_extra_display(self.extra_display.clone());
                input.attach_presence(self.presence.clone());
            }
            self.pipeline = Some(pipeline.clone());
            Some(InputSessionConfig {
                pipeline,
                // « Xbox » passe par la manette annoncée ([`crate::input::pad_view`]) :
                // le choix change alors en pleine session, ce que ce réglage de
                // Kyber, lu une fois, ne permet pas.
                gamepad_force_xbox360: Some(false),
                clipboard: self.input_clipboard(),
                text_field: self.platform.opens_keyboard(),
            })
        } else {
            self.pipeline = None;
            None
        };
        self.stream_input = wants_input;
        let window_handle = self.platform.window_handle();
        let stream_loss = if multi { None } else { self.stream_loss.clone() };
        // En-tête `KNPW` version 2 (métadonnées HDR10) demandé pour toutes
        // les apps, avant la première demande d'image (KYB-29).
        crate::pyrowave::ask_header_v2();
        let images = self.lives.images(self.streams.len());
        let video: Vec<VideoSessionConfig> = self
            .streams
            .iter()
            .zip(&self.first_data)
            .zip(&hdr)
            .zip(&images)
            .map(|(((screen, first_data), &hdr), life)| {
                let handler: Arc<dyn PacketHandler> = if multi {
                    Arc::new(ScreenSink { inner: self.platform.screen_video_handler(screen.screen), first_data: first_data.clone() })
                } else if let Some(look) = self.look.as_ref().filter(|l| !l.gate.turned()) {
                    look.gate.host()
                } else {
                    self.platform.video_handler()
                };
                VideoSessionConfig {
                    display_id: screen.display.id,
                    codec: s.codec.kyber(),
                    // PyroWave : le format que la Station prend si elle ne le
                    // propose plus (correctif 0025) ; l'app suit alors le
                    // paquet de codec, comme toujours.
                    #[cfg(feature = "pyrowave")]
                    fallback_codec: (s.codec == Codec::PyroWave)
                        .then(|| crate::profile::pyrowave_fallback(self.capabilities().unwrap_or_default()).kyber()),
                    yuv444: s.yuv444,
                    hdr,
                    intra_refresh: None,
                    player: VideoPlayerConfig {
                        window_handle,
                        software_decode: false,
                        video_buffer: 0,
                        packet_sink: Some(packet_sink_watched(handler, stream_loss.clone(), life.clone())),
                    },
                }
            })
            .collect();
        let config = StreamingSessionConfig {
            bitrate,
            video,
            video_protocol: if s.reliable {
                VideoProtocol::Reliable
            } else {
                VideoProtocol::UnreliableFec
            },
            audio,
            audio_protocol: AudioProtocol::UnreliableFec,
            input: input_config,
        };
        self.streaming = Some(display.clone());
        self.adaptive.new_path();
        self.repair = None;
        self.repair_share = RepairShare::default();
        self.last_shown = Some(display);
        self.streaming_fallback = self.fallback;
        self.keyframe = None;
        self.image_expected();
        self.status(Status::FirstImages);
        // Caméra de l'appareil (correctif 0085) : demandée à chaque départ,
        // jamais pour un invité d'un partage.
        let mut kinds = if self.platform.sends_camera() && !self.params.is_guest() {
            vec![crate::camera::KIND.to_owned()]
        } else {
            Vec::new()
        };
        // Micro de l'appareil (docs/micro.md) : demandé à chaque départ, même
        // coupé et aussi pour un invité (la Station décide de son droit).
        if crate::micro::device_has_microphone() && !self.looks() {
            kinds.push(crate::micro::KIND.to_owned());
            let guest = self.params.is_guest() || self.params.is_borrower();
            self.microphone.set_identity(&self.params.device.name, guest);
        }
        client.set_uplink_kinds(kinds);
        // Kyber 0.30 : le plan de données (KyProto) s'ouvre avec le premier
        // flux, puis sert aux suivants.
        match client.start_streaming(config, Some(DataPlaneConfig::Kymux(KymuxConfig::KyProto))) {
            Ok(()) => self.platform.on_stream_started(),
            Err(e) => {
                let _ = self.tx.send(Msg::Fail(t("session.start_image", &[("error", &e.to_string())]).into()));
            }
        }
        self.refresh_restore_offer();
    }

    /// Un flux neuf part : sa première image est attendue, et rien de ce que
    /// le décodeur de l'appareil a dit du précédent ne vaut pour lui.
    fn image_expected(&mut self) {
        self.has_image.store(false, Ordering::Relaxed);
        self.presence.warned(0);
        self.decoder_trouble = None;
        self.image_deadline = self.params.recovery.watch_image.then(|| Instant::now() + Duration::from_secs(4));
    }

    fn stop_streaming(&mut self) {
        if let Some(c) = &self.client {
            let _ = c.stop_streaming();
        }
        self.camera_offer(None);
        self.microphone.set_uplink(None, false);
        if self.streaming.take().is_some() || self.pipeline.is_some() {
            self.platform.on_stream_stopped();
        }
        self.streams.clear();
        self.first_data.clear();
        self.stream_loss = None;
        self.lives.forget();
        self.mute_check_at = None;
        self.keyframe = None;
        self.image_deadline = None;
    }

    /// Multi-écrans : un écran secondaire resté sans données alors que le
    /// principal en reçoit (son encodeur ne s'est pas ouvert, Kyber a quand
    /// même accepté la session) est retiré : la session se refait sans lui,
    /// et la plateforme le voit comme non créé. Le principal suit les règles
    /// d'une session à un écran.
    fn check_muted(&mut self) {
        let silent = muted_streams(&self.streams, &self.first_data);
        if silent.is_empty() {
            return;
        }
        warn!("écran(s) {silent:?} sans données en {} s : retiré(s), la session se refait", MUTED_AFTER.as_secs());
        self.excluded.extend(&silent);
        self.muted.extend(&silent);
        self.replan(false);
    }

    /// Arrêt puis démarrage sur le meilleur écran de la liste à jour.
    fn restart_streaming(&mut self, after: Duration) {
        self.stop_streaming();
        self.start_at = Some(Instant::now() + after);
    }

    fn finish(&mut self, error: Option<String>) {
        self.ending = true;
        self.alive.store(false, Ordering::Relaxed);
        self.idle_gone();
        // Fermée faute d'activité : dit d'abord, ce n'est ni une panne ni l'hôte.
        if let Some(end) = &self.idle_end {
            info!("{}", end.text(Lang::Fr));
            self.platform.on_idle_end(end);
        }
        // Session d'invité finie par le partage : dit avant la raison.
        if let Some((end, text)) = &self.share_end {
            self.platform.on_share_end(end, text);
        }
        if let Some(end) = self.near_end {
            self.platform.on_near_end(end);
        }
        // Session d'emprunt finie par le prêt : de même.
        if let Some((end, text)) = &self.lend_end {
            self.platform.on_lend_end(*end, text);
        }
        // La raison d'un échec dès l'état « fin en cours » : Admin peut mettre
        // quelques secondes à répondre avant `Ended`.
        self.platform.on_ending(error.as_deref());
        self.status(Status::Ending);
        let report = match self.end_report.take() {
            // Déjà dite à Admin avant le redémarrage de la Station.
            Some(r) => Some(r),
            None => self.release(error.is_some()).map(|(r, _)| r),
        };
        self.status(Status::Ended { error, report });
    }

    /// Clôt la tentative en cours : touches relâchées, image arrêtée, Kyber
    /// déconnecté, fils du signal de vie arrêtés, fin dite à Admin (écrans
    /// et son rétablis). Rend ce qu'Admin confirme, et s'il a répondu ;
    /// `None` sans console.
    fn release(&mut self, failed: bool) -> Option<(EndReport, bool)> {
        self.ending = true;
        self.ear = None;
        self.look = None;
        self.borrowed.end();
        self.alive.store(false, Ordering::Relaxed);
        // Rien ne reste enfoncé sur l'ordinateur.
        if let Some(pipeline) = &self.pipeline {
            pipeline
                .get_input_sink()
                .consume(ControlEvent::FlushKeys.to_packet(InputTarget::Host));
        }
        self.platform.on_stream_stopped();
        if let Some(c) = self.client.take() {
            stop_kyber(c, KYBER_STOP_WITHIN);
        }
        self.pipeline = None;
        self.streaming = None;
        let console = self.console.clone()?;
        // Jamais devenue la nôtre, ou peut-être à l'instant : rien à finir.
        if self.leaves_it || matches!(self.params.role, SessionRole::Passage(_)) {
            return None;
        }
        // Un appel de la mise en route abandonné (« Annuler », Admin muet), ou
        // une préparation lancée en cours de session encore en vol :
        // la fin est dite à Admin après eux, sur un fil à part (sinon Admin
        // finirait la préparation après la fin). La session finit tout de
        // suite, sans rapport ; une Station muette rend de toute façon ses
        // écrans d'elle-même, faute de signal de vie.
        let mut calls: Vec<JoinHandle<()>> = self.inflight.take().into_iter().collect();
        calls.extend(self.prepares.drain(..).filter(|h| !h.is_finished()));
        if !self.visitor() && !calls.is_empty() {
            let device_id = self.device_id.clone();
            let label = self.focus.label().clone();
            let admin = self.admin_key();
            let seen = last_prepare(&admin);
            let spawned = std::thread::Builder::new().name("kybernow-end".into()).spawn(move || {
                journal::enter(label);
                for call in calls {
                    let _ = call.join();
                }
                // Une nouvelle connexion de cet appareil a été préparée depuis : elle seule compte.
                if last_prepare(&admin) != seen {
                    info!("fin non dite à Admin : une connexion plus récente de cet appareil a été préparée depuis");
                    return;
                }
                match console.end(&device_id, None) {
                    Ok(_) => info!("fin dite à Admin après l'appel abandonné"),
                    Err(e) => warn!("fin de session, après l'appel abandonné : {}", e.text(Lang::Fr)),
                }
            });
            if let Err(e) = spawned {
                warn!("fin de session : fil refusé ({e})");
            }
            return None;
        }
        if !self.host_only(HostOnly::End) {
            // Invité : il quitte le partage ; rien à rétablir, pas de rapport.
            if let Some(g) = &self.guest {
                match console.share_leave(&g.joined.guest, &g.joined.secret) {
                    Ok(()) => info!("partage quitté"),
                    Err(e) => warn!("départ du partage : {}", e.text(Lang::Fr)),
                }
            }
            // Écran en plus : il se retire de l'ordinateur, sauf si c'est lui qui a fini.
            if let Some(o) = &self.near
                && self.near_end.is_none()
                && !self.near_waits
                // Un spectateur qui échoue n'annule rien : la Station le dit elle-même.
                && !(failed && o.moves())
            {
                let (console, ask, label) = (console.clone(), o.near.clone(), self.focus.label().clone());
                let stop = move || match console.near_stop(&ask) {
                    Ok(()) => info!("écran en plus retiré"),
                    Err(e) => warn!("écran en plus : départ non dit ({})", e.text(Lang::Fr)),
                };
                if calls.is_empty() {
                    stop();
                } else {
                    // « Annuler » pendant que le tunnel du relais s'ouvre : le départ
                    // attend le même tunnel, la session finit tout de suite.
                    let spawned = std::thread::Builder::new().name("kybernow-end".into()).spawn(move || {
                        journal::enter(label);
                        calls.into_iter().for_each(|c| drop(c.join()));
                        stop();
                    });
                    if let Err(e) = spawned {
                        warn!("écran en plus : fil de départ refusé ({e})");
                    }
                }
            }
            // Emprunt : l'ordinateur n'est rendu que par « Rendre
            // l'ordinateur » ; fermer la session laisse revenir 15 min.
            if let Some(b) = &self.borrow {
                if self.giving_back {
                    match console.lend_leave("lend", &b.lend, &b.secret) {
                        Ok(()) => info!("ordinateur rendu"),
                        Err(e) => warn!("ordinateur pas rendu : {}", e.text(Lang::Fr)),
                    }
                } else if self.lend_end.is_none() {
                    info!("emprunt fermé sans rendre l'ordinateur : retour possible pendant {} min", crate::lend::COME_BACK.as_secs() / 60);
                }
            }
            return None;
        }
        // Une connexion plus récente de cet appareil a été préparée depuis (l'app
        // a cessé d'attendre celle-ci) : la fin ne la couperait pas, elle n'est pas dite.
        if self.prepare_no != 0 && last_prepare(&self.admin_key()) != self.prepare_no {
            info!("fin non dite à Admin : une connexion plus récente de cet appareil a été préparée depuis");
            return None;
        }
        let latency = if failed { None } else { self.latency.session().0 };
        Some(match console.end(&self.device_id, latency) {
            Ok(e) => {
                if !(e.display_restored && e.audio_restored) {
                    warn!("fin : écrans {} son {} ({:?})", e.display_restored, e.audio_restored, e.error);
                }
                let report = EndReport {
                    display_restored: e.display_restored,
                    audio_restored: e.audio_restored,
                    error: e.error,
                };
                (report, true)
            }
            Err(e) => {
                warn!("fin de session : {}", e.text(Lang::Fr));
                // Une erreur d'Admin est une réponse ; pas un compte refusé, ni Admin injoignable.
                let answered = matches!(e, ConsoleError::Http { status, .. } if status != 401 && status != 403);
                let report = EndReport {
                    display_restored: false,
                    audio_restored: false,
                    error: Some(e.to_string()),
                };
                (report, answered)
            }
        })
    }
}

/// Pas de la descente du débit quand l'encodeur refuse l'image, et débit
/// le plus bas essayé (Mbit/s par écran).
const ENCODER_STEP_MBPS: u32 = 50;

/// Plafond de l'encodeur pour `streams` écrans, en bit/s (`per_screen` en
/// Mbit/s : la Station partage le débit entre eux).
fn encoder_cap_of(per_screen: u32, streams: usize) -> u32 {
    per_screen.saturating_mul(streams.max(1) as u32).saturating_mul(1_000_000)
}

/// Ce que l'ordinateur sait faire d'une DualSense (« Manette vue par les
/// jeux : Auto »), quand rien d'autre ne le demande : à part, la connexion
/// n'attend pas. Sans réponse, la manette reste une Xbox jusqu'à l'annonce de
/// la session.
fn ask_pads(console: Arc<Console>, pads: Arc<crate::input::pad_view::PadSwitch>) {
    let ask = move || match console.info() {
        Ok(i) => pads.set_station(i.creates_dualsense()),
        Err(e) => info!("manettes : annonce de la Station illisible ({e})"),
    };
    if let Err(e) = std::thread::Builder::new().name("kybernow-annonce".into()).spawn(ask) {
        warn!("manettes : annonce de la Station pas demandée ({e})");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn plafond_des_encodeurs_par_ecran() {
        assert_eq!(super::encoder_cap_of(290, 1), 290_000_000);
        assert_eq!(super::encoder_cap_of(290, 0), 290_000_000, "aucun flux compté : un écran");
        assert_eq!(super::encoder_cap_of(290, 3), 870_000_000);
        assert_eq!(super::encoder_cap_of(290, 100), u32::MAX, "sans débordement");
    }

    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn pyrowave_definition_ramenee_demandee() {
        let m = |width, height, refresh| Mode { width, height, refresh };
        // Un écran : 4K60 4:2:0 dans 160 Mbit/s (sous le plancher de 249).
        let (mode, plan, l) = pyrowave_request(m(3840, 2160, 60), &[], false, 160).unwrap();
        assert!(plan.is_empty());
        assert_eq!((mode.width, mode.height, mode.refresh), (l.width, l.height, 60));
        assert!(crate::pyrowave::floor_mbps(&[mode], false) <= 160 && mode.height < 2160);
        // 500 Mbit/s : la 4K reste (0,67 bit par pixel, au-dessus du plancher).
        assert_eq!(pyrowave_request(m(3840, 2160, 60), &[], false, 500), None);
        assert_eq!(pyrowave_request(m(3840, 2160, 60), &[], false, 800), None);
        // Deux écrans bord à bord (4K principal à gauche, 1440p à droite) :
        // même échelle, toujours bord à bord.
        let plan = [
            PlannedScreen { device: 0, mode: m(3840, 2160, 60), x: 0, y: 0, primary: true },
            PlannedScreen { device: 1, mode: m(2560, 1440, 60), x: 3840, y: 360, primary: false },
        ];
        let (mode, lowered, l) = pyrowave_request(plan[0].mode, &plan, false, 230).unwrap();
        assert_eq!(mode, lowered[0].mode);
        assert_eq!((l.width, l.height), (lowered[0].mode.width, lowered[0].mode.height));
        assert_eq!(lowered[1].x, lowered[0].mode.width as i32, "{lowered:?}");
        assert!(crate::pyrowave::floor_mbps(&lowered.iter().map(|p| p.mode).collect::<Vec<_>>(), false) <= 230);
        assert_eq!((lowered[1].device, lowered[1].primary), (1, false));
    }

    #[test]
    fn pyrowave_debit_de_la_session() {
        // Un profil : au moins le débit nécessaire, jamais plus que le plafond.
        assert_eq!(pyrowave_session_bitrate(500_000_000, true, 600, None), 600_000_000);
        assert_eq!(pyrowave_session_bitrate(500_000_000, true, 600, Some(550)), 550_000_000);
        // Réglé à la main : gardé, sous le plafond.
        assert_eq!(pyrowave_session_bitrate(300_000_000, false, 600, None), 300_000_000);
        assert_eq!(pyrowave_session_bitrate(900_000_000, false, 600, Some(800)), 800_000_000);
    }

    /// Une tentative qui a tout pour le dernier recours.
    fn eligible() -> Attempt {
        Attempt { enabled: true, prepared: true, shown: false, end_requested: false, restarted: false }
    }

    #[test]
    fn dernier_recours_declenche() {
        // L'image n'arrive pas malgré les réparations, ou Kyber ne répond pas.
        assert!(restart_wanted(Some(Cause::NoImage), eligible()));
        assert!(restart_wanted(Some(Cause::Kyber), eligible()));
        assert!(Recovery::default().restart_station, "activé d'office");
        assert_eq!((STATION_POLL, STATION_BACK_WITHIN), (Duration::from_secs(2), Duration::from_secs(90)));
    }

    #[test]
    fn dernier_recours_exclu() {
        // Erreur ordinaire : Admin injoignable ou refusant le compte, certificat, erreur locale.
        assert!(!restart_wanted(None, eligible()));
        assert_eq!(Failure::from("Admin injoignable".to_string()).cause, None);
        let cases = [
            ("coupé (ligne de commande, bancs d'essai)", Attempt { enabled: false, ..eligible() }),
            ("Admin n'a pas répondu à prepare", Attempt { prepared: false, ..eligible() }),
            ("session établie : une image a été montrée", Attempt { shown: true, ..eligible() }),
            ("fin demandée par Admin ou par un autre appareil", Attempt { end_requested: true, ..eligible() }),
            ("une fois par connexion", Attempt { restarted: true, ..eligible() }),
        ];
        for (why, a) in cases {
            assert!(!restart_wanted(Some(Cause::NoImage), a), "{why}");
            assert!(!restart_wanted(Some(Cause::Kyber), a), "{why}");
        }
    }

    #[test]
    fn causes_de_kyber() {
        use ConnectFailedReason::*;
        for r in [NetworkError, TimedOut, ServerError, WebSocketFailed, ProtocolFailed] {
            assert_eq!(connect_failed_cause(r), Some(Cause::Kyber), "{r:?}");
        }
        // Compte inconnu de Kyber, certificat, configuration de l'appareil : pas de redémarrage.
        for r in [Unauthorized, TlsVerificationFailed, TlsConfigurationFailed] {
            assert_eq!(connect_failed_cause(r), None, "{r:?}");
        }
        assert_eq!(stopped_cause(StopReason::ControlPlaneClosed), Some(Cause::Kyber));
        assert_eq!(stopped_cause(StopReason::ControlPlaneTimeout), Some(Cause::Kyber));
        assert_eq!(stopped_cause(StopReason::DecodeError), None);
        assert_eq!(stopped_cause(StopReason::Requested), None);
    }

    /// Fausse console : refuse le redémarrage (une fois) ou l'accepte, puis
    /// revient au `back_after`-ième appel de `info` (jamais si `None`).
    struct FakeAdmin {
        refuse: Mutex<Option<StationError>>,
        back_after: Option<usize>,
        polls: AtomicUsize,
        restarts: Mutex<Vec<(String, bool)>>,
    }

    impl FakeAdmin {
        fn new(refuse: Option<StationError>, back_after: Option<usize>) -> Self {
            Self { refuse: Mutex::new(refuse), back_after, polls: AtomicUsize::new(0), restarts: Mutex::new(Vec::new()) }
        }

        fn polls(&self) -> usize {
            self.polls.load(Ordering::SeqCst)
        }
    }

    impl StationAdmin for FakeAdmin {
        fn restart(&self, device_id: &str, force: bool) -> Result<(), StationError> {
            self.restarts.lock().unwrap().push((device_id.to_string(), force));
            self.refuse.lock().unwrap().take().map_or(Ok(()), Err)
        }

        fn back(&self) -> bool {
            let n = self.polls.fetch_add(1, Ordering::SeqCst) + 1;
            self.back_after.is_some_and(|k| n >= k)
        }
    }

    const POLL: Duration = Duration::from_millis(2);

    fn sleep_only(d: Duration) -> bool {
        std::thread::sleep(d);
        false
    }

    #[test]
    fn redemarrage_refuse_la_session_echoue() {
        let refusals = [
            StationError::InSession { device: Some("Apple TV du salon".into()), message: "en session".into() },
            StationError::TooSoon { seconds: Some(42), message: "trop tôt".into() },
            StationError::Unsupported,
            StationError::Busy { message: "déjà en cours".into() },
            StationError::Other(ConsoleError::Network("injoignable".into())),
        ];
        for refusal in refusals {
            let kind = refusal.kind();
            let admin = FakeAdmin::new(Some(refusal), Some(1));
            let mut shown = 0;
            let r = repair(&admin, "mac-1", POLL, Duration::from_secs(1), || shown += 1, sleep_only);
            assert!(matches!(r, Repair::Refused(ref e) if e.kind() == kind), "{kind} : {r:?}");
            assert_eq!(shown, 0, "{kind} : rien à afficher");
            assert_eq!(admin.polls(), 0, "{kind} : pas d'attente");
            // Jamais au détriment d'un autre appareil : sans `force`, au nom de cet appareil.
            assert_eq!(*admin.restarts.lock().unwrap(), vec![("mac-1".to_string(), false)]);
        }
    }

    #[test]
    fn redemarrage_accepte_puis_retour() {
        // Admin injoignable deux fois (la Station redémarre), puis revenu.
        let admin = FakeAdmin::new(None, Some(3));
        let mut shown = 0;
        let r = repair(&admin, "mac-1", POLL, Duration::from_secs(5), || shown += 1, sleep_only);
        assert!(matches!(r, Repair::Back), "{r:?}");
        assert_eq!(shown, 1);
        assert_eq!(admin.polls(), 3);
        assert_eq!(*admin.restarts.lock().unwrap(), vec![("mac-1".to_string(), false)]);
    }

    #[test]
    fn station_pas_revenue_a_temps() {
        let admin = FakeAdmin::new(None, None);
        let start = Instant::now();
        let r = repair(&admin, "mac-1", Duration::from_millis(5), Duration::from_millis(40), || {}, sleep_only);
        assert!(matches!(r, Repair::Late), "{r:?}");
        assert!(start.elapsed() >= Duration::from_millis(40));
        // Un essai par intervalle, rien au-delà du délai.
        assert!((1..=8).contains(&admin.polls()), "{} essais", admin.polls());
    }

    #[test]
    fn annule_pendant_l_attente() {
        let admin = FakeAdmin::new(None, None);
        let mut waits = 0;
        let r = repair(&admin, "mac-1", POLL, Duration::from_secs(5), || {}, |d| {
            waits += 1;
            assert!(d <= POLL);
            waits == 2
        });
        assert!(matches!(r, Repair::Cancelled), "{r:?}");
        assert_eq!(admin.polls(), 1);
    }

    #[test]
    fn raison_apres_le_redemarrage() {
        let f = after_restart(Failure::no_image("l'ordinateur n'envoie pas d'image".into()));
        assert_eq!(f.cause, Some(Cause::NoImage));
        assert!(f.text.contains("l'ordinateur n'envoie pas d'image") && f.text.len() > 40, "{}", f.text);
        // Une autre erreur (Admin, compte) reste telle quelle.
        let other = Failure::from("Admin injoignable".to_string());
        assert_eq!(after_restart(other.clone()), other);
        assert_eq!(
            i18n::tr(Lang::Fr, "session.after_station_restart", &[("reason", "connexion au flux impossible")]),
            "connexion au flux impossible, même après un redémarrage de la Station"
        );
        assert_eq!(
            i18n::tr(Lang::En, "session.after_station_restart", &[("reason", "cannot connect to the stream")]),
            "cannot connect to the stream, even after restarting the Station"
        );
        assert!(i18n::tr(Lang::Fr, "session.station_not_back", &[]).starts_with("la Station tarde à revenir"));
        assert!(i18n::tr(Lang::En, "session.station_not_back", &[]).starts_with("the Station is taking a while"));
    }

    fn planned(device: usize, w: u32, h: u32, hz: u32, x: i32, y: i32, primary: bool) -> PlannedScreen {
        PlannedScreen { device, mode: Mode { width: w, height: h, refresh: hz }, x, y, primary }
    }

    fn prepared(screens: Option<Vec<Option<ScreenMode>>>) -> Prepared {
        Prepared {
            virtual_display: true,
            applied: Some(Mode { width: 3840, height: 2160, refresh: 160 }),
            audio_channels: None,
            kyber_port: None,
            kyber_host: None,
            heartbeat_seconds: 5,
            kyber_fingerprint: None,
            screens,
            hdr: Vec::new(),
            kyber_token: None,
            holder: None,
            title: None,
            resize: ResizeAbility::OnRequest,
            sizes: Vec::new(),
            direct: None,
            displays_on: false,
        }
    }

    fn display(id: u32, x: i32, y: i32, width: i32, height: i32) -> Display {
        Display { id, x, y, width, height }
    }

    /// Le plan du Mac de l'auteur : XG32UQ principal (écran 1 de l'appareil),
    /// MacBook Pro à gauche (0), Studio Display à droite (2).
    fn plan_auteur() -> Vec<PlannedScreen> {
        vec![
            planned(1, 3840, 2160, 160, 0, 0, true),
            planned(0, 3456, 2234, 60, -3456, 600, false),
            planned(2, 5120, 2880, 60, 3840, 0, false),
        ]
    }

    #[test]
    fn ecrans_en_place_d_apres_la_station() {
        let plan = plan_auteur();
        let applied: Vec<Option<ScreenMode>> = plan.iter().map(|p| Some(p.request())).collect();
        let t = targets(&plan, &prepared(Some(applied.clone())));
        assert_eq!(t.iter().map(|(d, _)| *d).collect::<Vec<_>>(), [1, 0, 2], "ordre de la demande, écran de l'appareil");
        assert!(t[0].1.primary);
        // Un écran que la Station n'a pas pu créer : les autres restent.
        let mut partial = applied.clone();
        partial[1] = None;
        assert_eq!(targets(&plan, &prepared(Some(partial))).iter().map(|(d, _)| *d).collect::<Vec<_>>(), [1, 2]);
        // Station qui ne gère qu'un écran (pas de `screens`) : session à un écran.
        assert!(targets(&plan, &prepared(None)).is_empty());
        // Sans écran principal : session à un écran.
        let mut no_primary = applied;
        no_primary[0] = None;
        assert!(targets(&plan, &prepared(Some(no_primary))).is_empty());
        // Les autres écrans retirés en session : le principal seul, avec `screens` à une entrée.
        assert_eq!(targets(&plan[..1], &prepared(Some(vec![Some(plan[0].request())]))).len(), 1);
        // Pas de plan : session à un écran.
        assert!(targets(&[], &prepared(Some(vec![Some(plan[0].request())]))).is_empty());
    }

    #[test]
    fn ecrans_retrouves_chez_kyber() {
        let plan = plan_auteur();
        let t = targets(&plan, &prepared(Some(plan.iter().map(|p| Some(p.request())).collect())));
        // Kyber annonce les écrans dans un autre ordre, avec un écran 0 × 0 en plus.
        let kyber = vec![display(7, 3840, 0, 5120, 2880), display(9, 0, 0, 0, 0), display(5, -3456, 600, 3456, 2234), display(3, 0, 0, 3840, 2160)];
        let m = match_screens(&t, &kyber);
        assert_eq!(m.iter().map(|s| (s.screen, s.display.id, s.refresh, s.primary)).collect::<Vec<_>>(), [(1, 3, 160, true), (0, 5, 60, false), (2, 7, 60, false)]);
        // Pas encore tous annoncés : ceux qui sont là.
        let m = match_screens(&t, &kyber[..2]);
        assert_eq!(m.iter().map(|s| s.display.id).collect::<Vec<_>>(), [7]);
        // Position différente mais taille unique : retrouvé par la taille.
        let moved = vec![display(3, 0, 0, 3840, 2160), display(5, -3456, 0, 3456, 2234), display(7, 3840, 0, 5120, 2880)];
        assert_eq!(match_screens(&t, &moved).len(), 3);
        // Ce que la plateforme apprend : l'écran non annoncé n'a pas pu être créé.
        let shown = match_screens(&t, &kyber[..3]);
        assert_eq!(not_created(&plan, &t, &shown, &[]), [1]);
        assert!(not_created(&plan, &t, &match_screens(&t, &kyber), &[]).is_empty());
        // Station à un écran, ou principal seul accepté : rien de « non créé »,
        // la session est sur l'écran principal seul.
        assert!(not_created(&plan, &[], &shown[..1], &[]).is_empty());
        assert!(not_created(&plan, &t[..1], &shown[..1], &[]).is_empty());
        // Un écran retiré parce que muet reste « non créé ».
        assert_eq!(not_created(&plan[..2], &t[..1], &shown[..1], &[2]), [2]);
        // Deux écrans libres de la même taille : pas de devinette.
        let twins = vec![
            planned(0, 1920, 1080, 60, 0, 0, true),
            planned(1, 1920, 1080, 60, 1920, 0, false),
            planned(2, 1920, 1080, 60, -1920, 0, false),
        ];
        let t = targets(&twins, &prepared(Some(twins.iter().map(|p| Some(p.request())).collect())));
        let kyber = vec![display(1, 0, 0, 1920, 1080), display(2, 1920, 50, 1920, 1080), display(3, -1920, 50, 1920, 1080)];
        assert_eq!(match_screens(&t, &kyber).iter().map(|s| s.display.id).collect::<Vec<_>>(), [1]);
    }

    #[test]
    fn ecran_muet_retire() {
        let streams: Vec<StreamScreen> = [(1, true), (0, false), (2, false)]
            .iter()
            .map(|&(screen, primary)| StreamScreen { screen, display: display(screen as u32, 0, 0, 100, 100), refresh: 60, primary })
            .collect();
        let flags = |v: [bool; 3]| v.iter().map(|&b| Arc::new(AtomicBool::new(b))).collect::<Vec<_>>();
        assert_eq!(muted_streams(&streams, &flags([true, true, false])), [2], "le Studio Display reste muet");
        assert_eq!(muted_streams(&streams, &flags([true, false, false])), [0, 2]);
        assert!(muted_streams(&streams, &flags([false, false, false])).is_empty(), "principal muet : ses propres règles");
        assert!(muted_streams(&streams, &flags([true, true, true])).is_empty());
        assert!(muted_streams(&streams[..1], &flags([true, false, false])).is_empty(), "un écran : rien");
        assert_eq!(MUTED_AFTER, Duration::from_secs(4));
    }

    #[test]
    fn premieres_donnees_notees_par_ecran() {
        struct Count(AtomicUsize);
        impl PacketHandler for Count {
            fn packet(&self, _: Packet<'_>) {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
        }
        let inner = Arc::new(Count(AtomicUsize::new(0)));
        let flag = Arc::new(AtomicBool::new(false));
        let sink = ScreenSink { inner: inner.clone(), first_data: flag.clone() };
        sink.packet_from(4, Packet::Codec { codec: crate::media::FOURCC_HEVC });
        assert!(!flag.load(Ordering::SeqCst), "le format n'est pas une donnée");
        sink.packet_from(4, Packet::Media { is_config: true, is_key: false, pts: 0, data: &[0, 0, 1], resume: None });
        assert!(flag.load(Ordering::SeqCst));
        assert_eq!(inner.0.load(Ordering::SeqCst), 2, "tout passe à la plateforme");
    }

    // Une session sans réseau : un Worker avec une fausse plateforme, pour
    // les décisions du multi-écrans qui ne demandent ni Admin ni Kyber.

    #[derive(Default)]
    struct Recorder {
        screens: Mutex<Vec<(Vec<usize>, Vec<usize>)>>,
        /// États et raisons de fin reçus, dans l'ordre.
        events: Mutex<Vec<String>>,
        /// KyberNow Share : rôles de l'invité, fins par le partage, invités
        /// de l'hôte (leur nombre ; `None` : pas de partage), rapports de fin.
        roles: Mutex<Vec<(ShareRole, Option<ShareRole>)>>,
        guests: Mutex<Vec<Option<usize>>>,
        reports: Mutex<Vec<bool>>,
        modes: Mutex<Vec<(Mode, bool)>>,
        images: Mutex<Vec<(ShareImage, Option<ShareImage>, Option<String>)>>,
        routes: Mutex<Vec<crate::relay::RouteInfo>>,
        relay_errors: Mutex<Vec<(crate::relay::RelayError, String)>>,
        lend_notices: Mutex<Vec<(crate::lend::LendNotice, String)>>,
        lends: Mutex<Vec<Option<crate::lend::LendView>>>,
        notices: Mutex<Vec<Notice>>,
        /// Enregistrement : actif, et l'avis bref.
        recordings: Mutex<Vec<(bool, Option<String>)>>,
        /// PyroWave qui ne s'ouvre pas : le format de repli et l'avis.
        fallbacks: Mutex<Vec<(Codec, String)>>,
        /// Clavier de l'appareil : demandé ou non, et les ordres reçus.
        opens_keyboard: AtomicBool,
        warns_idle: AtomicBool,
        idle: Mutex<Vec<Option<IdleNotice>>>,
        follow: Mutex<Vec<FollowNotice>>,
        keyboard: Mutex<Vec<crate::rules::keyboard::Order>>,
        titles: Mutex<Vec<crate::titles::State>>,
        lost: Mutex<Vec<String>>,
    }

    impl Platform for Recorder {
        fn on_passage(&self, step: &crate::passage::Step) {
            self.events.lock().unwrap().push(format!("passage {step:?}"));
        }
        fn on_moved(&self, moved: &crate::near::Moved) {
            self.events.lock().unwrap().push(format!("partie sur {}", moved.to.label()));
        }
        fn on_stream_lost(&self, text: &str) {
            self.lost.lock().unwrap().push(text.to_owned());
        }
        fn on_title(&self, progress: &crate::titles::Progress) {
            self.titles.lock().unwrap().push(progress.state);
        }
        fn opens_keyboard(&self) -> bool {
            self.opens_keyboard.load(Ordering::Relaxed)
        }
        fn warns_idle(&self) -> bool {
            self.warns_idle.load(Ordering::Relaxed)
        }
        fn on_idle(&self, notice: Option<&IdleNotice>) {
            self.idle.lock().unwrap().push(notice.cloned());
        }
        fn on_follow(&self, notice: &FollowNotice) {
            self.follow.lock().unwrap().push(notice.clone());
        }
        fn on_idle_end(&self, end: &IdleEnd) {
            self.events.lock().unwrap().push(format!("inactive {:?} {:?} {}", end.who, end.minutes, end.text(Lang::Fr)));
        }
        fn on_keyboard(&self, order: crate::rules::keyboard::Order) {
            self.keyboard.lock().unwrap().push(order);
        }
        fn on_pyrowave_fallback(&self, codec: Codec, text: &str) {
            self.fallbacks.lock().unwrap().push((codec, text.to_owned()));
        }
        fn on_decoder_fallback(&self, text: &str) {
            self.fallbacks.lock().unwrap().push((Codec::H264, text.to_owned()));
        }
        fn on_recording(&self, state: &crate::recording::RecordingState, notice: Option<&str>, _computer: Option<&str>) {
            self.recordings.lock().unwrap().push((state.active, notice.map(str::to_owned)));
        }
        fn window_handle(&self) -> WindowHandle {
            unreachable!("pas d'image dans ces tests")
        }
        fn video_handler(&self) -> Arc<dyn PacketHandler> {
            unreachable!("pas d'image dans ces tests")
        }
        fn audio_handler(&self) -> Option<Arc<dyn PacketHandler>> {
            None
        }
        fn input_pipeline(&self) -> Pipeline {
            unreachable!("pas d'image dans ces tests")
        }
        fn on_status(&self, s: &Status) {
            let line = match s {
                Status::Ending => "fin en cours".to_string(),
                Status::Ended { error, report } => {
                    self.reports.lock().unwrap().push(report.is_some());
                    format!("terminée {error:?}")
                }
                other => format!("{other:?}"),
            };
            self.events.lock().unwrap().push(line);
        }
        fn on_ending(&self, error: Option<&str>) {
            self.events.lock().unwrap().push(format!("raison {error:?}"));
        }
        fn on_share_role(&self, role: ShareRole, previous: Option<ShareRole>) {
            self.roles.lock().unwrap().push((role, previous));
        }
        fn on_mode(&self, mode: Mode, virtual_display: bool) {
            self.modes.lock().unwrap().push((mode, virtual_display));
        }
        fn on_share_image(&self, image: &ShareImage, previous: Option<&ShareImage>, notice: Option<&str>) {
            self.images.lock().unwrap().push((image.clone(), previous.cloned(), notice.map(str::to_string)));
        }
        fn on_route(&self, route: &crate::relay::RouteInfo) {
            self.routes.lock().unwrap().push(route.clone());
        }
        fn on_lend_notice(&self, notice: &crate::lend::LendNotice, text: &str) {
            self.lend_notices.lock().unwrap().push((*notice, text.to_string()));
        }
        fn on_lend_end(&self, end: crate::lend::LendEnd, text: &str) {
            self.events.lock().unwrap().push(format!("prêt {end:?} {text:?}"));
        }
        fn on_lend(&self, lend: Option<&crate::lend::LendView>) {
            self.lends.lock().unwrap().push(lend.cloned());
        }
        fn on_relay_error(&self, error: &crate::relay::RelayError, text: &str) {
            self.relay_errors.lock().unwrap().push((error.clone(), text.to_string()));
            self.events.lock().unwrap().push(format!("relais {}", error.kind()));
        }
        fn on_share_end(&self, end: &ShareEnd, text: &str) {
            self.events.lock().unwrap().push(format!("fin du partage {end:?} : {text}"));
        }
        fn on_guests(&self, share: Option<&ShareState>) {
            self.guests.lock().unwrap().push(share.map(|s| s.guests.len()));
        }
        fn on_display(&self, _: &Display) {}
        fn on_notice(&self, notice: &Notice) {
            self.notices.lock().unwrap().push(notice.clone());
        }
        fn on_screens(&self, screens: &[StreamScreen], not_created: &[usize]) {
            self.screens.lock().unwrap().push((screens.iter().map(|s| s.screen).collect(), not_created.to_vec()));
        }
    }

    fn device_screen(x: f64, primary: bool) -> crate::screens::DeviceScreen {
        crate::screens::DeviceScreen { x, y: 0.0, width: 1920.0, height: 1080.0, pixel_width: 1920, pixel_height: 1080, refresh: 60, primary, hdr: false, luminance: None }
    }

    /// Les relances sans image se comptent de suite, pas sur toute la session :
    /// une image revenue les remet à zéro.
    #[test]
    fn une_image_remet_les_relances_sans_image_a_zero() {
        let (mut w, _) = worker(crate::profile::Profile::Bureau, two_screens(0));
        // Windows : l'app veille elle-même et dit `no_image`.
        assert!(!w.params.recovery.watch_image);
        // Ce que fait la boucle quand un flux part, puis à chaque tour.
        let starts = |w: &mut Worker| {
            w.start_at = None;
            w.streaming = Some(display(1, 0, 0, 1920, 1080));
            w.image_expected();
            w.image_back();
        };
        starts(&mut w);
        // Une relance de temps en temps, dans une longue session : jamais la fin.
        for _ in 0..5 {
            assert!(w.no_image_restart().is_none());
            assert!(w.streaming.is_none(), "arrêté : la boucle ne regarde plus l'image d'avant");
            starts(&mut w);
            assert_eq!(w.no_image, 1, "pas encore d'image : la relance compte");
            w.has_image.store(true, Ordering::Relaxed);
            w.image_back();
            assert_eq!(w.no_image, 0);
        }
        // L'image ne revient pas : trois relances, puis la fin, même si une image s'était montrée avant.
        for n in 1..=3 {
            assert!(w.no_image_restart().is_none());
            starts(&mut w);
            assert_eq!(w.no_image, n);
        }
        assert!(w.no_image_restart().is_some(), "la quatrième y met fin");
    }

    /// Le gestionnaire d'une app qui tombe sur chaque paquet.
    struct Falls;
    impl PacketHandler for Falls {
        fn packet(&self, _: Packet<'_>) {
            panic!("panique forcée");
        }
    }

    /// Un flux qui commence et dont le gestionnaire panique, comme Kyber
    /// l'appelle ; rendu, il le fermerait.
    fn fallen(life: Arc<StreamLife>) -> kyclient::media_sink::PacketSink {
        let sink = packet_sink_watched(Arc::new(Falls), None, life);
        let p = kyclient::media_sink::MediaPacket {
            kind: kyclient::media_sink::MediaPacketKind::Codec,
            source_id: 0,
            codec: crate::media::FOURCC_OPUS,
            is_config: false,
            is_key: false,
            pts: 0,
            missing_samples: 0,
            data: std::ptr::null(),
            len: 0,
        };
        for _ in 0..3 {
            (sink.cb)(&p, sink.userdata as *mut std::ffi::c_void);
        }
        sink
    }

    /// Un flux vivant, dont le gestionnaire tombe quand on le demande : rend
    /// de quoi lui envoyer des paquets (vrai : celui-là fait tomber).
    fn alive(life: Arc<StreamLife>) -> impl Fn(bool) {
        struct Sometimes(Arc<AtomicBool>);
        impl PacketHandler for Sometimes {
            fn packet(&self, _: Packet<'_>) {
                assert!(!self.0.load(Ordering::Relaxed), "panique forcée");
            }
        }
        let falls = Arc::new(AtomicBool::new(false));
        let sink = packet_sink_watched(Arc::new(Sometimes(falls.clone())), None, life);
        let send = move |fall: bool| {
            // Le tout, pas ses seuls champs : sinon il serait rendu dès la sortie d'ici.
            let sink = &sink;
            falls.store(fall, Ordering::Relaxed);
            let p = kyclient::media_sink::MediaPacket {
                kind: kyclient::media_sink::MediaPacketKind::Codec,
                source_id: 0,
                codec: crate::media::FOURCC_OPUS,
                is_config: false,
                is_key: false,
                pts: 0,
                missing_samples: 0,
                data: std::ptr::null(),
                len: 0,
            };
            (sink.cb)(&p, sink.userdata as *mut std::ffi::c_void);
        };
        send(false);
        send
    }

    /// Une panique sur un paquet, ou de temps en temps : le flux avance encore.
    #[test]
    fn une_panique_passagere_ne_relance_rien() {
        let (mut w, seen) = worker(crate::profile::Profile::Jeu, two_screens(0));
        let (sound, image) = playing(&mut w);
        let (sound, _image) = (alive(sound), alive(image));
        let t = Instant::now();
        let mut tick = 0u32;
        let mut turn = |w: &mut Worker| {
            tick += 1;
            w.watch_streams(t + Duration::from_millis(100 * u64::from(tick)))
        };
        // Un paquet, puis plus rien (écran immobile, silence).
        sound(true);
        assert!((0..30).all(|_| !turn(&mut w)));
        // Quatre de suite puis un qui passe, sans fin, vus toujours au pire moment.
        for _ in 0..50 {
            sound(false);
            (0..4).for_each(|_| sound(true));
            assert!(!turn(&mut w));
        }
        assert!(seen.lost.lock().unwrap().is_empty() && w.streaming.is_some());
        // Plus aucun ne passe : là, il est mort.
        assert!((0..15).any(|_| { sound(true); turn(&mut w) }));
    }

    /// Le son relancé par nous : une image lente à revenir, ou refusée une
    /// fois, ne coûte pas de débit à la session.
    #[test]
    fn notre_relance_ne_baisse_pas_le_debit() {
        let start = || {
            let (mut w, _) = worker(crate::profile::Profile::Jeu, two_screens(0));
            w.params.recovery = Recovery { watch_image: true, fallback_bitrate: Some(5_000_000), restart_station: false };
            playing(&mut w);
            w
        };
        let t = Instant::now();
        let at = |s: u64| t + Duration::from_secs(s);
        let late = |w: &mut Worker| {
            w.start_at = None;
            w.streaming = Some(display(1, 0, 0, 1920, 1080));
            w.image_deadline = Some(at(6));
            assert!(w.watch_image(at(7)).is_none());
        };
        // Sans nous, la règle d'avant : le débit baisse.
        let mut w = start();
        w.has_image.store(false, Ordering::Relaxed);
        late(&mut w);
        assert_eq!(w.fallback, 1);
        // Après notre relance : relancée, même débit.
        let mut w = start();
        let (sound, image) = playing(&mut w);
        let (_dead, _image) = (fallen(sound), alive(image));
        assert!(!w.watch_streams(at(0)) && w.watch_streams(at(2)));
        late(&mut w);
        assert_eq!((w.fallback, w.no_image), (0, 1));
        w.streaming = Some(display(1, 0, 0, 1920, 1080));
        assert!(w.pipeline_failed("Video").is_none());
        assert_eq!((w.fallback, w.encoder_step), (0, None));
        // L'image revenue, la règle d'avant reprend.
        w.has_image.store(true, Ordering::Relaxed);
        w.watch_restart(at(8));
        w.has_image.store(false, Ordering::Relaxed);
        late(&mut w);
        assert_eq!(w.fallback, 1);
    }

    /// Un ordinateur qui n'envoie pas de son : six secondes aussi.
    #[test]
    fn sans_son_la_connexion_a_le_meme_delai() {
        let t = Instant::now();
        for silent in [true, false] {
            let (mut w, _) = worker(crate::profile::Profile::Jeu, two_screens(0));
            let (sound, image) = playing(&mut w);
            let _sound = (!silent).then(|| fallen(sound));
            let _image = fallen(image);
            assert!((0..=59).all(|i| !w.watch_streams(t + Duration::from_millis(100 * i))), "sans son : {silent}");
            assert!(w.watch_streams(t + Duration::from_millis(6_100)));
        }
    }

    /// Un écran secondaire mort : sa propre relance, aucun avis sur « l'image »,
    /// et l'écran principal garde la sienne.
    #[test]
    fn un_ecran_secondaire_mort_n_est_pas_l_image() {
        i18n::set_current(Lang::Fr);
        let (mut w, seen) = worker(crate::profile::Profile::Jeu, two_screens(0));
        let t = Instant::now();
        let at = |s: u64| t + Duration::from_secs(s);
        let two = |w: &mut Worker| {
            let (sound, _) = playing(w);
            let mut images = w.lives.images(2);
            (alive(sound), images.remove(0), images.remove(0))
        };
        let (_s, main, other) = two(&mut w);
        let (_m, _o) = (alive(main), fallen(other));
        assert!(!w.watch_streams(at(0)) && w.watch_streams(at(2)), "relancé une fois");
        let (_s, main, other) = two(&mut w);
        let (_m, _o) = (alive(main), fallen(other));
        assert!((3..60).all(|i| !w.watch_streams(at(i))));
        assert!(seen.lost.lock().unwrap().is_empty());
        let (_s, main, other) = two(&mut w);
        let (_m, _o) = (fallen(main), alive(other));
        assert!(!w.watch_streams(at(60)) && w.watch_streams(at(62)), "l'écran principal a encore sa relance");
        let (_s, main, other) = two(&mut w);
        let (_m, _o) = (fallen(main), alive(other));
        assert!((70..90).all(|i| !w.watch_streams(at(i))));
        assert_eq!(*seen.lost.lock().unwrap(), ["L'image s'est arrêtée. Reconnectez-vous pour la retrouver."]);
    }

    /// Une session en cours : l'image et le son commencés, vivants.
    fn playing(w: &mut Worker) -> (Arc<StreamLife>, Arc<StreamLife>) {
        w.start_at = None;
        w.streaming = Some(display(1, 0, 0, 1920, 1080));
        w.has_image.store(true, Ordering::Relaxed);
        w.lives.forget();
        (w.lives.sound(), w.lives.images(1).remove(0))
    }

    /// Le fil du son, puis celui de l'image, tombe : une relance, puis l'avis,
    /// une fois ; l'autre moitié continue, rien ne boucle.
    #[test]
    fn un_flux_mort_se_relance_une_fois_puis_se_dit() {
        i18n::set_current(Lang::Fr);
        for (sound_falls, text) in [(true, "Le son s'est arrêté. Reconnectez-vous pour le retrouver."), (false, "L'image s'est arrêtée. Reconnectez-vous pour la retrouver.")] {
            let (mut w, seen) = worker(crate::profile::Profile::Jeu, two_screens(0));
            let t = Instant::now();
            let at = |s: f64| t + Duration::from_secs_f64(s);
            let (sound, image) = playing(&mut w);
            assert!(!w.watch_streams(at(0.0)), "tout va bien");
            let (dies, lives) = if sound_falls { (sound, image) } else { (image, sound) };
            let (first, _lives) = (fallen(dies), alive(lives));
            assert!(!w.watch_streams(at(0.1)) && w.streaming.is_some(), "pas tout de suite : un arrêt demandé se dit d'abord");
            assert!(w.watch_streams(at(1.2)));
            assert!(w.streaming.is_none() && w.start_at.is_some(), "relancé");
            assert!(seen.lost.lock().unwrap().is_empty());
            // Une image de retour avant une seconde : rien à dire. Plus tard :
            // « Reconnexion… », une fois, puis « L'image a été relancée ».
            if sound_falls {
                w.watch_restart(at(2.1));
                w.has_image.store(true, Ordering::Relaxed);
                w.watch_restart(at(2.15));
            } else {
                w.watch_restart(at(2.3));
                w.watch_restart(at(2.4));
                w.has_image.store(true, Ordering::Relaxed);
                w.watch_restart(at(2.5));
            }
            let late: &[&str] = if sound_falls { &[] } else { &["Reconnexion…"] };
            assert_eq!(std::mem::take(&mut *seen.lost.lock().unwrap()), late);
            assert!(w.lives.restarted.is_none());
            // L'ancien flux se ferme pendant la relance : il ne compte plus.
            drop(first);
            // Le nouveau tombe aussi, et encore : dit une fois, plus jamais relancé.
            let (sound, image) = playing(&mut w);
            let (dies, lives) = if sound_falls { (sound, image) } else { (image, sound) };
            let (_again, _lives) = (fallen(dies), alive(lives));
            for i in 0..100 {
                assert!(!w.watch_streams(at(3.0 + f64::from(i))), "pas d'autre relance");
            }
            assert!(w.streaming.is_some() && w.start_at.is_none(), "l'autre moitié continue");
            assert_eq!(*seen.lost.lock().unwrap(), [text]);
            // L'autre moitié garde sa propre relance.
            let (sound, image) = playing(&mut w);
            let (dies, lives) = if sound_falls { (image, sound) } else { (sound, image) };
            let (_other, _lives) = (fallen(dies), alive(lives));
            assert!(!w.watch_streams(at(200.0)));
            assert!(w.watch_streams(at(201.1)));
        }
    }

    /// Le fil de Kyber se termine sans qu'on l'ait demandé : pareil. Un arrêt
    /// demandé, une coupure du réseau, un son que l'ordinateur n'envoie pas :
    /// rien de mort.
    #[test]
    fn une_fin_demandee_n_est_pas_une_panne() {
        struct Quiet;
        impl PacketHandler for Quiet {
            fn packet(&self, _: Packet<'_>) {}
        }
        let t = Instant::now();
        let at = |s: u64| t + Duration::from_secs(s);
        let begin = |life: &Arc<StreamLife>| {
            let sink = packet_sink_watched(Arc::new(Quiet), None, life.clone());
            let p = kyclient::media_sink::MediaPacket {
                kind: kyclient::media_sink::MediaPacketKind::Codec,
                source_id: 0,
                codec: crate::media::FOURCC_OPUS,
                is_config: false,
                is_key: false,
                pts: 0,
                missing_samples: 0,
                data: std::ptr::null(),
                len: 0,
            };
            (sink.cb)(&p, sink.userdata as *mut std::ffi::c_void);
            sink
        };
        let (mut w, seen) = worker(crate::profile::Profile::Jeu, two_screens(0));
        // Jamais commencé.
        let (sound, _) = playing(&mut w);
        drop(packet_sink_watched(Arc::new(Quiet), None, sound));
        assert!(!w.watch_streams(at(0)) && !w.watch_streams(at(60)));
        // Coupure : tout finit, Kyber se reconnecte.
        let (sound, image) = playing(&mut w);
        drop((begin(&sound), begin(&image)));
        assert!(!w.watch_streams(at(100)) && !w.watch_streams(at(103)), "tout à la fois : la connexion d'abord");
        w.on_event(Event::Reconnecting { attempt: 1, max_attempts: 5 });
        assert!(!w.watch_streams(at(160)));
        // Fin d'un partage, d'un prêt, redémarrage de la Station : elle ferme
        // tout à la fois, et l'adieu vient avant que l'on y croie.
        w.lives = Lives::default();
        let (sound, image) = playing(&mut w);
        drop((begin(&sound), begin(&image)));
        assert!((0..=50).all(|i| !w.watch_streams(at(170) + Duration::from_millis(100 * i))));
        w.stop_streaming();
        assert!(!w.watch_streams(at(190)));
        // Sortie du son, voies ou qualité changées dans Admin : la Station
        // envoie une autre configuration, ou se tait un moment ; rien ne finit.
        let (sound, _) = playing(&mut w);
        let kept = [begin(&sound), begin(&sound)];
        assert!(!w.watch_streams(at(191)) && !w.watch_streams(at(199)));
        w.lives.forget();
        drop(kept);
        // Arrêt demandé.
        let (sound, _) = playing(&mut w);
        let kept = begin(&sound);
        w.stop_streaming();
        drop(kept);
        assert!(!w.watch_streams(at(200)) && !w.watch_streams(at(260)));
        assert!(seen.lost.lock().unwrap().is_empty());
        // Fini tout seul : relancé.
        let (sound, image) = playing(&mut w);
        let _image = begin(&image);
        drop(begin(&sound));
        assert!(!w.watch_streams(at(300)) && w.watch_streams(at(302)));
    }

    /// Bbox 4K, Freebox Player (12/2026) : le décodeur de l'appareil reste
    /// muet. La session passe en H.264, laisse à l'app le temps d'essayer, et
    /// finit sans jamais accuser ni redémarrer la Station.
    #[test]
    fn decodeur_de_l_appareil_muet() {
        i18n::set_current(Lang::Fr);
        let flux = |w: &mut Worker| {
            w.streaming = Some(display(1, 0, 0, 1920, 1080));
            w.has_image.store(false, Ordering::Relaxed);
        };
        let h264 = crate::decoder::Fallback { h264: true, level: None };
        let (mut w, _) = worker(crate::profile::Profile::Bureau, two_screens(0));
        assert_eq!((w.effective().codec, w.effective().yuv444), (Codec::Hevc, true));
        flux(&mut w);
        w.on_decoder_fallback(h264);
        assert_eq!((w.effective().codec, w.effective().yuv444), (Codec::H264, false));
        assert!(w.start_at.is_some() && w.streaming.is_none(), "image relancée");
        assert_eq!(w.decoder_notice.as_deref(), Some("Image en H.264\u{202f}: cet appareil n'a pas pu démarrer le HEVC."));
        assert_eq!(w.params.settings.codec, Codec::Hevc, "le réglage ne change pas");
        // La même chose redite : rien ne repart.
        w.start_at = None;
        flux(&mut w);
        w.on_decoder_fallback(h264);
        assert!(w.start_at.is_none() && w.streaming.is_some());
        // HDR : jamais en H.264.
        w.params.settings.hdr = true;
        assert!(!w.hdr_allowed());
        // Plus rien à essayer : la raison, et pas de redémarrage de la Station.
        w.prepared_ok = true;
        let f = w.decoder_failure(false);
        assert_eq!(f.text, "cet appareil n'arrive pas à afficher l'image en HEVC ni en H.264. Essayez une définition plus basse dans les réglages de l'ordinateur (Image, Définition)");
        assert!(!w.restart_wanted(&f));
        // L'appareil a déjà affiché ce format : la Station est redémarrée, une seule fois.
        assert!(w.restart_wanted(&w.decoder_failure(true)));
        w.station_restarted = true;
        assert!(w.decoder_failure(true).cause.is_none());
        w.station_restarted = false;
        // La veille du cœur aussi, après trois relances.
        w.image_expected();
        w.decoder_trouble = Some(false);
        w.no_image = 3;
        let f = w.no_image_restart().unwrap();
        assert!(f.text.starts_with("cet appareil") && !w.restart_wanted(&f));
        // Le décodeur s'est plaint d'un flux d'avant, mais sur celui-ci rien n'arrive :
        // la Station est en faute, et redémarrée.
        w.image_expected();
        flux(&mut w);
        w.no_image = 3;
        let f = w.no_image_restart().unwrap();
        assert!(f.text.starts_with("l'ordinateur n'envoie pas d'image") && w.restart_wanted(&f), "{f:?}");
        // Sans rien dit par l'app : comme avant, l'ordinateur et la Station.
        let (mut w, _) = worker(crate::profile::Profile::Jeu, two_screens(0));
        w.prepared_ok = true;
        flux(&mut w);
        w.no_image = 3;
        let f = w.no_image_restart().unwrap();
        assert!(f.text.starts_with("l'ordinateur n'envoie pas d'image") && w.restart_wanted(&f));
        // Retenu d'une session d'avant : dès le premier flux, sans avis.
        let (mut w, _) = worker(crate::profile::Profile::Jeu, two_screens(0));
        w.on_decoder_fallback(h264);
        assert_eq!(w.effective().codec, Codec::H264);
        assert!(w.decoder_notice.is_none() && w.start_at.is_none() && w.decoder_trouble.is_none());
        // PyroWave se décode à part : pas concerné.
        w.params.settings.codec = Codec::PyroWave;
        w.params.settings.profile = None;
        w.params.capabilities = Some(Capabilities { hevc: true, pyrowave: true, ..Capabilities::default() });
        w.station_pyrowave = true;
        if crate::profile::PYROWAVE_KYBER {
            assert_eq!(w.effective().codec, Codec::PyroWave);
        }
    }

    /// Deux écrans côte à côte, « Cet écran » = `current`, Station à quatre écrans.
    fn two_screens(current: usize) -> Screens {
        Screens { list: vec![device_screen(0.0, true), device_screen(1920.0, false)], current, max_screens: 4, ..Screens::default() }
    }

    fn worker(profile: crate::profile::Profile, screens: Screens) -> (Worker, Arc<Recorder>) {
        let caps = crate::profile::Capabilities { hevc: true, hevc444: true, av1: false, hdr: false, pyrowave: false };
        let params = SessionParams {
            console_host: "192.0.2.1".into(),
            console_port: 9443,
            user: "u".into(),
            password: "p".into(),
            console_fingerprint: None,
            device: DeviceInfo { id: "mac".into(), name: "Mac".into(), kind: "mac".into(), os: "macOS".into(), app: "test".into() },
            mode: Mode { width: 1920, height: 1080, refresh: 60 },
            audio_channels: 0,
            virtual_display: true,
            settings: StreamSettings::for_profile(profile, caps),
            auto_reconnect: true,
            gamepad_xbox360: true,
            pad_view: None,
            clipboard: false,
            recovery: Recovery::default(),
            role: SessionRole::Host,
            route: Route::Direct,
            screen_hdr: false,
            screen_luminance: None,
            capabilities: None,
            account: None,
            title: None,
            direct: false,
        };
        let recorder = Arc::new(Recorder::default());
        let (tx, rx) = mpsc::channel();
        let w = Worker::new(params, Some(screens), recorder.clone(), tx, rx, Arc::new(LatencyTracker::new()), Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)), FocusState::new());
        (w, recorder)
    }

    /// COEUR-29 : lâcher la session sans `stop()` l'arrête quand même.
    /// WINAPP-11 : le décodeur PyroWave de l'app ne s'ouvre pas : le format
    /// de repli de l'appareil pour le reste de la session, une fois.
    #[test]
    fn pyrowave_qui_ne_s_ouvre_pas() {
        let (mut w, rec) = worker(crate::profile::Profile::Max, two_screens(0));
        w.params.capabilities = Some(Capabilities { hevc: true, hevc444: true, av1: true, hdr: false, pyrowave: true });
        w.params.settings.codec = Codec::PyroWave;
        w.params.settings.profile = None;
        w.station_pyrowave = true;
        if !crate::profile::PYROWAVE_KYBER {
            assert!(!w.on_pyrowave_failed(), "sans PyroWave chez Kyber, jamais effectif");
            return;
        }
        assert_eq!(w.effective().codec, Codec::PyroWave);
        assert!(w.on_pyrowave_failed());
        assert_eq!(w.effective().codec, Codec::Hevc);
        assert!(!w.on_pyrowave_failed(), "une fois");
        // L'avis de link-ui, une fois, avec le format de repli.
        assert_eq!(rec.fallbacks.lock().unwrap().len(), 1);
        assert_eq!(rec.fallbacks.lock().unwrap()[0].0, Codec::Hevc);
        assert_eq!(crate::pyrowave::fallback_text(Codec::Hevc, Lang::Fr), "Image en HEVC : PyroWave n'a pas pu démarrer sur cet appareil.");
        assert_eq!(crate::pyrowave::fallback_text(Codec::Av1, Lang::En), "Picture in AV1: PyroWave couldn't start on this device.");
        // Le choix de l'app reste PyroWave : il revient à la session suivante.
        assert_eq!(w.params.settings.codec, Codec::PyroWave);
        // Hors PyroWave : rien.
        let (mut w, _) = worker(crate::profile::Profile::Jeu, two_screens(0));
        assert!(!w.on_pyrowave_failed());
    }

    /// TRANS-40 : le débit en arrière-plan de chaque appareil, et l'image
    /// figée n'est pas une panne ; au retour, plus de plafond.
    #[test]
    fn arriere_plan_un_seul_debit() {
        assert_eq!(background_cap(true, Device::Computer), Some(20_000_000));
        assert_eq!(background_cap(true, Device::AppleMobile), Some(8_000_000));
        assert_eq!(background_cap(true, Device::Android), Some(2_000_000));
        assert_eq!(background_cap(false, Device::Computer), None);
        // Le texte des Statistiques (docs/link-ui.md).
        let target = TargetBitrate { bitrate: background_bitrate(Device::Computer), profile: 60_000_000, reason: crate::adaptive::TargetReason::AppCapped };
        assert_eq!(target.text(Lang::Fr), "20 Mbit/s · fenêtre cachée");
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let (w, rec) = worker(crate::profile::Profile::Jeu, two_screens(0));
        let mut params = w.params.clone();
        drop(w);
        params.console_host = "127.0.0.1".into();
        params.console_port = silent.local_addr().unwrap().port();
        let session = Session::start(params, rec);
        // « Vous êtes toujours là ? » se confirme de nouveau dès que la session
        // se cache, revient, ou passe derrière une autre.
        let confirmed_again = |change: &dyn Fn()| {
            session.presence.notify(5);
            session.idle_warned(5);
            assert_eq!(session.presence.confirmed(), Some(5));
            change();
            assert_eq!(session.presence.confirmed(), None);
        };
        confirmed_again(&|| session.set_background(true, Device::AppleMobile));
        assert!(session.hidden.load(Ordering::Relaxed));
        confirmed_again(&|| session.set_background(false, Device::AppleMobile));
        assert!(!session.hidden.load(Ordering::Relaxed));
        confirmed_again(&|| session.set_active(false));
        confirmed_again(&|| session.set_active(true));
        session.stop();
    }

    /// Sans HDR ni PyroWave, l'annonce de la Station est lue quand même, pour
    /// les manettes, et la connexion ne l'attend pas.
    #[test]
    fn la_station_dit_ses_manettes_sans_hdr() {
        let body = r#"{"os": "Ubuntu 24.04.5 LTS", "gamepads": {"available": true, "dualsense": true}}"#;
        let (port, seen, fp) = crate::console::tests::fake_admin_pinned(vec![(200, "", body)]);
        let (mut w, _) = worker(crate::profile::Profile::Bureau, two_screens(0));
        assert!(!w.params.screen_hdr && w.screens.as_ref().is_none_or(|s| s.list.iter().all(|d| !d.hdr)));
        assert_eq!(w.pads.choice().dualsense, None);
        assert!(w.read_station_hdr(&Arc::new(Console::guest("127.0.0.1", port, Some(fp)))).is_ok());
        assert!(w.station_hdr.is_none(), "le HDR n'est pas demandé");
        let started = Instant::now();
        while w.pads.choice().dualsense.is_none() && started.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(w.pads.choice().dualsense, Some(true));
        assert_eq!(seen.lock().unwrap().len(), 1);
    }

    #[test]
    fn session_lachee_s_arrete() {
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = silent.local_addr().unwrap().port();
        let held = Arc::new(Mutex::new(Vec::new()));
        let h = held.clone();
        std::thread::spawn(move || {
            for c in silent.incoming().flatten() {
                h.lock().unwrap().push(c);
            }
        });
        let (w, rec) = worker(crate::profile::Profile::Bureau, two_screens(0));
        let mut params = w.params.clone();
        drop(w);
        params.console_host = "127.0.0.1".into();
        params.console_port = port;
        let session = Session::start(params, rec.clone());
        std::thread::sleep(Duration::from_millis(200));
        drop(session);
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(5) {
            if rec.events.lock().unwrap().iter().any(|e| e.starts_with("terminée")) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("pas de fin : {:?}", rec.events.lock().unwrap());
    }

    /// COEUR-14 : HDR, écrans et mode changés pendant l'attente de la
    /// Station repartent avec la tentative suivante.
    #[test]
    fn reglages_gardes_pendant_l_attente_de_la_station() {
        let (mut w, _) = worker(crate::profile::Profile::Bureau, two_screens(0));
        let hdr = !w.params.settings.hdr;
        let _ = w.tx.send(Msg::SetHdr(hdr));
        let _ = w.tx.send(Msg::ScreenHdr(1, true, None));
        assert!(!w.stop_requested(Duration::from_millis(20)));
        assert_eq!(w.params.settings.hdr, hdr);
        assert!(w.screens.as_ref().unwrap().list[1].hdr);
        let mut fewer = two_screens(0);
        fewer.list.truncate(1);
        let _ = w.tx.send(Msg::SetScreens(fewer));
        assert!(!w.stop_requested(Duration::from_millis(20)));
        w.renew();
        assert_eq!(w.screens.as_ref().unwrap().list.len(), 1, "la tentative suivante part avec les écrans à jour");
        assert_eq!(w.params.settings.hdr, hdr);
    }

    /// COEUR-12 : une panique du fil de session arrête les fils de fond.
    #[test]
    fn panique_du_fil_arrete_les_fils_de_fond() {
        let (w, _) = worker(crate::profile::Profile::Bureau, two_screens(0));
        let alive = w.alive.clone();
        assert!(alive.load(Ordering::Relaxed));
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let _w = w;
            panic!("essai");
        }));
        assert!(r.is_err());
        assert!(!alive.load(Ordering::Relaxed));
    }

    /// Clavier automatique : un clic, puis le champ dit par l'ordinateur ; le
    /// lien est le même après le redémarrage de la Station.
    #[test]
    fn le_champ_vise_ouvre_le_clavier_de_l_appareil() {
        use crate::rules::keyboard::{Keys, Order};
        use kyclient::{TextField, TextFieldKind};
        let (mut w, recorder) = worker(crate::profile::Profile::Bureau, two_screens(0));
        let says = |w: &mut Worker, kind, locked| assert!(w.on_event(Event::TextField(TextField { kind, locked, clicks: true, clicked: kind.is_field() })).is_none());
        // Réglage coupé, ou app qui n'en a pas l'usage : rien.
        w.keyboard.aimed();
        says(&mut w, TextFieldKind::Text, false);
        assert!(recorder.keyboard.lock().unwrap().is_empty());
        w.keyboard.set_enabled(true);
        w.keyboard.aimed();
        says(&mut w, TextFieldKind::Search, false);
        assert!(w.keyboard.tap_goes_through());
        let link = w.keyboard.clone();
        w.renew();
        assert!(Arc::ptr_eq(&link, &w.keyboard));
        says(&mut w, TextFieldKind::Elsewhere, false);
        assert_eq!(*recorder.keyboard.lock().unwrap(), [Order::Open(Keys::Search), Order::Close]);
    }

    /// COEUR-04 : après le redémarrage de la Station, la nouvelle tentative
    /// garde le micro et la caméra que tient `Session` (et l'app), avec le
    /// choix de l'utilisateur.
    #[test]
    fn micro_et_camera_gardes_apres_le_redemarrage() {
        let (mut w, _) = worker(crate::profile::Profile::Bureau, two_screens(0));
        let (mic, cam) = (w.microphone.clone(), w.camera.clone());
        mic.set_enabled(true);
        w.renew();
        assert!(Arc::ptr_eq(&mic, &w.microphone));
        assert!(Arc::ptr_eq(&cam, &w.camera));
        assert!(w.microphone.enabled());
        assert!(w.station_restarted);
    }

    /// Session d'hôte en Bureau sur deux écrans, le principal HDR, l'autre
    /// SDR ; décodeur HDR, Station qui le propose, choix allumé.
    fn hdr_worker() -> (Worker, Arc<Recorder>) {
        let mut screens = two_screens(0);
        screens.list[0].hdr = true;
        let (mut w, rec) = worker(crate::profile::Profile::Bureau, screens);
        w.params.settings.hdr = true;
        w.params.capabilities = Some(crate::profile::Capabilities { hevc: true, hevc444: true, av1: false, hdr: true, pyrowave: false });
        w.station_hdr = Some(crate::console::HdrInfo { available: true, reason: None });
        (w, rec)
    }

    fn prepared_hdr(hdr: Vec<bool>) -> Prepared {
        let s = |x: i32, primary: bool| Some(ScreenMode { width: 1920, height: 1080, refresh: 60, x, y: 0, primary, hdr: false, luminance: None });
        Prepared { hdr, ..prepared(Some(vec![s(0, true), s(1920, false)])) }
    }

    #[test]
    fn hdr_demande_par_ecran_puis_obtenu() {
        let (mut w, rec) = hdr_worker();
        assert_eq!(w.plan.len(), 2, "Bureau : les deux écrans");
        let req = w.prepare_request(w.requested, None);
        assert!(req.hdr, "l'écran principal est HDR");
        let screens = req.screens.expect("écrans");
        assert_eq!((screens[0].hdr, screens[1].hdr), (true, false), "chaque écran suit l'écran de l'appareil");
        // Avant la réponse : format du profil (4:4:4 en Bureau).
        assert!(w.effective().yuv444);
        w.apply_prepared(prepared_hdr(vec![true, false]));
        assert!(w.obtained(0) && !w.obtained(1));
        let s = w.effective();
        assert_eq!((s.codec, s.yuv444), (Codec::Hevc, false), "HDR : HEVC en 4:2:0");
        assert!(w.stream_hdr_for(0, &s) && !w.stream_hdr_for(1, &s));
        assert!(rec.notices.lock().unwrap().is_empty());
        // Le profil reste Bureau : le HDR ne le fait pas passer en Personnalisé.
        assert_eq!(crate::screens::screens_profile(&w.params.settings, Some(crate::profile::Capabilities { hevc: true, hevc444: true, av1: false, hdr: true, pyrowave: false })), Some(crate::profile::Profile::Bureau));
    }

    #[test]
    fn hdr_refuse_par_windows_une_fois() {
        let (mut w, rec) = hdr_worker();
        w.apply_prepared(prepared_hdr(vec![false, false]));
        assert!(!w.obtained(0));
        let s = w.effective();
        assert!(s.yuv444, "aucun écran en HDR : le 4:4:4 du profil reste");
        assert!(!w.stream_hdr_for(0, &s));
        assert_eq!(*rec.notices.lock().unwrap(), vec![Notice::HdrRefused]);
        // Station d'avant le HDR (pas de champ) : SDR, avis une fois par session.
        w.apply_prepared(prepared_hdr(Vec::new()));
        assert_eq!(rec.notices.lock().unwrap().len(), 1);
        // Sans écran virtuel, la Station répond le HDR de l'écran du PC : pas d'avis.
        let (mut w, rec) = hdr_worker();
        w.apply_prepared(Prepared { virtual_display: false, ..prepared_hdr(vec![false]) });
        assert!(rec.notices.lock().unwrap().is_empty());
        assert!(w.plan.is_empty(), "sans écran virtuel, un seul écran");
    }

    #[test]
    fn hdr_seulement_s_il_est_possible() {
        type Change = fn(&mut Worker);
        let cases: [(&str, Change); 5] = [
            ("choix éteint", |w| w.params.settings.hdr = false),
            ("Station sans HDR", |w| w.station_hdr = None),
            ("Station réglée sur Jamais", |w| w.station_hdr = Some(crate::console::HdrInfo { available: false, reason: Some("off".into()) })),
            ("décodeur sans 10 bits", |w| w.params.capabilities = Some(crate::profile::Capabilities { hevc: true, ..Default::default() })),
            ("H.264 choisi à la main", |w| {
                w.params.settings.profile = None;
                w.params.settings.codec = Codec::H264;
            }),
        ];
        for (why, change) in cases {
            let (mut w, _) = hdr_worker();
            change(&mut w);
            let req = w.prepare_request(w.requested, None);
            assert!(!req.hdr && req.screens.iter().flatten().all(|m| !m.hdr), "{why}");
        }
        // Écran de l'appareil SDR : rien.
        let (mut w, _) = hdr_worker();
        w.screens.as_mut().unwrap().list[0].hdr = false;
        assert!(!w.prepare_request(w.requested, None).hdr);
    }

    fn ask(wanted: [bool; 2], luminance: [Option<HdrLuminance>; 2]) -> HdrAsk {
        HdrAsk { order: vec![0, 1], wanted: wanted.to_vec(), luminance: luminance.to_vec() }
    }

    #[test]
    fn hdr_change_en_session() {
        let (mut w, rec) = hdr_worker();
        w.apply_prepared(prepared_hdr(vec![true, false]));
        let d = Some(HdrLuminance::default());
        assert_eq!(w.sent_luminance(0), d, "valeurs données avec le HDR obtenu");
        // Le second écran devient HDR : la demande porte ses valeurs, la Station répond.
        w.screens.as_mut().unwrap().list[1].hdr = true;
        assert_eq!(w.hdr_ask(), ask([true, true], [d, d]));
        w.hdr_asked = 3;
        w.hdr_applied(3, ask([true, true], [d, d]), Ok(vec![true, true]));
        assert!(w.obtained(1));
        // Réponse d'une demande dépassée : ignorée.
        w.hdr_applied(2, ask([false, false], [None, None]), Ok(vec![false, false]));
        assert!(w.obtained(0) && w.obtained(1));
        // Choix éteint, Station injoignable : les écrans passent quand même en SDR.
        w.params.settings.hdr = false;
        assert_eq!(w.hdr_ask(), ask([false, false], [None, None]), "SDR : valeurs à null");
        w.hdr_applied(3, ask([false, false], [None, None]), Err("409".into()));
        assert!(!w.obtained(0) && !w.obtained(1));
        assert_eq!(w.sent_luminance(0), None);
        assert!(w.effective().yuv444, "le 4:4:4 du profil revient");
        // Rallumé, refusé par Windows : l'avis.
        w.params.settings.hdr = true;
        w.hdr_applied(3, ask([true, true], [d, d]), Ok(vec![false, true]));
        assert_eq!((w.obtained(0), w.obtained(1)), (false, true));
        assert_eq!(*rec.notices.lock().unwrap(), vec![Notice::HdrRefused]);
    }

    #[test]
    fn valeurs_hdr_de_chaque_ecran() {
        let (mut w, _) = hdr_worker();
        let xdr = HdrLuminance { max: 1600.0, full_frame: 1000.0, min: 0.05, sdr_white: 203.0 };
        w.screens.as_mut().unwrap().list[0].luminance = Some(HdrLuminance { sdr_white: 900.0, ..xdr });
        let req = w.prepare_request(w.requested, None);
        let bounded = HdrLuminance { sdr_white: 480.0, ..xdr };
        assert_eq!(req.luminance, Some(bounded), "valeurs bornées, celles du principal");
        let screens = req.screens.expect("écrans");
        assert_eq!((screens[0].luminance, screens[1].luminance), (Some(bounded), None), "pas de valeurs pour un écran en SDR");
        let v = serde_json::to_value(&screens[0]).unwrap();
        assert_eq!(v["luminance"], serde_json::json!({ "max": 1600.0, "full_frame": 1000.0, "min": 0.05, "sdr_white": 480.0 }));
        // Écran HDR sans valeurs : celles par défaut.
        w.screens.as_mut().unwrap().list[0].luminance = None;
        assert_eq!(w.prepare_request(w.requested, None).luminance, Some(HdrLuminance::default()));
        // Après prepare, des valeurs changées seules font une nouvelle demande.
        w.apply_prepared(prepared_hdr(vec![true, false]));
        let current = HdrAsk { order: vec![0, 1], wanted: vec![w.obtained(0), w.obtained(1)], luminance: vec![w.sent_luminance(0), w.sent_luminance(1)] };
        assert_eq!(w.hdr_ask(), current, "rien de neuf");
        w.screens.as_mut().unwrap().list[0].luminance = Some(xdr);
        assert_ne!(w.hdr_ask(), current);
        assert_eq!(w.hdr_ask().luminance[0], Some(xdr));
        // Session à un écran sans `screens` : `screen_luminance`.
        let (mut one, _) = hdr_worker();
        one.screens = None;
        one.plan.clear();
        one.params.screen_hdr = true;
        one.params.screen_luminance = Some(xdr);
        assert_eq!(one.prepare_request(one.requested, None).luminance, Some(xdr));
    }

    #[test]
    fn hdr_de_l_invite_suit_son_ecran() {
        let caps = crate::profile::Capabilities { hevc: true, hevc444: false, av1: false, hdr: true, pyrowave: false };
        let (mut w, _) = guest_with(joined(ShareRole::Spectator, Some("hevc"), Some("sha256:kk")), caps);
        let hevc = StreamSettings { codec: Codec::Hevc, yuv444: false, ..w.params.settings.clone() };
        assert!(!w.stream_hdr_for(0, &hevc), "écran SDR : image à part en SDR");
        w.params.screen_hdr = true;
        assert!(w.stream_hdr_for(0, &hevc));
        assert!(!w.stream_hdr_for(0, &StreamSettings { codec: Codec::H264, ..hevc.clone() }), "jamais en H.264");
        // Aucune demande à la Station, pas de choix pour un invité.
        w.params.settings.hdr = true;
        assert!(!w.hdr_allowed() && !w.hdr_format_on());
        let (mut w, _) = guest_with(joined(ShareRole::Spectator, Some("hevc"), Some("sha256:kk")), crate::profile::Capabilities { hdr: false, ..caps });
        w.params.screen_hdr = true;
        assert!(!w.stream_hdr_for(0, &hevc), "décodeur sans HDR");
    }

    #[test]
    fn hdr_de_l_ami_comme_un_hote() {
        let (mut w, _) = borrower();
        // Avec les écrans de l'appareil, c'est le sien qui compte (sinon `screen_hdr`).
        w.params.screen_hdr = true;
        assert!(!w.device_hdr(0));
        w.screens.as_mut().unwrap().list[0].hdr = true;
        w.params.settings.hdr = true;
        w.params.capabilities = Some(crate::profile::Capabilities { hevc: true, hevc444: false, av1: false, hdr: true, pyrowave: false });
        let s = w.effective();
        assert_eq!((s.codec, s.yuv444), (Codec::Hevc, false));
        // L'image suit le HDR que la Station a mis sur l'écran du prêt.
        w.apply_borrowed_hdr(true);
        assert!(w.stream_hdr_for(0, &s), "écran du prêt en HDR : image HDR dès le premier flux");
        w.apply_borrowed_hdr(false);
        assert!(!w.stream_hdr_for(0, &s), "la Station a gardé l'écran en SDR : jamais lu en HDR");
        w.params.settings.hdr = false;
        w.apply_borrowed_hdr(true);
        assert!(!w.stream_hdr_for(0, &w.effective()), "HDR coupé dans l'app");
    }

    #[test]
    fn hdr_en_json() {
        let json = r#"{"console_host":"192.0.2.1","console_port":9443,"device":{"id":"m","name":"M","kind":"mac","os":"macOS","app":"t"},
            "mode":{"width":3840,"height":2160,"refresh":120},"settings":{"profile":"jeu","codec":"hevc","mbps":60,"hdr":true},
            "screen_hdr":true,"screen_luminance":{"max":1600,"full_frame":1000,"min":0.05,"sdr_white":203},"capabilities":{"hevc":true,"av1":true,"hdr":true}}"#;
        let (p, _) = SessionParams::from_json(json).unwrap();
        assert!(p.settings.hdr && p.screen_hdr);
        assert_eq!(p.screen_luminance.map(|l| (l.max, l.min)), Some((1600.0, 0.05)));
        assert_eq!(p.capabilities.map(|c| (c.hdr, c.hevc444)), Some((true, false)));
        let old = json.replace(r#","hdr":true}"#, "}").replace(r#""screen_hdr":true,"#, "");
        let (p, _) = SessionParams::from_json(&old).unwrap();
        assert!(!p.settings.hdr && !p.screen_hdr, "absents : SDR");
        let screens: Screens = serde_json::from_str(r#"{"list":[{"x":0,"y":0,"width":1512,"height":982,"pixel_width":3024,"pixel_height":1964,"refresh":120,"hdr":true}]}"#).unwrap();
        assert!(screens.list[0].hdr);
        assert_eq!(screens.list[0].luminance, None, "absentes : par défaut");
    }

    #[test]
    fn raison_d_un_echec_des_la_fin_en_cours() {
        let (mut w, rec) = worker(crate::profile::Profile::Jeu, two_screens(0));
        w.finish(Some("Admin ne répond pas".into()));
        assert_eq!(
            *rec.events.lock().unwrap(),
            ["raison Some(\"Admin ne répond pas\")", "fin en cours", "terminée Some(\"Admin ne répond pas\")"],
            "la raison arrive juste avant « fin en cours », la même qu'à la fin"
        );
        let (mut w, rec) = worker(crate::profile::Profile::Jeu, two_screens(0));
        w.finish(None);
        assert_eq!(*rec.events.lock().unwrap(), ["raison None", "fin en cours", "terminée None"], "fin voulue : pas de raison");
    }

    // Plusieurs ordinateurs : l'état de la session suit les chaînes d'entrées
    // et les moteurs de son d'un démarrage de l'image à l'autre.

    struct Quiet;
    impl crate::input::InputPlatform for Quiet {}

    /// Une chaîne d'entrées comme la crée la plateforme dans `input_pipeline`.
    fn input_chain() -> (Arc<InputPipeline>, Arc<crate::input::packet_queue::tests::Host>) {
        use crate::input::{ManualClock, Options, PointerLayer};
        let clock = Arc::new(ManualClock::new());
        let host = Arc::new(crate::input::packet_queue::tests::Host::default());
        let input = InputPipeline::new_with_sink(
            Options { display_id: 1, host_size: (1920, 1080), clipboard: None, gamepads_from_app: true },
            Arc::new(PointerLayer::new(clock.clone(), true)),
            Arc::new(Quiet),
            clock,
            host.clone(),
        );
        (input, host)
    }

    #[test]
    fn active_et_son_coupe_d_une_image_a_l_autre() {
        let focus = FocusState::new();
        assert!(focus.is_active() && !focus.is_muted(), "seule, une session est active et s'entend");
        // La chaîne créée pendant `input_pipeline` est retrouvée par le cœur.
        let (kynput, created) = crate::input::pipeline::created_during(|| {
            let (input, host) = input_chain();
            (input.kynput(), input, host)
        });
        let (_kynput, first, host) = kynput;
        assert!(Arc::ptr_eq(created.as_ref().unwrap(), &first), "la chaîne de la plateforme");
        focus.attach_input(&first);
        assert!(first.is_active());
        focus.set_active(false);
        assert!(!first.is_active(), "appliqué à la chaîne en cours");
        first.key(0x1E, true);
        assert!(host.received().is_empty(), "rien ne part en arrière-plan");
        // Image relancée : la chaîne neuve prend l'état de la session.
        let (second, _) = input_chain();
        assert!(second.is_active(), "une chaîne neuve est active");
        focus.attach_input(&second);
        assert!(!second.is_active(), "et prend l'état de la session");
        focus.set_active(true);
        assert!(second.is_active() && !first.is_active(), "seule la chaîne en cours suit");
        // Le son : chaque moteur prend l'état, même arrivé après.
        let clock = Arc::new(crate::audio::ManualClock::new());
        let engine = Arc::new(AudioEngine::new(clock.clone()));
        focus.attach_audio(&engine);
        focus.set_muted(true);
        assert!(engine.is_muted());
        let later = Arc::new(AudioEngine::new(clock));
        focus.attach_audio(&later);
        assert!(later.is_muted(), "un moteur neuf prend l'état de la session");
        focus.set_muted(false);
        assert!(!engine.is_muted() && !later.is_muted());
        // Hors d'`input_pipeline`, rien n'est retrouvé.
        let (_, none) = crate::input::pipeline::created_during(|| ());
        assert!(none.is_none());
    }

    fn prepared_as(virtual_display: bool, screens: Option<Vec<Option<ScreenMode>>>) -> Prepared {
        Prepared { virtual_display, ..prepared(screens) }
    }

    #[test]
    fn station_sans_ecran_virtuel_un_seul_ecran() {
        // Bureau, deux écrans, accueil sur l'écran secondaire : le plan prend les deux.
        let (mut w, _) = worker(crate::profile::Profile::Bureau, two_screens(1));
        assert_eq!(w.plan.len(), 2);
        let applied: Vec<Option<ScreenMode>> = w.plan.iter().map(|p| Some(p.request())).collect();
        // La Station prépare sans écran virtuel (pilote absent) : un écran, « Cet écran ».
        w.apply_prepared(prepared_as(false, Some(applied.clone())));
        assert!(w.plan.is_empty() && w.targets.is_empty() && w.station_single);
        assert_eq!(w.primary_screen(), 1, "l'image va dans la fenêtre de l'accueil, sur son écran");
        // Le profil ou les écrans changent ensuite : toujours un seul écran.
        assert!(w.wanted_plan(&two_screens(1)).is_empty());
        // Même chose avec une Station qui répond sans `screens`.
        let (mut w, _) = worker(crate::profile::Profile::Bureau, two_screens(1));
        w.apply_prepared(prepared_as(true, None));
        assert!(w.plan.is_empty() && w.station_single && w.primary_screen() == 1);
        // Une Station multi-écrans qui les crée : le plan reste.
        let (mut w, _) = worker(crate::profile::Profile::Bureau, two_screens(1));
        w.apply_prepared(prepared_as(true, Some(applied)));
        assert!(!w.station_single && w.plan.len() == 2 && w.targets.len() == 2);
    }

    #[test]
    fn ecran_virtuel_indisponible_dans_le_plan() {
        // L'info de la Station dit l'écran virtuel inutilisable : le plan n'en prend qu'un dès le départ.
        let screens = Screens { virtual_display_available: false, ..two_screens(0) };
        let (w, _) = worker(crate::profile::Profile::Bureau, screens);
        assert!(w.plan.is_empty());
    }

    #[test]
    fn session_a_un_ecran_suit_la_fenetre() {
        // Profil Jeu : un seul écran, celui de la fenêtre (écran 0).
        let (mut w, recorder) = worker(crate::profile::Profile::Jeu, two_screens(0));
        assert!(w.plan.is_empty());
        w.streams = vec![StreamScreen { screen: 0, display: display(1, 0, 0, 1920, 1080), refresh: 60, primary: true }];
        // La fenêtre passe sur l'écran 1 : l'image continue, l'écran du flux suit.
        w.change_screens(two_screens(1));
        assert_eq!(w.streams[0].screen, 1);
        assert_eq!(*recorder.screens.lock().unwrap(), [(vec![1], vec![])], "réannoncé sur le nouvel écran, rien d'autre");
        // Rien ne change : rien n'est réannoncé.
        w.change_screens(two_screens(1));
        assert_eq!(recorder.screens.lock().unwrap().len(), 1);
    }

    #[test]
    fn session_refaite_attend_la_preparation_en_cours() {
        let (mut w, _) = worker(crate::profile::Profile::Bureau, two_screens(0));
        w.adapting = true;
        w.replan(false);
        assert_eq!(w.pending_replan, Some(false), "attend la fin de la préparation en cours");
        w.replan(true);
        assert_eq!(w.pending_replan, Some(true), "une reconnexion demandée n'est pas oubliée");
    }


    // KyberNow Share : une session d'invité, sans réseau (une Station sur un
    // port fermé de cette machine : tout appel échouerait tout de suite).

    /// Un port où rien n'écoute.
    fn closed_port() -> u16 {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    }

    fn joined(role: ShareRole, codec: Option<&str>, fingerprint: Option<&str>) -> ShareJoined {
        serde_json::from_value(serde_json::json!({
            "guest": "g1", "secret": "s3cr3t", "role": role.as_str(), "host": "Léa", "computer": "PC-ATELIER",
            "kyber": { "port": 12345, "fingerprint": fingerprint, "token": "jwt", "expires": 120 },
            "display": { "id": 7, "width": 1920, "height": 1080, "refresh": 60 },
            "codec": codec, "yuv444": false, "beat": 5
        }))
        .unwrap()
    }

    fn guest_with(joined: ShareJoined, caps: crate::profile::Capabilities) -> (Worker, Arc<Recorder>) {
        let found = Found { target: share::ShareTarget { host: "127.0.0.1".into(), port: closed_port(), fingerprint: Some("sha256:ad".into()) }, joined };
        let device = DeviceInfo { id: "ipad".into(), name: "iPad".into(), kind: "ios".into(), os: "iPadOS".into(), app: "test".into() };
        let settings = StreamSettings::for_profile(crate::profile::Profile::Bureau, caps);
        let mut params = SessionParams::guest(&found, device, settings, caps, 2);
        params.recovery = Recovery { watch_image: true, fallback_bitrate: Some(20_000_000), restart_station: true };
        // Même demandé par l'app : jamais pour un invité.
        params.clipboard = true;
        let recorder = Arc::new(Recorder::default());
        let (tx, rx) = mpsc::channel();
        // Une app multi-écrans : un invité n'a pourtant qu'un écran.
        let w = Worker::new(params, Some(two_screens(0)), recorder.clone(), tx, rx, Arc::new(LatencyTracker::new()), Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)), FocusState::new());
        (w, recorder)
    }

    // « Comme la fenêtre » : ce que la session décide, sans Admin ni image.

    const FOLLOW: FollowAsk = FollowAsk { max_width: 3024, max_height: 1964, scale: 1 };

    /// Une session à un écran, l'image à l'écran, sur une Station qui change
    /// en direct (`live`) ou non ; Admin ne répond pas.
    fn follower(live: bool) -> (Worker, Arc<Recorder>) {
        let mut screens = two_screens(0);
        screens.custom_resolution = true;
        let (mut w, rec) = worker(crate::profile::Profile::Bureau, screens);
        assert!(w.plan.is_empty(), "un seul écran suit la fenêtre");
        *w.follow_ask.lock().unwrap() = Some(FOLLOW);
        w.console = Some(Arc::new(Console::guest("127.0.0.1", closed_port(), None)));
        w.apply_prepared(Prepared { applied: Some(w.single_mode), resize: if live { ResizeAbility::Live } else { ResizeAbility::OnRequest }, ..prepared(None) });
        w.streaming = Some(display(1, 0, 0, 1920, 1080));
        w.has_image.store(true, Ordering::Relaxed);
        (w, rec)
    }

    fn window(w: &mut Worker, width: u32, height: u32) {
        w.follow_window(Instant::now());
        let size = Size { width, height };
        w.follow.as_mut().expect("l'écran suit").window(size, Instant::now() - Duration::from_secs(10));
    }

    const WINDOW: Size = Size { width: 1400, height: 900 };

    #[test]
    fn l_ecran_suit_la_fenetre_en_direct() {
        let (mut w, rec) = follower(true);
        assert_eq!(w.prepare_request(w.requested, None).follow, Some(FOLLOW), "la place est réservée au début");
        window(&mut w, 1400, 900);
        w.follow_window(Instant::now());
        assert!(w.follow_checking && w.streaming.is_some(), "l'image continue pendant la question du jeu");
        w.follow_checked(WINDOW, false, false);
        assert!(w.adapting && w.following && w.streaming.is_none());
        w.resized(Mode { width: 1400, height: 900, refresh: 60 }, Ok(Resized { state: ResizeState::Changed, applied: Some(Mode { width: 1400, height: 896, refresh: 60 }), error: None }));
        assert!(!w.adapting && !w.following);
        assert_eq!(w.prepared_size(), Some((1400, 896)), "la taille obtenue");
        assert_eq!((w.single_mode.width, w.single_mode.height), (1400, 900), "une reprise redemande celle de la fenêtre");
        assert_eq!(w.size_awaited.map(|a| a.0), Some((1400, 896)));
        assert!(w.wait_until.is_some());
        assert!(rec.follow.lock().unwrap().is_empty() && rec.notices.lock().unwrap().is_empty(), "rien à dire quand tout va bien");
        // Kyber annonce encore l'ancienne taille : l'image attend la nouvelle.
        w.displays = vec![display(1, 0, 0, 1920, 1080)];
        w.choose_display(false);
        assert!(w.size_awaited.is_some() && w.streaming.is_none());
        assert!(w.wait_until.is_some_and(|u| u <= Instant::now() + SIZE_WAIT), "attente bornée");
        // Elle ne vient pas : l'image revient quand même.
        w.size_awaited = Some(((1400, 896), Instant::now()));
        w.choose_display(false);
        assert!(w.size_awaited.is_none() && w.wait_until.is_none(), "sur l'écran que Kyber annonce");
    }

    /// « 1080p » choisi pendant que l'écran change encore de taille.
    /// Station Mac 0.90, écrans restés allumés : l'image part sans attendre.
    #[test]
    fn une_app_cachee_ne_dit_pas_qu_il_manque_une_image() {
        assert_eq!(picture_report(true, false), Some(true));
        assert_eq!(picture_report(true, true), Some(true), "une image vue le reste");
        assert_eq!(picture_report(false, false), Some(false));
        assert_eq!(picture_report(false, true), None);
    }

    #[test]
    fn l_image_n_attend_pas_les_ecrans_du_mac() {
        let mac = |displays_on| {
            let (mut w, _) = follower(true);
            w.streaming = None;
            w.prepared.as_mut().unwrap().displays_on = displays_on;
            let (width, height) = w.prepared_size().unwrap();
            w.displays = vec![display(1, width as i32, 0, 3024, 1964), display(7, 0, 0, width as i32, height as i32)];
            w
        };
        let w = mac(true);
        assert!(w.session_display_known());
        assert_eq!(w.best_display().map(|d| d.id), Some(7), "l'écran virtuel, pas celui du Mac");
        assert!(!mac(false).session_display_known(), "une autre Station : un seul écran attendu, comme avant");
        // Pas encore annoncé : on attend.
        let mut w = mac(true);
        w.displays.pop();
        assert!(!w.session_display_known());
    }

    #[test]
    fn la_derniere_definition_demandee_gagne() {
        let (mut w, rec) = follower(true);
        window(&mut w, 1400, 900);
        w.follow_window(Instant::now());
        w.follow_checked(WINDOW, false, false);
        assert!(w.adapting && w.following);
        *w.follow_ask.lock().unwrap() = None;
        w.follow_chosen();
        let mode = |width, height| Mode { width, height, refresh: 60 };
        w.adapt(mode(1280, 720));
        w.adapt(mode(1920, 1080));
        assert_eq!(w.pending_mode, Some(mode(1920, 1080)), "gardée, et la dernière seulement");
        w.resized(mode(1400, 900), Ok(Resized { state: ResizeState::Changed, applied: Some(mode(1400, 900)), error: None }));
        assert!(!w.adapting);
        w.settle_mode();
        assert!(!w.adapting, "l'image d'abord");
        w.streaming = Some(display(1, 0, 0, 1400, 900));
        w.settle_mode();
        assert!(w.adapting && w.pending_mode.is_none(), "demandée à l'ordinateur");
        assert!(rec.notices.lock().unwrap().iter().any(|n| matches!(n, Notice::Adapting { width: 1920, height: 1080 })));
        w.adapted(mode(1920, 1080), None, Err("refusé".into()));
        assert!(rec.notices.lock().unwrap().iter().any(|n| matches!(n, Notice::AdaptFailed { .. })), "un refus se dit");
        // La suivante passe quand même.
        w.streaming = Some(display(1, 0, 0, 1400, 900));
        w.adapt(mode(1600, 900));
        assert!(w.adapting);
    }

    #[test]
    fn une_definition_impossible_a_une_reponse() {
        let (mut w, rec) = follower(true);
        w.prepared.as_mut().unwrap().virtual_display = false;
        w.adapt(Mode { width: 1920, height: 1080, refresh: 60 });
        assert!(!w.adapting && w.pending_mode.is_none());
        assert!(matches!(rec.notices.lock().unwrap().last(), Some(Notice::AdaptFailed { .. })));
    }

    #[test]
    fn un_echec_garde_la_taille_d_avant_et_le_dit() {
        let (mut w, rec) = follower(true);
        window(&mut w, 1400, 900);
        w.follow_window(Instant::now());
        w.follow_checked(WINDOW, false, false);
        w.resized(Mode { width: 1400, height: 900, refresh: 60 }, Err("refusé".into()));
        assert_eq!(w.prepared_size(), Some((1920, 1080)));
        assert_eq!((w.single_mode.width, w.requested.width), (1920, 1920), "une reprise garde la taille d'avant");
        assert!(!w.adapting && w.wait_until.is_some(), "l'image reprend");
        assert_eq!(*rec.follow.lock().unwrap(), [FollowNotice::Failed { kept: Size { width: 1920, height: 1080 }, stopped: false }]);
        assert!(rec.notices.lock().unwrap().is_empty(), "un seul avis");
    }

    /// La fenêtre lâchée, puis « Adapter l'écran ».
    fn adapt_on_request(w: &mut Worker) {
        window(w, 1400, 900);
        w.follow_window(Instant::now());
        assert!(!w.follow_checking && !w.adapting, "jamais refait seul");
        w.follow.as_mut().unwrap().answer(true, Instant::now());
        w.follow_window(Instant::now());
        assert!(w.follow_checking);
    }

    #[test]
    fn un_ecran_refait_et_manque_revient_a_sa_taille() {
        let (mut w, rec) = follower(false);
        adapt_on_request(&mut w);
        assert_eq!(*rec.follow.lock().unwrap(), [FollowNotice::Offer { size: WINDOW }]);
        w.follow_checked(WINDOW, true, false);
        assert!(w.adapting && w.streaming.is_none(), "écran refait par `prepare`");
        w.adapted(Mode { width: 1400, height: 900, refresh: 60 }, None, Err("refusé".into()));
        assert!(w.adapting && w.follow_back, "l'écran d'avant est redemandé");
        w.adapted(w.single_mode, None, Ok(prepared(None)));
        assert!(!w.adapting && !w.follow_back);
        // Kyber n'annonce encore que l'écran de l'ordinateur : l'image attend le bon.
        w.displays = vec![display(1, 0, 0, 1024, 768)];
        w.choose_display(false);
        assert!(w.size_awaited.is_some() && w.streaming.is_none());
        assert_eq!(rec.follow.lock().unwrap().len(), 2, "proposé, puis manqué");
        assert!(rec.notices.lock().unwrap().is_empty());
    }

    #[test]
    fn une_taille_connue_ne_refait_pas_l_ecran() {
        let (mut w, rec) = follower(false);
        w.prepared.as_mut().unwrap().sizes = vec![(960, 540), (1440, 810)];
        w.follow_window(Instant::now());
        w.follow.as_mut().unwrap().window(Size { width: 1446, height: 812 }, Instant::now() - Duration::from_secs(10));
        w.follow_window(Instant::now());
        assert!(w.follow_checking && rec.follow.lock().unwrap().is_empty(), "rien à demander");
        w.follow_checked(Size { width: 1440, height: 810 }, false, false);
        assert!(w.adapting && !w.rebuilding);
    }

    #[test]
    fn pendant_un_jeu_l_image_continue_jusqu_a_la_reponse() {
        let (mut w, rec) = follower(true);
        window(&mut w, 1400, 900);
        w.follow_window(Instant::now());
        w.follow_checked(WINDOW, false, true);
        assert!(!w.adapting && w.streaming.is_some());
        assert_eq!(*rec.follow.lock().unwrap(), [FollowNotice::Question { size: WINDOW, reasons: vec![Reason::Game] }]);
        w.follow_window(Instant::now());
        assert!(!w.follow_checking, "pas de nouvelle demande sans réponse");
        w.follow.as_mut().unwrap().answer(true, Instant::now());
        w.follow_window(Instant::now());
        assert!(w.adapting && w.following, "accepté : sans autre question");
        // Un jeu ouvert entre-temps : la Station refuse, la question revient.
        w.resized(Mode { width: 1400, height: 900, refresh: 60 }, Ok(Resized { state: ResizeState::Game, ..Resized::default() }));
        assert!(!w.adapting && !w.following && w.wait_until.is_some());
        assert_eq!(rec.follow.lock().unwrap().len(), 2);
    }

    #[test]
    fn une_station_qui_ne_change_pas_en_direct_le_fait_sur_demande() {
        let (mut w, rec) = follower(true);
        window(&mut w, 1400, 900);
        w.follow_window(Instant::now());
        w.follow_checked(WINDOW, false, false);
        w.resized(Mode { width: 1400, height: 900, refresh: 60 }, Ok(Resized { state: ResizeState::Rebuild, ..Resized::default() }));
        assert!(!w.adapting && !w.following && w.wait_until.is_some(), "l'image reprend");
        assert!(!w.resizes_live());
        w.streaming = Some(display(1, 0, 0, 1920, 1080));
        w.follow_window(Instant::now() + Duration::from_secs(5));
        assert_eq!(*rec.follow.lock().unwrap(), [FollowNotice::Offer { size: WINDOW }]);
        // Ce que dit la Station : rien (0.13.5), ou un mot d'une version future.
        for (answer, ability) in [
            (r#"{"virtual_display": true}"#, ResizeAbility::OnRequest),
            (r#"{"virtual_display": true, "resize": "live"}"#, ResizeAbility::Live),
            (r#"{"virtual_display": true, "resize": "on_request", "sizes": [[1920, 1080]]}"#, ResizeAbility::OnRequest),
            (r#"{"virtual_display": true, "resize": "plus_tard"}"#, ResizeAbility::OnRequest),
            (r#"{"virtual_display": false, "resize": "live"}"#, ResizeAbility::None),
        ] {
            assert_eq!(crate::console::prepared_from(answer).resize, ability, "{answer}");
        }
        // Une Station plus récente : un état inconnu vaut un refus.
        let r: Resized = serde_json::from_str(r#"{"state": "plus_tard"}"#).unwrap();
        assert_eq!(r.state, ResizeState::Failed);
    }

    #[test]
    fn refaire_l_ecran_demande_avant_de_gener() {
        let recording = crate::recording::from_value(serde_json::json!({ "available": true, "allowed": true, "active": true })).unwrap();
        let share: ShareState = serde_json::from_value(serde_json::json!({ "open": true, "guests": [{ "id": "g1", "name": "Léa" }] })).unwrap();
        let (mut w, rec) = follower(false);
        w.last_recording = Some(recording.clone());
        w.last_share = Some(share.clone());
        adapt_on_request(&mut w);
        w.follow_checked(WINDOW, true, true);
        assert!(!w.adapting && w.streaming.is_some(), "l'image continue jusqu'à la réponse");
        let question = FollowNotice::Question { size: WINDOW, reasons: vec![Reason::Game, Reason::Recording, Reason::Guests] };
        assert_eq!(rec.follow.lock().unwrap().last(), Some(&question));
        assert_eq!(question.text(Lang::Fr).unwrap().matches('.').count(), 3, "chaque raison a sa phrase");
        assert_eq!(FollowNotice::Cleared.text(Lang::Fr), None);
        assert_eq!((question.title(Lang::Fr).unwrap(), question.buttons(Lang::En)), ("Adapter l’écran à cette fenêtre\u{202f}?".into(), vec!["Keep".to_string(), "Match".into()]));
        assert_eq!(FollowNotice::Offer { size: WINDOW }.buttons(Lang::Fr), ["Adapter l’écran"]);
        // En direct, l'enregistrement et les invités suivent : rien à demander.
        let (mut w, _) = follower(true);
        w.last_recording = Some(recording);
        w.last_share = Some(share);
        window(&mut w, 1400, 900);
        w.follow_window(Instant::now());
        w.follow_checked(WINDOW, false, false);
        assert!(w.adapting);
    }

    #[test]
    fn l_ecran_ne_suit_que_l_hote_et_un_seul_ecran() {
        let (mut w, _) = borrower();
        *w.follow_ask.lock().unwrap() = Some(FOLLOW);
        w.streaming = Some(display(1, 0, 0, 1920, 1080));
        w.has_image.store(true, Ordering::Relaxed);
        w.follow_window(Instant::now());
        assert!(w.follow.is_none(), "ni un invité, ni un ami à qui on prête");
        w.follow_chosen();
        assert!(w.follow.is_none());
        let (mut w, _) = worker(crate::profile::Profile::Bureau, two_screens(0));
        *w.follow_ask.lock().unwrap() = Some(FOLLOW);
        assert_eq!(w.plan.len(), 2);
        assert_eq!(w.prepare_request(w.requested, None).follow, None);
        w.apply_prepared(prepared_hdr(vec![false, false]));
        w.streaming = Some(display(1, 0, 0, 1920, 1080));
        w.has_image.store(true, Ordering::Relaxed);
        w.follow_window(Instant::now());
        w.follow.as_mut().unwrap().window(WINDOW, Instant::now() - Duration::from_secs(10));
        w.follow_window(Instant::now());
        assert!(!w.follow_checking && !w.adapting);
    }

    fn borrowed() -> crate::lend::Borrowed {
        serde_json::from_value(serde_json::json!({
            "lend": "l1", "secret": "S", "host": "Matthieu", "computer": "PC-SALON",
            "kyber": { "port": 24812, "fingerprint": "sha256:kk", "token": "jwt", "expires": 120 },
            "display": { "id": 7, "width": 2560, "height": 1440, "refresh": 120 }, "until": null, "steam": "friend", "beat": 5
        }))
        .unwrap()
    }

    fn borrower() -> (Worker, Arc<Recorder>) {
        let loan = crate::lend::Loan { target: share::ShareTarget { host: "127.0.0.1".into(), port: closed_port(), fingerprint: Some("sha256:ad".into()) }, borrowed: borrowed() };
        let device = DeviceInfo { id: "mac".into(), name: "Mac".into(), kind: "mac".into(), os: "macOS".into(), app: "test".into() };
        let settings = StreamSettings::for_profile(crate::profile::Profile::Jeu, crate::profile::Capabilities { hevc: true, hevc444: true, av1: false, hdr: false, pyrowave: false });
        let mut params = SessionParams::borrower(&loan, device, settings, 2);
        params.recovery = Recovery { watch_image: true, fallback_bitrate: Some(20_000_000), restart_station: true };
        // Même demandé par l'app : jamais pour un emprunt.
        params.clipboard = true;
        let recorder = Arc::new(Recorder::default());
        let (tx, rx) = mpsc::channel();
        let w = Worker::new(params, Some(two_screens(0)), recorder.clone(), tx, rx, Arc::new(LatencyTracker::new()), Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)), FocusState::new());
        (w, recorder)
    }

    #[test]
    fn un_emprunt_ne_change_jamais_l_ordinateur() {
        let (mut w, recorder) = borrower();
        assert!(w.params.is_borrower() && !w.params.is_guest());
        assert_eq!((w.params.mode, w.params.route.clone()), (Mode { width: 2560, height: 1440, refresh: 120 }, Route::Direct));
        // Clavier, souris et manettes, jamais le presse-papiers.
        assert_eq!(w.focus.rights(), ShareRole::PlayerKbm.rights());
        assert!(w.wants_input() && !w.input_clipboard());
        assert!(w.plan.is_empty(), "l'écran virtuel fait pour lui, jamais de plan");
        let port = w.params.console_port;
        w.console = Some(Arc::new(Console::guest("127.0.0.1", port, None)));
        let mode = Mode { width: 3840, height: 2160, refresh: 120 };
        assert!(w.prepare().is_ok());
        w.spawn_heartbeat(1);
        w.spawn_foreground();
        w.adapt(mode);
        w.replan(true);
        w.start_restore_mode();
        w.apply_bitrate();
        assert!(!w.degrade());
        assert!(!w.restart_wanted(&Failure::no_image("pas d'image".into())), "jamais de dernier recours");
        assert!(w.last_resort(Failure::kyber("Kyber muet".into())).is_some());
        for m in [
            Msg::Settings(StreamSettings::for_profile(crate::profile::Profile::Max, crate::profile::Capabilities::default())),
            Msg::PickDisplay(3),
            Msg::SetMode(mode),
            Msg::RestoreMode,
            Msg::BitrateCap(Some(5_000_000)),
            Msg::Stop,
        ] {
            w.tx.send(m).unwrap();
        }
        assert!(w.event_loop().is_none());
        // Fermer la session ne rend pas l'ordinateur, et ne finit rien sur la Station.
        assert!(w.release(false).is_none());
        let refused = w.refused.lock().unwrap().clone();
        for a in ALL_HOST_ONLY {
            assert!(refused.contains(&a), "{a:?} doit être fermé pour un emprunt");
        }
        assert!(recorder.events.lock().unwrap().iter().all(|e| !e.contains("prêt")), "aucune fin du prêt");
        // L'écran de Kyber : celui que la Station a fait pour l'ami, attendu
        // s'il n'est pas encore annoncé.
        let (mut w, _) = borrower();
        w.displays = vec![display(3, 0, 0, 1920, 1080), display(4, 1920, 0, 1920, 1080)];
        w.choose_display(false);
        assert!(w.wait_until.is_some(), "écran du prêt attendu");
        w.displays.push(display(7, 3840, 0, 2560, 1440));
        w.choose_display(false);
        assert!(w.wait_until.is_none(), "écran du prêt trouvé");
    }

    /// Un iPad devenu écran d'un Mac, d'après les paramètres d'un pont.
    fn near_screen() -> (Worker, Arc<Recorder>) {
        let json = serde_json::json!({
            "console_host": "127.0.0.1", "console_port": closed_port(), "user": "u", "password": "p", "console_fingerprint": "sha256:ad",
            "device": { "id": "ipad", "name": "iPad", "kind": "tablet", "os": "iPadOS", "app": "test" },
            "audio_channels": 2, "clipboard": true, "settings": { "profile": "max", "codec": "hevc", "mbps": 80, "hdr": true }, "screen_hdr": true,
            "near": crate::near::tests::opened(),
        });
        let (params, screens) = SessionParams::from_json(&json.to_string()).unwrap();
        assert!(screens.is_none());
        let recorder = Arc::new(Recorder::default());
        let (tx, rx) = mpsc::channel();
        let w = Worker::new(params, None, recorder.clone(), tx, rx, Arc::new(LatencyTracker::new()), Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)), FocusState::new());
        (w, recorder)
    }

    #[test]
    fn un_ecran_en_plus_ne_change_jamais_l_ordinateur() {
        let (mut w, _) = near_screen();
        assert!(w.params.is_near() && w.visitor());
        assert_eq!((w.params.mode, w.params.audio_channels), (Mode { width: 2752, height: 2064, refresh: 120 }, 0));
        assert_eq!(w.params.user, "u", "avec son propre compte");
        assert_eq!(w.focus.rights(), ShareRole::Kbm.rights());
        assert!(w.wants_input() && !w.input_clipboard() && !w.hdr_allowed());
        w.console = Some(Arc::new(Console::new("127.0.0.1", w.params.console_port, "u", "p", None)));
        assert!(w.prepare().is_ok(), "jamais de `prepare`");
        assert!(!w.restart_wanted(&Failure::no_image("pas d'image".into())), "la Station ne redémarre pas pour lui");
        // Son écran seulement, attendu s'il n'est pas encore annoncé.
        w.displays = vec![display(3, 0, 0, 1920, 1080), display(4, 0, 1080, 1920, 1080)];
        w.choose_display(false);
        assert!(w.wait_until.is_some());
        w.displays.push(display(9, 1920, 0, 2752, 2064));
        w.choose_display(false);
        assert!(w.wait_until.is_none());
    }

    #[test]
    fn la_fin_d_un_ecran_en_plus_n_est_pas_un_echec() {
        use crate::near::{End, NearBeat};
        let (mut w, _) = near_screen();
        assert!(!w.on_near_beat(Some(NearBeat { token: Some("jwt-2".into()), ..Default::default() })));
        assert_eq!(w.near.as_ref().unwrap().kyber.token, "jwt-2");
        w.tx.send(Msg::NearBeat(Some(NearBeat { end: Some(End::Cancelled), ..Default::default() }))).unwrap();
        assert!(w.event_loop().is_none(), "retiré depuis l'ordinateur");
        assert_eq!(w.near_end, Some(End::Cancelled));
        assert!(w.near_reason(Failure::kyber("fermé".into())).is_none(), "Kyber fermé dans la foulée");
        // La Station ne le connaît plus : fini aussi. Kyber en panne, elle muette : un échec.
        let (mut w, _) = near_screen();
        assert!(w.on_near_beat(None));
        let (mut w, _) = near_screen();
        w.console = Some(Arc::new(Console::new("127.0.0.1", w.params.console_port, "u", "p", None)));
        assert!(w.near_reason(Failure::kyber("fermé".into())).is_some());
    }

    /// Suspendu par la Station : l'app attend sans rien rendre, puis reprend
    /// avec un nouveau jeton. Elle peut toujours arrêter.
    #[test]
    fn un_ecran_en_plus_suspendu_attend_puis_reprend() {
        kybernow_tunnel::device::set_local(&[3; 32], "essai");
        let wait = (200, "", r#"{"token":null,"wait":true,"end":null}"#);
        let challenge = (200, "", r#"{"challenge":"un"}"#);
        let with = |answers: Vec<(u16, &'static str, &'static str)>| {
            let (mut w, recorder) = near_screen();
            let (port, seen, print) = crate::console::tests::fake_admin_pinned(answers);
            w.console = Some(Arc::new(Console::new("127.0.0.1", port, "u", "p", Some(print))));
            (w, recorder, seen)
        };
        let (mut w, recorder, seen) = with(vec![challenge, wait, wait, (200, "", r#"{"token":"jwt-9","end":null}"#)]);
        assert!(matches!(w.near_pause(), NearPause::Back));
        assert_eq!((w.near.as_ref().unwrap().kyber.token.as_str(), w.near_end), ("jwt-9", None));
        assert!(seen.lock().unwrap().iter().all(|(line, _)| !line.contains("/stop")), "rien n'est rendu");
        w.status(Status::Connecting);
        w.status(Status::Streaming);
        let states: Vec<String> = recorder.events.lock().unwrap().iter().filter(|e| e.contains("onnecting") || *e == "Streaming").cloned().collect();
        assert_eq!(states, ["Reconnecting { attempt: 1, max: 1 }", "Streaming"]);
        // La Station finit : ce n'est pas un échec.
        let (mut w, ..) = with(vec![challenge, wait, (200, "", r#"{"token":null,"end":"session"}"#)]);
        assert!(matches!(w.near_pause(), NearPause::None));
        assert_eq!(w.near_end, Some(crate::near::End::Session));
        // Arrêté pendant l'attente ; et une vraie coupure n'est pas une attente.
        let (mut w, ..) = with(vec![challenge, wait]);
        w.tx.send(Msg::Stop).unwrap();
        assert!(matches!(w.near_pause(), NearPause::Stopped));
        let (mut w, ..) = with(vec![challenge, (200, "", r#"{"token":"jwt-2","end":null}"#)]);
        assert!(matches!(w.near_pause(), NearPause::None));
    }

    /// Annulé pendant que le tunnel du relais s'ouvre : la session finit tout de
    /// suite, et la Station apprend le départ dès qu'elle est joignable.
    #[test]
    fn un_ecran_en_plus_annule_pendant_le_relais_le_dit_apres() {
        kybernow_tunnel::device::set_local(&[3; 32], "essai");
        let (mut w, _) = near_screen();
        let (port, seen, print) = crate::console::tests::fake_admin_pinned(vec![(200, "", r#"{"challenge":"un"}"#), (200, "", "{}")]);
        w.console = Some(Arc::new(Console::new("127.0.0.1", port, "u", "p", Some(print))));
        w.inflight = Some(std::thread::spawn(|| std::thread::sleep(Duration::from_millis(600))));
        let started = Instant::now();
        assert!(w.release(false).is_none());
        assert!(started.elapsed() < Duration::from_millis(400), "la fin n'attend pas le relais");
        assert!(seen.lock().unwrap().is_empty());
        let said = || seen.lock().unwrap().iter().any(|(line, _)| line.contains("/near/asks/") && line.contains("/stop"));
        while !said() && started.elapsed() < Duration::from_secs(8) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(said(), "{:?}", seen.lock().unwrap());
        assert!(seen.lock().unwrap().iter().all(|(line, _)| !line.contains("stream/end")), "jamais la fin d'une session ordinaire");
    }

    // --- Une session passe d'un appareil à l'autre (docs/envoyer.md) -------------

    fn passage(codec: &str) -> crate::near::Opened {
        crate::near::Opened {
            what: crate::near::What::Bring,
            from: "Mac".into(),
            take_within: Some(10),
            image: serde_json::from_value(serde_json::json!({ "codec": codec, "yuv444": false, "hdr": false })).unwrap(),
            ..serde_json::from_value(crate::near::tests::opened()).unwrap()
        }
    }

    fn heir(codec: &str) -> (Worker, Arc<Recorder>) {
        let json = serde_json::json!({
            "console_host": "127.0.0.1", "console_port": closed_port(), "user": "u", "password": "p", "console_fingerprint": "sha256:ad",
            "device": { "id": "ipad", "name": "iPad", "kind": "tablet", "os": "iPadOS", "app": "test" }, "mode": { "width": 2752, "height": 2064, "refresh": 120 },
            "audio_channels": 2, "clipboard": true, "virtual_display": true, "settings": { "profile": "max", "codec": "av1", "mbps": 80 },
            "capabilities": { "hevc": true }, "title": "jeu", "near": passage(codec),
        });
        let (params, screens) = SessionParams::from_json(&json.to_string()).unwrap();
        assert!(screens.is_none() && !params.is_near() && params.title.is_none());
        let recorder = Arc::new(Recorder::default());
        let (tx, rx) = mpsc::channel();
        let w = Worker::new(params, None, recorder.clone(), tx, rx, Arc::new(LatencyTracker::new()), Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)), FocusState::new());
        (w, recorder)
    }

    /// Un format appris seulement à l'ouverture, et illisible : la Station le sait.
    #[test]
    fn un_format_illisible_appris_a_l_ouverture_se_dit() {
        kybernow_tunnel::device::set_local(&[3; 32], "essai");
        let (mut w, recorder) = heir("av1");
        let (port, seen, print) = crate::console::tests::fake_admin_pinned(vec![(200, "", r#"{"challenge":"un"}"#), (200, "", "{}")]);
        (w.params.console_port, w.params.console_fingerprint, w.params.route) = (port, Some(print), Route::Direct);
        assert_eq!(w.open().unwrap_err().text, t("near.take_format", &[]));
        let said = || seen.lock().unwrap().iter().any(|(call, _)| call.contains("/near/asks/") && call.contains("/stop") && call.contains("format"));
        let started = Instant::now();
        while !said() && started.elapsed() < Duration::from_secs(8) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(said(), "{:?}", seen.lock().unwrap());
        // Une Station qui se tait ne retient personne.
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let (mut w, _) = heir("av1");
        (w.params.console_port, w.params.route) = (silent.local_addr().unwrap().port(), Route::Direct);
        let started = Instant::now();
        assert!(w.open().is_err() && started.elapsed() < Duration::from_secs(1), "{:?}", started.elapsed());
        assert!(recorder.events.lock().unwrap().iter().any(|e| e.starts_with("passage Failed")));
    }

    /// Le spectateur tourne (face à personne) ; `shown` : son image est affichée.
    fn looking(w: &mut Worker, shown: bool) -> Arc<crate::passage::Gate> {
        struct Nothing;
        impl PacketHandler for Nothing {
            fn packet(&self, _: Packet<'_>) {}
        }
        let gate = crate::passage::Gate::new(Arc::new(Nothing));
        w.borrowed.begin(gate.clone());
        if shown {
            w.borrowed.shown();
        }
        let session = Session::start(SessionParams::look(&w.params, passage("hevc"), Codec::Hevc, false), Arc::new(Recorder::default()));
        w.look = Some(crate::passage::Look { session, gate: gate.clone(), until: Instant::now() + Duration::from_secs(10), over: false, asked: Instant::now() });
        gate
    }

    const TAKEN: &str = r#"{"taken":true,"virtual_display":true,"applied":{"width":2560,"height":1440,"refresh":120},"audio":{"routed":true,"channels":2},"kyber_port":8080,"kyber_fingerprint":"sha256:ky","heartbeat_seconds":5,"resize":"live","hdr":[false],"kyber_token":{"user":"kn-suite-1","token":"jwt-suite","expires":120}}"#;

    fn take(w: &mut Worker, answers: Vec<(u16, &'static str, &'static str)>) -> (Result<(), Failure>, Vec<(String, String)>) {
        kybernow_tunnel::device::set_local(&[3; 32], "essai");
        let mut all = vec![(200, "", r#"{"challenge":"un"}"#)];
        all.extend(answers);
        let calls = all.len();
        let (port, seen, print) = crate::console::tests::fake_admin_pinned(all);
        let console = Arc::new(Console::new("127.0.0.1", port, "u", "p", Some(print)));
        let done = w.take_over(&console, &passage("hevc"));
        // Un format refusé se dit à part, juste après.
        let started = Instant::now();
        while calls > 1 && seen.lock().unwrap().len() < calls && started.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(5));
        }
        let asked = seen.lock().unwrap().clone();
        (done, asked)
    }

    fn said(r: &Recorder) -> Vec<String> {
        r.events.lock().unwrap().clone()
    }

    #[test]
    fn l_image_affichee_la_session_passe_ici() {
        let (mut w, r) = heir("hevc");
        assert!(!w.visitor() && matches!(w.params.role, SessionRole::Passage(_)));
        looking(&mut w, true);
        // Ce que l'app a dit pendant l'attente n'est pas perdu.
        w.tx.send(Msg::BitrateCap(Some(5))).unwrap();
        let (done, asked) = take(&mut w, vec![(200, "", TAKEN)]);
        assert!(done.is_ok());
        let (line, body) = asked.last().unwrap().0.split_once('\n').unwrap();
        assert!(line.starts_with("POST /api/stream/near/take"), "{line}");
        let body: serde_json::Value = serde_json::from_str(body).unwrap();
        assert_eq!((&body["session"]["width"], &body["session"]["device"]["name"]), (&2752.into(), &"iPad".into()), "{body}");
        assert!(body["session"].get("resume").is_none() && body["secret"].is_string());
        assert_eq!(said(&r), ["passage Taken", "Streaming"]);
        // C'est une session d'hôte ordinaire, sans mot de passe pour Kyber.
        assert!(matches!(w.params.role, SessionRole::Host) && w.prepared_ok);
        assert_eq!(w.prepared.as_ref().unwrap().kyber_token.as_ref().unwrap().token, "jwt-suite");
        assert_eq!((w.stream_mode.width, w.fits), (2560, true), "d'abord la taille de l'autre");
        let again = w.prepare_request(w.requested, None);
        assert!(again.resume && again.title_opened, "l'app la redemande d'elle-même, sans rien rouvrir");
        // Sa connexion s'ouvre sans rien montrer ; l'image du spectateur ne compte pas pour elle.
        w.status(Status::Connecting);
        w.status(Status::FirstImages);
        assert_eq!(said(&r).len(), 2);
        w.settle_passage();
        assert!(w.look.is_some() && w.borrowed.shown());
        w.look.as_ref().unwrap().gate.host().packet(Packet::Media { is_config: false, is_key: true, pts: 1, data: &[], resume: None });
        w.settle_passage();
        assert!(w.look.is_none() && !w.borrowed.shown() && !w.quiet_start);
    }

    #[test]
    fn un_passage_manque_ne_change_rien_et_le_dit() {
        let gone = t("near.session_gone", &[]);
        let late = t("near.take_failed_here", &[("computer", &passage("hevc").computer), ("from", "Mac")]);
        // L'image n'arrive pas à temps.
        let (mut w, r) = heir("hevc");
        looking(&mut w, false);
        w.look.as_mut().unwrap().until = Instant::now();
        let (done, asked) = take(&mut w, vec![]);
        assert_eq!((done.unwrap_err().text, asked.len()), (late.clone(), 0), "rien n'est demandé");
        assert_eq!(said(&r), [format!("passage Failed({late:?})")]);
        assert!(w.look.is_none() && !w.prepared_ok);
        // L'autre a fini sa session, avant ou pendant.
        let (mut w, _) = heir("hevc");
        looking(&mut w, false);
        w.tx.send(Msg::LookEnded(Some(crate::near::End::Session))).unwrap();
        assert_eq!(take(&mut w, vec![]).0.unwrap_err().text, gone);
        let (mut w, _) = heir("hevc");
        looking(&mut w, true);
        assert_eq!(take(&mut w, vec![(409, "", r#"{"code":"no_session","error":"finie"}"#)]).0.unwrap_err().text, gone);
        // « Annuler » : sans avis.
        let (mut w, r) = heir("hevc");
        looking(&mut w, false);
        w.tx.send(Msg::Stop).unwrap();
        let (done, asked) = take(&mut w, vec![]);
        assert!(done.is_err() && w.cancelled && asked.is_empty() && said(&r).is_empty());
    }

    #[test]
    fn un_format_illisible_ne_s_ouvre_pas() {
        let (mut w, r) = heir("av1");
        assert!(w.start_look(passage("av1")).is_err());
        assert!(w.look.is_none());
        assert_eq!(said(&r), ["passage Watching".to_string(), format!("passage Failed({:?})", t("near.take_format", &[]))]);
        // Le décodeur qui renonce : l'autre appareil apprend pourquoi.
        let (mut w, _) = heir("hevc");
        looking(&mut w, false);
        w.tx.send(Msg::DecoderFailed(false)).unwrap();
        let (done, asked) = take(&mut w, vec![(200, "", "{}")]);
        assert_eq!(done.unwrap_err().text, t("near.take_format", &[]));
        assert!(asked.last().unwrap().0.contains("/stop") && asked.last().unwrap().0.contains("format"), "{asked:?}");
    }

    /// Depuis l'accueil : l'image de l'autre, dans son format, et rien qui change l'ordinateur.
    #[test]
    fn regarder_depuis_l_accueil() {
        let (w, _) = heir("hevc");
        let live = |codec: &str| crate::near::Opened { what: crate::near::What::Live, take_within: None, ..passage(codec) };
        let p = SessionParams::live(w.params.clone(), live("hevc")).unwrap();
        assert!(p.is_near() && p.settings.codec == Codec::Hevc && p.audio_channels == 0);
        let (tx, rx) = mpsc::channel();
        let look = Worker::new(p, None, Arc::new(Recorder::default()), tx, rx, Arc::new(LatencyTracker::new()), Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)), FocusState::new());
        assert!(look.looks() && look.visitor() && !look.wants_input());
        assert!(SessionParams::live(w.params.clone(), live("av1")).is_none(), "illisible ici");
    }

    /// Le spectateur n'a que l'image : ni commandes, ni son, ni micro.
    #[test]
    fn le_spectateur_d_un_passage_ne_fait_que_regarder() {
        let (w, _) = heir("hevc");
        let p = SessionParams::look(&w.params, passage("hevc"), Codec::Hevc, false);
        assert_eq!((p.audio_channels, p.clipboard, p.settings.codec, p.recovery.watch_image), (0, false, Codec::Hevc, false));
        let (tx, rx) = mpsc::channel();
        let look = Worker::new(p, None, Arc::new(Recorder::default()), tx, rx, Arc::new(LatencyTracker::new()), Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)), FocusState::new());
        assert!(look.looks() && look.visitor() && !look.wants_input());
    }

    #[test]
    fn la_session_partie_ailleurs_finit_sans_echec_et_ne_revient_pas() {
        let (mut w, r) = heir("hevc");
        w.params.role = SessionRole::Host;
        let reply: HeartbeatReply = serde_json::from_str(r#"{"active":false,"end":true,"moved":{"near":"a1","to":{"id":"x","name":"iPad"}}}"#).unwrap();
        w.tx.send(Msg::Beat(reply)).unwrap();
        assert!(w.event_loop().is_none() && w.end_requested);
        assert_eq!(said(&r), ["partie sur iPad"]);
        // Après une veille, l'app redemande sa session d'elle-même : refusée, sans échec.
        let (mut w, r) = heir("hevc");
        w.params.role = SessionRole::Host;
        w.prepared_ok = true;
        let (port, seen) = crate::console::tests::fake_admin_replies(vec![(409, br#"{"error":"non","code":"moved","moved":{"near":"a1","to":{"id":"x","name":"iPad"}}}"#.to_vec())]);
        w.console = Some(Arc::new(Console::new("127.0.0.1", port, "u", "p", None)));
        assert!(w.prepare().is_err() && w.cancelled);
        assert!(seen.lock().unwrap()[0].0.contains(r#""resume":true"#));
        assert_eq!(said(&r), ["partie sur iPad"]);
        assert!(w.event_loop().is_none());
    }

    #[test]
    fn signe_de_vie_d_un_emprunt() {
        use crate::lend::{LendBeat, LendEnd, LendNotice, LendNoticeReason};
        let (mut w, recorder) = borrower();
        let beat = |notice: Option<LendNotice>, end: Option<LendEnd>| LendBeat { token: Some("jwt-2".into()), expires: 120, until: Some(5000), notice, end, idle: None, title: None };
        // Le jeton renouvelé, la fin prévue.
        assert_eq!(w.on_lend_beat(beat(None, None)), None);
        assert_eq!((w.borrow.as_ref().unwrap().kyber.token.as_str(), w.borrow.as_ref().unwrap().until), ("jwt-2", Some(5000)));
        // Le préavis, dit une fois.
        let notice = LendNotice { reason: LendNoticeReason::TakenBack, at: 6000 };
        assert_eq!(w.on_lend_beat(beat(Some(notice), None)), None);
        assert_eq!(w.on_lend_beat(beat(Some(notice), None)), None);
        let text = notice.text(i18n::current(), "Matthieu");
        assert_eq!(*recorder.lend_notices.lock().unwrap(), [(notice, text)]);
        // L'app choisie avant d'arriver ne s'ouvre pas : dit une fois.
        for _ in 0..2 {
            let lost: LendBeat = serde_json::from_str(r#"{"token":"jwt-2","expires":120,"until":5000,"title":{"state":"failed"}}"#).unwrap();
            assert_eq!(w.on_lend_beat(lost), None);
        }
        assert_eq!(*recorder.titles.lock().unwrap(), [crate::titles::State::Failed]);
        // La fin : la raison de link-ui, dite avant la raison de la fin.
        let f = w.on_lend_beat(beat(None, Some(LendEnd::TakenBack))).expect("fin").expect("échec");
        assert_eq!(f.text, LendEnd::TakenBack.text(i18n::current(), "Matthieu"));
        w.finish(Some(f.text.clone()));
        let events = recorder.events.lock().unwrap().clone();
        let at = events.iter().position(|e| e.starts_with("prêt TakenBack")).expect("fin du prêt dite");
        assert_eq!(events[at + 1], format!("raison {:?}", Some(&f.text)));
        // Rendu ailleurs (le lanceur) : une fin voulue, avec son texte pour la carte de fin.
        let (mut w, _) = borrower();
        assert_eq!(w.on_lend_beat(beat(None, Some(LendEnd::Left))), Some(None));
        assert_eq!(w.lend_end, Some((LendEnd::Left, t("lend.end_left", &[]))));
        // La Station ne connaît plus le prêt.
        assert!(lend_gone(404) && lend_gone(401) && !lend_gone(503) && !lend_gone(500));
        assert_eq!(w.lend_ended(LendEnd::Stopped).map(|f| f.text), Some(t("lend.end_stopped", &[])));
    }

    #[test]
    fn rendre_l_ordinateur() {
        use std::sync::atomic::AtomicUsize;
        let left = Arc::new(AtomicUsize::new(0));
        let l = left.clone();
        let bench = crate::relay::essai::start(Arc::new(move |method, path| match (method, path) {
            ("POST", "/api/lend/leave") => {
                l.fetch_add(1, Ordering::SeqCst);
                (200, "{}".into())
            }
            _ => (404, r#"{"error":"inconnu"}"#.into()),
        }));
        let console = || Some(Arc::new(Console::guest(&bench.station, 0, Some(bench.admin_fp.clone())).with_relay(Some(bench.route()))));
        // « Rendre l'ordinateur » : le prêt finit (`leave`), la session sans erreur.
        let (mut w, _) = borrower();
        w.console = console();
        w.tx.send(Msg::GiveBack).unwrap();
        assert!(w.event_loop().is_none(), "fin voulue");
        assert!(w.giving_back);
        assert!(w.release(false).is_none());
        assert_eq!(left.load(Ordering::SeqCst), 1);
        // Fermer la fenêtre : rien de rendu (retour possible pendant 15 min).
        let (mut w, _) = borrower();
        w.console = console();
        w.tx.send(Msg::Stop).unwrap();
        assert!(w.event_loop().is_none());
        assert!(w.release(false).is_none());
        assert_eq!(left.load(Ordering::SeqCst), 1);
        // Hors d'un emprunt : ignoré.
        let (mut host, _) = worker(crate::profile::Profile::Jeu, two_screens(0));
        host.tx.send(Msg::GiveBack).unwrap();
        host.tx.send(Msg::Stop).unwrap();
        assert!(host.event_loop().is_none() && !host.giving_back);
    }

    #[test]
    fn emprunt_en_json() {
        let v = serde_json::json!({
            "console_host": "192.168.1.20", "console_port": 9443, "console_fingerprint": "sha256:ad",
            "device": { "id": "mac", "name": "Mac", "kind": "mac", "os": "macOS", "app": "test" },
            "settings": { "codec": "hevc", "mbps": 60 },
            "borrower": { "borrowed": serde_json::to_value(borrowed()).unwrap() }
        });
        let (p, _) = SessionParams::from_json(&v.to_string()).unwrap();
        assert!(p.is_borrower());
        assert_eq!(p.mode, Mode { width: 2560, height: 1440, refresh: 120 }, "le mode : l'écran virtuel du prêt");
        let SessionRole::Borrower(b) = &p.role else { panic!() };
        assert_eq!(b.borrowed.lend, "l1");
    }

    #[test]
    fn pret_dit_a_l_hote() {
        let (mut w, recorder) = worker(crate::profile::Profile::Jeu, two_screens(0));
        let view: crate::lend::LendView = serde_json::from_str(r#"{"enabled":true,"state":"free","requests":[{"id":"r1","name":"Léa","kind":"code","app":"ios","via":"relay","since":1}]}"#).unwrap();
        let with = |l: Option<crate::lend::LendView>| HeartbeatReply { lend: l, ..HeartbeatReply::default() };
        assert!(w.on_beat(with(Some(view.clone()))).is_none());
        assert!(w.on_beat(with(Some(view.clone()))).is_none());
        assert!(w.on_beat(with(None)).is_none());
        assert_eq!(*recorder.lends.lock().unwrap(), [Some(view), None], "dite quand elle change");
        // Un champ illisible ne casse pas le signe de vie.
        let r: HeartbeatReply = serde_json::from_str(r#"{"active":true,"lend":"oups"}"#).unwrap();
        assert!(r.lend.is_none() && r.active == Some(true));
    }

    /// Un titre choisi à l'accueil : demandé une fois, jamais à une reprise.
    #[test]
    fn un_titre_ne_part_qu_au_debut() {
        use crate::titles::{Progress, State};
        let (mut w, recorder) = worker(crate::profile::Profile::Jeu, two_screens(0));
        let mode = Mode { width: 1920, height: 1080, refresh: 60 };
        let asked = |w: &Worker| {
            let r = w.prepare_request(mode, None);
            (r.title, r.title_opened)
        };
        assert_eq!(asked(&w), (None, false), "sans titre, rien ne change");
        w.params.title = Some("steam-570".into());
        assert_eq!(asked(&w), (Some("steam-570".into()), false));
        let at = |state| Some(Progress { state, launcher: Some("Steam".into()) });
        w.title_asked = true;
        w.title_changed(at(State::Starting));
        assert_eq!(asked(&w), (None, true));
        // La Station relancée : la suite de la même session.
        for state in [State::Launcher, State::Launcher, State::Open] {
            assert!(w.on_beat(HeartbeatReply { title: at(state), ..HeartbeatReply::default() }).is_none());
        }
        assert!(w.on_beat(HeartbeatReply::default()).is_none());
        assert_eq!(*recorder.titles.lock().unwrap(), [State::Starting, State::Launcher, State::Open]);
        // Le JSON des ponts, et ce qui part à une Station.
        let v = serde_json::to_value(w.prepare_request(mode, None)).unwrap();
        assert!(v.get("title").is_none() && v["title_opened"] == true);
    }

    /// Un titre choisi alors que la session est ouverte : sans Station à qui le
    /// demander, l'app le sait tout de suite ; une reprise ne le rouvre pas.
    #[test]
    fn un_titre_choisi_pendant_la_session() {
        use crate::titles::{Progress, State};
        let (mut w, recorder) = worker(crate::profile::Profile::Jeu, two_screens(0));
        w.console = None;
        w.ask_title("steam-570".into());
        assert_eq!(*recorder.titles.lock().unwrap(), [State::Unknown]);
        assert!(w.prepare_request(Mode { width: 1920, height: 1080, refresh: 60 }, None).title_opened);
        w.title_changed(Some(Progress { state: State::Launcher, launcher: None }));
        assert_eq!(recorder.titles.lock().unwrap().len(), 2);
    }

    #[test]
    fn enregistrement_dit_a_l_hote_et_a_l_invite() {
        crate::i18n::set_current(crate::i18n::Lang::Fr);
        let (mut w, recorder) = worker(crate::profile::Profile::Jeu, two_screens(0));
        let hb = |json: &str| serde_json::from_str::<HeartbeatReply>(json).unwrap();
        let idle = r#"{"recording":{"allowed":true,"active":false}}"#;
        let on = r#"{"recording":{"allowed":true,"active":true,"elapsed":3,"started_at":9}}"#;
        let later = r#"{"recording":{"allowed":true,"active":true,"elapsed":5,"started_at":9}}"#;
        let saved = r#"{"recording":{"allowed":true,"active":false,"last_end":{"reason":"stopped","at":1}}}"#;
        for json in [idle, idle, on, later, saved, "{}"] {
            assert!(w.on_beat(hb(json)).is_none());
        }
        assert_eq!(
            *recorder.recordings.lock().unwrap(),
            [
                (false, None),
                (true, Some("Enregistrement lancé sur l'ordinateur.".into())),
                (false, Some("Enregistrement terminé : retrouvez-le dans Admin › Enregistrements.".into())),
            ],
            "dit quand il change, jamais pour le temps qui passe ; une Station muette ne change rien"
        );

        let (mut g, recorder) = guest(ShareRole::Spectator);
        let recorded = ShareBeat { recording: serde_json::from_str::<ShareBeat>(r#"{"recording":{"allowed":true,"active":true,"elapsed":40,"started_at":2}}"#).unwrap().recording, ..beat(ShareRole::Spectator) };
        assert!(g.on_share_beat(recorded.clone()).is_none());
        assert!(g.on_share_beat(recorded).is_none());
        let got = recorder.recordings.lock().unwrap().clone();
        assert_eq!(got.len(), 1);
        assert!(got[0].0);
        assert!(got[0].1.as_deref().is_some_and(|n| n.ends_with("enregistre la session.")), "{got:?}");
    }

    fn guest(role: ShareRole) -> (Worker, Arc<Recorder>) {
        guest_with(joined(role, Some("hevc"), Some("sha256:kk")), crate::profile::Capabilities { hevc: true, hevc444: true, av1: false, hdr: false, pyrowave: false })
    }

    // MARK: - Sessions inactives (docs/sessions-inactives.md)

    use crate::input::{ManualClock, Presence};
    const MIN: Duration = Duration::from_secs(60);

    /// L'app sait prévenir, l'image est là, et la personne ne fait plus rien
    /// depuis 28 minutes.
    fn away((mut w, r): (Worker, Arc<Recorder>)) -> (Worker, Arc<Recorder>, Arc<ManualClock>) {
        r.warns_idle.store(true, Ordering::Relaxed);
        let clock = Arc::new(ManualClock::new());
        w.presence = Presence::new(clock.clone());
        let tx = w.tx.clone();
        w.presence.on_here(move || {
            let _ = tx.send(Msg::Here);
        });
        w.presence.image_shown();
        w.has_image.store(true, Ordering::Relaxed);
        clock.advance(28 * MIN);
        (w, r, clock)
    }

    fn warned(id: u64, ends_in: u64) -> Option<IdleReply> {
        Some(IdleReply { id, minutes: 30, ends_in: Some(ends_in), ..Default::default() })
    }

    #[test]
    fn l_avis_s_affiche_se_recale_et_s_enleve() {
        let (mut w, r, clock) = away(worker(crate::profile::Profile::Jeu, two_screens(0)));
        let report = |w: &Worker| idle_report(&w.presence);
        assert_eq!(report(&w), IdleReport { ms: 28 * 60_000, shown: None });
        let beat = |idle| HeartbeatReply { active: Some(true), idle, ..HeartbeatReply::default() };
        assert!(w.on_beat(beat(None)).is_none());
        assert!(r.idle.lock().unwrap().is_empty(), "rien à enlever");
        w.on_beat(beat(warned(3, 120)));
        assert_eq!(report(&w).shown, None, "donné à l'app, pas encore affiché");
        w.presence.warned(3);
        assert_eq!(report(&w).shown, Some(3), "la Station apprend que la personne est prévenue");
        clock.advance(Duration::from_secs(5));
        w.on_beat(beat(warned(3, 115)));
        {
            let shown = r.idle.lock().unwrap();
            let first = shown[0].as_ref().unwrap();
            assert_eq!((first.id, first.who, first.idle_minutes, first.ends_in), (3, IdleWho::Host, 28, Some(120)));
            assert_eq!(shown[1].as_ref().unwrap().ends_in, Some(115));
        }
        // N'importe quelle action le lève, sans attendre la Station.
        w.presence.act();
        assert_eq!(report(&w), IdleReport { ms: 0, shown: None });
        assert!(matches!(w.rx.try_recv(), Ok(Msg::Here)));
        w.idle_gone();
        assert_eq!(r.idle.lock().unwrap().last(), Some(&None));
        // La réponse partie juste avant ne le fait pas revenir.
        w.on_beat(beat(warned(3, 110)));
        w.presence.warned(3);
        assert_eq!((r.idle.lock().unwrap().len(), report(&w).shown), (3, None));
        // Réglage changé : la Station n'en parle plus.
        clock.advance(28 * MIN);
        w.on_beat(beat(warned(4, 120)));
        w.on_beat(beat(None));
        assert_eq!((r.idle.lock().unwrap().last(), report(&w).shown), (Some(&None), None));
        // Reconnexion : l'avis s'en va, et la fin attend qu'il se voie de nouveau.
        w.on_beat(beat(warned(4, 60)));
        w.has_image.store(false, Ordering::Relaxed);
        w.on_beat(beat(warned(4, 55)));
        assert_eq!((r.idle.lock().unwrap().last(), report(&w).shown), (Some(&None), None));
        w.has_image.store(true, Ordering::Relaxed);
        // Une vidéo s'enregistre : pas de décompte.
        w.on_beat(beat(Some(IdleReply { id: 5, minutes: 30, held: true, ..Default::default() })));
        assert_eq!(r.idle.lock().unwrap().last().unwrap().as_ref().unwrap().ends_in, None);
    }

    /// Une session derrière une autre, ou dans une app cachée : l'avis est
    /// donné quand même, et dit qu'il faut prévenir autrement. Rien n'est
    /// confirmé à la place de l'app, et une session qui revient à l'écran
    /// redemande l'avis affiché.
    #[test]
    fn session_pas_a_l_ecran_prevenue_autrement() {
        let (mut w, r, _) = away(worker(crate::profile::Profile::Jeu, two_screens(0)));
        let beat = |idle| HeartbeatReply { active: Some(true), idle, ..HeartbeatReply::default() };
        w.focus.label().set("PC du salon");
        let last = |r: &Recorder| r.idle.lock().unwrap().last().unwrap().clone().unwrap();
        for behind in [true, false] {
            w.focus.set_active(!behind);
            w.hidden.store(!behind, Ordering::Relaxed);
            // Même une image arrêtée en arrière-plan : la session oubliée se ferme.
            w.has_image.store(false, Ordering::Relaxed);
            w.presence.warned(0);
            w.on_beat(beat(warned(3, 120)));
            assert!(!last(&r).visible, "derrière : {behind}");
            assert_eq!(last(&r).away(Lang::Fr), "PC du salon : vous êtes toujours là ?".replace(" ?", "\u{202f}?").replace(" :", "\u{202f}:"));
            assert_eq!(idle_report(&w.presence).shown, None);
            w.presence.warned(3);
            assert_eq!(idle_report(&w.presence).shown, Some(3));
        }
        // De retour à l'écran, l'image repart : rien n'est confirmé tant que l'avis ne s'y voit pas.
        w.hidden.store(false, Ordering::Relaxed);
        w.image_expected();
        assert_eq!(idle_report(&w.presence).shown, None);
        w.on_beat(beat(warned(3, 60)));
        assert_eq!(r.idle.lock().unwrap().last(), Some(&None));
        w.has_image.store(true, Ordering::Relaxed);
        w.on_beat(beat(warned(3, 60)));
        assert!(last(&r).visible && idle_report(&w.presence).shown.is_none());
    }

    #[test]
    fn une_app_qui_ne_sait_pas_prevenir_ne_dit_rien() {
        let (mut w, r, _) = away(worker(crate::profile::Profile::Jeu, two_screens(0)));
        r.warns_idle.store(false, Ordering::Relaxed);
        w.on_beat(HeartbeatReply { idle: warned(3, 120), ..HeartbeatReply::default() });
        assert!(r.idle.lock().unwrap().is_empty() && w.presence.notice().is_none());
        // Aucun champ `idle` dans son signe de vie : la Station ne la ferme pas.
        let mut hb = Heartbeat { device_id: "a".into(), picture: None, latency_ms: None, profile: None, mode_policy: None, idle: None };
        assert_eq!(serde_json::to_value(&hb).unwrap(), serde_json::json!({ "device_id": "a" }), "app cachée : rien à en dire");
        // Visible, `picture` part toujours, même faux : la Station reconnaît ainsi une app qui dit si elle a montré une image.
        hb.picture = picture_report(false, false);
        assert_eq!(serde_json::to_value(&hb).unwrap(), serde_json::json!({ "device_id": "a", "picture": false }));
        assert_eq!(crate::console::beat_body("guest", "g", None), serde_json::json!({ "guest": "g" }));
        let body = crate::console::beat_body("lend", "l", Some(IdleReport { ms: 5, shown: Some(2) }));
        assert_eq!(body, serde_json::json!({ "lend": "l", "idle": { "ms": 5, "shown": 2 } }));
    }

    #[test]
    fn la_fin_faute_d_activite_n_est_ni_une_panne_ni_l_hote() {
        let ended = Some(IdleReply { minutes: 30, ended: true, ..Default::default() });
        // L'hôte : une fin voulue, avec sa raison.
        let (mut w, r, _) = away(worker(crate::profile::Profile::Jeu, two_screens(0)));
        w.on_beat(HeartbeatReply { idle: warned(3, 5), ..HeartbeatReply::default() });
        assert!(w.on_beat(HeartbeatReply { end: true, idle: ended, ..HeartbeatReply::default() }).is_none());
        w.finish(None);
        let events = r.events.lock().unwrap().clone();
        assert_eq!(events.iter().find(|e| e.starts_with("inactive")).unwrap(), "inactive Host Some(30) Session fermée après 30 minutes sans activité.");
        assert_eq!(r.idle.lock().unwrap().last(), Some(&None), "l'avis ne reste pas sur la carte de fin");
        // L'invité : dit avant la fin du partage.
        let (mut w, r, _) = away(guest(ShareRole::Player));
        let f = w.on_share_beat(ShareBeat { end: Some(ShareEnd::Idle), idle: ended, ..beat(ShareRole::Player) }).expect("fin");
        w.finish(Some(f.text.clone()));
        assert!(f.text.contains("30 minutes") || i18n::current() == Lang::En && f.text.contains("30 minutes"), "{}", f.text);
        let events = r.events.lock().unwrap().clone();
        assert!(events.iter().any(|e| e.starts_with("inactive Guest Some(30)")), "{events:?}");
        // L'emprunteur : l'ordinateur est rendu.
        let (mut w, r, _) = away(borrower());
        let f = w.on_lend_beat(crate::lend::LendBeat { end: Some(crate::lend::LendEnd::Idle), idle: ended, ..Default::default() }).expect("fin").expect("raison");
        w.finish(Some(f.text.clone()));
        let events = r.events.lock().unwrap().clone();
        assert!(events.iter().any(|e| e.starts_with("inactive Borrower Some(30) L'ordinateur a été rendu à ")), "{events:?}");
        // Sans la durée (réponse perdue, Kyber coupé d'abord), la raison reste la bonne.
        let (mut w, _, _) = away(guest(ShareRole::Spectator));
        assert_eq!(w.share_ended(ShareEnd::Idle).text, t("idle.ended_guest_soon", &[]));
    }

    fn beat(role: ShareRole) -> ShareBeat {
        ShareBeat { role, token: Some("jwt-2".into()), expires: Some(120), display: Some(ShareDisplay { id: 7, width: 1920, height: 1080, refresh: 60, hdr: false }), image: None, end: None, recording: None, idle: None }
    }

    const ALL_HOST_ONLY: [HostOnly; 12] = [
        HostOnly::Prepare,
        HostOnly::Heartbeat,
        HostOnly::Foreground,
        HostOnly::Adapt,
        HostOnly::Replan,
        HostOnly::RestoreMode,
        HostOnly::Bitrate,
        HostOnly::Fallback,
        HostOnly::StationRestart,
        HostOnly::End,
        HostOnly::PickDisplay,
        HostOnly::Settings,
    ];

    #[test]
    fn un_invite_ne_change_jamais_l_ordinateur() {
        let (mut w, recorder) = guest(ShareRole::PlayerKbm);
        let port = w.params.console_port;
        w.console = Some(Arc::new(Console::guest("127.0.0.1", port, None)));
        assert!(w.plan.is_empty() && w.station_single, "jamais de plan multi-écrans");
        assert!(w.wanted_plan(&two_screens(1)).is_empty());
        let mode = Mode { width: 3840, height: 2160, refresh: 120 };
        // Chaque appel qui change l'ordinateur, appelé directement…
        assert!(w.prepare().is_ok());
        w.spawn_heartbeat(1);
        w.spawn_foreground();
        w.adapt(mode);
        w.replan(true);
        w.start_restore_mode();
        w.apply_bitrate();
        w.request_keyframe();
        assert!(!w.degrade(), "ni débit réduit ni 4:2:0");
        assert!(!w.restart_wanted(&Failure::no_image("pas d'image".into())), "jamais de dernier recours");
        assert!(w.last_resort(Failure::kyber("Kyber muet".into())).is_some());
        assert!(!w.adapting && w.pending_replan.is_none() && !w.mode_restoring);
        // … et demandé par l'app pendant la session.
        let before = w.params.settings.profile;
        for m in [
            Msg::Settings(StreamSettings::for_profile(crate::profile::Profile::Max, crate::profile::Capabilities::default())),
            Msg::PickDisplay(3),
            Msg::SetMode(mode),
            Msg::RestoreMode,
            Msg::BitrateCap(Some(5_000_000)),
            Msg::KeyframeNeeded,
            Msg::Stop,
        ] {
            w.tx.send(m).unwrap();
        }
        assert!(w.event_loop().is_none());
        assert_eq!((w.params.settings.profile, w.picked), (before, None), "profil et écran inchangés");
        // Le départ : `share_leave`, jamais `end`, et pas de rapport.
        assert!(w.release(false).is_none());
        let refused = w.refused.lock().unwrap().clone();
        for a in ALL_HOST_ONLY {
            assert!(refused.contains(&a), "{a:?} doit être fermé pour un invité");
        }
        assert!(recorder.events.lock().unwrap().iter().all(|e| !e.contains("Preparing")), "rien de préparé");
        // Une session d'hôte : tout est permis, rien n'est noté.
        let (host, _) = worker(crate::profile::Profile::Jeu, two_screens(0));
        for a in ALL_HOST_ONLY {
            assert!(host.host_only(a), "{a:?}");
        }
        assert!(host.refused.lock().unwrap().is_empty());
    }

    #[test]
    fn l_ecran_du_partage() {
        let list = [display(3, 0, 0, 3840, 2160), display(7, 3840, 0, 1920, 1080), display(9, 0, 0, 0, 0)];
        assert_eq!(share_display(7, &list).map(|d| d.id), Some(7), "celui que donne la Station");
        assert_eq!(share_display(5, &list), None, "deux écrans, aucun n'est le bon : pas de devinette");
        assert_eq!(share_display(5, &list[1..]).map(|d| d.id), Some(7), "le seul écran que Kyber laisse à l'invité");
        assert_eq!(share_display(9, &list[2..]), None, "écran 0 × 0");
        // Absent de la liste : attendu, puis la session échoue avec la raison.
        let (mut w, _) = guest(ShareRole::Spectator);
        w.displays = list[..1].to_vec();
        w.displays.push(display(4, 0, 2160, 1920, 1080));
        w.choose_display(false);
        assert!(w.wait_until.is_some(), "attendu 6 s");
        w.choose_display(true);
        match w.rx.try_recv() {
            Ok(Msg::Fail(f)) => assert_eq!(f.text, t("share.display_missing", &[])),
            _ => panic!("la session devait échouer"),
        }
    }

    #[test]
    fn droits_selon_le_role() {
        let (mut w, recorder) = guest(ShareRole::Spectator);
        assert_eq!(w.focus.rights(), InputRights::NONE);
        assert!(!w.wants_input(), "un spectateur n'a aucune chaîne d'entrées");
        assert!(!w.input_clipboard(), "jamais le presse-papiers");
        // Devenu joueur pendant l'image : droits, avis, image relancée avec les entrées.
        w.streaming = Some(display(7, 0, 0, 1920, 1080));
        w.stream_input = false;
        assert!(w.on_share_beat(beat(ShareRole::Player)).is_none());
        assert_eq!(w.focus.rights(), ShareRole::Player.rights());
        assert!(w.wants_input());
        assert!(w.streaming.is_none() && w.start_at.is_some(), "image relancée pour ouvrir les entrées");
        // La chaîne de l'image suivante prend les droits ; clavier et souris donnés sans relance.
        let (chain, _) = input_chain();
        w.focus.attach_input(&chain);
        assert_eq!(chain.rights(), ShareRole::Player.rights());
        w.streaming = Some(display(7, 0, 0, 1920, 1080));
        w.stream_input = true;
        w.start_at = None;
        assert!(w.on_share_beat(beat(ShareRole::PlayerKbm)).is_none());
        assert_eq!(chain.rights(), ShareRole::PlayerKbm.rights());
        assert!(w.streaming.is_some() && w.start_at.is_none(), "pas de relance");
        // Redevenu spectateur : la chaîne reste, sans droits.
        assert!(w.on_share_beat(beat(ShareRole::Spectator)).is_none());
        assert_eq!(chain.rights(), InputRights::NONE);
        assert!(w.streaming.is_some() && w.start_at.is_none());
        // Même rôle : rien de nouveau.
        assert!(w.on_share_beat(beat(ShareRole::Spectator)).is_none());
        assert_eq!(
            *recorder.roles.lock().unwrap(),
            [
                (ShareRole::Player, Some(ShareRole::Spectator)),
                (ShareRole::PlayerKbm, Some(ShareRole::Player)),
                (ShareRole::Spectator, Some(ShareRole::PlayerKbm))
            ]
        );
        // Un hôte : une chaîne, tous les droits, le presse-papiers s'il est réglé.
        let (mut host, _) = worker(crate::profile::Profile::Jeu, two_screens(0));
        host.params.clipboard = true;
        assert!(host.wants_input() && host.input_clipboard());
        assert_eq!(host.focus.rights(), InputRights::ALL);
    }

    /// PyroWave : le débit automatique en pause, et « Passer en HEVC »
    /// proposé une fois quand le réseau sature.
    #[cfg(feature = "pyrowave")]
    #[test]
    fn debit_automatique_en_pause_en_pyrowave() {
        let charge = Second { rtt_ms: Some(2.0), lost_packets: 400, bytes: 5_000_000, ..Second::default() };
        let (mut w, rec) = worker(crate::profile::Profile::Jeu, two_screens(0));
        w.params.capabilities = Some(crate::profile::Capabilities { hevc: true, hevc444: true, av1: false, hdr: false, pyrowave: true });
        w.station_pyrowave = true;
        w.params.settings.codec = Codec::PyroWave;
        w.streaming = Some(display(7, 0, 0, 1920, 1080));
        assert!(!w.auto_bitrate());
        let before = w.effective_bitrate();
        assert_eq!(w.stats_target().map(|t| (t.bitrate, t.reason)), Some((before, crate::adaptive::TargetReason::PyroWavePaused)));
        for _ in 0..PYROWAVE_STRAIN - 1 {
            w.adapt_bitrate(&charge);
        }
        assert_eq!(w.effective_bitrate(), before);
        assert!(rec.notices.lock().unwrap().is_empty());
        w.adapt_bitrate(&charge);
        assert_eq!(*rec.notices.lock().unwrap(), vec![Notice::PyroWaveStrained]);
        // Une fois par session.
        for _ in 0..PYROWAVE_STRAIN * 2 {
            w.adapt_bitrate(&charge);
        }
        assert_eq!(rec.notices.lock().unwrap().len(), 1);
        // Passé en HEVC : le débit automatique reprend.
        w.params.settings.codec = Codec::Hevc;
        assert!(w.auto_bitrate());
    }

    /// Une partie de l'auteur, le 29/12 à 12 h 40 (téléviseur, HEVC 4K, réseau
    /// local, quatre pertes en 95 s) : la part de réparation du journal, seconde
    /// par seconde. Le débit tombait à 15 et 19 Mbit/s pour des images presque
    /// vides. Au pire, chaque part sous 100 % est prise ici pour une vraie perte.
    #[test]
    fn la_reparation_d_une_vraie_partie_ne_coupe_plus_le_debit() {
        let log = [(6, 0.91), (7, 3.64), (11, 3.93), (12, 0.07), (24, 0.72), (44, 0.39), (45, 0.59), (46, 0.44), (47, 0.56), (59, 0.51), (74, 3.07)];
        let (mut w, _) = worker(crate::profile::Profile::Jeu, two_screens(0));
        w.params.settings.profile = None;
        w.params.settings.mbps = 60;
        w.streaming = Some(display(7, 0, 0, 1920, 1080));
        let need = w.effective_bitrate();
        assert_eq!(need, 60_000_000);
        let (mut rates, mut before) = (Vec::new(), Vec::new());
        for t in 0..95 {
            let sent = log.iter().find(|(at, _)| *at == t).map_or(0.04, |(_, r)| *r);
            let aimed = if sent > 1.0 { 0.06 } else { f64::max(sent, 0.06).min(0.5) };
            let feedback = crate::latency::Feedback { datagrams: 6_000, repair_ratio: Some(sent), repair_aimed: Some(aimed), ..Default::default() };
            w.follow_repair(&Second { rtt_ms: Some(2.0), bytes: 7_000_000, feedback: Some(feedback), ..Second::default() });
            rates.push(w.effective_bitrate());
            // La règle d'avant : la part envoyée, telle quelle.
            before.push((f64::from(need) * 1.3 / (1.0 + sent)).min(f64::from(need)) as u32);
        }
        let turns = |r: &[u32]| r.windows(2).filter(|p| p[0].abs_diff(p[1]) >= need / 20).count();
        println!("avant : {:?}\naprès : {:?}", before.iter().map(|b| b / 1_000_000).collect::<Vec<_>>(), rates.iter().map(|b| b / 1_000_000).collect::<Vec<_>>());
        assert!(before.iter().min().unwrap() < &16_000_000 && turns(&before) >= 14, "le journal : {}", turns(&before));
        assert!(rates.iter().min().unwrap() >= &52_000_000, "{}", rates.iter().min().unwrap());
        assert!(rates.windows(2).all(|p| p[0].abs_diff(p[1]) <= 8_000_000), "jamais plus de 8 Mbit/s d'un coup");
        assert_eq!(rates.last(), Some(&need), "et tout revient");
    }

    /// Du direct au relais et retour : l'aller-retour change, le débit reste.
    #[test]
    fn changer_de_chemin_ne_baisse_pas_le_debit() {
        let sec = |rtt: f64| Second { rtt_ms: Some(rtt), bytes: 7_500_000, ..Second::default() };
        // `known` : la session apprend que le chemin a changé.
        let share = |known: bool| {
            let (mut w, _) = worker(crate::profile::Profile::Jeu, two_screens(0));
            w.streaming = Some(display(7, 0, 0, 1920, 1080));
            for _ in 0..12 {
                w.judge_second(&sec(14.0));
            }
            for far in [90.0, 14.0, 90.0] {
                if known {
                    w.adaptive.new_path();
                    w.path_moved = true;
                }
                // La seconde à cheval garde l'aller-retour du chemin quitté.
                w.judge_second(&sec(14.0));
                for _ in 0..10 {
                    w.judge_second(&sec(far));
                }
            }
            w.adaptive.share()
        };
        assert_eq!(share(true), 1.0);
        assert!(share(false) < 0.5, "sans le savoir : {}", share(false));
    }

    #[test]
    fn debit_adaptatif_selon_l_interrupteur() {
        let charge = |rtt: f64| Second { rtt_ms: Some(rtt), bytes: 5_000_000, ..Second::default() };
        // Profil (débit « Auto ») : une file qui monte fait baisser le débit.
        let (mut w, _) = worker(crate::profile::Profile::Jeu, two_screens(0));
        w.streaming = Some(display(7, 0, 0, 1920, 1080));
        let need = w.profile_bitrate();
        for _ in 0..5 {
            w.adapt_bitrate(&charge(2.0));
        }
        assert_eq!(w.effective_bitrate(), need);
        use crate::adaptive::TargetReason;
        assert_eq!(w.stats_target().map(|t| (t.bitrate, t.profile, t.reason)), Some((need, need, TargetReason::Auto)));
        w.adapt_bitrate(&charge(60.0));
        w.adapt_bitrate(&charge(60.0));
        assert!(w.effective_bitrate() < need, "{} < {need}", w.effective_bitrate());
        let lowered = w.effective_bitrate();
        assert_eq!(w.stats_target().map(|t| (t.bitrate, t.profile, t.reason)), Some((lowered, need, TargetReason::Lowered)));
        // Repli (flux allégé) sous le débit baissé : c'est lui qui fixe le débit.
        w.params.recovery.fallback_bitrate = Some(6_000_000);
        w.fallback = 1;
        assert_eq!(w.stats_target().map(|t| (t.bitrate, t.reason)), Some((6_000_000, TargetReason::Fallback)));
        w.fallback = 0;
        // En pause sous un plafond de l'app (fenêtre cachée).
        let before = w.adaptive.share();
        w.bitrate_cap = Some(20_000_000);
        for _ in 0..10 {
            w.adapt_bitrate(&charge(60.0));
        }
        assert_eq!(w.adaptive.share(), before);
        // Le plafond au-dessus du débit baissé ne le fixe pas ; en dessous, si.
        assert_eq!(w.stats_target().map(|t| t.reason), Some(if lowered < 20_000_000 { TargetReason::Lowered } else { TargetReason::AppCapped }));
        w.bitrate_cap = Some(8_000_000);
        assert_eq!(w.stats_target().map(|t| (t.bitrate, t.reason)), Some((8_000_000, TargetReason::AppCapped)));
        // Sans image : rien à montrer.
        w.streaming = None;
        assert_eq!(w.stats_target(), None);
        // Débit réglé à la main, débit adaptatif allumé : il baisse aussi.
        let (mut w, _) = worker(crate::profile::Profile::Jeu, two_screens(0));
        w.params.settings.profile = None;
        w.streaming = Some(display(7, 0, 0, 1920, 1080));
        let hand = w.effective_bitrate();
        for rtt in [2.0, 2.0, 60.0, 60.0, 60.0, 60.0] {
            w.adapt_bitrate(&charge(rtt));
        }
        assert!(w.effective_bitrate() < hand);
        // Débit adaptatif coupé : jamais touché.
        let (mut w, _) = worker(crate::profile::Profile::Jeu, two_screens(0));
        w.params.settings.profile = None;
        w.params.settings.adaptive = false;
        w.streaming = Some(display(7, 0, 0, 1920, 1080));
        let fixed = w.effective_bitrate();
        for rtt in [2.0, 2.0, 60.0, 60.0, 60.0, 60.0] {
            w.adapt_bitrate(&charge(rtt));
        }
        assert_eq!(w.effective_bitrate(), fixed);
        assert_eq!(w.stats_target().map(|t| (t.bitrate, t.reason)), Some((fixed, TargetReason::Manual)));
    }

    #[test]
    fn deux_droits_et_passages_de_role() {
        // Spectateur → clavier et souris seuls : une chaîne d'entrées (sans
        // manettes), donc une image relancée pour l'ouvrir.
        let (mut w, recorder) = guest(ShareRole::Spectator);
        w.streaming = Some(display(7, 0, 0, 1920, 1080));
        w.stream_input = false;
        assert!(w.on_share_beat(beat(ShareRole::Kbm)).is_none());
        assert!(w.wants_input() && w.streaming.is_none() && w.start_at.is_some(), "image relancée");
        assert_eq!(w.focus.rights(), InputRights { gamepads: false, keyboard_mouse: true, clipboard: false });
        // Entre deux rôles qui ont chacun une chaîne : jamais de relance.
        let (chain, host) = input_chain();
        w.focus.attach_input(&chain);
        w.streaming = Some(display(7, 0, 0, 1920, 1080));
        w.stream_input = true;
        w.start_at = None;
        for r in [ShareRole::PlayerKbm, ShareRole::Player, ShareRole::Kbm, ShareRole::PlayerKbm, ShareRole::Kbm] {
            assert!(w.on_share_beat(beat(r)).is_none());
            assert_eq!(chain.rights(), r.rights(), "{r:?}");
            assert!(w.streaming.is_some() && w.start_at.is_none(), "pas de relance vers {r:?}");
        }
        // Le clavier et la souris partent, pas les manettes.
        host.clear();
        chain.key(0x1E, true);
        chain.gamepad_button(0, crate::input::PadButton::A, true);
        assert_eq!(host.received(), ["touche 0x1e appuyée"]);
        // Plus aucun droit : la chaîne reste, sans relance.
        assert!(w.on_share_beat(beat(ShareRole::Spectator)).is_none());
        assert!(w.streaming.is_some() && w.start_at.is_none() && chain.rights() == InputRights::NONE);
        assert_eq!(recorder.roles.lock().unwrap().len(), 7);
    }

    #[test]
    fn fins_par_le_partage() {
        // Arrêté par l'hôte (signe de vie) : la raison de link-ui, avant la fin.
        let (mut w, recorder) = guest(ShareRole::Player);
        let stop = ShareBeat { end: Some(ShareEnd::Stopped), ..beat(ShareRole::Player) };
        let f = w.on_share_beat(stop).expect("fin");
        let text = ShareEnd::Stopped.text(i18n::current(), "Léa");
        assert_eq!((f.text.as_str(), f.cause), (text.as_str(), None), "jamais de dernier recours");
        w.finish(Some(f.text));
        assert_eq!(
            *recorder.events.lock().unwrap(),
            [format!("fin du partage Stopped : {text}"), format!("raison Some({text:?})"), "fin en cours".into(), format!("terminée Some({text:?})")]
        );
        assert_eq!(*recorder.reports.lock().unwrap(), [false], "pas de rapport d'écrans rendus");
        // Retiré : 200 avec la fin, sans jeton (60 s durant) ; fin propre, rien de renouvelé.
        let (mut w, _) = guest(ShareRole::Spectator);
        w.tx.send(Msg::ShareBeat(ShareBeat { role: ShareRole::Spectator, token: None, expires: Some(0), display: None, image: None, end: Some(ShareEnd::Removed), recording: None, idle: None })).unwrap();
        let f = w.event_loop().expect("fin");
        assert_eq!(f.text, ShareEnd::Removed.text(i18n::current(), "Léa"));
        assert_eq!(w.share_end.as_ref().map(|(e, _)| e.clone()), Some(ShareEnd::Removed));
        assert_eq!(w.guest.as_ref().unwrap().joined.kyber.token, "jwt", "jeton inchangé");
        // Ensuite, ou invité inconnu : 404, le partage est fermé.
        let (mut w, _) = guest(ShareRole::Spectator);
        w.tx.send(Msg::ShareGone(ShareEnd::Stopped)).unwrap();
        assert_eq!(w.event_loop().expect("fin").text, ShareEnd::Stopped.text(i18n::current(), "Léa"));
    }

    #[test]
    fn reponses_du_signe_de_vie() {
        let http = |status: u16| Err(ConsoleError::Http { status, message: "x".into() });
        let s = Duration::from_secs;
        assert_eq!(beat_outcome(Ok(beat(ShareRole::Player)), s(0)), BeatOutcome::Reply(beat(ShareRole::Player)));
        assert_eq!(beat_outcome(http(404), s(0)), BeatOutcome::Gone(ShareEnd::Stopped), "invité inconnu : tout de suite");
        // Kyber sans clé de jetons (503), réseau : réessayé, jamais une fin immédiate…
        assert_eq!(beat_outcome(http(503), s(0)), BeatOutcome::Retry);
        assert_eq!(beat_outcome(http(503), s(19)), BeatOutcome::Retry);
        assert_eq!(beat_outcome(Err(ConsoleError::Network("hors ligne".into())), s(10)), BeatOutcome::Retry);
        // … jusqu'aux 20 s après lesquelles la Station a fait sortir l'invité.
        assert_eq!(beat_outcome(http(503), s(20)), BeatOutcome::Lost);
        assert_eq!(beat_outcome(Err(ConsoleError::Network("hors ligne".into())), s(25)), BeatOutcome::Lost);
        assert_eq!(GUEST_BEAT_LIMIT, s(20));
        assert!(!t("share.lost", &[]).is_empty());
    }

    #[test]
    fn nouvel_ecran_du_partage() {
        let (mut w, recorder) = guest(ShareRole::Spectator);
        w.streaming = Some(display(7, 0, 0, 1920, 1080));
        w.displays = vec![display(7, 0, 0, 1920, 1080)];
        // Même écran : rien.
        assert!(w.on_share_beat(beat(ShareRole::Spectator)).is_none());
        assert!(w.streaming.is_some() && !w.share_reconnecting);
        // L'hôte a refait l'écran : reconnexion à Kyber avec le jeton du signe de vie.
        let moved = ShareBeat { display: Some(ShareDisplay { id: 9, width: 2560, height: 1440, refresh: 144, hdr: false }), ..beat(ShareRole::Spectator) };
        assert!(w.on_share_beat(moved).is_none());
        let g = w.guest.as_ref().unwrap();
        assert_eq!((g.joined.display.id, g.joined.kyber.token.as_str()), (9, "jwt-2"));
        assert!(w.streaming.is_none() && w.displays.is_empty() && w.share_reconnecting, "image arrêtée, liste attendue de la nouvelle connexion");
        assert_eq!(w.stream_mode, Mode { width: 2560, height: 1440, refresh: 144 });
        assert_eq!(recorder.modes.lock().unwrap().last(), Some(&(Mode { width: 2560, height: 1440, refresh: 144 }, false)));
        // L'ancienne session de Kyber close par le cœur : pas une coupure.
        assert!(w.on_event(Event::Stopped { reason: StopReason::Requested }).is_none());
        assert!(w.on_event(Event::ControlPlaneConnected { displays: vec![display(9, 0, 0, 2560, 1440)] }).is_none());
        assert!(!w.share_reconnecting);
        assert_eq!(share_display(9, &w.displays).map(|d| d.id), Some(9), "l'image repart sur le nouvel écran");
        assert!(w.share_end.is_none() && recorder.events.lock().unwrap().iter().all(|e| !e.contains("fin du partage")), "pas une fin");
        // Ensuite, un arrêt de Kyber est de nouveau une coupure.
        assert!(w.on_event(Event::Stopped { reason: StopReason::Requested }).is_some());
        // Joueur et nouvel écran ensemble : la reconnexion ouvre aussi les entrées.
        let (mut w, _) = guest(ShareRole::Spectator);
        w.streaming = Some(display(7, 0, 0, 1920, 1080));
        let both = ShareBeat { display: Some(ShareDisplay { id: 4, width: 1920, height: 1080, refresh: 60, hdr: false }), ..beat(ShareRole::Player) };
        assert!(w.on_share_beat(both).is_none());
        assert!(w.share_reconnecting && w.start_at.is_none() && w.wants_input());
    }

    /// Regarder : la session d'un invité venu avec son compte ; « Écran »
    /// change d'écran par un signe de vie ; « {hôte} vous a retiré. ».
    #[test]
    fn regarder_un_ecran_puis_un_autre() {
        let (mut w, _) = guest(ShareRole::Spectator);
        let watch = share::ShareWatch {
            screens: vec![share::WatchScreen { id: 7, index: 1, width: 1920, height: 1080, refresh: 60, primary: true }, share::WatchScreen { id: 9, index: 2, width: 2560, height: 1440, refresh: 144, primary: false }],
            switch: true,
            display: 7,
        };
        w.guest.as_mut().unwrap().joined.watch = Some(watch);
        assert!(w.watching());
        w.watch_display.store(7, Ordering::Relaxed);
        w.streaming = Some(display(7, 0, 0, 1920, 1080));
        // Le même écran : rien n'est demandé.
        w.ask_watch_screen(7);
        // La réponse de la Station (comme un signe de vie) : reconnexion sur l'écran 9.
        let moved = ShareBeat { display: Some(ShareDisplay { id: 9, width: 2560, height: 1440, refresh: 144, hdr: false }), ..beat(ShareRole::Spectator) };
        assert!(w.on_share_beat(moved).is_none());
        assert_eq!(w.watch_display.load(Ordering::Relaxed), 9);
        assert!(w.share_reconnecting);
        // Retiré par l'hôte : le texte de qui regarde.
        let removed = ShareBeat { end: Some(ShareEnd::Removed), ..beat(ShareRole::Spectator) };
        let f = w.on_share_beat(removed).expect("fin");
        assert_eq!(f.text, ShareEnd::Removed.text_watching(i18n::current(), "Léa"));
        // Un invité venu avec un code : pas d'« Écran », la fin d'un invité.
        let (mut w, _) = guest(ShareRole::Spectator);
        assert!(!w.watching());
        let f = w.on_share_beat(ShareBeat { end: Some(ShareEnd::Removed), ..beat(ShareRole::Spectator) }).expect("fin");
        assert_eq!(f.text, ShareEnd::Removed.text(i18n::current(), "Léa"));
    }

    #[test]
    fn changement_de_qualite_trop_rapproche() {
        use crate::console::QualityRefusal;
        use std::cell::RefCell;
        let image = || own(1280, 720, 30, share::ShareImageReason::Asked);
        let too_soon = || Err(QualityRefusal::TooSoon(Duration::from_secs(1)));
        // Refusé une fois : réessayé après le délai, l'image revient.
        let answers = RefCell::new(vec![Ok(image()), too_soon()]);
        let slept = RefCell::new(Vec::new());
        let got = ask_quality(|| answers.borrow_mut().pop().unwrap(), |d| slept.borrow_mut().push(d), || true);
        assert_eq!((got, slept.into_inner()), (Some(image()), vec![Duration::from_secs(1)]));
        // Une autre qualité demandée pendant l'attente : celle-ci n'est pas réessayée.
        let calls = RefCell::new(0);
        let got = ask_quality(
            || {
                *calls.borrow_mut() += 1;
                too_soon()
            },
            |_| {},
            || false,
        );
        assert_eq!((got, calls.into_inner()), (None, 1));
        // Encore trop tôt : une seule reprise, rien rendu à l'app.
        let calls = RefCell::new(0);
        let got = ask_quality(
            || {
                *calls.borrow_mut() += 1;
                too_soon()
            },
            |_| {},
            || true,
        );
        assert_eq!((got, calls.into_inner()), (None, 2));
        // Un autre échec : pas de reprise.
        let calls = RefCell::new(0);
        let got = ask_quality(
            || {
                *calls.borrow_mut() += 1;
                Err(QualityRefusal::Failed(ConsoleError::Network("hors ligne".into())))
            },
            |_| {},
            || true,
        );
        assert_eq!((got, calls.into_inner()), (None, 1));
        // Le dernier choix gagne : chaque demande prend son tour.
        let (mut w, _) = guest(ShareRole::Spectator);
        let port = w.params.console_port;
        w.console = Some(Arc::new(Console::guest("127.0.0.1", port, None)));
        w.ask_share_quality(ShareQuality::P2160_60);
        w.ask_share_quality(ShareQuality::P720_30);
        assert_eq!(w.quality_asked.load(Ordering::SeqCst), 2);
    }

    fn relay_route() -> crate::relay::RelayRoute {
        crate::relay::RelayRoute { server: "share.kybernow.app".into(), station: "abcdefghijklmnopqrstuvwxyz".into(), admin_fp: "sha256:ad".into() }
    }

    #[test]
    fn chemin_de_la_session() {
        use crate::relay::RelayMode::{Force, Normal, Off};
        let r = relay_route();
        let probe_ok = || Ok(());
        let never = || -> Result<(), ConsoleError> { panic!("pas d'essai en direct") };
        let pick = |route: &Route, mode, probe: &dyn Fn() -> Result<(), ConsoleError>| choose_route(route, mode, probe).map_err(|f| f.text);
        // Sur le réseau, comme toujours.
        assert_eq!(pick(&Route::Direct, Normal, &never), Ok(None));
        assert_eq!(pick(&Route::Auto(None), Normal, &never), Ok(None), "rien de connu du relais");
        assert_eq!(pick(&Route::Relay(r.clone()), Normal, &never), Ok(Some(r.clone())));
        // Auto : Admin répond en direct (même par une erreur) : en direct.
        assert_eq!(pick(&Route::Auto(Some(r.clone())), Normal, &probe_ok), Ok(None));
        assert_eq!(pick(&Route::Auto(Some(r.clone())), Normal, &|| Err(ConsoleError::Http { status: 401, message: "compte".into() })), Ok(None));
        // Pas de réponse du réseau : par le relais.
        assert_eq!(pick(&Route::Auto(Some(r.clone())), Normal, &|| Err(ConsoleError::Network("délai".into()))), Ok(Some(r.clone())));
        // Empreinte changée : jamais de bascule.
        let changed = pick(&Route::Auto(Some(r.clone())), Normal, &|| Err(ConsoleError::CertificateChanged { seen: "sha256:ff".into() }));
        assert!(changed.is_err_and(|t| t.contains("sha256:ff")));
        // KYBERNOW_RELAY : force (sans essai en direct), off.
        assert_eq!(pick(&Route::Auto(Some(r.clone())), Force, &never), Ok(Some(r.clone())));
        assert_eq!(pick(&Route::Direct, Force, &never), Ok(None), "rien à forcer sans relais connu");
        assert_eq!(pick(&Route::Relay(r.clone()), Off, &never), Ok(None));
        // Par le relais, l'empreinte d'Admin est obligatoire, et la même que celle connue.
        assert!(check_relay_fingerprint(None, &r).is_ok());
        assert!(check_relay_fingerprint(Some("SHA256:AD"), &r).is_ok());
        assert_eq!(check_relay_fingerprint(Some("sha256:bb"), &r).map_err(|f| f.text), Err(t("relay.fingerprint_mismatch", &[])));
        let no_fp = crate::relay::RelayRoute { admin_fp: String::new(), ..r };
        assert_eq!(check_relay_fingerprint(None, &no_fp).map_err(|f| f.text), Err(t("relay.no_fingerprint", &[])));
    }

    #[test]
    fn chemin_dit_a_la_plateforme() {
        // Sur le réseau : « Direct », une fois, sans regarder de nouveau.
        let (mut w, recorder) = worker(crate::profile::Profile::Jeu, two_screens(0));
        let direct = Arc::new(Console::new("192.0.2.1", 9, "u", "p", None));
        assert!(w.open_relay(&direct).is_ok());
        w.announce_route();
        assert_eq!(*recorder.routes.lock().unwrap(), [crate::relay::RouteInfo::direct()]);
        assert!(w.route_check_at.is_none() && w.relay_tunnel.is_none());
        // Kyber sur l'ordinateur, à son port.
        assert_eq!(w.kyber_endpoint(&direct, None, 24812, None).map_err(|f| f.text), Ok(("192.0.2.1".to_string(), 24812)));
        // L'adresse préférée de la Station (Ethernet d'un Mac aussi en Wi-Fi) pour l'image.
        assert_eq!(w.kyber_endpoint(&direct, Some("192.0.2.7"), 24812, None).map_err(|f| f.text), Ok(("192.0.2.7".to_string(), 24812)));
        assert_eq!(w.kyber_endpoint(&direct, Some("192.0.2.1"), 24812, None).map_err(|f| f.text), Ok(("192.0.2.1".to_string(), 24812)));
    }

    #[test]
    fn acces_coupe_et_ordinateur_absent_par_le_relais() {
        use crate::relay::RelayError;
        // Admin, joint par le relais, refuse : « Accès hors de chez vous » coupé.
        let bench = crate::relay::essai::start(Arc::new(|method, path| match (method, path) {
            ("POST", "/api/stream/prepare") => (403, r#"{"error":"L'accès hors de chez vous est coupé dans Admin.","code":"remote_access_off"}"#.into()),
            _ => (404, r#"{"error":"inconnu"}"#.into()),
        }));
        let (mut w, recorder) = worker(crate::profile::Profile::Jeu, two_screens(0));
        w.focus.label().set("PC-ATELIER");
        w.params.route = Route::Relay(bench.route());
        w.params.console_fingerprint = Some(bench.admin_fp.clone());
        w.run();
        let text = RelayError::AccessOff.text(i18n::current(), Some("PC-ATELIER"));
        assert_eq!(*recorder.relay_errors.lock().unwrap(), [(RelayError::AccessOff, text.clone())], "l'erreur typée, avec le nom");
        let events = recorder.events.lock().unwrap().clone();
        let at = events.iter().position(|e| e == "relais access_off").expect("dite à la plateforme");
        assert_eq!(events[at + 1], format!("raison {:?}", Some(&text)), "avant la raison de la fin");
        assert_eq!(events.last(), Some(&format!("terminée {:?}", Some(&text))));
        // L'ordinateur n'est pas chez le relais : « éteint ou en veille ».
        let (w, recorder) = worker(crate::profile::Profile::Jeu, two_screens(0));
        w.focus.label().set("PC-ATELIER");
        let f = w.relay_failure(RelayError::StationOffline);
        assert_eq!((f.text.as_str(), f.cause, f.relay.as_ref()), (RelayError::StationOffline.text(i18n::current(), Some("PC-ATELIER")).as_str(), None, Some(&RelayError::StationOffline)));
        // Une autre erreur d'Admin reste un texte, sans erreur du relais.
        let f = w.console_failure(ConsoleError::Http { status: 500, message: "x".into() });
        assert_eq!(f.relay, None);
        assert!(recorder.relay_errors.lock().unwrap().is_empty());
        // Invité sans nom de session : celui de l'ordinateur que donne le partage.
        let (w, _) = guest(ShareRole::Spectator);
        let computer = w.guest.as_ref().unwrap().joined.computer.clone();
        assert!(!computer.is_empty());
        assert_eq!(w.relay_failure(RelayError::StationOffline).text, RelayError::StationOffline.text(i18n::current(), Some(&computer)));
    }

    #[test]
    fn chemin_en_json_et_invite_venu_par_le_relais() {
        let base = serde_json::json!({
            "console_host": "192.168.1.20", "console_port": 9443, "user": "u", "password": "p",
            "device": { "id": "mac", "name": "Mac", "kind": "mac", "os": "macOS", "app": "test" },
            "mode": { "width": 1920, "height": 1080, "refresh": 60 },
            "settings": { "codec": "hevc", "mbps": 60 }
        });
        let with = |extra: serde_json::Value| {
            let mut v = base.clone();
            v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            SessionParams::from_json(&v.to_string()).map(|(p, _)| p.route)
        };
        let relay = serde_json::to_value(relay_route()).unwrap();
        assert_eq!(with(serde_json::json!({})), Ok(Route::Direct), "comme avant");
        assert_eq!(with(serde_json::json!({ "relay": relay })), Ok(Route::Auto(Some(relay_route()))), "un relais connu : Auto");
        assert_eq!(with(serde_json::json!({ "route": "auto" })), Ok(Route::Auto(None)));
        assert_eq!(with(serde_json::json!({ "route": "relay", "relay": relay })), Ok(Route::Relay(relay_route())));
        assert_eq!(with(serde_json::json!({ "route": "direct", "relay": relay })), Ok(Route::Direct));
        assert!(with(serde_json::json!({ "route": "relay" })).is_err());
        assert!(with(serde_json::json!({ "route": "ailleurs" })).is_err());
        // Un invité venu par le relais y reste : la route voyage avec `joined`.
        let mut j = joined(ShareRole::Spectator, Some("hevc"), Some("sha256:kk"));
        j.route = Some(relay_route());
        let (w, _) = guest_with(j, crate::profile::Capabilities::default());
        assert_eq!(w.params.route, Route::Relay(relay_route()));
    }

    #[test]
    fn kyber_coupe_avant_le_signe_de_vie() {
        assert_eq!(share_gone(404), Some(ShareEnd::Stopped), "unknown_guest : partage fermé, ou retrait ancien");
        for status in [401, 403, 429, 500, 503] {
            assert_eq!(share_gone(status), None, "{status}");
        }
        // Station injoignable : la raison de Kyber reste, sans attendre.
        let (mut w, _) = guest(ShareRole::Spectator);
        let port = w.params.console_port;
        w.console = Some(Arc::new(Console::guest("127.0.0.1", port, None)));
        let start = Instant::now();
        let f = w.share_reason(Failure::kyber("session interrompue".into()));
        assert_eq!(f.text, "session interrompue");
        assert!(start.elapsed() < Duration::from_secs(4));
        // Déjà finie par le partage : rien à demander.
        w.share_end = Some((ShareEnd::Removed, "retiré".into()));
        assert_eq!(w.share_reason(Failure::kyber("autre".into())).text, "autre");
    }

    #[test]
    fn format_lisible_au_lieu_de_refuser() {
        // Sans l'empreinte de Kyber, `open_guest` s'arrête juste après le
        // choix du format : on y lit ce qui serait demandé à Kyber.
        let pick = |codec: &str, yuv444: bool, caps: crate::profile::Capabilities| {
            let mut j = joined(ShareRole::Spectator, Some(codec), None);
            j.yuv444 = yuv444;
            let (mut w, recorder) = guest_with(j, caps);
            let f = w.open_guest().unwrap_err();
            assert_eq!(f.text, t("share.no_kyber_fingerprint", &[]), "jamais de premier contact");
            assert!(w.share_end.is_none() && w.client.is_none());
            assert!(recorder.events.lock().unwrap().iter().all(|e| !e.contains("fin du partage")), "on entre");
            (w.params.settings.codec, w.params.settings.yuv444)
        };
        use crate::profile::{Capabilities, Codec};
        let hevc = Capabilities { hevc: true, hevc444: false, av1: false, hdr: false, pyrowave: false };
        let hevc444 = Capabilities { hevc: true, hevc444: true, av1: false, hdr: false, pyrowave: false };
        let h264 = Capabilities::default();
        assert_eq!(pick("hevc", true, hevc444), (Codec::Hevc, true), "le format de l'hôte, tel quel");
        assert_eq!(pick("hevc", true, hevc), (Codec::Hevc, false), "sans son 4:4:4 : image à part en 4:2:0");
        assert_eq!(pick("av1", false, hevc), (Codec::Hevc, false), "AV1 illisible : un format lisible");
        assert_eq!(pick("hevc", false, h264), (Codec::H264, false), "H.264 sinon");
        assert_eq!(pick("h264", false, hevc444), (Codec::H264, false));
    }

    fn own(width: u32, height: u32, fps: u32, reason: share::ShareImageReason) -> ShareImage {
        ShareImage {
            quality: ShareQuality::P1080_60,
            width: Some(width),
            height: Some(height),
            fps: Some(fps),
            codec: Some("h264".into()),
            follows_host: Some(false),
            reason: Some(reason),
        }
    }

    #[test]
    fn image_de_l_invite() {
        use share::ShareImageReason as R;
        let (mut w, recorder) = guest(ShareRole::Spectator);
        // Sur l'image de l'hôte : images clés espacées, débit à l'hôte.
        assert_eq!(w.keyframe_timing(), (Duration::from_secs(2), Duration::from_secs(5)));
        w.apply_bitrate();
        assert!(w.refused.lock().unwrap().contains(&HostOnly::Bitrate));
        w.refused.lock().unwrap().clear();
        // Statistiques : pas de débit visé, l'hôte le règle.
        let streaming = w.streaming.take();
        w.streaming = Some(display(7, 0, 0, 1920, 1080));
        assert_eq!(w.stats_target(), None);
        w.streaming = streaming;
        // Son image à part : annoncée sans avis, débit et images clés à lui.
        let mut b = beat(ShareRole::Spectator);
        b.image = Some(own(1920, 1080, 60, R::Asked));
        assert!(w.on_share_beat(b.clone()).is_none());
        assert!(w.own_image());
        assert_eq!(w.keyframe_timing(), (Duration::from_millis(300), Duration::from_secs(5)));
        w.apply_bitrate();
        assert!(w.refused.lock().unwrap().is_empty(), "son image à part : il en règle le débit");
        assert_eq!(w.profile_bitrate(), w.params.settings.bitrate(1920, 1080, 60), "le débit de son image");
        // La même image : rien de nouveau.
        assert!(w.on_share_beat(b).is_none());
        // En retard : un cran plus bas, avec l'avis ; plus d'image à part : l'image ouverte, avec l'autre avis.
        w.share_image_changed(own(1280, 720, 30, R::Lag));
        w.share_image_changed(own(1280, 720, 30, R::Limit));
        // Comme l'hôte : rien à dire.
        w.share_image_changed(ShareImage { follows_host: Some(true), ..own(3840, 2160, 120, R::Capped) });
        let images = recorder.images.lock().unwrap().clone();
        let lang = i18n::current();
        assert_eq!(
            images.iter().map(|(i, p, n)| (i.height, p.as_ref().and_then(|p| p.height), n.clone())).collect::<Vec<_>>(),
            [
                (Some(1080), None, None),
                (Some(720), Some(1080), Some(i18n::tr(lang, "share.image_lag", &[]))),
                (Some(720), Some(720), Some(i18n::tr(lang, "share.image_limit", &[("quality", "720p · 30 Hz")]))),
                (Some(2160), Some(720), None)
            ]
        );
        assert!(!w.own_image());
        // Une image à sa mesure ne change pas l'écran de l'ordinateur (repère de la souris).
        w.streaming = Some(display(7, 0, 0, 3840, 2160));
        w.host_size = (3840, 2160);
        w.decoded(3840, 2160);
        w.decoded(1280, 720);
        assert_eq!(w.host_size, (3840, 2160));
        // Qualité choisie : demandée à la Station, l'image revient par le fil de session.
        w.tx.send(Msg::ShareQuality(ShareQuality::P720_30)).unwrap();
        w.tx.send(Msg::ShareImage(own(1280, 720, 30, R::Asked))).unwrap();
        w.tx.send(Msg::Stop).unwrap();
        assert!(w.event_loop().is_none());
        assert_eq!(recorder.images.lock().unwrap().last().map(|(i, _, _)| (i.height, i.reason)), Some((Some(720), Some(R::Asked))));
        // Pas encore su (tout à `null`) : compté comme l'image de l'hôte, sans avis.
        w.share_image_changed(ShareImage { quality: ShareQuality::Auto, ..ShareImage::default() });
        assert!(!w.own_image());
        assert_eq!(w.keyframe_timing(), (Duration::from_secs(2), Duration::from_secs(5)));
        assert_eq!(recorder.images.lock().unwrap().last().map(|(_, _, n)| n.clone()), Some(None));
        // Un hôte : rien à demander, images clés et relance comme toujours.
        let (mut host, _) = worker(crate::profile::Profile::Jeu, two_screens(0));
        host.ask_share_quality(ShareQuality::Host);
        assert_eq!(host.keyframe_timing(), (Duration::from_millis(300), Duration::from_millis(1500)));
    }

    #[test]
    fn les_invites_de_l_hote() {
        let (mut w, recorder) = worker(crate::profile::Profile::Jeu, two_screens(0));
        let share: ShareState = serde_json::from_value(serde_json::json!({
            "open": true, "code": "123456", "guests": [{ "id": "g1", "name": "Léa", "app": "ios", "role": "spectator", "since": 1 }]
        }))
        .unwrap();
        let with = |s: Option<ShareState>| HeartbeatReply { share: s, ..HeartbeatReply::default() };
        assert!(w.on_beat(with(None)).is_none());
        assert!(recorder.guests.lock().unwrap().is_empty(), "pas de partage, rien de nouveau");
        w.on_beat(with(Some(share.clone())));
        w.on_beat(with(Some(share.clone())));
        let mut two = share.clone();
        two.guests.push(ShareGuest { id: "g2".into(), name: "Tom".into(), role: ShareRole::Player, ..ShareGuest::default() });
        w.on_beat(with(Some(two)));
        w.on_beat(with(None));
        assert_eq!(*recorder.guests.lock().unwrap(), [Some(1), Some(2), None], "à chaque changement seulement");
    }

    #[test]
    fn parametres_en_json() {
        let host = r#"{"console_host":"192.168.1.20","console_port":9443,"user":"u","password":"p","console_fingerprint":"",
            "device":{"id":"mac","name":"Mac","kind":"mac","os":"macOS","app":"test"},"mode":{"width":3840,"height":2160,"refresh":120},
            "settings":{"profile":"bureau","codec":"hevc","yuv444":true,"mbps":90,"reliable":true},
            "screens":{"list":[{"x":0,"y":0,"width":1920,"height":1080,"pixel_width":3840,"pixel_height":2160,"refresh":120,"primary":true}]}}"#;
        // « Manette vue par les jeux » vaut dès le départ, avant toute manette ;
        // sans elle, l'ancien réglage ; clé d'une app plus récente : « Auto ».
        use crate::input::PadView;
        for (said, xbox, view) in [
            (r#""pad_view":"dualsense","#, true, PadView::DualSense),
            (r#""pad_view":"xbox","#, false, PadView::Xbox),
            (r#""pad_view":"asis","#, true, PadView::AsIs),
            (r#""pad_view":"plus tard","#, false, PadView::Auto),
            ("", true, PadView::Xbox),
            ("", false, PadView::AsIs),
        ] {
            let json = host.replacen('{', &format!(r#"{{{said}"gamepad_xbox360":{xbox},"#), 1);
            let (params, _) = SessionParams::from_json(&json).unwrap();
            let (tx, rx) = mpsc::channel();
            let off = || Arc::new(AtomicBool::new(false));
            let w = Worker::new(params, None, Arc::new(Recorder::default()), tx, rx, Arc::new(LatencyTracker::new()), off(), off(), FocusState::new());
            assert_eq!(w.pads.choice().view, view, "{said}{xbox}");
        }
        let (p, screens) = SessionParams::from_json(host).unwrap();
        assert!(!p.is_guest() && p.virtual_display && p.clipboard && p.recovery.restart_station);
        assert_eq!((p.mode.width, p.console_fingerprint.clone()), (3840, None), "empreinte vide : aucune");
        assert_eq!(p.settings.profile, Some(crate::profile::Profile::Bureau));
        assert_eq!(screens.map(|s| s.list.len()), Some(1));
        assert!(SessionParams::from_json(&host.replace(r#""mode":{"width":3840,"height":2160,"refresh":120},"#, "")).is_err(), "un hôte donne son mode");
        // Un invité : ni compte ni mode, l'écran du partage.
        let guest_json = serde_json::json!({
            "console_host": "192.168.1.20", "console_port": 9443, "console_fingerprint": "sha256:ad",
            "device": { "id": "tv", "name": "Salon", "kind": "webos", "os": "webOS", "app": "test" },
            "settings": { "codec": "hevc", "mbps": 60 },
            "guest": { "joined": serde_json::to_value(joined(ShareRole::Player, Some("hevc"), Some("sha256:kk"))).unwrap(), "capabilities": { "hevc": true } }
        });
        let (p, screens) = SessionParams::from_json(&guest_json.to_string()).unwrap();
        assert!(p.is_guest() && screens.is_none());
        assert_eq!(p.mode, Mode { width: 1920, height: 1080, refresh: 60 });
        assert!(p.user.is_empty() && p.password.is_empty());
        let SessionRole::Guest(g) = &p.role else { panic!() };
        assert_eq!((g.joined.role, g.joined.display.id, g.capabilities.hevc), (ShareRole::Player, 7, true));
        // Le `auto` mesuré à `join` arrive avec `joined` : la session le renverra avec « Auto ».
        let mut j = joined(ShareRole::Player, Some("hevc"), Some("sha256:kk"));
        j.auto = Some(share::ShareAuto { width: 2556, height: 1179, fps: 60, codecs: vec!["h264".into()], yuv444: false });
        let mut with_auto = guest_json.clone();
        with_auto["guest"]["joined"] = serde_json::to_value(&j).unwrap();
        let (p, _) = SessionParams::from_json(&with_auto.to_string()).unwrap();
        let SessionRole::Guest(g) = &p.role else { panic!() };
        assert_eq!(g.joined.auto.as_ref().map(|a| (a.width, a.fps)), Some((2556, 60)));
        // Les paramètres d'un invité d'après la Station trouvée.
        let (w, _) = guest(ShareRole::Spectator);
        assert_eq!((w.params.console_host.as_str(), w.params.console_fingerprint.as_deref()), ("127.0.0.1", Some("sha256:ad")));
        assert!(!w.params.virtual_display && w.params.user.is_empty());
        assert_eq!(w.params.mode, Mode { width: 1920, height: 1080, refresh: 60 });
    }

    #[test]
    fn image_montree_avant_une_remise_a_zero() {
        let l = LatencyTracker::new();
        assert!(!l.any_displayed());
        l.displayed(1, crate::latency::now_micros());
        l.reset();
        assert!(l.any_displayed(), "la session a eu ses premières images");
    }

    #[test]
    fn annuler_coupe_l_appel_de_la_mise_en_route() {
        let (mut w, _) = worker(crate::profile::Profile::Bureau, two_screens(0));
        let tx = w.tx.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            let _ = tx.send(Msg::Stop);
        });
        let started = Instant::now();
        let r = w.step("essai", Duration::from_secs(30), || std::thread::sleep(Duration::from_secs(2)));
        assert_eq!(r, Err(Cut::Cancelled));
        assert!(started.elapsed() < Duration::from_secs(1), "l'attente est coupée tout de suite");
        assert!(w.cancelled && w.inflight.is_some(), "l'appel abandonné est gardé pour la fin");
        // Plus rien ne part ensuite.
        assert_eq!(w.step("suivant", Duration::from_secs(30), || 1), Err(Cut::Cancelled));
    }

    #[test]
    fn appel_sans_reponse_abandonne_dans_son_delai() {
        let (mut w, _) = worker(crate::profile::Profile::Bureau, two_screens(0));
        let started = Instant::now();
        let r = w.step("essai", Duration::from_millis(100), || std::thread::sleep(Duration::from_secs(2)));
        assert_eq!(r, Err(Cut::Late(0)));
        assert!(started.elapsed() < Duration::from_secs(1));
        assert!(!w.cancelled && w.inflight.is_some());
        let f = w.cut_failure(Cut::Late(45));
        assert!(f.text.contains("45") && f.cause.is_none(), "une raison, jamais de redémarrage de la Station : {}", f.text);
    }

    #[test]
    fn messages_rendus_apres_l_appel() {
        let (mut w, _) = worker(crate::profile::Profile::Bureau, two_screens(0));
        let _ = w.tx.send(Msg::BitrateCap(Some(5)));
        assert_eq!(w.step("essai", Duration::from_secs(5), || 7), Ok(7));
        assert!(matches!(w.rx.try_recv(), Ok(Msg::BitrateCap(Some(5)))), "rendu au canal après l'appel");
        assert!(w.rx.try_recv().is_err());
    }

    /// COEUR-13 : une préparation lancée en session (adaptation, écrans,
    /// retour du mode) encore en vol : la fin dite à Admin l'attend, sur un
    /// fil à part, au lieu de la précéder.
    #[test]
    fn fin_apres_les_preparations_en_vol() {
        let (mut w, _) = worker(crate::profile::Profile::Bureau, two_screens(0));
        // Port fermé : l'appel de fin échoue vite, s'il est fait.
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        w.console = Some(Arc::new(Console::new("127.0.0.1", closed, "u", "p", None)));
        let done = Arc::new(AtomicBool::new(false));
        let d = done.clone();
        w.spawn_prepare(move || {
            std::thread::sleep(Duration::from_millis(300));
            d.store(true, Ordering::SeqCst);
        });
        assert_eq!(w.prepares.len(), 1);
        let started = Instant::now();
        assert!(w.release(false).is_none(), "fin différée, sans rapport");
        assert!(started.elapsed() < Duration::from_millis(250), "la session n'attend pas la préparation");
        assert!(!done.load(Ordering::SeqCst));
        assert!(w.prepares.is_empty());
        // Préparation finie : la fin est dite tout de suite (échec de réseau ici).
        let (mut w, _) = worker(crate::profile::Profile::Bureau, two_screens(0));
        w.console = Some(Arc::new(Console::new("127.0.0.1", closed, "u", "p", None)));
        w.spawn_prepare(|| {});
        std::thread::sleep(Duration::from_millis(50));
        assert!(w.release(false).is_some(), "rien en vol : la fin est dite par la session");
    }

    /// Admin accepte la connexion et ne répond jamais : « Annuler » finit la
    /// session tout de suite, sans échec, et la fin ne l'attend pas.
    #[test]
    fn annuler_pendant_une_preparation_sans_reponse() {
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = silent.local_addr().unwrap().port();
        let held = Arc::new(Mutex::new(Vec::new()));
        let h = held.clone();
        std::thread::spawn(move || {
            for c in silent.incoming().flatten() {
                h.lock().unwrap().push(c);
            }
        });
        let (mut w, rec) = worker(crate::profile::Profile::Bureau, two_screens(0));
        w.params.console_host = "127.0.0.1".into();
        w.params.console_port = port;
        let tx = w.tx.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            let _ = tx.send(Msg::Stop);
        });
        let started = Instant::now();
        assert!(w.attempt().is_none(), "une annulation n'est pas un échec");
        w.finish(None);
        assert!(started.elapsed() < Duration::from_secs(3), "fin en {:?}", started.elapsed());
        let events = rec.events.lock().unwrap().clone();
        assert_eq!(events.first().map(String::as_str), Some("Preparing"));
        assert_eq!(events.last().map(String::as_str), Some("terminée None"));
        assert_eq!(*rec.reports.lock().unwrap(), vec![false], "pas de rapport d'Admin : la fin lui est dite après l'appel abandonné");
    }

    #[test]
    fn fin_en_retard_jamais_dite_a_une_connexion_plus_recente() {
        let admin = "198.51.100.7:9443";
        assert_eq!(last_prepare(admin), 0);
        let first = prepare_started(admin);
        assert_eq!(last_prepare(admin), first);
        let (mut w, _) = worker(crate::profile::Profile::Bureau, two_screens(0));
        w.params.console_host = "198.51.100.7".into();
        w.console = Some(Arc::new(Console::new("198.51.100.7", 9443, "u", "p", None)));
        w.prepare_no = first;
        // Une autre connexion de cet appareil est préparée depuis : la fin n'est pas dite
        // (sinon Admin, ici injoignable, serait appelé et rendrait un rapport).
        prepare_started(admin);
        assert!(w.release(false).is_none());
        assert_eq!(last_prepare("198.51.100.8:9443"), 0, "chaque ordinateur compte à part");
    }
}
