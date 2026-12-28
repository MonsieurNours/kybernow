//! « Envoyer le journal » (docs/link-ui.md, « Réglages de l'app › À propos ») : les étapes à l'écran et leurs textes.
//! Au bureau, le journal part dans un e-mail, sinon par le bouton « Télécharger le journal » ; sur le Steam Deck en mode
//! Jeu, au salon et sur KyberNow Link OS, il passe par un QR code : chiffré sur l'appareil, déposé sur le relais
//! (docs/relais.md, « Dépôt d'un journal »), ouvert par le téléphone. Sans SDL ni cœur : l'envoi au bureau et son
//! enregistrement sont ici ; le pilote (`device::journal`) prépare le contenu, chiffre et dépose le QR code.

use crate::i18n::tr;

/// Le nom du fichier, partout.
pub const FILE_NAME: &str = "kybernow-journal.txt";

/// Où en est l'envoi du journal (QR code, ou e-mail/téléchargement au bureau).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JournalStep {
    /// « Préparation du journal… »
    Preparing,
    /// Au bureau, sans messagerie : le fichier temporaire est prêt à télécharger.
    Download { path: String },
    /// Au bureau : le choix du dossier et l'enregistrement sont en cours.
    Saving { path: String },
    /// Au bureau : le fichier est enregistré, le chemin reste affiché jusqu'à « Terminé ».
    Saved { path: String },
    /// « Envoi du journal… »
    Uploading,
    /// Le QR code (l'adresse du dépôt, la clé après `#k=`).
    Qr { url: String },
    /// « Journal ouvert sur le téléphone. »
    Opened,
    /// Une heure passée : « Ce QR code a expiré. »
    Expired,
    /// Relais injoignable, relais d'avant (sans dépôt), trop d'envois.
    RelayDown,
    OldRelay,
    TooMany,
}

impl JournalStep {
    /// Le texte de l'étape (sous le titre « Envoyer le journal »).
    pub fn text(&self) -> &'static str {
        match self {
            JournalStep::Preparing => preparing(),
            JournalStep::Download { .. } => tr("Aucune messagerie n'a été trouvée. Téléchargez le journal pour choisir où l'enregistrer.", "No mail client was found. Download the log to choose where to save it."),
            JournalStep::Saving { .. } => tr("Enregistrement du journal…", "Saving the log…"),
            JournalStep::Saved { .. } => tr("Journal enregistré :", "Log saved:"),
            JournalStep::Uploading => tr("Envoi du journal…", "Uploading the log…"),
            JournalStep::Qr { .. } => tr("Scannez ce QR code avec votre téléphone, puis enregistrez ou partagez le journal.", "Scan this QR code with your phone, then save or share the log."),
            JournalStep::Opened => tr("Journal ouvert sur le téléphone.", "Log opened on the phone."),
            JournalStep::Expired => tr("Ce QR code a expiré.", "This QR code has expired."),
            JournalStep::RelayDown => tr("Le relais ne répond pas : vérifiez la connexion à Internet, puis réessayez.", "The relay isn't answering: check the internet connection, then try again."),
            JournalStep::OldRelay => tr("Ce relais ne prend pas encore les journaux : il doit être mis à jour.", "This relay doesn't take logs yet: it needs updating."),
            JournalStep::TooMany => tr("Trop d'envois : réessayez dans une heure.", "Too many uploads: try again in an hour."),
        }
    }

    /// Le bouton de l'étape : « Télécharger le journal » au bureau sans messagerie, « Nouveau QR code » une fois expiré,
    /// « Réessayer » si le relais ne répond pas, sinon « Terminé » (qui retire un dépôt pas encore ouvert).
    pub fn button(&self) -> &'static str {
        match self {
            JournalStep::Download { .. } => tr("Télécharger le journal", "Download the log"),
            JournalStep::Expired => tr("Nouveau QR code", "New QR code"),
            JournalStep::RelayDown => tr("Réessayer", "Try again"),
            _ => done(),
        }
    }

    /// Le bouton relance l'envoi (sinon il ferme).
    pub fn retries(&self) -> bool {
        matches!(self, JournalStep::Expired | JournalStep::RelayDown)
    }

    /// Une attente (le cercle tourne).
    pub fn busy(&self) -> bool {
        matches!(self, JournalStep::Preparing | JournalStep::Saving { .. } | JournalStep::Uploading)
    }
}

/// Ce que l'envoi au bureau a fait.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JournalDone {
    /// La fenêtre d'un e-mail s'est ouverte, le fichier joint.
    Email,
    /// Aucune messagerie : le fichier temporaire est prêt, à cet endroit.
    Download(String),
    /// Enregistré à cet endroit (pas d'app d'e-mail).
    Saved(String),
    /// Ni l'un ni l'autre : la raison.
    Failed(String),
}

