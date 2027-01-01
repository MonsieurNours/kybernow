//! Agrandir l'image reçue (docs/agrandissement.md) pour les apps Apple : la
//! règle est `kybernow_core::upscale`, MetalFX fait le travail (Upscaler.swift).
//! Un objet par session, pour tous ses écrans. Appels de n'importe quel fil.

use std::ffi::c_char;
use std::sync::{Mutex, MutexGuard, PoisonError};

use kybernow_core::follow::Size;
use kybernow_core::i18n;
use kybernow_core::upscale::{Draw, State, Upscale};

use crate::give;

pub struct KnUpscale(Mutex<Upscale>);

impl KnUpscale {
    fn lock(&self) -> MutexGuard<'_, Upscale> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// À sa taille, réduite ou étirée.
pub const KN_UPSCALE_DRAW_PLAIN: u32 = 0;
/// Étirée pour l'instant : la redessiner dans `wait` secondes si aucune image
/// n'arrive d'ici là.
pub const KN_UPSCALE_DRAW_WAIT: u32 = 1;
/// Agrandie, avec `sharpness` (0 à 1).
pub const KN_UPSCALE_DRAW_SHARP: u32 = 2;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KnUpscaleDraw {
    pub how: u32,
    pub sharpness: f32,
    pub wait: f64,
}

/// Coupé par la personne, ou pas encore d'image.
pub const KN_UPSCALE_OFF: u32 = 0;
/// L'image a la taille de l'écran, ou elle est plus grande.
pub const KN_UPSCALE_FITS: u32 = 1;
/// Un peu plus petite : étirée, l'agrandir n'y gagnerait rien.
pub const KN_UPSCALE_NEAR: u32 = 2;
/// Agrandie vers `width` × `height`, `ms` par image (0 : pas encore mesuré).
pub const KN_UPSCALE_ACTIVE: u32 = 3;
/// Coupé tout seul, `ms` par image.
pub const KN_UPSCALE_TOO_SLOW: u32 = 4;
/// L'appareil ne sait pas le faire : ne pas le proposer.
pub const KN_UPSCALE_UNAVAILABLE: u32 = 5;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KnUpscaleState {
    pub kind: u32,
    pub width: u32,
    pub height: u32,
    pub ms: f64,
}

impl From<State> for KnUpscaleState {
    fn from(s: State) -> Self {
        let of = |kind| Self { kind, width: 0, height: 0, ms: 0.0 };
        match s {
            State::Off => of(KN_UPSCALE_OFF),
            State::Fits => of(KN_UPSCALE_FITS),
            State::Near => of(KN_UPSCALE_NEAR),
            State::Active { to, .. } => Self { width: to.width, height: to.height, ..of(KN_UPSCALE_ACTIVE) },
            State::TooSlow { ms } => Self { ms, ..of(KN_UPSCALE_TOO_SLOW) },
            State::Unavailable => of(KN_UPSCALE_UNAVAILABLE),
        }
    }
}

/// L'agrandissement est-il allumé pour cet ordinateur ? `choice` : 1 allumé ou 0
/// éteint par la personne, -1 tant qu'elle n'a rien choisi. `profile` et
/// `base` (« Personnalisé », le profil de départ) : `jeu`, `bureau`, `max`,
/// `auto`, ou nul ; `console` pour une console. `battery` : l'appareil est sur
/// batterie. `slow` : une coupure est retenue pour ce profil.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_upscale_on(choice: i32, profile: *const c_char, base: *const c_char, battery: bool, slow: bool) -> bool {
    kybernow_core::ffi_guard!(true => { kybernow_core::upscale::rule::on(chosen(choice), key(profile, base), battery, slow) })
}

/// Pourquoi il est éteint sans que la personne l'ait choisi (batterie, coupure
/// retenue), pour les réglages ; nul : rien ne le retient. Mêmes valeurs que
/// `kn_upscale_on`. À libérer par `kn_string_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_upscale_held(choice: i32, profile: *const c_char, base: *const c_char, battery: bool, slow: bool) -> *mut c_char {
    kybernow_core::ffi_guard!(null => {
        kybernow_core::upscale::rule::held(chosen(choice), key(profile, base), battery, slow).map_or(std::ptr::null_mut(), |h| give(kybernow_core::upscale::held_text(i18n::current(), h)))
    })
}

fn chosen(choice: i32) -> Option<bool> {
    (choice >= 0).then_some(choice > 0)
}

fn key(profile: *const c_char, base: *const c_char) -> Option<&'static str> {
    use kybernow_core::profile::Profile;
    let profile = crate::text(profile);
    if profile == "console" {
        return Some("console");
    }
    Profile::parse(&profile).or_else(|| Profile::parse(&crate::text(base))).map(Profile::key)
}

/// Netteté d'office, en %.
#[unsafe(no_mangle)]
pub extern "C" fn kn_upscale_default_sharpness() -> u8 {
    kybernow_core::upscale::DEFAULT_SHARPNESS
}

