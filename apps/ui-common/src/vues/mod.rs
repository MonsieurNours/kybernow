//! Les écrans de la 0.90, communs aux apps Linux et LG. Chacun est une fonction pure : ce qui se lit, donné par l'app dans
//! une structure, devient un gabarit ([`Html`]) avec les éléments des maquettes. Ce qui se demande est un nom et une valeur
//! (`data-a`, `data-v`), que l'app reçoit ([`Act`]).

pub mod accueil;
pub mod avis;
pub mod boitier;
pub mod consoles;
pub mod consoles_reglages;
pub mod dessin_manette;
pub mod dispo;
pub mod manette;
pub mod manettes;
pub mod parcours;
pub mod pret;
pub mod session;
pub mod reglages;
mod reglages_image;
mod reglages_rubriques;
pub mod reglages_salon;
mod reglages_schemas;
pub mod reglages_tele;

pub use reglages::Image;
pub use reglages_image::{CRISP, Effects, HERE, PLAIN, SOFT, density, first_cut, held_cut, mbps_at, slot_of};

use crate::cristal::Html;
use crate::html;
use crate::textes::{tx, txv};
use serde_json::Value;
use std::sync::OnceLock;

/// Ce qu'un appui demande.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Act {
    pub name: String,
    pub value: String,
}

/// L'appareil sur lequel un écran se montre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Un ordinateur : pointeur et clavier.
    Desk,
    /// Une télé, un salon, un Raspberry Pi : télécommande et manette, 1920 × 1080.
    Tv,
    /// Une console portable : la télé, en 1728 × 1080 réduits.
    Deck,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tint {
    #[default]
    Spectre,
    Glacier,
    /// Réservée aux consoles.
    Rubis,
}

impl Tint {
    pub fn name(self) -> &'static str {
        match self {
            Tint::Spectre => "spectre",
            Tint::Glacier => "glacier",
            Tint::Rubis => "rubis",
        }
    }
}

fn traces() -> &'static Value {
    static T: OnceLock<Value> = OnceLock::new();
    T.get_or_init(|| serde_json::from_str(include_str!("../../../../brand/v3/source/traces.json")).unwrap())
}

/// Pourquoi « Agrandir l'image » est grisé quand elle est en HDR ; « Netteté » n'a alors plus d'objet.
pub fn stretched() -> String {
    crate::i18n::core_text("upscale.hdr", &[])
}

/// Un pictogramme de la charte.
pub fn picto(name: &str) -> Html {
    picto_c(name, "")
}
pub fn picto_c(name: &str, class: &str) -> Html {
    html!("<svg class=\"pic {}\" viewBox=\"0 0 24 24\"><path d=\"{}\"></path></svg>", class, picto_path(name))
}
/// Son tracé seul, pour un dessin.
pub fn picto_path(name: &str) -> &'static str {
    let p = &traces()["pictos"]["traces"];
    p[name].as_str().unwrap_or_else(|| p["plus"].as_str().unwrap())
}

/// Une moitié du symbole en cristal : `h` en haut à gauche, `b` en bas à droite.
pub fn crystal_half(half: &str, tint: Tint) -> Html {
    static F: OnceLock<Value> = OnceLock::new();
    let f = F.get_or_init(|| serde_json::from_str(include_str!("../../styles/facettes.json")).unwrap());
    let mut o = String::new();
    for x in f[half][tint.name()].as_array().or_else(|| f[half]["spectre"].as_array()).into_iter().flatten() {
        let (d, c) = (x[0].as_str().unwrap_or(""), x[1].as_str().unwrap_or(""));
        o += &html!("<path d=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\".15\"></path>", d, c, c).0;
    }
    Html(o)
}

