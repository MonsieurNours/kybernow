// Produit par brand/v3/tools/generer.mjs depuis brand/v3/source : ne pas retoucher à la main.
//
// Couleurs, durées de la stèle et temps du démarrage (`tints`, `stele` et `startup` de jetons.json).

/// La teinte dans le cristal : Spectre, Glacier, Rubis (jamais vivante).
pub const DIVE: [[f64; 3]; 3] = [[0.5, 0.4, 1.0], [0.13, 0.6, 0.86], [0.0, 0.0, 0.0]];
pub const GROUND_LIGHT: [f64; 3] = [0.94902, 0.960784, 0.964706];
pub const GROUND_DARK: [f64; 3] = [0.019608, 0.027451, 0.039216];

pub const STELE_BEAM: f64 = 300.0;
pub const STELE_OPEN: f64 = 720.0;
pub const STELE_CLOSE: f64 = 560.0;
pub const STELE_BEAM_OFF: f64 = 300.0;

// Début et fin, en millisecondes depuis la première image de l'app.
pub const STARTUP_NORMAL_WAKE: (f64, f64) = (0.0, 200.0);
pub const STARTUP_NORMAL_BEAM: (f64, f64) = (90.0, 330.0);
pub const STARTUP_NORMAL_MOVE: (f64, f64) = (200.0, 560.0);
pub const STARTUP_NORMAL_PICTURE: (f64, f64) = (240.0, 600.0);
pub const STARTUP_NORMAL_HOME: (f64, f64) = (330.0, 640.0);
pub const STARTUP_FIRST_MOVE: (f64, f64) = (60.0, 420.0);
pub const STARTUP_FIRST_HOME: (f64, f64) = (200.0, 560.0);
pub const STARTUP_TITLE_WAKE: (f64, f64) = (0.0, 200.0);
pub const STARTUP_NORMAL_HOME_SHIFT: f64 = 10.0;
