//! Le bloc de cristal et la plongée (docs/plongee.md) : l'état commun à toutes
//! les plateformes. Une app dit ce qui arrive (une image, une connexion, la
//! vidéo prête, la fin), appelle [`Block::tick`] avec l'heure, et donne les
//! nombres rendus ([`Frame`]) au programme de dessin, le même partout
//! (`brand/v3/source/plongee`). Elle ne calcule rien elle-même : ni courbe, ni
//! durée, ni place de l'image.
//!
//! Un geste repart toujours des valeurs du moment. Rien ne bouge : `moving` est
//! faux, et l'app arrête son horloge jusqu'au prochain appel.
//!
//! Longueurs en points, dans le repère de la surface (origine en haut à
//! gauche) ; temps en millisecondes. `brand/v3/source/web/plongee.mjs` est la
//! même machine pour les pages : `scenarios.json` éprouve les deux.

pub mod values;

use super::motion::Curve;
use super::motion::values::*;
use super::steps::light;
use values::*;

/// Côté du bloc à l'image, pour un côté de 1 dans les maquettes.
const DRAWN: f64 = 0.965;
/// Densité de rendu au plus, et largeur en pixels au plus.
const DENSITY_MAX: f64 = 1.5;
const WIDTH_MAX: f64 = 1920.0;
/// Part du chemin faite en une image à 60 Hz, vers le pointeur et la teinte.
const FOLLOW: f64 = 0.12;
/// Au-delà, le temps perdu ne compte pas, une fois : une app figée un instant
/// (décodeur qui démarre) ne fait pas sauter le geste. Deux de suite, c'est un
/// appareil lent : le geste suit l'heure, il ne dure pas plus longtemps pour lui.
const STEP_MAX: f64 = 100.0;
/// Un rendu trop long, et combien de suite avant de passer aux images. Les
/// premiers rendus d'un geste ne comptent pas : programme pas encore chaud,
/// carte graphique qui sort de sa veille.
const SLOW: f64 = 16.0;
const SLOW_RUN: u32 = 3;
const WARM_UP: u32 = 5;
/// Trop lente trois connexions de suite : on ne réessaie plus le bloc vivant.
const TIRED_MAX: u32 = 3;
/// Côté des vignettes, en points : jusque-là, toujours l'image fixe.
pub const THUMBNAIL: f64 = 96.0;
/// `ease-out` des navigateurs.
const EASE_OUT: Curve = Curve { x1: 0.0, y1: 0.0, x2: 0.58, y2: 1.0 };

/// La forme : un ordinateur, ou une console (toujours en images).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shape {
    #[default]
    Block,
    Stele,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tint {
    #[default]
    Spectre,
    Glacier,
    /// Celle des consoles.
    Rubis,
}

/// Le programme qui dessine : le bloc vivant, ou ses images (repli,
/// installateurs, première image d'une app, consoles).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Program {
    #[default]
    Live,
    Pictures,
    /// Rien à dessiner par la carte : l'app pose l'image du bloc fermé et fond
    /// celle de l'ordinateur ([`Frame::still_picture`]).
    Still,
}

/// Où en est la plongée.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    /// Fermé.
    #[default]
    Rest,
    /// Le trait traverse la coupe.
    Lighting,
    /// Trait allumé, pas encore d'image où entrer.
    Waiting,
    /// Les moitiés s'écartent.
    Opening,
    /// On est dans la dernière image connue ; la vidéo n'est pas là.
    Inside,
    /// La vidéo est là : la surface s'efface devant elle.
    Handing,
    /// La vidéo a pris la place : la surface peut être libérée.
    Gone,
    /// Les moitiés se rejoignent.
    Closing,
    /// Le trait s'éteint.
    Dimming,
}

/// Comment l'app démarre (docs/mouvement.md, « Démarrage »).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Startup {
    #[default]
    Normal,
    /// Première ouverture : pas d'ordinateur, le bloc reste éteint.
    First,
    /// Depuis un titre ou un raccourci : le bloc s'allume sur place, l'app suit
    /// la connexion ([`Block::beam`]) puis ouvre.
    Title,
}

/// Centre et côté du bloc (hauteur, pour une stèle), comme dans les maquettes.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub side: f64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Une image à dessiner.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// L'entrée `N` du programme : neuf vecteurs de quatre (`commun.glsl`).
    pub n: [f32; 36],
    /// Taille du rendu, en pixels.
    pub width: u32,
    pub height: u32,
    /// Opacité de l'instantané d'avant, par-dessus (0 : rien à dessiner).
    pub fade: f32,
    /// Opacité de la surface entière, devant la vidéo.
    pub cover: f32,
    pub program: Program,
    pub phase: Phase,
    /// Avant de dessiner : garder un instantané de l'état d'avant, avec les
    /// entrées et les textures de l'image précédente.
    pub capture: bool,
    /// Redemander une image ; sinon arrêter l'horloge.
    pub moving: bool,
}

