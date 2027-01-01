//! Un Internet en mémoire, pour les essais de la connexion directe : des
//! box (même port ou un port par destination, filtre large ou serré), des
//! box derrière des box, des retards, des pertes, des coupures. Aucun paquet
//! ne sort de l'ordinateur.

use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};
use std::fmt;
use std::io::{self, IoSliceMut};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use quinn::udp::{RecvMeta, Transmit};
use quinn::{AsyncUdpSocket, UdpPoller};

use super::Net;

/// Comment une box donne un port dehors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mapping {
    /// Le même port quelle que soit la destination (box ordinaire).
    Same,
    /// Un port par destination (souvent, un opérateur de téléphone).
    PerDestination,
}

/// Qui peut répondre par un port ouvert.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    Anyone,
    /// Une adresse déjà jointe, de n'importe quel port.
    Address,
    /// Une adresse et un port déjà joints.
    AddressAndPort,
}

/// Une box (IPv4), ou un pare-feu à états (IPv6 : l'adresse ne change pas).
struct Gate {
    outside: IpAddr,
    mapping: Mapping,
    filter: Filter,
    /// (dedans, destination si [`Mapping::PerDestination`]) → port dehors.
    out: HashMap<(SocketAddr, Option<SocketAddr>), u16>,
    back: HashMap<u16, SocketAddr>,
    spoken: HashSet<(u16, SocketAddr)>,
    next: u16,
}

impl Gate {
    fn leave(&mut self, from: SocketAddr, to: SocketAddr) -> SocketAddr {
        let key = (from, (self.mapping == Mapping::PerDestination).then_some(to));
        let port = *self.out.entry(key).or_insert_with(|| {
            self.next += 7;
            self.next
        });
        self.back.insert(port, from);
        self.spoken.insert((port, to));
        SocketAddr::new(self.outside, port)
    }

    fn enter(&self, from: SocketAddr, port: u16) -> Option<SocketAddr> {
        let ok = match self.filter {
            Filter::Anyone => true,
            Filter::Address => self.spoken.iter().any(|(p, a)| *p == port && a.ip() == from.ip()),
            Filter::AddressAndPort => self.spoken.contains(&(port, from)),
        };
        ok.then(|| self.back.get(&port).copied()).flatten()
    }
}

/// Ce que vaut le trajet entre deux adresses publiques.
#[derive(Debug, Clone, Copy, Default)]
pub struct Path {
    pub delay: Duration,
    pub jitter: Duration,
    /// De 0 à 1.
    pub loss: f64,
    /// Débit (kbit/s) et 50 ms de file, au-delà perdu ; 0 : sans limite.
    pub kbps: u64,
    /// Plus grand paquet UDP ; 0 : sans limite.
    pub mtu: usize,
}

/// La file d'un chemin bridé.
const BUFFER: Duration = Duration::from_millis(50);

struct Due(Instant, u64, SocketAddr, SocketAddr, Vec<u8>);

impl PartialEq for Due {
    fn eq(&self, o: &Self) -> bool {
        (self.0, self.1) == (o.0, o.1)
    }
}
impl Eq for Due {}
impl PartialOrd for Due {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Due {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        // Le plus tôt en tête du tas.
        (o.0, o.1).cmp(&(self.0, self.1))
    }
}

#[derive(Default)]
struct World {
    hosts: HashMap<SocketAddr, Weak<SimSocket>>,
    /// Les box de chaque appareil (son adresse → de la plus proche à la plus lointaine).
    routes: HashMap<IpAddr, Vec<usize>>,
    gates: Vec<Gate>,
    paths: HashMap<(IpAddr, IpAddr), Path>,
    default: Path,
    /// Paires d'adresses publiques coupées, dans les deux sens.
    cut: HashSet<(IpAddr, IpAddr)>,
    /// D'où, vers où : muet ce temps, à partir du premier paquet qui passe.
    blinks: HashMap<(IpAddr, IpAddr), (Duration, Option<Instant>)>,
    /// Appareils d'où rien ne sort en UDP.
    muted: HashSet<IpAddr>,
    due: BinaryHeap<Due>,
    /// Dernière arrivée par trajet : sans gigue, l'ordre est gardé.
    last: HashMap<(SocketAddr, SocketAddr), Instant>,
    /// Quand un chemin bridé aura fini ce qu'il a déjà pris.
    busy: HashMap<(IpAddr, IpAddr), Instant>,
    /// Paquets vus entre deux adresses publiques.
    between: HashMap<(IpAddr, IpAddr), u64>,
    next: u64,
    port: u16,
    seen: Vec<(SocketAddr, SocketAddr)>,
}

