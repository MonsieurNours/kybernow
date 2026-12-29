//! Ce que l'app sait de cette machine : système (celui de l'hôte, même dans
//! le bac à sable Flatpak : `/run/host/os-release`), bureau et compositeur,
//! modèle (Steam Deck LCD ou OLED, d'après le DMI), carte graphique et
//! décodeurs (VA-API), Raspberry Pi (arbre des périphériques, décodeurs V4L2,
//! température), écran et fréquence variable (DRM), son, batterie, réseau. Et
//! l'interface à prendre (bureau, portable, salon).

use std::ffi::{c_char, c_int};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::sdl;
use crate::app::{Layout, Machine, NetInfo, NetKind, Pi};

unsafe extern "C" {
    fn kn_vaapi_probe(vendor: *mut c_char, len: c_int) -> c_int;
    fn kn_pw_probe(gpu: *mut c_char, gpulen: c_int, err: *mut c_char, errlen: c_int) -> c_int;
    fn kn_vrr_probe(name: *mut c_char, len: c_int, connected: *mut c_int) -> c_int;
    fn kn_modes_probe(hz_1080p: *mut c_int, w: *mut c_int, h: *mut c_int, hz: *mut c_int) -> c_int;
    fn kn_v4l2_request_built() -> c_int;
    fn kn_v4l2_m2m_built() -> c_int;
}

fn os_release() -> String {
    for p in ["/run/host/os-release", "/run/host/usr/lib/os-release", "/etc/os-release"] {
        if let Ok(t) = std::fs::read_to_string(p) {
            let get = |k: &str| t.lines().find_map(|l| l.strip_prefix(&format!("{k}="))).map(|v| v.trim_matches('"').to_string());
            if let Some(n) = get("PRETTY_NAME").or_else(|| get("NAME")) {
                // « SteamOS » seul dans PRETTY_NAME : la version vient de VERSION_ID.
                if n == "SteamOS"
                    && let Some(v) = get("VERSION_ID")
                {
                    return format!("SteamOS {v}");
                }
                // Raspberry Pi OS se présente comme Debian : son nom vient de /etc/rpi-issue.
                if n.starts_with("Debian") && (std::path::Path::new("/etc/rpi-issue").exists() || std::path::Path::new("/run/host/etc/rpi-issue").exists()) {
                    let codename = get("VERSION_CODENAME").unwrap_or_default();
                    let mut c = codename.chars();
                    let cap: String = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
                    return if cap.is_empty() { "Raspberry Pi OS".into() } else { format!("Raspberry Pi OS ({cap})") };
                }
                return n.replace(" (Holo)", "");
            }
        }
    }
    "Linux".into()
}

// MARK: - Raspberry Pi

fn read_trim(p: &str) -> String {
    std::fs::read_to_string(p).map(|s| s.trim_matches(['\0', '\n', ' ']).to_string()).unwrap_or_default()
}

/// Le modèle court d'après l'arbre des périphériques : « Raspberry Pi 5 Model B
/// Rev 1.0 » → « Raspberry Pi 5 », « Raspberry Pi Compute Module 5 Rev 1.0 » →
/// « Compute Module 5 », « Raspberry Pi 3 Model B Plus Rev 1.3 » → « Raspberry Pi 3 B+ ».
pub fn pi_short_model(full: &str) -> String {
    let s = full.trim();
    if !s.starts_with("Raspberry Pi") {
        return s.to_string();
    }
    let s = s.split(" Rev").next().unwrap_or(s).trim();
    if let Some(rest) = s.strip_prefix("Raspberry Pi Compute Module") {
        return format!("Compute Module{}", rest.split(" Model").next().unwrap_or(""));
    }
    let s = s.replace(" Model B Plus", " B+").replace(" Model A Plus", " A+");
    let s = s.replace(" Model B", "").replace(" Model A", "");
    s.trim().to_string()
}

