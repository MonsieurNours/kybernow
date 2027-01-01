//! Le relais vu du cœur (docs/relais.md) : un tunnel vers une Station, qui
//! expose Admin et Kyber sur la boucle locale de l'appareil (`127.0.0.1`, en
//! TCP et en UDP sur le même numéro pour Kyber) ; Admin y est épinglé sur
//! son empreinte, Kyber sur la sienne, jamais de premier contact. kyclient
//! et `ureq` y passent sans rien savoir du relais.
//!
//! - [`open`] : un tunnel par (relais, Station), gardé dans un cache et fermé
//!   30 s après son dernier usage ([`RelayTunnel`] tenu, flux en cours) ;
//! - [`lookup`] : la Station d'un code de partage chez un relais ;
//! - [`presence`] : quelles Stations sont joignables par le relais (accueil) ;
//! - [`RouteInfo`] : le chemin d'une session, pour la puce « Par le relais »
//!   et la ligne « Chemin » des statistiques ;
//! - [`RelayTunnel::console_addr`] : un port d'une console PlayStation que
//!   voit la Station, sur la boucle locale (docs/relais.md, « Consoles PlayStation »).
//!
//! Le tunnel (`kybernow-tunnel`) est tokio : le cœur tient son propre
//! runtime, deux fils (`kybernow-relais`), créé au premier usage.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::future::Future;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::console::{Answer, ConsoleError};
use crate::direct::{Miss, Pilot, Road};
use crate::i18n::{self, Lang, tr};

pub use kybernow_tunnel::lookup::CodeLookup;
pub use kybernow_tunnel::{DEFAULT_RELAY, RelayAddr, Transport, TunnelError};

use kybernow_tunnel::direct::{DirectError, Offer};
use kybernow_tunnel::direct::link::Way as DirectWay;
use kybernow_tunnel::{ClientConfig, ConsoleTarget, LocalListener, Tunnel as KyTunnel};

/// Un tunnel sans usage depuis ce délai est fermé.
pub const IDLE_CLOSE: Duration = Duration::from_secs(30);
/// La Station est attendue chez le relais au plus ce temps à l'ouverture.
pub const STATION_WAIT: Duration = Duration::from_secs(3);

// MARK: - Où passer

/// Une Station par le relais : `server` (le relais, `share.kybernow.app`,
/// `hôte:port` ou `hôte:port#sha256:…` ; sans port, le 443), `station` (son identifiant chez le relais, 26
/// caractères), `admin_fp` (l'empreinte d'Admin, obligatoire : jamais de
/// premier contact par le relais).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RelayRoute {
    pub server: String,
    pub station: String,
    pub admin_fp: String,
}

impl RelayRoute {
    /// L'adresse du relais, et une route complète (identifiant de Station
    /// valable, empreinte d'Admin donnée).
    pub fn relay_addr(&self) -> Result<RelayAddr, RelayError> {
        if !kybernow_tunnel::id::is_station_id(&self.station) {
            return Err(RelayError::Bad(format!("identifiant de Station illisible : {}", self.station)));
        }
        if self.admin_fp.trim().is_empty() {
            return Err(RelayError::Bad("empreinte d'Admin absente".into()));
        }
        self.server.parse::<RelayAddr>().map_err(|e| RelayError::Bad(e.to_string()))
    }
}

/// `info.relay` (Station 0.8.0 et suivantes, relais réglé) : à garder pour
/// chaque ordinateur.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayInfo {
    /// Le relais de la Station (`share.kybernow.app`, ou `hôte:port`).
    #[serde(default)]
    pub server: String,
    /// Son identifiant chez le relais.
    #[serde(default)]
    pub id: String,
    /// « Accès hors de chez vous » actif dans Admin.
    #[serde(default)]
    pub remote_access: bool,
}

impl RelayInfo {
    /// La route de cette Station par son relais, Admin épinglé sur
    /// `admin_fp` (celle que l'app garde pour l'ordinateur). `None` sans
    /// relais ni identifiant, ou sans empreinte.
    /// Le relais sous sa forme normale ([`normalize`]).
    pub fn route(&self, admin_fp: &str) -> Option<RelayRoute> {
        let route = RelayRoute { server: self.server.clone(), station: self.id.clone(), admin_fp: admin_fp.trim().to_string() };
        let relay = route.relay_addr().ok()?;
        Some(RelayRoute { server: relay.to_string(), ..route })
    }
}

impl crate::account::AccountComputer {
    /// La route de cet ordinateur d'un compte KyberNow par le relais du
    /// compte, Admin épinglé sur l'empreinte vérifiée ; `None` tant que le
    /// relais ne l'a pas donnée (Station jamais vue connectée).
    pub fn route(&self) -> Option<RelayRoute> {
        let admin_fp = self.admin_fp.as_deref().filter(|f| !f.trim().is_empty())?;
        let route = RelayRoute { server: self.relay.clone(), station: self.station.clone(), admin_fp: admin_fp.trim().to_string() };
        route.relay_addr().ok()?;
        Some(route)
    }
}

/// Une adresse de relais sous sa forme normale : nom en minuscules, sans
/// schéma, sans port quand c'est le 443 (`share.kybernow.app`), avec lui
/// sinon (`relais.exemple.org:9443`), empreinte épinglée gardée. `None` si
/// elle ne se lit pas. Deux relais sont le même si leurs formes normales
/// sont égales.
pub fn normalize(addr: &str) -> Option<String> {
    addr.parse::<RelayAddr>().ok().map(|a| a.to_string())
}

/// Délai d'une réponse d'Admin sur le réseau avant de passer par le relais
/// (session d'un compte, prêt, « Regarder », « Rejoindre » : une seule
/// valeur, COEUR-39).
pub const DIRECT_PROBE: Duration = Duration::from_millis(1500);

/// Le chemin pris vers une Station ([`choose`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// Sur le réseau, à l'adresse que l'app connaît.
    Direct,
    /// Par le relais, de bout en bout.
    Relay,
}

/// « Le réseau en 1,5 s, sinon le relais » (COEUR-39), la même règle pour la
/// session, le prêt et « Regarder » :
///
/// - sans relais connu (`relay` faux), ou `KYBERNOW_RELAY=off` : le réseau,
///   toujours ;
/// - sans adresse sur le réseau (`direct` faux : Station connue par le
///   relais seulement), ou `KYBERNOW_RELAY=force` : le relais ;
/// - sinon `probe` (Admin sur le réseau, en [`DIRECT_PROBE`]) : une réponse,
///   même un refus, garde le réseau ; un certificat changé ou un compte qui
///   ne donne pas de jeton s'arrêtent là (le relais n'y changerait rien, et
///   un ordinateur réinstallé doit être confirmé sur l'appareil) ; pas de
///   réponse : le relais.
pub fn choose(mode: RelayMode, direct: bool, relay: bool, probe: impl FnOnce() -> Result<(), ConsoleError>) -> Result<Way, ConsoleError> {
    if !relay || mode == RelayMode::Off {
        return Ok(Way::Direct);
    }
    if !direct || mode == RelayMode::Force {
        return Ok(Way::Relay);
    }
    match probe() {
        Ok(()) | Err(ConsoleError::Http { .. }) => Ok(Way::Direct),
        Err(e @ (ConsoleError::CertificateChanged { .. } | ConsoleError::Account(_))) => Err(e),
        Err(e) => {
            log::info!("ordinateur sans réponse sur le réseau ({}) : par le relais", e.text(Lang::Fr));
            Ok(Way::Relay)
        }
    }
}

/// `KYBERNOW_RELAY` : `force` (toujours par le relais, pour essayer à la
/// maison), `off` (jamais), sinon le choix de la session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelayMode {
    Normal,
    Force,
    Off,
}

impl RelayMode {
    pub fn current() -> Self {
        Self::from_env(std::env::var("KYBERNOW_RELAY").ok().as_deref())
    }

    pub fn from_env(value: Option<&str>) -> Self {
        match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("force") => Self::Force,
            Some("off") => Self::Off,
            _ => Self::Normal,
        }
    }

    /// Pour les ponts : 0 normal, 1 toujours le relais, 2 jamais.
    pub fn code(self) -> i32 {
        match self {
            Self::Normal => 0,
            Self::Force => 1,
            Self::Off => 2,
        }
    }
}

// MARK: - Erreurs

