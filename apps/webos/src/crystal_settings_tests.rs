//! Un essai par réglage : le changer dans la page change la valeur gardée, ou part à la Station.

use super::*;
use crate::app::{Dialog, HostLive, Section as S};
use crate::computer::Rights;
use crate::crystal::tests::Test;
use kybernow_ui::appli::{Event, Key};
use serde_json::{Value as Json, json};

/// Tout ce qu'une Station de la 0.90 sait dire.
fn everything() -> Json {
    json!({
        "restart_pending": false,
        "screen": { "trigger": "apps", "on_mode_change": "follow", "hdr": "auto", "hdr_desktop_gamma": "2.2" },
        "sound": { "trigger": "apps", "channels": 6, "quality": "standard" },
        "waking": { "others": false, "by": null, "computers": [{ "id": "b", "name": "Portable", "allowed": true, "wakes_this": true }] },
        "awake": { "session": false },
        "idle": { "minutes": 0, "choices": [0, 15, 30, 60] },
        "startup": { "with_computer": true },
        "titles": { "show": true, "guests": "none", "found": 2, "shown": 1 },
        "share": { "enabled": false, "open": true },
        "lend": { "enabled": true, "available": true, "steam": false, "steam_found": true, "apps": [], "host_name": "", "host_default": "Hôte", "duration": 7200 },
        "recordings": { "allowed": true, "keep_days": 30, "folder": "D:\\Vidéos" },
        "update": { "current": "0.90.0", "channel": "stable", "available": false, "installable": true },
    })
}
fn parts(device: &str) -> Vec<(&'static str, Json)> {
    vec![
        ("devices", json!({ "devices": [{ "id": "d1", "name": "Autre", "kind": "tv", "launch": null }, { "id": "d2", "name": device, "kind": "webos", "launch": { "kind": "app", "target": "steam", "name": "Steam", "close_at_end": false, "skip_desktop": false } }] })),
        ("apps", json!({ "suggestions": [{ "kind": "app", "target": "steam", "name": "Steam" }], "apps": [] })),
        ("share", json!({ "enabled": true, "share": { "open": true, "code": "482913", "guests_speak": true, "guests": [] } })),
    ]
}

fn page() -> Test {
    let mut t = Test::new();
    t.app.tv.panel = (3840, 2160);
    (t.app.tv.model, t.app.tv.webos) = ("OLED55".into(), "24".into());
    t.app.store.hosts[0].av1 = true;
    let live = t.app.live.get_mut("a").unwrap();
    live.rights = Some(Rights { kind: "open".into(), text: String::new(), restart: true, update: true, direct: None });
    live.station = StationKnown::Info(StationLive { version: "0.90.0".into(), ..Default::default() });
    let device = t.app.device_name();
    t.app.desks.entry("a".into()).or_default().take(Reply::Read { turn: 0, all: everything(), parts: parts(&device) });
    t
}
/// La page ouverte sur cette rubrique.
fn on(section: &'static str) -> Test {
    let mut t = page();
    t.app.open_settings(false, Screen::Home);
    t.app.settings_page = section;
    let acts = t.run(900.0);
    assert!(t.c.ui.mode == Mode::Settings && t.c.ui.settings_section() == Some(section), "{section} : {:?}", t.c.ui.settings_section());
    assert!(crate::crystal::owns(&t.app));
    assert!(acts.iter().any(|a| matches!(a, Action::Computer { ask: Ask::Read { .. }, .. })), "la Station est relue : {acts:?}");
    t
}
fn on_app(section: &'static str) -> Test {
    let mut t = page();
    t.app.open_settings(true, Screen::Home);
    t.app.settings_page = section;
    t.run(900.0);
    assert_eq!(t.c.ui.settings_section(), Some(section));
    t
}
/// OK sur ces lignes, l'une après l'autre, comme à la télécommande.
fn ok(t: &mut Test, ids: &[&str]) -> Vec<Action> {
    let mut acts = Vec::new();
    for id in ids {
        t.c.ui.choose_tv(id);
        acts.extend(t.run(50.0));
    }
    acts.retain(|a| !matches!(a, Action::Computer { ask: Ask::Read { .. }, .. }));
    acts
}
fn st(t: &Test) -> &HostSettings {
    &t.app.store.hosts[0].settings
}
fn back(t: &mut Test) -> Vec<Action> {
    t.c.ui.event(Event::Key { key: Key::Escape, ctrl: false, shift: false, repeat: false }, &mut t.win, t.now);
    t.run(200.0)
}
/// La demande partie à la Station : la méthode, la route, le corps.
fn asked(acts: &[Action]) -> Vec<(&'static str, String, Json)> {
    acts.iter().filter_map(|a| match a { Action::Computer { host, ask: Ask::Call { method, path, body } } if host == "a" => Some((*method, path.clone(), body.clone().unwrap_or(Json::Null))), _ => None }).collect()
}

