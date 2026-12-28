//! L'écran d'essai du bloc sous Linux, Raspberry Pi et LG : une fenêtre de SDL
//! et son rendu, comme les vraies apps, le bloc dessiné dans le même contexte,
//! puis un rectangle de SDL par-dessus. Jamais dans une app livrée.
//!
//!   essai <dossier de tools/bloc/prepare.py> [--mesure] [--petit]
//!
//! Touches : espace étape, O entrer, V vidéo prête, F sortir, D démarrage,
//! J thème, G Glacier, S stèle, E éteint, I en images, B bandes noires,
//! M mouvement réduit, Échap finir. `--petit` : textures de 480. `--panne` : le
//! moteur ne démarre pas, comme sans carte graphique ; les images fixes de SDL
//! prennent sa place et les phases avancent quand même.

use kybernow_block::gl::{Engine, Look, View};
use kybernow_block::*;
use std::ffi::{CStr, CString, c_char, c_void};
use std::path::{Path, PathBuf};
use std::time::Instant;

unsafe extern "C" {
    fn dlopen(path: *const c_char, flags: i32) -> *mut c_void;
    fn dlsym(lib: *mut c_void, name: *const c_char) -> *mut c_void;
}

type P = *mut c_void;

macro_rules! sdl {
    ($($name:ident($($t:ty),*) $(-> $r:ty)?;)*) => {
        #[allow(non_snake_case)]
        struct Sdl { $($name: unsafe extern "C" fn($($t),*) $(-> $r)?,)* }
        impl Sdl {
            fn load() -> Sdl {
                let lib = [c"libSDL2-2.0.so.0", c"libSDL2.so", c"libSDL2-2.0.0.dylib"].iter().map(|n| unsafe { dlopen(n.as_ptr(), 2) }).find(|l| !l.is_null()).expect("libSDL2 introuvable");
                Sdl { $($name: unsafe {
                    let p = dlsym(lib, concat!(stringify!($name), "\0").as_ptr().cast());
                    assert!(!p.is_null(), stringify!($name));
                    std::mem::transmute::<P, unsafe extern "C" fn($($t),*) $(-> $r)?>(p)
                },)* }
            }
        }
    };
}

sdl! {
    SDL_Init(u32) -> i32;
    SDL_GetError() -> *const c_char;
    SDL_CreateWindow(*const c_char, i32, i32, i32, i32, u32) -> P;
    SDL_CreateRenderer(P, i32, u32) -> P;
    SDL_GetRendererOutputSize(P, *mut i32, *mut i32) -> i32;
    SDL_GetWindowSize(P, *mut i32, *mut i32);
    SDL_GL_GetProcAddress(*const c_char) -> *const c_void;
    SDL_RenderClear(P) -> i32;
    SDL_RenderFlush(P) -> i32;
    SDL_SetRenderDrawColor(P, u8, u8, u8, u8) -> i32;
    SDL_RenderFillRect(P, *const [i32; 4]) -> i32;
    SDL_CreateTexture(P, u32, i32, i32, i32) -> P;
    SDL_UpdateTexture(P, *const c_void, *const c_void, i32) -> i32;
    SDL_RenderCopy(P, P, *const c_void, *const [i32; 4]) -> i32;
    SDL_SetTextureBlendMode(P, i32) -> i32;
    SDL_SetTextureAlphaMod(P, u8) -> i32;
    SDL_RenderReadPixels(P, *const c_void, u32, *mut c_void, i32) -> i32;
    SDL_RenderPresent(P);
    SDL_PollEvent(*mut [u64; 16]) -> i32;
    SDL_WaitEventTimeout(*mut [u64; 16], i32) -> i32;
}

fn raw(dir: &Path, name: &str) -> (u32, u32, Vec<u8>) {
    let b = std::fs::read(dir.join("textures").join(name.replace('/', "_") + ".rvba")).unwrap_or_else(|_| panic!("{name}.rvba : lancer tools/bloc/prepare.py"));
    let n = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    (n(0), n(4), b[8..].to_vec())
}

