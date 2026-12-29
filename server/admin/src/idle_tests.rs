//! Essais des sessions inactives (docs/sessions-inactives.md) par les vrais
//! routeurs, heure avancée à la main.

use std::time::Duration;

use super::*;
use crate::i18n::Lang;

const MIN: u64 = 60_000;

struct App<'a> {
    s: &'a AppState,
    uri: &'static str,
    headers: HeaderMap,
    body: Value,
    shown: Value,
}

impl App<'_> {
    /// Un signe de vie, 5 s après le précédent, sans action depuis `ms`.
    async fn beat(&mut self, ms: u64) -> Value {
        *self.s.idle.ahead.lock().unwrap() += Duration::from_secs(5);
        let mut body = self.body.clone();
        body["idle"] = json!({ "ms": ms, "shown": self.shown });
        let (status, v) = call(self.s, Path::Lan, &Method::POST, self.uri, &self.headers, &body.to_string()).await;
        assert_eq!(status, StatusCode::OK, "{v}");
        self.shown = v["idle"]["id"].clone();
        v
    }

    /// Plus rien pendant `beats` signes de vie ; le dernier.
    async fn away(&mut self, beats: u32) -> Value {
        let mut last = Value::Null;
        for _ in 0..beats {
            last = self.beat(40 * MIN).await;
        }
        last
    }
}

fn host<'a>(s: &'a AppState, name: &str) -> App<'a> {
    s.activity.begin(Some(info(&format!("id-{name}"), name)), name, None, None);
    App { s, uri: "/api/stream/heartbeat", headers: basic(name), body: json!({ "device_id": format!("id-{name}") }), shown: Value::Null }
}

fn guest<'a>(s: &'a AppState, code: &str, name: &str, ip: &str) -> App<'a> {
    let g = s.share.join(code, name, name, "ios", ip.parse().unwrap(), false).ok().unwrap().guest;
    let mut headers = HeaderMap::new();
    headers.insert("x-kybernow-guest", g.secret().parse().unwrap());
    App { s, uri: "/api/share/beat", headers, body: json!({ "guest": g.id }), shown: Value::Null }
}

fn shared(s: &AppState) -> String {
    let display = crate::share::ShareDisplay { id: 1, index: 1, width: 1920, height: 1080, refresh: 60, name: "e".into() };
    s.share.open(crate::share::Origin::Local, display).unwrap().0.code
}

fn borrower(s: &AppState) -> App<'_> {
    let who = crate::lend::Who::new("Léa", "ipad", "ios", false, crate::lend::Kind::Code, None);
    let loan = s.lend.begin(who, None, crate::lend::Steam::default(), None).unwrap();
    let mut headers = HeaderMap::new();
    headers.insert("x-kybernow-lend", loan.secret().parse().unwrap());
    App { s, uri: "/api/lend/beat", headers, body: json!({ "lend": loan.id }), shown: Value::Null }
}

fn after(s: &AppState, minutes: u32) {
    s.settings.lock().unwrap().idle.minutes = minutes;
}

fn said(s: &AppState, text: &str) -> bool {
    s.activity.events(10, Lang::Fr).iter().any(|e| e.text.contains(text))
}