#[test]
fn chaque_reglage_de_l_ordinateur_est_garde() {
    let saved = |acts: Vec<Action>| assert_eq!(acts, [Action::Save]);
    let mut t = on("image");
    saved(ok(&mut t, &["profil", "o1"]));
    assert_eq!(st(&t).profile, Profile::Bureau);
    saved(ok(&mut t, &["codec", "o2"]));
    assert_eq!(st(&t).codec, "h264");
    // L'AV1 : à 60 images par seconde au plus, et la page dit pourquoi.
    assert!(ok(&mut t, &["codec", "o3"]).is_empty() && st(&t).codec == "h264");
    back(&mut t);
    saved(ok(&mut t, &["hz", "o2"]));
    assert_eq!(st(&t).fps, 60);
    saved(ok(&mut t, &["codec", "o3"]));
    assert_eq!(st(&t).codec, "av1");
    saved(ok(&mut t, &["revenir"]));
    assert!(!st(&t).is_custom() && st(&t).profile == Profile::Bureau);
    saved(ok(&mut t, &["adaptatif"]));
    assert!(!st(&t).adaptive);
    let hdr = st(&t).hdr;
    saved(ok(&mut t, &["hdr"]));
    assert_eq!(st(&t).hdr, !hdr);
    saved(ok(&mut t, &["transport", "o0"]));
    assert!(!st(&t).reliable_transport() && st(&t).is_custom());
    // Celui du profil n'est pas un écart.
    saved(ok(&mut t, &["transport", "o1"]));
    assert!(st(&t).reliable_transport() && !st(&t).is_custom());
    for (i, h) in [(1, 2160), (2, 1440), (3, 1080), (4, 720), (0, 0)] {
        saved(ok(&mut t, &["hauteur", &format!("o{i}")]));
        assert_eq!(st(&t).resolution, h);
    }
    saved(ok(&mut t, &["modejeu"]));
    assert!(!st(&t).game_mode_hint);
    // Le débit : au curseur, jusqu'au plus haut de la télé, puis celui du profil.
    ok(&mut t, &["debit"]);
    for _ in 0..30 { t.c.ui.event(Event::Key { key: Key::Right, ctrl: false, shift: false, repeat: true }, &mut t.win, t.now) }
    saved(ok(&mut t, &["reg"]));
    assert_eq!(st(&t).mbps, 95);
    saved(ok(&mut t, &["debit", "debauto"]));
    assert_eq!(st(&t).mbps, 0);

    let mut t = on("son");
    for (i, v) in AUDIO.into_iter().enumerate().rev() {
        saved(ok(&mut t, &["voies", &format!("o{i}")]));
        assert_eq!(st(&t).audio, v);
    }
    let mut t = on("commandes");
    t.app.store.hosts[0].settings.xbox360 = false;
    assert_eq!(st(&t).pads_seen(), "asis", "l'ancien « Fidèle » reste");
    for (o, k, former) in [("o2", "xbox", true), ("o1", "dualsense", false), ("o0", "auto", true)] {
        saved(ok(&mut t, &["manette", o]));
        assert_eq!((st(&t).pads_seen(), st(&t).xbox360), (k, former));
    }
    saved(ok(&mut t, &["menucombo"]));
    assert!(!st(&t).combo);
    saved(ok(&mut t, &["menuretour"]));
    assert!(!st(&t).back_opens_menu);
    assert!(!t.text().contains("Ctrl agit comme"), "pas face à un PC");
    t.app.store.hosts[0].os = Some("macOS 26".into());
    t.run(50.0);
    saved(ok(&mut t, &["cmd"]));
    assert_eq!(st(&t).ctrl_command, Some(false));
    let mut t = on("connexion");
    saved(ok(&mut t, &["reconnexion"]));
    assert!(!st(&t).reconnect);
}

