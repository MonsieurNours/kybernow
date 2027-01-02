//! Les consoles PlayStation de la 0.90 dans l'app (docs/link-ui.md, « Consoles PlayStation ») : ce qu'elle sait devient
//! [`Consoles`], ce que l'écran demande ([`ConsoleAsk`]) devient les mêmes étapes et les mêmes actions qu'avant.
//!
//! L'écran et l'app ont chacun leur étape (une feuille d'un côté, [`PsStep`] de l'autre), et tous deux peuvent en changer :
//! l'app quand Sony ou la console répond, l'écran quand on appuie. [`Seen`] retient la dernière étape commune : celui qui
//! s'en est écarté dit la suivante.

use kybernow_ui::appli::{ConsoleAsk, ConsoleAt, Mode, Order, Ui};
use kybernow_ui::vues::consoles::{Account, Console, Consoles, Device, Entry, Power, Sheet, Snag};
use kybernow_ui::vues::consoles_reglages::{BUTTONS, Prefs};

use crate::app::{Action, AddStep, App, Layout, Online, Phase, Screen, SessionId, SessionUi, Setting, Target};
use crate::i18n::tr;
use crate::model::PsConsole;
use crate::ps::{ACTIONS, CURVES, PsAction, PsLayout, PsState, PsStep, PsWhy, SELECTED};

const DEFINITIONS: [&str; 5] = ["auto", "p1080", "p720", "p540", "p360"];
const FORMATS: [&str; 3] = ["auto", "h264", "h265"];
/// Combien de temps vaut le code de « Recevoir ».
const RECEIVES: u64 = 300;

/// Ce que l'écran et l'app avaient en commun au dernier passage.
#[derive(Debug, Default)]
pub struct Seen {
    step: Option<PsStep>,
    /// La console choisie dans l'app.
    console: Option<String>,
    settings: bool,
    code: Option<(String, bool)>,
    got: Option<(usize, usize)>,
    /// La partie que l'on vient d'annuler : elle se ferme encore.
    cancelled: Option<SessionId>,
}

// MARK: Ce que l'app sait

fn power(app: &App, id: &str) -> Power {
    match app.ps_state(id) {
        PsState::Unknown => Power::Searching,
        PsState::Ready => Power::On,
        PsState::Standby => Power::Rest,
        PsState::Offline => Power::Offline,
        PsState::Away => Power::Away,
    }
}

fn prefs(app: &App, c: &PsConsole) -> Prefs {
    let (s, l) = (&c.settings, PsLayout::of(c));
    let at = |l: &[&str], v: &str| l.iter().position(|x| *x == v).unwrap_or(0);
    let near = |v: f32| (0..CURVES.len()).min_by(|a, b| (CURVES[*a] - v).abs().total_cmp(&(CURVES[*b] - v).abs())).unwrap_or(2);
    let (upscale, held) = app.ps_upscales(c);
    Prefs {
        definition: at(&DEFINITIONS, &s.resolution),
        rate: (s.fps == 30) as usize,
        bitrate: s.bitrate_kbps.unwrap_or(0) / 1000,
        format: at(&FORMATS, &s.codec),
        full: s.fullscreen,
        upscale,
        held,
        stretched: app.ps_stretched(c),
        sharp: s.sharpness as u32,
        screen: format!("{} × {}", app.machine.display.0, app.machine.display.1),
        keys: BUTTONS.iter().map(|b| l.inputs(b.id).into_iter().map(|i| app.ps_input_name(i)).collect()).collect(),
        mouse_stick: l.mouse_stick,
        sensitivity: l.sensitivity,
        response: near(l.curve),
        tilt: (l.deadzone * 100.0).round() as u32,
        invert: l.invert_y,
        rumble: s.rumble.min(100) as u32,
        triggers: s.triggers.min(100) as u32,
    }
}

/// Les consoles de l'app, puis celles du réseau pas encore associées ; les comptes ; les appareils qui attendent un envoi.
pub fn world(app: &App) -> Consoles {
    let account = |id: &str| app.store.ps_account(id).map(|a| Account { id: a.id.clone(), name: a.label(), consoles: app.store.consoles_of(&a.id) });
    let mut list: Vec<Console> = app
        .store
        .ps_consoles
        .iter()
        .map(|c| {
            let live = app.ps_live(&c.host_id);
            let accounts: Vec<Account> = c.pairings.iter().filter_map(|p| account(&p.account)).collect();
            let via = app.store.hosts.iter().filter(|h| c.stations.contains(&h.id));
            let via = via.clone().find(|h| app.live.get(&h.id).is_some_and(|l| l.online == Online::Away)).or(via.clone().next());
            Console {
                id: c.host_id.clone(),
                name: c.name.clone(),
                ps4: c.ps4(),
                power: power(app, &c.host_id),
                account: c.pairing().and_then(|p| accounts.iter().position(|a| a.id == p.account)).unwrap_or(0),
                accounts,
                game: live.running_app.filter(|g| !g.is_empty()),
                via: via.map_or_else(|| tr("Votre ordinateur", "Your computer").into(), |h| h.name.clone()),
                hdr: app.ps_hdr_ui(c).map(|h| h.lit()),
                prefs: prefs(app, c),
                said: app.ps.message.as_ref().filter(|m| m.0.eq_ignore_ascii_case(&c.host_id)).map(|m| m.1.clone()),
                ..Console::default()
            }
        })
        .collect();
    list.extend(app.new_ps_found().iter().map(|f| Console {
        id: f.host_id.clone(),
        name: f.name.clone(),
        ps4: f.model.eq_ignore_ascii_case("PS4"),
        power: match f.state { PsState::Standby => Power::Rest, PsState::Offline => Power::Offline, PsState::Away => Power::Away, _ => Power::On },
        ..Console::default()
    }));
    Consoles {
        list,
        accounts: app.store.ps_accounts.iter().filter_map(|a| account(&a.id)).collect(),
        devices: app.ps.add.devices.iter().map(|d| Device { id: d.addr.clone(), name: d.name.clone(), tv: matches!(d.platform.as_str(), "tvos" | "webos" | "androidtv" | "tv") }).collect(),
        browser: app.layout == Layout::Desktop,
        address: true,
        send: false,
    }
}

