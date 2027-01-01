//! Une session face à une vraie Station, sans fenêtre ni décodeur : le retard
//! de l'image et du son quand le réseau ne suit plus (docs/file-de-l-image.md).
//!
//! ```text
//! KN_USER=… KN_PASSWORD=… reseau <adresse> <port> <Mbit/s> <secondes> [nom] [fiable]
//! ```
//!
//! `fiable` : le transport du profil Bureau (retransmis) ; sinon celui des
//! autres profils (rapide, avec correction d'erreurs).
//!
//! Le retard est compté au-dessus du plus court de la session : l'arrivée d'un
//! paquet moins son heure de capture, rapportée au minimum. Il dit ce que le
//! réseau et les files ajoutent, sans horloge commune. À lancer avec un écran
//! qui bouge ; les cinq premières secondes ne comptent pas. `KN_FLUX=<fichier>` :
//! ce que le décodeur aurait reçu (H.264), pour comparer la dernière image à
//! l'écran.

use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use kybernow_core::console::{DeviceInfo, Mode};
use kybernow_core::input::{Clock, InputPipeline, InputPlatform, MonotonicClock, Options, PointerLayer};
use kybernow_core::latency::now_micros;
use kybernow_core::media::{Packet, PacketHandler, ResumeGate};
use kybernow_core::profile::{Capabilities, Codec, Profile, StreamSettings};
use kybernow_core::session::{Notice, Platform, Recovery, Route, Session, SessionParams, SessionRole, Status};
use kyvlcplayer::WindowHandle;

/// (arrivée, heure de capture), en µs, et ce qui s'est passé.
#[derive(Default)]
struct Track {
    packets: Vec<(i64, i64)>,
    bytes: usize,
    keys: u32,
    holes: u32,
}

impl Track {
    /// Retards (ms) des paquets arrivés après `from`, triés, et arrêts de plus
    /// de 100 ms.
    /// `in_samples` : heures en échantillons à 48 kHz, comme le son.
    fn judge(&self, from: i64, in_samples: bool) -> (Vec<f64>, u32) {
        let packets: Vec<_> =
            self.packets.iter().map(|(at, pts)| (*at, if in_samples { pts * 1000 / 48 } else { *pts })).collect();
        let Some(rest) = packets.iter().map(|(at, pts)| at - pts).min() else { return (vec![], 0) };
        let after: Vec<_> = packets.iter().filter(|(at, _)| *at > from).collect();
        let mut late: Vec<f64> = after.iter().map(|(at, pts)| (at - pts - rest) as f64 / 1e3).collect();
        late.sort_by(f64::total_cmp);
        let stops = after.windows(2).filter(|w| w[1].0 - w[0].0 > 100_000).count();
        (late, stops as u32)
    }
}

#[derive(Default)]
struct App {
    session: Mutex<Weak<Session>>,
    display: Mutex<(u32, u32, u32)>,
    ended: AtomicBool,
    image: Mutex<Track>,
    sound: Mutex<Track>,
}

struct Shared(Arc<App>);
struct Sound(Arc<App>);
struct Inputs;
impl InputPlatform for Inputs {}

/// Comme un décodeur : après une perte, rien jusqu'à l'image qui répare.
struct Image(Arc<App>, Mutex<Decoder>);

#[derive(Default)]
struct Decoder {
    file: Option<std::fs::File>,
    gate: ResumeGate,
    /// Il attend une image clé, ou une qui répare.
    waits: bool,
}

impl Decoder {
    fn write(&mut self, data: &[u8]) {
        if let Some(file) = &mut self.file {
            let _ = file.write_all(data);
        }
    }
}

impl PacketHandler for Image {
    fn packet(&self, packet: Packet<'_>) {
        let mut decoder = self.1.lock().unwrap();
        let mut image = self.0.image.lock().unwrap();
        match packet {
            Packet::Hole { .. } => {
                image.holes += 1;
                decoder.waits = true;
            }
            Packet::Media { is_config: true, data, .. } => decoder.write(data),
            Packet::Media { is_key, pts, data, resume, .. } => {
                image.bytes += data.len();
                image.keys += u32::from(is_key);
                if is_key || !decoder.waits || decoder.gate.resumes(resume) {
                    decoder.waits = false;
                    decoder.gate.fed(pts);
                    decoder.write(data);
                    image.packets.push((now_micros(), pts as i64));
                    drop(image);
                    if let Some(s) = self.0.session.lock().unwrap().upgrade() {
                        let now = now_micros();
                        s.frame_displayed(pts, now, now, now);
                    }
                }
            }
            _ => {}
        }
    }
}

impl PacketHandler for Sound {
    fn packet(&self, packet: Packet<'_>) {
        let mut sound = self.0.sound.lock().unwrap();
        match packet {
            Packet::Hole { .. } => sound.holes += 1,
            Packet::Media { is_config: false, pts, data, .. } => {
                sound.bytes += data.len();
                sound.packets.push((now_micros(), pts as i64));
            }
            _ => {}
        }
    }
}

