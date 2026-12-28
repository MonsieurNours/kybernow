//! Jeux et apps à l'accueil pour les apps Apple (docs/titres.md) : un seul appel,
//! en JSON, décrit par `kybernow_core::titles::call_json` ; ce que devient le
//! titre choisi arrive par le rappel `on_title` de la session. Le titre part
//! avec les paramètres de la session (`title`, son identifiant).

use std::ffi::c_char;

use crate::{KnConsole, give, text};

/// `call_json` : `{"call": "sync", …}`. `c` peut être nul pour les appels qui ne
/// joignent pas l'ordinateur. Réponse à libérer (`kn_string_free`) :
/// `{"code": 0, "value"}` ou `{"code": 1, "error", "kind"}`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_titles(c: *const KnConsole, call_json: *const c_char) -> *mut c_char {
    kybernow_core::ffi_guard!(null => {
        give(kybernow_core::titles::call_json(unsafe { c.as_ref() }.map(|c| &*c.0), &text(call_json)))
    })
}
