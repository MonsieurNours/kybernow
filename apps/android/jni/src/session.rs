//! Une session vue d'Android : ce que la plateforme fournit au cœur
//! (`session::Platform`) et les rappels vers Kotlin (`SessionListener`).
//!
//! Tout le chemin chaud reste en Rust : paquets d'image vers MediaCodec,
//! paquets de son vers AAudio, chaîne d'entrées kynput. Kotlin ne reçoit
//! que les états, les mesures de chaque seconde, le pointeur à dessiner,
//! les vibrations et la combinaison de la manette.
//!
//! HDR (docs/hdr.md) : le cœur décide de l'image en HDR ; `on_hdr` le dit à
//! chaque démarrage de l'image, avant le décodeur, qui s'ouvre alors en
//! HDR10 (`MediaHost::hdr`) et sort sur la même `SurfaceView`.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock, Weak};

use jni::objects::{JObject, JValue};
use ndk::native_window::NativeWindow;
use serde::Deserialize;

use kybernow_core::console::Mode;
use kybernow_core::decoder::{Ability, Fallback, Ladder, Stream};
use kybernow_core::enlarge::Enlarge;
use kybernow_core::input::pad_extras;
use kybernow_core::input::{Clock, GamepadRumble, InputPipeline, InputPlatform, MonotonicClock, Options, PadId, PadKey, Pasteboard, PointerLayer};
use kybernow_core::kynput_rs::Pipeline;
use kybernow_core::latency::Second;
use kybernow_core::media::{PacketHandler, FOURCC_H264, FOURCC_PYROWAVE};
use kybernow_core::micro::{MicState, MicUi};
use kybernow_core::profile::{HdrLuminance, StreamSettings};
use kybernow_core::session::{Notice, Platform, Session, SessionParams, Status};
use kybernow_core::share::{ShareEnd, ShareImage, ShareRole, ShareState};
use kybernow_core::{Display, WindowHandle};

use crate::audio::AudioSink;
use crate::jvm::{jstring_or_null, Listener};
use crate::media::MediaHost;
use crate::video::{Msg, VideoSink};

/// Ce que partagent la session, ses flux et les appels de Kotlin.
pub struct Shared {
    pub listener: Listener,
    session: OnceLock<Weak<Session>>,
    pub surface: crate::media::SurfaceSlot,
    pub pointer: Arc<PointerLayer>,
    clock: Arc<MonotonicClock>,
    pub input: Mutex<Option<Arc<InputPipeline>>>,
    /// Écran de l'ordinateur affiché : numéro, largeur, hauteur.
    display: Mutex<(u32, u32, u32)>,
    /// Mode de la session (taille du décodeur au départ).
    mode: Mutex<Mode>,
    /// Fréquence de l'écran de l'appareil (instant d'affichage estimé).
    refresh: AtomicU32,
    has_audio: bool,
    clipboard: bool,
    pub combo_enabled: AtomicBool,
    /// « Ctrl agit comme ⌘ » (face à une Station Mac) : donné à chaque chaîne d'entrées.
    control_as_command: AtomicBool,
    /// L'image en cours est en HDR (`on_hdr` du cœur, un seul écran) : le
    /// décodeur suivant s'ouvre en HDR10.
    hdr: AtomicBool,
    /// L'agrandissement de l'image (docs/agrandissement.md), et sa taille à
    /// l'écran : largeur puis hauteur, 32 bits chacune (0 : pas encore connue).
    pub enlarge: Enlarge,
    picture: AtomicU64,
    /// Les valeurs HDR de l'écran de l'appareil (données à la Station) :
    /// métadonnées HDR10 de secours du décodeur.
    luminance: Mutex<Option<HdrLuminance>>,
    /// Caméra de l'appareil (docs/webcam.md) : l'appareil en a une (`sends_camera`
    /// des paramètres) ; le cœur la demande alors à l'ordinateur.
    sends_camera: bool,
    /// Le clavier de l'appareil s'ouvre tout seul (docs/clavier-automatique.md).
    opens_keyboard: bool,
    /// L'app montre « Vous êtes toujours là ? » (docs/sessions-inactives.md).
    warns_idle: bool,
    /// « Micro » tel que l'interface le montre (`micro::MicUi` du cœur) : le
    /// choix de l'utilisateur et la réponse de l'ordinateur.
    mic: Mutex<MicUi>,
    /// Le nom de l'ordinateur (avis « Micro envoyé à {nom}. »).
    computer: String,
    /// Le raccourci du micro, pour son infobulle (propre à l'app).
    mic_shortcut: String,
    /// Session d'invité (KyberNow Share).
    guest: bool,
    /// Le format que la session demande (`Codec::fourcc`) : le décodeur l'ouvre
    /// d'office si Kyber ne l'annonce pas (`frames::FrameFlow::set_wanted`).
    wanted: AtomicU32,
    /// Les paliers d'ouverture du décodeur (`decoder::Ladder` du cœur).
    ladder: Mutex<Ladder>,
    /// Une image a été montrée pendant la session.
    shown: AtomicBool,
    /// « Premières images » remis à l'écran le temps d'essayer un autre
    /// décodeur, jusqu'à la première image.
    first_images: AtomicBool,
}

impl Shared {
    /// Les réglages de la session (au départ, puis changés en session) : le
    /// format qu'ils demandent.
    pub fn set_wanted(&self, settings: &StreamSettings) {
        self.wanted.store(settings.codec.fourcc(), Ordering::Relaxed);
    }

    pub fn session(&self) -> Option<Arc<Session>> {
        self.session.get().and_then(Weak::upgrade)
    }

    pub fn video_size(&self) -> (u32, u32) {
        let m = self.mode.lock().unwrap();
        if m.width > 0 && m.height > 0 { (m.width, m.height) } else { (1920, 1080) }
    }

    pub fn frame_period_micros(&self) -> i64 {
        1_000_000 / self.refresh.load(Ordering::Relaxed).max(24) as i64
    }

