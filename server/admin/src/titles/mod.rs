//! Les jeux et les apps de l'ordinateur, montrés à l'accueil de KyberNow Link
//! (docs/titres.md).
//!
//! Le catalogue de `launch.rs` donne les apps et les lanceurs ; ce module y
//! ajoute les jeux de Steam, Epic, GOG et Ubisoft Connect, lus dans les
//! fichiers et le registre **avec le compte de l'utilisateur**, comme le reste
//! du catalogue (l'agent sous Windows, Admin lui-même ailleurs). Rien n'est
//! demandé à un service.
//!
//! Un appareil ne reçoit que des identifiants, des noms et des images. Il
//! renvoie un identifiant ; [`Title::launch`] ou une nouvelle lecture de la
//! bibliothèque ([`open`]) dit comment lancer. Aucun titre dans les journaux.

pub mod api;
pub mod book;
mod epic;
pub mod files;
mod gog;
mod heroic;
pub mod open;
pub mod pictures;
mod places;
pub mod procs;
mod registry;
pub mod steam;
#[cfg(test)]
mod titles_tests;
mod ubisoft;
mod vdf;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub use places::{Places, signature};

use crate::launch::{AppEntry, Catalogue, Launch, LaunchKind, icon_name};

/// Titres montrés au plus ; qui reste au-delà : [`book::Book::choose`].
pub const MAX_TITLES: usize = 1000;
/// Jeux que l'on accepte de trouver.
pub const MAX_FOUND: usize = 4000;
const MAX_NAME: usize = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Steam,
    Epic,
    Gog,
    Ubisoft,
    App,
}

impl Source {
    pub fn key(self) -> &'static str {
        match self {
            Source::Steam => "steam",
            Source::Epic => "epic",
            Source::Gog => "gog",
            Source::Ubisoft => "ubisoft",
            Source::App => "app",
        }
    }

    /// Le lanceur, tel qu'on le nomme.
    pub fn launcher(self) -> &'static str {
        match self {
            Source::Steam => "Steam",
            Source::Epic => "Epic Games",
            Source::Gog => "GOG Galaxy",
            Source::Ubisoft => "Ubisoft Connect",
            Source::App => "",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Game,
    App,
}

/// Comment ouvrir un jeu. Ne sort jamais de l'ordinateur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Open {
    /// L'adresse de son lanceur.
    Uri(String),
    Program { path: PathBuf, args: Option<String>, dir: Option<PathBuf> },
}

/// D'où vient une image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picture {
    Cover(PathBuf),
    /// Un programme, dont le système donne l'icône.
    Icon(PathBuf),
}

/// Un jeu trouvé dans la bibliothèque d'un lanceur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub id: String,
    pub source: Source,
    pub name: String,
    pub open: Open,
    /// Le lanceur qui l'ouvre, s'il n'est pas celui de sa boutique (Heroic).
    pub launcher: Option<&'static str>,
    /// Son dossier : un programme qui y tourne est ce jeu.
    pub dir: Option<PathBuf>,
    /// Ses images possibles, la meilleure d'abord.
    pub pictures: Vec<Picture>,
    /// Lancé pour la dernière fois, d'après son lanceur (secondes Unix).
    pub played: Option<u64>,
    /// Une mise à jour attend.
    pub updating: bool,
}

impl Found {
    /// `None` : identifiant ou nom inutilisable.
    fn new(source: Source, id: &str, name: &str, open: Open) -> Option<Found> {
        let (id, name) = (format!("{}-{id}", source.key()), clean_name(name)?);
        is_id(&id).then_some(Found { id, source, name, open, launcher: None, dir: None, pictures: Vec::new(), played: None, updating: false })
    }
}

/// Un jeu, tel que l'agent le rend à Admin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Game {
    pub id: String,
    pub source: Source,
    pub name: String,
    /// Fichier d'image dans le dossier de l'agent (`pictures::is_name`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub played: Option<u64>,
}

/// Un titre du catalogue d'Admin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Title {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub source: Source,
    /// Image servie (`pictures::is_name`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// Ni jeu ni app dont on se sert tous les jours : caché tant qu'on ne le montre pas.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub minor: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub played: Option<u64>,
    /// Une app, un lanceur : ce que `launch.rs` ouvre. Absent d'un jeu, relu
    /// dans sa bibliothèque au moment de le lancer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch: Option<Launch>,
    /// Un lanceur, gardé quand il y a trop de titres.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub launcher: bool,
    /// Les autres identifiants du même titre : le raccourci d'un jeu, ou le jeu
    /// d'un raccourci. Cacher l'un cache les autres.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
}

