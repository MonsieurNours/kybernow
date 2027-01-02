//! Le dessin de l'agrandissement (docs/agrandissement.md, « Comment, sur
//! Android ») : une image du décodeur, lue sans copie par la puce graphique,
//! agrandie (EASU) puis rendue plus nette (RCAS) sur la surface de la
//! `SurfaceView`. OpenGL ES 3, que tous ces appareils ont ; les nuanceurs sont
//! ceux de PyroWave (`shaders/fsr.glsl`).
//!
//! En HDR10, l'image reste en PQ sur 10 bits d'un bout à l'autre, et la surface
//! est annoncée BT.2020 PQ. Il faut alors lire les valeurs du décodeur telles
//! quelles (`GL_EXT_YUV_target`) : une puce qui ne sait pas n'agrandit pas le HDR.

use std::ffi::{c_char, c_int, c_uint, c_void, CStr, CString};
use std::os::fd::{IntoRawFd, OwnedFd};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use kybernow_core::profile::HdrLuminance;
use ndk::media::image_reader::Image;
use ndk::native_window::NativeWindow;

type Ptr = *mut c_void;
type Size = (u32, u32);

#[link(name = "EGL")]
unsafe extern "C" {
    fn eglGetDisplay(native: Ptr) -> Ptr;
    fn eglInitialize(d: Ptr, major: *mut c_int, minor: *mut c_int) -> c_uint;
    fn eglQueryString(d: Ptr, name: c_int) -> *const c_char;
    fn eglChooseConfig(d: Ptr, attrs: *const c_int, out: *mut Ptr, size: c_int, count: *mut c_int) -> c_uint;
    fn eglGetConfigAttrib(d: Ptr, config: Ptr, attr: c_int, v: *mut c_int) -> c_uint;
    fn eglCreateContext(d: Ptr, config: Ptr, share: Ptr, attrs: *const c_int) -> Ptr;
    fn eglDestroyContext(d: Ptr, c: Ptr) -> c_uint;
    fn eglCreatePbufferSurface(d: Ptr, config: Ptr, attrs: *const c_int) -> Ptr;
    fn eglCreateWindowSurface(d: Ptr, config: Ptr, window: Ptr, attrs: *const c_int) -> Ptr;
    fn eglSurfaceAttrib(d: Ptr, s: Ptr, attr: c_int, v: c_int) -> c_uint;
    fn eglDestroySurface(d: Ptr, s: Ptr) -> c_uint;
    fn eglMakeCurrent(d: Ptr, draw: Ptr, read: Ptr, c: Ptr) -> c_uint;
    fn eglSwapInterval(d: Ptr, n: c_int) -> c_uint;
    fn eglSwapBuffers(d: Ptr, s: Ptr) -> c_uint;
    fn eglGetError() -> c_int;
    fn eglGetProcAddress(name: *const c_char) -> Ptr;
}

#[link(name = "GLESv3")]
unsafe extern "C" {
    fn glGetString(name: c_uint) -> *const c_char;
    fn glGetError() -> c_uint;
    fn glCreateShader(kind: c_uint) -> c_uint;
    fn glShaderSource(s: c_uint, n: c_int, text: *const *const c_char, len: *const c_int);
    fn glCompileShader(s: c_uint);
    fn glGetShaderiv(s: c_uint, what: c_uint, v: *mut c_int);
    fn glGetShaderInfoLog(s: c_uint, size: c_int, len: *mut c_int, log: *mut c_char);
    fn glDeleteShader(s: c_uint);
    fn glCreateProgram() -> c_uint;
    fn glAttachShader(p: c_uint, s: c_uint);
    fn glLinkProgram(p: c_uint);
    fn glGetProgramiv(p: c_uint, what: c_uint, v: *mut c_int);
    fn glUseProgram(p: c_uint);
    fn glGetUniformLocation(p: c_uint, name: *const c_char) -> c_int;
    fn glUniform1f(at: c_int, x: f32);
    fn glUniform2f(at: c_int, x: f32, y: f32);
    fn glUniform4f(at: c_int, x: f32, y: f32, z: f32, w: f32);
    fn glGenTextures(n: c_int, t: *mut c_uint);
    fn glDeleteTextures(n: c_int, t: *const c_uint);
    fn glBindTexture(target: c_uint, t: c_uint);
    fn glTexStorage2D(target: c_uint, levels: c_int, format: c_uint, w: c_int, h: c_int);
    fn glTexParameteri(target: c_uint, what: c_uint, v: c_int);
    fn glGenFramebuffers(n: c_int, f: *mut c_uint);
    fn glDeleteFramebuffers(n: c_int, f: *const c_uint);
    fn glBindFramebuffer(target: c_uint, f: c_uint);
    fn glFramebufferTexture2D(target: c_uint, at: c_uint, kind: c_uint, t: c_uint, level: c_int);
    fn glCheckFramebufferStatus(target: c_uint) -> c_uint;
    fn glInvalidateFramebuffer(target: c_uint, n: c_int, at: *const c_uint);
    fn glViewport(x: c_int, y: c_int, w: c_int, h: c_int);
    fn glDisable(what: c_uint);
    fn glDrawArrays(mode: c_uint, first: c_int, n: c_int);
    fn glFenceSync(condition: c_uint, flags: c_uint) -> Ptr;
    fn glClientWaitSync(sync: Ptr, flags: c_uint, ns: u64) -> c_uint;
    fn glDeleteSync(sync: Ptr);
    #[cfg(test)]
    fn glReadPixels(x: c_int, y: c_int, w: c_int, h: c_int, format: c_uint, kind: c_uint, out: *mut c_void);
}

