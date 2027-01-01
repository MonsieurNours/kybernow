//! Windows : chemins de l'app, registre de l'utilisateur, processeur, journal.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
    RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteKeyValueW, RegDeleteTreeW, RegEnumKeyExW,
    RegGetValueW, RegOpenKeyExW, RegSetValueExW,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, IsWow64Process2, OpenMutexW};

use crate::payload::Arch;
use crate::space::apart;

/// Dossiers de l'app et de ses données : ceux des installations existantes,
/// à ne pas renommer.
pub const PRODUCT: &str = apart!("KyberNow", "KyberNow essai");
/// Nom affiché (« Applications installées », fenêtres et messages).
pub const DISPLAY_NAME: &str = apart!("KyberNow Link", "KyberNow Link essai");
/// Raccourcis du menu Démarrer et du Bureau (posés par l'app, `--setup-shell`).
const SHORTCUT: &str = apart!("KyberNow Link.lnk", "KyberNow Link essai.lnk");
/// Nom des raccourcis posés par les versions 0.3.1 et avant : retiré à
/// l'installation et à la désinstallation.
const OLD_SHORTCUT: &str = apart!("KyberNow.lnk", "KyberNow essai.lnk");
/// Mutex de l'app ouverte (apps/windows/src/instance.rs).
const APP_MUTEX: &str = apart!(r"Local\KyberNow.App", r"Local\KyberNow.Essai");
/// Tenu pendant l'installation : l'app rouverte entre-temps attend sa fin.
const SETUP_MUTEX: &str = apart!(r"Local\KyberNow.Setup", r"Local\KyberNow.Essai.Setup");
pub const APP_EXE: &str = apart!("kybernow.exe", "KyberNow Link essai.exe");
pub const UNINSTALLER: &str = "uninstall.exe";
pub const UNINSTALL_KEY: &str = apart!(
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\KyberNow",
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\KyberNow essai"
);
/// Identité des notifications (apps/windows/src/shell.rs).
pub const AUMID_KEY: &str = apart!(
    r"Software\Classes\AppUserModelId\LesLignesClaires.KyberNow",
    r"Software\Classes\AppUserModelId\LesLignesClaires.KyberNow.Essai"
);
const SYNCHRONIZE: u32 = 0x0010_0000;
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DETACHED_PROCESS: u32 = 0x0000_0008;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn env_dir(var: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}

/// `%LOCALAPPDATA%\Programs\KyberNow` : par utilisateur, sans droits d'administrateur.
pub fn install_dir() -> PathBuf {
    env_dir("LOCALAPPDATA").join("Programs").join(PRODUCT)
}

/// Données de l'app : ordinateurs et réglages, journaux, profil de WebView2.
pub fn data_dirs() -> [PathBuf; 3] {
    [
        env_dir("APPDATA").join(PRODUCT),
        env_dir("LOCALAPPDATA").join(PRODUCT),
        env_dir("LOCALAPPDATA").join(apart!("fr.leslignesclaires.kybernow", "fr.leslignesclaires.kybernow.essai")),
    ]
}

fn start_menu_dir() -> PathBuf {
    env_dir("APPDATA").join(r"Microsoft\Windows\Start Menu\Programs")
}

/// Menu Démarrer et Bureau.
fn shortcut_dirs() -> impl Iterator<Item = PathBuf> {
    [Some(start_menu_dir()), desktop_dir()].into_iter().flatten()
}

/// Raccourcis du menu Démarrer et du Bureau, sous le nom actuel et l'ancien.
pub fn shortcuts() -> Vec<PathBuf> {
    shortcut_dirs().flat_map(|d| [d.join(SHORTCUT), d.join(OLD_SHORTCUT)]).collect()
}

/// Raccourcis sous l'ancien nom (`KyberNow.lnk`), au menu Démarrer et sur le Bureau.
pub fn old_shortcuts() -> Vec<PathBuf> {
    shortcut_dirs().map(|d| d.join(OLD_SHORTCUT)).collect()
}

