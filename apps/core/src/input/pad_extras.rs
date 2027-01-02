//! La DualSense au-delà de ses touches (docs/dualsense.md) : gyroscope et
//! accéléromètre, pavé tactile, batterie, vers l'ordinateur ; gâchettes
//! adaptatives, lumière et voyants, vers la manette. Aussi la DualShock 4,
//! pour ce qu'elle a.
//!
//! Rien ici n'est sur le chemin des touches, des sticks ni des gâchettes, qui
//! partent comme avant ([`super::pipeline::InputPipeline::gamepad_button`]) :
//!
//! - rien ne part tant que l'ordinateur n'a pas annoncé qu'il sait en faire
//!   quelque chose, ni pour une manette dont il n'a pas répondu ce que les
//!   jeux en voient (une Station d'avant ne dit rien et ne reçoit rien) ;
//! - les mouvements et le doigt qui glisse sont regroupés par tranche de 4 ms,
//!   voyagent sur leur propre flux et ne sont jamais réessayés : chaque paquet
//!   porte un état entier, le suivant rattrape. Posé, levé et le clic du pavé partent tout de suite ;
//! - le gyroscope d'une tranche est la moyenne de ses mesures : la rotation
//!   totale que le jeu calcule reste juste ;
//! - une manette immobile n'envoie plus que dix états par seconde.
//!
//! Ce fichier ne fait que décider ; [`super::pipeline::InputPipeline`] envoie.

use std::collections::BTreeMap;
use std::time::Duration;

use kynput_rs::GamepadExtra;
use kynput_rs::gamepad_extra::safe_trigger;
pub use kynput_rs::gamepad_extra::{BATTERY_UNKNOWN, EFFECT_SIZE, Finger, PadModel, feature};

use super::PadId;

/// Mouvements regroupés, comme les axes.
pub const SLICE: Duration = Duration::from_millis(4);
/// Manette immobile : un état de temps en temps.
const STILL: Duration = Duration::from_millis(100);
/// Immobile : moins de 0,5 degré par seconde, et 0,02 g d'écart au dernier état parti.
const STILL_GYRO: i16 = 8;
const STILL_ACCEL: u16 = 160;
const GRAVITY: f32 = 9.80665;

/// Gyroscope (rad/s) dans l'unité du protocole : 1/16 de degré par seconde.
fn gyro_units(v: f32) -> f32 {
    v.to_degrees() * 16.0
}

/// Accéléromètre (m/s²) dans l'unité du protocole : 1/8192 de g.
fn accel_units(v: f32) -> i16 {
    (v / GRAVITY * 8192.0).round() as i16
}

#[derive(Default)]
struct Motion {
    /// Somme des mesures du gyroscope de la tranche, et leur nombre.
    sum: [f32; 3],
    count: u32,
    accel: [i16; 3],
    timestamp_us: u32,
    /// Dernier état parti, et quand.
    sent: Option<([i16; 3], [i16; 3], Duration)>,
    /// À partir quand la tranche en cours part.
    due: Option<Duration>,
}

impl Motion {
    fn state(&self) -> [i16; 3] {
        self.sum.map(|v| (v / self.count.max(1) as f32).round() as i16)
    }

    /// La manette n'a pas bougé depuis le dernier état parti.
    fn still(&self, gyro: [i16; 3]) -> bool {
        self.sent.is_some_and(|(sent, accel, _)| {
            gyro.iter().chain(&sent).all(|v| v.unsigned_abs() < STILL_GYRO as u16)
                && accel.iter().zip(self.accel).all(|(a, b)| a.abs_diff(b) < STILL_ACCEL)
        })
    }
}

#[derive(Default, Clone, Copy, PartialEq)]
struct Touch {
    fingers: [Finger; 2],
    click: bool,
    mute: bool,
}