    pub fn set_window(&self, window: Option<NativeWindow>) {
        self.surface.set(window);
    }

    /// L'image occupe tant de pixels de l'écran, sans les bandes noires.
    pub fn set_picture(&self, w: u32, h: u32) {
        self.picture.store(u64::from(w) << 32 | u64::from(h), Ordering::Relaxed);
    }

    /// Ce que le panneau Image montre de l'agrandissement (`enlarge::View`), et
    /// s'il y a de quoi agrandir (`worth`) ; `None` : ne pas proposer le réglage.
    pub fn enlarge_view(&self) -> Option<serde_json::Value> {
        if self.untried_hdr() {
            return None;
        }
        let view = self.enlarge.view(kybernow_core::i18n::current(), false)?;
        let worth = kybernow_core::rules::upscale::worth(self.video_size(), self.picture_size());
        let mut v = serde_json::to_value(view).ok()?;
        v["worth"] = worth.into();
        Some(v)
    }

    /// En HDR, rien à agrandir tant qu'aucun appareil ne l'a montré : l'image
    /// va droit à l'écran, et le réglage ne se montre pas.
    fn untried_hdr(&self) -> bool {
        self.hdr.load(Ordering::Acquire) && !crate::enlarge::tries_hdr()
    }

    fn picture_size(&self) -> (u32, u32) {
        if self.untried_hdr() {
            return (0, 0);
        }
        let p = self.picture.load(Ordering::Relaxed);
        ((p >> 32) as u32, p as u32)
    }

    pub fn set_device_refresh(&self, hz: u32) {
        self.refresh.store(hz, Ordering::Relaxed);
    }

    pub fn current_input(&self) -> Option<Arc<InputPipeline>> {
        self.input.lock().unwrap().clone()
    }

    /// « Ctrl agit comme ⌘ » : la chaîne en cours et les suivantes.
    pub fn set_control_as_command(&self, on: bool) {
        self.control_as_command.store(on, Ordering::Relaxed);
        if let Some(p) = self.current_input() {
            p.set_control_as_command(on);
        }
    }

    /// « Micro » allumé ou coupé par l'utilisateur (ou refusé par le système) :
    /// l'interface le montre tout de suite, puis la session suit.
    pub fn set_microphone(&self, on: bool) {
        let json = {
            let mut m = self.mic.lock().unwrap();
            m.set(on);
            self.mic_json(&m)
        };
        self.mic_changed(&json, None);
    }

    /// `MicUi::ui_json`, plus `shown` (`MicUi::shown` : la puce se montre ;
    /// jamais chez un invité que l'hôte ne laisse pas parler).
    fn mic_json(&self, m: &MicUi) -> String {
        let mut v = m.ui_json(kybernow_core::i18n::current(), &self.mic_shortcut);
        v["shown"] = m.shown(self.guest).into();
        v.to_string()
    }

    /// `SessionListener.onMicrophone(json, notice)` : `MicUi::ui_json` et l'avis
    /// bref à montrer (« Micro envoyé à {nom}. »), nul s'il n'y a rien à dire.
    fn mic_changed(&self, json: &str, notice: Option<&str>) {
        self.listener.with(|env, obj| {
            let j = env.new_string(json)?;
            let n = jstring_or_null(env, notice)?;
            env.call_method(obj, "onMicrophone", "(Ljava/lang/String;Ljava/lang/String;)V", &[JValue::Object(&j), JValue::Object(&n)]).map(|_| ())
        });
    }

    /// `SessionListener.onStatus` pour une étape sans autre valeur.
    fn step(&self, kind: i32) {
        self.listener.with(|env, obj| {
            let (null, zero, no) = (JObject::null(), JValue::Int(0), JValue::Bool(0));
            let args = [JValue::Int(kind), zero, zero, JValue::Object(&null), no, no, no, JValue::Object(&null)];
            env.call_method(obj, "onStatus", "(IIILjava/lang/String;ZZZLjava/lang/String;)V", &args).map(|_| ())
        });
    }

    /// `SessionListener.onNotice(kind, …, text)`, sans autre valeur que son texte.
    fn notice_text(&self, kind: i32, text: Option<&str>) {
        self.listener.with(|env, obj| {
            let t = jstring_or_null(env, text)?;
            let (zero, no) = (JValue::Int(0), JValue::Bool(0));
            env.call_method(obj, "onNotice", "(IIIZIIZLjava/lang/String;)V", &[JValue::Int(kind), zero, zero, no, zero, zero, no, JValue::Object(&t)])
                .map(|_| ())
        });
    }

    /// L'écran de l'appareil a changé de valeurs HDR (`screen_hdr_changed`).
    pub fn set_luminance(&self, luminance: Option<HdrLuminance>) {
        *self.luminance.lock().unwrap() = luminance;
    }
}

impl MediaHost for Shared {
    fn listener(&self) -> &Listener {
        &self.listener
    }

    fn window(&self) -> Option<NativeWindow> {
        self.surface.window()
    }

    fn video_size(&self) -> (u32, u32) {
        Shared::video_size(self)
    }

    fn frame_period_micros(&self) -> i64 {
        Shared::frame_period_micros(self)
    }

    fn wanted(&self) -> u32 {
        // Repassée en H.264 pour cet appareil : c'est lui que Kyber envoie.
        match self.wanted.load(Ordering::Relaxed) {
            FOURCC_PYROWAVE => FOURCC_PYROWAVE,
            _ if self.ladder.lock().unwrap().fallback().h264 => FOURCC_H264,
            fourcc => fourcc,
        }
    }

    fn set_video_tx(&self, tx: Sender<Msg>) {
        self.surface.set_video_tx(tx);
    }

    fn surface_gate(&self) -> &crate::gate::SurfaceGate {
        self.surface.gate()
    }

    fn hdr(&self) -> bool {
        self.hdr.load(Ordering::Acquire)
    }

    fn enlarge(&self) -> Option<(&Enlarge, (u32, u32))> {
        Some((&self.enlarge, self.picture_size()))
    }

