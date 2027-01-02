//! Le côté « manette » du protocole USB/IP (Documentation/usb/usbip_protocol.rst
//! de Linux) : l'ordinateur y dépose ses demandes USB, nous y répondons comme
//! la manette le ferait. Le tuyau est donné par l'appelant : une paire de
//! sockets locale sous Linux, jamais un port ouvert sur le réseau.
//!
//! Le son garde le rythme d'une vraie carte : chaque milliseconde demandée est
//! rendue une milliseconde plus tard, sur une horloge qui ne dérive pas.

use std::collections::{BTreeMap, VecDeque};
use std::io::{self, Read, Write};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::alarm::Alarm;
use crate::descriptors::*;

const CMD_SUBMIT: u32 = 1;
const CMD_UNLINK: u32 = 2;
const RET_SUBMIT: u32 = 3;
const RET_UNLINK: u32 = 4;
const HEADER: usize = 48;
/// Erreurs de Linux, attendues telles quelles par le protocole.
const EPIPE: i32 = -32;
const ECONNRESET: i32 = -104;

/// Bornes de ce que l'ordinateur peut demander : au-delà, ce n'est plus de
/// l'USB.
const MOST_BYTES: usize = 1 << 20;
const MOST_PACKETS: usize = 1024;
/// Retard du son encore rattrapé.
const CATCH_UP: Duration = Duration::from_millis(60);
const MILLISECOND: Duration = Duration::from_millis(1);

/// Quand rendre une demande de `packets` millisecondes, après celle qui finit à
/// `until`. Un retard (le nôtre ou celui de l'ordinateur) se rattrape : sinon
/// chaque accroc ralentirait le son pour de bon. Après une vraie pause,
/// l'horloge repart de maintenant.
fn due(until: Option<Instant>, now: Instant, packets: usize) -> Instant {
    until.filter(|at| *at + CATCH_UP > now).unwrap_or(now) + MILLISECOND * packets.max(1) as u32
}
/// Une milliseconde du micro : deux voies, 16 bits, 48 kHz.
const MICRO_BYTES: usize = 192;
/// Rapports d'entrée gardés quand l'ordinateur tarde à lire.
const WAITING_REPORTS: usize = 8;
/// Une vraie manette redit son état sans arrêt. Celle-ci ne le redit que si rien
/// ne bouge : Linux jette les premiers rapports le temps de l'accueillir, et un
/// jeu qui s'ouvre tard doit voir la touche déjà tenue.
const AGAIN: Duration = Duration::from_millis(50);

pub const INPUT_SIZE: usize = 64;

