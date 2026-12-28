//! Quand montrer chaque image décodée, jusqu'à Android 11 (`video.rs`) : le calcul seul, essayé hors d'Android.
//!
//! L'écran y montre toutes les images dans l'ordre, une par balayage : une image d'avance absorbe la gigue, mais celles
//! qui s'ajoutent ne partent plus. Elles attendent à deux endroits.
//!
//! - **La file d'Android**, après un à-coup ou quand le flux est un rien plus rapide que l'écran (60 Hz sur 59,94) :
//!   jusqu'à un quart de seconde. On compte donc les images d'après les vrais balayages, un par image : tant qu'il n'y en
//!   a qu'une d'avance, rien n'est écarté ; si elles attendent au moins deux balayages de trop pendant [`SETTLED`] images
//!   d'affilée, le retard est installé, et ce qui dépasse une image d'avance est sauté. Des balayages que l'écran rate
//!   lui-même ne se voient pas d'ici : leur retard reste, comme avant.
//!   Quand le flux est nettement plus rapide que l'écran (60 images par seconde sur un écran à 50 Hz), il faut en
//!   sauter sans arrêt : une à une dès qu'elles sont en trop, tant que ça dure ([`CALM`]), et non par paquets, qui
//!   feraient saccader l'image.
//! - **La réserve de la puce vidéo**, que rien ne signale : sur une Shield TV (Android 11, 60 images par seconde), elle se
//!   remplit au démarrage et garde 115 ms de retard jusqu'à la fin. [`RESERVE`] images sautées une fois, l'image
//!   installée, la ramènent à 45 ms, sans trou à l'écran, et elle ne se remplit plus (tests/latence). Téléviseurs seulement.
//!
//! Dater les images, de l'instant du rendu ou de leur balayage, a été essayé : sur Android 10, la gigue ou un appareil
//! chargé en faisait sauter une sur dix à une sur quatre, et la Shield ignore les dates. Android 12 et après écarte
//! lui-même les images en retard.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// Les balayages de l'écran : l'heure de l'un d'eux et leur période (ns, `CLOCK_MONOTONIC`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vsync {
    pub at: i64,
    pub period: f64,
}

/// Images d'affilée avec plus d'une image d'avance avant d'en écarter (un tiers de seconde à 60 Hz).
pub const SETTLED: u32 = 20;
/// Avec tant de balayages d'avance, le retard ne vient pas de la gigue : [`FAR`] images d'affilée suffisent à le juger
/// installé. Un écran deux fois plus lent que le flux le montre dès le départ, sans attendre [`SETTLED`].
pub const FAR: i64 = 4;
/// Après un rattrapage, une image en trop est sautée tout de suite, jusqu'à tant d'images de suite sans aucune en trop.
pub const CALM: u32 = 60;
/// L'image est installée après tant d'images de suite à pleine cadence ; la réserve se vide alors, une fois.
pub const INSTALLED: u32 = 90;
/// Images qui vident la réserve de la puce vidéo (mesuré : six suffisent, dix n'y gagnent rien).
pub const RESERVE: i64 = 7;
/// Au-delà, le flux est plus lent que l'écran : la réserve se vide seule.
const FULL_RATE_NS: i64 = 25_000_000;
/// Une mesure de l'écran plus vieille ne vaut plus (app en arrière-plan).
const STALE_NS: i64 = 5_000_000_000;

static SCREEN: Mutex<Option<Vsync>> = Mutex::new(None);
static TELEVISION: AtomicBool = AtomicBool::new(false);

/// L'app a mesuré l'écran (`VsyncClock`, Android 11 et avant) ; période nulle : elle ne le mesure plus.
pub fn set_screen(at: i64, period: f64, television: bool) {
    TELEVISION.store(television, Ordering::Relaxed);
    *SCREEN.lock().unwrap_or_else(|e| e.into_inner()) = (period > 1e6).then_some(Vsync { at, period });
}

/// L'écran tel que l'app l'a mesuré ; jamais à partir d'Android 12.
pub fn screen(now: i64) -> Option<Vsync> {
    SCREEN.lock().unwrap_or_else(|e| e.into_inner()).filter(|v| now - v.at < STALE_NS)
}

pub fn television() -> bool {
    TELEVISION.load(Ordering::Relaxed)
}

