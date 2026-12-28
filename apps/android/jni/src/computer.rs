//! « L'ordinateur » pour l'app Android (docs/droits.md), dans `ComputerNative` :
//! les mêmes fonctions que le pont C (`apps/apple/src/computer.rs`), les mêmes
//! réponses en JSON (`computer::bridge`).

use std::path::PathBuf;

use jni::objects::{JByteArray, JClass, JObject, JString, JValue};
use jni::sys::{jlong, jstring};

use kybernow_core::computer::{bridge, Download};
use kybernow_core::{i18n, station_offer, wake};

use crate::exports::{console, give, string, Env};

/// D'après la réponse de `consoleInfo` : ce que cet appareil peut faire
/// (`bridge::rights_json`). Pur, sans réseau.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_ComputerNative_rights(mut env: Env, _: JClass, info: JString) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let info = string(&mut env, &info);
        give(&mut env, &bridge::rights_json(&info, i18n::current()))
    })
}

/// Un appel de `/api/computer/*` (`Console::computer_json`). Bloquant (20 s au plus).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_ComputerNative_call(mut env: Env, _: JClass, h: jlong, method: JString, path: JString, body: JString) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let Some(c) = console(h) else { return std::ptr::null_mut() };
        let (method, path, body) = (string(&mut env, &method), string(&mut env, &path), string(&mut env, &body));
        give(&mut env, &c.computer_json(&method, &path, &body, i18n::current()))
    })
}

/// L'icône (PNG) d'une app du catalogue ; vide s'il n'y en a pas. Bloquant.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_ComputerNative_appIcon<'a>(mut env: Env<'a>, _: JClass, h: jlong, name: JString) -> JByteArray<'a> {
    kybernow_core::ffi_guard!({
        let Some(c) = console(h) else { return JByteArray::default() };
        let name = string(&mut env, &name);
        c.app_icon(&name).ok().and_then(|b| env.byte_array_from_slice(&b).ok()).unwrap_or_default()
    })
}

/// Télécharge une vidéo vers `to`, qui n'apparaît qu'entier. `progress` :
/// `DownloadProgress.onProgress(reçu, total)`, faux pour arrêter, sur le fil de
/// l'appel. `value` : `done` ou `stopped`. Bloque tout le temps du transfert.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_ComputerNative_downloadRecording(mut env: Env, _: JClass, h: jlong, name: JString, to: JString, progress: JObject) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let Some(c) = console(h) else { return std::ptr::null_mut() };
        let (name, to) = (string(&mut env, &name), string(&mut env, &to));
        let r = c.download_recording(&name, &PathBuf::from(to), |received, total| {
            let go = env.call_method(&progress, "onProgress", "(JJ)Z", &[JValue::Long(received as jlong), JValue::Long(total as jlong)]).and_then(|v| v.z());
            go.unwrap_or_else(|_| {
                let _ = env.exception_clear();
                false
            })
        });
        let r = r.map(|d| serde_json::json!(if d == Download::Done { "done" } else { "stopped" }));
        give(&mut env, &bridge::reply_json(r, i18n::current()))
    })
}

/// Les mises à jour de la Station « Hors de chez vous »
/// (`station_offer::look_away`) : `h`, la console par le relais. Bloquant.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_ComputerNative_stationAway(mut env: Env, _: JClass, h: jlong, memory: JString, app_version: JString) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let Some(c) = console(h) else { return std::ptr::null_mut() };
        let (memory, version) = (string(&mut env, &memory), string(&mut env, &app_version));
        give(&mut env, &station_offer::look_away_json(c, &memory, &version))
    })
}

/// « Essayer le réveil » par l'ordinateur de `by`, et lui seul (`wake::from`) ;
/// la réponse de `Native.wake`. 16 s au plus.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_ComputerNative_wakeFrom(mut env: Env, _: JClass, targets_json: JString, name: JString, by: jlong) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let Some(by) = console(by) else { return std::ptr::null_mut() };
        let (targets, name) = (string(&mut env, &targets_json), string(&mut env, &name));
        give(&mut env, &wake::from(&wake::targets_from_json(&targets), by).to_json(i18n::current(), &name).to_string())
    })
}
