//! Les consoles PlayStation de la 0.90 dans l'app (docs/link-ui.md, « Consoles PlayStation »), comme dans l'app Linux
//! (`apps/linux/src/crystal_ps.rs`) : ce que l'app sait devient [`Consoles`], ce que l'écran demande ([`ConsoleAsk`]) devient
//! les mêmes étapes et les mêmes actions qu'avant.
//!
//! L'écran et l'app ont chacun leur étape (une feuille d'un côté, [`PsStep`] de l'autre), et tous deux peuvent en changer :
//! l'app quand la console ou l'autre appareil répond, l'écran quand on appuie. [`Seen`] retient la dernière étape commune :
//! celui qui s'en est écarté dit la suivante.

use std::time::{Duration, Instant};

use kybernow_ui::appli::{ConsoleAsk, Mode, Order, Ui};
use kybernow_ui::vues::consoles::{Account, Console, Consoles, Device, Entry, Power, Sheet, Snag};
use kybernow_ui::vues::consoles_reglages::Prefs;

use crate::app::{Action, AddStep, App, HdrReason, Online, Phase, Screen, SessionUi, Target};
use crate::i18n::tr;
use crate::model::PsConsole;
use crate::ps::{PsAction, PsState, PsStep, PsTarget, PsWhy};

/// Combien de temps vaut le code de « Recevoir ».
const RECEIVES: u64 = 300;
/// Les appareils qui attendent un envoi se cherchent à ce rythme, liste ouverte.
const LOOKS: Duration = Duration::from_secs(5);

/// Une étape de l'app, avec ce qu'elle regarde.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    List,
    Which { console: String },
    Account { console: Option<String> },
    ByHand { console: Option<String> },
    Code { console: String, account: String },
    Rename { account: String },
    Send { address: String },
    Receive,
}

/// Ce que l'écran et l'app avaient en commun au dernier passage.
#[derive(Debug, Default)]
pub struct Seen {
    step: Option<Step>,
    /// La console choisie dans l'app.
    console: Option<String>,
    code: Option<(String, bool)>,
    /// Depuis quand le code de « Recevoir » est montré.
    since: Option<Instant>,
    looked: Option<Instant>,
    /// La partie que l'on vient d'annuler (l'heure de son départ) : elle se ferme encore.
    cancelled: Option<Instant>,
}

// MARK: Ce que l'app sait

fn power(s: PsState) -> Power {
    match s {
        PsState::Unknown => Power::Searching,
        PsState::On => Power::On,
        PsState::Standby => Power::Rest,
        PsState::Offline => Power::Offline,
        PsState::Away => Power::Away,
    }
}

/// Ce que l'écran dit des réglages : seulement s'ils s'écartent de l'automatique. Leur page est celle de l'app.
fn prefs(c: &PsConsole) -> Prefs {
    let s = &c.settings;
    let at = |l: &[&str], v: &str| l.iter().position(|x| *x == v).unwrap_or(0);
    Prefs {
        definition: at(&["auto", "p1080", "p720", "p540", "p360"], &s.resolution),
        rate: (s.fps == 30) as usize,
        bitrate: s.bitrate_kbps.unwrap_or(0) / 1000,
        format: at(&["auto", "h264", "h265"], &s.codec),
        rumble: s.rumble.min(100) as u32,
        triggers: s.triggers.min(100) as u32,
        ..Prefs::default()
    }
}

/// Les consoles de l'app, puis celles du réseau pas encore associées ; les comptes ; les appareils qui attendent un envoi.
pub fn world(app: &App) -> Consoles {
    let ps = &app.store.playstation;
    let account = |a: &crate::model::PsAccount| Account { id: a.id.clone(), name: a.label(), consoles: ps.consoles_of(&a.id) };
    let mut list: Vec<Console> = ps
        .consoles
        .iter()
        .map(|c| {
            let playing = c.play_account(&ps.accounts).map(|a| a.id.clone());
            let accounts: Vec<Account> = c.paired_accounts(&ps.accounts).into_iter().map(account).collect();
            let via = || app.store.hosts.iter().filter(|h| c.stations.contains(&h.id));
            let away = via().find(|h| app.live.get(&h.id).is_some_and(|l| l.online == Online::Away)).or_else(|| via().next());
            Console {
                id: c.host_id.clone(),
                name: if c.name.is_empty() { c.model.clone() } else { c.name.clone() },
                ps4: !c.ps5(),
                power: power(app.ps_state(&c.host_id)),
                account: accounts.iter().position(|a| Some(&a.id) == playing.as_ref()).unwrap_or(0),
                accounts,
                game: app.ps.live.get(&c.host_id).and_then(|l| l.running_app.clone()).filter(|g| !g.is_empty()),
                via: away.map_or_else(|| tr("Votre ordinateur", "Your computer").into(), |h| h.name.clone()),
                hdr: (c.ps5() && app.tv.hdr).then(|| c.hdr && app.ps_hdr_available(c)),
                prefs: prefs(c),
                said: app.ps.message.as_ref().filter(|m| m.0.eq_ignore_ascii_case(&c.host_id)).map(|m| m.1.clone()),
                ..Console::default()
            }
        })
        .collect();
    list.extend(app.ps_new_found().iter().filter(|f| ps.console(&f.host_id).is_none()).map(|f| Console { id: f.host_id.clone(), name: f.name.clone(), ps4: f.model.eq_ignore_ascii_case("PS4"), power: power(f.state), ..Console::default() }));
    Consoles {
        list,
        accounts: ps.accounts.iter().map(account).collect(),
        devices: app.ps.add.waiting.iter().map(|d| Device { id: d.address.clone(), name: d.name.clone(), tv: matches!(d.platform.as_str(), "tvos" | "webos" | "androidtv" | "tv") }).collect(),
        // Une télé n'ouvre pas la page de Sony.
        browser: false,
        address: true,
        send: !ps.accounts.is_empty(),
    }
}

