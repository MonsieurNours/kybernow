//! Le cœur du relais : les Stations et les clients connectés, leurs messages,
//! les flux TCP et UDP qu'il fait suivre, les codes (docs/relais.md, « Le
//! tunnel »). Le relais ne fait suivre que vers une Station connectée, et
//! seulement ce qu'un client a demandé pour la Station qu'il a nommée ; c'est
//! Admin qui autorise.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::atomic::{AtomicU16, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock, Weak};
use std::time::{Duration, Instant};

use base64::Engine as _;
use bytes::Bytes;
use kybernow_tunnel::frame::{read_msg, write_msg};
use kybernow_tunnel::id;
use kybernow_tunnel::lookup::{self, CodeLookup};
use kybernow_tunnel::msg::{ConsoleTarget, ErrorCode, Hello, Msg, Role, ScreenAsk, ScreenStatus, Service, StreamHeader, StreamKind, To, Welcome, holder_ok};
use kybernow_tunnel::transport::{Conn, DropReason, MediaReceiver, MediaSender, RelayStream, Sent, Transport, media_over_stream};
use tokio::io::{AsyncRead, AsyncWrite, ReadHalf};
use tokio::sync::mpsc;
use tokio::time::timeout;

use crate::accounts::Accounts;
use crate::accounts::stations::StationLink;
use crate::certs::CertStore;
use crate::codes::Codes;
use crate::config::Config;
use crate::limits::{AtomicRate, Banlist, Bucket, Buckets, LookupLimiter};
use crate::metrics::{Dg, Dir, Gauges, Leg, Metrics};

/// Version du relais, donnée dans `welcome` et `/v1/health`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Délai pour `hello`, l'en-tête d'un flux, la connexion des paquets.
const HELLO_TIMEOUT: Duration = Duration::from_secs(10);
/// Délai pour qu'Admin accepte ou refuse un flux UDP.
const FLOW_TIMEOUT: Duration = Duration::from_secs(10);
/// Repli TCP : sans message (les bouts envoient `ping` toutes les 5 s) pendant ce temps, coupure.
const TCP_SILENCE: Duration = Duration::from_secs(35);
/// Stations demandées dans un `status`, au plus.
const MAX_STATUS: usize = 16;
/// Les connexions TCP relayées d'un client en même temps (REL-15).
const STREAMS_PER_CLIENT: usize = 32;
/// Une connexion Admin relayée sans un octet dans un sens ni dans l'autre pendant ce temps est
/// coupée (REL-15) : le navigateur en rouvre une au besoin.
pub const ADMIN_STREAM_IDLE: Duration = Duration::from_secs(300);
/// Les messages de contrôle d'un client (hors `ping` et `pong`) : 64 d'un coup, 32 par seconde (REL-19).
const CLIENT_MSGS_BURST: u32 = 64;
const CLIENT_MSGS_PERIOD: Duration = Duration::from_secs(2);
/// Les demandes d'une Station aux comptes (`attach_request`, `attach_status`, `enroll`) : 20 par
/// minute (REL-36) ; Admin n'en envoie qu'une ou deux par connexion.
const STATION_ACCOUNT_MSGS: u32 = 20;
/// Ses demandes pour l'écran dans un navigateur (`screen_renew`, `screen_opened`) : 60 par
/// minute, à part, pour que l'une des deux familles n'épuise jamais l'autre. Une Station en envoie deux
/// par minute, et une de plus à chaque changement.
const STATION_SCREEN_MSGS: u32 = 60;
/// La liste des personnes (`people`), plus longue à lire : 6 par minute, à part aussi. Admin la demande
/// quand son hôte ajoute une clé.
const STATION_PEOPLE_MSGS: u32 = 6;
/// Messages en attente d'envoi vers un bout, au plus : un bout qui ne lit pas
/// ses réponses (`pong`, `presence`…) est coupé au lieu de faire grossir la
/// mémoire du relais.
const CTL_QUEUE: usize = 1024;
/// Le temps laissé à un bout refusé pour lire son refus et raccrocher.
const REFUSE_LINGER: Duration = Duration::from_secs(2);

/// Un ordinateur relié, pour la carte de `/gestion`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Linked {
    pub id: String,
    /// Le code de l'appareil (« KQ7M-4XPA »), tiré de sa clé ; vide si elle n'en donne pas.
    pub code: String,
    /// Une session passe par le relais.
    pub session: bool,
}

pub struct StationPeer {
    pub id: String,
    /// Le code de l'appareil, tiré de la clé de son certificat.
    code: String,
    conn: Conn,
    ctl: Ctl,
    pub ip: IpAddr,
    admin_fp: String,
    sig: String,
    station_key: String,
    media: RwLock<Option<(u64, MediaSender)>>,
    next_flow: AtomicU64,
    /// Flux de la Station → (client, flux du client).
    flows: Mutex<HashMap<u64, (Weak<ClientPeer>, u64)>>,
    pending: Mutex<HashMap<u64, Pending>>,
    /// Ses adresses d'Admin sur le réseau et « Admin à distance » (`hello`, `admin_status`), en mémoire seulement.
    admin: Mutex<(Vec<String>, bool)>,
    /// Elle sert les flux `browser_tls` (`hello`, 0.11.8) : le TLS du navigateur passe jusqu'à elle.
    browser_tls: bool,
    /// Elle tient un certificat valable pour `<id>.<tls_zone>` (`hello`, `admin_status`) : les liens y mènent.
    tls_ready: std::sync::atomic::AtomicBool,
    /// Retirée de la table ou remplacée : ses paquets ne passent plus (lu sans verrou à chaque paquet, REL-34).
    gone: std::sync::atomic::AtomicBool,
    /// Ses demandes aux comptes (REL-36).
    account_msgs: Mutex<Bucket>,
    /// Ce qu'elle dit de son écran dans un navigateur (`admin_status`) ; en mémoire seulement.
    screen: Mutex<Option<ScreenStatus>>,
    screen_msgs: Mutex<Bucket>,
    people_msgs: Mutex<Bucket>,
}

/// Les adresses d'Admin sur le réseau données par une Station : 4 au plus, `http(s)://hôte[:port]`.
fn clean_admin_lan(list: Vec<String>) -> Vec<String> {
    list.into_iter()
        .filter(|a| {
            a.len() <= 200
                && a.strip_prefix("https://").or_else(|| a.strip_prefix("http://")).is_some_and(|rest| !rest.is_empty() && !rest.contains(['/', '?', '#', '@', ' ', '"', '<', '>']))
        })
        .take(4)
        .collect()
}

struct Pending {
    client: Weak<ClientPeer>,
    req: u32,
    cflow: u64,
}

pub struct ClientPeer {
    pub id: String,
    conn: Conn,
    ctl: Ctl,
    pub ip: IpAddr,
    pub station: Option<String>,
    media: RwLock<Option<(u64, MediaSender)>>,
    next_flow: AtomicU64,
    /// Flux du client → (Station, flux de la Station).
    flows: Mutex<HashMap<u64, (Weak<StationPeer>, u64)>>,
    /// Connexions TCP relayées en cours vers sa Station qui le tiennent occupé (pas Admin : REL-15).
    streams: AtomicUsize,
    /// Toutes ses connexions TCP relayées en cours (Admin compris), bornées par [`STREAMS_PER_CLIENT`].
    all_streams: AtomicUsize,
    /// Ses messages de contrôle (REL-19).
    msgs: Mutex<Bucket>,
    /// Retiré de la table ou remplacé (REL-34), comme pour une Station.
    gone: std::sync::atomic::AtomicBool,
    /// La dernière fois qu'il avait un flux ou une connexion en cours (ou
    /// son arrivée) : sa place se libère après `client_idle_secs` sans.
    last_active: Mutex<Instant>,
}

impl ClientPeer {
    /// Son adresse en ce moment : en QUIC, l'app garde sa connexion en changeant
    /// de réseau (du Wi-Fi à la 4G).
    fn ip_now(&self) -> IpAddr {
        match &self.conn {
            Conn::Quic(c) => c.remote_address().ip().to_canonical(),
            Conn::Yamux(_) => self.ip,
        }
    }

    /// Depuis quand il n'a ni flux ni connexion relayée ; `None` s'il en a.
    fn idle_since(&self) -> Option<Instant> {
        let busy = self.streams.load(Ordering::Relaxed) > 0 || !self.flows.lock().unwrap().is_empty();
        if busy { None } else { Some(*self.last_active.lock().unwrap()) }
    }

    fn touch(&self) {
        *self.last_active.lock().unwrap() = Instant::now();
    }
}

/// Une connexion TCP relayée d'un client, comptée tant qu'elle vit ; `busy` : elle le tient
/// occupé (une session, une console), une connexion Admin non (REL-15).
struct StreamBusy {
    peer: Arc<ClientPeer>,
    busy: bool,
}

impl StreamBusy {
    /// `None` : il a déjà [`STREAMS_PER_CLIENT`] connexions en cours.
    fn new(peer: Arc<ClientPeer>, busy: bool) -> Option<StreamBusy> {
        if peer.all_streams.fetch_add(1, Ordering::Relaxed) >= STREAMS_PER_CLIENT {
            peer.all_streams.fetch_sub(1, Ordering::Relaxed);
            return None;
        }
        if busy {
            peer.streams.fetch_add(1, Ordering::Relaxed);
        }
        peer.touch();
        Some(StreamBusy { peer, busy })
    }
}

