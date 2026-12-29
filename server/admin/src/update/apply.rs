//! Applicateur des mises à jour : `kyber-admin update apply <zip> --version X`
//! et `kyber-admin update rollback`.
//!
//! La console le lance elle-même, en SYSTEM, détaché, depuis une copie
//! d'elle-même (`<installation>\.staging\kyber-admin-maj.exe`) : il arrête la
//! console puis renomme son dossier, ce qu'il ne pourrait pas faire en
//! tournant depuis `admin\`.
//!
//! `apply` revérifie le manifeste signé et le paquet (rien ne vient de la
//! console qui l'a lancé), l'extrait dans `<installation>\.staging\<version>\`
//! (sous Program Files : lecture seule pour les utilisateurs), arrête l'icône,
//! le serveur puis la console, prépare chaque dossier (copie du dossier actuel,
//! réglages et certificat de Kyber compris, puis le paquet par-dessus), bascule
//! par renommage (`kyber` → `kyber.prev`, `.staging\<version>\kyber` →
//! `kyber`, de même pour `admin` et `tray`), remet
//! les droits des services, relance et contrôle la santé : la console doit
//! répondre sur son port en 150 s avec la nouvelle version. Sinon tout est remis
//! en place. Le résultat va dans `update\resultat.json` et le journal dans
//! `update\<version>\update.log`.
//!
//! `rollback` fait la même bascule en sens inverse (`kyber.prev` → `kyber`),
//! avec le même contrôle de santé.
//!
//! Les services, les processus et le contrôle de santé passent par le trait
//! [`System`] : la bascule se teste sur un faux dossier d'installation.

use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use super::manifest::{self, Channel, Manifest};
use super::windows_common::SWITCH_MARKER;
use super::{RESULT, package, valid_version};

/// Dossiers remplacés, dans l'ordre de la bascule ; le paquet doit les avoir tous.
pub const PARTS: [&str; 3] = ["kyber", "admin", "tray"];
/// Nom de la copie de la console qui applique la mise à jour (jamais arrêtée
/// avec les processus `kyber-admin.exe`).
#[cfg_attr(not(windows), allow(dead_code))]
pub const APPLICATOR: &str = "kyber-admin-maj.exe";
pub const STAGING: &str = ".staging";
/// Journaux de Kyber et ancienne sauvegarde, jamais recopiés dans la nouvelle version.
const KYBER_SKIP: [&str; 2] = ["log", "avant-maj"];
/// Secrets de Kyber : réglages (empreintes des mots de passe), certificat et clé.
const KYBER_SECRETS: [&str; 3] = ["kyber_config.toml", "kybertest_cert.pem", "kybertest_key.pem"];
/// Un ordinateur lent (ou une VM) met plus d'une minute à démarrer Admin : 78 s mesurées.
pub const HEALTH_TIMEOUT: Duration = Duration::from_secs(150);

#[derive(clap::Subcommand)]
pub enum Action {
    /// Installe un paquet téléchargé et vérifié par la console
    Apply {
        /// Paquet `kybernow-update.zip` (son manifeste signé est à côté)
        zip: PathBuf,
        /// Version attendue (X.Y.Z)
        #[arg(long)]
        version: String,
        /// Dossier d'installation (par défaut %ProgramFiles%\KyberNow)
        #[arg(long)]
        install_dir: Option<PathBuf>,
    },
    /// Remet la version précédente (dossiers `.prev`)
    Rollback {
        #[arg(long)]
        install_dir: Option<PathBuf>,
    },
    /// Station Linux : le service root des mises à jour, lancé par systemd
    /// pour une demande d'Admin sur son socket (`update::linux`)
    #[command(hide = true)]
    Serve,
}

/// Où est installé KyberNow.
#[derive(Clone, Debug)]
pub struct Layout {
    /// `C:\Program Files\KyberNow`
    pub install: PathBuf,
    /// `C:\ProgramData\KyberNow`
    pub data: PathBuf,
}

impl Layout {
    pub fn staging(&self) -> PathBuf {
        self.install.join(STAGING)
    }
    pub fn updates(&self) -> PathBuf {
        self.data.join("update")
    }
    fn part(&self, name: &str) -> PathBuf {
        self.install.join(name)
    }
    fn with_suffix(&self, name: &str, suffix: &str) -> PathBuf {
        self.install.join(format!("{name}.{suffix}"))
    }
    /// Version précédente gardée par la dernière mise à jour.
    pub fn has_previous(&self) -> bool {
        PARTS.iter().all(|p| self.with_suffix(p, "prev").is_dir())
    }
}

pub fn default_install_dir() -> PathBuf {
    std::env::var_os("ProgramFiles").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Program Files")).join("KyberNow")
}

/// Ce que la bascule demande au système : services, processus, droits, santé.
pub trait System {
    /// Arrête l'icône ; vrai si elle tournait.
    fn stop_tray(&mut self) -> bool;
    /// Arrête le serveur Kyber et ses processus.
    fn stop_server(&mut self) -> Result<()>;
    /// Arrête la console et ses agents (pas l'applicateur).
    fn stop_console(&mut self) -> Result<()>;
    /// Droits des services et règle de pare-feu.
    fn service_rights(&mut self, layout: &Layout) -> Result<()>;
    /// Démarre la console puis le serveur.
    fn start_services(&mut self) -> Result<()>;
    /// La console répond à `address` (hôte:port) avec `version`, et le serveur tourne.
    fn health(&mut self, address: &str, version: &str, timeout: Duration) -> Result<()>;
    /// « Applications installées » (`DisplayVersion`).
    fn register_version(&mut self, version: &str) -> Result<()>;
    /// Noms affichés de KyberNow Station, Admin et Link (0.4.0) sur une
    /// installation faite avant le renommage : noms des services, « Applications
    /// installées », raccourcis du menu Démarrer (comme l'installateur, voir
    /// `server/installer/src/install.rs`). Rien n'est bloquant : renvoie ce
    /// qui n'a pas pu être fait, pour le journal.
    fn rebrand(&mut self, layout: &Layout) -> Vec<String>;
    /// Version d'une console, lue sur l'exécutable (`--version`).
    fn exe_version(&mut self, exe: &Path) -> Result<String>;
    /// Met de côté ce qui, sous `kyber\`, reste chargé par d'autres processus
    /// (bibliothèques de la caméra) : renvoie chaque déplacement.
    fn set_aside(&mut self, _layout: &Layout) -> Vec<(PathBuf, PathBuf)> {
        Vec::new()
    }
    /// Remet ce que [`System::set_aside`] a déplacé (mise à jour annulée).
    fn put_back(&mut self, _moved: &[(PathBuf, PathBuf)]) {}
}

/// Journal de l'applicateur (`update\<version>\update.log`), recopié sur la sortie.
pub struct Journal {
    file: Option<fs::File>,
    pub path: PathBuf,
}

impl Journal {
    pub fn open(path: PathBuf) -> Self {
        let file = path.parent().and_then(|d| fs::create_dir_all(d).ok()).and_then(|_| fs::OpenOptions::new().create(true).append(true).open(&path).ok());
        Self { file, path }
    }

    pub fn line(&mut self, text: impl AsRef<str>) {
        let now = time::OffsetDateTime::now_utc();
        let line = format!("{:02}:{:02}:{:02} {}", now.hour(), now.minute(), now.second(), text.as_ref());
        println!("{line}");
        if let Some(f) = self.file.as_mut() {
            let _ = write!(f, "{line}\r\n");
        }
    }
}

/// Chemin relatif d'une entrée du paquet, refusé s'il pourrait sortir du
/// dossier d'extraction (`..`, chemin absolu, lecteur, flux NTFS `:`) ou ne
/// pas désigner un fichier ordinaire sous Windows (périphériques `CON`,
/// `NUL`…, nom finissant par un point ou une espace, caractères interdits).
pub fn safe_entry_path(name: &str) -> Result<PathBuf> {
    if name.is_empty() || name.chars().any(|c| c.is_control() || matches!(c, ':' | '<' | '>' | '"' | '|' | '?' | '*')) {
        bail!("chemin refusé dans le paquet : {name:?}");
    }
    if name.starts_with('/') || name.starts_with('\\') {
        bail!("chemin absolu refusé dans le paquet : {name:?}");
    }
    let mut out = PathBuf::new();
    for part in name.split(['/', '\\']) {
        match part {
            "" | "." => continue,
            ".." => bail!("chemin sortant refusé dans le paquet : {name:?}"),
            p if p.ends_with('.') || p.ends_with(' ') || reserved_name(p) => bail!("nom refusé sous Windows dans le paquet : {name:?}"),
            p => out.push(p),
        }
    }
    if out.components().any(|c| !matches!(c, Component::Normal(_))) || out.as_os_str().is_empty() {
        bail!("chemin refusé dans le paquet : {name:?}");
    }
    Ok(out)
}

/// `CON`, `PRN`, `AUX`, `NUL`, `COM1`…`COM9`, `LPT1`…`LPT9`, avec ou sans extension.
fn reserved_name(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit() && stem.as_bytes()[3] != b'0')
}

/// Extrait le paquet dans `dest` (créé, doit être vide). Refuse les liens,
/// les chemins sortants et les doublons. Renvoie le nombre de fichiers.
pub fn extract(zip: &Path, dest: &Path) -> Result<usize> {
    let file = fs::File::open(zip).with_context(|| format!("ouverture de {}", zip.display()))?;
    let mut archive = zip::ZipArchive::new(file).context("paquet illisible (zip)")?;
    fs::create_dir_all(dest)?;
    let mut files = 0;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).context("entrée du paquet illisible")?;
        let name = entry.name().context("nom d'entrée illisible")?.into_owned();
        let rel = safe_entry_path(&name)?;
        if entry.enclosed_name().is_none() {
            bail!("chemin refusé dans le paquet : {name:?}");
        }
        if entry.is_symlink() {
            bail!("lien refusé dans le paquet : {name:?}");
        }
        let out = dest.join(&rel);
        if entry.is_dir() {
            fs::create_dir_all(&out)?;
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut target = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&out)
            .with_context(|| format!("entrée en double ou impossible à créer : {name:?}"))?;
        std::io::copy(&mut entry, &mut target).with_context(|| format!("extraction de {name:?}"))?;
        // Pas forcé ici : les dossiers préparés le sont d'un coup avant la
        // bascule (`flush_or_sync`), le paquet extrait n'est que copié.
        files += 1;
    }
    Ok(files)
}

/// Copie `from` dans `to` (fusion, les fichiers existants sont remplacés),
/// sans suivre de lien ; `skip` : noms ignorés au premier niveau.
pub fn copy_tree(from: &Path, to: &Path, skip: &[&str]) -> Result<()> {
    fs::create_dir_all(to).with_context(|| format!("création de {}", to.display()))?;
    for entry in fs::read_dir(from).with_context(|| format!("lecture de {}", from.display()))? {
        let entry = entry?;
        let name = entry.file_name();
        if skip.iter().any(|s| name.eq_ignore_ascii_case(s)) {
            continue;
        }
        let kind = entry.file_type()?;
        let (src, dst) = (entry.path(), to.join(&name));
        if kind.is_symlink() {
            continue;
        } else if kind.is_dir() {
            copy_tree(&src, &dst, &[])?;
        } else {
            // Un fichier en lecture seule ne se remplace pas (Copy-Item -Force le faisait).
            if let Ok(meta) = fs::symlink_metadata(&dst)
                && meta.permissions().readonly()
            {
                let mut perms = meta.permissions();
                #[allow(clippy::permissions_set_readonly_false)]
                perms.set_readonly(false);
                let _ = fs::set_permissions(&dst, perms);
            }
            // Forcé sur le disque avant la bascule, d'un coup (`flush_or_sync`).
            fs::copy(&src, &dst).with_context(|| format!("copie de {}", src.display()))?;
        }
    }
    Ok(())
}

