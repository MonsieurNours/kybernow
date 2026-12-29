//! Premier lancement de KyberNow Station sous Linux (docs/station-linux.md) :
//! le paquet a tout installé, il reste l'accès et le premier appareil. La même
//! fenêtre que sous Windows et sur Mac s'ouvre à l'étape « Votre accès ».
//!
//! `kybernow-station-setup` laisse [`MARKER`] à la première initialisation ;
//! il part dès qu'un accès est choisi. Une Station déjà en service ne l'a pas.

use std::path::{Path, PathBuf};

/// Dans le dossier de la Station : l'accès n'a pas encore été choisi.
pub const MARKER: &str = "premier-lancement";
/// Les services de la session, dans l'ordre de démarrage.
pub const SERVICES: [&str; 3] = ["kybernow-admin.service", "kybernow-kyber.service", "kybernow-tray.service"];

/// `~/.local/share/kybernow/station`, chemin fixe comme celui des services.
pub fn station_dir() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"));
    std::env::var_os("STATION_DIR").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share/kybernow/station"))
}

/// L'accès est choisi. `password` : par un mot de passe, celui tiré au hasard
/// à l'initialisation ne vaut plus, son fichier s'en va.
pub fn chosen(dir: &Path, password: bool) {
    let _ = std::fs::remove_file(dir.join(MARKER));
    if password {
        let _ = std::fs::remove_file(dir.join("admin/mot-de-passe"));
    }
}

/// Démarre la Station tout de suite : après l'installation du paquet, les
/// services n'attendent plus la prochaine ouverture de session.
pub fn start_services() -> bool {
    std::process::Command::new("systemctl").arg("--user").arg("start").args(SERVICES).status().is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_mot_de_passe_au_hasard_part_avec_le_choix() {
        let dir = std::env::temp_dir().join(format!("kybernow-premier-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("admin")).unwrap();
        let write = || {
            std::fs::write(dir.join(MARKER), "").unwrap();
            std::fs::write(dir.join("admin/mot-de-passe"), "x").unwrap();
        };
        write();
        // Un compte : le mot de passe au hasard reste le seul d'Admin.
        chosen(&dir, false);
        assert!(!dir.join(MARKER).exists() && dir.join("admin/mot-de-passe").exists());
        write();
        chosen(&dir, true);
        assert!(!dir.join(MARKER).exists() && !dir.join("admin/mot-de-passe").exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
