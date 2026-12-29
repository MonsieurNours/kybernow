//! Les commandes en session dans la vitrine : l'ordinateur d'exemple des maquettes (`session.js`), ses calculs et ses
//! réponses. Dans une app, tout cela vient du cœur ; ici, une session de démonstration en tient lieu.

use super::{Reply, Show};
use crate::appli::session::{Command, device, note};
use crate::appli::Mode;
use crate::cristal::{Html, NONE};
use crate::html;
use crate::i18n::english;
use crate::textes::{tx, txv};
use crate::vues::session::{Codec, Console, Guest, Link, Modal, Other, Pad, Pan, Restart, Right, Role, SIZES, Session, Still, Sub, Toast, Tone};
use crate::vues::{Place, Tint};
use serde_json::Value;

/// Ce qui arrive plus tard.
#[derive(Clone, Debug)]
pub enum Event {
    /// Chaque seconde, à cette heure.
    Tick(f64),
    Arrival,
    Menu,
    Request,
    Display,
    Gone,
    Awake,
    Path,
    Darken,
    Restarted,
    Count(i32),
    Play,
    Page(Sub),
    Sizing,
    Sized,
}

pub struct Sim {
    /// Figée : rien n'arrive tout seul, rien ne bouge.
    pub still: bool,
    tv: bool,
    names: Vec<(String, String)>,
    // Les réglages, tels que les maquettes les gardent.
    profile: usize,
    format: Option<Codec>,
    colours: Option<usize>,
    bitrate: u32,
    light: bool,
    window: Option<(u32, u32)>,
    // Les mesures d'exemple : un tirage qui recommence toujours pareil.
    seed: u64,
    steps: [f64; 6],
    latency: Vec<f64>,
    rates: Vec<f64>,
    pub s: Session,
    game: bool,
    sizing: Option<(f32, f32)>,
}

const SCREEN: (u32, u32, u32) = (2560, 1440, 120);
const SCREEN_TV: (u32, u32, u32) = (3840, 2160, 60);

fn scale(w: u32, h: u32, z: u32) -> f64 {
    (w as f64 * h as f64 * z as f64 / (3840.0 * 2160.0 * 60.0)).powf(0.75).clamp(0.4, 3.0)
}

impl Sim {
    fn draw(&mut self) -> f64 {
        self.seed = self.seed * 16807 % 2147483647;
        self.seed as f64 / 2147483647.0
    }
    fn weak(&self) -> bool {
        self.s.link == Link::Weak
    }
    fn cable(&self) -> bool {
        self.tv && !self.s.relay
    }
    fn screen(&self) -> (u32, u32, u32) {
        if self.tv { SCREEN_TV } else { SCREEN }
    }
    fn mode(&self) -> (u32, u32, u32) {
        if self.light { return (1920, 1080, 60) }
        let (mut w, mut h, z) = self.screen();
        let i = &self.s.image;
        if i.definition == 2 { (w, h) = SIZES[i.custom] }
        if i.definition == 3 { (w, h) = self.window.unwrap_or((w, h)) }
        (w, h, match i.rate { 1 => 60, 2 => 30, _ => z })
    }
    /// Ce que le profil choisit : format, couleurs, débit.
    fn base(&self) -> (Codec, usize, u32) {
        let (w, h, z) = self.mode();
        let e = scale(w, h, z);
        let p = self.profile;
        let f = if p > 1 && self.cable() { Codec::PyroWave } else { Codec::Hevc };
        let c = if p == 1 || p == 3 && self.cable() { 1 } else { 2 };
        let (w, h, z) = self.screen();
        let m = if f == Codec::PyroWave {
            ((if c == 1 { 1200.0 } else { 800.0 }) * e).round()
        } else if p == 3 {
            let holds = if self.s.relay { 90.0 } else if self.cable() { 940.0 } else { 480.0 };
            (((holds * if self.cable() { 0.6 } else { 0.5 } * 0.7f64).min(300.0 * scale(w, h, z)) / 5.0).round() * 5.0).max(10.0)
        } else {
            ([60.0, 90.0, 300.0][p] * e).round()
        };
        (f, c, m as u32)
    }
    fn code(&self) -> Codec {
        self.format.unwrap_or_else(|| self.base().0)
    }
    fn colour(&self) -> usize {
        let c = if self.s.guest() { 0 } else { self.colours.unwrap_or_else(|| self.base().1) };
        if self.code().refuses()[c] { 0 } else { c }
    }
    fn auto_rate(&self) -> u32 {
        let (b, (w, h, z)) = (self.base(), self.mode());
        let e = scale(w, h, z);
        let pyro = self.code() == Codec::PyroWave;
        if pyro == (b.0 == Codec::PyroWave) { b.2 } else if pyro { ((if self.colour() == 1 { 1200.0 } else { 800.0 }) * e).round() as u32 } else { (300.0 * e).round() as u32 }
    }
    fn asked(&self) -> u32 {
        if self.bitrate > 0 { self.bitrate } else { self.auto_rate() }
    }
    fn arriving(&self) -> f64 {
        if self.s.console.is_some() { 12.4 } else if self.weak() { 24.0 } else { self.asked() as f64 }
    }
    fn chain(&mut self) -> [f64; 6] {
        let pyro = self.code() == Codec::PyroWave;
        let net = if self.weak() { 21.0 } else if self.s.relay { 9.5 } else if self.s.away { 3.6 } else { 1.2 };
        [0.9, if pyro { 0.8 } else { 2.4 }, 0.5, net, if pyro { 0.9 } else { 1.5 }, if self.tv { 4.1 } else { 2.3 }].map(|v| v * (0.92 + self.draw() * 0.16))
    }
    /// Trente secondes d'un coup.
    fn series(&mut self) {
        self.latency = (0..31).map(|_| self.chain().iter().sum()).collect();
        self.rates = (0..31)
            .map(|i| {
                if self.weak() { (if i < 14 { self.asked() as f64 } else if i < 17 { 42.0 } else if i < 20 { 31.0 } else { 24.0 }) * (0.86 + self.draw() * 0.12) } else { self.arriving() * (0.82 + self.draw() * 0.15) }
            })
            .collect();
        self.steps = self.chain();
        self.latency[30] = self.steps.iter().sum();
    }
    fn tick(&mut self) {
        if let Some(r) = &mut self.s.recording { *r += 1 }
        if self.s.link == Link::Lost { return }
        self.steps = self.chain();
        self.latency.remove(0);
        self.latency.push(self.steps.iter().sum());
        self.rates.remove(0);
        let v = self.arriving() * (0.82 + self.draw() * 0.15);
        self.rates.push(v);
    }

