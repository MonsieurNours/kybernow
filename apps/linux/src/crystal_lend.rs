//! Le prêt de l'ordinateur dans les écrans de la 0.90 (docs/pret.md, docs/link-ui.md, « Prêt de l'ordinateur »). L'ami :
//! emprunter, attendre l'accord, ajouter un ordinateur, l'arrivée et la fin d'un emprunt. L'hôte, depuis l'accueil : un code,
//! une demande, un créneau, reprendre. L'état reste à l'app ; [`Flow`] garde seulement ce que l'écran a ouvert ou lu.
//!
//! Un ordinateur prêté, ou emprunté, garde sa place à l'accueil, avec ses commandes : ces pages s'ouvrent quand il se passe
//! quelque chose, et y ramènent.

use std::time::Instant;

use kybernow_ui::appli::{LoanAsk, Mode, Order, Ui};
pub use kybernow_ui::lend::{lent_after, steam_line};
use kybernow_ui::lend::{BorrowSource, COME_BACK, LendRequestUi, REQUEST, STILL_LENT};
use kybernow_ui::share::ShareRelay;
use kybernow_ui::textes::tx;
use kybernow_ui::vues::accueil::Command;
use kybernow_ui::vues::pret::{Loan, View};

use crate::app::{Action, AddStep, App, LEND_DURATIONS, LendAvail, LendHostState, LendHostView, LendNoticeKind, LendOp, LendSteam, Phase, Screen, SessionId, SessionUi, Target};
use crate::crystal::{command, picture_name};
use crate::i18n::{core_text, tr};
use crate::model::{Borrowed, Host, now_secs};

#[derive(Debug, Default)]
pub struct Flow {
    /// Le lien d'un ami est accepté : son mot de passe se demande.
    accepted: bool,
    /// L'hôte prête cet ordinateur : la fenêtre du code est ouverte.
    code: Option<String>,
    /// L'hôte reprend cet ordinateur ; vrai : il est à lui de nouveau.
    taking: Option<(String, bool)>,
    /// L'ordinateur est de nouveau à soi, depuis quand : la page le dit une minute, puis l'accueil revient.
    yours: Option<Instant>,
    /// La demande montrée (l'ordinateur, la demande), et celles qui ont leur réponse.
    asked: Option<(String, LendRequestUi)>,
    answered: Vec<String>,
    /// La réponse en route, et ce qu'Admin a dit de celle qui n'est pas partie.
    sent: Option<String>,
    unsent: Option<(String, String)>,
    /// « Pas cette fois » est parti : l'accueil le dit.
    cancelled: bool,
    /// L'emprunt coupé, depuis quand, et quand la Station a été interrogée.
    cut: Option<(SessionId, Instant, Option<Instant>)>,
    /// L'emprunt en cours, pour en dire la fin.
    borrowing: Option<Loan>,
    /// « Vous avez rendu l'ordinateur. »
    given_back: bool,
    /// Ce que l'app a refusé et que l'écran a déjà dit.
    told: Option<String>,
    copied: Option<String>,
    polled: Option<Instant>,
}

// MARK: À l'accueil

/// Ce que dit l'ordinateur d'un ami : son créneau, ou pourquoi il n'est pas libre.
pub fn line(app: &App, b: &Borrowed) -> String {
    app.lend_live.get(&b.id).map(|l| l.line(&b.host)).unwrap_or_default()
}

/// « Prêter l'ordinateur », quand sa Station le permet.
pub fn offer(app: &App, h: &Host) -> Option<Command> {
    let live = app.live.get(&h.id)?;
    let ready = live.lend == Some(LendAvail::Available) && live.lend_view.as_ref().is_some_and(|v| v.enabled && !v.lent());
    ready.then(|| command("preter", tx("settings.pret.preter"), false))
}

// MARK: La page à montrer

/// Quand finit ce qui dure encore `left` secondes, à l'heure de l'écran.
fn ends(ui: &Ui, left: u64) -> Option<f64> {
    Some(ui.now() + left as f64 * 1000.0)
}

fn mine(app: &App) -> Loan {
    let h = app.store.hosts.first();
    Loan { mine: h.map(|h| h.name.clone()).unwrap_or_default(), thumb: h.filter(|h| app.images.contains_key(&h.id)).map(|h| picture_name(&h.id)), ..Loan::default() }
}
fn of_friend(app: &App, b: &Borrowed) -> Loan {
    Loan { host: b.host.clone(), computer: b.computer.clone(), login: b.login.clone(), remember: b.remember, ..mine(app) }
}
pub fn of_host(app: &App, h: &Host) -> Loan {
    let proposed = app.live.get(&h.id).and_then(|l| l.lend_view.as_ref()).map_or(crate::app::LEND_DURATION_DEFAULT, LendHostView::duration);
    Loan {
        computer: h.name.clone(),
        os: h.os.clone().unwrap_or_default(),
        friend: tr("Votre ami", "Your friend").into(),
        duration: proposed,
        proposed,
        picture: app.images.contains_key(&h.id).then(|| picture_name(&h.id)),
        ..Loan::default()
    }
}

/// L'ajout : le compte d'un ami, son lien, une invitation.
fn adding(app: &App, flow: &Flow) -> Option<(View, Loan)> {
    let f = &app.friend;
    match app.add.step {
        AddStep::Invitation => {
            let i = &app.invitation;
            let computer = if i.computer.trim().is_empty() { tr("l’ordinateur", "the computer").to_string() } else { i.computer.clone() };
            Some((View::Invitation, Loan { computer, busy: i.busy, told: i.message.clone(), ..mine(app) }))
        }
        AddStep::Friend => {
            let base = Loan { login: f.login.clone(), password: f.password.clone(), busy: f.busy, told: f.message.clone(), remember: f.remember, ..mine(app) };
            let who = f.invite.as_ref().map(|i| i.name.clone().unwrap_or_default());
            Some(match (f.editing.as_ref().and_then(|id| app.store.borrowed(id)), who) {
                (Some(b), _) => (View::Password, Loan { host: b.host.clone(), computer: b.computer.clone(), ..base }),
                (None, Some(host)) if host.is_empty() => (View::Password, Loan { host: tr("votre ami", "your friend").into(), ..base }),
                (None, Some(host)) => (if flow.accepted { View::Password } else { View::Link }, Loan { host, ..base }),
                (None, None) => {
                    let near: Vec<(String, String)> = app.found.iter().map(|s| (s.name.clone(), s.address.clone())).collect();
                    let address = Some(f.address.clone()).filter(|a| !a.is_empty()).or_else(|| near.get(f.station).map(|n| n.1.clone())).unwrap_or_default();
                    (View::Add, Loan { host: tr("votre ami", "your friend").into(), near, address, remember: true, ..base })
                }
            })
        }
        _ => None,
    }
}

/// Un emprunt demandé, de l'accueil ou avec un code.
fn borrowing(ui: &Ui, app: &App) -> Option<(View, Loan)> {
    let left = |at: Instant| ends(ui, REQUEST.saturating_sub(at.elapsed().as_secs()));
    if app.screen == Screen::Join {
        let j = &app.join;
        if !j.busy || !j.lending { return None }
        let loan = Loan { host: j.wait_host.clone().unwrap_or_default(), ..mine(app) };
        return Some(if j.waiting { (View::Waiting, Loan { ends: left(j.started), ..loan }) } else { (View::Preparing, loan) });
    }
    let b = app.store.borrowed(&app.borrow.id)?;
    if app.borrow.busy {
        return Some(if app.borrow.waiting { (View::Waiting, Loan { ends: left(app.borrow.started), ..of_friend(app, b) }) } else { (View::Preparing, of_friend(app, b)) });
    }
    let said = app.borrow.message.as_deref()?;
    let is = |k: &str| said == core_text(k, &[("host", &b.host)]);
    (is("lend.refused") || is("lend.expired")).then(|| (if is("lend.refused") { View::Declined } else { View::Silent }, of_friend(app, b)))
}

/// L'ordinateur que l'hôte reprend, ou vient de reprendre ; avec ce qu'il reste au préavis.
fn taking(app: &App, flow: &Flow) -> Option<(View, Loan, u64)> {
    let (id, yours) = flow.taking.as_ref()?;
    let h = app.store.host(id)?;
    let v = app.live.get(id).and_then(|l| l.lend_view.as_ref());
    let who = v.and_then(|v| v.borrower.as_ref()).map(|b| b.0.clone());
    let l = Loan { friend: who.unwrap_or_else(|| tr("Votre ami", "Your friend").into()), ..of_host(app, h) };
    // Une vue manquée ne dit pas que le prêt a fini.
    if *yours || v.is_some_and(|v| !v.lent()) { return Some((View::Yours, l, 0)) }
    Some((View::TakingBack, l, v.and_then(|v| v.notice).map_or(REQUEST, |n| n.1.saturating_sub(now_secs()))))
}

