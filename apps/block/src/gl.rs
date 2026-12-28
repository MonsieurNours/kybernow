//! Le moteur OpenGL : programmes et textures partagés ([`Engine`]), un état par
//! bloc à l'écran ([`View`]). Il ne sait rien des gestes : [`Block::tick`] lui
//! donne chaque image.
//!
//! OpenGL ES 3.0, ou OpenGL 3.0 et plus. En OpenGL ES 2.0, seul le bloc en
//! images est dessiné ([`Engine::live`] est faux : l'app appelle
//! `Block::set_pictures(true)`). Aucun contexte n'est créé ici : le moteur
//! dessine dans celui de l'app et lui rend l'état qu'il a changé, car le rendu
//! de SDL garde le sien en mémoire.

use crate::{Block, Frame, Phase, Program, Shape, Tint};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::ffi::{CStr, c_char, c_void};
use std::fmt::Write;
use std::rc::Rc;
use std::time::Instant;

type Enum = u32;
type Int = i32;
type Name = u32;

macro_rules! functions {
    ($($name:ident($($arg:ident: $kind:ty),*) $(-> $ret:ty)?;)*) => {
        /// Les fonctions d'OpenGL dont le moteur a besoin, prises au contexte courant.
        #[allow(non_snake_case)]
        struct Gl { $($name: unsafe extern "system" fn($($kind),*) $(-> $ret)?,)* }
        #[allow(non_snake_case)]
        impl Gl {
            fn load(find: &mut dyn FnMut(&CStr) -> *const c_void) -> Result<Gl, String> {
                Ok(Gl { $($name: {
                    let name = concat!("gl", stringify!($name), "\0");
                    let p = find(CStr::from_bytes_with_nul(name.as_bytes()).unwrap());
                    if p.is_null() { return Err(format!("OpenGL : {} absente", &name[..name.len() - 1])); }
                    unsafe { std::mem::transmute::<*const c_void, unsafe extern "system" fn($($kind),*) $(-> $ret)?>(p) }
                },)* })
            }
            $(unsafe fn $name(&self, $($arg: $kind),*) $(-> $ret)? { unsafe { (self.$name)($($arg),*) } })*
        }
    };
}

functions! {
    GetString(name: Enum) -> *const c_char;
    GetIntegerv(name: Enum, out: *mut Int);
    IsEnabled(cap: Enum) -> u8;
    Enable(cap: Enum);
    Disable(cap: Enum);
    BlendFuncSeparate(sc: Enum, dc: Enum, sa: Enum, da: Enum);
    BlendEquation(mode: Enum);
    BlendColor(r: f32, g: f32, b: f32, a: f32);
    Viewport(x: Int, y: Int, w: Int, h: Int);
    CreateShader(kind: Enum) -> Name;
    ShaderSource(s: Name, count: Int, text: *const *const c_char, len: *const Int);
    CompileShader(s: Name);
    GetShaderiv(s: Name, name: Enum, out: *mut Int);
    GetShaderInfoLog(s: Name, max: Int, len: *mut Int, out: *mut c_char);
    DeleteShader(s: Name);
    CreateProgram() -> Name;
    AttachShader(p: Name, s: Name);
    BindAttribLocation(p: Name, index: Name, name: *const c_char);
    LinkProgram(p: Name);
    GetProgramiv(p: Name, name: Enum, out: *mut Int);
    GetProgramInfoLog(p: Name, max: Int, len: *mut Int, out: *mut c_char);
    DeleteProgram(p: Name);
    UseProgram(p: Name);
    GetUniformLocation(p: Name, name: *const c_char) -> Int;
    Uniform1i(at: Int, v: Int);
    Uniform1f(at: Int, v: f32);
    Uniform4fv(at: Int, count: Int, v: *const f32);
    GenTextures(n: Int, out: *mut Name);
    DeleteTextures(n: Int, names: *const Name);
    ActiveTexture(unit: Enum);
    BindTexture(target: Enum, t: Name);
    TexParameteri(target: Enum, name: Enum, v: Int);
    TexImage2D(target: Enum, level: Int, inner: Int, w: Int, h: Int, border: Int, format: Enum, kind: Enum, data: *const c_void);
    GenerateMipmap(target: Enum);
    PixelStorei(name: Enum, v: Int);
    GenBuffers(n: Int, out: *mut Name);
    DeleteBuffers(n: Int, names: *const Name);
    BindBuffer(target: Enum, b: Name);
    BufferData(target: Enum, size: isize, data: *const c_void, usage: Enum);
    EnableVertexAttribArray(i: Name);
    DisableVertexAttribArray(i: Name);
    GetVertexAttribiv(i: Name, name: Enum, out: *mut Int);
    GetVertexAttribPointerv(i: Name, name: Enum, out: *mut *mut c_void);
    VertexAttribPointer(i: Name, size: Int, kind: Enum, norm: u8, stride: Int, at: *const c_void);
    DrawArrays(mode: Enum, first: Int, count: Int);
    GenFramebuffers(n: Int, out: *mut Name);
    DeleteFramebuffers(n: Int, names: *const Name);
    BindFramebuffer(target: Enum, f: Name);
    Finish();
    FramebufferTexture2D(target: Enum, at: Enum, kind: Enum, t: Name, level: Int);
}

