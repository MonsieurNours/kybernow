//! Une page de réglages à trois mètres ou dans les mains : les rubriques à gauche, la page à droite, la légende des boutons en
//! bas. Elle sert à la console portable (« Votre ordinateur », « Réglages de l'app ») et au boîtier KyberNow Link OS. Le
//! clavier à l'écran est ici aussi : dans l'ordre des touches du pays, tout à la croix.

use super::accueil::{Layer, item};
use super::manette::{Button, Hint, Pad, hint, legend};
use super::reglages::{Control, Row, Section, ready};
use super::{picto, when};
use crate::cristal::Html;
use crate::html;
use crate::textes::{fill, tx, txv};

/// Où en est la page : la rubrique ouverte et l'élément choisi (`r-<rubrique>`, ou la clé d'une ligne).
#[derive(Clone, Debug, Default)]
pub struct Room {
    pub section: String,
    pub focus: String,
}

/// Les deux versions que garde la carte d'un boîtier.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Halves {
    #[default]
    None,
    /// `(en service, à côté)`
    Ready(String, String),
    Done(String, String),
    Failed(String, String),
    UpToDate(String),
}

/// La page entière.
pub struct Sheet<'a> {
    pub title: &'a str,
    pub sub: &'a str,
    pub sections: &'a [Section],
    pub vars: &'a [(&'a str, &'a str)],
    pub room: &'a Room,
    pub halves: &'a Halves,
    pub pad: Pad,
}

fn b(k: &str) -> &'static str {
    tx(&format!("linkos.boxSettings.{k}"))
}
fn u(k: &str, v: &str, a: &str) -> String {
    txv(&format!("linkos.systemUpdate.{k}"), &[("v", v), ("a", a)])
}