/// Ce que deviendrait une image de `width` × `height` sur un écran de
/// `shown_width` × `shown_height`, pour en parler avant la session : le
/// texte, ou nul si elle serait agrandie (l'app le dit avec son exemple). À
/// libérer par `kn_string_free`.
#[unsafe(no_mangle)]
pub extern "C" fn kn_upscale_plan(width: u32, height: u32, shown_width: u32, shown_height: u32) -> *mut c_char {
    kybernow_core::ffi_guard!(null => {
        let state = kybernow_core::upscale::plan(Size { width, height }, Size { width: shown_width, height: shown_height });
        match state {
            State::Active { .. } => std::ptr::null_mut(),
            other => other.text(i18n::current(), false).map_or(std::ptr::null_mut(), give),
        }
    })
}

/// À rendre par `kn_upscale_free`. Allumé, netteté d'office.
#[unsafe(no_mangle)]
pub extern "C" fn kn_upscale_new() -> *mut KnUpscale {
    Box::into_raw(Box::new(KnUpscale(Mutex::new(Upscale::new()))))
}

/// Comme `kn_upscale_new`, pour une partie sur une console : il se coupe plus
/// tôt, selon la cadence de l'image.
#[unsafe(no_mangle)]
pub extern "C" fn kn_upscale_new_console() -> *mut KnUpscale {
    Box::into_raw(Box::new(KnUpscale(Mutex::new(Upscale::console()))))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_upscale_free(u: *mut KnUpscale) {
    kybernow_core::ffi_guard!({
        if !u.is_null() {
            drop(unsafe { Box::from_raw(u) });
        }
    })
}

/// Ce que valent les réglages maintenant ; `sharpness` de 0 à 100. Tout de suite.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_upscale_set(u: *const KnUpscale, on: bool, sharpness: u8) {
    kybernow_core::ffi_guard!({
        if let Some(u) = unsafe { u.as_ref() } {
            u.lock().set(on, sharpness);
        }
    })
}

/// La personne vient de le rallumer elle-même : une coupure s'efface. Jamais pour
/// un changement de profil.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_upscale_retry(u: *const KnUpscale) {
    kybernow_core::ffi_guard!({
        if let Some(u) = unsafe { u.as_ref() } {
            u.lock().retry();
        }
    })
}

/// Il s'est coupé tout seul dans cette session.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_upscale_is_cut(u: *const KnUpscale) -> bool {
    kybernow_core::ffi_guard!(false => { unsafe { u.as_ref() }.is_some_and(|u| u.lock().is_cut()) })
}

/// La puce graphique ne sait pas agrandir, ou l'a refusé.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_upscale_unavailable(u: *const KnUpscale) {
    kybernow_core::ffi_guard!({
        if let Some(u) = unsafe { u.as_ref() } {
            u.lock().unavailable();
        }
    })
}

/// Comment dessiner une image de `width` × `height`, montrée dans `shown_width`
/// × `shown_height` pixels (sans les bandes noires) sur l'écran `screen` de la
/// session. `now` : secondes d'une horloge qui ne recule pas.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_upscale_picture(u: *const KnUpscale, screen: u32, now: f64, width: u32, height: u32, shown_width: u32, shown_height: u32) -> KnUpscaleDraw {
    let plain = KnUpscaleDraw { how: KN_UPSCALE_DRAW_PLAIN, sharpness: 0.0, wait: 0.0 };
    kybernow_core::ffi_guard!(plain => {
        let Some(u) = (unsafe { u.as_ref() }) else { return plain };
        match u.lock().picture(screen, now, Size { width, height }, Size { width: shown_width, height: shown_height }) {
            Draw::Plain => plain,
            Draw::Wait(wait) => KnUpscaleDraw { how: KN_UPSCALE_DRAW_WAIT, wait, ..plain },
            Draw::Sharp(sharpness) => KnUpscaleDraw { how: KN_UPSCALE_DRAW_SHARP, sharpness, ..plain },
        }
    })
}

/// Une image agrandie est dessinée : `ms` de puce graphique en tout. Vrai :
/// l'agrandissement vient de se couper, à dire une fois (`kn_upscale_cut_notice`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_upscale_drawn(u: *const KnUpscale, now: f64, ms: f64) -> bool {
    kybernow_core::ffi_guard!(false => {
        unsafe { u.as_ref() }.is_some_and(|u| u.lock().drawn(now, ms))
    })
}

