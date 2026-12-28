//! Steam : ses bibliothèques (`steamapps/libraryfolders.vdf`), et dans chacune
//! les jeux que leur `appmanifest_<id>.acf` dit installés. Leurs images sont
//! dans le cache de la bibliothèque de Steam.

use std::path::{Path, PathBuf};

use super::files::{self, Go, SMALL};
use super::vdf::{self, Node};
use super::{Found, Open, Picture, Source};

const MAX_LIBRARIES: usize = 32;
/// Bits de `StateFlags`.
const UPDATE_REQUIRED: u64 = 2;
const FULLY_INSTALLED: u64 = 4;
const UPDATE_PAUSED: u64 = 512;
const UPDATE_STARTED: u64 = 1024;

/// Les outils que Steam range parmi les jeux.
fn is_tool(name: &str) -> bool {
    ["Steamworks Common Redistributables", "Steam Linux Runtime", "Proton EasyAntiCheat Runtime", "Proton BattlEye Runtime", "Proton Experimental", "Proton Hotfix", "Proton Next"]
        .iter()
        .any(|t| name.starts_with(t))
        || name.strip_prefix("Proton ").is_some_and(|v| v.starts_with(|c: char| c.is_ascii_digit()))
}

/// Le dossier de Steam, puis ses autres bibliothèques, chacune une fois.
pub fn libraries(steam: &Path) -> Vec<PathBuf> {
    all_libraries(steam).into_iter().filter(|l| files::reachable(l)).collect()
}

/// Bibliothèques laissées de côté : sur un disque que l'on ne lit pas
/// ([`files::reachable`]).
pub fn left_out(steam: &Path) -> usize {
    all_libraries(steam).iter().filter(|l| !files::reachable(l)).count()
}

fn all_libraries(steam: &Path) -> Vec<PathBuf> {
    let mut out = vec![steam.to_path_buf()];
    let file = files::read_text(&steam.join("steamapps").join("libraryfolders.vdf"), SMALL).and_then(|t| vdf::parse(&t));
    if let Some(folders) = file.as_ref().and_then(|f| f.block("libraryfolders")) {
        for node in folders.nodes() {
            // `"1" { "path" "…" }` ; `"1" "…"` dans les vieux fichiers.
            let path = match node {
                Node::Block(b) => b.text("path"),
                Node::Text(t) => Some(t.as_str()),
            };
            if let Some(path) = path.and_then(files::local)
                && out.len() < MAX_LIBRARIES
                && !out.iter().any(|l| known(l, &path))
            {
                out.push(path);
            }
        }
    }
    out
}

/// Une bibliothèque déjà dans la liste. Un disque que l'on ne lit pas est
/// comparé par son nom seul.
fn known(a: &Path, b: &Path) -> bool {
    a == b || (files::reachable(b) && files::reachable(a) && files::same(a, b))
}

/// Un jeu d'après son manifeste ; `None` : pas (encore) installé, un outil, ou illisible.
fn game(library: &Path, manifest: &Path) -> Option<Found> {
    let file = vdf::parse(&files::read_text(manifest, SMALL)?)?;
    let app = file.block("AppState")?;
    let appid = u32::try_from(app.number("appid")?).ok().filter(|id| *id > 0)?;
    let name = app.text("name")?;
    let flags = app.number("StateFlags").unwrap_or(FULLY_INSTALLED);
    if flags & FULLY_INSTALLED == 0 || is_tool(name) {
        return None;
    }
    let mut found = Found::new(Source::Steam, &appid.to_string(), name, Open::Uri(format!("steam://rungameid/{appid}")))?;
    found.dir = app.text("installdir").and_then(|d| files::below(&library.join("steamapps").join("common"), d));
    found.played = app.number("LastPlayed").filter(|at| *at > 0);
    found.updating = flags & (UPDATE_REQUIRED | UPDATE_PAUSED | UPDATE_STARTED) != 0;
    Some(found)
}