// MARK: D'accord avec l'app

fn step(app: &App) -> Option<Step> {
    if app.screen != Screen::PlayStation { return None }
    let a = &app.ps.add;
    let console = a.pairing.as_ref().map(|p| p.host_id.clone());
    let account = a.pairing.as_ref().and_then(|p| p.account.clone()).unwrap_or_default();
    Some(match a.step {
        PsStep::Main => Step::List,
        PsStep::Receive => Step::Receive,
        PsStep::Account => Step::Account { console },
        PsStep::Manual => match &a.rename { Some(id) => Step::Rename { account: id.clone() }, None => Step::ByHand { console } },
        PsStep::Choose => Step::Which { console: console.unwrap_or_default() },
        PsStep::Code => Step::Code { console: console.unwrap_or_default(), account },
        PsStep::Send => Step::Send { address: a.send_to.as_ref().map(|w| w.address.clone()).unwrap_or_default() },
    })
}

/// L'app passe à cette étape.
fn go(app: &mut App, s: &Step) -> Vec<Action> {
    // Partie du réseau entre-temps, celle qu'on associait reste connue.
    let of = |app: &App, id: &str| app.ps_pairing_for(id).or_else(|| app.ps.add.pairing.clone().filter(|p| p.host_id == id));
    match s {
        Step::List => app.ps_go(PsStep::Main, None),
        Step::Which { console } => {
            let p = of(app, console);
            app.ps_go(PsStep::Choose, p)
        }
        Step::Account { console } => {
            let p = console.as_ref().and_then(|c| of(app, c));
            app.ps_go(PsStep::Account, p)
        }
        Step::ByHand { console } => {
            let p = console.as_ref().and_then(|c| of(app, c));
            let mut acts = app.ps_go(PsStep::Account, p);
            acts.extend(app.activate(Target::Ps(PsTarget::Manual)));
            acts
        }
        Step::Code { console, account } => {
            let p = of(app, console).map(|p| crate::ps::PsPairing { account: Some(account.clone()), ..p });
            let acts = app.ps_go(PsStep::Code, p);
            app.ps.add.code.clear();
            acts
        }
        Step::Rename { account } => {
            let i = app.store.playstation.accounts.iter().position(|a| a.id == *account);
            i.map(|i| app.activate(Target::Ps(PsTarget::Rename(i)))).unwrap_or_default()
        }
        Step::Send { address } => {
            let to = app.ps.add.waiting.iter().find(|w| w.address == *address).or(app.ps.add.send_to.as_ref().filter(|w| w.address == *address)).cloned();
            app.ps.add.send_code.clear();
            app.ps.add.send_to = to;
            app.ps_go(PsStep::Send, None)
        }
        // La console qu'on associe reste : son association reprend avec le compte reçu.
        Step::Receive => {
            let p = app.ps.add.pairing.clone();
            app.ps_go(PsStep::Receive, p)
        }
    }
}

/// L'app en est à une page des consoles que l'écran sait montrer. Leurs réglages gardent celle de l'app, comme au salon.
pub fn open(app: &App) -> bool {
    app.session.is_none() && app.screen == Screen::PlayStation
}

/// Une partie qui n'a pas encore son image, qui finit, ou qui a échoué.
pub fn owns(s: &SessionUi) -> bool {
    crate::crystal::stage(s).is_some() || matches!(s.phase, Phase::Ending | Phase::Ended { error: Some(_) })
}

fn snag(w: PsWhy) -> Snag {
    match w { PsWhy::Unread => Snag::Unread, PsWhy::Code | PsWhy::Account => Snag::Code, PsWhy::Silent => Snag::Silent }
}

/// L'étape de l'app qui correspond à la feuille ouverte.
fn wanted(ui: &mut Ui) -> Option<Step> {
    let sheet = ui.console_sheet()?;
    let page = ui.console_page();
    let (id, account) = (page.console.clone(), page.account.clone());
    let console = (!id.is_empty()).then(|| id.clone());
    Some(match sheet {
        Sheet::Which => Step::Which { console: id },
        Sheet::SignIn | Sheet::Wait => Step::Account { console },
        Sheet::ByHand => Step::ByHand { console },
        Sheet::Code | Sheet::Refused => Step::Code { console: id, account },
        Sheet::Rename => Step::Rename { account: page.entry.renamed.clone() },
        Sheet::SendCode => Step::Send { address: account },
        Sheet::Receive => Step::Receive,
        Sheet::Paired => return None,
        Sheet::List | Sheet::Remove | Sheet::Send | Sheet::Sent | Sheet::Received => Step::List,
    })
}