/// Sur un écran sans HDR, aucune trace du HDR ; impossible, la page dit pourquoi et rien ne change.
#[test]
fn le_hdr_seulement_la_ou_il_se_peut() {
    let mut t = page();
    t.app.tv.hdr = false;
    let keys = |t: &Test| computer(&t.app, &t.app.store.hosts[0]).sections[0].rows.iter().map(|r| r.key).collect::<Vec<_>>();
    assert!(!keys(&t).contains(&"hdr") && !keys(&t).contains(&"hdrcal"));
    assert!(!settings(&t.app).sections.iter().any(|s| s.rows.iter().any(|r| r.key == "hdrcal")));
    t.app.tv.hdr = true;
    assert!(keys(&t).contains(&"hdr") && keys(&t).contains(&"hdrcal"));
    t.app.live.get_mut("a").unwrap().hdr = Some(app::StationHdr::Windows);
    let r = computer(&t.app, &t.app.store.hosts[0]).sections[0].rows.iter().find(|r| r.key == "hdr").cloned().unwrap();
    assert!(r.off && r.help.unwrap().contains("Windows 11 24H2"));
    assert!(set(&mut t.app, "a", "hdr", &Value::Number(0)).is_empty() && st(&t).hdr);
}

#[test]
fn chaque_reglage_de_la_station_part() {
    let put = |section: &'static str, key: &str, i: Option<usize>, path: &str, body: Json| {
        let mut t = on(section);
        let acts = match i { Some(i) => ok(&mut t, &[key, &format!("o{i}")]), None => ok(&mut t, &[key]) };
        assert_eq!(asked(&acts), [("PUT", path.to_string(), body)], "{key}");
    };
    put("ecrans", "virtuel", Some(1), "screen", json!({ "trigger": "all" }));
    put("ecrans", "jeudef", Some(1), "screen", json!({ "on_mode_change": "restore" }));
    put("ecrans", "hdrpc", None, "screen", json!({ "hdr": "never" }));
    put("ecrans", "gamma", Some(1), "screen", json!({ "hdr_desktop_gamma": "srgb" }));
    put("ecrans", "sonpc", Some(2), "sound", json!({ "trigger": "off" }));
    put("ecrans", "qualite", Some(2), "sound", json!({ "quality": "studio" }));
    put("veille", "reveilpar", Some(1), "wake/by", json!({ "computer": "b" }));
    put("veille", "reveille", None, "wake/others", json!({ "enabled": true }));
    put("veille", "eveille", None, "awake", json!({ "session": true }));
    put("veille", "demarrer", None, "startup", json!({ "with_computer": false }));
    put("veille", "inactives", Some(2), "idle", json!({ "minutes": 30 }));
    put("apps", "titres", None, "titles", json!({ "show": false }));
    put("apps", "titresinv", Some(1), "titles", json!({ "guests": "favourites" }));
    put("apps", "ouvrir", Some(0), "apps/devices/d2", json!({ "launch": null }));
    put("apps", "fermer", None, "apps/devices/d2", json!({ "launch": { "kind": "app", "target": "steam", "close_at_end": true, "skip_desktop": false } }));
    put("invites", "partage", None, "share", json!({ "enabled": true }));
    put("invites", "parler", None, "share", json!({ "guests_speak": false }));
    put("pret", "pretok", None, "lend", json!({ "enabled": false }));
    put("pret", "duree", Some(3), "lend", json!({ "duration": null }));
    put("pret", "steam", Some(1), "lend", json!({ "steam": true }));
    put("videos", "enreg", None, "recordings", json!({ "allowed": false }));
    put("videos", "gardervid", Some(3), "recordings", json!({ "keep_days": 0 }));
    put("maj", "canal", Some(1), "update", json!({ "channel": "beta" }));
}

