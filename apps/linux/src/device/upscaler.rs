//! L'agrandisseur de l'image (docs/agrandissement.md) : FidelityFX Super
//! Resolution 1.0 d'AMD (licence MIT, `src/native/upscale_gl.c`), dans le
//! contexte du rendu de SDL. L'image, d'abord posée par SDL à sa propre taille
//! (qui la convertit en RVB), est agrandie puis rendue plus nette dans une
//! texture à la taille affichée ; SDL la copie ensuite telle quelle, comme
//! toute autre image.
//!
//! Cette texture est gardée tant que l'image ne change pas : un menu qui
//! s'anime sur un bureau immobile ne refait rien. Quand agrandir, avec quelle
//! netteté : la règle du cœur (`kybernow_core::enlarge`). Créé au premier
//! agrandissement ; sans lui, l'image est étirée par SDL, comme avant.

use std::ffi::{CStr, c_char, c_int, c_void};

use super::sdl;

unsafe extern "C" {
    fn kn_upscale_gl_open(es: c_int, software: c_int, err: *mut c_char, errlen: c_int) -> *mut c_void;
    fn kn_upscale_gl_close(g: *mut c_void);
    fn kn_upscale_gl_draw(g: *mut c_void, sharpen: c_int, fw: c_int, fh: c_int, tw: c_int, th: c_int, sharpness: f32) -> c_int;
    fn kn_upscale_gl_begin(g: *mut c_void);
    fn kn_upscale_gl_end(g: *mut c_void);
    fn kn_upscale_gl_answer(g: *mut c_void) -> f64;
}

type Size = (u32, u32);

/// L'image à sa taille, agrandie, puis nette.
struct Steps {
    from: Size,
    to: Size,
    source: *mut sdl::SDL_Texture,
    large: *mut sdl::SDL_Texture,
    sharp: *mut sdl::SDL_Texture,
    /// L'image et la netteté que `sharp` porte.
    holds: Option<(u64, f32)>,
}

impl Drop for Steps {
    fn drop(&mut self) {
        for t in [self.source, self.large, self.sharp] {
            if !t.is_null() {
                unsafe { sdl::SDL_DestroyTexture(t) };
            }
        }
    }
}

/// Ce rendu sait agrandir : OpenGL sur une vraie carte, qui donne son temps de dessin. `Err` : pourquoi non.
pub fn capable(renderer: *mut sdl::SDL_Renderer) -> Result<(), String> {
    Upscaler::new(renderer).map(|_| ())
}

/// Celui d'une fenêtre : son rendu a son propre contexte.
pub struct Upscaler {
    renderer: *mut sdl::SDL_Renderer,
    gl: *mut c_void,
    steps: Option<Steps>,
    /// Images agrandies de suite sans que la carte ait donné un temps.
    silent: u32,
}

/// Sans une seule réponse pendant tant d'images, la carte ne sait pas dire.
const SILENT: u32 = 300;

impl Upscaler {
    /// `Err` : ce rendu ne sait pas agrandir, et pourquoi.
    pub fn new(renderer: *mut sdl::SDL_Renderer) -> Result<Self, String> {
        let mut info: sdl::SDL_RendererInfo = unsafe { std::mem::zeroed() };
        let known = unsafe { sdl::SDL_GetRendererInfo(renderer, &mut info) } == 0 && !info.name.is_null();
        let name = if known { unsafe { CStr::from_ptr(info.name) }.to_string_lossy().into_owned() } else { String::new() };
        let es = match name.as_str() {
            "opengl" => 0,
            "opengles2" => 1,
            _ => return Err(format!("rendu « {name} »")),
        };
        let mut u = Self { renderer, gl: std::ptr::null_mut(), steps: None, silent: 0 };
        // Une cible : le contexte de cette fenêtre devient le contexte courant.
        let probe = u.texture((16, 16))?;
        let mut err = [0 as c_char; 600];
        unsafe {
            if sdl::SDL_SetRenderTarget(renderer, probe) == 0 {
                u.gl = kn_upscale_gl_open(es, c_int::from(cfg!(test)), err.as_mut_ptr(), err.len() as c_int);
            }
            sdl::SDL_SetRenderTarget(renderer, std::ptr::null_mut());
            sdl::SDL_DestroyTexture(probe);
        }
        if u.gl.is_null() {
            return Err(unsafe { CStr::from_ptr(err.as_ptr()) }.to_string_lossy().into_owned());
        }
        Ok(u)
    }