/// `A-Z a-z 0-9 . _ -` : ce qui peut entrer dans l'adresse d'un lanceur.
pub fn plain(value: &str) -> bool {
    (1..=128).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// Un identifiant de titre, tel que l'app l'envoie.
pub fn is_id(id: &str) -> bool {
    plain(id) && id.contains('-')
}

/// Un nom affichable : une ligne, sans caractère de contrôle ni d'inversion du
/// sens d'écriture.
pub fn clean_name(name: &str) -> Option<String> {
    let unseen = |c: char| c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}');
    let name: String = name.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|c| !unseen(*c)).collect();
    let name: String = name.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ").chars().take(MAX_NAME).collect();
    let name = name.trim().to_string();
    (!name.is_empty()).then_some(name)
}

/// Un nom pour comparer : sans casse, espaces, ponctuation ni marque (™, ®).
pub fn same_name(name: &str) -> String {
    let key: String = name.to_lowercase().chars().filter(|c| c.is_alphanumeric() || matches!(c, '+' | '#')).collect();
    if key.is_empty() { name.trim().to_lowercase() } else { key }
}

/// Le jeu qu'ouvre un raccourci, quand son adresse est celle d'un lanceur.
fn shortcut_to(a: &AppEntry) -> Option<String> {
    let after = |text: &str, key: &str| {
        let at = text.to_ascii_lowercase().find(key)? + key.len();
        Some(text.get(at..)?.to_string())
    };
    let digits = |s: String| s.chars().take_while(char::is_ascii_digit).collect::<String>();
    [Some(&a.id), a.exe.as_ref()].into_iter().flatten().find_map(|text| {
        let id = ["steam://rungameid/", "steam://run/"]
            .iter()
            .find_map(|k| after(text, k))
            .map(|r| format!("steam-{}", digits(r)))
            .or_else(|| after(text, "uplay://launch/").map(|r| format!("ubisoft-{}", digits(r))))
            .or_else(|| {
                let app = after(text, "com.epicgames.launcher://apps/")?;
                let app = app.split('?').next()?.replace("%3A", ":").replace("%3a", ":");
                Some(format!("epic-{}", app.rsplit(':').next()?))
            })?;
        is_id(&id).then_some(id).filter(|id| !id.ends_with('-'))
    })
}

/// Les entrées de menu qui ne sont pas des apps que l'on ouvre depuis un canapé.
fn is_minor(id: &str, name: &str) -> bool {
    const WORDS: [&str; 16] = [
        "uninstall", "désinstall", "desinstall", "readme", "read me", "lisez", "manual", "manuel", "release notes", "notes de version", "documentation", "license", "licence", "website", "site web", "faq",
    ];
    // Outils de Windows (System32, SysWOW64, Windows) et liens du menu Démarrer.
    const SYSTEM: [&str; 4] = ["{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}", "{D65231B0-B2F1-4857-A4CE-A8E7C6EA7D27}", "{F38BF404-1D43-42F2-9305-67DE0B28FC23}", "Microsoft.AutoGenerated."];
    let name = name.to_lowercase();
    WORDS.iter().any(|w| name.contains(w)) || SYSTEM.iter().any(|s| id.starts_with(s))
}

/// KyberNow ne se propose pas lui-même.
fn is_us(id: &str, name: &str) -> bool {
    name.to_lowercase().starts_with("kybernow") || id.starts_with("fr.leslignesclaires.")
}

/// Les titres trouvés, chacun une fois.
#[derive(Default)]
struct List {
    out: Vec<Title>,
    /// Identifiants, et noms (précédés d'un zéro), de chacun.
    at: std::collections::HashMap<String, usize>,
}

impl List {
    /// Déjà là, sous un de ses identifiants ou sous son nom : le premier reste,
    /// et retient les identifiants de l'autre.
    fn add(&mut self, t: Title) {
        if !is_id(&t.id) {
            return;
        }
        let name = format!("\0{}", same_name(&t.name));
        let ids: Vec<String> = std::iter::once(t.id.clone()).chain(t.also.iter().cloned()).collect();
        let known = ids.iter().chain([&name]).find_map(|k| self.at.get(k)).copied();
        let i = known.unwrap_or(self.out.len());
        match self.out.get_mut(i) {
            Some(first) => {
                for id in &ids {
                    if *id != first.id && !first.also.contains(id) {
                        first.also.push(id.clone());
                    }
                }
            }
            None => self.out.push(t),
        }
        for key in ids.into_iter().chain([name]) {
            self.at.entry(key).or_insert(i);
        }
    }
}

