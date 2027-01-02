//! Un essai par réglage : le changer dans la page change la valeur gardée, ou part à la Station.

use super::*;
use crate::app::{AddStep, NetInfo, StationLive};
use crate::computer::Reply;
use crate::crystal::tests::Test;
use kybernow_ui::appli::{Event, Key, Mode};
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
        "lend": { "enabled": true, "available": true, "steam": false, "steam_found": true, "apps": [{ "kind": "app", "target": "steam", "name": "Steam" }], "host_name": "", "host_default": "Hôte", "duration": 7200 },
        "recordings": { "allowed": true, "keep_days": 30, "folder": "D:\\Vidéos" },
        "update": { "current": "0.90.0", "channel": "stable", "available": false, "installable": true },
    })
}
fn parts() -> Vec<(&'static str, Json)> {
    vec![
        ("devices", json!({ "devices": [{ "id": "d1", "name": "Salon", "kind": "tv", "launch": null }, { "id": "d2", "name": "Cet appareil", "kind": "linux", "launch": { "kind": "app", "target": "steam", "name": "Steam", "close_at_end": false, "skip_desktop": false } }] })),
        ("apps", json!({ "suggestions": [{ "kind": "app", "target": "steam", "name": "Steam" }], "apps": [{ "kind": "app", "target": "edit", "name": "Éditeur" }] })),
        ("titles", json!({ "titles": [{ "id": "steam:1", "name": "Un jeu", "source": "steam", "shown": true, "favourite": false }, { "id": "app 2", "name": "Une app", "source": "app", "kind": "app", "shown": false, "favourite": false }] })),
        ("share", json!({ "enabled": true, "share": { "open": true, "code": "KQ7M-4XPA", "link": "https://exemple.org/p", "guests_speak": true, "guests": [{ "id": "g1", "name": "Sam", "role": "player" }, { "id": "g2", "name": "Lou", "device": "Téléphone", "pending": true }] } })),
        ("friends", json!({ "friends": [{ "id": "f", "name": "Sam", "slots": [{ "days": [2], "start": "18:00", "end": "22:00" }] }] })),
        ("recordings", json!({ "free": 412e9, "files": [{ "name": "partie 1.mp4", "size": 3e8, "modified": 1_700_000_000, "duration_ms": 90_000 }] })),
    ]
}

fn page(layout: Layout) -> Test {
    let mut t = Test::new(layout);
    t.app.device_name = "Cet appareil".into();
    t.app.machine.pyrowave = true;
    (t.app.machine.hw_hevc, t.app.machine.hw_av1) = (true, true);
    t.app.store.hosts[0].pyrowave = true;
    t.app.store.hosts[0].wake = vec![crate::model::WakeCard { mac: "00:11:22:33:44:55".into(), armed: Some(true), ..Default::default() }];
    let live = t.app.live.get_mut("a").unwrap();
    live.rights = Some(crate::computer::Rights { kind: "open".into(), text: String::new(), restart: true, update: true, direct: None });
    live.station = Some(StationLive { version: "0.90.0".into(), supported: true, ..Default::default() });
    t.app.desks.entry("a".into()).or_default().take(Reply::Read { turn: 0, all: everything(), parts: parts() });
    t
}
/// La page ouverte sur cette rubrique.
fn on(layout: Layout, section: &'static str) -> Test {
    let mut t = page(layout);
    t.app.open_settings(false, Screen::Home);
    t.app.settings_page = section;
    let acts = t.run(900.0);
    assert!(t.c.ui.mode == Mode::Settings && t.c.ui.settings_section() == Some(section), "{section} : {:?}", t.c.ui.settings_section());
    assert!(acts.iter().any(|a| matches!(a, Action::Computer { ask: Ask::Read { .. }, .. })), "la Station est relue : {acts:?}");
    t
}
fn on_app(section: &'static str) -> Test {
    let mut t = page(Layout::Desktop);
    t.app.open_settings(true, Screen::Home);
    t.app.settings_page = section;
    t.run(900.0);
    assert_eq!(t.c.ui.settings_section(), Some(section));
    t
}
fn click(t: &mut Test, q: &str) -> Vec<Action> {
    assert!(t.has(q), "{q} n'est pas dans la page : {}", t.text());
    let acts = t.choose(q);
    t.run(300.0);
    acts
}
fn pick(t: &mut Test, key: &str, i: usize) -> Vec<Action> {
    click(t, &format!("[data-v=\"{key}|{i}\"]"))
}
fn flip_it(t: &mut Test, key: &str) -> Vec<Action> {
    click(t, &format!("[data-a=bascule][data-v={key}]"))
}
fn st(t: &Test) -> &HostSettings {
    &t.app.store.hosts[0].settings
}
/// La demande partie à la Station : la méthode, la route, le corps.
fn asked(acts: &[Action]) -> Vec<(&'static str, String, Json)> {
    acts.iter().filter_map(|a| match a { Action::Computer { host, ask: Ask::Call { method, path, body } } if host == "a" => Some((*method, path.clone(), body.clone().unwrap_or(Json::Null))), _ => None }).collect()
}

