//! Le canal `kn-direct/1` et la bascule entre les deux chemins, la même
//! mécanique à chaque bout du tunnel (docs/connexion-directe.md, « Changer de
//! chemin »).
//!
//! Règle qui prime : jamais moins fluide qu'avec le relais seul. L'app prouve
//! le direct ([`Link::ready`], [`Link::measure`], [`Link::load`]), le met à
//! l'essai, puis le surveille ; au premier doute, les deux bouts reviennent au
//! relais ([`Link::quit`]) et le canal se ferme. Pour y retourner, tout se
//! prouve à nouveau.
//!
//! Un paquet de Kyber porte ici `[clé du flux][époque][numéro][paquet]` : la
//! clé est celle que l'app donne au flux, la même par les deux chemins ;
//! l'époque remet dans l'ordre au passage, le numéro compte les pertes. La clé
//! 0 est au tunnel lui-même : battements, échos, marques. Par le relais, ces
//! messages sont signés : il ne peut ni provoquer ni empêcher une bascule.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use bytes::{BufMut, Bytes, BytesMut};
use ring::hmac;
use tokio::sync::{Notify, watch};

use super::{PACKET_CAP, Window};
use crate::frame::put_varint;
use crate::transport::{DropReason, MediaReceiver, MediaSender, Sent};

/// La clé du flux de service.
pub const SERVICE: u32 = 0;
const BEAT: u8 = 1;
const BEAT_BACK: u8 = 2;
const ECHO: u8 = 3;
const ECHO_BACK: u8 = 4;
const MARK: u8 = 5;
const LOAD: u8 = 6;
const QUIT: u8 = 7;

const fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// Un battement à ce rythme tant que l'image bouge ; écran immobile, à l'autre.
const BEAT_MOVING: Duration = ms(30);
const BEAT_STILL: Duration = ms(1000);
/// Sans paquet depuis ce temps, l'écran est immobile.
const STILL: Duration = ms(500);
/// Un battement attendu et sans réponse, l'aller-retour plus ce délai : le
/// direct s'est tu, si le relais, lui, répond.
const SILENCE: Duration = ms(100);
/// Octets qui attendent, au plus, dans chaque sens.
const QUEUE_BYTES: usize = 2 * 1024 * 1024;
/// Les premiers paquets directs attendent la fin du relais au plus ce temps.
pub const HOLD_MAX: Duration = ms(300);
/// Après un retour au relais, les paquets en route sur le direct arrivent encore.
const LINGER: Duration = ms(300);
/// Trous suivis à la fois ; au-delà, perdus tout de suite.
const HOLES: usize = 2048;
/// Ce que coûte un paquet qui attend, même vide.
const PER_PACKET: usize = 64;
/// Un trou dans les numéros est une perte après ce temps, pas un désordre.
const REORDER: Duration = ms(60);
/// Et après autant de paquets reçus depuis : plus qu'une image n'en mêle. Un
/// appareil lent à lire n'invente ainsi aucune perte, quel que soit son retard.
const REORDER_PACKETS: u64 = 32;
/// Sans rien recevoir plus longtemps, ce temps ne compte plus : l'écran est
/// immobile, ou l'appareil s'est figé et la suite attend d'être lue.
const RECEIVING: Duration = ms(20);

/// La mesure avant de choisir : autant d'échos, à ce rythme, par chemin.
const MEASURES: usize = 30;
const MEASURE_EVERY: Duration = ms(50);
/// Un écho par le relais tient toujours, signature comprise.
const RELAY_ECHO: usize = 1100;
/// Le direct doit gagner au moins cela d'aller-retour.
const GAIN: Duration = ms(2);
/// Un aller-retour qui s'allonge d'autant : le chemin se remplit.
const GROWTH: Duration = ms(10);
/// La charge d'essai : autant de paliers, de cette durée.
pub const LOAD_STEPS: u8 = 4;
/// Paliers refaits, au plus.
pub const LOAD_AGAIN: u8 = 2;
const LOAD_STEP: Duration = ms(200);
/// Un palier arrivé en entier après ce temps s'est allongé ; après l'autre, il a perdu.
const LOAD_LATE: Duration = ms(60);
const LOAD_LOST: Duration = ms(250);
/// Débit d'image pris en compte, au plus et au moins (kbit/s).
const LOAD_KBPS: (u32, u32) = (2_000, 120_000);

/// Les premières secondes d'image : une seule perte suffit pour revenir.
const TRIAL: Duration = Duration::from_secs(5);
/// Ensuite : autant de pertes dans ce temps.
const LOSSES: usize = 3;
const LOSSES_WITHIN: Duration = Duration::from_secs(10);
/// Le relais reprend s'il gagne [`GROWTH`] pendant ce temps.
const RELAY_WINS_FOR: Duration = Duration::from_secs(2);

/// Ce que le canal attend de son bout du tunnel. Appelé sous le verrou du
/// canal : ne jamais rappeler le canal d'ici.
pub(crate) trait Ends: Send + Sync {
    /// Envoie par le relais, sur le flux de cette clé.
    fn relay(&self, key: u32, payload: &[u8]);
    /// Un paquet arrivé par le direct, à rendre à Kyber (ou à kyclient). Faux :
    /// ce flux n'y a pas droit, les deux bouts ne sont pas d'accord.
    fn deliver(&self, key: u32, payload: Bytes) -> bool;
}

/// Pourquoi le canal s'est fermé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// Voulu : réglage coupé, accès retiré, session finie, l'autre bout.
    Asked,
    /// Le chemin s'est tu.
    Silent,
    /// Trop de pertes, un paquet qui ne passe plus, ou le relais redevenu meilleur.
    Worse,
}

impl Ended {
    fn code(self) -> u8 {
        match self {
            Ended::Asked => 0,
            Ended::Silent => 1,
            Ended::Worse => 2,
        }
    }

    fn from_code(c: u8) -> Ended {
        match c {
            1 => Ended::Silent,
            2 => Ended::Worse,
            _ => Ended::Asked,
        }
    }
}

/// Où va ce que ce bout envoie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Relay,
    Direct,
    Ended(Ended),
}

/// Une mesure des deux chemins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Measure {
    pub relay: Option<Duration>,
    pub direct: Option<Duration>,
    pub relay_lost: u32,
    pub direct_lost: u32,
}

