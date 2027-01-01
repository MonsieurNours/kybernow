//! Une page de réglages dans les mains, sur une console portable : « Votre ordinateur » et « Réglages de l'app ». La page et
//! ses lignes sont celles du boîtier (boitier.rs) ; ici, les réglages deviennent ces lignes.

use super::boitier::{Line, Rubric, legend_of, settings};
use super::manette::Pad;
use super::reglages::{ComputerSettings, Control, Row, Section, ready};
use crate::cristal::Html;
use crate::html;
use crate::textes::{fill, tx, txv};

/// Où en est la page : la rubrique ouverte et l'élément choisi (`r-<rubrique>`, ou la clé d'une ligne).
#[derive(Clone, Debug, Default)]
pub struct Room {
    pub section: String,
    pub focus: String,
}

/// La page entière.
pub struct Sheet<'a> {
    pub title: &'a str,
    pub sub: &'a str,
    pub sections: &'a [Section],
    pub vars: &'a [(&'a str, &'a str)],
    pub room: &'a Room,
    pub pad: Pad,
}

fn b(k: &str) -> &'static str {
    tx(&format!("linkos.boxSettings.{k}"))
}

impl Sheet<'_> {
    fn row(&self, r: &Row) -> Line {
        let (id, name, told) = (r.key.to_string(), fill(&r.label(), self.vars), fill(&r.told(), self.vars));
        // Une phrase suffit, à bout de bras.
        let end = told.match_indices('.').find(|(i, _)| told[i + 1..].starts_with(char::is_whitespace)).map_or(told.len(), |x| x.0 + 1);
        let help = if r.help.is_some() { told } else { told[..end].to_string() };
        match &r.control {
            Control::Choice { on, .. } => Line::Choice { id, name, help, value: r.words().get(*on).map(|w| if r.key == "hz" && *on > 0 { format!("{w} Hz") } else { w.clone() }).unwrap_or_default() },
            Control::Slider { at, .. } => Line::Choice { id, name, help, value: if r.key == "debit" { format!("{at} Mbit/s") } else { super::reglages::percent(*at as u32) } },
            Control::Switch(on) => Line::Switch { id, name, help, on: *on },
            Control::Action { .. } => Line::Act { id, name, help, icon: if r.icon.is_empty() { "suite" } else { r.icon } },
            Control::Text(_) => Line::Act { id, name, help, icon: "stylet" },
            Control::Fixed(value) => Line::Info { name, help, value: value.clone() },
            Control::None => Line::Info { name, help, value: String::new() },
        }
    }
    fn rubrics(&self) -> Vec<Rubric> {
        self.sections.iter().map(|s| Rubric {
            id: s.key,
            name: s.name.clone().unwrap_or_else(|| fill(tx(&format!("settings.section.{}.title", s.key)), self.vars)),
            state: s.told.clone().unwrap_or_default(),
            icon: s.icon,
            warn: s.warn,
            help: s.help.clone().unwrap_or_default(),
            above: (s.key == "boutons").then(controls),
            lines: s.rows.iter().filter(|r| ready(r.key)).map(|r| self.row(r)).collect(),
        }).collect()
    }
    /// `since` : l'écran s'est ouvert ; `turn` : l'heure où la page de droite a changé, en remontant ou non.
    pub fn html(&self, since: f64, turn: Option<(f64, bool)>) -> Html {
        let l = self.rubrics();
        let at = l.iter().position(|r| r.id == self.room.section).unwrap_or(0);
        let mut page = settings(self.title, self.sub, &l, at).0;
        if let Some((t, back)) = turn { page = page.replacen("<div class=\"sp-d\"", &format!("<div class=\"sp-d\" data-mouv=\"passe\" data-t=\"{t}\" data-sens=\"{}\" data-items=\"none\"", if back { -1 } else { 1 }), 1) }
        html!(
            "<div class=\"sf-c\"><div class=\"sf sp\" role=\"dialog\" aria-label=\"{}\" data-mouv=\"ouvre\" data-t=\"{}\" data-items=\".sp-t,.sp-b,.sp-d>*\">{}{}<i class=\"m-front h\"></i></div></div>",
            self.title, since, Html(page), legend_of(None, self.pad)
        )
    }
}

