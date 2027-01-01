//! L'agent de la Station (Admin) : la connexion tenue au relais, les flux qui
//! en arrivent (Admin les sert lui-même, dans son processus), les flux UDP
//! vers Kyber et les codes de partage (docs/relais.md, « Admin » et « Garde
//! d'Admin selon la voie »).
//!
//! L'agent ne décide rien : chaque flux arrive avec son en-tête
//! ([`Incoming::Stream`]), chaque flux UDP demande l'accord d'Admin
//! ([`Incoming::Flow`], [`FlowRequest::accept`] vers l'adresse du réseau
//! local de Kyber, jamais la boucle locale).

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use rustls::RootCertStore;
use tokio::net::UdpSocket;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::timeout;

use crate::addr::RelayAddr;
use crate::error::TunnelError;
use crate::dial::{DialConfig, DialError, Pinger, QUIC_RETRY_EVERY, Session, backoff, dial, dial_quic_only};
use crate::direct::host::{self, Budget, Host, Slot};
use crate::direct::link::{Ends, SERVICE};
use crate::direct::nets::Guard;
use crate::direct::probe::{Search, Searches};
use crate::direct::{Ask, DirectError, MAX_ADDRESSES, Net, Offer, Port, SEARCH, SECRET_LIFE, VERSION, public};
use crate::frame::read_msg;
use crate::identity::StationIdentity;
use crate::msg::{To, PersonWithRight, ScreenAnswer, ScreenAsk, ScreenStatus, Attached, ConsoleTarget, ErrorCode, ErrorMsg, Hello, Msg, Role, StreamHeader};
use crate::quic::STATION_KEEP_ALIVE;
use crate::transport::{AbortOnDrop, ActiveCounter, ActiveGuard, Conn, MediaReceiver, MediaSender, RelayStream, Transport};

/// Un socket UDP vers Kyber reste ce temps après la fin de son flux : un
/// client qui revient avec la même clé le retrouve.
pub const FLOW_SOCKET_KEEP: Duration = Duration::from_secs(25);
/// Délai pour lire l'en-tête d'un flux.
const HEADER_TIMEOUT: Duration = Duration::from_secs(10);

/// L'agent à lancer.
#[derive(Clone)]
pub struct AgentConfig {
    pub relay: RelayAddr,
    pub identity: Arc<StationIdentity>,
    /// L'empreinte d'Admin (`sha256:aa:bb:…`), signée et donnée au relais.
    pub admin_fp: String,
    /// Version d'Admin, pour les journaux du relais.
    pub version: String,
    /// Autorités à la place de celles du web (essais).
    pub roots: Option<Arc<RootCertStore>>,
    /// Toujours le repli TCP (essais).
    pub force_tcp: bool,
    /// La Station sert les flux `browser_tls` (Admin 0.11.8, docs/relais.md, « Navigateur chiffré de
    /// bout en bout ») : dit au relais dans `hello`.
    pub browser_tls: bool,
    /// D'où viennent les sockets (essais : un réseau simulé).
    pub net: Arc<dyn Net>,
}

/// Ce que la Station dit d'Admin au relais (`hello`, `admin_status`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AdminInfo {
    /// Ses adresses d'Admin sur le réseau (`https://192.168.1.20:8443`).
    pub admin_lan: Vec<String>,
    /// « Admin à distance » est allumé.
    pub remote_admin: bool,
    /// Un certificat valable pour `<id>.<tls_zone>` (0.11.8).
    pub tls_ready: bool,
    /// L'écran dans un navigateur : possible, libre (docs/ouvrir-dans-le-navigateur.md).
    pub screen: Option<ScreenStatus>,
}

impl AdminInfo {
    fn msg(&self) -> Msg {
        Msg::AdminStatus { admin_lan: self.admin_lan.clone(), remote_admin: self.remote_admin, tls_ready: self.tls_ready, screen: self.screen.clone() }
    }
}

impl fmt::Debug for AgentConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AgentConfig").field("relay", &self.relay).field("station", &self.identity.id()).finish_non_exhaustive()
    }
}

/// L'état de l'agent, pour `GET /api/relay` et le panneau du partage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentState {
    /// Première connexion en cours.
    Connecting,
    /// Connecté au relais (« Relais joint »).
    Joined { transport: Transport },
    /// Le dernier essai a échoué (« Relais injoignable ({raison}) ») ; un autre suivra.
    Unreachable { reason: String },
    /// Arrêté, ou refusé pour de bon (banni, version).
    Stopped,
}

impl AgentState {
    pub fn is_joined(&self) -> bool {
        matches!(self, AgentState::Joined { .. })
    }
}

/// Ce qui arrive du relais, pour Admin.
pub enum Incoming {
    /// Un flux, avec son en-tête écrit par le relais. `admin_tls` : TLS sur le
    /// certificat d'Admin, puis HTTP ; `admin_http` : HTTP ; `kyber_tcp` : à
    /// relier à Kyber par l'adresse du réseau local, pour un client autorisé ;
    /// `console_tcp` : à relier à la console de l'en-tête (`header.console()`).
    Stream { header: StreamHeader, stream: RelayStream },
    /// Un client demande un flux UDP vers Kyber, ou vers une console
    /// ([`FlowRequest::console`]).
    Flow(FlowRequest),
    /// Plus aucune connexion de ce client chez le relais.
    ClientGone { client: String },
    /// La Station est rattachée à un compte KyberNow (confirmé dans la
    /// console, ou réponse à [`Agent::attach_status`]) : à épingler.
    Attached(Box<Attached>),
    /// La Station n'est plus rattachée chez le relais (détachée dans la console).
    Detached,
    /// Les sessions d'écran de ce compte (`None` : toutes) sont à redemander tout de suite.
    ScreenCheck { account: Option<String> },
    /// Un droit ou un compte a changé (`None` : tous) : la connexion directe
    /// de ce compte est à refermer (docs/connexion-directe.md).
    /// Un jeton délivré avant `at` (heure du relais) ne vaut plus pour elle.
    AccessCheck { account: Option<String>, at: i64 },
    /// Un flux vers Admin par le canal direct de ce client (relais absent) :
    /// signes de vie et fin du direct seulement.
    Direct { client: String, stream: RelayStream },
}