impl Sheet<'_> {
    pub fn section(&self) -> Option<&Section> {
        self.sections.iter().find(|s| s.key == self.room.section)
    }
    fn say(&self, x: &str) -> String {
        fill(x, self.vars)
    }

    fn row(&self, r: &Row) -> Html {
        let (name, told) = (self.say(&r.label()), self.say(&r.told()));
        // Une phrase suffit, de loin.
        let told = if r.help.is_some() { told } else { told.split_inclusive(". ").next().unwrap_or("").trim_end().to_string() };
        let text = html!("<span><b>{}</b>{}</span>", name, when(!told.is_empty(), || html!("<small>{}</small>", told)));
        let f = self.room.focus.as_str();
        match &r.control {
            Control::Choice { on, .. } => item(r.key, html!("{}<em class=\"sp-v\"><i>‹</i>{}<i>›</i></em>", text, r.words().get(*on).cloned().unwrap_or_default()), "sp-l", f),
            Control::Switch(on) => item(r.key, html!("{}<em class=\"sp-v\">{}<span class=\"sp-i {}\"></span></em>", text, b(if *on { "on" } else { "off" }), if *on { "on" } else { "" }), "sp-l", f),
            Control::Action { .. } | Control::Slider { .. } => item(r.key, html!("{}<em class=\"sp-v\">{}</em>", text, picto(if r.icon.is_empty() { "suite" } else { r.icon })), "sp-l", f),
            Control::Fixed(v) => html!("<div class=\"sp-l sp-n\">{}{}</div>", text, when(!v.is_empty(), || html!("<em class=\"sp-v\">{}</em>", v))),
            Control::None => html!("<div class=\"sp-l sp-n\">{}</div>", text),
        }
    }

    /// Deux versions sur la carte : les deux moitiés du bloc, l'une en service, l'autre à l'essai.
    fn halves(&self) -> Html {
        let (class, now, other, tag) = match self.halves {
            Halves::Ready(a, z) => ("prete", a, z, u("readyToTry", "", "")),
            Halves::Failed(a, z) => ("rate", a, z, u("dropped", "", "")),
            Halves::Done(a, z) => ("ok", a, z, {
                // « À côté : la {v} », sans la version, qui se lit dessous.
                let x = tx("linkos.systemUpdate.alongside");
                let x = x.split('{').next().unwrap_or(x).trim_end();
                let x = x.strip_suffix(" la").or_else(|| x.strip_suffix(" the")).unwrap_or(x);
                x.trim_end_matches([':', ' ', '\u{a0}', '\u{202f}']).to_string()
            }),
            _ => return Html::default(),
        };
        let told = match self.halves {
            Halves::Ready(..) => html!("<b></b><p>{}</p><p class=\"d2\">{}</p>", u("theNewVersionInstallsNext", "", ""), u("yourComputersWiFiControllers", "", "")),
            Halves::Failed(a, z) => html!("<b>{}</b><p>{}</p>", u("didNotStart", z, ""), u("theBoxWentBackTo", z, a)),
            _ => html!("<b>{}</b><p>{}</p>", u("isInstalled", now, ""), u("staysAlongsideJustInCase", "", other)),
        };
        let f = self.room.focus.as_str();
        html!(
            "<div class=\"lo-ab {}\"><svg viewBox=\"-1 -1 50 50\"><path class=\"h1\" d=\"M7 0L42.275 0A1.2 1.2 0 0 1 43.123 2.049L2.049 43.123A1.2 1.2 0 0 1 0 42.275L0 7A7 7 0 0 1 7 0Z\"></path><path class=\"h2\" d=\"M48 5.725L48 41A7 7 0 0 1 41 48L5.725 48A1.2 1.2 0 0 1 4.877 45.951L45.951 4.877A1.2 1.2 0 0 1 48 5.725Z\"></path><path class=\"tr\" d=\"M3.5 44.5L44.5 3.5\"></path></svg><div><small>{}</small><b>{}</b></div><div><small>{}</small><b>{}</b></div></div><div class=\"lo-mt\">{}</div>{}",
            class, u("running", "", ""), now, tag, other, told,
            when(class == "prete", || html!("<div class=\"lo-ac\">{}{}</div>", item("majgo", html!("{}", u("restartOn", other, "")), "pr", f), item("majtard", html!("{}", u("later", "", "")), "", f)))
        )
    }

    /// La page de droite seule : elle s'efface quand une autre arrive.
    pub fn page(&self) -> Html {
        let Some(s) = self.section() else { return Html::default() };
        let l: Vec<Html> = s.rows.iter().filter(|r| ready(r.key)).map(|r| self.row(r)).collect();
        let special = match s.key { "boutons" => controls(), "boite" => self.halves(), _ => Html::default() };
        html!("<h2>{}</h2><p class=\"sp-a\">{}</p>{}{}", self.name(s), s.help.clone().unwrap_or_default(), special, l)
    }
    fn name(&self, s: &Section) -> String {
        s.name.clone().unwrap_or_else(|| self.say(tx(&format!("settings.section.{}.title", s.key))))
    }

    /// `turn` : la page de droite vient de changer (son heure, en remontant la liste) ; `since` : l'écran s'est ouvert.
    pub fn html(&self, since: f64, turn: Option<(f64, bool, Html)>) -> Html {
        let l: Vec<Html> = self.sections.iter().map(|s| item(
            &format!("r-{}", s.key),
            html!("{}<span><b>{}</b><small class=\"{}\">{}</small></span>", picto(s.icon), self.name(s), if s.warn { "av" } else { "" }, s.told.clone().unwrap_or_default()),
            if s.key == self.room.section { "sp-b actif" } else { "sp-b" }, &self.room.focus
        )).collect();
        let (moves, ghost) = match turn {
            Some((t, back, h)) => {
                let way = if back { "-1" } else { "1" };
                (html!("data-mouv=\"passe\" data-t=\"{}\" data-sens=\"{}\"", t, way), Some(html!("<div class=\"m-fantome\" data-mouv=\"fantome\" data-t=\"{}\" data-sens=\"{}\">{}</div>", t, way, h)))
            }
            None => (Html::default(), None),
        };
        html!(
            "<div class=\"sf-c\"><div class=\"sf sp\" role=\"dialog\" aria-label=\"{}\" data-mouv=\"ouvre\" data-t=\"{}\" data-items=\".sp-t,.sp-b,.sp-d>*\"><div class=\"sp-g\"><header class=\"sp-t\"><h1>{}</h1><p>{}</p></header><div class=\"sp-r\">{}</div></div><div class=\"sp-d\" {}>{}{}</div>{}<i class=\"m-front h\"></i></div></div>",
            self.title, since, self.title, self.sub, l, moves, self.page(), ghost, legend(self.pad, &[hint(Button::A, "select"), hint(Button::B, "back")])
        )
    }
}

