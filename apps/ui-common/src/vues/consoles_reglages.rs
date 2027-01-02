//! Les réglages d'une console : l'image, le clavier et la souris, la manette, et la console elle-même.

use kybernow_rules::upscale::Held;
use super::consoles::{Console, back_bt, little};
use super::dispo::{Fonction, has};
use super::dessin_manette::{Lit, Model, drawing};
use super::{bt, btv, choix, picto, when, window_bar};
use crate::cristal::Html;
use crate::html;
use crate::i18n::{decimal, english, tr};
use crate::textes::{list, tx, txv};

/// Ce qui se règle pour une console. Vaut pour la partie suivante, sauf les touches et la netteté.
#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    /// Auto, 1080p, 720p, 540p, 360p.
    pub definition: usize,
    /// 60, 30 images par seconde.
    pub rate: usize,
    /// En Mbit/s ; 0 : suit la définition.
    pub bitrate: u32,
    /// Auto, H.264, H.265.
    pub format: usize,
    pub full: bool,
    pub upscale: bool,
    pub sharp: u32,
    /// L'agrandissement est éteint sans que la personne l'ait choisi.
    pub held: Option<Held>,
    /// La partie sera en HDR : l'image reste étirée, l'interrupteur est grisé.
    pub stretched: bool,
    /// La taille de cet écran : « 2560 × 1440 ».
    pub screen: String,
    /// Les touches de chaque bouton ([`BUTTONS`]), telles qu'elles se lisent.
    pub keys: Vec<Vec<String>>,
    pub mouse_stick: bool,
    pub sensitivity: f32,
    pub response: usize,
    pub tilt: u32,
    pub invert: bool,
    pub rumble: u32,
    pub triggers: u32,
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs { definition: 0, rate: 0, bitrate: 0, format: 0, full: true, upscale: true, sharp: 40, held: None, stretched: false, screen: String::new(), keys: Vec::new(), mouse_stick: true, sensitivity: 1.0, response: 2, tilt: 20, invert: false, rumble: 100, triggers: 100 }
    }
}

const DEFINITIONS: [&str; 5] = ["Auto", "1080p", "720p", "540p", "360p"];
const AUTO_RATE: [u32; 5] = [15, 15, 10, 6, 4];

impl Prefs {
    /// L'image s'écarte de ce que l'app choisit seule.
    pub fn custom(&self) -> bool {
        self.definition > 0 || self.rate > 0 || self.bitrate > 0 || self.format > 0
    }
    pub fn mbit(&self) -> u32 {
        if self.bitrate > 0 { self.bitrate } else { AUTO_RATE[self.definition.min(4)] }
    }
}

/// Un bouton de la manette : son nom dans l'app et dans le cœur, celui du dessin, son texte.
pub struct Button {
    pub id: &'static str,
    pub drawn: &'static str,
    text: &'static str,
}
const fn b(id: &'static str, drawn: &'static str, text: &'static str) -> Button {
    Button { id, drawn, text }
}
/// Dans l'ordre où ils se lisent. Les quatre derniers : le stick droit, quand la souris ne le tient pas.
pub const BUTTONS: [Button; 26] = [
    b("left_stick_up", "ls", "leftStickUp"), b("left_stick_down", "ls", "leftStickDown"), b("left_stick_left", "ls", "leftStickLeft"), b("left_stick_right", "ls", "leftStickRight"), b("l3", "ls", "l3"),
    b("cross", "croix", "cross"), b("circle", "rond", "circle"), b("square", "carre", "square"), b("triangle", "tri", "triangle"), b("l1", "l1", "l1"), b("r1", "r1", "r1"),
    b("l2", "l2", "l2"), b("r2", "r2", "r2"),
    b("dpad_up", "du", "up"), b("dpad_down", "dd", "down"), b("dpad_left", "dl", "left"), b("dpad_right", "dr", "right"),
    b("options", "options", "options"), b("create", "create", "create"), b("ps", "ps", "psButton"), b("touchpad", "pave", "touchpad"),
    b("r3", "rs", "r3"), b("right_stick_up", "rs", ""), b("right_stick_down", "rs", ""), b("right_stick_left", "rs", ""), b("right_stick_right", "rs", ""),
];
const R3: usize = 21;
/// Les rubriques : les numéros de [`BUTTONS`].
const GROUPS: [&[usize]; 5] = [&[0, 1, 2, 3, 4], &[5, 6, 7, 8, 9, 10], &[11, 12], &[13, 14, 15, 16], &[17, 18, 19, 20]];