    fn hdr_luminance(&self) -> Option<HdrLuminance> {
        *self.luminance.lock().unwrap()
    }

    fn received_bytes(&self, n: usize) {
        if let Some(s) = self.session() {
            s.latency().received_bytes(n);
        }
    }

    fn hole(&self) {
        if let Some(s) = self.session() {
            s.latency().hole();
        }
    }

    fn request_keyframe(&self) {
        if let Some(s) = self.session() {
            s.request_keyframe();
        }
    }

    fn keyframe_lost(&self) {
        if let Some(s) = self.session() {
            s.keyframe_lost();
        }
    }

    fn keyframe_recovered(&self) {
        if let Some(s) = self.session() {
            s.keyframe_recovered();
        }
    }

    fn decoded_size(&self, w: u32, h: u32) {
        if let Some(s) = self.session() {
            s.decoded_size(w, h);
        }
    }

    fn skipped(&self, pts: u64) {
        if let Some(s) = self.session() {
            s.latency().skipped(pts);
        }
    }

    fn frame_displayed(&self, pts: u64, received: i64, decoded: i64, shown: i64) {
        if let Some(s) = self.session() {
            s.frame_displayed(pts, received, decoded, shown);
        }
        self.shown.store(true, Ordering::Relaxed);
        if self.first_images.load(Ordering::Relaxed) && self.first_images.swap(false, Ordering::AcqRel) {
            self.step(STREAMING);
        }
    }

    fn pyrowave_failed(&self) {
        if let Some(s) = self.session() {
            s.pyrowave_failed();
        }
    }

    fn ladder(&self) -> &Mutex<Ladder> {
        &self.ladder
    }

    fn decoder_retrying(&self, decoded_before: bool) {
        // Kyber a déjà dit « image démarrée » : sans cela, un écran noir avec le son.
        if !self.shown.load(Ordering::Relaxed) {
            self.first_images.store(true, Ordering::Release);
            self.step(FIRST_IMAGES);
        }
        if let Some(s) = self.session() {
            s.decoder_retrying(decoded_before);
        }
    }

    fn decoder_fallback(&self, fallback: Fallback) {
        if let Some(s) = self.session() {
            s.decoder_fallback(fallback);
        }
    }

    fn decoder_failed(&self, decoded_before: bool) {
        if let Some(s) = self.session() {
            s.decoder_failed(decoded_before);
        }
    }
}

struct AndroidPlatform(Arc<Shared>);

/// Étapes de `SessionListener.onStatus` (`Phase` côté Kotlin).
const FIRST_IMAGES: i32 = 2;
const STREAMING: i32 = 3;

/// Avis `onNotice` : la Station redémarre en dernier recours pendant la
/// connexion (`SessionListener.NOTICE_STATION_RESTARTING` côté Kotlin) ;
/// toujours juste après l'état 1 (connexion), que montre une app qui ne le
/// connaît pas. Pas de nouvel état : Kotlin prend un état inconnu pour la fin.
const NOTICE_STATION_RESTARTING: i32 = 7;
/// Avis `onNotice` : l'image est revenue dans un format ou une définition que
/// le décodeur de l'appareil suit (`error` : le texte du cœur).
const NOTICE_DECODER_FALLBACK: i32 = 12;

impl Platform for AndroidPlatform {
    /// KyberNow Share, hôte : `SessionListener.onGuests(json)` (nul sans partage).
    fn on_guests(&self, share: Option<&ShareState>) {
        let json = share.map(|s| serde_json::to_string(s).unwrap_or_default());
        self.0.listener.with(|env, obj| {
            let s = jstring_or_null(env, json.as_deref())?;
            env.call_method(obj, "onGuests", "(Ljava/lang/String;)V", &[JValue::Object(&s)]).map(|_| ())
        });
    }

    /// KyberNow Share, invité : `SessionListener.onShareRole(role, previous)`
    /// (0 spectateur, 1 manettes, 2 manettes avec clavier et souris, 3 clavier
    /// et souris seuls ; −1 au départ).
    fn on_share_role(&self, role: ShareRole, previous: Option<ShareRole>) {
        self.0.listener.void("onShareRole", "(II)V", &[JValue::Int(role.code()), JValue::Int(previous.map_or(-1, ShareRole::code))]);
    }

    /// KyberNow Share, invité : `SessionListener.onShareEnd(end, text)` (0
    /// arrêté, 1 retiré, 2 format illisible), juste avant la fin.
    /// KyberNow Share, invité : `SessionListener.onShareImage(image, previous,
    /// notice)` (JSON ; `previous` nul au départ ; `notice` : l'avis bref, nul
    /// s'il n'y a rien à dire).
    fn on_share_image(&self, image: &ShareImage, previous: Option<&ShareImage>, notice: Option<&str>) {
        let image = serde_json::to_string(image).unwrap_or_default();
        let previous = previous.map(|p| serde_json::to_string(p).unwrap_or_default());
        self.0.listener.with(|env, obj| {
            let i = env.new_string(&image)?;
            let p = jstring_or_null(env, previous.as_deref())?;
            let n = jstring_or_null(env, notice)?;
            env.call_method(
                obj,
                "onShareImage",
                "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
                &[JValue::Object(&i), JValue::Object(&p), JValue::Object(&n)],
            )
            .map(|_| ())
        });
    }

    /// La connexion directe hors de chez soi (docs/connexion-directe.md) :
    /// `SessionListener.onDirect(state, text)` (`state` : code de `DirectState` ;
    /// `text` : la phrase sous l'interrupteur, `{n}` pour le nom de l'ordinateur).
    fn on_direct(&self, state: kybernow_core::direct::DirectState) {
        let text = state.text(kybernow_core::i18n::current(), "{n}");
        self.0.listener.with(|env, obj| {
            let s = env.new_string(&text)?;
            env.call_method(obj, "onDirect", "(ILjava/lang/String;)V", &[JValue::Int(state.code()), JValue::Object(&s)]).map(|_| ())
        });
    }

