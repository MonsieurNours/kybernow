//! « Manettes » (docs/manettes.md) : ce que la page demande au cœur, image après image. Rien n'est mesuré avant une
//! position donnée par la manette, ni quand l'app n'est plus devant : un stick penché y passerait pour un stick au repos.
//!
//! Rien de Windows ici : se teste sur le Mac.

use std::time::Duration;

use kybernow_core::input::pad_zone::{Measured, Part, Shown};
use serde::Serialize;

pub type PadId = u32;

/// Après un retour ou un changement de manette, le temps que sa vraie position soit relue.
const AGAIN: Duration = Duration::from_millis(300);

#[derive(Default)]
pub struct Watch {
    pad: Option<PadId>,
    front: bool,
    since: Duration,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Turn {
    /// Rien à lire.
    Wait,
    /// La page du cœur se rouvre sur cette manette : ni mesure en cours, ni position d'avant.
    Open(PadId),
    /// Aucune manette.
    Close,
    Tick(PadId),
}

impl Watch {
    pub fn pad(&self) -> Option<PadId> {
        self.pad
    }

    /// Une autre manette est choisie.
    pub fn pick(&mut self, id: PadId) {
        if self.pad != Some(id) {
            self.pad = Some(id);
            self.front = false;
        }
    }

    /// `pads` : les manettes branchées ; `front` : la page est devant ; `heard` : celle-ci a donné sa position.
    pub fn turn(&mut self, pads: &[PadId], front: bool, heard: impl Fn(PadId) -> bool, now: Duration) -> Turn {
        // Celle qu'on regarde reste, tant qu'elle est branchée : une autre qui bouge ne la remplace pas.
        let pad = self.pad.filter(|p| pads.contains(p)).or_else(|| pads.first().copied());
        let moved = pad != self.pad;
        self.pad = pad;
        let Some(id) = pad else { return if moved { Turn::Close } else { Turn::Wait } };
        if moved || front != self.front {
            self.front = front;
            self.since = now;
            return Turn::Open(id);
        }
        if front && now.saturating_sub(self.since) >= AGAIN && heard(id) { Turn::Tick(id) } else { Turn::Wait }
    }
}

/// La page ouverte, et celles déjà quittées : leurs commandes arrivent sans ordre garanti.
#[derive(Default)]
pub struct Pages {
    open: Option<(u32, Watch)>,
    left: Vec<u32>,
}

impl Pages {
    pub const fn new() -> Self {
        Self { open: None, left: Vec::new() }
    }

    /// Faux : cette page est déjà partie.
    pub fn open(&mut self, page: u32) -> bool {
        if self.left.contains(&page) {
            return false;
        }
        self.open = Some((page, Watch::default()));
        true
    }

    /// Vrai si c'était la page ouverte ; une autre, ouverte depuis, reste.
    pub fn close(&mut self, page: u32) -> bool {
        self.left.push(page);
        if self.left.len() > 8 {
            self.left.remove(0);
        }
        self.open.take_if(|(p, _)| *p == page).is_some()
    }

    pub fn watch(&mut self, page: u32) -> Option<&mut Watch> {
        self.open.as_mut().filter(|(p, _)| *p == page).map(|(_, w)| w)
    }

    pub fn shown(&mut self) -> Option<&mut Watch> {
        self.open.as_mut().map(|(_, w)| w)
    }
}

pub fn part_of(name: &str) -> Option<Part> {
    match name {
        "left" => Some(Part::Left),
        "right" => Some(Part::Right),
        _ => None,
    }
}

fn name_of(part: Part) -> Option<&'static str> {
    match part {
        Part::Left => Some("left"),
        Part::Right => Some("right"),
        _ => None,
    }
}

/// Ce que le cœur montre, pour la page.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Seen {
    pub drifts: Option<&'static str>,
    pub grew: Option<&'static str>,
    /// `going`, `zone` ou `worn`.
    pub measure: Option<&'static str>,
    /// De 0 à 1, au centième.
    pub done: f32,
    /// On tenait le stick : la mesure a recommencé.
    pub held: bool,
    /// En pour cent, gauche puis droite.
    pub zones: [u8; 2],
}

