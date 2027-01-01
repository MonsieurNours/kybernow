//! Les commandes en session : une barre au pointeur (ou un bouton flottant et sa colonne), une barre de salon à la manette.
//! Même logique, mêmes mots, même ordre partout : l'ordinateur et l'état, puis Image, Son, Commandes, Partager, puis partir
//! (`docs/refonte-0.90/SESSION.md`, `cristal/session.js`).
//!
//! [`Session`] dit tout ce que l'app sait, valeurs déjà calculées ; [`View`] dit ce qui est ouvert. Tout fermé, l'écran ne
//! contient rien, sauf ce que la personne a demandé à garder et les témoins (enregistrement, micro, caméra).

pub mod avis;
pub mod barre;
pub mod console;
pub mod donnees;
pub mod ordi;
pub mod panneaux;

pub use avis::{Modal, Reply, Said, Still, Toast, Tone, allowed};
pub use donnees::*;
pub use panneaux::{KEYS, MAC_KEYS, bitrate_at, bitrate_of};

use super::Place;
use crate::cristal::Html;
use crate::html;
use crate::textes::{tx, txv};
use serde_json::Value;

/// Les panneaux, dans l'ordre de la barre : d'un panneau à l'autre, le contenu entre du côté du bouton choisi.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Pan {
    Computer,
    Stats,
    Image,
    Sound,
    Controls,
    Share,
    Leave,
}

impl Pan {
    pub const ALL: [Pan; 7] = [Pan::Computer, Pan::Stats, Pan::Image, Pan::Sound, Pan::Controls, Pan::Share, Pan::Leave];
    pub fn name(self) -> &'static str {
        match self {
            Pan::Computer => "ordi",
            Pan::Stats => "stats",
            Pan::Image => "image",
            Pan::Sound => "son",
            Pan::Controls => "commandes",
            Pan::Share => "partage",
            Pan::Leave => "fin",
        }
    }
    pub fn of(n: &str) -> Option<Pan> {
        Pan::ALL.into_iter().find(|p| p.name() == n)
    }
}

/// Les pages du panneau de l'ordinateur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sub {
    /// Un autre appareil devient un écran.
    Display,
    /// Continuer sur un autre appareil.
    Continue,
}

/// Les onglets de « Partager ».
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Tab {
    #[default]
    Share,
    Lend,
    Record,
}

/// Comment la barre tient dans une fenêtre étroite : les états se retirent d'abord, jamais les commandes.
pub const TIGHT: [&str; 4] = ["", "serre1", "serre1 serre", "serre1 serre serre2"];
pub const TIGHT_TV: [&str; 3] = ["", "tv1", "tv1 tv2"];

/// Une surface qui naît ou qui part.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Move {
    pub since: f64,
    pub closing: bool,
}

/// Le contenu d'une surface vient d'en remplacer un autre.
#[derive(Clone, Debug, PartialEq)]
pub struct Swap {
    pub since: f64,
    pub back: bool,
    /// Ce qui s'efface.
    pub old: Html,
}