#[derive(Default)]
struct Pad {
    /// Ce que la manette de l'appareil a ([`feature`]).
    has: u32,
    /// Ce que les jeux voient, et ce que cette manette-là prend.
    seen: Option<(PadModel, u32)>,
    motion: Motion,
    touch: Touch,
    /// Le numéro de contact de chaque doigt : un doigt reposé en est un autre,
    /// et une glisse en retard ne le déplace pas.
    contacts: [u8; 2],
    last_contact: u8,
    touch_sent: Touch,
    touch_due: Option<Duration>,
    battery: Option<(u8, bool)>,
    battery_sent: Option<(u8, bool)>,
    /// L'ordinateur a répondu de cette manette-là ([`PadExtras::answered`]) :
    /// ses effets sont pour elle. À part de `seen`, que le fil des entrées
    /// pose un peu plus tard.
    answered: bool,
    /// Un jeu tient ses gâchettes ou ses lumières.
    effect: bool,
    /// Son haut-parleur est allumé ([`speaker_effect`]).
    speaker: bool,
    /// Le dernier son joué, vibrations HD puis haut-parleur : le son voyage
    /// par paquets simples, un plus vieux peut arriver après.
    sound_seq: [Option<u16>; 2],
}

impl Pad {
    fn sends(&self, feature: u32) -> bool {
        self.has & self.seen.map_or(0, |(_, takes)| takes) & feature != 0
    }
}

/// Ce que les jeux voient d'une manette et ce qui marche ainsi (ligne
/// « Manette vue par les jeux »).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PadReport {
    pub id: PadId,
    /// `None` : une Station d'avant, qui ne le dit pas.
    pub seen: Option<PadModel>,
    /// Ce que la manette de l'appareil a.
    pub has: u32,
    /// Ce qui passe vraiment.
    pub works: u32,
}

#[derive(Default)]
pub struct PadExtras {
    /// L'annonce de l'ordinateur ; `None` : une Station d'avant.
    host: Option<(PadModel, u32)>,
    pads: BTreeMap<PadId, Pad>,
}

impl PadExtras {
    /// L'annonce de l'ordinateur (à chaque arrivée des entrées) : ce que
    /// chaque manette déjà branchée a, à lui dire.
    pub fn announced(&mut self, model: PadModel, features: u32) -> Vec<GamepadExtra> {
        self.host = Some((model, features));
        self.again()
    }

    /// Chaque manette se présente de nouveau : l'ordinateur redit alors ce que
    /// les jeux en voient et ce qu'ils lui demandent.
    pub fn again(&mut self) -> Vec<GamepadExtra> {
        let ids: Vec<PadId> = self.pads.keys().copied().collect();
        ids.into_iter().filter_map(|id| self.introduce(id)).collect()
    }

    /// Ce que l'ordinateur sait faire de mieux d'une DualSense.
    pub fn host(&self) -> Option<(PadModel, u32)> {
        self.host
    }

    /// Une manette (re)branchée sur l'ordinateur, à dire après son
    /// branchement : `None` s'il n'y a rien à dire.
    pub fn plugged(&mut self, id: PadId) -> Option<GamepadExtra> {
        self.pads.entry(id).or_default();
        self.introduce(id)
    }

    /// Ce que la manette de l'appareil a, dès que l'app le sait.
    pub fn set_features(&mut self, id: PadId, has: u32) -> Option<GamepadExtra> {
        let pad = self.pads.entry(id).or_default();
        if pad.has == has {
            return None;
        }
        pad.has = has;
        self.introduce(id)
    }

    /// Rien n'est dit d'une manette qui n'a que des touches.
    fn introduce(&mut self, id: PadId) -> Option<GamepadExtra> {
        let host = self.host?;
        let pad = self.pads.get_mut(&id)?;
        // Une autre manette chez l'ordinateur : tout est à redire. Celle de
        // l'appareil est la même : tenue par un jeu, elle est toujours à rendre.
        let known = Pad { has: pad.has, battery: pad.battery, touch: pad.touch, contacts: pad.contacts, last_contact: pad.last_contact, effect: pad.effect, speaker: pad.speaker, ..Pad::default() };
        *pad = known;
        let features = pad.has & host.1;
        (pad.has != 0).then_some(GamepadExtra::Caps { id, features })
    }

    pub fn unplugged(&mut self, id: PadId) {
        self.pads.remove(&id);
    }

    /// L'ordinateur dit ce que les jeux voient d'une manette ; la batterie,
    /// connue depuis le branchement, part alors.
    pub fn seen(&mut self, id: PadId, model: PadModel, features: u32) -> Vec<GamepadExtra> {
        let Some(pad) = self.pads.get_mut(&id) else { return vec![] };
        pad.seen = Some((model, features));
        // Une manette recréée par l'ordinateur compte de nouveau depuis le début.
        pad.sound_seq = [None; 2];
        let mut out: Vec<GamepadExtra> = self.battery_due(id).into_iter().collect();
        out.extend(self.touch_due(id));
        out
    }