/// L'Internet simulé.
#[derive(Clone)]
pub struct Internet {
    world: Arc<Mutex<World>>,
    wake: Arc<tokio::sync::Notify>,
    sent: Arc<AtomicU64>,
}

impl fmt::Debug for Internet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Internet")
    }
}

impl Internet {
    /// Avec ce trajet entre deux adresses quelconques. Dans un runtime tokio.
    pub fn new(default: Path) -> Internet {
        let net = Internet {
            world: Arc::new(Mutex::new(World { default, port: 40_000, ..World::default() })),
            wake: Arc::default(),
            sent: Arc::default(),
        };
        tokio::spawn(carry(Arc::downgrade(&net.world), net.wake.clone()));
        net
    }

    /// Une box dehors à `outside`.
    pub fn gate(&self, outside: IpAddr, mapping: Mapping, filter: Filter) -> usize {
        let mut w = self.world.lock().unwrap();
        w.gates.push(Gate { outside, mapping, filter, out: HashMap::new(), back: HashMap::new(), spoken: HashSet::new(), next: 20_000 });
        w.gates.len() - 1
    }

    /// Un appareil : son adresse IPv4 et ses box (de la plus proche à la plus
    /// lointaine), son adresse IPv6 et son pare-feu.
    pub fn host(&self, v4: Ipv4Addr, gates: &[usize], v6: Option<(Ipv6Addr, usize)>) -> SimHost {
        let mut w = self.world.lock().unwrap();
        w.routes.insert(v4.into(), gates.to_vec());
        if let Some((ip, gate)) = v6 {
            w.routes.insert(ip.into(), vec![gate]);
        }
        drop(w);
        SimHost { net: self.clone(), v4, v6: v6.map(|v| v.0) }
    }

    /// Le trajet entre deux adresses publiques.
    pub fn path(&self, a: IpAddr, b: IpAddr, p: Path) {
        let mut w = self.world.lock().unwrap();
        w.paths.insert((a, b), p);
        w.paths.insert((b, a), p);
    }

    /// Coupe, ou rétablit, deux adresses publiques l'une pour l'autre.
    pub fn cut(&self, a: IpAddr, b: IpAddr, cut: bool) {
        let mut w = self.world.lock().unwrap();
        for pair in [(a, b), (b, a)] {
            if cut {
                w.cut.insert(pair);
            } else {
                w.cut.remove(&pair);
            }
        }
    }

    /// Le prochain paquet de `a` vers `b` se perd, et ceux qui le suivent de près.
    pub fn blink(&self, a: IpAddr, b: IpAddr, span: Duration) {
        self.world.lock().unwrap().blinks.insert((a, b), (span, None));
    }

    /// Les paires (d'où, vers où) vues sur Internet, une fois chacune.
    pub fn seen(&self) -> Vec<(SocketAddr, SocketAddr)> {
        self.world.lock().unwrap().seen.clone()
    }

    /// Paquets partis d'une adresse publique vers une autre.
    pub fn sent_to(&self, from: IpAddr, to: IpAddr) -> u64 {
        self.world.lock().unwrap().between.get(&(from, to)).copied().unwrap_or(0)
    }

    /// Paquets partis en tout.
    pub fn sent(&self) -> u64 {
        self.sent.load(Ordering::Relaxed)
    }

    /// Un paquet forgé, posé tel quel sur Internet.
    pub fn inject(&self, from: SocketAddr, to: SocketAddr, bytes: &[u8]) {
        travel(&mut self.world.lock().unwrap(), from, to, bytes);
        self.wake.notify_one();
    }