impl Button {
    pub fn name(&self) -> &'static str {
        match self.id {
            "right_stick_up" => tr("Stick droit vers le haut", "Right stick up"),
            "right_stick_down" => tr("Stick droit vers le bas", "Right stick down"),
            "right_stick_left" => tr("Stick droit vers la gauche", "Right stick left"),
            "right_stick_right" => tr("Stick droit vers la droite", "Right stick right"),
            _ => tx(&format!("games.consoleButton.{}", self.text)),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Picture,
    Controls,
    Pad,
    Console,
}
pub const SECTIONS: [(Section, &str, &str); 4] = [(Section::Picture, "image", "ecran"), (Section::Controls, "commandes", "clavier2"), (Section::Pad, "manette", "pad"), (Section::Console, "console", "reglages")];

impl Section {
    pub fn of(name: &str) -> Section {
        SECTIONS.iter().find(|s| s.1 == name).map_or(Section::Picture, |s| s.0)
    }
    fn title(self) -> &'static str {
        tx(match self { Section::Picture => "games.settings.picture", Section::Controls => "games.settings.keyboardAndMouse", Section::Pad => "games.settings.controller", Section::Console => "games.settings.console" })
    }
}

/// Ce que la page a d'ouvert.
#[derive(Clone, Debug, Default)]
pub struct Look {
    pub section: Section,
    /// Le bouton survolé ou choisi : il s'allume sur le dessin et dans la liste.
    pub aimed: Option<usize>,
    /// La touche attendue : le bouton, et sa place.
    pub listening: Option<(usize, usize)>,
    /// « Retirer cette console » attend une confirmation.
    pub sure: bool,
    /// Une autre rubrique vient d'arriver : quand, et de quel côté.
    pub change: Option<(f64, bool)>,
}

pub fn line(title: &str, help: &str, control: Html) -> Html {
    html!("<div class=\"g-l\"><div><b>{}</b>{}</div>{}</div>", title, when(!help.is_empty(), || html!("<p>{}</p>", help)), control)
}
fn percent(v: u32) -> String {
    if english() { format!("{v}%") } else { format!("{v}\u{a0}%") }
}
/// Un curseur et sa valeur. Les flèches le poussent d'un pas.
fn slider(key: &str, name: &str, v: f32, (min, max, step): (f32, f32, f32), text: &str) -> Html {
    let p = (v - min) / (max - min) * 100.0;
    html!("<div class=\"g-cur\"><input type=\"range\" data-a=\"curseur\" data-v=\"{}\" min=\"{}\" max=\"{}\" step=\"{}\" data-valeur=\"{}\" aria-label=\"{}\" aria-valuetext=\"{}\" style=\"--p:{}%\"><output class=\"mono\">{}</output></div>", key, min, max, step, v, name, text, p, text)
}
/// Les bornes et le pas de chaque curseur.
pub fn range_of(key: &str) -> (f32, f32, f32) {
    match key { "debit" => (2.0, 100.0, 1.0), "nette" => (0.0, 100.0, 5.0), "sens" => (0.2, 5.0, 0.1), "incl" => (0.0, 50.0, 1.0), _ => (0.0, 100.0, 10.0) }
}
fn switch(name: &str, on: bool, key: &str) -> Html {
    switch_off(name, on, key, false)
}
fn switch_off(name: &str, on: bool, key: &str, off: bool) -> Html {
    html!("<button class=\"inter \" role=\"switch\" aria-checked=\"{}\" aria-label=\"{}\" data-a=\"bascule\" data-v=\"{}\" {}><i></i></button>", on, name, key, if off { Html("disabled=\"\"".into()) } else { Html::default() })
}
fn folded(on: bool, inner: Html) -> Html {
    html!("<div class=\"g-pli\" {}>{}</div>", if on { Html::default() } else { Html("hidden=\"\"".into()) }, inner)
}

