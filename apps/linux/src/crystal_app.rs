//! « Réglages de l'app » dans les écrans de la 0.90. Les lignes sont celles de l'app (`App::rows`), rangées dans les rubriques
//! des maquettes ; celles que les maquettes ne dessinent pas se montrent quand même, sous leur nom. Les réglages d'un
//! ordinateur : [`crate::crystal_settings`].

use std::cell::RefCell;
use std::collections::HashMap;

use kybernow_ui::appli::{Ui, Value};
use kybernow_ui::computer_page::part;
use kybernow_ui::textes::{tx, txv};
use kybernow_ui::vues::reglages::{Account, AppSettings, Console, Control, Row, Scope, Section};
use kybernow_ui::vues::reglages_salon::Handheld;
use kybernow_ui::vues::reglages_tele::Log;

use crate::app::{self, Action, App, Confirm, Layout, RowKind, Screen, Section as S, Setting, UpdateState};
use crate::crystal_settings::{flip, line, open};
use crate::i18n::tr;
use crate::journal::JournalStep;
use crate::ps::PsStep;

const APPEARANCES: [&str; 3] = ["auto", "light", "dark"];

/// La clé d'une ligne sans dessin dans les maquettes : sa rubrique dans l'app et son rang. Le nombre de lignes est petit, et
/// chaque clé n'est gardée qu'une fois.
fn key(prefix: &str, i: usize) -> &'static str {
    thread_local!(static KEYS: RefCell<HashMap<String, &'static str>> = RefCell::default());
    let k = format!("{prefix}:{i}");
    KEYS.with_borrow_mut(|m| *m.entry(k.clone()).or_insert_with(|| k.leak()))
}
fn own_line(app: &App, k: &str) -> Option<Setting> {
    let (p, i) = k.split_once(':')?;
    let s = match p { "comptes" => S::Accounts, "raccourcis" => S::Shortcuts, "app" => S::App, _ => return None };
    app.rows(s).get(i.parse::<usize>().ok()?).map(|r| r.setting)
}
/// Les lignes d'une rubrique de l'app, telles quelles.
fn rest(app: &App, prefix: &'static str, s: S, keep: impl Fn(Setting) -> bool) -> Vec<Row> {
    app.rows(s).iter().enumerate().filter(|(_, r)| keep(r.setting)).map(|(i, r)| {
        let row = line(r, key(prefix, i), true);
        // Un bouton qui redit son nom : à la manette, la ligne est le bouton.
        if app.layout.console() && matches!(&r.kind, RowKind::Button { text, .. } if *text == r.label) { Row { control: Control::Action { names: Vec::new(), busy: None }, ..row } } else { row }
    }).collect()
}

fn decodes(app: &App) -> Vec<(String, String)> {
    let m = &app.machine;
    let how = |hw: bool| if hw { tr("par la carte graphique", "by the graphics card") } else { tr("par le processeur", "by the processor") };
    let pi = |hw: bool| if hw && m.pi.is_some() { tr("par le décodeur du Pi", "by the Pi's decoder") } else { how(hw) };
    let mut l = Vec::new();
    if m.decodes("hevc") { l.push(("HEVC".into(), format!("{}{}", pi(m.hw_hevc), if m.hw_hevc444 { tr(", avec texte net", ", with sharp text") } else { "" }))) }
    if m.decodes("h264") { l.push(("H.264".into(), pi(m.hw_h264).into())) }
    if m.decodes("av1") { l.push(("AV1".into(), pi(m.hw_av1).into())) }
    if m.pyrowave { l.push(("PyroWave".into(), how(true).into())) }
    l
}

/// La touche d'un raccourci qui se tient avec Ctrl + Alt + Maj.
fn letter(keys: &str) -> Option<&str> {
    let k = keys.strip_prefix("Ctrl+Alt+")?;
    let k = k.strip_prefix("Maj+").or(k.strip_prefix("Shift+"))?;
    (k.chars().count() == 1).then_some(k)
}