impl fmt::Debug for Incoming {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Incoming::Stream { header, .. } => write!(f, "Stream({:?} de {})", header.kind, header.client),
            Incoming::Flow(r) => write!(f, "Flow({} clé {})", r.client, r.key),
            Incoming::ClientGone { client } => write!(f, "ClientGone({client})"),
            Incoming::Attached(a) => write!(f, "Attached({} chez {})", a.owner.id, a.relay),
            Incoming::Detached => write!(f, "Detached"),
            Incoming::ScreenCheck { .. } => write!(f, "ScreenCheck"),
            Incoming::AccessCheck { .. } => write!(f, "AccessCheck"),
            Incoming::Direct { client, .. } => write!(f, "Direct({client})"),
        }
    }
}

struct Live {
    conn: Conn,
    ctl: mpsc::UnboundedSender<Msg>,
    media: MediaSender,
    transport: Transport,
    next_req: AtomicU32,
    pending: Mutex<HashMap<u32, oneshot::Sender<Msg>>>,
    /// Le socket de cette connexion (QUIC), que le direct partage.
    port: Option<Port>,
    /// L'adresse que le relais nous voit.
    observed: watch::Sender<Option<SocketAddr>>,
}

type FlowKey = (String, u32);

struct FlowSock {
    target: SocketAddr,
    /// Vers une console (sinon Kyber) : fermé à part ([`Agent::close_client_flows`]).
    console: bool,
    /// Peut prendre la connexion directe ([`FlowRequest::accept`]).
    direct: Arc<AtomicBool>,
    socket: Arc<UdpSocket>,
    /// Numéro de flux du relais en cours (0 : aucun).
    relay_flow: Arc<AtomicU64>,
    orphan_since: Option<Instant>,
    _reader: AbortOnDrop,
    _guard: ActiveGuard,
}

#[derive(Default)]
struct StationFlows {
    by_key: HashMap<FlowKey, FlowSock>,
    by_relay: HashMap<u64, FlowKey>,
    /// Flux de service de chaque client, chez le relais (clé [`SERVICE`]).
    service: HashMap<String, u64>,
}

impl StationFlows {
    fn orphan(&mut self, relay_flow: u64) {
        if let Some(key) = self.by_relay.remove(&relay_flow) {
            if key.1 == SERVICE {
                self.service.remove(&key.0);
                return;
            }
            let Some(s) = self.by_key.get_mut(&key) else { return };
            s.relay_flow.store(0, Ordering::Relaxed);
            s.orphan_since = Some(Instant::now());
        }
    }

    fn orphan_all(&mut self) {
        self.by_relay.clear();
        self.service.clear();
        for s in self.by_key.values_mut() {
            s.relay_flow.store(0, Ordering::Relaxed);
            s.orphan_since.get_or_insert_with(Instant::now);
        }
    }
}

struct AgentShared {
    cfg: AgentConfig,
    state: watch::Sender<AgentState>,
    live: watch::Sender<Option<Arc<Live>>>,
    codes: Mutex<BTreeSet<String>>,
    flows: Mutex<StationFlows>,
    incoming: mpsc::Sender<Incoming>,
    active: ActiveCounter,
    /// Ce qu'Admin dit de lui au relais (dans `hello`, et `admin_status`).
    admin: Mutex<AdminInfo>,
    /// La zone annoncée par le relais (`tls_zone`) sur la connexion en cours.
    tls_zone: watch::Sender<Option<String>>,
    /// La place du canal direct de chaque client.
    slots: Mutex<HashMap<String, Arc<Slot>>>,
    searches: Arc<Searches>,
    /// Le socket IPv6, ouvert à la première offre.
    v6: Mutex<Option<(Port, AbortOnDrop)>>,
    searched: Budget,
    /// La configuration de `kn-direct/1`, à la première offre.
    direct_cfg: std::sync::OnceLock<Option<quinn::ServerConfig>>,
}

/// Un client de la Station, vu de son canal direct.
struct ClientEnds {
    shared: Weak<AgentShared>,
    client: String,
}

impl Ends for ClientEnds {
    fn relay(&self, key: u32, payload: &[u8]) {
        let Some(shared) = self.shared.upgrade() else { return };
        let Some(live) = shared.current() else { return };
        let flow = {
            let flows = shared.flows.lock().unwrap();
            if key == SERVICE {
                flows.service.get(&self.client).copied()
            } else {
                flows.by_key.get(&(self.client.clone(), key)).map(|s| s.relay_flow.load(Ordering::Relaxed)).filter(|f| *f != 0)
            }
        };
        if let Some(flow) = flow {
            live.media.send(flow, payload);
        }
    }

    fn deliver(&self, key: u32, payload: bytes::Bytes) -> bool {
        let Some(shared) = self.shared.upgrade() else { return true };
        let socket = shared.flows.lock().unwrap().by_key.get(&(self.client.clone(), key)).filter(|s| s.direct.load(Ordering::Relaxed)).map(|s| s.socket.clone());
        // Ce qui n'y a pas droit est jeté, sans plus : c'est la Station qui en décide.
        if let Some(s) = socket {
            let _ = s.try_send(&payload);
        }
        true
    }
}

struct DirectHost(Weak<AgentShared>);

impl Host for DirectHost {
    fn claim(&self, search: &Arc<Search>) -> Option<(String, Arc<Slot>, u64)> {
        let shared = self.0.upgrade()?;
        // Une seule fois, et seulement la dernière recherche de ce client : un
        // accès retiré entre-temps l'a déjà ôtée.
        shared.searches.remove(&search.id)?;
        if search.started.elapsed() > SECRET_LIFE {
            return None;
        }
        let slots = shared.slots.lock().unwrap();
        slots.iter().find_map(|(c, s)| {
            // Le tour se lit avant : la recherche encore là, rien n'a fermé jusqu'ici.
            let turn = s.turn();
            let mine = s.search.lock().unwrap().as_ref().is_some_and(|mine| Arc::ptr_eq(mine, search));
            mine.then(|| (c.clone(), s.clone(), turn))
        })
    }

    fn ends(&self, client: &str) -> Arc<dyn Ends> {
        Arc::new(ClientEnds { shared: self.0.clone(), client: client.into() })
    }

    fn admin(&self, client: &str, stream: RelayStream) {
        let Some(shared) = self.0.upgrade() else { return };
        let stream = stream.counted(&shared.active);
        let _ = shared.incoming.try_send(Incoming::Direct { client: client.into(), stream });
    }
}

