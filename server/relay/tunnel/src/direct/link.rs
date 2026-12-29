//! Le canal `kn-direct/1` et la bascule entre les deux chemins, la même
//! mécanique à chaque bout du tunnel.
//!
//! Chaque bout choisit le chemin de ce qu'il **envoie** :
//!
//! - **relais** : au départ, et pour finir ;
//! - **direct** : l'app l'a mesuré meilleur ([`Link::measure`]) et le dit
//!   à la Station ; chacun marque la fin de ses envois sur le relais, et
//!   l'autre retient les premiers paquets directs jusqu'à cette marque : Kyber
//!   les reçoit dans l'ordre ;
//! - **doute** : le direct se tait ; ce qui n'est pas confirmé repart par le
//!   relais, et tout part sur les deux chemins. Il répond de nouveau : direct.
//!   Toujours rien après une seconde : relais, et le canal se ferme.
//!
//! Un paquet de Kyber porte ici `[clé du flux][époque][numéro][paquet]` ; la
//! clé est celle que l'app donne au flux, la même par les deux chemins. La
//! clé 0 est au tunnel lui-même : battements, échos, marques.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use bytes::{BufMut, Bytes, BytesMut};
use tokio::sync::watch;

use crate::frame::put_varint;
use crate::transport::{DropReason, MediaReceiver, MediaSender, Sent};

/// La clé du flux de service.
pub const SERVICE: u32 = 0;
const BEAT: u8 = 1;
const BEAT_BACK: u8 = 2;
const ECHO: u8 = 3;
const ECHO_BACK: u8 = 4;
const MARK: u8 = 5;

/// Un battement à ce rythme tant que le direct sert.
const BEAT_EVERY: Duration = Duration::from_millis(30);
/// Sans battement confirmé pendant l'aller-retour plus ce délai : doute.
const SILENCE: Duration = Duration::from_millis(100);
/// Un doute qui dure autant finit sur le relais.
const DOUBT_MAX: Duration = Duration::from_secs(1);
/// Les premiers paquets directs attendent la marque au plus ce temps.
const HOLD_MAX: Duration = Duration::from_millis(60);
/// Paquets gardés pour les renvoyer : ce temps, et ces octets, au plus.
const KEEP_FOR: Duration = Duration::from_millis(600);
const KEEP_BYTES: usize = 6 * 1024 * 1024;
/// La mesure avant de choisir : autant d'échos, à ce rythme, par chemin.
const MEASURES: u32 = 30;
const MEASURE_EVERY: Duration = Duration::from_millis(50);
/// Le direct doit gagner au moins cela d'aller-retour.
const GAIN: Duration = Duration::from_millis(2);
/// Le relais reprend s'il gagne cela, deux secondes de suite.
const RELAY_GAIN: Duration = Duration::from_millis(10);
/// Battements perdus sur les 64 derniers : au-delà, le direct perd trop.
const LOST_BEATS: usize = 8;

/// Ce que le canal attend de son bout du tunnel. Appelé sous le verrou du
/// canal : ne jamais rappeler le canal d'ici.
pub(crate) trait Ends: Send + Sync {
    /// Envoie par le relais, sur le flux de cette clé.
    fn relay(&self, key: u32, payload: &[u8]);
    /// Un paquet arrivé par le direct, à rendre à Kyber (ou à kyclient).
    fn deliver(&self, key: u32, payload: Bytes);
}

/// Pourquoi le canal s'est fermé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// Voulu : réglage coupé, accès retiré, session finie, l'autre bout.
    Asked,
    /// Le chemin s'est tu.
    Silent,
    /// Trop de pertes, ou le relais est redevenu meilleur.
    Worse,
}

/// Où va ce que ce bout envoie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Relay,
    Direct,
    /// Les deux, le temps de savoir.
    Doubt,
    Ended(Ended),
}

struct Kept {
    seq: u32,
    key: u32,
    at: Instant,
    payload: Bytes,
}

struct Beat {
    seq: u32,
    at: Instant,
    back: bool,
}