/// Tout ce qu'a l'ordinateur : les jeux des lanceurs, puis les lanceurs, puis
/// les apps ; un identifiant et un nom une seule fois (le raccourci d'un jeu
/// s'efface devant lui). `image` : le fichier donné par l'agent, celui d'un jeu
/// de lanceur (`launch` absent) ou une icône du catalogue.
pub fn assemble(c: &Catalogue, games: Vec<Game>) -> Vec<Title> {
    let mut list = List::default();
    for g in games.into_iter().take(MAX_FOUND) {
        let Some(name) = clean_name(&g.name) else { continue };
        list.add(Title { id: g.id, name, kind: Kind::Game, source: g.source, image: g.image, minor: false, played: g.played, launch: None, launcher: false, also: Vec::new() });
    }
    let app = |target: &str| format!("app-{}", &icon_name(target)[..16]);
    let launch = |kind, target: &str, name: &str, exe: &Option<String>, close: &Option<String>| {
        Some(Launch { kind, target: target.into(), name: name.into(), icon: None, exe: exe.clone(), close: close.clone(), close_at_end: false, skip_desktop: false })
    };
    // Une app du menu ; un raccourci retient le jeu qu'il ouvre.
    let entry = |a: &AppEntry, name: String, id: String, kind, source, minor| Title {
        id,
        kind,
        source,
        image: a.icon.clone(),
        minor,
        played: None,
        launch: launch(LaunchKind::App, &a.id, &name, &a.exe, &None),
        name,
        launcher: false,
        also: shortcut_to(a).into_iter().collect(),
    };
    // Les jeux installés comme des apps, puis les lanceurs, puis les autres apps.
    let entries = |game: bool| c.apps.iter().filter(move |a| a.game == game).filter_map(|a| Some((a, clean_name(&a.name).filter(|n| !is_us(&a.id, n))?)));
    for (a, name) in entries(true) {
        let gog = a.gog.as_deref().filter(|g| plain(g));
        let (id, source) = gog.map_or_else(|| (app(&a.id), Source::App), |g| (format!("gog-{g}"), Source::Gog));
        list.add(entry(a, name, id, Kind::Game, source, false));
    }
    for s in &c.suggestions {
        let Some(name) = clean_name(&s.name) else { continue };
        let launch = launch(s.kind, &s.target, &name, &s.exe, &s.close);
        list.add(Title { id: app(&s.target), kind: Kind::App, source: Source::App, image: s.icon.clone(), minor: false, played: None, launch, name, launcher: true, also: Vec::new() });
    }
    for (a, name) in entries(false) {
        let minor = is_minor(&a.id, &name);
        list.add(entry(a, name, app(&a.id), Kind::App, Source::App, minor));
    }
    list.out
}