/// Renomme en réessayant : un antivirus ou l'Explorateur peut garder un
/// fichier ouvert quelques secondes.
fn rename_retry(from: &Path, to: &Path) -> Result<()> {
    let mut tries = 0;
    loop {
        match crate::durable::rename(from, to) {
            Ok(()) => return Ok(()),
            // Rien à cet endroit : attendre n'y changerait rien.
            Err(e) if tries >= 9 || e.kind() == std::io::ErrorKind::NotFound => {
                return Err(e).with_context(|| format!("renommage de {} en {} impossible", from.display(), to.display()));
            }
            Err(_) => {
                tries += 1;
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    }
}

fn remove_dir(path: &Path) -> Result<()> {
    match fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e).with_context(|| format!("suppression de {}", path.display())),
    }
}

/// Adresse où joindre la console depuis l'ordinateur : `listen` de
/// kyber-admin.toml (toutes les adresses → 127.0.0.1 ou [::1], une adresse
/// précise → elle-même), sinon le `console_port` de kybernow.json, sinon 9443.
pub fn console_address(layout: &Layout) -> String {
    let from_settings = crate::settings::Settings::load(&layout.data).ok().and_then(|s| s.listen).and_then(|l| address_from_listen(&l));
    let from_record = || {
        let v: Value = serde_json::from_slice(&fs::read(layout.install.join("kybernow.json")).ok()?).ok()?;
        v["console_port"].as_u64().and_then(|p| u16::try_from(p).ok()).map(|p| format!("127.0.0.1:{p}"))
    };
    from_settings.or_else(from_record).unwrap_or_else(|| "127.0.0.1:9443".into())
}

/// Adresse locale pour joindre la console qui écoute sur `listen`.
pub fn address_from_listen(listen: &str) -> Option<String> {
    let (host, port) = listen.rsplit_once(':')?;
    let port: u16 = port.parse().ok()?;
    let host = match host {
        "" | "0.0.0.0" => "127.0.0.1",
        "[::]" => "[::1]",
        h => h,
    };
    Some(format!("{host}:{port}"))
}

/// Le contrôle de santé de toutes les Stations : Admin répond-il à
/// `address`, dans la version attendue, et `also` (Windows : le service Kyber
/// tourne) est-il vrai, avant `timeout` ? Certificat d'Admin auto-signé : seule
/// la version compte ici. Une console d'avant la 0.2.6 (retour arrière sous
/// Windows) ne donne pas sa version : sa réponse suffit.
pub fn admin_answers(address: &str, version: &str, timeout: Duration, also: &dyn Fn() -> Result<(), String>) -> Result<()> {
    use std::time::Instant;
    let deadline = Instant::now() + timeout;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(3)))
        .tls_config(ureq::tls::TlsConfig::builder().disable_verification(true).build())
        .http_status_as_error(false)
        // Jamais par un proxy (HTTPS_PROXY du système) : c'est l'ordinateur lui-même.
        .proxy(None)
        .build()
        .into();
    let url = format!("https://{address}/api/session");
    let mut last = String::from("aucune réponse");
    while Instant::now() < deadline {
        match agent.get(&url).call() {
            Ok(mut resp) => {
                let body: Value = resp.body_mut().read_to_vec().ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
                match body["version"].as_str() {
                    Some(v) if v == version => match also() {
                        Ok(()) => return Ok(()),
                        Err(why) => last = why,
                    },
                    Some(v) => last = format!("Admin répond en version {v} au lieu de {version}"),
                    None if resp.status().is_success() => match also() {
                        Ok(()) => return Ok(()),
                        Err(why) => last = why,
                    },
                    None => last = format!("réponse inattendue d'Admin ({})", resp.status()),
                }
            }
            Err(e) => last = format!("Admin ne répond pas ({e})"),
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    bail!("KyberNow Admin ne répond pas en version {version} au bout de {} s ({last}, {address})", timeout.as_secs())
}

/// Version dans `kybernow.json` (écrite d'un bloc : fichier temporaire puis renommage).
fn record_version(layout: &Layout, version: &str) -> Result<()> {
    let path = layout.install.join("kybernow.json");
    let Ok(bytes) = fs::read(&path) else { return Ok(()) };
    let mut record: Value = serde_json::from_slice(&bytes).context("kybernow.json illisible")?;
    record["version"] = json!(version);
    crate::durable::write(&path, serde_json::to_vec_pretty(&record)?)?;
    Ok(())
}

fn write_result(layout: &Layout, value: Value) {
    let dir = layout.updates();
    let _ = fs::create_dir_all(&dir);
    let _ = crate::durable::write(&dir.join(RESULT), serde_json::to_vec_pretty(&value).unwrap_or_default());
}

/// Demande à la console qui démarre de relancer l'icône dans la session de l'utilisateur.
fn request_tray_relaunch(layout: &Layout) {
    let _ = fs::create_dir_all(layout.updates());
    let _ = crate::durable::write(&layout.updates().join("relaunch-tray"), b"");
}

/// Paquets téléchargés : les deux versions les plus récentes restent.
fn prune_updates(layout: &Layout, keep: &str) {
    let Ok(entries) = fs::read_dir(layout.updates()) else { return };
    let mut versions: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| valid_version(n))
        .collect();
    versions.sort_by(|a, b| {
        if super::newer(a, b) {
            std::cmp::Ordering::Less
        } else if super::newer(b, a) {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    });
    for old in versions.iter().skip(2).filter(|v| v.as_str() != keep) {
        let _ = fs::remove_dir_all(layout.updates().join(old));
    }
}

/// Marqueur de bascule (`update\bascule.json`) : écrit, forcé sur le disque,
/// avant le premier renommage, et effacé quand tous les dossiers sont en
/// place (avant de relancer les services). Une coupure de courant ou un gel
/// entre les deux laisse des dossiers à moitié basculés : au démarrage, Admin
/// (ou l'installateur) le trouve et finit le travail ([`recover`]).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Marker {
    /// Version que la bascule met en place.
    pub version: String,
    /// Où partent les dossiers remplacés : `prev` (mise à jour), `bad` (retour arrière).
    pub old_suffix: String,
    /// Chaque dossier et son remplaçant, dans l'ordre de la bascule.
    pub parts: Vec<(String, PathBuf)>,
}

pub fn marker_path(layout: &Layout) -> PathBuf {
    layout.updates().join(SWITCH_MARKER)
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn read_marker(layout: &Layout) -> Option<Marker> {
    serde_json::from_slice(&fs::read(marker_path(layout)).ok()?).ok()
}

fn write_marker(layout: &Layout, version: &str, old_suffix: &str, parts: Vec<(String, PathBuf)>) -> Result<()> {
    let marker = Marker { version: version.into(), old_suffix: old_suffix.into(), parts };
    fs::create_dir_all(layout.updates())?;
    crate::durable::write(&marker_path(layout), serde_json::to_vec_pretty(&marker)?).context("écriture du marqueur de bascule")
}

fn clear_marker(layout: &Layout) {
    let _ = fs::remove_file(marker_path(layout));
    crate::durable::sync_dir(&layout.updates());
}

/// Où en est un dossier d'une bascule interrompue.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, PartialEq)]
enum PartState {
    /// Le dossier et son remplaçant sont là : rien n'a bougé.
    Untouched,
    /// Le dossier est parti (en `.prev` ou `.bad`), son remplaçant pas encore arrivé.
    Halfway,
    /// Le remplaçant a pris sa place.
    Switched,
    /// Ni l'un ni l'autre.
    Lost,
}

#[cfg_attr(not(windows), allow(dead_code))]
fn part_state(current: &Path, incoming: &Path) -> PartState {
    match (current.is_dir(), incoming.is_dir()) {
        (true, true) => PartState::Untouched,
        (false, true) => PartState::Halfway,
        (true, false) => PartState::Switched,
        (false, false) => PartState::Lost,
    }
}

/// Ce que [`recover`] a fait.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug)]
pub struct Recovered {
    /// Version que visait la bascule interrompue.
    pub version: String,
    /// Vrai si la bascule a été terminée (la console qui tourne est la nouvelle),
    /// faux si les dossiers ont été remis comme avant.
    pub forward: bool,
    /// Dossiers qui n'ont pas pu être remis.
    pub failed: Vec<String>,
}

/// Bascule interrompue (marqueur présent) : la finit dans le sens de la
/// console qui tourne, seule à ne pas pouvoir être renommée. Si elle est
/// dans la version visée, les dossiers restants prennent leur remplaçant ;
/// sinon, chaque dossier déjà basculé revient. Le résultat est écrit pour la
/// page des mises à jour, le journal dans `update\<version>\update.log`.
/// Les services doivent être arrêtés (sauf la console). `None` sans marqueur.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn recover(layout: &Layout, running: &str) -> Option<Recovered> {
    let marker = read_marker(layout)?;
    let forward = marker.version == running;
    let dir = if valid_version(&marker.version) { marker.version.as_str() } else { "invalide" };
    let mut log = Journal::open(layout.updates().join(dir).join("update.log"));
    log.line(format!(
        "==> Bascule vers {} interrompue (coupure ou arrêt de l'ordinateur) : {}",
        marker.version,
        if forward { "terminée au démarrage" } else { "dossiers remis comme avant" }
    ));
    let mut failed = Vec::new();
    for (part, incoming) in &marker.parts {
        let current = layout.part(part);
        let old = layout.with_suffix(part, &marker.old_suffix);
        let state = part_state(&current, incoming);
        let step = (|| -> Result<&'static str> {
            Ok(match (forward, &state) {
                (true, PartState::Untouched) => {
                    remove_dir(&old)?;
                    rename_retry(&current, &old)?;
                    rename_retry(incoming, &current)?;
                    "remplacé"
                }
                (true, PartState::Halfway) => {
                    rename_retry(incoming, &current)?;
                    "remplacé"
                }
                (false, PartState::Switched) => {
                    rename_retry(&current, incoming)?;
                    rename_retry(&old, &current)?;
                    "remis"
                }
                (false, PartState::Halfway) | (_, PartState::Lost) if old.is_dir() => {
                    rename_retry(&old, &current)?;
                    "remis"
                }
                (_, PartState::Lost) | (false, PartState::Halfway) => bail!("ni {} ni son remplaçant ne sont là", current.display()),
                _ => "déjà en place",
            })
        })();
        match step {
            Ok(what) => log.line(format!("    {part} {what}")),
            Err(e) => {
                log.line(format!("    {part} NON remis : {e:#}"));
                failed.push(part.clone());
            }
        }
        if part == "kyber" {
            // Journaux de Kyber : toujours dans le dossier en place.
            let other = if current.join("log").is_dir() { None } else if old.join("log").is_dir() { Some(old.clone()) } else { Some(incoming.clone()) };
            if let Some(other) = other {
                move_kyber_log(&other, &current);
            }
        }
    }
    flush(layout, &mut log);
    if failed.is_empty() {
        clear_marker(layout);
    }
    let message = format!(
        "mise à jour vers {} interrompue pendant la bascule des dossiers (coupure ou arrêt de l'ordinateur) : {}",
        marker.version,
        if forward { "terminée au démarrage suivant" } else { "version précédente remise au démarrage suivant" }
    );
    let result = if forward && failed.is_empty() {
        json!({ "version": marker.version, "ok": true, "recovered": true, "message": message, "log": log.path })
    } else {
        json!({ "version": marker.version, "ok": false, "rolled_back": !forward && failed.is_empty(), "undo_failed": !failed.is_empty(), "message": message, "log": log.path })
    };
    write_result(layout, result);
    Some(Recovered { version: marker.version, forward, failed })
}