/// Raccourcis du Bureau, sous le nom actuel et l'ancien.
pub fn desktop_shortcuts() -> Vec<PathBuf> {
    desktop_dir().map(|d| vec![d.join(SHORTCUT), d.join(OLD_SHORTCUT)]).unwrap_or_default()
}

/// Un raccourci de l'app est-il sur le Bureau (sous l'un ou l'autre nom) ?
/// Le disque de `dir` (« C: ») et sa place libre pour cet utilisateur, en octets.
pub fn free_space(dir: &std::path::Path) -> (String, u64) {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let root: String = dir.to_string_lossy().chars().take(2).collect();
    let mut free = 0u64;
    unsafe { GetDiskFreeSpaceExW(wide(&format!("{root}\\")).as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    (root, free)
}

/// « Ouvrir à l'ouverture de session » est allumé (apps/windows/src/login.rs).
pub fn opens_at_login() -> bool {
    reg_get(windows_sys::Win32::System::Registry::HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Run", DISPLAY_NAME).is_some()
}

pub fn has_desktop_shortcut() -> bool {
    desktop_shortcuts().iter().any(|p| p.exists())
}

/// Le Bureau (il peut être déplacé, dans OneDrive par exemple).
fn desktop_dir() -> Option<PathBuf> {
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_Desktop, SHGetKnownFolderPath};
    unsafe {
        let mut p: *mut u16 = std::ptr::null_mut();
        if SHGetKnownFolderPath(&FOLDERID_Desktop, 0, std::ptr::null_mut(), &mut p) != 0 || p.is_null() {
            return None;
        }
        let len = (0..).take_while(|&i| *p.add(i) != 0).count();
        let dir = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
        CoTaskMemFree(p.cast());
        Some(PathBuf::from(dir))
    }
}

/// Processeur de Windows, même quand cet installateur (x64) tourne émulé sur ARM.
pub fn native_arch() -> Arch {
    const IMAGE_FILE_MACHINE_ARM64: u16 = 0xAA64;
    let (mut process, mut native) = (0u16, 0u16);
    if unsafe { IsWow64Process2(GetCurrentProcess(), &mut process, &mut native) } != 0 && native != 0 {
        return if native == IMAGE_FILE_MACHINE_ARM64 { Arch::Arm64 } else { Arch::X64 };
    }
    // Avant Windows 10 1709 : la variable du système, pas celle du processus.
    match reg_get(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment", "PROCESSOR_ARCHITECTURE") {
        Some(a) if a.eq_ignore_ascii_case("ARM64") => Arch::Arm64,
        _ => Arch::X64,
    }
}

/// Programme de Windows par son chemin complet : `Command::new("cmd")`
/// chercherait d'abord à côté de l'installateur (dans Téléchargements).
pub fn system32(exe: &str) -> String {
    std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("System32")
        .join(exe)
        .display()
        .to_string()
}

/// Signale une installation en cours jusqu'à la fin de ce processus.
pub fn hold_setup_mutex() {
    use windows_sys::Win32::System::Threading::CreateMutexW;
    // Le descripteur reste ouvert : Windows le ferme avec le processus.
    unsafe {
        CreateMutexW(std::ptr::null(), 0, wide(SETUP_MUTEX).as_ptr());
    }
}

/// L'app est-elle ouverte (pour cet utilisateur, dans cette session) ?
pub fn app_running() -> bool {
    unsafe {
        let h = OpenMutexW(SYNCHRONIZE, 0, wide(APP_MUTEX).as_ptr());
        if h.is_null() {
            return false;
        }
        CloseHandle(h);
        true
    }
}

/// Attend que l'app se ferme, puis la ferme si elle est encore là.
pub fn close_app(wait: Duration) -> Result<()> {
    // L'app vit dans l'icône près de l'horloge : on lui demande d'abord de se
    // fermer (`kybernow.exe --quit`, une session en cours se termine
    // proprement). Une version d'avant la 0.5.3 ne connaît pas `--quit`.
    if app_running() {
        let dir = install_dir();
        use std::os::windows::process::CommandExt;
        let asked = Command::new(dir.join(APP_EXE)).arg("--quit").current_dir(&dir).creation_flags(CREATE_NO_WINDOW).spawn();
        if let Err(e) = asked {
            log(&format!("fermeture demandée à l'app : {e}"));
        }
    }
    let started = Instant::now();
    while app_running() && started.elapsed() < wait {
        std::thread::sleep(Duration::from_millis(200));
    }
    if !app_running() {
        return Ok(());
    }
    log("l'app est encore ouverte : fermeture forcée");
    let _ = run(&system32("taskkill.exe"), &["/IM", APP_EXE, "/F"]);
    let started = Instant::now();
    while app_running() && started.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(200));
    }
    if app_running() {
        return Err(crate::i18n::err("errors.appWontClose", &[]));
    }
    // Les fichiers se libèrent un peu après la fin du processus.
    std::thread::sleep(Duration::from_millis(500));
    Ok(())
}

