//! Les parcours de la 0.90 dans l'app : ajouter un ordinateur, rejoindre avec un code, le compte et son relais, la
//! bienvenue. Les pages sont celles de `kybernow_ui::vues::parcours` ; l'app garde ses étapes (`AddStep`, `JoinState`,
//! `AccountFlow`, `WelcomeUi`) et ses actions.

use kybernow_ui::i18n::tr;
use kybernow_ui::share::ShareQuality;
use kybernow_ui::textes::tx;
use kybernow_ui::vues::Tint;
use kybernow_ui::vues::accueil::{Computer, State};
use kybernow_ui::vues::parcours::{Form, RelayState, View};

use crate::accounts::{AccessUi, AccountStep, RelayCheck};
use crate::app::{Action, AddStep, App, Online, Screen, Target};

/// Le dessin d'un QR code : son tracé et son côté, en modules.
pub fn qr(text: &str) -> Option<(String, u32)> {
    let q = qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium).ok()?;
    let n = q.size();
    let mut d = String::new();
    for y in 0..n {
        // Une suite de modules noirs est un seul rectangle.
        let mut x = 0;
        while x < n {
            let from = x;
            while x < n && q.get_module(x, y) { x += 1 }
            if x > from { d += &format!("M{from} {y}h{w}v1h-{w}z", w = x - from) } else { x += 1 }
        }
    }
    Some((d, n as u32))
}

fn card(app: &App, h: &crate::model::Host) -> Computer {
    let state = match app.live.get(&h.id).map(|l| l.online) { Some(Online::Online) => State::Online, Some(Online::Away) => State::Away, _ => State::Offline };
    Computer { id: h.id.clone(), name: h.name.clone(), os: h.os.clone().unwrap_or_default(), state, picture: app.images.contains_key(&h.id).then(|| crate::crystal::picture_name(&h.id)), ..Computer::default() }
}

/// La page à montrer, s'il y en a une.
pub fn page(app: &App) -> Option<(View, Form)> {
    let f = Form {
        account_relay: app.last_relay().map_or_else(|| "share.kybernow.app".into(), crate::model::relay_label),
        found: app.new_found().iter().map(|f| Computer { id: f.key(), name: f.name.clone(), tint: Tint::Spectre, state: State::Offline, ..Computer::default() }).collect(),
        known: app.store.hosts.iter().map(|h| card(app, h)).collect(),
        searching: app.found.is_empty(),
        consoles: true,
        friends: true,
        ..Form::default()
    };
    match app.screen {
        Screen::Welcome => welcome(app, f),
        Screen::Add => add(app, f),
        Screen::Join => Some(join(app, f)),
        Screen::Account => Some(account(app, f)),
        _ => None,
    }
}

fn welcome(app: &App, mut f: Form) -> Option<(View, Form)> {
    f.known.clear();
    Some(match app.welcome.step {
        1 => (View::B1, f),
        2 => {
            if app.sign_in_by_code() { code(app, &mut f) }
            (View::B2, f)
        }
        _ => (View::B3, f),
    })
}