const TEXTURE_2D: Enum = 0x0DE1;
const RGBA: Enum = 0x1908;
const UNSIGNED_BYTE: Enum = 0x1401;
const FLOAT: Enum = 0x1406;
const BLEND: Enum = 0x0BE2;
const DEPTH_TEST: Enum = 0x0B71;
const SCISSOR_TEST: Enum = 0x0C11;
const CULL_FACE: Enum = 0x0B44;
const ARRAY_BUFFER: Enum = 0x8892;
const FRAMEBUFFER: Enum = 0x8D40;
const COLOR_ATTACHMENT0: Enum = 0x8CE0;
const TEXTURE0: Enum = 0x84C0;

const LIVE: &str = include_str!("../../../brand/v3/produits/programmes/bloc.es300.frag");
const PICTURES: &str = include_str!("../../../brand/v3/produits/programmes/images.es300.frag");
const PICTURES_ES2: &str = include_str!("../../../brand/v3/produits/programmes/images.es100.frag");

/// Une texture du programme.
#[repr(usize)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    MapX = 1,
    MapY,
    Plaster,
    Crystal,
    Light,
    Facets,
    Off,
    Floor,
}
const SLOTS: usize = 9;
const NAMES: [&CStr; SLOTS] = [c"im", c"cx", c"cy", c"gc", c"dc", c"lu", c"fa", c"de", c"so"];

/// Ce qui décide des textures d'un bloc.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub shape: Shape,
    pub tint: Tint,
    pub dark: bool,
    /// Textures de 960 pixels, sinon 480 (docs/plongee.md, « Quelle taille, quel format »).
    pub large: bool,
}

impl Look {
    pub fn of(b: &Block, large: bool) -> Look {
        let (shape, tint, dark) = b.look();
        Look { shape, tint, dark, large }
    }

    fn files(&self, program: Program) -> Vec<(Slot, String)> {
        let theme = if self.dark { "nuit" } else { "jour" };
        if program == Program::Live {
            let d = if self.large { "plongee/textures/960" } else { "plongee/textures/480" };
            return [(Slot::MapX, "carte-x"), (Slot::MapY, "carte-y"), (Slot::Plaster, "g-cle"), (Slot::Crystal, "d-cle"), (Slot::Light, "lumiere"), (Slot::Facets, "facettes")]
                .map(|(s, n)| (s, format!("{d}/{n}")))
                .into();
        }
        let color = if self.tint == Tint::Glacier { "glacier" } else { "spectre" };
        vec![
            (Slot::Plaster, format!("plongee/images-png/g-{theme}")),
            (Slot::Crystal, if self.shape == Shape::Stele { format!("stele/d-rubis-{theme}") } else { format!("plongee/images-png/d-{color}-{theme}") }),
            (Slot::Off, format!("plongee/images-png/d-eteint-{theme}")),
            (Slot::Floor, format!("plongee/images-png/sol-{color}")),
        ]
    }
}

/// Octets d'une image RVBA, ou `None` si la taille est nulle ou déborde.
fn bytes(w: u32, h: u32) -> Option<usize> {
    let n = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
    (n > 0 && w <= i32::MAX as u32 && h <= i32::MAX as u32).then_some(n)
}

/// L'unité de chaque texture que le programme lit : à la suite, car OpenGL ES
/// 2.0 n'en garantit que huit. Le bloc vivant en a sept, les images cinq.
fn units(program: Program) -> [Option<u32>; SLOTS] {
    let used: &[usize] = if program == Program::Live { &[0, 1, 2, 3, 4, 5, 6] } else { &[0, 3, 4, 7, 8] };
    let mut u = [None; SLOTS];
    for (unit, slot) in used.iter().enumerate() {
        u[*slot] = Some(unit as u32);
    }
    u
}

#[derive(Clone, Copy, Default)]
struct Texture {
    name: Name,
    width: u32,
}

struct Shader {
    program: Name,
    inputs: Int,
    alpha: Int,
}

/// Ce que l'app avait réglé dans le contexte, rendu après chaque dessin.
struct Kept {
    program: Int,
    active: Int,
    texture: Int,
    buffer: Int,
    frame: Int,
    view: [Int; 4],
    caps: [(Enum, bool); 4],
    blend: [Int; 5],
    array: Option<Int>,
    attributes: [bool; 4],
    corner: [Int; 5],
    corner_at: *mut c_void,
}

