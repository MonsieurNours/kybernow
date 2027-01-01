//! L'icône près de l'horloge : ce que dit son menu et ce que font ses lignes. Le système dessine le menu (GNOME avec
//! l'extension AppIndicator, KDE Plasma) ; `device::tray` le lui donne. Règles : docs/refonte-0.90/SYSTEME.md.

use kybernow_ui::textes::{tx, txv};

use crate::app::{Action, App, LendState, Online, Phase, Screen, Section, SessionId, Setting, Target, UpdateState};
use crate::i18n::tr;
use crate::model::Profile;

/// Ce que l'icône dit d'un coup d'œil ; le premier de la liste qui est vrai.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    #[default]
    Idle,
    Update,
    Session,
    Lent,
    Recording,
    Attention,
    /// Aucun ordinateur en ligne.
    Off,
}

impl Look {
    /// Le nom de son dessin dans la charte (`brand/v3/produits/linux/icons`).
    pub fn name(self) -> &'static str {
        match self { Look::Idle => "idle", Look::Update => "update", Look::Session => "session", Look::Lent => "lent", Look::Recording => "recording", Look::Attention => "attention", Look::Off => "stopped" }
    }
    pub fn text(self) -> &'static str {
        tx(match self { Look::Idle => "system.iconState.idle", Look::Update => "system.iconState.update", Look::Session => "system.iconState.inSession", Look::Lent => "system.iconState.lent", Look::Recording => "system.iconState.recording", Look::Attention => "system.iconState.attention", Look::Off => "system.iconState.noneOnline" })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    None,
    Open,
    Connect(String),
    Wake(String),
    Show(SessionId),
    End(SessionId),
    TakeBack(String),
    Profile(String, Profile),
    Computer(String),
    Restart(String),
    UpdateStation(String),
    Title(String, String),
    SwitchAccount,
    ManageAccount,
    SignOut,
    Add,
    Join,
    Settings,
    Update,
    Full(SessionId),
    Mouse(SessionId, usize),
    Hdr(SessionId),
    Stats(SessionId),
    Shortcuts(SessionId),
    Record(SessionId),
    Quit,
}

/// Une ligne ; `on` : cochée ou non ; `sub` : un sous-menu.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub text: String,
    pub act: Act,
    pub on: Option<bool>,
    pub off: bool,
    pub sub: Vec<Item>,
    pub line: bool,
}

fn item(text: impl Into<String>, act: Act) -> Item {
    Item { text: text.into(), act, on: None, off: false, sub: Vec::new(), line: false }
}
fn said(text: impl Into<String>) -> Item {
    Item { off: true, ..item(text, Act::None) }
}
fn check(text: impl Into<String>, act: Act, on: bool) -> Item {
    Item { on: Some(on), ..item(text, act) }
}
fn sub(text: impl Into<String>, l: Vec<Item>) -> Item {
    Item { sub: l, ..item(text, Act::None) }
}
fn line() -> Item {
    Item { line: true, ..item("", Act::None) }
}
fn m(k: &str) -> &'static str {
    tx(&format!("system.linkMenu.{k}"))
}

fn lent(app: &App, id: &str) -> bool {
    app.live.get(id).and_then(|l| l.lend_view.as_ref()).is_some_and(|v| v.lent())
}

pub fn look(app: &App) -> Look {
    let on = |id: &str| app.live.get(id).is_some_and(|l| matches!(l.online, Online::Online | Online::Away));
    if app.sessions.iter().any(|s| s.recording.as_ref().is_some_and(|r| r.active)) { return Look::Recording }
    if app.store.hosts.iter().any(|h| lent(app, &h.id)) { return Look::Lent }
    if !app.sessions.is_empty() { return Look::Session }
    if matches!(app.update, UpdateState::Available { .. }) { return Look::Update }
    let borrow = app.lend_live.values().any(|l| l.state.is_some_and(|s| s != LendState::Offline));
    if app.store.hosts.iter().any(|h| on(&h.id)) || borrow { Look::Idle } else { Look::Off }
}

/// L'infobulle : « KyberNow Link », et l'état quand il y en a un à dire.
pub fn tooltip(app: &App) -> String {
    match app.sessions.first() {
        Some(s) => txv("system.linkMenu.inSessionOn", &[("n", &s.name)]),
        None => look(app).text().to_string(),
    }
}