impl Frame {
    /// Niveau fixe : l'opacité de l'image de l'ordinateur, plein cadre, sur le bloc fermé.
    pub fn still_picture(&self) -> f32 {
        if self.n[6] >= 1.0 { 1.0 - self.fade } else { self.fade }
    }
}

/// Une valeur qui va quelque part.
#[derive(Debug, Clone, Copy)]
struct Value {
    now: f64,
    from: f64,
    to: f64,
    /// Temps écoulé ; négatif, c'est un retard.
    clock: f64,
    duration: f64,
    curve: Curve,
}

impl Value {
    const fn at(v: f64) -> Value {
        Value { now: v, from: v, to: v, clock: 0.0, duration: 0.0, curve: Curve::LINEAR }
    }
    fn set(&mut self, v: f64) {
        *self = Value::at(v);
    }
    fn go(&mut self, to: f64, duration: f64, curve: Curve) {
        self.after(0.0, to, duration, curve);
    }
    fn after(&mut self, delay: f64, to: f64, duration: f64, curve: Curve) {
        if duration <= 0.0 && delay <= 0.0 || self.now == to {
            self.set(to);
        } else {
            *self = Value { now: self.now, from: self.now, to, clock: -delay, duration, curve };
        }
    }
    fn moving(&self) -> bool {
        self.now != self.to
    }
    fn tick(&mut self, dt: f64) {
        if !self.moving() {
            return;
        }
        self.clock += dt;
        if self.clock >= self.duration {
            self.set(self.to);
        } else if self.clock > 0.0 {
            self.now = self.from + (self.to - self.from) * self.curve.at(self.clock / self.duration);
        }
    }
}

/// `smoothstep`, comme dans le programme.
fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Une image de proportions `ratio`, au centre de `area` : elle la remplit
/// (`fill`), ou y tient entière.
fn fitted(ratio: f64, area: Rect, fill: bool) -> Rect {
    let wider = area.width / area.height > ratio;
    let (width, height) = if wider == fill { (area.width, area.width / ratio) } else { (area.height * ratio, area.height) };
    Rect { x: area.x + (area.width - width) / 2.0, y: area.y + (area.height - height) / 2.0, width, height }
}

/// Un bord de l'appareil devenu un écran de plus (docs/ecran-en-plus.md) : celui
/// qui touche l'ordinateur, par où l'image entre.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    /// L'appareil est posé à droite de l'ordinateur.
    Left,
    /// Il est posé à gauche.
    Right,
}

/// Le temps que met le bloc pour aller de sa place au bord : celui du trait.
pub const EDGE_MOVE: f64 = BLOCK_BEAM;

/// Le bloc à cheval sur ce bord, à mi-hauteur. Il s'y rend par
/// [`Block::move_to`], puis s'ouvre et se referme comme à une connexion.
pub fn edge_place(edge: Edge, width: f64, height: f64) -> Place {
    Place { x: if edge == Edge::Left { 0.0 } else { width }, y: height / 2.0, side: (width * 0.52).min(height * 0.62) }
}

/// L'opacité de l'accueil et sa descente restante, en points, à `ms` de la
/// première image de l'app.
pub fn home_at(first: bool, ms: f64) -> (f64, f64) {
    let (a, b) = if first { STARTUP_FIRST_HOME } else { STARTUP_NORMAL_HOME };
    let p = CURVE_OUT.at((ms - a) / (b - a));
    (p, STARTUP_NORMAL_HOME_SHIFT * (1.0 - p))
}

#[derive(Debug, Clone)]
pub struct Block {
    shape: Shape,
    tint: Tint,
    dark: bool,
    reduced: bool,
    fixed: bool,
    veil: f64,
    /// Passé aux images : carte graphique trop lente, ou choix de l'app.
    pictures: bool,
    /// Rien ne peut être dessiné, ou vignette : l'état avance, l'app montre des images fixes.
    still: bool,
    /// Encore trop petit pour être dessiné par la carte ([`Block::grow`]).
    thumbnail: bool,
    /// La carte n'a pas suivi : en images jusqu'à la prochaine connexion.
    tired: bool,
    tired_runs: u32,
    slow: u32,
    warm: u32,
    width: f64,
    height: f64,
    scale: f64,
    density: f64,
    x: Value,
    y: Value,
    side: Value,
    beam: Value,
    opening: Value,
    alive: Value,
    part: Value,
    /// L'image derrière le bloc : 0 pendant le démarrage.
    behind: Value,
    /// Ouvert depuis un titre : pas d'image derrière le bloc avant d'y être entré.
    veiled: bool,
    fade: Value,
    cover: Value,
    color: [f64; 3],
    lean: [f64; 2],
    lean_to: [f64; 2],
    picture: Option<(f64, f64)>,
    stage: Option<Rect>,
    video: bool,
    phase: Phase,
    /// Où se poser à la fin d'une fermeture.
    landing: Option<Place>,
    /// Mouvement réduit, retour de session : l'image d'abord, une fois, puis son fondu.
    dropping: bool,
    /// La phase « dedans » a été annoncée par une image.
    told: bool,
    /// Une connexion est en cours ([`Block::step`]) : la lumière passe dans la coupe.
    connecting: bool,
    /// La connexion en cours a déjà redonné sa chance au bloc vivant.
    retried: bool,
    /// Ce qu'on voit de cette lumière.
    glow: Value,
    /// Une étape annoncée pendant une fermeture : elle commence dès que les moitiés sont jointes.
    asked: Option<(u32, u32)>,
    /// Démarrage : le temps avant que le trait s'éteigne.
    beam_off_at: Option<f64>,
    /// La toute première image, celle du système, est encore à montrer.
    launch: bool,
    drawn: bool,
    capture: bool,
    last: Option<f64>,
    /// L'image d'avant s'est fait attendre.
    stalled: bool,
}