/// Un dossier basculé : `part` a pris la place de l'ancien, venu de `incoming`.
struct Swap {
    part: &'static str,
    /// D'où vient le nouveau dossier (`.staging\<version>\kyber`, ou `kyber.prev`).
    incoming: PathBuf,
    /// Où est parti l'ancien (`kyber.prev`, ou `kyber.bad`), s'il existait.
    old: Option<PathBuf>,
}

/// Plan d'une bascule : chaque dossier et son remplaçant.
type Plan = Vec<(&'static str, PathBuf)>;

/// Bascule : chaque dossier actuel part dans `old_suffix`, son remplaçant prend sa place.
fn switch(layout: &Layout, plan: &Plan, old_suffix: &str, swaps: &mut Vec<Swap>, log: &mut Journal) -> Result<()> {
    for (part, incoming) in plan {
        let current = layout.part(part);
        let old = layout.with_suffix(part, old_suffix);
        let had = current.exists();
        if had {
            remove_dir(&old)?;
            rename_retry(&current, &old)?;
        }
        swaps.push(Swap { part, incoming: incoming.clone(), old: had.then_some(old) });
        rename_retry(incoming, &current)?;
        log.line(format!("    {part} remplacé"));
    }
    Ok(())
}

/// Comment finit un retour arrière.
enum Undone {
    /// Tous les dossiers sont ceux d'avant.
    Back,
    /// Un dossier résistait : tous sont restés ceux de la nouvelle version.
    Kept(anyhow::Error),
    /// Ni l'un ni l'autre : dossiers à vérifier.
    Mixed(anyhow::Error),
}

/// Remet chaque dossier où il était avant la bascule (dans l'ordre inverse).
/// Tous ou aucun : si l'un résiste, ceux déjà remis repartent, pour qu'Admin,
/// Kyber et l'icône ne finissent jamais dans deux versions.
fn undo(layout: &Layout, swaps: &mut Vec<Swap>, log: &mut Journal) -> Undone {
    let mut back = Vec::new();
    while let Some(s) = swaps.pop() {
        let current = layout.part(s.part);
        if let (true, Some(old)) = (s.part == "kyber", &s.old) {
            move_kyber_log(&current, old);
        }
        let step = (|| -> Result<()> {
            if current.exists() {
                remove_dir(&s.incoming)?;
                rename_retry(&current, &s.incoming)?;
            }
            if let Some(old) = &s.old {
                rename_retry(old, &current)?;
            }
            Ok(())
        })();
        match step {
            Ok(()) => {
                log.line(format!("    {} remis", s.part));
                back.push(s);
            }
            Err(e) => {
                log.line(format!("    {} NON remis : {e:#}", s.part));
                back.push(s);
                return match redo(layout, back, log) {
                    Ok(()) => Undone::Kept(e),
                    Err(r) => Undone::Mixed(r),
                };
            }
        }
    }
    Undone::Back
}

/// Remet en place les dossiers de la nouvelle version après un retour arrière
/// arrêté en route. Le dernier de la liste est celui qui a résisté.
fn redo(layout: &Layout, back: Vec<Swap>, log: &mut Journal) -> Result<()> {
    let mut failed = Vec::new();
    for s in back.into_iter().rev() {
        let current = layout.part(s.part);
        let step = (|| -> Result<()> {
            if !s.incoming.exists() {
                // Jamais parti : c'est encore le nouveau.
                return Ok(());
            }
            if let (true, Some(old)) = (current.exists(), &s.old) {
                if s.part == "kyber" {
                    move_kyber_log(&current, &s.incoming);
                }
                rename_retry(&current, old)?;
            }
            rename_retry(&s.incoming, &current)?;
            if let (true, Some(old)) = (s.part == "kyber", &s.old) {
                move_kyber_log(old, &current);
            }
            Ok(())
        })();
        match step {
            Ok(()) => log.line(format!("    {} : nouvelle version gardée", s.part)),
            Err(e) => {
                log.line(format!("    {} : ni remis, ni gardé : {e:#}", s.part));
                failed.push(s.part);
            }
        }
    }
    if failed.is_empty() { Ok(()) } else { bail!("dossiers non remis : {}", failed.join(", ")) }
}

/// Journaux de Kyber : déplacés de l'ancien dossier vers le nouveau, jamais copiés.
fn move_kyber_log(from: &Path, to: &Path) {
    let (src, dst) = (from.join("log"), to.join("log"));
    if src.is_dir() && !dst.exists() {
        let _ = fs::rename(&src, &dst);
    }
}

/// Réglages, certificat et clé de Kyber du dossier `kyber` actuel,
/// sauvegardés dans `<données>\backups` (s'ils sont lisibles).
fn backup_kyber(layout: &Layout, reason: &str, log: &mut Journal) {
    let config = crate::kyber_config::KyberConfig::new(layout.part("kyber").join("kyber_config.toml"), layout.data.join("backups"));
    for line in crate::kyber_repair::backup(&crate::kyber_repair::KyberFiles::of(&config), &layout.data.join("backups"), reason) {
        log.line(format!("    {line}"));
    }
}

/// Force sur le disque tout ce qui attend sur le volume de l'installation
/// (copies et renommages), pour qu'un gel du PC juste après ne laisse pas de
/// fichiers remplis de zéros ; à défaut, chaque fichier l'a déjà été.
fn flush(layout: &Layout, log: &mut Journal) {
    if let Err(e) = crate::durable::flush_volume(&layout.install) {
        log.line(format!("    volume pas forcé sur le disque ({e}) : chaque fichier l'a été"));
    }
}

/// Force sur le disque les dossiers préparés : tout le volume d'un coup ;
/// si Windows le refuse, chaque fichier (un gel juste après la bascule ne
/// doit pas laisser de fichiers remplis de zéros, comme le 03/11).
fn flush_or_sync(layout: &Layout, dirs: &[PathBuf], log: &mut Journal) -> Result<()> {
    match crate::durable::flush_volume(&layout.install) {
        Ok(()) if cfg!(windows) => Ok(()),
        result => {
            if let Err(e) = result {
                log.line(format!("    volume pas forcé sur le disque ({e}) : fichier par fichier"));
            }
            dirs.iter().try_for_each(|d| sync_tree(d))
        }
    }
}

fn sync_tree(dir: &Path) -> Result<()> {
    for entry in fs::read_dir(dir).with_context(|| format!("lecture de {}", dir.display()))? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            sync_tree(&entry.path())?;
        } else if kind.is_file() {
            crate::durable::sync_file(&entry.path()).with_context(|| format!("écriture de {}", entry.path().display()))?;
        }
    }
    Ok(())
}

/// Ce qu'on vérifie avant de toucher à quoi que ce soit.
pub struct Checks<'a> {
    /// Clé publique de publication (format minisign).
    pub public_key: &'a str,
    pub channel: Channel,
    /// Version installée (celle de cet exécutable).
    pub installed: &'a str,
}

/// Revérifie le manifeste signé (à côté du paquet, dans `update\<version>\`) et le paquet.
pub fn verify_package(layout: &Layout, zip: &Path, version: &str, checks: &Checks) -> Result<Manifest> {
    if !valid_version(version) {
        bail!("numéro de version inattendu : {version}");
    }
    let dir = layout.updates().join(version);
    let json = fs::read(dir.join(manifest::MANIFEST)).with_context(|| format!("manifeste absent de {}", dir.display()))?;
    let signature = fs::read_to_string(dir.join(manifest::SIGNATURE)).context("signature du manifeste absente")?;
    if !super::newer(version, checks.installed) {
        bail!("la version {version} n'est pas plus récente que celle installée ({}) : utilisez le retour en arrière", checks.installed);
    }
    let manifest = manifest::verify(&json, &signature, checks.public_key)?;
    manifest.check(version, checks.channel, checks.installed).map_err(|r| anyhow::anyhow!("{}", r.message()))?;
    manifest.check_file(package(), zip)?;
    Ok(manifest)
}

/// Installe le paquet `zip` (version `version`). Renvoie une erreur si la
/// mise à jour n'a pas abouti ; le résultat est aussi écrit pour la console.
pub fn apply(layout: &Layout, sys: &mut dyn System, zip: &Path, version: &str, checks: &Checks) -> Result<()> {
    let mut log = Journal::open(layout.updates().join(if valid_version(version) { version } else { "invalide" }).join("update.log"));
    log.line(format!("==> KyberNow Station {version} : vérification du manifeste signé et du paquet"));
    if let Err(e) = verify_package(layout, zip, version, checks) {
        log.line(format!("ERREUR : {e:#}"));
        return Err(e);
    }
    let staged = layout.staging().join(version);
    let package = staged.join("paquet");
    log.line(format!("==> Extraction dans {}", package.display()));
    let extracted = remove_dir(&staged).and_then(|_| extract(zip, &package)).and_then(|n| {
        for p in PARTS {
            if !package.join(p).is_dir() {
                bail!("paquet incomplet : dossier {p} absent");
            }
        }
        let inside = fs::read_to_string(package.join("version.txt")).context("version.txt absent du paquet")?;
        if inside.trim() != version {
            bail!("le paquet contient la version {} au lieu de {version}", inside.trim());
        }
        Ok(n)
    });
    match extracted {
        Ok(n) => log.line(format!("    {n} fichiers")),
        Err(e) => {
            log.line(format!("ERREUR : {e:#}"));
            let _ = remove_dir(&staged);
            return Err(e);
        }
    }
    let (result, mixed) = run_switch(layout, sys, &mut log, version, |log| {
        backup_kyber(layout, &format!("avant la mise à jour {version}"), log);
        let mut plan = Vec::new();
        // Copie du dossier actuel (réglages, certificat), puis le paquet par-dessus.
        for part in PARTS {
            let target = staged.join(part);
            let current = layout.part(part);
            if current.is_dir() {
                copy_tree(&current, &target, if part == "kyber" { &KYBER_SKIP } else { &[] })?;
            }
            copy_tree(&package.join(part), &target, &[])?;
            if part == "kyber" {
                // Secrets de Kyber recopiés : réservés à SYSTEM et aux
                // Administrateurs tout de suite (la copie prend les droits de Program Files).
                for secret in KYBER_SECRETS {
                    let file = target.join(secret);
                    if file.is_file()
                        && let Err(e) = super::acl::secure_file(&file)
                    {
                        log.line(format!("    droits de {} non posés : {e:#}", file.display()));
                    }
                }
            }
            plan.push((part, target));
        }
        Ok(plan)
    }, "prev", |layout, _| {
        move_kyber_log(&layout.with_suffix("kyber", "prev"), &layout.part("kyber"));
    });
    if result.is_ok() {
        // Installation d'avant le renommage (0.3.1 et avant) : noms affichés
        // comme ceux de l'installateur. Un échec est seulement journalisé.
        log.line("==> Noms affichés : KyberNow Station, KyberNow Admin, raccourcis");
        for failure in sys.rebrand(layout) {
            log.line(format!("    non fait : {failure}"));
        }
    }
    if mixed {
        // Les dossiers de la nouvelle version y sont peut-être encore : gardés.
        log.line(format!("    {} gardé pour remettre les dossiers à la main", staged.display()));
    } else {
        let _ = remove_dir(&staged);
    }
    prune_updates(layout, version);
    result
}

