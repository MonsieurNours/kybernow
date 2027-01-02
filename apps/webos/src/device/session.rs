//! Une session vue du téléviseur : ce que webOS fournit au cœur
//! (`session::Platform`) et les rappels vers la boucle principale, comme le
//! pont JNI d'Android (apps/android/jni/src/session.rs).

pub use kybernow_core::relay::session_end_text as relay_failure_text;
pub use kybernow_core::share::join_relays;
pub use kybernow_ui::from_core::{core_quality, core_role, relay_of, role_of};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock, Weak};

use kybernow_core::console::{DeviceInfo, Mode};
use kybernow_core::input::keymap;
use kybernow_core::input::pad_extras::EFFECT_SIZE;
use kybernow_core::input::{Clock, GamepadRumble, InputPipeline, InputPlatform, MonotonicClock, Options, PadId, PadKey, PointerLayer};
use kybernow_core::kynput_rs::Pipeline;
use kybernow_core::latency::Second;
use kybernow_core::media::PacketHandler;
use kybernow_core::profile::{Capabilities, Codec, Profile as CoreProfile, StreamSettings};
use kybernow_core::relay::{RelayInfo, RelayRoute, RouteInfo, RouteTransport};
use kybernow_core::session::{Notice, Platform, Recovery, Session, SessionParams, SessionRole, Status};
use kybernow_core::share::{self, ShareEnd, ShareState};
use kybernow_core::{Display, WindowHandle};
use kybernow_rules::limits::{self, Device};

use super::ndl;
use super::media::{AudioSink, VideoSink};
use super::Event;
use crate::app::{PathKind, RouteUi, ShareGuest, ShareView};
use crate::model::{Host, Profile};

/// Ce que partagent la session, ses flux et la boucle principale.
pub struct Shared {
    tx: Mutex<Sender<Event>>,
    session: OnceLock<Weak<Session>>,
    pub pointer: Arc<PointerLayer>,
    clock: Arc<MonotonicClock>,
    pub input: Mutex<Option<Arc<InputPipeline>>>,
    display: Mutex<(u32, u32, u32)>,
    mode: Mutex<Mode>,
    refresh: AtomicU32,
    has_audio: bool,
    /// Son 5.1, décodé par l'app.
    surround: bool,
    /// … encodé en E-AC-3.
    dolby: bool,
    pub combo_enabled: AtomicBool,
    /// « Ctrl agit comme ⌘ » (face à une Station Mac) : donné à chaque chaîne d'entrées, qui échange Ctrl et ⊞
    /// des touches tapées.
    control_as_command: AtomicBool,
    codec: Mutex<String>,
    /// Le format demandé à l'ordinateur (`Codec::fourcc` ; 0 : inconnu, invité ou console) : le fil de l'image l'ouvre
    /// d'office si Kyber ne l'annonce pas (`FrameFlow::new`).
    wanted: AtomicU32,
    /// La session demande le HDR (réglage, écran du téléviseur, décodeur) ;
    /// le cœur dit ensuite ce que l'ordinateur a obtenu (`Platform::on_hdr`).
    hdr_expected: AtomicBool,
    /// La latence étape par étape au journal, toutes les 5 s.
    chain: Mutex<crate::journal::Chain>,
    /// Décodage et affichage mesurés par l'app, image par image (le trajet d'une image sans mesures de l'ordinateur).
    local: Mutex<crate::journal::Local>,
    /// Une partie sur une console PlayStation (`super::playstation`) : ses images clés et sa première image montrée.
    pub console: OnceLock<Arc<dyn ConsoleHooks>>,
    /// Une première image a été acceptée par le décodeur : la session s'ouvre.
    pub shown: AtomicBool,
    /// Le titre ouvert avec la session et l'ordinateur, pour dire où il en est.
    title: Option<(String, String)>,
    /// La session d'un autre appareil est à celui-ci : su ici avant l'interface.
    pub taken: AtomicBool,
}

/// Ce que l'image d'une partie sur une console dit à la partie (le fil de l'image de NDL est le même que pour un
/// ordinateur).
pub trait ConsoleHooks: Send + Sync {
    /// `true` : le décodeur a perdu sa référence, une image clé est demandée à la console ; `false` : retrouvée.
    fn keyframe(&self, lost: bool);
    /// Une image donnée à NDL et acceptée.
    fn frame_shown(&self);
}

impl Shared {
    pub fn session(&self) -> Option<Arc<Session>> {
        self.session.get().and_then(Weak::upgrade)
    }

    fn send(&self, e: Event) {
        let _ = self.tx.lock().unwrap().send(e);
        super::sdl::wake_main();
    }

    pub fn video_size(&self) -> (u32, u32) {
        let m = self.mode.lock().unwrap();
        if m.width > 0 && m.height > 0 { (m.width, m.height) } else { (1920, 1080) }
    }

    pub fn host_size(&self) -> (u32, u32) {
        let d = self.display.lock().unwrap();
        if d.1 > 0 && d.2 > 0 { (d.1, d.2) } else { self.video_size() }
    }

    /// Une image donnée à NDL : décodage (reçue → acceptée) et affichage estimé, en µs.
    pub fn frame_times(&self, decode_us: i64, display_us: i64) {
        self.local.lock().unwrap().add(decode_us as f64 / 1000.0, display_us as f64 / 1000.0);
    }

    pub fn frame_period_micros(&self) -> i64 {
        1_000_000 / self.refresh.load(Ordering::Relaxed).max(24) as i64
    }

    /// « Ctrl agit comme ⌘ » : pour les chaînes d'entrées à venir (reconnexion) et celle en cours (réglage changé en
    /// session).
    pub fn set_control_as_command(&self, on: bool) {
        self.control_as_command.store(on, Ordering::Relaxed);
        if let Some(p) = self.current_input() {
            p.set_control_as_command(on);
        }
    }

