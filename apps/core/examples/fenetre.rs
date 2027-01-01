//! « Comme la fenêtre » face à une vraie Station, sans fenêtre ni décodeur
//! (docs/ecran-fenetre.md) : ouvre une session, joue des tailles de fenêtre et
//! chronomètre chaque changement, de la fin du geste à la première image.
//!
//! ```text
//! KN_USER=… KN_PASSWORD=… fenetre <adresse> <port> <échelle> [h264|hevc] [dossier] 1280x720 1600x900 …
//! ```
//!
//! `dossier` (ou `-`) reçoit chaque flux (`flux-1.h265`…), à lire avec
//! `ffprobe` : la taille encodée, pas celle annoncée. `jeu` à la place d'une
//! taille : la réponse à la prochaine question est « Adapter » ; `adapte` : « Adapter
//! l'écran » choisi dès qu'il est proposé ; `pause` : 10 s.

use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use kybernow_core::console::{DeviceInfo, FollowAsk, Mode};
use kybernow_core::input::{Clock, InputPipeline, InputPlatform, MonotonicClock, Options, PointerLayer};
use kybernow_core::latency::now_micros;
use kybernow_core::media::{Packet, PacketHandler};
use kybernow_core::profile::{Capabilities, Codec, Profile, StreamSettings};
use kyvlcplayer::WindowHandle;
use kybernow_core::session::{FollowNotice, Notice, Platform, Recovery, Route, Session, SessionParams, SessionRole, Status};

#[derive(Default)]
struct App {
    began: Mutex<Option<Instant>>,
    session: Mutex<Weak<Session>>,
    display: Mutex<(u32, u32, u32)>,
    input: Mutex<Option<Arc<InputPipeline>>>,
    streaming: AtomicBool,
    ended: AtomicBool,
    streams: AtomicU32,
    /// Première image du flux en cours, et sa clé vue.
    first: Mutex<Option<Instant>>,
    folder: Option<String>,
    file: Mutex<Option<std::fs::File>>,
    accept: AtomicBool,
    /// « Adapter l'écran » choisi dès qu'il est proposé.
    adapt: AtomicBool,
    extension: &'static str,
}

impl App {
    fn say(&self, text: String) {
        let at = self.began.lock().unwrap().map_or(0.0, |t| t.elapsed().as_secs_f64());
        println!("{at:8.3}  {text}");
    }
}

struct Shared(Arc<App>);
struct Video(Arc<App>);
struct Inputs;
impl InputPlatform for Inputs {}

