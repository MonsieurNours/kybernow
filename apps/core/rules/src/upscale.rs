//! Agrandir l'image reçue (docs/agrandissement.md) : ce que l'interface en
//! montre sans le cœur. La règle entière, celle d'une session, est
//! `kybernow_core::upscale`, qui part d'ici.

/// Netteté d'office, en %.
pub const DEFAULT_SHARPNESS: u8 = 40;
/// En dessous, l'image est simplement étirée : l'agrandissement durcit les
/// contours sans rien rendre (mesuré, lettres et jeux).
pub const MIN_RATIO: f64 = 1.2;
/// Pareil pour une image déjà en 4K : ses lettres ont deux pixels par point,
/// les étirer suffit, et l'agrandir coûte le plus cher.
const MIN_RATIO_DENSE: f64 = 1.5;
/// Le plus petit côté d'une telle image.
const DENSE: u32 = 2000;

/// Allumé pour cet ordinateur ? `choice` : ce que la personne a choisi
/// elle-même. Sinon, selon le profil (`jeu`, `bureau`, `max`, `auto`) : allumé,
/// sauf en Jeu, où le délai passe avant la netteté, et quand on ne le connaît
/// pas. Sur batterie (`battery`), éteint : le délai et l'autonomie d'abord.
pub fn on(choice: Option<bool>, profile: Option<&str>, battery: bool) -> bool {
    choice.unwrap_or_else(|| !battery && matches!(profile, Some("bureau" | "max" | "auto")))
}

/// De combien une image de `from` pixels grandit dans `to` ; ses proportions
/// sont gardées, au pixel près.
pub fn ratio(from: (u32, u32), to: (u32, u32)) -> f64 {
    let side = |from: u32, to: u32| f64::from(to) / f64::from(from.max(1));
    side(from.0, to.0).min(side(from.1, to.1))
}

/// Assez pour que l'agrandir vaille mieux que l'étirer.
pub fn worth(from: (u32, u32), to: (u32, u32)) -> bool {
    ratio(from, to) >= if from.0.min(from.1) >= DENSE { MIN_RATIO_DENSE } else { MIN_RATIO }
}