pub fn menu(app: &App) -> Vec<Item> {
    let mut l = Vec::new();
    for s in &app.sessions {
        l.push(said(txv("system.linkMenu.inSessionOn", &[("n", &s.name)])));
        // Un ordinateur à soi a sa ligne plus bas, avec « Afficher ».
        if s.guest.is_some() || s.borrow.is_some() { l.push(item(m("show"), Act::Show(s.id))) }
        l.push(item(m(if s.guest.is_some() { "leaveTheShare" } else if s.borrow.is_some() { "giveTheComputerBack" } else { "disconnect" }), Act::End(s.id)));
        if matches!(s.phase, Phase::Streaming) && s.console.is_none() {
            let mut c = vec![check(m("fullScreen"), Act::Full(s.id), app.fullscreen)];
            if s.guest.is_none() {
                let mode = app.store.host(&s.host).map(|h| h.settings.mouse.clone()).unwrap_or_default();
                let at = crate::app::MOUSE_MODES.iter().position(|x| x.0 == mode).unwrap_or(0);
                c.push(sub(m("mouse"), (0..crate::app::MOUSE_MODES.len().min(3)).map(|i| check(m(&format!("mouseChoices.{i}")), Act::Mouse(s.id, i), i == at)).collect()));
            }
            c.push(item(m("statistics"), Act::Stats(s.id)));
            c.push(item(m("shortcuts"), Act::Shortcuts(s.id)));
            // Le temps avance par dix secondes : un menu ouvert ne se redessine pas sans cesse.
            if let Some(r) = s.recording.as_ref().filter(|r| r.allowed) {
                c.push(item(if r.active { txv("system.linkMenu.stopRecording", &[("heure", &kybernow_rules::format::recording_clock(r.secs() / 10 * 10))]) } else { m("recordTheSession").into() }, Act::Record(s.id)));
            }
            l.push(sub(m("sessionControls"), c));
        }
        l.push(line());
    }
    for h in &app.store.hosts {
        let live = app.live.get(&h.id);
        let online = live.map(|x| x.online).unwrap_or_default();
        let off = matches!(online, Online::Offline | Online::Unknown);
        let session = app.session_of_host(&h.id).map(|s| s.id);
        let mut c = Vec::new();
        if let Some(id) = session {
            c.extend([item(m("show"), Act::Show(id)), item(m("disconnect"), Act::End(id))]);
        } else if lent(app, &h.id) {
            c.push(item(m("takeBack"), Act::TakeBack(h.id.clone())));
        } else if off && h.can_wake() {
            let waking = app.is_waking(&h.id);
            c.push(Item { off: waking, ..item(m(if waking { "waking" } else { "wake" }), Act::Wake(h.id.clone())) });
        } else {
            c.push(Item { off, ..item(m("connect"), Act::Connect(h.id.clone())) });
        }
        c.push(line());
        let on = (!h.settings.custom()).then_some(h.settings.profile);
        c.push(sub(m("profile"), [Profile::Jeu, Profile::Bureau, Profile::Max, Profile::Auto].into_iter().enumerate().map(|(i, p)| check(m(&format!("profils.{i}")), Act::Profile(h.id.clone(), p), on == Some(p))).collect()));
        c.push(item(m("computerSettings"), Act::Computer(h.id.clone())));
        if !off {
            c.push(line());
            if app.station(&h.id).is_some_and(crate::app::StationLive::can_restart) { c.push(item(m("restartTheStation"), Act::Restart(h.id.clone()))) }
            if let Some(crate::station_offer::HomeBanner::Update(v)) = app.home_banner(&h.id) {
                c.push(item(txv("system.linkMenu.updateTheStation", &[("version", &v)]), Act::UpdateStation(h.id.clone())));
            }
        }
        let name = if lent(app, &h.id) { format!("{} — {}", h.name, tx("system.iconState.lent")) } else { txv(if off { "system.systemMenu.offline" } else { "system.systemMenu.online" }, &[("n", &h.name)]) };
        l.push(sub(name, c));
    }
    let titles: Vec<Item> = app
        .store
        .hosts
        .iter()
        .filter(|h| matches!(app.live.get(&h.id).map(|x| x.online), Some(Online::Online | Online::Away)))
        .filter(|h| app.shelves.get(&h.id) != Some(&crate::titles::Shown::Look))
        .flat_map(|h| app.titles.get(&h.id).into_iter().flatten().filter(|t| !t.when.is_empty()).take(3).map(move |t| item(format!("{} — {}", t.name, h.name), Act::Title(h.id.clone(), t.id.clone()))))
        .take(6)
        .collect();
    if !titles.is_empty() { l.push(sub(m("recentGamesAndApps"), titles)) }
    if app.store.hosts.is_empty() { l.push(said(m("noComputerOnline"))) }
    l.push(line());
    if let Some(a) = app.store.accounts.first() {
        l.push(sub(txv("system.linkMenu.account", &[("personne", &a.label())]), vec![item(m("switchAccount"), Act::SwitchAccount), item(m("manageAccount"), Act::ManageAccount), item(m("signOut"), Act::SignOut)]));
    }
    l.extend([item(m("openKybernowLink"), Act::Open), item(m("addAComputerOrA"), Act::Add), item(m("joinWithACode"), Act::Join), item(m("appSettings"), Act::Settings)]);
    l.push(match &app.update {
        UpdateState::Available { version, .. } => item(txv("system.linkMenu.kybernowLinkIsReady", &[("version", version)]), Act::Update),
        _ => item(m("checkForUpdates"), Act::Update),
    });
    l.extend([line(), item(m("quitKybernowLink"), Act::Quit)]);
    l
}