impl PacketHandler for Video {
    fn packet(&self, packet: Packet<'_>) {
        let Packet::Media { is_config, is_key, pts, data, .. } = packet else {
            // Une vraie app attend alors une image clé : le fichier, lui, garde le trou.
            if matches!(packet, Packet::Hole { .. }) {
                self.0.say("perte dans le flux".into());
                if let Some(s) = self.0.session.lock().unwrap().upgrade() {
                    s.request_keyframe();
                }
            }
            return;
        };
        if let Some(f) = self.0.file.lock().unwrap().as_mut() {
            let _ = f.write_all(data);
        }
        if is_config {
            return;
        }
        let mut first = self.0.first.lock().unwrap();
        if first.is_none() && is_key {
            *first = Some(Instant::now());
            self.0.say(format!("première image du flux {}", self.0.streams.load(Ordering::Relaxed)));
        }
        if first.is_some() && let Some(s) = self.0.session.lock().unwrap().upgrade() {
            let now = now_micros();
            s.frame_displayed(pts, now, now, now);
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
        let n = self.0.streams.fetch_add(1, Ordering::Relaxed) + 1;
        *self.0.first.lock().unwrap() = None;
        *self.0.file.lock().unwrap() = self.0.folder.as_ref().and_then(|d| std::fs::File::create(format!("{d}/flux-{n}.{}", self.0.extension)).ok());
        Arc::new(Video(self.0.clone()))
    }
    fn audio_handler(&self) -> Option<Arc<dyn PacketHandler>> {
        None
    }
    fn input_pipeline(&self) -> kynput_rs::Pipeline {
        let (id, w, h) = *self.0.display.lock().unwrap();
        let clock: Arc<dyn Clock> = Arc::new(MonotonicClock::new());
        let pipeline = InputPipeline::new(
            Options { display_id: id, host_size: (w, h), clipboard: None, gamepads_from_app: true },
            Arc::new(PointerLayer::new(clock.clone(), true)),
            Arc::new(Inputs),
            clock,
        );
        let kynput = pipeline.kynput();
        *self.0.input.lock().unwrap() = Some(pipeline);
        kynput
    }
    fn on_status(&self, status: &Status) {
        self.0.streaming.store(*status == Status::Streaming, Ordering::Relaxed);
        self.0.ended.fetch_or(matches!(status, Status::Ended { .. }), Ordering::Relaxed);
        self.0.say(format!("état : {status:?}"));
    }
    fn on_display(&self, d: &kyclient::Display) {
        *self.0.display.lock().unwrap() = (d.id, d.width.unsigned_abs(), d.height.unsigned_abs());
        self.0.say(format!("écran {} : {} × {}", d.id, d.width, d.height));
    }
    fn on_mode(&self, mode: Mode, _: bool) {
        self.0.say(format!("mode : {} × {} à {} Hz", mode.width, mode.height, mode.refresh));
    }
    fn on_stream_stopped(&self) {
        self.0.say("image arrêtée".into());
    }
    fn on_notice(&self, notice: &Notice) {
        self.0.say(format!("avis : {notice:?}"));
    }
    fn on_follow(&self, notice: &FollowNotice) {
        self.0.say(format!("fenêtre : {notice:?}"));
        if let Some(text) = notice.text(kybernow_core::i18n::Lang::Fr) {
            self.0.say(format!("          « {text} »"));
        }
        // Une proposition attend, comme dans une app ; une question se répond.
        let answers = match notice {
            FollowNotice::Offer { .. } => self.0.adapt.load(Ordering::Relaxed),
            FollowNotice::Question { .. } => true,
            _ => false,
        };
        if answers && let Some(s) = self.0.session.lock().unwrap().upgrade() {
            let yes = matches!(notice, FollowNotice::Offer { .. }) || self.0.accept.swap(false, Ordering::Relaxed);
            s.follow_answer(yes);
        }
    }
}

fn size(text: &str) -> Option<(u32, u32)> {
    let (w, h) = text.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (host, port, scale) = (args[0].clone(), args[1].parse().expect("port"), args[2].parse().expect("échelle"));
    let codec = if args[3] == "h264" { Codec::H264 } else { Codec::Hevc };
    let folder = Some(args[4].clone()).filter(|d| d != "-");
    let first = size(&args[5]).expect("taille");
    let app = Arc::new(App { began: Mutex::new(Some(Instant::now())), folder, extension: if codec == Codec::H264 { "h264" } else { "h265" }, ..App::default() });
    let env = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("{k} attendu"));
    let caps = Capabilities { hevc: true, ..Default::default() };
    let session = Session::start(
        SessionParams {
            console_host: host,
            console_port: port,
            user: env("KN_USER"),
            password: env("KN_PASSWORD"),
            console_fingerprint: None,
            device: DeviceInfo { id: "essai-fenetre".into(), name: "Essai fenêtre".into(), kind: "linux".into(), os: "essai".into(), app: "essai".into() },
            mode: Mode { width: first.0, height: first.1, refresh: 60 },
            audio_channels: 0,
            virtual_display: true,
            settings: StreamSettings { codec, yuv444: false, ..StreamSettings::for_profile(Profile::Bureau, caps) },
            auto_reconnect: true,
            gamepad_xbox360: true,
            pad_view: None,
            clipboard: false,
            recovery: Recovery { restart_station: false, ..Default::default() },
            role: SessionRole::Host,
            route: Route::Direct,
            screen_hdr: false,
            screen_luminance: None,
            capabilities: Some(caps),
            account: None,
            title: None,
            direct: false,
        },
        Arc::new(Shared(app.clone())),
    );
    *app.session.lock().unwrap() = Arc::downgrade(&session);
    session.follow(Some(FollowAsk { max_width: 3840, max_height: 2160, scale }));
    session.window_size(first.0, first.1);
    let image = |within: u64| {
        let until = Instant::now() + Duration::from_secs(within);
        while Instant::now() < until && !app.ended.load(Ordering::Relaxed) {
            if app.first.lock().unwrap().is_some() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    };
    if !image(40) {
        app.say("aucune image : fin".into());
        session.stop();
        std::thread::sleep(Duration::from_secs(2));
        std::process::exit(1);
    }
    std::thread::sleep(Duration::from_secs(3));
    for step in &args[6..] {
        if step == "jeu" {
            app.accept.store(true, Ordering::Relaxed);
            continue;
        }
        if step == "adapte" {
            app.adapt.store(true, Ordering::Relaxed);
            continue;
        }
        if step == "pause" {
            std::thread::sleep(Duration::from_secs(10));
            continue;
        }
        let Some((w, h)) = size(step) else { continue };
        let before = app.streams.load(Ordering::Relaxed);
        // Un geste : la fenêtre bouge pendant 300 ms, puis la souris la lâche.
        session.window_dragging(true);
        for i in 1..=6 {
            session.window_size(w - 6 + i, h - 6 + i);
            std::thread::sleep(Duration::from_millis(50));
        }
        session.window_dragging(false);
        let released = Instant::now();
        app.say(format!("— fenêtre lâchée à {w} × {h}"));
        let until = released + Duration::from_secs(20);
        while Instant::now() < until && (app.streams.load(Ordering::Relaxed) == before || app.first.lock().unwrap().is_none()) {
            std::thread::sleep(Duration::from_millis(2));
        }
        match *app.first.lock().unwrap() {
            Some(at) if at > released => app.say(format!("= {w} × {h} : image en {} ms", (at - released).as_millis())),
            _ => app.say(format!("= {w} × {h} : aucune nouvelle image")),
        }
        std::thread::sleep(Duration::from_secs(3));
    }
    session.stop();
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until && !app.ended.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(50));
    }
}
