//! La fenêtre de l'app est-elle encore à l'écran ? SDL le dit sous X11 ; sous Wayland, c'est `src/native/seen.c`.

use std::cell::RefCell;
use std::ffi::c_void;

use super::sdl;

unsafe extern "C" {
    fn kn_seen_open(window: *mut sdl::SDL_Window) -> *mut c_void;
    fn kn_seen_turn(s: *mut c_void) -> u32;
    fn kn_seen_close(s: *mut c_void);
}

/// Un bureau chargé peut sauter des images ; au-delà, la fenêtre ne se voit plus.
const LOST: u32 = 3000;

thread_local! {
    /// La fenêtre suivie, et son témoin (nul hors de Wayland).
    static SEEN: RefCell<Option<(*mut sdl::SDL_Window, *mut c_void)>> = const { RefCell::new(None) };
}

/// Le bureau n'affiche plus cette fenêtre : réduite, couverte en entier, ou écran éteint. À appeler tant que la réponse compte.
pub fn lost(window: *mut sdl::SDL_Window) -> bool {
    SEEN.with_borrow_mut(|s| {
        if s.is_none_or(|s| s.0 != window) {
            close(s.take());
            *s = Some((window, unsafe { kn_seen_open(window) }));
        }
        s.is_some_and(|s| !s.1.is_null() && unsafe { kn_seen_turn(s.1) } >= LOST)
    })
}
/// Plus personne n'attend la réponse, ou la fenêtre va se fermer.
pub fn stop() {
    SEEN.with_borrow_mut(|s| close(s.take()));
}
fn close(s: Option<(*mut sdl::SDL_Window, *mut c_void)>) {
    if let Some((_, w)) = s && !w.is_null() { unsafe { kn_seen_close(w) } }
}