impl Measure {
    /// Le direct vaut-il mieux : plus court, et sans aucune perte.
    pub fn better(&self) -> bool {
        matches!((self.relay, self.direct), (Some(r), Some(d)) if d + GAIN <= r) && self.direct_lost == 0
    }

    /// Ce que le premier paquet direct attend au plus du dernier relayé :
    /// l'écart entre les deux allers, moitié en plus, et 60 ms. La marque de fin
    /// arrive d'ordinaire bien avant : ce délai ne sert que si elle se perd.
    pub fn hold(&self) -> Duration {
        let gap = self.relay.unwrap_or_default().saturating_sub(self.direct.unwrap_or_default()) / 2;
        (gap * 3 / 2 + ms(60)).min(HOLD_MAX)
    }
}

/// Ce que dit un palier de la charge d'essai.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Load {
    Passed,
    /// Tout est arrivé, mais un chemin s'est allongé.
    Slower,
    Lost,
}

/// Signe ce que le tunnel dit par le relais : sens, numéro, message.
struct Seal {
    key: hmac::Key,
    mine: u8,
    sent: AtomicU64,
    seen: Mutex<Window>,
}

const TAG: usize = 16;

impl Seal {
    fn new(secret: &[u8; 32], station: bool) -> Seal {
        let key = hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, secret), b"kn-service/1");
        Seal { key: hmac::Key::new(hmac::HMAC_SHA256, key.as_ref()), mine: u8::from(station), sent: AtomicU64::new(0), seen: Mutex::default() }
    }

    fn tag(&self, side: u8, body: &[u8]) -> hmac::Tag {
        let mut c = hmac::Context::with_key(&self.key);
        c.update(&[side]);
        c.update(body);
        c.sign()
    }

    fn close(&self, p: &[u8]) -> Vec<u8> {
        let n = self.sent.fetch_add(1, Ordering::Relaxed) + 1;
        let mut out = Vec::with_capacity(8 + p.len() + TAG);
        out.extend_from_slice(&n.to_be_bytes());
        out.extend_from_slice(p);
        let tag = self.tag(self.mine, &out);
        out.extend_from_slice(&tag.as_ref()[..TAG]);
        out
    }

    fn open<'a>(&self, p: &'a [u8]) -> Option<&'a [u8]> {
        let (body, tag) = p.split_at_checked(p.len().checked_sub(TAG)?)?;
        let n = u64::from_be_bytes(body.get(..8)?.try_into().ok()?);
        let good = self.tag(1 - self.mine, body);
        // Comparaison à temps constant.
        let same = good.as_ref()[..TAG].iter().zip(tag).fold(0, |a, (x, y)| a | (x ^ y)) == 0;
        (same && self.seen.lock().unwrap().take(n)).then(|| &body[8..])
    }
}

/// Une file rendue peu à peu : d'un bloc, elle déborderait les tampons. Elle a
/// une fin : 20 ms, et 1 ms de plus par 64 Kio. Rendue à un rythme fixe, elle ne
/// se vidait jamais sous une image de 60 Mbit/s, qui restait en retard d'autant.
#[derive(Default)]
struct Paced {
    /// Depuis quand elle se vide, en combien de temps, et ses paquets d'alors.
    since: Option<(Instant, Duration, usize)>,
    q: VecDeque<(u32, Bytes)>,
    bytes: usize,
    /// Elle se vide : ce qui suit attend derrière.
    draining: bool,
}

impl Paced {
    /// Faux si elle déborde.
    fn push(&mut self, key: u32, p: Bytes) -> bool {
        if self.bytes + p.len() + PER_PACKET > QUEUE_BYTES {
            return false;
        }
        self.bytes += p.len() + PER_PACKET;
        self.q.push_back((key, p));
        true
    }

    /// Ce qui part maintenant. Ce qui arrive entre-temps pousse d'autant ce qui
    /// attendait : seul le retard du début se rattrape, à vitesse égale.
    fn some(&mut self, now: Instant) -> Vec<(u32, Bytes)> {
        let (since, span, at_first) = *self.since.get_or_insert((now, ms(20 + self.bytes as u64 / 65_536), self.q.len()));
        let left = span.saturating_sub(now.saturating_duration_since(since));
        let keep = (at_first as u128 * left.as_micros() / span.as_micros()) as usize;
        let n = self.q.len().saturating_sub(keep).max(8).min(self.q.len());
        let out: Vec<_> = self.q.drain(..n).collect();
        self.bytes -= out.iter().map(|(_, p)| p.len() + PER_PACKET).sum::<usize>();
        self.draining = !self.q.is_empty();
        if !self.draining {
            self.since = None;
        }
        out
    }

    fn clear(&mut self) {
        *self = Paced::default();
    }
}

/// Les pertes d'un sens, d'après les numéros reçus.
#[derive(Default)]
struct Losses {
    top: Option<u32>,
    /// Par trou, l'heure de `clock` et le nombre de paquets reçus quand il s'est vu.
    missing: BTreeMap<u32, (Duration, u64)>,
    received: u64,
    lost: u32,
    /// Le temps passé à recevoir.
    clock: Duration,
    last: Option<Instant>,
}

impl Losses {
    fn clock(&self, now: Instant) -> Duration {
        self.clock + self.last.map_or(Duration::ZERO, |t| now.saturating_duration_since(t).min(RECEIVING))
    }

    fn got(&mut self, seq: u32, now: Instant) {
        self.clock = self.clock(now);
        self.last = Some(now);
        self.received += 1;
        let Some(top) = self.top else {
            self.top = Some(seq);
            return;
        };
        let ahead = seq.wrapping_sub(top);
        if ahead == 0 || ahead > u32::MAX / 2 {
            self.missing.remove(&seq);
            return;
        }
        let holes = (ahead - 1) as usize;
        let kept = holes.min(511).min(HOLES - self.missing.len().min(HOLES));
        // Les plus récents peuvent encore arriver ; le reste est perdu.
        for n in (holes - kept + 1)..=holes {
            self.missing.insert(top.wrapping_add(n as u32), (self.clock, self.received));
        }
        self.lost = self.lost.wrapping_add((holes - kept) as u32);
        self.top = Some(seq);
    }