/// Ce que fait chaque commande de la console, dessinée.
fn controls() -> Html {
    const CONSOLE: &str = "<svg class=\"dk-c\" viewBox=\"0 0 900 250\"><path class=\"f\" d=\"M92 26H808C858 26 884 58 884 112V150C884 206 850 232 806 226 770 221 752 214 720 214H180C148 214 130 221 94 226 50 232 16 206 16 150V112C16 58 42 26 92 26Z\"></path><rect class=\"e\" x=\"232\" y=\"42\" width=\"436\" height=\"160\" rx=\"6\"></rect><g class=\"n1\"><circle cx=\"196\" cy=\"92\" r=\"24\"></circle><circle cx=\"704\" cy=\"92\" r=\"24\"></circle><path d=\"M76 74h18v18h18v18H94v18H76v-18H58V92h18z\"></path><circle cx=\"792\" cy=\"70\" r=\"11\"></circle><circle cx=\"792\" cy=\"118\" r=\"11\"></circle><circle cx=\"768\" cy=\"94\" r=\"11\"></circle><circle cx=\"816\" cy=\"94\" r=\"11\"></circle><path d=\"M50 12H170V22H50zM730 12H850V22H730z\"></path></g><rect class=\"n2\" x=\"664\" y=\"136\" width=\"66\" height=\"66\" rx=\"9\" transform=\"translate(14 0)\"></rect><rect class=\"x\" x=\"156\" y=\"136\" width=\"66\" height=\"66\" rx=\"9\"></rect><path class=\"n3\" d=\"M232 42h436v7H232z\"></path><g class=\"n5\"><path d=\"M18 128h9v26h-9zM18 160h9v26h-9zM873 128h9v26h-9zM873 160h9v26h-9z\"></path></g></svg>";
    let k = |k: &str| tx(&format!("linkos.handheldSettings.{k}"));
    let l: Vec<Html> = [("sticksDPadAB", "yourComputersController"), ("rightTouchpad", "theMousePressToClick"), ("touchscreen", "theMouseATouchAt"), ("l1R1StartSelect", "theSessionMenu"), ("backButtonsL4R4L5", "nothingAtFirstTheConsole"), ("gyroscope", "notSentToTheComputer")].iter().enumerate().map(|(i, (a, z))| html!("<div class=\"n{}\"><dt>{}</dt><dd>{}</dd></div>", i + 1, k(a), k(z))).collect();
    html!("{}<dl class=\"dk-b\">{}</dl>", Html(CONSOLE.into()), l)
}

// MARK: Ce que règlent la console portable et le boîtier

/// Les réglages propres à une console portable.
#[derive(Clone, Debug, Default)]
pub struct Handheld {
    /// 0 : auto, 1 : bureau, 2 : portable, 3 : salon.
    pub interface: usize,
    /// Reprendre la session au réveil.
    pub resume: bool,
    pub account: Option<(String, String)>,
    pub version: String,
    /// L'app sait dire d'où elle se met à jour (Flatpak, en mode Bureau).
    pub flatpak: bool,
}

fn part(key: &'static str, icon: &'static str, name: &str, told: String, help: &str, rows: Vec<Row>) -> Section {
    Section { key, icon, scope: super::reglages::Scope::App, rows, name: Some(name.into()), told: Some(told), help: Some(help.into()), warn: false }
}