impl Kept {
    unsafe fn take(gl: &Gl, arrays: bool) -> Kept {
        let one = |name: Enum| {
            let mut v = 0;
            unsafe { gl.GetIntegerv(name, &mut v) };
            v
        };
        let mut view = [0; 4];
        unsafe {
            gl.GetIntegerv(0x0BA2, view.as_mut_ptr());
            let on = |i: Name| {
                let mut v = 0;
                gl.GetVertexAttribiv(i, 0x8622, &mut v);
                v != 0
            };
            let array = arrays.then(|| one(0x85B5));
            // L'attribut 0 est celui du moteur : son réglage d'avant, tel quel.
            let mut corner = [0; 5];
            for (v, k) in corner.iter_mut().zip([0x889F, 0x8623, 0x8625, 0x886A, 0x8624]) {
                gl.GetVertexAttribiv(0, k, v);
            }
            let mut corner_at = std::ptr::null_mut();
            gl.GetVertexAttribPointerv(0, 0x8645, &mut corner_at);
            Kept {
                program: one(0x8B8D),
                active: one(0x84E0),
                texture: one(0x8069),
                buffer: one(0x8894),
                frame: one(0x8CA6),
                view,
                caps: [BLEND, DEPTH_TEST, SCISSOR_TEST, CULL_FACE].map(|c| (c, gl.IsEnabled(c) != 0)),
                blend: [0x80C9, 0x80C8, 0x80CB, 0x80CA, 0x8009].map(one),
                array,
                attributes: [on(0), on(1), on(2), on(3)],
                corner,
                corner_at,
            }
        }
    }

    unsafe fn give_back(self, gl: &Gl, array: Option<(unsafe extern "system" fn(Name), Name)>) {
        unsafe {
            if let (Some((bind, _)), Some(a)) = (array, self.array) {
                bind(a as Name);
            }
            gl.BindBuffer(ARRAY_BUFFER, self.corner[0] as Name);
            // Avec un tableau de sommets à lui, le moteur n'a rien changé à celui de l'app.
            if self.array.is_none() && self.corner[1] > 0 && (self.corner[0] != 0 || !self.corner_at.is_null()) {
                gl.VertexAttribPointer(0, self.corner[1], self.corner[2] as Enum, self.corner[3] as u8, self.corner[4], self.corner_at);
            }
            gl.BindBuffer(ARRAY_BUFFER, self.buffer as Name);
            for (i, on) in self.attributes.into_iter().enumerate().filter(|_| self.array.is_none()) {
                if on { gl.EnableVertexAttribArray(i as Name) } else { gl.DisableVertexAttribArray(i as Name) }
            }
            for (c, on) in self.caps {
                if on { gl.Enable(c) } else { gl.Disable(c) }
            }
            let b = self.blend.map(|v| v as Enum);
            gl.BlendFuncSeparate(b[0], b[1], b[2], b[3]);
            gl.BlendEquation(b[4]);
            gl.Viewport(self.view[0], self.view[1], self.view[2], self.view[3]);
            gl.BindFramebuffer(FRAMEBUFFER, self.frame as Name);
            gl.UseProgram(self.program as Name);
            gl.ActiveTexture(self.active as Enum);
            gl.BindTexture(TEXTURE_2D, self.texture as Name);
        }
    }
}

type Bind = unsafe extern "system" fn(Name);

/// Barrières d'OpenGL ES 3 et d'OpenGL 3.2 : savoir, sans attendre, si la carte a fini.
struct Fences {
    make: unsafe extern "system" fn(Enum, Enum) -> *const c_void,
    wait: unsafe extern "system" fn(*const c_void, Enum, u64) -> Enum,
    drop: unsafe extern "system" fn(*const c_void),
}

/// Ce que partagent tous les blocs d'un contexte.
struct Shared {
    gl: Gl,
    es2: bool,
    version: String,
    live: Option<Shader>,
    pictures: Shader,
    veil: Shader,
    corner: Name,
    black: Texture,
    textures: RefCell<HashMap<String, Texture>>,
    array: Option<(Bind, Name)>,
    drop_array: Option<unsafe extern "system" fn(Int, *const Name)>,
    fences: Option<Fences>,
    lost: Cell<bool>,
}

/// Le moteur d'un contexte OpenGL : programmes et textures, une fois pour tous
/// les blocs de l'app. Chaque bloc a sa [`View`].
pub struct Engine(Rc<Shared>);