    /// Les valeurs calculées, dans la session.
    fn session(&self) -> Session {
        let mut s = self.s.clone();
        let (w, h, z) = self.mode();
        let (b, c) = (self.base(), self.code());
        let screen = self.screen();
        let weak = self.weak();
        let i = &mut s.image;
        i.profile = self.profile;
        i.changed = self.format.is_some() as usize + (self.bitrate > 0) as usize + self.colours.is_some() as usize;
        (i.chosen, i.auto, i.codec, i.colours) = (self.format, b.0, c, self.colour());
        i.refused = if s.name == self.name("main") { vec![(Codec::Av1, tx("settings.formats.av1Non").to_string())] } else { Vec::new() };
        i.auto_note = if b.0 == Codec::PyroWave { 2 } else if self.profile > 1 && !self.cable() { 1 } else { 0 };
        i.risky = (c == Codec::PyroWave && !self.cable()).then_some(if s.relay { "relais" } else { "wifi" });
        (i.bitrate, i.by_hand, i.max_bitrate) = (self.asked(), self.bitrate > 0, if c == Codec::PyroWave { 2500 } else { 500 });
        i.now = if weak { 24 } else { self.asked() };
        (i.size, i.fps, i.screen) = ((w, h), z, (screen.0, screen.1));
        i.smaller = i.definition != 3 && ((w * h) as f64) < (screen.0 * screen.1) as f64 * 0.96;
        if s.console.is_some() { (i.size, i.fps) = ((1920, 1080), 60) }
        let t = &mut s.stats;
        (t.steps, t.latency, t.bitrate) = (self.steps, self.latency.clone(), self.rates.clone());
        t.round_trip = if weak { 38.0 } else if s.relay { 17.2 } else if s.away { 6.4 } else { 2.1 };
        t.sound = if english() { "buffer 20 ms · output 12 ms" } else { "tampon 20 ms · sortie 12 ms" }.into();
        (t.lost_frames, t.lost_packets, t.keyframes) = if s.console.is_some() { (2, 0, 0) } else if weak { (14, 312, 3) } else { (0, 0, 0) };
        s.computer.displays[0] = (screen.0, screen.1);
        s
    }
    fn name(&self, id: &str) -> String {
        self.names.iter().find(|n| n.0 == id).map_or(String::new(), |n| n.1.clone())
    }
    fn others(&mut self, l: &[(&str, bool, bool)]) {
        let name = self.s.name.clone();
        self.s.computer.others = l.iter().filter(|o| self.name(o.0) != name).map(|(id, on, open)| Other { id: (*id).into(), name: self.name(id), tint: if matches!(*id, "montage" | "station" | "accueil") { Tint::Glacier } else { Tint::Spectre }, online: *on, waking: false, open: *open }).collect();
    }
}

