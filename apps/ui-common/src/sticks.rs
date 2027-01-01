//! Corriger un stick qui bouge tout seul : le lien entre la page « Manettes » et le cœur (`pad_zone`, docs/manettes.md). Le
//! même pour Linux et LG : l'app donne la position brute de la manette à chaque tour, et garde le réglage rendu.

use crate::appli::Ui;
use crate::vues::manettes::{Sheet, StickAsk, Told};
use kybernow_core::gamepads;
use kybernow_core::input::pad_zone::{Axes, Measured, Part};
use std::time::{Duration, Instant};

/// La barre bouge par petits pas : le réglage ne s'écrit qu'une fois posé.
const SETTLED: Duration = Duration::from_secs(1);

/// L'app a été mise de côté, ou l'appareil en veille : les deux secondes n'ont pas été vues.
const AWAY: Duration = Duration::from_millis(400);

#[derive(Default)]
pub struct Follow {
    open: Option<usize>,
    adjusting: Option<usize>,
    changed: Option<Instant>,
    last: Option<Instant>,
}

const SIDES: [Part; 2] = [Part::Left, Part::Right];
fn side(p: Option<Part>) -> Option<usize> {
    SIDES.iter().position(|s| Some(*s) == p)
}
fn places(a: &Axes) -> [f32; 4] {
    std::array::from_fn(|i| (a[i] as f32 / 32767.0).clamp(-1.0, 1.0))
}

impl Follow {
    /// Un tour de boucle. `raw` : les six axes d'une manette, tels qu'elle les donne ; rien avant sa première position. Rend
    /// le réglage à garder, quand il a changé.
    pub fn turn(&mut self, ui: Option<&mut Ui>, raw: impl Fn(usize) -> Option<Axes>) -> Option<String> {
        let g = gamepads::global();
        let mut ui = ui;
        let slot = ui.as_ref().and_then(|u| u.follows_sticks());
        if slot != self.open {
            (self.open, self.adjusting, self.last) = (slot, None, None);
            match slot {
                Some(s) => g.page_open(s as u32),
                None => g.page_close(),
            }
            if let Some(ui) = ui.as_mut() { ui.sticks_of(slot.and_then(|s| g.zones().identity(s as u32)).is_some_and(|k| k.is_one_pad())) }
        }
        if let (Some(slot), Some(ui)) = (slot, ui) { self.follow(ui, slot, raw(slot)) }
        let due = self.changed.is_some_and(|t| slot.is_none() || t.elapsed() >= SETTLED);
        due.then(|| { self.changed = None; g.zones().json() })
    }

    fn follow(&mut self, ui: &mut Ui, slot: usize, raw: Option<Axes>) {
        let (g, id) = (gamepads::global(), slot as u32);
        let Some(b) = ui.pads() else { return };
        // Sans position, une mesure demandée attend : un zéro supposé se mesurerait comme un stick sain.
        let Some(raw) = raw else { return };
        for a in std::mem::take(&mut b.stick.asks) {
            match a {
                StickAsk::Measure(s) => g.page_measure(SIDES[s]),
                StickAsk::Cancel => g.page_cancel(),
                StickAsk::Zone(s, z) => { g.set_zone(id, SIDES[s], z); self.changed = Some(Instant::now()) }
            }
        }
        // Une mesure interrompue repart : une seule position au retour ne dit rien du repos.
        let away = self.last.replace(Instant::now()).is_some_and(|t| t.elapsed() > AWAY);
        if away && b.sheet == Sheet::Measure { g.page_measure(SIDES[b.stick.side]) }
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
        ui.sticks_told(Told { drifts: side(s.drifts), done, held, measured, grew: side(s.grew), zones: [s.zones.left, s.zones.right], raw: places(&raw), sent: places(&sent) });
    }
}