/// Le symbole d'un produit : sa moitié de cristal dit lequel (Link, à droite).
pub fn symbol(product: &str) -> Html {
    symbol_in(product, Tint::Spectre)
}
/// Le même, dans une autre teinte.
pub fn symbol_in(product: &str, tint: Tint) -> Html {
    let (a, b) = symbol_halves(product, tint);
    html!("<svg class=\"sym\" viewBox=\"-1 -1 50 50\">{}{}<path class=\"s-gaine\" d=\"M3.500 44.500L44.500 3.500\"></path><path class=\"s-coeur\" d=\"M3.500 44.500L44.500 3.500\"></path></svg>", a, b)
}
/// Ses deux moitiés, celle du haut et celle du bas.
pub fn symbol_halves(product: &str, tint: Tint) -> (Html, Html) {
    let cut = |half: &str| crystal_half(half, tint);
    let (a, b) = ("M7 0L42.275 0A1.2 1.2 0 0 1 43.123 2.049L2.049 43.123A1.2 1.2 0 0 1 0 42.275L0 7A7 7 0 0 1 7 0Z", "M48 5.725L48 41A7 7 0 0 1 41 48L5.725 48A1.2 1.2 0 0 1 4.877 45.951L45.951 4.877A1.2 1.2 0 0 1 48 5.725Z");
    let flat = |d: &str| html!("<path class=\"s-pla\" d=\"{}\"></path>", d);
    (if matches!(product, "station" | "share") { cut("h") } else { flat(a) }, if matches!(product, "link" | "share") { cut("b") } else { flat(b) })
}
pub fn logo(product: &str) -> Html {
    html!("<span class=\"logo\">{}<span><b>KyberNow</b><em>{}</em></span></span>", symbol(product), product)
}

/// Un bouton. `class` : `pr` principal, `gr` grand, `nu` sans contour, `pt` petit.
pub fn bt(text: &str, act: &str, class: &str, icon: &str) -> Html {
    btv(text, act, "", class, icon)
}
pub fn bt_off(text: &str, act: &str, class: &str, icon: &str, off: bool) -> Html {
    if !off { return bt(text, act, class, icon) }
    html!("<button class=\"bt {}\" data-a=\"{}\" disabled=\"\">{}<span>{}</span></button>", class, act, (!icon.is_empty()).then(|| picto(icon)), text)
}
pub fn btv(text: &str, act: &str, value: &str, class: &str, icon: &str) -> Html {
    html!("<button class=\"bt {}\" data-a=\"{}\" data-v=\"{}\">{}<span>{}</span></button>", class, act, value, (!icon.is_empty()).then(|| picto(icon)), text)
}

/// L'état, en couleur et en forme : `""` en ligne, `veille`, `eteint`, `alerte`.
pub fn voyant(state: &str) -> Html {
    html!("<i class=\"voyant {}\"></i>", state)
}

/// Le bloc d'un ordinateur, en petit.
pub fn petit(t: Tint, on: bool) -> Html {
    html!("<i class=\"pb {}\"></i>", if on { t.name() } else { "eteint" })
}

/// Un choix parmi quelques-uns : `None` quand aucun ne convient (réglages personnalisés).
pub fn choix(name: &str, values: &[&str], on: Option<usize>, act: &str, class: &str) -> Html {
    let b: Vec<Html> = values.iter().enumerate().map(|(i, v)| html!("<button role=\"radio\" aria-checked=\"{}\" data-a=\"{}\" data-v=\"{}\">{}</button>", Some(i) == on, act, i, v)).collect();
    html!("<div class=\"choix {}\" role=\"radiogroup\" aria-label=\"{}\">{}</div>", class, name, b)
}

/// Le repère d'une sélection : la fenêtre le pose sous l'élément choisi du groupe (`m-groupe`), et l'y fait glisser.
pub fn repere() -> Html {
    Html("<i class=\"m-repere\"></i>".into())
}

/// Une condition de gabarit.
pub fn when(on: bool, h: impl FnOnce() -> Html) -> Option<Html> {
    on.then(h)
}

/// La page autour d'un écran : le thème, la scène, la teinte. Les feuilles de style s'appuient sur ces éléments.
pub struct Stage<'a> {
    pub place: Place,
    pub dark: bool,
    pub tint: Tint,
    /// Le bloc est là : l'accueil se lit sur la dernière image. `Some(true)` : il s'ouvre, l'interface s'efface.
    pub block: Option<bool>,
    pub scene: &'a str,
    pub body: Html,
    /// Un parcours : les classes de sa scène.
    pub journey: Option<String>,
    /// La légende des boutons est en bas : le reste lui laisse la place.
    pub legend: bool,
    /// Ce que la scène ajoute à son écran (`rg` : les réglages).
    pub class: &'a str,
    /// Ce qui reste de part et d'autre des maquettes, en points.
    pub margin: (f32, f32),
}