/// Une session d'exemple sur cet ordinateur.
fn sim(data: &Value, tv: bool, still: bool, tint: Tint, profile: usize, name: &str) -> Sim {
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();
    let names: Vec<(String, String)> = data["ordinateurs"].as_array().into_iter().flatten().map(|o| (s(&o["id"]), s(&o["nom"]))).collect();
    let name = names.iter().find(|n| n.0 == name).map_or_else(|| name.to_string(), |n| n.1.clone());
    let kinds = |id: &str| match id { "tv" => "tv", "tablet" => "tablet", "phone" => "phone", _ => "laptop" };
    let mut v = Session { name, tint, friend: "Sam".into(), host: "Camille".into(), left: "1\u{a0}h\u{a0}20".into(), direct: true, direct_works: true, glass: true, ..Session::default() };
    v.sound.has_mic = !tv;
    v.sound.has_camera = true;
    if !tv { v.sound.cameras = vec![tx("session.camera.builtInCamera").into(), "Logitech C920".into()] }
    let pads = [Pad { name: if english() { "Camille’s DualSense" } else { "DualSense de Camille" }.into(), seen: 0, xbox: false, features: Vec::new() }, Pad { name: tx("linkos.controller.xboxController").into(), seen: 2, xbox: true, features: Vec::new() }];
    v.controls.pads = pads[..if tv { 2 } else { 1 }].to_vec();
    v.computer.displays = vec![(2560, 1440), (1920, 1080)];
    v.computer.windows = if english() { ["Shoot on 14 January", "Budget"] } else { ["Tournage du 14 janvier", "Budget"] }.map(String::from).to_vec();
    v.computer.devices = data["appareils"].as_array().into_iter().flatten().map(|d| device(&s(&d["id"]), &s(&d["name"]), kinds(&s(&d["id"])))).filter(|d| d.id != if tv { "tv" } else { "laptop" }).collect();
    let mut o = Sim { still, tv, names, profile, format: None, colours: None, bitrate: 0, light: false, window: None, seed: 7, steps: [0.0; 6], latency: Vec::new(), rates: Vec::new(), s: v, game: true, sizing: None };
    o.others(&[("studio", true, false), ("montage", true, false), ("attic", false, false)]);
    o.series_again();
    o
}

/// Ce que montre l'ordinateur, sous les commandes.
fn picture(src: &str, class: &str) -> Html {
    html!("<div class=\"sc-vue {}\"><img src=\"{}\"></img></div>", class, src)
}

/// La session qui suit une connexion jouée par la vitrine : le menu, puis un mot dit où il est.
pub fn follow(p: &mut Show) {
    let m = p.ui.machine();
    let (name, tint) = (m.name.clone(), m.tint);
    let mut s = sim(p.data, p.place != Place::Desk, true, tint, 0, &name);
    s.s.floating = p.floating;
    p.ui.under = picture(p.ui.backdrop.as_deref().unwrap_or("img/jeu.webp"), "");
    p.replies.push((p.now + 700.0, Reply::Live(Event::Arrival)));
    if p.menu { p.replies.push((p.now + 500.0, Reply::Live(Event::Menu))) }
    p.ui.at(p.now);
    p.ui.set_session(s.session());
    if let Some(b) = &mut p.ui.board { b.still = true }
    p.sim = Some(s);
}