const EGL_NONE: c_int = 0x3038;
const EGL_EXTENSIONS: c_int = 0x3055;
const EGL_NATIVE_BUFFER_ANDROID: c_uint = 0x3140;
const EGL_SYNC_NATIVE_FENCE_ANDROID: c_uint = 0x3144;
const GL_TEXTURE_2D: c_uint = 0x0DE1;
const GL_EXTERNAL: c_uint = 0x8D65;
const GL_FRAMEBUFFER: c_uint = 0x8D40;
const GL_COLOR_ATTACHMENT0: c_uint = 0x8CE0;
const GL_COLOR: c_uint = 0x1800;
const GL_LINEAR: c_int = 0x2601;
const GL_NEAREST: c_int = 0x2600;

const VERTEX: &str = "#version 300 es
void main() { gl_Position = vec4(vec2(gl_VertexID == 1 ? 3.0 : -1.0, gl_VertexID == 2 ? 3.0 : -1.0), 0.0, 1.0); }
";
/// L'image du décodeur à sa taille, ligne 0 en haut. `crop` : sa place dans le tampon.
const READ: &str = "#version 300 es
#extension GL_OES_EGL_image_external_essl3 : require
precision highp float;
uniform highp samplerExternalOES img;
uniform vec4 crop;
out vec4 color;
void main() { color = vec4(texture(img, gl_FragCoord.xy * crop.zw + crop.xy).rgb, 1.0); }
";
/// La même en HDR10 : YCbCr BT.2020 en plage réduite sur 10 bits vers R'G'B', toujours en PQ.
const READ_HDR: &str = "#version 300 es
#extension GL_OES_EGL_image_external_essl3 : require
#extension GL_EXT_YUV_target : require
precision highp float;
uniform highp __samplerExternal2DY2YEXT img;
uniform vec4 crop;
out vec4 color;
void main() {
    vec3 c = texture(img, gl_FragCoord.xy * crop.zw + crop.xy).xyz * 1023.0;
    float y = (c.x - 64.0) / 876.0;
    vec2 uv = (c.yz - 512.0) / 896.0;
    color = vec4(clamp(vec3(y + 1.4746 * uv.y, y - 0.16455 * uv.x - 0.57135 * uv.y, y + 1.8814 * uv.x), 0.0, 1.0), 1.0);
}
";
const FSR_HEAD: &str = "#version 300 es
precision highp float;
precision highp int;
uniform highp sampler2D img;
uniform vec2 from;
uniform vec2 to;
uniform float sharpness;
#define FROM from
#define TO to
#define SHARPNESS sharpness
out vec4 color;
";
const FSR: &str = include_str!("../shaders/fsr.glsl");
const EASU: &str = "\nvoid main() { color = vec4(easu(floor(gl_FragCoord.xy)), 1.0); }\n";
/// La dernière passe va à la surface, dont la ligne 0 est en bas.
const RCAS: &str = "\nvoid main() { vec2 p = floor(gl_FragCoord.xy); color = vec4(rcas(vec2(p.x, TO.y - 1.0 - p.y)), 1.0); }\n";

