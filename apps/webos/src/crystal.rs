//! Les écrans de la 0.90 dans l'app : l'accueil, la connexion et ses étapes, les échecs et la fin (docs/link-ui.md). Ils
//! sont communs à Linux et à LG (`kybernow_ui::appli`, façade de Linux : `apps/linux/src/crystal.rs`) ; ici, seulement le passage entre eux et l'app : ce qu'elle sait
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
use kybernow_ui::vues::Place;

use crate::app::{Action, App, Dialog, LendState, Nav, Online, Phase, Problem, Screen, Section, SessionUi, StationOp, Target};
use crate::i18n::tr;
use crate::model::{Borrowed, Host, Profile};
use crate::ps::PsTarget;
use crate::station_offer::{HomeBanner, RowState};

/// L'image de l'ordinateur, telle que les écrans la nomment.
pub fn picture_name(id: &str) -> String {
    format!("vue:{id}")
}

pub struct Crystal {
    pub ui: Ui,
    /// Une session est montrée, ou vient de l'être.
    session: bool,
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
    pub(crate) ps: crate::crystal_ps::Seen,
    pub(crate) lend: crate::crystal_lend::Flow,
    /// Quand l'accueil et les réglages ont été relus.
    read: f64,
    pub live: crate::crystal_session::Flow,
    settings: crate::crystal_settings::Seen,
    pads: crate::crystal_pads::Seen,
    near: kybernow_ui::appli::NearSeen,
}

/// L'accueil et les réglages se relisent à ce rythme quand rien n'a changé : le temps qui passe.
const READS: f64 = 250.0;

/// Le nouvel écran a-t-il de quoi montrer ce que l'app montre ? Le reste garde son dessin en attendant sa refonte.
pub fn owns(app: &App) -> bool {
    match &app.session {
        Some(s) if app.screen == Screen::Session && s.ps.is_some() => crate::crystal_ps::owns(s),
        Some(s) if app.screen == Screen::Session => stage(s).is_some() || matches!(s.phase, Phase::Ending) || matches!(s.phase, Phase::Ended { error: Some(_) }),
        _ => app.screen == Screen::Home || crate::crystal_steps::page(app).is_some() || crate::crystal_ps::open(app) || crate::crystal_lend::open(app) || crate::crystal_settings::open(app) || crate::crystal_pads::open(app) || app.screen == Screen::LogSend && app.session.is_none(),
    }
}

/// Une fenêtre de l'ancien dessin est ouverte par-dessus : elle prend les gestes.
pub fn covered(app: &App) -> bool {
    app.accounts.menu
}

/// Ce qui attend une réponse par-dessus l'accueil.
fn notice(app: &App) -> Option<Notice> {
    if let Some(d) = &app.dialog {
        let (title, text, yes) = crate::ui::settings::dialog_texts(app, d);
        return Some(match d {
            Dialog::Away { name, .. } => Notice::Away { name: name.clone() },
            Dialog::Force { op: StationOp::Update, .. } => Notice::Busy { title },
            _ => Notice::Question { title, text, careful: matches!(d, Dialog::Remove { .. } | Dialog::SignOut { .. }), acts: vec![command("oui", yes, true), command("ferme", tx("link.start.common.cancel"), false)] },
        });
    }
    if let Some(n) = journal(app) { return Some(n) }
    if let Some(h) = app.admin_code.as_deref().and_then(|id| app.store.host(id)) {
        let url = kybernow_rules::address::admin_url(&h.address, h.port);
        return Some(Notice::Scan { title: tr("Ouvrir Admin", "Open Admin").into(), text: format!("{} {url}", tr("Scannez ce code avec votre téléphone pour ouvrir Admin.", "Scan this code with your phone to open Admin.")), qr: crate::crystal_steps::qr(&url).unwrap_or_default(), acts: vec![command("ferme", crate::log_send::done(), true)] });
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
    None
}

/// L'envoi du journal après un échec, par-dessus l'accueil ; celui des réglages est dans leur page.
fn journal(app: &App) -> Option<Notice> {
    use crate::log_send::{LogStep as L, done, expired, opened, preparing, privacy, scan, title, uploading};
    let l = app.log.as_ref().filter(|_| app.screen == Screen::LogSend && !crate::crystal_settings::open(app))?;
    let title = title().to_string();
    let text = match &l.step {
        L::Qr(d) => return Some(Notice::Scan { title, text: format!("{} {}", scan(), privacy()), qr: crate::crystal_steps::qr(&d.url).unwrap_or_default(), acts: vec![command("ferme", done(), true)] }),
        L::Preparing => preparing(),
        L::Uploading => uploading(),
        L::Opened => opened(),
        L::Expired => expired(),
        L::Failed(f) => f.text(),
    };
    let acts = match l.step.again() {
        Some(again) => vec![command("oui", again, true), command("ferme", done(), false)],
        None if matches!(l.step, L::Preparing | L::Uploading) => vec![command("ferme", tx("link.start.common.cancel"), false)],
        None => vec![command("ferme", done(), true)],
    };
    Some(Notice::Question { title, text: text.into(), acts, careful: false })
}

/// La réponse.
fn answer(app: &mut App, act: &str, value: &str) -> Vec<Action> {
    if app.dialog.is_some() {
        return app.activate(if matches!(act, "oui" | "majforce" | "compte") { Target::DialogOk } else { Target::DialogCancel });
    }
    if app.log.is_some() && app.screen == Screen::LogSend { return app.activate(if act == "oui" { Target::LogAgain } else { Target::LogDone }) }
    if app.admin_code.take().is_some() { return Vec::new() }
    if let Some(n) = &app.station_notice {
        return match act {
            "majtout" => app.activate(Target::NoticeMain),
            "majun" => n.rows.iter().position(|r| r.host == value).map(|i| app.activate(Target::NoticeRow(i))).unwrap_or_default(),
            _ => app.activate(Target::NoticeLater),
        };
    }
    Vec::new()
}

pub fn command(act: &'static str, label: impl Into<String>, main: bool) -> Command {
    Command { act, label: label.into(), icon: "", main, off: false }
}

fn profile_index(p: Profile) -> Option<usize> {
    [Profile::Jeu, Profile::Bureau, Profile::Max, Profile::Auto].iter().position(|x| *x == p)
}

fn titles(app: &App, h: &Host) -> Titles {
    use kybernow_ui::titles::Shown;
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
    let error = live.and_then(|l| l.problem);
    let lent = live.and_then(|l| l.lend_view.as_ref()).filter(|v| v.lent());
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
    } else if online == Online::Offline && !h.can_wake() {
        commands = vec![Command { icon: "update", ..command("sonder", tx("link.home.retry"), true) }, computer()];
    } else if online != Online::Offline && app.host_watch_only(&h.id) {
        commands = vec![Command { off: app.watch_waiting(&h.id), ..command("regarder", crate::app::watch_word(), true) }, computer()];
    } else if online != Online::Offline && app.watch_in_menu(&h.id) {
        commands = vec![command("connecter", tx("link.home.connect"), true), Command { off: app.watch_waiting(&h.id), ..command("regarder", crate::app::watch_word(), false) }, computer()];
    }
    // Prêter : à côté de « Se connecter », quand sa Station le permet.
    if online != Online::Offline && !app.host_watch_only(&h.id) && let Some(c) = crate::crystal_lend::offer(app, h) {
        if commands.is_empty() { commands = vec![command("connecter", tx("link.home.connect"), true), computer()] }
        commands.insert(1, c);
    }
    // Un autre appareil est en session : la reprendre ici sans rien fermer, ou prendre la main.
    let mut display = app.screen_line(h);
    let there = app.near.there(&h.id).filter(|_| lent.is_none() && matches!(online, Online::Online | Online::Away) && !app.host_watch_only(&h.id));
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
        profile: (!h.settings.is_custom()).then(|| profile_index(h.settings.profile)).flatten(),
        thumb: picture.clone(),
        picture,
        titles: titles(app, h),
        looks: (app.shelves.get(&h.id) == Some(&kybernow_ui::titles::Shown::Look)).then(|| txv("link.titles.inviteT", &[("personne", &h.name)])),
        commands,
        keeps_profiles,
        problem: error.filter(|_| lent.is_none()).map(|p| crate::ui::home::problem_text(p).to_string()),
        banner: station_banner(app, h),
        ..Machine::default()
    }
}