    /// L'avis bref du changement de chemin : `SessionListener.onDirectNotice(text)`.
    fn on_direct_notice(&self, text: &str) {
        self.0.listener.with(|env, obj| {
            let s = env.new_string(text)?;
            env.call_method(obj, "onDirectNotice", "(Ljava/lang/String;)V", &[JValue::Object(&s)]).map(|_| ())
        });
    }

    /// Par où passe la session : `SessionListener.onRoute(json)` (`transport`
    /// `direct`, `relay`, `relay_tcp`, `direct_away`, `relay`, `rtt_client`, `rtt_station` en ms).
    fn on_route(&self, route: &kybernow_core::relay::RouteInfo) {
        let json = serde_json::to_string(route).unwrap_or_default();
        self.0.listener.with(|env, obj| {
            let s = env.new_string(&json)?;
            env.call_method(obj, "onRoute", "(Ljava/lang/String;)V", &[JValue::Object(&s)]).map(|_| ())
        });
    }

    /// Par le relais, la session finit faute de joindre l'ordinateur :
    /// `SessionListener.onRelayError(code, text)` (32 accès coupé dans Admin,
    /// 31 éteint ou en veille, 30 relais muet ; `text` : la raison de la fin).
    fn on_relay_error(&self, error: &kybernow_core::relay::RelayError, text: &str) {
        let code = error.code();
        self.0.listener.with(|env, obj| {
            let s = env.new_string(text)?;
            env.call_method(obj, "onRelayError", "(ILjava/lang/String;)V", &[JValue::Int(code), JValue::Object(&s)]).map(|_| ())
        });
    }

    /// Prêt de l'ordinateur, emprunt : `SessionListener.onLendNotice(json, text)`
    /// (`{reason, at}` et l'avis de link-ui).
    fn on_lend_notice(&self, notice: &kybernow_core::lend::LendNotice, text: &str) {
        let json = serde_json::to_string(notice).unwrap_or_default();
        self.0.listener.with(|env, obj| {
            let j = env.new_string(&json)?;
            let t = env.new_string(text)?;
            env.call_method(obj, "onLendNotice", "(Ljava/lang/String;Ljava/lang/String;)V", &[JValue::Object(&j), JValue::Object(&t)]).map(|_| ())
        });
    }

    /// Emprunt : `SessionListener.onLendEnd(end, text)` (0 repris, 1 durée
    /// passée, 2 fin du créneau, 3 rendu depuis le lanceur, fin voulue, 4 arrêté).
    fn on_lend_end(&self, end: kybernow_core::lend::LendEnd, text: &str) {
        self.0.listener.with(|env, obj| {
            let s = env.new_string(text)?;
            env.call_method(obj, "onLendEnd", "(ILjava/lang/String;)V", &[JValue::Int(end.code()), JValue::Object(&s)]).map(|_| ())
        });
    }

    /// Hôte : `SessionListener.onLend(json)` (la vue du prêt, `null` : rien à dire).
    fn on_lend(&self, lend: Option<&kybernow_core::lend::LendView>) {
        let json = lend.map(|l| serde_json::to_string(l).unwrap_or_default());
        self.0.listener.with(|env, obj| {
            let s = jstring_or_null(env, json.as_deref())?;
            env.call_method(obj, "onLend", "(Ljava/lang/String;)V", &[JValue::Object(&s)]).map(|_| ())
        });
    }

    /// Enregistrement de la session, hôte comme invité :
    /// `SessionListener.onRecording(json, notice)` (`json` : l'état et les
    /// textes du cœur, `RecordingState::ui_json` ; `notice` : l'avis bref,
    /// nul s'il n'y a rien à dire). Quand l'état change, jamais pour le temps
    /// qui passe.
    fn on_recording(&self, state: &kybernow_core::recording::RecordingState, notice: Option<&str>, computer: Option<&str>) {
        let json = state.ui_json(kybernow_core::i18n::current(), computer).to_string();
        self.0.listener.with(|env, obj| {
            let j = env.new_string(&json)?;
            let n = jstring_or_null(env, notice)?;
            env.call_method(obj, "onRecording", "(Ljava/lang/String;Ljava/lang/String;)V", &[JValue::Object(&j), JValue::Object(&n)]).map(|_| ())
        });
    }

    /// Le titre choisi à l'accueil (docs/titres.md) :
    /// `SessionListener.onTitle(json)`, à chaque changement.
    fn on_title(&self, progress: &kybernow_core::titles::Progress) {
        let json = progress.to_json().to_string();
        self.0.listener.with(|env, obj| {
            let j = env.new_string(&json)?;
            env.call_method(obj, "onTitle", "(Ljava/lang/String;)V", &[JValue::Object(&j)]).map(|_| ())
        });
    }

    /// Micro de l'appareil (docs/micro.md) : la réponse de l'ordinateur passe
    /// par `MicUi` du cœur, puis `SessionListener.onMicrophone(json, notice)`
    /// (`MicUi::ui_json` : `on`, `state` — Kotlin capte tant qu'il est
    /// `waiting` ou `on` —, `lit`, `sent`, `reason`, `label`, `tooltip`, `tile`).
    fn on_microphone(&self, state: MicState) {
        let (json, notice) = {
            let mut m = self.0.mic.lock().unwrap();
            let notice = m.changed(state, &self.0.computer);
            (self.0.mic_json(&m), notice)
        };
        self.0.mic_changed(&json, notice.as_deref());
    }

    /// PyroWave n'a pas pu démarrer sur l'appareil (`Session::pyrowave_failed`,
    /// demandé par le fil de l'image) : `SessionListener.onPyroWaveFallback(format,
    /// text)`, l'avis de link-ui à montrer une fois.
    fn on_pyrowave_fallback(&self, codec: kybernow_core::profile::Codec, text: &str) {
        // Le décodeur attend désormais ce format (ouvert d'office s'il n'est pas annoncé).
        self.0.wanted.store(codec.fourcc(), Ordering::Relaxed);
        let format = codec.label();
        self.0.listener.with(|env, obj| {
            let f = env.new_string(format)?;
            let t = env.new_string(text)?;
            env.call_method(obj, "onPyroWaveFallback", "(Ljava/lang/String;Ljava/lang/String;)V", &[JValue::Object(&f), JValue::Object(&t)]).map(|_| ())
        });
    }

