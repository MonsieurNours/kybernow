//! Agrandir l'image reçue aux pixels de l'écran (docs/agrandissement.md) :
//! quand le faire, avec quelle netteté, quand y renoncer, quand le dire. La
//! même règle pour un ordinateur et pour une console.
//!
//! Une règle pure, sans horloge ni puce graphique : l'app dit la taille de
//! chaque image et de la place où elle la montre, et ce que le dessin a coûté.
//! Elle garantit :
//! - jamais pour une image déjà à la taille de l'écran, ni presque ;
//! - rien n'est refait à chaque taille pendant que la fenêtre bouge ;
//! - un appareil qui ne tient pas la cadence y renonce pour la session, et on
//!   ne le dit qu'une fois.

use std::collections::HashMap;

use crate::follow::Size;
use crate::i18n::{self, Lang};
use crate::profile::Profile;

pub use kybernow_rules::upscale::{self as rule, DEFAULT_SHARPNESS, Held, MIN_RATIO};
/// À partir de là, la netteté choisie s'applique entière. Plus près de la
/// taille de l'écran, les contours sont déjà francs : elle durcirait trop.
const FULL_RATIO: f64 = 2.0;
/// Part de la netteté qui reste au plus petit agrandissement.
const LOW_SHARE: f64 = 0.3;
/// Une nouvelle taille doit tenir ce temps avant d'être agrandie (s).
const SETTLE: f64 = 0.15;
/// La puce graphique passe plus que cette part du temps à dessiner : elle ne
/// tient pas la cadence.
const MAX_BUSY: f64 = 0.6;
/// Ou bien chaque image arrive trop tard : dessin médian, en ms.
const MAX_MS: f64 = 8.0;
/// Pour une console, ce dessin ne prend pas plus que cette part du temps d'une
/// image : 6,7 ms à 60 par seconde, 3,3 ms à 120. On y joue, et il est allumé
/// d'office : le retard passe avant la netteté. Un tiers couperait à tort en 6K
/// (jusqu'à 5,4 ms sur un M4 Max, docs/agrandissement.md).
const CONSOLE_SHARE: f64 = 0.4;
/// Secondes trop lentes de suite avant de renoncer.
const LATE_SECONDS: u8 = 3;
/// Sous cette cadence, une seconde où la puce est peu occupée ne juge pas
/// l'appareil : un écran presque immobile la laisse au ralenti, et chaque image
/// lui coûte plus. Très occupée, c'est elle qui retient les images.
const MIN_IMAGES: usize = 20;
/// Images écartées après chaque préparation.
const WARM_UP: u8 = 10;

/// Allumé pour cet ordinateur ? `base` : le profil dont part « Personnalisé ».
/// La règle : `kybernow_rules::upscale::on`.
pub fn on(choice: Option<bool>, profile: Option<Profile>, base: Option<Profile>, battery: bool, slow: bool) -> bool {
    kybernow_rules::upscale::on(choice, profile.or(base).map(Profile::key), battery, slow)
}

/// Pourquoi il est éteint sans que la personne l'ait choisi, pour les réglages.
pub fn held_text(lang: Lang, held: Held) -> String {
    i18n::tr(lang, match held { Held::Slow => "upscale.slow", Held::Battery => "upscale.battery" }, &[])
}

/// Comment dessiner une image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Draw {
    /// Comme avant : à sa taille, réduite ou étirée.
    Plain,
    /// Étirée pour l'instant, la taille vient de changer : la redessiner dans
    /// ce temps (s) si aucune image n'arrive d'ici là.
    Wait(f64),
    /// Agrandie, avec cette netteté (0 à 1).
    Sharp(f32),
}