fn is_manifest(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("appmanifest_") && n.ends_with(".acf"))
}

/// Le jeu `appid`, s'il est installé ; sans chercher ses images.
pub fn installed(steam: &Path, appid: u32) -> Option<Found> {
    libraries(steam).iter().find_map(|l| game(l, &l.join("steamapps").join(format!("appmanifest_{appid}.acf"))))
}

pub fn scan(steam: &Path, go: Go) -> Vec<Found> {
    let mut out: Vec<Found> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for library in libraries(steam) {
        for m in files::entries(&library.join("steamapps")).into_iter().filter(|p| is_manifest(p)).take_while(|_| go()) {
            // Dans deux bibliothèques : la première, comme Steam.
            let Some(mut g) = game(&library, &m).filter(|g| seen.insert(g.id.clone())) else { continue };
            let appid = g.id.trim_start_matches("steam-").parse().unwrap_or(0);
            g.pictures = covers(steam, appid).into_iter().map(Picture::Cover).collect();
            out.push(g);
        }
    }
    out
}

/// Les fichiers d'une image dans le cache de la bibliothèque : anciens noms
/// (`<appid>_<nom>`) et nouveaux (`<appid>/<nom>`, parfois un dossier plus bas).
pub fn cached(steam: &Path, appid: u32, names: &[&str]) -> Vec<PathBuf> {
    let cache = steam.join("appcache").join("librarycache");
    let folder = cache.join(appid.to_string());
    let below: Vec<PathBuf> = files::entries(&folder).into_iter().filter(|p| p.is_dir()).collect();
    names
        .iter()
        .flat_map(|name| {
            [cache.join(format!("{appid}_{name}")), folder.join(name)].into_iter().chain(below.iter().map(move |d| d.join(name)))
        })
        .filter(|p| p.is_file())
        .collect()
}

/// Les jaquettes d'un jeu : celle que la personne a choisie dans Steam, puis
/// celle de Steam.
fn covers(steam: &Path, appid: u32) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for user in files::entries(&steam.join("userdata")).into_iter().take(16) {
        let grid = user.join("config").join("grid");
        out.extend(["png", "jpg"].iter().map(|ext| grid.join(format!("{appid}p.{ext}"))).filter(|p| p.is_file()));
    }
    out.extend(cached(steam, appid, &["library_600x900.jpg", "library_capsule.jpg"]));
    out
}

#[cfg(test)]
pub mod tests {
    use super::super::tests::{ids, temp, write};
    use super::*;

    pub fn manifest(library: &Path, id: u32, name: &str, flags: u32, last: u64) {
        write(
            &library.join("steamapps").join(format!("appmanifest_{id}.acf")),
            &format!("\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"installdir\"\t\t\"{name}\"\n\t\"LastPlayed\"\t\t\"{last}\"\n}}\n"),
        );
    }

