//! Linux : services systemd de l'utilisateur, icône AppIndicator, messages,
//! notifications (docs/station-linux.md).
//!
//! Lancée par `kybernow-tray.service` avec la session graphique ; Kyber et
//! Admin sont pilotés par `systemctl --user`, sans droits particuliers.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use tray_icon::TrayIcon;

use crate::app::UserEvent;
use crate::icons::{self, Look};
use crate::status::State;
use crate::i18n::t;
use crate::{TITLE, console};

pub const NAME: &str = "linux";
/// Services systemd de l'utilisateur (`server/linux/packaging`).
pub const KYBER: &str = "kybernow-kyber.service";
pub const ADMIN: &str = "kybernow-admin.service";
const SESSION: &str = "graphical-session.target";
/// Admin installé par le paquet.
const ADMIN_EXE: &str = "/usr/lib/kybernow-station/bin/kyber-admin";

/// Dossier de la Station de cet utilisateur, au même endroit que les services
/// (`server/linux/packaging/*.service`), quel que soit `XDG_DATA_HOME`.
pub fn station_dir() -> Option<PathBuf> {
    Some(station_in(std::env::var_os("HOME")?))
}

fn station_in(home: impl Into<PathBuf>) -> PathBuf {
    home.into().join(".local/share/kybernow/station")
}

/// L'accès n'est pas encore choisi (`premier-lancement`, laissé par
/// `kybernow-station-setup`) : la fenêtre du premier lancement, à côté de ce
/// programme, prend la place du panneau. Faux s'il n'y a rien à choisir.
pub fn first_launch() -> bool {
    let Some(ui) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("kybernow-ui"))) else { return false };
    let never = station_dir().is_some_and(|d| !d.join("kybernow.json").exists());
    let waiting = station_dir().is_some_and(|d| d.join("premier-lancement").exists());
    (waiting || never) && ui.is_file() && Command::new(ui).spawn().is_ok()
}

/// La taille et la couleur d'une icône symbolique sont l'affaire du bureau.
pub fn icon_size() -> u32 {
    0
}

pub fn light_bar() -> bool {
    false
}

// ---------------------------------------------------------------------------
// Services (systemctl --user)

fn systemctl(args: &[&str]) -> std::io::Result<std::process::Output> {
    Command::new("systemctl").arg("--user").args(args).output()
}

/// `LoadState` puis `ActiveState`, tels que les donne `systemctl show --value`.
pub fn parse_state(load: &str, active: &str) -> State {
    match (load.trim(), active.trim()) {
        ("not-found", _) => State::Missing,
        (_, "active" | "reloading") => State::Running,
        (_, "inactive" | "failed") => State::Stopped,
        (_, "activating") => State::Starting,
        (_, "deactivating") => State::Stopping,
        _ => State::Unknown,
    }
}

pub fn state(unit: &str) -> State {
    let Ok(out) = systemctl(&["show", "--property=LoadState,ActiveState", "--value", unit]) else { return State::Unknown };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut lines = text.lines();
    parse_state(lines.next().unwrap_or(""), lines.next().unwrap_or(""))
}

/// Kyber, Admin, et si la Station démarre avec la session : un seul programme
/// lancé pour les trois, à chaque relevé.
pub fn services() -> (State, State, Option<bool>) {
    let Ok(out) = systemctl(&["show", "--property=LoadState,ActiveState,Wants", KYBER, ADMIN, SESSION]) else { return (State::Unknown, State::Unknown, None) };
    parse_services(&String::from_utf8_lossy(&out.stdout))
}

/// Trois paragraphes, un par unité, dans l'ordre demandé.
fn parse_services(text: &str) -> (State, State, Option<bool>) {
    let units: Vec<&str> = text.split("\n\n").collect();
    let value = |i: usize, key: &str| units.get(i).and_then(|u| u.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('='))).unwrap_or("");
    let state = |i| parse_state(value(i, "LoadState"), value(i, "ActiveState"));
    let wants = value(2, "Wants");
    let startup = (!wants.is_empty()).then(|| [KYBER, ADMIN].iter().all(|u| wants.split_whitespace().any(|w| w == *u)));
    (state(0), state(1), startup)
}

