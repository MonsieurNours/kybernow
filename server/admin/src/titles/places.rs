//! Où sont les bibliothèques des lanceurs sur cet ordinateur, pour le compte de
//! l'utilisateur, et ce qui dit qu'elles ont changé.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use sha2::{Digest, Sha256};

use super::registry::{Machine, Registry};
use super::files::Go;
use super::{Found, Source, epic, gog, heroic, is_id, steam, ubisoft};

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

    /// Tous les jeux installés ; `go` est regardé entre deux fichiers.
    pub fn scan(&self, go: Go) -> Vec<Found> {
        let mut out = self.steam.as_deref().map(|d| steam::scan(d, go)).unwrap_or_default();
        out.extend(self.epic_new.as_deref().map(|d| epic::scan_new(d, go)).unwrap_or_default());
        out.extend(self.epic.as_deref().map(|d| epic::scan(d, go)).unwrap_or_default());
        out.extend(gog::scan(self.registry.as_ref(), self.gog_cache.as_deref(), go));
        out.extend(ubisoft::scan(self.registry.as_ref(), self.ubisoft_cache.as_deref(), go));
        out.extend(self.heroic.iter().flat_map(|d| heroic::scan(d, go)));
        out
    }

    /// Le jeu `id` seul, dans la bibliothèque de son lanceur, avec les mêmes
    /// priorités que [`Self::scan`] ; sans ses images.
    pub fn find(&self, id: &str) -> Option<Found> {
        let (source, own) = id.split_once('-').filter(|_| is_id(id))?;
        let in_heroic = |source| self.heroic.iter().find_map(|d| heroic::find(d, source, own));
        match source {
            "steam" => steam::installed(self.steam.as_deref()?, own.parse().ok()?),
            "epic" => self
                .epic_new
                .as_deref()
                .and_then(|d| epic::find_new(d, own))
                .or_else(|| epic::find(self.epic.as_deref()?, own))
                .or_else(|| in_heroic(Source::Epic)),
            "gog" => gog::find(self.registry.as_ref(), None, own).or_else(|| in_heroic(Source::Gog)),
            "ubisoft" => ubisoft::find(self.registry.as_ref(), own.parse().ok()?),
            _ => None,
        }
        .filter(|f| f.id == id)
    }

    /// Bibliothèques sur un disque que l'on ne lit pas.
    pub fn left_out(&self) -> usize {
        self.steam.as_deref().map_or(0, steam::left_out)
    }

    /// Les dossiers dont la date change quand un jeu ou une app arrive ou part.
    pub fn watched(&self) -> Vec<String> {
        // Celles d'un disque débranché aussi : son retour fera relire.
        let steam = self.steam.as_deref().map(steam::libraries).unwrap_or_default().into_iter().map(|l| l.join("steamapps"));
        let mut out: Vec<PathBuf> = Vec::new();
        out.extend(self.epic.clone());
        out.extend(self.epic_new.clone());
        out.extend(self.heroic.iter().flat_map(|d| heroic::watched(d)));
        out.extend(self.menus.iter().cloned());
        steam.chain(out.into_iter().filter(|p| p.is_dir())).map(|p| p.display().to_string()).collect()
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

    /// Un seul titre cherché : le même que dans la lecture entière, sans images.
    #[test]
    fn un_titre_se_trouve_seul() {
        let dir = temp("seul");
        let s = |p: &Path| p.display().to_string();
        steam::tests::manifest(&dir.join("Steam"), 101, "Valrouge", 6, 0);
        write(&dir.join("Steam/appcache/librarycache/101/library_600x900.jpg"), "jpg");
        write(&dir.join("epic/a.item"), &serde_json::json!({ "DisplayName": "Col", "AppName": "Col", "CatalogNamespace": "n", "CatalogItemId": "i", "AppCategories": ["games"], "InstallLocation": s(&dir), "LaunchExecutable": "x" }).to_string());
        write(&dir.join("neuf/installations.jsonl"), &serde_json::json!({ "installationId": "k", "complete": true, "dir": s(&dir), "namespace": "n", "itemId": "i", "artifactId": "Potager", "launchExecutable": "Potager.exe" }).to_string());
        write(&dir.join("heroic/legendaryConfig/legendary/installed.json"), r#"{"Graines":{"title":"Graines","install_path":"/x"}}"#);
        write(&dir.join("heroic/gog_store/installed.json"), r#"{"installed":[{"appName":"77","install_path":"/y"}]}"#);
        write(&dir.join("heroic/store_cache/gog_library.json"), r#"{"games":[{"app_name":"77","title":"Profondeur 300"}]}"#);
        std::fs::create_dir_all(dir.join("Rue")).unwrap();
        let mut r = Fake::default();
        r.set(r"SOFTWARE\Ubisoft\Launcher\Installs\635", "InstallDir", &s(&dir.join("Rue")));
        write(&dir.join("Rue/veilleuse.exe"), "exe");
        r.set(r"SOFTWARE\GOG.com\Games\1207", "gameName", "La Veilleuse").set(r"SOFTWARE\GOG.com\Games\1207", "path", &s(&dir.join("Rue"))).set(r"SOFTWARE\GOG.com\Games\1207", "exe", &s(&dir.join("Rue/veilleuse.exe")));
        let p = Places { steam: Some(dir.join("Steam")), epic: Some(dir.join("epic")), epic_new: Some(dir.join("neuf")), heroic: vec![dir.join("heroic")], ..Places::none(Box::new(r)) };
        let all = p.scan(&|| true);
        assert_eq!(ids(&all), ["epic-Col", "epic-Graines", "epic-Potager", "gog-1207", "gog-77", "steam-101", "ubisoft-635"]);
        for f in &all {
            let one = p.find(&f.id).unwrap_or_else(|| panic!("{}", f.id));
            assert_eq!((&one.open, &one.dir, one.launcher, one.updating), (&f.open, &f.dir, f.launcher, f.updating), "{}", f.id);
            assert!(!one.pictures.iter().any(|p| matches!(p, super::super::Picture::Cover(_))));
        }
        for bad in ["steam-0101", "steam-9", "epic-col", "gog-../x", "ubisoft-0", "app-1", "steam", ""] {
            assert!(p.find(bad).is_none(), "{bad}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn un_jeu_installe_change_l_empreinte() {
        let dir = temp("lieux");
        std::fs::create_dir_all(dir.join("Steam/steamapps")).unwrap();
        let places = |registry: Fake| Places { steam: Some(dir.join("Steam")), epic: Some(dir.join("absent")), menus: vec![dir.join("menu")], ..Places::none(Box::new(registry)) };
        let p = places(Fake::default());
        assert!(p.scan(&|| true).is_empty());
        let watched = p.watched();
        assert_eq!(watched, [dir.join("Steam").join("steamapps").display().to_string()]);
        let before = signature_with(&watched, &Fake::default());
        assert_eq!(before, signature_with(&watched, &Fake::default()));
        std::thread::sleep(std::time::Duration::from_millis(20));
        steam::tests::manifest(&dir.join("Steam"), 101, "Valrouge", 4, 0);
        assert_ne!(before, signature_with(&watched, &Fake::default()));
        assert_eq!(ids(&p.scan(&|| true)), ["steam-101"]);
        let mut r = Fake::default();
        let now = signature_with(&watched, &r);
        r.set(r"SOFTWARE\Ubisoft\Launcher\Installs\635", "InstallDir", "x");
        assert_ne!(now, signature_with(&watched, &r));
        write(&dir.join("x"), "");
        let _ = std::fs::remove_dir_all(dir);
    }
}
