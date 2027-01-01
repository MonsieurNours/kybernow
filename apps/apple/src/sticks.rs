//! Un stick qui bouge tout seul (docs/manettes.md) pour les apps Apple : la
//! zone de chaque manette, la page qui la mesure et la règle, et ce que la page
//! du Mac montre de ses manettes. Tout se décide au cœur ([`pad_zone`]) ; l'app
//! garde le JSON de [`kn_sticks_json`] et dessine.
//!
//! Appelables de n'importe quel fil. `right` : le stick droit.

use std::ffi::c_char;

use kybernow_core::gamepads;
use kybernow_core::input::pad_zone::Part;
use kybernow_core::input::{PadButton, PadIdentity};

use crate::{give, text};

fn part(right: bool) -> Part {
    if right { Part::Right } else { Part::Left }
}

/// Les zones gardées, avant que la première manette ne soit dite ; un texte
/// illisible ou vide n'en donne aucune.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_sticks_load(json: *const c_char) {
    kybernow_core::ffi_guard!({
        gamepads::global().zones().load(&text(json));
    })
}

/// Ce que l'app garde, après un changement (`KN_STICK_CHANGED`,
/// `kn_sticks_set`). Sur l'appareil seulement : ni iCloud, ni compte.
#[unsafe(no_mangle)]
pub extern "C" fn kn_sticks_json() -> *mut c_char {
    kybernow_core::ffi_guard!(null => { give(gamepads::global().zones().json()) })
}

