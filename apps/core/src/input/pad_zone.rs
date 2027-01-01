//! Un stick qui bouge tout seul (docs/manettes.md) : la zone autour du centre
//! qui ne compte plus, ou « zone morte ». Le calcul, la mesure de deux
//! secondes, et ce qui est gardé par manette, pour toutes les apps.
//!
//! La zone est appliquée une seule fois, à l'entrée du cœur : par le lecteur
//! de manettes ([`crate::gamepads::Gamepads::axis`]) ou, pour une app qui lit
//! les siennes, par la chaîne d'entrées
//! ([`super::InputPipeline::gamepad_axis`]). Jeux de l'ordinateur, consoles et
//! manette en souris reçoivent donc la même valeur ; les menus d'une app qui
//! lit ses manettes la demandent à [`Table::stick`].
//!
//! Sans aucune zone, rien ne change et rien ne s'ajoute : une lecture atomique
//! ([`Table::zones`]), puis le chemin d'avant. Les boutons ne passent jamais ici.

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{PadAxis, PadId};

/// La plus grande zone, en pour cent de la course : au-delà, le stick est usé.
pub const MOST: u8 = 40;
/// La page propose de corriger un stick au repos plus loin que cela du centre.
pub const PROPOSE: u8 = 8;

const FULL: f32 = i16::MAX as f32;

/// Les six axes, dans l'ordre de [`PadAxis::ALL`].
pub type Axes = [i16; 6];

/// Un stick ou une gâchette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Left,
    Right,
    LeftTrigger,
    RightTrigger,
}

impl Part {
    pub const ALL: [Part; 4] = [Self::Left, Self::Right, Self::LeftTrigger, Self::RightTrigger];

    fn of(axis: PadAxis) -> Self {
        match axis {
            PadAxis::LeftX | PadAxis::LeftY => Self::Left,
            PadAxis::RightX | PadAxis::RightY => Self::Right,
            PadAxis::LeftTrigger => Self::LeftTrigger,
            PadAxis::RightTrigger => Self::RightTrigger,
        }
    }

    /// Où elle est, de -1 à 1 ; une gâchette sur le premier axe.
    pub fn at(self, axes: &Axes) -> (f32, f32) {
        let v = |i: usize| (f32::from(axes[i]) / FULL).max(-1.0);
        match self {
            Self::Left => (v(0), v(1)),
            Self::Right => (v(2), v(3)),
            Self::LeftTrigger => (v(4), 0.0),
            Self::RightTrigger => (v(5), 0.0),
        }
    }
}

/// Les zones d'une manette, en pour cent de la course ; 0 : rien ne change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PadZones {
    #[serde(skip_serializing_if = "none")]
    pub left: u8,
    #[serde(skip_serializing_if = "none")]
    pub right: u8,
    #[serde(skip_serializing_if = "none")]
    pub l2: u8,
    #[serde(skip_serializing_if = "none")]
    pub r2: u8,
}

fn none(v: &u8) -> bool {
    *v == 0
}

impl PadZones {
    pub fn get(&self, part: Part) -> u8 {
        match part {
            Part::Left => self.left,
            Part::Right => self.right,
            Part::LeftTrigger => self.l2,
            Part::RightTrigger => self.r2,
        }
    }

    /// Bornée à [`MOST`].
    pub fn with(mut self, part: Part, zone: u8) -> Self {
        let zone = zone.min(MOST);
        match part {
            Part::Left => self.left = zone,
            Part::Right => self.right = zone,
            Part::LeftTrigger => self.l2 = zone,
            Part::RightTrigger => self.r2 = zone,
        }
        self
    }

    fn bounded(self) -> Self {
        Part::ALL.into_iter().fold(self, |z, p| z.with(p, z.get(p)))
    }

    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }

    /// Ce que reçoit le jeu quand `axis` change : cet axe, ou les deux du
    /// stick, qui se corrigent ensemble. `raw` : la manette, changement compris.
    pub fn changed(&self, raw: &Axes, axis: PadAxis) -> impl Iterator<Item = (PadAxis, i16)> + Clone + use<> {
        let part = Part::of(axis);
        let zone = self.get(part);
        let out = match part {
            Part::Left | Part::Right if zone > 0 => {
                let i = if part == Part::Left { 0 } else { 2 };
                let (x, y) = stick((raw[i], raw[i + 1]), zone);
                [Some((PadAxis::ALL[i], x)), Some((PadAxis::ALL[i + 1], y))]
            }
            _ => {
                let value = raw[index(axis)];
                [Some((axis, if zone > 0 { trigger(value, zone) } else { value })), None]
            }
        };
        out.into_iter().flatten()
    }

    /// Les six axes corrigés.
    pub fn all(&self, raw: &Axes) -> Axes {
        let left = stick((raw[0], raw[1]), self.left);
        let right = stick((raw[2], raw[3]), self.right);
        [left.0, left.1, right.0, right.1, trigger(raw[4], self.l2), trigger(raw[5], self.r2)]
    }
}

pub(crate) fn index(axis: PadAxis) -> usize {
    PadAxis::ALL.iter().position(|a| *a == axis).unwrap_or(0)
}

