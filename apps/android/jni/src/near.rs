//! Les appareils proches pour l'app Android (docs/ecran-en-plus.md), comme
//! `apps/apple/src/near.rs` : un seul appel en JSON
//! (`kybernow_core::near::call_json`), et l'attente des demandes tant que
//! l'app est au premier plan. La session de l'appareil devenu écran s'ouvre
//! par `sessionStart`, avec `near` : la réponse d'`open`.

use std::sync::Arc;

use jni::objects::{JClass, JLongArray, JObject, JString, JValue};
use jni::sys::{jboolean, jint, jlong, jstring};

use kybernow_core::near::{self, Computer, End, Hello, News, Watch};

use crate::exports::{Env, console, give, handle, shared_console, string};
use crate::jvm::{Listener, jstring_or_null};
use crate::registry::Registry;

static WATCHES: Registry<Watch> = Registry::new();

struct Said(Listener);

impl near::Listener for Said {
    fn on_near(&self, computer: &str, news: Option<News>) {
        let news = news.and_then(|n| serde_json::to_string(&n).ok());
        self.0.with(|env, obj| {
            let c: JObject = env.new_string(computer)?.into();
            let n = jstring_or_null(env, news.as_deref())?;
            self.0.call_void(env, obj, "onNear", "(Ljava/lang/String;Ljava/lang/String;)V", &[JValue::Object(&c), JValue::Object(&n)])
        });
    }
}

/// `ids` : un tableau JSON, dans l'ordre de `handles`.
fn computers(env: &mut Env, ids: &JString, handles: &JLongArray) -> Vec<Computer> {
    let ids: Vec<String> = serde_json::from_str(&string(env, ids)).unwrap_or_default();
    let mut raw = vec![0; env.get_array_length(handles).unwrap_or(0) as usize];
    if env.get_long_array_region(handles, 0, &mut raw).is_err() {
        return Vec::new();
    }
    ids.into_iter().zip(raw).filter_map(|(id, h)| Some(Computer { id, console: shared_console(h)?.clone() })).collect()
}

/// `h` : la console, ou 0 pour les appels qui ne joignent pas l'ordinateur.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_NearNative_call(mut env: Env, _: JClass, h: jlong, call: JString) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let call = string(&mut env, &call);
        let s = near::call_json(console(h), &call);
        give(&mut env, &s)
    })
}

/// Se présente à ces ordinateurs et attend ; 0 si `hello` est illisible.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_NearNative_watch(
    mut env: Env,
    _: JClass,
    ids: JString,
    consoles: JLongArray,
    hello: JString,
    listener: JObject,
) -> jlong {
    kybernow_core::ffi_guard!({
        let Ok(hello) = serde_json::from_str::<Hello>(&string(&mut env, &hello)) else { return 0 };
        let Ok(listener) = Listener::new(&mut env, &listener) else { return 0 };
        let list = computers(&mut env, &ids, &consoles);
        WATCHES.insert(Watch::start(list, hello, Arc::new(Said(listener))))
    })
}

/// L'appareil a changé : son écran, une session ouverte (`can` vide) ou finie.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_NearNative_present(mut env: Env, _: JClass, w: jlong, hello: JString) {
    kybernow_core::ffi_guard!({
        if let (Some(w), Ok(hello)) = (WATCHES.get(w), serde_json::from_str(&string(&mut env, &hello))) {
            w.present(hello);
        }
    })
}

/// La liste des appareils est à l'écran, ou ne l'est plus.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_NearNative_look(_: Env, _: JClass, w: jlong, on: jboolean) {
    kybernow_core::ffi_guard!({
        if let Some(w) = WATCHES.get(w) {
            w.look(on != 0);
        }
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_NearNative_computers(mut env: Env, _: JClass, w: jlong, ids: JString, consoles: JLongArray) {
    kybernow_core::ffi_guard!({
        if let Some(w) = WATCHES.get(w) {
            w.computers(computers(&mut env, &ids, &consoles));
        }
    })
}

/// L'app n'est plus au premier plan : chaque ordinateur l'apprend tout de suite.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_NearNative_free(_: Env, _: JClass, w: jlong) {
    kybernow_core::ffi_guard!({ drop(WATCHES.remove(w)) })
}

/// L'écran en plus de l'ordinateur de cette session (`extra.display` des
/// nouvelles), ou 0 : le pointeur qui y passe est caché ici, puis revient.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_NearNative_sessionExtra(_: Env, _: JClass, session: jlong, display: jint) {
    kybernow_core::ffi_guard!({
        if let Some(h) = handle(session) {
            h.session.set_extra_display(display as u32);
        }
    })
}

/// La fin d'un écran en plus, avec le mot du contrat (`session`, `stopped`…), avant le dernier état de la session.
pub(crate) fn tell_end(listener: &Listener, end: End) {
    let word = serde_json::to_value(end).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
    listener.with(|env, obj| {
        let w: JObject = env.new_string(&word)?.into();
        listener.call_void(env, obj, "onNearEnd", "(Ljava/lang/String;)V", &[JValue::Object(&w)])
    });
}