/// Ce que l'agrandissement fait en ce moment, pour l'app.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum State {
    /// Coupé par la personne, ou pas encore d'image.
    Off,
    /// L'image a la taille de l'écran, ou elle est plus grande.
    Fits,
    /// Un peu plus petite : étirée, l'agrandir n'y gagnerait rien.
    Near,
    Active { from: Size, to: Size },
    /// Coupé tout seul ; dessin médian de la dernière seconde (ms).
    TooSlow { ms: f64 },
    /// L'appareil ne sait pas le faire : ne pas le proposer.
    Unavailable,
}

impl State {
    /// L'aide sous le réglage. `window` : l'image est dans une fenêtre, pas en
    /// plein écran. `None` : le réglage ne se montre pas.
    pub fn text(&self, lang: Lang, window: bool) -> Option<String> {
        let place = i18n::tr(lang, if window { "upscale.window" } else { "upscale.screen" }, &[]);
        let dims = |s: &Size| format!("{} × {}", s.width, s.height);
        Some(match self {
            State::Off => i18n::tr(lang, "upscale.off", &[]),
            State::Fits => i18n::tr(lang, "upscale.fits", &[("place", &place)]),
            State::Near => i18n::tr(lang, "upscale.near", &[("place", &place)]),
            State::Active { from, to } => i18n::tr(lang, "upscale.active", &[("from", &dims(from)), ("to", &dims(to)), ("place", &place)]),
            State::TooSlow { .. } => i18n::tr(lang, "upscale.slow", &[]),
            State::Unavailable => return None,
        })
    }

    /// L'image est en HDR, et cette app ne l'agrandit pas : la raison, sur la ligne grisée.
    pub fn hdr(lang: Lang) -> String {
        i18n::tr(lang, "upscale.hdr", &[])
    }

    /// L'avis montré une fois sur l'image quand l'agrandissement se coupe.
    pub fn cut_notice(lang: Lang) -> String {
        i18n::tr(lang, "upscale.cut", &[])
    }
}

/// Un écran de la session.
#[derive(Debug, Clone, Copy)]
struct Screen {
    from: Size,
    to: Size,
    /// Quand cette taille a commencé ; `None` : la première, rien à attendre.
    since: Option<f64>,
}

#[derive(Debug)]
struct Watch {
    /// Début de la seconde en cours.
    start: Option<f64>,
    /// Ce que chaque dessin a coûté (ms).
    costs: Vec<f64>,
    skip: u8,
    late: u8,
}

impl Watch {
    fn new() -> Self {
        Self { start: None, costs: Vec::new(), skip: WARM_UP, late: 0 }
    }
}

/// L'agrandissement d'une session : tous ses écrans, une seule puce graphique.
#[derive(Debug)]
pub struct Upscale {
    on: bool,
    sharpness: u8,
    available: bool,
    console: bool,
    screens: HashMap<u32, Screen>,
    watch: Watch,
    cost: Option<f64>,
    slow: Option<f64>,
    /// La coupure a été dite : une fois par session, pas plus.
    told: bool,
}

impl Default for Upscale {
    fn default() -> Self {
        Self::new()
    }
}

impl Upscale {
    pub fn new() -> Self {
        Self { on: true, sharpness: DEFAULT_SHARPNESS, available: true, console: false, screens: HashMap::new(), watch: Watch::new(), cost: None, slow: None, told: false }
    }

    /// Une partie sur une console : limite plus basse, selon la cadence.
    pub fn console() -> Self {
        Self { console: true, ..Self::new() }
    }

    /// Ce que valent les réglages maintenant, choix de la personne ou valeur du
    /// profil. Une coupure tient : l'appareil n'a pas changé.
    pub fn set(&mut self, on: bool, sharpness: u8) {
        self.on = on;
        self.sharpness = sharpness.min(100);
    }

    /// La personne vient de le rallumer elle-même : une coupure s'efface. Jamais
    /// pour un changement de profil.
    pub fn retry(&mut self) {
        self.slow = None;
        self.watch = Watch::new();
    }

    /// Il s'est coupé tout seul, dans cette session ou une autre.
    pub fn is_cut(&self) -> bool {
        self.slow.is_some()
    }

