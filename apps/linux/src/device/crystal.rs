//! Les écrans de la 0.90 dans une fenêtre SDL : les événements deviennent des gestes, et `kybernow_ui::ecran` dessine
//! l'interface et le bloc avec les fonctions que cette app lui prête.

use std::collections::HashSet;
use std::ffi::{CStr, c_int, c_void};
use std::time::{Duration, Instant};

use kybernow_ui::appli::bloc::fit;
use kybernow_ui::appli::bloc::fit;
use kybernow_ui::appli::{Event, Key};
use kybernow_rules::block::Rect;
use kybernow_ui::cristal::{Screen as Surface, Window};
use kybernow_ui::ecran::{self, Sheet};
use kybernow_ui::images;
use kybernow_ui::vues::{Bar, SHEET, set_contrast, set_window_bar};

use super::sdl;
use crate::app::{Action, App, Layout, Nav, SessionId, SessionUi};
use crate::crystal::Crystal;

/// La souris que SDL tire d'un écran tactile (`SDL_TOUCH_MOUSEID`).
const TOUCH: u32 = u32::MAX;

/// Le rendu d'une fenêtre et son mélange prémultiplié.
struct Card(*mut sdl::SDL_Renderer, c_int);

impl ecran::Card for Card {
    fn flush(&self) {
        unsafe { sdl::SDL_RenderFlush(self.0) };
    }
    fn find(&self, name: &CStr) -> *const c_void {
        unsafe { sdl::SDL_GL_GetProcAddress(name.as_ptr()) }
    }
    fn texture(&self, w: u32, h: u32) -> *mut c_void {
        unsafe {
            let t = sdl::SDL_CreateTexture(self.0, sdl::SDL_PIXELFORMAT_ABGR8888, sdl::SDL_TEXTUREACCESS_STREAMING, w as c_int, h as c_int);
            if !t.is_null() {
                sdl::SDL_SetTextureBlendMode(t, self.1);
            }
            t.cast()
        }
    }
    fn destroy(&self, texture: *mut c_void) {
        unsafe { sdl::SDL_DestroyTexture(texture.cast()) };
    }
    fn update(&self, texture: *mut c_void, r: [i32; 4], pixels: *const u8, pitch: usize) {
        let r = sdl::SDL_Rect { x: r[0], y: r[1], w: r[2], h: r[3] };
        unsafe { sdl::SDL_UpdateTexture(texture.cast(), &r, pixels.cast(), pitch as c_int) };
    }
    fn copy(&self, texture: *mut c_void, opacity: f32, down: f32) {
        unsafe {
            // Couleurs déjà multipliées par leur opacité : les deux baissent ensemble.
            let a = (opacity.clamp(0.0, 1.0) * 255.0) as u8;
            sdl::SDL_SetTextureColorMod(texture.cast(), a, a, a);
            sdl::SDL_SetTextureAlphaMod(texture.cast(), a);
            if down == 0.0 {
                sdl::SDL_RenderCopy(self.0, texture.cast(), std::ptr::null(), std::ptr::null());
            } else {
                let mut r = sdl::SDL_Rect { x: 0, y: 0, w: 0, h: 0 };
                sdl::SDL_GetRendererOutputSize(self.0, &mut r.w, &mut r.h);
                r.y = (down * r.h as f32).round() as c_int;
                sdl::SDL_RenderCopy(self.0, texture.cast(), std::ptr::null(), &r);
            }
        }
    }
    fn fill(&self, [r, g, b, a]: [u8; 4]) {
        unsafe {
            sdl::SDL_SetRenderDrawBlendMode(self.0, sdl::SDL_BLENDMODE_BLEND);
            sdl::SDL_SetRenderDrawColor(self.0, r, g, b, a);
            sdl::SDL_RenderFillRect(self.0, std::ptr::null());
        }
    }
    fn say(&self, warn: bool, text: &str) {
        if warn { log::warn!("{text} ({})", sdl::error()) } else { log::info!("{text}") }
    }
}