struct Extra {
    client_buffer: unsafe extern "C" fn(*const c_void) -> Ptr,
    create_image: unsafe extern "C" fn(Ptr, Ptr, c_uint, Ptr, *const c_int) -> Ptr,
    destroy_image: unsafe extern "C" fn(Ptr, Ptr) -> c_uint,
    image_texture: unsafe extern "C" fn(c_uint, Ptr),
    create_sync: unsafe extern "C" fn(Ptr, c_uint, *const c_int) -> Ptr,
    wait_sync: unsafe extern "C" fn(Ptr, Ptr, c_int) -> c_int,
    destroy_sync: unsafe extern "C" fn(Ptr, Ptr) -> c_uint,
}

/// La fonction `name` ; son type est celui du champ qui la reçoit.
unsafe fn function<F: Copy>(name: &str) -> Result<F, String> {
    let c = CString::new(name).unwrap();
    let p = unsafe { eglGetProcAddress(c.as_ptr()) };
    if p.is_null() {
        return Err(format!("{name} absente"));
    }
    debug_assert_eq!(size_of::<F>(), size_of::<Ptr>());
    Ok(unsafe { std::mem::transmute_copy(&p) })
}

struct Pass {
    program: c_uint,
    a: c_int,
    b: c_int,
    sharpness: c_int,
}

/// La surface en main, et les deux images intermédiaires.
struct Target {
    surface: Ptr,
    _window: NativeWindow,
    from: Size,
    to: Size,
    /// À la taille reçue, puis agrandie.
    textures: [c_uint; 2],
    buffers: [c_uint; 2],
}

/// Une image de plus de ce temps sur la puce : elle ne répond plus.
const STUCK: Duration = Duration::from_millis(500);

/// Le contexte et ses nuanceurs. Préparé sur un fil à part, puis pris par celui
/// de l'image ; jamais sur deux à la fois.
pub struct Engine {
    display: Ptr,
    config: Ptr,
    context: Ptr,
    idle: Ptr,
    extra: Extra,
    passes: [Pass; 3],
    frame: c_uint,
    metadata: bool,
    pub hdr: bool,
    target: Option<Target>,
}
unsafe impl Send for Engine {}

fn egl(what: &str) -> String {
    format!("{what} ({:#x})", unsafe { eglGetError() })
}

fn text<'a>(p: *const c_char) -> &'a str {
    if p.is_null() { "" } else { unsafe { CStr::from_ptr(p) }.to_str().unwrap_or("") }
}

impl Engine {
    /// `Err` : cette puce graphique ne sait pas, et pourquoi. Le fil appelant
    /// ne garde pas le contexte.
    pub fn new(hdr: bool) -> Result<Self, String> {
        let mut e = Self::open(hdr)?;
        let made = e.prepare();
        unsafe { eglMakeCurrent(e.display, null_mut(), null_mut(), null_mut()) };
        made.map(|()| e)
    }