fn add(app: &App, mut f: Form) -> Option<(View, Form)> {
    let a = &app.add;
    let v = match &a.step {
        AddStep::List => View::A1,
        AddStep::Code if a.declined => {
            f.name = a.name.clone();
            f.expired = a.expired;
            View::A3
        }
        AddStep::Code => {
            f.name = a.name.clone();
            f.searching = a.away.reads();
            f.pair_code = if f.searching { String::new() } else if a.code.len() == 6 { format!("{} {}", &a.code[..3], &a.code[3..]) } else { a.code.clone() };
            View::A2
        }
        AddStep::Link => {
            (f.link, f.error) = (a.link.clone(), a.message.clone().unwrap_or_default());
            View::A4
        }
        AddStep::Address => {
            (f.address, f.searching) = (a.address.clone(), a.busy);
            if !a.busy { f.error = a.message.clone().unwrap_or_default() }
            View::A5
        }
        AddStep::Verify { .. } | AddStep::FriendVerify { .. } | AddStep::InviteVerify { .. } | AddStep::AwayVerify { .. } if a.differs => View::A7,
        AddStep::InviteVerify { fingerprint } => {
            f.name = if app.invitation.computer.trim().is_empty() { tr("l’ordinateur", "the computer").to_string() } else { app.invitation.computer.clone() };
            (f.now, f.ask) = (groups(fingerprint), Some(String::new()));
            View::A6
        }
        AddStep::Verify { address, fingerprint, .. } | AddStep::FriendVerify { address, fingerprint, .. } | AddStep::AwayVerify { address, fingerprint, .. } => {
            f.name = app.found.iter().find(|x| x.address == *address).map_or_else(|| address.clone(), |x| x.name.clone());
            f.now = groups(fingerprint);
            // L'ordinateur d'un ami : c'est lui qui lit les groupes.
            if let AddStep::FriendVerify { .. } = a.step { f.ask = Some(app.friend.invite.as_ref().and_then(|i| i.name.clone()).unwrap_or_default()) }
            View::A6
        }
        AddStep::Access { address, .. } => {
            f.name = app.add_name(address);
            (f.user, f.password, f.wrong, f.searching) = (a.away.user.clone(), a.away.password.clone(), a.away.wrong, a.away.busy);
            View::A8
        }
        AddStep::Added(id) => {
            f.name = app.store.host(id).map(|h| h.name.clone()).unwrap_or_default();
            View::A9
        }
        _ => return None,
    };
    Some((v, f))
}

fn groups(fingerprint: &str) -> Vec<String> {
    kybernow_rules::fingerprint::short(fingerprint).split([' ', '-', ':']).filter(|g| !g.is_empty()).map(String::from).collect()
}

fn join(app: &App, mut f: Form) -> (View, Form) {
    let j = &app.join;
    (f.code, f.first_name, f.searching) = (j.code.clone(), j.name.clone(), j.busy);
    f.quality = ShareQuality::ALL.iter().position(|q| *q == j.quality).unwrap_or(0);
    if j.waiting {
        if let Some(h) = &j.wait_host { f.said = Some(kybernow_ui::lend::waiting_for(h)) }
        f.left = left(120_u64.saturating_sub(j.started.elapsed().as_secs()));
        return (View::J2, f);
    }
    let said = j.message.clone().unwrap_or_default();
    let is = |k: &str| !said.is_empty() && said == crate::i18n::core_text(k, &[]);
    if is("share.refused") { return (View::J3, f) }
    if is("share.expired") { return (View::J4, f) }
    f.error = said;
    (View::J1, f)
}

/// « 1:58 »
fn left(s: u64) -> String {
    format!("{}:{:02}", s / 60, s % 60)
}

/// Le code du compte et son QR code.
fn code(app: &App, f: &mut Form) {
    let flow = &app.accounts.flow;
    if let Some(c) = &flow.code {
        f.account_code = c.code.clone();
        f.account_relay = crate::model::relay_label(&c.relay);
        f.left = c.minutes_left(crate::model::now_secs()).to_string();
        f.qr = qr(&c.url_complete);
    } else if !flow.relay.is_empty() {
        f.account_relay = crate::model::relay_label(&flow.relay);
    }
}