impl Platform for Shared {
    fn window_handle(&self) -> WindowHandle {
        // Les paquets viennent ici : Kyber ne crée pas de lecteur VLC.
        #[cfg(target_os = "macos")]
        let handle = WindowHandle::AppKit(0);
        #[cfg(target_os = "windows")]
        let handle = WindowHandle::Win32(0);
        #[cfg(target_os = "linux")]
        let handle = WindowHandle::Xlib(0);
        handle
    }
    fn video_handler(&self) -> Arc<dyn PacketHandler> {
        let file = std::env::var("KN_FLUX").ok().and_then(|f| std::fs::File::create(f).ok());
        Arc::new(Image(self.0.clone(), Mutex::new(Decoder { file, ..Decoder::default() })))
    }
    fn audio_handler(&self) -> Option<Arc<dyn PacketHandler>> {
        Some(Arc::new(Sound(self.0.clone())))
    }
    fn input_pipeline(&self) -> kynput_rs::Pipeline {
        let (id, w, h) = *self.0.display.lock().unwrap();
        let clock: Arc<dyn Clock> = Arc::new(MonotonicClock::new());
        InputPipeline::new(
            Options { display_id: id, host_size: (w, h), clipboard: None, gamepads_from_app: true },
            Arc::new(PointerLayer::new(clock.clone(), true)),
            Arc::new(Inputs),
            clock,
        )
        .kynput()
    }
    fn on_status(&self, status: &Status) {
        self.0.ended.fetch_or(matches!(status, Status::Ended { .. }), Ordering::Relaxed);
        eprintln!("état : {status:?}");
    }
    fn on_display(&self, d: &kyclient::Display) {
        *self.0.display.lock().unwrap() = (d.id, d.width.unsigned_abs(), d.height.unsigned_abs());
    }
    fn on_notice(&self, notice: &Notice) {
        eprintln!("avis : {notice:?}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [host, port, mbit, seconds, ..] = &args[..] else {
        eprintln!("reseau <adresse> <port> <Mbit/s> <secondes> [nom]");
        return;
    };
    let env = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("{k} attendu"));
    let seconds: u64 = seconds.parse().expect("secondes");
    let app = Arc::new(App::default());
    let caps = Capabilities { hevc: false, ..Default::default() };
    let settings = StreamSettings {
        codec: Codec::H264,
        profile: None, // débit réglé à la main
        mbps: mbit.parse().expect("Mbit/s"),
        reliable: args.get(5).is_some_and(|a| a == "fiable"),
        ..StreamSettings::for_profile(Profile::Jeu, caps)
    };
    let session = Session::start(
        SessionParams {
            console_host: host.clone(),
            console_port: port.parse().expect("port"),
            user: env("KN_USER"),
            password: env("KN_PASSWORD"),
            console_fingerprint: None,
            device: DeviceInfo { id: "essai-reseau".into(), name: "Essai réseau".into(), kind: "linux".into(), os: "essai".into(), app: "essai".into() },
            mode: Mode { width: 1280, height: 720, refresh: 60 },
            audio_channels: 2,
            virtual_display: false,
            settings,
            auto_reconnect: true,
            gamepad_xbox360: true,
            clipboard: false,
            recovery: Recovery { restart_station: false, ..Default::default() },
            role: SessionRole::Host,
            route: Route::Direct,
            screen_hdr: false,
            screen_luminance: None,
            capabilities: Some(caps),
            account: None,
            title: None,
        },
        Arc::new(Shared(app.clone())),
    );
    *app.session.lock().unwrap() = Arc::downgrade(&session);
    let start = Instant::now();
    while app.image.lock().unwrap().packets.is_empty() {
        if start.elapsed() > Duration::from_secs(40) || app.ended.load(Ordering::Relaxed) {
            eprintln!("aucune image");
            session.stop();
            std::process::exit(1);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let from = now_micros() + 5_000_000;
    std::thread::sleep(Duration::from_secs(5 + seconds));
    let report = |name: &str, track: &Track| {
        let (late, stops) = track.judge(from, name == "son");
        let at = |p: f64| late.get(((late.len().max(1) - 1) as f64 * p) as usize).copied().unwrap_or(f64::NAN);
        let elapsed = start.elapsed().as_secs_f64();
        format!(
            "{name} {:>5.1}/s retard {:>6.1} p95 {:>7.1} max {:>6.0} ms, arrêts {:>5.1}/min, {:>5.1} Mbit/s, trous {}, clés {}",
            late.len() as f64 / seconds as f64, at(0.5), at(0.95), at(1.0),
            f64::from(stops) * 60.0 / seconds as f64, track.bytes as f64 * 8e-6 / elapsed, track.holes, track.keys,
        )
    };
    let line = [report("image", &app.image.lock().unwrap()), report("son", &app.sound.lock().unwrap())].join(" | ");
    println!("{:<6} {line}", args.get(4).map_or("", String::as_str));
    session.stop();
    std::thread::sleep(Duration::from_secs(2));
}
