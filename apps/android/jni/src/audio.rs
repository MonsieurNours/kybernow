//! Sortie du son par AAudio, en mode faible latence : le moteur de son du
//! cœur (Opus, tampon adaptatif, dérive, masquage, mixage descendant) est
//! tiré directement par le rappel temps réel d'AAudio, sans passer par Java.
//!
//! Le flux s'ouvre au premier paquet de configuration (le nombre de voies
//! est alors connu), sur un fil à part : le fil réseau de Kyber ne bloque
//! pas. Une sortie qui change (casque branché, HDMI) ferme le flux : il est
//! rouvert sur la nouvelle sortie. Une sortie qui refuse 5.1 ou 7.1 reçoit
//! la stéréo, mixée par le moteur (le nombre de voies vient de la taille
//! du tampon demandé).
//!
//! Le tampon d'AAudio s'ouvre à sa taille la plus grande : tout ce qu'il
//! contient retarde le son. Il est ramené à deux salves de la sortie, puis
//! agrandi d'une salve à chaque coupure ([`Tuner`]).

use std::mem::ManuallyDrop;
use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use jni::objects::JValue;
use ndk::audio::{
    AudioCallbackResult, AudioContentType, AudioDirection, AudioFormat, AudioPerformanceMode, AudioSharingMode, AudioStream, AudioStreamBuilder,
    AudioUsage, Clockid,
};

use kybernow_core::audio::{AudioEngine, MonotonicClock, OutputOrder};
use kybernow_core::media::{Packet, PacketHandler};

use crate::media::MediaHost;

const RATE: i32 = 48_000;

/// Un flux AAudio qui se ferme sans jamais paniquer (AND-08) : le `Drop` de
/// ndk 0.9 fait `unwrap()` sur le code d'`AAudioStream_close`, qui peut être
/// une erreur quand la sortie vient de disparaître (casque Bluetooth, HDMI).
/// Paniquer là, garde du Mutex tenue, empoisonnait la session (fin
/// « session.internal ») ou arrêtait l'app depuis un export JNI. La panique
/// est rattrapée ici (et écrite au journal par le crochet de panique).
struct Stream(ManuallyDrop<AudioStream>);
unsafe impl Send for Stream {}

impl Stream {
    fn new(s: AudioStream) -> Self {
        Self(ManuallyDrop::new(s))
    }
}

impl std::ops::Deref for Stream {
    type Target = AudioStream;
    fn deref(&self) -> &AudioStream {
        &self.0
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        // SAFETY : pris une seule fois, ici ; plus rien ne lit `self.0` ensuite.
        let s = unsafe { ManuallyDrop::take(&mut self.0) };
        let _ = s.request_stop();
        if std::panic::catch_unwind(AssertUnwindSafe(move || drop(s))).is_err() {
            log::warn!("son : fermeture d'AAudio en erreur, ignorée");
        }
    }
}

/// Le tampon d'AAudio au plus court que la sortie tient (la méthode conseillée par Android) : deux salves au départ,
/// une de plus à chaque nouvelle coupure, jamais au-delà de sa capacité. Appelé du rappel temps réel : des atomiques.
#[derive(Default)]
struct Tuner {
    /// Coupures déjà comptées.
    seen: AtomicI32,
}

/// Le tampon de départ, en salves.
const BURSTS: i32 = 2;

impl Tuner {
    /// La taille à demander au départ (`None` : la sortie ne dit pas sa salve, on n'y touche pas).
    fn first(burst: i32, capacity: i32) -> Option<i32> {
        (burst > 0).then(|| burst.saturating_mul(BURSTS).min(capacity.max(burst)))
    }

    /// La taille à demander après `xruns` coupures en tout (`None` : rien de neuf, ou déjà à la capacité).
    fn next(&self, xruns: i32, size: i32, burst: i32, capacity: i32) -> Option<i32> {
        if xruns <= self.seen.swap(xruns, Ordering::Relaxed) || burst <= 0 || size >= capacity {
            return None;
        }
        Some(size.saturating_add(burst).min(capacity))
    }
}

