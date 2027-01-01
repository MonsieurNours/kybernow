//! KyberNow Link OS : le démarrage, le premier réglage en cinq étapes, les réglages du boîtier et le clavier à l'écran.
//! La page de réglages et le clavier servent aussi à la console portable. Chaque fonction est pure : ce que l'app sait du
//! boîtier ([`Facts`]) devient un gabarit.

use super::manette::{Button, Hint, Pad, legend};
use super::parcours::pair_tiles;
use super::{Tint, petit, picto, voyant, when};
use crate::cristal::Html;
use crate::html;
use crate::textes::{tx, txv};

fn t(k: &str) -> &'static str {
    tx(&format!("linkos.{k}"))
}
fn tv(k: &str, v: &[(&str, &str)]) -> String {
    txv(&format!("linkos.{k}"), v)
}

/// Une page du premier réglage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Step {
    #[default]
    Controller,
    Language,
    Cable,
    Wifi,
    Phone,
    Offline,
    Place,
    Computer,
    Compare,
    /// Fini, sans ordinateur.
    Empty,
}

impl Step {
    /// Laquelle des cinq étapes.
    pub fn rank(self) -> usize {
        match self {
            Step::Controller => 0,
            Step::Language => 1,
            Step::Cable | Step::Wifi | Step::Phone | Step::Offline => 2,
            Step::Place => 3,
            Step::Computer | Step::Compare => 4,
            Step::Empty => 5,
        }
    }

    /// Ce que le bloc a déjà d'allumé.
    pub fn beam(self) -> f64 {
        if self == Step::Empty { 0.0 } else { self.rank() as f64 * 0.2 }
    }
}

/// Un réseau Wi-Fi à portée. `bars` : de 1 à 4.
#[derive(Clone, Debug, Default)]
pub struct Wifi {
    pub name: String,
    pub bars: u8,
    pub locked: bool,
}

/// Un ordinateur trouvé.
#[derive(Clone, Debug, Default)]
pub struct Near {
    /// Ce qui le désigne quand la liste change ; vide : son rang.
    pub key: String,
    pub name: String,
    pub os: String,
    pub tint: Tint,
}

/// Où en sont les deux versions gardées sur la carte.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Slots {
    /// À jour, rien de prêt.
    #[default]
    Current,
    /// La nouvelle est publiée : elle se télécharge d'abord.
    Published,
    /// La nouvelle est à côté, prête à essayer.
    Ready,
    /// Installée ; l'ancienne reste à côté.
    Done,
    /// Elle n'a pas démarré.
    Failed,
}

/// Ce que l'app sait du boîtier. Ce qui est `None` ne se montre pas.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    /// Vide : le boîtier n'a pas de nom à lui.
    pub name: String,
    /// La version en service, et l'autre (prête, gardée ou abandonnée).
    pub version: String,
    pub other: String,
    pub slots: Slots,
    /// « Raspberry Pi 5 »
    pub model: String,
    /// À un bureau plutôt qu'au salon.
    pub desk: bool,
    /// La manette que l'on vient de reconnaître.
    pub pad: Option<String>,
    pub country: String,
    pub zone: Option<String>,
    /// Relié : « Câble, 1 Gbit/s » dans la liste des rubriques.
    pub network: Option<String>,
    /// Le débit du câble, quand il est branché.
    pub cable: Option<String>,
    pub address: String,
    pub wifi: Vec<Wifi>,
    pub scanning: bool,
    /// Le téléphone peut donner le mot de passe du Wi-Fi au boîtier.
    pub by_phone: bool,
    /// Ce réseau du boîtier, que le téléphone rejoint : un QR code.
    pub join: Option<(String, u32)>,
    pub near: Vec<Near>,
    pub friend_code: bool,
    pub account_code: String,
    /// « share.kybernow.app »
    pub relay: String,
    pub qr: Option<(String, u32)>,
    /// L'ordinateur dont on compare le code.
    pub who: String,
    pub code: String,
    pub added: bool,
    pub pads: Vec<String>,
    pub display: String,
    pub mode: Option<String>,
    pub cec: Option<bool>,
    pub sound: String,
    pub speakers: Option<String>,
    pub chime: Option<bool>,
    pub download: Option<bool>,
    /// Les mises à jour se font depuis le boîtier (pas sur un Raspberry Pi 3).
    pub updates: bool,
    /// Le reste de la mise à jour : « Téléchargement, 42 % ».
    pub progress: Option<String>,
    /// Nom et adresse du compte.
    pub account: Option<(String, String)>,
    pub ssh: Option<bool>,
    /// L'app donne elle-même les lignes de cette rubrique (plusieurs comptes).
    pub own_accounts: bool,
    /// Ce que l'app ajoute à une rubrique, après ses propres lignes.
    pub more: Vec<(&'static str, Line)>,
}