/// Il a des titres à montrer : l'accueil garde sa rangée.
fn shelf(app: &App, flow: &Flow) -> bool {
    flow.taking.as_ref().is_some_and(|(id, _)| app.shelves.get(id) == Some(&kybernow_ui::titles::Shown::Ready) && app.titles.get(id).is_some_and(|t| !t.is_empty()))
}

/// À l'accueil, au-dessus de ses titres : « On reprend dans 1:58 », puis « L'ordinateur est à vous ».
pub fn said(app: &App, flow: &Flow) -> Option<(String, (String, String))> {
    let (v, l, left) = taking(app, flow).filter(|_| shelf(app, flow))?;
    Some((flow.taking.as_ref()?.0.clone(), kybernow_ui::vues::pret::words(v, &l, left as u32)))
}

/// Ce qui attend l'hôte, ordinateur par ordinateur : une demande d'abord, puis ce qu'il a lui-même ouvert.
fn hosting(ui: &Ui, app: &App, flow: &mut Flow) -> Option<(View, Loan)> {
    fn view<'a>(app: &'a App, id: &str) -> Option<&'a LendHostView> {
        app.live.get(id).and_then(|l| l.lend_view.as_ref())
    }
    let now = now_secs();
    // La demande reste jusqu'à la réponse de la Station ; pas partie, elle dit pourquoi et se refait.
    if !app.lend_home_busy && let Some(id) = flow.sent.take() {
        match &app.lend_home_error { Some(e) => flow.unsent = Some((id, e.clone())), None => {
            flow.cancelled = flow.asked.as_ref().is_some_and(|a| a.1.slot && a.1.id == id);
            flow.answered.push(id);
        } }
    }
    let request = app.store.hosts.iter().find_map(|h| view(app, &h.id).filter(|v| !v.lent())?.requests.iter().find(|r| !flow.answered.contains(&r.id)).map(|r| (h, r.clone())));
    if let Some((h, r)) = request {
        let notice = view(app, &h.id).and_then(|v| v.notice).filter(|n| n.0 == LendNoticeKind::SlotStart).map(|n| n.1.saturating_sub(now));
        // La Station ne dit pas quand la demande est arrivée : deux minutes, depuis qu'on la voit.
        let left = notice.unwrap_or(REQUEST);
        let said = flow.unsent.as_ref().filter(|u| u.0 == r.id).map(|u| u.1.clone()).unwrap_or_default();
        let l = Loan { request: r.id.clone(), said, busy: app.lend_home_busy, friend: r.name.clone(), from: r.meta(), told: (!r.slot).then(|| steam_line(&r.name, r.steam)), ends: ends(ui, left), ..of_host(app, h) };
        let shown = if r.slot { View::Slot } else { View::Request };
        flow.asked = Some((h.id.clone(), r));
        return Some((shown, l));
    }
    flow.asked = None;
    // Ses titres restent sous le message, à l'accueil (`said`).
    if let Some((v, l, left)) = taking(app, flow) {
        return (!shelf(app, flow)).then(|| (v, if v == View::TakingBack { Loan { ends: ends(ui, left), busy: app.lend_home_busy, ..l } } else { l }));
    }
    let id = flow.code.clone()?;
    let (h, v) = (app.store.host(&id)?, view(app, &id));
    let mut l = Loan { busy: app.lend_home_busy, ..of_host(app, h) };
    Some(match v.and_then(|v| v.code.as_ref()) {
        Some(c) => {
            l.give_code(c, flow.copied.as_deref() == Some(&c.code), crate::crystal_steps::qr);
            (View::HasCode, l)
        }
        None => (View::NewCode, l),
    })
}

// MARK: D'accord avec l'app

/// L'app en est à un ajout que ces pages montrent.
pub fn open(app: &App) -> bool {
    app.screen == Screen::Add && matches!(app.add.step, AddStep::Friend | AddStep::Invitation)
}

/// Une demande de l'écran n'est pas encore à l'app.
fn waits(ui: &Ui) -> bool {
    ui.orders.iter().any(|o| matches!(o, Order::Lend(_) | Order::Cancel))
}

/// Ce que l'accueil, l'ajout ou « Rejoindre » ont du prêt à montrer. Vrai : l'écran est au prêt.
pub fn sync(ui: &mut Ui, app: &App, flow: &mut Flow) -> bool {
    if waits(ui) { return ui.mode == Mode::Lend }
    if app.screen != Screen::Add || !matches!(app.add.step, AddStep::Friend | AddStep::FriendVerify { .. }) { flow.accepted = false }
    if app.screen == Screen::Home { over(ui, flow) }
    let page = match app.screen {
        Screen::Add => adding(app, flow),
        Screen::Join => borrowing(ui, app),
        Screen::Home => match borrowing(ui, app) {
            None if flow.given_back => return true,
            None => hosting(ui, app, flow),
            p => p,
        },
        _ => None,
    };
    if std::mem::take(&mut flow.cancelled) { ui.say("horloge", kybernow_ui::textes::tx("settings.lend.timeSlotCancelled").into()) }
    let Some((v, l)) = page else {
        ui.leave_loan();
        return false;
    };
    ui.follow_loan(v, l, &mut flow.told);
    true
}

/// L'emprunt finit sans erreur : on l'a rendu ; annulé avant l'image, il n'y a rien à dire.
fn over(ui: &mut Ui, flow: &mut Flow) {
    let Some(l) = flow.borrowing.take() else { return };
    if ui.mode == Mode::Session {
        flow.given_back = true;
        ui.show_loan(View::GivenBack, l);
    } else {
        ui.leave_loan();
    }
}

/// Un emprunt : l'arrivée, puis l'image ; ou sa fin.
pub fn follow(ui: &mut Ui, s: &SessionUi, flow: &mut Flow) {
    let Some(b) = &s.borrow else { return };
    if waits(ui) { return }
    let loan = Loan { host: b.host.clone(), computer: b.computer.clone(), ..Loan::default() };
    match &s.phase {
        Phase::Ended { error: Some(e) } => {
            (flow.borrowing, flow.given_back) = (None, false);
            let v = if b.ended_by_lend { View::TakenBack } else { View::Dropped };
            if v == View::Dropped && flow.cut.is_none_or(|c| c.0 != s.id) { flow.cut = Some((s.id, Instant::now(), None)) }
            if ui.loan_view() == Some(v) { return }
            let mut chars = e.chars();
            let e: String = chars.next().map_or(String::new(), |c| c.to_uppercase().chain(chars).collect());
            // Repris par l'hôte, la page a sa phrase ; sinon la raison est celle du cœur. Une connexion qui n'a jamais eu
            // d'image dit pourquoi, et propose d'envoyer le journal.
            let own = if b.ended_by_lend { e == core_text("lend.end_taken_back", &[("host", &b.host)]) } else { s.opened_at.is_some() };
            let ends = (!b.ended_by_lend).then(|| ui.now() + COME_BACK.as_millis() as f64);
            ui.show_loan(v, Loan { said: if own { String::new() } else { e }, ends, ..loan });
        }
        // Quitter se voit tout de suite, pendant que l'ordinateur se rend.
        Phase::Ending => over(ui, flow),
        Phase::Streaming if s.opened_at.is_some() => if ui.loan_view() == Some(View::Arriving) &&  ui.loan_mut().is_some_and(|l| !l.ready) { ui.loan_ready() },
        _ if crate::crystal::stage(s).is_some() => {
            flow.borrowing = Some(loan.clone());
            if ui.loan_view() != Some(View::Arriving) { ui.show_loan(View::Arriving, loan) }
        }
        _ => {}
    }
}

/// L'heure tourne : l'ordinateur repris est à soi, ou la Station se relit ; un emprunt coupé tient encore, ou a fini.
pub fn put(app: &mut App, flow: &mut Flow) -> Vec<Action> {
    let mut acts = still_lent(app, flow);
    acts.extend(reread(app, flow));
    acts
}

/// Un emprunt coupé : la Station dit s'il tient, une réponse manquée ne finit rien, et le quart d'heure décide. Venu par un
/// code, elle ne le dirait qu'en reprenant le prêt : seul le temps compte.
fn still_lent(app: &mut App, flow: &mut Flow) -> Vec<Action> {
    let Some((id, since, asked)) = &mut flow.cut else { return Vec::new() };
    let id = *id;
    let cut = app.session_by(id).filter(|s| matches!(s.phase, Phase::Ended { error: Some(_) }) && s.idle_end.is_none()).and_then(|s| s.borrow.as_ref()).filter(|b| !b.ended_by_lend);
    let Some(source) = cut.map(|b| b.source.clone()) else {
        flow.cut = None;
        return Vec::new();
    };
    if since.elapsed() >= COME_BACK {
        flow.cut = None;
        app.loan_over(id);
        return Vec::new();
    }
    let BorrowSource::Account { id: borrowed, .. } = source else { return Vec::new() };
    if asked.is_some_and(|t| t.elapsed() < STILL_LENT) { return Vec::new() }
    *asked = Some(Instant::now());
    vec![Action::LoanCheck { session: id, borrowed }]
}

