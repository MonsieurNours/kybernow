//! Mouvement de l'interface 0.90 (docs/mouvement.md) : les six gestes communs,
//! ouvrir, fermer, passer, déplier, repère, cascade, et l'ouverture du bloc.
//! Un menu naît de la commande qui l'ouvre : un front de lumière à 45°,
//! parallèle à la coupe du symbole, traverse la surface et révèle chaque
//! élément à son passage.
//!
//! Ici, rien que du calcul : ni horloge, ni vue. Une app demande un plan au
//! début du geste ([`Front::open`], [`Front::close`]…), une fois, puis laisse
//! son moteur d'animation suivre la courbe et la durée du plan. Celles qui
//! dessinent elles-mêmes (Linux, téléviseurs LG) lisent la valeur du moment
//! ([`Front::distance_at`]…). Aucune allocation, des structures `repr(C)` à
//! rendre par valeur : l'appel ne coûte rien par un pont C ou JNI.
//!
//! Distances en points, dans le repère de la surface (origine en haut à
//! gauche, y vers le bas) ; durées en millisecondes. Les valeurs viennent de
//! `brand/v3/source/jetons.json` ([`values`], produit) ; les essais comparent
//! aux relevés de la maquette dans Chrome (`motion/vectors.rs`, produit).

pub mod values;

use values::*;

/// Une courbe de Bézier d'animation, comme `cubic-bezier()` en CSS.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Curve {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

impl Curve {
    pub const LINEAR: Curve = Curve { x1: 0.0, y1: 0.0, x2: 1.0, y2: 1.0 };

    /// L'avancement (0 à 1) pour une part `x` du temps (0 à 1).
    pub fn at(&self, x: f64) -> f64 {
        if x <= 0.0 {
            return 0.0;
        }
        if x >= 1.0 {
            return 1.0;
        }
        let axis = |a: f64, b: f64, t: f64| {
            let u = 1.0 - t;
            3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
        };
        // Dichotomie : toujours juste, même où la pente est presque nulle
        // (`sym` part à plat, `out` presque à la verticale).
        let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
        for _ in 0..40 {
            let mid = 0.5 * (lo + hi);
            if axis(self.x1, self.x2, mid) < x { lo = mid } else { hi = mid }
        }
        axis(self.y1, self.y2, 0.5 * (lo + hi))
    }
}

/// Un rectangle, dans le repère de la surface.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Un point, ou un décalage.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// L'état d'un front interrompu : ce qu'il faut pour repartir d'où il est.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Resume {
    pub distance: f64,
    pub from_end: bool,
}

/// L'arrivée d'un élément : il va de `shift` et d'une opacité nulle à sa
/// place, en `duration`, après `delay`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Entrance {
    pub delay: f64,
    pub duration: f64,
    pub shift: Point,
    pub curve: Curve,
}

impl Entrance {
    /// Opacité et décalage restant à `ms` du début du geste.
    pub fn at(&self, ms: f64) -> (f64, Point) {
        let p = self.curve.at((ms - self.delay) / self.duration);
        (p, Point { x: self.shift.x * (1.0 - p), y: self.shift.y * (1.0 - p) })
    }
}

/// Le plan d'un front à 45° sur une surface : ouverture ou fermeture.
///
/// La partie visible est l'ensemble des points dont la distance `x + y`,
/// comptée depuis le coin de départ, est inférieure à la distance du front.
/// `from_end` : le coin de départ est en bas à droite, sinon en haut à gauche.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Front {
    pub width: f64,
    pub height: f64,
    /// Côté du coin coupé, en bas à droite de la surface (0 : pas de coin coupé).
    pub chamfer: f64,
    pub from_end: bool,
    pub opening: bool,
    pub start: f64,
    pub end: f64,
    pub duration: f64,
    pub curve: Curve,
}

/// D'où part le front : (bas droite ?, distance de départ).
///
/// La commande est rabattue sur le bord de la surface ; passée la moitié de
/// `largeur + hauteur`, le front part du bas droite.
fn origin(width: f64, height: f64, command: Option<Area>) -> (bool, f64) {
    let Some(c) = command else { return (false, OPEN_START_ALONE) };
    let x = (c.x + c.width / 2.0).clamp(0.0, width);
    let y = (c.y + c.height / 2.0).clamp(0.0, height);
    let from_end = (x + y) / (width + height) > 0.5;
    let near = if from_end { width + height - x - y } else { x + y };
    (from_end, (near * OPEN_START_SHARE).max(OPEN_START_MIN))
}

impl Front {
    /// Ouvre une surface de `width` × `height`. `command` : la commande qui
    /// l'ouvre, dans le repère de la surface (hors de la surface le plus
    /// souvent). `resume` : l'état d'un geste en cours sur la même surface.
    /// `duration` : une durée imposée, sinon elle suit la taille.
    pub fn open(width: f64, height: f64, chamfer: f64, command: Option<Area>, resume: Option<Resume>, duration: Option<f64>) -> Front {
        let (from_end, start) = match resume {
            Some(r) => (r.from_end, r.distance),
            None => origin(width, height, command),
        };
        Front {
            width,
            height,
            chamfer,
            from_end,
            opening: true,
            start,
            end: Self::full(width, height, chamfer, from_end),
            duration: duration.unwrap_or_else(|| (OPEN_MIN + (width + height) * OPEN_PER_POINT).min(OPEN_MAX)),
            curve: OPEN_CURVE,
        }
    }

