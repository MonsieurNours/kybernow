//! Agrandir l'image à la taille de l'écran (docs/agrandissement.md) : ce
//! qu'une session en sait, tous ses écrans compris. La règle est dans
//! [`crate::upscale`] ; ici, son horloge, ce que la personne a choisi et qui
//! prévenir quand elle se coupe. Pour les apps Windows et Linux, dont le dessin
//! suit chacune à sa façon ; les apps Apple passent par leur pont.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Instant;

use crate::follow::Size;
use crate::i18n::Lang;
use crate::profile::Profile;
use crate::upscale::{self, Draw, State, Upscale};

/// Allumé pour cet ordinateur ? `profile` : le nom gardé avec ses réglages. Dans
/// ces apps, une retouche garde le nom du profil dont elle part : il n'y a pas
/// d'autre base.
pub fn chosen(choice: Option<bool>, profile: &str) -> bool {
    upscale::on(choice, Profile::parse(profile), None)
}

/// Ce que le panneau Image montre de l'agrandissement.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct View {
    pub help: String,
    /// Il s'est coupé tout seul.
    pub cut: bool,
}

struct Kept {
    rule: Upscale,
    choice: Option<bool>,
    /// L'écran principal de la session, dont on parle.
    screen: u32,
}

/// L'agrandissement d'une session. Éteint au départ : une session qui ne le
/// demande pas (un invité, un ami, une console) dessine comme avant.
pub struct Enlarge {
    kept: Mutex<Kept>,
    /// Lu à chaque image, sans verrou : éteint, rien de plus ne se fait.
    on: AtomicBool,
    /// Change avec les réglages : l'image en place est à redessiner.
    turn: AtomicU64,
    started: Instant,
    cut: OnceLock<Box<dyn Fn() + Send + Sync>>,
}

impl Default for Enlarge {
    fn default() -> Self {
        let mut rule = Upscale::new();
        rule.set(false, upscale::DEFAULT_SHARPNESS);
        Self { kept: Mutex::new(Kept { rule, choice: None, screen: 0 }), on: AtomicBool::new(false), turn: AtomicU64::new(0), started: Instant::now(), cut: OnceLock::new() }
    }
}