/// « Réglages de l'app », sur une console portable.
pub fn handheld(h: &Handheld) -> Vec<Section> {
    let k = |k: &str| tx(&format!("linkos.handheldSettings.{k}"));
    let modes: Vec<String> = ["auto", "desktop", "handheld", "livingRoom"].iter().map(|m| k(m).to_string()).collect();
    let language = crate::i18n::english() as usize;
    vec![
        part("interface", "ecran", k("interface"), modes[h.interface.min(3)].clone(), k("autoSwitchesToTheTv"), vec![Row::choice("interface", h.interface).values(modes).named(k("interface"), ""), Row::switch("reprise", h.resume).named(k("afterSleep"), k("resumeTheSessionWhenThe"))]),
        part("boutons", "pad", k("consoleButtons"), k("whatEachControlDoes").into(), k("inASessionEverythingGoes"), vec![Row::action("vers").icon("biais").named(k("changeItOnTheConsole"), k("opensKybernowLinksControllerLayout"))]),
        part("general", "reglages", k("general"), tx(&format!("settings.value.langue.{language}")).into(), "", vec![Row::choice("langue", language).named(tx("settings.setting.langue.label"), ""), Row::action("etapes").named(tx("linkos.library.inTheLibrary"), tx("linkos.library.addItToTheConsoles"))]),
        part("compte", "accounts", k("accounts"), h.account.as_ref().map_or(String::new(), |a| a.0.clone()), b("yourComputersFollowYouFrom"), account_rows(&h.account)),
        part("maj", "update", k("update"), txv("linkos.handheldSettings.upToDate", &[("version", &h.version)]), if h.flatpak { k("kybernowLinkIsUpdatedThrough") } else { "" }, vec![Row { control: Control::Fixed(h.version.clone()), ..Row::new("version") }.named(b("version"), ""), Row::action("chercher").icon("update").named(tx("linkos.systemUpdate.checkForAVersion"), tx("linkos.systemUpdate.lastCheckJustNow"))]),
    ]
}
fn account_rows(a: &Option<(String, String)>) -> Vec<Row> {
    match a {
        Some((n, m)) => vec![Row::new("compte").named(n, m), Row::action("deconnecter").icon("retour").named(b("signOut"), b("computersAddedHereStay"))],
        None => vec![Row::action("connecter").icon("accounts").named(tx("link.start.account.connectAnAccount"), "")],
    }
}

/// Un boîtier KyberNow Link OS.
#[derive(Clone, Debug, Default)]
pub struct Appliance {
    /// 0 : salon, 1 : bureau.
    pub usage: usize,
    pub name: String,
    /// « Câble, 1 Gbit/s » ; `None` : aucun réseau. Puis le branchement et son débit, et l'adresse.
    pub network: Option<String>,
    pub cable: Option<String>,
    pub address: String,
    pub wifi: String,
    pub pads: Vec<String>,
    /// 0 : auto, puis les modes de l'écran.
    pub mode: usize,
    pub modes: Vec<String>,
    pub mode_now: String,
    pub cec: bool,
    pub voices: usize,
    /// « HDMI 5.1 »
    pub sound: String,
    pub chime: bool,
    pub halves: Halves,
    pub automatic: bool,
    pub country: String,
    pub zone: Option<String>,
    pub account: Option<(String, String)>,
    pub ssh: bool,
    pub ssh_now: String,
    pub board: String,
    pub version: String,
}

