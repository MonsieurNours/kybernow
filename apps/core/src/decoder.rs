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
//! [`Memory`] retient pour l'appareil ce qui a marché, tant que ni le système
//! ni l'app n'ont changé.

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
/// Images à lui avoir données d'abord : un écran immobile en envoie peu, et
/// un décodeur en garde quelques-unes avant de rendre la première.
pub const MUTE_FRAMES: u32 = 10;
/// En cours de route : autant de temps et d'images avalées sans rien rendre
/// (aucun décodeur n'en garde soixante), il est refait.
pub const STALL_AFTER: Duration = Duration::from_secs(3);
pub const STALL_FRAMES: u32 = 60;
/// Refait autant de fois en [`BREAKS_WITHIN`] : ce palier ne tient pas.
pub const BREAKS: usize = 3;
pub const BREAKS_WITHIN: Duration = Duration::from_secs(30);
/// Des images pendant ce temps : ce palier marche, il est retenu.
pub const PROVEN_AFTER: Duration = Duration::from_secs(5);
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

/// Ce que l'app fait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Rien.
    Keep,
    /// Fermer le décodeur et le rouvrir au palier [`Ladder::rung`], sur la
    /// prochaine image clé.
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
    /// Les images données depuis l'ouverture, acceptées ou non.
    offered: u32,
    outputs: u64,
    first_out: Option<Instant>,
    /// Depuis la dernière image rendue : la première avalée, et combien.
    swallowed: Option<(Instant, u32)>,
    /// Images refusées faute de place, depuis quand.
    late: Option<(Instant, u32)>,
}

/// Les paliers d'une session, d'un flux à l'autre.
#[derive(Debug, Clone)]
pub struct Ladder {
    ability: Ability,
    memory: Memory,
    /// Le format demandé par la session, et celui du flux (H.264 après un repli).
    wanted: u32,
    format: u32,
    rung: Rung,
    level: Option<u8>,
    run: Run,
    breaks: Vec<Instant>,
    /// Une ouverture est en cours.
    opening: bool,
    gave_up: bool,
    learned: bool,
    trouble: Option<Trouble>,
}

impl Ladder {
    /// `wanted` : le format que la session demande (`Codec::fourcc`, 0 : pas
    /// encore connu) ; ce que l'appareil a retenu pour lui sert d'emblée.
    pub fn new(wanted: u32, ability: Ability, memory: Memory) -> Self {
        let mut l = Self {
            ability,
            memory,
            wanted: 0,
            format: 0,
            rung: Rung::Full,
            level: None,
            run: Run::default(),
            breaks: Vec::new(),
            opening: false,
            gave_up: false,
            learned: false,
            trouble: None,
        };
        l.want(wanted);
        l
    }

    fn want(&mut self, fourcc: u32) {
        let known = self.memory.get(fourcc).filter(|k| k.format == fourcc || self.ability.h264);
        self.wanted = fourcc;
        self.format = known.map_or(fourcc, |k| k.format);
        self.rung = known.map_or(Rung::Full, |k| k.rung);
        self.level = known.and_then(|k| k.level).filter(|_| self.ability.level);
        self.run = Run::default();
        self.breaks.clear();
        self.gave_up = false;
        self.learned = false;
    }

