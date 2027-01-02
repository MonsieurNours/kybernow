//! Les écrans de la 0.90 dans l'app : l'accueil, la connexion et ses étapes, les échecs et la fin (docs/link-ui.md). Ils
//! sont communs à Linux et à LG (`kybernow_ui::appli`) ; ici, seulement le passage entre eux et l'app : ce qu'elle sait
//! devient [`World`], ce que l'écran demande devient les mêmes actions qu'avant. Rien de l'appareil : la fenêtre, les
//! événements et le bloc sont dans `device::crystal`.

use std::collections::HashMap;
use std::time::Instant;

use kybernow_rules::steps::Stage;
use kybernow_ui::appli::{ConsoleAsk, Entry, Event, Key, Machine, Mode, Order, Titles, Ui, World};
use kybernow_ui::cristal::{Window, set_picture};
use kybernow_ui::textes::{tx, txv};
use kybernow_ui::vues::accueil::{Banner, Command, Computer, State, Title};
use kybernow_ui::vues::avis::{Notice, Row};
use kybernow_ui::vues::manette::Pad;
use kybernow_ui::vues::parcours::{Form, View};
use kybernow_ui::vues::{Place, Tint};

use crate::app::{Action, App, HostError, Layout, LendState, Nav, Online, Phase, Screen, Section, SessionId, SessionUi, Target};
use crate::i18n::tr;
use crate::model::{Borrowed, Host, Profile, PsConsole};
use crate::station_offer::{HomeBanner, RowState};

/// L'image de l'ordinateur, telle que les écrans la nomment.
pub fn picture_name(id: &str) -> String {
    format!("vue:{id}")
}

/// La première image de la session, pour la plongée.
const FIRST: &str = "vue:premiere";

pub struct Crystal {
    pub ui: Ui,
    /// La session que cette fenêtre montre ou montrait.
    session: Option<SessionId>,
    /// Ce que l'échec affiché dit, pour ne le remplacer que s'il change.
    told: Option<String>,
    /// La connexion est demandée ; la session n'existe pas encore.
    asked: bool,
    toast: Option<Instant>,
    /// Les sons à jouer (docs/sons.md) : la boucle de l'app les prend.
    pub sounds: Vec<&'static str>,
    /// Le réveil vient d'être demandé : l'app met un instant à le savoir.
    woke: f64,
    /// Les images déjà données, par ordinateur : où elles étaient en mémoire.
    given: HashMap<String, usize>,
    world: String,
    /// Un parcours de l'app a l'écran (`crystal_steps`).
    walking: bool,
    /// KyberNow Link OS : ce que le boîtier montre.
    boxed: Option<kybernow_ui::appli::boitier::Now>,
    ps: crate::crystal_ps::Seen,
    pub(crate) lend: crate::crystal_lend::Flow,
    pub live: crate::crystal_session::Flow,
    settings: crate::crystal_settings::Seen,
    pads: crate::crystal_pads::Seen,
    near: kybernow_ui::appli::NearSeen,
}

/// Le nouvel écran a-t-il de quoi montrer ce que l'app montre ? Le reste garde son dessin en attendant sa refonte.
pub fn owns(app: &App, session: Option<&SessionUi>) -> bool {
    match session {
        Some(s) if s.console.is_some() => crate::crystal_ps::owns(s),
        Some(s) => stage(s).is_some() || matches!(s.phase, Phase::Ending) || matches!(s.phase, Phase::Ended { error: Some(_) }),
        None => app.screen == Screen::Home || crate::crystal_os::page(app).is_some() || crate::crystal_steps::page(app).is_some() || crate::crystal_ps::open(app) || crate::crystal_lend::open(app) || crate::crystal_settings::open(app) || crate::crystal_pads::open(app),
    }
}

/// Ce qui attend une réponse par-dessus l'accueil.
fn notice(app: &App) -> Option<Notice> {
    if let Some(c) = &app.confirm {
        let (title, text, yes, _) = crate::ui::settings::confirm_texts(app, c);
        return Some(match c {
            crate::app::Confirm::Force { kind: crate::app::StationKind::Update, .. } => Notice::Busy { title },
            _ => Notice::Question { title, text, careful: matches!(c, crate::app::Confirm::Force { .. } | crate::app::Confirm::Remove { .. } | crate::app::Confirm::SignOut { .. } | crate::app::Confirm::RemovePsAccount { .. }), acts: vec![command("oui", yes, true), command("ferme", tx("link.start.common.cancel"), false)] },
        });
    }
    if let Some(n) = journal(app) { return Some(n) }
    if let Some(h) = app.admin_code.as_deref().and_then(|id| app.store.host(id)) {
        let url = kybernow_rules::address::admin_url(&h.address, h.port);
        let text = tr("Scannez ce QR code avec votre téléphone, sur le même réseau. Admin demande son mot de passe.", "Scan this QR code with your phone, on the same network. Admin asks for its password.");
        return Some(Notice::Scan { title: tr("Ouvrir Admin", "Open Admin").into(), text: text.into(), qr: crate::crystal_steps::qr(&url).unwrap_or_default(), acts: vec![command("ferme", crate::journal::done(), true)] });
    }
    if let Some(n) = &app.station_notice {
        let rows = n
            .rows
            .iter()
            .map(|r| {
                let h = app.store.host(&r.host);
                let off = app.live.get(&r.host).is_some_and(|l| l.online == Online::Offline);
                let c = Computer { id: r.host.clone(), name: r.name.clone(), state: if off { State::Offline } else { State::Online }, picture: h.filter(|h| app.images.contains_key(&h.id)).map(|h| picture_name(&h.id)), ..Computer::default() };
                let state = match &r.state {
                    RowState::Ready if off => Row::Said(tx("link.start.update.offlineToDoLater").into()),
                    RowState::Ready => Row::Ready,
                    RowState::Busy => Row::Running,
                    RowState::Done => Row::Done,
                    RowState::Refused(_) | RowState::Failed(_) => Row::Again(crate::station_offer::row_state_text(&r.state).unwrap_or_default()),
                };
                (c, state)
            })
            .collect();
        let version = n.rows.first().map(|r| r.version.clone()).unwrap_or_default();
        return Some(Notice::Stations { title: n.title(), text: n.text(), version, rows, main: n.main_label().map(Into::into), later: n.later_label().into() });
    }
    app.welcome.away.as_ref().map(|a| Notice::Away { name: a.name.clone() })
}

/// L'envoi du journal, partout sauf dans la page de la télé, qui le montre elle-même.
fn journal(app: &App) -> Option<Notice> {
    use crate::journal::JournalStep as J;
    let step = app.journal.as_ref().filter(|_| !crate::crystal_app::log_in_page(app))?;
    let title = crate::journal::title().to_string();
    if let J::Qr { url } = step {
        return Some(Notice::Scan { title, text: format!("{} {}", step.text(), crate::journal::encrypted_note()), qr: crate::crystal_steps::qr(url).unwrap_or_default(), acts: vec![command("ferme", crate::journal::done(), true)] });
    }
    let text = match step {
        J::SaveFailed { reason, .. } => format!("{} {reason}.", step.text()),
        J::Saved { path } => format!("{} {path}", step.text()),
        _ => step.text().to_string(),
    };
    // Pendant l'enregistrement, la fenêtre du bureau a la main.
    let acts = if matches!(step, J::Saving { .. }) { Vec::new() } else if step.downloadable().is_some() || step.retries() { vec![command("oui", step.button(), true), command("ferme", crate::journal::done(), false)] } else { vec![command("ferme", if step.busy() { tx("link.start.common.cancel") } else { crate::journal::done() }, !step.busy())] };
    Some(Notice::Question { title, text, acts, careful: false })
}

/// La réponse.
fn answer(app: &mut App, act: &str, value: &str) -> Vec<Action> {
    if app.confirm.is_some() {
        return app.activate(if matches!(act, "oui" | "majforce") { Target::ConfirmYes } else { Target::ConfirmNo });
    }
    if app.journal.is_some() {
        return if act == "oui" { app.activate(Target::JournalButton) } else { app.close_journal() };
    }
    if app.admin_code.take().is_some() { return Vec::new() }
    if let Some(n) = &app.station_notice {
        return match act {
            "majtout" => app.activate(Target::NoticeMain),
            "majun" => n.rows.iter().position(|r| r.host == value).map(|i| app.activate(Target::NoticeRow(i))).unwrap_or_default(),
            _ => app.activate(Target::NoticeLater),
        };
    }
    app.activate(match act {
        "compte" => Target::AwaySignIn,
        "creer" => Target::AwaySignUp,
        _ => Target::AwayLater,
    })
}

pub fn place(layout: Layout) -> Place {
    match layout {
        Layout::Desktop => Place::Desk,
        Layout::Handheld => Place::Deck,
        Layout::Tv => Place::Tv,
    }
}

pub fn command(act: &'static str, label: impl Into<String>, main: bool) -> Command {
    Command { act, label: label.into(), icon: "", main, off: false }
}

pub fn profile_index(p: Profile) -> Option<usize> {
    [Profile::Jeu, Profile::Bureau, Profile::Max, Profile::Auto].iter().position(|x| *x == p)
}

fn titles(app: &App, h: &Host) -> Titles {
    use crate::titles::Shown;
    match app.shelves.get(&h.id).copied().unwrap_or_default() {
        Shown::Hidden => Titles::Hidden,
        Shown::Reading => Titles::Reading,
        Shown::Empty => Titles::Empty,
        Shown::Ready | Shown::Look => Titles::Ready(
            app.titles
                .get(&h.id)
                .into_iter()
                .flatten()
                .enumerate()
                .map(|(rank, t)| Entry {
                    title: Title { id: t.id.clone(), name: t.name.clone(), source: t.source_name.clone(), app: !t.game, favourite: t.favourite, cover: t.image.clone(), initials: t.initials.clone(), tone: t.tone, when: t.when.clone() },
                    source: t.source.clone(),
                    big: None,
                    opened: t.opened,
                    rank,
                })
                .collect(),
        ),
    }
}

fn station_banner(app: &App, h: &Host) -> Option<Banner> {
    let t = |k: &str, v: &[(&str, &str)]| txv(&format!("link.start.update.{k}"), v);
    let later = command("plustard", tx("link.home.update.later"), false);
    let b = |kind: &'static str, title: String, text: String, acts: Vec<Command>| Some(Banner { kind, title, text, acts });
    match app.home_banner(&h.id) {
        Some(HomeBanner::Update(v)) => b("dispo", t("kybernowStationIsAvailable", &[("v", &v)]), if app.live.get(&h.id).is_some_and(|l| l.online == Online::Away) { tr("Il sera injoignable quelques minutes, le temps de l'installer.", "It will be unreachable for a few minutes while it installs.").into() } else { t("aboutAMinute", &[]) }, vec![command("majstation", tx("link.home.update.action"), true), later]),
        Some(HomeBanner::Setup(v)) => b("inst", t("kybernowStationIsAvailable", &[("v", &v)]), t("itInstallsOnTheComputer", &[]), vec![later]),
        Some(HomeBanner::Away(v)) => b("loin", t("kybernowStationIsAvailable", &[("v", &v)]), t("itCantBeInstalledWhile", &[]), vec![later]),
        Some(HomeBanner::Busy) => b("cours", t("updatingTheStation", &[]), t("willBeBackInAbout", &[("n", &h.name)]), Vec::new()),
        Some(HomeBanner::Failed(m)) => b("echec", t("theUpdateDidntGoThrough", &[]), m, vec![command("majstation", tx("link.home.retry"), true)]),
        None if app.paired_banner(&h.id) => b("apres", tx("link.start.accountHint.findItAwayFromHomeAnd").into(), String::new(), vec![command("comptebandeau", app.connect_label(), true), command("comptetard", tx("link.start.common.later"), false)]),
        None => None,
    }
}