/// Lance une commande sans fenêtre et renvoie sa sortie.
pub fn run(program: &str, args: &[&str]) -> Result<Output> {
    use std::os::windows::process::CommandExt;
    Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .with_context(|| format!("lancement de {program}"))
}

/// Le fichier porte une signature Authenticode valide (chaîne jusqu'à une
/// racine de confiance, sans révocation connue) dont le signataire s'appelle
/// `signer` (« Microsoft Corporation »).
pub fn verify_signature(path: &std::path::Path, signer: &str) -> Result<()> {
    use windows_sys::Win32::Security::Cryptography::{CERT_NAME_SIMPLE_DISPLAY_TYPE, CertGetNameStringW};
    use windows_sys::Win32::Security::WinTrust::{
        WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_FILE_INFO, WTD_CHOICE_FILE, WTD_REVOKE_WHOLECHAIN,
        WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE, WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData,
        WinVerifyTrust,
    };
    let wpath = wide(&path.to_string_lossy());
    let mut file = WINTRUST_FILE_INFO { cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32, pcwszFilePath: wpath.as_ptr(), ..Default::default() };
    let mut data = WINTRUST_DATA {
        cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_WHOLECHAIN,
        dwUnionChoice: WTD_CHOICE_FILE,
        dwStateAction: WTD_STATEACTION_VERIFY,
        ..Default::default()
    };
    data.Anonymous.pFile = &mut file;
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let status = unsafe { WinVerifyTrust(std::ptr::null_mut(), &mut action, &mut data as *mut _ as *mut _) };
    // Le nom du signataire, tant que l'état de la vérification est ouvert.
    let name = (status == 0)
        .then(|| unsafe {
            let prov = WTHelperProvDataFromStateData(data.hWVTStateData);
            let sgnr = if prov.is_null() { std::ptr::null_mut() } else { WTHelperGetProvSignerFromChain(prov, 0, 0, 0) };
            if sgnr.is_null() || (*sgnr).csCertChain == 0 {
                return String::new();
            }
            let cert = (*(*sgnr).pasCertChain).pCert;
            let mut buf = [0u16; 256];
            let n = CertGetNameStringW(cert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, std::ptr::null(), buf.as_mut_ptr(), buf.len() as u32);
            String::from_utf16_lossy(&buf[..(n as usize).saturating_sub(1)])
        })
        .unwrap_or_default();
    data.dwStateAction = WTD_STATEACTION_CLOSE;
    unsafe { WinVerifyTrust(std::ptr::null_mut(), &mut action, &mut data as *mut _ as *mut _) };
    if status != 0 {
        bail!("signature refusée ({:#010x})", status as u32);
    }
    if name != signer {
        bail!("signé par « {name} », pas par {signer}");
    }
    Ok(())
}