fn account(app: &App, mut f: Form) -> (View, Form) {
    let flow = &app.accounts.flow;
    let v = match &flow.step {
        AccountStep::Code if flow.denied => View::K2,
        AccountStep::Code | AccountStep::Browser if flow.message.is_some() => {
            f.told = Some(kybernow_ui::vues::parcours::Told {
                title: tx("link.home.connectAccount").into(),
                lead: flow.message.clone().unwrap_or_default(),
                acts: vec![crate::crystal::command("nouveaucode", tx("link.start.common.tryAgain"), true), crate::crystal::command("autrerelais", tx("link.start.tvAccount.anotherRelay"), false), crate::crystal::command("accueil", tx("link.start.common.cancel"), false)],
                journal: false,
            });
            View::E1
        }
        AccountStep::Code | AccountStep::Browser => {
            code(app, &mut f);
            View::K1
        }
        AccountStep::Done(who) => {
            f.owner = who.clone();
            View::K3
        }
        AccountStep::Manage(url) => {
            f.owner = app.managed_account().map(|a| [a.account.name.as_str(), a.account.email.as_str()].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" · ")).unwrap_or_default();
            let page = app.managed_account().map(|a| a.console()).unwrap_or_else(|| url.clone());
            f.qr = qr(&page);
            View::G1
        }
        AccountStep::Relay | AccountStep::OtherRelay => {
            f.relay = flow.field.clone();
            f.relay_state = match &flow.check {
                _ if flow.field_message.is_some() => RelayState::Silent,
                RelayCheck::None => RelayState::None,
                RelayCheck::Checking => RelayState::Checking,
                RelayCheck::Reached(p) if p.accounts => RelayState::Ok,
                RelayCheck::Reached(p) if p.approval => RelayState::Private,
                RelayCheck::Reached(_) => RelayState::NoAccounts,
                RelayCheck::Failed(_) => RelayState::Silent,
            };
            f.access_code = app.accounts.device_code.clone().unwrap_or_default();
            match &flow.access {
                AccessUi::Request { request, .. } if request.status == "accepted" => View::D3,
                AccessUi::Request { request, .. } if request.status == "denied" => View::D4,
                AccessUi::Request { .. } | AccessUi::Sending => View::D2,
                AccessUi::Failed(m) => {
                    f.said = Some(m.clone());
                    View::D1
                }
                AccessUi::None if flow.asking => View::D1,
                AccessUi::None => View::R1,
            }
        }
    };
    (v, f)
}

/// Ce qui vient d'être tapé dans un champ.
pub fn typed(app: &mut App, field: &str, f: &Form) {
    match field {
        "u" => (app.add.away.user, app.add.away.wrong) = (f.user.clone(), false),
        "p" => (app.add.away.password, app.add.away.wrong) = (f.password.clone(), false),
        "adr" => (app.add.address, app.add.message) = (f.address.clone(), None),
        "lien" => (app.add.link, app.add.message) = (f.link.clone(), None),
        "code" => (app.join.code, app.join.message) = (f.code.clone(), None),
        "prenom" => (app.join.name, app.join.message) = (f.first_name.chars().take(crate::app::NAME_MAX).collect(), None),
        "rel" => {
            app.accounts.flow.field = f.relay.trim().to_lowercase();
            app.accounts.flow.asking = false;
            app.relay_edited();
        }
        _ => {}
    }
}