#[test]
fn chaque_reglage_de_cet_appareil_est_garde() {
    let saved = |acts: &[Action]| assert!(acts.contains(&Action::Save), "{acts:?}");
    let mut t = on(Layout::Desktop, "image");
    saved(&click(&mut t, "[data-a=profil][data-v=\"1\"]"));
    assert_eq!(st(&t).profile, Profile::Bureau);
    saved(&click(&mut t, "[data-a=format][data-v=h264]"));
    assert_eq!(st(&t).codec, "h264");
    saved(&click(&mut t, "[data-a=format][data-v=pyrowave]"));
    assert_eq!(st(&t).codec, "pyrowave");
    saved(&click(&mut t, "[data-a=format][data-v=auto]"));
    saved(&pick(&mut t, "couleurs", 1));
    assert!(st(&t).yuv444);
    saved(&pick(&mut t, "transport", 1));
    assert!(st(&t).reliable);
    saved(&flip_it(&mut t, "adaptatif"));
    assert!(!st(&t).adaptive);
    // L'agrandissement : la valeur du profil tant que l'on n'y touche pas, puis le choix.
    assert!(st(&t).upscale.is_none() && st(&t).upscales(false, false) != (st(&t).profile == Profile::Jeu));
    assert!(!st(&t).upscales(true, false), "sur batterie, éteint tant que l'on n'y touche pas");
    // Une coupure retenue s'efface dès qu'on l'allume, sans session ; un choix allumé n'en tient pas compte.
    let profile = st(&t).profile.id();
    t.app.cuts.add(profile);
    assert!(t.app.keep_cuts() && t.app.store.app.upscale_cuts == [profile] && !st(&t).upscales(false, true));
    saved(&set(&mut t.app, "a", "agrandir", &Value::Number(1)));
    assert!(st(&t).upscales(true, true) && !t.app.cuts.has(profile) && t.app.store.app.upscale_cuts.is_empty());
    saved(&set(&mut t.app, "a", "agrandir", &Value::Number(0)));
    saved(&set(&mut t.app, "a", "nettete", &Value::Number(70)));
    assert_eq!((st(&t).upscale, st(&t).upscales(false, false), st(&t).sharpness), (Some(false), false, 70));
    saved(&pick(&mut t, "hz", 2));
    assert_eq!(st(&t).fps, 60);
    saved(&pick(&mut t, "sync", 1));
    assert_eq!(st(&t).display, "vsync");
    let kept = st(&t).keep_last_image;
    saved(&flip_it(&mut t, "garder"));
    assert_eq!(st(&t).keep_last_image, !kept);
    let own = st(&t).virtual_display;
    saved(&flip_it(&mut t, "ecranvirtuel"));
    assert_eq!(st(&t).virtual_display, !own);
    // Le débit : une valeur, puis celle du profil.
    saved(&set(&mut t.app, "a", "debit", &Value::Number(120)));
    assert_eq!(st(&t).mbps, 120);
    t.run(100.0);
    saved(&click(&mut t, "[data-a=debitauto]"));
    assert_eq!(st(&t).mbps, 0);
    // Une définition sur mesure garde sa largeur ; en choisir une autre l'oublie.
    saved(&set(&mut t.app, "a", "taille", &Value::Size(1600, 1000)));
    assert_eq!((st(&t).resolution_width, st(&t).resolution), (1600, 1000));
    assert_eq!(t.app.session_mode(&t.app.store.hosts[0].clone()).0, 1600);
    t.run(100.0);
    saved(&pick(&mut t, "def", 0));
    assert_eq!((st(&t).resolution_width, st(&t).resolution), (0, 0));
    set(&mut t.app, "a", "codec", &Value::Number(2));
    t.run(100.0);
    saved(&click(&mut t, "[data-a=revenir]"));
    assert!(!st(&t).custom());

    let mut t = on(Layout::Desktop, "son");
    pick(&mut t, "voies", 1);
    assert_eq!(st(&t).audio, "stereo");

    let mut t = on(Layout::Desktop, "commandes");
    pick(&mut t, "souris", 2);
    assert_eq!(st(&t).mouse, "game");
    pick(&mut t, "stylet", 1);
    assert_eq!(st(&t).pen, crate::pen::MODES[1]);
    pick(&mut t, "immersif", 1);
    assert_eq!(st(&t).immersive, "always");
    pick(&mut t, "menu", 1);
    assert_eq!(st(&t).menu, crate::app::MENU[1]);
    let shared = st(&t).clipboard;
    flip_it(&mut t, "presse");
    assert_eq!(st(&t).clipboard, !shared);
    // « Manette vue par les jeux » : l'ancien choix se lit, le nouveau vaut aussi pour la session en cours.
    t.app.store.hosts[0].settings.xbox360 = false;
    assert_eq!(st(&t).pads_seen(), "asis");
    for (i, k, former) in [(2, "xbox", true), (1, "dualsense", false), (0, "auto", true)] {
        pick(&mut t, "manette", i);
        assert_eq!((st(&t).pads_seen(), st(&t).xbox360), (k, former));
    }
    let id = t.app.new_session_id();
    t.app.open_session(crate::app::SessionUi::new(id, "a", "PC", crate::model::Profile::Jeu, false, false, 1));
    t.app.choose(crate::app::Setting::Xbox360, 2);
    assert_eq!((st(&t).pads_seen(), t.app.session_by(id).unwrap().pads_seen), ("xbox", "xbox"));
    t.app.close_session(id);
    t.app.open_settings(false, Screen::Home);
    t.run(900.0);

    let mut t = on(Layout::Desktop, "connexion");
    let again = st(&t).reconnect;
    flip_it(&mut t, "reconnexion");
    assert_eq!(st(&t).reconnect, !again);
    saved(&set(&mut t.app, "a", "mac", &Value::Text("3c7c3f12abcd".into())));
    assert_eq!(t.app.store.hosts[0].mac.as_deref(), Some("3C:7C:3F:12:AB:CD"));
    assert!(set(&mut t.app, "a", "mac", &Value::Text("3c7".into())).is_empty());
    saved(&set(&mut t.app, "a", "mac", &Value::Text(String::new())));
    assert_eq!(t.app.store.hosts[0].mac, None);
}

/// « Connexion directe » : absente face à une Station d'avant ; grisée si Admin ne l'autorise pas ; un appareil de
/// confiance l'autorise du même geste.
#[test]
fn la_connexion_directe() {
    let with = |said: Option<bool>, away: bool, open: bool| {
        let mut t = page(Layout::Desktop);
        let r = t.app.live.get_mut("a").unwrap().rights.as_mut().unwrap();
        r.direct = said;
        if !open { r.kind = "not_trusted".into() }
        let mut all = everything();
        all["away"] = json!({ "remote_access": away, "direct": false });
        t.app.desks.get_mut("a").unwrap().take(Reply::Read { turn: 0, all, parts: parts() });
        t
    };
    let host = |t: &Test| t.app.store.hosts[0].clone();
    let allowed = |t: &Test| station_page::direct_allowed(t.app.live["a"].rights.as_ref(), &t.app.desks["a"]);
    let grant = |t: &Test| station_page::direct_grant(t.app.live["a"].rights.as_ref(), &t.app.desks["a"]);
    let t = with(None, true, true);
    assert_eq!(allowed(&t), None);
    assert!(!HostSettings::default().direct, "éteinte au départ");
    // Permise : ce seul réglage change, les sessions suivent.
    let mut t = with(Some(true), false, true);
    let acts = set(&mut t.app, "a", "directe", &Value::Number(1));
    assert!(matches!(&acts[..], [Action::Save, Action::Direct(h, true)] if h == "a") && host(&t).settings.direct);
    // Refusée : de confiance, elle s'autorise ; sinon, elle ne se touche pas.
    let mut t = with(Some(false), true, true);
    assert!(grant(&t));
    let acts = set(&mut t.app, "a", "directe", &Value::Number(1));
    assert!(matches!(&acts[..], [Action::Save, Action::Direct(_, true), Action::Computer { .. }]));
    assert_eq!(allowed(&t), Some(true), "montrée tout de suite");
    for (away, open) in [(false, true), (true, false)] {
        let t = with(Some(false), away, open);
        assert!(!grant(&t) && allowed(&t) == Some(false));
    }
}

#[test]
fn le_micro_et_la_camera() {
    let mut t = page(Layout::Desktop);
    t.app.mics = vec!["Micro USB".into()];
    t.app.open_settings(false, Screen::Home);
    t.app.settings_page = "son";
    t.run(900.0);
    let before = st(&t).mic;
    if t.has("[data-v=micro]") {
        flip_it(&mut t, "micro");
        assert_eq!(st(&t).mic, !before);
    }
    let big = st(&t).camera_1080;
    if t.has("[data-v=\"camera|1\"]") {
        pick(&mut t, "camera", !big as usize);
        assert_eq!(st(&t).camera_1080, !big);
    }
}

#[test]
fn chaque_reglage_de_la_station_part() {
    let put = |section: &'static str, key: &str, i: Option<usize>, path: &str, body: Json| {
        let mut t = on(Layout::Desktop, section);
        let acts = match i { Some(i) => pick(&mut t, key, i), None => flip_it(&mut t, key) };
        assert_eq!(asked(&acts), [("PUT", path.to_string(), body)], "{key}");
        t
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
    put("invites", "partage", None, "share", json!({ "enabled": true }));
    put("invites", "parler", None, "share", json!({ "guests_speak": false }));
    put("pret", "pretok", None, "lend", json!({ "enabled": false }));
    put("pret", "duree", Some(3), "lend", json!({ "duration": null }));
    put("pret", "steam", Some(1), "lend", json!({ "steam": true }));
    put("videos", "enreg", None, "recordings", json!({ "allowed": false }));
    put("videos", "gardervid", Some(3), "recordings", json!({ "keep_days": 0 }));
    put("maj", "canal", Some(1), "update", json!({ "channel": "beta" }));
    let mut t = page(Layout::Desktop);
    assert_eq!(asked(&set(&mut t.app, "a", "prenom", &Value::Text("Sam".into()))), [("PUT", "lend".to_string(), json!({ "host_name": "Sam" }))]);
    assert_eq!(asked(&set(&mut t.app, "a", "dossier", &Value::Text("E:\\".into()))), [("PUT", "recordings".to_string(), json!({ "folder": "E:\\" }))]);
}