    /// Le décodeur de l'appareil a demandé un autre format ou une autre
    /// définition, et l'image est là : avis `NOTICE_DECODER_FALLBACK`.
    fn on_decoder_fallback(&self, text: &str) {
        self.0.notice_text(NOTICE_DECODER_FALLBACK, Some(text));
    }

    /// Le son ou l'image s'est arrêté pour de bon : le même avis bref, avec le texte du cœur.
    fn on_stream_lost(&self, text: &str) {
        self.0.notice_text(NOTICE_DECODER_FALLBACK, Some(text));
    }

    fn on_share_end(&self, end: &ShareEnd, text: &str) {
        self.0.listener.with(|env, obj| {
            let s = env.new_string(text)?;
            env.call_method(obj, "onShareEnd", "(ILjava/lang/String;)V", &[JValue::Int(end.code()), JValue::Object(&s)]).map(|_| ())
        });
    }

    fn on_near_end(&self, end: kybernow_core::near::End) {
        crate::near::tell_end(&self.0.listener, end);
    }

    fn window_handle(&self) -> WindowHandle {
        // L'image et le son vont à l'app : Kyber ne crée pas de lecteur VLC.
        WindowHandle::Android(0)
    }

    fn video_handler(&self) -> Arc<dyn PacketHandler> {
        VideoSink::new(self.0.clone() as Arc<dyn MediaHost>)
    }

    fn audio_handler(&self) -> Option<Arc<dyn PacketHandler>> {
        self.0.has_audio.then(|| AudioSink::new(self.0.clone() as Arc<dyn MediaHost>) as Arc<dyn PacketHandler>)
    }