impl AgentShared {
    fn slot(&self, client: &str) -> Arc<Slot> {
        self.slots.lock().unwrap().entry(client.to_string()).or_default().clone()
    }

    fn link(&self, client: &str) -> Option<Arc<crate::direct::link::Link>> {
        let slot = self.slots.lock().unwrap().get(client).cloned();
        slot.and_then(|s| s.link())
    }

    fn close_direct(&self, client: &str) {
        let slot = self.slots.lock().unwrap().get(client).cloned();
        if let Some(slot) = slot {
            self.close_slot(&slot);
        }
    }

    fn close_all_direct(&self) {
        let slots: Vec<Arc<Slot>> = self.slots.lock().unwrap().values().cloned().collect();
        for slot in slots {
            self.close_slot(&slot);
        }
    }

    fn close_slot(&self, slot: &Slot) {
        // La recherche d'abord : une connexion qui arrive à l'instant ne la trouve plus.
        if let Some(search) = slot.search.lock().unwrap().take() {
            self.searches.remove(&search.id);
            search.finish(None);
        }
        slot.close();
    }

    /// Le socket IPv6 et son adresse publique, si l'appareil en a une.
    fn v6_port(self: &Arc<Self>, main_v6: bool) -> Option<(Port, SocketAddr)> {
        if main_v6 {
            return None;
        }
        let ip = self.cfg.net.own_v6()?;
        let mut slot = self.v6.lock().unwrap();
        if slot.is_none() {
            let port = Port::open(&*self.cfg.net, true).ok()?;
            let door = tokio::spawn(host::accept(port.clone(), self.searches.clone(), Arc::new(DirectHost(Arc::downgrade(self)))));
            *slot = Some((port, AbortOnDrop(door)));
        }
        let port = slot.as_ref()?.0.clone();
        let local = port.local_port()?;
        Some((port, (ip, local).into()))
    }

    fn current(&self) -> Option<Arc<Live>> {
        self.live.borrow().clone()
    }

    async fn wait_live(&self, within: Duration) -> Result<Arc<Live>, TunnelError> {
        let mut rx = self.live.subscribe();
        match timeout(within, rx.wait_for(|l| l.is_some())).await {
            Ok(Ok(l)) => Ok(l.clone().expect("connexion présente")),
            Ok(Err(_)) => Err(TunnelError::Closed),
            Err(_) => Err(match &*self.state.borrow() {
                AgentState::Unreachable { reason } => TunnelError::Unreachable(reason.clone()),
                _ => TunnelError::Timeout,
            }),
        }
    }
}

/// Une demande de flux UDP. Sans réponse, elle est refusée quand on la lâche.
pub struct FlowRequest {
    flow: u64,
    /// L'identifiant du client chez le relais.
    pub client: String,
    /// La clé du flux chez le client (stable tant que sa source vit).
    pub key: u32,
    /// L'adresse publique du client, vue par le relais.
    pub ip: IpAddr,
    /// Vers une console (`to: "console"`) ; `None` : Kyber.
    pub console: Option<ConsoleTarget>,
    /// Vers Kyber : le porteur que l'app désigne ; `None` : à la Station de choisir.
    pub holder: Option<String>,
    shared: Arc<AgentShared>,
    live: Weak<Live>,
    answered: bool,
}

impl FlowRequest {
    /// Accepte : les paquets vont de `bind` (adresse du réseau local de la
    /// Station, port 0) vers `target` (Kyber, à la même adresse). Un socket
    /// gardé pour ce client et cette clé vers la même cible est repris.
    /// `direct` : ce flux peut prendre la connexion directe ; les autres
    /// restent par le relais, même à côté d'elle.
    pub fn accept(mut self, bind: SocketAddr, target: SocketAddr, direct: bool) -> io::Result<()> {
        self.answered = true;
        let Some(live) = self.live.upgrade() else { return Err(io::Error::new(io::ErrorKind::NotConnected, "connexion au relais refaite")) };
        let key: FlowKey = (self.client.clone(), self.key);
        let mut flows = self.shared.flows.lock().unwrap();
        let console = self.console.is_some();
        let reuse = flows.by_key.get(&key).is_some_and(|s| s.target == target && s.console == console);
        if reuse {
            let s = flows.by_key.get_mut(&key).expect("socket présent");
            s.direct.store(direct, Ordering::Relaxed);
            let old = s.relay_flow.swap(self.flow, Ordering::Relaxed);
            s.orphan_since = None;
            if old != 0 {
                flows.by_relay.remove(&old);
            }
        } else {
            let opened = (|| {
                let std = crate::quic::roomy(std::net::UdpSocket::bind(bind)?);
                std.connect(target)?;
                std.set_nonblocking(true)?;
                UdpSocket::from_std(std)
            })();
            let socket = match opened {
                Ok(s) => Arc::new(s),
                Err(e) => {
                    let _ = live.ctl.send(Msg::FlowRefuse { flow: self.flow, reason: "socket".into() });
                    return Err(e);
                }
            };
            let (relay_flow, may) = (Arc::new(AtomicU64::new(self.flow)), Arc::new(AtomicBool::new(direct)));
            let reader = tokio::spawn(flow_reader(socket.clone(), relay_flow.clone(), self.shared.live.subscribe(), self.shared.slot(&self.client), self.key, may.clone()));
            if let Some(old) = flows.by_key.insert(
                key.clone(),
                FlowSock {
                    target,
                    console,
                    direct: may,
                    socket,
                    relay_flow,
                    orphan_since: None,
                    _reader: AbortOnDrop(reader),
                    _guard: self.shared.active.guard(),
                },
            ) {
                let old_flow = old.relay_flow.load(Ordering::Relaxed);
                if old_flow != 0 {
                    flows.by_relay.remove(&old_flow);
                }
            }
        }
        flows.by_relay.insert(self.flow, key);
        let _ = live.ctl.send(Msg::FlowAccept { flow: self.flow, direct });
        Ok(())
    }

    /// Refuse (client pas autorisé à joindre Kyber, accès coupé…).
    pub fn refuse(mut self, reason: &str) {
        self.answered = true;
        if let Some(live) = self.live.upgrade() {
            let _ = live.ctl.send(Msg::FlowRefuse { flow: self.flow, reason: reason.into() });
        }
    }
}