#[test]
fn les_actions_de_la_station() {
    let mut t = on(Layout::Desktop, "ecrans");
    let acts = pick(&mut t, "essai", 0);
    assert!(acts.contains(&Action::Computer { host: "a".into(), ask: Ask::TryScreen }), "{acts:?}");
    let mut t = on(Layout::Desktop, "maj");
    assert!(pick(&mut t, "version", 0).contains(&Action::Computer { host: "a".into(), ask: Ask::Check }));
    // Un bouton qui travaille n'en lance pas un second.
    assert!(pick(&mut t, "version", 0).is_empty());
    let mut t = on(Layout::Desktop, "maj");
    assert!(pick(&mut t, "relance", 0).iter().any(|a| matches!(a, Action::Station { .. })));

    let mut t = on(Layout::Desktop, "invites");
    assert!(t.text().contains("K Q 7 M 4 X P A") && t.text().contains("Lou"), "{}", t.text());
    assert_eq!(asked(&click(&mut t, "[data-a=accepte]")), [("POST", "share/guest/g2/accept".to_string(), Json::Null)]);
    assert_eq!(asked(&act(&mut t.c.ui, &mut t.app, "a", "role", "0|2")), [("POST", "share/guest/g1".to_string(), json!({ "role": "kbm" }))]);
    assert_eq!(asked(&act(&mut t.c.ui, &mut t.app, "a", "sort", "0")), [("DELETE", "share/guest/g1".to_string(), Json::Null)]);
    assert_eq!(asked(&click(&mut t, "[data-a=nouveau]")), [("POST", "share/code".to_string(), Json::Null)]);
    assert!(click(&mut t, "[data-a=copier]").contains(&Action::CopyText("https://exemple.org/p".into())));

    let mut t = on(Layout::Desktop, "pret");
    assert_eq!(asked(&act(&mut t.c.ui, &mut t.app, "a", "ajapp", "Éditeur")), [("PUT", "lend".to_string(), json!({ "apps": [{ "kind": "app", "target": "steam" }, { "kind": "app", "target": "edit" }] }))]);
    assert_eq!(asked(&act(&mut t.c.ui, &mut t.app, "a", "retapp", "0")), [("PUT", "lend".to_string(), json!({ "apps": [{ "kind": "app", "target": "edit" }] }))]);

    let mut t = on(Layout::Desktop, "videos");
    assert!(t.text().contains("1 min"));
    assert!(click(&mut t, "[data-a=telecharger]").contains(&Action::Computer { host: "a".into(), ask: Ask::Download { name: "partie 1.mp4".into(), play: false } }));
    assert_eq!(asked(&act(&mut t.c.ui, &mut t.app, "a", "efface", "partie 1.mp4")), [("DELETE", "recordings/files/partie%201.mp4".to_string(), Json::Null)]);

    let mut t = on(Layout::Desktop, "apps");
    assert_eq!(asked(&act(&mut t.c.ui, &mut t.app, "a", "favori", "app 2")), [("PUT", "titles/app%202".to_string(), json!({ "favourite": true }))]);
    // Cet appareil est le premier de la liste, quel que soit son rang à la Station.
    let one = |v: usize, o: Option<&str>| Value::For { device: 0, value: v, other: o.map(String::from) };
    assert_eq!(asked(&set(&mut t.app, "a", "ouvrir", &one(0, None))), [("PUT", "apps/devices/d2".to_string(), json!({ "launch": null }))]);
    assert_eq!(asked(&set(&mut t.app, "a", "ouvrir", &one(3, Some("Éditeur"))))[0].2["launch"]["target"], "edit");
    assert_eq!(asked(&set(&mut t.app, "a", "fermer", &one(1, None)))[0].2["launch"]["close_at_end"], true);
    assert_eq!(asked(&set(&mut t.app, "a", "saufbureau", &one(1, None)))[0].2["launch"]["skip_desktop"], true);
}

#[test]
fn une_rubrique_que_la_station_ne_donne_pas_n_est_pas_la() {
    let mut t = page(Layout::Desktop);
    let mut all = everything();
    for k in ["idle", "lend", "startup"] { all.as_object_mut().unwrap().remove(k); }
    t.app.desks.clear();
    t.app.desks.entry("a".into()).or_default().take(Reply::Read { turn: 0, all, parts: parts() });
    let c = computer(&t.app, &t.app.store.hosts[0]);
    assert!(!c.sections.iter().any(|s| s.key == "pret") && !c.sections.iter().any(|s| s.rows.iter().any(|r| matches!(r.key, "inactives" | "demarrer"))));
}

/// Un appareil sans confiance lit pourquoi, et garde ses propres réglages et la mise à jour.
#[test]
fn les_reglages_fermes_disent_pourquoi() {
    let mut t = page(Layout::Desktop);
    t.app.live.get_mut("a").unwrap().rights = Some(crate::computer::Rights { kind: "not_trusted".into(), text: "Pas de confiance.".into(), restart: false, update: false, direct: None });
    t.app.open_settings(false, Screen::Home);
    t.app.settings_page = "veille";
    let acts = t.run(900.0);
    assert!(acts.is_empty(), "rien n'est lu : {acts:?}");
    assert!(t.text().contains("Ces réglages demandent un appareil de confiance"));
    assert!(asked(&t.choose("[data-a=bascule][data-v=eveille]")).is_empty(), "un réglage fermé ne part pas");
}

/// Refusé, un changement se dit ; à confirmer, il se demande, puis repart avec « confirm ».
#[test]
fn un_refus_et_une_confirmation() {
    let mut t = on(Layout::Desktop, "veille");
    flip_it(&mut t, "demarrer");
    replied(&mut t.app, "a", Reply::Refused { text: "Une fois éteint, il faudra l'allumer.".into(), confirm: Some(("startup".into(), json!({ "with_computer": false }))) });
    t.run(700.0);
    assert!(t.text().contains("Une fois éteint"), "{}", t.text());
    let acts = click(&mut t, "[data-a=oui]");
    assert_eq!(asked(&acts), [("PUT", "startup".to_string(), json!({ "with_computer": false, "confirm": true }))]);
    assert_eq!(t.c.ui.mode, Mode::Settings);
    replied(&mut t.app, "a", Reply::Refused { text: "Prêté.".into(), confirm: None });
    assert_eq!(t.app.toast.as_ref().map(|x| x.0.as_str()), Some("Prêté."));
}

