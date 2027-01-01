//! Agrandir l'image reçue (docs/agrandissement.md) : ce que l'interface en
//! montre sans le cœur. La règle entière, celle d'une session, est
//! `kybernow_core::upscale`, qui part d'ici.

use std::collections::BTreeSet;
use std::sync::Mutex;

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
/// elle-même, et qui gagne toujours. Sinon la valeur d'office du profil
/// ([`by_default`]), sauf si quelque chose la retient ([`held`]).
pub fn on(choice: Option<bool>, profile: Option<&str>, battery: bool, slow: bool) -> bool {
    choice.unwrap_or_else(|| by_default(profile) && held(choice, profile, battery, slow).is_none())
}

/// Selon le profil (`jeu`, `bureau`, `max`, `auto`, ou `console`) : allumé, sauf
/// en Jeu, où le délai passe avant la netteté, et quand on ne le connaît pas.
fn by_default(profile: Option<&str>) -> bool {
    matches!(profile, Some("bureau" | "max" | "auto" | "console"))
}

/// Ce qui éteint l'agrandissement alors que le profil l'allume et que la
/// personne n'a rien choisi : les réglages le disent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    /// Cet appareil n'a pas suivi, dans ce profil.
    Slow,
    /// Le délai et l'autonomie d'abord.
    Battery,
}

/// `battery` : l'appareil est sur batterie ; `slow` : une coupure est retenue
/// pour ce profil.
pub fn held(choice: Option<bool>, profile: Option<&str>, battery: bool, slow: bool) -> Option<Held> {
    if choice.is_some() || !by_default(profile) {
        return None;
    }
    if slow { Some(Held::Slow) } else { battery.then_some(Held::Battery) }
}

/// Les profils où cet appareil n'a pas suivi, sans que la personne ait rien
/// choisi : sans cela, les mêmes secondes lentes reviendraient à chaque session.
/// Une seule liste pour toute l'app, sessions et réglages.
pub struct Cuts {
    kept: Mutex<BTreeSet<String>>,
    save: Box<dyn Fn(Vec<String>) + Send + Sync>,
}

impl Cuts {
    /// `save` garde la liste à chaque changement, dans l'ordre.
    pub fn new(kept: impl IntoIterator<Item = String>, save: impl Fn(Vec<String>) + Send + Sync + 'static) -> Self {
        Self { kept: Mutex::new(kept.into_iter().collect()), save: Box::new(save) }
    }

    pub fn has(&self, profile: &str) -> bool {
        self.change(|k| (k.contains(profile), false))
    }

    /// La personne allume l'agrandissement, session ouverte ou non.
    pub fn forgive(&self, profile: &str) {
        self.change(|k| ((), k.remove(profile)));
    }

    /// Il vient de se couper, rien de choisi et hors batterie.
    pub fn add(&self, profile: &str) {
        self.change(|k| ((), k.insert(profile.to_string())));
    }

    fn change<T>(&self, f: impl FnOnce(&mut BTreeSet<String>) -> (T, bool)) -> T {
        let mut k = self.kept.lock().unwrap_or_else(|e| e.into_inner());
        let (out, changed) = f(&mut k);
        if changed {
            (self.save)(k.iter().cloned().collect());
        }
        out
    }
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