/// Le reste de sa fiche : le système, la carte, le son, la batterie, le réseau.
fn machine(app: &App) -> Vec<(String, String)> {
    let m = &app.machine;
    let gpu = m.gpu.split(" for ").nth(1).unwrap_or(&m.gpu).split(" (").next().unwrap_or("").trim().to_string();
    let net = match app.net.kind {
        app::NetKind::Ethernet => app.net.link_mbps.map_or("Ethernet".into(), |n| format!("Ethernet · {}", crate::ui::gbit_label(n))),
        app::NetKind::Wifi => app.net.band.as_ref().map_or("Wi-Fi".into(), |b| format!("Wi-Fi · {b}")),
        app::NetKind::Unknown => String::new(),
    };
    let memory = m.pi.as_ref().map(|p| format!("{} {}", p.ram_gb, tr("Go", "GB"))).unwrap_or_default();
    let battery = m.battery.map(|(p, ac)| format!("{p}\u{a0}%{}", if ac { tr(", sur secteur", ", plugged in") } else { "" })).unwrap_or_default();
    [
        (tr("Système", "System"), [m.os.as_str(), &m.desktop].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")),
        (tr("Carte graphique", "Graphics card"), gpu),
        (tr("Mémoire", "Memory"), memory),
        (tr("Sortie HDMI", "HDMI output"), m.pi.as_ref().map(|p| format!("{} · {} {} Hz {}", p.hdmi(), app::Machine::height_label(p.max_height()), m.max_hz(p.max_height()), tr("au plus", "at most"))).unwrap_or_default()),
        (tr("Sortie du son", "Sound output"), format!("{} · {} {}", m.audio_name, m.audio_channels, tr("voies", "channels"))),
        (tr("Réseau", "Network"), net),
        (tr("Température", "Temperature"), m.temp_c.map(|t| format!("{}\u{a0}°C", t.round() as i32)).unwrap_or_default()),
        (tr("Batterie", "Battery"), battery),
    ]
    .into_iter()
    .filter(|x| !x.1.is_empty())
    .map(|(a, b)| (a.to_string(), b))
    .collect()
}

/// Les mises à jour de l'app.
fn update(app: &App) -> (Row, bool) {
    let mut row = Row::action("versionapp").named(format!("KyberNow Link {}", app.version), app.rows(S::App).iter().find(|r| r.setting == Setting::UpdateChannel).map_or(String::new(), |r| r.hint.clone()));
    let mut fresh = true;
    match &app.update {
        UpdateState::Checking => (fresh, row.control) = (false, Control::Action { names: Vec::new(), busy: Some(0) }),
        UpdateState::Available { version, .. } => {
            (row.help, fresh) = (Some(txv("settings.stationUpdate.dispo", &[("version", version)])), false);
            row = row.values(vec![tr("Voir", "View").into()]);
        }
        UpdateState::Failed(e) => (row.help, fresh) = (Some(e.clone()), false),
        UpdateState::UpToDate => {}
        UpdateState::Unknown => fresh = false,
    }
    (row, fresh)
}

/// Le nom de cet appareil, que les autres pages disent aussi.
pub fn names(app: &App) -> AppSettings {
    let tv = app.layout == Layout::Tv && !app.is_os();
    AppSettings { device: tr("Cet appareil", "This device").into(), device_inline: crate::crystal_settings::here_name().into(), device_icon: if tv { "tv" } else { "laptop" }, ..AppSettings::default() }
}

pub fn settings(app: &App) -> AppSettings {
    let console = app.layout.console();
    let rows = app.rows(S::App);
    let get = |s: Setting| rows.iter().find(|r| r.setting == s);
    let mine = |s: Setting, k| get(s).map(|r| line(r, k, true));
    let (version, up_to_date) = update(app);
    let texts = app.shortcuts_texts(None);
    let app_part = |k, icon, rows| part(k, icon, Scope::App, rows);
    let journal = if app.journal_preparing { Row::fixed("journal", crate::journal::preparing()).named(crate::journal::title(), "") } else { Row { help: Some(crate::journal::help(app.journal_by_qr()).into()), ..Row::action("journal") } };
    let reminder = Row::switch("rappel", app.store.app.shortcuts_reminder).named(texts.reminder.clone(), texts.reminder_help.clone());
    let again = Row::action("accueil");
    let battery = app.machine.battery.filter(|_| !app.store.hosts.is_empty()).map(|_| {
        let light = app.store.hosts.iter().any(|h| h.settings.battery_light);
        Row::choice("batterie", !light as usize).named(tx("settings.setting.batterie.label"), tr("Alléger limite les sessions à 60 images par seconde ; le débit suit.", "Lighten limits sessions to 60 frames per second; the bitrate follows."))
    });
    let pads = app.rows(S::Gamepads).first().map(|r| Row::action("manettes").values(vec![tx("settings.tv.button.manettes").into()]).named(r.label.clone(), r.hint.clone()));
    let interface = mine(Setting::Interface, "interface");
    let language = mine(Setting::Language, "langue");
    let look = (!console).then(|| Row::choice("apparence", APPEARANCES.iter().position(|a| *a == app.store.app.appearance).unwrap_or(0)).values([tr("Auto", "Auto"), tx("settings.value.apparence.0"), tx("settings.value.apparence.1")].map(String::from).to_vec()));
    let sounds = Row::switch("sons", app.store.app.sounds);
    let mic = mine(Setting::MicDevice, "quelmicro").map(|r| Row { help: Some(tx("settings.setting.quelmicro.help").into()), name: Some(tx("settings.setting.quelmicro.label").into()), ..r });
    let echo = mine(Setting::MicEcho, "echo");
    let channel = mine(Setting::UpdateChannel, "canalapp").map(|r| Row { help: Some(tx("settings.setting.canalapp.help").into()), ..r });
    // Les comptes : au bureau, leur liste a son dessin ; ailleurs, ce sont les lignes de l'app.
    let accounts: Vec<Row> = if console { rest(app, "comptes", S::Accounts, |s| s != Setting::WelcomeAgain) } else {
        rest(app, "comptes", S::Accounts, |s| s == Setting::SyncSettings || s == Setting::AccountAdd && app.last_relay().is_some())
            .into_iter()
            .chain(app.accounts.device_code.as_deref().map(|c| { let (label, hint) = crate::accounts::device_code_texts(c); Row::new("codeappareil").named(label, hint) }))
            .collect()
    };
    let facts = machine(app);
    let list: Vec<(String, String)> = crate::shortcuts::whole(app).sections.into_iter().flat_map(|s| s.rows).map(|r| (r.keys, r.action)).collect();
    // Au bureau, ce qui se fait avec Ctrl + Alt + Maj a son dessin : une touche, ce qu'elle fait. Le reste se lit dessous.
    let (held, other): (Vec<_>, Vec<_>) = list.iter().cloned().partition(|(k, _)| letter(k).is_some());
    let mut seen = Vec::new();
    let held: Vec<(String, String)> = held.into_iter().filter_map(|(k, a)| { let k = letter(&k)?.to_string(); (!seen.contains(&k)).then(|| { seen.push(k.clone()); (k, a) }) }).collect();
    let other = other.into_iter().enumerate().map(|(i, (k, a))| Some(Row::fixed(key("touche", i), k).named(a, "")));
    let mut sections = if console {
        vec![
            app_part("comptes", "accounts", accounts.into_iter().map(Some).collect()),
            app_part("general", "reglages", vec![language, interface, Some(sounds), Some(again)]),
            app_part("appareil", "tv", [pads, battery, mic, echo, Some(journal)].into_iter().chain(kybernow_ui::near::rows(&app.near).into_iter().map(Some)).collect()),
            app_part("raccourcis", "pad", vec![Some(reminder)]),
            app_part("apropos", "info", vec![Some(version), channel]),
        ]
    } else {
        vec![
            app_part("comptes", "accounts", accounts.into_iter().map(Some).collect()),
            app_part("general", "reglages", vec![language, look, interface, Some(sounds), Some(again)]),
            app_part("appareil", "laptop", [mic, echo, battery, pads].into_iter().chain(kybernow_ui::near::rows(&app.near).into_iter().map(Some)).chain(facts.iter().enumerate().map(|(i, (a, b))| Some(Row::fixed(key("fait", i), b.clone()).named(a.clone(), "")))).collect()),
            app_part("raccourcis", "clavier", std::iter::once(Some(reminder)).chain(other).collect()),
            app_part("playstation", "pad", vec![Some(Row::new("psn")), Some(Row::new("consoles"))]),
            app_part("majapp", "update", vec![Some(version), channel]),
            app_part("apropos", "info", vec![Some(journal)]),
        ]
    };
    sections.retain(|s| !s.rows.is_empty() || s.key == "comptes");
    let m = &app.machine;
    let display = format!("{} × {} · {} Hz{}", m.display.0, m.display.1, m.refresh, if m.vrr == Some(true) { tr(", fréquence variable", ", variable refresh") } else { "" });
    let mut card = vec![(tr("Écran", "Screen").to_string(), display.clone()), (tr("Décodage", "Decoding").into(), decodes(app).into_iter().map(|d| d.0).collect::<Vec<_>>().join(", "))];
    card.extend(facts);
    let ps = crate::crystal_ps::world(app);
    let count = |n: usize| if n > 1 { tx("games.accounts.n2Consoles").replace('2', &n.to_string()) } else { tx("games.accounts.n1Console").into() };
    AppSettings {
        sections,
        vars: vec![("version", app.version.into())],
        accounts: app.store.accounts.iter().map(|a| Account { id: a.key(), name: a.label(), mail: if a.account.name.trim().is_empty() { String::new() } else { a.account.email.clone() }, relay: a.relay_label(), ..Account::default() }).collect(),
        usual_relay: "share.kybernow.app".into(),
        chip: [&m.model, &m.os].into_iter().find(|x| !x.is_empty()).cloned().unwrap_or_default(),
        display,
        decodes: decodes(app),
        shortcuts: if console { list } else { held },
        shortcuts_lead: tr("Tenez Ctrl + Alt + Maj, puis :", "Hold Ctrl + Alt + Shift, then:").into(),
        psn: ps.accounts.iter().map(|a| (a.name.clone(), if a.consoles == 0 { String::new() } else { count(a.consoles) })).collect(),
        consoles: ps.list.iter().map(|c| Console { id: c.id.clone(), name: c.name.clone(), detail: if c.ps4 { "PS4" } else { "PS5" }.into(), paired: !c.accounts.is_empty() }).collect(),
        version: format!("{} · {}", app.version, m.os).trim_end_matches(" · ").into(),
        up_to_date,
        facts: card,
        ..names(app)
    }
}

/// « Réglages de l'app » sur un Steam Deck : ses rubriques, et tout ce que l'app règle de plus.
pub fn handheld(app: &App, all: &AppSettings) -> Handheld {
    let pick = |keys: &[&str]| -> Vec<Row> { all.sections.iter().flat_map(|s| &s.rows).filter(|r| keys.contains(&r.key)).cloned().collect() };
    let more = |k, icon, name: &str, rows: Vec<Row>| Section { name: Some(name.into()), ..part(k, icon, Scope::App, rows.into_iter().map(Some).collect()) };
    let title = |k: &str| tx(&format!("settings.section.{k}.title")).to_string();
    let accounts = all.sections.iter().find(|s| s.key == "comptes").map(|s| s.rows.clone()).unwrap_or_default();
    let mut keys: Vec<Row> = pick(&["rappel"]);
    keys.extend(all.shortcuts.iter().enumerate().map(|(i, (k, a))| Row::fixed(key("touche", i), k.clone()).named(a.clone(), "")));
    Handheld {
        interface: ["auto", "desktop", "handheld", "tv"].iter().position(|v| *v == app.store.app.interface).unwrap_or(0),
        resume: false,
        account: app.store.accounts.first().map(|a| (a.label(), a.account.email.clone())),
        version: app.version.into(),
        flatpak: crate::app::flatpak(),
        // La disposition de la manette et la bibliothèque sont à Steam ; la reprise au réveil n'existe pas.
        hidden: vec!["vers", "etapes", "reprise", "langue", "compte", "connecter", "deconnecter", "version", "chercher"],
        more: vec![
            more("general", "reglages", "", pick(&["langue", "batterie", "quelmicro", "echo", "accueil"])),
            more("compte", "accounts", "", accounts),
            more("maj", "update", "", pick(&["versionapp", "canalapp"])),
            more("raccourcis", "clavier", &title("raccourcis"), keys),
            more("appareil", "info", &all.device, pick(&["manettes", "journal"]).into_iter().chain(kybernow_ui::near::rows(&app.near)).chain(all.facts.iter().enumerate().map(|(i, (a, b))| Row::fixed(key("fait", i), b.clone()).named(a.clone(), ""))).collect()),
        ],
    }
}

// MARK: Ce que l'écran demande

pub fn set(app: &mut App, k: &str, v: &Value) -> Vec<Action> {
    let i = match v { Value::Number(n) => *n, _ => 0 };
    if let Some(s) = own_line(app, k) { return choose_line(app, s, i) }
    match k {
        "langue" => app.choose(Setting::Language, i),
        "interface" => app.choose(Setting::Interface, i),
        "apparence" => {
            app.store.app.appearance = APPEARANCES[i.min(2)].into();
            vec![Action::Save]
        }
        "sons" => {
            app.store.app.sounds = i == 1;
            vec![Action::Save]
        }
        "quelmicro" => app.choose(Setting::MicDevice, i),
        "echo" => flip(app, S::App, Setting::MicEcho, i == 1),
        // Un seul réglage pour tous : celui de chaque ordinateur le suit.
        "batterie" => {
            for h in &mut app.store.hosts { h.settings.battery_light = i == 0 }
            vec![Action::Save]
        }
        "rappel" => flip(app, S::Shortcuts, Setting::ShortcutsReminder, i == 1),
        "canalapp" => app.choose(Setting::UpdateChannel, i),
        _ => Vec::new(),
    }
}
/// Une bascule n'a pas de rang : on la fait tourner.
fn choose_line(app: &mut App, s: Setting, i: usize) -> Vec<Action> {
    let choice = [S::Accounts, S::Shortcuts, S::App].into_iter().flat_map(|x| app.rows(x)).any(|r| r.setting == s && matches!(r.kind, RowKind::Choice { .. }));
    app.choose(s, if choice { i } else { usize::MAX })
}

pub fn act(app: &mut App, name: &str, value: &str) -> Vec<Action> {
    if let Some(s) = own_line(app, name) { return app.choose(s, usize::MAX) }
    if let Some(a) = kybernow_ui::near::of_row(&app.near, name) {
        let l = app.near.revoke(&a);
        return app.near_do(l);
    }
    let account = |app: &App| app.store.accounts.iter().position(|a| a.key() == value);
    match name {
        "gerer" => account(app).map(|i| app.choose(Setting::AccountManage(i as u8), usize::MAX)).unwrap_or_default(),
        // La page l'a déjà demandé.
        "sortir" => {
            let Some(a) = account(app).and_then(|i| app.store.accounts.get(i)) else { return Vec::new() };
            app.confirm = Some(Confirm::SignOut { account: a.key(), name: a.label() });
            app.activate(crate::app::Target::ConfirmYes)
        }
        "ajoutercompte" => app.choose(Setting::AccountAdd, usize::MAX),
        "relaisok" => app.account_relay_typed(value),
        "accueil" => app.choose(Setting::WelcomeAgain, usize::MAX),
        "manettes" => app.choose(Setting::Pads, usize::MAX),
        "journal" if value == "annuler" => app.close_journal(),
        "journal" => app.send_log(),
        "versionapp" => match &app.update {
            UpdateState::Available { .. } => app.activate(crate::app::Target::UpdateNotice),
            _ => app.choose(Setting::CheckUpdate, usize::MAX),
        },
        "ajouterpsn" => app.activate(crate::app::Target::PsAddAccount),
        // La page des consoles choisit l'appareil, et le code qu'il montre.
        "envoyerpsn" => app.activate(crate::app::Target::AddPs),
        "associer" => {
            let one = app.store.ps_accounts.first().filter(|_| app.store.ps_accounts.len() == 1).map(|a| a.id.clone());
            let console = value.to_string();
            app.ps_open_step(match one { Some(account) => PsStep::Code { console, account }, None if app.store.ps_accounts.is_empty() => PsStep::Account { console: Some(console) }, None => PsStep::WhichAccount { console } });
            if app.typing_ps() { vec![Action::TextInput] } else { Vec::new() }
        }
        _ => Vec::new(),
    }
}

// MARK: Le journal

/// La télé montre le journal dans sa page ; ailleurs, c'est une question ([`crate::crystal::notice`]).
pub fn log_in_page(app: &App) -> bool {
    app.layout == Layout::Tv && open(app) && app.settings_global
}

/// Où en est l'envoi du journal, à la télé.
/// `since` : quand son QR code est apparu.
pub fn log(ui: &mut Ui, app: &App, since: &mut Option<std::time::Instant>) {
    if !matches!(app.journal, Some(JournalStep::Qr { .. })) { *since = None }
    if !log_in_page(app) { return }
    let state = match &app.journal {
        None => return,
        Some(JournalStep::Preparing) => Log::Preparing,
        Some(JournalStep::Uploading) => Log::Sending,
        Some(JournalStep::Qr { url }) => {
            let qr = crate::crystal_steps::qr(url);
            ui.log_code(qr);
            // Il sert une heure, et une fois.
            Log::Code(60u32.saturating_sub((since.get_or_insert_with(std::time::Instant::now).elapsed().as_secs() / 60) as u32).max(1))
        }
        Some(JournalStep::Opened) => Log::Opened,
        Some(JournalStep::Expired) => Log::Expired,
        Some(JournalStep::OldRelay) => Log::OldRelay,
        Some(JournalStep::TooMany) => Log::TooMany,
        Some(_) => Log::NoRelay,
    };
    ui.log_state(state);
}

/// Sorti de la page pendant l'envoi : rien ne continue sans être montré.
pub fn left_log(app: &mut App) -> Vec<Action> {
    if app.layout == Layout::Tv && app.journal.is_some() && app.screen != Screen::Settings && !app.is_os() { app.close_journal() } else { Vec::new() }
}
