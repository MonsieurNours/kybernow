//! Les appareils proches pour les apps Apple (docs/ecran-en-plus.md) : un seul
//! appel en JSON (`kybernow_core::near::call_json`), et l'attente des demandes
//! tant que l'app est au premier plan. La session de l'appareil devenu écran
//! s'ouvre par `kn_session_start`, avec `near` : la réponse d'`open`.

use std::ffi::{CString, c_char, c_void};
use std::sync::Arc;

use kybernow_core::near::{Computer, Hello, Listener, News, Watch};

use crate::{KnConsole, Owner, give, text};

/// `c` peut être nul pour les appels qui ne joignent pas l'ordinateur. Réponse à
/// libérer (`kn_string_free`) : `{"code": 0, "value"}` ou `{"code": 1, "error",
/// "kind"}`. Bloquant, hors du fil principal.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_near(c: *const KnConsole, call_json: *const c_char) -> *mut c_char {
    kybernow_core::ffi_guard!(null => {
        give(kybernow_core::near::call_json(unsafe { c.as_ref() }.map(|c| &*c.0), &text(call_json)))
    })
}

/// Du nouveau de l'ordinateur `computer`, sur un fil du cœur ; `news_json` nul :
/// tout ce que l'app montrait de lui s'enlève.
pub type KnNearCb = Option<unsafe extern "C" fn(userdata: *mut c_void, computer: *const c_char, news_json: *const c_char)>;

struct Said {
    cb: KnNearCb,
    owner: Arc<Owner>,
}

impl Listener for Said {
    fn on_near(&self, computer: &str, news: Option<News>) {
        let Some(cb) = self.cb else { return };
        let computer = CString::new(computer).unwrap_or_default();
        let news = news.and_then(|n| CString::new(serde_json::to_string(&n).ok()?).ok());
        unsafe { cb(self.owner.userdata(), computer.as_ptr(), news.as_ref().map_or(std::ptr::null(), |n| n.as_ptr())) };
    }
}

pub struct KnNearWatch(Watch);

unsafe fn computers(ids: *const *const c_char, consoles: *const *const KnConsole, count: usize) -> Vec<Computer> {
    if ids.is_null() || consoles.is_null() {
        return Vec::new();
    }
    (0..count)
        .filter_map(|i| {
            let console = unsafe { (*consoles.add(i)).as_ref() }?;
            Some(Computer { id: text(unsafe { *ids.add(i) }), console: console.0.clone() })
        })
        .collect()
}

/// Se présente à ces ordinateurs et attend. `hello_json` : `{device, screen:
/// {width, height, refresh, hdr}, can: ["screen", …]}` ; nul s'il est
/// illisible. `release` rend `userdata` après le dernier rappel.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_near_watch_start(
    ids: *const *const c_char,
    consoles: *const *const KnConsole,
    count: usize,
    hello_json: *const c_char,
    cb: KnNearCb,
    userdata: *mut c_void,
    release: Option<unsafe extern "C" fn(userdata: *mut c_void)>,
) -> *mut KnNearWatch {
    kybernow_core::ffi_guard!(null => {
        let owner = Owner::new(userdata, release);
        let Ok(hello) = serde_json::from_str::<Hello>(&text(hello_json)) else { return std::ptr::null_mut() };
        let watch = Watch::start(unsafe { computers(ids, consoles, count) }, hello, Arc::new(Said { cb, owner }));
        Box::into_raw(Box::new(KnNearWatch(watch)))
    })
}

/// L'appareil a changé : son écran, son nom, une session ouverte (`can` vide) ou finie.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_near_watch_present(w: *const KnNearWatch, hello_json: *const c_char) {
    kybernow_core::ffi_guard!({
        if let (Some(w), Ok(hello)) = (unsafe { w.as_ref() }, serde_json::from_str::<Hello>(&text(hello_json))) {
            w.0.present(hello);
        }
    })
}

/// L'app montre qui regarde sa session (`watched` des nouvelles), avec
/// « Arrêter » : sans cela, personne ne peut la regarder.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_near_watch_shows_watchers(w: *const KnNearWatch) {
    kybernow_core::ffi_guard!({
        if let Some(w) = unsafe { w.as_ref() } {
            w.0.shows_watchers();
        }
    })
}

/// La liste des appareils est à l'écran, ou ne l'est plus.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_near_watch_look(w: *const KnNearWatch, on: bool) {
    kybernow_core::ffi_guard!({
        if let Some(w) = unsafe { w.as_ref() } {
            w.0.look(on);
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_near_watch_computers(w: *const KnNearWatch, ids: *const *const c_char, consoles: *const *const KnConsole, count: usize) {
    kybernow_core::ffi_guard!({
        if let Some(w) = unsafe { w.as_ref() } {
            w.0.computers(unsafe { computers(ids, consoles, count) });
        }
    })
}

/// L'écran en plus de l'ordinateur de cette session (`extra.display` des
/// nouvelles), ou 0 : le pointeur qui y passe est caché ici, puis revient.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_session_set_extra_display(s: *const crate::KnSession, display: u32) {
    kybernow_core::ffi_guard!({
        crate::with(s, |s| s.set_extra_display(display));
    })
}

/// L'app n'est plus au premier plan : chaque ordinateur l'apprend tout de suite.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_near_watch_free(w: *mut KnNearWatch) {
    kybernow_core::ffi_guard!({
        if !w.is_null() {
            drop(unsafe { Box::from_raw(w) });
        }
    })
}
