//! GOG. Sous Windows, chaque jeu est dans le registre, et GOG Galaxy garde des
//! jaquettes. Sur Mac, un jeu de GOG est une app qui porte un fichier
//! `goggame-<id>.info`.

use std::path::{Path, PathBuf};

use super::files::{self, SMALL};
use super::registry::Registry;
use super::{Found, Open, Picture, Source, plain};

const GAMES: &str = r"SOFTWARE\GOG.com\Games";
const GALAXY: &str = r"SOFTWARE\GOG.com\GalaxyClient\paths";

fn is_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 20 && id.bytes().all(|b| b.is_ascii_digit())
}

/// `cache` : les images de Galaxy (`C:\ProgramData\GOG.com\Galaxy\webcache`).
pub fn scan(registry: &dyn Registry, cache: Option<&Path>) -> Vec<Found> {
    let galaxy = registry.text(GALAXY, "client").and_then(|d| files::local(&d)).map(|d| d.join("GalaxyClient.exe")).filter(|p| p.is_file());
    registry
        .children(GAMES)
        .into_iter()
        .filter(|id| is_id(id))
        .filter_map(|id| {
            let key = format!(r"{GAMES}\{id}");
            // Un contenu en plus dépend de son jeu, qui est dans la liste.
            if registry.text(&key, "dependsOn").is_some_and(|d| !d.trim().is_empty()) {
                return None;
            }
            let dir = files::local(&registry.text(&key, "path")?).filter(|d| d.is_dir())?;
            let exe = registry.text(&key, "exe").and_then(|e| files::local(&e)).filter(|e| e.is_file());
            // Par Galaxy s'il est là (sauvegardes, temps de jeu) ; sinon le programme lui-même.
            let open = match (&galaxy, &exe) {
                (Some(galaxy), _) => Open::Program {
                    path: galaxy.clone(),
                    args: Some(format!("/command=runGame /gameId={id} /path=\"{}\"", dir.display())),
                    dir: galaxy.parent().map(Path::to_path_buf),
                },
                (None, Some(exe)) => Open::Program {
                    path: exe.clone(),
                    args: registry.text(&key, "launchParam"),
                    dir: registry.text(&key, "workingDir").and_then(|d| files::local(&d)).filter(|d| d.is_dir()).or_else(|| Some(dir.clone())),
                },
                (None, None) => return None,
            };
            let mut found = Found::new(Source::Gog, &id, &registry.text(&key, "gameName")?, open)?;
            found.pictures = cache.map(|c| covers(c, &id)).unwrap_or_default().into_iter().map(Picture::Cover).chain(exe.map(Picture::Icon)).collect();
            found.dir = Some(dir);
            Some(found)
        })
        .collect()
}

/// `<cache>/<compte>/gog/<id>/…` : la jaquette d'abord, si son nom le dit, puis
/// les autres images (`pictures::cover` ne garde qu'un portrait).
fn covers(cache: &Path, id: &str) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = files::entries(cache).into_iter().take(16).flat_map(|account| files::entries(&account.join("gog").join(id))).collect();
    out.sort_by_key(|p| !p.file_name().is_some_and(|n| n.to_string_lossy().contains("vertical_cover")));
    out.truncate(12);
    out
}

/// L'identifiant GOG d'une app du Mac.
pub fn mac_id(app: &Path) -> Option<String> {
    let info = files::entries(&app.join("Contents").join("Resources"))
        .into_iter()
        .find(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("goggame-") && n.ends_with(".info")))?;
    let v = files::read_json(&info, SMALL)?;
    let id = v.get("rootGameId").or_else(|| v.get("gameId"))?.as_str()?.to_string();
    (is_id(&id) && plain(&id)).then_some(id)
}

#[cfg(test)]
mod tests {
    use super::super::registry::Fake;
    use super::super::tests::{ids, temp, write};
    use super::*;

    #[test]
    fn les_jeux_du_registre() {
        let dir = temp("gog");
        let game = dir.join("La Veilleuse");
        write(&game.join("veilleuse.exe"), "exe");
        let s = |p: &Path| p.display().to_string();
        let mut r = Fake::default();
        for id in ["1207", "1208", "1209", "../x"] {
            let key = format!(r"{GAMES}\{id}");
            r.set(&key, "gameName", "La Veilleuse").set(&key, "path", &s(&game)).set(&key, "exe", &s(&game.join("veilleuse.exe"))).set(&key, "launchParam", "-plein");
        }
        r.set(&format!(r"{GAMES}\1208"), "dependsOn", "1207");
        r.set(&format!(r"{GAMES}\1209"), "path", &s(&dir.join("désinstallé")));
        let cover = dir.join("cache/42/gog/1207/abc_glx_vertical_cover.webp");
        write(&cover, "webp");
        let other = dir.join("cache/42/gog/1207/abc_glx_bg.webp");
        write(&other, "webp");

        // Sans Galaxy : le programme, avec ses arguments.
        let found = scan(&r, Some(&dir.join("cache")));
        assert_eq!(ids(&found), ["gog-1207"]);
        assert_eq!(found[0].open, Open::Program { path: game.join("veilleuse.exe"), args: Some("-plein".into()), dir: Some(game.clone()) });
        assert_eq!(found[0].pictures, [Picture::Cover(cover), Picture::Cover(other), Picture::Icon(game.join("veilleuse.exe"))]);
        // Avec Galaxy : par lui.
        write(&dir.join("Galaxy/GalaxyClient.exe"), "exe");
        r.set(GALAXY, "client", &s(&dir.join("Galaxy")));
        let Open::Program { path, args, .. } = &scan(&r, None)[0].open else { panic!() };
        assert_eq!(path, &dir.join("Galaxy").join("GalaxyClient.exe"));
        assert_eq!(args.as_deref(), Some(format!("/command=runGame /gameId=1207 /path=\"{}\"", s(&game)).as_str()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn un_jeu_de_gog_sur_mac() {
        let dir = temp("gog-mac");
        let app = dir.join("Profondeur 300.app");
        assert_eq!(mac_id(&app), None);
        write(&app.join("Contents/Resources/goggame-77.info"), r#"{"gameId":"78","rootGameId":"77","name":"Profondeur 300"}"#);
        assert_eq!(mac_id(&app).as_deref(), Some("77"));
        write(&app.join("Contents/Resources/goggame-77.info"), r#"{"rootGameId":"7/7"}"#);
        assert_eq!(mac_id(&app), None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
