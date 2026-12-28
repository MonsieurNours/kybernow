//! Le décodeur d'image qui accepte tout et ne rend rien, qui refuse de
//! s'ouvrir ou qui lâche en cours de route : quoi essayer ensuite, écrit une
//! fois (Bbox 4K et Freebox Player, 12/2026 : le son arrive, jamais l'image).
//!
//! [`Ladder`] ne décode rien et n'appelle rien : l'app lui dit ce qu'elle
//! donne au décodeur et ce qu'il rend, elle répond par une [`Action`]. Le
//! temps est donné par l'app : tout se vérifie sans horloge ni appareil.
//!
//! Les paliers, dans l'ordre ([`Rung`]) : l'ouverture habituelle ; sans les
//! clés des fabricants ni la faible latence ; à la taille exacte du flux, ses
//! paramètres donnés d'avance ; la même en H.264 si la session peut changer
//! de format ; le décodeur logiciel, qui fait baisser la définition s'il ne
//! suit pas. Un appareil qui marche reste au premier : rien n'y change, et un
//! seul compteur est lu à chaque image.
//!
//! Un refus ou une erreur peut être passager (décodeur ou surface encore pris
//! ailleurs) : le même palier est réessayé avant d'être quitté.
//!
//! [`Memory`] retient pour l'appareil ce qui a marché, pour un format, une
//! définition et un HDR donnés, tant que ni le système ni l'app n'ont changé,
//! et pas plus de quelques jours : l'ouverture habituelle est alors retentée.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::console::Mode;
use crate::i18n::{self, Lang};
use crate::media::{FOURCC_AV1, FOURCC_H264, FOURCC_HEVC};
use crate::profile::{Capabilities, Codec};

/// Sans une seule image rendue au bout de ce temps, le décodeur est muet. Un
/// décodeur matériel rend sa première image en moins de 300 ms, un logiciel
/// qui garde seize images d'avance en 530 ms à 30 images par seconde ; et les
/// deux premiers paliers tiennent dans les 4 s de la veille de la session.
pub const MUTE_AFTER: Duration = Duration::from_millis(1500);
/// Le même délai pour une ouverture qui a déjà marché sur cet appareil : elle
/// n'est quittée qu'à coup plus sûr.
pub const MUTE_AFTER_KNOWN: Duration = Duration::from_secs(3);
/// Images que le décodeur doit avoir prises d'abord : un écran presque
/// immobile en envoie peu, et un décodeur sans faible latence en garde
/// jusqu'à seize avant de rendre la première.
pub const MUTE_FRAMES: u32 = 20;
/// Ou autant de fois plein sans avoir rien rendu : il a calé.
pub const MUTE_FULL: u32 = 3;
/// Un refus, ou une erreur avant la première image : le même palier est
/// réessayé à ce rythme, et quitté après [`RETRIES`] échecs sur
/// [`RETRY_FOR`] au moins (décodeur ou surface encore pris ailleurs).
pub const RETRY_EVERY: Duration = Duration::from_millis(250);
pub const RETRIES: u32 = 3;
pub const RETRY_FOR: Duration = Duration::from_secs(1);
/// En cours de route : autant de temps et d'images avalées sans rien rendre
/// (aucun décodeur n'en garde soixante), il est refait.
pub const STALL_AFTER: Duration = Duration::from_secs(3);
pub const STALL_FRAMES: u32 = 60;
/// Refait autant de fois en [`BREAKS_WITHIN`] : ce palier ne tient pas.
pub const BREAKS: usize = 3;
pub const BREAKS_WITHIN: Duration = Duration::from_secs(30);
/// Des images pendant ce temps : ce palier marche, il est retenu.
pub const PROVEN_AFTER: Duration = Duration::from_secs(5);
/// Un repli retenu sert autant de sessions, ou autant de jours ; ensuite,
/// l'ouverture habituelle est retentée.
pub const KEPT_SESSIONS: u32 = 10;
pub const KEPT_DAYS: u32 = 7;
/// Décodeur logiciel : autant d'images refusées faute de place en
/// [`LATE_WITHIN`], il ne suit pas.
pub const LATE_FRAMES: u32 = 3;
pub const LATE_WITHIN: Duration = Duration::from_secs(3);
/// Le dernier cran de définition ([`software_mode`]).
pub const LAST_LEVEL: u8 = 2;

/// Comment ouvrir le décodeur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rung {
    /// L'ouverture habituelle : faible latence et clés des fabricants.
    #[default]
    Full,
    /// Sans les clés des fabricants, ni la faible latence.
    Plain,
    /// De même, à la taille exacte du flux et ses paramètres donnés à
    /// l'ouverture.
    Exact,
    /// Le décodeur logiciel d'Android.
    Software,
}

impl Rung {
    /// Pour le journal.
    pub fn label(self) -> &'static str {
        match self {
            Self::Full => "habituel",
            Self::Plain => "sans clés de fabricant",
            Self::Exact => "taille exacte et paramètres du flux",
            Self::Software => "logiciel",
        }
    }
}

/// Ce que la session doit changer pour cet appareil
/// ([`crate::session::Session::decoder_fallback`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Fallback {
    /// L'image en H.264, 4:2:0, SDR.
    pub h264: bool,
    /// La définition d'un décodeur logiciel ([`software_mode`]) ; `None` :
    /// celle de la session.
    pub level: Option<u8>,
}

/// La définition que demande un décodeur logiciel : 1080p au plus, puis 720p,
/// puis 720p à 30 Hz. Les proportions restent, la définition ne monte jamais.
pub fn software_mode(mode: Mode, level: u8) -> Mode {
    let lines = if level == 0 { 1080 } else { 720 };
    let (short, long) = (mode.width.min(mode.height), mode.width.max(mode.height));
    let k = (lines as f64 / short.max(1) as f64).min(lines as f64 * 16.0 / 9.0 / long.max(1) as f64).min(1.0);
    let even = |v: u32| if k >= 1.0 { v } else { ((v as f64 * k / 2.0).round() as u32 * 2).max(2) };
    Mode { width: even(mode.width), height: even(mode.height), refresh: if level >= LAST_LEVEL { mode.refresh.min(30) } else { mode.refresh } }
}

/// Ce que la session sait changer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Ability {
    /// Son format (pas un invité, ni une console PlayStation).
    pub h264: bool,
    /// Sa définition (écran virtuel de l'hôte).
    pub level: bool,
}

