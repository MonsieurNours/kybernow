//! Le relais de KyberNow, côté Station (docs/relais.md, « Admin » et « Garde
//! d'Admin selon la voie ») : partager et se connecter hors de chez soi.
//!
//! - **L'agent** (crate `kybernow-tunnel`) tient la connexion au relais, seulement
//!   quand un partage est ouvert ou que « Accès hors de chez vous » est actif.
//!   L'identité de la Station (clé Ed25519) est créée au premier usage dans
//!   `<données>/relay/station.key` et gardée d'une installation à l'autre.
//! - **Ce qui arrive du relais est servi dans ce processus**, jamais en se
//!   reconnectant sur `127.0.0.1` : `admin_tls` (une app, TLS de bout en bout
//!   sur le certificat d'Admin), `browser_tls` (un navigateur, TLS de bout en
//!   bout sur le certificat de la Station pour `<id>.<tls_zone>`,
//!   `crate::relay_tls`) et `admin_http` (un navigateur, déchiffré par le
//!   relais) passent par un `Router` à part, gardé par [`guard`]. Chaque
//!   requête y porte l'adresse donnée par le relais, **forcée hors de la boucle
//!   locale et des adresses privées** (`ConnectInfo`), et sa voie ([`Via`]).
//!   Rien de ce qui vient du relais ne passe donc pour « local » (`/api/local/*`).
//! - **Kyber** (flux `kyber_tcp` et flux UDP) n'est joint que pour un client
//!   autorisé (un invité accepté qui donne signe de vie, un appareil après
//!   `prepare`), et toujours **depuis et vers l'adresse du réseau local** :
//!   le correctif 0019 réserve `/kybernow/*` à la boucle locale.
//! - **Consoles PlayStation** (flux `console_tcp` et flux UDP `to: "console"`,
//!   docs/relais.md) : seulement vers l'adresse qu'Admin a trouvée lui-même
//!   pour l'identifiant demandé (`consoles.rs`), aux ports de la lecture à
//!   distance, pour un client qui a donné signe de vie (`/api/consoles/beat`),
//!   et toujours depuis l'adresse du réseau local.
//! - **Codes** : relais joint, le code du partage est réservé chez lui (unique
//!   entre toutes les Stations) ; « Nouveau code » en réserve un autre.
//! - **Blocage** : 20 comptes refusés par le relais en 10 minutes ferment
//!   l'accès des appareils par le relais pendant 10 minutes.

use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::{Json, Router};
use kybernow_tunnel::{AdminInfo, Agent, AgentConfig, AgentState, AttachCode, ConsoleTarget, FlowRequest, Incoming, RelayAddr, StationIdentity, StreamHeader, StreamKind, TunnelError};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{Notify, mpsc};
use tokio::task::AbortHandle;

use kybernow_tunnel::access::{Right, Use};
use kybernow_tunnel::msg::Attached;

use crate::AppState;
use crate::cut::{Who, Why};
use crate::i18n::Msg;

/// Le relais public, réglé par défaut.
pub const DEFAULT_SERVER: &str = kybernow_tunnel::DEFAULT_RELAY;
/// Un client autorisé à joindre Kyber l'est pour ce temps, renouvelé par le
/// signe de vie (un invité toutes les 5 s, un appareil en session aussi).
const GRANT: Duration = Duration::from_secs(30);
/// Relais absent depuis ce temps : plus aucune autorisation ne dépasse son jeton.
const RELAY_AWAY: Duration = Duration::from_secs(25);
/// Comptes refusés par le relais depuis une même adresse (un /64 en IPv6),
/// sur `LOCK_WINDOW`, avant de bloquer cette adresse seulement.
const LOCK_AFTER: usize = 10;
/// Garde-fou : comptes refusés par le relais, toutes adresses confondues,
/// avant de bloquer tout l'accès des appareils par le relais.
const LOCK_AFTER_ALL: usize = 100;
const LOCK_WINDOW: Duration = Duration::from_secs(10 * 60);
const LOCK_FOR: Duration = Duration::from_secs(10 * 60);
/// Réponse à un compte refusé : ralentit les essais, comme la connexion d'Admin.
#[cfg(not(test))]
const FAILED_TRY_DELAY: Duration = Duration::from_millis(800);
#[cfg(test)]
const FAILED_TRY_DELAY: Duration = Duration::ZERO;
/// Réserver le code chez le relais a échoué : on réessaie après ce temps.
const RESERVE_RETRY: Duration = Duration::from_secs(10);
/// L'agent reste connecté ce temps après le dernier partage : le suivant a
/// son lien hors de chez soi tout de suite.
const LINGER: Duration = Duration::from_secs(5 * 60);
/// « Compte KyberNow › Se connecter » : l'agent reste connecté ce temps (la
/// validité du code de rattachement) pour recevoir `attached`.
pub const ATTACH_WINDOW: Duration = Duration::from_secs(15 * 60);
/// Délai pour la négociation TLS d'une app, et pour les en-têtes HTTP.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
/// L'adresse donnée à une requête du relais dont l'adresse publique est
/// locale ou privée (un client derrière la même box que le relais) : une
/// adresse du bloc « à jeter » d'IPv6 (RFC 6666), jamais locale ni privée.
const OUTSIDE: Ipv6Addr = Ipv6Addr::new(0x100, 0, 0, 0, 0, 0, 0, 1);

// --- Réglages -------------------------------------------------------------------

/// « Hors de chez vous » (`[relay]` de kyber-admin.toml).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelaySettings {
    /// Adresse du relais (`hôte`, `hôte:port` hors du 443, et `#sha256:…`
    /// pour un relais chez soi signé par lui-même). Absent : le relais
    /// public ; vide : pas de relais.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    /// « Accès hors de chez vous » : coupé au départ.
    #[serde(default)]
    pub remote_access: bool,
    /// « Connexion directe » (docs/connexion-directe.md) : éteinte au départ,
    /// l'autre appareil voit l'adresse IP de l'ordinateur.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub direct: bool,
    /// « Admin à distance » (docs/comptes.md, « Admin depuis KyberNow Share ») : coupé au départ ; ne
    /// s'allume que sur le réseau.
    #[serde(default)]
    pub remote_admin: bool,
    /// Le relais avec lequel la Station a déjà été de bout en bout (docs/relais.md, « Navigateur
    /// chiffré de bout en bout ») : « Admin à distance » ne passe plus par lui en clair
    /// (`admin_http`). Effacé quand le relais change, ou quand « Admin à distance » est rallumé sur place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub e2e: Option<String>,
    /// « Admin à distance » suspendu : `lost` (le relais ne fait plus passer le TLS alors qu'il le
    /// faisait) ou `foreign` (un certificat que la Station n'a pas demandé existe pour son nom).
    /// Levé en le rallumant sur place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub e2e_suspended: Option<String>,
}

impl RelaySettings {
    /// L'adresse réglée, telle qu'elle s'affiche (vide : pas de relais).
    pub fn server(&self) -> String {
        self.server.clone().unwrap_or_else(|| DEFAULT_SERVER.to_string())
    }

    /// Le relais réglé, s'il y en a un et qu'il se lit.
    pub fn addr(&self) -> Option<RelayAddr> {
        let server = self.server();
        if server.trim().is_empty() { None } else { server.parse().ok() }
    }
}

/// Relit une adresse de relais saisie dans Admin : vide (pas de relais), ou
/// lisible, sous sa forme normale : sans port pour le 443
/// (`share.kybernow.app`), avec lui sinon (`relais.exemple.org:9443`).
pub fn normalize_server(input: &str) -> Result<String, Msg> {
    let input = input.trim();
    if input.is_empty() {
        return Ok(String::new());
    }
    input.parse::<RelayAddr>().map(|a| a.to_string()).map_err(|_| Msg::new("relay.badServer").with("server", input))
}

// --- La voie d'une requête --------------------------------------------------------

/// Posée sur toute requête arrivée par le relais : sa sorte de flux et
/// l'identifiant du client chez le relais (celui qu'Admin autorise à joindre Kyber).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Via {
    pub kind: StreamKind,
    pub client: String,
}

/// L'adresse d'une requête du relais : celle du client, sauf si elle est
/// locale ou privée (elle passerait pour l'ordinateur lui-même ou son réseau).
pub fn outside(ip: IpAddr) -> IpAddr {
    let ip = ip.to_canonical();
    let inside = match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                // Réseau partagé des opérateurs (100.64.0.0/10).
                || (a == 100 && (64..128).contains(&b))
        }
        IpAddr::V6(v6) => {
            let first = v6.segments()[0];
            v6.is_loopback() || v6.is_unspecified() || (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80
        }
    };
    if inside { IpAddr::V6(OUTSIDE) } else { ip }
}

// --- État --------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
enum Holder {
    /// Un invité accepté (son identifiant dans le partage).
    Guest(String),
    /// Un appareil appairé en session (son identifiant d'appareil).
    Device(String),
    /// Ce qu'un appareil reçoit sans être en session, sous ce nom dans Kyber.
    Near(String),
}

/// Les flux de ce porteur peuvent-ils prendre la connexion directe
/// (docs/connexion-directe.md) : la session d'un appareil, elle seule (et les
/// consoles). Un invité, qui joue ou regarde, l'emprunteur d'un prêt, un écran
/// en plus ou un envoi gardent leur chemin habituel.
fn may_take_direct(holder: &Holder) -> bool {
    match holder {
        Holder::Device(_) => true,
        Holder::Guest(_) | Holder::Near(_) => false,
    }
}

/// Une autorisation d'un client du relais. Un client peut en tenir plusieurs,
/// une par porteur : en retirer une ne touche pas aux autres.
struct Grant {
    holder: Holder,
    /// Le nom que l'app donne aux flux de ce porteur ([`Relay::holder_name`]).
    name: Option<String>,
    /// Son rang : un flux qui s'ouvre est au dernier porteur venu.
    rank: u64,
    /// Le compte Kyber sous lequel il l'a obtenue (vide pour un invité) : un
    /// retrait vise le compte, pas l'identifiant que l'appareil annonce.
    user: String,
    /// Plus aucun nouveau flux après.
    until: Instant,
    /// Ceux qu'il a déjà vivent jusque-là, s'il a cessé d'en ouvrir ([`Relay::no_more`]).
    kept: Option<Instant>,
}

/// Les comptes refusés d'une adresse (ou de toutes), sur `LOCK_WINDOW`.
#[derive(Default)]
struct Strikes {
    failures: VecDeque<Instant>,
    /// Comptes en cours de vérification : comptés d'avance, pour que des
    /// requêtes simultanées ne dépassent jamais la limite.
    pending: usize,
    until: Option<Instant>,
}

impl Strikes {
    fn prune(&mut self, now: Instant) {
        while self.failures.front().is_some_and(|t| now.saturating_duration_since(*t) >= LOCK_WINDOW) {
            self.failures.pop_front();
        }
    }

    fn locked_for(&self, now: Instant) -> Option<Duration> {
        self.until.filter(|u| *u > now).map(|u| u - now)
    }

    /// Les échecs, plus les essais en cours s'ils échouaient tous, atteignent la limite.
    fn full(&self, limit: usize) -> bool {
        self.failures.len() + self.pending >= limit
    }

    /// Un échec ; vrai s'il déclenche le blocage.
    fn fail(&mut self, now: Instant, limit: usize) -> bool {
        self.failures.push_back(now);
        if self.failures.len() >= limit {
            self.until = Some(now + LOCK_FOR);
            self.failures.clear();
            return true;
        }
        false
    }

    fn idle(&self, now: Instant) -> bool {
        self.failures.is_empty() && self.pending == 0 && self.locked_for(now).is_none()
    }
}

#[derive(Default)]
struct Lockout {
    by_ip: HashMap<IpAddr, Strikes>,
    all: Strikes,
}

/// Ce qu'un compte refusé vient de bloquer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocked {
    /// Cette adresse seulement.
    Address,
    /// Tout l'accès des appareils par le relais (garde-fou).
    All,
}

/// L'adresse comptée pour le blocage : IPv4 telle quelle, IPv6 réduite à son
/// /64 (un abonné en a tout un).
pub(crate) fn ip_key(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(v6) => {
            let s = v6.segments();
            IpAddr::V6(Ipv6Addr::new(s[0], s[1], s[2], s[3], 0, 0, 0, 0))
        }
        v4 => v4,
    }
}

/// L'appareil en session par le relais (`GET /api/relay`, `sessions`).
struct RemoteSession {
    device_id: String,
    name: String,
    since: u64,
}

/// L'agent en marche et la tâche qui sert ce qui arrive du relais.
struct Running {
    relay: RelayAddr,
    agent: Arc<Agent>,
    serve: tokio::task::JoinHandle<()>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.serve.abort();
        self.agent.stop();
    }
}

pub struct Relay {
    data_dir: PathBuf,
    identity: Mutex<Option<Arc<StationIdentity>>>,
    running: Mutex<Option<Running>>,
    /// Clients du relais autorisés à joindre Kyber, par identifiant de client.
    grants: Mutex<HashMap<String, Vec<Grant>>>,
    /// Connexions `kyber_tcp` en cours, par client (coupées quand son autorisation tombe).
    kyber_tcp: Mutex<HashMap<String, Vec<(Holder, AbortHandle)>>>,
    /// À quel porteur est chaque flux UDP vers Kyber, par client et par clé.
    kyber_flows: Mutex<HashMap<(String, u32), Holder>>,
    ranks: AtomicU64,
    /// Clients du relais autorisés à joindre les consoles PlayStation du réseau
    /// (`/api/consoles/beat`), jusqu'à cet instant, et pour qui : le compte
    /// Kyber, ou `kn-<appareil>` d'un compte KyberNow.
    console_grants: Mutex<HashMap<String, (Instant, String)>>,
    /// Par client : la fin du dernier jeton KyberNow qu'il a montré ([`Relay::dated`]).
    token_ends: Mutex<HashMap<String, Instant>>,
    /// Le relais ne répond plus depuis ce moment.
    away_since: Mutex<Option<Instant>>,
    /// Connexions `console_tcp` en cours, par client.
    console_tcp: Mutex<HashMap<String, Vec<AbortHandle>>>,
    lockout: Mutex<Lockout>,
    session: Mutex<Option<RemoteSession>>,
    reserve_failed: Mutex<Option<Instant>>,
    /// La dernière fois qu'un partage était ouvert (voir `LINGER`).
    share_seen: Mutex<Option<Instant>>,
    /// « Se connecter » à un compte KyberNow demandé à cet instant (voir `ATTACH_WINDOW`).
    attaching: Mutex<Option<Instant>>,
    /// Détachée dans Admin : à dire au relais dès qu'il est joint.
    detach_pending: Mutex<bool>,
    wake: Notify,
    /// Le certificat de bout en bout de la Station (`<id>.<tls_zone>`).
    pub tls: Arc<crate::relay_tls::RelayTls>,
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}


/// La raison d'un relais injoignable, pour Admin : celle d'un relais à appareils approuvés
/// (`approval_pending:KQ7M-4XPA`, docs/relais-prive-et-sso.md, 3) se dit avec le code de la Station.
fn unreachable_reason(reason: &str) -> String {
    match reason.split_once(':') {
        Some(("approval_pending", code)) => Msg::new("relay.approvalPending").with("code", code).text(),
        Some(("approval_denied", code)) => Msg::new("relay.approvalDenied").with("code", code).text(),
        _ => reason.to_string(),
    }
}

impl Relay {
    pub fn new(data_dir: &Path) -> Self {
        Relay {
            data_dir: data_dir.to_path_buf(),
            identity: Mutex::new(None),
            running: Mutex::new(None),
            grants: Mutex::new(HashMap::new()),
            kyber_tcp: Mutex::new(HashMap::new()),
            kyber_flows: Mutex::default(),
            ranks: AtomicU64::new(0),
            console_grants: Mutex::new(HashMap::new()),
            token_ends: Mutex::default(),
            away_since: Mutex::default(),
            console_tcp: Mutex::new(HashMap::new()),
            lockout: Mutex::new(Lockout::default()),
            session: Mutex::new(None),
            reserve_failed: Mutex::new(None),
            share_seen: Mutex::new(None),
            attaching: Mutex::new(None),
            detach_pending: Mutex::new(false),
            wake: Notify::new(),
            tls: crate::relay_tls::RelayTls::new(data_dir),
        }
    }

    /// L'identité de la Station, créée au premier usage (gardée dans `relay\`
    /// du dossier de données, que l'installateur garde).
    pub fn identity(&self) -> Option<Arc<StationIdentity>> {
        let mut identity = self.identity.lock().unwrap();
        if identity.is_none() {
            let path = self.data_dir.join("relay").join("station.key");
            let existed = path.exists();
            match StationIdentity::load_or_create(&path) {
                Ok(id) => {
                    if !existed {
                        tracing::info!("relais : identité de la Station créée ({})", id.id());
                    }
                    *identity = Some(Arc::new(id));
                }
                Err(e) => tracing::warn!("relais : identité de la Station illisible ({}) : {e}", path.display()),
            }
        }
        identity.clone()
    }

    /// L'identifiant de la Station chez le relais.
    pub fn id(&self) -> Option<String> {
        self.identity().map(|i| i.id().to_string())
    }

    /// Relit les réglages et l'état du partage tout de suite (réglage changé,
    /// partage ouvert ou arrêté).
    pub fn wake(&self) {
        self.wake.notify_one();
    }

    pub(crate) fn agent(&self) -> Option<Arc<Agent>> {
        self.running.lock().unwrap().as_ref().map(|r| r.agent.clone())
    }

    /// Admin vient d'être ouvert à distance : le relais l'écrit au journal et prévient les propriétaires.
    pub fn admin_opened(&self, account: &str, name: &str) {
        if let Some(agent) = self.agent() {
            agent.admin_opened(account, name);
        }
    }

    /// L'agent, s'il est joint au relais.
    pub(crate) fn joined_agent(&self) -> Option<Arc<Agent>> {
        self.agent().filter(|a| a.state().is_joined())
    }

    // --- Comptes KyberNow (docs/comptes.md, « Rattacher une Station ») ---

    /// Un rattachement est en cours : « Se connecter » il y a moins de `ATTACH_WINDOW`.
    pub fn attaching(&self) -> bool {
        self.attaching.lock().unwrap().is_some_and(|t| t.elapsed() < ATTACH_WINDOW)
    }

    /// « Se connecter » : un rattachement commence (l'agent démarre, `attached` sera pris).
    pub fn begin_attach(&self) {
        *self.attaching.lock().unwrap() = Some(Instant::now());
        self.wake();
    }

    /// Un détachement attend d'être dit au relais.
    pub fn detach_pending(&self) -> bool {
        *self.detach_pending.lock().unwrap()
    }