// MARK: D'accord avec l'app

fn step(app: &App) -> Option<PsStep> {
    match &app.add.step {
        AddStep::Ps(s) if app.screen == Screen::Add => Some(s.clone()),
        _ => None,
    }
}

/// Les réglages de la console, ouverts de l'accueil au bureau. Au salon et pendant une partie, ce sont ceux de l'app.
fn settings(app: &App) -> bool {
    app.screen == Screen::Settings && app.layout == Layout::Desktop && !app.settings_global && app.back_to == Screen::Home && app.selected_console().is_some()
}

/// L'app en est à une page des consoles que l'écran sait montrer.
pub fn open(app: &App) -> bool {
    app.sessions.is_empty() && (step(app).is_some() || settings(app))
}

/// Une partie qui n'a pas encore son image, qui finit, ou qui a échoué.
pub fn owns(s: &SessionUi) -> bool {
    crate::crystal::stage(s).is_some() || matches!(s.phase, Phase::Ending | Phase::Ended { error: Some(_) })
}

fn snag(w: PsWhy) -> Snag {
    match w { PsWhy::Unread => Snag::Unread, PsWhy::Code | PsWhy::Account => Snag::Code, PsWhy::Silent => Snag::Silent }
}

/// L'étape de l'app qui correspond à la feuille ouverte.
fn wanted(ui: &mut Ui) -> Option<PsStep> {
    let sheet = ui.console_sheet()?;
    let page = ui.console_page();
    let (id, account) = (page.console.clone(), page.account.clone());
    let console = (!id.is_empty()).then(|| id.clone());
    Some(match sheet {
        Sheet::Which => PsStep::WhichAccount { console: id },
        Sheet::SignIn => PsStep::Account { console },
        Sheet::Wait => PsStep::Paste { console },
        Sheet::ByHand => PsStep::ByHand { console },
        Sheet::Code | Sheet::Refused => PsStep::Code { console: id, account },
        Sheet::Rename => PsStep::Rename { account: page.entry.renamed.clone() },
        Sheet::SendCode => PsStep::Send { name: page.entry.device.clone(), addr: account },
        Sheet::Receive => PsStep::Receive,
        Sheet::Paired => return None,
        Sheet::List | Sheet::Remove | Sheet::Send | Sheet::Sent | Sheet::Received => PsStep::Tab,
    })
}

/// L'app a changé d'étape d'elle-même : la feuille qui la montre.
fn moved(ui: &mut Ui, app: &App, old: Option<PsStep>, new: Option<PsStep>) {
    let Some(new) = new else {
        // La console est associée : l'app est revenue à l'accueil.
        if let Some(PsStep::Code { console, account }) = &old && app.store.console(console).is_some_and(|c| c.pairings.iter().any(|p| p.account == *account)) {
            ui.paired(Ok(()));
        } else if !matches!(ui.console_sheet(), None | Some(Sheet::Paired)) {
            ui.close_consoles();
        }
        return;
    };
    if wanted(ui).as_ref() == Some(&new) { return }
    let of = match &new {
        PsStep::WhichAccount { console } | PsStep::Code { console, .. } => Some(console.clone()),
        PsStep::Account { console } | PsStep::Paste { console } | PsStep::ByHand { console } => Some(console.clone().unwrap_or_default()),
        _ => None,
    };
    if let Some(id) = of {
        // La page de la console qu'on associe est dessous.
        if ui.console_page().console != id && ui.consoles().list.iter().any(|c| c.id == id) { ui.show_console(&id) }
        ui.console_page().console = id;
    }
    let sheet = match new {
        PsStep::Tab => {
            if matches!(old, Some(PsStep::Send { .. })) && app.ps.add.done.is_some() { return ui.sent(Ok(())) }
            Sheet::List
        }
        PsStep::Code { account, .. } => {
            let name = app.store.ps_account(&account).map(|a| a.label()).unwrap_or_default();
            if matches!(ui.console_sheet(), Some(Sheet::Wait | Sheet::ByHand)) { return ui.signed_in(Ok((account, name))) }
            let page = ui.console_page();
            (page.account, page.entry) = (account, Entry { account: name, ..Entry::default() });
            Sheet::Code
        }
        PsStep::WhichAccount { .. } => Sheet::Which,
        PsStep::Account { .. } => {
            ui.console_page().entry = Entry::default();
            Sheet::SignIn
        }
        PsStep::Paste { .. } => Sheet::Wait,
        PsStep::ByHand { .. } => Sheet::ByHand,
        PsStep::Rename { account } => {
            let name = app.store.ps_account(&account).and_then(|a| a.name.clone()).unwrap_or_default();
            ui.console_page().entry = Entry { renamed: account, name, ..Entry::default() };
            Sheet::Rename
        }
        PsStep::Send { name, addr } => {
            let page = ui.console_page();
            (page.account, page.entry) = (addr, Entry { device: name, ..Entry::default() });
            Sheet::SendCode
        }
        PsStep::Receive => Sheet::Receive,
    };
    ui.open_consoles(sheet);
}

/// Une partie finie, annulée ou jamais commencée : la page de la console revient. `asked` : elle vient d'être demandée.
pub fn left(ui: &mut Ui, app: &App, asked: bool) {
    if !ui.console_page().playing || asked { return }
    match ui.mode {
        Mode::Connecting => ui.console_left(),
        Mode::Session => ui.console_over(app.ps.resting),
        _ => {}
    }
}

/// Une demande de l'écran n'est pas encore à l'app : ce qu'elle sait date d'avant.
fn waits(ui: &Ui) -> bool {
    ui.orders.iter().any(|o| matches!(o, Order::Console(_) | Order::Shown { .. } | Order::Cancel))
}