/// Une scène du catalogue : `appareil=bureau&usage=jeu&etat=invite&fige`.
pub fn start(p: &mut Show, params: &str) -> Result<(), String> {
    let get = |k: &str| params.split('&').find_map(|x| x.strip_prefix(k).and_then(|x| x.strip_prefix('='))).unwrap_or("").to_string();
    let still = params.split('&').any(|x| x == "fige");
    let (device, usage, state) = (get("appareil"), get("usage"), get("etat"));
    let tv = p.place != Place::Desk;
    let work = usage != "jeu";
    let play = state.starts_with("partie");
    let tint = if play { Tint::Rubis } else if work { Tint::Glacier } else { Tint::Spectre };
    // La scène de la session écrit ce nom sans trait d'union, les autres avec.
    let console = p.data["console"]["name"].as_str().unwrap_or("").replace("Living-room", "Living room");
    let who = if play { console.as_str() } else if work && !matches!(&*state, "invite" | "ami") { "montage" } else { "main" };
    let mut s = sim(p.data, tv, still, tint, work as usize, who);
    s.game = !work;
    s.s.floating = p.floating;
    if device == "etroit" { s.s.image.definition = 3; s.window = Some((853 * 2, 533 * 2)); s.series_again() }
    if play {
        s.s.console = Some(Console { account: "Camille_K".into(), model: "PS5".into(), hdr: true, pad: tv, rumble: 100, triggers: 100, fps: 59, bitrate: 12.4, asked: 15, repaired: 14, ..Console::default() });
        s.series_again();
    }
    p.ui.under = match (&*usage, &*device) {
        _ if state == "ecrans" => screens(p.data),
        ("clair", _) => paper(p.ui.size),
        _ => picture(if play { "img/jeu2.webp" } else if work { "img/pro2.webp" } else { "img/jeu.webp" }, ""),
    };
    p.ui.mode = Mode::Session;
    p.live = true;
    if state == "ecrans" { p.sim = None; return Ok(()) }
    p.ui.set_session(s.session());
    let b = p.ui.board.as_mut().unwrap();
    b.still = still;
    // Personne n'a encore touché la souris.
    b.keyboard = true;
    p.sim = Some(s);
    if !still { p.replies.push((990.0, Reply::Live(Event::Tick(990.0)))) }
    if state.starts_with("taille") {
        p.replies.push((900.0, Reply::Live(Event::Sizing)));
        if state == "tailleNon" { p.sim.as_mut().unwrap().sizing = Some((0.0, 0.0)) }
    } else if state != "normal" && state != "partie" {
        situation(p, &state, still);
    } else if state == "normal" && tv && !still {
        p.replies.push((700.0, Reply::Live(Event::Arrival)));
    }
    Ok(())
}

impl Sim {
    /// Les maquettes tirent leurs mesures une fois l'appareil connu.
    fn series_again(&mut self) {
        self.seed = 7;
        self.chain();
        self.series();
    }
}

fn paper((w, h): (f32, f32)) -> Html {
    let f = !english();
    let t = |a: &'static str, b: &'static str| if f { a } else { b };
    let rows: [[&str; 4]; 6] = if f {
        [["Poste", "Prévu", "Dépensé", "Reste"], ["Lumière", "4 200 €", "3 860 €", "340 €"], ["Décor", "2 900 €", "2 150 €", "750 €"], ["Son", "1 800 €", "1 620 €", "180 €"], ["Repas", "1 350 €", "940 €", "410 €"], ["Total", "10 250 €", "8 570 €", "1 680 €"]]
    } else {
        [["Item", "Planned", "Spent", "Left"], ["Lighting", "€4,200", "€3,860", "€340"], ["Set", "€2,900", "€2,150", "€750"], ["Sound", "€1,800", "€1,620", "€180"], ["Meals", "€1,350", "€940", "€410"], ["Total", "€10,250", "€8,570", "€1,680"]]
    };
    let rows: Vec<Html> = rows.iter().enumerate().map(|(i, l)| { let l: Vec<Html> = l.iter().map(|x| if i == 0 { html!("<th>{}</th>", x) } else { html!("<td>{}</td>", x) }).collect(); html!("<tr class=\"{}\">{}</tr>", if i == 5 { "so" } else { "" }, l) }).collect();
    let bars: Vec<Html> = [92, 74, 90, 70, 84].iter().map(|h| html!("<i style=\"height:{}%\"></i>", h)).collect();
    let z = (w / 1280.0).max(h / 800.0);
    html!(
        "<div class=\"sc-vue\"><div class=\"sc-pc\" style=\"transform:scale({}) translate(-50%,-50%)\"><div class=\"sc-doc\"><header><b>{}</b><span>{}</span><span>{}</span><span>{}</span></header><article><h1>{}</h1><p>{}</p><h2>{}</h2><ul><li>{}</li><li>{}</li><li>{}</li></ul><h2>{}</h2><ul><li>{}</li><li>{}</li></ul><h2>{}</h2><p>{}</p></article></div><div class=\"sc-tab\"><header><b>Budget</b><span>{}</span><span>{}</span></header><table>{}</table><div class=\"ch\">{}</div></div><div class=\"sc-bar\"><i></i><i></i><i></i><i></i><span>18:24</span></div></div></div>",
        z,
        t("Tournage du 14 janvier", "Shoot on 14 January"),
        t("Fichier", "File"),
        t("Édition", "Edit"),
        t("Affichage", "View"),
        t("Tournage du 14 janvier", "Shoot on 14 January"),
        t("Rendez-vous à 8 h au studio. Le camion de lumière arrive une demi-heure plus tôt, prévoir quelqu’un pour ouvrir le portail.", "Meet at 8:00 at the studio. The lighting van arrives half an hour earlier, someone should be there to open the gate."),
        t("Matin", "Morning"),
        t("Installation du décor, puis essais de lumière", "Build the set, then lighting tests"),
        t("Premier plan à 10 h, face à la fenêtre", "First shot at 10:00, facing the window"),
        t("Son direct : couper la ventilation", "Live sound: turn off the ventilation"),
        t("Après-midi", "Afternoon"),
        t("Plans de détail sur la maquette", "Close-ups of the model"),
        t("Montage d’un premier bout à bout le soir", "First rough cut in the evening"),
        t("À ne pas oublier", "Do not forget"),
        t("Les deux cartes mémoire de secours sont dans la mallette grise. Copier les fichiers sur le poste de montage avant de partir.", "Both spare memory cards are in the grey case. Copy the files to the editing workstation before leaving."),
        t("Données", "Data"),
        t("Formules", "Formulas"),
        rows,
        bars
    )
}

