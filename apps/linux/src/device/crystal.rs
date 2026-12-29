//! Les écrans de la 0.90 dans une fenêtre SDL : les événements deviennent des gestes, l'interface une texture dont seuls les
//! cadres changés repartent à la carte graphique, et le bloc se dessine entre la vidéo et elle, dans le contexte OpenGL de
//! SDL. Une carte qui ne sait pas dessiner le bloc vivant le montre en images ; sans OpenGL, l'app pose des images fixes.

use std::ffi::{CStr, c_int, c_void};
use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

use kybernow_block::gl::{Engine, Look, View};
use kybernow_rules::block::{Frame, Phase, Program};
use kybernow_ui::appli::{Event, Key};
use kybernow_ui::cristal::{Screen as Surface, Window, load_picture, version_of};
use kybernow_ui::images;
use kybernow_ui::vues::{Bar, SHEET, set_window_bar};

use super::sdl;
use crate::app::{Action, App, Layout, Nav, SessionId, SessionUi};
use crate::crystal::Crystal;

/// La souris que SDL tire d'un écran tactile (`SDL_TOUCH_MOUSEID`).
const TOUCH: u32 = u32::MAX;

/// Une texture du bloc, décodée.
type Texture = (String, u32, u32, Vec<u8>);

/// Les textures décodées sur un autre fil, dès le lancement : le bloc les trouve prêtes à l'accueil.
fn decoded() -> &'static std::sync::Mutex<Receiver<Texture>> {
    static R: OnceLock<std::sync::Mutex<Receiver<Texture>>> = OnceLock::new();
    R.get_or_init(|| std::sync::Mutex::new(channel().1))
}

/// À appeler une fois au démarrage. `small` : un appareil modeste, textures de 480 points.
pub fn prepare(small: bool) {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        // Les dernières images des ordinateurs sont données par `Crystal` ; ici, les jaquettes, lues dans leur fichier.
        images::install(|n| {
            let b = std::fs::read(n).ok()?;
            if n.ends_with(".png") { crate::ui::canvas::decode_png(&b) } else { crate::ui::canvas::decode_jpeg(&b) }
        });
        let (tx, rx) = channel();
        *decoded().lock().unwrap() = rx;
        std::thread::spawn(move || {
            let d = if small { 480 } else { 960 };
            for n in ["carte-x", "carte-y", "g-cle", "d-cle", "lumiere", "facettes"].map(|n| format!("plongee/textures/{d}/{n}")) {
                if let Some((w, h, px)) = images::texture(&n).and_then(images::straight) {
                    let _ = tx.send((n, w, h, px));
                }
            }
        });
    });
}

/// Le bloc et ce qu'il garde d'une image à l'autre.
struct Slab {
    engine: Engine,
    view: View,
    /// L'image derrière lui : son nom et sa version.
    picture: Option<(String, u64)>,
    warm: bool,
}

pub struct Front {
    pub crystal: Crystal,
    pub win: Window,
    /// L'écran montre quelque chose : l'app lui donne ses gestes et son dessin.
    pub on: bool,
    begun: Instant,
    tex: *mut sdl::SDL_Texture,
    tex_size: (u32, u32),
    slab: Option<Slab>,
    /// OpenGL refusé : des images fixes.
    broken: bool,
    small: bool,
    frame: Option<Frame>,
    look: Option<Look>,
    k: f32,
    /// Le doigt posé : où, et s'il a glissé.
    touch: Option<((f32, f32), bool)>,
    cost: Cost,
}

/// Ce que coûte le dessin, pour le journal (`KYBERNOW_MESURE=1`).
#[derive(Default)]
struct Cost {
    on: bool,
    frames: u32,
    total: f64,
    worst: f64,
    last: Option<Instant>,
    gap: f64,
}

/// La taille en points et l'échelle : les maquettes grandissent tout ensemble.
fn scale(layout: Layout, out: (i32, i32), density: f32) -> ((f32, f32), f32) {
    let (w, h) = (out.0.max(1) as f32, out.1.max(1) as f32);
    let k = match layout {
        Layout::Desktop => {
            let d = density.max(1.0);
            d * (w / d / 1280.0).min(h / d / 800.0).clamp(0.8, 1.6)
        }
        Layout::Handheld => (w / 1728.0).min(h / 1080.0),
        Layout::Tv => (w / 1920.0).min(h / 1080.0),
    };
    ((w / k, h / k), k)
}

