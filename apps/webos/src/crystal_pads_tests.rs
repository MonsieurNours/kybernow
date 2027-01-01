//! Les manettes, le réglage du HDR à l'œil et le test Auto, à la télécommande.

use super::*;
use crate::autotest::{Choice, Step as TestStep, StepState};
use crate::crystal::tests::Test;
use crate::model::Profile;
use kybernow_ui::appli::{Event, Key, Mode};

fn steps(at: usize) -> Vec<TestStep> {
    crate::autotest::waiting_steps().into_iter().enumerate().map(|(i, s)| TestStep { state: if i < at { StepState::Done("93 Mbit/s".into()) } else if i == at { StepState::Running } else { StepState::Waiting }, ..s }).collect()
}
fn found() -> (serde_json::Value, Vec<Choice>) {
    let r = serde_json::json!({ "at": 1_700_000_000, "network": "Ethernet", "codec": "hevc", "yuv444": false, "width": 3840, "height": 2160, "refresh": 120, "mbps": 45, "reliable": false });
    (r, vec![Choice { title: "Format vidéo".into(), value: "HEVC".into(), reason: "La télé le décode.".into() }])
}
fn attempt(acts: &[Action]) -> u32 {
    acts.iter().find_map(|a| if let Action::AutoTest { attempt, .. } = a { Some(*attempt) } else { None }).unwrap_or_else(|| panic!("{acts:?}"))
}
fn key(t: &mut Test, k: Key) -> Vec<Action> {
    t.c.ui.event(Event::Key { key: k, ctrl: false, shift: false, repeat: false }, &mut t.win, t.now);
    t.run(400.0)
}
fn back(t: &mut Test) -> Vec<Action> {
    key(t, Key::Escape)
}
fn profile(t: &Test) -> Profile {
    t.app.store.hosts[0].settings.profile
}

/// De l'accueil : le test a tout l'écran, propose, applique, et l'on y revient.
#[test]
fn auto_en_grand() {
    let mut t = Test::new();
    let n = attempt(&t.app.activate(Target::Chip(Profile::Auto)));
    t.run(900.0);
    assert!(t.c.ui.on_pads() && crate::crystal::owns(&t.app));
    t.app.auto_progress(n, steps(2));
    t.run(300.0);
    assert!(t.text().contains("93 Mbit/s"), "{}", t.text());
    t.app.auto_finished(n, Err("Injoignable.".into()));
    t.run(300.0);
    let n = attempt(&t.choose("[data-id=encoreauto]"));
    t.app.auto_finished(n, Ok(found()));
    t.run(600.0);
    assert!(t.text().contains("La télé le décode.") && profile(&t) == Profile::Jeu, "rien ne change avant « Appliquer » : {}", t.text());
    assert!(t.choose("[data-id=applique]").contains(&Action::Save));
    t.run(600.0);
    assert_eq!((profile(&t), t.c.ui.mode, t.app.screen), (Profile::Auto, Mode::Home, Screen::Home));
    // Retour pendant le test l'arrête, et le profil d'avant reste.
    t.app.open_auto_test("a");
    t.run(400.0);
    assert!(back(&mut t).contains(&Action::AutoCancel) && t.app.auto.is_none());
    t.run(400.0);
    assert_eq!((t.c.ui.mode, t.app.screen), (Mode::Home, Screen::Home));
}

/// Choisi dans les réglages, Auto se teste dans la page et s'applique de lui-même.
#[test]
fn auto_dans_les_reglages() {
    let mut t = Test::new();
    t.app.open_settings(false, Screen::Home);
    t.run(900.0);
    for id in ["image", "profil", "o3"] { t.c.ui.choose_tv(id) }
    let n = attempt(&t.run(300.0));
    assert!(t.c.ui.tv_testing() && !t.c.ui.on_pads() && crate::crystal::owns(&t.app));
    t.app.auto_finished(n, Ok(found()));
    assert!(t.run(600.0).contains(&Action::Save));
    assert!(!t.c.ui.tv_testing() && profile(&t) == Profile::Auto && t.app.screen == Screen::Settings && t.c.ui.mode == Mode::Settings);
    // « Refaire le test », puis Retour : il s'arrête, et la page est toujours là.
    t.c.ui.choose_tv("retest");
    attempt(&t.run(400.0));
    assert!(t.c.ui.on_pads());
    assert!(back(&mut t).contains(&Action::AutoCancel));
    t.run(300.0);
    assert!(t.app.screen == Screen::Settings && t.c.ui.mode == Mode::Settings && !t.c.ui.on_pads());
}

