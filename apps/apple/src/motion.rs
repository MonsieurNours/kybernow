//! Le mouvement de l'interface 0.90 pour les apps Apple (docs/mouvement.md ;
//! calcul : `kybernow_core::rules::motion`). Swift demande un plan au départ
//! du geste (`kn_front_open`, `kn_front_close`), le garde, puis lit la valeur
//! du moment : tout tient sur la pile, l'appel ne se mesure pas.

use kybernow_core::rules::motion::{self, Area, Direction, Front, Resume};

/// Le plan d'un front à 45° sur une surface. Durée en millisecondes,
/// distances en points ; `x1`…`y2` : la courbe.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct KnFront {
    pub width: f64,
    pub height: f64,
    pub chamfer: f64,
    pub start: f64,
    pub end: f64,
    pub duration: f64,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    /// Le front part du coin bas droit, sinon du haut gauche.
    pub from_end: bool,
    pub opening: bool,
}

/// Où en est un élément : son opacité, et le décalage qui lui reste.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct KnArrival {
    pub opacity: f64,
    pub dx: f64,
    pub dy: f64,
}

/// Un rectangle dans le repère de la surface.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct KnArea {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

const HERE: KnArrival = KnArrival { opacity: 1.0, dx: 0.0, dy: 0.0 };

impl From<KnArea> for Area {
    fn from(a: KnArea) -> Area {
        Area { x: a.x, y: a.y, width: a.width, height: a.height }
    }
}

impl From<Front> for KnFront {
    fn from(f: Front) -> KnFront {
        KnFront {
            width: f.width,
            height: f.height,
            chamfer: f.chamfer,
            start: f.start,
            end: f.end,
            duration: f.duration,
            x1: f.curve.x1,
            y1: f.curve.y1,
            x2: f.curve.x2,
            y2: f.curve.y2,
            from_end: f.from_end,
            opening: f.opening,
        }
    }
}

impl From<KnFront> for Front {
    fn from(f: KnFront) -> Front {
        Front {
            width: f.width,
            height: f.height,
            chamfer: f.chamfer,
            from_end: f.from_end,
            opening: f.opening,
            start: f.start,
            end: f.end,
            duration: f.duration,
            curve: motion::Curve { x1: f.x1, y1: f.y1, x2: f.x2, y2: f.y2 },
        }
    }
}

fn direction(back: bool) -> Direction {
    if back { Direction::Back } else { Direction::Forward }
}

/// La commande et le geste repris, tels que Swift les donne : `command` nul :
/// aucune ; `resume` nul : un geste neuf, sinon le plan interrompu et l'instant
/// où il l'a été.
unsafe fn given(command: *const KnArea, resume: *const KnFront, resume_ms: f64) -> (Option<Area>, Option<Resume>) {
    let command = unsafe { command.as_ref() }.map(|a| Area::from(*a));
    let resume = unsafe { resume.as_ref() }.map(|f| Front::from(*f).resume_at(resume_ms));
    (command, resume)
}

/// Ouvre une surface de `width` × `height`, de coin coupé `chamfer`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_front_open(
    width: f64,
    height: f64,
    chamfer: f64,
    command: *const KnArea,
    resume: *const KnFront,
    resume_ms: f64,
) -> KnFront {
    let (command, resume) = unsafe { given(command, resume, resume_ms) };
    Front::open(width, height, chamfer, command, resume, None).into()
}

/// La referme vers `command`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kn_front_close(
    width: f64,
    height: f64,
    chamfer: f64,
    command: *const KnArea,
    resume: *const KnFront,
    resume_ms: f64,
) -> KnFront {
    let (command, resume) = unsafe { given(command, resume, resume_ms) };
    Front::close(width, height, chamfer, command, resume).into()
}

/// La distance du front à `ms` du début.
#[unsafe(no_mangle)]
pub extern "C" fn kn_front_distance(front: KnFront, ms: f64) -> f64 {
    Front::from(front).distance_at(ms)
}

/// L'opacité du trait (ouverture) ou de la surface (fermeture) à `ms`.
#[unsafe(no_mangle)]
pub extern "C" fn kn_front_fade(front: KnFront, ms: f64) -> f64 {
    Front::from(front).fade_at(ms)
}

/// L'arrivée d'un élément de la surface, à `ms`.
#[unsafe(no_mangle)]
pub extern "C" fn kn_front_item(front: KnFront, area: KnArea, ms: f64) -> KnArrival {
    let (opacity, p) = Front::from(front).item(area.into()).at(ms);
    KnArrival { opacity, dx: p.x, dy: p.y }
}

/// L'arrivée du `index`-ième élément d'une liste (`swap` faux) ou du contenu
/// neuf d'une page (`swap` vrai), à `ms`. Au-delà des premiers : déjà là.
#[unsafe(no_mangle)]
pub extern "C" fn kn_cascade_item(index: usize, swap: bool, back: bool, ms: f64) -> KnArrival {
    let entrance = if swap { motion::swap_item(index, direction(back)) } else { motion::list_item(index) };
    entrance.map_or(HERE, |e| {
        let (opacity, p) = e.at(ms);
        KnArrival { opacity, dx: p.x, dy: p.y }
    })
}

/// Un élément d'un détail qui se déplie, à `ms` : un fondu, sans décalage.
#[unsafe(no_mangle)]
pub extern "C" fn kn_expand_item(index: usize, ms: f64) -> KnArrival {
    motion::cascade_item(index, Direction::Forward, 0.0, motion::values::EXPAND_ENTER_DELAY).map_or(HERE, |e| {
        let (opacity, p) = e.at(ms);
        KnArrival { opacity, dx: p.x, dy: p.y }
    })
}

/// L'ancien contenu d'une page qui part, à `ms`.
#[unsafe(no_mangle)]
pub extern "C" fn kn_swap_leaving(back: bool, ms: f64) -> KnArrival {
    let (opacity, p) = motion::swap_leaving_at(ms, direction(back));
    KnArrival { opacity, dx: p.x, dy: p.y }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le plan passe par le pont sans rien perdre, reprise comprise.
    #[test]
    fn round_trip() {
        let command = KnArea { x: 200.0, y: -40.0, width: 60.0, height: 30.0 };
        let open = unsafe { kn_front_open(300.0, 220.0, 16.0, &command, std::ptr::null(), 0.0) };
        let direct = Front::open(300.0, 220.0, 16.0, Some(command.into()), None, None);
        assert_eq!(Front::from(open), direct);
        assert_eq!(kn_front_distance(open, 90.0), direct.distance_at(90.0));
        let close = unsafe { kn_front_close(300.0, 220.0, 16.0, &command, &open, 90.0) };
        assert_eq!(close.start, direct.distance_at(90.0));
        assert_eq!(close.from_end, open.from_end);
        assert_eq!(kn_cascade_item(200, false, false, 0.0).opacity, 1.0);
        assert_eq!(kn_front_item(open, KnArea { x: 0.0, y: 0.0, width: 10.0, height: 10.0 }, 1e4).dx, 0.0);
    }
}
