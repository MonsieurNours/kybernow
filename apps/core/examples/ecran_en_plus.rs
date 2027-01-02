//! L'écran en plus face à une vraie Station, sans fenêtre ni décodeur
//! (docs/ecran-en-plus.md) : l'appareil se propose, l'image arrive dans un
//! fichier, et chaque geste se tape au clavier.
//!
//! ```text
//! KN_USER=… KN_PASSWORD=… ecran_en_plus <adresse> <port> <empreinte> ecran left|right 1366x1024 <dossier>
//! KN_USER=… KN_PASSWORD=… ecran_en_plus <adresse> <port> <empreinte> session - 1920x1080 <dossier>
//! ecran_en_plus <adresse> <port> <empreinte> passage <ouvert.json> - <dossier>
//! KN_USER=… KN_PASSWORD=… ecran_en_plus <adresse> <port> <empreinte> appareil <nom> 2752x2064 <dossier>
//! ```
//!
//! `appareil` (docs/envoyer.md) : à l'accueil, il se présente et accepte tout.
//! `ouvre` : sa session ; `reprendre` : celle d'un autre, ici ; `envoyer` : la
//! sienne, au premier appareil prêt ; `regarder` : celle d'un autre, en direct ;
//! `ferme` : la finir, et rester là. Avec `KN_RELAIS`, tout passe par le relais
//! de la Station : un relais d'essai, jamais l'officiel.
//!
//! `session` : un hôte ordinaire. `passage` : une seconde connexion, sous le nom
//! et le jeton d'un fichier. Puis, une commande par ligne :
//! `souris X Y`, `clic [X Y]`, `bas`, `haut`, `relatif X Y`, `molette Y`,
//! `taille LxH`, `texte …`, `touche HEX…`, `stylet X Y`, `attends S`, `bilan`, `stop`, `coupe` (partir sans prévenir).

use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use kybernow_core::console::{Console, DeviceInfo, Mode};
use kybernow_core::input::{Clock, InputPipeline, InputPlatform, MonotonicClock, Options, PenInput, PointerLayer};
use kybernow_core::latency::now_micros;
use kybernow_core::media::{Packet, PacketHandler};
use kybernow_core::near::{Computer, DeviceInfoEq, Hello, Listener, Mine, Moved, News, Opened, Place, Reply, Size, Watch, What};
use kybernow_core::profile::{Capabilities, Codec, Profile, StreamSettings};
use kybernow_core::session::{Notice, Platform, Recovery, Route, Session, SessionParams, SessionRole, Status};
use kynput_rs::MouseButtonType;
use kyvlcplayer::WindowHandle;

/// Les images depuis le dernier `bilan`.
#[derive(Default)]
struct Count {
    since: Option<Instant>,
    last: Option<Instant>,
    frames: u32,
    keys: u32,
    bytes: usize,
    holes: u32,
    /// En-têtes de flux : un de plus quand la Station refait sa chaîne.
    heads: u32,
    /// Écarts entre deux images, en millisecondes.
    gaps: Vec<f64>,
}

struct App {
    began: Instant,
    session: Mutex<Weak<Session>>,
    held: Mutex<Option<Arc<Session>>>,
    device: Mutex<Option<Home>>,
    display: Mutex<(u32, u32, u32)>,
    input: Mutex<Option<Arc<InputPipeline>>>,
    count: Mutex<Count>,
    first: AtomicBool,
    sound: AtomicU32,
    ended: AtomicBool,
    /// Il regarde seulement, depuis son accueil : il peut encore recevoir.
    looking: AtomicBool,
    folder: String,
    file: Mutex<Option<std::fs::File>>,
}