    /// Le contexte, pris par ce fil, et ce que la puce dit savoir faire.
    fn open(hdr: bool) -> Result<Self, String> {
        unsafe {
            let display = eglGetDisplay(null_mut());
            if eglInitialize(display, null_mut(), null_mut()) == 0 {
                return Err(egl("EGL absent"));
            }
            let has = text(eglQueryString(display, EGL_EXTENSIONS));
            let has = |name: &str| has.split(' ').any(|e| e == name);
            if hdr && !has("EGL_EXT_gl_colorspace_bt2020_pq") {
                return Err("pas de surface HDR10 en OpenGL ES".into());
            }
            let (rgb, alpha) = if hdr { (10, 2) } else { (8, 8) };
            // Surface de fenêtre et hors écran, ES 3, les bits demandés exactement.
            let attrs = [0x3033, 0x0004 | 0x0001, 0x3040, 0x0040, 0x3024, rgb, 0x3023, rgb, 0x3022, rgb, 0x3021, alpha, EGL_NONE];
            let (mut configs, mut n) = ([null_mut(); 32], 0);
            if eglChooseConfig(display, attrs.as_ptr(), configs.as_mut_ptr(), 32, &mut n) == 0 {
                return Err(egl("aucune configuration EGL"));
            }
            let exact = |c: &&Ptr| {
                let mut red = 0;
                eglGetConfigAttrib(display, **c, 0x3024, &mut red) != 0 && red == rgb
            };
            let Some(&config) = configs[..n.max(0) as usize].iter().find(exact) else {
                return Err(format!("pas de surface à {rgb} bits par couleur"));
            };
            let extra = Extra {
                client_buffer: function("eglGetNativeClientBufferANDROID")?,
                create_image: function("eglCreateImageKHR")?,
                destroy_image: function("eglDestroyImageKHR")?,
                image_texture: function("glEGLImageTargetTexture2DOES")?,
                create_sync: function("eglCreateSyncKHR")?,
                wait_sync: function("eglWaitSyncKHR")?,
                destroy_sync: function("eglDestroySyncKHR")?,
            };
            let context = eglCreateContext(display, config, null_mut(), [0x3098, 3, EGL_NONE].as_ptr());
            if context.is_null() {
                return Err(egl("contexte refusé"));
            }
            let pass = || Pass { program: 0, a: -1, b: -1, sharpness: -1 };
            let metadata = hdr && has("EGL_EXT_surface_SMPTE2086_metadata") && has("EGL_EXT_surface_CTA861_3_metadata");
            let mut e = Self { display, config, context, idle: null_mut(), extra, passes: [pass(), pass(), pass()], frame: 0, metadata, hdr, target: None };
            e.idle = eglCreatePbufferSurface(display, config, [0x3057, 1, 0x3056, 1, EGL_NONE].as_ptr());
            e.current(e.idle)?;
            e.check()?;
            Ok(e)
        }
    }

    /// Cette puce graphique sait-elle agrandir en SDR ? Demandé une fois, hors
    /// session, sans préparer de nuanceur : sinon, le réglage ne se montre pas.
    pub fn able() -> bool {
        static ABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ABLE.get_or_init(|| {
            // Sur un fil à part : celui qui demande garde son contexte.
            let asked = std::thread::spawn(|| Self::open(false).map(|_| ())).join();
            match asked {
                Ok(Err(e)) => log::info!("agrandissement : pas ici, {e}"),
                Ok(Ok(())) => return true,
                Err(_) => {}
            }
            false
        })
    }

    fn current(&self, surface: Ptr) -> Result<(), String> {
        if surface.is_null() || unsafe { eglMakeCurrent(self.display, surface, surface, self.context) } == 0 {
            return Err(egl("contexte perdu"));
        }
        Ok(())
    }

    fn check(&self) -> Result<(), String> {
        unsafe {
            let card = text(glGetString(0x1F01));
            // Les essais acceptent un rendu par le processeur, toujours trop lent pour agrandir.
            if !cfg!(test) && ["SwiftShader", "llvmpipe", "softpipe"].iter().any(|s| card.contains(s)) {
                return Err(format!("rendu par le processeur ({card})"));
            }
            let has = text(glGetString(0x1F03));
            for name in ["GL_OES_EGL_image_external_essl3", "GL_EXT_YUV_target"].iter().take(1 + usize::from(self.hdr)) {
                if !has.split(' ').any(|e| e == *name) {
                    return Err(format!("{name} absente ({card})"));
                }
            }
            Ok(())
        }
    }

    fn prepare(&mut self) -> Result<(), String> {
        unsafe {
            let fsr = |body: &str| format!("{FSR_HEAD}{FSR}{body}");
            self.passes = [
                link(if self.hdr { READ_HDR } else { READ }, "crop", "")?,
                link(&fsr(EASU), "from", "to")?,
                link(&fsr(RCAS), "from", "to")?,
            ];
            glGenTextures(1, &mut self.frame);
            glBindTexture(GL_EXTERNAL, self.frame);
            filter(GL_EXTERNAL, GL_LINEAR);
            log::info!("agrandissement : prêt ({}{})", text(glGetString(0x1F01)), if self.hdr { ", HDR10" } else { "" });
            Ok(())
        }
    }