fn picture(c: &Console) -> Html {
    let p = &c.prefs;
    let t = |k: &str| tx(&format!("games.settings.{k}"));
    let mb = |x: u32| txv("games.settings.mbitS", &[("x", &x.to_string())]);
    let fps = [60, 30].map(|x| txv("games.settings.fps", &[("x", &x.to_string())]));
    html!(
        "<h2>{}</h2><p class=\"d2\">{}</p>{}{}{}{}{}{}",
        t("picture"),
        t("theConsoleSends1080pAt"),
        line(t("resolution"), t(if p.definition > 0 { "lessDetailButLessBitrate" } else { "theHighestTheConsoleAccepts" }), choix(t("resolution"), &DEFINITIONS, Some(p.definition), "def", "")),
        line(t("framesPerSecond"), "", choix(t("framesPerSecond"), &[&fps[0], &fps[1]], Some(p.rate), "hz", "")),
        line(t("bitrate"), t(if p.bitrate > 0 { "setByHand" } else { "followsTheResolution" }), html!("<div class=\"g-deb\"><button class=\"bt pt\" aria-pressed=\"{}\" data-a=\"debitauto\">{}</button>{}</div>", p.bitrate == 0, t("auto"), slider("debit", t("bitrate"), p.mbit() as f32, range_of("debit"), &mb(p.mbit())))),
        line(t("videoFormat"), t(if c.ps4 { "thePs4OnlySendsH" } else { ["h265IfThisDevice", "noHdr", "sharperThanH264At"][p.format.min(2)] }), if c.ps4 { Html("<b class=\"mono\">H.264</b>".into()) } else { choix(t("videoFormat"), &["Auto", "H.264", "H.265"], Some(p.format), "format", "") }),
        line(t("openTheGameInFull"), "", switch(t("openTheGameInFull"), p.full, "plein")),
        when(has(Fonction::AgrandissementConsole), || html!(
            "<h3>{}</h3>{}{}",
            t("appliesRightAway"),
            line(t("upscaleThePictureToThe"), &if p.stretched { super::stretched() } else { match p.held { Some(Held::Slow) => tx("session.upscaling.turnedItselfOffThisDevice").to_string(), Some(Held::Battery) => tx("session.upscaling.offOnBatteryYouCanTurn").into(), None => txv("games.settings.from19201080ToThis", &[("x", &p.screen)]) } }, switch_off(t("upscaleThePictureToThe"), p.upscale && !p.stretched, "agr", p.stretched)),
            folded(p.upscale && !p.stretched, line(t("sharpness"), "", slider("nette", t("sharpness"), p.sharp as f32, range_of("nette"), &percent(p.sharp))))
        ))
    )
}

fn controls(c: &Console, l: &Look) -> Html {
    let p = &c.prefs;
    let t = |k: &str| tx(&format!("games.settings.{k}"));
    let row = |i: usize| {
        let b = &BUTTONS[i];
        let none = Vec::new();
        let keys = p.keys.get(i).unwrap_or(&none);
        let on = |n: usize| l.listening == Some((i, n));
        let mut k: Vec<Html> = keys.iter().enumerate().map(|(n, k)| {
            let k = if k.is_empty() { t("none") } else { k };
            html!("<button class=\"g-k {}\" data-a=\"cle\" data-v=\"{}|{}\" aria-label=\"{}\">{}</button>", if on(n) { "ecoute" } else { "" }, i, n, txv("games.settings.change", &[("x", b.name()), ("t", k)]), if on(n) { "…" } else { k })
        }).collect();
        if keys.is_empty() { k.push(html!("<button class=\"g-k vide {}\" data-a=\"cle\" data-v=\"{}|0\" aria-label=\"{}\">{}</button>", if on(0) { "ecoute" } else { "" }, i, txv("games.settings.change", &[("x", b.name()), ("t", t("none"))]), if on(0) { "…" } else { t("none") })) }
        html!("<li class=\"{}\" data-k=\"{}\"><span>{}</span><span class=\"g-tt\">{}<button class=\"g-k plus\" data-a=\"cle\" data-v=\"{}|{}\" aria-label=\"{}\">{}</button></span></li>", if l.aimed == Some(i) { "vise" } else { "" }, i, b.name(), k, i, keys.len(), txv("games.settings.addAKey", &[("x", b.name())]), if !keys.is_empty() && on(keys.len()) { "…" } else { "+" })
    };
    let rows = |l: &[usize]| html!("<ul>{}</ul>", l.iter().map(|i| row(*i)).collect::<Vec<_>>());
    let groups: Vec<Html> = GROUPS.iter().enumerate().map(|(g, l)| html!("<h3>{}</h3>{}", tx(&format!("games.keyGroup.{g}")), rows(l))).collect();
    let react = list("games.settings.react");
    // Le stick droit se presse toujours ; il se pousse au clavier quand la souris ne le tient pas.
    let stick = rows(if p.mouse_stick { &[R3] } else { &[R3, R3 + 1, R3 + 2, R3 + 3, R3 + 4] });
    let aimed = l.aimed.map(|i| BUTTONS[i].drawn);
    html!(
        "<h2>{}</h2><p class=\"d2\">{}</p><div class=\"g-tch\"><div class=\"g-dess\">{}<p class=\"d2\" role=\"status\">{}</p>{}</div><div class=\"g-lt\">{}<h3>{}</h3>{}{}{}</div></div>",
        t("keyboardAndMouse"),
        t("theKeyboardAndMouseStand"),
        drawing(Model::Ps, "", &Lit { aimed, ..Lit::default() }),
        if l.listening.is_some() { html!("<b>{}</b> {}", t("pressAKeyOrClick"), t("escCancelsBackspaceRemovesThe")) } else { html!("{}", t("clickAKeyToChange")) },
        bt(t("defaultLayout"), "defaut", "nu pt", "update"),
        groups,
        tx("games.keyGroup.5"),
        line(t("theMouseHoldsTheRight"), t("toAimAndTurnThe"), switch(t("theMouseHoldsTheRight"), p.mouse_stick, "souris")),
        folded(p.mouse_stick, html!(
            "{}{}{}{}",
            line(t("sensitivity"), "", slider("sens", t("sensitivity"), p.sensitivity, range_of("sens"), &decimal(p.sensitivity as f64, 1))),
            line(t("startingResponse"), "", choix(t("startingResponse"), &react, Some(p.response), "react", "")),
            line(t("minimumTilt"), t("toGetPastGamesDead"), slider("incl", t("minimumTilt"), p.tilt as f32, range_of("incl"), &percent(p.tilt))),
            line(t("invertVerticalAxis"), "", switch(t("invertVerticalAxis"), p.invert, "inv"))
        )),
        stick
    )
}

