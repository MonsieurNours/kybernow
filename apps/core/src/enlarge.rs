//! Agrandir l'image à la taille de l'écran (docs/agrandissement.md) : ce
//! qu'une session en sait, tous ses écrans compris. La règle est dans
//! [`crate::upscale`] ; ici, son horloge, ce que la personne a choisi et qui
//! prévenir quand elle se coupe. Pour les apps Windows et Linux, dont le dessin
//! suit chacune à sa façon ; les apps Apple passent par leur pont.

use std::collections::BTreeSet;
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
pub fn chosen(choice: Option<bool>, profile: &str, battery: bool) -> bool {
    upscale::on(choice, Profile::parse(profile), None, battery)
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
    /// Ce que la personne a choisi ; `None` : pas encore donné à cette session.
    choice: Option<Option<bool>>,
    profile: String,
    /// Le dernier `set` : le même ne redessine rien.
    applied: Option<(Option<bool>, String, u8, bool)>,
    /// Les profils où cet appareil n'a pas suivi, gardés par l'app d'une session à l'autre.
    cuts: BTreeSet<String>,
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
    memory: OnceLock<Box<dyn Fn(Vec<String>) + Send + Sync>>,
}

impl Default for Enlarge {
    fn default() -> Self {
        let mut rule = Upscale::new();
        rule.set(false, upscale::DEFAULT_SHARPNESS);
        Self { kept: Mutex::new(Kept { rule, choice: None, profile: String::new(), applied: None, cuts: BTreeSet::new(), screen: 0 }), on: AtomicBool::new(false), turn: AtomicU64::new(0), started: Instant::now(), cut: OnceLock::new(), memory: OnceLock::new() }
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
    /// profil n'efface pas une coupure. Un profil où cet appareil n'a pas suivi
    /// (`remember`) reste coupé. `battery` : l'appareil est sur batterie. Le même
    /// réglage redonné ne fait rien.
    pub fn set(&self, choice: Option<bool>, profile: &str, sharpness: u8, battery: bool) {
        let on = chosen(choice, profile, battery);
        let mut k = self.kept();
        if k.applied.as_ref() == Some(&(choice, profile.to_string(), sharpness, on)) {
            return;
        }
        k.applied = Some((choice, profile.to_string(), sharpness, on));
        let lit = choice == Some(true) && k.choice.is_some_and(|c| c != Some(true));
        k.choice = Some(choice);
        k.profile = profile.to_string();
        k.rule.set(on, sharpness);
        if lit {
            self.forgive(k);
        } else if k.cuts.contains(profile) {
            k.rule.cut();
        }
        self.on.store(on, Ordering::Relaxed);
        self.turn.fetch_add(1, Ordering::Relaxed);
    }

    /// Coupé tout seul, puis rallumé : le réglage, lui, n'avait pas changé.
    pub fn again(&self) {
        self.forgive(self.kept());
        self.turn.fetch_add(1, Ordering::Relaxed);
    }

    /// La personne redonne sa chance à l'agrandissement, dans ce profil.
    fn forgive(&self, mut k: MutexGuard<'_, Kept>) {
        k.rule.retry();
        let profile = k.profile.clone();
        if k.cuts.remove(&profile) {
            self.tell_memory(k);
        }
    }

    fn tell_memory(&self, k: MutexGuard<'_, Kept>) {
        let cuts = k.cuts.iter().cloned().collect();
        // Rendu avant d'appeler l'app, qui peut reposer ses réglages.
        drop(k);
        if let Some(f) = self.memory.get() {
            f(cuts);
        }
    }

    /// Les profils où cet appareil n'a pas suivi, lus par l'app avant le premier
    /// `set`, et qui les garde quand ils changent : sans cela, les mêmes secondes
    /// lentes reviendraient à chaque session.
    pub fn remember(&self, cuts: impl IntoIterator<Item = String>, changed: impl Fn(Vec<String>) + Send + Sync + 'static) {
        self.kept().cuts = cuts.into_iter().collect();
        let _ = self.memory.set(Box::new(changed));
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
        self.drawn_at(self.started.elapsed().as_secs_f64(), ms);
    }

    fn drawn_at(&self, now: f64, ms: f64) {
        let mut k = self.kept();
        let before = k.rule.is_cut();
        let told = k.rule.drawn(now, ms);
        if k.rule.is_cut() && !before {
            let profile = k.profile.clone();
            k.cuts.insert(profile);
            self.tell_memory(k);
        } else {
            drop(k);
        }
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
            assert_eq!(chosen(None, profile, false), on, "{profile}");
            assert!(chosen(Some(true), profile, false) && !chosen(Some(false), profile, false));
            e.set(None, profile, 40, false);
            assert_eq!(e.picture(1, true, HD, UHD) != Draw::Plain, on, "{profile}");
        }
    }

