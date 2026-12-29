//! Les réglages de l'ordinateur lui-même, depuis un appareil de confiance (docs/droits.md) : l'app demande à la
//! Station ce qu'elle ouvre et lui envoie ce qui change. La Station décide seule ; ici, aucun droit n'est supposé.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use kybernow_core::computer::Download;
use kybernow_core::console::Info;
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

use super::{UiState, console_of};
use crate::i18n::{self, t};
use crate::sync::Locked;

/// Ce que cet appareil peut faire de l'ordinateur, d'après son `info`, relu à chaque demande : un droit donné ou repris
/// dans Admin se voit tout de suite.
#[derive(Serialize)]
pub struct Rights {
    /// `open`, `lent`, `not_trusted`, `invited`, `station_too_old`, ou vide tant qu'il n'a pas répondu.
    kind: &'static str,
    /// Pourquoi les rubriques sont fermées, dit par le cœur.
    text: String,
    restart: bool,
    update: bool,
    /// À lire avant de couper « Démarrer la Station avec l'ordinateur ».
    startup_off: String,
}

#[tauri::command(async)]
pub fn computer_rights(app: AppHandle, id: String) -> Rights {
    let info = super::read_info(&app, &id).or_else(|| app.state::<UiState>().live.locked().get(&id).filter(|l| !l.away).and_then(|l| l.info.clone()));
    let access = info.as_ref().map(|i| i.settings_access());
    let far = info.as_ref().filter(|_| super::computer_via_relay(&app, &id)).map(super::far_of);
    let may = |here: fn(&Info) -> bool, there: fn(&super::Far) -> bool| far.as_ref().map_or(info.as_ref().is_some_and(here), there);
    Rights {
        kind: access.map_or("", |a| a.kind()),
        text: access.map(|a| a.text(i18n::lang())).unwrap_or_default(),
        restart: may(|i| i.can_restart(), |f| f.restart),
        update: may(|i| i.can_update(), |f| f.update),
        startup_off: kybernow_core::computer::startup_off_warning(i18n::lang()),
    }
}

/// Un refus : son nom stable et sa phrase, à montrer telle quelle.
#[derive(Serialize)]
pub struct Refusal {
    kind: &'static str,
    text: String,
}

/// Une route de `/api/computer` (docs/droits.md, « Routes ») : tout lire (`GET`, chemin vide), changer un réglage.
#[tauri::command(async)]
pub fn computer_call(app: AppHandle, id: String, method: String, path: String, body: Option<Value>) -> Result<Value, Refusal> {
    let method = match method.as_str() {
        "GET" | "PUT" | "POST" | "DELETE" => method,
        _ => return Err(Refusal { kind: "invalid", text: String::new() }),
    };
    let console = console_of(&app, &id).map_err(|text| Refusal { kind: "other", text })?;
    console.computer_call(&method, &path, body.as_ref()).map_err(|e| Refusal { kind: e.kind(), text: e.text(i18n::lang()) })
}

// MARK: - Vidéos