fn pad(c: &Console) -> Html {
    let t = |k: &str| tx(&format!("games.settings.{k}"));
    let p = &c.prefs;
    html!(
        "<h2>{}</h2><p class=\"d2\">{}</p><div class=\"g-dman\">{}</div>{}{}<div class=\"g-bas\">{}</div>",
        t("controller"),
        t("forTheDualsenseHdHaptics"),
        drawing(Model::Ps, "", &Lit::default()),
        line(t("rumble"), "", slider("vib", t("rumble"), p.rumble as f32, range_of("vib"), &percent(p.rumble))),
        line(t("adaptiveTriggers"), "", slider("gach", t("adaptiveTriggers"), p.triggers as f32, range_of("gach"), &percent(p.triggers))),
        bt(t("tryTheController"), "essai", "", "pad")
    )
}

fn console(c: &Console, l: &Look) -> Html {
    let t = |k: &str| tx(&format!("games.settings.{k}"));
    let remove = tx("games.accounts.remove");
    let who: Vec<Html> = c.accounts.iter().map(|a| html!("<li>{}<b>{}</b>{}</li>", picto("accounts"), a.name, btv(remove, "dissocier", &a.id, "nu pt", ""))).collect();
    let end = if l.sure {
        html!("<div class=\"g-sur\" role=\"alert\"><b>{}</b><p>{}</p><div class=\"sf-bts\">{}{}</div></div>", txv("games.settings.removeFromThisDevice", &[("n", &c.name)]), t("youCanPairItAgain"), bt(remove, "retireoui", "g-er", ""), bt(tx("games.common.cancel"), "retirenon", "", ""))
    } else {
        bt(t("removeThisConsole"), "retirer", "nu g-er", "corbeille")
    };
    html!("<h2>{}</h2><h3>{}</h3><ul class=\"g-ca\">{}</ul>{}<div class=\"g-bas\">{}</div>", t("console"), t("pairedAccounts"), who, bt(t("pairWithAnotherAccount"), "associer", "pt", "plus"), end)
}

/// Les réglages d'une console, avec leurs rubriques.
pub fn page(c: &Console, l: &Look) -> Html {
    let nav: Vec<Html> = SECTIONS.iter().map(|(s, k, i)| html!("<button class=\"g-ru\" data-a=\"rub\" data-v=\"{}\" aria-current=\"{}\">{}<span>{}</span></button>", k, *s == l.section, picto(i), s.title())).collect();
    let body = match l.section { Section::Picture => picture(c), Section::Controls => controls(c, l), Section::Pad => pad(c), Section::Console => console(c, l) };
    let enter = l.change.map_or(Html::default(), |(t, back)| html!("data-mouv=\"passe\" data-t=\"{}\" data-sens=\"{}\" data-items=\".g-pg>*\"", t, if back { -1 } else { 1 }));
    html!(
        "{}<div class=\"g-reg\"><nav aria-label=\"{}\">{}<div class=\"g-id\">{}<h1>{}</h1><p class=\"d2\">{} · {}</p></div>{}</nav><main data-defile=\"\"><div class=\"g-pg\" {}>{}</div></main></div>",
        window_bar(),
        txv("games.common.settingsFor", &[("n", &c.name)]),
        back_bt(),
        little(c.power != super::consoles::Power::Offline, "my"),
        c.name,
        c.model(),
        c.power.text(),
        nav,
        enter,
        body
    )
}
