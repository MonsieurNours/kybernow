//! Ouvrir un jeu, avec le compte de l'utilisateur : sa bibliothèque est relue
//! d'abord, et seul ce qu'elle dit est lancé. Admin ne donne qu'un identifiant.

use std::path::Path;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use super::{Found, Open, Places, Source};

/// Ce qui s'est passé en demandant le jeu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Asked {
    Starting,
    /// Son lanceur était fermé : il s'ouvre d'abord.
    Launcher,
    /// Le lanceur met le jeu à jour avant de l'ouvrir.
    Updating,
    /// Déjà ouvert, ramené devant.
    Front,
    /// Plus installé.
    Gone,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opened {
    pub asked: Asked,
    /// Le dossier du jeu, pour savoir quand il tourne.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launcher: Option<String>,
}

/// Ce que le système fait pour nous (simulé dans les essais).
pub trait Shell {
    fn running_in(&self, dir: &Path) -> Option<u32>;
    fn front(&self, pid: u32, dir: &Path);
    fn any_named(&self, names: &[&str]) -> bool;
    fn open(&self, id: &str, open: &Open) -> Result<()>;
}

/// Les programmes du lanceur qui ouvre ce jeu ; vide : il s'ouvre sans lanceur.
fn launcher_programs(f: &Found) -> &'static [&'static str] {
    match (f.launcher, f.source, &f.open) {
        (Some(_), _, _) => &["heroic", "heroic.exe"],
        (None, Source::Steam, _) => &["steam.exe", "steam_osx", "steam"],
        (None, Source::Epic, _) => &["EpicGamesLauncher.exe", "EpicGamesLauncher", "EpicGamesLauncher-Mac-Shipping"],
        (None, Source::Ubisoft, _) => &["upc.exe", "UbisoftConnect.exe"],
        (None, Source::Gog, Open::Program { path, .. }) if path.ends_with("GalaxyClient.exe") => &["GalaxyClient.exe"],
        _ => &[],
    }
}

pub fn open(places: &Places, id: &str, shell: &dyn Shell) -> Result<Opened> {
    let Some(f) = places.scan().into_iter().find(|f| f.id == id) else { return Ok(Opened { asked: Asked::Gone, dir: None, launcher: None }) };
    let programs = launcher_programs(&f);
    let launcher = (!programs.is_empty()).then(|| f.launcher.unwrap_or(f.source.launcher()).to_string());
    let dir = f.dir.as_ref().map(|d| d.display().to_string());
    if let Some(d) = &f.dir
        && let Some(pid) = shell.running_in(d)
    {
        shell.front(pid, d);
        return Ok(Opened { asked: Asked::Front, dir, launcher });
    }
    let awake = programs.is_empty() || shell.any_named(programs);
    shell.open(&f.id, &f.open)?;
    let asked = match (f.updating, awake) {
        (true, _) => Asked::Updating,
        (false, false) => Asked::Launcher,
        (false, true) => Asked::Starting,
    };
    Ok(Opened { asked, dir, launcher })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::super::registry::Fake;
    use super::super::steam::tests::manifest;
    use super::super::tests::temp;
    use super::*;

    #[derive(Default)]
    struct FakeShell {
        running: Option<u32>,
        launcher_open: bool,
        done: RefCell<Vec<String>>,
    }

    impl Shell for FakeShell {
        fn running_in(&self, _: &Path) -> Option<u32> {
            self.running
        }
        fn front(&self, pid: u32, _: &Path) {
            self.done.borrow_mut().push(format!("devant {pid}"));
        }
        fn any_named(&self, names: &[&str]) -> bool {
            assert!(names.contains(&"steam.exe"));
            self.launcher_open
        }
        fn open(&self, _: &str, open: &Open) -> Result<()> {
            self.done.borrow_mut().push(format!("{open:?}"));
            Ok(())
        }
    }

    #[test]
    fn la_bibliotheque_est_relue_avant_de_lancer() {
        let dir = temp("ouvrir");
        let places = Places { steam: Some(dir.clone()), ..Places::none(Box::new(Fake::default())) };
        let ask = |s: FakeShell| (open(&places, "steam-101", &s).unwrap(), s.done.into_inner());
        // Désinstallé, ou jamais vu : rien n'est lancé.
        assert_eq!(ask(FakeShell::default()), (Opened { asked: Asked::Gone, dir: None, launcher: None }, vec![]));
        manifest(&dir, 101, "Valrouge", 4, 0);
        let (o, done) = ask(FakeShell::default());
        assert_eq!((o.asked, o.launcher.as_deref()), (Asked::Launcher, Some("Steam")));
        assert_eq!(done, ["Uri(\"steam://rungameid/101\")"]);
        assert_eq!(ask(FakeShell { launcher_open: true, ..Default::default() }).0.asked, Asked::Starting);
        // Déjà lancé : devant, sans rien lancer de plus.
        let (o, done) = ask(FakeShell { running: Some(12), ..Default::default() });
        assert_eq!((o.asked, done), (Asked::Front, vec!["devant 12".to_string()]));
        // Une mise à jour attend.
        manifest(&dir, 101, "Valrouge", 6, 0);
        assert_eq!(ask(FakeShell { launcher_open: true, ..Default::default() }).0.asked, Asked::Updating);
        let _ = std::fs::remove_dir_all(dir);
    }
}
