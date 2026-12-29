//! Ce que coûte l'interface, geste par geste et étape par étape : pour l'exemple `cout` et l'essai du budget. Jamais dans
//! une app livrée. Tout est inventé ici (ordinateurs, titres, jaquettes) : ni la vitrine ni ses images ne sont nécessaires.

use super::{Exact, Frame, NONE, Screen, Window};
use crate::appli::{Entry, Event, Key, Machine, Order, Titles, Ui, World};
use crate::vues::accueil::{Role, State, Title};
use crate::vues::{Place, SHEET, Tint};
use std::cell::RefCell;
use tiny_skia::Pixmap;

/// Une étape d'une image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Le gabarit, et tout ce que fait l'app autour.
    Html,
    Parse,
    Cascade,
    Layout,
    Scene,
    Draw,
}
pub const STEPS: [&str; 6] = ["gabarit", "analyse", "cascade", "places", "scène", "dessin"];

/// Une image : par étape, les millisecondes de processeur et les millions d'instructions ; les pixels redessinés.
#[derive(Clone, Copy, Debug, Default)]
pub struct Image {
    pub ms: [f64; 6],
    pub work: [f64; 6],
    pub pixels: i64,
}
impl Image {
    pub fn time(&self) -> f64 {
        self.ms.iter().sum()
    }
    pub fn total(&self) -> f64 {
        self.work.iter().sum()
    }
}

thread_local! {
    static NOW: RefCell<Option<(Step, f64, f64, Image)>> = const { RefCell::new(None) };
}

/// Le temps du processeur de ce fil, en millisecondes : pas celui de la montre, la machine est partagée.
pub fn clock() -> f64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
    t.tv_sec as f64 * 1e3 + t.tv_nsec as f64 / 1e6
}

/// Les millions d'instructions de ce processus, noyau compris : la charge de la machine n'y change rien, et une puce ARM
/// de 64 bits exécute à peu près les mêmes.
#[cfg(target_os = "macos")]
pub fn work() -> f64 {
    let mut i: libc::rusage_info_v4 = unsafe { std::mem::zeroed() };
    unsafe { libc::proc_pid_rusage(libc::getpid(), libc::RUSAGE_INFO_V4, &mut i as *mut _ as *mut libc::rusage_info_t) };
    i.ri_instructions as f64 / 1e6
}
#[cfg(not(target_os = "macos"))]
pub fn work() -> f64 {
    // Celles de ce fil, quand le système les compte ; sinon (une machine virtuelle, celles de la CI), son temps de
    // processeur, rapporté à un calcul dont on connaît les instructions.
    match counted() { Some(n) => n as f64 / 1e6, None => clock() * pace() }
}

/// Le compteur d'instructions du processeur, pour ce fil. `None` : le système ne le donne pas.
#[cfg(target_os = "linux")]
fn counted() -> Option<u64> {
    #[repr(C)]
    struct Ask { kind: u32, size: u32, config: u64, period: u64, sample: u64, format: u64, flags: u64, wake: u32, bp: u32, more: u64 }
    thread_local!(static FD: Option<std::fs::File> = {
        use std::os::fd::FromRawFd;
        // PERF_TYPE_HARDWARE, PERF_COUNT_HW_INSTRUCTIONS ; ni le noyau, ni l'hyperviseur.
        let a = Ask { kind: 0, size: 64, config: 1, period: 0, sample: 0, format: 0, flags: 1 << 5 | 1 << 6, wake: 0, bp: 0, more: 0 };
        // SAFETY: la structure de la première version de l'appel, à sa taille ; il ne garde pas l'adresse.
        let fd = unsafe { libc::syscall(libc::SYS_perf_event_open, &a, 0, -1, -1, 0) };
        (fd >= 0).then(|| unsafe { std::fs::File::from_raw_fd(fd as i32) })
    });
    FD.with(|f| {
        let mut b = [0u8; 8];
        std::io::Read::read_exact(&mut f.as_ref()?, &mut b).ok()?;
        Some(u64::from_ne_bytes(b)).filter(|n| *n > 0)
    })
}
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn counted() -> Option<u64> {
    None
}

/// Comment `work` compte ici.
pub fn exact() -> bool {
    #[cfg(target_os = "macos")]
    return true;
    #[cfg(not(target_os = "macos"))]
    counted().is_some()
}

/// Un calcul qui ressemble à ceux du dessin, toujours le même : son nombre d'instructions est connu ([`ETALON`]).
pub fn etalon() -> f64 {
    let begun = clock();
    for i in 0..4 {
        let mut p = cover(i, 480, 720);
        while p.width() > 40 { p = super::pixels::half(&p).unwrap() }
        std::hint::black_box(&p);
    }
    clock() - begun
}

/// Les millions d'instructions de [`etalon`], en version finie et en version d'essai : relevés sur Mac (`cout etalon`).
pub const ETALON: [f64; 2] = [22.6, 93.0];

/// Les millions d'instructions par milliseconde de cette machine, à cette compilation : le plus rapide de plusieurs
/// passages, ce que le reste de la machine ajoute n'y est pas.
#[allow(dead_code)]
fn pace() -> f64 {
    static PACE: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *PACE.get_or_init(|| ETALON[cfg!(debug_assertions) as usize] / (0..8).map(|_| etalon()).fold(f64::INFINITY, f64::min).max(1e-3))
}