/// La génération d'après la puce (`compatible` de l'arbre des périphériques).
fn pi_generation(compatible: &str) -> u8 {
    if compatible.contains("bcm2712") {
        5
    } else if compatible.contains("bcm2711") {
        4
    } else if compatible.contains("bcm2837") {
        3
    } else {
        0
    }
}

/// La mémoire vive, en Go arrondis (« MemTotal: 8046412 kB » → 8).
fn ram_gb() -> u32 {
    let text = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let kb: u64 = text.lines().find_map(|l| l.strip_prefix("MemTotal:")).and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok()).unwrap_or(0);
    // Le noyau et la carte graphique en retiennent un peu : on arrondit au Go.
    ((kb as f64 / (1024.0 * 1024.0)) + 0.5).floor().max(0.0) as u32
}

/// Les noms des périphériques V4L2 (`/sys/class/video4linux/video*/name`).
fn v4l2_names() -> Vec<String> {
    let mut v = Vec::new();
    for root in ["/sys/class/video4linux", "/run/host/sys/class/video4linux"] {
        if let Ok(dir) = std::fs::read_dir(root) {
            for e in dir.flatten() {
                let n = read_trim(&e.path().join("name").to_string_lossy());
                if !n.is_empty() {
                    v.push(n);
                }
            }
            if !v.is_empty() {
                break;
            }
        }
    }
    v
}

/// Le décodeur HEVC de la puce : `rpivid` (noyaux d'avant), `rpi-hevc-dec` (le pilote réécrit des noyaux récents de
/// Raspberry Pi OS).
fn is_pi_hevc(name: &str) -> bool {
    name.contains("rpivid") || name.contains("rpi-hevc-dec")
}

/// Un Raspberry Pi, d'après l'arbre des périphériques ; `None` ailleurs.
pub fn pi() -> Option<Pi> {
    let model = ["/proc/device-tree/model", "/sys/firmware/devicetree/base/model"].iter().map(|p| read_trim(p)).find(|s| !s.is_empty())?;
    if !model.starts_with("Raspberry Pi") {
        return None;
    }
    let compatible = ["/proc/device-tree/compatible", "/sys/firmware/devicetree/base/compatible"].iter().map(|p| read_trim(p)).find(|s| !s.is_empty()).unwrap_or_default();
    let names = v4l2_names();
    // bcm2835-codec expose plusieurs nœuds (decode, encode, isp…) ; le décodeur HEVC un seul.
    // Le nœud de la puce, et le décodeur dans le FFmpeg de cette compilation (un .deb construit sans --rpi n'a
    // pas le HEVC V4L2 request : il n'est alors pas annoncé, Auto et les capacités ne le comptent pas).
    let v4l2_h264 = names.iter().any(|n| n.contains("bcm2835-codec-decode") || n == "bcm2835-codec") && unsafe { kn_v4l2_m2m_built() } != 0;
    let v4l2_hevc = names.iter().any(|n| is_pi_hevc(n)) && unsafe { kn_v4l2_request_built() } != 0;
    Some(Pi { model: pi_short_model(&model), generation: pi_generation(&compatible), ram_gb: ram_gb(), v4l2_h264, v4l2_hevc })
}

/// La température du processeur (°C), zone thermique 0 (Pi : la puce).
pub fn temperature() -> Option<f32> {
    for p in ["/sys/class/thermal/thermal_zone0/temp", "/run/host/sys/class/thermal/thermal_zone0/temp"] {
        if let Ok(v) = read_trim(p).parse::<f32>() {
            return Some(v / 1000.0);
        }
    }
    None
}