/// L'app a changé d'étape d'elle-même : la feuille qui la montre.
fn moved(ui: &mut Ui, app: &App, old: Option<Step>, new: Option<Step>) {
    let ps = &app.store.playstation;
    let Some(new) = new else {
        // La console est associée : l'app est revenue à l'accueil.
        if let Some(Step::Code { console, account }) = &old && ps.console(console).is_some_and(|c| c.pairings.contains_key(account)) {
            ui.paired(Ok(()));
        } else if !matches!(ui.console_sheet(), None | Some(Sheet::Paired)) {
            ui.close_consoles();
        }
        return;
    };
    if wanted(ui).as_ref() == Some(&new) { return }
    let name = |id: &str| ps.account(id).map(|a| a.label()).unwrap_or_default();
    let of = match &new {
        Step::Which { console } | Step::Code { console, .. } => Some(console.clone()),
        Step::Account { console } | Step::ByHand { console } => Some(console.clone().unwrap_or_default()),
        _ => None,
    };
    if let Some(id) = of {
        // La page de la console qu'on associe est dessous.
        if ui.console_page().console != id && ui.consoles().list.iter().any(|c| c.id == id) { ui.show_console(&id) }
        ui.console_page().console = id;
    }
    let sheet = match new {
        Step::List => {
            // Reçu : combien, et une console prête s'il y en a une.
            if old == Some(Step::Receive) && let Some((accounts, consoles)) = app.ps.add.got {
                let paired = || ps.consoles.iter().filter(|c| !c.pairings.is_empty());
                let ready = paired().find(|c| matches!(app.ps_state(&c.host_id), PsState::On | PsState::Standby)).or_else(|| paired().next());
                return ui.received(accounts, consoles, ready.filter(|_| consoles > 0).map(|c| (c.host_id.clone(), c.name.clone())));
            }
            if matches!(old, Some(Step::Send { .. })) && app.ps.add.why.is_none() { return ui.sent(Ok(())) }
            ui.console_page().entry = Entry::default();
            Sheet::List
        }
        Step::Code { account, .. } => {
            let name = name(&account);
            if ui.console_sheet() == Some(Sheet::ByHand) { return ui.signed_in(Ok((account, name))) }
            let page = ui.console_page();
            (page.account, page.entry) = (account, Entry { account: name, ..Entry::default() });
            Sheet::Code
        }
        Step::Which { .. } => Sheet::Which,
        Step::Account { .. } => {
            ui.console_page().entry = Entry::default();
            Sheet::SignIn
        }
        Step::ByHand { .. } => Sheet::ByHand,
        Step::Rename { account } => {
            let name = ps.account(&account).and_then(|a| a.name.clone()).unwrap_or_default();
            ui.console_page().entry = Entry { renamed: account, name, ..Entry::default() };
            Sheet::Rename
        }
        Step::Send { address } => {
            let device = app.ps.add.send_to.as_ref().map(|w| w.name.clone()).unwrap_or_default();
            let page = ui.console_page();
            (page.account, page.entry) = (address, Entry { device, ..Entry::default() });
            Sheet::SendCode
        }
        Step::Receive => Sheet::Receive,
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
            Some(Sheet::ByHand | Sheet::SignIn) => ui.signed_in(Err(Snag::Unread)),
            _ => {}
        }
    }
    // Recevoir : le code de cet appareil, et le temps qu'il vaut encore.
    if ui.console_sheet() == Some(Sheet::Receive) {
        let a = &app.ps.add;
        let code = a.receive_expired.then(|| (String::new(), true)).or_else(|| a.receive_code.clone().map(|c| (c, false)));
        if code != seen.code {
            if let Some((c, expired)) = code.clone() {
                // Trois codes faux en donnent un neuf, sans rendre du temps.
                let since = *seen.since.get_or_insert_with(Instant::now);
                let left = RECEIVES.saturating_sub(since.elapsed().as_secs()) as f64 * 1000.0;
                ui.receiving((!expired).then_some((c, left)));
                if expired { seen.since = None }
            } else {
                seen.since = None;
            }
            seen.code = code;
        }
    } else {
        (seen.code, seen.since) = (None, None);
    }
    if ui.console_searching() && app.selected_console().is_none_or(|c| app.ps_state(&c.host_id) != PsState::Unknown) { ui.searched() }
}

/// Une partie en route : ses étapes, son image, ou pourquoi elle n'a pas lieu.
pub fn follow(ui: &mut Ui, app: &App, s: &SessionUi, seen: &Seen) {
    if seen.cancelled == Some(s.started) || waits(ui) { return }
    let Some(id) = s.ps.as_ref().map(|p| p.host_id.clone()) else { return };
    match &s.phase {
        Phase::Ended { error: Some(e) } if ui.console_page().playing => ui.console_failed(e.clone()),
        Phase::Ended { .. } => {}
        // Quitter se voit tout de suite, pendant que la partie se ferme.
        Phase::Ending => left(ui, app, false),
        Phase::Streaming if s.streamed => ui.first_image(),
        _ => if let Some(st) = crate::crystal::stage(s) {
            if ui.mode != Mode::Connecting || !ui.console_page().playing || ui.console_page().console != id { ui.joining_console(&id) }
            ui.stage(st);
        },
    }
}

