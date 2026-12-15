//! Ce qui occupe l'écran de l'ordinateur pendant une session : une app en
//! plein écran, et si c'est un jeu. L'app du Mac s'en sert pour passer la
//! souris en mode jeu (déplacements bruts) toute seule.
//!
//! Le service vit dans la session 0, sans écran : un agent (`kyber-admin
//! display-agent foreground`) tourne dans la session de l'utilisateur le
//! temps de la session et écrit l'état toutes les 400 ms dans
//! `foreground/state.json`. Il s'arrête de lui-même quand `foreground/run`
//! disparaît ou n'est plus rafraîchi (le signal de vie de l'app le touche).
//! Sur Mac et sur une Station Linux, Admin vit déjà dans la session : l'agent
//! est Admin lui-même. Sous Linux (Wayland), seules les fenêtres X11
//! (Xwayland : jeux de Steam et Proton) sont vues (`linux_screen.rs`).

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};

/// Sans signal de vie depuis ce délai, l'agent s'arrête (le même que pour la
/// session de l'app et son écran virtuel).
pub const STALE: Duration = crate::activity::HEARTBEAT_GRACE;

pub struct Watcher {
    dir: PathBuf,
}

impl Watcher {
    pub fn new(data_dir: &Path) -> Self {
        Self { dir: data_dir.join("foreground") }
    }

    fn run_file(&self) -> PathBuf {
        self.dir.join("run")
    }

    /// Début de session : lance l'agent (une seule fois). `run` n'est écrit
    /// que si un agent tourne : sinon `active()` dirait « en session » pendant
    /// 20 s sans personne pour écrire l'état.
    pub fn start(&self, data_dir: &Path) {
        let _ = std::fs::create_dir_all(&self.dir);
        if self.active() {
            let _ = std::fs::write(self.run_file(), b"");
            return; // un agent tourne déjà
        }
        let args = vec!["foreground".to_string(), "--dir".to_string(), self.dir.display().to_string()];
        #[cfg(windows)]
        let launched = crate::display::agent::launch(data_dir, &args);
        #[cfg(not(windows))]
        let launched: anyhow::Result<()> = {
            let _ = data_dir;
            std::env::current_exe()
                .and_then(|exe| std::process::Command::new(exe).arg("display-agent").args(&args).spawn())
                .map(|_| ())
                .map_err(Into::into)
        };
        match launched {
            Ok(()) => {
                let _ = std::fs::write(self.run_file(), b"");
            }
            Err(e) => tracing::warn!("veille du plein écran : {e:#}"),
        }
    }

    /// Une session d'app est en cours (signal de vie récent).
    pub fn active(&self) -> bool {
        self.run_file().metadata().and_then(|m| m.modified()).ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .is_some_and(|age| age < STALE)
    }

    /// Signal de vie de l'app : l'agent continue.
    pub fn touch(&self) {
        if self.run_file().exists() {
            let _ = std::fs::write(self.run_file(), b"");
        }
    }

    /// Fin de session : l'agent s'arrête à son prochain tour.
    pub fn stop(&self) {
        let _ = std::fs::remove_file(self.run_file());
        let _ = std::fs::remove_file(self.dir.join("state.json"));
    }

    /// Dernier état écrit par l'agent (inconnu s'il date de plus de 3 s).
    pub fn state(&self) -> Value {
        let path = self.dir.join("state.json");
        let recent = path.metadata().and_then(|m| m.modified()).ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .is_some_and(|age| age < Duration::from_secs(3));
        if !recent {
            return json!({ "known": false, "fullscreen": false, "game": false });
        }
        std::fs::read(&path).ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .map(|mut v| {
                v["known"] = json!(true);
                v
            })
            .unwrap_or_else(|| json!({ "known": false, "fullscreen": false, "game": false }))
    }
}

/// Plein écran mais pas un jeu : navigateurs (vidéo), lecteurs, diaporamas,
/// visioconférence. La souris y reste celle du bureau.
#[cfg_attr(not(windows), allow(dead_code))]
const NOT_GAMES: &[&str] = &[
    "chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe", "arc.exe", "iexplore.exe",
    "vlc.exe", "mpc-hc64.exe", "mpc-be64.exe", "mpv.exe", "potplayermini64.exe", "wmplayer.exe", "video.ui.exe",
    "microsoft.media.player.exe", "plex.exe", "kodi.exe", "spotify.exe", "netflix.exe",
    "powerpnt.exe", "acrord32.exe", "acrobat.exe", "teams.exe", "ms-teams.exe", "zoom.exe",
    "explorer.exe", "applicationframehost.exe", "lockapp.exe", "logonui.exe", "kybernow-tray.exe",
];