impl Block {
    pub fn new(shape: Shape, tint: Tint, dark: bool, place: Place) -> Block {
        Block {
            shape,
            tint,
            dark,
            reduced: false,
            fixed: false,
            veil: 1.0,
            pictures: false,
            still: false,
            thumbnail: place.side <= THUMBNAIL,
            tired: false,
            tired_runs: 0,
            slow: 0,
            warm: WARM_UP,
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            density: 1.0,
            x: Value::at(place.x),
            y: Value::at(place.y),
            side: Value::at(place.side),
            beam: Value::at(0.0),
            opening: Value::at(0.0),
            alive: Value::at(1.0),
            part: Value::at(1.0),
            behind: Value::at(1.0),
            veiled: false,
            fade: Value::at(0.0),
            cover: Value::at(1.0),
            color: DIVE[tint as usize],
            lean: [0.0; 2],
            lean_to: [0.0; 2],
            picture: None,
            stage: None,
            video: false,
            phase: Phase::Rest,
            landing: None,
            dropping: false,
            told: false,
            connecting: false,
            retried: false,
            glow: Value::at(0.0),
            asked: None,
            beam_off_at: None,
            launch: false,
            drawn: false,
            capture: false,
            last: None,
            stalled: false,
        }
    }

    // MARK: - Ce que voit l'app

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Le trait et l'ouverture du moment.
    pub fn beam_and_opening(&self) -> (f64, f64) {
        (self.beam.now, self.opening.now)
    }

    pub fn place(&self) -> Place {
        Place { x: self.x.now, y: self.y.now, side: self.side.now }
    }

    // MARK: - Décor

    /// La surface, en points, et les pixels par point de l'écran. Le rendu ne
    /// dépasse ni 1,5 pixel par point, ni 1920 pixels de large, sauf la première
    /// image d'un démarrage : elle a tous les pixels de celle du système.
    pub fn set_surface(&mut self, width: f64, height: f64, scale: f64) {
        self.width = width;
        self.height = height;
        self.scale = scale;
        self.density = scale.min(DENSITY_MAX).min(WIDTH_MAX / width.max(1.0));
    }

    /// Mouvement réduit : les gestes deviennent des fondus, le pointeur est ignoré.
    pub fn set_reduced(&mut self, on: bool) {
        self.reduced = on;
        if on {
            self.lean = [0.0; 2];
            self.lean_to = [0.0; 2];
        }
    }

    /// Le thème. Celui des télés est toujours sombre.
    pub fn set_dark(&mut self, dark: bool) {
        if dark != self.dark {
            self.dark = dark;
            self.dissolve(BLOCK_CROSSFADE, EASE_OUT);
        }
    }

    /// Un ordinateur ou une console, et sa teinte.
    pub fn set_look(&mut self, shape: Shape, tint: Tint) {
        if shape == self.shape && tint == self.tint {
            return;
        }
        // Vivant, la couleur glisse ; en images, ou d'une forme à l'autre, l'ancien bloc s'efface.
        if shape != self.shape || self.program() == Program::Pictures {
            self.color = DIVE[tint as usize];
            self.dissolve(BLOCK_CROSSFADE, EASE_OUT);
        }
        self.shape = shape;
        self.tint = tint;
    }

    /// Clarté de l'image derrière le bloc : 1 dans Link, 0,85 sur le site.
    pub fn set_veil(&mut self, veil: f64) {
        self.veil = veil;
    }

    /// Installateurs : le bloc reste à sa place en s'entrouvrant, en images.
    pub fn set_fixed(&mut self, on: bool) {
        self.fixed = on;
    }

    /// Le bloc en images plutôt que vivant, si l'app le décide elle-même.
    pub fn set_pictures(&mut self, on: bool) {
        if on != self.pictures {
            self.dissolve(BLOCK_CROSSFADE, EASE_OUT);
            self.pictures = on;
        }
    }