    /// Le rattachement est fini (réussi, ou abandonné).
    pub fn attach_done(&self) {
        *self.attaching.lock().unwrap() = None;
    }

    /// Demande un code de rattachement au relais, par la connexion de
    /// contrôle (l'agent démarre s'il ne tournait pas) ; `name` : le nom de
    /// l'ordinateur, montré dans la console.
    pub async fn attach_code(&self, name: &str) -> Result<AttachCode, TunnelError> {
        self.begin_attach();
        self.wait_joined().await?.attach_code(name).await
    }

    /// Enrôle la Station avec un jeton d'enrôlement d'organisation
    /// (docs/comptes.md, « Dans les installateurs », lot 5), par la connexion
    /// de contrôle : la réponse `attached` est à épingler
    /// ([`crate::accounts::on_attached`], le rattachement est demandé).
    /// L'agent démarre s'il ne tournait pas ; relais pas joint en 10 s :
    /// [`TunnelError::Unreachable`].
    pub async fn enroll(&self, token: &str, name: &str) -> Result<Attached, TunnelError> {
        self.begin_attach();
        let answer = match self.wait_joined().await {
            Ok(agent) => agent.enroll(token, name).await,
            Err(e) => Err(e),
        };
        if answer.is_err() {
            self.attach_done();
        }
        answer
    }