/// Remet la version précédente (dossiers `.prev`).
pub fn rollback(layout: &Layout, sys: &mut dyn System) -> Result<String> {
    if !layout.has_previous() {
        bail!("aucune version précédente à remettre (dossiers .prev absents)");
    }
    let previous = sys.exe_version(&layout.with_suffix("admin", "prev").join("kyber-admin.exe"))?;
    if !valid_version(&previous) {
        bail!("version précédente illisible : {previous}");
    }
    let mut log = Journal::open(layout.updates().join(&previous).join("update.log"));
    log.line(format!("==> Retour à KyberNow Station {previous} (version précédente)"));
    let plan: Plan = PARTS.iter().map(|p| (*p, layout.with_suffix(p, "prev"))).collect();
    let (result, _) = run_switch(
        layout,
        sys,
        &mut log,
        &previous,
        |log| {
            backup_kyber(layout, &format!("avant le retour à {previous}"), log);
            Ok(plan)
        },
        "bad",
        |layout, log| {
            // Réglages de Kyber changés depuis la mise à jour : gardés, s'ils
            // sont lisibles. Le 03/11, un gel juste après la mise à jour les
            // avait remplis de zéros : la copie avait écrasé ceux de `.prev`.
            let (bad, kyber) = (layout.with_suffix("kyber", "bad"), layout.part("kyber"));
            let (from, to) = (bad.join("kyber_config.toml"), kyber.join("kyber_config.toml"));
            if from.exists() {
                match crate::kyber_repair::config_problem(&from) {
                    None => match crate::durable::copy(&from, &to) {
                        Ok(_) => log.line("    réglages de Kyber de la version retirée gardés"),
                        Err(e) => log.line(format!("    réglages de Kyber de la version retirée pas recopiés ({e}) : ceux de la version remise restent")),
                    },
                    Some(why) => log.line(format!("    réglages de Kyber de la version retirée illisibles ({why}) : ceux de la version remise restent")),
                }
            }
            move_kyber_log(&bad, &kyber);
        },
    );
    if result.is_ok() {
        // La version retirée ne sert plus : elle se réinstalle depuis la page.
        for p in PARTS {
            let _ = remove_dir(&layout.with_suffix(p, "bad"));
        }
    }
    result.map(|()| previous)
}

/// Arrêt, bascule, droits, redémarrage, contrôle de santé ; retour arrière
/// si l'une de ces étapes échoue. Les services sont relancés quoi qu'il arrive.
fn run_switch(
    layout: &Layout,
    sys: &mut dyn System,
    log: &mut Journal,
    version: &str,
    prepare: impl FnOnce(&mut Journal) -> Result<Plan>,
    old_suffix: &str,
    after_switch: impl Fn(&Layout, &mut Journal),
) -> (Result<()>, bool) {
    log.line("==> Arrêt de l'icône, du serveur puis de la console");
    let tray_was_running = sys.stop_tray();
    let mut swaps = Vec::new();
    let mut aside = Vec::new();
    let steps = (|| -> Result<()> {
        sys.stop_server()?;
        sys.stop_console()?;
        log.line("==> Préparation des nouveaux dossiers");
        let plan = prepare(log)?;
        flush_or_sync(layout, &plan.iter().map(|(_, d)| d.clone()).collect::<Vec<_>>(), log)?;
        log.line(format!("==> Bascule (les dossiers remplacés partent en .{old_suffix})"));
        aside = sys.set_aside(layout);
        for (from, to) in &aside {
            log.line(format!("    {} encore chargée : mise de côté dans {}", from.display(), to.display()));
        }
        write_marker(layout, version, old_suffix, plan.iter().map(|(p, i)| (p.to_string(), i.clone())).collect())?;
        switch(layout, &plan, old_suffix, &mut swaps, log)?;
        after_switch(layout, log);
        flush(layout, log);
        // Tous les dossiers sont en place : une coupure ne laisse plus rien à moitié.
        clear_marker(layout);
        log.line("==> Droits des services et pare-feu");
        sys.service_rights(layout)?;
        if tray_was_running {
            request_tray_relaunch(layout);
        }
        let _ = fs::remove_file(layout.updates().join(RESULT));
        log.line(format!("==> Redémarrage et contrôle de santé (la console doit répondre en {} s)", HEALTH_TIMEOUT.as_secs()));
        sys.start_services()?;
        sys.health(&console_address(layout), version, HEALTH_TIMEOUT)?;
        Ok(())
    })();
    match steps {
        Ok(()) => {
            log.line(format!("    KyberNow Station {version} en ligne"));
            if let Err(e) = record_version(layout, version) {
                log.line(format!("    kybernow.json non mis à jour : {e:#}"));
            }
            if let Err(e) = sys.register_version(version) {
                log.line(format!("    DisplayVersion non mise à jour : {e:#}"));
            }
            write_result(layout, json!({ "version": version, "ok": true, "log": log.path }));
            log.line(format!("Terminé : KyberNow Station {version}."));
            (Ok(()), false)
        }
        Err(e) => {
            log.line(format!("ERREUR : {e:#}"));
            let (mut rolled_back, mut undo_failed, mut mixed) = (false, false, false);
            if !swaps.is_empty() {
                log.line("==> Retour à la version qui tournait");
                // L'icône a pu être relancée par la nouvelle console : elle
                // tiendrait le dossier tray.
                sys.stop_tray();
                let _ = sys.stop_server();
                let _ = sys.stop_console();
                // Une coupure pendant le retour arrière se rattrape au démarrage.
                let parts = swaps.iter().map(|s| (s.part.to_string(), s.incoming.clone())).collect();
                if let Err(m) = write_marker(layout, version, old_suffix, parts) {
                    log.line(format!("    {m:#}"));
                }
                let undone = undo(layout, &mut swaps, log);
                flush(layout, log);
                match undone {
                    Undone::Back => {
                        rolled_back = true;
                        clear_marker(layout);
                    }
                    Undone::Kept(u) => {
                        undo_failed = true;
                        clear_marker(layout);
                        log.line(format!("Retour arrière impossible ({u:#}) : la version {version} reste en place, entière"));
                        if let Err(e) = record_version(layout, version).and_then(|()| sys.register_version(version)) {
                            log.line(format!("    version non enregistrée : {e:#}"));
                        }
                    }
                    Undone::Mixed(u) => {
                        (undo_failed, mixed) = (true, true);
                        log.line(format!("ERREUR pendant le retour arrière : {u:#} ; dossiers à vérifier dans {}", layout.install.display()));
                    }
                }
                if rolled_back {
                    let _ = sys.service_rights(layout);
                }
            } else {
                // Rien n'a été renommé (ou le marqueur n'a pas pu s'écrire).
                clear_marker(layout);
            }
            if !aside.is_empty() && !undo_failed {
                sys.put_back(&aside);
            }
            if tray_was_running {
                request_tray_relaunch(layout);
            }
            log.line("==> Démarrage des services");
            if let Err(s) = sys.start_services() {
                log.line(format!("    {s:#}"));
            }
            write_result(
                layout,
                json!({ "version": version, "ok": false, "rolled_back": rolled_back, "undo_failed": undo_failed, "kept_new": undo_failed && !mixed, "message": format!("{e:#}"), "log": log.path }),
            );
            (Err(e), mixed)
        }
    }
}

/// Point d'entrée de `kyber-admin update …`.
pub fn run(action: Action, data_dir: &Path) -> Result<()> {
    // Sous Linux, le service root ne lit pas le dossier de données d'Admin.
    #[cfg(target_os = "linux")]
    let _ = data_dir;
    #[cfg(target_os = "linux")]
    return match action {
        Action::Serve => super::linux::serve(),
        // Sous Linux, seul le service root installe (Admin le lui demande).
        _ => bail!("sous Linux, les mises à jour passent par le service kybernow-station-update (systemd)"),
    };
    #[cfg(target_os = "macos")]
    return super::mac::run(action, data_dir);
    #[cfg_attr(any(target_os = "macos", target_os = "linux"), allow(unreachable_code))]
    let install_dir = match &action {
        Action::Apply { install_dir, .. } | Action::Rollback { install_dir } => install_dir.clone().unwrap_or_else(default_install_dir),
        Action::Serve => bail!("réservé à la Station Linux"),
    };
    let layout = Layout { install: install_dir, data: data_dir.to_path_buf() };
    let mut sys = platform()?;
    // Une installation à la fois, entre processus (Admin, update.ps1, installateur).
    #[cfg(windows)]
    let _lock = super::windows_common::lock_updates().context("une autre installation de KyberNow Station est déjà en cours")?;
    match action {
        Action::Apply { zip, version, .. } => {
            let channel = crate::settings::Settings::load(data_dir).map(|s| s.update_channel).unwrap_or_default();
            let checks = Checks { public_key: manifest::RELEASE_KEY, channel, installed: super::current() };
            apply(&layout, sys.as_mut(), &zip, &version, &checks)
        }
        Action::Rollback { .. } => rollback(&layout, sys.as_mut()).map(|v| println!("Version {v} remise en place.")),
        Action::Serve => unreachable!(),
    }
}

#[cfg(windows)]
fn platform() -> Result<Box<dyn System>> {
    Ok(Box::new(windows::WindowsSystem))
}

#[cfg(not(windows))]
fn platform() -> Result<Box<dyn System>> {
    bail!("mise à jour de l'ordinateur réservée à Windows")
}

#[cfg(windows)]
mod windows {
    use std::ffi::OsStr;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::time::{Duration, Instant};

    use anyhow::{Context, Result, bail};
    use windows_service::service::{ServiceAccess, ServiceState};
    use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

    use super::{Layout, System};

    use crate::update::windows_common::{self as common, FRAME_SERVER, KYBER_PROCESSES, RECOVERY_ACTIONS, RECOVERY_RESET, SERVICE_SDDL};
    const UNINSTALL_KEY: &str = r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\KyberNow";