/// À appeler une fois au démarrage : les textures du bloc se décodent pendant le lancement.
pub fn prepare(small: bool) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // Les dernières images des ordinateurs sont données par `Crystal` ; ici, les jaquettes, lues dans leur fichier.
        images::install(|n| {
            let b = std::fs::read(n).ok()?;
            if n.ends_with(".png") { crate::ui::canvas::decode_png(&b) } else { crate::ui::canvas::decode_jpeg(&b) }
        });
        ecran::prepare(small);
    });
}

pub struct Front {
    pub crystal: Crystal,
    sheet: Sheet,
    /// L'écran montre quelque chose : l'app lui donne ses gestes et son dessin.
    pub on: bool,
    k: f32,
    /// Le doigt posé : où, et s'il a glissé.
    touch: Option<((f32, f32), bool)>,
    /// En session. Ce qui se dessine est à refaire ; quand l'app a été relue ; le clic commencé ici y finit ; les touches
    /// enfoncées ici ne se relâchent pas chez l'ordinateur ; le pointeur en part de l'avis d'inactivité.
    stale: bool,
    read: Instant,
    grabbed: bool,
    keys: HashSet<c_int>,
    from: Option<(f32, f32)>,
    /// Dernier geste compté comme une présence.
    stayed: Option<Instant>,
}

/// Tout fermé, l'app se relit à ce rythme quand rien n'a changé : le temps qui passe, un curseur lâché.
const READS: Duration = Duration::from_millis(250);
/// Un geste sur les commandes vaut une présence, une fois par ce temps.
const STAYS: Duration = Duration::from_secs(2);

/// La taille en points et l'échelle de cette fenêtre.
fn scale(layout: Layout, out: (i32, i32), density: f32, text: f32) -> ((f32, f32), f32) {
    fit(crate::crystal::place(layout), out, density, text)
}

impl Front {
    pub fn new(app: &App, out: (i32, i32), density: f32) -> Front {
        // Un Raspberry Pi : les dessins ne se redessinent pas sans cesse.
        let small = app.machine.pi.is_some();
        prepare(small);
        let (size, k) = scale(app.layout, out, density, app.desk_text);
        let mut crystal = Crystal::new(app, size, 0.0);
        crystal.ui.small = small;
        crystal.ui.resize(size, k);
        // Un Raspberry Pi d'avant le 4 : le bloc en images, sans attendre qu'il peine.
        if app.machine.pi.as_ref().is_some_and(|p| p.generation < 4) {
            crystal.ui.block.set_pictures(true);
        }
        let win = Window::new(SHEET, Surface { w: out.0 as f32, h: out.1 as f32, k, reduced: app.reduce_motion });
        Front { crystal, sheet: Sheet::new(win, small), on: false, k, touch: None, stale: true, read: Instant::now(), grabbed: false, keys: HashSet::new(), from: None, stayed: None }
    }

    /// La fenêtre et l'écran ont changé, ou l'app : l'interface suit. Rend ce que l'écran demande.
    pub fn follow(&mut self, app: &mut App, session: Option<SessionId>, out: (i32, i32), density: f32) -> Vec<Action> {
        let now = self.sheet.now();
        let grand = self.crystal.ui.on_pads();
        self.measure(app, out, density);
        set_contrast(app.desk_contrast);
        set_window_bar(if app.layout != Layout::Desktop || app.fullscreen || app.is_os() { Bar::None } else { Bar::Buttons });
        let k = self.k;
        let s = session.and_then(|id| app.session_by(id));
        // La plongée finit là où la vidéo se pose, bandes noires comprises.
        let stage = s.and_then(|s| s.picture_size).map(|size| {
            let r = super::video::fit(size, out);
            Rect { x: r.x as f64 / k as f64, y: r.y as f64 / k as f64, width: r.w as f64 / k as f64, height: r.h as f64 / k as f64 }
        });
        if s.is_some() {
            self.crystal.ui.block.set_stage(stage);
        }
        self.crystal.sync(app, s, now);
        if self.crystal.ui.on_pads() != grand { self.measure(app, out, density) }
        // Tout fermé, rien ne se dessine, mais l'heure passe : la barre qui s'ouvre au bord, un avis à venir.
        if self.in_session() { self.crystal.ui.tick(now); }
        (self.stale, self.read) = (true, Instant::now());
        self.crystal.orders(app, session)
    }