/// Sous gamescope (mode Jeu de SteamOS, Bazzite, ChimeraOS).
pub fn gamescope() -> bool {
    std::env::var_os("GAMESCOPE_WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.eq_ignore_ascii_case("gamescope"))
        || std::env::var("SteamGamepadUI").is_ok_and(|v| v == "1")
}

fn desktop() -> String {
    if gamescope() {
        return "gamescope".into();
    }
    let de = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let de = de.split(':').next_back().unwrap_or("").to_string();
    let session = if std::env::var_os("WAYLAND_DISPLAY").is_some() { "Wayland" } else { "X11" };
    if de.is_empty() { session.into() } else { format!("{de}, {session}") }
}

fn dmi(name: &str) -> String {
    std::fs::read_to_string(format!("/sys/class/dmi/id/{name}")).map(|s| s.trim().to_string()).unwrap_or_default()
}

/// Le modèle : Steam Deck (Jupiter : LCD, Galileo : OLED), sinon le produit.
fn model() -> String {
    let product = dmi("product_name");
    let vendor = dmi("sys_vendor");
    match (vendor.as_str(), product.as_str()) {
        ("Valve", "Jupiter") => "Steam Deck LCD".into(),
        ("Valve", "Galileo") => "Steam Deck OLED".into(),
        ("Valve", p) => format!("Valve {p}"),
        (_, p) if p.is_empty() || p.contains("O.E.M") || p.contains("System Product") || p.contains("Default string") => String::new(),
        (v, p) if !v.is_empty() && !p.contains(v) => format!("{v} {p}"),
        (_, p) => p.to_string(),
    }
}

pub fn is_steam_deck() -> bool {
    dmi("sys_vendor") == "Valve"
}

/// La machine, d'après la fenêtre (son écran) et les sondes.
pub fn machine(window: *mut sdl::SDL_Window) -> Machine {
    let mut m = Machine { os: os_release(), desktop: desktop(), model: model(), ..Machine::default() };
    let mut vendor = [0 as c_char; 256];
    let mask = unsafe { kn_vaapi_probe(vendor.as_mut_ptr(), vendor.len() as c_int) };
    if mask >= 0 {
        m.vaapi = true;
        m.hw_h264 = mask & 1 != 0;
        m.hw_hevc = mask & 2 != 0;
        m.hw_av1 = mask & 4 != 0;
        m.hw_hevc444 = mask & 8 != 0;
        m.gpu = unsafe { std::ffi::CStr::from_ptr(vendor.as_ptr()) }.to_string_lossy().into_owned();
    } else {
        m.vaapi = false;
        m.hw_h264 = false;
        m.hw_hevc = false;
        m.hw_av1 = false;
        m.hw_hevc444 = false;
    }
    // Un Raspberry Pi : pas de VA-API, mais les décodeurs V4L2 de la puce.
    if let Some(p) = pi() {
        if m.model.is_empty() {
            m.model = p.model.clone();
        }
        if !m.vaapi {
            m.hw_h264 = p.v4l2_h264;
            m.hw_hevc = p.v4l2_hevc;
            m.hw_av1 = false;
            m.hw_hevc444 = false;
            m.gpu = p.gpu().into();
        }
        m.temp_c = temperature();
        m.pi = Some(p);
    }
    let (size, refresh, name) = sdl::display_mode(window);
    m.display = size;
    m.refresh = refresh;
    m.display_name = name;
    let mut conn = [0 as c_char; 64];
    let mut connected: c_int = 0;
    let vrr = unsafe { kn_vrr_probe(conn.as_mut_ptr(), conn.len() as c_int, &mut connected) };
    m.vrr = match vrr {
        1 => Some(true),
        0 => Some(false),
        _ => None,
    };
    let (mut hz1080, mut mw, mut mh, mut mhz): (c_int, c_int, c_int, c_int) = (0, 0, 0, 0);
    if unsafe { kn_modes_probe(&mut hz1080, &mut mw, &mut mh, &mut mhz) } > 0 {
        m.max_hz_1080p = hz1080.max(0) as u32;
        m.max_mode = (mw.max(0) as u32, mh.max(0) as u32, mhz.max(0) as u32);
    }
    if let Some((name, ch, rate)) = sdl::default_audio() {
        m.audio_channels = ch.max(2);
        m.audio_rate = rate;
        // Sur le Pi (ALSA), la carte s'appelle vc4hdmi0 : « HDMI » suffit.
        m.audio_name = if name.is_empty() { sdl::audio_driver() } else if name.starts_with("vc4hdmi") || name.contains("vc4-hdmi") { "HDMI".into() } else { name };
    } else {
        m.audio_name = sdl::audio_driver();
    }
    m.battery = sdl::power();
    log::info!(
        "machine : {} ({}), {}, {} × {} à {} Hz{}, modes : 1080p à {} Hz au plus, {} × {} à {} Hz, {} {} ({}), son {} voies ({})",
        m.os,
        m.desktop,
        if m.model.is_empty() { "modèle inconnu" } else { &m.model },
        m.display.0,
        m.display.1,
        m.refresh,
        match m.vrr {
            Some(true) => format!(", VRR ({})", unsafe { std::ffi::CStr::from_ptr(conn.as_ptr()) }.to_string_lossy()),
            Some(false) => ", sans VRR".into(),
            None => ", VRR inconnu".into(),
        },
        m.max_hz_1080p,
        m.max_mode.0,
        m.max_mode.1,
        m.max_mode.2,
        if m.pi.is_some() { "V4L2" } else { "VA-API" },
        if m.vaapi || m.pi.is_some() { format!("H.264 {} HEVC {} AV1 {} HEVC 4:4:4 {}", m.hw_h264, m.hw_hevc, m.hw_av1, m.hw_hevc444) } else { "absent".into() },
        m.gpu,
        m.audio_channels,
        m.audio_name
    );
    if let Some(p) = &m.pi {
        log::info!("Raspberry Pi : {} (génération {}), {} Go, V4L2 H.264 {} HEVC {}, {:?} °C", p.model, p.generation, p.ram_gb, p.v4l2_h264, p.v4l2_hevc, m.temp_c);
    }
    m
}

/// L'interface : `--ui`, sinon `KYBERNOW_UI`, sinon le réglage de l'app (hors
/// Auto), sinon console sous gamescope (portable si l'écran ne dépasse pas
/// 1280 × 800, ou 800 de haut sur un Steam Deck ; salon au-delà), bureau ailleurs.
pub fn layout(setting: &str, arg: Option<&str>, display: (u32, u32)) -> Layout {
    let pick = |s: &str| match s {
        "desktop" | "bureau" => Some(Layout::Desktop),
        "handheld" | "deck" | "portable" => Some(Layout::Handheld),
        "tv" | "salon" => Some(Layout::Tv),
        _ => None,
    };
    if let Some(l) = arg.and_then(pick).or_else(|| std::env::var("KYBERNOW_UI").ok().as_deref().and_then(pick)).or_else(|| pick(setting)) {
        return l;
    }
    if gamescope() {
        if display.0 <= 1280 && display.1 <= 800 || is_steam_deck() && display.1 <= 800 { Layout::Handheld } else { Layout::Tv }
    } else {
        Layout::Desktop
    }
}

/// Le nom de cet appareil pour Admin.
pub fn device_name(m: &Machine) -> String {
    let host = std::fs::read_to_string("/etc/hostname").or_else(|_| std::fs::read_to_string("/run/host/etc/hostname")).map(|s| s.trim().to_string()).unwrap_or_default();
    let host = if host.is_empty() { libc_hostname() } else { host };
    match (m.model.as_str(), host.as_str()) {
        (model, h) if model.starts_with("Steam Deck") && (h.is_empty() || h == "steamdeck") => "Steam Deck".into(),
        (model, h) if model.starts_with("Steam Deck") => format!("Steam Deck ({h})"),
        // Le nom par défaut de Raspberry Pi OS ne dit rien : le modèle le remplace.
        (_, h) if m.pi.is_some() && (h.is_empty() || h == "raspberrypi") => m.pi.as_ref().map(|p| p.model.clone()).unwrap_or_else(|| "Raspberry Pi".into()),
        (_, h) if !h.is_empty() => h.to_string(),
        _ => "Linux".into(),
    }
}

fn libc_hostname() -> String {
    let mut buf = [0u8; 256];
    let r = unsafe { libc::gethostname(buf.as_mut_ptr() as *mut c_char, buf.len()) };
    if r != 0 {
        return String::new();
    }
    let end = buf.iter().position(|b| *b == 0).unwrap_or(0);
    String::from_utf8_lossy(&buf[..end]).into_owned()
}

/// Le lien réseau en service : Ethernet (et sa vitesse) ou Wi-Fi.
pub fn net() -> NetInfo {
    let mut info = NetInfo::default();
    let Ok(dir) = std::fs::read_dir("/sys/class/net") else { return info };
    for e in dir.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name == "lo" || name.starts_with("docker") || name.starts_with("veth") || name.starts_with("virbr") || name.starts_with("tailscale") || name.starts_with("wg") {
            continue;
        }
        let path = e.path();
        let up = std::fs::read_to_string(path.join("operstate")).map(|s| s.trim() == "up").unwrap_or(false);
        if !up {
            continue;
        }
        if path.join("wireless").exists() || path.join("phy80211").exists() || name.starts_with("wl") {
            if info.kind == NetKind::Unknown {
                info.kind = NetKind::Wifi;
                (info.band, info.ssid) = wifi_active();
            }
        } else if name.starts_with("eth") || name.starts_with("en") || name.starts_with("usb") {
            info.kind = NetKind::Ethernet;
            info.link_mbps = std::fs::read_to_string(path.join("speed")).ok().and_then(|s| s.trim().parse::<i64>().ok()).filter(|v| *v > 0).map(|v| v as u32);
        }
    }
    info.address = address();
    info
}