pub fn stage(s: Stage) -> Html {
    let dark = s.dark || s.place != Place::Desk;
    let class = match (s.place, s.legend) { (Place::Desk, _) => "ecran", (_, true) => "ecran nuit dk-e", _ => "ecran nuit" };
    // Un écran plus grand que les maquettes (`appli::bloc::margin`).
    let place = if s.margin == (0.0, 0.0) { String::new() } else { format!("--dx:{}px;--dy:{}px", s.margin.0, s.margin.1) };
    if let Some(j) = &s.journey {
        let dev = if s.place == Place::Desk { "ordi" } else { "tele" };
        let inner = html!("<div style=\"{}\" class=\"q-app ecran {} {}\" data-dev=\"{}\" data-teinte=\"{}\">{}<div class=\"rideau\"></div>{}</div>", place, if dark { "nuit" } else { "" }, j, dev, s.tint.name(), s.block.map(|o| html!("<div class=\"bloc vif {}\"></div>", if o { "ouvre" } else { "" })), s.body);
        return html!("<html class=\"{}\"><body><section class=\"scene on\" data-scene=\"{}\"><div class=\"ecran q-ecran {}\">{}</div></section></body></html>", shell(dark), s.scene, if dark { "nuit" } else { "" }, inner);
    }
    let inner = html!("<div style=\"{}\" class=\"{} {}\" data-teinte=\"{}\">{}{}</div>", place, class, s.class, s.tint.name(), s.block.map(|o| html!("<div class=\"bloc vif {}\"></div>", if o { "ouvre" } else { "" })), s.body);
    let inner = if s.place == Place::Deck { html!("<div class=\"dk-w\" data-scene=\"tv\">{}</div>", inner) } else { inner };
    html!("<html class=\"{}\"><body><section class=\"scene on\" data-scene=\"{}\">{}</section></body></html>", shell(dark), s.scene, inner)
}

/// La feuille de style de tous les écrans.
pub const SHEET: &str = concat!(include_str!("../../styles/cristal.css"), include_str!("../../styles/app.css"));

/// « Prêté par Sam jusqu'à 18 h » : un texte dont une variable peut manquer s'écrit d'une seule traite.
pub fn named(key: &str, n: &str) -> String {
    txv(key, &[("n", n)])
}

pub fn title_of(key: &str) -> &'static str {
    tx(key)
}

/// La barre du haut d'une fenêtre d'ordinateur : celle des maquettes (feux d'un Mac), aucune, ou celle que l'app dessine
/// elle-même sous Linux, où sa fenêtre n'a pas de décor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Bar {
    #[default]
    Mockup,
    None,
    Buttons,
}

thread_local! {
    static CONTRAST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static BAR: std::cell::Cell<Bar> = const { std::cell::Cell::new(Bar::Mockup) };
}

/// L'appareil demande un contraste fort : plus de textes ni de traits en demi-teinte.
pub fn set_contrast(on: bool) {
    CONTRAST.set(on);
}

/// Les classes de tout l'écran.
pub fn shell(dark: bool) -> &'static str {
    match (dark, CONTRAST.get()) { (true, false) => "sombre", (false, false) => "", (true, true) => "sombre contraste", (false, true) => "contraste" }
}

pub fn set_window_bar(b: Bar) {
    BAR.set(b);
}

pub fn window_bar() -> Html {
    let one = |act: &str, name: &str, d: &str| html!("<button class=\"{}\" data-a=\"{}\" aria-label=\"{}\" tabindex=\"-1\"><svg viewBox=\"0 0 16 16\"><path d=\"{}\"></path></svg></button>", act, act, name, d);
    match BAR.get() {
        Bar::Mockup => html!("<div class=\"fen\"><span class=\"feux\"><i></i><i></i><i></i></span>KyberNow Link</div>"),
        Bar::None => Html::default(),
        Bar::Buttons => html!(
            "<div class=\"fen\">KyberNow Link<span class=\"fen-b\">{}{}{}</span></div>",
            one("reduire", crate::i18n::tr("Réduire", "Minimise"), "M3 8.5h10"),
            one("agrandir", crate::i18n::tr("Agrandir", "Maximise"), "M3.5 3.5h9v9h-9z"),
            one("fermerfen", crate::i18n::tr("Fermer", "Close"), "M3.5 3.5l9 9M12.500 3.5l-9 9")
        ),
    }
}
