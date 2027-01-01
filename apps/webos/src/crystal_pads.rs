//! Les manettes, le réglage du HDR à l'œil et le test du profil Auto dans les écrans de la 0.90 (façade de Linux :
//! `apps/linux/src/crystal_pads.rs`). Le test a la page des manettes, sauf quand on choisit Auto dans les réglages : il s'y
//! fait alors, et s'applique de lui-même. L'app garde le test (`App::auto`), l'écran le montre. Pendant une session, l'ancien
//! dessin : le décodeur a l'image.

use kybernow_ui::appli::{Pads, Ui};
use kybernow_ui::vues::manette;
use kybernow_ui::vues::manettes::{Model, Pad, Real, Sheet, Touch};

use crate::app::{Action, App, PadInfo, Screen, Target};
use crate::autotest::AutoPhase;
use crate::i18n::tr;
use crate::mires::{self, Step};

#[derive(Debug, Default)]
pub struct Seen {
    /// Le test montré, et s'il est fini.
    test: Option<(u32, bool)>,
    list: bool,
    /// Le réglage du HDR est ouvert ; la mire montrée.
    lights: bool,
    mire: Option<(Step, usize)>,
}

/// La page des manettes ou celle du test ont l'écran, hors session.
pub fn open(app: &App) -> bool {
    matches!(app.screen, Screen::Gamepads | Screen::AutoTest) && app.session.is_none()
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

/// Les mires de ce téléviseur, montrées en HDR par son décodeur sous l'interface.
fn real() -> Real {
    let levels = Step::ALL.map(|s| mires::values(s).into_iter().map(mires::nits_label).collect::<Vec<String>>());
    let mut r = Real {
        levels,
        // Le téléviseur doit écrêter à sa vraie luminosité, sans courbe à lui.
        hint: tr(
            "Pour un réglage juste : Optimiseur de jeu, et Mappage dynamique des tons sur HGIG (bouton Réglages de la Magic Remote › Image).",
            "For an accurate calibration: Game Optimizer, and Dynamic Tone Mapping set to HGIG (Magic Remote Settings button › Picture).",
        )
        .into(),
        ..Real::default()
    };
    r.start = places(&r, &mires::indices(&Default::default()));
    r
}
fn places(r: &Real, idx: &[usize; 4]) -> [u32; 4] {
    std::array::from_fn(|i| r.place(i + 1, idx[i]))
}

/// L'écran suit les manettes, le réglage du HDR et le test.
pub fn sync(ui: &mut Ui, app: &App, seen: &mut Seen) {
    if app.screen == Screen::Gamepads && app.session.is_none() {
        if !ui.on_pads() { ui.open_pads(Sheet::List, pads(app)) }
        seen.list = true;
    } else if std::mem::take(&mut seen.list) && app.auto.is_none() {
        ui.close_pads();
    }
    let mut lights = false;
    if let Some(b) = ui.pads() {
        b.calibrates = app.tv.hdr;
        b.pads = pads(app);
        let who = b.pads.iter().enumerate().filter(|p| p.1.is_some()).map(|p| p.0).collect::<Vec<_>>();
        if !who.contains(&b.on) { b.on = who.first().copied().unwrap_or(0) }
        lights = matches!(b.sheet, Sheet::Light(_));
        // Le réglage s'ouvre sur les valeurs gardées pour cet écran, sinon les automatiques.
        if lights && !seen.lights {
            let r = b.real.get_or_insert_with(real).clone();
            b.lights = places(&r, &mires::indices(&app.store.app.hdr_luminance.unwrap_or_default()));
        }
        let on = b.on;
        if let Some(p) = app.pads.iter().find(|p| p.slot == on) { ui.touched(touch(p)) }
    }
    seen.lights = lights;
    let Some(t) = &app.auto else {
        // Annulé ou fini ailleurs.
        if seen.test.take().is_some() && ui.pads().is_some_and(|b| matches!(b.sheet, Sheet::Auto { .. } | Sheet::Failed)) { ui.close_pads() }
        return;
    };
    let done = t.phase != AutoPhase::Running;
    let new = seen.test != Some((t.attempt, done));
    let began = seen.test.is_none_or(|s| s.0 != t.attempt);
    if !ui.tv_testing() {
        if began && !ui.on_pads() { ui.open_pads(Sheet::Auto { steps: t.steps.clone(), offer: None }, pads(app)) }
        if let Some(b) = ui.pads() { b.computer = t.name.clone() }
        match &t.phase {
            AutoPhase::Running => ui.auto_test(t.steps.clone(), None),
            AutoPhase::Done { choices, .. } if new => ui.auto_test(t.steps.clone(), Some(choices.clone())),
            AutoPhase::Failed(_) if new => ui.auto_failed(),
            _ => {}
        }
    }
    seen.test = Some((t.attempt, done));
}

/// Ce que l'app doit faire de l'écran : la mire à montrer, le test choisi dans les réglages à appliquer, ou pourquoi il n'a
/// pas fini.
pub fn put(ui: &mut Ui, app: &mut App, seen: &mut Seen) -> Vec<Action> {
    let mut acts = Vec::new();
    let mire = ui.pads().filter(|_| app.session.is_none()).and_then(|b| match (&b.sheet, &b.real) {
        (Sheet::Light(n @ 1..=4), Some(r)) => Some((Step::ALL[n - 1], r.level(*n, b.lights[n - 1]))),
        _ => None,
    });
    if seen.mire != mire {
        seen.mire = mire;
        acts.push(Action::Mire(mire));
    }
    let Some(t) = app.auto.as_ref().filter(|t| ui.tv_testing() && seen.test == Some((t.attempt, true))) else { return acts };
    match t.phase.clone() {
        AutoPhase::Done { .. } => {
            ui.test_done();
            acts.extend(app.activate(Target::AutoApply));
        }
        AutoPhase::Failed(e) => {
            ui.test_failed(e);
            acts.extend(app.activate(Target::AutoCancel));
        }
        AutoPhase::Running => {}
    }
    acts
}

/// Ce que demande la page des manettes.
pub fn obey(app: &mut App, p: &Pads) -> Vec<Action> {
    match p {
        Pads::Rumble(i) => vec![Action::Rumble { pad: *i, low: 0xC000, high: 0xC000, triggers: app.pads.iter().any(|p| p.slot == *i && p.trigger_rumble) }],
        Pads::Test => app.activate(Target::AutoRetry),
        Pads::CancelTest => app.activate(Target::AutoCancel),
        Pads::ApplyTest => app.activate(Target::AutoApply),
        Pads::Calibrated(None) => {
            app.store.app.hdr_luminance = None;
            vec![Action::Save]
        }
        // Les valeurs valent pour cet écran, à partir de la session suivante.
        Pads::Calibrated(Some(l)) => {
            let r = real();
            app.store.app.hdr_luminance = Some(mires::luminance(&std::array::from_fn(|i| r.level(i + 1, l[i]))));
            vec![Action::Save]
        }
        Pads::Closed => {
            // Retour pendant le test : il s'arrête.
            if app.auto.is_some() { return app.activate(Target::AutoCancel) }
            if app.screen == Screen::Gamepads { app.back() } else { Vec::new() }
        }
        // La mire suit le curseur (`put`), et l'essai d'une manette ne regarde que l'écran.
        Pads::Trial(_) | Pads::Light { .. } => Vec::new(),
    }
}

#[cfg(test)]
#[path = "crystal_pads_tests.rs"]
mod tests;