    pub fn current_input(&self) -> Option<Arc<InputPipeline>> {
        self.input.lock().unwrap().clone()
    }

    pub fn set_codec(&self, name: &str) {
        *self.codec.lock().unwrap() = name.to_string();
    }

    pub fn codec(&self) -> String {
        self.codec.lock().unwrap().clone()
    }

    pub fn wanted_fourcc(&self) -> u32 {
        self.wanted.load(Ordering::Relaxed)
    }

    /// Les réglages changés en session (profil) : le format qu'ils demandent.
    pub fn set_wanted(&self, settings: &StreamSettings) {
        self.wanted.store(settings.codec.fourcc(), Ordering::Relaxed);
    }

    /// Un flux HEVC Main 10 sans métadonnées HDR10 est pris pour du HDR
    /// seulement si la session l'attend (`crate::hdr::decide`).
    pub fn hdr_expected(&self) -> bool {
        self.hdr_expected.load(Ordering::Relaxed)
    }

    /// Ce que la session attend, à chaque démarrage de l'image (`Platform::on_hdr`) et quand l'interrupteur change.
    pub fn set_hdr_expected(&self, on: bool) {
        self.hdr_expected.store(on, Ordering::Relaxed);
    }

    pub fn decoder_failed(&self, e: &str) {
        self.send(Event::DecoderFailed(e.to_string()));
    }

    /// Le `Shared` d'une partie sur une console : pas de session Kyber, pas de pointeur ; l'image et le son passent par
    /// les mêmes fils (NDL, SDL) que pour un ordinateur.
    pub fn for_console(tx: Sender<Event>, refresh: u32, hdr: bool, hooks: Arc<dyn ConsoleHooks>) -> Arc<Shared> {
        let clock = Arc::new(MonotonicClock::new());
        let s = Arc::new(Shared {
            tx: Mutex::new(tx),
            session: OnceLock::new(),
            pointer: Arc::new(PointerLayer::new(clock.clone(), true)),
            clock,
            input: Mutex::new(None),
            display: Mutex::new((0, 1920, 1080)),
            mode: Mutex::new(Mode { width: 1920, height: 1080, refresh: 60 }),
            refresh: AtomicU32::new(refresh),
            has_audio: true,
            surround: false,
            dolby: false,
            combo_enabled: AtomicBool::new(false),
            control_as_command: AtomicBool::new(false),
            codec: Mutex::new(String::new()),
            wanted: AtomicU32::new(0),
            hdr_expected: AtomicBool::new(hdr),
            chain: Mutex::new(crate::journal::Chain::default()),
            local: Mutex::new(crate::journal::Local::default()),
            console: OnceLock::new(),
            shown: AtomicBool::new(false),
            taken: AtomicBool::new(false),
            title: None,
        });
        let _ = s.console.set(hooks);
        s
    }

    /// La définition du flux d'une console (le chargement de NDL la prend).
    pub fn set_video_size(&self, width: u32, height: u32) {
        let mut m = self.mode.lock().unwrap();
        m.width = width;
        m.height = height;
        *self.display.lock().unwrap() = (0, width, height);
    }

    pub fn console_keyframe(&self, lost: bool) {
        if let Some(c) = self.console.get() {
            c.keyframe(lost);
        }
    }

    pub fn console_frame_shown(&self) {
        if let Some(c) = self.console.get() {
            c.frame_shown();
        }
    }
}

struct WebOsPlatform(Arc<Shared>);

impl Platform for WebOsPlatform {
    fn window_handle(&self) -> WindowHandle {
        // L'image et le son vont à l'app : Kyber ne crée pas de lecteur VLC.
        WindowHandle::Xlib(0)
    }

    fn video_handler(&self) -> Arc<dyn PacketHandler> {
        VideoSink::new(self.0.clone())
    }

    fn audio_handler(&self) -> Option<Arc<dyn PacketHandler>> {
        self.0.has_audio.then(|| AudioSink::new(self.0.surround, self.0.dolby) as Arc<dyn PacketHandler>)
    }

    fn input_pipeline(&self) -> Pipeline {
        let (id, w, h) = *self.0.display.lock().unwrap();
        let callbacks: Arc<dyn InputPlatform> = Arc::new(InputCallbacks(self.0.clone()));
        let clock: Arc<dyn Clock> = self.0.clock.clone();
        let pipeline = InputPipeline::new(
            Options { display_id: id, host_size: (w, h), clipboard: None, gamepads_from_app: true },
            self.0.pointer.clone(),
            callbacks,
            clock,
        );
        pipeline.combo().set_enabled(self.0.combo_enabled.load(Ordering::Relaxed));
        pipeline.set_control_as_command(self.0.control_as_command.load(Ordering::Relaxed));
        if let Err(e) = pipeline.spawn_driver() {
            log::error!("entrées : fil des minuteries impossible ({e})");
        }
        let kynput = pipeline.kynput();
        if let Some(old) = self.0.input.lock().unwrap().replace(pipeline) {
            old.stop();
            old.wake();
        }
        // Les manettes ne sont annoncées qu'une fois la liaison prête
        // (`connected`) : une seule annonce par liaison (deux annonces du même
        // joueur recréent sa manette virtuelle sur l'ordinateur).
        kynput
    }

    fn on_status(&self, status: &Status) {
        if matches!(status, Status::Ended { .. }) {
            self.0.pointer.reset();
        }
        self.0.send(Event::Status(status.clone()));
    }

