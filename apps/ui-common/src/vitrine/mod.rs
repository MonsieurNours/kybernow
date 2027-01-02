//! La vitrine : les écrans des maquettes, joués par l'app elle-même pour le banc (`tests/maquettes/vitrine/CONTRAT.md`).
//!
//! `KYBERNOW_VITRINE_LISTE` dit quoi photographier. Pour chaque ligne, le vrai modèle est rempli avec les données communes,
//! puis les gestes du catalogue (cliquer, choisir, écrire, attendre) sont joués sur le vrai écran, à une horloge simulée.
//! Une Station et un cœur de démonstration répondent aux demandes de l'app, aux délais des maquettes.

mod boitier;
mod parcourt;
pub use parcourt::tours;
mod consoles;
mod hors_ecran;
mod parcours;
mod pret;
mod session;
mod reglages;

use crate::appli::{Page, Ask, Entry, Event, Key, Machine, Mode, Order, Titles, Ui, World};
use crate::cristal::{Screen, Window};
use crate::textes::{tx, txv};
use crate::vues::accueil::{Role, State, Title};
use crate::vues::{Place, SHEET, Tint, dispo};
use hors_ecran::{Offscreen, Slab};
use kybernow_rules::steps::Stage;
use serde_json::Value;
use std::path::{Path, PathBuf};
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};

/// Les réglages rangés par rubrique, comme dans les maquettes.
const SETTINGS: &[(&str, &str, &str)] = &[
    ("computer", "image", "codec debit couleurs transport adaptatif def agrandir nettete hz sync vus garder"),
    ("computer", "son", "voies micro camera"),
    ("computer", "commandes", "souris stylet immersif cmd menu manette presse"),
    ("computer", "connexion", "chemin directe invrelais reconnexion"),
    ("computer", "ecrans", "virtuel jeudef hdrpc gamma sonpc qualite essai"),
    ("computer", "veille", "reveil reveilpar reveille essaireveil eveille demarrer"),
    ("computer", "apps", "ouvrir fermer saufbureau titres catalogue titresinv titrespret"),
    ("computer", "invites", "partage parler"),
    ("computer", "pret", "pretok duree steam permises"),
    ("computer", "videos", "enreg gardervid dossier"),
    ("computer", "maj", "version canal relance"),
    ("settings", "general", "langue apparence sons ouverture accueil"),
    ("settings", "appareil", "hdrcal echo testpad"),
    ("settings", "raccourcis", "rappel"),
    ("settings", "majapp", "versionapp canalapp"),
    ("settings", "apropos", "journal licences"),
];

struct Task {
    /// Pas de photo : tout l'écran se parcourt à la télécommande.
    tour: bool,
    id: String,
    english: bool,
    dark: bool,
    instant: Option<f64>,
    size: (f32, f32),
    k: f32,
    out: PathBuf,
}

/// Dessine la liste ; rend le nombre d'écrans écrits. Un identifiant inconnu n'est pas écrit : le banc le compte comme non fait.
pub fn run(list: &Path) -> usize {
    let data = PathBuf::from(std::env::var("KYBERNOW_VITRINE_DONNEES").expect("KYBERNOW_VITRINE_DONNEES"));
    let images = PathBuf::from(std::env::var("KYBERNOW_VITRINE_IMAGES").expect("KYBERNOW_VITRINE_IMAGES"));
    let json = |p: &Path| -> Value { serde_json::from_slice(&std::fs::read(p).unwrap_or_else(|e| panic!("{} : {e}", p.display()))).expect("JSON") };
    let bench = data.parent().unwrap().parent().unwrap().to_path_buf();
    let sketches = bench.join("../../docs/refonte-0.90/cristal/img");
    crate::images::install(move |n| {
        let n = n.trim_start_matches("img/");
        Pixmap::load_png(images.join(n)).ok().or_else(|| webp(&sketches.join(n)))
    });
    dispo::show_all(true);
    let (data, list) = (json(&data), json(list));
    let mut gl = Offscreen::new();
    let mut views: Vec<(Screen, Window)> = Vec::new();
    let mut n = 0;
    let only = std::env::var("KYBERNOW_VITRINE_SEUL").ok();
    for t in list.as_array().expect("liste") {
        let s = |k: &str| t[k].as_str().unwrap_or("").to_string();
        let t = Task { tour: false, id: s("ecran"), english: s("langue") == "en", dark: s("theme") != "clair", instant: t["instant"].as_f64(), size: (t["taille"][0].as_f64().unwrap() as f32, t["taille"][1].as_f64().unwrap() as f32), k: t["densite"].as_f64().unwrap_or(1.0) as f32, out: s("sortie").into() };
        if only.as_ref().is_some_and(|o| !t.id.contains(o.as_str())) {
            continue;
        }
        match play(&t, &bench, &data[if t.english { "en" } else { "fr" }], &mut gl, &mut views) {
            Ok(()) => n += 1,
            Err(e) => eprintln!("vitrine : {} : {e}", t.id),
        }
    }
    for k in crate::textes::missing() {
        eprintln!("vitrine : texte absent : {k}");
    }
    n
}