/// Le moteur passe à cette étape.
pub fn step(s: Step) {
    NOW.with_borrow_mut(|n| if let Some((at, ms, w, sum)) = n {
        let (t, i) = (clock(), work());
        sum.ms[*at as usize] += t - *ms;
        sum.work[*at as usize] += i - *w;
        (*at, *ms, *w) = (s, t, i);
    });
}

fn timed(f: impl FnOnce() -> Vec<Frame>) -> Image {
    NOW.set(Some((Step::Html, clock(), work(), Image::default())));
    let cuts = f();
    step(Step::Html);
    Image { pixels: cuts.iter().map(Frame::area).sum(), ..NOW.take().unwrap().3 }
}

/// Une jaquette inventée : un dégradé et des bandes, jamais deux fois la même.
pub fn cover(seed: u32, w: u32, h: u32) -> Pixmap {
    let mut p = Pixmap::new(w, h).unwrap();
    for (i, q) in p.data_mut().chunks_exact_mut(4).enumerate() {
        let (x, y) = (i as u32 % w, i as u32 / w);
        let v = (x * 255 / w, y * 255 / h, (x / 7 + y / 11 + seed * 31) * 37 % 256);
        q.copy_from_slice(&[((v.0 + seed * 53) % 256) as u8, ((v.1 + v.2) / 2) as u8, v.2 as u8, 255]);
    }
    p
}

/// Les images de l'app, données d'avance comme elle le fait : `img/j-<n>` une jaquette, `img/g-<n>` la grande, le reste
/// des photos d'écran.
fn pictures(titles: usize) {
    crate::images::install(|_| None);
    let some: Vec<Pixmap> = (0..6).map(|i| cover(i, 480, 720)).collect();
    let photo = cover(9, 1600, 900);
    (0..titles.max(8)).for_each(|i| super::set_picture(&format!("img/j-{i}"), Some(some[i % 6].clone())));
    for i in 0..10 { for k in ["g", "v", "e"] { super::set_picture(&format!("img/{k}-{i}"), Some(photo.clone())) } }
}

pub fn world(titles: usize) -> World {
    let games = ["Val rouge", "La Veilleuse", "Citadelle", "Le Potager", "Rue des Lilas", "Cap au nord", "Colline", "Quinconce", "Montage", "Messagerie"];
    let from = [("steam", "Steam"), ("epic", "Epic Games"), ("gog", "GOG"), ("app", "Application")];
    let entry = |i: usize| {
        let (k, n) = from[i % 4];
        Entry {
            title: Title { id: format!("t{i}"), initials: "VR".into(), name: if i < 10 { games[i].into() } else { format!("{} {}", games[i % 10], i / 10 + 1) }, source: n.into(), app: k == "app", favourite: i % 5 == 1, cover: Some(format!("img/j-{i}")), tone: 0, when: "Hier, 21 h 40".into() },
            source: k.into(),
            big: Some(format!("img/g-{i}")),
            opened: i < 6,
            rank: i,
        }
    };
    let m = |i: usize, name: &str, on: bool| Machine {
        id: format!("pc-{i}"),
        name: name.into(),
        os: "Windows 11".into(),
        display: "2560 × 1440, 120 Hz".into(),
        tint: if i % 2 == 1 { Tint::Glacier } else { Tint::Spectre },
        state: if on { State::Online } else { State::Offline },
        role: Role::Host,
        profile: Some(0),
        thumb: Some(format!("img/v-{i}")),
        picture: Some(format!("img/e-{i}")),
        titles: Titles::Ready((0..if i == 0 { titles } else { 8 }).map(entry).collect()),
        ..Machine::default()
    };
    World {
        machines: vec![m(0, "PC du salon", true), m(1, "Studio", true), m(2, "PC du grenier", false), m(3, "Portable", true)],
        lists: vec!["Chez vous".into(), "Studio".into()],
        console: Some(("PS5 du salon".into(), "En veille".into(), Some("img/v-9".into()))),
        account: Some(("Camille".into(), "camille@exemple.org".into())),
        recent: vec!["ti:pc-0:t1".into()],
        settings: vec![("computer", "image", "codec"), ("computer", "son", "micro")],
        ..World::default()
    }
}

/// Un geste mesuré.
pub struct Cost {
    pub what: String,
    pub frames: Vec<Image>,
}

impl Cost {
    /// L'image du milieu parmi celles où quelque chose est dessiné, et la pire de toutes ; par le nombre d'instructions,
    /// sinon par le temps.
    pub fn median(&self) -> Image {
        let mut l: Vec<Image> = self.frames.iter().copied().filter(|f| f.pixels > 0).collect();
        l.sort_by(|a, b| (a.total(), a.time()).partial_cmp(&(b.total(), b.time())).unwrap());
        l.get(l.len() / 2).copied().unwrap_or_default()
    }
    pub fn worst(&self) -> Image {
        self.frames.iter().copied().max_by(|a, b| (a.total(), a.time()).partial_cmp(&(b.total(), b.time())).unwrap()).unwrap_or_default()
    }
    /// Tout le geste, en millisecondes.
    pub fn time(&self) -> f64 {
        self.frames.iter().map(Image::time).sum()
    }
    pub fn total(&self) -> f64 {
        self.frames.iter().map(Image::total).sum()
    }
}

/// Un écran et ses gestes, à une horloge simulée de 60 images par seconde.
pub struct Try {
    pub ui: Ui,
    pub win: Window,
    pub now: f64,
    pub done: Vec<Cost>,
    /// Appelé à la fin de chaque geste, l'écran arrêté.
    pub seen: Option<Box<dyn FnMut(&str, &Window)>>,
}