    /// La taille de la page dans la fenêtre. Les manettes ont le dessin de la télé, même au bureau.
    fn measure(&mut self, app: &App, out: (i32, i32), density: f32) {
        let layout = if self.crystal.ui.on_pads() { Layout::Tv } else { app.layout };
        let (size, k) = scale(layout, out, density, app.desk_text);
        self.k = k;
        self.sheet.win.resize(Surface { w: out.0 as f32, h: out.1 as f32, k, reduced: app.reduce_motion });
        self.crystal.ui.resize(size, k);
    }

    /// La session a l'image, et cet écran ne garde que ses commandes.
    pub fn in_session(&self) -> bool {
        self.crystal.gone()
    }
    /// Quelque chose à relire ou à avancer : l'app a changé, une heure est arrivée. Sinon la vidéo passe sans rien attendre.
    pub fn due(&self, dirty: bool) -> bool {
        !self.in_session() || dirty || self.stale || self.read.elapsed() >= READS || self.crystal.ui.next() <= self.read.elapsed().as_secs_f64() * 1000.0
    }
    pub fn board(&mut self) -> Option<&mut kybernow_ui::appli::session::Board> {
        self.stale = true;
        self.crystal.ui.board.as_mut()
    }
    /// Ce point de l'image est à une commande.
    pub fn takes(&self, x: f32, y: f32) -> bool {
        self.in_session() && self.crystal.ui.owns(&self.sheet.win, x, y)
    }
    /// Quelque chose est posé sur l'image.
    pub fn posed(&self) -> bool {
        self.crystal.ui.shown()
    }
    /// Les touches et le pointeur sont à l'écran, pas à l'ordinateur.
    pub fn holds(&self) -> bool {
        self.crystal.ui.holds_input()
    }

    /// Ce qu'un mouvement du pointeur peut changer, tout fermé : l'élément survolé, le repère du bord, le bouton flottant.
    fn sight(&self) -> (kybernow_ui::cristal::Id, bool, Option<(kybernow_ui::vues::session::ButtonLook, (f32, f32))>) {
        let v = self.crystal.ui.board.as_ref().map(|b| &b.view);
        (self.sheet.win.hovered(), v.is_some_and(|v| v.edge), v.map(|v| (v.button, v.button_at)))
    }

    /// Un geste sur les commandes : l'ordinateur ne le voit pas, la personne est pourtant là.
    fn stay(&mut self, session: Option<SessionId>, actions: &mut Vec<Action>) {
        if let Some(id) = session.filter(|_| self.stayed.is_none_or(|t| t.elapsed() >= STAYS)) {
            self.stayed = Some(Instant::now());
            actions.push(Action::Stay(id));
        }
    }