fn run(start: bool, unit: &str) -> Result<()> {
    let out = systemctl(&[if start { "start" } else { "stop" }, unit])?;
    if !out.status.success() {
        let key = if start { "tray.errors.serviceStartFailed" } else { "tray.errors.serviceStopFailed" };
        bail!(t(key, &[("service", &unit), ("error", &String::from_utf8_lossy(&out.stderr).trim())]));
    }
    Ok(())
}

fn wait(unit: &str, target: State, timeout: Duration) -> Result<()> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        let s = state(unit);
        if s == target {
            return Ok(());
        }
        if target == State::Running && s == State::Stopped {
            bail!(t("tray.errors.serviceStoppedAtStart", &[("service", &unit)]));
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    bail!(t("tray.errors.serviceTimeout", &[("service", &unit), ("seconds", &timeout.as_secs())]))
}

pub fn start_admin() -> Result<()> {
    run(true, ADMIN)?;
    wait(ADMIN, State::Running, Duration::from_secs(30))?;
    std::thread::sleep(Duration::from_secs(1));
    Ok(())
}

/// « Démarrer avec l'ordinateur » : Admin le change (`autostart.rs`), avec le
/// compte de l'utilisateur, le sien aussi.
pub fn set_startup(on: bool) -> Result<()> {
    let port = console::port().ok_or_else(|| anyhow::anyhow!(t("tray.consolePortMissingShort", &[])))?;
    console::Client::new().ask("POST", port, "/api/local/startup", Some(&json!({ "on": on }))).map(|_| ())
}

/// Démarre Admin (s'il est arrêté) et Kyber, comme sous Windows.
pub fn start_server() -> Result<()> {
    if state(ADMIN) == State::Stopped {
        run(true, ADMIN)?;
    }
    run(true, KYBER)?;
    wait(KYBER, State::Running, Duration::from_secs(30))
}

/// Arrête Kyber ; Admin reste disponible.
pub fn stop_server() -> Result<()> {
    run(false, KYBER)?;
    wait(KYBER, State::Stopped, Duration::from_secs(30))
}

/// « Redémarrer la Station » : demandé à Admin, comme sous Windows (STWIN-45) ;
/// Admin injoignable : systemd relance Kyber puis Admin, comme le ferait Admin.
pub fn restart_server() -> Result<()> {
    let by_admin = match crate::console::port() {
        Some(port) => crate::console::Client::new().station_restart(port)?,
        None => false,
    };
    if by_admin {
        return crate::status::after_restart(&state, ADMIN, KYBER);
    }
    for unit in [KYBER, ADMIN] {
        let out = systemctl(&["restart", unit])?;
        if !out.status.success() {
            bail!(t("tray.errors.serviceStartFailed", &[("service", &unit), ("error", &String::from_utf8_lossy(&out.stderr).trim())]));
        }
    }
    wait(KYBER, State::Running, Duration::from_secs(30))?;
    wait(ADMIN, State::Running, Duration::from_secs(30))
}

/// « Réinitialiser le mot de passe d'Admin » : Admin tourne avec le compte de
/// l'utilisateur, l'icône le fait elle-même, sans droits particuliers.
/// Renvoie le code d'initialisation écrit par Admin à son redémarrage.
pub fn reset_password() -> Result<Option<String>> {
    let data = station_dir().map(|d| d.join("admin")).ok_or_else(|| anyhow::anyhow!("HOME"))?;
    let code_file = data.join("setup-code.txt");
    run(false, ADMIN)?;
    wait(ADMIN, State::Stopped, Duration::from_secs(30))?;
    let status = Command::new(ADMIN_EXE).arg("--data-dir").arg(&data).arg("reset-password").status();
    // Un ancien code ne doit pas être pris pour celui d'Admin qui redémarre.
    let _ = std::fs::remove_file(&code_file);
    run(true, ADMIN)?;
    match status {
        Ok(s) if s.success() => {}
        Ok(s) => bail!(t("tray.errors.resetCommandFailed", &[("status", &s)])),
        Err(e) => bail!(t("tray.errors.resetFailed", &[("error", &e)])),
    }
    wait(ADMIN, State::Running, Duration::from_secs(30))?;
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if let Some(code) = console::read_code(&code_file) {
            return Ok(Some(code));
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    bail!(t("tray.linux.noSetupCode", &[("path", &code_file.display())]))
}

// ---------------------------------------------------------------------------
// Boîtes de dialogue : zenity (GNOME), kdialog (KDE), sinon une notification.

fn has(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(program).is_file()))
}

