//! Les sons de l'interface (docs/sons.md) : quand ils se jouent, et comment, sans connaître la sortie. L'app donne de quoi
//! l'ouvrir ; tout le reste se passe sur un fil à part, et rien n'attend un son.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const RATE: i32 = 48_000;
/// Images par rappel : 11 ms.
pub const FRAMES: u16 = 512;
/// Un son coupé s'éteint en 8 ms.
const FADE: usize = 384;
/// 12 dB plus bas pendant une session.
const QUIET: f32 = 0.25;
/// La sortie se ferme après ce silence.
const IDLE: Duration = Duration::from_secs(5);

macro_rules! sounds {
    ($($n:literal)*) => { const FILES: &[(&str, &[u8])] = &[$(($n, include_bytes!(concat!("../../../brand/v3/produits/sons/", $n, ".wav")))),*]; };
}
sounds!("pass" "back" "knock" "key" "notch" "lamp" "clap" "snag");

/// Stéréo, 16 bits, 48 kHz : le contenu du bloc « data ».
fn samples(wav: &[u8]) -> Vec<f32> {
    let mut at = 12;
    while let Some(h) = wav.get(at..at + 8) {
        let n = u32::from_le_bytes(h[4..].try_into().unwrap()) as usize;
        if &h[..4] == b"data" {
            return wav[at + 8..(at + 8 + n).min(wav.len())].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
        }
        at += 8 + n + n % 2;
    }
    Vec::new()
}
fn length(name: &str) -> f64 {
    FILES.iter().find(|f| f.0 == name).map_or(0.0, |f| (f.1.len() - 44) as f64 / 192.0)
}

/// Ce qui décide si un son se joue.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Around {
    /// « Sons de l'interface ».
    pub on: bool,
    /// Une image est à l'écran.
    pub session: bool,
    pub microphone: bool,
    /// La sortie n'accepte qu'un programme à la fois : elle est à la session, de la connexion à la fin.
    pub taken: bool,
}