    /// Une manette a des mouvements à donner : l'app peut allumer ses
    /// capteurs (et les éteindre sinon).
    pub fn wants_motion(&self, id: PadId) -> bool {
        self.pads.get(&id).is_some_and(|p| p.sends(feature::MOTION))
    }

    /// Mesure du gyroscope (rad/s, axes de SDL) ou de l'accéléromètre (m/s²).
    /// `true` : une tranche commence, réveiller le fil des entrées.
    pub fn sensor(&mut self, id: PadId, gyro: bool, data: [f32; 3], timestamp_us: u64, now: Duration) -> bool {
        let Some(pad) = self.pads.get_mut(&id).filter(|p| p.sends(feature::MOTION)) else { return false };
        let m = &mut pad.motion;
        if !gyro {
            m.accel = data.map(accel_units);
            return false;
        }
        for (sum, v) in m.sum.iter_mut().zip(data) {
            *sum += gyro_units(v);
        }
        m.count += 1;
        m.timestamp_us = timestamp_us as u32;
        if m.due.is_some() {
            return false;
        }
        m.due = Some(now + SLICE);
        true
    }

    /// Un doigt (0 ou 1) posé, déplacé (0 à 1 depuis la gauche et le haut) ou
    /// levé. Rend ce qui part tout de suite ; un déplacement attend sa
    /// tranche ([`Self::next_deadline`]).
    pub fn finger(&mut self, id: PadId, finger: usize, at: Option<(f32, f32)>, now: Duration) -> Option<GamepadExtra> {
        let pad = self.pads.get_mut(&id)?;
        let slot = pad.touch.fingers.get_mut(finger)?;
        let units = |v: f32| (v.clamp(0.0, 1.0) * 65_535.0).round() as u16;
        let was = slot.is_some();
        *slot = at.map(|(x, y)| (units(x), units(y)));
        if was == at.is_some() {
            if pad.touch != pad.touch_sent && pad.touch_due.is_none() && pad.sends(feature::TOUCHPAD) {
                pad.touch_due = Some(now + SLICE);
            }
            return None;
        }
        if at.is_some() {
            // Sept bits, comme dans le rapport de la manette.
            pad.last_contact = (pad.last_contact + 1) & 0x7f;
            pad.contacts[finger] = pad.last_contact;
        }
        self.touch_due(id)
    }

    /// Clic du pavé tactile.
    pub fn click(&mut self, id: PadId, pressed: bool) -> Option<GamepadExtra> {
        self.pads.get_mut(&id)?.touch.click = pressed;
        self.touch_due(id)
    }

    /// Touche du micro.
    pub fn mute(&mut self, id: PadId, pressed: bool) -> Option<GamepadExtra> {
        self.pads.get_mut(&id)?.touch.mute = pressed;
        self.touch_due(id)
    }

    /// Batterie (0 à 100 ; [`BATTERY_UNKNOWN`]) et charge.
    pub fn battery(&mut self, id: PadId, percent: u8, charging: bool) -> Option<GamepadExtra> {
        self.pads.get_mut(&id)?.battery = Some((percent, charging));
        self.battery_due(id)
    }

    fn battery_due(&mut self, id: PadId) -> Option<GamepadExtra> {
        let pad = self.pads.get_mut(&id).filter(|p| p.sends(feature::BATTERY) && p.battery != p.battery_sent)?;
        pad.battery_sent = pad.battery;
        let (percent, charging) = pad.battery?;
        Some(GamepadExtra::Battery { id, percent, charging })
    }

    fn touch_due(&mut self, id: PadId) -> Option<GamepadExtra> {
        let pad = self.pads.get_mut(&id).filter(|p| p.sends(feature::TOUCHPAD | feature::MUTE) && p.touch != p.touch_sent)?;
        pad.touch_due = None;
        pad.touch_sent = pad.touch;
        let Touch { fingers, click, mute } = pad.touch;
        Some(GamepadExtra::Touch { id, fingers, contacts: pad.contacts, click, mute })
    }