    fn on_display(&self, d: &Display) {
        *self.0.display.lock().unwrap() = (d.id, d.width.max(0) as u32, d.height.max(0) as u32);
        self.0.pointer.set_host_size((d.width as f64, d.height as f64));
    }

    fn on_mode(&self, mode: Mode, _virtual_display: bool) {
        *self.0.mode.lock().unwrap() = mode;
        self.0.send(Event::Mode(mode));
    }

    fn on_stream_stopped(&self) {
        if let Some(p) = self.0.input.lock().unwrap().take() {
            p.stop();
            p.wake();
        }
    }

    fn on_input_connected(&self) {
        if let Some(p) = self.0.current_input() {
            p.network_connected();
        }
        self.0.pointer.resend_held();
    }

    fn on_second(&self, s: &Second) {
        // Ce que le décodeur a vraiment chargé (le flux HDR, lu dans le flux).
        let hdr = super::ndl::loaded_hdr();
        let chain = s.chain.map(|c| c.all());
        if let Some(line) = self.0.chain.lock().unwrap().add(s.latency_ms, chain, hdr) {
            log::info!("{line}");
        }
        let path = crate::journal::path(chain, self.0.local.lock().unwrap().take());
        self.0.send(Event::Second {
            latency_ms: s.latency_ms,
            fps: s.displayed as f64,
            mbps: s.bytes as f64 * 8.0 / 1e6,
            lost: s.lost_frames + s.holes,
            codec: self.0.codec(),
            hdr,
            path,
            counts: (s.lost_frames, s.lost_packets, s.keyframe_requests),
            aim: s.target.map(|t| {
                use kybernow_core::adaptive::{TargetBitrate, TargetReason};
                (TargetBitrate::mbps(t.bitrate), TargetBitrate::mbps(t.profile), matches!(t.reason, TargetReason::Lowered | TargetReason::Fallback))
            }),
            rtt_ms: s.rtt_ms,
            measured: (s.displayed > 0).then(|| f64::from(s.measured) * 100.0 / f64::from(s.displayed)),
        });
    }

    /// À chaque démarrage de l'image : l'écran du téléviseur est-il en HDR ? Le fil de l'image n'en tient compte que
    /// pour un flux HEVC Main 10 sans métadonnées (`crate::hdr::decide`) : c'est le flux qui décide.
    fn on_hdr(&self, hdr: &[bool]) {
        let on = hdr.first().copied().unwrap_or(false);
        log::info!("session : image {} d'après la Station", if on { "en HDR" } else { "en SDR" });
        self.0.set_hdr_expected(on);
    }

    fn on_stream_lost(&self, text: &str) {
        self.0.send(Event::Notice(text.to_string()));
    }

    fn on_game_fullscreen(&self, game: bool) {
        self.0.send(Event::GameFullscreen(game));
    }

    fn on_notice(&self, notice: &Notice) {
        use crate::i18n::tr;
        let msg = match notice {
            Notice::Relaunched => tr("Image relancée", "Picture restarted").to_string(),
            Notice::ModeChanged { width, height, .. } => format!("{} {width} × {height}", tr("L'ordinateur est passé en", "The computer switched to")),
            Notice::Fallback { bitrate_mbps, .. } => format!("{} {bitrate_mbps} Mbit/s", tr("Image allégée :", "Lighter picture:")),
            Notice::Adapting { width, height } => format!("{} {width} × {height}…", tr("Écran virtuel adapté :", "Adapting virtual display:")),
            Notice::Adapted { width, height } => format!("{} {width} × {height}", tr("Écran virtuel :", "Virtual display:")),
            Notice::AdaptFailed { error } => error.clone(),
            Notice::RestoreOffer { .. } => return,
            Notice::HdrRefused => kybernow_core::profile::hdr_refused_text(kybernow_core::i18n::current()),
            // PyroWave : « Définition ramenée à {l} × {h} pour tenir dans {n} Mbit/s. » ; rien quand elle revient.
            Notice::ResolutionLowered { lowered: Some(l) } => l.text(kybernow_core::i18n::current()),
            Notice::ResolutionLowered { lowered: None } => return,
            // PyroWave : l'app du téléviseur ne le propose pas (pas de « Passer en HEVC ») ; l'avis ne la concerne pas.
            Notice::PyroWaveStrained => return,
            // L'image a été refusée au départ : le débit qui passe devient le plafond de cet ordinateur (gardé par
            // l'app pour les sessions suivantes), sans texte à l'écran.
            Notice::EncoderCeiling { mbps } => {
                self.0.send(Event::EncoderCeiling(*mbps));
                return;
            }
        };
        self.0.send(Event::Notice(msg));
    }

    // KyberNow Share. Hôte : la liste des invités arrive avec le signe de vie.
    fn on_guests(&self, state: Option<&ShareState>) {
        self.0.send(Event::Guests(state.and_then(share_view)));
    }

    /// Invité : son rôle au départ (`previous` nul), puis chaque changement de l'hôte. Les entrées le
    /// suivent déjà (le cœur) : l'interface montre l'avis et ce que le rôle ouvre.
    fn on_share_role(&self, role: share::ShareRole, previous: Option<share::ShareRole>) {
        self.0.send(Event::ShareRole { role: role_of(role), previous: previous.map(role_of) });
    }

    /// Invité : c'est le partage qui finit la session ; le texte est aussi la raison de la fin
    /// (`Status::Ended`), que l'écran de fin montre : ici, seulement le journal.
    fn on_share_end(&self, end: &ShareEnd, text: &str) {
        self.0.send(Event::ShareEnd(end.kind().to_string(), text.to_string()));
    }

