//! Ubisoft Connect (Windows) : les installations dans le registre, le nom dans
//! l'entrée de désinstallation, l'image dans le cache de son lanceur.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::files::{self, Go, LIST};
use super::registry::Registry;
use super::{Found, Open, Picture, Source};

const LAUNCHER: &str = r"SOFTWARE\Ubisoft\Launcher";
const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";

/// `own_cache` : le cache du compte (`%LOCALAPPDATA%\Ubisoft Game Launcher\cache`) ;
/// avant, il était dans le dossier du lanceur.
pub fn scan(registry: &dyn Registry, own_cache: Option<&Path>, go: Go) -> Vec<Found> {
    let games: Vec<u32> = registry.children(&format!(r"{LAUNCHER}\Installs")).into_iter().filter_map(|id| id.parse().ok()).collect();
    if games.is_empty() || !go() {
        return Vec::new();
    }
    let old = registry.text(LAUNCHER, "InstallDir").and_then(|d| files::local(&d)).map(|d| d.join("cache"));
    let mut images = old.as_deref().map(images).unwrap_or_default();
    images.extend(own_cache.map(self::images).unwrap_or_default());
    games
        .into_iter()
        .take_while(|_| go())
        .filter_map(|id| {
            let mut found = find(registry, id)?;
            found.pictures.splice(0..0, images.remove(&id).map(Picture::Cover));
            Some(found)
        })
        .collect()
}

/// L'installation `id` ; son icône est sa seule image.
pub fn find(registry: &dyn Registry, id: u32) -> Option<Found> {
    let dir = files::local(&registry.text(&format!(r"{LAUNCHER}\Installs\{id}"), "InstallDir")?).filter(|d| id > 0 && d.is_dir())?;
    let entry = format!(r"{UNINSTALL}\Uplay Install {id}");
    let name = registry.text(&entry, "DisplayName").or_else(|| Some(dir.file_name()?.to_str()?.to_string()))?;
    let mut found = Found::new(Source::Ubisoft, &id.to_string(), &name, Open::Uri(format!("uplay://launch/{id}/0")))?;
    let icon = registry.text(&entry, "DisplayIcon").and_then(|i| files::local(i.trim_matches('"'))).filter(|p| p.is_file());
    found.pictures = icon.map(Picture::Icon).into_iter().collect();
    found.dir = Some(dir);
    Some(found)
}

/// L'image de chaque installation, d'après `configuration/configurations` : une
/// suite de textes, un par jeu, qui nomment la clé d'installation du registre
/// et `thumb_image` (directement, ou par le nom d'une traduction).
fn images(cache: &Path) -> HashMap<u32, PathBuf> {
    let Some(bytes) = files::read(&cache.join("configuration").join("configurations"), LIST) else { return HashMap::new() };
    let text = String::from_utf8_lossy(&bytes);
    let mut out = HashMap::new();
    for block in text.split("root:").skip(1) {
        let value = |key: &str| {
            block.lines().find_map(|l| l.trim().strip_prefix(key)?.trim_start().strip_prefix(':').map(|v| v.trim().trim_matches(['"', '\'']).to_string()))
        };
        let Some(id) = install_id(block) else { continue };
        let Some(image) = value("thumb_image").map(|v| if is_image(&v) { Some(v) } else { value(&v) }) else { continue };
        if let Some(image) = image.filter(|i| is_image(i)) {
            let path = cache.join("assets").join(image);
            if path.is_file() {
                out.entry(id).or_insert(path);
            }
        }
    }
    out
}

/// `…\Launcher\Installs\<id>\InstallDir`.
fn install_id(block: &str) -> Option<u32> {
    let rest = &block[block.find(r"Launcher\Installs\")? + r"Launcher\Installs\".len()..];
    rest.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

/// Un nom de fichier image, sans dossier.
fn is_image(name: &str) -> bool {
    let ok = name.len() <= 128 && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-')) && !name.starts_with('.');
    ok && [".jpg", ".jpeg", ".png"].iter().any(|x| name.to_ascii_lowercase().ends_with(x))
}

#[cfg(test)]
mod tests {
    use super::super::registry::Fake;
    use super::super::tests::{ids, temp, write};
    use super::*;

    #[test]
    fn les_installations_du_registre() {
        let dir = temp("ubisoft");
        let s = |p: &Path| p.display().to_string();
        std::fs::create_dir_all(dir.join("Rue Cobalt")).unwrap();
        std::fs::create_dir_all(dir.join("Petite Citadelle")).unwrap();
        let mut r = Fake::default();
        r.set(LAUNCHER, "InstallDir", &s(&dir.join("Launcher")));
        for (id, folder) in [("635", "Rue Cobalt"), ("720", "Petite Citadelle"), ("9", "désinstallé"), ("1/0", "Rue Cobalt"), ("0", "Rue Cobalt")] {
            r.set(&format!(r"{LAUNCHER}\Installs\{id}"), "InstallDir", &s(&dir.join(folder)));
        }
        r.set(&format!(r"{UNINSTALL}\Uplay Install 635"), "DisplayName", "Rue Cobalt™");
        write(
            &dir.join("Launcher/cache/configuration/configurations"),
            "\u{1}\u{8}version: 2.0\nroot:\n  name: l1\n  thumb_image: THUMB\n  register: HKEY_LOCAL_MACHINE\\SOFTWARE\\Ubisoft\\Launcher\\Installs\\635\\InstallDir\nlocalizations:\n  default:\n    THUMB: \"rue.jpg\"\n\u{2}version: 2.0\nroot:\n  thumb_image: ../../secret.jpg\n  register: X\\Launcher\\Installs\\720\\InstallDir\n",
        );
        write(&dir.join("Launcher/cache/assets/rue.jpg"), "jpg");
        write(&dir.join("Launcher/secret.jpg"), "jpg");

        let found = scan(&r, None, &|| true);
        assert_eq!(ids(&found), ["ubisoft-635", "ubisoft-720"]);
        let rue = found.iter().find(|f| f.id == "ubisoft-635").unwrap();
        assert_eq!((rue.name.as_str(), &rue.open), ("Rue Cobalt™", &Open::Uri("uplay://launch/635/0".into())));
        assert_eq!(rue.pictures, [Picture::Cover(dir.join("Launcher").join("cache").join("assets").join("rue.jpg"))]);
        let cita = found.iter().find(|f| f.id == "ubisoft-720").unwrap();
        assert_eq!((cita.name.as_str(), cita.pictures.len()), ("Petite Citadelle", 0));
        let _ = std::fs::remove_dir_all(dir);
    }
}
