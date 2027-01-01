//! Les écrans de la 0.90 sur le téléviseur : télécommande, Magic Remote et manettes deviennent des gestes, et
//! `kybernow_ui::ecran` dessine l'interface et le bloc avec les fonctions que cette app lui prête. La fenêtre est
//! transparente là où rien n'est dessiné : l'image du décodeur est dans le plan du dessous.

use std::collections::HashSet;
use std::ffi::{CStr, c_int, c_void};
use std::time::{Duration, Instant};

use kybernow_ui::appli::{Event, Key};
use kybernow_ui::cristal::{Screen as Surface, Window};
use kybernow_ui::ecran::{self, Sheet};
use kybernow_ui::images;
use kybernow_ui::vues::{Bar, SHEET, set_window_bar};

use super::{UI_H, UI_W, sdl};
use crate::app::{Action, App, Nav, Screen};
use crate::crystal::Crystal;

/// Le rendu de la fenêtre et son mélange prémultiplié.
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
            if !t.is_null() && sdl::SDL_SetTextureBlendMode(t, self.1) != 0 {
                sdl::SDL_SetTextureBlendMode(t, sdl::SDL_BLENDMODE_BLEND);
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
                (r.w, r.h) = (UI_W, UI_H);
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
            sdl::SDL_SetRenderDrawBlendMode(self.0, sdl::SDL_BLENDMODE_NONE);
        }
    }
    fn say(&self, warn: bool, text: &str) {
        if warn { log::warn!("{text} ({})", sdl::error()) } else { log::info!("{text}") }
    }
}

pub struct Front {
    pub crystal: Crystal,
    sheet: Sheet,
    card: Card,
    /// La taille de ce que la carte dessine, en pixels.
    out: (i32, i32),
    /// L'écran montre quelque chose : l'app lui donne ses gestes et son dessin.
    pub on: bool,
    /// En session. Ce qui se dessine est à refaire ; quand l'app a été relue ; le clic commencé ici y finit ; les touches
    /// enfoncées ici ne se relâchent pas chez l'ordinateur, qui ne les a jamais vues.
    stale: bool,
    read: Instant,
    grabbed: bool,
    keys: HashSet<c_int>,
}

/// En session, l'app se relit à ce rythme tant que quelque chose est posé sur l'image : une durée, un décompte.
const READS: Duration = Duration::from_millis(250);

impl Front {
    pub fn new(app: &App, renderer: *mut sdl::SDL_Renderer) -> Front {
        // Les dernières images des ordinateurs sont données par `Crystal` ; ici, les jaquettes, lues dans leur fichier.
        images::install_reader(kybernow_ui::cristal::Reader { read: |n| std::fs::read(n).ok(), decode: crate::ui::canvas::decode_picture });
        set_window_bar(Bar::None);
        let mut out = (UI_W, UI_H);
        // Le mélange de couleurs déjà multipliées par leur opacité : la fenêtre garde la bonne transparence, la vidéo est
        // dans le plan du dessous.
        let premul = unsafe {
            if sdl::SDL_GetRendererOutputSize(renderer, &mut out.0, &mut out.1) != 0 || out.0 < 1 || out.1 < 1 {
                out = (UI_W, UI_H);
            }
            sdl::SDL_ComposeCustomBlendMode(2, 6, 1, 2, 6, 1)
        };
        let size = (UI_W as f32, UI_H as f32);
        // Dessinée en 1080p et agrandie par la carte au besoin : une télé n'a pas le processeur d'un ordinateur.
        let win = Window::new(SHEET, Surface { w: size.0, h: size.1, k: 1.0, reduced: false });
        Front { crystal: Crystal::new(app, size, 0.0), sheet: Sheet::new(win, true), card: Card(renderer, premul), out, on: false, stale: true, read: Instant::now(), grabbed: false, keys: HashSet::new() }
    }