    /// Le flux est à ce format. Un autre que celui attendu (profil changé en
    /// session) : on repart de ce que l'appareil en a retenu.
    pub fn stream(&mut self, fourcc: u32) -> Action {
        if fourcc != 0 && fourcc != self.format {
            self.want(fourcc);
            if self.format != fourcc {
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
        Fallback { h264: self.format == FOURCC_H264 && self.wanted != FOURCC_H264, level: self.level }
    }

    /// Le dernier ennui, une fois (journal).
    pub fn take_trouble(&mut self) -> Option<Trouble> {
        self.trouble.take()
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
    pub fn refused(&mut self) -> Action {
        self.down(Trouble::Refused)
    }

    /// Une image donnée au décodeur ; `accepted` : il l'a prise (sinon, plus
    /// de place).
    pub fn offered(&mut self, accepted: bool, now: Instant) {
        let r = &mut self.run;
        r.first.get_or_insert(now);
        r.offered = r.offered.saturating_add(1);
        if accepted {
            r.swallowed.get_or_insert((now, 0)).1 += 1;
        } else {
            match &mut r.late {
                Some((since, n)) if now.saturating_duration_since(*since) < LATE_WITHIN => *n += 1,
                late => *late = Some((now, 1)),
            }
        }
    }

    /// Une image écartée avant lui, faute de celle dont elle dépend (il a
    /// calé, une image clé est attendue).
    pub fn skipped(&mut self) {
        if self.run.first.is_some() {
            self.run.offered = self.run.offered.saturating_add(1);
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
        }
        let since = |t: Instant| now.saturating_duration_since(t);
        let Some(first_out) = self.run.first_out else {
            let limit = if self.memory.proven(self.wanted, self.format, self.rung) { MUTE_AFTER_KNOWN } else { MUTE_AFTER };
            return match self.run.first {
                Some(first) if self.run.offered >= MUTE_FRAMES && since(first) >= limit => {
                    self.down(Trouble::Mute { frames: self.run.offered, after: since(first) })
                }
                _ => Action::Keep,
            };
        };
        if self.run.swallowed.is_some_and(|(at, n)| n >= STALL_FRAMES && since(at) >= STALL_AFTER) {
            return self.broke(now);
        }
        if !self.learned && since(first_out) >= PROVEN_AFTER {
            self.learned = true;
            self.memory.learn(self.wanted, Known { format: self.format, rung: self.rung, level: self.level });
        }
        if self.rung == Rung::Software
            && self.ability.level
            && self.level.unwrap_or(0) < LAST_LEVEL
            && self.run.late.is_some_and(|(_, n)| n >= LATE_FRAMES)
        {
            self.level = Some(self.level.unwrap_or(0) + 1);
            self.learned = false;
            self.trouble = Some(Trouble::Late);
            self.run = Run::default();
            return Action::Restart;
        }
        Action::Keep
    }

    /// Le décodeur a rendu une erreur. Avant sa première image, ce palier ne
    /// convient pas ; après, il est refait, puis quitté s'il recommence.
    pub fn broke(&mut self, now: Instant) -> Action {
        if self.gave_up {
            return Action::Keep;
        }
        if self.run.first_out.is_none() {
            return self.down(Trouble::Failed);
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
        self.opening = false;
        self.run = Run::default();
        self.breaks.clear();
        self.learned = false;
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
                self.memory.forget(self.wanted);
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

/// Ce qui marche sur l'appareil pour un format demandé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Known {
    /// Le format pris (`media::FOURCC_*`) : celui demandé, ou H.264.
    format: u32,
    rung: Rung,
    #[serde(default)]
    level: Option<u8>,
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
    known: Vec<(u32, Known)>,
}

impl Memory {
    /// La mémoire écrite (`json`) si elle est de cette `key`, sinon une vide.
    pub fn load(json: &str, key: &str) -> Self {
        serde_json::from_str::<Self>(json)
            .ok()
            .filter(|m| m.key == key)
            .unwrap_or_else(|| Self { key: key.to_owned(), known: Vec::new() })
    }

    pub fn json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn get(&self, wanted: u32) -> Option<Known> {
        self.known.iter().find(|(w, _)| *w == wanted).map(|(_, k)| *k)
    }

    fn proven(&self, wanted: u32, format: u32, rung: Rung) -> bool {
        self.get(wanted).is_some_and(|k| k.format == format && k.rung == rung)
    }

    /// L'ouverture habituelle, une fois retenue, n'est jamais remplacée par
    /// un repli : un raté d'un soir ne ralentit pas un appareil qui marche.
    fn learn(&mut self, wanted: u32, k: Known) {
        if self.proven(wanted, wanted, Rung::Full) {
            return;
        }
        self.known.retain(|(w, _)| *w != wanted);
        self.known.push((wanted, k));
    }

    fn forget(&mut self, wanted: u32) {
        self.known.retain(|(w, _)| *w != wanted);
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
    const FRAME: Duration = Duration::from_micros(16_667);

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
    /// relance de l'image, et un faux décodeur par palier.
    struct Bench<F: Fn(u32, Rung, Option<u8>) -> Does> {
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

    impl<F: Fn(u32, Rung, Option<u8>) -> Does> Bench<F> {
        fn new(wanted: u32, ability: Ability, memory: Memory, does: F) -> Self {
            let now = Instant::now();
            Self { ladder: Ladder::new(wanted, ability, memory), does, now, start: now, opened: vec![], restarts: vec![], shown: 0, first_shown: None }
        }

        /// Rend vrai si la session tient encore au bout de `secs`.
        fn run(&mut self, secs: f64) -> bool {
            let end = self.now + Duration::from_secs_f64(secs);
            'open: while self.now < end {
                let at = (self.now - self.start).as_millis() as u64;
                self.opened.push((format_label(self.ladder.format), self.ladder.rung(), at));
                let does = (self.does)(self.ladder.format, self.ladder.rung(), self.ladder.level);
                let mut action = if does == Does::Refuses { self.ladder.refused() } else { self.ladder.opened(); Action::Keep };
                let (mut given, mut outputs) = (0u32, 0u64);
                let mut skip = 0;
                loop {
                    match action {
                        Action::Keep => {}
                        Action::Reopen => {
                            self.now += FRAME * 6;
                            continue 'open;
                        }
                        Action::Restart => {
                            self.restarts.push(self.ladder.fallback());
                            self.now += Duration::from_millis(800);
                            continue 'open;
                        }
                        Action::GiveUp => return false,
                    }
                    if self.now >= end {
                        return true;
                    }
                    self.now += FRAME;
                    if skip > 0 {
                        // L'image clé redemandée arrive toutes les 300 ms.
                        skip -= 1;
                        self.ladder.skipped();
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

        fn rungs(&self) -> Vec<(&'static str, Rung)> {
            self.opened.iter().map(|o| (o.0, o.1)).collect()
        }
    }

    fn empty() -> Memory {
        Memory::load("", "a")
    }

    #[test]
    fn un_appareil_qui_marche_ne_change_pas() {
        for wanted in [FOURCC_HEVC, FOURCC_H264, FOURCC_AV1] {
            let mut b = Bench::new(wanted, HOST, empty(), |_, _, _| Does::Works);
            assert!(b.run(120.0));
            assert_eq!(b.rungs(), [(format_label(wanted), Rung::Full)], "ouvert une seule fois");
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
                let mut b = Bench::new(FOURCC_HEVC, HOST, empty(), move |f, r, _| if (format_label(f), r) == good { Does::Works } else { bad });
                assert!(b.run(30.0), "{good:?} {bad:?}");
                assert_eq!(b.rungs(), all[..=ok], "{bad:?}");
                assert!(b.shown > 0);
                let known = b.ladder.memory().get(FOURCC_HEVC).unwrap();
                assert_eq!((format_label(known.format()), known.rung()), good, "retenu");
            }
        }
    }

    #[test]
    fn muet_en_combien_de_temps() {
        // Sans clés : une image vers 1,6 s, avant la veille des 4 s de la session.
        let mut b = Bench::new(FOURCC_HEVC, HOST, empty(), |_, r, _| if r == Rung::Full { Does::Mute } else { Does::Works });
        b.run(10.0);
        assert!(b.first_shown.unwrap() < Duration::from_millis(1800), "{:?}", b.first_shown);
        // Le dernier palier : moins de 9 s.
        let mut b = Bench::new(FOURCC_HEVC, HOST, empty(), |_, r, _| if r == Rung::Software { Does::Works } else { Does::Mute });
        b.run(20.0);
        assert!(b.first_shown.unwrap() < Duration::from_secs(9), "{:?}", b.first_shown);
        // Le journal dit pourquoi.
        let mut l = Ladder::new(FOURCC_HEVC, HOST, empty());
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
            let mut b = Bench::new(FOURCC_HEVC, HOST, empty(), move |_, _, _| bad);
            assert!(!b.run(60.0), "{bad:?} : la session finit");
            assert_eq!(b.opened.len(), 5, "cinq essais, pas un de plus");
            assert_eq!(b.ladder.memory(), &empty(), "rien de retenu");
            // Après l'abandon : plus rien, même si l'app insiste.
            let t = b.now + Duration::from_secs(60);
            b.ladder.offered(true, t);
            assert_eq!((b.ladder.check(0, t), b.ladder.broke(t), b.ladder.refused()), (Action::Keep, Action::Keep, Action::Keep));
        }
        // H.264 demandé : pas de changement de format.
        let mut b = Bench::new(FOURCC_H264, HOST, empty(), |_, _, _| Does::Mute);
        assert!(!b.run(60.0));
        assert_eq!(b.rungs(), [("H.264", Rung::Full), ("H.264", Rung::Plain), ("H.264", Rung::Exact), ("H.264", Rung::Software)]);
        // Invité, console : le format de l'image ne se change pas.
        let mut b = Bench::new(FOURCC_HEVC, Ability::default(), empty(), |_, _, _| Does::Mute);
        assert!(!b.run(60.0));
        assert_eq!(b.rungs(), [("HEVC", Rung::Full), ("HEVC", Rung::Plain), ("HEVC", Rung::Exact), ("HEVC", Rung::Software)]);
        assert!(b.restarts.is_empty());
    }

    #[test]
    fn echec_en_cours_de_route() {
        // Une erreur isolée : refait au même palier, comme avant.
        let mut l = Ladder::new(FOURCC_HEVC, HOST, empty());
        let t = Instant::now();
        l.opened();
        l.offered(true, t);
        assert_eq!(l.check(1, t), Action::Keep);
        assert_eq!(l.broke(t), Action::Reopen);
        assert_eq!(l.rung(), Rung::Full);
        // Toutes les deux secondes : au troisième échec, le palier suivant.
        let mut b = Bench::new(FOURCC_HEVC, HOST, empty(), |_, r, _| if r == Rung::Full { Does::BreaksAfter(120) } else { Does::Works });
        assert!(b.run(30.0));
        assert_eq!(b.rungs(), [("HEVC", Rung::Full), ("HEVC", Rung::Full), ("HEVC", Rung::Full), ("HEVC", Rung::Plain)]);
        // Une par minute : jamais.
        let mut b = Bench::new(FOURCC_HEVC, HOST, empty(), |_, _, _| Does::BreaksAfter(3600));
        assert!(b.run(400.0));
        assert!(b.rungs().iter().all(|r| r.1 == Rung::Full));
        // Il avale les images sans plus rien rendre : refait aussi.
        let mut b = Bench::new(FOURCC_HEVC, HOST, empty(), |_, r, _| if r == Rung::Full { Does::MuteAfter(30) } else { Does::Works });
        assert!(b.run(30.0));
        assert_eq!(b.rungs().last(), Some(&("HEVC", Rung::Plain)));
    }

    #[test]
    fn bloque_a_l_ouverture() {
        // L'ouverture ne rend jamais la main ; la session relance le flux au bout de 4 s.
        let mut l = Ladder::new(FOURCC_HEVC, HOST, empty());
        assert_eq!(l.opening(), Action::Keep);
        assert_eq!((l.stream(FOURCC_HEVC), l.opening()), (Action::Keep, Action::Reopen));
        assert_eq!((l.rung(), l.take_trouble()), (Rung::Plain, Some(Trouble::Stuck)));
        // Celle-ci finit : la suivante n'a rien à lui reprocher.
        l.opened();
        assert_eq!(l.opening(), Action::Keep);
        l.surface_gone();
        assert_eq!(l.opening(), Action::Keep);
        assert_eq!(l.refused(), Action::Reopen);
        assert_eq!((l.opening(), l.rung()), (Action::Keep, Rung::Exact));
        // Toujours bloqué : le format, le décodeur logiciel, puis la fin.
        assert_eq!([l.opening(), l.opening(), l.opening(), l.opening()], [Action::Restart, Action::Keep, Action::Reopen, Action::GiveUp]);
    }

    #[test]
    fn peu_d_images_n_est_pas_un_decodeur_muet() {
        // Écran immobile : neuf images en dix secondes, le décodeur en garde quelques-unes.
        let mut l = Ladder::new(FOURCC_HEVC, HOST, empty());
        let t = Instant::now();
        l.opened();
        for i in 0..9 {
            l.offered(true, t + Duration::from_secs(i));
            assert_eq!(l.check(0, t + Duration::from_secs(i)), Action::Keep);
        }
        // En cours de route, un écran figé vingt secondes non plus.
        l.check(1, t + Duration::from_secs(9));
        for i in 10..30 {
            l.offered(true, t + Duration::from_secs(i));
            assert_eq!(l.check(1, t + Duration::from_secs(i)), Action::Keep);
        }
        // Sans aucune image donnée : rien à lui reprocher.
        l.opened();
        assert_eq!(l.check(0, t + Duration::from_secs(99)), Action::Keep);
    }

    #[test]
    fn memoire_de_l_appareil() {
        let only_h264 = |f: u32, _: Rung, _: Option<u8>| if f == FOURCC_H264 { Does::Works } else { Does::Mute };
        let mut b = Bench::new(FOURCC_HEVC, HOST, empty(), only_h264);
        b.run(20.0);
        let json = b.ladder.memory().json();
        // Session suivante : le bon format d'emblée, une seule ouverture.
        let mut b = Bench::new(FOURCC_HEVC, HOST, Memory::load(&json, "a"), only_h264);
        assert_eq!(b.ladder.fallback(), Fallback { h264: true, level: None });
        b.run(20.0);
        assert_eq!(b.rungs(), [("H.264", Rung::Exact)]);
        // Le H.264 demandé n'est pas concerné ; un invité non plus (format de l'hôte).
        assert_eq!(Ladder::new(FOURCC_H264, HOST, Memory::load(&json, "a")).rung(), Rung::Full);
        let guest = Ladder::new(FOURCC_HEVC, Ability::default(), Memory::load(&json, "a"));
        assert_eq!((guest.rung(), guest.fallback()), (Rung::Full, Fallback::default()));
        // HEVC choisi en cours de session : le flux est repris au bon format.
        let mut l = Ladder::new(FOURCC_H264, HOST, Memory::load(&json, "a"));
        assert_eq!(l.stream(FOURCC_H264), Action::Keep);
        assert_eq!(l.stream(FOURCC_HEVC), Action::Restart);
        assert!(l.fallback().h264);
        assert_eq!(l.stream(FOURCC_H264), Action::Keep);
        // Système ou app mis à jour, fichier abîmé : tout est oublié.
        assert_eq!(Memory::load(&json, "b").get(FOURCC_HEVC), None);
        assert_eq!(Memory::load("{", "a").get(FOURCC_HEVC), None);
        // Ce qui était retenu ne marche plus : on descend, puis on oublie.
        let mut b = Bench::new(FOURCC_HEVC, HOST, Memory::load(&json, "a"), |_, _, _| Does::Mute);
        assert!(!b.run(60.0));
        assert_eq!(b.ladder.memory().get(FOURCC_HEVC), None);
    }

    #[test]
    fn un_rate_ne_ralentit_pas_un_appareil_qui_marche() {
        let mut b = Bench::new(FOURCC_HEVC, HOST, empty(), |_, _, _| Does::Works);
        b.run(10.0);
        let json = b.ladder.memory().json();
        // Muet un soir : 3 s avant d'essayer autre chose, pour cette session seulement.
        let mut b = Bench::new(FOURCC_HEVC, HOST, Memory::load(&json, "a"), |_, r, _| if r == Rung::Full { Does::Mute } else { Does::Works });
        b.run(30.0);
        assert_eq!(b.rungs(), [("HEVC", Rung::Full), ("HEVC", Rung::Plain)]);
        assert!((3000..3300).contains(&b.opened[1].2), "{:?}", b.opened);
        assert_eq!(b.ladder.memory().json(), json);
        // Quelques images puis plus rien : pas de quoi le retenir.
        let mut b = Bench::new(FOURCC_HEVC, HOST, empty(), |_, _, _| Does::Works);
        b.run(4.0);
        assert_eq!(b.ladder.memory(), &empty());
    }

    #[test]
    fn logiciel_qui_ne_suit_pas() {
        let does = |_: u32, r: Rung, level: Option<u8>| match (r, level) {
            (Rung::Software, Some(2)) => Does::Works,
            (Rung::Software, _) => Does::Late,
            _ => Does::Refuses,
        };
        let mut b = Bench::new(FOURCC_HEVC, HOST, empty(), does);
        assert!(b.run(30.0));
        let f = |level| Fallback { h264: true, level };
        assert_eq!(b.restarts, [f(None), f(Some(1)), f(Some(2))]);
        assert_eq!(b.ladder.fallback(), f(Some(2)));
        // Au dernier cran, ou sans écran virtuel : il reste comme il est.
        let mut b = Bench::new(FOURCC_HEVC, Ability { h264: true, level: false }, empty(), |_, r, _| if r == Rung::Software { Does::Late } else { Does::Refuses });
        assert!(b.run(30.0));
        assert_eq!(b.restarts, [f(None)]);
        // Un décodeur matériel en retard ne baisse jamais la définition d'ici.
        let mut b = Bench::new(FOURCC_HEVC, HOST, empty(), |_, _, _| Does::Late);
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
