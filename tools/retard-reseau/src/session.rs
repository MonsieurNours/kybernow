//! Une session : la Station encode, envoie image, son et contrôle ; l'app
//! remet les images dans l'ordre, dit ses pertes et baisse le débit.
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet, VecDeque};
use std::net::SocketAddr;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::{Bytes, BytesMut};
use quinn_proto::*;

use crate::adaptive::{AdaptiveBitrate, TargetBitrate, TargetReason};
use crate::encoder::{Encoder, Frame};
use crate::outcome::{Outcome, percentile, stops};
use crate::congestion::FlooredConfig;
use crate::flow::Flow;
use crate::latency::{Feedback, Second};
use crate::network::{Net, Path, Rng};
use crate::picture_queue::{FrameInfo, Gate, LIMIT, Needs, PictureQueue, PictureSkip, Room, Told};
use crate::tcp::Tcp;
use crate::repair::{LossWindow, RepairPolicy, protected_loss};

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Before,
    Short,
    QueueOnly,
    After,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Before => "avant",
            Self::Short => "court",
            Self::QueueOnly => "file",
            Self::After => "après",
        }
    }
    fn bounded(self) -> bool {
        matches!(self, Self::QueueOnly | Self::After)
    }
}

#[derive(Clone, Copy)]
pub struct Plan {
    pub net: Net,
    pub mbit: f64,
    pub fps: f64,
    pub key_weight: f64,
    pub invalidates: bool,
    pub all_alone: bool,
    /// L'encodeur numérote ses images (HEVC, H.264) ; l'AV1 non.
    pub marked: bool,
    pub auto: bool,
    pub neighbour: bool,
    /// Un envoi de fichiers en TCP ([`Tcp`]), commencé avant la session.
    /// Ce qu'il garde de sa fenêtre à une perte (0 : pas d'envoi).
    pub tcp: f64,
    pub seconds: f64,
    /// L'écran ne bouge presque pas pendant ce temps (s), puis bouge autant.
    pub calm: f64,
    pub trace: bool,
}

/// Une liaison : l'app et la Station, ou le voisin et son serveur.
struct Link {
    app: Endpoint,
    station: Endpoint,
    app_conn: Option<(ConnectionHandle, Connection)>,
    station_conn: Option<(ConnectionHandle, Connection)>,
    app_addr: SocketAddr,
    station_addr: SocketAddr,
    up: bool,
    stream: Option<StreamId>,
}

impl Link {
    fn side(&mut self, down: bool) -> Option<&mut (ConnectionHandle, Connection)> {
        if down { self.station_conn.as_mut() } else { self.app_conn.as_mut() }
    }
}

enum Event2 {
    Packet { link: usize, down: bool, data: BytesMut },
    Encode,
    Sound,
    Control,
    Report,
    ReportArrives(u32, u32),
    RepairAsked(Option<u64>),
    Bitrate(f64),
    Second,
}

const IMAGE: u8 = 0;
const SOUND: u8 = 1;
const HEADER: usize = 30;
/// Ce que l'app attend une image manquante.
const WAIT: Duration = Duration::from_millis(8);
/// Contrôle : un message de 60 octets toutes les 100 ms.
const CONTROL: usize = 60;

struct Picture {
    id: u64,
    captured: Instant,
    symbols: u16,
    got: HashSet<u16>,
    complete: Option<Instant>,
    needs: Needs,
}

