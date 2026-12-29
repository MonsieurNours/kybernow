//! Désinstallation complète de KyberNow Station.
//!
//! ViGEmBus n'est pas retiré : d'autres logiciels (Steam, Sunshine…) peuvent s'en servir.
//! Le dossier d'installation est effacé par une commande différée, lancée par
//! [`schedule_removal`] une fois la boîte de fin fermée : le désinstalleur
//! tourne depuis ce dossier.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::install::{
    DISPLAY_CLASS_GUID, HIGH_PERFORMANCE_SCHEME, InstallRecord, KYBER_CERT, KYBER_CONFIG, RUN_KEY, Restore, SUDOVDA_HWID, UNINSTALL_KEY,
    read_record, remove_firewall_rules, wait_stopped,
};
use crate::sys::{self, run};

/// Mode « Utilisation normale » de Windows, repli si l'ancien mode a disparu.
const BALANCED_SCHEME: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";

/// Retire KyberNow Station. Avec `keep_data`, `C:\ProgramData\KyberNow` reste (réglages
/// d'Admin, certificat, appareils, journaux, sauvegardes), réservé aux
/// administrateurs, avec les réglages et le certificat de Kyber dans
/// `backups\\desinstallation` : une réinstallation les reprend. Cette copie est
/// faite et relue avant tout retrait ; si elle échoue, rien n'est retiré et la
/// Station repart.
pub fn run_uninstall(keep_data: bool) -> Result<()> {
    let dir = sys::install_dir();
    let record: Option<InstallRecord> = read_record(&dir);

    for service in ["kyber-admin", "kyber"] {
        let _ = run("sc", &["stop", service]);
        wait_stopped(service);
    }
    if keep_data && let Err(e) = put_aside(&dir, &crate::install::kept_dir()) {
        for service in ["kyber", "kyber-admin"] {
            let _ = run("sc", &["start", service]);
        }
        return Err(e);
    }
    for service in ["kyber-admin", "kyber"] {
        let _ = run("sc", &["delete", service]);
    }
    for exe in crate::common::KYBER_PROCESSES.iter().chain(&["kyber-admin.exe", "kybernow-tray.exe"]) {
        let _ = run("taskkill", &["/F", "/IM", exe]);
    }
    // Caméra de l'appareil (docs/webcam.md) : retirée de Windows avant ses fichiers.
    let camera = dir.join(r"kyber\kybernow-camera.exe");
    if camera.is_file() {
        let _ = run(&camera.display().to_string(), &["--uninstall"]);
    }
    // Icône : lancement à l'ouverture de session (celle de l'utilisateur qui désinstalle).
    let _ = run("reg", &["delete", RUN_KEY, "/v", "KyberNow", "/f"]);
    let _ = run("reg", &["delete", crate::install::LEGACY_RUN_KEY, "/v", "KyberNow", "/f"]);
    remove_firewall_rules();

    if record.as_ref().is_none_or(|r| r.virtual_display) {
        let nefconc = dir.join(r"drivers\sudovda\nefconc.exe");
        if nefconc.exists() {
            let _ = run(&nefconc.display().to_string(), &["--remove-device-node", "--hardware-id", SUDOVDA_HWID, "--class-guid", DISPLAY_CLASS_GUID]);
        }
        remove_driver_package("sudovda.inf");
        if let Some(thumb) = record.as_ref().and_then(|r| r.sudovda_thumbprint.clone()) {
            let _ = run("certutil", &["-delstore", "Root", &thumb]);
            let _ = run("certutil", &["-delstore", "TrustedPublisher", &thumb]);
        }
    }
    if let Some(record) = &record {
        restore_windows(&record.restore);
    }

    let _ = run("reg", &["delete", UNINSTALL_KEY, "/f"]);
    // Tout le dossier du menu Démarrer : raccourcis actuels (« KyberNow Station »,
    // « KyberNow Admin ») et ceux des versions précédentes (« KyberNow », « Console KyberNow »).
    let _ = std::fs::remove_dir_all(crate::install::start_menu_dir());
    if !keep_data {
        let _ = std::fs::remove_dir_all(sys::data_dir());
        forget_profiles();
    }

    let current = std::env::current_exe().ok();
    for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if Some(&path) == current.as_ref() {
            continue;
        }
        let _ = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
    }
    Ok(())
}