/// Le retard réel de la sortie, en millisecondes : ce qui est écrit et pas encore joué, d'après l'horodatage
/// d'AAudio. `None` tant que la sortie n'en a pas.
fn measured_latency_ms(stream: &AudioStream) -> Option<f64> {
    let t = stream.timestamp(Clockid::Monotonic).ok()?;
    let written = stream.frames_written();
    let now = kybernow_core::latency::now_micros() * 1000;
    let rate = stream.sample_rate().max(1) as f64;
    let ms = (written - t.frame_position) as f64 * 1000.0 / rate - (now - t.time_nanoseconds) as f64 / 1e6;
    (0.0..5000.0).contains(&ms).then_some(ms)
}

pub struct AudioSink {
    engine: Arc<AudioEngine>,
    stream: Arc<Mutex<Option<Stream>>>,
    closed: Arc<AtomicBool>,
    host: Arc<dyn MediaHost>,
}

impl AudioSink {
    pub fn new(host: Arc<dyn MediaHost>) -> Arc<Self> {
        // Ordre des voies d'Android : celui de Windows (G, D, C, LFE, arrière G, D, côtés G, D).
        let engine = Arc::new(AudioEngine::with_order(Arc::new(MonotonicClock::new()), OutputOrder::Windows));
        host.audio_engine(&engine);
        Arc::new(Self { engine, stream: Arc::new(Mutex::new(None)), closed: Arc::new(AtomicBool::new(false)), host })
    }

    fn open_later(&self) {
        let (engine, stream, closed, shared) = (self.engine.clone(), self.stream.clone(), self.closed.clone(), self.host.clone());
        let _ = std::thread::Builder::new().name("kybernow-son".into()).spawn(move || open(engine, stream, closed, shared));
    }
}

impl PacketHandler for AudioSink {
    fn packet(&self, packet: Packet<'_>) {
        match packet {
            Packet::Codec { .. } => {}
            Packet::Media { is_config: true, data, .. } => {
                self.engine.configure(data);
                self.open_later();
            }
            Packet::Media { data, .. } => {
                if !data.is_empty() {
                    self.engine.decode(data);
                }
            }
            Packet::Hole { missing_samples } => self.engine.conceal(missing_samples as usize),
        }
    }
}

impl Drop for AudioSink {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::Release);
        self.engine.stop();
        // Fermé hors du verrou (et sans panique : voir `Stream`).
        let s = self.stream.lock().unwrap_or_else(|e| e.into_inner()).take();
        drop(s);
    }
}

fn open(engine: Arc<AudioEngine>, slot: Arc<Mutex<Option<Stream>>>, closed: Arc<AtomicBool>, shared: Arc<dyn MediaHost>) {
    if closed.load(Ordering::Acquire) {
        return;
    }
    let old = slot.lock().unwrap_or_else(|e| e.into_inner()).take();
    drop(old);
    let wanted = engine.channels().max(2) as i32;
    let attempts = [(wanted, AudioSharingMode::Exclusive), (wanted, AudioSharingMode::Shared), (2, AudioSharingMode::Shared)];
    let mut opened = None;
    for (channels, sharing) in attempts {
        if channels > wanted {
            continue;
        }
        match build(engine.clone(), slot.clone(), closed.clone(), shared.clone(), channels, sharing) {
            Ok(s) => {
                opened = Some(Stream::new(s));
                break;
            }
            Err(e) => log::warn!("son : sortie {channels} voies ({sharing:?}) refusée ({e:?})"),
        }
    }
    let Some(stream) = opened else {
        log::error!("son : aucune sortie AAudio");
        return;
    };
    let (burst, capacity, opened_at) = (stream.frames_per_burst(), stream.buffer_capacity_in_frames(), stream.buffer_size_in_frames());
    if let Some(size) = Tuner::first(burst, capacity)
        && let Err(e) = stream.set_buffer_size_in_frames(size)
    {
        log::warn!("son : tampon de {size} images audio refusé ({e:?})");
    }
    if let Err(e) = stream.request_start() {
        log::error!("son : démarrage refusé ({e:?})");
        return;
    }
    let rate = stream.sample_rate().max(1) as f64;
    let buffer_ms = stream.buffer_size_in_frames() as f64 * 1000.0 / rate;
    engine.set_output_latency_ms(buffer_ms);
    let channels = stream.channel_count();
    log::info!(
        "son : AAudio {channels} voies, {} Hz, {:?}, {:?}, tampon {buffer_ms:.1} ms (salve {burst}, ouvert à {opened_at}, capacité {capacity})",
        stream.sample_rate(),
        stream.sharing_mode(),
        stream.performance_mode()
    );
    shared.listener().void("onAudioOutput", "(ID)V", &[JValue::Int(channels), JValue::Double(buffer_ms)]);
    // Fermée entre-temps (fin de session pendant l'ouverture) : le flux part tout de suite.
    if closed.load(Ordering::Acquire) {
        return;
    }
    let previous = slot.lock().unwrap_or_else(|e| e.into_inner()).replace(stream);
    drop(previous);
    // Une fois la sortie installée : son retard réel, téléviseur ou ampli HDMI non compris, au journal.
    std::thread::sleep(Duration::from_secs(5));
    if closed.load(Ordering::Acquire) {
        return;
    }
    if let Some(s) = slot.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        let size_ms = s.buffer_size_in_frames() as f64 * 1000.0 / s.sample_rate().max(1) as f64;
        let real = measured_latency_ms(s).map_or("inconnu".to_string(), |ms| format!("{ms:.0} ms"));
        log::info!("son : retard de la sortie {real}, tampon {size_ms:.1} ms après {} coupure(s)", s.x_run_count());
    }
}