impl Front {
    pub fn new(app: &App, out: (i32, i32), density: f32) -> Front {
        let small = app.machine.pi.is_some();
        prepare(small);
        let (size, k) = scale(app.layout, out, density);
        let mut crystal = Crystal::new(app, size, 0.0);
        crystal.ui.resize(size, k);
        // Un Raspberry Pi d'avant le 4 : le bloc en images, sans attendre qu'il peine.
        if app.machine.pi.as_ref().is_some_and(|p| p.generation < 4) {
            crystal.ui.block.set_pictures(true);
        }
        let win = Window::new(SHEET, Surface { w: out.0 as f32, h: out.1 as f32, k, reduced: app.reduce_motion });
        Front { crystal, win, on: false, begun: Instant::now(), tex: std::ptr::null_mut(), tex_size: (0, 0), slab: None, broken: false, small, frame: None, look: None, k, touch: None, cost: Cost { on: std::env::var_os("KYBERNOW_MESURE").is_some(), ..Cost::default() } }
    }

    fn now(&self) -> f64 {
        self.begun.elapsed().as_secs_f64() * 1000.0
    }

    /// La fenêtre et l'écran ont changé, ou l'app : l'interface suit. Rend ce que l'écran demande.
    pub fn follow(&mut self, app: &mut App, session: Option<SessionId>, out: (i32, i32), density: f32) -> Vec<Action> {
        let now = self.now();
        let (size, k) = scale(app.layout, out, density);
        self.k = k;
        set_window_bar(if app.layout != Layout::Desktop || app.fullscreen || app.is_os() { Bar::None } else { Bar::Buttons });
        self.win.resize(Surface { w: out.0 as f32, h: out.1 as f32, k, reduced: app.reduce_motion });
        self.crystal.ui.resize(size, k);
        let s = session.and_then(|id| app.session_by(id));
        self.crystal.sync(app, s, now);
        self.crystal.orders(app, session)
    }