/// Les comptes des appareils et le certificat qu'ils reconnaissent, qui sont
/// sous Program Files, copiés dans `kept`. La copie se fait à côté : celle d'une
/// désinstallation précédente ne cède la place qu'à une copie entière et relue.
fn put_aside(dir: &Path, kept: &Path) -> Result<()> {
    let kyber = dir.join("kyber");
    let config = dir.join(KYBER_CONFIG.replace('\\', std::path::MAIN_SEPARATOR_STR));
    if !config.is_file() {
        // Station déjà incomplète : rien de mieux que ce qui était gardé.
        return Ok(());
    }
    let (fresh, old) = (kept.with_extension("nouveau"), kept.with_extension("ancien"));
    for rest in [&fresh, &old] {
        if rest.exists() {
            std::fs::remove_dir_all(rest).with_context(|| rest.display().to_string())?;
        }
    }
    std::fs::create_dir_all(&fresh).with_context(|| fresh.display().to_string())?;
    for file in [config, kyber.join(KYBER_CERT[0]), kyber.join(KYBER_CERT[1]), dir.join("kybernow.json")] {
        if let Some(name) = file.file_name().filter(|_| file.exists()) {
            crate::install::copy_checked(&file, &fresh.join(name))?;
        }
    }
    let had = kept.exists();
    if had {
        std::fs::rename(kept, &old).with_context(|| kept.display().to_string())?;
    }
    if let Err(e) = std::fs::rename(&fresh, kept) {
        if had {
            let _ = std::fs::rename(&old, kept);
        }
        return Err(e).with_context(|| kept.display().to_string());
    }
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}

/// Ce que l'icône et Admin rangent dans `%LOCALAPPDATA%\KyberNow`. L'app Link y
/// a aussi ses journaux : on ne retire que ces noms, puis le dossier s'il est vide.
const PROFILE_ITEMS: [&str; 8] = ["agent", "local-token", "setup-code.txt", "avis.json", "station.png", "tray-webview", "lend", "station"];
/// Le nom de l'icône auprès des notifications de Windows (server/tray/src/os/toast.rs).
const TOAST_APP: &str = "LesLignesClaires.KyberNow.Station";

/// « Tout effacer », dans chaque compte de l'ordinateur : l'installateur tourne
/// parfois avec celui d'un autre administrateur.
fn forget_profiles() {
    let list = sys::powershell(
        "Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\ProfileList\\S-1-5-21-*','HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\ProfileList\\S-1-12-1-*' -ErrorAction SilentlyContinue | ForEach-Object { $_.PSChildName + '|' + $_.ProfileImagePath }",
    )
    .unwrap_or_default();
    for (sid, home) in profiles(&list) {
        forget_profile(&home.join("AppData").join("Local").join("KyberNow"));
        // Sans effet si ce compte n'a pas de session ouverte : son registre n'est pas chargé.
        let _ = run("reg", &["delete", &format!(r"HKU\{sid}\Software\Classes\AppUserModelId\{TOAST_APP}"), "/f"]);
        let _ = run("reg", &["delete", &format!(r"HKU\{sid}\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\{TOAST_APP}"), "/f"]);
    }
}

fn profiles(list: &str) -> Vec<(String, PathBuf)> {
    let sid = |s: &str| s.starts_with("S-1-") && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    list.lines().filter_map(|l| l.trim().split_once('|')).filter(|(s, home)| sid(s) && !home.is_empty()).map(|(s, home)| (s.into(), home.into())).collect()
}

fn forget_profile(dir: &Path) {
    // Un vrai dossier seulement, jamais un lien.
    if !std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) {
        return;
    }
    for item in PROFILE_ITEMS {
        let path = dir.join(item);
        let _ = if std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir()) { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
    }
    let _ = std::fs::remove_dir(dir);
}