    /// L'agent, une fois le relais joint (10 s au plus : la veille le démarre).
    async fn wait_joined(&self) -> Result<Arc<Agent>, TunnelError> {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(a) = self.joined_agent() {
                return Ok(a);
            }
            if Instant::now() >= deadline {
                let reason = match self.agent().map(|a| a.state()) {
                    Some(AgentState::Unreachable { reason }) => reason,
                    _ => "timeout".into(),
                };
                return Err(TunnelError::Unreachable(reason));
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    /// Détachée dans Admin : le relais l'apprend tout de suite s'il est joint,
    /// sinon dès que l'agent le joint (il démarre pour ça).
    pub fn detach_at_relay(&self) {
        self.attach_done();
        match self.joined_agent() {
            Some(a) if a.detach() => {}
            _ => {
                *self.detach_pending.lock().unwrap() = true;
                self.wake();
            }
        }
    }

    /// Relais joint : ce qui attendait (détachement), ou où en est le rattachement.
    fn on_joined(&self, s: &AppState) {
        let Some(agent) = self.joined_agent() else { return };
        if std::mem::take(&mut *self.detach_pending.lock().unwrap()) {
            if !agent.detach() {
                *self.detach_pending.lock().unwrap() = true;
            }
            return;
        }
        let account = s.settings.lock().unwrap().account.clone();
        let here = s.settings.lock().unwrap().relay.addr().map(|a| a.web_authority());
        if account.attached() && !account.test && account.relay.is_some() && account.relay == here {
            // Le relais répond `attached` (clés à jour) ou `detached`.
            agent.attach_status();
        }
    }

    /// Relais joint et ce code réservé chez lui : le partage est joignable hors de chez soi.
    pub fn holds(&self, code: &str) -> bool {
        self.joined_agent().is_some_and(|a| a.codes().iter().any(|c| c == code))
    }

    /// Réserve un nouveau code chez le relais (« Nouveau code »), si le relais est joint.
    pub async fn reserve_new(&self) -> Option<(Arc<Agent>, String)> {
        let agent = self.joined_agent()?;
        match agent.reserve(None).await {
            Ok(code) => Some((agent, code)),
            Err(e) => {
                tracing::warn!("relais : nouveau code non réservé : {e}");
                None
            }
        }
    }

    // --- Autorisations vers Kyber ---

    /// `opens` : le porteur ouvre (ou rouvre) sa session, et les flux qui
    /// suivent sont à lui ; sinon, il prolonge.
    /// Rend le nom à donner à l'app, qui l'écrit sur chacun de ses flux.
    fn grant(&self, client: &str, holder: Holder, user: &str, opens: bool) -> Option<String> {
        let name = self.holder_name(client, &holder);
        let mut grants = self.grants.lock().unwrap();
        let mine = grants.entry(client.to_string()).or_default();
        let old = mine.iter().position(|g| g.holder == holder).map(|i| mine.remove(i).rank);
        let rank = old.filter(|_| !opens).unwrap_or_else(|| self.ranks.fetch_add(1, Ordering::Relaxed) + 1);
        mine.push(Grant { holder, name: name.clone(), rank, user: user.to_string(), until: Instant::now() + GRANT, kept: None });
        name
    }

    /// Le nom d'un porteur sur ce client, toujours le même (un redémarrage
    /// d'Admin ne change rien aux flux de l'app) et qui ne dit rien au relais.
    fn holder_name(&self, client: &str, holder: &Holder) -> Option<String> {
        let (kind, id) = match holder {
            Holder::Guest(id) => ("guest", id),
            Holder::Device(id) => ("device", id),
            Holder::Near(id) => ("near", id),
        };
        Some(self.identity()?.opaque_name("kn-porteur/1", &[client, kind, id]))
    }

    /// À qui est ce flux : au porteur que l'app désigne (`wanted`), et à lui
    /// seul ; sans nom (une app ou un relais d'avant), au porteur qui l'avait
    /// déjà, s'il tient encore, sinon au dernier venu. `None` : refusé.
    fn owner(&self, client: &str, key: Option<u32>, wanted: Option<&str>) -> Option<Holder> {
        let now = Instant::now();
        if let Some(wanted) = wanted {
            let grants = self.grants.lock().unwrap();
            return grants.get(client)?.iter().find(|g| g.until > now && g.name.as_deref() == Some(wanted)).map(|g| g.holder.clone());
        }
        let had = key.and_then(|k| self.kyber_flows.lock().unwrap().get(&(client.to_string(), k)).cloned());
        let grants = self.grants.lock().unwrap();
        let valid = || grants.get(client).into_iter().flatten().filter(|g| g.until > now);
        had.filter(|h| valid().any(|g| g.holder == *h)).or_else(|| valid().max_by_key(|g| g.rank).map(|g| g.holder.clone()))
    }

    /// Un invité accepté joint Kyber par ce client du relais (`wait`, `beat`, `join`).
    pub fn grant_guest(&self, via: &Via, guest_id: &str) -> Option<String> {
        self.grant(&via.client, Holder::Guest(guest_id.to_string()), "", false)
    }

    /// Un appareil appairé joint Kyber par ce client (`prepare`, signe de vie).
    /// `user` : son compte Kyber.
    pub fn grant_device(&self, via: &Via, device_id: &str, user: &str) {
        self.grant(&via.client, Holder::Device(device_id.to_string()), user, false);
    }

    /// Un appareil qui n'est pas en session joint Kyber sous ce nom.
    pub fn grant_near(&self, via: &Via, kyber_name: &str, user: &str) -> Option<String> {
        self.grant(&via.client, Holder::Near(kyber_name.to_string()), user, true)
    }

    /// Le nom que l'app donne aux flux de la session de cet appareil.
    pub fn device_holder(&self, via: &Via, device_id: &str) -> Option<String> {
        self.holder_name(&via.client, &Holder::Device(device_id.to_string()))
    }

    pub fn authorized(&self, client: &str) -> bool {
        let now = Instant::now();
        self.grants.lock().unwrap().get(client).is_some_and(|l| l.iter().any(|g| g.until > now))
    }

    /// Ce client peut-il passer en direct (docs/connexion-directe.md) : la
    /// session en cours de ce compte, ou une console que cet appareil joint
    /// (`console` : son nom dans `consoles`). Jamais un invité ni l'ami d'un prêt.
    pub fn may_go_direct(&self, client: &str, live: Option<(&str, &str)>, console: Option<&str>) -> bool {
        let now = Instant::now();
        let session = live.is_some_and(|(user, device)| {
            let grants = self.grants.lock().unwrap();
            grants.get(client).is_some_and(|l| l.iter().any(|g| g.until > now && g.user == user && g.holder == Holder::Device(device.to_string())))
        });
        session || console.is_some_and(|c| self.console_grants.lock().unwrap().get(client).is_some_and(|(until, h)| *until > now && h == c))
    }

    /// Reste-t-il ici de quoi garder la connexion directe : la session d'un
    /// appareil, ou une console. Un invité, un emprunteur, un écran en plus ne
    /// la gardent pas ouverte.
    pub fn holds_direct(&self, client: &str) -> bool {
        let now = Instant::now();
        let device = self.grants.lock().unwrap().get(client).is_some_and(|l| l.iter().any(|g| g.until > now && may_take_direct(&g.holder)));
        device || self.console_authorized(client)
    }

    /// Ce flux, s'il s'ouvrait, prendrait-il le direct ?
    #[cfg(test)]
    pub fn flow_may_go_direct(&self, client: &str, key: u32) -> bool {
        let holder = self.owner(client, Some(key), None);
        if let Some(h) = &holder {
            self.kyber_flows.lock().unwrap().insert((client.to_string(), key), h.clone());
        }
        holder.as_ref().is_some_and(may_take_direct)
    }

    /// Le jeton de ce client vaut encore `left` secondes : relais absent, ses
    /// autorisations ne vont pas plus loin ([`Relay::keep_to_tokens`]).
    pub fn dated(&self, client: &str, left: Option<u64>) {
        let Some(left) = left else { return };
        let now = Instant::now();
        let mut ends = self.token_ends.lock().unwrap();
        ends.retain(|_, t| *t > now);
        ends.insert(client.to_string(), now + Duration::from_secs(left));
    }

    /// Le relais ne répond plus : lui seul renouvelle les jetons, et une
    /// autorisation s'arrête avec le sien. Tout de suite pour un client qui
    /// passe en direct, dont la session continue sans relais. Pour les autres,
    /// après `RELAY_AWAY` : une courte coupure ne coûte rien, même à un ordinateur
    /// dont l'horloge avance un peu.
    pub fn keep_to_tokens(&self, away: Duration, direct: &[String]) {
        let ends = self.token_ends.lock().unwrap().clone();
        for (client, end) in ends {
            if away >= RELAY_AWAY || direct.contains(&client) {
                self.shorten(&client, end.saturating_duration_since(Instant::now()));
            }
        }
    }

    /// Depuis quand le relais manque.
    fn relay_away(&self) -> Option<Duration> {
        let mut since = self.away_since.lock().unwrap();
        if self.joined_agent().is_some() {
            *since = None;
            return None;
        }
        Some(since.get_or_insert_with(Instant::now).elapsed())
    }

    /// Ferme le canal direct de ce compte, session ou console ; il reste
    /// autorisé par le relais.
    pub fn close_direct_of(&self, user: impl Fn(&str) -> bool, console: impl Fn(&str) -> bool) {
        let mut clients: Vec<String> = {
            let grants = self.grants.lock().unwrap();
            grants.iter().filter(|(_, l)| l.iter().any(|g| user(&g.user))).map(|(c, _)| c.clone()).collect()
        };
        clients.extend(self.console_grants.lock().unwrap().iter().filter(|(_, (_, h))| console(h)).map(|(c, _)| c.clone()));
        if let Some(agent) = self.agent() {
            for c in clients {
                agent.direct_close(&c);
            }
        }
    }

    /// Ferme tous les canaux directs ; les sessions continuent par le relais.
    pub fn close_direct(&self) {
        if let Some(agent) = self.agent() {
            agent.direct_close_all();
        }
    }

    /// Relais absent : l'autorisation de ce client ne dépasse pas l'échéance de son jeton.
    pub fn shorten(&self, client: &str, left: Duration) {
        let end = Instant::now() + left;
        for g in self.grants.lock().unwrap().get_mut(client).into_iter().flatten() {
            g.until = g.until.min(end);
        }
        if let Some((until, _)) = self.console_grants.lock().unwrap().get_mut(client) {
            *until = (*until).min(end);
        }
    }

    /// L'invité dont ce client du relais tient l'autorisation en ce moment
    /// (preuve qu'il revient, `share::Proof`).
    pub fn granted_guest(&self, client: &str) -> Option<String> {
        let (grants, now) = (self.grants.lock().unwrap(), Instant::now());
        grants.get(client)?.iter().find_map(|g| match &g.holder {
            Holder::Guest(id) if g.until > now => Some(id.clone()),
            _ => None,
        })
    }

    /// Retire les autorisations qui répondent à `pred`, avec les flux UDP et
    /// les connexions TCP vers Kyber de leurs porteurs ; ceux des autres
    /// porteurs du même client restent.
    fn revoke_where(&self, pred: impl Fn(&Grant) -> bool) {
        // Par client : les porteurs partis, et s'il n'en reste aucun.
        let gone: Vec<(String, Vec<Holder>, bool)> = {
            let mut grants = self.grants.lock().unwrap();
            let mut gone = Vec::new();
            for (client, list) in grants.iter_mut() {
                let left: Vec<Holder> = list.iter().filter(|g| pred(g)).map(|g| g.holder.clone()).collect();
                if !left.is_empty() {
                    list.retain(|g| !pred(g));
                    gone.push((client.clone(), left, list.is_empty()));
                }
            }
            grants.retain(|_, l| !l.is_empty());
            gone
        };
        if gone.is_empty() {
            return;
        }
        let agent = self.agent();
        for (client, holders, last) in gone {
            let keys: Vec<u32> = {
                let mut flows = self.kyber_flows.lock().unwrap();
                let keys = flows.iter().filter(|((c, _), h)| *c == client && (last || holders.contains(h))).map(|((_, k), _)| *k).collect();
                flows.retain(|(c, _), h| *c != client || !(last || holders.contains(h)));
                keys
            };
            if let Some(agent) = &agent {
                // Le canal direct part avec le dernier appareil et la dernière console.
                if !self.holds_direct(&client) {
                    agent.direct_close(&client);
                }
                if last {
                    agent.close_client_flows(&client, false);
                } else {
                    agent.close_flows(&client, &keys);
                }
            }
            let mut tcp = self.kyber_tcp.lock().unwrap();
            if let Some(tasks) = tcp.get_mut(&client) {
                tasks.retain(|(h, t)| {
                    let ends = last || holders.contains(h);
                    if ends {
                        t.abort();
                    }
                    !ends
                });
                if tasks.is_empty() {
                    tcp.remove(&client);
                }
            }
            tracing::debug!("relais : {client} perd une autorisation{}", if last { ", la dernière" } else { "" });
        }
    }

    /// Un invité sort (parti, retiré, sans nouvelles, partage arrêté).
    pub fn revoke_guest(&self, guest_id: &str) {
        self.revoke_where(|g| g.holder == Holder::Guest(guest_id.to_string()));
    }

    /// Un écran en plus, ou une session qui passe, finit : son nom chez Kyber.
    pub fn revoke_near(&self, kyber_name: &str) {
        self.revoke_where(|g| g.holder == Holder::Near(kyber_name.to_string()));
    }

    /// La session de cet appareil est passée ailleurs : plus aucun nouveau flux
    /// vers Kyber, mais ceux qu'il a vivent jusqu'à [`Relay::revoke_device`],
    /// le temps qu'il l'apprenne.
    pub fn no_more(&self, device_id: &str) {
        for g in self.grants.lock().unwrap().values_mut().flatten().filter(|g| g.holder == Holder::Device(device_id.to_string())) {
            g.until = Instant::now();
            g.kept = Some(g.until + crate::near::HANDOVER * 2);
        }
    }

    /// La session d'un appareil finit.
    pub fn revoke_device(&self, device_id: &str) {
        self.revoke_where(|g| g.holder == Holder::Device(device_id.to_string()));
    }

    /// Tout ce que ce compte Kyber tient par le relais, quel que soit
    /// l'identifiant que ses appareils annoncent ; `but` : sauf celui-là.
    pub fn revoke_account(&self, user: &str, but: Option<&str>) {
        self.revoke_where(|g| g.user == user && !matches!(&g.holder, Holder::Device(d) if but == Some(d.as_str())));
    }

    /// Tous les comptes dont le nom Kyber commence ainsi (comptes KyberNow).
    pub fn revoke_accounts_like(&self, prefix: &str) {
        self.revoke_where(|g| g.user.starts_with(prefix));
    }

    /// Plus aucun appareil ne joint Kyber ni les consoles par le relais, tout
    /// de suite (sans attendre la fin de son autorisation).
    pub fn revoke_devices(&self) {
        self.revoke_sessions(None);
        self.revoke_consoles_where(|_, _| true);
    }

    /// Plus aucun appareil ne joint Kyber par le relais ; les consoles restent.
    /// `but` : sauf la session de cet appareil.
    pub fn revoke_sessions(&self, but: Option<&str>) {
        self.revoke_where(|g| match &g.holder {
            Holder::Device(d) => but != Some(d.as_str()),
            Holder::Near(_) => true,
            Holder::Guest(_) => false,
        });
    }

    pub fn revoke_all(&self) {
        self.revoke_where(|_| true);
        self.revoke_consoles_where(|_, _| true);
    }

    fn expire_grants(&self) {
        let now = Instant::now();
        self.revoke_where(|g| g.until <= now && g.kept.is_none_or(|k| k <= now));
        self.revoke_consoles_where(|until, _| until <= now);
    }

    // --- Autorisations vers les consoles ---

    /// Un appareil appairé (compte Basic, accès hors de chez soi) a donné
    /// signe de vie : ce client joint les consoles du réseau 30 s de plus.
    pub fn grant_console(&self, via: &Via, holder: &str) {
        self.console_grants.lock().unwrap().insert(via.client.clone(), (Instant::now() + GRANT, holder.to_string()));
    }

    pub fn console_authorized(&self, client: &str) -> bool {
        self.console_grants.lock().unwrap().get(client).is_some_and(|(until, _)| *until > Instant::now())
    }

    /// L'accès de cet appareil finit : les consoles aussi, tout de suite.
    pub fn revoke_consoles_of(&self, pred: impl Fn(&str) -> bool) {
        self.revoke_consoles_where(|_, holder| pred(holder));
    }

    /// Retire les autorisations vers les consoles qui répondent à `pred` (leur
    /// échéance, leur appareil) : flux UDP vers les consoles fermés, connexions coupées ;
    /// Kyber n'est pas touché.
    fn revoke_consoles_where(&self, pred: impl Fn(Instant, &str) -> bool) {
        let clients: Vec<String> = {
            let mut grants = self.console_grants.lock().unwrap();
            let gone: Vec<String> = grants.iter().filter(|(_, (until, holder))| pred(*until, holder)).map(|(c, _)| c.clone()).collect();
            for c in &gone {
                grants.remove(c);
            }
            gone
        };
        if clients.is_empty() {
            return;
        }
        let agent = self.agent();
        let mut tcp = self.console_tcp.lock().unwrap();
        for client in clients {
            if let Some(agent) = &agent {
                agent.close_client_flows(&client, true);
                if !self.holds_direct(&client) {
                    agent.direct_close(&client);
                }
            }
            for task in tcp.remove(&client).unwrap_or_default() {
                task.abort();
            }
            tracing::debug!("relais : {client} n'est plus autorisé à joindre les consoles");
        }
    }

    fn track_console_tcp(&self, client: &str, task: AbortHandle) {
        let mut tcp = self.console_tcp.lock().unwrap();
        let tasks = tcp.entry(client.to_string()).or_default();
        tasks.retain(|t| !t.is_finished());
        tasks.push(task);
    }

    fn track_tcp(&self, client: &str, holder: Holder, task: AbortHandle) {
        let mut tcp = self.kyber_tcp.lock().unwrap();
        let tasks = tcp.entry(client.to_string()).or_default();
        tasks.retain(|(_, t)| !t.is_finished());
        tasks.push((holder, task));
    }

    // --- Blocage ---

    /// Tout l'accès des appareils par le relais est bloqué (garde-fou) : pour combien de temps.
    fn locked_for_at(&self, now: Instant) -> Option<Duration> {
        self.lockout.lock().unwrap().all.locked_for(now)
    }

    pub fn locked_for(&self) -> Option<Duration> {
        self.locked_for_at(Instant::now())
    }

    /// Avant de vérifier un compte venu du relais depuis `ip` : `Err(attente)`
    /// si cette adresse, ou tout l'accès, est bloquée, ou si les essais déjà
    /// en cours suffiraient à la bloquer (des requêtes simultanées ne
    /// dépassent jamais la limite). Sinon l'essai est compté en cours, et
    /// [`Relay::end_attempt_at`] doit suivre.
    fn begin_attempt_at(&self, ip: IpAddr, now: Instant) -> Result<(), Duration> {
        let mut l = self.lockout.lock().unwrap();
        l.all.prune(now);
        l.by_ip.retain(|_, s| {
            s.prune(now);
            !s.idle(now)
        });
        if let Some(wait) = l.all.locked_for(now) {
            return Err(wait);
        }
        let key = ip_key(ip);
        let mine = l.by_ip.entry(key).or_default();
        if let Some(wait) = mine.locked_for(now) {
            return Err(wait);
        }
        let mine_full = mine.full(LOCK_AFTER);
        if mine_full || l.all.full(LOCK_AFTER_ALL) {
            return Err(Duration::from_secs(1));
        }
        l.by_ip.entry(key).or_default().pending += 1;
        l.all.pending += 1;
        Ok(())
    }

    /// Après la vérification : un compte refusé compte pour son adresse et
    /// pour toutes ; rend ce qu'il vient de bloquer.
    fn end_attempt_at(&self, ip: IpAddr, ok: bool, now: Instant) -> Option<Blocked> {
        let mut l = self.lockout.lock().unwrap();
        let key = ip_key(ip);
        l.all.pending = l.all.pending.saturating_sub(1);
        let mine = l.by_ip.entry(key).or_default();
        mine.pending = mine.pending.saturating_sub(1);
        if ok {
            return None;
        }
        let address = mine.fail(now, LOCK_AFTER);
        let all = l.all.fail(now, LOCK_AFTER_ALL);
        if all {
            Some(Blocked::All)
        } else if address {
            Some(Blocked::Address)
        } else {
            None
        }
    }

    // --- Sessions par le relais ---

    /// Un appareil se prépare par le relais : autorisé à joindre Kyber ; vrai
    /// si sa session par le relais commence (une ligne dans le fil).
    pub fn note_session(&self, via: &Via, device_id: &str, user: &str, name: &str) -> bool {
        self.grant(&via.client, Holder::Device(device_id.to_string()), user, true);
        let mut session = self.session.lock().unwrap();
        if session.as_ref().is_some_and(|r| r.device_id == device_id) {
            return false;
        }
        *session = Some(RemoteSession { device_id: device_id.to_string(), name: name.to_string(), since: now_secs() });
        true
    }

    fn sessions(&self, s: &AppState) -> Vec<Value> {
        let live = s.activity.live();
        let mut session = self.session.lock().unwrap();
        match (session.as_ref(), live) {
            (Some(r), Some(l)) if r.device_id == l.device_id => vec![json!({ "device": r.name, "since": r.since })],
            (Some(_), _) => {
                *session = None;
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    // --- État pour Admin ---

    /// `GET /api/relay` (et `PUT`).
    pub fn status(&self, s: &AppState) -> Value {
        let settings = s.settings.lock().unwrap().relay.clone();
        let mut out = self.brief(s, &settings);
        let locked_until = self.locked_for().map(|wait| now_secs() + wait.as_secs().max(1));
        out["id"] = json!(self.id());
        // « Connexion directe » (docs/connexion-directe.md) : absente, Admin ne montre pas le réglage.
        out["direct"] = json!(settings.direct);
        out["transport"] = json!(self.agent().and_then(|a| a.transport()).map(|t| t.as_str()));
        out["locked_until"] = json!(locked_until);
        out["sessions"] = json!(self.sessions(s));
        // « Admin depuis KyberNow Share » : l'interrupteur, s'il peut servir (rattachée, comptes acceptés), qui l'utilise.
        out["remote_admin"] = json!(settings.remote_admin);
        out["remote_admin_ready"] = json!(crate::accounts::web_login_available(s));
        out["remote_admin_sessions"] = json!(s.auth.remote_names());
        // Les clés d'Admin à distance (STWIN-17) ; `current` : valable pour le nom de bout en bout du moment.
        out["remote_keys"] = s.accounts.remote_keys.view(crate::remote_keys::e2e_name(s).as_deref());
        // Celles d'avant un détachement : elles n'ouvrent plus rien, et la page le dit.
        for k in out["remote_keys"].as_array_mut().into_iter().flatten() {
            let linked = k["id"].as_str().and_then(|id| s.screens.keys.linked(id));
            k["detached"] = json!(linked.as_ref().is_some_and(|p| p.is_nobody()));
            // La personne à qui elle est : elle ouvre alors aussi l'écran.
            k["person"] = json!(linked.filter(|p| !p.is_nobody()).map(|p| p.name));
        }
        // L'écran dans un navigateur : ses clés, celles à confirmer, ses navigateurs, sa suspension.
        out["screen"] = crate::screen::view(s);
        // Navigateur chiffré de bout en bout : le certificat de la Station, et la suspension.
        let mut tls = self.tls.status();
        if settings.e2e_suspended.as_deref() == Some("lost") {
            tls["state"] = json!("lost");
        }
        tls["foreign"] = json!(settings.e2e_suspended.as_deref() == Some("foreign"));
        tls["e2e"] = json!(settings.e2e.is_some() && settings.e2e.as_deref() == Some(settings.server().as_str()));
        out["remote_tls"] = tls;
        out
    }

    /// `server`, `remote_access`, `state`, `reason` (icône, `/api/local/state`).
    /// Raison d'un relais à appareils approuvés (`approval_pending:KQ7M-4XPA`) : dite avec le code.
    pub fn brief(&self, _s: &AppState, settings: &RelaySettings) -> Value {
        let (state, reason) = match self.agent() {
            None => ("off", None),
            Some(agent) => match agent.state() {
                AgentState::Connecting => ("connecting", None),
                AgentState::Joined { .. } => ("joined", None),
                AgentState::Unreachable { reason } => ("unreachable", Some(unreachable_reason(&reason))),
                AgentState::Stopped => ("unreachable", Some(Msg::new("relay.refused").text())),
            },
        };
        json!({ "server": settings.server(), "remote_access": settings.remote_access, "state": state, "reason": reason })
    }

    /// `relay` de `GET /api/stream/info` : seulement quand un relais est réglé.
    pub fn info(&self, s: &AppState) -> Option<Value> {
        let settings = s.settings.lock().unwrap().relay.clone();
        let addr = settings.addr()?;
        Some(json!({ "server": addr.to_string(), "id": self.id(), "remote_access": settings.remote_access }))
    }

    /// Ce que la vue du partage dit du relais : `None` sans relais réglé ;
    /// sinon le relais (son adresse, l'identifiant de la Station) et où en
    /// est le code : tenu chez le relais, en chemin (connexion, réservation),
    /// ou pas joignable (connexion ou réservation en échec).
    pub fn for_share(&self, s: &AppState, code: &str) -> Option<ShareRelay> {
        let addr = s.settings.lock().unwrap().relay.addr()?;
        let state = if self.holds(code) {
            ShareRelayState::Joined
        } else {
            let failed = self.reserve_failed.lock().unwrap().is_some_and(|t| t.elapsed() < RESERVE_RETRY);
            match self.agent().map(|a| a.state()) {
                Some(AgentState::Unreachable { .. } | AgentState::Stopped) => ShareRelayState::Unreachable,
                Some(AgentState::Joined { .. }) if failed => ShareRelayState::Unreachable,
                _ => ShareRelayState::Connecting,
            }
        };
        let id = if state == ShareRelayState::Joined { self.id() } else { None };
        Some(ShareRelay { addr, id, state })
    }
}

/// Le relais vu du partage.
pub struct ShareRelay {
    pub addr: RelayAddr,
    pub id: Option<String>,
    pub state: ShareRelayState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShareRelayState {
    Connecting,
    Joined,
    Unreachable,
}

impl ShareRelayState {
    pub fn as_str(self) -> &'static str {
        match self {
            ShareRelayState::Connecting => "connecting",
            ShareRelayState::Joined => "joined",
            ShareRelayState::Unreachable => "unreachable",
        }
    }
}

// --- Veille : l'agent démarre, s'arrête et tient les codes ---------------------------

/// Toutes les secondes (ou tout de suite après `wake`) : l'agent tourne si un
/// relais est réglé et qu’un partage est ouvert (ou l’était il y a moins de
/// `LINGER`) ou l’accès actif ; le code du
/// partage est tenu chez le relais ; les autorisations échues tombent.
pub fn supervise(s: AppState, router: Router) {
    tokio::spawn(async move {
        loop {
            supervise_tick(&s, &router).await;
            tokio::select! {
                _ = s.relay.wake.notified() => {}
                _ = tokio::time::sleep(Duration::from_secs(1)) => {}
            }
        }
    });
}

async fn supervise_tick(s: &AppState, router: &Router) {
    let settings = s.settings.lock().unwrap().relay.clone();
    let open = s.share.is_open();
    let lingering = {
        let mut seen = s.relay.share_seen.lock().unwrap();
        if open {
            *seen = Some(Instant::now());
        }
        seen.is_some_and(|t| t.elapsed() < LINGER)
    };
    // Prêt : un code de séance, un prêt en cours, ou des comptes d'amis qui peuvent venir de loin.
    let lending = s.lend.code_value().is_some()
        || s.lend.loan().is_some()
        || (s.settings.lock().unwrap().lend.enabled && s.friends.any_enabled());
    // Une invitation ouverte : son code se tient chez le relais (docs/invitations.md).
    let inviting = s.invites.any_active();
    // Comptes KyberNow : un rattachement en cours, ou un détachement à dire au relais.
    let accounts = s.relay.attaching() || s.relay.detach_pending();
    let wanted = settings.addr().filter(|_| settings.remote_access || open || lingering || lending || inviting || accounts);
    let current = s.relay.running.lock().unwrap().as_ref().map(|r| r.relay.clone());
    if wanted != current {
        // D'abord ce qu'il portait : une fois l'agent parti, plus personne ne fermerait ses flux.
        if current.is_some() {
            crate::cut::access(s, &Who::Relay, Why::RelayChanged).await;
        }
        let old = s.relay.running.lock().unwrap().take();
        if let Some(old) = old {
            tracing::info!("relais : connexion à {} arrêtée", old.relay);
            drop(old);
            // Accordé pendant qu'il s'arrêtait : ses clients ne sont pas ceux d'un autre relais.
            s.relay.revoke_all();
        }
        if let Some(relay) = wanted {
            start(s, router, relay);
        }
    }
    if let Some(away) = s.relay.relay_away() {
        s.relay.keep_to_tokens(away, &s.relay.agent().map(|a| a.direct_clients()).unwrap_or_default());
    }
    s.relay.expire_grants();
    // Le navigateur en a besoin : « Admin à distance », ou un partage, un prêt, une invitation (le client web).
    // L'écran dans un navigateur : dès la première clé, même avec « Admin à distance » coupé.
    let screen = settings.remote_access && crate::screen::needs_certificate(s);
    let browser = settings.remote_admin || screen || open || lingering || lending || inviting;
    tls_tick(s, &settings, browser);
    // « Admin depuis KyberNow Share » : l'adresse d'Admin sur le réseau et l'interrupteur, pour la console.
    if let Some(agent) = s.relay.agent() {
        agent.admin_status(AdminInfo { admin_lan: admin_lan(s), remote_admin: crate::accounts::remote_admin_on(s), tls_ready: s.relay.tls.ready(), screen: Some(crate::screen::status(s)) });
    }
    sync_codes(s).await;
}

/// Navigateur chiffré de bout en bout (docs/relais.md) : le nom annoncé par le relais, le certificat
/// à demander ou renouveler, la marque « déjà de bout en bout avec ce relais », la suspension quand
/// le relais n'annonce plus la zone, et la surveillance des journaux publics.
fn tls_tick(s: &AppState, settings: &RelaySettings, browser: bool) {
    let tls = &s.relay.tls;
    let agent = s.relay.joined_agent();
    let name = agent.as_ref().and_then(|a| a.tls_zone().map(|zone| format!("{}.{zone}", a.id())));
    tls.observe(agent.is_some(), name, browser);
    if let Some(name) = tls.due() {
        tracing::info!("relais : demande du certificat de bout en bout pour {name}");
        let state = s.clone();
        tls.spawn_obtain(name, move |_| state.relay.wake());
    }
    let server = settings.server();
    let latched = settings.e2e.as_deref() == Some(server.as_str());
    if tls.ready() && !latched {
        let name = tls.name().unwrap_or_default();
        if s.update_settings(|st| st.relay.e2e = Some(server.clone())).is_ok() {
            tracing::info!("relais : Admin à distance de bout en bout avec {server} ({name})");
            s.activity.event("info", Msg::new("events.remoteAdminE2e").with("name", name));
            // Les sessions à distance ouvertes en clair ne valent plus.
            s.auth.close_remote_sessions_except_e2e();
        }
    }
    if latched && settings.e2e_suspended.is_none() && agent.is_some() && tls.zone_missing() {
        tracing::warn!("relais : {server} n'annonce plus la zone de bout en bout ; Admin à distance suspendu");
        if s.update_settings(|st| st.relay.e2e_suspended = Some("lost".into())).is_ok() {
            s.activity.event("warn", Msg::new("events.remoteAdminLost"));
            s.auth.close_remote_sessions();
        }
    }
    // L'écran a sa propre suspension, même avec « Admin à distance » coupé.
    if latched && agent.is_some() && tls.zone_missing() && crate::screen::has_keys(s) {
        suspend_screens(s, "lost", &[]);
    }
    if let Some(name) = tls.ct_due() {
        let state = s.clone();
        tls.spawn_ct_check(name.clone(), move |foreign| {
            tracing::warn!("relais : certificat(s) inconnu(s) pour {name} dans les journaux publics ({}) ; Admin à distance et écran suspendus", foreign.join(", "));
            suspend_screens(&state, "foreign", &foreign);
            if state.update_settings(|st| st.relay.e2e_suspended = Some("foreign".into())).is_ok() {
                state.activity.event("warn", Msg::new("events.remoteAdminForeign").with("name", name));
                state.auth.close_remote_sessions();
            }
        });
    }
}

/// Suspend l'ouverture de l'écran dans un navigateur, et finit les sessions en cours.
fn suspend_screens(s: &AppState, why: &str, serials: &[String]) {
    if !s.screens.keys.suspend(why, serials) {
        return;
    }
    tracing::warn!("écran : ouverture dans un navigateur suspendue ({why})");
    s.activity.event("warn", Msg::new("events.screenSuspended"));
    // La veille le ferait à la seconde ; ici, aussitôt. Appelé aussi depuis un fil sans exécuteur.
    if tokio::runtime::Handle::try_current().is_ok() {
        crate::screen::end_all(s, crate::screen::End::Suspended);
    }
}

/// « Admin à distance » vaut-il pour un navigateur arrivé par cette voie ? `Err` : le code et le
/// texte du refus. De bout en bout (`browser_tls`) toujours ; déchiffré par le relais
/// (`admin_http`) seulement si la Station n'a jamais été de bout en bout avec ce relais.
pub fn remote_admin_for(s: &AppState, kind: StreamKind) -> Result<(), (&'static str, Msg)> {
    if !matches!(kind, StreamKind::AdminHttp | StreamKind::BrowserTls) || !crate::accounts::remote_admin_on(s) {
        return Err(("remote_admin_off", Msg::new("accounts.remoteAdminOff")));
    }
    let settings = s.settings.lock().unwrap().relay.clone();
    if settings.e2e_suspended.is_some() {
        return Err(("remote_admin_suspended", Msg::new("accounts.remoteAdminSuspended")));
    }
    if kind == StreamKind::AdminHttp && settings.e2e.as_deref() == Some(settings.server().as_str()) {
        return Err(("remote_admin_e2e", Msg::new("accounts.remoteAdminE2e")));
    }
    Ok(())
}

/// Les adresses d'Admin sur le réseau (`https://192.168.1.20:8443`).
fn admin_lan(s: &AppState) -> Vec<String> {
    let scheme = if s.secure_cookies { "https" } else { "http" };
    crate::tls::lan_ip().map(|ip| vec![format!("{scheme}://{ip}:{}", s.listen_port)]).unwrap_or_default()
}

fn start(s: &AppState, router: &Router, relay: RelayAddr) {
    let Some(identity) = s.relay.identity() else { return };
    let Some(admin_fp) = s.tls_fingerprint.clone() else {
        tracing::warn!("relais : pas d'empreinte d'Admin, connexion impossible");
        return;
    };
    let acceptor = match tls_acceptor(&s.data_dir) {
        Ok(a) => Some(a),
        Err(e) => {
            tracing::warn!("relais : certificat d'Admin illisible, les apps ne passeront pas : {e:#}");
            None
        }
    };
    let force_tcp = std::env::var("KYBERNOW_RELAY_TCP").is_ok_and(|v| v == "1");
    #[cfg(not(test))]
    let (dial, roots) = (relay.clone(), None);
    #[cfg(test)]
    let (dial, roots) = trial_relay(&relay);
    let (agent, incoming) = Agent::start(AgentConfig {
        relay: dial,
        identity,
        admin_fp,
        version: env!("CARGO_PKG_VERSION").into(),
        roots,
        force_tcp,
        browser_tls: true,
        net: kybernow_tunnel::direct::SystemNet::shared(),
    });
    let agent = Arc::new(agent);
    tracing::info!("relais : connexion à {relay} (Station {})", agent.id());
    tokio::spawn(log_states(s.clone(), agent.subscribe(), relay.to_string()));
    let serve = tokio::spawn(serve_incoming(s.clone(), router.clone(), incoming, acceptor));
    *s.relay.running.lock().unwrap() = Some(Running { relay, agent, serve });
}

/// Le relais local d'un essai (`station_essai.rs`) : où le joindre (`KN_ESSAI_JOINDRE`) et l'autorité de son
/// certificat (`KN_ESSAI_AUTORITE`, PEM). Dans les essais seulement : le programme livré n'a que les autorités du web.
#[cfg(test)]
fn trial_relay(relay: &RelayAddr) -> (RelayAddr, Option<Arc<rustls::RootCertStore>>) {
    use rustls::pki_types::pem::PemObject;
    let dial = std::env::var("KN_ESSAI_JOINDRE").ok().map(|a| a.parse().expect("KN_ESSAI_JOINDRE"));
    let roots = std::env::var("KN_ESSAI_AUTORITE").ok().map(|path| {
        let mut roots = rustls::RootCertStore::empty();
        roots.add(rustls::pki_types::CertificateDer::from_pem_file(path).expect("KN_ESSAI_AUTORITE")).unwrap();
        Arc::new(roots)
    });
    (dial.unwrap_or_else(|| relay.clone()), roots)
}

/// Les passages de l'agent d'un état à l'autre, dans le journal.
/// Une fois joint, la veille repasse aussitôt pour réserver le code du partage.
async fn log_states(s: AppState, mut states: tokio::sync::watch::Receiver<AgentState>, relay: String) {
    while states.changed().await.is_ok() {
        let state = states.borrow().clone();
        match state {
            AgentState::Joined { transport } => {
                tracing::info!("relais : {relay} joint ({})", transport.as_str());
                s.relay.wake();
                s.relay.on_joined(&s);
            }
            AgentState::Unreachable { reason } => tracing::info!("relais : {relay} injoignable ({reason})"),
            AgentState::Stopped => tracing::info!("relais : agent arrêté"),
            AgentState::Connecting => {}
        }
    }
}

/// Le code du partage tenu chez le relais : réservé (le même s'il est libre,
/// sinon le relais en donne un autre, que le partage prend), et les codes
/// d'avant rendus.
async fn sync_codes(s: &AppState) {
    let Some(agent) = s.relay.joined_agent() else { return };
    // Le code du partage et celui du prêt (docs/pret.md, « Codes »).
    // … et ceux des invitations (docs/invitations.md).
    // Un partage ouvert pour regarder n'a pas de code à tenir.
    let wanted: Vec<String> = s.share.snapshot().filter(|snap| snap.watch.is_none()).map(|snap| snap.code).into_iter().chain(s.lend.code_value()).chain(s.invites.codes()).collect();
    for held in agent.codes() {
        if !wanted.contains(&held) {
            agent.release(&held);
        }
    }
    for code in wanted {
        if agent.codes().contains(&code) {
            continue;
        }
        if s.relay.reserve_failed.lock().unwrap().is_some_and(|t| t.elapsed() < RESERVE_RETRY) {
            return;
        }
        match agent.reserve(Some(&code)).await {
            Ok(got) if got != code => {
                if s.share.replace_code(&code, &got) || s.lend.replace_code(&code, &got) || s.invites.replace_code(&code, &got) {
                    tracing::info!("relais : code pris ailleurs, nouveau code réservé");
                } else {
                    agent.release(&got);
                }
            }
            Ok(_) => {}
            Err(e) => {
                tracing::warn!("relais : code non réservé : {e}");
                *s.relay.reserve_failed.lock().unwrap() = Some(Instant::now());
            }
        }
    }
}

// --- Ce qui arrive du relais ------------------------------------------------------------

fn tls_acceptor(data_dir: &Path) -> anyhow::Result<tokio_rustls::TlsAcceptor> {
    use rustls::pki_types::pem::PemObject;
    use rustls::pki_types::{CertificateDer, PrivateKeyDer};
    let dir = data_dir.join("tls");
    let certs = CertificateDer::pem_file_iter(dir.join("cert.pem"))?.collect::<Result<Vec<_>, _>>()?;
    let key = PrivateKeyDer::from_pem_file(dir.join("key.pem"))?;
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(certs, key)?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(tokio_rustls::TlsAcceptor::from(Arc::new(config)))
}

async fn serve_incoming(s: AppState, router: Router, mut incoming: mpsc::Receiver<Incoming>, acceptor: Option<tokio_rustls::TlsAcceptor>) {
    let browser_acceptor = match s.relay.tls.acceptor() {
        Ok(a) => Some(a),
        Err(e) => {
            tracing::warn!("relais : TLS de bout en bout impossible : {e:#}");
            None
        }
    };
    while let Some(event) = incoming.recv().await {
        match event {
            Incoming::Stream { header, stream } => match header.kind {
                StreamKind::AdminTls => {
                    let Some(acceptor) = acceptor.clone() else { continue };
                    let router = router.clone();
                    tokio::spawn(async move {
                        match tokio::time::timeout(HANDSHAKE_TIMEOUT, acceptor.accept(stream)).await {
                            Ok(Ok(tls)) => serve_http(tls, router, header).await,
                            Ok(Err(e)) => tracing::debug!("relais : TLS refusé pour {} : {e}", header.client),
                            Err(_) => tracing::debug!("relais : TLS trop lent pour {}", header.client),
                        }
                    });
                }
                StreamKind::AdminHttp => {
                    tokio::spawn(serve_http(stream, router.clone(), header));
                }
                // Un navigateur (ou l'autorité de certification, pour le défi) : TLS sur la clé de la Station.
                StreamKind::BrowserTls => {
                    let Some(acceptor) = browser_acceptor.clone() else { continue };
                    let router = router.clone();
                    tokio::spawn(async move {
                        match tokio::time::timeout(HANDSHAKE_TIMEOUT, acceptor.accept(stream)).await {
                            Ok(Ok(tls)) if crate::relay_tls::is_acme(tls.get_ref().1.alpn_protocol()) => {
                                tracing::debug!("relais : défi TLS-ALPN-01 présenté");
                            }
                            Ok(Ok(tls)) => serve_http(tls, router, header).await,
                            Ok(Err(e)) => tracing::debug!("relais : TLS de bout en bout refusé pour {} : {e}", header.client),
                            Err(_) => tracing::debug!("relais : TLS de bout en bout trop lent pour {}", header.client),
                        }
                    });
                }
                StreamKind::KyberTcp => kyber_tcp(&s, &header, stream),
                StreamKind::ConsoleTcp => console_tcp(&s, &header, stream),
            },
            Incoming::Flow(req) if req.console.is_some() => console_flow(&s, req),
            Incoming::Flow(req) => kyber_flow(&s, req),
            Incoming::ClientGone { client } => tracing::debug!("relais : {client} n'a plus de connexion"),
            Incoming::Attached(a) => crate::accounts::on_attached(&s, *a),
            Incoming::Detached => crate::accounts::on_detached(&s),
            Incoming::AccessCheck { account, at } => crate::accounts::access_changed(&s, account.as_deref(), at),
            Incoming::Direct { client, stream } => {
                let Some(acceptor) = acceptor.clone() else { continue };
                // Aucune adresse à retenir : celle de l'app ne doit se lire nulle part.
                let header = StreamHeader::new(StreamKind::AdminTls, client, OUTSIDE.into(), None);
                let router = router.clone().layer(axum::Extension(crate::direct::Here));
                tokio::spawn(async move {
                    if let Ok(Ok(tls)) = tokio::time::timeout(HANDSHAKE_TIMEOUT, acceptor.accept(stream)).await {
                        serve_http(tls, router, header).await;
                    }
                });
            }
            Incoming::ScreenCheck { account } => crate::screen::check_now(&s, account.as_deref()),
        }
    }
}

/// Sert une connexion HTTP/1.1 du relais avec le `Router` gardé : chaque
/// requête porte l'adresse du client (forcée hors de la boucle locale et des
/// adresses privées) et sa voie. WebSocket compris (mandataire vers Kyber).
pub(crate) async fn serve_http<I>(io: I, router: Router, header: StreamHeader)
where
    I: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let peer = SocketAddr::new(outside(header.ip), 0);
    let via = Via { kind: header.kind, client: header.client.clone() };
    let service = hyper::service::service_fn(move |mut req: hyper::Request<hyper::body::Incoming>| {
        req.extensions_mut().insert(ConnectInfo(peer));
        req.extensions_mut().insert(via.clone());
        tower::ServiceExt::oneshot(router.clone(), req.map(axum::body::Body::new))
    });
    let served = hyper::server::conn::http1::Builder::new()
        .timer(hyper_util::rt::TokioTimer::new())
        .header_read_timeout(HANDSHAKE_TIMEOUT)
        .serve_connection(hyper_util::rt::TokioIo::new(io), service)
        .with_upgrades()
        .await;
    if let Err(e) = served {
        tracing::debug!("relais : connexion de {} finie : {e}", header.client);
    }
}

/// Kyber par l'adresse du réseau local de l'ordinateur (jamais la boucle locale).
fn kyber_lan(s: &AppState) -> Option<(IpAddr, u16)> {
    let lan: IpAddr = crate::tls::lan_ip()?.parse().ok()?;
    if lan.is_loopback() || lan.is_unspecified() {
        return None;
    }
    Some((lan, s.kyber.port()?))
}

/// Un flux `kyber_tcp` (contrôle HTTPS de kycontroller, WebSocket) : relié à
/// Kyber depuis et vers l'adresse du réseau local, pour un client autorisé.
fn kyber_tcp<I>(s: &AppState, header: &StreamHeader, mut stream: I)
where
    I: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let Some(holder) = s.relay.owner(&header.client, None, header.holder.as_deref()) else {
        tracing::debug!("relais : {} n'est pas autorisé à joindre Kyber", header.client);
        return;
    };
    let Some((lan, port)) = kyber_lan(s) else {
        tracing::warn!("relais : adresse du réseau local ou port de Kyber inconnu");
        return;
    };
    let client = header.client.clone();
    let task = tokio::spawn(async move {
        let up = async {
            let socket = match lan {
                IpAddr::V4(_) => tokio::net::TcpSocket::new_v4()?,
                IpAddr::V6(_) => tokio::net::TcpSocket::new_v6()?,
            };
            socket.bind(SocketAddr::new(lan, 0))?;
            socket.connect(SocketAddr::new(lan, port)).await
        };
        match up.await {
            Ok(mut kyber) => {
                let _ = tokio::io::copy_bidirectional(&mut stream, &mut kyber).await;
            }
            Err(e) => tracing::warn!("relais : Kyber injoignable sur {lan}:{port} : {e}"),
        }
    });
    s.relay.track_tcp(&client, holder, task.abort_handle());
}

/// Un flux UDP vers Kyber (l'image) : accepté pour un client autorisé, de
/// l'adresse du réseau local vers Kyber à la même adresse.
fn kyber_flow(s: &AppState, req: FlowRequest) {
    let Some(holder) = s.relay.owner(&req.client, Some(req.key), req.holder.as_deref()) else {
        tracing::debug!("relais : flux UDP refusé à {}", req.client);
        req.refuse("not_authorized");
        return;
    };
    let Some((lan, port)) = kyber_lan(s) else {
        req.refuse("kyber");
        return;
    };
    let (client, key, wanted) = (req.client.clone(), req.key, req.holder.clone());
    // Noté avant : retiré à l'instant, il se ferme avec son porteur.
    s.relay.kyber_flows.lock().unwrap().insert((client.clone(), key), holder.clone());
    if let Err(e) = req.accept(SocketAddr::new(lan, 0), SocketAddr::new(lan, port), may_take_direct(&holder)) {
        tracing::warn!("relais : flux UDP de {client} vers Kyber impossible : {e}");
    }
    if s.relay.owner(&client, Some(key), wanted.as_deref()) != Some(holder)
        && let Some(agent) = s.relay.agent()
    {
        agent.close_flows(&client, &[key]);
    }
}

/// Pourquoi une console n'est pas jointe : les raisons du contrat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConsoleRefusal {
    NotAuthorized,
    Unknown,
    PortForbidden,
    /// Pas d'adresse sur le réseau local.
    Lan,
}

impl ConsoleRefusal {
    fn as_str(self) -> &'static str {
        match self {
            ConsoleRefusal::NotAuthorized => "not_authorized",
            ConsoleRefusal::Unknown => "console_unknown",
            ConsoleRefusal::PortForbidden => "port_forbidden",
            ConsoleRefusal::Lan => "lan",
        }
    }
}

/// D'où et vers où joindre cette console : l'adresse du réseau local de la
/// Station (port 0) et celle qu'Admin a trouvée pour cet identifiant, jamais
/// une adresse donnée par l'app ; seulement les ports de la lecture à distance.
fn console_route(s: &AppState, client: &str, target: &ConsoleTarget, tcp: bool) -> Result<(SocketAddr, SocketAddr), ConsoleRefusal> {
    if !s.relay.console_authorized(client) || !s.settings.lock().unwrap().relay.remote_access {
        return Err(ConsoleRefusal::NotAuthorized);
    }
    let Some(console) = s.consoles.addr_of(&target.host_id) else { return Err(ConsoleRefusal::Unknown) };
    if !kybernow_tunnel::console::allowed(target.port, tcp) {
        return Err(ConsoleRefusal::PortForbidden);
    }
    let lan: IpAddr = crate::tls::lan_ip().and_then(|ip| ip.parse().ok()).ok_or(ConsoleRefusal::Lan)?;
    if !lan.is_ipv4() || lan.is_loopback() || lan.is_unspecified() {
        return Err(ConsoleRefusal::Lan);
    }
    Ok((SocketAddr::new(lan, 0), SocketAddr::new(IpAddr::V4(console), target.port)))
}

/// Un flux `console_tcp` (session, canal de contrôle, association) : relié à
/// la console depuis l'adresse du réseau local, pour un client autorisé.
fn console_tcp<I>(s: &AppState, header: &StreamHeader, mut stream: I)
where
    I: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let Some(target) = header.console() else { return };
    let (bind, to) = match console_route(s, &header.client, &target, true) {
        Ok(r) => r,
        Err(why) => {
            tracing::debug!("relais : console refusée à {} ({})", header.client, why.as_str());
            return;
        }
    };
    let client = header.client.clone();
    let task = tokio::spawn(async move {
        let up = async {
            let socket = tokio::net::TcpSocket::new_v4()?;
            socket.bind(bind)?;
            socket.connect(to).await
        };
        match tokio::time::timeout(HANDSHAKE_TIMEOUT, up).await {
            Ok(Ok(mut console)) => {
                let _ = console.set_nodelay(true);
                let _ = tokio::io::copy_bidirectional(&mut stream, &mut console).await;
            }
            Ok(Err(e)) => tracing::info!("relais : console injoignable (port {}) : {e}", to.port()),
            Err(_) => tracing::info!("relais : console muette (port {})", to.port()),
        }
    });
    s.relay.track_console_tcp(&client, task.abort_handle());
}

