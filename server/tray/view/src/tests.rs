use serde_json::{Value, json};

use super::*;

const NOW: i64 = 1_798_464_720;

/// Une Station en marche, personne dessus.
fn quiet() -> Value {
    json!({
        "os": "windows", "lang": "fr", "now": NOW, "utc_offset": 3600, "kyber": "running", "admin": "running", "startup": true,
        "state": {
            "hostname": "PC du bureau", "address": "192.168.1.42", "console_port": 9443, "session": false, "version": "0.90.0", "share_enabled": true,
            "activity": { "live": null, "last": { "name": "iPad", "ended_at": NOW - 600 } },
            "lend": { "available": true, "enabled": true, "state": "free", "requests": [], "code": null },
            "relay": { "state": "off", "remote_access": false },
        },
    })
}

fn with(change: impl FnOnce(&mut Value)) -> Value {
    let mut input = quiet();
    change(&mut input);
    view(&input)
}

fn live(input: &mut Value) {
    input["state"]["activity"]["live"] = json!({ "name": "iPhone", "started_at": NOW - 60 });
}

fn lent(input: &mut Value) {
    input["state"]["lend"]["state"] = "lent".into();
    input["state"]["lend"]["borrower"] = json!({ "name": "Sam", "since": NOW - 3600, "until": NOW + 3600, "steam": "friend" });
}

/// Toutes les demandes que porte une vue : boutons, lignes, menu, avis.
fn commands(v: &Value, out: &mut Vec<Value>) {
    match v {
        Value::Object(map) => {
            if let Some(cmd) = map.get("cmd").filter(|c| c.is_object()) {
                out.push(cmd.clone());
            }
            map.values().for_each(|v| commands(v, out));
        }
        Value::Array(all) => all.iter().for_each(|v| commands(v, out)),
        _ => {}
    }
}

fn strings(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(map) => map.values().for_each(|v| strings(v, out)),
        Value::Array(all) => all.iter().for_each(|v| strings(v, out)),
        Value::String(s) => out.push(s.clone()),
        _ => {}
    }
}

/// Des situations de toutes sortes, y compris celles que personne n'a dessinées.
/// Les appareils proches : un iPad prêt, puis la demande qu'on lui a faite.
fn near(state: &str) -> Value {
    let asked = json!([{ "id": "d1", "what": "screen", "to": "ipad", "to_name": "iPad", "state": state, "place": "left", "end": "refused" }]);
    json!({ "can": ["screen"], "devices": [{ "id": "ipad", "name": "iPad", "kind": "tablet", "can": ["screen"], "busy": false }, { "id": "web", "name": "Navigateur", "can": ["session"] }],
            "asked": if state == "ready" { json!([]) } else { asked } })
}