/// Les images que ce bloc demandera sous peu. Faux : l'une d'elles ne se lit pas, le bloc passe au niveau fixe.
fn load(e: &Engine, b: &Block, large: bool, dir: &Path) -> bool {
    e.missing_for(b, large).iter().all(|name| {
        let file = dir.join("textures").join(name.replace('/', "_") + ".rvba");
        file.exists() && {
            let (w, h, px) = raw(dir, name);
            unsafe { e.load(name, w, h, &px) }.is_ok()
        }
    })
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = PathBuf::from(args.get(1).expect("dossier de prepare.py"));
    let measure = args.iter().any(|a| a == "--mesure");
    let large = !args.iter().any(|a| a == "--petit");
    let s = Sdl::load();
    unsafe {
        if (s.SDL_Init)(0x20) != 0 {
            panic!("SDL : {:?}", CStr::from_ptr((s.SDL_GetError)()));
        }
        let title = CString::new("Essai du bloc").unwrap();
        let window = (s.SDL_CreateWindow)(title.as_ptr(), 0x2FFF0000, 0x2FFF0000, 1280, 800, 0x2020 | 0x4);
        let renderer = (s.SDL_CreateRenderer)(window, -1, 2 | 4);
        assert!(!renderer.is_null(), "SDL : {:?}", CStr::from_ptr((s.SDL_GetError)()));
        (s.SDL_RenderClear)(renderer);
        let engine = if args.iter().any(|a| a == "--panne") { Err("panne demandée".to_string()) } else { Engine::new(|n| (s.SDL_GL_GetProcAddress)(n.as_ptr())) };
        match &engine {
            Ok(e) => println!("{} ; bloc vivant : {}", e.version(), e.live()),
            Err(e) => println!("niveau fixe : {e}"),
        }
        let engine = engine.ok();
        let mut screen = engine.as_ref().map(View::new);

        let mut look = (Shape::Block, Tint::Spectre, true);
        let place = |shape: Shape, w: f64, h: f64| {
            let k = (w / 1280.0).min(h / 800.0);
            Place { x: 278.0 * k, y: 275.0 * k, side: if shape == Shape::Stele { 430.0 } else { 318.0 } * k }
        };
        let mut b = Block::new(look.0, look.1, look.2, place(look.0, 1280.0, 800.0));
        let live = engine.as_ref().is_some_and(Engine::live);
        b.set_pictures(!live);
        b.set_still(engine.is_none());
        let entry = raw(&dir, "entree");
        if let Some(v) = &mut screen {
            v.set_picture(Some((entry.0, entry.1, &entry.2))).unwrap();
        }
        b.set_picture(Some((entry.0 as f64, entry.1 as f64)));
        // La vidéo de l'essai : une texture de SDL, posée sous le bloc.
        let video = (s.SDL_CreateTexture)(renderer, 0x16762004, 0, entry.0 as i32, entry.1 as i32);
        (s.SDL_UpdateTexture)(video, std::ptr::null(), entry.2.as_ptr().cast(), entry.0 as i32 * 4);
        // Le niveau fixe : les deux moitiés, posées par SDL.
        let halves: Vec<P> = if engine.is_some() { Vec::new() } else {
            ["plongee/images-png/g-nuit", "plongee/images-png/d-spectre-nuit"].iter().map(|n| {
                let (w, h, px) = raw(&dir, n);
                let t = (s.SDL_CreateTexture)(renderer, 0x16762004, 0, w as i32, h as i32);
                (s.SDL_UpdateTexture)(t, std::ptr::null(), px.as_ptr().cast(), w as i32 * 4);
                (s.SDL_SetTextureBlendMode)(t, 1);
                t
            }).collect()
        };
        let (mut stage, mut playing, mut size, mut moving, mut alive, mut calm, mut images) = (false, false, (0, 0), true, true, false, false);
        let start = Instant::now();
        // Mesure : ce qu'on fait, et quand.
        let script: &[(f64, &str)] = &[(500.0, "repos"), (2500.0, "o"), (4000.0, "v"), (4800.0, "pendant"), (5800.0, "f"), (7300.0, "fin")];
        let (mut step, mut label, mut last) = (0, "départ", f64::NAN);
        let mut gaps: Vec<f64> = Vec::new();
        let mut costs: Vec<f64> = Vec::new();
        let (mut quit, mut dirty, mut warm) = (false, true, false);
        while !quit {
            let mut key = String::new();
            let mut event = [0u64; 16];
            // Rien ne bouge : la boucle dort jusqu'au prochain événement.
            let mut have = if moving || dirty { (s.SDL_PollEvent)(&mut event) } else { (s.SDL_WaitEventTimeout)(&mut event, if measure { 20 } else { 1000 }) };
            while have != 0 {
                let bytes = std::slice::from_raw_parts(event.as_ptr().cast::<u8>(), 128);
                let int = |i: usize| i32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
                match int(0) {
                    0x100 => quit = true,
                    0x300 if bytes[13] == 0 => key = char::from_u32(int(20) as u32).unwrap_or(' ').to_string(),
                    0x400 => dirty |= b.pointer(Some((int(20) as f64, int(24) as f64))),
                    0x200 => dirty = true,
                    _ => {}
                }
                have = (s.SDL_PollEvent)(&mut event);
            }
            let now = start.elapsed().as_secs_f64() * 1000.0;
            if measure && step < script.len() && now > script[step].0 {
                gaps.sort_by(f64::total_cmp);
                costs.sort_by(f64::total_cmp);
                let at = |l: &[f64], p: f64| l.get(((l.len() as f64 * p) as usize).min(l.len().max(1) - 1)).copied().unwrap_or(0.0);
                println!("MESURE {label} : {} images ; écart médian {:.1} ms, 99 % sous {:.1} ; dessin {:.2} ms, au plus {:.2} ({:?})", costs.len(), at(&gaps, 0.5), at(&gaps, 0.99), at(&costs, 0.5), costs.last().unwrap_or(&0.0), b.phase());
                (gaps, costs, last) = (Vec::new(), Vec::new(), f64::NAN);
                label = script[step].1;
                key = if label.len() == 1 { label.into() } else { String::new() };
                quit |= label == "fin";
                step += 1;
            }
            let (mut w, mut h, mut pw, mut ph) = (0, 0, 0, 0);
            (s.SDL_GetWindowSize)(window, &mut w, &mut h);
            (s.SDL_GetRendererOutputSize)(renderer, &mut pw, &mut ph);
            let (fw, fh) = (w as f64, h as f64);
            if size != (w, h) {
                size = (w, h);
                b.set_surface(fw, fh, pw as f64 / fw);
                b.set_place(place(look.0, fw, fh));
                if measure {
                    b.set_stage(Some(Rect { x: 0.0, y: 0.0, width: fw, height: fh }));
                }
                dirty = true;
            }
            dirty |= !key.is_empty();
            match key.as_str() {
                " " => b.beam(0.5, 150.0),
                "o" => b.open(),
                "v" => { playing = true; b.video_ready() }
                "f" => b.close(None),
                "d" => b.startup(Startup::Normal, Place { x: fw / 2.0, y: fh / 2.0, side: 217.0 }, place(look.0, fw, fh)),
                "j" => { look.2 = !look.2; b.set_dark(look.2) }
                "g" | "s" => {
                    if key == "g" { look.1 = if look.1 == Tint::Glacier { Tint::Spectre } else { Tint::Glacier } } else { look.0 = if look.0 == Shape::Stele { Shape::Block } else { Shape::Stele } }
                    if look.0 == Shape::Stele { look.1 = Tint::Rubis } else if look.1 == Tint::Rubis { look.1 = Tint::Spectre }
                    b.set_look(look.0, look.1);
                    b.move_to(place(look.0, fw, fh), 340.0);
                }
                "e" => { alive = !alive; b.set_alive(alive) }
                "i" => { images = !images; b.set_pictures(images || !live) }
                "b" => { stage = !stage; b.set_stage(stage.then_some(Rect { x: 0.0, y: 0.0, width: fw, height: fh })) }
                "m" => { calm = !calm; b.set_reduced(calm) }
                "\u{1b}" => quit = true,
                _ => {}
            }
            if !moving && !dirty {
                continue;
            }
            if let Some(e) = &engine {
                if b.program() != Program::Still && !load(e, &b, large, &dir) {
                    b.set_still(true);
                }
            }
            if let (true, Some(v)) = (!warm, &mut screen) {
                v.warm(&b, large);
                warm = true;
            }
            if let Some(v) = &mut screen {
                v.judge(&mut b);
            }
            let f = b.tick(now);
            if let (true, Some(v)) = (f.capture, &mut screen) {
                v.capture();
            }
            (moving, dirty) = (f.moving, false);
            playing &= f.phase != Phase::Rest;
            // Comme l'app : ce que dessine SDL, le bloc, puis encore SDL. RenderFlush avant de prendre la main.
            (s.SDL_SetRenderDrawColor)(renderer, 0, 0, 0, 255);
            (s.SDL_RenderClear)(renderer);
            if playing {
                let k = (pw as f64 / entry.0 as f64).min(ph as f64 / entry.1 as f64);
                let (vw, vh) = ((entry.0 as f64 * k) as i32, (entry.1 as f64 * k) as i32);
                (s.SDL_RenderCopy)(renderer, video, std::ptr::null(), &[(pw - vw) / 2, (ph - vh) / 2, vw, vh]);
            }
            let t = Instant::now();
            if let (true, Some(v)) = (f.program != Program::Still, &mut screen) {
                (s.SDL_RenderFlush)(renderer);
                v.draw(&f, Look::of(&b, large), [0, 0, pw, ph]);
            } else if f.phase != Phase::Gone && !halves.is_empty() {
                let (p, k) = (b.place(), pw as f64 / fw);
                let at = [((p.x - p.side / 2.0) * k) as i32, ((p.y - p.side / 2.0) * k) as i32, (p.side * k) as i32, (p.side * k) as i32];
                (s.SDL_SetTextureBlendMode)(video, 1);
                for (shade, over) in [(76.0, false), (f.still_picture() * 255.0, true)] {
                    if over {
                        for t in &halves {
                            (s.SDL_SetTextureAlphaMod)(*t, (f.cover * 255.0) as u8);
                            (s.SDL_RenderCopy)(renderer, *t, std::ptr::null(), &at);
                        }
                    }
                    (s.SDL_SetTextureAlphaMod)(video, (shade * f.cover) as u8);
                    (s.SDL_RenderCopy)(renderer, video, std::ptr::null(), std::ptr::null());
                }
                (s.SDL_SetTextureAlphaMod)(video, 255);
            }
            (s.SDL_SetRenderDrawColor)(renderer, 0xF4, 0xF1, 0xFF, 255);
            (s.SDL_RenderFillRect)(renderer, &[pw - 40, ph - 40, 16, 16]);
            costs.push(t.elapsed().as_secs_f64() * 1000.0);
            if let (true, Ok(path)) = (!f.moving, std::env::var("KN_IMAGE")) {
                let mut px = vec![0u8; (pw * ph * 4) as usize];
                (s.SDL_RenderReadPixels)(renderer, std::ptr::null(), 0x16762004, px.as_mut_ptr().cast(), pw * 4);
                let mut out = [pw as u32, ph as u32].map(u32::to_le_bytes).concat();
                out.extend(px);
                std::fs::write(format!("{path}-{:?}.rvba", f.phase).to_lowercase(), out).unwrap();
            }
            (s.SDL_RenderPresent)(renderer);
            let end = start.elapsed().as_secs_f64() * 1000.0;
            if !last.is_nan() {
                gaps.push(end - last);
            }
            last = if moving { end } else { f64::NAN };
            // Sans écran (pilote « offscreen » de SDL), rien ne retient la boucle.
            if end - now < 4.0 {
                std::thread::sleep(std::time::Duration::from_micros(((8.0 - (end - now)) * 1000.0) as u64));
            }
        }
    }
}
