//! « L'ordinateur » pour les apps Apple (docs/droits.md) : ce que cet appareil
//! peut faire, les réglages (`/api/computer/*`), les fichiers (icônes, vidéos),
//! les mises à jour de la Station loin de chez soi, et « Essayer le réveil ».
//! Les réponses en JSON sont celles du cœur (`computer::bridge`), les mêmes que
//! pour Android.

use std::ffi::{c_char, c_void};
use std::path::PathBuf;

use kybernow_core::computer::{Download, SettingsError, bridge};
use kybernow_core::{i18n, station_offer, wake};
use serde_json::{Value, json};

use crate::{KN_ERROR, KN_OK, KnConsole, give, text};

/// D'après `info_json` (`kn_console_info`) : `{"settings": "open" | "lent" |
/// "not_trusted" | "invited" | "station_too_old", "text", "restart", "update",
/// "lend", "startup_off"}`. `text` : pourquoi les rubriques de l'ordinateur
/// sont verrouillées ; `startup_off` : à lire avant de couper « Démarrer la
/// Station avec l'ordinateur ». Montrer d'après ceci, jamais d'après `role`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_computer_rights(info_json: *const c_char) -> *mut c_char {
    kybernow_core::ffi_guard!(null => { give(bridge::rights_json(&text(info_json), i18n::current())) })
}

/// Un appel de `/api/computer/*` : `path` après `/api/computer/`, vide pour
/// tous les réglages (`GET`) ; `body`, du JSON, ou vide. Rend `{"ok": true,
/// "value": …}`, ou `{"ok": false, "kind", "text", "locked", "device",
/// "seconds"}` : `text` à montrer tel quel ; `kind` `confirm` : refaire
/// l'appel avec `"confirm": true` une fois l'accord donné ; `locked` : relire
/// `kn_console_info`. Bloquant (20 s au plus), hors du fil principal.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_console_computer(c: *const KnConsole, method: *const c_char, path: *const c_char, body: *const c_char) -> *mut c_char {
    kybernow_core::ffi_guard!(null => {
        let Some(c) = (unsafe { c.as_ref() }) else { return std::ptr::null_mut() };
        give(c.0.computer_json(&text(method), &text(path), &text(body), i18n::current()))
    })
}

/// L'icône (PNG) d'une app du catalogue : `name`, son champ `icon`. Octets à
/// rendre par `kn_bytes_free` ; `KN_ERROR` : pas d'icône.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_console_app_icon(c: *const KnConsole, name: *const c_char, data: *mut *mut u8, len: *mut usize) -> i32 {
    kybernow_core::ffi_guard!(crate::KN_ERROR => {
        let Some(c) = (unsafe { c.as_ref() }) else { return KN_ERROR };
        if data.is_null() || len.is_null() {
            return KN_ERROR;
        }
        match c.0.app_icon(&text(name)) {
            Ok(bytes) if !bytes.is_empty() => {
                let bytes = bytes.into_boxed_slice();
                unsafe {
                    *len = bytes.len();
                    *data = Box::into_raw(bytes).cast();
                }
                KN_OK
            }
            _ => KN_ERROR,
        }
    })
}

/// Avancement d'un téléchargement (octets reçus, taille) ; faux : arrêter.
/// Appelé sur le fil de l'appel.
pub type KnProgressCb = Option<unsafe extern "C" fn(ud: *mut c_void, received: u64, total: u64) -> bool>;

/// Télécharge une vidéo de « Dernières vidéos » : `name`, le champ `name` de
/// `files` dans `GET recordings` ; `to`, le chemin du fichier, qui n'apparaît
/// qu'entier. Rend la réponse de `kn_console_computer`, `value` à `done` ou
/// `stopped`. Bloque tout le temps du transfert : sur un fil à part.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_console_recording_download(c: *const KnConsole, name: *const c_char, to: *const c_char, progress: KnProgressCb, ud: *mut c_void) -> *mut c_char {
    kybernow_core::ffi_guard!(null => {
        let Some(c) = (unsafe { c.as_ref() }) else { return std::ptr::null_mut() };
        let r = c.0.download_recording(&text(name), &PathBuf::from(text(to)), |received, total| progress.is_none_or(|p| unsafe { p(ud, received, total) }));
        give(bridge::reply_json(download(r), i18n::current()))
    })
}

fn download(r: Result<Download, SettingsError>) -> Result<Value, SettingsError> {
    r.map(|d| json!(if d == Download::Done { "done" } else { "stopped" }))
}

/// Les mises à jour de la Station « Hors de chez vous » : `c`, la console par le
/// relais ; `memory_json`, ce que l'app garde pour cet ordinateur (comme
/// `kn_station_offer_evaluate`). Rend `{"station", "can_update", "memory"}` :
/// `station`, l'annonce à garder et à donner à `kn_station_offer_evaluate`, ou
/// nul (rien de neuf : garder l'ancienne) ; `can_update`, vrai si cet appareil
/// peut l'installer d'ici ; `memory`, à garder. Une lecture par jour au plus :
/// l'app peut appeler à chaque passage. Jamais en session ; bloquant.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_console_station_away(c: *const KnConsole, memory_json: *const c_char, app_version: *const c_char) -> *mut c_char {
    kybernow_core::ffi_guard!(null => {
        let Some(c) = (unsafe { c.as_ref() }) else { return std::ptr::null_mut() };
        give(station_offer::look_away_json(&c.0, &text(memory_json), &text(app_version)))
    })
}

/// « Essayer le réveil » : `targets_json` et `name`, comme pour `kn_wake` ;
/// `by`, l'ordinateur allumé qui envoie la demande, et lui seul. Rend la
/// réponse de `kn_wake`. 16 s au plus, hors du fil principal.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_wake_from(targets_json: *const c_char, name: *const c_char, by: *const KnConsole) -> *mut c_char {
    kybernow_core::ffi_guard!(null => {
        let Some(by) = (unsafe { by.as_ref() }) else { return std::ptr::null_mut() };
        give(wake::from(&wake::targets_from_json(&text(targets_json)), &by.0).to_json(i18n::current(), &text(name)).to_string())
    })
}