impl Engine {
    /// Prend les fonctions du contexte courant (`SDL_GL_GetProcAddress`,
    /// `eglGetProcAddress`) et compile les programmes.
    ///
    /// # Safety
    /// Un contexte OpenGL est courant sur ce fil, `find` rend ses fonctions, et
    /// il le reste à chaque appel du moteur et de ses vues, jusqu'à leur
    /// destruction ou [`Engine::lose`].
    pub unsafe fn new(mut find: impl FnMut(&CStr) -> *const c_void) -> Result<Engine, String> {
        let gl = Gl::load(&mut find)?;
        let version = unsafe {
            let p = gl.GetString(0x1F02);
            if p.is_null() {
                return Err("OpenGL : pas de contexte courant".into());
            }
            CStr::from_ptr(p).to_string_lossy().into_owned()
        };
        let es = version.strip_prefix("OpenGL ES");
        let digits = es.unwrap_or(&version).trim_start_matches(|c: char| !c.is_ascii_digit());
        let number = |s: &str| s.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0);
        let major: u32 = number(digits);
        let minor: u32 = digits.split_once('.').map_or(0, |(_, m)| number(m));
        if major < if es.is_some() { 2 } else { 3 } {
            return Err(format!("OpenGL trop ancien : {version}"));
        }
        let es2 = major == 2;
        // Même programme, autre en-tête : OpenGL de bureau n'a pas le profil ES.
        let header = match (es.is_some(), es2, (major, minor) >= (3, 2)) {
            (true, true, _) => "#version 100",
            (true, false, _) => "#version 300 es",
            (false, _, true) => "#version 150",
            (false, _, false) => "#version 130",
        };
        let build = |body: &str, units: [Option<u32>; SLOTS]| -> Result<Shader, String> {
            let vertex = if es2 { "attribute vec2 p;varying vec2 q;" } else { "in vec2 p;out vec2 q;" };
            let vertex = format!("{header}\n{vertex}void main(){{q=vec2(p.x*.5+.5,.5-p.y*.5);gl_Position=vec4(p,0.,1.);}}\n");
            let fragment = format!("{header}\n{}", body.split_once('\n').map_or("", |b| b.1));
            unsafe { link(&gl, &vertex, &fragment, units) }
        };
        let live = if es2 { None } else { Some(build(LIVE, units(Program::Live))?) };
        let pictures = build(if es2 { PICTURES_ES2 } else { PICTURES }, units(Program::Pictures))?;
        let veil = build(
            if es2 {
                "\nprecision mediump float;varying vec2 q;uniform sampler2D im;uniform float a;void main(){gl_FragColor=vec4(texture2D(im,vec2(q.x,1.-q.y)).rgb,a);}"
            } else {
                "\nprecision highp float;in vec2 q;out vec4 o;uniform sampler2D im;uniform float a;void main(){o=vec4(texture(im,vec2(q.x,1.-q.y)).rgb,a);}"
            },
            units(Program::Pictures),
        )?;
        // Une fonction facultative : absente, on s'en passe.
        macro_rules! maybe {
            ($name:literal) => {{
                let p = if es2 { std::ptr::null() } else { find($name) };
                if p.is_null() { None } else { Some(unsafe { std::mem::transmute(p) }) }
            }};
        }
        // Un contexte au profil « core » refuse de dessiner sans tableau de sommets : le moteur a le sien.
        let make: Option<unsafe extern "system" fn(Int, *mut Name)> = maybe!(c"glGenVertexArrays");
        let bind: Option<Bind> = maybe!(c"glBindVertexArray");
        let drop_array: Option<unsafe extern "system" fn(Int, *const Name)> = maybe!(c"glDeleteVertexArrays");
        let mut array = None;
        if let (Some(make), Some(bind), Some(_)) = (make, bind, drop_array) {
            let mut a = 0;
            unsafe { make(1, &mut a) };
            array = Some((bind, a));
        }
        let fences = match (maybe!(c"glFenceSync"), maybe!(c"glClientWaitSync"), maybe!(c"glDeleteSync")) {
            (Some(make), Some(wait), Some(drop)) => Some(Fences { make, wait, drop }),
            _ => None,
        };
        let mut corner = 0;
        unsafe {
            let kept = Kept::take(&gl, array.is_some());
            gl.GenBuffers(1, &mut corner);
            gl.BindBuffer(ARRAY_BUFFER, corner);
            let triangle: [f32; 6] = [-1.0, -1.0, 3.0, -1.0, -1.0, 3.0];
            gl.BufferData(ARRAY_BUFFER, size_of_val(&triangle) as isize, triangle.as_ptr().cast(), 0x88E4);
            kept.give_back(&gl, array);
        }
        let mut s = Shared { gl, es2, version, live, pictures, veil, corner, black: Texture::default(), textures: RefCell::default(), array, drop_array, fences, lost: Cell::new(false) };
        s.black = unsafe { s.upload(1, 1, &[0, 0, 0, 255], true) }?;
        Ok(Engine(Rc::new(s)))
    }

    /// La carte sait dessiner le bloc vivant ; sinon, `Block::set_pictures(true)`.
    pub fn live(&self) -> bool {
        self.0.live.is_some()
    }

    pub fn version(&self) -> &str {
        &self.0.version
    }

    /// Les images de `brand/v3/produits` qui manquent encore pour dessiner ce
    /// bloc, sans extension : à lire et à donner à [`Engine::load`].
    pub fn missing(&self, program: Program, look: Look) -> Vec<String> {
        if program == Program::Still {
            return Vec::new();
        }
        let have = self.0.textures.borrow();
        look.files(program).into_iter().map(|(_, n)| n).filter(|n| !have.contains_key(n)).collect()
    }

    /// Tout ce que ce bloc peut demander sous peu : à charger avant sa première
    /// image, pour qu'aucune lecture ne tombe pendant un geste.
    pub fn missing_for(&self, b: &Block, large: bool) -> Vec<String> {
        let look = Look::of(b, large);
        let mut all = self.missing(b.program(), look);
        for (wanted, p) in [(b.wants_live() && self.live(), Program::Live), (b.wants_pictures(), Program::Pictures)] {
            if wanted {
                all.extend(self.missing(p, look));
            }
        }
        all.sort();
        all.dedup();
        all
    }

    /// Une image des produits : octets RVBA tels que dans le fichier, alpha non
    /// prémultiplié, ligne du haut d'abord.
    ///
    /// # Safety
    /// Le contexte de [`Engine::new`] est courant.
    pub unsafe fn load(&self, name: &str, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
        let exact = name.ends_with("/carte-x") || name.ends_with("/carte-y");
        let t = unsafe { self.0.upload(width, height, rgba, !exact) }.map_err(|e| format!("{name} : {e}"))?;
        if let Some(old) = self.0.textures.borrow_mut().insert(name.to_string(), t) {
            unsafe { self.0.drop_texture(old) };
        }
        Ok(())
    }

    /// Mémoire comptée : rend les textures du bloc ; elles manqueront de nouveau.
    ///
    /// # Safety
    /// Le contexte de [`Engine::new`] est courant.
    pub unsafe fn trim(&self) {
        for (_, t) in self.0.textures.borrow_mut().drain() {
            unsafe { self.0.drop_texture(t) };
        }
    }

    /// Le contexte est perdu, et tout ce qu'il tenait : ne plus rien lui demander.
    pub fn lose(&self) {
        self.0.lost.set(true);
    }
}

