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
/// de 64 bits exécute à peu près les mêmes. Zéro là où le système ne les compte pas.
#[cfg(target_os = "macos")]
pub fn work() -> f64 {
    let mut i: libc::rusage_info_v4 = unsafe { std::mem::zeroed() };
    unsafe { libc::proc_pid_rusage(libc::getpid(), libc::RUSAGE_INFO_V4, &mut i as *mut _ as *mut libc::rusage_info_t) };
    i.ri_instructions as f64 / 1e6
}
#[cfg(not(target_os = "macos"))]
pub fn work() -> f64 {
    0.0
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
        let (w, h) = if place == Place::Desk { (1280.0, 800.0) } else { (1920.0, 1080.0) };
        let mut t = Try { ui: Ui::new(place, (w, h), world(titles)), win: Window::new(SHEET, Screen { w, h, k: 1.0, reduced: false }), now: 0.0, done: Vec::new(), seen: None };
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

/// Le tableau, à l'écran.
pub fn report(n: usize) {
    for (name, place, titles) in [("télé, 1920 × 1080, 10 titres", Place::Tv, 10), ("télé, 300 titres", Place::Tv, 300), ("ordinateur, 1280 × 800, 10 titres", Place::Desk, 10), ("ordinateur, 300 titres", Place::Desk, 300)] {
        println!("{name}\n  {:32}{:>16}{:>16}{:>9}  la pire, en Mi :{}{:>11}", "", "médiane ms · Mi", "pire ms · Mi", "geste Mi", STEPS.map(|s| format!("{s:>8}")).join(""), "kpx/image");
        for c in measured(place, titles, n) {
            let (m, w) = (c.median(), c.worst());
            let drawn = c.frames.iter().filter(|f| f.pixels > 0).count().max(1);
            println!("  {:32}{:7.2} ·{:7.1}{:7.2} ·{:7.1}{:9.0}  {:16}{}{:11}", c.what, m.time(), m.total(), w.time(), w.total(), c.total(), "", w.work.map(|v| format!("{v:8.1}")).join(""), c.frames.iter().map(|f| f.pixels).sum::<i64>() / 1000 / drawn as i64);
        }
        println!();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
