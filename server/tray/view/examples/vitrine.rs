//! KYBERNOW_VITRINE : les écrans de la Station des maquettes (« Près de
//! l'horloge »), calculés par le vrai code de l'icône, pour le banc
//! (tests/maquettes). Les situations viennent du catalogue du banc lui-même :
//! un écran ajouté là-bas est joué ici sans rien recopier.
//!
//!   cargo run --example vitrine --features vitrine -- tests/maquettes/catalogue/barre.json > vues.json
//!
//! Sortie : `{"<écran>": {"fr": {"input", "view", "page", "copied", "texts"}, "en": …}}`.

use serde_json::{Map, Value, json};
use station_view::{Lang, panel_texts, view};

/// 28/12/2026, 14 h 32 à Paris.
const NOW: i64 = 1_798_464_720;
const HOUR: i64 = 3600;

struct Names {
    pc: &'static str,
    phone: &'static str,
    tablet: &'static str,
    screen: &'static str,
}

const FR: Names = Names { pc: "PC du bureau", phone: "iPhone de Camille", tablet: "iPad de Nadia", screen: "Écran" };
const EN: Names = Names { pc: "Study PC", phone: "Camille’s iPhone", tablet: "Nadia’s iPad", screen: "Display" };

/// Écran, système, page du panneau, état de la demande.
const NEAR: &[(&str, &str, &str, &str)] = &[
    ("near.accueil", "win", "home", "open"),
    ("near.appareils", "win", "display", "ready"),
    ("near.vide", "win", "display", "empty"),
    ("near.attente", "mac", "display", "waiting"),
    ("near.refus", "mac", "display", "refused"),
    ("near.la", "mac", "display", "open"),
];

fn guest(g: &Value, i: usize) -> Value {
    let on = |k: &str| g[k] == 1 || g[k] == true;
    let role = match (on("p"), on("k")) {
        (true, true) => "player_kbm",
        (true, false) => "player",
        (false, true) => "kbm",
        (false, false) => "spectator",
    };
    json!({ "id": format!("g{i}"), "name": g["n"], "role": role, "pending": on("at"), "via": "relay" })
}

/// L'entrée de la bibliothèque pour une situation de la maquette (`yBar.poser`).
fn input(o: &Value, lang: &str) -> Value {
    let n = if lang == "fr" { &FR } else { &EN };
    let etat = o["etat"].as_str().unwrap_or("repos");
    let m = &o["m"];
    let cas = o["cas"].as_str().unwrap_or("dem");
    let notif = o["notif"].as_str().unwrap_or("rien");
    let sys = o["sys"].as_str().unwrap_or("win");
    let relay = json!({ "server": "relais.exemple.org", "remote_access": true, "state": "joined", "reason": null });
    let mut state = json!({
        "hostname": n.pc, "address": "192.168.1.42", "console_port": 443, "session": false, "version": "0.90.0",
        "activity": { "live": null, "last": { "name": n.phone, "ended_at": NOW - 20 * HOUR } },
        "pair_requests": [], "remote_admin_sessions": [], "pending_access": [], "share": null, "share_enabled": true,
        "lend": { "available": true, "enabled": true, "state": "free", "borrower": null, "notice": null, "requests": [], "code": null, "proposed_duration": 7200 },
        "relay": relay, "recording": { "active": false, "folder": "C:\\Users\\camille\\Videos\\KyberNow", "default_folder": true, "last": null },
        "update_available": null,
    });
    let mut now = NOW;
    let six = NOW + 3 * HOUR + 28 * 60; // 18 h
    let live = json!({ "name": n.phone, "started_at": NOW - 34 * 60, "mode": { "width": 2560, "height": 1440, "refresh": 120.0 } });
    let loan = |via: &str| json!({ "id": "r1", "name": "Sam", "via": via, "steam": "friend", "until": six });
    match etat {
        "session" => state["activity"]["live"] = live,
        "rec" => {
            state["activity"]["live"] = live;
            state["recording"]["active"] = true.into();
            state["recording"]["elapsed"] = 134.into();
        }
        "pret" => {
            now = six - 72 * 60;
            state["lend"]["state"] = "lent".into();
            state["lend"]["borrower"] = json!({ "name": "Sam", "steam": "friend", "via": "relay", "since": six - 2 * HOUR, "until": six });
            if let Some(left) = m["reprise"].as_i64() {
                state["lend"]["notice"] = json!({ "reason": "taken_back", "at": now + left });
            }
        }
        "maj" => state["update_available"] = "0.91".into(),
        "att" => match cas {
            "distance" => state["remote_admin_sessions"] = json!(["Camille"]),
            "attente" => {
                state["activity"]["live"] = live;
                state["pending_access"] = json!([{}]);
            }
            "relais" => state["relay"]["state"] = "unreachable".into(),
            "autor" => {}
            _ => {
                state["pair_requests"] = json!([{ "id": "p1", "name": n.tablet, "code": "482913" }]);
                state["lend"]["requests"] = json!([loan("relay")]);
            }
        },
        _ => {}
    }
    match notif {
        "emprunt" => state["lend"]["requests"] = json!([loan("lan")]),
        "rec" => state["recording"]["last"] = json!({ "ended_at": now - 5, "seconds": 42 * 60 }),
        "maj" => state["update_available"] = "0.91".into(),
        _ => {}
    }
    if m["partage"] == 1 || notif == "invite" {
        let shown = json!([{ "n": "Nadia", "at": 1 }, { "n": "Léo", "p": 1 }]);
        let all = m["g"].as_array().or(shown.as_array()).cloned().unwrap_or_default();
        state["share"] = json!({
            "open": true, "origin": "local", "host": n.pc, "code": "305718", "link": "https://exemple.org/j/305718", "web": "https://exemple.org/j/305718",
            "relay": { "state": "joined" }, "display": { "id": 1, "index": 1, "width": 2560, "height": 1440 }, "watch": null,
            "guests": all.iter().enumerate().map(|(i, g)| guest(g, i)).collect::<Vec<_>>(),
        });
    }
    if m["code"] == 1 {
        state["lend"]["code"] = json!({ "code": "724056", "link": "https://exemple.org/p/724056", "web": "https://exemple.org/p/724056", "duration": 7200, "steam": "friend", "relay": { "state": "joined" } });
    }
    let stopped = etat == "arret";
    let mac = sys == "mac";
    json!({
        "os": match sys { "win" => "windows", "mac" => "mac", _ => "linux" },
        "lang": lang, "now": now, "utc_offset": HOUR,
        "kyber": if stopped { "stopped" } else { "running" }, "admin": "running",
        "busy": if m["demarre"] == 1 { json!("starting") } else { Value::Null },
        "startup": if sys == "win" || mac { json!(true) } else { Value::Null },
        "permissions": if mac { json!({ "screen": cas != "autor", "accessibility": true, "microphone": "granted" }) } else { Value::Null },
        "setup_code": if m["init"] == 1 { json!("K7QM-4TXR") } else { Value::Null },
        "displays": [
            { "id": 1, "label": format!("{} 1", n.screen), "width": 2560, "height": 1440, "image": "/maquette/v-jeu.webp" },
            { "id": 2, "label": format!("{} 2", n.screen), "width": 1920, "height": 1080, "image": "/maquette/v-pro.webp" },
        ],
        "state": state,
    })
}