/// Un flux UDP vers une console (Takion, état, réveil, recherche de
/// l'association) : accepté pour un client autorisé, vers l'adresse trouvée
/// par Admin. Le socket est gardé 25 s après une coupure, comme vers Kyber.
fn console_flow(s: &AppState, req: FlowRequest) {
    let Some(target) = req.console.clone() else { return req.refuse("bad_request") };
    match console_route(s, &req.client, &target, false) {
        Ok((bind, to)) => {
            let client = req.client.clone();
            if let Err(e) = req.accept(bind, to, true) {
                tracing::warn!("relais : flux UDP de {client} vers la console impossible : {e}");
            }
        }
        Err(why) => {
            tracing::debug!("relais : flux vers la console refusé à {} ({})", req.client, why.as_str());
            req.refuse(why.as_str());
        }
    }
}

// --- Garde : ce que le relais peut atteindre ------------------------------------------

/// Les chemins, selon qui peut les atteindre par le relais.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// Un invité, quand un partage est ouvert (le code, le secret ou le
    /// cookie font le reste).
    Guest,
    /// Le mandataire vers Kyber du client web : un invité accepté (cookie),
    /// partage ouvert.
    Kyber,
    /// Un appareil appairé (compte Basic) ou un compte KyberNow (jeton),
    /// seulement avec « Accès hors de chez vous ».
    Device,
    /// Redémarrer et mettre à jour la Station : un compte KyberNow qui a le
    /// droit Administrer (docs/comptes.md), jamais un compte Kyber.
    StationAdmin,
    /// Les réglages du quotidien (docs/droits.md) : comme [`Class::Device`],
    /// par le tunnel des apps seulement (chiffré de bout en bout, jamais une
    /// page servie par le relais) ; la route vérifie le rôle de l'appareil.
    /// Aussi les titres de l'accueil (docs/titres.md) : la liste des jeux
    /// d'une personne ne passe pas en clair chez le relais.
    Settings,
    /// L'ami d'un prêt (code ou compte d'ami), quand le prêt est activé.
    Lend,
    /// Un appareil invité (code et mot de passe d'une invitation), quand
    /// une invitation est ouverte et l'accès hors de chez vous actif.
    Invite,
    /// La connexion à distance avec KyberNow (`/api/login/kybernow/start` et son retour), seulement avec
    /// « Admin à distance » (docs/comptes.md, « Admin depuis KyberNow Share »).
    RemoteLogin,
    /// L'ajout d'une clé (le code tiré sur place), de bout en bout seulement.
    RemoteKey,
    /// Ouvrir l'écran dans un navigateur (docs/ouvrir-dans-le-navigateur.md), de bout en bout seulement :
    /// la route vérifie le jeton d'écran et la clé.
    ScreenLogin,
    /// Une session d'écran, et elle seule.
    Screen,
    /// Jamais par le relais.
    Never,
}