#[test]
fn chaque_reglage_de_l_app() {
    let mut t = on_app("general");
    pick(&mut t, "langue", 2);
    assert_eq!(t.app.store.app.language, "en");
    for (i, a) in ["auto", "light", "dark"].into_iter().enumerate().rev() {
        assert!(pick(&mut t, "apparence", i).contains(&Action::Save));
        assert_eq!(t.app.store.app.appearance, a);
    }
    assert!(!t.app.light());
    pick(&mut t, "apparence", 1);
    assert!(t.app.light() && !t.c.ui.dark, "la page change tout de suite");
    assert!(pick(&mut t, "interface", 3).contains(&Action::Interface));
    let mut t = on_app("general");
    pick(&mut t, "accueil", 0);
    assert_eq!(t.app.screen, Screen::Welcome);

    let mut t = on_app("raccourcis");
    let on = t.app.store.app.shortcuts_reminder;
    flip_it(&mut t, "rappel");
    assert_eq!(t.app.store.app.shortcuts_reminder, !on);
    let mut t = on_app("majapp");
    assert!(pick(&mut t, "canalapp", 1).contains(&Action::CheckUpdate) && t.app.store.app.beta);
    assert_eq!(pick(&mut t, "versionapp", 0), [Action::CheckUpdate]);

    let mut t = page(Layout::Desktop);
    t.app.machine.battery = Some((60, false));
    t.app.mics = vec!["Micro USB".into()];
    t.app.net = NetInfo::default();
    t.app.open_settings(true, Screen::Home);
    t.app.settings_page = "appareil";
    t.run(900.0);
    pick(&mut t, "batterie", 1);
    assert!(!st(&t).battery_light);
    pick(&mut t, "quelmicro", 1);
    assert_eq!(t.app.store.app.mic_device, "Micro USB");
    let echo = t.app.store.app.mic_echo;
    flip_it(&mut t, "echo");
    assert_eq!(t.app.store.app.mic_echo, !echo);

    let mut t = on_app("playstation");
    click(&mut t, "[data-a=ajouterpsn]");
    assert!(t.app.screen == Screen::Add && matches!(t.app.add.step, AddStep::Ps(_)));
    let mut t = on_app("comptes");
    act_app(&mut t, "relaisok", "relais.exemple.org");
    assert!(t.app.screen == Screen::Account && t.app.accounts.flow.field == "relais.exemple.org");
}
fn act_app(t: &mut Test, name: &str, value: &str) {
    crate::crystal_app::act(&mut t.app, name, value);
}

/// Le journal au bureau : préparé, téléchargé, enregistré, sans quitter la page.
#[test]
fn telecharger_le_journal() {
    use crate::journal::JournalDone;
    let mut t = on_app("apropos");
    assert!(pick(&mut t, "journal", 0).contains(&Action::SendLog));
    let id = t.app.journal_id;
    t.app.journal_done(id, JournalDone::Download("/tmp/journal.txt".into()));
    t.run(700.0);
    assert!(t.text().contains("Télécharger le journal"), "{}", t.text());
    assert_eq!(click(&mut t, "[data-a=oui]"), [Action::DownloadLog("/tmp/journal.txt".into())]);
    t.app.journal_done(id, JournalDone::Saved("/home/moi/journal.txt".into()));
    t.run(300.0);
    assert!(t.text().contains("/home/moi/journal.txt"));
    click(&mut t, "[data-a=ferme]");
    t.run(600.0);
    assert!(t.app.journal.is_none() && t.c.ui.mode == Mode::Settings && !t.has(".q-dia"));
}

/// Chaque réglage que l'app dit d'un ordinateur a sa ligne dans la page, partout.
#[test]
fn aucun_reglage_ne_disparait() {
    use app::Section as S;
    for l in [Layout::Desktop, Layout::Handheld, Layout::Tv] {
        let mut t = page(l);
        t.app.mics = vec!["Micro USB".into()];
        t.app.store.hosts[0].os = Some("macOS 26".into());
        t.app.store.hosts[0].settings.auto = Some(json!({ "at": 1_700_000_000, "network": "Ethernet", "codec": "hevc", "width": 1920, "height": 1080, "refresh": 60 }));
        t.app.store.hosts[0].settings.profile = Profile::Auto;
        let c = computer(&t.app, &t.app.store.hosts[0]);
        let shown: Vec<&str> = c.sections.iter().flat_map(|s| &s.rows).map(|r| r.key).collect();
        for s in [S::Profile, S::Picture, S::Sound, S::Controls, S::Network].into_iter().flat_map(|s| t.app.rows(s)).map(|r| r.setting) {
            let key = match s {
                Setting::Info => continue,
                // Au bureau, le profil et refaire le test ont leur dessin en tête de page ; la batterie est à l'app.
                Setting::Profile | Setting::AutoRetest if l == Layout::Desktop => continue,
                Setting::BatteryLight | Setting::Pads => continue,
                Setting::WakeMac => "mac",
                Setting::Combo => "combo",
                s => KEYS.iter().find(|k| k.0 == s).unwrap_or_else(|| panic!("{s:?} n'a pas de place")).1,
            };
            assert!(shown.contains(&key), "{l:?} : {s:?} ({key}) manque");
        }
        // Et ceux de l'app.
        let own = crate::crystal_app::settings(&t.app);
        let hand = kybernow_ui::vues::reglages_salon::handheld(&crate::crystal_app::handheld(&t.app, &own));
        let l_: Vec<&str> = if l == Layout::Handheld { hand.iter().flat_map(|s| &s.rows).map(|r| r.key).collect() } else { own.sections.iter().flat_map(|s| &s.rows).map(|r| r.key).collect() };
        for k in ["interface", "langue", "quelmicro", "echo", "canalapp", "versionapp", "journal", "rappel", "manettes", "accueil"] { assert!(l_.contains(&k), "{l:?} : {k} manque ({l_:?})") }
    }
}

/// La télé et le Steam Deck : la page s'ouvre, un choix se garde, Retour ramène à l'accueil.
#[test]
fn a_la_telecommande() {
    let mut t = page(Layout::Tv);
    t.app.open_settings(false, Screen::Home);
    t.run(900.0);
    assert_eq!(t.c.ui.mode, Mode::Settings);
    t.c.ui.choose_tv("son");
    t.c.ui.choose_tv("voies");
    t.c.ui.choose_tv("o1");
    t.run(300.0);
    assert_eq!(st(&t).audio, "stereo");
    t.c.ui.choose_tv("mac");
    for _ in 0..3 { back(&mut t) }
    t.run(600.0);
    assert!(t.app.screen == Screen::Home && t.c.ui.mode == Mode::Home, "{:?}", t.app.screen);

    let mut t = page(Layout::Handheld);
    t.app.open_settings(false, Screen::Home);
    t.run(900.0);
    let full = st(&t).adaptive;
    click(&mut t, "[data-id=adaptatif]");
    assert_eq!(st(&t).adaptive, !full);
    for _ in 0..2 { back(&mut t) }
    t.run(600.0);
    assert!(t.app.screen == Screen::Home && t.c.ui.mode == Mode::Home);
}
fn back(t: &mut Test) {
    t.c.ui.event(Event::Key { key: Key::Escape, ctrl: false, shift: false, repeat: false }, &mut t.win, t.now);
    t.run(200.0);
}