    /// L'autre bout dit être rendu à ce numéro : ce qui manque jusque-là se voit
    /// même si plus rien n'arrive derrière (les gros paquets ne passent plus). Le
    /// message les suivait : trois reçus depuis suffisent, avec le même temps.
    fn sent(&mut self, seq: u32, now: Instant) {
        self.clock = self.clock(now);
        self.last = Some(now);
        self.received += 1;
        let top = self.top.unwrap_or(0);
        let ahead = seq.wrapping_sub(top);
        if ahead == 0 || ahead > u32::MAX / 2 {
            return;
        }
        let kept = (ahead as usize).min(511).min(HOLES - self.missing.len().min(HOLES)) as u32;
        let seen = (self.clock, self.received.wrapping_sub(REORDER_PACKETS - 3));
        for n in (ahead - kept + 1)..=ahead {
            self.missing.insert(top.wrapping_add(n), seen);
        }
        self.lost = self.lost.wrapping_add(ahead - kept);
        self.top = Some(seq);
    }

    fn count(&mut self, now: Instant) -> u32 {
        let (before, clock, received) = (self.missing.len(), self.clock(now), self.received);
        self.missing.retain(|_, (at, n)| clock - *at < REORDER || received.wrapping_sub(*n) < REORDER_PACKETS);
        self.lost = self.lost.wrapping_add((before - self.missing.len()) as u32);
        self.lost
    }
}

struct Beat {
    n: u32,
    at: Instant,
    /// Réponse reçue par le relais, par le direct.
    back: [bool; 2],
}

/// Ce que l'app surveille une fois passée en direct.
struct Watched {
    trial: Duration,
    /// Les allers-retours d'avant : le relais, le direct.
    base: [Duration; 2],
    limit: usize,
    /// Pertes déjà comptées, et quand.
    seen: u32,
    losses: VecDeque<Instant>,
    relay_wins: Option<Instant>,
    /// Les deux chemins muets à la fois : l'appareil fait une pause.
    paused: Option<Instant>,
    last: Instant,
}

struct State {
    way: Way,
    quitting: bool,
    active: Instant,
    // Envoi.
    epoch: u8,
    seq: u32,
    out: Paced,
    // Réception.
    /// Le direct est prouvé : l'image peut venir. Avant, elle est refusée.
    expected: bool,
    open_epoch: u8,
    marked: u8,
    waiting: Option<u8>,
    hold: Duration,
    inn: Paced,
    rx: Losses,
    /// Ce que l'autre bout dit avoir perdu.
    peer_lost: u32,
    // Battements.
    beat: u32,
    beats: VecDeque<Beat>,
    // Mesure : échos sans réponse, allers-retours récents par chemin, charge reçue.
    echo: u32,
    echoes: HashMap<u32, (usize, Instant)>,
    rtts: [VecDeque<Duration>; 2],
    loaded: (u8, u32),
    watched: Option<Watched>,
}

const RELAY: usize = 0;
const DIRECT: usize = 1;

pub(crate) struct Link {
    conn: quinn::Connection,
    tx: MediaSender,
    ends: Arc<dyn Ends>,
    seal: Seal,
    st: Mutex<State>,
    way: watch::Sender<Way>,
    /// L'image repart après un écran immobile : un battement tout de suite.
    wake: Arc<Notify>,
}

impl std::fmt::Debug for Link {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Link({:?})", *self.way.borrow())
    }
}

fn median(v: impl Iterator<Item = Duration>) -> Option<Duration> {
    let mut v: Vec<Duration> = v.collect();
    v.sort_unstable();
    v.get(v.len() / 2).copied()
}

fn newer(a: u8, b: u8) -> bool {
    a != b && a.wrapping_sub(b) < 128
}

fn number(p: &[u8], at: usize) -> Option<u32> {
    p.get(at..at + 4).map(|b| u32::from_be_bytes(b.try_into().expect("quatre octets")))
}

impl Link {
    pub fn new(conn: quinn::Connection, secret: &[u8; 32], station: bool, ends: Arc<dyn Ends>) -> Arc<Link> {
        let link = Arc::new(Link {
            tx: MediaSender::quic(conn.clone()),
            conn: conn.clone(),
            ends,
            seal: Seal::new(secret, station),
            st: Mutex::new(State {
                way: Way::Relay,
                quitting: false,
                active: Instant::now(),
                epoch: 0,
                seq: 0,
                out: Paced::default(),
                expected: false,
                open_epoch: 0,
                marked: 0,
                waiting: None,
                hold: ms(60),
                inn: Paced::default(),
                rx: Losses::default(),
                peer_lost: 0,
                beat: 0,
                beats: VecDeque::new(),
                echo: 0,
                echoes: HashMap::new(),
                rtts: Default::default(),
                loaded: (0, 0),
                watched: None,
            }),
            way: watch::channel(Way::Relay).0,
            wake: Arc::default(),
        });
        tokio::spawn(receive(link.clone(), MediaReceiver::quic(conn)));
        tokio::spawn(pulse(Arc::downgrade(&link), link.wake.clone()));
        link
    }

    pub fn conn(&self) -> &quinn::Connection {
        &self.conn
    }

    pub fn subscribe(&self) -> watch::Receiver<Way> {
        self.way.subscribe()
    }

    pub fn way(&self) -> Way {
        *self.way.borrow()
    }

    /// L'image passe par ici : les flux n'attendent plus le relais.
    pub fn in_use(&self) -> bool {
        self.way() == Way::Direct
    }

    fn set(&self, st: &mut State, way: Way) {
        if st.way != way && !matches!(st.way, Way::Ended(_)) {
            st.way = way;
            self.way.send_replace(way);
        }
    }

    fn touch(&self, st: &mut State) {
        if st.active.elapsed() > STILL {
            self.wake.notify_one();
        }
        st.active = Instant::now();
    }

    // --- Envoi ---