/// Les manettes : la liste, vibrer, l'essai où les boutons ne pilotent plus rien, et le retour d'où l'on vient.
#[test]
fn essayer_une_manette() {
    let mut t = Test::new();
    t.app.pads = vec![PadInfo { slot: 0, name: "DualSense".into(), rumble: true, trigger_rumble: true, battery: Some("batterie pleine".into()), ..Default::default() }];
    t.app.open_settings(true, Screen::Home);
    t.run(900.0);
    for id in ["appareil", "manettes"] { t.c.ui.choose_tv(id) }
    t.run(600.0);
    assert!(t.c.ui.on_pads() && t.app.screen == Screen::Gamepads && t.text().contains("batterie pleine"), "{}", t.text());
    assert!(t.choose("[data-id=vibre]").contains(&Action::Rumble { pad: 0, low: 0xC000, high: 0xC000, triggers: true }));
    t.choose("[data-id=essai]");
    t.app.pads[0].buttons = 1 << 9 | 1 << 1;
    t.run(200.0);
    assert_eq!(t.c.ui.pads().unwrap().tried, ["rond", "l1"]);
    t.c.nav(&mut t.app, crate::app::Nav::Back, &mut t.win, t.now);
    assert!(t.c.ui.trying_pad(), "B s'essaie, sans quitter");
    // Tenu une seconde, il finit l'essai.
    t.run(1100.0);
    assert!(!t.c.ui.trying_pad() && t.c.ui.on_pads());
    t.app.pads[0].buttons = 0;
    back(&mut t);
    assert!(t.app.screen == Screen::Settings && !t.c.ui.on_pads() && t.c.ui.mode == Mode::Settings);
}

/// Le HDR à l'œil : la mire du décodeur suit le curseur, palier par palier, sous une interface qui la laisse voir ; à la fin,
/// les valeurs sont gardées et la dalle revient.
#[test]
fn regler_le_hdr_a_l_oeil() {
    let mire = |acts: &[Action]| acts.iter().rev().find_map(|a| if let Action::Mire(m) = a { Some(*m) } else { None });
    let mut t = Test::new();
    t.app.tv.hdr = true;
    t.app.open_settings(true, Screen::Home);
    t.run(900.0);
    for id in ["appareil", "hdrcal"] { t.c.ui.choose_tv(id) }
    let acts = t.run(400.0);
    let first = mires::indices(&Default::default());
    assert_eq!(mire(&acts), Some(Some((Step::Peak, first[0]))));
    assert!(t.c.ui.sees_through() && !t.has(".g-hm") && t.text().contains("HGIG") && t.text().contains("000 nits"), "{}", t.text());
    t.c.ui.event(Event::Choose("[data-id=lumiere]".into()), &mut t.win, t.now);
    let n = t.win.find("[data-id=lumiere]");
    t.win.set_focus(n, true);
    assert_eq!(mire(&key(&mut t, Key::Right)), Some(Some((Step::Peak, first[0] + 1))), "un cran, un palier");
    assert_eq!(mire(&key(&mut t, Key::Left)), Some(Some((Step::Peak, first[0]))));
    key(&mut t, Key::Right);
    for s in [Step::Full, Step::Black, Step::White] {
        let acts = t.choose("[data-id=suivant]");
        assert!(matches!(mire(&acts), Some(Some((x, _))) if x == s), "{s:?} : {acts:?}");
        t.run(300.0);
    }
    let acts = t.choose("[data-id=suivant]");
    assert!(mire(&acts) == Some(None) && acts.contains(&Action::Save), "{acts:?}");
    let kept = t.app.store.app.hdr_luminance.unwrap();
    assert_eq!(kept.max, mires::values(Step::Peak)[first[0] + 1]);
    assert!(!t.c.ui.sees_through());
    // Revenir à l'automatique ramène aux réglages, sur la même ligne.
    assert!(t.choose("[data-id=autohdr]").contains(&Action::Save) && t.app.store.app.hdr_luminance.is_none());
    t.run(700.0);
    assert_eq!(t.win.dom.nodes.get(t.win.focused()).and_then(|n| n.attr("data-id")), Some("hdrcal"));
    assert!(t.app.screen == Screen::Settings && t.c.ui.mode == Mode::Settings && !t.c.ui.on_pads());
    // Quitté en route : plus de mire, rien de gardé.
    t.c.ui.choose_tv("hdrcal");
    assert!(matches!(mire(&t.run(300.0)), Some(Some(_))));
    assert_eq!(mire(&back(&mut t)), Some(None));
    assert!(t.app.store.app.hdr_luminance.is_none());
}