fn reread(app: &mut App, flow: &mut Flow) -> Vec<Action> {
    let late = |t: &Option<Instant>| t.is_none_or(|t| t.elapsed().as_secs() >= 2);
    let Some((id, yours)) = &mut flow.taking else {
        // Le lien d'un code neuf se prépare chez le relais : sans session, personne d'autre ne le redit.
        let Some(id) = flow.code.as_ref().filter(|_| app.screen == Screen::Home && !app.lend_home_busy) else { return Vec::new() };
        let code = app.live.get(id).and_then(|l| l.lend_view.as_ref()).and_then(|v| v.code.as_ref());
        if !code.is_some_and(|c| c.relay == Some(ShareRelay::Connecting)) || !late(&flow.polled) { return Vec::new() }
        flow.polled = Some(Instant::now());
        return vec![Action::LendLook(id.clone())];
    };
    let Some(v) = app.live.get(id).and_then(|l| l.lend_view.as_ref()) else { return Vec::new() };
    if !v.lent() { *yours = true }
    // Un autre ordinateur est choisi : le message est lu.
    let left = *yours && app.store.selected.as_deref().is_some_and(|s| s != id.as_str());
    if left || *yours && flow.yours.get_or_insert_with(Instant::now).elapsed().as_secs() >= 60 {
        (flow.taking, flow.yours) = (None, None);
        return Vec::new();
    }
    if !*yours { flow.yours = None }
    let over = *yours || v.notice.is_none_or(|n| n.1 > now_secs());
    if over || !late(&flow.polled) { return Vec::new() }
    flow.polled = Some(Instant::now());
    vec![Action::Poll]
}

// MARK: Ce que l'écran demande

fn at_home(app: &mut App, host: &str, op: LendOp) -> Vec<Action> {
    if app.lend_home_busy { return Vec::new() }
    app.lend_home_busy = true;
    (app.lend_home_answer, app.lend_home_error) = (matches!(op, LendOp::Answer(..)), None);
    app.lend_asked += 1;
    vec![Action::LendHome { host: host.into(), op }]
}