/// Le flux à décoder, tel que la session le demande ou le reçoit : ce qui
/// marche pour l'un ne dit rien d'un autre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Stream {
    /// `media::FOURCC_*` (0 : pas encore connu).
    pub format: u32,
    pub hdr: bool,
    pub width: u32,
    pub height: u32,
}

/// Ce que l'app fait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Rien.
    Keep,
    /// Fermer le décodeur et le rouvrir au palier [`Ladder::rung`] (parfois
    /// le même), sur une prochaine image clé, quand [`Ladder::ready`] le dit.
    Reopen,
    /// Fermer le décodeur et attendre un flux neuf : la session change selon
    /// [`Ladder::fallback`].
    Restart,
    /// Plus rien à essayer : la session finit avec sa raison
    /// ([`crate::session::Session::decoder_failed`]).
    GiveUp,
}

/// Ce que l'app dit du décodeur dans son journal, rendu une fois.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    /// Muet : tant d'images données, aucune rendue, en tant de temps.
    Mute { frames: u32, after: Duration },
    /// Il ne s'ouvre pas.
    Refused,
    /// Son ouverture n'a jamais rendu la main au flux d'avant.
    Stuck,
    /// Une erreur avant la première image.
    Failed,
    /// Refait trop souvent.
    Unstable,
    /// Logiciel, il ne suit pas.
    Late,
}

/// L'état du décodeur ouvert.
#[derive(Debug, Clone, Copy, Default)]
struct Run {
    /// La première image donnée.
    first: Option<Instant>,
    /// Les images que le décodeur a prises, et les fois où il était plein.
    accepted: u32,
    full: u32,
    outputs: u64,
    first_out: Option<Instant>,
    /// Depuis la dernière image rendue : la première avalée, et combien.
    swallowed: Option<(Instant, u32)>,
    /// Images refusées faute de place, depuis quand.
    late: Option<(Instant, u32)>,
}

/// Les échecs d'affilée d'un palier avant sa première image.
#[derive(Debug, Clone, Copy)]
struct Misses {
    first: Instant,
    last: Instant,
    count: u32,
}

/// Les paliers d'une session, d'un flux à l'autre.
#[derive(Debug, Clone)]
pub struct Ladder {
    ability: Ability,
    memory: Memory,
    /// Le flux demandé par la session, et le format reçu (H.264 après un repli).
    wanted: Stream,
    format: u32,
    rung: Rung,
    level: Option<u8>,
    run: Run,
    misses: Option<Misses>,
    breaks: Vec<Instant>,
    /// Une ouverture est en cours.
    opening: bool,
    gave_up: bool,
    learned: bool,
    /// Ce palier vient de la mémoire.
    recalled: bool,
    /// Un palier a été quitté pour autre chose qu'un décodeur muet : la cause
    /// a pu être passagère, rien n'est à retenir de cette session.
    doubt: bool,
    trouble: Option<Trouble>,
}

impl Ladder {
    /// `wanted` : ce que la session demande ; ce que l'appareil a retenu pour
    /// lui sert d'emblée.
    pub fn new(wanted: Stream, ability: Ability, memory: Memory) -> Self {
        let mut l = Self {
            ability,
            memory,
            wanted,
            format: wanted.format,
            rung: Rung::Full,
            level: None,
            run: Run::default(),
            misses: None,
            breaks: Vec::new(),
            opening: false,
            gave_up: false,
            learned: false,
            recalled: false,
            doubt: false,
            trouble: None,
        };
        l.want(wanted);
        l
    }

    fn want(&mut self, wanted: Stream) {
        self.wanted = wanted;
        self.restart();
        let known = self.memory.get(&wanted).filter(|k| k.format == wanted.format || self.ability.h264);
        if let Some(k) = known {
            (self.format, self.rung) = (k.format, k.rung);
            self.level = k.level.filter(|_| self.ability.level);
            self.recalled = true;
        }
    }

    /// La Station a redémarré, la session reprend du début : l'ouverture
    /// habituelle, sans ce qui était retenu.
    pub fn restart(&mut self) {
        self.format = self.wanted.format;
        self.rung = Rung::Full;
        self.level = None;
        self.run = Run::default();
        self.misses = None;
        self.breaks.clear();
        self.opening = false;
        self.gave_up = false;
        self.learned = false;
        self.recalled = false;
        self.doubt = false;
    }

    /// Le flux reçu. Un autre que celui attendu (profil, HDR ou définition
    /// changés en session) : on repart de ce que l'appareil en a retenu.
    pub fn stream(&mut self, s: Stream) -> Action {
        // Après un repli, la session a elle-même changé le format, le HDR ou la définition.
        let expected = s.format == self.format && (self.fallback() != Fallback::default() || s == self.wanted);
        if s.format != 0 && !expected {
            self.want(s);
            if self.fallback() != Fallback::default() {
                return Action::Restart;
            }
        }
        Action::Keep
    }

    pub fn rung(&self) -> Rung {
        self.rung
    }

    /// Ce que la session doit changer, à lui dire chaque fois que cela change.
    pub fn fallback(&self) -> Fallback {
        Fallback { h264: self.format == FOURCC_H264 && self.wanted.format != FOURCC_H264, level: self.level }
    }

    /// Le dernier ennui, une fois (journal).
    pub fn take_trouble(&mut self) -> Option<Trouble> {
        self.trouble.take()
    }

    /// L'appareil a déjà affiché ce format pendant une session : si plus rien
    /// ne sort, la Station peut être en cause.
    pub fn decoded_before(&self) -> bool {
        self.memory.decoded.contains(&self.wanted.format) || self.memory.decoded.contains(&self.format)
    }

    /// Le moment d'ouvrir est venu : pas aussitôt après un échec.
    pub fn ready(&self, now: Instant) -> bool {
        self.misses.is_none_or(|m| now.saturating_duration_since(m.last) >= RETRY_EVERY)
    }

    /// Juste avant d'ouvrir un décodeur (puis [`Self::opened`],
    /// [`Self::refused`] ou [`Self::surface_gone`]). Si l'ouverture d'avant
    /// n'a jamais fini, son fil est bloqué et la session a relancé le flux
    /// faute d'image : ce palier ne convient pas.
    pub fn opening(&mut self) -> Action {
        let action = if self.opening { self.down(Trouble::Stuck) } else { Action::Keep };
        self.opening = matches!(action, Action::Keep | Action::Reopen);
        action
    }

    /// La surface est partie pendant l'ouverture : rien à en conclure.
    pub fn surface_gone(&mut self) {
        self.opening = false;
    }