/// L'identifiant GOG d'une app du Mac, pour son catalogue.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn gog_of_mac_app(app: &Path) -> Option<String> {
    gog::mac_id(app)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::launch::{AppEntry, Suggestion};

    pub fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kn-titres-{name}-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    pub fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    pub fn ids(found: &[Found]) -> Vec<&str> {
        let mut ids: Vec<&str> = found.iter().map(|f| f.id.as_str()).collect();
        ids.sort();
        ids
    }

    #[test]
    fn noms_et_identifiants() {
        assert_eq!(clean_name("  Col\tde \n Minuit\u{7} ").as_deref(), Some("Col de Minuit"));
        assert_eq!(clean_name("Rue\u{202e}txt.exe\u{200b}").as_deref(), Some("Ruetxt.exe"));
        assert_eq!((clean_name(" \u{feff} "), clean_name(&"é".repeat(500)).unwrap().chars().count()), (None, 120));
        assert!(is_id("steam-570") && is_id("epic-Col.Minuit_2"));
        for bad in ["", "steam", "steam-5/70", "steam-5 70", "../steam-1", "steam-é", &format!("steam-{}", "1".repeat(200))] {
            assert!(!is_id(bad), "{bad}");
        }
        assert!(Found::new(Source::Epic, "a&b", "Nom", Open::Uri(String::new())).is_none());
    }

    #[test]
    fn un_jeu_passe_avant_son_raccourci() {
        let app = |id: &str, name: &str| AppEntry { id: id.into(), name: name.into(), exe: Some(format!("{id}.exe")), icon: Some("0123456789abcdef.png".into()), ..Default::default() };
        let c = Catalogue {
            apps: vec![
                app("valrouge.lnk", "VALROUGE"),
                app("notes", "Bloc-notes"),
                app("steam://open/bigpicture", "Doublon"),
                app("x", "Désinstaller Valrouge"),
                app("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\cmd.exe", "Invite de commandes"),
                app("us", "KyberNow Link"),
                AppEntry { game: true, gog: Some("77".into()), ..app("com.gog.profondeur", "Profondeur 300") },
                AppEntry { game: true, ..app("com.exemple.quinconce", "Quinconce") },
            ],
            suggestions: vec![Suggestion { id: "steam-bigpicture".into(), name: "Steam Big Picture".into(), kind: LaunchKind::Uri, target: "steam://open/bigpicture".into(), close: Some("c".into()), exe: None, icon: None }],
            ..Default::default()
        };
        let game = |id: &str, name: &str| Game { id: id.into(), source: Source::Steam, name: name.into(), image: Some("i".into()), played: Some(5) };
        let titles = assemble(&c, vec![game("steam-1", "Valrouge"), game("steam-1", "Autre"), game("steam 2", "Espace"), game("steam-3", " ")]);
        let list: Vec<(&str, Kind, Source, bool)> = titles.iter().map(|t| (t.name.as_str(), t.kind, t.source, t.minor)).collect();
        assert_eq!(
            list,
            [
                ("Valrouge", Kind::Game, Source::Steam, false),
                ("Profondeur 300", Kind::Game, Source::Gog, false),
                ("Quinconce", Kind::Game, Source::App, false),
                ("Steam Big Picture", Kind::App, Source::App, false),
                ("Bloc-notes", Kind::App, Source::App, false),
                ("Désinstaller Valrouge", Kind::App, Source::App, true),
                ("Invite de commandes", Kind::App, Source::App, true),
            ]
        );
        assert_eq!((titles[0].id.as_str(), titles[0].image.as_deref(), &titles[0].launch), ("steam-1", Some("i"), &None));
        assert_eq!((titles[1].id.as_str(), titles[1].image.as_deref()), ("gog-77", Some("0123456789abcdef.png")));
        // L'identifiant d'une app ne dit rien de son chemin.
        assert!(titles[4].id.starts_with("app-") && titles[4].id.len() == 20);
        assert_eq!(titles[3].launch.as_ref().unwrap().close.as_deref(), Some("c"));
        assert!(titles[3].launcher && !titles[4].launcher);
        // Le jeu retient l'identifiant de son raccourci.
        assert_eq!(titles[0].also, [format!("app-{}", &icon_name("valrouge.lnk")[..16])]);
    }

    #[test]
    fn noms_pareils() {
        assert_eq!(same_name("Rue Cobalt™"), same_name("RUE COBALT"));
        assert_eq!(same_name("Profondeur : 300"), same_name("Profondeur-300"));
        assert_ne!(same_name("C"), same_name("C++"));
        assert_ne!(same_name("Portail"), same_name("Portail 2"));
        assert_eq!(same_name(" !? "), "!?");
    }

    #[test]
    fn le_jeu_d_un_raccourci() {
        let to = |id: &str, exe: Option<&str>| shortcut_to(&AppEntry { id: id.into(), exe: exe.map(str::to_string), ..Default::default() });
        assert_eq!(to("steam://rungameid/101", None).as_deref(), Some("steam-101"));
        assert_eq!(to("x", Some("steam steam://run/101//-novid")).as_deref(), Some("steam-101"));
        assert_eq!(to("uplay://launch/635/0", None).as_deref(), Some("ubisoft-635"));
        assert_eq!(to("com.epicgames.launcher://apps/ns%3Aitem%3AColMinuit?action=launch&silent=true", None).as_deref(), Some("epic-ColMinuit"));
        for none in ["steam://open/bigpicture", "steam://rungameid/", "com.epicgames.launcher://apps/?x", "notes"] {
            assert_eq!(to(none, None), None, "{none}");
        }
        // Un raccourci au nom différent : le même titre que son jeu.
        let c = Catalogue { apps: vec![AppEntry { id: "steam://rungameid/101".into(), name: "Jouer !".into(), ..Default::default() }], ..Default::default() };
        let game = Game { id: "steam-101".into(), source: Source::Steam, name: "Valrouge".into(), image: None, played: None };
        assert_eq!(assemble(&c, vec![game]).iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Valrouge"]);
        assert_eq!(assemble(&c, vec![])[0].also, ["steam-101"]);
    }
}