/// Par QR code, le journal dit chaque étape : dans la page à la télé, par-dessus sur une console et sur un boîtier.
#[test]
fn le_journal_par_qr_code() {
    use crate::journal::JournalStep as J;
    let url = "https://share.kybernow.app/journal/AAAAAAAAAAAAAAAAAAAAAA#k=BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB".to_string();
    for (l, os) in [(Layout::Tv, false), (Layout::Handheld, false), (Layout::Tv, true)] {
        let mut t = page(l);
        if os {
            t.app.os = Some(crate::app::OsInfo::default());
            t.app.open_device_settings(Screen::Home);
        } else {
            t.app.open_settings(true, Screen::Home);
        }
        t.run(900.0);
        let acts = if os { t.app.send_log() } else if l == Layout::Tv {
            for id in ["appareil", "journal"] { t.c.ui.choose_tv(id) }
            t.run(300.0);
            t.c.ui.choose_tv("voir");
            t.run(300.0)
        } else { act_app(&mut t, "journal", ""); vec![Action::SendLog] };
        assert!(acts.contains(&Action::SendLog), "{acts:?}");
        t.run(300.0);
        for step in [J::Preparing, J::Uploading, J::Qr { url: url.clone() }, J::Opened, J::Expired, J::RelayDown, J::OldRelay, J::TooMany] {
            let code = matches!(step, J::Qr { .. });
            t.app.journal = Some(step.clone());
            t.run(600.0);
            assert_eq!(code, t.has(if l == Layout::Tv && !os { ".h-qr b" } else { ".lo-q" }), "{l:?} {os} {step:?} : {}", t.text());
            assert!(t.has(if l == Layout::Tv && !os { "[data-a=ok]" } else { ".q-dia button" }), "{l:?} {os} {step:?} : {}", t.text());
        }
        // « Terminé » ferme, et la page dessous est toujours là.
        let acts = back_acts(&mut t);
        assert!(acts.contains(&Action::JournalClose) && t.app.journal.is_none(), "{l:?} {os} {acts:?}");
        t.run(600.0);
        assert!(!t.has(".lo-q") && !t.has(".h-qr") && if os { t.c.ui.case.is_some() } else { t.c.ui.mode == Mode::Settings });
    }
}
fn back_acts(t: &mut Test) -> Vec<Action> {
    t.c.ui.event(Event::Key { key: Key::Escape, ctrl: false, shift: false, repeat: false }, &mut t.win, t.now);
    t.run(200.0)
}

/// Admin en QR code à la manette : il se montre, et se referme.
#[test]
fn admin_par_qr_code() {
    let mut t = on(Layout::Tv, "maj");
    t.c.ui.choose_tv("maj");
    t.run(300.0);
    t.c.ui.choose_tv("admin");
    t.run(500.0);
    assert!(t.has(".lo-q"), "{}", t.text());
    back_acts(&mut t);
    t.run(600.0);
    assert!(!t.has(".lo-q") && t.app.admin_code.is_none() && t.c.ui.mode == Mode::Settings);
}

/// `KN_SHOTS=dossier cargo test … voir_les_pages -- --ignored` : les pages telles que l'app les remplit, à regarder.
#[test]
#[ignore]
fn voir_les_pages() {
    let Some(dir) = std::env::var_os("KN_SHOTS").map(std::path::PathBuf::from) else { return };
    kybernow_ui::images::install(|_| None);
    let shot = |t: &mut Test, name: &str| {
        for _ in 0..60 {
            t.run(16.0);
            t.win.paint(t.now);
        }
        t.win.surface.pix.save_png(dir.join(format!("{name}.png"))).unwrap();
    };
    let fill = |t: &mut Test| {
        t.app.mics = vec!["Micro USB".into()];
        t.app.machine.battery = Some((60, false));
        t.app.machine.os = "Debian 13".into();
        t.app.store.hosts[0].name = "PC du salon".into();
        t.app.store.hosts[0].os = Some("Windows 11 Pro".into());
        t.app.store.hosts[0].gpu = Some("GeForce RTX 4070".into());
        t.app.store.hosts[0].last = Some(crate::model::LastSession { median: 6.8, p95: 9.4, seconds: 4320, mode: "1920 × 1200".into(), hz: 120, codec: "HEVC".into(), mbps: 38.0, at: 1_790_000_000, ..Default::default() });
    };
    for s in ["image", "son", "commandes", "connexion", "ecrans", "veille", "apps", "invites", "pret", "videos", "maj", "fiche"] {
        let mut t = page(Layout::Desktop);
        fill(&mut t);
        t.app.open_settings(false, Screen::Home);
        t.app.settings_page = s;
        shot(&mut t, &format!("bureau-{s}"));
    }
    for s in ["comptes", "general", "appareil", "raccourcis", "playstation", "majapp", "apropos"] {
        let mut t = page(Layout::Desktop);
        fill(&mut t);
        t.app.open_settings(true, Screen::Home);
        t.app.settings_page = s;
        shot(&mut t, &format!("app-{s}"));
    }
    for (l, n) in [(Layout::Tv, "tele"), (Layout::Handheld, "deck")] {
        for global in [false, true] {
            let mut t = page(l);
            fill(&mut t);
            t.app.open_settings(global, Screen::Home);
            shot(&mut t, &format!("{n}-{}", if global { "app" } else { "ordinateur" }));
            let l_: Vec<&str> = if global { vec!["comptes", "general", "appareil", "apropos"] } else { vec!["image", "connexion", "veille", "maj"] };
            for s in l_ {
                if l == Layout::Tv {
                    let mut t = page(l);
                    fill(&mut t);
                    t.app.open_settings(global, Screen::Home);
                    t.run(600.0);
                    t.c.ui.choose_tv(s);
                    shot(&mut t, &format!("{n}-{}-{s}", global as u8));
                } else {
                    t.choose(&format!("[data-id=r-{}]", match s { "comptes" => "compte", "apropos" => "maj", s => s }));
                    shot(&mut t, &format!("{n}-{}-{s}", global as u8));
                }
            }
        }
    }
    let mut t = page(Layout::Desktop);
    t.app.open_settings(true, Screen::Home);
    t.run(600.0);
    t.app.choose(Setting::Pads, usize::MAX);
    shot(&mut t, "bureau-manettes");
}

/// Hors de chez soi, la page demande d'abord ce que cet appareil peut faire par le relais.
#[test]
fn hors_de_chez_soi() {
    let mut t = page(Layout::Desktop);
    t.app.desks.clear();
    let live = t.app.live.get_mut("a").unwrap();
    (live.online, live.rights) = (Online::Away, None);
    t.app.open_settings(false, Screen::Home);
    assert!(t.run(300.0).iter().any(|a| matches!(a, Action::Computer { ask: Ask::Read { .. }, .. })));
    replied(&mut t.app, "a", Reply::Rights(crate::computer::Rights { kind: "not_trusted".into(), text: "Pas de confiance.".into(), restart: false, update: false, direct: None }));
    assert!(t.run(300.0).is_empty(), "fermés, ils ne se relisent pas");
    let c = computer(&t.app, &t.app.store.hosts[0]);
    assert!(!c.trusted && c.path == Path::Relay);
    // La mise à jour dit pourquoi elle ne se fait pas d'ici.
    let v = c.sections.iter().flat_map(|s| &s.rows).find(|r| r.key == "version").unwrap();
    assert_eq!(v.help.as_deref(), Some(app::station_via_relay_text()));
}

/// « Comme la fenêtre » se garde par ordinateur ; une autre définition le quitte.
#[test]
fn comme_la_fenetre_se_garde_par_ordinateur() {
    let mut t = on(Layout::Desktop, "image");
    set(&mut t.app, "a", "taille", &Value::Size(1600, 1000));
    t.run(100.0);
    assert!(pick(&mut t, "def", 3).contains(&Action::Save));
    assert!(st(&t).follow_window && (st(&t).resolution_width, st(&t).resolution) == (0, 0));
    assert!(t.has("[data-pli=fen]") && t.has("[data-v=\"def|3\"][aria-checked=true]"), "{}", t.text());
    let h = t.app.store.hosts[0].clone();
    assert!(t.app.one_size(&h), "un seul écran, comme une définition sur mesure");
    assert_eq!(t.app.window_mode(&h, (1501, 901)), (1500, 900, t.app.machine.refresh.max(30)));
    pick(&mut t, "def", 0);
    assert!(!st(&t).follow_window);
    pick(&mut t, "def", 3);
    set(&mut t.app, "a", "taille", &Value::Size(1600, 1000));
    assert!(!st(&t).follow_window && st(&t).resolution == 1000);
}