/// Un écran de moins dans la session.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_upscale_forget(u: *const KnUpscale, screen: u32) {
    kybernow_core::ffi_guard!({
        if let Some(u) = unsafe { u.as_ref() } {
            u.lock().forget(screen);
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_upscale_state(u: *const KnUpscale, screen: u32) -> KnUpscaleState {
    let off = KnUpscaleState::from(State::Off);
    kybernow_core::ffi_guard!(off => {
        unsafe { u.as_ref() }.map_or(off, |u| {
            let u = u.lock();
            let state = u.state(screen);
            let ms = if matches!(state, State::Active { .. }) { u.cost().unwrap_or(0.0) } else { KnUpscaleState::from(state).ms };
            KnUpscaleState { ms, ..state.into() }
        })
    })
}

/// L'aide sous le réglage, dans la langue de l'app. `window` : l'image est dans
/// une fenêtre, pas en plein écran. Nul : ne pas proposer le réglage. À libérer
/// par `kn_string_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_upscale_text(u: *const KnUpscale, screen: u32, window: bool) -> *mut c_char {
    kybernow_core::ffi_guard!(null => {
        unsafe { u.as_ref() }.and_then(|u| u.lock().state(screen).text(i18n::current(), window)).map_or(std::ptr::null_mut(), give)
    })
}

/// L'avis montré une fois sur l'image quand l'agrandissement se coupe. À
/// libérer par `kn_string_free`.
#[unsafe(no_mangle)]
pub extern "C" fn kn_upscale_cut_notice() -> *mut c_char {
    kybernow_core::ffi_guard!(null => { give(State::cut_notice(i18n::current())) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_session_de_bout_en_bout() {
        let u = kn_upscale_new();
        unsafe {
            assert_eq!(kn_upscale_state(u, 0).kind, KN_UPSCALE_OFF);
            let d = kn_upscale_picture(u, 0, 0.0, 1920, 1080, 3840, 2160);
            assert_eq!((d.how, d.sharpness), (KN_UPSCALE_DRAW_SHARP, 0.4));
            let s = kn_upscale_state(u, 0);
            assert_eq!((s.kind, s.width, s.height), (KN_UPSCALE_ACTIVE, 3840, 2160));
            let d = kn_upscale_picture(u, 0, 1.0, 1920, 1080, 3000, 1688);
            assert_eq!(d.how, KN_UPSCALE_DRAW_WAIT);
            assert!(d.wait > 0.0);
            assert_eq!((0..600).filter(|i| kn_upscale_drawn(u, 2.0 + f64::from(*i) / 60.0, 15.0)).count(), 1);
            assert_eq!((kn_upscale_state(u, 0).kind, kn_upscale_state(u, 0).ms), (KN_UPSCALE_TOO_SLOW, 15.0));
            // Un profil qui le rallume garde la coupure ; la personne l'efface.
            kn_upscale_set(u, false, 40);
            kn_upscale_set(u, true, 40);
            assert_eq!(kn_upscale_state(u, 0).kind, KN_UPSCALE_TOO_SLOW);
            kn_upscale_retry(u);
            assert_eq!(kn_upscale_state(u, 0).kind, KN_UPSCALE_ACTIVE);
            let t = kn_upscale_text(u, 0, true);
            assert!(!t.is_null());
            crate::kn_string_free(t);
            assert!(!kn_upscale_is_cut(u));
            kn_upscale_unavailable(u);
            assert!(kn_upscale_text(u, 0, true).is_null());
            kn_upscale_free(u);
            let t = kn_upscale_plan(3840, 2160, 5120, 2880);
            assert!(!t.is_null());
            crate::kn_string_free(t);
            assert!(kn_upscale_plan(1920, 1080, 3840, 2160).is_null());
            let (jeu, bureau, nul) = (c"jeu".as_ptr(), c"bureau".as_ptr(), std::ptr::null());
            assert!(!kn_upscale_on(-1, jeu, nul, false, false) && !kn_upscale_on(-1, nul, jeu, false, false) && kn_upscale_on(-1, bureau, jeu, false, false) && !kn_upscale_on(-1, nul, nul, false, false));
            assert!(kn_upscale_on(1, jeu, nul, false, false) && !kn_upscale_on(0, bureau, nul, false, false));
            assert!(!kn_upscale_on(-1, bureau, nul, true, false) && kn_upscale_on(1, bureau, nul, true, false));
            let console = c"console".as_ptr();
            assert!(kn_upscale_on(-1, console, nul, false, false) && !kn_upscale_on(-1, console, nul, false, true) && kn_upscale_on(1, console, nul, false, true));
            for (choice, battery, slow, said) in [(-1, true, false, true), (-1, false, true, true), (-1, false, false, false), (1, true, true, false)] {
                let t = kn_upscale_held(choice, bureau, nul, battery, slow);
                assert_eq!(!t.is_null(), said);
                crate::kn_string_free(t);
            }
            // Un pointeur nul ne fait rien.
            assert_eq!(kn_upscale_picture(std::ptr::null(), 0, 0.0, 1, 1, 2, 2).how, KN_UPSCALE_DRAW_PLAIN);
            kn_upscale_free(std::ptr::null_mut());
        }
    }
}