impl Drop for StreamBusy {
    fn drop(&mut self) {
        self.peer.all_streams.fetch_sub(1, Ordering::Relaxed);
        if self.busy {
            self.peer.streams.fetch_sub(1, Ordering::Relaxed);
        }
        self.peer.touch();
    }
}

/// Un bout d'une connexion relayée : chaque lecture note l'heure (en ms depuis `start`).
struct Watched<'a, S> {
    inner: &'a mut S,
    start: Instant,
    last: &'a std::sync::atomic::AtomicU64,
}

impl<S: AsyncRead + Unpin> AsyncRead for Watched<'_, S> {
    fn poll_read(mut self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>, buf: &mut tokio::io::ReadBuf<'_>) -> std::task::Poll<std::io::Result<()>> {
        let before = buf.filled().len();
        let r = std::pin::Pin::new(&mut *self.inner).poll_read(cx, buf);
        if buf.filled().len() > before {
            self.last.store(self.start.elapsed().as_millis() as u64, Ordering::Relaxed);
        }
        r
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Watched<'_, S> {
    fn poll_write(mut self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>, buf: &[u8]) -> std::task::Poll<std::io::Result<usize>> {
        std::pin::Pin::new(&mut *self.inner).poll_write(cx, buf)
    }
    fn poll_flush(mut self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut *self.inner).poll_flush(cx)
    }
    fn poll_shutdown(mut self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut *self.inner).poll_shutdown(cx)
    }
}

/// `copy_bidirectional`, coupé après `idle` sans un octet dans un sens ni dans l'autre (`None` : jamais).
pub async fn copy_until_idle<A, B>(a: &mut A, b: &mut B, idle: Option<Duration>) -> (u64, u64)
where
    A: AsyncRead + AsyncWrite + Unpin,
    B: AsyncRead + AsyncWrite + Unpin,
{
    let Some(idle) = idle else { return tokio::io::copy_bidirectional(a, b).await.unwrap_or((0, 0)) };
    let start = Instant::now();
    let last = AtomicU64::new(0);
    let mut wa = Watched { inner: a, start, last: &last };
    let mut wb = Watched { inner: b, start, last: &last };
    let copy = tokio::io::copy_bidirectional(&mut wa, &mut wb);
    tokio::pin!(copy);
    let check = (idle / 4).max(Duration::from_millis(10));
    loop {
        tokio::select! {
            r = &mut copy => return r.unwrap_or((0, 0)),
            _ = tokio::time::sleep(check) => {
                let quiet = start.elapsed().saturating_sub(Duration::from_millis(last.load(Ordering::Relaxed)));
                if quiet >= idle {
                    return (0, 0);
                }
            }
        }
    }
}

/// Un client déjà là, vu par l'admission d'un nouveau ([`admit`]).
#[derive(Debug, Clone)]
pub struct Seat {
    pub id: String,
    pub ip: IpAddr,
    /// Inactif depuis (`None` : un flux ou une connexion en cours).
    pub idle_since: Option<Instant>,
}

/// L'adresse comptée pour les limites par adresse : IPv4 telle quelle (y
/// compris projetée en IPv6), IPv6 réduite à son /64 (un abonné en a tout un).
pub fn ip_key(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(v6) => {
            let s = v6.segments();
            IpAddr::V6(std::net::Ipv6Addr::new(s[0], s[1], s[2], s[3], 0, 0, 0, 0))
        }
        v4 => v4,
    }
}

/// L'admission d'un nouveau client d'une Station, depuis `ip` (déjà passée
/// par [`ip_key`]) : les clients qui doivent lui céder leur place (les plus
/// anciens inactifs : d'abord de la même adresse, au-delà de `per_ip`, puis
/// de toute la Station, au-delà de `per_station`), ou la limite qui le refuse
/// quand personne d'inactif ne peut céder.
pub fn admit(seats: &[Seat], ip: IpAddr, per_station: usize, per_ip: usize) -> Result<Vec<String>, &'static str> {
    fn oldest_idle<'a>(seats: impl Iterator<Item = &'a Seat>, need: usize) -> Option<Vec<String>> {
        let mut idle: Vec<&Seat> = seats.filter(|s| s.idle_since.is_some()).collect();
        if idle.len() < need {
            return None;
        }
        idle.sort_by_key(|s| s.idle_since);
        Some(idle.into_iter().take(need).map(|s| s.id.clone()).collect())
    }
    let mut evict: Vec<String> = Vec::new();
    let same_ip = seats.iter().filter(|s| s.ip == ip).count();
    if same_ip >= per_ip {
        let need = same_ip + 1 - per_ip.max(1);
        evict = oldest_idle(seats.iter().filter(|s| s.ip == ip), need).ok_or("clients_per_station_ip")?;
    }
    let left = seats.len() - evict.len();
    if left >= per_station {
        let need = left + 1 - per_station.max(1);
        let more = oldest_idle(seats.iter().filter(|s| !evict.contains(&s.id)), need).ok_or("clients_per_station")?;
        evict.extend(more);
    }
    Ok(evict)
}

pub struct Hub {
    /// Le lancement du relais.
    pub started: Instant,
    pub cfg: Arc<Config>,
    pub metrics: Arc<Metrics>,
    pub banlist: Arc<Banlist>,
    pub certs: Arc<CertStore>,
    stations: Mutex<HashMap<String, Arc<StationPeer>>>,
    clients: Mutex<HashMap<String, Arc<ClientPeer>>>,
    codes: Mutex<Codes>,
    lookups: Mutex<LookupLimiter>,
    /// Connexions de Station par minute, par adresse.
    station_hellos: Mutex<Buckets<IpAddr>>,
    web_clients: AtomicUsize,
    next_media: AtomicU64,
    cap: Option<AtomicRate>,
    /// Port écrit dans les liens (réglé une fois le port lié).
    pub link_port: AtomicU16,
    /// Les comptes KyberNow (`[accounts] enabled`), servis sous `/compte/…`.
    pub accounts: Option<Arc<Accounts>>,
    /// Les journaux déposés (`/v1/journal`), en mémoire.
    pub journals: Arc<crate::journal::Journals>,
    /// Appareils approuvés (`[access] approval`, docs/relais-prive-et-sso.md, 3), réglé au démarrage.
    pub approvals: std::sync::OnceLock<Arc<crate::approval::Approvals>>,
}

/// Une connexion de navigateur comptée tant qu'elle vit.
pub struct WebGuard(Arc<Hub>);

impl Drop for WebGuard {
    fn drop(&mut self) {
        self.0.web_clients.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Les messages vers un bout : une file bornée ([`CTL_QUEUE`]) ; pleine, le
/// bout ne lit plus ce qu'on lui envoie et sa connexion est coupée.
#[derive(Clone)]
struct Ctl {
    tx: mpsc::Sender<Msg>,
    conn: Conn,
}

impl Ctl {
    /// Faux si la connexion est finie, ou vient d'être coupée (file pleine).
    fn send(&self, msg: Msg) -> bool {
        match self.tx.try_send(msg) {
            Ok(()) => true,
            Err(mpsc::error::TrySendError::Full(_)) => {
                tracing::debug!("messages non lus : connexion coupée");
                self.conn.close("messages non lus");
                false
            }
            Err(mpsc::error::TrySendError::Closed(_)) => false,
        }
    }
}

fn start_writer<W: AsyncWrite + Unpin + Send + 'static>(mut w: W, conn: Conn) -> (Ctl, tokio::task::JoinHandle<()>) {
    let (tx, mut rx) = mpsc::channel::<Msg>(CTL_QUEUE);
    let task = tokio::spawn(async move {
        while let Some(m) = rx.recv().await {
            if write_msg(&mut w, &m).await.is_err() {
                break;
            }
        }
    });
    (Ctl { tx, conn }, task)
}

/// Refuse une connexion : le message part, l'autre bout raccroche après
/// l'avoir lu, et la connexion se ferme, au bout de [`REFUSE_LINGER`] au plus.
/// Fermer dès le message écrit le perdait parfois (QUIC jette ce qui n'est
/// pas encore parti, yamux s'arrête net) : l'appareil croyait le relais
/// injoignable, essayait en vain le repli TCP, et montrait une autre raison.
async fn refuse(conn: &Conn, tx: Ctl, writer: tokio::task::JoinHandle<()>, code: ErrorCode, why: &str) {
    let _ = tx.send(Msg::error(None, code, Some(why.to_string())));
    drop(tx);
    let _ = timeout(REFUSE_LINGER, async {
        let _ = writer.await;
        conn.closed().await;
    })
    .await;
    conn.close(why);
}

impl Hub {
    pub fn new(cfg: Arc<Config>, certs: Arc<CertStore>, banlist: Arc<Banlist>, accounts: Option<Arc<Accounts>>) -> Arc<Hub> {
        crate::ui::set_host(&cfg.domain);
        let now = Instant::now();
        let cap = (cfg.global_cap_mbps > 0).then(|| {
            // Sans verrou : il est pris à chaque paquet (REL-34).
            AtomicRate::new(cfg.global_cap_mbps * 1_000_000 / 8, now)
        });
        let hub = Arc::new(Hub {
            started: now,
            lookups: Mutex::new(LookupLimiter::new(&cfg.limits, now)),
            station_hellos: Mutex::new(Buckets::new(cfg.limits.stations_per_minute_per_ip, Duration::from_secs(60))),
            link_port: AtomicU16::new(cfg.listen.port()),
            cfg,
            metrics: Arc::new(Metrics::default()),
            banlist,
            certs,
            stations: Mutex::new(HashMap::new()),
            clients: Mutex::new(HashMap::new()),
            codes: Mutex::new(Codes::default()),
            web_clients: AtomicUsize::new(0),
            next_media: AtomicU64::new(1),
            cap,
            accounts,
            journals: Arc::new(crate::journal::Journals::new()),
            approvals: std::sync::OnceLock::new(),
        });
        // Les comptes envoient `attached` et `detached` aux Stations par le hub.
        if let Some(accounts) = &hub.accounts {
            let link: Weak<dyn StationLink> = Arc::downgrade(&hub) as Weak<dyn StationLink>;
            accounts.stations.set_link(link);
        }
        hub
    }

