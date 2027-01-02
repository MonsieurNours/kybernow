//! Décodage de l'image par MediaCodec, rendu direct sur la surface de la
//! `SurfaceView` (l'écran la reçoit sans composition).
//!
//! Les paquets arrivent sur le fil réseau de Kyber, qui ne doit jamais
//! bloquer : ils sont recopiés et passés au fil du décodeur (entrée du
//! codec). Un second fil vide la sortie : chaque image décodée part à
//! l'écran ; si plusieurs attendent, seule la plus récente est montrée, les
//! autres sont écartées (comme sur les autres apps).
//!
//! Ce qu'il faut faire de chaque paquet est décidé par la machine du cœur
//! (`frames::FrameFlow`, la même que Windows, Linux et LG) : le jeu de
//! paramètres (SPS/PPS, VPS, en-tête de séquence AV1) gardé et placé devant
//! chaque image clé qui démarre un décodeur (MediaCodec le lit dans le flux,
//! sans `csd-0`, quel que soit le format), l'attente d'une image clé ou d'une
//! image de reprise après une perte, l'image clé redemandée au repos, le
//! format jamais annoncé ouvert d'office. Ici : les étapes exécutées sur
//! MediaCodec et sur PyroWave.
//!
//! Un décodeur qui refuse, qui accepte tout sans rien rendre ou qui lâche en
//! route est refait autrement, palier par palier (`decoder::Ladder` du cœur,
//! gardé par la session ; docs/link-ui.md, « Image qui ne démarre pas ») : les
//! deux fils disent ce qu'ils voient, `act` exécute. Le journal donne le nom
//! du décodeur, les clés posées, le palier et le délai de la première image,
//! ou son absence.
//!
//! PyroWave (`pwv1`, docs/pyrowave-client-android.md) passe à côté de
//! MediaCodec : décodé par Vulkan et présenté sur la même surface par une
//! swapchain (`crate::pyrowave`), sur ce même fil. Chaque image est une image
//! clé : une image incomplète est sautée, jamais d'image clé demandée ; si
//! plusieurs attendent, seule la plus récente est décodée.

use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use ndk::media::media_codec::{DequeuedInputBufferResult, DequeuedOutputBufferInfoResult, MediaCodec, MediaCodecDirection};
use ndk::media::media_format::MediaFormat;

use kybernow_core::decoder::{format_label, Action, Ladder, Rung, Stream, Trouble};
use kybernow_core::frames::{FrameFlow, Step};
use kybernow_core::enlarge::new_screen;
use kybernow_core::latency;
use kybernow_core::media::{Packet, PacketHandler, FOURCC_AV1, FOURCC_HEVC, FOURCC_PYROWAVE};
use kybernow_core::profile::HdrLuminance;
use kybernow_core::pyrowave::Config;
use kybernow_core::rules::sps;
use kybernow_core::upscale::Draw;

use crate::enlarge::{Enlarger, Way};
use crate::media::MediaHost;
use crate::pacing::{self, Pacing, Show};
use crate::pyrowave::{PwSession, Shown};

const BUFFER_FLAG_KEY_FRAME: u32 = 1;

pub enum Msg {
    Codec(u32),
    Config(Vec<u8>),
    /// `resume` : image de reprise après une perte (docs/reprise-apres-perte.md).
    Frame { key: bool, pts: u64, data: Vec<u8>, received: i64, resume: Option<u64> },
    Hole,
    /// Des images jetées avant le décodeur (file pleine) : seule une image
    /// clé relance.
    Dropped,
    /// La surface a changé (recréée, ou retirée en arrière-plan).
    Surface,
    Stop,
}

/// Un flux d'image (un par démarrage de l'image).
/// Images en file au plus : au-delà (décodeur qui cale), les suivantes sont
/// jetées et comptées comme un trou, au lieu de remplir la mémoire (AND-26).
const MAX_QUEUED: usize = 120;

pub struct VideoSink {
    tx: Mutex<Sender<Msg>>,
    queued: Arc<AtomicUsize>,
    overflowing: AtomicBool,
    thread: Mutex<Option<JoinHandle<()>>>,
    /// Le fil n'a pas fini à temps : il ne touche plus à rien de partagé.
    abandoned: Arc<AtomicBool>,
    host: Arc<dyn MediaHost>,
}

impl VideoSink {
    pub fn new(host: Arc<dyn MediaHost>) -> Arc<Self> {
        let (tx, rx) = channel();
        host.set_video_tx(tx.clone());
        let h = host.clone();
        let queued = Arc::new(AtomicUsize::new(0));
        let q = queued.clone();
        let abandoned = Arc::new(AtomicBool::new(false));
        let a = abandoned.clone();
        let thread = std::thread::Builder::new()
            .name("kybernow-image".into())
            .spawn(move || DecodeLoop::new(h, q, a).run(rx))
            .ok();
        Arc::new(Self { tx: Mutex::new(tx), queued, overflowing: AtomicBool::new(false), thread: Mutex::new(thread), abandoned, host })
    }

    fn send(&self, m: Msg) {
        let _ = self.tx.lock().unwrap().send(m);
    }
}

impl PacketHandler for VideoSink {
    fn packet(&self, packet: Packet<'_>) {
        match packet {
            Packet::Codec { codec } => self.send(Msg::Codec(codec)),
            Packet::Media { is_config: true, data, .. } => self.send(Msg::Config(data.to_vec())),
            Packet::Media { is_key, pts, data, resume, .. } => {
                self.host.received_bytes(data.len());
                if self.queued.load(Ordering::Acquire) >= MAX_QUEUED {
                    if !self.overflowing.swap(true, Ordering::AcqRel) {
                        log::warn!("image : {MAX_QUEUED} images en attente, les suivantes sont jetées");
                    }
                    self.host.hole();
                    self.send(Msg::Dropped);
                    return;
                }
                self.overflowing.store(false, Ordering::Release);
                self.queued.fetch_add(1, Ordering::AcqRel);
                self.send(Msg::Frame { key: is_key, pts, data: data.to_vec(), received: latency::now_micros(), resume });
            }
            Packet::Hole { .. } => {
                self.host.hole();
                self.send(Msg::Hole);
            }
        }
    }
}

