//! Le pont JNI, pour `block/CrystalBlockView.kt`. Tout est appelé sur le fil de
//! dessin, un seul pour tous les blocs, contexte OpenGL ES courant. Rien que des nombres, sauf les
//! pixels (tampon direct) : ni la caisse `jni`, ni aucune autre.

use crate::gl::{self, Engine, Look};
use crate::steps::{self, Label, Route, Stage, Steps};
use crate::*;
use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_void};

#[link(name = "EGL")]
unsafe extern "C" {
    fn eglGetProcAddress(name: *const c_char) -> *const c_void;
}

thread_local! {
    /// Le moteur du fil de dessin : un contexte, des textures, pour tous les blocs de l'app.
    static ENGINE: RefCell<Option<Engine>> = const { RefCell::new(None) };
}

fn engine<R>(f: impl FnOnce(&Engine) -> R) -> Option<R> {
    ENGINE.with_borrow(|e| e.as_ref().map(f))
}

struct Screen {
    block: Block,
    view: Option<gl::View>,
    frame: Option<Frame>,
    large: bool,
    /// Les images demandées par `missing`, que `load` désigne par leur rang.
    missing: Vec<String>,
}

type Env = *mut *const [*const c_void; 235];
type Object = *mut c_void;

/// L'adresse et la taille d'un `ByteBuffer` direct : fonctions 230 et 231 de la table de JNI.
unsafe fn pixels<'a>(env: Env, buffer: Object, w: i32, h: i32) -> Option<(u32, u32, &'a [u8])> {
    let len = usize::try_from(w).ok()?.checked_mul(usize::try_from(h).ok()?)?.checked_mul(4)?;
    if buffer.is_null() {
        return None;
    }
    unsafe {
        let table = &**env;
        let address: extern "system" fn(Env, Object) -> *const u8 = std::mem::transmute(table[230]);
        let capacity: extern "system" fn(Env, Object) -> i64 = std::mem::transmute(table[231]);
        let p = address(env, buffer);
        (!p.is_null() && capacity(env, buffer) >= len as i64).then(|| (w as u32, h as u32, std::slice::from_raw_parts(p, len)))
    }
}

/// Une chaîne Java : fonction 167. Des noms de fichiers, sans rien hors d'ASCII.
unsafe fn string(env: Env, s: &str) -> Object {
    let s = CString::new(s).unwrap_or_default();
    unsafe {
        let make: extern "system" fn(Env, *const c_char) -> Object = std::mem::transmute((&**env)[167]);
        make(env, s.as_ptr())
    }
}

fn shape(v: i32) -> Shape {
    if v == 1 { Shape::Stele } else { Shape::Block }
}

fn tint(v: i32) -> Tint {
    match v {
        1 => Tint::Glacier,
        2 => Tint::Rubis,
        _ => Tint::Spectre,
    }
}

macro_rules! native {
    ($($name:ident($env:ident $(, $arg:ident: $kind:ty)*) $(-> $ret:ty)? = $body:expr;)*) => { $(
        #[unsafe(no_mangle)]
        pub unsafe extern "system" fn $name($env: Env, _: Object $(, $arg: $kind)*) $(-> $ret)? {
            let _ = $env;
            $body
        }
    )* };
}

/// Le bloc derrière `h`, rendu par `create` ; plus rien après `destroy`.
fn view<'a>(h: i64) -> &'a mut Screen {
    unsafe { &mut *(h as *mut Screen) }
}

fn steps_of<'a>(h: i64) -> &'a mut Steps {
    unsafe { &mut *(h as *mut Steps) }
}