impl JournalDone {
    /// L'avis bref après l'envoi au bureau.
    pub fn notice(&self) -> Option<String> {
        match self {
            JournalDone::Email | JournalDone::Download(_) | JournalDone::Saved(_) => None,
            JournalDone::Failed(e) => Some(format!("{} ({e})", tr("Le journal n'a pas pu être préparé", "The log couldn't be prepared"))),
        }
    }
}

/// Le titre, le bouton des Réglages de l'app.
pub fn title() -> &'static str {
    tr("Envoyer le journal", "Send the log")
}

/// « Préparation du journal… », à la place du bouton pendant la préparation.
pub fn preparing() -> &'static str {
    tr("Préparation du journal…", "Preparing the log…")
}

/// L'aide du bouton : au bureau (e-mail), ou par le téléphone (QR code).
pub fn help(qr: bool) -> &'static str {
    if qr {
        tr(
            "Si l'app se ferme ou qu'une session se coupe, ce fichier texte raconte ce qui s'est passé. Il passe par votre téléphone : vous choisissez à qui l'envoyer.",
            "If the app closes or a session cuts out, this text file tells what happened. It goes through your phone: you choose who to send it to.",
        )
    } else {
        tr(
            "Si l'app se ferme ou qu'une session se coupe, ce fichier texte raconte ce qui s'est passé. Joignez-le à votre message : vous choisissez à qui l'envoyer.",
            "If the app closes or a session cuts out, this text file tells what happened. Attach it to your message: you choose who to send it to.",
        )
    }
}

/// Sous le QR code, en petit.
pub fn encrypted_note() -> &'static str {
    tr("Chiffré sur cet appareil : seul ce QR code l'ouvre. Il sert une fois, pendant une heure.", "Encrypted on this device: only this QR code opens it. It works once, for one hour.")
}

pub fn done() -> &'static str {
    tr("Terminé", "Done")
}

/// Le sujet de l'e-mail.
pub fn subject(version: &str) -> String {
    format!("{} {version}", tr("Journal de KyberNow Link", "KyberNow Link log"))
}

/// Au bureau : ouvre la messagerie avec le journal joint ; si elle est absente, garde le fichier pour le bouton
/// « Télécharger le journal ».
pub fn by_email(text: &str, version: &str) -> JournalDone {
    by_email_with_tool(text, version, "xdg-email")
}

/// Comme [`by_email`], avec le programme injectable pour les essais.
fn by_email_with_tool(text: &str, version: &str, tool: &str) -> JournalDone {
    let dir = std::env::temp_dir().join(format!("kybernow-journal-{}", std::process::id()));
    let path = dir.join(FILE_NAME);
    if let Err(e) = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&path, text)) {
        return JournalDone::Failed(e.to_string());
    }
    let subject = subject(version);
    let mailed = std::process::Command::new(tool).arg("--subject").arg(&subject).arg("--attach").arg(&path).status().is_ok_and(|s| s.success());
    if mailed {
        log::info!("journal : fenêtre d'e-mail ouverte");
        return JournalDone::Email;
    }
    log::info!("journal : pas d'app d'e-mail, téléchargement proposé");
    JournalDone::Download(path.display().to_string())
}

/// Le dossier Téléchargements du compte utilisateur, même si l'app a été lancée en root par `sudo` ou `pkexec`.
pub fn downloads_dir() -> std::path::PathBuf {
    let home = user_home();
    downloads_dir_from("xdg-user-dir", &home, std::env::var_os("HOME").map(std::path::PathBuf::from))
}

/// Le home du compte réel : celui qui a lancé `sudo`/`pkexec` si l'app est root, sinon le compte effectif.
fn user_home() -> std::path::PathBuf {
    let euid = unsafe { libc::geteuid() };
    let original = ["SUDO_UID", "PKEXEC_UID"].into_iter().find_map(|name| {
        std::env::var(name).ok().and_then(|v| v.parse().ok()).filter(|uid| *uid != 0)
    });
    home_from_uid(euid, original, std::env::var_os("HOME").map(std::path::PathBuf::from), &passwd_home)
}

/// Choisit le compte dont il faut lire le home, sans dépendre de l'environnement des essais.
fn home_from_uid(
    euid: libc::uid_t,
    original: Option<libc::uid_t>,
    fallback: Option<std::path::PathBuf>,
    lookup: &dyn Fn(libc::uid_t) -> Option<std::path::PathBuf>,
) -> std::path::PathBuf {
    let uid = if euid == 0 { original.unwrap_or(euid) } else { euid };
    lookup(uid).or(fallback).unwrap_or_default()
}