    fn texture(&self, size: Size) -> Result<*mut sdl::SDL_Texture, String> {
        let t = unsafe { sdl::SDL_CreateTexture(self.renderer, sdl::SDL_PIXELFORMAT_ARGB8888, sdl::SDL_TEXTUREACCESS_TARGET, size.0 as c_int, size.1 as c_int) };
        if t.is_null() {
            return Err(format!("texture {} × {} impossible ({})", size.0, size.1, sdl::error()));
        }
        unsafe { sdl::SDL_SetTextureBlendMode(t, sdl::SDL_BLENDMODE_NONE) };
        Ok(t)
    }

    /// La texture à montrer, de `to` pixels, pour l'image `number`. `paint` pose
    /// l'image à sa taille dans la cible courante. `timed` reçoit ce que les
    /// images précédentes ont coûté à la carte (ms). La cible du rendu
    /// redevient la fenêtre.
    pub fn draw(&mut self, number: u64, from: Size, to: Size, sharpness: f32, paint: impl FnOnce(), mut timed: impl FnMut(f64)) -> Result<*mut sdl::SDL_Texture, String> {
        if self.steps.as_ref().is_none_or(|s| (s.from, s.to) != (from, to)) {
            self.steps = None;
            let mut s = Steps { from, to, source: std::ptr::null_mut(), large: std::ptr::null_mut(), sharp: std::ptr::null_mut(), holds: None };
            s.source = self.texture(from)?;
            s.large = self.texture(to)?;
            s.sharp = self.texture(to)?;
            self.steps = Some(s);
            log::info!("agrandissement : {} × {} → {} × {}", from.0, from.1, to.0, to.1);
        }
        let s = self.steps.as_mut().unwrap();
        if s.holds == Some((number, sharpness)) {
            return Ok(s.sharp);
        }
        s.holds = None;
        let (fw, fh, tw, th) = (from.0 as c_int, from.1 as c_int, to.0 as c_int, to.1 as c_int);
        let mut ok = true;
        unsafe {
            ok &= sdl::SDL_SetRenderTarget(self.renderer, s.source) == 0;
            // Le contexte est courant : les réponses arrivées, puis la mesure de cette image.
            loop {
                let ms = kn_upscale_gl_answer(self.gl);
                if ms <= 0.0 {
                    break;
                }
                self.silent = 0;
                timed(ms);
            }
            self.silent += 1;
            kn_upscale_gl_begin(self.gl);
            paint();
            // `SDL_SetRenderTarget` envoie d'abord ce que SDL gardait à tracer.
            for (read, write, sharpen, w, h) in [(s.source, s.large, 0, fw, fh), (s.large, s.sharp, 1, tw, th)] {
                ok &= sdl::SDL_SetRenderTarget(self.renderer, write) == 0;
                ok &= sdl::SDL_GL_BindTexture(read, std::ptr::null_mut(), std::ptr::null_mut()) == 0;
                ok &= kn_upscale_gl_draw(self.gl, sharpen, w, h, tw, th, sharpness) == 0;
                sdl::SDL_GL_UnbindTexture(read);
            }
            kn_upscale_gl_end(self.gl);
            sdl::SDL_SetRenderTarget(self.renderer, std::ptr::null_mut());
        }
        if !ok {
            return Err(format!("tracé refusé ({})", sdl::error()));
        }
        if self.silent >= SILENT {
            return Err("la carte ne dit pas combien de temps elle dessine".into());
        }
        s.holds = Some((number, sharpness));
        Ok(s.sharp)
    }

    #[cfg(test)]
    pub fn shown(&self) -> Option<*mut sdl::SDL_Texture> {
        self.steps.as_ref().map(|s| s.sharp)
    }