    /// Envoie un paquet de Kyber ; vrai s'il doit partir par le relais.
    pub fn send(self: &Arc<Self>, key: u32, payload: &[u8]) -> bool {
        let mut st = self.st.lock().unwrap();
        match st.way {
            Way::Ended(_) => return true,
            // Ce qui repart par le relais passe d'abord : l'ordre est gardé.
            Way::Relay if st.out.draining => {
                st.out.push(key, Bytes::copy_from_slice(payload));
                return false;
            }
            Way::Relay => return true,
            Way::Direct => {}
        }
        // Kyber cherche une taille plus grande : perdu, il redescend.
        if payload.len() > PACKET_CAP {
            return false;
        }
        self.touch(&mut st);
        let seq = st.seq.wrapping_add(1);
        let mut d = BytesMut::with_capacity(13 + payload.len());
        put_varint(&mut d, u64::from(key));
        let head = d.len() + 5;
        d.put_u8(st.epoch);
        d.put_u32(seq);
        d.put_slice(payload);
        let d = d.freeze();
        let why = match self.tx.send_datagram(d.clone(), payload.len()) {
            Sent::Datagram | Sent::Fallback => {
                st.seq = seq;
                return false;
            }
            // Il ne tient plus : tout revient au relais, jamais une image à cheval.
            Sent::Dropped(DropReason::TooLarge | DropReason::Full | DropReason::Unsupported) => Ended::Worse,
            Sent::Dropped(DropReason::Closed) => Ended::Silent,
        };
        self.back_to_relay(&mut st, why, true);
        // Il passe par la file s'il y en a une.
        if st.out.draining {
            st.out.push(key, d.slice(head..));
            return false;
        }
        true
    }

    /// Passe ses envois sur le direct, et marque la fin de ceux du relais.
    /// `hold` : ce que les premiers paquets directs reçus attendent, au plus.
    pub fn engage(self: &Arc<Self>, hold: Duration) {
        let mut st = self.st.lock().unwrap();
        st.hold = hold.min(HOLD_MAX);
        if st.way != Way::Relay || st.quitting {
            return;
        }
        st.epoch = st.epoch.wrapping_add(1).max(1);
        st.beats.clear();
        st.active = Instant::now();
        self.set(&mut st, Way::Direct);
        let epoch = st.epoch;
        drop(st);
        // Un instant après : un paquet déjà parti pour le relais passe encore
        // devant. Trois fois : une marque perdue coûterait l'attente entière.
        let me = self.clone();
        tokio::spawn(async move {
            for wait in [2, 8, 15] {
                tokio::time::sleep(ms(wait)).await;
                me.ends.relay(SERVICE, &me.seal.close(&[MARK, epoch]));
            }
        });
        self.wake.notify_one();
    }

    /// Ce que les premiers paquets directs reçus attendront, au plus.
    pub fn holds(&self, hold: Duration) {
        let mut st = self.st.lock().unwrap();
        st.hold = hold.min(HOLD_MAX);
        st.expected = true;
    }

    /// Côté Station, la charge finie : l'image peut venir par ici.
    pub fn expect(&self) {
        self.st.lock().unwrap().expected = true;
    }

    /// Côté app, juste avant [`Link::engage`] : à l'essai, puis surveillé.
    pub fn watch(&self, m: &Measure) {
        self.st.lock().unwrap().watched = Some(Watched {
            trial: TRIAL,
            base: [m.relay.unwrap_or_default(), m.direct.unwrap_or_default()],
            // Un relais qui perd aussi : pas mieux à attendre de lui.
            limit: LOSSES * (1 + m.relay_lost as usize),
            seen: 0,
            losses: VecDeque::new(),
            relay_wins: None,
            paused: None,
            last: Instant::now(),
        });
    }

    /// Revient au relais tout de suite, le dit à l'autre bout, et ferme le
    /// canal une fois arrivé ce qui est en route.
    pub fn quit(self: &Arc<Self>, why: Ended) {
        self.back_to_relay(&mut self.st.lock().unwrap(), why, true);
    }