    /// Rien ne peut être dessiné (pas de carte, textures illisibles, contexte
    /// perdu) : les gestes deviennent des fondus et les phases avancent quand
    /// même, une connexion n'attend jamais le dessin. L'app montre des images fixes.
    pub fn set_still(&mut self, on: bool) {
        self.still = on;
    }

    /// Le niveau fixe, imposé ou parce que le bloc est une vignette.
    fn is_still(&self) -> bool {
        self.still || self.thumbnail
    }

    /// Un bloc créé en vignette, ou à zéro avant la mise en page, devient
    /// vivant dès qu'on lui donne une vraie taille ; l'app crée alors son moteur
    /// ([`Block::wants_live`] change). Il le reste ensuite : rapetisser n'est
    /// qu'un geste, la surface existe déjà.
    fn grow(&mut self, side: f64) {
        if side > THUMBNAIL {
            self.thumbnail = false;
        }
    }

    /// Des fondus à la place des gestes.
    fn calm(&self) -> bool {
        self.reduced || self.is_still()
    }

    /// Où la session montre la vidéo : elle y tient entière, bandes noires
    /// comprises. L'image de la plongée finit exactement là. Sans cet appel,
    /// elle remplit la surface, comme dans les maquettes.
    pub fn set_stage(&mut self, area: Option<Rect>) {
        self.stage = area;
    }

    /// La dernière image de l'ordinateur, ou la première de la session, par sa
    /// taille en pixels. `None` : pas d'image.
    pub fn set_picture(&mut self, size: Option<(f64, f64)>) {
        // Dans l'image, ou derrière la vidéo, la nouvelle la remplace sans fondu.
        if !matches!(self.phase, Phase::Inside | Phase::Handing | Phase::Gone) && (size.is_some() || self.picture.is_some()) {
            self.dissolve(BLOCK_CROSSFADE, EASE_OUT);
        }
        self.picture = size;
    }

    /// La dernière image, floue, derrière le bloc : non quand le bloc tient
    /// dans une fenêtre (test du profil Auto). Une session la remet.
    pub fn set_backdrop(&mut self, on: bool) {
        self.behind.set(if on { 1.0 } else { 0.0 });
    }

    /// La coupe s'écarte d'une part, de 0 à 1, sur l'image, et y reste : le
    /// bloc ne plonge pas. Seulement au repos.
    pub fn split(&mut self, share: f64, ms: f64) {
        if self.phase == Phase::Rest {
            self.opening.go(share.clamp(0.0, 1.0), if self.calm() { 0.0 } else { ms }, CURVE_SPLIT);
        }
    }

    // MARK: - Au repos

    pub fn set_place(&mut self, p: Place) {
        self.grow(p.side);
        self.x.set(p.x);
        self.y.set(p.y);
        self.side.set(p.side);
    }

    /// La fenêtre change de taille pendant que le bloc se referme : il arrive à cette place-là.
    pub fn land(&mut self, p: Place) {
        if self.landing.is_some() {
            self.landing = Some(p);
        }
    }

    /// Glisse vers une place, courbe `out` (340 à 560 ms dans les maquettes).
    pub fn move_to(&mut self, p: Place, ms: f64) {
        self.grow(p.side);
        let ms = if self.calm() { 0.0 } else { ms };
        for (v, to) in [(&mut self.x, p.x), (&mut self.y, p.y), (&mut self.side, p.side)] {
            v.go(to, ms, CURVE_OUT);
        }
    }

    /// L'ordinateur est en ligne, ou éteint.
    pub fn set_alive(&mut self, on: bool) {
        self.set_life(if on { 1.0 } else { 0.0 }, BLOCK_WAKE);
    }

    /// À demi éteint, pour les pages d'attente et d'échec : de 0, éteint, à 1,
    /// en ligne, en `ms` et par la courbe de [`Block::set_alive`].
    pub fn set_life(&mut self, life: f64, ms: f64) {
        let to = life.clamp(0.0, 1.0);
        if !self.drawn {
            self.alive.set(to);
        } else if self.alive.to != to {
            self.alive.go(to, if self.calm() { 0.0 } else { ms }, CURVE_OUT);
        }
    }

    /// Installateurs : la part allumée du cristal, de 0 à 1.
    pub fn set_part(&mut self, part: f64, ms: f64) {
        self.part.go(part.clamp(0.0, 1.0), if self.calm() { 0.0 } else { ms }, CURVE_OUT);
    }

    /// La dernière image derrière le bloc, de 0, le noir des pages d'ajout et de compte, à 1. Le cristal la garde en lui.
    pub fn set_behind(&mut self, share: f64, ms: f64) {
        let to = share.clamp(0.0, 1.0);
        if !self.drawn {
            self.behind.set(to);
        } else if self.behind.to != to {
            self.behind.go(to, if self.calm() { 0.0 } else { ms }, CURVE_OUT);
        }
    }