    /// Des doigts déjà posés qui ont glissé, rien d'autre : à part des touches.
    fn slide_due(&mut self, id: PadId) -> Option<GamepadExtra> {
        let pad = self.pads.get(&id)?;
        let (now, sent, contacts) = (pad.touch, pad.touch_sent, pad.contacts);
        let same = now.fingers.map(|f| f.is_some()) == sent.fingers.map(|f| f.is_some());
        let slid = same && (now.click, now.mute) == (sent.click, sent.mute);
        let due = self.touch_due(id)?;
        Some(if slid { GamepadExtra::Slide { id, fingers: now.fingers, contacts } } else { due })
    }

    /// Ce dont la tranche est finie.
    pub fn due(&mut self, now: Duration) -> Vec<GamepadExtra> {
        let mut out = Vec::new();
        let touches: Vec<PadId> = self.pads.iter().filter(|(_, p)| p.touch_due.is_some_and(|at| at <= now)).map(|(id, _)| *id).collect();
        for id in touches {
            out.extend(self.slide_due(id));
        }
        for (&id, pad) in &mut self.pads {
            let m = &mut pad.motion;
            if m.due.is_none_or(|at| at > now) {
                continue;
            }
            m.due = None;
            let gyro = m.state();
            let still = m.still(gyro) && m.sent.is_some_and(|(_, _, at)| now < at + STILL);
            (m.sum, m.count) = ([0.0; 3], 0);
            if still {
                continue;
            }
            m.sent = Some((gyro, m.accel, now));
            out.push(GamepadExtra::Motion { id, timestamp_us: m.timestamp_us, gyro, accel: m.accel });
        }
        out
    }

    pub fn next_deadline(&self) -> Option<Duration> {
        self.pads.values().flat_map(|p| [p.motion.due, p.touch_due]).flatten().min()
    }

    /// La session passe derrière, l'app prend la manette ou le droit est
    /// retiré : plus de doigt posé, plus de rotation pour le jeu.
    pub fn rest(&mut self) -> Vec<GamepadExtra> {
        let mut out = Vec::new();
        for (&id, pad) in &mut self.pads {
            pad.touch = Touch::default();
            pad.touch_due = None;
            if pad.touch != pad.touch_sent {
                pad.touch_sent = pad.touch;
                out.push(GamepadExtra::Touch { id, fingers: [None; 2], contacts: pad.contacts, click: false, mute: false });
            }
            let m = &mut pad.motion;
            (m.sum, m.count, m.due) = ([0.0; 3], 0, None);
            if let Some((gyro, accel, _)) = m.sent.take()
                && gyro != [0; 3]
            {
                out.push(GamepadExtra::Motion { id, timestamp_us: m.timestamp_us, gyro: [0; 3], accel });
            }
        }
        out
    }

    /// La réponse de l'ordinateur arrive (`Model`) ; à noter dès sa réception,
    /// avant que [`Self::seen`] ne la traite : ses effets la suivent de près,
    /// et il ne les redit pas.
    pub fn answered(&mut self, id: PadId) {
        if let Some(pad) = self.pads.get_mut(&id) {
            pad.answered = true;
        }
    }

    /// Un jeu demande des gâchettes ou des lumières : `true` si cette manette
    /// en a. L'ordinateur répond d'une manette avant d'en envoyer les effets :
    /// un effet plus tôt est celui de la manette d'avant, encore en route.
    pub fn effect(&mut self, id: PadId) -> bool {
        let Some(pad) = self.pads.get_mut(&id).filter(|p| p.answered) else { return false };
        let takes = pad.has & (feature::TRIGGERS | feature::LIGHTBAR | feature::PLAYER_LEDS | feature::MUTE) != 0;
        pad.effect |= takes;
        takes
    }

    /// Le son d'un jeu pour cette manette ([`feature::HD_HAPTICS`] ou
    /// [`feature::SPEAKER`]) : `true` si elle le joue. Un son arrivé après un
    /// plus récent ne se joue plus.
    pub fn sounds(&mut self, id: PadId, feature: u32, seq: u16) -> bool {
        let Some(pad) = self.pads.get_mut(&id).filter(|p| p.answered && p.sends(feature)) else { return false };
        let last = &mut pad.sound_seq[usize::from(feature == feature::SPEAKER)];
        let newer = last.is_none_or(|last| (seq.wrapping_sub(last) as i16) > 0);
        if newer {
            *last = Some(seq);
        }
        newer
    }

