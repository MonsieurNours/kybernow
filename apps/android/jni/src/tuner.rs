//! La taille du tampon de sortie du son (`audio.rs`) : le calcul seul, essayé hors d'Android.

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, AtomicU32, Ordering};

/// Le tampon d'AAudio au plus court que la sortie tient (la méthode conseillée par Android) : deux salves au départ,
/// une de plus à chaque nouvelle coupure, jamais au-delà de sa capacité. Des coupures passagères (démarrage, image
/// lourde) ne le laissent pas long jusqu'à la fin : après [`CALM_SECONDS`] sans coupure, une salve de moins. Une coupure
/// après une descente rend la salve et double l'attente avant la suivante. Appelé du rappel temps réel : des atomiques.
#[derive(Default)]
pub struct Tuner {
    /// Coupures déjà comptées.
    seen: AtomicI32,
    /// Images audio jouées depuis la dernière coupure ou le dernier changement.
    calm: AtomicI64,
    /// Descentes regrettées : l'attente double à chacune, au plus [`MAX_DOUBLINGS`] fois.
    regrets: AtomicU32,
    /// La dernière descente n'a pas encore tenu l'attente demandée.
    lowered: AtomicBool,
}

/// Le tampon de départ, en salves.
pub const BURSTS: i32 = 2;
/// Calme demandé avant de raccourcir le tampon.
pub const CALM_SECONDS: i64 = 20;
const MAX_DOUBLINGS: u32 = 5;

impl Tuner {
    /// La taille à demander au départ (`None` : la sortie ne dit pas sa salve, on n'y touche pas).
    pub fn first(burst: i32, capacity: i32) -> Option<i32> {
        (burst > 0).then(|| burst.saturating_mul(BURSTS).min(capacity.max(burst)))
    }

    /// La taille à demander après `xruns` coupures en tout et `played` images audio de plus (`None` : rien à changer).
    pub fn next(&self, xruns: i32, size: i32, burst: i32, capacity: i32, played: i32, rate: i32) -> Option<i32> {
        if burst <= 0 {
            return None;
        }
        if xruns > self.seen.swap(xruns, Ordering::Relaxed) {
            self.calm.store(0, Ordering::Relaxed);
            if self.lowered.swap(false, Ordering::Relaxed) {
                let regrets = self.regrets.load(Ordering::Relaxed);
                self.regrets.store((regrets + 1).min(MAX_DOUBLINGS), Ordering::Relaxed);
            }
            return (size < capacity).then(|| size.saturating_add(burst).min(capacity));
        }
        let calm = self.calm.load(Ordering::Relaxed) + i64::from(played.max(0));
        self.calm.store(calm, Ordering::Relaxed);
        let wanted = (CALM_SECONDS * i64::from(rate.max(1))) << self.regrets.load(Ordering::Relaxed);
        if calm < wanted {
            return None;
        }
        self.calm.store(0, Ordering::Relaxed);
        let shorter = (size - burst).max(burst.saturating_mul(BURSTS));
        // Cette taille a tenu : une coupure bien plus tard n'est pas la faute de la descente.
        self.lowered.store(shorter < size, Ordering::Relaxed);
        (shorter < size).then_some(shorter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffer_starts_at_two_bursts() {
        assert_eq!(Tuner::first(192, 3072), Some(384));
        // Une sortie dont la capacité tient à peine une salve et demie : jamais au-delà.
        assert_eq!(Tuner::first(1024, 1536), Some(1536));
        assert_eq!(Tuner::first(0, 1536), None);
    }

    #[test]
    fn buffer_grows_one_burst_per_underrun() {
        let t = Tuner::default();
        assert_eq!(t.next(0, 384, 192, 960, 192, 48_000), None);
        assert_eq!(t.next(1, 384, 192, 960, 192, 48_000), Some(576));
        // La même coupure ne compte qu'une fois.
        assert_eq!(t.next(1, 576, 192, 960, 192, 48_000), None);
        assert_eq!(t.next(3, 576, 192, 960, 192, 48_000), Some(768));
        assert_eq!(t.next(4, 900, 192, 960, 192, 48_000), Some(960));
        assert_eq!(t.next(5, 960, 192, 960, 192, 48_000), None);
    }

    /// Dix secondes de son, par salves de 192 : les tailles demandées.
    fn play(t: &Tuner, seconds: i32, xruns: i32, size: &mut i32) -> usize {
        let mut changes = 0;
        for _ in 0..seconds * 250 {
            if let Some(n) = t.next(xruns, *size, 192, 960, 192, 48_000) {
                *size = n;
                changes += 1;
            }
        }
        changes
    }

    /// Les coupures du démarrage ne laissent plus le son en retard jusqu'à la fin de la session.
    #[test]
    fn le_tampon_redescend_apres_les_coupures_du_depart() {
        let (t, mut size) = (Tuner::default(), 384);
        for x in 1..=3 {
            size = t.next(x, size, 192, 960, 192, 48_000).unwrap();
        }
        assert_eq!(size, 960);
        play(&t, 61, 3, &mut size);
        assert_eq!(size, 384);
        // Jamais sous deux salves.
        assert_eq!(play(&t, 120, 3, &mut size), 0);
    }

    /// Une sortie qui ne tient pas la taille plus courte : la salve est rendue, puis l'attente double.
    #[test]
    fn une_descente_regrettee_est_retentee_de_plus_en_plus_tard() {
        let (t, mut size) = (Tuner::default(), 576);
        t.next(1, 384, 192, 960, 192, 48_000);
        play(&t, 21, 1, &mut size);
        assert_eq!(size, 384);
        size = t.next(2, size, 192, 960, 192, 48_000).unwrap();
        assert_eq!(size, 576);
        assert_eq!(play(&t, 39, 2, &mut size), 0);
        assert_eq!(play(&t, 2, 2, &mut size), 1);
        assert_eq!(size, 384);
    }
}