#[test]
fn les_actions_de_la_station() {
    let mut t = on("ecrans");
    assert_eq!(ok(&mut t, &["essai"]), [Action::Computer { host: "a".into(), ask: Ask::TryScreen }]);
    let mut t = on("maj");
    assert_eq!(ok(&mut t, &["version"]), [Action::Computer { host: "a".into(), ask: Ask::Check }]);
    // Un bouton qui travaille n'en lance pas un second.
    assert!(ok(&mut t, &["version"]).is_empty());
    let mut t = on("maj");
    assert_eq!(ok(&mut t, &["relance"]), [Action::Station { host: "a".into(), op: StationOp::Restart, force: false }]);
    // Une version attend : le même bouton l'installe ; avec l'installateur, la page dit comment.
    let live = |t: &mut Test, setup| t.app.live.get_mut("a").unwrap().station = StationKnown::Info(StationLive { version: "0.90.0".into(), update_available: true, update_version: Some("0.91".into()), installable: true, requires_setup: setup, ..Default::default() });
    let mut t = on("maj");
    live(&mut t, false);
    t.run(50.0);
    assert_eq!(ok(&mut t, &["version"]), [Action::Station { host: "a".into(), op: StationOp::Update, force: false }]);
    let mut t = on("maj");
    live(&mut t, true);
    assert!(t.run(50.0).is_empty() && ok(&mut t, &["version"]).is_empty());
    let h = t.app.store.hosts[0].clone();
    assert!(station(&t.app, &h, &Desk::default()).rows[0].help.as_deref().unwrap().contains("KyberNow-Station-Setup.exe"));
    // Admin : un QR code, qui se referme.
    let mut t = on("maj");
    ok(&mut t, &["admin"]);
    t.run(500.0);
    assert!(t.has(".lo-q") && t.text().contains("192.0.2.20"), "{}", t.text());
    back(&mut t);
    t.run(600.0);
    assert!(!t.has(".lo-q") && t.app.admin_code.is_none() && t.c.ui.mode == Mode::Settings);
    // Retirer demande d'abord.
    ok(&mut t, &["retirer"]);
    t.run(700.0);
    assert!(matches!(t.app.dialog, Some(Dialog::Remove { .. })) && t.has(".q-dia"), "{}", t.text());
    assert!(t.choose("[data-id=oui]").contains(&Action::Save));
    t.run(600.0);
    assert!(t.app.store.hosts.is_empty() && t.app.screen == Screen::Home);
}

/// Un appareil sans confiance garde ses propres réglages et la mise à jour ; hors de chez soi, la page demande d'abord ce qu'il
/// peut.
#[test]
fn les_reglages_fermes_disent_pourquoi() {
    let mut t = page();
    let no = || Rights { kind: "not_trusted".into(), text: "Pas de confiance.".into(), restart: false, update: false, direct: None };
    t.app.live.get_mut("a").unwrap().rights = Some(no());
    t.app.open_settings(false, Screen::Home);
    t.app.settings_page = "veille";
    assert!(t.run(900.0).is_empty(), "rien n'est lu");
    assert!(t.text().contains("Ces réglages demandent un appareil de confiance"), "{}", t.text());
    let mut t = page();
    t.app.desks.clear();
    let live = t.app.live.get_mut("a").unwrap();
    (live.online, live.rights) = (Online::Away, None);
    t.app.open_settings(false, Screen::Home);
    assert!(t.run(300.0).iter().any(|a| matches!(a, Action::Computer { ask: Ask::Read { .. }, .. })));
    replied(&mut t.app, "a", Reply::Rights(no()));
    assert!(t.run(300.0).is_empty(), "fermés, ils ne se relisent pas");
    let c = computer(&t.app, &t.app.store.hosts[0]);
    assert!(!c.trusted && c.path == Path::Relay);
    let v = c.sections.iter().flat_map(|s| &s.rows).find(|r| r.key == "version").unwrap();
    assert_eq!(v.help.as_deref(), Some(app::station_via_relay_text()));
}

/// Refusé, un changement se dit ; à confirmer, il se demande, puis repart avec « confirm ».
#[test]
fn un_refus_et_une_confirmation() {
    let mut t = on("veille");
    ok(&mut t, &["demarrer"]);
    replied(&mut t.app, "a", Reply::Refused { text: "Une fois éteint, il faudra l'allumer.".into(), confirm: Some(("startup".into(), json!({ "with_computer": false }))) });
    t.run(700.0);
    assert!(t.text().contains("Une fois éteint"), "{}", t.text());
    let acts = t.choose("[data-id=oui]");
    assert_eq!(asked(&acts), [("PUT", "startup".to_string(), json!({ "with_computer": false, "confirm": true }))]);
    assert_eq!(t.c.ui.mode, Mode::Settings);
    replied(&mut t.app, "a", Reply::Refused { text: "Prêté.".into(), confirm: None });
    assert_eq!(t.app.toast.as_ref().map(|x| x.0.as_str()), Some("Prêté."));
}