/// Pourquoi le relais ne sert pas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelayError {
    /// « Le relais ne répond pas. »
    Unreachable(String),
    /// L'ordinateur n'est pas connecté au relais (éteint, en veille).
    StationOffline,
    /// Le relais refuse (trop de connexions, banni, version).
    Refused(String),
    /// Trop de recherches de code (429) ; `seconds` : l'attente.
    TooMany { seconds: Option<u64> },
    /// Route ou adresse illisible.
    Bad(String),
    /// Admin, joint par le relais, refuse : « Accès hors de chez vous » est
    /// coupé (403 `remote_access_off`).
    AccessOff,
    /// Relais à appareils approuvés : cet appareil attend l'accord du gestionnaire ; son code
    /// (vide pour un appareil sans clé : une app d'avant).
    ApprovalPending(String),
    /// Le gestionnaire du relais a refusé cet appareil ; son code.
    ApprovalDenied(String),
}

/// Le texte de fin d'une session (ou d'un appel) par le relais, avec le nom de
/// l'ordinateur (docs/link-ui.md, « Hors de chez vous ») : quand le cœur a
/// donné une erreur du relais (`relay`, `Platform::on_relay_error`), c'est
/// elle qui choisit le texte, jamais celui d'Admin ; sans elle, la raison de
/// la fin (`reason`) telle quelle ; une fin sans raison n'en a pas.
pub fn session_end_text(relay: Option<&RelayError>, reason: Option<String>, name: &str) -> Option<String> {
    match (relay, reason) {
        (Some(e), Some(_)) => Some(e.text(crate::i18n::current(), Some(name))),
        (_, reason) => reason,
    }
}

impl RelayError {
    /// Le texte à montrer (docs/link-ui.md, « Hors de chez vous ») ; `name` :
    /// le nom de l'ordinateur quand on le connaît.
    pub fn text(&self, lang: Lang, name: Option<&str>) -> String {
        match (self, name.filter(|n| !n.trim().is_empty())) {
            (Self::Unreachable(_), _) => tr(lang, "relay.unreachable", &[]),
            (Self::StationOffline, Some(n)) => tr(lang, "relay.offline_named", &[("name", n)]),
            (Self::StationOffline, None) => tr(lang, "relay.offline", &[]),
            (Self::Refused(why), _) => tr(lang, "relay.refused", &[("reason", why)]),
            (Self::TooMany { .. }, _) => tr(lang, "share.too_many", &[]),
            (Self::Bad(why), _) => tr(lang, "relay.bad", &[("reason", why)]),
            (Self::AccessOff, Some(n)) => tr(lang, "relay.access_off_named", &[("name", n)]),
            (Self::AccessOff, None) => tr(lang, "relay.access_off", &[]),
            (Self::ApprovalPending(code), _) if code.is_empty() => tr(lang, "relay.approval_update", &[]),
            (Self::ApprovalPending(code), _) => tr(lang, "relay.approval_pending", &[("code", code)]),
            (Self::ApprovalDenied(_), _) => tr(lang, "relay.approval_denied", &[]),
        }
    }

    /// Nom stable pour les ponts : `unreachable`, `station_offline`,
    /// `access_off`, `refused`, `too_many`, `bad`.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Unreachable(_) => "unreachable",
            Self::StationOffline => "station_offline",
            Self::AccessOff => "access_off",
            Self::Refused(_) => "refused",
            Self::TooMany { .. } => "too_many",
            Self::Bad(_) => "bad",
            Self::ApprovalPending(_) => "approval_pending",
            Self::ApprovalDenied(_) => "approval_denied",
        }
    }

    /// Le code des ponts (C, JNI) : 31 ordinateur absent du relais
    /// ([`Self::StationOffline`]), 32 accès coupé dans Admin
    /// ([`Self::AccessOff`]), 30 pour le reste (relais muet, refus du
    /// relais, adresse illisible).
    pub fn code(&self) -> i32 {
        match self {
            Self::StationOffline => CODE_STATION_OFFLINE,
            Self::AccessOff => CODE_ACCESS_OFF,
            _ => CODE_UNREACHABLE,
        }
    }

    /// L'erreur d'un code des ponts (pour en avoir le texte, avec le nom de
    /// l'ordinateur) ; `None` pour un autre code.
    pub fn from_code(code: i32) -> Option<Self> {
        match code {
            CODE_UNREACHABLE => Some(Self::Unreachable(String::new())),
            CODE_STATION_OFFLINE => Some(Self::StationOffline),
            CODE_ACCESS_OFF => Some(Self::AccessOff),
            _ => None,
        }
    }
}

/// Codes des ponts : relais muet (et le reste des erreurs du relais).
pub const CODE_UNREACHABLE: i32 = 30;
/// Codes des ponts : l'ordinateur n'est pas chez le relais (éteint, en veille).
pub const CODE_STATION_OFFLINE: i32 = 31;
/// Codes des ponts : « Accès hors de chez vous » coupé dans Admin.
pub const CODE_ACCESS_OFF: i32 = 32;

impl std::fmt::Display for RelayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text(i18n::current(), None))
    }
}

impl std::error::Error for RelayError {}

impl From<TunnelError> for RelayError {
    fn from(e: TunnelError) -> Self {
        match e {
            TunnelError::StationOffline => Self::StationOffline,
            TunnelError::Refused(kybernow_tunnel::msg::ErrorCode::ApprovalPending, code) => Self::ApprovalPending(code.unwrap_or_default()),
            TunnelError::Refused(kybernow_tunnel::msg::ErrorCode::ApprovalDenied, code) => Self::ApprovalDenied(code.unwrap_or_default()),
            TunnelError::Refused(code, _) => Self::Refused(code.as_str().to_string()),
            other => Self::Unreachable(other.to_string()),
        }
    }
}

// MARK: - Chemin d'une session

/// Par où passe une session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteTransport {
    /// Sur le réseau, sans relais.
    #[default]
    Direct,
    /// Par le relais, en QUIC.
    Relay,
    /// Par le relais, repli TCP (l'UDP ne passe pas) : bon pour regarder,
    /// moins pour jouer.
    RelayTcp,
    /// Hors de chez soi, d'un appareil à l'autre (docs/connexion-directe.md).
    DirectAway,
}

impl RouteTransport {
    /// Pour les ponts : 0 sur le réseau, 1 relais, 2 relais en TCP, 3 en
    /// direct hors de chez soi.
    pub fn code(self) -> i32 {
        match self {
            Self::Direct => 0,
            Self::Relay => 1,
            Self::RelayTcp => 2,
            Self::DirectAway => 3,
        }
    }

    /// D'après [`Self::code`] ; un code inconnu : le réseau.
    pub fn from_code(code: i32) -> Self {
        match code {
            1 => Self::Relay,
            2 => Self::RelayTcp,
            3 => Self::DirectAway,
            _ => Self::Direct,
        }
    }

    /// La ligne « Chemin » des statistiques : « Direct », « Par le relais »,
    /// « Par le relais (TCP) », « Connexion directe ».
    pub fn label(self, lang: Lang) -> String {
        match self {
            Self::Direct => tr(lang, "relay.path_direct", &[]),
            Self::Relay => tr(lang, "relay.path_relay", &[]),
            Self::RelayTcp => tr(lang, "relay.path_relay_tcp", &[]),
            Self::DirectAway => tr(lang, "relay.path_direct_away", &[]),
        }
    }
}

/// Le chemin d'une session ([`crate::session::Platform::on_route`]) : puce
/// « Par le relais », ligne « Chemin » des statistiques, `route` de la
/// « Dernière session ».
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RouteInfo {
    pub transport: RouteTransport,
    /// Le relais (`share.kybernow.app`), par le relais.
    #[serde(default)]
    pub relay: Option<String>,
    /// Aller-retour appareil ↔ relais, en millisecondes.
    #[serde(default)]
    pub rtt_client: Option<f64>,
    /// Aller-retour relais ↔ Station, en millisecondes.
    #[serde(default)]
    pub rtt_station: Option<f64>,
    /// En direct hors de chez soi : l'aller-retour appareil ↔ Station, en
    /// millisecondes (les deux autres restent ceux du relais, prêt à reprendre).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rtt_direct: Option<f64>,
}

impl RouteInfo {
    pub fn direct() -> Self {
        Self::default()
    }

    /// Hors de chez soi, par le tunnel : le relais, ou en direct à sa place.
    /// Les règles de « chez vous » (redémarrer, PyroWave, profil Auto) ne
    /// valent pas ; le libellé du chemin dit lequel ([`RouteTransport::label`]).
    pub fn via_relay(&self) -> bool {
        self.transport != RouteTransport::Direct
    }

    /// Les mesures arrondies (0,5 ms) : un changement visible seulement.
    pub(crate) fn rounded(&self) -> Self {
        let r = |v: Option<f64>| v.map(|v| (v * 2.0).round() / 2.0);
        Self { rtt_client: r(self.rtt_client), rtt_station: r(self.rtt_station), rtt_direct: r(self.rtt_direct), ..self.clone() }
    }
}

// MARK: - Runtime