    /// L'image n'est plus agrandie : la mémoire de la carte est rendue.
    pub fn rest(&mut self) {
        self.steps = None;
    }
}

impl Drop for Upscaler {
    fn drop(&mut self) {
        // Les textures ont besoin du rendu, le reste de son contexte : rendu courant par une cible.
        if !self.gl.is_null() {
            if let Some(s) = &self.steps {
                unsafe { sdl::SDL_SetRenderTarget(self.renderer, s.source) };
            } else if let Ok(t) = self.texture((16, 16)) {
                unsafe {
                    sdl::SDL_SetRenderTarget(self.renderer, t);
                    kn_upscale_gl_close(self.gl);
                    sdl::SDL_SetRenderTarget(self.renderer, std::ptr::null_mut());
                    sdl::SDL_DestroyTexture(t);
                }
                return;
            }
            unsafe {
                kn_upscale_gl_close(self.gl);
                sdl::SDL_SetRenderTarget(self.renderer, std::ptr::null_mut());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::video::{Format, Frame, Screen};
    use kybernow_core::enlarge::Enlarge;
    use std::ffi::CString;

    /// Des traits fins en biais et des anneaux, à toute taille : l'image reçue et sa référence viennent de la même mire.
    fn chart(w: u32, h: u32) -> Vec<u8> {
        let ink = |x: f64, y: f64| {
            let (px, py) = (x * 960.0, y * 540.0);
            let r = ((px - 700.0).powi(2) + (py - 270.0).powi(2)).sqrt();
            f64::from(if px < 480.0 { ((px * 0.31 + py) / 11.0).rem_euclid(1.0) < 0.22 } else { (r / 9.0).fract() < 0.35 && r < 200.0 })
        };
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let c: f64 = (0..16).map(|k| ink((f64::from(x) + (f64::from(k % 4) + 0.5) / 4.0) / f64::from(w), (f64::from(y) + (f64::from(k / 4) + 0.5) / 4.0) / f64::from(h))).sum();
                let v = (236.0 - c / 16.0 * 210.0).round() as u8;
                out.extend_from_slice(&[v, v, v, 255]);
            }
        }
        out
    }

    fn gap(a: &[u8], b: &[u8]) -> f64 {
        let l: Vec<f64> = a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(p, q)| (30..232).contains(&q[1]) || p[1].abs_diff(q[1]) > 3).map(|(p, q)| (f64::from(p[1]) - f64::from(q[1])).powi(2)).collect();
        l.iter().sum::<f64>() / l.len().max(1) as f64
    }