#[test]
fn chaque_reglage_de_l_app() {
    let mut t = on_app("general");
    assert_eq!(ok(&mut t, &["langue", "o2"]), [Action::Language, Action::Save]);
    assert_eq!(t.app.store.app.language, "en");
    ok(&mut t, &["accueil"]);
    assert_eq!(t.app.screen, Screen::Welcome);
    let mut t = on_app("raccourcis");
    let on = t.app.store.app.shortcuts_reminder;
    assert_eq!(ok(&mut t, &["rappel"]), [Action::Save]);
    assert_eq!(t.app.store.app.shortcuts_reminder, !on);
    let mut t = on_app("apropos");
    assert_eq!(ok(&mut t, &["canalapp", "o1"]), [Action::Save, Action::CheckUpdate]);
    assert!(t.app.store.app.beta);
    assert_eq!(ok(&mut t, &["versionapp"]), [Action::CheckUpdate]);
    let mut t = on_app("comptes");
    assert!(ok(&mut t, &["ajoutercompte"]).iter().any(|a| matches!(a, Action::AccountCode { .. })));
    assert_eq!(t.app.screen, Screen::Account);
}

/// Un compte se gère et se quitte d'ici, après une question ; on revient à sa rubrique.
#[test]
fn les_comptes() {
    let mut t = page();
    t.app.store.accounts.push(serde_json::from_value(json!({ "relay": "share.kybernow.app", "account": { "id": "x", "email": "sam@exemple.org", "name": "Sam" } })).unwrap());
    t.app.open_settings(true, Screen::Home);
    t.app.settings_page = "comptes";
    t.run(900.0);
    ok(&mut t, &["gerer:0"]);
    assert_eq!(t.app.screen, Screen::Account);
    t.app.back();
    t.run(900.0);
    assert!(t.app.screen == Screen::Settings && t.c.ui.settings_section() == Some("comptes"));
    ok(&mut t, &["sortir:0"]);
    t.run(700.0);
    assert!(matches!(t.app.dialog, Some(Dialog::SignOut { .. })) && t.has(".q-dia"));
    assert!(t.choose("[data-id=oui]").iter().any(|a| matches!(a, Action::AccountSignOut(_))));
    assert!(t.app.store.accounts.is_empty());
}

