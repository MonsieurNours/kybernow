//! `KyberNow-Station-Setup.exe` : lanceur de l'installation.
//!
//! Il porte le contenu à installer (accolé à la fin du fichier), dépose
//! l'interface et `WebView2Loader.dll` dans `C:\Program Files\KyberNow\.setup`,
//! puis lance l'interface. Avec `--uninstall`, il désinstalle KyberNow Station.
//! Avec `/quiet [/enroll=<jeton>] [/relay=<adresse>]`, il installe sans écran
//! (et sans WebView2), puis enrôle la Station (`kybernow::quiet`).
//! Avec `/resume`, il reprend une installation qu'un redémarrage a coupée
//! (`kybernow::resume`).
//!
//! Pas dans `%TEMP%` : l'interface y tournerait avec le jeton administrateur
//! depuis un dossier où tout programme de l'utilisateur peut écrire, et
//! charger une DLL déposée à côté d'elle (contournement de l'UAC). Sous
//! Program Files, seuls les administrateurs écrivent.
//!
//! Le dossier de données de WebView2 (profil, cache), lui, est ailleurs : voir
//! `kybernow::webview_data`.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::path::PathBuf;

use kybernow::i18n::t;

const UI_EXE: &[u8] = include_bytes!(env!("KYBERNOW_UI_EXE"));
const WEBVIEW2_LOADER: &[u8] = include_bytes!(env!("KYBERNOW_WEBVIEW2_LOADER"));

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // Tenu jusqu'à la fin du programme.
    let quiet = kybernow::quiet::parse_args(&args).is_some();
    let Some(_alone) = kybernow::alone::alone(|| !quiet && kybernow::alone::show(&[t("ui.windowTitle", &[]), t("uninstall.title", &[])])) else {
        if quiet {
            std::process::exit(kybernow::quiet::EXIT_BUSY);
        }
        if !kybernow::alone::show(&[t("ui.windowTitle", &[]), t("uninstall.title", &[])]) {
            message(kybernow::DISPLAY_NAME, &t("setup.alreadyRunning", &[]), false);
        }
        return;
    };
    if args.iter().any(|a| a == "--uninstall") {
        uninstall(&args);
        return;
    }
    if let Some(quiet) = kybernow::quiet::parse_args(&args) {
        let code = match std::env::current_exe() {
            Ok(exe) if kybernow::payload::read_footer(&exe).is_ok() => kybernow::quiet::run_windows(&quiet, &exe),
            _ => kybernow::quiet::EXIT_INSTALL_FAILED,
        };
        std::process::exit(code);
    }
    if let Err(e) = launch(kybernow::resume::asked(&args)) {
        message(kybernow::DISPLAY_NAME, &t("setup.startFailed", &[("error", &format!("{e:#}"))]), false);
    }
}

fn launch(resume: bool) -> anyhow::Result<()> {
    let exe = std::env::current_exe()?;
    if kybernow::payload::read_footer(&exe).is_err() {
        anyhow::bail!(t("setup.notAPayload", &[]));
    }
    if !webview2_installed() {
        message(kybernow::DISPLAY_NAME, &t("setup.webview2Missing", &[]), false);
        kybernow::sys::open_url("https://go.microsoft.com/fwlink/p/?LinkId=2124703");
        return Ok(());
    }
    let mut args = vec!["--payload".into(), exe.into_os_string()];
    if resume {
        args.push("--resume".into());
    }
    window(&args).map(|_| ())
}