    /// La puce graphique ne sait pas agrandir, ou l'a refusé.
    pub fn unavailable(&mut self) {
        self.available = false;
    }

    /// L'image de `from` pixels va être montrée dans `to` pixels (sans les
    /// bandes noires), sur l'écran `screen` de la session.
    pub fn picture(&mut self, screen: u32, now: f64, from: Size, to: Size) -> Draw {
        let since = match self.screens.get(&screen) {
            Some(s) if (s.from, s.to) == (from, to) => s.since,
            Some(_) => Some(now),
            None => None,
        };
        self.screens.insert(screen, Screen { from, to, since });
        if !matches!(self.state(screen), State::Active { .. }) {
            return Draw::Plain;
        }
        if let Some(left) = since.map(|t| t + SETTLE - now).filter(|left| *left > 1e-6) {
            self.watch.skip = WARM_UP;
            return Draw::Wait(left);
        }
        Draw::Sharp(sharpness(self.sharpness, ratio(from, to)))
    }

    /// Une image vient d'être agrandie : ce que son dessin a coûté à la puce
    /// graphique, sans la barre ni les panneaux. Une app qui ne sait pas les
    /// compter à part ne dit rien tant qu'ils sont ouverts, ni quand elle
    /// redessine une image déjà agrandie. Vrai : l'agrandissement vient de se
    /// couper pour la première fois de la session, à dire
    /// ([`State::cut_notice`]) ; ensuite, seul l'état le montre.
    pub fn drawn(&mut self, now: f64, ms: f64) -> bool {
        if self.slow.is_some() || !ms.is_finite() || ms <= 0.0 {
            return false;
        }
        let w = &mut self.watch;
        if w.skip > 0 {
            w.skip -= 1;
            w.start = None;
            w.costs.clear();
            return false;
        }
        let start = *w.start.get_or_insert(now);
        w.costs.push(ms);
        let time = now - start;
        if time < 1.0 {
            return false;
        }
        let mut costs = std::mem::take(&mut w.costs);
        w.start = Some(now);
        // Trop peu d'images, ou une longue pause au milieu (une surface ouverte :
        // l'app ne dit alors rien) : rien à en dire. Après une pause, les
        // secondes lentes d'avant ne se suivent plus.
        if time > 2.0 {
            w.late = 0;
        }
        let busy = costs.iter().sum::<f64>() / (time * 1000.0);
        if time > 2.0 || (costs.len() < MIN_IMAGES && busy <= MAX_BUSY) {
            return false;
        }
        // Le temps d'une image, à la cadence reçue pendant cette seconde.
        let frame = time * 1000.0 / (costs.len() - 1).max(1) as f64;
        let limit = if self.console { MAX_MS.min(CONSOLE_SHARE * frame) } else { MAX_MS };
        costs.sort_by(f64::total_cmp);
        let median = costs[costs.len() / 2];
        self.cost = Some(median);
        if busy <= MAX_BUSY && median <= limit {
            w.late = 0;
            return false;
        }
        w.late += 1;
        if w.late < LATE_SECONDS {
            return false;
        }
        self.slow = Some(median);
        !std::mem::replace(&mut self.told, true)
    }

    /// Ce que coûte le dessin d'une image, en ms : la médiane de la dernière
    /// seconde assez pleine pour le dire.
    pub fn cost(&self) -> Option<f64> {
        self.cost
    }

    pub fn state(&self, screen: u32) -> State {
        if !self.available {
            return State::Unavailable;
        }
        let (true, Some(s)) = (self.on, self.screens.get(&screen)) else {
            return State::Off;
        };
        if let Some(ms) = self.slow {
            return State::TooSlow { ms };
        }
        plan(s.from, s.to)
    }

    /// Un écran de moins dans la session.
    pub fn forget(&mut self, screen: u32) {
        self.screens.remove(&screen);
    }
}