/// L'adresse de l'appareil sur son réseau : celle d'où partirait un paquet, sans rien envoyer.
fn address() -> String {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s| s.connect("192.0.2.1:9").and_then(|_| s.local_addr()));
    s.map(|a| a.ip().to_string()).unwrap_or_default()
}

/// La bande du Wi-Fi en service (« 2,4 GHz », « 5 GHz », « 6 GHz »), lue par
/// NetworkManager (`nmcli`, la fréquence du réseau actif). `net()` tourne sur
/// la boucle principale : nmcli part sur un fil, et la bande lue sert au
/// relevé suivant (5 s plus tard ; une lecture toutes les 4 s au plus, le
/// lancement de l'OS appelant `net()` plus souvent). Sans nmcli (Flatpak, autre gestionnaire
/// de réseau) : pas de bande, « Wi-Fi » seul. Avec elle, le nom du réseau (SSID) : le réseau
/// du test du profil Auto (docs/profil-auto.md).
fn wifi_active() -> (Option<String>, Option<String>) {
    static ACTIVE: Mutex<(Option<String>, Option<String>)> = Mutex::new((None, None));
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    static READING: AtomicBool = AtomicBool::new(false);
    let due = LAST.lock().unwrap().is_none_or(|t| t.elapsed() > Duration::from_secs(4));
    if due && !READING.swap(true, Ordering::AcqRel) {
        *LAST.lock().unwrap() = Some(Instant::now());
        std::thread::spawn(|| {
            let out = std::process::Command::new("nmcli").args(["-t", "-f", "ACTIVE,FREQ,SSID", "dev", "wifi", "list", "--rescan", "no"]).output();
            let found = out.ok().filter(|o| o.status.success()).and_then(|o| String::from_utf8_lossy(&o.stdout).lines().find_map(parse_active_wifi));
            *ACTIVE.lock().unwrap() = match found {
                Some((mhz, ssid)) => {
                    let band = match mhz {
                        0..=3000 => crate::i18n::tr("2,4 GHz", "2.4 GHz"),
                        3001..=5924 => "5 GHz",
                        _ => "6 GHz",
                    };
                    (Some(band.to_string()), ssid)
                }
                None => (None, None),
            };
            READING.store(false, Ordering::Release);
        });
    }
    ACTIVE.lock().unwrap().clone()
}