/// Ses réglages.
pub fn appliance(a: &Appliance) -> Vec<Section> {
    let language = crate::i18n::english() as usize;
    let read = |key, n: &str, told: &str, v: &str| Row { control: Control::Fixed(v.into()), ..Row::new(key) }.named(n, told);
    let mut language_rows = vec![Row::choice("langue", language).named(b("languageAndCountry").split(' ').next().unwrap_or(""), ""), Row::choice("pays", 0).values(vec![a.country.clone()]).named(tx("linkos.language.country"), "")];
    if let Some(z) = &a.zone { language_rows.push(Row::choice("fuseau", 0).values(vec![z.clone()]).named(tx("linkos.language.timeZone"), "")) }
    let mut network = Vec::new();
    if let Some(c) = &a.cable { network.push(read("cable", tx("linkos.network.connectedByCable"), c, "")) }
    network.push(Row::action("wifi").named(b("chooseAWiFiNetwork"), &a.wifi));
    if !a.address.is_empty() { network.push(read("adresse", b("addressOfTheBox"), "", &a.address)) }
    let mut pads: Vec<Row> = a.pads.iter().enumerate().map(|(i, p)| read("joueur", p, &if i == 0 { b("player1").to_string() } else { b("player1").replace('1', &(i + 1).to_string()) }, "")).collect();
    pads.push(Row::action("associer").icon("plus").named(b("pairAController"), b("acceptedWithoutACodeWhile")));
    let (state, warn) = match &a.halves { Halves::Ready(_, v) => (u("ready", v, ""), true), Halves::Failed(_, v) => (u("didNotStart2", v, ""), true), _ => (u("upToDate", "", ""), false) };
    let mut update = vec![Row::switch("majauto", a.automatic).named(u("downloadNewVersions", "", ""), u("installingAlwaysWaitsForYou", "", ""))];
    match &a.halves {
        Halves::Done(_, old) => update.push(Row::action("revenir").icon("retour").named(u("goBackTo", old, ""), u("theBoxRestartsOnThe", "", ""))),
        Halves::Ready(..) => {}
        _ => update.push(Row::action("chercher").icon("update").named(u("checkForAVersion", "", ""), u("lastCheckJustNow", "", ""))),
    }
    let mut modes = vec![b("auto").to_string()];
    modes.extend(a.modes.iter().cloned());
    vec![
        part("usage", "tv", b("use"), b(if a.usage == 1 { "deskKeyboardAndMouse" } else { "livingRoomController" }).into(), b("inTheLivingRoomEverything"), vec![Row::choice("usage", a.usage).values(vec![b("livingRoom").into(), b("desk").into()]).named(b("interface"), ""), Row::action("nom").icon("stylet").named(tx("linkos.place.nameOfTheBox"), format!("{} · {}", a.name, b("theNameTheTvAnd")))]),
        part("reseau", "network", b("network"), a.network.clone().unwrap_or_else(|| b("noNetwork").into()), b("theCableIsUsedAs"), network),
        part("manettes", "pad", b("controllers"), match a.pads.len() { 0 => tx("link.tv.home.controllers.none").into(), 1 => tx("link.tv.home.controllers.one").into(), n => tx("link.tv.home.controllers.one").replace('1', &n.to_string()) + if crate::i18n::english() { "s" } else { "s" } }, b("upToFourOverUsb"), pads),
        part("ecran", "displays", b("display"), a.mode_now.clone(), b("theRaspberryPisHdmiOutput"), vec![Row::choice("mode", a.mode).values(modes).named(b("resolutionAndRefreshRate"), b("takesEffectAtTheNext")), Row::switch("cec", a.cec).named(b("tvRemote"), b("itControlsTheBoxWhich"))]),
        part("son", "sound", b("sound"), a.sound.clone(), b("soundGoesOutThroughHdmi"), vec![Row::choice("voies", a.voices).named(b("speakers"), ""), Row::switch("allumage", a.chime).named(b("startupSound"), b("aFewNotesWhenThe"))]),
        Section { warn, ..part("boite", "update", b("update"), state, "", update) },
        part("langue", "route", b("languageAndCountry"), format!("{}, {}", tx(&format!("settings.value.langue.{language}")), a.country), b("wiFiTimeAndKeyboard"), language_rows),
        part("compte", "accounts", b("accounts"), a.account.as_ref().map_or(String::new(), |x| x.0.clone()), b("yourComputersFollowYouFrom"), account_rows(&a.account)),
        part("avance", "help", b("advanced"), a.ssh_now.clone(), b("forThoseWhoWantTo"), vec![Row::switch("ssh", a.ssh).named(b("sshAccess"), b("byKeyOnlyNeverBy")), Row::action("journal").icon("scan").named(b("sendTheLog"), b("aCodeToScanAnd")), read("version", b("version"), &format!("KyberNow Link OS {}", a.version), &a.board)]),
        part("eteindre", "power", b("power"), b("standbyRestartPowerOff").into(), b("standbyKeepsTheTvOff"), vec![Row::action("veille").icon("power").named(b("goToStandby"), ""), Row::action("redemarrer").icon("update").named(b("restart"), ""), Row::action("arret").icon("non").named(b("powerOffTheBox"), "")]),
    ]
}