/// Agent : boucle de veille, dans la session de l'utilisateur.
pub fn run_agent(dir: &Path) -> anyhow::Result<()> {
    // Début de session : écrans rallumés, puis gardés allumés jusqu'à la fin
    // de l'agent (Windows rend la main à sa sortie).
    #[cfg(windows)]
    wake_display();
    let run = dir.join("run");
    let state = dir.join("state.json");
    let tmp = dir.join("state.tmp");
    let started = SystemTime::now();
    let (mut last, mut written): (Option<Value>, std::time::Instant) = (None, std::time::Instant::now());
    loop {
        let alive = run.metadata().and_then(|m| m.modified()).ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .is_some_and(|age| age < STALE);
        // Au plus 24 h, quoi qu'il arrive.
        let too_old = SystemTime::now().duration_since(started).is_ok_and(|d| d > Duration::from_secs(86_400));
        if !alive || too_old {
            let _ = std::fs::remove_file(&state);
            return Ok(());
        }
        // Réécrit s'il change, sinon toutes les 2 s (Admin le juge périmé
        // après 3 s) : plus d'écriture toutes les 0,4 s pour rien.
        let value = probe();
        if last.as_ref() != Some(&value) || written.elapsed() >= Duration::from_secs(2) {
            std::fs::write(&tmp, serde_json::to_vec(&value)?)?;
            std::fs::rename(&tmp, &state)?;
            written = std::time::Instant::now();
            last = Some(value);
        }
        std::thread::sleep(Duration::from_millis(400));
    }
}

/// Écrans rallumés au début d'une session, et gardés allumés tant que
/// l'agent tourne. Windows éteint les écrans après un moment sans usage ; un
/// écran virtuel créé alors naît éteint : Windows n'y dessine rien et la
/// capture de Kyber n'a aucune image, si bien que l'app finit par dire que
/// l'encodeur ne répond pas (une session HDR y échappait, la bascule en HDR
/// faisant tout redessiner). `ES_DISPLAY_REQUIRED` garde un écran allumé mais
/// n'en rallume pas un éteint : pour cela, un mouvement de souris nul (le
/// pointeur ne bouge pas), que Windows prend pour une saisie. Envoyé depuis
/// le bureau actif, écran de verrouillage compris (l'agent est SYSTEM), par un
/// fil à part : `SetThreadDesktop` refuse un fil qui a déjà des fenêtres.
/// La capture fait de même si l'image tarde (correctif Kyber 0087).
#[cfg(windows)]
fn wake_display() {
    use windows_sys::Win32::System::Power::{ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
    use windows_sys::Win32::System::StationsAndDesktops::{CloseDesktop, OpenInputDesktop, SetThreadDesktop};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT, SendInput};

    // Pour le fil de la boucle, celui qui dure toute la session.
    unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED) };
    let woken = std::thread::spawn(|| unsafe {
        // GENERIC_ALL (0x1000_0000), comme la capture de Kyber.
        let desktop = OpenInputDesktop(0, 0, 0x1000_0000);
        if !desktop.is_null() && SetThreadDesktop(desktop) == 0 {
            tracing::debug!("réveil des écrans : bureau actif refusé ({})", std::io::Error::last_os_error());
        }
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: MOUSEEVENTF_MOVE, time: 0, dwExtraInfo: 0 },
            },
        };
        let sent = SendInput(1, &input, size_of::<INPUT>() as i32);
        let error = (sent != 1).then(std::io::Error::last_os_error);
        if !desktop.is_null() {
            CloseDesktop(desktop);
        }
        error
    });
    match woken.join() {
        Ok(None) => tracing::info!("début de session : écrans rallumés et gardés allumés"),
        Ok(Some(e)) => tracing::warn!("début de session : écrans gardés allumés, réveil refusé ({e})"),
        Err(_) => tracing::warn!("début de session : réveil des écrans en échec"),
    }
}