/// Une ligne de `nmcli -t -f ACTIVE,FREQ,SSID` : « yes:5180 MHz:Maison\:5G » → (5180, « Maison:5G ») ; les deux-points
/// du nom sont échappés par nmcli. `None` : pas le réseau actif.
fn parse_active_wifi(line: &str) -> Option<(u32, Option<String>)> {
    let rest = line.strip_prefix("yes:")?;
    let (freq, ssid) = rest.split_once(':').unwrap_or((rest, ""));
    let mhz = freq.split_whitespace().next()?.parse::<u32>().ok()?;
    let ssid = ssid.replace("\\:", ":").replace("\\\\", "\\");
    Some((mhz, (!ssid.is_empty()).then_some(ssid)))
}

/// Moins d'animations, demandé par `KYBERNOW_REDUCE_MOTION=1` (le réglage
/// d'accessibilité du bureau n'est pas lu).
pub fn reduce_motion() -> bool {
    std::env::var("KYBERNOW_REDUCE_MOTION").is_ok_and(|v| v == "1")
}

/// La sonde de PyroWave (docs/pyrowave-client-linux.md) : un fil au lancement crée le device Vulkan de PyroWave, un
/// décodeur et décode une image de test (comme l'app Mac). `None` tant qu'elle n'a pas fini ; puis décodé ou non.
/// `KYBERNOW_PYROWAVE=0` la coupe (PyroWave indisponible).
///
/// Raspberry Pi (docs/pyrowave-client-pi.md) : Pi 5, 500 et CM5 seulement (V3D 7.1, Mesa v3dv) ; le Pi 4 n'a pas les
/// opérations de sous-groupe, le Pi 3 et le Zero 2 W pas de Vulkan. Sur le Pi 5, la sonde tourne d'abord dans un
/// processus à part (`kybernow --pyrowave-probe`) : un pilote qui plante n'emporte pas l'app ; son résultat est gardé
/// (`pyrowave-probe` dans le dossier de l'app) tant que l'app et le pilote Vulkan ne changent pas. Réussie, elle est
/// refaite dans l'app, pour préparer le device (ses pipelines) avant la première session.
static PYROWAVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