/// Une télé, une console portable et KyberNow Link OS n'ont pas de fenêtre à suivre.
#[test]
fn comme_la_fenetre_ne_se_propose_qu_au_bureau() {
    for (l, os) in [(Layout::Desktop, false), (Layout::Handheld, false), (Layout::Tv, false), (Layout::Tv, true)] {
        let mut t = page(l);
        if os { t.app.os = Some(Default::default()) }
        t.app.store.hosts[0].settings.follow();
        let h = t.app.store.hosts[0].clone();
        let desk = l == Layout::Desktop;
        assert_eq!((t.app.follows_window(&h), t.app.one_size(&h)), (desk, desk), "{l:?} {os}");
        t.app.open_settings(false, Screen::Home);
        t.app.settings_page = "image";
        t.run(900.0);
        assert_eq!(t.has("[data-v=\"def|3\"]"), desk, "{l:?} {os}");
    }
}

/// Une version qui ne connaît pas « Comme la fenêtre » lit « Comme cet écran » et garde le reste.
#[test]
fn comme_la_fenetre_ne_derange_pas_une_version_d_avant() {
    let mut s = HostSettings { fps: 90, codec: "h264".into(), ..HostSettings::default() };
    s.follow();
    let mut kept = serde_json::to_value(&s).unwrap();
    assert_eq!((&kept["resolution"], &kept["resolution_width"]), (&json!(0), &json!(0)));
    assert_eq!(serde_json::from_value::<HostSettings>(kept.clone()).unwrap(), s);
    // Elle réécrit le fichier sans le champ : seul ce choix se perd.
    kept.as_object_mut().unwrap().remove("follow_window");
    s.follow_window = false;
    assert_eq!(serde_json::from_value::<HostSettings>(kept).unwrap(), s);
}

/// Sur un Raspberry Pi, les traits pointillés des dessins ne bougent pas : rien ne se redessine sans cesse.
#[test]
fn les_dessins_se_figent_sur_un_appareil_modeste() {
    for l in [Layout::Desktop, Layout::Tv] {
        for small in [false, true] {
            let mut t = page(l);
            t.c.ui.small = small;
            t.app.open_settings(false, Screen::Home);
            t.app.settings_page = "veille";
            t.run(1500.0);
            t.win.paint(t.now);
            t.run(400.0);
            let drawn: i64 = t.win.paint(t.now).iter().map(|f| f.area()).sum();
            assert_eq!(drawn == 0, small, "{l:?} {small} : {drawn} pixels redessinés");
        }
    }
}

/// « Redémarrer la Station », grisé, dit ce qui l'empêche.
#[test]
fn redemarrer_la_station_dit_pourquoi_non() {
    let help = |change: &dyn Fn(&mut App)| {
        let mut t = on(Layout::Desktop, "maj");
        change(&mut t.app);
        t.run(400.0);
        assert!(!pick(&mut t, "relance", 0).iter().any(|a| matches!(a, Action::Station { .. })));
        t.text()
    };
    let live = |a: &mut App, f: &dyn Fn(&mut crate::app::HostLive)| f(a.live.get_mut("a").unwrap());
    assert!(help(&|a| live(a, &|l| l.rights = Some(crate::computer::Rights { kind: "open".into(), text: String::new(), restart: false, update: true, direct: None }))).contains("n’a pas le droit de la redémarrer"));
    assert!(help(&|a| live(a, &|l| l.online = Online::Away)).contains(crate::app::station_via_relay_text()));
    let t = help(&|a| live(a, &|l| l.online = Online::Offline));
    assert!(t.contains("L’ordinateur est éteint ou en veille."), "{t}");
}

/// La réponse arrive après que l'on a quitté la page : la vidéo est gardée sans s'ouvrir, et rien ne se demande.
#[test]
fn une_reponse_apres_la_page_n_ouvre_rien() {
    let got = || Reply::Downloaded { name: "partie.mp4".into(), path: "/tmp/partie.mp4".into(), play: true };
    let asks = || Reply::Refused { text: "Une fois éteint, il faudra l'allumer.".into(), confirm: Some(("startup".into(), json!({ "with_computer": false }))) };
    let mut t = on(Layout::Desktop, "videos");
    assert_eq!(replied(&mut t.app, "a", got()), [Action::OpenUrl("/tmp/partie.mp4".into())]);
    t.app.go(Screen::Home);
    t.run(500.0);
    assert!(replied(&mut t.app, "a", got()).is_empty() && t.app.toast.as_ref().is_some_and(|x| x.0.contains("partie.mp4")));
    assert!(replied(&mut t.app, "a", asks()).is_empty() && t.app.confirm.is_none());
    // Un nom qui n'est pas celui d'une vidéo ne se demande même pas.
    let mut t = on(Layout::Desktop, "videos");
    assert!(act(&mut t.c.ui, &mut t.app, "a", "lire", "../partie.sh").is_empty());
}

/// À la télé, la flèche Droite entre dans une page ; elle ne lance rien. « Redémarrer la Station » attend OK.
#[test]
fn la_fleche_droite_ne_lance_rien() {
    let mut t = page(Layout::Tv);
    t.app.open_settings(false, Screen::Home);
    t.run(900.0);
    let at = |t: &Test| t.win.dom.nodes.get(t.win.find("[data-id].vu")).and_then(|n| n.attr("data-id")).unwrap_or("").to_string();
    let press = |t: &mut Test, key: Key| {
        t.c.ui.event(Event::Key { key, ctrl: false, shift: false, repeat: false }, &mut t.win, t.now);
        t.run(400.0)
    };
    for _ in 0..30 { if at(&t) == "maj" { break } press(&mut t, Key::Down); }
    assert_eq!(at(&t), "maj");
    press(&mut t, Key::Right);
    for _ in 0..30 { if at(&t) == "relance" { break } press(&mut t, Key::Down); }
    assert_eq!(at(&t), "relance");
    let acts = press(&mut t, Key::Right);
    assert!(!acts.iter().any(|a| matches!(a, Action::Station { .. } | Action::Computer { .. })) && at(&t) == "relance", "{acts:?}");
    assert!(press(&mut t, Key::Enter).iter().any(|a| matches!(a, Action::Station { .. })));
}

/// Les sons de l'interface (docs/sons.md) : allumés d'office, coupés d'ici ; Cran seulement à la manette et à la télécommande.
#[test]
fn les_sons_se_coupent_et_cran_suit_la_manette() {
    let mut t = page(Layout::Desktop);
    assert!(t.app.store.app.sounds);
    crate::crystal_app::set(&mut t.app, "sons", &Value::Number(0));
    assert!(!t.app.store.app.sounds);
    let mut t = Test::new(Layout::Tv);
    t.run(900.0);
    t.c.sounds.clear();
    t.c.nav(&mut t.app, crate::app::Nav::Down, &mut t.win, t.now);
    t.run(300.0);
    assert!(t.c.sounds.contains(&"notch"), "{:?}", t.c.sounds);
    let mut t = Test::new(Layout::Desktop);
    t.run(900.0);
    t.c.sounds.clear();
    t.c.nav(&mut t.app, crate::app::Nav::Right, &mut t.win, t.now);
    t.run(300.0);
    assert!(!t.c.sounds.contains(&"notch"), "au clavier : {:?}", t.c.sounds);
}

