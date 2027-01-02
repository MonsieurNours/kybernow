use axum::http::Method;
use base64::Engine;
use kybernow_tunnel::device::{CHALLENGE_HEADER, Call, DeviceKey, PROOF_HEADER};

use super::*;
use crate::cut;
use crate::rights_tests::{Path as Way, Station, basic, call, refused, station};

#[path = "passage_tests.rs"]
mod passage;

const PRINT: &str = "sha256:AB:CD";
const NEAR: &str = "/api/stream/near";
const ASKS: &str = "/api/stream/near/asks";

fn ready() -> Station {
    let mut st = station();
    std::sync::Arc::get_mut(&mut st.s.0).unwrap().tls_fingerprint = Some(PRINT.into());
    st.s.near.offer(vec![What::Screen, What::Session, What::Live]);
    st
}

/// Un appareil : sa clé, et le compte sous lequel il vient.
struct Phone {
    key: DeviceKey,
    user: &'static str,
    /// Un compte KyberNow ; sinon, son compte de l'ordinateur.
    login: Option<HeaderMap>,
}

impl Phone {
    fn new(seed: u8, user: &'static str) -> Phone {
        Phone { key: DeviceKey::from_seed(&[seed; 32]).unwrap(), user, login: None }
    }
    /// Un appareil d'un compte KyberNow.
    fn account(s: &AppState, signer: &kybernow_tunnel::access::Signer, seed: u8) -> Phone {
        let p = Phone::new(seed, crate::accounts::kyber_user("acc_lea").leak());
        let h = crate::accounts::token_headers(s, signer, "acc_lea", "dev-ipad", &[kybernow_tunnel::access::Right::Session]);
        Phone { login: Some(crate::rights_tests::proven(h, &p.key)), ..p }
    }
    fn id(&self) -> String {
        party_id(self.user, &base64::engine::general_purpose::STANDARD.encode(self.key.public()))
    }
    async fn signed(&self, s: &AppState, way: Way, method: Method, path: &str, body: &str) -> HeaderMap {
        let mut h = self.login.clone().unwrap_or_else(|| basic(self.user));
        let ask = json!({ "key": base64::engine::general_purpose::STANDARD.encode(self.key.public()) }).to_string();
        let (code, v) = call(s, way, &Method::POST, "/api/device/challenge", &h, &ask).await;
        assert_eq!(code, StatusCode::OK, "{v}");
        let challenge = v["challenge"].as_str().unwrap();
        let what = Call { context: CONTEXT, station: PRINT, challenge, number: 1, method: method.as_str(), path, body: body.as_bytes() };
        h.insert(PROOF_HEADER, self.key.call_proof(&what).parse().unwrap());
        h.insert(CHALLENGE_HEADER, format!("{challenge}.1").parse().unwrap());
        h
    }
    async fn call(&self, s: &AppState, method: Method, path: &str, body: &str) -> (StatusCode, Value) {
        let h = self.signed(s, Way::Lan, method.clone(), path, body).await;
        call(s, Way::Lan, &method, path, &h, body).await
    }
    async fn hello(&self, s: &AppState, more: &str) -> Value {
        let body = format!(r#"{{"device":{{"id":"x","name":"Annoncé"}},"screen":{{"width":2752,"height":2064,"refresh":120}},"can":["screen","session","live","hologramme"]{more}}}"#);
        let (code, v) = self.call(s, Method::POST, NEAR, &body).await;
        assert_eq!(code, StatusCode::OK, "{v}");
        v
    }
    async fn ask(&self, s: &AppState, body: Value) -> (StatusCode, Value) {
        self.call(s, Method::POST, ASKS, &body.to_string()).await
    }
}

fn session_of(s: &AppState, user: &str) -> String {
    let info = DeviceInfo { id: format!("id-{user}"), name: format!("Appareil de {user}"), ..Default::default() };
    s.activity.begin(Some(info), user, None, None);
    s.activity.live().unwrap().secret
}

/// Deux appareils de comptes à eux, qui ne se voient pas d'abord.
#[tokio::test]
async fn se_proposer_puis_etre_accepte() {
    let st = ready();
    let s = &st.s;
    let (tab, mac) = (Phone::new(1, "added"), Phone::new(2, "trusted"));
    let secret = session_of(s, "trusted");
    tab.hello(s, "").await;
    // En session, mais rien ne prouve encore que c'est lui : personne ne peut répondre.
    mac.hello(s, "").await;
    let (code, v) = tab.ask(s, json!({ "what": "screen" })).await;
    assert_eq!((code, v["code"].as_str()), (StatusCode::CONFLICT, Some("cannot_answer")), "{v}");
    assert!(v["error"].as_str().unwrap().contains("Appareil de trusted"), "une phrase qui le nomme : {v}");
    let seen = mac.hello(s, &format!(r#","list":true,"session":"{secret}""#)).await;
    assert_eq!(seen["devices"], json!([]), "un appareil dont on ne sait pas à qui il est : {seen}");
    // L'attente du Mac répond dès que la demande arrive.
    let waiting = format!(r#","session":"{secret}","tag":{}"#, seen_tag(&mac, s, &secret).await);
    let started = Instant::now();
    let (news, (code, asked)) = tokio::join!(mac.hello(s, &waiting), async {
        tokio::time::sleep(Duration::from_millis(80)).await;
        tab.ask(s, json!({ "what": "screen", "place": "left" })).await
    });
    assert!(started.elapsed() < Duration::from_secs(5), "sans attendre la fin");
    assert_eq!((code, &news["ask"]["adds"], news["ask"]["place"].as_str()), (StatusCode::OK, &json!(true), Some("left")), "{news} {asked}");
    let uri = format!("{ASKS}/{}/accept", asked["id"].as_str().unwrap());
    let (code, _) = tab.call(s, Method::POST, &uri, "{}").await;
    assert_eq!(code, StatusCode::NOT_FOUND, "on n'accepte pas pour l'autre");
    let (code, _) = mac.call(s, Method::POST, &uri, r#"{"keep":true}"#).await;
    assert_eq!(code, StatusCode::OK);
    let ready = tab.hello(s, "").await;
    assert_eq!(ready["asked"][0]["ticket"].as_str().map(str::len), Some(64), "{ready}");
    // L'accord se lit des deux côtés, dans Admin, et se retire.
    let (_, mine) = tab.call(s, Method::GET, "/api/stream/near/consents", "").await;
    assert_eq!((mine["consents"][0]["use"].as_str(), &mine["consents"][0]["given"]), (Some("adds"), &json!(false)), "{mine}");
    let uri = format!("/api/stream/near/consents/{}", mine["consents"][0]["id"].as_str().unwrap());
    assert_eq!(Phone::new(3, "legacy").call(s, Method::DELETE, &uri, "").await.0, StatusCode::NOT_FOUND);
    assert_eq!(tab.call(s, Method::DELETE, &uri, "").await.0, StatusCode::OK);
    assert_eq!(tab.hello(s, "").await["asked"][0]["end"], "stopped", "ce qu'il permettait s'arrête");
}

async fn seen_tag(p: &Phone, s: &AppState, secret: &str) -> Value {
    p.hello(s, &format!(r#","session":"{secret}""#)).await["tag"].clone()
}

/// Ce que montre la Station n'est pas ce que l'appareil annonce.
#[tokio::test]
async fn un_nom_annonce_ne_remplace_pas_celui_que_l_on_connait() {
    let st = ready();
    let s = &st.s;
    Phone::new(1, "added").hello(s, "").await;
    let known = s.rights.name_of("added").unwrap();
    let news = s.near.news(None, &[What::Screen], true, Instant::now());
    assert_eq!(news["devices"][0]["name"], known.as_str());
    // Deux appareils du même compte, à deux clés : deux appareils.
    Phone::new(9, "added").hello(s, "").await;
    let news = s.near.news(None, &[What::Screen], true, Instant::now());
    assert_eq!(news["devices"].as_array().unwrap().len(), 2);
    assert!(news["devices"][0]["code"].is_string(), "même nom : le code les distingue : {news}");
}

/// Sans clé, avec celle d'un autre, rejoué, pour une autre route : refusé, et rien ne se voit.
#[tokio::test]
async fn la_cle_se_prouve_a_chaque_appel() {
    let st = ready();
    let s = &st.s;
    let p = Phone::new(1, "added");
    let body = r#"{"device":{"id":"x","name":"x"},"can":["screen"]}"#;
    let (code, v) = call(s, Way::Lan, &Method::POST, NEAR, &basic("added"), body).await;
    assert_eq!((code, v["code"].as_str()), (StatusCode::UNAUTHORIZED, Some("challenge")));
    let h = p.signed(s, Way::Lan, Method::POST, NEAR, body).await;
    let try_ = |h: HeaderMap, path: &'static str, body: &'static str| async move { call(s, Way::Lan, &Method::POST, path, &h, body).await.0 };
    assert!(!try_(h.clone(), ASKS, r#"{"what":"screen"}"#).await.is_success(), "une autre route, un autre corps");
    let mut other = h.clone();
    other.insert("authorization", basic("trusted")["authorization"].clone());
    assert!(!try_(other, NEAR, body).await.is_success(), "un autre compte");
    assert_eq!(try_(h.clone(), NEAR, body).await, StatusCode::OK);
    assert!(!try_(h, NEAR, body).await.is_success(), "rejoué");
}

/// Chaque route, chaque rôle, chaque voie : le réseau et le tunnel des apps,
/// jamais une page du relais, jamais un appareil venu par une invitation.
#[tokio::test]
async fn les_voies_et_les_roles() {
    let st = ready();
    let s = &st.s;
    let body = r#"{"device":{"id":"x","name":"x"},"what":"screen","leaving":true}"#;
    let mut routes = 0;
    for route in crate::routes::ROUTES.iter().filter(|r| r.need == crate::routes::Need::Near) {
        routes += 1;
        let uri = crate::routes::tests::sample(route.path);
        for (user, allowed) in [("added", true), ("legacy", true), ("trusted", true), ("invited", false)] {
            let p = Phone::new(1, user);
            for (way, open) in [(Way::Lan, true), (Way::Tunnel, true), (Way::Page, false)] {
                // Le défi vient toujours par le réseau : seule la voie de l'appel change.
                let h = p.signed(s, Way::Lan, route.method.clone(), &uri, body).await;
                let (code, v) = call(s, way, &route.method, &uri, &h, body).await;
                assert_eq!(!refused(code), allowed && open, "{user} {way:?} {uri} : {code} {v}");
            }
        }
    }
    assert_eq!(routes, 8);
}

#[tokio::test]
async fn rien_quand_l_ordinateur_ne_sait_pas_ou_est_prete() {
    let st = ready();
    let s = &st.s;
    s.near.offer(vec![]);
    assert_eq!(info(s), Value::Null);
    let p = Phone::new(1, "added");
    p.hello(s, "").await;
    assert_eq!(p.ask(s, json!({ "what": "screen" })).await.1["code"], "unable");
    s.near.offer(vec![What::Screen]);
    let during = if s.display.extends_alone() { json!([]) } else { json!(["screen"]) };
    assert_eq!(info(s), json!({ "can": ["screen"], "during": during }));
    assert_eq!(p.ask(s, json!({ "what": "session", "to": p.id() })).await.1["code"], "unable", "pas proposé");
    assert_eq!(p.ask(s, json!({ "what": "screen" })).await.0, StatusCode::OK);
}

/// Pendant un prêt : ni demande, ni appareil à montrer, d'où que l'on vienne.
#[tokio::test]
async fn rien_pendant_un_pret() {
    let st = ready();
    let s = &st.s;
    let p = Phone::new(1, "added");
    p.hello(s, "").await;
    let who = crate::lend::Who::new("Léa", "ipad", "ios", false, crate::lend::Kind::Code, None);
    s.lend.begin(who, None, crate::lend::Steam::Friend, None).unwrap();
    let (code, v) = p.ask(s, json!({ "what": "screen" })).await;
    assert_eq!((code, v["code"].as_str()), (StatusCode::CONFLICT, Some("lent")), "{v}");
    let here = call(s, Way::Lan, &Method::POST, NEAR, &HeaderMap::new(), "{}").await.0;
    assert!(refused(here), "un ami ou un invité n'a pas de compte ici : {here}");
}

/// Tous les cas qui retirent un accès, pour un appareil qui a une demande acceptée.
#[tokio::test]
async fn chaque_retrait_coupe_les_appareils_proches() {
    let cases = [
        (Who::Account("added".into()), Why::Removed, true, true),
        (Who::Account("added".into()), Why::Blocked, true, true),
        (Who::Account("added".into()), Why::RightLost, true, false),
        (Who::Account("legacy".into()), Why::Removed, false, false),
        (Who::Entry("autre".into()), Why::Blocked, false, false),
        (Who::KyberNow, Why::Off, false, false),
        (Who::Away, Why::Off, false, false),
        (Who::Relay, Why::RelayChanged, false, false),
        (Who::Everyone, Why::Lent, true, false),
    ];
    for (who, why, ends, forgets) in cases {
        let st = ready();
        let s = &st.s;
        let (tab, mac) = (Phone::new(1, "added"), Phone::new(2, "trusted"));
        let secret = session_of(s, "trusted");
        tab.hello(s, "").await;
        mac.hello(s, &format!(r#","session":"{secret}""#)).await;
        let (_, asked) = tab.ask(s, json!({ "what": "screen" })).await;
        let uri = format!("{ASKS}/{}/accept", asked["id"].as_str().unwrap());
        mac.call(s, Method::POST, &uri, r#"{"keep":true}"#).await;
        cut::access(s, &who, why).await;
        let left = s.near.news(Some(&tab.id()), &[], false, Instant::now());
        assert_eq!(left["asked"][0]["end"] == "stopped", ends, "{who:?} {why:?} : {left}");
        assert_eq!(s.near.consents(None) == json!([]), forgets, "{who:?} {why:?}");
    }
}

/// Qui vient par le relais s'arrête quand l'accès de loin se coupe ; les autres, non.
#[tokio::test]
async fn couper_le_relais_n_arrete_que_ceux_qui_y_passent() {
    let st = ready();
    let s = &st.s;
    let (far, near) = (Phone::new(1, "added"), Phone::new(2, "trusted"));
    let body = r#"{"device":{"id":"x","name":"x"},"screen":{"width":1920,"height":1080,"refresh":60},"can":["screen"]}"#;
    let h = far.signed(s, Way::Tunnel, Method::POST, NEAR, body).await;
    assert_eq!(call(s, Way::Tunnel, &Method::POST, NEAR, &h, body).await.0, StatusCode::OK);
    near.hello(s, "").await;
    cut::access(s, &Who::Away, Why::Off).await;
    let left = s.near.news(None, &[What::Screen], true, Instant::now());
    let ids: Vec<&str> = left["devices"].as_array().unwrap().iter().map(|d| d["id"].as_str().unwrap()).collect();
    assert_eq!(ids, [near.id()]);
}

/// Un iPad ouvert comme écran : la réponse de `open`.
async fn as_display(s: &AppState, p: &Phone, place: &str) -> Value {
    p.hello(s, "").await;
    let (_, own) = p.ask(s, json!({ "what": "screen", "place": place })).await;
    let (code, v) = p.call(s, Method::POST, "/api/stream/near/open", &json!({ "ticket": own["ticket"] }).to_string()).await;
    assert_eq!(code, StatusCode::OK, "{v}");
    v
}

async fn beat_of(s: &AppState, p: &Phone, v: &Value) -> Value {
    p.call(s, Method::POST, "/api/stream/near/beat", &json!({ "near": v["near"], "secret": v["secret"] }).to_string()).await.1
}

#[tokio::test]
async fn un_ipad_devient_un_ecran_puis_s_arrete() {
    let st = ready();
    let s = &st.s;
    let p = Phone::new(1, "added");
    let v = as_display(s, &p, "left").await;
    assert_eq!((v["display"]["width"].as_u64(), v["place"].as_str()), (Some(2752), Some("left")), "{v}");
    assert!(s.display.extra().is_some_and(|e| u64::from(e.display_id()) == v["display"]["id"].as_u64().unwrap()));
    let claims = v["kyber"]["token"].as_str().unwrap().split('.').nth(1).unwrap();
    let claims = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(claims).unwrap();
    let claims: Value = serde_json::from_slice(&claims).unwrap();
    assert_eq!((claims["kn_role"].as_str(), &claims["kn_display"]), (Some("kbm"), &v["display"]["id"]));
    assert_eq!(claims["kn_held"], true, "rien ne sort de son écran");
    let b = beat_of(s, &p, &v).await;
    assert!(b["token"].is_string() && b["end"].is_null(), "{b}");
    settle(s).await;
    assert!(s.display.extra().is_some());
    p.call(s, Method::POST, &format!("{ASKS}/{}/stop", v["near"].as_str().unwrap()), "{}").await;
    settle(s).await;
    assert!(s.display.extra().is_none(), "l'écran s'en va avec lui");
    assert_eq!(beat_of(s, &p, &v).await["end"], "cancelled");
}

/// L'app coupe pendant que l'écran se crée : personne ne le tient, il s'en va.
#[tokio::test]
async fn un_ecran_que_personne_ne_tient_s_en_va() {
    let st = ready();
    let s = &st.s;
    let p = Phone::new(1, "added");
    let v = as_display(s, &p, "right").await;
    s.near.serving.lock().unwrap().clear();
    settle(s).await;
    assert!(s.display.extra().is_some(), "la demande est encore ouverte");
    s.near.end(v["near"].as_str().unwrap(), End::Gone, Instant::now());
    settle(s).await;
    assert!(s.display.extra().is_none());
}

/// L'écran perdu, l'accès retiré, un prêt : l'appareil l'apprend, l'écran s'en va, même si Kyber se tait.
#[tokio::test]
async fn tout_ce_qui_finit_un_ecran_en_plus() {
    let st = ready();
    let s = &st.s;
    let p = Phone::new(1, "added");
    let v = as_display(s, &p, "right").await;
    s.display.retract("essai");
    settle(s).await;
    assert_eq!(beat_of(s, &p, &v).await["end"], "stopped", "perdu par le système");
    settle(s).await;
    let closed = |v: &Value| s.cuts.closes(&kyber_user(v["near"].as_str().unwrap()));
    assert!(closed(&v), "sa session dans Kyber finit aussi");
    for (who, why) in [(Who::Account("added".into()), Why::Blocked), (Who::Everyone, Why::Lent)] {
        let v = as_display(s, &p, "right").await;
        assert!(!closed(&v));
        cut::access(s, &who, why).await;
        settle(s).await;
        assert!(s.display.extra().is_none() && closed(&v), "{who:?}");
    }
}

/// Un écran ouvert pendant qu'une session se prépare n'y survit pas.
#[tokio::test]
async fn une_session_qui_se_prepare_n_a_pas_d_ecran_inconnu() {
    let st = ready();
    let s = &st.s;
    let p = Phone::new(1, "added");
    // Ouvert entre l'annonce de la session et son début : relu à son début.
    make_room(s, "trusted", None, true).await;
    let v = as_display(s, &p, "right").await;
    session_of(s, "trusted");
    session_began(s).await;
    assert!(s.display.extra().is_none());
    assert_eq!(beat_of(s, &p, &v).await["end"], "session");
    s.activity.end("trusted", None, None);
    // Et refusé tant qu'elle se prépare.
    p.hello(s, "").await;
    let (_, own) = p.ask(s, json!({ "what": "screen" })).await;
    s.preparing.fetch_add(1, Ordering::SeqCst);
    let (code, v) = p.call(s, Method::POST, "/api/stream/near/open", &json!({ "ticket": own["ticket"] }).to_string()).await;
    s.preparing.fetch_sub(1, Ordering::SeqCst);
    assert_eq!((code, v["code"].as_str()), (StatusCode::CONFLICT, Some("busy")), "{v}");
    assert!(s.display.extra().is_none());
}

/// Une session s'ouvre sous le même compte, sans clé prouvée : l'écran reste en
/// place, suspendu, et revient à la clé qui le connaît. Une autre, ou le silence : il part.
#[tokio::test]
async fn un_ecran_suspendu_attend_la_cle_de_la_session() {
    for (seed, stays) in [(Some(1), true), (Some(2), false), (None, false)] {
        let st = ready();
        let s = &st.s;
        let p = Phone::new(1, "legacy");
        let v = as_display(s, &p, "right").await;
        let name = kyber_user(v["near"].as_str().unwrap());
        make_room(s, "legacy", None, false).await;
        assert!(s.display.extra().is_some() && s.cuts.closes(&name), "en place, fermé dans Kyber");
        let b = beat_of(s, &p, &v).await;
        assert!(b["wait"] == true && b["token"].is_null() && b["end"].is_null(), "ni jeton ni fin : {b}");
        let secret = session_of(s, "legacy");
        session_began(s).await;
        assert_eq!(beat_of(s, &p, &v).await["wait"], true, "la clé manque encore");
        if let Some(seed) = seed {
            Phone::new(seed, "legacy").hello(s, &format!(r#","session":"{secret}""#)).await;
        } else {
            s.near.wait_is_over();
        }
        assert_eq!(s.near.follow(&holder(s), Instant::now()).len(), usize::from(stays), "{seed:?}");
        settle(s).await;
        assert_eq!(s.display.extra().is_some(), stays, "{seed:?}");
        let b = beat_of(s, &p, &v).await;
        assert!(if stays { b["wait"].is_null() && b["token"].is_string() } else { b["end"] == "session" }, "{seed:?} : {b}");
    }
}

/// Suspendu de nouveau pendant que Kyber le rend : il le reste, dans Kyber aussi.
#[tokio::test]
async fn un_ecran_rendu_puis_suspendu_reste_suspendu() {
    let st = ready();
    let s = &st.s;
    let p = Phone::new(1, "legacy");
    let v = as_display(s, &p, "right").await;
    let id = v["near"].as_str().unwrap();
    make_room(s, "legacy", None, false).await;
    s.near.prepared(Instant::now());
    assert_eq!(s.near.follow(&holder(s), Instant::now()), [id]);
    make_room(s, "legacy", None, false).await;
    give_back(s, id).await;
    assert!(s.near.is_suspended(id) && s.near.is_open(id) && s.cuts.closes(&kyber_user(id)));
}

fn change(v: Value) -> NearChange {
    serde_json::from_value(v).unwrap()
}

/// « Appareils comme écrans » coupé dans Admin : plus rien ne se montre, ce qui
/// était ouvert se ferme, les accords restent.
#[tokio::test]
async fn admin_coupe_toute_la_fonction() {
    let st = ready();
    let s = &st.s;
    let p = Phone::new(1, "added");
    let v = as_display(s, &p, "right").await;
    let Json(off) = admin_settings(State(s.clone()), Json(change(json!({ "displays": false })))).await.unwrap_or_else(|_| panic!("réglage"));
    assert_eq!(off["displays"], false);
    assert!(s.display.extra().is_none() && s.cuts.closes(&kyber_user(v["near"].as_str().unwrap())));
    assert_eq!(info(s)["can"], json!(["session", "live"]), "l'autre fonction reste");
    let Json(off) = admin_settings(State(s.clone()), Json(change(json!({ "sessions": false })))).await.unwrap_or_else(|_| panic!("réglage"));
    assert_eq!(off["displays"], false, "un réglage à la fois");
    assert!(info(s).is_null() && for_icon(s).is_null(), "ni dans les apps, ni dans l'icône");
    admin_settings(State(s.clone()), Json(change(json!({ "sessions": true })))).await.unwrap_or_else(|_| panic!("réglage"));
    p.hello(s, "").await;
    assert_eq!(p.ask(s, json!({ "what": "screen" })).await.1["code"], "unable");
    let Json(on) = admin_settings(State(s.clone()), Json(change(json!({ "displays": true })))).await.unwrap_or_else(|_| panic!("réglage"));
    assert!(on["displays"] == true && info(s)["can"] == json!(["screen", "session", "live"]));
    let old: NearSettings = serde_json::from_str("{}").unwrap();
    assert!(old.displays && old.sessions, "allumé sur une Station qui ne connaissait pas le réglage");
}

/// Un autre compte ne suspend rien : l'écran part. Une session qui n'a pas lieu le rend.
#[tokio::test]
async fn un_ecran_suspendu_revient_si_la_session_n_a_pas_lieu() {
    let st = ready();
    let s = &st.s;
    let p = Phone::new(1, "legacy");
    let v = as_display(s, &p, "right").await;
    make_room(s, "legacy", None, false).await;
    assert!(s.near.follow(&holder(s), Instant::now()).is_empty(), "elle se prépare encore");
    s.near.prepared(Instant::now());
    assert_eq!(s.near.follow(&holder(s), Instant::now()), [v["near"].as_str().unwrap()]);
    make_room(s, "trusted", None, false).await;
    assert!(s.display.extra().is_none());
}

/// Le jeton ne sert qu'à son appareil ; celui qui a accepté perd l'accès, l'écran part.
#[tokio::test]
async fn l_ecran_part_avec_celui_qui_l_a_accepte() {
    let st = ready();
    let s = &st.s;
    let (tab, mac) = (Phone::new(1, "added"), Phone::new(2, "trusted"));
    let secret = session_of(s, "trusted");
    mac.hello(s, &format!(r#","session":"{secret}""#)).await;
    tab.hello(s, "").await;
    let (_, asked) = tab.ask(s, json!({ "what": "screen" })).await;
    mac.call(s, Method::POST, &format!("{ASKS}/{}/accept", asked["id"].as_str().unwrap()), "{}").await;
    let given = json!({ "ticket": tab.hello(s, "").await["asked"][0]["ticket"] }).to_string();
    assert!(!Phone::new(7, "added").call(s, Method::POST, "/api/stream/near/open", &given).await.0.is_success());
    let (code, v) = tab.call(s, Method::POST, "/api/stream/near/open", &given).await;
    assert_eq!(code, StatusCode::OK, "{v}");
    session_began(s).await;
    assert!(s.display.extra().is_some(), "la session l'a accepté");
    cut::access(s, &Who::Account("trusted".into()), Why::Removed).await;
    settle(s).await;
    assert!(s.display.extra().is_none() && s.cuts.closes(&kyber_user(v["near"].as_str().unwrap())));
}

/// L'échange relit le prêt en cours, et le droit de chaque appareil concerné.
#[tokio::test]
async fn l_echange_relit_le_pret_et_les_droits() {
    let st = ready();
    let s = &st.s;
    let p = Phone::new(1, "added");
    p.hello(s, "").await;
    let (_, own) = p.ask(s, json!({ "what": "screen" })).await;
    let friend = crate::lend::Who::new("Léa", "ipad", "ios", false, crate::lend::Kind::Code, None);
    s.lend.begin(friend, None, crate::lend::Steam::Friend, None).unwrap();
    let (code, v) = p.call(s, Method::POST, "/api/stream/near/open", &json!({ "ticket": own["ticket"] }).to_string()).await;
    assert!(!code.is_success() && s.display.extra().is_none(), "{code} {v}");
    let of = |user: &str| Party { id: "1".into(), user: user.into(), entry: None, away: false };
    for (user, wanted) in [("added", true), ("trusted", true), ("legacy", true), ("invited", false), ("supprimé", false)] {
        assert_eq!(still(s, &of(user)), wanted, "{user}");
    }
    assert!(!still(s, &Party { entry: Some("inconnue".into()), ..of("kn-account-x") }));
}

/// Une session d'un autre commence : l'écran prévient, puis se retire, sans bloquer la session.
#[tokio::test]
async fn une_session_fait_partir_l_ecran() {
    let st = ready();
    let s = &st.s;
    let p = Phone::new(1, "added");
    let v = as_display(s, &p, "right").await;
    make_room(s, "added", Some(&p.id()), true).await;
    assert!(s.display.extra().is_some(), "sa propre session, sur Mac : il reste");
    let started = Instant::now();
    make_room(s, "trusted", None, true).await;
    assert!(started.elapsed() >= Duration::from_secs(1) && started.elapsed() < Duration::from_secs(4), "{:?}", started.elapsed());
    assert!(s.display.extra().is_none());
    assert_eq!(beat_of(s, &p, &v).await["end"], "session");
}

/// La première clé prouvée est celle de la session jusqu'à sa fin.
#[tokio::test]
async fn la_session_garde_sa_premiere_cle() {
    let st = ready();
    let s = &st.s;
    let (first, second) = (Phone::new(1, "legacy"), Phone::new(2, "legacy"));
    let prepare = async || {
        let body = json!({ "device": { "id": "poste", "name": "Poste" }, "virtual_display": false, "width": 1280, "height": 720, "refresh": 60 }).to_string();
        let (code, v) = call(s, Way::Lan, &Method::POST, "/api/stream/prepare", &basic("legacy"), &body).await;
        assert_eq!(code, StatusCode::OK, "{v}");
        v["near_session"].as_str().map(str::to_string)
    };
    let of = |p: &Phone| matches!(holder(s), Holder::Known { id, .. } if id == p.id());
    let secret = prepare().await.expect("donné à l'ouverture");
    first.hello(s, &format!(r#","session":"{secret}""#)).await;
    assert!(of(&first));
    // Le même identifiant redemande son écran : la session continue, sa clé aussi.
    assert_eq!(prepare().await, None);
    assert!(of(&first));
    second.hello(s, &format!(r#","session":"{secret}""#)).await;
    assert!(of(&first));
}

/// Une fin demandée n'est pas une fin : l'appareil en session répond encore.
#[tokio::test]
async fn une_session_qui_finit_compte_encore() {
    let st = ready();
    let s = &st.s;
    let (tab, mac) = (Phone::new(1, "added"), Phone::new(2, "trusted"));
    let secret = session_of(s, "trusted");
    mac.hello(s, &format!(r#","session":"{secret}""#)).await;
    tab.hello(s, "").await;
    s.activity.claim("id-added", "added", "Tablette");
    let (code, v) = tab.ask(s, json!({ "what": "screen" })).await;
    assert_eq!((code, v["state"].as_str(), v.get("ticket")), (StatusCode::OK, Some("waiting"), None), "{v}");
}