    #[test]
    fn les_jeux_installes_de_chaque_bibliotheque() {
        let dir = temp("steam");
        let (steam, second) = (dir.join("Steam"), dir.join("Autre disque"));
        let path = |p: &Path| p.display().to_string().replace('\\', "\\\\");
        write(
            &steam.join("steamapps/libraryfolders.vdf"),
            &format!(
                "\"libraryfolders\" {{ \"0\" {{ \"path\" \"{}\" }} \"1\" {{ \"path\" \"{}\" }} \"2\" {{ \"path\" \"//serveur/jeux\" }} \"3\" {{ \"path\" \"../ailleurs\" }} }}",
                path(&steam),
                path(&second)
            ),
        );
        manifest(&steam, 101, "Valrouge", 4, 1_760_000_000);
        manifest(&steam, 228_980, "Steamworks Common Redistributables", 4, 0);
        manifest(&steam, 1_493_710, "Proton Experimental", 4, 0);
        manifest(&steam, 2_805_730, "Proton 9.0", 4, 0);
        manifest(&second, 102, "Cap Mistral", 4 | 2, 0);
        manifest(&second, 103, "Proton Pulsar", 4, 0);
        manifest(&second, 104, "En téléchargement", 1026, 0);
        // Fichiers abîmés, vides, trop gros, identifiant qui n'en est pas un.
        write(&steam.join("steamapps/appmanifest_9.acf"), "\"AppState\" { \"appid\" \"9\"");
        write(&steam.join("steamapps/appmanifest_10.acf"), "");
        write(&steam.join("steamapps/appmanifest_11.acf"), &format!("\"AppState\" {{ \"appid\" \"11\" \"name\" \"{}\" \"StateFlags\" \"4\" }}", "x".repeat(600_000)));
        write(&steam.join("steamapps/appmanifest_12.acf"), "\"AppState\" { \"appid\" \"12&calc\" \"name\" \"X\" \"StateFlags\" \"4\" }");

        assert_eq!(libraries(&steam), [steam.clone(), second.clone()]);
        let found = scan(&steam, &|| true);
        assert_eq!(ids(&found), ["steam-101", "steam-102", "steam-103"]);
        let valrouge = found.iter().find(|f| f.id == "steam-101").unwrap();
        assert_eq!((valrouge.name.as_str(), valrouge.played, valrouge.updating), ("Valrouge", Some(1_760_000_000), false));
        assert_eq!(valrouge.open, Open::Uri("steam://rungameid/101".into()));
        assert_eq!(valrouge.dir, Some(steam.join("steamapps").join("common").join("Valrouge")));
        assert!(found.iter().find(|f| f.id == "steam-102").unwrap().updating);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn une_bibliotheque_ecrite_deux_fois_est_lue_une_fois() {
        let dir = temp("steam-casse");
        let steam = dir.join("Program Files/Steam");
        write(&steam.join("steamapps/libraryfolders.vdf"), &format!("\"libraryfolders\" {{ \"0\" {{ \"path\" \"{}\" }} \"1\" {{ \"path\" \"{}\" }} }}", steam.display(), dir.join("Autre").display()));
        manifest(&steam, 101, "Valrouge", 4, 0);
        manifest(&dir.join("Autre"), 101, "Valrouge", 4, 0);
        if !cfg!(target_os = "linux") {
            let lower = dir.join("program files/steam");
            assert_eq!(libraries(&lower), [lower.clone(), dir.join("Autre")]);
            assert_eq!(ids(&scan(&lower, &|| true)), ["steam-101"]);
        }
        assert_eq!((libraries(&steam).len(), scan(&steam, &|| true).len(), left_out(&steam)), (2, 1, 0));
        // Une session commence : plus aucun fichier n'est ouvert.
        assert!(scan(&steam, &|| false).is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn la_jaquette_choisie_passe_avant_celle_de_steam() {
        let steam = temp("steam-jaquettes");
        manifest(&steam, 101, "Valrouge", 4, 0);
        assert!(scan(&steam, &|| true)[0].pictures.is_empty());
        let new = steam.join("appcache/librarycache/101/abc/library_600x900.jpg");
        write(&new, "jpg");
        assert_eq!(scan(&steam, &|| true)[0].pictures, [Picture::Cover(new.clone())]);
        let mine = steam.join("userdata/7/config/grid/101p.png");
        write(&mine, "png");
        assert_eq!(scan(&steam, &|| true)[0].pictures, [Picture::Cover(mine), Picture::Cover(new)]);
        let _ = std::fs::remove_dir_all(steam);
    }

    #[test]
    fn un_dossier_de_jeu_reste_dans_la_bibliotheque() {
        let steam = temp("steam-dossier");
        write(&steam.join("steamapps/appmanifest_1.acf"), "\"AppState\" { \"appid\" \"1\" \"name\" \"X\" \"StateFlags\" \"4\" \"installdir\" \"../../..\" }");
        assert_eq!(scan(&steam, &|| true)[0].dir, None);
        let _ = std::fs::remove_dir_all(steam);
    }
}
