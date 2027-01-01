//! Un encodeur sans image : ce qu'on lui demande et ce qu'il répond, comme celui
//! de la Station (`kn_recovery.h`, correctif 0060).

use std::time::{Duration, Instant};

/// L'encodeur : ce qu'on lui demande, comme `kn_recovery.h`.
pub struct Encoder {
    /// `Some(None)` : une image clé ; `Some(Some(n))` : rien après n.
    pending: Option<Option<u64>>,
    /// Dernière réparation : l'image, sa borne (`None` : clé), quand.
    last: Option<(u64, Option<u64>, Instant)>,
    pub keys: u32,
    invalidates: bool,
    all_alone: bool,
    key_weight: f64,
}

/// Ce dont l'image suivante dépend.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Frame {
    Key,
    /// Répare : rien de plus récent que cette image.
    Repair(u64),
    Next,
}

impl Encoder {
    pub fn new(invalidates: bool, all_alone: bool, key_weight: f64) -> Self {
        Self { pending: Some(None), last: None, keys: 0, invalidates, all_alone, key_weight }
    }

    /// L'image `id`, et son poids (`random` : entre 0 et 1).
    pub fn next(&mut self, now: Instant, id: u64, random: f64) -> (Frame, f64) {
        let weight = 0.85 + 0.3 * random;
        let frame = match self.pending.take() {
            _ if self.all_alone => return (Frame::Key, weight),
            Some(Some(bound)) if self.invalidates => Frame::Repair(bound),
            Some(_) => Frame::Key,
            None => return (Frame::Next, weight),
        };
        let bound = if let Frame::Repair(bound) = frame { Some(bound) } else { None };
        self.last = Some((id, bound, now));
        if frame == Frame::Key {
            self.keys += 1;
            return (frame, self.key_weight);
        }
        (frame, weight)
    }

    pub fn ask(&mut self, now: Instant, last_pts: Option<u64>) {
        if let (Some(pts), Some((image, bound, at))) = (last_pts, self.last)
            && now - at < Duration::from_millis(200)
            && pts < image
            && bound.is_none_or(|b| pts >= b)
        {
            return;
        }
        self.pending = Some(match (self.pending, last_pts) {
            (Some(None), _) | (_, None) => None,
            (Some(Some(a)), Some(b)) => Some(a.min(b)),
            (None, b) => b,
        });
    }
}