/// Attend `fut` sur l'exécuteur du relais. Depuis un fil d'un autre exécuteur tokio (une commande
/// `async` de Tauri dans l'app Windows, qui fait tourner son corps bloquant sur un fil de son
/// exécuteur), `Runtime::block_on` y paniquerait (« Cannot start a runtime from within a
/// runtime » : signalé le 02/12/2026, test du profil Auto d'un ordinateur joint par le relais) :
/// l'attente se fait alors depuis un fil à part.
fn block_on<F>(fut: F) -> F::Output
where
    F: std::future::Future + Send,
    F::Output: Send,
{
    if tokio::runtime::Handle::try_current().is_err() {
        return runtime().block_on(fut);
    }
    std::thread::scope(|s| match s.spawn(|| runtime().block_on(fut)).join() {
        Ok(out) => out,
        Err(panic) => std::panic::resume_unwind(panic),
    })
}

fn runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("kybernow-relais")
            .enable_all()
            .build()
            .expect("runtime du relais")
    })
}

// MARK: - Tunnels

struct Entry {
    tunnel: KyTunnel,
    admin: LocalListener,
    /// Points d'écoute vers Kyber, un par porteur (`holder`), tant qu'on les tient.
    kyber: Mutex<HashMap<Option<String>, Weak<LocalListener>>>,
    /// Points d'écoute vers les consoles, par (identifiant, port).
    consoles: Mutex<HashMap<(String, u16), LocalListener>>,
    route: RelayRoute,
    /// La connexion directe, tant qu'une session la tient.
    pilot: Mutex<Weak<Pilot>>,
}

impl Drop for Entry {
    fn drop(&mut self) {
        self.tunnel.close();
    }
}

struct Cached {
    entry: Arc<Entry>,
    /// Sans usage depuis cet instant (`None` : en usage au dernier passage).
    idle_since: Option<Instant>,
}

// MARK: - Relais à appareils approuvés

/// La clé de cet appareil (sa graine de 32 octets, créée par [`new_device_seed`] et gardée par
/// l'app dans le trousseau du système) et son nom (« PC de l'accueil ») : le `hello` de chaque
/// tunnel en porte la preuve, pour un relais à appareils approuvés (docs/relais-prive-et-sso.md,
/// 3). À régler au démarrage de l'app ; faux si la graine ne se lit pas.
pub fn set_device_key(seed: &[u8], name: &str) -> bool {
    kybernow_tunnel::device::set_local(seed, name)
}

/// Une graine de clé d'appareil, à garder par l'app.
pub fn new_device_seed() -> [u8; 32] {
    kybernow_tunnel::device::DeviceKey::new_seed()
}

/// Pour les ponts : une graine nouvelle en hexadécimal (64 signes), à garder par l'app.
pub fn new_device_seed_hex() -> String {
    kybernow_tunnel::id::hex(&new_device_seed())
}

/// Pour les ponts : [`set_device_key`] d'après la graine en hexadécimal.
pub fn set_device_key_hex(seed_hex: &str, name: &str) -> bool {
    let s = seed_hex.trim();
    if s.len() != 64 || !s.is_ascii() {
        return false;
    }
    let bytes: Option<Vec<u8>> = (0..32).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()).collect();
    bytes.is_some_and(|b| set_device_key(&b, name))
}

/// Le code de cet appareil (« KQ7M-4XPA »), une fois sa clé réglée.
pub fn device_code() -> Option<String> {
    kybernow_tunnel::device::local_code()
}

/// Les codes de partage des invités, par Station : un relais à appareils approuvés laisse passer
/// l'invité qui présente un code actif de la Station qu'il vise.
fn share_codes() -> &'static Mutex<HashMap<String, String>> {
    static CODES: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    CODES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Retient le code qui a fait entrer cet appareil chez cette Station (invité d'un partage).
pub fn remember_share_code(station: &str, code: &str) {
    let code: String = code.chars().filter(char::is_ascii_digit).collect();
    if !code.is_empty() {
        share_codes().lock().unwrap().insert(station.to_string(), code);
    }
}

/// Les tunnels ouverts, par (relais, Station).
fn cache() -> &'static Mutex<HashMap<(String, String), Cached>> {
    static CACHE: OnceLock<Mutex<HashMap<(String, String), Cached>>> = OnceLock::new();
    CACHE.get_or_init(|| {
        // Le ménage : toutes les 5 s, un tunnel sans usage depuis 30 s est fermé.
        runtime().spawn(async {
            loop {
                tokio::time::sleep(Duration::from_secs(5)).await;
                sweep(Instant::now());
            }
        });
        Mutex::new(HashMap::new())
    })
}

fn sweep(now: Instant) {
    let mut c = cache().lock().unwrap();
    c.retain(|key, cached| {
        // En usage : un RelayTunnel tenu (autre que le cache), ou des flux en cours.
        let used = Arc::strong_count(&cached.entry) > 1 || cached.entry.tunnel.active() > 0;
        if used {
            cached.idle_since = None;
            return true;
        }
        let since = *cached.idle_since.get_or_insert(now);
        let keep = now.duration_since(since) < IDLE_CLOSE;
        if !keep {
            log::info!("relais : tunnel vers {} fermé (sans usage depuis {} s)", key.1, IDLE_CLOSE.as_secs());
        }
        keep
    });
}

/// Un tunnel ouvert vers une Station : Admin sur `127.0.0.1:A`, Kyber sur
/// `127.0.0.1:L` (TCP et UDP). Il reste ouvert tant qu'on le tient (et 30 s
/// après), partagé entre la console et la session de la même Station.
#[derive(Clone)]
pub struct RelayTunnel(Arc<Entry>);

/// Le nom du contrat (docs/relais.md) : `relay::Tunnel::open(&RelayRoute)`.
pub type Tunnel = RelayTunnel;

impl std::fmt::Debug for RelayTunnel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RelayTunnel({} → {}, Admin {})", self.0.route.server, self.0.route.station, self.0.admin.port())
    }
}

impl RelayTunnel {
    /// [`open`] : le tunnel vers cette Station (du cache, ou neuf).
    pub fn open(route: &RelayRoute) -> Result<RelayTunnel, RelayError> {
        open(route)
    }

    /// Le chemin en ce moment (puce, ligne « Chemin ») : [`Self::route_info`].
    pub fn stats(&self) -> RouteInfo {
        self.route_info()
    }

    pub fn route(&self) -> &RelayRoute {
        &self.0.route
    }

    /// Admin de la Station, sur la boucle locale : à donner à la console
    /// (épinglée sur `route().admin_fp`).
    pub fn admin_addr(&self) -> SocketAddr {
        self.0.admin.addr()
    }

    /// Kyber de la Station, sur la boucle locale (TCP et UDP, même numéro), à
    /// la place de `port` (celui que donne Admin : `prepare.kyber_port`,
    /// `share_join.kyber.port`) dans la configuration de kyclient. `holder` : le
    /// nom que la Station donne aux flux de cette session, avec l'accès à Kyber ;
    /// deux sessions vers la même Station (un écran en plus, la sienne) ont chacune
    /// leur point d'écoute. Il se ferme quand plus personne ne le tient.
    pub fn kyber(&self, port: u16, holder: Option<String>) -> Result<Arc<LocalListener>, RelayError> {
        let mut kyber = self.0.kyber.lock().unwrap();
        kyber.retain(|_, l| l.strong_count() > 0);
        if let Some(l) = kyber.get(&holder).and_then(Weak::upgrade) {
            return Ok(l);
        }
        let (tunnel, wanted) = (self.0.tunnel.clone(), holder.clone());
        let listener = Arc::new(block_on(async move { tunnel.listen_kyber(wanted).await }).map_err(|e| RelayError::Unreachable(e.to_string()))?);
        log::info!("relais : Kyber de la Station (port {port}) sur {}", listener.addr());
        kyber.insert(holder, Arc::downgrade(&listener));
        Ok(listener)
    }

    /// Un port d'une console PlayStation que voit la Station (`host_id`, son
    /// identifiant ; `port`, le vrai port : 9295, 9296, 9302, 987, 997), sur
    /// la boucle locale, TCP et UDP sur le même numéro, comme Kyber. La
    /// Station n'accepte que ses consoles et ces ports, pour un client qui
    /// donne signe de vie (`Console::consoles_beat`).
    pub fn console_addr(&self, host_id: &str, port: u16) -> Result<SocketAddr, RelayError> {
        let host_id = host_id.trim().to_ascii_uppercase();
        let mut consoles = self.0.consoles.lock().unwrap();
        if let Some(l) = consoles.get(&(host_id.clone(), port)) {
            return Ok(l.addr());
        }
        let (tunnel, target) = (self.0.tunnel.clone(), ConsoleTarget::new(host_id.clone(), port));
        let listener = block_on(async move { tunnel.listen_console(target).await }).map_err(|e| RelayError::Unreachable(e.to_string()))?;
        log::info!("relais : port {port} de la console sur {}", listener.addr());
        let addr = listener.addr();
        consoles.insert((host_id, port), listener);
        Ok(addr)
    }

