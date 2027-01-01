//! « Envoyer le journal » (docs/link-ui.md, « Réglages de l'app › À propos ») : les étapes à l'écran et leurs textes.
//! Au bureau, le journal part dans un e-mail ; sans app d'e-mail, le panneau propose « Télécharger le journal » ; sur le Steam Deck en mode
//! Jeu, au salon et sur KyberNow Link OS, il passe par un QR code : chiffré sur l'appareil, déposé sur le relais
//! (docs/relais.md, « Dépôt d'un journal »), ouvert par le téléphone. Sans SDL ni cœur : l'envoi au bureau et son
//! enregistrement sont ici ; le pilote (`device::journal`) prépare le contenu, chiffre et dépose le QR code.

use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::i18n::tr;

/// Le nom du fichier, partout.
pub const FILE_NAME: &str = "kybernow-journal.txt";

/// Où en est l'envoi du journal (QR code, ou e-mail/téléchargement au bureau).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JournalStep {
    /// « Préparation du journal… »
    Preparing,
    /// Au bureau, sans app d'e-mail : le fichier temporaire (`path`) est prêt à télécharger.
    Download { path: String },
    /// Au bureau : la fenêtre d'enregistrement est ouverte, ou la copie se fait. Aucun bouton : Échap ferme le panneau,
    /// et un avis dit alors où le fichier est enregistré.
    Saving { path: String },
    /// Au bureau : le fichier est enregistré, son chemin reste affiché jusqu'à « Terminé ».
    Saved { path: String },
    /// Au bureau : l'enregistrement a échoué (`reason`, en clair) ; le fichier temporaire (`path`) est toujours là.
    SaveFailed { path: String, reason: String },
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
            JournalStep::Download { .. } => tr("Aucune app d'e-mail n'a été trouvée. Vous pouvez télécharger le journal sur cet appareil.", "No e-mail app was found. You can download the log to this device."),
            JournalStep::Saving { .. } => tr("Enregistrement du journal…", "Saving the log…"),
            JournalStep::Saved { .. } => saved(),
            JournalStep::SaveFailed { .. } => save_failed(),
            JournalStep::Uploading => tr("Envoi du journal…", "Uploading the log…"),
            JournalStep::Qr { .. } => tr("Scannez ce QR code avec votre téléphone, puis enregistrez ou partagez le journal.", "Scan this QR code with your phone, then save or share the log."),
            JournalStep::Opened => tr("Journal ouvert sur le téléphone.", "Log opened on the phone."),
            JournalStep::Expired => tr("Ce QR code a expiré.", "This QR code has expired."),
            JournalStep::RelayDown => tr("Le relais ne répond pas : vérifiez la connexion à Internet, puis réessayez.", "The relay isn't answering: check the internet connection, then try again."),
            JournalStep::OldRelay => tr("Ce relais ne prend pas encore les journaux : il doit être mis à jour.", "This relay doesn't take logs yet: it needs updating."),
            JournalStep::TooMany => tr("Trop d'envois : réessayez dans une heure.", "Too many uploads: try again in an hour."),
        }
    }

    /// Le bouton de l'étape : « Télécharger le journal » au bureau sans app d'e-mail, « Nouveau QR code » une fois
    /// expiré, « Réessayer » si le relais ne répond pas ou si l'enregistrement échoue, sinon « Terminé » (qui retire un
    /// dépôt pas encore ouvert).
    pub fn button(&self) -> &'static str {
        match self {
            JournalStep::Download { .. } => tr("Télécharger le journal", "Download the log"),
            JournalStep::Expired => tr("Nouveau QR code", "New QR code"),
            JournalStep::RelayDown | JournalStep::SaveFailed { .. } => tr("Réessayer", "Try again"),
            _ => done(),
        }
    }

    /// Le fichier temporaire à enregistrer : le bouton principal l'enregistre, « Terminé », à côté, y renonce.
    pub fn downloadable(&self) -> Option<&str> {
        match self {
            JournalStep::Download { path } | JournalStep::SaveFailed { path, .. } => Some(path),
            _ => None,
        }
    }

    /// Le fichier temporaire de l'étape, à effacer si l'app se ferme là.
    pub fn temporary(&self) -> Option<&str> {
        match self {
            JournalStep::Saving { path } => Some(path),
            _ => self.downloadable(),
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
    /// Pas d'app d'e-mail : le fichier temporaire est prêt, à cet endroit.
    Download(String),
    /// Enregistré à cet endroit ; le fichier temporaire est effacé.
    Saved(String),
    /// La fenêtre d'enregistrement est annulée : rien n'est enregistré, le fichier temporaire (`path`) reste.
    Cancelled { path: String },
    /// L'enregistrement a échoué : la raison ; le fichier temporaire (`path`) reste.
    SaveFailed { path: String, reason: String },
    /// Le journal n'a pas pu être préparé : la raison.
    Failed(String),
}

impl JournalDone {
    /// L'avis bref, quand le panneau n'est pas là pour le dire : la préparation a échoué, ou l'enregistrement a fini
    /// après la fermeture du panneau. Une annulation ne dit rien.
    pub fn notice(&self) -> Option<String> {
        match self {
            JournalDone::Email | JournalDone::Download(_) | JournalDone::Cancelled { .. } => None,
            JournalDone::Saved(path) => Some(format!("{} {path}", saved())),
            JournalDone::SaveFailed { reason, .. } => Some(format!("{} {reason}", save_failed())),
            JournalDone::Failed(reason) => Some(format!("{} {reason}", tr("Le journal n'a pas pu être préparé :", "The log couldn't be prepared:"))),
        }
    }

    /// Le fichier temporaire dont plus rien ne se sert si le panneau est fermé.
    pub fn leftover(&self) -> Option<&str> {
        match self {
            JournalDone::Download(path) | JournalDone::Cancelled { path } | JournalDone::SaveFailed { path, .. } => Some(path),
            _ => None,
        }
    }
}

fn saved() -> &'static str {
    tr("Journal enregistré :", "Log saved:")
}