pub fn alert(text: &str) {
    let shown = if has("kdialog") && std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.contains("KDE")) {
        Command::new("kdialog").args(["--title", TITLE, "--sorry", text]).status().is_ok()
    } else if has("zenity") {
        Command::new("zenity").args(["--warning", "--title", TITLE, "--no-wrap", "--text", text]).status().is_ok()
    } else if has("notify-send") {
        Command::new("notify-send").args(["--app-name", TITLE, TITLE, text]).status().is_ok()
    } else {
        false
    };
    if !shown {
        eprintln!("{text}");
    }
}

/// Oui ou non ; sans boîte de dialogue possible, oui (le clic dans le menu vaut accord).
pub fn confirm(text: &str) -> bool {
    if has("kdialog") && std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.contains("KDE")) {
        return Command::new("kdialog").args(["--title", TITLE, "--warningyesno", text]).status().is_ok_and(|s| s.success());
    }
    if has("zenity") {
        return Command::new("zenity").args(["--question", "--title", TITLE, "--no-wrap", "--text", text]).status().is_ok_and(|s| s.success());
    }
    true
}

/// Une adresse, un dossier ou une vidéo, avec ce qui s'en occupe d'habitude.
pub fn open(target: &str) {
    match Command::new("xdg-open").arg(target).spawn() {
        // Attendu à part : sans cela, il resterait un processus mort.
        Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
        Err(e) => alert(&format!("xdg-open : {e}")),
    }
}

pub fn open_file(path: &Path) {
    open(&path.display().to_string());
}

/// Pas d'images des écrans : le compositeur ne les donne pas à l'icône.
pub fn with_pictures(displays: Value) -> Value {
    displays
}

/// Secondes entre l'heure universelle et celle de l'ordinateur.
pub fn utc_offset() -> i64 {
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut local: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut local);
        local.tm_gmtoff
    }
}

/// Clair ou sombre, d'après le réglage du bureau ; nul : la page suit GTK.
pub fn theme() -> Option<&'static str> {
    let out = Command::new("gsettings").args(["get", "org.gnome.desktop.interface", "color-scheme"]).output().ok().filter(|o| o.status.success())?;
    let text = String::from_utf8_lossy(&out.stdout);
    if text.contains("dark") {
        return Some("dark");
    }
    // KDE ne tient pas ce réglage : le nom du thème GTK dit la suite.
    let gtk = Command::new("gsettings").args(["get", "org.gnome.desktop.interface", "gtk-theme"]).output().ok()?;
    Some(if String::from_utf8_lossy(&gtk.stdout).to_lowercase().contains("dark") { "dark" } else { "light" })
}

/// Dossier de l'icône : avis déjà montrés, vue web.
pub fn profile() -> PathBuf {
    let cache = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    cache.or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache"))).unwrap_or_else(std::env::temp_dir).join("kybernow/icone")
}

// ---------------------------------------------------------------------------
// Une seule icône, et ce qu'on demande à celle qui est là

fn socket() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|d| PathBuf::from(d).join("kybernow-tray.sock"))
}

/// Un verrou dans le dossier d'exécution, tenu tant que l'icône vit.
pub fn single_instance() -> bool {
    static LOCK: OnceLock<std::fs::File> = OnceLock::new();
    let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from) else { return true };
    let Ok(file) = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join("kybernow-tray.lock")) else { return true };
    use std::os::fd::AsRawFd;
    let ours = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0;
    let _ = LOCK.set(file);
    ours
}

/// Les pages que le lanceur du bureau sait ouvrir (`--share`, `--lend`, `--admin`).
fn wanted(arg: Option<&str>) -> Value {
    match arg {
        Some("--share") => json!({ "page": "share" }),
        Some("--lend") => json!({ "page": "lend" }),
        Some("--admin") => json!({ "cmd": "openAdmin" }),
        _ => json!({ "page": "home" }),
    }
}