    /// Relance automatique de `kyber` et `kyber-admin` après une panne,
    /// posée par l'installateur et à chaque démarrage d'Admin : suspendue
    /// pendant la bascule, pour que Windows ne relance rien au milieu des
    /// renommages.
    pub fn set_recovery(service: &str, on: bool) {
        let (reset, actions) = if on { (RECOVERY_RESET, RECOVERY_ACTIONS) } else { ("0", "") };
        let _ = run("sc.exe", &["failure", service, "reset=", reset, "actions=", actions]);
        if on {
            // Aussi quand le service s'arrête sur une erreur (code de sortie non nul).
            let _ = run("sc.exe", &["failureflag", service, "1"]);
        }
    }
    use crate::proc::CREATE_NO_WINDOW;
    /// Noms affichés posés par l'installateur (`server/installer/i18n`,
    /// `install.serviceName`, `install.serviceDescription`,
    /// `install.trayShortcut`), repris ici pour les installations d'avant le
    /// renommage, mises à jour en un clic.
    const DISPLAY_NAME: &str = "KyberNow Station";
    const KYBER_DISPLAY_FR: &str = "KyberNow Station - serveur de streaming";
    const KYBER_DISPLAY_EN: &str = "KyberNow Station - streaming server";
    const KYBER_DESCRIPTION_FR: &str = "Serveur de streaming Kyber, installé et géré par KyberNow Station.";
    const KYBER_DESCRIPTION_EN: &str = "Kyber streaming server, installed and managed by KyberNow Station.";
    const TRAY_SHORTCUT_FR: &str = "KyberNow Station dans la zone de notification";
    const TRAY_SHORTCUT_EN: &str = "KyberNow Station in the notification area";
    /// Raccourci d'Admin (`install.consoleShortcut`, le même dans les deux langues).
    const ADMIN_SHORTCUT: &str = "KyberNow Admin.url";
    /// Raccourcis des versions 0.3.1 et précédentes (`LEGACY_SHORTCUTS` de l'installateur).
    const LEGACY_SHORTCUTS: [&str; 3] = ["KyberNow.lnk", "Console KyberNow.url", "KyberNow console.url"];

    pub struct WindowsSystem;

    /// Outil de Windows par son chemin complet (jamais par le PATH).
    fn system32(tool: &str) -> PathBuf {
        let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        root.join("System32").join(tool)
    }

    fn run(tool: &str, args: &[&str]) -> Result<std::process::Output> {
        use std::os::windows::process::CommandExt;
        Command::new(system32(tool)).args(args).creation_flags(CREATE_NO_WINDOW).output().with_context(|| format!("lancement de {tool}"))
    }

    fn run_ok(tool: &str, args: &[&str]) -> Result<()> {
        let out = run(tool, args)?;
        if !out.status.success() {
            bail!("{tool} {} a échoué ({})", args.first().copied().unwrap_or_default(), out.status);
        }
        Ok(())
    }

    /// L'installation est-elle en français ? Comme l'installateur l'a nommée :
    /// le nom affiché de `kyber` (« … serveur de streaming » ou « … streaming
    /// server »), sinon la langue d'affichage de Windows.
    fn french() -> bool {
        if let Ok(out) = run("sc.exe", &["qc", "kyber"]) {
            let text = String::from_utf8_lossy(&out.stdout).to_lowercase();
            // La ligne DISPLAY_NAME (tout le texte si elle n'est pas trouvée).
            let name = text.lines().find(|l| l.contains("display_name")).and_then(|l| l.split_once(':')).map_or(text.as_str(), |(_, n)| n);
            if name.contains("serveur") {
                return true;
            }
            if name.contains("server") {
                return false;
            }
        }
        // LANGID : langue principale dans les 10 bits du bas (LANG_FRENCH = 0x0C).
        let id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
        id & 0x3FF == 0x0C
    }

