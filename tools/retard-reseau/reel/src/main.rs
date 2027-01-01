//! Le vrai transport de Kyber (kyproto, kynet, quinn) entre deux processus :
//! la Station envoie une image synthétique, du son et du contrôle, l'app mesure
//! (../README.md). Les deux sont sur la même machine, donc à la même horloge ;
//! le réseau entre eux est celui du système (`netem`).
#![allow(dead_code, deprecated)]

#[path = "../../../../apps/core/src/adaptive.rs"]
mod adaptive;
#[path = "../../src/encoder.rs"]
mod encoder;
#[path = "../../src/outcome.rs"]
mod outcome;
mod i18n {
    #[derive(Clone, Copy)]
    pub enum Lang {
        Fr,
    }
    pub fn tr(_: Lang, key: &str, _: &[(&str, &str)]) -> String {
        key.into()
    }
}
mod latency {
    #[derive(Clone, Copy, Default)]
    pub struct Feedback {
        pub datagrams: u64,
        pub lost: u64,
    }
    #[derive(Clone, Default)]
    pub struct Second {
        pub feedback: Option<Feedback>,
        pub bytes: u64,
        pub lost_packets: u32,
        pub holes: u32,
        pub rtt_ms: Option<f64>,
        pub displayed: u32,
        pub target: Option<crate::adaptive::TargetBitrate>,
    }
}

use std::net::SocketAddr;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use kymux_types::av::*;
use kymux_types::input::InputPacket;
use kynet::Server;
use kyproto::{AudioProtocol, FeedbackEvent, VideoProtocol};

use adaptive::{AdaptiveBitrate, TargetBitrate, TargetReason};
use encoder::{Encoder, Frame};
use latency::{Feedback, Second};
use outcome::{Outcome, percentile, stops};

const AIDE: &str = "\
reel station <adresse:port>
reel app <adresse:port> [clé=valeur…]
  duree=40 auto=1 nom=…
  mbit=20 ips=60 cle=1 invalide=1 tout=0   comme la simulation
  fiable=0                                 1 : le transport du profil Bureau
  calme=0                                  l'écran bouge N secondes, puis s'arrête autant
Les réglages de la Station lui viennent de l'app : elle sert une session après l'autre.";

/// Contrôle de la Station vers l'app ; de l'app vers la Station : le débit, une
/// réparation, le plan de la session.
const CONTROL: u8 = 0;
const BITRATE: u8 = 1;
const RECOVER: u8 = 2;
const PLAN: u8 = 3;
/// Une réparation par image clé.
const ANY_KEY: u64 = u64::MAX;

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    kyproto::init_crypto();
    match (args.first().map(String::as_str), args.get(1)) {
        (Some("station"), Some(addr)) => station(addr.parse().expect("adresse:port")).await,
        (Some("app"), Some(addr)) => app(addr.parse().expect("adresse:port"), &args[2..]).await,
        _ => println!("{AIDE}"),
    }
}

fn now_us() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_micros() as u64
}

/// Ce que l'app demande à la Station d'essai.
#[derive(Clone, Copy)]
struct Plan {
    mbit: f64,
    fps: f64,
    key_weight: f64,
    invalidates: bool,
    all_alone: bool,
    /// Le transport du profil Bureau (flux retransmis).
    reliable: bool,
    /// L'écran bouge, puis s'arrête, N secondes chacun (0 : il bouge toujours).
    calm: f64,
}

impl Plan {
    fn to_bytes(self) -> Bytes {
        let flags = f64::from(u8::from(self.invalidates) + 2 * u8::from(self.all_alone) + 4 * u8::from(self.reliable));
        [self.mbit, self.fps, self.key_weight, flags, self.calm].iter().flat_map(|v| v.to_be_bytes()).collect::<Vec<_>>().into()
    }
    fn from_bytes(b: &[u8]) -> Self {
        let v = |i: usize| f64::from_be_bytes(b[i * 8..i * 8 + 8].try_into().unwrap());
        let flags = v(3) as u8;
        Self { mbit: v(0), fps: v(1), key_weight: v(2), invalidates: flags & 1 != 0, all_alone: flags & 2 != 0, reliable: flags & 4 != 0, calm: v(4) }
    }
}

// ---------------------------------------------------------------------------
// Station.