impl Drop for VideoSink {
    /// Sur le fil réseau de Kyber : un décodeur qui ne se ferme pas (service
    /// des médias bloqué) ne doit pas retenir la fin de la session. Au bout de
    /// [`CLOSE_WITHIN`], son fil est laissé finir seul.
    fn drop(&mut self) {
        self.send(Msg::Stop);
        let Some(t) = self.thread.lock().unwrap().take() else { return };
        let asked = Instant::now();
        while !t.is_finished() {
            if asked.elapsed() >= CLOSE_WITHIN {
                // Sous le verrou des paliers : à son réveil, ce fil le voit
                // avant d'y toucher (`DecodeLoop::ladder`).
                let _ladder = self.host.ladder().lock().unwrap_or_else(|e| e.into_inner());
                self.abandoned.store(true, Ordering::Release);
                log::error!("image : le décodeur ne se ferme pas, laissé après {} s", CLOSE_WITHIN.as_secs());
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        let _ = t.join();
    }
}

/// Ouvrir ou fermer un décodeur plus lentement que cela se note au journal.
const SLOW: Duration = Duration::from_millis(500);

/// Attente au plus de la fermeture d'un décodeur à la fin d'un flux.
const CLOSE_WITHIN: Duration = Duration::from_secs(2);

/// Le codec, partagé entre le fil d'entrée et celui de sortie (MediaCodec
/// le permet : une file d'entrée et une file de sortie indépendantes).
struct Codec(MediaCodec);
unsafe impl Send for Codec {}
unsafe impl Sync for Codec {}

struct Decoder {
    codec: Arc<Codec>,
    stop: Arc<AtomicBool>,
    output: Option<JoinHandle<()>>,
    signs: Arc<Signs>,
    /// Pour le journal : l'ouverture, les images données et refusées, et le
    /// nombre de bilans déjà écrits.
    opened: Instant,
    given: u32,
    full: u32,
    reports: usize,
}

/// Bilans du décodeur au journal, en secondes après son ouverture.
const REPORTS: [u64; 4] = [1, 3, 10, 60];

/// Ce que le fil de sortie voit du décodeur, lu par celui d'entrée.
#[derive(Default)]
struct Signs {
    /// Images rendues et montrées.
    shown: AtomicU64,
    /// Images rendues, puis écartées pour rattraper un retard de l'écran
    /// (`pacing.rs`) : le décodeur a fait son travail.
    paced: AtomicU64,
    /// Ce qui prouve que le décodeur rend ses images, pour les paliers : une
    /// image montrée, ou écartée par la cadence tant que la dernière rendue à la
    /// surface a été montrée. Si la surface les refuse, dès le départ ou en
    /// cours de partie, celles que la cadence écarte ne prouvent rien.
    outputs: AtomicU64,
    /// La sortie ne rend plus que des erreurs : son fil s'est arrêté.
    broken: AtomicBool,
    /// Images décodées, montrées ou non.
    decoded: AtomicU64,
    /// La première image donnée au décodeur.
    first_in: OnceLock<Instant>,
    /// Essais : ce décodeur-ci fait semblant d'être en panne.
    #[cfg(test)]
    fault: tests::Fault,
}

impl Decoder {
    fn tally(&self, queued: &AtomicUsize) -> String {
        let [decoded, shown, paced] = [&self.signs.decoded, &self.signs.shown, &self.signs.paced].map(|n| n.load(Ordering::Acquire));
        format!(
            "{} données, {} refusées, {decoded} décodées, {shown} montrées, {paced} sautées pour rattraper l'écran, {} en attente",
            self.given,
            self.full,
            queued.load(Ordering::Acquire)
        )
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        let at = Instant::now();
        self.stop.store(true, Ordering::Release);
        if let Some(t) = self.output.take() {
            let _ = t.join();
        }
        let joined = at.elapsed();
        let _ = self.codec.0.stop();
        if at.elapsed() > SLOW {
            log::warn!("image : décodeur fermé en {} ms (dont {} ms pour sa sortie)", at.elapsed().as_millis(), joined.as_millis());
        }
    }
}

/// Instant de réception de chaque image envoyée au décodeur (latence).
type Received = Arc<Mutex<VecDeque<(u64, i64)>>>;

/// Le repos du fil de l'image : la machine du cœur redemande alors l'image
/// clé attendue (`FrameFlow::idle`).
const IDLE: Duration = Duration::from_millis(100);

/// Une image à décoder.
struct Media {
    pts: u64,
    key: bool,
    data: Vec<u8>,
    received: i64,
}

struct DecodeLoop {
    host: Arc<dyn MediaHost>,
    /// Ce qu'il faut faire de chaque paquet (`frames::FrameFlow` du cœur).
    flow: FrameFlow,
    decoder: Option<Decoder>,
    received: Received,
    /// PyroWave : la session d'affichage Vulkan (ouverte à la première image),
    /// le dernier paquet de configuration, un échec d'ouverture (réessayé avec
    /// la surface suivante) et le format dont le nom a été donné à Kotlin.
    pw: Option<PwSession>,
    pw_config: Option<Config>,
    pw_failed: bool,
    pw_announced: Option<Config>,
    /// Agrandir (docs/agrandissement.md) : l'écran pour la règle, si c'est en
    /// place, les réglages suivis, quand redessiner, et la dernière image, pour
    /// un bureau immobile.
    pw_screen: u32,
    pw_large: bool,
    pw_turn: u64,
    pw_due: Option<Instant>,
    pw_last: Option<Media>,
    /// Le repli de la session a été demandé au cœur (une fois : `pyrowave_failed`).
    pw_fallback: bool,
    /// Le dernier changement de surface pris en compte (`SurfaceGate`).
    surface_gen: u64,
    /// Images en file (`VideoSink::queued`).
    queued: Arc<AtomicUsize>,
    /// L'image va repartir autrement (format, définition), ou plus rien ne
    /// décode : ce flux est ignoré jusqu'à sa fin.
    halted: bool,
    /// Des images arrivent sans surface où les montrer : dit une fois.
    blind: bool,
    /// Voir `VideoSink::abandoned`.
    abandoned: Arc<AtomicBool>,
}

impl DecodeLoop {
    fn new(host: Arc<dyn MediaHost>, queued: Arc<AtomicUsize>, abandoned: Arc<AtomicBool>) -> Self {
        let flow = FrameFlow::new(host.wanted());
        Self {
            host,
            flow,
            decoder: None,
            received: Arc::new(Mutex::new(VecDeque::with_capacity(64))),
            pw: None,
            pw_config: None,
            pw_failed: false,
            pw_announced: None,
            pw_screen: new_screen(),
            pw_large: false,
            pw_turn: 0,
            pw_due: None,
            pw_last: None,
            pw_fallback: false,
            surface_gen: 0,
            queued,
            halted: false,
            blind: false,
            abandoned,
        }
    }

    fn pyrowave(&self) -> bool {
        self.flow.fourcc() == FOURCC_PYROWAVE
    }

    fn run(mut self, rx: Receiver<Msg>) {
        let mut pending: VecDeque<Msg> = VecDeque::new();
        self.surface_gen = self.host.surface_gate().generation();
        // Abandonné pendant un appel bloqué : plus rien à faire ici.
        while !self.abandoned() {
            let m = match pending.pop_front() {
                Some(m) => m,
                None => match rx.recv_timeout(IDLE) {
                    Ok(m) => self.took(m),
                    Err(RecvTimeoutError::Timeout) => {
                        self.watch();
                        if self.halted {
                            continue;
                        }
                        self.pyrowave_again();
                        let steps = self.flow.idle(Instant::now());
                        self.apply(steps, None);
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                },
            };
            // La surface a changé : avant toute image en file, le décodeur la
            // lâche, et le fil principal qui attend dans `surfaceDestroyed` le
            // sait (AND-04). `Msg::Surface` ne sert qu'à réveiller ce fil.
            let g = self.host.surface_gate().generation();
            if g != self.surface_gen && !self.abandoned() {
                self.surface_gen = g;
                self.surface_changed();
                self.host.surface_gate().released(g);
            }
            if self.halted {
                match m {
                    Msg::Stop => break,
                    // Un flux neuf sur ce même fil : on reprend.
                    Msg::Codec(_) => self.halted = false,
                    _ => continue,
                }
            }
            // PyroWave : seule la plus récente des images en attente est
            // décodée (les autres comptent parmi les images perdues).
            let m = match m {
                Msg::Frame { .. } if self.pyrowave() => {
                    let mut latest = m;
                    while let Ok(next) = rx.try_recv().map(|n| self.took(n)) {
                        if matches!(next, Msg::Frame { .. }) {
                            latest = next;
                        } else {
                            pending.push_back(next);
                            break;
                        }
                    }
                    latest
                }
                m => m,
            };
            // Le format que la session demande (profil changé, repli de
            // PyroWave) : ouvert d'office s'il n'est jamais annoncé.
            self.flow.set_wanted(self.host.wanted());
            match m {
                Msg::Codec(c) => {
                    self.decoder = None;
                    self.pw = None;
                    self.pw_config = None;
                    self.pw_failed = false;
                    self.pw_announced = None;
                    self.pw_last = None;
                    let steps = self.flow.codec(c);
                    self.apply(steps, None);
                }
                Msg::Config(bytes) => {
                    // La dernière image n'a plus ce format : ne plus la redessiner.
                    self.pw_last = None;
                    let steps = self.flow.config(&bytes);
                    self.apply(steps, None);
                }
                Msg::Frame { key, pts, data, received, resume } => {
                    let steps = self.flow.frame(key, &data, resume, Instant::now());
                    self.apply(steps, Some(Media { pts, key, data, received }));
                }
                Msg::Hole => {
                    let steps = self.flow.lost();
                    self.apply(steps, None);
                }
                Msg::Dropped => {
                    self.ladder_note(false);
                    let steps = self.flow.dropped();
                    self.apply(steps, None);
                }
                Msg::Surface => {}
                Msg::Stop => break,
            }
            self.watch();
        }
        self.decoder = None;
        self.pw = None;
        // Tout est lâché. Un fil abandonné ne répond que de la surface qu'il
        // connaissait : la suivante est peut-être celle d'un autre.
        let g = if self.abandoned() { self.surface_gen } else { self.host.surface_gate().generation() };
        self.host.surface_gate().released(g);
    }

    fn abandoned(&self) -> bool {
        self.abandoned.load(Ordering::Acquire)
    }

    /// Les paliers de la session, que ce fil partage avec les suivants ;
    /// `None` s'il a été abandonné : il s'arrête là.
    fn ladder<R>(&mut self, f: impl FnOnce(&mut Ladder) -> R) -> Option<R> {
        let r = {
            let mut l = self.host.ladder().lock().unwrap_or_else(|e| e.into_inner());
            (!self.abandoned()).then(|| {
                let r = f(&mut l);
                crate::decoders::save(l.memory());
                r
            })
        };
        self.halted |= r.is_none();
        r
    }

    /// Un message sorti de la file : une image de moins en attente.
    fn took(&self, m: Msg) -> Msg {
        if matches!(m, Msg::Frame { .. }) {
            self.queued.fetch_sub(1, Ordering::AcqRel);
        }
        m
    }

    /// Exécute les étapes de la machine du cœur, dans l'ordre.
    fn apply(&mut self, steps: Vec<Step>, media: Option<Media>) {
        let mut media = media;
        for step in steps {
            if self.halted {
                return;
            }
            match step {
                Step::Open(fourcc) if fourcc == FOURCC_PYROWAVE => {
                    // La session d'affichage s'ouvre à la première image (il lui faut la surface).
                    self.pw = None;
                    self.pw_failed = false;
                }
                Step::Open(_) => self.open_decoder(media.as_ref().map_or(&[], |m| &m.data)),
                Step::Configure(c) => self.pw_config = Some(c),
                Step::Decode { head, .. } => {
                    let Some(m) = media.take() else { continue };
                    if self.pyrowave() {
                        self.pyrowave_frame(m);
                    } else {
                        self.feed(&head, m);
                    }
                }
                Step::Skip => {}
                Step::Lost => self.host.keyframe_lost(),
                // Sans surface (arrière-plan), rien à demander : la surface
                // revenue redemandera l'image clé (AND-15).
                Step::Keyframe => {
                    if self.host.window().is_some() {
                        self.host.request_keyframe();
                    }
                }
                Step::Recovered { .. } => self.host.keyframe_recovered(),
            }
        }
    }

    /// Surface refaite ou retirée : décodeur (ou swapchain) lâché ; une image
    /// clé redemandée seulement s'il y a de nouveau où l'afficher.
    fn surface_changed(&mut self) {
        self.decoder = None;
        self.pw = None;
        self.pw_failed = false;
        let steps = self.flow.reset(Instant::now());
        self.apply(steps, None);
    }

    /// Le décodeur MediaCodec du format annoncé. Sans surface (arrière-plan),
    /// il se rouvrira sur l'image clé que la surface revenue redemandera.
    /// Refusé (il est peut-être encore pris ailleurs), il est réessayé un peu
    /// plus tard, sur une prochaine image clé. `data` : l'image clé en main.
    fn open_decoder(&mut self, data: &[u8]) {
        self.decoder = None;
        if self.host.window().is_none() {
            if !std::mem::replace(&mut self.blind, true) {
                log::warn!("image : des images arrivent, mais il n'y a pas de surface où les montrer");
            }
            let steps = self.flow.reset(Instant::now());
            self.apply(steps, None);
            return;
        }
        let now = Instant::now();
        let (width, height) = self.host.video_size();
        let stream = Stream { format: self.flow.fourcc(), hdr: self.host.hdr(), width, height };
        match self.ladder(|l| l.ready(now)) {
            Some(true) => {}
            Some(false) => return self.flow.postpone(),
            None => return,
        }
        let Some(action) = self.ladder(|l| l.stream(stream)) else { return };
        self.act(action);
        if self.halted {
            return;
        }
        let Some(action) = self.ladder(|l| l.opening()) else { return };
        self.act(action);
        if self.halted {
            return;
        }
        log::info!(
            "image : flux {} {width} × {height}{}, {} octets de paramètres, image clé de {} octets",
            format_label(stream.format),
            if stream.hdr { " HDR" } else { "" },
            self.flow.parameters().len(),
            data.len()
        );
        match self.open(data) {
            // Abandonné pendant l'ouverture : le décodeur est refermé là.
            Some(d) => self.decoder = self.ladder(|l| l.opened()).map(|()| d),
            // La surface vient d'être retirée : elle redemandera l'image.
            None if self.host.window().is_none() => {
                self.ladder(|l| l.surface_gone());
                self.flow.postpone();
            }
            None => {
                let Some(action) = self.ladder(|l| l.refused(Instant::now())) else { return };
                self.act(action);
                if !self.halted {
                    self.flow.postpone();
                }
            }
        }
    }

    /// Une image donnée au décodeur, prise ou non : dit aux paliers.
    fn ladder_note(&mut self, accepted: bool) {
        let Some(d) = &mut self.decoder else { return };
        let now = Instant::now();
        d.signs.first_in.get_or_init(|| now);
        d.given += accepted as u32;
        d.full += !accepted as u32;
        self.ladder(|l| l.offered(accepted, now));
    }

    /// Ce que le décodeur a rendu jusqu'ici, et ce qu'il faut en faire. Sans
    /// rien à redire (toujours, sur un appareil qui marche) : deux lectures.
    fn watch(&mut self) {
        let Some(d) = &mut self.decoder else { return };
        let (outputs, broken) = (d.signs.outputs.load(Ordering::Acquire), d.signs.broken.load(Ordering::Acquire));
        if REPORTS.get(d.reports).is_some_and(|s| d.opened.elapsed().as_secs() >= *s) {
            log::info!("image : {} s après l'ouverture, {}", REPORTS[d.reports], d.tally(&self.queued));
            d.reports += 1;
        }
        let now = Instant::now();
        let Some(action) = self.ladder(|l| if broken { l.broke(now) } else { l.check(outputs, now) }) else { return };
        if action != Action::Keep {
            self.act(action);
            if !self.halted {
                let steps = self.flow.reset(now);
                self.apply(steps, None);
            }
        }
    }

    /// Le décodeur a rendu une erreur : refait au même palier, ou au suivant.
    fn broke(&mut self) {
        let Some(action) = self.ladder(|l| l.broke(Instant::now())) else { return };
        self.act(action);
        self.decoder = None;
        if !self.halted {
            let steps = self.flow.reset(Instant::now());
            self.apply(steps, None);
        }
    }

    /// Exécute la décision des paliers : décodeur fermé, et la session
    /// prévenue de ce qui change.
    fn act(&mut self, action: Action) {
        if action == Action::Keep {
            return;
        }
        let Some((trouble, rung, fallback, known)) = self.ladder(|l| (l.take_trouble(), l.rung(), l.fallback(), l.decoded_before())) else { return };
        let format = format_label(self.flow.fourcc());
        match trouble {
            Some(Trouble::Mute { frames, after }) => {
                log::warn!("image : aucune image rendue en {} ms ({frames} prises, {format})", after.as_millis())
            }
            Some(Trouble::Refused) => log::warn!("image : décodeur refusé ({format})"),
            Some(Trouble::Stuck) => log::warn!("image : décodeur bloqué à l'ouverture ({format})"),
            Some(Trouble::Failed) => log::warn!("image : décodeur en erreur avant sa première image ({format})"),
            Some(Trouble::Unstable) => log::warn!("image : décodeur refait trop souvent ({format})"),
            Some(Trouble::Late) => log::warn!("image : le décodeur logiciel ne suit pas ({format})"),
            None => {}
        }
        // Fermé avant tout autre : la surface n'accepte qu'un décodeur.
        if let Some(d) = self.decoder.take() {
            log::info!("image : décodeur fermé, {}", d.tally(&self.queued));
        }
        match action {
            Action::Keep => {}
            Action::Reopen => {
                log::info!("image : décodeur à rouvrir, palier « {} »", rung.label());
                self.host.decoder_retrying(known);
                if rung == Rung::Software && fallback.level.is_some() {
                    self.host.decoder_fallback(fallback);
                }
            }
            Action::Restart => {
                log::info!("image : flux à relancer, palier « {} », {fallback:?}", rung.label());
                self.halted = true;
                self.host.decoder_fallback(fallback);
            }
            Action::GiveUp => {
                log::error!("image : aucun décodeur de cet appareil n'affiche l'image");
                self.halted = true;
                self.host.decoder_failed(known);
            }
        }
    }

    /// Une image PyroWave : session d'affichage ouverte sur la surface au
    /// besoin, décodeur au format du paquet de configuration (ou, faute de lui,
    /// à la taille de la session en SDR), puis décodage et présentation.
    fn pyrowave_frame(&mut self, m: Media) {
        if self.pw.is_none() {
            if self.pw_failed {
                return;
            }
            let Some(window) = self.host.window() else { return };
            match PwSession::open(window) {
                Ok(s) => (self.pw, self.pw_large) = (Some(s), false),
                Err(e) => {
                    log::error!("PyroWave : affichage impossible ({e})");
                    self.failed();
                    return;
                }
            }
        }
        let config = self.pw_config.unwrap_or_else(|| {
            let (w, h) = self.host.video_size();
            crate::pyrowave::fallback(&m.data, w, h)
        });
        let luminance = if config.hdr { self.host.hdr_luminance() } else { None };
        let Some(pw) = self.pw.as_mut() else { return };
        if !pw.configure(config, luminance) {
            log::error!("PyroWave : décodeur impossible pour {}", config.label());
            self.pw = None;
            self.failed();
            return;
        }
        let Some(pw) = self.pw.as_ref() else { return };
        if self.pw_announced != Some(config) {
            self.pw_announced = Some(config);
            let name = pw.describe();
            log::info!("image : décodeur {name} ({} × {})", config.width, config.height);
            self.host.decoder_opened(&name);
            self.host.decoded_size(config.width, config.height);
            self.host.video_sized(config.width, config.height);
        }
        let Some(enlarged) = self.pyrowave_enlarge((config.width, config.height)) else { return };
        let Some(pw) = self.pw.as_ref() else { return };
        let shown = pw.frame(&m.data);
        if enlarged
            && shown == Shown::Shown
            && let Some((rule, _)) = self.host.enlarge()
        {
            match pw.cost() {
                ms if ms < 0.0 => rule.unavailable("refusé par la puce graphique"),
                ms => rule.drawn(ms),
            }
        }
        let again = m.received == 0;
        match shown {
            // Redessinée : elle a déjà compté.
            Shown::Shown if again => {}
            Shown::Shown => {
                // Rendu GPU terminé et présenté : l'écran la montre au balayage suivant.
                let decoded = latency::now_micros();
                self.host.frame_displayed(m.pts, m.received, decoded, decoded + self.host.frame_period_micros());
            }
            // Jamais montrée : comptée parmi les images perdues.
            Shown::Skipped => {}
            Shown::Lost => {
                log::warn!("PyroWave : surface ou GPU perdu, affichage refait à l'image suivante");
                self.pw = None;
            }
        }
        self.pw_last = Some(m);
    }

    /// L'agrandissement de l'image qui vient, si la règle le veut ; éteint, rien
    /// n'est touché. `None` : surface perdue.
    fn pyrowave_enlarge(&mut self, size: (u32, u32)) -> Option<bool> {
        let (rule, to) = match self.host.enlarge() {
            Some(e) if e.0.is_on() || self.pw_large => e,
            _ => return Some(false),
        };
        self.pw_turn = rule.turn();
        self.pw_due = None;
        let want = match if to.0 == 0 { Draw::Plain } else { rule.picture(self.pw_screen, true, size, to) } {
            Draw::Sharp(s) => Some((to, s)),
            Draw::Wait(s) => {
                self.pw_due = Some(Instant::now() + Duration::from_secs_f64(s));
                None
            }
            Draw::Plain => None,
        };
        if want.is_some() || self.pw_large {
            use crate::pyrowave::Enlarged;
            self.pw_large = match self.pw.as_ref()?.enlarge(want) {
                Enlarged::Done => want.is_some(),
                // Redessinée dès qu'ils sont prêts, même sur un bureau immobile.
                Enlarged::Later => {
                    self.pw_due = Some(Instant::now() + Duration::from_millis(50));
                    false
                }
                Enlarged::Never => {
                    rule.unavailable("refusé par la puce graphique");
                    false
                }
                Enlarged::Lost => {
                    self.pw = None;
                    return None;
                }
            };
        }
        Some(self.pw_large)
    }

    /// Bureau immobile : la dernière image est redessinée quand le réglage ou
    /// la taille a changé.
    fn pyrowave_again(&mut self) {
        let Some((rule, _)) = self.host.enlarge().filter(|_| self.pyrowave() && self.pw.is_some()) else { return };
        let turned = (rule.is_on() || self.pw_large) && rule.turn() != self.pw_turn;
        if (turned || self.pw_due.is_some_and(|t| Instant::now() >= t))
            && let Some(m) = self.pw_last.take()
        {
            self.pyrowave_frame(Media { received: 0, ..m });
        }
    }

    /// PyroWave ne s'ouvre pas sur cet appareil (swapchain, décodeur) : plus
    /// d'essai avec cette surface, et, une fois pour le flux, le repli de la
    /// session (« Image en HEVC : PyroWave n'a pas pu démarrer sur cet
    /// appareil. », docs/link-ui.md, « PyroWave ») : l'image repart dans le
    /// format qu'aurait pris Auto.
    fn failed(&mut self) {
        self.pw_failed = true;
        if !self.pw_fallback {
            self.pw_fallback = true;
            self.host.pyrowave_failed();
        }
    }

    /// Confie l'image à MediaCodec, `head` (les paramètres du flux, devant une
    /// image clé qui démarre le décodeur) d'abord.
    fn feed(&mut self, head: &[u8], m: Media) {
        let Some(d) = &self.decoder else { return };
        let codec = d.codec.clone();
        match codec.0.dequeue_input_buffer(Duration::from_millis(40)) {
            Ok(DequeuedInputBufferResult::Buffer(mut buf)) => {
                // Un décodeur mort entre-temps n'a plus de tampon : le NDK panique.
                let room = catch_unwind(AssertUnwindSafe(|| {
                    let b = buf.buffer_mut();
                    (b.as_mut_ptr() as *mut u8, b.len())
                }));
                let Ok((dst, room)) = room else {
                    log::warn!("image : tampon du décodeur perdu");
                    self.broke();
                    return;
                };
                let n = head.len() + m.data.len();
                if n > room {
                    log::warn!("image : {n} octets pour un tampon de {room}");
                    // Le tampon est rendu au codec, vide : sinon il serait perdu pour la session.
                    let _ = codec.0.queue_input_buffer(buf, 0, 0, m.pts, 0);
                    self.ladder_note(false);
                    let steps = self.flow.dropped();
                    self.apply(steps, None);
                    return;
                }
                // Copie directe dans le tampon du codec (non initialisé, assez grand : vérifié plus haut).
                unsafe {
                    std::ptr::copy_nonoverlapping(head.as_ptr(), dst, head.len());
                    std::ptr::copy_nonoverlapping(m.data.as_ptr(), dst.add(head.len()), m.data.len());
                }
                {
                    let mut r = self.received.lock().unwrap();
                    if r.len() == 64 {
                        r.pop_front();
                    }
                    r.push_back((m.pts, m.received));
                }
                let flags = if m.key { BUFFER_FLAG_KEY_FRAME } else { 0 };
                if let Err(e) = codec.0.queue_input_buffer(buf, 0, n, m.pts, flags) {
                    log::warn!("image : envoi au décodeur refusé ({e:?})");
                    self.ladder_note(false);
                    let steps = self.flow.failed(Instant::now());
                    self.apply(steps, None);
                    return;
                }
                self.flow.fed(m.pts);
                self.ladder_note(true);
            }
            Ok(DequeuedInputBufferResult::TryAgainLater) => {
                log::warn!("image : décodeur saturé, image écartée");
                self.ladder_note(false);
                let steps = self.flow.dropped();
                self.apply(steps, None);
            }
            Err(e) => {
                log::warn!("image : décodeur en erreur ({e:?}), refait à la prochaine image clé");
                self.broke();
            }
        }
    }

    /// Ouvre le décodeur du flux au palier en cours. `data` : l'image clé qui
    /// l'ouvre, où chercher les paramètres s'ils ne sont pas venus à part.
    fn open(&mut self, data: &[u8]) -> Option<Decoder> {
        let window = self.host.window()?;
        let rung = self.ladder(|l| l.rung())?;
        let hdr = self.host.hdr();
        let o = Opening {
            fourcc: self.flow.fourcc(),
            size: self.host.video_size(),
            hdr,
            luminance: if hdr { self.host.hdr_luminance() } else { None },
            rung,
            config: self.flow.parameters(),
            key: data,
        };
        #[cfg(test)]
        tests::before_open(o.fourcc, rung);
        let (codec, name) = open_codec(&o, &window)?;
        if self.abandoned() {
            return None;
        }
        self.host.decoder_opened(&name);
        let codec = Arc::new(Codec(codec));
        let stop = Arc::new(AtomicBool::new(false));
        let signs = Arc::new(Signs {
            #[cfg(test)]
            fault: tests::fault(o.fourcc, rung),
            ..Signs::default()
        });
        let (c, st, sh, rec, si) = (codec.clone(), stop.clone(), self.host.clone(), self.received.clone(), signs.clone());
        let left = self.abandoned.clone();
        let output = std::thread::Builder::new()
            .name("kybernow-affichage".into())
            .spawn(move || {
                // Une panique (le NDK, sur un décodeur mort) est une erreur du décodeur, pas un fil perdu.
                if catch_unwind(AssertUnwindSafe(|| drain(c, &|| st.load(Ordering::Acquire) || left.load(Ordering::Acquire), sh, rec, &si))).is_err() {
                    si.broken.store(true, Ordering::Release);
                }
            })
            .ok()?;
        Some(Decoder { codec, stop, output: Some(output), signs, opened: Instant::now(), given: 0, full: 0, reports: 0 })
    }
}

/// Ce qu'il faut pour ouvrir un décodeur MediaCodec.
pub(crate) struct Opening<'a> {
    pub fourcc: u32,
    /// Taille de la session.
    pub size: (u32, u32),
    pub hdr: bool,
    pub luminance: Option<HdrLuminance>,
    pub rung: Rung,
    /// Les paramètres du flux venus à part, et l'image clé qui ouvre.
    pub config: &'a [u8],
    pub key: &'a [u8],
}

/// Les décodeurs logiciels d'Android, dans l'ordre (Codec2, puis OMX).
fn software_names(fourcc: u32) -> &'static [&'static str] {
    match fourcc {
        FOURCC_HEVC => &["c2.android.hevc.decoder", "OMX.google.hevc.decoder"],
        FOURCC_AV1 => &["c2.android.av1-dav1d.decoder", "c2.android.av1.decoder", "c2.android.gav1.decoder"],
        _ => &["c2.android.avc.decoder", "OMX.google.h264.decoder"],
    }
}

/// Android 11 : la clé `low-latency` n'existe pas avant.
fn has_low_latency() -> bool {
    unsafe extern "C" {
        fn android_get_device_api_level() -> std::ffi::c_int;
    }
    unsafe { android_get_device_api_level() >= 30 }
}

/// Crée, configure et démarre le décodeur ; rend aussi son nom. `None`, noté
/// au journal, si l'appareil refuse.
pub(crate) fn open_codec(o: &Opening, window: &ndk::native_window::NativeWindow) -> Option<(MediaCodec, String)> {
    let mime = match o.fourcc {
        FOURCC_HEVC => "video/hevc",
        FOURCC_AV1 => "video/av01",
        _ => "video/avc",
    };
    let palier = o.rung.label();
    let at = Instant::now();
    let codec = if o.rung == Rung::Software {
        software_names(o.fourcc).iter().find_map(|n| MediaCodec::from_codec_name(n))
    } else {
        MediaCodec::from_decoder_type(mime)
    };
    let Some(codec) = codec else {
        log::error!("image : pas de décodeur {mime} (palier « {palier} »)");
        return None;
    };
    let created = at.elapsed();
    let name = codec.name().unwrap_or_default();
    let configure = |vendor: bool| {
        let (f, keys) = format(o, mime, vendor);
        codec.configure(&f, Some(window), MediaCodecDirection::Decoder).map(|()| keys)
    };
    let keys = match o.rung {
        Rung::Full => configure(true).or_else(|_| configure(false)),
        _ => configure(false),
    };
    let keys = match keys {
        Ok(k) => k,
        Err(e) => {
            log::error!("image : décodeur {name} ({mime}, palier « {palier} ») impossible à configurer ({e:?})");
            return None;
        }
    };
    let configured = at.elapsed();
    if let Err(e) = codec.start() {
        log::error!("image : décodeur {name} ({mime}, palier « {palier} ») impossible à démarrer ({e:?})");
        return None;
    }
    log::info!("image : décodeur {name} ({mime}, {keys}), palier « {palier} », ouvert en {} ms", at.elapsed().as_millis());
    if at.elapsed() > SLOW {
        log::warn!("image : ouverture lente (créé en {} ms, configuré à {} ms)", created.as_millis(), configured.as_millis());
    }
    Some((codec, name))
}

/// Format du décodeur, et ce qui y est posé (pour le journal). Au palier
/// habituel : faible latence (Android 11), priorité temps réel, et, avec
/// `vendor`, les clés des fabricants connues pour couper la remise en ordre
/// des images (Qualcomm, Samsung Exynos, Amlogic). Aux suivants, rien de tout
/// cela ; à partir de « taille exacte », ni taille maximale ni priorité, et
/// les paramètres du flux donnés d'avance (`csd-0`, `csd-1`).
/// En HDR10 (HEVC Main 10 ou AV1 10 bits) : profil HDR10, BT.2020 et PQ
/// annoncés (le flux les porte aussi dans son VUI ou son en-tête de
/// séquence), pour que la surface soit étiquetée HDR10 et que l'écran passe
/// en HDR ; sur un écran qui ne l'est plus, Android ramène l'image au SDR.
/// `luminance` : les métadonnées HDR10 de secours (`hdr-static-info`), que le
/// décodeur ne prend que si le flux n'a pas les siennes.
fn format(o: &Opening, mime: &str, vendor: bool) -> (MediaFormat, String) {
    let mut f = MediaFormat::new();
    let exact = o.rung >= Rung::Exact;
    let hevc = o.fourcc == FOURCC_HEVC;
    // L'AV1 a ses paramètres dans le flux, sous une autre forme.
    let sets = if exact && o.fourcc != FOURCC_AV1 {
        let sets = sps::parameter_sets(o.config, hevc);
        if sps::size(&sets, hevc).is_some() { sets } else { sps::parameter_sets(o.key, hevc) }
    } else {
        Vec::new()
    };
    let (w, h) = sps::size(&sets, hevc).unwrap_or(o.size);
    let mut keys = format!("{w} × {h}");
    f.set_str("mime", mime);
    f.set_i32("width", w as i32);
    f.set_i32("height", h as i32);
    if exact {
        // Assez pour une image clé presque pas compressée.
        f.set_i32("max-input-size", (w * h * 3 / 4).clamp(1 << 20, 16 << 20) as i32);
        if !sets.is_empty() {
            if hevc {
                f.set_buffer("csd-0", &sps::annex_b(&sets));
            } else {
                let of = |kind: u8| sets.iter().copied().filter(|u| u[0] & 0x1f == kind).collect::<Vec<_>>();
                f.set_buffer("csd-0", &sps::annex_b(&of(7)));
                f.set_buffer("csd-1", &sps::annex_b(&of(8)));
            }
            keys.push_str(", paramètres du flux");
        }
    } else {
        f.set_i32("max-width", w.max(3840) as i32);
        f.set_i32("max-height", h.max(2160) as i32);
        f.set_i32("priority", 0);
        keys.push_str(", taille maximale, temps réel");
    }
    if o.rung == Rung::Full && has_low_latency() {
        f.set_i32("low-latency", 1);
        keys.push_str(", faible latence");
    }
    if o.hdr && (hevc || o.fourcc == FOURCC_AV1) {
        // MediaCodecInfo.CodecProfileLevel.HEVCProfileMain10HDR10 et AV1ProfileMain10HDR10 (0x1000 tous deux) ;
        // MediaFormat.COLOR_STANDARD_BT2020, COLOR_TRANSFER_ST2084, COLOR_RANGE_LIMITED.
        f.set_i32("profile", 0x1000);
        f.set_i32("color-standard", 6);
        f.set_i32("color-transfer", 6);
        f.set_i32("color-range", 2);
        if let Some(l) = o.luminance {
            f.set_buffer("hdr-static-info", &crate::hdr::static_info(l));
        }
        keys.push_str(", HDR10");
    }
    if vendor {
        f.set_i32("vendor.qti-ext-dec-picture-order.enable", 1);
        f.set_i32("vendor.qti-ext-dec-low-latency.enable", 1);
        f.set_i32("vendor.rtc-ext-dec-low-latency.enable", 1);
        f.set_i32("vendor.low-latency.enable", 1);
        keys.push_str(", clés des fabricants");
    }
    (f, keys)
}

/// La sortie rend tant d'erreurs de suite (5 ms entre elles) : le décodeur est
/// perdu, il est refait.
const OUTPUT_ERRORS: u32 = 10;

/// Fil de sortie : montre la plus récente des images décodées. S'arrête quand
/// le décodeur ne rend plus que des erreurs (`Signs::broken`).
fn drain(codec: Arc<Codec>, stop: &dyn Fn() -> bool, host: Arc<dyn MediaHost>, received: Received, signs: &Signs) {
    let c = &codec.0;
    let mut pace = Pacing::default();
    // La dernière image rendue à la surface a été montrée.
    let mut accepted = false;
    let mut errors = 0;
    // Le décodeur rend les horodatages reçus (sinon : voir plus bas).
    let mut exact = false;
    let mut warned = false;
    // Agrandie, l'image passe par la puce graphique ; sinon, rien ne change.
    let mut enlarger = Enlarger::default();
    let mut size = (0, 0);
    while !stop() {
        let mut latest = None;
        let mut timeout = Duration::from_millis(20);
        loop {
            match c.dequeue_output_buffer(timeout) {
                Ok(DequeuedOutputBufferInfoResult::Buffer(b)) => {
                    errors = 0;
                    signs.decoded.fetch_add(1, Ordering::AcqRel);
                    #[cfg(test)]
                    match signs.fault {
                        tests::Fault::Mute => {
                            let _ = c.release_output_buffer(b, false);
                            continue;
                        }
                        tests::Fault::BreaksAfter(n) if signs.shown.load(Ordering::Acquire) >= n => panic!("décodeur mort (essai)"),
                        _ => {}
                    }
                    if let Some(old) = latest.replace(b) {
                        let pts = old.info().presentation_time_us() as u64;
                        let _ = c.release_output_buffer(old, false);
                        host.skipped(pts);
                    }
                    timeout = Duration::ZERO;
                }
                Ok(DequeuedOutputBufferInfoResult::OutputFormatChanged) => {
                    let f = c.output_format();
                    let (w, h) = match f.rect("crop") {
                        Some((l, t, r, b)) => ((r - l + 1).max(0) as u32, (b - t + 1).max(0) as u32),
                        None => (f.i32("width").unwrap_or(0) as u32, f.i32("height").unwrap_or(0) as u32),
                    };
                    log::info!(
                        "image : sortie {w} × {h} (tampon {} × {}, couleur {:#x})",
                        f.i32("stride").or(f.i32("width")).unwrap_or(0),
                        f.i32("slice-height").or(f.i32("height")).unwrap_or(0),
                        f.i32("color-format").unwrap_or(0)
                    );
                    if w > 0 && h > 0 {
                        size = (w, h);
                        host.decoded_size(w, h);
                        host.video_sized(w, h);
                    }
                }
                Ok(DequeuedOutputBufferInfoResult::OutputBuffersChanged) => {}
                Ok(DequeuedOutputBufferInfoResult::TryAgainLater) => break,
                Err(e) => {
                    if !stop() {
                        if errors == 0 {
                            log::warn!("image : sortie du décodeur en erreur ({e:?})");
                        }
                        errors += 1;
                        if errors >= OUTPUT_ERRORS {
                            signs.broken.store(true, Ordering::Release);
                            return;
                        }
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    break;
                }
            }
        }
        let Some(b) = latest else {
            if enlarger.stale(&*host) {
                host.request_keyframe();
            }
            continue;
        };
        let pts = b.info().presentation_time_us() as u64;
        let decoded = latency::now_micros();
        let found = matching(&mut received.lock().unwrap(), pts, &mut exact);
        if found.is_some_and(|(p, _)| p != pts) && !std::mem::replace(&mut warned, true) {
            log::warn!("image : ce décodeur ne rend pas les horodatages reçus");
        }
        let way = enlarger.show(&*host, c, b, size);
        // Agrandie, elle est déjà dans la surface, la puce graphique ayant fini ; aucune file à rattraper.
        let large = !matches!(way, Way::Direct(_));
        let b = match way {
            Way::Direct(b) => Some(b),
            Way::Shown => None,
            Way::Lost => {
                accepted = false;
                host.skipped(found.map_or(pts, |(p, _)| p));
                continue;
            }
            Way::Broken => {
                signs.broken.store(true, Ordering::Release);
                return;
            }
        };
        // Android 11 et avant : montrée, ou écartée quand un retard est installé (`pacing.rs`).
        let now = latency::now_micros() * 1000;
        let show = if large { Show::Now } else { pace.next(now, pacing::screen(now), pacing::television()) };
        #[cfg(test)]
        let show = if signs.fault == tests::Fault::Paced && signs.shown.load(Ordering::Acquire) > 0 { Show::Skip } else { show };
        let shown = match show {
            // Rendu demandé maintenant : l'écran le montre au balayage suivant.
            Show::Now => now / 1000 + host.frame_period_micros(),
            Show::At(shown) => shown / 1000,
            Show::Skip => {
                if let Some(b) = b {
                    let _ = c.release_output_buffer(b, false);
                }
                signs.paced.fetch_add(1, Ordering::AcqRel);
                signs.outputs.fetch_add(u64::from(accepted), Ordering::AcqRel);
                host.skipped(found.map_or(pts, |(p, _)| p));
                continue;
            }
        };
        #[cfg(test)]
        if let tests::Fault::RefusesAfter(n) = signs.fault
            && signs.shown.load(Ordering::Acquire) >= n
        {
            if let Some(b) = b {
                let _ = c.release_output_buffer(b, false);
            }
            accepted = false;
            continue;
        }
        if let Some(b) = b
            && let Err(e) = c.release_output_buffer(b, true)
        {
            log::warn!("image : image décodée refusée par la surface ({e:?})");
            accepted = false;
            continue;
        }
        accepted = true;
        signs.outputs.fetch_add(1, Ordering::AcqRel);
        if signs.shown.fetch_add(1, Ordering::AcqRel) == 0 {
            let ms = signs.first_in.get().map_or(0, |t| t.elapsed().as_millis());
            log::info!("image : première image {ms} ms après la première reçue");
        }
        if let Some((pts, rx)) = found {
            host.frame_displayed(pts, rx, decoded, shown);
        }
    }
}

/// L'image donnée au décodeur qu'il rend à `pts`, retirée avec celles d'avant.
/// `exact` : il a déjà rendu un horodatage reçu. S'il ne l'a jamais fait, il
/// les change (arrondis, repartis de zéro) : l'image est la plus proche, à
/// défaut la plus ancienne. Sans cela, la session la croirait jamais montrée
/// et relancerait le flux.
fn matching(given: &mut VecDeque<(u64, i64)>, pts: u64, exact: &mut bool) -> Option<(u64, i64)> {
    let mut at = given.iter().position(|(p, _)| *p == pts);
    *exact |= at.is_some();
    if at.is_none() && !*exact {
        let near = given.iter().enumerate().map(|(i, (p, _))| (i, p.abs_diff(pts))).min_by_key(|(_, d)| *d);
        at = near.map(|(i, d)| if d < 1_000_000 { i } else { 0 });
    }
    let i = at?;
    let found = given[i];
    given.drain(..=i);
    Some(found)
}

/// Sur un appareil ou un émulateur, avec le vrai MediaCodec et sans Station
/// (apps/android/tests/decodeur/run.sh) : le flux d'un fichier donné comme
/// Kyber le livre, et des décodeurs en panne à certains paliers.
#[cfg(test)]
mod tests {
    use super::*;
    use kybernow_core::decoder::{Ability, Fallback, Known, Memory};
    use kybernow_core::media::FOURCC_H264;
    use kybernow_core::nal;
    use ndk::hardware_buffer::HardwareBufferUsage;
    use kybernow_core::enlarge::Enlarge;
    use ndk::media::image_reader::{AcquireResult, ImageFormat, ImageReader};
    use ndk::native_window::NativeWindow;

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub enum Fault {
        #[default]
        None,
        /// Il décode, mais rien n'en sort.
        Mute,
        /// Son fil de sortie meurt après tant d'images.
        BreaksAfter(u64),
        /// Son ouverture ne rend la main qu'après tant de millisecondes.
        Hangs(u64),
        /// La cadence de l'écran écarte toutes ses images après la première.
        Paced,
        /// La surface refuse toutes ses images après tant d'images montrées.
        RefusesAfter(u64),
    }

    /// Avant chaque ouverture : celles qui bloquent.
    pub fn before_open(fourcc: u32, rung: Rung) {
        if let Fault::Hangs(ms) = fault(fourcc, rung) {
            std::thread::sleep(Duration::from_millis(ms));
        }
    }

    /// Un décodeur H.264 branché sur `window` pendant `ms` : MediaCodec
    /// refuse alors d'y en brancher un autre.
    fn hold(window: &NativeWindow, ms: u64) {
        let (window, (tx, rx)) = (window.clone(), channel());
        std::thread::spawn(move || {
            let o = Opening { fourcc: FOURCC_H264, size: (1280, 720), hdr: false, luminance: None, rung: Rung::Plain, config: &[], key: &[] };
            let held = open_codec(&o, &window).expect("premier décodeur sur la surface");
            tx.send(()).unwrap();
            std::thread::sleep(Duration::from_millis(ms));
            let _ = held.0.stop();
        });
        rx.recv().unwrap();
    }

    type Faults = fn(u32, Rung) -> Fault;
    static FAULTS: Mutex<Faults> = Mutex::new(|_, _| Fault::None);

    pub fn fault(fourcc: u32, rung: Rung) -> Fault {
        (FAULTS.lock().unwrap())(fourcc, rung)
    }

    struct Host {
        window: NativeWindow,
        gate: crate::gate::SurfaceGate,
        ladder: Mutex<Ladder>,
        wanted: u32,
        size: (u32, u32),
        shown: AtomicUsize,
        first: OnceLock<Instant>,
        decoders: Mutex<Vec<String>>,
        sizes: Mutex<Vec<(u32, u32)>>,
        retries: AtomicUsize,
        fallbacks: Mutex<Vec<Fallback>>,
        failed: AtomicUsize,
        skipped: AtomicUsize,
        key: AtomicBool,
        /// Images clés demandées.
        asked: AtomicUsize,
        /// L'agrandissement et la taille à l'écran ; sans elle, comme une console.
        enlarge: Option<(Enlarge, (u32, u32))>,
        /// Quand chaque image a été montrée, et la taille des tampons reçus par l'écran, à chaque changement.
        times: Mutex<Vec<Instant>>,
        buffers: Mutex<Vec<(u32, u32)>>,
    }

    impl MediaHost for Host {
        fn listener(&self) -> &crate::jvm::Listener {
            unreachable!("pas de JVM dans ces essais")
        }
        fn decoder_opened(&self, name: &str) {
            self.decoders.lock().unwrap().push(name.to_owned());
        }
        fn video_sized(&self, w: u32, h: u32) {
            self.sizes.lock().unwrap().push((w, h));
        }
        fn window(&self) -> Option<NativeWindow> {
            Some(self.window.clone())
        }
        fn video_size(&self) -> (u32, u32) {
            self.size
        }
        fn frame_period_micros(&self) -> i64 {
            16_667
        }
        fn set_video_tx(&self, _: Sender<Msg>) {}
        fn surface_gate(&self) -> &crate::gate::SurfaceGate {
            &self.gate
        }
        fn wanted(&self) -> u32 {
            self.wanted
        }
        fn request_keyframe(&self) {
            self.asked.fetch_add(1, Ordering::AcqRel);
            self.key.store(true, Ordering::Release);
        }
        fn keyframe_lost(&self) {
            self.key.store(true, Ordering::Release);
        }
        fn keyframe_recovered(&self) {}
        fn skipped(&self, _: u64) {
            self.skipped.fetch_add(1, Ordering::AcqRel);
        }
        fn enlarge(&self) -> Option<(&Enlarge, (u32, u32))> {
            self.enlarge.as_ref().map(|(e, to)| (e, *to))
        }
        fn frame_displayed(&self, _: u64, _: i64, _: i64, _: i64) {
            self.first.get_or_init(Instant::now);
            self.times.lock().unwrap().push(Instant::now());
            self.shown.fetch_add(1, Ordering::AcqRel);
        }
        fn ladder(&self) -> &Mutex<Ladder> {
            &self.ladder
        }
        fn decoder_retrying(&self, _: bool) {
            self.retries.fetch_add(1, Ordering::AcqRel);
        }
        fn decoder_fallback(&self, f: Fallback) {
            self.fallbacks.lock().unwrap().push(f);
        }
        fn decoder_failed(&self, _: bool) {
            self.failed.fetch_add(1, Ordering::AcqRel);
        }
    }

    /// Les images d'un fichier (une tranche par image) : paramètres, puis
    /// (image clé, données).
    fn stream(name: &str, hevc: bool) -> (Vec<u8>, Vec<(bool, Vec<u8>)>) {
        let dir = std::env::var("KN_FLUX").expect("KN_FLUX : le dossier des flux d'essai");
        let data = std::fs::read(format!("{dir}/{name}")).unwrap();
        let config = sps::annex_b(&sps::parameter_sets(&data, hevc));
        let frames = nal::units(&data)
            .filter_map(|u| {
                let (slice, key) = if hevc {
                    let k = nal::hevc_type(u)?;
                    (k < 32, (16..=21).contains(&k))
                } else {
                    let k = nal::h264_type(u)?;
                    ((1..=5).contains(&k), k == 5)
                };
                slice.then(|| (key, sps::annex_b(&[u])))
            })
            .collect();
        (config, frames)
    }

    struct Run {
        host: Arc<Host>,
        /// Délai de la première image, et durée de la fermeture.
        first: Option<Duration>,
        closed: Duration,
    }

    /// Un hôte d'essai, sur la surface d'un lecteur d'images.
    fn host(fourcc: u32, ability: Ability, memory: Memory) -> (Arc<Host>, ImageReader) {
        host_with(fourcc, ability, memory, None)
    }

    fn host_with(fourcc: u32, ability: Ability, memory: Memory, enlarge: Option<(Enlarge, (u32, u32))>) -> (Arc<Host>, ImageReader) {
        binder_threads();
        let _ = log::set_logger(&Stderr).map(|()| log::set_max_level(log::LevelFilter::Info));
        let reader = ImageReader::new_with_usage(1920, 1080, ImageFormat::PRIVATE, HardwareBufferUsage::GPU_SAMPLED_IMAGE, 4).unwrap();
        let host = Arc::new(Host {
            window: reader.window().unwrap(),
            gate: Default::default(),
            ladder: Mutex::new(Ladder::new(flux(fourcc), ability, memory)),
            wanted: fourcc,
            size: (1920, 1080),
            shown: AtomicUsize::new(0),
            first: OnceLock::new(),
            decoders: Mutex::default(),
            sizes: Mutex::default(),
            retries: AtomicUsize::new(0),
            fallbacks: Mutex::default(),
            failed: AtomicUsize::new(0),
            skipped: AtomicUsize::new(0),
            key: AtomicBool::new(false),
            asked: AtomicUsize::new(0),
            enlarge,
            times: Mutex::default(),
            buffers: Mutex::default(),
        });
        (host, reader)
    }

    fn flux(format: u32) -> Stream {
        Stream { format, hdr: false, width: 1920, height: 1080 }
    }

    /// Joue `secs` de flux à 60 images par seconde ; une image clé demandée
    /// arrive aussitôt.
    fn play(fourcc: u32, ability: Ability, memory: Memory, faults: Faults, secs: f32) -> Run {
        *FAULTS.lock().unwrap() = faults;
        let (host, reader) = host(fourcc, ability, memory);
        let r = play_on(&host, &reader, fourcc, secs);
        *FAULTS.lock().unwrap() = |_, _| Fault::None;
        r
    }

    fn play_on(host: &Arc<Host>, reader: &ImageReader, fourcc: u32, secs: f32) -> Run {
        play_file(host, reader, if fourcc == FOURCC_HEVC { "essai.h265" } else { "essai.h264" }, fourcc, secs, |_| true)
    }

    /// Le flux d'un fichier ; `each` reçoit le temps écoulé avant chaque image, et dit si elle part
    /// (sinon, comme un bureau immobile : seule une image clé demandée part).
    fn play_file(host: &Arc<Host>, reader: &ImageReader, file: &str, fourcc: u32, secs: f32, mut each: impl FnMut(f32) -> bool) -> Run {
        let (config, frames) = stream(file, fourcc == FOURCC_HEVC);
        let sink = VideoSink::new(host.clone());
        sink.packet(Packet::Codec { codec: fourcc });
        sink.packet(Packet::Media { is_config: true, is_key: false, pts: 0, data: &config, resume: None });
        let start = Instant::now();
        // Des horodatages comme ceux de Kyber : grands, en microsecondes.
        let (mut at, mut n) = (0, 0u64);
        while start.elapsed().as_secs_f32() < secs {
            let asked = host.key.swap(false, Ordering::AcqRel);
            if asked {
                at = 0;
            }
            if each(start.elapsed().as_secs_f32()) || asked {
                let (key, data) = &frames[at % frames.len()];
                sink.packet(Packet::Media { is_config: false, is_key: *key, pts: 1_700_000_000_000_000 + n * 16_667, data, resume: None });
                (at, n) = (at + 1, n + 1);
            }
            if let Ok(AcquireResult::Image(i)) = reader.acquire_latest_image() {
                let d = i.hardware_buffer().unwrap().describe();
                let mut b = host.buffers.lock().unwrap();
                if b.last() != Some(&(d.width, d.height)) {
                    b.push((d.width, d.height));
                }
            }
            std::thread::sleep(Duration::from_micros(16_667));
        }
        let closing = Instant::now();
        drop(sink);
        Run { first: host.first.get().map(|f| f.duration_since(start)), closed: closing.elapsed(), host: host.clone() }
    }

    /// Une app a des fils pour les réponses du service des médias ; ce
    /// binaire non, et MediaCodec attendrait sans fin.
    fn binder_threads() {
        use std::ffi::{c_char, c_int, c_void};
        unsafe extern "C" {
            fn dlopen(name: *const c_char, flags: c_int) -> *mut c_void;
            fn dlsym(lib: *mut c_void, name: *const c_char) -> *mut c_void;
        }
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| unsafe {
            let lib = dlopen(c"libbinder_ndk.so".as_ptr(), 2);
            let start = dlsym(lib, c"ABinderProcess_startThreadPool".as_ptr());
            assert!(!start.is_null(), "ABinderProcess_startThreadPool absente");
            std::mem::transmute::<*mut c_void, extern "C" fn()>(start)();
        });
    }

    struct Stderr;
    impl log::Log for Stderr {
        fn enabled(&self, _: &log::Metadata) -> bool {
            true
        }
        fn log(&self, r: &log::Record) {
            eprintln!("    {:5} {}", r.level(), r.args());
        }
        fn flush(&self) {}
    }

    const HOST: Ability = Ability { h264: true, level: true };

    impl Run {
        #[track_caller]
        fn check(&self, openings: usize, shown: bool) {
            let (n, opened) = (self.host.shown.load(Ordering::Acquire), self.host.decoders.lock().unwrap().clone());
            eprintln!("    → {n} images montrées, la première à {:?}, décodeurs {opened:?}, fermé en {:?}", self.first, self.closed);
            assert_eq!(opened.len(), openings, "ouvertures");
            assert_eq!(n > 0, shown);
            assert!(self.closed < CLOSE_WITHIN);
        }
        fn rung(&self) -> Rung {
            self.host.ladder.lock().unwrap().rung()
        }
        fn known(&self, fourcc: u32) -> Option<Known> {
            self.host.ladder.lock().unwrap().memory().get(&flux(fourcc))
        }
    }

    #[test]
    fn un_decodeur_qui_marche() {
        for fourcc in [FOURCC_H264, FOURCC_HEVC] {
            let r = play(fourcc, HOST, Memory::default(), |_, _| Fault::None, 6.0);
            r.check(1, true);
            assert_eq!(r.rung(), Rung::Full);
            assert_eq!(r.known(fourcc).map(|k| k.rung()), Some(Rung::Full), "retenu");
            assert_eq!(r.host.retries.load(Ordering::Acquire), 0, "la session n'entend parler de rien");
            assert_eq!(r.host.sizes.lock().unwrap().last(), Some(&(1920, 1080)));
        }
    }

    #[test]
    fn muet_puis_chaque_palier() {
        let r = play(FOURCC_HEVC, HOST, Memory::default(), |_, r| if r == Rung::Full { Fault::Mute } else { Fault::None }, 4.0);
        r.check(2, true);
        assert_eq!(r.rung(), Rung::Plain);
        assert!(r.first.unwrap() < Duration::from_millis(3000));
        // La taille exacte et les paramètres du flux conviennent au vrai décodeur.
        for fourcc in [FOURCC_H264, FOURCC_HEVC] {
            let r = play(fourcc, HOST, Memory::default(), |_, r| if r < Rung::Exact { Fault::Mute } else { Fault::None }, 5.5);
            r.check(3, true);
            assert_eq!(r.rung(), Rung::Exact);
        }
        // Le décodeur logiciel, trouvé par son nom ; sans H.264 (invité), dans le même format.
        for fourcc in [FOURCC_H264, FOURCC_HEVC] {
            let r = play(fourcc, Ability::default(), Memory::default(), |_, r| if r < Rung::Software { Fault::Mute } else { Fault::None }, 7.0);
            r.check(4, true);
            assert_eq!(r.rung(), Rung::Software);
        }
    }

    #[test]
    fn muet_partout() {
        // Hôte : trois essais en HEVC, puis la session est priée de passer en H.264.
        let r = play(FOURCC_HEVC, HOST, Memory::default(), |_, _| Fault::Mute, 7.0);
        r.check(3, false);
        assert_eq!(*r.host.fallbacks.lock().unwrap(), [Fallback { h264: true, level: None }]);
        // Invité : quatre essais, puis la fin, dite une fois.
        let r = play(FOURCC_HEVC, Ability::default(), Memory::default(), |_, _| Fault::Mute, 9.0);
        r.check(4, false);
        assert_eq!(r.host.failed.load(Ordering::Acquire), 1);
        assert!(r.host.fallbacks.lock().unwrap().is_empty());
    }

    #[test]
    fn mort_en_cours_de_route() {
        // Le fil de sortie meurt : refait au même palier, puis au suivant.
        let r = play(FOURCC_H264, HOST, Memory::default(), |_, r| if r == Rung::Full { Fault::BreaksAfter(30) } else { Fault::None }, 6.0);
        r.check(4, true);
        assert_eq!(r.rung(), Rung::Plain);
        assert!(r.host.shown.load(Ordering::Acquire) > 150);
    }

    /// Relecture de la PR 17, point 1 : la surface tenue 600 ms par un autre
    /// décodeur faisait tomber tous les paliers d'un coup.
    #[test]
    fn surface_tenue_un_instant() {
        for ability in [HOST, Ability::default()] {
            let (host, reader) = host(FOURCC_HEVC, ability, Memory::default());
            hold(&host.window, 600);
            let r = play_on(&host, &reader, FOURCC_HEVC, 7.5);
            r.check(1, true);
            assert_eq!((r.rung(), r.host.failed.load(Ordering::Acquire)), (Rung::Full, 0));
            assert!(r.first.unwrap() < Duration::from_millis(1300), "{:?}", r.first);
            assert!(r.host.fallbacks.lock().unwrap().is_empty());
            assert_eq!(r.known(FOURCC_HEVC).map(|k| k.rung()), Some(Rung::Full));
        }
    }

    /// Point 7 : un fil laissé après 2 s dans une ouverture bloquée ne touche
    /// plus aux paliers ni à la surface du flux suivant quand il se réveille.
    #[test]
    fn fil_abandonne() {
        let (host, reader) = host(FOURCC_HEVC, Ability::default(), Memory::default());
        *FAULTS.lock().unwrap() = |_, r| if r == Rung::Full { Fault::Hangs(4500) } else { Fault::None };
        let r = play_on(&host, &reader, FOURCC_HEVC, 0.5);
        assert!(r.closed >= CLOSE_WITHIN && r.closed < CLOSE_WITHIN * 2, "{:?}", r.closed);
        // Une surface neuve, puis l'ouverture rend enfin la main (à 4,5 s) :
        // le fil abandonné ne la rend pas pour un autre.
        let g = host.gate.bump();
        std::thread::sleep(Duration::from_millis(2600));
        assert!(!host.gate.wait_released(g, Duration::ZERO), "surface rendue par un fil abandonné");
        assert!(host.decoders.lock().unwrap().is_empty(), "décodeur annoncé par un fil abandonné");
        // Il n'a pas non plus dit aux paliers que l'ouverture avait fini :
        // le flux suivant sait qu'elle a bloqué.
        let r = play_on(&host, &reader, FOURCC_HEVC, 2.5);
        *FAULTS.lock().unwrap() = |_, _| Fault::None;
        r.check(1, true);
        assert_eq!(r.rung(), Rung::Plain);
        assert_eq!(r.host.failed.load(Ordering::Acquire), 0);
    }

    /// Assez d'images pour juger un décodeur muet (`MUTE_FRAMES` du cœur), même
    /// sur un émulateur chargé, qui en décode peu.
    const MANY: usize = 20;

    /// Une image écartée par la cadence de l'écran (`pacing.rs`) prouve que le
    /// décodeur marche, une première montrée : il ne passe jamais pour muet ni pour
    /// bloqué, même si toutes les suivantes le sont, plus longtemps que chacun
    /// de ces délais.
    #[test]
    fn ecartees_par_la_cadence() {
        for fourcc in [FOURCC_H264, FOURCC_HEVC] {
            let r = play(fourcc, HOST, Memory::default(), |_, _| Fault::Paced, 6.0);
            r.check(1, true);
            assert!(r.host.skipped.load(Ordering::Acquire) > MANY);
            assert_eq!((r.rung(), r.host.retries.load(Ordering::Acquire), r.host.failed.load(Ordering::Acquire)), (Rung::Full, 0, 0));
            assert!(r.host.fallbacks.lock().unwrap().is_empty());
        }
    }

    /// Pendant `f`, un écran de téléviseur à 10 Hz, six fois plus lent que le flux,
    /// mesuré chaque seconde comme par `VsyncClock` : la vraie règle écarte
    /// beaucoup d'images.
    fn on_slow_screen<R>(f: impl FnOnce() -> R) -> R {
        let stop = AtomicBool::new(false);
        std::thread::scope(|s| {
            s.spawn(|| {
                while !stop.load(Ordering::Acquire) {
                    pacing::set_screen(latency::now_micros() * 1000, 100e6, true);
                    std::thread::sleep(Duration::from_millis(500));
                }
                pacing::set_screen(0, 0.0, false);
            });
            let r = catch_unwind(AssertUnwindSafe(f));
            stop.store(true, Ordering::Release);
            r.unwrap()
        })
    }

    #[test]
    fn ecran_plus_lent_que_le_flux() {
        let r = on_slow_screen(|| play(FOURCC_HEVC, HOST, Memory::default(), |_, _| Fault::None, 8.0));
        r.check(1, true);
        let skipped = r.host.skipped.load(Ordering::Acquire);
        eprintln!("    → {skipped} images écartées");
        assert!(skipped > MANY);
        assert_eq!((r.rung(), r.host.retries.load(Ordering::Acquire)), (Rung::Full, 0));
        assert_eq!(r.known(FOURCC_HEVC).map(|k| k.rung()), Some(Rung::Full));
    }

    /// À l'inverse, la cadence ne cache pas un décodeur muet : il est reconnu
    /// aussi vite, et le palier suivant montre l'image.
    #[test]
    fn muet_reconnu_malgre_la_cadence() {
        for fourcc in [FOURCC_H264, FOURCC_HEVC] {
            let r = on_slow_screen(|| play(fourcc, HOST, Memory::default(), |_, r| if r == Rung::Full { Fault::Mute } else { Fault::None }, 6.0));
            r.check(2, true);
            assert_eq!((r.rung(), r.host.retries.load(Ordering::Acquire)), (Rung::Plain, 1));
            assert!(r.first.unwrap() < Duration::from_millis(3000), "{:?}", r.first);
        }
    }

    /// Une surface qui refuse toutes les images, sur un écran plus lent que le
    /// flux : celles que la cadence écarte ne font pas passer le décodeur pour
    /// sain, et le palier suivant montre l'image.
    #[test]
    fn surface_qui_refuse_malgre_la_cadence() {
        let r = on_slow_screen(|| play(FOURCC_HEVC, HOST, Memory::default(), |_, r| if r == Rung::Full { Fault::RefusesAfter(0) } else { Fault::None }, 6.0));
        r.check(2, true);
        assert!(r.host.skipped.load(Ordering::Acquire) > 0);
        assert_eq!(r.rung(), Rung::Plain);
    }

    /// La même surface, qui se met à refuser en cours de partie : le décodeur
    /// est refait au lieu de laisser l'image figée.
    #[test]
    fn surface_qui_refuse_en_cours_de_route() {
        let r = on_slow_screen(|| play(FOURCC_HEVC, HOST, Memory::default(), |_, r| if r == Rung::Full { Fault::RefusesAfter(5) } else { Fault::None }, 8.0));
        let opened = r.host.decoders.lock().unwrap().len();
        eprintln!("    → {opened} ouvertures, {} images montrées", r.host.shown.load(Ordering::Acquire));
        assert!(opened > 1, "image figée, décodeur jamais refait");
        assert!(r.host.shown.load(Ordering::Acquire) > 5);
    }

    #[test]
    fn horodatages_changes() {
        let given = || VecDeque::from([(1_700_000_000_000_000u64, 1i64), (1_700_000_000_016_667, 2), (1_700_000_000_033_334, 3)]);
        // Rendus tels quels : l'image exacte ; un inconnu ensuite : personne.
        let (mut g, mut exact) = (given(), false);
        assert_eq!(matching(&mut g, 1_700_000_000_016_667, &mut exact), Some((1_700_000_000_016_667, 2)));
        assert_eq!((g.len(), exact), (1, true));
        assert_eq!(matching(&mut g, 7, &mut exact), None);
        // Arrondis à la milliseconde : la plus proche ; repartis de zéro : la plus ancienne.
        let (mut g, mut exact) = (given(), false);
        assert_eq!(matching(&mut g, 1_700_000_000_017_000, &mut exact).map(|f| f.1), Some(2));
        let mut g = given();
        assert_eq!(matching(&mut g, 0, &mut exact).map(|f| f.1), Some(1));
        assert_eq!((matching(&mut VecDeque::new(), 0, &mut exact), exact), (None, false));
    }

    // MARK: Agrandir l'image (docs/agrandissement.md)

    const UHD: (u32, u32) = (3840, 2160);

    fn enlarging(fourcc: u32, to: (u32, u32), on: bool) -> (Arc<Host>, ImageReader) {
        let e = Enlarge::default();
        e.set(Some(on), "bureau", 40, false);
        host_with(fourcc, HOST, Memory::default(), Some((e, to)))
    }

    /// Un seul décodeur du début à la fin, jamais en panne, et l'image continue. Le plus long trou et les images clés
    /// demandées sont seulement écrits : sur un émulateur chargé, ils sont les mêmes sans rien changer.
    #[track_caller]
    fn smooth(r: &Run) {
        r.check(1, true);
        assert_eq!((r.rung(), r.host.retries.load(Ordering::Acquire), r.host.failed.load(Ordering::Acquire)), (Rung::Full, 0, 0));
        let times = r.host.times.lock().unwrap();
        let gap = times.windows(2).map(|w| w[1] - w[0]).max().unwrap_or_default();
        eprintln!("    → tampons {:?}, plus long trou {gap:?}, {} images clés demandées", r.host.buffers.lock().unwrap(), r.host.asked.load(Ordering::Acquire));
        assert!(r.closed < crate::gate::RELEASE_TIMEOUT * 4);
    }

    fn large(b: &(u32, u32)) -> bool {
        *b == UHD
    }

    /// Éteint, ou déjà à la taille de l'écran : le décodeur ne quitte jamais la surface.
    #[test]
    fn agrandir_eteint_ne_change_rien() {
        for (to, on) in [(UHD, false), ((1920, 1080), true)] {
            let (host, reader) = enlarging(FOURCC_HEVC, to, on);
            let r = play_on(&host, &reader, FOURCC_HEVC, 3.0);
            smooth(&r);
            assert_eq!(host.buffers.lock().unwrap().len(), 1);
            assert!(!host.buffers.lock().unwrap().iter().any(large));
        }
    }

    /// Allumé, éteint, puis coupé tout seul en pleine session : toujours le même décodeur.
    #[test]
    fn agrandir_en_pleine_session() {
        for fourcc in [FOURCC_H264, FOURCC_HEVC] {
            let (host, reader) = enlarging(fourcc, UHD, false);
            let rule = |h: &Host, on| h.enlarge.as_ref().unwrap().0.set(Some(on), "bureau", 40, false);
            let (h, mut done) = (host.clone(), 0);
            let r = play_file(&host, &reader, if fourcc == FOURCC_HEVC { "essai.h265" } else { "essai.h264" }, fourcc, 13.0, move |t| {
                for (i, (at, on)) in [(2.0, true), (4.0, false), (6.0, true)].into_iter().enumerate() {
                    if t >= at && done == i {
                        rule(&h, on);
                        done += 1;
                    }
                }
                // L'appareil ne suit plus : chaque image coûte 30 ms.
                if t > 8.0 {
                    h.enlarge.as_ref().unwrap().0.drawn(30.0);
                }
                true
            });
            smooth(&r);
            let rule = &host.enlarge.as_ref().unwrap().0;
            eprintln!("    → {:?} ms par image agrandie", rule.cost());
            assert!(rule.view(kybernow_core::i18n::Lang::Fr, false).unwrap().cut);
            let b = host.buffers.lock().unwrap();
            assert_eq!(b.iter().map(large).collect::<Vec<_>>(), [false, true, false, true, false], "{b:?}");
        }
    }

    /// Un bureau immobile n'envoie plus rien : allumer agrandit quand même l'image en place.
    #[test]
    fn agrandir_un_bureau_immobile() {
        let (host, reader) = enlarging(FOURCC_HEVC, UHD, false);
        let (h, mut done) = (host.clone(), false);
        let r = play_file(&host, &reader, "essai.h265", FOURCC_HEVC, 5.0, move |t| {
            if t >= 3.0 && !std::mem::replace(&mut done, true) {
                h.enlarge.as_ref().unwrap().0.set(Some(true), "bureau", 40, false);
            }
            t < 2.0
        });
        r.check(1, true);
        assert!(host.buffers.lock().unwrap().last().is_some_and(large), "{:?}", host.buffers.lock().unwrap());
    }

    /// Plus près de l'original qu'étirée, en place, à l'endroit, couleurs gardées.
    #[test]
    fn agrandir_ressemble_a_l_original() {
        let (from, to) = ((1280usize, 720usize), (2560usize, 1440usize));
        let dir = std::env::var("KN_FLUX").unwrap();
        let file = |n: &str| std::fs::read(format!("{dir}/{n}")).unwrap();
        let (original, small) = (file("originale.rgba"), file("reduite.rgba"));
        *crate::enlarge_gl::tests::LAST.lock().unwrap() = Some(Default::default());
        let (host, reader) = enlarging(FOURCC_H264, (to.0 as u32, to.1 as u32), true);
        let r = play_file(&host, &reader, "reduite.h264", FOURCC_H264, 3.0, |_| true);
        let (size, sharp) = crate::enlarge_gl::tests::LAST.lock().unwrap().take().unwrap();
        r.check(1, true);
        assert_eq!(size, (to.0 as u32, to.1 as u32));
        std::fs::write(format!("{dir}/agrandie.rgba"), &sharp).unwrap();
        let at = |x: isize, y: isize, c: usize| f64::from(small[(y.clamp(0, from.1 as isize - 1) as usize * from.0 + x.clamp(0, from.0 as isize - 1) as usize) * 4 + c]);
        let (mut stretched, mut enlarged, mut n) = (0.0, 0.0, 0.0);
        let mut mean = [[0.0f64; 2]; 3];
        for y in 0..to.1 {
            for x in 0..to.0 {
                let (sx, sy) = ((x as f64 + 0.5) / 2.0 - 0.5, (y as f64 + 0.5) / 2.0 - 0.5);
                let (ix, iy) = (sx.floor(), sy.floor());
                let (fx, fy) = (sx - ix, sy - iy);
                for c in 0..3 {
                    let (i, j) = (ix as isize, iy as isize);
                    let s = (at(i, j, c) * (1.0 - fx) + at(i + 1, j, c) * fx) * (1.0 - fy) + (at(i, j + 1, c) * (1.0 - fx) + at(i + 1, j + 1, c) * fx) * fy;
                    let k = (y * to.0 + x) * 4 + c;
                    let (o, e) = (f64::from(original[k]), f64::from(sharp[k]));
                    stretched += (s - o).powi(2);
                    enlarged += (e - o).powi(2);
                    n += 1.0;
                    mean[c][0] += o;
                    mean[c][1] += e;
                }
            }
        }
        let means = mean.map(|[a, b]| (a / n * 3.0, b / n * 3.0));
        eprintln!("    → écart à l'original : étirée {:.0}, agrandie {:.0} ; moyennes {means:.1?}", stretched / n, enlarged / n);
        assert!(enlarged < stretched * 0.8);
        assert!(means.iter().all(|(a, b)| (a - b).abs() < 3.0));
    }

    /// Le HDR10 dépend de la puce : elle le dit sans rien casser, et le contexte se rend.
    #[test]
    fn agrandir_en_hdr_selon_la_puce() {
        for hdr in [false, true] {
            let e = crate::enlarge_gl::Engine::new(hdr);
            eprintln!("    → {} : {}", if hdr { "HDR10" } else { "SDR" }, e.as_ref().err().map_or("sait agrandir", String::as_str));
            assert!(e.is_ok() || hdr);
        }
    }
}