impl Shared {
    unsafe fn upload(&self, w: u32, h: u32, rgba: &[u8], mips: bool) -> Result<Texture, String> {
        let need = bytes(w, h).ok_or_else(|| format!("taille impossible, {w} × {h}"))?;
        if rgba.len() < need {
            return Err(format!("{} octets pour {w} × {h}", rgba.len()));
        }
        let gl = &self.gl;
        let mut t = 0;
        unsafe {
            let kept = Kept::take(gl, self.array.is_some());
            gl.GenTextures(1, &mut t);
            gl.BindTexture(TEXTURE_2D, t);
            // L'envoi de l'app garde ses réglages (SDL y laisse la longueur de ligne de sa dernière texture) :
            // lignes serrées le temps du nôtre. OpenGL ES 2.0 n'a que l'alignement.
            let rows: &[Enum] = if self.es2 { &[0x0CF5] } else { &[0x0CF5, 0x0CF2, 0x0CF3, 0x0CF4] };
            let mut old = [0; 4];
            for (k, v) in rows.iter().zip(&mut old) {
                gl.GetIntegerv(*k, v);
                gl.PixelStorei(*k, if *k == 0x0CF5 { 4 } else { 0 });
            }
            gl.TexImage2D(TEXTURE_2D, 0, if self.es2 { RGBA as Int } else { 0x8058 }, w as Int, h as Int, 0, RGBA, UNSIGNED_BYTE, rgba.as_ptr().cast());
            for (k, v) in rows.iter().zip(old) {
                gl.PixelStorei(*k, v);
            }
            // OpenGL ES 2.0 : pas de niveaux pour une taille qui n'est pas une puissance de deux.
            let mips = mips && (!self.es2 || (w.is_power_of_two() && h.is_power_of_two()));
            if mips {
                gl.GenerateMipmap(TEXTURE_2D);
            }
            let linear = mips || self.es2;
            for (k, v) in [(0x2802, 0x812F), (0x2803, 0x812F), (0x2801, if mips { 0x2703 } else if linear { 0x2601 } else { 0x2600 }), (0x2800, if linear { 0x2601 } else { 0x2600 })] {
                gl.TexParameteri(TEXTURE_2D, k, v);
            }
            kept.give_back(gl, self.array);
        }
        Ok(Texture { name: t, width: w })
    }

    unsafe fn drop_texture(&self, t: Texture) {
        if t.name != 0 && !self.lost.get() {
            unsafe { self.gl.DeleteTextures(1, &t.name) };
        }
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        if self.lost.get() {
            return;
        }
        unsafe {
            for (_, t) in self.textures.take() {
                self.drop_texture(t);
            }
            self.drop_texture(self.black);
            self.gl.DeleteBuffers(1, &self.corner);
            if let (Some((_, a)), Some(drop)) = (self.array, self.drop_array) {
                drop(1, &a);
            }
            for p in self.live.iter().chain([&self.pictures, &self.veil]) {
                self.gl.DeleteProgram(p.program);
            }
        }
    }
}