fn host(app: &App, h: &Host) -> Machine {
    let live = app.live.get(&h.id);
    let online = live.map(|l| l.online).unwrap_or_default();
    let error = live.and_then(|l| l.error);
    let lent = live.and_then(|l| l.lend_view.as_ref()).filter(|v| v.lent());
    // Celle qui se ferme ne se montre plus : « Se connecter » attend qu'elle ait fini.
    let session = app.session_of_host(&h.id).filter(|s| s.phase != Phase::Ending);
    let updating = app.home_banner(&h.id) == Some(HomeBanner::Busy);
    let mut state = match (lent, online) {
        (Some(v), _) => {
            let line = v.lent_line().unwrap_or_default();
            State::Lent(v.taking_back(crate::model::now_secs()).map_or(line.clone(), |t| format!("{line} · {t}")))
        }
        (None, _) if updating => State::Working(tx("link.start.update.updatingTheStation").into()),
        // Une mise à jour l'attend : sa tuile le dit, sans qu'il faille le choisir.
        (None, Online::Online) if app.store.selected.as_deref() != Some(&h.id) && matches!(app.home_banner(&h.id), Some(HomeBanner::Update(_))) => State::Known(format!("{} · {}", tx("link.home.states.online"), tx("link.start.update.update"))),
        (None, Online::Online) => State::Online,
        (None, Online::Away) => State::Away,
        (None, Online::Offline) => State::Offline,
        (None, Online::Unknown) => State::Searching,
    };
    let computer = || command("reglages", tx("link.home.computer"), false);
    let mut commands = Vec::new();
    if let Some(v) = lent {
        if v.taking_back(crate::model::now_secs()).is_some() {
            commands = vec![command("reprendretout", tr("Reprendre tout de suite", "Take back now"), true), computer()];
        }
    } else if session.is_some() {
        commands = vec![command("afficher", tx("link.home.showSession"), true), computer()];
    } else if online == Online::Offline && !h.can_wake() {
        commands = vec![Command { icon: "update", ..command("sonder", tx("link.home.retry"), true) }, computer()];
    } else if online != Online::Offline && app.host_watch_only(&h.id) {
        commands = vec![Command { off: app.watch_waiting(&h.id), ..command("regarder", crate::app::watch_word(), true) }, computer()];
    } else if online != Online::Offline && app.watch_in_menu(&h.id) {
        commands = vec![command("connecter", tx("link.home.connect"), true), Command { off: app.watch_waiting(&h.id), ..command("regarder", crate::app::watch_word(), false) }, computer()];
    }
    // Prêter : à côté de « Se connecter », quand sa Station le permet.
    if session.is_none() && online != Online::Offline && !app.host_watch_only(&h.id) && let Some(c) = crate::crystal_lend::offer(app, h) {
        if commands.is_empty() { commands = vec![command("connecter", tx("link.home.connect"), true), computer()] }
        commands.insert(1, c);
    }
    // Un autre appareil est en session : la reprendre ici sans rien fermer, ou prendre la main.
    let mut display = crate::ui::home::display_line(app, h);
    let there = app.near.there(&h.id).filter(|_| lent.is_none() && session.is_none() && matches!(online, Online::Online | Online::Away) && !app.host_watch_only(&h.id));
    // À bout de bras aussi, la ligne sous le nom le dit.
    if (there.is_some() || app.near.bringing(&h.id)) && matches!(state, State::Online | State::Away) { state = State::Known(state.text()) }
    if app.near.bringing(&h.id) {
        display = there.and_then(|t| t.name.as_deref()).map_or_else(|| kybernow_ui::near::word("bring_sent", &[]), |n| txv("session.addDisplay.requestSentTo", &[("n", n)]));
        commands = vec![command("stopreprend", tx("session.addDisplay.cancel"), true), computer()];
    } else if let Some(t) = there {
        if let Some(n) = &t.name { display = kybernow_ui::near::word("on", &[("device", n)]) }
        commands.retain(|c| !matches!(c.act, "connecter" | "reglages"));
        commands.insert(0, command("connecter", tx("session.openElsewhere.takeBackControl"), false));
        commands.insert(0, command("reprendreici", kybernow_ui::near::word("bring", &[]), true));
        commands.push(computer());
    }
    let keeps_profiles = commands.iter().any(|c| c.act == "connecter" || c.act == "afficher");
    let picture = app.images.contains_key(&h.id).then(|| picture_name(&h.id));
    let os = [h.os.as_deref(), app.origin(&h.id)].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    Machine {
        takes_display: app.near_free() && lent.is_none() && app.near.follows(&h.id) && live.is_some_and(|l| app.near.adds_here(&h.id, l.near)),
        id: h.id.clone(),
        name: h.name.clone(),
        os,
        display,
        state,
        profile: (!h.settings.custom()).then(|| profile_index(h.settings.profile)).flatten(),
        thumb: picture.clone(),
        picture,
        titles: titles(app, h),
        looks: (app.shelves.get(&h.id) == Some(&crate::titles::Shown::Look)).then(|| txv("link.titles.inviteT", &[("personne", &h.name)])),
        commands,
        keeps_profiles,
        problem: error.filter(|_| lent.is_none()).map(|e| e.text().to_string()),
        banner: station_banner(app, h),
        tint: if h.tint == "glacier" { Tint::Glacier } else { Tint::Spectre },
        ..Machine::default()
    }
}

fn borrowed(app: &App, b: &Borrowed) -> Machine {
    let live = app.lend_live.get(&b.id);
    let state = live.and_then(|l| l.state);
    let busy = app.borrow.busy && app.borrow.id == b.id;
    let label = |s: LendState| s.label().to_string();
    let mut commands = vec![Command { off: busy || !state.is_none_or(LendState::borrowable), ..command("emprunter", crate::ui::home::borrow_label(app, b), true) }];
    commands.push(if busy && app.borrow.waiting { command("annuleremprunt", tr("Annuler", "Cancel"), false) } else { command("retirer", tr("Retirer cet ordinateur", "Remove this computer"), false) });
    let display = if busy {
        if app.borrow.waiting { crate::app::waiting_for(&b.host) } else { format!("{}…", tr("Préparation de l'ordinateur", "Preparing the computer")) }
    } else {
        crate::crystal_lend::line(app, b)
    };
    Machine {
        id: b.id.clone(),
        name: b.title(),
        os: b.computer.clone(),
        display,
        state: match state {
            Some(LendState::Offline) => State::Offline,
            Some(s) if s.borrowable() => State::Known(label(s)),
            Some(s) => State::Trouble(label(s)),
            None if app.lend_refused.contains(&b.id) => State::Trouble(crate::i18n::core_text("lend.bad_credentials", &[])),
            None => State::Searching,
        },
        commands,
        problem: app.borrow.message.clone().filter(|_| app.borrow.id == b.id && !busy),
        ..Machine::default()
    }
}

fn console(app: &App, c: &PsConsole) -> Machine {
    use crate::ps::PsState;
    let live = app.ps_live(&c.host_id);
    let (_, label, _) = app.ps_main_action(c);
    let mut commands = vec![Command { off: live.waking.is_some(), ..command("jouer", label, true) }];
    let (account, many) = app.ps_account_of(c);
    if many {
        commands.push(command("comptesuivant", account, false));
    }
    commands.push(command("consolereglages", tr("Réglages", "Settings"), false));
    let game = live.running_app.as_ref().filter(|g| !g.is_empty());
    Machine {
        id: format!("{}{}", crate::ps::SELECTED, c.host_id),
        name: c.name.clone(),
        os: c.model.clone(),
        display: game.cloned().unwrap_or_default(),
        state: if live.waking.is_some() { State::Waking(None) } else if live.state == PsState::Offline { State::Offline } else { State::Known(live.state.label().to_string()) },
        commands,
        problem: app.ps.message.as_ref().filter(|(id, _)| id.eq_ignore_ascii_case(&c.host_id)).map(|(_, m)| m.clone()),
        console: true,
        ..Machine::default()
    }
}

/// Les réglages que la recherche sait ouvrir, avec leur rubrique.
fn places(app: &App) -> Vec<(&'static str, &'static str, &'static str)> {
    const COMPUTER: [(&str, &str); 10] = [
        ("image", "codec debit couleurs transport adaptatif def agrandir nettete hz sync vus garder"),
        ("son", "voies micro camera"),
        ("commandes", "souris stylet immersif menu presse"),
        ("connexion", "reconnexion"),
        ("ecrans", "virtuel jeudef hdrpc gamma sonpc qualite essai"),
        ("veille", "reveil reveilpar reveille eveille inactives demarrer"),
        ("apps", "ouvrir fermer saufbureau titres titresinv"),
        ("invites", "partage"),
        ("videos", "enreg gardervid dossier"),
        ("maj", "version canal relance"),
    ];
    const APP: [(&str, &str); 6] = [("general", "langue apparence accueil"), ("appareil", "quelmicro echo batterie"), ("raccourcis", "rappel"), ("playstation", "psn consoles"), ("majapp", "canalapp"), ("apropos", "journal")];
    let of = |page: &'static str, l: &[(&'static str, &'static str)]| l.iter().flat_map(|(s, k)| k.split(' ').map(|k| (page, *s, k)).collect::<Vec<_>>()).collect::<Vec<_>>();
    let mut l = if app.selected().is_some() { of("computer", &COMPUTER) } else { Vec::new() };
    l.extend(of("settings", &APP));
    l
}

/// Ceux que l'ordinateur choisi et cet appareil ont : les lignes de leurs pages, et rien d'autre. Tant que sa Station n'a pas
/// été lue, ce qu'elle seule connaît se propose ; le gamma du HDR, seulement face à Windows. Si elle ne peut pas l'être, non.
pub(crate) fn search(app: &App) -> Vec<(&'static str, &'static str, &'static str)> {
    let rows = |l: &[kybernow_ui::vues::reglages::Section]| l.iter().flat_map(|s| s.rows.iter().map(|r| (s.key, r.key))).collect::<std::collections::HashSet<_>>();
    let host = app.selected();
    let theirs = host.map(|h| rows(&crate::crystal_settings::computer(app, h).sections)).unwrap_or_default();
    let ours = rows(&crate::crystal_app::settings(app).sections);
    let desk = host.and_then(|h| app.desks.get(&h.id));
    let read = desk.is_some_and(|d| d.read());
    let shut = host.is_some_and(|h| kybernow_ui::computer_page::unreadable(app.live.get(&h.id).and_then(|l| l.rights.as_ref()), desk.unwrap_or(&Default::default())));
    let windows = host.is_some_and(|h| h.os.as_deref().is_none_or(|o| o.starts_with("Windows")));
    places(app).into_iter().filter(|(page, section, key)| match *page {
        "computer" if shut && matches!(*section, "ecrans" | "veille" | "apps" | "invites" | "videos") || shut && *key == "canal" => false,
        "computer" if !read && matches!(*section, "ecrans" | "veille" | "apps" | "invites" | "videos" | "maj") => *key != "gamma" || windows,
        "computer" => theirs.contains(&(*section, *key)),
        _ => ours.contains(&(*section, *key)),
    }).collect()
}

/// Une rubrique que la recherche connaît.
fn known(app: &App, key: &str) -> &'static str {
    places(app).into_iter().map(|s| s.1).find(|s| *s == key).unwrap_or("")
}

/// Ce qui désigne un ordinateur du réseau : son empreinte et son adresse, jamais son rang.
fn neighbour(f: &crate::app::Found) -> String {
    format!("{}@{}:{}", f.fingerprint.as_deref().unwrap_or_default(), f.address, f.port)
}