/// Chaque réglage d'avant a sa ligne dans la nouvelle page.
#[test]
fn aucun_reglage_ne_disparait() {
    let mut t = page();
    t.app.store.hosts[0].os = Some("macOS 26".into());
    t.app.store.hosts[0].settings.auto = Some(json!({ "at": 1_700_000_000, "network": "Ethernet", "codec": "hevc", "width": 1920, "height": 1080, "refresh": 60 }));
    t.app.store.hosts[0].settings.profile = Profile::Auto;
    t.app.store.hosts[0].last = Some(crate::model::LastSession { median: 8.9, p95: 14.0, seconds: 2520, width: 2560, height: 1440, refresh: 120, codec: "HEVC".into(), mbps: 79.6, hdr: true, at: 1_700_000_000, ..Default::default() });
    let c = computer(&t.app, &t.app.store.hosts[0]);
    let own = settings(&t.app);
    let shown: Vec<&str> = c.sections.iter().chain(&own.sections).flat_map(|s| &s.rows).map(|r| r.key).collect();
    let key = |s: Setting| match s {
        Setting::Resolution => "hauteur",
        Setting::Fps => "hz",
        Setting::Codec => "codec",
        Setting::Hdr => "hdr",
        Setting::HdrCalibrate | Setting::HdrCalibration => "hdrcal",
        Setting::Bitrate => "debit",
        Setting::Adaptive => "adaptatif",
        Setting::GameHint => "modejeu",
        Setting::Audio => "voies",
        Setting::Gamepad => "manette",
        Setting::Combo => "menucombo",
        Setting::BackMenu => "menuretour",
        Setting::CtrlCommand => "cmd",
        Setting::Transport => "transport",
        Setting::Reconnect => "reconnexion",
        Setting::Restart => "relance",
        Setting::Update => "version",
        Setting::Remove => "retirer",
        Setting::Language => "langue",
        Setting::UpdateChannel => "canalapp",
        Setting::Pads => "manettes",
        Setting::AccountAdd => "ajoutercompte",
        Setting::WelcomeAgain => "accueil",
        Setting::SendLog => "journal",
        Setting::ShortcutsReminder => "rappel",
        // La liste est dans la page ; les comptes ont leur essai.
        Setting::ShortcutsSee | Setting::AccountManage(_) | Setting::AccountSignOut(_) => "raccourcis",
    };
    use Setting::*;
    for s in [Resolution, Fps, Codec, Hdr, HdrCalibrate, HdrCalibration, Bitrate, Adaptive, GameHint, Audio, Gamepad, Combo, BackMenu, CtrlCommand, Transport, Reconnect, Restart, Update, Remove, Language, UpdateChannel, Pads, AccountAdd, WelcomeAgain, SendLog, ShortcutsReminder] {
        assert!(shown.contains(&key(s)), "{s:?} manque ({shown:?})");
    }
    for k in ["profil", "retest", "vrr", "sortie", "septun", "derniere", "recue", "mac", "admin", "adresse", "compte"] { assert!(shown.contains(&k), "{k} manque") }
    let shortcuts = kybernow_ui::shortcuts::sheet(&t.app.shortcuts_context(None)).sections.iter().map(|s| s.rows.len()).sum::<usize>();
    assert!(shortcuts > 10 && shown.iter().filter(|k| k.starts_with("touche:")).count() == shortcuts, "toute la liste des raccourcis");
    assert!( own.facts.iter().any(|f| f.1.contains("webOS 24")));
    let row = |k: &str| c.sections.iter().flat_map(|s| &s.rows).find(|r| r.key == k).unwrap();
    assert_eq!(transmitted(t.app.store.hosts[0].last.as_ref().unwrap()), "2560 × 1440 · 120 Hz · HEVC · HDR · 80 Mbit/s");
    assert!(matches!(&row("derniere").control, Control::Fixed(x) if x.contains("8,9") && x.contains("42 min")) && row("derniere").help.as_deref().unwrap().contains("14,0"));
}

/// À la télécommande : la page s'ouvre, Retour remonte niveau par niveau et ramène à l'accueil ; un ancien lien trouve sa
/// rubrique.
#[test]
fn a_la_telecommande() {
    let mut t = page();
    t.app.open_settings(false, Screen::Home);
    t.run(900.0);
    ok(&mut t, &["son", "voies"]);
    for _ in 0..3 { back(&mut t); }
    t.run(600.0);
    assert!(t.app.screen == Screen::Home && t.c.ui.mode == Mode::Home, "{:?}", t.app.screen);
    t.app.open_section(true, S::Accounts);
    t.run(900.0);
    assert_eq!(t.c.ui.settings_section(), Some("comptes"));
}

/// Le journal dit chaque étape : dans la page des réglages, par-dessus l'accueil après un échec.
#[test]
fn le_journal_par_qr_code() {
    use crate::log_send::LogDeposit;
    for page_open in [true, false] {
        let mut t = page();
        let acts = if page_open {
            t.app.open_settings(true, Screen::Home);
            t.run(900.0);
            ok(&mut t, &["appareil", "journal", "voir"])
        } else { t.app.log_send() };
        assert!(acts.iter().any(|a| matches!(a, Action::LogSend { .. })), "{acts:?}");
        t.run(400.0);
        assert!(crate::crystal::owns(&t.app));
        let deposit = LogDeposit { relay: "r".into(), id: "i".into(), owner: "o".into(), url: "https://share.kybernow.app/journal/AAAA#k=BBBB".into(), until: Instant::now() + std::time::Duration::from_secs(3000) };
        for step in [LogStep::Uploading, LogStep::Opened, LogStep::Expired, LogStep::Failed(LogFail::Unreachable), LogStep::Failed(LogFail::OldRelay), LogStep::Failed(LogFail::TooMany), LogStep::Qr(deposit.clone())] {
            let code = matches!(step, LogStep::Qr(_));
            t.app.log.as_mut().unwrap().step = step.clone();
            t.run(600.0);
            assert_eq!(code, t.has(if page_open { ".h-qr b" } else { ".lo-q" }), "{page_open} {step:?} : {}", t.text());
        }
        // « Terminé » retire le dépôt et ramène d'où l'on vient.
        let acts = back(&mut t);
        assert!(acts.iter().any(|a| matches!(a, Action::LogDiscard { .. })) && t.app.log.is_none(), "{page_open} {acts:?}");
        t.run(600.0);
        assert_eq!((t.app.screen, t.c.ui.mode), if page_open { (Screen::Settings, Mode::Settings) } else { (Screen::Home, Mode::Home) });
    }
}