fn situations() -> Vec<(&'static str, Value)> {
    let mut all: Vec<(&'static str, Value)> = vec![];
    let mut add = |name: &'static str, change: &dyn Fn(&mut Value)| {
        for (os, lang) in [("windows", "fr"), ("mac", "en"), ("linux", "fr")] {
            let mut input = quiet();
            input["os"] = os.into();
            input["lang"] = lang.into();
            if os == "mac" {
                input["permissions"] = json!({ "screen": true, "accessibility": true, "microphone": "granted" });
            }
            change(&mut input);
            all.push((name, input));
        }
    };
    add("au repos", &|_| {});
    add("vide", &|i| *i = json!({}));
    add("lancement", &|i| i["state"] = Value::Null);
    add("Admin muet", &|i| {
        i["state"] = Value::Null;
        i["silent"] = true.into();
    });
    add("arrêtée", &|i| i["kyber"] = "stopped".into());
    add("pas installée", &|i| i["kyber"] = "missing".into());
    add("démarre", &|i| i["kyber"] = "starting".into());
    add("mise à jour en cours", &|i| i["busy"] = "updating".into());
    add("en session", &live);
    add("appareil prêt à devenir un écran", &|i| i["state"]["near"] = near("ready"));
    add("demande d'écran envoyée", &|i| i["state"]["near"] = near("waiting"));
    add("écran en plus", &|i| i["state"]["near"] = near("open"));
    add("demande d'écran refusée", &|i| i["state"]["near"] = near("ended"));
    add("session d'une ancienne app", &|i| i["state"]["session"] = true.into());
    add("prêtée", &lent);
    add("prêt sans fin", &|i| {
        lent(i);
        i["state"]["lend"]["borrower"]["until"] = Value::Null;
    });
    add("reprise", &|i| {
        lent(i);
        i["state"]["lend"]["notice"] = json!({ "reason": "taken_back", "at": NOW + 90 });
    });
    add("tout à la fois", &|i| {
        live(i);
        i["state"]["recording"] = json!({ "active": true, "elapsed": 4000, "folder": "D:\\Mes vidéos\\Parties", "default_folder": false, "last": { "ended_at": NOW - 3, "seconds": 61 } });
        i["state"]["update_available"] = "0.91.0".into();
        i["state"]["pair_requests"] = json!([{ "id": "a", "name": "Apple TV", "code": "123456" }, { "id": "b", "name": "TV" }]);
        i["state"]["lend"]["requests"] = json!([{ "id": "c", "name": "Max", "steam": "host", "via": "relay" }]);
        i["state"]["pending_access"] = json!([{ "device": "iPad", "grant": true }, { "device": "Mac", "grant": false }]);
        i["state"]["remote_admin_sessions"] = json!(["Léa", "Max"]);
        i["state"]["relay"] = json!({ "state": "unreachable", "remote_access": true });
        i["setup_code"] = "K7QM-4TXR".into();
        i["error"] = "Un appareil est en session.".into();
    });
    for origin in ["local", "host"] {
        add("partage", &move |i| {
            i["state"]["share"] = json!({
                "open": true, "origin": origin, "host": "Léa", "code": "305718", "link": "kybernow://join?code=305718", "web": "https://x/305718", "relay": { "state": "connecting" },
                "display": { "index": 2 }, "guests": [{ "id": "g1", "name": "Nadia", "pending": true, "via": "relay" }, { "id": "g2", "name": "Léo", "role": "kbm" }],
            });
        });
    }
    add("regarder", &|i| i["state"]["share"] = json!({ "open": true, "origin": "local", "watch": "Zoé", "code": "1", "display": { "index": 1 }, "guests": [] }));
    all
}

#[test]
fn catalogues_alignes() {
    text::check();
}

/// Chaque clé écrite dans le code existe : une clé absente s'afficherait telle quelle.
#[test]
fn chaque_texte_existe() {
    for (name, input) in situations() {
        let mut texts = vec![];
        strings(&view(&input), &mut texts);
        for text in texts {
            let part = text.split('.').next().unwrap_or_default();
            let key = text.contains('.') && !text.contains(' ') && ["station", "status", "stationMenu", "request", "share", "lend", "stationPage", "confirm", "notification", "systemMenu", "stationNotice"].contains(&part);
            assert!(!key, "{name} : la clé {text} n'a pas de texte");
            // Le modèle d'un décompte garde sa place, remplie chaque seconde par la page.
            let model = text.ends_with("{t}");
            assert!(model || !text.contains('{') && !text.contains("null"), "{name} : « {text} » mal rempli");
        }
    }
    for source in [include_str!("pages.rs"), include_str!("menu.rs"), include_str!("notices.rs"), include_str!("lib.rs"), include_str!("when.rs")] {
        for key in source.split('"').skip(1).step_by(2) {
            let known = ["station.", "status.", "stationMenu.", "request.", "stationPage.", "notification.", "systemMenu.", "stationNotice."].iter().any(|p| key.starts_with(p));
            if known && !key.contains('{') && !key.ends_with('.') {
                assert!(text::exists(key) || text::exists(&format!("{key}.one")), "clé inconnue : {key}");
            }
        }
    }
}