/// L'accueil, ou ce qui s'ouvre des consoles : la page choisie, sa feuille, ce qui vient d'arriver.
pub fn sync(ui: &mut Ui, app: &App, seen: &mut Seen) {
    if matches!(ui.mode, Mode::Connecting | Mode::Session) || waits(ui) { return }
    // La console choisie a sa page.
    let chosen = app.selected_console().map(|c| c.host_id.clone());
    let shown = (ui.mode == Mode::Console).then(|| ui.console_page().console.clone());
    match &chosen {
        Some(id) if ui.mode == Mode::Home || shown.is_some() && chosen != seen.console && shown.as_ref() != Some(id) => ui.show_console(id),
        None if shown.is_some() && seen.console.is_some() => ui.go_home(),
        _ => {}
    }
    seen.console = chosen;
    let now = step(app);
    if now != seen.step {
        let old = std::mem::replace(&mut seen.step, now.clone());
        moved(ui, app, old, now);
    }
    // Ce qui a échoué se dit une fois, là où on l'attend.
    if ui.console_page().entry.busy && let Some(w) = app.ps.add.why {
        match ui.console_sheet() {
            Some(Sheet::Code) => ui.paired(Err((w != PsWhy::Account).then(|| snag(w)))),
            Some(Sheet::SendCode) => ui.sent(Err(snag(w))),
            Some(Sheet::Wait | Sheet::ByHand | Sheet::SignIn) => ui.signed_in(Err(Snag::Unread)),
            _ => {}
        }
    }
    // Recevoir : le code de cet appareil, puis ce qui est arrivé.
    if ui.console_sheet() == Some(Sheet::Receive) {
        let a = &app.ps.add;
        let code = a.receive_code.clone().map(|c| (c, a.receive_expired));
        if code != seen.code {
            let left = RECEIVES.saturating_sub(a.started.elapsed().as_secs()) as f64 * 1000.0;
            if let Some((c, expired)) = code.clone() { ui.receiving((!expired).then_some((c, left))) }
            seen.code = code;
        }
        if a.got != seen.got && let Some((accounts, consoles)) = a.got {
            let ready = app.store.ps_consoles.iter().find(|c| matches!(app.ps_state(&c.host_id), PsState::Ready | PsState::Standby)).or(app.store.ps_consoles.first());
            ui.received(accounts, consoles, ready.filter(|_| consoles > 0).map(|c| (c.host_id.clone(), c.name.clone())));
        }
    } else {
        seen.code = None;
    }
    seen.got = app.ps.add.got;
    let set = settings(app);
    if set != seen.settings {
        seen.settings = set;
        if set {
            ui.close_consoles();
            ui.open_console_settings(if app.section == 1 { "commandes" } else { "image" });
        } else {
            ui.close_console_settings();
        }
    }
    if ui.listening().is_some() && app.ps.capture.is_none() {
        ui.heard(app.ps.moved.as_ref().map(|m| (m.0.clone(), m.1)));
    }
    if ui.console_searching() && app.selected_console().is_none_or(|c| app.ps_state(&c.host_id) != PsState::Unknown) { ui.searched() }
}

/// Une partie en route : ses étapes, son image, ou pourquoi elle n'a pas lieu.
pub fn follow(ui: &mut Ui, app: &App, s: &SessionUi, seen: &Seen) {
    if seen.cancelled == Some(s.id) || waits(ui) { return }
    let Some(id) = s.console.as_ref().map(|c| c.host_id.clone()) else { return };
    match &s.phase {
        Phase::Ended { error: Some(e) } if ui.console_page().playing => ui.console_failed(e.clone()),
        Phase::Ended { .. } => {}
        // Quitter se voit tout de suite, pendant que la partie se ferme.
        Phase::Ending => left(ui, app, false),
        Phase::Streaming if s.opened_at.is_some() => ui.first_image(),
        _ => if let Some(st) = crate::crystal::stage(s) {
            if ui.mode != Mode::Connecting || !ui.console_page().playing || ui.console_page().console != id { ui.joining_console(&id) }
            ui.stage(st);
        },
    }
}

/// L'app apprend ce que l'écran a changé : la console montrée, la feuille, les réglages. Une partie qui a échoué se range : sa
/// raison reste sur la page de la console.
pub fn put(ui: &mut Ui, app: &mut App, session: Option<SessionId>, seen: &mut Seen) -> Vec<Action> {
    if let Some(s) = session.and_then(|id| app.session_by(id)) {
        if let (Some(c), Phase::Ended { error: Some(e) }) = (&s.console, &s.phase) {
            let (id, said) = (s.id, (c.host_id.clone(), e.clone()));
            app.ps.message = Some(said);
            app.close_session(id);
            if app.sessions.is_empty() { app.go(Screen::Home) }
        }
        return Vec::new();
    }
    if matches!(ui.mode, Mode::Connecting | Mode::Session) { return Vec::new() }
    let mut acts = Vec::new();
    if ui.mode == Mode::Console {
        let id = ui.console_page().console.clone();
        if app.store.console(&id).is_some() && app.selected_console().map(|c| &c.host_id) != Some(&id) {
            choose(app, &id);
            seen.console = Some(id);
            acts.push(Action::Save);
        }
    }
    if step(app) == seen.step {
        let want = wanted(ui);
        if want != seen.step {
            match &want {
                Some(s) => {
                    app.ps_open_step(s.clone());
                    if app.typing_ps() { acts.push(Action::TextInput) }
                }
                None => app.go(Screen::Home),
            }
            seen.step = want;
        }
    }
    let set = ui.mode == Mode::Console && ui.console_page().at == ConsoleAt::Settings;
    // La console retirée emporte ses réglages.
    let kept = settings(app) || app.selected_console().is_none() && app.screen == Screen::Settings;
    if set != seen.settings && kept == seen.settings {
        seen.settings = set;
        if set { app.open_settings(false, Screen::Home) } else { app.go(Screen::Home) }
    }
    acts
}

// MARK: Ce que l'écran demande

fn choose(app: &mut App, id: &str) {
    if app.selected_console().is_none_or(|c| c.host_id != id) { app.store.selected = Some(format!("{SELECTED}{id}")) }
}

