//! La légende des boutons, en bas des écrans que l'on tient à la manette : console portable, Link OS, salon. Les signes sont
//! dessinés, sans aucune marque ; un bouton que la manette n'a pas ne s'annonce pas.

use crate::cristal::Html;
use crate::html;
use crate::textes::tx;

/// La manette en main : ses boutons ne portent pas les mêmes signes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Pad {
    /// Les commandes d'une console portable.
    Deck,
    #[default]
    Xbox,
    Ps,
    Switch,
}

impl Pad {
    /// D'après le nom que donne le système, et le fabricant (USB).
    pub fn of(name: &str, vendor: u16) -> Pad {
        let n = name.to_lowercase();
        let has = |l: &[&str]| l.iter().any(|x| n.contains(x));
        if vendor == 0x054C || has(&["dualsense", "dualshock", "playstation", "wireless controller"]) {
            Pad::Ps
        } else if vendor == 0x057E || has(&["nintendo", "switch", "joy-con"]) {
            Pad::Switch
        } else if vendor == 0x28DE || has(&["steam deck"]) {
            Pad::Deck
        } else {
            Pad::Xbox
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    A,
    B,
    X,
    Y,
    /// L1 et R1 ensemble.
    Sides,
    Start,
    Select,
    Guide,
}

fn sign(d: &str) -> Html {
    html!("<svg class=\"lg-s\" viewBox=\"0 0 24 24\"><path d=\"{}\"></path></svg>", d)
}

pub fn glyphs(p: Pad, b: Button) -> Vec<Html> {
    let t = |s: &str| html!("{}", s);
    let ps = p == Pad::Ps;
    match b {
        Button::A if ps => vec![sign("M6.500 6.500l11 11M17.500 6.500l-11 11")],
        Button::B if ps => vec![sign("M12 18.500a6.500 6.500 0 1 0 0-13 6.500 6.500 0 0 0 0 13z")],
        Button::X if ps => vec![sign("M6.500 6.500h11v11h-11z")],
        Button::Y if ps => vec![sign("M12 5.500l7 12H5z")],
        Button::A => vec![t("A")],
        Button::B => vec![t("B")],
        Button::X => vec![t("X")],
        Button::Y => vec![t("Y")],
        Button::Sides => match p { Pad::Xbox => vec![t("LB"), t("RB")], Pad::Switch => vec![t("L"), t("R")], _ => vec![t("L1"), t("R1")] },
        Button::Start if p == Pad::Switch => vec![t("+")],
        Button::Start => vec![sign("M5 7.500h14M5 12h14M5 16.500h14")],
        Button::Guide if ps => vec![t("PS")],
        Button::Guide if p == Pad::Deck => vec![t("…")],
        Button::Guide => vec![sign("M12 4v7.500M7.500 6.700a7 7 0 1 0 9 0")],
        Button::Select if ps => vec![t("Create")],
        Button::Select if p == Pad::Switch => vec![t("−")],
        Button::Select => vec![sign("M4.500 4.500h10v10h-10zM9.500 17.500v2h10v-10h-2")],
    }
}

/// Un bouton annoncé et ce qu'il fait. `long` : tenu ; `end` : contre le bord droit.
pub struct Hint {
    pub button: Button,
    pub text: String,
    pub long: bool,
    pub end: bool,
}

pub fn hint(button: Button, key: &str) -> Hint {
    Hint { button, text: tx(&format!("linkos.legend.{key}")).into(), long: false, end: false }
}

pub fn legend(p: Pad, l: &[Hint]) -> Html {
    let items: Vec<Html> = l
        .iter()
        .map(|h| {
            let round = matches!(h.button, Button::A | Button::B | Button::X | Button::Y);
            let k: Vec<Html> = glyphs(p, h.button).into_iter().map(|g| html!("<kbd class=\"lg-k {}\">{}</kbd>", if round { "rond" } else { "" }, g)).collect();
            let v = match h.button { Button::A => "A", Button::B => "B", Button::X => "X", Button::Y => "Y", Button::Sides => "R1", Button::Start => "start", Button::Select => "select", Button::Guide => "guide" };
            html!("<button tabindex=\"-1\" class=\"lg-b {} {}\" data-a=\"lg\" data-v=\"{}\">{}<span>{}</span></button>", if h.end { "fin" } else { "" }, if h.long { "lg-mt" } else { "" }, v, k, h.text)
        })
        .collect();
    html!("<div class=\"lg\"><div class=\"lg-l\" role=\"group\" aria-label=\"{}\">{}</div></div>", tx("linkos.legend.yourControllersButtons"), items)
}

/// Celle de l'accueil. `main` : ce que fait le bouton principal (`wake`, `connect`, ou `select` pour tout autre) ; `title` : un titre a le foyer ; `os` : KyberNow Link OS, qui se met
/// en veille.
pub fn home(p: Pad, main: &'static str, title: bool, os: bool) -> Html {
    let mut l = vec![hint(Button::A, main), hint(Button::Y, "yourComputer"), hint(Button::X, "add")];
    if !os { l.push(hint(Button::Select, "code")) }
    l.push(hint(Button::Sides, "profile"));
    if title { l.push(Hint { long: true, ..hint(Button::A, "holdFavourite") }) }
    if os {
        l.extend([Hint { end: true, ..hint(Button::Guide, "standby") }, hint(Button::Start, "boxSettings")]);
    } else {
        l.push(Hint { end: true, ..hint(Button::Start, "appSettings") });
    }
    legend(p, &l)
}
