//! Epic Games. Les manifestes de son lanceur (`Data/Manifests/*.item`, JSON), un
//! par installation ; et le journal du nouveau lanceur (2026,
//! `com.epicgames.eglv2/installations.jsonl`), qui remplace l'ancien sous
//! Windows. Pas de jaquette sur le disque : l'icône du jeu.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use serde_json::Value;

use super::files::{self, Go, LIST, SMALL};
use super::{Found, Open, Picture, Source, plain};

/// Installations lues au plus dans le journal du nouveau lanceur.
const MAX_INSTALLS: usize = 2000;

fn text<'a>(item: &'a Value, key: &str) -> Option<&'a str> {
    item.get(key)?.as_str().map(str::trim).filter(|v| !v.is_empty())
}

fn yes(item: &Value, key: &str) -> bool {
    item.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn game(item: &Value) -> Option<Found> {
    let is_game = item.get("AppCategories").and_then(Value::as_array).is_some_and(|c| c.iter().any(|c| c == "games"));
    let app = text(item, "AppName").filter(|v| plain(v))?;
    // Un contenu en plus : son jeu est dans la liste.
    let extra = text(item, "MainGameAppName").is_some_and(|main| main != app);
    if !is_game || extra || yes(item, "bIsIncompleteInstall") {
        return None;
    }
    let namespace = text(item, "CatalogNamespace").filter(|v| plain(v))?;
    let catalog = text(item, "CatalogItemId").filter(|v| plain(v))?;
    found(namespace, catalog, app, text(item, "DisplayName")?, text(item, "InstallLocation"), text(item, "LaunchExecutable"))
}

fn found(namespace: &str, item: &str, app: &str, name: &str, dir: Option<&str>, exe: Option<&str>) -> Option<Found> {
    let uri = format!("com.epicgames.launcher://apps/{namespace}%3A{item}%3A{app}?action=launch&silent=true");
    let mut found = Found::new(Source::Epic, app, name, Open::Uri(uri))?;
    found.dir = dir.and_then(files::local);
    let program = found.dir.as_deref().and_then(|dir| files::below(dir, exe?)).filter(|p| files::reachable(p) && p.is_file());
    found.pictures = program.map(Picture::Icon).into_iter().collect();
    Some(found)
}

/// Le nouveau lanceur : une ligne par changement, la dernière de chaque
/// installation l'emporte. `root` : son dossier de données.
fn installs(root: &Path) -> Vec<Value> {
    let Some(log) = files::read_text(&root.join("installations.jsonl"), LIST) else { return Vec::new() };
    let mut last: BTreeMap<String, Value> = BTreeMap::new();
    for v in log.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        if let Some(id) = text(&v, "installationId").map(str::to_string) {
            if last.len() < MAX_INSTALLS || last.contains_key(&id) {
                last.insert(id, v);
            }
        }
    }
    last.into_values().filter(|v| yes(v, "complete") && !yes(v, "deleted") && text(v, "parentInstallationId").is_none()).collect()
}

/// Un jeu du journal ; `names` : le titre de chaque fiche.
fn installed(v: &Value, names: &HashMap<&str, &str>) -> Option<Found> {
    let id = |key| text(v, key).filter(|v| plain(v));
    let (namespace, item, app) = (id("namespace")?, id("itemId")?, id("artifactId")?);
    let exe = text(v, "launchExecutable")?;
    // Le journal ne dit pas le nom : le catalogue, sinon le programme.
    let stem = exe.rsplit(['/', '\\']).next()?.trim_end_matches(".exe");
    let mut found = found(namespace, item, app, names.get(item).copied().unwrap_or(stem), text(v, "dir"), Some(exe))?;
    found.updating = text(v, "pendingVersion").is_some_and(|p| text(v, "version") != Some(p));
    Some(found)
}