/// Les pages de la maquette sous leur nom d'ici.
fn page(o: &Value) -> &str {
    match o["page"].as_str().unwrap_or("racine") {
        "partager" => "share",
        "preter" => "lend",
        "web" => "web",
        "station" => "station",
        "q.fin" => "q.end",
        "q.stop" => "q.stop",
        "q.redem" => "q.restart",
        "q.repr" => "q.takeBack",
        "q.mdp" => "q.password",
        "q.quit" => "q.close",
        "racine" => "home",
        autre => autre,
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("le catalogue barre.json du banc");
    let catalog: Value = serde_json::from_slice(&std::fs::read(path).expect("catalogue")).expect("catalogue JSON");
    let mut out = Map::new();
    for (id, screen) in catalog["ecrans"].as_object().expect("ecrans") {
        let steps: Vec<&str> = screen["etapes"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let Some(o) = steps.iter().find_map(|s| s.strip_prefix("js:yBar.poser(")?.strip_suffix(')')).and_then(|t| serde_json::from_str::<Value>(t).ok()) else { continue };
        if o["prod"] != "station" {
            continue;
        }
        let both = ["fr", "en"].map(|lang| {
            let asked = input(&o, lang);
            let shown = view(&asked);
            let texts = panel_texts(if lang == "en" { Lang::En } else { Lang::Fr });
            let copied = steps.iter().any(|s| s.contains("[data-a=lien]"));
            (lang.to_owned(), json!({ "view": shown, "page": page(&o), "copied": copied, "texts": texts, "input": asked }))
        });
        out.insert(id.clone(), Value::Object(both.into_iter().collect()));
    }
    // L'écran en plus (docs/ecran-en-plus.md), que les maquettes n'ont pas : le panneau, dans chaque état.
    for (id, sys, page, state) in NEAR {
        let both = ["fr", "en"].map(|lang| {
            let tablet = if lang == "fr" { FR.tablet } else { EN.tablet };
            let phone = if lang == "fr" { FR.phone } else { EN.phone };
            let mut asked = input(&json!({ "sys": sys, "prod": "station", "etat": "repos" }), lang);
            let ask = json!([{ "id": "d1", "what": "screen", "to": "1", "to_name": tablet, "state": if *state == "refused" { "ended" } else { state }, "end": "refused", "place": "right", "here": false }]);
            let device = |id: &str, name: &str, busy: bool| json!({ "id": id, "name": name, "can": ["screen"], "busy": busy });
            asked["state"]["near"] = json!({
                "can": ["screen"],
                "devices": if *state == "empty" { json!([]) } else { json!([device("1", tablet, false), device("2", phone, true)]) },
                "asked": if matches!(*state, "ready" | "empty") { json!([]) } else { ask },
            });
            let texts = panel_texts(if lang == "en" { Lang::En } else { Lang::Fr });
            (lang.to_owned(), json!({ "view": view(&asked), "page": page, "copied": false, "texts": texts, "input": asked }))
        });
        out.insert((*id).to_owned(), Value::Object(both.into_iter().collect()));
    }
    println!("{}", Value::Object(out));
}
