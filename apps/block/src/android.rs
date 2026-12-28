//! Le pont JNI, pour `block/CrystalBlockView.kt`. Tout est appelé sur le fil de
//! dessin de la vue, contexte OpenGL ES courant. Rien que des nombres, sauf les
//! pixels (tampon direct) : ni la caisse `jni`, ni aucune autre.

use crate::gl::{Engine, Slot};
use crate::*;
use std::ffi::{CStr, c_char, c_void};

#[link(name = "EGL")]
unsafe extern "C" {
    fn eglGetProcAddress(name: *const c_char) -> *const c_void;
}

struct View {
    block: Block,
    engine: Option<Engine>,
    frame: Option<Frame>,
}

type Env = *mut *const [*const c_void; 235];
type Object = *mut c_void;

/// L'adresse et la taille d'un `ByteBuffer` direct : fonctions 230 et 231 de la table de JNI.
unsafe fn pixels<'a>(env: Env, buffer: Object, len: usize) -> Option<&'a [u8]> {
    if buffer.is_null() {
        return None;
    }
    unsafe {
        let table = &**env;
        let address: extern "system" fn(Env, Object) -> *const u8 = std::mem::transmute(table[230]);
        let capacity: extern "system" fn(Env, Object) -> i64 = std::mem::transmute(table[231]);
        let p = address(env, buffer);
        (!p.is_null() && capacity(env, buffer) >= len as i64).then(|| std::slice::from_raw_parts(p, len))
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

/// La vue derrière `h`, rendu par `create` ; nul après `destroy`.
fn view<'a>(h: i64) -> &'a mut View {
    unsafe { &mut *(h as *mut View) }
}

native! {
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_create(env, s: i32, t: i32, dark: u8, x: f64, y: f64, side: f64) -> i64 =
        Box::into_raw(Box::new(View { block: Block::new(shape(s), tint(t), dark != 0, Place { x, y, side }), engine: None, frame: None })) as i64;
    // Le contexte peut être déjà perdu : on ne lui demande plus rien, il part avec ses textures.
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_destroy(env, h: i64) = {
        let mut v = unsafe { Box::from_raw(h as *mut View) };
        std::mem::forget(v.engine.take());
    };
    // Après la création du contexte : 0 rien de possible, 1 en images seulement (OpenGL ES 2), 2 vivant.
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_start(env, h: i64) -> i32 = {
        let v = view(h);
        std::mem::forget(v.engine.take());
        match Engine::new(|n: &CStr| unsafe { eglGetProcAddress(n.as_ptr()) }) {
            Ok(e) => {
                let live = e.live();
                if !live { v.block.set_pictures(true) }
                v.engine = Some(e);
                1 + i32::from(live)
            }
            Err(_) => 0,
        }
    };
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_texture(env, h: i64, program: i32, slot: i32, w: i32, hh: i32, buffer: Object) = {
        const SLOTS: [Slot; 9] = [Slot::Picture, Slot::MapX, Slot::MapY, Slot::Plaster, Slot::Crystal, Slot::Light, Slot::Facets, Slot::Off, Slot::Floor];
        if let (Some(e), Some(px)) = (&mut view(h).engine, unsafe { pixels(env, buffer, (w * hh * 4) as usize) }) {
            e.set_texture(if program == 0 { Program::Live } else { Program::Pictures }, SLOTS[slot as usize % 9], w as u32, hh as u32, px);
        }
    };
    // Les pixels de l'image de l'ordinateur ; tampon nul : aucune.
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_picture(env, h: i64, w: i32, hh: i32, buffer: Object) = {
        if let Some(e) = &mut view(h).engine {
            e.set_picture(unsafe { pixels(env, buffer, (w * hh * 4) as usize) }.map(|px| (w as u32, hh as u32, px)));
        }
    };
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_setPicture(env, h: i64, w: f64, hh: f64) = view(h).block.set_picture((w > 0.0).then_some((w, hh)));
    // Avance et garde l'instantané s'il le faut. Rend : bit 0 bouge, bit 1 en images, bits 4 à 7 phase, bits 8 à 15 opacité de la surface.
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_tick(env, h: i64, now: f64) -> i32 = {
        let v = view(h);
        let f = v.block.tick(now);
        if let (true, Some(e)) = (f.capture, &mut v.engine) { e.capture() }
        v.frame = Some(f);
        i32::from(f.moving) | (f.program as i32) << 1 | (f.phase as i32) << 4 | ((f.cover * 255.0).round() as i32) << 8
    };
    // Taille du rendu demandée par la dernière image : largeur dans les 16 bits bas, hauteur au-dessus.
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_size(env, h: i64) -> i32 = view(h).frame.map_or(0, |f| f.width as i32 | (f.height as i32) << 16);
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_draw(env, h: i64, w: i32, hh: i32) = {
        let v = view(h);
        if let (Some(e), Some(f)) = (&mut v.engine, v.frame) {
            // L'opacité de la surface est celle de la vue Android.
            e.draw(&Frame { cover: 1.0, ..f }, [0, 0, w, hh]);
        }
    };
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_rendered(env, h: i64, ms: f64) = { view(h).block.rendered(ms); };
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_surface(env, h: i64, w: f64, hh: f64, scale: f64) = view(h).block.set_surface(w, hh, scale);
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_reduced(env, h: i64, on: u8) = view(h).block.set_reduced(on != 0);
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_dark(env, h: i64, on: u8) = view(h).block.set_dark(on != 0);
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_look(env, h: i64, s: i32, t: i32) = view(h).block.set_look(shape(s), tint(t));
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_pictures(env, h: i64, on: u8) = {
        let v = view(h);
        v.block.set_pictures(on != 0 || v.engine.as_ref().is_some_and(|e| !e.live()));
    };
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_stage(env, h: i64, x: f64, y: f64, w: f64, hh: f64) = view(h).block.set_stage((w > 0.0).then_some(Rect { x, y, width: w, height: hh }));
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_place(env, h: i64, x: f64, y: f64, side: f64, ms: f64) = {
        let p = Place { x, y, side };
        if ms > 0.0 { view(h).block.move_to(p, ms) } else { view(h).block.set_place(p) }
    };
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_alive(env, h: i64, on: u8) = view(h).block.set_alive(on != 0);
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_part(env, h: i64, part: f64, ms: f64) = view(h).block.set_part(part, ms);
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_lean(env, h: i64, x: f64, y: f64, now: u8) -> u8 = view(h).block.lean_to(x, y, now != 0).into();
    // NaN : le pointeur est sorti.
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_pointer(env, h: i64, x: f64, y: f64) -> u8 = view(h).block.pointer((!x.is_nan()).then_some((x, y))).into();
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_beam(env, h: i64, share: f64, ms: f64) = view(h).block.beam(share, ms);
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_open(env, h: i64) = view(h).block.open();
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_videoReady(env, h: i64) = view(h).block.video_ready();
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_close(env, h: i64, x: f64, y: f64, side: f64) = view(h).block.close((side > 0.0).then_some(Place { x, y, side }));
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_pose(env, h: i64, beam: f64, opening: f64) = view(h).block.pose(beam, opening);
    Java_fr_leslignesclaires_kybernow_block_NativeBlock_startup(env, h: i64, kind: i32, x0: f64, y0: f64, s0: f64, x1: f64, y1: f64, s1: f64) = view(h).block.startup(
        match kind { 1 => Startup::First, 2 => Startup::Title, _ => Startup::Normal },
        Place { x: x0, y: y0, side: s0 },
        Place { x: x1, y: y1, side: s1 },
    );
}
