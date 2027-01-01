//! Agrandir l'image à la taille de l'écran (docs/agrandissement.md) : ce
//! qu'une session en sait, tous ses écrans compris. La règle est dans
//! [`crate::upscale`] ; ici, son horloge, ce que la personne a choisi et qui
//! prévenir quand elle se coupe. Pour les apps Windows et Linux, dont le dessin
//! suit chacune à sa façon ; les apps Apple passent par leur pont.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Instant;

use crate::follow::Size;
use crate::i18n::Lang;
use crate::profile::Profile;
use crate::upscale::{self, Draw, State, Upscale};
use kybernow_rules::upscale::Held;

/// Allumé pour cet ordinateur ? `profile` : le nom gardé avec ses réglages. Dans
/// ces apps, une retouche garde le nom du profil dont elle part : il n'y a pas
/// d'autre base. `slow` : [`Cuts::has`] pour ce profil.
pub fn chosen(choice: Option<bool>, profile: &str, battery: bool, slow: bool) -> bool {
    upscale::on(choice, Profile::parse(profile), None, battery, slow)
}

/// Pourquoi il est éteint sans que la personne l'ait choisi, pour les réglages.
pub fn held(choice: Option<bool>, profile: &str, battery: bool, slow: bool, lang: Lang) -> Option<HeldView> {
    let h = kybernow_rules::upscale::held(choice, Profile::parse(profile).map(Profile::key), battery, slow)?;
    Some(HeldView { help: upscale::held_text(lang, h), cut: h == Held::Slow })
}

/// Un texte pour les réglages ; `cut` : il s'est coupé tout seul.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct HeldView {
    pub help: String,
    pub cut: bool,
}

/// Les profils où cet appareil n'a pas suivi, sans que la personne ait rien
/// choisi : sans cela, les mêmes secondes lentes reviendraient à chaque session.
/// Une seule liste pour toute l'app, sessions et réglages.
pub struct Cuts {
    kept: Mutex<BTreeSet<String>>,
    save: Box<dyn Fn(Vec<String>) + Send + Sync>,
}

impl Cuts {
    /// `save` garde la liste à chaque changement, dans l'ordre.
    pub fn new(kept: impl IntoIterator<Item = String>, save: impl Fn(Vec<String>) + Send + Sync + 'static) -> Self {
        Self { kept: Mutex::new(kept.into_iter().collect()), save: Box::new(save) }
    }

    pub fn has(&self, profile: &str) -> bool {
        self.change(|k| (k.contains(profile), false))
    }

    /// La personne allume l'agrandissement, session ouverte ou non.
    pub fn forgive(&self, profile: &str) {
        self.change(|k| ((), k.remove(profile)));
    }

    fn add(&self, profile: &str) {
        self.change(|k| ((), k.insert(profile.to_string())));
    }

    fn change<T>(&self, f: impl FnOnce(&mut BTreeSet<String>) -> (T, bool)) -> T {
        let mut k = self.kept.lock().unwrap_or_else(|e| e.into_inner());
        let (out, changed) = f(&mut k);
        if changed {
            (self.save)(k.iter().cloned().collect());
        }
        out
    }
}

/// Ce que le panneau Image montre de l'agrandissement.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct View {
    pub help: String,
    /// Il s'est coupé tout seul.
    pub cut: bool,
    /// Allumé maintenant : le choix, sinon la valeur d'office, batterie et
    /// coupure comprises.
    pub on: bool,
}

struct Kept {
    rule: Upscale,
    /// Ce que la personne a choisi ; `None` : pas encore donné à cette session.
    choice: Option<Option<bool>>,
    profile: String,
    /// Le dernier `set` : le même ne redessine rien.
    applied: Option<(Option<bool>, String, u8, bool)>,
    battery: bool,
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
    cuts: OnceLock<Arc<Cuts>>,
}