    /// Le pointeur sur la surface ; `None` : sorti. Jamais au toucher. Faux :
    /// rien ne change (mouvement réduit, bloc ouvert), inutile de redessiner.
    pub fn pointer(&mut self, at: Option<(f64, f64)>) -> bool {
        let to = match at {
            Some((px, py)) if self.width > 0.0 && self.height > 0.0 => {
                let c = |v: f64| (v * 1.5).clamp(-1.0, 1.0);
                [c((px - self.x.now) / self.width), 0.7 * c((py - self.y.now) / self.height)]
            }
            _ => [0.0; 2],
        };
        self.lean_to(to[0], to[1], false)
    }

    /// Penche le bloc sans pointeur : télécommande, glissement du doigt
    /// (`now` : tout de suite). 1 vaut neuf degrés. Faux : rien ne change.
    pub fn lean_to(&mut self, x: f64, y: f64, now: bool) -> bool {
        if self.calm() || self.opening.now > 0.0 || self.lean_to == [x, y] && !now {
            return false;
        }
        self.lean_to = [x, y];
        if now {
            self.lean = self.lean_to;
        }
        true
    }

    // MARK: - La plongée

    /// L'étape `n` sur `of` d'une connexion est en cours, à partir de 1 : le
    /// trait s'allume d'une part par étape **franchie**, et une lueur lente
    /// parcourt la coupe, à la même heure que les marques
    /// ([`super::steps::light`]). Jusqu'à [`Block::open`], qui finit le trait en
    /// 120 ms, ou [`Block::close`]. Un numéro plus petit fait reculer le trait.
    pub fn step(&mut self, n: u32, of: u32) {
        match self.phase {
            Phase::Closing => self.asked = Some((n, of)),
            Phase::Rest | Phase::Dimming => {
                self.retry();
                self.phase = Phase::Rest;
                let ms = if self.calm() { 0.0 } else if self.connecting { STEPS_BEAM } else { STEPS_FIRST_BEAM };
                self.connecting = true;
                self.beam.go((f64::from(n.max(1) - 1) / f64::from(of.max(1))).min(1.0), ms, CURVE_OUT);
            }
            _ => {}
        }
    }

    /// Le trait avance jusqu'à une part de la coupe, à vitesse égale, sans lueur.
    pub fn beam(&mut self, share: f64, ms: f64) {
        if matches!(self.phase, Phase::Rest | Phase::Dimming) {
            self.retry();
            self.connecting = false;
            self.phase = Phase::Rest;
            self.beam.go(share.clamp(0.0, 1.0), if self.calm() { 0.0 } else { ms }, Curve::LINEAR);
        }
    }

    /// Entrer : le trait finit sa course, puis les moitiés s'écartent sur la
    /// dernière image, dès qu'il y en a une. Pendant une fermeture, repart de là.
    pub fn open(&mut self) {
        if !matches!(self.phase, Phase::Rest | Phase::Closing | Phase::Dimming) {
            return;
        }
        self.retry();
        self.lean_to = [0.0; 2];
        self.phase = Phase::Lighting;
        let left = 1.0 - self.beam.now;
        let ms = if self.calm() {
            BLOCK_REDUCED_BEAM * left
        } else if std::mem::take(&mut self.connecting) || self.asked.is_some() {
            // L'image est là : ce qui reste du trait n'attend pas.
            STEPS_END
        } else {
            self.beam_ms() * left
        };
        self.connecting = false;
        self.asked = None;
        self.beam.go(1.0, ms, CURVE_BEAM);
        self.opening.set(self.opening.now);
        self.advance();
    }

    /// Une connexion commence : le démarrage de l'app ne lui éteint plus son
    /// trait, et le bloc vivant a une nouvelle chance ; une seule jusqu'à
    /// [`Block::close`], quel que soit le nombre d'étapes.
    fn retry(&mut self) {
        self.beam_off_at = None;
        if !std::mem::replace(&mut self.retried, true) && self.tired && self.tired_runs < TIRED_MAX {
            self.dissolve(BLOCK_CROSSFADE, EASE_OUT);
            self.tired = false;
        }
    }

    /// La vidéo est à l'écran, sous la surface. Peut venir avant l'ouverture,
    /// pendant, ou bien après : c'est retenu jusqu'à [`Block::close`].
    pub fn video_ready(&mut self) {
        self.video = true;
        self.advance();
    }