    /// Prend la surface, que le décodeur vient de lâcher. Ses tampons ont
    /// `to` pixels, même si la vue en compte moins (boîtier dont l'interface est
    /// en 1080p sur une sortie en 4K).
    pub fn take(&mut self, window: NativeWindow, from: Size, to: Size, luminance: Option<HdrLuminance>) -> Result<(), String> {
        self.release();
        unsafe {
            let (w, h) = (to.0 as c_int, to.1 as c_int);
            // 43 : R10G10B10A2 (`AHARDWAREBUFFER_FORMAT_R10G10B10A2_UNORM`) ; 1 : R8G8B8A8.
            ndk_sys_geometry(&window, w, h, if self.hdr { 43 } else { 1 })?;
            let pq = [0x309D, 0x3340, EGL_NONE];
            let surface = eglCreateWindowSurface(self.display, self.config, window.ptr().as_ptr().cast(), if self.hdr { pq.as_ptr() } else { null() });
            if surface.is_null() {
                return Err(egl("surface refusée"));
            }
            let mut t = Target { surface, _window: window, from, to, textures: [0; 2], buffers: [0; 2] };
            let made = self.current(surface).and_then(|()| {
                // La plus récente au prochain balayage, sans file d'attente.
                eglSwapInterval(self.display, 0);
                if self.metadata && let Some(l) = luminance {
                    hdr_metadata(self.display, surface, &l);
                }
                glDisable(0x0BD0); // tramage
                glGenTextures(2, t.textures.as_mut_ptr());
                glGenFramebuffers(2, t.buffers.as_mut_ptr());
                for (i, size) in [from, to].into_iter().enumerate() {
                    glBindTexture(GL_TEXTURE_2D, t.textures[i]);
                    glTexStorage2D(GL_TEXTURE_2D, 1, if self.hdr { 0x8059 } else { 0x8058 }, size.0 as c_int, size.1 as c_int);
                    filter(GL_TEXTURE_2D, GL_NEAREST);
                    glBindFramebuffer(GL_FRAMEBUFFER, t.buffers[i]);
                    glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, t.textures[i], 0);
                    if glCheckFramebufferStatus(GL_FRAMEBUFFER) != 0x8CD5 {
                        return Err(format!("image de {} × {} impossible", size.0, size.1));
                    }
                }
                Ok(())
            });
            self.target = Some(t);
            made.inspect_err(|_| self.release())
        }
    }

    pub fn size(&self) -> Option<(Size, Size)> {
        self.target.as_ref().map(|t| (t.from, t.to))
    }

    /// Dessine `image` et la donne à l'écran. Rend la main la puce graphique
    /// ayant fini, avec ce que cela a duré depuis `start`, où le décodeur l'a
    /// lâchée (ms) : le retard ajouté, passage par la file compris.
    pub fn draw(&mut self, image: &Image, ready: Option<OwnedFd>, sharpness: f32, start: Instant) -> Result<f64, String> {
        let Some(t) = &self.target else { return Err("pas de surface".into()) };
        let buffer = image.hardware_buffer().map_err(|e| format!("image illisible ({e:?})"))?;
        let desc = buffer.describe();
        let crop = image.crop_rect().map_err(|e| format!("image illisible ({e:?})"))?;
        let (w, h) = (desc.width.max(1) as f32, desc.height.max(1) as f32);
        // Un rectangle vide : tout le tampon.
        let (cw, ch) = match ((crop.right - crop.left) as f32, (crop.bottom - crop.top) as f32) {
            (cw, ch) if cw > 0.0 && ch > 0.0 => (cw, ch),
            _ => (w, h),
        };
        let (from, to) = ((t.from.0 as f32, t.from.1 as f32), (t.to.0 as f32, t.to.1 as f32));
        unsafe {
            while glGetError() != 0 {}
            let client = (self.extra.client_buffer)(buffer.as_ptr().cast());
            let egl_image = (self.extra.create_image)(self.display, null_mut(), EGL_NATIVE_BUFFER_ANDROID, client, [0x30D2, 1, EGL_NONE].as_ptr());
            if egl_image.is_null() {
                return Err(egl("image du décodeur refusée"));
            }
            if let Some(fd) = ready {
                self.after(fd);
            }
            let [read, easu, rcas] = &self.passes;
            glBindTexture(GL_EXTERNAL, self.frame);
            (self.extra.image_texture)(GL_EXTERNAL, egl_image);
            glBindFramebuffer(GL_FRAMEBUFFER, t.buffers[0]);
            glInvalidateFramebuffer(GL_FRAMEBUFFER, 1, &GL_COLOR_ATTACHMENT0);
            glViewport(0, 0, t.from.0 as c_int, t.from.1 as c_int);
            glUseProgram(read.program);
            glUniform4f(read.a, crop.left as f32 / w, crop.top as f32 / h, cw / w / from.0, ch / h / from.1);
            glDrawArrays(4, 0, 3);

            glViewport(0, 0, t.to.0 as c_int, t.to.1 as c_int);
            glBindFramebuffer(GL_FRAMEBUFFER, t.buffers[1]);
            glInvalidateFramebuffer(GL_FRAMEBUFFER, 1, &GL_COLOR_ATTACHMENT0);
            glBindTexture(GL_TEXTURE_2D, t.textures[0]);
            glUseProgram(easu.program);
            glUniform2f(easu.a, from.0, from.1);
            glUniform2f(easu.b, to.0, to.1);
            glDrawArrays(4, 0, 3);

            glBindFramebuffer(GL_FRAMEBUFFER, 0);
            glInvalidateFramebuffer(GL_FRAMEBUFFER, 1, &GL_COLOR);
            glBindTexture(GL_TEXTURE_2D, t.textures[1]);
            glUseProgram(rcas.program);
            glUniform2f(rcas.a, to.0, to.1);
            glUniform2f(rcas.b, to.0, to.1);
            glUniform1f(rcas.sharpness, sharpness);
            glDrawArrays(4, 0, 3);
            let bad = glGetError();

            let done = glFenceSync(0x9117, 0);
            #[cfg(test)]
            tests::seen(t.to);
            let shown = eglSwapBuffers(self.display, t.surface) != 0;
            // Le décodeur reprend ce tampon à la fin : plus personne ne doit le lire.
            let waited = glClientWaitSync(done, 1, STUCK.as_nanos() as u64);
            let ms = start.elapsed().as_secs_f64() * 1e3;
            glDeleteSync(done);
            (self.extra.destroy_image)(self.display, egl_image);
            if bad != 0 {
                return Err(format!("dessin refusé ({bad:#x})"));
            }
            if !shown {
                return Err(egl("surface perdue"));
            }
            if !matches!(waited, 0x911A | 0x911C) {
                return Err("la puce graphique ne répond plus".into());
            }
            Ok(ms)
        }
    }

    /// La puce attend que l'image soit écrite, sans arrêter ce fil.
    unsafe fn after(&self, fd: OwnedFd) {
        unsafe {
            let fd = fd.into_raw_fd();
            let sync = (self.extra.create_sync)(self.display, EGL_SYNC_NATIVE_FENCE_ANDROID, [0x3145, fd, EGL_NONE].as_ptr());
            if sync.is_null() {
                // EGL ne l'a pas pris : on attend ici.
                let mut p = PollFd { fd, events: 1, revents: 0 };
                poll(&mut p, 1, STUCK.as_millis() as c_int);
                close(fd);
                return;
            }
            (self.extra.wait_sync)(self.display, sync, 0);
            (self.extra.destroy_sync)(self.display, sync);
        }
    }

    /// Rend la surface, que le décodeur peut reprendre ; la dernière image y reste.
    pub fn release(&mut self) {
        let Some(t) = self.target.take() else { return };
        unsafe {
            // Le décodeur la retrouve comme il l'a laissée, avec sa file d'attente.
            if self.current(t.surface).is_ok() {
                eglSwapInterval(self.display, 1);
            }
            if self.current(self.idle).is_ok() {
                glDeleteFramebuffers(2, t.buffers.as_ptr());
                glDeleteTextures(2, t.textures.as_ptr());
            }
            eglDestroySurface(self.display, t.surface);
        }
    }
}