/// Trois écrans : deux montrent l'ordinateur, le troisième n'a pas pu être créé.
fn screens(_: &Value) -> Html {
    let one = |i: usize, src: &str, more: Option<Html>| html!("<div class=\"sc-e e{}\"><div class=\"sc-vue {}\"><img src=\"{}\"></img></div>{}</div>", i, if more.is_none() { "la" } else { "" }, src, more);
    html!("<div class=\"sc-3\">{}{}{}</div>", one(0, "img/pro.webp", None), one(1, "img/pro2.webp", None), one(2, "img/jeu.webp", Some(html!("<p class=\"sc-n\">{}</p>", tx("session.display.theComputerCouldNotCreate")))))
}

fn update(p: &mut Show) {
    if let Some(s) = &p.sim {
        let v = s.session();
        p.ui.at(p.now);
        p.ui.set_session(v);
    }
}
fn say(p: &mut Show, icon: &'static str, text: String, tone: Tone, ms: f64) {
    p.ui.at(p.now);
    if let Some(b) = &mut p.ui.board { b.toast(Toast { tone, ..note(icon, text) }, ms) }
}
fn open(p: &mut Show, pan: Pan) {
    p.ui.at(p.now);
    if let Some(b) = &mut p.ui.board { b.open(Some(pan)) }
    p.frame(false);
}