    /// Sortir : fin de session, ou connexion annulée. `to` : la place où le
    /// bloc se pose pendant que le trait s'éteint.
    pub fn close(&mut self, to: Option<Place>) {
        self.beam_off_at = None;
        self.video = false;
        self.connecting = false;
        self.retried = false;
        self.asked = None;
        if matches!(self.phase, Phase::Rest | Phase::Closing | Phase::Dimming) && self.beam.now == 0.0 && self.opening.now == 0.0 {
            self.phase = Phase::Rest;
            // Annulée avant sa première image : le trait allait partir.
            self.beam.set(0.0);
            if let Some(p) = to {
                self.move_to(p, BLOCK_BEAM_OFF);
            }
            return;
        }
        // Sortie de la vidéo : la surface revient d'un coup, sur la même image.
        if self.phase == Phase::Handing {
            self.cover.go(1.0, REDUCED_CLOSE, Curve::LINEAR);
        } else {
            self.cover.set(1.0);
        }
        self.veiled = false;
        self.behind.set(1.0);
        self.landing = to;
        self.beam.set(self.beam.now);
        let back = self.phase == Phase::Gone;
        self.phase = Phase::Closing;
        if self.calm() && back {
            // Rien n'est dessiné pendant la session : la dernière image d'abord, puis son fondu vers le bloc.
            self.opening.set(1.0);
            self.dropping = true;
        } else if self.calm() {
            if self.opening.now > 0.0 {
                self.dissolve(BLOCK_REDUCED_CLOSE, CURVE_JOIN);
            }
            self.opening.set(0.0);
        } else {
            let ms = if self.shape == Shape::Stele { STELE_CLOSE } else { BLOCK_CLOSE * self.opening.now.max(BLOCK_CLOSE_MIN_SHARE) };
            self.opening.go(0.0, ms, CURVE_JOIN);
        }
        self.advance();
    }

    /// La suite d'une étape finie.
    fn advance(&mut self) {
        loop {
            let next = match self.phase {
                Phase::Lighting if !self.beam.moving() => Phase::Waiting,
                Phase::Waiting if self.picture.is_some() => {
                    if self.calm() {
                        self.dissolve(BLOCK_REDUCED_OPEN, CURVE_SYM);
                        self.opening.set(1.0);
                    } else {
                        self.opening.go(1.0, self.open_ms() * (1.0 - self.opening.now), CURVE_SPLIT);
                    }
                    Phase::Opening
                }
                // Aucune image à montrer : la vidéo vient en fondu sur le bloc allumé.
                Phase::Waiting if self.video => self.hand(),
                Phase::Opening if !self.opening.moving() && !self.fade.moving() => Phase::Inside,
                // « Dedans » est annoncé au moins une image, même si la vidéo est déjà là : l'app s'y accroche.
                Phase::Inside if self.video && self.told => self.hand(),
                Phase::Handing if !self.cover.moving() => Phase::Gone,
                Phase::Closing if !self.dropping && !self.opening.moving() && !self.fade.moving() => {
                    let ms = if self.calm() { 0.0 } else if self.shape == Shape::Stele { STELE_BEAM_OFF } else { BLOCK_BEAM_OFF };
                    self.beam.go(0.0, ms, if self.shape == Shape::Stele { CURVE_SYM } else { CURVE_OUT });
                    if let Some(p) = self.landing.take() {
                        self.move_to(p, ms);
                    }
                    Phase::Dimming
                }
                Phase::Dimming if !self.beam.moving() => Phase::Rest,
                _ => return,
            };
            if next == Phase::Inside {
                self.told = false;
            }
            self.phase = next;
            if next == Phase::Dimming
                && let Some((n, of)) = self.asked.take()
            {
                self.step(n, of);
            }
        }
    }

    fn hand(&mut self) -> Phase {
        self.cover.go(0.0, if self.calm() { BLOCK_REDUCED_OPEN } else { BLOCK_CROSSFADE }, EASE_OUT);
        Phase::Handing
    }

    fn beam_ms(&self) -> f64 {
        if self.shape == Shape::Stele { STELE_BEAM } else { BLOCK_BEAM }
    }

    fn open_ms(&self) -> f64 {
        if self.shape == Shape::Stele { STELE_OPEN } else { BLOCK_OPEN }
    }

    /// Fige le trait et l'ouverture : essais, vitrine des captures.
    pub fn pose(&mut self, beam: f64, opening: f64) {
        self.beam.set(beam);
        self.opening.set(opening);
        self.cover.set(1.0);
        self.phase = if opening >= 1.0 { Phase::Inside } else { Phase::Rest };
    }

    /// Un bloc que [`Block::pose`] a laissé entrouvert, hors d'une connexion : ses moitiés se rejoignent, le trait reste.
    pub fn join(&mut self, ms: f64) {
        if self.phase == Phase::Rest && self.opening.to > 0.0 {
            self.opening.go(0.0, if self.calm() { 0.0 } else { ms }, CURVE_JOIN);
        }
    }

    /// Entrouvert et en train de se rejoindre, hors d'une session : les textes de la page suivante n'attendent pas.
    pub fn joining(&self) -> bool {
        self.phase == Phase::Rest && self.opening.to == 0.0 && self.opening.now > 0.0
    }

