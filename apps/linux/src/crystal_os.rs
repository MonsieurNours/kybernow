//! KyberNow Link OS dans les écrans de la 0.90 : le démarrage, le premier réglage, les réglages du boîtier, la veille. Les
//! écrans sont ceux de `kybernow_ui::appli::boitier` ; l'app garde ses étapes et ses actions (`SetupStep`, `OsAction`).

use kybernow_ui::appli::Ui;
use kybernow_ui::appli::boitier::Now;
use kybernow_ui::textes::{tx, txv};
use kybernow_ui::vues::Tint;
use kybernow_ui::vues::boitier::{Facts, Keyboard, Line, Near, Slots, Step, Wifi};

use crate::app::{AddStep, App, Layout, NetKind, OS_SECTIONS, Row, RowKind, Screen, Section, Setting, SetupStep, Target, UpdateState};
use crate::app::{Action, Nav};
use crate::i18n::tr;

/// Les rubriques de l'écran et celles de l'app.
const RUBRICS: [(&str, Section); 9] = [("usage", Section::OsUsage), ("reseau", Section::OsNetwork), ("manettes", Section::OsControllers), ("ecran", Section::OsScreen), ("son", Section::OsSound), ("maj", Section::OsUpdate), ("langue", Section::OsLanguage), ("compte", Section::Accounts), ("avance", Section::OsAdvanced)];

/// Ce que le boîtier montre, s'il a l'écran.
pub fn page(app: &App) -> Option<Now> {
    if !app.is_os() { return None }
    Some(match app.screen {
        Screen::Launch => Now::Boot,
        Screen::Standby => Now::Asleep,
        Screen::Device => Now::Settings,
        Screen::Setup => Now::Setup(match app.setup.step {
            SetupStep::Controller => Step::Controller,
            SetupStep::Language => Step::Language,
            SetupStep::Network if app.net.kind == NetKind::Ethernet && !app.setup.by_wifi => Step::Cable,
            SetupStep::Network if app.setup.wifi.is_empty() && !app.setup.wifi_scanning => Step::Offline,
            SetupStep::Network => Step::Wifi,
            SetupStep::Usage => Step::Place,
            SetupStep::Computer => Step::Computer,
        }),
        // Le premier réglage finit par l'ordinateur : le code à comparer.
        Screen::Add if app.setup.active && app.add.step == AddStep::Code => Now::Setup(Step::Compare),
        Screen::Home if app.layout == Layout::Tv && app.store.hosts.is_empty() && app.store.borrowed.is_empty() && app.store.ps_consoles.is_empty() => Now::Setup(Step::Empty),
        _ => return None,
    })
}

/// Une ligne de l'app, telle que l'écran la montre. Son nom dit où la retrouver : la rubrique, puis son rang.
fn line(section: usize, i: usize, r: &Row) -> Line {
    let (id, name, help) = (format!("ligne:{section}:{i}"), r.label.clone(), r.hint.clone());
    match &r.kind {
        RowKind::Choice { options, current, .. } => Line::Choice { id, name, help, value: options.get(*current).cloned().unwrap_or_default() },
        RowKind::Toggle(on) => Line::Switch { id, name, help, on: *on },
        RowKind::Info(value) => Line::Info { name, help, value: value.clone() },
        RowKind::Action(_) => Line::Act { id, name, help, icon: "suite" },
        RowKind::Button { text, .. } => Line::Act { id, name: text.clone(), help, icon: "suite" },
    }
}

/// Le réglage d'une ligne donnée par l'app.
fn setting(app: &App, id: &str) -> Option<(Section, Setting)> {
    let mut p = id.strip_prefix("ligne:")?.split(':').filter_map(|n| n.parse::<usize>().ok());
    let s = *OS_SECTIONS.get(p.next()?)?;
    Some((s, app.rows(s).get(p.next()?)?.setting))
}