    pub(crate) fn in_direct(&self) -> bool {
        self.0.tunnel.direct_way() == Some(DirectWay::Direct)
    }

    /// Le chemin en ce moment : relais en QUIC ou en TCP, allers-retours.
    pub fn route_info(&self) -> RouteInfo {
        let s = self.0.tunnel.stats();
        let direct = self.in_direct();
        RouteInfo {
            transport: match s.transport {
                _ if direct => RouteTransport::DirectAway,
                Some(Transport::Tcp) => RouteTransport::RelayTcp,
                _ => RouteTransport::Relay,
            },
            rtt_direct: self.0.tunnel.direct_round_trips().and_then(|(_, d)| d).filter(|_| direct).map(|d| d.as_secs_f64() * 1000.0),
            relay: Some(self.0.route.server.clone()),
            rtt_client: s.rtt_client.map(|d| d.as_secs_f64() * 1000.0),
            rtt_station: s.rtt_station.map(|d| d.as_secs_f64() * 1000.0),
        }
    }

    /// La Station est là : chez le relais, ou au bout du chemin direct
    /// pendant que le relais redémarre.
    pub fn station_online(&self) -> bool {
        self.0.tunnel.station_online() || self.in_direct()
    }

    /// Limite les paquets de Kyber à ce qui tient sur les deux chemins : à
    /// demander avant de joindre Kyber (docs/connexion-directe.md).
    pub fn cap_packets(&self) {
        self.0.tunnel.cap_packets();
    }

    /// La connexion directe de ce tunnel, à tenir tant que la session (ou la
    /// partie) dure ; `console` : Admin par ce tunnel ; `on` : le réglage de
    /// l'ordinateur sur cet appareil. Un seul pilote par tunnel.
    pub fn direct(&self, console: Arc<crate::console::Console>, on: bool, allowed: crate::direct::Allowed) -> Arc<Pilot> {
        let mut slot = self.0.pilot.lock().unwrap();
        if let Some(p) = slot.upgrade() {
            p.set(on);
            p.allow(allowed);
            return p;
        }
        let road = Arc::new(TunnelRoad { tunnel: self.0.tunnel.clone(), console });
        let _in = runtime().enter();
        let p = Arc::new(Pilot::standard(road, on, allowed));
        *slot = Arc::downgrade(&p);
        p
    }
}

/// Ce que signe la clé de l'appareil pour demander le direct.
const DIRECT_CONTEXT: &str = "kn-direct/1";

/// Ce que le pilote conduit : le vrai tunnel, et Admin au bout.
struct TunnelRoad {
    tunnel: KyTunnel,
    console: Arc<crate::console::Console>,
}

impl Road for TunnelRoad {
    fn connect(&self, kbps: u32) -> std::pin::Pin<Box<dyn Future<Output = Result<(), Miss>> + Send + '_>> {
        Box::pin(async move {
            let ask = self.tunnel.direct_ask().await.map_err(|_| Miss::Impossible)?;
            let console = self.console.clone();
            let offer = tokio::task::spawn_blocking(move || {
                let body = serde_json::to_value(&ask).map_err(|_| Miss::Impossible)?;
                match console.signed_call(DIRECT_CONTEXT, "POST", "api/stream/direct", Some(&body), Duration::from_secs(6)) {
                    Ok(Answer::Ok(r)) => r.into_json::<Offer>().map_err(|_| Miss::Impossible),
                    Ok(Answer::Refused(r)) => Err(match (r.status, r.body.get("code").and_then(|c| c.as_str())) {
                        (404 | 405, _) | (403, Some("direct_off" | "bad_proof")) => Miss::NotAllowed,
                        (403, _) => Miss::Later,
                        (429, _) => Miss::Busy,
                        _ => Miss::Impossible,
                    }),
                    // Une Station d'avant ne donne pas de défi.
                    Err(ConsoleError::Http { status: 404 | 405, .. }) => Err(Miss::NotAllowed),
                    Err(_) => Err(Miss::Later),
                }
            })
            .await
            .map_err(|_| Miss::Impossible)??;
            match self.tunnel.direct_connect(&offer, kbps).await {
                Ok(_) => Ok(()),
                Err(DirectError::NotBetter) => Err(Miss::NotWorth),
                Err(DirectError::Refused | DirectError::Closed) => Err(Miss::Later),
                Err(DirectError::NoAddress | DirectError::NoPath) => Err(Miss::Impossible),
            }
        })
    }

    fn leave(&self) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(self.tunnel.direct_leave())
    }

    fn cut(&self) {
        self.tunnel.direct_cut();
    }

    fn up(&self) -> bool {
        self.tunnel.direct_way().is_some_and(|w| w == DirectWay::Direct)
    }

    fn address(&self) -> Option<std::net::IpAddr> {
        self.tunnel.observed().and_then(|o| *o.borrow()).map(|a| a.ip())
    }
}

/// Le tunnel vers cette Station par ce relais : celui du cache s'il est
/// ouvert, sinon un neuf (relais joint, puis la Station attendue 3 s).
/// Bloquant ; à appeler hors du fil de l'interface. `RelayError::StationOffline`
/// si la Station n'est pas chez le relais (le tunnel reste en cache, prêt
/// pour l'essai suivant).
pub fn open(route: &RelayRoute) -> Result<RelayTunnel, RelayError> {
    open_with(route, None)
}

/// [`open`] avec d'autres autorités que celles du web (essais).
pub(crate) fn open_with(route: &RelayRoute, roots: Option<Arc<rustls::RootCertStore>>) -> Result<RelayTunnel, RelayError> {
    let relay = route.relay_addr()?;
    // La route gardée porte le relais sous sa forme normale (chemin, journaux).
    let route = &RelayRoute { server: relay.to_string(), ..route.clone() };
    let key = (relay.to_string(), route.station.clone());
    let cached = cache().lock().unwrap().get(&key).map(|c| c.entry.clone());
    let entry = match cached {
        Some(e) if e.route.admin_fp == route.admin_fp => e,
        _ => {
            let station = route.station.clone();
            let mut cfg = ClientConfig::new(relay.clone(), station.clone());
            cfg.roots = roots;
            cfg.force_tcp = std::env::var("KYBERNOW_RELAY_TCP").is_ok_and(|v| v == "1");
            cfg.version = Some(format!("KyberNow Link {}", env!("CARGO_PKG_VERSION")));
            cfg.share_code = share_codes().lock().unwrap().get(&station).cloned();
            let (tunnel, admin) = block_on(async move {
                let tunnel = KyTunnel::open(cfg).await?;
                let admin = tunnel.listen_admin().await.map_err(|e| TunnelError::Io(e.to_string()))?;
                Ok::<_, TunnelError>((tunnel, admin))
            })?;
            let entry = Arc::new(Entry { tunnel, admin, kyber: Mutex::new(HashMap::new()), consoles: Mutex::new(HashMap::new()), route: route.clone(), pilot: Mutex::new(Weak::new()) });
            // Un autre fil a pu ouvrir le même tunnel pendant ce temps : le
            // sien est gardé, celui-ci fermé (un seul tunnel par Station et
            // par relais, COEUR-25).
            let mut cache = cache().lock().unwrap();
            match cache.get(&key) {
                Some(c) if c.entry.route.admin_fp == route.admin_fp => {
                    log::info!("relais {relay} : tunnel vers {station} déjà ouvert par un autre appel, le doublon est fermé");
                    c.entry.clone()
                }
                _ => {
                    log::info!("relais {relay} : tunnel vers {station} ({}), Admin sur {}", entry.tunnel.client_id(), entry.admin.addr());
                    cache.insert(key, Cached { entry: entry.clone(), idle_since: None });
                    entry
                }
            }
        }
    };
    let handle = RelayTunnel(entry);
    if !handle.station_online() {
        let tunnel = handle.0.tunnel.clone();
        if !block_on(async move { tunnel.wait_station(STATION_WAIT).await }) {
            return Err(RelayError::StationOffline);
        }
    }
    Ok(handle)
}

// MARK: - Recherche d'un code, présence