pub fn class_of(method: &Method, path: &str) -> Class {
    let read = method == Method::GET || method == Method::HEAD;
    match path {
        "/api/session" if read => return Class::Guest,
        "/api/login/kybernow/start" | "/api/login/kybernow" if read => return Class::RemoteLogin,
        // Le même retour, jeton en formulaire (jamais dans l'adresse).
        "/api/login/kybernow/return" if method == Method::POST => return Class::RemoteLogin,
        // La clé d'Admin à distance (STWIN-17) : demandée à l'ouverture, ajoutée avec un code tiré sur place.
        "/api/login/key" | "/api/login/key/options" if method == Method::POST => return Class::RemoteLogin,
        "/api/login/key/add" if read || method == Method::POST => return Class::RemoteKey,
        "/api/login/key/add/options" if method == Method::POST => return Class::RemoteKey,
        "/api/login/ecran" if read || method == Method::POST => return Class::ScreenLogin,
        "/api/login/ecran/start" if read => return Class::ScreenLogin,
        "/api/login/ecran/cle" if method == Method::POST => return Class::ScreenLogin,
        "/api/ecran/session" if read || method == Method::DELETE => return Class::Screen,
        "/api/ecran/prepare" | "/api/ecran/beat" | "/api/ecran/end" | "/api/ecran/watch" | "/api/ecran/join" if method == Method::POST => return Class::Screen,
        "/api/share/join" | "/api/share/wait" | "/api/share/beat" | "/api/share/quality" | "/api/share/leave" => return Class::Guest,
        // Les titres que l'hôte montre à ses invités (docs/titres.md) : la route
        // refuse elle-même une page servie par le relais.
        "/api/share/titles" => return Class::Guest,
        // « Écran » de qui regarde : le secret de l'invité, comme `quality`
        // (`/api/share/watch` lui-même demande le jeton d'un compte : `Device`).
        "/api/share/watch/display" => return Class::Guest,
        // L'ami d'un prêt (docs/pret.md) : code ou compte d'ami, puis son secret.
        "/api/lend/status" | "/api/lend/borrow" | "/api/lend/wait" | "/api/lend/beat" | "/api/lend/leave" | "/api/lend/titles" => return Class::Lend,
        // L'appareil invité (docs/invitations.md) : code, puis mot de passe.
        "/api/pair/invite" => return Class::Invite,
        _ => {}
    }
    // L'hôte d'un prêt : un appareil appairé, comme les routes de l'hôte du partage.
    if path == "/api/lend" || path == "/api/lend/code" || path == "/api/lend/take-back" || path.starts_with("/api/lend/requests/") {
        return Class::Device;
    }
    // Ni redémarrage ni mise à jour de la Station (ni sa vérification) hors de
    // chez soi avec un compte Kyber : une action lourde, qu'on fait sur place ou
    // dans Admin ; seul un compte KyberNow qui a le droit Administrer le peut.
    if matches!(path, "/api/stream/station/restart" | "/api/stream/station/update" | "/api/stream/station/check") {
        return Class::StationAdmin;
    }
    if path.starts_with("/api/stream/station/") {
        return Class::Never;
    }
    // Les appareils proches (docs/ecran-en-plus.md) : un jeton y passe, jamais
    // par une page que sert le relais.
    if path == "/api/stream/near" || path.starts_with("/api/stream/near/") {
        return Class::Settings;
    }
    if path == "/api/share" || path.starts_with("/api/share/") || path.starts_with("/api/stream/") {
        return Class::Device;
    }
    if path == "/api/computer" || path.starts_with("/api/computer/") || path == "/api/titles" || path.starts_with("/api/titles/") {
        return Class::Settings;
    }
    // Un défi pour la clé d'un appareil (docs/droits.md) : une page n'a pas de clé.
    if path == "/api/device/challenge" {
        return Class::Settings;
    }
    // Réveiller un autre ordinateur (docs/reveil.md) : le laissez-passer ne passe
    // que par le tunnel des apps.
    if path == "/api/wake" {
        return Class::Settings;
    }
    // Consoles PlayStation du réseau (docs/relais.md) : un appareil appairé.
    if path == "/api/consoles" || path == "/api/consoles/beat" {
        return Class::Device;
    }
    if path == "/api" || path.starts_with("/api/") {
        return Class::Never;
    }
    if crate::kyber_proxy::is_kyber_path(path) {
        return Class::Kyber;
    }
    if read && (path == "/link" || path.starts_with("/link/") || path.starts_with("/assets/") || path == "/favicon.svg") {
        return Class::Guest;
    }
    Class::Never
}

fn refusal(status: StatusCode, code: &str, msg: Msg) -> Response {
    (status, Json(json!({ "error": msg.text(), "code": code }))).into_response()
}

/// Le partage est fermé : rien à atteindre pour un invité.
fn no_share(path: &str) -> Response {
    if path.starts_with("/api/") {
        (StatusCode::NOT_FOUND, Json(json!({ "error": "no_share" }))).into_response()
    } else {
        (StatusCode::NOT_FOUND, Msg::new("share.noShare").text()).into_response()
    }
}

/// Le cookie de session d'Admin ne vaut jamais par le relais : il est retiré
/// avant tout le reste (le cookie d'un invité reste).
fn strip_console_cookie(headers: &mut HeaderMap) {
    strip_cookies(headers, &[crate::auth::COOKIE]);
}

fn strip_cookies(headers: &mut HeaderMap, names: &[&str]) {
    let kept: Vec<HeaderValue> = headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .map(|v| {
            v.split(';')
                .map(str::trim)
                .filter(|c| !c.is_empty() && c.split_once('=').is_none_or(|(k, _)| !names.contains(&k.trim())))
                .collect::<Vec<_>>()
                .join("; ")
        })
        .filter(|v| !v.is_empty())
        .filter_map(|v| HeaderValue::from_str(&v).ok())
        .collect();
    headers.remove(header::COOKIE);
    for v in kept {
        headers.append(header::COOKIE, v);
    }
}

/// La garde d'une session d'écran : ses routes, sa page, les fichiers de la page et Kyber. Rien d'autre.
async fn screen_guard(mut req: Request, next: Next, kind: Option<StreamKind>, me: Option<crate::screen::Me>) -> Response {
    let path = req.uri().path().to_string();
    let class = class_of(req.method(), &path);
    let opens = match class {
        Class::ScreenLogin | Class::Screen => kind == Some(StreamKind::BrowserTls),
        // Kyber : seulement avec le bureau ouvert ou une place prise ; et l'image, par le relais, en
        // WebSocket seulement.
        Class::Kyber => path != "/kymux/start_mux" && me.as_ref().is_some_and(|m| m.on_screen),
        Class::Guest => true,
        _ => false,
    };
    if !opens {
        return refusal(StatusCode::FORBIDDEN, "relay_forbidden", Msg::new("relay.forbidden"));
    }
    if me.is_some() && crate::screen::wants_mode(req.method(), req.uri()) {
        return (StatusCode::SEE_OTHER, [(header::LOCATION, crate::screen::PAGE), (header::CACHE_CONTROL, "no-store")]).into_response();
    }
    // Ouvrir l'écran ferme la session d'Admin de ce navigateur : la route la reçoit à part, jamais en cookie.
    let admin = crate::auth::remote_session_token(req.headers());
    strip_cookies(req.headers_mut(), &[crate::auth::COOKIE, crate::auth::REMOTE_COOKIE]);
    req.headers_mut().remove(header::AUTHORIZATION);
    if path == "/api/login/ecran/cle"
        && let Some(token) = admin
    {
        req.extensions_mut().insert(crate::screen::AdminOfBrowser(token));
    }
    if let Some(me) = me {
        req.extensions_mut().insert(me);
    }
    next.run(req).await
}

/// `relay_guard` : posé sur le `Router` que sert l'agent. N'ouvre que ce que
/// docs/relais.md permet par le relais ; tout le reste : 403.
pub async fn guard(State(s): State<AppState>, req: Request, next: Next) -> Response {
    if req.extensions().get::<crate::direct::Here>().is_some() {
        if let Err(refused) = crate::direct::gate(&s, &req) {
            return refused;
        }
        let left = crate::accounts::token_left(&s, req.headers());
        let client = req.extensions().get::<Via>().map(|v| v.client.clone()).unwrap_or_default();
        let answer = guarded(s.clone(), req, next).await;
        crate::direct::beaten(&s, &client, left);
        return answer;
    }
    guarded(s, req, next).await
}

async fn guarded(s: AppState, mut req: Request, next: Next) -> Response {
    // « Admin à distance » : une session ouverte par le relais (jeton `via: "relay"`, passkey) ouvre tout
    // Admin à ce navigateur ; son cookie `__Host-` devient le cookie de session pour la suite.
    let kind = req.extensions().get::<Via>().map(|v| v.kind);
    let browser = matches!(kind, Some(StreamKind::AdminHttp | StreamKind::BrowserTls));
    let e2e = kind == Some(StreamKind::BrowserTls);
    // L'écran d'abord : ses routes, et la page et Kyber pour qui a une session d'écran, ne lisent que son
    // cookie. Admin est sur la même origine : rien de lui n'arrive jusque-là.
    let screen_path = crate::screen::is_screen_path(req.uri().path());
    if screen_path || crate::screen::is_page_path(req.uri().path(), class_of(req.method(), req.uri().path())) {
        let screen = crate::screen::session_of(&s, req.method(), kind, req.headers());
        if screen_path || screen.is_some() {
            return screen_guard(req, next, kind, screen).await;
        }
    }
    if let Some(kind) = kind.filter(|_| browser)
        && let Some(token) = crate::auth::remote_session_token(req.headers())
        && remote_admin_for(&s, kind).is_ok()
        && s.auth.remote_session_valid(&token, e2e)
    {
        strip_console_cookie(req.headers_mut());
        if let Ok(v) = HeaderValue::from_str(&format!("{}={token}", crate::auth::COOKIE)) {
            req.headers_mut().append(header::COOKIE, v);
        }
        return next.run(req).await;
    }
    strip_console_cookie(req.headers_mut());
    let path = req.uri().path().to_string();
    match class_of(req.method(), &path) {
        Class::Guest => {
            // Partage fermé : ni code à essayer, ni page à servir. Le signe de
            // vie, l'attente et le départ passent (« arrêté », pendant une minute).
            // Les pages servent aussi l'ami d'un prêt quand le prêt est activé,
            // et « Rejoindre » essaie un code de prêt (`"lend": true`, puis `borrow`).
            let lending = s.settings.lock().unwrap().lend.enabled;
            let pages_open = s.share.is_open() || lending || crate::screen::just_ended(&s, req.method(), kind, req.headers());
            // Un code d'invitation se dit aussi par « Rejoindre » (`"invite": true`).
            let join_open = s.share.is_open() || (lending && s.lend.code().is_some()) || s.invites.any_active();
            if (path == "/api/share/join" && !join_open) || (!path.starts_with("/api/") && !pages_open) {
                return no_share(&path);
            }
        }
        Class::Lend => {
            if !s.settings.lock().unwrap().lend.enabled {
                return (StatusCode::SERVICE_UNAVAILABLE, Json(json!({ "error": "off" }))).into_response();
            }
        }
        Class::Invite => {
            if !s.invites.any_active() {
                return (StatusCode::NOT_FOUND, Json(json!({ "error": "no_invite" }))).into_response();
            }
            // L'appareil ajouté de loin se connectera par le relais.
            if !s.settings.lock().unwrap().relay.remote_access {
                return refusal(StatusCode::FORBIDDEN, "remote_access_off", Msg::new("relay.accessOff"));
            }
        }
        Class::Kyber => {
            // Un invité du partage, ou l'ami d'un prêt (son cookie fait le reste).
            if !s.share.is_open() && s.lend.loan().is_none() {
                return no_share(&path);
            }
            // L'image du navigateur par le relais : en WebSocket seulement,
            // jamais en WebTransport vers le port de Kyber.
            if path == "/kymux/start_mux" {
                return refusal(StatusCode::FORBIDDEN, "relay_forbidden", Msg::new("relay.forbidden"));
            }
        }
        Class::Device | Class::StationAdmin | Class::Settings => {
            if !s.settings.lock().unwrap().relay.remote_access {
                return refusal(StatusCode::FORBIDDEN, "remote_access_off", Msg::new("relay.accessOff"));
            }
            let class = class_of(req.method(), &path);
            if class == Class::Settings && kind != Some(StreamKind::AdminTls) {
                return refusal(StatusCode::FORBIDDEN, "relay_forbidden", Msg::new("relay.forbidden"));
            }
            let station_admin = class == Class::StationAdmin;
            // Sans jeton KyberNow, redémarrer et mettre à jour restent fermés par le relais.
            if station_admin && crate::accounts::bearer(req.headers()).is_none() {
                return refusal(StatusCode::FORBIDDEN, "relay_forbidden", Msg::new("relay.forbidden"));
            }
            // L'adresse donnée par le relais (déjà forcée hors des adresses locales).
            let ip = req.extensions().get::<ConnectInfo<SocketAddr>>().map_or(IpAddr::V6(OUTSIDE), |c| c.0.ip());
            if let Err(wait) = s.relay.begin_attempt_at(ip, Instant::now()) {
                let seconds = wait.as_secs().max(1);
                let mut res = (
                    StatusCode::TOO_MANY_REQUESTS,
                    Json(json!({ "error": Msg::new("relay.locked").text(), "code": "locked", "retry_after": seconds })),
                )
                    .into_response();
                res.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from(seconds));
                return res;
            }
            // Vérifié sans rien attendre entre le début et la fin de l'essai :
            // le jeton d'un compte KyberNow (chaque route vérifie ensuite son
            // droit ; le droit Administrer ici pour la Station), sinon le compte Kyber.
            let need = station_admin.then_some(Right::Admin);
            let denied = match crate::accounts::authorize(&s, req.headers(), need, Use::Reusable, true) {
                Some(found) => found.err().map(Some),
                None => crate::api::stream_user(&s, req.headers()).err().map(|_| None),
            };
            // Un jeton signé par le relais, refusé pour ses seules dates (horloge de ce PC
            // décalée), n'est pas un essai au hasard : il ne compte pas pour le blocage
            // (retour du 17/12/2026 : l'adresse de l'utilisateur bloquée 10 min).
            let dated = matches!(
                denied,
                Some(Some(crate::accounts::Denied::Token(kybernow_tunnel::access::AccessError::NotYetValid | kybernow_tunnel::access::AccessError::Expired)))
            );
            let ok = denied.is_none() || dated;
            match s.relay.end_attempt_at(ip, ok, Instant::now()) {
                Some(Blocked::All) => {
                    tracing::warn!("relais : {LOCK_AFTER_ALL} comptes refusés en 10 min, tout l'accès hors de chez vous bloqué 10 min");
                    s.activity.event("warn", Msg::new("events.relayLocked"));
                }
                Some(Blocked::Address) => {
                    tracing::warn!("relais : {LOCK_AFTER} comptes refusés depuis {ip}, cette adresse est bloquée 10 min");
                    s.activity.event("warn", Msg::new("events.relayLockedAddress").with("address", ip_key(ip).to_string()));
                }
                None => {}
            }
            if let Some(denied) = denied {
                tokio::time::sleep(FAILED_TRY_DELAY).await;
                return match denied {
                    Some(d) => d.response(),
                    None => refusal(StatusCode::UNAUTHORIZED, "unauthorized", Msg::new("api.kyberCredentials")),
                };
            }
        }
        Class::RemoteLogin => {
            if let Err((code, msg)) = kind.map_or(Err(("remote_admin_off", Msg::new("accounts.remoteAdminOff"))), |k| remote_admin_for(&s, k)) {
                return refusal(StatusCode::FORBIDDEN, code, msg);
            }
        }
        Class::RemoteKey => {
            // Seulement de bout en bout : la page et la cérémonie, servies par la Station elle-même.
            if kind != Some(StreamKind::BrowserTls) {
                return refusal(StatusCode::FORBIDDEN, "relay_forbidden", Msg::new("relay.forbidden"));
            }
        }
        // Prises en charge plus haut ([`screen_guard`]).
        Class::ScreenLogin | Class::Screen | Class::Never => return refusal(StatusCode::FORBIDDEN, "relay_forbidden", Msg::new("relay.forbidden")),
    }
    next.run(req).await
}

// --- Réglages : GET/PUT /api/relay (session d'Admin) ------------------------------------

#[derive(Deserialize)]
pub struct RelayBody {
    #[serde(default)]
    server: Option<String>,
    #[serde(default)]
    remote_access: Option<bool>,
    #[serde(default)]
    remote_admin: Option<bool>,
    /// « Connexion directe » ([`crate::direct`]).
    #[serde(default)]
    direct: Option<bool>,
}

pub async fn get_relay(State(s): State<AppState>, via: Option<axum::Extension<Via>>) -> Json<Value> {
    let mut status = s.relay.status(&s);
    // Ouvert à distance : « Admin à distance » ne s'allume pas d'ici.
    status["via_relay"] = json!(via.is_some());
    Json(status)
}

pub async fn put_relay(State(s): State<AppState>, via: Option<axum::Extension<Via>>, Json(body): Json<RelayBody>) -> Response {
    // « Admin à distance » ne s'allume que sur le réseau ; il se coupe de partout.
    if via.is_some() && body.remote_admin == Some(true) {
        return refusal(StatusCode::FORBIDDEN, "network_only", Msg::new("accounts.networkOnly"));
    }
    let server = match body.server.as_deref().map(normalize_server) {
        Some(Err(msg)) => return (StatusCode::BAD_REQUEST, Json(json!({ "error": msg.text() }))).into_response(),
        Some(Ok(server)) => Some(server),
        None => None,
    };
    let before = s.settings.lock().unwrap().relay.clone();
    let saved = s.update_settings(|settings| {
        if let Some(server) = server {
            settings.relay.server = if server == DEFAULT_SERVER { None } else { Some(server) };
        }
        if let Some(on) = body.remote_access {
            settings.relay.remote_access = on;
        }
        if let Some(on) = body.direct {
            settings.relay.direct = on;
        }
        if let Some(on) = body.remote_admin {
            // Rallumé sur place : l'accord de l'hôte lève la suspension et la marque de bout en bout
            // (elle revient d'elle-même dès que le relais refait passer le TLS).
            if on && !settings.relay.remote_admin {
                settings.relay.e2e = None;
                settings.relay.e2e_suspended = None;
            }
            settings.relay.remote_admin = on;
        }
        // Un autre relais : rien de ce qui valait avec l'ancien. L'accord pour la
        // connexion directe non plus : c'est lui qui met les appareils en contact.
        if settings.relay.server() != before.server() {
            settings.relay.direct = false;
        }
        if settings.relay.e2e.as_deref().is_some_and(|e| e != settings.relay.server()) {
            settings.relay.e2e = None;
            settings.relay.e2e_suspended = None;
        }
    });
    if let Err(e) = saved {
        return crate::api::ApiError::from(e).into_response();
    }
    let after = s.settings.lock().unwrap().relay.clone();
    if before.remote_admin != after.remote_admin {
        tracing::info!("relais : Admin à distance {}", if after.remote_admin { "allumé" } else { "coupé" });
        let key = if after.remote_admin { "events.remoteAdminOn" } else { "events.remoteAdminOff" };
        s.activity.event("info", Msg::new(key));
    }
    // Admin à distance coupé (ou l'accès hors de chez vous) : les sessions à distance se ferment.
    if !(after.remote_admin && after.remote_access) {
        s.auth.close_remote_sessions();
    }
    if before.server() != after.server() {
        tracing::info!("relais : adresse réglée à « {} »", after.server());
    }
    if before.remote_access != after.remote_access {
        tracing::info!("relais : accès hors de chez vous {}", if after.remote_access { "activé" } else { "coupé" });
        let key = if after.remote_access { "events.relayAccessOn" } else { "events.relayAccessOff" };
        s.activity.event("info", Msg::new(key));
        if !after.remote_access {
            crate::cut::access(&s, &Who::Away, Why::Off).await;
        }
    }
    if before.direct != after.direct {
        crate::direct::applied(&s, after.direct);
    }
    s.relay.wake();
    let mut status = s.relay.status(&s);
    status["via_relay"] = json!(via.is_some());
    Json(status).into_response()
}