/// L'app apprend ce que l'écran a changé : la console montrée, la feuille. Une partie qui a échoué se range : sa raison reste
/// sur la page de la console.
pub fn put(ui: &mut Ui, app: &mut App, seen: &mut Seen) -> Vec<Action> {
    if let Some(s) = &app.session {
        let failed = s.ps.as_ref().zip(match &s.phase { Phase::Ended { error: Some(e) } => Some(e), _ => None }).map(|(p, e)| (p.host_id.clone(), e.clone()));
        if failed.is_some() {
            app.ps.message = failed;
            return app.session_back();
        }
        return Vec::new();
    }
    if matches!(ui.mode, Mode::Connecting | Mode::Session) { return Vec::new() }
    let mut acts = Vec::new();
    if ui.mode == Mode::Console {
        let id = ui.console_page().console.clone();
        if app.store.playstation.console(&id).is_some() && app.selected_console().map(|c| &c.host_id) != Some(&id) {
            choose(app, &id);
            seen.console = Some(id);
            acts.push(Action::Save);
        }
    }
    if step(app) == seen.step {
        let want = wanted(ui);
        if want != seen.step {
            match &want {
                Some(s) => acts.extend(go(app, s)),
                None => {
                    app.ps.add.from = None;
                    acts.extend(app.ps_leave());
                }
            }
            // L'app n'a pas pu suivre (un compte parti entre-temps) : l'écran la rejoint au prochain passage.
            seen.step = if want == step(app) { want } else { seen.step.take() };
        }
    }
    // La liste et « Envoyer » tiennent à jour les appareils qui attendent.
    if !matches!(seen.step, Some(Step::List | Step::Send { .. })) {
        seen.looked = None;
    } else if seen.looked.is_none_or(|t| t.elapsed() >= LOOKS) {
        // La première recherche part avec l'étape.
        if seen.looked.replace(Instant::now()).is_some() { acts.push(Action::Ps(PsAction::Discover)) }
    }
    acts
}

// MARK: Ce que l'écran demande

fn choose(app: &mut App, id: &str) {
    if app.selected_console().is_none_or(|c| c.host_id != id) { app.store.selected = Some(format!("ps:{id}")) }
}

/// L'étape où l'on tape, si l'app n'y est pas déjà.
fn at(app: &mut App, s: Step) -> Vec<Action> {
    if step(app).as_ref() != Some(&s) { go(app, &s) } else { Vec::new() }
}

