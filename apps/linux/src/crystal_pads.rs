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
    /// Ses réglages s'appliquent sans demander.
    apply: bool,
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