/// Dépose l'interface dans le dossier d'installation, la lance et l'attend.
fn window(args: &[std::ffi::OsString]) -> anyhow::Result<Option<i32>> {
    let tmp: PathBuf = kybernow::sys::install_dir().join(".setup");
    // Reste d'une installation interrompue : effacé, jamais réutilisé.
    if std::fs::symlink_metadata(&tmp).is_ok() {
        std::fs::remove_dir_all(&tmp).or_else(|_| std::fs::remove_file(&tmp))?;
    }
    std::fs::create_dir_all(&tmp)?;
    let ui = tmp.join("kybernow-ui.exe");
    std::fs::write(&ui, UI_EXE)?;
    std::fs::write(tmp.join("WebView2Loader.dll"), WEBVIEW2_LOADER)?;

    let webview_data = kybernow::webview_data::create();
    let status = std::process::Command::new(&ui).args(args).arg("--webview-data").arg(&webview_data).status();

    // WebView2 relâche ses fichiers un peu après la fermeture de l'interface.
    for dir in [&tmp, &webview_data] {
        for _ in 0..10 {
            if std::fs::remove_dir_all(dir).is_ok() || !dir.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
    }
    Ok(status?.code())
}

/// `uninstall.exe --uninstall` : la fenêtre de la Station, ou les boîtes de
/// Windows si WebView2 manque. Avec `/quiet`, sans écran : les réglages sont
/// gardés, sauf avec `/purge`.
fn uninstall(args: &[String]) {
    /// `EXIT_REMOVED` de l'interface.
    const REMOVED: i32 = 10;
    let asked = |name: &str| args.iter().any(|a| a.eq_ignore_ascii_case(name));
    if asked("/quiet") {
        // En échec (réglages pas gardés), la Station reste entière.
        if kybernow::uninstall::run_uninstall(!asked("/purge")).is_err() {
            std::process::exit(1);
        }
        kybernow::uninstall::schedule_removal();
        std::process::exit(0);
    }
    if webview2_installed() && !UI_EXE.is_empty() {
        match window(&["--uninstall".into()]) {
            Ok(Some(REMOVED)) => return kybernow::uninstall::schedule_removal(),
            Ok(Some(0)) => return,
            // La fenêtre n'a pas pu s'ouvrir : les boîtes de Windows prennent le relais.
            _ => {}
        }
    }
    let title = t("uninstall.title", &[]);
    if !message(&title, &t("uninstall.confirm", &[]), true) {
        return;
    }
    let keep_data = message(&title, &t("uninstall.keepData", &[]), true);
    let done = match kybernow::uninstall::run_uninstall(keep_data) {
        Ok(()) if keep_data => t("uninstall.doneKept", &[]),
        Ok(()) => t("uninstall.done", &[]),
        Err(e) => {
            message(kybernow::DISPLAY_NAME, &t("uninstall.failed", &[("error", &format!("{e:#}"))]), false);
            return;
        }
    };
    message(kybernow::DISPLAY_NAME, &done, false);
    // Après la boîte : le dossier est effacé une fois ce programme fermé.
    kybernow::uninstall::schedule_removal();
}

fn webview2_installed() -> bool {
    if !cfg!(windows) {
        return true;
    }
    const KEY: &str = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    [
        format!(r"HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{KEY}"),
        format!(r"HKLM\SOFTWARE\Microsoft\EdgeUpdate\Clients\{KEY}"),
        format!(r"HKCU\SOFTWARE\Microsoft\EdgeUpdate\Clients\{KEY}"),
    ]
    .iter()
    .any(|k| {
        kybernow::sys::run("reg", &["query", k, "/v", "pv"]).is_ok_and(|o| {
            o.status.success() && !String::from_utf8_lossy(&o.stdout).contains("0.0.0.0")
        })
    })
}

/// Boîte de dialogue Windows. Avec `ask`, renvoie `true` si l'utilisateur accepte.
#[cfg(windows)]
fn message(title: &str, text: &str, ask: bool) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_YESNO, MessageBoxW};
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (t, m) = (wide(title), wide(text));
    let flags = if ask { MB_YESNO | MB_ICONQUESTION } else { MB_OK | MB_ICONINFORMATION };
    unsafe { MessageBoxW(std::ptr::null_mut(), m.as_ptr(), t.as_ptr(), flags) == IDYES }
}

#[cfg(not(windows))]
fn message(title: &str, text: &str, ask: bool) -> bool {
    println!("[{title}] {text}");
    ask
}