    /// Referme la surface vers `command`, par le chemin de l'ouverture si elle
    /// est en cours (`resume`).
    pub fn close(width: f64, height: f64, chamfer: f64, command: Option<Area>, resume: Option<Resume>) -> Front {
        let (side, near) = origin(width, height, command);
        let from_end = resume.map_or(side, |r| r.from_end);
        Front {
            width,
            height,
            chamfer,
            from_end,
            opening: false,
            start: resume.map_or_else(|| Self::full(width, height, chamfer, from_end), |r| r.distance),
            end: near * CLOSE_END_SHARE,
            duration: CLOSE_DURATION,
            curve: CLOSE_CURVE,
        }
    }

    /// La distance d'une surface entièrement découverte. Depuis le haut
    /// gauche, le front s'arrête sur le coin coupé ; depuis le bas droite, il
    /// en part.
    fn full(width: f64, height: f64, chamfer: f64, from_end: bool) -> f64 {
        width + height - if from_end { 0.0 } else { chamfer }
    }

    /// La distance du front à `ms` du début du geste.
    pub fn distance_at(&self, ms: f64) -> f64 {
        self.start + (self.end - self.start) * self.curve.at(ms / self.duration)
    }

    /// Ce qu'il faut garder pour interrompre le geste à `ms`.
    pub fn resume_at(&self, ms: f64) -> Resume {
        Resume { distance: self.distance_at(ms), from_end: self.from_end }
    }

    /// Le geste est fini à `ms`.
    pub fn is_done_at(&self, ms: f64) -> bool {
        ms >= self.duration
    }

    /// La découpe de la surface pour une distance `d` : quatre points, le
    /// polygone à garder. Depuis le haut gauche c'est un triangle (deux points
    /// confondus) ; depuis le bas droite, il laisse le coin coupé dehors.
    /// Les points débordent de la surface : c'est voulu, son bord les arrête.
    pub fn clip(&self, d: f64) -> [Point; 4] {
        let (w, h, c) = (self.width, self.height, self.chamfer);
        if self.from_end {
            [Point { x: w, y: h - c }, Point { x: w, y: h - d }, Point { x: w - d, y: h }, Point { x: w - c, y: h }]
        } else {
            [Point { x: 0.0, y: 0.0 }, Point { x: d, y: 0.0 }, Point { x: 0.0, y: d }, Point { x: 0.0, y: 0.0 }]
        }
    }

    /// Le trait de lumière pour une distance `d` : les deux bouts de son axe
    /// sur les bords de la surface, prolongés au besoin hors d'elle. Il est
    /// dessiné [`FRONT_INSET`] point en deçà du bord de la découpe, sur
    /// [`FRONT_THICKNESS`] d'épaisseur. Pas de trait à la fermeture.
    pub fn beam(&self, d: f64) -> [Point; 2] {
        // Le centre recule de l'encart sur chaque axe : la distance x + y, de deux fois.
        let e = d - 2.0 * FRONT_INSET;
        if self.from_end {
            [Point { x: self.width, y: self.height - e }, Point { x: self.width - e, y: self.height }]
        } else {
            [Point { x: e, y: 0.0 }, Point { x: 0.0, y: e }]
        }
    }

    /// L'opacité à `ms` : celle du trait à l'ouverture, celle de la surface
    /// entière à la fermeture. Pleine jusqu'à la moitié du temps, puis nulle à
    /// la fin, en ligne droite.
    pub fn fade_at(&self, ms: f64) -> f64 {
        let p = (ms / self.duration).clamp(0.0, 1.0);
        if p <= FRONT_FADE_FROM { 1.0 } else { (1.0 - p) / (1.0 - FRONT_FADE_FROM) }
    }

    /// L'arrivée d'un élément de la surface, au passage du front. À n'appliquer
    /// qu'à une ouverture neuve (pas après une reprise), aux
    /// [`ITEMS_MAX`] premiers éléments.
    pub fn item(&self, area: Area) -> Entrance {
        let sum = self.width + self.height;
        let ahead = if self.from_end { sum - area.x - area.y - area.width - area.height } else { area.x + area.y };
        let s = if self.from_end { ITEMS_SHIFT } else { -ITEMS_SHIFT };
        Entrance {
            delay: (ahead / sum).max(0.0) * self.duration * ITEMS_DELAY_SHARE,
            duration: ITEMS_DURATION,
            shift: Point { x: s, y: s },
            curve: ITEMS_CURVE,
        }
    }
}

/// Le sens d'un passage : plus loin (de la droite), ou retour (de la gauche).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Direction {
    #[default]
    Forward,
    Back,
}