impl From<&Shown> for Seen {
    fn from(s: &Shown) -> Self {
        let (measure, done, held) = match s.measure {
            None => (None, 0.0, false),
            Some(Measured::Going { done, held }) => (Some("going"), (done * 100.0).round() / 100.0, held),
            Some(Measured::Zone(_)) => (Some("zone"), 1.0, false),
            Some(Measured::Worn) => (Some("worn"), 1.0, false),
        };
        Seen { drifts: s.drifts.and_then(name_of), grew: s.grew.and_then(name_of), measure, done, held, zones: [s.zones.left, s.zones.right] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kybernow_core::gamepads::Gamepads;
    use kybernow_core::input::pad_zone::PadIdentity;

    const MS: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn rien_avant_la_premiere_position() {
        let mut w = Watch::default();
        assert_eq!(w.turn(&[], true, |_| true, MS(0)), Turn::Wait);
        assert_eq!(w.turn(&[3, 5], true, |_| false, MS(10)), Turn::Open(3));
        assert_eq!(w.turn(&[3, 5], true, |_| false, MS(900)), Turn::Wait, "elle n'a rien dit");
        assert_eq!(w.turn(&[3, 5], true, |_| true, MS(910)), Turn::Tick(3));
        // Une autre arrive ou part : celle qu'on regarde reste.
        assert_eq!(w.turn(&[1, 3], true, |_| true, MS(920)), Turn::Tick(3));
        // La sienne part : la suivante, du début.
        assert_eq!(w.turn(&[1], true, |_| true, MS(930)), Turn::Open(1));
        assert_eq!(w.turn(&[1], true, |_| true, MS(940)), Turn::Wait);
        assert_eq!(w.turn(&[], true, |_| true, MS(950)), Turn::Close);
    }

    #[test]
    fn une_page_quittee_aussitot_ne_s_ouvre_pas() {
        let mut p = Pages::new();
        assert!(!p.close(7), "elle n'était pas encore ouverte");
        assert!(!p.open(7) && p.watch(7).is_none());
        // La suivante s'ouvre ; la fermeture tardive d'une autre ne la touche pas.
        assert!(p.open(8) && !p.close(6) && p.watch(8).is_some());
        assert!(p.open(9) && p.watch(8).is_none() && !p.close(8) && p.watch(9).is_some());
        assert!(p.close(9) && p.shown().is_none());
    }

    /// Une correction gardée vaut au lancement suivant, sans ouvrir la page : l'app la rend au cœur avant la première manette.
    #[test]
    fn une_correction_vaut_apres_un_relancement() {
        use kybernow_core::input::pad_zone::PadZones;
        let key = PadIdentity::new(Some(0x1234), Some(0x4012), Some("essai-relance"));
        let (before, after) = (Gamepads::new(), Gamepads::new());
        before.zones().identify(1, &key);
        before.set_zones(&key, PadZones::default().with(Part::Left, 18));
        after.zones().load(&before.zones().json());
        after.zones().identify(7, &key);
        assert_eq!(after.zones().stick(7, Part::Left, (4_000, 0)), (0, 0));
        assert_eq!(after.zones().stick(7, Part::Right, (4_000, 0)), (4_000, 0));
    }

    /// Stick penché à 30 %, mesure lancée, app quittée puis reprise : la mesure est oubliée, aucune zone n'est posée.
    #[test]
    fn quitter_l_app_annule_la_mesure() {
        const PAD: PadId = 4_011;
        let (g, mut w) = (Gamepads::new(), Watch::default());
        g.zones().identify(PAD, &PadIdentity::new(Some(0x1234), Some(0x4011), Some("essai-quitter")));
        g.plug(PAD, Some(0x1234), Some(0x4011));
        let tilted = [9_830, 0, 0, 0, 0, 0];
        let mut at = |w: &mut Watch, front, now| {
            let turn = w.turn(&[PAD], front, |_| true, MS(now));
            match turn {
                Turn::Open(id) => g.page_open(id),
                Turn::Tick(_) => return Some(Seen::from(&g.page_tick(&tilted))),
                _ => {}
            }
            None
        };
        at(&mut w, true, 0);
        g.page_measure(Part::Left);
        assert_eq!(at(&mut w, true, 400).unwrap().measure, Some("going"));
        for now in [500, 1_500, 3_500] {
            assert_eq!(at(&mut w, false, now), None, "plus devant : rien n'est lu");
        }
        assert_eq!(at(&mut w, true, 3_600), None);
        let back = at(&mut w, true, 4_000).unwrap();
        assert_eq!((back.measure, back.zones), (None, [0, 0]));
    }
}