    /// Un décodeur vient d'être ouvert.
    pub fn opened(&mut self) {
        self.opening = false;
        self.run = Run::default();
    }

    /// Le décodeur ne s'ouvre pas à ce palier.
    pub fn refused(&mut self, now: Instant) -> Action {
        self.missed(Trouble::Refused, now)
    }

    /// Un échec avant toute image : le même palier encore, puis le suivant.
    fn missed(&mut self, trouble: Trouble, now: Instant) -> Action {
        if self.gave_up {
            return Action::Keep;
        }
        self.opening = false;
        self.run = Run::default();
        let m = self.misses.get_or_insert(Misses { first: now, last: now, count: 0 });
        m.count += 1;
        m.last = now;
        if m.count >= RETRIES && now.saturating_duration_since(m.first) >= RETRY_FOR {
            return self.down(trouble);
        }
        self.trouble = Some(trouble);
        Action::Reopen
    }

    /// Une image donnée au décodeur ; `accepted` : il l'a prise (sinon, plus
    /// de place).
    pub fn offered(&mut self, accepted: bool, now: Instant) {
        let r = &mut self.run;
        r.first.get_or_insert(now);
        if accepted {
            r.accepted = r.accepted.saturating_add(1);
            r.swallowed.get_or_insert((now, 0)).1 += 1;
        } else {
            r.full = r.full.saturating_add(1);
            match &mut r.late {
                Some((since, n)) if now.saturating_duration_since(*since) < LATE_WITHIN => *n += 1,
                late => *late = Some((now, 1)),
            }
        }
    }

    /// `outputs` : le nombre d'images rendues depuis l'ouverture. À appeler à
    /// chaque image et au repos.
    pub fn check(&mut self, outputs: u64, now: Instant) -> Action {
        if self.gave_up {
            return Action::Keep;
        }
        if outputs > self.run.outputs {
            self.run.outputs = outputs;
            self.run.first_out.get_or_insert(now);
            self.run.swallowed = None;
            self.misses = None;
        }
        let since = |t: Instant| now.saturating_duration_since(t);
        let Some(first_out) = self.run.first_out else {
            let limit = if self.memory.proven(&self.wanted, self.format, self.rung) { MUTE_AFTER_KNOWN } else { MUTE_AFTER };
            let enough = self.run.accepted >= MUTE_FRAMES || self.run.full >= MUTE_FULL;
            return match self.run.first {
                Some(first) if enough && since(first) >= limit => {
                    self.down(Trouble::Mute { frames: self.run.accepted, after: since(first) })
                }
                _ => Action::Keep,
            };
        };
        if self.run.swallowed.is_some_and(|(at, n)| n >= STALL_FRAMES && since(at) >= STALL_AFTER) {
            return self.broke(now);
        }
        if !self.learned && since(first_out) >= PROVEN_AFTER {
            self.learned = true;
            self.memory.decoded(self.format);
            if self.recalled {
                self.memory.used(&self.wanted);
            } else if !self.doubt {
                self.memory.learn(self.wanted, self.format, self.rung, self.level);
            }
        }
        if self.rung == Rung::Software
            && self.ability.level
            && self.level.unwrap_or(0) < LAST_LEVEL
            && self.run.late.is_some_and(|(_, n)| n >= LATE_FRAMES)
        {
            self.level = Some(self.level.unwrap_or(0) + 1);
            self.learned = false;
            self.recalled = false;
            self.trouble = Some(Trouble::Late);
            self.run = Run::default();
            return Action::Restart;
        }
        Action::Keep
    }

    /// Le décodeur a rendu une erreur : il est refait au même palier, quitté
    /// s'il recommence.
    pub fn broke(&mut self, now: Instant) -> Action {
        if self.gave_up {
            return Action::Keep;
        }
        if self.run.first_out.is_none() {
            return self.missed(Trouble::Failed, now);
        }
        self.breaks.retain(|t| now.saturating_duration_since(*t) < BREAKS_WITHIN);
        self.breaks.push(now);
        if self.breaks.len() >= BREAKS {
            return self.down(Trouble::Unstable);
        }
        self.run = Run::default();
        Action::Reopen
    }

    fn down(&mut self, trouble: Trouble) -> Action {
        if self.gave_up {
            return Action::Keep;
        }
        self.trouble = Some(trouble);
        self.doubt |= !matches!(trouble, Trouble::Mute { .. });
        self.opening = false;
        self.run = Run::default();
        self.misses = None;
        self.breaks.clear();
        self.learned = false;
        self.recalled = false;
        match self.rung {
            Rung::Full => self.rung = Rung::Plain,
            Rung::Plain => self.rung = Rung::Exact,
            Rung::Exact if self.ability.h264 && self.format != FOURCC_H264 => {
                self.format = FOURCC_H264;
                return Action::Restart;
            }
            Rung::Exact => {
                self.rung = Rung::Software;
                // Jamais de 4K par le processeur.
                self.level = self.ability.level.then_some(0);
            }
            Rung::Software => {
                self.gave_up = true;
                // Ce qui avait été retenu ne vaut plus : tout sera réessayé.
                self.memory.forget(&self.wanted);
                return Action::GiveUp;
            }
        }
        Action::Reopen
    }

    /// Ce que l'appareil retient ; l'app l'écrit quand il change.
    pub fn memory(&self) -> &Memory {
        &self.memory
    }
}

/// Ce qui marche sur l'appareil pour un flux demandé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Known {
    /// Le format pris (`media::FOURCC_*`) : celui demandé, ou H.264.
    format: u32,
    rung: Rung,
    level: Option<u8>,
    /// Retenu ce jour-là, et servi à tant de sessions depuis.
    day: u32,
    sessions: u32,
}

impl Known {
    pub fn format(&self) -> u32 {
        self.format
    }

    pub fn rung(&self) -> Rung {
        self.rung
    }
}

/// Ce que l'appareil a retenu de ses décodeurs. `key` dit le système et
/// l'installation de l'app : sous une autre, tout est oublié.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Memory {
    key: String,
    known: Vec<(Stream, Known)>,
    /// Les formats que l'appareil a affichés, à n'importe quel palier.
    decoded: Vec<u32>,
    /// Aujourd'hui, en jours depuis 1970.
    #[serde(skip)]
    today: u32,
}

impl Memory {
    /// La mémoire écrite (`json`) si elle est de cette `key`, sinon une vide.
    /// `today` : la date, en jours.
    pub fn load(json: &str, key: &str, today: u32) -> Self {
        let mut m = serde_json::from_str::<Self>(json).ok().filter(|m| m.key == key).unwrap_or_else(|| Self { key: key.to_owned(), ..Self::default() });
        m.today = today;
        m
    }

