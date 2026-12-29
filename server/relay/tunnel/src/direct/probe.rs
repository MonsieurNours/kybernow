//! Les sondes : de petits paquets signés que les deux bouts s'envoient en
//! même temps. Chacun ouvre ainsi sa box à l'autre, et une réponse prouve
//! qu'une adresse passe dans les deux sens.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use ring::hmac;
use tokio::sync::Notify;

use super::nets::Guard;
use super::{MAX_ADDRESSES, Port, Window};
use crate::id::random_bytes;

/// Premier octet sous 0x40 : jamais un paquet QUIC (RFC 9443).
const MAGIC: &[u8; 4] = b"\x0bKN1";
const SIGNED: usize = 4 + 8 + 1 + 8 + 8;
const LEN: usize = SIGNED + 32;
const PONG: u8 = 1;
const FROM_STATION: u8 = 2;
/// Une adresse muette est abandonnée après autant de sondes, de plus en plus espacées.
const TRIES: u32 = 5;
const FIRST_GAP: Duration = Duration::from_millis(100);
/// Une adresse prouvée : à ce rythme jusqu'à la fin de la recherche.
const KEEP_EVERY: Duration = Duration::from_millis(100);

pub type Id = [u8; 8];

pub(super) fn looks_like(packet: &[u8]) -> bool {
    packet.starts_with(MAGIC)
}

/// `[version][recherche][sens][numéro][défi][signature]` ; une réponse a la
/// taille de la demande.
fn encode(key: &hmac::Key, id: &Id, kind: u8, n: u64, tx: &Id) -> [u8; LEN] {
    let mut p = [0u8; LEN];
    p[..4].copy_from_slice(MAGIC);
    p[4..12].copy_from_slice(id);
    p[12] = kind;
    p[13..21].copy_from_slice(&n.to_be_bytes());
    p[21..SIGNED].copy_from_slice(tx);
    let tag = hmac::sign(key, &p[..SIGNED]);
    p[SIGNED..].copy_from_slice(tag.as_ref());
    p
}

fn search_id(packet: &[u8]) -> Option<Id> {
    (packet.len() == LEN).then(|| packet[4..12].try_into().expect("huit octets"))
}

struct Target {
    port: usize,
    addr: SocketAddr,
    tries: u32,
    next: Instant,
    /// Une sonde signée en est venue : elle vaut quelques essais de plus.
    heard: bool,
}

#[derive(Default)]
struct State {
    targets: Vec<Target>,
    /// Nos sondes sans réponse encore.
    sent: HashMap<Id, (usize, SocketAddr, Instant)>,
    numbered: u64,
    /// Les sondes de l'autre déjà vues : jamais deux réponses.
    seen: Window,
    /// Adresses qui ont répondu, et en combien de temps.
    proven: HashMap<SocketAddr, (usize, Duration)>,
}

/// Une recherche : un secret, les adresses de l'autre, ce qui a répondu.
pub(crate) struct Search {
    pub id: Id,
    pub secret: [u8; 32],
    key: hmac::Key,
    station: bool,
    ports: Vec<Port>,
    guard: Guard,
    pub started: Instant,
    state: Mutex<State>,
    pub proved: Notify,
}

impl Search {
    pub fn new(station: bool, id: Id, secret: [u8; 32], ports: Vec<Port>, guard: Guard, addresses: &[SocketAddr]) -> Arc<Search> {
        let s = Search {
            id,
            key: hmac::Key::new(hmac::HMAC_SHA256, &secret),
            secret,
            station,
            ports,
            guard,
            started: Instant::now(),
            state: Mutex::default(),
            proved: Notify::new(),
        };
        for a in addresses.iter().take(MAX_ADDRESSES) {
            s.add_target(None, *a, false);
        }
        Arc::new(s)
    }

    #[cfg(feature = "station")]
    pub fn fresh(ports: Vec<Port>, guard: Guard, addresses: &[SocketAddr]) -> Arc<Search> {
        Self::new(true, random_bytes(), random_bytes(), ports, guard, addresses)
    }

    pub fn has_targets(&self) -> bool {
        !self.state.lock().unwrap().targets.is_empty()
    }

    /// Une adresse à essayer, donnée ou apprise : le même filtre, et huit en tout.
    fn add_target(&self, port: Option<usize>, addr: SocketAddr, heard: bool) {
        let Some(addr) = self.guard.pass(addr) else { return };
        let port = port.or_else(|| self.ports.iter().position(|p| p.v6 == addr.is_ipv6()));
        let Some(port) = port else { return };
        let mut st = self.state.lock().unwrap();
        if let Some(t) = st.targets.iter_mut().find(|t| t.addr == addr) {
            if heard && !std::mem::replace(&mut t.heard, true) {
                (t.tries, t.next) = (0, Instant::now());
            }
        } else if st.targets.len() < MAX_ADDRESSES {
            st.targets.push(Target { port, addr, tries: 0, next: Instant::now(), heard });
        }
    }

    fn side(&self) -> u8 {
        if self.station { FROM_STATION } else { 0 }
    }

    fn ping(&self, port: usize, to: SocketAddr) {
        let tx: Id = random_bytes();
        let n = {
            let mut st = self.state.lock().unwrap();
            st.sent.insert(tx, (port, to, Instant::now()));
            st.numbered += 1;
            st.numbered
        };
        self.ports[port].send_probe(to, &encode(&self.key, &self.id, self.side(), n, &tx));
    }

