// Produit par brand/v3/tools/generer.mjs depuis brand/v3/source : ne pas retoucher à la main.
//
// Durées (ms), distances (points) et courbes du mouvement (`motion` et `curves` de jetons.json).

use super::Curve;

/// Ce qui arrive : ouvrir, passer, déplier, repère, cascade.
pub const CURVE_OUT: Curve = Curve { x1: 0.2, y1: 0.9, x2: 0.1, y2: 1.0 };
/// Ce qui part : fermer, replier.
pub const CURVE_SYM: Curve = Curve { x1: 0.6, y1: 0.0, x2: 0.2, y2: 1.0 };
/// Le trait de lumière traverse la coupe du bloc.
pub const CURVE_BEAM: Curve = Curve { x1: 0.3, y1: 0.0, x2: 0.5, y2: 1.0 };
/// Les moitiés du bloc s'écartent.
pub const CURVE_SPLIT: Curve = Curve { x1: 0.5, y1: 0.04, x2: 0.36, y2: 1.0 };
/// Les moitiés du bloc se rejoignent.
pub const CURVE_JOIN: Curve = Curve { x1: 0.35, y1: 0.0, x2: 0.2, y2: 1.0 };
/// La lumière qui passe dans la coupe pendant une connexion.
pub const CURVE_WAIT: Curve = Curve { x1: 0.45, y1: 0.0, x2: 0.55, y2: 1.0 };

pub const OPEN_MIN: f64 = 250.0;
pub const OPEN_PER_POINT: f64 = 0.11;
pub const OPEN_MAX: f64 = 420.0;
pub const OPEN_CURVE: Curve = CURVE_OUT;
pub const OPEN_START_ALONE: f64 = 44.0;
pub const OPEN_START_MIN: f64 = 36.0;
pub const OPEN_START_SHARE: f64 = 0.55;
pub const ITEMS_DURATION: f64 = 260.0;
pub const ITEMS_DELAY_SHARE: f64 = 0.42;
pub const ITEMS_SHIFT: f64 = 7.0;
pub const ITEMS_MAX: usize = 40;
pub const ITEMS_CURVE: Curve = CURVE_OUT;
pub const CLOSE_DURATION: f64 = 170.0;
pub const CLOSE_CURVE: Curve = CURVE_SYM;
pub const CLOSE_END_SHARE: f64 = 0.6;
pub const SWAP_DURATION: f64 = 260.0;
pub const SWAP_CURVE: Curve = CURVE_OUT;
pub const SWAP_LEAVE_DURATION: f64 = 90.0;
pub const SWAP_LEAVE_SHIFT: f64 = 18.0;
pub const SWAP_SIZE_THRESHOLD: f64 = 1.0;
pub const SWAP_ENTER_DELAY: f64 = 12.0;
pub const SWAP_ENTER_SHIFT: f64 = 10.0;
pub const EXPAND_OPEN: f64 = 260.0;
pub const EXPAND_OPEN_CURVE: Curve = CURVE_OUT;
pub const EXPAND_CLOSE: f64 = 170.0;
pub const EXPAND_CLOSE_CURVE: Curve = CURVE_SYM;
pub const EXPAND_ENTER_DELAY: f64 = 40.0;
pub const MARKER_DURATION: f64 = 240.0;
pub const MARKER_CURVE: Curve = CURVE_OUT;
pub const CASCADE_DURATION: f64 = 240.0;
pub const CASCADE_CURVE: Curve = CURVE_OUT;
pub const CASCADE_STEP: f64 = 22.0;
pub const CASCADE_MAX_DELAY: f64 = 220.0;
pub const CASCADE_SHIFT: f64 = 14.0;
pub const CASCADE_MAX: usize = 24;
pub const REDUCED_OPEN: f64 = 120.0;
pub const REDUCED_CLOSE: f64 = 90.0;
pub const FRONT_THICKNESS: f64 = 2.0;
pub const FRONT_INSET: f64 = 1.0;
pub const FRONT_FADE_FROM: f64 = 0.5;
pub const BLOCK_BEAM: f64 = 360.0;
pub const BLOCK_OPEN: f64 = 690.0;
pub const BLOCK_CLOSE: f64 = 640.0;
pub const BLOCK_CLOSE_MIN_SHARE: f64 = 0.3;
pub const BLOCK_BEAM_OFF: f64 = 360.0;
pub const BLOCK_REDUCED_BEAM: f64 = 0.0;
pub const BLOCK_REDUCED_OPEN: f64 = 220.0;
pub const BLOCK_REDUCED_CLOSE: f64 = 200.0;
pub const BLOCK_WAKE: f64 = 700.0;
pub const BLOCK_CROSSFADE: f64 = 420.0;
pub const STEPS_LOOP: f64 = 1600.0;
pub const STEPS_PASS: f64 = 0.82;
pub const STEPS_CURVE: Curve = CURVE_WAIT;
pub const STEPS_NEXT: f64 = 240.0;
pub const STEPS_BEAM: f64 = 260.0;
pub const STEPS_FIRST_BEAM: f64 = 200.0;
pub const STEPS_END: f64 = 120.0;
pub const STEPS_HOLD: f64 = 180.0;
pub const STEPS_SLOW: f64 = 8000.0;
pub const STEPS_NOTE: f64 = 300.0;
pub const COMPONENT_HOVER: f64 = 200.0;
pub const COMPONENT_ENTER: f64 = 320.0;