    pub fn json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Ce qui a marché pour ce flux ; rien pour un repli trop ancien ou trop
    /// servi (l'horloge d'un boîtier peut repartir en arrière : elle compte
    /// dans les deux sens).
    pub fn get(&self, wanted: &Stream) -> Option<Known> {
        let k = self.known.iter().find(|(w, _)| w == wanted).map(|(_, k)| *k)?;
        let usual = k.format == wanted.format && k.rung == Rung::Full;
        (usual || (k.sessions < KEPT_SESSIONS && self.today.abs_diff(k.day) < KEPT_DAYS)).then_some(k)
    }

    /// Pour le journal : « HEVC 1920×1080 → H.264, taille exacte… ».
    pub fn known(&self) -> String {
        let list: Vec<String> = self
            .known
            .iter()
            .map(|(w, k)| format!("{} {}×{}{} → {}, {} ({} session(s))", format_label(w.format), w.width, w.height, if w.hdr { " HDR" } else { "" }, format_label(k.format), k.rung.label(), k.sessions))
            .collect();
        if list.is_empty() { "rien".to_owned() } else { list.join(" ; ") }
    }

    fn proven(&self, wanted: &Stream, format: u32, rung: Rung) -> bool {
        self.get(wanted).is_some_and(|k| k.format == format && k.rung == rung)
    }

    /// L'ouverture habituelle, une fois retenue, n'est jamais remplacée par
    /// un repli : un raté d'un soir ne ralentit pas un appareil qui marche.
    fn learn(&mut self, wanted: Stream, format: u32, rung: Rung, level: Option<u8>) {
        if self.proven(&wanted, wanted.format, Rung::Full) {
            return;
        }
        self.forget(&wanted);
        self.known.push((wanted, Known { format, rung, level, day: self.today, sessions: 0 }));
        // Un appareil n'a que quelques écrans : les plus anciens s'effacent.
        if self.known.len() > 32 {
            self.known.remove(0);
        }
    }

    fn used(&mut self, wanted: &Stream) {
        if let Some((w, k)) = self.known.iter_mut().find(|(w, _)| w == wanted)
            && !(k.format == w.format && k.rung == Rung::Full)
        {
            k.sessions += 1;
        }
    }

    fn decoded(&mut self, format: u32) {
        if !self.decoded.contains(&format) {
            self.decoded.push(format);
        }
    }

    fn forget(&mut self, wanted: &Stream) {
        self.known.retain(|(w, _)| w != wanted);
    }

    /// Un format choisi à la main : les ouvertures retenues sont oubliées.
    pub fn clear(&mut self) {
        self.known.clear();
    }
}

fn codec_of(fourcc: u32) -> Option<Codec> {
    match fourcc {
        FOURCC_H264 => Some(Codec::H264),
        FOURCC_HEVC => Some(Codec::Hevc),
        FOURCC_AV1 => Some(Codec::Av1),
        _ => None,
    }
}

/// Pour le journal : le nom d'un format (`media::FOURCC_*`).
pub fn format_label(fourcc: u32) -> &'static str {
    codec_of(fourcc).map_or("?", Codec::label)
}

/// L'avis de la première image après un changement de format
/// (docs/link-ui.md, « Image qui ne démarre pas »).
pub fn fallback_text(from: Codec, lang: Lang) -> String {
    i18n::tr(lang, "decoder.fallback_notice", &[("format", Codec::H264.label()), ("wanted", from.label())])
}

