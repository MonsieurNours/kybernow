//! Quand relire, par le relais, la Station d'un ordinateur « Hors de chez vous » : la même attente dans toutes les apps.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// Les lectures des Stations « Hors de chez vous » : pour chaque ordinateur, quand la dernière a répondu, et si c'était une
/// coupure. La boucle tourne sans cesse : sans cette mémoire, une coupure se redemanderait aussitôt.
#[derive(Debug, Default)]
pub struct FarLooks(BTreeMap<String, (Instant, bool)>);

impl FarLooks {
    /// Entre deux lectures coupées.
    const MISSED: Duration = Duration::from_secs(30);
    /// Entre deux lectures d'une mise à jour lancée d'ici.
    const FOLLOWED: Duration = Duration::from_secs(15);

    pub const fn new() -> Self {
        Self(BTreeMap::new())
    }

    /// Lire maintenant : c'est le moment (`due`, selon le cœur), ou une mise à jour lancée d'ici se suit.
    pub fn now(&self, id: &str, due: bool, follows: bool, now: Instant) -> bool {
        let pause = match self.0.get(id) {
            Some((at, true)) => Some((at, Self::MISSED)),
            Some((at, false)) if follows => Some((at, Self::FOLLOWED)),
            _ => None,
        };
        (due || follows) && pause.is_none_or(|(at, wait)| now.saturating_duration_since(*at) >= wait)
    }

    pub fn answered(&mut self, id: &str, missed: bool, now: Instant) {
        self.0.insert(id.into(), (now, missed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_coupure_ne_se_redemande_pas_a_chaque_tour() {
        for follows in [false, true] {
            let (mut looks, start) = (FarLooks::new(), Instant::now());
            let mut asked = 0;
            for turn in 0..10 {
                let now = start + Duration::from_millis(turn * 16);
                if looks.now("a", true, follows, now) {
                    asked += 1;
                    looks.answered("a", true, now);
                }
            }
            assert_eq!(asked, 1);
            assert!(looks.now("b", true, follows, start), "chaque ordinateur a son attente");
            assert!(!looks.now("a", true, follows, start + Duration::from_secs(29)) && looks.now("a", true, follows, start + Duration::from_secs(31)));
        }
        // Lue : la suite au cœur, sauf une mise à jour suivie, toutes les 15 s.
        let (mut looks, start) = (FarLooks::new(), Instant::now());
        looks.answered("a", false, start);
        assert!(!looks.now("a", false, false, start + Duration::from_secs(60)) && looks.now("a", true, false, start));
        assert!(!looks.now("a", false, true, start + Duration::from_secs(14)) && looks.now("a", false, true, start + Duration::from_secs(15)));
    }
}