pub fn scan_new(root: &Path, go: Go) -> Vec<Found> {
    let installs = installs(root);
    if installs.is_empty() || !go() {
        return Vec::new();
    }
    let catalogue = files::read_json(&root.join("cache").join("prod").join("catalog-cache.json"), LIST).unwrap_or_default();
    let items: HashSet<&str> = installs.iter().filter_map(|v| text(v, "itemId")).collect();
    let mut names = HashMap::new();
    titles_of(&catalogue, &items, &mut names, 0);
    installs.iter().take_while(|_| go()).filter_map(|v| installed(v, &names)).collect()
}

/// Le jeu `app` du nouveau lanceur ; son catalogue n'est pas ouvert.
pub fn find_new(root: &Path, app: &str) -> Option<Found> {
    installs(root).iter().filter(|v| text(v, "artifactId") == Some(app)).find_map(|v| installed(v, &HashMap::new()))
}

/// Le titre des fiches `items`, où qu'elles soient dans ce cache, en le
/// parcourant une fois.
fn titles_of<'a>(v: &'a Value, items: &HashSet<&'a str>, names: &mut HashMap<&'a str, &'a str>, depth: u32) {
    if depth > 8 || names.len() == items.len() {
        return;
    }
    match v {
        Value::Object(o) => {
            if let Some(title) = text(v, "title") {
                for id in ["id", "itemId", "catalogItemId"].iter().filter_map(|k| text(v, k)).filter(|id| items.contains(id)) {
                    names.entry(id).or_insert(title);
                }
            }
            for (key, x) in o {
                if let Some(title) = items.get(key.as_str()).and_then(|_| text(x, "title")) {
                    names.entry(key).or_insert(title);
                }
                titles_of(x, items, names, depth + 1);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| titles_of(x, items, names, depth + 1)),
        _ => {}
    }
}

fn manifests(dir: &Path) -> impl Iterator<Item = Found> {
    files::entries(dir).into_iter().filter(|p| p.extension().is_some_and(|x| x == "item")).filter_map(|p| game(&files::read_json(&p, SMALL)?))
}

pub fn scan(dir: &Path, go: Go) -> Vec<Found> {
    manifests(dir).take_while(|_| go()).collect()
}