/// Ce que l'écran demande pour un prêt ; `None` : ce n'est pas pour lui.
pub fn obey(ui: &mut Ui, app: &mut App, session: Option<SessionId>, o: &Order, flow: &mut Flow) -> Option<Vec<Action>> {
    let ask = match o {
        Order::Lend(a) => a.clone(),
        Order::Command { machine, act } if act == "preter" => {
            flow.code = Some(machine.clone());
            return Some(Vec::new());
        }
        Order::TakeBack { machine } => {
            (flow.taking, flow.polled) = (Some((machine.clone(), false)), None);
            return Some(at_home(app, machine, LendOp::TakeBack(false)));
        }
        Order::Command { machine, act } if act == "reprendretout" => {
            (flow.taking, flow.polled) = (Some((machine.clone(), false)), None);
            return Some(at_home(app, machine, LendOp::TakeBack(true)));
        }
        _ => return None,
    };
    let host = flow.asked.as_ref().map(|a| a.0.clone()).or(flow.taking.as_ref().map(|t| t.0.clone())).or(flow.code.clone()).unwrap_or_default();
    let answer = |app: &mut App, flow: &mut Flow, accept: bool| {
        let Some((id, r)) = flow.asked.clone() else { return Vec::new() };
        let acts = at_home(app, &id, LendOp::Answer(r.id.clone(), accept, r.steam));
        if !acts.is_empty() { (flow.sent, flow.unsent) = (Some(r.id), None) }
        acts
    };
    Some(match ask {
        LoanAsk::Borrow { login, password, remember } => {
            (app.friend.login, app.friend.password, app.friend.remember) = (login, password, remember);
            app.activate(Target::FriendGo)
        }
        LoanAsk::Ask => {
            app.borrow.message = None;
            app.store.selected = Some(app.borrow.id.clone());
            app.activate(Target::Borrow)
        }
        LoanAsk::StopAsking => match session {
            Some(id) => vec![Action::CancelConnect(id)],
            None if app.screen == Screen::Join => app.back(),
            None if app.borrow.waiting => app.activate(Target::BorrowCancel),
            // Accordé entre-temps, l'ordinateur est rendu aussitôt : l'essai n'est plus celui de l'écran.
            None => {
                app.borrow.attempt += 1;
                app.borrow.busy = false;
                Vec::new()
            }
        },
        LoanAsk::Keep => {
            flow.accepted = true;
            Vec::new()
        }
        LoanAsk::Add { address, login, password } => {
            let i = app.found.iter().position(|f| f.address == address || f.name.eq_ignore_ascii_case(&address));
            // Une adresse que le réseau n'annonce pas : l'empreinte de sa Station se compare d'abord.
            app.friend.station = i.unwrap_or(app.found.len());
            app.friend.address = address;
            (app.friend.login, app.friend.password, app.friend.remember) = (login, password, true);
            app.activate(Target::FriendGo)
        }
        LoanAsk::Invitation { password } => {
            app.invitation.password = password;
            app.activate(Target::InvitationGo)
        }
        LoanAsk::ComeBack => app.activate(Target::ComeBack),
        LoanAsk::Close => {
            if let Some(id) = session {
                app.close_session(id);
                if app.sessions.is_empty() { app.go(Screen::Home) }
                return Some(Vec::new());
            }
            match (app.screen, &app.add.step) {
                (Screen::Add, AddStep::Invitation) => app.activate(Target::InvitationCancel),
                (Screen::Add, _) => app.back(),
                _ => {
                    (flow.code, flow.taking, flow.given_back) = (None, None, false);
                    app.borrow.message = None;
                    Vec::new()
                }
            }
        }
        LoanAsk::Log => app.send_log(),
        LoanAsk::Create { duration, own_steam } => {
            app.store.app.lend_warned = true;
            let steam = if own_steam { LendSteam::Host } else { LendSteam::Friend };
            let mut acts = at_home(app, &host, LendOp::Code(LEND_DURATIONS[duration.min(LEND_DURATIONS.len() - 1)], steam));
            acts.push(Action::Save);
            acts
        }
        LoanAsk::CancelCode => {
            flow.code = None;
            at_home(app, &host, LendOp::CancelCode)
        }
        LoanAsk::CopyLink => {
            let c = app.live.get(&host).and_then(|l| l.lend_view.as_ref()).and_then(|v| v.code.as_ref()).filter(|c| !c.relay_preparing());
            let Some((code, web)) = c.map(|c| (c.code.clone(), c.web.clone())) else { return Some(Vec::new()) };
            flow.copied = Some(code);
            vec![Action::CopyText(web)]
        }
        LoanAsk::Accept => answer(app, flow, true),
        LoanAsk::Decline | LoanAsk::NotThisTime => answer(app, flow, false),
        // Compris : le créneau commence sans qu'on ait à répondre.
        LoanAsk::SlotSeen => {
            if let Some((_, r)) = flow.asked.take() { flow.answered.push(r.id) }
            Vec::new()
        }
        LoanAsk::TakeBack => at_home(app, &host, LendOp::TakeBack(false)),
        LoanAsk::TakeBackNow => at_home(app, &host, LendOp::TakeBack(true)),
        LoanAsk::Connect => {
            flow.taking = None;
            app.store.selected = Some(host);
            ui.leave_loan();
            app.activate(Target::Connect)
        }
        LoanAsk::Wake => {
            app.store.selected = Some(host);
            app.activate(Target::Wake)
        }
        // « Prêter » de la page d'un ordinateur : l'accueil a sa commande. Le lanceur, et regarder ou rendre
        // pendant la session ne sont pas à ces pages.
        LoanAsk::Prepare | LoanAsk::Join { .. } | LoanAsk::Open { .. } | LoanAsk::GiveBack | LoanAsk::Watch { .. } | LoanAsk::StopWatching => Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    use crate::app::{Found, InviteUi, Layout, LendLive, LendSlotUi, LendState, Nav};
    use crate::crystal::owns as shown;
    use crate::crystal::tests::Test;
    use kybernow_ui::appli::{Event, Key};
    use kybernow_ui::lend::{BorrowSessionUi, LendCodeUi};

    const PLACES: [Layout; 3] = [Layout::Desktop, Layout::Handheld, Layout::Tv];

    /// L'ordinateur de Camille, choisi à l'accueil ; son mot de passe est retenu.
    fn friend(layout: Layout, state: LendState) -> Test {
        let mut t = Test::new(layout);
        t.app.store.borrowed.push(serde_json::from_value(serde_json::json!({ "id": "lend:1", "host": "Camille", "computer": "PC du bureau", "address": "192.0.2.40", "port": 9443, "fingerprint": "AA:01", "login": "sam", "password": "secret", "remember": true })).unwrap());
        t.app.lend_live.insert("lend:1".into(), LendLive { state: Some(state), slot: None });
        t.app.store.selected = Some("lend:1".into());
        t.run(900.0);
        t
    }
    fn borrow(layout: Layout) -> &'static str {
        if layout == Layout::Desktop { "[data-a=emprunter]" } else { "[data-id=connect]" }
    }
    fn view(t: &Test) -> Option<View> {
        t.c.ui.loan_view()
    }
    fn write(t: &mut Test, field: &str, text: &str) {
        t.c.ui.fill_step(field, text);
        t.run(32.0);
    }
    /// Le PC de cet appareil peut être prêté, dans cet état.
    fn host(layout: Layout, v: LendHostView) -> Test {
        let mut t = Test::new(layout);
        put_view(&mut t, v);
        t.run(900.0);
        t
    }
    fn put_view(t: &mut Test, v: LendHostView) {
        let l = t.app.live.get_mut("a").unwrap();
        (l.lend, l.lend_view) = (Some(LendAvail::Available), Some(LendHostView { enabled: true, ..v }));
    }
    fn lent(notice: Option<u64>) -> LendHostView {
        LendHostView { state: LendHostState::Lent, borrower: Some(("Sam".into(), None)), notice: notice.map(|n| (LendNoticeKind::TakenBack, now_secs() + n)), ..Default::default() }
    }
    fn session(t: &mut Test) -> SessionId {
        let id = t.app.new_session_id();
        let mut s = SessionUi::new(id, "lend:1", "Ordinateur de Camille", crate::model::Profile::Jeu, false, false, 1);
        s.borrow = Some(BorrowSessionUi::new("Camille", "PC du bureau", None, BorrowSource::Account { id: "lend:1".into(), attempt: 1 }));
        t.app.open_session(s);
        t.app.go(Screen::Session);
        id
    }

    #[test]
    fn emprunter_demander_attendre() {
        for l in PLACES {
            let mut t = friend(l, LendState::Busy);
            assert!(t.text().contains("Camille s’en sert"), "{}", t.text());
            let acts = t.choose(borrow(l));
            assert_eq!(acts, vec![Action::Borrow { id: "lend:1".into(), password: "secret".into() }]);
            t.run(500.0);
            assert_eq!(view(&t), Some(View::Preparing));
            let source = t.app.borrow_source();
            t.app.borrow_pending(&source, "Camille");
            t.run(500.0);
            assert!(view(&t) == Some(View::Waiting) && shown(&t.app, None), "{}", t.text());
            t.app.borrow_failed(&source, core_text("lend.refused", &[("host", "Camille")]));
            t.run(500.0);
            assert!(view(&t) == Some(View::Declined) && t.text().contains("Camille a refusé."), "{}", t.text());
            t.choose("[data-a=fermer]");
            t.run(500.0);
            assert!(view(&t).is_none() && t.c.ui.mode == Mode::Home && t.app.borrow.message.is_none());
            // Sans réponse : on peut demander à nouveau, puis ne plus attendre.
            t.choose(borrow(l));
            let source = t.app.borrow_source();
            t.app.borrow_pending(&source, "Camille");
            t.app.borrow_failed(&source, core_text("lend.expired", &[("host", "Camille")]));
            t.run(500.0);
            assert_eq!(view(&t), Some(View::Silent));
            assert!(matches!(&t.choose("[data-a=demander]")[..], [Action::Borrow { .. }]));
            let source = t.app.borrow_source();
            t.app.borrow_pending(&source, "Camille");
            t.run(500.0);
            assert_eq!(t.choose("[data-a=annuler]"), vec![Action::BorrowCancel]);
            t.run(500.0);
            assert_eq!(t.c.ui.mode, Mode::Home);
        }
        // Annuler pendant la préparation : la réponse en route n'ouvrira rien.
        let mut t = friend(Layout::Desktop, LendState::Free);
        t.choose("[data-a=emprunter]");
        let source = t.app.borrow_source();
        t.run(500.0);
        t.choose("[data-a=annuler]");
        t.run(500.0);
        assert!(!t.app.borrow_current(&source) && t.c.ui.mode == Mode::Home);
        // Une autre raison se lit à l'accueil.
        t.choose("[data-a=emprunter]");
        let source = t.app.borrow_source();
        t.app.borrow_failed(&source, "L'ordinateur est verrouillé.".into());
        t.run(500.0);
        assert!(view(&t).is_none() && t.text().contains("L'ordinateur est verrouillé."), "{}", t.text());
    }

    #[test]
    fn chaque_etat_se_dit_a_l_accueil() {
        for (s, says) in [(LendState::Lent, "Revenez un peu plus tard"), (LendState::Locked, "ouvrir sa session"), (LendState::Off, "ne prête pas"), (LendState::Offline, "éteint ou en veille")] {
            let t = friend(Layout::Desktop, s);
            assert!(t.text().contains(says) && !t.has("[data-a=emprunter]:not([disabled])"), "{s:?} : {}", t.text());
            // À la télécommande : cela se lit, un élément a le foyer, et OK n'emprunte rien.
            for l in [Layout::Tv, Layout::Handheld] {
                let mut t = friend(l, s);
                assert!((t.text().contains(says) || s == LendState::Offline && t.text().contains("Hors ligne")) && t.has("[data-id].vu"), "{l:?} {s:?} : {}", t.text());
                t.c.ui.event(Event::Key { key: Key::Enter, ctrl: false, shift: false, repeat: false }, &mut t.win, t.now);
                let acts = t.run(400.0);
                assert!(!acts.iter().any(|a| matches!(a, Action::Borrow { .. })), "{l:?} {s:?} : {acts:?}");
            }
        }
        let mut t = friend(Layout::Desktop, LendState::Free);
        t.app.lend_live.get_mut("lend:1").unwrap().slot = Some(LendSlotUi { now: true, start: now_secs(), end: now_secs() + 3600 });
        t.run(50.0);
        assert!(t.text().contains("Votre créneau"));
        // Retirer cet ordinateur : la question, puis il part.
        t.choose("[data-a=retirer]");
        t.run(700.0);
        t.choose("[data-a=oui]");
        t.run(500.0);
        assert!(t.app.store.borrowed.is_empty());
    }

    #[test]
    fn le_mot_de_passe_non_retenu_se_redemande() {
        for l in PLACES {
            let mut t = friend(l, LendState::Free);
            let b = &mut t.app.store.borrowed[0];
            (b.remember, b.password) = (false, String::new());
            t.choose(borrow(l));
            t.run(500.0);
            assert!(view(&t) == Some(View::Password) && shown(&t.app, None) && t.text().contains("Emprunter à Camille"), "{}", t.text());
            write(&mut t, "mdp", "faux");
            let acts = t.choose("[data-a=mdpok]");
            assert!(matches!(&acts[..], [Action::FriendAdd { login, password, remember: false, editing: Some(_), .. }] if login == "sam" && password == "faux"), "{acts:?}");
            t.run(100.0);
            t.app.friend_failed(core_text("lend.bad_credentials", &[]));
            t.run(100.0);
            assert!(t.has(".p-err") && t.text().contains("refusé"), "{}", t.text());
            write(&mut t, "mdp", "x");
            assert!(!t.text().contains("Identifiant ou mot de passe refusé"), "retaper efface le refus");
            t.choose("[data-a=fermer]");
            t.run(500.0);
            assert_eq!((t.app.screen, t.c.ui.mode), (Screen::Home, Mode::Home));
        }
    }

    #[test]
    fn ajouter_avec_un_compte_d_ami_un_lien_une_invitation() {
        for l in PLACES {
            let mut t = Test::new(l);
            let near = |n: &str, a: &str| Found { name: n.into(), address: a.into(), port: 9443, fingerprint: Some(format!("AA:{}", &a[8..])) };
            t.app.found = vec![near("PC de Camille", "192.0.2.40"), near("PC de Sam", "192.0.2.41")];
            t.app.activate(Target::AddCard);
            t.run(900.0);
            t.choose("[data-a=ami]");
            t.run(500.0);
            assert!(shown(&t.app, None));
            assert_eq!(view(&t), Some(View::Add), "{l:?} : {}", t.text());
            t.choose("[data-a=station][data-v=\"1\"]");
            write(&mut t, "id", "sam");
            write(&mut t, "mdp", "secret");
            assert_eq!(t.choose("[data-a=ajoute]"), vec![Action::FriendProbe { address: "192.0.2.41".into(), port: 9443 }], "trouvé sur le réseau : on compare une fois");
            t.app.friend_probed("192.0.2.41".into(), 9443, Some("AA:41".into()));
            t.run(900.0);
            let acts = t.choose("[data-v=a8]");
            assert!(matches!(&acts[..], [Action::FriendAdd { address, login, remember: true, editing: None, .. }] if address == "192.0.2.41" && login == "sam"), "{acts:?}");
            t.run(500.0);
            t.app.friend_failed("Identifiant ou mot de passe refusé.".into());
            t.run(100.0);
            // Une adresse que personne n'a annoncée : l'empreinte d'abord, le mot de passe ne part pas.
            write(&mut t, "adr", "192.0.2.99");
            assert_eq!(t.choose("[data-a=ajoute]"), vec![Action::FriendProbe { address: "192.0.2.99".into(), port: 9443 }]);
            t.app.friend_probed("192.0.2.99".into(), 9443, None);
            t.run(100.0);
            assert!(t.text().contains("Rien ne répond à cette adresse"), "{}", t.text());
            t.choose("[data-a=fermer]");
            t.run(500.0);
            assert_eq!((view(&t), t.app.screen, &t.app.add.step), (None, Screen::Add, &AddStep::List));
            // Le lien d'un ami : accepté, puis le mot de passe.
            t.app.go(Screen::Home);
            t.app.open_link(crate::app::LinkUi::Invite(InviteUi { address: "192.0.2.40".into(), port: 9443, login: "sam".into(), fingerprint: Some("AA:40".into()), name: Some("Camille".into()), ..Default::default() }));
            t.run(900.0);
            assert_eq!(view(&t), Some(View::Link));
            t.choose("[data-a=ajoute]");
            t.run(500.0);
            assert_eq!(view(&t), Some(View::Password));
            write(&mut t, "mdp", "secret");
            assert_eq!(t.choose("[data-a=mdpok]"), vec![Action::FriendProbe { address: "192.0.2.40".into(), port: 9443 }], "le lien se vérifie comme les autres");
            t.app.friend_probed("192.0.2.40".into(), 9443, Some("AA:40".into()));
            t.run(900.0);
            assert!(matches!(&t.choose("[data-v=a8]")[..], [Action::FriendAdd { address, editing: None, .. }] if address == "192.0.2.40"));
            // Une invitation : son mot de passe, puis retour au code.
            t.app.friend.busy = false;
            t.app.activate(Target::JoinCard);
            t.app.join.busy = true;
            let attempt = t.app.join.attempt;
            assert!(t.app.join_invited(attempt, "PC du bureau"));
            t.run(900.0);
            assert!(view(&t) == Some(View::Invitation) && shown(&t.app, None));
            write(&mut t, "mdp", "ab12-cd34-ef56");
            assert!(matches!(&t.choose("[data-a=invok]")[..], [Action::InviteLook { .. }]), "l'empreinte avant le mot de passe");
            t.app.invitation_looked(t.app.invitation.attempt, crate::app::InviteSeen::Compare("AA:40".into()));
            t.run(900.0);
            assert!(t.text().contains("Demandez à la personne qui vous invite"), "{}", t.text());
            assert!(matches!(&t.choose("[data-v=a8]")[..], [Action::RedeemInvite { password, compared, .. }] if password == "ab12-cd34-ef56" && compared == "AA:40"));
            let attempt = t.app.invitation.attempt;
            t.app.invitation_failed(attempt, core_text("invite.no_invite", &[]));
            t.run(100.0);
            assert!(t.text().contains("Ce code ne sert plus."), "la raison du cœur : {}", t.text());
            t.choose("[data-a=fermer]");
            t.run(900.0);
            assert_eq!((view(&t), t.app.screen), (None, Screen::Join));
        }
    }

    #[test]
    fn un_code_de_pret_attend_l_accord() {
        let mut t = Test::new(Layout::Tv);
        t.app.activate(Target::JoinCard);
        t.run(900.0);
        t.app.join.busy = true;
        let attempt = t.app.join.attempt;
        t.app.join_lending(attempt);
        t.run(900.0);
        assert_eq!(view(&t), Some(View::Preparing));
        t.app.borrow_pending(&BorrowSource::Code { attempt }, "Camille");
        t.run(500.0);
        assert!(view(&t) == Some(View::Waiting) && t.text().contains("En attente de Camille"));
        t.c.nav(&mut t.app, Nav::Back, &mut t.win, t.now);
        assert_eq!(t.run(500.0), vec![Action::BorrowCancel]);
        assert_eq!((view(&t), t.app.screen), (None, Screen::Home));
    }

    #[test]
    fn l_emprunt_de_l_arrivee_a_la_fin() {
        for l in PLACES {
            let mut t = friend(l, LendState::Free);
            let id = session(&mut t);
            t.run(500.0);
            assert!(view(&t) == Some(View::Arriving) && shown(&t.app, t.app.session()));
            t.c.ui.event(Event::Key { key: Key::Escape, ctrl: false, shift: false, repeat: false }, &mut t.win, t.now);
            assert_eq!(t.run(32.0), vec![Action::CancelConnect(id)]);
            t.app.session_by_mut(id).unwrap().phase = Phase::Streaming;
            t.app.session_by_mut(id).unwrap().opened_at = Some(Instant::now());
            t.run(500.0);
            assert!(t.text().contains("Bonne partie") && !t.text().contains("Bonne partie,"), "{}", t.text());
            t.run(4500.0);
            assert!(t.c.ui.mode == Mode::Session && !shown(&t.app, t.app.session()));
            // Repris par l'hôte ; la fin d'une durée se dit autrement.
            for (key, says) in [("lend.end_taken_back", "Camille a repris"), ("lend.end_over", "Le prêt est terminé.")] {
                let text = core_text(key, &[("host", "Camille")]);
                t.app.lend_ended(id, text.clone());
                t.app.session_by_mut(id).unwrap().phase = Phase::Ended { error: Some(text) };
                t.c.ui.leave_loan();
                t.run(500.0);
                assert!(view(&t) == Some(View::TakenBack) && t.text().contains(says) && !t.has("[data-a=revenir]"), "{}", t.text());
            }
            t.choose("[data-a=fermer]");
            t.run(500.0);
            assert_eq!((t.app.sessions.len(), t.app.screen, t.c.ui.mode), (0, Screen::Home, Mode::Home));
            // Coupé : revenir refait le même emprunt.
            let id = session(&mut t);
            t.run(200.0);
            let s = t.app.session_by_mut(id).unwrap();
            (s.opened_at, s.phase) = (Some(Instant::now()), Phase::Ended { error: Some("réseau perdu".into()) });
            t.run(500.0);
            assert!(view(&t) == Some(View::Dropped) && t.text().contains("15:00"), "{}", t.text());
            t.run(600.0);
            assert!(matches!(&t.choose("[data-a=revenir]")[..], [Action::ComeBack(_)]));
            t.run(500.0);
            assert_eq!(view(&t), Some(View::Preparing));
        }
    }

    #[test]
    fn rendre_puis_fermer() {
        let mut t = friend(Layout::Desktop, LendState::Free);
        let id = session(&mut t);
        t.run(200.0);
        let s = t.app.session_by_mut(id).unwrap();
        (s.opened_at, s.phase) = (Some(Instant::now()), Phase::Streaming);
        t.run(5000.0);
        t.app.session_by_mut(id).unwrap().phase = Phase::Ending;
        t.run(500.0);
        assert!(view(&t) == Some(View::GivenBack) && shown(&t.app, t.app.session()), "rendu : cela se voit tout de suite");
        t.app.close_session(id);
        t.app.go(Screen::Home);
        t.run(900.0);
        assert!(view(&t) == Some(View::GivenBack) && t.text().contains("Vous avez rendu l’ordinateur."), "{}", t.text());
        t.choose("[data-a=fermer]");
        t.run(500.0);
        assert_eq!(t.c.ui.mode, Mode::Home);
        // Une connexion ratée dit pourquoi, et propose le journal.
        let id = session(&mut t);
        t.run(200.0);
        t.app.session_by_mut(id).unwrap().phase = Phase::Ended { error: Some("le décodeur ne répond pas.".into()) };
        t.run(500.0);
        assert!(t.text().contains("Le décodeur ne répond pas.") && t.has("[data-a=journal]"));
    }

    #[test]
    fn preter_un_code_depuis_l_accueil() {
        for l in PLACES {
            let mut t = host(l, LendHostView::default());
            t.choose(if l == Layout::Desktop { "[data-a=preter]" } else { "[data-id=preter]" });
            t.run(500.0);
            assert_eq!(view(&t), Some(View::NewCode), "{l:?} : {}", t.text());
            assert!(!t.text().contains("Apps permises"), "la Station ne dit pas lesquelles");
            t.choose("[data-a=duree][data-v=\"3\"]");
            t.choose("[data-a=steam][data-v=\"1\"]");
            let acts = t.choose("[data-a=creer]");
            assert!(acts.contains(&Action::LendHome { host: "a".into(), op: LendOp::Code(None, LendSteam::Host) }) && t.app.store.app.lend_warned, "{acts:?}");
            assert!(t.choose("[data-a=creer]").is_empty(), "une demande à la fois");
            let code = LendCodeUi { code: "305718".into(), link: "kybernow://borrow?c=305718".into(), web: "https://exemple/p/305718".into(), relay: Some(ShareRelay::Connecting), ..Default::default() };
            t.app.lend_home_reply("a", Ok(LendHostView { enabled: true, code: Some(code.clone()), ..Default::default() }));
            assert_eq!(t.run(500.0), vec![Action::LendLook("a".into())], "sans session, la vue se redemande");
            assert!(t.run(500.0).is_empty(), "pas à chaque image");
            t.c.lend.polled = Some(Instant::now() - Duration::from_secs(2));
            assert_eq!(t.run(100.0), vec![Action::LendLook("a".into())]);
            assert!(view(&t) == Some(View::HasCode) && t.has("[data-a=copier][disabled]") && !t.has(".qr"), "le lien du relais se prépare : {}", t.text());
            let ready = LendHostView { enabled: true, code: Some(LendCodeUi { relay: Some(ShareRelay::Joined), ..code }), ..Default::default() };
            t.app.lend_seen("a", t.app.lend_asked - 1, ready.clone());
            assert!(t.app.live["a"].lend_view.as_ref().unwrap().code.as_ref().unwrap().relay == Some(ShareRelay::Connecting), "lue avant le code : elle ne compte plus");
            t.app.lend_seen("a", t.app.lend_asked, ready);
            t.c.lend.polled = None;
            assert!(t.run(100.0).is_empty(), "le lien est là : plus rien à relire");
            assert_eq!(t.choose("[data-a=copier]"), vec![Action::CopyText("https://exemple/p/305718".into())]);
            assert!(t.has(".qr") && t.text().contains("Lien copié"));
            assert_eq!(t.choose("[data-a=annulercode]"), vec![Action::LendHome { host: "a".into(), op: LendOp::CancelCode }]);
            t.run(500.0);
            assert_eq!(t.c.ui.mode, Mode::Home);
            // Refusé : l'app le dit, la fenêtre se referme quand on veut.
            t.app.lend_home_reply("a", Err("Non.".into()));
            assert!(!t.app.lend_home_busy);
        }
        // Coupé dans Admin, ou impossible : la commande n'y est pas.
        for a in [LendAvail::Off, LendAvail::Impossible, LendAvail::Unsupported] {
            let mut t = host(Layout::Desktop, LendHostView::default());
            t.app.live.get_mut("a").unwrap().lend = Some(a);
            t.run(50.0);
            assert!(!t.has("[data-a=preter]") && t.has("[data-a=connecter]"));
        }
    }

    #[test]
    fn une_demande_puis_un_creneau() {
        for l in PLACES {
            let r = |id: &str, slot: bool| LendRequestUi { id: id.into(), name: "Sam".into(), app: "ios".into(), steam: LendSteam::Host, slot, ..Default::default() };
            let mut t = host(l, LendHostView { requests: vec![r("r1", false)], ..Default::default() });
            assert!(view(&t) == Some(View::Request) && t.text().contains("Sam joue avec vos jeux"), "le compte Steam se dit avant d'accepter : {}", t.text());
            let yes = vec![Action::LendHome { host: "a".into(), op: LendOp::Answer("r1".into(), true, LendSteam::Host) }];
            assert_eq!(t.choose("[data-a=accepter]"), yes);
            t.run(500.0);
            assert!(view(&t) == Some(View::Request) && t.has("[data-a=accepter][disabled]") && t.choose("[data-a=refuser]").is_empty(), "elle reste jusqu'à la réponse");
            // Pas partie : la raison, et on recommence.
            t.app.lend_home_reply("a", Err("Admin ne répond pas.".into()));
            t.run(100.0);
            assert!(view(&t) == Some(View::Request) && t.text().contains("Admin ne répond pas.") && t.app.toast.is_none(), "{}", t.text());
            assert_eq!(t.choose("[data-a=accepter]"), yes);
            t.app.lend_home_reply("a", Ok(LendHostView { enabled: true, requests: vec![r("r1", false)], ..Default::default() }));
            t.run(500.0);
            assert_eq!(view(&t), None, "répondue, elle ne revient pas");
            put_view(&mut t, LendHostView { requests: vec![r("r2", false)], ..Default::default() });
            t.run(900.0);
            // Une autre prend sa place sous le pointeur : elle attend, elle aussi.
            put_view(&mut t, LendHostView { requests: vec![r("r4", false)], ..Default::default() });
            t.run(100.0);
            assert!(t.choose("[data-a=accepter]").is_empty(), "{l:?} : elle vient d'arriver");
            t.run(500.0);
            assert_eq!(t.choose("[data-a=refuser]"), vec![Action::LendHome { host: "a".into(), op: LendOp::Answer("r4".into(), false, LendSteam::Host) }]);
            t.app.lend_home_reply("a", Ok(LendHostView { enabled: true, ..Default::default() }));
            put_view(&mut t, LendHostView { requests: vec![r("r3", true)], notice: Some((LendNoticeKind::SlotStart, now_secs() + 90)), ..Default::default() });
            t.run(900.0);
            assert!(view(&t) == Some(View::Slot) && t.text().contains("1:") && t.has("[data-a=pasfois]"), "{}", t.text());
            assert!(t.choose("[data-a=compris]").is_empty());
            t.run(500.0);
            assert_eq!(view(&t), None);
            // « Pas cette fois » n'annule que ce créneau : l'ami redemande, l'avis revient.
            for id in ["r5", "r6"] {
                let slot = || LendHostView { enabled: true, requests: vec![r(id, true)], notice: Some((LendNoticeKind::SlotStart, now_secs() + 90)), ..Default::default() };
                put_view(&mut t, slot());
                t.run(900.0);
                let no = vec![Action::LendHome { host: "a".into(), op: LendOp::Answer(id.into(), false, LendSteam::Host) }];
                assert_eq!(t.choose("[data-a=pasfois]"), no);
                t.app.lend_home_reply("a", Err("Admin ne répond pas.".into()));
                t.run(700.0);
                assert!(view(&t) == Some(View::Slot) && t.text().contains("Admin ne répond pas."), "{}", t.text());
                assert_eq!(t.choose("[data-a=pasfois]"), no);
                t.app.lend_home_reply("a", Ok(slot()));
                t.run(500.0);
                assert!(view(&t).is_none() && t.text().contains("Créneau annulé"), "{}", t.text());
            }
        }
    }

    /// Repris avec des titres à montrer : ils restent sous le message, ternis jusqu'au retour, puis s'ouvrent tout de suite.
    #[test]
    fn les_titres_restent_pendant_la_reprise() {
        for l in PLACES {
            let mut t = host(l, lent(None));
            let rows = ["Valrouge", "Montage"].iter().enumerate().map(|(i, n)| kybernow_ui::titles::TitleRow { id: i.to_string(), name: n.to_string(), ..Default::default() }).collect();
            t.app.titles.insert("a".into(), rows);
            t.app.shelves.insert("a".into(), kybernow_ui::titles::Shown::Ready);
            t.run(900.0);
            let tile = if l == Layout::Desktop { "[data-a=titre][data-v=\"1\"]" } else { "[data-id=ti-1]" };
            t.choose(if l == Layout::Desktop { "[data-a=reprendre]" } else { "[data-id=connect]" });
            t.app.lend_home_reply("a", Ok(LendHostView { enabled: true, ..lent(Some(120)) }));
            t.run(600.0);
            assert!(view(&t).is_none() && t.text().contains("Sam sauvegarde") && t.text().contains(tx("link.titles.prete")), "{}", t.text());
            assert!(t.choose(tile).is_empty(), "prêté, rien ne s'ouvre");
            t.app.lend_home_reply("a", Ok(LendHostView { enabled: true, ..Default::default() }));
            t.run(50.0);
            assert!(t.text().contains("est à vous") && t.has(tile) && !t.text().contains(tx("link.titles.prete")), "{}", t.text());
            assert!(matches!(&t.choose(tile)[..], [Action::Connect { host, .. }] if host == "a"));
            assert!(t.app.take_title("a").is_some_and(|t| t.name == "Montage"));
        }
    }

    /// Réveillé avec un titre choisi : le prêt se relit d'abord ; prêté entre-temps, rien ne le reprend.
    #[test]
    fn un_titre_relit_le_pret_apres_le_reveil() {
        for taken in [false, true] {
            let mut t = host(Layout::Tv, LendHostView::default());
            let row = kybernow_ui::titles::TitleRow { id: "1".into(), name: "Montage".into(), ..Default::default() };
            t.app.titles.insert("a".into(), vec![row]);
            t.app.shelves.insert("a".into(), kybernow_ui::titles::Shown::Ready);
            t.app.store.hosts[0].mac = Some("00:11:22:33:44:55".into());
            t.app.live.get_mut("a").unwrap().online = crate::app::Online::Offline;
            t.run(900.0);
            t.choose("[data-id=ti-1]");
            t.app.live.get_mut("a").unwrap().online = crate::app::Online::Online;
            t.app.waking = None;
            assert!(t.run(1200.0).contains(&Action::Reread("a".into())));
            t.app.lend_reread("a", Ok(Some(LendHostView { enabled: true, ..if taken { lent(None) } else { LendHostView::default() } })));
            let acts = t.run(600.0);
            assert_eq!(acts.iter().any(|a| matches!(a, Action::Connect { .. })), !taken, "{acts:?}");
            assert!(!acts.iter().any(|a| matches!(a, Action::LendHome { .. })));
        }
    }

    #[test]
    fn reprendre_l_ordinateur() {
        for l in PLACES {
            let mut t = host(l, lent(None));
            let acts = t.choose(if l == Layout::Desktop { "[data-a=reprendre]" } else { "[data-id=connect]" });
            assert_eq!(acts, vec![Action::LendHome { host: "a".into(), op: LendOp::TakeBack(false) }]);
            t.app.lend_home_reply("a", Ok(LendHostView { enabled: true, ..lent(Some(120)) }));
            t.run(500.0);
            assert!(view(&t) == Some(View::TakingBack) && t.text().contains("Sam sauvegarde"), "{}", t.text());
            assert_eq!(t.choose("[data-a=toutdesuite]"), vec![Action::LendHome { host: "a".into(), op: LendOp::TakeBack(true) }]);
            t.app.lend_home_reply("a", Ok(LendHostView { enabled: true, ..Default::default() }));
            t.run(500.0);
            assert_eq!(view(&t), Some(View::Yours));
            assert!(matches!(&t.choose("[data-a=connecter]")[..], [Action::Connect { host, .. }] if host == "a"));
            // Le temps est passé : la Station se relit.
            let mut t = host(l, lent(Some(60)));
            t.choose(if l == Layout::Desktop { "[data-a=reprendretout]" } else { "[data-id=connect]" });
            t.app.lend_home_busy = false;
            put_view(&mut t, lent(Some(0)));
            assert!(t.run(100.0).contains(&Action::Poll));
            // Fermée, la reprise continue ; l'accueil la montre.
            t.choose("[data-a=fermer]");
        }
    }

    /// Sans empreinte retenue, rien ne part ; comparée à l'œil, elle l'est, et le mot de passe ne va qu'à elle.
    #[test]
    fn l_empreinte_avant_le_mot_de_passe() {
        for l in PLACES {
            let mut t = Test::new(l);
            t.app.found = vec![Found { name: "PC de Camille".into(), address: "192.0.2.40".into(), port: 9443, fingerprint: None }];
            t.app.activate(Target::AddFriend);
            t.run(900.0);
            write(&mut t, "id", "sam");
            write(&mut t, "mdp", "secret");
            assert_eq!(t.choose("[data-a=ajoute]"), vec![Action::FriendProbe { address: "192.0.2.40".into(), port: 9443 }]);
            t.app.friend_probed("192.0.2.41".into(), 9443, Some("BB".into()));
            assert_eq!(t.app.add.step, AddStep::Friend, "une autre Station ne répond pas à sa place");
            t.app.friend_probed("192.0.2.40".into(), 9443, Some("AA:01:02:03".into()));
            t.run(900.0);
            assert!(t.text().contains("Est-ce bien PC de Camille") && t.text().contains("AA01"), "{l:?} : {}", t.text());
            let acts = t.choose("[data-v=a8]");
            assert!(matches!(&acts[..], [Action::FriendAdd { address, fingerprint, login, password, .. }] if address == "192.0.2.40" && fingerprint == "AA:01:02:03" && login == "sam" && password == "secret"), "{acts:?}");
            t.run(500.0);
            assert_eq!(view(&t), Some(View::Add));
            // Différente : rien n'est parti, et le mot de passe s'oublie.
            t.app.friend_failed("Non.".into());
            t.app.friend.fill("sam", "secret");
            t.app.activate(Target::FriendGo);
            t.app.friend_probed("192.0.2.40".into(), 9443, Some("CC".into()));
            t.run(900.0);
            assert!(t.choose("[data-v=a7]").is_empty() && t.app.friend.password.is_empty());
        }
        // Gardé d'avant sans empreinte : ni relu, ni emprunté sans elle.
        let mut t = friend(Layout::Desktop, LendState::Free);
        t.app.store.borrowed[0].fingerprint = None;
        assert!(t.app.lend_password(&t.app.store.borrowed[0]).is_none());
        t.choose("[data-a=emprunter]");
        t.run(500.0);
        assert_eq!(view(&t), Some(View::Password));
    }

    #[test]
    fn un_lien_ne_change_pas_une_empreinte_connue() {
        let mut t = friend(Layout::Desktop, LendState::Free);
        let link = |a: &str, fp: Option<&str>| crate::app::LinkUi::Invite(InviteUi { address: a.into(), port: 9443, login: "sam".into(), fingerprint: fp.map(Into::into), name: Some("Camille".into()), ..Default::default() });
        assert!(t.app.open_link(link("192.0.2.40", Some("ZZ:99"))).is_empty() && t.app.open_link(link("192.0.2.40", Some("BB:02"))).is_empty());
        assert!(t.app.screen == Screen::Home && t.app.toast.as_ref().is_some_and(|m| m.0.contains("retirez cet ordinateur")));
        assert_eq!(t.app.store.borrowed[0].fingerprint.as_deref(), Some("AA:01"));
        // Sans empreinte, la nôtre ; ailleurs avec la même, c'est le même ordinateur.
        t.app.open_link(link("192.0.2.40", None));
        assert_eq!(t.app.friend.invite.as_ref().unwrap().fingerprint.as_deref(), Some("AA:01"));
        let b = Borrowed { id: "lend:2".into(), address: "192.0.2.47".into(), ..t.app.store.borrowed[0].clone() };
        assert_eq!(t.app.store.put_borrowed(b), "lend:1");
        assert_eq!((t.app.store.borrowed.len(), t.app.store.borrowed[0].address.as_str()), (1, "192.0.2.47"));
        // Une annonce du réseau n'en change pas non plus.
        t.app.found = vec![Found { name: "PC".into(), address: "192.0.2.47".into(), port: 9443, fingerprint: Some("BB:02".into()) }];
        t.app.activate(Target::AddFriend);
        t.app.friend.fill("sam", "secret");
        assert!(t.app.activate(Target::FriendGo).is_empty() && t.app.friend.message.as_ref().is_some_and(|m| m.contains("retirez cet ordinateur")));
    }

    #[test]
    fn un_mot_de_passe_refuse_ne_repart_pas() {
        let bad = || core_text("lend.bad_credentials", &[]);
        for l in PLACES {
            let mut t = friend(l, LendState::Free);
            t.app.borrowed_seen("lend:1", LendLive::default(), Some("un autre".into()));
            assert!(t.app.lend_password(&t.app.store.borrowed[0]).is_some(), "un mot de passe d'avant");
            t.app.borrowed_seen("lend:1", LendLive::default(), Some("secret".into()));
            t.run(100.0);
            assert!(t.app.lend_password(&t.app.store.borrowed[0]).is_none() && t.text().contains("mot de passe refusé"), "{}", t.text());
            assert!(!t.choose(borrow(l)).iter().any(|a| matches!(a, Action::Borrow { .. })));
            t.run(500.0);
            assert_eq!(view(&t), Some(View::Password));
            // Le bon : gardé, et l'emprunt part.
            let b = Borrowed { password: "neuf".into(), ..t.app.store.borrowed[0].clone() };
            t.app.friend.busy = true;
            let acts = t.app.friend_added(b, LendLive { state: Some(LendState::Free), slot: None }, "neuf".into());
            assert!(acts.contains(&Action::Borrow { id: "lend:1".into(), password: "neuf".into() }), "{acts:?}");
            // Refusé en empruntant : la fenêtre le dit.
            let source = t.app.borrow_source();
            t.app.borrow_failed(&source, bad());
            t.run(500.0);
            assert!(view(&t) == Some(View::Password) && t.has(".p-err") && t.text().contains(&bad()), "{}", t.text());
        }
    }

    /// Un emprunt coupé, par un compte ou par un code.
    fn dropped(t: &mut Test, code: bool) -> SessionId {
        let id = session(t);
        let s = t.app.session_by_mut(id).unwrap();
        if code { s.borrow.as_mut().unwrap().source = BorrowSource::Code { attempt: 1 } }
        (s.opened_at, s.phase) = (Some(Instant::now()), Phase::Ended { error: Some("réseau perdu".into()) });
        id
    }

    #[test]
    fn un_emprunt_coupe_tient_ou_a_fini() {
        let over = |t: &Test| view(t) == Some(View::TakenBack) && t.text().contains("Le prêt est terminé.") && !t.has("[data-a=revenir]");
        let mut t = friend(Layout::Desktop, LendState::Mine);
        let id = dropped(&mut t, false);
        let ask = vec![Action::LoanCheck { session: id, borrowed: "lend:1".into() }];
        assert_eq!(t.run(500.0), ask);
        // Sans réponse, rien ne finit : on redemande vingt secondes après.
        t.c.lend.cut.as_mut().unwrap().2 = Some(Instant::now() - Duration::from_secs(20));
        assert_eq!(t.run(500.0), ask);
        assert!(view(&t) == Some(View::Dropped) && t.has("[data-a=revenir]"));
        t.app.loan_over(id);
        t.run(500.0);
        assert!(over(&t), "{}", t.text());
        assert!(t.run(500.0).is_empty() && t.c.lend.cut.is_none());
        // Par un code, la Station n'est pas interrogée : le quart d'heure décide.
        let mut t = friend(Layout::Desktop, LendState::Free);
        dropped(&mut t, true);
        assert!(t.run(500.0).is_empty());
        t.c.lend.cut.as_mut().unwrap().1 = Instant::now() - COME_BACK;
        t.run(500.0);
        assert!(over(&t), "{}", t.text());
        // Le code refusé au retour ; à un premier essai, il garde sa phrase.
        let mut t = friend(Layout::Desktop, LendState::Free);
        dropped(&mut t, true);
        t.run(500.0);
        t.run(600.0);
        let acts = t.choose("[data-a=revenir]");
        let Some(Action::ComeBack(source)) = acts.first().cloned() else { panic!("{acts:?}") };
        t.app.borrow_failed(&source, core_text("lend.no_code", &[]));
        t.run(900.0);
        assert!(t.text().contains("Le prêt est terminé."), "{}", t.text());
        (t.app.join.code, t.app.join.name) = ("305718".into(), "Sam".into());
        t.app.activate(Target::JoinGo);
        let attempt = t.app.join.attempt;
        t.app.join_lending(attempt);
        t.app.borrow_failed(&BorrowSource::Code { attempt }, core_text("lend.no_code", &[]));
        assert_eq!(t.app.join.message, Some(core_text("lend.no_code", &[])));
        // Son mot de passe a changé pendant la coupure : revenir le redemande.
        let mut t = friend(Layout::Desktop, LendState::Mine);
        dropped(&mut t, false);
        t.run(500.0);
        t.app.borrowed_seen("lend:1", LendLive::default(), Some("secret".into()));
        t.run(600.0);
        assert!(!t.choose("[data-a=revenir]").iter().any(|a| matches!(a, Action::ComeBack(_))));
        t.run(500.0);
        assert_eq!(view(&t), Some(View::Password));
    }

    #[test]
    fn la_session_de_l_hote_finit_pour_un_pret() {
        let ask = |expected| Some(Action::LendAfter { host: "a".into(), expected });
        let mut t = host(Layout::Desktop, LendHostView::default());
        let id = t.open();
        assert_eq!(t.app.lend_after(id), ask(false));
        let r = LendRequestUi { id: "r1".into(), ..Default::default() };
        for v in [LendHostView { requests: vec![r], ..Default::default() }, LendHostView { code: Some(LendCodeUi::default()), ..Default::default() }, LendHostView { notice: Some((LendNoticeKind::SlotStart, 1)), ..Default::default() }] {
            t.app.session_by_mut(id).unwrap().lend = Some(v);
            assert_eq!(t.app.lend_after(id), ask(true));
        }
        t.app.session_by_mut(id).unwrap().lend = None;
        t.app.lend_op(id, LendOp::Answer("r1".into(), true, LendSteam::Host));
        assert_eq!(t.app.lend_after(id), ask(true), "accordé ici");
        t.app.lend_reply(id, Err("Non.".into()));
        assert_eq!(t.app.lend_after(id), ask(false));
        // Un emprunt, ou une Station qui ne prête pas : rien à demander.
        t.app.live.get_mut("a").unwrap().lend = Some(LendAvail::Off);
        assert_eq!(t.app.lend_after(id), None);
        let id = session(&mut t);
        assert_eq!(t.app.lend_after(id), None);
        // Elle met un moment à le dire ; sans prêt attendu, une seule question.
        let tries = |expected, from: u32| {
            let mut n = 0;
            let v = lent_after(expected, Duration::from_millis(1), || { n += 1; Some(if n < from { LendHostView::default() } else { lent(None) }) });
            (v.is_some_and(|v| v.lent()), n)
        };
        assert_eq!((tries(true, 4), tries(true, 99), tries(false, 4), tries(false, 1)), ((true, 4), (false, 8), (false, 1), (true, 1)));
    }

    #[test]
    fn une_vue_manquee_ne_rend_pas_l_ordinateur() {
        let mut t = host(Layout::Desktop, lent(None));
        t.choose("[data-a=reprendre]");
        t.app.lend_home_reply("a", Ok(LendHostView { enabled: true, ..lent(Some(120)) }));
        t.app.lend_polled("a", Some(LendAvail::Available), None);
        t.run(500.0);
        assert_eq!(view(&t), Some(View::TakingBack));
        t.app.lend_polled("a", Some(LendAvail::Available), Some(LendHostView { enabled: true, ..Default::default() }));
        t.run(500.0);
        assert!(view(&t) == Some(View::Yours) && !t.text().contains("a rendu"), "{}", t.text());
    }

    /// La durée d'un nouveau code est celle réglée sur l'ordinateur, tant que l'on n'en choisit pas une autre.
    #[test]
    fn la_duree_proposee_vient_de_l_ordinateur() {
        let code = |d| Action::LendHome { host: "a".into(), op: LendOp::Code(d, LendSteam::Friend) };
        let says = |p| LendHostView { proposed: p, ..Default::default() };
        for (p, d) in [(None, Some(7200)), (Some(Some(3600)), Some(3600)), (Some(Some(14400)), Some(14400)), (Some(None), None), (Some(Some(999)), Some(7200))] {
            let mut t = host(Layout::Desktop, says(p));
            t.choose("[data-a=preter]");
            t.run(500.0);
            assert!(t.choose("[data-a=creer]").contains(&code(d)), "{p:?}");
        }
        let mut t = host(Layout::Desktop, says(Some(Some(14400))));
        t.choose("[data-a=preter]");
        t.run(500.0);
        // Changée sur l'ordinateur pendant que la page est là, puis choisie ici.
        put_view(&mut t, says(Some(Some(3600))));
        t.run(100.0);
        assert!(t.has("[data-a=duree][data-v=\"0\"][aria-checked=true]"), "{}", t.text());
        t.choose("[data-a=duree][data-v=\"3\"]");
        put_view(&mut t, says(Some(Some(7200))));
        t.run(100.0);
        assert!(t.choose("[data-a=creer]").contains(&code(None)), "le choix fait ici reste");
        // Pendant une session : le panneau part de la même durée.
        let id = t.app.new_session_id();
        t.app.open_session(SessionUi::new(id, "a", "PC", crate::model::Profile::Jeu, false, false, 1));
        t.app.lend_reply(id, Ok(says(Some(Some(14400)))));
        assert_eq!(t.app.session_by_mut(id).unwrap().lend_duration, 2);
        t.app.session_by_mut(id).unwrap().lend_duration = 0;
        t.app.lend_reply(id, Ok(says(Some(Some(14400)))));
        assert_eq!(t.app.session_by_mut(id).unwrap().lend_duration, 0);
    }
}
