//! Un écran de la 0.90 dans une fenêtre dessinée par la carte graphique : l'interface est une texture dont seuls les cadres
//! changés repartent, et le bloc se dessine entre la vidéo et elle, dans le même contexte OpenGL. Une carte qui ne sait pas
//! dessiner le bloc vivant le montre en images ; sans OpenGL, des images fixes. Commun à Linux et LG, qui prêtent leurs
//! fonctions SDL ([`Card`]).

use std::ffi::{CStr, c_void};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use kybernow_block::gl::{Engine, Look, View};
use kybernow_rules::block::{Frame, Phase, Program};

use crate::appli::{Mode, Ui};
use crate::cristal::{Window, load_picture, version_of};
use crate::images;
use crate::vues::Place;

/// Ce que l'app prête de SDL : une fenêtre, son rendu, ses textures.
pub trait Card {
    /// Envoie ce qui attend à la carte : le bloc se dessine juste après, dans le même contexte.
    fn flush(&self);
    fn find(&self, name: &CStr) -> *const c_void;
    /// Une texture RGBA, alpha prémultiplié ; nulle si la carte refuse.
    fn texture(&self, w: u32, h: u32) -> *mut c_void;
    fn destroy(&self, texture: *mut c_void);
    /// `rect` : x, y, largeur, hauteur ; `pitch` : octets par ligne.
    fn update(&self, texture: *mut c_void, rect: [i32; 4], pixels: *const u8, pitch: usize);
    /// Pose la texture sur toute la fenêtre. `opacity` : de 0 à 1 ; `down` : décalée vers le bas, en parts de la hauteur.
    fn copy(&self, texture: *mut c_void, opacity: f32, down: f32);
    /// Remplit la fenêtre, mêlé à ce qui est dessous.
    fn fill(&self, color: [u8; 4]);
    fn say(&self, warn: bool, text: &str);
}

/// Une texture du bloc, décodée.
type Texture = (String, u32, u32, Vec<u8>);

/// Les textures décodées sur un autre fil, dès le lancement : le bloc les trouve prêtes à l'accueil.
fn decoded() -> &'static Mutex<Receiver<Texture>> {
    static R: OnceLock<Mutex<Receiver<Texture>>> = OnceLock::new();
    R.get_or_init(|| Mutex::new(channel().1))
}