/// Un bouton, une ligne ou une entrée de menu fait toujours quelque chose.
#[test]
fn chaque_demande_est_comprise() {
    let pages = ["home", "display", "share", "lend", "web", "station", "q.end", "q.stop", "q.restart", "q.takeBack", "q.password", "q.close", "q.stopQuit"];
    for (name, input) in situations() {
        let shown = view(&input);
        let mut all = vec![];
        commands(&shown, &mut all);
        assert!(all.len() > 3, "{name}");
        for cmd in all {
            match cmd["cmd"].as_str() {
                Some(_) => assert!(!command(&cmd).is_null(), "{name} : {cmd}"),
                None => assert!(pages.contains(&cmd["page"].as_str().unwrap_or_default()), "{name} : {cmd}"),
            }
        }
    }
}

#[test]
fn une_seule_icone_par_ordre_de_priorite() {
    let look = |change: &dyn Fn(&mut Value)| with(|i| change(i))["icon"].as_str().unwrap().to_owned();
    assert_eq!(look(&|_| {}), "idle");
    assert_eq!(look(&live), "session");
    assert_eq!(look(&lent), "lent");
    let update = |i: &mut Value| i["state"]["update_available"] = "0.91.0".into();
    assert_eq!(look(&update), "update");
    assert_eq!(look(&|i| (update(i), live(i)).0), "session", "une session passe avant une mise à jour");
    let record = |i: &mut Value| i["state"]["recording"] = json!({ "active": true });
    assert_eq!(look(&|i| (live(i), record(i)).0), "recording");
    let ask = |i: &mut Value| i["state"]["pair_requests"] = json!([{ "id": "a", "name": "TV" }]);
    assert_eq!(look(&|i| (live(i), record(i), ask(i)).0), "attention");
    assert_eq!(look(&|i| (ask(i), i["kyber"] = "stopped".into()).0), "stopped");
    assert_eq!(look(&|i| i["busy"] = "restarting".into()), "stopped");
    // Le relais ne compte que si l'on s'en sert hors de chez soi.
    assert_eq!(look(&|i| i["state"]["relay"] = json!({ "state": "unreachable", "remote_access": false })), "idle");
    assert_eq!(look(&|i| i["state"]["relay"] = json!({ "state": "unreachable", "remote_access": true })), "attention");
    // Invités d'un écran partagé depuis l'ordinateur.
    let guests = |pending: bool| move |i: &mut Value| i["state"]["share"] = json!({ "open": true, "origin": "local", "display": { "index": 1 }, "guests": [{ "id": "g", "name": "Léo", "pending": pending }] });
    assert_eq!(look(&guests(false)), "session");
    assert_eq!(look(&guests(true)), "attention");
}

/// En session, on peut toujours y mettre fin d'ici, même quand un avis passe devant.
#[test]
fn la_session_se_termine_toujours_d_ici() {
    let shown = with(|i| {
        live(i);
        i["state"]["relay"] = json!({ "state": "unreachable", "remote_access": true });
    });
    let mut all = vec![];
    commands(&shown["panel"]["home"], &mut all);
    assert!(all.contains(&json!({ "page": "q.end" })));
    let ask = &shown["panel"]["asks"]["q.stop"]["text"];
    assert_eq!(ask, "Un appareil est connecté. Arrêter la Station coupera sa session.");
}

/// Enregistrement en cours, redémarrage en attente : « Mettre fin à la session » reste là.
#[test]
fn la_fin_de_session_reste_pendant_un_enregistrement() {
    let changes: [fn(&mut Value); 2] = [
        |i| i["state"]["recording"] = json!({ "active": true, "elapsed": 12 }),
        |i| i["state"]["pending_access"] = json!([{ "name": "Léa", "grant": true }]),
    ];
    for change in changes {
        let shown = with(|i| (live(i), change(i)).0);
        let mut all = vec![];
        commands(&shown["panel"]["home"], &mut all);
        assert!(all.contains(&json!({ "page": "q.end" })), "{}", shown["panel"]["home"]);
    }
}

