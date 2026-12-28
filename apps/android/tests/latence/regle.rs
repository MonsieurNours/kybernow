//! La règle de l'app (`jni/src/pacing.rs`), telle quelle, pour le banc : une bibliothèque sans autre dépendance.
#[path = "../../jni/src/pacing.rs"]
#[allow(dead_code)]
mod pacing;

use std::ffi::c_void;
use std::sync::Mutex;

static RULE: Mutex<Option<pacing::Pacing>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub extern "C" fn Java_kn_banc_Regle_ecran(_: *const c_void, _: *const c_void, at: i64, period: f64, television: u8) {
    pacing::set_screen(at, period, television != 0);
}

/// Montrer l'image ?
#[unsafe(no_mangle)]
pub extern "C" fn Java_kn_banc_Regle_montrer(_: *const c_void, _: *const c_void, now: i64) -> u8 {
    u8::from(RULE.lock().unwrap().get_or_insert_with(Default::default).next(now, pacing::screen(now), pacing::television()) != pacing::Show::Skip)
}