/// Le home inscrit dans la base des comptes (`getpwuid_r`, qui ne partage pas de tampon entre les fils).
fn passwd_home(uid: libc::uid_t) -> Option<std::path::PathBuf> {
    use std::os::unix::ffi::OsStrExt;

    let mut pwd = std::mem::MaybeUninit::<libc::passwd>::uninit();
    let mut result = std::ptr::null_mut();
    let mut buffer = vec![0_u8; 16 * 1024];
    let status = unsafe { libc::getpwuid_r(uid, pwd.as_mut_ptr(), buffer.as_mut_ptr().cast(), buffer.len(), &mut result) };
    if status != 0 || result.is_null() {
        return None;
    }
    let pwd = unsafe { pwd.assume_init() };
    if pwd.pw_dir.is_null() {
        return None;
    }
    let home = unsafe { std::ffi::CStr::from_ptr(pwd.pw_dir) }.to_bytes();
    if home.is_empty() { None } else { Some(std::path::PathBuf::from(std::ffi::OsStr::from_bytes(home))) }
}

/// Interroge `xdg-user-dir` avec le home choisi ; l'outil est injectable pour les essais.
fn downloads_dir_from(tool: &str, home: &std::path::Path, home_env: Option<std::path::PathBuf>) -> std::path::PathBuf {
    let mut command = std::process::Command::new(tool);
    command.arg("DOWNLOAD").env("HOME", home);
    if home_env.as_deref() != Some(home) {
        // Ne pas laisser un XDG_CONFIG_HOME hérité de root lire les dossiers de root.
        command.env("XDG_CONFIG_HOME", home.join(".config"));
    }
    if let Ok(out) = command.output() {
        let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if out.status.success() && !p.is_empty() {
            let path = std::path::PathBuf::from(p);
            if path.is_absolute() {
                return path;
            }
        }
    }
    [home.join("Téléchargements"), home.join("Downloads")].into_iter().find(|d| d.is_dir()).unwrap_or_else(|| home.join("Downloads"))
}

/// Enregistre le fichier temporaire par le bouton « Télécharger le journal » : choix du dossier, sinon Téléchargements.
pub fn save_download(path: &std::path::Path) -> JournalDone {
    let proposed = downloads_dir().join(FILE_NAME);
    save_download_to(path, &proposed, "zenity", "kdialog")
}

/// Enregistrement avec le dossier proposé et les outils injectables pour les essais.
fn save_download_to(path: &std::path::Path, proposed: &std::path::Path, zenity: &str, kdialog: &str) -> JournalDone {
    // La fenêtre d'enregistrement du bureau (GNOME : zenity ; KDE : kdialog) ; annulée : rien n'est enregistré.
    let chosen = save_dialog(zenity, &["--file-selection", "--save", "--confirm-overwrite", &format!("--filename={}", proposed.display())])
        .or_else(|| save_dialog(kdialog, &["--getsavefilename", &proposed.display().to_string()]));
    let target = match chosen {
        Some(Ok(p)) => p,
        Some(Err(())) => return JournalDone::Failed(tr("enregistrement annulé", "save cancelled").into()),
        None => proposed.to_path_buf(),
    };
    if let Some(parent) = target.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    match std::fs::copy(path, &target) {
        Ok(_) => JournalDone::Saved(target.display().to_string()),
        Err(e) => JournalDone::Failed(e.to_string()),
    }
}