    pub fn station(&self, id: &str) -> Option<Arc<StationPeer>> {
        self.stations.lock().unwrap().get(id).cloned()
    }

    fn client(&self, id: &str) -> Option<Arc<ClientPeer>> {
        self.clients.lock().unwrap().get(id).cloned()
    }

    /// Les ordinateurs reliés, et si une session y passe : ce que montre la carte de `/gestion`.
    pub fn linked(&self) -> Vec<Linked> {
        let stations: Vec<Arc<StationPeer>> = self.stations.lock().unwrap().values().cloned().collect();
        let mut list: Vec<Linked> = stations.iter().map(|s| Linked { id: s.id.clone(), code: s.code.clone(), session: !s.flows.lock().unwrap().is_empty() }).collect();
        list.sort_by(|a, b| a.id.cmp(&b.id));
        list
    }

    pub fn web_guard(self: &Arc<Self>) -> WebGuard {
        self.web_clients.fetch_add(1, Ordering::Relaxed);
        WebGuard(self.clone())
    }

    pub fn gauges(&self) -> Gauges {
        let stations = self.stations.lock().unwrap();
        let clients = self.clients.lock().unwrap();
        let (journals, journal_bytes) = self.journals.usage();
        let avg = |rtts: Vec<Duration>| (!rtts.is_empty()).then(|| rtts.iter().map(Duration::as_secs_f64).sum::<f64>() / rtts.len() as f64);
        Gauges {
            stations_quic: stations.values().filter(|s| s.conn.transport() == Transport::Quic).count(),
            stations_tcp: stations.values().filter(|s| s.conn.transport() == Transport::Tcp).count(),
            clients_app: clients.len(),
            clients_web: self.web_clients.load(Ordering::Relaxed),
            sessions: clients.values().filter(|c| !c.flows.lock().unwrap().is_empty()).count(),
            codes: self.codes.lock().unwrap().active(Instant::now()),
            journals,
            journal_bytes,
            rtt_station: avg(stations.values().filter_map(|s| s.conn.rtt()).collect()),
            rtt_client: avg(clients.values().filter_map(|c| c.conn.rtt()).collect()),
            cert_expiry: self.certs.expires_in(),
        }
    }

    /// Ménage périodique : seaux de recherche, codes tombés.
    pub fn sweep(&self) {
        let now = Instant::now();
        self.lookups.lock().unwrap().sweep(now);
        self.station_hellos.lock().unwrap().sweep(now);
        self.codes.lock().unwrap().sweep(now);
        self.journals.sweep(now);
    }

    // --- Codes ---------------------------------------------------------------

    /// `GET /v1/codes/{code}` : `Err` = trop d'essais (réessayer dans ce temps).
    /// La limite des recherches de code, pour d'autres demandes faites sans compte (« Demander l'accès »).
    pub fn check_lookup_limit(&self, ip: IpAddr) -> Result<(), Duration> {
        self.lookups.lock().unwrap().check(ip, Instant::now()).map_err(|(wait, limit)| {
            self.metrics.limit_hit(limit);
            wait
        })
    }

    pub fn lookup_code(&self, code: &str, ip: IpAddr) -> Result<Option<CodeLookup>, Duration> {
        if let Err((wait, limit)) = self.lookups.lock().unwrap().check(ip, Instant::now()) {
            self.metrics.limit_hit(limit);
            self.metrics.lookup("limited");
            return Err(wait);
        }
        let station = self.codes.lock().unwrap().lookup(code, Instant::now());
        let found = station.map(|id| match self.station(&id) {
            Some(s) => CodeLookup {
                station: id,
                station_key: s.station_key.clone(),
                admin_fp: s.admin_fp.clone(),
                sig: s.sig.clone(),
                online: true,
            },
            // Station partie depuis moins de 120 s : on connaît encore son identifiant.
            None => CodeLookup { station: id, station_key: String::new(), admin_fp: String::new(), sig: String::new(), online: false },
        });
        self.metrics.lookup(if found.is_some() { "found" } else { "unknown" });
        Ok(found)
    }

    // --- Connexions des bouts ----------------------------------------------

    /// Sert une connexion de messages (`kn-ctl/1`, ou repli `kn-tcp/1`).
    /// `spki` : la clé du certificat client, s'il y en a un.
    /// `sni` : le nom demandé par la connexion TLS (la preuve d'une app peut viser lui ou `domain`).
    pub async fn serve_ctl(self: Arc<Self>, conn: Conn, spki: Option<Vec<u8>>, ip: IpAddr, sni: Option<String>) {
        let Ok(Some(ctl)) = timeout(HELLO_TIMEOUT, conn.accept()).await else {
            conn.close("pas de flux de messages");
            return;
        };
        let (mut read, write) = tokio::io::split(ctl);
        let hello = match timeout(HELLO_TIMEOUT, read_msg(&mut read)).await {
            Ok(Ok(Some(Msg::Hello(h)))) => h,
            _ => {
                conn.close("pas de hello");
                return;
            }
        };
        let (tx, writer) = start_writer(write, conn.clone());
        if hello.v == 0 {
            return refuse(&conn, tx, writer, ErrorCode::Version, "version").await;
        }
        if let Some(approvals) = self.approvals.get()
            && let Err((code, device)) = self.approval_gate(approvals.clone(), &hello, spki.as_deref(), ip, sni.as_deref()).await
        {
            return refuse(&conn, tx, writer, code, &device).await;
        }
        match hello.role {
            Role::Station => self.station_session(conn, read, tx, writer, hello, spki, ip).await,
            Role::Client => self.client_session(conn, read, tx, writer, hello, ip).await,
        }
    }

