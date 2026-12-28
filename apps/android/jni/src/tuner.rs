//! La taille du tampon de sortie du son (`audio.rs`) : le calcul seul, essayé hors d'Android.

use std::sync::atomic::{AtomicI32, AtomicI64, Ordering};

/// Le tampon d'AAudio au plus court que la sortie tient (la méthode conseillée par Android) : deux salves au départ,
/// une de plus à chaque nouvelle coupure, jamais au-delà de sa capacité. Les coupures du démarrage ([`WARM_UP_SECONDS`])
/// ne le laissent pas long jusqu'à la fin : après [`CALM_SECONDS`] sans coupure, une salve de moins. Une taille qui a
/// coupé ensuite n'est plus jamais reprise. Appelé du rappel temps réel : des atomiques.
#[derive(Default)]
pub struct Tuner {
    /// Coupures déjà comptées.
    seen: AtomicI32,
    /// Images audio jouées, en tout et depuis la dernière coupure ou le dernier changement.
    played: AtomicI64,
    calm: AtomicI64,
    /// La plus grande taille qui a coupé, le démarrage passé.
    failed: AtomicI32,
}

/// Le tampon de départ, en salves.
pub const BURSTS: i32 = 2;
/// Calme demandé avant de raccourcir le tampon.
pub const CALM_SECONDS: i64 = 20;
/// Le démarrage : le décodeur s'ouvre, le jeu se charge ; ses coupures ne disent rien de l'appareil.
pub const WARM_UP_SECONDS: i64 = 10;

impl Tuner {
    /// La taille à demander au départ (`None` : la sortie ne dit pas sa salve, on n'y touche pas).
    pub fn first(burst: i32, capacity: i32) -> Option<i32> {
        (burst > 0).then(|| burst.saturating_mul(BURSTS).min(capacity.max(burst)))
    }

    /// La taille à demander après `xruns` coupures en tout et `frames` images audio de plus (`None` : rien à changer).
    pub fn next(&self, xruns: i32, size: i32, burst: i32, capacity: i32, frames: i32, rate: i32) -> Option<i32> {
        if burst <= 0 {
            return None;
        }
        let rate = i64::from(rate.max(1));
        let played = self.played.load(Ordering::Relaxed) + i64::from(frames.max(0));
        self.played.store(played, Ordering::Relaxed);
        if xruns > self.seen.swap(xruns, Ordering::Relaxed) {
            self.calm.store(0, Ordering::Relaxed);
            if played > WARM_UP_SECONDS * rate {
                self.failed.fetch_max(size, Ordering::Relaxed);
            }
            return (size < capacity).then(|| size.saturating_add(burst).min(capacity));
        }
        let calm = self.calm.load(Ordering::Relaxed) + i64::from(frames.max(0));
        self.calm.store(calm, Ordering::Relaxed);
        let shorter = (size - burst).max(burst.saturating_mul(BURSTS));
        if calm < CALM_SECONDS * rate || shorter >= size || shorter <= self.failed.load(Ordering::Relaxed) {
            return None;
        }
        self.calm.store(0, Ordering::Relaxed);
        Some(shorter)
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

    /// Des secondes de son, par salves de 192 : combien de tailles demandées.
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

    /// Une taille qui coupe après le démarrage n'est plus jamais reprise : une coupure de plus au pire, pas une par essai.
    #[test]
    fn une_taille_qui_a_coupe_n_est_plus_reprise() {
        let (t, mut size) = (Tuner::default(), 384);
        size = t.next(1, size, 192, 960, 192, 48_000).unwrap();
        play(&t, 21, 1, &mut size);
        assert_eq!(size, 384);
        size = t.next(2, size, 192, 960, 192, 48_000).unwrap();
        assert_eq!(size, 576);
        assert_eq!(play(&t, 3600, 2, &mut size), 0);
    }

    /// Un appareil faible : sous trois salves, une coupure toutes les 50 s. Une heure ne lui en coûte pas plus qu'un tampon
    /// qui ne redescend jamais.
    #[test]
    fn un_appareil_faible_ne_coupe_pas_plus_qu_avant() {
        let (t, mut size, mut xruns) = (Tuner::default(), 384, 0);
        for k in 1..=3600 * 250 {
            if size < 576 && k % (50 * 250) == 0 {
                xruns += 1;
            }
            if let Some(n) = t.next(xruns, size, 192, 960, 192, 48_000) {
                size = n;
            }
        }
        assert_eq!((xruns, size), (1, 576));
    }
}