/// Ce que la page demande. `quality` : la qualité choisie pour rejoindre.
pub fn obey(app: &mut App, act: &str, value: &str, quality: usize) -> Vec<Action> {
    let t = |app: &mut App, t: Target| app.activate(t);
    let add = |app: &mut App, s: AddStep| {
        app.add.step = s;
        app.add.away = app.add.away.forgotten();
        (app.add.message, app.add.busy, app.add.declined, app.add.expired, app.add.differs) = (None, false, false, false, false);
        app.go(Screen::Add);
        Vec::new()
    };
    match (app.screen, act, value) {
        (_, "retour", _) => app.back(),
        (Screen::Welcome, "va", "b2") => t(app, Target::WelcomeNext),
        (Screen::Welcome, "va", _) => t(app, Target::WelcomeNoAccount),
        (Screen::Welcome, "accueil", _) => t(app, Target::WelcomeSkip),
        (Screen::Welcome, "compte", _) => t(app, Target::WelcomeSignIn),
        (Screen::Welcome, "creer", _) => t(app, Target::WelcomeSignUp),
        (Screen::Welcome, "choisir", k) => app.found_at(k).map_or(Vec::new(), |i| t(app, Target::WelcomeFound(i))),
        (Screen::Welcome, "joindre", _) => t(app, Target::WelcomeJoin),
        (Screen::Welcome, "station", _) => t(app, Target::WelcomeDownload),

        (Screen::Add, "choisir", k) => app.found_at(k).map_or(Vec::new(), |i| t(app, Target::Found(i))),
        (Screen::Add, "lien", _) => add(app, AddStep::Link),
        (Screen::Add, "adresse", _) => {
            add(app, AddStep::Address);
            vec![Action::OpenKeyboard(None)]
        }
        (Screen::Add, "ami", _) => t(app, Target::AddFriend),
        (Screen::Add, "console", _) => {
            app.ps_open_step(crate::ps::PsStep::Tab);
            Vec::new()
        }
        (Screen::Add, "coller", _) => vec![Action::PasteLink],
        (Screen::Add, "lienok", _) => vec![Action::PastedLink(app.add.link.trim().to_string())],
        (Screen::Add, "adrok", _) => t(app, Target::KeyOk),
        (Screen::Add, "va", "a1") => {
            let stop = matches!(app.add.step, AddStep::Code);
            add(app, AddStep::List);
            if stop { vec![Action::StopPairing] } else { Vec::new() }
        }
        // Un nouveau code, pour le même ordinateur.
        (Screen::Add, "va", "a2") => {
            let (only, verified, name) = (app.add.only.clone(), app.add.verified.clone(), app.add.name.clone());
            app.start_add();
            (app.add.only, app.add.verified, app.add.name) = (only, verified.clone(), name);
            // Ajouté par son adresse : à elle seule, avec l'empreinte déjà comparée.
            vec![Action::StopPairing, verified.map_or(Action::StartPairing, |(address, port, fingerprint)| Action::PairAddress { address, port, fingerprint })]
        }
        (Screen::Add, "va", "a6") => app.away_start(),
        (Screen::Add, "accesok", _) => app.sign_in(),
        (Screen::Add, "va", "a7") => {
            app.add.differs = true;
            // Ce n'est pas lui : le mot de passe tapé pour lui s'oublie.
            if let AddStep::FriendVerify { .. } = app.add.step { app.friend = Default::default() }
            app.invitation.password.clear();
            Vec::new()
        }
        (Screen::Add, "va", "a8") => t(app, Target::VerifyOk),
        (Screen::Add, "relier", _) => {
            app.go(Screen::Home);
            t(app, Target::Connect)
        }

        (Screen::Join, "joinok", _) | (Screen::Join, "va", "j2") => {
            app.join.quality = ShareQuality::ALL.get(quality).copied().unwrap_or(ShareQuality::Auto);
            app.join.message = None;
            t(app, Target::JoinGo)
        }
        (Screen::Join, "va", "j1") => t(app, Target::JoinCancel),

        (Screen::Account, "nouveaucode", _) | (Screen::Account, "va", "k1") if !matches!(app.accounts.flow.step, AccountStep::OtherRelay | AccountStep::Relay) => t(app, Target::AccountNewCode),
        (Screen::Account, "va", "k1") => app.back(),
        (Screen::Account, "va", "r1") if matches!(app.accounts.flow.step, AccountStep::OtherRelay | AccountStep::Relay) => {
            app.accounts.flow.asking = false;
            app.relay_edited();
            Vec::new()
        }
        (Screen::Account, "autrerelais", _) | (Screen::Account, "va", "r1") => t(app, Target::AccountOtherRelay),
        (Screen::Account, "va", "d1") => { app.accounts.flow.asking = true; Vec::new() }
        (Screen::Account, "va", "d2") => t(app, Target::AccountRelayGo),
        (Screen::Account, "relok", _) if matches!(app.accounts.flow.access, AccessUi::Request { .. }) => {
            let relay = app.accounts.flow.field.trim().to_string();
            app.account_start(relay, true)
        }
        (Screen::Account, "relok", _) => t(app, Target::AccountRelayGo),
        (Screen::Account, "relnon", _) => t(app, Target::AccountRelayDefault),
        (Screen::Account, "sortir", _) => {
            let i = app.managed_account().and_then(|m| app.store.accounts.iter().position(|a| a.key() == m.key()));
            i.map(|i| t(app, Target::AccountMenuSignOut(i as u8))).unwrap_or_default()
        }

        (_, "accueil", _) => {
            // Fermer un parcours, d'où qu'on y soit.
            let acts = match app.screen { Screen::Account => app.back(), Screen::Add => vec![Action::StopPairing], Screen::Join => app.back(), _ => Vec::new() };
            app.add.away = app.add.away.forgotten();
            if matches!(app.screen, Screen::Add | Screen::Join) { app.go(Screen::Home) }
            acts
        }
        (_, "compte", _) => t(app, Target::AccountSignIn),
        (_, "creer", _) => t(app, Target::CardSignUp),
        (_, "joindre", _) => t(app, Target::JoinCard),
        _ => Vec::new(),
    }
}