/// Les réglages tels que l'écran les a laissés.
fn set_prefs(app: &mut App, p: &Prefs) {
    let ps4 = app.selected_console().is_some_and(PsConsole::ps4);
    let turned = app.selected_console().is_some_and(|c| !app.ps_stretched(c) && prefs(app, c).upscale != p.upscale);
    if turned { app.ps_upscale(p.upscale) }
    app.ps_edit(|s| {
        s.resolution = DEFINITIONS[p.definition.min(4)].into();
        s.fps = if p.rate == 1 { 30 } else { 60 };
        s.bitrate_kbps = Some(p.bitrate * 1000).filter(|b| *b > 0);
        if !ps4 { s.codec = FORMATS[p.format.min(2)].into() }
        (s.fullscreen, s.sharpness) = (p.full, p.sharp.min(100) as u8);
        (s.rumble, s.triggers) = (p.rumble.min(100) as u8, p.triggers.min(100) as u8);
    });
    // La disposition ne devient « à soi » que si elle change.
    let Some(c) = app.selected_console() else { return };
    let before = PsLayout::of(c);
    let mut l = before.clone();
    (l.mouse_stick, l.invert_y) = (p.mouse_stick, p.invert);
    if (l.sensitivity - p.sensitivity).abs() > 0.001 { l.sensitivity = p.sensitivity }
    if (l.deadzone * 100.0).round() as u32 != p.tilt { l.deadzone = p.tilt as f32 / 100.0 }
    if prefs(app, c).response != p.response { l.curve = CURVES[p.response.min(2)] }
    if l != before { app.ps_edit_layout(|x| *x = l) }
}

/// L'étape où l'on tape un code, puis « Associer » ou « Envoyer ».
fn typed(app: &mut App, s: PsStep, code: String) -> Vec<Action> {
    if step(app).as_ref() != Some(&s) { app.ps_open_step(s) }
    (app.ps.add.fields[0], app.ps.add.why) = (code, None);
    app.activate(Target::PsGo)
}

/// Ce que l'écran demande pour une console ; `None` : ce n'est pas pour elle.
pub fn obey(ui: &mut Ui, app: &mut App, session: Option<SessionId>, o: &Order, seen: &mut Seen) -> Option<Vec<Action>> {
    let ask = match o {
        Order::Cancel => {
            seen.cancelled = session;
            return None;
        }
        Order::Console(a) => a.clone(),
        Order::Page { name: "console.adresse", .. } => {
            app.add.step = AddStep::Address;
            (app.add.message, app.add.busy) = (None, false);
            app.go(Screen::Add);
            return Some(vec![Action::OpenKeyboard(None)]);
        }
        Order::Page { name: "console.reglages", value } => {
            choose(app, value);
            return Some(app.activate(Target::PsSettings));
        }
        Order::Page { name: "console", .. } => return Some(app.activate(Target::AddPs)),
        _ => return None,
    };
    let page = ui.console_page().console.clone();
    let console = (!page.is_empty()).then_some(page);
    Some(match ask {
        ConsoleAsk::Play { console, account } => {
            choose(app, &console);
            if let Some(c) = app.store.console_mut(&console) && c.pairings.iter().any(|p| p.account == account) { c.account = Some(account) }
            app.activate(Target::PsPlay)
        }
        ConsoleAsk::Search { console } => {
            choose(app, &console);
            app.activate(Target::PsRetry)
        }
        ConsoleAsk::Account { console, account } => {
            if let Some(c) = app.store.console_mut(&console) { c.account = Some(account) }
            vec![Action::Save]
        }
        ConsoleAsk::Hdr { console, .. } => {
            choose(app, &console);
            app.activate(Target::HdrChip)
        }
        ConsoleAsk::Prefs { console } => {
            choose(app, &console);
            let Some(p) = ui.consoles().list.iter().find(|c| c.id == console).map(|c| c.prefs.clone()) else { return Some(Vec::new()) };
            set_prefs(app, &p);
            app.ps_changed()
        }
        ConsoleAsk::Listen { button, at, .. } => {
            app.ps.capture = ACTIONS.iter().position(|a| a.0 == button);
            (app.ps.slot, app.ps.moved) = (Some(at), None);
            Vec::new()
        }
        ConsoleAsk::StopListening => {
            (app.ps.capture, app.ps.slot, app.ps.moved) = (None, None, None);
            Vec::new()
        }
        ConsoleAsk::DefaultKeys { console } => {
            choose(app, &console);
            app.ps_choose(Setting::PsDefaultLayout, 0).unwrap_or_default()
        }
        ConsoleAsk::SignIn => vec![Action::Ps(PsAction::SignIn)],
        ConsoleAsk::SignedInAt { address } => {
            (app.ps.add.busy, app.ps.add.why, app.ps.add.message) = (true, None, None);
            vec![Action::Ps(PsAction::ReadAccount { redirect: address, console })]
        }
        ConsoleAsk::ByHand { id, name } => match crate::ps::psn_id(&id) {
            Some(id) => app.ps_account_ready(&id, (!name.is_empty()).then_some(name), console),
            None => {
                app.ps.add.why = Some(PsWhy::Unread);
                Vec::new()
            }
        },
        ConsoleAsk::Pair { console, account, code } => typed(app, PsStep::Code { console, account }, code),
        ConsoleAsk::Rename { account, name } => {
            if let Some(a) = app.store.ps_accounts.iter_mut().find(|a| a.id == account) { a.name = Some(name).filter(|n| !n.is_empty()) }
            vec![Action::Save]
        }
        ConsoleAsk::RemoveAccount { account } => {
            app.store.remove_ps_account(&account);
            vec![Action::Save]
        }
        ConsoleAsk::Unpair { console, account } => {
            app.store.forget_pairing(&console, &account);
            vec![Action::Save]
        }
        ConsoleAsk::Forget { console } => {
            let all: Vec<String> = app.store.console(&console).map(|c| c.pairings.iter().map(|p| p.account.clone()).collect()).unwrap_or_default();
            for a in all { app.store.forget_pairing(&console, &a) }
            vec![Action::Save]
        }
        // La recherche des consoles et des appareils suit l'étape de l'app.
        ConsoleAsk::Look(_) => Vec::new(),
        ConsoleAsk::Send { device, code } => {
            let name = app.ps.add.devices.iter().find(|d| d.addr == device).map(|d| d.name.clone()).unwrap_or_else(|| ui.console_page().entry.device.clone());
            typed(app, PsStep::Send { name, addr: device }, code)
        }
        ConsoleAsk::Receive(true) => app.activate(if step(app) == Some(PsStep::Receive) { Target::PsNewCode } else { Target::PsReceive }),
        ConsoleAsk::Receive(false) => {
            app.ps.add.receive_code = None;
            vec![Action::Ps(PsAction::Receive(false))]
        }
        ConsoleAsk::TryPad => {
            app.back_to = Screen::Settings;
            app.go(Screen::Gamepads);
            Vec::new()
        }
    })
}