/// Les situations de démonstration des maquettes.
fn situation(p: &mut Show, k: &str, still: bool) {
    let now = p.now;
    let later = |p: &mut Show, ms: f64, e: Event| p.replies.push((now + ms, Reply::Live(e)));
    let Some(s) = &mut p.sim else { return };
    let mut series = true;
    match k {
        "invite" => { (s.s.role, s.s.recording) = (Role::Guest(Right::Watch), Some(134)); if !still { later(p, 7000.0, Event::Play) } }
        "ami" => s.s.role = Role::Friend,
        "relais" => (s.s.relay, s.s.away, s.s.direct_works) = (true, true, false),
        "enregistrement" => s.s.recording = Some(134),
        "directe" => { (s.s.away, s.s.relay) = (true, !still); if !still { later(p, 4200.0, Event::Path) } }
        "faible" => s.s.link = Link::Weak,
        "reprise" => { s.s.link = Link::Lost; s.s.outage = Some(6); s.s.question = Some(Modal::Lost(3)); if !still { later(p, 1000.0, Event::Count(3)) } }
        "autre" => (s.s.link, s.s.question) = (Link::Lost, Some(Modal::Elsewhere)),
        "absent" | "absentInv" | "absentRec" => {
            series = false;
            if k == "absentInv" { (s.s.role, s.s.relay) = (Role::Guest(Right::Play), true) }
            if k == "absentRec" { s.s.recording = Some(2710) }
            s.s.question = Some(Modal::Still(Still { minutes: 30, left: if still { 74 } else { 120 }, of: 120, said: None }));
        }
        "agrandir" | "agrandirNon" => {
            (s.s.image.definition, s.s.image.custom) = (2, 2);
            s.series();
            if k == "agrandirNon" && !still { later(p, 1600.0, Event::Darken); return update(p) }
            if k == "agrandirNon" { (s.s.image.upscale, s.s.image.upscale_failed) = (false, true) }
            update(p);
            open(p, Pan::Image);
            if let Some(b) = &mut p.ui.board { b.reveal("[data-v=agr]", ".ks-l") }
            return p.redraw();
        }
        "ecran" | "suite" => {
            let sub = if k == "ecran" { Sub::Display } else { Sub::Continue };
            open(p, Pan::Computer);
            if still { p.ui.at(now); if let Some(b) = &mut p.ui.board { b.panel(Pan::Computer, true, Some(sub)) } p.frame(false); } else { later(p, 500.0, Event::Page(sub)) }
            return;
        }
        "micro" => { (s.s.sound.mic_refused, s.s.sound.camera_refused) = (Some(txv("session.refus.hasNoVirtualMicrophoneSee", &[("n", &s.s.name)])), Some(txv("session.refus.sVirtualCameraIsntInstalled", &[("n", &s.s.name)]))); update(p); return open(p, Pan::Sound) }
        "acces" => { s.s.sound.mic_refused = Some(tx("session.refus.kybernowLinkCantAccessThe").into()); update(p); return say(p, "microno", tx("session.refus.kybernowLinkCantAccessThe").into(), Tone::Warning, 1e8) }
        "hdr" => return say(p, "image", tx("session.refus.theComputerCouldntSwitchTo").into(), Tone::Warning, 9000.0),
        "pads" => { (s.s.controls.pads_refused, s.s.pad) = (true, true); update(p); return say(p, "pad", tx("session.controllers.controllersUnavailableOnThisComputer").into(), Tone::Warning, 9000.0) }
        "mac" => { s.s.controls.mac = true; update(p); return open(p, Pan::Controls) }
        "quatre" => { s.others(&[("studio", true, true), ("montage", true, true), ("attic", true, true), ("station", true, false), ("accueil", false, false)]); update(p); return open(p, Pan::Computer) }
        "manette" => {
            s.s.pad = true;
            update(p);
            open(p, Pan::Controls);
            if let Some(b) = &mut p.ui.board { b.at(now); b.act("manOuv", "1", None) }
            return p.redraw();
        }
        "partieC" => { if let Some(c) = &mut s.s.console { c.pad = true } update(p); return open(p, Pan::Controls) }
        "partieT" => { p.ui.at(now); if let Some(b) = &mut p.ui.board { b.toast(Toast { place: "pied", ..note("clavier", tx("session.playstation.typeYourTextReturnTo").into()) }, 1e8) } return }
        "partieM" => { s.s.wall = true; return update(p) }
        "partieF" => { (s.s.link, s.s.question) = (Link::Lost, Some(Modal::ConsoleStopped)); return update(p) }
        _ => {}
    }
    if series && let Some(s) = &mut p.sim { s.series() }
    update(p);
    p.ui.at(now);
    let Some(b) = &mut p.ui.board else { return };
    match k { "invite" | "relais" => b.arrival(None), "directe" if !still => b.arrival(None), "faible" if still => { b.weak(); b.stay() } _ => {} }
}

/// L'heure d'une réponse est venue.
pub fn happen(p: &mut Show, e: Event) {
    let now = p.now;
    let later = |p: &mut Show, ms: f64, e: Event| p.replies.push((now + ms, Reply::Live(e)));
    p.ui.at(now);
    let Some(s) = &mut p.sim else { return };
    match e {
        Event::Tick(at) => { s.tick(); p.replies.push((at + 1000.0, Reply::Live(Event::Tick(at + 1000.0)))) }
        Event::Arrival => { if let Some(b) = &mut p.ui.board { b.arrival(None) } return }
        Event::Menu => { if let Some(b) = &mut p.ui.board { b.open(None) } return }
        Event::Request => if !s.s.share.code.is_empty() && s.s.share.guests.is_empty() { s.s.share.request = Some(("Nadia".into(), tx("session.share.iphoneOrIpadAwayFrom").into())) },
        Event::Display => if let Some(a) = &mut s.s.computer.added { a.1 = false },
        Event::Gone => {
            let Some(to) = s.s.computer.going.take() else { return };
            if let Some(w) = s.sizing.take() { s.s.computer.elsewhere = Some((s.s.computer.windows[w.0 as usize].clone(), to)) } else { (s.s.link, s.s.question) = (Link::Lost, Some(Modal::Continued(to.name))) }
        }
        Event::Awake => s.s.computer.others.iter_mut().for_each(|o| o.waking = false),
        Event::Path => { let on = s.s.direct && s.s.direct_works; if s.s.relay == on { s.s.relay = !on; s.series() } }
        Event::Darken => (s.s.image.upscale, s.s.image.upscale_failed) = (false, true),
        Event::Restarted => {
            if s.s.image.restarting == Restart::Asked { s.s.image.restarting = Restart::Now; later(p, 850.0, Event::Restarted) } else { s.s.image.restarting = Restart::No; s.series() }
        }
        Event::Count(n) => {
            let n = n - 1;
            if n < -1 { (s.s.link, s.s.question) = (Link::Ok, None); s.series() } else { s.s.question = Some(Modal::Lost(n.max(0) as u32)); later(p, 1000.0, Event::Count(n)) }
        }
        Event::Play => s.s.role = Role::Guest(Right::Play),
        Event::Page(sub) => { if let Some(b) = &mut p.ui.board { b.panel(Pan::Computer, true, Some(sub)) } return }
        Event::Sizing => { let (w, h) = p.ui.size; p.ui.under = html!("<div class=\"sc-fen\" style=\"position:absolute;inset:0;width:auto;height:auto;border-radius:0;box-shadow:none\"><div class=\"sc-vue fige\"><img src=\"img/jeu.webp\" style=\"width:853px;height:533px;transform:scale({},{})\"></img></div></div>", w / 853.0, h / 533.0); if let Some(b) = &mut p.ui.board { b.resizing(Some((w as u32 * 2, h as u32 * 2))) } later(p, 900.0, Event::Sized); return }
        Event::Sized => {
            // Un jeu change de définition : la question est posée. Au bureau, l'écran suit tout de suite.
            if let Some(b) = &mut p.ui.board { b.ask_size() }
            return;
        }
    }
    update(p);
}