pub fn run(mode: Mode, plan: Plan, seed: u64) -> Outcome {
    let start = Instant::now();
    let flow = Arc::new(Flow::default());
    let mut links = links(mode, plan, start, &flow);
    let mut path = Path::new(plan.net, start, seed);
    let mut rng = Rng::new(seed + 1000);
    let one_way = Duration::from_secs_f64(plan.net.rtt_ms / 2000.0);
    let every = Duration::from_secs_f64(1.0 / plan.fps);

    let mut agenda: BinaryHeap<Reverse<(Instant, u64)>> = BinaryHeap::new();
    let mut events: HashMap<u64, Event2> = HashMap::new();
    let mut n = 0u64;
    macro_rules! plan_at {
        ($at:expr, $event:expr) => {{
            n += 1;
            agenda.push(Reverse(($at, n)));
            events.insert(n, $event);
        }};
    }
    let half = Duration::from_millis(500);
    plan_at!(start + half, Event2::Encode);
    plan_at!(start + half, Event2::Sound);
    plan_at!(start + half, Event2::Control);
    plan_at!(start + half, Event2::Report);
    plan_at!(start + 2 * half, Event2::Second);

    // Station.
    let mut encoder = Encoder::new(plan.invalidates, plan.all_alone, plan.key_weight);
    let mut bitrate = plan.mbit * 1e6;
    let (mut image, mut seq, mut number) = (0u64, 0u32, 0u32);
    let mut repair = RepairPolicy::legacy();
    let mut losses = LossWindow::default();
    let mut captures: HashMap<u64, (Instant, Needs)> = HashMap::new();
    let mut queue = PictureQueue::new(LIMIT);
    let mut gate = Gate::default();
    // Les numéros des datagrammes, et ceux laissés pour les images sautées.
    let (mut told, mut numbered, mut left_out, mut alone) = (Told::default(), 0u32, 0u32, false);
    let mut left_out_seen = 0;
    let woken = Arc::new(std::sync::atomic::AtomicBool::new(false));
    if mode.bounded() {
        let woken = woken.clone();
        flow.set_waker(move || woken.store(true, Relaxed));
    }
    let mut look_again: Option<Instant> = None;
    let mut pushed = false;
    let mut room_when_empty = 0usize;
    let mut control_sent: VecDeque<Instant> = VecDeque::new();
    let mut sound_sent: Vec<Instant> = vec![];

    // App.
    let mut adaptive = AdaptiveBitrate::new();
    let need = (plan.mbit * 1e6) as u32;
    let mut pictures: BTreeMap<u32, Picture> = BTreeMap::new();
    let mut next = 0u32;
    let mut missing: Option<Instant> = None;
    // Dernière image décodée, et si rien ne manque depuis.
    let (mut decoded, mut seen): (Option<u64>, Option<u64>) = (None, None);
    let mut shown: Vec<(Instant, Duration)> = vec![];
    let mut shown_before = 0;
    let (mut high, mut high_i, mut got_i) = (0u32, 0u32, 0u32);
    let (mut s_bytes, mut s_datagrams, mut s_lost, mut s_holes) = (0u64, 0u64, 0u64, 0u32);
    let mut control_bytes = 0usize;

    // Mesures, après cinq secondes.
    let from = start + Duration::from_secs(5);
    let end = start + Duration::from_secs_f64(plan.seconds);
    let (mut received, mut bulk) = (0u64, 0u64);
    let (mut asked, mut sound, mut control) = (vec![], vec![], vec![]);
    let mut sound_at = vec![];
    let (mut skipped_before, mut keys_before) = (0, 0);

    let mut tcp = (plan.tcp > 0.0).then(|| Tcp::new(start, plan.tcp));
    let mut tcp_before = None;
    let mut now = start;
    let mut buf = Vec::with_capacity(1 << 16);
    while now < end {
        // La file de l'image donne à quinn ce qu'il peut prendre.
        if mode.bounded()
            && links[0].up
            && !queue.is_empty()
            && (pushed || woken.load(Relaxed) || look_again.is_some_and(|t| t <= now))
        {
            let by_wake = woken.swap(false, Relaxed) || look_again.is_some_and(|t| t <= now);
            pushed = false;
            let (waits, skips) =
                hand_over(&mut links[0], &mut queue, &mut gate, &flow, room_when_empty, now, now - start, by_wake);
            look_again = waits.then_some(now + Duration::from_millis(20));
            for skip in skips {
                encoder.ask(now, skip.last_pts);
            }
        }

        if let Some(tcp) = &mut tcp {
            tcp.run(now, &mut path, one_way);
            if now > from {
                tcp_before.get_or_insert(tcp.received);
            }
        }

        // Ce que les connexions envoient.
        let mut blocked: Option<Instant> = None;
        for i in 0..links.len() {
            for down in [false, true] {
                loop {
                    let link = &mut links[i];
                    let Some((handle, conn)) = (if down { link.station_conn.as_mut() } else { link.app_conn.as_mut() })
                    else {
                        break;
                    };
                    while let Some(e) = conn.poll_endpoint_events() {
                        let endpoint = if down { &mut link.station } else { &mut link.app };
                        if let Some(r) = endpoint.handle_event(*handle, e) {
                            conn.handle_event(r);
                        }
                    }
                    while let Some(e) = conn.poll() {
                        if matches!(e, Event::Connected) && down {
                            link.up = true;
                            link.stream = conn.streams().open(Dir::Uni);
                            room_when_empty = conn.datagrams().send_buffer_space();
                        }
                    }
                    if i == 1 && down && link.up {
                        let id = link.stream.unwrap();
                        let zeros = [0u8; 65536];
                        while conn.send_stream(id).write(&zeros).is_ok_and(|n| n == zeros.len()) {}
                    }
                    if !down {
                        conn.streams().accept(Dir::Uni);
                        let mut stream = conn.recv_stream(StreamId::new(Side::Server, Dir::Uni, 0));
                        let mut read = 0;
                        if let Ok(mut chunks) = stream.read(true) {
                            while let Ok(Some(c)) = chunks.next(usize::MAX) {
                                read += c.bytes.len();
                            }
                            let _ = chunks.finalize();
                        }
                        if i == 1 && now > from {
                            bulk += read as u64;
                        } else if i == 0 && read > 0 {
                            control_bytes += read;
                            while control_bytes >= CONTROL {
                                control_bytes -= CONTROL;
                                let sent = control_sent.pop_front().unwrap();
                                if sent > from {
                                    control.push(ms(now - sent));
                                }
                            }
                        }
                    }
                    if down && let Some(until) = path.blocked(now) {
                        blocked = Some(until);
                        break;
                    }
                    buf.clear();
                    let Some(t) = conn.poll_transmit(now, 10, &mut buf) else { break };
                    let segment = t.segment_size.unwrap_or(t.size).max(1);
                    for part in buf[..t.size].chunks(segment) {
                        if let Some(at) = path.arrival(now, part.len(), down) {
                            plan_at!(at, Event2::Packet { link: i, down, data: BytesMut::from(part) });
                        }
                    }
                }
            }
        }
        if mode.bounded() && !queue.is_empty() && woken.load(Relaxed) {
            continue; // la file reprend la main
        }

        // La prochaine échéance.
        let mut at = agenda.peek().map_or(end, |Reverse((t, _))| *t);
        if let Some(t) = blocked {
            at = at.min(t);
        }
        let tcp_at = tcp.as_ref().and_then(Tcp::next);
        if let Some(t) = tcp_at {
            at = at.min(t.max(now));
        }
        let mut timer: Option<(usize, bool)> = None;
        for (i, link) in links.iter_mut().enumerate() {
            for down in [false, true] {
                if let Some(t) = link.side(down).and_then(|(_, c)| c.poll_timeout())
                    && (t < at || t <= now)
                {
                    at = t.max(now);
                    timer = Some((i, down));
                }
            }
        }
        if let Some(t) = look_again.filter(|_| !queue.is_empty())
            && t < at
        {
            now = t.max(now);
            continue;
        }
        if let Some(t) = missing.map(|t| t + WAIT)
            && t < at
        {
            // L'app renonce aux images manquantes, jusqu'à la prochaine complète.
            now = t.max(now);
            next = pictures.iter().find(|(_, p)| p.complete.is_some()).map(|(s, _)| *s).unwrap();
            pictures = pictures.split_off(&next);
            missing = None;
            plan_at!(now + one_way, Event2::RepairAsked(decoded));
        } else {
            now = at.max(now);
            if (blocked == Some(at) || tcp_at.is_some_and(|t| t <= at)) && timer.is_none() {
                continue; // le socket a de nouveau de la place
            }
            if let Some((i, down)) = timer {
                links[i].side(down).unwrap().1.handle_timeout(now);
            } else {
                let Some(Reverse((_, key))) = agenda.pop() else { break };
                match events.remove(&key).unwrap() {
                    Event2::Packet { link: i, down, data } => {
                        let bytes = data.len() as u64;
                        if down && i == 0 {
                            s_bytes += bytes;
                            if now > from {
                                received += bytes;
                            }
                        }
                        deliver(&mut links[i], now, down, data);
                        if i == 0 && down {
                            let conn = &mut links[0].app_conn.as_mut().unwrap().1;
                            while let Some(d) = conn.datagrams().recv() {
                                let u = |i: usize| u32::from_be_bytes(d[i..i + 4].try_into().unwrap());
                                high = high.max(u(1));
                                got_i += 1;
                                let id = u64::from(u(5));
                                if d[0] == SOUND {
                                    let sent = sound_sent[id as usize];
                                    if sent > from {
                                        sound.push(ms(now - sent));
                                        sound_at.push((now - from).as_secs_f64());
                                    }
                                    continue;
                                }
                                let (s, k, symbol) = (u(9), u(13) as u16, u(17) as u16);
                                if s < next {
                                    continue;
                                }
                                let (captured, needs) = captures[&id];
                                let p = pictures.entry(s).or_insert(Picture {
                                    id, captured, needs, symbols: k, got: HashSet::new(), complete: None,
                                });
                                p.got.insert(symbol);
                                if p.complete.is_none() && p.got.len() >= usize::from(p.symbols) {
                                    p.complete = Some(now);
                                }
                            }
                        }
                    }
                    Event2::Encode => {
                        plan_at!(now + every, Event2::Encode);
                        if !links[0].up {
                            continue;
                        }
                        if now > from && keys_before == 0 {
                            (skipped_before, keys_before) = (queue.skipped(), encoder.keys.max(1));
                        }
                        let conn = &mut links[0].station_conn.as_mut().unwrap().1;
                        let Some(max) = conn.datagrams().max_size() else { continue };
                        let (frame, weight) = encoder.next(now, image, rng.f());
                        let needs = match frame {
                            Frame::Key => Needs::Nothing,
                            Frame::Repair(bound) => Needs::UpTo(bound),
                            Frame::Next => Needs::Previous,
                        };
                        let is_key = frame == Frame::Key;
                        let id = image;
                        image += 1;
                        captures.insert(id, (now, needs));
                        let useful = (max - HEADER) / 8 * 8;
                        let calm = plan.calm > 0.0 && (now - start).as_secs_f64() % (2.0 * plan.calm) < plan.calm;
                        let weight = if calm && frame != Frame::Key { weight * 0.05 } else { weight };
                        let bytes = (bitrate / 8.0 / plan.fps * weight) as usize;
                        let k = bytes.div_ceil(useful).max(1);
                        let info = FrameInfo { endpoint: 2, seq, pts: id, is_key, needs };
                        let mut info = info;
                        if mode.bounded() {
                            let before = queue.skipped();
                            let admission = queue.admit(now - start, info);
                            let skipped = (queue.skipped() - before) as u32;
                            left_out += told.frame(now - start, numbered + left_out, skipped, plan.marked);
                            alone = admission.alone;
                            for skip in admission.skips {
                                encoder.ask(now, skip.last_pts);
                            }
                            seq = admission.seq;
                            info.seq = seq;
                            if !admission.send {
                                flow.set_offered(queue.offer(now - start, if alone { 0 } else { bytes }));
                                continue;
                            }
                        }
                        let symbols = k + repair.repair_symbols(k) as usize;
                        let mut datagrams = VecDeque::with_capacity(symbols);
                        for symbol in 0..symbols {
                            let mut d = vec![0u8; useful + HEADER];
                            d[0] = IMAGE;
                            for (at, v) in [(1, number), (5, id as u32), (9, seq), (13, k as u32), (17, symbol as u32)] {
                                d[at..at + 4].copy_from_slice(&v.to_be_bytes());
                            }
                            // Le numéro est donné au départ, comme dans `send_datagram_`.
                            if !mode.bounded() {
                                number += 1;
                            }
                            datagrams.push_back(d);
                        }
                        seq += 1;
                        if mode.bounded() {
                            let bytes = datagrams.iter().map(Vec::len).sum();
                            numbered += datagrams.len() as u32;
                            flow.set_offered(if mode == Mode::After { queue.offer(now - start, if alone { 0 } else { bytes }) } else { 0 });
                            queue.push(now - start, info, datagrams.into_iter().map(Bytes::from).collect());
                            pushed = true;
                        } else {
                            for d in datagrams {
                                let _ = conn.datagrams().send(Bytes::from(d), true);
                            }
                        }
                    }
                    Event2::Sound => {
                        plan_at!(now + Duration::from_millis(10), Event2::Sound);
                        if links[0].up {
                            let mut d = vec![0u8; 250];
                            d[0] = SOUND;
                            d[1..5].copy_from_slice(&number.to_be_bytes());
                            d[5..9].copy_from_slice(&(sound_sent.len() as u32).to_be_bytes());
                            if !mode.bounded() {
                                number += 1;
                            }
                            sound_sent.push(now);
                            let conn = &mut links[0].station_conn.as_mut().unwrap().1;
                            let _ = conn.datagrams().send(Bytes::from(d), true);
                        }
                    }
                    Event2::Control => {
                        plan_at!(now + Duration::from_millis(100), Event2::Control);
                        if links[0].up {
                            let id = links[0].stream.unwrap();
                            let conn = &mut links[0].station_conn.as_mut().unwrap().1;
                            conn.send_stream(id).write(&[0; CONTROL]).unwrap();
                            flow.stream_written(CONTROL);
                            control_sent.push_back(now);
                        }
                    }
                    Event2::Report => {
                        plan_at!(now + Duration::from_millis(100), Event2::Report);
                        if let Some((_, conn)) = links[0].app_conn.as_mut() {
                            let _ = conn.datagrams().send(Bytes::from(vec![0u8; 60]), true);
                        }
                        if let Some((_, conn)) = links[0].station_conn.as_mut() {
                            while conn.datagrams().recv().is_some() {}
                        }
                        // En mode borné, la numérotation part de la file : les
                        // pertes se comptent sur ce que quinn a perdu.
                        let (expected, lost) = if mode.bounded() {
                            let lost = links[0].station_conn.as_ref().map_or(0, |(_, c)| c.stats().path.lost_packets) as u32;
                            let l = lost - high_i;
                            high_i = lost;
                            (got_i + l, l)
                        } else {
                            let expected = high.saturating_sub(high_i);
                            high_i = high;
                            (expected, expected.saturating_sub(got_i))
                        };
                        got_i = 0;
                        // L'app compte aussi les numéros laissés ; la Station,
                        // elle, sait qu'ils ne sont pas à réparer.
                        let left = left_out - left_out_seen;
                        left_out_seen = left_out;
                        s_datagrams += u64::from(expected + left);
                        s_lost += u64::from(lost + left);
                        plan_at!(now + one_way, Event2::ReportArrives(expected, lost));
                    }
                    Event2::ReportArrives(expected, lost) => {
                        losses.push(now, expected, lost);
                        if now - start > Duration::from_secs(2) {
                            repair = RepairPolicy::adaptive(protected_loss(losses.p95()));
                        }
                    }
                    Event2::RepairAsked(last) => encoder.ask(now, last),
                    Event2::Bitrate(b) => bitrate = b,
                    Event2::Second => {
                        plan_at!(now + 2 * half, Event2::Second);
                        if now > from {
                            asked.push(bitrate / 1e6);
                        }
                        let second = Second {
                            feedback: Some(Feedback { datagrams: s_datagrams, lost: s_lost }),
                            bytes: s_bytes,
                            lost_packets: 0,
                            holes: s_holes,
                            rtt_ms: links[0].app_conn.as_ref().map(|(_, c)| ms(c.rtt())),
                            displayed: (shown.len() - shown_before) as u32,
                            target: Some(TargetBitrate {
                                bitrate: adaptive.bitrate(need),
                                profile: need,
                                reason: TargetReason::Auto,
                            }),
                        };
                        if plan.trace {
                            let window = links[0].station_conn.as_ref().map(|(_, c)| c.stats().path.cwnd / 1024);
                            eprintln!(
                                "{:>5.0} s débit {:>5.1} aller-retour {:>5.0} trous {} perdus {}/{} fenêtre {:?} Kio \
                                 offert {:.1} montrées {} retard {:?} sautées {}",
                                (now - start).as_secs_f64(), bitrate / 1e6, second.rtt_ms.unwrap_or(0.0), s_holes,
                                s_lost, s_datagrams, window, flow.offered() as f64 * 8e-6, shown.len(),
                                shown.last().map(|s| s.1.as_millis()), queue.skipped(),
                            );
                        }
                        shown_before = shown.len();
                        (s_bytes, s_datagrams, s_lost, s_holes) = (0, 0, 0, 0);
                        if plan.auto && !plan.all_alone && now - start > Duration::from_secs(3)
                            && adaptive.second(&second, need).is_some()
                        {
                            plan_at!(now + one_way, Event2::Bitrate(f64::from(adaptive.bitrate(need))));
                        }
                    }
                }
            }
        }

        // L'app montre les images dans l'ordre.
        while pictures.get(&next).is_some_and(|p| p.complete.is_some()) {
            let p = pictures.remove(&next).unwrap();
            next += 1;
            missing = None;
            // Un numéro d'image sauté : l'app le compte et demande la reprise.
            if plan.marked && seen.is_some_and(|s| p.id > s + 1) {
                s_holes += 1;
                plan_at!(now + one_way, Event2::RepairAsked(decoded));
            }
            seen = Some(p.id);
            let decodable = match p.needs {
                Needs::Nothing => true,
                Needs::UpTo(bound) => decoded.is_some_and(|d| d >= bound),
                Needs::Previous => decoded == p.id.checked_sub(1),
            };
            if decodable {
                decoded = Some(p.id);
                shown.push((now, now - p.captured));
            }
        }
        if missing.is_none() && pictures.values().any(|p| p.complete.is_some()) {
            missing = Some(now);
        }
    }

    // Bilan.
    let seconds = (end - from).as_secs_f64();
    let per_minute = 60.0 / seconds;
    let after = |t: Instant| (t > from).then(|| (t - from).as_secs_f64());
    let shown: Vec<(f64, f64)> = shown.iter().filter_map(|(at, late)| Some((after(*at)?, ms(*late)))).collect();
    let sounds = sound_sent.iter().filter(|t| **t > from).count().max(1) as f64;
    Outcome {
        asked: asked.iter().sum::<f64>() / asked.len() as f64,
        received: received as f64 * 8e-6 / seconds,
        sound_lost: 100.0 - sound.len() as f64 * 100.0 / sounds,
        sound_p95: percentile(&mut sound, 0.95),
        sound_cuts: stops(sound_at.into_iter(), seconds).0 * per_minute,
        control_p95: percentile(&mut control, 0.95),
        skipped: (queue.skipped() - skipped_before) as f64 * per_minute,
        keys: f64::from(encoder.keys.saturating_sub(keys_before)) * per_minute,
        neighbour: (bulk + tcp.map_or(0, |t| t.received - tcp_before.unwrap_or(0))) as f64 * 8e-6 / seconds,
        ..Outcome::of_pictures(&shown, seconds, plan.fps)
    }
}