/// Les DLL chargées à la demande ne viennent que de System32 (et, avec
/// `app_dir`, du dossier de l'exécutable) : jamais du dossier courant ni du
/// PATH, ni, pour le lanceur, du dossier de Téléchargements où il a été
/// ouvert (une DLL piégée au nom d'une DLL système). En première ligne de `main`.
pub fn protect_dll_search(app_dir: bool) {
    use windows_sys::Win32::System::LibraryLoader::{
        LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories,
    };
    unsafe {
        SetDefaultDllDirectories(if app_dir { LOAD_LIBRARY_SEARCH_DEFAULT_DIRS } else { LOAD_LIBRARY_SEARCH_SYSTEM32 });
    }
}

/// Ouvre une page web dans le navigateur par défaut, par `ShellExecuteW`
/// (verbe `open`) : jamais par `cmd.exe`, qui exécuterait ce qui suit un `&`
/// de l'adresse.
pub fn open_url(url: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    if !crate::account::openable_url(url) {
        log(&format!("adresse refusée, pas ouverte : {}", url.chars().take(80).collect::<String>()));
        return;
    }
    let (verb, target) = (wide("open"), wide(url));
    let r = unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), target.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
    // Plus de 32 : ouvert (convention de ShellExecute).
    if (r as isize) <= 32 {
        log(&format!("ouverture de l'adresse impossible ({})", r as isize));
    }
}

/// Lance l'app installée, détachée de l'installateur.
pub fn launch_app(args: &[&str]) -> Result<()> {
    use std::os::windows::process::CommandExt;
    let dir = install_dir();
    Command::new(dir.join(APP_EXE))
        .args(args)
        .current_dir(&dir)
        .creation_flags(DETACHED_PROCESS)
        .spawn()
        .context("ouverture de KyberNow Link")?;
    Ok(())
}

// --- Registre -----------------------------------------------------------------

/// Valeur texte, ou `None`.
pub fn reg_get(root: HKEY, path: &str, name: &str) -> Option<String> {
    unsafe {
        let (p, n) = (wide(path), wide(name));
        let mut len = 0u32;
        if RegGetValueW(root, p.as_ptr(), n.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), &mut len) != ERROR_SUCCESS {
            return None;
        }
        let mut buf = vec![0u16; (len as usize).div_ceil(2) + 1];
        let mut len = (buf.len() * 2) as u32;
        if RegGetValueW(root, p.as_ptr(), n.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut len) != ERROR_SUCCESS {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..end]))
    }
}

pub fn reg_get_dword(root: HKEY, path: &str, name: &str) -> Option<u32> {
    unsafe {
        let (p, n) = (wide(path), wide(name));
        let (mut v, mut len) = (0u32, 4u32);
        (RegGetValueW(root, p.as_ptr(), n.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&mut v as *mut u32).cast(), &mut len) == ERROR_SUCCESS)
            .then_some(v)
    }
}

fn reg_set_raw(path: &str, name: Option<&str>, kind: u32, data: &[u8]) -> Result<()> {
    unsafe {
        let mut key: HKEY = std::ptr::null_mut();
        let r = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            wide(path).as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        );
        if r != ERROR_SUCCESS {
            bail!("registre : HKCU\\{path} refusé ({r})");
        }
        let n = name.map(wide);
        let r = RegSetValueExW(key, n.as_ref().map_or(std::ptr::null(), |n| n.as_ptr()), 0, kind, data.as_ptr(), data.len() as u32);
        RegCloseKey(key);
        if r != ERROR_SUCCESS {
            bail!("registre : HKCU\\{path} {} refusé ({r})", name.unwrap_or("(défaut)"));
        }
        Ok(())
    }
}

/// Écrit une valeur texte sous HKCU.
pub fn reg_set(path: &str, name: Option<&str>, value: &str) -> Result<()> {
    let w = wide(value);
    reg_set_raw(path, name, REG_SZ, unsafe { std::slice::from_raw_parts(w.as_ptr().cast(), w.len() * 2) })
}