#[cfg(windows)]
pub fn probe() -> Value {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
    use windows_sys::Win32::UI::Shell::{QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId,
    };

    unsafe {
        // Jeu en plein écran exclusif (DirectX) : Windows le sait directement.
        let mut quns = 0;
        let d3d = SHQueryUserNotificationState(&mut quns) == 0 && quns == QUNS_RUNNING_D3D_FULL_SCREEN;

        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return json!({ "fullscreen": d3d, "game": d3d, "exe": null, "d3d": d3d });
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
        let class = String::from_utf16_lossy(&class[..n.max(0) as usize]);
        // Bureau et barre des tâches : jamais « plein écran ».
        let shell = matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd");

        let mut rect: RECT = std::mem::zeroed();
        GetWindowRect(hwnd, &mut rect);
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(monitor, &mut info);
        let m = info.rcMonitor;
        // Fenêtre sans bordure qui couvre tout l'écran (plein écran « fenêtré » des jeux et des vidéos).
        let covers = rect.left <= m.left && rect.top <= m.top && rect.right >= m.right && rect.bottom >= m.bottom;

        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let exe = crate::winproc::image_path(pid).map(|path| path.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase()).unwrap_or_default();

        let fullscreen = d3d || (covers && !shell);
        let game = fullscreen && !NOT_GAMES.contains(&exe.as_str());
        json!({ "fullscreen": fullscreen, "game": game, "exe": exe, "d3d": d3d })
    }
}

/// Station Linux : la fenêtre X11 active (jeux par Xwayland), `linux_screen.rs`.
#[cfg(target_os = "linux")]
pub fn probe() -> Value {
    crate::linux_screen::probe()
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn probe() -> Value {
    json!({ "fullscreen": false, "game": false, "exe": null, "d3d": false })
}

/// Plein écran mais pas un jeu, sur Mac (nom de l'app, en minuscules).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const MAC_NOT_GAMES: &[&str] = &[
    "safari", "google chrome", "firefox", "microsoft edge", "arc", "brave browser", "opera", "vivaldi", "orion",
    "quicktime player", "vlc", "iina", "infuse", "mpv", "tv", "music", "podcasts", "photos", "preview", "spotify",
    "plex", "kodi", "keynote", "microsoft powerpoint", "zoom.us", "microsoft teams", "facetime", "finder",
    "loginwindow", "screensaverengine", "kybernow link",
];

/// Une fenêtre de la liste du serveur de fenêtres, de l'avant vers l'arrière.
#[derive(Debug, Clone)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
struct MacWindow {
    layer: i32,
    /// x, y, largeur, hauteur, en points.
    bounds: (f64, f64, f64, f64),
    owner: String,
}

/// La fenêtre de premier plan (la première du niveau des apps) couvre-t-elle
/// un écran, et son app est-elle un jeu ?
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn classify_mac(windows: &[MacWindow], displays: &[(f64, f64, f64, f64)]) -> Value {
    let Some(front) = windows.iter().find(|w| w.layer == 0 && w.bounds.2 > 1.0 && w.bounds.3 > 1.0) else {
        return json!({ "fullscreen": false, "game": false, "exe": null, "d3d": false });
    };
    let (x, y, w, h) = front.bounds;
    let covers = displays.iter().any(|&(dx, dy, dw, dh)| x <= dx && y <= dy && x + w >= dx + dw && y + h >= dy + dh);
    let exe = front.owner.to_lowercase();
    let game = covers && !MAC_NOT_GAMES.contains(&exe.as_str());
    json!({ "fullscreen": covers, "game": game, "exe": exe, "d3d": false })
}

