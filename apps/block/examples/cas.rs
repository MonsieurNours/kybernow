//! Rend les cas de référence du bloc avec le moteur OpenGL, hors écran, et
//! mesure le temps d'un rendu. Pas une app : l'outil de `tools/bloc/gl.sh`.
//!
//!   cas <dossier>    lit <dossier>/cas.txt, écrit <dossier>/<nom>.rvba (960 × 600)
//!
//! Contexte : EGL sans surface sous Linux (OpenGL ES 3, ou 2 avec
//! `KN_GLES=2`) ; OpenGL 4.1 sur Mac, où OpenGL ES n'existe pas.

use kybernow_block::gl::{Engine, Look, View};
use kybernow_block::*;
use std::ffi::{CStr, c_char, c_void};
use std::time::Instant;

unsafe extern "C" {
    fn dlopen(path: *const c_char, flags: i32) -> *mut c_void;
    fn dlsym(lib: *mut c_void, name: *const c_char) -> *mut c_void;
}

unsafe fn function<T: Copy>(lib: *mut c_void, name: &CStr) -> T {
    let p = unsafe { dlsym(lib, name.as_ptr()) };
    assert!(!p.is_null(), "{name:?} absente");
    unsafe { std::mem::transmute_copy(&p) }
}

/// Un contexte sans fenêtre, et où trouver ses fonctions.
#[cfg(target_os = "macos")]
fn context() -> impl FnMut(&CStr) -> *const c_void {
    unsafe {
        let lib = dlopen(c"/System/Library/Frameworks/OpenGL.framework/OpenGL".as_ptr(), 1);
        let choose: extern "C" fn(*const i32, *mut *mut c_void, *mut i32) -> i32 = function(lib, c"CGLChoosePixelFormat");
        let create: extern "C" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> i32 = function(lib, c"CGLCreateContext");
        let current: extern "C" fn(*mut c_void) -> i32 = function(lib, c"CGLSetCurrentContext");
        let (mut format, mut n, mut ctx) = (std::ptr::null_mut(), 0, std::ptr::null_mut());
        assert_eq!(choose([99, 0x4100, 73, 0].as_ptr(), &mut format, &mut n), 0, "format");
        assert_eq!(create(format, std::ptr::null_mut(), &mut ctx), 0, "contexte");
        current(ctx);
        move |name| dlsym(lib, name.as_ptr()).cast_const()
    }
}

#[cfg(not(target_os = "macos"))]
fn context() -> impl FnMut(&CStr) -> *const c_void {
    unsafe {
        let lib = [c"libEGL.so.1", c"libEGL.so"].iter().map(|n| dlopen(n.as_ptr(), 2)).find(|l| !l.is_null()).expect("libEGL absente");
        type P = *mut c_void;
        let find: extern "C" fn(*const c_char) -> *const c_void = function(lib, c"eglGetProcAddress");
        let display: extern "C" fn(P) -> P = function(lib, c"eglGetDisplay");
        let platform = find(c"eglGetPlatformDisplayEXT".as_ptr());
        let init: extern "C" fn(P, *mut i32, *mut i32) -> u32 = function(lib, c"eglInitialize");
        let choose: extern "C" fn(P, *const i32, *mut P, i32, *mut i32) -> u32 = function(lib, c"eglChooseConfig");
        let create: extern "C" fn(P, P, P, *const i32) -> P = function(lib, c"eglCreateContext");
        let current: extern "C" fn(P, P, P, P) -> u32 = function(lib, c"eglMakeCurrent");
        let none = std::ptr::null_mut();
        // La plateforme sans surface de Mesa, sinon l'affichage par défaut.
        let mut d = if platform.is_null() { none } else { std::mem::transmute::<*const c_void, extern "C" fn(u32, P, *const i32) -> P>(platform)(0x31DD, none, std::ptr::null()) };
        if d.is_null() || init(d, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
            d = display(none);
            assert_ne!(init(d, std::ptr::null_mut(), std::ptr::null_mut()), 0, "EGL ne démarre pas");
        }
        let es = std::env::var("KN_GLES").ok().and_then(|v| v.parse().ok()).unwrap_or(3);
        let (mut config, mut n) = (none, 0);
        choose(d, [0x3033, 0, 0x3040, if es == 2 { 4 } else { 0x40 }, 0x3038].as_ptr(), &mut config, 1, &mut n);
        let c = create(d, config, none, [0x3098, es, 0x3038].as_ptr());
        assert!(!c.is_null() && current(d, none, none, c) != 0, "contexte OpenGL ES {es}");
        move |name| find(name.as_ptr())
    }
}


fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("dossier"));
    let mut find = context();
    let e = unsafe { Engine::new(&mut find) }.unwrap();
    let mut screen = View::new(&e);
    println!("{} ; bloc vivant : {}", e.version(), e.live());
    let (w, h) = (960u32, 600u32);
    // La surface de rendu : une texture, lue après chaque cas.
    let (read, finish);
    unsafe {
        let name = |f: &mut dyn FnMut(&CStr) -> *const c_void, n: &CStr| f(n);
        macro_rules! gl { ($n:literal, $t:ty) => { std::mem::transmute::<*const c_void, $t>(name(&mut find, $n)) }; }
        let (mut t, mut b) = (0u32, 0u32);
        gl!(c"glGenTextures", unsafe extern "system" fn(i32, *mut u32))(1, &mut t);
        gl!(c"glBindTexture", unsafe extern "system" fn(u32, u32))(0x0DE1, t);
        let image = gl!(c"glTexImage2D", unsafe extern "system" fn(u32, i32, i32, i32, i32, i32, u32, u32, *const c_void));
        image(0x0DE1, 0, 0x1908, w as i32, h as i32, 0, 0x1908, 0x1401, std::ptr::null());
        gl!(c"glTexParameteri", unsafe extern "system" fn(u32, u32, i32))(0x0DE1, 0x2801, 0x2601);
        gl!(c"glGenFramebuffers", unsafe extern "system" fn(i32, *mut u32))(1, &mut b);
        gl!(c"glBindFramebuffer", unsafe extern "system" fn(u32, u32))(0x8D40, b);
        gl!(c"glFramebufferTexture2D", unsafe extern "system" fn(u32, u32, u32, u32, i32))(0x8D40, 0x8CE0, 0x0DE1, t, 0);
        read = gl!(c"glReadPixels", unsafe extern "system" fn(i32, i32, i32, i32, u32, u32, *mut u8));
        finish = gl!(c"glFinish", unsafe extern "system" fn());
    }
    // Une image brute : largeur, hauteur (32 bits), puis RVBA.
    let raw = |name: &str| {
        let b = std::fs::read(dir.join("textures").join(name.replace('/', "_") + ".rvba")).unwrap_or_else(|_| panic!("{name}.rvba"));
        let n = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
        (n(0), n(4), b[8..].to_vec())
    };
    let picture = raw("entree");
    let mut times = Vec::new();
    // nom vivant grand forme teinte jour x y s feu ouv vie part fixe fond image voile px py lueur
    for line in std::fs::read_to_string(dir.join("cas.txt")).unwrap().lines() {
        let c: Vec<&str> = line.split(' ').collect();
        let v = |i: usize| c[i].parse::<f64>().unwrap();
        let on = |i: usize| c[i] == "1";
        if on(1) && !e.live() {
            continue;
        }
        let shape = if c[3] == "stele" { Shape::Stele } else { Shape::Block };
        let tint = match c[4] { "glacier" => Tint::Glacier, "rubis" => Tint::Rubis, _ => Tint::Spectre };
        let mut b = Block::new(shape, tint, !on(5), Place { x: v(6), y: v(7), side: v(8) });
        b.set_surface(w as f64, h as f64, 1.0);
        b.set_pictures(!on(1));
        b.set_fixed(on(13));
        b.set_part(v(12), 0.0);
        b.set_alive(on(11));
        b.set_veil(v(16));
        b.lean_to(v(17), v(18), true);
        b.pose(v(9), v(10));
        b.set_picture(on(15).then_some((picture.0 as f64, picture.1 as f64)));
        unsafe { screen.set_picture(on(15).then_some((picture.0, picture.1, &picture.2[..]))) }.unwrap();
        let look = Look::of(&b, on(2));
        for name in e.missing(b.program(), look) {
            let (tw, th, px) = raw(&name);
            unsafe { e.load(&name, tw, th, &px) }.unwrap();
        }
        let mut f = b.tick(0.0);
        f.fade = 0.0;
        if !on(14) {
            f.n[8] = 0.0;
        }
        if v(19) > 0.0 {
            (f.n[32], f.n[33]) = (v(19) as f32, 1.0);
        }
        let mut out = vec![0u8; (w * h * 4) as usize];
        unsafe {
            screen.draw(&f, look, [0, 0, w as i32, h as i32]);
            finish();
            // Vingt rendus d'affilée : le temps d'un seul, sans celui de l'attente.
            let t = Instant::now();
            for _ in 0..20 {
                screen.draw(&f, look, [0, 0, w as i32, h as i32]);
                finish();
            }
            times.push((c[0].to_string(), t.elapsed().as_secs_f64() * 50.0));
            read(0, 0, w as i32, h as i32, 0x1908, 0x1401, out.as_mut_ptr());
        }
        // OpenGL lit depuis le bas.
        let rows: Vec<u8> = out.chunks((w * 4) as usize).rev().flatten().copied().collect();
        std::fs::write(dir.join(format!("{}.rvba", c[0])), rows).unwrap();
    }
    for (n, t) in &times {
        println!("{n:24} {t:6.2} ms");
    }
}