impl Direction {
    fn sign(self) -> f64 {
        if self == Direction::Forward { 1.0 } else { -1.0 }
    }
}

/// L'arrivée du `index`-ième élément d'une liste, décalé de `shift` points
/// (0 : un simple fondu) et retardé de `delay` en plus. `None` au-delà de
/// [`CASCADE_MAX`] éléments : ils sont là d'office.
pub fn cascade_item(index: usize, direction: Direction, shift: f64, delay: f64) -> Option<Entrance> {
    (index < CASCADE_MAX).then(|| Entrance {
        delay: delay + (index as f64 * CASCADE_STEP).min(CASCADE_MAX_DELAY),
        duration: CASCADE_DURATION,
        shift: Point { x: shift * direction.sign(), y: 0.0 },
        curve: CASCADE_CURVE,
    })
}

/// Une liste ou des résultats qui arrivent seuls.
pub fn list_item(index: usize) -> Option<Entrance> {
    cascade_item(index, Direction::Forward, CASCADE_SHIFT, 0.0)
}

/// Le contenu neuf d'une page, d'un onglet, d'un sous-menu.
pub fn swap_item(index: usize, direction: Direction) -> Option<Entrance> {
    cascade_item(index, direction, SWAP_ENTER_SHIFT, SWAP_ENTER_DELAY)
}

/// L'ancien contenu d'un passage à `ms` : opacité et décalage. Il est retiré à
/// [`SWAP_LEAVE_DURATION`].
pub fn swap_leaving_at(ms: f64, direction: Direction) -> (f64, Point) {
    let p = (ms / SWAP_LEAVE_DURATION).clamp(0.0, 1.0);
    (1.0 - p, Point { x: -SWAP_LEAVE_SHIFT * direction.sign() * p, y: 0.0 })
}

/// Un trajet simple d'une valeur à une autre : la taille d'une surface pendant
/// un passage, une hauteur qui se déplie, le repère qui glisse.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Travel {
    pub from: f64,
    pub to: f64,
    pub duration: f64,
    pub curve: Curve,
}

impl Travel {
    pub fn at(&self, ms: f64) -> f64 {
        self.from + (self.to - self.from) * self.curve.at(ms / self.duration)
    }
}

/// La taille d'une surface pendant un passage. `None` : l'écart est d'un point
/// au plus, elle change sans animation.
pub fn swap_size(from: f64, to: f64) -> Option<Travel> {
    ((to - from).abs() > SWAP_SIZE_THRESHOLD).then_some(Travel { from, to, duration: SWAP_DURATION, curve: SWAP_CURVE })
}

/// La hauteur d'un détail qui se déplie (`open`) ou se replie. `full` : sa
/// hauteur entière ; `current` : celle du moment (0 ou `full` au repos, une
/// valeur entre les deux après une interruption). L'opacité est la part
/// découverte, `hauteur / full`. À l'ouverture neuve, ses éléments arrivent en
/// fondu : `cascade_item(i, _, 0.0, EXPAND_ENTER_DELAY)`.
pub fn expand(open: bool, full: f64, current: f64) -> Travel {
    if open {
        Travel { from: current, to: full, duration: EXPAND_OPEN, curve: EXPAND_OPEN_CURVE }
    } else {
        Travel { from: current, to: 0.0, duration: EXPAND_CLOSE, curve: EXPAND_CLOSE_CURVE }
    }
}

/// Un bord du repère de sélection (x, y, largeur ou hauteur). La première pose
/// et un repère qui ne bouge pas : sans animation.
pub fn marker(from: f64, to: f64) -> Travel {
    Travel { from, to, duration: MARKER_DURATION, curve: MARKER_CURVE }
}

/// Le bloc à la connexion : le trait traverse la coupe (`feu` de 0 à 1), puis
/// les moitiés s'écartent (`ouv`). `beam`, `opening` : les valeurs du moment ;
/// un geste repris ne dure que ce qui reste. Mouvement réduit : le trait est
/// allumé d'un coup et l'image vient en fondu ([`BLOCK_REDUCED_OPEN`]).
pub fn block_open(beam: f64, opening: f64) -> (Travel, Travel) {
    (
        Travel { from: beam, to: 1.0, duration: BLOCK_BEAM * (1.0 - beam), curve: CURVE_BEAM },
        Travel { from: opening, to: 1.0, duration: BLOCK_OPEN * (1.0 - opening), curve: CURVE_SPLIT },
    )
}

/// Le bloc à la fin de la session : les moitiés se rejoignent, puis le trait s'éteint.
pub fn block_close(opening: f64, beam: f64) -> (Travel, Travel) {
    (
        Travel { from: opening, to: 0.0, duration: BLOCK_CLOSE * opening.max(BLOCK_CLOSE_MIN_SHARE), curve: CURVE_JOIN },
        Travel { from: beam, to: 0.0, duration: BLOCK_BEAM_OFF, curve: CURVE_OUT },
    )
}

#[cfg(test)]
mod tests;