fn build(
    engine: Arc<AudioEngine>,
    slot: Arc<Mutex<Option<Stream>>>,
    closed: Arc<AtomicBool>,
    shared: Arc<dyn MediaHost>,
    channels: i32,
    sharing: AudioSharingMode,
) -> ndk::audio::Result<AudioStream> {
    let fill = engine.clone();
    let tuner = Tuner::default();
    AudioStreamBuilder::new()?
        .direction(AudioDirection::Output)
        .format(AudioFormat::PCM_Float)
        .sample_rate(RATE)
        .channel_count(channels)
        .performance_mode(AudioPerformanceMode::LowLatency)
        .sharing_mode(sharing)
        .usage(AudioUsage::Game)
        .content_type(AudioContentType::Movie)
        .data_callback(Box::new(move |stream, data, frames| {
            let frames = frames.max(0) as usize;
            let n = frames * stream.channel_count().max(1) as usize;
            let out = unsafe { std::slice::from_raw_parts_mut(data as *mut f32, n) };
            fill.fill(out, frames);
            let size = stream.buffer_size_in_frames();
            if let Some(more) = tuner.next(stream.x_run_count(), size, stream.frames_per_burst(), stream.buffer_capacity_in_frames())
                && let Ok(size) = stream.set_buffer_size_in_frames(more)
            {
                fill.set_output_latency_ms(size as f64 * 1000.0 / stream.sample_rate().max(1) as f64);
            }
            AudioCallbackResult::Continue
        }))
        .error_callback(Box::new(move |_, e| {
            // Sortie débranchée ou changée : AAudio demande de rouvrir ailleurs
            // que dans ce rappel.
            log::info!("son : sortie perdue ({e:?}), réouverture");
            let (engine, slot, closed, shared) = (engine.clone(), slot.clone(), closed.clone(), shared.clone());
            let _ = std::thread::Builder::new().name("kybernow-son".into()).spawn(move || open(engine, slot, closed, shared));
        }))
        .open_stream()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffer_starts_at_two_bursts() {
        assert_eq!(Tuner::first(192, 3072), Some(384));
        // Une sortie dont la capacité tient à peine une salve et demie : jamais au-delà.
        assert_eq!(Tuner::first(1024, 1536), Some(1536));
        assert_eq!(Tuner::first(0, 1536), None);
    }

    #[test]
    fn buffer_grows_one_burst_per_underrun() {
        let t = Tuner::default();
        assert_eq!(t.next(0, 384, 192, 960), None);
        assert_eq!(t.next(1, 384, 192, 960), Some(576));
        // La même coupure ne compte qu'une fois.
        assert_eq!(t.next(1, 576, 192, 960), None);
        assert_eq!(t.next(3, 576, 192, 960), Some(768));
        assert_eq!(t.next(4, 900, 192, 960), Some(960));
        assert_eq!(t.next(5, 960, 192, 960), None);
    }
}