/// Efface le dossier d'installation quelques secondes après la sortie du
/// désinstalleur. À appeler juste avant de quitter, après la boîte de fin.
pub fn schedule_removal() {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Ligne passée telle quelle : les arguments de Rust échapperaient les
        // guillemets en \", que cmd ne comprend pas (le dossier restait).
        // `ping` par son chemin complet : cmd chercherait d'abord dans le
        // dossier courant (le dossier temporaire). Sans guillemets (cmd /C
        // retirerait le premier et le dernier de la ligne) : `%SystemRoot%`
        // n'a pas d'espace.
        let ping = sys::resolve("ping");
        let script = format!("/C {} 127.0.0.1 -n 4 > nul & rmdir /s /q \"{}\"", ping.display(), sys::install_dir().display());
        let _ = std::process::Command::new(sys::resolve("cmd"))
            .raw_arg(script)
            // Pas depuis le dossier à effacer.
            .current_dir(std::env::temp_dir())
            .creation_flags(0x0800_0000 | 0x0000_0008) // sans fenêtre, détaché
            .spawn();
    }
}

/// Retire du magasin de pilotes (DriverStore) les paquets dont le nom
/// d'origine est `original` : `pnputil /delete-driver oemNN.inf /uninstall`.
fn remove_driver_package(original: &str) {
    let Ok(out) = run("pnputil", &["/enum-drivers"]) else { return };
    for published in published_infs(&sys::text(&out), original) {
        let _ = run("pnputil", &["/delete-driver", &published, "/uninstall", "/force"]);
    }
}

/// Noms publiés (`oemNN.inf`) des paquets dont le nom d'origine est
/// `original`, dans la sortie de `pnputil /enum-drivers`. Les intitulés
/// changent avec la langue de Windows : seules les valeurs comptent, bloc par bloc.
pub fn published_infs(text: &str, original: &str) -> Vec<String> {
    let value = |line: &str| line.split_once(':').map(|(_, v)| v.trim().to_string()).unwrap_or_default();
    text.replace("\r\n", "\n")
        .split("\n\n")
        .filter(|block| block.lines().any(|l| value(l).eq_ignore_ascii_case(original)))
        .filter_map(|block| {
            block.lines().map(value).find(|v| {
                let v = v.to_ascii_lowercase();
                v.starts_with("oem") && v.ends_with(".inf") && v[3..v.len() - 4].bytes().all(|b| b.is_ascii_digit())
            })
        })
        .collect()
}