/// Une manette que l'app lit elle-même (iPhone, iPad, Apple TV), avant son
/// premier axe. `vendor`, `product` : −1, inconnus ; `name`, le nom montré à
/// l'écran, distingue les modèles. Le système ne donne pas de numéro : la zone vaut pour le modèle.
/// Jamais pour la manette à l'écran, qui a déjà la sienne. Mac : déjà fait par
/// le lecteur du cœur.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_sticks_plug(pad: u32, vendor: i32, product: i32, name: *const c_char) {
    kybernow_core::ffi_guard!({
        let key = PadIdentity::model(u16::try_from(vendor).ok(), u16::try_from(product).ok(), &text(name));
        gamepads::global().zones().identify(pad, &key);
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn kn_sticks_unplug(pad: u32) {
    kybernow_core::ffi_guard!({
        gamepads::global().zones().forget(pad);
    })
}

/// La zone d'un stick, en pour cent ; 0 : aucune.
#[unsafe(no_mangle)]
pub extern "C" fn kn_sticks_zone(pad: u32, right: bool) -> u8 {
    kybernow_core::ffi_guard!({ gamepads::global().zones().zones(pad).map_or(0, |z| z.get(part(right))) })
}

/// La barre, « Remettre comme avant » : la zone vaut tout de suite, même pour
/// un stick immobile. Bornée à 40.
#[unsafe(no_mangle)]
pub extern "C" fn kn_sticks_set(pad: u32, right: bool, zone: u8) {
    kybernow_core::ffi_guard!({
        gamepads::global().set_zone(pad, part(right), zone);
    })
}

/// La zone vaut pour cette manette seule (« Gardé pour cette manette ») ; faux :
/// pour toutes celles du modèle (« Vaut pour toutes vos manettes… »).
#[unsafe(no_mangle)]
pub extern "C" fn kn_sticks_one_pad(pad: u32) -> bool {
    kybernow_core::ffi_guard!({ gamepads::global().zones().identity(pad).is_some_and(|k| k.is_one_pad()) })
}

/// Un stick corrigé, pour ce que l'app calcule elle-même (manette en souris,
/// menus, cadran). `x`, `y` : de −32768 à 32767, changés sur place. Ne pas
/// l'appeler sur ce qui part à l'ordinateur ou à la console : c'est déjà fait.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_sticks_correct(pad: u32, right: bool, x: *mut i16, y: *mut i16) {
    kybernow_core::ffi_guard!({
        let (Some(x), Some(y)) = (unsafe { x.as_mut() }, unsafe { y.as_mut() }) else { return };
        (*x, *y) = gamepads::global().zones().stick(pad, part(right), (*x, *y));
    })
}

// La page.

/// `kn_stick_page_tick` : le stick qui bouge tout seul (1 gauche, 2 droit).
pub const KN_STICK_DRIFTS: u32 = 0x3;
/// La mesure : 1 en cours, 2 finie, 3 stick usé (décalé de 2).
pub const KN_STICK_MEASURE: u32 = 0xC;
/// On tenait le stick : la mesure a recommencé.
pub const KN_STICK_HELD: u32 = 0x10;
/// Le stick dont le cercle vient de grandir (1 gauche, 2 droit ; décalé de 5).
pub const KN_STICK_GREW: u32 = 0x60;
/// Les zones viennent de changer : garder `kn_sticks_json`.
pub const KN_STICK_CHANGED: u32 = 0x80;

/// La page « Manettes » s'ouvre sur cette manette, ou en change.
#[unsafe(no_mangle)]
pub extern "C" fn kn_stick_page_open(pad: u32) {
    kybernow_core::ffi_guard!({
        gamepads::global().page_open(pad);
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn kn_stick_page_close() {
    kybernow_core::ffi_guard!({
        gamepads::global().page_close();
    })
}

/// « Corriger ce stick », « Refaire la mesure » : deux secondes.
#[unsafe(no_mangle)]
pub extern "C" fn kn_stick_page_measure(right: bool) {
    kybernow_core::ffi_guard!({
        gamepads::global().page_measure(part(right));
    })
}

/// « Annuler », Retour.
#[unsafe(no_mangle)]
pub extern "C" fn kn_stick_page_cancel() {
    kybernow_core::ffi_guard!({
        gamepads::global().page_cancel();
    })
}

/// Le stick que l'on règle : 0 aucun (la liste), 1 le gauche, 2 le droit. Lui
/// seul voit son cercle grandir.
#[unsafe(no_mangle)]
pub extern "C" fn kn_stick_page_adjust(side: u32) {
    kybernow_core::ffi_guard!({
        gamepads::global().page_adjust(match side {
            1 => Some(Part::Left),
            2 => Some(Part::Right),
            _ => None,
        });
    })
}

/// Une image de la page, avec la position brute des sticks (vers le bas :
/// positif), même quand rien ne bouge ; jamais avant la première position reçue
/// de cette manette. Rend ce qu'elle montre : les `KN_STICK_…`, l'avancée de la
/// mesure sur 200 (bits 8 à 15), les zones de gauche et de droite en pour cent
/// (bits 16 à 23, 24 à 31).
#[unsafe(no_mangle)]
pub extern "C" fn kn_stick_page_tick(lx: i16, ly: i16, rx: i16, ry: i16) -> u32 {
    kybernow_core::ffi_guard!({ gamepads::global().page_tick(&[lx, ly, rx, ry, 0, 0]).packed() })
}

// Les manettes du lecteur du cœur (Mac) : ce que sa page montre.

/// L'état d'une manette, pour le dessin et l'essai.
#[repr(C)]
#[derive(Default)]
pub struct KnPadState {
    /// Une touche par bit, dans l'ordre de `PadButton::ALL` ; puis le clic du pavé tactile.
    pub buttons: u32,
    /// Sticks et gâchettes tels que la manette les donne : gauche X, Y, droite
    /// X, Y, L2, R2.
    pub axes: [i16; 6],
    /// Penchée, en degrés : sur le côté (à droite : positif), vers l'arrière.
    pub lean: [f32; 2],
    /// Elle mesure son inclinaison ; sinon, `lean` ne dit rien.
    pub leans: bool,
    /// Un stick a déjà donné sa position ; avant, `axes` ne dit rien d'eux.
    pub heard: bool,
}

/// Garde le lecteur ouvert tant que la page est là : à rappeler au moins toutes
/// les deux secondes, hors du fil principal ; il se ferme seul cinq secondes après. Faux : cette app
/// n'a pas de lecteur (iPhone, iPad, Apple TV).
#[unsafe(no_mangle)]
pub extern "C" fn kn_gamepads_keep_reading() -> bool {
    kybernow_core::ffi_guard!({ gamepads::keep_reading() })
}

/// Les manettes présentes : `[{"id", "name", "vendor", "product", "battery",
/// "charging"}]` ; `battery` nul, inconnue.
#[unsafe(no_mangle)]
pub extern "C" fn kn_gamepads_json() -> *mut c_char {
    kybernow_core::ffi_guard!(null => {
        let g = gamepads::global();
        let pads: Vec<serde_json::Value> = g.pads().into_iter().map(|p| {
            let battery = g.battery_level(p.id);
            serde_json::json!({ "id": p.id, "name": p.name, "vendor": p.vendor, "product": p.product, "battery": battery.map(|b| b.0), "charging": battery.is_some_and(|b| b.1) })
        }).collect();
        give(serde_json::Value::from(pads).to_string())
    })
}

/// Ce que la pesanteur dit de l'inclinaison (SDL : x à droite, y en haut, z
/// vers soi), en degrés.
fn lean([x, y, z]: [f32; 3]) -> [f32; 2] {
    if x.hypot(y).hypot(z) < 0.5 {
        return [0.0; 2];
    }
    [-x.atan2(y.hypot(z)), z.atan2(y.abs())].map(|a| if a == 0.0 { 0.0 } else { a.to_degrees() })
}

/// Faux : cette manette n'est pas là.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_gamepad_state(pad: u32, out: *mut KnPadState) -> bool {
    kybernow_core::ffi_guard!({
        let g = gamepads::global();
        let Some(out) = (unsafe { out.as_mut() }) else { return false };
        let Some(heard) = g.heard(pad) else { return false };
        let pressed = g.pressed(pad);
        let accel = g.motion(pad).map(|m| m.accel);
        *out = KnPadState {
            lean: accel.map_or([0.0; 2], lean),
            leans: accel.is_some(),
            buttons: PadButton::ALL.iter().enumerate().filter(|(_, b)| pressed.contains(b)).fold(u32::from(g.touch(pad).clicked) << PadButton::ALL.len(), |m, (i, _)| m | 1 << i), axes: g.raw_axes(pad), heard };
        true
    })
}

/// « Faire vibrer », hors session : de 0 à 65535 (gros moteur, petit moteur).
#[unsafe(no_mangle)]
pub extern "C" fn kn_gamepad_rumble(pad: u32, large: u16, small: u16, ms: u32) {
    kybernow_core::ffi_guard!({
        gamepads::shake(pad, large, small, ms);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::{CStr, CString};

    #[test]
    fn une_manette_penchee() {
        assert_eq!(lean([0.0, 1.0, 0.0]), [0.0, 0.0], "posée à plat");
        assert_eq!(lean([0.0; 3]), [0.0, 0.0], "rien de mesuré");
        let [side, back] = lean([0.0, 0.707, 0.707]);
        assert!(side == 0.0 && (back - 45.0).abs() < 0.1, "{side} {back}");
        // Inclinée à droite, le côté droit descend : la pesanteur s'y lit en négatif.
        assert!((lean([-0.5, 0.866, 0.0])[0] - 30.0).abs() < 0.1);
    }

    /// Un seul essai : la table des zones est celle de toute l'app.
    #[test]
    fn un_stick_par_le_pont() {
        let json = || {
            let p = kn_sticks_json();
            let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
            unsafe { crate::kn_string_free(p) };
            s
        };
        unsafe { kn_sticks_load(c"illisible".as_ptr()) };
        assert_eq!(json(), "{}");
        // Deux modèles que le système ne sait pas nommer : chacun sa zone.
        unsafe {
            kn_sticks_plug(71, -1, -1, c"Manette A".as_ptr());
            kn_sticks_plug(72, -1, -1, c"Manette B".as_ptr());
            kn_sticks_plug(73, 0x054C, 0x0CE6, c"DualSense".as_ptr());
        }
        kn_sticks_set(71, false, 18);
        assert_eq!((kn_sticks_zone(71, false), kn_sticks_zone(71, true), kn_sticks_zone(72, false)), (18, 0, 0));
        assert!(!kn_sticks_one_pad(71) && !kn_sticks_one_pad(73) && !kn_sticks_one_pad(99));
        let (mut x, mut y) = (4_587i16, -2_457i16);
        unsafe { kn_sticks_correct(71, false, &mut x, &mut y) };
        assert_eq!((x, y), (0, 0));
        let (mut x, mut y) = (4_587i16, -2_457i16);
        unsafe {
            kn_sticks_correct(71, true, &mut x, &mut y);
            kn_sticks_correct(72, false, &mut x, &mut y);
            kn_sticks_correct(71, false, std::ptr::null_mut(), &mut y);
        }
        assert_eq!((x, y), (4_587, -2_457));
        // Rebranchée sous un autre numéro : la zone la suit.
        let kept = json();
        assert!(!kept.contains("Manette"), "pas de nom dans le réglage : {kept}");
        kn_sticks_unplug(71);
        assert_eq!(kn_sticks_zone(71, false), 0);
        unsafe {
            kn_sticks_load(CString::new(kept).unwrap().as_ptr());
            kn_sticks_plug(74, -1, -1, c"Manette A".as_ptr());
        }
        assert_eq!(kn_sticks_zone(74, false), 18);
        // La page : proposer demande une seconde et demie ; ici, mesurer et annuler.
        kn_stick_page_open(73);
        assert_eq!(kn_stick_page_tick(4_587, -2_457, 0, 0), 0);
        kn_stick_page_measure(true);
        assert_eq!(kn_stick_page_tick(4_587, -2_457, 0, 0) & KN_STICK_MEASURE, 1 << 2);
        kn_stick_page_cancel();
        assert_eq!(kn_stick_page_tick(4_587, -2_457, 0, 0) & KN_STICK_MEASURE, 0);
        kn_sticks_set(73, true, 200);
        assert_eq!(kn_stick_page_tick(0, 0, 0, 0) >> 24, 40, "bornée");
        kn_stick_page_close();
        assert_eq!(kn_stick_page_tick(0, 0, 0, 0), 0);
        let mut state = KnPadState::default();
        assert!(!unsafe { kn_gamepad_state(73, &mut state) }, "pas dans le lecteur du cœur");
        for pad in 71..75 {
            kn_sticks_unplug(pad);
        }
    }
}
