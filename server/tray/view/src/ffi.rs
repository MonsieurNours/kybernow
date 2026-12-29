//! Les mêmes calculs pour l'icône du Mac, écrite en Swift
//! (`server/macos/menubar/station-view.h`). Texte JSON à l'aller et au
//! retour ; `kn_station_free` rend chaque texte reçu.

use std::ffi::{CStr, CString, c_char};

use serde_json::Value;

fn answer(input: *const c_char, compute: impl FnOnce(&Value) -> Value) -> *mut c_char {
    if input.is_null() {
        return std::ptr::null_mut();
    }
    let text = unsafe { CStr::from_ptr(input) }.to_bytes();
    let Ok(value) = serde_json::from_slice(text) else { return std::ptr::null_mut() };
    // Les textes JSON échappent le caractère nul : jamais au milieu.
    CString::new(compute(&value).to_string()).map_or(std::ptr::null_mut(), CString::into_raw)
}

/// [`crate::view`].
#[unsafe(no_mangle)]
pub extern "C" fn kn_station_view(input: *const c_char) -> *mut c_char {
    answer(input, crate::view)
}

/// [`crate::command`].
#[unsafe(no_mangle)]
pub extern "C" fn kn_station_command(input: *const c_char) -> *mut c_char {
    answer(input, crate::command)
}

/// [`crate::panel_texts`] ; `input` : « "fr" » ou « "en" ».
#[unsafe(no_mangle)]
pub extern "C" fn kn_station_texts(input: *const c_char) -> *mut c_char {
    answer(input, |lang| crate::panel_texts(if lang == "en" { crate::Lang::En } else { crate::Lang::Fr }))
}

#[unsafe(no_mangle)]
pub extern "C" fn kn_station_free(text: *mut c_char) {
    if !text.is_null() {
        drop(unsafe { CString::from_raw(text) });
    }
}