impl Drop for FlowRequest {
    fn drop(&mut self) {
        if !self.answered
            && let Some(live) = self.live.upgrade()
        {
            let _ = live.ctl.send(Msg::FlowRefuse { flow: self.flow, reason: "unanswered".into() });
        }
    }
}

async fn flow_reader(socket: Arc<UdpSocket>, relay_flow: Arc<AtomicU64>, live: watch::Receiver<Option<Arc<Live>>>, slot: Arc<Slot>, key: u32, direct: Arc<AtomicBool>) {
    let mut buf = vec![0u8; 65_536];
    loop {
        let Ok(n) = socket.recv(&mut buf).await else {
            // Port fermé côté Kyber (ICMP) : on attend un peu et on continue.
            tokio::time::sleep(Duration::from_millis(50)).await;
            continue;
        };
        if direct.load(Ordering::Relaxed)
            && let Some(link) = slot.link()
            && !link.send(key, &buf[..n])
        {
            continue;
        }
        let flow = relay_flow.load(Ordering::Relaxed);
        if flow == 0 {
            continue;
        }
        let media = live.borrow().as_ref().map(|l| l.media.clone());
        if let Some(m) = media {
            m.send(flow, &buf[..n]);
        }
    }
}

/// Un code de rattachement donné par le relais (`attach_code`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachCode {
    pub code: String,
    /// La page de la console à ouvrir dans le navigateur.
    pub url: String,
    /// Valable ce temps.
    pub expires: Duration,
}

/// L'agent de la Station ; il s'arrête quand on le lâche.
pub struct Agent {
    shared: Arc<AgentShared>,
    task: AbortOnDrop,
    _gc: AbortOnDrop,
}

impl fmt::Debug for Agent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Agent({} chez {})", self.id(), self.shared.cfg.relay)
    }
}

impl Agent {
    /// Lance l'agent (dans un runtime tokio) : il se connecte, se reconnecte
    /// de lui-même, et rend ce qui arrive du relais.
    pub fn start(cfg: AgentConfig) -> (Agent, mpsc::Receiver<Incoming>) {
        let (incoming, rx) = mpsc::channel(256);
        let (state, _) = watch::channel(AgentState::Connecting);
        let (live, _) = watch::channel(None);
        let shared = Arc::new(AgentShared {
            cfg,
            state,
            live,
            codes: Mutex::new(BTreeSet::new()),
            flows: Mutex::new(StationFlows::default()),
            incoming,
            active: ActiveCounter::default(),
            admin: Mutex::new(AdminInfo::default()),
            tls_zone: watch::channel(None).0,
            slots: Mutex::default(),
            searches: Arc::default(),
            v6: Mutex::default(),
            searched: Budget::default(),
            direct_cfg: std::sync::OnceLock::new(),
        });
        let task = tokio::spawn(run(shared.clone()));
        let gc = tokio::spawn(collect_sockets(Arc::downgrade(&shared)));
        (Agent { shared, task: AbortOnDrop(task), _gc: AbortOnDrop(gc) }, rx)
    }

    /// L'identifiant de la Station.
    pub fn id(&self) -> &str {
        self.shared.cfg.identity.id()
    }

    pub fn relay(&self) -> &RelayAddr {
        &self.shared.cfg.relay
    }

    pub fn state(&self) -> AgentState {
        self.shared.state.borrow().clone()
    }

    /// Suit les changements d'état.
    pub fn subscribe(&self) -> watch::Receiver<AgentState> {
        self.shared.state.subscribe()
    }

    /// Aller-retour Station ↔ relais.
    pub fn rtt(&self) -> Option<Duration> {
        self.shared.current().and_then(|l| l.conn.rtt())
    }

    /// La zone dont le relais fait passer le TLS jusqu'à la Station (`station.share.kybernow.app`),
    /// annoncée sur la connexion en cours ; `None` sans connexion, avec un relais d'avant la
    /// 0.11.8, ou passage coupé.
    pub fn tls_zone(&self) -> Option<String> {
        self.shared.tls_zone.borrow().clone()
    }

    /// Suit les annonces de la zone (`tls_zone`).
    pub fn subscribe_tls_zone(&self) -> watch::Receiver<Option<String>> {
        self.shared.tls_zone.subscribe()
    }

    /// Le transport de la connexion en cours.
    pub fn transport(&self) -> Option<Transport> {
        self.shared.current().map(|l| l.transport)
    }

    /// Flux et flux UDP en cours.
    pub fn active(&self) -> usize {
        self.shared.active.count()
    }

    /// Réserve un code chez le relais : `preferred` s'il est libre (ou déjà
    /// à cette Station), sinon un autre. Gardé d'une reconnexion à l'autre.
    pub async fn reserve(&self, preferred: Option<&str>) -> Result<String, TunnelError> {
        let live = self.shared.wait_live(Duration::from_secs(5)).await?;
        let req = live.next_req.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        live.pending.lock().unwrap().insert(req, tx);
        let _ = live.ctl.send(Msg::Reserve { req, preferred: preferred.map(str::to_string) });
        match timeout(Duration::from_secs(5), rx).await {
            Ok(Ok(Msg::Reserved { code, .. })) => {
                self.shared.codes.lock().unwrap().insert(code.clone());
                Ok(code)
            }
            Ok(Ok(Msg::Error(ErrorMsg { code, message, .. }))) => Err(TunnelError::Refused(code, message)),
            Ok(_) => Err(TunnelError::Closed),
            Err(_) => {
                // Sans réponse : la demande ne reste pas en attente (REL-31).
                live.pending.lock().unwrap().remove(&req);
                Err(TunnelError::Timeout)
            }
        }
    }

    /// Demande un code de rattachement à un compte KyberNow (docs/comptes.md,
    /// « Rattacher une Station ») ; `name` : le nom de l'ordinateur, montré
    /// dans la console. Un relais sans comptes refuse (`no_accounts`), un
    /// relais d'avant les comptes ne répond pas (`Timeout`).
    pub async fn attach_code(&self, name: &str) -> Result<AttachCode, TunnelError> {
        let live = self.shared.wait_live(Duration::from_secs(5)).await?;
        let req = live.next_req.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        live.pending.lock().unwrap().insert(req, tx);
        let _ = live.ctl.send(Msg::AttachRequest { req, name: name.to_string() });
        let answer = timeout(Duration::from_secs(5), rx).await;
        live.pending.lock().unwrap().remove(&req);
        match answer {
            Ok(Ok(Msg::AttachCode { code, url, expires, .. })) => Ok(AttachCode { code, url, expires: Duration::from_secs(expires) }),
            Ok(Ok(Msg::Error(ErrorMsg { code, message, .. }))) => Err(TunnelError::Refused(code, message)),
            Ok(_) => Err(TunnelError::Closed),
            Err(_) => Err(TunnelError::Timeout),
        }
    }

