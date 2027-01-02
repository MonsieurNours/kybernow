//! Agrandir l'image du décodeur (docs/agrandissement.md, « Comment, sur
//! Android »). Éteint, ou quand l'image a la taille de l'écran : rien ne
//! change, MediaCodec écrit droit dans la surface de la `SurfaceView`, et ce
//! module ne coûte que la lecture d'un drapeau par image.
//!
//! Allumé, le décodeur écrit dans une file à part (`AMediaCodec_setOutputSurface`,
//! sans le rouvrir ni redemander d'image clé), et la puce graphique dessine sur
//! la surface (`enlarge_gl`). Une coupure fait le chemin inverse entre deux
//! images. Quand agrandir, avec quelle netteté, quand se couper : la règle du
//! cœur (`kybernow_core::enlarge`).

use std::ffi::{c_char, c_int};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use jni::objects::JValue;
use kybernow_core::enlarge::{new_screen, Cuts, Enlarge};
use kybernow_core::upscale::Draw;
use ndk::hardware_buffer::HardwareBufferUsage;
use ndk::media::image_reader::{AcquireResult, Image, ImageFormat, ImageReader};
use ndk::media::media_codec::{MediaCodec, OutputBuffer};
use std::os::fd::OwnedFd;

use crate::enlarge_gl::Engine;
use crate::jvm::Listener;
use crate::media::MediaHost;

/// Une image confiée à la file met moins que cela à en sortir.
const ARRIVES: Duration = Duration::from_millis(60);
/// Tant d'images de suite jamais arrivées : ce décodeur ne sait pas.
const MISSED: u32 = 3;
/// Rien reçu depuis ce temps : le bureau est immobile, et l'image en place est à redemander.
const STILL: Duration = Duration::from_millis(150);

/// Où MediaCodec écrit quand l'image est agrandie.
struct Queue {
    reader: ImageReader,
    came: Arc<(Mutex<bool>, Condvar)>,
}

impl Queue {
    fn new((w, h): (u32, u32)) -> Result<Self, String> {
        let why = |e| format!("file d'images refusée ({e:?})");
        // Trois : celle qu'on dessine, la suivante, et une d'avance pour le décodeur.
        let mut reader = ImageReader::new_with_usage(w as i32, h as i32, ImageFormat::PRIVATE, HardwareBufferUsage::GPU_SAMPLED_IMAGE, 3).map_err(why)?;
        let came = Arc::new((Mutex::new(false), Condvar::new()));
        let c = came.clone();
        let heard = move |_: &ImageReader| {
            *c.0.lock().unwrap_or_else(|e| e.into_inner()) = true;
            c.1.notify_all();
        };
        reader.set_image_listener(Box::new(heard)).map_err(why)?;
        Ok(Self { reader, came })
    }

    /// La plus récente des images arrivées ; `None` : rien à temps.
    fn take(&self) -> Option<(Image, Option<OwnedFd>)> {
        let until = Instant::now() + ARRIVES;
        loop {
            // SAFETY : la clôture est donnée à la puce avant toute lecture (`Engine::draw`).
            if let Ok(AcquireResult::Image(i)) = unsafe { self.reader.acquire_latest_image_async() } {
                return Some(i);
            }
            let left = until.checked_duration_since(Instant::now())?;
            let c = self.came.0.lock().unwrap_or_else(|e| e.into_inner());
            let (mut c, _) = self.came.1.wait_timeout_while(c, left, |c| !*c).unwrap_or_else(|e| e.into_inner());
            *c = false;
        }
    }
}

enum Card {
    Rest,
    /// Le contexte et ses nuanceurs se préparent à côté ; l'image va droit à l'écran d'ici là.
    Warming(JoinHandle<Result<Engine, String>>),
    Ready(Engine),
}

/// Ce que devient une image du décodeur.
pub enum Way<'a> {
    /// Droit à la surface, comme toujours.
    Direct(OutputBuffer<'a>),
    /// Agrandie et montrée.
    Shown,
    /// Perdue en route.
    Lost,
    /// Le décodeur n'a pas repris la surface : il est à refaire.
    Broken,
}