/// « Votre ordinateur » sur une console : d'abord ce qui y sert, puis `all`, toutes les rubriques de la page.
pub fn portable(s: &ComputerSettings, all: bool) -> Vec<Section> {
    const KEPT: [(&str, &str, &str, &str); 5] = [
        ("image", "displays", "picture", "couleurs def hz adaptatif agrandir"),
        ("son", "sound", "soundAndMicrophone", "voies micro"),
        ("commandes", "pad", "controls", "manette souris"),
        ("connexion", "route", "connection", "transport reconnexion"),
        ("veille", "power", "sleepAndWake", "reveil eveille"),
    ];
    if all { return s.sections.iter().filter(|s| s.rows.iter().any(|r| ready(r.key))).cloned().collect() }
    let rows: Vec<&Row> = s.sections.iter().flat_map(|x| &x.rows).collect();
    KEPT.iter().filter_map(|(key, icon, name, keys)| {
        let mut l: Vec<Row> = keys.split(' ').filter_map(|k| rows.iter().find(|r| r.key == k).map(|r| (*r).clone())).collect();
        if *key == "veille" {
            if let Some(r) = l.iter_mut().find(|r| r.key == "reveil") { r.icon = "power" }
            l.push(Row::action("plus").named(tx("linkos.computerSettings.allSettingsForThisComputer"), tx("linkos.computerSettings.applicationsGuestsLendingRecordingsUpdates")));
        }
        let told = s.sections.iter().find(|x| x.key == *key).and_then(|x| x.told.clone());
        (!l.is_empty()).then(|| Section { key, icon, rows: l, name: Some(tx(&format!("linkos.computerSettings.{name}")).into()), told, ..Section::default() })
    }).collect()
}

/// Ce que fait chaque commande de la console, dessinée.
fn controls() -> Html {
    const CONSOLE: &str = "<svg class=\"dk-c\" viewBox=\"0 0 900 250\"><path class=\"f\" d=\"M92 26H808C858 26 884 58 884 112V150C884 206 850 232 806 226 770 221 752 214 720 214H180C148 214 130 221 94 226 50 232 16 206 16 150V112C16 58 42 26 92 26Z\"></path><rect class=\"e\" x=\"232\" y=\"42\" width=\"436\" height=\"160\" rx=\"6\"></rect><g class=\"n1\"><circle cx=\"196\" cy=\"92\" r=\"24\"></circle><circle cx=\"704\" cy=\"92\" r=\"24\"></circle><path d=\"M76 74h18v18h18v18H94v18H76v-18H58V92h18z\"></path><circle cx=\"792\" cy=\"70\" r=\"11\"></circle><circle cx=\"792\" cy=\"118\" r=\"11\"></circle><circle cx=\"768\" cy=\"94\" r=\"11\"></circle><circle cx=\"816\" cy=\"94\" r=\"11\"></circle><path d=\"M50 12H170V22H50zM730 12H850V22H730z\"></path></g><rect class=\"n2\" x=\"664\" y=\"136\" width=\"66\" height=\"66\" rx=\"9\" transform=\"translate(14 0)\"></rect><rect class=\"x\" x=\"156\" y=\"136\" width=\"66\" height=\"66\" rx=\"9\"></rect><path class=\"n3\" d=\"M232 42h436v7H232z\"></path><g class=\"n5\"><path d=\"M18 128h9v26h-9zM18 160h9v26h-9zM873 128h9v26h-9zM873 160h9v26h-9z\"></path></g></svg>";
    let k = |k: &str| tx(&format!("linkos.handheldSettings.{k}"));
    let l: Vec<Html> = [("sticksDPadAB", "yourComputersController"), ("rightTouchpad", "theMousePressToClick"), ("touchscreen", "theMouseATouchAt"), ("l1R1StartSelect", "theSessionMenu"), ("backButtonsL4R4L5", "nothingAtFirstTheConsole"), ("gyroscope", "notSentToTheComputer")].iter().enumerate().map(|(i, (a, z))| html!("<div class=\"n{}\"><dt>{}</dt><dd>{}</dd></div>", i + 1, k(a), k(z))).collect();
    html!("{}<dl class=\"dk-b\">{}</dl>", Html(CONSOLE.into()), l)
}