    /// Rattache la Station à une organisation avec un jeton d'enrôlement
    /// (docs/comptes.md, « Dans les installateurs », lot 5) : la réponse
    /// `attached` est rendue ici (pas en [`Incoming::Attached`]), à épingler
    /// par Admin. Refusé : [`TunnelError::Refused`] avec `enroll_refused` et la
    /// raison (`unknown`, `expired`, `revoked`, `used_up`), ou `no_accounts`
    /// (relais sans comptes) ; un relais d'avant l'enrôlement ne répond pas
    /// (`Timeout`).
    pub async fn enroll(&self, token: &str, name: &str) -> Result<Attached, TunnelError> {
        let live = self.shared.wait_live(Duration::from_secs(5)).await?;
        let req = live.next_req.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        live.pending.lock().unwrap().insert(req, tx);
        let _ = live.ctl.send(Msg::Enroll { req, token: token.to_string(), name: name.to_string() });
        let answer = timeout(Duration::from_secs(10), rx).await;
        live.pending.lock().unwrap().remove(&req);
        match answer {
            Ok(Ok(Msg::Attached(a))) => Ok(a),
            Ok(Ok(Msg::Error(ErrorMsg { code, message, .. }))) => Err(TunnelError::Refused(code, message)),
            Ok(_) => Err(TunnelError::Closed),
            Err(_) => Err(TunnelError::Timeout),
        }
    }

    /// Demande au relais où en est le rattachement : la réponse arrive en
    /// [`Incoming::Attached`] ou [`Incoming::Detached`]. Faux sans connexion.
    pub fn attach_status(&self) -> bool {
        let Some(live) = self.shared.current() else { return false };
        let req = live.next_req.fetch_add(1, Ordering::Relaxed);
        live.ctl.send(Msg::AttachStatus { req }).is_ok()
    }

    /// Les adresses d'Admin sur le réseau, « Admin à distance » et le certificat de bout en bout :
    /// gardés pour chaque `hello`, et dits au relais tout de suite s'ils changent.
    pub fn admin_status(&self, info: AdminInfo) {
        let changed = {
            let mut cur = self.shared.admin.lock().unwrap();
            let changed = *cur != info;
            *cur = info.clone();
            changed
        };
        if changed && let Some(live) = self.shared.current() {
            let _ = live.ctl.send(info.msg());
        }
    }

    /// Admin vient d'être ouvert à distance par ce compte. Faux sans connexion.
    pub fn admin_opened(&self, account: &str, name: &str) -> bool {
        self.shared.current().is_some_and(|live| live.ctl.send(Msg::AdminOpened { account: account.into(), name: name.into() }).is_ok())
    }

    /// Ces sessions d'écran valent-elles encore ? Un jeton « continuer » pour chacune, ou rien :
    /// elle finit. Une session absente de la réponse finit aussi.
    pub async fn screen_renew(&self, sessions: Vec<ScreenAsk>) -> Result<Vec<ScreenAnswer>, TunnelError> {
        match self.asked(|req| Msg::ScreenRenew { req, sessions }).await? {
            Msg::ScreenRenewed { sessions, .. } => Ok(sessions),
            Msg::Error(ErrorMsg { code, message, .. }) => Err(TunnelError::Refused(code, message)),
            _ => Err(TunnelError::Closed),
        }
    }

    /// Qui a un droit d'écran sur cet ordinateur, et si d'autres ne sont pas nommés. Un relais d'avant ne
    /// répond pas (`Timeout`).
    pub async fn people(&self) -> Result<(Vec<PersonWithRight>, bool), TunnelError> {
        match self.asked(|req| Msg::People { req }).await? {
            Msg::PeopleList { people, partial, .. } => Ok((people, partial)),
            Msg::Error(ErrorMsg { code, message, .. }) => Err(TunnelError::Refused(code, message)),
            _ => Err(TunnelError::Closed),
        }
    }

    /// Une demande au relais, et sa réponse, en 5 secondes au plus.
    async fn asked(&self, msg: impl FnOnce(u32) -> Msg) -> Result<Msg, TunnelError> {
        let live = self.shared.current().ok_or(TunnelError::Closed)?;
        let req = live.next_req.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        live.pending.lock().unwrap().insert(req, tx);
        let _ = live.ctl.send(msg(req));
        let answer = timeout(Duration::from_secs(5), rx).await;
        live.pending.lock().unwrap().remove(&req);
        answer.map_err(|_| TunnelError::Timeout)?.map_err(|_| TunnelError::Closed)
    }

    /// Une session d'écran vient de s'ouvrir. Faux sans connexion.
    pub fn screen_opened(&self, ask: ScreenAsk) -> bool {
        let ScreenAsk { id, account, browser } = ask;
        self.shared.current().is_some_and(|live| live.ctl.send(Msg::ScreenOpened { id, account, browser }).is_ok())
    }

    /// Dit au relais que la Station est détachée (dans Admin). Faux sans connexion.
    pub fn detach(&self) -> bool {
        self.shared.current().is_some_and(|live| live.ctl.send(Msg::Detach {}).is_ok())
    }

    /// Libère un code (partage arrêté, « Nouveau code »).
    pub fn release(&self, code: &str) {
        self.shared.codes.lock().unwrap().remove(code);
        if let Some(live) = self.shared.current() {
            let _ = live.ctl.send(Msg::Release { code: code.to_string() });
        }
    }

    /// Les codes tenus chez le relais.
    pub fn codes(&self) -> Vec<String> {
        self.shared.codes.lock().unwrap().iter().cloned().collect()
    }

    /// Ferme les flux UDP de ce client (autorisation retirée), et son canal direct.
    pub fn close_client(&self, client: &str) {
        self.shared.close_direct(client);
        self.close_where(client, |_, _| true);
    }