    #[test]
    fn chaque_changement_redessine() {
        let e = Enlarge::default();
        let before = e.turn();
        e.set(Some(true), "jeu", 40, false);
        assert!(e.turn() != before);
        assert_eq!(e.picture(1, true, HD, UHD), Draw::Sharp(0.4));
        e.set(Some(true), "jeu", 80, false);
        assert_eq!(e.picture(1, true, HD, UHD), Draw::Sharp(0.8));
        e.picture(2, false, UHD, UHD);
        assert_eq!(e.view(Lang::Fr, false), Some(View { help: "De 1920 × 1080 aux 3840 × 2160 de cet écran.".into(), cut: false }));
    }

    #[test]
    fn une_coupure_tient_jusqu_a_un_geste_de_la_personne() {
        let e = Enlarge::default();
        e.set(None, "bureau", 40, false);
        e.picture(1, true, HD, UHD);
        cut(&e);
        assert!(e.view(Lang::Fr, false).unwrap().cut);
        for profile in ["jeu", "max", "bureau"] {
            e.set(None, profile, 40, false);
        }
        assert_eq!(e.picture(1, true, HD, UHD), Draw::Plain, "le profil n'y change rien");
        e.set(Some(true), "bureau", 40, false);
        assert!(matches!(e.picture(1, true, HD, UHD), Draw::Sharp(_)), "la personne le rallume");
        cut(&e);
        e.set(Some(true), "bureau", 60, false);
        assert_eq!(e.picture(1, true, HD, UHD), Draw::Plain, "un autre réglage ne le rallume pas");
        e.again();
        assert!(matches!(e.picture(1, true, HD, UHD), Draw::Sharp(_)));
    }

    #[test]
    fn sur_batterie_eteint_sauf_choix() {
        let e = Enlarge::default();
        for (choice, battery, on) in [(None, true, false), (None, false, true), (Some(true), true, true), (Some(false), false, false)] {
            e.set(choice, "bureau", 40, battery);
            assert_eq!(e.picture(1, true, HD, UHD) != Draw::Plain, on, "{choice:?} {battery}");
        }
    }

    /// Une coupure se retient pour le profil où elle est arrivée, et s'oublie quand la personne rallume.
    #[test]
    fn une_coupure_se_retient_d_une_session_a_l_autre() {
        use std::sync::Arc;
        let kept: Arc<Mutex<Vec<String>>> = Arc::default();
        let session = |choice| {
            let (e, k) = (Enlarge::default(), kept.clone());
            let cuts = kept.lock().unwrap().clone();
            e.remember(cuts, move |c| *k.lock().unwrap() = c);
            e.set(choice, "max", 40, false);
            e.picture(1, true, HD, UHD);
            e
        };
        let e = session(None);
        for i in 0..400 {
            e.drawn_at(f64::from(i) / 60.0, 14.0);
        }
        assert_eq!(*kept.lock().unwrap(), ["max"]);
        for choice in [None, Some(true)] {
            let e = session(choice);
            assert_eq!(e.picture(1, true, HD, UHD), Draw::Plain, "{choice:?} : coupé d'emblée");
            assert!(e.view(Lang::Fr, false).unwrap().cut);
        }
        let e = session(None);
        e.set(None, "bureau", 40, false);
        e.again();
        e.set(None, "bureau", 40, false);
        assert!(matches!(e.picture(1, true, HD, UHD), Draw::Sharp(_)), "un autre profil a sa chance");
        assert_eq!(*kept.lock().unwrap(), ["max"]);
        let e = session(None);
        e.set(Some(true), "max", 40, false);
        assert!(matches!(e.picture(1, true, HD, UHD), Draw::Sharp(_)), "la personne le rallume");
        assert!(kept.lock().unwrap().is_empty());
    }

    #[test]
    fn une_carte_qui_ne_sait_pas_ne_le_propose_pas() {
        let e = Enlarge::default();
        e.set(Some(true), "bureau", 40, false);
        e.unavailable("essai");
        assert_eq!((e.picture(1, true, HD, UHD), e.view(Lang::Fr, false)), (Draw::Plain, None));
    }
}