    /// Son haut-parleur va servir : `true` s'il faut d'abord l'allumer.
    pub fn speaker_on(&mut self, id: PadId) -> bool {
        self.pads.get_mut(&id).is_some_and(|p| !std::mem::replace(&mut p.speaker, true))
    }

    /// Les haut-parleurs allumés par un jeu, à rendre à eux-mêmes ; d'une
    /// seule manette ou de toutes.
    pub fn take_speakers(&mut self, only: Option<PadId>) -> Vec<PadId> {
        let one = |id: &PadId| only.is_none_or(|o| o == *id);
        self.pads.iter_mut().filter_map(|(id, p)| (one(id) && std::mem::take(&mut p.speaker)).then_some(*id)).collect()
    }

    /// L'ordinateur va perdre cette manette (elle y change de forme, ou la
    /// liaison repart) : ses effets ne comptent plus. `true` : un jeu la
    /// tenait, elle est à rendre à elle-même ([`reset_effect`]).
    pub fn leaves(&mut self, id: PadId) -> bool {
        let Some(pad) = self.pads.get_mut(&id) else { return false };
        pad.seen = None;
        pad.answered = false;
        std::mem::take(&mut pad.effect)
    }

    /// Les manettes qu'un jeu tenait, à rendre à elles-mêmes ([`reset_effect`]).
    pub fn take_effects(&mut self) -> Vec<PadId> {
        self.pads.iter_mut().filter_map(|(id, p)| std::mem::take(&mut p.effect).then_some(*id)).collect()
    }

    pub fn report(&self) -> Vec<PadReport> {
        self.pads
            .iter()
            .map(|(&id, p)| PadReport { id, seen: p.seen.map(|s| s.0), has: p.has, works: p.has & p.seen.map_or(0, |s| s.1) })
            .collect()
    }
}

/// Rapport d'effets qui rend une manette à elle-même : gâchettes libres,
/// lumière et voyants du joueur (les couleurs de SDL).
pub fn reset_effect(id: PadId) -> [u8; EFFECT_SIZE] {
    const COLORS: [[u8; 3]; 4] = [[0, 0, 0x40], [0x40, 0, 0], [0, 0x40, 0], [0x20, 0, 0x20]];
    const LEDS: [u8; 4] = [0x04, 0x0a, 0x15, 0x1b];
    let player = id as usize % 4;
    let mut r = [0u8; EFFECT_SIZE];
    r[0] = 0x04 | 0x08;
    r[1] = 0x01 | 0x04 | 0x10;
    r[10] = 0x05;
    r[21] = 0x05;
    r[43] = LEDS[player] | 0x20;
    r[44..47].copy_from_slice(&COLORS[player]);
    r
}

/// Rapport d'effets qui envoie le son au haut-parleur de la manette, au volume
/// que lui donne Linux, ou qui lui rend son chemin d'origine : sans lui, une
/// DualSense garde son haut-parleur muet. Jamais demandé par l'ordinateur : ce
/// n'est pas à un jeu de régler le volume de la manette ([`safe_effect`]).
pub fn speaker_effect(on: bool) -> [u8; EFFECT_SIZE] {
    let mut r = [0u8; EFFECT_SIZE];
    r[0] = 0x80;
    if on {
        r[0] |= 0x20;
        r[1] = 0x80;
        r[5] = 0x64;
        r[7] = 0x30;
        r[37] = 0x02;
    }
    r
}

/// Les manettes qu'un jeu tient encore, pour une app qui joue elle-même les
/// effets : à rendre avant de fermer SDL, quand l'app se quitte sans attendre
/// que la session le fasse.
#[derive(Default)]
pub struct HeldEffects(std::collections::BTreeSet<PadId>);

impl HeldEffects {
    /// Un effet joué sur cette manette, ou la manette rendue.
    pub fn played(&mut self, id: PadId, report: &[u8]) {
        if report == reset_effect(id) {
            self.0.remove(&id);
        } else {
            self.0.insert(id);
        }
    }

    /// La manette est débranchée de l'appareil.
    pub fn forget(&mut self, id: PadId) {
        self.0.remove(&id);
    }

    /// Ce qu'il faut jouer pour tout rendre, une fois.
    pub fn give_back(&mut self) -> Vec<(PadId, [u8; EFFECT_SIZE])> {
        std::mem::take(&mut self.0).into_iter().map(|id| (id, reset_effect(id))).collect()
    }
}

