//! Corriger un stick qui bouge tout seul : le lien entre la page « Manettes » et le cœur (`pad_zone`, docs/manettes.md). Le
//! même pour Linux et LG : l'app donne la position brute de la manette à chaque tour, et garde le réglage rendu.

use crate::appli::Ui;
use crate::vues::manettes::{Sheet, StickAsk, Told};
use kybernow_core::gamepads;
use kybernow_core::input::pad_zone::{Axes, Measured, Part};
use std::time::{Duration, Instant};

/// La barre bouge par petits pas : le réglage ne s'écrit qu'une fois posé.
const SETTLED: Duration = Duration::from_secs(1);

/// Un tour plus long que cela : les deux secondes n'ont pas été vues en entier, la mesure repart.
const GAP: Duration = Duration::from_millis(400);
/// Plus long encore : l'appareil dormait, ou l'app était arrêtée. Ce que l'on savait des sticks ne vaut plus.
const SLEPT: Duration = Duration::from_secs(2);

/// Une manette, telle que l'appareil la voit à ce tour.
#[derive(Clone, Copy, Debug)]
pub struct Stand {
    /// Son numéro de branchement : débranchée puis rebranchée, elle en a un autre.
    pub who: i32,
    /// Les six axes, tels qu'elle les donne.
    pub axes: Axes,
    /// Le stick gauche, le droit : sa position a été lue depuis le départ, ou depuis que l'app est revenue devant.
    pub known: [bool; 2],
}

/// L'heure, veille de l'appareil comprise.
fn clock() -> Duration {
    #[cfg(target_os = "linux")]
    {
        let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        if unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut t) } == 0 { return Duration::new(t.tv_sec as u64, t.tv_nsec as u32) }
    }
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed()
}

#[derive(Default)]
pub struct Follow {
    open: Option<(usize, i32)>,
    adjusting: Option<usize>,
    /// La mesure demandée, tant qu'elle n'a pas pu partir.
    wanted: Option<usize>,
    changed: Option<Instant>,
    last: Option<Duration>,
}

const SIDES: [Part; 2] = [Part::Left, Part::Right];
fn side(p: Option<Part>) -> Option<usize> {
    SIDES.iter().position(|s| Some(*s) == p)
}
fn places(a: &Axes) -> [f32; 4] {
    std::array::from_fn(|i| (a[i] as f32 / 32767.0).clamp(-1.0, 1.0))
}

impl Follow {
    /// L'app est-elle restée devant depuis le tour d'avant ? `front` : ce que dit l'appareil. À appeler à chaque tour, avant
    /// [`Follow::turn`] ; faux, les positions d'avant sont à oublier.
    pub fn in_front(&self, front: bool) -> bool {
        front && self.last.is_none_or(|t| clock().saturating_sub(t) < SLEPT)
    }

    /// Un tour de boucle. `seen` : la manette à cette place. Rend le réglage à garder, quand il a changé.
    pub fn turn(&mut self, ui: Option<&mut Ui>, front: bool, seen: impl Fn(usize) -> Option<Stand>) -> Option<String> {
        let g = gamepads::global();
        let mut ui = ui;
        let now = clock();
        let gap = self.last.replace(now).is_some_and(|t| now.saturating_sub(t) > GAP);
        let slot = ui.as_ref().and_then(|u| u.follows_sticks());
        let stand = slot.and_then(&seen);
        let open = slot.zip(stand.map(|s| s.who));
        if open != self.open {
            (self.open, self.adjusting, self.wanted) = (open, None, None);
            match open {
                Some((s, _)) => g.page_open(s as u32),
                None => g.page_close(),
            }
            if let Some(ui) = ui.as_mut() { ui.sticks_of(open.and_then(|(s, _)| g.zones().identity(s as u32)).is_some_and(|k| k.is_one_pad())) }
        }
        if let (Some((slot, _)), Some(stand), Some(ui)) = (open, stand, ui) { self.follow(ui, slot, stand, front, gap) }
        let due = self.changed.is_some_and(|t| open.is_none() || t.elapsed() >= SETTLED);
        due.then(|| { self.changed = None; g.zones().json() })
    }