/// Le test Auto est devant : toutes les touches restent chez lui, l'accueil ne bouge pas et rien ne s'y lance. À chaque
/// page, le bouton principal a le foyer ; fermé, il revient d'où l'on venait.
#[test]
fn le_test_auto_garde_toutes_les_touches() {
    let focus = |t: &Test| t.win.dom.nodes.get(t.win.focused()).and_then(|n| n.attr("data-id")).unwrap_or("").to_string();
    let press = |t: &mut Test, key: Key| {
        t.c.ui.event(Event::Key { key, ctrl: false, shift: false, repeat: false }, &mut t.win, t.now);
        t.c.ui.event(Event::KeyUp(key), &mut t.win, t.now);
        // L'app peint chaque image : un mouvement part de la première.
        let mut acts = t.run(16.0);
        t.win.paint(t.now);
        acts.extend(t.run(500.0));
        t.win.paint(t.now);
        acts
    };
    let around = |t: &mut Test, main: &str| for key in [Key::Down, Key::Down, Key::Right, Key::Right, Key::Up, Key::Up, Key::Left, Key::Left, Key::Down, Key::Left, Key::Up] {
        let acts = press(t, key);
        assert!(acts.is_empty() && t.c.ui.on_pads(), "{key:?} : {acts:?}");
        assert_eq!(t.win.cut_short(), None, "{key:?}, {main}");
    };
    for apply in [true, false] {
        let mut t = Test::new();
        press(&mut t, Key::Down);
        while focus(&t) != "p3" { let from = focus(&t); press(&mut t, Key::Right); assert_ne!(focus(&t), from) }
        let n = attempt(&press(&mut t, Key::Enter));
        t.run(600.0);
        t.app.auto_progress(n, steps(2));
        t.run(500.0);
        around(&mut t, "en cours");
        t.app.auto_finished(n, Err("Injoignable.".into()));
        t.run(600.0);
        assert_eq!(focus(&t), "encoreauto");
        around(&mut t, "encoreauto");
        while focus(&t) != "encoreauto" { let from = focus(&t); press(&mut t, Key::Left); assert_ne!(focus(&t), from) }
        let n = attempt(&press(&mut t, Key::Enter));
        t.app.auto_finished(n, Ok(found()));
        t.run(900.0);
        assert_eq!(focus(&t), "applique");
        around(&mut t, "applique");
        while focus(&t) != "applique" { let from = focus(&t); press(&mut t, Key::Left); assert_ne!(focus(&t), from) }
        let acts = press(&mut t, if apply { Key::Enter } else { Key::Escape });
        assert!(!acts.iter().any(|a| matches!(a, Action::Connect { .. })), "{acts:?}");
        t.run(900.0);
        assert_eq!((profile(&t) == Profile::Auto, t.c.ui.mode, focus(&t).as_str()), (apply, Mode::Home, "p3"));
    }
}
