//! Un envoi de fichiers comme en fait Linux : TCP Cubic sans rythme d'envoi.
//! Il part par paquets de dix à chaque accusé, remplit la file jusqu'à perdre,
//! recule, et recommence. Le voisin en QUIC (`voisin=1`) étale ses
//! envois et laisse bien plus de place.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::network::Path;

const SEGMENT: usize = 1472;
/// Envoyés d'un coup (GSO).
const BURST: u64 = 10;

pub struct Tcp {
    /// Ce qu'il garde de sa fenêtre à une perte : 0,7 ; bien moins quand Linux
    /// perd des paquets en série.
    keeps: f64,
    window: f64,
    threshold: f64,
    flying: u64,
    /// Accusés et pertes à venir : quand, et s'il est arrivé.
    back: VecDeque<(Instant, bool)>,
    /// Cubic : la fenêtre au dernier recul, et quand.
    last_max: f64,
    epoch: Instant,
    /// Un seul recul par aller-retour.
    until: Instant,
    pub received: u64,
}

impl Tcp {
    pub fn new(start: Instant, keeps: f64) -> Self {
        Self {
            keeps,
            window: 10.0, threshold: f64::MAX, flying: 0, back: VecDeque::new(), last_max: 0.0, epoch: start,
            until: start, received: 0,
        }
    }

    pub fn next(&self) -> Option<Instant> {
        self.back.front().map(|(t, _)| *t)
    }

    pub fn run(&mut self, now: Instant, path: &mut Path, one_way: Duration) {
        while let Some(&(at, arrived)) = self.back.front()
            && at <= now
        {
            self.back.pop_front();
            self.flying -= 1;
            if arrived {
                self.received += SEGMENT as u64;
                if self.window < self.threshold {
                    self.window += 1.0;
                } else {
                    let t = (now - self.epoch).as_secs_f64();
                    let k = (self.last_max * (1.0 - self.keeps) / 0.4).cbrt();
                    let goal = 0.4 * (t - k).powi(3) + self.last_max;
                    self.window += ((goal - self.window) / self.window).clamp(0.01, 0.5);
                }
            } else if now >= self.until {
                self.last_max = self.window;
                self.window = (self.window * self.keeps).max(2.0);
                self.threshold = self.window;
                self.epoch = now;
                self.until = now + 3 * one_way;
            }
        }
        while self.flying + BURST <= self.window as u64 {
            for _ in 0..BURST {
                let at = path.arrival(now, SEGMENT, true);
                // Une perte se voit aux accusés de ce qui suit.
                let seen = at.unwrap_or(now + 2 * one_way + path.waits(now)) + one_way;
                let place = self.back.partition_point(|(t, _)| *t <= seen);
                self.back.insert(place, (seen, at.is_some()));
                self.flying += 1;
            }
        }
    }
}
