//! Le bloc et la plongée, dessinés sans fenêtre : CGL sur Mac, EGL ailleurs. Le même moteur que dans les apps.

use crate::cristal::peint::load_picture;
use crate::images::straight;
use kybernow_block::gl::{Engine, Look, View};
use kybernow_rules::block::Block;
use std::ffi::{CStr, c_char, c_void};
use std::path::Path;
use tiny_skia::Pixmap;

unsafe extern "C" {
    fn dlopen(path: *const c_char, flags: i32) -> *mut c_void;
    fn dlsym(lib: *mut c_void, name: *const c_char) -> *mut c_void;
}

type P = *mut c_void;

unsafe fn function<T: Copy>(lib: P, name: &CStr) -> T {
    let p = unsafe { dlsym(lib, name.as_ptr()) };
    assert!(!p.is_null(), "{name:?} absente");
    unsafe { std::mem::transmute_copy(&p) }
}

#[cfg(target_os = "macos")]
fn context() -> Box<dyn FnMut(&CStr) -> *const c_void> {
    unsafe {
        let lib = dlopen(c"/System/Library/Frameworks/OpenGL.framework/OpenGL".as_ptr(), 1);
        let choose: extern "C" fn(*const i32, *mut P, *mut i32) -> i32 = function(lib, c"CGLChoosePixelFormat");
        let create: extern "C" fn(P, P, *mut P) -> i32 = function(lib, c"CGLCreateContext");
        let current: extern "C" fn(P) -> i32 = function(lib, c"CGLSetCurrentContext");
        let (mut format, mut n, mut ctx) = (std::ptr::null_mut(), 0, std::ptr::null_mut());
        assert_eq!(choose([99, 0x4100, 73, 0].as_ptr(), &mut format, &mut n), 0, "format");
        assert_eq!(create(format, std::ptr::null_mut(), &mut ctx), 0, "contexte");
        current(ctx);
        Box::new(move |name| dlsym(lib, name.as_ptr()).cast_const())
    }
}

#[cfg(not(target_os = "macos"))]
fn context() -> Box<dyn FnMut(&CStr) -> *const c_void> {
    unsafe {
        let lib = [c"libEGL.so.1", c"libEGL.so"].iter().map(|n| dlopen(n.as_ptr(), 2)).find(|l| !l.is_null()).expect("libEGL absente");
        let find: extern "C" fn(*const c_char) -> *const c_void = function(lib, c"eglGetProcAddress");
        let init: extern "C" fn(P, *mut i32, *mut i32) -> u32 = function(lib, c"eglInitialize");
        let choose: extern "C" fn(P, *const i32, *mut P, i32, *mut i32) -> u32 = function(lib, c"eglChooseConfig");
        let create: extern "C" fn(P, P, P, *const i32) -> P = function(lib, c"eglCreateContext");
        let current: extern "C" fn(P, P, P, P) -> u32 = function(lib, c"eglMakeCurrent");
        let none: P = std::ptr::null_mut();
        let platform = find(c"eglGetPlatformDisplayEXT".as_ptr());
        assert!(!platform.is_null(), "EGL sans plateforme");
        // La plateforme sans surface de Mesa.
        let d = std::mem::transmute::<*const c_void, extern "C" fn(u32, P, *const i32) -> P>(platform)(0x31DD, none, std::ptr::null());
        assert!(!d.is_null() && init(d, std::ptr::null_mut(), std::ptr::null_mut()) != 0, "EGL ne démarre pas");
        let (mut config, mut n) = (none, 0);
        choose(d, [0x3033, 0, 0x3040, 0x40, 0x3038].as_ptr(), &mut config, 1, &mut n);
        let c = create(d, config, none, [0x3098, 3, 0x3038].as_ptr());
        assert!(!c.is_null() && current(d, none, none, c) != 0, "contexte OpenGL ES 3");
        Box::new(move |name| find(name.as_ptr()))
    }
}

pub struct Offscreen {
    engine: Engine,
    find: Box<dyn FnMut(&CStr) -> *const c_void>,
    size: (u32, u32),
    target: (u32, u32),
}

/// Un bloc et ce qu'il garde d'une image à l'autre.
pub struct Slab {
    view: View,
    picture: Option<String>,
    /// L'image d'avant : elle n'est dessinée que s'il faut en garder un instantané.
    last: Option<(kybernow_rules::block::Frame, Look)>,
}

macro_rules! gl { ($s:expr, $n:literal, $t:ty) => { std::mem::transmute::<*const c_void, $t>(($s.find)($n)) }; }