/// Le `Router` servi par l'agent : le même que sur le réseau, sous [`guard`].
pub fn router(state: AppState) -> Router {
    Router::new()
        .merge(crate::api::router(state.clone()))
        .fallback(crate::web)
        .layer(axum::middleware::from_fn_with_state(state.clone(), guard))
        .layer(axum::middleware::from_fn(crate::i18n::scope))
        .with_state(state)
}

#[cfg(all(test, not(windows)))]
mod tests {
    use std::net::Ipv4Addr;

    use axum::body::Body;
    use axum::routing::get;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    #[test]
    fn une_adresse_du_relais_ne_passe_jamais_pour_locale() {
        for ip in [
            "127.0.0.1", "10.1.2.3", "172.16.0.9", "192.168.1.20", "169.254.3.4", "0.0.0.0", "100.64.1.1", "::1", "::", "fd12::1", "fe80::1",
            "::ffff:127.0.0.1", "::ffff:192.168.1.5",
        ] {
            let got = outside(ip.parse().unwrap());
            assert_eq!(got, IpAddr::V6(OUTSIDE), "{ip}");
            assert!(!got.is_loopback(), "{ip}");
        }
        for ip in ["82.66.39.160", "2a01:e0a::1", "100.128.0.1"] {
            assert_eq!(outside(ip.parse().unwrap()), ip.parse::<IpAddr>().unwrap(), "{ip}");
        }
        // Une adresse projetée revient à sa forme IPv4.
        assert_eq!(outside("::ffff:82.66.39.160".parse().unwrap()), IpAddr::V4(Ipv4Addr::new(82, 66, 39, 160)));
    }

    #[test]
    fn la_garde_ne_laisse_passer_que_le_partage_et_les_appareils() {
        let get = Method::GET;
        let post = Method::POST;
        for (m, p) in [(&post, "/api/share/join"), (&post, "/api/share/wait"), (&post, "/api/share/beat"), (&post, "/api/share/quality"), (&post, "/api/share/leave"), (&post, "/api/share/watch/display"), (&get, "/api/session"), (&get, "/link/"), (&get, "/link/kyclient_wasm.js"), (&get, "/assets/link-1.js"), (&get, "/favicon.svg")] {
            assert_eq!(class_of(m, p), Class::Guest, "{m} {p}");
        }
        for p in ["/api/lend/status", "/api/lend/borrow", "/api/lend/wait", "/api/lend/beat", "/api/lend/leave"] {
            assert_eq!(class_of(&post, p), Class::Lend, "{p}");
        }
        assert_eq!(class_of(&post, "/api/pair/invite"), Class::Invite);
        for (m, p) in [(&get, "/api/invites"), (&post, "/api/invites"), (&Method::DELETE, "/api/invites/ab"), (&post, "/api/invites/ab/password")] {
            assert_eq!(class_of(m, p), Class::Never, "{m} {p}");
        }
        for (m, p) in [(&get, "/api/lend"), (&post, "/api/lend/code"), (&Method::DELETE, "/api/lend/code"), (&post, "/api/lend/requests/ab"), (&post, "/api/lend/take-back")] {
            assert_eq!(class_of(m, p), Class::Device, "{m} {p}");
        }
        for (m, p) in [(&get, "/api/lend/settings"), (&get, "/api/lend/history"), (&get, "/api/lend/friends"), (&get, "/api/lend/friends/x/invite"), (&get, "/api/local/lend"), (&get, "/api/local/lend/console")] {
            assert_eq!(class_of(m, p), Class::Never, "{m} {p}");
        }
        for p in ["/session/login", "/ws", "/kymux/start_mux", "/kymux/start_ws", "/kymux/start_session", "/websocket/video"] {
            assert_eq!(class_of(&post, p), Class::Kyber, "{p}");
        }
        for (m, p) in [(&get, "/api/stream/info"), (&post, "/api/stream/prepare"), (&post, "/api/stream/heartbeat"), (&get, "/api/share"), (&post, "/api/share/open"), (&post, "/api/share/watch"), (&post, "/api/share/guest/ab12/accept"), (&Method::DELETE, "/api/share"), (&get, "/api/consoles"), (&post, "/api/consoles/beat")] {
            assert_eq!(class_of(m, p), Class::Device, "{m} {p}");
        }
        for (m, p) in [
            (&post, "/api/login"), (&post, "/api/setup"), (&post, "/api/password"), (&get, "/api/web/ticket"), (&post, "/api/pair/request"), (&post, "/api/pair/start"), (&post, "/api/pair/start/ab"),
            (&get, "/api/pairing"), (&get, "/api/local/state"), (&post, "/api/local/share/guest/x/accept"), (&get, "/api/config"),
            (&get, "/api/users"), (&get, "/api/logs"), (&post, "/api/service/stop"), (&get, "/api/display"), (&get, "/api/audio"),
            (&post, "/api/update/install"), (&get, "/api/devices"), (&get, "/api/apps"), (&get, "/api/events"), (&get, "/api/relay"),
            (&Method::PUT, "/api/relay"), (&get, "/"), (&get, "/index.html"), (&post, "/link/"), (&get, "/ecran/kyclient_wasm.js"), (&post, "/api/session"),
            (&get, "/api/status"), (&get, "/api/shares"), (&get, "/kybernow/sessions"),
            (&get, "/api/account"), (&Method::PUT, "/api/account"), (&get, "/api/account/access"), (&post, "/api/account/access/ab/block"),
            (&post, "/api/account/attach"),
            (&get, "/api/local/account"),
            (&post, "/api/local/account/attach"),
            (&post, "/api/local/account/enroll"),
            (&post, "/api/stream/station/other"),
            (&post, "/api/relay/keys"), (&post, "/api/relay/keys/x/confirm"), (&Method::PUT, "/api/relay/keys/x/account"), (&post, "/api/relay/screen/resume"),
            (&post, "/api/ecran/session"), (&get, "/api/ecran/prepare"), (&post, "/api/ecran/autre"), (&get, "/api/login/ecran/cle"), (&Method::DELETE, "/api/relay/keys/x"), (&get, "/api/login/key"), (&get, "/api/login/key/add/options"),
        ] {
            assert_eq!(class_of(m, p), Class::Never, "{m} {p}");
        }
        for (m, p) in [(&post, "/api/login/key"), (&post, "/api/login/key/options")] {
            assert_eq!(class_of(m, p), Class::RemoteLogin, "{m} {p}");
        }
        for (m, p) in [(&get, "/api/login/key/add"), (&post, "/api/login/key/add"), (&post, "/api/login/key/add/options")] {
            assert_eq!(class_of(m, p), Class::RemoteKey, "{m} {p}");
        }
        // Redémarrer et mettre à jour : un compte KyberNow qui a le droit Administrer.
        for p in ["/api/stream/station/restart", "/api/stream/station/update", "/api/stream/station/check"] {
            assert_eq!(class_of(&post, p), Class::StationAdmin, "{p}");
        }
    }

    /// Un essai complet (début et fin) ; `Err` s'il est refusé d'avance.
    fn attempt(relay: &Relay, ip: &str, ok: bool, at: Instant) -> Result<Option<Blocked>, Duration> {
        let ip: IpAddr = ip.parse().unwrap();
        relay.begin_attempt_at(ip, at)?;
        Ok(relay.end_attempt_at(ip, ok, at))
    }

    #[test]
    fn dix_comptes_refuses_bloquent_cette_adresse_seulement() {
        let relay = Relay::new(Path::new("/nonexistent"));
        let t0 = Instant::now();
        for i in 0..LOCK_AFTER - 1 {
            assert_eq!(attempt(&relay, "203.0.113.9", false, t0 + Duration::from_secs(i as u64)), Ok(None));
        }
        assert_eq!(attempt(&relay, "203.0.113.9", false, t0 + Duration::from_secs(30)), Ok(Some(Blocked::Address)));
        let left = attempt(&relay, "203.0.113.9", true, t0 + Duration::from_secs(31)).unwrap_err();
        assert!(left > Duration::from_secs(9 * 60) && left <= LOCK_FOR);
        // Le propriétaire, d'une autre adresse, passe toujours ; tout l'accès n'est pas bloqué.
        assert_eq!(attempt(&relay, "198.51.100.4", true, t0 + Duration::from_secs(31)), Ok(None));
        assert!(relay.locked_for_at(t0 + Duration::from_secs(31)).is_none());
        // Une adresse IPv6 compte pour son /64.
        for i in 0..LOCK_AFTER {
            let ip = format!("2001:db8:7:1::{:x}", i + 1);
            let _ = attempt(&relay, &ip, false, t0 + Duration::from_secs(40));
        }
        assert!(attempt(&relay, "2001:db8:7:1::ffff", true, t0 + Duration::from_secs(41)).is_err());
        assert!(attempt(&relay, "2001:db8:7:2::1", true, t0 + Duration::from_secs(41)).is_ok());
        // Dix minutes plus tard, l'adresse est libre.
        assert_eq!(attempt(&relay, "203.0.113.9", true, t0 + Duration::from_secs(31) + LOCK_FOR), Ok(None));
        // Des échecs espacés de plus d'une minute ne s'additionnent pas.
        let relay = Relay::new(Path::new("/nonexistent"));
        for i in 0..LOCK_AFTER * 3 {
            assert_eq!(attempt(&relay, "203.0.113.9", false, t0 + Duration::from_secs(70 * i as u64)), Ok(None));
        }
    }

    #[test]
    fn cent_comptes_refuses_bloquent_tout_l_acces() {
        let relay = Relay::new(Path::new("/nonexistent"));
        let t0 = Instant::now();
        // Cent échecs de vingt-cinq adresses, quatre chacune : aucune bloquée seule.
        for i in 0..LOCK_AFTER_ALL {
            let ip = format!("203.0.113.{}", i % 25);
            let blocked = attempt(&relay, &ip, false, t0).unwrap();
            assert_eq!(blocked, if i + 1 == LOCK_AFTER_ALL { Some(Blocked::All) } else { None }, "essai {i}");
        }
        assert!(relay.locked_for_at(t0).is_some());
        assert!(attempt(&relay, "198.51.100.4", true, t0).is_err());
        assert!(attempt(&relay, "198.51.100.4", true, t0 + LOCK_FOR).is_ok());
    }

    /// Des requêtes simultanées : celles qui pourraient faire dépasser la
    /// limite attendent la fin des essais en cours.
    #[test]
    fn des_essais_simultanes_ne_depassent_pas_la_limite() {
        let relay = Relay::new(Path::new("/nonexistent"));
        let ip: IpAddr = "203.0.113.9".parse().unwrap();
        let t0 = Instant::now();
        for _ in 0..LOCK_AFTER - 2 {
            attempt(&relay, "203.0.113.9", false, t0).unwrap();
        }
        // Deux essais en même temps, puis un troisième : refusé d'avance.
        relay.begin_attempt_at(ip, t0).unwrap();
        relay.begin_attempt_at(ip, t0).unwrap();
        assert_eq!(relay.begin_attempt_at(ip, t0), Err(Duration::from_secs(1)));
        // Le premier réussit : une place se libère.
        assert_eq!(relay.end_attempt_at(ip, true, t0), None);
        relay.begin_attempt_at(ip, t0).unwrap();
        // Les deux en cours échouent : bloquée exactement au dixième échec.
        assert_eq!(relay.end_attempt_at(ip, false, t0), None);
        assert_eq!(relay.end_attempt_at(ip, false, t0), Some(Blocked::Address));
        assert!(relay.begin_attempt_at(ip, t0).is_err());
    }

    /// Un flux est à qui l'a ouvert : un porteur qui part ne laisse rien aux autres.
    #[test]
    fn chaque_flux_a_son_porteur() {
        let relay = Relay::new(Path::new("/nonexistent"));
        let via = Via { kind: StreamKind::AdminTls, client: "c1".into() };
        let device = || Holder::Device("mac".into());
        let open = |key: u32| {
            let h = relay.owner("c1", Some(key), None);
            if let Some(h) = &h {
                relay.kyber_flows.lock().unwrap().insert(("c1".into(), key), h.clone());
            }
            h
        };
        let left = || {
            let mut k: Vec<u32> = relay.kyber_flows.lock().unwrap().keys().map(|(_, k)| *k).collect();
            k.sort();
            k
        };
        assert_eq!(open(1), None);
        relay.note_session(&via, "mac", "mac", "Mac");
        assert_eq!(open(1), Some(device()));
        relay.grant_guest(&via, "g1");
        assert_eq!(open(2), Some(Holder::Guest("g1".into())), "le dernier venu");
        // Un signe de vie prolonge, sans prendre les flux suivants.
        relay.grant_device(&via, "mac", "mac");
        assert_eq!(open(3), Some(Holder::Guest("g1".into())));
        assert_eq!(open(1), Some(device()), "le même flux, après une coupure, reste au sien");
        relay.grant_near(&via, "kn-near-1", "mac");
        assert_eq!(open(4), Some(Holder::Near("kn-near-1".into())));
        relay.revoke_device("mac");
        assert_eq!(left(), [2, 3, 4], "la place d'invité ne garde pas le flux de l'appareil");
        relay.revoke_sessions(None);
        assert_eq!(left(), [2, 3]);
        relay.revoke_guest("g1");
        assert!(left().is_empty() && !relay.authorized("c1"));
    }