fn webp(p: &Path) -> Option<Pixmap> {
    let b = std::fs::read(p).ok()?;
    let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(b)).ok()?;
    let (w, h) = d.dimensions();
    let mut px = vec![0; d.output_buffer_size()?];
    d.read_image(&mut px).ok()?;
    let mut o = Pixmap::new(w, h)?;
    let n = if d.has_alpha() { 4 } else { 3 };
    for (q, c) in o.data_mut().chunks_mut(4).zip(px.chunks(n)) {
        let a = if n == 4 { c[3] } else { 255 };
        *<&mut [u8; 4]>::try_from(q).unwrap() = if a == 255 { [c[0], c[1], c[2], 255] } else { let m = |v: u8| ((v as u32 * a as u32 + 127) / 255) as u8; [m(c[0]), m(c[1]), m(c[2]), a] };
    }
    Some(o)
}

/// Ce que coûte chaque image de l'interface, sans le bloc : `KYBERNOW_VITRINE_DONNEES` et `_IMAGES` comme pour le banc.
pub fn measure() {
    let data = PathBuf::from(std::env::var("KYBERNOW_VITRINE_DONNEES").expect("KYBERNOW_VITRINE_DONNEES"));
    let images = PathBuf::from(std::env::var("KYBERNOW_VITRINE_IMAGES").expect("KYBERNOW_VITRINE_IMAGES"));
    crate::images::install(move |n| Pixmap::load_png(images.join(n.trim_start_matches("img/"))).ok());
    let data: Value = serde_json::from_slice(&std::fs::read(data).expect("données")).expect("JSON");
    crate::i18n::force_english(false);
    // Le temps du processeur, pas celui de la montre : le Mac est partagé.
    let clock = || {
        let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
        t.tv_sec as f64 * 1e3 + t.tv_nsec as f64 / 1e6
    };
    let ms = |t: f64| clock() - t;
    for (name, place, w, h) in [("ordinateur, 1280 × 800", Place::Desk, 1280.0, 800.0), ("télé, 1920 × 1080", Place::Tv, 1920.0, 1080.0)] {
        let t = clock();
        let mut win = Window::new(SHEET, Screen { w, h, k: 1.0, reduced: false });
        let sheet = ms(t);
        let mut ui = Ui::new(place, (w, h), world(&data["fr"], false, place));
        let mut now = 0.0;
        let t = clock();
        ui.frame(&mut win, now);
        println!("{name} : feuille de style {sheet:.1} ms, premier écran {:.1} ms", ms(t));
        let mut run = |ui: &mut Ui, win: &mut Window, what: &str, e: Option<Event>, frames: usize| {
            if let Some(e) = e { ui.event(e, win, now) }
            let (mut l, mut area) = (Vec::new(), 0);
            for _ in 0..frames {
                let t = clock();
                let cuts = ui.frame(win, now);
                ui.block.tick(now);
                l.push(ms(t));
                area += cuts.iter().map(|c| c.area()).sum::<i64>();
                now += 1000.0 / 60.0;
            }
            l.sort_by(f64::total_cmp);
            println!("  {what:28} {:5.1} ms en général, {:5.1} au plus, {:4} milliers de pixels par image", l[l.len() / 2], l[l.len() - 1], area / 1000 / frames as i64);
        };
        run(&mut ui, &mut win, "rien ne change", None, 30);
        if place == Place::Desk {
            let r = win.rect(win.find("[data-a=reglages]")).unwrap();
            run(&mut ui, &mut win, "un bouton survolé", Some(Event::Move(r[0] + 20.0, r[1] + 20.0)), 14);
            run(&mut ui, &mut win, "un menu s'ouvre", Some(Event::Choose("[data-a=menu]".into())), 20);
            run(&mut ui, &mut win, "il se ferme", Some(Event::Key { key: Key::Escape, ctrl: false, shift: false, repeat: false }), 12);
            run(&mut ui, &mut win, "« Tout voir » s'ouvre", Some(Event::Choose("[data-a=tout]".into())), 26);
            if std::env::var("BOUCLE").is_ok() {
                for _ in 0..8 {
                    run(&mut ui, &mut win, "il se ferme", Some(Event::Key { key: Key::Escape, ctrl: false, shift: false, repeat: false }), 14);
                    run(&mut ui, &mut win, "il s'ouvre", Some(Event::Choose("[data-a=tout]".into())), 26);
                }
            }
        } else {
            for (what, k) in [("le foyer descend", Key::Down), ("il atteint les titres", Key::Down), ("il va à droite", Key::Right), ("la page descend", Key::Down)] {
                run(&mut ui, &mut win, what, Some(Event::Key { key: k, ctrl: false, shift: false, repeat: false }), 24);
            }
        }
    }
}

/// Un écran du catalogue : ses gestes, depuis ceux de l'écran dont il part.
struct Script {
    steps: Vec<String>,
    params: String,
    floating: bool,
    arrival: f64,
    rest: f64,
}