impl Offscreen {
    pub fn new() -> Offscreen {
        let mut find = context();
        let engine = unsafe { Engine::new(&mut find) }.expect("moteur du bloc");
        Offscreen { engine, find, size: (0, 0), target: (0, 0) }
    }

    pub fn slab(&self) -> Slab {
        Slab { view: View::new(&self.engine), picture: None, last: None }
    }

    fn resize(&mut self, w: u32, h: u32) {
        if self.size == (w, h) {
            return;
        }
        self.size = (w, h);
        let (t, b) = (&mut self.target.0 as *mut u32, &mut self.target.1 as *mut u32);
        unsafe {
            if *t == 0 {
                gl!(self, c"glGenTextures", unsafe extern "system" fn(i32, *mut u32))(1, t);
                gl!(self, c"glGenFramebuffers", unsafe extern "system" fn(i32, *mut u32))(1, b);
            }
            gl!(self, c"glBindTexture", unsafe extern "system" fn(u32, u32))(0x0DE1, *t);
            gl!(self, c"glTexImage2D", unsafe extern "system" fn(u32, i32, i32, i32, i32, i32, u32, u32, *const c_void))(0x0DE1, 0, 0x1908, w as i32, h as i32, 0, 0x1908, 0x1401, std::ptr::null());
            gl!(self, c"glTexParameteri", unsafe extern "system" fn(u32, u32, i32))(0x0DE1, 0x2801, 0x2601);
            gl!(self, c"glBindFramebuffer", unsafe extern "system" fn(u32, u32))(0x8D40, *b);
            gl!(self, c"glFramebufferTexture2D", unsafe extern "system" fn(u32, u32, u32, u32, i32))(0x8D40, 0x8CE0, 0x0DE1, *t, 0);
        }
    }

    /// Avance le bloc jusqu'à `now` et le dessine s'il y a lieu ; rend l'image quand `keep`.
    pub fn draw(&mut self, slab: &mut Slab, block: &mut Block, backdrop: Option<&str>, now: f64, keep: bool) -> Option<(Pixmap, f32)> {
        let fresh = (slab.picture.as_deref() != backdrop).then(|| backdrop.and_then(load_picture));
        if let Some(p) = &fresh {
            slab.picture = backdrop.map(String::from);
            block.set_picture(p.as_ref().map(|p| (p.width() as f64, p.height() as f64)));
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../brand/v3/produits");
        for n in self.engine.missing_for(block, true) {
            // Jamais par `Pixmap` : ces octets ne sont pas prémultipliés.
            let png = std::fs::read(root.join(format!("{n}.png"))).or_else(|_| std::fs::read(root.join(format!("{}.png", n.replace("/images/", "/images-png/"))))).unwrap_or_else(|e| panic!("{n} : {e}"));
            let (w, h, px) = straight(&png).expect("png");
            unsafe { self.engine.load(&n, w, h, &px) }.expect("texture");
        }
        let f = block.tick(now);
        self.resize(f.width.max(1), f.height.max(1));
        if f.capture {
            // L'état d'avant, avec l'image d'avant.
            unsafe {
                gl!(self, c"glBindFramebuffer", unsafe extern "system" fn(u32, u32))(0x8D40, self.target.1);
                if let Some((f, l)) = &slab.last { slab.view.draw(f, *l, [0, 0, self.size.0 as i32, self.size.1 as i32]) }
                slab.view.capture()
            };
        }
        if let Some(p) = fresh {
            unsafe { slab.view.set_picture(p.as_ref().map(|p| (p.width(), p.height(), p.data()))) }.expect("image du bloc");
        }
        slab.last = Some((f, Look::of(block, true)));
        if !keep {
            return None;
        }
        let (w, h) = self.size;
        unsafe {
            gl!(self, c"glBindFramebuffer", unsafe extern "system" fn(u32, u32))(0x8D40, self.target.1);
            slab.view.draw(&f, Look::of(block, true), [0, 0, w as i32, h as i32]);
        }
        let mut px = vec![0u8; (w * h * 4) as usize];
        unsafe { gl!(self, c"glReadPixels", unsafe extern "system" fn(i32, i32, i32, i32, u32, u32, *mut u8))(0, 0, w as i32, h as i32, 0x1908, 0x1401, px.as_mut_ptr()) };
        let rows: Vec<u8> = px.chunks((w * 4) as usize).rev().flatten().copied().collect();
        let mut p = Pixmap::new(w, h)?;
        p.data_mut().copy_from_slice(&rows);
        p.data_mut().chunks_mut(4).for_each(|c| c[3] = 255);
        Some((p, f.cover))
    }
}
