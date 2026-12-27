//! La taille du tampon de sortie du son (`audio.rs`) : le calcul seul, essayé hors d'Android.

use std::sync::atomic::{AtomicI32, Ordering};

/// Le tampon d'AAudio au plus court que la sortie tient (la méthode conseillée par Android) : deux salves au départ,
/// une de plus à chaque nouvelle coupure, jamais au-delà de sa capacité. Appelé du rappel temps réel : des atomiques.
#[derive(Default)]
pub struct Tuner {
    /// Coupures déjà comptées.
    seen: AtomicI32,
}

/// Le tampon de départ, en salves.
pub const BURSTS: i32 = 2;

impl Tuner {
    /// La taille à demander au départ (`None` : la sortie ne dit pas sa salve, on n'y touche pas).
    pub fn first(burst: i32, capacity: i32) -> Option<i32> {
        (burst > 0).then(|| burst.saturating_mul(BURSTS).min(capacity.max(burst)))
    }

    /// La taille à demander après `xruns` coupures en tout (`None` : rien de neuf, ou déjà à la capacité).
    pub fn next(&self, xruns: i32, size: i32, burst: i32, capacity: i32) -> Option<i32> {
        if xruns <= self.seen.swap(xruns, Ordering::Relaxed) || burst <= 0 || size >= capacity {
            return None;
        }
        Some(size.saturating_add(burst).min(capacity))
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
        assert_eq!(t.next(0, 384, 192, 960), None);
        assert_eq!(t.next(1, 384, 192, 960), Some(576));
        // La même coupure ne compte qu'une fois.
        assert_eq!(t.next(1, 576, 192, 960), None);
        assert_eq!(t.next(3, 576, 192, 960), Some(768));
        assert_eq!(t.next(4, 900, 192, 960), Some(960));
        assert_eq!(t.next(5, 960, 192, 960), None);
    }
}