    fn input_pipeline(&self) -> Pipeline {
        let (id, w, h) = *self.0.display.lock().unwrap();
        let callbacks: Arc<dyn InputPlatform> = Arc::new(InputCallbacks(self.0.clone()));
        let clipboard = self.0.clipboard.then(|| Arc::new(Board(self.0.clone())) as Arc<dyn Pasteboard>);
        let clock: Arc<dyn Clock> = self.0.clock.clone();
        let pipeline = InputPipeline::new(
            Options { display_id: id, host_size: (w, h), clipboard, gamepads_from_app: true },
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
        kynput
    }

    fn on_status(&self, status: &Status) {
        let (kind, attempt, max) = match status {
            Status::Preparing => (0, 0, 0),
            Status::Connecting => (1, 0, 0),
            Status::FirstImages => (FIRST_IMAGES, 0, 0),
            // Le décodeur de l'appareil n'a encore rien montré : `frame_displayed` le dira.
            Status::Streaming if self.0.first_images.load(Ordering::Acquire) => (FIRST_IMAGES, 0, 0),
            Status::Streaming => (STREAMING, 0, 0),
            Status::Reconnecting { attempt, max } => (4, *attempt, *max),
            // « Connexion » pour l'app, puis l'avis NOTICE_STATION_RESTARTING (ci-dessous).
            Status::StationRestarting => (1, 0, 0),
            Status::Ending => (5, 0, 0),
            Status::Ended { .. } => (6, 0, 0),
        };
        let (error, report) = match status {
            Status::Ended { error, report } => (error.clone(), report.clone()),
            _ => (None, None),
        };
        if kind == 6 {
            self.0.pointer.reset();
        }
        self.0.listener.with(|env, obj| {
            let e = jstring_or_null(env, error.as_deref())?;
            let re = jstring_or_null(env, report.as_ref().and_then(|r| r.error.as_deref()))?;
            env.call_method(
                obj,
                "onStatus",
                "(IIILjava/lang/String;ZZZLjava/lang/String;)V",
                &[
                    JValue::Int(kind),
                    JValue::Int(attempt as i32),
                    JValue::Int(max as i32),
                    JValue::Object(&e),
                    JValue::Bool(report.is_some() as u8),
                    JValue::Bool(report.as_ref().is_some_and(|r| r.display_restored) as u8),
                    JValue::Bool(report.as_ref().is_some_and(|r| r.audio_restored) as u8),
                    JValue::Object(&re),
                ],
            )
            .map(|_| ())
        });
        if matches!(status, Status::StationRestarting) {
            // La session reprend du début : l'ouverture habituelle aussi.
            self.0.ladder.lock().unwrap().restart();
            self.0.notice_text(NOTICE_STATION_RESTARTING, None);
        }
    }

    fn on_display(&self, d: &Display) {
        *self.0.display.lock().unwrap() = (d.id, d.width.max(0) as u32, d.height.max(0) as u32);
        self.0.pointer.set_host_size((d.width as f64, d.height as f64));
        self.0
            .listener
            .void("onDisplay", "(III)V", &[JValue::Int(d.id as i32), JValue::Int(d.width), JValue::Int(d.height)]);
    }

    fn on_displays(&self, displays: &[Display]) {
        let json = serde_json::to_string(
            &displays
                .iter()
                .map(|d| serde_json::json!({ "id": d.id, "width": d.width, "height": d.height, "x": d.x, "y": d.y }))
                .collect::<Vec<_>>(),
        )
        .unwrap_or_default();
        self.0.listener.with(|env, obj| {
            let s = env.new_string(&json)?;
            env.call_method(obj, "onDisplays", "(Ljava/lang/String;)V", &[JValue::Object(&s)]).map(|_| ())
        });
    }

    fn on_mode(&self, mode: Mode, virtual_display: bool) {
        *self.0.mode.lock().unwrap() = mode;
        self.0.listener.void(
            "onMode",
            "(IIIZ)V",
            &[
                JValue::Int(mode.width as i32),
                JValue::Int(mode.height as i32),
                JValue::Int(mode.refresh as i32),
                JValue::Bool(virtual_display as u8),
            ],
        );
    }

    /// HDR : à chaque démarrage de l'image, avant le décodeur. Un seul écran
    /// sur Android : le premier dit tout. `SessionListener.onHdr(hdr)` pour la
    /// barre et les statistiques.
    fn on_hdr(&self, hdr: &[bool]) {
        let on = hdr.first().copied().unwrap_or(false);
        self.0.hdr.store(on, Ordering::Release);
        self.0.listener.void("onHdr", "(Z)V", &[JValue::Bool(on as u8)]);
    }

    fn on_stream_started(&self) {
        if let Some(p) = self.0.current_input() {
            p.start_clipboard();
        }
    }

    fn sends_camera(&self) -> bool {
        self.0.sends_camera
    }

    fn opens_keyboard(&self) -> bool {
        self.0.opens_keyboard
    }

    /// Le clavier de l'appareil : `SessionListener.onKeyboard(keys)`, vide
    /// pour le refermer.
    fn on_keyboard(&self, order: kybernow_core::rules::keyboard::Order) {
        let keys = match order {
            kybernow_core::rules::keyboard::Order::Open(keys) => keys.code(),
            kybernow_core::rules::keyboard::Order::Close => "",
        };
        self.0.listener.with(|env, obj| {
            let keys = env.new_string(keys)?;
            env.call_method(obj, "onKeyboard", "(Ljava/lang/String;)V", &[JValue::Object(&keys)]).map(|_| ())
        });
    }

    fn warns_idle(&self) -> bool {
        self.0.warns_idle
    }

    /// « Vous êtes toujours là ? » : `SessionListener.onIdle(json)`, `null` pour l'enlever.
    fn on_idle(&self, notice: Option<&kybernow_core::idle::IdleNotice>) {
        let json = notice.map(|n| n.ui_json(kybernow_core::i18n::current()).to_string());
        self.0.listener.with(|env, obj| {
            let s = jstring_or_null(env, json.as_deref())?;
            env.call_method(obj, "onIdle", "(Ljava/lang/String;)V", &[JValue::Object(&s)]).map(|_| ())
        });
    }

    fn on_idle_end(&self, end: &kybernow_core::idle::IdleEnd) {
        let json = end.ui_json(kybernow_core::i18n::current()).to_string();
        self.0.listener.with(|env, obj| {
            let s = env.new_string(&json)?;
            env.call_method(obj, "onIdleEnd", "(Ljava/lang/String;)V", &[JValue::Object(&s)]).map(|_| ())
        });
    }

    /// Caméra de l'appareil : `SessionListener.onCameraOffer(offered)`.
    fn on_camera_offer(&self, offered: bool) {
        self.0.listener.void("onCameraOffer", "(Z)V", &[JValue::Bool(offered as u8)]);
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
        // L'ordinateur n'a pas donné ses heures : restent les deux étapes de l'appareil (−1 : pas mesuré).
        let chain = s.chain.map(|c| c.all()).or(s.local.map(|(decode, display)| [-1.0, -1.0, -1.0, -1.0, decode, display]));
        let values = [
            s.latency_ms.map_or(-1.0, |v| v),
            s.rtt_ms.map_or(-1.0, |v| v),
            s.displayed as f64,
            s.measured as f64,
            s.rejected as f64,
            s.lost_frames as f64,
            s.holes as f64,
            s.keyframe_requests as f64,
            s.lost_packets as f64,
            s.bytes as f64,
            if chain.is_some() { 1.0 } else { 0.0 },
            chain.map_or(0.0, |c| c[0]),
            chain.map_or(0.0, |c| c[1]),
            chain.map_or(0.0, |c| c[2]),
            chain.map_or(0.0, |c| c[3]),
            chain.map_or(0.0, |c| c[4]),
            chain.map_or(0.0, |c| c[5]),
            if s.hdr { 1.0 } else { 0.0 },
            // PyroWave : définition ramenée (0 sans) : largeur, hauteur, fréquence, plafond (Mbit/s).
            s.lowered.map_or(0.0, |l| l.width as f64),
            s.lowered.map_or(0.0, |l| l.height as f64),
            s.lowered.map_or(0.0, |l| l.refresh as f64),
            s.lowered.map_or(0.0, |l| l.mbps as f64),
            // Débit visé (-1 sans) : demandé, du profil (bit/s), raison
            // (`TargetReason::code` : 0 Auto, 1 baissé, 2 à la main, 3 PyroWave
            // en pause, 4 plafond de l'app, 5 repli) ; texte : `targetBitrateText`.
            s.target.map_or(-1.0, |t| t.bitrate as f64),
            s.target.map_or(-1.0, |t| t.profile as f64),
            s.target.map_or(-1.0, |t| t.reason.code() as f64),
        ];
        self.0.listener.with(|env, obj| {
            let a = env.new_double_array(values.len() as i32)?;
            env.set_double_array_region(&a, 0, &values)?;
            env.call_method(obj, "onSecond", "([D)V", &[JValue::Object(&JObject::from(a))]).map(|_| ())
        });
    }

    fn on_game_fullscreen(&self, game: bool) {
        self.0.listener.void("onGameFullscreen", "(Z)V", &[JValue::Bool(game as u8)]);
    }

    fn on_notice(&self, notice: &Notice) {
        let (kind, w, h, back, level, mbps, has_mode, error): (i32, u32, u32, bool, u8, u32, bool, Option<String>) = match notice {
            Notice::Relaunched => (0, 0, 0, false, 0, 0, false, None),
            Notice::ModeChanged { width, height, back } => (1, *width, *height, *back, 0, 0, false, None),
            Notice::Fallback { level, bitrate_mbps } => (2, 0, 0, false, *level, *bitrate_mbps, false, None),
            Notice::Adapting { width, height } => (3, *width, *height, false, 0, 0, false, None),
            Notice::Adapted { width, height } => (4, *width, *height, false, 0, 0, false, None),
            Notice::AdaptFailed { error } => (5, 0, 0, false, 0, 0, false, Some(error.clone())),
            Notice::RestoreOffer { mode } => {
                let (w, h) = mode.map(|m| (m.width, m.height)).unwrap_or((0, 0));
                (6, w, h, false, 0, 0, mode.is_some(), None)
            }
            // HDR : Windows a refusé le HDR de l'écran virtuel (une fois par session) ; le texte du cœur.
            Notice::HdrRefused => (8, 0, 0, false, 0, 0, false, Some(kybernow_core::profile::hdr_refused_text(kybernow_core::i18n::current()))),
            // PyroWave : définition ramenée (`hasMode`, le texte du cœur), ou revenue à celle de l'appareil.
            Notice::ResolutionLowered { lowered } => match lowered {
                Some(l) => (9, l.width, l.height, false, 0, l.mbps, true, Some(l.text(kybernow_core::i18n::current()))),
                None => (9, 0, 0, false, 0, 0, false, None),
            },
            // PyroWave : le réseau sature depuis 5 s (une fois par session, hôte seulement) : bandeau « Le réseau sature ».
            Notice::PyroWaveStrained => (10, 0, 0, false, 0, 0, false, None),
            // L'encodeur de l'ordinateur a refusé l'image : `mbps`, le plafond à garder pour cet ordinateur (rien à l'écran).
            Notice::EncoderCeiling { mbps } => (11, 0, 0, false, 0, *mbps, false, None),
        };
        self.0.listener.with(|env, obj| {
            let e = jstring_or_null(env, error.as_deref())?;
            env.call_method(
                obj,
                "onNotice",
                "(IIIZIIZLjava/lang/String;)V",
                &[
                    JValue::Int(kind),
                    JValue::Int(w as i32),
                    JValue::Int(h as i32),
                    JValue::Bool(back as u8),
                    JValue::Int(level as i32),
                    JValue::Int(mbps as i32),
                    JValue::Bool(has_mode as u8),
                    JValue::Object(&e),
                ],
            )
            .map(|_| ())
        });
    }
}

// MARK: - Entrées

struct InputCallbacks(Arc<Shared>);

impl InputPlatform for InputCallbacks {
    fn rumble(&self, r: GamepadRumble) {
        self.0.listener.void(
            "onRumble",
            "(IIII)V",
            &[JValue::Int(r.id as i32), JValue::Int(r.large_motor as i32), JValue::Int(r.small_motor as i32), JValue::Int(r.duration_ms)],
        );
    }