/// La touche ou le bouton de la souris attendu ne va pas à l'écran.
pub fn takes_input(app: &App) -> bool {
    app.ps.capture.is_some() && app.screen == Screen::Settings
}

#[cfg(test)]
mod tests {
    use kybernow_rules::upscale::Held;
    use super::*;
    use crate::crystal::owns as shown;
    use crate::crystal::tests::Test;
    use crate::model::PsPairing;
    use crate::ps::{PsEnd, PsFound, PsWaiting};
    use kybernow_ui::appli::{Event, Key};

    const PLACES: [Layout; 3] = [Layout::Desktop, Layout::Handheld, Layout::Tv];
    const PSN: &str = "AbCdEfGhIjk=";

    fn found(id: &str, state: PsState) -> PsFound {
        PsFound { host_id: id.into(), name: if id == "AA" { "PS5 du salon".into() } else { format!("PS5 {id}") }, model: "PS5".into(), state, address: "192.168.1.60".into(), ..PsFound::default() }
    }
    /// Deux comptes, et une console associée au premier.
    fn paired(layout: Layout) -> Test {
        let mut t = Test::new(layout);
        let (a, _) = t.app.store.put_ps_account(PSN, Some("Camille".into()), Some("a".into()));
        t.app.store.put_ps_account("BbCdEfGhIjk=", Some("Sam".into()), Some("b".into()));
        t.app.store.put_pairing(PsConsole { host_id: "AA".into(), name: "PS5 du salon".into(), model: "PS5".into(), ..PsConsole::default() }, &a, serde_json::json!({}));
        t.app.ps_found(vec![found("AA", PsState::Ready), found("BB", PsState::Ready)], &[]);
        t.run(100.0);
        t
    }
    /// La même, sa page montrée.
    fn on_console(layout: Layout) -> Test {
        let mut t = paired(layout);
        t.app.store.selected = Some("ps:AA".into());
        t.run(900.0);
        assert_eq!(t.c.ui.mode, Mode::Console);
        t
    }
    fn key(t: &mut Test, k: Key) -> Vec<Action> {
        t.c.ui.event(Event::Key { key: k, ctrl: false, shift: false, repeat: false }, &mut t.win, t.now);
        t.run(32.0)
    }
    fn write(t: &mut Test, field: &str, text: &str) {
        t.c.ui.fill_step(field, text);
        t.run(32.0);
    }
    fn play(t: &mut Test) -> SessionId {
        let acts = t.choose("[data-a=jouer]");
        assert!(acts.contains(&Action::Ps(PsAction::Play { host_id: "AA".into() })), "{acts:?}");
        let id = t.app.ps_open_session("AA", false).unwrap();
        t.run(200.0);
        assert!(t.c.ui.mode == Mode::Connecting && shown(&t.app, t.app.session()));
        id
    }

    #[test]
    fn une_console_choisie_a_l_accueil_montre_sa_page() {
        for l in PLACES {
            let mut t = paired(l);
            assert_eq!(t.c.ui.mode, Mode::Home);
            t.choose(if l == Layout::Desktop { "[data-a=pc][data-v=\"ps:AA\"]" } else { "[data-id=\"pc:ps:AA\"]" });
            t.run(900.0);
            assert_eq!((t.app.store.selected.as_deref(), t.c.ui.mode), (Some("ps:AA"), Mode::Console), "{l:?} : {}", t.text());
            assert!(t.text().contains("PS5 du salon") && t.text().contains("Allumée"));
            t.choose("[data-a=pc]");
            t.run(300.0);
            assert_eq!((t.app.store.selected.as_deref(), t.c.ui.mode), (Some("a"), Mode::Home), "retour à l'ordinateur");
        }
    }

    #[test]
    fn jouer_jusqu_a_la_fin_de_la_partie() {
        for l in PLACES {
            let mut t = on_console(l);
            let id = play(&mut t);
            t.app.session_by_mut(id).unwrap().phase = Phase::Streaming;
            t.app.session_by_mut(id).unwrap().opened_at = Some(std::time::Instant::now());
            t.run(2500.0);
            assert_eq!(t.c.ui.mode, Mode::Session);
            assert!(!shown(&t.app, t.app.session()), "l'image a l'écran");
            t.app.ps.resting = true;
            t.app.session_by_mut(id).unwrap().phase = Phase::Ending;
            t.run(100.0);
            assert!(shown(&t.app, t.app.session()) && t.c.ui.mode == Mode::Console, "la fin se voit tout de suite");
            t.app.ps_ended(id, PsEnd::Stopped);
            t.run(900.0);
            assert!(t.text().contains("Partie terminée") && t.text().contains("La console se met en veille."), "{}", t.text());
            t.choose("[data-a=accueil]");
            t.run(500.0);
            assert!(t.has("[data-a=reglages]"));
        }
    }

    #[test]
    fn une_partie_annulee_ou_ratee_ramene_a_la_console() {
        let mut t = on_console(Layout::Desktop);
        let id = play(&mut t);
        let acts = t.choose("[data-a=annuler]");
        assert_eq!(acts, vec![Action::CancelConnect(id)]);
        let s = t.app.session_by_mut(id).unwrap();
        (s.phase, s.ending_since) = (Phase::Ending, Some(std::time::Instant::now()));
        t.run(300.0);
        assert!(t.c.ui.mode == Mode::Console && shown(&t.app, t.app.session()), "la page ne clignote pas pendant que la partie se ferme : {:?} {:?}", t.c.ui.mode, t.app.session());
        t.app.close_session(id);
        t.app.go(Screen::Home);
        t.run(300.0);
        let id = play(&mut t);
        t.app.ps_ended(id, PsEnd::Unreachable);
        t.run(900.0);
        assert!(t.app.sessions.is_empty() && t.app.screen == Screen::Home);
        assert!(t.text().contains("La console ne répond pas.") && t.has("[data-a=jouer]"), "{}", t.text());
        // Rien n'est parti : la page revient aussi.
        t.choose("[data-a=jouer]");
        t.run(200.0);
        assert_eq!(t.c.ui.mode, Mode::Console);
    }