/// Que faire d'une image prête.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Show {
    /// L'écran n'est pas mesuré : au balayage suivant, sans doute.
    Now,
    /// Au balayage de cette heure (ns).
    At(i64),
    Skip,
}

#[derive(Debug, Default)]
pub struct Pacing {
    /// Le balayage de la dernière image (ns), 0 au départ.
    slot: i64,
    /// Images d'affilée avec au moins deux balayages d'avance.
    run: u32,
    /// Images de suite sans aucune en trop qu'il reste à voir avant d'attendre de nouveau [`SETTLED`] images ; 0 au départ.
    alert: u32,
    /// Images à écarter encore pour vider la réserve de la puce vidéo.
    reserve: i64,
    /// Heure de la dernière image, et images de suite à pleine cadence.
    last: i64,
    steady: u32,
    emptied: bool,
}

impl Pacing {
    pub fn next(&mut self, now: i64, screen: Option<Vsync>, television: bool) -> Show {
        let Some(v) = screen else {
            (self.slot, self.run, self.alert, self.reserve, self.steady) = (0, 0, 0, 0, 0);
            return Show::Now;
        };
        self.steady = if now - self.last < FULL_RATE_NS { self.steady.saturating_add(1) } else { 0 };
        self.last = now;
        if television && !self.emptied && self.steady >= INSTALLED {
            self.emptied = true;
            self.reserve = RESERVE;
        }
        // Le flux ralentit : la réserve se vide seule, et chaque image compte. Si ce n'était qu'un trou, elle se videra
        // une fois le flux revenu à pleine cadence.
        if self.steady == 0 && self.reserve > 0 {
            (self.reserve, self.emptied) = (0, false);
        }
        let scan = |t: i64| (t - v.at) as f64 / v.period;
        // Prise au prochain balayage, montrée au suivant ; jamais avant celle qui la précède.
        let soonest = scan(now).floor() as i64 + 2;
        let slot = if self.slot == 0 { soonest } else { soonest.max(scan(self.slot).round() as i64 + 1) };
        let ahead = slot - soonest;
        // Jugé image par image, jamais un nombre d'images fixé d'avance : dès que l'avance a fondu (l'écran a rattrapé, le
        // flux s'est arrêté ou ralentit), la suivante est montrée.
        let extra = ahead >= 2;
        self.run = if extra { self.run + 1 } else { 0 };
        let settled = self.run >= SETTLED || (ahead >= FAR && i64::from(self.run) >= FAR);
        self.alert = if extra && (self.alert > 0 || settled) { CALM } else { self.alert.saturating_sub(1) };
        if self.reserve > 0 {
            self.reserve -= 1;
            return Show::Skip;
        }
        if extra && self.alert > 0 {
            return Show::Skip;
        }
        self.slot = v.at + (slot as f64 * v.period) as i64;
        Show::At(self.slot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: f64 = 1e6;

    /// Ce que l'écran a vraiment montré : images sautées, balayages sans image neuve, et le retard de chaque image (ms).
    struct Seen {
        skipped: usize,
        repeats: usize,
        late: Vec<f64>,
    }

    /// Un flux de `seconds` à `hz` sur un écran à `screen` Hz, `jitter` ms de gigue ; un à-coup de `stall` ms du flux à
    /// 10 s. L'écran prend une image `latch` ms après chaque balayage et la montre au suivant.
    fn play(seconds: usize, hz: f64, screen: f64, jitter: f64, stall: f64, latch: f64, rule: bool) -> Seen {
        let period = 1e9 / screen;
        let mut seed = 7u64;
        let mut random = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as f64 / (1u64 << 31) as f64 * 2.0 - 1.0
        };
        let mut p = Pacing::default();
        let mut queue: std::collections::VecDeque<f64> = Default::default();
        let mut out = Seen { skipped: 0, repeats: 0, late: Vec::new() };
        let (mut scan, mut before) = (1usize, 0.0f64);
        for k in 0..(seconds as f64 * hz) as usize {
            let due = 1e9 + k as f64 * 1e9 / hz;
            let hold = if due >= 11e9 && due < 11e9 + stall * MS { 11e9 + stall * MS } else { 0.0 };
            let at = (due + random() * jitter * MS).max(hold).max(before);
            before = at + 1.0;
            while scan as f64 * period + latch * MS <= at {
                scan += 1;
                match queue.pop_front() {
                    Some(ready) => out.late.push((scan as f64 * period - ready) / MS),
                    None if k > 0 => out.repeats += 1,
                    None => {}
                }
            }
            if rule && p.next(at as i64, Some(Vsync { at: 0, period }), false) == Show::Skip { out.skipped += 1 } else { queue.push_back(at) }
        }
        out
    }

    fn worst_after(s: &Seen, from: usize) -> f64 {
        s.late[from..].iter().fold(0.0, |a: f64, b| a.max(*b))
    }

    /// Un flux qui va bien garde toutes ses images, gigue comprise, où que tombe la prise du système.
    #[test]
    fn un_flux_regulier_ne_perd_rien() {
        for latch in [0.0, 2.0, 5.0, 8.0, 12.0] {
            for jitter in [0.0, 3.0, 6.0] {
                let (with, without) = (play(60, 60.0, 60.0, jitter, 0.0, latch, true), play(60, 60.0, 60.0, jitter, 0.0, latch, false));
                assert_eq!((with.skipped, with.repeats), (0, without.repeats), "prise {latch}, gigue {jitter}");
            }
        }
    }

    /// 60 Hz sur 59,94 : une image de trop toutes les 16 s, et rien de plus ; le retard ne s'accumule plus.
    #[test]
    fn un_flux_un_rien_plus_rapide_ne_s_accumule_pas() {
        let (with, without) = (play(180, 60.0, 59.94, 3.0, 0.0, 2.0, true), play(180, 60.0, 59.94, 3.0, 0.0, 2.0, false));
        assert!(worst_after(&without, 9_000) > 150.0);
        assert!(worst_after(&with, 0) < 70.0, "{}", worst_after(&with, 0));
        assert!((8..=12).contains(&with.skipped), "{}", with.skipped);
    }

    /// Après un à-coup du flux, le retard repart.
    #[test]
    fn un_retard_installe_se_rattrape() {
        for latch in [0.0, 5.0, 11.0] {
            let (with, without) = (play(30, 60.0, 60.0, 3.0, 120.0, latch, true), play(30, 60.0, 60.0, 3.0, 120.0, latch, false));
            assert!(worst_after(&without, 760) > 90.0);
            assert!(worst_after(&with, 760) < 53.0, "{}", worst_after(&with, 760));
            assert!(with.skipped <= 9, "{}", with.skipped);
        }
    }

    /// Un flux nettement plus rapide que l'écran : le rattrapage du départ passé, les images en trop partent une à une
    /// (deux de suite par moments, si l'écran n'en montre que la moitié ou moins), et pas plus qu'il n'en faut.
    #[test]
    fn un_ecran_plus_lent_saute_sans_paquets() {
        for (hz, screen, burst) in [(60.0, 50.0, 1), (72.0, 60.0, 1), (60.0, 30.0, 2), (120.0, 60.0, 2), (60.0, 24.0, 2)] {
            for jitter in [0.0, 2.0] {
                let v = Some(Vsync { at: 0, period: 1e9 / screen });
                let (mut p, mut seed, mut run, mut worst, mut skipped) = (Pacing::default(), 7u64, 0, 0, 0);
                for k in 0..(30.0 * hz) as i64 {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    let shake = ((seed >> 33) as f64 / (1u64 << 31) as f64 * 2.0 - 1.0) * jitter * MS;
                    let skip = p.next((1e9 + k as f64 * 1e9 / hz + shake) as i64, v, false) == Show::Skip;
                    run = if skip { run + 1 } else { 0 };
                    if k as f64 > 2.0 * hz {
                        (worst, skipped) = (worst.max(run), skipped + skip as i64);
                    }
                }
                assert!(worst <= burst, "{hz} sur {screen}, gigue {jitter} : {worst} de suite");
                assert!((skipped as f64 - 28.0 * (hz - screen)).abs() < 8.0, "{hz} sur {screen} : {skipped} sautées");
            }
        }
    }

    /// Au départ aussi, sur un écran bien plus lent que le flux : une centaine de millisecondes au plus sans image neuve.
    #[test]
    fn un_ecran_plus_lent_part_sans_grand_saut() {
        for (hz, screen, most) in [(60.0, 50.0, 4), (60.0, 30.0, 6), (60.0, 24.0, 6), (120.0, 60.0, 6), (60.0, 60.0, 0), (60.0, 59.94, 1)] {
            for jitter in [0.0, 2.0] {
                let v = Some(Vsync { at: 0, period: 1e9 / screen });
                let (mut p, mut seed, mut run, mut worst) = (Pacing::default(), 7u64, 0, 0);
                for k in 0..(10.0 * hz) as i64 {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    let shake = ((seed >> 33) as f64 / (1u64 << 31) as f64 * 2.0 - 1.0) * jitter * MS;
                    run = if p.next((1e9 + k as f64 * 1e9 / hz + shake) as i64, v, false) == Show::Skip { run + 1 } else { 0 };
                    worst = worst.max(run);
                }
                assert!(worst <= most, "{hz} sur {screen}, gigue {jitter} : {worst} de suite");
            }
        }
    }

    /// Un flux figé dont les images arrivent d'un coup, puis presque immobile : l'image ne reste jamais figée par la règle
    /// plus longtemps que ce que l'écran avait d'avance, ni pour vider la réserve d'un téléviseur.
    #[test]
    fn un_flux_qui_ralentit_garde_ses_images() {
        for television in [false, true] {
            for before in [60, 85, 89, 93, 600] {
                for burst in [0, 6, 15, 25, 30, 60, 120] {
                    for hz in [60.0, 15.0, 5.0, 1.0] {
                        let v = Some(Vsync { at: 0, period: 1e9 / 60.0 });
                        let mut p = Pacing::default();
                        let resumes = 1e9 + (before + burst) as f64 * 1e9 / 60.0;
                        for k in 0..before {
                            p.next((1e9 + k as f64 * 1e9 / 60.0) as i64, v, television);
                        }
                        for k in 0..burst {
                            p.next((resumes + k as f64 * 0.1 * MS) as i64, v, television);
                        }
                        let first = (1..=100).map(|k| k as f64 * 1e9 / hz).find(|t| p.next((resumes + 15.0 * MS + t) as i64, v, television) != Show::Skip);
                        let wait = (first.unwrap() - 1e9 / hz) / MS;
                        assert!(wait <= 400.0, "télévision {television}, {before} images, {burst} d'un coup, puis {hz} par seconde : {wait} ms");
                    }
                }
            }
        }
    }

    /// La réserve d'un téléviseur se vide une fois, l'image installée ; ni sur un téléphone, ni sous la cadence de l'écran.
    #[test]
    fn la_reserve_se_vide_une_fois() {
        let skipped = |television, period: i64| {
            let (mut p, screen) = (Pacing::default(), Some(Vsync { at: 0, period: 16_683_333.0 }));
            (0..5_000).filter(|k| p.next(1_000_000_000 + k * period, screen, television) == Show::Skip).collect::<Vec<i64>>()
        };
        assert_eq!(skipped(true, 16_683_333), (90..97).collect::<Vec<i64>>());
        assert!(skipped(false, 16_683_333).is_empty());
        assert!(skipped(true, 33_366_666).is_empty());
    }

    /// Un trou du flux pendant qu'elle se vide : elle se vide en entier plus tard, une seule fois.
    #[test]
    fn un_trou_ne_garde_pas_la_reserve() {
        for hole in 90..97 {
            let (mut p, v, period) = (Pacing::default(), Some(Vsync { at: 0, period: 16_683_333.0 }), 16_683_333);
            let skipped: Vec<i64> = (0..5_000).filter(|k| p.next(1_000_000_000 + k * period + if *k > hole { period } else { 0 }, v, true) == Show::Skip).collect();
            let after: Vec<i64> = skipped.iter().copied().filter(|k| *k > hole).collect();
            let whole = if hole < 96 { (hole + 91..hole + 98).collect() } else { Vec::new() };
            assert_eq!(after, whole, "trou après l'image {hole}");
        }
    }

    /// Sans mesure de l'écran (Android 12 et après, arrière-plan) : tout est montré.
    #[test]
    fn sans_mesure_comme_avant() {
        let mut p = Pacing::default();
        assert!((0..1000).all(|k| p.next(k * 1_000_000, None, true) == Show::Now));
    }
}