native! {
    // Après la création du contexte, une fois pour toutes les vues : 0 rien de possible, 1 en images seulement (OpenGL ES 2), 2 vivant.
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_start(env) -> i32 = {
        if ENGINE.with_borrow(Option::is_none) {
            match unsafe { Engine::new(|n: &CStr| eglGetProcAddress(n.as_ptr())) } {
                Ok(e) => ENGINE.set(Some(e)),
                Err(_) => return 0,
            }
        }
        engine(|e| 1 + i32::from(e.live())).unwrap_or(0)
    };
    // Le contexte est perdu ou détruit : on ne lui demande plus rien.
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_lose(env) = {
        engine(Engine::lose);
        ENGINE.set(None);
    };
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_trim(env) = { engine(|e| unsafe { e.trim() }); };
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_create(env, s: i32, t: i32, dark: u8, large: u8, x: f64, y: f64, side: f64) -> i64 =
        Box::into_raw(Box::new(Screen { block: Block::new(shape(s), tint(t), dark != 0, Place { x, y, side }), view: None, frame: None, large: large != 0, missing: Vec::new() })) as i64;
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_destroy(env, h: i64) = drop(unsafe { Box::from_raw(h as *mut Screen) });
    // La vue a une surface : elle prend sa place dans le moteur.
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_attach(env, h: i64) = {
        let v = view(h);
        v.view = engine(gl::View::new);
        if engine(Engine::live) == Some(false) { v.block.set_pictures(true) }
    };
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_still(env, h: i64, on: u8) = view(h).block.set_still(on != 0);
    // Une connexion ou un retour est en cours : même sans rien dessiner, l'état doit avancer.
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_busy(env, h: i64) -> u8 = (view(h).block.phase() != Phase::Rest).into();
    // Bit 0 : le programme vivant servira ; bit 1 : les images ; 0 : une vignette, jamais dessinée par la carte.
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_wants(env, h: i64) -> i32 = {
        let b = &view(h).block;
        i32::from(b.wants_live()) | i32::from(b.wants_pictures()) << 1
    };
    // Les images à lire avant de dessiner, une par ligne ; vide : tout est là.
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_missing(env, h: i64) -> Object = {
        let v = view(h);
        v.missing = engine(|e| e.missing_for(&v.block, v.large)).unwrap_or_default();
        unsafe { string(env, &v.missing.join("\n")) }
    };
    // L'image de rang `at` de la dernière liste. Faux : elle n'est pas arrivée.
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_load(env, h: i64, at: i32, w: i32, hh: i32, buffer: Object) -> u8 = {
        let v = view(h);
        let (Some(name), Some((w, hh, px))) = (v.missing.get(at as usize), unsafe { pixels(env, buffer, w, hh) }) else { return 0 };
        engine(|e| unsafe { e.load(name, w, hh, px) }.is_ok()).unwrap_or(false).into()
    };
    // Les textures sont là : les programmes font leur premier dessin hors écran.
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_warm(env, h: i64) = {
        let v = view(h);
        if let Some(s) = &mut v.view { unsafe { s.warm(&v.block, v.large) } }
    };
    // Les pixels de l'image de l'ordinateur ; tampon nul : aucune.
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_picture(env, h: i64, w: i32, hh: i32, buffer: Object) = {
        if let Some(s) = &mut view(h).view {
            let _ = unsafe { s.set_picture(pixels(env, buffer, w, hh)) };
        }
    };
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_setPicture(env, h: i64, w: f64, hh: f64) = view(h).block.set_picture((w > 0.0).then_some((w, hh)));
    // Avance et garde l'instantané s'il le faut. Rend : bit 0 bouge, bits 1 et 2 programme, bits 4 à 7 phase, bits 8 à 15 opacité
    // de la surface, bits 16 à 23 opacité de l'image de l'ordinateur au niveau fixe.
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_tick(env, h: i64, now: f64) -> i32 = {
        let v = view(h);
        if let Some(s) = &mut v.view { unsafe { s.judge(&mut v.block) } }
        let f = v.block.tick(now);
        if let (true, Some(s)) = (f.capture, &mut v.view) { unsafe { s.capture() } }
        v.frame = Some(f);
        let share = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as i32;
        i32::from(f.moving) | (f.program as i32) << 1 | (f.phase as i32) << 4 | share(f.cover) << 8 | share(f.still_picture()) << 16
    };
    // Taille du rendu demandée par la dernière image : largeur dans les 16 bits bas, hauteur au-dessus.
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_size(env, h: i64) -> i32 = view(h).frame.map_or(0, |f| f.width as i32 | (f.height as i32) << 16);
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_draw(env, h: i64, w: i32, hh: i32) = {
        let v = view(h);
        if let (Some(s), Some(f)) = (&mut v.view, v.frame) {
            // L'opacité de la surface est celle de la vue Android.
            unsafe { s.draw(&Frame { cover: 1.0, ..f }, Look::of(&v.block, v.large), [0, 0, w, hh]) };
        }
    };
    // La session couvre l'écran : rend l'image et l'instantané.
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_rest(env, h: i64) = if let Some(s) = &mut view(h).view { unsafe { s.rest() } };
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_surface(env, h: i64, w: f64, hh: f64, scale: f64) = view(h).block.set_surface(w, hh, scale);
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_reduced(env, h: i64, on: u8) = view(h).block.set_reduced(on != 0);
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_dark(env, h: i64, on: u8) = view(h).block.set_dark(on != 0);
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_look(env, h: i64, s: i32, t: i32) = view(h).block.set_look(shape(s), tint(t));
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_pictures(env, h: i64, on: u8) = view(h).block.set_pictures(on != 0 || engine(Engine::live) == Some(false));
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_stage(env, h: i64, x: f64, y: f64, w: f64, hh: f64) = view(h).block.set_stage((w > 0.0).then_some(Rect { x, y, width: w, height: hh }));
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_place(env, h: i64, x: f64, y: f64, side: f64, ms: f64) = {
        let p = Place { x, y, side };
        if ms > 0.0 { view(h).block.move_to(p, ms) } else { view(h).block.set_place(p) }
    };
    // Le bord d'où entre l'image d'un écran en plus : 0 et 1 le centre, 2 le côté, 3 le temps pour y aller.
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_edge(env, right: u8, w: f64, hh: f64, what: i32) -> f64 = {
        let p = edge_place(if right != 0 { Edge::Right } else { Edge::Left }, w, hh);
        match what { 0 => p.x, 1 => p.y, 2 => p.side, _ => EDGE_MOVE }
    };
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_alive(env, h: i64, on: u8) = view(h).block.set_alive(on != 0);
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_life(env, h: i64, life: f64, ms: f64) = view(h).block.set_life(life, ms);
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_part(env, h: i64, part: f64, ms: f64) = view(h).block.set_part(part, ms);
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_lean(env, h: i64, x: f64, y: f64, now: u8) -> u8 = view(h).block.lean_to(x, y, now != 0).into();
    // NaN : le pointeur est sorti.
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_pointer(env, h: i64, x: f64, y: f64) -> u8 = view(h).block.pointer((!x.is_nan()).then_some((x, y))).into();
    // L'étape n sur of d'une connexion, à partir de 1.
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_step(env, h: i64, n: i32, of: i32) = view(h).block.step(n.max(1) as u32, of.max(1) as u32);
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_beam(env, h: i64, share: f64, ms: f64) = view(h).block.beam(share, ms);
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_open(env, h: i64) = view(h).block.open();
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_videoReady(env, h: i64) = view(h).block.video_ready();
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_close(env, h: i64, x: f64, y: f64, side: f64) = view(h).block.close((side > 0.0).then_some(Place { x, y, side }));
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_backdrop(env, h: i64, on: u8) = view(h).block.set_backdrop(on != 0);
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_fixed(env, h: i64, on: u8) = view(h).block.set_fixed(on != 0);
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_split(env, h: i64, share: f64, ms: f64) = view(h).block.split(share, ms);
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_pose(env, h: i64, beam: f64, opening: f64) = view(h).block.pose(beam, opening);
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_startup(env, h: i64, kind: i32, x0: f64, y0: f64, s0: f64, x1: f64, y1: f64, s1: f64) = view(h).block.startup(
        match kind { 1 => Startup::First, 2 => Startup::Title, _ => Startup::Normal },
        Place { x: x0, y: y0, side: s0 },
        Place { x: x1, y: y1, side: s1 },
    );

    // Les étapes d'une connexion : à part du bloc, sur le fil de l'interface.
    Java_fr_leslignesclaires_kybernow_block_NativeSteps_create(env, route: i32, reduced: u8) -> i64 = Box::into_raw(Box::new(Steps::new(Route::from_u8(route as u8), reduced != 0))) as i64;
    Java_fr_leslignesclaires_kybernow_block_NativeSteps_destroy(env, h: i64) = drop(unsafe { Box::from_raw(h as *mut Steps) });
    Java_fr_leslignesclaires_kybernow_block_NativeSteps_reduced(env, h: i64, on: u8) = steps_of(h).set_reduced(on != 0);
    Java_fr_leslignesclaires_kybernow_block_NativeSteps_at(env, h: i64, stage: i32) = steps_of(h).at(Stage::from_u8(stage as u8));
    Java_fr_leslignesclaires_kybernow_block_NativeSteps_picture(env, h: i64) = steps_of(h).picture();
    // Écrit la vue telle quelle dans un tampon direct de 160 octets : `next`, puis les lignes. Faux : il est trop petit.
    Java_fr_leslignesclaires_kybernow_block_NativeSteps_tick(env, h: i64, now: f64, out: Object) -> u8 = {
        let v = steps_of(h).tick(now);
        const { assert!(size_of::<steps::View>() <= 160) };
        match unsafe { pixels(env, out, 40, 1) } {
            Some((_, _, b)) => {
                unsafe { std::ptr::copy_nonoverlapping((&raw const v).cast::<u8>(), b.as_ptr().cast_mut(), size_of_val(&v)) };
                1
            }
            None => 0,
        }
    };
    // what : 0 le texte, 1 la phrase, 2 l'annonce du lecteur d'écran.
    Java_fr_leslignesclaires_kybernow_block_NativeSteps_key(env, what: i32, label: i32) -> Object = {
        let l = Label::from_u8(label as u8);
        unsafe { string(env, match what { 0 => l.key(), 1 => l.note_key(), _ => steps::SPOKEN_KEY }) }
    };
}