/// « Sessions inactives » : jamais au départ ; un appareil de confiance le
/// change, et il est gardé.
#[tokio::test]
async fn le_reglage() {
    let st = station();
    let s = &st.s;
    let put = async |who: &str, body: &str| call(s, Path::Lan, &Method::PUT, "/api/computer/idle", &basic(who), body).await;
    let (_, v) = call(s, Path::Lan, &Method::GET, "/api/computer", &basic("trusted"), "").await;
    assert_eq!(v["idle"], json!({ "minutes": 0, "choices": [0, 15, 30, 60] }));
    let (status, v) = put("trusted", r#"{"minutes":30}"#).await;
    assert_eq!((status, &v["idle"]["minutes"]), (StatusCode::OK, &json!(30)));
    assert_eq!(crate::settings::Settings::load(&st.dir).unwrap().idle.minutes, 30);
    assert!(said(s, "Sessions inactives"));
    for body in [r#"{"minutes":5}"#, r#"{"minutes":-1}"#, r#"{"minutes":null}"#, "{}", r#"{"minutes":15,"plus":1}"#] {
        assert_eq!(put("trusted", body).await.0, StatusCode::BAD_REQUEST, "{body}");
    }
    assert_eq!(put("added", r#"{"minutes":0}"#).await.0, StatusCode::FORBIDDEN);
    assert_eq!(crate::idle::minutes(s), 30);
    // Écrite à la main dans le fichier : une durée que l'on ne propose pas ne ferme rien.
    after(s, 1);
    assert_eq!(crate::idle::minutes(s), 0);
}

#[tokio::test]
async fn la_session_de_l_hote_se_ferme_apres_l_avis() {
    let st = station();
    let s = &st.s;
    let mut app = host(s, "trusted");
    assert_eq!(app.away(3).await["idle"], Value::Null, "jamais, au départ");
    after(s, 30);
    let v = app.beat(40 * MIN).await;
    assert_eq!((&v["end"], &v["idle"]["ends_in"], &v["idle"]["minutes"]), (&json!(false), &json!(120), &json!(30)));
    let v = app.away(23).await;
    assert_eq!((&v["end"], &v["idle"]["ends_in"]), (&json!(false), &json!(5)));
    let v = app.away(1).await;
    assert_eq!((&v["end"], &v["idle"]), (&json!(true), &json!({ "minutes": 30, "ended": true })));
    assert!(said(s, "Session de trusted fermée après 30 min sans activité"));
    // Réponse perdue : la même, une seule ligne au fil.
    assert_eq!(app.away(1).await["idle"]["ended"], true);
    assert_eq!(s.activity.events(10, Lang::Fr).iter().filter(|e| e.text.contains("sans activité")).count(), 1);
    // « Revenir » : une session neuve, l'ordinateur ne la retient pas.
    s.activity.end("trusted", Some("id-trusted"), None);
    assert_eq!(crate::awake::wanted(s), crate::awake::Hold::Nothing, "l'ordinateur peut se mettre en veille");
}

/// Une vidéo s'enregistre : l'avis le dit, sans décompte ; ensuite, ses deux
/// minutes. L'invité, lui, n'enregistre rien : il part.
#[tokio::test]
async fn un_enregistrement_repousse_la_fin() {
    let st = station();
    let s = &st.s;
    after(s, 15);
    s.recording.pretend(true);
    let code = shared(s);
    let mut max = guest(s, &code, "Max", "10.0.0.8");
    assert_eq!(max.away(25).await["end"], "idle");
    let mut app = host(s, "trusted");
    let v = app.away(100).await;
    assert_eq!((&v["end"], &v["idle"]["held"], &v["idle"]["ends_in"]), (&json!(false), &json!(true), &Value::Null));
    s.recording.pretend(false);
    assert_eq!(app.away(1).await["idle"]["ends_in"], 120);
    assert_eq!(app.away(24).await["end"], true);
}

/// Une app d'avant ne dit rien de l'activité : sa session n'est jamais fermée,
/// et rien de neuf n'arrive dans la réponse.
#[tokio::test]
async fn une_app_d_avant_reste() {
    let st = station();
    let s = &st.s;
    after(s, 15);
    let code = shared(s);
    let host = host(s, "added");
    let guest = guest(s, &code, "Max", "10.0.0.8");
    for app in [host, guest] {
        for _ in 0..500 {
            *s.idle.ahead.lock().unwrap() += Duration::from_secs(5);
            let (_, v) = call(s, Path::Lan, &Method::POST, app.uri, &app.headers, &app.body.to_string()).await;
            assert!(v["idle"].is_null() && (v["end"] == false || v["end"].is_null()), "{v}");
        }
    }
}

/// Un invité inactif part seul : ni l'hôte ni l'autre invité. L'hôte, inactif
/// lui aussi, attend que ses invités soient partis.
#[tokio::test]
async fn un_invite_inactif_part_seul() {
    let st = station();
    let s = &st.s;
    after(s, 15);
    let mut host = host(s, "trusted");
    let code = shared(s);
    let (mut away, mut playing) = (guest(s, &code, "Max", "10.0.0.8"), guest(s, &code, "Zoé", "10.0.0.9"));
    assert_eq!(away.away(1).await["idle"]["ends_in"], 120);
    let v = away.away(24).await;
    assert_eq!((&v["end"], &v["idle"]["ended"], &v["token"]), (&json!("idle"), &json!(true), &Value::Null));
    assert_eq!(away.away(1).await["end"], "idle", "redit si la réponse s'est perdue");
    let v = playing.beat(1_000).await;
    assert!(v["end"].is_null() && v["idle"].is_null() && v["token"].is_string());
    assert_eq!(s.share.guest_count(), 1);
    assert!(said(s, "Max a quitté le partage après 15 min sans activité"));
    let v = host.away(200).await;
    assert_eq!((&v["end"], &v["idle"]), (&json!(false), &Value::Null), "un invité est encore là");
    s.share.remove(playing.body["guest"].as_str().unwrap());
    assert_eq!(host.away(1).await["idle"]["ends_in"], 120);
    assert_eq!(host.away(24).await["end"], true);
}

/// Un prêt inactif rend l'ordinateur ; lui seul en répond.
#[tokio::test]
async fn un_pret_inactif_rend_l_ordinateur() {
    let st = station();
    let s = &st.s;
    after(s, 15);
    let mut app = borrower(s);
    // Un autre appareil ne peut ni garder le prêt, ni le finir.
    let other = json!({ "device_id": "id-trusted", "idle": { "ms": 0 } }).to_string();
    assert_eq!(app.away(20).await["idle"]["ends_in"], 25);
    call(s, Path::Lan, &Method::POST, "/api/stream/heartbeat", &basic("trusted"), &other).await;
    let v = app.away(5).await;
    assert_eq!((&v["end"], &v["idle"]["minutes"]), (&json!("idle"), &json!(15)));
    let given_back = async {
        while s.lend.loan().is_some() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(10), given_back).await.expect("ordinateur pas rendu");
    let v = app.away(1).await;
    assert_eq!((&v["end"], &v["idle"]["ended"]), (&json!("idle"), &json!(true)));
    assert!(said(s, "Ordinateur rendu"));
}

/// L'appareil qui n'est plus en session (un autre a pris la main) ne ferme rien.
#[tokio::test]
async fn un_autre_appareil_prend_la_main() {
    let st = station();
    let s = &st.s;
    after(s, 15);
    let mut old = host(s, "added");
    old.away(20).await;
    s.activity.claim("id-trusted", "trusted", "trusted");
    let v = old.away(10).await;
    assert_eq!((&v["end"], &v["idle"]), (&json!(true), &Value::Null), "l'autre appareil, pas l'inactivité");
    s.activity.end("added", Some("id-added"), None);
    let mut new = host(s, "trusted");
    let v = old.away(40).await;
    assert_eq!((&v["end"], &v["idle"]), (&json!(false), &Value::Null));
    assert!(new.beat(1_000).await["end"] == false && s.activity.live().unwrap().device_id == "id-trusted");
    assert!(!said(s, "sans activité"));
}
