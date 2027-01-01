//! Le pont C du calcul, pour Swift : `include/kybernow_block.h`, tenu à la main
//! et comparé aux structures par l'essai du bas. Un objet appartient à un seul
//! fil, celui de l'interface.

use crate::steps::{self, Label, Route, Stage, Steps};
use crate::*;
use std::ffi::{CString, c_char};
use std::sync::OnceLock;

fn on<R>(b: *mut Block, f: impl FnOnce(&mut Block) -> R) -> Option<R> {
    unsafe { b.as_mut() }.map(f)
}

fn shape(v: u8) -> Shape {
    if v == 1 { Shape::Stele } else { Shape::Block }
}

fn tint(v: u8) -> Tint {
    match v {
        1 => Tint::Glacier,
        2 => Tint::Rubis,
        _ => Tint::Spectre,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn kn_block_new(shape_: u8, tint_: u8, dark: bool, place: Place) -> *mut Block {
    Box::into_raw(Box::new(Block::new(shape(shape_), tint(tint_), dark, place)))
}

/// # Safety
/// `b` vient de `kn_block_new` et n'est plus employé ensuite.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_block_free(b: *mut Block) {
    if !b.is_null() {
        drop(unsafe { Box::from_raw(b) });
    }
}

macro_rules! calls {
    ($($name:ident($($arg:ident: $kind:ty),*) => $body:expr;)*) => { $(
        #[unsafe(no_mangle)]
        pub extern "C" fn $name(b: *mut Block, $($arg: $kind),*) {
            let f: fn(&mut Block, $($kind),*) = $body;
            on(b, |b| f(b, $($arg),*));
        }
    )* };
}

calls! {
    kn_block_set_surface(width: f64, height: f64, scale: f64) => |b, w, h, s| b.set_surface(w, h, s);
    kn_block_set_reduced(v: bool) => |b, v| b.set_reduced(v);
    kn_block_set_dark(v: bool) => |b, v| b.set_dark(v);
    kn_block_set_look(s: u8, t: u8) => |b, s, t| b.set_look(shape(s), tint(t));
    kn_block_set_veil(v: f64) => |b, v| b.set_veil(v);
    kn_block_set_fixed(v: bool) => |b, v| b.set_fixed(v);
    kn_block_set_pictures(v: bool) => |b, v| b.set_pictures(v);
    kn_block_set_still(v: bool) => |b, v| b.set_still(v);
    // Largeur nulle : pas de cadre, pas d'image.
    kn_block_set_stage(r: Rect) => |b, r| b.set_stage((r.width > 0.0).then_some(r));
    kn_block_set_picture(width: f64, height: f64) => |b, w, h| b.set_picture((w > 0.0).then_some((w, h)));
    kn_block_set_place(p: Place) => |b, p| b.set_place(p);
    kn_block_move_to(p: Place, ms: f64) => |b, p, ms| b.move_to(p, ms);
    kn_block_set_alive(v: bool) => |b, v| b.set_alive(v);
    kn_block_set_life(life: f64, ms: f64) => |b, l, ms| b.set_life(l, ms);
    kn_block_set_part(part: f64, ms: f64) => |b, p, ms| b.set_part(p, ms);
    kn_block_step(n: u32, of: u32) => |b, n, of| b.step(n, of);
    kn_block_beam(share: f64, ms: f64) => |b, s, ms| b.beam(s, ms);
    kn_block_open() => |b| b.open();
    kn_block_video_ready() => |b| b.video_ready();
    kn_block_close() => |b| b.close(None);
    kn_block_close_to(p: Place) => |b, p| b.close(Some(p));
    kn_block_pose(beam: f64, opening: f64) => |b, f, o| b.pose(f, o);
    kn_block_startup(kind: u8, from: Place, to: Place) => |b, k, from, to| b.startup(match k { 1 => Startup::First, 2 => Startup::Title, _ => Startup::Normal }, from, to);
}

/// Ce que le bloc peut demander sous peu : bit 0 le programme vivant, bit 1 les images.
#[unsafe(no_mangle)]
pub extern "C" fn kn_block_wants(b: *mut Block) -> u8 {
    on(b, |b| u8::from(b.wants_live()) | u8::from(b.wants_pictures()) << 1).unwrap_or(0)
}

/// Niveau fixe : l'opacité de l'image de l'ordinateur sur le bloc fermé.
///
/// # Safety
/// `f` désigne une `KnBlockFrame` remplie par `kn_block_tick`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_block_still_picture(f: *const Frame) -> f32 {
    unsafe { &*f }.still_picture()
}

/// Vrai quand trois rendus trop longs viennent de faire passer le bloc aux images.
#[unsafe(no_mangle)]
pub extern "C" fn kn_block_rendered(b: *mut Block, ms: f64) -> bool {
    on(b, |b| b.rendered(ms)).unwrap_or(false)
}

/// Faux, pour les trois : rien ne change, inutile de redessiner.
#[unsafe(no_mangle)]
pub extern "C" fn kn_block_pointer(b: *mut Block, x: f64, y: f64) -> bool {
    on(b, |b| b.pointer(Some((x, y)))).unwrap_or(false)
}

#[unsafe(no_mangle)]
pub extern "C" fn kn_block_pointer_left(b: *mut Block) -> bool {
    on(b, |b| b.pointer(None)).unwrap_or(false)
}