/// L'agrandissement d'un décodeur, tenu par son fil de sortie.
pub struct Enlarger {
    screen: u32,
    card: Card,
    queue: Option<Queue>,
    missed: u32,
    /// Les réglages sous lesquels la dernière image a été montrée, et quand.
    turn: u64,
    last: Instant,
    /// Montrée telle quelle alors que la règle la veut agrandie, à partir de ce moment.
    due: Option<Instant>,
}

impl Default for Enlarger {
    fn default() -> Self {
        Self { screen: new_screen(), card: Card::Rest, queue: None, missed: 0, turn: 0, last: Instant::now(), due: None }
    }
}

impl Enlarger {
    /// Montre `b` agrandie si la règle le veut ; sinon la rend, à montrer comme
    /// avant. `size` : la taille de l'image décodée.
    pub fn show<'a>(&mut self, host: &dyn MediaHost, codec: &MediaCodec, b: OutputBuffer<'a>, size: (u32, u32)) -> Way<'a> {
        let Some((rule, to)) = host.enlarge() else { return Way::Direct(b) };
        if !rule.is_on() && self.queue.is_none() {
            return Way::Direct(b);
        }
        (self.turn, self.last, self.due) = (rule.turn(), Instant::now(), None);
        let draw = if size.0 == 0 || to.0 == 0 { Draw::Plain } else { rule.picture(self.screen, true, size, to) };
        let sharpness = match draw {
            Draw::Sharp(s) => s,
            d => {
                if let Draw::Wait(s) = d {
                    self.due = Some(self.last + Duration::from_secs_f64(s));
                }
                return if self.leave(host, codec) { Way::Direct(b) } else { Way::Broken };
            }
        };
        if !self.warm(host) {
            // La même image est à refaire dès que la puce est prête, même sur un bureau immobile.
            self.due = matches!(self.card, Card::Warming(_)).then_some(self.last);
            return Way::Direct(b);
        }
        if let Err(e) = self.enter(host, codec, size, to) {
            if host.window().is_some() {
                rule.unavailable(&e);
                return if self.leave(host, codec) { Way::Direct(b) } else { Way::Broken };
            }
            // La surface manque un instant : rien à reprocher à la puce, à refaire à son retour.
            self.due = Some(self.last);
            if self.queue.is_none() {
                return Way::Direct(b);
            }
            let _ = codec.release_output_buffer(b, false);
            return Way::Lost;
        }
        let start = Instant::now();
        // Perdue en route sur un bureau immobile, aucune autre ne la remplacerait : à redemander.
        self.due = Some(self.last);
        if let Err(e) = codec.release_output_buffer(b, true) {
            log::warn!("agrandissement : image refusée par la file ({e:?})");
            return Way::Lost;
        }
        let (Some(q), Card::Ready(engine)) = (&self.queue, &mut self.card) else { return Way::Lost };
        let drawn = match q.take() {
            Some((image, ready)) => {
                self.missed = 0;
                engine.draw(&image, ready, sharpness, start)
            }
            None if self.missed + 1 < MISSED => {
                self.missed += 1;
                return Way::Lost;
            }
            None => Err("ce décodeur n'écrit pas dans la file".into()),
        };
        match drawn {
            Ok(ms) => {
                self.due = None;
                rule.drawn(ms);
                Way::Shown
            }
            // Surface retirée : la suite le dira, rien à reprocher à la puce.
            Err(_) if host.window().is_none() => Way::Lost,
            Err(e) => {
                rule.unavailable(&e);
                if self.leave(host, codec) { Way::Lost } else { Way::Broken }
            }
        }
    }

    /// Aucune image depuis un moment. Le réglage a changé, ou la puce est prête :
    /// l'image en place ne suivra pas d'elle-même, le décodeur n'en a plus
    /// rien ; vrai, une fois : en redemander une.
    pub fn stale(&mut self, host: &dyn MediaHost) -> bool {
        let Some((rule, _)) = host.enlarge() else { return false };
        if host.window().is_none() || self.last.elapsed() < STILL || (!rule.is_on() && self.queue.is_none()) {
            return false;
        }
        let due = self.due.is_some_and(|t| Instant::now() >= t) && !matches!(&self.card, Card::Warming(t) if !t.is_finished());
        if !due && self.turn == rule.turn() {
            return false;
        }
        (self.turn, self.due) = (rule.turn(), None);
        true
    }

    /// La puce est prête ? Sinon, la prépare à côté : ni cette image ni les suivantes n'attendent.
    fn warm(&mut self, host: &dyn MediaHost) -> bool {
        if let Card::Warming(t) = &self.card {
            if !t.is_finished() {
                return false;
            }
            let Card::Warming(t) = std::mem::replace(&mut self.card, Card::Rest) else { return false };
            match t.join().unwrap_or_else(|_| Err("préparation interrompue".into())) {
                Ok(e) => self.card = Card::Ready(e),
                Err(e) => {
                    if let Some((rule, _)) = host.enlarge() {
                        rule.unavailable(&e);
                    }
                    return false;
                }
            }
        }
        if let Card::Ready(_) = self.card {
            return true;
        }
        let hdr = host.hdr();
        if let Ok(t) = std::thread::Builder::new().name("kybernow-agrandir".into()).spawn(move || Engine::new(hdr)) {
            self.card = Card::Warming(t);
        }
        false
    }

    /// Le décodeur passe à la file, et la puce graphique prend la surface.
    fn enter(&mut self, host: &dyn MediaHost, codec: &MediaCodec, from: (u32, u32), to: (u32, u32)) -> Result<(), String> {
        let Card::Ready(engine) = &mut self.card else { return Err("puce graphique absente".into()) };
        if engine.size() == Some((from, to)) {
            return Ok(());
        }
        let window = host.window().ok_or("plus de surface")?;
        if self.queue.is_none() {
            let q = Queue::new(from)?;
            let w = q.reader.window().map_err(|e| format!("file d'images illisible ({e:?})"))?;
            codec.set_output_surface(&w).map_err(|e| format!("ce décodeur garde sa surface ({e:?})"))?;
            (self.queue, self.missed) = (Some(q), 0);
        }
        let at = Instant::now();
        engine.take(window, from, to, if engine.hdr { host.hdr_luminance() } else { None })?;
        log::info!("agrandissement : {} × {} → {} × {}, en {} ms", from.0, from.1, to.0, to.1, at.elapsed().as_millis());
        Ok(())
    }

    /// Retour au chemin direct. Faux : le décodeur n'a pas repris la surface.
    fn leave(&mut self, host: &dyn MediaHost, codec: &MediaCodec) -> bool {
        if let Card::Ready(e) = &mut self.card {
            e.release();
        }
        // La file ne se ferme qu'une fois le décodeur ailleurs.
        let Some(_queue) = self.queue.take() else { return true };
        let Some(window) = host.window() else { return true };
        match codec.set_output_surface(&window) {
            Ok(()) => {
                log::info!("agrandissement : rendu, l'image va droit à l'écran");
                true
            }
            Err(e) => {
                if let Some((rule, _)) = host.enlarge().filter(|_| host.window().is_some()) {
                    rule.unavailable(&format!("surface pas reprise ({e:?})"));
                }
                false
            }
        }
    }
}

