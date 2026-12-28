//! Le moteur OpenGL : des textures, deux programmes, un instantané. Il ne sait
//! rien des gestes : [`Block::tick`] lui donne chaque image.
//!
//! OpenGL ES 3.0, ou OpenGL 3.0 et plus. En OpenGL ES 2.0, seul le bloc en
//! images est dessiné ([`Engine::live`] est faux : l'app appelle
//! `Block::set_pictures(true)`). Aucun contexte n'est créé ici : le moteur
//! dessine dans celui de l'app et lui rend l'état qu'il a changé, car le rendu
//! de SDL garde le sien en mémoire.

use crate::{Frame, Program, Shape, Tint};
use std::ffi::{CStr, c_char, c_void};
use std::fmt::Write;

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

/// Une texture du bloc, par l'unité où elle est lue.
#[repr(usize)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Picture,
    MapX,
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

/// Les textures d'un programme et leur fichier dans `brand/v3/produits`, sans
/// extension. `large` : 960 pixels de côté, sinon 480 (docs/plongee.md,
/// « Quelle taille, quel format »).
pub fn files(program: Program, shape: Shape, tint: Tint, dark: bool, large: bool) -> Vec<(Slot, String)> {
    let theme = if dark { "nuit" } else { "jour" };
    if program == Program::Live {
        let d = if large { "plongee/textures/960" } else { "plongee/textures/480" };
        return [(Slot::MapX, "carte-x"), (Slot::MapY, "carte-y"), (Slot::Plaster, "g-cle"), (Slot::Crystal, "d-cle"), (Slot::Light, "lumiere"), (Slot::Facets, "facettes")]
            .map(|(s, n)| (s, format!("{d}/{n}")))
            .into();
    }
    let color = if tint == Tint::Glacier { "glacier" } else { "spectre" };
    vec![
        (Slot::Plaster, format!("plongee/images-png/g-{theme}")),
        (Slot::Crystal, if shape == Shape::Stele { format!("stele/d-rubis-{theme}") } else { format!("plongee/images-png/d-{color}-{theme}") }),
        (Slot::Off, format!("plongee/images-png/d-eteint-{theme}")),
        (Slot::Floor, format!("plongee/images-png/sol-{color}")),
    ]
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
            if self.corner[1] > 0 && (self.corner[0] != 0 || !self.corner_at.is_null()) {
                gl.VertexAttribPointer(0, self.corner[1], self.corner[2] as Enum, self.corner[3] as u8, self.corner[4], self.corner_at);
            }
            gl.BindBuffer(ARRAY_BUFFER, self.buffer as Name);
            for (i, on) in self.attributes.into_iter().enumerate() {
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

pub struct Engine {
    gl: Gl,
    es2: bool,
    version: String,
    live: Option<Shader>,
    pictures: Shader,
    veil: Shader,
    corner: Name,
    black: Texture,
    picture: Texture,
    sets: [[Texture; SLOTS]; 2],
    snapshot: Texture,
    before: Option<Frame>,
    array: Option<(unsafe extern "system" fn(Name), Name)>,
}

impl Engine {
    /// Prend les fonctions du contexte courant (`SDL_GL_GetProcAddress`,
    /// `eglGetProcAddress`) et compile les programmes.
    pub fn new(mut find: impl FnMut(&CStr) -> *const c_void) -> Result<Engine, String> {
        let gl = Gl::load(&mut find)?;
        let version = unsafe {
            let p = gl.GetString(0x1F02);
            if p.is_null() { return Err("OpenGL : pas de contexte courant".into()) }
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
        let build = |body: &str| -> Result<Shader, String> {
            let old = es2 || body.starts_with("#version 100");
            let vertex = if old { "attribute vec2 p;varying vec2 q;" } else { "in vec2 p;out vec2 q;" };
            let vertex = format!("{header}\n{vertex}void main(){{q=vec2(p.x*.5+.5,.5-p.y*.5);gl_Position=vec4(p,0.,1.);}}\n");
            let fragment = format!("{header}\n{}", body.split_once('\n').map_or("", |b| b.1));
            unsafe { link(&gl, &vertex, &fragment) }
        };
        let live = if es2 { None } else { Some(build(LIVE)?) };
        let pictures = build(if es2 { PICTURES_ES2 } else { PICTURES })?;
        let veil = build(if es2 {
            "\nprecision mediump float;varying vec2 q;uniform sampler2D im;uniform float a;void main(){gl_FragColor=vec4(texture2D(im,vec2(q.x,1.-q.y)).rgb,a);}"
        } else {
            "\nprecision highp float;in vec2 q;out vec4 o;uniform sampler2D im;uniform float a;void main(){o=vec4(texture(im,vec2(q.x,1.-q.y)).rgb,a);}"
        })?;
        // Un contexte au profil « core » refuse de dessiner sans tableau de sommets : le sien, s'il n'en a pas.
        let mut vertices = 0;
        let mut array = None;
        if !es2 {
            let (make, bind) = (find(c"glGenVertexArrays"), find(c"glBindVertexArray"));
            if !make.is_null() && !bind.is_null() {
                unsafe {
                    std::mem::transmute::<*const c_void, unsafe extern "system" fn(Int, *mut Name)>(make)(1, &mut vertices);
                    array = Some((std::mem::transmute::<*const c_void, unsafe extern "system" fn(Name)>(bind), vertices));
                }
            }
        }
        let mut corner = 0;
        unsafe {
            let kept = Kept::take(&gl, array.is_some());
            gl.GenBuffers(1, &mut corner);
            gl.BindBuffer(ARRAY_BUFFER, corner);
            let triangle: [f32; 6] = [-1.0, -1.0, 3.0, -1.0, -1.0, 3.0];
            gl.BufferData(ARRAY_BUFFER, size_of_val(&triangle) as isize, triangle.as_ptr().cast(), 0x88E4);
            kept.give_back(&gl, array);
        }
        let mut e = Engine { gl, es2, version, live, pictures, veil, corner, black: Texture::default(), picture: Texture::default(), sets: Default::default(), snapshot: Texture::default(), before: None, array };
        e.black = e.upload(1, 1, &[0, 0, 0, 255], true);
        Ok(e)
    }

    /// La carte sait dessiner le bloc vivant ; sinon, `Block::set_pictures(true)`.
    pub fn live(&self) -> bool {
        self.live.is_some()
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    /// Pose une texture du bloc : octets RVBA tels que dans le fichier, alpha
    /// non prémultiplié, ligne du haut d'abord. Les noms : [`files`].
    pub fn set_texture(&mut self, program: Program, slot: Slot, width: u32, height: u32, rgba: &[u8]) {
        let t = self.upload(width, height, rgba, !matches!(slot, Slot::MapX | Slot::MapY));
        let old = std::mem::replace(&mut self.sets[program as usize][slot as usize], t);
        self.drop_texture(old);
    }

    /// L'image de l'ordinateur, en RVBA opaque ; `None` : aucune.
    pub fn set_picture(&mut self, picture: Option<(u32, u32, &[u8])>) {
        let t = picture.map_or(Texture::default(), |(w, h, rgba)| self.upload(w, h, rgba, true));
        let old = std::mem::replace(&mut self.picture, t);
        self.drop_texture(old);
    }

    fn upload(&self, w: u32, h: u32, rgba: &[u8], mips: bool) -> Texture {
        assert!(rgba.len() >= (w * h * 4) as usize, "texture du bloc : {} octets pour {w} × {h}", rgba.len());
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
        Texture { name: t, width: w }
    }

    fn drop_texture(&self, t: Texture) {
        if t.name != 0 {
            unsafe { self.gl.DeleteTextures(1, &t.name) };
        }
    }

    /// Garde l'image précédente telle qu'elle était. À appeler quand
    /// `Frame::capture` est vrai, avant de changer une texture.
    pub fn capture(&mut self) {
        let Some(f) = self.before else { return };
        let gl = &self.gl;
        let (mut t, mut b) = (0, 0);
        unsafe {
            let kept = Kept::take(gl, self.array.is_some());
            gl.GenTextures(1, &mut t);
            gl.BindTexture(TEXTURE_2D, t);
            gl.TexImage2D(TEXTURE_2D, 0, if self.es2 { RGBA as Int } else { 0x8058 }, f.width as Int, f.height as Int, 0, RGBA, UNSIGNED_BYTE, std::ptr::null());
            for (k, v) in [(0x2802, 0x812F), (0x2803, 0x812F), (0x2801, 0x2601), (0x2800, 0x2601)] {
                gl.TexParameteri(TEXTURE_2D, k, v);
            }
            gl.GenFramebuffers(1, &mut b);
            gl.BindFramebuffer(FRAMEBUFFER, b);
            gl.FramebufferTexture2D(FRAMEBUFFER, COLOR_ATTACHMENT0, TEXTURE_2D, t, 0);
            self.paint(&Frame { cover: 1.0, ..f }, [0, 0, f.width as Int, f.height as Int]);
            kept.give_back(gl, self.array);
            gl.DeleteFramebuffers(1, &b);
        }
        let old = std::mem::replace(&mut self.snapshot, Texture { name: t, width: f.width });
        self.drop_texture(old);
    }

    /// Dessine une image dans `view` (x, y depuis le bas, largeur, hauteur) de
    /// la surface courante. Quand `cover` baisse, elle se mêle à ce qui est
    /// déjà dessiné : la vidéo. Rien à dessiner en phase `Gone`.
    pub fn draw(&mut self, f: &Frame, view: [i32; 4]) {
        unsafe {
            let kept = Kept::take(&self.gl, self.array.is_some());
            self.paint(f, view);
            kept.give_back(&self.gl, self.array);
        }
        if f.fade <= 0.0 {
            let old = std::mem::take(&mut self.snapshot);
            self.drop_texture(old);
        }
        self.before = Some(*f);
    }

    unsafe fn paint(&self, f: &Frame, view: [Int; 4]) {
        let gl = &self.gl;
        let shader = match f.program {
            Program::Live => self.live.as_ref().unwrap_or(&self.pictures),
            Program::Pictures => &self.pictures,
        };
        let set = &self.sets[f.program as usize];
        let mut n = f.n;
        n[30] = set[Slot::Plaster as usize].width.max(1) as f32;
        unsafe {
            if let Some((bind, a)) = self.array {
                bind(a);
            }
            gl.Viewport(view[0], view[1], view[2], view[3]);
            for c in [DEPTH_TEST, SCISSOR_TEST, CULL_FACE] {
                gl.Disable(c);
            }
            gl.BindBuffer(ARRAY_BUFFER, self.corner);
            gl.EnableVertexAttribArray(0);
            gl.VertexAttribPointer(0, 2, FLOAT, 0, 0, std::ptr::null());
            gl.UseProgram(shader.program);
            gl.Uniform4fv(shader.inputs, 8, n.as_ptr());
            gl.BlendEquation(0x8006);
            // Les textures de l'app liées aux mêmes unités sont rendues à la fin.
            let mut bound = [0; SLOTS];
            for (i, b) in bound.iter_mut().enumerate() {
                gl.ActiveTexture(TEXTURE0 + i as Enum);
                gl.GetIntegerv(0x8069, b);
                let t = if i == 0 { self.picture } else { set[i] };
                gl.BindTexture(TEXTURE_2D, if t.name == 0 { self.black.name } else { t.name });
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
                gl.UseProgram(self.veil.program);
                gl.Uniform1f(self.veil.alpha, f.fade * f.cover);
                gl.Enable(BLEND);
                gl.BlendFuncSeparate(0x0302, 0x0303, 0, 1);
                gl.DrawArrays(4, 0, 3);
            }
            for (i, b) in bound.iter().enumerate() {
                gl.ActiveTexture(TEXTURE0 + i as Enum);
                gl.BindTexture(TEXTURE_2D, *b as Name);
            }
        }
    }
}

impl Drop for Engine {
    /// Le contexte doit être courant. S'il est déjà perdu, `std::mem::forget`.
    fn drop(&mut self) {
        for t in self.sets.iter().flatten().chain([&self.black, &self.picture, &self.snapshot]) {
            self.drop_texture(*t);
        }
        unsafe {
            self.gl.DeleteBuffers(1, &self.corner);
            for p in self.live.iter().chain([&self.pictures, &self.veil]) {
                self.gl.DeleteProgram(p.program);
            }
        }
    }
}

unsafe fn link(gl: &Gl, vertex: &str, fragment: &str) -> Result<Shader, String> {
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
        for (i, name) in NAMES.iter().enumerate() {
            let at = gl.GetUniformLocation(p, name.as_ptr());
            if at >= 0 {
                gl.Uniform1i(at, i as Int);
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