fn script(bench: &Path, id: &str) -> Result<(String, Script), String> {
    let (file, key) = id.split_once('.').ok_or("identifiant sans scène")?;
    let v: Value = serde_json::from_slice(&std::fs::read(bench.join(format!("catalogue/{file}.json"))).map_err(|_| "scène inconnue")?).map_err(|e| e.to_string())?;
    let mut steps: Vec<String> = Vec::new();
    let (mut arrival, mut rest) = (700.0, 900.0);
    let mut at = key.to_string();
    let (mut first, mut arrived) = (true, false);
    let (mut params, mut floating) = (String::new(), false);
    loop {
        let e = v["ecrans"].get(&at).ok_or("écran inconnu")?;
        if let Some(p) = e["params"].as_str().filter(|_| params.is_empty()) { params = p.into() }
        floating |= session::floating(e);
        let mut mine: Vec<String> = e["etapes"].as_array().map(|l| l.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        // L'écran dont on part est d'abord au repos.
        if !first && let Some(r) = e["repos"].as_f64() { mine.push(format!("attend:{r}")) }
        steps.splice(0..0, mine);
        if first {
            rest = e["repos"].as_f64().unwrap_or(rest);
        }
        if let Some(a) = e["arrivee"].as_f64().filter(|_| !arrived) { (arrival, arrived) = (a, true) }
        first = false;
        match e["depuis"].as_str() { Some(d) => at = d.split_once('.').filter(|(f, _)| *f == file).map_or(d, |x| x.1).to_string(), None => break }
    }
    Ok((v["scene"].as_str().unwrap_or(file).to_string(), Script { steps, arrival, rest, params, floating }))
}

/// Ce que répondent une Station et un cœur, et quand.
enum Reply {
    Stage(Stage),
    Image,
    Awake(bool),
    Ask(bool),
    Found(Vec<crate::vues::accueil::Computer>),
    /// Le relais tapé ne répond pas.
    Relay,
    /// Pendant une session.
    Live(session::Event),
    /// Ce que répondent les réglages.
    Do(Box<dyn FnOnce(&mut Show)>),
    /// La vue suivante, ou l'erreur de celle-ci.
    Step(Option<crate::vues::parcours::View>, &'static str),
}

struct Show<'a> {
    ui: Ui,
    win: &'a mut Window,
    gl: &'a mut Offscreen,
    slab: Slab,
    now: f64,
    replies: Vec<(f64, Reply)>,
    deaf: bool,
    /// Les ordinateurs qui ne montrent pas leurs titres.
    untitled: Vec<String>,
    /// La connexion ouvre un titre.
    titled: bool,
    lost: Option<&'static str>,
    data: &'a Value,
    place: Place,
    /// Les réglages choisis à la main, par ordinateur ; celui que les maquettes choisissent d'avance.
    rooms: Vec<reglages::Room>,
    /// Une scène de réglages.
    sheets: bool,
    chosen: Option<&'static str>,
    /// Un boîtier KyberNow Link OS, et l'image de fin d'une situation qui se déroule.
    boxed: bool,
    last: bool,
    /// Ce que la session montre, à la place de la vidéo.
    video: Option<String>,
    /// La session d'exemple ; le menu y est un bouton flottant.
    sim: Option<session::Sim>,
    floating: bool,
    /// La scène « session » : ni bloc, ni accueil derrière.
    live: bool,
    /// L'ordinateur ne prend pas la taille de la fenêtre.
    refuses_size: bool,
    /// Le menu s'ouvre une fois la session là.
    menu: bool,
}

fn play(t: &Task, bench: &Path, data: &Value, gl: &mut Offscreen, views: &mut Vec<(Screen, Window)>) -> Result<(), String> {
    let motion = t.id.strip_prefix("mouvement.");
    let (id, gesture) = match motion {
        Some(m) => {
            let v: Value = serde_json::from_slice(&std::fs::read(bench.join("mouvements.json")).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            let v = &v["mouvements"][m];
            (v["depuis"].as_str().ok_or("mouvement inconnu")?.to_string(), v["geste"].as_str().map(String::from))
        }
        None => (t.id.clone(), None),
    };
    let (scene, s) = script(bench, &id)?;
    let place = match scene.as_str() { "link" | "computer" | "settings" => Place::Desk, "tv" | "tvset" | "manettes" => Place::Tv, "deck" => Place::Deck, "linkos" => Place::Tv, "demarrage" => match id.split('.').nth(2) { Some("normal") if id.starts_with("demarrage.ordi") => Place::Desk, Some("normal") if id.starts_with("demarrage.lg") => Place::Tv, _ => return Err("pas encore dans la vitrine".into()) }, "console" => if id.starts_with("console.tele") { Place::Tv } else { Place::Desk }, "pret" => pret::place(&id).ok_or("autre appareil")?, "session" => match id.split('.').nth(1) { Some("bureau" | "fenetre" | "pastille") => Place::Desk, Some("tele") => Place::Tv, _ => return Err("autre appareil".into()) }, "ajouter" | "bienvenue" | "compte" => match id.split('.').nth(1) { Some("ordi") => Place::Desk, Some("tele") => Place::Tv, _ => return Err("autre appareil".into()) }, _ => return Err("pas encore dans la vitrine".into()) };
    crate::i18n::force_english(t.english);
    crate::textes::maquette::wide_colons(true);
    // La console portable se dessine en 1728 × 1080, réduits à son écran.
    let (size, k) = if place == Place::Deck { ((1728.0, 1080.0), t.k * t.size.0 / 1728.0) } else { (t.size, t.k) };
    let screen = Screen { w: t.size.0 * t.k, h: t.size.1 * t.k, k, reduced: false };
    if !views.iter().any(|v| v.0 == screen) {
        views.push((screen, Window::new(SHEET, screen)));
    }
    let win = &mut views.iter_mut().find(|v| v.0 == screen).unwrap().1;
    win.reset();
    // Le banc compare aussi les images d'un mouvement.
    win.exact = crate::cristal::Exact::Always;
    let mut ui = Ui::new(place, size, world(data, t.english, place));
    ui.dark = t.dark || place != Place::Desk;
    ui.block.set_dark(ui.dark);
    ui.scale = k as f64;
    ui.block.set_surface(size.0 as f64, size.1 as f64, k as f64);
    let slab = gl.slab();
    let mut p = Show { ui, win, gl, slab, now: 0.0, replies: Vec::new(), deaf: false, untitled: Vec::new(), titled: false, lost: None, data, place, boxed: scene == "linkos", last: id.starts_with("linkos.") && id.ends_with(".fin"), video: None, rooms: Vec::new(), chosen: None, sheets: matches!(scene.as_str(), "computer" | "settings" | "tvset" | "manettes"), sim: None, floating: s.floating, live: false, refuses_size: s.params.contains("tailleNon"), menu: false };
    if scene == "console" { consoles::start(&mut p) }
    // L'ouverture de l'app, à un instant précis ; l'image du système est celle que l'app fournit.
    if scene == "demarrage" {
        let at = id.rsplit('.').next().and_then(|n| n.parse::<f64>().ok());
        if let Some(d) = t.out.parent() { let _ = std::fs::create_dir_all(d); }
        let Some(at) = at else { return crate::eteint::boot(screen.w as u32, screen.h as u32, false).ok_or("image du bloc")?.save_png(&t.out).map_err(|e| e.to_string()) };
        p.ui.dawn();
        p.frame(false);
        p.ui.ready();
        p.advance(at);
        return p.photo().save_png(&t.out).map_err(|e| e.to_string());
    }
    if scene == "session" { session::start(&mut p, &s.params)?; }
    if p.sheets { reglages::open(&mut p, &scene) }
    p.frame(false);
    p.advance(s.arrival);
    let mut before = "attend".to_string();
    for g in &s.steps {
        let kind = g.split(':').next().unwrap_or("").to_string();
        if kind != "attend" && before != "attend" {
            p.advance(500.0);
        }
        p.gesture(g)?;
        before = kind;
    }
    match (gesture, t.instant) {
        (Some(g), at) => { p.advance(s.rest); p.gesture(&g)?; p.advance(at.unwrap_or(900.0)) }
        (None, at) => p.advance(at.unwrap_or(s.rest)),
    }
    if let Some(n) = p.lost { return Err(format!("page pas encore dans la vitrine : {n}")) }
    if t.tour { return p.tour(&t.id) }
    let image = p.photo();
    if let Some(d) = t.out.parent() { let _ = std::fs::create_dir_all(d); }
    image.save_png(&t.out).map_err(|e| e.to_string())
}

impl Show<'_> {
    /// Le temps passe : les réponses arrivent, l'app dessine ce qui change. Par images de 1/60 s, comme le banc, dès que
    /// quelque chose bouge ; un repos se passe à plus grands pas.
    fn advance(&mut self, ms: f64) {
        const FRAME: f64 = 1000.0 / 60.0;
        let end = self.now + ms;
        while self.now < end - 1e-6 {
            let busy = self.replies.iter().any(|r| !matches!(r.1, Reply::Live(session::Event::Tick(_)))) || self.win.moving() || !matches!(self.ui.mode, Mode::Home | Mode::Session);
            let soon = self.ui.next() < 3.0 * FRAME;
            self.now = (self.now + if busy || soon { FRAME } else { 3.0 * FRAME }).min(end);
            let (now, l) = (self.now + 1e-6, std::mem::take(&mut self.replies));
            let (due, wait): (Vec<_>, Vec<_>) = l.into_iter().partition(|r| r.0 <= now);
            self.replies = wait;
            for r in due { self.reply(r.1) }
            self.frame(false);
        }
    }

    fn reply(&mut self, r: Reply) {
        self.ui.at(self.now);
        let t = self.now;
        match r {
            Reply::Stage(s) => {
                // La maquette finit son trait, puis ouvre à l'image d'après : trente millisecondes de plus, et encore une
                // image quand une jaquette a rejoint le bloc.
                self.replies.push(if s == Stage::Connecting { (t + 560.0, Reply::Stage(Stage::FirstImages)) } else { (t + if self.titled { 727.0 } else { 710.0 }, Reply::Image) });
                self.ui.stage(s)
            }
            Reply::Live(e) => session::happen(self, e),
            Reply::Relay => if let Some(f) = self.ui.step_form() { f.relay_state = crate::vues::parcours::RelayState::Silent },
            Reply::Found(l) => if let Some(f) = self.ui.step_form() { (f.searching, f.found) = (false, l) },
            Reply::Step(v, error) => {
                let Some(f) = self.ui.step_form() else { return };
                f.searching = false;
                match v { Some(v) => { let f = f.clone(); self.ui.show_step(v, f, false) } None => self.ui.step_failed(error.into()) }
            }
            Reply::Do(f) => f(self),
            Reply::Image => self.ui.first_image(),
            Reply::Awake(on) => {
                if on {
                    // Il répond : sa Station dit l'écran qu'elle prépare.
                    let d = self.ui.world.machines[0].display.clone();
                    let id = self.ui.machine().id.clone();
                    if let Some(m) = self.ui.world.machines.iter_mut().find(|m| m.id == id) { m.display = d }
                }
                self.ui.answered(on)
            }
            Reply::Ask(display) => {
                // Les phrases des maquettes nomment ces deux appareils dans le texte ; une app écrit le nom que l'appareil se donne.
                let from = match (self.place == Place::Desk, crate::i18n::english()) { (true, false) => "l’iPhone de Camille", (true, true) => "Camille’s iPhone", (false, false) => "le portable de Camille", (false, true) => "Camille’s laptop" }.to_string();
                let computer = self.ui.world.machines[0].name.clone();
                self.ui.asked(Ask { id: String::new(), display, computer, from, stops: Vec::new(), told: None });
            }
        }
    }

    fn frame(&mut self, keep: bool) -> Option<(Pixmap, f32)> {
        self.ui.frame(self.win, self.now);
        for o in std::mem::take(&mut self.ui.orders) { self.obey(o) }
        if self.live { return None }
        // L'image est là : la session commence, avec ses commandes.
        if self.ui.mode == Mode::Session && self.sim.is_none() { session::follow(self) }
        let back = self.ui.backdrop.clone();
        self.gl.draw(&mut self.slab, &mut self.ui.block, back.as_deref(), self.now, keep)
    }

    /// Une image de plus, sans attendre : ce qui vient d'être demandé a changé l'écran.
    fn redraw(&mut self) {
        self.frame(false);
    }

    /// Ce que ferait la couche appareil, aux délais des maquettes.
    fn obey(&mut self, o: Order) {
        let t = self.now;
        match o {
            // Acceptée dans la vitrine, la demande ouvre l'écran comme celui que l'on propose.
            Order::Answer(_, a) if matches!(a, crate::near::Reply::Once | crate::near::Reply::Always) && self.ui.display_of().is_some() => self.obey(Order::BecomeDisplay { machine: String::new(), right: true }),
            Order::Connect { .. } | Order::BecomeDisplay { .. } => {
                self.titled = matches!(&o, Order::Connect { title: Some(_), .. });
                // Le second écran d'un ordinateur : une autre image que la sienne.
                if matches!(o, Order::BecomeDisplay { .. }) { self.ui.backdrop = Some("img/pro2.webp".into()) }
                self.replies = vec![(t + 760.0, Reply::Stage(Stage::Connecting))]
            }
            Order::Cancel | Order::StopWaking => self.replies.clear(),
            Order::Reread { machine } => self.ui.reread(&machine, true),
            Order::Wake { .. } => self.replies = vec![(t + if self.deaf { 3400.0 } else { 2800.0 }, Reply::Awake(!self.deaf))],
            Order::StopDisplay => self.ui.session_over(),
            Order::Console(a) => consoles::obey(self, a),
            Order::Lend(a) => pret::obey(self, a),
            Order::Session(crate::appli::session::Command::Leave { .. }) => self.ui.session_over(),
            Order::Session(c) => session::obey(self, c),
            Order::Settings(c) => reglages::obey(self, c),
            Order::Step { act, value } => parcours::obey(self, &act, &value),
            // Une page d'une autre partie de l'app : pas encore dans la vitrine.
            Order::Page { name, .. } => self.lost = Some(name),
            Order::GiveBack { .. } => self.ui.world.machines.retain(|m| m.role == Role::Host),
            _ => {}
        }
    }

    fn send(&mut self, e: Event) {
        self.ui.event(e, self.win, self.now);
        self.frame(false);
    }

    fn aim(&mut self, q: &str) -> Result<(f32, f32), String> {
        let n = self.win.all(q, 0).into_iter().find(|n| self.win.rect(*n).is_some_and(|r| r[2] > 0.0)).ok_or(format!("rien à toucher : {q}"))?;
        if self.win.reveal(n, 0.0, 0.0, None) { self.frame(false); }
        let r = self.win.rect(n).ok_or("sans cadre")?;
        let k = self.win.screen().k;
        // Le milieu peut être couvert : un autre point fait l'affaire, comme pour le banc.
        for (a, b) in [(0.5, 0.5), (0.5, 0.3), (0.5, 0.7), (0.3, 0.5), (0.7, 0.5), (0.25, 0.25), (0.75, 0.75), (0.75, 0.25), (0.25, 0.75), (0.1, 0.5), (0.9, 0.5)] {
            let p = ((r[0] + r[2] * a) * k, (r[1] + r[3] * b) * k);
            let u = self.win.under(p.0, p.1);
            if u != crate::cristal::NONE && (self.win.within(u, n) || self.win.within(n, u)) { return Ok(p) }
        }
        Ok(((r[0] + r[2] / 2.0) * k, (r[1] + r[3] / 2.0) * k))
    }

    fn gesture(&mut self, g: &str) -> Result<(), String> {
        let (k, v) = g.split_once(':').unwrap_or((g, ""));
        match k {
            "clic" => {
                let (x, y) = self.aim(v)?;
                self.send(Event::Move(x, y));
                self.send(Event::Down(x, y));
                self.send(Event::Up(x, y));
                self.send(Event::Leave);
            }
            "clicdroit" => { let (x, y) = self.aim(v)?; self.send(Event::Move(x, y)); self.send(Event::Second(x, y)); self.send(Event::Leave) }
            "survol" => { let (x, y) = self.aim(v)?; self.send(Event::Move(x, y)) }
            "appui" => { let (x, y) = self.aim(v)?; self.send(Event::Move(x, y)); self.send(Event::Down(x, y)) }
            "choisit" if self.ui.mode == Mode::Session && self.ui.board.is_some() => session::press(self, v)?,
            "choisit" => {
                if self.win.find(v) == crate::cristal::NONE { return Err(format!("rien à choisir : {v}")) }
                self.send(Event::Choose(v.into()));
            }
            "ecrit" => self.send(Event::Text(v.into())),
            "touche" => {
                let l: Vec<&str> = v.split('+').collect();
                let key = match *l.last().unwrap() {
                    "Enter" => Key::Enter, "Escape" => Key::Escape, "Tab" => Key::Tab, "Backspace" => Key::Back, " " => Key::Space,
                    "ArrowLeft" => Key::Left, "ArrowRight" => Key::Right, "ArrowUp" => Key::Up, "ArrowDown" => Key::Down, "Home" => Key::Home, "End" => Key::End,
                    c => Key::Char(c.chars().next().unwrap_or(' ')),
                };
                let has = |m: &str| l[..l.len() - 1].contains(&m);
                // Ctrl + Alt + Maj + D : quitter la session. La session l'attrape avant l'interface.
                if self.ui.mode == Mode::Session && has("ctrl") && has("alt") && has("maj") && key == Key::Char('d') {
                    self.ui.at(self.now);
                    self.ui.session_over();
                    self.frame(false);
                    return Ok(());
                }
                if let (true, Key::Char(c), Some(b)) = (has("ctrl") && has("alt") && has("maj"), key, &mut self.ui.board) {
                    b.at(self.now);
                    b.shortcut(c);
                    self.frame(false);
                    return Ok(());
                }
                self.send(Event::Key { key, ctrl: has("ctrl") || has("meta"), shift: has("maj"), repeat: false });
                self.send(Event::KeyUp(key));
            }
            "defile" => {
                let (q, to) = v.rsplit_once('=').ok_or("défilement")?;
                let n = self.win.find(q);
                if n == crate::cristal::NONE { return Err(format!("rien à défiler : {q}")) }
                let to: f32 = to.parse().map_err(|_| "défilement")?;
                self.win.scroll_to(n, (0.0, to), None);
                self.frame(false);
            }
            "valeur" => {
                let (q, to) = v.rsplit_once('=').ok_or("valeur")?;
                let n = self.win.find(q);
                let key = self.win.dom.nodes.get(n).and_then(|n| n.attr("data-v")).ok_or(format!("pas de curseur : {q}"))?.to_string();
                self.ui.at(self.now);
                self.win.set_focus(n, true);
                self.ui.slide(&key, to.parse().map_err(|_| "valeur")?, true);
                self.frame(false);
            }
            "scene" => reglages::go(self, v),
            "attend" => self.advance(v.parse().map_err(|_| "attente")?),
            "situ" if self.sheets && v.starts_with("g-") => { self.ui.at(self.now); reglages::pads(self, v); self.frame(false); }
            "situ" if self.boxed => { let k = if self.last { v.to_string() + ".fin" } else { v.to_string() }; boitier::pose(self, &k)? }
            "situ" if v.starts_with("g-") => consoles::situation(self, v)?,
            "situ" => self.situation(v)?,
            "js" if v.contains("PRET.") => pret::pose(self, v)?,
            // Tout ce qui défile, à cette hauteur.
            "js" if v.contains("e.scrollTop=") => {
                let to: f32 = v.rsplit("e.scrollTop=").next().and_then(|v| v.parse().ok()).ok_or("défilement")?;
                for (n, over) in self.win.scene.scrolls.iter().filter(|x| x.2.1 / self.win.screen().k > 8.0).map(|(n, _, o)| (*n, o.1)).collect::<Vec<_>>() { let k = self.win.screen().k; self.win.scroll_to(n, (0.0, to.min((over / k).ceil())), None); }
                self.win.forget();
                self.frame(false);
            }
            "js" if self.live => session::script(self, v)?,
            "js" if self.sheets && reglages::script(self, v) => {}
            "js" if v.starts_with("qPar.") => parcours::pose(self, v)?,
            "js" if v.contains(".q-app input") => { parcours::fill(self, v); self.frame(false); }
            // Une commande des maquettes, sans équivalent à l'écran : seules celles qui ne changent rien passent.
            "js" if v.starts_with("Session.active?.etat") || v.starts_with("document.dispatchEvent") || v.contains("scrollLeft") => {}
            "js" if v.starts_with("PARC.teinte.main=") => { self.ui.world.machines[0].tint = if v.contains("glacier") { Tint::Glacier } else { Tint::Spectre } }
            // « Montrer les titres sur l'accueil », coupé pour un ordinateur ou pour tous.
            "js" if v.contains("PARC.sans") => {
                let id = v.strip_prefix("PARC.sans.").and_then(|v| v.split('=').next()).map(String::from);
                for m in self.ui.world.machines.iter_mut().filter(|m| id.as_ref().is_none_or(|i| *i == m.id)) { m.titles = Titles::Hidden; self.untitled.push(m.id.clone()) }
            }
            _ => return Err(format!("geste inconnu : {g}")),
        }
        Ok(())
    }

    /// Les situations de démonstration des maquettes : le même modèle, dans un autre état.
    fn situation(&mut self, k: &str) -> Result<(), String> {
        self.deaf = k == "muet";
        let (dark, block_scale) = (self.ui.dark, self.win.screen().k);
        let mut w = world(self.data, crate::i18n::english(), self.place);
        let mut show = 0;
        // « Tout voir », ouvert d'emblée (console portable).
        if k == "tout" { self.ui.at(self.now); self.ui.open_all(); self.frame(false); return Ok(()) }
        // Une session, depuis un titre (console portable) ; puis son menu.
        if matches!(k, "session" | "menu") { self.menu = k == "menu"; self.send(Event::Choose("[data-id=ti-cap]".into())); return Ok(()) }
        if matches!(k, "ordi" | "boutons" | "clavier") {
            self.ui.at(self.now);
            let id = self.ui.machine().id.clone();
            match k { "ordi" => { self.ui.open_settings(Page::Computer(id, "")); } "boutons" => { self.ui.open_settings(Page::App("boutons")); } _ => self.ui.type_search() }
            self.frame(false);
            return Ok(());
        }
        match k {
            "normal" => { let t = self.ui.world.machines[0].tint; w.machines[0].tint = t; }
            "vide" => w.machines[0].titles = Titles::Empty,
            "lecture" => w.machines[0].titles = Titles::Reading,
            "travail" => show = 3,
            "eteint" | "muet" => show = 2,
            "ami" | "invite" => {
                let lent = &self.data[if k == "ami" { "pret" } else { "invite" }];
                let mut m = machine(lent, self.data, 0);
                let who = self.data["gens"]["friend"].as_str().unwrap_or("");
                m.role = if k == "ami" { Role::Friend } else { Role::Guest };
                m.note = lent["affichage"].as_str().unwrap_or("").into();
                m.display = if k == "ami" { txv("link.titles.ami", &[("personne", who), ("heure", if crate::i18n::english() { "18:00" } else { "18 h" })]) } else { txv("link.titles.invite", &[("personne", who)]) };
                w.machines.push(m);
                show = w.machines.len() - 1;
            }
            "ecran" | "suite" => self.replies.push((self.now + 500.0, Reply::Ask(k == "ecran"))),
            _ => return Err(format!("situation inconnue : {k}")),
        }
        for m in w.machines.iter_mut().filter(|m| self.untitled.contains(&m.id)) { m.titles = Titles::Hidden }
        let size = self.ui.size;
        let mut ui = Ui::starting_at(self.place, size, w, show);
        ui.dark = dark;
        ui.block.set_dark(dark);
        ui.scale = block_scale as f64;
        ui.block.set_surface(size.0 as f64, size.1 as f64, block_scale as f64);
        self.ui = ui;
        self.slab = self.gl.slab();
        self.win.reset();
        self.frame(false);
        // Les maquettes changent de situation sans rejouer le mouvement du foyer : le bloc y reste droit.
        if self.place != Place::Desk && !matches!(k, "normal") { self.ui.straighten() }
        Ok(())
    }

    /// L'écran entier : le bloc, puis l'interface.
    fn photo(&mut self) -> Pixmap {
        let s = self.win.screen();
        let (w, h) = (s.w as u32, s.h as u32);
        let mut o = Pixmap::new(w, h).unwrap();
        o.fill(if self.ui.dark { tiny_skia::Color::from_rgba8(5, 7, 10, 255) } else { tiny_skia::Color::from_rgba8(242, 245, 246, 255) });
        let drawn = self.frame(true);
        if let Some(p) = self.video.as_deref().and_then(crate::cristal::peint::load_picture) {
            let z = (s.w / p.width() as f32).max(s.h / p.height() as f32);
            let at = Transform::from_translate((s.w - p.width() as f32 * z) / 2.0, (s.h - p.height() as f32 * z) / 2.0).pre_scale(z, z);
            o.draw_pixmap(0, 0, (*p).as_ref(), &PixmapPaint { quality: FilterQuality::Bicubic, ..PixmapPaint::default() }, at, None);
        } else if let Some((b, cover)) = drawn {
            let q = PixmapPaint { opacity: 1.0, quality: if b.width() == w { FilterQuality::Nearest } else { FilterQuality::Bilinear }, ..PixmapPaint::default() };
            // La vidéo n'existe pas ici : la dernière image en tient lieu, sous le bloc qui s'efface.
            if cover < 1.0 && let Some(p) = self.ui.backdrop.as_deref().and_then(crate::cristal::peint::load_picture) {
                let z = (s.w / p.width() as f32).max(s.h / p.height() as f32);
                let at = Transform::from_translate((s.w - p.width() as f32 * z) / 2.0, (s.h - p.height() as f32 * z) / 2.0).pre_scale(z, z);
                o.draw_pixmap(0, 0, (*p).as_ref(), &PixmapPaint { quality: FilterQuality::Bicubic, ..PixmapPaint::default() }, at, None);
            }
            let q = PixmapPaint { opacity: cover, ..q };
            // Le bloc du test n'a que sa boîte.
            if let Some([x, y, aw, ah]) = self.ui.block_area() {
                let q = PixmapPaint { quality: FilterQuality::Bilinear, ..q };
                o.draw_pixmap(0, 0, b.as_ref(), &q, Transform::from_row(aw * s.k / b.width() as f32, 0.0, 0.0, ah * s.k / b.height() as f32, x * s.k, y * s.k), None);
                o.draw_pixmap(0, 0, self.win.surface.pix.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
                return o;
            }
            o.draw_pixmap(0, 0, b.as_ref(), &q, Transform::from_scale(w as f32 / b.width() as f32, h as f32 / b.height() as f32), None);
        }
        if self.live { self.frame(false); }
        let (opacity, down) = self.ui.veil();
        o.draw_pixmap(0, 0, self.win.surface.pix.as_ref(), &PixmapPaint { opacity, ..PixmapPaint::default() }, Transform::from_translate(0.0, (down * s.k).round()), None);
        o
    }
}

fn initials(n: &str) -> String {
    n.split_whitespace().filter_map(|w| w.chars().next()).filter(|c| c.is_alphanumeric()).take(2).flat_map(char::to_uppercase).collect()
}

fn machine(c: &Value, d: &Value, list: usize) -> Machine {
    let s = |k: &str| c[k].as_str().unwrap_or("").to_string();
    let img = |k: &str| format!("img/{k}");
    let titles: Vec<Entry> = c["titres"].as_array().into_iter().flatten().filter_map(Value::as_str).enumerate().map(|(rank, k)| {
        let t = &d["titres"][k];
        let g = |a: &str| t[a].as_str().unwrap_or("").to_string();
        let name = g("nom");
        let when = c["quand"][k].as_str().unwrap_or("").to_string();
        let opened = when != tx("link.titles.jamais");
        Entry {
            title: Title { id: k.into(), initials: initials(&name), name, source: g("origineNom"), app: t["app"] == true, favourite: c["favoris"].as_array().is_some_and(|l| l.iter().any(|x| x == k)), cover: Some(g("jaquette")), tone: 0, when },
            source: g("origine"),
            // Les maquettes montrent ces titres-là par une photo entière ; les données n'en gardent qu'une copie réduite.
            big: Some(match k { "valrouge" => "img/jeu.webp".into(), "veilleuse" => "img/jeu2.webp".into(), "maquette" => "img/pro.webp".into(), "montage" => "img/pro2.webp".into(), _ => g("image") }),
            opened,
            rank,
        }
    }).collect();
    let mut titles = titles;
    if titles.len() > 1 { titles[1..].sort_by_key(|e| !e.title.favourite) }
    Machine {
        id: s("id"),
        name: s("nom"),
        os: s("systeme"),
        display: s("affichage"),
        note: String::new(),
        tint: if s("teinte") == "glacier" { Tint::Glacier } else { Tint::Spectre },
        state: if c["enLigne"] == true { State::Online } else { State::Offline },
        role: Role::Host,
        list,
        profile: Some(list.min(1)),
        thumb: Some(img(&format!("v-{}", s("image")))),
        picture: Some(img(&s("image"))),
        titles: Titles::Ready(titles),
        ..Machine::default()
    }
}

/// Le modèle de l'app, rempli avec les données communes.
fn world(d: &Value, _english: bool, place: Place) -> World {
    let l = d["ordinateurs"].as_array().unwrap();
    let mut machines: Vec<Machine> = l.iter().map(|c| machine(c, d, (c["liste"] == "studio") as usize)).collect();
    if place != Place::Desk {
        // La télé montre les ordinateurs de la maison, puis un du travail.
        machines.truncate(4);
    }
    for i in 0..machines.len() {
        // Qui peut allumer cet ordinateur : un autre, allumé, du même lieu ; pas celui du bureau s'il y a le choix.
        let ok = |x: &&Machine| x.id != machines[i].id && !x.state.dark() && x.list == machines[i].list;
        let w = machines.iter().filter(ok).find(|x| x.id != "main").or_else(|| machines.iter().find(ok)).map(|x| x.name.clone());
        machines[i].waker = w;
    }
    let c = &d["console"];
    let mut w = World {
        machines,
        lists: vec![d["listes"]["maison"].as_str().unwrap().into(), d["listes"]["studio"].as_str().unwrap().into()],
        console: Some((c["name"].as_str().unwrap().into(), c["state"].as_str().unwrap().into(), Some("img/v-jeu2.webp".into()))),
        account: Some((d["personne"].as_str().unwrap().into(), d["courriel"].as_str().unwrap().into())),
        recent: ["ti:main:valrouge", "pc:studio", "rg:computer:image:codec"].map(String::from).to_vec(),
        playstation: consoles::consoles(),
        settings: SETTINGS.iter().flat_map(|(p, s, l)| l.split(' ').map(move |i| (*p, *s, i))).collect(),
        ..World::default()
    };
    reglages::fill(&mut w, d, place);
    w
}