impl Default for Enlarge {
    fn default() -> Self {
        let mut rule = Upscale::new();
        rule.set(false, upscale::DEFAULT_SHARPNESS);
        Self { kept: Mutex::new(Kept { rule, choice: None, profile: String::new(), applied: None, battery: false, screen: 0 }), on: AtomicBool::new(false), turn: AtomicU64::new(0), started: Instant::now(), cut: OnceLock::new(), cuts: OnceLock::new() }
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
    /// Un choix de la personne gagne toujours ; l'allumer redonne sa chance à
    /// l'agrandissement. Sans choix, un profil où cet appareil n'a pas suivi
    /// ([`Cuts`]) reste éteint, et un changement de profil n'efface pas une
    /// coupure de cette session. `battery` : l'appareil est sur batterie. Le même
    /// réglage redonné ne fait rien.
    pub fn set(&self, choice: Option<bool>, profile: &str, sharpness: u8, battery: bool) {
        let mut k = self.kept();
        let lit = choice == Some(true) && k.choice.is_some_and(|c| c != Some(true));
        if lit {
            self.forgive(profile);
        }
        let on = chosen(choice, profile, battery, self.slow(profile));
        k.battery = battery;
        if k.applied.as_ref() == Some(&(choice, profile.to_string(), sharpness, on)) {
            return;
        }
        k.applied = Some((choice, profile.to_string(), sharpness, on));
        k.choice = Some(choice);
        k.profile = profile.to_string();
        k.rule.set(on, sharpness);
        if lit {
            k.rule.retry();
        }
        self.on.store(on, Ordering::Relaxed);
        self.turn.fetch_add(1, Ordering::Relaxed);
    }

    /// Coupé tout seul, puis rallumé : le réglage, lui, n'avait pas changé.
    pub fn again(&self) {
        let mut k = self.kept();
        k.rule.retry();
        self.forgive(&k.profile);
        self.turn.fetch_add(1, Ordering::Relaxed);
    }

    fn slow(&self, profile: &str) -> bool {
        self.cuts.get().is_some_and(|c| c.has(profile))
    }

    fn forgive(&self, profile: &str) {
        if let Some(c) = self.cuts.get() {
            c.forgive(profile);
        }
    }

    /// Où retenir une coupure d'une session à l'autre ; à donner avant le premier
    /// `set`. Sans cela, rien ne se retient.
    pub fn remember(&self, cuts: Arc<Cuts>) {
        let _ = self.cuts.set(cuts);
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
        // Un choix de la personne garde sa chance à chaque session, et la batterie ralentit la carte : rien à retenir.
        if k.rule.is_cut() && !before && k.choice == Some(None) && !k.battery {
            if let Some(c) = self.cuts.get() {
                c.add(&k.profile);
            }
        }
        drop(k);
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
        let help = state.text(lang, window)?;
        let choice = k.choice.flatten();
        let (slow, tired) = (self.slow(&k.profile), matches!(state, State::TooSlow { .. }));
        Some(match held(choice, &k.profile, k.battery, slow, lang) {
            Some(h) => View { help: h.help, cut: h.cut, on: false },
            None => View { help, cut: tired, on: chosen(choice, &k.profile, k.battery, slow) && !tired },
        })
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
            assert_eq!(chosen(None, profile, false, false), on, "{profile}");
            assert!(chosen(Some(true), profile, false, false) && !chosen(Some(false), profile, false, false));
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
        assert_eq!(e.view(Lang::Fr, false), Some(View { help: "De 1920 × 1080 aux 3840 × 2160 de cet écran.".into(), cut: false, on: true }));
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

    /// Une coupure se retient tant que la personne n'a rien choisi ; un choix gagne toujours.
    #[test]
    fn une_coupure_se_retient_d_une_session_a_l_autre_sauf_choix() {
        let saved: Arc<Mutex<Vec<String>>> = Arc::default();
        let to = saved.clone();
        let cuts = Arc::new(Cuts::new([], move |c| *to.lock().unwrap() = c));
        let session = |choice, battery| {
            let e = Enlarge::default();
            e.remember(cuts.clone());
            e.set(choice, "max", 40, battery);
            e.picture(1, true, HD, UHD);
            e
        };
        let sharp = |e: &Enlarge| matches!(e.picture(1, true, HD, UHD), Draw::Sharp(_));
        let slow = |e: &Enlarge| (0..400).for_each(|i| e.drawn_at(f64::from(i) / 60.0, 14.0));
        let saved = || saved.lock().unwrap().clone();

        // Un choix allumé, ou la batterie : la session se coupe et le dit, rien ne se retient.
        for battery in [false, true] {
            let e = session(Some(true), battery);
            let told = Arc::new(AtomicU32::new(0));
            let t = told.clone();
            e.on_cut(move || drop(t.fetch_add(1, Ordering::Relaxed)));
            slow(&e);
            assert!(!sharp(&e) && e.view(Lang::Fr, false).unwrap().cut && saved().is_empty());
            assert_eq!(told.load(Ordering::Relaxed), 1);
        }

        let e = session(None, false);
        slow(&e);
        assert_eq!(saved(), ["max"]);
        // Déjà ouverte ou nouvelle, une session sans choix est éteinte et dit pourquoi.
        e.set(None, "max", 40, false);
        for e in [e, session(None, false)] {
            assert!(!sharp(&e));
            assert_eq!(e.view(Lang::Fr, false), Some(View { help: "Coupé tout seul\u{202f}: cet appareil n’allait pas assez vite.".into(), cut: true, on: false }));
        }
        assert_eq!(held(None, "max", false, true, Lang::En), Some(HeldView { help: "Turned itself off: this device was too slow.".into(), cut: true }));
        assert!(sharp(&session(Some(true), false)), "un autre ordinateur, allumé à la main");
        assert_eq!(saved(), ["max"]);
        let e = session(None, false);
        e.set(None, "bureau", 40, false);
        assert!(sharp(&e), "un autre profil a sa chance");

        // Allumé hors session : la coupure s'efface, et les sessions ouvertes suivent.
        let open = session(None, false);
        cuts.forgive("max");
        open.set(None, "max", 40, false);
        assert!(sharp(&open) && saved().is_empty());
        // Allumé en session.
        slow(&open);
        assert_eq!(saved(), ["max"]);
        open.set(None, "max", 40, false);
        open.set(Some(true), "max", 40, false);
        assert!(sharp(&open) && saved().is_empty());
    }

    #[test]
    fn sur_batterie_le_panneau_le_dit() {
        let e = Enlarge::default();
        e.set(None, "bureau", 40, true);
        assert_eq!(e.view(Lang::En, false), Some(View { help: "Off on battery. You can turn it on.".into(), cut: false, on: false }));
        e.set(None, "bureau", 40, false);
        assert!(e.view(Lang::En, false).unwrap().on);
        e.set(None, "jeu", 40, true);
        assert!(!e.view(Lang::En, false).unwrap().help.contains("battery"), "éteint par le profil");
    }

    #[test]
    fn une_carte_qui_ne_sait_pas_ne_le_propose_pas() {
        let e = Enlarge::default();
        e.set(Some(true), "bureau", 40, false);
        e.unavailable("essai");
        assert_eq!((e.picture(1, true, HD, UHD), e.view(Lang::Fr, false)), (Draw::Plain, None));
    }
}