// MARK: Ce que règle la console portable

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
    /// Ce que cette app ne fait pas, et ce qu'elle a de plus : dans la rubrique de même clé, ou une de plus.
    pub hidden: Vec<&'static str>,
    pub more: Vec<Section>,
}

fn part(key: &'static str, icon: &'static str, name: &str, told: String, help: &str, rows: Vec<Row>) -> Section {
    Section { key, icon, scope: super::reglages::Scope::App, rows, name: Some(name.into()), told: Some(told), help: Some(help.into()), warn: false }
}

/// « Réglages de l'app », sur une console portable.
pub fn handheld(h: &Handheld) -> Vec<Section> {
    let k = |k: &str| tx(&format!("linkos.handheldSettings.{k}"));
    let modes: Vec<String> = ["auto", "desktop", "handheld", "livingRoom"].iter().map(|m| k(m).to_string()).collect();
    let language = crate::i18n::english() as usize;
    let mut l = vec![
        part("interface", "ecran", k("interface"), modes[h.interface.min(3)].clone(), k("autoSwitchesToTheTv"), vec![Row::choice("interface", h.interface).values(modes).named(k("interface"), ""), Row::switch("reprise", h.resume).named(k("afterSleep"), k("resumeTheSessionWhenThe"))]),
        part("boutons", "pad", k("consoleButtons"), k("whatEachControlDoes").into(), k("inASessionEverythingGoes"), vec![Row::action("vers").icon("biais").named(k("changeItOnTheConsole"), k("opensKybernowLinksControllerLayout"))]),
        part("general", "reglages", k("general"), tx(&format!("settings.value.langue.{language}")).into(), "", vec![Row::choice("langue", language).named(tx("settings.setting.langue.label"), ""), Row::action("etapes").named(tx("linkos.library.inTheLibrary"), tx("linkos.library.addItToTheConsoles"))]),
        part("compte", "accounts", k("accounts"), h.account.as_ref().map_or(String::new(), |a| a.0.clone()), b("yourComputersFollowYouFrom"), account_rows(&h.account)),
        part("maj", "update", k("update"), txv("linkos.handheldSettings.upToDate", &[("version", &h.version)]), if h.flatpak { k("kybernowLinkIsUpdatedThrough") } else { "" }, vec![Row { control: Control::Fixed(h.version.clone()), ..Row::new("version") }.named(b("version"), ""), Row::action("chercher").icon("update").named(tx("linkos.systemUpdate.checkForAVersion"), tx("linkos.systemUpdate.lastCheckJustNow"))]),
    ];
    for x in &mut l { x.rows.retain(|r| !h.hidden.contains(&r.key)) }
    for m in &h.more {
        match l.iter_mut().find(|x| x.key == m.key) { Some(x) => x.rows.extend(m.rows.iter().cloned()), None => l.push(m.clone()) }
    }
    l
}
fn account_rows(a: &Option<(String, String)>) -> Vec<Row> {
    match a {
        Some((n, m)) => vec![Row::new("compte").named(n, m), Row::action("deconnecter").icon("retour").named(b("signOut"), b("computersAddedHereStay"))],
        None => vec![Row::action("connecter").icon("accounts").named(tx("link.start.account.connectAnAccount"), "")],
    }
}