/// Un stick : au centre dans la zone ; au-delà, la course remise à l'échelle
/// dans la même direction. Elle repart de zéro au bord et finit là où elle
/// finissait : au bout de la course et dans les coins, la valeur ne change pas.
pub fn stick((x, y): (i16, i16), zone: u8) -> (i16, i16) {
    if zone == 0 {
        return (x, y);
    }
    let (fx, fy) = (f32::from(x), f32::from(y));
    let (r, z) = (fx.hypot(fy) / FULL, f32::from(zone.min(MOST)) / 100.0);
    if r <= z {
        return (0, 0);
    }
    if r >= 1.0 {
        return (x, y);
    }
    let k = (r - z) / (1.0 - z) / r;
    ((fx * k).round() as i16, (fy * k).round() as i16)
}

/// Une gâchette dont le repos n'est pas à zéro : le même calcul, sur un axe.
pub fn trigger(value: i16, zone: u8) -> i16 {
    if zone == 0 { value } else { stick((value, 0), zone).0 }
}

// Gardé par manette.

/// Une manette : marque, modèle, et son numéro quand le système le donne.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PadIdentity {
    vendor: u16,
    product: u16,
    serial: Option<String>,
    /// Empreinte du nom du modèle ([`Self::model`]).
    name: Option<String>,
}

impl PadIdentity {
    /// `serial` : celui du système. Vide ou fait de zéros, il ne dit rien.
    pub fn new(vendor: Option<u16>, product: Option<u16>, serial: Option<&str>) -> Self {
        // USB et Bluetooth l'écrivent autrement : « AA:BB », « aa-bb ».
        let plain: String = serial.unwrap_or_default().chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
        let known = plain.chars().any(|c| c != '0');
        // Une empreinte : le numéro d'une manette sans fil est une adresse
        // Bluetooth, qui n'a rien à faire dans un réglage ou un journal.
        let serial = known.then(|| Sha256::digest(plain.as_bytes())[..6].iter().map(|b| format!("{b:02x}")).collect());
        Self { vendor: vendor.unwrap_or(0), product: product.unwrap_or(0), serial, name: None }
    }

    /// Un modèle, quand le système ne donne jamais de numéro (iPhone, iPad,
    /// Apple TV) : il n'y dit la marque que de quelques familles, le nom
    /// distingue le reste.
    pub fn model(vendor: Option<u16>, product: Option<u16>, name: &str) -> Self {
        let name = name.trim().to_lowercase();
        let name = (!name.is_empty()).then(|| Sha256::digest(name.as_bytes())[..6].iter().map(|b| format!("{b:02x}")).collect());
        Self { name, ..Self::new(vendor, product, None) }
    }

    /// Faux : le réglage vaut pour toutes les manettes de ce modèle, et la
    /// page le dit.
    pub fn is_one_pad(&self) -> bool {
        self.serial.is_some()
    }

    pub fn text(&self) -> String {
        let model = format!("{:04x}:{:04x}", self.vendor, self.product);
        match (&self.serial, &self.name) {
            (Some(s), _) => format!("{model}:{s}"),
            (None, Some(n)) => format!("{model}~{n}"),
            (None, None) => model,
        }
    }
}

#[derive(Default)]
struct Known {
    /// Par [`PadIdentity::text`], sans les manettes à zéro.
    kept: BTreeMap<String, PadZones>,
    pads: BTreeMap<PadId, (PadIdentity, PadZones)>,
}

/// Les zones de cet appareil, et les manettes présentes. L'app garde
/// [`Self::json`] et le redonne au départ ([`Self::load`]).
#[derive(Default)]
pub struct Table {
    /// Une manette présente a une zone.
    any: AtomicBool,
    known: RwLock<Known>,
}

impl Table {
    /// Les zones gardées ; un texte illisible n'en donne aucune.
    pub fn load(&self, json: &str) {
        let read: BTreeMap<String, PadZones> = serde_json::from_str(json).unwrap_or_default();
        let mut known = self.known.write().unwrap();
        known.kept = read.into_iter().map(|(k, z)| (k, z.bounded())).filter(|(_, z)| !z.is_none()).collect();
        self.refresh(&mut known);
    }

    pub fn json(&self) -> String {
        serde_json::to_string(&self.known.read().unwrap().kept).unwrap_or_default()
    }

    /// La manette `id` est celle-ci (à chaque branchement). La manette
    /// dessinée à l'écran ne se dit pas : elle a déjà sa zone.
    pub fn identify(&self, id: PadId, key: &PadIdentity) {
        let mut known = self.known.write().unwrap();
        known.pads.insert(id, (key.clone(), PadZones::default()));
        self.refresh(&mut known);
    }

    /// Manette débranchée de l'appareil.
    pub fn forget(&self, id: PadId) {
        let mut known = self.known.write().unwrap();
        known.pads.remove(&id);
        self.refresh(&mut known);
    }

    /// Les zones de cette manette. À appeler par
    /// [`crate::gamepads::Gamepads::set_zones`], qui corrige aussitôt un stick
    /// immobile ; rend les manettes présentes que cela change.
    pub(crate) fn set(&self, key: &PadIdentity, zones: PadZones) -> Vec<PadId> {
        let (text, zones) = (key.text(), zones.bounded());
        let mut known = self.known.write().unwrap();
        if zones.is_none() {
            known.kept.remove(&text);
        } else {
            known.kept.insert(text, zones);
        }
        self.refresh(&mut known);
        known.pads.iter().filter(|(_, (k, _))| k == key).map(|(id, _)| *id).collect()
    }