/// Ce que ferait l'app, aux délais des maquettes.
pub fn obey(p: &mut Show, c: Command) {
    let now = p.now;
    let later = |p: &mut Show, ms: f64, e: Event| p.replies.push((now + ms, Reply::Live(e)));
    let Some(b) = &p.ui.board else { return };
    let seen = b.session.clone();
    let Some(s) = &mut p.sim else { return };
    let (still, pyro) = (s.still, s.code() == Codec::PyroWave);
    // Les choix simples sont déjà dans la session que l'écran montre.
    let kept = std::mem::replace(&mut s.s, seen);
    s.s.image.restarting = kept.image.restarting;
    match &c {
        Command::Profile(n) => (s.profile, s.format, s.colours, s.bitrate, s.light) = (*n, None, None, 0, false),
        Command::BackToProfile => (s.format, s.colours, s.bitrate) = (None, None, 0),
        Command::Format(f) => { s.format = *f; if pyro && s.code() != Codec::PyroWave && s.bitrate > 80 { s.bitrate = 80 } }
        Command::Colours(n) => s.colours = (*n != s.base().1).then_some(*n),
        Command::Bitrate(n) => s.bitrate = *n,
        Command::Definition(_) | Command::Rate(_) => s.light = false,
        Command::Lighten => (s.light, s.s.link) = (true, Link::Ok),
        Command::ShareCode => {
            s.s.share.code = if s.s.share.code.is_empty() { p.data["codes"]["partage"].as_str().unwrap_or("").replace(' ', "\u{a0}") } else { "719\u{a0}046".into() };
            s.s.share.qr = super::parcours::sample();
            if !still { later(p, 3600.0, Event::Request) }
        }
        Command::Admit(true) => s.s.share.guests.push(Guest { name: "Nadia".into(), about: tx("session.share.iphoneOrIpadAwayFromHome").into(), ..Guest::default() }),
        Command::LendCode { .. } => (s.s.share.lend_code, s.s.share.lend_qr) = ("864\u{a0}207".into(), super::parcours::sample()),
        Command::AddDisplay(_) if !still => later(p, 3200.0, Event::Display),
        Command::Continue { window, .. } if !still => { s.sizing = window.map(|w| (w as f32, 0.0)); later(p, 3200.0, Event::Gone) }
        Command::OpenComputer(id) => s.s.computer.others.iter_mut().filter(|o| o.id == *id).for_each(|o| o.open = true),
        Command::WakeComputer(_) => later(p, 5000.0, Event::Awake),
        Command::Direct(_) => later(p, 700.0, Event::Path),
        Command::Retry => { (s.s.link, s.s.question, s.s.outage) = (Link::Ok, None, Some(4)); s.series() }
        Command::TakeOver => (s.s.link, s.s.question) = (Link::Ok, None),
        Command::Stay => s.s.question = None,
        Command::MatchWindow(yes) => {
            let size = p.ui.size;
            let refused = p.refuses_size;
            let Some(s) = &mut p.sim else { return };
            if *yes && !refused { s.window = Some((size.0 as u32 * 2, size.1 as u32 * 2)) }
            let class = if *yes && !refused { "" } else { "bandes" };
            p.ui.under = html!("<div class=\"sc-fen\" style=\"position:absolute;inset:0;width:auto;height:auto;border-radius:0;box-shadow:none\">{}</div>", picture("img/jeu.webp", class));
            let text = txv("session.taille.theComputerCouldntUseThis", &[("n", "1708\u{a0}×\u{a0}1068")]);
            if let Some(b) = &mut p.ui.board { b.resizing(None) }
            if *yes && refused { say(p, "image", text, Tone::Warning, 6000.0) }
        }
        _ => {}
    }
    if c.restarts() && let Some(s) = &mut p.sim && s.s.console.is_none() {
        s.s.image.restarting = Restart::Asked;
        p.replies.retain(|r| !matches!(r.1, Reply::Live(Event::Restarted)));
        later(p, 900.0, Event::Restarted);
    }
    update(p);
}