/// Un bloc à l'écran : son image de l'ordinateur et son instantané.
pub struct View {
    shared: Rc<Shared>,
    picture: Texture,
    snapshot: Texture,
    before: Option<(Frame, Look)>,
    /// Les rendus que la carte n'a peut-être pas finis.
    running: VecDeque<(*const c_void, Instant)>,
}

impl View {
    pub fn new(e: &Engine) -> View {
        View { shared: e.0.clone(), picture: Texture::default(), snapshot: Texture::default(), before: None, running: VecDeque::new() }
    }

    /// L'image de l'ordinateur, en RVBA opaque ; `None` : aucune.
    ///
    /// # Safety
    /// Le contexte de [`Engine::new`] est courant.
    pub unsafe fn set_picture(&mut self, picture: Option<(u32, u32, &[u8])>) -> Result<(), String> {
        let t = match picture {
            Some((w, h, rgba)) => unsafe { self.shared.upload(w, h, rgba, true) }?,
            None => Texture::default(),
        };
        let old = std::mem::replace(&mut self.picture, t);
        unsafe { self.shared.drop_texture(old) };
        Ok(())
    }

    /// Dessine une fois, hors écran, avec chaque programme qui servira sous
    /// peu : un pilote finit souvent de préparer un programme à son premier
    /// dessin, jusqu'à 300 ms qui tomberaient dans l'animation de démarrage. À
    /// appeler une fois les textures chargées, avant la première image.
    ///
    /// # Safety
    /// Le contexte de [`Engine::new`] est courant.
    pub unsafe fn warm(&mut self, b: &Block, large: bool) {
        let s = self.shared.clone();
        let gl = &s.gl;
        let mut n = [0.5; 36];
        n[32..].fill(0.0);
        n[..8].copy_from_slice(&[16.0, 16.0, 8.0, 8.0, 8.0, 0.5, 0.2, 1.0]);
        n[24..29].copy_from_slice(&[0.0, 0.0, 16.0, 16.0, 16.0]);
        for (wanted, program) in [(b.wants_live(), Program::Live), (b.wants_pictures(), Program::Pictures)] {
            if !wanted {
                continue;
            }
            let f = Frame { n, width: 16, height: 16, fade: 0.0, cover: 1.0, program, phase: Phase::Rest, capture: false, moving: false };
            let (mut t, mut frame) = (0, 0);
            unsafe {
                let kept = Kept::take(gl, s.array.is_some());
                gl.GenTextures(1, &mut t);
                gl.BindTexture(TEXTURE_2D, t);
                gl.TexImage2D(TEXTURE_2D, 0, if s.es2 { RGBA as Int } else { 0x8058 }, 16, 16, 0, RGBA, UNSIGNED_BYTE, std::ptr::null());
                gl.TexParameteri(TEXTURE_2D, 0x2801, 0x2601);
                gl.GenFramebuffers(1, &mut frame);
                gl.BindFramebuffer(FRAMEBUFFER, frame);
                gl.FramebufferTexture2D(FRAMEBUFFER, COLOR_ATTACHMENT0, TEXTURE_2D, t, 0);
                self.paint(&f, &Look::of(b, large), [0, 0, 16, 16]);
                gl.Finish();
                kept.give_back(gl, s.array);
                gl.DeleteFramebuffers(1, &frame);
                gl.DeleteTextures(1, &t);
            }
        }
    }

    /// Garde l'image précédente telle qu'elle était. À appeler quand
    /// `Frame::capture` est vrai, avant de changer l'image de l'ordinateur.
    ///
    /// # Safety
    /// Le contexte de [`Engine::new`] est courant.
    pub unsafe fn capture(&mut self) {
        let Some((f, look)) = self.before else { return };
        let s = self.shared.clone();
        let gl = &s.gl;
        let (mut t, mut b) = (0, 0);
        unsafe {
            let kept = Kept::take(gl, s.array.is_some());
            gl.GenTextures(1, &mut t);
            gl.BindTexture(TEXTURE_2D, t);
            gl.TexImage2D(TEXTURE_2D, 0, if s.es2 { RGBA as Int } else { 0x8058 }, f.width as Int, f.height as Int, 0, RGBA, UNSIGNED_BYTE, std::ptr::null());
            for (k, v) in [(0x2802, 0x812F), (0x2803, 0x812F), (0x2801, 0x2601), (0x2800, 0x2601)] {
                gl.TexParameteri(TEXTURE_2D, k, v);
            }
            gl.GenFramebuffers(1, &mut b);
            gl.BindFramebuffer(FRAMEBUFFER, b);
            gl.FramebufferTexture2D(FRAMEBUFFER, COLOR_ATTACHMENT0, TEXTURE_2D, t, 0);
            self.paint(&Frame { cover: 1.0, ..f }, &look, [0, 0, f.width as Int, f.height as Int]);
            kept.give_back(gl, s.array);
            gl.DeleteFramebuffers(1, &b);
            let old = std::mem::replace(&mut self.snapshot, Texture { name: t, width: f.width });
            s.drop_texture(old);
        }
    }