pub fn pyrowave_probe_start() {
    if std::env::var("KYBERNOW_PYROWAVE").is_ok_and(|v| v == "0") {
        log::info!("PyroWave : indisponible (KYBERNOW_PYROWAVE=0)");
        let _ = PYROWAVE.set(false);
        return;
    }
    let pi = pi();
    if let Some(p) = &pi
        && p.generation < 5
    {
        let why = if p.generation == 4 { "pas les opérations de sous-groupe de Vulkan (V3D 4.2)" } else { "pas de Vulkan" };
        log::info!("PyroWave : indisponible sur {} ({why} ; Raspberry Pi 5 seulement)", p.model);
        let _ = PYROWAVE.set(false);
        return;
    }
    let _ = std::thread::Builder::new().name("kybernow-pyrowave".into()).spawn(move || {
        let started = Instant::now();
        if pi.is_some() {
            let (ok, gpu, err, kept) = pyrowave_probe_apart();
            if !ok {
                log::info!("PyroWave : indisponible ({err}{}) ; sonde à part{} : {} ms", if gpu.is_empty() { String::new() } else { format!(", {gpu}") }, if kept { " (gardée)" } else { "" }, started.elapsed().as_millis());
                let _ = PYROWAVE.set(false);
                return;
            }
            log::info!("PyroWave : la sonde à part a réussi{} ({gpu})", if kept { " (gardée)" } else { "" });
        }
        let (ok, gpu, err) = pyrowave_probe_here();
        if ok {
            log::info!("PyroWave : prêt sur {gpu} (sonde : {} ms)", started.elapsed().as_millis());
        } else {
            log::info!("PyroWave : indisponible ({err}{}) ; sonde : {} ms", if gpu.is_empty() { String::new() } else { format!(", {gpu}") }, started.elapsed().as_millis());
        }
        let _ = PYROWAVE.set(ok);
    });
}