/// À appeler une fois au démarrage. `small` : un appareil modeste, textures de 480 points.
pub fn prepare(small: bool) {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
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

/// Ce qui se verrait changer d'une image du bloc : sa lumière d'attente avance avec l'heure, même éteinte.
fn drawn(f: Frame) -> (Phase, [f32; 36]) {
    const LIGHT: usize = 32;
    let mut n = f.n;
    if !f.moving { n[LIGHT] = 0.0 }
    (f.phase, n)
}

/// L'écran dans sa fenêtre.
pub struct Sheet {
    pub win: Window,
    begun: Instant,
    tex: *mut c_void,
    tex_size: (u32, u32),
    slab: Option<Slab>,
    /// OpenGL refusé : des images fixes.
    broken: bool,
    small: bool,
    frame: Option<Frame>,
    look: Option<Look>,
    /// L'interface apparaît encore, à l'ouverture de l'app.
    fading: bool,
    /// Le bloc est parti pour la session : sa mémoire est rendue.
    resting: bool,
    /// Depuis quand le bloc s'ouvre sur l'image : l'interface ne se dessine plus, sa dernière image s'efface.
    diving: Option<f64>,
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
    /// Ce qui a fait redessiner : l'interface, le bloc, tout.
    why: [u32; 3],
}

impl Sheet {
    pub fn new(win: Window, small: bool) -> Sheet {
        prepare(small);
        Sheet { win, begun: Instant::now(), tex: std::ptr::null_mut(), tex_size: (0, 0), slab: None, broken: false, small, frame: None, look: None, fading: false, diving: None, resting: false, cost: Cost { on: std::env::var_os("KYBERNOW_MESURE").is_some(), ..Cost::default() } }
    }

    /// De combien la page s'est effacée pendant la plongée : en 180 ms, comme dans la feuille de style.
    fn gone(&self) -> f32 {
        self.diving.map_or(0.0, |t| ((self.now() - t) / 180.0).clamp(0.0, 1.0) as f32)
    }

    /// L'heure de cet écran, en millisecondes.
    pub fn now(&self) -> f64 {
        self.begun.elapsed().as_secs_f64() * 1000.0
    }

    /// Quelque chose bouge : une autre image est attendue tout de suite.
    pub fn moving(&self) -> bool {
        self.win.moving() || self.fading || self.frame.is_none_or(|f| f.moving)
    }

    /// Dessine l'interface si elle a changé, et avance le bloc. Vrai : la fenêtre doit être présentée.
    pub fn paint(&mut self, ui: &mut Ui, card: &impl Card) -> bool {
        let begun = Instant::now();
        let now = self.now();
        // La vidéo tourne sur ce fil : pendant la plongée, rien n'y est mis en page ni peint, la carte graphique fait tout.
        let diving = matches!(ui.block.phase(), Phase::Opening | Phase::Inside | Phase::Handing) && ui.mode != Mode::Display && !self.tex.is_null();
        self.diving = if diving { Some(self.diving.unwrap_or(now)) } else { None };
        let cuts = if diving {
            ui.tick(now);
            Vec::new()
        } else {
            ui.frame(&mut self.win, now)
        };
        let (w, h) = (self.win.surface.pix.width(), self.win.surface.pix.height());
        let mut whole = false;
        if self.tex.is_null() || self.tex_size != (w, h) {
            if !self.tex.is_null() {
                card.destroy(self.tex);
            }
            self.tex = card.texture(w, h);
            if self.tex.is_null() {
                card.say(true, &format!("accueil : texture {w} × {h} impossible"));
                return false;
            }
            self.tex_size = (w, h);
            whole = true;
        }
        let (data, pitch) = (self.win.surface.pix.data(), w as usize * 4);
        let frames = if whole { vec![[0, 0, w as i32, h as i32]] } else { cuts.iter().map(|f| [f.x0, f.y0, f.w(), f.h()]).collect() };
        for r in frames.into_iter().filter(|r| r[2] > 0 && r[3] > 0) {
            card.update(self.tex, r, data[r[1] as usize * pitch + r[0] as usize * 4..].as_ptr(), pitch);
        }
        let was = self.frame;
        self.advance(ui, card, now);
        if self.cost.on {
            let c = &mut self.cost;
            c.why[0] += !cuts.is_empty() as u32;
            c.why[1] += self.frame.is_some_and(|f| f.moving) as u32;
            c.why[2] += whole as u32;
        }
        let changed = !cuts.is_empty() || ui.veil().0 < 1.0 || self.frame.is_some_and(|f| f.moving) || was.map(drawn) != self.frame.map(drawn);
        self.fading = ui.veil().0 < 1.0;
        self.measure(card, begun, changed);
        changed
    }

    fn measure(&mut self, card: &impl Card, begun: Instant, changed: bool) {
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
            card.say(false, &format!("accueil : 60 images, {:.1} ms en moyenne, {:.1} au plus, {:.1} entre deux au plus ; {} pour l'interface, {} pour le bloc", c.total / 60.0, c.worst, c.gap, c.why[0], c.why[1]));
            *c = Cost { on: true, last: c.last, ..Cost::default() };
        }
    }

    /// Le bloc : son image, ses textures, l'heure.
    fn advance(&mut self, ui: &mut Ui, card: &impl Card, now: f64) {
        // En session, le bloc n'est plus là : rien de lui n'est relu ni redessiné quand un avis passe ou que la barre s'ouvre.
        if self.frame.is_some() && ui.in_session() && ui.block.phase() == Phase::Gone {
            if !std::mem::replace(&mut self.resting, true) { self.rest() }
            self.frame = Some(ui.block.tick(now));
            return;
        }
        self.resting = false;
        // La première image part sans attendre les programmes de la carte graphique : le bloc éteint, celui du démarrage
        // du système, reste à l'écran pendant qu'ils se préparent.
        if self.frame.is_none() {
            self.frame = Some(ui.block.tick(now));
            return;
        }
        if self.slab.is_none() && !self.broken {
            card.flush();
            match unsafe { Engine::new(|n| card.find(n)) } {
                Ok(engine) => {
                    card.say(false, &format!("bloc : {}{}", engine.version(), if engine.live() { "" } else { ", en images" }));
                    if !engine.live() {
                        ui.block.set_pictures(true);
                    }
                    let view = View::new(&engine);
                    self.slab = Some(Slab { engine, view, picture: None, warm: false });
                }
                Err(e) => {
                    card.say(true, &format!("bloc : {e} ; images fixes"));
                    self.broken = true;
                    ui.block.set_still(true);
                }
            }
        }
        // Prêt à s'allumer : ses textures sont là, ou il n'y en aura pas.
        if self.broken || self.slab.as_ref().is_some_and(|s| s.warm) || self.begun.elapsed().as_millis() > 2500 { ui.ready() }
        let wanted = ui.backdrop.clone().map(|n| { let v = version_of(&n); (n, v) });
        let Some(s) = &mut self.slab else {
            let size = wanted.as_ref().and_then(|(n, _)| load_picture(n)).map(|p| (p.width() as f64, p.height() as f64));
            ui.block.set_picture(size);
            self.frame = Some(ui.block.tick(now));
            return;
        };
        let large = !self.small;
        unsafe {
            card.flush();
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
                            card.say(true, &format!("bloc : {n} : {e} ; images fixes"));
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
                    card.say(true, &format!("bloc : image de l'ordinateur : {e}"));
                }
                s.picture = wanted;
            }
            self.look = Some(Look::of(&ui.block, large));
            self.frame = Some(f);
        }
    }

    /// Pose le bloc puis l'interface sur ce qui est déjà dessiné (le noir, ou la vidéo).
    pub fn draw(&mut self, ui: &Ui, card: &impl Card, out: (i32, i32)) {
        let Some(f) = self.frame else { return };
        match (&mut self.slab, self.look) {
            // Parti : ses textures sont rendues, il ne reste que les commandes de la session.
            _ if f.phase == Phase::Gone || ui.sees_through() => {}
            (Some(s), Some(look)) if f.program != Program::Still => {
                card.flush();
                // Pendant le test Auto, le bloc n'a que la place de sa boîte ; OpenGL compte depuis le bas.
                let k = ui.scale as f32;
                let area = ui.block_area().map_or([0, 0, out.0, out.1], |[x, y, w, h]| [(x * k).round() as i32, out.1 - ((y + h) * k).round() as i32, (w * k).round() as i32, (h * k).round() as i32]);
                unsafe { s.view.draw(&f, look, area) };
            }
            _ => {
                let [r, g, b] = if ui.dark || ui.place != Place::Desk { [5, 7, 10] } else { [242, 245, 246] };
                card.fill([r, g, b, (f.cover * 255.0) as u8]);
            }
        }
        if !self.tex.is_null() && (f.phase != Phase::Gone || ui.in_session()) {
            let (opacity, down) = ui.veil();
            let opacity = opacity * (1.0 - self.gone());
            if opacity > 0.0 { card.copy(self.tex, opacity, down / ui.size.1.max(1.0)) }
        }
    }

    /// La session a l'écran : rien ne reste à dessiner, et la mémoire du bloc est rendue.
    pub fn rest(&mut self) {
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

    pub fn destroy(&mut self, card: &impl Card) {
        self.slab = None;
        if !self.tex.is_null() {
            card.destroy(self.tex);
            self.tex = std::ptr::null_mut();
        }
    }
}