    /// Ferme les flux UDP de ce client vers les consoles (`console`) ou vers
    /// Kyber : les deux autorisations tombent chacune de son côté.
    pub fn close_client_flows(&self, client: &str, console: bool) {
        self.close_where(client, |_, s| s.console == console);
    }

    /// Ferme ces flux UDP de ce client.
    pub fn close_flows(&self, client: &str, keys: &[u32]) {
        for key in keys {
            self.close_where(client, |k, _| k == *key);
        }
    }

    fn close_where(&self, client: &str, pred: impl Fn(u32, &FlowSock) -> bool) {
        let live = self.shared.current();
        let mut flows = self.shared.flows.lock().unwrap();
        let keys: Vec<FlowKey> = flows.by_key.iter().filter(|((c, k), s)| c == client && pred(*k, s)).map(|(k, _)| k.clone()).collect();
        for key in keys {
            if let Some(s) = flows.by_key.remove(&key) {
                let flow = s.relay_flow.load(Ordering::Relaxed);
                if flow != 0 {
                    flows.by_relay.remove(&flow);
                    if let Some(l) = &live {
                        let _ = l.ctl.send(Msg::FlowClose { flow });
                    }
                }
            }
        }
    }

    // --- Connexion directe (docs/connexion-directe.md) ---

    /// Le relais nous dit-il notre adresse (0.90, joint en QUIC) ?
    pub fn direct_ready(&self) -> bool {
        self.shared.current().is_some_and(|l| l.observed.borrow().is_some())
    }

    /// L'offre pour ce client, qu'Admin vient d'autoriser : nos adresses et un
    /// secret, à lui rendre par `admin_tls`. Les sondes partent aussitôt.
    /// `device`, `account` : la clé de l'appareil et son compte, qui ont chacun
    /// leur part de recherches ; `seen` : l'adresse que le relais voit à cette app.
    pub fn direct_offer(&self, client: &str, device: &str, account: &str, seen: IpAddr, ask: &Ask) -> Result<Offer, DirectError> {
        let shared = &self.shared;
        if ask.v != VERSION || ask.addresses.len() > MAX_ADDRESSES {
            return Err(DirectError::Refused);
        }
        let live = shared.current().ok_or(DirectError::Closed)?;
        let main = live.port.clone().ok_or(DirectError::NoAddress)?;
        let mine = (*live.observed.borrow()).ok_or(DirectError::NoAddress)?;
        // Une recherche à la fois : la précédente est finie depuis longtemps.
        if !shared.searched.take(device, account, shared.cfg.net.search_every()) {
            return Err(DirectError::Refused);
        }
        let slot = shared.slot(client);
        let cfg = shared.direct_cfg.get_or_init(|| host::server_config(&shared.cfg.identity).ok()).clone().ok_or(DirectError::Closed)?;
        let v6 = shared.v6_port(main.v6);
        let ports: Vec<Port> = std::iter::once(main).chain(v6.as_ref().map(|(p, _)| p.clone())).collect();
        let addresses: Vec<SocketAddr> = std::iter::once(mine).chain(v6.map(|(_, a)| a)).filter_map(public).collect();
        let guard = Guard::new(shared.cfg.net.mine(), Some(mine.ip()));
        let search = Search::fresh(ports.clone(), guard, &host::may_ask(seen, &ask.addresses));
        if addresses.is_empty() || !search.has_targets() {
            return Err(DirectError::NoAddress);
        }
        for p in &ports {
            shared.searches.listen(p);
            p.endpoint.set_server_config(Some(cfg.clone()));
        }
        shared.searches.add(search.clone());
        if let Some(old) = slot.search.lock().unwrap().replace(search.clone()) {
            shared.searches.remove(&old.id);
            old.finish(None);
        }
        let offer = Offer {
            v: VERSION,
            id: crate::id::hex(&search.id),
            secret: crate::id::hex(&search.secret),
            addresses,
            expires: SECRET_LIFE.as_secs(),
        };
        let weak = Arc::downgrade(shared);
        tokio::spawn(async move {
            search.clone().run(SEARCH + Duration::from_secs(1)).await;
            tokio::time::sleep(SECRET_LIFE.saturating_sub(search.started.elapsed())).await;
            // Pas servie : elle ne vaut plus.
            if let Some(shared) = weak.upgrade()
                && shared.searches.remove(&search.id).is_some()
            {
                search.finish(None);
            }
        });
        Ok(offer)
    }

    /// Ferme le canal direct de ce client, et sa recherche en cours : accès
    /// retiré, session finie, réglage coupé. Ce que Kyber envoie encore repart
    /// par le relais, s'il est toujours permis.
    pub fn direct_close(&self, client: &str) {
        self.shared.close_direct(client);
    }

    /// Ferme tous les canaux directs (réglage coupé).
    pub fn direct_close_all(&self) {
        self.shared.close_all_direct();
    }

    /// Les clients dont l'image passe en direct en ce moment.
    pub fn direct_clients(&self) -> Vec<String> {
        let slots = self.shared.slots.lock().unwrap();
        slots.iter().filter(|(_, s)| s.link().is_some_and(|l| l.in_use())).map(|(c, _)| c.clone()).collect()
    }

    /// Arrête l'agent tout de suite.
    pub fn stop(&self) {
        self.task.0.abort();
        self.shared.close_all_direct();
        if let Some(l) = self.shared.live.send_replace(None) {
            l.conn.close("arrêt");
        }
        self.shared.flows.lock().unwrap().orphan_all();
        self.shared.state.send_replace(AgentState::Stopped);
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        self.stop();
    }
}

async fn collect_sockets(shared: Weak<AgentShared>) {
    let mut tick = tokio::time::interval(Duration::from_secs(5));
    loop {
        tick.tick().await;
        let Some(shared) = shared.upgrade() else { return };
        let slots: HashMap<String, Arc<Slot>> = shared.slots.lock().unwrap().clone();
        let direct = |client: &str| slots.get(client).and_then(|s| s.link()).is_some_and(|l| l.in_use());
        // Le relais parti, un flux que le direct porte vit encore.
        let kept: BTreeSet<String> = {
            let mut flows = shared.flows.lock().unwrap();
            flows.by_key.retain(|(c, _), s| s.orphan_since.is_none_or(|t| t.elapsed() < FLOW_SOCKET_KEEP) || direct(c));
            flows.by_key.keys().map(|(c, _)| c.clone()).collect()
        };
        shared.slots.lock().unwrap().retain(|c, s| {
            kept.contains(c) || s.link().is_some() || s.search.lock().unwrap().as_ref().is_some_and(|x| x.started.elapsed() < SECRET_LIFE)
        });
    }
}