/// Une question disparaît avec ce qui la motivait.
#[test]
fn les_questions_finissent_avec_leur_raison() {
    assert!(with(live)["panel"]["asks"]["q.end"].is_object());
    assert!(with(|_| ())["panel"]["asks"]["q.end"].is_null());
    assert!(with(lent)["panel"]["asks"]["q.takeBack"].is_object());
    assert!(with(|_| ())["panel"]["asks"]["q.takeBack"].is_null());
}

/// « Arrêter aussi la Station » prévient comme « Arrêter la Station », et n'interroge pas pour rien.
#[test]
fn fermer_l_icone_et_arreter_previent() {
    let share = |i: &mut Value| i["state"]["share"] = json!({ "open": true, "origin": "local", "display": { "index": 1 }, "guests": [{ "id": "g", "name": "Nadia", "role": "spectator" }] });
    let changes: [(fn(&mut Value), &str); 2] = [(live, "Un appareil est connecté"), (lent, "prêté à Sam")];
    for (change, words) in changes {
        let asks = with(change)["panel"]["asks"].clone();
        assert_eq!(asks["q.close"]["other"]["cmd"], json!({ "page": "q.stopQuit" }));
        assert!(asks["q.stopQuit"]["text"].as_str().unwrap().contains(words), "{asks}");
        assert_eq!(asks["q.stopQuit"]["cmd"], json!({ "cmd": "stopAndQuit" }));
    }
    assert!(with(share)["panel"]["asks"]["q.stopQuit"]["text"].as_str().unwrap().contains("Nadia"));
    let quiet = with(|_| ())["panel"]["asks"].clone();
    assert_eq!(quiet["q.close"]["other"]["cmd"], json!({ "cmd": "stopAndQuit" }));
    assert!(quiet["q.stopQuit"].is_null());
}

/// « Prêter » ouvert depuis le bureau : la raison quand rien ne peut se prêter.
#[test]
fn preter_dit_toujours_pourquoi() {
    let why = |change: fn(&mut Value)| with(change)["panel"]["lend"]["why"].clone();
    assert_eq!(why(|i| i["kyber"] = "stopped".into()), "Station arrêtée");
    assert_eq!(why(|i| (i["state"] = Value::Null, i["silent"] = true.into()).0), "Admin ne répond pas");
    assert_eq!(why(|i| i["state"]["lend"]["enabled"] = false.into()), "Le prêt est coupé dans Admin");
    assert!(with(|_| ())["panel"]["lend"]["durations"].is_array());
}

/// Un autre compte Windows n'a pas le jeton de l'icône : la vraie raison, pas une panne.
#[test]
fn un_autre_compte_windows() {
    let shown = with(|i| (i["state"] = Value::Null, i["silent"] = true.into(), i["locked"] = true.into()).0);
    assert_eq!(shown["panel"]["home"]["head"]["title"], "L’icône suit une autre session");
    assert!(!shown.to_string().contains("Admin ne répond pas"));
    // Refusé depuis un instant seulement (Admin redémarre) : on n'accuse personne.
    let starting = with(|i| (i["state"] = Value::Null, i["locked"] = true.into()).0);
    assert!(!starting.to_string().contains("autre session"), "{starting}");
}

/// Sans WebView2 : le menu arrête un partage ; avec le panneau, il n'a pas à le faire.
#[test]
fn sans_panneau_le_menu_arrete_un_partage() {
    let share = |i: &mut Value| i["state"]["share"] = json!({ "open": true, "origin": "local", "display": { "index": 1 }, "guests": [] });
    let stop = json!({ "cmd": "shareStop" });
    let menu = |no_panel: bool| {
        let shown = with(|i| (share(i), i["no_panel"] = no_panel.into()).0);
        let mut all = vec![];
        commands(&shown["menu"], &mut all);
        all
    };
    assert!(menu(true).contains(&stop) && !menu(false).contains(&stop));
}