    fn follow(&mut self, ui: &mut Ui, slot: usize, stand: Stand, front: bool, gap: bool) {
        let (g, id) = (gamepads::global(), slot as u32);
        let Some(b) = ui.pads() else { return };
        let ready = front && stand.known[b.stick.side];
        for a in std::mem::take(&mut b.stick.asks) {
            match a {
                StickAsk::Measure(s) => self.wanted = Some(s),
                StickAsk::Cancel => g.page_cancel(),
                StickAsk::Zone(s, z) => { g.set_zone(id, SIDES[s], z); self.changed = Some(Instant::now()) }
            }
        }
        if b.sheet != Sheet::Measure { self.wanted = None }
        // De côté, en veille, ou sans position : la mesure s'arrête, et attend. Une seule position au retour ne dit rien du
        // repos, et un zéro supposé se mesurerait comme un stick sain.
        else if !ready || gap { g.page_cancel(); self.wanted = Some(b.stick.side) }
        if ready && let Some(s) = self.wanted.take() { g.page_measure(SIDES[s]) }
        // Un stick dont on ne sait rien se donne au centre : il ne propose rien.
        let mut raw = stand.axes;
        for (i, known) in stand.known.iter().enumerate() { if !known { (raw[i * 2], raw[i * 2 + 1]) = (0, 0) } }
        if !front || b.sheet == Sheet::Measure && !ready {
            b.stick.unheard();
            return;
        }
        // Le cercle ne grandit que sous les yeux de qui le règle.
        let now = (b.sheet == Sheet::Adjust && !b.stick.worn).then_some(b.stick.side);
        if now != self.adjusting { self.adjusting = now; g.page_adjust(now.map(|s| SIDES[s])) }
        let s = g.page_tick(&raw);
        if s.changed { self.changed = Some(Instant::now()) }
        let (done, held, measured) = match s.measure {
            None => (0.0, false, None),
            Some(Measured::Going { done, held }) => (done, held, None),
            Some(Measured::Zone(_)) => (1.0, false, Some(false)),
            Some(Measured::Worn) => (1.0, false, Some(true)),
        };
        let sent = g.zones().zones(id).map_or(raw, |z| z.all(&raw));
        ui.sticks_told(ready, Told { drifts: side(s.drifts), done, held, measured, grew: side(s.grew), zones: [s.zones.left, s.zones.right], raw: places(&raw), sent: places(&sent) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appli::World;
    use crate::vues::Place;
    use crate::vues::manettes::Pad;
    use kybernow_core::input::pad_zone::PadIdentity;

    /// Le stick tenu à 30 %, l'app de côté pendant la mesure : rien n'est posé, ni pendant, ni au retour tant que la position
    /// n'est pas relue. Relue au repos, la mesure se fait en entier.
    #[test]
    fn de_cote_rien_ne_se_mesure() {
        const SLOT: usize = 3;
        let g = gamepads::global();
        g.zones().identify(SLOT as u32, &PadIdentity::new(Some(0x1234), Some(0x5678), Some("essai")));
        let mut ui = Ui::new(Place::Tv, (1920.0, 1080.0), World::default());
        let mut pads = vec![None; 4];
        pads[SLOT] = Some(Pad { name: "Manette".into(), ..Pad::default() });
        ui.open_pads(Sheet::List, pads);
        ui.pads().unwrap().on = SLOT;
        let mut f = Follow::default();
        let at = |x: f32, known: bool| Stand { who: 1, axes: [(x * 32767.0) as i16, 0, 0, 0, 0, 0], known: [known; 2] };
        let mut run = |ui: &mut Ui, ms: u64, front: bool, s: Stand| {
            let end = Instant::now() + Duration::from_millis(ms);
            while Instant::now() < end {
                let front = f.in_front(front);
                f.turn(Some(ui), front, |i| (i == SLOT).then_some(s));
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        let left = || g.zones().zones(SLOT as u32).unwrap_or_default().left;
        run(&mut ui, 50, true, at(0.3, true));
        let b = ui.pads().unwrap();
        b.sheet = Sheet::Measure;
        b.stick.asks.push(StickAsk::Measure(0));
        run(&mut ui, 300, true, at(0.3, true));
        assert!(ui.pads().unwrap().stick.told.done > 0.0);
        run(&mut ui, 3000, false, at(0.3, true));
        run(&mut ui, 2300, true, at(0.3, false));
        let b = ui.pads().unwrap();
        assert!(left() == 0 && b.sheet == Sheet::Measure && !b.stick.heard && b.stick.told.done == 0.0);
        run(&mut ui, 2300, true, at(0.1, true));
        assert!(ui.pads().unwrap().sheet == Sheet::Adjust && (10..20).contains(&left()), "{}", left());
        // Débranchée, rebranchée à la même place dans le même tour : tout repart de la liste.
        f.turn(Some(&mut ui), true, |_| Some(Stand { who: 2, ..at(0.1, true) }));
        assert!(ui.pads().unwrap().sheet == Sheet::List);
        g.zones().forget(SLOT as u32);
        f.turn(None, true, |_| None);
    }
}