    /// Un événement de la fenêtre. Vrai : il était pour l'écran.
    pub fn event(&mut self, ev: &sdl::SDL_Event, app: &mut App, session: Option<SessionId>, density: f32, actions: &mut Vec<Action>) -> bool {
        let now = self.now();
        let at = |x: i32, y: i32| (x as f32 * density, y as f32 * density);
        let e = match ev.kind() {
            sdl::SDL_MOUSEMOTION => {
                let (x, y, _, _, which) = ev.motion();
                let p = at(x, y);
                match self.touch.filter(|_| which == TOUCH) {
                    // Un doigt qui glisse fait défiler ce qui est dessous.
                    Some((q, slid)) => {
                        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
                        if !slid && dx.hypot(dy) < 12.0 * self.k {
                            return true;
                        }
                        self.touch = Some((p, true));
                        Event::Wheel { x: p.0, y: p.1, dx, dy }
                    }
                    None => Event::Move(p.0, p.1),
                }
            }
            sdl::SDL_WINDOWEVENT => {
                if ev.window().0 == sdl::SDL_WINDOWEVENT_LEAVE {
                    self.crystal.ui.event(Event::Leave, &mut self.win, now);
                }
                return false;
            }
            k @ (sdl::SDL_MOUSEBUTTONDOWN | sdl::SDL_MOUSEBUTTONUP) => {
                let (b, x, y, which) = ev.button();
                let p = at(x, y);
                let slid = self.touch.take().is_some_and(|t| t.1);
                if which == TOUCH && k == sdl::SDL_MOUSEBUTTONDOWN {
                    self.touch = Some((p, false));
                }
                // Un double clic sur la barre du haut agrandit la fenêtre.
                if b == 1 && k == sdl::SDL_MOUSEBUTTONDOWN && ev.u8(18) == 2 && app.layout == Layout::Desktop && p.1 < 40.0 * self.k && self.win.under(p.0, p.1) == kybernow_ui::cristal::NONE {
                    actions.push(Action::Maximize);
                    return true;
                }
                match (b, k == sdl::SDL_MOUSEBUTTONDOWN) {
                    (1, true) => Event::Down(p.0, p.1),
                    // Un doigt qui a glissé, ou qui se lève, ne survole plus rien.
                    (1, false) if slid => Event::Leave,
                    (1, false) => Event::Up(p.0, p.1),
                    (3, true) => Event::Second(p.0, p.1),
                    _ => return true,
                }
            }
            sdl::SDL_MOUSEWHEEL => {
                let (wx, wy) = ev.wheel();
                let Some((x, y)) = self.win.pointer() else { return true };
                let step = 60.0 * self.k;
                Event::Wheel { x, y, dx: wx * step, dy: -wy * step }
            }
            sdl::SDL_KEYDOWN | sdl::SDL_KEYUP => {
                let (sc, repeat, mods) = ev.key();
                let on = |m: u16| mods & m != 0;
                // Les raccourcis de l'app (Ctrl+Alt+Maj, F11) restent à elle.
                if on(sdl::KMOD_CTRL) && on(sdl::KMOD_ALT) || sc == sdl::SC_F11 {
                    return false;
                }
                if ev.kind() == sdl::SDL_KEYDOWN {
                    app.keyboard_used = true;
                }
                let key = match sc {
                    sdl::SC_UP => Key::Up,
                    sdl::SC_DOWN => Key::Down,
                    sdl::SC_LEFT => Key::Left,
                    sdl::SC_RIGHT => Key::Right,
                    sdl::SC_RETURN | sdl::SC_KP_ENTER => Key::Enter,
                    sdl::SC_ESCAPE | sdl::SC_AC_BACK => Key::Escape,
                    sdl::SC_BACKSPACE => Key::Back,
                    sdl::SC_TAB => Key::Tab,
                    sdl::SC_SPACE => Key::Space,
                    _ => {
                        // Une lettre avec Ctrl : la recherche (Ctrl K), dans la disposition du clavier.
                        let c = unsafe { sdl::SDL_GetKeyFromScancode(sc) };
                        match u32::try_from(c).ok().and_then(char::from_u32).filter(|c| on(sdl::KMOD_CTRL) && c.is_ascii_alphanumeric()) {
                            Some(c) => Key::Char(c),
                            None => return true,
                        }
                    }
                };
                if ev.kind() == sdl::SDL_KEYUP { Event::KeyUp(key) } else { Event::Key { key, ctrl: on(sdl::KMOD_CTRL), shift: on(sdl::KMOD_SHIFT), repeat } }
            }
            sdl::SDL_TEXTINPUT => Event::Text(ev.text()),
            _ => return false,
        };
        self.crystal.ui.event(e, &mut self.win, now);
        actions.extend(self.crystal.orders(app, session));
        true
    }

    pub fn nav(&mut self, app: &mut App, n: Nav, session: Option<SessionId>) -> Vec<Action> {
        let now = self.now();
        let mut acts = self.crystal.nav(app, n, &mut self.win, now);
        acts.extend(self.crystal.orders(app, session));
        acts
    }

    /// A relâché : un titre tenu devient un favori, sinon il s'ouvre.
    pub fn released(&mut self, app: &mut App, session: Option<SessionId>) -> Vec<Action> {
        let now = self.now();
        self.crystal.ui.event(Event::KeyUp(Key::Enter), &mut self.win, now);
        self.crystal.orders(app, session)
    }

    /// Combien de temps attendre avant l'image suivante, en millisecondes.
    pub fn wait(&self) -> c_int {
        if !self.on {
            return c_int::MAX;
        }
        if self.moving() { 1 } else { self.crystal.ui.next().clamp(1.0, 1000.0) as c_int }
    }

    fn moving(&self) -> bool {
        self.win.moving() || self.frame.is_none_or(|f| f.moving)
    }