/// Pour essayer l'agrandissement en HDR, jamais encore vu sur un appareil :
/// `adb shell setprop debug.kybernow.agrandir_hdr 1`, puis relancer l'app.
pub fn tries_hdr() -> bool {
    unsafe extern "C" {
        fn __system_property_get(name: *const c_char, value: *mut c_char) -> c_int;
    }
    static TRIES: OnceLock<bool> = OnceLock::new();
    *TRIES.get_or_init(|| {
        // PROP_VALUE_MAX : 92.
        let mut value: [c_char; 92] = [0; 92];
        // SAFETY : `value` a la taille que demande le système, et le nom finit par zéro.
        unsafe { __system_property_get(c"debug.kybernow.agrandir_hdr".as_ptr(), value.as_mut_ptr()) == 1 && value[0] == b'1' as c_char }
    })
}

/// Ce qu'une session, ou une partie sur une console, garde de l'agrandissement :
/// la règle, et la taille de l'image à l'écran (largeur puis hauteur, 32 bits
/// chacune ; 0 : pas encore connue).
pub struct Enlarged {
    pub rule: Enlarge,
    size: AtomicU64,
}

impl Enlarged {
    pub fn new(rule: Enlarge) -> Self {
        if let Some(c) = cuts() {
            rule.remember(c);
        }
        Self { rule, size: AtomicU64::new(0) }
    }