    /// Invité : l'image qu'il reçoit, au départ puis à chaque changement (signe de vie, réponse à un changement de
    /// qualité). Le menu en montre la qualité (`label`, nul tant que Kyber n'en sait pas la taille) ; `notice` est
    /// l'avis bref de la Station, dans la langue de l'app (« Image allégée pour suivre. »).
    fn on_share_image(&self, image: &share::ShareImage, _previous: Option<&share::ShareImage>, notice: Option<&str>) {
        self.0.send(Event::ShareImage { label: image.label(), notice: notice.map(str::to_string) });
    }

    /// Par où passe la session, au départ puis quand le chemin change (par le relais : repli TCP, allers-retours).
    /// Le menu en fait sa tuile « Par le relais », les statistiques leur ligne « Chemin ».
    fn on_route(&self, route: &RouteInfo) {
        self.0.send(Event::Route(route_of(route)));
    }

    /// La connexion directe hors de chez soi, à chaque changement, et l'avis du changement de chemin (texte du cœur).
    fn on_direct(&self, state: kybernow_core::direct::DirectState) {
        self.0.send(Event::Direct(state));
    }
    fn on_direct_notice(&self, text: &str) {
        self.0.send(Event::Title(text.to_string()));
    }

    /// Par le relais, la session finit parce que l'ordinateur n'est pas joignable hors de chez soi : l'erreur typée
    /// (accès coupé dans Admin, éteint ou en veille, relais muet), juste avant `Status::Ended`. C'est elle qui choisit
    /// le texte de la fin (`relay_failure_text`), jamais le texte d'Admin.
    fn on_relay_error(&self, error: &kybernow_core::relay::RelayError, _text: &str) {
        self.0.send(Event::RelayError(error.clone()));
    }

    /// Prêt de l'ordinateur, hôte : la vue du prêt du signe de vie, quand elle change.
    fn on_lend(&self, lend: Option<&kybernow_core::lend::LendView>) {
        self.0.send(Event::Lend(lend.map(super::jobs::lend_view)));
    }

    /// Emprunt : le préavis de 2 minutes (« {hôte} reprend l'ordinateur dans 2 min : sauvegardez votre partie. »).
    fn on_lend_notice(&self, notice: &kybernow_core::lend::LendNotice, text: &str) {
        self.0.send(Event::LendNotice { text: text.to_string(), at: notice.at });
    }

    /// Emprunt : le prêt finit la session, juste avant sa fin (le texte est aussi la raison de `Status::Ended`).
    fn on_lend_end(&self, _end: kybernow_core::lend::LendEnd, text: &str) {
        self.0.send(Event::LendEnd(text.to_string()));
    }

    /// Où en est l'ouverture du titre choisi : une phrase brève.
    fn on_title(&self, progress: &kybernow_core::titles::Progress) {
        let Some((title, computer)) = &self.0.title else { return };
        let text = progress.text(title, computer, kybernow_core::i18n::current());
        if !text.is_empty() {
            self.0.send(Event::Title(text));
        }
    }

    /// « Vous êtes toujours là ? », dans la langue de l'app ; puis la fin d'une session inactive.
    fn on_idle(&self, notice: Option<&kybernow_core::idle::IdleNotice>) {
        self.0.send(Event::Idle(notice.map(|n| {
            let v = n.ui_json(kybernow_core::i18n::current());
            let t = |key: &str| v[key].as_str().unwrap_or_default().to_string();
            crate::app::IdleUi { id: n.id, title: t("title"), text: t("text"), stay: t("stay"), left: t("left"), ends_in: n.ends_in, of: n.ends_in.unwrap_or(0), at: std::time::Instant::now(), warned: false }
        })));
    }

    fn on_idle_end(&self, end: &kybernow_core::idle::IdleEnd) {
        let v = end.ui_json(kybernow_core::i18n::current());
        self.0.send(Event::IdleEnd(crate::app::IdleEndUi { text: v["text"].as_str().unwrap_or_default().into(), come_back: v["come_back"].as_str().map(str::to_string) }));
    }

    fn on_moved(&self, moved: &kybernow_core::near::Moved) {
        self.0.send(Event::Moved(moved.to.label()));
    }

    fn on_passage(&self, step: &kybernow_core::passage::Step) {
        use kybernow_core::passage::Step;
        // La raison d'un passage manqué est celle de la fin, qui suit.
        if *step == Step::Taken { self.0.taken.store(true, Ordering::Release) }
        if *step != Step::Watching { self.0.send(Event::Passage { failed: matches!(step, Step::Failed(_)) }) }
    }

    /// L'enregistrement de la session, hôte comme invité (`computer` : le nom de l'ordinateur, pour un invité), quand
    /// il change ; `notice` : l'avis bref de link-ui, montré tel quel.
    fn on_recording(&self, state: &kybernow_core::recording::RecordingState, notice: Option<&str>, computer: Option<&str>) {
        self.0.send(Event::Recording { state: recording_ui(state, computer), notice: notice.map(str::to_string) });
    }
}

/// L'enregistrement de l'interface d'après celui du cœur, avec les textes des tuiles dans la langue de l'app
/// (`ui_json`) ; `computer` : pour un invité, le nom de l'ordinateur.
pub fn recording_ui(state: &kybernow_core::recording::RecordingState, computer: Option<&str>) -> crate::app::RecordingUi {
    let v = state.ui_json(kybernow_core::i18n::current(), computer);
    let t = |key: &str| v["texts"][key].as_str().unwrap_or_default().to_string();
    crate::app::RecordingUi {
        allowed: state.allowed,
        active: state.active,
        guest: computer.is_some(),
        elapsed: state.elapsed_secs(),
        since: std::time::Instant::now(),
        texts: crate::app::RecordingTexts { record: t("record"), stop: t("stop"), on_computer: t("on_computer"), guest_pill: t("guest_pill"), guest_tooltip: t("guest_tooltip"), disabled: t("disabled") },
    }
}