    /// Qui est cette manette, si elle est là.
    pub fn identity(&self, id: PadId) -> Option<PadIdentity> {
        self.known.read().unwrap().pads.get(&id).map(|(k, _)| k.clone())
    }

    pub fn kept(&self, key: &PadIdentity) -> PadZones {
        self.known.read().unwrap().kept.get(&key.text()).copied().unwrap_or_default()
    }

    fn refresh(&self, known: &mut Known) {
        let Known { kept, pads } = known;
        for (key, zones) in pads.values_mut() {
            *zones = kept.get(&key.text()).copied().unwrap_or_default();
        }
        self.any.store(pads.values().any(|(_, z)| !z.is_none()), Ordering::Release);
    }

    /// Les zones d'une manette présente ; `None` : rien à corriger.
    pub fn zones(&self, id: PadId) -> Option<PadZones> {
        if !self.any.load(Ordering::Acquire) {
            return None;
        }
        self.known.read().unwrap().pads.get(&id).map(|(_, z)| *z).filter(|z| !z.is_none())
    }

    /// Un stick corrigé, pour les menus d'une app qui lit ses manettes.
    pub fn stick(&self, id: PadId, part: Part, at: (i16, i16)) -> (i16, i16) {
        match self.zones(id) {
            Some(z) => stick(at, z.get(part)),
            None => at,
        }
    }
}

/// La table de l'app.
pub fn global() -> &'static Arc<Table> {
    static GLOBAL: OnceLock<Arc<Table>> = OnceLock::new();
    GLOBAL.get_or_init(Arc::default)
}

// La mesure.

/// Le stick revient encore : ces instants ne comptent pas.
const SETTLE: Duration = Duration::from_millis(500);
/// Durée de la mesure, retour compris.
pub const MEASURE: Duration = Duration::from_secs(2);
/// Un stick qui s'écarte de plus que cela de sa position moyenne est tenu.
const HELD: f32 = 0.06;
/// Si loin du centre, on le pousse : aucun ressort ne le laisse là.
const PUSHED: f32 = 0.80;
/// Ajouté à la position la plus éloignée.
const MARGIN: f32 = 0.03;