/// Ce que l'app sait, pour les nouveaux écrans.
pub fn world(app: &App) -> World {
    let mut machines: Vec<Machine> = app.store.hosts.iter().map(|h| host(app, h)).collect();
    machines.extend(app.store.borrowed.iter().map(|b| borrowed(app, b)));
    machines.extend(app.store.ps_consoles.iter().map(|c| console(app, c)));
    // Ce qui répond sur le réseau et n'est pas encore à soi : sa tuile ouvre l'ajout.
    let near = |id: String, name: &str, console: bool| Machine { id, name: name.into(), state: State::Known(tr("Sur le réseau", "On your network").into()), door: true, console, ..Machine::default() };
    if !machines.is_empty() {
        machines.extend(app.new_found().iter().map(|f| near(format!("trouve:{}", neighbour(f)), &f.name, false)));
        machines.extend(app.new_ps_found().iter().map(|f| near(format!("console:{}", f.host_id), &f.name, true)));
    }
    // Les réglages ne se calculent que page ouverte, ou recherche ouverte (`sync`).
    let open = crate::crystal_settings::open(app);
    let own = (open && app.settings_global).then(|| crate::crystal_app::settings(app)).unwrap_or_else(|| crate::crystal_app::names(app));
    let sheets = app.selected().filter(|_| open && !app.settings_global).map(|h| (h.id.clone(), crate::crystal_settings::computer(app, h))).into_iter().collect();
    let handheld = if open && app.settings_global && app.layout == Layout::Handheld { crate::crystal_app::handheld(app, &own) } else { Default::default() };
    let update = match &app.update {
        crate::app::UpdateState::Available { version, .. } => Some(version.clone()),
        _ => None,
    };
    World { machines, lists: Vec::new(), console: None, account: app.store.accounts.first().map(|a| (a.account.name.clone(), a.account.email.clone())), more_accounts: app.store.accounts.iter().skip(1).map(|a| (a.label(), a.relay_label())).collect(), recent: app.store.app.recent.clone(), update, card: app.account_card_visible(), notice: notice(app), playstation: crate::crystal_ps::world(app), sheets, app: own, handheld, pads: crate::crystal_pads::pads(app), ..World::default() }
}

/// Ce qui change l'accueil, en une ligne : sans changement, rien n'est refait.
fn mark(w: &World) -> String {
    format!("{w:?}")
}

/// Où en est la connexion ; plus rien une fois la première image montrée. Le lien établi n'en est pas une.
pub fn stage(s: &SessionUi) -> Option<Stage> {
    Some(match &s.phase {
        _ if s.opened_at.is_some() => return None,
        Phase::Preparing => Stage::Preparing,
        Phase::Connecting | Phase::Reconnecting { .. } => Stage::Connecting,
        Phase::FirstImages | Phase::Streaming => Stage::FirstImages,
        Phase::StationRestarting => Stage::Restarting,
        _ => return None,
    })
}

impl Crystal {
    /// `size` : l'écran, en points.
    pub fn new(app: &App, size: (f32, f32), now: f64) -> Crystal {
        let mut c = Crystal { ui: Ui::new(place(app.layout), size, World::default()), session: None, told: None, asked: false, toast: None, sounds: Vec::new(), woke: 0.0, given: HashMap::new(), world: String::new(), walking: false, boxed: None, ps: Default::default(), lend: Default::default(), live: Default::default(), settings: Default::default(), pads: Default::default(), near: Default::default() };
        c.give_pictures(app);
        let w = world(app);
        c.world = mark(&w);
        let at = app.store.selected.as_deref().and_then(|id| w.machines.iter().position(|m| m.id == id)).unwrap_or(0);
        c.ui = Ui::starting_at(place(app.layout), size, w, at);
        c.ui.reduced = app.reduce_motion;
        c.ui.set_dark(!app.light());
        c.ui.at(now);
        c.ui.dawn();
        c
    }

    fn give_pictures(&mut self, app: &App) {
        // Réduites faute de place, elles se montrent de nouveau en grand.
        for n in kybernow_ui::cristal::wanted_pictures() {
            if let Some(id) = n.strip_prefix("vue:") { self.given.remove(id); }
        }
        for (id, p) in &app.images {
            let at = p.data().as_ptr() as usize;
            if self.given.insert(id.clone(), at) != Some(at) {
                set_picture(&picture_name(id), Some(p.clone()));
            }
        }
        self.given.retain(|id, _| {
            let kept = app.images.contains_key(id);
            if !kept {
                set_picture(&picture_name(id), None);
            }
            kept
        });
    }

    /// Met l'écran d'accord avec l'app. `session` : celle de cette fenêtre.
    pub fn sync(&mut self, app: &App, session: Option<&SessionUi>, now: f64) {
        self.ui.at(now);
        self.ui.reduced = app.reduce_motion;
        self.ui.set_dark(!app.light());
        self.ui.os = app.is_os();
        kybernow_ui::vues::dispo::window_follows(app.multi_screens());
        kybernow_ui::vues::dispo::upscales(app.machine.upscales);
        // La légende parle de la manette en main ; à la télécommande (CEC), celle des maquettes de la télé.
        self.ui.pad = match app.layout {
            Layout::Desktop => None,
            Layout::Handheld => Some(app.pads.first().map_or(Pad::Deck, |p| Pad::of(&p.name, 0))).map(|p| if p == Pad::Xbox { Pad::Deck } else { p }),
            Layout::Tv => app.pads.first().map(|p| Pad::of(&p.name, 0)),
        };
        // En session, l'accueil ne se voit pas : il se refait au retour.
        let away = session.is_some() && self.ui.in_session();
        if !away { self.give_pictures(app) }
        let boxed = !away && crate::crystal_os::sync(&mut self.ui, app, &mut self.boxed);
        if !away {
            let mut w = world(app);
            if self.ui.searches() { w.settings = search(app) }
            if let Some((id, said)) = crate::crystal_lend::said(app, &self.lend) && let Some(m) = w.machines.iter_mut().find(|m| m.id == id) { m.said = Some(said) }
            let m = mark(&w);
            if m != self.world {
                self.world = m;
                self.ui.set_world(w);
            }
        }
        if let Some((text, at)) = &app.toast && self.toast != Some(*at) {
            self.toast = Some(*at);
            if at.elapsed().as_secs() < 4 {
                if away { crate::crystal_session::say(&mut self.ui, "", text) } else { self.ui.say("info", text.clone()) }
            }
        }
        if let Some((id, answers)) = &app.reread { self.ui.reread(id, *answers) }
        // Le réveil demandé d'ici : l'app dit quand il a répondu, ou qu'elle n'attend plus.
        // La demande encore à l'écran n'est pas un réveil sans réponse.
        let asks = self.ui.orders.iter().any(|o| matches!(o, Order::Wake { .. }));
        if let Some(id) = self.ui.waking().filter(|_| !asks).map(str::to_string) {
            let awake = app.live.get(&id).is_some_and(|l| matches!(l.online, Online::Online | Online::Away));
            if awake || !app.is_waking(&id) && now - self.woke > 1500.0 {
                self.ui.answered(awake);
            }
        }
        match session {
            // Fermée faute d'activité : la même page pour tous, avant celle du prêt ou du partage.
            Some(s) if s.idle_end.is_some() && matches!(s.phase, Phase::Ended { .. }) => self.follow(app, s),
            Some(s) if s.console.is_some() => crate::crystal_ps::follow(&mut self.ui, app, s, &self.ps),
            Some(s) if s.borrow.is_some() => {
                self.session = Some(s.id);
                crate::crystal_lend::follow(&mut self.ui, s, &mut self.lend);
            }
            Some(s) => self.follow(app, s),
            None if boxed => self.told = None,
            // Les manettes, par-dessus la page d'où elles s'ouvrent.
            None if crate::crystal_pads::open(app) => {}
            None if crate::crystal_settings::sync(&mut self.ui, app, &mut self.settings) => (self.told, self.session, self.walking) = (None, None, false),
            None if crate::crystal_lend::sync(&mut self.ui, app, &mut self.lend) => (self.told, self.session, self.walking) = (None, None, false),
            None if self.steps(app) => self.told = None,
            None => {
                crate::crystal_ps::left(&mut self.ui, app, self.asked);
                self.home(app);
                crate::crystal_ps::sync(&mut self.ui, app, &mut self.ps);
                self.ui.follow_near(&app.near, &mut self.near, app.near_free());
            }
        }
        if session.is_some_and(|s| s.near.is_some()) && let Some(t) = app.near_leaving_text() { self.ui.display_leaves(t) }
        if let Some(s) = session.filter(|s| s.near.is_none()) { crate::crystal_session::sync(&mut self.ui, app, s, &mut self.live) }
        if session.is_none() && !boxed { crate::crystal_pads::sync(&mut self.ui, app, &mut self.pads) }
        self.asked = false;
    }

    fn follow(&mut self, app: &App, s: &SessionUi) {
        // Finie d'ailleurs : tant que l'on ne sait pas si l'ordinateur est prêté, rien ne change à l'écran, et rien ne se demande.
        let waits = s.lend_wait.is_some_and(|t| Instant::now() < t);
        self.ui.suspend(waits);
        if waits { return }
        // Quitter se voit tout de suite : le bloc se referme pendant que l'ordinateur rend ses écrans.
        if s.phase == Phase::Ending {
            if self.session.take_if(|id| *id == s.id).is_some() { self.leave() }
            return;
        }
        // La session est passée ailleurs, ou n'est pas venue. La page se refait une fois ; ses mots changent sur place.
        if s.passed() && let Phase::Ended { error: Some(e) } = &s.phase {
            let (v, f) = failure(app, s, e);
            let here = self.told.is_some() && self.session == Some(s.id) && self.ui.step() == Some(v);
            (self.told, self.session) = (Some(e.clone()), Some(s.id));
            if !here { self.ui.failed(v, f, false) } else { self.ui.reword_step(f.told) }
            return;
        }
        if let Phase::Ended { error: Some(e) } = &s.phase {
            if self.told.as_ref() != Some(e) || self.session != Some(s.id) {
                self.told = Some(e.clone());
                self.session = Some(s.id);
                let (v, f) = failure(app, s, e);
                self.ui.failed(v, f, s.idle_end.is_none() && !s.elsewhere);
            }
            return;
        }
        self.told = None;
        if let Some(st) = stage(s) {
            if let Some(right) = s.near {
                if self.ui.display_of().is_none() { self.ui.start_display(s.host.clone(), right) }
            } else if self.ui.mode != Mode::Connecting || self.session.is_some_and(|id| id != s.id) {
                self.ui.connecting_as(&s.host, &s.name);
            }
            self.session = Some(s.id);
            self.ui.stage(st);
        } else if matches!(s.phase, Phase::Streaming) {
            self.session = Some(s.id);
            if self.ui.backdrop.is_none() && self.ui.mode == Mode::Connecting && let Some(p) = &s.first_picture {
                set_picture(FIRST, Some((**p).clone()));
                self.ui.backdrop = Some(FIRST.into());
            }
            self.ui.first_image();
        }
    }

    /// Un parcours ouvert dans l'app : sa page. Vrai : l'écran est à lui.
    fn steps(&mut self, app: &App) -> bool {
        let Some((v, f)) = crate::crystal_steps::page(app) else {
            if std::mem::take(&mut self.walking) { self.ui.leave_steps() }
            return false;
        };
        self.walking = true;
        if self.ui.step() != Some(v) {
            let back = self.ui.step().is_some_and(|w| w > v);
            if let View::A9 = v && let Some(id) = app.store.selected.as_deref() { self.ui.select(id) }
            self.ui.show_step(v, f, back);
            return true;
        }
        // Ce qui vient d'être tapé n'est pas encore à l'app : la page l'attend.
        if self.ui.orders.iter().any(|o| matches!(o, Order::Typed(_))) { return true }
        let Some(old) = self.ui.step_form() else { return true };
        // Ce qui ne regarde que l'écran reste : un mot de passe montré, un détail déplié, la qualité choisie.
        let failed = old.error.is_empty() && !f.error.is_empty();
        let f = Form { reveal: old.reveal, detail: old.detail, quality: old.quality, ..f };
        let error = f.error.clone();
        *old = f;
        if failed { self.ui.step_failed(error) }
        true
    }

    /// La fin voulue d'une session : le bloc se referme. Une annulation ou un échec : l'accueil, tout de suite.
    fn leave(&mut self) {
        if self.ui.in_session() { self.ui.session_over() } else { self.ui.go_home() }
    }