    fn back_to_relay(self: &Arc<Self>, st: &mut State, why: Ended, tell: bool) {
        if st.quitting || matches!(st.way, Way::Ended(_)) {
            return;
        }
        st.quitting = true;
        if st.way == Way::Direct {
            self.set(st, Way::Relay);
            let recent = |v: &VecDeque<Duration>| median(v.iter().rev().take(8).copied()).unwrap_or_default();
            let mut wait = Duration::ZERO;
            // Ce qui s'est perdu dans un silence ne se renvoie pas : les dernières
            // images s'appuient sur celles d'avant, perdues aussi. Kyber répare.
            if why != Ended::Silent {
                // Le relais plus court : ce qui part par lui ne double pas ce qui est en route.
                wait = (recent(&st.rtts[DIRECT]).saturating_sub(recent(&st.rtts[RELAY])) / 2).min(HOLD_MAX);
            }
            if !st.out.q.is_empty() || !wait.is_zero() {
                st.out.draining = true;
                self.drain(true, wait);
            }
        }
        if tell {
            let p = [QUIT, why.code()];
            self.ends.relay(SERVICE, &self.seal.close(&p));
            let _ = self.tx.send(u64::from(SERVICE), &p);
        }
        let me = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(LINGER).await;
            while me.st.lock().unwrap().out.draining {
                tokio::time::sleep(ms(2)).await;
            }
            me.end(why);
        });
    }

    /// Vide une file peu à peu, vers le relais (`out`) ou vers ce bout.
    fn drain(self: &Arc<Self>, out: bool, wait: Duration) {
        let me = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(wait).await;
            loop {
                {
                    let mut st = me.st.lock().unwrap();
                    let q = if out { &mut st.out } else { &mut st.inn };
                    let mut agreed = true;
                    for (key, p) in q.some(Instant::now()) {
                        if out { me.ends.relay(key, &p) } else { agreed &= me.ends.deliver(key, p) }
                    }
                    if !agreed {
                        me.back_to_relay(&mut st, Ended::Worse, true);
                    }
                    if !(if out { st.out.draining } else { st.inn.draining }) {
                        return;
                    }
                }
                tokio::time::sleep(ms(1)).await;
            }
        });
    }

    /// Ferme le canal maintenant, avec tout ce qui y attend : accès retiré.
    pub fn end(&self, why: Ended) {
        {
            let mut st = self.st.lock().unwrap();
            if matches!(st.way, Way::Ended(_)) {
                return;
            }
            st.out.clear();
            st.inn.clear();
            self.set(&mut st, Way::Ended(why));
        }
        self.conn.close(0u32.into(), b"");
    }

    // --- Réception ---

    fn on_direct(self: &Arc<Self>, key: u64, rest: Bytes) {
        let Ok(key) = u32::try_from(key) else { return };
        if key == SERVICE {
            return self.service(DIRECT, &rest);
        }
        if rest.len() < 5 {
            return;
        }
        let epoch = rest[0];
        let payload = rest.slice(5..);
        let mut st = self.st.lock().unwrap();
        if !st.expected || matches!(st.way, Way::Ended(_)) {
            return;
        }
        self.touch(&mut st);
        st.rx.got(number(&rest, 1).expect("quatre octets"), Instant::now());
        if newer(epoch, st.open_epoch) && st.waiting != Some(epoch) {
            if st.marked == epoch {
                st.open_epoch = epoch;
            } else {
                st.waiting = Some(epoch);
                let (me, hold) = (Arc::downgrade(self), st.hold);
                tokio::spawn(async move {
                    tokio::time::sleep(hold).await;
                    if let Some(me) = me.upgrade() {
                        me.open(&mut me.st.lock().unwrap(), epoch);
                    }
                });
            }
        }
        let fits = if st.waiting.is_none() && !st.inn.draining { self.ends.deliver(key, payload) } else { st.inn.push(key, payload) };
        if !fits {
            // Plus que ce qu'un passage demande, ou un flux qui n'y a pas droit : jeter
            // en gardant le direct figerait l'image. Le relais, lui, porte tout.
            self.back_to_relay(&mut st, Ended::Worse, true);
        }
    }

    fn open(self: &Arc<Self>, st: &mut State, epoch: u8) {
        if st.waiting == Some(epoch) {
            st.waiting = None;
            st.open_epoch = epoch;
            if !st.inn.q.is_empty() && !st.inn.draining {
                st.inn.draining = true;
                self.drain(false, Duration::ZERO);
            }
        }
    }

    /// Un message du tunnel arrivé par le relais : signé, ou ignoré.
    pub fn on_service(self: &Arc<Self>, p: &[u8]) {
        if let Some(p) = self.seal.open(p) {
            self.service(RELAY, p);
        }
    }

    fn service(self: &Arc<Self>, path: usize, p: &[u8]) {
        let Some(kind) = p.first() else { return };
        match *kind {
            MARK if path == RELAY => {
                let Some(epoch) = p.get(1).copied() else { return };
                let mut st = self.st.lock().unwrap();
                if newer(epoch, st.open_epoch) {
                    st.marked = epoch;
                    self.open(&mut st, epoch);
                }
            }
            QUIT => {
                let why = Ended::from_code(p.get(1).copied().unwrap_or(0));
                self.back_to_relay(&mut self.st.lock().unwrap(), why, false);
            }
            ECHO => {
                let mut back = p.to_vec();
                back[0] = ECHO_BACK;
                self.say(path, &back);
            }
            ECHO_BACK => {
                let Some(n) = number(p, 1) else { return };
                let mut st = self.st.lock().unwrap();
                if let Some((asked, at)) = st.echoes.get(&n).copied()
                    && asked == path
                {
                    st.echoes.remove(&n);
                    note(&mut st.rtts[path], at.elapsed());
                }
            }
            LOAD => {
                let step = p.get(1).copied().unwrap_or(0);
                let mut st = self.st.lock().unwrap();
                if st.loaded.0 == step {
                    st.loaded.1 += 1;
                }
            }
            BEAT => {
                let (Some(n), Some(sent)) = (number(p, 1), number(p, 5)) else { return };
                let mut st = self.st.lock().unwrap();
                if path == DIRECT {
                    st.rx.sent(sent, Instant::now());
                }
                let mut back = [0u8; 13];
                back[0] = BEAT_BACK;
                back[1..5].copy_from_slice(&n.to_be_bytes());
                back[5..9].copy_from_slice(&st.rx.count(Instant::now()).to_be_bytes());
                back[9..].copy_from_slice(&st.seq.to_be_bytes());
                drop(st);
                self.say(path, &back);
            }
            BEAT_BACK => {
                let (Some(n), Some(lost), Some(sent)) = (number(p, 1), number(p, 5), number(p, 9)) else { return };
                let mut st = self.st.lock().unwrap();
                if path == DIRECT {
                    st.rx.sent(sent, Instant::now());
                }
                st.peer_lost = st.peer_lost.max(lost);
                let Some(b) = st.beats.iter_mut().find(|b| b.n == n) else { return };
                b.back[path] = true;
                let rtt = b.at.elapsed();
                note(&mut st.rtts[path], rtt);
            }
            _ => {}
        }
    }

    /// Un message du tunnel par ce chemin.
    fn say(&self, path: usize, p: &[u8]) {
        if path == RELAY {
            self.ends.relay(SERVICE, &self.seal.close(p));
        } else {
            let mut d = BytesMut::with_capacity(1 + p.len());
            put_varint(&mut d, u64::from(SERVICE));
            d.put_slice(p);
            // `usize::MAX` : jamais par un flux de secours, ce serait mesurer autre chose.
            let _ = self.tx.send_datagram(d.freeze(), usize::MAX);
        }
    }

    // --- Preuve ---

    /// Un écho, par le direct à la taille des paquets de l'image.
    fn echo(&self, path: usize) {
        let n = {
            let mut st = self.st.lock().unwrap();
            st.echo = st.echo.wrapping_add(1);
            let n = st.echo;
            st.echoes.insert(n, (path, Instant::now()));
            n
        };
        // Le relais porte déjà l'image : seul son temps compte. Sur un réseau qui
        // gigote, il n'a pas toujours trouvé la plus grande taille.
        let mut p = vec![0u8; if path == RELAY { RELAY_ECHO } else { PACKET_CAP }];
        p[0] = ECHO;
        p[1..5].copy_from_slice(&n.to_be_bytes());
        self.say(path, &p);
    }

    fn forget_echoes(&self) {
        let mut st = self.st.lock().unwrap();
        st.echoes.clear();
        st.rtts = Default::default();
    }

    /// Attend que le direct laisse passer, dans les deux sens, un paquet de
    /// l'image. QUIC cherche cette taille en quelques allers-retours.
    pub async fn ready(&self) -> bool {
        self.forget_echoes();
        for _ in 0..40 {
            self.echo(DIRECT);
            tokio::time::sleep(MEASURE_EVERY).await;
            if !self.st.lock().unwrap().rtts[DIRECT].is_empty() {
                return true;
            }
        }
        false
    }

    /// Les mêmes échos par les deux chemins, une seconde et demie.
    pub async fn measure(&self) -> Measure {
        self.forget_echoes();
        let mut tick = tokio::time::interval(MEASURE_EVERY);
        for _ in 0..MEASURES {
            tick.tick().await;
            self.echo(RELAY);
            self.echo(DIRECT);
        }
        // Le temps que les derniers reviennent, sans attendre les perdus.
        tokio::time::sleep(ms(300)).await;
        let st = self.st.lock().unwrap();
        let lost = |path| st.echoes.values().filter(|(p, _)| *p == path).count() as u32;
        Measure {
            relay: median(st.rtts[RELAY].iter().copied()),
            direct: median(st.rtts[DIRECT].iter().copied()),
            relay_lost: lost(RELAY),
            direct_lost: lost(DIRECT),
        }
    }

    /// Côté Station : ce palier de charge, en plus de l'image qui continue par
    /// le relais. `kbps` : le débit de l'image ; le dernier palier en fait la
    /// moitié. Rend le nombre de paquets partis.
    pub async fn load(&self, step: u8, kbps: u32) -> u32 {
        let kbps = u64::from(kbps.clamp(LOAD_KBPS.0, LOAD_KBPS.1)) / 2 * u64::from(step.min(LOAD_STEPS)) / u64::from(LOAD_STEPS);
        let total = (kbps * LOAD_STEP.as_millis() as u64 / 8 / PACKET_CAP as u64).max(1);
        let mut p = vec![0u8; PACKET_CAP];
        p[..2].copy_from_slice(&[LOAD, step]);
        let begun = Instant::now();
        let mut sent = 0;
        while sent < total {
            let due = (begun.elapsed().as_micros() as u64 * total / LOAD_STEP.as_micros() as u64 + 1).min(total);
            while sent < due {
                self.say(DIRECT, &p);
                sent += 1;
            }
            tokio::time::sleep(ms(2)).await;
        }
        sent as u32
    }

    /// Côté app : ce palier commence ; des échos disent si un chemin se remplit.
    pub fn load_begins(&self, step: u8) {
        self.forget_echoes();
        self.st.lock().unwrap().loaded = (step, 0);
    }

    pub fn load_echo(&self) {
        self.echo(RELAY);
        self.echo(DIRECT);
    }

    /// Paquets de charge reçus dans ce palier.
    pub fn loaded(&self) -> u32 {
        self.st.lock().unwrap().loaded.1
    }

    /// Le palier fini : rien de perdu, et aucun chemin ne s'est allongé.
    pub async fn load_passed(&self, sent: u32, m: &Measure) -> Load {
        // Les derniers paquets sont peut-être encore en route, ou l'appareil tarde à les lire.
        let begun = Instant::now();
        while self.loaded() < sent && begun.elapsed() < LOAD_LOST {
            tokio::time::sleep(ms(5)).await;
        }
        let late = begun.elapsed() > LOAD_LATE;
        let st = self.st.lock().unwrap();
        let grew = |path: usize, base: Option<Duration>| median(st.rtts[path].iter().copied()).is_some_and(|d| d > base.unwrap_or_default() + GROWTH);
        if st.loaded.1 < sent {
            Load::Lost
        } else if late || grew(RELAY, m.relay) || grew(DIRECT, m.direct) {
            Load::Slower
        } else {
            Load::Passed
        }
    }

    /// Les pertes comptées, dans les deux sens.
    #[cfg(feature = "test-net")]
    pub fn losses(&self) -> u32 {
        let mut st = self.st.lock().unwrap();
        st.rx.count(Instant::now()) + st.peer_lost
    }

    /// L'aller-retour récent de chaque chemin : le relais, puis le direct.
    pub fn round_trips(&self) -> (Option<Duration>, Option<Duration>) {
        let st = self.st.lock().unwrap();
        let recent = |v: &VecDeque<Duration>| median(v.iter().rev().take(8).copied());
        (recent(&st.rtts[RELAY]), recent(&st.rtts[DIRECT]))
    }

    // --- Surveillance ---

    fn patience(&self) -> Duration {
        self.conn.rtt() + SILENCE
    }

    fn moving(&self) -> bool {
        self.st.lock().unwrap().active.elapsed() < STILL
    }

    /// Le dernier battement n'a pas eu sa réponse par le direct.
    fn unanswered(&self) -> bool {
        let st = self.st.lock().unwrap();
        st.way == Way::Direct && st.beats.back().is_some_and(|b| !b.back[DIRECT])
    }

    /// Un battement par chemin, et ce que disent les précédents.
    fn beat(self: &Arc<Self>) {
        let (n, sent) = {
            let mut st = self.st.lock().unwrap();
            if st.way != Way::Direct {
                return;
            }
            if let Some(why) = self.verdict(&mut st) {
                log::info!("connexion directe : l'image revient au relais ({why:?})");
                return self.back_to_relay(&mut st, why, true);
            }
            st.beat = st.beat.wrapping_add(1);
            let n = st.beat;
            st.beats.push_back(Beat { n, at: Instant::now(), back: [false; 2] });
            if st.beats.len() > 128 {
                st.beats.pop_front();
            }
            (n, st.seq)
        };
        let mut p = [0u8; 9];
        p[0] = BEAT;
        p[1..5].copy_from_slice(&n.to_be_bytes());
        p[5..].copy_from_slice(&sent.to_be_bytes());
        self.say(RELAY, &p);
        self.say(DIRECT, &p);
    }

    fn verdict(&self, st: &mut State) -> Option<Ended> {
        let patience = self.patience();
        // Par chemin, le premier battement sans réponse depuis la dernière reçue.
        let since = |path: usize| st.beats.iter().rposition(|b| b.back[path]).map_or(0, |i| i + 1);
        let overdue = |path: usize| st.beats.get(since(path)).filter(|b| b.at.elapsed() > patience).map(|b| b.n);
        let (relay, direct) = (overdue(RELAY), overdue(DIRECT));
        // Un paquet perdu n'est pas un silence : le battement suivant se tait aussi.
        // Quand l'image bouge, il est parti 30 ms après, et on n'attend rien de plus.
        let again = st.beats.get(since(DIRECT) + 1).is_some_and(|b| b.at.elapsed() + SILENCE / 2 > patience);
        if let Some(n) = direct
            && again
            && st.beats.iter().any(|b| b.n.wrapping_sub(n) < u32::MAX / 2 && b.back[RELAY])
        {
            return Some(Ended::Silent);
        }
        let lost = st.rx.count(Instant::now()).wrapping_add(st.peer_lost);
        let recent = |v: &VecDeque<Duration>| median(v.iter().rev().take(8).copied());
        let (r, d) = (recent(&st.rtts[RELAY]), recent(&st.rtts[DIRECT]));
        let moving = st.active.elapsed() < STILL;
        let w = st.watched.as_mut()?;
        if relay.is_some() && direct.is_some() {
            w.paused = Some(Instant::now());
        }
        let new = lost.wrapping_sub(w.seen);
        w.seen = lost;
        if !w.paused.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
            w.losses.extend(std::iter::repeat_n(Instant::now(), new.min(64) as usize));
        }
        while w.losses.front().is_some_and(|t| t.elapsed() > LOSSES_WITHIN) {
            w.losses.pop_front();
        }
        let passed = std::mem::replace(&mut w.last, Instant::now()).elapsed();
        if !w.trial.is_zero() {
            // Seule compte une image qui bouge : un écran immobile n'éprouve rien.
            if moving {
                w.trial = w.trial.saturating_sub(passed);
            }
            // Le relais s'allonge aussi : c'est l'appareil, ou la ligne que les
            // deux partagent ; y revenir n'arrangerait rien.
            let grown = |now: Option<Duration>, path: usize| now.map_or(Duration::ZERO, |n| n.saturating_sub(w.base[path]));
            let slower = grown(d, DIRECT) > growth(w.base) && grown(r, RELAY) < grown(d, DIRECT) / 2;
            if !w.losses.is_empty() || slower {
                said(&format!("à l'essai, {} perdu(s), relais {r:?}, direct {d:?}, avant {:?}", w.losses.len(), w.base));
                return Some(Ended::Worse);
            }
        }
        if w.losses.len() >= w.limit {
            said(&format!("{} paquets perdus en dix secondes", w.losses.len()));
            return Some(Ended::Worse);
        }
        if matches!((r, d), (Some(r), Some(d)) if r + GROWTH < d) {
            if w.relay_wins.get_or_insert_with(Instant::now).elapsed() > RELAY_WINS_FOR {
                said("le relais est redevenu meilleur");
                return Some(Ended::Worse);
            }
        } else {
            w.relay_wins = None;
        }
        None
    }
}