/// Un numéro d'écran pour la règle, jamais repris.
pub fn new_screen() -> u32 {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

impl Enlarge {
    /// Un fil tombé pendant qu'il le tenait ne doit pas arrêter l'image.
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Les réglages de l'ordinateur : au départ, puis à chaque changement, d'où
    /// qu'il vienne (panneau, réglages ouverts pendant la session, profil).
    /// Rallumé par la personne, il a de nouveau sa chance ; un changement de
    /// profil n'efface pas une coupure.
    pub fn set(&self, choice: Option<bool>, profile: &str, sharpness: u8) {
        let on = chosen(choice, profile);
        let mut k = self.kept();
        if choice == Some(true) && k.choice != Some(true) {
            k.rule.retry();
        }
        k.choice = choice;
        k.rule.set(on, sharpness);
        self.on.store(on, Ordering::Relaxed);
        self.turn.fetch_add(1, Ordering::Relaxed);
    }

    /// Coupé tout seul, puis rallumé : le réglage, lui, n'avait pas changé.
    pub fn again(&self) {
        self.kept().rule.retry();
        self.turn.fetch_add(1, Ordering::Relaxed);
    }

    /// Qui prévenir, une fois par session, quand il se coupe tout seul (appelé
    /// sur le fil de l'image).
    pub fn on_cut(&self, f: impl Fn() + Send + Sync + 'static) {
        let _ = self.cut.set(Box::new(f));
    }

    pub fn is_on(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }

    pub fn turn(&self) -> u64 {
        self.turn.load(Ordering::Relaxed)
    }

    /// Comment montrer l'image de l'écran `screen`, de `from` à `to` pixels ;
    /// `main` : c'est l'écran principal de la session.
    pub fn picture(&self, screen: u32, main: bool, from: (u32, u32), to: (u32, u32)) -> Draw {
        if !self.is_on() {
            return Draw::Plain;
        }
        let size = |(width, height): (u32, u32)| Size { width, height };
        let mut k = self.kept();
        if main {
            k.screen = screen;
        }
        k.rule.picture(screen, self.started.elapsed().as_secs_f64(), size(from), size(to))
    }

    /// Une image vient d'être agrandie, en `ms` de carte graphique.
    pub fn drawn(&self, ms: f64) {
        let told = self.kept().rule.drawn(self.started.elapsed().as_secs_f64(), ms);
        if told {
            log::info!("agrandissement coupé : {ms:.1} ms par image, cet appareil ne suit pas");
            if let Some(f) = self.cut.get() {
                f();
            }
        }
    }

    /// Ce que coûte une image agrandie, en ms (essais).
    pub fn cost(&self) -> Option<f64> {
        self.kept().rule.cost()
    }

    /// La carte ne sait pas agrandir, ou ne dit pas ce que cela lui coûte :
    /// sans mesure, rien ne l'arrêterait sur un appareil qui ne suit pas.
    pub fn unavailable(&self, why: &str) {
        log::warn!("agrandissement : {why}, image étirée");
        self.kept().rule.unavailable();
    }

    pub fn forget(&self, screen: u32) {
        self.kept().rule.forget(screen);
    }

    /// Pour le panneau Image ; rien : ne pas proposer le réglage.
    pub fn view(&self, lang: Lang, window: bool) -> Option<View> {
        let k = self.kept();
        let state = k.rule.state(k.screen);
        Some(View { help: state.text(lang, window)?, cut: matches!(state, State::TooSlow { .. }) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HD: (u32, u32) = (1920, 1080);
    const UHD: (u32, u32) = (3840, 2160);

    /// L'appareil ne suit pas : la règle avance d'elle-même, sans attendre.
    fn cut(e: &Enlarge) {
        let mut k = e.kept();
        let from = e.started.elapsed().as_secs_f64();
        for i in 0..400 {
            k.rule.drawn(from + f64::from(i) / 60.0, 14.0);
        }
    }

    #[test]
    fn eteint_au_depart_et_en_jeu() {
        let e = Enlarge::default();
        assert_eq!(e.picture(1, true, HD, UHD), Draw::Plain);
        for (profile, on) in [("jeu", false), ("bureau", true), ("max", true), ("auto", true), ("inconnu", false)] {
            assert_eq!(chosen(None, profile), on, "{profile}");
            assert!(chosen(Some(true), profile) && !chosen(Some(false), profile));
            e.set(None, profile, 40);
            assert_eq!(e.picture(1, true, HD, UHD) != Draw::Plain, on, "{profile}");
        }
    }

    #[test]
    fn chaque_changement_redessine() {
        let e = Enlarge::default();
        let before = e.turn();
        e.set(Some(true), "jeu", 40);
        assert!(e.turn() != before);
        assert_eq!(e.picture(1, true, HD, UHD), Draw::Sharp(0.4));
        e.set(Some(true), "jeu", 80);
        assert_eq!(e.picture(1, true, HD, UHD), Draw::Sharp(0.8));
        e.picture(2, false, UHD, UHD);
        assert_eq!(e.view(Lang::Fr, false), Some(View { help: "De 1920 × 1080 aux 3840 × 2160 de cet écran.".into(), cut: false }));
    }

    #[test]
    fn une_coupure_tient_jusqu_a_un_geste_de_la_personne() {
        let e = Enlarge::default();
        e.set(None, "bureau", 40);
        e.picture(1, true, HD, UHD);
        cut(&e);
        assert!(e.view(Lang::Fr, false).unwrap().cut);
        for profile in ["jeu", "max", "bureau"] {
            e.set(None, profile, 40);
        }
        assert_eq!(e.picture(1, true, HD, UHD), Draw::Plain, "le profil n'y change rien");
        e.set(Some(true), "bureau", 40);
        assert!(matches!(e.picture(1, true, HD, UHD), Draw::Sharp(_)), "la personne le rallume");
        cut(&e);
        e.set(Some(true), "bureau", 60);
        assert_eq!(e.picture(1, true, HD, UHD), Draw::Plain, "un autre réglage ne le rallume pas");
        e.again();
        assert!(matches!(e.picture(1, true, HD, UHD), Draw::Sharp(_)));
    }

    #[test]
    fn une_carte_qui_ne_sait_pas_ne_le_propose_pas() {
        let e = Enlarge::default();
        e.set(Some(true), "bureau", 40);
        e.unavailable("essai");
        assert_eq!((e.picture(1, true, HD, UHD), e.view(Lang::Fr, false)), (Draw::Plain, None));
    }
}