/// Ce qui est ouvert, et où.
#[derive(Clone, Debug)]
pub struct View {
    pub place: Place,
    /// La taille de l'image, en points.
    pub size: (f32, f32),
    pub open: bool,
    /// La barre est dessinée : ouverte, ou en train de partir.
    pub bar: Option<Move>,
    pub pan: Option<Pan>,
    /// Le panneau dessiné, même en train de partir.
    pub panel: Option<(Pan, Option<Sub>, Move)>,
    pub sub: Option<Sub>,
    pub swap: Option<Swap>,
    pub tab: Tab,
    /// Les pages d'un onglet, ou d'une demande, entrent à leur tour.
    pub page: Option<Swap>,
    pub tight: usize,
    /// Les places de la colonne et du panneau, en points : gauche, haut.
    pub column_at: (f32, f32),
    pub panel_at: Option<(f32, Option<f32>)>,
    /// Le panneau a le foyer (télé) : la légende dit autre chose.
    pub inside: bool,
    /// La manette dont le détail est déplié (1, 2…).
    pub pad: usize,
    /// Prêter : durée, compte Steam.
    pub duration: usize,
    pub steam: usize,
    /// Continuer : toute la session, ou une fenêtre ; laquelle.
    pub one_window: bool,
    pub window: usize,
    pub toast: Option<Toast>,
    pub modal: Option<(Modal, Move)>,
    /// Le bouton flottant : au repos, tenu ; sa place en points.
    pub button: ButtonLook,
    pub button_at: (f32, f32),
    /// Le repère du bord haut, quand le pointeur s'en approche.
    pub edge: bool,
    /// Les touches de la combinaison déjà enfoncées.
    pub combo: [bool; 4],
    /// Le point de la courbe sous le pointeur : laquelle, quelle mesure.
    pub probe: Option<(bool, usize)>,
    /// Les raccourcis, à la télé : la première colonne en porte deux rubriques.
    pub first_long: bool,
    /// La fenêtre change de taille : la nouvelle, en pixels, se lit en bas.
    pub sizing: Option<(u32, u32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ButtonLook {
    #[default]
    Awake,
    Resting,
    Held,
}

impl View {
    pub fn new(place: Place, size: (f32, f32)) -> View {
        View {
            place,
            size,
            open: false,
            bar: None,
            pan: None,
            panel: None,
            sub: None,
            swap: None,
            tab: Tab::Share,
            page: None,
            tight: 0,
            column_at: (68.0, 12.0),
            panel_at: None,
            inside: false,
            pad: 0,
            duration: 1,
            steam: 0,
            one_window: false,
            window: 0,
            toast: None,
            modal: None,
            button: ButtonLook::Awake,
            button_at: (12.0, 12.0),
            edge: false,
            combo: [false; 4],
            probe: None,
            first_long: false,
            sizing: None,
        }
    }
    pub fn tv(&self) -> bool {
        self.place != Place::Desk
    }
    /// Les panneaux tiennent sur une colonne.
    pub fn narrow(&self) -> bool {
        self.tv() || self.size.0 < 1060.0
    }
}

// MARK: Morceaux

pub(super) fn ic(name: &str) -> Html {
    ic_c(name, "")
}
/// Les dessins de la session portent leurs propres noms (`brand/v3/source/traces.json`, `pictosSession`).
pub(super) fn ic_c(name: &str, class: &str) -> Html {
    let t: &Value = super::traces();
    let d = t["pictosSession"][name].as_str().and_then(|n| t["pictos"]["traces"][n].as_str()).unwrap_or("");
    html!("<svg class=\"ks-ic {} ki-{}\" viewBox=\"0 0 24 24\"><path d=\"{}\"></path></svg>", class, name, d)
}

/// Un choix parmi plusieurs : `key` et la valeur forment ce qui est demandé (`regle`, `format:av1`). `off` : pourquoi une
/// valeur ne se choisit pas ; elle reste lisible, barrée.
pub(super) fn seg(key: &str, name: &str, values: &[(String, String)], on: &str, off: &[(String, String)], tv: bool) -> Html {
    let b: Vec<Html> = values
        .iter()
        .map(|(v, t)| {
            let sel = v == on;
            let non = off.iter().find(|o| o.0 == *v).map(|o| o.1.as_str());
            html!(
                "<button role=\"radio\" data-a=\"regle\" data-v=\"{}:{}\" aria-checked=\"{}\"{} tabindex=\"{}\">{}</button>",
                key,
                v,
                sel,
                non.map(|n| html!(" aria-disabled=\"true\" data-non=\"{}\"", n)),
                if sel || tv { "0" } else { "-1" },
                t
            )
        })
        .collect();
    html!("<div class=\"ks-seg m-groupe {}\" role=\"radiogroup\" aria-label=\"{}\">{}{}</div>", if values.iter().any(|v| v.0 == on) { "" } else { "sans" }, name, super::repere(), b)
}
/// Le même, dont les valeurs sont leur rang.
pub(super) fn segn(key: &str, name: &str, values: &[&str], on: usize, tv: bool) -> Html {
    let v: Vec<(String, String)> = values.iter().enumerate().map(|(i, t)| (i.to_string(), t.to_string())).collect();
    seg(key, name, &v, &on.to_string(), &[], tv)
}

pub(super) fn li(title: &str, help: &str, control: Option<Html>, class: &str) -> Html {
    html!(
        "<div class=\"ks-l {}\" data-k=\"{}\"><div><b>{}</b>{}</div>{}</div>",
        class,
        title,
        keys(title),
        (!help.is_empty()).then(|| html!("<p>{}</p>", keys(help))),
        control.map(|c| html!("<div class=\"ks-c\">{}</div>", c))
    )
}
/// Un interrupteur et sa ligne. `non` : pourquoi il ne peut pas s'allumer.
pub(super) fn lsw(key: &str, on: bool, title: &str, help: &str, non: Option<&str>) -> Html {
    lsw_c(key, on, title, help, non, "")
}
pub(super) fn lsw_c(key: &str, on: bool, title: &str, help: &str, non: Option<&str>, class: &str) -> Html {
    let sw = html!("<button class=\"ks-sw\" role=\"switch\" aria-checked=\"{}\" aria-label=\"{}\" data-a=\"bascule\" data-v=\"{}\"{}><i></i></button>", on, title, key, non.map(|n| html!(" aria-disabled=\"true\" data-non=\"{}\"", n)));
    li(title, non.unwrap_or(help), Some(sw), &format!("sw{}{}", if non.is_some() { " non" } else { "" }, class))
}
pub(super) fn btn(text: &str, act: &str, class: &str, icon: &str, value: &str) -> Html {
    html!("<button class=\"ks-bt {}\" data-a=\"{}\" data-v=\"{}\">{}<span>{}</span></button>", class, act, value, (!icon.is_empty()).then(|| ic(icon)), text)
}
/// L'en-tête d'un panneau : retour d'une page, titre, une commande, fermer.
pub(super) fn head(v: &View, title: &str, more: Option<Html>, under: Option<Html>) -> Html {
    let tv = v.tv();
    html!(
        "<header class=\"ks-tete\">{}{}{}{}</header>",
        (v.panel.is_some_and(|p| p.1.is_some()) && !tv).then(|| html!("<button class=\"ks-x\" data-a=\"retour\" aria-label=\"{}\">{}</button>", tx("session.common.back"), ic("retour"))),
        match under { Some(u) => html!("<div class=\"ks-ts\"><h2>{}</h2>{}</div>", title, u), None => html!("<h2>{}</h2>", title) },
        more,
        (!tv).then(|| html!("<button class=\"ks-x\" data-a=\"fermerPan\" aria-label=\"{}\">{}</button>", tx("session.common.close"), ic("non")))
    )
}
/// Les signes des touches que la charte n'a pas, et que toutes les machines n'ont pas : dessinés, à la taille du texte. Leur
/// largeur, le vide de chaque côté et leur tracé, en centièmes de la taille.
const SIGNS: [(char, u32, &str); 6] = [
    ('⊞', 73, "M10 12h56v56h-56zM38 12v56M10 40h56"),
    ('⌘', 93, "M31 27V18a10 10 0 1 0-10 10H71a10 10 0 1 0-10-10V62a10 10 0 1 0 10-10H21a10 10 0 1 0 10 10z"),
    ('⇧', 107, "M53 6L92 42H72V70H34V42H14z"),
    ('⌥', 97, "M10 18H31L53 66H76M52 18H76"),
    ('⌃', 89, "M20 40L43 16L66 40"),
    ('⇥', 94, "M8 40H72M52 20L73 40L52 60M84 18V62"),
];
/// Un nom de touche : ses signes sont dessinés.
pub(super) fn keys(t: &str) -> Html {
    let mut o = String::new();
    for c in t.chars() {
        match SIGNS.iter().find(|s| s.0 == c) {
            Some((_, w, d)) => o += &html!("<svg class=\"ks-sg\" viewBox=\"0 0 {} 80\" style=\"width:{}em\"><path d=\"{}\"></path></svg>", w, *w as f32 / 100.0, d).0,
            None => o += &html!("{}", c).0,
        }
    }
    Html(o)
}
/// Un détail qui se déplie.
pub(super) fn fold(key: &str, h: Html) -> Html {
    html!("<div class=\"pl\" data-k=\"{}\">{}</div>", key, h)
}
/// Un curseur, ou à la télé deux boutons ; `step` : leur pas, `act` : leur commande.
pub(super) struct Slide<'a> {
    pub key: &'a str,
    pub name: &'a str,
    /// Le plus grand, le pas, la valeur du curseur.
    pub max: u32,
    pub step: u32,
    pub at: u32,
    pub said: String,
    /// À la télé : la commande, la valeur de moins et de plus, et leurs noms.
    pub less: (&'a str, String, String),
    pub more: (&'a str, String, String),
}
pub(super) fn slide(s: &Slide, tv: bool) -> Html {
    let one = |b: &(&str, String, String), sign: &str| html!("<button class=\"ks-pm\" data-a=\"{}\" data-v=\"{}\" aria-label=\"{}\">{}</button>", b.0, b.1, b.2, sign);
    let out = html!("<output class=\"ks-m\">{}</output>", s.said);
    if tv { return html!("{}{}{}", one(&s.less, "−"), out, one(&s.more, "+")) }
    html!(
        "<input type=\"range\" role=\"slider\" data-r=\"{}\" min=\"0\" max=\"{}\" step=\"{}\" value=\"{}\" data-valeur=\"{}\" aria-label=\"{}\" aria-valuetext=\"{}\" style=\"--p:{}%\">{}",
        s.key,
        s.max,
        s.step,
        s.at,
        s.at,
        s.name,
        s.said,
        s.at as f32 * 100.0 / s.max as f32,
        out
    )
}

pub(super) fn effect(key: &str, icon: &str) -> Html {
    html!("<h3 class=\"ks-effet\" data-k=\"{}\">{}{}</h3>", key, ic(icon), tx(key))
}

/// Le fantôme d'une page qui part, à poser dans la surface qui l'a remplacée.
pub(super) fn ghost(s: &Option<Swap>) -> Option<Html> {
    s.as_ref().filter(|s| !s.old.is_empty()).map(|s| html!("<div class=\"m-fantome\" data-mouv=\"fantome\" data-t=\"{}\" data-sens=\"{}\">{}</div>", s.since, if s.back { "-1" } else { "1" }, s.old))
}
pub(super) fn passing(s: &Option<Swap>, items: &str) -> Option<Html> {
    s.as_ref().map(|s| html!(" data-mouv=\"passe\" data-t=\"{}\" data-sens=\"{}\" data-items=\"{}\"", s.since, if s.back { "-1" } else { "1" }, items))
}

/// Un pourcentage, un pas plus loin (`"-5"`, `"10"`).
pub fn percent_of(v: u32, step: &str) -> u32 {
    (v as i32 + step.parse::<i32>().unwrap_or(0)).clamp(0, 100) as u32
}
/// « 9,4 » ou « 9.4 »
pub fn number(v: f64, digits: usize) -> String {
    crate::i18n::decimal(v, digits)
}
/// « 02:14 »
pub fn clock(s: u32) -> String {
    format!("{:02}:{:02}", s / 60, s % 60)
}
pub fn size_text(w: u32, h: u32) -> String {
    format!("{w}\u{a0}×\u{a0}{h}")
}
pub(super) fn n(key: &str, v: impl std::fmt::Display) -> String {
    txv(key, &[("n", &v.to_string())])
}
pub(super) fn ms(v: f64) -> String {
    n("session.common.ms", number(v, 1))
}
pub(super) fn mbit(v: impl std::fmt::Display) -> String {
    n("session.common.mbitS", v)
}
pub(super) fn percent(v: u32) -> String {
    n("session.common.pct", v)
}

/// La combinaison de la manette, dessinée : chaque touche se remplit pendant l'appui.
pub fn combo(console: bool, on: [bool; 4]) -> Html {
    let l = if console { ["L1", "R1", "Options", "Create"] } else { ["L1", "R1", "Start", "Select"] };
    let k: Vec<Html> = l.iter().enumerate().map(|(i, x)| html!("{}<i class=\"c{} {}\" data-k=\"{}\">{}</i>", (i > 0).then(|| Html("<u>+</u>".into())), i, if on[i] { "presse" } else { "" }, x, x)).collect();
    html!("<span class=\"ks-combo\" role=\"img\" aria-label=\"{}\">{}</span>", l.join(" + "), k)
}
/// Un texte qui montre la combinaison à la place de `{c}`.
pub(super) fn with_combo(key: &str, console: bool, on: [bool; 4]) -> Html {
    let t = tx(key);
    match t.split_once("{c}") { Some((a, b)) => html!("{}{}{}", a, combo(console, on), b), None => html!("{}", t) }
}

// MARK: L'ensemble

/// Toutes les commandes, au-dessus de l'image.
pub fn session(s: &Session, v: &View) -> Html {
    let tv = v.tv();
    let floating = !tv && s.floating;
    let weak = match s.link { Link::Ok => "ok", Link::Weak => "faible", Link::Lost => "coupe" };
    let button = floating.then(|| barre::button(s, v));
    // Le repère du bord n'existe que près du pointeur : loin de lui, rien n'est posé sur l'image.
    let edge = (!tv && !floating && (v.edge || v.bar.is_some() || v.toast.is_some())).then(|| html!("<button class=\"ks-fente\" data-a=\"ouvrir\" aria-label=\"{}\" tabindex=\"-1\"><i></i></button>", tx("session.common.openTheSessionBar")));
    let veil = (v.open && (v.pan.is_some() || floating) && !tv).then(|| Html("<div class=\"ks-fond\" data-a=\"fermer\"></div>".into()));
    let wall = s.wall.then(|| html!("<div class=\"ks-mur\"><p>{}{}</p></div>", ic("oeil"), tx("session.playstation.theConsoleCantStreamWhat")));
    let bar = v.bar.map(|m| barre::bar(s, v, m));
    let panel = v.panel.map(|p| panel(s, v, p));
    html!(
        "<div class=\"ks nuit {} {} {}\" data-app=\"{}\" data-teinte=\"{}\" data-lien=\"{}\">{}{}{}{}{}{}{}{}{}{}{}{}{}</div>",
        if s.glass { "" } else { "sans-verre" },
        if v.edge && !v.open { "bouge" } else { "" },
        if s.image.restarting == Restart::Now { "relance" } else { "" },
        if tv { "tele" } else { "bureau" },
        s.tint.name(),
        weak,
        (s.link == Link::Lost || s.image.restarting == Restart::Now || v.modal.is_some()).then(|| Html("<div class=\"ks-coupure\"><i></i></div>".into())),
        veil,
        edge,
        button,
        avis::witnesses(s, v, floating),
        (s.pinned && v.pan != Some(Pan::Stats)).then(|| avis::pin(s)),
        v.toast.as_ref().map(|t| avis::toast(s, v, t)),
        bar,
        panel,
        (tv && v.bar.is_some()).then(|| html!("<p class=\"ks-aidetv\"><span>{}</span><span>{}</span></p>", with_combo(if v.place == Place::Deck { "linkos.docking.closeTheMenu" } else if v.inside { "session.tv.backPreviousLevelBackTo" } else { "session.tv.backOrCloseTheMenu" }, s.console.is_some(), v.combo), tx("session.tv.whileTheMenuIsOpen"))),
        wall,
        v.sizing.map(|(w, h)| html!("<span class=\"sc-dim\">{}</span>", size_text(w, h))),
        v.modal.as_ref().map(|m| avis::modal(s, v, m))
    )
}

const ITEMS: &str = ".ks-tete>*,.ks-corps:not(.deux)>*,.ks-corps.deux>*>*";

fn panel(s: &Session, v: &View, (pan, sub, m): (Pan, Option<Sub>, Move)) -> Html {
    let body = body(s, v, pan, sub);
    let wide = s.console.is_none() && (pan == Pan::Image && s.role == Role::Host && !v.narrow() || matches!(pan, Pan::Stats | Pan::Controls));
    let at = v.panel_at.map(|(x, y)| format!("left:{x}px;{}", y.map_or(String::new(), |y| format!("top:{y}px")))).unwrap_or_default();
    let co = if v.tv() { 0 } else { 16 };
    let motion = if v.swap.is_some() && !m.closing { passing(&v.swap, ITEMS).unwrap() } else { html!(" data-mouv=\"{}\" data-t=\"{}\" data-de=\"a=pan|{}\" data-co=\"{}\" data-items=\"{}\"", if m.closing { "ferme" } else { "ouvre" }, m.since, pan.name(), co, ITEMS) };
    html!(
        "<section class=\"ks-pan {}\" data-p=\"{}\" data-k=\"pan\" style=\"{}\"{}>{}{}{}</section>",
        if wide { "large" } else { "" },
        pan.name(),
        at,
        motion,
        body,
        ghost(&v.swap),
        (!m.closing && v.swap.is_none()).then(|| Html("<i class=\"m-front h\"></i>".into()))
    )
}

/// Le contenu d'un panneau.
pub fn body(s: &Session, v: &View, pan: Pan, sub: Option<Sub>) -> Html {
    match (pan, &s.console) {
        (Pan::Image, Some(c)) => console::image(s, v, c),
        (Pan::Controls, Some(c)) => console::controls(v, c),
        (Pan::Stats, Some(c)) => console::stats(s, v, c),
        (Pan::Image, None) => panneaux::image(s, v),
        (Pan::Sound, _) => panneaux::sound(s, v),
        (Pan::Controls, None) => panneaux::controls(s, v),
        (Pan::Share, _) => panneaux::share(s, v),
        (Pan::Computer, _) => match sub { None => ordi::computer(s, v), Some(Sub::Display) => ordi::display(s, v), Some(Sub::Continue) => ordi::continuing(s, v) },
        (Pan::Stats, None) => ordi::stats(s, v),
        (Pan::Leave, _) => ordi::leave(s, v),
    }
}