    /// L'image occupe tant de pixels de l'écran, sans les bandes noires.
    pub fn set_size(&self, w: u32, h: u32) {
        self.size.store(u64::from(w) << 32 | u64::from(h), Ordering::Relaxed);
    }

    /// `hdr` : l'image l'est. Rien à agrandir alors, tant qu'aucun appareil ne
    /// l'a montré : elle va droit à l'écran, et le réglage le dit, grisé.
    pub fn size(&self, hdr: bool) -> (u32, u32) {
        if hdr && !tries_hdr() {
            return (0, 0);
        }
        self.covered()
    }

    fn covered(&self) -> (u32, u32) {
        let s = self.size.load(Ordering::Relaxed);
        ((s >> 32) as u32, s as u32)
    }

    /// Ce que l'app en montre (`enlarge::View`), et s'il y a de quoi agrandir
    /// l'image de `from` pixels (`worth`) ; `None` : ne pas proposer le réglage.
    pub fn view(&self, hdr: bool, from: (u32, u32)) -> Option<serde_json::Value> {
        let view = self.rule.view(kybernow_core::i18n::current(), false)?;
        let mut v = if hdr && !tries_hdr() { refused_hdr() } else { serde_json::to_value(view).ok()? };
        let to = self.covered();
        let worth = kybernow_core::rules::upscale::worth(from, to);
        // Une image déjà à la taille de l'écran n'est pas étirée, HDR ou non.
        if v.get("hdr").is_some() && !worth && to.0 > 0 {
            v["help"] = nothing(from, to).into();
        }
        v["worth"] = worth.into();
        Some(v)
    }
}

/// Pourquoi il n'y a rien à agrandir de `from` à `to` pixels.
pub fn nothing(from: (u32, u32), to: (u32, u32)) -> String {
    use kybernow_core::upscale::State;
    let state = if from.0 < to.0 && from.1 < to.1 { State::Near } else { State::Fits };
    state.text(kybernow_core::i18n::current(), false).unwrap_or_default()
}

/// Le réglage en HDR : éteint, grisé (`hdr`), avec sa raison.
pub fn refused_hdr() -> serde_json::Value {
    serde_json::json!({ "on": false, "cut": false, "hdr": true, "help": kybernow_core::upscale::State::hdr(kybernow_core::i18n::current()) })
}

/// Coupé tout seul : l'avis de la session (`onUpscaleCut`).
pub fn announce(listener: &Listener) {
    listener.with(|env, obj| {
        let text = env.new_string(kybernow_core::upscale::State::cut_notice(kybernow_core::i18n::current()))?;
        env.call_method(obj, "onUpscaleCut", "(Ljava/lang/String;)V", &[JValue::Object(&text)]).map(|_| ())
    });
}

static CUTS: Mutex<Option<Arc<Cuts>>> = Mutex::new(None);

/// Les profils où cet appareil n'a pas suivi, retenus dans `path` (un par ligne). Au lancement :
/// la puce graphique est interrogée à côté, pour que les réglages n'attendent pas sa réponse.
pub fn install(path: PathBuf) {
    let _ = std::thread::Builder::new().name("kybernow-puce".into()).spawn(Engine::able);
    let kept: Vec<String> = std::fs::read_to_string(&path).unwrap_or_default().lines().map(str::to_owned).collect();
    let save = move |list: Vec<String>| {
        if let Err(e) = std::fs::write(&path, list.join("\n")) {
            log::warn!("agrandissement : coupure pas retenue ({e})");
        }
    };
    *CUTS.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(Cuts::new(kept, save)));
}

pub fn cuts() -> Option<Arc<Cuts>> {
    CUTS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