/// Le chemin de l'interface d'après celui du cœur.
pub fn route_of(r: &RouteInfo) -> RouteUi {
    let kind = match r.transport {
        RouteTransport::Direct => PathKind::Direct,
        RouteTransport::Relay => PathKind::Relay,
        RouteTransport::RelayTcp => PathKind::RelayTcp,
        RouteTransport::DirectAway => PathKind::DirectAway,
    };
    RouteUi { kind, rtt_client: r.rtt_client, rtt_station: r.rtt_station }
}

/// La route d'un ordinateur par son relais : celui que sa Station a donné (`info.relay`, gardé avec lui), Admin
/// épinglé sur l'empreinte que l'app connaît ; `None` sans relais chez lui ou sans empreinte (jamais de premier
/// contact par le relais). La session l'essaie quand le réseau ne répond pas (`Route::Auto`).
pub fn relay_route(host: &Host) -> Option<RelayRoute> {
    let r = host.relay.as_ref()?;
    RelayInfo { server: r.server.clone(), id: r.id.clone(), remote_access: r.remote_access }.route(host.fingerprint.as_deref()?)
}

/// La qualité de l'image d'un invité telle que le panneau de l'hôte la montre : seulement quand c'est une image à
/// part (pas celle de l'hôte) dont Kyber sait la taille. Une image encore inconnue compte comme celle de l'hôte.
fn guest_quality(g: &share::ShareGuest) -> Option<String> {
    g.image.as_ref().filter(|i| i.own()).and_then(|i| i.label())
}

/// Le partage ouvert d'une session d'hôte tel que l'interface le montre (`None` : fermé).
pub fn share_view(st: &ShareState) -> Option<ShareView> {
    st.open.then(|| ShareView {
        code: st.code.clone(),
        link: st.link.clone(),
        web: st.web.clone(),
        relay: relay_of(st.relay),
        // Posé par l'app quand elle reçoit le partage (`ShareView::keep_relay_since`).
        relay_since: None,
        guests: st
            .guests
            .iter()
            .map(|g| ShareGuest { id: g.id.clone(), name: g.name.clone(), role: role_of(g.role), app: g.app.clone(), since: g.since, quality: guest_quality(g), pending: g.pending, via_relay: g.via == share::ShareVia::Relay })
            .collect(),
    })
}

/// « Auto » (KyberNow Share, invité) : ce que ce téléviseur sait afficher et décoder, pour `share::auto_quality` :
/// la sortie du téléviseur (sa dalle en paysage, sa fréquence) et ce que son décodeur suit (HEVC, AV1 s'il l'a,
/// jamais de 4:4:4 ; aucune autre borne connue que la dalle). La Station tranche et borne par l'image de l'hôte.
pub fn auto_quality(tv: &crate::app::TvInfo) -> share::ShareAuto {
    let screen = kybernow_core::screens::DeviceScreen { x: 0.0, y: 0.0, width: f64::from(tv.panel.0), height: f64::from(tv.panel.1), pixel_width: tv.panel.0, pixel_height: tv.panel.1, refresh: tv.refresh, primary: true, hdr: tv.hdr, luminance: None };
    let caps = Capabilities { hdr: tv.hdr_decoder, ..guest_capabilities(tv.av1) };
    share::auto_quality(&screen, &share::DecoderCaps::from(caps), None)
}

/// Ce que décode ce téléviseur pour lire l'image d'un partage (le format de l'hôte qu'il ne lit pas ne le refuse
/// plus : il reçoit une image qu'il lit, `share::guest_format`) : le HEVC par le décodeur du téléviseur (jamais en
/// 4:4:4), l'AV1 s'il l'a.
pub fn guest_capabilities(av1: bool) -> Capabilities {
    Capabilities { hevc: true, hevc444: false, av1, hdr: false, pyrowave: false }
}

struct InputCallbacks(Arc<Shared>);

impl InputPlatform for InputCallbacks {
    fn rumble(&self, r: GamepadRumble) {
        self.0.send(Event::Rumble(r));
    }

    fn pad_effect(&self, pad: PadId, report: &[u8; EFFECT_SIZE]) {
        self.0.send(Event::PadEffect(pad, *report));
    }

    fn combo_formed(&self, _pad: PadId) {
        self.0.send(Event::Combo);
    }

    /// Les entrées sont reliées à l'ordinateur : les manettes y sont annoncées,
    /// une fois par liaison. Annoncées plus tôt, à la création des entrées,
    /// elles se perdaient quand la liaison n'était pas encore prête (deuxième
    /// session, reconnexion : « aucune manette détectée » dans le jeu).
    fn connected(&self) {
        self.0.send(Event::InputReady);
    }

    fn navigate(&self, _key: PadKey) {}
}

pub struct Handle {
    pub shared: Arc<Shared>,
    pub session: Arc<Session>,
}

pub fn core_profile(p: Profile) -> CoreProfile {
    CoreProfile::parse(p.id()).unwrap_or(CoreProfile::Jeu)
}

// MARK: - HDR : raccordement au cœur (docs/hdr.md, « Interfaces entre les morceaux »)

/// Ce que la session demande pour le HDR : `want`, le choix de l'app pour cet
/// ordinateur (puce, réglage, menu) quand la puce est active (`App::hdr_on`) ;
/// `screen`, l'écran du téléviseur est HDR ; `decoder`, NDL sait passer la
/// dalle en HDR.
#[derive(Clone, Copy, Debug, Default)]
pub struct HdrAsk {
    pub want: bool,
    pub screen: bool,
    pub decoder: bool,
    /// Les valeurs de l'écran réglées à l'œil (« Réglage du HDR ») ; `None` : automatiques (webOS ne les donne pas :
    /// celles par défaut du cœur, 1 000, 1 000, 0, 203 nits).
    pub luminance: Option<crate::model::Luminance>,
}