/// La raison de la fin quand plus rien ne décode : les formats essayés, puis
/// celui que l'appareil lit encore et qu'il reste à choisir ; à défaut, une
/// définition plus basse.
pub fn failed_text(tried: &[Codec], caps: Capabilities, lang: Lang) -> String {
    let or = i18n::tr(lang, "decoder.or", &[]);
    let formats = tried.iter().map(|c| c.label()).collect::<Vec<_>>().join(&or);
    match [Codec::Hevc, Codec::Av1, Codec::H264].into_iter().find(|c| !tried.contains(c) && c.decodable(caps)) {
        Some(other) => i18n::tr(lang, "decoder.failed_try_format", &[("formats", &formats), ("format", other.label())]),
        None => i18n::tr(lang, "decoder.failed_try_resolution", &[("formats", &formats)]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOST: Ability = Ability { h264: true, level: true };
    const GUEST: Ability = Ability { h264: false, level: false };
    const FRAME: Duration = Duration::from_micros(16_667);

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// Un flux en 1080p, SDR.
    fn flux(format: u32) -> Stream {
        Stream { format, hdr: false, width: 1920, height: 1080 }
    }

    /// Ce que fait un faux décodeur à un palier et un format.
    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Does {
        Works,
        /// Accepte tout, ne rend rien.
        Mute,
        /// Accepte quelques images, puis plus rien, sans rien rendre.
        Clogged,
        Refuses,
        /// Rend une erreur dès la première image.
        Fails,
        /// Rend `n` images, puis une erreur.
        BreaksAfter(u32),
        /// Rend `n` images, puis avale les suivantes.
        MuteAfter(u32),
        /// Une image sur deux refusée faute de place.
        Late,
    }

    /// Une session de bout en bout : le flux à 60 images par seconde, la
    /// relance de l'image, et un faux décodeur par palier et par instant (en
    /// millisecondes depuis le début).
    struct Bench<F: Fn(u32, Rung, Option<u8>, u64) -> Does> {
        ladder: Ladder,
        does: F,
        now: Instant,
        start: Instant,
        /// Chaque ouverture : format, palier, à combien de millisecondes.
        opened: Vec<(&'static str, Rung, u64)>,
        restarts: Vec<Fallback>,
        shown: u64,
        first_shown: Option<Duration>,
    }

    impl<F: Fn(u32, Rung, Option<u8>, u64) -> Does> Bench<F> {
        fn new(wanted: Stream, ability: Ability, memory: Memory, does: F) -> Self {
            let now = Instant::now();
            Self { ladder: Ladder::new(wanted, ability, memory), does, now, start: now, opened: vec![], restarts: vec![], shown: 0, first_shown: None }
        }

        /// Rend vrai si la session tient encore au bout de `secs`.
        fn run(&mut self, secs: f64) -> bool {
            let end = self.now + Duration::from_secs_f64(secs);
            'open: while self.now < end {
                while !self.ladder.ready(self.now) {
                    self.now += FRAME;
                }
                let at = (self.now - self.start).as_millis() as u64;
                self.opened.push((format_label(self.ladder.format), self.ladder.rung(), at));
                let does = (self.does)(self.ladder.format, self.ladder.rung(), self.ladder.level, at);
                let mut action = if does == Does::Refuses {
                    self.ladder.refused(self.now)
                } else {
                    self.ladder.opened();
                    Action::Keep
                };
                let (mut given, mut outputs, mut skip) = (0u32, 0u64, 0);
                loop {
                    match action {
                        Action::Keep => {}
                        Action::Reopen => {
                            self.now += FRAME * 6;
                            continue 'open;
                        }
                        Action::Restart => {
                            self.restarts.push(self.ladder.fallback());
                            self.now += ms(800);
                            continue 'open;
                        }
                        Action::GiveUp => return false,
                    }
                    if self.now >= end {
                        return true;
                    }
                    self.now += FRAME;
                    if skip > 0 {
                        // Écartée : l'image clé redemandée arrive toutes les 300 ms.
                        skip -= 1;
                        action = self.ladder.check(outputs, self.now);
                        continue;
                    }
                    given += 1;
                    let accepted = match does {
                        Does::Clogged => given <= 6,
                        Does::Late => given % 2 == 0,
                        _ => true,
                    };
                    self.ladder.offered(accepted, self.now);
                    if !accepted {
                        skip = 18;
                    }
                    let error = match does {
                        Does::Fails => true,
                        Does::BreaksAfter(n) => given > n,
                        _ => false,
                    };
                    outputs += match does {
                        Does::Works | Does::BreaksAfter(_) => 1,
                        Does::Late => accepted as u64,
                        Does::MuteAfter(n) => (given <= n) as u64,
                        _ => 0,
                    };
                    self.shown += (outputs > 0) as u64;
                    if outputs > 0 {
                        self.first_shown.get_or_insert(self.now - self.start);
                    }
                    action = if error { self.ladder.broke(self.now) } else { self.ladder.check(outputs, self.now) };
                }
            }
            true
        }

        /// Les paliers par lesquels la session est passée, sans les réessais.
        fn rungs(&self) -> Vec<(&'static str, Rung)> {
            let mut v: Vec<_> = self.opened.iter().map(|o| (o.0, o.1)).collect();
            v.dedup();
            v
        }
    }

    fn empty() -> Memory {
        Memory::load("", "a", 20_000)
    }

    /// Le même fichier, relu tant de jours plus tard.
    fn later(m: &Memory, days: u32) -> Memory {
        Memory::load(&m.json(), "a", 20_000 + days)
    }

    #[test]
    fn un_appareil_qui_marche_ne_change_pas() {
        for wanted in [FOURCC_HEVC, FOURCC_H264, FOURCC_AV1] {
            let mut b = Bench::new(flux(wanted), HOST, empty(), |_, _, _, _| Does::Works);
            assert!(b.run(120.0));
            assert_eq!(b.opened.len(), 1, "ouvert une seule fois");
            assert_eq!(b.rungs(), [(format_label(wanted), Rung::Full)]);
            assert!(b.restarts.is_empty());
            assert_eq!(b.ladder.take_trouble(), None);
        }
    }

    #[test]
    fn muet_palier_par_palier() {
        use Rung::*;
        let all = [("HEVC", Full), ("HEVC", Plain), ("HEVC", Exact), ("H.264", Exact), ("H.264", Software)];
        for ok in 1..all.len() {
            for bad in [Does::Mute, Does::Clogged, Does::Refuses, Does::Fails] {
                let good = all[ok];
                let mut b = Bench::new(flux(FOURCC_HEVC), HOST, empty(), move |f, r, _, _| if (format_label(f), r) == good { Does::Works } else { bad });
                assert!(b.run(30.0), "{good:?} {bad:?}");
                assert_eq!(b.rungs(), all[..=ok], "{bad:?}");
                assert!(b.shown > 0);
                let known = b.ladder.memory().get(&flux(FOURCC_HEVC)).map(|k| (format_label(k.format()), k.rung()));
                // Muet : c'est l'appareil, on retient. Un refus ou une erreur : peut-être un raté, rien.
                let muet = matches!(bad, Does::Mute | Does::Clogged);
                assert_eq!(known, muet.then_some(good), "{bad:?}");
            }
        }
    }

    /// Relecture de la PR 17, point 1 : décodeur ou surface pris ailleurs
    /// 300 ms ; tous les paliers tombaient d'un coup, jusqu'à la fin.
    #[test]
    fn un_refus_passager_ne_change_pas_de_palier() {
        for ability in [HOST, GUEST] {
            for busy in [100, 300, 700] {
                let mut b = Bench::new(flux(FOURCC_HEVC), ability, empty(), move |_, _, _, at| if at < busy { Does::Refuses } else { Does::Works });
                assert!(b.run(20.0));
                assert_eq!(b.rungs(), [("HEVC", Rung::Full)], "{busy} ms");
                assert!(b.first_shown.unwrap() < ms(busy + 400), "{:?}", b.first_shown);
                assert_eq!(b.ladder.memory().get(&flux(FOURCC_HEVC)).unwrap().rung(), Rung::Full);
            }
        }
        // Refusé pour de bon : 1 à 2 s par palier, jamais d'un coup.
        let mut b = Bench::new(flux(FOURCC_HEVC), GUEST, empty(), |_, _, _, _| Does::Refuses);
        assert!(!b.run(60.0));
        for r in [Rung::Full, Rung::Plain, Rung::Exact, Rung::Software] {
            let at: Vec<u64> = b.opened.iter().filter(|o| o.1 == r).map(|o| o.2).collect();
            assert!(at.len() >= 3 && (1000..2000).contains(&(at[at.len() - 1] - at[0])), "{r:?} {at:?}");
        }
    }

    /// Point 2 : après un raté, la session suivante repart de l'ouverture
    /// habituelle.
    #[test]
    fn un_refus_ne_se_retient_pas() {
        for (ability, ok) in [(GUEST, Rung::Software), (HOST, Rung::Plain)] {
            for bad in [Does::Refuses, Does::Fails, Does::BreaksAfter(30)] {
                let mut b = Bench::new(flux(FOURCC_HEVC), ability, empty(), move |_, r, _, _| if r >= ok { Does::Works } else { bad });
                assert!(b.run(40.0));
                assert_eq!(b.ladder.rung(), ok, "{bad:?}");
                let next = Ladder::new(flux(FOURCC_HEVC), ability, later(b.ladder.memory(), 0));
                assert_eq!((next.rung(), next.fallback()), (Rung::Full, Fallback::default()), "{bad:?}");
            }
        }
    }

    /// Point 2 : ce qui vaut en 4K ou en HDR ne dit rien du 1080p.
    #[test]
    fn retenu_pour_ce_flux_seulement() {
        let uhd = Stream { width: 3840, height: 2160, ..flux(FOURCC_HEVC) };
        let hdr = Stream { hdr: true, ..flux(FOURCC_HEVC) };
        for wanted in [uhd, hdr] {
            let mut b = Bench::new(wanted, HOST, empty(), |_, r, _, _| if r == Rung::Plain { Does::Works } else { Does::Mute });
            b.run(20.0);
            let m = b.ladder.memory();
            assert_eq!(Ladder::new(wanted, HOST, later(m, 0)).rung(), Rung::Plain);
            assert_eq!(Ladder::new(flux(FOURCC_HEVC), HOST, later(m, 0)).rung(), Rung::Full);
            // Passé du 1080p SDR à ce flux en cours de session, et retour.
            let mut l = Ladder::new(flux(FOURCC_HEVC), HOST, later(m, 0));
            assert_eq!((l.stream(wanted), l.rung()), (Action::Keep, Rung::Plain));
            assert_eq!((l.stream(flux(FOURCC_HEVC)), l.rung()), (Action::Keep, Rung::Full));
        }
    }

    /// Point 2 : l'ouverture habituelle est retentée après dix sessions ou
    /// sept jours, et un format choisi à la main efface tout.
    #[test]
    fn l_ouverture_habituelle_est_retentee() {
        let wanted = flux(FOURCC_HEVC);
        let mute = |_: u32, r: Rung, _: Option<u8>, _: u64| if r == Rung::Full { Does::Mute } else { Does::Works };
        let mut b = Bench::new(wanted, HOST, empty(), mute);
        b.run(10.0);
        let first = later(b.ladder.memory(), 0);
        // Les dix suivantes ouvrent au bon palier du premier coup, la onzième retente.
        let mut m = first.clone();
        for n in 0..KEPT_SESSIONS {
            let mut b = Bench::new(wanted, HOST, m, mute);
            b.run(10.0);
            assert_eq!(b.rungs(), [("HEVC", Rung::Plain)], "session {n}");
            m = later(b.ladder.memory(), 0);
        }
        let mut b = Bench::new(wanted, HOST, m.clone(), mute);
        b.run(10.0);
        assert_eq!(b.rungs(), [("HEVC", Rung::Full), ("HEVC", Rung::Plain)]);
        // Elle a de nouveau échoué : retenu pour dix autres.
        assert_eq!(b.ladder.memory().get(&wanted).unwrap().rung(), Rung::Plain);
        // Réparée entre-temps : elle reste.
        let mut b = Bench::new(wanted, HOST, m, |_, _, _, _| Does::Works);
        b.run(10.0);
        assert_eq!(b.ladder.memory().get(&wanted).unwrap().rung(), Rung::Full);
        // Les jours, y compris quand l'horloge repart en arrière.
        assert_eq!(Ladder::new(wanted, HOST, later(&first, KEPT_DAYS - 1)).rung(), Rung::Plain);
        assert_eq!(Ladder::new(wanted, HOST, later(&first, KEPT_DAYS)).rung(), Rung::Full);
        assert_eq!(Ladder::new(wanted, HOST, Memory::load(&first.json(), "a", 0)).rung(), Rung::Full);
        // Un format choisi à la main.
        let mut m = first;
        m.clear();
        assert_eq!(Ladder::new(wanted, HOST, m).rung(), Rung::Full);
    }

    /// Point 3 : seules comptent les images prises par le décodeur, et plus
    /// de seize : un décodeur logiciel les garde, sur un écran presque immobile.
    #[test]
    fn seize_images_gardees_ne_sont_pas_un_decodeur_muet() {
        for fps in [5u64, 8, 10, 12, 15, 30, 60] {
            let t = Instant::now();
            let mut l = Ladder::new(flux(FOURCC_HEVC), GUEST, empty());
            l.rung = Rung::Software;
            l.opened();
            for i in 0..200u64 {
                let now = t + ms(i * 1000 / fps);
                l.offered(true, now);
                assert_eq!(l.check(i.saturating_sub(15), now), Action::Keep, "{fps} i/s, image {i}");
            }
        }
        // Une image prise, les suivantes écartées après une perte : rien à lui reprocher.
        let t = Instant::now();
        let mut l = Ladder::new(flux(FOURCC_HEVC), HOST, empty());
        l.opened();
        l.offered(true, t);
        assert_eq!(l.check(0, t + Duration::from_secs(9)), Action::Keep);
        // Sans aucune image donnée non plus.
        l.opened();
        assert_eq!(l.check(0, t + Duration::from_secs(99)), Action::Keep);
        // En cours de route, un écran figé vingt secondes non plus.
        l.offered(true, t);
        l.check(1, t);
        for i in 1..20 {
            l.offered(true, t + Duration::from_secs(i));
            assert_eq!(l.check(1, t + Duration::from_secs(i)), Action::Keep);
        }
    }

    /// Point 5 : une erreur avant la première image ne coûte pas la faible
    /// latence.
    #[test]
    fn une_erreur_isolee_refait_le_meme_decodeur() {
        let mut b = Bench::new(flux(FOURCC_HEVC), HOST, empty(), |_, _, _, at| if at < 100 { Does::Fails } else { Does::Works });
        assert!(b.run(10.0));
        assert_eq!((b.opened.len(), b.rungs()), (2, vec![("HEVC", Rung::Full)]));
        assert_eq!(b.ladder.memory().get(&flux(FOURCC_HEVC)).unwrap().rung(), Rung::Full);
        // Après une image : de même.
        let mut l = Ladder::new(flux(FOURCC_HEVC), HOST, empty());
        let t = Instant::now();
        l.opened();
        l.offered(true, t);
        assert_eq!(l.check(1, t), Action::Keep);
        assert_eq!((l.broke(t), l.rung()), (Action::Reopen, Rung::Full));
    }

    #[test]
    fn muet_en_combien_de_temps() {
        // Sans clés : une image vers 1,6 s, avant la veille des 4 s de la session.
        let mut b = Bench::new(flux(FOURCC_HEVC), HOST, empty(), |_, r, _, _| if r == Rung::Full { Does::Mute } else { Does::Works });
        b.run(10.0);
        assert!(b.first_shown.unwrap() < ms(1800), "{:?}", b.first_shown);
        // Le dernier palier : moins de 9 s.
        let mut b = Bench::new(flux(FOURCC_HEVC), HOST, empty(), |_, r, _, _| if r == Rung::Software { Does::Works } else { Does::Mute });
        b.run(20.0);
        assert!(b.first_shown.unwrap() < Duration::from_secs(9), "{:?}", b.first_shown);
        // Le journal dit pourquoi.
        let mut l = Ladder::new(flux(FOURCC_HEVC), HOST, empty());
        let t = Instant::now();
        l.opened();
        (0..91).for_each(|i| l.offered(true, t + FRAME * i));
        assert_eq!(l.check(0, t + MUTE_AFTER), Action::Reopen);
        assert_eq!(l.take_trouble(), Some(Trouble::Mute { frames: 91, after: MUTE_AFTER }));
        assert_eq!(l.take_trouble(), None);
    }

    #[test]
    fn tout_echoue() {
        for bad in [Does::Mute, Does::Clogged, Does::Refuses, Does::Fails] {
            let mut b = Bench::new(flux(FOURCC_HEVC), HOST, empty(), move |_, _, _, _| bad);
            assert!(!b.run(60.0), "{bad:?} : la session finit");
            assert_eq!(b.rungs().len(), 5, "cinq paliers, pas un de plus");
            assert_eq!(b.ladder.memory(), &empty(), "rien de retenu");
            assert!(!b.ladder.decoded_before());
            // Après l'abandon : plus rien, même si l'app insiste.
            let t = b.now + Duration::from_secs(60);
            b.ladder.offered(true, t);
            assert_eq!((b.ladder.check(0, t), b.ladder.broke(t), b.ladder.refused(t)), (Action::Keep, Action::Keep, Action::Keep));
            // La Station a redémarré : tout est réessayé.
            b.ladder.restart();
            assert_eq!((b.ladder.rung(), b.ladder.fallback()), (Rung::Full, Fallback::default()));
            assert_eq!(b.ladder.refused(t), Action::Reopen);
        }
        // H.264 demandé : pas de changement de format.
        let mut b = Bench::new(flux(FOURCC_H264), HOST, empty(), |_, _, _, _| Does::Mute);
        assert!(!b.run(60.0));
        assert_eq!(b.rungs(), [("H.264", Rung::Full), ("H.264", Rung::Plain), ("H.264", Rung::Exact), ("H.264", Rung::Software)]);
        // Invité, console : le format de l'image ne se change pas.
        let mut b = Bench::new(flux(FOURCC_HEVC), GUEST, empty(), |_, _, _, _| Does::Mute);
        assert!(!b.run(60.0));
        assert_eq!(b.rungs(), [("HEVC", Rung::Full), ("HEVC", Rung::Plain), ("HEVC", Rung::Exact), ("HEVC", Rung::Software)]);
        assert!(b.restarts.is_empty());
    }

    /// Point 8 : un format que l'appareil a déjà affiché, et plus rien ne
    /// sort : la Station peut être en cause.
    #[test]
    fn format_deja_affiche() {
        let mut b = Bench::new(flux(FOURCC_HEVC), HOST, empty(), |_, _, _, _| Does::Works);
        b.run(10.0);
        let mut b = Bench::new(flux(FOURCC_HEVC), HOST, later(b.ladder.memory(), 0), |_, _, _, _| Does::Fails);
        assert!(!b.run(60.0));
        assert!(b.ladder.decoded_before());
        assert!(!Ladder::new(flux(FOURCC_AV1), HOST, later(b.ladder.memory(), 0)).decoded_before());
    }

    #[test]
    fn echec_en_cours_de_route() {
        // Toutes les deux secondes : au troisième échec, le palier suivant.
        let mut b = Bench::new(flux(FOURCC_HEVC), HOST, empty(), |_, r, _, _| if r == Rung::Full { Does::BreaksAfter(120) } else { Does::Works });
        assert!(b.run(30.0));
        assert_eq!((b.opened.len(), b.rungs()), (4, vec![("HEVC", Rung::Full), ("HEVC", Rung::Plain)]));
        // Une par minute : jamais.
        let mut b = Bench::new(flux(FOURCC_HEVC), HOST, empty(), |_, _, _, _| Does::BreaksAfter(3600));
        assert!(b.run(400.0));
        assert_eq!(b.rungs(), [("HEVC", Rung::Full)]);
        // Il avale les images sans plus rien rendre : refait aussi.
        let mut b = Bench::new(flux(FOURCC_HEVC), HOST, empty(), |_, r, _, _| if r == Rung::Full { Does::MuteAfter(30) } else { Does::Works });
        assert!(b.run(30.0));
        assert_eq!(b.rungs().last(), Some(&("HEVC", Rung::Plain)));
    }

    #[test]
    fn bloque_a_l_ouverture() {
        // L'ouverture ne rend jamais la main ; la session relance le flux au bout de 4 s.
        let hevc = flux(FOURCC_HEVC);
        let mut l = Ladder::new(hevc, HOST, empty());
        assert_eq!(l.opening(), Action::Keep);
        assert_eq!((l.stream(hevc), l.opening()), (Action::Keep, Action::Reopen));
        assert_eq!((l.rung(), l.take_trouble()), (Rung::Plain, Some(Trouble::Stuck)));
        // Celle-ci finit : la suivante n'a rien à lui reprocher.
        l.opened();
        assert_eq!(l.opening(), Action::Keep);
        l.surface_gone();
        assert_eq!(l.opening(), Action::Keep);
        assert_eq!((l.refused(Instant::now()), l.rung()), (Action::Reopen, Rung::Plain));
        assert_eq!((l.opening(), l.opening(), l.rung()), (Action::Keep, Action::Reopen, Rung::Exact));
        // Toujours bloqué : le format, le décodeur logiciel, puis la fin.
        assert_eq!([l.opening(), l.opening(), l.opening(), l.opening()], [Action::Restart, Action::Keep, Action::Reopen, Action::GiveUp]);
    }

    #[test]
    fn memoire_de_l_appareil() {
        let hevc = flux(FOURCC_HEVC);
        let only_h264 = |f: u32, _: Rung, _: Option<u8>, _: u64| if f == FOURCC_H264 { Does::Works } else { Does::Mute };
        let mut b = Bench::new(hevc, HOST, empty(), only_h264);
        b.run(20.0);
        let kept = later(b.ladder.memory(), 0);
        // Session suivante : le bon format d'emblée, une seule ouverture.
        let mut b = Bench::new(hevc, HOST, kept.clone(), only_h264);
        assert_eq!(b.ladder.fallback(), Fallback { h264: true, level: None });
        b.run(20.0);
        assert_eq!(b.rungs(), [("H.264", Rung::Exact)]);
        // Le H.264 demandé n'est pas concerné ; un invité non plus (format de l'hôte).
        assert_eq!(Ladder::new(flux(FOURCC_H264), HOST, kept.clone()).rung(), Rung::Full);
        let guest = Ladder::new(hevc, GUEST, kept.clone());
        assert_eq!((guest.rung(), guest.fallback()), (Rung::Full, Fallback::default()));
        // HEVC choisi en cours de session : le flux est repris au bon format.
        let mut l = Ladder::new(flux(FOURCC_H264), HOST, kept.clone());
        assert_eq!(l.stream(flux(FOURCC_H264)), Action::Keep);
        assert_eq!(l.stream(hevc), Action::Restart);
        assert!(l.fallback().h264);
        assert_eq!(l.stream(flux(FOURCC_H264)), Action::Keep);
        // Système ou app mis à jour, fichier abîmé : tout est oublié.
        assert_eq!(Memory::load(&kept.json(), "b", 20_000).get(&hevc), None);
        assert_eq!(Memory::load("{", "a", 20_000).get(&hevc), None);
        // Ce qui était retenu ne marche plus : on descend, puis on oublie.
        let mut b = Bench::new(hevc, HOST, kept, |_, _, _, _| Does::Mute);
        assert!(!b.run(60.0));
        assert_eq!(b.ladder.memory().get(&hevc), None);
    }

    #[test]
    fn un_rate_ne_ralentit_pas_un_appareil_qui_marche() {
        let hevc = flux(FOURCC_HEVC);
        let mut b = Bench::new(hevc, HOST, empty(), |_, _, _, _| Does::Works);
        b.run(10.0);
        let kept = later(b.ladder.memory(), 0);
        // Muet un soir : 3 s avant d'essayer autre chose, pour cette session seulement.
        let mut b = Bench::new(hevc, HOST, kept.clone(), |_, r, _, _| if r == Rung::Full { Does::Mute } else { Does::Works });
        b.run(30.0);
        assert_eq!(b.rungs(), [("HEVC", Rung::Full), ("HEVC", Rung::Plain)]);
        assert!((3000..3300).contains(&b.opened[1].2), "{:?}", b.opened);
        assert_eq!(b.ladder.memory(), &kept);
        // Quelques images puis plus rien : pas de quoi le retenir.
        let mut b = Bench::new(hevc, HOST, empty(), |_, _, _, _| Does::Works);
        b.run(4.0);
        assert_eq!(b.ladder.memory(), &empty());
    }

    #[test]
    fn logiciel_qui_ne_suit_pas() {
        let does = |_: u32, r: Rung, level: Option<u8>, _: u64| match (r, level) {
            (Rung::Software, Some(2)) => Does::Works,
            (Rung::Software, _) => Does::Late,
            _ => Does::Mute,
        };
        let mut b = Bench::new(flux(FOURCC_HEVC), HOST, empty(), does);
        assert!(b.run(30.0));
        let f = |level| Fallback { h264: true, level };
        assert_eq!(b.restarts, [f(None), f(Some(1)), f(Some(2))]);
        assert_eq!(b.ladder.fallback(), f(Some(2)));
        // La définition baissée par la session n'est pas un autre flux.
        assert_eq!(b.ladder.stream(Stream { width: 1280, height: 720, ..flux(FOURCC_H264) }), Action::Keep);
        assert_eq!(b.ladder.fallback(), f(Some(2)));
        assert_eq!(Ladder::new(flux(FOURCC_HEVC), HOST, later(b.ladder.memory(), 0)).fallback(), f(Some(2)));
        // Au dernier cran, ou sans écran virtuel : il reste comme il est.
        let mut b = Bench::new(flux(FOURCC_HEVC), Ability { h264: true, level: false }, empty(), |_, r, _, _| if r == Rung::Software { Does::Late } else { Does::Mute });
        assert!(b.run(30.0));
        assert_eq!(b.restarts, [f(None)]);
        // Un décodeur matériel en retard ne baisse jamais la définition d'ici.
        let mut b = Bench::new(flux(FOURCC_HEVC), HOST, empty(), |_, _, _, _| Does::Late);
        assert!(b.run(30.0));
        assert!(b.restarts.is_empty());
    }

    #[test]
    fn definitions_du_logiciel() {
        let m = |width, height, refresh| Mode { width, height, refresh };
        assert_eq!(software_mode(m(3840, 2160, 60), 0), m(1920, 1080, 60));
        assert_eq!(software_mode(m(1920, 1080, 60), 0), m(1920, 1080, 60));
        assert_eq!(software_mode(m(1920, 1080, 60), 1), m(1280, 720, 60));
        assert_eq!(software_mode(m(1280, 720, 60), 2), m(1280, 720, 30));
        assert_eq!(software_mode(m(1080, 2340, 120), 1), m(590, 1280, 120), "téléphone debout");
        assert_eq!(software_mode(m(3440, 1440, 60), 0), m(1920, 804, 60), "écran large");
        assert_eq!(software_mode(m(1024, 600, 24), 2), m(1024, 600, 24), "jamais plus haut");
    }

    #[test]
    fn textes() {
        let caps = Capabilities { hevc: true, ..Capabilities::default() };
        assert_eq!(fallback_text(Codec::Hevc, Lang::Fr), "Image en H.264\u{202f}: cet appareil n'a pas pu démarrer le HEVC.");
        assert_eq!(fallback_text(Codec::Av1, Lang::En), "Picture in H.264: this device couldn't start AV1.");
        assert_eq!(
            failed_text(&[Codec::Hevc, Codec::H264], Capabilities { av1: true, ..caps }, Lang::Fr),
            "cet appareil n'arrive pas à afficher l'image en HEVC ni en H.264. Essayez AV1 dans les réglages de l'ordinateur (Image, Format vidéo)"
        );
        assert_eq!(
            failed_text(&[Codec::H264], caps, Lang::En),
            "this device can't show the picture in H.264. Try HEVC in the computer's settings (Picture, Video format)"
        );
        assert_eq!(
            failed_text(&[Codec::Hevc, Codec::H264], caps, Lang::En),
            "this device can't show the picture in HEVC or H.264. Try a lower resolution in the computer's settings (Picture, Resolution)"
        );
    }
}