    /// Dessine une image dans `view` (x, y depuis le bas, largeur, hauteur) de
    /// la surface courante. Quand `cover` baisse, elle se mêle à ce qui est
    /// déjà dessiné : la vidéo. Rien n'est dessiné en phase `Gone`, ni au niveau
    /// fixe ([`Program::Still`]).
    ///
    /// # Safety
    /// Le contexte de [`Engine::new`] est courant, avec une surface où dessiner.
    pub unsafe fn draw(&mut self, f: &Frame, look: Look, view: [i32; 4]) {
        let s = self.shared.clone();
        if f.phase == Phase::Gone || f.program == Program::Still || f.width == 0 || f.height == 0 {
            return;
        }
        unsafe {
            let kept = Kept::take(&s.gl, s.array.is_some());
            self.paint(f, &look, view);
            kept.give_back(&s.gl, s.array);
            if let (true, true, Some(x)) = (f.moving, self.running.len() < 8, &s.fences) {
                self.running.push_back(((x.make)(0x9117, 0), Instant::now()));
            }
            if f.fade <= 0.0 {
                s.drop_texture(std::mem::take(&mut self.snapshot));
            }
        }
        self.before = Some((*f, look));
    }

    /// À appeler avant chaque `Block::tick` : dit au bloc si la carte suit.
    /// Seul compte ce qu'elle n'a pas fini ; ni la cadence de l'écran, ni une
    /// app figée un instant n'y changent rien.
    ///
    /// # Safety
    /// Le contexte de [`Engine::new`] est courant.
    pub unsafe fn judge(&mut self, b: &mut Block) {
        let Some(x) = &self.shared.fences else { return };
        while let Some((sync, since)) = self.running.front().copied() {
            // 0x911B : pas fini. Le rendu dure donc au moins depuis `since`.
            let done = unsafe { (x.wait)(sync, 0, 0) } != 0x911B;
            let ms = since.elapsed().as_secs_f64() * 1000.0;
            if !done && ms <= 16.0 {
                return;
            }
            b.rendered(if done { 0.0 } else { ms });
            unsafe { (x.drop)(sync) };
            self.running.pop_front();
        }
    }

    /// La session couvre l'écran : rend l'image et l'instantané ; les textures du
    /// bloc restent, pour revenir sans attendre.
    ///
    /// # Safety
    /// Le contexte de [`Engine::new`] est courant.
    pub unsafe fn rest(&mut self) {
        let s = &self.shared;
        unsafe {
            s.drop_texture(std::mem::take(&mut self.picture));
            s.drop_texture(std::mem::take(&mut self.snapshot));
            if let (Some(x), false) = (&s.fences, s.lost.get()) {
                for (sync, _) in self.running.drain(..) {
                    (x.drop)(sync);
                }
            }
        }
        self.before = None;
    }

    unsafe fn paint(&self, f: &Frame, look: &Look, view: [Int; 4]) {
        let s = &*self.shared;
        let gl = &s.gl;
        let program = if f.program == Program::Live && s.live.is_some() { Program::Live } else { Program::Pictures };
        let shader = if program == Program::Live { s.live.as_ref().unwrap_or(&s.pictures) } else { &s.pictures };
        let mut set = [Texture::default(); SLOTS];
        {
            let have = s.textures.borrow();
            for (slot, name) in look.files(program) {
                set[slot as usize] = have.get(&name).copied().unwrap_or_default();
            }
        }
        set[0] = self.picture;
        let mut n = f.n;
        n[30] = set[Slot::Plaster as usize].width.max(1) as f32;
        unsafe {
            if let Some((bind, a)) = s.array {
                bind(a);
            }
            gl.Viewport(view[0], view[1], view[2], view[3]);
            for c in [DEPTH_TEST, SCISSOR_TEST, CULL_FACE] {
                gl.Disable(c);
            }
            gl.BindBuffer(ARRAY_BUFFER, s.corner);
            gl.EnableVertexAttribArray(0);
            gl.VertexAttribPointer(0, 2, FLOAT, 0, 0, std::ptr::null());
            gl.UseProgram(shader.program);
            gl.Uniform4fv(shader.inputs, n.len() as Int / 4, n.as_ptr());
            gl.BlendEquation(0x8006);
            // Les textures de l'app liées aux mêmes unités sont rendues à la fin.
            let units = units(program);
            let mut bound = [0; SLOTS];
            for (i, t) in set.iter().enumerate() {
                let Some(u) = units[i] else { continue };
                gl.ActiveTexture(TEXTURE0 + u);
                gl.GetIntegerv(0x8069, &mut bound[i]);
                gl.BindTexture(TEXTURE_2D, if t.name == 0 { s.black.name } else { t.name });
            }
            // Devant la vidéo : cover × surface + (1 − cover) × ce qui est déjà là, sans toucher à l'opacité de la fenêtre.
            if f.cover < 1.0 {
                gl.Enable(BLEND);
                gl.BlendColor(0.0, 0.0, 0.0, f.cover);
                gl.BlendFuncSeparate(0x8003, 0x8004, 0, 1);
            } else {
                gl.Disable(BLEND);
            }
            gl.DrawArrays(4, 0, 3);
            if f.fade > 0.0 && self.snapshot.name != 0 {
                gl.ActiveTexture(TEXTURE0);
                gl.BindTexture(TEXTURE_2D, self.snapshot.name);
                gl.UseProgram(s.veil.program);
                gl.Uniform1f(s.veil.alpha, f.fade * f.cover);
                gl.Enable(BLEND);
                gl.BlendFuncSeparate(0x0302, 0x0303, 0, 1);
                gl.DrawArrays(4, 0, 3);
            }
            for (i, b) in bound.iter().enumerate() {
                if let Some(u) = units[i] {
                    gl.ActiveTexture(TEXTURE0 + u);
                    gl.BindTexture(TEXTURE_2D, *b as Name);
                }
            }
        }
    }
}

