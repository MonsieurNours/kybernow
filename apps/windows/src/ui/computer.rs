//! Les réglages de l'ordinateur lui-même, depuis un appareil de confiance (docs/droits.md) : l'app demande à la
//! Station ce qu'elle ouvre et lui envoie ce qui change. La Station décide seule ; ici, aucun droit n'est supposé.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use kybernow_core::computer::Download;
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

use super::{UiState, console_for};
use crate::i18n::{self, t};
use crate::sync::Locked;

/// Ce que cet appareil peut faire de l'ordinateur, d'après son dernier `info`.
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
    let info = app.state::<UiState>().live.locked().get(&id).and_then(|l| l.info.clone());
    let access = info.as_ref().map(|i| i.settings_access());
    Rights {
        kind: access.map_or("", |a| a.kind()),
        text: access.map(|a| a.text(i18n::lang())).unwrap_or_default(),
        restart: info.as_ref().is_some_and(|i| i.can_restart()),
        update: info.as_ref().is_some_and(|i| i.can_update()),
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
    let c = app.state::<UiState>().with_store(|s| s.get(&id).cloned()).ok_or_else(|| Refusal { kind: "other", text: t("errors.unknown_computer", &[]) })?;
    console_for(&c).computer_call(&method, &path, body.as_ref()).map_err(|e| Refusal { kind: e.kind(), text: e.text(i18n::lang()) })
}

// MARK: - Vidéos

/// Vidéos › KyberNow de ce PC : ce qui s'y télécharge garde le nom que l'ordinateur lui a donné.
fn videos_dir() -> Option<PathBuf> {
    crate::shell::videos_folder().map(|d| d.join("KyberNow"))
}

/// Le fichier d'une vidéo ici. Un nom de fichier seul, sans chemin ni caractère réservé de Windows.
fn local_file(name: &str) -> Option<PathBuf> {
    let plain = !name.is_empty() && name.to_ascii_lowercase().ends_with(".mp4") && !name.chars().any(|c| c.is_control() || r#"\/:*?"<>|"#.contains(c));
    (plain && Path::new(name).file_name().is_some_and(|f| f == name)).then(|| videos_dir().map(|d| d.join(name)))?
}

/// Les téléchargements en cours : un par ordinateur, que la page peut arrêter.
fn running() -> &'static Mutex<HashMap<String, Arc<AtomicBool>>> {
    static R: OnceLock<Mutex<HashMap<String, Arc<AtomicBool>>>> = OnceLock::new();
    R.get_or_init(Mutex::default)
}

/// Les vidéos de l'ordinateur déjà sur ce PC : elles se lisent.
#[tauri::command(async)]
pub fn recordings_here() -> Vec<String> {
    let Some(files) = videos_dir().and_then(|d| std::fs::read_dir(d).ok()) else { return Vec::new() };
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
    let to = local_file(&name).ok_or_else(refused)?;
    let c = app.state::<UiState>().with_store(|s| s.get(&id).cloned()).ok_or_else(refused)?;
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let stop = Arc::new(AtomicBool::new(false));
    if let Some(before) = running().locked().insert(id.clone(), stop.clone()) {
        before.store(true, Ordering::Relaxed);
    }
    let (mut said, mut had, mut moved) = (Instant::now() - Duration::from_secs(1), 0, Instant::now());
    let done = console_for(&c).download_recording(&name, &to, |got, total| {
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
    done.map(|d| d == Download::Done).map_err(|e| e.text(i18n::lang()))
}

#[tauri::command]
pub fn recording_stop(id: String) {
    if let Some(s) = running().locked().get(&id) {
        s.store(true, Ordering::Relaxed);
    }
}

/// « Lire » : le lecteur vidéo de Windows, pour une vidéo déjà sur ce PC.
#[tauri::command(async)]
pub fn recording_open(name: String) -> Result<(), String> {
    let file = local_file(&name).filter(|f| f.is_file()).ok_or_else(|| t("errors.unknown_computer", &[]))?;
    crate::shell::open_file(&file)
}

// MARK: - Version

/// « Rechercher » une nouvelle version de la Station : elle vérifie tout de suite, et l'accueil suit.
#[tauri::command(async)]
pub fn station_check(app: AppHandle, id: String) -> Result<(), String> {
    let c = app.state::<UiState>().with_store(|s| s.get(&id).cloned()).ok_or_else(|| t("errors.unknown_computer", &[]))?;
    console_for(&c).station_check().map_err(|e| e.text(i18n::lang()))?;
    super::poll_now(app, id)
}

// MARK: - Réveil par un autre ordinateur (docs/reveil.md)

/// « Essayer le réveil » : la demande part de l'ordinateur `by`, et de lui seul.
#[tauri::command(async)]
pub fn wake_from(app: AppHandle, id: String, by: String) -> Result<String, String> {
    let by = app.state::<UiState>().with_store(|s| s.get(&by).cloned()).ok_or_else(|| t("errors.unknown_computer", &[]))?;
    super::wake_with(&app, id, |targets| kybernow_core::wake::from(targets, &console_for(&by)))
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