impl Try {
    pub fn new(place: Place, titles: usize) -> Try {
        crate::i18n::force_english(false);
        pictures(titles);
        // La taille des maquettes, et l'écran de l'appareil : 1280 × 800 pour une console portable.
        let (w, h, k) = match place { Place::Desk => (1280.0, 800.0, 1.0), Place::Deck => (1728.0, 1080.0, 1280.0 / 1728.0), _ => (1920.0, 1080.0, 1.0) };
        let mut t = Try { ui: Ui::new(place, (w, h), world(titles)), win: Window::new(SHEET, Screen { w: w * k, h: h * k, k, reduced: false }), now: 0.0, done: Vec::new(), seen: None };
        // La montre d'une machine chargée ne doit pas couper le mouvement que l'on mesure.
        t.win.keep_moving = true;
        t.run("premier écran", 80);
        t
    }
    /// Joue `n` images ; la première porte le geste.
    fn play(&mut self, what: &str, n: usize, e: impl FnOnce(&mut Try)) {
        let mut e = Some(e);
        let mut frames = Vec::with_capacity(n);
        for _ in 0..n {
            frames.push(timed(|| {
                if let Some(e) = e.take() { e(self) }
                let cuts = self.ui.frame(&mut self.win, self.now);
                self.ui.block.tick(self.now);
                cuts
            }));
            for o in std::mem::take(&mut self.ui.orders) {
                if let Order::Connect { .. } = o { self.ui.stage(kybernow_rules::steps::Stage::Connecting) }
            }
            self.now += 1000.0 / 60.0;
        }
        if std::env::var("IMAGES").is_ok_and(|q| what.contains(&q)) {
            println!("{what} : {}", frames.iter().map(|f| format!("{:.1}/{}", f.total(), f.pixels / 1000)).collect::<Vec<_>>().join(" "));
        }
        if self.seen.is_some() {
            // Jusqu'à l'arrêt complet ; la lumière d'une connexion, elle, ne s'arrête pas.
            for _ in 0..90 { if !self.win.moving() { break } self.ui.frame(&mut self.win, self.now); self.ui.block.tick(self.now); self.now += 1000.0 / 60.0 }
        }
        self.done.push(Cost { what: what.into(), frames });
        if let Some(f) = self.seen.as_mut().filter(|_| !self.win.moving()) { f(what, &self.win) }
    }
    pub fn run(&mut self, what: &str, n: usize) {
        self.play(what, n, |_| {});
    }
    pub fn key(&mut self, what: &str, k: Key, n: usize) {
        self.play(what, n, |t| {
            t.ui.event(Event::Key { key: k, ctrl: false, shift: false, repeat: false }, &mut t.win, t.now);
            t.ui.event(Event::KeyUp(k), &mut t.win, t.now);
        });
    }
    pub fn choose(&mut self, what: &str, q: &str, n: usize) {
        assert_ne!(self.win.find(q), NONE, "absent : {q}");
        self.play(what, n, |t| t.ui.event(Event::Choose(q.into()), &mut t.win, t.now));
    }
}

/// Les gestes d'une télé, ou d'un ordinateur. `titles` : ses titres.
pub fn gestures(place: Place, titles: usize) -> Vec<Cost> {
    play(Try::new(place, titles)).done
}

pub fn play(mut t: Try) -> Try {
    let place = t.ui.place;
    t.run("rien ne change", 6);
    if place == Place::Desk {
        let r = t.win.rect(t.win.find("[data-a=reglages]")).unwrap();
        t.play("un bouton survolé", 14, |t| t.ui.event(Event::Move(r[0] + 20.0, r[1] + 20.0), &mut t.win, t.now));
        t.play("le pointeur part", 14, |t| t.ui.event(Event::Leave, &mut t.win, t.now));
        t.choose("un menu s'ouvre", "[data-a=menu]", 24);
        t.key("il se ferme", Key::Escape, 14);
        t.choose("« Tout voir » s'ouvre", "[data-a=tout]", 40);
        t.play("la grille défile", 20, |t| t.ui.event(Event::Wheel { x: 640.0, y: 600.0, dx: 0.0, dy: 160.0 }, &mut t.win, t.now));
        t.play("une lettre cherchée", 14, |t| t.ui.event(Event::Text("v".into()), &mut t.win, t.now));
        t.key("elle s'efface", Key::Back, 14);
        t.key("« Tout voir » se ferme", Key::Escape, 20);
        t.choose("la recherche s'ouvre", "[data-a=palette]", 34);
        t.play("une lettre dans la recherche", 14, |t| t.ui.event(Event::Text("c".into()), &mut t.win, t.now));
        t.key("la recherche se ferme", Key::Escape, 20);
        t.choose("un autre ordinateur", "[data-a=pc]", 50);
        t.choose("la connexion", "[data-a=connecter]", 60);
        t.key("elle s'annule", Key::Escape, 50);
    } else {
        t.key("foyer : vers les profils", Key::Down, 24);
        t.key("foyer : profil suivant", Key::Right, 24);
        t.key("foyer : entre dans les titres", Key::Down, 24);
        for i in 1..=6 { t.key(&format!("foyer : titre suivant, {i}"), Key::Right, 24) }
        t.key("la page descend", Key::Down, 36);
        t.key("la page remonte", Key::Up, 36);
        t.choose("« Tout voir » s'ouvre", "[data-id=tout]", 40);
        t.key("grille : à droite", Key::Right, 24);
        t.key("grille : vers le bas", Key::Down, 24);
        t.key("grille : encore plus bas", Key::Down, 24);
        t.key("« Tout voir » se ferme", Key::Escape, 24);
        t.choose("un autre ordinateur", "[data-id=pc1]", 50);
        t.choose("la connexion", "[data-id=connect]", 60);
        t.key("elle s'annule", Key::Escape, 50);
    }
    t
}