impl App {
    fn say(&self, text: impl std::fmt::Display) {
        println!("{:8.3}  {:?}  {text}", self.began.elapsed().as_secs_f64(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis());
        let _ = std::io::stdout().flush();
    }

    fn report(&self) {
        let c = std::mem::take(&mut *self.count.lock().unwrap());
        let sound = self.sound.swap(0, Ordering::Relaxed);
        let Some(since) = c.since else { return self.say(format!("bilan : aucune image, {sound} paquets de son")) };
        let secs = since.elapsed().as_secs_f64();
        let mut g = c.gaps;
        g.sort_by(f64::total_cmp);
        let at = |q: f64| g.get(((g.len().max(1) - 1) as f64 * q) as usize).copied().unwrap_or(0.0);
        self.say(format!(
            "bilan : {} images en {secs:.1} s ({:.1}/s), {} clés, {:.2} Mbit/s, {} trous, {} en-têtes ; écart médian {:.1} ms, 99 % {:.1} ms, pire {:.1} ms ; {sound} paquets de son",
            c.frames, f64::from(c.frames) / secs, c.keys, c.bytes as f64 * 8.0 / 1e6 / secs, c.holes, c.heads, at(0.5), at(0.99), at(1.0)
        ));
    }
}

/// Un appareil à l'accueil ou en session, et ce qu'il sait de l'ordinateur.
struct Home {
    console: Arc<Console>,
    params: SessionParams,
    hello: Hello,
    watch: Option<Watch>,
    news: News,
    done: Vec<String>,
}

impl App {
    fn start(self: &Arc<Self>, params: SessionParams) {
        self.first.store(false, Ordering::Relaxed);
        self.ended.store(false, Ordering::Relaxed);
        self.looking.store(params.is_near(), Ordering::Relaxed);
        let session = Session::start(params, Arc::new(Shared(self.clone())));
        *self.session.lock().unwrap() = Arc::downgrade(&session);
        *self.held.lock().unwrap() = Some(session);
        self.present();
    }

    /// Libre, il peut recevoir ; en session, il répond seulement pour la sienne.
    fn present(&self) {
        let busy = self.held.lock().unwrap().is_some() && !self.ended.load(Ordering::Relaxed) && !self.looking.load(Ordering::Relaxed);
        if let Some(h) = self.device.lock().unwrap().as_ref() {
            let hello = Hello { can: if busy { vec![] } else { vec![What::Session, What::Live] }, ..h.hello.clone() };
            if let Some(w) = &h.watch {
                w.present(hello);
            }
        }
    }

    fn with<T>(&self, f: impl FnOnce(&mut Home) -> T) -> T {
        f(self.device.lock().unwrap().as_mut().expect("rôle « appareil »"))
    }

    /// Acceptée : son jeton ouvre la session ici.
    fn receive(self: &Arc<Self>, mine: &Mine) {
        let Some(ticket) = &mine.ticket else { return };
        if self.with(|h| h.done.contains(&mine.id)) {
            return;
        }
        let (console, params) = self.with(|h| {
            h.done.push(mine.id.clone());
            (h.console.clone(), h.params.clone())
        });
        match console.near_open(ticket) {
            Ok(opened) => {
                self.say(format!("jeton échangé : {opened:?}, format {:?}", mine.image));
                if opened.what == What::Live {
                    self.start(SessionParams::live(params, opened).expect("format lisible"));
                } else {
                    self.start(SessionParams::passage(params, opened));
                }
            }
            Err(e) => self.say(format!("jeton refusé : {e:?}")),
        }
    }