#[test]
fn phrases() {
    let head = |change: &dyn Fn(&mut Value)| with(|i| change(i))["panel"]["home"]["head"].clone();
    assert_eq!(head(&|_| {})["text"], "Dernière session\u{202f}: iPad, il y a 10 min");
    assert_eq!(head(&lent)["title"], "Prêté à Sam jusqu’à 15 h 32");
    assert_eq!(head(&lent)["text"], "Encore 1 h · avec son compte Steam");
    let back = head(&|i| {
        lent(i);
        i["state"]["lend"]["notice"] = json!({ "reason": "taken_back", "at": NOW + 102 });
    });
    assert_eq!((back["title"].as_str(), back["countdown"]["text"].as_str()), (Some("Reprise dans 1:42"), Some("Reprise dans {t}")));
    assert_eq!(head(&|i| i["state"] = Value::Null)["title"], "Cet ordinateur est prêt", "au lancement, pas d'alarme");
    assert_eq!(head(&|i| (i["state"] = Value::Null, i["silent"] = true.into()).0)["title"], "Admin ne répond pas");
    let shown = with(|_| {});
    assert_eq!(shown["panel"]["web"]["url"], "https://192.168.1.42:9443/link/");
    assert_eq!(shown["tooltip"], "KyberNow Station\nStation en marche\nDernière session\u{202f}: iPad, il y a 10 min");
    assert_eq!(clock(Lang::Fr, 18, 0), "18 h");
    assert_eq!(clock(Lang::En, 18, 5), "18:05");
}

/// Le démarrage avec l'ordinateur se montre d'après ce que le système en dit.
#[test]
fn demarrage_selon_l_etat_reel() {
    let row = |startup: Value| {
        let shown = with(|i| i["startup"] = startup);
        let rows = shown["panel"]["station"]["groups"][0].as_array().unwrap().clone();
        rows.into_iter().find(|r| r["on"].is_boolean())
    };
    assert_eq!(row(Value::Null), None);
    assert_eq!(row(true.into()).unwrap()["cmd"], json!({ "cmd": "startup", "on": false }));
    assert_eq!(row(false.into()).unwrap()["cmd"], json!({ "cmd": "startup", "on": true }));
}

#[test]
fn demandes_a_admin() {
    let path = |c: Value| command(&c)["admin"]["path"].as_str().map(str::to_owned);
    assert_eq!(path(json!({ "cmd": "shareRemove", "id": "a/../b" })).as_deref(), Some("/api/local/share/guest/a%2F%2E%2E%2Fb"));
    assert_eq!(command(&json!({ "cmd": "shareRole", "id": "a", "role": "owner" })), Value::Null);
    assert_eq!(command(&json!({ "cmd": "lendCode", "duration": 60 })), Value::Null);
    assert_eq!(command(&json!({ "cmd": "lendCode", "duration": null, "steam": "x" }))["admin"]["body"], json!({ "duration": null, "steam": "friend" }));
    assert_eq!(command(&json!({ "cmd": "openAdmin", "page": "https://exemple.org" })), json!({ "system": "openAdmin", "page": "" }));
    assert_eq!(command(&json!({ "cmd": "format" })), Value::Null);
}

#[test]
fn ajouter_un_ecran_en_un_geste_par_cote() {
    let page = |state: &str| with(|i| i["state"]["near"] = near(state))["panel"]["display"].clone();
    let ready = page("ready");
    let people = ready["people"].as_array().unwrap();
    assert_eq!(people.len(), 1, "un appareil qui ne sait pas n'y est pas");
    let sides: Vec<Value> = people[0]["buttons"].as_array().unwrap().iter().map(|b| command::command(&b["cmd"])["admin"]["body"]["place"].clone()).collect();
    assert_eq!(sides, ["left", "right"]);
    let waiting = page("waiting");
    assert_eq!(command::command(&waiting["people"][0]["buttons"][0]["cmd"])["admin"]["path"], "/api/local/near/asks/d1");
    assert_eq!(page("open")["people"][0]["text"], "Écran de gauche");
    assert_eq!(page("ended")["why"], "La demande a été refusée.");
    assert!(with(|_| ())["panel"]["display"].is_null(), "un ordinateur qui ne sait pas n'en dit rien");
}