struct State {
    way: Way,
    doubt_since: Option<Instant>,
    epoch: u8,
    seq: u32,
    kept: VecDeque<Kept>,
    kept_bytes: usize,
    // Battements.
    engaged: bool,
    beat: u32,
    beats: VecDeque<Beat>,
    /// Départ du dernier battement confirmé.
    confirmed: Instant,
    /// Plus haut numéro de paquet reçu par le direct.
    received: u32,
    // Réception : l'époque ouverte, et ce qui attend sa marque.
    open_epoch: u8,
    marked: u8,
    held: Option<(u8, Vec<(u32, Bytes)>)>,
    // Échos : numéro → (direct, départ).
    echo: u32,
    echoes: HashMap<u32, (bool, Instant)>,
    rtts: [VecDeque<Duration>; 2],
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
    /// Le direct vaut-il mieux : plus court, sans perdre davantage.
    pub fn better(&self) -> bool {
        match (self.relay, self.direct) {
            (Some(r), Some(d)) => d + GAIN <= r && self.direct_lost <= self.relay_lost + 1,
            // Le relais ne rend rien, le direct si : c'est mieux.
            (None, Some(_)) => self.direct_lost <= MEASURES / 10,
            _ => false,
        }
    }
}

pub(crate) struct Link {
    conn: quinn::Connection,
    tx: MediaSender,
    ends: Arc<dyn Ends>,
    st: Mutex<State>,
    way: watch::Sender<Way>,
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

impl Link {
    pub fn new(conn: quinn::Connection, ends: Arc<dyn Ends>) -> Arc<Link> {
        let now = Instant::now();
        let link = Arc::new(Link {
            tx: MediaSender::quic(conn.clone()),
            conn: conn.clone(),
            ends,
            st: Mutex::new(State {
                way: Way::Relay,
                doubt_since: None,
                epoch: 0,
                seq: 0,
                kept: VecDeque::new(),
                kept_bytes: 0,
                engaged: false,
                beat: 0,
                beats: VecDeque::new(),
                confirmed: now,
                received: 0,
                open_epoch: 0,
                marked: 0,
                held: None,
                echo: 0,
                echoes: HashMap::new(),
                rtts: Default::default(),
            }),
            way: watch::channel(Way::Relay).0,
        });
        tokio::spawn(receive(link.clone(), MediaReceiver::quic(conn)));
        tokio::spawn(pulse(Arc::downgrade(&link)));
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

    /// Le direct sert, ou servait à l'instant : les flux n'attendent plus le relais.
    pub fn in_use(&self) -> bool {
        matches!(self.way(), Way::Direct | Way::Doubt)
    }

    fn set(&self, st: &mut State, way: Way) {
        if st.way != way && !matches!(st.way, Way::Ended(_)) {
            st.way = way;
            self.way.send_replace(way);
        }
    }

    /// Envoie un paquet ; vrai s'il doit (aussi) partir par le relais.
    pub fn send(&self, key: u32, payload: &[u8]) -> bool {
        let mut st = self.st.lock().unwrap();
        let doubt = match st.way {
            Way::Relay | Way::Ended(_) => return true,
            Way::Direct => false,
            Way::Doubt => true,
        };
        let seq = st.seq.wrapping_add(1);
        let mut d = BytesMut::with_capacity(13 + payload.len());
        put_varint(&mut d, u64::from(key));
        let head = d.len() + 5;
        d.put_u8(st.epoch);
        d.put_u32(seq);
        d.put_slice(payload);
        let d = d.freeze();
        match self.tx.send_datagram(d.clone(), payload.len()) {
            Sent::Datagram | Sent::Fallback => {
                st.seq = seq;
                if !doubt {
                    st.kept_bytes += payload.len();
                    st.kept.push_back(Kept { seq, key, at: Instant::now(), payload: d.slice(head..) });
                    trim(&mut st);
                }
                doubt
            }
            Sent::Dropped(DropReason::TooLarge | DropReason::Full | DropReason::Unsupported) => true,
            Sent::Dropped(DropReason::Closed) => {
                self.doubt(&mut st);
                true
            }
        }
    }

    /// Passe ses envois sur le direct, et marque la fin de ceux du relais.
    pub fn engage(&self) {
        let mut st = self.st.lock().unwrap();
        if st.way != Way::Relay {
            return;
        }
        st.epoch = st.epoch.wrapping_add(1).max(1);
        st.confirmed = Instant::now();
        st.beats.clear();
        st.engaged = true;
        self.set(&mut st, Way::Direct);
        // Deux fois : une marque perdue coûterait l'attente entière.
        for _ in 0..2 {
            self.ends.relay(SERVICE, &[MARK, st.epoch]);
        }
    }

    /// Revient au relais. Ce qui est en route sur le direct y arrive encore.
    pub fn disengage(&self) {
        let mut st = self.st.lock().unwrap();
        st.engaged = false;
        st.kept.clear();
        st.kept_bytes = 0;
        self.set(&mut st, Way::Relay);
    }

    /// Ferme le canal ; ce que ce bout envoie part par le relais.
    pub fn end(&self, why: Ended) {
        {
            let mut st = self.st.lock().unwrap();
            if matches!(st.way, Way::Ended(_)) {
                return;
            }
            st.engaged = false;
            st.kept.clear();
            st.kept_bytes = 0;
            self.release(&mut st);
            self.set(&mut st, Way::Ended(why));
        }
        self.conn.close(0u32.into(), b"");
    }

    /// Le chemin se tait : tout ce qui n'est pas confirmé repart par le relais.
    fn doubt(&self, st: &mut State) {
        if st.way != Way::Direct {
            return;
        }
        st.doubt_since = Some(Instant::now());
        self.set(st, Way::Doubt);
        let again = std::mem::take(&mut st.kept);
        st.kept_bytes = 0;
        let ends = self.ends.clone();
        if let Ok(rt) = tokio::runtime::Handle::try_current() {
            rt.spawn(async move {
                // Par petits paquets : un renvoi d'un bloc déborderait les files.
                for (i, k) in again.into_iter().enumerate() {
                    ends.relay(k.key, &k.payload);
                    if i % 48 == 47 {
                        tokio::time::sleep(Duration::from_millis(1)).await;
                    }
                }
            });
        }
    }

    // --- Réception ---

    fn on_direct(self: &Arc<Self>, key: u64, rest: Bytes) {
        let Ok(key) = u32::try_from(key) else { return };
        if key == SERVICE {
            return self.on_service(true, &rest);
        }
        if rest.len() < 5 {
            return;
        }
        let epoch = rest[0];
        let seq = u32::from_be_bytes(rest[1..5].try_into().expect("quatre octets"));
        let payload = rest.slice(5..);
        let mut st = self.st.lock().unwrap();
        if matches!(st.way, Way::Ended(_)) {
            return;
        }
        if seq.wrapping_sub(st.received) < u32::MAX / 2 {
            st.received = seq;
        }
        if newer(epoch, st.open_epoch) {
            if st.marked == epoch {
                self.open(&mut st, epoch);
            } else {
                match &mut st.held {
                    Some((e, held)) if *e == epoch => held.push((key, payload)),
                    _ => {
                        self.release(&mut st);
                        st.held = Some((epoch, vec![(key, payload)]));
                        let me = Arc::downgrade(self);
                        tokio::spawn(async move {
                            tokio::time::sleep(HOLD_MAX).await;
                            if let Some(me) = me.upgrade() {
                                let mut st = me.st.lock().unwrap();
                                if st.held.as_ref().is_some_and(|(e, _)| *e == epoch) {
                                    me.open(&mut st, epoch);
                                }
                            }
                        });
                    }
                }
                return;
            }
        }
        self.ends.deliver(key, payload);
    }

    fn open(&self, st: &mut State, epoch: u8) {
        st.open_epoch = epoch;
        self.release(st);
    }

    fn release(&self, st: &mut State) {
        if let Some((_, held)) = st.held.take() {
            for (key, p) in held {
                self.ends.deliver(key, p);
            }
        }
    }

    /// Un message du tunnel lui-même, par l'un des deux chemins.
    pub fn on_service(&self, direct: bool, p: &[u8]) {
        let number = |at: usize| p.get(at..at + 4).map(|b| u32::from_be_bytes(b.try_into().expect("quatre octets")));
        let Some(kind) = p.first() else { return };
        match *kind {
            MARK => {
                let Some(epoch) = p.get(1).copied() else { return };
                let mut st = self.st.lock().unwrap();
                if newer(epoch, st.open_epoch) {
                    st.marked = epoch;
                    if st.held.as_ref().is_some_and(|(e, _)| *e == epoch) {
                        self.open(&mut st, epoch);
                    }
                }
            }
            ECHO => {
                let mut back = p.get(..5).unwrap_or_default().to_vec();
                if let Some(k) = back.first_mut() {
                    *k = ECHO_BACK;
                    self.service(direct, &back);
                }
            }
            ECHO_BACK => {
                let Some(n) = number(1) else { return };
                let mut st = self.st.lock().unwrap();
                if let Some((way, at)) = st.echoes.remove(&n)
                    && way == direct
                {
                    let rtts = &mut st.rtts[usize::from(direct)];
                    rtts.push_back(at.elapsed());
                    if rtts.len() > MEASURES as usize {
                        rtts.pop_front();
                    }
                }
            }
            BEAT if direct => {
                let Some(n) = number(1) else { return };
                let mut back = [0u8; 9];
                back[0] = BEAT_BACK;
                back[1..5].copy_from_slice(&n.to_be_bytes());
                back[5..].copy_from_slice(&self.st.lock().unwrap().received.to_be_bytes());
                self.service(true, &back);
            }
            BEAT_BACK if direct => {
                let (Some(n), Some(received)) = (number(1), number(5)) else { return };
                let mut st = self.st.lock().unwrap();
                let Some(b) = st.beats.iter_mut().find(|b| b.seq == n) else { return };
                b.back = true;
                let at = b.at;
                st.confirmed = st.confirmed.max(at);
                while st.kept.front().is_some_and(|k| received.wrapping_sub(k.seq) < u32::MAX / 2) {
                    let k = st.kept.pop_front().expect("un paquet gardé");
                    st.kept_bytes -= k.payload.len();
                }
                if st.way == Way::Doubt && at.elapsed() < self.patience() {
                    st.doubt_since = None;
                    self.set(&mut st, Way::Direct);
                }
            }
            _ => {}
        }
    }

    fn service(&self, direct: bool, p: &[u8]) {
        if direct {
            let _ = self.tx.send(u64::from(SERVICE), p);
        } else {
            self.ends.relay(SERVICE, p);
        }
    }

    fn patience(&self) -> Duration {
        self.conn.rtt() + SILENCE
    }

    // --- Mesure ---

    fn echo(&self, direct: bool) {
        let mut st = self.st.lock().unwrap();
        st.echo = st.echo.wrapping_add(1);
        let n = st.echo;
        st.echoes.insert(n, (direct, Instant::now()));
        drop(st);
        let mut p = [0u8; 5];
        p[0] = ECHO;
        p[1..].copy_from_slice(&n.to_be_bytes());
        self.service(direct, &p);
    }

    /// Les mêmes échos par les deux chemins, une seconde et demie.
    pub async fn measure(&self) -> Measure {
        {
            let mut st = self.st.lock().unwrap();
            st.echoes.clear();
            st.rtts = Default::default();
        }
        let mut tick = tokio::time::interval(MEASURE_EVERY);
        for _ in 0..MEASURES {
            tick.tick().await;
            self.echo(false);
            self.echo(true);
        }
        // Le temps que les derniers reviennent, sans attendre les perdus.
        tokio::time::sleep(Duration::from_millis(300)).await;
        let st = self.st.lock().unwrap();
        let lost = |direct| st.echoes.values().filter(|(d, _)| *d == direct).count() as u32;
        Measure {
            relay: median(st.rtts[0].iter().copied()),
            direct: median(st.rtts[1].iter().copied()),
            relay_lost: lost(false),
            direct_lost: lost(true),
        }
    }

    /// L'aller-retour récent de chaque chemin.
    pub fn round_trips(&self) -> (Option<Duration>, Option<Duration>) {
        let st = self.st.lock().unwrap();
        let recent = |v: &VecDeque<Duration>| median(v.iter().rev().take(5).copied());
        (recent(&st.rtts[0]), recent(&st.rtts[1]))
    }

    /// Le relais est-il redevenu nettement meilleur ?
    fn relay_wins(&self) -> bool {
        matches!(self.round_trips(), (Some(r), Some(d)) if r + RELAY_GAIN < d)
    }

    /// Côté app, une fois par seconde : un écho par chemin ; vrai si le direct
    /// ne vaut plus la peine.
    pub async fn watch_quality(&self) {
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        let mut worse = 0;
        while !matches!(self.way(), Way::Ended(_)) {
            tick.tick().await;
            let lossy = {
                let mut st = self.st.lock().unwrap();
                let old = Instant::now() - self.patience();
                st.echoes.retain(|_, (_, at)| at.elapsed() < Duration::from_secs(5));
                st.beats.len() >= 64 && st.beats.iter().filter(|b| !b.back && b.at < old).count() >= LOST_BEATS
            };
            worse = if lossy || self.relay_wins() { worse + 1 } else { 0 };
            if worse > 2 && self.way() == Way::Direct {
                return;
            }
            self.echo(false);
            self.echo(true);
        }
    }

    /// Un battement, et le doute s'il le faut.
    fn beat(&self) {
        let mut st = self.st.lock().unwrap();
        if !st.engaged || matches!(st.way, Way::Ended(_)) {
            return;
        }
        st.beat = st.beat.wrapping_add(1);
        let (n, now) = (st.beat, Instant::now());
        st.beats.push_back(Beat { seq: n, at: now, back: false });
        if st.beats.len() > 64 {
            st.beats.pop_front();
        }
        trim(&mut st);
        if st.way == Way::Direct && st.confirmed.elapsed() > self.patience() {
            self.doubt(&mut st);
        }
        drop(st);
        let mut p = [0u8; 5];
        p[0] = BEAT;
        p[1..].copy_from_slice(&n.to_be_bytes());
        self.service(true, &p);
    }

    fn doubted_too_long(&self) -> bool {
        self.st.lock().unwrap().doubt_since.is_some_and(|t| t.elapsed() > DOUBT_MAX)
    }
}

fn trim(st: &mut State) {
    while st.kept.front().is_some_and(|k| st.kept_bytes > KEEP_BYTES || k.at.elapsed() > KEEP_FOR) {
        let k = st.kept.pop_front().expect("un paquet gardé");
        st.kept_bytes -= k.payload.len();
    }
}

async fn receive(link: Arc<Link>, mut rx: MediaReceiver) {
    while let Some((key, rest)) = rx.recv().await {
        link.on_direct(key, rest);
    }
    // La connexion est finie : fermée par l'autre, ou perdue.
    {
        let mut st = link.st.lock().unwrap();
        link.doubt(&mut st);
    }
    let asked = matches!(link.conn.close_reason(), Some(quinn::ConnectionError::ApplicationClosed(_) | quinn::ConnectionError::LocallyClosed));
    link.end(if asked { Ended::Asked } else { Ended::Silent });
}

async fn pulse(link: Weak<Link>) {
    let mut tick = tokio::time::interval(BEAT_EVERY);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tick.tick().await;
        let Some(link) = link.upgrade() else { return };
        if matches!(link.way(), Way::Ended(_)) {
            return;
        }
        if link.doubted_too_long() {
            return link.end(Ended::Silent);
        }
        link.beat();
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
        let ms = |n| Some(Duration::from_millis(n));
        let m = |relay, direct, relay_lost, direct_lost| Measure { relay, direct, relay_lost, direct_lost }.better();
        assert!(m(ms(40), ms(14), 0, 0));
        assert!(!m(ms(15), ms(14), 0, 0), "un gain qui ne se voit pas");
        assert!(!m(ms(40), ms(14), 0, 4), "plus court, mais il perd");
        assert!(!m(ms(40), None, 0, 30));
        assert!(m(None, ms(14), 30, 0), "le relais ne répond plus");
    }
}