/// Ne laisse d'un rapport d'effets que les gâchettes et les lumières : ni
/// volume, ni micro, ni mise en veille de la manette, ni mode de réglage des
/// gâchettes ([`safe_trigger`]), quoi qu'envoie l'ordinateur.
pub fn safe_effect(report: &[u8; EFFECT_SIZE]) -> [u8; EFFECT_SIZE] {
    let mut r = [0u8; EFFECT_SIZE];
    r[0] = report[0] & (0x04 | 0x08);
    r[1] = report[1] & (0x01 | 0x04 | 0x10);
    r[8] = report[8];
    r[10..32].copy_from_slice(&report[10..32]);
    safe_trigger(&mut r[10..21]);
    safe_trigger(&mut r[21..32]);
    r[38] = report[38] & (0x01 | 0x02);
    r[41..47].copy_from_slice(&report[41..47]);
    r
}

/// La couleur de la barre lumineuse dans un rapport d'effets, s'il en parle.
pub fn effect_color(report: &[u8]) -> Option<[u8; 3]> {
    (report.len() >= EFFECT_SIZE && report[1] & 0x04 != 0).then(|| [report[44], report[45], report[46]])
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: u32 = 0x7f;
    const MS: Duration = Duration::from_millis(1);

    /// Une manette complète, vue comme une DualSense.
    fn ready() -> PadExtras {
        let mut x = PadExtras::default();
        assert_eq!(x.plugged(0), None);
        assert_eq!(x.set_features(0, ALL), None, "l'ordinateur n'a rien annoncé");
        assert_eq!(x.announced(PadModel::DualSense, ALL), [GamepadExtra::Caps { id: 0, features: ALL }]);
        x.answered(0);
        assert!(x.seen(0, PadModel::DualSense, ALL).is_empty());
        x
    }

    fn turn(x: &mut PadExtras, dps: f32, us: u64, now: Duration) -> bool {
        x.sensor(0, false, [0.0, GRAVITY, 0.0], us, now);
        x.sensor(0, true, [dps.to_radians(), 0.0, 0.0], us, now)
    }

    #[test]
    fn station_d_avant_rien_ne_part() {
        let mut x = PadExtras::default();
        x.plugged(0);
        x.set_features(0, ALL);
        assert!(!turn(&mut x, 100.0, 0, MS));
        assert_eq!(x.finger(0, 0, Some((0.5, 0.5)), MS), None);
        assert_eq!(x.click(0, true), None);
        assert_eq!(x.battery(0, 50, false), None);
        assert!(x.due(MS * 100).is_empty() && x.rest().is_empty());
        assert_eq!(x.next_deadline(), None);
        assert_eq!(x.report(), [PadReport { id: 0, seen: None, has: ALL, works: 0 }]);
    }

    #[test]
    fn rien_avant_de_savoir_ce_que_voient_les_jeux() {
        let mut x = PadExtras::default();
        x.set_features(0, ALL);
        x.announced(PadModel::DualSense, ALL);
        assert!(!turn(&mut x, 100.0, 0, MS));
        assert_eq!(x.battery(0, 50, false), None);
        x.finger(0, 0, Some((0.0, 1.0)), MS);
        // Le doigt déjà posé et la batterie déjà connue partent alors.
        assert_eq!(
            x.seen(0, PadModel::DualSense, ALL),
            [
                GamepadExtra::Battery { id: 0, percent: 50, charging: false },
                GamepadExtra::Touch { id: 0, fingers: [Some((0, 65535)), None], contacts: [1, 0], click: false, mute: false }
            ]
        );
        assert!(turn(&mut x, 100.0, 0, MS));
    }

    #[test]
    fn vue_comme_une_xbox_rien_ne_part() {
        let mut x = ready();
        x.seen(0, PadModel::Xbox, 0);
        assert!(!x.wants_motion(0));
        assert!(!turn(&mut x, 100.0, 0, MS));
        assert_eq!(x.report()[0].works, 0);
    }

    #[test]
    fn mouvement_moyen_d_une_tranche() {
        let mut x = ready();
        assert!(turn(&mut x, 100.0, 1_000, MS), "une tranche commence");
        assert!(!turn(&mut x, 200.0, 3_000, MS * 2));
        assert!(x.due(MS * 4).is_empty());
        assert_eq!(x.next_deadline(), Some(MS * 5));
        // 100 puis 200 degrés par seconde : 150 sur la tranche, à l'heure de la dernière mesure.
        assert_eq!(x.due(MS * 5), [GamepadExtra::Motion { id: 0, timestamp_us: 3_000, gyro: [2400, 0, 0], accel: [0, 8192, 0] }]);
        assert!(x.due(MS * 50).is_empty());
        // Au-delà de ce que tient le protocole : borné.
        turn(&mut x, 9_000.0, 5_000, MS * 60);
        assert!(matches!(x.due(MS * 64)[..], [GamepadExtra::Motion { gyro: [i16::MAX, 0, 0], .. }]));
    }

    #[test]
    fn manette_posee_dix_etats_par_seconde() {
        let mut x = ready();
        let mut sent = 0;
        for i in 1..=250u32 {
            turn(&mut x, 0.2, u64::from(i) * 4_000, MS * 4 * i);
            sent += x.due(MS * 4 * i + SLICE).len();
        }
        assert!((9..=11).contains(&sent), "{sent} états en une seconde");
        // Elle bouge : tout de suite.
        turn(&mut x, 5.0, 2_000_000, MS * 2_000);
        assert_eq!(x.due(MS * 2_004).len(), 1);
        turn(&mut x, 0.0, 2_004_000, MS * 2_005);
        assert_eq!(x.due(MS * 2_009).len(), 1, "l'arrêt aussi");
    }

    #[test]
    fn pave_tactile() {
        let mut x = ready();
        assert!(x.finger(0, 0, Some((0.0, 0.0)), MS).is_some(), "posé : tout de suite");
        assert_eq!(x.finger(0, 0, Some((0.5, 0.0)), MS), None, "glisse : à la tranche");
        assert_eq!(x.next_deadline(), Some(MS * 5));
        assert_eq!(x.due(MS * 5), [GamepadExtra::Slide { id: 0, fingers: [Some((32768, 0)), None], contacts: [1, 0] }], "à part des touches");
        assert!(x.finger(0, 0, Some((0.6, 0.0)), MS * 6).is_none());
        // Le clic emporte la position en attente.
        let Some(GamepadExtra::Touch { fingers, click: true, .. }) = x.click(0, true) else { panic!() };
        assert_eq!(fingers[0], Some((39321, 0)));
        assert_eq!(x.next_deadline(), None);
        assert_eq!(x.finger(0, 2, Some((0.0, 0.0)), MS), None, "deux doigts seulement");
        assert_eq!(x.rest(), [GamepadExtra::Touch { id: 0, fingers: [None; 2], contacts: [1, 0], click: false, mute: false }]);
        assert!(x.rest().is_empty());
    }

    /// Levé puis reposé : un autre contact, que porte aussi la glisse suivante.
    #[test]
    fn un_doigt_repose_est_un_autre_contact() {
        let mut x = ready();
        let contacts = |e: Option<GamepadExtra>| match e {
            Some(GamepadExtra::Touch { contacts, .. } | GamepadExtra::Slide { contacts, .. }) => contacts,
            other => panic!("{other:?}"),
        };
        assert_eq!(contacts(x.finger(0, 0, Some((0.1, 0.1)), MS)), [1, 0]);
        assert_eq!(contacts(x.finger(0, 1, Some((0.9, 0.9)), MS)), [1, 2]);
        x.finger(0, 0, None, MS);
        assert_eq!(contacts(x.finger(0, 0, Some((0.5, 0.5)), MS)), [3, 2]);
        x.finger(0, 0, Some((0.6, 0.5)), MS);
        assert_eq!(contacts(x.due(MS * 9).pop()), [3, 2]);
        // La session revient, la manette est rebranchée : la suite, pas le début.
        x.plugged(0);
        x.seen(0, PadModel::DualSense, ALL);
        x.finger(0, 0, None, MS);
        assert_eq!(contacts(x.finger(0, 0, Some((0.5, 0.5)), MS)), [4, 2]);
        for _ in 0..200 {
            x.finger(0, 0, None, MS);
            assert!(contacts(x.finger(0, 0, Some((0.5, 0.5)), MS))[0] < 128);
        }
    }

    #[test]
    fn la_rotation_s_arrete_avec_la_session() {
        let mut x = ready();
        turn(&mut x, 90.0, 7, MS);
        x.due(MS * 5);
        turn(&mut x, 90.0, 9, MS * 6);
        assert!(matches!(x.rest()[..], [GamepadExtra::Motion { gyro: [0, 0, 0], accel: [0, 8192, 0], .. }]));
        assert!(x.due(MS * 100).is_empty(), "la tranche en cours est oubliée");
    }

    #[test]
    fn rebranchee_tout_est_a_redire() {
        let mut x = ready();
        assert!(x.battery(0, 80, false).is_some());
        assert_eq!(x.battery(0, 80, false), None);
        assert_eq!(x.plugged(0), Some(GamepadExtra::Caps { id: 0, features: ALL }));
        assert_eq!(x.battery(0, 80, false), None, "pas avant la réponse");
        assert_eq!(x.seen(0, PadModel::DualSense, ALL).len(), 1);
        x.unplugged(0);
        assert!(x.report().is_empty());
    }

    #[test]
    fn manette_sans_rien_de_plus() {
        let mut x = PadExtras::default();
        x.announced(PadModel::DualSense, ALL);
        assert_eq!(x.plugged(3), None, "rien à dire d'une manette qui n'a que des touches");
        assert!(!x.effect(3));
        assert!(!x.effect(9), "manette inconnue");
    }

    #[test]
    fn effets_rendus() {
        let mut x = ready();
        assert!(x.effect(0));
        assert_eq!(x.take_effects(), [0]);
        assert!(x.take_effects().is_empty());
        let r = reset_effect(1);
        assert_eq!((r[0], r[10], r[21]), (0x0c, 0x05, 0x05));
        assert_eq!(effect_color(&r), Some([0x40, 0, 0]));
        assert_eq!(effect_color(&[0; EFFECT_SIZE]), None);
    }

    /// Une manette tenue par un jeu qui change de forme chez l'ordinateur, ou
    /// dont la liaison repart, reste à rendre jusqu'à ce que ce soit fait.
    #[test]
    fn un_effet_survit_au_rebranchement() {
        let mut x = ready();
        assert!(x.effect(0));
        x.plugged(0);
        assert_eq!(x.take_effects(), [0], "rebranchée sans être rendue : pas oubliée");
        x.answered(0);
        assert!(x.effect(0));
        assert!(x.leaves(0));
        assert!(!x.leaves(0), "rendue une fois");
        assert!(!x.effect(0), "encore en route : celui de la manette d'avant");
        x.plugged(0);
        assert!(!x.effect(0), "l'ordinateur n'a pas encore répondu");
        x.answered(0);
        assert!(x.effect(0));
        assert!(!x.leaves(7));
    }

    #[test]
    fn effets_rendus_en_quittant_l_app() {
        let mut held = HeldEffects::default();
        for id in [0, 1, 2, 3] {
            held.played(id, &[1; EFFECT_SIZE]);
        }
        held.played(1, &reset_effect(1));
        held.forget(2);
        assert_eq!(held.give_back(), [(0, reset_effect(0)), (3, reset_effect(3))]);
        assert!(held.give_back().is_empty());
    }

    #[test]
    fn effets_sans_volume_ni_veille() {
        let r = safe_effect(&[0xff; EFFECT_SIZE]);
        assert_eq!((r[0], r[1], r[38]), (0x0c, 0x15, 0x03));
        assert!(r[2..8].iter().chain(&r[32..38]).all(|b| *b == 0) && r[9] == 0);
        assert!(r[44..47].iter().all(|b| *b == 0xff));
    }

    /// 0xFC à 0xFE règlent le moteur d'une gâchette : jamais jusqu'à la manette.
    #[test]
    fn gachettes_sans_mode_de_reglage() {
        let mut report = [0u8; EFFECT_SIZE];
        report[0] = 0x0c;
        for mode in [0xfc, 0xfd, 0xfe, 0xff, 0x00, 0x24] {
            (report[10], report[11], report[21], report[22]) = (mode, 9, 0x25, 9);
            let r = safe_effect(&report);
            assert_eq!((r[10], r[11], r[21], r[22]), (0x05, 0, 0x25, 9), "{mode:#04x}");
        }
    }
}