/// L'écran arrêté après chaque geste : son empreinte, et combien de pixels le séparent du même écran dessiné d'un coup.
pub fn prints(place: Place, titles: usize, exact: Exact) -> Vec<(String, u64, usize)> {
    use std::hash::{Hash, Hasher};
    let out = std::rc::Rc::new(RefCell::new(Vec::new()));
    let mut t = Try::new(place, titles);
    t.win.exact = exact;
    let o = out.clone();
    t.seen = Some(Box::new(move |what, w| {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        w.surface.pix.data().hash(&mut h);
        o.borrow_mut().push((what.to_string(), h.finish(), w.apart()));
    }));
    play(t);
    out.take()
}

/// Les mêmes gestes `n` fois, chacun sur un fil neuf (aucun cache d'avant) ; de chaque étape de chaque image, le plus
/// petit temps : ce que le reste de la machine ajoute n'y est pas.
pub fn measured(place: Place, titles: usize, n: usize) -> Vec<Cost> {
    let mut best: Option<Vec<Cost>> = None;
    for _ in 0..n {
        let new = std::thread::spawn(move || gestures(place, titles)).join().unwrap();
        match &mut best {
            None => best = Some(new),
            Some(b) => for (x, y) in b.iter_mut().flat_map(|c| c.frames.iter_mut()).zip(new.iter().flat_map(|c| &c.frames)) {
                {
                x.ms.iter_mut().zip(y.ms).for_each(|(a, b)| *a = a.min(b));
                x.work.iter_mut().zip(y.work).for_each(|(a, b)| *a = a.min(b));
            }
            },
        }
    }
    best.unwrap()
}

/// Le budget d'un geste, en millions d'instructions : l'image du milieu, la pire ; et en milliers de pixels redessinés par
/// image. Le README dit ce que cela donne sur chaque appareil.
pub struct Budget {
    pub place: Place,
    pub titles: usize,
    /// Le début du nom des gestes concernés.
    pub what: &'static str,
    pub median: f64,
    pub worst: f64,
    pub pixels: i64,
}

pub const BUDGETS: &[Budget] = &[
    Budget { place: Place::Tv, titles: 10, what: "foyer", median: 35.0, worst: 100.0, pixels: 750 },
    Budget { place: Place::Tv, titles: 10, what: "la page", median: 27.0, worst: 90.0, pixels: 1600 },
    Budget { place: Place::Tv, titles: 10, what: "grille", median: 35.0, worst: 75.0, pixels: 850 },
    Budget { place: Place::Tv, titles: 10, what: "« Tout voir »", median: 75.0, worst: 130.0, pixels: 1500 },
    Budget { place: Place::Tv, titles: 10, what: "un autre ordinateur", median: 110.0, worst: 185.0, pixels: 1550 },
    Budget { place: Place::Tv, titles: 10, what: "la connexion", median: 10.0, worst: 120.0, pixels: 300 },
    Budget { place: Place::Tv, titles: 10, what: "premier écran", median: 235.0, worst: 235.0, pixels: 2100 },
    Budget { place: Place::Tv, titles: 300, what: "grille", median: 50.0, worst: 180.0, pixels: 900 },
    Budget { place: Place::Tv, titles: 300, what: "« Tout voir »", median: 100.0, worst: 215.0, pixels: 1500 },
    Budget { place: Place::Desk, titles: 10, what: "un bouton", median: 3.0, worst: 8.0, pixels: 40 },
    Budget { place: Place::Desk, titles: 10, what: "un menu", median: 30.0, worst: 52.0, pixels: 200 },
    Budget { place: Place::Desk, titles: 10, what: "« Tout voir »", median: 45.0, worst: 85.0, pixels: 950 },
    Budget { place: Place::Desk, titles: 10, what: "la recherche", median: 55.0, worst: 85.0, pixels: 950 },
    Budget { place: Place::Desk, titles: 10, what: "une lettre", median: 38.0, worst: 38.0, pixels: 400 },
    Budget { place: Place::Desk, titles: 10, what: "un autre ordinateur", median: 80.0, worst: 110.0, pixels: 800 },
    Budget { place: Place::Desk, titles: 10, what: "la connexion", median: 8.0, worst: 100.0, pixels: 200 },
    Budget { place: Place::Desk, titles: 10, what: "premier écran", median: 195.0, worst: 195.0, pixels: 1030 },
    Budget { place: Place::Desk, titles: 300, what: "la grille", median: 33.0, worst: 105.0, pixels: 700 },
    Budget { place: Place::Desk, titles: 300, what: "« Tout voir »", median: 80.0, worst: 235.0, pixels: 950 },
    Budget { place: Place::Desk, titles: 300, what: "une lettre", median: 155.0, worst: 155.0, pixels: 900 },
    Budget { place: Place::Desk, titles: 300, what: "elle s'efface", median: 95.0, worst: 145.0, pixels: 300 },
    Budget { place: Place::Deck, titles: 10, what: "foyer", median: 26.0, worst: 75.0, pixels: 400 },
    Budget { place: Place::Deck, titles: 10, what: "la page", median: 22.0, worst: 100.0, pixels: 1000 },
    Budget { place: Place::Deck, titles: 10, what: "grille", median: 23.0, worst: 58.0, pixels: 450 },
    Budget { place: Place::Deck, titles: 10, what: "« Tout voir »", median: 55.0, worst: 115.0, pixels: 950 },
    Budget { place: Place::Deck, titles: 10, what: "un autre ordinateur", median: 70.0, worst: 135.0, pixels: 900 },
    Budget { place: Place::Deck, titles: 10, what: "la connexion", median: 8.0, worst: 98.0, pixels: 200 },
    Budget { place: Place::Deck, titles: 10, what: "premier écran", median: 185.0, worst: 185.0, pixels: 1030 },
    Budget { place: Place::Deck, titles: 300, what: "grille", median: 36.0, worst: 150.0, pixels: 450 },
    Budget { place: Place::Deck, titles: 300, what: "« Tout voir »", median: 75.0, worst: 220.0, pixels: 950 },
];