/// La sonde dans ce processus : (décodé, carte, raison).
fn pyrowave_probe_here() -> (bool, String, String) {
    let mut gpu = [0 as c_char; 320];
    let mut err = [0 as c_char; 400];
    let ok = unsafe { kn_pw_probe(gpu.as_mut_ptr(), gpu.len() as c_int, err.as_mut_ptr(), err.len() as c_int) } == 1;
    let text = |b: &[c_char]| unsafe { std::ffi::CStr::from_ptr(b.as_ptr()) }.to_string_lossy().into_owned();
    (ok, text(&gpu), text(&err))
}

/// `kybernow --pyrowave-probe` : la sonde seule. Écrit « ok », la carte et la raison, une par ligne, et rend 0 si
/// PyroWave est décodé (1 sinon).
pub fn pyrowave_probe_child() -> i32 {
    let (ok, gpu, err) = pyrowave_probe_here();
    println!("{}\n{gpu}\n{err}", if ok { "ok" } else { "no" });
    if ok { 0 } else { 1 }
}

/// Ce qui fait changer le résultat de la sonde du Pi : la version de l'app (et de sa bibliothèque PyroWave) et le
/// pilote Vulkan installé (les fichiers ICD et `libvulkan_broadcom.so`, taille et date).
fn pyrowave_probe_key() -> String {
    let mut parts = vec![env!("CARGO_PKG_VERSION").to_string()];
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir("/usr/share/vulkan/icd.d").map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    files.sort();
    files.push("/usr/lib/aarch64-linux-gnu/libvulkan_broadcom.so".into());
    for f in files {
        if let Ok(m) = std::fs::metadata(&f) {
            let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
            parts.push(format!("{}:{}:{t}", f.display(), m.len()));
        }
    }
    parts.join(" ")
}

/// La sonde du Raspberry Pi dans un processus à part, ou son résultat gardé : (décodé, carte, raison, gardé).
fn pyrowave_probe_apart() -> (bool, String, String, bool) {
    let key = pyrowave_probe_key();
    let path = crate::model::Store::dir().join("pyrowave-probe");
    if let Ok(text) = std::fs::read_to_string(&path) {
        let mut l = text.lines();
        if l.next() == Some(key.as_str()) {
            let ok = l.next() == Some("ok");
            return (ok, l.next().unwrap_or("").into(), l.next().unwrap_or("").into(), true);
        }
    }
    let Ok(exe) = std::env::current_exe() else { return (false, String::new(), "exécutable introuvable".into(), false) };
    let child = std::process::Command::new(exe).arg("--pyrowave-probe").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn();
    let Ok(mut child) = child else { return (false, String::new(), "sonde non lancée".into(), false) };
    // La création du device compile les pipelines : quelques secondes au plus ; au-delà de 30 s, abandon (pas gardé).
    let limit = Instant::now() + Duration::from_secs(30);
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) if Instant::now() < limit => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let Some(status) = status else { return (false, String::new(), "sonde trop longue (30 s)".into(), false) };
    let mut out = String::new();
    if let Some(mut so) = child.stdout.take() {
        use std::io::Read;
        let _ = so.read_to_string(&mut out);
    }
    let mut l = out.lines();
    let first = l.next().unwrap_or("");
    let (gpu, mut err) = (l.next().unwrap_or("").to_string(), l.next().unwrap_or("").to_string());
    let ok = status.success() && first == "ok";
    if !ok && first.is_empty() {
        // Plantée (pilote) : gardé aussi, le même pilote planterait encore.
        err = format!("sonde arrêtée ({status})");
    }
    let _ = std::fs::write(&path, format!("{key}\n{}\n{gpu}\n{err}\n", if ok { "ok" } else { "no" }));
    (ok, gpu, err, false)
}

/// Le résultat de la sonde, s'il est là.
pub fn pyrowave() -> Option<bool> {
    PYROWAVE.get().copied()
}

