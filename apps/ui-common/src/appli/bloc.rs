//! Où se tient le bloc de l'ordinateur, écran par écran (places des maquettes, en points).

use crate::vues::{self, Place as Device};
use kybernow_rules::block::{Block, Place, Shape, Tint};

/// La petite place au-dessus des titres, la grande sans eux.
pub fn home(d: Device, _size: (f32, f32), wide: bool) -> Place {
    let (x, y, side) = match (d, wide) {
        (Device::Desk, false) => (232.0, 250.0, 318.0),
        (Device::Desk, true) => (296.0, 334.0, 430.0),
        (_, false) => (384.0, 326.0, 440.0),
        (_, true) => (440.0, 470.0, 580.0),
    };
    Place { x, y, side }
}

/// À la télé, le bloc approche quand « Se connecter » a le foyer, et monte avec la page.
pub fn near(p: Place, near: bool, low: bool) -> Place {
    let up = if low { 330.0 } else { 0.0 };
    if near { Place { x: p.x, y: p.y - 4.0 - up, side: p.side * 1.04 } } else { Place { y: p.y - up, ..p } }
}

pub fn tint(t: vues::Tint) -> Tint {
    match t {
        vues::Tint::Spectre => Tint::Spectre,
        vues::Tint::Glacier => Tint::Glacier,
        vues::Tint::Rubis => Tint::Rubis,
    }
}

pub fn new(d: Device, size: (f32, f32)) -> Block {
    let mut b = Block::new(Shape::Block, Tint::Spectre, d != Device::Desk, home(d, size, false));
    b.set_surface(size.0 as f64, size.1 as f64, 1.0);
    if d != Device::Desk {
        b.set_place(near(home(d, size, false), true, false));
    }
    b
}