/// Une commande de la télé : le foyer s'y pose, OK la choisit.
fn it(id: &str, class: &str, inner: Html) -> Html {
    html!("<button type=\"button\" class=\"t-it {}\" data-id=\"{}\" data-a=\"ok\" data-v=\"{}\" tabindex=\"-1\">{}</button>", class, id, id, inner)
}
fn plain(id: &str, class: &str, text: &str) -> Html {
    it(id, class, html!("{}", text))
}
fn icon(id: &str, class: &str, icon: &str, text: &str) -> Html {
    it(id, class, html!("{}{}", picto(icon), text))
}
fn title(a: &str, b: &str) -> Html {
    html!("<h1>{}</h1>{}", a, when(!b.is_empty(), || html!("<p class=\"lo-x\">{}</p>", b)))
}
fn item(icon: &str, a: &str, b: &str) -> Html {
    html!("<li>{}<span><b>{}</b><small>{}</small></span></li>", (!icon.is_empty()).then(|| picto(icon)), a, b)
}
/// Un QR code, sur fond blanc avec sa marge.
fn qr(q: &Option<(String, u32)>) -> Option<Html> {
    q.as_ref().map(|(d, n)| {
        let m = n + 4;
        // Le fond blanc et ses coins arrondis : 14 points pour 262.
        let (r, s) = (m as f32 * 14.0 / 262.0, m as f32 * (1.0 - 28.0 / 262.0));
        let back = format!("M{x} -2h{s}a{r} {r} 0 0 1 {r} {r}v{s}a{r} {r} 0 0 1 -{r} {r}h-{s}a{r} {r} 0 0 1 -{r} -{r}v-{s}a{r} {r} 0 0 1 {r} -{r}z", x = r - 2.0);
        html!("<svg class=\"lo-q\" viewBox=\"-2 -2 {} {}\"><path fill=\"#fff\" d=\"{}\"></path><path fill=\"#05070A\" d=\"{}\"></path></svg>", m, m, back, d)
    })
}
fn bars(n: u8) -> Html {
    let one: Vec<Html> = [5, 9, 13, 17].iter().enumerate().map(|(i, h)| html!("<path class=\"{}\" d=\"M{} {}h3v{}h-3z\"></path>", if i < n as usize { "" } else { "non" }, 3 + i * 5, 20 - h, h)).collect();
    html!("<svg class=\"lo-w\" viewBox=\"0 0 24 24\">{}</svg>", one)
}