    /// Dans une vraie fenêtre de SDL (VM Linux ; `kybernow-linux --ignored`) : plus proche de l'original qu'étirée,
    /// en place, éteinte au bit près comme sans lui, et ce que cela coûte à la carte.
    #[test]
    #[ignore = "ouvre une fenêtre de SDL"]
    fn l_image_agrandie_ressemble_a_l_original() {
        // Le rendu par le processeur est accepté ici (`cfg!(test)`) : la VM n'a pas toujours mieux.
        let (from, to) = ((960u32, 540u32), (1920u32, 1080u32));
        unsafe { assert_eq!(sdl::SDL_Init(sdl::SDL_INIT_VIDEO), 0, "{}", sdl::error()) };
        let title = CString::new("essai").unwrap();
        let window = unsafe { sdl::SDL_CreateWindow(title.as_ptr(), 0, 0, 320, 200, sdl::SDL_WINDOW_HIDDEN) };
        let r = unsafe { sdl::SDL_CreateRenderer(window, -1, sdl::SDL_RENDERER_ACCELERATED) };
        assert!(!r.is_null(), "{}", sdl::error());
        let page = unsafe { sdl::SDL_CreateTexture(r, sdl::SDL_PIXELFORMAT_ARGB8888, sdl::SDL_TEXTUREACCESS_TARGET, to.0 as c_int, to.1 as c_int) };
        assert!(!page.is_null(), "{}", sdl::error());
        let frame = Frame { width: from.0, height: from.1, format: Format::Bgra, planes: [chart(from.0, from.1), Vec::new(), Vec::new()], pitch: [from.0 as usize * 4, 0, 0], ..crate::device::video::empty_frame(Format::Bgra) };
        let mut screen = Screen::default();
        let size = (to.0 as i32, to.1 as i32);
        let read = |t: *mut sdl::SDL_Texture| {
            let mut px = vec![0u8; (to.0 * to.1 * 4) as usize];
            unsafe {
                sdl::SDL_SetRenderTarget(r, page);
                sdl::SDL_RenderCopy(r, t, std::ptr::null(), std::ptr::null());
                assert_eq!(sdl::SDL_RenderReadPixels(r, std::ptr::null(), sdl::SDL_PIXELFORMAT_ARGB8888, px.as_mut_ptr().cast(), to.0 as c_int * 4), 0, "{}", sdl::error());
                sdl::SDL_SetRenderTarget(r, std::ptr::null_mut());
            }
            px
        };
        assert!(screen.upload(r, &frame));
        let (soft, wanted) = (read(screen.texture()), chart(to.0, to.1));
        // Éteint : rien de créé.
        let enlarge = Enlarge::default();
        assert!(screen.draw(r, size, Some((&enlarge, true))).is_some() && !screen.upscales());
        // Éteint, le tracé coûte ce qu'il coûtait : sans agrandissement du tout, puis avec lui, éteint.
        let mut time = |how: Option<(&Enlarge, bool)>| {
            let mut all: Vec<f64> = (0..600)
                .map(|_| {
                    let t = std::time::Instant::now();
                    screen.draw(r, size, how);
                    unsafe { sdl::SDL_RenderFlush(r) };
                    t.elapsed().as_secs_f64() * 1e6
                })
                .collect();
            all.sort_by(f64::total_cmp);
            all[all.len() / 2]
        };
        for turn in 1..=3 {
            println!("éteint, tour {turn} : {:.1} µs sans l'agrandissement, {:.1} µs avec", time(None), time(Some((&enlarge, true))));
        }
        enlarge.set(Some(true), "jeu", 40, false);
        assert!(screen.draw(r, size, Some((&enlarge, true))).is_some());
        assert!(screen.upscales(), "{:?}", enlarge.view(kybernow_core::i18n::Lang::Fr, false));
        let sharp = read(screen.sharp());
        let (after, before) = (gap(&sharp, &wanted), gap(&soft, &wanted));
        println!("écart à l'original : {after:.0} agrandie, {before:.0} étirée");
        assert!(after < before * 0.95);
        let moved = |dx: i64, dy: i64| {
            let mut m = sharp.clone();
            let (w, h) = (i64::from(to.0), i64::from(to.1));
            for y in 0..h {
                for x in 0..w {
                    m[((y * w + x) * 4 + 1) as usize] = sharp[(((y + dy).clamp(0, h - 1) * w + (x + dx).clamp(0, w - 1)) * 4 + 1) as usize];
                }
            }
            gap(&m, &wanted)
        };
        assert!([(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|&(x, y)| moved(x, y) > after), "décalée");
        // La même image, redessinée : rien ne se refait ; une autre : si.
        let steps = |s: &Screen| s.sharp();
        let kept = steps(&screen);
        screen.draw(r, size, Some((&enlarge, true)));
        assert_eq!(kept, steps(&screen));
        // Ce que cela coûte, au rythme d'une session.
        for _ in 0..180 {
            assert!(screen.upload(r, &frame));
            screen.draw(r, size, Some((&enlarge, true)));
            unsafe { sdl::SDL_RenderPresent(r) };
            std::thread::sleep(std::time::Duration::from_millis(16));
        }
        println!("temps de la carte : {:?} ms par image ; {:?}", enlarge.cost(), enlarge.view(kybernow_core::i18n::Lang::Fr, false));
        screen.reset();
        unsafe {
            sdl::SDL_DestroyTexture(page);
            sdl::SDL_DestroyRenderer(r);
            sdl::SDL_DestroyWindow(window);
        }
    }
}
