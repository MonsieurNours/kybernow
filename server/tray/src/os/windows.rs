//! Windows : services (`services.rs`), démarrage (`startup.rs`), messages.

use std::path::Path;
use std::ptr::{null, null_mut};
use std::time::Duration;

use anyhow::Result;
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows_sys::Win32::Graphics::Gdi::{COLOR_WINDOW, GetSysColor};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO, MessageBoxW, SPI_GETHIGHCONTRAST, SW_SHOWNORMAL, SystemParametersInfoW,
};

use crate::services::{self, ADMIN, KYBER};
use crate::status::State;
use crate::{TITLE, password, startup, wide};

pub use super::pictures::with_pictures;
pub use super::toast::{Toasts, knock, prepare};
pub use crate::services::{restart_server, start_server, stop_server};

pub const NAME: &str = "windows";

/// Message d'erreur, depuis n'importe quel fil.
pub fn alert(text: &str) {
    let (text, title) = (wide(text), wide(TITLE));
    unsafe { MessageBoxW(null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONWARNING | MB_SETFOREGROUND | MB_TOPMOST) };
}

/// Une confirmation sans panneau (WebView2 absent).
pub fn confirm(text: &str) -> bool {
    let (text, title) = (wide(text), wide(TITLE));
    unsafe { MessageBoxW(null_mut(), text.as_ptr(), title.as_ptr(), MB_YESNO | MB_ICONWARNING | MB_SETFOREGROUND) == IDYES }
}

/// Une adresse, un dossier ou une vidéo, avec ce qui s'en occupe d'habitude.
pub fn open(target: &str) {
    let (verb, target) = (wide("open"), wide(target));
    unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), target.as_ptr(), null(), null(), SW_SHOWNORMAL) };
}

pub fn open_file(path: &Path) {
    open(&path.display().to_string());
}

/// Kyber, Admin, et si la Station démarre avec l'ordinateur.
pub fn services() -> (State, State, Option<bool>) {
    (services::state(KYBER), services::state(ADMIN), startup::enabled())
}

pub fn start_admin() -> Result<()> {
    services::start(ADMIN)?;
    services::wait(ADMIN, State::Running, Duration::from_secs(30))?;
    std::thread::sleep(Duration::from_secs(1));
    Ok(())
}

pub fn set_startup(on: bool) -> Result<()> {
    // Une invite UAC refusée n'est pas une erreur : rien n'a changé.
    startup::set(on).map(|_| ())
}

/// Le code d'initialisation, ou rien si l'invite UAC est refusée.
pub fn reset_password() -> Result<Option<String>> {
    password::reset()
}

/// Secondes entre l'heure universelle et celle de l'ordinateur.
pub fn utc_offset() -> i64 {
    unsafe {
        let mut zone: TIME_ZONE_INFORMATION = std::mem::zeroed();
        // 2 : heure d'été en cours.
        let extra = if GetTimeZoneInformation(&mut zone) == 2 { zone.DaylightBias } else { zone.StandardBias };
        -60 * i64::from(zone.Bias + extra)
    }
}

/// Une seule icône par session.
pub fn single_instance() -> bool {
    let name = wide(r"Local\KyberNow.Tray");
    let mutex = unsafe { CreateMutexW(null(), 1, name.as_ptr()) };
    mutex.is_null() || unsafe { GetLastError() } != ERROR_ALREADY_EXISTS
}

/// Les pixels d'une petite icône à l'échelle de la barre des tâches. La sienne,
/// pas celle de ce programme : Windows la fige à son lancement.
pub fn icon_size() -> u32 {
    use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, SM_CXSMICON};
    let class = crate::wide("Shell_TrayWnd");
    let pixels = unsafe {
        let bar = FindWindowW(class.as_ptr(), std::ptr::null());
        // Sans barre (l'Explorateur redémarre) : zéro, donc l'échelle de 100 %.
        GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForWindow(bar).max(96))
    };
    (pixels.max(16) as u32).min(64)
}

/// La barre des tâches est-elle claire ? En contrastes élevés, d'après sa couleur.
pub fn light_bar() -> bool {
    unsafe {
        let mut contrast: HIGHCONTRASTW = std::mem::zeroed();
        contrast.cbSize = size_of::<HIGHCONTRASTW>() as u32;
        if SystemParametersInfoW(SPI_GETHIGHCONTRAST, contrast.cbSize, (&mut contrast as *mut HIGHCONTRASTW).cast(), 0) != 0 && contrast.dwFlags & HCF_HIGHCONTRASTON != 0 {
            let c = GetSysColor(COLOR_WINDOW);
            return (c & 0xFF) * 3 + ((c >> 8) & 0xFF) * 6 + ((c >> 16) & 0xFF) > 1280;
        }
        let (key, name) = (wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), wide("SystemUsesLightTheme"));
        let (mut value, mut len) = (0u32, 4u32);
        RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_DWORD, null_mut(), (&mut value as *mut u32).cast(), &mut len) == 0 && value != 0
    }
}

/// Dossier de l'icône dans le profil (avis déjà montrés, vue web).
pub fn profile() -> std::path::PathBuf {
    std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, std::path::PathBuf::from).join("KyberNow")
}

/// Nul : la page suit le thème des apps de Windows d'elle-même.
pub fn theme() -> Option<&'static str> {
    None
}