fn dial_config(shared: &AgentShared) -> DialConfig {
    let id = &shared.cfg.identity;
    let admin = shared.admin.lock().unwrap().clone();
    DialConfig {
        relay: shared.cfg.relay.clone(),
        roots: shared.cfg.roots.clone(),
        auth: Some(id.client_auth()),
        keep_alive: STATION_KEEP_ALIVE,
        hello: Hello {
            v: crate::PROTOCOL_VERSION,
            role: Role::Station,
            station: None,
            token: None,
            admin_fp: Some(shared.cfg.admin_fp.clone()),
            sig: Some(id.sign_admin_fp(&shared.cfg.admin_fp)),
            codes: shared.codes.lock().unwrap().iter().cloned().collect(),
            version: Some(shared.cfg.version.clone()),
            admin_lan: admin.admin_lan,
            remote_admin: admin.remote_admin,
            browser_tls: shared.cfg.browser_tls,
            tls_ready: admin.tls_ready,
            device: None,
            share_code: None,
            observe: true,
        },
        with_media: true,
        force_tcp: shared.cfg.force_tcp,
        net: shared.cfg.net.clone(),
    }
}

enum End {
    Lost,
    Replaced,
    Upgrade(Box<Session>),
}

async fn run(shared: Arc<AgentShared>) {
    let mut attempt = 0u32;
    let mut next: Option<Session> = None;
    loop {
        let result = match next.take() {
            Some(s) => Ok(s),
            None => dial(&dial_config(&shared)).await,
        };
        match result {
            Ok(session) => {
                attempt = 0;
                match serve(&shared, session).await {
                    End::Upgrade(s) => {
                        next = Some(*s);
                        continue;
                    }
                    End::Replaced => {
                        log::warn!("relais : connexion de la Station remplacée par une autre");
                        shared.state.send_replace(AgentState::Unreachable { reason: "replaced".into() });
                    }
                    End::Lost => {
                        shared.state.send_replace(AgentState::Unreachable { reason: "connexion perdue".into() });
                    }
                }
            }
            Err(e) => {
                log::info!("relais {} : {e}", shared.cfg.relay);
                let permanent = matches!(e, DialError::Refused(ErrorCode::Banned | ErrorCode::Version, _));
                let reason = match &e {
                    DialError::Unreachable(why) => why.clone(),
                    // Relais à appareils approuvés : le code de la Station, que le gestionnaire accepte.
                    DialError::Refused(code @ (ErrorCode::ApprovalPending | ErrorCode::ApprovalDenied), Some(device)) => {
                        format!("{}:{device}", code.as_str())
                    }
                    DialError::Refused(code, _) => code.as_str().to_string(),
                };
                if permanent {
                    shared.state.send_replace(AgentState::Stopped);
                    return;
                }
                shared.state.send_replace(AgentState::Unreachable { reason });
            }
        }
        tokio::time::sleep(backoff(attempt)).await;
        attempt = attempt.saturating_add(1);
    }
}