/// Cet appareil joint `address` par un câble Ethernet (docs/link-ui.md, « PyroWave » : la règle d'« Auto ») :
/// l'interface que le système prend pour l'atteindre (l'adresse locale d'une socket UDP « connectée », sans rien
/// envoyer) est filaire (ni Wi-Fi, ni tunnel) et active. Sans route connue, le réseau de l'appareil (`net()`).
pub fn wired_to(address: &str, port: u16) -> bool {
    use std::net::{ToSocketAddrs, UdpSocket};
    let local = (address, port.max(1))
        .to_socket_addrs()
        .ok()
        .and_then(|mut a| a.next())
        .and_then(|remote| {
            let bind = if remote.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" };
            let s = UdpSocket::bind(bind).ok()?;
            s.connect(remote).ok()?;
            s.local_addr().ok()
        })
        .map(|a| a.ip());
    let Some(ip) = local else { return net().kind == NetKind::Ethernet };
    if ip.is_loopback() {
        return true;
    }
    match interface_of(ip) {
        Some(name) => {
            let path = std::path::Path::new("/sys/class/net").join(&name);
            let wifi = path.join("wireless").exists() || path.join("phy80211").exists() || name.starts_with("wl");
            // ARPHRD_ETHER (1) : Ethernet ; les tunnels (WireGuard, Tailscale) et le reste ont d'autres types.
            let ether = std::fs::read_to_string(path.join("type")).is_ok_and(|t| t.trim() == "1");
            let up = std::fs::read_to_string(path.join("operstate")).is_ok_and(|s| matches!(s.trim(), "up" | "unknown"));
            let virtual_if = name.starts_with("docker") || name.starts_with("veth") || name.starts_with("virbr") || name.starts_with("tailscale") || name.starts_with("wg");
            let wired = !wifi && ether && up && !virtual_if;
            log::info!("réseau : {address} par {name} ({ip}) : {}", if wired { "câble" } else { "sans câble" });
            wired
        }
        None => net().kind == NetKind::Ethernet,
    }
}

/// Le nom de l'interface qui porte l'adresse locale `ip` (getifaddrs).
fn interface_of(ip: std::net::IpAddr) -> Option<String> {
    let mut list: *mut libc::ifaddrs = std::ptr::null_mut();
    if unsafe { libc::getifaddrs(&mut list) } != 0 {
        return None;
    }
    let mut found = None;
    let mut cur = list;
    while !cur.is_null() {
        let ifa = unsafe { &*cur };
        cur = ifa.ifa_next;
        if ifa.ifa_addr.is_null() {
            continue;
        }
        let family = unsafe { (*ifa.ifa_addr).sa_family } as i32;
        let addr = match family {
            libc::AF_INET => {
                let sin = unsafe { &*(ifa.ifa_addr as *const libc::sockaddr_in) };
                std::net::IpAddr::from(u32::from_be(sin.sin_addr.s_addr).to_be_bytes())
            }
            libc::AF_INET6 => {
                let sin6 = unsafe { &*(ifa.ifa_addr as *const libc::sockaddr_in6) };
                std::net::IpAddr::from(sin6.sin6_addr.s6_addr)
            }
            _ => continue,
        };
        if addr == ip {
            found = Some(unsafe { std::ffi::CStr::from_ptr(ifa.ifa_name) }.to_string_lossy().into_owned());
            break;
        }
    }
    unsafe { libc::freeifaddrs(list) };
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pi_hevc_decoder_names() {
        // Noyaux 6.1 à 6.6 et noyaux récents (6.12, 6.18) de Raspberry Pi OS.
        assert!(is_pi_hevc("rpivid"));
        assert!(is_pi_hevc("rpi-hevc-dec"));
        // Les autres nœuds V4L2 d'un Pi : ISP, H.264, webcam.
        for n in ["pispbe-output", "bcm2835-codec-decode", "rp1-cfe-csi2_ch0", "HD Pro Webcam C920"] {
            assert!(!is_pi_hevc(n), "{n}");
        }
    }
}