/// Ce que l'ordinateur donne à la manette.
#[derive(Debug, PartialEq, Eq)]
pub enum FromHost<'a> {
    /// Un rapport de sortie, son numéro d'abord.
    Output(&'a [u8]),
    /// Du son : 48 kHz, 16 bits, quatre voies.
    Sound(&'a [u8]),
    /// Le jeu a fermé la carte son.
    SoundClosed,
}

struct State {
    out: Box<dyn Write + Send>,
    /// Rapports de fonction (calibrage, adresse, micrologiciel), par numéro.
    features: BTreeMap<u8, Vec<u8>>,
    last: [u8; INPUT_SIZE],
    reports: VecDeque<[u8; INPUT_SIZE]>,
    /// Quand redire le dernier rapport ; rien avant le premier.
    again: Option<Instant>,
    /// Lectures de la manette en attente d'un rapport : numéro, taille.
    asking: VecDeque<(u32, usize)>,
    /// Réponses du son, à leur heure.
    timed: BTreeMap<(Instant, u32), Vec<u8>>,
    /// Jusqu'où va le son déjà demandé, par sens.
    until: [Option<Instant>; 2],
    /// Réglage choisi de chaque interface.
    settings: [u8; 4],
    configured: u8,
    /// Volume (1/256 dB) et sourdine que l'ordinateur règle, rendus tels
    /// quels : haut-parleur, micro.
    volumes: [i16; 2],
    mutes: [u8; 2],
    over: bool,
}

impl State {
    fn write(&mut self, packet: &[u8]) {
        if !self.over && self.out.write_all(packet).and_then(|()| self.out.flush()).is_err() {
            self.over = true;
        }
    }
}

struct Shared {
    state: Mutex<State>,
    due: Alarm,
}

/// La manette branchée. Le tuyau se ferme à part ([`Pad::run`] rend alors la
/// main).
#[derive(Clone)]
pub struct Pad(Arc<Shared>);

fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// Une réponse à `CMD_SUBMIT`.
fn answer(seq: u32, status: i32, length: usize, packets: u32, start: u32, payload: &[u8]) -> Vec<u8> {
    let mut r = Vec::with_capacity(HEADER + payload.len());
    for v in [RET_SUBMIT, seq, 0, 0, 0, status as u32, length as u32, start, packets, 0, 0, 0] {
        r.extend(v.to_be_bytes());
    }
    r.extend(payload);
    r
}

struct Submit {
    seq: u32,
    input: bool,
    endpoint: u32,
    length: usize,
    start: u32,
    packets: usize,
    raw_packets: u32,
    setup: [u8; 8],
}

impl Pad {
    pub fn new(out: Box<dyn Write + Send>, features: impl IntoIterator<Item = Vec<u8>>) -> Self {
        let features = features.into_iter().filter_map(|f| Some((*f.first()?, f))).collect();
        let mut last = [0; INPUT_SIZE];
        last[0] = 1;
        let state = State {
            out,
            features,
            last,
            reports: VecDeque::new(),
            again: None,
            asking: VecDeque::new(),
            timed: BTreeMap::new(),
            until: [None; 2],
            settings: [0; 4],
            configured: 0,
            volumes: [0; 2],
            mutes: [0; 2],
            over: false,
        };
        let pad = Pad(Arc::new(Shared { state: Mutex::new(state), due: Alarm::new() }));
        let timer = pad.clone();
        std::thread::spawn(move || timer.keep_time());
        pad
    }

    /// Un rapport d'entrée, son numéro d'abord.
    pub fn report(&self, report: &[u8; INPUT_SIZE]) {
        let mut s = self.0.state.lock().unwrap();
        s.last = *report;
        if s.again.replace(Instant::now() + AGAIN).is_none() {
            self.0.due.ring();
        }
        match s.asking.pop_front() {
            Some((seq, length)) => {
                let n = length.min(INPUT_SIZE);
                s.write(&answer(seq, 0, n, 0, 0, &report[..n]));
            }
            None => {
                if s.reports.len() == WAITING_REPORTS {
                    s.reports.pop_front();
                }
                s.reports.push_back(*report);
            }
        }
    }

    /// Les réponses du son, à leur heure, et la manette qui se répète.
    fn keep_time(&self) {
        Alarm::hurry();
        loop {
            let next = {
                let mut s = self.0.state.lock().unwrap();
                while let Some(key) = s.timed.keys().next().copied().filter(|key| key.0 <= Instant::now()) {
                    if let Some(packet) = s.timed.remove(&key) {
                        s.write(&packet);
                    }
                }
                if s.again.is_some_and(|at| at <= Instant::now()) {
                    s.again = Some(Instant::now() + AGAIN);
                    if let Some((seq, length)) = s.asking.pop_front() {
                        let n = length.min(INPUT_SIZE);
                        let packet = answer(seq, 0, n, 0, 0, &s.last[..n]);
                        s.write(&packet);
                    }
                }
                if s.over {
                    return;
                }
                s.timed.keys().next().map(|key| key.0).into_iter().chain(s.again).min()
            };
            self.0.due.wait(next);
        }
    }

    /// Répond à l'ordinateur jusqu'à ce que le tuyau se ferme. `Err` : autre
    /// chose que de l'USB y est passé.
    pub fn run(&self, mut from: impl Read, on_host: &mut dyn FnMut(FromHost<'_>)) -> io::Result<()> {
        let result = self.serve(&mut from, on_host);
        on_host(FromHost::SoundClosed);
        self.0.state.lock().unwrap().over = true;
        self.0.due.ring();
        match result {
            Err(e) if matches!(e.kind(), io::ErrorKind::UnexpectedEof | io::ErrorKind::ConnectionReset | io::ErrorKind::BrokenPipe) => Ok(()),
            other => other,
        }
    }

    fn serve(&self, from: &mut impl Read, on_host: &mut dyn FnMut(FromHost<'_>)) -> io::Result<()> {
        let wrong = || io::Error::from(io::ErrorKind::InvalidData);
        loop {
            let mut h = [0u8; HEADER];
            from.read_exact(&mut h)?;
            let seq = be32(&h, 4);
            match be32(&h, 0) {
                CMD_UNLINK => self.unlink(seq, be32(&h, 20)),
                CMD_SUBMIT => {
                    let raw_packets = be32(&h, 32);
                    let (length, endpoint) = (be32(&h, 24) as usize, be32(&h, 16));
                    let sound = matches!(endpoint, EP_SOUND | EP_MICRO);
                    // Hors du son, le nombre de paquets ne veut rien dire (0 ou -1).
                    let packets = if sound { raw_packets as usize } else { 0 };
                    if length > MOST_BYTES || packets > MOST_PACKETS {
                        return Err(wrong());
                    }
                    let submit = Submit {
                        seq,
                        input: be32(&h, 12) == 1,
                        endpoint,
                        length,
                        start: be32(&h, 28),
                        packets,
                        raw_packets,
                        setup: h[40..48].try_into().unwrap(),
                    };
                    let mut data = vec![0u8; if submit.input { 0 } else { length }];
                    from.read_exact(&mut data)?;
                    let mut places = vec![0u8; packets * 16];
                    from.read_exact(&mut places)?;
                    self.submitted(&submit, &data, &places, on_host);
                }
                _ => return Err(wrong()),
            }
        }
    }

    fn submitted(&self, u: &Submit, data: &[u8], places: &[u8], on_host: &mut dyn FnMut(FromHost<'_>)) {
        let plain = |status: i32, length: usize, payload: &[u8]| answer(u.seq, status, length, u.raw_packets, u.start, payload);
        match (u.endpoint, u.input) {
            (0, _) => {
                let done = self.0.state.lock().unwrap().control(&u.setup, data, on_host);
                let reply = match done {
                    Some(back) if u.input => {
                        let n = back.len().min(u.length);
                        plain(0, n, &back[..n])
                    }
                    Some(_) => plain(0, data.len(), &[]),
                    None => plain(EPIPE, 0, &[]),
                };
                self.0.state.lock().unwrap().write(&reply);
            }
            (EP_INPUT, true) => {
                let mut s = self.0.state.lock().unwrap();
                match s.reports.pop_front() {
                    Some(report) => {
                        let n = u.length.min(INPUT_SIZE);
                        s.write(&plain(0, n, &report[..n]));
                    }
                    None => s.asking.push_back((u.seq, u.length)),
                }
            }
            (EP_OUTPUT, false) => {
                self.0.state.lock().unwrap().write(&plain(0, data.len(), &[]));
                on_host(FromHost::Output(data));
            }
            (EP_SOUND, false) => {
                // Les paquets se suivent dans le tampon : lus à leur place, sans
                // jamais en sortir.
                let mut pcm = Vec::with_capacity(data.len());
                let mut back = places.to_vec();
                for place in back.chunks_exact_mut(16) {
                    let (offset, length) = (be32(place, 0) as usize, be32(place, 4) as usize);
                    if let Some(part) = data.get(offset..offset.saturating_add(length)) {
                        pcm.extend_from_slice(part);
                    }
                    place.copy_within(4..8, 8);
                    place[12..16].fill(0);
                }
                self.later(u, 0, plain(0, data.len(), &back));
                on_host(FromHost::Sound(&pcm));
            }
            (EP_MICRO, true) => {
                // Un micro muet : KyberNow porte déjà celui de l'appareil.
                let mut back = places.to_vec();
                let mut total = 0;
                for place in back.chunks_exact_mut(16) {
                    let n = (be32(place, 4) as usize).min(MICRO_BYTES);
                    place[8..12].copy_from_slice(&(n as u32).to_be_bytes());
                    place[12..16].fill(0);
                    total += n;
                }
                let mut payload = vec![0u8; total];
                payload.extend(back);
                self.later(u, 1, plain(0, total, &payload));
            }
            _ => self.0.state.lock().unwrap().write(&plain(EPIPE, 0, &[])),
        }
    }

    fn later(&self, u: &Submit, direction: usize, reply: Vec<u8>) {
        let mut s = self.0.state.lock().unwrap();
        let at = due(s.until[direction], Instant::now(), u.packets);
        s.until[direction] = Some(at);
        s.timed.insert((at, u.seq), reply);
        drop(s);
        self.0.due.ring();
    }

    /// L'ordinateur reprend une demande : rendue si elle attend encore.
    fn unlink(&self, seq: u32, victim: u32) {
        let mut s = self.0.state.lock().unwrap();
        let before = s.asking.len() + s.timed.len();
        s.asking.retain(|(asked, _)| *asked != victim);
        s.timed.retain(|(_, asked), _| *asked != victim);
        let status = if s.asking.len() + s.timed.len() < before { ECONNRESET } else { 0 };
        let mut r = Vec::with_capacity(HEADER);
        for v in [RET_UNLINK, seq, 0, 0, 0, status as u32, 0, 0, 0, 0, 0, 0] {
            r.extend(v.to_be_bytes());
        }
        s.write(&r);
    }
}

/// La poignée de main qui précède : l'ordinateur demande un périphérique par
/// son nom (`OP_REQ_IMPORT`), nous le décrivons. Le pilote de Windows la fait
/// lui-même ; sous Linux, le noyau reçoit un tuyau déjà prêt. `name` est tiré au
/// sort à chaque branchement : qui ne le connaît pas n'a rien.
pub fn introduce(pipe: &mut (impl Read + Write), name: &str) -> io::Result<()> {
    const VERSION: u16 = 0x0111;
    let mut ask = [0u8; 8 + 32];
    pipe.read_exact(&mut ask)?;
    let asked = ask[8..].split(|b| *b == 0).next().unwrap_or_default();
    let known = ask[..4] == [0x01, 0x11, 0x80, 0x03] && asked == name.as_bytes();
    let mut r = Vec::with_capacity(8 + 312);
    r.extend(VERSION.to_be_bytes());
    r.extend(0x0003u16.to_be_bytes());
    r.extend(u32::from(!known).to_be_bytes());
    if known {
        let text = |t: &str, size: usize| t.bytes().chain(std::iter::repeat(0)).take(size).collect::<Vec<u8>>();
        r.extend(text("/kybernow/dualsense", 256));
        r.extend(text(name, 32));
        // Bus, appareil, vitesse : 480 Mbit/s, comme une vraie.
        for v in [1u32, 1, 3] {
            r.extend(v.to_be_bytes());
        }
        let number = |at: usize| u16::from_le_bytes([DEVICE[at], DEVICE[at + 1]]).to_be_bytes();
        for at in [8, 10, 12] {
            r.extend(number(at));
        }
        r.extend([0, 0, 0, 0, 1, CONFIGURATION[4]]);
    }
    pipe.write_all(&r)?;
    pipe.flush()?;
    if known { Ok(()) } else { Err(io::ErrorKind::PermissionDenied.into()) }
}

fn string(index: u8) -> Option<Vec<u8>> {
    let body: Vec<u8> = match index {
        0 => vec![0x09, 0x04],
        n => STRINGS.get(usize::from(n) - 1)?.encode_utf16().flat_map(u16::to_le_bytes).collect(),
    };
    Some([&[body.len() as u8 + 2, 0x03][..], &body].concat())
}

impl State {
    /// Une demande de commande (point 0). `None` : refusée, comme la manette le
    /// ferait.
    fn control(&mut self, setup: &[u8; 8], data: &[u8], on_host: &mut dyn FnMut(FromHost<'_>)) -> Option<Vec<u8>> {
        let [kind, request, low, high, index, entity, ..] = *setup;
        let done = Some(vec![]);
        match (kind, request) {
            // Demandes ordinaires.
            (0x80, 0x06) => match high {
                1 => Some(DEVICE.to_vec()),
                2 => Some(CONFIGURATION.to_vec()),
                3 => string(low),
                6 => Some(QUALIFIER.to_vec()),
                7 => {
                    let mut other = CONFIGURATION.to_vec();
                    other[1] = 7;
                    Some(other)
                }
                _ => None,
            },
            (0x81, 0x06) if index == HID => match high {
                0x22 => Some(REPORT.to_vec()),
                0x21 => CONFIGURATION.windows(9).find(|w| w[..2] == [9, 0x21]).map(<[u8]>::to_vec),
                _ => None,
            },
            (0x80, 0x00) => Some(vec![1, 0]),
            (0x81 | 0x82, 0x00) => Some(vec![0, 0]),
            (0x80, 0x08) => Some(vec![self.configured]),
            (0x81, 0x0a) => Some(vec![*self.settings.get(usize::from(index))?]),
            (0x00, 0x09) => {
                self.configured = low;
                self.settings = [0; 4];
                done
            }
            (0x01, 0x0b) => {
                let most = u8::from(matches!(index, AUDIO_OUT | AUDIO_IN));
                let setting = self.settings.get_mut(usize::from(index)).filter(|_| low <= most)?;
                let was = std::mem::replace(setting, low);
                if index == AUDIO_OUT && was == 1 && low == 0 {
                    on_host(FromHost::SoundClosed);
                }
                done
            }
            (0x00..=0x02, 0x01 | 0x03) => done,
            // Le son : sourdine (1) et volume (2) du haut-parleur (unité 2) et
            // du micro (unité 5), dans les bornes d'une vraie.
            (0x21 | 0xa1, _) if index == AUDIO_CONTROL => {
                let unit = match entity {
                    2 => 0,
                    5 => 1,
                    _ => return None,
                };
                let level = |db: i16| Some((db * 256).to_le_bytes().to_vec());
                match (request, high) {
                    (0x01, 1) => self.mutes[unit] = *data.first()?,
                    (0x01, 2) => self.volumes[unit] = i16::from_le_bytes([*data.first()?, *data.get(1)?]),
                    (0x81, 1) => return Some(vec![self.mutes[unit]]),
                    (0x81, 2) => return Some(self.volumes[unit].to_le_bytes().to_vec()),
                    (0x82, 2) => return level([-100, 0][unit]),
                    (0x83, 2) => return level([0, 48][unit]),
                    (0x84, 2) => return level(1),
                    _ => return None,
                }
                done
            }
            // Fréquence : il n'y en a qu'une.
            (0x22, 0x01) => done,
            (0xa2, 0x81) => Some(vec![0x80, 0xbb, 0x00]),
            // La manette : rapports lus et écrits par le point 0.
            (0xa1, 0x01) if index == HID => match high {
                1 => Some(self.last.to_vec()),
                3 => self.features.get(&low).cloned(),
                _ => None,
            },
            (0x21, 0x09) if index == HID => {
                if high == 2 {
                    on_host(FromHost::Output(data));
                }
                done
            }
            (0x21, 0x0a | 0x0b) if index == HID => done,
            (0xa1, 0x02) if index == HID => Some(vec![0]),
            (0xa1, 0x03) if index == HID => Some(vec![1]),
            _ => None,
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::net::UnixStream;
    use std::sync::mpsc;

    /// Le noyau, joué par l'essai.
    struct Kernel {
        pipe: UnixStream,
        pad: Pad,
        told: mpsc::Receiver<(u8, Vec<u8>)>,
        seq: u32,
    }

    struct Reply {
        seq: u32,
        status: i32,
        length: usize,
        packets: u32,
        command: u32,
    }

    impl Kernel {
        fn new() -> Self {
            let (pipe, device) = UnixStream::pair().unwrap();
            pipe.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let pad = Pad::new(Box::new(device.try_clone().unwrap()), [vec![5u8; 41], vec![9u8; 20]]);
            let (tx, told) = mpsc::channel();
            let server = pad.clone();
            std::thread::spawn(move || {
                server.run(device, &mut |f| {
                    let _ = tx.send(match f {
                        FromHost::Output(d) => (0, d.to_vec()),
                        FromHost::Sound(d) => (1, d.to_vec()),
                        FromHost::SoundClosed => (2, vec![]),
                    });
                })
            });
            Kernel { pipe, pad, told, seq: 0 }
        }

        fn submit(&mut self, endpoint: u32, input: bool, length: usize, setup: [u8; 8], data: &[u8], packets: &[usize]) -> u32 {
            self.seq += 1;
            let mut p = Vec::new();
            for v in [CMD_SUBMIT, self.seq, 1, u32::from(input), endpoint, 0, length as u32, 0, packets.len() as u32, 4] {
                p.extend(v.to_be_bytes());
            }
            p.extend(setup);
            p.extend(data);
            let mut at = 0;
            for &n in packets {
                for v in [at as u32, n as u32, 0, 0] {
                    p.extend(v.to_be_bytes());
                }
                at += n;
            }
            self.pipe.write_all(&p).unwrap();
            self.seq
        }

        fn header(&mut self) -> Reply {
            let mut h = [0u8; HEADER];
            self.pipe.read_exact(&mut h).unwrap();
            Reply { command: be32(&h, 0), seq: be32(&h, 4), status: be32(&h, 20) as i32, length: be32(&h, 24) as usize, packets: be32(&h, 32) }
        }

        fn bytes(&mut self, n: usize) -> Vec<u8> {
            let mut b = vec![0; n];
            self.pipe.read_exact(&mut b).unwrap();
            b
        }

        fn ask(&mut self, setup: [u8; 8]) -> Option<Vec<u8>> {
            let length = usize::from(u16::from_le_bytes([setup[6], setup[7]]));
            let seq = self.submit(0, true, length, setup, &[], &[]);
            let r = self.header();
            assert_eq!((r.command, r.seq), (RET_SUBMIT, seq));
            (r.status == 0).then(|| self.bytes(r.length))
        }
    }

    #[test]
    fn descriptors_hold_together() {
        let mut at = 0;
        let (mut interfaces, mut control) = (vec![], 0);
        while at < CONFIGURATION.len() {
            let d = &CONFIGURATION[at..];
            assert!(d[0] >= 2 && at + usize::from(d[0]) <= CONFIGURATION.len(), "à {at}");
            if d[1] == 4 {
                interfaces.push((d[2], d[3], d[4]));
            }
            if interfaces.len() == 1 && d[1] == 0x24 {
                control += usize::from(d[0]);
            }
            at += usize::from(d[0]);
        }
        assert_eq!(interfaces, [(0, 0, 0), (1, 0, 0), (1, 1, 1), (2, 0, 0), (2, 1, 1), (3, 0, 2)]);
        assert_eq!(control, 73, "wTotalLength de la commande du son");
        assert_eq!(usize::from(u16::from_le_bytes([CONFIGURATION[2], CONFIGURATION[3]])), CONFIGURATION.len());
    }

    #[test]
    fn the_kernel_meets_the_gamepad() {
        let mut k = Kernel::new();
        assert_eq!(k.ask([0x80, 6, 0, 1, 0, 0, 18, 0]).unwrap(), DEVICE);
        assert_eq!(k.ask([0x80, 6, 0, 2, 0, 0, 9, 0]).unwrap(), CONFIGURATION[..9], "d'abord le début");
        assert_eq!(k.ask([0x80, 6, 0, 2, 0, 0, 227, 0]).unwrap(), CONFIGURATION);
        let name = k.ask([0x80, 6, 2, 3, 9, 4, 255, 0]).unwrap();
        assert_eq!((usize::from(name[0]), name[2]), (name.len(), b'D'));
        assert_eq!(k.ask([0x80, 6, 9, 3, 9, 4, 255, 0]), None, "pas de chaîne 9");
        assert_eq!(k.ask([0x80, 6, 0, 15, 0, 0, 5, 0]), None, "pas d'USB 3");
        assert_eq!(k.ask([0x81, 6, 0, 0x22, 3, 0, 0x11, 1]).unwrap(), REPORT);
        assert_eq!(k.ask([0xa1, 1, 9, 3, 3, 0, 20, 0]).unwrap(), [9; 20], "rapport de fonction 0x09");
        assert_eq!(k.ask([0xa1, 1, 0x80, 3, 3, 0, 64, 0]), None);
        // Volume du haut-parleur : bornes, puis celui que l'ordinateur choisit.
        assert_eq!(k.ask([0xa1, 0x82, 0, 2, 0, 2, 2, 0]).unwrap(), (-25_600i16).to_le_bytes());
        k.submit(0, false, 2, [0x21, 1, 0, 2, 0, 2, 2, 0], &(-2_560i16).to_le_bytes(), &[]);
        assert_eq!(k.header().status, 0);
        assert_eq!(k.ask([0xa1, 0x81, 0, 2, 0, 2, 2, 0]).unwrap(), (-2_560i16).to_le_bytes());
    }

    #[test]
    fn reports_both_ways() {
        let mut k = Kernel::new();
        let asked = k.submit(EP_INPUT, true, 64, [0; 8], &[], &[]);
        let mut report = [0u8; 64];
        (report[0], report[8]) = (1, 0x28);
        // La demande attend un rapport ; la suivante en trouve un tout prêt.
        while k.pad.0.state.lock().unwrap().asking.is_empty() {
            std::thread::yield_now();
        }
        k.pad.report(&report);
        let r = k.header();
        assert_eq!((r.seq, r.status, r.length), (asked, 0, 64));
        assert_eq!(k.bytes(64), report);
        report[8] = 8;
        k.pad.report(&report);
        k.submit(EP_INPUT, true, 64, [0; 8], &[], &[]);
        k.header();
        assert_eq!(k.bytes(64)[8], 8);
        let seq = k.submit(EP_OUTPUT, false, 3, [0; 8], &[2, 3, 4], &[]);
        assert_eq!(k.header().seq, seq);
        assert_eq!(k.told.recv().unwrap(), (0, vec![2, 3, 4]));
        // Rien de nouveau : la manette redit ce qu'elle tient.
        k.submit(EP_INPUT, true, 64, [0; 8], &[], &[]);
        assert_eq!(k.header().length, 64);
        assert_eq!(k.bytes(64)[8], 8);
        // Une lecture reprise avant tout rapport, puis une déjà rendue.
        k.pad.0.state.lock().unwrap().again = None;
        let asked = k.submit(EP_INPUT, true, 64, [0; 8], &[], &[]);
        for (victim, status) in [(asked, ECONNRESET), (asked, 0)] {
            let mut p = Vec::new();
            for v in [CMD_UNLINK, 900, 1, 0, 0, victim, 0, 0, 0, 0, 0, 0] {
                p.extend(v.to_be_bytes());
            }
            k.pipe.write_all(&p).unwrap();
            let r = k.header();
            assert_eq!((r.command, r.seq, r.status), (RET_UNLINK, 900, status));
        }
    }

    /// Le son arrive tout de suite, et se rend au rythme d'une vraie carte.
    #[test]
    fn sound_at_its_own_pace() {
        let mut k = Kernel::new();
        k.submit(0, false, 0, [1, 11, 1, 0, 1, 0, 0, 0], &[], &[]);
        assert_eq!(k.header().status, 0);
        let begin = Instant::now();
        let pcm: Vec<u8> = (0..3_840u32).map(|i| i as u8).collect();
        for _ in 0..10 {
            k.submit(EP_SOUND, false, pcm.len(), [0; 8], &pcm, &[384; 10]);
        }
        assert_eq!(k.told.recv().unwrap(), (1, pcm.clone()));
        for n in 0..10u32 {
            let r = k.header();
            assert_eq!((r.seq, r.status, r.length, r.packets), (2 + n, 0, 3_840, 10));
            let places = k.bytes(160);
            assert_eq!((be32(&places, 16), be32(&places, 20), be32(&places, 24), be32(&places, 28)), (384, 384, 384, 0));
        }
        let took = begin.elapsed();
        assert!(took >= Duration::from_millis(99) && took < Duration::from_secs(5), "{took:?} pour 100 ms");
        // Le micro : muet, au même rythme.
        k.submit(EP_MICRO, true, 196 * 5, [0; 8], &[], &[196; 5]);
        let r = k.header();
        assert_eq!((r.length, r.packets), (960, 5));
        assert_eq!(k.bytes(960), [0; 960]);
        assert_eq!(be32(&k.bytes(80), 8), 192);
        // Le jeu ferme la carte son.
        k.submit(0, false, 0, [1, 11, 0, 0, 1, 0, 0, 0], &[], &[]);
        k.header();
        assert_eq!(k.told.iter().find(|t| t.0 != 1).unwrap(), (2, vec![]));
    }

    #[test]
    fn only_who_knows_its_name() {
        for (asked, known) in [("kn-4f2a", true), ("1-1", false)] {
            let (mut pipe, mut device) = UnixStream::pair().unwrap();
            let answering = std::thread::spawn(move || introduce(&mut device, "kn-4f2a"));
            let mut ask = vec![0x01, 0x11, 0x80, 0x03, 0, 0, 0, 0];
            ask.extend(asked.bytes());
            ask.resize(40, 0);
            pipe.write_all(&ask).unwrap();
            let mut r = vec![];
            pipe.read_to_end(&mut r).unwrap();
            assert_eq!(answering.join().unwrap().is_ok(), known);
            assert_eq!(r.len(), if known { 320 } else { 8 });
            assert_eq!(r[..8], [0x01, 0x11, 0, 3, 0, 0, 0, u8::from(!known)]);
            if known {
                assert_eq!(&r[8 + 256..8 + 263], b"kn-4f2a");
                assert_eq!(r[8 + 296..8 + 306], [0, 0, 0, 3, 0x05, 0x4c, 0x0c, 0xe6, 0x01, 0x00]);
                assert_eq!(r[319], 4, "interfaces");
            }
        }
    }

    /// Un accroc de 30 ms ne ralentit pas la suite ; après une vraie pause,
    /// rien ne se rattrape. Compté sans attendre : l'ordinateur qui essaie
    /// peut être chargé.
    #[test]
    fn a_hiccup_is_made_up_for() {
        let begin = Instant::now();
        let ms = Duration::from_millis;
        let play = |pause: Duration| {
            let (mut now, mut until) = (begin, None);
            for n in 0..20 {
                let at = due(until, now, 10);
                until = Some(at);
                now = now.max(at) + if n == 5 { pause } else { Duration::ZERO };
            }
            until.unwrap() - begin
        };
        assert_eq!(play(ms(0)), ms(200));
        assert_eq!(play(ms(30)), ms(200));
        assert_eq!(play(ms(100)), ms(300));
    }

    #[test]
    fn nonsense_closes_the_pipe() {
        for (packets, length) in [(5_000u32, 10u32), (1, u32::MAX)] {
            let (mut pipe, device) = UnixStream::pair().unwrap();
            let pad = Pad::new(Box::new(io::sink()), []);
            let mut p = Vec::new();
            for v in [CMD_SUBMIT, 1, 1, 1, EP_SOUND, 0, length, 0, packets, 4, 0, 0] {
                p.extend(v.to_be_bytes());
            }
            pipe.write_all(&p).unwrap();
            assert!(pad.run(device, &mut |_| {}).is_err());
        }
        // Un paquet de son qui sort du tampon est ignoré, pas lu.
        let mut k = Kernel::new();
        k.seq = 1;
        let mut p = Vec::new();
        for v in [CMD_SUBMIT, 1, 1, 0, EP_SOUND, 0, 8, 0, 1, 4, 0, 0] {
            p.extend(v.to_be_bytes());
        }
        p.extend([0u8; 8]);
        for v in [u32::MAX, 8, 0, 0] {
            p.extend(v.to_be_bytes());
        }
        k.pipe.write_all(&p).unwrap();
        assert_eq!(k.told.recv().unwrap(), (1, vec![]));
    }
}