    /// Relais à appareils approuvés : l'app (par la preuve de sa clé) ou la Station (par la clé
    /// de son certificat) doit être acceptée par le gestionnaire. Les invités d'un partage passent
    /// avec un code actif de la Station qu'ils visent : c'est l'hôte, déjà accepté, qui les fait
    /// entrer. Refus : le code de l'appareil (vide pour une app d'avant, sans clé).
    async fn approval_gate(
        &self,
        approvals: Arc<crate::approval::Approvals>,
        hello: &Hello,
        spki: Option<&[u8]>,
        ip: IpAddr,
        sni: Option<&str>,
    ) -> Result<(), (ErrorCode, String)> {
        use crate::approval::{Arrival, Kind, Status};
        let pending = |code: &str| (ErrorCode::ApprovalPending, code.to_string());
        let (code, kind, name) = match hello.role {
            Role::Station => {
                let raw = spki.and_then(lookup::ed25519_key).ok_or_else(|| pending(""))?;
                (kybernow_tunnel::device::code(raw), Kind::Station, String::new())
            }
            Role::Client => {
                if let (Some(share), Some(station)) = (&hello.share_code, &hello.station)
                    && self.codes.lock().unwrap().lookup(share, Instant::now()).as_ref() == Some(station)
                {
                    return Ok(());
                }
                let token = hello.token.as_deref().unwrap_or_default();
                let proof = hello.device.as_ref().ok_or_else(|| pending(""))?;
                // Signée pour le nom du relais, ou pour celui que l'app a joint (un autre nom du même relais).
                let code = kybernow_tunnel::device::verify_hello(proof, &self.cfg.domain, token)
                    .or_else(|| sni.and_then(|s| kybernow_tunnel::device::verify_hello(proof, s, token)))
                    .ok_or_else(|| pending(""))?;
                (code, Kind::App, proof.name.clone())
            }
        };
        let version = hello.version.clone().unwrap_or_default();
        let ip_text = ip.to_canonical().to_string();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or_default();
        let c = code.clone();
        let decided = tokio::task::spawn_blocking(move || {
            approvals.arrive(&Arrival { code: &c, kind, name: &name, version: &version, ip: &ip_text }, now)
        })
        .await;
        match decided {
            Ok(Ok((Status::Accepted, _))) => Ok(()),
            Ok(Ok((Status::Denied, _))) => Err((ErrorCode::ApprovalDenied, code)),
            Ok(Ok((Status::Pending, new))) => {
                if new {
                    tracing::info!(appareil = %code, sorte = kind.as_str(), "appareil en attente de l'accord du gestionnaire (kybernow-relay appareils accepter {code})");
                }
                Err(pending(&code))
            }
            Ok(Err(e)) => {
                tracing::warn!("base des appareils : {e:#}");
                Err(pending(&code))
            }
            Err(_) => Err(pending(&code)),
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn station_session(
        self: Arc<Self>,
        conn: Conn,
        mut read: ReadHalf<RelayStream>,
        tx: Ctl,
        writer: tokio::task::JoinHandle<()>,
        hello: Hello,
        spki: Option<Vec<u8>>,
        ip: IpAddr,
    ) {
        // Les limites par adresse comptent un /64 en IPv6 (REL-18).
        if self.station_hellos.lock().unwrap().take(&ip_key(ip), Instant::now()).is_err() {
            self.metrics.limit_hit("stations_per_minute_ip");
            return refuse(&conn, tx, writer, ErrorCode::TooMany, "trop de connexions de Station pour cette adresse").await;
        }
        let Some(spki) = spki else {
            return refuse(&conn, tx, writer, ErrorCode::BadRequest, "certificat client manquant").await;
        };
        let (Some(admin_fp), Some(sig)) = (hello.admin_fp.clone(), hello.sig.clone()) else {
            return refuse(&conn, tx, writer, ErrorCode::BadRequest, "empreinte d'Admin manquante").await;
        };
        let sig_ok = base64::engine::general_purpose::STANDARD.decode(&sig).is_ok_and(|s| lookup::verify_sig(&spki, &admin_fp, &s));
        if !sig_ok {
            return refuse(&conn, tx, writer, ErrorCode::BadRequest, "signature de l'empreinte").await;
        }
        let id = id::station_id(&spki);
        let others = self.stations.lock().unwrap().values().filter(|s| ip_key(s.ip) == ip_key(ip) && s.id != id).count();
        if others >= self.cfg.limits.stations_per_ip {
            self.metrics.limit_hit("stations_per_ip");
            return refuse(&conn, tx, writer, ErrorCode::TooMany, "trop de Stations pour cette adresse").await;
        }
        let peer = Arc::new(StationPeer {
            id: id.clone(),
            code: lookup::ed25519_key(&spki).map(kybernow_tunnel::device::code).unwrap_or_default(),
            conn: conn.clone(),
            ctl: tx.clone(),
            ip,
            admin_fp,
            sig,
            station_key: base64::engine::general_purpose::STANDARD.encode(&spki),
            media: RwLock::new(None),
            next_flow: AtomicU64::new(1),
            flows: Mutex::new(HashMap::new()),
            pending: Mutex::new(HashMap::new()),
            admin: Mutex::new((clean_admin_lan(hello.admin_lan.clone()), hello.remote_admin)),
            browser_tls: hello.browser_tls,
            tls_ready: std::sync::atomic::AtomicBool::new(hello.browser_tls && hello.tls_ready),
            gone: std::sync::atomic::AtomicBool::new(false),
            account_msgs: Mutex::new(Bucket::new(STATION_ACCOUNT_MSGS, Duration::from_secs(60), Instant::now())),
            screen: Mutex::new(None),
            screen_msgs: Mutex::new(Bucket::new(STATION_SCREEN_MSGS, Duration::from_secs(60), Instant::now())),
            people_msgs: Mutex::new(Bucket::new(STATION_PEOPLE_MSGS, Duration::from_secs(60), Instant::now())),
        });
        let old = self.stations.lock().unwrap().insert(id.clone(), peer.clone());
        if let Some(old) = old {
            old.gone.store(true, Ordering::Release);
            let _ = old.ctl.send(Msg::error(None, ErrorCode::Replaced, None));
            old.conn.close("remplacée");
            self.drop_station_flows(&old);
        }
        let kept = self.codes.lock().unwrap().station_back(&id, &hello.codes, self.cfg.limits.codes_per_station, Instant::now());
        let _ = tx.send(Msg::Welcome(Welcome { v: 1, id: id.clone(), relay: VERSION.into(), online: None, codes: kept }));
        // Navigateur chiffré de bout en bout (docs/relais.md) : la zone, à une Station qui sait s'en servir.
        if hello.browser_tls
            && let Some(zone) = self.tls_zone()
        {
            let _ = tx.send(Msg::TlsZone { zone });
        }
        let watcher = hello.observe.then(|| tell_observed(&conn, tx.clone())).flatten();
        tracing::info!(station = %id, transport = %conn.transport(), version = hello.version.as_deref().unwrap_or("?"), "Station connectée");
        // Le journal n'a pas d'adresse IP, sauf demandé (`RUST_LOG=debug`) : docs/juridique/confidentialite.md.
        tracing::debug!(station = %id, ip = %ip, "adresse de la Station");
        self.notify_station(&id, true);
        // Les flux se prennent à part : une lecture de message interrompue
        // perdrait le début d'une trame.
        let acceptor = {
            let (hub, peer, conn) = (self.clone(), peer.clone(), conn.clone());
            tokio::spawn(async move {
                while let Some(s) = conn.accept().await {
                    tokio::spawn(hub.clone().station_stream(peer.clone(), s));
                }
            })
        };
        let transport = conn.transport();
        let pinger = pinger(transport, tx.clone());
        while let Some(msg) = read_with_watchdog(&mut read, transport).await {
            self.station_msg(&peer, msg);
        }
        acceptor.abort();
        if let Some(p) = pinger {
            p.abort();
        }
        if let Some(w) = watcher {
            w.abort();
        }
        self.station_gone(&peer);
        conn.close("fin");
        drop(writer);
    }

    fn station_msg(&self, peer: &Arc<StationPeer>, msg: Msg) {
        match msg {
            Msg::Reserve { req, preferred } => {
                let code = self.codes.lock().unwrap().reserve(&peer.id, preferred.as_deref(), self.cfg.limits.codes_per_station, Instant::now());
                let _ = peer.ctl.send(match code {
                    Some(code) => Msg::Reserved { req, code },
                    None => Msg::error(Some(req), ErrorCode::NoCode, None),
                });
            }
            Msg::Release { code } => self.codes.lock().unwrap().release(&peer.id, &code),
            Msg::FlowAccept { flow, direct } => {
                let pending = peer.pending.lock().unwrap().remove(&flow);
                let Some(p) = pending else { return };
                match p.client.upgrade() {
                    Some(client) if self.is_current_client(&client) => {
                        client.touch();
                        client.flows.lock().unwrap().insert(p.cflow, (Arc::downgrade(peer), flow));
                        peer.flows.lock().unwrap().insert(flow, (Arc::downgrade(&client), p.cflow));
                        let _ = client.ctl.send(Msg::FlowReady { req: p.req, flow: p.cflow, direct });
                    }
                    _ => {
                        let _ = peer.ctl.send(Msg::FlowClose { flow });
                    }
                }
            }
            Msg::FlowRefuse { flow, reason } => {
                let pending = peer.pending.lock().unwrap().remove(&flow);
                if let Some(client) = pending.as_ref().and_then(|p| p.client.upgrade()) {
                    let _ = client.ctl.send(Msg::FlowRefused { req: pending.expect("demande").req, reason });
                }
            }
            Msg::FlowClose { flow } => {
                let link = peer.flows.lock().unwrap().remove(&flow);
                if let Some((client, cflow)) = link
                    && let Some(client) = client.upgrade()
                {
                    client.flows.lock().unwrap().remove(&cflow);
                    let _ = client.ctl.send(Msg::FlowClose { flow: cflow });
                }
            }
            Msg::Ping { n } => {
                let _ = peer.ctl.send(Msg::Pong { n });
            }
            Msg::Pong { n } => pong(&peer.conn, n),
            // Comptes KyberNow (docs/comptes.md, « Rattacher une Station ») :
            // seulement par la connexion de contrôle de la Station elle-même.
            Msg::AttachRequest { req, .. } | Msg::AttachStatus { req } | Msg::Enroll { req, .. }
                if peer.account_msgs.lock().unwrap().take(Instant::now()).is_err() =>
            {
                self.metrics.limit_hit("station_account_msgs");
                let _ = peer.ctl.send(Msg::error(Some(req), ErrorCode::TooMany, None));
            }
            // La table des codes en attente se parcourt hors de l'exécuteur (REL-36).
            Msg::AttachRequest { req, name } => match self.accounts.clone() {
                Some(accounts) => {
                    let (ctl, station) = (peer.ctl.clone(), peer.id.clone());
                    tokio::task::spawn_blocking(move || {
                        let (code, url, expires) = accounts.attach_request(&station, &name);
                        let _ = ctl.send(Msg::AttachCode { req, code, url, expires });
                    });
                }
                None => {
                    let _ = peer.ctl.send(Msg::error(Some(req), ErrorCode::NoAccounts, None));
                }
            },
            Msg::AttachStatus { req } => match self.accounts.clone() {
                // La base, hors de l'exécuteur.
                Some(accounts) => {
                    let (ctl, station) = (peer.ctl.clone(), peer.id.clone());
                    tokio::task::spawn_blocking(move || {
                        let _ = ctl.send(accounts.attach_status(&station, req));
                    });
                }
                None => {
                    let _ = peer.ctl.send(Msg::error(Some(req), ErrorCode::NoAccounts, None));
                }
            },
            // Lot 5 : un jeton d'enrôlement (installation silencieuse), seulement par la Station elle-même.
            Msg::Enroll { req, token, name } => match self.accounts.clone() {
                Some(accounts) => {
                    let (ctl, station) = (peer.ctl.clone(), peer.id.clone());
                    tokio::task::spawn_blocking(move || {
                        let _ = ctl.send(accounts.enroll(&station, &token, &name, req));
                    });
                }
                None => {
                    let _ = peer.ctl.send(Msg::error(Some(req), ErrorCode::NoAccounts, None));
                }
            },
            // « Admin depuis KyberNow Share » (docs/comptes.md).
            Msg::AdminStatus { admin_lan, remote_admin, tls_ready, screen } => {
                *peer.screen.lock().unwrap() = crate::accounts::screens::clean_status(screen);
                *peer.admin.lock().unwrap() = (clean_admin_lan(admin_lan), remote_admin);
                peer.tls_ready.store(peer.browser_tls && tls_ready, Ordering::Relaxed);
            }
            Msg::AdminOpened { account, name } => {
                if let Some(accounts) = self.accounts.clone() {
                    let station = peer.id.clone();
                    tokio::task::spawn_blocking(move || accounts.admin_opened(&station, &account, &name));
                }
            }
            // L'écran dans un navigateur (docs/ouvrir-dans-le-navigateur.md).
            Msg::People { req } if peer.people_msgs.lock().unwrap().take(Instant::now()).is_err() => {
                self.metrics.limit_hit("station_people_msgs");
                let _ = peer.ctl.send(Msg::error(Some(req), ErrorCode::TooMany, None));
            }
            Msg::ScreenRenew { req, .. } if peer.screen_msgs.lock().unwrap().take(Instant::now()).is_err() => {
                self.metrics.limit_hit("station_screen_msgs");
                let _ = peer.ctl.send(Msg::error(Some(req), ErrorCode::TooMany, None));
            }
            Msg::ScreenRenew { req, .. } | Msg::People { req } if self.accounts.is_none() => {
                let _ = peer.ctl.send(Msg::error(Some(req), ErrorCode::NoAccounts, None));
            }
            Msg::ScreenRenew { req, sessions } => {
                let accounts = self.accounts.clone().expect("vérifié");
                let (ctl, station) = (peer.ctl.clone(), peer.id.clone());
                tokio::task::spawn_blocking(move || {
                    let _ = ctl.send(accounts.screen_renew(&station, req, sessions));
                });
            }
            Msg::People { req } => {
                let accounts = self.accounts.clone().expect("vérifié");
                let (ctl, station) = (peer.ctl.clone(), peer.id.clone());
                tokio::task::spawn_blocking(move || {
                    let _ = ctl.send(accounts.screen_people(&station, req));
                });
            }
            // Perdue par la limite, elle se note à la première demande de la Station.
            Msg::ScreenOpened { id, account, browser } => {
                if let Some(accounts) = self.accounts.clone().filter(|_| peer.screen_msgs.lock().unwrap().take(Instant::now()).is_ok()) {
                    let station = peer.id.clone();
                    tokio::task::spawn_blocking(move || accounts.screen_opened(&station, ScreenAsk { id, account, browser }));
                }
            }
            Msg::Detach {} => {
                if let Some(accounts) = self.accounts.clone() {
                    let station = peer.id.clone();
                    tokio::task::spawn_blocking(move || accounts.station_detached(&station));
                }
            }
            _ => {}
        }
    }

    /// Un flux ouvert par la Station : seulement la connexion des paquets du repli TCP.
    async fn station_stream(self: Arc<Self>, peer: Arc<StationPeer>, mut s: RelayStream) {
        match timeout(HELLO_TIMEOUT, read_msg(&mut s)).await {
            Ok(Ok(Some(Msg::Media { .. }))) => {
                let (tx, rx) = media_over_stream(s);
                self.station_media(peer, tx, rx).await;
            }
            _ => s.reset(),
        }
    }

    /// Toujours dans la table (ni retirée ni remplacée) : un drapeau, sans verrou ni hachage (REL-34).
    fn is_current_station(&self, peer: &Arc<StationPeer>) -> bool {
        !peer.gone.load(Ordering::Acquire)
    }

    fn is_current_client(&self, peer: &Arc<ClientPeer>) -> bool {
        !peer.gone.load(Ordering::Acquire)
    }

    /// Prévient les clients de cette Station qu'elle part ou revient.
    fn notify_station(&self, id: &str, online: bool) {
        let clients: Vec<Arc<ClientPeer>> = self.clients.lock().unwrap().values().filter(|c| c.station.as_deref() == Some(id)).cloned().collect();
        for c in clients {
            let _ = c.ctl.send(Msg::Station { online });
        }
    }

    /// Oublie les flux d'une Station (partie ou remplacée) des deux côtés.
    fn drop_station_flows(&self, peer: &StationPeer) {
        let flows: Vec<(Weak<ClientPeer>, u64)> = peer.flows.lock().unwrap().drain().map(|(_, v)| v).collect();
        for (client, cflow) in flows {
            if let Some(c) = client.upgrade() {
                c.flows.lock().unwrap().remove(&cflow);
            }
        }
        let pending: Vec<Pending> = peer.pending.lock().unwrap().drain().map(|(_, p)| p).collect();
        for p in pending {
            if let Some(c) = p.client.upgrade() {
                let _ = c.ctl.send(Msg::FlowRefused { req: p.req, reason: "offline".into() });
            }
        }
    }

    fn station_gone(&self, peer: &Arc<StationPeer>) {
        let current = {
            let mut map = self.stations.lock().unwrap();
            let current = map.get(&peer.id).is_some_and(|p| Arc::ptr_eq(p, peer));
            if current {
                map.remove(&peer.id);
            }
            peer.gone.store(true, Ordering::Release);
            current
        };
        self.drop_station_flows(peer);
        if current {
            self.codes.lock().unwrap().station_left(&peer.id, Instant::now());
            self.notify_station(&peer.id, false);
            tracing::info!(station = %peer.id, "Station partie");
        }
    }

    async fn client_session(
        self: Arc<Self>,
        conn: Conn,
        mut read: ReadHalf<RelayStream>,
        tx: Ctl,
        writer: tokio::task::JoinHandle<()>,
        hello: Hello,
        ip: IpAddr,
    ) {
        let Some(token) = hello.token.filter(|t| id::is_token(t)) else {
            return refuse(&conn, tx, writer, ErrorCode::BadRequest, "jeton").await;
        };
        if hello.station.as_deref().is_some_and(|s| !id::is_station_id(s)) {
            return refuse(&conn, tx, writer, ErrorCode::BadRequest, "identifiant de Station").await;
        }
        let id = id::client_id(&token);
        let peer = Arc::new(ClientPeer {
            id: id.clone(),
            conn: conn.clone(),
            ctl: tx.clone(),
            ip,
            station: hello.station.clone(),
            media: RwLock::new(None),
            next_flow: AtomicU64::new(1),
            flows: Mutex::new(HashMap::new()),
            streams: AtomicUsize::new(0),
            all_streams: AtomicUsize::new(0),
            msgs: Mutex::new(Bucket::new(CLIENT_MSGS_BURST, CLIENT_MSGS_PERIOD, Instant::now())),
            gone: std::sync::atomic::AtomicBool::new(false),
            last_active: Mutex::new(Instant::now()),
        });
        // Admis, et ceux qui lui cèdent leur place, sous le même verrou : deux
        // arrivées en même temps ne dépassent pas les limites.
        let admitted = {
            let mut map = self.clients.lock().unwrap();
            let evicted = match &hello.station {
                Some(station) => {
                    let seats: Vec<Seat> = map
                        .values()
                        .filter(|c| c.station.as_ref() == Some(station) && c.id != id)
                        .map(|c| Seat { id: c.id.clone(), ip: ip_key(c.ip), idle_since: c.idle_since() })
                        .collect();
                    let limits = &self.cfg.limits;
                    admit(&seats, ip_key(ip), limits.clients_per_station, limits.clients_per_station_per_ip)
                        .map(|ids| ids.iter().filter_map(|i| map.remove(i)).inspect(|c| c.gone.store(true, Ordering::Release)).collect::<Vec<_>>())
                }
                None => Ok(Vec::new()),
            };
            evicted.map(|evicted| {
                let old = map.insert(id.clone(), peer.clone());
                if let Some(o) = &old {
                    o.gone.store(true, Ordering::Release);
                }
                (old, evicted)
            })
        };
        let (old, evicted) = match admitted {
            Ok(a) => a,
            Err(limit) => {
                self.metrics.limit_hit(limit);
                let why = if limit == "clients_per_station_ip" { "trop de clients pour cette Station depuis cette adresse" } else { "trop de clients pour cette Station" };
                return refuse(&conn, tx, writer, ErrorCode::TooMany, why).await;
            }
        };
        for gone in evicted {
            self.metrics.limit_hit("client_yielded");
            tracing::debug!(client = %gone.id, "client inactif : place cédée");
            self.let_go(&gone, "place cédée à un autre client");
        }
        if let Some(old) = old {
            let _ = old.ctl.send(Msg::error(None, ErrorCode::Replaced, None));
            old.conn.close("remplacé");
            self.drop_client_flows(&old);
        }
        let online = hello.station.as_deref().map(|s| self.station(s).is_some());
        let _ = tx.send(Msg::Welcome(Welcome { v: 1, id: id.clone(), relay: VERSION.into(), online, codes: vec![] }));
        let watcher = hello.observe.then(|| tell_observed(&conn, tx.clone())).flatten();
        tracing::debug!(client = %id, "client connecté");
        // L'aller-retour de la Station, toutes les 5 s, pour la ligne « Chemin ».
        let stats = hello.station.clone().map(|station| {
            let (hub, ctl) = (self.clone(), tx.clone());
            tokio::spawn(async move {
                let mut tick = tokio::time::interval(Duration::from_secs(5));
                loop {
                    tick.tick().await;
                    let rtt = hub.station(&station).and_then(|s| s.conn.rtt());
                    if let Some(rtt) = rtt
                        && !ctl.send(Msg::Stats { rtt_station_ms: Some(rtt.as_millis().min(u128::from(u32::MAX)) as u32) })
                    {
                        return;
                    }
                }
            })
        });
        let acceptor = {
            let (hub, peer, conn) = (self.clone(), peer.clone(), conn.clone());
            tokio::spawn(async move {
                while let Some(s) = conn.accept().await {
                    tokio::spawn(hub.clone().client_stream(peer.clone(), s));
                }
            })
        };
        let transport = conn.transport();
        let pinger = pinger(transport, tx.clone());
        while let Some(msg) = read_with_watchdog(&mut read, transport).await {
            self.client_msg(&peer, msg);
        }
        acceptor.abort();
        if let Some(p) = pinger {
            p.abort();
        }
        if let Some(s) = stats {
            s.abort();
        }
        if let Some(w) = watcher {
            w.abort();
        }
        self.client_gone(&peer);
        conn.close("fin");
        drop(writer);
    }

    fn client_msg(&self, peer: &Arc<ClientPeer>, msg: Msg) {
        // Les messages de contrôle, au-delà de leur seau, sont jetés (REL-19) ; une ouverture de flux est refusée.
        if !matches!(msg, Msg::Ping { .. } | Msg::Pong { .. }) && peer.msgs.lock().unwrap().take(Instant::now()).is_err() {
            self.metrics.limit_hit("client_msgs");
            if let Msg::OpenFlow { req, .. } = msg {
                let _ = peer.ctl.send(Msg::FlowRefused { req, reason: "too_many".into() });
            }
            return;
        }
        match msg {
            Msg::OpenFlow { req, key, to, host_id, port, holder } => {
                // Vers une console (docs/relais.md, « Consoles PlayStation ») :
                // passé tel quel à la Station, qui seule décide ; incomplet, refusé.
                // Vers le tunnel de la Station (docs/connexion-directe.md) : de même,
                // et ce flux de service ne prend pas la place d'un autre.
                let tunnel = to == Some(To::Tunnel);
                let (to, host_id, port, holder) = if tunnel {
                    (to, None, None, None)
                } else {
                    let console = ConsoleTarget::from_fields(to, &host_id, port).ok().filter(|_| holder.as_deref().is_none_or(holder_ok));
                    let Some(console) = console else {
                        let _ = peer.ctl.send(Msg::FlowRefused { req, reason: "bad_request".into() });
                        return;
                    };
                    let (to, host_id, port) = ConsoleTarget::fields(console.as_ref());
                    (to, host_id, port, holder)
                };
                let Some(station) = peer.station.as_deref().and_then(|s| self.station(s)) else {
                    let _ = peer.ctl.send(Msg::FlowRefused { req, reason: "offline".into() });
                    return;
                };
                let pending_mine =
                    station.pending.lock().unwrap().values().filter(|p| p.client.upgrade().is_some_and(|c| Arc::ptr_eq(&c, peer))).count();
                if peer.flows.lock().unwrap().len() + pending_mine >= self.cfg.limits.flows_per_client + usize::from(tunnel) {
                    self.metrics.limit_hit("flows_per_client");
                    let _ = peer.ctl.send(Msg::FlowRefused { req, reason: "too_many".into() });
                    return;
                }
                let sflow = station.next_flow.fetch_add(1, Ordering::Relaxed);
                let cflow = peer.next_flow.fetch_add(1, Ordering::Relaxed);
                station.pending.lock().unwrap().insert(sflow, Pending { client: Arc::downgrade(peer), req, cflow });
                let _ = station.ctl.send(Msg::FlowOpen { flow: sflow, client: peer.id.clone(), key, ip: peer.ip_now(), to, host_id, port, holder });
                let (st, client) = (Arc::downgrade(&station), Arc::downgrade(peer));
                tokio::spawn(async move {
                    tokio::time::sleep(FLOW_TIMEOUT).await;
                    let late = st.upgrade().and_then(|s| s.pending.lock().unwrap().remove(&sflow));
                    if let (Some(p), Some(c)) = (late, client.upgrade()) {
                        let _ = c.ctl.send(Msg::FlowRefused { req: p.req, reason: "timeout".into() });
                    }
                });
            }
            Msg::FlowClose { flow } => {
                let link = peer.flows.lock().unwrap().remove(&flow);
                if let Some((station, sflow)) = link
                    && let Some(station) = station.upgrade()
                {
                    station.flows.lock().unwrap().remove(&sflow);
                    let _ = station.ctl.send(Msg::FlowClose { flow: sflow });
                }
            }
            Msg::Status { req, stations } => {
                // Une question : un client sans Station n'est pas inactif tant qu'il en pose (REL-19).
                peer.touch();
                let online = stations.iter().take(MAX_STATUS).map(|s| self.station(s).is_some()).collect();
                let _ = peer.ctl.send(Msg::Presence { req, online });
            }
            Msg::Ping { n } => {
                let _ = peer.ctl.send(Msg::Pong { n });
            }
            Msg::Pong { n } => pong(&peer.conn, n),
            _ => {}
        }
    }

    /// Un flux ouvert par une app : une connexion TCP vers sa Station, ou la
    /// connexion des paquets du repli TCP.
    async fn client_stream(self: Arc<Self>, peer: Arc<ClientPeer>, mut s: RelayStream) {
        match timeout(HELLO_TIMEOUT, read_msg(&mut s)).await {
            Ok(Ok(Some(Msg::Open { service, to, host_id, port, holder }))) => {
                // Admin ne tient pas la place du client, et se coupe s'il se tait (REL-15).
                let Some(_busy) = StreamBusy::new(peer.clone(), service != Service::AdminTls) else {
                    self.metrics.limit_hit("streams_per_client");
                    return s.reset();
                };
                let idle = (service == Service::AdminTls).then_some(ADMIN_STREAM_IDLE);
                let station = peer.station.as_deref().and_then(|id| self.station(id));
                let Some(station) = station else { return s.reset() };
                // L'en-tête, que seul le relais écrit : vers une console, avec
                // son identifiant et son port (la Station décide) ; `console_tcp`
                // sans console, ou une console pour un autre service : coupé.
                let header = match (service, ConsoleTarget::from_fields(to, &host_id, port)) {
                    (Service::ConsoleTcp, Ok(Some(target))) => StreamHeader::console_tcp(peer.id.clone(), peer.ip_now(), &target),
                    (Service::ConsoleTcp, _) | (_, Err(())) | (_, Ok(Some(_))) => return s.reset(),
                    (Service::KyberTcp, _) if !holder.as_deref().is_none_or(holder_ok) => return s.reset(),
                    (_, Ok(None)) => StreamHeader {
                        holder: holder.filter(|_| service == Service::KyberTcp),
                        ..StreamHeader::new(service.kind(), peer.id.clone(), peer.ip_now(), None)
                    },
                };
                let Some(mut to_station) = open_to_station(&station, header).await else { return s.reset() };
                let (up, down) = copy_until_idle(&mut s, &mut to_station, idle).await;
                self.metrics.add_bytes(Leg::Stream, Dir::ToStation, up);
                self.metrics.add_bytes(Leg::Stream, Dir::ToClient, down);
                if service == Service::KyberTcp {
                    tracing::debug!(client = %peer.id, up, down, "flux Kyber terminé");
                }
            }
            Ok(Ok(Some(Msg::Media { token }))) if token.as_deref().map(id::client_id).as_deref() == Some(peer.id.as_str()) => {
                let (tx, rx) = media_over_stream(s);
                self.client_media(peer, tx, rx).await;
            }
            _ => s.reset(),
        }
    }

    fn drop_client_flows(&self, peer: &ClientPeer) {
        let flows: Vec<(Weak<StationPeer>, u64)> = peer.flows.lock().unwrap().drain().map(|(_, v)| v).collect();
        for (station, sflow) in flows {
            if let Some(s) = station.upgrade() {
                s.flows.lock().unwrap().remove(&sflow);
            }
        }
    }

    fn client_gone(&self, peer: &Arc<ClientPeer>) {
        let current = {
            let mut map = self.clients.lock().unwrap();
            let current = map.get(&peer.id).is_some_and(|p| Arc::ptr_eq(p, peer));
            if current {
                map.remove(&peer.id);
            }
            peer.gone.store(true, Ordering::Release);
            current
        };
        self.drop_client_flows(peer);
        if current {
            self.tell_station_gone(peer);
        }
    }

    /// Sa Station oublie ce client : demandes de flux en attente, `client_gone`.
    fn tell_station_gone(&self, peer: &Arc<ClientPeer>) {
        if let Some(station) = peer.station.as_deref().and_then(|s| self.station(s)) {
            station.pending.lock().unwrap().retain(|_, p| p.client.upgrade().is_some_and(|c| !Arc::ptr_eq(&c, peer)));
            let _ = station.ctl.send(Msg::ClientGone { client: peer.id.clone() });
        }
    }

    /// Renvoie un client déjà retiré de la liste (place cédée, inactif) : sa
    /// connexion se ferme, ses flux et sa Station l'oublient. Il peut revenir.
    fn let_go(&self, peer: &Arc<ClientPeer>, why: &str) {
        let _ = peer.ctl.send(Msg::error(None, ErrorCode::TooMany, Some(why.to_string())));
        peer.conn.close(why);
        self.drop_client_flows(peer);
        self.tell_station_gone(peer);
    }

    /// Toutes les quelques secondes : un client d'une Station sans flux ni
    /// connexion relayée depuis `client_idle_secs` est renvoyé, sa place
    /// libérée (un lien de Station connu de tous ne suffit pas à la bloquer).
    pub fn sweep_idle_clients(&self) {
        let idle_for = Duration::from_secs(self.cfg.limits.client_idle_secs);
        let now = Instant::now();
        let gone: Vec<Arc<ClientPeer>> = {
            let mut map = self.clients.lock().unwrap();
            // Avec ou sans Station (REL-19) : un client sans Station ne sert qu'aux questions de présence.
            let ids: Vec<String> = map
                .values()
                .filter(|c| match c.idle_since() {
                    // Occupé : son activité est notée.
                    None => {
                        c.touch();
                        false
                    }
                    Some(since) => now.saturating_duration_since(since) >= idle_for,
                })
                .map(|c| c.id.clone())
                .collect();
            ids.iter().filter_map(|i| map.remove(i)).inspect(|c| c.gone.store(true, Ordering::Release)).collect()
        };
        for peer in gone {
            self.metrics.limit_hit("client_idle");
            tracing::debug!(client = %peer.id, "client inactif renvoyé");
            self.let_go(&peer, "inactif");
        }
    }

    // --- Paquets -------------------------------------------------------------

    /// La connexion des paquets (`kn-media/1`) : un flux unidirectionnel
    /// `{"t":"media"}` d'abord, puis les datagrammes.
    pub async fn serve_media_quic(self: Arc<Self>, conn: quinn::Connection, spki: Option<Vec<u8>>) {
        let hello = match timeout(HELLO_TIMEOUT, conn.accept_uni()).await {
            Ok(Ok(mut uni)) => timeout(HELLO_TIMEOUT, read_msg(&mut uni)).await.ok().and_then(Result::ok).flatten(),
            _ => None,
        };
        let Some(Msg::Media { token }) = hello else {
            conn.close(0u32.into(), b"pas de media");
            return;
        };
        let (tx, rx) = (MediaSender::quic(conn.clone()), MediaReceiver::quic(conn.clone()));
        match (spki, token) {
            (Some(spki), _) => match self.station(&id::station_id(&spki)) {
                Some(peer) => self.station_media(peer, tx, rx).await,
                None => conn.close(0u32.into(), b"Station inconnue"),
            },
            (None, Some(token)) if id::is_token(&token) => match self.client(&id::client_id(&token)) {
                Some(peer) => self.client_media(peer, tx, rx).await,
                None => conn.close(0u32.into(), b"client inconnu"),
            },
            _ => conn.close(0u32.into(), b"media sans identite"),
        }
    }

    async fn station_media(&self, peer: Arc<StationPeer>, tx: MediaSender, mut rx: MediaReceiver) {
        let n = self.next_media.fetch_add(1, Ordering::Relaxed);
        // L'ancienne connexion des paquets est fermée : elle ne garde plus de mémoire (REL-14).
        let old = peer.media.write().unwrap().replace((n, tx));
        if let Some((_, old)) = old {
            old.close();
        }
        while let Some((flow, payload)) = rx.recv().await {
            if !self.is_current_station(&peer) {
                break;
            }
            self.route_from_station(&peer, flow, payload);
        }
        let mut m = peer.media.write().unwrap();
        if m.as_ref().is_some_and(|(id, _)| *id == n) {
            *m = None;
        }
    }

    async fn client_media(&self, peer: Arc<ClientPeer>, tx: MediaSender, mut rx: MediaReceiver) {
        let n = self.next_media.fetch_add(1, Ordering::Relaxed);
        // L'ancienne connexion des paquets est fermée : elle ne garde plus de mémoire (REL-14).
        let old = peer.media.write().unwrap().replace((n, tx));
        if let Some((_, old)) = old {
            old.close();
        }
        while let Some((flow, payload)) = rx.recv().await {
            if !self.is_current_client(&peer) {
                break;
            }
            self.route_from_client(&peer, flow, payload);
        }
        let mut m = peer.media.write().unwrap();
        if m.as_ref().is_some_and(|(id, _)| *id == n) {
            *m = None;
        }
    }

    fn capped(&self, len: usize) -> bool {
        self.cap.as_ref().is_some_and(|b| !b.take(len, Instant::now()))
    }

    fn deliver(&self, media: Option<MediaSender>, flow: u64, payload: &Bytes, dir: Dir) {
        let Some(m) = media else { return self.metrics.datagram(Dg::NoRoute) };
        if self.capped(payload.len()) {
            self.metrics.limit_hit("global_cap");
            return self.metrics.datagram(Dg::Capped);
        }
        let r = match m.send(flow, payload) {
            Sent::Datagram => Dg::Forwarded,
            Sent::Fallback => Dg::Fallback,
            Sent::Dropped(DropReason::TooLarge) => Dg::TooLarge,
            Sent::Dropped(DropReason::Full) => Dg::Full,
            Sent::Dropped(DropReason::Closed) => Dg::Closed,
            Sent::Dropped(DropReason::Unsupported) => Dg::Unsupported,
        };
        if matches!(r, Dg::Forwarded | Dg::Fallback) {
            self.metrics.add_bytes(Leg::Media, dir, payload.len() as u64);
        }
        self.metrics.datagram(r);
    }

    fn route_from_client(&self, peer: &ClientPeer, flow: u64, payload: Bytes) {
        let link = peer.flows.lock().unwrap().get(&flow).cloned();
        let target = link.and_then(|(s, sflow)| Some((s.upgrade()?, sflow)));
        let Some((station, sflow)) = target else { return self.metrics.datagram(Dg::NoRoute) };
        let media = station.media.read().unwrap().as_ref().map(|(_, m)| m.clone());
        self.deliver(media, sflow, &payload, Dir::ToStation);
    }

    fn route_from_station(&self, peer: &StationPeer, flow: u64, payload: Bytes) {
        let link = peer.flows.lock().unwrap().get(&flow).cloned();
        let target = link.and_then(|(c, cflow)| Some((c.upgrade()?, cflow)));
        let Some((client, cflow)) = target else { return self.metrics.datagram(Dg::NoRoute) };
        let media = client.media.read().unwrap().as_ref().map(|(_, m)| m.clone());
        self.deliver(media, cflow, &payload, Dir::ToClient);
    }

    // --- Navigateur ----------------------------------------------------------

    /// Un flux `admin_http` vers la Station, pour une connexion de navigateur.
    pub async fn open_web_stream(&self, station: &str, browser: &str, ip: IpAddr, host: &str) -> Option<RelayStream> {
        let station = self.station(station)?;
        let header = StreamHeader::new(StreamKind::AdminHttp, browser, ip, Some(host.into()));
        open_to_station(&station, header).await
    }

    /// La zone de bout en bout annoncée aux Stations (`station.<domaine>`), ou `None` (coupée, ou
    /// port public autre que le 443).
    pub fn tls_zone(&self) -> Option<String> {
        self.cfg.tls_zone(self.link_port.load(Ordering::Relaxed))
    }

    /// Un flux `browser_tls` vers la Station, pour un navigateur (ou l'autorité de certification)
    /// qui présente `<id>.<tls_zone>` : `None` si elle n'est pas là, ou ne sert pas ces flux.
    pub async fn open_tls_stream(&self, station: &str, browser: &str, ip: IpAddr, host: &str) -> Option<RelayStream> {
        let station = self.station(station).filter(|s| s.browser_tls)?;
        let header = StreamHeader::new(StreamKind::BrowserTls, browser, ip, Some(host.into()));
        open_to_station(&station, header).await
    }

    /// Le port où les navigateurs joignent le relais.
    pub fn browser_port(&self) -> u16 {
        self.link_port.load(Ordering::Relaxed)
    }

    /// L'origine où le navigateur ouvre la Station : `https://<id>.<tls_zone>` quand elle est
    /// connectée avec un certificat de bout en bout, sinon `https://<id>.<domaine>[:port]`.
    pub fn browser_origin(&self, station: &str) -> String {
        self.tls_origin(station).unwrap_or_else(|| crate::web::station_origin(station, &self.cfg.domain, self.link_port.load(Ordering::Relaxed)))
    }

    /// `https://<id>.<tls_zone>` si la Station est connectée et tient son certificat de bout en bout.
    fn tls_origin(&self, station: &str) -> Option<String> {
        let zone = self.tls_zone()?;
        let peer = self.station(station)?;
        (peer.browser_tls && peer.tls_ready.load(Ordering::Relaxed)).then(|| format!("https://{station}.{zone}"))
    }
}

impl StationLink for Hub {
    fn online(&self, station: &str) -> bool {
        self.station(station).is_some()
    }

    fn send(&self, station: &str, msg: Msg) -> bool {
        self.station(station).is_some_and(|s| s.ctl.send(msg))
    }

    fn admin(&self, station: &str) -> Option<(Vec<String>, bool)> {
        self.station(station).map(|s| s.admin.lock().unwrap().clone())
    }

    fn tls_origin(&self, station: &str) -> Option<String> {
        Hub::tls_origin(self, station)
    }

    fn screen(&self, station: &str) -> Option<ScreenStatus> {
        self.station(station)?.screen.lock().unwrap().clone()
    }

    fn attest(&self, station: &str) -> Option<crate::accounts::stations::Attest> {
        self.station(station).map(|s| crate::accounts::stations::Attest {
            station_key: s.station_key.clone(),
            admin_fp: s.admin_fp.clone(),
            sig: s.sig.clone(),
        })
    }
}

/// Un flux vers la Station, en-tête écrit ; `None` si la Station ne le
/// prend pas à temps (ses flux tous pris, connexion perdue) : la tâche qui
/// l'attend ne reste pas suspendue.
async fn open_to_station(station: &StationPeer, header: StreamHeader) -> Option<RelayStream> {
    timeout(HELLO_TIMEOUT, async {
        let mut s = station.conn.open().await.ok()?;
        write_msg(&mut s, &Msg::Stream(header)).await.ok()?;
        Some(s)
    })
    .await
    .ok()
    .flatten()
}

/// L'adresse qu'on voit à ce bout (`observed`, docs/connexion-directe.md) :
/// après `welcome`, puis quand elle change. En QUIC seulement, où c'est celle
/// du socket que la connexion directe réutilise. Jamais dans un journal.
fn tell_observed(conn: &Conn, ctl: Ctl) -> Option<tokio::task::JoinHandle<()>> {
    let Conn::Quic(conn) = conn.clone() else { return None };
    Some(tokio::spawn(async move {
        let mut said = None;
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        loop {
            tick.tick().await;
            let now = conn.remote_address();
            if said != Some(now) {
                if !ctl.send(Msg::Observed { ip: now.ip().to_canonical(), port: now.port() }) {
                    return;
                }
                said = Some(now);
            }
        }
    }))
}

/// Origine des `ping` du relais (`n` en microsecondes depuis elle).
static EPOCH: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);

fn micros() -> u64 {
    EPOCH.elapsed().as_micros() as u64
}

/// Repli TCP : QUIC mesure l'aller-retour lui-même, yamux non ; le relais
/// envoie un `ping` toutes les 5 s et note l'aller-retour au `pong`.
fn pinger(transport: Transport, ctl: Ctl) -> Option<tokio::task::JoinHandle<()>> {
    (transport == Transport::Tcp).then(|| {
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_secs(5));
            loop {
                tick.tick().await;
                if !ctl.send(Msg::Ping { n: micros() }) {
                    return;
                }
            }
        })
    })
}