/// Ce dont le direct peut s'allonger à l'essai : 10 ms, ou le quart de ce qu'il
/// fait gagner. Face à un relais lointain, 15 ms de plus ne valent pas un retour.
fn growth(base: [Duration; 2]) -> Duration {
    GROWTH.max(base[RELAY].saturating_sub(base[DIRECT]) / 4)
}

/// Au journal, sans adresse ; à l'écran dans les essais.
pub(super) fn said(what: &str) {
    log::info!("connexion directe : {what}");
    #[cfg(feature = "test-net")]
    println!("{what}");
}

fn note(v: &mut VecDeque<Duration>, d: Duration) {
    v.push_back(d);
    if v.len() > MEASURES {
        v.pop_front();
    }
}

async fn receive(link: Arc<Link>, mut rx: MediaReceiver) {
    while let Some((key, rest)) = rx.recv().await {
        link.on_direct(key, rest);
    }
    // La connexion est finie : fermée par l'autre, ou perdue.
    match link.conn.close_reason() {
        Some(quinn::ConnectionError::ApplicationClosed(_) | quinn::ConnectionError::LocallyClosed) => link.end(Ended::Asked),
        _ => link.quit(Ended::Silent),
    }
}

async fn pulse(link: Weak<Link>, wake: Arc<Notify>) {
    loop {
        let every = {
            let Some(link) = link.upgrade() else { return };
            if matches!(link.way(), Way::Ended(_)) {
                return;
            }
            link.beat();
            if link.moving() { BEAT_MOVING } else { link.patience() + ms(2) }
        };
        let woken = tokio::select! {
            _ = tokio::time::sleep(every) => false,
            _ = wake.notified() => true,
        };
        // Écran immobile : un battement par seconde, mais celui qui reste sans
        // réponse est refait tout de suite.
        if every == BEAT_MOVING || woken || link.upgrade().is_none_or(|l| l.unanswered()) {
            continue;
        }
        tokio::select! {
            _ = tokio::time::sleep(BEAT_STILL.saturating_sub(every)) => {}
            _ = wake.notified() => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoques() {
        assert!(newer(1, 0) && newer(2, 1) && newer(1, 250));
        assert!(!newer(1, 1) && !newer(0, 1) && !newer(250, 1));
    }

    #[test]
    fn prouve_meilleur() {
        let some = |n| Some(ms(n));
        let m = |relay, direct, relay_lost, direct_lost| Measure { relay, direct, relay_lost, direct_lost };
        assert!(m(some(40), some(14), 0, 0).better());
        assert!(!m(some(15), some(14), 0, 0).better(), "un gain qui ne se voit pas");
        assert!(!m(some(40), some(14), 3, 1).better(), "plus court, mais il perd");
        assert!(!m(some(40), None, 0, 30).better());
        assert!(!m(None, some(14), 30, 0).better(), "rien à comparer : dans le doute, le relais");
        assert_eq!(m(some(180), some(14), 0, 0).hold(), Duration::from_micros(184_500));
        assert_eq!(m(some(900), some(14), 0, 0).hold(), HOLD_MAX);
    }

    #[test]
    fn un_message_signe_ne_vaut_qu_une_fois_et_que_dans_un_sens() {
        let (app, station, other) = (Seal::new(&[1; 32], false), Seal::new(&[1; 32], true), Seal::new(&[2; 32], true));
        let p = app.close(&[MARK, 1]);
        assert_eq!(app.open(&p), None, "renvoyé à son auteur");
        assert_eq!(other.open(&p), None, "une autre recherche");
        let mut bad = p.clone();
        bad[9] = 2;
        assert_eq!(station.open(&bad), None, "changé en route");
        assert_eq!(station.open(&p), Some(&[MARK, 1][..]));
        assert_eq!(station.open(&p), None, "rejoué");
        assert_eq!(station.open(b""), None);
    }

    /// 60 Mbit/s : cent quatre paquets par image, soixante fois par seconde.
    #[test]
    fn la_file_se_vide_meme_sous_une_grosse_image() {
        // Un pas de 2 ms, et les 16 ms d'une horloge de Windows.
        for step in [2, 16] {
            let start = Instant::now();
            let mut q = Paced { draining: true, ..Paced::default() };
            let (mut next, mut came, mut most, mut took) = (0u32, 0, 0, 0);
            for t in (0..200).step_by(step) {
                // L'image de chaque instant, après 60 ms d'attente au départ.
                while came * 167 <= (t + 60) * 10 {
                    for _ in 0..104 {
                        assert!(q.push(next, Bytes::from_static(&[0; 1200])));
                        next += 1;
                    }
                    came += 1;
                }
                let out = q.some(start + ms(t as u64));
                assert!(out.windows(2).all(|w| w[0].0 + 1 == w[1].0), "dans l'ordre");
                most = most.max(out.len());
                if !q.draining {
                    took = t;
                    break;
                }
            }
            assert!(q.q.is_empty() && q.bytes == 0 && q.since.is_none());
            assert!((1..=48).contains(&took), "pas de {step} ms : vide après {took} ms");
            assert!(step > 2 || most < 220, "jamais d'un bloc : {most}");
        }
    }

    #[test]
    fn la_tolerance_suit_le_gain() {
        assert_eq!(growth([ms(48), ms(14)]), GROWTH, "un relais ordinaire");
        assert_eq!(growth([ms(200), ms(20)]), ms(45), "un relais lointain");
        assert_eq!(growth([ms(10), ms(30)]), GROWTH);
    }

    /// Des trous à chaque paquet, sans qu'on les compte : la place reste la même.
    #[test]
    fn les_trous_ont_une_place_bornee() {
        let (mut l, mut seq, t) = (Losses::default(), 0u32, Instant::now());
        for _ in 0..10_000 {
            l.got(seq, t);
            seq = seq.wrapping_add(512);
        }
        assert!(l.missing.len() <= HOLES);
        assert_eq!(l.lost as usize + l.missing.len(), 9_999 * 511, "aucune perte oubliée");
        // Une file de paquets vides aussi.
        let mut q = Paced::default();
        let fits = (0..100_000).take_while(|_| q.push(1, Bytes::new())).count();
        assert!(fits <= QUEUE_BYTES / PER_PACKET);
    }

    #[test]
    fn les_pertes_ne_sont_pas_le_desordre() {
        let (mut l, t) = (Losses::default(), Instant::now());
        for n in [1, 2, 4, 3, 5, 8] {
            l.got(n, t);
        }
        assert_eq!(l.count(t), 0, "6 et 7 peuvent encore arriver");
        l.got(7, t);
        for n in 1..=30u32 {
            l.got(8 + n, t + ms(3) * n);
        }
        assert_eq!(l.count(t + ms(90)), 0, "le temps est passé, pas encore assez de paquets");
        l.got(39, t + ms(93));
        assert_eq!(l.count(t + ms(93)), 1);
        l.got(2000, t + ms(97));
        assert!(l.count(t + ms(97)) > 1000, "un grand trou, tout de suite");
    }

    /// Un réseau qui mêle les paquets d'une image, lu par un appareil de plus en
    /// plus lent : rien ne manque, rien ne compte.
    #[test]
    fn la_gigue_n_est_jamais_une_perte() {
        for pause in [0, 1, 7, 25, 90, 400] {
            let (mut l, mut now, mut pick) = (Losses::default(), Instant::now(), 7u32);
            for image in 0..300u32 {
                let mut packets: Vec<u32> = (0..20).map(|i| image * 20 + i).collect();
                while !packets.is_empty() {
                    pick = pick.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    l.got(packets.swap_remove(pick as usize % packets.len()), now);
                    now += ms(pause);
                    assert_eq!(l.count(now), 0, "image {image}, {pause} ms entre deux lectures");
                }
                now += ms(16);
            }
            assert!(l.missing.is_empty());
        }
    }

    /// Les gros paquets ne passent plus, les battements oui : cela se voit en un
    /// dixième de seconde. Un paquet simplement en retard, lui, ne compte pas.
    #[test]
    fn les_battements_disent_ce_qui_manque() {
        let (mut l, t) = (Losses::default(), Instant::now());
        for n in 1..=40u32 {
            l.got(n, t + ms(n.into()));
        }
        l.sent(42, t + ms(45));
        l.got(42, t + ms(50));
        l.got(41, t + ms(55));
        l.sent(42, t + ms(75));
        assert_eq!(l.count(t + ms(400)), 0, "rien ne manque");
        for n in 1..=3u32 {
            l.sent(42 + 20 * n, t + ms(75) + ms(30) * n);
        }
        assert_eq!(l.count(t + ms(165)), 0, "ils peuvent encore arriver");
        l.sent(122, t + ms(195));
        assert!(l.count(t + ms(195)) >= 20);
        // Dès le premier paquet aussi ; un battement doublé ne dit rien de plus.
        let mut l = Losses::default();
        for n in 0..5u32 {
            l.sent(9, t + ms(30) * n);
            l.sent(3, t + ms(30) * n);
        }
        assert_eq!(l.count(t + ms(200)), 9);
    }

    /// L'appareil se fige : ce qui manque est arrivé, mais pas encore lu.
    #[test]
    fn une_pause_de_l_appareil_n_est_pas_une_perte() {
        let (mut l, t) = (Losses::default(), Instant::now());
        for n in [1, 2, 4, 6] {
            l.got(n, t);
        }
        let back = t + ms(400);
        assert_eq!(l.count(back), 0);
        for n in [8, 3, 7, 5] {
            l.got(n, back);
            assert_eq!(l.count(back), 0);
        }
        for n in 1..=5u32 {
            l.got(8 + n, back + ms(17) * n);
        }
        assert_eq!(l.count(back + ms(90)), 0, "tout est arrivé");
    }
}
