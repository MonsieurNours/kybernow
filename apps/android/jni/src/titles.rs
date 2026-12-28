//! Jeux et apps à l'accueil pour l'app Android (docs/titres.md) : un seul appel,
//! en JSON, décrit par `kybernow_core::titles::call_json`, comme le pont C
//! (`apps/apple/src/titles.rs`) ; ce que devient le titre choisi arrive par
//! `SessionListener.onTitle` (session.rs).

use jni::objects::{JClass, JString};
use jni::sys::{jlong, jstring};

use crate::exports::{Env, console, give, string};

/// `h` : la console, ou 0 pour les appels qui ne joignent pas l'ordinateur.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_titles(mut env: Env, _: JClass, h: jlong, call: JString) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let call = string(&mut env, &call);
        let s = kybernow_core::titles::call_json(console(h), &call);
        give(&mut env, &s)
    })
}