    /// Dessine l'interface si elle a changé, et avance le bloc. Vrai : la fenêtre doit être présentée.
    pub fn paint(&mut self, renderer: *mut sdl::SDL_Renderer, premul: c_int) -> bool {
        let begun = Instant::now();
        let now = self.now();
        let cuts = self.crystal.ui.frame(&mut self.win, now);
        let (w, h) = (self.win.surface.pix.width(), self.win.surface.pix.height());
        unsafe {
            let mut whole = false;
            if self.tex.is_null() || self.tex_size != (w, h) {
                if !self.tex.is_null() {
                    sdl::SDL_DestroyTexture(self.tex);
                }
                self.tex = sdl::SDL_CreateTexture(renderer, sdl::SDL_PIXELFORMAT_ABGR8888, sdl::SDL_TEXTUREACCESS_STREAMING, w as c_int, h as c_int);
                if self.tex.is_null() {
                    log::error!("accueil : texture {w} × {h} impossible ({})", sdl::error());
                    return false;
                }
                sdl::SDL_SetTextureBlendMode(self.tex, premul);
                self.tex_size = (w, h);
                whole = true;
            }
            let data = self.win.surface.pix.data();
            if whole {
                sdl::SDL_UpdateTexture(self.tex, std::ptr::null(), data.as_ptr().cast(), (w * 4) as c_int);
            } else {
                for f in &cuts {
                    let r = sdl::SDL_Rect { x: f.x0, y: f.y0, w: f.w(), h: f.h() };
                    if r.w <= 0 || r.h <= 0 {
                        continue;
                    }
                    let from = (f.y0 as usize * w as usize + f.x0 as usize) * 4;
                    sdl::SDL_UpdateTexture(self.tex, &r, data[from..].as_ptr().cast(), (w * 4) as c_int);
                }
            }
        }
        let was = self.frame;
        self.advance(renderer, now);
        let changed = !cuts.is_empty() || self.frame.is_some_and(|f| f.moving) || was.map(|f| (f.phase, f.n)) != self.frame.map(|f| (f.phase, f.n));
        self.measure(begun, changed);
        changed
    }

    fn measure(&mut self, begun: Instant, changed: bool) {
        let c = &mut self.cost;
        if !c.on || !changed {
            c.last = None;
            return;
        }
        let ms = begun.elapsed().as_secs_f64() * 1000.0;
        c.frames += 1;
        c.total += ms;
        c.worst = c.worst.max(ms);
        if let Some(l) = c.last {
            c.gap = c.gap.max(l.elapsed().as_secs_f64() * 1000.0);
        }
        c.last = Some(Instant::now());
        if c.frames == 60 {
            log::info!("accueil : 60 images, {:.1} ms en moyenne, {:.1} au plus, {:.1} entre deux au plus", c.total / 60.0, c.worst, c.gap);
            *c = Cost { on: true, last: c.last, ..Cost::default() };
        }
    }

    /// Le bloc : son image, ses textures, l'heure.
    fn advance(&mut self, renderer: *mut sdl::SDL_Renderer, now: f64) {
        let ui = &mut self.crystal.ui;
        if self.slab.is_none() && !self.broken {
            unsafe { sdl::SDL_RenderFlush(renderer) };
            let find = |n: &CStr| -> *const c_void { unsafe { sdl::SDL_GL_GetProcAddress(n.as_ptr()) } };
            match unsafe { Engine::new(find) } {
                Ok(engine) => {
                    log::info!("bloc : {}{}", engine.version(), if engine.live() { "" } else { ", en images" });
                    if !engine.live() {
                        ui.block.set_pictures(true);
                    }
                    let view = View::new(&engine);
                    self.slab = Some(Slab { engine, view, picture: None, warm: false });
                }
                Err(e) => {
                    log::warn!("bloc : {e} ; images fixes");
                    self.broken = true;
                    ui.block.set_still(true);
                }
            }
        }
        let wanted = ui.backdrop.clone().map(|n| { let v = version_of(&n); (n, v) });
        let Some(s) = &mut self.slab else {
            let size = wanted.as_ref().and_then(|(n, _)| load_picture(n)).map(|p| (p.width() as f64, p.height() as f64));
            ui.block.set_picture(size);
            self.frame = Some(ui.block.tick(now));
            return;
        };
        let large = !self.small;
        unsafe {
            sdl::SDL_RenderFlush(renderer);
            // Les textures arrivent d'un autre fil ; ce qui manque encore à cet instant se lit ici.
            let missing = s.engine.missing_for(&ui.block, large);
            if !missing.is_empty() {
                for (n, w, h, px) in decoded().lock().unwrap().try_iter() {
                    let _ = s.engine.load(&n, w, h, &px);
                }
                if s.engine.missing_for(&ui.block, large).iter().any(|n| !n.contains("/textures/")) || self.begun.elapsed().as_millis() > 1500 {
                    for n in s.engine.missing_for(&ui.block, large) {
                        let loaded = images::texture(&n).and_then(images::straight).ok_or("absente".to_string()).and_then(|(w, h, px)| s.engine.load(&n, w, h, &px));
                        if let Err(e) = loaded {
                            log::warn!("bloc : {n} : {e} ; images fixes");
                            ui.block.set_still(true);
                            break;
                        }
                    }
                }
            }
            if !s.warm && s.engine.missing_for(&ui.block, large).is_empty() {
                s.warm = true;
                s.view.warm(&ui.block, large);
            }
            let fresh = (s.picture != wanted).then(|| wanted.as_ref().and_then(|(n, _)| load_picture(n)));
            if let Some(p) = &fresh {
                ui.block.set_picture(p.as_ref().map(|p| (p.width() as f64, p.height() as f64)));
            }
            s.view.judge(&mut ui.block);
            let f = ui.block.tick(now);
            if f.capture {
                s.view.capture();
            }
            if let Some(p) = fresh {
                if let Err(e) = s.view.set_picture(p.as_ref().map(|p| (p.width(), p.height(), p.data()))) {
                    log::warn!("bloc : image de l'ordinateur : {e}");
                }
                s.picture = wanted;
            }
            self.look = Some(Look::of(&ui.block, large));
            self.frame = Some(f);
        }
    }