    /// L'app a pu changer (`changed`), ou l'heure est venue : l'interface suit. Rend ce que l'écran demande.
    pub fn follow(&mut self, app: &mut App, changed: bool) -> Vec<Action> {
        let now = self.sheet.now();
        self.crystal.sync(app, now, changed);
        // Tout fermé, rien ne se dessine, mais l'heure passe : un avis à venir, une coupure qui dure.
        if self.in_session() {
            self.crystal.ui.tick(now);
        }
        (self.stale, self.read) = (true, Instant::now());
        self.crystal.orders(app)
    }

    /// La session a l'image, et cet écran ne garde que ses commandes.
    pub fn in_session(&self) -> bool {
        self.crystal.gone()
    }

    /// En session : quelque chose à relire ou à avancer. Tout fermé, seulement si l'app a changé ou si une heure est arrivée.
    pub fn due(&self, changed: bool) -> bool {
        let passed = self.read.elapsed();
        changed || self.stale || (self.on || self.crystal.live.waits()) && passed >= READS || self.crystal.ui.next() <= passed.as_secs_f64() * 1000.0
    }

    pub fn sounds(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.crystal.sounds)
    }

    /// Une des quatre touches qui ouvrent et ferment le menu, enfoncée ou relâchée.
    pub fn combo(&mut self, which: u8, down: bool) {
        let Some(i) = [9, 10, 6, 4].iter().position(|b| *b == which) else { return };
        if let Some(b) = self.crystal.ui.board.as_mut() {
            b.combo(i, down);
            self.stale |= self.on;
        }
    }

    /// Tout fermé, un clic sur la réponse d'un avis : il n'est pas pour l'ordinateur.
    pub fn takes(&self, x: i32, y: i32) -> bool {
        self.on && self.in_session() && self.crystal.ui.owns(&self.sheet.win, x as f32, y as f32)
    }
    /// Un avis attend une réponse : le pointeur de la Magic Remote se montre pour la choisir.
    pub fn answerable(&self) -> bool {
        let ui = &self.crystal.ui;
        self.on && self.in_session() && (ui.loan_view().is_some_and(|v| v.host()) || ui.board.as_ref().and_then(|b| b.view.toast.as_ref()).is_some_and(|t| !t.motion.closing && !t.replies.is_empty()))
    }
    pub fn grabbed(&self) -> bool {
        self.grabbed
    }

    /// Une touche du clavier ou de la télécommande, menu ouvert : son relâchement sera pour lui aussi.
    pub fn key_down(&mut self, sc: c_int) {
        self.keys.insert(sc);
    }
    pub fn key_up(&mut self, sc: c_int) -> bool {
        self.keys.remove(&sc)
    }

    /// La rubrique des réglages ouverte.
    pub fn settings_section(&self) -> Option<&str> {
        self.crystal.ui.settings_section()
    }

    /// Un événement de la Magic Remote, d'une souris ou d'un clavier. Vrai : il était pour l'écran.
    pub fn event(&mut self, ev: &sdl::SDL_Event, app: &mut App, actions: &mut Vec<Action>) -> bool {
        let e = match ev.kind() {
            sdl::SDL_MOUSEMOTION => {
                let (x, y, _, _) = ev.motion();
                Event::Move(x as f32, y as f32)
            }
            k @ (sdl::SDL_MOUSEBUTTONDOWN | sdl::SDL_MOUSEBUTTONUP) => {
                let (b, x, y) = ev.button();
                let (x, y) = (x as f32, y as f32);
                match (b, k == sdl::SDL_MOUSEBUTTONDOWN) {
                    (1, true) => Event::Down(x, y),
                    (1, false) => Event::Up(x, y),
                    (3, true) => Event::Second(x, y),
                    _ => return true,
                }
            }
            sdl::SDL_MOUSEWHEEL => {
                let (wx, wy) = ev.wheel();
                let Some((x, y)) = self.sheet.win.pointer() else { return true };
                Event::Wheel { x, y, dx: wx as f32 * 60.0, dy: -wy as f32 * 60.0 }
            }
            sdl::SDL_KEYUP => {
                let sc = ev.key().0;
                if sc != sdl::SC_RETURN && sc != sdl::SC_KP_ENTER {
                    return false;
                }
                Event::KeyUp(Key::Enter)
            }
            // Le pointeur de la Magic Remote s'endort : plus rien n'est survolé.
            sdl::SDL_KEYDOWN if ev.key().0 == sdl::SC_WEBOS_CURSOR_HIDE => Event::Leave,
            // Une touche tenue ne choisit pas deux fois.
            sdl::SDL_KEYDOWN if ev.key().1 && matches!(ev.key().0, sdl::SC_RETURN | sdl::SC_KP_ENTER) => return true,
            sdl::SDL_TEXTINPUT => Event::Text(ev.text()),
            _ => return false,
        };
        let now = self.sheet.now();
        self.stale = true;
        self.grabbed = matches!(e, Event::Down(..)) || self.grabbed && !matches!(e, Event::Up(..));
        self.crystal.ui.event(e, &mut self.sheet.win, now);
        actions.extend(self.crystal.orders(app));
        true
    }

    pub fn nav(&mut self, app: &mut App, n: Nav) -> Vec<Action> {
        let now = self.sheet.now();
        self.stale = true;
        let mut acts = self.crystal.nav(app, n, &mut self.sheet.win, now);
        acts.extend(self.crystal.orders(app));
        acts
    }

    /// OK ou A relâché : un titre tenu devient un favori, sinon il s'ouvre.
    pub fn released(&mut self, app: &mut App) -> Vec<Action> {
        let now = self.sheet.now();
        self.crystal.ui.event(Event::KeyUp(Key::Enter), &mut self.sheet.win, now);
        self.crystal.orders(app)
    }

    /// Combien de temps attendre avant l'image suivante, en millisecondes.
    pub fn wait(&self) -> c_int {
        // Tout fermé : un avis à venir.
        if !self.on {
            return if self.in_session() { self.crystal.ui.next().clamp(1.0, 1000.0) as c_int } else { c_int::MAX };
        }
        if self.sheet.moving() { 1 } else { self.crystal.ui.next().clamp(1.0, 1000.0) as c_int }
    }

    /// Dessine ce qui a changé. Vrai : la fenêtre doit être présentée.
    pub fn paint(&mut self) -> bool {
        // En session, l'écran ne se remet pas en page tant que rien n'y change.
        if self.in_session() && !self.stale && !self.sheet.moving() && self.crystal.ui.next() > 0.0 {
            return false;
        }
        self.stale = false;
        self.sheet.paint(&mut self.crystal.ui, &self.card)
    }

    /// Pose le bloc puis l'interface sur la fenêtre vidée.
    pub fn draw(&mut self) {
        self.sheet.draw(&self.crystal.ui, &self.card, self.out);
    }

    /// La session a l'écran : rien ne reste à dessiner, et la mémoire du bloc est rendue.
    pub fn rest(&mut self) {
        // La page vide remplace la précédente : à la prochaine ouverture, rien d'ancien ne reparaît.
        if self.in_session() {
            self.stale = true;
            self.paint();
        }
        self.on = false;
        self.sheet.rest();
    }

    pub fn destroy(&mut self) {
        self.sheet.destroy(&self.card);
    }

    /// L'écran a-t-il la fenêtre ? Une session qu'il montre encore : il s'efface, l'image est dessous.
    pub fn shows(&self, app: &App) -> bool {
        let session = || app.session.as_ref().is_some_and(|s| s.ps.is_none()) && app.screen == Screen::Session && app.dialog.is_none();
        !crate::crystal::covered(app) && (crate::crystal::owns(app) || session() && if self.in_session() { self.crystal.ui.shown() } else { self.on })
    }
}