/// Une ligne de réglage.
#[derive(Clone, Debug)]
pub enum Line {
    /// ‹ valeur › : gauche et droite la changent.
    Choice { id: String, name: String, help: String, value: String },
    Switch { id: String, name: String, help: String, on: bool },
    Act { id: String, name: String, help: String, icon: &'static str },
    Info { name: String, help: String, value: String },
}

fn line(l: &Line) -> Html {
    let words = |n: &str, h: &str| html!("<span><b>{}</b>{}</span>", n, when(!h.is_empty(), || html!("<small>{}</small>", h)));
    match l {
        Line::Choice { id, name, help, value } => html!("<button type=\"button\" class=\"t-it sp-l\" data-id=\"{}\" data-a=\"ok\" data-v=\"{}\" data-lr=\"\" tabindex=\"-1\">{}<em class=\"sp-v\"><i>‹</i>{}<i>›</i></em></button>", id, id, words(name, help), value),
        Line::Switch { id, name, help, on } => html!("<button type=\"button\" class=\"t-it sp-l\" data-id=\"{}\" data-a=\"ok\" data-v=\"{}\" aria-pressed=\"{}\" tabindex=\"-1\">{}<em class=\"sp-v\">{}<span class=\"sp-i {}\"></span></em></button>", id, id, on, words(name, help), t(if *on { "boxSettings.on" } else { "boxSettings.off" }), if *on { "on" } else { "" }),
        Line::Act { id, name, help, icon } => it(id, "sp-l", html!("{}<em class=\"sp-v\">{}</em>", words(name, help), picto(icon))),
        Line::Info { name, help, value } => html!("<div class=\"sp-l sp-n\">{}{}</div>", words(name, help), when(!value.is_empty(), || html!("<em class=\"sp-v\">{}</em>", value))),
    }
}

fn choice(id: &'static str, name: &str, help: &str, value: &str) -> Line {
    Line::Choice { id: id.into(), name: name.into(), help: help.into(), value: value.into() }
}
fn switch(id: &'static str, name: &str, help: &str, on: bool) -> Line {
    Line::Switch { id: id.into(), name: name.into(), help: help.into(), on }
}
fn act(id: &'static str, name: &str, help: &str, icon: &'static str) -> Line {
    Line::Act { id: id.into(), name: name.into(), help: help.into(), icon }
}
fn info(name: &str, help: &str, value: &str) -> Line {
    Line::Info { name: name.into(), help: help.into(), value: value.into() }
}

fn hint(b: Button, k: &str) -> Hint {
    Hint { button: b, text: t(k).into(), long: false, end: false }
}
fn hints(p: Pad, back: bool) -> Html {
    let mut l = vec![hint(Button::A, "legend.select")];
    if back { l.push(hint(Button::B, "legend.back")) }
    legend(p, &l)
}

// MARK: Le premier réglage

fn steps(now: Step) -> Option<Html> {
    let k = now.rank();
    when(now != Step::Empty, || {
        let l: Vec<Html> = ["controller", "language", "network", "box", "computer"]
            .iter()
            .enumerate()
            .map(|(i, n)| html!("<li class=\"{}\"><i>{}</i>{}</li>", if i < k { "fait" } else if i == k { "la" } else { "" }, if i < k { picto("ok") } else { html!("{}", i + 1) }, t(&format!("setupStep.{n}"))))
            .collect();
        html!("<ol class=\"lo-pas\">{}</ol>", l)
    })
}

/// Une étape, plein écran : les cinq étapes sous le bloc, la question à droite.
pub fn flow(s: Step, f: &Facts) -> Html {
    let body = match s {
        Step::Controller => controller(f),
        Step::Language => language(f),
        Step::Cable => html!(
            "{}<div class=\"lo-gr\">{}<span><b>{}</b><small>{}</small></span>{}</div><div class=\"lo-ac\">{}{}</div>",
            title(t("network.connectTheBoxToYour"), t("network.theSameNetworkAsYour")),
            picto("network"),
            t("network.connectedByCable"),
            f.cable.clone().unwrap_or_default(),
            picto("ok"),
            plain("suite", "pr", t("legend.continue")),
            plain("wifi", "", t("network.useWiFi"))
        ),
        Step::Wifi => wifi(f),
        Step::Phone => html!(
            "{}<div class=\"lo-qr\">{}<ol>{}</ol></div><p class=\"d2\">{}</p><div class=\"lo-ac\">{}</div>",
            title(t("network.typeThePasswordOnYour"), ""),
            qr(&f.join),
            ["scanThisCodeYourPhone", "chooseYourNetworkAndType", "theBoxConnectsToIt"].iter().enumerate().map(|(i, k)| html!("<li><i>{}</i>{}</li>", i + 1, t(&format!("network.{k}")))).collect::<Vec<_>>(),
            t("network.boxNetworkKybernow7f2a"),
            plain("retourwifi", "", t("legend.back"))
        ),
        Step::Offline => html!("{}<div class=\"lo-ac\">{}{}</div>", title(t("network.noNetworkFound"), t("network.moveTheBoxCloserTo")), plain("encore", "pr", t("network.searchAgain")), plain("passer", "", t("network.skipIllPlugInA"))),
        Step::Place => place(f),
        Step::Computer => computer(f),
        Step::Compare => html!(
            "{}<div class=\"lo-cd\">{}</div><p class=\"lo-at\" role=\"status\">{}<b>{}</b></p><div class=\"lo-ac\">{}</div>",
            title(t("computer.compareThisCode"), &tv("computer.theSameCodeShowsOn", &[("n", &f.who)])),
            pair_tiles(&f.code),
            voyant(if f.added { "" } else { "veille" }),
            tv(if f.added { "computer.hasBeenAdded" } else { "computer.waitingFor" }, &[("n", &f.who)]),
            when(!f.added, || plain("annule", "", t("computer.cancel")))
        ),
        Step::Empty => html!(
            "{}<div class=\"lo-ac\">{}{}</div>",
            title(t("emptyHome.noComputerYet"), t("emptyHome.installKybernowStationOnThe")),
            plain("ajoute", "pr", tx("link.tv.home.add")),
            plain("regler", "", t("boxSettings.boxSettings"))
        ),
    };
    html!("{}<div class=\"lo-ct\">{}</div>", steps(s), body)
}

/// La légende de l'écran, au-dessus de tout le reste. `back` : Retour y mène quelque part.
pub fn legend_of(s: Option<Step>, p: Pad) -> Html {
    hints(p, !matches!(s, Some(Step::Controller | Step::Empty)))
}

fn controller(f: &Facts) -> Html {
    let left: Vec<Html> = [("xboxController", "theSmallButtonNearThe"), ("dualsenseDualshock4", "createOrShareAndPs"), ("switchPro", "syncOnTheTopEdge"), ("n8bitdoAndOthers", "xOrSModeThen")].iter().map(|(a, b)| item("", t(&format!("controller.{a}")), t(&format!("controller.{b}")))).collect();
    let right: Vec<Html> = [("pad", "aUsbController", "itWorksAtOnce"), ("tv", "theTvRemote", "arrowsAndOkAreEnough"), ("code", "aKeyboard", "arrowsAndEnter")].iter().map(|(i, a, b)| item(i, t(&format!("controller.{a}")), t(&format!("controller.{b}")))).collect();
    let found = f.pad.is_some();
    html!(
        "<h1>{}</h1><p class=\"lo-2\">{}</p><p class=\"lo-x\">{}</p><div class=\"lo-ma\"><ul>{}</ul><div><h2>{}</h2><ul>{}</ul></div></div><div class=\"lo-tr {}\" role=\"status\">{}<b>{}</b></div><div class=\"lo-ac\">{}</div>",
        t("controller.plugInOrPairA"), t("controller.branchezOuAssociezUneManette"), t("controller.overBluetoothHoldItsPairing"), left, t("controller.or"), right,
        if found { "la" } else { "" },
        voyant(if found { "" } else { "veille" }),
        f.pad.as_ref().map_or_else(|| t("controller.lookingForAController").to_string(), |n| tv("controller.player1", &[("n", n)])),
        plain("suite", if found { "pr" } else { "" }, t(if found { "legend.continue" } else { "controller.continueWithoutAController" }))
    )
}

fn language(f: &Facts) -> Html {
    let en = crate::i18n::english();
    let one = |id: &str, k: &str, on: bool| it(id, if on { "lo-k actif" } else { "lo-k" }, html!("<b>{}</b>{}", t(&format!("language.{k}")), on.then(|| picto("ok"))));
    let mut l = vec![line(&choice("pays", t("language.country"), "", &f.country))];
    if let Some(z) = &f.zone { l.push(line(&choice("zone", t("language.timeZone"), "", z))) }
    html!(
        "<h1>{}</h1><p class=\"lo-2\">{}</p><div class=\"lo-ca\">{}{}</div><div class=\"lo-li\">{}</div><p class=\"d2\">{}</p><div class=\"lo-ac\">{}</div>",
        t("language.chooseYourLanguage"), t("language.choisissezVotreLangue"), one("l-fr", "francais", !en), one("l-en", "english", en), l, t("language.wiFiTimeAndKeyboard"), plain("suite", "pr", t("legend.continue"))
    )
}

fn wifi(f: &Facts) -> Html {
    let l: Vec<Html> = f.wifi.iter().enumerate().map(|(i, w)| it(&format!("w-{i}"), "sp-l", html!("{}<span><b>{}</b></span><em class=\"sp-v\">{}</em>", bars(w.bars), w.name, t(if w.locked { "network.password" } else { "network.open" })))).collect();
    html!(
        "{}<div class=\"lo-li lo-wi\">{}</div><div class=\"lo-ac\">{}{}{}</div>",
        title(t("network.connectTheBoxToYour"), t("network.theSameNetworkAsYour")),
        l,
        f.by_phone.then(|| icon("tel", "", "phone", t("network.withYourPhone"))),
        plain("encore", "", t("network.searchAgain")),
        plain("passer", "ac", t("network.skipIllPlugInA"))
    )
}

fn place(f: &Facts) -> Html {
    let one = |i: usize, pic: &str, a: &str, b: &str| it(&format!("u-{i}"), if f.desk == (i == 1) { "lo-k actif" } else { "lo-k" }, html!("{}<b>{}</b><small>{}</small>", picto(pic), t(a), t(b)));
    html!(
        "{}<div class=\"lo-ca grand\">{}{}</div>{}<div class=\"lo-ac\">{}</div>",
        title(t("place.whereIsThisBox"), t("place.youCanChangeYourMind")),
        one(0, "tv", "place.inTheLivingRoom", "place.pluggedIntoTheTvWith"),
        one(1, "laptop", "place.atADesk", "place.onADesktopScreenWith"),
        when(!f.name.is_empty(), || html!("<div class=\"lo-li\">{}</div>", it("nom", "sp-l", html!("<span><b>{}</b><small>{}</small></span><em class=\"sp-v\">{}{}</em>", t("place.nameOfTheBox"), t("place.theTvAndYourComputer"), f.name, picto("stylet"))))),
        plain("suite", "pr", t("legend.continue"))
    )
}

/// Le bouton d'un ordinateur trouvé : il vise l'ordinateur lu, pas son rang.
pub fn near_id(i: usize, c: &Near) -> String {
    if c.key.is_empty() { format!("o-{i}") } else { format!("o-{}", c.key) }
}

fn computer(f: &Facts) -> Html {
    if f.network.is_none() {
        return html!("{}<div class=\"lo-ac\">{}{}</div>", title(t("computer.noComputerFound"), t("computer.withoutANetworkTheBox")), plain("reseau", "pr", t("computer.backToTheNetwork")), plain("finir", "", t("computer.finishWithoutAComputer")));
    }
    let l: Vec<Html> = f.near.iter().enumerate().map(|(i, c)| it(&near_id(i, c), "sp-l", html!("{}<span><b>{}</b><small>{}</small></span><em class=\"sp-v\">{}</em>", petit(c.tint, true), c.name, c.os, t("computer.add")))).collect();
    html!(
        "{}<div class=\"lo-or\"><section><h2>{}</h2><div class=\"lo-li\">{}</div><div class=\"lo-ac\">{}{}</div></section>{}</div>",
        title(t("computer.addYourComputer"), t("computer.kybernowStationMustBeInstalled")),
        t("computer.foundOnYourNetwork"),
        l,
        f.friend_code.then(|| icon("ami", "", "code", t("computer.aFriendsCode"))),
        plain("finir", "ac", t("computer.later")),
        when(!f.account_code.is_empty(), || html!("<section class=\"lo-cp\"><h2>{}</h2>{}<b class=\"lo-co2\">{}</b><p>{}</p></section>", t("computer.orSignInToYour"), qr(&f.qr), f.account_code, tv("computer.scanWithYourPhoneOr", &[("relais", &f.relay)])))
    )
}

// MARK: Les réglages du boîtier

/// Une rubrique : à gauche son nom et son état, à droite ses lignes.
#[derive(Clone, Debug, Default)]
pub struct Rubric {
    pub id: &'static str,
    pub name: String,
    pub state: String,
    pub icon: &'static str,
    pub warn: bool,
    pub help: String,
    /// Ce qui se lit avant les lignes.
    pub above: Option<Html>,
    pub lines: Vec<Line>,
}

/// Une page de réglages à trois mètres.
pub fn settings(name: &str, sub: &str, l: &[Rubric], at: usize) -> Html {
    html!(
        "<div class=\"sp-g\"><header class=\"sp-t\"><h1>{}</h1><p>{}</p></header><div class=\"sp-r\">{}</div></div>{}",
        name,
        sub,
        l.iter().enumerate().map(|(i, r)| it(&format!("r-{}", r.id), if i == at { "sp-b actif" } else { "sp-b" }, html!("{}<span><b>{}</b><small class=\"{}\">{}</small></span>", picto(r.icon), r.name, if r.warn { "av" } else { "" }, r.state))).collect::<Vec<_>>(),
        l.get(at).map(|r| html!("<div class=\"sp-d\" data-k=\"{}\"><h2>{}</h2><p class=\"sp-a\">{}</p>{}{}</div>", r.id, r.name, r.help, r.above.clone(), r.lines.iter().map(line).collect::<Vec<_>>()))
    )
}

/// Les rubriques du boîtier, d'après ce que l'app en sait.
pub fn rubrics(f: &Facts) -> Vec<Rubric> {
    let b = |k: &str| t(&format!("boxSettings.{k}"));
    let mut o = Vec::new();
    let mut add = |id: &'static str, icon: &'static str, name: &str, state: String, help: &str, lines: Vec<Line>| o.push(Rubric { id, icon, name: name.into(), state, help: help.into(), lines, ..Rubric::default() });
    let mut place = vec![choice("usage", b("interface"), "", b(if f.desk { "desk" } else { "livingRoom" }))];
    if !f.name.is_empty() { place.push(act("nom", t("place.nameOfTheBox"), &format!("{} · {}", f.name, b("theNameTheTvAnd")), "stylet")) }
    add("usage", "tv", b("use"), b(if f.desk { "deskKeyboardAndMouse" } else { "livingRoomController" }).into(), b("inTheLivingRoomEverything"), place);
    let mut net = Vec::new();
    if let Some(c) = &f.cable { net.push(info(t("network.connectedByCable"), c, "")) }
    net.push(act("wifi", b("chooseAWiFiNetwork"), &if f.wifi.is_empty() { String::new() } else { near(f.wifi.len()) }, "suite"));
    if !f.address.is_empty() { net.push(info(b("addressOfTheBox"), "", &f.address)) }
    add("reseau", "network", b("network"), f.network.clone().unwrap_or_else(|| b("noNetwork").into()), b("theCableIsUsedAs"), net);
    let mut pads: Vec<Line> = f.pads.iter().enumerate().map(|(i, n)| info(n, &player(i + 1), "")).collect();
    pads.push(act("associer", b("pairAController"), b("acceptedWithoutACodeWhile"), "plus"));
    let count = match f.pads.len() {
        0 => crate::i18n::tr("Aucune", "None").to_string(),
        1 => crate::i18n::tr("1 manette", "1 controller").to_string(),
        n => format!("{n} {}", crate::i18n::tr("manettes", "controllers")),
    };
    add("manettes", "pad", b("controllers"), count, b("upToFourOverUsb"), pads);
    let mut screen = Vec::new();
    if let Some(m) = &f.mode { screen.push(choice("mode", b("resolutionAndRefreshRate"), b("takesEffectAtTheNext"), m)) }
    if let Some(on) = f.cec { screen.push(switch("cec", b("tvRemote"), b("itControlsTheBoxWhich"), on)) }
    add("ecran", "displays", b("display"), f.display.clone(), b("theRaspberryPisHdmiOutput"), screen);
    let mut sound = Vec::new();
    if let Some(s) = &f.speakers { sound.push(choice("voies", b("speakers"), "", s)) }
    if let Some(on) = f.chime { sound.push(switch("allumage", b("startupSound"), b("aFewNotesWhenThe"), on)) }
    if !sound.is_empty() || f.more.iter().any(|m| m.0 == "son") { add("son", "sound", b("sound"), f.sound.clone(), b("soundGoesOutThroughHdmi"), sound) }
    let u = |k: &str| t(&format!("systemUpdate.{k}"));
    let other = [("v", f.other.as_str()), ("a", f.version.as_str())];
    let mut up = Vec::new();
    if let Some(on) = f.download { up.push(switch("auto", u("downloadNewVersions"), u("installingAlwaysWaitsForYou"), on)) }
    match f.slots {
        _ if !f.updates => up.push(info(b("version"), u("aRaspberryPi3Is"), &f.version)),
        Slots::Done => up.push(act("revenir", &tv("systemUpdate.goBackTo", &other), u("theBoxRestartsOnThe"), "retour")),
        Slots::Ready => {}
        Slots::Published => up.push(act("telecharger", &format!("{} {}", crate::i18n::tr("Télécharger la", "Download"), f.other), &f.progress.clone().unwrap_or_default(), "telecharger")),
        _ => up.push(act("chercher", u("checkForAVersion"), &f.progress.clone().unwrap_or_else(|| u("lastCheckJustNow").into()), "update")),
    }
    let state = match f.slots { Slots::Published => crate::i18n::tr("{} disponible", "{} available").replace("{}", &f.other), Slots::Ready => tv("systemUpdate.ready", &other), Slots::Failed => tv("systemUpdate.didNotStart2", &other), _ => u("upToDate").into() };
    add("maj", "update", b("update"), state, "", up);
    let tongue = t(if crate::i18n::english() { "language.english" } else { "language.francais" });
    let mut lang = vec![choice("lang", b("languageAndCountry").split(' ').next().unwrap_or(""), "", tongue), choice("pays", t("language.country"), "", &f.country)];
    if let Some(z) = &f.zone { lang.push(choice("zone", t("language.timeZone"), "", z)) }
    add("langue", "route", b("languageAndCountry"), format!("{tongue}, {}", f.country), b("wiFiTimeAndKeyboard"), lang);
    let who = match &f.account {
        _ if f.own_accounts => Vec::new(),
        Some((n, m)) => vec![info(n, m, ""), act("deco", b("signOut"), b("computersAddedHereStay"), "retour")],
        None => vec![act("compte", tx("link.home.connectAccount"), "", "suite")],
    };
    add("compte", "accounts", b("accounts"), f.account.as_ref().map_or(String::new(), |a| a.0.clone()), b("yourComputersFollowYouFrom"), who);
    let mut more = Vec::new();
    if let Some(on) = f.ssh { more.push(switch("ssh", b("sshAccess"), b("byKeyOnlyNeverBy"), on)) }
    more.extend([act("journal", b("sendTheLog"), b("aCodeToScanAnd"), "scan"), info(b("version"), &format!("KyberNow Link OS {}", f.version), &f.model)]);
    let ssh = f.ssh.map(|on| if on { crate::i18n::tr("SSH allumé", "SSH on") } else { crate::i18n::tr("SSH éteint", "SSH off") });
    add("avance", "help", b("advanced"), ssh.map_or_else(|| f.version.clone(), String::from), b("forThoseWhoWantTo"), more);
    add("eteindre", "power", b("power"), b("standbyRestartPowerOff").into(), b("standbyKeepsTheTvOff"), vec![act("veille", b("goToStandby"), "", "power"), act("redem", b("restart"), "", "update"), act("arret", b("powerOffTheBox"), "", "non")]);
    if let Some(r) = o.iter_mut().find(|r: &&mut Rubric| r.id == "maj") {
        r.warn = matches!(f.slots, Slots::Ready | Slots::Failed | Slots::Published);
        r.above = f.updates.then(|| versions(f));
    }
    for (id, l) in &f.more { if let Some(r) = o.iter_mut().find(|r| r.id == *id) { r.lines.push(l.clone()) } }
    o
}

fn player(i: usize) -> String {
    format!("{} {i}", crate::i18n::tr("Joueur", "Player"))
}
fn near(n: usize) -> String {
    use crate::i18n::tr;
    const FR: [&str; 9] = ["Un", "Deux", "Trois", "Quatre", "Cinq", "Six", "Sept", "Huit", "Neuf"];
    const EN: [&str; 9] = ["One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine"];
    let w = |l: [&str; 9]| l.get(n - 1).map_or_else(|| n.to_string(), |s| s.to_string());
    if crate::i18n::english() { format!("{} {} in range", w(EN), if n > 1 { "networks" } else { "network" }) } else { format!("{} {} {}", w(FR), if n > 1 { "réseaux" } else { "réseau" }, tr("à portée", "")) }
}

/// Deux versions sur la carte : les deux moitiés du bloc, l'une en service, l'autre à côté.
fn versions(f: &Facts) -> Html {
    let u = |k: &str| t(&format!("systemUpdate.{k}"));
    let (class, a, b) = match f.slots { Slots::Ready => ("prete", &f.version, &f.other), Slots::Done => ("ok", &f.version, &f.other), Slots::Failed => ("rate", &f.version, &f.other), Slots::Current | Slots::Published => ("", &f.version, &f.other) };
    // « À côté : la {v} », sans la version : elle se lit dessous.
    let beside = u("alongside").split('{').next().unwrap_or("").trim_end().trim_end_matches(" la").trim_end_matches([':', '\u{A0}', '\u{202F}', ' ']).to_string();
    let v = [("v", if f.slots == Slots::Done { a.as_str() } else { b.as_str() }), ("a", if f.slots == Slots::Done { b.as_str() } else { a.as_str() })];
    let said = match f.slots { Slots::Failed => tv("systemUpdate.didNotStart", &v), Slots::Done => tv("systemUpdate.isInstalled", &v), _ => String::new() };
    let text = match f.slots { Slots::Failed => tv("systemUpdate.theBoxWentBackTo", &v), Slots::Done => tv("systemUpdate.staysAlongsideJustInCase", &v), _ => u("theNewVersionInstallsNext").into() };
    let (left, right) = ("M7 0L42.275 0A1.2 1.2 0 0 1 43.123 2.049L2.049 43.123A1.2 1.2 0 0 1 0 42.275L0 7A7 7 0 0 1 7 0Z", "M48 5.725L48 41A7 7 0 0 1 41 48L5.725 48A1.2 1.2 0 0 1 4.877 45.951L45.951 4.877A1.2 1.2 0 0 1 48 5.725Z");
    html!(
        "<div class=\"lo-ab {}\"><svg viewBox=\"-1 -1 50 50\"><path class=\"h1\" d=\"{}\"></path><path class=\"h2\" d=\"{}\"></path><path class=\"tr\" d=\"M3.500 44.500L44.500 3.500\"></path></svg><div><small>{}</small><b>{}</b></div>{}</div><div class=\"lo-mt\">{}<p>{}</p>{}</div>{}",
        class, left, right, u("running"), a,
        when(!b.is_empty(), || html!("<div><small>{}</small><b>{}</b></div>", match f.slots { Slots::Failed => u("dropped").to_string(), Slots::Ready => u("readyToTry").into(), _ => beside }, b)),
        when(!said.is_empty(), || html!("<b>{}</b>", said)), text,
        when(f.slots == Slots::Ready, || html!("<p class=\"d2\">{}</p>", u("yourComputersWiFiControllers"))),
        when(f.slots == Slots::Ready, || html!("<div class=\"lo-ac\">{}{}</div>", plain("majgo", "pr", &tv("systemUpdate.restartOn", &v)), plain("majtard", "", u("later"))))
    )
}

/// Éteindre ou redémarrer : la question, et « Annuler » qui a le foyer.
pub fn confirm(k: &str) -> Html {
    let b = |k: &str| t(&format!("boxSettings.{k}"));
    let off = k == "arret";
    let (q, h, yes) = if off { ("powerOffTheBox2", "toSwitchItBackOn", "powerOff") } else { ("restartTheBox", "itComesBackByItself", "restart") };
    html!("<h2>{}</h2><p>{}</p><div class=\"sf-bts\">{}{}</div>", b(q), b(h), plain("oui", if off { "" } else { "pr" }, b(yes)), plain("non", "", b("cancel")))
}

// MARK: Le clavier à l'écran

/// Ce qui se tape à la croix, dans l'ordre des touches du pays.
#[derive(Clone, Debug, Default)]
pub struct Keyboard {
    /// Ce que l'on tape : l'app le retrouve dans sa réponse.
    pub what: &'static str,
    pub title: String,
    pub help: String,
    pub text: String,
    pub secret: bool,
    pub hidden: bool,
    pub upper: bool,
    pub symbols: bool,
    /// Des chiffres seulement.
    pub digits: bool,
    pub max: usize,
    pub wrong: bool,
}

pub fn keys(k: &Keyboard) -> &'static [&'static str] {
    if k.digits {
        &["123", "456", "789", "0"]
    } else if k.symbols {
        &["1234567890", "@#€%&*-+=", "()!?.,:;/_"]
    } else if crate::i18n::english() {
        &["qwertyuiop", "asdfghjkl-", "zxcvbnm'_."]
    } else {
        &["azertyuiop", "qsdfghjklm", "wxcvbn'-_."]
    }
}