    /// Allumé d'office sur secteur ; le choix de la personne gagne ; une coupure se dit, et se rallume.
    #[test]
    fn l_image_d_une_console_s_agrandit() {
        let mut t = on_console(Layout::Desktop);
        let shown = |t: &Test| { let c = t.app.store.console("AA").unwrap(); let p = prefs(&t.app, c); (p.upscale, p.held, c.settings.upscale_choice()) };
        t.app.machine.upscales = true;
        assert_eq!(shown(&t), (true, None, None));
        t.app.machine.battery = Some((50, false));
        assert_eq!(shown(&t), (false, Some(Held::Battery), None));
        t.app.ps_upscale(true);
        assert_eq!(shown(&t), (true, None, Some(true)));
        t.app.machine.battery = None;
        let id = play(&mut t);
        t.app.session_by_mut(id).unwrap().upscale_cut = true;
        assert_eq!(shown(&t), (false, Some(Held::Slow), Some(true)), "cet appareil n'a pas suivi");
        // Un autre réglage ne le rallume pas.
        let mut p = prefs(&t.app, t.app.store.console("AA").unwrap());
        p.sharp = 65;
        set_prefs(&mut t.app, &p);
        assert!(shown(&t).1 == Some(Held::Slow) && t.app.store.console("AA").unwrap().settings.sharpness == 65);
        p.upscale = true;
        set_prefs(&mut t.app, &p);
        assert!(shown(&t) == (true, None, Some(true)) && t.app.session_by(id).unwrap().upscale_again, "la partie en cours aussi");
    }

    /// En HDR, l'image d'une console reste étirée : la ligne le dit, grisée, sans netteté ; le choix se garde.
    #[test]
    fn en_hdr_l_image_d_une_console_reste_etiree() {
        let said = "En HDR, l’image reste étirée.";
        let mut t = on_console(Layout::Desktop);
        t.app.machine.upscales = true;
        t.app.screen_hdr = Some(Default::default());
        t.app.ps_upscale(true);
        t.run(50.0);
        t.choose("[data-a=reglages][data-v=image]");
        t.run(700.0);
        assert!(t.has("[data-a=bascule][data-v=agr][disabled]") && t.text().contains(said), "{}", t.text());
        t.choose("[data-a=bascule][data-v=agr]");
        t.choose("[data-a=bascule][data-v=plein]");
        let settings = |t: &Test| t.app.store.console("AA").unwrap().settings.clone();
        assert!(settings(&t).upscale_choice() == Some(true) && !settings(&t).fullscreen, "un autre réglage ne change pas ce choix");
        // H.264 : sans HDR, elle s'agrandit de nouveau.
        t.app.ps_edit(|s| s.codec = "h264".into());
        t.run(100.0);
        assert!(t.has("[data-a=bascule][data-v=agr]:not([disabled])") && !t.text().contains(said) && t.text().contains("Netteté"));
        // Au salon, l'ancien dessin : pareil.
        let mut t = on_console(Layout::Tv);
        t.app.machine.upscales = true;
        for (hdr, n) in [(None, 2), (Some(Default::default()), 1)] {
            t.app.screen_hdr = hdr;
            let l: Vec<_> = t.app.rows(crate::app::Section::PsPicture).into_iter().filter(|r| matches!(r.setting, crate::app::Setting::PsUpscale | crate::app::Setting::PsSharpness)).collect();
            assert!(l.len() == n && l[0].enabled == (n == 2) && (l[0].hint == said) == (n == 1));
        }
    }

    #[test]
    fn le_compte_le_hdr_et_reessayer() {
        let mut t = on_console(Layout::Tv);
        t.app.store.put_pairing(t.app.store.console("AA").unwrap().clone(), "b", serde_json::json!({}));
        t.run(50.0);
        t.choose("[data-a=comptesuivant]");
        assert_eq!(t.app.store.console("AA").unwrap().account.as_deref(), Some("b"));
        let mut t = on_console(Layout::Desktop);
        assert!(!t.has("[data-a=hdr]"), "un écran SDR n'en parle pas");
        t.app.screen_hdr = Some(Default::default());
        t.run(50.0);
        t.choose("[data-a=hdr]");
        assert!(t.app.store.console("AA").unwrap().hdr_off && t.has("[data-a=hdr][aria-checked=false]"));
        // En H.264, elle ne s'allume pas : la raison se dit.
        t.app.store.console_mut("AA").unwrap().settings.codec = "h264".into();
        t.run(50.0);
        t.choose("[data-a=hdr]");
        assert!(t.has("[data-a=hdr][aria-checked=false]") && t.app.toast.is_some());
        t.app.ps_found(Vec::new(), &[]);
        t.run(50.0);
        assert_eq!(t.choose("[data-a=reessaie]"), vec![Action::Ps(PsAction::Search)]);
        t.app.ps_found(Vec::new(), &[]);
        t.run(50.0);
        assert!(t.has("[data-a=reessaie]:not([disabled])"), "elle ne répond toujours pas");
    }