/// Chaque geste qui a un budget, et la part qu'il en prend : de 1, il en sort. `slack` : une version d'essai (vérifications,
/// moins d'optimisation) en fait plus.
pub fn shares(slack: f64, n: usize) -> Vec<(f64, String)> {
    let mut out = Vec::new();
    for (place, titles) in [Place::Tv, Place::Desk, Place::Deck].into_iter().flat_map(|p| [(p, 10), (p, 300)]) {
        for c in measured(place, titles, n) {
            let Some(b) = BUDGETS.iter().find(|b| b.place == place && b.titles == titles && c.what.starts_with(b.what)) else { continue };
            let drawn = c.frames.iter().filter(|f| f.pixels > 0).count().max(1) as i64;
            let pixels = c.frames.iter().map(|f| f.pixels).sum::<i64>() / 1000 / drawn;
            let (m, w) = (c.median().total() / slack, c.worst().total() / slack);
            let share = (m / b.median).max(w / b.worst).max(pixels as f64 / b.pixels as f64);
            out.push((share, format!("{place:?}, {titles} titres, {} : {m:.0} Mi (budget {}), au pire {w:.0} ({}), {pixels} milliers de pixels par image ({})", c.what, b.median, b.worst, b.pixels)));
        }
    }
    out
}

/// Les gestes qui sortent de leur budget.
pub fn over_budget(slack: f64, n: usize) -> Vec<String> {
    shares(slack, n).into_iter().filter(|s| s.0 > 1.0).map(|s| s.1).collect()
}