fn save_failed() -> &'static str {
    tr("Le journal n'a pas pu être enregistré :", "The log couldn't be saved:")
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

/// Le début du nom des dossiers temporaires du journal.
const TEMPORARY: &str = "kybernow-journal-";

/// Un fichier joint à un e-mail est gardé un jour : l'app d'e-mail peut ne le lire qu'à l'envoi.
const KEEP: Duration = Duration::from_secs(24 * 3600);

/// Au bureau : la fenêtre d'un e-mail, le journal joint ; sans app d'e-mail, le fichier reste pour « Télécharger le
/// journal ».
pub fn by_email(text: &str, version: &str) -> JournalDone {
    purge();
    by_email_with(text, version, "xdg-email", &std::env::temp_dir())
}

fn by_email_with(text: &str, version: &str, tool: &str, temp: &Path) -> JournalDone {
    let path = match write_temporary(temp, text) {
        Ok(p) => p,
        Err(e) => {
            log::warn!("journal : fichier temporaire impossible dans {} ({e})", temp.display());
            return JournalDone::Failed(reason(&e));
        }
    };
    let mailed = Command::new(tool).arg("--subject").arg(subject(version)).arg("--attach").arg(&path).status().is_ok_and(|s| s.success());
    if mailed {
        log::info!("journal : fenêtre d'e-mail ouverte");
        return JournalDone::Email;
    }
    log::info!("journal : pas d'app d'e-mail, téléchargement proposé");
    JournalDone::Download(path.display().to_string())
}

/// Le journal dans un dossier au nom tiré au sort, que seul ce compte ouvre (0700, le fichier 0600) : un nom prévisible
/// dans `/tmp` laisserait un autre compte y poser le sien d'avance.
fn write_temporary(temp: &Path, text: &str) -> io::Result<PathBuf> {
    let mut seed = [0_u8; 16];
    getrandom::getrandom(&mut seed).map_err(|e| io::Error::other(e.to_string()))?;
    let name: String = seed.iter().map(|b| format!("{b:02x}")).collect();
    let dir = temp.join(format!("{TEMPORARY}{name}"));
    // `create` refuse un dossier ou un lien déjà là.
    std::fs::DirBuilder::new().mode(0o700).create(&dir)?;
    let path = dir.join(FILE_NAME);
    let written = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path).and_then(|mut f| f.write_all(text.as_bytes()));
    if let Err(e) = written {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(e);
    }
    Ok(path)
}