/// Ce que deviendrait une image de `from` pixels montrée dans `to` : pour en
/// parler avant la session, dans les réglages.
pub fn plan(from: Size, to: Size) -> State {
    let (a, b) = ((from.width, from.height), (to.width, to.height));
    match ratio(from, to) {
        r if r <= 1.0 => State::Fits,
        _ if !kybernow_rules::upscale::worth(a, b) => State::Near,
        _ => State::Active { from, to },
    }
}

/// De combien l'image grandit ; ses proportions sont gardées, au pixel près.
fn ratio(from: Size, to: Size) -> f64 {
    kybernow_rules::upscale::ratio((from.width, from.height), (to.width, to.height))
}

/// La netteté à appliquer (0 à 1) pour celle que la personne a choisie.
fn sharpness(chosen: u8, ratio: f64) -> f32 {
    let near = ((ratio - MIN_RATIO) / (FULL_RATIO - MIN_RATIO)).clamp(0.0, 1.0);
    (f64::from(chosen) / 100.0 * (LOW_SHARE + (1.0 - LOW_SHARE) * near)) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    const HD: Size = Size { width: 1920, height: 1080 };
    const QHD: Size = Size { width: 2560, height: 1440 };
    const UHD: Size = Size { width: 3840, height: 2160 };

    /// `seconds` à `hz` images par seconde, chacune à `ms` ; rend le nombre de coupures dites.
    fn play(u: &mut Upscale, from: f64, seconds: f64, hz: f64, ms: f64) -> usize {
        let n = (seconds * hz) as usize;
        (0..n).filter(|i| u.drawn(from + *i as f64 / hz, ms)).count()
    }

    #[test]
    fn plus_petite_que_l_ecran_agrandie() {
        let mut u = Upscale::new();
        assert_eq!(u.state(0), State::Off);
        assert_eq!(u.picture(0, 0.0, HD, UHD), Draw::Sharp(0.4));
        assert_eq!(u.state(0), State::Active { from: HD, to: UHD });
        assert_eq!(u.state(0).text(Lang::Fr, false).unwrap(), "De 1920 × 1080 aux 3840 × 2160 de cet écran.");
        assert_eq!(u.state(0).text(Lang::En, false).unwrap(), "From 1920 × 1080 to this screen’s 3840 × 2160.");
        assert_eq!(u.state(0).text(Lang::Fr, true).unwrap(), "De 1920 × 1080 aux 3840 × 2160 de cette fenêtre.");
    }

    #[test]
    fn a_la_taille_de_l_ecran_ou_presque_jamais() {
        let mut u = Upscale::new();
        assert_eq!(u.picture(0, 0.0, UHD, UHD), Draw::Plain);
        assert_eq!(u.state(0), State::Fits);
        // Fenêtre plus petite que l'image.
        assert_eq!(u.picture(1, 0.0, UHD, HD), Draw::Plain);
        assert_eq!(u.state(1), State::Fits);
        // Un arrondi d'un pixel, puis un dixième : étirée.
        assert_eq!(u.picture(2, 0.0, HD, Size { width: 1922, height: 1081 }), Draw::Plain);
        assert_eq!(u.picture(3, 0.0, QHD, Size { width: 2880, height: 1620 }), Draw::Plain);
        assert_eq!(u.state(3), State::Near);
        // Une image 4K : pas sur un écran 5K, oui sur un 6K.
        assert_eq!(plan(UHD, Size { width: 5120, height: 2880 }), State::Near);
        assert!(matches!(plan(UHD, Size { width: 6016, height: 3384 }), State::Active { .. }));
        assert!(matches!(plan(HD, QHD), State::Active { .. }) && matches!(plan(Size { width: 5120, height: 1440 }, Size { width: 7680, height: 2160 }), State::Active { .. }));
        // Une image vide ne fait rien de travers.
        assert_eq!(u.picture(4, 0.0, UHD, Size { width: 0, height: 0 }), Draw::Plain);
    }

    #[test]
    fn la_nettete_suit_l_agrandissement() {
        let sharp = |to: Size, chosen| {
            let mut u = Upscale::new();
            u.set(true, chosen);
            match u.picture(0, 0.0, HD, to) {
                Draw::Sharp(s) => s,
                other => panic!("{other:?}"),
            }
        };
        let (small, middle, full) = (sharp(QHD, 40), sharp(Size { width: 2880, height: 1620 }, 40), sharp(UHD, 40));
        assert!(small < middle && middle < full, "{small} {middle} {full}");
        assert_eq!(full, 0.4);
        assert_eq!(sharp(Size { width: 5120, height: 2880 }, 40), 0.4, "au-delà du double, pas plus");
        assert_eq!(sharp(QHD, 0), 0.0);
        assert_eq!(sharp(UHD, 200), 1.0);
    }

    #[test]
    fn coupe_par_la_personne() {
        let mut u = Upscale::new();
        u.set(false, 40);
        assert_eq!(u.picture(0, 0.0, HD, UHD), Draw::Plain);
        assert_eq!(u.state(0), State::Off);
        u.set(true, 40);
        assert!(matches!(u.picture(0, 1.0, HD, UHD), Draw::Sharp(_)), "rallumé, sans attendre");
    }

    #[test]
    fn la_fenetre_bouge_etiree_puis_agrandie() {
        let mut u = Upscale::new();
        assert!(matches!(u.picture(0, 0.0, HD, UHD), Draw::Sharp(_)));
        for i in 1..30u32 {
            let to = Size { width: 3840 - i * 8, height: 2160 - i * 4 };
            assert!(matches!(u.picture(0, f64::from(i) / 60.0, HD, to), Draw::Wait(_)));
        }
        let to = Size { width: 3840 - 29 * 8, height: 2160 - 29 * 4 };
        let Draw::Wait(left) = u.picture(0, 0.5, HD, to) else { panic!() };
        assert!((left - (29.0 / 60.0 + SETTLE - 0.5)).abs() < 1e-9);
        assert!(matches!(u.picture(0, 0.5 + left, HD, to), Draw::Sharp(_)));
        // Un autre écran n'attend pas celui-là.
        assert!(matches!(u.picture(1, 0.5, HD, UHD), Draw::Sharp(_)));
    }

    #[test]
    fn l_appareil_ne_suit_pas_coupe_et_dit_une_fois() {
        let mut u = Upscale::new();
        u.picture(0, 0.0, HD, UHD);
        // 12 ms de dessin à 60 images par seconde : 72 % du temps.
        assert_eq!(play(&mut u, 0.0, 8.0, 60.0, 12.0), 1);
        assert_eq!(u.state(0), State::TooSlow { ms: 12.0 });
        assert_eq!(u.cost(), Some(12.0));
        assert_eq!(u.picture(0, 9.0, HD, UHD), Draw::Plain);
        assert_eq!(State::cut_notice(Lang::Fr), "L’agrandissement s’est coupé\u{202f}: cet appareil n’allait pas assez vite.");
        // Pour toute la session : un profil qui l'éteint puis le rallume n'y
        // change rien, la personne si.
        u.set(false, 60);
        assert_eq!(u.state(0), State::Off);
        u.set(true, 60);
        assert_eq!((u.picture(0, 10.0, HD, UHD), u.state(0)), (Draw::Plain, State::TooSlow { ms: 12.0 }));
        u.retry();
        assert!(matches!(u.picture(0, 11.0, HD, UHD), Draw::Sharp(_)));
        assert_eq!(play(&mut u, 11.0, 8.0, 60.0, 12.0), 0, "il se recoupe sans le redire");
        assert!(matches!(u.state(0), State::TooSlow { .. }));
    }

    #[test]
    fn l_appareil_suit_rien_ne_se_coupe() {
        // Mesuré en 5K sur un M4 Max, puce au ralenti : 4,1 ms à 60 et 120 images par seconde.
        for (hz, ms) in [(60.0, 4.12), (120.0, 4.2), (60.0, 7.9)] {
            let mut u = Upscale::new();
            u.picture(0, 0.0, HD, UHD);
            assert_eq!(play(&mut u, 0.0, 30.0, hz, ms), 0, "{hz} {ms}");
        }
        // 120 images par seconde laissent moins de temps : 6 ms ne tiennent pas.
        let mut u = Upscale::new();
        u.picture(0, 0.0, HD, UHD);
        assert_eq!(play(&mut u, 0.0, 8.0, 120.0, 6.0), 1);
    }

    #[test]
    fn une_console_a_une_limite_selon_la_cadence() {
        let cut = |mut u: Upscale, hz, ms| {
            u.picture(0, 0.0, HD, UHD);
            play(&mut u, 0.0, 10.0, hz, ms) == 1
        };
        // 40 % du temps d'une image : 6,7 ms à 60 par seconde, 3,3 ms à 120 ;
        // à 30, jamais plus de 8 ms.
        for (hz, fits, late) in [(60.0, 6.5, 6.9), (120.0, 3.2, 3.5), (30.0, 7.9, 8.1)] {
            assert!(!cut(Upscale::console(), hz, fits) && cut(Upscale::console(), hz, late), "{hz}");
        }
        // Le plus long mesuré en 6K sur un M4 Max tient ; un ordinateur garde sa limite.
        assert!(!cut(Upscale::console(), 60.0, 5.4) && !cut(Upscale::new(), 60.0, 7.5));
    }

    #[test]
    fn un_mauvais_moment_ne_suffit_pas() {
        let mut u = Upscale::new();
        u.picture(0, 0.0, HD, UHD);
        let mut said = 0;
        for i in 0..10 {
            said += play(&mut u, f64::from(i) * 3.0, 2.0, 60.0, 14.0);
            said += play(&mut u, f64::from(i) * 3.0 + 2.0, 1.0, 60.0, 2.0);
        }
        assert_eq!(said, 0, "deux secondes lentes, une bonne");
        // Une surface ouverte entre-temps, l'app ne dit rien : les secondes lentes
        // d'avant et d'après ne s'ajoutent pas.
        let mut u = Upscale::new();
        u.picture(0, 0.0, HD, UHD);
        for i in 0..5 {
            assert_eq!(play(&mut u, f64::from(i) * 20.0, 2.5, 60.0, 14.0), 0, "{i}");
        }
        // Bureau presque immobile, puce au ralenti : pas un jugement.
        assert_eq!(play(&mut u, 100.0, 30.0, 10.0, 20.0), 0);
        assert!(!u.drawn(200.0, f64::NAN) && !u.drawn(200.0, 0.0));
        // Quinze images par seconde parce que la puce ne va pas plus vite.
        let mut u = Upscale::new();
        u.picture(0, 0.0, HD, UHD);
        assert_eq!(play(&mut u, 0.0, 8.0, 15.0, 62.0), 1);
    }

    #[test]
    fn plusieurs_ecrans_une_seule_puce() {
        // Deux écrans à 60 images par seconde, 6 ms chacun : 72 % du temps.
        let mut u = Upscale::new();
        u.picture(0, 0.0, HD, UHD);
        u.picture(1, 0.0, HD, UHD);
        let said = (0..600).filter(|i| u.drawn(f64::from(*i) / 120.0, 6.0)).count();
        assert_eq!(said, 1);
        assert!(matches!(u.state(0), State::TooSlow { .. }) && matches!(u.state(1), State::TooSlow { .. }));
        u.forget(1);
        assert_eq!(u.state(1), State::Off);
    }

    #[test]
    fn la_puce_ne_sait_pas_faire() {
        let mut u = Upscale::new();
        u.unavailable();
        assert_eq!(u.picture(0, 0.0, HD, UHD), Draw::Plain);
        assert_eq!(u.state(0), State::Unavailable);
        assert_eq!(u.state(0).text(Lang::Fr, false), None);
    }

    #[test]
    fn eteint_d_office_en_jeu_seulement() {
        use Profile::*;
        for (profile, expected) in [(Jeu, false), (Bureau, true), (Max, true), (Auto, true)] {
            assert_eq!(on(None, Some(profile), None, false, false), expected, "{profile:?}");
            // « Personnalisé, à partir de… » : comme le profil de départ.
            assert_eq!(on(None, None, Some(profile), false, false), expected, "personnalisé depuis {profile:?}");
            // Le choix de la personne passe avant, dans tous les profils.
            assert!(on(Some(true), Some(profile), None, false, false) && !on(Some(false), Some(profile), None, false, false));
        }
        // Un profil en place l'emporte sur un ancien point de départ.
        assert!(on(None, Some(Bureau), Some(Jeu), false, false));
        // Sur batterie : éteint tant que la personne n'a rien choisi.
        for profile in [Jeu, Bureau, Max, Auto] {
            assert!(!on(None, Some(profile), None, true, false) && on(Some(true), Some(profile), None, true, false));
        }
        // Personnalisé d'avant la 0.90 : on ne sait pas d'où il vient, éteint.
        // Une console : allumée d'office, sous les mêmes conditions.
        for (choice, battery, slow, lit) in [(None, false, false, true), (None, true, false, false), (None, false, true, false), (Some(true), true, true, true)] {
            assert_eq!(rule::on(choice, Some("console"), battery, slow), lit, "{choice:?} {battery} {slow}");
        }
        assert_eq!(rule::held(None, Some("console"), true, false), Some(Held::Battery));
        // Une coupure retenue ne vaut que tant que rien n'est choisi.
        assert!(!on(None, Some(Max), None, false, true) && on(Some(true), Some(Max), None, false, true));
        assert_eq!(held_text(Lang::Fr, Held::Battery), "Éteint sur batterie. Vous pouvez l’allumer.");
        assert!(!on(None, None, None, false, false) && on(Some(true), None, None, false, false));
    }

    /// Profil changé en pleine session : l'image déjà là change de dessin tout
    /// de suite, sans passer par l'attente d'une taille nouvelle.
    #[test]
    fn profil_change_en_session() {
        let mut u = Upscale::new();
        u.set(on(None, Some(Profile::Jeu), None, false, false), 40);
        assert_eq!(u.picture(0, 0.0, HD, UHD), Draw::Plain);
        u.set(on(None, Some(Profile::Bureau), None, false, false), 40);
        assert_eq!(u.picture(0, 5.0, HD, UHD), Draw::Sharp(0.4));
        u.set(on(None, Some(Profile::Jeu), None, false, false), 40);
        assert_eq!(u.picture(0, 6.0, HD, UHD), Draw::Plain);
        // Allumé par la personne en Jeu, gardé d'un profil à l'autre.
        for profile in [Profile::Jeu, Profile::Max, Profile::Jeu] {
            u.set(on(Some(true), Some(profile), None, false, false), 40);
            assert_eq!(u.picture(0, 7.0, HD, UHD), Draw::Sharp(0.4));
        }
    }

    #[test]
    fn textes_dans_les_deux_langues() {
        for s in [State::Off, State::Fits, State::Near, State::TooSlow { ms: 9.0 }] {
            let (fr, en) = (s.text(Lang::Fr, true).unwrap(), s.text(Lang::En, true).unwrap());
            assert!(!fr.starts_with("upscale.") && !en.starts_with("upscale.") && fr != en, "{fr} {en}");
        }
        assert_eq!((State::hdr(Lang::Fr).as_str(), State::hdr(Lang::En).as_str()), ("En HDR, l’image reste étirée.", "In HDR, the picture stays stretched."));
    }
}