/// Ce que l'écran demande pour une console ; `None` : ce n'est pas pour elle.
pub fn obey(ui: &mut Ui, app: &mut App, o: &Order, seen: &mut Seen) -> Option<Vec<Action>> {
    let ask = match o {
        Order::Cancel => {
            seen.cancelled = app.session.as_ref().map(|s| s.started);
            return None;
        }
        Order::Console(a) => a.clone(),
        Order::Page { name: "console.adresse", .. } => {
            app.ps.add.from = None;
            let acts = if app.screen == Screen::PlayStation { app.ps_leave() } else { Vec::new() };
            app.add.step = AddStep::Address;
            (app.add.message, app.add.busy) = (None, false);
            app.go(Screen::Add);
            return Some(acts);
        }
        Order::Page { name: "console.reglages", value } => {
            choose(app, value);
            return Some(app.activate(Target::Ps(PsTarget::Gear)));
        }
        Order::Page { name: "console", .. } => return Some(app.ps_open(Screen::Home)),
        _ => return None,
    };
    let page = ui.console_page().console.clone();
    let console = (!page.is_empty()).then_some(page);
    Some(match ask {
        ConsoleAsk::Play { console, account } => {
            choose(app, &console);
            // De la feuille « associée » ou « reçu », l'app en est encore à son étape.
            let mut acts = if app.screen == Screen::PlayStation { app.ps_leave() } else { Vec::new() };
            if let Some(c) = app.store.playstation.console_mut(&console) && c.pairings.contains_key(&account) { c.account = Some(account) }
            acts.extend(app.activate(Target::Ps(PsTarget::Primary)));
            acts
        }
        ConsoleAsk::Search { console } => {
            choose(app, &console);
            app.ps_search(&console)
        }
        ConsoleAsk::Account { console, account } => {
            if let Some(c) = app.store.playstation.console_mut(&console) { c.account = Some(account) }
            vec![Action::Save]
        }
        ConsoleAsk::Hdr { console, .. } => {
            choose(app, &console);
            let h264 = app.selected_console().is_some_and(|c| c.settings.codec == "h264");
            let acts = app.activate(Target::Ps(PsTarget::HdrChip));
            // Elle ne s'allume pas : la raison se dit.
            if acts.is_empty() { app.toast(if h264 { tr("Le H.264 n'a pas de HDR : réglez le format sur Auto ou H.265.", "H.264 has no HDR: set the format to Auto or H.265.") } else { HdrReason::Decoder.text() }) }
            acts
        }
        ConsoleAsk::ByHand { id, name } => {
            let mut acts = at(app, Step::ByHand { console });
            (app.ps.add.manual_id, app.ps.add.manual_name) = (id, name);
            acts.extend(app.ps_manual_go());
            acts
        }
        ConsoleAsk::Pair { console, account, code } => {
            let mut acts = at(app, Step::Code { console, account });
            app.ps.add.code = code;
            acts.extend(app.ps_pair_go());
            acts
        }
        ConsoleAsk::Rename { account, name } => {
            if let Some(a) = app.store.playstation.accounts.iter_mut().find(|a| a.id == account) { a.name = Some(name).filter(|n| !n.is_empty()) }
            vec![Action::Save]
        }
        ConsoleAsk::RemoveAccount { account } => {
            app.ps_remove_account(&account);
            vec![Action::Save]
        }
        ConsoleAsk::Unpair { console, account } => {
            if let Some(c) = app.store.playstation.console_mut(&console) { c.pairings.remove(&account); }
            vec![Action::Save]
        }
        ConsoleAsk::Forget { console } => {
            app.ps_forget(&console);
            vec![Action::Save]
        }
        ConsoleAsk::Send { device, code } => {
            let mut acts = at(app, Step::Send { address: device });
            app.ps.add.send_code = code;
            acts.extend(app.activate(Target::Ps(PsTarget::SendGo)));
            acts
        }
        // Un nouveau code, ou le premier.
        ConsoleAsk::Receive(true) => {
            (seen.code, seen.since) = (None, None);
            go(app, &Step::Receive)
        }
        ConsoleAsk::Receive(false) => vec![Action::Ps(PsAction::ReceiveStop)],
        // La recherche suit l'étape de l'app. Un téléviseur n'a ni navigateur, ni clavier à régler, et ses réglages d'une console
        // sont ceux de l'app.
        ConsoleAsk::Look(_) | ConsoleAsk::SignIn | ConsoleAsk::SignedInAt { .. } | ConsoleAsk::Prefs { .. } | ConsoleAsk::Listen { .. } | ConsoleAsk::StopListening | ConsoleAsk::DefaultKeys { .. } | ConsoleAsk::TryPad => Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crystal::owns as shown;
    use crate::crystal::tests::Test;
    use crate::ps::{PairError, PsEnd, PsFound, PsWaiting};
    use kybernow_ui::appli::Key;

    const PSN: &str = "AbCdEfGhIjk=";

    fn ps(a: PsAction) -> Action {
        Action::Ps(a)
    }
    fn found(id: &str, state: PsState) -> PsFound {
        PsFound { host_id: id.into(), name: if id == "AA" { "PS5 du salon".into() } else { format!("PS5 {id}") }, model: "PS5".into(), state, address: "192.0.2.60".into(), target: "ps5_v1".into(), running_app: None }
    }
    /// Deux comptes, et une console associée au premier.
    fn paired() -> Test {
        let mut t = Test::new();
        let s = &mut t.app.store.playstation;
        let (a, _) = s.put_account(PSN, Some("Camille".into()));
        s.put_account("BbCdEfGhIjk=", Some("Sam".into()));
        s.put_console("AA", "PS5 du salon", "PS5", "ps5_v1", None).pairings.insert(a, serde_json::json!({}));
        t.app.tv.decoder = true;
        t.app.ps_found(vec![found("AA", PsState::On), found("BB", PsState::On)]);
        t.run(100.0);
        t
    }
    /// La même, sa page montrée.
    fn on_console() -> Test {
        let mut t = paired();
        t.app.store.selected = Some("ps:AA".into());
        t.run(900.0);
        assert_eq!(t.c.ui.mode, Mode::Console);
        t
    }
    fn write(t: &mut Test, field: &str, text: &str) {
        t.c.ui.fill_step(field, text);
        t.run(32.0);
    }
    fn account(t: &Test, name: &str) -> String {
        t.app.store.playstation.accounts.iter().find(|a| a.name.as_deref() == Some(name)).unwrap().id.clone()
    }
    fn play(t: &mut Test) {
        let acts = t.choose("[data-a=jouer]");
        assert!(acts.contains(&ps(PsAction::Play { host_id: "AA".into() })), "{acts:?}");
        t.run(200.0);
        assert!(t.c.ui.mode == Mode::Connecting && shown(&t.app));
    }
    fn session(t: &mut Test) -> &mut SessionUi {
        t.app.session.as_mut().unwrap()
    }

    #[test]
    fn une_console_choisie_a_l_accueil_montre_sa_page() {
        let mut t = paired();
        assert_eq!(t.c.ui.mode, Mode::Home);
        t.choose("[data-id=\"pc:ps:AA\"]");
        t.run(900.0);
        assert_eq!((t.app.store.selected.as_deref(), t.c.ui.mode), (Some("ps:AA"), Mode::Console), "{}", t.text());
        assert!(t.text().contains("PS5 du salon") && t.text().contains("Allumée"));
        // Retour revient à l'ordinateur.
        t.key(Key::Escape);
        t.run(300.0);
        assert_eq!((t.app.store.selected.as_deref(), t.c.ui.mode), (Some("a"), Mode::Home));
    }

    #[test]
    fn jouer_jusqu_a_la_fin_de_la_partie() {
        let mut t = on_console();
        let acts = t.key(Key::Enter);
        assert!(acts.contains(&ps(PsAction::Play { host_id: "AA".into() })), "OK joue : {acts:?}");
        t.run(200.0);
        assert!(t.c.ui.mode == Mode::Connecting && shown(&t.app));
        t.app.ps_phase(Phase::FirstImages);
        t.run(200.0);
        t.app.ps_phase(Phase::Streaming);
        t.run(2500.0);
        assert_eq!(t.c.ui.mode, Mode::Session);
        assert!(!shown(&t.app), "l'image a l'écran");
        // « Mettre la console en veille », dans le menu de la partie.
        assert_eq!(t.app.activate(Target::Menu(crate::app::MenuItem::ConsoleSleep)), vec![ps(PsAction::Sleep)]);
        session(&mut t).phase = Phase::Ending;
        t.run(100.0);
        assert!(shown(&t.app) && t.c.ui.mode == Mode::Console, "la fin se voit tout de suite");
        t.app.ps_ended(PsEnd::Stopped);
        t.run(900.0);
        assert!(t.text().contains("Partie terminée") && t.text().contains("La console se met en veille."), "{}", t.text());
        t.choose("[data-a=accueil]");
        t.run(500.0);
        assert!(t.has("[data-a=reglages]"));
    }

    #[test]
    fn une_partie_annulee_ou_ratee_ramene_a_la_console() {
        let mut t = on_console();
        play(&mut t);
        assert_eq!(t.key(Key::Escape), vec![Action::CancelConnect]);
        session(&mut t).phase = Phase::Ending;
        t.run(300.0);
        assert!(t.c.ui.mode == Mode::Console && shown(&t.app), "la page ne clignote pas pendant que la partie se ferme");
        t.app.ps_ended(PsEnd::Stopped);
        t.run(300.0);
        assert!(t.app.session.is_none() && t.app.screen == Screen::Home);
        play(&mut t);
        t.app.ps_ended(PsEnd::Unreachable);
        t.run(900.0);
        assert!(t.app.session.is_none() && t.app.screen == Screen::Home);
        assert!(t.text().contains("La console ne répond pas.") && t.has("[data-a=jouer]"), "{}", t.text());
        // Le décodeur manque : la page revient aussi, et la raison se dit.
        t.app.tv.decoder = false;
        t.choose("[data-a=jouer]");
        t.run(200.0);
        assert!(t.c.ui.mode == Mode::Console && t.app.session.is_none() && t.app.toast.is_some());
        // Elle ne reconnaît plus ce compte : à associer de nouveau.
        t.app.tv.decoder = true;
        play(&mut t);
        t.app.ps_ended(PsEnd::NotPaired);
        t.run(900.0);
        assert!(t.has("[data-a=associer]") && t.text().contains("ne reconnaît plus cet appareil"), "{}", t.text());
    }

    #[test]
    fn le_compte_les_reglages_et_reessayer() {
        let mut t = on_console();
        let sam = account(&t, "Sam");
        t.app.store.playstation.console_mut("AA").unwrap().pairings.insert(sam.clone(), serde_json::json!({}));
        t.run(50.0);
        t.choose("[data-a=comptesuivant]");
        assert_eq!(t.app.store.playstation.console("AA").unwrap().account, Some(sam));
        // Ses réglages sont ceux de l'app : définition, débit, format, HDR, vibrations, la retirer.
        t.choose("[data-a=reglages]");
        assert!(t.app.screen == Screen::PsSettings && !shown(&t.app));
        // Associer avec un autre compte : Camille et Sam le sont déjà, il en faut un autre.
        t.app.activate(Target::Ps(PsTarget::Setting(crate::ps::PsSetting::PairOther)));
        t.run(700.0);
        assert!(t.c.ui.console_sheet() == Some(Sheet::SignIn) && shown(&t.app), "{}", t.text());
        t.choose("[data-a=sfFerme]");
        t.run(400.0);
        assert!(shown(&t.app) && t.app.screen == Screen::Home && t.c.ui.mode == Mode::Console);
        let quiet = |t: &mut Test| {
            t.app.ps.live.get_mut("AA").unwrap().seen = None;
            t.app.ps_found(Vec::new());
            t.run(50.0);
        };
        quiet(&mut t);
        assert_eq!(t.choose("[data-a=reessaie]"), vec![ps(PsAction::Discover)]);
        assert!(!t.has("[data-a=reessaie]") && t.text().contains("Recherche…"), "{}", t.text());
        quiet(&mut t);
        assert!(t.has("[data-a=reessaie]"), "elle ne répond toujours pas");
        // Retirée dans ses réglages : l'accueil montre un ordinateur.
        t.app.ps_forget("AA");
        t.run(500.0);
        assert_eq!(t.c.ui.mode, Mode::Home);
    }

    /// L'écran ne montre pas de puce : le HDR se règle dans les réglages, et une demande refusée dit pourquoi.
    #[test]
    fn le_hdr_dit_pourquoi_il_ne_s_allume_pas() {
        let mut t = on_console();
        t.app.tv.hdr = false;
        assert!(world(&t.app).list[0].hdr.is_none(), "un écran SDR n'en parle pas");
        (t.app.tv.hdr, t.app.tv.hdr_decoder) = (true, true);
        assert_eq!(world(&t.app).list[0].hdr, Some(true));
        let ask = |t: &mut Test| obey(&mut t.c.ui, &mut t.app, &Order::Console(ConsoleAsk::Hdr { console: "AA".into(), on: false }), &mut Seen::default()).unwrap();
        assert_eq!(ask(&mut t), vec![Action::Save]);
        assert!(!t.app.store.playstation.consoles[0].hdr);
        t.app.store.playstation.consoles[0].settings.codec = "h264".into();
        assert!(ask(&mut t).is_empty() && t.app.toast.as_ref().is_some_and(|m| m.0.contains("H.264")));
    }

    /// Une console du réseau : le compte se tape au clavier de l'écran, le code au pavé, tout à la télécommande.
    #[test]
    fn associer_a_la_telecommande() {
        let mut t = Test::new();
        t.app.ps_found(vec![found("BB", PsState::Standby)]);
        t.run(50.0);
        t.choose("[data-id=\"pc:console:BB\"]");
        t.run(700.0);
        assert!(t.c.ui.console_sheet() == Some(Sheet::SignIn) && shown(&t.app), "{}", t.text());
        t.choose("[data-a=alamain]");
        t.run(400.0);
        // OK sur le champ ouvre le clavier.
        t.key(Key::Enter);
        t.run(400.0);
        assert!(t.has(".sf.kb"), "{}", t.text());
        t.key(Key::Escape);
        t.run(400.0);
        write(&mut t, "id", "illisible");
        write(&mut t, "nom", "Camille");
        let by_hand = |id: &str| vec![ps(PsAction::AddManual { id: id.into(), name: "Camille".into(), then_pair: true })];
        assert_eq!(t.choose("[data-a=mainok]"), by_hand("illisible"));
        t.app.ps_manual_done(Err(()), "Camille".into(), true);
        t.run(400.0);
        assert!(t.c.ui.console_sheet() == Some(Sheet::SignIn) && t.text().contains("non lu"), "{}", t.text());
        t.choose("[data-a=alamain]");
        t.run(400.0);
        write(&mut t, "id", PSN);
        write(&mut t, "nom", "Camille");
        assert_eq!(t.choose("[data-a=mainok]"), by_hand(PSN));
        t.app.ps_manual_done(Ok(PSN.into()), "Camille".into(), true);
        t.run(500.0);
        assert_eq!(t.c.ui.console_sheet(), Some(Sheet::Code));
        for _ in 0..8 { t.key(Key::Enter); }
        let acts = t.key(Key::Enter);
        let Some(Action::Ps(PsAction::Pair { pairing, pin: 11111111, .. })) = acts.first().cloned() else { panic!("{acts:?}") };
        assert_eq!((pairing.host_id.as_str(), pairing.address.as_str()), ("BB", "192.0.2.60"));
        for (why, says) in [(PairError::WrongCode, "Code refusé"), (PairError::NoAnswer, "gardez l’écran"), (PairError::Account, "refuse ce compte")] {
            t.app.ps_pair_failed(why);
            t.run(400.0);
            assert!(t.text().contains(says), "{why:?} : {}", t.text());
            if why != PairError::Account { assert!(!t.choose("[data-a=codeok]").is_empty()) }
        }
        t.choose("[data-a=vaqui]");
        t.run(300.0);
        t.choose("[data-a=prend]");
        t.run(300.0);
        write(&mut t, "code", "11112222");
        assert!(matches!(&t.choose("[data-a=codeok]")[..], [Action::Ps(PsAction::Pair { pin: 11112222, .. })]));
        t.app.ps_paired(&pairing, serde_json::json!({}));
        t.run(700.0);
        assert!(t.c.ui.console_sheet() == Some(Sheet::Paired) && t.app.screen == Screen::Home, "{}", t.text());
        t.app.tv.decoder = true;
        assert!(t.choose("[data-a=jouer]").contains(&ps(PsAction::Play { host_id: "BB".into() })));
    }

    #[test]
    fn comptes_puis_envoyer() {
        let mut t = paired();
        t.app.activate(Target::AddCard);
        t.run(900.0);
        assert!(t.choose("[data-a=console]").contains(&ps(PsAction::Discover)));
        t.run(900.0);
        assert_eq!((t.c.ui.console_sheet(), step(&t.app)), (Some(Sheet::List), Some(Step::List)), "{}", t.text());
        let sam = account(&t, "Sam");
        t.choose(&format!("[data-a=renommer][data-v=\"{sam}\"]"));
        t.run(300.0);
        write(&mut t, "nom", "Alex");
        t.choose("[data-a=renommeok]");
        t.run(400.0);
        assert!(t.app.store.playstation.account(&sam).unwrap().name.as_deref() == Some("Alex") && t.text().contains("Alex"));
        t.choose(&format!("[data-a=retirecompte][data-v=\"{sam}\"]"));
        t.run(300.0);
        t.choose("[data-a=retirecompteok]");
        t.run(400.0);
        assert!(t.app.store.playstation.accounts.len() == 1 && !t.text().contains("Alex"));
        // Les appareils qui attendent se cherchent tant que la liste est ouverte.
        assert!(!t.run(100.0).contains(&ps(PsAction::Discover)));
        t.c.ps.looked = Some(Instant::now() - LOOKS);
        assert!(t.run(100.0).contains(&ps(PsAction::Discover)));
        // Envoyer : un code refusé, puis c'est parti.
        let to = PsWaiting { name: "Télé".into(), platform: "tvos".into(), address: "192.0.2.9:1".into() };
        t.app.ps.add.waiting = vec![to.clone()];
        t.run(50.0);
        t.choose("[data-a=envoyer]");
        t.run(400.0);
        t.choose("[data-a=versa]");
        t.run(400.0);
        t.key(Key::Enter);
        t.run(300.0);
        assert!(t.has(".sf.kb"), "le code se tape au clavier de l'écran");
        t.key(Key::Escape);
        t.run(300.0);
        write(&mut t, "code6", "482913");
        let send = vec![ps(PsAction::Send { to, code: "482913".into() })];
        assert_eq!(t.choose("[data-a=envoieok]"), send);
        t.app.ps_sent(Err(true));
        t.run(100.0);
        assert!(t.text().contains("Code refusé"), "{}", t.text());
        assert_eq!(t.choose("[data-a=envoieok]"), send);
        t.app.ps_sent(Ok(()));
        t.run(400.0);
        assert_eq!(t.c.ui.console_sheet(), Some(Sheet::Sent));
        t.choose("[data-a=sfFerme]");
        t.run(400.0);
        assert_eq!((step(&t.app), t.app.screen), (None, Screen::Home));
    }

    /// Ce qu'un autre appareil envoie : un compte, une console associée avec lui.
    const BUNDLE: &str = r#"{"accounts":[{"id":"X","name":"Lou","psn_id":"CcCdEfGhIjk="}],"consoles":[{"host_id":"DD","name":"PS5 du bureau","model":"PS5","pairings":{"X":"{}"}}]}"#;

    #[test]
    fn recevoir_d_un_autre_appareil() {
        let mut t = on_console();
        assert!(t.choose("[data-a=recevoir]").contains(&ps(PsAction::ReceiveStart)));
        t.app.ps.add.receive_code = Some("482913".into());
        t.run(700.0);
        assert!(t.text().contains("482") && t.text().contains("913"), "{}", t.text());
        t.app.ps.add.receive_expired = true;
        t.run(100.0);
        assert!(t.text().contains("Code expiré"), "{}", t.text());
        assert!(t.choose("[data-a=recevoir]").contains(&ps(PsAction::ReceiveStart)));
        t.app.ps.add.receive_code = Some("111222".into());
        t.run(100.0);
        assert!(t.text().contains("111") && !t.text().contains("Code expiré"), "{}", t.text());
        t.app.ps_received(BUNDLE);
        t.run(500.0);
        assert!(t.c.ui.console_sheet() == Some(Sheet::Received) && t.text().contains("est prête"), "{}", t.text());
        assert_eq!(t.app.store.playstation.accounts.len(), 3);
        t.choose("[data-a=sfFerme]");
        t.run(400.0);
        assert_eq!((step(&t.app), t.app.screen), (None, Screen::Home));
        // Fermer sans rien recevoir n'attend plus.
        t.choose("[data-a=recevoir]");
        t.run(400.0);
        assert!(t.key(Key::Escape).contains(&ps(PsAction::ReceiveStop)));
        t.run(300.0);
        assert!(!open(&t.app));
        // Sans compte, une association reprend avec celui qui arrive.
        let mut t = Test::new();
        t.app.ps_found(vec![found("BB", PsState::On)]);
        t.run(50.0);
        t.choose("[data-id=\"pc:console:BB\"]");
        t.run(700.0);
        t.choose("[data-a=recevoir]");
        t.run(500.0);
        t.app.ps_received(BUNDLE);
        t.run(700.0);
        assert!(matches!(step(&t.app), Some(Step::Code { console, .. }) if console == "BB"));
        assert!(t.c.ui.console_sheet() == Some(Sheet::Code) && t.text().contains("Lou"), "{}", t.text());
    }

    #[test]
    fn une_console_par_son_adresse() {
        let mut t = Test::new();
        t.app.activate(Target::AddCard);
        t.run(900.0);
        t.choose("[data-a=console]");
        t.run(900.0);
        assert!(!t.has("[data-a=envoyer]"), "sans compte, rien à envoyer");
        t.choose("[data-a=adresse]");
        t.run(900.0);
        assert!(t.c.ui.console_sheet().is_none() && t.app.add.step == AddStep::Address, "{}", t.text());
        write(&mut t, "adr", "192.0.2.5");
        assert_eq!(t.choose("[data-a=adrok]"), vec![ps(PsAction::ProbeAddress { address: "192.0.2.5".into(), then_station: None })]);
        t.app.ps_at_address("192.0.2.5".into(), None);
        t.run(100.0);
        assert!(t.text().contains("Console injoignable."), "{}", t.text());
        t.choose("[data-a=adrok]");
        t.app.ps_at_address("192.0.2.5".into(), Some(found("CC", PsState::On)));
        t.run(900.0);
        assert_eq!((t.c.ui.console_page().console.clone().as_str(), t.c.ui.mode), ("CC", Mode::Console));
        assert_eq!(t.c.ui.console_sheet(), Some(Sheet::SignIn));
        t.choose("[data-a=sfFerme]");
        t.run(300.0);
        assert!(t.app.screen == Screen::Home && t.has("[data-a=associer]"));
        assert_eq!(world(&t.app).list.iter().filter(|c| c.id == "CC").count(), 1);
    }

    #[test]
    fn sans_aucun_ordinateur_la_console_a_l_accueil() {
        let mut t = on_console();
        t.app.store.hosts.clear();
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
