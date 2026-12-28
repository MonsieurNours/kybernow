//! Où sont les bibliothèques des lanceurs sur cet ordinateur, pour le compte de
//! l'utilisateur, et ce qui dit qu'elles ont changé.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use sha2::{Digest, Sha256};

use super::registry::{Machine, Registry};
use super::{Found, epic, gog, heroic, steam, ubisoft};

pub struct Places {
    pub steam: Option<PathBuf>,
    /// `EpicGamesLauncher/Data/Manifests`.
    pub epic: Option<PathBuf>,
    /// Données du nouveau lanceur d'Epic (`com.epicgames.eglv2`).
    pub epic_new: Option<PathBuf>,
    /// Images de GOG Galaxy, d'Ubisoft Connect.
    pub gog_cache: Option<PathBuf>,
    pub ubisoft_cache: Option<PathBuf>,
    /// Dossiers de réglages de Heroic (paquet, Flatpak).
    pub heroic: Vec<PathBuf>,
    pub registry: Box<dyn Registry>,
    /// Dossiers du menu ou des apps : une installation y ajoute une entrée.
    pub menus: Vec<PathBuf>,
}

fn env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute())
}

impl Places {
    #[cfg(test)]
    pub fn none(registry: Box<dyn Registry>) -> Places {
        Places { steam: None, epic: None, epic_new: None, gog_cache: None, ubisoft_cache: None, heroic: Vec::new(), registry, menus: Vec::new() }
    }

    /// Celles du compte qui appelle.
    #[cfg(windows)]
    pub fn here() -> Places {
        let data = env("ProgramData").unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
        let menu = |base: PathBuf| base.join("Microsoft").join("Windows").join("Start Menu").join("Programs");
        Places {
            steam: crate::launch::own_steam_dir(),
            epic: Some(data.join("Epic").join("EpicGamesLauncher").join("Data").join("Manifests")),
            epic_new: env("LOCALAPPDATA").map(|d| d.join("com.epicgames.eglv2")),
            gog_cache: Some(data.join("GOG.com").join("Galaxy").join("webcache")),
            ubisoft_cache: env("LOCALAPPDATA").map(|d| d.join("Ubisoft Game Launcher").join("cache")),
            heroic: env("APPDATA").map(|d| d.join("heroic")).into_iter().collect(),
            registry: Box::new(Machine),
            menus: [Some(data), env("APPDATA")].into_iter().flatten().map(menu).collect(),
        }
    }

    #[cfg(target_os = "macos")]
    pub fn here() -> Places {
        let home = env("HOME").unwrap_or_default();
        Places {
            steam: crate::lend_sys::steam_dir(),
            epic: Some(home.join("Library/Application Support/Epic/EpicGamesLauncher/Data/Manifests")),
            epic_new: None,
            gog_cache: None,
            ubisoft_cache: None,
            heroic: vec![home.join("Library/Application Support/heroic")],
            registry: Box::new(Machine),
            menus: vec!["/Applications".into(), home.join("Applications")],
        }
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    pub fn here() -> Places {
        let home = env("HOME").unwrap_or_default();
        let config = env("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
        let text = |n: &str| std::env::var(n).ok();
        let dirs = crate::linux_apps::data_dirs(text("HOME").as_deref(), text("XDG_DATA_HOME").as_deref(), text("XDG_DATA_DIRS").as_deref());
        Places {
            steam: crate::lend_sys::steam_dir(),
            epic: None,
            epic_new: None,
            gog_cache: None,
            ubisoft_cache: None,
            heroic: vec![config.join("heroic"), home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic")],
            registry: Box::new(Machine),
            menus: dirs.into_iter().map(|d| d.join("applications")).collect(),
        }
    }

    /// Tous les jeux installés.
    pub fn scan(&self) -> Vec<Found> {
        let mut out = self.steam.as_deref().map(steam::scan).unwrap_or_default();
        out.extend(self.epic_new.as_deref().map(epic::scan_new).unwrap_or_default());
        out.extend(self.epic.as_deref().map(epic::scan).unwrap_or_default());
        out.extend(gog::scan(self.registry.as_ref(), self.gog_cache.as_deref()));
        out.extend(ubisoft::scan(self.registry.as_ref(), self.ubisoft_cache.as_deref()));
        out.extend(self.heroic.iter().flat_map(|d| heroic::scan(d)));
        out
    }

    /// Les dossiers dont la date change quand un jeu ou une app arrive ou part.
    pub fn watched(&self) -> Vec<String> {
        let mut out: Vec<PathBuf> = self.steam.as_deref().map(steam::libraries).unwrap_or_default().into_iter().map(|l| l.join("steamapps")).collect();
        out.extend(self.epic.clone());
        out.extend(self.epic_new.clone());
        out.extend(self.heroic.iter().flat_map(|d| heroic::watched(d)));
        out.extend(self.menus.iter().cloned());
        out.into_iter().filter(|p| p.is_dir()).map(|p| p.display().to_string()).collect()
    }
}

/// L'empreinte de ces dossiers et des installations du registre : quelques
/// dates à lire, sans ouvrir de fichier.
pub fn signature(watched: &[String]) -> String {
    signature_with(watched, &Machine)
}

fn signature_with(watched: &[String], registry: &dyn Registry) -> String {
    let mut h = Sha256::new();
    for dir in watched.iter().take(64) {
        let at = super::files::local(dir)
            .and_then(|d| std::fs::metadata(Path::new(&d)).ok())
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_millis());
        h.update(dir.as_bytes());
        h.update(at.to_le_bytes());
    }
    for key in [r"SOFTWARE\GOG.com\Games", r"SOFTWARE\Ubisoft\Launcher\Installs"] {
        for child in registry.children(key) {
            h.update(child.as_bytes());
            h.update([0]);
        }
    }
    hex::encode(&h.finalize()[..16])
}

#[cfg(test)]
mod tests {
    use super::super::registry::Fake;
    use super::super::tests::{ids, temp, write};
    use super::*;

    #[test]
    fn un_jeu_installe_change_l_empreinte() {
        let dir = temp("lieux");
        std::fs::create_dir_all(dir.join("Steam/steamapps")).unwrap();
        let places = |registry: Fake| Places { steam: Some(dir.join("Steam")), epic: Some(dir.join("absent")), menus: vec![dir.join("menu")], ..Places::none(Box::new(registry)) };
        let p = places(Fake::default());
        assert!(p.scan().is_empty());
        let watched = p.watched();
        assert_eq!(watched, [dir.join("Steam").join("steamapps").display().to_string()]);
        let before = signature_with(&watched, &Fake::default());
        assert_eq!(before, signature_with(&watched, &Fake::default()));
        std::thread::sleep(std::time::Duration::from_millis(20));
        steam::tests::manifest(&dir.join("Steam"), 101, "Valrouge", 4, 0);
        assert_ne!(before, signature_with(&watched, &Fake::default()));
        assert_eq!(ids(&p.scan()), ["steam-101"]);
        let mut r = Fake::default();
        let now = signature_with(&watched, &r);
        r.set(r"SOFTWARE\Ubisoft\Launcher\Installs\635", "InstallDir", "x");
        assert_ne!(now, signature_with(&watched, &r));
        write(&dir.join("x"), "");
        let _ = std::fs::remove_dir_all(dir);
    }
}