/// Un à la fois, jamais sur une session ni sur un micro ouvert. Les heures sont en millisecondes.
#[derive(Default)]
struct Rules {
    playing: Option<(&'static str, f64)>,
    last: Vec<(&'static str, f64)>,
}
impl Rules {
    /// Le volume du son, ou rien : se taire.
    fn volume(&mut self, name: &'static str, a: Around, now: f64) -> Option<f32> {
        // Passage est le dernier son avant la session, Retour le premier après : ils en marquent les bords.
        let inside = a.session && !matches!(name, "pass" | "back");
        if !a.on || a.microphone || a.taken || inside && !matches!(name, "knock" | "clap") { return None }
        // Toc toc : trois secondes d'écart ; Cran : 60 ms ; les autres : pas deux fois le même geste.
        let apart = match name { "knock" => 3000.0, "notch" => 60.0, _ => 300.0 };
        if self.last.iter().any(|l| l.0 == name && now - l.1 < apart) { return None }
        // Cran ne coupe pas les autres.
        if name == "notch" && self.playing.is_some_and(|p| p.0 != "notch" && now < p.1) { return None }
        self.last.retain(|l| l.0 != name);
        self.last.push((name, now));
        self.playing = Some((name, now + length(name)));
        Some(if inside { QUIET } else { 1.0 })
    }
}

/// Ce que la sortie joue. Rappelé par elle, jamais longtemps.
#[derive(Default)]
pub struct Mixer {
    voice: Option<(Arc<Vec<f32>>, usize, f32)>,
    /// Ce qui s'éteint : le reste du son, et combien d'images il lui reste.
    leaving: Option<(Arc<Vec<f32>>, usize, f32, usize)>,
}
impl Mixer {
    fn hush(&mut self) {
        if let Some((s, at, v)) = self.voice.take() { self.leaving = Some((s, at, v, FADE)) }
    }
    fn play(&mut self, s: Arc<Vec<f32>>, volume: f32) {
        self.hush();
        self.voice = Some((s, 0, volume));
    }
    fn silent(&self) -> bool {
        self.voice.is_none() && self.leaving.is_none()
    }
    /// Stéréo entrelacée.
    pub fn fill(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        if let Some((s, at, v)) = &mut self.voice {
            let n = out.len().min(s.len() - *at);
            for (o, x) in out.iter_mut().zip(&s[*at..*at + n]) { *o += x * *v }
            *at += n;
            if *at >= s.len() { self.voice = None }
        }
        if let Some((s, at, v, left)) = &mut self.leaving {
            for o in out.chunks_exact_mut(2) {
                if *left == 0 || *at + 1 >= s.len() { *left = 0; break }
                let k = *v * *left as f32 / FADE as f32;
                (o[0], o[1]) = (o[0] + s[*at] * k, o[1] + s[*at + 1] * k);
                (*at, *left) = (*at + 2, *left - 1);
            }
            if *left == 0 { self.leaving = None }
        }
    }
}

/// Une sortie ouverte ; la lâcher la ferme.
pub type Output = Box<dyn std::any::Any>;
type Opens = Box<dyn FnOnce() -> Box<dyn FnMut(Arc<Mutex<Mixer>>) -> Option<Output>> + Send>;

enum Say { Play(&'static str, f32), Hush, Close }

/// Plus tard que cela, un son retenu ne dirait plus rien.
const LATE: f64 = 3000.0;

pub struct Sounds {
    to: Sender<Say>,
    rules: Rules,
    around: Around,
    start: Instant,
    /// Retour ou Accroc, dit pendant que la session rend encore la sortie : il sonne dès qu'elle est libre.
    held: Option<(&'static str, f64)>,
}
impl Sounds {
    /// `open` ouvre une sortie de l'app, stéréo en virgule flottante à [`RATE`], qui appelle [`Mixer::fill`].
    pub fn new(open: impl FnMut(Arc<Mutex<Mixer>>) -> Option<Output> + Send + 'static) -> Sounds {
        let (to, from) = channel();
        let make: Opens = Box::new(move || Box::new(open));
        std::thread::Builder::new().name("sons".into()).spawn(move || play(from, make())).ok();
        Sounds { to, rules: Rules::default(), around: Around::default(), start: Instant::now(), held: None }
    }
    /// Où en est l'app, à chaque tour. Micro allumé, sons coupés ou sortie à rendre : ce qui sonne s'arrête.
    pub fn around(&mut self, a: Around) {
        let old = std::mem::replace(&mut self.around, a);
        if a.taken && !old.taken { self.to.send(Say::Close).ok(); }
        else if a.microphone && !old.microphone || !a.on && old.on { self.to.send(Say::Hush).ok(); }
        if a.taken { return }
        let now = self.start.elapsed().as_secs_f64() * 1000.0;
        if let Some((name, _)) = self.held.take().filter(|h| now - h.1 < LATE) { self.say(name) }
    }
    pub fn say(&mut self, name: &'static str) {
        let now = self.start.elapsed().as_secs_f64() * 1000.0;
        // Ceux de la fin d'une session ; Accroc reste muet sur l'image.
        if self.around.taken && (name == "back" || name == "snag" && !self.around.session) { self.held = Some((name, now)); return }
        if let Some(v) = self.rules.volume(name, self.around, now) { self.to.send(Say::Play(name, v)).ok(); }
    }
}

fn play(from: Receiver<Say>, mut open: Box<dyn FnMut(Arc<Mutex<Mixer>>) -> Option<Output>>) {
    let files: Vec<(&str, Arc<Vec<f32>>)> = FILES.iter().map(|f| (f.0, Arc::new(samples(f.1)))).collect();
    let mixer = Arc::new(Mutex::new(Mixer::default()));
    let mut out: Option<Output> = None;
    loop {
        // Sortie fermée : ce fil dort jusqu'au prochain son.
        let said = if out.is_some() { from.recv_timeout(IDLE) } else { from.recv().map_err(|_| RecvTimeoutError::Disconnected) };
        match said {
            Ok(Say::Play(name, v)) => {
                let Some(f) = files.iter().find(|f| f.0 == name) else { continue };
                mixer.lock().unwrap().play(f.1.clone(), v);
                if out.is_none() { out = open(mixer.clone()) }
                // Sortie absente ou occupée : ce son est perdu, il ne sonnera pas plus tard.
                if out.is_none() { *mixer.lock().unwrap() = Mixer::default() }
            }
            Ok(Say::Hush) => mixer.lock().unwrap().hush(),
            Ok(Say::Close) => { out = None; *mixer.lock().unwrap() = Mixer::default() }
            Err(RecvTimeoutError::Timeout) => if mixer.lock().unwrap().silent() { out = None },
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: Around = Around { on: true, session: false, microphone: false, taken: false };

    #[test]
    fn les_huit_fichiers_se_lisent() {
        for (n, f) in FILES {
            let s = samples(f);
            assert!((s.len() as f64 / 96.0 - length(n)).abs() < 1.0 && s.iter().any(|x| x.abs() > 0.05) && s.iter().all(|x| x.abs() <= 0.51), "{n}");
        }
    }

    #[test]
    fn qui_se_tait_et_quand() {
        let say = |a: Around, n| Rules::default().volume(n, a, 0.0);
        assert_eq!((say(HOME, "lamp"), say(Around { on: false, ..HOME }, "lamp"), say(Around { microphone: true, ..HOME }, "knock"), say(Around { taken: true, ..HOME }, "pass")), (Some(1.0), None, None, None));
        let s = Around { session: true, ..HOME };
        assert_eq!(["knock", "clap", "pass", "back", "notch", "lamp", "key", "snag"].map(|n| say(s, n)), [Some(QUIET), Some(QUIET), Some(1.0), Some(1.0), None, None, None, None]);
        let mut r = Rules::default();
        assert!(r.volume("knock", HOME, 0.0).is_some() && r.volume("knock", HOME, 2900.0).is_none() && r.volume("knock", HOME, 3000.0).is_some());
        // Cran se tait sous un autre son, et ne se répète pas à moins de 60 ms.
        assert!(r.volume("notch", HOME, 3100.0).is_none() && r.volume("notch", HOME, 3500.0).is_some());
        assert!(r.volume("notch", HOME, 3550.0).is_none() && r.volume("notch", HOME, 3560.0).is_some());
        assert!(r.volume("back", HOME, 3570.0).is_some(), "un autre son coupe Cran");
    }

    #[test]
    fn un_son_coupe_l_autre_en_huit_millisecondes() {
        let mut m = Mixer::default();
        let mut out = vec![0.0; 200];
        m.play(Arc::new(vec![0.5; 4000]), 1.0);
        m.fill(&mut out);
        assert!(out.iter().all(|x| *x == 0.5));
        m.hush();
        let mut out = vec![9.0; 1000];
        m.fill(&mut out);
        assert!(out[0] == 0.5 && out[400] < 0.3 && out[766] < 0.01 && out[768..].iter().all(|x| *x == 0.0) && m.silent());
        // La fin du fichier : du silence, puis plus rien.
        m.play(Arc::new(vec![0.5; 10]), QUIET);
        m.fill(&mut out);
        assert!(out[9] == 0.125 && out[10] == 0.0 && m.silent());
    }

    #[test]
    fn la_sortie_s_ouvre_au_premier_son_et_se_rend() {
        let (told, hears) = channel();
        struct Held(Sender<&'static str>);
        impl Drop for Held { fn drop(&mut self) { self.0.send("fermée").ok(); } }
        let mut s = Sounds::new(move |m| {
            assert!(!m.lock().unwrap().silent(), "le son est prêt quand la sortie s'ouvre");
            told.send("ouverte").ok();
            Some(Box::new(Held(told.clone())))
        });
        s.around(HOME);
        s.say("lamp");
        assert_eq!(hears.recv_timeout(Duration::from_secs(5)), Ok("ouverte"));
        s.around(Around { taken: true, ..HOME });
        assert_eq!(hears.recv_timeout(Duration::from_secs(5)), Ok("fermée"));
        s.say("lamp");
        assert!(hears.recv_timeout(Duration::from_millis(200)).is_err(), "la session a la sortie");
        // La fin : Retour attend que la session ait rendu la sortie ; Accroc dit sur l'image se perd.
        s.around(Around { taken: true, session: true, ..HOME });
        s.say("snag");
        s.around(HOME);
        assert!(hears.recv_timeout(Duration::from_millis(200)).is_err());
        s.around(Around { taken: true, session: true, ..HOME });
        s.say("back");
        assert!(hears.recv_timeout(Duration::from_millis(200)).is_err());
        s.around(HOME);
        assert_eq!(hears.recv_timeout(Duration::from_secs(5)), Ok("ouverte"));
    }
}