pub fn reg_set_dword(path: &str, name: &str, value: u32) -> Result<()> {
    reg_set_raw(path, Some(name), REG_DWORD, &value.to_le_bytes())
}

/// Efface une valeur d'une clé de HKCU.
pub fn reg_delete_value(path: &str, name: &str) {
    unsafe {
        RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(path).as_ptr(), wide(name).as_ptr());
    }
}

/// Efface une clé de HKCU et tout ce qu'elle contient.
pub fn reg_delete(path: &str) {
    unsafe {
        RegDeleteTreeW(HKEY_CURRENT_USER, wide(path).as_ptr());
    }
}

/// Noms des sous-clés.
pub fn reg_subkeys(root: HKEY, path: &str) -> Vec<String> {
    let mut out = Vec::new();
    unsafe {
        let mut key: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(root, wide(path).as_ptr(), 0, KEY_READ, &mut key) != ERROR_SUCCESS {
            return out;
        }
        for i in 0.. {
            let mut buf = [0u16; 256];
            let mut len = buf.len() as u32;
            let r = RegEnumKeyExW(key, i, buf.as_mut_ptr(), &mut len, std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
            if r != ERROR_SUCCESS {
                break;
            }
            out.push(String::from_utf16_lossy(&buf[..len as usize]));
        }
        RegCloseKey(key);
    }
    out
}

/// Version de KyberNow Link déjà installée pour cet utilisateur.
pub fn installed_version() -> Option<String> {
    reg_get(HKEY_CURRENT_USER, UNINSTALL_KEY, "DisplayVersion")
}

// --- Journal ------------------------------------------------------------------

static LOG: Mutex<Option<std::fs::File>> = Mutex::new(None);

/// `%LOCALAPPDATA%\KyberNow\<name>.log` (la précédente dans `<name>.prev.log`) :
/// `setup` pour le lanceur (mise à jour, désinstallation), `setup-ui` pour l'interface.
pub fn init_log(name: &str) {
    let dir = env_dir("LOCALAPPDATA").join(PRODUCT);
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join(format!("{name}.log"));
    let _ = std::fs::rename(&path, dir.join(format!("{name}.prev.log")));
    *LOG.lock().unwrap() = std::fs::File::create(path).ok();
    log(&format!("installateur de KyberNow Link {}, Windows {}", env!("CARGO_PKG_VERSION"), native_arch().label()));
}

/// Ferme le journal (avant d'effacer son dossier).
pub fn close_log() {
    *LOG.lock().unwrap() = None;
}

pub fn log(line: &str) {
    if let Some(f) = LOG.lock().unwrap().as_mut() {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "{t} {line}");
        let _ = f.flush();
    }
}

/// Boîte de dialogue Windows. Avec `ask`, renvoie `true` si l'utilisateur accepte.
pub fn message(title: &str, text: &str, ask: bool) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_SETFOREGROUND, MB_YESNO, MessageBoxW};
    let flags = if ask { MB_YESNO | MB_ICONQUESTION } else { MB_OK | MB_ICONINFORMATION };
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide(title).as_ptr(), flags | MB_SETFOREGROUND) == IDYES }
}

/// Efface un dossier une fois ce programme fermé (le désinstalleur est dedans).
pub fn schedule_removal(dir: &std::path::Path) {
    use std::os::windows::process::CommandExt;
    // Ligne passée telle quelle : les arguments de Rust échapperaient les
    // guillemets en \", que cmd ne comprend pas.
    let script = format!("/C ping 127.0.0.1 -n 4 > nul & rmdir /s /q \"{}\"", dir.display());
    let _ = Command::new(system32("cmd.exe"))
        .raw_arg(script)
        .current_dir(std::env::temp_dir())
        .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
        .spawn();
}