impl Drop for Engine {
    /// Le contexte emporte ses nuanceurs et ses textures. L'affichage EGL est
    /// celui de toute l'app : il reste.
    fn drop(&mut self) {
        self.release();
        unsafe {
            eglMakeCurrent(self.display, null_mut(), null_mut(), null_mut());
            if !self.idle.is_null() {
                eglDestroySurface(self.display, self.idle);
            }
            eglDestroyContext(self.display, self.context);
        }
    }
}

#[repr(C)]
struct PollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}
unsafe extern "C" {
    fn poll(fds: *mut PollFd, n: std::ffi::c_ulong, ms: c_int) -> c_int;
    fn close(fd: c_int) -> c_int;
}

/// Taille et format des tampons de la surface ; l'écran les met à la taille de la vue.
fn ndk_sys_geometry(window: &NativeWindow, w: c_int, h: c_int, format: c_int) -> Result<(), String> {
    #[link(name = "android")]
    unsafe extern "C" {
        fn ANativeWindow_setBuffersGeometry(window: Ptr, w: c_int, h: c_int, format: c_int) -> c_int;
    }
    match unsafe { ANativeWindow_setBuffersGeometry(window.ptr().as_ptr().cast(), w, h, format) } {
        0 => Ok(()),
        e => Err(format!("surface de {w} × {h} refusée ({e})")),
    }
}