/// `Pictures::hand_over` (kyproto), sans tâche ni verrou. Vrai : à revoir au
/// prochain réveil.
fn hand_over(
    link: &mut Link,
    queue: &mut PictureQueue,
    gate: &mut Gate,
    flow: &Flow,
    room_when_empty: usize,
    clock: Instant,
    now: Duration,
    mut woken: bool,
) -> (bool, Vec<PictureSkip>) {
    let conn = &mut link.station_conn.as_mut().unwrap().1;
    let mut skips = vec![];
    loop {
        if queue.is_empty() {
            gate.used(false);
            return (false, skips);
        }
        let queued = room_when_empty - conn.datagrams().send_buffer_space();
        let gate_says = gate.room(queued, flow.burst(clock, queued), woken, || flow.give_way());
        woken = false;
        let mut room = match gate_says {
            Room::Bytes(room) => room as i64,
            Room::AfterSent(bytes) => {
                flow.wake_after(bytes);
                return (true, skips);
            }
            Room::AfterAck => {
                flow.wake_on_ack();
                return (true, skips);
            }
        };
        while room > 0
            && let Some(popped) = queue.pop(now)
        {
            skips.extend(popped.skip);
            room -= popped.datagram.len() as i64;
            let _ = conn.datagrams().send(popped.datagram, true);
        }
        gate.used(!queue.is_empty());
    }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

fn deliver(link: &mut Link, now: Instant, down: bool, data: BytesMut) {
    let mut buf = Vec::new();
    let event = if down {
        link.app.handle(now, link.station_addr, None, None, data, &mut buf)
    } else {
        link.station.handle(now, link.app_addr, None, None, data, &mut buf)
    };
    match event {
        Some(DatagramEvent::ConnectionEvent(_, e)) => link.side(down ^ true).unwrap().1.handle_event(e),
        Some(DatagramEvent::NewConnection(incoming)) => {
            if let Ok(accepted) = link.station.accept(incoming, now, &mut Vec::new(), None) {
                link.station_conn = Some(accepted);
            }
        }
        _ => {}
    }
}

fn links(mode: Mode, plan: Plan, now: Instant, flow: &Arc<Flow>) -> Vec<Link> {
    let made = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
    let cert = rustls::pki_types::CertificateDer::from(made.cert.der().to_vec());
    let key = rustls::pki_types::PrivateKeyDer::Pkcs8(made.key_pair.serialize_der().into());
    let mut roots = rustls::RootCertStore::empty();
    roots.add(cert.clone()).unwrap();
    (0..1 + usize::from(plan.neighbour))
        .map(|i| {
            let transport = |station: bool| {
                let mut t = TransportConfig::default();
                t.max_idle_timeout(None);
                t.datagram_receive_buffer_size(Some(8 << 20));
                t.datagram_send_buffer_size(if mode == Mode::Short { 3 << 20 } else { 8 << 20 });
                t.stream_receive_window(VarInt::from_u32(16 << 20));
                t.receive_window(VarInt::from_u32(16 << 20));
                t.send_window(16 << 20);
                if station && i == 0 && mode.bounded() {
                    t.congestion_controller_factory(Arc::new(FlooredConfig(flow.clone())));
                }
                Arc::new(t)
            };
            let mut server = ServerConfig::with_single_cert(vec![cert.clone()], key.clone_key()).unwrap();
            server.transport_config(transport(true));
            let mut client = ClientConfig::with_root_certificates(Arc::new(roots.clone())).unwrap();
            client.transport_config(transport(false));
            let config = Arc::new(EndpointConfig::default());
            let app_addr: SocketAddr = format!("10.0.{i}.1:1000").parse().unwrap();
            let station_addr: SocketAddr = format!("10.0.{i}.2:2000").parse().unwrap();
            let mut app = Endpoint::new(config.clone(), None, true, None);
            let station = Endpoint::new(config, Some(Arc::new(server)), true, None);
            let app_conn = app.connect(now, client, station_addr, "localhost").unwrap();
            Link {
                app, station, app_conn: Some(app_conn), station_conn: None, app_addr, station_addr, up: false, stream: None,
            }
        })
        .collect()
}