    /// Le démarrage de l'app. La première image est celle que montrait le
    /// système : le bloc éteint, en images, à `from`.
    pub fn startup(&mut self, kind: Startup, from: Place, to: Place) {
        self.grow(to.side);
        self.set_place(from);
        self.alive.set(0.0);
        self.beam.set(0.0);
        self.veiled = kind == Startup::Title;
        self.fade.set(0.0);
        self.capture = false;
        if self.calm() {
            self.set_place(to);
            self.alive.set(if kind == Startup::First { 0.0 } else { 1.0 });
            self.behind.set(1.0);
            return;
        }
        self.launch = true;
        self.behind.set(if kind == Startup::Normal { 0.0 } else { 1.0 });
        let step = |v: &mut Value, (a, b): (f64, f64), to: f64, curve: Curve| v.after(a, to, b - a, curve);
        let slide = |s: &mut Self, at: (f64, f64)| {
            for (v, to) in [(&mut s.x, to.x), (&mut s.y, to.y), (&mut s.side, to.side)] {
                step(v, at, to, CURVE_OUT);
            }
        };
        match kind {
            Startup::First => slide(self, STARTUP_FIRST_MOVE),
            Startup::Title => step(&mut self.alive, STARTUP_TITLE_WAKE, 1.0, CURVE_OUT),
            Startup::Normal => {
                slide(self, STARTUP_NORMAL_MOVE);
                step(&mut self.alive, STARTUP_NORMAL_WAKE, 1.0, CURVE_OUT);
                step(&mut self.beam, STARTUP_NORMAL_BEAM, 1.0, CURVE_BEAM);
                step(&mut self.behind, STARTUP_NORMAL_PICTURE, 1.0, CURVE_OUT);
                // L'accueil est là : le trait s'éteint, comme à la fin d'une session.
                self.beam_off_at = Some(STARTUP_NORMAL_HOME.1);
            }
        }
    }

    // MARK: - Rendu

    /// Garde l'état d'avant et le laisse s'effacer sur le nouveau.
    fn dissolve(&mut self, ms: f64, curve: Curve) {
        let calm = self.calm() && ms == BLOCK_CROSSFADE;
        if !self.drawn || calm {
            return;
        }
        self.capture = true;
        self.fade.set(1.0);
        self.fade.go(0.0, ms, curve);
    }

    /// Le programme du moment.
    pub fn program(&self) -> Program {
        if self.is_still() {
            Program::Still
        } else if self.pictures || self.tired || self.fixed || self.launch || self.shape == Shape::Stele {
            Program::Pictures
        } else {
            Program::Live
        }
    }

    /// La durée d'un rendu **sur la carte graphique**, pendant un geste ; jamais
    /// l'écart entre deux images, qu'un écran à 30 Hz ou une app occupée
    /// allongent sans que la carte y soit pour rien. Trois de suite au-dessus de
    /// 16 ms : le bloc passe aux images, jusqu'à la prochaine connexion. Vrai
    /// quand il vient de le faire.
    pub fn rendered(&mut self, ms: f64) -> bool {
        if self.warm > 0 {
            self.warm -= 1;
            return false;
        }
        self.slow = if ms > SLOW { self.slow + 1 } else { 0 };
        if self.slow < SLOW_RUN || self.program() != Program::Live {
            return false;
        }
        self.dissolve(BLOCK_CROSSFADE, EASE_OUT);
        self.tired = true;
        self.tired_runs += 1;
        true
    }

    /// Ce qui décide des textures.
    pub fn look(&self) -> (Shape, Tint, bool) {
        (self.shape, self.tint, self.dark)
    }

    /// Le programme en images peut servir sous peu (démarrage, carte à la
    /// peine) : lire ses textures d'avance.
    pub fn wants_pictures(&self) -> bool {
        self.launch || self.slow > 0 || self.program() == Program::Pictures
    }

    /// Le bloc vivant peut servir : lire ses textures avant la première image.
    pub fn wants_live(&self) -> bool {
        self.shape == Shape::Block && !self.is_still() && !self.pictures && !self.fixed && (!self.tired || self.tired_runs < TIRED_MAX)
    }