impl HdrAsk {
    pub fn of(app: &crate::app::App, host: Option<&Host>) -> Self {
        Self { want: host.is_some_and(|h| app.hdr_on(h)), screen: app.tv.hdr, decoder: app.tv.hdr_decoder, luminance: app.store.app.hdr_luminance }
    }

    /// Un invité du partage : pas de choix, le HDR quand l'écran et le décodeur le permettent (la Station envoie à
    /// l'invité sans HDR une image à part, en SDR).
    pub fn guest(app: &crate::app::App) -> Self {
        Self { want: app.tv.hdr && app.tv.hdr_decoder, screen: app.tv.hdr, decoder: app.tv.hdr_decoder, luminance: app.store.app.hdr_luminance }
    }

    fn on(self) -> bool {
        self.want && self.screen && self.decoder
    }
}

/// Le HDR que la Station annonce (`Info::hdr` du cœur, `GET /api/stream/info`) : absent (Station d'avant le HDR),
/// « L'ordinateur ne propose pas le HDR. ».
pub fn station_hdr(info: &kybernow_core::console::Info) -> crate::app::StationHdr {
    use crate::app::StationHdr;
    use kybernow_core::profile::HdrReason;
    match &info.hdr {
        Some(h) if h.available => StationHdr::Available,
        Some(h) => match HdrReason::from_station(h.reason.as_deref()) {
            HdrReason::Windows => StationHdr::Windows,
            HdrReason::Encoder => StationHdr::Encoder,
            HdrReason::Display => StationHdr::Display,
            _ => StationHdr::Off,
        },
        None => StationHdr::Off,
    }
}

/// Le choix « HDR » dans les réglages du flux (`StreamSettings::hdr` du cœur) : la session ne l'envoie que si
/// `profile::hdr_state` le permet, et impose alors 4:2:0 et HEVC ou AV1.
fn hdr_settings(s: &mut StreamSettings, ask: HdrAsk) {
    s.hdr = ask.want;
}

/// Ce que décode et affiche le téléviseur (`Capabilities::hdr` du cœur) : HEVC Main 10 ou AV1 10 bits par NDL, et
/// `NDL_DirectVideoSetHDRInfo` pour passer la dalle en HDR.
fn hdr_capabilities(caps: Capabilities, ask: HdrAsk) -> Capabilities {
    Capabilities { hdr: ask.decoder, ..caps }
}

/// L'écran du téléviseur (`SessionParams::screen_hdr` du cœur) et ses valeurs (`SessionParams::screen_luminance`) :
/// celles du « Réglage du HDR », sinon celles par défaut (webOS ne les donne pas). Une dalle ne perd ni ne gagne le
/// HDR en session : jamais de `Session::screen_hdr_changed`.
fn hdr_params(params: SessionParams, ask: HdrAsk) -> SessionParams {
    SessionParams { screen_hdr: ask.screen, screen_luminance: Some(core_luminance(ask.luminance)), ..params }
}

/// Les valeurs de l'écran pour le cœur (`HdrLuminance`, bornées par lui) : réglées à l'œil, sinon par défaut.
pub fn core_luminance(l: Option<crate::model::Luminance>) -> kybernow_core::profile::HdrLuminance {
    let l = l.unwrap_or_default();
    kybernow_core::profile::HdrLuminance { max: f64::from(l.max), full_frame: f64::from(l.full_frame), min: f64::from(l.min), sdr_white: f64::from(l.sdr_white) }.clamped()
}

/// L'interrupteur « HDR » du menu de session (`Session::set_hdr` du cœur : Admin allume ou éteint le HDR de l'écran
/// virtuel, l'image se relance ; `Platform::on_hdr` dit ensuite ce qui a été obtenu).
pub fn set_hdr(handle: &Handle, ask: HdrAsk) {
    log::info!("session : HDR {} demandé", if ask.on() { "allumé" } else { "éteint" });
    handle.session.set_hdr(ask.want);
}