pub fn keyboard(k: &Keyboard, p: Pad) -> Html {
    let b = |k: &str| t(&format!("keyboard.{k}"));
    let rows: Vec<Html> = keys(k).iter().map(|r| html!("<div class=\"kb-l\">{}</div>", r.chars().map(|c| plain(&format!("k-{c}"), "tc", &if k.upper { c.to_uppercase().to_string() } else { c.to_string() })).collect::<Vec<_>>())).collect();
    let shown = if k.text.is_empty() { Html("<i></i>".into()) } else if k.hidden { html!("{}", "•".repeat(k.text.chars().count())) } else if k.digits && k.text.len() > 3 { html!("{} {}", &k.text[..3], &k.text[3..]) } else { html!("{}", k.text) };
    let mut l = vec![hint(Button::A, "legend.select"), hint(Button::X, "keyboard.delete")];
    if !k.digits { l.push(hint(Button::Y, "keyboard.shift")) }
    l.extend([hint(Button::Start, "legend.continue"), hint(Button::B, "legend.back")]);
    html!(
        "<h2>{}</h2><p class=\"kb-a\" role=\"status\">{}</p><div class=\"kb-c {}\"><span class=\"kb-v\">{}</span>{}</div><div class=\"kb-t\">{}</div><div class=\"kb-l kb-b\">{}{}{}</div>{}",
        k.title,
        if k.help.is_empty() { b("aPhysicalKeyboardWorksToo").to_string() } else { k.help.clone() },
        if k.wrong { "faux" } else { "" },
        shown,
        k.secret.then(|| plain("k_voir", "ac kb-o", b(if k.hidden { "show" } else { "hide" }))),
        rows,
        when(!k.digits, || html!("{}{}{}", plain("k_num", "tc", b(if k.symbols { "abc" } else { "n123" })), plain("k_maj", if k.upper { "tc actif" } else { "tc" }, b("shift")), plain("k_esp", "tc esp", b("space")))),
        plain("k_eff", "tc", b("delete")),
        plain("k_ok", "tc pr", t("legend.continue")),
        legend(p, &l)
    )
}