/// Un agent HTTPS par relais (et par délais), gardé : la connexion TLS au
/// relais resservie d'un appel à l'autre (jeton, liste des ordinateurs,
/// attente du code TV toutes les 5 s) au lieu d'être refaite à chaque fois,
/// racines comprises (COEUR-35).
pub(crate) fn relay_agent(relay: &RelayAddr, connect: Duration, timeout: Duration) -> Result<ureq::Agent, String> {
    static AGENTS: std::sync::OnceLock<Mutex<HashMap<String, ureq::Agent>>> = std::sync::OnceLock::new();
    let key = format!("{relay}|{}|{}", connect.as_millis(), timeout.as_millis());
    let agents = AGENTS.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(a) = agents.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return Ok(a.clone());
    }
    let tls = kybernow_tunnel::tls::client_config(relay, None, b"http/1.1", None).map_err(|e| e.to_string())?;
    let agent = ureq::AgentBuilder::new().tls_config(Arc::new(tls)).timeout_connect(connect).timeout(timeout).build();
    agents.lock().unwrap_or_else(|e| e.into_inner()).insert(key, agent.clone());
    Ok(agent)
}

/// La Station d'un code de partage chez ce relais (`GET /v1/codes/{code}`) :
/// `None` si le relais ne le connaît pas. La réponse est vérifiée
/// ([`CodeLookup::verify`] : clé ↔ identifiant, signature de l'empreinte).
/// Bloquant (6 s au plus).
pub fn lookup(relay: &RelayAddr, code: &str) -> Result<Option<CodeLookup>, RelayError> {
    lookup_with(relay, code, None)
}

pub(crate) fn lookup_with(relay: &RelayAddr, code: &str, roots: Option<Arc<rustls::RootCertStore>>) -> Result<Option<CodeLookup>, RelayError> {
    if !kybernow_tunnel::lookup::is_code(code) {
        return Ok(None);
    }
    let (connect, timeout) = (Duration::from_secs(4), Duration::from_secs(6));
    let agent = match roots {
        // Autorités des essais : un agent à part, pas gardé.
        Some(roots) => {
            let tls = kybernow_tunnel::tls::client_config(relay, Some(roots), b"http/1.1", None).map_err(|e| RelayError::Bad(e.to_string()))?;
            ureq::AgentBuilder::new().tls_config(Arc::new(tls)).timeout_connect(connect).timeout(timeout).build()
        }
        None => relay_agent(relay, connect, timeout).map_err(RelayError::Bad)?,
    };
    // `https://share.kybernow.app/v1/codes/…` : sans « :443 ».
    let url = format!("https://{}{}", relay.web_authority(), kybernow_tunnel::lookup::lookup_path(code));
    let r = agent.get(&url).set("Accept-Language", i18n::current().code()).call();
    match r {
        Ok(resp) => {
            let found: CodeLookup = resp.into_json().map_err(|e| RelayError::Unreachable(e.to_string()))?;
            lookup_answer(200, Some(found), None, None)
        }
        Err(ureq::Error::Status(_, resp)) => {
            let r = crate::account::Reply::read(resp);
            lookup_answer(r.status, None, r.body.get("retry_after").and_then(|v| v.as_u64()), r.retry_after)
        }
        Err(e) => Err(RelayError::Unreachable(e.to_string())),
    }
}

/// La réponse de `GET /v1/codes/{code}`.
fn lookup_answer(status: u16, found: Option<CodeLookup>, retry_after: Option<u64>, header: Option<u64>) -> Result<Option<CodeLookup>, RelayError> {
    match status {
        200 => match found {
            Some(f) if f.verify() => Ok(Some(f)),
            Some(_) => {
                log::warn!("relais : réponse de code dont la signature ne tient pas, écartée");
                Ok(None)
            }
            None => Ok(None),
        },
        404 | 400 => Ok(None),
        429 => Err(RelayError::TooMany { seconds: retry_after.or(header) }),
        s => Err(RelayError::Unreachable(format!("HTTP {s}"))),
    }
}

/// Quelles Stations sont joignables par ce relais (16 au plus), sans tunnel
/// (accueil : « Hors de chez vous »). Bloquant.
pub fn presence(relay: &RelayAddr, stations: &[String]) -> Result<Vec<bool>, RelayError> {
    let (relay, stations) = (relay.clone(), stations.to_vec());
    block_on(async move { kybernow_tunnel::client::presence(&relay, None, &stations).await }).map_err(RelayError::from)
}

#[cfg(test)]
mod tests {
    /// Appelé depuis un fil d'un exécuteur tokio (commande `async` de Tauri) : pas de panique.
    #[test]
    fn attente_depuis_un_autre_executeur() {
        let other = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
        let got = other.block_on(async { tokio::spawn(async { super::block_on(async { 41 + 1 }) }).await.unwrap() });
        assert_eq!(got, 42);
        assert_eq!(super::block_on(async { 7 }), 7, "hors de tout exécuteur");
    }

    use super::*;

    /// La forme d'un relais de kybernow-rules (interfaces sans le cœur,
    /// welcome.rs) est celle du tunnel, et son libellé celui des comptes.
    #[test]
    fn texte_de_fin_par_le_relais() {
        crate::i18n::set_current(Lang::Fr);
        let text = |e: RelayError| session_end_text(Some(&e), Some("raison du cœur".into()), "Atelier");
        assert_eq!(text(RelayError::StationOffline).as_deref(), Some("Atelier n'est pas joignable\u{202F}: l'ordinateur est éteint ou en veille."));
        assert_eq!(text(RelayError::AccessOff).as_deref(), Some("Atelier n'est pas joignable hors de chez vous (accès coupé dans Admin)."));
        // Sans erreur du relais : la raison telle quelle ; sans raison : rien.
        assert_eq!(session_end_text(None, Some("Mot de passe refusé".into()), "Atelier").as_deref(), Some("Mot de passe refusé"));
        assert_eq!(session_end_text(Some(&RelayError::AccessOff), None, "Atelier"), None);
    }

    #[test]
    fn forme_du_relais_comme_le_tunnel() {
        let fp = format!("sha256:{}", ["ab"; 32].join(":"));
        let bare_fp = fp.trim_start_matches("sha256:").replace(':', "").to_uppercase();
        let inputs = [
            "share.kybernow.app".to_string(),
            " SHARE.kybernow.app:443 ".into(),
            "https://share.kybernow.app/".into(),
            "relais.exemple.org:9443".into(),
            format!("relais.exemple.org:9443#{fp}"),
            format!("relais.exemple.org#SHA256:{bare_fp}"),
            format!("relais.exemple.org#{bare_fp}"),
            "[2001:db8::1]:8443".into(),
            "[2001:db8::1]".into(),
            "2001:db8::2".into(),
            "[::1]x".into(),
            "relais:0".into(),
            "relais:port".into(),
            "re lais".into(),
            "u@relais".into(),
            "relais#sha256:12".into(),
            String::new(),
        ];
        for i in &inputs {
            assert_eq!(kybernow_rules::relay::normalize(i), normalize(i), "{i:?}");
            // Le libellé : la forme du tunnel sans empreinte ni port 443.
            let web = normalize(i.split('#').next().unwrap_or_default()).map(|n| n.split('#').next().unwrap_or_default().to_string());
            assert_eq!(Some(kybernow_rules::relay::label(i)).filter(|_| web.is_some()), web, "{i:?}");
        }
        assert_eq!(kybernow_rules::relay::DEFAULT_RELAY, DEFAULT_RELAY);
        assert_eq!(kybernow_rules::relay::DEFAULT_PORT, kybernow_tunnel::DEFAULT_PORT);
    }

    /// COEUR-39 : une seule règle « le réseau en 1,5 s, sinon le relais ».
    #[test]
    fn un_seul_choix_du_chemin() {
        use RelayMode::{Force, Normal, Off};
        let never = || -> Result<(), ConsoleError> { panic!("pas d'essai sur le réseau") };
        let net = || Err(ConsoleError::Network("délai".into()));
        assert_eq!(choose(Normal, true, false, never).ok(), Some(Way::Direct), "sans relais");
        assert_eq!(choose(Normal, false, true, never).ok(), Some(Way::Relay), "Station connue par le relais seulement");
        assert_eq!(choose(Normal, true, true, || Ok(())).ok(), Some(Way::Direct));
        assert_eq!(choose(Normal, true, true, || Err(ConsoleError::Http { status: 401, message: String::new() })).ok(), Some(Way::Direct), "un refus est une réponse");
        assert_eq!(choose(Normal, true, true, net).ok(), Some(Way::Relay));
        // Certificat changé, compte sans jeton : l'erreur, jamais le relais.
        assert!(matches!(choose(Normal, true, true, || Err(ConsoleError::CertificateChanged { seen: "sha256:ff".into() })), Err(ConsoleError::CertificateChanged { .. })));
        assert!(matches!(choose(Normal, true, true, || Err(ConsoleError::Account(crate::account::AccountError::SignedOut))), Err(ConsoleError::Account(_))));
        // KYBERNOW_RELAY : off, jamais le relais ; force, sans essai sur le réseau.
        assert_eq!(choose(Off, false, true, never).ok(), Some(Way::Direct));
        assert_eq!(choose(Force, true, true, never).ok(), Some(Way::Relay));
        assert_eq!(choose(Force, true, false, never).ok(), Some(Way::Direct), "rien à forcer sans relais");
    }

