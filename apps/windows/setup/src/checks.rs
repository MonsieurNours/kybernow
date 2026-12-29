//! Ce que l'installateur regarde avant d'installer (rien n'est modifié) :
//! Windows, processeur, carte graphique, écran, réseau, WebView2, et une
//! éventuelle version déjà installée.

use std::path::Path;

use windows_sys::Win32::System::Registry::HKEY_LOCAL_MACHINE;

use crate::events::{CheckStatus, Emit, Event};
use crate::i18n::{Lang, lang, tr};
use crate::payload::Arch;
use crate::{sys, webview2};

fn t(l: Lang, key: &str) -> String {
    tr(l, key, &[])
}

/// Windows 10 22H2 : la plus ancienne version prise en charge.
const MIN_BUILD: u32 = 19045;
const DISPLAY_CLASS: &str = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";

pub fn run(emit: &Emit, setup: &Path) {
    let l = lang();
    // À l'écran dans la langue de Windows ; au journal, en français.
    let check = |id: &str, f: &dyn Fn(Lang) -> Seen| {
        emit(Event::Check { id: id.into(), status: CheckStatus::Running, value: String::new(), note: String::new() });
        let seen = f(l);
        let fr = if l == Lang::Fr { seen.clone() } else { f(Lang::Fr) };
        sys::log(&format!("analyse {id} : {} {}", fr.value, fr.note));
        emit(Event::Check { id: id.into(), status: if seen.note.is_empty() { CheckStatus::Ok } else { CheckStatus::Warn }, value: seen.value, note: seen.note });
    };
    let arch = sys::native_arch();
    check("windows", &windows);
    check("arch", &|l| Seen::ok(t(l, if arch == Arch::Arm64 { "checks.arch.arm64" } else { "checks.arch.x64" })));
    check("gpu", &gpu);
    check("display", &display);
    check("network", &network);
    check("webview", &|l| Seen::ok(t(l, if webview2::version().is_some() { "checks.webview.there" } else { "checks.webview.missing" })));

    let existing = sys::installed_version();
    let dir = sys::install_dir();
    // La nouvelle version se pose à côté de l'ancienne avant de prendre sa place.
    let needed = crate::payload::unpacked(setup, arch).unwrap_or(0) + 40_000_000;
    let (drive, free) = sys::free_space(&dir);
    sys::log(&format!("version installée : {} ; place : {} Mo libres sur {drive}, {} demandés", existing.as_deref().unwrap_or("aucune"), free / 1_000_000, needed / 1_000_000));
    emit(Event::ChecksDone {
        arch,
        login: existing.is_none() || sys::opens_at_login(),
        existing,
        running: sys::app_running(),
        desktop: sys::has_desktop_shortcut(),
        dir: dir.display().to_string(),
        drive,
        free,
        needed,
    });
}

/// Ce qu'une vérification a trouvé ; `note` vide : rien à regarder.
#[derive(Clone)]
struct Seen {
    value: String,
    note: String,
}

impl Seen {
    fn ok(value: String) -> Seen {
        Seen { value, note: String::new() }
    }
}

fn windows(l: Lang) -> Seen {
    let key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let build: u32 = sys::reg_get(HKEY_LOCAL_MACHINE, key, "CurrentBuild").and_then(|b| b.parse().ok()).unwrap_or(0);
    let release = sys::reg_get(HKEY_LOCAL_MACHINE, key, "DisplayVersion").unwrap_or_default();
    // ProductName dit « Windows 10 » même sur Windows 11 : le numéro fait foi.
    let name = if build >= 22000 { "Windows 11" } else { "Windows 10" };
    let value = if release.is_empty() { name.to_string() } else { format!("{name} · {release}") };
    let note = if build != 0 && build < MIN_BUILD { tr(l, "checks.windows.old", &[("build", &build)]) } else { String::new() };
    Seen { value, note }
}

/// Cartes graphiques connues de Windows (sans pilote ou de base : décodage par le processeur).
fn gpu(l: Lang) -> Seen {
    let mut names: Vec<String> = sys::reg_subkeys(HKEY_LOCAL_MACHINE, DISPLAY_CLASS)
        .into_iter()
        .filter(|k| k.len() == 4 && k.chars().all(|c| c.is_ascii_digit()))
        .filter_map(|k| sys::reg_get(HKEY_LOCAL_MACHINE, &format!(r"{DISPLAY_CLASS}\{k}"), "DriverDesc"))
        .collect();
    names.dedup();
    let basic = |n: &String| n.contains("Microsoft Basic") || n.contains("Microsoft Remote Display");
    match names.iter().find(|n| !basic(n)) {
        Some(first) => Seen::ok(first.clone()),
        None => Seen { value: t(l, "checks.gpu.none"), note: t(l, "checks.gpu.basic") },
    }
}

fn display(l: Lang) -> Seen {
    use windows_sys::Win32::Graphics::Gdi::{DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW};
    let mut mode: DEVMODEW = unsafe { std::mem::zeroed() };
    mode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    if unsafe { EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, &mut mode) } == 0 {
        return Seen::ok(t(l, "checks.display.unknown"));
    }
    Seen::ok(format!("{} × {} · {} Hz", mode.dmPelsWidth, mode.dmPelsHeight, mode.dmDisplayFrequency))
}

fn network(l: Lang) -> Seen {
    // Rien ne part : Windows dit seulement s'il a un chemin.
    let there = std::net::UdpSocket::bind("0.0.0.0:0").is_ok_and(|s| s.connect("192.0.2.1:9").is_ok());
    if there { Seen::ok(t(l, "checks.network.there")) } else { Seen { value: t(l, "checks.network.none"), note: t(l, "checks.network.note") } }
}