    /// Android ne laisse aux apps que la couleur : pas de gâchettes adaptatives, ni de voyants un par un.
    fn pad_effect(&self, pad: PadId, report: &[u8; pad_extras::EFFECT_SIZE]) {
        let color = if *report == pad_extras::reset_effect(pad) {
            -1
        } else if let Some([r, g, b]) = pad_extras::effect_color(report) {
            i32::from_be_bytes([0, r, g, b])
        } else {
            return;
        };
        self.0.listener.void("onPadLight", "(II)V", &[JValue::Int(pad as i32), JValue::Int(color)]);
    }

    fn pad_motion_wanted(&self, pad: PadId, wanted: bool) {
        self.0.listener.void("onPadMotion", "(IZ)V", &[JValue::Int(pad as i32), JValue::Bool(wanted as u8)]);
    }

    fn combo_formed(&self, pad: PadId) {
        self.0.listener.void("onCombo", "(I)V", &[JValue::Int(pad as i32)]);
    }

    fn connected(&self) {
        self.0.listener.void("onInputConnected", "()V", &[]);
    }

    fn navigate(&self, _key: PadKey) {}
}

/// Presse-papiers d'Android : lire le texte affiche un avis (Android 12),
/// donc il n'est lu que quand l'ordinateur le demande ; les changements sont
/// annoncés sans lecture.
struct Board(Arc<Shared>);

impl Pasteboard for Board {
    fn change_count(&self) -> u64 {
        self.0.listener.with(|env, obj| env.call_method(obj, "clipChangeCount", "()J", &[])?.j()).unwrap_or(0) as u64
    }

    fn text(&self) -> Option<String> {
        self.0
            .listener
            .with(|env, obj| {
                let v = env.call_method(obj, "clipText", "()Ljava/lang/String;", &[])?.l()?;
                if v.is_null() {
                    return Ok(None);
                }
                let s: String = env.get_string(&v.into())?.into();
                Ok(Some(s))
            })
            .flatten()
    }

    fn set_text(&self, text: &str) {
        self.0.listener.with(|env, obj| {
            let s = env.new_string(text)?;
            env.call_method(obj, "clipSetText", "(Ljava/lang/String;)V", &[JValue::Object(&s)]).map(|_| ())
        });
    }

    fn has_text(&self) -> bool {
        self.0.listener.with(|env, obj| env.call_method(obj, "clipHasText", "()Z", &[])?.z()).unwrap_or(false)
    }