/// Station Mac : la fenêtre au premier plan d'après `CGWindowListCopyWindowInfo`
/// (place et app de chaque fenêtre, sans l'autorisation d'enregistrer l'écran).
#[cfg(target_os = "macos")]
pub fn probe() -> Value {
    classify_mac(&mac::windows(), &mac::displays())
}

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::{c_char, c_void};

    use super::MacWindow;

    type CFTypeRef = *const c_void;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct CGRect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        static kCGWindowLayer: CFTypeRef;
        static kCGWindowBounds: CFTypeRef;
        static kCGWindowOwnerName: CFTypeRef;
        fn CGWindowListCopyWindowInfo(option: u32, relative_to: u32) -> CFTypeRef;
        fn CGRectMakeWithDictionaryRepresentation(dict: CFTypeRef, rect: *mut CGRect) -> bool;
        fn CGGetActiveDisplayList(max: u32, displays: *mut u32, count: *mut u32) -> i32;
        fn CGDisplayBounds(display: u32) -> CGRect;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFArrayGetCount(array: CFTypeRef) -> isize;
        fn CFArrayGetValueAtIndex(array: CFTypeRef, index: isize) -> CFTypeRef;
        fn CFDictionaryGetValue(dict: CFTypeRef, key: CFTypeRef) -> CFTypeRef;
        fn CFNumberGetValue(number: CFTypeRef, kind: isize, value: *mut c_void) -> bool;
        fn CFStringGetCString(string: CFTypeRef, buffer: *mut c_char, size: isize, encoding: u32) -> bool;
        fn CFRelease(object: CFTypeRef);
    }

    /// kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements.
    const ON_SCREEN: u32 = 1 | 16;
    const SINT32: isize = 3;
    const UTF8: u32 = 0x0800_0100;

    pub(super) fn windows() -> Vec<MacWindow> {
        let mut out = Vec::new();
        unsafe {
            let list = CGWindowListCopyWindowInfo(ON_SCREEN, 0);
            if list.is_null() {
                return out;
            }
            for i in 0..CFArrayGetCount(list) {
                let dict = CFArrayGetValueAtIndex(list, i);
                let mut layer = 0i32;
                let n = CFDictionaryGetValue(dict, kCGWindowLayer);
                if n.is_null() || !CFNumberGetValue(n, SINT32, (&mut layer as *mut i32).cast()) {
                    continue;
                }
                let mut r = CGRect::default();
                let b = CFDictionaryGetValue(dict, kCGWindowBounds);
                if b.is_null() || !CGRectMakeWithDictionaryRepresentation(b, &mut r) {
                    continue;
                }
                let mut owner = String::new();
                let s = CFDictionaryGetValue(dict, kCGWindowOwnerName);
                let mut buf = [0 as c_char; 256];
                if !s.is_null() && CFStringGetCString(s, buf.as_mut_ptr(), buf.len() as isize, UTF8) {
                    owner = std::ffi::CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned();
                }
                out.push(MacWindow { layer, bounds: (r.x, r.y, r.w, r.h), owner });
            }
            CFRelease(list);
        }
        out
    }

    pub(super) fn displays() -> Vec<(f64, f64, f64, f64)> {
        let mut ids = [0u32; 16];
        let mut count = 0u32;
        if unsafe { CGGetActiveDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut count) } != 0 {
            return Vec::new();
        }
        ids[..count as usize]
            .iter()
            .map(|&id| {
                let r = unsafe { CGDisplayBounds(id) };
                (r.x, r.y, r.w, r.h)
            })
            .collect()
    }
}

#[cfg(test)]
mod mac_tests {
    use super::{MacWindow, classify_mac};

    fn win(layer: i32, bounds: (f64, f64, f64, f64), owner: &str) -> MacWindow {
        MacWindow { layer, bounds, owner: owner.into() }
    }

    #[test]
    fn a_full_screen_game_on_a_virtual_display() {
        let displays = [(0.0, 0.0, 1920.0, 1080.0), (1920.0, 0.0, 2560.0, 1440.0)];
        // Barre des menus (niveau 24) devant, jeu sans bordure sur le second écran.
        let game = [win(24, (0.0, 0.0, 1920.0, 24.0), "Window Server"), win(0, (1920.0, 0.0, 2560.0, 1440.0), "Baldur's Gate 3")];
        let v = classify_mac(&game, &displays);
        assert_eq!((v["fullscreen"].as_bool(), v["game"].as_bool()), (Some(true), Some(true)));
        assert_eq!(v["exe"], "baldur's gate 3");
        // Vidéo en plein écran dans Safari : pas un jeu.
        let video = [win(0, (0.0, 0.0, 1920.0, 1080.0), "Safari")];
        let v = classify_mac(&video, &displays);
        assert_eq!((v["fullscreen"].as_bool(), v["game"].as_bool()), (Some(true), Some(false)));
        // Fenêtre ordinaire : rien.
        let window = [win(0, (100.0, 100.0, 800.0, 600.0), "Baldur's Gate 3")];
        assert_eq!(classify_mac(&window, &displays)["fullscreen"], false);
        assert_eq!(classify_mac(&[], &displays)["game"], false);
    }
}