    /// Un événement pendant la session. Vrai : il était pour les commandes ; sinon il va à l'ordinateur, comme sans elles.
    fn over_image(&mut self, ev: &sdl::SDL_Event, app: &mut App, session: Option<SessionId>, density: f32, relative: bool, actions: &mut Vec<Action>) -> bool {
        let kind = ev.kind();
        let holds = self.holds();
        let at = |x: i32, y: i32| (x as f32 * density, y as f32 * density);
        let now = self.sheet.now();
        match kind {
            sdl::SDL_MOUSEMOTION => {
                // Souris prise par un jeu : elle n'a pas de place à l'écran.
                if relative && !holds { return false }
                let (x, y, ..) = ev.motion();
                let p = at(x, y);
                // Une fenêtre de l'ordinateur glissée vers le haut n'ouvre pas la barre.
                if !holds && !self.grabbed && sdl::mouse_held() {
                    self.crystal.ui.event(Event::Leave, &mut self.sheet.win, now);
                    return false;
                }
                // « Vous êtes toujours là ? » : un vrai geste répond, pas un tremblement.
                let asked = self.crystal.ui.board.as_ref().and_then(|b| b.view.modal.as_ref()).is_some_and(|m| matches!(m.0, kybernow_ui::vues::session::Modal::Still(_)));
                match self.from.filter(|_| asked) {
                    Some(q) if (q.0 - p.0).hypot(q.1 - p.1) > 6.0 * self.k => { self.from = None; self.stay(session, actions) }
                    Some(_) => {}
                    None => self.from = asked.then_some(p),
                }
                if self.touch.is_some() && holds { return self.event_here(ev, app, session, density, actions) }
                let before = self.sight();
                self.crystal.ui.event(Event::Move(p.0, p.1), &mut self.sheet.win, now);
                // Un pointeur qui passe ne remet rien en page, tant que rien ne change sous lui.
                self.stale |= holds || self.grabbed || before != self.sight();
                actions.extend(self.crystal.orders(app, session));
                holds || self.grabbed || self.crystal.ui.owns(&self.sheet.win, p.0, p.1)
            }
            sdl::SDL_WINDOWEVENT => {
                if ev.window().0 == sdl::SDL_WINDOWEVENT_LEAVE {
                    self.crystal.ui.event(Event::Leave, &mut self.sheet.win, now);
                    self.stale = true;
                }
                false
            }
            sdl::SDL_MOUSEBUTTONDOWN => {
                if relative && !holds { return false }
                let (_, x, y, _) = ev.button();
                let p = at(x, y);
                if !self.crystal.ui.owns(&self.sheet.win, p.0, p.1) {
                    if let Some(b) = &mut self.crystal.ui.board { b.passed() }
                    return false;
                }
                self.grabbed = true;
                self.stay(session, actions);
                self.event_here(ev, app, session, density, actions)
            }
            sdl::SDL_MOUSEBUTTONUP => std::mem::take(&mut self.grabbed) && self.event_here(ev, app, session, density, actions),
            sdl::SDL_MOUSEWHEEL => holds && self.event_here(ev, app, session, density, actions),
            sdl::SDL_KEYDOWN => {
                if !holds { return false }
                let taken = self.event_here(ev, app, session, density, actions);
                if taken {
                    self.keys.insert(ev.key().0);
                    self.stay(session, actions);
                }
                taken
            }
            // Fermer d'une touche ne la relâche pas chez l'ordinateur, qui ne l'a jamais vue.
            sdl::SDL_KEYUP => self.keys.remove(&ev.key().0) || holds && self.event_here(ev, app, session, density, actions),
            sdl::SDL_TEXTINPUT => holds,
            _ => false,
        }
    }

    /// Un événement de la fenêtre. Vrai : il était pour l'écran.
    pub fn event(&mut self, ev: &sdl::SDL_Event, app: &mut App, session: Option<SessionId>, density: f32, actions: &mut Vec<Action>) -> bool {
        if self.in_session() {
            let relative = session.and_then(|id| app.session_by(id)).is_some_and(|s| s.relative);
            return self.over_image(ev, app, session, density, relative, actions);
        }
        self.event_here(ev, app, session, density, actions)
    }