    /// Les sondes dont l'heure est venue.
    fn round(&self) {
        let now = Instant::now();
        let due: Vec<(usize, SocketAddr)> = {
            let mut st = self.state.lock().unwrap();
            let State { targets, proven, .. } = &mut *st;
            targets
                .iter_mut()
                .filter_map(|t| {
                    let known = proven.contains_key(&t.addr);
                    if t.next > now || (t.tries >= TRIES && !known) {
                        return None;
                    }
                    t.next = now + if known { KEEP_EVERY } else { FIRST_GAP * (1 << t.tries) };
                    t.tries = (t.tries + 1).min(TRIES);
                    Some((t.port, t.addr))
                })
                .collect()
        };
        for (port, addr) in due {
            self.ping(port, addr);
        }
    }

    /// Sonde jusqu'à `until`, ou jusqu'à ce qu'on lâche la tâche.
    pub async fn run(self: Arc<Self>, until: Duration) {
        let mut tick = tokio::time::interval(Duration::from_millis(20));
        while self.started.elapsed() < until {
            tick.tick().await;
            self.round();
        }
    }

    fn receive(&self, port: usize, from: SocketAddr, packet: &[u8]) {
        if packet.len() != LEN || hmac::verify(&self.key, &packet[..SIGNED], &packet[SIGNED..]).is_err() {
            return;
        }
        let kind = packet[12];
        // La nôtre, renvoyée : rien à en tirer.
        if kind & FROM_STATION == self.side() {
            return;
        }
        let Some(from) = self.guard.pass(from) else { return };
        let n = u64::from_be_bytes(packet[13..21].try_into().expect("huit octets"));
        let tx: Id = packet[21..SIGNED].try_into().expect("huit octets");
        if kind & PONG != 0 {
            let mut st = self.state.lock().unwrap();
            // Seulement en réponse à une sonde partie vers cette adresse.
            let Some((_, to, at)) = st.sent.get(&tx).copied() else { return };
            if to != from {
                return;
            }
            st.sent.remove(&tx);
            let rtt = at.elapsed();
            let new = !st.proven.contains_key(&from);
            let best = st.proven.entry(from).or_insert((port, rtt));
            best.1 = best.1.min(rtt);
            drop(st);
            if new {
                self.ports[port].allow(from);
                self.proved.notify_waiters();
            }
            return;
        }
        // Le même numéro ne reçoit jamais deux réponses, d'où qu'il vienne.
        if !self.state.lock().unwrap().seen.take(n) {
            return;
        }
        self.ports[port].send_probe(from, &encode(&self.key, &self.id, self.side() | PONG, n, &tx));
        // Adresse inattendue mais bien signée : à essayer aussi. Elle ne prouve
        // rien tant qu'elle n'a pas répondu à notre propre défi.
        self.add_target(Some(port), from, true);
        self.round();
    }

    /// La meilleure adresse prouvée : la plus rapide, IPv6 à égalité.
    pub fn best(&self) -> Option<(Port, SocketAddr)> {
        let st = self.state.lock().unwrap();
        let (addr, (port, _)) = st.proven.iter().min_by_key(|(a, (_, rtt))| (rtt.as_millis(), a.is_ipv4()))?;
        Some((self.ports[*port].clone(), *addr))
    }

    pub fn has_proven(&self, addr: SocketAddr) -> bool {
        self.state.lock().unwrap().proven.contains_key(&addr)
    }

    /// Referme la porte aux adresses prouvées, sauf celle du canal ouvert.
    pub fn finish(&self, keep: Option<SocketAddr>) {
        for (addr, (port, _)) in &self.state.lock().unwrap().proven {
            if Some(*addr) != keep {
                self.ports[*port].forbid(*addr);
            }
        }
    }
}

/// Les recherches en cours d'un bout, par identifiant.
#[derive(Default)]
pub(crate) struct Searches(Mutex<HashMap<Id, Arc<Search>>>);

impl Searches {
    /// Branche les sondes d'un socket sur ces recherches.
    pub fn listen(self: &Arc<Self>, port: &Port) {
        let me: Weak<Self> = Arc::downgrade(self);
        let v6 = port.v6;
        port.on_probe(Arc::new(move |from, packet| {
            let Some(me) = me.upgrade() else { return };
            let search = search_id(packet).and_then(|id| me.0.lock().unwrap().get(&id).cloned());
            if let Some(s) = search
                && let Some(i) = s.ports.iter().position(|p| p.v6 == v6)
            {
                s.receive(i, from, packet);
            }
        }));
    }

    pub fn add(&self, s: Arc<Search>) {
        self.0.lock().unwrap().insert(s.id, s);
    }

    pub fn remove(&self, id: &Id) -> Option<Arc<Search>> {
        self.0.lock().unwrap().remove(id)
    }

    #[cfg(feature = "station")]
    pub fn get(&self, id: &Id) -> Option<Arc<Search>> {
        self.0.lock().unwrap().get(id).cloned()
    }

    #[cfg(feature = "station")]
    pub fn proven(&self, addr: SocketAddr) -> bool {
        self.0.lock().unwrap().values().any(|s| s.has_proven(addr))
    }
}

/// La preuve que l'app tient le secret, pour cette connexion TLS seulement.
pub(crate) fn proof(conn: &quinn::Connection, secret: &[u8; 32], id: &Id) -> Option<hmac::Tag> {
    Some(hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, secret), &exported(conn, id)?))
}

#[cfg(feature = "station")]
pub(crate) fn check_proof(conn: &quinn::Connection, secret: &[u8; 32], id: &Id, proof: &[u8]) -> bool {
    exported(conn, id).is_some_and(|e| hmac::verify(&hmac::Key::new(hmac::HMAC_SHA256, secret), &e, proof).is_ok())
}

fn exported(conn: &quinn::Connection, id: &Id) -> Option<[u8; 32]> {
    let mut out = [0u8; 32];
    conn.export_keying_material(&mut out, super::ALPN_DIRECT, id).ok()?;
    Some(out)
}

pub(crate) fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != 2 * N || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0u8; N];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}
