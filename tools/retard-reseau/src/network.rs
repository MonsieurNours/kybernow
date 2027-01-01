//! Le chemin entre la Station et l'app : pertes, rafales, arrêts, ligne étroite.
use std::time::{Duration, Instant};

/// xorshift : le même tirage pour tous les modes d'une graine.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        let mut rng = Self(0x9e37_79b9_7f4a_7c15 ^ (seed * 7919));
        for _ in 0..10 {
            rng.f();
        }
        rng
    }

    /// Entre 0 et 1.
    pub fn f(&mut self) -> f64 {
        let x = &mut self.0;
        *x ^= *x << 13;
        *x ^= *x >> 7;
        *x ^= *x << 17;
        (*x >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[derive(Clone, Copy)]
pub struct Net {
    pub rtt_ms: f64,
    /// Le chemin passe à cet aller-retour (ms) à cet instant (s ; 0 : jamais).
    pub longer_ms: f64,
    pub longer_at_s: f64,
    pub loss: f64,
    pub burst_every_s: f64,
    pub burst_ms: f64,
    pub stall_every_s: f64,
    pub stall_ms: f64,
    pub line_mbit: f64,
    pub line_queue_ms: f64,
    /// Place d'envoi du socket (octets) : la file de la ligne est alors sur
    /// l'ordinateur même. Pleine, elle retient la Station au lieu de jeter.
    pub send_buffer: f64,
}

/// Quelque chose qui revient au hasard, toutes les `every` secondes en moyenne.
struct Spell {
    every: f64,
    length: Duration,
    next: Option<Instant>,
}

impl Spell {
    fn new(start: Instant, every: f64, ms: f64, rng: &mut Rng) -> Self {
        let next = (every > 0.0).then(|| start + Duration::from_secs_f64(every * (0.5 + rng.f())));
        Self { every, length: Duration::from_secs_f64(ms / 1000.0), next }
    }

    /// La fin, si `now` est dedans.
    fn end(&mut self, now: Instant, rng: &mut Rng) -> Option<Instant> {
        let start = self.next?;
        if now >= start + self.length {
            self.next = Some(now + Duration::from_secs_f64(self.every * (0.5 + rng.f())));
            return None;
        }
        (now >= start).then_some(start + self.length)
    }
}

pub struct Path {
    net: Net,
    start: Instant,
    rng: Rng,
    line_free: Instant,
    burst: Spell,
    stall: Spell,
}

impl Path {
    pub fn new(net: Net, start: Instant, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let burst = Spell::new(start, net.burst_every_s, net.burst_ms, &mut rng);
        let stall = Spell::new(start, net.stall_every_s, net.stall_ms, &mut rng);
        Self { net, start, rng, line_free: start, burst, stall }
    }

    /// Ce que la file de la ligne fait attendre.
    pub fn waits(&self, now: Instant) -> Duration {
        self.line_free.saturating_duration_since(now)
    }

    /// La place d'envoi du socket est pleine : jusqu'à quand.
    pub fn blocked(&self, now: Instant) -> Option<Instant> {
        if self.net.send_buffer <= 0.0 {
            return None;
        }
        let holds = Duration::from_secs_f64(self.net.send_buffer * 8.0 / (self.net.line_mbit * 1e6));
        let until = self.line_free.checked_sub(holds)?;
        (until > now).then_some(until)
    }

    /// Quand un paquet arrive ; `None` : perdu. `down` : vers l'app.
    pub fn arrival(&mut self, now: Instant, bytes: usize, down: bool) -> Option<Instant> {
        if self.burst.end(now, &mut self.rng).is_some() {
            return None;
        }
        let mut leaves = self.stall.end(now, &mut self.rng).unwrap_or(now);
        if down && self.net.line_mbit > 0.0 {
            leaves = self.line_free.max(leaves);
            let waits = self.net.send_buffer > 0.0;
            if !waits && leaves - now > Duration::from_secs_f64((self.net.line_queue_ms + self.net.stall_ms) / 1000.0) {
                return None;
            }
            if !waits && leaves - now > Duration::from_secs_f64(self.net.line_queue_ms / 1000.0) && self.net.stall_every_s == 0.0 {
                return None;
            }
            self.line_free =
                leaves + Duration::from_secs_f64((bytes + 28) as f64 * 8.0 / (self.net.line_mbit * 1e6));
            leaves = self.line_free;
        }
        if self.rng.f() < self.net.loss {
            return None;
        }
        let changed = self.net.longer_at_s > 0.0 && (now - self.start).as_secs_f64() >= self.net.longer_at_s;
        let rtt = if changed { self.net.longer_ms } else { self.net.rtt_ms };
        Some(leaves + Duration::from_secs_f64(rtt / 2000.0))
    }
}