    fn send(&self, from: SocketAddr, to: SocketAddr, bytes: &[u8]) {
        self.sent.fetch_add(1, Ordering::Relaxed);
        let mut w = self.world.lock().unwrap();
        if w.muted.contains(&from.ip()) {
            return;
        }
        let mut from = from;
        for g in w.routes.get(&from.ip()).cloned().unwrap_or_default() {
            let gate = &mut w.gates[g];
            from = if from.is_ipv6() {
                gate.leave(from, to);
                gate.back.insert(from.port(), from);
                gate.spoken.insert((from.port(), to));
                from
            } else {
                gate.leave(from, to)
            };
        }
        travel(&mut w, from, to, bytes);
        drop(w);
        self.wake.notify_one();
    }
}

fn travel(w: &mut World, from: SocketAddr, to: SocketAddr, bytes: &[u8]) {
    let pair = (from.ip(), to.ip());
    if !w.seen.contains(&(from, to)) {
        w.seen.push((from, to));
    }
    *w.between.entry(pair).or_default() += 1;
    let p = w.paths.get(&pair).copied().unwrap_or(w.default);
    if let Some((span, since)) = w.blinks.get_mut(&pair)
        && since.get_or_insert_with(Instant::now).elapsed() < *span
    {
        return;
    }
    if w.cut.contains(&pair) || random() < p.loss || (p.mtu != 0 && bytes.len() > p.mtu) {
        return;
    }
    let mut at = Instant::now() + p.delay;
    if p.kbps != 0 {
        let now = Instant::now();
        let free = w.busy.entry(pair).or_insert(now);
        *free = (*free).max(now);
        if *free - now > BUFFER {
            return;
        }
        *free += Duration::from_micros(bytes.len() as u64 * 8_000 / p.kbps);
        at = *free + p.delay;
    }
    if p.jitter.is_zero() {
        let last = w.last.entry((from, to)).or_insert(at);
        at = at.max(*last);
        *last = at;
    } else {
        at += p.jitter.mul_f64(random());
    }
    w.next += 1;
    let n = w.next;
    w.due.push(Due(at, n, from, to, bytes.to_vec()));
}

fn random() -> f64 {
    f64::from(u32::from_be_bytes(crate::id::random_bytes())) / (f64::from(u32::MAX) + 1.0)
}

/// Porte les paquets à l'heure, jusqu'à l'appareil, à travers ses box.
async fn carry(world: Weak<Mutex<World>>, wake: Arc<tokio::sync::Notify>) {
    loop {
        let next = {
            let Some(world) = world.upgrade() else { return };
            let mut w = world.lock().unwrap();
            while w.due.peek().is_some_and(|d| d.0 <= Instant::now()) {
                let Due(_, _, from, to, bytes) = w.due.pop().expect("un paquet");
                if let Some(s) = arrive(&w, from, to) {
                    s.push(from, bytes);
                }
            }
            w.due.peek().map(|d| d.0)
        };
        let until = next.unwrap_or_else(|| Instant::now() + Duration::from_millis(200));
        tokio::select! {
            _ = tokio::time::sleep_until(until.into()) => {}
            _ = wake.notified() => {}
        }
    }
}

fn arrive(w: &World, from: SocketAddr, mut to: SocketAddr) -> Option<Arc<SimSocket>> {
    // De la box la plus lointaine à l'appareil.
    for _ in 0..4 {
        let gate = if to.is_ipv6() {
            w.routes.get(&to.ip()).and_then(|g| g.first()).map(|g| &w.gates[*g])
        } else {
            w.gates.iter().find(|g| g.outside == to.ip())
        };
        let Some(gate) = gate else { break };
        to = gate.enter(from, to.port())?;
        if to.is_ipv6() {
            break;
        }
    }
    w.hosts.get(&to)?.upgrade()
}

/// Un appareil de cet Internet.
#[derive(Clone)]
pub struct SimHost {
    net: Internet,
    v4: Ipv4Addr,
    v6: Option<Ipv6Addr>,
}

impl fmt::Debug for SimHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SimHost")
    }
}

impl SimHost {
    /// L'UDP ne sort plus (entreprise, hôtel), ou de nouveau.
    pub fn mute(&self, muted: bool) {
        let mut w = self.net.world.lock().unwrap();
        for ip in [Some(IpAddr::from(self.v4)), self.v6.map(IpAddr::from)].into_iter().flatten() {
            if muted {
                w.muted.insert(ip);
            } else {
                w.muted.remove(&ip);
            }
        }
    }