    /// Pose le bloc puis l'interface sur ce qui est déjà dessiné (le noir, ou la vidéo).
    pub fn draw(&mut self, renderer: *mut sdl::SDL_Renderer, out: (i32, i32)) {
        let Some(f) = self.frame else { return };
        unsafe {
            match (&mut self.slab, self.look) {
                (Some(s), Some(look)) if f.program != Program::Still => {
                    sdl::SDL_RenderFlush(renderer);
                    s.view.draw(&f, look, [0, 0, out.0, out.1]);
                }
                _ if f.phase != Phase::Gone => {
                    let dark = self.crystal.ui.dark || self.crystal.ui.place != kybernow_ui::vues::Place::Desk;
                    let (r, g, b) = if dark { (5, 7, 10) } else { (242, 245, 246) };
                    sdl::SDL_SetRenderDrawBlendMode(renderer, sdl::SDL_BLENDMODE_BLEND);
                    sdl::SDL_SetRenderDrawColor(renderer, r, g, b, (f.cover * 255.0) as u8);
                    sdl::SDL_RenderFillRect(renderer, std::ptr::null());
                }
                _ => {}
            }
            if !self.tex.is_null() && f.phase != Phase::Gone {
                sdl::SDL_RenderCopy(renderer, self.tex, std::ptr::null(), std::ptr::null());
            }
        }
    }

    /// La session a l'écran : rien ne reste à dessiner, et la mémoire du bloc est rendue.
    pub fn rest(&mut self) {
        self.on = false;
        if let Some(s) = &mut self.slab {
            unsafe { s.view.rest() };
            s.picture = None;
        }
    }

    /// La carte graphique a tout perdu : textures et moteur sont à refaire.
    pub fn lost(&mut self) {
        if let Some(s) = self.slab.take() {
            s.engine.lose();
        }
        (self.tex, self.tex_size, self.frame, self.look) = (std::ptr::null_mut(), (0, 0), None, None);
        self.win.reset();
    }

    pub fn destroy(&mut self) {
        self.slab = None;
        if !self.tex.is_null() {
            unsafe { sdl::SDL_DestroyTexture(self.tex) };
            self.tex = std::ptr::null_mut();
        }
    }

    /// Les zones de la barre du haut qui ne déplacent pas la fenêtre, en pixels de la sortie.
    pub fn holes(&self) -> Vec<(f32, f32, f32, f32)> {
        self.win.all(".fen button", 0).into_iter().filter_map(|n| self.win.rect(n)).map(|r| (r[0] * self.k, r[1] * self.k, r[2] * self.k, r[3] * self.k)).collect()
    }

    pub fn scale(&self) -> f32 {
        self.k
    }

    /// Une session que l'écran montre encore : il s'efface, l'image est dessous.
    pub fn shows(&self, app: &App, s: Option<&SessionUi>) -> bool {
        crate::crystal::owns(app, s) || s.is_some_and(|s| s.console.is_none() && self.on && !self.crystal.gone())
    }
}