    fn reading_asks_user(&self) -> bool {
        true
    }
}

// MARK: - Démarrage

pub fn parse_settings(json: &str) -> Result<StreamSettings, String> {
    StreamSettings::from_json(json)
}

/// Ce que le JSON des paramètres ajoute pour Android.
#[derive(Deserialize)]
struct AndroidJson {
    /// La combinaison L1 + R1 + Start + Select ouvre le menu.
    #[serde(default = "yes")]
    combo: bool,
    /// « Ctrl agit comme ⌘ » au départ (face à une Station Mac, `keymap::control_as_command`).
    #[serde(default)]
    control_as_command: bool,
    /// L'appareil a une caméra et l'app a le droit de la demander (docs/webcam.md).
    #[serde(default)]
    sends_camera: bool,
    /// Téléphone ou tablette, réglage « Ouvrir le clavier tout seul » allumé.
    #[serde(default)]
    opens_keyboard: bool,
    /// L'app montre « Vous êtes toujours là ? » et dit la fin (`onIdle`,
    /// `onIdleEnd`) ; sinon l'ordinateur ne ferme jamais la session.
    #[serde(default)]
    warns_idle: bool,
    /// Le nom de l'ordinateur (avis du micro).
    #[serde(default)]
    computer_name: String,
    /// Le raccourci du micro (« Ctrl + Alt + Maj + V »), pour son infobulle.
    #[serde(default)]
    mic_shortcut: String,
}

fn yes() -> bool {
    true
}

pub struct Handle {
    pub shared: Arc<Shared>,
    pub session: Arc<Session>,
}

/// Démarre une session ; même JSON que `kn_session_start` des apps Apple
/// (`SessionParams::from_json` du cœur, `guest` compris pour une session
/// d'invité de KyberNow Share), plus `combo` (la combinaison ouvre le menu)
/// et `control_as_command` (« Ctrl agit comme ⌘ »).
pub fn start(params_json: &str, listener: Listener, window: Option<NativeWindow>, refresh: u32) -> Result<Handle, String> {
    let (mut params, _screens) = SessionParams::from_json(params_json)?;
    let android: AndroidJson = serde_json::from_str(params_json).map_err(|e| e.to_string())?;
    // Ce qu'il faut au décodeur de l'appareil, s'il l'a retenu d'une session
    // d'avant. Un invité lit l'image de l'hôte ; seul l'hôte a son écran virtuel.
    let ability = Ability { h264: !params.is_guest(), level: !params.is_guest() && !params.is_borrower() && params.virtual_display };
    let wanted = Stream {
        format: params.settings.codec.fourcc(),
        hdr: params.settings.hdr && params.screen_hdr,
        width: params.mode.width,
        height: params.mode.height,
    };
    let ladder = Ladder::new(wanted, ability, crate::decoders::memory());
    let fallback = ladder.fallback();
    if let Some(level) = fallback.level {
        params.mode = kybernow_core::decoder::software_mode(params.mode, level);
    }
    let mode = params.mode;
    let luminance = params.screen_luminance;
    let clock = Arc::new(MonotonicClock::new());
    let pointer = Arc::new(PointerLayer::new(clock.clone(), true));
    let shared = Arc::new(Shared {
        listener,
        session: OnceLock::new(),
        surface: crate::media::SurfaceSlot::new(window),
        pointer: pointer.clone(),
        clock: clock.clone(),
        input: Mutex::new(None),
        display: Mutex::new((0, mode.width, mode.height)),
        mode: Mutex::new(mode),
        refresh: AtomicU32::new(refresh),
        has_audio: params.audio_channels > 0,
        // Jamais le presse-papiers pour un invité.
        clipboard: params.clipboard && !params.is_guest(),
        combo_enabled: AtomicBool::new(android.combo),
        control_as_command: AtomicBool::new(android.control_as_command),
        hdr: AtomicBool::new(false),
        enlarge: Enlarge::default(),
        picture: AtomicU64::new(0),
        luminance: Mutex::new(luminance),
        sends_camera: android.sends_camera,
        opens_keyboard: android.opens_keyboard,
        warns_idle: android.warns_idle,
        mic: Mutex::new(MicUi::default()),
        computer: android.computer_name,
        mic_shortcut: android.mic_shortcut,
        guest: params.is_guest(),
        wanted: AtomicU32::new(params.settings.codec.fourcc()),
        ladder: Mutex::new(ladder),
        shown: AtomicBool::new(false),
        first_images: AtomicBool::new(false),
    });
    if let Some(cuts) = crate::enlarge::cuts() {
        shared.enlarge.remember(cuts);
    }
    let weak = Arc::downgrade(&shared);
    shared.enlarge.on_cut(move || {
        let Some(sh) = weak.upgrade() else { return };
        sh.listener.with(|env, obj| {
            let text = env.new_string(kybernow_core::upscale::State::cut_notice(kybernow_core::i18n::current()))?;
            env.call_method(obj, "onUpscaleCut", "(Ljava/lang/String;)V", &[JValue::Object(&text)]).map(|_| ())
        });
    });
    // « Micro » se montre dès le départ, coupé, avec ses textes.
    shared.mic_changed(&shared.mic_json(&MicUi::default()), None);
    // Le pointeur à dessiner : position, visibilité, forme.
    let weak = Arc::downgrade(&shared);
    pointer.set_on_changed(move |state, change| {
        let Some(sh) = weak.upgrade() else { return };
        let (has, x, y) = match state.position() {
            Some((x, y)) => (true, x, y),
            None => (false, 0.0, 0.0),
        };
        let shape = if change.shape { state.shape.as_ref() } else { None };
        let pixels = shape.map(|s| s.premultiplied());
        let listener = &sh.listener;
        listener.with(|env, obj| {
            let arr: JObject = match &pixels {
                Some(p) => {
                    let a = env.new_int_array(p.len() as i32)?;
                    // u32 et i32 ont la même disposition : pas de copie de plus (AND-26).
                    let ints: &[i32] = unsafe { std::slice::from_raw_parts(p.as_ptr() as *const i32, p.len()) };
                    env.set_int_array_region(&a, 0, ints)?;
                    a.into()
                }
                None => JObject::null(),
            };
            listener.call_void(
                env,
                obj,
                "onPointer",
                "(ZDDZIIII[I)V",
                &[
                    JValue::Bool(has as u8),
                    JValue::Double(x),
                    JValue::Double(y),
                    JValue::Bool(state.remote_hidden as u8),
                    JValue::Int(shape.map_or(0, |s| s.width as i32)),
                    JValue::Int(shape.map_or(0, |s| s.height as i32)),
                    JValue::Int(shape.map_or(0, |s| s.hot_x as i32)),
                    JValue::Int(shape.map_or(0, |s| s.hot_y as i32)),
                    JValue::Object(&arr),
                ],
            )
            .map(|_| ())
        });
    });
    let session = Session::start(params, Arc::new(AndroidPlatform(shared.clone())));
    let _ = shared.session.set(Arc::downgrade(&session));
    // Dès le premier flux, sans avis.
    if fallback != Fallback::default() {
        session.decoder_fallback(fallback);
    }
    Ok(Handle { shared, session })
}
