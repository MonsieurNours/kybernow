//! Raccourcis côté app (docs/link-ui.md, « Raccourcis ») : la liste du cœur
//! pour une session ou pour les réglages, ses textes, l'avis de la première
//! image, le réglage « Rappel à chaque session » (`app.json`), et l'ouverture
//! de la liste en session (Ctrl+Alt+Maj+/, « Raccourcis » du menu de l'icône).
//!
//! En session, la liste est un panneau de la barre (la barre est une fenêtre
//! à part) : la fenêtre de la barre couvre alors toute l'image de la session
//! (`bar_cover`), transparente, et le panneau s'y centre ; elle garde le
//! clavier (rien ne part à l'ordinateur) et un clic à côté du panneau, sur
//! l'image, le ferme.

use crate::sync::Locked;
use serde_json::Value;
use tauri::{AppHandle, Manager};

use super::{UiState, bar_hide, computer_os, show_bar_notice, update_prefs};
use crate::shortcuts;

/// « Rappel à chaque session » (réglage de l'app, allumé par défaut).
pub(crate) fn reminder_on(state: &UiState) -> bool {
    state.prefs.locked().shortcuts_reminder.unwrap_or(true)
}

/// L'avis de la première image d'une session d'ordinateur (hôte, invité ou
/// ami), tel que la capsule le montre ; `None` quand le rappel est éteint.
pub(crate) fn session_reminder(state: &UiState) -> Option<String> {
    reminder_on(state).then(|| shortcuts::reminder_capsule(&shortcuts::session_context(false, false, None))).flatten()
}

/// L'avis de la première image d'une partie PlayStation.
pub(crate) fn console_reminder(state: &UiState) -> Option<String> {
    reminder_on(state).then(|| shortcuts::reminder_capsule(&shortcuts::session_context(true, false, None))).flatten()
}

/// Le contexte de la session `id` : une partie PlayStation, ou un ordinateur
/// (son « Mode immersif », face à une Station Mac) ; une session finie :
/// celui des réglages.
fn context_of(app: &AppHandle, id: &str) -> Value {
    if crate::consoles::host_of(id).is_some() {
        return shortcuts::session_context(true, false, None);
    }
    let state = app.state::<UiState>();
    let Some((immersive, host)) = state.with_session(id, |r| (r.host.immersive(), r.guest.is_none() && r.borrow.is_none())) else {
        return shortcuts::settings_context();
    };
    // Comme la barre : un invité ou un ami ne connaît pas le système de l'ordinateur.
    let mac = host && kybernow_core::input::keymap::station_is_mac(&computer_os(&state, id));
    shortcuts::session_context(false, mac, immersive)
}

/// La liste : pour la session `id`, sinon depuis les réglages de l'app.
#[tauri::command(async)]
pub(crate) fn shortcuts_sheet(app: AppHandle, id: Option<String>) -> Value {
    let context = id.map_or_else(shortcuts::settings_context, |id| context_of(&app, &id));
    shortcuts::sheet(&context)
}

/// Les textes autour de la liste (bouton de la barre, menus, réglages).
#[tauri::command(async)]
pub(crate) fn shortcuts_texts() -> Value {
    shortcuts::texts()
}

/// L'avis de la première image (`{"text","icon"}`, `null` sans avis) : pour la
/// session `id`, sinon pour une session d'ordinateur.
#[tauri::command(async)]
pub(crate) fn shortcuts_reminder(app: AppHandle, id: Option<String>) -> Value {
    let context = id.map_or_else(|| shortcuts::session_context(false, false, None), |id| context_of(&app, &id));
    serde_json::from_str(&kybernow_core::shortcuts::reminder_json(&context.to_string())).unwrap_or(Value::Null)
}

/// La touche `vk` (`keyCode` d'une touche de la barre) est celle qui écrit
/// « / » dans la disposition du clavier : Ctrl+Alt+Maj+/ referme la liste.
#[tauri::command]
pub(crate) fn shortcuts_list_key(vk: u16) -> bool {
    shortcuts::is_list_key(vk)
}

/// « Rappel à chaque session » dans les réglages de l'app ; rend l'état gardé.
#[tauri::command(async)]
pub(crate) fn set_shortcuts_reminder(app: AppHandle, on: bool) -> bool {
    let state = app.state::<UiState>();
    update_prefs(&state, |p| p.shortcuts_reminder = Some(on));
    reminder_on(&state)
}

/// Ctrl+Alt+Maj+/ sur la fenêtre `hwnd` de la session `id`, ou « Raccourcis »
/// du menu de l'icône : la barre s'ouvre sur cette fenêtre avec la liste
/// centrée sur l'image, et prend le clavier ; déjà là, tout se referme et le
/// clavier revient à la session.
pub(crate) fn toggle_on(app: &AppHandle, id: &str, hwnd: isize) {
    let (a, id) = (app.clone(), id.to_string());
    let _ = app.run_on_main_thread(move || {
        let shown = a.get_webview_window("bar").and_then(|b| b.is_visible().ok()).unwrap_or(false);
        let same = a.state::<UiState>().bar_session.locked().as_deref() == Some(id.as_str());
        if shown && same && super::bar_covered() {
            bar_hide(a.clone(), Some(id), None);
            return;
        }
        a.state::<UiState>().with_session(&id, |r| r.host.end_reminder());
        show_bar_notice(&a, &id, hwnd, true, None, Some("shortcuts"), None);
        // La liste garde le clavier : rien ne part à l'ordinateur pendant qu'elle est ouverte.
        if let Some(bar) = a.get_webview_window("bar") {
            let _ = bar.set_focus();
        }
    });
}

/// « Raccourcis » du menu de l'icône : sur la fenêtre de la session où est
/// le pointeur, sinon sa dernière active (comme « Statistiques »).
pub(crate) fn toggle(app: &AppHandle, id: &str) {
    if crate::consoles::host_of(id).is_some() {
        super::playstation::shortcuts(app, id, 0);
        return;
    }
    let Some(hwnd) = app.state::<UiState>().with_session(id, |r| r.host.bar_window()) else { return };
    toggle_on(app, id, hwnd);
}