async fn station(addr: SocketAddr) {
    let made = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
    let options = kynet::common::CommonServerOptions {
        // Les réglages de kycontroller.
        max_idle_timeout: Some(Duration::from_secs(30)),
        keep_alive_interval: Some(Duration::from_secs(5)),
        datagram_send_buffer_size: Some(8 << 20),
        datagram_receive_buffer_size: Some(8 << 20),
        socket_buffer_size: Some(8 << 20),
    };
    let server = kynet::Connection::start_server_on_addr(
        addr,
        vec![made.cert.der().to_vec().into()],
        rustls::pki_types::PrivateKeyDer::Pkcs8(made.key_pair.serialize_der().into()),
        &options,
    )
    .unwrap();
    while let Some(accepting) = server.accept().await {
        if let Ok(conn) = accepting.await
            && let Ok(conn) = kyproto::Connection::accept(conn).await
        {
            // Une à la fois, jusqu'à ce que l'app parte.
            let _ = tokio::spawn(serve(conn)).await;
        }
    }
}

type Shared<T> = Arc<Mutex<T>>;

async fn serve(conn: kyproto::Connection) {
    // Les voies, dans l'ordre où l'app les attend : 0 (retour), 2 (image), 4
    // (image, transport fiable), 6 (son), 8 (contrôle). L'app dit ensuite laquelle
    // des deux images elle veut.
    let (id, feedback) = conn.register_feedback_endpoint(true).await.unwrap();
    assert_eq!(id, 0);
    let (_, video) = conn.register_video_endpoint(VideoProtocol::UnreliableFec).await.unwrap();
    let (_, reliable) = conn.register_video_endpoint(VideoProtocol::Reliable).await.unwrap();
    let (_, audio) = conn.register_audio_endpoint(AudioProtocol::Unreliable).await.unwrap();
    let (_, input) = conn.register_input_endpoint().await.unwrap();
    let (video, reliable, audio, input) =
        tokio::join!(video.ready(), reliable.ready(), audio.ready(), input.ready());
    let (Ok(video), Ok(reliable), Ok(mut audio), Ok(input)) = (video, reliable, audio, input) else { return };
    let (mut control, mut orders) = input;

    let Ok(Some(first)) = orders.recv().await else { return };
    assert_eq!(first.type_, PLAN);
    let plan = Plan::from_bytes(&first.payload);
    let mut video = if plan.reliable { reliable } else { video };
    let bitrate = Arc::new(AtomicU32::new((plan.mbit * 1e6) as u32));
    let encoder: Shared<Encoder> =
        Arc::new(Mutex::new(Encoder::new(plan.invalidates, plan.all_alone, plan.key_weight)));

    // Ce que fait kycontroller des pertes (0061) et des images sautées (0101).
    let mut tasks = tokio::task::JoinSet::new();
    let mut lost = feedback.subscribe();
    let asked = encoder.clone();
    tasks.spawn(async move {
        while let Ok(event) = lost.recv().await {
            if let FeedbackEvent::Lost { frames, .. } = event
                && let Some(first) = frames.iter().map(|f| f.pts).min()
            {
                asked.lock().unwrap().ask(Instant::now(), Some(first.saturating_sub(1)));
            }
        }
    });
    #[cfg(not(feature = "avant"))]
    {
        let mut skips = conn.picture_skips();
        let asked = encoder.clone();
        tasks.spawn(async move {
            while let Ok(skip) = skips.recv().await {
                asked.lock().unwrap().ask(Instant::now(), skip.last_pts);
            }
        });
    }
    let (asked, rate) = (encoder.clone(), bitrate.clone());
    tasks.spawn(async move {
        while let Ok(Some(order)) = orders.recv().await {
            let value = order.payload.first_chunk::<8>().map_or(0, |b| u64::from_be_bytes(*b));
            match order.type_ {
                BITRATE => rate.store(value as u32, Relaxed),
                RECOVER => asked.lock().unwrap().ask(Instant::now(), (value != ANY_KEY).then_some(value)),
                _ => {}
            }
        }
    });
    tasks.spawn(async move {
        let mut every = tokio::time::interval(Duration::from_millis(100));
        loop {
            every.tick().await;
            let mut payload = now_us().to_be_bytes().to_vec();
            payload.resize(60, 0);
            if control.send(InputPacket { type_: CONTROL, payload: payload.into() }).await.is_err() {
                return;
            }
        }
    });
    tasks.spawn(async move {
        let _ = audio.send(codec(480)).await;
        let _ = audio.send(config()).await;
        let mut every = tokio::time::interval(Duration::from_millis(10));
        loop {
            every.tick().await;
            let mut payload = now_us().to_be_bytes().to_vec();
            payload.resize(250, 0);
            if audio.send(media(now_us(), false, payload.into())).await.is_err() {
                return;
            }
        }
    });
    tasks.spawn(async move {
        let _ = video.send(codec(0)).await;
        let _ = video.send(config()).await;
        let mut every = tokio::time::interval(Duration::from_secs_f64(1.0 / plan.fps));
        every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut random = 0x9e37_79b9_u32;
        let start = Instant::now();
        for id in 0u64.. {
            every.tick().await;
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let (frame, weight) =
                encoder.lock().unwrap().next(Instant::now(), id, f64::from(random) / f64::from(u32::MAX));
            // Arrêté, l'encodeur ne donne presque rien, sauf s'il répare.
            let still = plan.calm > 0.0 && start.elapsed().as_secs_f64() % (2.0 * plan.calm) >= plan.calm;
            let weight = if still && frame == Frame::Next { weight * 0.02 } else { weight };
            let size = f64::from(bitrate.load(Relaxed)) / 8.0 / plan.fps * weight;
            let payload = picture(id, frame, size as usize);
            if video.send(media(id, frame == Frame::Key, payload)).await.is_err() {
                return;
            }
        }
    });
    let _ = conn.closed().await;
}

