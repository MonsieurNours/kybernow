//! Les sons joués pendant une session (docs/sons.md) : « Toc toc » pour une demande, « Clap » quand l'enregistrement lancé
//! ici a vraiment commencé, 12 dB plus bas que le fichier. Les autres sont joués par la page de l'accueil
//! (`ui/src/lib/sounds.ts`). Rien n'attend un son : un fil à part, et une sortie absente se tait.

use super::*;
use std::sync::LazyLock;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
use windows::core::PCWSTR;

/// Deux demandes rapprochées : un seul « Toc toc ».
const APART: Duration = Duration::from_secs(3);

/// Lus à la première demande, gardés ensuite : `PlaySoundW` les lit pendant qu'il joue.
static KNOCK: LazyLock<Vec<u8>> = LazyLock::new(|| crate::quiet::quieter(include_bytes!("../../../../brand/v3/produits/sons/knock.wav")));
static CLAP: LazyLock<Vec<u8>> = LazyLock::new(|| crate::quiet::quieter(include_bytes!("../../../../brand/v3/produits/sons/clap.wav")));
static KNOCKED: Mutex<Option<Instant>> = Mutex::new(None);
/// La session dont l'enregistrement a été demandé ici, tant qu'il n'a pas commencé.
static RECORDING: Mutex<Option<String>> = Mutex::new(None);

pub(super) fn allowed(state: &UiState) -> bool {
    state.prefs.locked().interface_sounds.unwrap_or(true)
}

/// Une demande arrive pendant la session (invité, emprunt).
pub(super) fn knock(app: &AppHandle) {
    {
        let mut last = KNOCKED.locked();
        if last.is_some_and(|t| t.elapsed() < APART) {
            return;
        }
        *last = Some(Instant::now());
    }
    play(app, &KNOCK);
}

/// L'enregistrement de `id` est demandé (`true`), ou ne l'est plus.
pub(super) fn recording_asked(id: &str, on: bool) {
    *RECORDING.locked() = on.then(|| id.to_string());
}

/// L'enregistrement de `id` a commencé : « Clap » s'il vient d'ici.
pub(super) fn recording_began(app: &AppHandle, id: &str) {
    if RECORDING.locked().take_if(|asked| asked.as_str() == id).is_some() {
        play(app, &CLAP);
    }
}

fn play(app: &AppHandle, sound: &'static LazyLock<Vec<u8>>) {
    let app = app.clone();
    std::thread::spawn(move || {
        let state = app.state::<UiState>();
        // Micro allumé, même s'il attend encore la réponse de l'ordinateur : le son partirait avec la voix.
        if !allowed(&state) || state.sessions.locked().iter().any(|r| r.events.mic.locked().lit()) {
            return;
        }
        let _ = unsafe { PlaySoundW(PCWSTR(sound.as_ptr().cast()), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
    });
}

/// Le micro s'allume : ce qui se joue s'arrête, ici et dans la page de l'accueil.
pub(super) fn hush(app: &AppHandle) {
    let _ = unsafe { PlaySoundW(PCWSTR::null(), None, SND_ASYNC) };
    let _ = app.emit_to("main", "hush", ());
}

/// « Sons de l'interface » dans les réglages de l'app ; rend l'état gardé.
#[tauri::command(async)]
pub(crate) fn set_interface_sounds(app: AppHandle, on: bool) -> bool {
    let state = app.state::<UiState>();
    update_prefs(&state, |p| p.interface_sounds = Some(on));
    allowed(&state)
}