fn distance(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// La zone qui couvre un repos à cette distance.
fn covering(rest: f32) -> u8 {
    // L'arrondi au-dessus, sans qu'un millième de trop coûte un pour cent.
    (((rest + MARGIN) * 100.0 - 0.01).ceil() as u8).clamp(1, MOST)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Measured {
    /// En cours : de 0 à 1. `held` : on tenait le stick, elle a recommencé.
    Going { done: f32, held: bool },
    /// La zone qui le calme, en pour cent.
    Zone(u8),
    /// Au repos, il est à plus de [`MOST`] du centre : usé.
    Worn,
}

/// « Lâchez les sticks » : deux secondes. L'app donne la position brute à
/// chaque image, même quand rien ne bouge.
pub struct Measure {
    start: Duration,
    held: bool,
    seen: Vec<(f32, f32)>,
}

impl Measure {
    pub fn new(now: Duration) -> Self {
        Self { start: now, held: false, seen: Vec::new() }
    }

    pub fn tick(&mut self, at: (f32, f32), now: Duration) -> Measured {
        let elapsed = now.saturating_sub(self.start);
        if elapsed >= SETTLE {
            self.seen.push(at);
            let n = self.seen.len() as f32;
            let mean = self.seen.iter().fold((0.0, 0.0), |m, p| (m.0 + p.0 / n, m.1 + p.1 / n));
            if distance(at, mean) > HELD || at.0.hypot(at.1) > PUSHED {
                *self = Self { start: now, held: true, seen: Vec::new() };
                return Measured::Going { done: 0.0, held: true };
            }
        }
        if elapsed < MEASURE {
            return Measured::Going { done: elapsed.as_secs_f32() / MEASURE.as_secs_f32(), held: self.held };
        }
        let rest = self.seen.iter().map(|p| p.0.hypot(p.1)).fold(0.0, f32::max);
        if rest > f32::from(MOST) / 100.0 { Measured::Worn } else { Measured::Zone(covering(rest)) }
    }
}

/// Immobile : reste à moins de cela.
const STILL: f32 = 0.015;
/// Lâché : il a parcouru au moins cela juste avant de s'immobiliser. Une main
/// qui pose un stick quelque part y va plus doucement que son ressort.
const SNAP: f32 = 0.15;
const SNAP_WITHIN: Duration = Duration::from_millis(150);
const PROPOSE_AFTER: Duration = Duration::from_millis(1500);
const GROW_AFTER: Duration = Duration::from_secs(1);
/// Le cercle ne grandit pas de plus que cela d'un coup.
const GROW_MOST: f32 = 0.15;

/// Suit un stick tant que la page est ouverte : pour proposer de le corriger,
/// puis pour agrandir le cercle s'il se repose ailleurs.
#[derive(Default)]
pub struct Watch {
    /// Où il est immobile, depuis quand, et s'il vient d'être lâché.
    rest: Option<((f32, f32), Duration, bool)>,
    recent: VecDeque<(Duration, (f32, f32))>,
}

impl Watch {
    /// La position brute, à chaque image.
    pub fn tick(&mut self, at: (f32, f32), now: Duration) {
        if self.rest.is_none_or(|(p, ..)| distance(p, at) > STILL) {
            let snapped = self.recent.iter().any(|(t, p)| now.saturating_sub(*t) <= SNAP_WITHIN && distance(*p, at) >= SNAP);
            self.rest = Some((at, now, snapped));
        }
        self.recent.push_back((now, at));
        while self.recent.front().is_some_and(|(t, _)| now.saturating_sub(*t) > SNAP_WITHIN) {
            self.recent.pop_front();
        }
    }

    fn still(&self, now: Duration, after: Duration) -> Option<(f32, bool)> {
        let (p, since, snapped) = self.rest?;
        (now.saturating_sub(since) >= after).then_some((p.0.hypot(p.1), snapped))
    }

    /// Au repos nettement hors du centre : la page propose de le corriger.
    pub fn drifts(&self, now: Duration) -> bool {
        self.still(now, PROPOSE_AFTER).is_some_and(|(r, _)| r > f32::from(PROPOSE) / 100.0 && r <= PUSHED)
    }

    /// Au repos, assez près du centre.
    fn centred(&self, now: Duration) -> bool {
        self.still(now, PROPOSE_AFTER).is_some_and(|(r, _)| r <= f32::from(PROPOSE) / 100.0)
    }

    /// La zone à prendre quand un stick lâché s'est reposé un peu hors du
    /// cercle ; `None` : le cercle suffit, ou on tient le stick.
    pub fn grown(&self, zone: u8, now: Duration) -> Option<u8> {
        let (r, snapped) = self.still(now, GROW_AFTER)?;
        let z = f32::from(zone) / 100.0;
        (zone > 0 && snapped && r > z && r <= z + GROW_MOST && r <= f32::from(MOST) / 100.0).then(|| covering(r)).filter(|n| *n > zone)
    }
}

// La page.

/// Ce que montre la page « Manettes » à cet instant.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shown {
    /// Ce stick bouge tout seul : la page propose de le corriger.
    pub drifts: Option<Part>,
    pub measure: Option<Measured>,
    /// Le cercle de ce stick vient de grandir.
    pub grew: Option<Part>,
    /// Les zones de la manette, après cet instant.
    pub zones: PadZones,
    /// Elles viennent de changer : à l'app de garder [`Table::json`].
    pub changed: bool,
}

impl Shown {
    /// Pour les ponts, en un nombre : bits 0-1 le stick qui dérive (1 gauche,
    /// 2 droit) ; 2-3 la mesure (1 en cours, 2 finie, 3 stick usé) ; 4 on
    /// tenait le stick, elle a recommencé ; 5-6 le stick dont le cercle a
    /// grandi ; 7 à garder ; 8-15 l'avancée de la mesure, sur 200 ; 16-23 et
    /// 24-31 les zones de gauche et de droite, en pour cent.
    pub fn packed(&self) -> u32 {
        let side = |p: Option<Part>| match p {
            Some(Part::Left) => 1,
            Some(Part::Right) => 2,
            _ => 0,
        };
        let (state, held, done) = match self.measure {
            None => (0, false, 0.0),
            Some(Measured::Going { done, held }) => (1, held, done),
            Some(Measured::Zone(_)) => (2, false, 1.0),
            Some(Measured::Worn) => (3, false, 1.0),
        };
        side(self.drifts) | state << 2 | u32::from(held) << 4 | side(self.grew) << 5 | u32::from(self.changed) << 7 | ((done.clamp(0.0, 1.0) * 200.0) as u32) << 8 | u32::from(self.zones.left) << 16 | u32::from(self.zones.right) << 24
    }
}

/// La page « Manettes », ouverte sur une manette : la même pour toutes les
/// apps, qui lui donnent la position brute à chaque image et dessinent.
#[derive(Default)]
pub struct Page {
    watch: [Watch; 2],
    measure: Option<(Part, Measure)>,
    /// Proposé : le stick sert aussi à aller jusqu'au bouton, la proposition
    /// reste donc tant qu'il ne s'est pas reposé au centre.
    offered: Option<Part>,
    /// Le stick que l'on règle : lui seul voit son cercle grandir. Depuis la
    /// liste, rien ne change sans qu'on l'ait demandé.
    adjusting: Option<Part>,
}

impl Page {
    const STICKS: [Part; 2] = [Part::Left, Part::Right];

    /// « Corriger ce stick », « Refaire la mesure ».
    pub fn measure(&mut self, part: Part, now: Duration) {
        self.measure = Some((part, Measure::new(now)));
    }

    /// La page de réglage est ouverte sur ce stick ; `None` : sur la liste.
    pub fn adjust(&mut self, part: Option<Part>) {
        self.adjusting = part;
    }

    /// « Annuler », Retour.
    pub fn cancel(&mut self) {
        self.measure = None;
    }

    /// Une image. `raw` : tels que la manette les donne ; `zones` : les siennes.
    pub fn tick(&mut self, raw: &Axes, zones: PadZones, now: Duration) -> Shown {
        for (w, part) in self.watch.iter_mut().zip(Self::STICKS) {
            w.tick(part.at(raw), now);
        }
        let mut shown = Shown { zones, ..Shown::default() };
        if let Some((part, measure)) = &mut self.measure {
            let (part, said) = (*part, measure.tick(part.at(raw), now));
            shown.measure = Some(said);
            if !matches!(said, Measured::Going { .. }) {
                self.measure = None;
            }
            if let Measured::Zone(z) = said {
                shown.zones = zones.with(part, z);
            }
        } else {
            for (w, part) in self.watch.iter().zip(Self::STICKS) {
                let zone = zones.get(part);
                if self.offered == Some(part) && (zone > 0 || w.centred(now)) {
                    self.offered = None;
                }
                if zone == 0 && self.offered.is_none() && w.drifts(now) {
                    self.offered = Some(part);
                }
                if self.adjusting == Some(part)
                    && let Some(z) = w.grown(zone, now)
                {
                    shown.zones = shown.zones.with(part, z);
                    shown.grew = Some(part);
                }
            }
            shown.drifts = self.offered;
        }
        shown.changed = shown.zones != zones;
        shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(r: f32, degrees: f32) -> (i16, i16) {
        let a = degrees.to_radians();
        ((a.cos() * r * FULL).round() as i16, (a.sin() * r * FULL).round() as i16)
    }

    fn radius((x, y): (i16, i16)) -> f32 {
        f32::from(x).hypot(f32::from(y)) / FULL
    }

    #[test]
    fn a_zero_rien_ne_change() {
        for x in (i16::MIN..=i16::MAX).step_by(97) {
            for y in [i16::MIN, -1, 0, 1, 777, i16::MAX] {
                assert_eq!(stick((x, y), 0), (x, y));
            }
            assert_eq!(trigger(x, 0), x);
        }
        let raw = [1, -2, 3, -4, 5, 6];
        assert_eq!(PadZones::default().all(&raw), raw);
        for a in PadAxis::ALL {
            assert_eq!(PadZones::default().changed(&raw, a).collect::<Vec<_>>(), [(a, raw[index(a)])]);
        }
    }

    /// Ronde, pas par axe ; sans saut au bord ; le bout de la course atteint ;
    /// toujours croissante, dans la même direction.
    #[test]
    fn zone_ronde_et_course_remise_a_l_echelle() {
        for zone in [1, 8, 18, MOST] {
            let z = f32::from(zone) / 100.0;
            for degrees in (0..360).step_by(15).map(|d| d as f32) {
                assert_eq!(stick(at(z - 0.001, degrees), zone), (0, 0), "{zone} % à {degrees}°");
                assert!(radius(stick(at(z + 0.002, degrees), zone)) < 0.006, "pas de saut : {zone} % à {degrees}°");
                let full = at(0.99995, degrees);
                assert!((radius(stick(full, zone)) - 1.0).abs() < 0.001, "tout au bout : {zone} % à {degrees}°");
                let mut last = 0.0;
                for r in (0..=100).map(|r| r as f32 / 100.0) {
                    let out = stick(at(r, degrees), zone);
                    assert!(radius(out) >= last - 0.0001, "toujours croissante");
                    last = radius(out);
                    if last > 0.05 {
                        let turned = (f32::from(out.1).atan2(f32::from(out.0)).to_degrees() - degrees).rem_euclid(360.0);
                        assert!(turned.min(360.0 - turned) < 0.1, "même direction");
                    }
                }
            }
            // Les coins d'un stick carré : tels quels.
            for corner in [(i16::MAX, i16::MAX), (i16::MIN, i16::MAX), (30_000, -30_000), (i16::MIN, 0)] {
                assert_eq!(stick(corner, zone), corner);
            }
        }
        // La moitié de la course utile : la moitié pour le jeu.
        assert!((radius(stick(at(0.6, 0.0), 20)) - 0.5).abs() < 0.001);
        assert_eq!(stick(at(0.45, 30.0), 90), stick(at(0.45, 30.0), MOST), "bornée");
        assert_eq!((trigger(3_000, 10), trigger(i16::MAX, 10)), (0, i16::MAX));
        assert!((f32::from(trigger((FULL * 0.55) as i16, 10)) / FULL - 0.5).abs() < 0.001);
    }

    #[test]
    fn un_axe_qui_change_corrige_les_deux() {
        let zones = PadZones::default().with(Part::Left, 18).with(Part::RightTrigger, 10);
        let raw = [4_000, 2_000, 4_000, 2_000, 3_000, 3_000];
        assert_eq!(zones.changed(&raw, PadAxis::LeftY).collect::<Vec<_>>(), [(PadAxis::LeftX, 0), (PadAxis::LeftY, 0)]);
        assert_eq!(zones.changed(&raw, PadAxis::RightX).collect::<Vec<_>>(), [(PadAxis::RightX, 4_000)], "l'autre stick : tel quel");
        assert_eq!(zones.changed(&raw, PadAxis::RightTrigger).collect::<Vec<_>>(), [(PadAxis::RightTrigger, 0)]);
        assert_eq!(zones.all(&raw), [0, 0, 4_000, 2_000, 3_000, 0]);
    }

    /// Un jeu a souvent sa propre zone (XInput conseille 24 % à gauche, 26,5 %
    /// à droite) : les deux s'ajoutent un peu, sans cacher la course ni la
    /// couper (docs/manettes.md, « Avec la zone d'un jeu »).
    #[test]
    fn avec_la_zone_d_un_jeu() {
        // Un jeu qui remet aussi sa course à l'échelle, et un qui ne le fait pas.
        let scaled = |r: f32, g: f32| if r <= g { 0.0 } else { (r - g) / (1.0 - g) };
        let cut = |r: f32, g: f32| if r <= g { 0.0 } else { r };
        for (g, zone, starts) in [(0.24, 8, 0.301), (0.24, 12, 0.331), (0.24, 18, 0.377), (0.24, 25, 0.430), (0.10, 18, 0.262)] {
            let game = |r: f32| scaled(radius(stick(at(r, 40.0), zone)), g);
            let first = (0..=1000).map(|r| r as f32 / 1000.0).find(|r| game(*r) > 0.0).unwrap();
            assert!((first - starts).abs() < 0.002, "{zone} % et {g} : bouge à {first}");
            let z = f32::from(zone) / 100.0;
            assert!((first - (z + g * (1.0 - z))).abs() < 0.002, "la règle de la doc");
            assert!(game(first) < 0.01, "sans saut de plus");
            assert!(game(0.99995) > 0.999, "tout au bout");
            assert!(cut(radius(stick(at(0.99995, 40.0), zone)), g) > 0.999);
            let steps: Vec<f32> = (0..=100).map(|r| game(r as f32 / 100.0)).collect();
            assert!(steps.windows(2).all(|w| w[1] >= w[0]), "toujours croissante");
        }
    }

    #[test]
    fn gardee_par_manette() {
        const DS5: (Option<u16>, Option<u16>) = (Some(0x054c), Some(0x0ce6));
        let usb = PadIdentity::new(DS5.0, DS5.1, Some("A0:AB:51:00:12:34"));
        let bluetooth = PadIdentity::new(DS5.0, DS5.1, Some("a0-ab-51-00-12-34"));
        let other = PadIdentity::new(DS5.0, DS5.1, Some("a0-ab-51-00-12-35"));
        let model = PadIdentity::new(DS5.0, DS5.1, None);
        assert_eq!(usb, bluetooth, "par câble ou sans fil, la même");
        assert!(usb.is_one_pad() && !model.is_one_pad());
        assert!(!PadIdentity::new(DS5.0, DS5.1, Some("00:00:00:00:00:00")).is_one_pad());
        assert!(!PadIdentity::new(DS5.0, DS5.1, Some("")).is_one_pad());
        assert!(!usb.text().contains("a0ab51"), "jamais l'adresse Bluetooth");

        let t = Table::default();
        t.identify(0, &usb);
        t.identify(1, &other);
        assert_eq!(t.zones(0), None);
        assert_eq!(t.set(&usb, PadZones::default().with(Part::Left, 18)), [0], "deux du même modèle : chacune la sienne");
        assert_eq!(t.zones(0).unwrap().left, 18);
        assert_eq!(t.zones(1), None);
        assert_eq!(t.stick(0, Part::Left, (4_000, 0)), (0, 0));
        assert_eq!(t.stick(0, Part::Right, (4_000, 0)), (4_000, 0));
        assert_eq!(t.stick(1, Part::Left, (4_000, 0)), (4_000, 0));
        assert_eq!(t.stick(9, Part::Left, (4_000, 0)), (4_000, 0), "la manette à l'écran ne se dit pas");

        // Rebranchée à une autre place, après un nouveau départ de l'app.
        let after = Table::default();
        after.load(&t.json());
        after.identify(3, &bluetooth);
        assert_eq!(after.zones(3).unwrap().left, 18);
        after.forget(3);
        assert_eq!(after.zones(3), None);
        assert_eq!(after.kept(&usb).left, 18, "gardée débranchée");

        // Sans numéro (iPhone, iPad, Apple TV) : toutes celles du modèle.
        let apple = Table::default();
        apple.identify(1, &model);
        apple.identify(2, &model);
        assert_eq!(apple.set(&model, PadZones::default().with(Part::Right, 90)), [1, 2]);
        assert_eq!(apple.zones(2).unwrap().right, MOST, "bornée");
        // « Remettre comme avant » efface.
        assert_eq!(apple.set(&model, PadZones::default()), [1, 2]);
        assert_eq!((apple.zones(1), apple.json().as_str()), (None, "{}"));
    }

    #[test]
    fn un_reglage_abime_ne_casse_rien() {
        let t = Table::default();
        t.identify(0, &PadIdentity::new(Some(1), Some(2), None));
        for json in ["", "null", "[]", "{", r#"{"0001:0002": 3}"#] {
            t.load(json);
            assert_eq!(t.zones(0), None, "{json}");
        }
        t.load(r#"{"0001:0002": {"left": 200, "autre": 1}, "x": {}}"#);
        assert_eq!(t.zones(0), Some(PadZones { left: MOST, ..PadZones::default() }));
        assert_eq!(t.json(), r#"{"0001:0002":{"left":40}}"#);
    }

    const FRAME: Duration = Duration::from_millis(16);

    /// Joue la mesure, une position par image.
    fn measure(at: impl Fn(Duration) -> (f32, f32)) -> (Measured, bool, Duration) {
        let mut m = Measure::new(Duration::ZERO);
        let (mut now, mut held) = (Duration::ZERO, false);
        loop {
            match m.tick(at(now), now) {
                Measured::Going { held: h, .. } if now < Duration::from_secs(9) => held |= h,
                end => return (end, held, now),
            }
            now += FRAME;
        }
    }

    #[test]
    fn deux_secondes_pour_mesurer() {
        let noise = |now: Duration| (now.as_millis() as f32 * 0.7).sin() * 0.006;
        // Il revient, puis dérive à 14 % en tremblant un peu.
        let (end, held, took) = measure(|now| if now < Duration::from_millis(300) { (0.7, 0.2) } else { (0.14 + noise(now), 0.0) });
        assert_eq!((end, held), (Measured::Zone(18), false));
        assert!(took >= MEASURE && took < MEASURE + FRAME * 2, "{took:?}");
        // Stick sain, mesuré quand même.
        assert_eq!(measure(|now| (noise(now), 0.004)).0, Measured::Zone(4));
        assert_eq!(measure(|_| (0.0, 0.0)).0, Measured::Zone(3));
        // Juste à la limite, puis usé.
        assert_eq!(measure(|_| (0.0, -0.395)).0, Measured::Zone(MOST));
        assert_eq!(measure(|_| (0.30, 0.30)).0, Measured::Worn);
        // Une gâchette, sur un axe.
        assert_eq!(measure(|_| Part::LeftTrigger.at(&[0, 0, 0, 0, 2_000, 0])).0, Measured::Zone(10));
    }

    #[test]
    fn un_stick_tenu_recommence() {
        // Tenu une seconde et demie, puis lâché : elle reprend et finit.
        let (end, held, took) = measure(|now| {
            let t = now.as_secs_f32();
            if t < 1.5 { (0.3 + (t * 9.0).sin() * 0.2, 0.1) } else { (0.10, 0.0) }
        });
        assert_eq!((end, held), (Measured::Zone(13), true));
        assert!(took > Duration::from_secs(3));
        // Poussé à fond sans bouger : pas « usé », tenu.
        let (end, held, _) = measure(|_| (1.0, 0.0));
        assert!(held && matches!(end, Measured::Going { .. }));
    }

    /// Suit `path` (secondes, position) et rend l'instant de la fin.
    fn follow(w: &mut Watch, from: Duration, path: &[(f32, (f32, f32))]) -> Duration {
        let mut now = from;
        for &(seconds, at) in path {
            let until = now + Duration::from_secs_f32(seconds);
            while now < until {
                w.tick(at, now);
                now += FRAME;
            }
        }
        now
    }

    #[test]
    fn la_page_propose_a_partir_de_huit_pour_cent() {
        let drifts = |path: &[(f32, (f32, f32))]| {
            let mut w = Watch::default();
            let now = follow(&mut w, Duration::ZERO, path);
            w.drifts(now)
        };
        assert!(drifts(&[(1.6, (0.09, 0.0))]));
        assert!(!drifts(&[(1.6, (0.07, 0.0))]), "il revient bien au centre");
        assert!(!drifts(&[(1.2, (0.14, 0.0))]), "pas encore");
        assert!(!drifts(&[(1.6, (1.0, 0.0))]), "poussé à fond");
        assert!(!drifts(&[(1.6, (0.14, 0.0)), (0.1, (0.5, 0.0))]), "on s'en sert");
    }

    /// Toute la page : proposer, mesurer, corriger, agrandir, remettre.
    #[test]
    fn la_page_de_bout_en_bout() {
        let raw = |x: f32, y: f32| [(x * FULL) as i16, (y * FULL) as i16, 0, 0, 0, 0];
        let (mut page, mut zones, mut now) = (Page::default(), PadZones::default(), Duration::ZERO);
        let mut run = |page: &mut Page, zones: &mut PadZones, at: Axes, ms: u64| {
            let until = now + Duration::from_millis(ms);
            let mut all = vec![];
            while now < until {
                let s = page.tick(&at, *zones, now);
                *zones = s.zones;
                all.push(s);
                now += FRAME;
            }
            (all, now)
        };
        let (seen, _) = run(&mut page, &mut zones, raw(0.14, -0.075), 1_600);
        assert_eq!((seen[0].drifts, seen.last().unwrap().drifts), (None, Some(Part::Left)));
        assert!(seen.iter().all(|s| !s.changed), "la page propose, elle n'impose rien");
        // On va jusqu'au bouton avec ce stick : la proposition ne clignote pas.
        let (seen, _) = run(&mut page, &mut zones, raw(0.8, 0.0), 400);
        assert!(seen.iter().all(|s| s.drifts == Some(Part::Left)));
        let (seen, _) = run(&mut page, &mut zones, raw(0.01, 0.0), 1_600);
        assert_eq!(seen.last().unwrap().drifts, None, "revenu au centre : plus rien à proposer");
        run(&mut page, &mut zones, raw(0.14, -0.075), 1_600);
        let (_, start) = run(&mut page, &mut zones, raw(0.14, -0.075), 1);
        page.measure(Part::Left, start);
        let (seen, _) = run(&mut page, &mut zones, raw(0.14, -0.075), 2_100);
        assert!(matches!(seen[0].measure, Some(Measured::Going { .. })) && seen[0].drifts.is_none());
        let end = seen.iter().find(|s| s.changed).unwrap();
        assert_eq!((end.measure, end.zones.left, zones.left), (Some(Measured::Zone(19)), 19, 19));
        assert_eq!(seen.iter().filter(|s| s.changed).count(), 1, "gardée une fois");
        assert!(seen.last().unwrap().measure.is_none() && seen.last().unwrap().drifts.is_none());
        // Poussé, lâché, posé plus loin : sur la liste, le cercle ne bouge pas.
        run(&mut page, &mut zones, raw(0.9, 0.0), 100);
        let (seen, _) = run(&mut page, &mut zones, raw(-0.21, 0.0), 1_300);
        assert!(seen.iter().all(|s| s.grew.is_none() && !s.changed));
        page.adjust(Some(Part::Right));
        run(&mut page, &mut zones, raw(-0.21, 0.0), 200);
        assert_eq!(zones.left, 19, "c'est l'autre stick que l'on règle");
        page.adjust(Some(Part::Left));
        run(&mut page, &mut zones, raw(0.9, 0.0), 100);
        let (seen, _) = run(&mut page, &mut zones, raw(-0.21, 0.0), 1_300);
        assert_eq!((seen.iter().filter(|s| s.grew == Some(Part::Left)).count(), zones.left), (1, 24));
        // « Remettre comme avant » : proposé de nouveau ; mesure annulée : rien.
        zones = PadZones::default();
        let (seen, at) = run(&mut page, &mut zones, raw(-0.21, 0.0), 600);
        assert_eq!(seen.last().unwrap().drifts, Some(Part::Left));
        page.measure(Part::Left, at);
        run(&mut page, &mut zones, raw(-0.21, 0.0), 1_000);
        page.cancel();
        let (seen, _) = run(&mut page, &mut zones, raw(-0.21, 0.0), 2_000);
        assert!(seen.iter().all(|s| s.measure.is_none() && !s.changed));
    }

    #[test]
    fn ce_que_montre_la_page_en_un_nombre() {
        assert_eq!(Shown::default().packed(), 0);
        let going = Shown { measure: Some(Measured::Going { done: 0.5, held: true }), zones: PadZones::default().with(Part::Left, 18).with(Part::Right, 40), ..Shown::default() };
        assert_eq!(going.packed(), 1 << 2 | 1 << 4 | 100 << 8 | 18 << 16 | 40 << 24);
        let grown = Shown { drifts: Some(Part::Right), grew: Some(Part::Left), changed: true, ..Shown::default() };
        assert_eq!(grown.packed(), 2 | 1 << 5 | 1 << 7);
        assert_eq!(Shown { measure: Some(Measured::Worn), ..Shown::default() }.packed(), 3 << 2 | 200 << 8);
    }

    #[test]
    fn le_cercle_grandit_quand_le_stick_se_repose_ailleurs() {
        let grown = |zone: u8, path: &[(f32, (f32, f32))]| {
            let mut w = Watch::default();
            let now = follow(&mut w, Duration::ZERO, path);
            w.grown(zone, now)
        };
        let far = (0.1, (0.9, 0.0));
        assert_eq!(grown(18, &[far, (1.1, (-0.21, 0.0))]), Some(24), "lâché, posé un peu plus loin");
        assert_eq!(grown(18, &[far, (1.1, (-0.16, 0.0))]), None, "le cercle suffit");
        assert_eq!(grown(18, &[far, (0.8, (-0.21, 0.0))]), None, "pas encore une seconde");
        assert_eq!(grown(18, &[far, (1.1, (0.38, 0.0))]), None, "trop loin d'un coup : on le tient");
        assert_eq!(grown(0, &[far, (1.1, (0.12, 0.0))]), None, "pas de cercle : la page propose, elle n'impose rien");
        // Amené doucement et tenu là : ce n'est pas un stick lâché.
        let slow: Vec<(f32, (f32, f32))> = (0..=20).map(|i| (0.05, (0.9 - i as f32 * 0.0345, 0.0))).chain([(1.1, (0.21, 0.0))]).collect();
        assert_eq!(grown(18, &slow), None);
    }

    #[test]
    fn a_model_is_told_apart_by_its_name() {
        let xbox = |name| PadIdentity::model(Some(0x045E), Some(0x0B13), name);
        assert_eq!(xbox("Xbox Wireless Controller"), xbox(" xbox wireless controller "));
        assert_ne!(xbox("Xbox Wireless Controller").text(), xbox("Xbox Elite Wireless Controller").text());
        assert!(!xbox("Xbox Wireless Controller").is_one_pad());
        assert_eq!(xbox("").text(), "045e:0b13");
        assert!(!xbox("Xbox Wireless Controller").text().to_lowercase().contains("xbox"));
    }
}