/// Le jeu `app` de l'ancien lanceur.
pub fn find(dir: &Path, app: &str) -> Option<Found> {
    let id = format!("epic-{app}");
    manifests(dir).find(|f| f.id == id)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::tests::{ids, temp, write};
    use super::*;

    #[test]
    fn les_jeux_entierement_installes() {
        let dir = temp("epic");
        let install = dir.join("Col de Minuit");
        write(&install.join("Bin/Col.exe"), "exe");
        let item = |name: &str, app: &str, more: Value| {
            let mut v = json!({
                "DisplayName": name, "AppName": app, "CatalogNamespace": "ns1", "CatalogItemId": "item1", "MainGameAppName": app,
                "AppCategories": ["public", "games", "applications"], "bIsIncompleteInstall": false,
                "InstallLocation": install.display().to_string(), "LaunchExecutable": "Bin/Col.exe",
            });
            v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            v.to_string()
        };
        write(&dir.join("a.item"), &item("Col de Minuit", "ColMinuit", json!({})));
        write(&dir.join("b.item"), &item("Moteur", "UE_5.4", json!({ "AppCategories": ["engines"] })));
        write(&dir.join("c.item"), &item("À moitié", "Half", json!({ "bIsIncompleteInstall": true })));
        write(&dir.join("d.item"), &item("Carte en plus", "Dlc", json!({ "MainGameAppName": "ColMinuit" })));
        write(&dir.join("e.item"), &item("Adresse", "a&b=c", json!({})));
        write(&dir.join("f.item"), &item("Adresse", "Ok", json!({ "CatalogNamespace": "x?y#z" })));
        write(&dir.join("g.item"), "{ pas du JSON");
        write(&dir.join("h.txt"), &item("Autre", "Other", json!({})));
        write(&dir.join("i.item"), &item("Potager", "Potager", json!({ "InstallLocation": "//serveur/jeux", "LaunchExecutable": "../../x.exe" })));

        let found = scan(&dir, &|| true);
        assert_eq!(ids(&found), ["epic-ColMinuit", "epic-Potager"]);
        assert_eq!(found[0].open, Open::Uri("com.epicgames.launcher://apps/ns1%3Aitem1%3AColMinuit?action=launch&silent=true".into()));
        assert_eq!((found[0].dir.as_deref(), &found[0].pictures), (Some(install.as_path()), &vec![Picture::Icon(install.join("Bin/Col.exe"))]));
        assert_eq!((found[1].dir.as_deref(), found[1].pictures.len()), (None, 0));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn le_journal_du_nouveau_lanceur() {
        let dir = temp("epic-neuf");
        let install = dir.join("ColMinuitzp91Z");
        write(&install.join("Col de Minuit.exe"), "exe");
        let line = |id: &str, more: Value| {
            let mut v = json!({
                "installationId": id, "complete": true, "dir": install.display().to_string(), "namespace": "ns1", "itemId": format!("item{id}"),
                "artifactId": format!("app{id}"), "version": "1", "launchExecutable": "Col de Minuit.exe",
            });
            v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            v.to_string()
        };
        let log = [
            r#"{"version":1,"entries":6}"#.to_string(),
            line("A", json!({ "complete": false })),
            line("A", json!({})),
            line("B", json!({})),
            r#"{"installationId":"B","deleted":true}"#.into(),
            line("C", json!({ "complete": false })),
            line("D", json!({ "parentInstallationId": "A" })),
            line("E", json!({ "pendingVersion": "2" })),
            "{ coupé".into(),
        ];
        write(&dir.join("installations.jsonl"), &log.join("\n"));
        write(&dir.join("cache/prod/catalog-cache.json"), &json!({ "items": [{ "catalogItemId": "itemE", "title": "Potager & Cie" }] }).to_string());
        let found = scan_new(&dir, &|| true);
        let list: Vec<(&str, &str, bool)> = found.iter().map(|f| (f.id.as_str(), f.name.as_str(), f.updating)).collect();
        assert_eq!(list, [("epic-appA", "Col de Minuit", false), ("epic-appE", "Potager & Cie", true)]);
        assert_eq!(found[0].open, Open::Uri("com.epicgames.launcher://apps/ns1%3AitemA%3AappA?action=launch&silent=true".into()));
        assert_eq!(found[0].pictures, [Picture::Icon(install.join("Col de Minuit.exe"))]);
        assert!(scan_new(&dir.join("absent"), &|| true).is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn un_gros_catalogue_est_parcouru_une_fois() {
        let dir = temp("epic-gros");
        let line = |i: usize| json!({ "installationId": format!("k{i}"), "complete": true, "dir": "/x", "namespace": "n", "itemId": format!("i{i}"), "artifactId": format!("a{i}"), "version": "1", "launchExecutable": "a.exe" }).to_string();
        write(&dir.join("installations.jsonl"), &(0..MAX_INSTALLS + 50).map(line).collect::<Vec<_>>().join("\n"));
        let items: Vec<Value> = (0..6000).rev().map(|i| json!({ "catalogItemId": format!("i{i}"), "title": format!("Titre {i}"), "keyImages": [{ "type": "a", "url": "b" }] })).collect();
        write(&dir.join("cache/prod/catalog-cache.json"), &json!({ "items": items }).to_string());
        let at = std::time::Instant::now();
        let found = scan_new(&dir, &|| true);
        // Fiche par fiche, ce serait douze millions de comparaisons.
        assert!(at.elapsed() < std::time::Duration::from_secs(10), "{:?}", at.elapsed());
        assert_eq!(found.len(), MAX_INSTALLS);
        assert!(found.iter().all(|f| f.name == f.id.replace("epic-a", "Titre ")));
        let _ = std::fs::remove_dir_all(dir);
    }
}
