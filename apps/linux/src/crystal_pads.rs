//! Les manettes et le test du profil Auto dans les écrans de la 0.90. Au bureau, le test est dans la page « Votre ordinateur » ;
//! à la télé et sur une console, il a la page des manettes, sauf quand on choisit Auto dans les réglages de la télé : il
//! s'applique alors de lui-même. L'app garde le test (`App::autotest`), l'écran le montre.

use kybernow_ui::appli::{Mode, Pads, Ui};
use kybernow_ui::vues::manette;
use kybernow_ui::vues::manettes::{Model, Pad, Sheet, Touch};

use crate::app::{Action, App, Layout, PadInfo, Screen, Section, Target};
use crate::autotest::{State, StepState};

#[derive(Debug, Default)]
pub struct Seen {
    /// Le test montré, et s'il est fini.
    test: Option<(u32, bool)>,
    /// Il a été demandé depuis l'accueil : on y revient.
    from_home: bool,
    list: bool,
}

/// La page des manettes a l'écran, hors session.
pub fn open(app: &App) -> bool {
    app.screen == Screen::Gamepads
}

/// Les boutons, dans l'ordre de SDL.
const BUTTONS: [(u32, &str); 16] = [(0, "croix"), (1, "rond"), (2, "carre"), (3, "tri"), (4, "create"), (5, "ps"), (6, "options"), (7, "l3"), (8, "r3"), (9, "l1"), (10, "r1"), (11, "du"), (12, "dd"), (13, "dl"), (14, "dr"), (20, "pave")];

fn touch(p: &PadInfo) -> Touch {
    let v = |i: usize| (p.axes[i] as f32 / 32767.0).clamp(-1.0, 1.0);
    Touch { held: BUTTONS.iter().filter(|b| p.buttons & 1 << b.0 != 0).map(|b| b.1).collect(), sticks: [v(0), v(1), v(2), v(3)], l2: v(4).max(0.0), r2: v(5).max(0.0) }
}

/// Les quatre places.
pub fn pads(app: &App) -> Vec<Option<Pad>> {
    (0..4)
        .map(|i| {
            app.pads.iter().find(|p| p.slot == i).map(|p| Pad {
                name: p.name.clone(),
                model: if manette::Pad::of(&p.name, 0) == manette::Pad::Ps { Model::Ps } else { Model::Xbox },
                rumble: p.rumble,
                // SDL ne donne pas la charge en pour cent : ce qu'il en dit, en mots.
                said: Some(p.battery.clone().unwrap_or_default()),
                ..Pad::default()
            })
        })
        .collect()
}

/// Le test est dans la page de l'ordinateur : au bureau, et à la télé quand Auto vient d'y être choisi.
fn in_page(ui: &Ui, app: &App) -> bool {
    app.layout == Layout::Desktop || ui.tv_testing()
}

/// L'écran suit les manettes et le test.
pub fn sync(ui: &mut Ui, app: &App, seen: &mut Seen) {
    if open(app) && app.session().is_none() {
        if !ui.on_pads() { ui.open_pads(Sheet::List, pads(app)) }
        seen.list = true;
    } else if std::mem::take(&mut seen.list) && app.autotest.is_none() {
        ui.close_pads();
    }
    if let Some(b) = ui.pads() {
        b.pads = pads(app);
        b.stick.here = "thisComputer";
        let who = b.pads.iter().enumerate().filter(|p| p.1.is_some()).map(|p| p.0).collect::<Vec<_>>();
        if !who.contains(&b.on) { b.on = who.first().copied().unwrap_or(0) }
        let on = b.on;
        if let Some(p) = app.pads.iter().find(|p| p.slot == on) { ui.touched(touch(p)) }
    }
    let Some(t) = &app.autotest else {
        // Annulé ou fini ailleurs.
        if seen.test.take().is_some() {
            if ui.testing() { ui.close_test() }
            if ui.pads().is_some_and(|b| matches!(b.sheet, Sheet::Auto { .. } | Sheet::Failed)) { ui.close_pads() }
        }
        return;
    };
    let done = !matches!(t.state, State::Running(_));
    let new = seen.test != Some((t.attempt, done));
    let began = seen.test.is_none_or(|s| s.0 != t.attempt);
    if !in_page(ui, app) {
        if began && !ui.on_pads() { ui.open_pads(Sheet::Auto { steps: crate::autotest::waiting_steps(), offer: None }, pads(app)) }
        match &t.state {
            State::Running(steps) => ui.auto_test(steps.clone(), None),
            State::Done { choices, .. } if new => { let steps = ui.pads().map(|b| match &b.sheet { Sheet::Auto { steps, .. } => steps.clone(), _ => Vec::new() }).unwrap_or_default(); ui.auto_test(steps, Some(choices.clone())) }
            State::Failed(_) if new => ui.auto_failed(),
            _ => {}
        }
        seen.test = Some((t.attempt, done));
        return;
    }
    // Sa page n'est pas encore là : `put` l'ouvre.
    if app.screen != Screen::Settings || ui.mode != Mode::Settings { return }
    if began && !ui.tv_testing() && !ui.testing() { ui.show_test() }
    match &t.state {
        State::Running(steps) => {
            let at = steps.iter().position(|s| matches!(s.state, StepState::Running | StepState::Waiting)).unwrap_or(4);
            ui.test_step(at, steps.iter().map(|s| match &s.state { StepState::Done(m) | StepState::Skipped(m) => m.clone(), _ => String::new() }).collect());
        }
        State::Done { choices, .. } if new => ui.test_offer(choices.iter().map(|c| (c.title.clone(), c.value.clone(), c.reason.clone())).collect()),
        _ => {}
    }
    seen.test = Some((t.attempt, done));
}