/// Un geste écrit pour les maquettes : `js:Session.active.…`, ou un élément cliqué ou défilé par le code.
pub fn script(p: &mut Show, v: &str) -> Result<(), String> {
    let s = v.replace("document.querySelector('.scene.on .ks')&&", "").replace("Session.active.", "S.").replace("Session.active?.", "S.");
    p.ui.at(p.now);
    for one in s.split(';').filter(|x| !x.is_empty()) {
        let arg = one.split('\'').nth(1).unwrap_or("").to_string();
        if one.contains(".scrollTop=") {
            let y: f32 = one.rsplit("scrollTop=").next().and_then(|v| v.trim_end_matches(')').parse().ok()).unwrap_or(0.0);
            for n in p.win.all(".ks-corps", 0) { let z = p.win.room(n); p.win.scroll_to(n, (0.0, y.min(z)), None); }
        } else if one.contains("document.querySelector") {
            // Le code clique sans pointeur : le foyer ne bouge pas.
            let q = one.split("querySelector").nth(1).and_then(|q| q.split_once(['\'', '`'])).map(|q| q.1).and_then(|q| q.rsplit_once('\'')).map_or("", |q| q.0).replace(".scene.on ", "");
            pushed(p, &q, false)?;
        } else if one == "b.click()" {
        } else if one == "S.dessine()" {
        } else if let Some((k, v)) = one.strip_prefix("S.etat.").and_then(|x| x.split_once('=')) {
            let Some(s) = &mut p.sim else { return Err("sans session".into()) };
            match k { "format" => s.format = Codec::of(v.trim_matches('\'')), "muet" => s.s.sound.muted = v == "true", "debit" => s.bitrate = v.parse().unwrap_or(0), "adapt" => s.s.image.adaptive = v == "true", "manette" => s.s.pad = v == "true", _ => return Err(format!("état inconnu : {k}")) }
            // Une partie du choix vit dans ce que l'écran montre déjà.
            update(p);
        } else {
            let Some(b) = &mut p.ui.board else { return Err("sans session".into()) };
            match one.trim_start_matches("S.").split('(').next().unwrap_or("") {
                "ouvrir" => b.open(None),
                "fermer" => b.close(),
                "arrivee" => b.arrival(None),
                "panneau" => if let Some(q) = Pan::of(&arg) { b.panel(q, true, None) },
                "modal" => { b.shortcut('/'); }
                "situation" => situation(p, &arg, true),
                _ => return Err(format!("geste inconnu : {one}")),
            }
        }
        p.frame(false);
        p.redraw();
    }
    Ok(())
}

/// Un élément choisi par le code des maquettes : visible, cliqué, sans prendre le foyer.
pub fn press(p: &mut Show, q: &str) -> Result<(), String> {
    pushed(p, q, true)
}
fn pushed(p: &mut Show, q: &str, reveal: bool) -> Result<(), String> {
    let n = p.win.all(q, 0).into_iter().find(|n| p.win.laid(*n).is_some_and(|r| r[2] > 0.0)).unwrap_or(NONE);
    if n == NONE { return Err(format!("rien à choisir : {q}")) }
    if reveal { p.win.reveal(n, 0.0, 0.0, None); }
    p.ui.at(p.now);
    if let Some(b) = &mut p.ui.board { b.press(n, p.win) }
    p.frame(false);
    p.redraw();
    Ok(())
}

/// Le bouton flottant, choisi dans le catalogue.
pub fn floating(e: &Value) -> bool {
    e["choix"]["menu"] == "bouton"
}