    const STATION: &str = "abcdefghijklmnopqrstuvwxyz";

    #[test]
    fn route_d_un_ordinateur_du_compte() {
        use crate::account::AccountComputer;
        let c = AccountComputer { relay: DEFAULT_RELAY.into(), station: STATION.into(), admin_fp: Some(" sha256:aa ".into()), ..Default::default() };
        assert_eq!(c.route(), Some(RelayRoute { server: DEFAULT_RELAY.into(), station: STATION.into(), admin_fp: "sha256:aa".into() }));
        assert_eq!(AccountComputer { admin_fp: None, ..c.clone() }.route(), None, "jamais sans l'empreinte d'Admin");
        assert_eq!(AccountComputer { station: "court".into(), ..c }.route(), None);
    }

    #[test]
    fn routes() {
        let r = RelayRoute { server: DEFAULT_RELAY.into(), station: STATION.into(), admin_fp: "sha256:aa".into() };
        assert_eq!(r.relay_addr().unwrap(), RelayAddr::public());
        assert!(RelayRoute { station: "court".into(), ..r.clone() }.relay_addr().is_err(), "identifiant de 26 caractères");
        assert!(RelayRoute { admin_fp: " ".into(), ..r.clone() }.relay_addr().is_err(), "jamais sans l'empreinte d'Admin");
        assert!(RelayRoute { server: "a b".into(), ..r.clone() }.relay_addr().is_err());
        let pinned = RelayRoute { server: "relais.exemple.org:9443#sha256:AB:AB:AB:AB:AB:AB:AB:AB:AB:AB:AB:AB:AB:AB:AB:AB:AB:AB:AB:AB:AB:AB:AB:AB:AB:AB:AB:AB:AB:AB:AB:AB".into(), ..r.clone() };
        assert_eq!(pinned.relay_addr().unwrap().pin.as_deref(), Some("sha256:ab:ab:ab:ab:ab:ab:ab:ab:ab:ab:ab:ab:ab:ab:ab:ab:ab:ab:ab:ab:ab:ab:ab:ab:ab:ab:ab:ab:ab:ab:ab:ab"), "relais chez soi, épinglé");
        // info.relay : gardé par l'app, route avec l'empreinte d'Admin connue,
        // relais sous sa forme normale (le 443 sans port).
        let info: RelayInfo = serde_json::from_str(r#"{"server":"Share.Kybernow.app:443","id":"abcdefghijklmnopqrstuvwxyz","remote_access":true}"#).unwrap();
        assert!(info.remote_access);
        assert_eq!(info.route("sha256:aa"), Some(r));
        assert_eq!(info.route(""), None);
        assert_eq!(RelayInfo { id: String::new(), ..info.clone() }.route("sha256:aa"), None);
        let other = RelayInfo { server: "relais.exemple.org:9443".into(), ..info };
        assert_eq!(other.route("sha256:aa").unwrap().server, "relais.exemple.org:9443");
    }

    #[test]
    fn adresses_normales() {
        assert_eq!(DEFAULT_RELAY, "share.kybernow.app");
        assert_eq!(RelayAddr::public().port, 443);
        for s in ["share.kybernow.app", "share.kybernow.app:443", "https://share.kybernow.app/", " SHARE.kybernow.app "] {
            assert_eq!(normalize(s).as_deref(), Some("share.kybernow.app"), "{s}");
        }
        assert_eq!(normalize("share.kybernow.app:8443").as_deref(), Some("share.kybernow.app:8443"));
        assert_eq!(normalize("relais.exemple.org:9443").as_deref(), Some("relais.exemple.org:9443"));
        assert_eq!(normalize("[2001:db8::1]:443").as_deref(), Some("[2001:db8::1]"));
        assert_eq!(normalize("a b"), None);
        assert_eq!(normalize(""), None);
    }

    #[test]
    fn mode_d_essai() {
        assert_eq!(RelayMode::from_env(Some("force")), RelayMode::Force);
        assert_eq!(RelayMode::from_env(Some(" OFF ")), RelayMode::Off);
        assert_eq!(RelayMode::from_env(Some("oui")), RelayMode::Normal);
        assert_eq!(RelayMode::from_env(None), RelayMode::Normal);
    }

    #[test]
    fn chemins() {
        let i = RouteInfo { transport: RouteTransport::RelayTcp, relay: Some(DEFAULT_RELAY.into()), rtt_client: Some(12.26), rtt_station: None, rtt_direct: None };
        assert_eq!(
            serde_json::to_value(&i).unwrap(),
            serde_json::json!({ "transport": "relay_tcp", "relay": "share.kybernow.app", "rtt_client": 12.26, "rtt_station": null })
        );
        assert_eq!(i.rounded().rtt_client, Some(12.5));
        assert!(i.via_relay() && !RouteInfo::direct().via_relay());
        assert_eq!(
            [RouteTransport::Direct, RouteTransport::Relay, RouteTransport::RelayTcp].map(|t| t.label(Lang::Fr)),
            ["Direct", "Par le relais", "Par le relais (TCP)"]
        );
        assert_eq!(RouteTransport::RelayTcp.label(Lang::En), "Via the relay (TCP)");
        assert_eq!([RouteTransport::Direct, RouteTransport::Relay, RouteTransport::RelayTcp].map(RouteTransport::code), [0, 1, 2]);
    }

    #[test]
    fn textes_des_refus() {
        assert_eq!(RelayError::Unreachable("x".into()).text(Lang::Fr, None), "Le relais ne répond pas.");
        assert_eq!(RelayError::Unreachable("x".into()).text(Lang::En, None), "The relay is not answering.");
        assert_eq!(RelayError::StationOffline.text(Lang::Fr, Some("PC-ATELIER")), "PC-ATELIER n'est pas joignable : l'ordinateur est éteint ou en veille.");
        assert_eq!(RelayError::StationOffline.text(Lang::En, Some("PC-ATELIER")), "PC-ATELIER cannot be reached: the computer is off or asleep.");
        assert!(RelayError::StationOffline.text(Lang::Fr, None).contains("éteint ou en veille"));
        assert_eq!(RelayError::from(TunnelError::StationOffline), RelayError::StationOffline);
        assert!(matches!(RelayError::from(TunnelError::Timeout), RelayError::Unreachable(_)));
        // Accès coupé dans Admin (docs/link-ui.md, « Hors de chez vous »).
        assert_eq!(RelayError::AccessOff.text(Lang::Fr, Some("PC-ATELIER")), "PC-ATELIER n'est pas joignable hors de chez vous (accès coupé dans Admin).");
        assert_eq!(RelayError::AccessOff.text(Lang::En, Some("PC-ATELIER")), "PC-ATELIER cannot be reached away from home (access turned off in Admin).");
        assert_eq!(RelayError::AccessOff.text(Lang::Fr, None), "L'accès hors de chez vous est coupé dans Admin.");
        assert_eq!(RelayError::AccessOff.text(Lang::En, Some(" ")), "Access away from home is turned off in Admin.");
        // Codes des ponts, et retour au texte avec le nom.
        let codes = [(RelayError::Unreachable("x".into()), 30, "unreachable"), (RelayError::StationOffline, 31, "station_offline"), (RelayError::AccessOff, 32, "access_off")];
        for (e, code, kind) in codes {
            assert_eq!((e.code(), e.kind()), (code, kind));
            assert_eq!(RelayError::from_code(code).map(|r| r.text(Lang::Fr, Some("Atelier"))), Some(e.text(Lang::Fr, Some("Atelier"))));
        }
        assert_eq!((RelayError::Refused("banned".into()).code(), RelayError::TooMany { seconds: None }.code(), RelayError::Bad("x".into()).code()), (30, 30, 30));
        assert_eq!(RelayError::from_code(0), None);
    }

    #[test]
    fn reponses_d_une_recherche() {
        assert_eq!(lookup_answer(404, None, None, None), Ok(None), "code inconnu");
        assert_eq!(lookup_answer(400, None, None, None), Ok(None));
        assert_eq!(lookup_answer(429, None, Some(30), Some(5)), Err(RelayError::TooMany { seconds: Some(30) }));
        assert_eq!(lookup_answer(429, None, None, Some(5)), Err(RelayError::TooMany { seconds: Some(5) }));
        assert!(matches!(lookup_answer(502, None, None, None), Err(RelayError::Unreachable(_))));
        // Une signature qui ne tient pas : écartée.
        let forged = CodeLookup { station: STATION.into(), station_key: "AAAA".into(), admin_fp: "sha256:aa".into(), sig: "AAAA".into(), online: true };
        assert_eq!(lookup_answer(200, Some(forged), None, None), Ok(None));
        // Pas un code : rien à demander.
        assert_eq!(lookup(&RelayAddr::public(), "12ab56"), Ok(None));
    }
}

/// Le relais et Admin sur la boucle locale : un faux relais (QUIC `kn-ctl/1`
/// et `kn-media/1`, et `GET /v1/codes/{code}` en HTTPS sur le même port) qui
/// fait suivre les flux `admin_tls` vers un faux Admin (TLS, quelques
/// routes). Le tunnel est le vrai (`kybernow-tunnel`), la console aussi.
#[cfg(test)]
pub(crate) mod essai {
    use std::sync::Arc;