    /// Change de réseau : les mêmes sockets, derrière d'autres box.
    pub fn move_behind(&self, gates: &[usize]) {
        let mut w = self.net.world.lock().unwrap();
        // L'ancien réseau ne mène plus à lui.
        for g in w.routes.insert(self.v4.into(), gates.to_vec()).unwrap_or_default() {
            w.gates[g].back.clear();
        }
    }

    /// Un socket à ce port précis (le relais).
    pub fn bind_at(&self, port: u16) -> Arc<dyn AsyncUdpSocket> {
        self.socket(SocketAddr::new(self.v4.into(), port))
    }

    fn socket(&self, addr: SocketAddr) -> Arc<dyn AsyncUdpSocket> {
        let s = Arc::new(SimSocket { net: self.net.clone(), addr, inbox: Mutex::default() });
        self.net.world.lock().unwrap().hosts.insert(addr, Arc::downgrade(&s));
        s
    }
}

impl Net for SimHost {
    fn bind(&self, v6: bool) -> io::Result<Arc<dyn AsyncUdpSocket>> {
        let ip: IpAddr = if v6 { self.v6.ok_or(io::ErrorKind::AddrNotAvailable)?.into() } else { self.v4.into() };
        let port = {
            let mut w = self.net.world.lock().unwrap();
            w.port += 1;
            w.port
        };
        Ok(self.socket(SocketAddr::new(ip, port)))
    }

    fn own_v6(&self) -> Option<Ipv6Addr> {
        self.v6
    }

    fn mine(&self) -> Vec<IpAddr> {
        [Some(IpAddr::from(self.v4)), self.v6.map(IpAddr::from)].into_iter().flatten().collect()
    }

    fn search_every(&self) -> Duration {
        Duration::from_millis(200)
    }

    fn tcp(&self) -> bool {
        false
    }
}

#[derive(Default)]
struct Inbox {
    packets: VecDeque<(SocketAddr, Vec<u8>)>,
    waker: Option<Waker>,
}

struct SimSocket {
    net: Internet,
    addr: SocketAddr,
    inbox: Mutex<Inbox>,
}

impl fmt::Debug for SimSocket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SimSocket")
    }
}

impl SimSocket {
    fn push(&self, from: SocketAddr, bytes: Vec<u8>) {
        let mut i = self.inbox.lock().unwrap();
        if i.packets.len() < 16_384 {
            i.packets.push_back((from, bytes));
        }
        if let Some(w) = i.waker.take() {
            w.wake();
        }
    }
}

#[derive(Debug)]
struct Always;

impl UdpPoller for Always {
    fn poll_writable(self: Pin<&mut Self>, _cx: &mut Context) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

impl AsyncUdpSocket for SimSocket {
    fn create_io_poller(self: Arc<Self>) -> Pin<Box<dyn UdpPoller>> {
        Box::pin(Always)
    }

    fn try_send(&self, t: &Transmit) -> io::Result<()> {
        // 1472 octets, comme sur Ethernet.
        if t.contents.len() <= 1472 {
            self.net.send(self.addr, t.destination, t.contents);
        }
        Ok(())
    }

    fn poll_recv(&self, cx: &mut Context, bufs: &mut [IoSliceMut<'_>], meta: &mut [RecvMeta]) -> Poll<io::Result<usize>> {
        let mut i = self.inbox.lock().unwrap();
        let mut n = 0;
        while n < bufs.len().min(meta.len()) {
            let Some((from, p)) = i.packets.pop_front() else { break };
            bufs[n][..p.len()].copy_from_slice(&p);
            meta[n] = RecvMeta { addr: from, len: p.len(), stride: p.len(), ecn: None, dst_ip: None };
            n += 1;
        }
        if n == 0 {
            i.waker = Some(cx.waker().clone());
            return Poll::Pending;
        }
        Poll::Ready(Ok(n))
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        Ok(self.addr)
    }

    fn may_fragment(&self) -> bool {
        false
    }
}