fn borrowed(app: &App, b: &Borrowed) -> Machine {
    let live = app.lend_live.get(&b.id);
    let state = live.and_then(|l| l.state);
    let busy = app.borrow.busy && app.borrow.id == b.id;
    let label = |s: LendState| s.label().to_string();
    let mut commands = vec![Command { off: busy || !state.is_none_or(LendState::borrowable), ..command("emprunter", match state {
        Some(LendState::Busy) => crate::app::ask_host(&b.host),
        Some(LendState::Mine) => tr("Revenir", "Come back").to_string(),
        _ => tr("Emprunter", "Borrow").to_string(),
    }, true) }];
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

fn console(app: &App, c: &crate::model::PsConsole) -> Machine {
    use crate::ps::PsState;
    let state = app.ps_state(&c.host_id);
    let accounts = c.paired_accounts(&app.store.playstation.accounts);
    let mine = c.play_account(&app.store.playstation.accounts).filter(|_| !c.pairings.is_empty());
    let waking = app.ps.waking.as_deref() == Some(c.host_id.as_str());
    let label = match state {
        _ if mine.is_none() => tr("Associer", "Pair"),
        _ if waking => tr("Réveil de la console…", "Waking the console…"),
        PsState::On | PsState::Away => tr("Jouer", "Play"),
        PsState::Standby => tr("Réveiller et jouer", "Wake and play"),
        PsState::Offline | PsState::Unknown => tr("Réessayer", "Try again"),
    };
    let mut commands = vec![Command { off: waking, ..command("jouer", label, true) }];
    if let (true, Some(a)) = (accounts.len() > 1, mine) {
        commands.push(command("comptesuivant", a.label(), false));
    }
    commands.push(command("consolereglages", tr("Réglages", "Settings"), false));
    let game = app.ps.live.get(&c.host_id).and_then(|l| l.running_app.clone()).filter(|g| !g.is_empty());
    Machine {
        id: c.key(),
        name: if c.name.is_empty() { c.model.clone() } else { c.name.clone() },
        os: c.model.clone(),
        display: game.unwrap_or_default(),
        state: if waking { State::Waking(None) } else if state == PsState::Offline { State::Offline } else { State::Known(state.label().to_string()) },
        commands,
        problem: app.ps.message.as_ref().filter(|(id, _)| id.eq_ignore_ascii_case(&c.host_id)).map(|(_, m)| m.clone()),
        console: true,
        ..Machine::default()
    }
}

/// Ce que l'app sait, pour les nouveaux écrans.
pub fn world(app: &App) -> World {
    let mut machines: Vec<Machine> = app.store.hosts.iter().map(|h| host(app, h)).collect();
    machines.extend(app.store.borrowed.iter().map(|b| borrowed(app, b)));
    // Une console retenue par son adresse, sans association : celle du réseau, si elle répond.
    machines.extend(app.store.playstation.consoles.iter().filter(|c| !c.pairings.is_empty() || app.store.selected.as_deref() == Some(&c.key())).map(|c| console(app, c)));
    // Ce qui répond sur le réseau et n'est pas encore à soi : sa tuile ouvre l'ajout.
    let near = |id: String, name: &str, console: bool| Machine { id, name: name.into(), state: State::Known(tr("Sur le réseau", "On your network").into()), door: true, console, ..Machine::default() };
    if !machines.is_empty() {
        machines.extend(app.new_found().iter().map(|f| near(format!("trouve:{}", f.key()), &f.name, false)));
        machines.extend(app.ps_new_found().iter().filter(|f| app.store.selected.as_deref() != Some(&format!("ps:{}", f.host_id))).map(|f| near(format!("console:{}", f.host_id), &f.name, true)));
    }
    // Les réglages ne se calculent que page ouverte.
    let open = crate::crystal_settings::open(app);
    let own = if open && app.settings_global { crate::crystal_settings::settings(app) } else { crate::crystal_settings::names() };
    let sheets = app.selected().filter(|_| open && !app.settings_global).map(|h| (h.id.clone(), crate::crystal_settings::computer(app, h))).into_iter().collect();
    let mut settings = Vec::new();
    if app.selected().is_some() {
        settings.extend([(Section::Picture, "picture"), (Section::Sound, "sound"), (Section::Controls, "controls"), (Section::Network, "network"), (Section::Station, "station")].map(|(s, k)| ("computer", k, s.label())));
    }
    settings.extend([(Section::Tv, "tv"), (Section::Gamepads, "gamepads"), (Section::Accounts, "accounts"), (Section::Shortcuts, "shortcuts"), (Section::About, "about")].map(|(s, k)| ("settings", k, s.label())));
    let update = match &app.update {
        crate::app::UpdateState::Available { version, .. } => Some(version.clone()),
        _ => None,
    };
    World { machines, lists: Vec::new(), console: None, account: app.store.accounts.first().map(|a| (a.account.name.clone(), a.account.email.clone())), more_accounts: app.store.accounts.iter().skip(1).map(|a| (a.label(), a.relay_label())).collect(), recent: Vec::new(), settings, update, card: app.account_card_shown(), notice: notice(app), playstation: crate::crystal_ps::world(app), sheets, app: own, pads: crate::crystal_pads::pads(app), ..World::default() }
}

/// Ce qui change l'accueil, en une ligne : sans changement, rien n'est refait.
fn mark(w: &World) -> String {
    format!("{w:?}")
}

/// Où en est la connexion ; plus rien une fois la première image montrée. Le lien établi n'en est pas une.
pub fn stage(s: &SessionUi) -> Option<Stage> {
    Some(match &s.phase {
        _ if s.streamed => return None,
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
        let mut c = Crystal { ui: Ui::new(Place::Tv, size, World::default()), session: false, told: None, asked: false, toast: None, sounds: Vec::new(), woke: 0.0, given: HashMap::new(), world: String::new(), walking: false, ps: Default::default(), lend: Default::default(), read: 0.0, live: Default::default(), settings: Default::default(), pads: Default::default(), near: Default::default() };
        c.give_pictures(app);
        let w = world(app);
        c.world = mark(&w);
        let at = app.store.selected.as_deref().and_then(|id| w.machines.iter().position(|m| m.id == id)).unwrap_or(0);
        c.ui = Ui::starting_at(Place::Tv, size, w, at);
        // Le processeur d'une télé : les dessins des réglages ne bougent pas.
        c.ui.small = true;
        c.ui.at(now);
        c.ui.dawn();
        c
    }

    fn give_pictures(&mut self, app: &App) {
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

    /// Met l'écran d'accord avec l'app. `changed` : elle a pu changer depuis la dernière fois.
    pub fn sync(&mut self, app: &App, now: f64, changed: bool) {
        self.ui.at(now);
        // La légende parle de la manette en main ; à la télécommande, celle des maquettes de la télé.
        self.ui.pad = app.pads.first().map(|p| Pad::of(&p.name, 0));
        // En session, l'accueil ne se voit pas : il se refait au retour.
        let away = app.session.is_some() && self.ui.in_session();
        if !away && (changed || self.world.is_empty() || now - self.read >= READS) {
            self.read = now;
            self.give_pictures(app);
            let mut w = world(app);
            if let Some((id, said)) = crate::crystal_lend::said(app, &self.lend) && let Some(m) = w.machines.iter_mut().find(|m| m.id == id) { m.said = Some(said) }
            let m = mark(&w);
            if m != self.world {
                self.world = m;
                self.ui.set_world(w);
            }
        }
        if let Some((text, at)) = &app.toast && self.toast != Some(*at) {
            self.toast = Some(*at);
            // Rendu : la page le dit déjà.
            if at.elapsed().as_secs() < 4 && !self.lend.given_back {
                if away { crate::crystal_session::say(&mut self.ui, "", text) } else { self.ui.say("info", text.clone()) }
            }
        }
        if let Some((id, answers)) = &app.reread { self.ui.reread(id, *answers) }
        // Le réveil demandé d'ici : l'app dit quand il a répondu, ou qu'elle n'attend plus.
        // La demande encore à l'écran n'est pas un réveil sans réponse.
        let asks = self.ui.orders.iter().any(|o| matches!(o, Order::Wake { .. }));
        if let Some(id) = self.ui.waking().filter(|_| !asks).map(str::to_string) {
            let awake = app.live.get(&id).is_some_and(|l| matches!(l.online, Online::Online | Online::Away));
            if awake || app.waking() != Some(id.as_str()) && now - self.woke > 1500.0 {
                self.ui.answered(awake);
            }
        }
        match &app.session {
            Some(s) if s.ps.is_some() => crate::crystal_ps::follow(&mut self.ui, app, s, &self.ps),
            // Fermé faute d'activité, un emprunt le dit comme une session à soi.
            Some(s) if s.idle_end.is_some() && matches!(s.phase, Phase::Ended { .. }) => self.follow(app, s),
            Some(s) if s.borrow.is_some() => {
                self.session = true;
                crate::crystal_lend::follow(&mut self.ui, s, &mut self.lend);
            }
            Some(s) => self.follow(app, s),
            None if crate::crystal_lend::sync(&mut self.ui, app, &mut self.lend) => (self.told, self.session, self.walking) = (None, false, false),
            // Les réglages, et par-dessus eux les manettes et le test.
            None if crate::crystal_settings::sync(&mut self.ui, app, &mut self.settings) => (self.told, self.session, self.walking) = (None, false, false),
            None if crate::crystal_pads::open(app) => self.told = None,
            None if self.steps(app) => self.told = None,
            None => {
                crate::crystal_ps::left(&mut self.ui, app, self.asked);
                self.home(app);
                crate::crystal_ps::sync(&mut self.ui, app, &mut self.ps);
                self.ui.follow_near(&app.near, &mut self.near, app.near_free());
            }
        }
        if app.session.as_ref().is_some_and(|s| s.near.is_some()) && let Some(t) = app.near_leaving_text() { self.ui.display_leaves(t) }
        if let Some(s) = app.session.as_ref().filter(|s| s.ps.is_none() && s.near.is_none()) { crate::crystal_session::sync(&mut self.ui, app, s, &mut self.live) }
        if app.session.is_none() { crate::crystal_pads::sync(&mut self.ui, app, &mut self.pads) }
        self.asked = false;
    }

    fn follow(&mut self, app: &App, s: &SessionUi) {
        // Finie d'ailleurs : tant que l'on ne sait pas si l'ordinateur est prêté, rien ne change à l'écran, et rien ne se demande.
        let waits = s.lend_wait.is_some_and(|t| Instant::now() < t);
        self.ui.suspend(waits);
        if waits { return }
        // Quitter se voit tout de suite : le bloc se referme pendant que l'ordinateur rend ses écrans.
        if s.phase == Phase::Ending {
            if std::mem::take(&mut self.session) { self.leave() }
            return;
        }
        // La session est passée ailleurs, ou n'est pas venue. La page se refait une fois ; ses mots changent sur place.
        if s.passed() && let Phase::Ended { error: Some(e) } = &s.phase {
            let (v, f) = failure(app, s, e);
            let here = self.told.is_some() && self.session && self.ui.step() == Some(v);
            (self.told, self.session) = (Some(e.clone()), true);
            if !here { self.ui.failed(v, f, false) } else { self.ui.reword_step(f.told) }
            return;
        }
        if let Phase::Ended { error: Some(e) } = &s.phase {
            if self.told.as_ref() != Some(e) {
                self.told = Some(e.clone());
                self.session = true;
                let (v, f) = failure(app, s, e);
                self.ui.failed(v, f, s.idle_end.is_none() && s.elsewhere.is_none());
            }
            return;
        }
        self.told = None;
        if let Some(st) = stage(s) {
            if let Some(right) = s.near {
                if self.ui.display_of().is_none() { self.ui.start_display(s.host.clone(), right) }
            } else if self.ui.mode != Mode::Connecting {
                self.ui.connecting_as(&s.host, &s.name);
            }
            self.session = true;
            self.ui.stage(st);
        } else if matches!(s.phase, Phase::Streaming) {
            self.session = true;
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
        if std::mem::take(&mut self.session) {
            self.leave();
        } else if self.ui.mode == Mode::Connecting && !self.asked && app.near.opening.is_none() && !self.ui.orders.iter().any(|o| matches!(o, Order::BecomeDisplay { .. } | Order::Answer(..))) {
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
        // Le clavier de l'écran : X, Y et Start sont à lui.
        if let Some(b) = pad_button(n) {
            if self.ui.typing_button(b) { return Vec::new() }
            if self.ui.mode == Mode::Settings {
                self.ui.pad_button(b, win);
                return Vec::new();
            }
        }
        // Pendant l'essai d'une manette, ses boutons s'allument, sans rien piloter.
        if self.ui.trying_pad() { return Vec::new() }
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
            // Les raccourcis de la manette et de la télécommande, sur l'accueil seulement (docs/link-ui.md).
            _ if self.ui.mode != Mode::Home => return Vec::new(),
            Nav::Options => return page(app, "ordinateur", &self.ui.machine().id.clone()),
            Nav::Add => return app.activate(Target::AddCard),
            Nav::Join => return app.activate(Target::JoinCard),
            Nav::Menu => return app.activate(Target::AppSettings),
            Nav::PrevTab | Nav::NextTab => {
                self.ui.next_profile(n == Nav::NextTab);
                return Vec::new();
            }
        };
        self.ui.remote = true;
        self.ui.event(Event::Key { key, ctrl: false, shift: false, repeat: false }, win, now);
        Vec::new()
    }

    /// L'écran n'a plus rien à dessiner : la session a la place.
    pub fn gone(&self) -> bool {
        self.ui.in_session() && matches!(self.ui.block.phase(), kybernow_rules::block::Phase::Gone)
    }

    /// Ce que l'écran a demandé, dans les mots de l'app.
    pub fn orders(&mut self, app: &mut App) -> Vec<Action> {
        let mut acts = Vec::new();
        for o in std::mem::take(&mut self.ui.orders) {
            if let Order::Sound(s) = o {
                self.sounds.push(s);
                continue;
            }
            // Se reconnecter pendant que la session d'avant finit : la demande part dès qu'elle est finie.
            if matches!(o, Order::Connect { .. }) && app.session.as_ref().is_some_and(|s| matches!(s.phase, Phase::Ending)) {
                self.asked = true;
                self.ui.orders.push(o);
                continue;
            }
            self.asked |= matches!(o, Order::Connect { .. } | Order::BecomeDisplay { .. } | Order::Answer(..) | Order::Console(ConsoleAsk::Play { .. }));
            // L'app garde peut-être autre chose que ce que l'écran vient de changer : il le relit.
            if let Some(a) = crate::crystal_session::obey(&mut self.ui, app, &o, &mut self.live) {
                acts.extend(a);
                continue;
            }
            // Les réglages, les consoles et le prêt : l'écran relit ce que l'app a gardé.
            if let Some(a) = crate::crystal_settings::obey(app, &o).or_else(|| crate::crystal_ps::obey(&mut self.ui, app, &o, &mut self.ps)).or_else(|| crate::crystal_lend::obey(&mut self.ui, app, &o, &mut self.lend)) {
                self.world.clear();
                acts.extend(a);
                continue;
            }
            if let Order::Pads(p) = &o {
                self.world.clear();
                acts.extend(crate::crystal_pads::obey(app, p));
                continue;
            }
            if matches!(o, Order::Wake { .. }) {
                self.woke = self.ui.now();
            }
            // Un parcours : ce qui se tape va à l'app, qui le garde ; la qualité choisie part avec la demande.
            let form = self.ui.step_form().cloned();
            match (&o, form.filter(|_| self.walking)) {
                (Order::Typed(field), Some(f)) => acts.extend(crate::crystal_steps::typed(app, field, &f)),
                (Order::Step { act, value }, Some(f)) => acts.extend(crate::crystal_steps::obey(app, act, value, f.quality)),
                (Order::Step { act, .. }, _) if act == "choisir" => {
                    let at = self.ui.step_form().and_then(|f| f.found.first()).and_then(|c| app.found_at(&c.id));
                    acts.extend(at.map(|i| app.activate(Target::Found(i))).unwrap_or_default())
                }
                _ => acts.extend(obey(app, o)),
            }
        }
        acts.extend(crate::crystal_lend::put(app, &mut self.lend));
        acts.extend(crate::crystal_ps::put(&mut self.ui, app, &mut self.ps));
        acts.extend(crate::crystal_session::put(&mut self.ui, app, &mut self.live));
        acts.extend(crate::crystal_pads::put(&mut self.ui, app, &mut self.pads));
        acts.extend(crate::crystal_settings::poll(&self.ui, app));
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
    let mut f = Form { name: s.name.clone(), others: false, ..Form::default() };
    let t = |k: &str| tx(&format!("link.start.{k}")).to_string();
    let tell = |mut f: Form, title: String, lead: String, acts: Vec<Command>, journal: bool| {
        f.told = Some(kybernow_ui::vues::parcours::Told { title: title.trim_end_matches('.').to_string(), lead, acts, journal });
        (View::E1, f)
    };
    let home = || command("accueil", t("common.backToHome"), false);
    // Fermée faute d'activité : ni une panne, ni un refus.
    if let Some(e) = &s.idle_end {
        let back = e.come_back.clone().filter(|_| s.guest.is_none()).map(|w| command(if s.borrow.is_some() { "revenir" } else { "relier" }, w, true));
        let close = if back.is_some() { home() } else { Command { main: true, ..home() } };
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
    if s.elsewhere.is_some() {
        return tell(f, txv("session.openElsewhere.theSessionOnHasEnded", &[("n", &s.name)]), said, vec![command("relier", tx("session.openElsewhere.takeBackControl"), true), home()], false);
    }
    // Un écran en plus : la raison, et rien à relancer d'ici.
    if s.near.is_some() { return tell(f, said, String::new(), vec![Command { main: true, ..home() }], false) }
    // Un partage : la phrase de l'hôte, ou celle de la demande.
    if s.guest.is_some() {
        return tell(f, said, String::new(), vec![command("joindre", tx("link.start.join.joinWithACode"), true), home()], false);
    }
    if s.streamed {
        return tell(f, t("sessionStopped.theSessionStopped"), said, vec![command("relier", tx("link.start.sessionStopped.resume"), true), home()], true);
    }
    let live = app.live.get(&s.host);
    f.name = s.name.clone();
    match (live.and_then(|l| l.problem), live.map(|l| l.online)) {
        (Some(Problem::Refused), _) => return (View::X4, f),
        (Some(Problem::Reinstalled), _) => return tell(f, txv("link.start.reinstalled.thisDeviceNoLongerRecognises", &[("n", &s.name)]), t("reinstalled.thatsNormalIfYouReinstalled"), vec![command("redemande", tx("link.start.passwordChanged.askForAccessWithA"), true), home()], false),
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

fn obey(app: &mut App, o: Order) -> Vec<Action> {
    match o {
        Order::Leave => app.back(),
        // Un boîtier n'est pas une télé ; le reste a déjà eu ses ordres (`crystal_session`, `crystal_settings`, `crystal_pads`,
        // `crystal_ps`, `crystal_lend`).
        Order::Case { .. } | Order::Console(_) | Order::Lend(_) | Order::Session(_) | Order::Settings(_) | Order::Keys { .. } | Order::Pads(_) => Vec::new(),
        Order::Connect { machine, title } => {
            select(app, &machine);
            app.title_wanted = title.map(|t| (machine, t));
            app.activate(Target::Connect)
        }
        Order::Cancel => {
            let l = app.near.drop_opening();
            let mut acts = app.near_do(l);
            acts.push(Action::CancelConnect);
            acts
        }
        Order::BecomeDisplay { machine, right } => {
            let l = app.near.offer(&machine, right);
            app.near_do(l)
        }
        Order::StopDisplay => vec![Action::Disconnect],
        Order::Answer(id, a) => app.near_answer(&id, a),
        Order::Wake { machine } => {
            select(app, &machine);
            app.activate(Target::Connect)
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
        Order::Page { name, value } => page(app, name, &value),
        Order::SignOut(i) => app.activate(Target::AccountMenuSignOut(i as u8)),
        Order::Step { act, .. } => step(app, &act),
        // Fonctions qui ne se montrent pas encore (`vues::dispo`), et bruits que l'app Linux ne fait pas.
        Order::TakeBack { .. } | Order::GiveBack { .. } | Order::Recent(_) | Order::Window(_) | Order::Typed(_) | Order::Sound(_) => Vec::new(),
    }
}

/// Une commande propre à un état de l'ordinateur.
fn ask(app: &mut App, machine: &str, act: &str) -> Vec<Action> {
    if act == "ouvrir" {
        let found = machine.strip_prefix("trouve:").and_then(|k| app.found_at(k)).map(Target::Found);
        let target = found.or_else(|| machine.strip_prefix("console:").and_then(|k| app.ps_new_found().iter().position(|f| f.host_id == k)).map(|i| Target::Ps(PsTarget::FoundCard(i))));
        return target.map(|t| app.activate(t)).unwrap_or_default();
    }
    select(app, machine);
    match act {
        "sonder" => app.activate(Target::Connect),
        "regarder" => app.activate(Target::Watch),
        "reprendreici" => app.near_bring(machine),
        "stopreprend" => app.near_stop_bring(machine),
        "majstation" => app.activate(Target::OfferUpdate),
        "plustard" => app.activate(Target::OfferLater),
        "comptebandeau" => app.activate(Target::WelcomePairedConnect),
        "comptetard" => app.activate(Target::WelcomePairedLater),
        "emprunter" => app.activate(Target::Borrow),
        "annuleremprunt" => app.activate(Target::BorrowCancel),
        "retirer" => app.activate(Target::BorrowRemove),
        "jouer" => app.activate(Target::Ps(PsTarget::Primary)),
        "comptesuivant" => {
            let Some(c) = app.selected_console() else { return Vec::new() };
            let l = c.paired_accounts(&app.store.playstation.accounts);
            let now = c.play_account(&app.store.playstation.accounts).map(|a| a.id.clone());
            let i = l.iter().position(|a| Some(&a.id) == now.as_ref()).unwrap_or(0);
            let n = l.len().max(1);
            app.activate(Target::Ps(PsTarget::AccountPick((i + 1) % n)))
        }
        "consolereglages" => app.activate(Target::Ps(PsTarget::Gear)),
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
        "ordinateur" => app.activate(if app.selected_console().is_some() { Target::Ps(PsTarget::Gear) } else { Target::HostSettings }),
        "ordinateur.veille" => page_at(app, "veille"),
        "ordinateur.apps" => page_at(app, "apps"),
        "ordinateur.reglage" => section(value.split('|').nth(1)).map(|s| app.open_section(false, s)).unwrap_or_default(),
        "reglages.comptes" => app.open_section(true, Section::Accounts),
        "reglages.reglage" => section(value.split('|').next()).map(|s| app.open_section(true, s)).unwrap_or_default(),
        // Une télé n'a pas de navigateur : la version se lit dans « À propos ».
        "appmaj" => app.open_section(true, Section::About),
        "sanscarte" => app.activate(Target::WelcomeCardClose),
        "ajouter" => app.activate(Target::AddCard),
        "rejoindre" => app.activate(Target::JoinCard),
        "compte" => app.activate(Target::AccountSignIn),
        _ => Vec::new(),
    }
}

/// La page de l'ordinateur, ouverte à cette rubrique.
fn page_at(app: &mut App, section: &'static str) -> Vec<Action> {
    app.open_settings(false, Screen::Home);
    app.settings_page = section;
    Vec::new()
}

/// Une rubrique des réglages, par le nom que lui donne la recherche.
fn section(key: Option<&str>) -> Option<Section> {
    Some(match key? {
        "picture" => Section::Picture,
        "sound" => Section::Sound,
        "controls" => Section::Controls,
        "network" => Section::Network,
        "station" => Section::Station,
        "tv" => Section::Tv,
        "gamepads" => Section::Gamepads,
        "accounts" => Section::Accounts,
        "shortcuts" => Section::Shortcuts,
        "about" => Section::About,
        _ => return None,
    })
}

/// Une commande d'une page d'échec, de fin, ou d'accueil vide.
fn step(app: &mut App, act: &str) -> Vec<Action> {
    let host = app.session.as_ref().map(|s| s.host.clone());
    let close = |app: &mut App| if app.session.is_some() { app.session_back() } else { Vec::new() };
    match act {
        // L'accueil sans ordinateur est une page du parcours : Retour n'a rien à y remonter.
        "retour" if app.session.is_none() && app.screen == Screen::Home => obey(app, Order::Leave),
        "accueil" => close(app),
        // La réponse vient de l'autre appareil : l'accueil la montre. Plus personne : reprendre la main.
        "reprendreici" => match host.filter(|h| app.near.there(h).is_some()) {
            Some(h) => {
                let mut acts = close(app);
                select(app, &h);
                acts.extend(app.near_bring(&h));
                acts
            }
            None => step(app, "relier"),
        },
        "relier" => {
            let mut acts = close(app);
            if let Some(h) = host.and_then(|id| app.store.host(&id)) {
                acts.push(Action::Connect { host: h.id.clone(), profile: h.settings.profile });
            }
            acts
        }
        "reveil" => {
            let mut acts = close(app);
            if let Some(h) = &host {
                select(app, h);
            }
            acts.extend(app.activate(Target::Connect));
            acts
        }
        "journal" => {
            let mut acts = close(app);
            acts.extend(app.log_send());
            acts
        }
        "compte" => app.activate(Target::AccountSignIn),
        "redemande" | "ajout" => {
            let mut acts = close(app);
            acts.extend(app.activate(Target::AddCard));
            acts
        }
        "joindre" => {
            let mut acts = close(app);
            acts.extend(app.activate(Target::JoinCard));
            acts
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
        pub fn new() -> Test {
            kybernow_ui::i18n::force_english(false);
            let mut app = App::new(Store::default());
            app.store.hosts.push(serde_json::from_value(serde_json::json!({ "id": "a", "name": "PC du salon", "address": "192.0.2.20", "port": 9443, "user": "u", "settings": {} })).unwrap());
            app.screen = Screen::Home;
            app.live.insert("a".into(), crate::app::HostLive { online: Online::Online, ..Default::default() });
            let mut win = Window::new(kybernow_ui::vues::SHEET, Surface { w: 1920.0, h: 1080.0, k: 1.0, reduced: false });
            win.lagging(0.0);
            let c = Crystal::new(&app, (1920.0, 1080.0), 0.0);
            let mut t = Test { app, c, win, now: 0.0 };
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
                self.c.sync(&self.app, self.now, true);
                self.c.ui.update(&mut self.win, self.now);
                self.c.ui.block.tick(self.now);
                acts.extend(self.c.orders(&mut self.app));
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
        pub fn open(&mut self) {
            self.app.session = Some(SessionUi::new("a", "PC du salon", Profile::Jeu, false));
            self.app.go(Screen::Session);
        }
        pub fn key(&mut self, key: Key) -> Vec<Action> {
            self.c.ui.event(Event::Key { key, ctrl: false, shift: false, repeat: false }, &mut self.win, self.now);
            self.c.ui.event(Event::KeyUp(key), &mut self.win, self.now);
            self.run(32.0)
        }
    }

    #[test]
    fn de_la_telecommande_a_l_image_puis_l_accueil() {
        let mut t = Test::new();
        assert!(t.has("[data-id=connect].vu"), "le bouton principal a le foyer");
        let acts = t.key(Key::Enter);
        assert!(matches!(&acts[..], [Action::Connect { host, .. }] if host == "a"), "{acts:?}");
        t.open();
        t.run(300.0);
        assert!(t.c.ui.mode == Mode::Connecting && owns(&t.app));
        t.app.session.as_mut().unwrap().phase = Phase::Streaming;
        t.run(1500.0);
        assert!(t.c.ui.mode == Mode::Connecting && owns(&t.app), "le lien établi n'est pas encore une image");
        t.app.session.as_mut().unwrap().streamed = true;
        t.run(2500.0);
        assert_eq!(t.c.ui.mode, Mode::Session);
        // La fin se voit dès la demande, et ne se rejoue pas quand la session finit.
        t.app.session.as_mut().unwrap().phase = Phase::Ending;
        t.run(100.0);
        assert!(t.c.ui.mode == Mode::Home && owns(&t.app));
        t.app.session = None;
        t.app.go(Screen::Home);
        t.run(100.0);
        assert_eq!(t.c.ui.mode, Mode::Home, "une télé revient droit à l'accueil");
    }

    #[test]
    fn retour_annule_la_connexion() {
        let mut t = Test::new();
        t.key(Key::Enter);
        t.open();
        t.run(200.0);
        assert!(matches!(&t.key(Key::Escape)[..], [Action::CancelConnect]));
        t.app.session = None;
        t.app.go(Screen::Home);
        t.run(100.0);
        assert_eq!(t.c.ui.mode, Mode::Home);
    }

    #[test]
    fn un_echec_dit_pourquoi_et_propose_la_suite() {
        let mut t = Test::new();
        t.open();
        t.run(200.0);
        t.app.session.as_mut().unwrap().phase = Phase::Ended { error: Some("le décodeur ne répond pas.".into()) };
        t.run(200.0);
        assert!(t.text().contains("La connexion a échoué") && t.text().contains("Le décodeur ne répond pas."), "{}", t.text());
        assert!(t.has(".q-ui .pr.vu"), "Réessayer a le foyer");
        // Un appui déjà parti ne relance rien.
        assert!(t.key(Key::Enter).is_empty());
        t.run(600.0);
        let acts = t.key(Key::Enter);
        assert!(matches!(acts.last(), Some(Action::Connect { .. })), "{acts:?}");
        assert!(t.app.session.is_none());
    }

    #[test]
    fn les_boutons_annonces_font_ce_qu_ils_disent() {
        let mut t = Test::new();
        t.app.pads.push(crate::app::PadInfo { name: "Xbox Wireless Controller".into(), ..Default::default() });
        t.run(50.0);
        assert!(t.has(".lg"), "la légende remplace les flèches de la télécommande");
        t.c.nav(&mut t.app, Nav::NextTab, &mut t.win, t.now);
        t.run(50.0);
        assert_eq!(t.app.store.hosts[0].settings.profile, Profile::Bureau);
        t.c.nav(&mut t.app, Nav::Options, &mut t.win, t.now);
        assert_eq!(t.app.screen, Screen::Settings);
        t.app.go(Screen::Home);
        t.c.nav(&mut t.app, Nav::Add, &mut t.win, t.now);
        assert_eq!(t.app.screen, Screen::Add);
    }

    #[test]
    fn sans_ordinateur_une_page_aide_a_en_trouver_un() {
        let mut t = Test::new();
        t.app.store.hosts.clear();
        t.run(100.0);
        assert_eq!(t.c.ui.step(), Some(View::V0));
        t.choose("[data-a=ajout]");
        assert_eq!(t.app.screen, Screen::Add);
    }

    /// Sans ordinateur, Retour et « Quitter » quittent aussi.
    #[test]
    fn sans_ordinateur_retour_quitte() {
        let mut t = Test::new();
        t.app.store.hosts.clear();
        for near in [false, true] {
            if near { t.app.found = vec![crate::app::Found { name: "PC".into(), address: "192.0.2.41".into(), port: 9443, fingerprint: None }] }
            t.run(700.0);
            assert_eq!(t.c.ui.step(), Some(if near { View::V1 } else { View::V0 }));
            assert_eq!(t.key(Key::Escape), vec![Action::Quit]);
        }
    }

    #[test]
    fn un_titre_s_ouvre_avec_la_session() {
        let mut t = Test::new();
        t.app.titles.insert("a".into(), vec![kybernow_ui::titles::TitleRow { id: "steam-1".into(), name: "Valrouge".into(), opened: true, ..Default::default() }]);
        t.app.shelves.insert("a".into(), kybernow_ui::titles::Shown::Ready);
        t.run(600.0);
        t.c.ui.event(Event::Choose("[data-id=ti-steam-1]".into()), &mut t.win, t.now);
        assert!(matches!(&t.run(32.0)[..], [Action::Connect { .. }]));
        assert_eq!(t.app.take_title("a").map(|t| t.name), Some("Valrouge".into()));
    }

    /// Une Station d'avant la 0.90 : ses quatre groupes se comparent, et rien ne part avant « C'est bien lui ».
    #[test]
    fn une_station_d_avant_se_compare_d_abord() {
        let mut t = Test::new();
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
            let mut t = Test::new();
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
            // Les voisins ne reçoivent rien, même apparus pendant l'attente ; la page dit à qui le code est montré.
            let near = |n: u8| crate::app::Found { name: format!("Voisin {n}"), address: format!("192.0.2.{n}"), port: 9443, fingerprint: None };
            t.app.found = vec![near(51), near(40)];
            assert!(t.app.to_ask().is_empty());
            t.run(300.0);
            assert!(t.text().contains("192.0.2.40"), "{}", t.text());
            // Un autre ordinateur, choisi ensuite dans la liste, ne garde rien de cette adresse.
            t.app.found = vec![crate::app::Found { name: "PC".into(), address: "192.0.2.41".into(), port: 9443, fingerprint: None }];
            t.app.activate(Target::Found(0));
            assert_eq!(t.app.add.verified, None);
            t.app.found.push(near(51));
            assert_eq!(t.app.to_ask().iter().map(|f| f.address.as_str()).collect::<Vec<_>>(), ["192.0.2.41"]);
            t.app.add.asked.push(("PC".into(), "192.0.2.41".into()));
            assert!(t.app.to_ask().is_empty(), "une seule fois");
        }
    }

    /// Retour remonte à « Se connecter » ; de là, il quitte l'app. « Quitter » (EXIT) suit le même chemin.
    #[test]
    fn retour_remonte_puis_quitte() {
        let mut t = Test::new();
        t.run(900.0);
        t.key(Key::Down);
        t.run(300.0);
        assert!(!t.has("[data-id=connect].vu"));
        assert!(!t.key(Key::Escape).contains(&Action::Quit));
        t.run(300.0);
        assert!(t.has("[data-id=connect].vu"));
        assert_eq!(t.key(Key::Escape), vec![Action::Quit]);
    }

    /// Un appareil invité voit les titres que l'ordinateur lui montre ; il ne les ouvre pas.
    #[test]
    fn un_invite_voit_les_titres_sans_les_ouvrir() {
        let mut t = Test::new();
        t.app.titles.insert("a".into(), vec![kybernow_ui::titles::TitleRow { id: "steam-1".into(), name: "Valrouge".into(), when: "Hier".into(), ..Default::default() }]);
        t.app.shelves.insert("a".into(), kybernow_ui::titles::Shown::Look);
        t.app.store.selected = Some("a".into());
        t.run(600.0);
        let say = txv("link.titles.inviteT", &[("personne", &t.app.store.host("a").unwrap().name)]);
        assert!(t.text().contains(&say), "{}", t.text());
        assert!(t.choose("[data-id=ti-steam-1]").iter().all(|a| !matches!(a, Action::Connect { .. })), "rien ne s'ouvre");
    }
}