    /// L'app désigne son porteur : le flux est à lui ou n'est à personne.
    #[test]
    fn un_flux_va_au_porteur_que_l_app_designe() {
        let dir = std::env::temp_dir().join(format!("kn-porteur-{}", hex::encode(rand::random::<[u8; 6]>())));
        std::fs::create_dir_all(&dir).unwrap();
        let relay = Relay::new(&dir);
        let via = |c: &str| Via { kind: StreamKind::AdminTls, client: c.into() };
        relay.note_session(&via("c1"), "mac", "mac", "Mac");
        let session = relay.device_holder(&via("c1"), "mac").expect("nom de la session");
        let screen = relay.grant_near(&via("c1"), "kn-near-1", "mac").expect("nom de l'écran");
        assert!(kybernow_tunnel::msg::holder_ok(&session) && session != screen);
        let own = |key, name: &str| relay.owner("c1", key, Some(name));
        assert_eq!(own(None, &session), Some(Holder::Device("mac".into())), "même si l'écran est venu après");
        assert_eq!(own(Some(7), &screen), Some(Holder::Near("kn-near-1".into())));
        // Le nom vaut sur ce client seulement, et ne change pas avec le temps.
        relay.grant_near(&via("c2"), "kn-near-1", "mac");
        assert_eq!(relay.owner("c2", None, Some(&screen)), None);
        assert_eq!(Relay::new(&dir).device_holder(&via("c1"), "mac"), Some(session.clone()), "après un redémarrage");
        // Parti ou inconnu : refusé, jamais donné à un autre porteur.
        relay.revoke_near("kn-near-1");
        assert_eq!((own(Some(7), &screen), own(None, "inconnu")), (None, None));
        assert_eq!(own(None, &session), Some(Holder::Device("mac".into())));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn une_autorisation_se_donne_par_client_et_tombe() {
        let relay = Relay::new(Path::new("/nonexistent"));
        let via = Via { kind: StreamKind::AdminTls, client: "c1".into() };
        assert!(!relay.authorized("c1"));
        relay.grant_guest(&via, "g1");
        assert!(relay.authorized("c1"));
        assert!(!relay.authorized("c2"));
        relay.revoke_guest("autre");
        assert!(relay.authorized("c1"));
        relay.revoke_guest("g1");
        assert!(!relay.authorized("c1"));
        relay.grant_device(&via, "mac", "mac");
        relay.grants.lock().unwrap().get_mut("c1").unwrap()[0].until = Instant::now() - Duration::from_secs(1);
        assert!(!relay.authorized("c1"));
        relay.expire_grants();
        assert!(relay.grants.lock().unwrap().is_empty());
    }

    #[test]
    fn le_cookie_d_admin_est_retire() {
        let mut headers = HeaderMap::new();
        headers.append(header::COOKIE, HeaderValue::from_static("kyber_admin_session=abc; __Host-kybernow_guest=xyz"));
        headers.append(header::COOKIE, HeaderValue::from_static("kyber_admin_session=def"));
        strip_console_cookie(&mut headers);
        let all: Vec<&str> = headers.get_all(header::COOKIE).iter().map(|v| v.to_str().unwrap()).collect();
        assert_eq!(all, vec!["__Host-kybernow_guest=xyz"]);
    }

    #[test]
    fn adresse_du_relais() {
        assert_eq!(normalize_server(" share.kybernow.app ").unwrap(), "share.kybernow.app");
        assert_eq!(normalize_server("share.kybernow.app:443").unwrap(), "share.kybernow.app");
        assert_eq!(normalize_server("https://share.kybernow.app/").unwrap(), "share.kybernow.app");
        assert_eq!(normalize_server("relais.exemple.org:9443").unwrap(), "relais.exemple.org:9443");
        assert_eq!(DEFAULT_SERVER, "share.kybernow.app");
        assert_eq!(normalize_server("").unwrap(), "");
        assert!(normalize_server("relais.exemple.org:99999").is_err());
        let settings = RelaySettings::default();
        assert_eq!(settings.server(), DEFAULT_SERVER);
        assert!(settings.addr().is_some());
        let off = RelaySettings { server: Some(String::new()), remote_access: true, ..RelaySettings::default() };
        assert!(off.addr().is_none());
    }

    /// Une requête servie comme l'agent le fait : l'adresse du pair n'est
    /// jamais la boucle locale et la voie est posée.
    #[tokio::test]
    async fn une_requete_du_relais_porte_sa_voie_et_une_adresse_exterieure() {
        let router: Router = Router::new().route(
            "/echo",
            get(|ConnectInfo(peer): ConnectInfo<SocketAddr>, axum::Extension(via): axum::Extension<Via>| async move {
                format!("{} {} {}", peer.ip(), via.kind.as_str(), via.client)
            }),
        );
        let (mut client, server) = tokio::io::duplex(4096);
        let header = StreamHeader::new(StreamKind::AdminHttp, "abc", "127.0.0.1".parse().unwrap(), None);
        tokio::spawn(serve_http(server, router, header));
        client.write_all(b"GET /echo HTTP/1.1\r\nHost: x.share.test\r\nConnection: close\r\n\r\n").await.unwrap();
        let mut out = String::new();
        client.read_to_string(&mut out).await.unwrap();
        assert!(out.starts_with("HTTP/1.1 200"), "{out}");
        assert!(out.ends_with("100::1 admin_http abc"), "{out}");
    }

    /// Le `Router` gardé, de bout en bout (sans réseau).
    #[tokio::test]
    async fn la_garde_refuse_admin_et_le_local_par_le_relais() {
        let dir = std::env::temp_dir().join(format!("kyber-admin-relay-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        let s = AppState::for_tests(dir.clone(), Box::new(crate::service::Simulated::default()));
        let router = router(s.clone());
        let call = |method: Method, path: &str| {
            let mut req = axum::http::Request::builder().method(method).uri(path).header("x-kyber-admin", "1");
            req = req.header(header::COOKIE, "kyber_admin_session=nimporte");
            let mut req = req.body(Body::empty()).unwrap();
            req.extensions_mut().insert(ConnectInfo(SocketAddr::new(IpAddr::V6(OUTSIDE), 0)));
            req.extensions_mut().insert(Via { kind: StreamKind::AdminTls, client: "c".into() });
            tower::ServiceExt::oneshot(router.clone(), req)
        };
        for (m, p) in [(Method::POST, "/api/login"), (Method::GET, "/api/local/state"), (Method::GET, "/api/config"), (Method::GET, "/api/relay"), (Method::GET, "/")] {
            let res = call(m.clone(), p).await.unwrap();
            assert_eq!(res.status(), StatusCode::FORBIDDEN, "{m} {p}");
        }
        // Accès coupé (réglage par défaut) : 403 remote_access_off.
        let res = call(Method::GET, "/api/stream/info").await.unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
        let body = axum::body::to_bytes(res.into_body(), 4096).await.unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&body).unwrap()["code"], "remote_access_off");
        // Sans partage ouvert : rien pour un invité.
        let res = call(Method::POST, "/api/share/join").await.unwrap();
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
        // Un code de prêt (prêt activé) : « Rejoindre » le reconnaît et renvoie à `borrow`.
        s.settings.lock().unwrap().lend.enabled = true;
        s.lend.create_code(None, crate::lend::Steam::Friend, false, |_| false);
        let code = s.lend.code().unwrap().code;
        let mut req = axum::http::Request::builder().method(Method::POST).uri("/api/share/join").header("x-kyber-admin", "1").header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(json!({ "code": code, "name": "Léa", "device": "ipad-1", "app": "ios" }).to_string())).unwrap();
        req.extensions_mut().insert(ConnectInfo(SocketAddr::new(IpAddr::V6(OUTSIDE), 0)));
        req.extensions_mut().insert(Via { kind: StreamKind::AdminTls, client: "c".into() });
        let res = tower::ServiceExt::oneshot(router.clone(), req).await.unwrap();
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
        let body: Value = serde_json::from_slice(&axum::body::to_bytes(res.into_body(), 4096).await.unwrap()).unwrap();
        assert_eq!((body["error"].as_str(), body["lend"].as_bool()), (Some("no_share"), Some(true)), "{body}");
        // `GET /api/session` réduit.
        let res = call(Method::GET, "/api/session").await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body: Value = serde_json::from_slice(&axum::body::to_bytes(res.into_body(), 4096).await.unwrap()).unwrap();
        assert_eq!(body["relay"], true);
        assert!(body.get("hostname").is_none() && body.get("setup_code_file").is_none(), "{body}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Un compte KyberNow par le relais (docs/comptes.md) : le jeton passe la
    /// garde comme un appareil appairé ; redémarrer la Station, fermé à un
    /// compte Kyber, s'ouvre au droit Administrer.
    #[tokio::test]
    async fn un_compte_kybernow_par_le_relais() {
        let (s, dir) = console_state();
        std::fs::write(dir.join("kyber_config.toml"), "").unwrap();
        s.kyber.upsert_user("mac", "mot-de-passe-mac").unwrap();
        let k = crate::accounts::attach_for_tests(&s);
        let router = router(s.clone());
        let call = |method: Method, path: &str, auth: HeaderMap| {
            let mut req = axum::http::Request::builder().method(method).uri(path).header("x-kyber-admin", "1").body(Body::empty()).unwrap();
            req.headers_mut().extend(auth);
            req.extensions_mut().insert(ConnectInfo(SocketAddr::new(IpAddr::V6(OUTSIDE), 0)));
            req.extensions_mut().insert(Via { kind: StreamKind::AdminTls, client: "c".into() });
            tower::ServiceExt::oneshot(router.clone(), req)
        };
        let code = |res: Response| async move {
            let status = res.status();
            (status, serde_json::from_slice::<Value>(&axum::body::to_bytes(res.into_body(), 8192).await.unwrap()).unwrap_or(Value::Null)["code"].clone())
        };
        let session = crate::accounts::token_headers(&s, &k, "acc_lea", "dev_1", &[Right::Session]);
        let res = call(Method::GET, "/api/stream/info", session.clone()).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        // Noté « hors de chez vous » dans la liste locale.
        assert_eq!(crate::accounts::access_view(&s)["entries"][0]["via"], "relay");
        // Un compte Kyber ne redémarre pas la Station par le relais.
        let mut basic = HeaderMap::new();
        basic.insert(header::AUTHORIZATION, HeaderValue::from_str(&base64_basic("mac", "mot-de-passe-mac")).unwrap());
        assert_eq!(code(call(Method::POST, "/api/stream/station/restart", basic).await.unwrap()).await, (StatusCode::FORBIDDEN, json!("relay_forbidden")));
        // Ni un compte KyberNow sans le droit Administrer.
        assert_eq!(code(call(Method::POST, "/api/stream/station/restart", session).await.unwrap()).await, (StatusCode::FORBIDDEN, json!("no_right")));
        // Avec Administrer : accepté.
        let admin = crate::accounts::token_headers(&s, &k, "acc_lea", "dev_1", &[Right::Admin]);
        assert_eq!(call(Method::POST, "/api/stream/station/restart", admin).await.unwrap().status(), StatusCode::ACCEPTED);
        // Un jeton d'une autre clé : refusé.
        let other = kybernow_tunnel::access::Signer::from_pkcs8(&kybernow_tunnel::access::Signer::generate_pkcs8().unwrap()).unwrap();
        let forged = crate::accounts::token_headers(&s, &other, "acc_lea", "dev_1", &[Right::Session, Right::Admin]);
        assert_eq!(code(call(Method::GET, "/api/stream/info", forged).await.unwrap()).await, (StatusCode::UNAUTHORIZED, json!("bad_token")));
        // Les réglages du compte ne s'atteignent jamais par le relais.
        let admin = crate::accounts::token_headers(&s, &k, "acc_lea", "dev_1", &[Right::Admin]);
        assert_eq!(code(call(Method::GET, "/api/account", admin).await.unwrap()).await, (StatusCode::FORBIDDEN, json!("relay_forbidden")));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Une invitation (docs/invitations.md) : « Rejoindre » la reconnaît par
    /// le relais ; son mot de passe passe quand l'accès est actif, et l'appareil
    /// ajouté ouvre ensuite l'ordinateur comme un appareil appairé.
    #[tokio::test]
    async fn une_invitation_par_le_relais() {
        let dir = std::env::temp_dir().join(format!("kyber-admin-relay-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("kyber_config.toml"), "").unwrap();
        let s = AppState::for_tests(dir.clone(), Box::new(crate::service::Simulated::default()));
        let router = router(s.clone());
        let post = |path: &str, body: Value| {
            let mut req = axum::http::Request::builder().method(Method::POST).uri(path).header("x-kyber-admin", "1").header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string())).unwrap();
            req.extensions_mut().insert(ConnectInfo(SocketAddr::new(IpAddr::V6(OUTSIDE), 0)));
            req.extensions_mut().insert(Via { kind: StreamKind::AdminTls, client: "c".into() });
            tower::ServiceExt::oneshot(router.clone(), req)
        };
        let read = |res: Response| async move {
            let status = res.status();
            (status, serde_json::from_slice::<Value>(&axum::body::to_bytes(res.into_body(), 8192).await.unwrap()).unwrap_or(Value::Null))
        };
        let device = json!({ "id": "appletv-1", "name": "Apple TV", "kind": "tv" });
        // Sans invitation : rien à essayer.
        let (status, _) = read(post("/api/pair/invite", json!({ "code": "123456", "password": "x", "device": device })).await.unwrap()).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let password = crate::invites::generate_password();
        let hash = crate::invites::hash_password(&password).unwrap();
        let invite = s.invites.create("App Review", 30, hash, |_| false).unwrap();
        // « Rejoindre » avec le code : c'est une invitation.
        let (status, v) = read(post("/api/share/join", json!({ "code": invite.code, "name": "Apple TV", "device": "appletv-1", "app": "tvos" })).await.unwrap()).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!((v["error"].as_str(), v["invite"].as_bool()), (Some("no_share"), Some(true)), "{v}");
        // Accès hors de chez vous coupé : le mot de passe ne sert à rien.
        let (status, v) = read(post("/api/pair/invite", json!({ "code": invite.code, "password": password, "device": device })).await.unwrap()).await;
        assert_eq!((status, v["code"].as_str()), (StatusCode::FORBIDDEN, Some("remote_access_off")));
        s.settings.lock().unwrap().relay.remote_access = true;
        let (status, v) = read(post("/api/pair/invite", json!({ "code": invite.code, "password": password, "device": device })).await.unwrap()).await;
        assert_eq!(status, StatusCode::OK, "{v}");
        let (user, secret) = (v["username"].as_str().unwrap().to_string(), v["password"].as_str().unwrap().to_string());
        // L'appareil ajouté ouvre l'ordinateur par le relais avec son compte.
        let mut req = axum::http::Request::builder().method(Method::GET).uri("/api/stream/info").header("x-kyber-admin", "1")
            .header(header::AUTHORIZATION, base64_basic(&user, &secret)).body(Body::empty()).unwrap();
        req.extensions_mut().insert(ConnectInfo(SocketAddr::new(IpAddr::V6(OUTSIDE), 0)));
        req.extensions_mut().insert(Via { kind: StreamKind::AdminTls, client: "c".into() });
        let res = tower::ServiceExt::oneshot(router.clone(), req).await.unwrap();
        assert_ne!(res.status(), StatusCode::UNAUTHORIZED);
        assert_ne!(res.status(), StatusCode::FORBIDDEN);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Accès actif : un compte refusé compte pour le blocage de son adresse,
    /// dix la bloquent ; une autre adresse passe encore.
    #[tokio::test]
    async fn les_comptes_refuses_par_le_relais_bloquent() {
        let dir = std::env::temp_dir().join(format!("kyber-admin-relay-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        let s = AppState::for_tests(dir.clone(), Box::new(crate::service::Simulated::default()));
        s.settings.lock().unwrap().relay.remote_access = true;
        let router = router(s.clone());
        let call = |ip: &str| {
            let mut req = axum::http::Request::builder()
                .uri("/api/stream/info")
                .header(header::AUTHORIZATION, "Basic bWF4Om1hdXZhaXM=")
                .body(Body::empty())
                .unwrap();
            req.extensions_mut().insert(ConnectInfo(SocketAddr::new(ip.parse().unwrap(), 0)));
            req.extensions_mut().insert(Via { kind: StreamKind::AdminTls, client: "c".into() });
            tower::ServiceExt::oneshot(router.clone(), req)
        };
        for _ in 0..LOCK_AFTER {
            assert_eq!(call("203.0.113.9").await.unwrap().status(), StatusCode::UNAUTHORIZED);
        }
        let res = call("203.0.113.9").await.unwrap();
        assert_eq!(res.status(), StatusCode::TOO_MANY_REQUESTS);
        assert!(res.headers().contains_key(header::RETRY_AFTER));
        // Le propriétaire, ailleurs, n'est pas bloqué.
        assert_eq!(call("198.51.100.4").await.unwrap().status(), StatusCode::UNAUTHORIZED);
        assert!(s.relay.locked_for().is_none());
        assert!(s.activity.events(5, crate::i18n::Lang::Fr).iter().any(|e| e.text.contains("203.0.113.9")));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// « Accès hors de chez vous » coupé : un appareil en session par le
    /// relais ne joint plus Kyber tout de suite (pas 30 s plus tard) ; un
    /// invité du partage, si.
    #[tokio::test]
    async fn l_acces_coupe_retire_kyber_aux_appareils_tout_de_suite() {
        let dir = std::env::temp_dir().join(format!("kyber-admin-relay-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        let s = AppState::for_tests(dir.clone(), Box::new(crate::service::Simulated::default()));
        s.settings.lock().unwrap().relay.remote_access = true;
        s.relay.grant_device(&Via { kind: StreamKind::AdminTls, client: "appareil".into() }, "mac-1", "mac");
        s.relay.grant_guest(&Via { kind: StreamKind::AdminTls, client: "invite".into() }, "g1");
        let res = put_relay(State(s.clone()), None, Json(RelayBody { server: None, remote_access: Some(false), remote_admin: None, direct: None })).await;
        assert_eq!(res.status(), StatusCode::OK);
        assert!(!s.relay.authorized("appareil"), "l'appareil joint encore Kyber par le relais");
        assert!(s.relay.authorized("invite"));
        assert_eq!(s.relay.granted_guest("invite").as_deref(), Some("g1"));
        assert_eq!(s.relay.granted_guest("appareil"), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// « Admin depuis KyberNow Share » (docs/comptes.md) : une session à distance ouvre tout Admin, au
    /// navigateur seulement, avec « Admin à distance » ; l'interrupteur ne s'allume pas par le relais.
    #[tokio::test]
    async fn admin_a_distance_par_le_relais() {
        let (s, dir) = console_state();
        let _k = crate::accounts::attach_for_tests(&s);
        s.settings.lock().unwrap().account.accept = true;
        let router = router(s.clone());
        let call = |method: Method, path: &str, cookie: Option<String>, kind: StreamKind, body: Option<Value>| {
            let mut req = axum::http::Request::builder().method(method).uri(path).header("x-kyber-admin", "1").header(header::HOST, "abc.share.kybernow.app");
            if let Some(c) = cookie {
                req = req.header(header::COOKIE, c);
            }
            let body = match body {
                Some(b) => {
                    req = req.header(header::CONTENT_TYPE, "application/json");
                    Body::from(b.to_string())
                }
                None => Body::empty(),
            };
            let mut req = req.body(body).unwrap();
            req.extensions_mut().insert(ConnectInfo(SocketAddr::new(IpAddr::V6(OUTSIDE), 0)));
            req.extensions_mut().insert(Via { kind, client: "c".into() });
            tower::ServiceExt::oneshot(router.clone(), req)
        };
        let token = s.auth.open_remote_session("Léa Martin", false);
        let remote = Some(format!("{}={token}", crate::auth::REMOTE_COOKIE));
        // Coupé : rien, même avec la session ; ni le départ de la connexion.
        assert_eq!(call(Method::GET, "/api/relay", remote.clone(), StreamKind::AdminHttp, None).await.unwrap().status(), StatusCode::FORBIDDEN);
        assert_eq!(call(Method::GET, "/api/login/kybernow/start", None, StreamKind::AdminHttp, None).await.unwrap().status(), StatusCode::FORBIDDEN);
        // Allumé : tout Admin au navigateur qui a la session à distance.
        s.settings.lock().unwrap().relay.remote_admin = true;
        let token = s.auth.open_remote_session("Léa Martin", false);
        let remote = Some(format!("{}={token}", crate::auth::REMOTE_COOKIE));
        assert_eq!(call(Method::GET, "/api/relay", remote.clone(), StreamKind::AdminHttp, None).await.unwrap().status(), StatusCode::OK);
        let res = call(Method::GET, "/api/session", remote.clone(), StreamKind::AdminHttp, None).await.unwrap();
        let body: Value = serde_json::from_slice(&axum::body::to_bytes(res.into_body(), 4096).await.unwrap()).unwrap();
        assert_eq!((body["authenticated"].as_bool(), body["remote_admin"].as_bool()), (Some(true), Some(true)), "{body}");
        // Pas pour une app (TLS de bout en bout), ni avec le cookie ordinaire, qu'une origine sœur pourrait poser.
        assert_eq!(call(Method::GET, "/api/relay", remote.clone(), StreamKind::AdminTls, None).await.unwrap().status(), StatusCode::FORBIDDEN);
        assert_eq!(call(Method::GET, "/api/relay", Some(format!("kyber_admin_session={token}")), StreamKind::AdminHttp, None).await.unwrap().status(), StatusCode::FORBIDDEN);
        // Le départ : vers « Ouvrir Admin » chez le relais, avec l'adresse vue par le navigateur.
        let res = call(Method::GET, "/api/login/kybernow/start?lang=fr", None, StreamKind::AdminHttp, None).await.unwrap();
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        let to = res.headers()[header::LOCATION].to_str().unwrap().to_string();
        assert!(to.starts_with("https://share.kybernow.app/compte/ouvrir-admin?station=") && to.contains("&retour=https%3A%2F%2Fabc.share.kybernow.app&lang=fr"), "{to}");
        assert!(res.headers()[header::SET_COOKIE].to_str().unwrap().starts_with("__Host-kyber_admin_kn="));
        // Un jeton sans passkey (`via` absent) n'ouvre pas de session à distance.
        let res = call(Method::GET, "/api/login/kybernow?token=x", None, StreamKind::AdminHttp, None).await.unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
        // L'interrupteur ne s'allume pas par le relais ; il se coupe, et ferme les sessions à distance.
        let on = call(Method::PUT, "/api/relay", remote.clone(), StreamKind::AdminHttp, Some(json!({ "remote_admin": true }))).await.unwrap();
        assert_eq!(on.status(), StatusCode::FORBIDDEN);
        let off = call(Method::PUT, "/api/relay", remote.clone(), StreamKind::AdminHttp, Some(json!({ "remote_admin": false }))).await.unwrap();
        assert_eq!(off.status(), StatusCode::OK);
        assert!(s.auth.remote_names().is_empty());
        s.settings.lock().unwrap().relay.remote_admin = true;
        assert_eq!(call(Method::GET, "/api/relay", remote, StreamKind::AdminHttp, None).await.unwrap().status(), StatusCode::FORBIDDEN);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Navigateur chiffré de bout en bout (docs/relais.md, STWIN-17) : une session ne vaut que sur le
    /// chemin où elle s'est ouverte ; une fois la Station de bout en bout avec ce relais, plus rien en
    /// clair (`admin_http`) ; suspendue, plus rien du tout ; rallumée sur place, tout repart.
    #[tokio::test]
    async fn admin_a_distance_de_bout_en_bout() {
        let (s, dir) = console_state();
        let _k = crate::accounts::attach_for_tests(&s);
        s.settings.lock().unwrap().account.accept = true;
        s.settings.lock().unwrap().relay.remote_admin = true;
        let router = router(s.clone());
        let call = |method: Method, path: &str, cookie: Option<String>, kind: StreamKind, host: &str| {
            let mut req = axum::http::Request::builder().method(method).uri(path).header("x-kyber-admin", "1").header(header::HOST, host);
            if let Some(c) = cookie {
                req = req.header(header::COOKIE, c);
            }
            let mut req = req.body(Body::empty()).unwrap();
            req.extensions_mut().insert(ConnectInfo(SocketAddr::new(IpAddr::V6(OUTSIDE), 0)));
            req.extensions_mut().insert(Via { kind, client: "c".into() });
            tower::ServiceExt::oneshot(router.clone(), req)
        };
        let (old, e2e) = ("abc.share.kybernow.app", "abc.station.share.kybernow.app");
        let cookie = |t: &str| Some(format!("{}={t}", crate::auth::REMOTE_COOKIE));
        let clear = s.auth.open_remote_session("Léa", false);
        let sealed = s.auth.open_remote_session("Léa", true);
        // Chaque session sur son chemin seulement.
        assert_eq!(call(Method::GET, "/api/relay", cookie(&sealed), StreamKind::BrowserTls, e2e).await.unwrap().status(), StatusCode::OK);
        assert_eq!(call(Method::GET, "/api/relay", cookie(&sealed), StreamKind::AdminHttp, old).await.unwrap().status(), StatusCode::FORBIDDEN);
        assert_eq!(call(Method::GET, "/api/relay", cookie(&clear), StreamKind::BrowserTls, e2e).await.unwrap().status(), StatusCode::FORBIDDEN);
        assert_eq!(call(Method::GET, "/api/relay", cookie(&clear), StreamKind::AdminHttp, old).await.unwrap().status(), StatusCode::OK);
        // Le départ de bout en bout : le retour vers le nom de bout en bout.
        let res = call(Method::GET, "/api/login/kybernow/start?lang=fr", None, StreamKind::BrowserTls, e2e).await.unwrap();
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        assert!(res.headers()[header::LOCATION].to_str().unwrap().contains("&retour=https%3A%2F%2Fabc.station.share.kybernow.app&"));
        // De bout en bout avec ce relais : plus rien en clair, ni départ, ni retour, ni session.
        s.settings.lock().unwrap().relay.e2e = Some(DEFAULT_SERVER.into());
        s.auth.close_remote_sessions_except_e2e();
        let res = call(Method::GET, "/api/login/kybernow/start", None, StreamKind::AdminHttp, old).await.unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
        let body = String::from_utf8(axum::body::to_bytes(res.into_body(), 8192).await.unwrap().to_vec()).unwrap();
        assert!(body.contains("remote_admin_e2e") || body.contains("bout en bout"), "{body}");
        assert_eq!(call(Method::GET, "/api/login/kybernow?token=x", None, StreamKind::AdminHttp, old).await.unwrap().status(), StatusCode::FORBIDDEN);
        assert_eq!(call(Method::GET, "/api/relay", cookie(&clear), StreamKind::AdminHttp, old).await.unwrap().status(), StatusCode::FORBIDDEN);
        assert_eq!(call(Method::GET, "/api/relay", cookie(&sealed), StreamKind::BrowserTls, e2e).await.unwrap().status(), StatusCode::OK);
        assert!(remote_admin_for(&s, StreamKind::AdminHttp).is_err() && remote_admin_for(&s, StreamKind::BrowserTls).is_ok());
        // Suspendu (relais qui ne fait plus passer le TLS, ou certificat inconnu) : plus rien.
        s.settings.lock().unwrap().relay.e2e_suspended = Some("foreign".into());
        assert_eq!(call(Method::GET, "/api/relay", cookie(&sealed), StreamKind::BrowserTls, e2e).await.unwrap().status(), StatusCode::FORBIDDEN);
        assert_eq!(remote_admin_for(&s, StreamKind::BrowserTls).unwrap_err().0, "remote_admin_suspended");
        assert_eq!(s.relay.status(&s)["remote_tls"]["foreign"], true);
        // Rallumé sur place : suspension et marque levées.
        let _ = put_relay(State(s.clone()), None, Json(RelayBody { server: None, remote_access: None, remote_admin: Some(false), direct: None })).await;
        let _ = put_relay(State(s.clone()), None, Json(RelayBody { server: None, remote_access: None, remote_admin: Some(true), direct: None })).await;
        let relay = s.settings.lock().unwrap().relay.clone();
        assert_eq!((relay.e2e, relay.e2e_suspended), (None, None));
        assert!(remote_admin_for(&s, StreamKind::AdminHttp).is_ok());
        // Un autre relais efface la marque.
        s.settings.lock().unwrap().relay.e2e = Some(DEFAULT_SERVER.into());
        let _ = put_relay(State(s.clone()), None, Json(RelayBody { server: Some("relais.exemple.org".into()), remote_access: None, remote_admin: None, direct: None })).await;
        assert_eq!(s.settings.lock().unwrap().relay.e2e, None);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Avec le relais simulé : la zone annoncée et un certificat déjà là pour `<id>.<zone>`, la Station
    /// le dit au relais (`tls_ready`) et se marque de bout en bout avec lui ; un relais marqué qui
    /// n'annonce plus la zone suspend « Admin à distance » (`lost`).
    #[tokio::test(flavor = "multi_thread")]
    async fn de_bout_en_bout_avec_un_relais_simule() {
        use kybernow_tunnel::msg::Msg as TunnelMsg;
        use kybernow_tunnel::testing::FakeRelay;

        let zone = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let z = zone.clone();
        let relay = FakeRelay::start(move |m| match m {
            TunnelMsg::AdminStatus { .. } if z.load(std::sync::atomic::Ordering::Relaxed) => Some(TunnelMsg::TlsZone { zone: "station.relay.test".into() }),
            _ => None,
        })
        .await;
        // Un certificat valable pour `<id>.station.relay.test`, posé avant le démarrage.
        let dir = std::env::temp_dir().join(format!("kyber-admin-e2e-{}", rand::random::<u64>()));
        let id = StationIdentity::load_or_create(&dir.join("relay").join("station.key")).unwrap().id().to_string();
        let name = format!("{id}.station.relay.test");
        let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
        let cert = rcgen::CertificateParams::new(vec![name.clone()]).unwrap().self_signed(&key).unwrap();
        std::fs::create_dir_all(dir.join("relay").join("tls")).unwrap();
        std::fs::write(dir.join("relay").join("tls").join("cert.pem"), format!("{}{}", key.serialize_pem(), cert.pem())).unwrap();
        let s = AppState::for_tests(dir.clone(), Box::new(crate::service::Simulated::default())).with_tls_fingerprint(&format!("sha256:{}", ["ab"; 32].join(":")));
        {
            let mut st = s.settings.lock().unwrap();
            st.relay.server = Some(relay.addr.to_string());
            st.relay.remote_access = true;
        }
        supervise(s.clone(), Router::new());
        let server = relay.addr.to_string();
        let mut latched = false;
        for _ in 0..100 {
            if s.settings.lock().unwrap().relay.e2e.as_deref() == Some(server.as_str()) {
                latched = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(latched, "marquée de bout en bout avec ce relais");
        assert!(s.relay.tls.ready());
        assert_eq!(s.relay.status(&s)["remote_tls"]["state"], "ready");
        assert_eq!(s.relay.status(&s)["remote_tls"]["name"], name.as_str());
        let mut told = false;
        for _ in 0..100 {
            told = relay.received().iter().any(|m| matches!(m, TunnelMsg::AdminStatus { tls_ready: true, .. }));
            if told {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(told, "tls_ready dit au relais");
        // Le relais n'annonce plus la zone (reconnexion) : suspendu.
        zone.store(false, std::sync::atomic::Ordering::Relaxed);
        s.relay.running.lock().unwrap().take();
        s.relay.wake();
        let mut lost = false;
        for _ in 0..100 {
            if s.settings.lock().unwrap().relay.e2e_suspended.as_deref() == Some("lost") {
                lost = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(lost, "suspendu quand la zone n'est plus annoncée");
        assert_eq!(s.relay.status(&s)["remote_tls"]["state"], "lost");
        let _ = std::fs::remove_dir_all(dir);
    }

    fn console_state() -> (AppState, PathBuf) {
        let dir = std::env::temp_dir().join(format!("kyber-admin-relay-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        let s = AppState::for_tests(dir.clone(), Box::new(crate::service::Simulated::default()));
        s.settings.lock().unwrap().relay.remote_access = true;
        (s, dir)
    }

    fn ps5(addr: std::net::Ipv4Addr) -> crate::consoles::Found {
        crate::consoles::Found { host_id: "C0151B2DAE08".into(), name: "PS5".into(), model: crate::consoles::Model::Ps5, ready: true, standby: false, addr }
    }

    /// Une console n'est jointe que pour un client qui a donné signe de vie,
    /// « Accès hors de chez vous » allumé, à l'adresse qu'Admin a trouvée pour
    /// cet identifiant, et seulement aux ports de la lecture à distance.
    #[tokio::test]
    async fn une_console_seulement_vue_par_la_station_et_ses_ports() {
        let Some(IpAddr::V4(lan)) = crate::tls::lan_ip().and_then(|ip| ip.parse::<IpAddr>().ok()).filter(|ip| !ip.is_loopback()) else {
            return; // Pas de réseau sur cette machine.
        };
        let (s, dir) = console_state();
        s.consoles.note(vec![ps5(std::net::Ipv4Addr::new(192, 0, 2, 10))]);
        let via = Via { kind: StreamKind::AdminTls, client: "app".into() };
        let takion = ConsoleTarget::new("C0151B2DAE08", 9296);
        assert_eq!(console_route(&s, "app", &takion, false), Err(ConsoleRefusal::NotAuthorized), "sans signe de vie");
        s.relay.grant_console(&via, "appareil");
        assert!(!s.relay.authorized("app"), "les consoles n'ouvrent pas Kyber");
        let (bind, to) = console_route(&s, "app", &takion, false).unwrap();
        assert_eq!(bind, SocketAddr::new(IpAddr::V4(lan), 0), "depuis l'adresse du réseau local");
        assert_eq!(to, "192.0.2.10:9296".parse().unwrap(), "l'adresse trouvée par Admin");
        assert_eq!(console_route(&s, "app", &ConsoleTarget::new("c0151b2dae08", 9302), false).map(|r| r.1.port()), Ok(9302));
        assert_eq!(console_route(&s, "app", &ConsoleTarget::new("AAAAAAAAAAAA", 9296), false), Err(ConsoleRefusal::Unknown));
        assert_eq!(console_route(&s, "app", &ConsoleTarget::new("C0151B2DAE08", 22), true), Err(ConsoleRefusal::PortForbidden));
        assert_eq!(console_route(&s, "app", &ConsoleTarget::new("C0151B2DAE08", 9296), true), Err(ConsoleRefusal::PortForbidden), "9296 : UDP seulement");
        assert_eq!(console_route(&s, "app", &ConsoleTarget::new("C0151B2DAE08", 997), true).map(|r| r.1.port()), Ok(997));
        assert_eq!(console_route(&s, "autre", &takion, false), Err(ConsoleRefusal::NotAuthorized), "un autre client du relais");
        // « Accès hors de chez vous » coupé : l'autorisation tombe tout de suite.
        let res = put_relay(State(s.clone()), None, Json(RelayBody { server: None, remote_access: Some(false), remote_admin: None, direct: None })).await;
        assert_eq!(res.status(), StatusCode::OK);
        assert!(!s.relay.console_authorized("app"));
        s.settings.lock().unwrap().relay.remote_access = true;
        assert_eq!(console_route(&s, "app", &takion, false), Err(ConsoleRefusal::NotAuthorized));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Le signe de vie par le relais autorise ce client ; sur le réseau, il n'autorise rien.
    #[tokio::test]
    async fn le_signe_de_vie_autorise_le_client_du_relais() {
        let (s, dir) = console_state();
        let user = "appareil";
        std::fs::write(dir.join("kyber_config.toml"), "").unwrap();
        s.kyber.upsert_user(user, "secret-de-l-essai").unwrap();
        let mut headers = HeaderMap::new();
        let basic = base64_basic(user, "secret-de-l-essai");
        headers.insert(header::AUTHORIZATION, HeaderValue::from_str(&basic).unwrap());
        assert!(crate::consoles::beat(State(s.clone()), headers.clone(), None).await.is_ok());
        assert!(!s.relay.console_authorized("app"));
        let via = Via { kind: StreamKind::AdminTls, client: "app".into() };
        let Ok(Json(list)) = crate::consoles::beat(State(s.clone()), headers.clone(), Some(axum::Extension(via))).await else { panic!("signe de vie refusé") };
        assert!(list["consoles"].is_array());
        assert!(s.relay.console_authorized("app"));
        // Sans compte (un invité de KyberNow Share) : refusé.
        assert!(crate::consoles::beat(State(s.clone()), HeaderMap::new(), Some(axum::Extension(Via { kind: StreamKind::AdminTls, client: "invite".into() }))).await.is_err());
        assert!(!s.relay.console_authorized("invite"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Une connexion vers la console part de l'adresse du réseau local vers
    /// l'adresse trouvée par Admin (ici une « console » sur le port 9295 de ce Mac).
    #[tokio::test]
    async fn console_tcp_par_l_adresse_du_reseau_local() {
        let Some(IpAddr::V4(lan)) = crate::tls::lan_ip().and_then(|ip| ip.parse::<IpAddr>().ok()).filter(|ip| !ip.is_loopback()) else {
            return;
        };
        let Ok(console) = tokio::net::TcpListener::bind(SocketAddr::new(IpAddr::V4(lan), 9295)).await else {
            return; // Port 9295 déjà pris ici.
        };
        let (s, dir) = console_state();
        s.consoles.note(vec![ps5(lan)]);
        let header = StreamHeader::console_tcp("app", "82.66.39.160".parse().unwrap(), &ConsoleTarget::new("C0151B2DAE08", 9295));
        let (_c, server) = tokio::io::duplex(1024);
        console_tcp(&s, &header, server);
        assert!(tokio::time::timeout(Duration::from_millis(200), console.accept()).await.is_err(), "pas autorisé");
        s.relay.grant_console(&Via { kind: StreamKind::AdminTls, client: "app".into() }, "appareil");
        let (mut client, server) = tokio::io::duplex(1024);
        console_tcp(&s, &header, server);
        let (mut conn, from) = tokio::time::timeout(Duration::from_secs(2), console.accept()).await.unwrap().unwrap();
        assert_eq!(from.ip(), IpAddr::V4(lan));
        client.write_all(b"GET /sie/ps5/rp/sess/init").await.unwrap();
        let mut buf = [0u8; 4];
        conn.read_exact(&mut buf).await.unwrap();
        assert_eq!(&buf, b"GET ");
        // Un autre appareil retiré n'y change rien ; celui-ci retiré la coupe.
        s.relay.revoke_consoles_of(|h| h == "autre");
        assert!(s.relay.console_authorized("app"));
        s.relay.revoke_consoles_of(|h| h == "appareil");
        let mut rest = Vec::new();
        let n = tokio::time::timeout(Duration::from_secs(2), conn.read_to_end(&mut rest)).await.unwrap().unwrap_or(0);
        assert!(n <= 22);
        let _ = std::fs::remove_dir_all(dir);
    }

    fn base64_basic(user: &str, pass: &str) -> String {
        const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let data = format!("{user}:{pass}").into_bytes();
        let mut out = String::from("Basic ");
        for chunk in data.chunks(3) {
            let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
            let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
            for i in 0..4 {
                if i <= chunk.len() {
                    out.push(T[((n >> (18 - 6 * i)) & 63) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    /// Kyber est joint depuis et vers l'adresse du réseau local, jamais par la
    /// boucle locale, et seulement pour un client autorisé.
    #[tokio::test]
    async fn kyber_par_l_adresse_du_reseau_local() {
        let Some(lan) = crate::tls::lan_ip().and_then(|ip| ip.parse::<IpAddr>().ok()).filter(|ip| !ip.is_loopback()) else {
            return; // Pas de réseau sur cette machine : rien à vérifier.
        };
        let kyber = tokio::net::TcpListener::bind(SocketAddr::new(lan, 0)).await.unwrap();
        let port = kyber.local_addr().unwrap().port();
        let dir = std::env::temp_dir().join(format!("kyber-admin-relay-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("kyber_config.toml"), format!("[kycontroller]\nport = {port}\n")).unwrap();
        let s = AppState::for_tests(dir.clone(), Box::new(crate::service::Simulated::default()));
        let header = StreamHeader::new(StreamKind::KyberTcp, "c9", "82.66.39.160".parse().unwrap(), None);
        // Pas autorisé : rien n'arrive à Kyber.
        let (_client, server) = tokio::io::duplex(1024);
        kyber_tcp(&s, &header, server);
        assert!(tokio::time::timeout(Duration::from_millis(200), kyber.accept()).await.is_err());
        // Autorisé : la connexion vient de l'adresse du réseau local.
        s.relay.grant_guest(&Via { kind: StreamKind::KyberTcp, client: "c9".into() }, "g");
        let (mut client, server) = tokio::io::duplex(1024);
        kyber_tcp(&s, &header, server);
        let (mut conn, from) = tokio::time::timeout(Duration::from_secs(2), kyber.accept()).await.unwrap().unwrap();
        assert_eq!(from.ip(), lan);
        assert!(!from.ip().is_loopback());
        client.write_all(b"ping").await.unwrap();
        let mut buf = [0u8; 4];
        conn.read_exact(&mut buf).await.unwrap();
        assert_eq!(&buf, b"ping");
        // L'autorisation retirée coupe la connexion.
        s.relay.revoke_guest("g");
        let mut rest = Vec::new();
        let n = tokio::time::timeout(Duration::from_secs(2), conn.read_to_end(&mut rest)).await.unwrap().unwrap_or(0);
        assert_eq!(n, 0);
        let _ = std::fs::remove_dir_all(dir);
    }
}