/// Les réglages du flux : le profil ramené à ce que décode le téléviseur
/// (HEVC, pas de 4:4:4), le format et le transport choisis, le débit
/// plafonné par le réseau, le HDR.
pub fn settings(host: &Host, profile: Profile, codec: &str, mode: (u32, u32, u32), cap_mbps: u32, hdr: HdrAsk) -> StreamSettings {
    let caps = hdr_capabilities(Capabilities { hevc: true, hevc444: false, av1: codec == "av1", hdr: false, pyrowave: false }, hdr);
    // Auto : les réglages du test gardé pour cet ordinateur (`AutoResult::settings`) ; sans résultat lisible, ceux de
    // Max (le profil du cœur pour Auto).
    let auto = (profile == Profile::Auto).then(|| host.settings.auto.clone()).flatten().and_then(|v| serde_json::from_value::<kybernow_core::autotest::AutoResult>(v).ok());
    let wired = super::system::net().kind == crate::app::NetKind::Ethernet;
    let mut s = match &auto {
        Some(r) => r.settings(hdr.want, wired),
        None => StreamSettings::for_profile(core_profile(profile), caps),
    };
    s.wired = wired;
    s.codec = match codec {
        "h264" => Codec::H264,
        "av1" => Codec::Av1,
        _ => Codec::Hevc,
    };
    s.yuv444 = false;
    // Transport de l'image : choisi (Rapide, Fiable), sinon celui du profil.
    match host.settings.transport.as_str() {
        "reliable" => s.reliable = true,
        "fast" => s.reliable = false,
        _ => {}
    }
    // Le débit du profil suit les pixels par seconde (`profile::pixel_rate_scale`) ; on ramène sa base pour ne pas
    // dépasser le plafond (ou le débit choisi, dans les bornes du téléviseur : `manual_mbps`) au mode de la session.
    let (w, h, fps) = mode;
    let chosen = (host.settings.mbps > 0).then(|| limits::clamp_manual_mbps(host.settings.mbps, Device::LgTv, false));
    let wanted = chosen.map_or(cap_mbps, |m| m.min(cap_mbps));
    let actual = s.bitrate(w, h, fps) / 1_000_000;
    if chosen.is_some() || actual > wanted {
        let scale = kybernow_core::profile::pixel_rate_scale(w as f64 * h as f64 * fps.max(1) as f64);
        s.mbps = ((wanted as f64 / scale).floor() as u32).max(limits::MANUAL_MBPS_MIN);
    }
    // « Débit adaptatif » de cet ordinateur (allumé d'office), pour un profil comme pour un débit choisi.
    s.adaptive = host.settings.adaptive;
    // Le plafond de l'encodeur gardé pour cet ordinateur, quel que soit le profil (Auto compris : c'est celui gardé
    // qui compte, une session a pu le trouver après le test). Le cœur s'y tient en plus du plafond du téléviseur
    // (`cap_mbps`) : le plus bas des deux.
    s.encoder_max = host.settings.encoder_max.filter(|&n| n > 0);
    hdr_settings(&mut s, hdr);
    s
}

