//! La connexion directe hors de chez soi (docs/connexion-directe.md) : le
//! tunnel change de chemin, Kyber n'en voit rien.
//!
//! - [`Net`] et [`Port`] : le socket UDP ouvert vers le relais sert aussi au
//!   chemin direct ; il ne laisse entrer que le relais, les adresses prouvées
//!   et les sondes signées ;
//! - [`probe`] : les sondes, qui ouvrent les box et prouvent une adresse ;
//! - [`link`] : le canal `kn-direct/1` une fois ouvert, et la bascule entre
//!   les deux chemins, la même aux deux bouts ;
//! - [`app`] et [`host`] : ce que fait chacun, l'app et la Station.
//!
//! Les adresses IP n'apparaissent dans aucun journal : « IPv4 » ou « IPv6 ».

use std::collections::HashSet;
use std::fmt;
use std::io::{self, IoSliceMut};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::pin::Pin;
use std::sync::{Arc, RwLock};
use std::task::{Context, Poll};
use std::time::Duration;

use quinn::udp::{RecvMeta, Transmit};
use quinn::{AsyncUdpSocket, Runtime, UdpPoller};
use serde::{Deserialize, Serialize};

// Chaque bout ne se sert que de sa moitié.
#[cfg_attr(not(all(feature = "client", feature = "station")), allow(dead_code))]
pub mod link;
pub mod nets;
#[cfg_attr(not(all(feature = "client", feature = "station")), allow(dead_code))]
pub mod probe;

#[cfg(feature = "client")]
pub mod app;
#[cfg(feature = "station")]
pub mod host;
#[cfg(feature = "test-net")]
pub mod sim;

pub const ALPN_DIRECT: &[u8] = b"kn-direct/1";
/// Version de l'échange (`POST /api/stream/direct`).
pub const VERSION: u32 = 1;
/// Adresses données par un bout, au plus.
pub const MAX_ADDRESSES: usize = 8;
/// Durée d'une recherche.
pub const SEARCH: Duration = Duration::from_secs(3);
/// Un secret qui n'a pas servi dans ce délai ne vaut plus.
pub const SECRET_LIFE: Duration = Duration::from_secs(15);
/// Taille d'un paquet de Kyber quand le direct est permis : elle tient sur
/// les deux chemins, IPv6 et petites MTU comprises.
pub const PACKET_CAP: usize = 1350;

/// « IPv4 » ou « IPv6 » : tout ce qu'un journal dit d'une adresse.
pub fn family(addr: &SocketAddr) -> &'static str {
    if addr.ip().to_canonical().is_ipv6() { "IPv6" } else { "IPv4" }
}

/// Une adresse où un appareil peut se trouver sur Internet, sous sa forme
/// simple. Jamais une adresse locale, privée, de diffusion, réservée ou de
/// passage : l'autre bout ne choisit pas où l'on écrit sur son propre réseau.
pub fn public(addr: SocketAddr) -> Option<SocketAddr> {
    let ip = addr.ip().to_canonical();
    let ok = match ip {
        IpAddr::V4(ip) => public_v4(ip),
        IpAddr::V6(ip) => public_v6(ip),
    };
    (ok && addr.port() >= 1024).then(|| SocketAddr::new(ip, addr.port()))
}

fn public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_documentation()
        || a == 0
        || a >= 240
        || (a == 100 && (64..128).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 192 && b == 88 && c == 99)
        || (a == 198 && (18..20).contains(&b)))
}

fn public_v6(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    // Adresses globales seulement (2000::/3), sans Teredo (2001::/32), 6to4
    // (2002::/16), ni les plages de documentation.
    (s[0] & 0xe000) == 0x2000 && !(s[0] == 0x2001 && (s[1] < 0x0200 || s[1] == 0x0db8)) && s[0] != 0x2002 && (s[0] & 0xfff0) != 0x3ff0
}

/// L'app demande le direct (`POST /api/stream/direct`).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ask {
    pub v: u32,
    pub addresses: Vec<SocketAddr>,
}

/// La Station répond : ses adresses, et le secret de cette recherche.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub v: u32,
    /// Huit octets en hexadécimal.
    pub id: String,
    /// Trente-deux octets en hexadécimal.
    pub secret: String,
    pub addresses: Vec<SocketAddr>,
    /// Secondes pendant lesquelles le secret vaut.
    pub expires: u64,
}

impl fmt::Debug for Ask {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Ask({} adresses)", self.addresses.len())
    }
}

impl fmt::Debug for Offer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Offer({}, {} adresses)", self.id, self.addresses.len())
    }
}

/// Pourquoi la session reste sur le relais.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectError {
    /// Pas d'adresse à donner : relais d'avant, joint en TCP, pas d'IPv6.
    NoAddress,
    /// La Station refuse, ou ne répond pas à temps.
    Refused,
    /// Aucun des chemins essayés ne passe.
    NoPath,
    /// Un chemin passe, mais pas mieux que le relais.
    NotBetter,
    /// La connexion au relais, ou le tunnel, s'est arrêtée entre-temps.
    Closed,
}