/// Un écran en plus se dit à l'accueil du panneau, avec « Retirer » ; un avis
/// seulement quand c'est l'appareil qui s'est proposé.
#[test]
fn un_ecran_en_plus_se_voit_et_se_retire() {
    let open = |here: Value| {
        with(|i| {
            i["state"]["near"] = near("open");
            i["state"]["near"]["asked"][0]["here"] = here.clone();
        })
    };
    let remove = json!({ "cmd": "displayStop", "id": "d1" });
    let shown = open(false.into());
    let block = &shown["panel"]["home"]["blocks"][0];
    assert_eq!((&block["title"], &block["buttons"][0]["cmd"]), (&json!("iPad est un écran de cet ordinateur"), &remove), "{}", shown["panel"]["home"]);
    let notice = shown["notices"].as_array().unwrap().iter().find(|n| n["id"] == "display:d1").expect("un avis");
    assert_eq!(notice["buttons"][0]["cmd"], remove);
    for asked_here in [Value::from(true), Value::Null] {
        assert!(!open(asked_here)["notices"].to_string().contains("display:"), "demandé d'ici : pas d'avis");
    }
}

/// Qui regarde la session se voit dans l'icône, au panneau et au menu, et s'arrête de là.
#[test]
fn qui_regarde_se_voit_et_s_arrete() {
    let shown = with(|i| {
        i["state"]["near"] = near("ready");
        i["state"]["near"]["watched"] = json!([{ "id": "w1", "what": "live", "name": "iPad" }, { "id": "w2", "what": "session", "name": "Télé" }]);
    });
    let stop = json!({ "cmd": "displayStop", "id": "w1" });
    let block = &shown["panel"]["home"]["blocks"][0];
    assert_eq!((&block["title"], &block["buttons"][0]["cmd"]), (&json!("iPad regarde la session"), &stop), "{}", shown["panel"]["home"]);
    let menu = shown["menu"].as_array().unwrap();
    assert!(menu.iter().any(|m| m["text"] == "iPad regarde la session" && m["items"][0]["cmd"] == stop), "{menu:?}");
    assert!(!shown.to_string().contains("\"w2\""), "un passage n'est pas un regard");
}

/// « Toc toc » : pour une demande, et jamais pendant une session (docs/sons.md).
#[test]
fn only_requests_knock_and_never_during_a_session() {
    let knocks = |i: &Value| -> Vec<(String, bool)> {
        view(i)["notices"].as_array().unwrap().iter().map(|n| (n["id"].as_str().unwrap().split(':').next().unwrap().to_owned(), n["knock"] == true)).collect()
    };
    let mut i = quiet();
    i["state"]["pair_requests"] = json!([{ "id": "a", "name": "Apple TV", "code": "123456" }]);
    i["state"]["lend"]["requests"] = json!([{ "id": "c", "name": "Max", "steam": "host", "via": "relay" }]);
    i["state"]["remote_admin_sessions"] = json!(["Léa"]);
    assert_eq!(knocks(&i), [("pair".into(), true), ("borrow".into(), true), ("remote".into(), false)]);
    for open in [live as fn(&mut Value), lent] {
        let mut i = i.clone();
        open(&mut i);
        assert!(knocks(&i).iter().all(|(_, k)| !k), "{:?}", knocks(&i));
    }
}

/// Une app d'avant la 0.90 demande l'accès par code : dit, sans être une demande à accepter.
#[test]
fn une_app_d_avant_est_a_mettre_a_jour() {
    let v = with(|i| i["state"]["pair_old_apps"] = json!([{ "id": "o1", "name": "Télé du salon" }]));
    let said = |list: &Value| list.as_array().unwrap().iter().find(|b| b["title"] == "Télé du salon est à mettre à jour").cloned().unwrap();
    assert!(said(&v["notices"])["text"].as_str().unwrap().contains("ancienne version"));
    assert_eq!(said(&v["panel"]["home"]["blocks"])["buttons"], json!([]));
    assert_eq!(v["icon"], with(|_| ())["icon"]);
}