/// Remet le mode d'alimentation et la catégorie du réseau d'avant KyberNow.
fn restore_windows(restore: &Restore) {
    // Seulement si l'ordinateur est encore dans le mode de KyberNow : un autre
    // choix fait depuis par l'utilisateur est gardé.
    let active = run("powercfg", &["/getactivescheme"]).ok().and_then(|o| crate::install::find_guid(&sys::text(&o), ""));
    let ours = |g: &str| g == HIGH_PERFORMANCE_SCHEME || restore.created_power_scheme.as_deref() == Some(g);
    if active.as_deref().is_some_and(|g| !ours(g)) {
        if let Some(created) = &restore.created_power_scheme {
            let _ = run("powercfg", &["/delete", created]);
        }
    } else if let Some(created) = &restore.created_power_scheme {
        let back = restore.power_scheme.as_deref().unwrap_or(BALANCED_SCHEME);
        if run("powercfg", &["/setactive", back]).is_ok_and(|o| !o.status.success()) {
            let _ = run("powercfg", &["/setactive", BALANCED_SCHEME]);
        }
        let _ = run("powercfg", &["/delete", created]);
    } else if let Some(previous) = restore.power_scheme.as_deref().filter(|g| *g != HIGH_PERFORMANCE_SCHEME) {
        let _ = run("powercfg", &["/setactive", previous]);
    }
    if let Some(network) = &restore.public_network {
        // Seulement si c'est toujours le même réseau sur la même carte.
        let name = network.name.replace('\'', "''");
        let _ = sys::powershell(&format!(
            "$p = Get-NetConnectionProfile -InterfaceIndex {} -ErrorAction SilentlyContinue; \
             if ($p -and $p.Name -eq '{name}' -and $p.NetworkCategory -eq 'Private') {{ \
             Set-NetConnectionProfile -InterfaceIndex {} -NetworkCategory Public }}",
            network.interface_index, network.interface_index
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bench(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("kybernow-retrait-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (dir, kept) = (root.join("KyberNow"), root.join("backups/desinstallation"));
        std::fs::create_dir_all(dir.join("kyber")).unwrap();
        for file in ["kyber/kyber_config.toml", "kyber/kybertest_cert.pem", "kyber/kybertest_key.pem", "kybernow.json"] {
            std::fs::write(dir.join(file), format!("neuf {file}")).unwrap();
        }
        (root, dir, kept)
    }

    #[test]
    fn les_reglages_sont_copies_et_relus() {
        let (root, dir, kept) = bench("copie");
        std::fs::create_dir_all(&kept).unwrap();
        std::fs::write(kept.join("kyber_config.toml"), "d'avant").unwrap();
        put_aside(&dir, &kept).unwrap();
        assert_eq!(std::fs::read_to_string(kept.join("kyber_config.toml")).unwrap(), "neuf kyber/kyber_config.toml");
        assert_eq!(std::fs::read_dir(&kept).unwrap().count(), 4);
        assert_eq!(std::fs::read_dir(root.join("backups")).unwrap().count(), 1, "ni copie en cours, ni ancienne");
        let _ = std::fs::remove_dir_all(root);
    }

    /// Un fichier qui ne se copie pas : la désinstallation s'arrête là, et la copie d'avant reste.
    #[test]
    fn une_copie_ratee_arrete_la_desinstallation() {
        let (root, dir, kept) = bench("ratee");
        std::fs::create_dir_all(&kept).unwrap();
        std::fs::write(kept.join("kyber_config.toml"), "d'avant").unwrap();
        // Un dossier à la place de la clé : illisible, même pour un administrateur.
        std::fs::remove_file(dir.join("kyber/kybertest_key.pem")).unwrap();
        std::fs::create_dir(dir.join("kyber/kybertest_key.pem")).unwrap();
        assert!(put_aside(&dir, &kept).is_err());
        assert_eq!(std::fs::read_to_string(kept.join("kyber_config.toml")).unwrap(), "d'avant");
        assert!(dir.join("kyber/kyber_config.toml").is_file());
        // Station déjà vide : ce qui était gardé le reste.
        std::fs::remove_file(dir.join("kyber/kyber_config.toml")).unwrap();
        put_aside(&dir, &kept).unwrap();
        assert_eq!(std::fs::read_to_string(kept.join("kyber_config.toml")).unwrap(), "d'avant");
        let _ = std::fs::remove_dir_all(root);
    }

    /// « Tout effacer » vide le profil des fichiers de la Station ; ceux de l'app Link restent.
    #[test]
    fn le_profil_est_vide_sauf_ce_qui_est_a_l_app() {
        let (root, dir, _) = bench("profil");
        let profile = dir.join("profil");
        std::fs::create_dir_all(profile.join("tray-webview/EBWebView")).unwrap();
        std::fs::create_dir_all(profile.join("agent")).unwrap();
        for f in ["local-token", "avis.json", "station.png", "setup.log"] {
            std::fs::write(profile.join(f), "x").unwrap();
        }
        forget_profile(&profile);
        let left: Vec<_> = std::fs::read_dir(&profile).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(left, ["setup.log"]);
        std::fs::remove_file(profile.join("setup.log")).unwrap();
        forget_profile(&profile);
        assert!(!profile.exists());
        assert_eq!(profiles("S-1-5-21-1-1001|C:\\Users\\Zoé\r\nautre|x\r\n"), [("S-1-5-21-1-1001".to_string(), PathBuf::from("C:\\Users\\Zoé"))]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn sudovda_package_is_found_whatever_the_language() {
        let fr = "Pilotes tiers Microsoft PnP\r\n\r\nNom publié :              oem12.inf\r\nNom d'origine :           nvhda.inf\r\nNom du fournisseur :      NVIDIA\r\n\r\nNom publié :              oem57.inf\r\nNom d'origine :           sudovda.inf\r\nNom du fournisseur :      SudoMaker\r\nNom de la classe :        Cartes graphiques\r\n\r\nNom publié : oem60.inf\r\nNom d'origine : SudoVDA.inf\r\n";
        assert_eq!(published_infs(fr, "sudovda.inf"), ["oem57.inf", "oem60.inf"]);
        let en = "Published Name:     oem3.inf\nOriginal Name:      steamstreamingspeakers.inf\n\nPublished Name:     oem9.inf\nOriginal Name:      sudovda.inf\n";
        assert_eq!(published_infs(en, "sudovda.inf"), ["oem9.inf"]);
        assert!(published_infs(en, "absent.inf").is_empty());
    }
}