/// KyberNow Station lancée une seconde fois : la première ouvre sa fenêtre.
pub fn ask_first(arg: Option<&str>) -> Result<()> {
    if arg == Some(crate::BACKGROUND_ARG) {
        return Ok(());
    }
    let mut stream = UnixStream::connect(socket().context("XDG_RUNTIME_DIR")?)?;
    stream.write_all(wanted(arg).to_string().as_bytes())?;
    Ok(())
}

/// Les demandes des lancements suivants. Le dossier d'exécution n'est ouvert
/// qu'à ce compte.
pub fn listen(send: impl Fn(UserEvent) + Send + 'static) {
    let Some(path) = socket() else { return };
    let _ = std::fs::remove_file(&path);
    let Ok(listener) = UnixListener::bind(&path) else { return };
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
            let mut text = String::new();
            if stream.take(1024).read_to_string(&mut text).is_ok()
                && let Ok(order) = serde_json::from_str(&text)
            {
                send(UserEvent::Order(order));
            }
        }
    });
}

/// La page demandée au premier lancement.
pub fn first_page() -> Value {
    wanted(std::env::args().nth(1).as_deref())
}

// ---------------------------------------------------------------------------
// L'icône

pub fn prepare() {}

/// Le dossier d'icônes où sont celles de la Station : le paquet, ou le dossier
/// de l'utilisateur sur un système immuable. `KYBERNOW_ICONS` pour un essai.
pub fn icon_folder() -> Option<&'static Path> {
    static FOLDER: OnceLock<Option<PathBuf>> = OnceLock::new();
    let find = || {
        let home = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share"));
        let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or(home).map(|d| d.join("icons"));
        let all = [std::env::var_os("KYBERNOW_ICONS").map(PathBuf::from), data, Some("/usr/local/share/icons".into()), Some("/usr/share/icons".into())];
        all.into_iter().flatten().find(|d| d.join("hicolor/24x24/status").join(icons::themed(Look::Idle) + ".svg").is_file())
    };
    FOLDER.get_or_init(find).as_deref()
}

/// Le nom du dessin dans le thème : GNOME et Plasma le recolorent d'eux-mêmes.
/// Le dossier où le chercher est donné à la création (`app::tray`) : changé
/// après, l'extension de GNOME ne le relit pas.
pub fn set_icon(tray: &TrayIcon, look: Look) {
    let name = icons::themed(look);
    with_indicator(tray, |indicator| {
        indicator.set_icon_full(&name, TITLE);
    });
}

pub fn set_title(tray: &TrayIcon, title: &str) {
    with_indicator(tray, |indicator| indicator.set_title(title));
}

fn with_indicator(tray: &TrayIcon, change: impl FnOnce(&mut libappindicator::AppIndicator)) {
    // `tray-icon` ne sait donner à AppIndicator qu'une image : son nom dans le
    // thème se pose sur l'indicateur lui-même. Sur le fil de GTK, comme le reste.
    unsafe {
        let indicator = tray.app_indicator().cast_mut();
        if let Some(indicator) = indicator.as_mut() {
            change(indicator);
        }
    }
}

// ---------------------------------------------------------------------------
// Notifications (org.freedesktop.Notifications, par notify-send)

/// Le son d'une demande, posé par le paquet (`<dossier>/sounds`, à côté de `bin`).
fn knock_file() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.parent()?.join("sounds/knock.wav")).filter(|p| p.is_file())
}

/// Le numéro que le bureau a donné à chaque avis montré, pour le retirer.
type Shown = Arc<Mutex<HashMap<String, String>>>;

pub struct Toasts {
    shown: Shown,
    act: Arc<dyn Fn(Value) + Send + Sync>,
}

impl Toasts {
    pub fn new(act: impl Fn(Value) + Send + Sync + 'static) -> Self {
        Toasts { shown: Shown::default(), act: Arc::new(act) }
    }