/// Efface le fichier temporaire (`path`) et son dossier : enregistré, ou panneau fermé.
pub fn discard(path: &str) {
    if let Some(dir) = Path::new(path).parent() {
        remove_temporary(dir, &std::env::temp_dir());
    }
}

/// N'efface qu'un dossier du journal, posé dans `temp` par ce compte (jamais au travers d'un lien).
fn remove_temporary(dir: &Path, temp: &Path) {
    let named = dir.file_name().is_some_and(|n| n.to_string_lossy().starts_with(TEMPORARY));
    let ours = std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir() && m.uid() == unsafe { libc::geteuid() });
    if named
        && ours
        && dir.parent() == Some(temp)
        && let Err(e) = std::fs::remove_dir_all(dir)
    {
        log::warn!("journal : {} pas effacé ({e})", dir.display());
    }
}

/// Efface les fichiers temporaires de plus d'un jour (joints à un e-mail, ou laissés par une fin inattendue) : au
/// lancement de l'app et à chaque envoi.
pub fn purge() {
    purge_in(&std::env::temp_dir(), SystemTime::now());
}

fn purge_in(temp: &Path, now: SystemTime) {
    for entry in std::fs::read_dir(temp).into_iter().flatten().flatten() {
        let old = entry.metadata().and_then(|m| m.modified()).is_ok_and(|t| now.duration_since(t).is_ok_and(|age| age > KEEP));
        if old {
            remove_temporary(&entry.path(), temp);
        }
    }
}

/// Le dossier Téléchargements du compte qui lance l'app. En root, celui de root : rien ne s'écrit en root dans le
/// dossier d'un autre compte.
#[cfg_attr(not(feature = "device"), allow(dead_code))]
pub fn downloads_dir() -> Option<PathBuf> {
    let home = std::env::home_dir().filter(|h| h.is_absolute())?;
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|c| c.is_absolute());
    Some(downloads_in(&home, config))
}

/// Le dossier de `user-dirs.dirs` (traduit, ou choisi), sinon `~/Téléchargements` ou `~/Downloads`. Le fichier est lu
/// ici : `xdg-user-dir` l'exécute comme un script du shell, et répond le dossier personnel quand la ligne manque.
fn downloads_in(home: &Path, config: Option<PathBuf>) -> PathBuf {
    let file = config.unwrap_or_else(|| home.join(".config")).join("user-dirs.dirs");
    if let Some(d) = std::fs::read(file).ok().and_then(|b| user_dir(&b, home)) {
        return d;
    }
    [home.join("Téléchargements"), home.join("Downloads")].into_iter().find(|d| d.is_dir()).unwrap_or_else(|| home.join("Downloads"))
}

/// La ligne `XDG_DOWNLOAD_DIR="$HOME/…"` (ou `"/…"`) de `user-dirs.dirs` ; `None` si elle manque, n'a pas cette forme,
/// ou désigne le dossier personnel (la façon de désactiver un dossier).
fn user_dir(file: &[u8], home: &Path) -> Option<PathBuf> {
    let value = file.split(|b| *b == b'\n').rev().find_map(|l| l.trim_ascii().strip_prefix(b"XDG_DOWNLOAD_DIR=")?.strip_prefix(b"\"")?.strip_suffix(b"\""))?;
    let (base, rest) = match value.strip_prefix(b"$HOME") {
        Some(rest) if rest.is_empty() || rest.starts_with(b"/") => (home, rest),
        _ if value.starts_with(b"/") => (Path::new("/"), value),
        _ => return None,
    };
    // Les caractères échappés pour le shell (`\"`, `\$`, `\\`…).
    let mut path = Vec::with_capacity(rest.len());
    let mut bytes = rest.iter().copied().skip_while(|b| *b == b'/');
    while let Some(b) = bytes.next() {
        path.push(if b == b'\\' { bytes.next()? } else { b });
    }
    let dir = base.join(std::ffi::OsString::from_vec(path));
    (dir.components().ne(home.components())).then_some(dir)
}