/// Démarre une session. `guest` : la session d'invité d'un partage (KyberNow Share), avec ce que décode le
/// téléviseur : l'écran et l'image sont ceux de l'hôte, jamais de réglage de l'ordinateur ; `host` n'est alors
/// qu'une enveloppe (nom, adresse, réglages par défaut), absente du magasin.
#[allow(clippy::too_many_arguments)]
pub fn start(title: Option<kybernow_ui::titles::TitleRow>, host: &Host, profile: Profile, codec: &str, mode: (u32, u32, u32), refresh: u32, cap_mbps: u32, device: DeviceInfo, guest: Option<(&share::Found, Capabilities)>, loan: Option<&kybernow_core::lend::Loan>, display: Option<kybernow_core::near::Opened>, av1: bool, hdr: HdrAsk, tx: Sender<Event>) -> Handle {
    let (w, h, fps) = mode;
    let clock = Arc::new(MonotonicClock::new());
    let pointer = Arc::new(PointerLayer::new(clock.clone(), true));
    // 5.1 : demandé à l'ordinateur et confié au décodeur du téléviseur (NDL),
    // en PCM 6 voies (« surround ») ou en E-AC-3 (« dolby »), vers l'ampli.
    let dolby = host.settings.audio == "dolby";
    let surround = (dolby || host.settings.audio == "surround") && ndl::available();
    let audio_channels = match host.settings.audio.as_str() {
        // Le son d'un écran en plus reste où il est.
        _ if display.as_ref().is_some_and(|d| !d.moves()) => 0,
        "computer" => 0,
        _ if surround => 6,
        _ => 2,
    };
    // L'image reste sur la chaîne de jeu de NDL, avec son plan Opus muet qui
    // la cadence (comme en stéréo) ; le Dolby a sa propre chaîne, audio seule.
    ndl::set_audio_plane(if surround && !dolby { ndl::AudioPlane::Pcm51 } else { ndl::AudioPlane::OpusClock });
    // Face à une Station Mac, « Ctrl agit comme ⌘ » (allumé tant qu'on ne l'a pas éteint). Un invité ou un emprunt
    // ne connaît pas le système de l'ordinateur : Ctrl reste Ctrl.
    let control_as_command = guest.is_none() && loan.is_none() && keymap::control_as_command(host.settings.ctrl_command, host.os.as_deref().unwrap_or(""));
    let stream = settings(host, profile, codec, mode, cap_mbps, hdr);
    // Le décodeur s'ouvre à la taille de l'image qui arrive : celle de l'autre appareil, pour un passage.
    let first = kybernow_ui::near_core::first_mode(display.as_ref(), mode);
    let shared = Arc::new(Shared {
        tx: Mutex::new(tx),
        session: OnceLock::new(),
        pointer: pointer.clone(),
        clock,
        input: Mutex::new(None),
        display: Mutex::new((0, first.0, first.1)),
        mode: Mutex::new(Mode { width: first.0, height: first.1, refresh: first.2 }),
        refresh: AtomicU32::new(refresh),
        has_audio: audio_channels > 0,
        surround,
        dolby: surround && dolby,
        combo_enabled: AtomicBool::new(host.settings.combo),
        control_as_command: AtomicBool::new(control_as_command),
        codec: Mutex::new(String::new()),
        // Un invité reçoit le format de l'hôte : rien à ouvrir d'office.
        wanted: AtomicU32::new(if guest.is_some() { 0 } else { stream.codec.fourcc() }),
        hdr_expected: AtomicBool::new(hdr.on()),
        chain: Mutex::new(crate::journal::Chain::default()),
        local: Mutex::new(crate::journal::Local::default()),
        console: OnceLock::new(),
            shown: AtomicBool::new(false),
            taken: AtomicBool::new(false),
        title: title.as_ref().map(|t| (t.name.clone(), host.name.clone())),
    });
    // Le pointeur de l'ordinateur, dessiné par l'app : position et forme.
    let weak = Arc::downgrade(&shared);
    pointer.set_on_changed(move |state, change| {
        let Some(sh) = weak.upgrade() else { return };
        let shape = if change.shape { state.shape.as_ref().map(|s| (s.width, s.height, s.hot_x, s.hot_y, s.premultiplied())) } else { None };
        sh.send(Event::Pointer { position: state.position(), hidden: state.remote_hidden, shape });
    });
    let recovery = Recovery { watch_image: true, fallback_bitrate: Some((cap_mbps / 2).max(20) * 1_000_000), ..Recovery::default() };
    let account = if guest.is_none() && loan.is_none() { super::accounts::access(&host.id) } else { None };
    let params = match (guest, loan, account) {
        // Un invité : la Station qui partage, le jeton de son partage, l'écran de l'hôte (`SessionParams::guest`).
        (Some((found, caps)), _, _) => {
            let caps = hdr_capabilities(caps, hdr);
            SessionParams { auto_reconnect: host.settings.reconnect, gamepad_xbox360: host.settings.xbox360, recovery, ..SessionParams::guest(found, device, stream, caps, audio_channels) }
        }
        // Un emprunt : la Station de l'ami, le jeton du prêt renouvelé par son signe de vie, l'écran virtuel fait à la
        // taille du téléviseur (`SessionParams::borrower`) ; clavier, souris et manettes, jamais le presse-papiers.
        (None, Some(loan), _) => SessionParams { gamepad_xbox360: host.settings.xbox360, recovery, ..SessionParams::borrower(loan, device, stream, audio_channels) },
        // Un ordinateur d'un compte KyberNow (docs/comptes.md) : ni compte ni mot de passe, le jeton d'accès du relais
        // (`account`), Admin épinglé sur l'empreinte du compte ; sur le réseau d'abord quand la découverte l'y voit
        // (son adresse), sinon par le relais du compte.
        (None, None, Some((access, route))) => SessionParams {
            console_host: host.address.clone(),
            console_port: host.port,
            user: String::new(),
            password: String::new(),
            console_fingerprint: host.fingerprint.clone(),
            device,
            mode: Mode { width: w, height: h, refresh: fps },
            audio_channels,
            virtual_display: true,
            settings: stream,
            auto_reconnect: host.settings.reconnect,
            gamepad_xbox360: host.settings.xbox360,
            pad_view: None,
            clipboard: false,
            recovery,
            role: SessionRole::Host,
            route: match route {
                Some(r) if host.address.is_empty() => kybernow_core::session::Route::Relay(r),
                r => kybernow_core::session::Route::Auto(r),
            },
            screen_hdr: false,
            screen_luminance: None,
            capabilities: None,
            account: Some(access),
            title: None,
            direct: host.settings.direct,
        },
        (None, None, None) => SessionParams {
            console_host: host.address.clone(),
            console_port: host.port,
            user: host.user.clone(),
            password: host.password.clone(),
            console_fingerprint: host.fingerprint.clone(),
            device,
            mode: Mode { width: w, height: h, refresh: fps },
            audio_channels,
            virtual_display: true,
            settings: stream,
            auto_reconnect: host.settings.reconnect,
            gamepad_xbox360: host.settings.xbox360,
            pad_view: None,
            clipboard: false,
            recovery,
            role: SessionRole::Host,
            // Un relais connu pour cet ordinateur : l'image passe par le réseau, et par lui quand le réseau ne répond pas.
            route: kybernow_core::session::Route::Auto(relay_route(host)),
            screen_hdr: false,
            screen_luminance: None,
            capabilities: None,
            account: None,
            title: None,
            direct: host.settings.direct,
        },
    };
    let params = SessionParams { title: title.map(|t| t.id), ..hdr_params(params, hdr) };
    // Ce téléviseur devient un écran de l'ordinateur : le même chemin vers sa Station, et l'écran qu'elle vient de faire.
    // La session d'un autre appareil : une session d'hôte ordinaire, qui commence par son image. Tout ce qu'il lit compte.
    let params = match display {
        Some(o) if o.moves() => SessionParams { capabilities: Some(hdr_capabilities(guest_capabilities(av1), hdr)), ..SessionParams::passage(params, o) },
        Some(o) => SessionParams::near(params, o),
        None => params,
    };
    let session = Session::start(params, Arc::new(WebOsPlatform(shared.clone())));
    let _ = shared.session.set(Arc::downgrade(&session));
    Handle { shared, session }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un passage ouvre le décodeur à la taille de l'image de l'autre appareil, pas à celle du téléviseur ; puis il suit.
    #[test]
    fn le_decodeur_prend_la_taille_de_l_image_qui_arrive() {
        struct Nothing;
        impl ConsoleHooks for Nothing {
            fn keyframe(&self, _: bool) {}
            fn frame_shown(&self) {}
        }
        let s = Shared::for_console(std::sync::mpsc::channel().0, 120, false, Arc::new(Nothing));
        let o = kybernow_ui::near_core::opened(&serde_json::json!({
            "near": "q", "secret": "s", "what": "session", "display": { "id": 101, "width": 2752, "height": 2064, "refresh": 60, "hdr": false },
            "kyber": { "port": 8080, "fingerprint": "f", "token": "t", "expires": 120 }
        })).unwrap();
        for (opened, size) in [(Some(&o), (2752, 2064)), (None, (3840, 2160))] {
            let (width, height, refresh) = kybernow_ui::near_core::first_mode(opened, (3840, 2160, 120));
            *s.mode.lock().unwrap() = Mode { width, height, refresh };
            assert_eq!(s.video_size(), size);
        }
        WebOsPlatform(s.clone()).on_mode(Mode { width: 1920, height: 1080, refresh: 60 }, true);
        assert_eq!(s.video_size(), (1920, 1080));
    }
}