    /// Une console du réseau, un compte Sony à lire, puis le code.
    #[test]
    fn associer_au_bureau() {
        let mut t = Test::new(Layout::Desktop);
        t.app.ps_found(vec![found("BB", PsState::Ready)], &[]);
        t.run(50.0);
        t.app.activate(Target::PsFound(0));
        t.run(700.0);
        assert!(t.c.ui.mode == Mode::Console && t.c.ui.console_sheet() == Some(Sheet::SignIn) && shown(&t.app, None), "{}", t.text());
        assert_eq!(t.choose("[data-a=sony]")[0], Action::Ps(PsAction::SignIn));
        assert_eq!(step(&t.app), Some(PsStep::Paste { console: Some("BB".into()) }));
        write(&mut t, "adr", "https://exemple/redirect?code=x");
        assert_eq!(t.choose("[data-a=adrok]"), vec![Action::Ps(PsAction::ReadAccount { redirect: "https://exemple/redirect?code=x".into(), console: Some("BB".into()) })]);
        t.app.ps_account_read(Err("non".into()), Some("BB".into()));
        t.run(100.0);
        assert!(t.text().contains("Identifiant du compte non lu"));
        t.choose("[data-a=adrok]");
        t.app.ps_account_read(Ok((PSN.into(), Some("Camille".into()))), Some("BB".into()));
        t.run(400.0);
        assert_eq!(t.c.ui.console_sheet(), Some(Sheet::Code));
        write(&mut t, "code", "40961873");
        let acts = t.choose("[data-a=codeok]");
        assert!(matches!(&acts[..], [Action::Ps(PsAction::Pair { console, pin: 40961873, .. })] if console.host_id == "BB"), "{acts:?}");
        let console = t.app.ps.found[0].console();
        let account = t.app.store.ps_accounts[0].id.clone();
        for (code, says) in [("wrong_code", "Code refusé"), ("no_answer", "gardez l’écran"), ("account", "refuse ce compte")] {
            t.app.ps_paired(console.clone(), &account, Err(code.into()));
            t.run(400.0);
            assert!(t.text().contains(says), "{code} : {}", t.text());
            if code != "account" { t.choose("[data-a=codeok]"); }
        }
        t.choose("[data-a=vaqui]");
        t.run(300.0);
        t.choose("[data-a=prend]");
        write(&mut t, "code", "11112222");
        t.choose("[data-a=codeok]");
        t.app.ps_paired(console, &account, Ok(serde_json::json!({})));
        t.run(700.0);
        assert!(t.c.ui.console_sheet() == Some(Sheet::Paired) && t.app.screen == Screen::Home, "{}", t.text());
        let acts = t.choose("[data-a=jouer]");
        assert!(acts.contains(&Action::Ps(PsAction::Play { host_id: "BB".into() })), "{acts:?}");
    }

    /// Sans navigateur : l'identifiant se tape au clavier de l'écran, le code au pavé.
    #[test]
    fn associer_a_la_manette() {
        for l in [Layout::Handheld, Layout::Tv] {
            let mut t = Test::new(l);
            t.app.ps_found(vec![found("BB", PsState::Standby)], &[]);
            t.run(50.0);
            t.app.activate(Target::PsFound(0));
            t.run(700.0);
            t.choose("[data-a=alamain]");
            t.run(400.0);
            write(&mut t, "id", "trop court");
            t.choose("[data-a=mainok]");
            t.run(400.0);
            assert!(t.c.ui.console_sheet() == Some(Sheet::SignIn) && t.text().contains("non lu"), "{}", t.text());
            t.choose("[data-a=alamain]");
            t.run(400.0);
            write(&mut t, "id", PSN);
            t.choose("[data-a=mainok]");
            t.run(500.0);
            assert_eq!(t.c.ui.console_sheet(), Some(Sheet::Code));
            for _ in 0..8 { key(&mut t, Key::Enter); }
            let acts = key(&mut t, Key::Enter);
            assert!(matches!(&acts[..], [Action::Ps(PsAction::Pair { pin: 11111111, .. })]), "{acts:?}");
        }
    }

    #[test]
    fn comptes_envoyer_et_recevoir() {
        let mut t = on_console(Layout::Desktop);
        t.choose("[data-a=liste]");
        t.run(500.0);
        assert_eq!((step(&t.app), t.app.screen), (Some(PsStep::Tab), Screen::Add), "l'app cherche les appareils tant que la liste est ouverte");
        t.choose("[data-a=renommer][data-v=b]");
        write(&mut t, "nom", "Alex");
        t.choose("[data-a=renommeok]");
        t.run(400.0);
        assert!(t.app.store.ps_accounts[1].name.as_deref() == Some("Alex") && t.text().contains("Alex"));
        t.choose("[data-a=retirecompte][data-v=b]");
        t.choose("[data-a=retirecompteok]");
        t.run(400.0);
        assert!(t.app.store.ps_accounts.len() == 1 && !t.text().contains("Alex"));
        // Envoyer : un code refusé, puis c'est parti.
        t.app.ps.add.devices = vec![PsWaiting { name: "Télé".into(), platform: "tvos".into(), addr: "192.168.1.9:1".into() }];
        t.choose("[data-a=envoyer]");
        t.run(400.0);
        t.choose("[data-a=versa]");
        t.run(400.0);
        write(&mut t, "code6", "482913");
        assert_eq!(t.choose("[data-a=envoieok]"), vec![Action::Ps(PsAction::Send { addr: "192.168.1.9:1".into(), name: "Télé".into(), code: "482913".into() })]);
        t.app.ps_sent("Télé", Err(true));
        t.run(100.0);
        assert!(t.text().contains("Code refusé"));
        t.choose("[data-a=envoieok]");
        t.app.ps_sent("Télé", Ok(()));
        t.run(400.0);
        assert_eq!(t.c.ui.console_sheet(), Some(Sheet::Sent));
        t.choose("[data-a=sfFerme]");
        t.run(400.0);
        assert_eq!((step(&t.app), t.app.screen), (None, Screen::Home));
        // Recevoir : le code, expiré, un nouveau, puis ce qui arrive.
        for l in PLACES {
            let mut t = on_console(l);
            if l == Layout::Desktop { t.choose("[data-a=liste]"); }
            t.run(400.0);
            assert!(t.choose("[data-a=recevoir]").contains(&Action::Ps(PsAction::Receive(true))));
            t.app.ps.add.receive_code = Some("482913".into());
            t.run(700.0);
            assert!(t.text().contains("482"), "{l:?} : {}", t.text());
            t.app.ps.add.receive_expired = true;
            t.run(100.0);
            assert!(t.text().contains("Code expiré"));
            assert!(t.choose("[data-a=recevoir]").contains(&Action::Ps(PsAction::Receive(true))));
            t.app.ps.add.receive_code = Some("111222".into());
            t.run(100.0);
            assert!(t.text().contains("111"), "{}", t.text());
            t.app.ps_received(1, 1);
            t.run(500.0);
            assert!(t.text().contains("est prête"), "{}", t.text());
            t.choose("[data-a=sfFerme]");
            t.run(400.0);
            assert_eq!((step(&t.app), t.app.screen), (None, Screen::Home));
        }
        // Fermer sans rien recevoir n'attend plus.
        let mut t = on_console(Layout::Tv);
        t.choose("[data-a=recevoir]");
        t.run(400.0);
        assert!(key(&mut t, Key::Escape).contains(&Action::Ps(PsAction::Receive(false))));
    }