    use kybernow_tunnel::frame::{read_msg, write_msg};
    use kybernow_tunnel::msg::{Msg, Service, Welcome};
    use kybernow_tunnel::quic::{ALPN_CTL, ALPN_MEDIA};
    use kybernow_tunnel::transport::Conn;
    use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    /// Une réponse du faux Admin à (méthode, chemin) : statut et corps JSON.
    pub(crate) type Route = Arc<dyn Fn(&str, &str) -> (u16, String) + Send + Sync>;

    pub(crate) struct Bench {
        /// `127.0.0.1:P#sha256:…` (relais épinglé : certificat d'essai).
        pub relay: String,
        pub station: String,
        pub admin_fp: String,
        /// Le port du faux Admin, pour le joindre sans le relais.
        pub admin_port: u16,
        /// La réponse de `GET /v1/codes/123456`.
        pub code: super::CodeLookup,
        _rt: tokio::runtime::Runtime,
    }

    fn cert(name: &str) -> (CertificateDer<'static>, Vec<u8>) {
        let key = rcgen::KeyPair::generate().unwrap();
        let c = rcgen::CertificateParams::new(vec![name.into()]).unwrap().self_signed(&key).unwrap();
        (c.der().clone(), key.serialize_der())
    }

    fn server_config(cert: &(CertificateDer<'static>, Vec<u8>), alpn: &[&[u8]]) -> rustls::ServerConfig {
        let mut sc = rustls::ServerConfig::builder_with_provider(kybernow_tunnel::tls::provider())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![cert.0.clone()], PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(cert.1.clone())))
            .unwrap();
        sc.alpn_protocols = alpn.iter().map(|a| a.to_vec()).collect();
        sc
    }