/// Une image : la marque de l'encodeur (0060), puis ce que l'app d'essai lit.
fn picture(id: u64, frame: Frame, size: usize) -> Bytes {
    let mut mark = (id as u32).to_be_bytes().to_vec();
    if let Frame::Repair(bound) = frame {
        mark.extend(bound.to_be_bytes());
    }
    let mut p = vec![0, 0, 0, 1, 39 << 1, 1, 5, 16 + mark.len() as u8];
    p.extend(b"KyberNow:reprise");
    let mut zeros = 0;
    for b in mark {
        if zeros >= 2 && b <= 3 {
            p.push(3);
            zeros = 0;
        }
        zeros = if b == 0 { zeros + 1 } else { 0 };
        p.push(b);
    }
    p.push(0x80);
    p.resize(size.max(128) - 25, 0xaa);
    p.extend(now_us().to_be_bytes());
    p.extend(id.to_be_bytes());
    let (kind, bound) = match frame {
        Frame::Key => (0, 0),
        Frame::Next => (1, 0),
        Frame::Repair(bound) => (2, bound),
    };
    p.push(kind);
    p.extend(bound.to_be_bytes());
    p.into()
}

fn codec(frame_size: u16) -> AVPacket {
    AVPacket::Codec(CodecPacket { header: CodecPacketHeader { codec: 1, rotation: 0, frame_size } })
}

fn config() -> AVPacket {
    let header = MediaPacketHeader { is_config: true, is_key: false, pts: 0, size: 16 };
    AVPacket::Media(MediaPacket { header, payload: Bytes::from(vec![0; 16]) })
}

fn media(pts: u64, is_key: bool, payload: Bytes) -> AVPacket {
    let header = MediaPacketHeader { is_config: false, is_key, pts, size: payload.len() as u32 };
    AVPacket::Media(MediaPacket { header, payload })
}

// ---------------------------------------------------------------------------
// App.

#[derive(Default)]
struct Seen {
    /// (instant, retard en ms) des images montrées.
    shown: Vec<(f64, f64)>,
    keys: u32,
    skipped: u64,
    sound: Vec<f64>,
    sound_at: Vec<f64>,
    control: Vec<f64>,
    bytes: u64,
    second_bytes: u64,
    second_holes: u32,
    second_shown: u32,
}