/// Un ordinateur éteint se réveille de sa page.
#[test]
fn reveiller_de_la_page() {
    let mut t = page();
    t.app.store.hosts[0].wake = vec![crate::model::WakeTarget { mac: "00:11:22:33:44:55".into(), ..Default::default() }];
    t.app.live.insert("a".into(), HostLive { online: Online::Offline, ..Default::default() });
    t.app.open_settings(false, Screen::Home);
    t.app.settings_page = "maj";
    t.run(900.0);
    assert!(ok(&mut t, &["reveiller"]).contains(&Action::Wake("a".into())) && t.app.waking() == Some("a"));
}

/// Les traits pointillés des dessins ne bougent pas : rien ne se redessine sans cesse sur une télé.
#[test]
fn les_dessins_sont_figes() {
    let mut t = on("veille");
    t.run(1500.0);
    t.win.paint(t.now);
    t.run(400.0);
    assert_eq!(t.win.paint(t.now).iter().map(|f| f.area()).sum::<i64>(), 0);
}

/// `KN_SHOTS=dossier cargo test … voir_les_pages -- --ignored` : les pages et la session telles que l'app les remplit, à
/// regarder.
#[test]
#[ignore]
fn voir_les_pages() {
    use kybernow_ui::vues::session::Pan;
    let Some(dir) = std::env::var_os("KN_SHOTS").map(std::path::PathBuf::from) else { return };
    kybernow_ui::images::install(|_| None);
    let shot = |t: &mut Test, name: &str| {
        for _ in 0..60 {
            t.run(16.0);
            t.win.paint(t.now);
        }
        let mut p = tiny_skia::Pixmap::new(1920, 1080).unwrap();
        p.fill(tiny_skia::Color::from_rgba8(30, 38, 52, 255));
        p.draw_pixmap(0, 0, t.win.surface.pix.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
        p.save_png(dir.join(format!("{name}.png"))).unwrap();
    };
    for s in ["image", "son", "commandes", "connexion", "maj"] {
        let mut t = on(s);
        shot(&mut t, &format!("ordinateur-{s}"));
    }
    for s in ["comptes", "appareil", "raccourcis", "apropos"] {
        let mut t = on_app(s);
        shot(&mut t, &format!("app-{s}"));
    }
    let mut t = on_app("appareil");
    ok(&mut t, &["hdrcal"]);
    shot(&mut t, "hdr");
    let mut t = page();
    t.open();
    t.run(300.0);
    let s = t.app.session.as_mut().unwrap();
    (s.phase, s.streamed, s.hdr, s.game_hint) = (crate::app::Phase::Streaming, true, Some(HdrUi { on: true, reason: None }), true);
    s.stats = Some(crate::app::Stats { latency_ms: Some(8.4), fps: 119.6, mbps: 61.2, codec: "HEVC".into(), mode: "3840 × 2160".into(), path: [Some(1.0); 6], history: vec![8.0, 8.4, 9.0, 8.2], bitrate_history: vec![60.0, 61.0, 59.0, 61.0], ..Default::default() });
    t.run(2500.0);
    t.app.ask_menu();
    shot(&mut t, "session-menu");
    for (p, n) in [(Pan::Image, "image"), (Pan::Sound, "son"), (Pan::Controls, "commandes"), (Pan::Share, "partager"), (Pan::Stats, "stats")] {
        t.c.ui.board.as_mut().unwrap().panel(p, true, None);
        shot(&mut t, &format!("session-{n}"));
    }
}

/// « Connexion directe » : absente face à une Station d'avant ; permise, elle s'allume pour la session aussi ; refusée,
/// un téléviseur de confiance l'autorise du même geste, sinon elle reste grisée.
#[test]
fn la_connexion_directe() {
    for (said, open, shown, usable, granted) in [(None, true, false, false, false), (Some(true), false, true, true, false), (Some(false), true, true, true, true), (Some(false), false, true, false, false)] {
        let mut t = page();
        let r = t.app.live.get_mut("a").unwrap().rights.as_mut().unwrap();
        r.direct = said;
        if !open { r.kind = "not_trusted".into() }
        let mut all = everything();
        all["away"] = json!({ "remote_access": true, "direct": false });
        let device = t.app.device_name();
        t.app.desks.get_mut("a").unwrap().take(Reply::Read { turn: 0, all, parts: parts(&device) });
        let c = computer(&t.app, &t.app.store.hosts[0]);
        assert_eq!(c.sections.iter().flat_map(|s| &s.rows).any(|r| r.key == "directe"), shown, "{said:?}");
        assert_eq!(c.direct_allowed, usable, "{said:?}, {open}");
        assert_eq!(c.direct_for_all, granted, "ce que l'allumer d'ici change pour les autres appareils");
        assert!(!t.app.store.hosts[0].settings.direct, "éteinte au départ");
        // Ce que la télé en dit, la ligne choisie : ce qu'elle demande, pourquoi elle est grisée, ou pour qui elle vaut.
        t.app.open_settings(false, Screen::Home);
        t.app.settings_page = "connexion";
        t.run(900.0);
        let page = t.text();
        let adm = txv("settings.path.adm", &[("n", "PC du salon")]);
        assert_eq!((page.contains(&adm), page.contains(tx("settings.path.tous"))), (shown && !usable, granted), "{page}");
        if !usable { continue }
        let acts = set(&mut t.app, "a", "directe", &Value::Number(1));
        assert!(matches!(&acts[..2], [Action::Save, Action::Direct(h, true)] if h == "a") && t.app.store.hosts[0].settings.direct);
        assert_eq!(acts.iter().any(|a| matches!(a, Action::Computer { .. })), granted);
        assert_eq!(computer(&t.app, &t.app.store.hosts[0]).direct_for_all, granted, "la phrase reste après le geste");
    }
}

/// Hors de chez soi, la mise à jour se lance d'ici si la Station le permet, et se suit jusqu'au bout.
#[test]
fn la_station_se_met_a_jour_de_loin_quand_elle_le_permet() {
    use crate::app::{Online, StationKnown, StationLive, StationOp};
    let mut t = Test::new();
    let id = t.app.store.hosts[0].id.clone();
    t.app.store.selected = Some(id.clone());
    let new = |version: &str| StationKnown::Info(StationLive { version: version.into(), update_available: true, update_version: Some("0.91.0".into()), installable: true, ..Default::default() });
    let l = t.app.live.entry(id.clone()).or_default();
    (l.online, l.station) = (Online::Away, new("0.90.0"));
    assert!(t.app.banner_update().is_empty());
    t.app.live.get_mut(&id).unwrap().far_update = true;
    assert_eq!(t.app.banner_update(), vec![Action::Station { host: id.clone(), op: StationOp::Update, force: false }]);
    t.app.station_answer(&id, StationOp::Update, Ok(Some("0.91.0".into())));
    t.app.station_seen_from_afar(&id);
    assert_eq!(t.app.station_waiting(), Some(id.as_str()), "encore l'ancienne version");
    t.app.live.get_mut(&id).unwrap().station = new("0.91.0");
    t.app.station_seen_from_afar(&id);
    assert!(t.app.station_waiting().is_none() && t.app.station.as_ref().is_some_and(|s| s.done));
    // Coupé pendant la demande : la version annoncée s'attend, sans échec ; un refus pendant le suivi l'arrête.
    use crate::app::{StationPhase, StationRefusal};
    t.app.live.get_mut(&id).unwrap().station = new("0.90.0");
    t.app.station_answer(&id, StationOp::Update, Err(StationRefusal::Cut));
    assert!(matches!(&t.app.station.as_ref().unwrap().phase, StationPhase::Waiting { target: Some(v), .. } if v == "0.91.0"));
    t.app.station_refused_from_afar("un-autre");
    assert_eq!(t.app.station_waiting(), Some(id.as_str()));
    t.app.station_refused_from_afar(&id);
    assert!(t.app.station_waiting().is_none() && t.app.station.as_ref().is_some_and(|s| s.message.is_some() && !s.done));
    // Redémarrer reste impossible de loin.
    t.app.station = None;
    assert!(t.app.station_ask(&id, StationOp::Restart, false).is_empty());
}