pub fn facts(app: &App) -> Facts {
    let o = app.os.clone().unwrap_or_default();
    let a = &app.store.app;
    let speed = app.net.link_mbps.map(crate::ui::gbit_label);
    let wired = app.net.kind == NetKind::Ethernet;
    let c = if app.screen == Screen::Setup { app.setup.country } else { app.os_country() };
    let zone = if app.screen == Screen::Setup { app.setup.zone } else { crate::country::zone(c, &a.os_timezone) };
    let shown = |s: Section, keep: fn(Setting) -> bool| {
        let k = OS_SECTIONS.iter().position(|x| *x == s).unwrap_or(0);
        app.rows(s).iter().enumerate().filter(|(_, r)| keep(r.setting)).map(|(i, r)| line(k, i, r)).collect::<Vec<_>>()
    };
    let mut more: Vec<(&'static str, Line)> = Vec::new();
    // Ce que les maquettes ne dessinent pas et que le boîtier sait faire.
    more.extend(shown(Section::OsControllers, |s| s == Setting::Pads).into_iter().map(|l| ("manettes", l)));
    more.extend(shown(Section::Shortcuts, |_| true).into_iter().map(|l| ("manettes", l)));
    let keys = crate::shortcuts::whole(app).sections.into_iter().flat_map(|s| s.rows);
    more.extend(keys.map(|r| ("manettes", Line::Info { name: r.action, help: String::new(), value: r.keys })));
    more.extend(shown(Section::OsSound, |_| true).into_iter().map(|l| ("son", l)));
    more.extend(shown(Section::Accounts, |_| true).into_iter().map(|l| ("compte", l)));
    let m = &app.machine;
    let (published, size) = match &app.update { UpdateState::Available { version, size, .. } => (version.clone(), *size), _ => Default::default() };
    let (slots, other) = if !o.failed.is_empty() {
        (Slots::Failed, o.failed.clone())
    } else if !published.is_empty() {
        (if app.os_update.ready.is_some() { Slots::Ready } else { Slots::Published }, published)
    } else if o.ab && !o.other_version.is_empty() {
        (Slots::Done, o.other_version.clone())
    } else {
        (Slots::Current, String::new())
    };
    let progress = app.os_update.error.clone().or_else(|| match (&app.os_update.downloading, &app.update) {
        (Some((done, total)), _) => Some(format!("{} {} %", tr("Téléchargement…", "Downloading…"), if *total > 0 { done * 100 / total } else { 0 })),
        (_, UpdateState::Checking) => Some(tr("Recherche…", "Checking…").into()),
        (_, UpdateState::Failed(e)) => Some(e.clone()),
        _ if size > 0 => Some(crate::ui::device::mb(size)),
        _ => None,
    });
    let pad = app.setup.bt.iter().find(|d| d.connected).map(|d| d.name.clone()).or_else(|| app.pads.first().map(|p| p.name.clone())).filter(|n| !n.is_empty());
    let account = app.store.accounts.first().map(|a| (a.account.name.clone(), a.account.email.clone()));
    let code = app.accounts.flow.code.as_ref().filter(|_| app.setup_code());
    Facts {
        account_code: code.map(|c| c.code.clone()).unwrap_or_default(),
        relay: code.map(|c| crate::model::relay_label(&c.relay)).unwrap_or_default(),
        qr: code.and_then(|c| crate::crystal_steps::qr(&c.url_complete)),
        version: o.version.clone(),
        other,
        slots,
        updates: o.ab,
        model: m.pi.as_ref().map(|p| p.model.clone()).unwrap_or_default(),
        desk: if app.screen == Screen::Setup { app.setup.usage == 1 } else { a.interface == "desktop" },
        pad,
        country: c.name().into(),
        zone: (c.zones.len() > 1).then(|| crate::country::zone_label(zone)),
        network: match app.net.kind {
            NetKind::Ethernet => Some([Some(tr("Câble", "Cable").to_string()), speed.clone()].into_iter().flatten().collect::<Vec<_>>().join(", ")),
            NetKind::Wifi => Some([Some("Wi-Fi".to_string()), app.net.band.clone()].into_iter().flatten().collect::<Vec<_>>().join(", ")),
            NetKind::Unknown => None,
        },
        cable: wired.then(|| if app.net.link_mbps == Some(1000) { tx("linkos.network.n1GbitSTheBest").into() } else { speed.unwrap_or_else(|| app.net.address.clone()) }),
        address: app.net.address.clone(),
        wifi: app.setup.wifi.iter().map(|w| Wifi { name: w.ssid.clone(), bars: 1 + (w.signal.min(99) / 25), locked: w.secured }).collect(),
        scanning: app.setup.wifi_scanning,
        near: app.new_found().iter().map(|f| Near { key: f.key(), name: f.name.clone(), os: String::new(), tint: Tint::Spectre }).collect(),
        friend_code: true,
        who: app.add.asked.first().map(|a| a.0.clone()).unwrap_or_else(|| tr("votre ordinateur", "your computer").into()),
        code: app.add.code.clone(),
        pads: app.pads.iter().map(|p| p.name.clone()).collect(),
        display: format!("{} × {}, {} Hz", m.display.0, m.display.1, m.refresh),
        mode: Some(match a.os_hdmi.as_str() { "2160p60" => tx("linkos.boxSettings.n4kAt60Hz"), "1080p120" => tx("linkos.boxSettings.n1080pAt120Hz"), "1080p60" => tx("linkos.boxSettings.n1080pAt60Hz"), _ => tx("linkos.boxSettings.auto") }.into()),
        cec: Some(a.os_cec),
        sound: format!("HDMI, {} {}", m.audio_channels, tr("voies", "channels")),
        download: o.ab.then_some(a.os_auto_update),
        progress,
        account,
        own_accounts: true,
        ssh: Some(o.ssh),
        more,
        ..Facts::default()
    }
}

/// L'écran suit le boîtier. Vrai : l'écran est à lui.
pub fn sync(ui: &mut Ui, app: &App, last: &mut Option<Now>) -> bool {
    let Some(now) = page(app) else {
        if last.take().is_some() { ui.case_done() }
        return false;
    };
    let f = facts(app);
    let said = match &app.os_loading { Some(_) if app.launched.elapsed().as_millis() > 1200 => tx("linkos.boot.lookingForTheNetwork"), _ => "" };
    if last.as_ref() != Some(&now) {
        let rank = |n: &Option<Now>| match n { Some(Now::Setup(s)) => s.rank(), _ => 0 };
        let back = rank(last) > rank(&Some(now.clone()));
        match &now {
            Now::Boot => ui.case_boot(said.into()),
            Now::Setup(s) => ui.case_step(*s, f, back),
            Now::Settings => {
                let r = RUBRICS.iter().find(|r| r.1 == app.device_section()).map(|r| r.0);
                ui.case_settings(f, r)
            }
            Now::Asleep => ui.case_sleep(),
        }
        *last = Some(now);
    } else {
        ui.case_facts(|x| *x = f);
        if let Some(c) = &mut ui.case && c.said != said { c.said = said.into() }
    }
    // Le mot de passe d'un réseau.
    let open = ui.case.as_ref().is_some_and(|c| c.keyboard.is_some());
    match app.setup.wifi_pick.and_then(|i| app.setup.wifi.get(i)).filter(|_| app.screen == Screen::Setup) {
        Some(w) if !open => ui.case_keyboard(Keyboard { what: "mdp", title: txv("linkos.network.passwordFor", &[("n", &w.ssid)]), secret: true, max: 63, ..Keyboard::default() }),
        None if open => ui.case_close(),
        Some(_) => if let Some(m) = app.setup.net_message.as_ref() {
            let known = ui.case.as_ref().and_then(|c| c.keyboard.as_ref()).is_some_and(|k| k.help == *m);
            // Refusé, ou en cours : le clavier le dit.
            if !known {
                if app.setup.net_busy { if let Some(k) = ui.case.as_mut().and_then(|c| c.keyboard.as_mut()) { (k.help, k.wrong) = (m.clone(), false) } } else { ui.case_refused(m.clone()) }
            }
        },
        None => {}
    }
    true
}

/// Ce que l'écran demande, dans les actions de l'app.
pub fn obey(app: &mut App, act: &str, value: &str) -> Vec<Action> {
    let dir = if value == "-" { -1 } else { 1 };
    let settings = app.screen == Screen::Device;
    let n = |p: &str| act.strip_prefix(p).and_then(|i| i.parse::<usize>().ok());
    if let Some((section, s)) = setting(app, act) {
        app.device_section = OS_SECTIONS.iter().position(|x| *x == section).unwrap_or(app.device_section);
        return app.adjust(s, dir);
    }
    if let Some(i) = n("w-") { return app.activate(Target::SetupWifi(i)) }
    if let Some(i) = n("u-") { app.setup.usage = i; return Vec::new() }
    if let Some(k) = act.strip_prefix("o-") { return app.found_at(k).map_or(Vec::new(), |i| app.activate(Target::Found(i))) }
    match act {
        "rubrique" => {
            if let Some(s) = RUBRICS.iter().find(|r| r.0 == value).map(|r| r.1) { app.device_section = OS_SECTIONS.iter().position(|x| *x == s).unwrap_or(0) }
            Vec::new()
        }
        "retour" | "reseau" | "annule" | "reveille" => app.nav(Nav::Back),
        "ferme" => { let to = std::mem::replace(&mut app.back_to, Screen::Home); app.go(if to == Screen::Device { Screen::Home } else { to }); Vec::new() }
        "suite" => { app.setup.by_wifi = false; app.activate(Target::SetupContinue) }
        "wifi" if settings => app.adjust(Setting::OsWifi, 1),
        "wifi" => { app.setup.by_wifi = true; app.activate(Target::SetupRescan) }
        "encore" => app.activate(Target::SetupRescan),
        "passer" => app.activate(Target::SetupSkip),
        "mdp" => {
            app.setup.password = value.into();
            app.activate(Target::KeyOk)
        }
        "clavier" => { (app.setup.wifi_pick, app.setup.net_message) = (None, None); Vec::new() }
        // La langue se voit tout de suite ; « Continuer » passe à la suite.
        "l-fr" | "l-en" => {
            app.setup_lang((act == "l-fr") as usize);
            app.store.app.language = act[2..].into();
            vec![Action::Language, Action::Save]
        }
        "pays" if settings => app.adjust(Setting::OsCountry, dir),
        "zone" if settings => app.adjust(Setting::OsTimezone, dir),
        "pays" => app.setup_country(dir),
        "zone" => app.setup_zone(dir),
        "ami" => app.activate(Target::JoinCard),
        "finir" => app.finish_setup(),
        "ajoute" => app.activate(Target::AddCard),
        "regler" => { app.open_device_settings(Screen::Home); Vec::new() }
        "usage" => app.adjust(Setting::OsUsage, dir),
        "mode" => app.adjust(Setting::OsHdmi, dir),
        "cec" => app.adjust(Setting::OsCec, 1),
        "associer" => app.adjust(Setting::OsBtPair, 1),
        "lang" => app.adjust(Setting::Language, dir),
        "ssh" => app.adjust(Setting::OsSsh, 1),
        "journal" => app.send_log(),
        "auto" => app.adjust(Setting::OsAutoUpdate, 1),
        "majgo" | "telecharger" => app.adjust(Setting::OsUpdateApply, 1),
        "majtard" => app.adjust(Setting::OsUpdateLater, 1),
        "revenir" => app.adjust(Setting::OsRollback, 1),
        "chercher" => app.adjust(Setting::CheckUpdate, 1),
        "veille" => app.adjust(Setting::OsStandby, 1),
        "redem" if value == "oui" => app.adjust(Setting::OsReboot, 1),
        "arret" if value == "oui" => app.adjust(Setting::OsPoweroff, 1),
        _ => Vec::new(),
    }
}