    fn event_here(&mut self, ev: &sdl::SDL_Event, app: &mut App, session: Option<SessionId>, density: f32, actions: &mut Vec<Action>) -> bool {
        self.stale = true;
        let now = self.sheet.now();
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
                    self.crystal.ui.event(Event::Leave, &mut self.sheet.win, now);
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
                if session.is_none() && b == 1 && k == sdl::SDL_MOUSEBUTTONDOWN && ev.u8(18) == 2 && app.layout == Layout::Desktop && p.1 < 40.0 * self.k && self.sheet.win.under(p.0, p.1) == kybernow_ui::cristal::NONE {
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
                let Some((x, y)) = self.sheet.win.pointer() else { return true };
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
                        // Ctrl V : ce qui est copié va dans le champ.
                        if c == 'v' as i32 && on(sdl::KMOD_CTRL) && ev.kind() == sdl::SDL_KEYDOWN {
                            if let Some(t) = sdl::clipboard() {
                                self.crystal.ui.event(Event::Text(t.trim().to_string()), &mut self.sheet.win, now);
                                actions.extend(self.crystal.orders(app, session));
                            }
                            return true;
                        }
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
        self.crystal.ui.event(e, &mut self.sheet.win, now);
        actions.extend(self.crystal.orders(app, session));
        true
    }

    pub fn nav(&mut self, app: &mut App, n: Nav, session: Option<SessionId>) -> Vec<Action> {
        let now = self.sheet.now();
        self.stale = true;
        let mut acts = self.crystal.nav(app, n, &mut self.sheet.win, now);
        if self.in_session() { self.stay(session, &mut acts) }
        acts.extend(self.crystal.orders(app, session));
        acts
    }

    /// A relâché : un titre tenu devient un favori, sinon il s'ouvre.
    pub fn released(&mut self, app: &mut App, session: Option<SessionId>) -> Vec<Action> {
        let now = self.sheet.now();
        self.crystal.ui.event(Event::KeyUp(Key::Enter), &mut self.sheet.win, now);
        self.crystal.orders(app, session)
    }

    /// Combien de temps attendre avant l'image suivante, en millisecondes.
    pub fn wait(&self) -> c_int {
        // Tout fermé : la barre qui s'ouvre au bord, un avis à venir.
        if !self.on {
            return if self.in_session() { self.crystal.ui.next().clamp(1.0, 1000.0) as c_int } else { c_int::MAX };
        }
        if self.sheet.moving() { 1 } else { self.crystal.ui.next().clamp(1.0, 1000.0) as c_int }
    }

    /// Dessine ce qui a changé. Vrai : la fenêtre doit être présentée.
    pub fn paint(&mut self, renderer: *mut sdl::SDL_Renderer, premul: c_int) -> bool {
        // En session, l'écran ne se remet pas en page pour chaque image de la vidéo.
        if self.in_session() && !self.stale && !self.sheet.moving() && self.crystal.ui.next() > 0.0 { return false }
        self.stale = false;
        self.sheet.paint(&mut self.crystal.ui, &Card(renderer, premul))
    }

    /// Tout vient de se fermer : la page vide remplace la précédente.
    pub fn empty(&mut self, renderer: *mut sdl::SDL_Renderer, premul: c_int) {
        self.stale = true;
        self.paint(renderer, premul);
    }

    /// Pose le bloc puis l'interface sur ce qui est déjà dessiné (le noir, ou la vidéo).
    pub fn draw(&mut self, renderer: *mut sdl::SDL_Renderer, premul: c_int, out: (i32, i32)) {
        self.sheet.draw(&self.crystal.ui, &Card(renderer, premul), out);
    }

    /// La session a l'écran : rien ne reste à dessiner, et la mémoire du bloc est rendue.
    pub fn rest(&mut self) {
        self.on = false;
        self.sheet.rest();
    }

    /// La carte graphique a tout perdu : textures et moteur sont à refaire.
    pub fn lost(&mut self) {
        self.sheet.lost();
    }

    pub fn destroy(&mut self, renderer: *mut sdl::SDL_Renderer) {
        self.sheet.destroy(&Card(renderer, 0));
    }

    /// Les zones de la barre du haut qui ne déplacent pas la fenêtre, en pixels de la sortie.
    pub fn holes(&self) -> Vec<(f32, f32, f32, f32)> {
        self.sheet.win.all(".fen button", 0).into_iter().filter_map(|n| self.sheet.win.rect(n)).map(|r| (r[0] * self.k, r[1] * self.k, r[2] * self.k, r[3] * self.k)).collect()
    }

    pub fn scale(&self) -> f32 {
        self.k
    }

    /// Une session que l'écran montre encore : il s'efface, l'image est dessous.
    pub fn shows(&self, app: &App, s: Option<&SessionUi>) -> bool {
        crate::crystal::owns(app, s) || s.is_some() && if self.in_session() { self.posed() } else { self.on }
    }
}