    /// Avance jusqu'à l'heure `now` et rend l'image à dessiner.
    pub fn tick(&mut self, now: f64) -> Frame {
        let gap = self.last.map_or(0.0, |l| (now - l).max(0.0));
        let dt = if self.stalled { gap } else { gap.min(STEP_MAX) };
        self.stalled = gap > STEP_MAX;
        if self.last.is_none() {
            // Un geste commence après un repos.
            self.warm = WARM_UP;
            self.slow = 0;
        }
        if self.dropping && dt > 0.0 {
            self.dropping = false;
            self.dissolve(BLOCK_REDUCED_CLOSE, CURVE_JOIN);
            self.opening.set(0.0);
        }
        if self.launch && dt > 0.0 {
            // Après la première image, le bloc vivant se fond sur celle du système.
            self.launch = false;
            if self.program() == Program::Live {
                self.dissolve(STARTUP_NORMAL_WAKE.1 - STARTUP_NORMAL_WAKE.0, CURVE_OUT);
            }
        }
        // La lueur vient et s'en va avec la connexion ; jamais en mouvement réduit.
        let glow = if self.connecting && !self.calm() { 1.0 } else { 0.0 };
        if self.calm() {
            self.glow.set(0.0);
        } else if self.glow.to != glow {
            self.glow.go(glow, STEPS_END, Curve::LINEAR);
        }
        for v in [&mut self.x, &mut self.y, &mut self.side, &mut self.beam, &mut self.opening, &mut self.alive, &mut self.part, &mut self.behind, &mut self.cover, &mut self.glow] {
            v.tick(dt);
        }
        if !self.capture {
            self.fade.tick(dt);
        }
        if let Some(left) = self.beam_off_at {
            let left = left - dt;
            self.beam_off_at = (left > 0.0 && self.phase == Phase::Rest).then_some(left);
            if left <= 0.0 && self.phase == Phase::Rest {
                self.beam.go(0.0, BLOCK_BEAM_OFF, CURVE_OUT);
            }
        }
        let share = 1.0 - (1.0 - FOLLOW).powf(dt * 0.06);
        let follow = |v: &mut [f64], to: &[f64], near: f64| {
            let mut left = 0.0;
            for (v, to) in v.iter_mut().zip(to) {
                *v += (to - *v) * share;
                left += (to - *v).abs();
            }
            if left <= near {
                v.copy_from_slice(to);
            }
            left > near
        };
        let leaning = follow(&mut self.lean, &self.lean_to, 0.002);
        let tinting = follow(&mut self.color, &DIVE[self.tint as usize], 0.004);
        self.advance();
        let first = self.launch;
        let moving = leaning
            || tinting
            || self.launch
            || self.capture
            || self.dropping
            || self.phase == Phase::Inside && self.video
            || self.beam_off_at.is_some()
            || self.glow.to > 0.0
            || self.glow.moving()
            || [&self.x, &self.y, &self.side, &self.beam, &self.opening, &self.alive, &self.part, &self.behind, &self.cover, &self.fade].iter().any(|v| v.moving());
        self.told = true;
        self.last = moving.then_some(now);
        self.drawn = true;
        let capture = std::mem::take(&mut self.capture);
        self.frame(now, capture, moving, if first { self.scale } else { self.density })
    }

    fn frame(&self, now: f64, capture: bool, moving: bool, density: f64) -> Frame {
        let (w, h) = ((self.width * density).round().max(1.0), (self.height * density).round().max(1.0));
        let (sx, sy) = (w / self.width.max(1.0), h / self.height.max(1.0));
        let stele = self.shape == Shape::Stele;
        let side = self.side.now * if stele { 1.0 } else { DRAWN } * sy;
        let o = self.opening.now;
        let (iw, ih) = self.picture.unwrap_or((16.0, 9.0));
        let whole = Rect { x: 0.0, y: 0.0, width: w, height: h };
        let cover = fitted(iw / ih, whole, true);
        let mut at = cover;
        let mut bands = 0.0;
        if let Some(s) = self.stage {
            let to = fitted(iw / ih, Rect { x: s.x * sx, y: s.y * sy, width: s.width * sx, height: s.height * sy }, false);
            bands = smooth(0.15, 1.0, o);
            let mix = |a: f64, b: f64| a + (b - a) * bands;
            at = Rect { x: mix(cover.x, to.x), y: mix(cover.y, to.y), width: mix(cover.width, to.width), height: mix(cover.height, to.height) };
        }
        let ground = if self.dark { GROUND_DARK } else { GROUND_LIGHT };
        let flag = |b: bool| if b { 1.0 } else { 0.0 };
        let n = [
            [w, h, self.x.now * sx, self.y.now * sy],
            [side, self.beam.now, o, self.alive.now],
            [if self.picture.is_some() && !self.veiled { self.behind.now } else { 0.0 }, self.veil, flag(!self.dark), w.hypot(h) / side.max(1.0) * 1.25],
            [self.lean[0] * (1.0 - o), self.lean[1] * (1.0 - o), self.part.now, flag(self.fixed)],
            [self.color[0], self.color[1], self.color[2], flag(stele)],
            [ground[0], ground[1], ground[2], sy],
            [at.x, at.y, at.width, at.height],
            [iw, bands, 0.0, flag(self.tint == Tint::Glacier)],
            [light(now), self.glow.now, 0.0, 0.0],
        ];
        let mut flat = [0.0f32; 36];
        for (i, v) in n.iter().flatten().enumerate() {
            flat[i] = *v as f32;
        }
        Frame {
            n: flat,
            width: w as u32,
            height: h as u32,
            fade: self.fade.now as f32,
            cover: self.cover.now as f32,
            program: self.program(),
            phase: self.phase,
            capture,
            moving,
        }
    }
}

#[cfg(test)]
mod tests;