impl DirectError {
    pub fn as_str(self) -> &'static str {
        match self {
            DirectError::NoAddress => "no_address",
            DirectError::Refused => "refused",
            DirectError::NoPath => "no_path",
            DirectError::NotBetter => "not_better",
            DirectError::Closed => "closed",
        }
    }
}

impl fmt::Display for DirectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::error::Error for DirectError {}

/// D'où viennent les sockets : le système, ou un réseau simulé (essais).
pub trait Net: Send + Sync + fmt::Debug {
    /// Un socket UDP neuf, dans cette famille d'adresses.
    fn bind(&self, v6: bool) -> io::Result<Arc<dyn AsyncUdpSocket>>;
    /// L'adresse IPv6 temporaire que l'appareil présente à Internet, s'il en a
    /// une ; jamais celle d'un VPN.
    fn own_v6(&self) -> Option<Ipv6Addr>;
    /// Toutes les adresses de cet appareil.
    fn mine(&self) -> Vec<IpAddr>;
    /// Entre deux recherches de la Station.
    fn search_every(&self) -> Duration {
        Duration::from_secs(30)
    }
    /// Le repli TCP vers le relais existe (pas dans un réseau simulé).
    fn tcp(&self) -> bool {
        true
    }
}

/// Les sockets du système.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemNet;

impl SystemNet {
    pub fn shared() -> Arc<dyn Net> {
        Arc::new(SystemNet)
    }
}

impl Net for SystemNet {
    fn bind(&self, v6: bool) -> io::Result<Arc<dyn AsyncUdpSocket>> {
        let local: SocketAddr = if v6 { (Ipv6Addr::UNSPECIFIED, 0).into() } else { (Ipv4Addr::UNSPECIFIED, 0).into() };
        quinn::TokioRuntime.wrap_udp_socket(crate::quic::roomy(std::net::UdpSocket::bind(local)?))
    }

    fn own_v6(&self) -> Option<Ipv6Addr> {
        // « Connecter » un socket UDP n'envoie rien : le système dit seulement
        // quelle adresse il prendrait vers Internet.
        let s = std::net::UdpSocket::bind((Ipv6Addr::UNSPECIFIED, 0)).ok()?;
        s.connect((Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1), 9)).ok()?;
        match s.local_addr().ok()?.ip() {
            IpAddr::V6(ip) => nets::own_v6(ip, &nets::interfaces()),
            IpAddr::V4(_) => None,
        }
    }

    fn mine(&self) -> Vec<IpAddr> {
        nets::interfaces().into_iter().map(|i| i.ip).collect()
    }
}

/// Les numéros déjà vus : chacun ne sert qu'une fois, un peu en désordre.
#[derive(Debug, Default)]
pub struct Window {
    last: u64,
    seen: u64,
}

impl Window {
    pub fn take(&mut self, n: u64) -> bool {
        if n > self.last {
            let by = n - self.last;
            self.seen = if by >= 64 { 0 } else { self.seen << by } | 1;
            self.last = n;
            return true;
        }
        let back = self.last - n;
        if n == 0 || back >= 64 || self.seen & (1 << back) != 0 {
            return false;
        }
        self.seen |= 1 << back;
        true
    }
}

type OnProbe = dyn Fn(SocketAddr, &[u8]) + Send + Sync;

/// Le socket partagé entre le relais et le direct. Tout paquet d'une adresse
/// inconnue est jeté sans réponse, avant QUIC ; une sonde va à la recherche
/// en cours, ou nulle part.
pub(crate) struct MuxSocket {
    inner: Arc<dyn AsyncUdpSocket>,
    allowed: RwLock<HashSet<SocketAddr>>,
    on_probe: RwLock<Option<Arc<OnProbe>>>,
}

impl fmt::Debug for MuxSocket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MuxSocket")
    }
}

fn plain(addr: SocketAddr) -> SocketAddr {
    SocketAddr::new(addr.ip().to_canonical(), addr.port())
}

impl MuxSocket {
    fn send_probe(&self, to: SocketAddr, bytes: &[u8]) {
        // Perdue si le socket est plein : une autre part 50 ms après.
        let _ = self.inner.try_send(&Transmit { destination: to, ecn: None, contents: bytes, segment_size: None, src_ip: None });
    }

    /// Garde, dans un tampon reçu, ce qui va à QUIC ; rend la longueur gardée.
    fn sift(&self, buf: &mut [u8], meta: &RecvMeta) -> usize {
        let from = plain(meta.addr);
        let known = self.allowed.read().unwrap().contains(&from);
        let (mut read, mut kept) = (0, 0);
        while read < meta.len {
            let n = meta.stride.max(1).min(meta.len - read);
            if probe::looks_like(&buf[read..read + n]) {
                let sink = self.on_probe.read().unwrap().clone();
                if let Some(sink) = sink {
                    sink(from, &buf[read..read + n]);
                }
            } else if known {
                if kept != read {
                    buf.copy_within(read..read + n, kept);
                }
                kept += n;
            }
            read += n;
        }
        kept
    }
}