async fn app(addr: SocketAddr, args: &[String]) {
    let text = |key: &str| args.iter().find_map(|a| a.strip_prefix(&format!("{key}=")));
    let get = |key: &str, default: f64| text(key).map_or(default, |v| v.parse().expect("nombre"));
    let plan = Plan {
        mbit: get("mbit", 20.0),
        fps: get("ips", 60.0),
        key_weight: get("cle", 1.0),
        invalidates: get("invalide", 1.0) > 0.0,
        all_alone: get("tout", 0.0) > 0.0,
        reliable: get("fiable", 0.0) > 0.0,
        calm: get("calme", 0.0),
    };
    let (seconds, auto) = (get("duree", 40.0), get("auto", 1.0) > 0.0 && !plan.all_alone);

    let mut tls = rustls::ClientConfig::builder()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(AnyCertificate))
        .with_no_client_auth();
    tls.enable_early_data = false;
    let options = kynet::quinn::QuinnClientOptions {
        max_idle_timeout: Some(Duration::from_secs(30)),
        keep_alive_interval: Some(Duration::from_secs(5)),
        ..Default::default()
    };
    let conn = kynet::Connection::quinn_connect(addr, "localhost", Some(tls), &options).await.expect("connexion");
    let conn = kyproto::Connection::connect(conn).await.expect("connexion");
    let feedback = conn.connect_feedback_endpoint(0).unwrap();
    let video = conn.connect_video_endpoint(2, VideoProtocol::UnreliableFec).unwrap();
    let reliable = conn.connect_video_endpoint(4, VideoProtocol::Reliable).unwrap();
    let audio = conn.connect_audio_endpoint(6, AudioProtocol::Unreliable).unwrap();
    let input = conn.connect_input_endpoint(8).unwrap();
    let (video, reliable, audio, input) =
        tokio::join!(video.ready(), reliable.ready(), audio.ready(), input.ready());
    let (video, reliable, mut audio, input) =
        (video.unwrap(), reliable.unwrap(), audio.unwrap(), input.unwrap());
    let mut video = if plan.reliable { reliable } else { video };
    let (orders, mut control) = input;
    let orders = Arc::new(tokio::sync::Mutex::new(orders));
    orders.lock().await.send(InputPacket { type_: PLAN, payload: plan.to_bytes() }).await.unwrap();

    // Mesure après cinq secondes.
    let from = now_us() + 5_000_000;
    let seen: Shared<Seen> = Arc::default();
    let mut tasks = tokio::task::JoinSet::new();

    let (s, o) = (seen.clone(), orders.clone());
    tasks.spawn(async move {
        let (mut decoded, mut last): (Option<u64>, Option<u64>) = (None, None);
        let mut asked = 0;
        while let Ok(Some(packet)) = video.recv().await {
            let AVPacket::Media(packet) = packet else { continue };
            if packet.header.is_config {
                continue;
            }
            let now = now_us();
            let tail = &packet.payload[packet.payload.len() - 25..];
            let u = |i: usize| u64::from_be_bytes(tail[i..i + 8].try_into().unwrap());
            let (captured, id, kind, bound) = (u(0), u(8), tail[16], u(17));
            let hole = last.is_some_and(|l| id > l + 1);
            let decodable = match kind {
                0 => true,
                1 => decoded == id.checked_sub(1),
                _ => decoded.is_some_and(|d| d >= bound),
            };
            // Rien d'affiché encore (la première image clé s'est perdue) : une
            // image clé, comme les vraies apps.
            let first = decoded.is_none() && !decodable && now > asked + 250_000;
            let recover = if first {
                asked = now;
                Some(ANY_KEY)
            } else {
                (hole && !decodable).then_some(decoded).flatten()
            };
            {
                let mut s = s.lock().unwrap();
                s.second_bytes += packet.payload.len() as u64;
                s.second_holes += u32::from(hole);
                s.second_shown += u32::from(decodable);
                if now > from {
                    s.bytes += packet.payload.len() as u64;
                    s.keys += u32::from(kind == 0);
                    s.skipped += last.map_or(0, |l| id - l - 1);
                    if decodable {
                        s.shown.push(((now - from) as f64 / 1e6, (now.saturating_sub(captured)) as f64 / 1e3));
                    }
                }
            }
            last = Some(id);
            if decodable {
                decoded = Some(id);
            }
            if let Some(d) = recover {
                let payload = Bytes::from(d.to_be_bytes().to_vec());
                let _ = o.lock().await.send(InputPacket { type_: RECOVER, payload }).await;
            }
        }
    });
    let late = |payload: &[u8]| now_us().saturating_sub(u64::from_be_bytes(payload[..8].try_into().unwrap())) as f64 / 1e3;
    let s = seen.clone();
    tasks.spawn(async move {
        while let Ok(Some(packet)) = audio.recv().await {
            if let AVPacket::Media(packet) = packet
                && !packet.header.is_config
                && now_us() > from
            {
                let mut s = s.lock().unwrap();
                s.sound.push(late(&packet.payload));
                s.sound_at.push((now_us() - from) as f64 / 1e6);
            }
        }
    });
    let s = seen.clone();
    tasks.spawn(async move {
        while let Ok(Some(packet)) = control.recv().await {
            if packet.type_ == CONTROL && now_us() > from {
                s.lock().unwrap().control.push(late(&packet.payload));
            }
        }
    });

    // Le débit automatique, une fois par seconde.
    let need = (plan.mbit * 1e6) as u32;
    let mut adaptive = AdaptiveBitrate::new();
    let (mut asked, mut before) = (vec![], (0, 0));
    let mut bitrate = plan.mbit;
    let mut every = tokio::time::interval(Duration::from_secs(1));
    every.tick().await;
    for second in 0..(seconds as u32 + 5) {
        every.tick().await;
        let channel = feedback.snapshot();
        let stats = conn.connection_stats().await;
        let (bytes, holes, displayed) = {
            let mut s = seen.lock().unwrap();
            let second = (s.second_bytes, s.second_holes, s.second_shown);
            (s.second_bytes, s.second_holes, s.second_shown) = (0, 0, 0);
            second
        };
        let total = channel.received + channel.lost;
        let judged = Second {
            feedback: Some(Feedback { datagrams: total - before.0, lost: channel.lost - before.1 }),
            bytes,
            lost_packets: 0,
            holes,
            rtt_ms: stats.rtt.map(|r| r.as_secs_f64() * 1e3),
            displayed,
            target: Some(TargetBitrate { bitrate: adaptive.bitrate(need), profile: need, reason: TargetReason::Auto }),
        };
        before = (total, channel.lost);
        if second >= 5 {
            asked.push(bitrate);
        }
        if auto && second >= 3 && adaptive.second(&judged, need).is_some() {
            let b = adaptive.bitrate(need);
            bitrate = f64::from(b) / 1e6;
            let payload = Bytes::from(u64::from(b).to_be_bytes().to_vec());
            let _ = orders.lock().await.send(InputPacket { type_: BITRATE, payload }).await;
        }
    }

    let mut seen = std::mem::take(&mut *seen.lock().unwrap());
    let per_minute = 60.0 / seconds;
    let outcome = Outcome {
        asked: asked.iter().sum::<f64>() / asked.len() as f64,
        received: seen.bytes as f64 * 8e-6 / seconds,
        sound_lost: (100.0 - seen.sound.len() as f64 / seconds).max(0.0),
        sound_p95: percentile(&mut seen.sound, 0.95),
        sound_cuts: stops(seen.sound_at.iter().copied(), seconds).0 * per_minute,
        control_p95: percentile(&mut seen.control, 0.95),
        skipped: seen.skipped as f64 * per_minute,
        keys: f64::from(seen.keys) * per_minute,
        ..Outcome::of_pictures(&seen.shown, seconds, plan.fps)
    };
    println!("{:<6} {}", text("nom").unwrap_or("reel"), outcome.line(false));
    conn.close();
    // La fin de la connexion part avant la nôtre.
    tokio::time::sleep(Duration::from_millis(200)).await;
}

/// La Station d'essai se fait un certificat à chaque lancement.
#[derive(Debug)]
struct AnyCertificate;

impl rustls::client::danger::ServerCertVerifier for AnyCertificate {
    fn verify_server_cert(
        &self,
        _: &rustls::pki_types::CertificateDer<'_>,
        _: &[rustls::pki_types::CertificateDer<'_>],
        _: &rustls::pki_types::ServerName<'_>,
        _: &[u8],
        _: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &rustls::pki_types::CertificateDer<'_>,
        _: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }
    fn verify_tls13_signature(
        &self,
        _: &[u8],
        _: &rustls::pki_types::CertificateDer<'_>,
        _: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }
    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        rustls::crypto::ring::default_provider().signature_verification_algorithms.supported_schemes()
    }
}