    fn home(&mut self, app: &App) {
        self.ui.suspend(false);
        self.told = None;
        if self.session.take().is_some() {
            self.leave();
        } else if self.ui.mode == Mode::Connecting && !self.asked && app.opening.is_none() && app.near.opening.is_none() && !self.ui.orders.iter().any(|o| matches!(o, Order::BecomeDisplay { .. } | Order::Answer(..))) {
            self.ui.go_home();
        }
        if let Some(id) = app.store.selected.as_deref() {
            if self.ui.mode == Mode::Home { self.ui.select(id) }
        }
        // Aucun ordinateur : la page qui aide à en trouver un.
        let empty = self.ui.world.machines.is_empty();
        if empty && !matches!(self.ui.mode, Mode::Journey | Mode::Connecting | Mode::Session | Mode::Console | Mode::Lend) || empty && matches!(self.ui.step(), Some(View::V0 | View::V1)) {
            let near = app.new_found();
            let v = if near.is_empty() { View::V0 } else { View::V1 };
            // Le bouton vise l'ordinateur nommé : un autre à sa place refait la page.
            let found: Vec<_> = near.first().map(|f| kybernow_ui::vues::accueil::Computer { id: f.key(), name: f.name.clone(), ..Default::default() }).into_iter().collect();
            if self.ui.step() != Some(v) || self.ui.step_form().is_some_and(|f| f.found.first().map(|c| &c.id) != found.first().map(|c| &c.id)) {
                self.ui.show_step(v, Form { name: near.first().map_or(String::new(), |f| f.name.clone()), found, account_relay: app.last_relay().unwrap_or("share.kybernow.app").to_string(), ..Form::default() }, false);
            }
        } else if !empty && self.ui.mode == Mode::Journey {
            self.ui.leave_steps();
        }
    }

    /// Une touche de manette, ou une touche du clavier qui y ressemble.
    pub fn nav(&mut self, app: &mut App, n: Nav, win: &mut Window, now: f64) -> Vec<Action> {
        // Un clavier à l'écran, ou les réglages d'un boîtier : X, Y et Start sont à lui.
        if let Some(b) = pad_button(n) {
            if self.ui.case.is_some() {
                self.ui.case_button(b);
                return Vec::new();
            }
            if self.ui.typing_button(b) { return Vec::new() }
            if self.ui.mode == Mode::Settings {
                self.ui.pad_button(b, win);
                return Vec::new();
            }
        }
        // Pendant l'essai d'une manette, ses boutons s'allument, sans rien piloter.
        if self.ui.trying_pad() { return Vec::new() }
        // Une touche attendue par les réglages d'une console : Échap et Effacement ont leur sens à eux.
        if crate::crystal_ps::takes_input(app) { return app.nav(n) }
        let key = match n {
            Nav::Up => Key::Up,
            Nav::Down => Key::Down,
            Nav::Left => Key::Left,
            Nav::Right => Key::Right,
            Nav::Ok => Key::Enter,
            Nav::Back => Key::Escape,
            Nav::Erase => Key::Back,
            Nav::Char(c) => {
                self.ui.event(Event::Text(c.to_string()), win, now);
                return Vec::new();
            }
            // Les raccourcis de la manette, sur l'accueil seulement (docs/link-ui.md).
            Nav::Options | Nav::Add | Nav::Join | Nav::Menu | Nav::PrevTab | Nav::NextTab => return if self.ui.mode == Mode::Home { app.nav(n) } else { Vec::new() },
        };
        self.ui.remote = app.by_pad || app.layout != Layout::Desktop;
        self.ui.event(Event::Key { key, ctrl: false, shift: false, repeat: false }, win, now);
        Vec::new()
    }

    /// L'écran n'a plus rien à dessiner : la session a la place.
    pub fn gone(&self) -> bool {
        self.ui.in_session() && matches!(self.ui.block.phase(), kybernow_rules::block::Phase::Gone)
    }

    /// Ce que l'écran a demandé, dans les mots de l'app.
    pub fn orders(&mut self, app: &mut App, session: Option<SessionId>) -> Vec<Action> {
        let mut acts = Vec::new();
        for o in std::mem::take(&mut self.ui.orders) {
            if let Order::Sound(s) = o {
                self.sounds.push(s);
                continue;
            }
            // Se reconnecter pendant que la session d'avant finit : la demande part dès qu'elle est finie.
            if let Order::Connect { machine, .. } = &o && app.sessions.iter().any(|s| s.host == *machine && matches!(s.phase, Phase::Ending)) {
                self.asked = true;
                self.ui.orders.push(o);
                continue;
            }
            self.asked |= matches!(o, Order::Connect { .. } | Order::BecomeDisplay { .. } | Order::Answer(..) | Order::Console(ConsoleAsk::Play { .. }));
            // L'app garde peut-être autre chose que ce que l'écran vient de changer : il le relit.
            if let Some(a) = crate::crystal_session::obey(&mut self.ui, app, session, &o, &mut self.live) {
                acts.extend(a);
                continue;
            }
            if let Some(a) = crate::crystal_ps::obey(&mut self.ui, app, session, &o, &mut self.ps).or_else(|| crate::crystal_lend::obey(&mut self.ui, app, session, &o, &mut self.lend)) {
                self.world.clear();
                acts.extend(a);
                continue;
            }
            // Les réglages et les manettes : l'écran relit ce que l'app a gardé.
            if let Some(a) = settings(&mut self.ui, app, &o) {
                self.world.clear();
                acts.extend(a);
                continue;
            }
            if matches!(o, Order::Wake { .. }) {
                self.woke = self.ui.now();
            }
            // Un parcours : ce qui se tape va à l'app, qui le garde ; la qualité choisie part avec la demande.
            let form = self.ui.step_form().cloned();
            match (&o, form.filter(|_| self.walking)) {
                (Order::Typed(field), Some(f)) => crate::crystal_steps::typed(app, field, &f),
                (Order::Step { act, value }, Some(f)) => acts.extend(crate::crystal_steps::obey(app, act, value, f.quality)),
                (Order::Step { act, .. }, _) if act == "choisir" => {
                    let at = self.ui.step_form().and_then(|f| f.found.first()).and_then(|c| app.found_at(&c.id));
                    acts.extend(at.map(|i| app.activate(Target::Found(i))).unwrap_or_default())
                }
                _ => acts.extend(obey(app, session, o)),
            }
        }
        acts.extend(crate::crystal_lend::put(app, &mut self.lend));
        if session.is_some() || !crate::crystal_pads::open(app) { acts.extend(crate::crystal_ps::put(&mut self.ui, app, session, &mut self.ps)) }
        acts.extend(crate::crystal_session::put(&mut self.ui, app, session, &mut self.live));
        if session.is_none() {
            acts.extend(crate::crystal_pads::put(&mut self.ui, app, &mut self.pads));
            acts.extend(crate::crystal_settings::poll(&self.ui, app));
            acts.extend(crate::crystal_app::left_log(app));
        }
        acts
    }
}

/// Le bouton de la manette derrière un raccourci de l'accueil.
fn pad_button(n: Nav) -> Option<kybernow_ui::vues::manette::Button> {
    use kybernow_ui::vues::manette::Button;
    Some(match n { Nav::Add => Button::X, Nav::Options => Button::Y, Nav::Menu => Button::Start, _ => return None })
}

/// L'échec, et la page qui le dit.
fn failure(app: &App, s: &SessionUi, error: &str) -> (View, Form) {
    let mut chars = error.chars();
    let said = chars.next().map_or(String::new(), |c| c.to_uppercase().chain(chars).collect());
    let mut f = Form { name: s.name.clone(), others: app.sessions.len() > 1, ..Form::default() };
    let t = |k: &str| tx(&format!("link.start.{k}")).to_string();
    let tell = |mut f: Form, title: String, lead: String, acts: Vec<Command>, journal: bool| {
        f.told = Some(kybernow_ui::vues::parcours::Told { title: title.trim_end_matches('.').to_string(), lead, acts, journal });
        (View::E1, f)
    };
    let home = || command("accueil", if app.sessions.len() > 1 { t("common.close") } else { t("common.backToHome") }, false);
    // Fermée faute d'activité : ni une panne, ni un refus. « Revenir » refait la même connexion.
    if let Some(e) = &s.idle_end {
        let back = e.come_back.clone().map(|w| command("relier", w, true));
        let close = if e.come_back.is_some() { home() } else { command("accueil", t("common.close"), true) };
        return tell(f, e.text.clone(), String::new(), back.into_iter().chain([close]).collect(), false);
    }
    // Partie ailleurs : elle se reprend d'un geste ; l'autre ne répond plus, il n'y a personne à qui demander.
    if let Some(to) = &s.gone_to {
        // Elle a pu passer depuis chez un troisième appareil.
        let there = app.near.there(&s.host);
        let to = there.and_then(|t| t.name.as_ref()).unwrap_or(to);
        let back = if there.is_some() { kybernow_ui::near::word("bring", &[]) } else { tx("session.openElsewhere.takeBackControl").into() };
        return tell(f, txv("session.continueOn.theSessionContinuesOn", &[("n", to)]), said, vec![command("reprendreici", back, true), home()], false);
    }
    if s.not_passed {
        return tell(f, kybernow_ui::near::word("on_hold", &[]), said, vec![command("relier", tx("session.openElsewhere.takeBackControl"), true), home()], false);
    }
    if s.elsewhere {
        return tell(f, txv("session.openElsewhere.theSessionOnHasEnded", &[("n", &s.name)]), said, vec![command("relier", tx("session.openElsewhere.takeBackControl"), true), home()], false);
    }
    // Un écran en plus : la raison, et rien à relancer d'ici.
    if s.near.is_some() { return tell(f, said, String::new(), vec![Command { main: true, ..home() }], false) }
    // Un partage : la phrase de l'hôte, ou celle de la demande.
    if s.guest.is_some() {
        return tell(f, said, String::new(), vec![command("joindre", tx("link.start.join.joinWithACode"), true), home()], false);
    }
    if s.opened_at.is_some() {
        return tell(f, t("sessionStopped.theSessionStopped"), said, vec![command("relier", tx("link.start.sessionStopped.resume"), true), home()], true);
    }
    let live = app.live.get(&s.host);
    f.name = s.name.clone();
    match (live.and_then(|l| l.error), live.map(|l| l.online)) {
        (Some(HostError::PasswordRefused), _) => return (View::X4, f),
        (Some(HostError::Reinstalled), _) => return tell(f, txv("link.start.reinstalled.thisDeviceNoLongerRecognises", &[("n", &s.name)]), t("reinstalled.thatsNormalIfYouReinstalled"), vec![command("redemande", tx("link.start.passwordChanged.askForAccessWithA"), true), home()], false),
        (None, Some(Online::Offline)) => return (if app.store.host(&s.host).is_some_and(Host::can_wake) { View::X2 } else { View::X1 }, f),
        _ => {}
    }
    if s.restarted {
        return (View::X3, f);
    }
    tell(f, tr("La connexion a échoué", "The connection failed").into(), said, vec![command("relier", tx("link.home.retry"), true), home()], true)
}

fn select(app: &mut App, id: &str) {
    if app.store.selected.as_deref() != Some(id) {
        app.store.selected = Some(id.to_string());
    }
}