/// « Télécharger le journal » : la fenêtre d'enregistrement du bureau (GNOME : zenity ; KDE : kdialog), sinon
/// Téléchargements. Le fichier temporaire est effacé une fois le journal enregistré.
pub fn save_download(path: &str) -> JournalDone {
    let Some(downloads) = downloads_dir() else {
        return JournalDone::SaveFailed { path: path.into(), reason: tr("le dossier personnel est introuvable", "the home folder can't be found").into() };
    };
    let stamp = kybernow_rules::format::Utc::from_unix(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)).stamp();
    let done = save_download_to(path, &downloads, &stamp, "zenity", "kdialog");
    if matches!(done, JournalDone::Saved(_)) {
        discard(path);
    }
    done
}

fn save_download_to(path: &str, downloads: &Path, stamp: &str, zenity: &str, kdialog: &str) -> JournalDone {
    let source = Path::new(path);
    let proposed = free_name(downloads, stamp);
    let mut filename = std::ffi::OsString::from("--filename=");
    filename.push(&proposed);
    let mut answer = save_dialog(Command::new(zenity).args(["--file-selection", "--save", "--confirm-overwrite"]).arg(filename));
    if answer == Dialog::Unavailable {
        answer = save_dialog(Command::new(kdialog).arg("--getsavefilename").arg(&proposed));
    }
    let saved = match answer {
        Dialog::Cancelled => return JournalDone::Cancelled { path: path.into() },
        // Un fichier déjà là : la fenêtre a demandé avant de le remplacer.
        Dialog::Chosen(p) => write_chosen(source, &p).map(|()| p),
        Dialog::Unavailable => write_free(source, downloads, stamp),
    };
    match saved {
        Ok(p) => {
            log::info!("journal : enregistré");
            JournalDone::Saved(shown(&p))
        }
        Err(e) => {
            log::warn!("journal : enregistrement impossible ({e})");
            JournalDone::SaveFailed { path: path.into(), reason: reason(&e) }
        }
    }
}

/// Le chemin à montrer. Dans le Flatpak, la fenêtre du portail rend `/run/user/<uid>/doc/<id>/<nom>`, qui ne dit rien à
/// personne : le nom seul (l'endroit vient d'être choisi).
fn shown(path: &Path) -> String {
    let parts: Vec<_> = path.iter().collect();
    let portal = parts.len() == 7 && path.starts_with("/run/user") && parts[4] == "doc";
    Path::new(if portal { parts[6] } else { path.as_os_str() }).display().to_string()
}

/// Les noms à essayer dans Téléchargements : le nom habituel, puis avec la date (UTC), puis un numéro.
fn names(stamp: &str) -> impl Iterator<Item = String> {
    let stem = FILE_NAME.trim_end_matches(".txt").to_string();
    let dated = format!("{stem}-{stamp}");
    [FILE_NAME.to_string(), format!("{dated}.txt")].into_iter().chain((2..100).map(move |n| format!("{dated}-{n}.txt")))
}

/// Le premier nom libre du dossier (un lien, même cassé, occupe le sien).
fn free_name(dir: &Path, stamp: &str) -> PathBuf {
    let free = names(stamp).map(|n| dir.join(n)).find(|p| std::fs::symlink_metadata(p).is_err());
    free.unwrap_or_else(|| dir.join(FILE_NAME))
}

/// Sans fenêtre d'enregistrement : dans Téléchargements (créé au besoin), sans jamais remplacer un fichier.
fn write_free(source: &Path, dir: &Path, stamp: &str) -> io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    for name in names(stamp) {
        let target = dir.join(name);
        match write_new(source, &target) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            r => return r.map(|()| target),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

/// À l'endroit choisi dans la fenêtre. Un fichier déjà là est remplacé d'un coup, une fois la copie entière : un disque
/// plein laisse l'ancien intact, et un lien est remplacé, jamais suivi.
fn write_chosen(source: &Path, target: &Path) -> io::Result<()> {
    match write_new(source, target) {
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
        r => return r,
    }
    let mut part = target.as_os_str().to_owned();
    part.push(format!(".{}.part", std::process::id()));
    let part = PathBuf::from(part);
    write_new(source, &part)?;
    std::fs::rename(&part, target).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })
}

/// Copie dans un fichier neuf (`O_EXCL` : ni remplacement, ni lien suivi) ; une copie coupée est effacée.
fn write_new(source: &Path, target: &Path) -> io::Result<()> {
    let mut from = File::open(source)?;
    let mut to = OpenOptions::new().write(true).create_new(true).open(target)?;
    io::copy(&mut from, &mut to).and_then(|_| to.sync_all()).inspect_err(|_| {
        let _ = std::fs::remove_file(target);
    })
}