#[unsafe(no_mangle)]
pub extern "C" fn kn_block_lean(b: *mut Block, x: f64, y: f64, now: bool) -> bool {
    on(b, |b| b.lean_to(x, y, now)).unwrap_or(false)
}

/// La place du moment ; zéro sans bloc.
#[unsafe(no_mangle)]
pub extern "C" fn kn_block_place(b: *mut Block) -> Place {
    on(b, |b| b.place()).unwrap_or_default()
}

#[unsafe(no_mangle)]
pub extern "C" fn kn_block_phase(b: *mut Block) -> u8 {
    on(b, |b| b.phase() as u8).unwrap_or(0)
}

/// `false` : pas de bloc, `out` n'est pas touché.
///
/// # Safety
/// `out` désigne une `KnBlockFrame`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_block_tick(b: *mut Block, now: f64, out: *mut Frame) -> bool {
    on(b, |b| unsafe { out.write(b.tick(now)) }).is_some()
}

/// Opacité de l'accueil et sa descente restante, à `ms` de la première image.
///
/// # Safety
/// `opacity` et `shift` désignent deux nombres.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_block_home_at(first: bool, ms: f64, opacity: *mut f64, shift: *mut f64) {
    let (o, s) = home_at(first, ms);
    unsafe {
        opacity.write(o);
        shift.write(s);
    }
}

/// Le bloc à cheval sur le bord gauche (`right` : droit) d'une surface de cette taille.
#[unsafe(no_mangle)]
pub extern "C" fn kn_block_edge_place(right: bool, width: f64, height: f64) -> Place {
    edge_place(if right { Edge::Right } else { Edge::Left }, width, height)
}

// Les étapes d'une connexion.

fn with<R>(s: *mut Steps, f: impl FnOnce(&mut Steps) -> R) -> Option<R> {
    unsafe { s.as_mut() }.map(f)
}

#[unsafe(no_mangle)]
pub extern "C" fn kn_steps_new(route: u8, reduced: bool) -> *mut Steps {
    Box::into_raw(Box::new(Steps::new(Route::from_u8(route), reduced)))
}

/// # Safety
/// `s` vient de `kn_steps_new` et n'est plus employé ensuite.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_steps_free(s: *mut Steps) {
    if !s.is_null() {
        drop(unsafe { Box::from_raw(s) });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn kn_steps_set_reduced(s: *mut Steps, on: bool) {
    with(s, |s| s.set_reduced(on));
}

#[unsafe(no_mangle)]
pub extern "C" fn kn_steps_at(s: *mut Steps, stage: u8) {
    with(s, |s| s.at(Stage::from_u8(stage)));
}

#[unsafe(no_mangle)]
pub extern "C" fn kn_steps_picture(s: *mut Steps) {
    with(s, Steps::picture);
}

/// `false` : pas d'étapes, `out` n'est pas touché.
///
/// # Safety
/// `out` désigne une `KnStepsView`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_steps_tick(s: *mut Steps, now: f64, out: *mut steps::View) -> bool {
    with(s, |s| unsafe { out.write(s.tick(now)) }).is_some()
}

/// Les clés, finies par un zéro : les textes, les phrases, l'annonce.
fn keys() -> &'static [CString] {
    static KEYS: OnceLock<Vec<CString>> = OnceLock::new();
    KEYS.get_or_init(|| {
        let all = Label::ALL.iter().map(|l| l.key()).chain(Label::ALL.iter().map(|l| l.note_key())).chain([steps::SPOKEN_KEY]);
        all.map(|k| CString::new(k).unwrap_or_default()).collect()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn kn_steps_label_key(label: u8) -> *const c_char {
    keys()[Label::from_u8(label) as usize].as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn kn_steps_note_key(note: u8) -> *const c_char {
    keys()[Label::ALL.len() + Label::from_u8(note) as usize].as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn kn_steps_spoken_key() -> *const c_char {
    keys()[2 * Label::ALL.len()].as_ptr()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    /// L'en-tête est écrit à la main : ses structures ont cette forme.
    #[test]
    fn structures_de_l_en_tete() {
        assert_eq!((size_of::<Place>(), size_of::<Rect>(), size_of::<Frame>()), (24, 32, 164));
        assert_eq!([offset_of!(Frame, width), offset_of!(Frame, height), offset_of!(Frame, fade), offset_of!(Frame, cover)], [144, 148, 152, 156]);
        assert_eq!([offset_of!(Frame, program), offset_of!(Frame, phase), offset_of!(Frame, capture), offset_of!(Frame, moving)], [160, 161, 162, 163]);
        assert_eq!((size_of::<steps::Row>(), size_of::<steps::View>()), (48, 160));
        assert_eq!([offset_of!(steps::Row, note_alpha), offset_of!(steps::Row, state), offset_of!(steps::Row, label), offset_of!(steps::Row, note)], [40, 44, 45, 46]);
        assert_eq!([offset_of!(steps::View, next), offset_of!(steps::View, rows), offset_of!(steps::View, count), offset_of!(steps::View, current), offset_of!(steps::View, restarting)], [0, 8, 152, 153, 154]);
        let h = include_str!("../include/kybernow_block.h");
        for l in include_str!("capi.rs").lines().filter_map(|l| l.trim().trim_start_matches("pub ").trim_start_matches("unsafe ").trim_start_matches("extern \"C\" fn ").strip_prefix("kn_")) {
            if let Some((name, _)) = l.split_once('(') {
                assert!(h.contains(&format!("kn_{name}(")), "{name} absente de l'en-tête");
            }
        }
    }
}