    #[test]
    fn les_reglages_et_une_touche() {
        let mut t = on_console(Layout::Desktop);
        t.choose("[data-a=reglages][data-v=image]");
        t.run(700.0);
        assert!(shown(&t.app, None) && settings(&t.app) && t.text().contains("Netteté"), "{}", t.text());
        // Une carte qui ne sait pas agrandir : le réglage ne se montre pas.
        t.app.machine.upscales = false;
        t.run(50.0);
        assert!(!t.text().contains("Netteté"));
        t.choose("[data-a=def][data-v=\"2\"]");
        t.choose("[data-a=bascule][data-v=plein]");
        let c = t.app.store.console("AA").unwrap();
        assert_eq!((c.settings.resolution.as_str(), c.settings.fullscreen, &c.layout), ("p720", false, &None), "les touches restent celles par défaut");
        t.choose("[data-a=rub][data-v=commandes]");
        t.run(400.0);
        let square = BUTTONS.iter().position(|b| b.id == "square").unwrap();
        t.choose(&format!("[data-a=cle][data-v=\"{square}|0\"]"));
        assert!(takes_input(&t.app));
        // La touche de Triangle passe à Carré, à la place de la sienne.
        let acts = t.app.ps_capture_input(crate::ps::PsInput::Key(0x09));
        assert!(acts.contains(&Action::Ps(PsAction::Changed { host_id: "AA".into() })));
        t.run(100.0);
        let l = PsLayout::of(t.app.store.console("AA").unwrap());
        assert_eq!((l.inputs("square"), l.inputs("triangle")), (vec![crate::ps::PsInput::Key(0x09)], Vec::new()));
        assert!(t.c.ui.listening().is_none() && t.text().contains("elle a changé de place"), "{}", t.text());
        // Effacement retire la touche, Échap laisse tout.
        t.choose(&format!("[data-a=cle][data-v=\"{square}|0\"]"));
        t.c.nav(&mut t.app, crate::app::Nav::Erase, &mut t.win, t.now);
        t.run(100.0);
        assert!(PsLayout::of(t.app.store.console("AA").unwrap()).inputs("square").is_empty() && t.c.ui.listening().is_none());
        t.choose(&format!("[data-a=cle][data-v=\"{square}|0\"]"));
        t.c.nav(&mut t.app, crate::app::Nav::Back, &mut t.win, t.now);
        t.run(100.0);
        assert!(!takes_input(&t.app) && t.c.ui.listening().is_none() && settings(&t.app));
        t.choose("[data-a=defaut]");
        assert!(t.app.store.console("AA").unwrap().layout.is_none());
        // Essayer la manette ouvre la page des manettes, et en revient.
        t.choose("[data-a=rub][data-v=manette]");
        t.choose("[data-a=essai]");
        assert_eq!(t.app.screen, Screen::Gamepads);
        t.app.back();
        t.run(100.0);
        assert!(settings(&t.app));
        t.choose("[data-a=rub][data-v=console]");
        t.choose("[data-a=retirer]");
        t.choose("[data-a=retireoui]");
        t.run(400.0);
        assert!(t.app.store.ps_consoles.is_empty() && t.app.screen == Screen::Home && t.c.ui.mode == Mode::Home, "{:?} {:?}", t.app.screen, t.c.ui.mode);
        // Au salon, ses réglages sont ceux de l'app.
        let mut t = on_console(Layout::Tv);
        t.choose("[data-a=reglages]");
        assert!(t.app.screen == Screen::Settings && !open(&t.app));
    }

    #[test]
    fn ajouter_une_console_par_la_page_d_ajout_ou_par_adresse() {
        for l in PLACES {
            let mut t = Test::new(l);
            t.app.activate(Target::AddCard);
            t.run(900.0);
            t.choose("[data-a=console]");
            t.run(900.0);
            assert_eq!(t.c.ui.console_sheet(), Some(Sheet::List), "{l:?} : {}", t.text());
            assert_eq!(t.has("[data-a=envoyer]"), l == Layout::Desktop);
            t.choose("[data-a=adresse]");
            t.run(900.0);
            assert!(t.c.ui.console_sheet().is_none() && t.app.add.step == AddStep::Address, "{}", t.text());
            t.app.ps_probed("10.0.0.5", Some(found("CC", PsState::Ready)));
            t.run(900.0);
            assert_eq!((t.c.ui.console_page().console.clone().as_str(), t.c.ui.mode), ("CC", Mode::Console));
            assert_eq!(t.c.ui.console_sheet(), Some(Sheet::SignIn));
        }
    }

    #[test]
    fn sans_aucun_ordinateur_la_console_a_l_accueil() {
        for l in PLACES {
            let mut t = on_console(l);
            t.app.store.hosts.clear();
            t.app.store.selected = None;
            t.run(300.0);
            assert_eq!(t.c.ui.mode, Mode::Console);
            t.choose("[data-a=ajouter]");
            assert_eq!((t.app.screen, &t.app.add.step), (Screen::Add, &AddStep::List));
            t.app.go(Screen::Home);
            t.run(900.0);
            t.choose("[data-a=reglagesapp]");
            assert_eq!(t.app.screen, Screen::Settings);
        }
    }

    #[test]
    fn deux_associations_d_une_console_en_gardent_une() {
        let mut t = on_console(Layout::Desktop);
        t.app.store.ps_consoles[0].pairings.push(PsPairing { account: "b".into(), registered: serde_json::json!({}) });
        t.run(50.0);
        t.choose("[data-a=reglages]");
        t.choose("[data-a=rub][data-v=console]");
        t.choose("[data-a=dissocier][data-v=a]");
        assert_eq!(t.app.store.console("AA").unwrap().pairings.len(), 1);
    }
}