/// Ce que l'app doit faire de l'écran : ouvrir la page du test, l'appliquer, ou dire pourquoi il n'a pas fini.
pub fn put(ui: &mut Ui, app: &mut App, seen: &mut Seen) -> Vec<Action> {
    let Some(t) = &app.autotest else {
        if std::mem::take(&mut seen.from_home) && app.screen == Screen::Settings { app.go(Screen::Home) }
        return Vec::new();
    };
    if app.layout == Layout::Desktop && app.screen != Screen::Settings {
        let host = t.host.clone();
        seen.from_home = true;
        crate::crystal_settings::select(app, &host);
        app.open_host_section(Section::Picture, Screen::Home);
        return Vec::new();
    }
    if !in_page(ui, app) || seen.test != Some((t.attempt, true)) { return Vec::new() }
    match &t.state {
        State::Done { .. } if ui.tv_testing() => {
            ui.test_done();
            app.activate(Target::AutoApply)
        }
        State::Failed(e) => {
            let e = e.clone();
            ui.test_failed(e.clone());
            // La page se referme avec lui : la phrase reste à l'accueil.
            if seen.from_home { app.toast(e) }
            app.activate(Target::AutoCancel)
        }
        _ => Vec::new(),
    }
}

/// Ce que demande la page des manettes.
pub fn obey(app: &mut App, p: Pads) -> Vec<Action> {
    match p {
        Pads::Rumble(i) => vec![Action::Rumble { pad: i, low: 0xC000, high: 0xC000, triggers: false }],
        Pads::Test => app.activate(Target::AutoRetry),
        Pads::CancelTest => app.activate(Target::AutoCancel),
        Pads::ApplyTest => app.activate(Target::AutoApply),
        Pads::Closed => {
            // Retour pendant le test : il s'arrête.
            if app.autotest.is_some() { return app.activate(Target::AutoCancel) }
            if app.screen == Screen::Gamepads { app.back() } else { Vec::new() }
        }
        // Cette app ne règle pas le HDR à l'œil : l'écran donne ses lumières.
        Pads::Trial(_) | Pads::Light { .. } | Pads::Calibrated(_) => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::autotest::{Choice, Step};
    use crate::crystal::tests::Test;
    use kybernow_ui::appli::{Event, Key};

    fn steps(at: usize) -> Vec<Step> {
        crate::autotest::waiting_steps().into_iter().enumerate().map(|(i, s)| Step { state: if i < at { StepState::Done("940 Mbit/s".into()) } else if i == at { StepState::Running } else { StepState::Waiting }, ..s }).collect()
    }
    fn found() -> (Vec<Choice>, serde_json::Value, Option<u32>) {
        let r = serde_json::json!({ "at": 1_700_000_000, "network": "Ethernet", "codec": "hevc", "yuv444": true, "width": 1280, "height": 800, "refresh": 60, "mbps": 150 });
        (vec![Choice { title: "Format vidéo".into(), value: "HEVC".into(), reason: "La carte le décode.".into() }], r, Some(290))
    }
    fn attempt(acts: &[Action]) -> u32 {
        acts.iter().find_map(|a| if let Action::AutoTest { attempt, .. } = a { Some(*attempt) } else { None }).unwrap_or_else(|| panic!("{acts:?}"))
    }
    fn back(t: &mut Test) -> Vec<Action> {
        t.c.ui.event(Event::Key { key: Key::Escape, ctrl: false, shift: false, repeat: false }, &mut t.win, t.now);
        t.run(400.0)
    }
    fn auto_from_home(t: &mut Test) -> u32 {
        let acts = t.app.activate(Target::Chip(crate::model::Profile::Auto));
        t.run(900.0);
        attempt(&acts)
    }

    /// Au bureau : la page de l'ordinateur s'ouvre avec le test, propose, applique, et ramène à l'accueil.
    #[test]
    fn auto_au_bureau_depuis_l_accueil() {
        let mut t = Test::new(Layout::Desktop);
        let n = auto_from_home(&mut t);
        assert!(t.app.screen == Screen::Settings && t.c.ui.testing() && t.has(".rg-test"), "{}", t.text());
        assert!(t.c.ui.block_area().is_some());
        t.app.autotest_progress(n, steps(2));
        t.run(700.0);
        assert!(t.text().contains("940 Mbit/s"), "{}", t.text());
        t.app.autotest_done(n, Ok(found()));
        t.run(1200.0);
        assert!(t.text().contains("La carte le décode."), "{}", t.text());
        assert_eq!(t.app.store.hosts[0].settings.profile, crate::model::Profile::Jeu, "rien ne change avant « Appliquer »");
        assert!(t.choose(".rg-test [data-a=applique]").contains(&Action::Save));
        t.run(900.0);
        let st = &t.app.store.hosts[0].settings;
        assert_eq!((st.profile, st.yuv444, st.encoder_max), (crate::model::Profile::Auto, true, Some(290)));
        assert!(t.app.screen == Screen::Home && t.c.ui.mode == Mode::Home && t.app.autotest.is_none());
    }

    #[test]
    fn un_test_annule_ou_rate() {
        let mut t = Test::new(Layout::Desktop);
        auto_from_home(&mut t);
        assert!(t.choose(".rg-test [data-a=annuletest]").contains(&Action::AutoTestCancel));
        t.run(900.0);
        assert!(t.app.autotest.is_none() && t.app.screen == Screen::Home);
        let n = auto_from_home(&mut t);
        t.app.autotest_done(n, Err("Le test n'a pas pu joindre A.".into()));
        t.run(900.0);
        assert!(t.app.autotest.is_none() && t.app.screen == Screen::Home && t.app.toast.as_ref().is_some_and(|x| x.0.contains("joindre")));
    }

    /// À la télé et sur une console, il a tout l'écran.
    #[test]
    fn auto_en_grand() {
        for l in [Layout::Tv, Layout::Handheld] {
            let mut t = Test::new(l);
            let n = auto_from_home(&mut t);
            assert!(t.c.ui.on_pads() && t.app.screen == Screen::Home, "{l:?}");
            t.app.autotest_progress(n, steps(1));
            t.run(300.0);
            t.app.autotest_done(n, Err("Injoignable.".into()));
            t.run(300.0);
            let acts = t.choose("[data-id=encoreauto]");
            let n = attempt(&acts);
            t.app.autotest_done(n, Ok(found()));
            t.run(600.0);
            assert!(t.text().contains("La carte le décode."), "{}", t.text());
            t.choose("[data-id=applique]");
            t.run(600.0);
            assert_eq!((t.app.store.hosts[0].settings.profile, t.c.ui.mode), (crate::model::Profile::Auto, Mode::Home), "{l:?}");
            // Retour pendant le test l'arrête.
            t.app.open_autotest("a");
            t.run(400.0);
            assert!(back(&mut t).contains(&Action::AutoTestCancel) && t.app.autotest.is_none() && t.c.ui.mode == Mode::Home);
        }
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
        let around = |t: &mut Test, main: &str| {
            for key in [Key::Down, Key::Down, Key::Right, Key::Right, Key::Up, Key::Up, Key::Left, Key::Left, Key::Down, Key::Left, Key::Up] {
                let acts = press(t, key);
                assert!(acts.is_empty() && t.c.ui.on_pads(), "{key:?} : {acts:?}");
                assert_eq!(t.win.cut_short(), None, "{key:?}, {main}");
                assert_eq!(t.app.store.selected.as_deref().unwrap_or("a"), "a", "l'accueil n'a pas changé d'ordinateur");
            }
        };
        for (l, os) in [(Layout::Tv, false), (Layout::Tv, true), (Layout::Handheld, false)] {
            for apply in [true, false] {
                let mut t = Test::new(l);
                if os { t.app.os = Some(crate::app::OsInfo::default()) }
                let mut second = t.app.store.hosts[0].clone();
                (second.id, second.name) = ("b".into(), "Autre".into());
                t.app.store.hosts.push(second);
                t.app.store.selected = Some("a".into());
                t.run(900.0);
                // Le profil Auto de l'accueil, à la télécommande.
                press(&mut t, Key::Down);
                while focus(&t) != "p3" { let from = focus(&t); press(&mut t, Key::Right); assert_ne!(focus(&t), from, "{l:?}") }
                let acts = press(&mut t, Key::Enter);
                let n = attempt(&acts);
                t.run(600.0);
                assert!(t.c.ui.on_pads(), "{l:?}");
                t.app.autotest_progress(n, steps(1));
                t.run(500.0);
                around(&mut t, "en cours");
                t.app.autotest_done(n, Err("Injoignable.".into()));
                t.run(600.0);
                assert_eq!(focus(&t), "encoreauto", "{l:?} : raté");
                around(&mut t, "encoreauto");
                while focus(&t) != "encoreauto" { let from = focus(&t); press(&mut t, Key::Left); assert_ne!(focus(&t), from) }
                let n = attempt(&press(&mut t, Key::Enter));
                t.app.autotest_done(n, Ok(found()));
                t.run(900.0);
                assert_eq!(focus(&t), "applique", "{l:?} : proposé");
                around(&mut t, "applique");
                while focus(&t) != "applique" { let from = focus(&t); press(&mut t, Key::Left); assert_ne!(focus(&t), from) }
                let acts = press(&mut t, if apply { Key::Enter } else { Key::Escape });
                assert!(!acts.iter().any(|a| matches!(a, Action::Connect { .. })), "{acts:?}");
                t.run(900.0);
                assert_eq!(t.app.store.hosts[0].settings.profile == crate::model::Profile::Auto, apply, "{l:?}");
                assert!(t.c.ui.mode == Mode::Home && !t.c.ui.on_pads());
                assert_eq!(focus(&t), "p3", "{l:?} : le foyer revient d'où l'on venait");
            }
        }
    }

    /// Choisi dans les réglages de la télé, Auto se teste dans la page et s'applique de lui-même.
    #[test]
    fn auto_dans_les_reglages_de_la_tele() {
        let mut t = Test::new(Layout::Tv);
        t.app.open_settings(false, Screen::Home);
        t.run(900.0);
        for id in ["image", "profil", "o3"] { t.c.ui.choose_tv(id) }
        let n = attempt(&t.run(300.0));
        assert!(t.c.ui.tv_testing() && !t.c.ui.on_pads());
        t.app.autotest_done(n, Ok(found()));
        t.run(600.0);
        assert!(!t.c.ui.tv_testing() && t.app.store.hosts[0].settings.profile == crate::model::Profile::Auto && t.app.screen == Screen::Settings);
    }

    /// Les manettes : la liste, vibrer, l'essai où les boutons ne pilotent plus rien, et le retour d'où l'on vient.
    #[test]
    fn essayer_une_manette() {
        for l in [Layout::Desktop, Layout::Handheld, Layout::Tv] {
            let mut t = Test::new(l);
            t.app.pads = vec![PadInfo { slot: 0, name: "DualSense".into(), rumble: true, trigger_rumble: true, buttons: 0, axes: [0; 6], battery: Some("batterie pleine".into()), motors: (0.0, 0.0) }];
            t.app.open_settings(true, Screen::Home);
            t.run(900.0);
            t.app.choose(crate::app::Setting::Pads, usize::MAX);
            t.run(600.0);
            assert!(t.c.ui.on_pads() && t.text().contains("batterie pleine"), "{l:?} {}", t.text());
            assert!(t.choose("[data-id=vibre]").iter().any(|a| matches!(a, Action::Rumble { pad: 0, .. })));
            t.choose("[data-id=essai]");
            assert!(t.c.ui.trying_pad());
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
            assert!(t.app.screen == Screen::Settings && !t.c.ui.on_pads() && t.c.ui.mode == Mode::Settings, "{l:?} {:?}", t.app.screen);
        }
    }
}