/// Un caractère que Windows refuse dans un nom, ou qui le ferait lire à l'envers.
fn odd(c: char) -> bool {
    c.is_control() || r#"\/:*?"<>|"#.contains(c) || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Le dossier d'un ordinateur : son nom, et le début de son empreinte si un autre porte le même.
fn folder_name(name: &str, fingerprint: Option<&str>, others: &[&str]) -> String {
    let clean = |n: &str| n.chars().map(|c| if odd(c) { ' ' } else { c }).collect::<String>().trim_matches([' ', '.']).to_string();
    let plain = clean(name);
    // CON, NUL, COM1… : des appareils pour Windows, jamais des dossiers.
    let device = |n: &str| {
        let n = n.split('.').next().unwrap_or_default().trim().to_ascii_uppercase();
        ["CON", "PRN", "AUX", "NUL"].contains(&n.as_str()) || (n.len() == 4 && (n.starts_with("COM") || n.starts_with("LPT")))
    };
    let twin = others.iter().any(|o| clean(o).to_lowercase() == plain.to_lowercase());
    let mark: String = fingerprint.unwrap_or_default().chars().filter(char::is_ascii_alphanumeric).take(4).collect::<String>().to_uppercase();
    match (plain.is_empty() || device(&plain), twin) {
        (true, _) => format!("KyberNow {mark}").trim_end().to_string(),
        (false, true) => format!("{plain} ({mark})"),
        (false, false) => plain,
    }
}

/// Vidéos › KyberNow › {ordinateur} de ce PC : deux ordinateurs peuvent donner le même nom à une vidéo.
fn videos_dir(app: &AppHandle, id: &str) -> Option<PathBuf> {
    let folder = app.state::<UiState>().with_store(|s| {
        let c = s.get(id)?;
        let others: Vec<&str> = s.computers.iter().filter(|o| o.id != id).map(|o| o.name.as_str()).collect();
        Some(folder_name(&c.name, c.fingerprint.as_deref(), &others))
    })?;
    crate::shell::videos_folder().map(|d| d.join("KyberNow").join(folder))
}

/// Le nom d'une vidéo, tel que l'ordinateur le donne : un nom de fichier seul, en `.mp4`.
fn video_name(name: &str) -> bool {
    !name.starts_with('.') && name.to_ascii_lowercase().ends_with(".mp4") && !name.chars().any(odd) && Path::new(name).file_name().is_some_and(|f| f == name)
}

/// Les premiers octets d'un MP4 : une boîte `ftyp`. Le contenu vient de l'ordinateur, comme son nom.
fn is_video(head: &[u8]) -> bool {
    head.get(4..8) == Some(b"ftyp")
}

fn holds_video(file: &Path) -> bool {
    let mut head = [0; 8];
    std::fs::File::open(file).and_then(|mut f| f.read_exact(&mut head)).is_ok() && is_video(&head)
}

/// Le fichier d'une vidéo de cet ordinateur, ici.
fn local_file(app: &AppHandle, id: &str, name: &str) -> Option<PathBuf> {
    video_name(name).then(|| videos_dir(app, id).map(|d| d.join(name)))?
}

/// Les téléchargements en cours : un par ordinateur, que la page peut arrêter.
fn running() -> &'static Mutex<HashMap<String, Arc<AtomicBool>>> {
    static R: OnceLock<Mutex<HashMap<String, Arc<AtomicBool>>>> = OnceLock::new();
    R.get_or_init(Mutex::default)
}

/// Les vidéos de l'ordinateur déjà sur ce PC : elles se lisent.
#[tauri::command(async)]
pub fn recordings_here(app: AppHandle, id: String) -> Vec<String> {
    let Some(files) = videos_dir(&app, &id).and_then(|d| std::fs::read_dir(d).ok()) else { return Vec::new() };
    files.flatten().filter_map(|f| f.file_name().into_string().ok()).filter(|n| n.to_ascii_lowercase().ends_with(".mp4")).collect()
}

#[derive(Clone, Serialize)]
struct Progress {
    id: String,
    name: String,
    /// De 0 à 1.
    part: f64,
    /// Plus rien n'arrive depuis un moment : le cœur redemande, la vidéo reprendra.
    waiting: bool,
}

/// Télécharge une vidéo ; faux si on l'a arrêtée. `recording-progress` dit où elle en est.
#[tauri::command(async)]
pub fn recording_download(app: AppHandle, id: String, name: String) -> Result<bool, String> {
    let refused = || t("errors.unknown_computer", &[]);
    let to = local_file(&app, &id, &name).ok_or_else(refused)?;
    let console = console_of(&app, &id)?;
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let stop = Arc::new(AtomicBool::new(false));
    if let Some(before) = running().locked().insert(id.clone(), stop.clone()) {
        before.store(true, Ordering::Relaxed);
    }
    let (mut said, mut had, mut moved) = (Instant::now() - Duration::from_secs(1), 0, Instant::now());
    let done = console.download_recording(&name, &to, |got, total| {
        if got != had {
            (had, moved) = (got, Instant::now());
        }
        if said.elapsed() >= Duration::from_millis(200) || got == total {
            said = Instant::now();
            let part = if total == 0 { 0.0 } else { got as f64 / total as f64 };
            let _ = app.emit_to("main", "recording-progress", Progress { id: id.clone(), name: name.clone(), part, waiting: moved.elapsed() > Duration::from_secs(3) });
        }
        !stop.load(Ordering::Relaxed)
    });
    let mut all = running().locked();
    if all.get(&id).is_some_and(|s| Arc::ptr_eq(s, &stop)) {
        all.remove(&id);
    }
    drop(all);
    let done = done.map_err(|e| e.text(i18n::lang()))? == Download::Done;
    if done && !holds_video(&to) {
        let _ = std::fs::remove_file(&to);
        return Err(t("errors.not_a_video", &[]));
    }
    Ok(done)
}

