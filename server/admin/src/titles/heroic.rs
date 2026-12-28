//! Heroic : les jeux d'Epic et de GOG installés par lui, surtout sous Linux où
//! leurs lanceurs manquent. Ses listes sont en JSON ; ses jaquettes, sous le
//! nom de l'empreinte de leur adresse, qui n'est jamais appelée.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::Value;
use sha2::{Digest, Sha256};

use super::files::{self, Go, LIST};
use super::{Found, Open, Picture, Source, plain};

fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key)?.as_str().map(str::trim).filter(|t| !t.is_empty())
}

/// Titre et jaquettes de chaque jeu, d'après la bibliothèque gardée.
fn library(root: &Path, file: &str, key: &str) -> HashMap<String, (String, Vec<PathBuf>)> {
    let list = files::read_json(&root.join("store_cache").join(file), LIST);
    let images = root.join("images-cache");
    list.as_ref()
        .and_then(|v| v.get(key)?.as_array())
        .into_iter()
        .flatten()
        .filter_map(|g| {
            let art = text(g, "art_square").map(|url| {
                [format!("{url}?h=400&resize=1&w=300"), url.to_string()].iter().map(|u| images.join(hex::encode(Sha256::digest(u.as_bytes())))).filter(|p| p.is_file()).collect()
            });
            Some((text(g, "app_name")?.to_string(), (text(g, "title")?.to_string(), art.unwrap_or_default())))
        })
        .collect()
}

fn game(source: Source, runner: &str, app: &str, installed: &Value, known: Option<&(String, Vec<PathBuf>)>) -> Option<Found> {
    if !plain(app) || installed.get("is_dlc").and_then(Value::as_bool).unwrap_or(false) {
        return None;
    }
    let name = known.map(|k| k.0.as_str()).or_else(|| text(installed, "title"))?;
    let mut found = Found::new(source, app, name, Open::Uri(format!("heroic://launch?appName={app}&runner={runner}")))?;
    found.launcher = Some("Heroic");
    found.dir = text(installed, "install_path").and_then(files::local);
    found.pictures = known.map(|k| k.1.iter().cloned().map(Picture::Cover).collect()).unwrap_or_default();
    Some(found)
}

/// `root` : le dossier de réglages de Heroic.
pub fn scan(root: &Path, go: Go) -> Vec<Found> {
    let mut out = Vec::new();
    if let Some(Value::Object(installed)) = files::read_json(&legendary(root).join("installed.json"), LIST) {
        let known = library(root, "legendary_library.json", "library");
        out.extend(installed.iter().take_while(|_| go()).filter_map(|(app, v)| game(Source::Epic, "legendary", app, v, known.get(app))));
    }
    if let Some(v) = files::read_json(&root.join("gog_store").join("installed.json"), LIST) {
        let known = library(root, "gog_library.json", "games");
        out.extend(v.get("installed").and_then(Value::as_array).into_iter().flatten().take_while(|_| go()).filter_map(|v| {
            let app = text(v, "appName")?;
            game(Source::Gog, "gog", app, v, known.get(app))
        }));
    }
    out
}

/// Le jeu `app`, s'il est installé ; sans ouvrir la liste de ce que l'on
/// possède, donc sous son identifiant si son nom n'est que là.
pub fn find(root: &Path, source: Source, app: &str) -> Option<Found> {
    let named = Some((app.to_string(), Vec::new()));
    match source {
        Source::Epic => game(source, "legendary", app, files::read_json(&legendary(root).join("installed.json"), LIST)?.get(app)?, named.as_ref()),
        Source::Gog => {
            let v = files::read_json(&root.join("gog_store").join("installed.json"), LIST)?;
            game(source, "gog", app, v.get("installed")?.as_array()?.iter().find(|g| text(g, "appName") == Some(app))?, named.as_ref())
        }
        _ => None,
    }
}

fn legendary(root: &Path) -> PathBuf {
    root.join("legendaryConfig").join("legendary")
}

/// Les dossiers où il écrit ses listes.
pub fn watched(root: &Path) -> Vec<PathBuf> {
    vec![legendary(root), root.join("gog_store")]
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::tests::{ids, temp, write};
    use super::*;

    #[test]
    fn les_jeux_installes_par_heroic() {
        let root = temp("heroic");
        let url = "https://exemple.invalid/potager.jpg";
        let art = |u: &str| root.join("images-cache").join(hex::encode(Sha256::digest(u.as_bytes())));
        write(
            &root.join("legendaryConfig/legendary/installed.json"),
            &json!({
                "Potager": { "app_name": "Potager", "title": "Potager & Cie", "install_path": "/jeux/Potager", "is_dlc": false },
                "Graines": { "app_name": "Graines", "title": "Graines en plus", "install_path": "/jeux/Potager", "is_dlc": true },
                "a&runner=sideload": { "title": "Adresse", "install_path": "/x" },
            })
            .to_string(),
        );
        write(&root.join("store_cache/legendary_library.json"), &json!({ "library": [{ "app_name": "Potager", "title": "Potager & Cie", "art_square": url }] }).to_string());
        write(&art(&format!("{url}?h=400&resize=1&w=300")), "jpg");
        write(&root.join("gog_store/installed.json"), &json!({ "installed": [{ "appName": "77", "install_path": "/jeux/300" }, { "appName": "78", "install_path": "/jeux/sans-nom" }, 5] }).to_string());
        write(&root.join("store_cache/gog_library.json"), &json!({ "games": [{ "app_name": "77", "title": "Profondeur 300" }] }).to_string());

        let found = scan(&root, &|| true);
        assert_eq!(ids(&found), ["epic-Potager", "gog-77"]);
        let potager = found.iter().find(|f| f.id == "epic-Potager").unwrap();
        assert_eq!((&potager.open, potager.launcher), (&Open::Uri("heroic://launch?appName=Potager&runner=legendary".into()), Some("Heroic")));
        assert_eq!(potager.pictures, [Picture::Cover(art(&format!("{url}?h=400&resize=1&w=300")))]);
        assert!(scan(&root.join("absent"), &|| true).is_empty());
        write(&root.join("gog_store/installed.json"), "[[[");
        assert_eq!(ids(&scan(&root, &|| true)), ["epic-Potager"]);
        let _ = std::fs::remove_dir_all(root);
    }
}