/// La fenêtre se ferme, l'app reste : dit une fois.
pub fn first_close() -> (String, String) {
    (tx("system.notification.kybernowLinkIsStillHere").into(), tx("system.notification.ferme.yourComputersAreWaitingNextTo").into())
}

/// L'action ouvre-t-elle la fenêtre de l'app ? Le reste se fait sans la montrer.
pub fn opens(a: &Act) -> bool {
    !matches!(a, Act::None | Act::Wake(_) | Act::End(_) | Act::Profile(..) | Act::TakeBack(_) | Act::Mouse(..) | Act::Hdr(_) | Act::Record(_) | Act::Quit)
}

/// Ce que fait une ligne, dans les actions de l'app. `Show` et `Quit` sont à la boucle.
pub fn obey(app: &mut App, a: &Act) -> Vec<Action> {
    let to = |app: &mut App, id: &str| {
        app.store.selected = Some(id.to_string());
        if app.sessions.is_empty() && app.screen != Screen::Home { app.go(Screen::Home) }
    };
    let session = |app: &mut App, id: SessionId| { app.activate_session(id); };
    match a {
        Act::None | Act::Open | Act::Show(_) | Act::Quit => Vec::new(),
        Act::Connect(h) => { to(app, h); app.activate(Target::Connect) }
        Act::Wake(h) => { to(app, h); app.activate(Target::Wake) }
        Act::TakeBack(h) => { to(app, h); app.activate(Target::TakeBack) }
        Act::End(id) => vec![Action::Disconnect(*id)],
        Act::Profile(h, p) => { to(app, h); app.activate(Target::Chip(*p)) }
        Act::Computer(h) => { to(app, h); app.activate(Target::HostSettings) }
        Act::Restart(h) | Act::UpdateStation(h) => {
            to(app, h);
            app.open_host_section(Section::Station, Screen::Home);
            app.activate(Target::Setting(if matches!(a, Act::Restart(_)) { Setting::StationRestart } else { Setting::StationUpdate }))
        }
        Act::Title(h, t) => {
            let row = app.titles.get(h).and_then(|l| l.iter().find(|r| r.id == *t).cloned());
            to(app, h);
            // Prêté, ou montré seulement : un titre ne reprend pas l'ordinateur à l'ami. L'accueil dit pourquoi.
            if lent(app, h) || app.shelves.get(h) == Some(&crate::titles::Shown::Look) { return Vec::new() }
            app.title_wanted = row.map(|r| (h.clone(), r));
            app.activate(Target::Connect)
        }
        Act::SwitchAccount => app.account_switch(0),
        Act::ManageAccount => app.activate(Target::AccountMenuManage(0)),
        Act::SignOut => app.activate(Target::AccountMenuSignOut(0)),
        Act::Add => app.activate(Target::AddCard),
        Act::Join => app.activate(Target::JoinCard),
        Act::Settings => app.activate(Target::AppSettings),
        Act::Update => if matches!(app.update, UpdateState::Available { .. }) { app.activate(Target::UpdateNotice) } else { app.toast(tr("Recherche de mises à jour…", "Checking for updates…")); vec![Action::CheckUpdate] },
        Act::Full(id) => vec![Action::ToggleFullscreen(Some(*id))],
        Act::Mouse(id, i) => { session(app, *id); app.activate(Target::BarMousePick(*i)) }
        Act::Hdr(id) => { session(app, *id); app.activate(Target::BarHdr) }
        Act::Stats(id) => { session(app, *id); app.activate(Target::BarStats) }
        Act::Shortcuts(id) => { session(app, *id); app.activate(Target::BarShortcuts) }
        Act::Record(id) => { session(app, *id); app.activate(Target::BarRecord) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{HostLive, Layout, SessionUi};
    use crate::model::Store;

    fn app(online: Online) -> App {
        kybernow_ui::i18n::force_english(false);
        let mut a = App::new(Store::default(), Layout::Desktop);
        a.store.hosts.push(crate::app::tests::host());
        let id = a.store.hosts[0].id.clone();
        a.live.insert(id, HostLive { online, ..Default::default() });
        a.go(Screen::Home);
        a
    }
    fn find<'a>(l: &'a [Item], t: &str) -> Option<&'a Item> {
        l.iter().find_map(|i| if i.text == t { Some(i) } else { find(&i.sub, t) })
    }

    #[test]
    fn au_repos_on_se_connecte_sans_ouvrir_l_app_d_abord() {
        let mut a = app(Online::Online);
        let l = menu(&a);
        assert_eq!(look(&a), Look::Idle);
        let c = find(&l, "Se connecter").expect("Se connecter").act.clone();
        assert!(obey(&mut a, &c).iter().any(|x| matches!(x, Action::Connect { .. })));
        assert!(find(&l, "Quitter KyberNow Link").is_some() && find(&l, "Jeu").unwrap().on == Some(true));
    }

    #[test]
    fn en_session_on_y_met_fin_et_on_regle() {
        let mut a = app(Online::Online);
        let host = a.store.hosts[0].id.clone();
        let id = a.new_session_id();
        let mut s = SessionUi::new(id, &host, "PC", Profile::Jeu, false, false, 1);
        s.phase = Phase::Streaming;
        a.open_session(s);
        let l = menu(&a);
        assert_eq!(look(&a), Look::Session);
        assert_eq!(l[0].text, "En session sur PC");
        assert!(l[0].off);
        let end = find(&l, "Se déconnecter").unwrap().act.clone();
        assert_eq!(obey(&mut a, &end), vec![Action::Disconnect(id)]);
        assert!(find(&l, "Commandes de la session").is_some_and(|c| c.sub.len() >= 3));
    }

    #[test]
    fn hors_ligne_rien_ne_se_promet() {
        let a = app(Online::Offline);
        assert_eq!(look(&a), Look::Off);
        let l = menu(&a);
        assert!(find(&l, "Se connecter").is_none_or(|i| i.off), "un ordinateur éteint ne se connecte pas");
        assert!(find(&l, "Redémarrer la Station").is_none());
    }

    #[test]
    fn redemarrer_la_station_si_on_en_a_le_droit() {
        let shown = |s: Option<crate::app::StationLive>| {
            let mut a = app(Online::Online);
            a.live.values_mut().for_each(|l| l.station = s.clone());
            find(&menu(&a), "Redémarrer la Station").is_some()
        };
        let st = crate::app::StationLive { version: "0.13.5".into(), supported: true, ..Default::default() };
        assert!(shown(Some(st.clone())));
        assert!(!shown(Some(crate::app::StationLive { no_restart: true, ..st.clone() })), "ce compte n'en a pas le droit");
        assert!(!shown(Some(crate::app::StationLive { supported: false, ..st })) && !shown(None), "elle ne connaît pas la commande");
    }
}