/// Le tableau, à l'écran.
pub fn report(n: usize) {
    for (name, place, titles) in [("télé, 1920 × 1080, 10 titres", Place::Tv, 10), ("télé, 300 titres", Place::Tv, 300), ("ordinateur, 1280 × 800, 10 titres", Place::Desk, 10), ("ordinateur, 300 titres", Place::Desk, 300), ("console portable, 1280 × 800, 10 titres", Place::Deck, 10), ("console portable, 300 titres", Place::Deck, 300)] {
        println!("{name}\n  {:32}{:>16}{:>16}{:>9}  la pire, en Mi :{}{:>11}", "", "médiane ms · Mi", "pire ms · Mi", "geste Mi", STEPS.map(|s| format!("{s:>8}")).join(""), "kpx/image");
        for c in measured(place, titles, n) {
            let (m, w) = (c.median(), c.worst());
            let drawn = c.frames.iter().filter(|f| f.pixels > 0).count().max(1);
            println!("  {:32}{:7.2} ·{:7.1}{:7.2} ·{:7.1}{:9.0}  {:16}{}{:11}", c.what, m.time(), m.total(), w.time(), w.total(), c.total(), "", w.work.map(|v| format!("{v:8.1}")).join(""), c.frames.iter().map(|f| f.pixels).sum::<i64>() / 1000 / drawn as i64);
        }
        println!();
    }
    for most in [38usize, 64, 128] {
        let (a, b, c) = std::thread::spawn(move || {
            super::set_memory(most << 20);
            let mut t = Try::new(Place::Tv, 300);
            t.choose("tout", "[data-id=tout]", 40);
            let mut sheets = 0;
            for _ in 0..12 {
                t.key("bas", Key::Down, 14);
                sheets = sheets.max(super::couches::bytes());
            }
            let (a, b) = super::memory();
            (a, b, sheets)
        }).join().unwrap();
        println!("mémoire voulue {most} Mo, 300 titres parcourus : images {} Mo, ce qui en est tiré {} Mo, couches d'un mouvement {} Mo", a >> 20, b >> 20, c >> 20);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cristal::{Html, Styler, couches, galerie, mise, peint};

    /// Un écran de 240 × 160 mené d'un gabarit à l'autre par petits pas, au moins une fois en mouvement, puis comparé au
    /// dernier dessiné d'un coup, sans rien d'avant : ni styles, ni places, ni couches, ni calculs gardés.
    fn stepped(what: &str, css: &str, bodies: &[&str], turn: impl Fn(&mut Window, usize, f64)) {
        let css = format!("html,body{{margin:0;padding:0;display:block}}body{{background:#123;color:#fff;font:16px sans-serif}}{css}");
        let screen = Screen { w: 240.0, h: 160.0, k: 1.0, reduced: false };
        let html = |b: &str| Html(format!("<html><body>{b}</body></html>"));
        galerie::set_loader(|n| n.starts_with('i').then(|| cover(5, 200, 300)));
        let mut w = Window::new(&css, screen);
        w.keep_moving = true;
        let mut now = 0.0;
        let mut moved = 0;
        for (i, b) in bodies.iter().enumerate() {
            let h = html(&b.replace("MAINTENANT", &now.to_string()));
            for n in 0.. {
                w.lay(&h, now);
                if n == 0 { turn(&mut w, i, now); w.lay(&h, now) }
                w.paint(now);
                moved += w.moving() as usize;
                now += 1000.0 / 60.0;
                assert!(n < 200, "{what} : ne s'arrête pas");
                if !w.moving() { break }
            }
            assert_eq!(w.apart(), 0, "{what} : après l'étape {i}, l'écran n'est plus celui de sa scène");
        }
        assert!(moved > 4, "{what} : rien n'a bougé");
        let (last, from) = (bodies.last().unwrap().replace("MAINTENANT", "0"), w.scrolled(w.find(".z").min(w.dom.nodes.len() - 1)));
        let (css, name, seen) = (css.clone(), what.to_string(), w.surface.pix.data().to_vec());
        std::thread::spawn(move || {
            galerie::set_loader(|n| n.starts_with('i').then(|| cover(5, 200, 300)));
            let mut w = Window::new(&css, screen);
            w.exact = Exact::Always;
            let h = Html(format!("<html><body>{last}</body></html>"));
            w.lay(&h, 1e6);
            let z = w.find(".z");
            if z != NONE { w.scroll_to(z, from, None); w.lay(&h, 1e6) }
            w.paint(1e6);
            let n = w.surface.pix.data().chunks_exact(4).zip(seen.chunks_exact(4)).filter(|(a, b)| a != b).count();
            assert_eq!(n, 0, "{name} : {n} pixels séparent les petits pas du même écran dessiné d'un coup");
        }).join().unwrap();
    }

    /// Un anneau s'en va d'un côté, une surface vient de l'autre, dans la même image : ce qui est entre les deux reste.
    #[test]
    fn ce_qui_est_entre_deux_changements_reste() {
        let css = "html,body{margin:0;padding:0;display:block}i{position:absolute;width:20px;height:20px;border-radius:6px;background:#8af}.o{box-shadow:0 0 0 2px #fff}";
        let row: String = (1..8).map(|n| format!("<i style=\"left:{}px;top:{}px\"></i>", n * 28, 20 + n * 9)).collect();
        let html = |ring: &str, end: &str| Html(format!("<html><body><i class=\"{ring}\" style=\"left:4px;top:4px\"></i>{row}{end}</body></html>"));
        let mut w = Window::new(css, Screen { w: 240.0, h: 160.0, k: 1.0, reduced: false });
        w.lay(&html("o", ""), 0.0);
        w.paint(0.0);
        w.lay(&html("", "<i style=\"left:210px;top:130px\"></i>"), 16.0);
        let cuts = w.paint(16.0);
        assert!(!cuts.is_empty() && cuts.iter().map(Frame::area).sum::<i64>() < 2000, "{cuts:?}");
        assert_eq!(w.apart(), 0);
    }

    /// Des formes translucides qui arrivent, partent, se doublent et changent d'ordre au hasard : rien ne reste périmé.
    #[test]
    fn au_hasard_rien_ne_reste_perime() {
        let css = "html,body{margin:0;padding:0;display:block}i{position:absolute;width:34px;height:26px;border-radius:5px}";
        let mut w = Window::new(css, Screen { w: 120.0, h: 90.0, k: 1.0, reduced: false });
        let mut seed = 7u64;
        let mut dice = |n: usize| { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) as usize % n };
        let mut l: Vec<(usize, usize, usize)> = (0..6).map(|i| (i * 13, i * 9, i)).collect();
        for step in 0..4000 {
            for _ in 0..1 + dice(3) {
                match dice(5) {
                    0 if l.len() < 12 => { let n = dice(l.len() + 1); l.insert(n, (dice(80), dice(60), dice(6))) }
                    1 if l.len() < 12 => { let n = dice(l.len()); l.push(l[n]) }
                    2 if l.len() > 3 => { l.remove(dice(l.len())); }
                    3 => { let (a, b) = (dice(l.len()), dice(l.len())); l.swap(a, b) }
                    _ => { let n = dice(l.len()); l[n].0 = dice(80) }
                }
            }
            let body: String = l.iter().map(|(x, y, c)| format!("<i style=\"left:{x}px;top:{y}px;background:{}\"></i>", ["#f008", "#0f08", "#00f8", "#ff06", "#0ff", "#fff4"][*c])).collect();
            w.lay(&Html(format!("<html><body>{body}</body></html>")), step as f64 * 16.0);
            w.paint(step as f64 * 16.0);
            assert_eq!(w.apart(), 0, "étape {step} : {l:?}");
        }
    }

    #[test]
    fn petits_pas_et_un_coup() {
        let still = |_: &mut Window, _: usize, _: f64| {};
        let slide = |css: &str| format!(".a{{position:absolute;left:20px;top:30px;transition:transform .2s linear,translate .2s linear,opacity .2s,clip-path .2s linear}}{css}");
        let two = |a: &str, b: &str, body: &str| [format!("<div class=\"a\" style=\"{a}\">{body}</div>"), format!("<div class=\"a\" style=\"{b}\">{body}</div>")];
        let go = |what: &str, css: &str, a: &str, b: &str, body: &str| { let t = two(a, b, body); stepped(what, &slide(css), &[&t[0], &t[1]], still) };
        go("un halo", ".a{text-shadow:0 2px 9px #000}", "", "transform:translate(31.5px,12.25px)", "Un texte et son halo");
        go("une ombre", ".a{width:60px;height:40px;border-radius:9px;background:#345;box-shadow:0 8px 22px #000,inset 0 0 6px #fff}", "", "transform:scale(1.2)", "");
        go("un dégradé", ".a{width:90px;height:50px;border-radius:9px;background:linear-gradient(135deg,#f00,#00f8)}", "", "transform:translate(40.4px,7.7px)", "");
        go("une image", "img{width:70px;height:90px;border-radius:7px;object-fit:cover}", "", "transform:translate(13.3px,-9.6px) scale(1.1)", "<img src=\"i\"></img>");
        go("un groupe estompé", ".b{width:50px;height:50px;background:#0f0}.c{margin-top:-30px;width:90px;height:50px;background:#f00}", "opacity:.3", "opacity:.8", "<div class=\"b\"></div><div class=\"c\"></div>");
        go("une découpe", ".a{width:180px;height:100px;background:#fff}", "clip-path:polygon(0 0,40px 0,0 40px)", "clip-path:polygon(0 0,170px 0,0 170px)", "<p>dedans</p>");
        go("un flou", ".b{width:80px;height:60px;background:#f80;filter:blur(8px)}", "", "transform:translate(50px,20px)", "<div class=\"b\"></div>");
        go("ce qui revient à sa place", ".b{width:60px;height:30px;background:#5af}", "transform:translate(80px,40px)", "", "<div class=\"b\">ici</div>");
        // Une surface qui s'ouvre et se ferme, avec son voile : le front, sa lumière, ce qui entre au passage.
        let css = ".v{position:absolute;inset:0;background:#0009}.s{position:absolute;left:20px;top:15px;width:200px;height:130px;background:#eef;color:#123;border-radius:14px}.m-front::before{content:'';position:absolute;left:0;top:0;width:900px;height:2px;margin:-1px 0 0 -450px;background:#fff;box-shadow:0 0 10px 1px #65f}";
        let sheet = |v: &str, o: &str| format!("<p>dessous</p><div class=\"v\" data-mouv=\"{v}\" data-t=\"MAINTENANT\"></div><div class=\"s\" data-mouv=\"{o}\" data-t=\"MAINTENANT\"><p>un</p><p>deux</p><i class=\"m-front h\"></i></div>");
        stepped("une surface", css, &["<p>dessous</p>", &sheet("voile", "ouvre")], still);
        stepped("une surface refermée", css, &["<p>dessous</p>", &sheet("voile", "ouvre"), &sheet("devoile", "ferme"), "<p>dessous</p>"], still);
        // Une zone qui défile, plus haute que la vue ; un titre collé, un élément choisi qui grandit dedans.
        let rows: String = (0..40).map(|i| format!("<div class=\"l\" data-k=\"{i}\">ligne {i}</div>")).collect();
        let zone = format!("<div class=\"z\"><div class=\"t\">titre</div>{rows}</div>");
        let grown = zone.replace("class=\"l\" data-k=\"22\"", "class=\"l g\" data-k=\"22\"");
        stepped("un défilement", ".z{margin:10px;height:120px;overflow-y:auto;display:block;background:#0f1a}.t{position:sticky;top:0;background:#a33;height:22px;display:block}.l{height:26px;display:block;text-shadow:0 1px 5px #000;transition:transform .2s}.g{transform:scale(1.1);background:#fff4}", &[&zone, &zone, &grown, &grown], |w, i, now| {
            if i == 1 { w.scroll_to(w.find(".z"), (0.0, 480.0), Some(now)); }
            if i == 3 { w.scroll_to(w.find(".z"), (0.0, 505.0), Some(now)); }
        });
        // Des règles qui regardent les voisins et le contenu : ce qui est gardé d'un élément n'y suffit pas.
        let near = |on: &str| format!("<div class=\"r\"><b class=\"{on}\">a</b><b>b</b><b>c</b></div><div class=\"r\"><b>d</b></div>");
        stepped("des voisins", ".r{height:40px;display:block}.r b{display:block;width:30px;transition:translate .2s}.on+b{translate:60px 0px}.r:has(.on) b:last-child{background:#f0f}.r b:only-child{color:#ff0}", &[&near(""), &near("on"), &near("")], still);
        // Un texte à la mesure de sa boîte : la largeur connue d'un geste à l'autre.
        let sized = |w: u32| format!("<div class=\"k\" style=\"width:{w}px\"><b>grand</b></div><div class=\"o\"><div class=\"k\" style=\"width:90px\"><b>autre</b></div></div><div class=\"a\" style=\"translate:{w}px 60px\">x</div>");
        stepped("une boîte mesurée", &slide(".k{container-type:inline-size;display:block}.k b{font-size:20cqw}"), &[&sized(60), &sized(150)], still);
    }

    /// Les vrais écrans, geste après geste.
    #[test]
    fn les_gestes_arrivent_au_meme_ecran() {
        let run = |place, exact| std::thread::spawn(move || prints(place, 10, exact));
        for place in [Place::Tv, Place::Desk] {
            let (a, b) = (run(place, Exact::Settled), run(place, Exact::Always));
            let (a, b) = (a.join().unwrap(), b.join().unwrap());
            assert!(a.len() > 14 && a.len() == b.len());
            for (x, y) in a.iter().zip(&b) {
                assert_eq!((x.2, y.2), (0, 0), "{place:?}, {} : petits pas et un coup", x.0);
                assert_eq!(x.1, y.1, "{place:?}, {} : en couches et sans", x.0);
            }
        }
    }

    /// Styles, places et scène d'un écran souvent repris, contre les mêmes calculés de rien.
    #[test]
    fn ce_qui_est_garde_ne_change_pas_l_ecran() {
        for place in [Place::Tv, Place::Desk] {
            let mut t = play(Try::new(place, 30));
            for _ in 0..90 { t.run("", 1) }
            let w = &mut t.win;
            let size = |n: &str| peint::size_of(n).map(|(w, h)| (w as f32, h as f32));
            let page = mise::lay(&Styler::new(SHEET), &w.dom, w.live(), w.screen(), &size, None);
            let old = w.page.as_ref().unwrap();
            assert_eq!(page.tree.boxes.len(), old.tree.boxes.len());
            for (a, b) in page.tree.boxes.iter().zip(&old.tree.boxes) { assert_eq!((a.node, a.x, a.y, a.w(), a.h()), (b.node, b.x, b.y, b.w(), b.h())) }
            let (a, b) = (peint::scene(&w.dom, &page, w.screen(), &peint::Still), peint::scene(&w.dom, old, w.screen(), &peint::Still));
            let list = |s: &peint::Scene| { let mut l = Vec::new(); couches::plain(&s.ops, &mut l); l.iter().map(|o| (o.sig, o.frame)).collect::<Vec<_>>() };
            assert_eq!(list(&a), list(&b));
        }
    }

    /// Les instructions se comptent pour le processus entier : il n'y a ici que cet essai.
    #[test]
    #[ignore = "lancé par `budget`, seul dans son processus"]
    fn budget_seul() {
        // Les vérifications d'une version d'essai empêchent de traiter plusieurs pixels à la fois : quatre fois plus.
        assert!({ let a = work(); etalon(); work() > a }, "rien ne se compte ici : le budget ne serait pas vérifié");
        // Au temps, un processeur va plus ou moins vite d'un calcul à l'autre : une marge de plus.
        let slack = if cfg!(debug_assertions) { 4.0 } else { 1.0 } * if exact() { 1.0 } else { 1.5 };
        let over = over_budget(slack, 2);
        assert!(over.is_empty(), "hors budget :\n{}", over.join("\n"));
    }

    #[test]
    fn budget() {
        let o = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "cristal::cout::tests::budget_seul", "--ignored", "--nocapture"]).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&[o.stdout, o.stderr].concat()));
    }

    #[test]
    fn les_couches_se_rendent() {
        let mut t = Try::new(Place::Tv, 60);
        t.choose("tout", "[data-id=tout]", 12);
        assert!(couches::bytes() > 0);
        // En mouvement : trois écrans au plus.
        assert!(couches::bytes() <= 3 * 1920 * 1080 * 4, "{} Mo", couches::bytes() >> 20);
        t.run("", 60);
        assert!(!t.win.moving() && couches::bytes() <= 16 << 20);
        drop(t);
        assert_eq!(couches::bytes(), 0);
    }

    /// La mise en page seule, en boucle, pour un profil : `… -- --ignored boucle`.
    #[test]
    #[ignore = "mesure"]
    fn boucle() {
        let mut t = Try::new(Place::Tv, 300);
        t.choose("tout", "[data-id=tout]", 40);
        let html = t.ui.html();
        let dom = super::super::Dom::parse(&html.0);
        let screen = t.win.screen();
        for (what, warm) in [("à froid", false), ("à chaud", true)] {
            let a = work();
            for _ in 0..20 {
                let page = t.win.page.take();
                super::super::mise::lay(&t.win.styler, &dom, &Default::default(), screen, &|n| super::super::peint::size_of(n).map(|(w, h)| (w as f32, h as f32)), if warm { page.as_ref() } else { None });
                t.win.page = page;
            }
            println!("{what} : {:.1} Mi, {} éléments", (work() - a) / 20.0, dom.nodes.len());
        }
        {
            use super::super::css::*;
            let sheet = &t.win.styler.sheet;
            let mut above: Vec<Above> = Vec::new();
            for x in &dom.nodes { above.push(if x.parent == NONE { sheet.top() } else { sheet.under(&above[x.parent], &dom.nodes[x.parent]) }); }
            let live = Live::default();
            let mut out = Vec::new();
            for loose in [false, true] {
                forget_answers();
                let a = work();
                for p in [Pseudo::None, Pseudo::Before, Pseudo::After] { for i in 1..dom.nodes.len() { if !dom.nodes[i].is_text() { out.clear(); sheet.find(&dom, i, p, &live, &above[i], loose, &mut out); } } }
                println!("règles, mobiles {loose} : {:.1} Mi ; {} règles", work() - a, sheet.rules.len());
            }
            let page = t.win.page.as_ref().unwrap();
            println!("Mi : boîte {} octets, style {}, {} boîtes", std::mem::size_of::<super::super::mise::Bx>(), std::mem::size_of::<super::super::style::Computed>(), page.tree.boxes.len());
        }
        if std::env::var_os("LONG").is_some() {
            let end = std::time::Instant::now();
            while end.elapsed().as_secs() < 12 { std::hint::black_box(super::super::mise::lay(&t.win.styler, &dom, &Default::default(), screen, &|_| Some((480.0, 720.0)), None)); }
        }
    }
}
