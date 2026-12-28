//! Qui voit quoi, et qui lance quoi, par les vrais routeurs (docs/titres.md).

use axum::http::{HeaderMap, Method, StatusCode};
use kybernow_tunnel::access::Right;
use serde_json::{Value, json};

use crate::AppState;
use crate::rights_tests::{Path, Station, Who, account, basic, call, credentials, lend_to, station, station_with_accounts};

const PREPARE: &str = r#"{"width":1920,"height":1080,"refresh":60,"virtual_display":false,"device":{"id":"DEVICE","name":"Appareil"}EXTRA}"#;

fn prepare(device: &str, extra: &str) -> String {
    PREPARE.replace("DEVICE", device).replace("EXTRA", extra)
}

async fn get(s: &AppState, path: Path, uri: &str, h: &HeaderMap) -> (StatusCode, Value) {
    call(s, path, &Method::GET, uri, h, "").await
}

async fn put(s: &AppState, uri: &str, who: &str, body: Value) -> (StatusCode, Value) {
    call(s, Path::Lan, &Method::PUT, uri, &basic(who), &body.to_string()).await
}

fn names(v: &Value) -> Vec<&str> {
    v["titles"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect()
}

/// Une Station dont le catalogue (de démonstration) est lu.
fn with_titles(st: Station) -> Station {
    st.s.launcher.refresh();
    st
}

async fn list(s: &AppState, who: &str) -> Value {
    let (status, v) = get(s, Path::Lan, "/api/titles", &basic(who)).await;
    assert_eq!(status, StatusCode::OK, "{v}");
    v
}

#[tokio::test]
async fn la_liste_selon_l_appareil_et_le_chemin() {
    let st = with_titles(station());
    let s = &st.s;
    for path in [Path::Lan, Path::Tunnel] {
        let (status, v) = get(s, path, "/api/titles", &basic("added")).await;
        assert_eq!(status, StatusCode::OK);
        assert!(names(&v).contains(&"Valrouge") && names(&v).contains(&"Excel"), "{v}");
        assert_eq!((&v["can_launch"], &v["can_change"], &v["reading"]), (&json!(true), &json!(false), &json!(false)));
    }
    // Rien qui dise où sont les jeux ni comment les lancer.
    let text = list(s, "trusted").await.to_string();
    for secret in ["steam://", "epicgames.launcher", ".exe", "C:\\\\", "target", "exe\""] {
        assert!(!text.contains(secret), "{secret} : {text}");
    }
    // Jamais par une page servie par le relais, ni sans compte.
    for uri in ["/api/titles", "/api/titles/image/00112233445566778899aabbccddeeff.jpg"] {
        assert_eq!(get(s, Path::Page, uri, &basic("trusted")).await.0, StatusCode::FORBIDDEN);
        assert_eq!(get(s, Path::Lan, uri, &HeaderMap::new()).await.0, StatusCode::UNAUTHORIZED);
    }
    assert_eq!(get(s, Path::Page, "/api/stream/info", &basic("trusted")).await.1["titles"], Value::Null);
}

#[tokio::test]
async fn une_liste_inchangee_ne_repart_pas() {
    let st = with_titles(station());
    let s = &st.s;
    let info = get(s, Path::Lan, "/api/stream/info", &basic("added")).await.1;
    let v = list(s, "added").await;
    assert_eq!(info["titles"], json!({ "show": true, "version": v["version"] }));
    let mut h = basic("added");
    h.insert("if-none-match", format!("\"{}\"", v["version"].as_str().unwrap()).parse().unwrap());
    assert_eq!(get(s, Path::Lan, "/api/titles", &h).await, (StatusCode::NOT_MODIFIED, Value::Null));
    put(s, "/api/computer/titles/steam-102", "trusted", json!({ "favourite": true })).await;
    assert_eq!(get(s, Path::Lan, "/api/titles", &h).await.0, StatusCode::OK);
}

#[tokio::test]
async fn un_titre_cache_l_est_pour_tous_et_ne_se_lance_pas() {
    let st = with_titles(station());
    let s = &st.s;
    let image = list(s, "added").await["titles"].as_array().unwrap().iter().find(|t| t["id"] == "steam-101").unwrap()["image"].as_str().unwrap().to_string();
    let uri = format!("/api/titles/image/{image}");
    assert_eq!(get(s, Path::Lan, &uri, &basic("added")).await.0, StatusCode::OK);
    let (status, v) = put(s, "/api/computer/titles/steam-101", "trusted", json!({ "shown": false })).await;
    assert_eq!(status, StatusCode::OK, "{v}");
    assert!(v["titles"].as_array().unwrap().iter().any(|t| t["id"] == "steam-101" && t["shown"] == false));
    for who in ["added", "legacy", "trusted"] {
        assert!(!names(&list(s, who).await).contains(&"Valrouge"), "{who}");
    }
    // Son image : pour les réglages seulement.
    assert_eq!(get(s, Path::Lan, &uri, &basic("added")).await.0, StatusCode::NOT_FOUND);
    assert_eq!(get(s, Path::Lan, &uri, &basic("trusted")).await.0, StatusCode::OK);
    // Caché, inconnu, mal écrit : la même réponse, et la session s'ouvre.
    for id in ["steam-101", "steam-999", "../../x", "steam://run/1", ""] {
        let body = prepare("id-added", &format!(r#","title":{}"#, json!(id)));
        let (status, v) = call(s, Path::Lan, &Method::POST, "/api/stream/prepare", &basic("added"), &body).await;
        assert_eq!(status, StatusCode::OK, "{v}");
        assert_eq!(v["title"], json!({ "id": null, "state": "unknown", "launcher": null }), "{id}");
    }
}

#[tokio::test]
async fn coupes_les_titres_ne_se_voient_ni_ne_se_lancent() {
    let st = with_titles(station());
    let s = &st.s;
    assert_eq!(put(s, "/api/computer/titles", "trusted", json!({ "show": false })).await.0, StatusCode::OK);
    let v = list(s, "trusted").await;
    assert_eq!((names(&v).len(), &v["show"]), (0, &json!(false)));
    let body = prepare("id-trusted", r#","title":"steam-101""#);
    assert_eq!(call(s, Path::Lan, &Method::POST, "/api/stream/prepare", &basic("trusted"), &body).await.1["title"]["state"], "unknown");
    // Les réglages, eux, montrent toujours tout.
    assert!(get(s, Path::Lan, "/api/computer/titles", &basic("trusted")).await.1["titles"].as_array().unwrap().len() > 5);
}

#[tokio::test]
async fn les_invites_voient_ce_que_dit_le_reglage_sans_rien_lancer() {
    let (st, k) = station_with_accounts();
    let st = with_titles(st);
    let s = &st.s;
    let viewer = account(s, &k, "tablette", &[Right::View]);
    let code = s.share.open(crate::share::Origin::Local, crate::share::ShareDisplay { id: 1, index: 1, width: 1920, height: 1080, refresh: 60, name: "e".into() }).unwrap().0.code;
    let joined = s.share.join(&code, "Max", "dev", "ios", "10.0.0.9".parse().unwrap(), false).ok().unwrap().guest;
    let mut secret = HeaderMap::new();
    secret.insert(crate::share_api::GUEST_HEADER, joined.secret().parse().unwrap());
    let ask = |path, h: HeaderMap, body: Value| async move { call(s, path, &Method::POST, "/api/share/titles", &h, &body.to_string()).await };
    // En attente de l'accord de l'hôte : encore personne.
    let guest = json!({ "guest": joined.id });
    if joined.pending {
        assert_eq!(ask(Path::Lan, secret.clone(), guest.clone()).await.0, StatusCode::NOT_FOUND);
        let _ = s.share.accept(&joined.id);
    }

    // « Aucun », d'office.
    for h in [basic("invited"), viewer.clone()] {
        let (status, v) = get(s, Path::Lan, "/api/titles", &h).await;
        assert_eq!((status, names(&v).len(), &v["show"]), (StatusCode::OK, 0, &json!(false)));
        assert_eq!(get(s, Path::Lan, "/api/stream/info", &h).await.1["titles"], Value::Null);
    }
    assert_eq!(names(&ask(Path::Lan, secret.clone(), guest.clone()).await.1).len(), 0);

    // « Vos favoris » : ceux qui sont à l'accueil.
    put(s, "/api/computer/titles", "trusted", json!({ "guests": "favourites" })).await;
    put(s, "/api/computer/titles/steam-101", "trusted", json!({ "favourite": true })).await;
    put(s, "/api/computer/titles/steam-102", "trusted", json!({ "favourite": true })).await;
    put(s, "/api/computer/titles/steam-102", "trusted", json!({ "shown": false })).await;
    let mut lists = vec![ask(Path::Lan, secret.clone(), guest.clone()).await.1];
    for h in [basic("invited"), viewer.clone()] {
        lists.push(get(s, Path::Lan, "/api/titles", &h).await.1);
    }
    for v in &lists {
        assert_eq!(names(v), ["Valrouge"]);
        assert_eq!((&v["can_launch"], &v["can_change"], &v["titles"][0]["opened"]), (&json!(false), &json!(false), &Value::Null));
    }
    // Une image de sa liste, pas une autre ; pas sans son secret, ni par une page du relais.
    let image = lists[0]["titles"][0]["image"].clone();
    let other = list(s, "trusted").await["titles"].as_array().unwrap().iter().find(|t| t["name"] == "La Veilleuse").unwrap()["image"].clone();
    assert_eq!(ask(Path::Lan, secret.clone(), json!({ "guest": joined.id, "image": image })).await.0, StatusCode::OK);
    assert_eq!(ask(Path::Lan, secret.clone(), json!({ "guest": joined.id, "image": other })).await.0, StatusCode::NOT_FOUND);
    assert_eq!(ask(Path::Lan, HeaderMap::new(), guest.clone()).await.0, StatusCode::NOT_FOUND);
    assert_eq!(ask(Path::Page, secret.clone(), guest.clone()).await.0, StatusCode::FORBIDDEN);
    // Lancer : non, même un titre qu'il voit.
    let body = prepare("id-invited", r#","title":"steam-101""#);
    assert_eq!(call(s, Path::Lan, &Method::POST, "/api/stream/prepare", &basic("invited"), &body).await.1["title"]["state"], "unknown");
    // Retiré du partage : plus rien.
    s.share.leave(&joined.id, joined.secret());
    assert_eq!(ask(Path::Lan, secret, guest).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn chacun_ses_parties_sauf_pour_le_proprietaire() {
    let st = with_titles(station());
    let s = &st.s;
    let who = |a: &str| crate::rights::account_id(a);
    s.launcher.book.played("steam-103", &who("legacy"), 2_000_000_000);
    s.launcher.book.lasted("steam-103", &who("legacy"), 2_000_000_000, 4800);
    let opened = |v: &Value| v["titles"].as_array().unwrap().iter().find(|t| t["id"] == "steam-103").unwrap()["opened"].clone();
    let play = json!({ "at": 2_000_000_000u64, "seconds": 4800 });
    let trusted = list(s, "trusted").await;
    assert_eq!((opened(&trusted), names(&trusted)[0]), (play.clone(), "Quinconce"));
    assert_eq!(opened(&list(s, "legacy").await), play);
    let added = list(s, "added").await;
    assert_eq!(opened(&added), Value::Null);
    // Ni ce que Steam dit des parties faites sur place.
    assert_eq!(names(&added)[0], "Cap Mistral", "l'ordre alphabétique, rien de plus");
}

#[tokio::test]
async fn seul_un_appareil_de_confiance_regle_les_titres() {
    let (st, k) = station_with_accounts();
    let st = with_titles(st);
    let s = &st.s;
    for who in [Who::Invited, Who::Added, Who::Legacy, Who::AccountSession, Who::AccountAdmin] {
        let h = credentials(s, &k, who);
        assert_eq!(get(s, Path::Lan, "/api/computer/titles", &h).await.0, StatusCode::FORBIDDEN, "{who:?}");
        assert_eq!(call(s, Path::Lan, &Method::PUT, "/api/computer/titles/steam-101", &h, r#"{"favourite":true}"#).await.0, StatusCode::FORBIDDEN, "{who:?}");
    }
    assert_eq!(put(s, "/api/computer/titles", "trusted", json!({ "guests": "tous" })).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(put(s, "/api/computer/titles", "trusted", json!({ "autre": 1 })).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(put(s, "/api/computer/titles/steam-999", "trusted", json!({ "favourite": true })).await.0, StatusCode::NOT_FOUND);
    let (status, v) = put(s, "/api/computer/titles", "trusted", json!({ "guests": "home" })).await;
    assert_eq!((status, &v["guests"], &v["show"]), (StatusCode::OK, &json!("home"), &json!(true)));
    let overview = get(s, Path::Lan, "/api/computer", &basic("trusted")).await.1;
    assert_eq!(overview["titles"]["guests"], "home");
    // Pendant un prêt : à lire seulement.
    lend_to(s, "Léa");
    assert_eq!(put(s, "/api/computer/titles", "trusted", json!({ "show": false })).await.0, StatusCode::CONFLICT);
}

/// Un titre passe avant l'app du début ; une reprise ne relance ni l'un ni l'autre.
#[tokio::test]
async fn un_titre_passe_avant_l_app_du_debut() {
    let st = with_titles(station());
    let s = &st.s;
    let activity = s.activity.clone();
    s.launcher.on_event(std::sync::Arc::new(move |kind: &str, msg| activity.event(kind, msg)));
    let open = |extra: &'static str| async move { call(s, Path::Lan, &Method::POST, "/api/stream/prepare", &basic("trusted"), &prepare("id-trusted", extra)).await.1 };
    let notepad = s.launcher.validate(serde_json::from_value(json!({ "kind": "app", "target": "Sim.Notepad", "name": "Bloc-notes" })).unwrap()).unwrap();
    s.activity.set_launch("id-trusted", Some(notepad)).unwrap();
    let v = open("").await;
    assert_eq!((&v["launch"], &v["title"]), (&json!("Bloc-notes"), &Value::Null));
    let v = open(r#","title":"steam-101""#).await;
    assert_eq!((&v["launch"], &v["title"]), (&Value::Null, &json!({ "id": "steam-101", "state": "starting", "launcher": null })));
    // La suite vient avec le signe de vie, pour cet appareil seulement.
    let beat = |who: &'static str| async move { call(s, Path::Lan, &Method::POST, "/api/stream/heartbeat", &basic(who), &json!({ "device_id": format!("id-{who}") }).to_string()).await.1 };
    let mut state = Value::Null;
    for _ in 0..100 {
        state = beat("trusted").await["title"].clone();
        if state["state"] != "starting" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(state, json!({ "id": "steam-101", "state": "launcher", "launcher": "Steam" }));
    assert_eq!(beat("added").await["title"], Value::Null);
    let v = open(r#","title":"steam-102","title_opened":true"#).await;
    assert_eq!((&v["launch"], &v["title"]), (&Value::Null, &Value::Null));
    assert_eq!(beat("trusted").await["title"]["id"], "steam-101");
    call(s, Path::Lan, &Method::POST, "/api/stream/end", &basic("trusted"), r#"{"device_id":"id-trusted"}"#).await;
    assert_eq!(s.launcher.title_for("id-trusted"), None);
    // Le fil d'Admin dit qu'un titre s'est ouvert, jamais lequel.
    let feed = serde_json::to_string(&s.activity.events(100, crate::i18n::Lang::Fr)).unwrap();
    assert!(feed.contains("s'ouvre") && !feed.contains("Valrouge") && !feed.contains("steam-10"), "{feed}");
}

/// Choisi pendant la session : les mêmes droits, pour l'appareil en session.
#[tokio::test]
async fn un_titre_choisi_pendant_la_session() {
    let st = with_titles(station());
    let s = &st.s;
    let open = |path, who: &'static str, id: &'static str| async move { call(s, path, &Method::POST, &format!("/api/titles/{id}/open"), &basic(who), &json!({ "device_id": format!("id-{who}") }).to_string()).await };
    assert_eq!(open(Path::Lan, "added", "steam-101").await.0, StatusCode::CONFLICT);
    call(s, Path::Lan, &Method::POST, "/api/stream/prepare", &basic("added"), &prepare("id-added", "")).await;
    let (status, v) = open(Path::Tunnel, "added", "steam-101").await;
    assert_eq!((status, &v["title"]["id"], &v["title"]["state"]), (StatusCode::OK, &json!("steam-101"), &json!("starting")), "{v}");
    let v = call(s, Path::Lan, &Method::POST, "/api/stream/heartbeat", &basic("added"), r#"{"device_id":"id-added"}"#).await.1;
    assert_eq!(v["title"]["id"], "steam-101");
    // Un autre appareil, un titre caché ou inconnu, une page du relais, personne.
    assert_eq!(open(Path::Lan, "trusted", "steam-101").await.0, StatusCode::CONFLICT);
    assert_eq!(call(s, Path::Lan, &Method::POST, "/api/titles/steam-101/open", &basic("trusted"), r#"{"device_id":"id-added"}"#).await.0, StatusCode::CONFLICT);
    put(s, "/api/computer/titles/steam-102", "trusted", json!({ "shown": false })).await;
    for id in ["steam-102", "steam-999"] {
        assert_eq!(open(Path::Lan, "added", id).await.1["title"], json!({ "id": null, "state": "unknown", "launcher": null }), "{id}");
    }
    assert_eq!(open(Path::Page, "added", "steam-101").await.0, StatusCode::FORBIDDEN);
    assert_eq!(call(s, Path::Lan, &Method::POST, "/api/titles/steam-101/open", &HeaderMap::new(), "{}").await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn un_ami_voit_les_apps_permises_et_rien_d_autre() {
    let st = with_titles(station());
    let s = &st.s;
    let excel = s.launcher.validate(serde_json::from_value(json!({ "kind": "app", "target": "Sim.Excel", "name": "Excel" })).unwrap()).unwrap();
    {
        let mut settings = s.settings.lock().unwrap();
        settings.lend.enabled = true;
        settings.lend.steam = true;
        settings.lend.apps = vec![excel];
    }
    s.friends.create(&crate::lend::FriendBody { name: Some("Léa".into()), login: Some("lea".into()), ..Default::default() }, crate::lend::hash_friend_password("secret-lea").unwrap()).unwrap();
    let ask = |path, password: &'static str| async move { call(s, path, &Method::POST, "/api/lend/titles", &HeaderMap::new(), &json!({ "login": "lea", "password": password }).to_string()).await };
    let (status, v) = ask(Path::Lan, "secret-lea").await;
    assert_eq!((status, names(&v)), (StatusCode::OK, vec!["Steam", "Excel"]), "{v}");
    assert!(v["titles"][1]["data"].as_str().is_some_and(|d| d.starts_with("iVBOR")), "{v}");
    assert!(!v.to_string().contains("EXCEL.EXE") && !v.to_string().contains("steam://"));
    assert!(!ask(Path::Lan, "faux").await.0.is_success());
    assert_eq!(ask(Path::Page, "secret-lea").await.0, StatusCode::FORBIDDEN);
    s.settings.lock().unwrap().lend.enabled = false;
    assert!(!ask(Path::Lan, "secret-lea").await.0.is_success());
}