/// Le lien d'Admin remplit l'adresse ; l'empreinte vue d'ici se compare toujours, et une autre que celle du lien arrête tout.
#[test]
fn le_lien_d_admin_remplit_sans_faire_foi() {
    let mut t = Test::new(Layout::Desktop);
    let link = |fp: &str| crate::app::LinkUi::Admin { address: "192.0.2.50".into(), port: 24811, fingerprint: Some(fp.into()) };
    let at = |t: &Test| (t.app.screen, t.app.add.step.clone());
    for (seen, same) in [("AA:01", true), ("BB:02", false)] {
        t.app.open_link(link("AA:01"));
        t.run(600.0);
        assert_eq!(at(&t), (Screen::Add, crate::app::AddStep::Address));
        assert_eq!(t.app.add.address, "192.0.2.50:24811");
        t.app.add.busy = true;
        t.app.probed("192.0.2.50".into(), 24811, Ok(seen.into()));
        assert_eq!(matches!(t.app.add.step, crate::app::AddStep::Verify { .. }), same, "{:?}", t.app.add.message);
        assert_eq!(t.app.add.message.is_none(), same);
    }
}

/// Une réponse arrivée après être parti garde ce qu'elle apporte, sans changer d'écran.
#[test]
fn une_reponse_tardive_ne_change_pas_d_ecran() {
    let mut t = Test::new(Layout::Desktop);
    t.app.open_settings(false, Screen::Home);
    let n = t.app.store.hosts.len();
    let h = crate::model::Host { id: "neuf".into(), address: "192.0.2.60".into(), fingerprint: Some("CC:03".into()), ..crate::app::tests::host() };
    t.app.pair_accepted(h);
    assert!(t.app.screen == Screen::Settings && t.app.store.hosts.len() == n + 1 && t.app.store.selected.as_deref() != Some("neuf"));
    // A accepté trop tard, alors que l'on attend B : gardé, et la page attend toujours B. Au premier réglage d'un boîtier aussi.
    for setup in [false, true] {
        let mut t = Test::new(Layout::Tv);
        t.app.setup.active = setup;
        (t.app.screen, t.app.add.step, t.app.add.only) = (Screen::Add, crate::app::AddStep::Code, Some("192.0.2.61".into()));
        let h = crate::model::Host { id: "neuf".into(), address: "192.0.2.60".into(), fingerprint: Some("CC:03".into()), ..crate::app::tests::host() };
        let (n, selected) = (t.app.store.hosts.len(), t.app.store.selected.clone());
        assert!(t.app.asks_another(&h));
        t.app.pair_accepted(h);
        assert!(t.app.add.step == crate::app::AddStep::Code && t.app.store.hosts.len() == n + 1 && t.app.store.selected == selected, "réglage : {setup}");
    }
    // « Regarder », puis une autre page : la réponse n'ouvre pas de session.
    t.app.watch_pending = Some("a".into());
    assert!(!t.app.watch_answered("a") && t.app.watch_pending.is_none());
}

/// L'ordinateur d'un compte relit d'abord ses réglages : la page de connexion reste, et « Annuler » l'arrête.
#[test]
fn une_connexion_qui_attend_ses_reglages_reste_et_s_annule() {
    let mut t = Test::new(Layout::Tv);
    // La boucle de l'app note l'attente avant le dessin suivant.
    t.app.opening = Some("a".into());
    assert!(t.choose("[data-id=connect]").iter().any(|a| matches!(a, Action::Connect { .. })));
    t.run(1200.0);
    assert!(t.c.ui.mode == Mode::Connecting, "{}", t.text());
    t.choose(".t-ann");
    t.run(300.0);
    assert!(t.app.opening.is_none() && t.c.ui.mode == Mode::Home, "{}", t.text());
}

/// Un lien ouvert pendant « Comparez ce code » : la demande là-bas s'arrête.
#[test]
fn un_lien_arrete_la_demande_d_ajout() {
    let mut t = Test::new(Layout::Desktop);
    (t.app.screen, t.app.add.step) = (Screen::Add, crate::app::AddStep::Code);
    t.app.opening = Some("a".into());
    let acts = t.app.open_link(crate::app::LinkUi::Join(Default::default()));
    assert!(acts.contains(&Action::StopPairing) && t.app.opening.is_none(), "{acts:?}");
}