async fn serve(shared: &Arc<AgentShared>, session: Session) -> End {
    let Session { conn, ctl_tx, mut ctl_rx, media, welcome, transport, port, _writer } = session;
    let Some((media_tx, media_rx)) = media else { return End::Lost };
    // Les codes que le relais n'a pas gardés pendant la coupure sont perdus :
    // Admin en réserve un autre quand l'état repasse à « joint ».
    {
        let kept: BTreeSet<String> = welcome.codes.iter().cloned().collect();
        shared.codes.lock().unwrap().retain(|c| kept.contains(c));
    }
    let live = Arc::new(Live {
        conn: conn.clone(),
        ctl: ctl_tx.clone(),
        media: media_tx,
        transport,
        next_req: AtomicU32::new(1),
        pending: Mutex::new(HashMap::new()),
        port,
        observed: watch::channel(None).0,
    });
    shared.live.send_replace(Some(live.clone()));
    // L'adresse d'Admin sur le réseau et « Admin à distance » sont dans le
    // `hello`, mais Admin a pu les donner pendant que la connexion s'ouvrait
    // (après le `hello`, avant `live`) : [`Agent::admin_status`] les a
    // gardés sans pouvoir les envoyer, et ne les renvoie qu'au changement
    // suivant. On les redonne une fois la connexion prête.
    let info = shared.admin.lock().unwrap().clone();
    let _ = live.ctl.send(info.msg());
    // La zone se redit à chaque connexion (un relais mis à jour entre-temps).
    shared.tls_zone.send_replace(None);
    shared.state.send_replace(AgentState::Joined { transport });
    log::info!("relais {} joint en {transport} (Station {})", shared.cfg.relay, welcome.id);
    // Un canal ouvert sur ce socket lui survit : seule la porte se ferme avec la connexion.
    let _direct_door = live
        .port
        .clone()
        .map(|port| AbortOnDrop(tokio::spawn(host::accept(port, shared.searches.clone(), Arc::new(DirectHost(Arc::downgrade(shared)))))));
    let _media_task = AbortOnDrop(tokio::spawn(media_loop(shared.clone(), media_rx)));
    let _streams = AbortOnDrop(tokio::spawn(accept_streams(shared.clone(), conn.clone())));
    let pinger = (transport == Transport::Tcp).then(|| Pinger::start(conn.clone(), ctl_tx.clone()));
    // Sur le repli TCP, QUIC est retenté toutes les 5 minutes, au repos.
    let (upgrade_tx, mut upgrade_rx) = oneshot::channel::<Session>();
    let _upgrader = (transport == Transport::Tcp).then(|| AbortOnDrop(tokio::spawn(retry_quic(shared.clone(), upgrade_tx))));
    let mut upgrade_open = transport == Transport::Tcp;
    let end = loop {
        let msg = tokio::select! {
            m = read_msg(&mut ctl_rx) => m,
            s = &mut upgrade_rx, if upgrade_open => match s {
                Ok(s) => break End::Upgrade(Box::new(s)),
                Err(_) => {
                    upgrade_open = false;
                    continue;
                }
            },
        };
        let Ok(Some(msg)) = msg else { break End::Lost };
        match msg {
            Msg::Observed { ip, port } => {
                let seen = SocketAddr::new(ip.to_canonical(), port);
                live.observed.send_if_modified(|o| o.replace(seen) != Some(seen));
            }
            Msg::AccessCheck { account, at } => {
                // File pleine : tous les canaux directs se ferment, sans attendre Admin.
                if shared.incoming.try_send(Incoming::AccessCheck { account, at }).is_err() {
                    shared.close_all_direct();
                }
            }
            Msg::FlowOpen { flow, client, to: Some(To::Tunnel), .. } => {
                // Seulement pour un client dont le canal direct est ouvert.
                let open = shared.link(&client).is_some();
                let _ = ctl_tx.send(if open {
                    let mut flows = shared.flows.lock().unwrap();
                    if let Some(old) = flows.service.insert(client.clone(), flow) {
                        flows.by_relay.remove(&old);
                    }
                    flows.by_relay.insert(flow, (client, SERVICE));
                    Msg::FlowAccept { flow, direct: false }
                } else {
                    Msg::FlowRefuse { flow, reason: "not_authorized".into() }
                });
            }
            Msg::FlowOpen { flow, client, key, ip, to, host_id, port, holder } => {
                let Ok(console) = ConsoleTarget::from_fields(to, &host_id, port) else {
                    let _ = ctl_tx.send(Msg::FlowRefuse { flow, reason: "bad_request".into() });
                    continue;
                };
                let req = FlowRequest {
                    flow,
                    client,
                    key,
                    ip,
                    holder: holder.filter(|_| console.is_none()),
                    console,
                    shared: shared.clone(),
                    live: Arc::downgrade(&live),
                    answered: false,
                };
                // File pleine : la demande est lâchée, donc refusée.
                let _ = shared.incoming.try_send(Incoming::Flow(req));
            }
            Msg::FlowClose { flow } => shared.flows.lock().unwrap().orphan(flow),
            Msg::ClientGone { client } => {
                {
                    let mut flows = shared.flows.lock().unwrap();
                    let gone: Vec<u64> = flows.by_relay.iter().filter(|(_, (c, _))| *c == client).map(|(f, _)| *f).collect();
                    for f in gone {
                        flows.orphan(f);
                    }
                }
                let _ = shared.incoming.try_send(Incoming::ClientGone { client });
            }
            Msg::Attached(a) => {
                // La réponse à `enroll` va à qui l'attend ; les autres (confirmé dans la console, `attach_status`) à Admin.
                let waiter = a.req.and_then(|req| live.pending.lock().unwrap().remove(&req));
                match waiter {
                    Some(w) => {
                        let _ = w.send(Msg::Attached(a));
                    }
                    None => {
                        let _ = shared.incoming.try_send(Incoming::Attached(Box::new(a)));
                    }
                }
            }
            Msg::Detached { .. } => {
                let _ = shared.incoming.try_send(Incoming::Detached);
            }
            Msg::ScreenCheck { account } => {
                // File pleine : la demande suivante, au plus 30 s après, le verra.
                let _ = shared.incoming.try_send(Incoming::ScreenCheck { account });
            }
            Msg::Reserved { req, .. } | Msg::AttachCode { req, .. } | Msg::ScreenRenewed { req, .. } | Msg::PeopleList { req, .. } | Msg::Error(ErrorMsg { req: Some(req), .. }) => {
                let waiter = live.pending.lock().unwrap().remove(&req);
                if let Some(w) = waiter {
                    let _ = w.send(msg);
                }
            }
            Msg::Error(ErrorMsg { req: None, code, message }) => {
                log::info!("relais : {} {}", code.as_str(), message.unwrap_or_default());
                if code == ErrorCode::Replaced {
                    break End::Replaced;
                }
            }
            Msg::Ping { n } => {
                let _ = ctl_tx.send(Msg::Pong { n });
            }
            // Seulement une zone qui peut porter `<id>.` devant elle (le reste du nom vient du relais).
            Msg::TlsZone { zone } => {
                let zone = zone.trim().trim_end_matches('.').to_ascii_lowercase();
                let ok = !zone.is_empty()
                    && zone.len() <= 200
                    && zone.split('.').count() >= 2
                    && zone.split('.').all(|l| !l.is_empty() && l.len() <= 63 && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
                shared.tls_zone.send_replace(ok.then_some(zone));
            }
            Msg::Pong { n } => {
                if let Some(p) = &pinger {
                    p.pong(n);
                }
            }
            _ => {}
        }
    };
    shared.live.send_replace(None);
    shared.tls_zone.send_replace(None);
    shared.flows.lock().unwrap().orphan_all();
    conn.close("fin");
    end
}

async fn retry_quic(shared: Arc<AgentShared>, upgrade: oneshot::Sender<Session>) {
    loop {
        tokio::time::sleep(QUIC_RETRY_EVERY).await;
        if shared.active.count() > 0 {
            continue;
        }
        if let Ok(s) = dial_quic_only(&dial_config(&shared)).await {
            let _ = upgrade.send(s);
            return;
        }
    }
}

async fn accept_streams(shared: Arc<AgentShared>, conn: Conn) {
    while let Some(mut stream) = conn.accept().await {
        let shared = shared.clone();
        tokio::spawn(async move {
            match timeout(HEADER_TIMEOUT, read_msg(&mut stream)).await {
                Ok(Ok(Some(Msg::Stream(header)))) => {
                    let stream = stream.counted(&shared.active);
                    if shared.incoming.try_send(Incoming::Stream { header, stream }).is_err() {
                        log::debug!("relais : flux lâché (Admin ne suit pas)");
                    }
                }
                _ => stream.reset(),
            }
        });
    }
}

async fn media_loop(shared: Arc<AgentShared>, mut rx: MediaReceiver) {
    while let Some((flow, payload)) = rx.recv().await {
        let service = shared.flows.lock().unwrap().by_relay.get(&flow).filter(|k| k.1 == SERVICE).map(|k| k.0.clone());
        if let Some(client) = service {
            if let Some(link) = shared.link(&client) {
                link.on_service(&payload);
            }
            continue;
        }
        let socket = {
            let flows = shared.flows.lock().unwrap();
            flows.by_relay.get(&flow).and_then(|k| flows.by_key.get(k)).map(|s| s.socket.clone())
        };
        if let Some(s) = socket {
            let _ = s.try_send(&payload);
        }
    }
}