    /// `notify-send` attend qu'on touche un bouton, et rend son nom : un fil
    /// par avis, le temps qu'il est affiché.
    pub fn show(&mut self, notice: &Value) -> bool {
        if !has("notify-send") {
            return false;
        }
        let buttons = notice["buttons"].as_array().cloned().unwrap_or_default();
        let text = |k: &str| notice[k].as_str().unwrap_or_default().to_owned();
        let mut command = Command::new("notify-send");
        command.args(["--app-name", TITLE, "--icon", "fr.leslignesclaires.kybernow.station", "--print-id", "--action=default="]);
        // « Toc toc » pour une demande, sinon rien (docs/sons.md) ; le bureau respecte « Ne pas déranger ».
        match knock_file().filter(|_| notice["knock"] == true) {
            Some(sound) => command.arg(format!("--hint=string:sound-file:{}", sound.display())),
            None => command.arg("--hint=boolean:suppress-sound:true"),
        };
        for (i, b) in buttons.iter().enumerate() {
            command.arg(format!("--action={i}={}", b["text"].as_str().unwrap_or_default()));
        }
        // « -- » : un nom d'appareil peut commencer par un tiret.
        command.arg("--").args([text("title"), text("text")]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        let Ok(mut child) = command.spawn() else { return false };
        let (id, open, act, shown) = (text("id"), notice["open"].clone(), self.act.clone(), self.shown.clone());
        std::thread::spawn(move || {
            let mut lines = BufReader::new(child.stdout.take().expect("sortie")).lines().map_while(Result::ok);
            if let Some(number) = lines.next() {
                shown.lock().unwrap_or_else(PoisonError::into_inner).insert(id.clone(), number);
            }
            if let Some(choice) = lines.next() {
                act(choice.parse::<usize>().ok().and_then(|i| buttons.get(i)).map_or(open, |b| b["cmd"].clone()));
            }
            shown.lock().unwrap_or_else(PoisonError::into_inner).remove(&id);
            let _ = child.wait();
        });
        true
    }

    pub fn hide(&mut self, id: &str) {
        let Some(number) = self.shown.lock().unwrap_or_else(PoisonError::into_inner).remove(id) else { return };
        if number.parse::<u32>().is_err() {
            return;
        }
        let call = ["call", "--session", "--dest", "org.freedesktop.Notifications", "--object-path", "/org/freedesktop/Notifications", "--method", "org.freedesktop.Notifications.CloseNotification"];
        std::thread::spawn(move || Command::new("gdbus").args(call).arg(number).stdout(Stdio::null()).stderr(Stdio::null()).status());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le dossier que les services nomment en toutes lettres : `XDG_DATA_HOME` n'y change rien.
    #[test]
    fn le_dossier_est_celui_des_services() {
        let service = include_str!("../../../linux/packaging/kybernow-admin.service");
        let dir = station_in("%h");
        assert!(service.contains(&format!("--data-dir {}/admin", dir.display())), "{service}");
        let with = station_dir();
        // SAFETY: seul essai de ce programme à toucher cette variable.
        unsafe { std::env::set_var("XDG_DATA_HOME", "/ailleurs") };
        assert_eq!(station_dir(), with);
        unsafe { std::env::remove_var("XDG_DATA_HOME") };
    }

    #[test]
    fn etat_des_unites() {
        assert_eq!(parse_state("loaded", "active"), State::Running);
        assert_eq!(parse_state("loaded", "failed"), State::Stopped);
        assert_eq!(parse_state("loaded", "activating"), State::Starting);
        assert_eq!(parse_state("loaded", "deactivating"), State::Stopping);
        assert_eq!(parse_state("not-found", "inactive"), State::Missing);
        assert_eq!(parse_state("", ""), State::Unknown);
    }

    #[test]
    fn un_seul_releve() {
        let text = |wants: &str| format!("LoadState=loaded\nActiveState=active\nWants=\n\nLoadState=loaded\nActiveState=inactive\n\nWants={wants}\nLoadState=loaded\nActiveState=active\n");
        assert_eq!(parse_services(&text("kybernow-admin.service gnome.service kybernow-kyber.service")), (State::Running, State::Stopped, Some(true)));
        assert_eq!(parse_services(&text("kybernow-admin.service")).2, Some(false));
        assert_eq!(parse_services(""), (State::Unknown, State::Unknown, None));
    }

    #[test]
    fn pages_du_lanceur() {
        assert_eq!(wanted(Some("--share")), json!({ "page": "share" }));
        assert_eq!(wanted(None), json!({ "page": "home" }));
    }
}