impl Drop for View {
    fn drop(&mut self) {
        unsafe { self.rest() };
    }
}

unsafe fn link(gl: &Gl, vertex: &str, fragment: &str, units: [Option<u32>; SLOTS]) -> Result<Shader, String> {
    unsafe {
        let p = gl.CreateProgram();
        let mut error = String::new();
        for (kind, text) in [(0x8B31, vertex), (0x8B30, fragment)] {
            let s = gl.CreateShader(kind);
            let at = text.as_ptr().cast();
            let len = text.len() as Int;
            gl.ShaderSource(s, 1, &at, &len);
            gl.CompileShader(s);
            let mut ok = 0;
            gl.GetShaderiv(s, 0x8B81, &mut ok);
            if ok == 0 {
                let _ = write!(error, "{} ", log(|n, l, b| gl.GetShaderInfoLog(s, n, l, b)));
            }
            gl.AttachShader(p, s);
            gl.DeleteShader(s);
        }
        gl.BindAttribLocation(p, 0, c"p".as_ptr());
        gl.LinkProgram(p);
        let mut ok = 0;
        gl.GetProgramiv(p, 0x8B82, &mut ok);
        if ok == 0 {
            let _ = write!(error, "{}", log(|n, l, b| gl.GetProgramInfoLog(p, n, l, b)));
            gl.DeleteProgram(p);
            return Err(format!("programme du bloc : {error}"));
        }
        let mut old = 0;
        gl.GetIntegerv(0x8B8D, &mut old);
        gl.UseProgram(p);
        for (name, unit) in NAMES.iter().zip(units) {
            let at = gl.GetUniformLocation(p, name.as_ptr());
            if let (true, Some(u)) = (at >= 0, unit) {
                gl.Uniform1i(at, u as Int);
            }
        }
        gl.UseProgram(old as Name);
        Ok(Shader { program: p, inputs: gl.GetUniformLocation(p, c"N".as_ptr()), alpha: gl.GetUniformLocation(p, c"a".as_ptr()) })
    }
}

fn log(read: impl Fn(Int, *mut Int, *mut c_char)) -> String {
    let mut b = [0u8; 1024];
    let mut n = 0;
    read(b.len() as Int, &mut n, b.as_mut_ptr().cast());
    String::from_utf8_lossy(&b[..(n.max(0) as usize).min(b.len())]).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tailles_qui_debordent() {
        assert_eq!(bytes(960, 960), Some(960 * 960 * 4));
        assert_eq!(bytes(0, 10), None);
        assert_eq!(bytes(u32::MAX, u32::MAX), None);
        // 32 768 × 32 768 × 4 vaut zéro sur 32 bits : la taille doit être juste, ou refusée.
        assert!(bytes(32_768, 32_768).is_none_or(|n| n as u64 == 1 << 32));
    }

    #[test]
    fn huit_unites_au_plus() {
        for p in [Program::Live, Program::Pictures] {
            let u: Vec<u32> = units(p).into_iter().flatten().collect();
            assert!(u.len() <= 8 && u.iter().all(|u| *u < 8), "{p:?} : {u:?}");
            let look = Look { shape: Shape::Block, tint: Tint::Spectre, dark: true, large: true };
            for (slot, name) in look.files(p) {
                assert!(units(p)[slot as usize].is_some(), "{name} n'a pas d'unité");
            }
        }
    }
}