    /// Une requête HTTP/1.1 lue (en-têtes, puis le corps annoncé), une réponse JSON, fermée.
    async fn serve_http<S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin>(mut s: S, route: &Route) {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 4096];
        let head_end = loop {
            let Ok(n) = s.read(&mut chunk).await else { return };
            if n == 0 {
                return;
            }
            buf.extend_from_slice(&chunk[..n]);
            if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break i + 4;
            }
        };
        let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
        let length: usize = head
            .lines()
            .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse().unwrap_or(0)))
            .unwrap_or(0);
        while buf.len() < head_end + length {
            let Ok(n) = s.read(&mut chunk).await else { return };
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
        }
        let mut first = head.lines().next().unwrap_or_default().split_whitespace();
        let (method, path) = (first.next().unwrap_or_default().to_string(), first.next().unwrap_or_default().to_string());
        let (status, body) = route(&method, &path);
        let reply = format!("HTTP/1.1 {status} R\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        let _ = s.write_all(reply.as_bytes()).await;
        let _ = s.shutdown().await;
    }

    /// Une Station d'essai : clé Ed25519, identifiant, signature de `admin_fp`.
    fn station(admin_fp: &str) -> (String, String, String) {
        use base64::Engine;
        use ring::signature::KeyPair;
        let rng = ring::rand::SystemRandom::new();
        let pkcs8 = ring::signature::Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
        let pair = ring::signature::Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
        let mut spki = vec![0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00];
        spki.extend_from_slice(pair.public_key().as_ref());
        let sig = pair.sign(&kybernow_tunnel::lookup::sig_message(admin_fp));
        let b64 = base64::engine::general_purpose::STANDARD;
        (kybernow_tunnel::id::station_id(&spki), b64.encode(&spki), b64.encode(sig.as_ref()))
    }

    /// Le faux relais et le faux Admin ; `admin` répond aux routes d'Admin.
    pub(crate) fn start(admin: Route) -> Bench {
        start_with(admin, Vec::new())
    }

    /// La console que voit la fausse Station (docs/relais.md, « Consoles PlayStation »).
    pub(crate) const CONSOLE: &str = "C0151B2DAE08";

    /// [`start`], et la fausse Station fait suivre les flux vers la console
    /// [`CONSOLE`] : chaque vrai port (9295, 9296, 9302…) vers une adresse de
    /// la boucle locale (`consoles`), en TCP et en UDP. Une autre console :
    /// `console_unknown` ; un autre port : `port_forbidden`.
    pub(crate) fn start_with(admin: Route, consoles: Vec<(u16, std::net::SocketAddr)>) -> Bench {
        start_console(admin, CONSOLE, consoles)
    }

    /// [`start_with`] pour la console `host_id` (une vraie console).
    pub(crate) fn start_console(admin: Route, host_id: &str, consoles: Vec<(u16, std::net::SocketAddr)>) -> Bench {
        let host_id: Arc<String> = Arc::new(host_id.to_ascii_uppercase());
        let consoles: Arc<std::collections::HashMap<u16, std::net::SocketAddr>> = Arc::new(consoles.into_iter().collect());
        let media: Arc<std::sync::Mutex<Option<kybernow_tunnel::transport::MediaSender>>> = Arc::default();
        let flows: Arc<std::sync::Mutex<std::collections::HashMap<u64, Arc<tokio::net::UdpSocket>>>> = Arc::default();
        let _ = rustls::crypto::ring::default_provider().install_default();
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let relay_cert = cert("relay.test");
        let admin_cert = cert("admin.test");
        let relay_fp = super::super::console::fingerprint(&relay_cert.0);
        let admin_fp = super::super::console::fingerprint(&admin_cert.0);
        let (station, station_key, sig) = station(&admin_fp);
        let code = super::CodeLookup { station: station.clone(), station_key, admin_fp: admin_fp.clone(), sig, online: true };
        let lookup_body = serde_json::to_string(&code).unwrap();
        let (endpoint, tcp, admin_port) = rt.block_on(async {
            // Faux Admin.
            let admin_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let admin_port = admin_listener.local_addr().unwrap().port();
            let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(server_config(&admin_cert, &[b"http/1.1"])));
            let route = admin.clone();
            tokio::spawn(async move {
                while let Ok((tcp, _)) = admin_listener.accept().await {
                    let (acceptor, route) = (acceptor.clone(), route.clone());
                    tokio::spawn(async move {
                        if let Ok(tls) = acceptor.accept(tcp).await {
                            serve_http(tls, &route).await;
                        }
                    });
                }
            });
            // Faux relais : QUIC sur UDP P, HTTPS sur TCP P.
            let qsc = quinn::crypto::rustls::QuicServerConfig::try_from(server_config(&relay_cert, &[ALPN_CTL, ALPN_MEDIA])).unwrap();
            // Libre en UDP ne veut pas dire libre en TCP : on tire un autre port
            // tant que les deux ne sont pas à nous.
            let config = quinn::ServerConfig::with_crypto(Arc::new(qsc));
            for _ in 0..50 {
                let endpoint = quinn::Endpoint::server(config.clone(), "127.0.0.1:0".parse().unwrap()).unwrap();
                let port = endpoint.local_addr().unwrap().port();
                if let Ok(tcp) = TcpListener::bind(("127.0.0.1", port)).await {
                    return (endpoint, tcp, admin_port);
                }
            }
            panic!("aucun port libre à la fois en UDP et en TCP")
        });
        let port = endpoint.local_addr().unwrap().port();
        let web_acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(server_config(&relay_cert, &[b"http/1.1"])));
        let web: Route = Arc::new(move |_, path| if path == "/v1/codes/123456" { (200, lookup_body.clone()) } else { (404, r#"{"error":"unknown_code"}"#.into()) });
        rt.spawn(async move {
            while let Ok((tcp, _)) = tcp.accept().await {
                let (acceptor, web) = (web_acceptor.clone(), web.clone());
                tokio::spawn(async move {
                    if let Ok(tls) = acceptor.accept(tcp).await {
                        serve_http(tls, &web).await;
                    }
                });
            }
        });
        rt.spawn(async move {
            while let Some(incoming) = endpoint.accept().await {
                let (consoles, media, flows, host_id) = (consoles.clone(), media.clone(), flows.clone(), host_id.clone());
                tokio::spawn(async move {
                    let Ok(conn) = incoming.await else { return };
                    let alpn = conn.handshake_data().and_then(|h| h.downcast::<quinn::crypto::rustls::HandshakeData>().ok()).and_then(|h| h.protocol);
                    if alpn.as_deref() == Some(ALPN_MEDIA) {
                        // Les paquets de l'app vont au socket de leur flux (vers la console).
                        *media.lock().unwrap() = Some(kybernow_tunnel::transport::MediaSender::quic(conn.clone()));
                        let mut rx = kybernow_tunnel::transport::MediaReceiver::quic(conn.clone());
                        while let Some((flow, payload)) = rx.recv().await {
                            let socket = flows.lock().unwrap().get(&flow).cloned();
                            if let Some(s) = socket {
                                let _ = s.send(&payload).await;
                            }
                        }
                        return;
                    }
                    let conn = Conn::Quic(conn);
                    let Some(mut ctl) = conn.accept().await else { return };
                    let Ok(Some(Msg::Hello(hello))) = read_msg(&mut ctl).await else { return };
                    let id = kybernow_tunnel::id::client_id(hello.token.as_deref().unwrap_or_default());
                    let welcome = Welcome { v: 1, id, relay: "essai".into(), online: Some(true), codes: Vec::new() };
                    if write_msg(&mut ctl, &Msg::Welcome(welcome)).await.is_err() {
                        return;
                    }
                    // Le flux des messages reste ouvert : les flux UDP vers la
                    // console s'y demandent ; les autres flux vont à Admin ou à la console.
                    let (ctl_consoles, ctl_host) = (consoles.clone(), host_id.clone());
                    tokio::spawn(async move {
                        let mut next_flow = 1u64;
                        while let Ok(Some(msg)) = read_msg(&mut ctl).await {
                            let Msg::OpenFlow { req, to, host_id, port, .. } = msg else { continue };
                            let target = kybernow_tunnel::ConsoleTarget::from_fields(to, &host_id, port).ok().flatten();
                            let reply = match target {
                                Some(t) if t.host_id != *ctl_host => Msg::FlowRefused { req, reason: "console_unknown".into() },
                                Some(t) => match ctl_consoles.get(&t.port) {
                                    None => Msg::FlowRefused { req, reason: "port_forbidden".into() },
                                    Some(to) => {
                                        let socket = Arc::new(tokio::net::UdpSocket::bind("0.0.0.0:0").await.unwrap());
                                        socket.connect(to).await.unwrap();
                                        let flow = next_flow;
                                        next_flow += 1;
                                        flows.lock().unwrap().insert(flow, socket.clone());
                                        let media = media.clone();
                                        tokio::spawn(async move {
                                            let mut buf = vec![0u8; 65_536];
                                            while let Ok(n) = socket.recv(&mut buf).await {
                                                let sender = media.lock().unwrap().clone();
                                                if let Some(m) = sender {
                                                    m.send(flow, &buf[..n]);
                                                }
                                            }
                                        });
                                        Msg::FlowReady { req, flow, direct: false }
                                    }
                                },
                                None => Msg::FlowRefused { req, reason: "not_authorized".into() },
                            };
                            if write_msg(&mut ctl, &reply).await.is_err() {
                                return;
                            }
                        }
                    });
                    while let Some(mut s) = conn.accept().await {
                        let (consoles, wanted) = (consoles.clone(), host_id.clone());
                        tokio::spawn(async move {
                            match read_msg(&mut s).await {
                                Ok(Some(Msg::Open { service: Service::AdminTls, .. })) => {
                                    if let Ok(mut admin) = TcpStream::connect(("127.0.0.1", admin_port)).await {
                                        let _ = tokio::io::copy_bidirectional(&mut s, &mut admin).await;
                                    }
                                }
                                Ok(Some(Msg::Open { service: Service::ConsoleTcp, to, host_id, port, .. })) => {
                                    let target = kybernow_tunnel::ConsoleTarget::from_fields(to, &host_id, port).ok().flatten();
                                    let addr = target.filter(|t| t.host_id == *wanted).and_then(|t| consoles.get(&t.port).copied());
                                    if let Some(addr) = addr
                                        && let Ok(mut console) = TcpStream::connect(addr).await
                                    {
                                        let _ = tokio::io::copy_bidirectional(&mut s, &mut console).await;
                                    }
                                }
                                _ => {}
                            }
                        });
                    }
                });
            }
        });
        Bench { relay: format!("127.0.0.1:{port}#{relay_fp}"), station, admin_fp, admin_port, code, _rt: rt }
    }

    impl Bench {
        pub(crate) fn route(&self) -> super::RelayRoute {
            super::RelayRoute { server: self.relay.clone(), station: self.station.clone(), admin_fp: self.admin_fp.clone() }
        }

        pub(crate) fn addr(&self) -> super::RelayAddr {
            self.relay.parse().unwrap()
        }
    }

    #[test]
    fn console_et_code_par_le_relais() {
        let bench = start(Arc::new(|method, path| match (method, path) {
            ("GET", "/api/stream/info") => (200, r#"{"hostname":"PC-RELAIS","relay":{"server":"share.kybernow.app","id":"x","remote_access":true}}"#.into()),
            _ => (404, r#"{"error":"inconnu"}"#.into()),
        }));
        let route = bench.route();
        // Le tunnel : Admin et Kyber sur la boucle locale, partagé par (relais, Station).
        let t = super::open(&route).expect("tunnel");
        assert!(t.admin_addr().ip().is_loopback());
        let again = super::open(&route).unwrap();
        assert_eq!(again.admin_addr(), t.admin_addr(), "un seul tunnel par (relais, Station)");
        let held = t.kyber(24812, None).unwrap();
        let kyber = held.addr();
        assert!(kyber.ip().is_loopback());
        assert_eq!(t.kyber(24812, None).unwrap().addr(), kyber, "un seul point d'écoute par porteur");
        let other = t.kyber(24812, Some("ecran".into())).unwrap();
        assert_ne!(other.addr(), kyber, "un écran en plus a le sien");
        let gone = other.addr();
        drop(other);
        t.kyber(24812, None).unwrap();
        assert_eq!(t.0.kyber.lock().unwrap().len(), 1, "lâché, {gone} n'est plus gardé");
        assert!(std::net::UdpSocket::bind(kyber).is_err(), "UDP pris sur le même numéro");
        assert_eq!(t.route_info().transport, super::RouteTransport::Relay);
        // La console par le tunnel, Admin épinglé.
        let c = crate::console::Console::new("192.0.2.1", 9, "u", "p", None).with_relay(Some(route.clone()));
        let info = c.info().expect("info par le relais");
        assert_eq!(info.hostname, "PC-RELAIS");
        assert_eq!(info.relay.map(|r| r.remote_access), Some(true));
        // Une autre empreinte d'Admin : refusée, jamais de premier contact.
        let other = super::RelayRoute { admin_fp: format!("sha256:{}", ["00"; 32].join(":")), ..route };
        let c = crate::console::Console::new("192.0.2.1", 9, "u", "p", None).with_relay(Some(other));
        assert!(matches!(c.info(), Err(crate::console::ConsoleError::CertificateChanged { .. })), "empreinte d'Admin imposée");
        // Le code chez le relais (HTTPS, relais épinglé), signature vérifiée.
        let found = super::lookup(&bench.addr(), "123456").unwrap().expect("code connu");
        assert_eq!((found.station.as_str(), found.admin_fp.as_str()), (bench.station.as_str(), bench.admin_fp.as_str()));
        assert!(found.verify());
        assert_eq!(super::lookup(&bench.addr(), "654321").unwrap(), None, "code inconnu");
    }

    #[test]
    fn relais_muet() {
        // Rien n'écoute : « Le relais ne répond pas. », sans attendre longtemps.
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let fp = format!("sha256:{}", ["ab"; 32].join(":"));
        let route = super::RelayRoute { server: format!("127.0.0.1:{port}#{fp}"), station: "abcdefghijklmnopqrstuvwxyz".into(), admin_fp: fp.clone() };
        let started = std::time::Instant::now();
        assert!(matches!(super::open(&route), Err(super::RelayError::Unreachable(_))));
        assert!(started.elapsed() < std::time::Duration::from_secs(20));
        let c = crate::console::Console::guest("192.0.2.1", 9, None).with_relay(Some(route));
        assert!(matches!(c.info(), Err(crate::console::ConsoleError::Relay(super::RelayError::Unreachable(_)))));
    }
}