// MARK: Le clavier à l'écran

#[derive(Clone, Debug, Default)]
pub struct Keys {
    /// À quoi sert ce qui se tape : l'app le reçoit avec le texte (`recherche`, `nom`, `code`…).
    pub what: &'static str,
    pub title: String,
    pub help: String,
    pub text: String,
    pub secret: bool,
    pub reveal: bool,
    /// Rien que des chiffres : un code.
    pub digits: bool,
    pub upper: bool,
    pub numbers: bool,
    pub most: usize,
    pub error: Option<String>,
    pub focus: String,
}

/// Les rangées de touches.
pub fn rows_of(k: &Keys) -> Vec<&'static str> {
    if k.digits { return vec!["123", "456", "789", "0"] }
    if k.numbers { return vec!["1234567890", "@#€%&*-+=", "()!?.,:;/_"] }
    if crate::i18n::english() { vec!["qwertyuiop", "asdfghjkl-", "zxcvbnm'_."] } else { vec!["azertyuiop", "qsdfghjklm", "wxcvbn'-_."] }
}

pub fn keyboard(k: &Keys, pad: Pad) -> Layer {
    let kb = |x: &str| tx(&format!("linkos.keyboard.{x}"));
    let f = k.focus.as_str();
    let rows: Vec<Html> = rows_of(k).iter().map(|r| {
        let l: Vec<Html> = r.chars().map(|c| { let up: String = if k.upper { c.to_uppercase().collect() } else { c.to_string() }; item(&format!("k-{c}"), html!("{}", up), "tc", f) }).collect();
        html!("<div class=\"kb-l\">{}</div>", l)
    }).collect();
    let text = if k.text.is_empty() { Html("<i></i>".into()) } else if k.secret && !k.reveal { html!("{}", "•".repeat(k.text.chars().count())) } else if k.digits && k.text.chars().count() > 3 { let cut = k.text.char_indices().nth(3).map_or(k.text.len(), |c| c.0); html!("{} {}", &k.text[..cut], &k.text[cut..]) } else { html!("{}", k.text) };
    let key = |id: &str, t: &str, c: &str| item(id, html!("{}", t), c, f);
    let more = when(!k.digits, || html!("{}{}{}", key("k_num", kb(if k.numbers { "abc" } else { "n123" }), "tc"), key("k_maj", kb("shift"), if k.upper { "tc actif" } else { "tc" }), key("k_esp", kb("space"), "tc esp")));
    let mut l = vec![hint(Button::A, "select"), Hint { button: Button::X, text: kb("delete").into(), long: false, end: false }];
    if !k.digits { l.push(Hint { button: Button::Y, text: kb("shift").into(), long: false, end: false }) }
    l.extend([hint(Button::Start, "continue"), hint(Button::B, "back")]);
    Layer {
        class: if k.digits { "dia kb court" } else { "dia kb" }.into(),
        veil: true,
        body: html!(
            "<h2>{}</h2><p class=\"kb-a\" role=\"status\">{}</p><div class=\"kb-c {}\"><span class=\"kb-v\">{}</span>{}</div><div class=\"kb-t\">{}</div><div class=\"kb-l kb-b\">{}{}{}</div>{}",
            k.title, k.error.clone().unwrap_or_else(|| if k.help.is_empty() { kb("aPhysicalKeyboardWorksToo").into() } else { k.help.clone() }), if k.error.is_some() { "faux" } else { "" }, text,
            when(k.secret, || key("k_voir", kb(if k.reveal { "hide" } else { "show" }), "ac kb-o")), rows, more, key("k_eff", kb("delete"), "tc"), key("k_ok", tx("linkos.legend.continue"), "tc pr"), legend(pad, &l)
        ),
    }
}