/// La raison d'un échec, en clair.
fn reason(e: &io::Error) -> String {
    match e.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => tr("il n'y a plus de place sur le disque", "the disk is full").into(),
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => tr("ce dossier n'accepte pas l'écriture", "this folder can't be written to").into(),
        ErrorKind::NotFound | ErrorKind::NotADirectory => tr("ce dossier est introuvable", "this folder can't be found").into(),
        _ => match e.raw_os_error() {
            Some(code) => format!("{} {code}", tr("erreur du système", "system error")),
            None => tr("erreur du système", "system error").into(),
        },
    }
}

/// La réponse d'une fenêtre d'enregistrement.
#[derive(Debug, PartialEq, Eq)]
enum Dialog {
    Chosen(PathBuf),
    Cancelled,
    /// L'outil manque, ou n'a pas pu ouvrir sa fenêtre.
    Unavailable,
}

fn save_dialog(command: &mut Command) -> Dialog {
    match command.output() {
        Ok(out) => dialog_answer(out.status.code(), &out.stdout, &out.stderr),
        Err(_) => Dialog::Unavailable,
    }
}

/// zenity et kdialog : 0 et le chemin, 1 si la fenêtre est annulée. zenity sort aussi en 1 quand il n'atteint pas
/// l'écran (« cannot open display », « Failed to open display ») : ce n'est pas une annulation.
fn dialog_answer(code: Option<i32>, out: &[u8], err: &[u8]) -> Dialog {
    let path = PathBuf::from(std::ffi::OsString::from_vec(out.strip_suffix(b"\n").unwrap_or(out).to_vec()));
    let err = String::from_utf8_lossy(err).to_lowercase();
    match code {
        Some(0) if path.is_absolute() => Dialog::Chosen(path),
        Some(1) if !["open display", "ouvrir l'affichage", "ouvrir l’affichage"].iter().any(|t| err.contains(t)) => Dialog::Cancelled,
        _ => {
            log::info!("journal : fenêtre d'enregistrement indisponible (code {code:?})");
            Dialog::Unavailable
        }
    }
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

    /// Un dossier neuf pour un essai.
    fn sandbox(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kn-essai-journal-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const STAMP: &str = "20261228-143012";
    /// Un outil absent : pas d'app d'e-mail, pas de fenêtre d'enregistrement.
    const NONE: &str = "/nulle-part/outil";

    fn read(p: impl AsRef<Path>) -> String {
        std::fs::read_to_string(p).unwrap()
    }

    fn mode(p: &Path) -> u32 {
        std::fs::symlink_metadata(p).unwrap().mode() & 0o777
    }

    #[test]
    fn sans_app_d_e_mail_le_fichier_reste_pour_le_bouton() {
        let d = sandbox("mail");
        let mail = d.join("mail");
        script(&mail, "#!/bin/sh\nexit 0\n");
        assert_eq!(by_email_with("contenu", "0.13.5", mail.to_str().unwrap(), &d), JournalDone::Email);
        let JournalDone::Download(path) = by_email_with("contenu", "0.13.5", NONE, &d) else { panic!("téléchargement attendu") };
        assert!(path.ends_with(FILE_NAME));
        assert_eq!(read(path), "contenu");
        // Le dossier temporaire ne prend pas l'écriture : dit en clair.
        assert_eq!(by_email_with("contenu", "0.13.5", NONE, &d.join("absent")), JournalDone::Failed("ce dossier est introuvable".into()));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Le fichier temporaire : un nom tiré au sort, 0700 et 0600, effacé ; jamais au travers d'un lien.
    #[test]
    fn fichier_temporaire_prive_et_efface() {
        let d = sandbox("temporaire");
        let (a, b) = (write_temporary(&d, "a").unwrap(), write_temporary(&d, "b").unwrap());
        assert_ne!(a.parent(), b.parent());
        assert_eq!((mode(a.parent().unwrap()), mode(&a)), (0o700, 0o600));
        remove_temporary(a.parent().unwrap(), &d);
        assert!(!a.parent().unwrap().exists() && b.exists());
        // Un lien au nom d'un dossier du journal, et un dossier d'un autre nom : laissés.
        let kept = d.join("documents");
        std::fs::create_dir(&kept).unwrap();
        std::fs::write(kept.join("important.txt"), "important").unwrap();
        let link = d.join(format!("{TEMPORARY}lien"));
        std::os::unix::fs::symlink(&kept, &link).unwrap();
        remove_temporary(&link, &d);
        remove_temporary(&kept, &d);
        assert_eq!(read(kept.join("important.txt")), "important");
        // Un jour après : effacé.
        purge_in(&d, SystemTime::now());
        assert!(b.exists());
        purge_in(&d, SystemTime::now() + KEEP + Duration::from_secs(60));
        assert!(!b.exists() && kept.exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// `user-dirs.dirs` : lu, jamais exécuté.
    #[test]
    fn dossier_telechargements() {
        let d = sandbox("xdg");
        let home = d.join("home");
        let config = home.join(".config");
        std::fs::create_dir_all(&config).unwrap();
        // Sans fichier : Downloads, ou Téléchargements s'il existe.
        assert_eq!(downloads_in(&home, None), home.join("Downloads"));
        std::fs::create_dir(home.join("Téléchargements")).unwrap();
        assert_eq!(downloads_in(&home, None), home.join("Téléchargements"));
        let trace = d.join("execute");
        std::fs::write(config.join("user-dirs.dirs"), format!("# commentaire\ntouch '{}'\nXDG_DESKTOP_DIR=\"$HOME/Bureau\"\nXDG_DOWNLOAD_DIR=\"$HOME/Reçus\"\n", trace.display())).unwrap();
        assert_eq!(downloads_in(&home, None), home.join("Reçus"));
        assert!(!trace.exists());
        // Dans le Flatpak, XDG_CONFIG_HOME est celui de l'app, et le chemin est absolu.
        let app = d.join("config-app");
        std::fs::create_dir(&app).unwrap();
        std::fs::write(app.join("user-dirs.dirs"), "XDG_DOWNLOAD_DIR=\"/mnt/disque/Reçus\"\n").unwrap();
        assert_eq!(downloads_in(&home, Some(app)), PathBuf::from("/mnt/disque/Reçus"));

        let of = |s: &str| user_dir(s.as_bytes(), Path::new("/home/alice"));
        assert_eq!(of(r#"XDG_DOWNLOAD_DIR="$HOME/Mes \"reçus\" \$""#), Some(PathBuf::from("/home/alice/Mes \"reçus\" $")));
        for refused in ["", "XDG_DOWNLOAD_DIR=\"$HOME/\"", "XDG_DOWNLOAD_DIR=\"$HOME\"", "XDG_DOWNLOAD_DIR=\"reçus\"", "XDG_DOWNLOAD_DIR=\"$HOMER/x\"", "XDG_DOWNLOAD_DIR=$(id)", "#XDG_DOWNLOAD_DIR=\"/x\""] {
            assert_eq!(of(refused), None, "{refused}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Sans fenêtre d'enregistrement : Téléchargements, créé au besoin ; un ancien journal et un lien restent intacts.
    #[test]
    fn rien_n_est_remplace_dans_telechargements() {
        let d = sandbox("telechargements");
        let source = d.join("source.txt");
        std::fs::write(&source, "nouveau").unwrap();
        let source = source.to_str().unwrap();
        let downloads = d.join("home/Downloads");
        let save = || save_download_to(source, &downloads, STAMP, NONE, NONE);
        let saved = |n: &str| JournalDone::Saved(downloads.join(n).display().to_string());

        assert_eq!(save(), saved(FILE_NAME));
        std::fs::write(downloads.join(FILE_NAME), "ancien").unwrap();
        assert_eq!(save(), saved("kybernow-journal-20261228-143012.txt"));
        assert_eq!(read(downloads.join(FILE_NAME)), "ancien");

        // Un lien vers un autre fichier, et un lien cassé : ni suivis, ni remplacés.
        let victim = d.join("victime");
        std::fs::write(&victim, "secret").unwrap();
        for (name, to) in [(FILE_NAME, &victim), ("kybernow-journal-20261228-143012.txt", &d.join("absent"))] {
            std::fs::remove_file(downloads.join(name)).unwrap();
            std::os::unix::fs::symlink(to, downloads.join(name)).unwrap();
        }
        assert_eq!(save(), saved("kybernow-journal-20261228-143012-2.txt"));
        assert_eq!(read(&victim), "secret");
        assert!(!d.join("absent").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Le fichier choisi dans la fenêtre : remplacé d'un coup, sans suivre un lien.
    #[test]
    fn fichier_choisi_dans_la_fenetre() {
        let d = sandbox("choisi");
        let source = d.join("source.txt");
        std::fs::write(&source, "nouveau").unwrap();
        let victim = d.join("victime");
        std::fs::write(&victim, "secret").unwrap();
        let link = d.join("lien.txt");
        std::os::unix::fs::symlink(&victim, &link).unwrap();
        write_chosen(&source, &link).unwrap();
        assert_eq!((read(&link).as_str(), read(&victim).as_str()), ("nouveau", "secret"));
        // Le chemin du portail (Flatpak) : le nom seul.
        assert_eq!(shown(Path::new("/run/user/1000/doc/98c92680/kybernow-journal.txt")), FILE_NAME);
        assert_eq!(shown(Path::new("/home/alice/doc/kybernow-journal.txt")), "/home/alice/doc/kybernow-journal.txt");
        // La copie échoue (la source est un dossier) : l'ancien reste, rien ne traîne.
        let old = d.join("ancien.txt");
        std::fs::write(&old, "ancien").unwrap();
        let before = std::fs::read_dir(&d).unwrap().count();
        assert!(write_chosen(&d, &old).is_err() && write_new(&d, &d.join("neuf.txt")).is_err());
        assert_eq!((read(&old).as_str(), std::fs::read_dir(&d).unwrap().count()), ("ancien", before));

        let zenity = d.join("zenity");
        script(&zenity, &format!("#!/bin/sh\nprintf '%s\\n' '{}'\n", d.join("choisi.txt").display()));
        assert_eq!(save_download_to(source.to_str().unwrap(), &d, STAMP, zenity.to_str().unwrap(), NONE), JournalDone::Saved(d.join("choisi.txt").display().to_string()));
        assert_eq!(read(d.join("choisi.txt")), "nouveau");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Annuler ne dit rien ; une fenêtre qui ne s'ouvre pas n'est pas une annulation ; un échec est dit en clair.
    #[test]
    fn annulation_et_pannes() {
        assert_eq!(dialog_answer(Some(0), "/home/a/Mes reçus/j.txt\n".as_bytes(), b"Gtk-WARNING"), Dialog::Chosen("/home/a/Mes reçus/j.txt".into()));
        assert_eq!(dialog_answer(Some(1), b"", b"Gtk-WARNING"), Dialog::Cancelled);
        for (code, err) in [(Some(1), "Gtk-WARNING **: cannot open display: "), (Some(1), "Gtk-WARNING **: Failed to open display"), (Some(1), "Impossible d'ouvrir l'affichage"), (Some(255), ""), (Some(0), ""), (None, "")] {
            assert_eq!(dialog_answer(code, b"", err.as_bytes()), Dialog::Unavailable, "{code:?} {err}");
        }
        assert_eq!(JournalDone::Cancelled { path: String::new() }.notice(), None);

        crate::i18n::force_english(false);
        assert_eq!(reason(&ErrorKind::StorageFull.into()), "il n'y a plus de place sur le disque");
        assert_eq!(reason(&ErrorKind::PermissionDenied.into()), "ce dossier n'accepte pas l'écriture");
        assert_eq!(reason(&io::Error::from_raw_os_error(libc::EIO)), format!("erreur du système {}", libc::EIO));
        // Un fichier à la place du dossier : l'échec garde le fichier temporaire.
        let d = sandbox("panne");
        let source = d.join("source.txt");
        std::fs::write(&source, "journal").unwrap();
        let path = source.display().to_string();
        let done = save_download_to(&path, &source.join("Downloads"), STAMP, NONE, NONE);
        assert_eq!(done, JournalDone::SaveFailed { path, reason: "ce dossier est introuvable".into() });
        assert_eq!(done.notice().unwrap(), "Le journal n'a pas pu être enregistré : ce dossier est introuvable");
        assert_eq!(read(&source), "journal");
        let _ = std::fs::remove_dir_all(&d);
    }
}