    /// Menu Démarrer (dossier `KyberNow`, commun à tous les utilisateurs) :
    /// « KyberNow Station.lnk » vers l'icône, « KyberNow Admin.url », et les
    /// raccourcis d'avant le renommage retirés.
    fn shortcuts(layout: &Layout, tray_description: &str) -> Result<()> {
        let dir = PathBuf::from(std::env::var_os("ProgramData").context("ProgramData absent")?).join(r"Microsoft\Windows\Start Menu\Programs\KyberNow");
        std::fs::create_dir_all(&dir).with_context(|| format!("création de {}", dir.display()))?;
        // L'ancien raccourci d'Admin est renommé (son adresse et son port
        // gardés) ; sans aucun raccourci, il est écrit avec le port d'Admin.
        let admin = dir.join(ADMIN_SHORTCUT);
        for old in LEGACY_SHORTCUTS.iter().filter(|o| o.ends_with(".url")) {
            let old = dir.join(old);
            if !old.exists() {
                continue;
            }
            if admin.exists() {
                let _ = std::fs::remove_file(&old);
            } else {
                // En cas d'échec, le nouveau raccourci est écrit plus bas.
                let _ = std::fs::rename(&old, &admin);
            }
        }
        if !admin.exists() {
            let port = super::console_address(layout).rsplit_once(':').and_then(|(_, p)| p.parse::<u16>().ok()).unwrap_or(9443);
            std::fs::write(&admin, format!("[InternetShortcut]\r\nURL=https://localhost:{port}/\r\n"))
                .with_context(|| format!("écriture de {ADMIN_SHORTCUT}"))?;
        }
        let tray = layout.part("tray").join("kybernow-tray.exe");
        let lnk = dir.join(format!("{DISPLAY_NAME}.lnk"));
        let mut result = Ok(());
        if tray.exists() && !lnk.exists() {
            let quote = |p: &Path| p.display().to_string().replace('\'', "''");
            let script = format!(
                "$s = (New-Object -ComObject WScript.Shell).CreateShortcut('{}'); $s.TargetPath = '{}'; $s.Description = '{}'; $s.Save()",
                quote(&lnk),
                quote(&tray),
                tray_description.replace('\'', "''")
            );
            result = run_ok(r"WindowsPowerShell\v1.0\powershell.exe", &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script])
                .with_context(|| format!("création de {}", lnk.display()));
        }
        // L'ancien raccourci de l'icône ne part que si le nouveau est là.
        if lnk.exists() {
            let _ = std::fs::remove_file(dir.join("KyberNow.lnk"));
        }
        result
    }

    /// Sans `/T` : l'applicateur est un enfant de la console, il ne doit pas
    /// partir avec elle.
    fn kill(image: &str) -> bool {
        run("taskkill.exe", &["/F", "/IM", image]).is_ok_and(|o| o.status.success())
    }

    fn manager() -> Result<ServiceManager> {
        ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT).context("connexion au gestionnaire de services")
    }

    fn stop_service(name: &str) -> Result<()> {
        let Ok(service) = manager()?.open_service(name, ServiceAccess::QUERY_STATUS | ServiceAccess::STOP) else {
            return Ok(());
        };
        let deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < deadline {
            match service.query_status()?.current_state {
                ServiceState::Stopped => return Ok(()),
                // En marche ou en train de démarrer (relancé entre-temps) : l'arrêt est redemandé.
                ServiceState::Running | ServiceState::StartPending | ServiceState::Paused => {
                    let _ = service.stop();
                }
                _ => {}
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        // Les processus sont arrêtés ensuite de toute façon.
        Ok(())
    }

    fn start_service(name: &str) -> Result<()> {
        let service = manager()?
            .open_service(name, ServiceAccess::QUERY_STATUS | ServiceAccess::START)
            .with_context(|| format!("service {name} introuvable"))?;
        if matches!(service.query_status()?.current_state, ServiceState::Running | ServiceState::StartPending) {
            return Ok(());
        }
        service.start::<&OsStr>(&[]).with_context(|| format!("démarrage du service {name}"))
    }

    fn service_running(name: &str) -> bool {
        manager()
            .and_then(|m| m.open_service(name, ServiceAccess::QUERY_STATUS).context("ouverture"))
            .and_then(|s| Ok(s.query_status()?.current_state))
            .is_ok_and(|s| s == ServiceState::Running)
    }

    impl System for WindowsSystem {
        fn stop_tray(&mut self) -> bool {
            let was = kill("kybernow-tray.exe");
            std::thread::sleep(Duration::from_secs(1));
            was
        }

        fn stop_server(&mut self) -> Result<()> {
            set_recovery("kyber", false);
            set_recovery("kyber-admin", false);
            stop_service("kyber")?;
            for p in KYBER_PROCESSES {
                kill(p);
            }
            // Caméra de Windows 11 : Frame Server tient la source (sous kyber\).
            // Windows le relance seul à la prochaine app qui filme.
            for s in FRAME_SERVER {
                if service_running(s) {
                    let _ = stop_service(s);
                }
            }
            Ok(())
        }

        fn stop_console(&mut self) -> Result<()> {
            stop_service("kyber-admin")?;
            // Agents de la console dans la session de l'utilisateur (l'applicateur
            // s'appelle kyber-admin-maj.exe : il n'est pas concerné).
            kill("kyber-admin.exe");
            // La console a pu relancer Kyber entre-temps (comptes, bouton Démarrer).
            stop_service("kyber")?;
            for p in KYBER_PROCESSES {
                kill(p);
            }
            std::thread::sleep(Duration::from_secs(2));
            Ok(())
        }

        fn service_rights(&mut self, layout: &Layout) -> Result<()> {
            for s in ["kyber", "kyber-admin"] {
                let out = run("sc.exe", &["sdset", s, SERVICE_SDDL])?;
                if !out.status.success() {
                    bail!("sc sdset {s} a échoué ({})", out.status);
                }
            }
            let program = format!("program={}", layout.install.join("admin").join("kyber-admin.exe").display());
            let _ = run("netsh.exe", &["advfirewall", "firewall", "delete", "rule", "name=KyberNow-bonjour-UDP"]);
            let _ = run(
                "netsh.exe",
                &["advfirewall", "firewall", "add", "rule", "name=KyberNow-bonjour-UDP", "dir=in", "action=allow", "protocol=UDP", "localport=5353", &program, "profile=private,domain"],
            );
            Ok(())
        }

        fn start_services(&mut self) -> Result<()> {
            set_recovery("kyber", true);
            set_recovery("kyber-admin", true);
            let admin = start_service("kyber-admin");
            let kyber = start_service("kyber");
            admin.and(kyber)
        }

        fn health(&mut self, address: &str, version: &str, timeout: Duration) -> Result<()> {
            super::admin_answers(address, version, timeout, &|| if service_running("kyber") { Ok(()) } else { Err("le serveur Kyber ne démarre pas".into()) })
        }

        fn register_version(&mut self, version: &str) -> Result<()> {
            if !run("reg.exe", &["query", UNINSTALL_KEY])?.status.success() {
                return Ok(());
            }
            let out = run("reg.exe", &["add", UNINSTALL_KEY, "/v", "DisplayVersion", "/t", "REG_SZ", "/d", version, "/f"])?;
            if !out.status.success() {
                bail!("reg add a échoué ({})", out.status);
            }
            Ok(())
        }

        fn rebrand(&mut self, layout: &Layout) -> Vec<String> {
            let mut failures = Vec::new();
            let mut step = |what: &str, result: Result<()>| {
                if let Err(e) = result {
                    failures.push(format!("{what} : {e:#}"));
                }
            };
            // Langue de l'installation : celle du nom que l'installateur a donné à `kyber`.
            let fr = french();
            let (kyber_name, kyber_description, tray_description) = if fr {
                (KYBER_DISPLAY_FR, KYBER_DESCRIPTION_FR, TRAY_SHORTCUT_FR)
            } else {
                (KYBER_DISPLAY_EN, KYBER_DESCRIPTION_EN, TRAY_SHORTCUT_EN)
            };
            step("nom du service kyber", run_ok("sc.exe", &["config", "kyber", "DisplayName=", kyber_name]));
            step("description du service kyber", run_ok("sc.exe", &["description", "kyber", kyber_description]));
            step("nom du service kyber-admin", run_ok("sc.exe", &["config", "kyber-admin", "DisplayName=", crate::winsvc::DISPLAY_NAME]));
            step("description du service kyber-admin", run_ok("sc.exe", &["description", "kyber-admin", crate::winsvc::DESCRIPTION]));
            if run("reg.exe", &["query", UNINSTALL_KEY]).is_ok_and(|o| o.status.success()) {
                step("DisplayName", run_ok("reg.exe", &["add", UNINSTALL_KEY, "/v", "DisplayName", "/t", "REG_SZ", "/d", DISPLAY_NAME, "/f"]));
            }
            step("raccourcis du menu Démarrer", shortcuts(layout, tray_description));
            failures
        }

        fn exe_version(&mut self, exe: &Path) -> Result<String> {
            exe_version(exe)
        }

        fn set_aside(&mut self, layout: &Layout) -> Vec<(PathBuf, PathBuf)> {
            common::set_aside_libraries(&layout.part("kyber"), &layout.staging().join(common::SET_ASIDE_DIR))
        }

        fn put_back(&mut self, moved: &[(PathBuf, PathBuf)]) {
            common::put_back_libraries(moved);
        }
    }

    /// Au démarrage d'Admin : relance automatique des deux services reposée
    /// (une mise à jour interrompue l'avait suspendue), et bascule
    /// interrompue reprise ([`super::recover`]) si aucune installation n'est
    /// en cours. Renvoie ce qui a été repris.
    pub fn at_start(layout: &Layout) -> Option<super::Recovered> {
        if common::updates_locked() {
            // L'applicateur (ou update.ps1, l'installateur) travaille : il finira.
            return None;
        }
        let mut recovered = None;
        if super::read_marker(layout).is_some() {
            // Kyber a pu démarrer seul avec l'ordinateur : il tiendrait `kyber\`.
            let _ = stop_service("kyber");
            for p in KYBER_PROCESSES {
                kill(p);
            }
            let _ = WindowsSystem.set_aside(layout);
            recovered = super::recover(layout, crate::update::current());
            let _ = start_service("kyber");
        }
        set_recovery("kyber", true);
        set_recovery("kyber-admin", true);
        if recovered.as_ref().is_none_or(|r| r.failed.is_empty()) {
            super::purge_staging(layout);
        }
        recovered
    }

    /// « kyber-admin 0.2.5 » → « 0.2.5 ».
    pub fn exe_version(exe: &Path) -> Result<String> {
        use std::os::windows::process::CommandExt;
        let out = Command::new(exe).arg("--version").creation_flags(CREATE_NO_WINDOW).output().with_context(|| format!("lancement de {}", exe.display()))?;
        let text = String::from_utf8_lossy(&out.stdout);
        text.split_whitespace().last().map(str::to_string).with_context(|| format!("version de {} illisible", exe.display()))
    }
}

/// Au démarrage d'Admin sous Windows : relance automatique des services,
/// bascule interrompue reprise, restes de `.staging` effacés.
#[cfg(windows)]
pub fn at_start(layout: &Layout) -> Option<Recovered> {
    windows::at_start(layout)
}

/// Efface ce que les mises à jour laissent dans `.staging` (copie de
/// l'applicateur, paquets extraits, bibliothèques mises de côté encore
/// chargées : celles-là partent au redémarrage), sauf après un retour arrière
/// raté : les dossiers de la nouvelle version y sont peut-être encore, pour
/// les remettre à la main. À n'appeler qu'hors de toute installation.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn purge_staging(layout: &Layout) {
    if read_marker(layout).is_some() {
        return;
    }
    let result: Value = fs::read(layout.updates().join(RESULT)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if result["undo_failed"].as_bool() == Some(true) {
        return;
    }
    purge_staging_older_than(layout, Duration::from_secs(3600));
}

/// Les restes de `.staging` qui n'ont pas bougé depuis `age` : l'applicateur
/// d'une Station 0.11.7 (sans verrou ni marqueur) a pu lancer cette console
/// et attendre encore sa réponse ; s'il doit revenir en arrière, il remet les
/// dossiers dans `.staging\<version>`, qui doit rester là.
fn purge_staging_older_than(layout: &Layout, age: Duration) {
    let now = std::time::SystemTime::now();
    for entry in fs::read_dir(layout.staging()).into_iter().flatten().flatten() {
        let recent = entry.metadata().and_then(|m| m.modified()).is_ok_and(|t| now.duration_since(t).unwrap_or_default() < age);
        if recent {
            continue;
        }
        let path = entry.path();
        let _ = if entry.file_type().is_ok_and(|t| t.is_dir()) { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
    }
}

/// Version gardée dans les dossiers `.prev`, s'il y en a (bouton « Revenir à
/// la version précédente »).
#[cfg(windows)]
pub fn previous_version(layout: &Layout) -> Option<String> {
    if !layout.has_previous() {
        return None;
    }
    windows::exe_version(&layout.with_suffix("admin", "prev").join("kyber-admin.exe")).ok().filter(|v| valid_version(v))
}

#[cfg(not(windows))]
pub fn previous_version(layout: &Layout) -> Option<String> {
    #[cfg(target_os = "macos")]
    return super::mac::previous_version(layout);
    #[cfg(target_os = "linux")]
    {
        let _ = layout;
        return super::linux::previous_version();
    }
    #[cfg_attr(any(target_os = "macos", target_os = "linux"), allow(unreachable_code))]
    {
        let _ = layout;
        None
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::io::Write as _;

    use zip::write::SimpleFileOptions;

    use super::*;
    use crate::update::manifest::FileEntry;
    use crate::update::manifest::tests::{TestKey, sample, signed};

    /// Faux système : note les appels, contrôle de santé réglable.
    #[derive(Default)]
    struct Fake {
        calls: Vec<String>,
        /// Versions refusées au contrôle de santé.
        unhealthy: Vec<String>,
        /// Dossier qui disparaît pendant le contrôle : son retour échouera.
        vanish: Option<PathBuf>,
        tray_running: bool,
        registered: Option<String>,
    }

    impl System for Fake {
        fn stop_tray(&mut self) -> bool {
            self.calls.push("stop_tray".into());
            self.tray_running
        }
        fn stop_server(&mut self) -> Result<()> {
            self.calls.push("stop_server".into());
            Ok(())
        }
        fn stop_console(&mut self) -> Result<()> {
            self.calls.push("stop_console".into());
            Ok(())
        }
        fn service_rights(&mut self, _: &Layout) -> Result<()> {
            self.calls.push("rights".into());
            Ok(())
        }
        fn start_services(&mut self) -> Result<()> {
            self.calls.push("start".into());
            Ok(())
        }
        fn health(&mut self, address: &str, version: &str, _: Duration) -> Result<()> {
            self.calls.push(format!("health {address} {version}"));
            if let Some(dir) = self.vanish.take() {
                fs::remove_dir_all(dir)?;
            }
            if self.unhealthy.iter().any(|v| v == version) {
                bail!("la nouvelle console ne répond pas");
            }
            Ok(())
        }
        fn register_version(&mut self, version: &str) -> Result<()> {
            self.registered = Some(version.into());
            Ok(())
        }
        fn rebrand(&mut self, _: &Layout) -> Vec<String> {
            self.calls.push("rebrand".into());
            Vec::new()
        }
        fn exe_version(&mut self, exe: &Path) -> Result<String> {
            // Les faux exécutables contiennent « kyber-admin X.Y.Z ».
            Ok(fs::read_to_string(exe)?.split_whitespace().last().unwrap_or_default().to_string())
        }
    }

    struct Bench {
        root: PathBuf,
        layout: Layout,
        key: TestKey,
    }

    impl Bench {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("kybernow-apply-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let layout = Layout { install: root.join("Program Files/KyberNow"), data: root.join("ProgramData/KyberNow") };
            let w = |p: &str, text: &str| {
                let path = layout.install.join(p);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, text).unwrap();
            };
            w("kyber/kyavserver.exe", "kyavserver 0.2.5");
            w("kyber/kyber_config.toml", "[kycontroller]\nport = 30000\n");
            w("kyber/log/kyber.log", "ancien journal");
            w("admin/kyber-admin.exe", "kyber-admin 0.2.5");
            w("tray/kybernow-tray.exe", "tray 0.2.5");
            w("kybernow.json", r#"{"version":"0.2.5","console_port":9555}"#);
            Self { root, layout, key: TestKey::new() }
        }

        fn read(&self, p: &str) -> String {
            fs::read_to_string(self.layout.install.join(p)).unwrap_or_else(|e| panic!("{p} : {e}"))
        }

        /// Paquet `version`, signé (manifeste et signature dans update\<version>\).
        fn package(&self, version: &str, extra: &[(&str, &str)]) -> PathBuf {
            let dir = self.layout.updates().join(version);
            fs::create_dir_all(&dir).unwrap();
            let zip_path = dir.join(package());
            let mut zip = zip::ZipWriter::new(fs::File::create(&zip_path).unwrap());
            let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
            let mut entries = vec![
                ("kyber/kyavserver.exe".to_string(), format!("kyavserver {version}")),
                ("admin/kyber-admin.exe".to_string(), format!("kyber-admin {version}")),
                ("tray/kybernow-tray.exe".to_string(), format!("tray {version}")),
                ("update.ps1".to_string(), "# script".to_string()),
                ("version.txt".to_string(), format!("{version}\r\n")),
            ];
            entries.extend(extra.iter().map(|(n, t)| (n.to_string(), t.to_string())));
            for (name, text) in entries {
                zip.start_file(name, opts).unwrap();
                zip.write_all(text.as_bytes()).unwrap();
            }
            zip.finish().unwrap();
            self.sign(version, &zip_path);
            zip_path
        }

        fn sign(&self, version: &str, zip_path: &Path) {
            let mut m = sample(version, Channel::Stable);
            m.files = BTreeMap::from([(
                package().to_string(),
                FileEntry { sha256: manifest::sha256_file(zip_path).unwrap(), size: fs::metadata(zip_path).unwrap().len() },
            )]);
            let (json, sig) = signed(&self.key, &m);
            let dir = self.layout.updates().join(version);
            fs::write(dir.join(manifest::MANIFEST), json).unwrap();
            fs::write(dir.join(manifest::SIGNATURE), sig).unwrap();
        }

        fn apply(&self, sys: &mut Fake, zip: &Path, version: &str) -> Result<()> {
            let public = self.key.public();
            let checks = Checks { public_key: &public, channel: Channel::Stable, installed: "0.2.5" };
            apply(&self.layout, sys, zip, version, &checks)
        }

        fn result(&self) -> Value {
            serde_json::from_slice(&fs::read(self.layout.updates().join(RESULT)).unwrap()).unwrap()
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn entry_paths_never_leave_the_folder() {
        assert_eq!(safe_entry_path("kyber/webclient/index.html").unwrap(), PathBuf::from("kyber/webclient/index.html"));
        assert_eq!(safe_entry_path("admin\\kyber-admin.exe").unwrap(), PathBuf::from("admin/kyber-admin.exe"));
        assert!(safe_entry_path("tray/console.dll").is_ok());
        assert!(safe_entry_path("kyber/COM10.txt").is_ok());
        for bad in [
            "../x", "kyber/../../x", "kyber/..", "/etc/passwd", "\\Windows\\x", "C:/x", "kyber/a:flux", "", "./", "a\0b",
            "kyber/CON", "kyber/nul.txt", "admin/com1.log", "LPT9", "kyber/fin.", "kyber/fin ", "kyber/a?b", "kyber/a|b", "a<b", "a\"b",
        ] {
            assert!(safe_entry_path(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn extraction_refuses_escapes_and_links() {
        let bench = Bench::new("extract");
        let make = |name: &str, build: &dyn Fn(&mut zip::ZipWriter<fs::File>)| {
            let path = bench.root.join(name);
            let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
            build(&mut zip);
            zip.finish().unwrap();
            path
        };
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let escape = make("escape.zip", &|z| {
            z.start_file("kyber/ok.txt", opts).unwrap();
            z.write_all(b"ok").unwrap();
            z.start_file("../dehors.txt", opts).unwrap();
            z.write_all(b"x").unwrap();
        });
        let e = extract(&escape, &bench.root.join("out1")).unwrap_err().to_string();
        assert!(e.contains("sortant"), "{e}");
        assert!(!bench.root.join("dehors.txt").exists());

        let link = make("link.zip", &|z| {
            z.add_symlink("kyber/lien", "../../Windows", opts).unwrap();
        });
        let e = extract(&link, &bench.root.join("out2")).unwrap_err().to_string();
        assert!(e.contains("lien"), "{e}");

        let double = make("double.zip", &|z| {
            z.start_file("a.txt", opts).unwrap();
            z.start_file("dir/../a.txt", opts).unwrap();
        });
        assert!(extract(&double, &bench.root.join("out3")).is_err());

        let fine = make("fine.zip", &|z| {
            z.add_directory("kyber/webclient/", opts).unwrap();
            z.start_file("kyber/webclient/index.html", opts).unwrap();
            z.write_all(b"<html>").unwrap();
        });
        assert_eq!(extract(&fine, &bench.root.join("out4")).unwrap(), 1);
        assert_eq!(fs::read_to_string(bench.root.join("out4/kyber/webclient/index.html")).unwrap(), "<html>");
    }

    #[test]
    fn successful_update_switches_folders_and_records_the_version() {
        let bench = Bench::new("ok");
        let zip = bench.package("0.2.6", &[]);
        let mut sys = Fake { tray_running: true, ..Fake::default() };
        bench.apply(&mut sys, &zip, "0.2.6").unwrap();

        assert_eq!(sys.calls, ["stop_tray", "stop_server", "stop_console", "rights", "start", "health 127.0.0.1:9555 0.2.6", "rebrand"]);
        // Nouveaux fichiers, réglages de Kyber gardés, journaux déplacés.
        assert_eq!(bench.read("kyber/kyavserver.exe"), "kyavserver 0.2.6");
        assert_eq!(bench.read("kyber/kyber_config.toml"), "[kycontroller]\nport = 30000\n");
        assert_eq!(bench.read("kyber/log/kyber.log"), "ancien journal");
        assert_eq!(bench.read("admin/kyber-admin.exe"), "kyber-admin 0.2.6");
        // Version précédente gardée.
        assert_eq!(bench.read("kyber.prev/kyavserver.exe"), "kyavserver 0.2.5");
        assert_eq!(bench.read("admin.prev/kyber-admin.exe"), "kyber-admin 0.2.5");
        assert!(bench.layout.has_previous());
        // Version inscrite, résultat écrit, icône à relancer, staging nettoyé.
        let record: Value = serde_json::from_str(&bench.read("kybernow.json")).unwrap();
        assert_eq!(record["version"], "0.2.6");
        assert_eq!(record["console_port"], 9555);
        assert_eq!(sys.registered.as_deref(), Some("0.2.6"));
        assert_eq!(bench.result()["ok"], true);
        assert!(bench.layout.updates().join("relaunch-tray").exists());
        assert!(!bench.layout.staging().join("0.2.6").exists());
        let log = fs::read_to_string(bench.layout.updates().join("0.2.6/update.log")).unwrap();
        assert!(log.contains("Terminé"), "{log}");
    }

    #[test]
    fn console_address_follows_the_listen_setting() {
        let bench = Bench::new("address");
        assert_eq!(console_address(&bench.layout), "127.0.0.1:9555");
        fs::create_dir_all(&bench.layout.data).unwrap();
        for (listen, expected) in [("0.0.0.0:9443", "127.0.0.1:9443"), ("192.168.1.5:9444", "192.168.1.5:9444"), ("[::]:9445", "[::1]:9445")] {
            fs::write(bench.layout.data.join(crate::settings::FILE_NAME), format!("listen = \"{listen}\"")).unwrap();
            assert_eq!(console_address(&bench.layout), expected);
        }
    }

    #[test]
    fn older_or_same_versions_are_not_applied() {
        let bench = Bench::new("downgrade");
        let zip = bench.package("0.2.5", &[]);
        let e = bench.apply(&mut Fake::default(), &zip, "0.2.5").unwrap_err().to_string();
        assert!(e.contains("pas plus récente"), "{e}");
    }

    #[test]
    fn failed_health_check_puts_everything_back() {
        let bench = Bench::new("rollback");
        let zip = bench.package("0.2.6", &[]);
        let mut sys = Fake { unhealthy: vec!["0.2.6".into()], ..Fake::default() };
        let e = bench.apply(&mut sys, &zip, "0.2.6").unwrap_err().to_string();
        assert!(e.contains("ne répond pas"), "{e}");
        // Les noms affichés ne changent qu'après une mise à jour réussie.
        assert!(!sys.calls.iter().any(|c| c == "rebrand"), "{:?}", sys.calls);

        assert_eq!(bench.read("kyber/kyavserver.exe"), "kyavserver 0.2.5");
        assert_eq!(bench.read("admin/kyber-admin.exe"), "kyber-admin 0.2.5");
        assert_eq!(bench.read("tray/kybernow-tray.exe"), "tray 0.2.5");
        assert_eq!(bench.read("kyber/log/kyber.log"), "ancien journal");
        assert!(!bench.layout.has_previous());
        let record: Value = serde_json::from_str(&bench.read("kybernow.json")).unwrap();
        assert_eq!(record["version"], "0.2.5");
        let result = bench.result();
        assert_eq!(result["ok"], false);
        assert_eq!(result["rolled_back"], true);
        // Icône relancée par la nouvelle console arrêtée avant de remettre les
        // dossiers ; services relancés ensuite ; l'icône ne tournait pas avant.
        assert_eq!(sys.calls.iter().filter(|c| *c == "stop_tray").count(), 2);
        assert_eq!(sys.calls.last().map(String::as_str), Some("start"));
        assert_eq!(result["undo_failed"], false);
        assert!(!bench.layout.updates().join("relaunch-tray").exists());
        assert!(!bench.layout.staging().join("0.2.6").exists());
    }

    /// Un dossier refuse de revenir : aucun ne revient, jamais deux versions mêlées.
    #[test]
    fn a_blocked_rollback_keeps_every_folder_of_the_new_version() {
        // L'ordre du retour est tray, admin, kyber : le premier, celui du milieu, le dernier.
        for blocked in PARTS {
            let bench = Bench::new(&format!("blocked-{blocked}"));
            let zip = bench.package("0.2.6", &[]);
            let gone = bench.layout.with_suffix(blocked, "prev");
            let mut sys = Fake { unhealthy: vec!["0.2.6".into()], vanish: Some(gone), ..Fake::default() };
            assert!(bench.apply(&mut sys, &zip, "0.2.6").is_err());
            assert_eq!(bench.read("kyber/kyavserver.exe"), "kyavserver 0.2.6", "{blocked}");
            assert_eq!(bench.read("admin/kyber-admin.exe"), "kyber-admin 0.2.6", "{blocked}");
            assert_eq!(bench.read("tray/kybernow-tray.exe"), "tray 0.2.6", "{blocked}");
            assert_eq!(bench.read("kyber/kyber_config.toml"), "[kycontroller]\nport = 30000\n", "{blocked}");
            assert_eq!(bench.read("kyber/log/kyber.log"), "ancien journal", "{blocked}");
            let record: Value = serde_json::from_str(&bench.read("kybernow.json")).unwrap();
            assert_eq!(record["version"], "0.2.6", "{blocked}");
            let result = bench.result();
            assert_eq!((result["rolled_back"].as_bool(), result["undo_failed"].as_bool()), (Some(false), Some(true)), "{blocked}");
            assert_eq!(result["kept_new"], true, "{blocked}");
            assert!(read_marker(&bench.layout).is_none(), "{blocked}");
            assert_eq!(sys.calls.last().map(String::as_str), Some("start"));
        }
    }

    #[test]
    fn tampered_or_unsigned_packages_change_nothing() {
        let bench = Bench::new("tampered");
        let zip = bench.package("0.2.6", &[]);
        // Paquet modifié après la signature.
        let mut bytes = fs::read(&zip).unwrap();
        let last = bytes.len() - 30;
        bytes[last] ^= 0xff;
        fs::write(&zip, bytes).unwrap();
        let mut sys = Fake::default();
        assert!(bench.apply(&mut sys, &zip, "0.2.6").unwrap_err().to_string().contains("falsifié"));
        assert!(sys.calls.is_empty(), "{:?}", sys.calls);
        assert_eq!(bench.read("admin/kyber-admin.exe"), "kyber-admin 0.2.5");

        // Version demandée différente de celle du manifeste.
        let zip = bench.package("0.2.7", &[]);
        assert!(bench.apply(&mut sys, &zip, "0.2.8").is_err());
        // Signature absente.
        fs::remove_file(bench.layout.updates().join("0.2.7").join(manifest::SIGNATURE)).unwrap();
        assert!(bench.apply(&mut sys, &zip, "0.2.7").is_err());
        assert!(sys.calls.is_empty());
        assert!(!bench.layout.staging().exists() || fs::read_dir(bench.layout.staging()).unwrap().next().is_none());
    }

    #[test]
    fn package_with_a_wrong_inner_version_is_refused_before_stopping() {
        let bench = Bench::new("inner");
        let dir = bench.layout.updates().join("0.2.6");
        let zip = bench.package("0.2.6", &[]);
        // Même paquet, mais version.txt annonce autre chose : resigné, il reste refusé.
        let mut archive = zip::ZipArchive::new(fs::File::open(&zip).unwrap()).unwrap();
        let other = dir.join("autre.zip");
        let mut out = zip::ZipWriter::new(fs::File::create(&other).unwrap());
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for i in 0..archive.len() {
            let mut f = archive.by_index(i).unwrap();
            let name = f.name().unwrap().into_owned();
            let mut text = String::new();
            std::io::Read::read_to_string(&mut f, &mut text).unwrap();
            out.start_file(name.clone(), opts).unwrap();
            out.write_all(if name == "version.txt" { b"0.2.9" } else { text.as_bytes() }).unwrap();
        }
        out.finish().unwrap();
        fs::rename(&other, &zip).unwrap();
        bench.sign("0.2.6", &zip);
        let mut sys = Fake::default();
        let e = bench.apply(&mut sys, &zip, "0.2.6").unwrap_err().to_string();
        assert!(e.contains("0.2.9"), "{e}");
        assert!(sys.calls.is_empty());
    }

    #[test]
    fn rollback_on_request_brings_the_previous_version_back() {
        let bench = Bench::new("back");
        assert!(rollback(&bench.layout, &mut Fake::default()).is_err());
        let zip = bench.package("0.2.6", &[]);
        bench.apply(&mut Fake::default(), &zip, "0.2.6").unwrap();
        // Réglage de Kyber changé après la mise à jour : il reste.
        fs::write(bench.layout.install.join("kyber/kyber_config.toml"), "[kycontroller]\nport = 31000\n").unwrap();

        let mut sys = Fake::default();
        assert_eq!(rollback(&bench.layout, &mut sys).unwrap(), "0.2.5");
        assert_eq!(sys.calls, ["stop_tray", "stop_server", "stop_console", "rights", "start", "health 127.0.0.1:9555 0.2.5"]);
        assert_eq!(bench.read("kyber/kyavserver.exe"), "kyavserver 0.2.5");
        assert_eq!(bench.read("admin/kyber-admin.exe"), "kyber-admin 0.2.5");
        assert_eq!(bench.read("kyber/kyber_config.toml"), "[kycontroller]\nport = 31000\n");
        assert_eq!(bench.read("kyber/log/kyber.log"), "ancien journal");
        assert!(!bench.layout.has_previous());
        assert!(!bench.layout.with_suffix("kyber", "bad").exists());
        let record: Value = serde_json::from_str(&bench.read("kybernow.json")).unwrap();
        assert_eq!(record["version"], "0.2.5");
        assert_eq!(sys.registered.as_deref(), Some("0.2.5"));
    }

    #[test]
    fn damaged_kyber_settings_are_not_carried_back_and_backups_are_made() {
        let bench = Bench::new("back-zeros");
        let zip = bench.package("0.2.6", &[]);
        bench.apply(&mut Fake::default(), &zip, "0.2.6").unwrap();
        // Sauvegarde faite avant la mise à jour, avec les bons réglages.
        let backups = bench.layout.data.join("backups");
        let saved: Vec<String> = fs::read_dir(&backups)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .map(|p| fs::read_to_string(p).unwrap())
            .collect();
        assert_eq!(saved, ["[kycontroller]\nport = 30000\n"]);
        // Le 03/11 : un gel juste après la mise à jour remplit les réglages de zéros.
        fs::write(bench.layout.install.join("kyber/kyber_config.toml"), vec![0u8; 18_329]).unwrap();
        assert_eq!(rollback(&bench.layout, &mut Fake::default()).unwrap(), "0.2.5");
        // Ceux de .prev restent ; le fichier abîmé n'est ni recopié ni sauvegardé.
        assert_eq!(bench.read("kyber/kyber_config.toml"), "[kycontroller]\nport = 30000\n");
        let toml_backups = fs::read_dir(&backups).unwrap().filter(|e| e.as_ref().unwrap().path().extension().is_some_and(|x| x == "toml")).count();
        assert_eq!(toml_backups, 1);
        let log = fs::read_to_string(bench.layout.updates().join("0.2.5").join("update.log")).unwrap();
        assert!(log.contains("illisibles"), "{log}");
        assert!(log.contains("pas sauvegardé"), "{log}");
    }

    #[test]
    fn failed_rollback_keeps_the_running_version() {
        let bench = Bench::new("back-fail");
        let zip = bench.package("0.2.6", &[]);
        bench.apply(&mut Fake::default(), &zip, "0.2.6").unwrap();
        let mut sys = Fake { unhealthy: vec!["0.2.5".into()], ..Fake::default() };
        assert!(rollback(&bench.layout, &mut sys).is_err());
        assert_eq!(bench.read("admin/kyber-admin.exe"), "kyber-admin 0.2.6");
        assert_eq!(bench.read("admin.prev/kyber-admin.exe"), "kyber-admin 0.2.5");
        assert!(bench.layout.has_previous());
        assert_eq!(bench.result()["rolled_back"], true);
    }

    #[test]
    fn only_the_two_newest_downloads_are_kept() {
        let bench = Bench::new("prune");
        for v in ["0.2.3", "0.2.4", "0.2.10", "0.2.9"] {
            fs::create_dir_all(bench.layout.updates().join(v)).unwrap();
        }
        prune_updates(&bench.layout, "0.2.3");
        let mut left: Vec<String> = fs::read_dir(bench.layout.updates()).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left, ["0.2.10", "0.2.3", "0.2.9"]);
    }

    /// Coupure de courant après chacun des six renommages de la bascule : au
    /// démarrage, la console qui tourne (l'ancienne, ou la nouvelle si son
    /// dossier a déjà basculé) remet tout dans une seule version, et le
    /// marqueur disparaît. Après le 3ᵉ, `admin\` n'existe pas : c'est
    /// l'installateur qui reprend (essai de `server/installer`).
    #[test]
    fn interrupted_switch_is_finished_or_undone_at_start() {
        for cut in 0..=6 {
            if cut == 3 {
                continue;
            }
            let bench = Bench::new(&format!("cut-{cut}"));
            let staged = bench.layout.staging().join("0.2.6");
            for part in PARTS {
                let exe = match part {
                    "kyber" => "kyavserver.exe",
                    "admin" => "kyber-admin.exe",
                    _ => "kybernow-tray.exe",
                };
                let name = if part == "admin" { "kyber-admin" } else if part == "kyber" { "kyavserver" } else { "tray" };
                fs::create_dir_all(staged.join(part)).unwrap();
                fs::write(staged.join(part).join(exe), format!("{name} 0.2.6")).unwrap();
            }
            let plan: Vec<(String, PathBuf)> = PARTS.iter().map(|p| (p.to_string(), staged.join(p))).collect();
            write_marker(&bench.layout, "0.2.6", "prev", plan.clone()).unwrap();
            let mut steps = 0;
            'switch: for (part, incoming) in &plan {
                for (from, to) in [(bench.layout.part(part), bench.layout.with_suffix(part, "prev")), (incoming.clone(), bench.layout.part(part))] {
                    if steps == cut {
                        break 'switch;
                    }
                    fs::rename(from, to).unwrap();
                    steps += 1;
                }
            }
            let running = if cut >= 4 { "0.2.6" } else { "0.2.5" };
            let r = recover(&bench.layout, running).expect("marqueur trouvé");
            assert!(r.failed.is_empty(), "coupure {cut} : {:?}", r.failed);
            assert_eq!(r.forward, cut >= 4, "coupure {cut}");
            let expected = running;
            assert_eq!(bench.read("kyber/kyavserver.exe"), format!("kyavserver {expected}"), "coupure {cut}");
            assert_eq!(bench.read("admin/kyber-admin.exe"), format!("kyber-admin {expected}"), "coupure {cut}");
            assert_eq!(bench.read("tray/kybernow-tray.exe"), format!("tray {expected}"), "coupure {cut}");
            // Réglages et journaux de Kyber toujours dans le dossier en place.
            if cut < 4 {
                assert_eq!(bench.read("kyber/kyber_config.toml"), "[kycontroller]\nport = 30000\n", "coupure {cut}");
            }
            assert_eq!(bench.read("kyber/log/kyber.log"), "ancien journal", "coupure {cut}");
            assert!(read_marker(&bench.layout).is_none(), "coupure {cut}");
            let result = bench.result();
            assert_eq!(result["ok"], cut >= 4, "coupure {cut}");
            assert_eq!(result["rolled_back"].as_bool().unwrap_or(false), cut < 4, "coupure {cut}");
            // Sans marqueur, rien à faire.
            assert!(recover(&bench.layout, running).is_none());
            let _ = fs::remove_dir_all(&bench.root);
        }
    }

    #[test]
    fn a_full_update_leaves_no_marker_and_a_failed_one_neither() {
        let bench = Bench::new("marker");
        let zip = bench.package("0.2.6", &[]);
        let mut sys = Fake { unhealthy: vec!["0.2.6".into()], ..Fake::default() };
        assert!(bench.apply(&mut sys, &zip, "0.2.6").is_err());
        assert!(read_marker(&bench.layout).is_none());
        let zip = bench.package("0.2.6", &[]);
        bench.apply(&mut Fake::default(), &zip, "0.2.6").unwrap();
        assert!(read_marker(&bench.layout).is_none());
        // Restes de .staging effacés hors installation.
        fs::create_dir_all(bench.layout.staging().join("0.2.7/paquet")).unwrap();
        fs::write(bench.layout.staging().join(APPLICATOR), "copie").unwrap();
        // Tout juste écrits : gardés (un applicateur peut encore en avoir besoin).
        purge_staging(&bench.layout);
        assert_eq!(fs::read_dir(bench.layout.staging()).unwrap().count(), 2);
        purge_staging_older_than(&bench.layout, Duration::ZERO);
        assert_eq!(fs::read_dir(bench.layout.staging()).unwrap().count(), 0);
    }

    /// `update.ps1` garde sa copie des listes de `windows_common` : elles
    /// doivent rester les mêmes (c'est leur écart qui avait laissé micro et
    /// caméra tourner pendant les mises à jour).
    #[test]
    fn update_ps1_lists_match_the_shared_ones() {
        use crate::update::windows_common::{KYBER_PROCESSES, RECOVERY_ACTIONS, RECOVERY_RESET, SERVICE_SDDL, SWITCH_MARKER, UPDATE_MUTEX};
        let script = include_str!("../../../installer/update.ps1");
        let value = |name: &str| -> String {
            let line = script.lines().find(|l| l.trim_start().starts_with(&format!("${name} ="))).unwrap_or_else(|| panic!("${name} absent de update.ps1"));
            line.split_once('=').unwrap().1.trim().to_string()
        };
        let mut listed: Vec<String> = value("kyberProcesses").split(',').map(|p| p.trim().trim_matches('\'').to_string()).collect();
        listed.sort();
        let mut expected: Vec<String> = KYBER_PROCESSES.iter().map(|p| p.trim_end_matches(".exe").to_string()).chain(["kyber-admin".to_string()]).collect();
        expected.sort();
        assert_eq!(listed, expected);
        assert_eq!(value("sddl").trim_matches('\''), SERVICE_SDDL);
        assert_eq!(value("recoveryReset").trim_matches('\''), RECOVERY_RESET);
        assert_eq!(value("recoveryActions").trim_matches('\''), RECOVERY_ACTIONS);
        assert!(script.contains(&format!("Test-Console $port {}", HEALTH_TIMEOUT.as_secs())));
        assert!(script.contains(&format!("'{UPDATE_MUTEX}'")));
        assert!(script.contains(&format!("'{SWITCH_MARKER}'")));
    }

    /// Le marqueur écrit par `update.ps1` se lit comme celui de l'applicateur.
    #[test]
    fn marker_written_by_update_ps1_is_read() {
        let json = r#"{"version":"0.12.0","old_suffix":"prev","parts":[["kyber","C:\\Program Files\\KyberNow\\kyber.new"],["admin","C:\\Program Files\\KyberNow\\admin.new"]]}"#;
        let m: Marker = serde_json::from_str(json).unwrap();
        assert_eq!(m.parts[1].0, "admin");
        assert_eq!(m.parts[1].1, PathBuf::from(r"C:\Program Files\KyberNow\admin.new"));
    }
}
