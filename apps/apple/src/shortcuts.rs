//! La liste des raccourcis pour les apps Apple (docs/link-ui.md,
//! « Raccourcis » ; règles : `kybernow_core::shortcuts`). Le contexte est un
//! JSON (`{"device": "mac", "session": true, "keyboard": true…}`, voir le
//! cœur) ; chaque appel rend un JSON à libérer par `kn_string_free`
//! (`null` : contexte illisible, ou pas d'avis).

use std::ffi::c_char;

use kybernow_core::shortcuts;

use crate::{give, text};

/// La liste : `{"title", "close", "sections": [{"id", "title", "note"?,
/// "rows": [{"keys", "action", "when"?}]}]}`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_shortcuts_sheet_json(context_json: *const c_char) -> *mut c_char {
    kybernow_core::ffi_guard!(null => { give(shortcuts::sheet_json(&text(context_json))) })
}

/// L'avis de l'arrivée de la première image : `{"text", "icon"}` ou `null`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_shortcuts_reminder_json(context_json: *const c_char) -> *mut c_char {
    kybernow_core::ffi_guard!(null => { give(shortcuts::reminder_json(&text(context_json))) })
}

/// Les textes autour de la liste : `{"entry", "tooltip", "shortcut", "see",
/// "reminder", "reminder_help", "title", "close"}`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_shortcuts_texts_json(context_json: *const c_char) -> *mut c_char {
    kybernow_core::ffi_guard!(null => { give(shortcuts::texts_json(&text(context_json))) })
}