fn pong(conn: &Conn, n: u64) {
    let now = micros();
    if n <= now {
        conn.set_rtt(Duration::from_micros(now - n));
    }
}

/// Le prochain message ; sur le repli TCP, `None` après 35 s de silence.
async fn read_with_watchdog<R: AsyncRead + Unpin>(read: &mut R, transport: Transport) -> Option<Msg> {
    let r = match transport {
        Transport::Quic => read_msg(read).await,
        Transport::Tcp => match timeout(TCP_SILENCE, read_msg(read)).await {
            Ok(r) => r,
            Err(_) => return None,
        },
    };
    r.ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn une_connexion_relayee_muette_est_coupee() {
        // REL-15 : une connexion Admin relayée qui se tait est coupée ; celle qui parle continue.
        use tokio::io::AsyncWriteExt;
        let (_app, mut ra) = tokio::io::duplex(1024);
        let (mut rb, _station) = tokio::io::duplex(1024);
        let cut = tokio::time::timeout(Duration::from_secs(5), copy_until_idle(&mut ra, &mut rb, Some(Duration::from_millis(100)))).await;
        assert!(cut.is_ok(), "coupée après 100 ms de silence");
        // Un octet toutes les 40 ms : pas coupée tant qu'ils arrivent.
        let (mut app, mut ra) = tokio::io::duplex(1024);
        let (mut rb, _station) = tokio::io::duplex(1024);
        let talker = tokio::spawn(async move {
            for _ in 0..8 {
                tokio::time::sleep(Duration::from_millis(40)).await;
                app.write_all(b"x").await.unwrap();
            }
            // Puis plus rien : la coupure suit.
            tokio::time::sleep(Duration::from_secs(10)).await;
        });
        let started = Instant::now();
        let (up, _) = copy_until_idle(&mut ra, &mut rb, Some(Duration::from_millis(100))).await;
        assert!(started.elapsed() >= Duration::from_millis(300), "pas coupée pendant qu'elle parle");
        assert!(started.elapsed() < Duration::from_secs(5));
        assert_eq!(up, 0, "coupée : les octets ne sont pas comptés");
        talker.abort();
    }

    fn seat(id: &str, ip: &str, idle_ago: Option<u64>, now: Instant) -> Seat {
        Seat { id: id.into(), ip: ip_key(ip.parse().unwrap()), idle_since: idle_ago.map(|s| now - Duration::from_secs(s)) }
    }

    fn ip(s: &str) -> IpAddr {
        ip_key(s.parse().unwrap())
    }

    #[test]
    fn deux_par_adresse_puis_le_plus_ancien_inactif() {
        let now = Instant::now();
        assert_eq!(admit(&[], ip("203.0.113.1"), 8, 2), Ok(vec![]));
        let busy = [seat("a", "203.0.113.1", None, now), seat("b", "203.0.113.1", None, now)];
        assert_eq!(admit(&busy, ip("203.0.113.1"), 8, 2), Err("clients_per_station_ip"));
        // Une autre adresse entre.
        assert_eq!(admit(&busy, ip("198.51.100.7"), 8, 2), Ok(vec![]));
        let one_idle = [seat("a", "203.0.113.1", None, now), seat("b", "203.0.113.1", Some(5), now)];
        assert_eq!(admit(&one_idle, ip("203.0.113.1"), 8, 2), Ok(vec!["b".to_string()]));
        let both_idle = [seat("a", "203.0.113.1", Some(3), now), seat("b", "203.0.113.1", Some(9), now)];
        assert_eq!(admit(&both_idle, ip("203.0.113.1"), 8, 2), Ok(vec!["b".to_string()]));
    }

    #[test]
    fn station_pleine() {
        let now = Instant::now();
        let full: Vec<Seat> = (0..8).map(|i| seat(&format!("c{i}"), &format!("203.0.113.{i}"), None, now)).collect();
        assert_eq!(admit(&full, ip("198.51.100.1"), 8, 2), Err("clients_per_station"));
        let mut some_idle = full.clone();
        some_idle[3].idle_since = Some(now - Duration::from_secs(2));
        some_idle[6].idle_since = Some(now - Duration::from_secs(20));
        assert_eq!(admit(&some_idle, ip("198.51.100.1"), 8, 2), Ok(vec!["c6".to_string()]));
        // Le même départ compte pour les deux limites.
        let mut same = some_idle.clone();
        same[6].ip = ip("198.51.100.1");
        same[5].ip = ip("198.51.100.1");
        assert_eq!(admit(&same, ip("198.51.100.1"), 8, 2), Ok(vec!["c6".to_string()]));
    }

    #[test]
    fn une_adresse_ipv6_compte_pour_son_slash_64() {
        assert_eq!(ip("2001:db8:1:2:aaaa::1"), ip("2001:db8:1:2:bbbb::9"));
        assert_ne!(ip("2001:db8:1:2::1"), ip("2001:db8:1:3::1"));
        assert_eq!(ip("::ffff:203.0.113.4"), ip("203.0.113.4"));
    }
}