    fn ask(self: &Arc<Self>, what: What) {
        let (console, to) = self.with(|h| {
            let ready = h.news.devices.iter().flatten().find(|d| d.can.contains(&What::Session) && !d.busy);
            let there = h.news.session.as_ref().and_then(|s| s.id.clone());
            (h.console.clone(), if what == What::Live { there } else { ready.map(|d| d.id.clone()) })
        });
        self.say(format!("demande {what:?} à {to:?}"));
        match console.near_ask(to.as_deref().filter(|_| what != What::Bring), what, Place::Right, None) {
            Ok(mine) => self.receive(&mine),
            Err(e) => self.say(format!("demande refusée : {e:?}")),
        }
    }
}

struct Ears(Weak<App>);

impl Listener for Ears {
    fn on_near(&self, _: &str, news: Option<News>) {
        let (Some(app), Some(news)) = (self.0.upgrade(), news) else { return };
        let before = app.with(|h| std::mem::replace(&mut h.news, news.clone()));
        if news.session != before.session {
            app.say(format!("en session là-bas : {:?}", news.session));
        }
        if news.watched != before.watched {
            app.say(format!("regardé par : {:?}", news.watched.iter().map(|w| &w.name).collect::<Vec<_>>()));
        }
        for m in news.asked.iter().filter(|m| !before.asked.contains(m)) {
            app.say(format!("demande {} : {:?} {:?}", m.id, m.state, m.end));
        }
        // Hors du fil de l'attente, qui doit repartir aussitôt.
        std::thread::spawn(move || {
            if let Some(ask) = news.ask.as_ref().filter(|a| app.with(|h| !h.done.contains(&a.id))) {
                app.with(|h| h.done.push(ask.id.clone()));
                let console = app.with(|h| h.console.clone());
                app.say(format!("accepte {:?}, s'arrêtera : {:?}", ask.what, ask.stops));
                // Un accord gardé : les deux appareils se voient ensuite dans leurs listes.
                match console.near_answer(&ask.id, Reply::Always) {
                    Ok(mine) => {
                        app.with(|h| h.done.retain(|d| *d != ask.id));
                        app.receive(&mine);
                    }
                    Err(e) => app.say(format!("réponse refusée : {e:?}")),
                }
            }
            for m in &news.asked {
                app.receive(m);
            }
        });
    }
}

struct Shared(Arc<App>);
struct Video(Arc<App>);
/// Le son ne fait que se compter.
struct Sound(Arc<App>);
struct Inputs;
impl InputPlatform for Inputs {}

impl PacketHandler for Sound {
    fn packet(&self, packet: Packet<'_>) {
        if matches!(packet, Packet::Media { is_config: false, .. }) {
            self.0.sound.fetch_add(1, Ordering::Relaxed);
        }
    }
}

impl PacketHandler for Video {
    fn packet(&self, packet: Packet<'_>) {
        let Packet::Media { is_config, is_key, pts, data, .. } = packet else {
            if matches!(packet, Packet::Hole { .. }) {
                self.0.count.lock().unwrap().holes += 1;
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
            self.0.count.lock().unwrap().heads += 1;
            return;
        }
        if is_key && !self.0.first.swap(true, Ordering::Relaxed) {
            self.0.say("première image");
        }
        let at = Instant::now();
        {
            let mut c = self.0.count.lock().unwrap();
            c.since.get_or_insert(at);
            if let Some(last) = c.last.replace(at) {
                c.gaps.push((at - last).as_secs_f64() * 1000.0);
            }
            (c.frames, c.keys, c.bytes) = (c.frames + 1, c.keys + u32::from(is_key), c.bytes + data.len());
        }
        if let Some(s) = self.0.session.lock().unwrap().upgrade() {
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
        *self.0.file.lock().unwrap() = std::fs::File::create(format!("{}/flux.h265", self.0.folder)).ok();
        Arc::new(Video(self.0.clone()))
    }
    fn audio_handler(&self) -> Option<Arc<dyn PacketHandler>> {
        Some(Arc::new(Sound(self.0.clone())))
    }
    fn input_pipeline(&self) -> kynput_rs::Pipeline {
        let (id, w, h) = *self.0.display.lock().unwrap();
        let clock: Arc<dyn Clock> = Arc::new(MonotonicClock::new());
        let options = Options { display_id: id, host_size: (w, h), clipboard: None, gamepads_from_app: true };
        let pipeline = InputPipeline::new(options, Arc::new(PointerLayer::new(clock.clone(), true)), Arc::new(Inputs), clock);
        let kynput = pipeline.kynput();
        *self.0.input.lock().unwrap() = Some(pipeline);
        kynput
    }
    fn on_status(&self, status: &Status) {
        self.0.ended.fetch_or(matches!(status, Status::Ended { .. }), Ordering::Relaxed);
        self.0.say(format!("état : {status:?}"));
        if matches!(status, Status::Ended { .. }) {
            self.0.present();
        }
    }
    fn on_display(&self, d: &kyclient::Display) {
        *self.0.display.lock().unwrap() = (d.id, d.width.unsigned_abs(), d.height.unsigned_abs());
        self.0.say(format!("écran {} : {} × {} en ({}, {})", d.id, d.width, d.height, d.x, d.y));
    }
    fn on_mode(&self, mode: Mode, _: bool) {
        self.0.say(format!("mode : {} × {} à {} Hz", mode.width, mode.height, mode.refresh));
    }
    fn on_stream_stopped(&self) {
        self.0.say("image arrêtée");
    }
    fn on_passage(&self, step: &kybernow_core::passage::Step) {
        self.0.say(format!("passage : {step:?}"));
    }
    fn on_moved(&self, moved: &Moved) {
        self.0.say(format!("la session continue sur {}", moved.to.name));
    }
    fn on_notice(&self, notice: &Notice) {
        self.0.say(format!("avis : {notice:?}"));
    }
}

fn size(text: &str) -> (u32, u32) {
    text.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).unwrap_or((1920, 1080))
}

/// L'appareil se présente, se propose comme écran et échange son jeton.
fn become_display(app: &App, console: &Console, place: Place, (width, height): (u32, u32)) -> Opened {
    let device = DeviceInfo { id: "essai-ecran".into(), name: "Essai écran".into(), kind: "tablet".into(), os: "essai".into(), app: "essai".into() };
    let hello = Hello { device: DeviceInfoEq(device), screen: Some(Size { width, height, refresh: 60, hdr: false }), can: vec![What::Screen] };
    let news = console.near(&hello, "", true).unwrap_or_else(|e| panic!("se présenter : {e:?}"));
    app.say(format!("présenté ; écran déjà en place : {}", news.extra.is_some()));
    let mine = console.near_ask(None, What::Screen, place, None).unwrap_or_else(|e| panic!("se proposer : {e:?}"));
    app.say(format!("demande : {:?}", mine.state));
    let ticket = mine.ticket.unwrap_or_else(|| {
        // Un autre appareil est en session : c'est à lui de dire oui.
        for _ in 0..12 {
            let news = console.near(&hello, "", false).unwrap_or_else(|e| panic!("attendre : {e:?}"));
            if let Some(m) = news.asked.iter().find(|m| m.id == mine.id) {
                app.say(format!("demande : {:?} {:?}", m.state, m.end));
                if let Some(t) = &m.ticket {
                    return t.clone();
                }
            }
            std::thread::sleep(Duration::from_secs(5));
        }
        panic!("personne n'a répondu")
    });
    let asked = Instant::now();
    let opened = console.near_open(&ticket).unwrap_or_else(|e| panic!("ouvrir : {e:?}"));
    app.say(format!("écran créé en {} ms : {:?}", asked.elapsed().as_millis(), opened));
    opened
}

/// Le journal du cœur et de Kyber, avec `KN_LOG=info` (ou `debug`).
struct Journal;
impl log::Log for Journal {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }
    fn log(&self, r: &log::Record) {
        println!("          [{} {}] {}", r.level(), r.target(), r.args());
    }
    fn flush(&self) {}
}

fn main() {
    if let Some(level) = std::env::var("KN_LOG").ok().and_then(|l| l.parse().ok()) {
        let _ = log::set_logger(&Journal).map(|()| log::set_max_level(level));
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [host, port, print, what, how, dims, folder] = args.as_slice() else { panic!("sept arguments attendus") };
    let port: u16 = port.parse().expect("port");
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    // Une clé à cet essai, une par rôle et par nom d'appareil.
    let named = if what == "appareil" { how.as_str() } else { "" };
    kybernow_tunnel::device::set_local(&[named.bytes().fold(what.len() as u8, |a, b| a.wrapping_mul(31).wrapping_add(b)); 32], "essai");
    let app = Arc::new(App {
        began: Instant::now(),
        session: Mutex::default(),
        held: Mutex::default(),
        device: Mutex::default(),
        display: Mutex::default(),
        input: Mutex::default(),
        count: Mutex::default(),
        first: AtomicBool::new(false),
        sound: AtomicU32::new(0),
        looking: AtomicBool::new(false), ended: AtomicBool::new(false),
        folder: folder.clone(),
        file: Mutex::default(),
    });
    let caps = Capabilities { hevc: true, ..Default::default() };
    let (width, height) = size(dims);
    let params = SessionParams {
        console_host: host.clone(),
        console_port: port,
        user: env("KN_USER"),
        password: env("KN_PASSWORD"),
        console_fingerprint: Some(print.clone()),
        device: DeviceInfo { id: format!("essai-{what}{named}"), name: if named.is_empty() { format!("Essai {what}") } else { named.into() }, kind: "linux".into(), os: "essai".into(), app: "essai".into() },
        mode: Mode { width, height, refresh: 60 },
        audio_channels: env("KN_SON").parse().unwrap_or(if what == "session" { 2 } else { 0 }),
        direct: false,
        virtual_display: env("KN_VIRTUEL") != "0",
        settings: StreamSettings { codec: Codec::parse(&env("KN_CODEC")).unwrap_or(Codec::Hevc), yuv444: false, ..StreamSettings::for_profile(Profile::Bureau, caps) },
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
        pad_view: None,
    };
    let params = match what.as_str() {
        "appareil" => {
            let console = Console::new(host, port, &env("KN_USER"), &env("KN_PASSWORD"), Some(print.clone()));
            let (console, params) = if env("KN_RELAIS").is_empty() {
                (Arc::new(console), params)
            } else {
                let relay = console.info().expect("info").relay.expect("relais réglé");
                assert!(!relay.server.contains("kybernow.app"), "jamais le relais officiel");
                let route = relay.route(print).expect("route");
                app.say(format!("par le relais {}", route.server.split('#').next().unwrap_or_default()));
                (Arc::new(console.with_relay(Some(route.clone()))), SessionParams { route: Route::Relay(route), ..params })
            };
            let hello = Hello { device: DeviceInfoEq(params.device.clone()), screen: None, can: vec![What::Session, What::Live] };
            *app.device.lock().unwrap() = Some(Home { console: console.clone(), params: params.clone(), hello: hello.clone(), watch: None, news: News::default(), done: vec![] });
            let watch = Watch::start(vec![Computer { id: "1".into(), console }], hello, Arc::new(Ears(Arc::downgrade(&app))));
            watch.look(true);
            watch.shows_watchers();
            app.with(|h| h.watch = Some(watch));
            params
        }
        "ecran" => {
            let console = Console::new(host, port, &env("KN_USER"), &env("KN_PASSWORD"), Some(print.clone()));
            let place = if how == "left" { Place::Left } else { Place::Right };
            SessionParams::near(params, become_display(&app, &console, place, (width, height)))
        }
        "passage" => SessionParams::near(params, serde_json::from_str(&std::fs::read_to_string(how).expect("fichier")).expect("ouvert.json")),
        _ => params,
    };
    if what != "appareil" {
        app.start(params);
    }

    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let words: Vec<&str> = line.split_whitespace().collect();
        let number = |i: usize| words.get(i).and_then(|w| w.parse::<f64>().ok()).unwrap_or(0.0);
        app.say(format!("> {line}"));
        let input = app.input.lock().unwrap().clone();
        match (words.first().copied(), input) {
            (Some("attends"), _) => std::thread::sleep(Duration::from_secs_f64(number(1))),
            (Some("bilan"), _) => app.report(),
            (Some("stop"), _) => break,
            (Some("ouvre"), _) => {
                let params = app.with(|h| h.params.clone());
                app.start(params);
            }
            (Some("reprendre"), _) => app.ask(What::Bring),
            (Some("envoyer"), _) => app.ask(What::Session),
            (Some("regarder"), _) => app.ask(What::Live),
            (Some("ferme"), _) => {
                if let Some(s) = app.held.lock().unwrap().take() {
                    s.stop();
                }
            }
            (Some("coupe"), _) => std::process::exit(9),
            (Some("taille"), _) => {
                let (width, height) = size(words.get(1).copied().unwrap_or_default());
                if let Some(session) = app.session.lock().unwrap().upgrade() {
                    session.set_mode(Mode { width, height, refresh: 60 });
                }
            }
            (Some("souris"), Some(i)) => i.mouse(number(1) as i16, number(2) as i16),
            (Some("clic"), Some(i)) => {
                if words.len() > 2 {
                    i.mouse(number(1) as i16, number(2) as i16);
                }
                i.mouse_button(MouseButtonType::Left, true);
                std::thread::sleep(Duration::from_millis(60));
                i.mouse_button(MouseButtonType::Left, false);
            }
            (Some("bas"), Some(i)) => i.mouse_button(MouseButtonType::Left, true),
            (Some("haut"), Some(i)) => i.mouse_button(MouseButtonType::Left, false),
            (Some("relatif"), Some(i)) => {
                i.set_relative(true);
                i.mouse_move(number(1) as i16, number(2) as i16);
                i.set_relative(false);
            }
            (Some("molette"), Some(i)) => i.wheel(0.0, number(1) as f32),
            // Touches par leur code : `touche 38` seule, `touche 38 f` tenue puis l'autre.
            (Some("touche"), Some(i)) => {
                let keys: Vec<u16> = words[1..].iter().filter_map(|w| u16::from_str_radix(w, 16).ok()).collect();
                keys.iter().for_each(|k| i.key(*k, true));
                std::thread::sleep(Duration::from_millis(80));
                keys.iter().rev().for_each(|k| i.key(*k, false));
            }
            (Some("stylet"), Some(i)) => {
                let pen = |in_range, contact| PenInput { in_range, contact, pressure: if contact { 0.5 } else { 0.0 }, tilt: None, rotation: None, eraser: false, barrel: false };
                let sent = [pen(true, false), pen(true, true), pen(true, false), pen(false, false)].map(|p| {
                    std::thread::sleep(Duration::from_millis(40));
                    i.pen_on(None, number(1) as i16, number(2) as i16, &p)
                });
                app.say(format!("stylet parti : {sent:?}"));
            }
            (Some("texte"), Some(i)) => i.type_text(line.trim_start_matches("texte").trim()),
            (Some(_), None) => app.say("pas encore de commandes"),
            _ => {}
        }
    }
    app.report();
    let Some(session) = app.held.lock().unwrap().take() else { return };
    session.stop();
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until && !app.ended.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(50));
    }
}