#[tauri::command]
pub fn recording_stop(id: String) {
    if let Some(s) = running().locked().get(&id) {
        s.store(true, Ordering::Relaxed);
    }
}

/// « Lire » : le lecteur vidéo de Windows, pour une vidéo déjà sur ce PC.
#[tauri::command(async)]
pub fn recording_open(app: AppHandle, id: String, name: String) -> Result<(), String> {
    let file = local_file(&app, &id, &name).filter(|f| f.is_file() && holds_video(f)).ok_or_else(|| t("errors.not_a_video", &[]))?;
    crate::shell::open_file(&file)
}

// MARK: - Version

/// « Rechercher » une nouvelle version de la Station : elle vérifie tout de suite, et l'accueil suit.
#[tauri::command(async)]
pub fn station_check(app: AppHandle, id: String) -> Result<(), String> {
    console_of(&app, &id)?.station_check().map_err(|e| e.text(i18n::lang()))?;
    super::read_info(&app, &id);
    super::poll_now(app, id)
}

// MARK: - Réveil par un autre ordinateur (docs/reveil.md)

/// « Essayer le réveil » : la demande part de l'ordinateur `by`, et de lui seul.
#[tauri::command(async)]
pub fn wake_from(app: AppHandle, id: String, by: String) -> Result<String, String> {
    let by = console_of(&app, &by)?;
    super::wake_with(&app, id, |targets| kybernow_core::wake::from(targets, &by))
}

/// « Réveillé par » pendant que l'ordinateur dort : ce qui vaut, le choix qui attend son retour (`text`), et les
/// ordinateurs de cette app qui pourraient l'appeler. Nul : il n'a jamais rien donné pour l'être.
#[tauri::command(async)]
pub fn wake_choice(app: AppHandle, id: String) -> Value {
    app.state::<UiState>().with_store(|s| {
        let Some(c) = s.get(&id) else { return Value::Null };
        let mut v = kybernow_core::wake::choice_json(&c.wake, i18n::lang(), &c.name);
        if let Some(o) = v.as_object_mut() {
            let others = s.computers.iter().filter(|x| x.id != id && x.account.is_none());
            let others = others.filter_map(|x| Some(serde_json::json!({ "id": kybernow_core::wake::station_id(x.fingerprint.as_deref()?)?, "name": x.name })));
            o.insert("computers".into(), others.collect());
        }
        v
    })
}

/// Le choix part au retour de l'ordinateur ; d'ici là, il est gardé avec ses cartes.
#[tauri::command(async)]
pub fn wake_choose(app: AppHandle, id: String, by: Option<String>) -> Value {
    app.state::<UiState>().with_store(|s| {
        if s.get_mut(&id).is_some_and(|c| kybernow_core::wake::choose(&mut c.wake, by.as_deref())) {
            s.save();
        }
    });
    wake_choice(app, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_video_et_rien_d_autre() {
        assert!(video_name("2026-12-28 21-14.mp4") && video_name("A.MP4"));
        for no in ["", ".mp4", "a.exe", "a.mp4.exe", "..\\a.mp4", "a/b.mp4", "a:b.mp4", "a\u{202e}4pm.mp4"] {
            assert!(!video_name(no), "{no:?}");
        }
        assert!(is_video(b"\0\0\0\x18ftypisom") && !is_video(b"MZ\x90\0\x03\0\0\0") && !is_video(b"ftyp"));
    }

    #[test]
    fn un_dossier_par_ordinateur() {
        assert_eq!(folder_name("PC du bureau", Some("7C:41:E0"), &["PC du salon"]), "PC du bureau");
        assert_eq!(folder_name("PC du bureau", Some("7C:41:E0"), &["pc du bureau"]), "PC du bureau (7C41)");
        assert_eq!(folder_name("..\\Bureau/1.", None, &[]), "Bureau 1");
        for no in ["", "...", "nul", "COM1", "con.txt"] {
            assert_eq!(folder_name(no, Some("7C:41"), &[]), "KyberNow 7C41", "{no:?}");
        }
    }
}