/// Ce que demandent les pages de réglages et des manettes ; `None` : l'ordre est à quelqu'un d'autre.
fn settings(ui: &mut Ui, app: &mut App, o: &Order) -> Option<Vec<Action>> {
    use crate::{crystal_app, crystal_settings};
    use kybernow_ui::appli::{Change, Value};
    Some(match o {
        Order::Settings(Change::Opened { .. }) => Vec::new(),
        Order::Settings(Change::Closed) => if crystal_settings::open(app) { app.back() } else { Vec::new() },
        Order::Settings(Change::Set { computer: Some(id), key, value }) => crystal_settings::set(app, id, key, value),
        Order::Settings(Change::Set { computer: None, key, value }) => crystal_app::set(app, key, value),
        // « Voir Admin » et l'essai d'une manette sont les mêmes partout ; le reste est à l'ordinateur ou à l'app.
        Order::Settings(Change::Act { computer: Some(id), name, value }) => crystal_settings::act(ui, app, id, name, value),
        Order::Settings(Change::Act { computer: None, name, value }) => crystal_app::act(app, name, value),
        Order::Pads(p) => crate::crystal_pads::obey(app, p.clone()),
        // Un mot tapé au clavier de l'écran.
        Order::Keys { what, text } => match app.selected().filter(|_| !app.settings_global).map(|h| h.id.clone()) {
            Some(id) => crystal_settings::set(app, &id, what, &Value::Text(text.clone())),
            None => crystal_app::set(app, what, &Value::Text(text.clone())),
        },
        _ => return None,
    })
}

fn obey(app: &mut App, session: Option<SessionId>, o: Order) -> Vec<Action> {
    match o {
        // Link OS n'a rien derrière l'app : elle y reste.
        Order::Leave if app.is_os() => Vec::new(),
        Order::Leave => app.back(),
        // Une session ne s'ouvre que vers un ordinateur à soi, jamais vers celui qui était choisi avant.
        Order::Connect { machine, .. } | Order::Wake { machine } if app.store.host(&machine).is_none() => Vec::new(),
        Order::Connect { machine, title } => {
            select(app, &machine);
            app.title_wanted = title.and_then(|t| app.titles.get(&machine)?.iter().find(|r| r.id == t).cloned()).map(|t| (machine, t));
            app.activate(Target::Connect)
        }
        Order::Cancel => {
            app.opening = None;
            let l = app.near.drop_opening();
            let mut acts = app.near_do(l);
            acts.extend(session.map(Action::CancelConnect));
            acts
        }
        Order::BecomeDisplay { machine, right } => {
            let l = app.near.offer(&machine, right);
            app.near_do(l)
        }
        Order::StopDisplay => session.map(|id| vec![Action::Disconnect(id)]).unwrap_or_default(),
        Order::Answer(id, a) => app.near_answer(&id, a),
        Order::Wake { machine } => {
            select(app, &machine);
            app.activate(Target::Wake)
        }
        Order::Reread { machine } => {
            app.reread = None;
            vec![Action::Reread(machine)]
        }
        Order::StopWaking => {
            app.waking = None;
            Vec::new()
        }
        Order::Profile { machine, profile } => {
            select(app, &machine);
            app.activate(Target::Chip([Profile::Jeu, Profile::Bureau, Profile::Max, Profile::Auto][profile.min(3)]))
        }
        Order::Favourite { machine, title, on } => vec![Action::Favourite { host: machine, title, on }],
        Order::Shown { machine } => {
            select(app, &machine);
            vec![Action::Save]
        }
        Order::Command { machine, act } => ask(app, &machine, &act),
        Order::Notice { act, value } => answer(app, &act, &value),
        Order::Case { act, value } => crate::crystal_os::obey(app, &act, &value),
        Order::Page { name, value } => page(app, name, &value),
        Order::SignOut(i) => app.activate(Target::AccountMenuSignOut(i as u8)),
        Order::Step { act, value } => step(app, session, &act, &value),
        Order::Window(act) => app.activate(match act.as_str() {
            "reduire" => Target::WinMinimize,
            "agrandir" => Target::WinMaximize,
            _ => Target::WinClose,
        }),
        Order::Recent(l) => {
            app.store.app.recent = l;
            vec![Action::Save]
        }
        // Fonctions qui ne se montrent pas encore (`vues::dispo`), et bruits que l'app Linux ne fait pas.
        // Les consoles et le prêt ont déjà eu leurs ordres (`crystal_ps`, `crystal_lend`).
        Order::Console(_) | Order::Lend(_) => Vec::new(),
        Order::TakeBack { .. } | Order::GiveBack { .. } | Order::Typed(_) | Order::Session(_) | Order::Sound(_) => Vec::new(),
        // Les réglages et les manettes ont déjà eu leurs ordres (`settings`).
        Order::Settings(_) | Order::Pads(_) | Order::Keys { .. } => Vec::new(),
    }
}

/// Une commande propre à un état de l'ordinateur.
fn ask(app: &mut App, machine: &str, act: &str) -> Vec<Action> {
    if act == "ouvrir" {
        // Celui qui était montré, où qu'il soit maintenant ; parti, rien.
        let found = machine.strip_prefix("trouve:").and_then(|k| app.new_found().iter().position(|f| neighbour(f) == k)).map(Target::Found);
        let target = found.or_else(|| machine.strip_prefix("console:").and_then(|k| app.new_ps_found().iter().position(|f| f.host_id == k)).map(Target::PsFound));
        return target.map(|t| app.activate(t)).unwrap_or_default();
    }
    select(app, machine);
    match act {
        "afficher" => app.session_of_host(machine).map(|s| vec![Action::ShowSession(s.id)]).unwrap_or_default(),
        "sonder" => app.activate(Target::Retry),
        "regarder" => app.activate(Target::Watch),
        "reprendreici" => app.near_bring(machine),
        "stopreprend" => app.near_stop_bring(machine),
        "majstation" => app.activate(Target::OfferUpdate),
        "plustard" => app.activate(Target::OfferLater),
        "comptebandeau" => app.activate(Target::PairedSignIn),
        "comptetard" => app.activate(Target::PairedLater),
        "emprunter" => app.activate(Target::Borrow),
        "annuleremprunt" => app.activate(Target::BorrowCancel),
        "retirer" => app.activate(Target::BorrowRemove),
        "jouer" => {
            let Some(c) = app.selected_console().cloned() else { return Vec::new() };
            let (t, ..) = app.ps_main_action(&c);
            app.activate(t)
        }
        "comptesuivant" => app.ps_next_account(),
        "consolereglages" => app.activate(Target::PsSettings),
        "probleme" => app.activate(Target::HostSettings),
        _ => Vec::new(),
    }
}

/// Une page d'une autre partie de l'app.
fn page(app: &mut App, name: &str, value: &str) -> Vec<Action> {
    let host = value.split('|').next().unwrap_or("").to_string();
    if name.starts_with("ordinateur") && !host.is_empty() {
        select(app, &host);
    }
    match name {
        "reglages" => app.activate(Target::AppSettings),
        "ordinateur" => app.activate(if app.selected_console().is_some() { Target::PsSettings } else { Target::HostSettings }),
        "ordinateur.veille" => {
            app.open_host_section(Section::Network, Screen::Home);
            Vec::new()
        }
        "ordinateur.apps" => {
            app.open_host_section(Section::Titles, Screen::Home);
            Vec::new()
        }
        "ordinateur.reglage" => {
            app.open_settings(false, Screen::Home);
            app.settings_page = known(app, value.split('|').nth(1).unwrap_or(""));
            Vec::new()
        }
        "reglages.comptes" if value.is_empty() => {
            app.open_app_section(Section::Accounts);
            Vec::new()
        }
        "reglages.reglage" => {
            app.open_settings(true, Screen::Home);
            app.settings_page = known(app, value.split('|').next().unwrap_or(""));
            Vec::new()
        }
        "appmaj" => app.activate(Target::UpdateNotice),
        "sanscarte" => app.activate(Target::CardClose),
        "veille" => app.activate(Target::Setting(crate::app::Setting::OsStandby)),
        "ajouter" => app.activate(Target::AddCard),
        "rejoindre" => app.activate(Target::JoinCard),
        // Le menu du compte : changer celui-ci, gérer celui-là.
        "compte" if value.parse::<u8>().is_ok_and(|i| (i as usize) < app.store.accounts.len()) => app.activate(Target::AccountMenuSwitch(value.parse().unwrap())),
        "reglages.comptes" if value.parse::<u8>().is_ok_and(|i| (i as usize) < app.store.accounts.len()) => app.activate(Target::AccountMenuManage(value.parse().unwrap())),
        "compte" => if app.has_accounts() { app.account_add() } else { app.activate(Target::AccountSignIn) },
        _ => Vec::new(),
    }
}