/// Une fenêtre d'enregistrement : `None` si l'outil manque, `Err` si elle est annulée.
fn save_dialog(tool: &str, args: &[&str]) -> Option<Result<std::path::PathBuf, ()>> {
    let out = std::process::Command::new(tool).args(args).output().ok()?;
    let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Some(if out.status.success() && !p.is_empty() { Ok(p.into()) } else { Err(()) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script(path: &std::path::Path, body: &str) {
        use std::os::unix::fs::PermissionsExt;

        std::fs::write(path, body).unwrap();
        let mut permissions = std::fs::metadata(path).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(path, permissions).unwrap();
    }

    #[test]
    fn textes_de_link_ui() {
        crate::i18n::force_english(false);
        assert_eq!(JournalStep::Qr { url: String::new() }.button(), "Terminé");
        assert_eq!((JournalStep::Expired.button(), JournalStep::Expired.retries()), ("Nouveau QR code", true));
        assert_eq!(JournalStep::RelayDown.button(), "Réessayer");
        assert_eq!(JournalStep::Download { path: String::new() }.button(), "Télécharger le journal");
        assert!(JournalStep::Saving { path: String::new() }.busy());
        assert!(!JournalStep::Saved { path: String::new() }.busy());
        assert!(JournalStep::Uploading.busy() && !JournalStep::Opened.busy());
        crate::i18n::force_english(true);
        assert_eq!(JournalStep::OldRelay.text(), "This relay doesn't take logs yet: it needs updating.");
        assert_eq!(JournalStep::Download { path: String::new() }.button(), "Download the log");
        assert_eq!(title(), "Send the log");
        crate::i18n::force_english(false);
    }

    #[test]
    fn le_home_de_root_ne_remplace_pas_celui_de_l_utilisateur() {
        let lookup = |uid: libc::uid_t| -> Option<std::path::PathBuf> {
            match uid {
                0 => Some("/root".into()),
                1000 => Some("/home/alice".into()),
                _ => None,
            }
        };
        assert_eq!(home_from_uid(0, Some(1000), Some("/root".into()), &lookup), std::path::PathBuf::from("/home/alice"));
        // Même avec HOME=/root, un processus qui n'est pas root relit le home de son propre compte.
        assert_eq!(home_from_uid(1000, None, Some("/root".into()), &lookup), std::path::PathBuf::from("/home/alice"));
        assert!(passwd_home(unsafe { libc::geteuid() }).is_some());
    }

    #[test]
    fn xdg_user_dir_recoit_le_home_de_l_utilisateur() {
        use std::os::unix::fs::PermissionsExt;

        let dir = std::env::temp_dir().join(format!("kybernow-journal-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let home = dir.join("home");
        std::fs::create_dir_all(&home).unwrap();
        let tool = dir.join("xdg-user-dir");
        std::fs::write(&tool, "#!/bin/sh\nprintf '%s' \"$XDG_CONFIG_HOME\" > \"$HOME/xdg-config-home\"\nprintf '%s\\n' \"$HOME/Downloads\"\n").unwrap();
        let mut permissions = std::fs::metadata(&tool).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&tool, permissions).unwrap();

        let downloads = downloads_dir_from(tool.to_str().unwrap(), &home, Some("/root".into()));
        assert_eq!(downloads, home.join("Downloads"));
        assert_eq!(std::fs::read_to_string(home.join("xdg-config-home")).unwrap(), home.join(".config").display().to_string());
        // Sans l'outil, le repli reste dans le home choisi, pas dans celui de root.
        assert_eq!(downloads_dir_from(dir.join("absent").to_str().unwrap(), &home, Some("/root".into())), home.join("Downloads"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sans_messagerie_le_fichier_reste_pour_le_bouton() {
        let dir = std::env::temp_dir().join(format!("kybernow-journal-mail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mail = dir.join("mail");
        script(&mail, "#!/bin/sh\nexit 0\n");
        assert_eq!(by_email_with_tool("contenu du journal", "0.13.5", mail.to_str().unwrap()), JournalDone::Email);

        let done = by_email_with_tool("contenu du journal", "0.13.5", dir.join("absent").to_str().unwrap());
        let path = match done {
            JournalDone::Download(path) => path,
            other => panic!("résultat inattendu : {other:?}"),
        };
        assert!(path.ends_with(FILE_NAME));
        assert_eq!(std::fs::read_to_string(path).unwrap(), "contenu du journal");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(std::env::temp_dir().join(format!("kybernow-journal-{}", std::process::id())));
    }

    #[test]
    fn le_bouton_enregistre_le_fichier_choisi_ou_dans_telechargements() {
        let dir = std::env::temp_dir().join(format!("kybernow-journal-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("source.txt");
        std::fs::write(&source, "contenu du journal").unwrap();
        let missing = dir.join("absent");
        let proposed = dir.join("home/Downloads").join(FILE_NAME);

        assert_eq!(
            save_download_to(&source, &proposed, missing.to_str().unwrap(), missing.to_str().unwrap()),
            JournalDone::Saved(proposed.display().to_string())
        );
        assert_eq!(std::fs::read_to_string(&proposed).unwrap(), "contenu du journal");

        let chosen = dir.join("choisi.txt");
        let zenity = dir.join("zenity");
        script(&zenity, &format!("#!/bin/sh\nprintf '%s\\n' \"{}\"\n", chosen.display()));
        assert_eq!(
            save_download_to(&source, &proposed, zenity.to_str().unwrap(), missing.to_str().unwrap()),
            JournalDone::Saved(chosen.display().to_string())
        );
        assert_eq!(std::fs::read_to_string(&chosen).unwrap(), "contenu du journal");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