/// L'ordre des voisins ne bouge pas : les nouveaux vont à la fin.
#[test]
fn les_voisins_gardent_leur_place() {
    let mut t = Test::new(Layout::Tv);
    let near = |n: u8, name: &str| crate::app::Found { name: name.into(), address: format!("192.0.2.{n}"), port: 9443, fingerprint: Some(format!("{n:02}")) };
    t.app.set_found(vec![near(3, "Zoe"), near(2, "Bea")]);
    t.app.set_found(vec![near(1, "Ada"), near(3, "Zoe"), near(2, "Bea")]);
    assert_eq!(t.app.found.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Bea", "Zoe", "Ada"]);
}

/// Hors de chez soi, la mise à jour se lance d'ici si la Station le permet, et se suit jusqu'au bout ; sinon, la raison.
#[test]
fn la_station_se_met_a_jour_de_loin_quand_elle_le_permet() {
    use crate::station_offer::OfferBanner;
    let mut t = Test::new(Layout::Tv);
    let id = t.app.store.hosts[0].id.clone();
    t.app.store.selected = Some(id.clone());
    let new = |version: &str| StationLive { version: version.into(), supported: true, available: true, update_version: Some("0.91.0".into()), installable: true, ..Default::default() };
    let l = t.app.live.entry(id.clone()).or_default();
    (l.online, l.station, l.offer.banner) = (Online::Away, Some(new("0.90.0")), OfferBanner::Away("0.91.0".into()));
    t.run(300.0);
    assert!(t.app.banner_update().is_empty() && t.text().contains("une fois rentré"), "{}", t.text());
    let l = t.app.live.get_mut(&id).unwrap();
    (l.far_update, l.offer.banner) = (true, OfferBanner::Update("0.91.0".into()));
    t.run(300.0);
    assert!(t.text().contains("injoignable quelques minutes"), "{}", t.text());
    assert!(!t.app.station_ready(&id), "redémarrer reste impossible de loin");
    assert_eq!(t.app.banner_update(), vec![Action::Station { host: id.clone(), kind: crate::app::StationKind::Update, force: false }]);
    t.app.station_reply(&id, crate::app::StationKind::Update, Ok(Some("0.91.0".into())));
    t.app.station_seen_from_afar(&id);
    assert_eq!(t.app.station_waiting(), Some(id.as_str()), "encore l'ancienne version");
    t.app.live.get_mut(&id).unwrap().station = Some(new("0.91.0"));
    t.app.station_seen_from_afar(&id);
    assert!(matches!(t.app.station_op.as_ref().map(|o| &o.step), Some(crate::app::StationStep::Done(m)) if m.contains("0.91.0")));
    // Coupé pendant la demande : la version annoncée s'attend, sans échec ; un refus pendant le suivi l'arrête.
    use crate::app::{StationRefusal, StationStep};
    t.app.live.get_mut(&id).unwrap().station = Some(new("0.90.0"));
    t.app.start_station(id.clone(), crate::app::StationKind::Update, false);
    t.app.station_reply(&id, crate::app::StationKind::Update, Err(StationRefusal::Cut));
    assert!(matches!(&t.app.station_op.as_ref().unwrap().step, StationStep::Waiting { target: Some(v), .. } if v == "0.91.0"));
    t.app.station_refused_from_afar("un-autre");
    assert_eq!(t.app.station_waiting(), Some(id.as_str()));
    t.app.station_refused_from_afar(&id);
    assert!(t.app.station_waiting().is_none() && matches!(t.app.station_op.as_ref().unwrap().step, StationStep::Failed(_)));
}

/// Après « Annuler », une première image déjà en route ne rouvre rien ; finie d'ailleurs, l'image reste jusqu'à la raison.
#[test]
fn un_etat_en_route_ne_rouvre_pas_une_session_quittee() {
    let mut t = Test::new(Layout::Tv);
    let id = t.open();
    let s = t.app.session_by_mut(id).unwrap();
    assert!(!s.deaf_to(false, false) && !s.deaf_to(true, false), "en route");
    s.opened_at = Some(std::time::Instant::now());
    assert!(s.deaf_to(true, false) && !s.deaf_to(false, true));
    s.quit = true;
    assert!(s.deaf_to(false, false) && !s.deaf_to(true, false) && !s.deaf_to(false, true));
}

/// Un écran 16:10 : la moitié exacte en un geste au bureau, et une ligne de la liste sur console portable et à la télé.
#[test]
fn la_moitie_d_un_ecran_16_10() {
    let mut t = on(Layout::Desktop, "image");
    t.app.machine.display = (3840, 2400);
    t.run(100.0);
    pick(&mut t, "def", 2);
    assert!(t.text().contains("50\u{a0}% de cet écran") || t.text().contains("50 % de cet écran"), "{}", t.text());
    assert!(click(&mut t, "[data-a=sur][data-v=\"1920x1200\"]").contains(&Action::Save));
    let h = t.app.store.hosts[0].clone();
    assert_eq!((t.app.session_mode(&h).0, t.app.session_mode(&h).1), (1920, 1200));
    for l in [Layout::Handheld, Layout::Tv] {
        let mut t = page(l);
        t.app.machine.display = (3840, 2400);
        // Choisie au bureau, avec sa largeur ; puis une hauteur que la liste n'a pas.
        for (size, word) in [((1920, 1200), "1200p"), ((0, 1000), "1000p"), ((1600, 900), "1600 × 900")] {
            t.app.store.hosts[0].settings.set_size(size.0, size.1);
            let s = computer(&t.app, &t.app.store.hosts[0].clone());
            let r = s.sections.iter().flat_map(|s| &s.rows).find(|r| r.key == "def").unwrap();
            assert_eq!(r.words()[r.at()], word, "{l:?}");
            let i = s.preview.image(&s, "def", r.at());
            assert_eq!(i.width, if size.0 == 0 { 1600 } else { size.0 as _ }, "{l:?} : la taille dite est celle qui part");
        }
    }
}

/// La recherche ne propose que ce que la page de l'ordinateur choisi, et celle de l'app, montrent.
#[test]
fn la_recherche_suit_l_ordinateur_choisi() {
    let found = |t: &Test| crate::crystal::search(&t.app).into_iter().map(|s| s.2).collect::<Vec<_>>();
    let mut t = page(Layout::Desktop);
    let l = found(&t);
    for k in ["codec", "gamma", "inactives", "enreg", "demarrer", "langue"] { assert!(l.contains(&k), "{k} : {l:?}") }
    assert!(!l.contains(&"camera") && !l.contains(&"quelmicro"), "ni caméra, ni micro ici : {l:?}");
    // Sa Station ne connaît ni l'un ni l'autre.
    let mut all = everything();
    for k in ["recordings", "startup"] { all.as_object_mut().unwrap().remove(k); }
    t.app.desks.get_mut("a").unwrap().take(Reply::Read { turn: 0, all, parts: parts() });
    let l = found(&t);
    assert!(!l.contains(&"enreg") && !l.contains(&"demarrer") && l.contains(&"codec"), "{l:?}");
    // Pas encore lue : ce qu'elle seule sait se propose, sauf le gamma face à un Mac.
    t.app.desks.clear();
    for (os, gamma) in [("Windows 11 Pro", true), ("macOS 26", false), ("Ubuntu 24.04", false)] {
        t.app.store.hosts[0].os = Some(os.into());
        let l = found(&t);
        assert!(l.contains(&"gamma") == gamma && l.contains(&"demarrer"), "{os} : {l:?}");
    }
    // Elle refuse, ou la lecture a échoué : ce que l'on ne peut pas lire ne se propose pas ; sa version et son redémarrage, si.
    let rights = |kind: &str| Some(crate::computer::Rights { kind: kind.into(), text: String::new(), restart: true, update: true, direct: None });
    for refused in [true, false] {
        t.app.live.get_mut("a").unwrap().rights = rights(if refused { "station_too_old" } else { "open" });
        t.app.desks.clear();
        if !refused { t.app.desks.entry("a".into()).or_default().take(Reply::Unread("Injoignable".into())); }
        let l = found(&t);
        assert!(!["demarrer", "virtuel", "enreg", "canal"].iter().any(|k| l.contains(k)) && l.contains(&"version") && l.contains(&"codec"), "{refused} : {l:?}");
    }
    t.app.live.get_mut("a").unwrap().rights = rights("open");
    // Aucun ordinateur : ceux de l'app.
    t.app.store.hosts.clear();
    t.app.store.selected = None;
    let l = found(&t);
    assert!(l.contains(&"langue") && !l.contains(&"codec"), "{l:?}");
}

/// Les deux pages ne se construisent que pour la recherche, et elle y mène.
#[test]
fn la_recherche_ouvre_un_reglage() {
    let mut t = page(Layout::Desktop);
    t.run(900.0);
    assert!(t.c.ui.world.settings.is_empty(), "rien tant qu'elle est fermée");
    t.c.ui.event(Event::Key { key: Key::Char('k'), ctrl: true, shift: false, repeat: false }, &mut t.win, t.now);
    t.run(50.0);
    t.c.ui.event(Event::Text("sessions inactives".into()), &mut t.win, t.now);
    t.run(700.0);
    assert!(t.text().contains("Sessions inactives"), "{}", t.text());
    t.c.ui.event(Event::Key { key: Key::Enter, ctrl: false, shift: false, repeat: false }, &mut t.win, t.now);
    t.run(900.0);
    assert!(t.c.ui.mode == Mode::Settings && t.c.ui.settings_section() == Some("veille"), "{:?}", t.c.ui.settings_section());
}

/// En HDR, l'image reste étirée : la ligne le dit, grisée, sans netteté. Le choix se garde pour le jour où le HDR s'éteint.
#[test]
fn en_hdr_l_agrandissement_est_grise() {
    let mut t = on(Layout::Desktop, "image");
    t.app.machine.upscales = true;
    t.app.store.hosts[0].settings.upscale = Some(true);
    let rows = |t: &Test| {
        let c = crate::crystal_settings::computer(&t.app, &t.app.store.hosts[0]);
        let of = |k: &str| c.sections.iter().flat_map(|s| &s.rows).find(|r| r.key == k).cloned();
        (of("agrandir").unwrap(), of("nettete").is_some())
    };
    let (up, sharp) = rows(&t);
    assert!(!up.off && up.at() == 1 && sharp);
    t.app.screen_hdr = Some(Default::default());
    t.app.store.hosts[0].settings.hdr = true;
    let (up, sharp) = rows(&t);
    assert!(up.off && up.at() == 0 && up.help.as_deref() == Some("En HDR, l’image reste étirée.") && !sharp, "{up:?}");
    t.run(100.0);
    assert!(t.text().contains("En HDR, l’image reste étirée.") && !t.has("[data-v=nettete]") && !t.has(".rg-agr"), "ni netteté, ni exemple : {}", t.text());
    assert!(set(&mut t.app, "a", "agrandir", &Value::Number(0)).is_empty());
    assert_eq!(st(&t).upscale, Some(true));
    // H.264 : la session ne sera pas en HDR.
    t.app.store.hosts[0].settings.codec = "h264".into();
    assert!(!rows(&t).0.off && rows(&t).1);
}