/// Une commande d'une page d'échec, de fin, ou d'accueil vide.
fn step(app: &mut App, session: Option<SessionId>, act: &str, _value: &str) -> Vec<Action> {
    let host = session.and_then(|id| app.session_by(id)).map(|s| s.host.clone());
    let close = |app: &mut App| {
        if let Some(id) = session {
            app.close_session(id);
            if app.sessions.is_empty() {
                app.go(Screen::Home);
            }
        }
    };
    match act {
        // L'accueil sans ordinateur est une page du parcours : Retour n'a rien à y remonter.
        "retour" if session.is_none() && app.screen == Screen::Home => obey(app, session, Order::Leave),
        "accueil" => {
            close(app);
            Vec::new()
        }
        // La réponse vient de l'autre appareil : l'accueil la montre. Plus personne : reprendre la main.
        "reprendreici" => match host.filter(|h| app.near.there(h).is_some()) {
            Some(h) => {
                close(app);
                select(app, &h);
                app.near_bring(&h)
            }
            None => step(app, session, "relier", ""),
        },
        "relier" => {
            // Un invité : la même demande, refaite (« Regarder », ou le code du partage).
            let guest = session.and_then(|id| app.session_by(id)).and_then(|s| s.guest.clone());
            close(app);
            if let Some(g) = guest {
                if let Some(w) = g.watch { return vec![Action::Watch { host: w.host }] }
                app.go(Screen::Join);
                app.join.busy = false;
                return app.activate(Target::JoinGo);
            }
            let Some(h) = host.and_then(|id| app.store.host(&id)) else { return Vec::new() };
            vec![Action::Connect { host: h.id.clone(), profile: h.settings.profile }]
        }
        "reveil" => {
            close(app);
            if let Some(h) = &host {
                select(app, h);
            }
            app.activate(Target::Wake)
        }
        "journal" => app.send_log(),
        "redemande" => {
            close(app);
            app.activate(Target::AddCard)
        }
        "compte" => app.activate(Target::AccountSignIn),
        "creer" => app.activate(Target::CardSignUp),
        "ajout" => app.activate(Target::AddCard),
        "joindre" => {
            close(app);
            app.activate(Target::JoinCard)
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::model::Store;
    use kybernow_ui::cristal::Screen as Surface;

    pub(crate) struct Test {
        pub app: App,
        pub c: Crystal,
        pub win: Window,
        pub now: f64,
    }

    impl Test {
        pub fn new(layout: Layout) -> Test {
            kybernow_ui::i18n::force_english(false);
            let mut app = App::new(Store::default(), layout);
            app.store.hosts.push(crate::app::tests::host());
            app.screen = Screen::Home;
            app.live.insert("a".into(), crate::app::HostLive { online: Online::Online, ..Default::default() });
            let size = if layout == Layout::Desktop { (1280.0, 800.0) } else { (1920.0, 1080.0) };
            let mut win = Window::new(kybernow_ui::vues::SHEET, Surface { w: size.0, h: size.1, k: 1.0, reduced: false });
            win.lagging(0.0);
            let c = Crystal::new(&app, size, 0.0);
            let mut t = Test { app, c, win, now: 0.0 };
            // L'ouverture de l'app, jusqu'au bout.
            t.run(50.0);
            t.c.ui.ready();
            t.run(800.0);
            t
        }
        /// Fait passer du temps, comme la boucle de l'app.
        pub fn run(&mut self, ms: f64) -> Vec<Action> {
            let (end, mut acts) = (self.now + ms, Vec::new());
            while self.now < end {
                self.now += 16.0;
                let s = self.app.session().cloned();
                self.c.sync(&self.app, s.as_ref(), self.now);
                self.c.ui.update(&mut self.win, self.now);
                self.c.ui.block.tick(self.now);
                acts.extend(self.c.orders(&mut self.app, s.map(|s| s.id)));
            }
            acts
        }
        pub fn choose(&mut self, q: &str) -> Vec<Action> {
            self.c.ui.event(Event::Choose(q.into()), &mut self.win, self.now);
            self.run(32.0)
        }
        pub fn has(&self, q: &str) -> bool {
            self.win.find(q) != kybernow_ui::cristal::NONE
        }
        pub fn text(&self) -> String {
            self.win.text()
        }
        pub fn open(&mut self) -> SessionId {
            let id = self.app.new_session_id();
            self.app.open_session(SessionUi::new(id, "a", "PC du salon", Profile::Jeu, false, false, 1));
            self.app.go(Screen::Session);
            id
        }
    }

    /// Un voisin parti ou déplacé dans la liste : l'ordre qui le visait ne va à personne d'autre, et ne connecte rien.
    #[test]
    fn un_voisin_se_designe_par_son_adresse() {
        let mut t = Test::new(Layout::Desktop);
        let near = |n: u8| crate::app::Found { name: format!("Voisin {n}"), address: format!("192.0.2.{n}"), port: 9443, fingerprint: Some(format!("{n:02}")) };
        t.app.found = vec![near(1), near(2)];
        let ids: Vec<String> = world(&t.app).machines.iter().filter(|m| m.door).map(|m| m.id.clone()).collect();
        assert_eq!(ids, ["trouve:01@192.0.2.1:9443", "trouve:02@192.0.2.2:9443"]);
        assert!(obey(&mut t.app, None, Order::Connect { machine: ids[0].clone(), title: None }).is_empty(), "pas de session vers l'ordinateur choisi avant");
        t.app.found.remove(0);
        assert!(obey(&mut t.app, None, Order::Command { machine: ids[0].clone(), act: "ouvrir".into() }).is_empty(), "il est parti : son voisin ne reçoit rien");
        assert!(matches!(t.app.screen, Screen::Home));
    }

    /// Un échec propose d'envoyer le journal, sur tous les écrans ; sa fenêtre se dessine et prend les gestes.
    #[test]
    fn le_journal_apres_un_echec() {
        for layout in [Layout::Desktop, Layout::Handheld, Layout::Tv] {
            let mut t = Test::new(layout);
            let id = t.open();
            t.run(200.0);
            t.app.session_by_mut(id).unwrap().phase = Phase::Ended { error: Some("le décodeur ne répond pas.".into()) };
            t.run(900.0);
            assert!(t.has("[data-a=journal]"), "{layout:?} : {}", t.text());
            let acts = t.choose("[data-a=journal]");
            assert!(matches!(&acts[..], [Action::SendLog]) && t.app.journal.is_some(), "{layout:?}");
            t.run(400.0);
            assert!(t.has(".q-dia") || t.has(".sf"), "{layout:?} : la fenêtre du journal se voit : {}", t.text());
        }
    }

    #[test]
    fn se_connecter_du_bouton_a_l_image_puis_la_fin() {
        let mut t = Test::new(Layout::Desktop);
        assert!(t.text().contains("Se connecter"), "{}", t.text());
        let acts = t.choose("[data-a=connecter]");
        assert!(matches!(&acts[..], [Action::Connect { host, .. }] if host == "a"), "{acts:?}");
        let id = t.open();
        t.run(300.0);
        assert_eq!(t.c.ui.mode, Mode::Connecting);
        assert!(owns(&t.app, t.app.session()));
        t.app.session_by_mut(id).unwrap().phase = Phase::Streaming;
        t.run(1500.0);
        assert!(t.c.ui.mode == Mode::Connecting && owns(&t.app, t.app.session()), "le lien établi n'est pas encore une image");
        t.app.session_by_mut(id).unwrap().first_picture = tiny_skia::Pixmap::new(64, 36).map(std::sync::Arc::new);
        t.app.session_by_mut(id).unwrap().opened_at = Some(Instant::now());
        t.run(2500.0);
        // La vidéo prend l'écran quand la couche appareil le dit ; ici, seulement l'état.
        assert_eq!(t.c.ui.mode, Mode::Session);
        // La fin se voit dès la demande, et ne se rejoue pas quand la session finit ; se reconnecter attend jusque-là.
        t.app.session_by_mut(id).unwrap().phase = Phase::Ending;
        t.run(100.0);
        assert!(t.c.ui.mode == Mode::Home && owns(&t.app, t.app.session()));
        // Un appui parti dans la session n'y revient pas.
        assert!(t.choose("[data-a=connecter]").is_empty() && t.c.ui.mode == Mode::Home);
        t.run(500.0);
        assert!(t.choose("[data-a=connecter]").is_empty());
        t.run(100.0);
        assert_eq!(t.c.ui.mode, Mode::Connecting);
        t.app.close_session(id);
        t.app.go(Screen::Home);
        let acts = t.run(100.0);
        assert!(matches!(&acts[..], [Action::Connect { host, .. }] if host == "a"), "{acts:?}");
    }

    #[test]
    fn annuler_ramene_l_accueil_sans_page_de_fin() {
        let mut t = Test::new(Layout::Desktop);
        t.choose("[data-a=connecter]");
        let id = t.open();
        t.run(200.0);
        let acts = t.choose("[data-a=annuler]");
        assert!(matches!(&acts[..], [Action::CancelConnect(i)] if *i == id), "{acts:?}");
        t.app.close_session(id);
        t.app.go(Screen::Home);
        t.run(100.0);
        assert_eq!(t.c.ui.mode, Mode::Home);
    }

    #[test]
    fn une_connexion_refusee_tout_de_suite_rend_l_accueil() {
        let mut t = Test::new(Layout::Desktop);
        t.choose("[data-a=connecter]");
        t.run(100.0);
        assert_eq!(t.c.ui.mode, Mode::Home, "l'app n'a ouvert aucune session");
    }

    #[test]
    fn un_echec_dit_pourquoi_et_propose_la_suite() {
        let mut t = Test::new(Layout::Desktop);
        let id = t.open();
        t.run(200.0);
        t.app.session_by_mut(id).unwrap().phase = Phase::Ended { error: Some("le décodeur ne répond pas.".into()) };
        t.run(200.0);
        assert!(t.text().contains("La connexion a échoué") && t.text().contains("Le décodeur ne répond pas."), "{}", t.text());
        t.run(500.0);
        let acts = t.choose("[data-a=relier]");
        assert!(matches!(&acts[..], [Action::Connect { .. }]), "{acts:?}");
        assert!(t.app.sessions.is_empty(), "l'ancienne session est fermée");
        // Éteint, et l'on sait le réveiller : la page change.
        t.app.live.get_mut("a").unwrap().online = Online::Offline;
        t.app.store.hosts[0].mac = Some("AA:BB:CC:DD:EE:FF".into());
        let id = t.open();
        t.app.session_by_mut(id).unwrap().phase = Phase::Ended { error: Some("rien".into()) };
        t.run(200.0);
        assert!(t.has("[data-a=reveil]"), "{}", t.text());
        t.choose("[data-a=accueil]");
        t.run(50.0);
        assert_eq!((t.c.ui.mode, t.app.screen), (Mode::Home, Screen::Home));
    }

    #[test]
    fn chaque_etat_a_ses_commandes() {
        let mut t = Test::new(Layout::Desktop);
        t.app.live.get_mut("a").unwrap().online = Online::Offline;
        t.app.store.hosts[0].mac = None;
        t.app.store.hosts[0].wake.clear();
        t.run(50.0);
        // « Hors de chez vous ? » ne passe qu'une fois par jour.
        t.app.store.app.welcome.take_away_hint(false, "a", crate::model::now_secs());
        let acts = t.choose("[data-a=sonder]");
        assert!(matches!(&acts[..], [Action::Poll]), "pas réveillable : on regarde de nouveau, {acts:?}");
        t.app.store.hosts[0].mac = Some("AA:BB:CC:DD:EE:FF".into());
        t.app.live.get_mut("a").unwrap().online = Online::Offline;
        t.run(50.0);
        let acts = t.choose("[data-a=reveiller]");
        assert!(acts.iter().any(|a| matches!(a, Action::Wake(h) if h == "a")), "{acts:?}");
        t.app.live.get_mut("a").unwrap().online = Online::Online;
        t.run(100.0);
        assert!(t.has("[data-a=connecter]"), "réveillé : {}", t.text());
        t.app.live.get_mut("a").unwrap().error = Some(HostError::PasswordRefused);
        t.run(50.0);
        t.choose("[data-a=probleme]");
        assert_eq!(t.app.screen, Screen::Settings);
    }

    #[test]
    fn a_la_manette_tout_s_atteint() {
        let mut t = Test::new(Layout::Tv);
        assert!(t.has("[data-id=connect].vu"), "le bouton principal a le foyer");
        t.c.ui.event(Event::Key { key: Key::Enter, ctrl: false, shift: false, repeat: false }, &mut t.win, t.now);
        assert!(matches!(&t.run(32.0)[..], [Action::Connect { .. }]));
        t.run(100.0);
        t.c.ui.event(Event::Key { key: Key::Right, ctrl: false, shift: false, repeat: false }, &mut t.win, t.now);
        t.run(32.0);
        t.c.ui.event(Event::Key { key: Key::Enter, ctrl: false, shift: false, repeat: false }, &mut t.win, t.now);
        t.run(32.0);
        assert_eq!(t.app.screen, Screen::Settings, "« Ordinateur »");
    }

    #[test]
    fn sans_ordinateur_une_page_aide_a_en_trouver_un() {
        let mut t = Test::new(Layout::Desktop);
        t.app.store.hosts.clear();
        t.run(100.0);
        assert_eq!(t.c.ui.step(), Some(View::V0));
        t.choose("[data-a=ajout]");
        assert_eq!(t.app.screen, Screen::Add);
        t.app.go(Screen::Home);
        t.app.store.hosts.push(crate::app::tests::host());
        t.run(100.0);
        assert_eq!(t.c.ui.mode, Mode::Home);
    }

    /// Sans ordinateur, Retour quitte à la télé et sur console portable ; au bureau, il ne fait rien.
    #[test]
    fn sans_ordinateur_retour_quitte() {
        for layout in [Layout::Desktop, Layout::Handheld, Layout::Tv] {
            let mut t = Test::new(layout);
            t.app.store.hosts.clear();
            for near in [false, true] {
                if near { t.app.found = vec![crate::app::Found { name: "PC".into(), address: "192.0.2.41".into(), port: 9443, fingerprint: None }] }
                t.run(700.0);
                assert_eq!(t.c.ui.step(), Some(if near { View::V1 } else { View::V0 }));
                t.c.ui.event(Event::Key { key: Key::Escape, ctrl: false, shift: false, repeat: false }, &mut t.win, t.now);
                assert_eq!(t.run(32.0), if layout == Layout::Desktop { Vec::new() } else { vec![Action::Quit] });
            }
        }
    }

    #[test]
    fn une_question_attend_sa_reponse() {
        let mut t = Test::new(Layout::Desktop);
        // Un ordinateur éteint, sans compte : « Hors de chez vous ? », une fois par jour.
        t.app.live.get_mut("a").unwrap().online = Online::Offline;
        (t.app.store.hosts[0].mac, t.app.store.hosts[0].wake) = (None, Vec::new());
        t.run(50.0);
        t.choose("[data-a=sonder]");
        t.run(50.0);
        assert!(t.app.welcome.away.is_some() && t.text().contains("Hors de chez vous"), "{}", t.text());
        t.c.ui.event(Event::Key { key: Key::Escape, ctrl: false, shift: false, repeat: false }, &mut t.win, t.now);
        t.run(400.0);
        assert!(t.app.welcome.away.is_none() && !t.has(".q-dia"), "Échap vaut « Pas maintenant »");
        t.app.confirm = Some(crate::app::Confirm::Force { host: "a".into(), kind: crate::app::StationKind::Update, device: "Tablette".into() });
        t.run(600.0);
        assert!(t.text().contains("Tablette est connecté"));
        t.choose("[data-a=majforce]");
        t.run(400.0);
        assert!(t.app.confirm.is_none() && !t.has(".q-dia"));
    }

    /// Les écrans propres à l'app, à regarder : `KYBERNOW_PHOTO=dossier cargo test … photo -- --ignored`.
    #[test]
    #[ignore]
    fn photo() {
        let dir = std::path::PathBuf::from(std::env::var("KYBERNOW_PHOTO").expect("KYBERNOW_PHOTO"));
        for (name, layout, (w, h), k) in [("bureau", Layout::Desktop, (1280.0, 800.0), 1.0), ("large", Layout::Desktop, (1422.0, 800.0), 1.35), ("petit", Layout::Desktop, (1280.0, 860.0), 0.8), ("deck", Layout::Handheld, (1728.0, 1080.0), 0.7407), ("salon", Layout::Tv, (1920.0, 1080.0), 1.0)] {
            let mut t = Test::new(layout);
            kybernow_ui::vues::set_window_bar(if layout == Layout::Desktop { kybernow_ui::vues::Bar::Buttons } else { kybernow_ui::vues::Bar::None });
            t.app.store.hosts[0].name = "PC du salon".into();
            t.app.store.hosts[0].os = Some("Windows 11 Pro".into());
            for (id, n) in [("b", "Mac de l'atelier"), ("c", "PC du grenier")] {
                let mut h = t.app.store.hosts[0].clone();
                (h.id, h.name) = (id.into(), n.into());
                t.app.store.hosts.push(h);
                t.app.live.insert(id.into(), crate::app::HostLive { online: if id == "b" { Online::Online } else { Online::Offline }, ..Default::default() });
            }
            t.win.resize(Surface { w: (w * k as f32).round(), h: (h * k as f32).round(), k, reduced: false });
            t.c.ui.resize((w, h), k);
            let shot = |t: &mut Test, what: &str| {
                t.run(700.0);
                t.c.ui.frame(&mut t.win, t.now);
                let mut p = tiny_skia::Pixmap::new(t.win.surface.pix.width(), t.win.surface.pix.height()).unwrap();
                p.fill(tiny_skia::Color::from_rgba8(30, 38, 52, 255));
                p.draw_pixmap(0, 0, t.win.surface.pix.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
                p.save_png(dir.join(format!("{name}-{what}.png"))).unwrap();
            };
            shot(&mut t, "accueil");
            t.app.live.get_mut("a").unwrap().error = Some(HostError::PasswordRefused);
            t.app.update = crate::app::UpdateState::Available { version: "0.91".into(), channel: String::new(), page: String::new(), file: String::new(), url: String::new(), sha256: String::new(), size: 0 };
            shot(&mut t, "probleme");
            t.app.live.get_mut("a").unwrap().error = None;
            let rows = ["Valrouge", "La Veilleuse", "Navigateur", "Montage"].iter().enumerate().map(|(i, n)| crate::titles::TitleRow { id: i.to_string(), name: n.to_string(), when: "Hier, 1 h 20".into(), opened: i == 0, game: i < 2, favourite: i == 1, initials: n[..2].to_uppercase(), tone: i as u8, source: "steam".into(), source_name: "Steam".into(), ..Default::default() }).collect();
            t.app.titles.insert("a".into(), rows);
            t.app.shelves.insert("a".into(), crate::titles::Shown::Ready);
            shot(&mut t, "titres");
            let id = t.open();
            shot(&mut t, "connexion");
            t.app.session_by_mut(id).unwrap().phase = Phase::Ended { error: Some("le décodeur ne répond pas.".into()) };
            shot(&mut t, "echec");
        }
    }

    /// Un ordinateur qui arrive pendant qu'on vise ne prend pas la demande, et chaque refus dit sa raison.
    #[test]
    fn ajouter_vise_ce_qui_etait_montre() {
        use crate::app::PairEnd;
        for layout in [Layout::Desktop, Layout::Tv] {
            let mut t = Test::new(layout);
            let near = |n: &str, a: &str| crate::app::Found { name: n.into(), address: a.into(), port: 9443, fingerprint: None };
            t.app.found = vec![near("PC du salon 2", "192.0.2.31")];
            t.app.activate(Target::AddCard);
            t.run(100.0);
            assert!(t.choose("[data-a=choisir]").is_empty(), "{layout:?} : la page vient d'arriver");
            t.run(900.0);
            t.app.found.insert(0, near("Autre", "192.0.2.30"));
            t.run(100.0);
            assert!(t.choose("[data-a=choisir]").is_empty(), "{layout:?} : la liste vient de changer");
            t.run(900.0);
            t.choose("[data-v=\"192.0.2.31:9443\"]");
            assert_eq!(t.app.add.only.as_deref(), Some("192.0.2.31"), "{layout:?}");
            t.app.pair_failed(PairEnd::Expired);
            t.run(900.0);
            assert!(t.text().contains("La demande a expiré") && t.text().contains("PC du salon 2"), "{layout:?} : {}", t.text());
            t.choose("[data-v=a2]");
            t.run(900.0);
            t.app.pair_failed(PairEnd::TooMany);
            t.run(900.0);
            assert_eq!(t.c.ui.step(), Some(View::A1), "{layout:?}");
            assert!(t.app.toast.as_ref().is_some_and(|m| m.0.contains("Réessayez dans quelques minutes")));
        }
    }

    /// Finie d'ailleurs : la page le dit et propose de revenir ; un ordinateur prêté ramène l'accueil.
    #[test]
    fn finie_par_un_autre_appareil() {
        let mut t = Test::new(Layout::Desktop);
        let id = t.open();
        t.app.session_by_mut(id).unwrap().opened_at = Some(std::time::Instant::now());
        let e = t.app.ended_elsewhere(id).unwrap();
        t.app.session_by_mut(id).unwrap().phase = Phase::Ended { error: Some(e) };
        t.run(900.0);
        assert!(t.text().contains("Un autre appareil a pris la main") && t.text().contains("Reprendre la main"), "{}", t.text());
        t.app.session_by_mut(id).unwrap().quit = true;
        assert_eq!(t.app.ended_elsewhere(id), None, "quittée ici");
        let (host, asked) = (t.app.session_by(id).unwrap().host.clone(), t.app.lend_asked);
        t.app.live.entry(host.clone()).or_default();
        t.app.lend_seen(&host, asked, crate::app::LendHostView { state: crate::app::LendHostState::Lent, ..Default::default() });
        assert!(t.app.sessions.is_empty() && t.app.screen == Screen::Home);
    }

    /// La même Station, retrouvée à une autre adresse, n'est pas un ordinateur de plus.
    #[test]
    fn jamais_ajoute_deux_fois() {
        let mut t = Test::new(Layout::Desktop);
        let host = |id: &str, a: &str| serde_json::from_value::<crate::model::Host>(serde_json::json!({ "id": id, "name": "PC", "address": a, "port": 9443, "fingerprint": "AA:BB:CC:DD", "user": "u", "settings": {} })).unwrap();
        let n = t.app.store.hosts.len();
        let first = t.app.paired(host("x", "192.0.2.50"));
        assert_eq!(t.app.paired(host("y", "192.0.2.51")), first);
        assert_eq!(t.app.store.hosts.len(), n + 1);
        assert_eq!(t.app.store.host(&first).unwrap().address, "192.0.2.51");
    }

    /// Un seul ordinateur reçoit le code : celui que l'on a choisi.
    #[test]
    fn ajouter_un_ordinateur_du_debut_a_la_fin() {
        let mut t = Test::new(Layout::Desktop);
        let near = |n: &str, a: &str| crate::app::Found { name: n.into(), address: a.into(), port: 9443, fingerprint: None };
        t.app.found = vec![near("PC du bureau", "192.168.1.30"), near("PC du salon 2", "192.168.1.31")];
        let acts = t.app.activate(Target::AddCard);
        assert!(acts.is_empty(), "ouvrir la page ne demande rien à personne : {acts:?}");
        t.run(900.0);
        assert_eq!(t.c.ui.step(), Some(View::A1));
        assert!(t.text().contains("PC du salon 2"));
        let acts = t.choose("[data-a=choisir][data-v=\"192.168.1.31:9443\"]");
        assert_eq!(acts, vec![Action::StopPairing, Action::StartPairing]);
        assert_eq!((t.app.add.only.as_deref(), t.c.ui.step()), (Some("192.168.1.31"), Some(View::A2)));
        // Refusé, puis un nouveau code pour le même.
        t.app.pair_failed(crate::app::PairEnd::Refused);
        t.run(900.0);
        assert_eq!(t.c.ui.step(), Some(View::A3));
        t.choose("[data-v=a2]");
        assert!(t.app.add.code.is_empty() && t.app.add.only.as_deref() == Some("192.168.1.31"));
        // Accepté : la page le dit, et mène droit à la connexion.
        t.app.paired(serde_json::from_value(serde_json::json!({ "id": "b", "name": "PC du salon 2", "address": "192.168.1.31", "port": 9443, "user": "u", "settings": {} })).unwrap());
        t.run(900.0);
        assert_eq!(t.c.ui.step(), Some(View::A9));
        t.app.live.insert("b".into(), crate::app::HostLive { online: Online::Online, ..Default::default() });
        let acts = t.choose("[data-a=relier]");
        assert!(acts.iter().any(|a| matches!(a, Action::Connect { host, .. } if host == "b")), "{acts:?}");
    }

    #[test]
    fn rejoindre_garde_ce_qui_est_tape_et_dit_le_refus() {
        let mut t = Test::new(Layout::Tv);
        t.app.activate(Target::JoinCard);
        t.app.join.name = "Camille".into();
        t.run(900.0);
        for c in ["3", "0", "5", "7", "1", "8"] { t.choose(&format!("[data-a=chiffre][data-v=\"{c}\"]")); }
        assert_eq!(t.app.join.code, "305718");
        t.choose("[data-a=qual][data-v=\"3\"]");
        let acts = t.choose("[data-a=joinok]");
        assert!(acts.iter().any(|a| matches!(a, Action::JoinShare { code, quality, .. } if code == "305718" && *quality == kybernow_ui::share::ShareQuality::P1080_60)), "{acts:?}");
        let attempt = t.app.join.attempt;
        t.app.join_pending(attempt);
        t.run(900.0);
        assert_eq!(t.c.ui.step(), Some(View::J2));
        t.app.join_failed(attempt, crate::i18n::core_text("share.refused", &[]));
        t.run(900.0);
        assert_eq!(t.c.ui.step(), Some(View::J3));
    }

    /// KyberNow Link OS : tout le premier réglage, à la manette, puis les réglages et la veille.
    #[test]
    fn un_boitier_se_regle_a_la_manette() {
        use kybernow_ui::vues::boitier::Step;
        let mut t = Test::new(Layout::Tv);
        t.app.os = Some(crate::app::OsInfo { version: "0.90".into(), ab: true, ..Default::default() });
        t.app.store.hosts.clear();
        t.app.start_setup();
        t.app.net.kind = crate::app::NetKind::Wifi;
        t.run(900.0);
        assert_eq!(t.c.ui.case_step_now(), Some(Step::Controller));
        t.choose("[data-id=suite]");
        t.run(900.0);
        assert_eq!(t.c.ui.case_step_now(), Some(Step::Language));
        t.choose("[data-id=pays]");
        assert_ne!(t.app.setup.country.code, "FR");
        t.choose("[data-id=suite]");
        t.app.setup.wifi_scanning = false;
        t.app.setup.wifi = vec![crate::app::WifiNet { ssid: "Maison".into(), signal: 80, secured: true, active: false }];
        t.run(900.0);
        assert_eq!(t.c.ui.case_step_now(), Some(Step::Wifi));
        t.choose("[data-id=w-0]");
        t.run(200.0);
        for k in ["k-a", "k-z", "k_ok"] { t.choose(&format!("[data-id={k}]")); }
        assert_eq!((t.app.setup.password.as_str(), t.app.setup.net_busy), ("az", true));
        (t.app.setup.net_busy, t.app.setup.wifi_pick) = (false, None);
        t.app.activate(Target::SetupContinue);
        t.run(900.0);
        assert_eq!(t.c.ui.case_step_now(), Some(Step::Place));
        t.choose("[data-id=suite]");
        t.run(900.0);
        assert_eq!(t.c.ui.case_step_now(), Some(Step::Computer));
        // Le code du compte arrive à côté des ordinateurs.
        let attempt = t.app.accounts.flow.attempt;
        t.app.account_code(attempt, Ok(crate::accounts::TvCodeUi { code: "KQ7M-4XPA".into(), relay: "share.kybernow.app".into(), url_complete: "https://share.kybernow.app/tv?code=KQ7M-4XPA".into(), ..Default::default() }));
        t.run(300.0);
        assert!(t.text().contains("KQ7M-4XPA") && t.has(".lo-q"));
        t.choose("[data-id=finir]");
        assert!(t.app.store.app.os_setup_done);
        t.app.store.app.welcome.welcome_done();
        t.app.go(Screen::Home);
        t.run(900.0);
        assert_eq!(t.c.ui.case_step_now(), Some(Step::Empty));
        // Les réglages : une rubrique, un interrupteur, éteindre après confirmation, la veille.
        t.choose("[data-id=regler]");
        t.run(400.0);
        t.choose("[data-id=r-ecran]");
        let on = t.app.store.app.os_cec;
        t.choose("[data-id=cec]");
        assert_ne!(t.app.store.app.os_cec, on);
        t.choose("[data-id=r-eteindre]");
        assert!(t.choose("[data-id=arret]").is_empty());
        t.run(300.0);
        assert_eq!(t.choose("[data-id=oui]"), vec![Action::Os(crate::app::OsAction::Poweroff)]);
        t.c.ui.case_close();
        t.run(300.0);
        t.choose("[data-id=veille]");
        t.run(300.0);
        assert_eq!(t.app.screen, Screen::Standby);
    }


    /// Un appareil invité voit les titres que l'ordinateur lui montre ; il ne les ouvre d'aucun endroit de l'app.
    #[test]
    fn un_invite_voit_les_titres_sans_les_ouvrir() {
        for layout in [Layout::Desktop, Layout::Tv] {
            let mut t = Test::new(layout);
            let row = crate::titles::TitleRow { id: "steam-1".into(), name: "Valrouge".into(), when: "Hier".into(), ..Default::default() };
            t.app.titles.insert("a".into(), vec![row]);
            t.app.shelves.insert("a".into(), crate::titles::Shown::Look);
            t.app.store.selected = Some("a".into());
            t.run(600.0);
            let say = txv("link.titles.inviteT", &[("personne", &t.app.store.host("a").unwrap().name)]);
            assert!(t.text().contains(&say) && !t.has("[data-a=titre]"), "{layout:?} : {}", t.text());
            assert!(t.app.selected_titles().is_empty(), "les réglages ne les proposent pas");
        }
    }

    /// Une Station d'avant la 0.90 : ses quatre groupes se comparent, et rien ne part avant « C'est bien lui ».
    #[test]
    fn une_station_d_avant_se_compare_d_abord() {
        let mut t = Test::new(Layout::Tv);
        t.app.found = vec![crate::app::Found { name: "PC du salon 2".into(), address: "192.0.2.31".into(), port: 9443, fingerprint: None }];
        t.app.activate(Target::AddCard);
        t.run(900.0);
        t.app.activate(Target::Found(0));
        t.run(900.0);
        assert_eq!((t.c.ui.step(), t.app.add.code.as_str()), (Some(View::A2), ""));
        // Ce que dit un autre ordinateur ne compte pas.
        t.app.pair_asked("192.0.2.30", "111111".into());
        t.app.pair_compare("192.0.2.30".into(), 9443, "sha256:00".into());
        assert!(t.app.add.code.is_empty() && t.app.add.step == crate::app::AddStep::Code);
        let print = format!("sha256:{}", ["ab"; 32].join(":"));
        t.app.pair_compare("192.0.2.31".into(), 9443, print.clone());
        t.run(900.0);
        assert_eq!(t.c.ui.step(), Some(View::A6));
        assert!(t.text().contains("ABAB") && t.text().contains("PC du salon 2"), "{}", t.text());
        assert_eq!(t.app.activate(Target::VerifyOk), vec![Action::PairAddress { address: "192.0.2.31".into(), port: 9443, fingerprint: print }]);
        assert_eq!((t.app.add.name.as_str(), t.app.add.code.as_str()), ("PC du salon 2", ""));
    }

    /// Refusé ou expiré après un ajout par adresse : le nouveau code part à la même adresse, avec l'empreinte vérifiée.
    #[test]
    fn un_nouveau_code_pour_une_adresse() {
        use crate::app::PairEnd;
        for end in [PairEnd::Refused, PairEnd::Expired] {
            let mut t = Test::new(Layout::Desktop);
            t.app.activate(Target::AddCard);
            t.app.add.step = crate::app::AddStep::Verify { address: "192.0.2.40".into(), port: 9443, fingerprint: "AB:CD".into() };
            let ask = Action::PairAddress { address: "192.0.2.40".into(), port: 9443, fingerprint: "AB:CD".into() };
            assert_eq!(t.app.activate(Target::VerifyOk), vec![ask.clone()]);
            for _ in 0..2 {
                t.run(900.0);
                assert_eq!(t.app.add.code, "", "le code se calcule à chaque demande");
                t.app.pair_asked("192.0.2.40", "482913".into());
                t.run(900.0);
                assert!(t.text().contains("4 8 2 9 1 3") || t.text().replace([' ', '\n'], "").contains("482913"), "{}", t.text());
                t.app.pair_failed(end.clone());
                t.run(900.0);
                assert_eq!(t.choose("[data-v=a2]"), vec![Action::StopPairing, ask.clone()], "{end:?}");
                assert!(t.app.add.code.is_empty() && t.app.add.name == "192.0.2.40");
            }
            // Un autre ordinateur, choisi ensuite dans la liste, ne garde rien de cette adresse.
            t.app.found = vec![crate::app::Found { name: "PC".into(), address: "192.0.2.41".into(), port: 9443, fingerprint: None }];
            t.app.activate(Target::Found(0));
            assert_eq!(t.app.add.verified, None);
        }
    }

    /// Link OS : le code part à l'ordinateur lu, même si la liste change au même instant.
    #[test]
    fn link_os_un_voisin_se_designe_par_son_empreinte() {
        let mut app = App::new(Store::default(), Layout::Tv);
        let near = |n: u8| crate::app::Found { name: format!("Voisin {n}"), address: format!("192.0.2.{n}"), port: 9443, fingerprint: Some(format!("{n:02}")) };
        app.found = vec![near(2)];
        let seen = format!("o-{}", app.new_found()[0].key());
        app.found.insert(0, near(1));
        crate::crystal_os::obey(&mut app, &seen, "");
        assert_eq!(app.add.only.as_deref(), Some("192.0.2.2"));
        app.found.remove(1);
        app.add.only = None;
        assert!(crate::crystal_os::obey(&mut app, &seen, "").is_empty() && app.add.only.is_none(), "parti : personne ne reçoit le code");
    }

    /// Quitter une vérification : la réponse qui arrive ensuite n'ouvre et n'ajoute plus rien.
    #[test]
    fn une_reponse_tardive_n_ouvre_rien() {
        let mut t = Test::new(Layout::Desktop);
        t.app.activate(Target::AddCard);
        t.app.add.step = crate::app::AddStep::Address;
        t.app.add.address = "192.0.2.40".into();
        let asked = t.app.activate(Target::KeyOk);
        let [Action::Probe { address, port }] = &asked[..] else { panic!("{asked:?}") };
        let (a, p) = (address.as_str(), *port);
        assert!(t.app.probe_waited(a, p) && !t.app.probe_waited("192.0.2.41", p));
        t.app.back();
        assert!(!t.app.probe_waited(a, p));
        t.app.add.step = crate::app::AddStep::Friend;
        t.app.go(Screen::Add);
        t.app.friend.busy = true;
        t.app.back();
        let n = t.app.store.borrowed.len();
        let b: crate::model::Borrowed = serde_json::from_value(serde_json::json!({ "id": "b", "host": "Sam", "computer": "PC", "address": a, "port": 9443, "fingerprint": "AA", "login": "lea" })).unwrap();
        assert!(t.app.friend_added(b, Default::default(), "x".into()).is_empty() && t.app.store.borrowed.len() == n);
        t.app.friend_failed("Non.".into());
        assert_eq!(t.app.friend.message, None);
    }

    /// La session finit pendant que l'on joue : un appui déjà parti ne reprend pas la main.
    #[test]
    fn reprendre_la_main_ne_repond_pas_a_un_appui_deja_parti() {
        for layout in [Layout::Desktop, Layout::Handheld, Layout::Tv] {
            let mut t = Test::new(layout);
            let id = t.open();
            let s = t.app.session_by_mut(id).unwrap();
            (s.phase, s.opened_at) = (Phase::Streaming, Some(std::time::Instant::now()));
            t.run(900.0);
            let s = t.app.session_by_mut(id).unwrap();
            (s.elsewhere, s.phase) = (true, Phase::Ended { error: Some("un autre appareil a pris la main.".into()) });
            t.run(100.0);
            assert!(t.has("[data-a=relier]"), "{layout:?} : {}", t.text());
            assert!(t.choose("[data-a=relier]").is_empty() && t.has("[data-a=relier]"), "{layout:?} : trop tôt");
            t.run(600.0);
            assert!(t.choose("[data-a=relier]").iter().any(|a| matches!(a, Action::Connect { .. })), "{layout:?}");
        }
    }

    /// Retirer un ordinateur, se déconnecter d'un compte : « Annuler » a le foyer, et « oui » attend une demi-seconde.
    #[test]
    fn ce_qui_se_retire_se_confirme_a_tete_reposee() {
        use crate::app::Confirm;
        for layout in [Layout::Desktop, Layout::Handheld, Layout::Tv] {
            for c in [Confirm::Remove { host: "a".into(), name: "PC".into() }, Confirm::SignOut { account: "x".into(), name: "Camille".into() }] {
                let mut t = Test::new(layout);
                t.app.confirm = Some(c.clone());
                t.run(100.0);
                let n = &t.win.dom.nodes[t.win.focused()];
                let at = n.attr("data-id").or(n.attr("data-a")).unwrap_or("").to_string();
                assert_eq!(at, "ferme", "{layout:?} {c:?}");
                let yes = if layout == Layout::Desktop { "[data-a=oui]" } else { "[data-id=oui]" };
                t.choose(yes);
                assert!(t.app.confirm.is_some() && t.app.store.host("a").is_some(), "{layout:?} {c:?} : trop tôt");
                t.run(700.0);
                t.choose(yes);
                assert!(t.app.confirm.is_none(), "{layout:?} {c:?}");
            }
        }
    }

    /// Le nom, la couleur et le profil changés pendant une session restent quand elle finit.
    #[test]
    fn ce_qui_change_pendant_une_session_reste() {
        let mut t = Test::new(Layout::Desktop);
        let id = t.open();
        t.app.session_by_mut(id).unwrap().phase = Phase::Streaming;
        t.run(300.0);
        let h = t.app.store.host_mut("a").unwrap();
        (h.name, h.tint, h.settings.profile) = ("Mon PC".into(), "glacier".into(), Profile::Max);
        t.run(300.0);
        t.app.store.host_mut("a").unwrap().settings.keep_last_image = false;
        t.app.session_by_mut(id).unwrap().phase = Phase::Ending;
        t.run(300.0);
        t.app.close_session(id);
        t.app.go(Screen::Home);
        t.run(900.0);
        let h = t.app.store.host("a").unwrap();
        assert_eq!((h.name.as_str(), h.tint.as_str(), h.settings.profile, h.settings.keep_last_image), ("Mon PC", "glacier", Profile::Max, false));
    }
}