/// Les valeurs HDR de l'écran de l'appareil : primaires BT.2020, blanc D65 (`EGL_METADATA_SCALING_EXT` : 50 000).
unsafe fn hdr_metadata(display: Ptr, surface: Ptr, l: &HdrLuminance) {
    let scale = |v: f64| (v * 50_000.0).round() as c_int;
    let values = [0.708, 0.292, 0.170, 0.797, 0.131, 0.046, 0.3127, 0.3290, l.max as f64, l.min as f64];
    unsafe {
        for (i, v) in values.into_iter().enumerate() {
            eglSurfaceAttrib(display, surface, 0x3341 + i as c_int, scale(v));
        }
        eglSurfaceAttrib(display, surface, 0x3360, scale(l.max as f64));
        eglSurfaceAttrib(display, surface, 0x3361, scale(l.full_frame as f64));
    }
}

unsafe fn filter(target: c_uint, f: c_int) {
    unsafe {
        for (what, v) in [(0x2800, f), (0x2801, f), (0x2802, 0x812F), (0x2803, 0x812F)] {
            glTexParameteri(target, what, v);
        }
    }
}

unsafe fn compile(kind: c_uint, source: &str) -> Result<c_uint, String> {
    unsafe {
        let s = glCreateShader(kind);
        glShaderSource(s, 1, &source.as_ptr().cast(), &(source.len() as c_int));
        glCompileShader(s);
        let mut ok = 0;
        glGetShaderiv(s, 0x8B81, &mut ok);
        if ok != 0 {
            return Ok(s);
        }
        let mut log = [0u8; 512];
        glGetShaderInfoLog(s, 511, null_mut(), log.as_mut_ptr().cast());
        glDeleteShader(s);
        Err(format!("nuanceur refusé : {}", CStr::from_bytes_until_nul(&log).map(|c| c.to_string_lossy().into_owned()).unwrap_or_default()))
    }
}

unsafe fn link(fragment: &str, a: &str, b: &str) -> Result<Pass, String> {
    unsafe {
        let v = compile(0x8B31, VERTEX)?;
        let f = compile(0x8B30, fragment).inspect_err(|_| glDeleteShader(v))?;
        let program = glCreateProgram();
        glAttachShader(program, v);
        glAttachShader(program, f);
        glLinkProgram(program);
        glDeleteShader(v);
        glDeleteShader(f);
        let mut ok = 0;
        glGetProgramiv(program, 0x8B82, &mut ok);
        if ok == 0 {
            return Err("nuanceurs incompatibles".into());
        }
        let at = |name: &str| glGetUniformLocation(program, CString::new(name).unwrap().as_ptr());
        Ok(Pass { program, a: at(a), b: if b.is_empty() { -1 } else { at(b) }, sharpness: at("sharpness") })
    }
}

/// Pour les essais de `video.rs` : ce que la surface reçoit.
#[cfg(test)]
pub mod tests {
    use super::*;
    use std::sync::Mutex;

    /// La dernière image donnée à l'écran (RVBA, ligne 0 en haut) ; `None` : ne rien relire.
    pub static LAST: Mutex<Option<(Size, Vec<u8>)>> = Mutex::new(None);

    pub unsafe fn seen(to: Size) {
        let mut last = LAST.lock().unwrap();
        let Some((size, px)) = last.as_mut() else { return };
        let row = to.0 as usize * 4;
        let mut raw = vec![0u8; row * to.1 as usize];
        unsafe { glReadPixels(0, 0, to.0 as c_int, to.1 as c_int, 0x1908, 0x1401, raw.as_mut_ptr().cast()) };
        (*size, *px) = (to, raw.chunks_exact(row).rev().flatten().copied().collect());
    }
}