impl AsyncUdpSocket for MuxSocket {
    fn create_io_poller(self: Arc<Self>) -> Pin<Box<dyn UdpPoller>> {
        self.inner.clone().create_io_poller()
    }

    fn try_send(&self, transmit: &Transmit) -> io::Result<()> {
        self.inner.try_send(transmit)
    }

    fn poll_recv(&self, cx: &mut Context, bufs: &mut [IoSliceMut<'_>], meta: &mut [RecvMeta]) -> Poll<io::Result<usize>> {
        let n = match self.inner.poll_recv(cx, bufs, meta) {
            Poll::Ready(Ok(n)) => n,
            other => return other,
        };
        for (buf, m) in bufs.iter_mut().zip(meta.iter_mut()).take(n) {
            m.len = self.sift(buf, m);
        }
        Poll::Ready(Ok(n))
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.inner.local_addr()
    }

    fn max_transmit_segments(&self) -> usize {
        self.inner.max_transmit_segments()
    }

    fn max_receive_segments(&self) -> usize {
        self.inner.max_receive_segments()
    }

    fn may_fragment(&self) -> bool {
        self.inner.may_fragment()
    }
}

/// Un point QUIC et son socket partagé.
#[derive(Debug, Clone)]
pub(crate) struct Port {
    pub endpoint: quinn::Endpoint,
    socket: Arc<MuxSocket>,
    pub v6: bool,
}

impl Port {
    pub fn open(net: &dyn Net, v6: bool) -> io::Result<Port> {
        let socket = Arc::new(MuxSocket { inner: net.bind(v6)?, allowed: RwLock::default(), on_probe: RwLock::new(None) });
        let mut cfg = quinn::EndpointConfig::default();
        // Le premier octet d'un paquet QUIC se distingue toujours de celui d'une sonde (RFC 9443).
        cfg.grease_quic_bit(false);
        let endpoint = quinn::Endpoint::new_with_abstract_socket(cfg, None, socket.clone(), Arc::new(quinn::TokioRuntime))?;
        Ok(Port { endpoint, socket, v6 })
    }

    pub fn allow(&self, addr: SocketAddr) {
        self.socket.allowed.write().unwrap().insert(plain(addr));
    }

    pub fn forbid(&self, addr: SocketAddr) {
        self.socket.allowed.write().unwrap().remove(&plain(addr));
    }

    pub fn on_probe(&self, sink: Arc<OnProbe>) {
        *self.socket.on_probe.write().unwrap() = Some(sink);
    }

    pub fn send_probe(&self, to: SocketAddr, bytes: &[u8]) {
        self.socket.send_probe(to, bytes);
    }

    pub fn local_port(&self) -> Option<u16> {
        self.socket.local_addr().ok().map(|a| a.port())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adresses_publiques_seulement() {
        let ok = |s: &str| public(s.parse().unwrap());
        for s in ["82.64.1.2:40000", "[2a01:e0a:1::2]:40000", "[2001:41d0:1::1]:1024"] {
            assert_eq!(ok(s), Some(s.parse().unwrap()), "{s}");
        }
        assert_eq!(ok("[::ffff:82.64.1.2]:40000"), Some("82.64.1.2:40000".parse().unwrap()), "IPv4 déguisée : sa vraie forme");
        for s in [
            "10.0.0.1:40000", "192.168.1.1:40000", "172.16.0.1:40000", "127.0.0.1:40000", "169.254.1.1:40000", "100.64.0.1:40000",
            "0.0.0.0:40000", "255.255.255.255:40000", "224.0.0.1:40000", "203.0.113.5:40000", "198.18.0.1:40000", "192.0.0.8:40000",
            "240.0.0.1:40000", "82.64.1.2:53", "82.64.1.2:0", "[::ffff:192.168.1.1]:40000", "[::1]:40000", "[fe80::1]:40000", "[fd00::1]:40000",
            "[ff02::1]:40000", "[2001:db8::1]:40000", "[2001::1]:40000", "[2002:c0a8:101::1]:40000", "[64:ff9b::a00:1]:40000", "[3fff::1]:40000",
        ] {
            assert_eq!(ok(s), None, "{s}");
        }
    }

    #[test]
    fn rien_de_lisible_dans_un_journal() {
        let a = Ask { v: 1, addresses: vec!["82.64.1.2:40000".parse().unwrap()] };
        let o = Offer { v: 1, id: "aa".into(), secret: "bb".into(), addresses: a.addresses.clone(), expires: 15 };
        let said = format!("{a:?} {o:?}");
        assert!(!said.contains("82.64") && !said.contains("bb"), "{said}");
    }
}
