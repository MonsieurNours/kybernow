//! Essais du réveil entre ordinateurs (docs/reveil.md), par les vrais
//! routeurs. Réseau simulé : aucun paquet ne part, rien n'est cherché.

use std::net::Ipv4Addr;

use kybernow_tunnel::wake as pass;

use super::*;
use crate::lan::Network;
use crate::wake::{Card, Kind};
use crate::wake_others::{Sent, own_id, testing};

const BOX: [u8; 6] = [0x02, 0, 0, 0, 0, 1];
const OTHER_BOX: [u8; 6] = [0x02, 0, 0, 0, 0, 2];
const MAC: &str = "02:4B:4E:00:00:09";

/// Une Station de plus, avec son certificat, à cette adresse de ce réseau.
fn at(ip: [u8; 4], router: [u8; 6], mac: &str) -> Station {
    let mut st = station();
    let (cert, _) = crate::tls::ensure_certificate(&st.dir).unwrap();
    let s = AppState::for_tests(st.dir.clone(), Box::new(crate::service::Simulated::default())).with_tls_fingerprint(&crate::tls::fingerprint(&cert).unwrap());
    *s.settings.lock().unwrap() = st.s.settings.lock().unwrap().clone();
    st.s = s;
    place(&st.s, ip, router, mac);
    st
}

fn place(s: &AppState, ip: [u8; 4], router: [u8; 6], mac: &str) {
    let ip = Ipv4Addr::from(ip);
    let network = Network::new(ip, 24, router);
    let card = Card { mac: mac.into(), factory: None, ipv4: Some(ip.to_string()), broadcast: Some(network.broadcast().to_string()), kind: Kind::Ethernet, armed: Some(true), name: String::new(), link_mbps: None };
    *s.wake_others.fake.lock().unwrap() = (vec![card], vec![network]);
}

/// La Station allumée et l'ordinateur qui dormira, dans la même maison,
/// présentés l'un à l'autre par un appareil de confiance des deux.
async fn home() -> (Station, Station) {
    let (on, asleep) = (at([10, 0, 0, 2], BOX, "02:4B:4E:00:00:02"), at([10, 0, 0, 9], BOX, MAC));
    introduce(&on.s, &asleep.s).await;
    let (status, v) = say(&asleep.s, &on.s, true).await;
    assert_eq!((status, v["can"].as_bool()), (StatusCode::OK, Some(true)), "{v}");
    (on, asleep)
}

async fn introduce(a: &AppState, b: &AppState) {
    for (s, other) in [(a, b), (b, a)] {
        let uri = format!("/api/computer/wake/computers/{}", own_id(other).unwrap());
        let (status, v) = call(s, Path::Tunnel, &Method::PUT, &uri, &basic("trusted"), r#"{"name":"PC du grenier"}"#).await;
        assert_eq!(status, StatusCode::OK, "{v}");
    }
}

/// `from` se présente à `to`, depuis son adresse.
async fn say(from: &AppState, to: &AppState, allow: bool) -> (StatusCode, Value) {
    let ip = from.wake_others.fake.lock().unwrap().1[0].ipv4;
    known_at(to, ip, from);
    hear(to, ip, &testing::sealed(from, to, allow).await).await
}

/// À cette adresse, `to` voit la carte de `from`.
fn known_at(to: &AppState, ip: Ipv4Addr, from: &AppState) {
    let mac = pass::parse_mac(&from.wake_others.fake.lock().unwrap().0[0].mac).unwrap();
    to.wake_others.neighbours.lock().unwrap().insert(ip, mac);
}

async fn hear(to: &AppState, ip: Ipv4Addr, body: &str) -> (StatusCode, Value) {
    let mut req = Request::builder().method("POST").uri("/api/wake/station").header("x-kyber-admin", "1").body(Body::from(body.to_string())).unwrap();
    req.extensions_mut().insert(ConnectInfo(SocketAddr::from((ip, 50000))));
    let res = axum::Router::new().merge(crate::api::router(to.clone())).with_state(to.clone()).oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 20).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

async fn ticket(s: &AppState, path: Path, h: &HeaderMap) -> Value {
    call(s, path, &Method::GET, "/api/stream/info", h, "").await.1["wake_pass"].clone()
}

/// Ce que l'app envoie : le laissez-passer que son compte sur `asleep` donne pour `on`.
async fn request(on: &AppState, asleep: &AppState, on_asleep: &HeaderMap) -> String {
    let t = ticket(asleep, Path::Lan, on_asleep).await;
    json!({ "id": t["id"], "pass": pass::pass(t["ticket"].as_str().unwrap_or("rien"), &own_id(on).unwrap()) }).to_string()
}

async fn ask(on: &AppState, h: &HeaderMap, body: &str) -> (StatusCode, String) {
    on.wake_others.forget_limits();
    let (status, v) = call(on, Path::Tunnel, &Method::POST, "/api/wake", h, body).await;
    (status, v["code"].as_str().unwrap_or_default().to_string())
}

fn sent(s: &AppState) -> Vec<Sent> {
    std::mem::take(&mut s.wake_others.sent.lock().unwrap())
}

const OK: (StatusCode, &str) = (StatusCode::OK, "");
const UNKNOWN: (StatusCode, &str) = (StatusCode::NOT_FOUND, "unknown_computer");

fn is(got: (StatusCode, String), want: (StatusCode, &str)) {
    assert_eq!((got.0, got.1.as_str()), want);
}

/// Hors de chez soi, un simple appareil ajouté aux deux ordinateurs réveille
/// celui qui dort ; le paquet reste sur le réseau des deux, pour cette carte.
#[tokio::test]
async fn un_ordinateur_en_reveille_un_autre() {
    let (on, asleep) = home().await;
    let body = request(&on.s, &asleep.s, &basic("added")).await;
    let (status, v) = call(&on.s, Path::Tunnel, &Method::POST, "/api/wake", &basic("added"), &body).await;
    assert_eq!((status, v["sent"].as_bool()), (StatusCode::OK, Some(true)), "{v}");
    let packets = sent(&on.s);
    assert_eq!(packets.len(), 6);
    for p in &packets {
        assert_eq!((p.from, Some(p.mac)), (Ipv4Addr::new(10, 0, 0, 2), pass::parse_mac(MAC)));
        assert!([Ipv4Addr::new(10, 0, 0, 255), Ipv4Addr::BROADCAST].contains(&p.to), "{p:?}");
    }
    // Admin garde la demande : partie, pas revenue.
    let l = view(&on.s).await["last"].clone();
    assert_eq!((l["by"].as_str(), l["back_after"].is_null()), (Some("added"), true), "{l}");
}

/// Ce que lit un appareil de confiance (`waking`).
async fn view(s: &AppState) -> Value {
    call(s, Path::Lan, &Method::GET, "/api/computer", &basic("trusted"), "").await.1["waking"].clone()
}

/// « Réveiller » dans Admin : l'ordinateur endormi l'a accepté d'avance, ou
/// rien. Les mêmes réglages, les mêmes limites, et le fil le dit.
#[tokio::test]
async fn reveiller_depuis_admin() {
    let (on, asleep) = home().await;
    let uri = format!("/api/wake/computers/{}", own_id(&asleep.s).unwrap());
    let go = |path: Path, h: HeaderMap| {
        let (s, uri) = (on.s.clone(), uri.clone());
        async move {
            let (status, v) = call(&s, path, &Method::POST, &uri, &h, "").await;
            (status, v["code"].as_str().unwrap_or_default().to_string())
        }
    };
    // Admin seulement, et sur place (ou « Admin à distance », sa propre session).
    assert_eq!(go(Path::Lan, basic("trusted")).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(go(Path::Tunnel, admin_cookie(&on.s)).await.0, StatusCode::FORBIDDEN);
    assert!(sent(&on.s).is_empty());
    is(go(Path::Lan, admin_cookie(&on.s)).await, OK);
    assert_eq!(sent(&on.s).len(), 6);
    assert_eq!(view(&on.s).await["last"]["by"], "Admin");
    let events = on.s.activity.events(5, crate::i18n::Lang::Fr);
    assert!(events.iter().any(|e| serde_json::to_string(e).unwrap().contains("Demande de réveil envoyée")));
    is(go(Path::Lan, admin_cookie(&on.s)).await, (StatusCode::TOO_MANY_REQUESTS, "too_soon"));
    // L'ordinateur a choisi d'être réveillé par un autre : plus d'ici.
    on.s.wake_others.forget_limits();
    say(&asleep.s, &on.s, false).await;
    is(go(Path::Lan, admin_cookie(&on.s)).await, UNKNOWN);
    // Présenté, mais il n'a encore rien dit.
    let third = at([10, 0, 0, 3], BOX, "02:4B:4E:00:00:03");
    let id = own_id(&third.s).unwrap();
    call(&on.s, Path::Lan, &Method::PUT, &format!("/api/computer/wake/computers/{id}"), &basic("trusted"), "{}").await;
    assert_eq!(call(&on.s, Path::Lan, &Method::POST, &format!("/api/wake/computers/{id}"), &admin_cookie(&on.s), "").await.0, StatusCode::NOT_FOUND);
    assert!(sent(&on.s).is_empty());
}

/// Chaque rôle, des deux côtés : il faut un compte ici et un compte là-bas, et
/// aucun des deux par une invitation.
#[tokio::test]
async fn les_deux_droits_sont_verifies() {
    let (on, asleep) = home().await;
    for here in ["invited", "added", "legacy", "trusted"] {
        for there in ["invited", "added", "legacy", "trusted"] {
            let body = request(&on.s, &asleep.s, &basic(there)).await;
            let want = match (here, there) {
                ("invited", _) => (StatusCode::FORBIDDEN, "not_trusted"),
                (_, "invited") => (StatusCode::NOT_FOUND, "bad"),
                _ => OK,
            };
            let got = ask(&on.s, &basic(here), &body).await;
            if want.1 == "bad" {
                // Pas de billet : pas d'ordinateur non plus dans la demande.
                assert!(!got.0.is_success(), "{here} → {there}");
            } else {
                is(got, want);
            }
            assert_eq!(sent(&on.s).is_empty(), want != OK, "{here} → {there}");
        }
    }
}

/// Le laissez-passer : ni deviné, ni celui d'une autre Station, ni le billet
/// lui-même ; et jamais une adresse MAC donnée par l'app.
#[tokio::test]
async fn rien_sans_le_laissez_passer_de_cet_ordinateur() {
    let (on, asleep) = home().await;
    let third = at([10, 0, 0, 3], BOX, "02:4B:4E:00:00:03");
    let h = basic("added");
    let t = ticket(&asleep.s, Path::Lan, &h).await;
    let (id, secret) = (t["id"].as_str().unwrap(), t["ticket"].as_str().unwrap());
    let with = |id: &str, pass: &str| json!({ "id": id, "pass": pass }).to_string();
    let good = pass::pass(secret, &own_id(&on.s).unwrap());
    for body in [with(id, ""), with(id, secret), with(id, &pass::pass(secret, &own_id(&third.s).unwrap())), with(&own_id(&third.s).unwrap(), &good), with("x", &good)] {
        is(ask(&on.s, &h, &body).await, UNKNOWN);
    }
    let free = json!({ "id": id, "pass": good, "mac": "02:00:00:00:00:77" }).to_string();
    is(ask(&on.s, &h, &free).await, (StatusCode::BAD_REQUEST, "bad_request"));
    assert!(sent(&on.s).is_empty());
    is(ask(&on.s, &h, &with(id, &good)).await, OK);
}

/// Un appareil retiré de l'ordinateur endormi, ou dont le mot de passe a
/// changé, ne le réveille plus dès qu'il l'a redit.
#[tokio::test]
async fn un_droit_retire_ne_reveille_plus() {
    let (on, asleep) = home().await;
    let body = request(&on.s, &asleep.s, &basic("added")).await;
    is(ask(&on.s, &basic("added"), &body).await, OK);
    asleep.s.kyber.upsert_user("added", "un-autre-mot-de-passe").unwrap();
    say(&asleep.s, &on.s, true).await;
    is(ask(&on.s, &basic("added"), &body).await, UNKNOWN);
    let other = request(&on.s, &asleep.s, &basic("legacy")).await;
    is(ask(&on.s, &basic("legacy"), &other).await, OK);
    crate::api::revoke_device(&asleep.s, "id-legacy").await.ok().unwrap();
    say(&asleep.s, &on.s, true).await;
    is(ask(&on.s, &basic("legacy"), &other).await, UNKNOWN);
}

/// La même plage d'adresses derrière une autre box n'est pas le même réseau ;
/// la Station déplacée depuis ne réveille plus rien.
#[tokio::test]
async fn le_meme_reseau_pas_la_meme_plage() {
    let (on, asleep) = home().await;
    let body = request(&on.s, &asleep.s, &basic("added")).await;
    place(&on.s, [10, 0, 0, 2], OTHER_BOX, "02:4B:4E:00:00:02");
    is(ask(&on.s, &basic("added"), &body).await, (StatusCode::CONFLICT, "other_network"));
    assert!(sent(&on.s).is_empty());
    // L'ordinateur le sait aussi quand il se présente.
    let (status, v) = say(&asleep.s, &on.s, true).await;
    assert_eq!((status, v["can"].as_bool(), v["code"].as_str()), (StatusCode::OK, Some(false), Some("other_network")));
    // Sans routeur connu : dans le doute, non.
    on.s.wake_others.fake.lock().unwrap().1.clear();
    is(ask(&on.s, &basic("added"), &body).await, (StatusCode::CONFLICT, "other_network"));
}

#[tokio::test]
async fn les_reglages_decident() {
    let (on, asleep) = home().await;
    let (a, b) = (own_id(&on.s).unwrap(), own_id(&asleep.s).unwrap());
    let body = request(&on.s, &asleep.s, &basic("added")).await;
    let put = |s: AppState, uri: String, body: &'static str| async move { call(&s, Path::Lan, &Method::PUT, &uri, &basic("trusted"), body).await };
    // « Peut réveiller vos autres ordinateurs » coupé.
    let others = "/api/computer/wake/others".to_string();
    assert_eq!(put(on.s.clone(), others.clone(), r#"{"enabled":false}"#).await.1["waking"]["others"], false);
    is(ask(&on.s, &basic("added"), &body).await, (StatusCode::FORBIDDEN, "off"));
    assert_eq!(say(&asleep.s, &on.s, true).await.1["code"], "off");
    put(on.s.clone(), others, r#"{"enabled":true}"#).await;
    // Celui-ci seulement.
    let this = format!("/api/computer/wake/computers/{b}");
    put(on.s.clone(), this.clone(), r#"{"allowed":false}"#).await;
    is(ask(&on.s, &basic("added"), &body).await, (StatusCode::FORBIDDEN, "not_allowed"));
    // Le présenter de nouveau ne rend pas ce qui a été coupé.
    put(on.s.clone(), this.clone(), r#"{"name":"PC du grenier"}"#).await;
    is(ask(&on.s, &basic("added"), &body).await, (StatusCode::FORBIDDEN, "not_allowed"));
    put(on.s.clone(), this, r#"{"allowed":true}"#).await;
    is(ask(&on.s, &basic("added"), &body).await, OK);
    // « Réveillé par… » : un ordinateur connu, sinon rien ne change.
    let by = "/api/computer/wake/by".to_string();
    let (status, v) = put(asleep.s.clone(), by.clone(), r#"{"computer":"0000"}"#).await;
    assert_eq!((status, v["code"].as_str()), (StatusCode::NOT_FOUND, Some("unknown_computer")));
    let choice = json!({ "computer": a }).to_string();
    let (_, v) = call(&asleep.s, Path::Lan, &Method::PUT, &by, &basic("trusted"), &choice).await;
    assert_eq!(v["waking"]["by"].as_str(), Some(a.as_str()));
    assert_eq!(ticket(&asleep.s, Path::Lan, &basic("added")).await["by"].as_str(), Some(a.as_str()));
    // Un autre a été choisi : la Station oublie ce qu'elle savait.
    let (_, v) = say(&asleep.s, &on.s, false).await;
    assert_eq!(v["can"], false);
    is(ask(&on.s, &basic("added"), &body).await, UNKNOWN);
    // Oublié : le choix revient à Auto.
    let (status, v) = call(&asleep.s, Path::Lan, &Method::DELETE, &format!("/api/computer/wake/computers/{a}"), &basic("trusted"), "").await;
    assert_eq!((status, v["waking"]["by"].is_null(), v["waking"]["computers"].as_array().unwrap().len()), (StatusCode::OK, true, 0));
}

/// Le billet : à qui peut se connecter, par un chemin que le relais ne lit pas.
#[tokio::test]
async fn a_qui_va_le_billet() {
    let (on, asleep) = home().await;
    let k = crate::accounts::attach_for_tests(&asleep.s);
    for who in ["added", "legacy", "trusted"] {
        let (lan, tunnel) = (ticket(&asleep.s, Path::Lan, &basic(who)).await, ticket(&asleep.s, Path::Tunnel, &basic(who)).await);
        assert!(lan["ticket"].is_string() && lan["ticket"] == tunnel["ticket"], "{who}");
        assert!(ticket(&asleep.s, Path::Page, &basic(who)).await.is_null(), "{who}");
        // Les autres ordinateurs ne se disent qu'à un appareil de confiance.
        assert_eq!(lan["computers"].is_array(), who == "trusted");
    }
    assert!(ticket(&asleep.s, Path::Lan, &basic("invited")).await.is_null());
    assert!(ticket(&asleep.s, Path::Lan, &admin_cookie(&asleep.s)).await.is_null());
    assert!(ticket(&asleep.s, Path::Lan, &account(&asleep.s, &k, "dev-view", &[Right::View])).await.is_null());
    // Un compte KyberNow, un compte Kyber sur l'autre : chacun son droit.
    let lea = account(&asleep.s, &k, "dev-1", &[Right::Session]);
    let body = request(&on.s, &asleep.s, &lea).await;
    is(ask(&on.s, &basic("added"), &body).await, UNKNOWN);
    say(&asleep.s, &on.s, true).await;
    is(ask(&on.s, &basic("added"), &body).await, OK);
    // Bloqué dans Admin : son laissez-passer ne vaut plus rien.
    asleep.s.accounts.set_blocked(&crate::accounts::entry_id("acc_lea", "dev-1"), true, false);
    say(&asleep.s, &on.s, true).await;
    is(ask(&on.s, &basic("added"), &body).await, UNKNOWN);
}

/// Ce qu'une Station croit d'une autre.
#[tokio::test]
async fn une_declaration_se_verifie() {
    let (on, asleep) = home().await;
    let near = Ipv4Addr::new(10, 0, 0, 9);
    let stranger = at([10, 0, 0, 66], BOX, "02:4B:4E:00:00:66");
    // Pas présentée.
    assert_eq!(hear(&on.s, near, &testing::sealed(&stranger.s, &on.s, true).await).await.0, StatusCode::NOT_FOUND);
    // Changée en route, ou signée d'une autre clé.
    let sealed: Value = serde_json::from_str(&testing::sealed(&asleep.s, &on.s, true).await).unwrap();
    let mut changed = sealed.clone();
    changed["statement"] = json!(sealed["statement"].as_str().unwrap().replace(MAC, "02:4B:4E:00:00:66"));
    assert_ne!(changed, sealed);
    assert_eq!(hear(&on.s, near, &changed.to_string()).await.0, StatusCode::NOT_FOUND);
    let mut forged: Value = serde_json::from_str(&testing::sealed(&stranger.s, &on.s, true).await).unwrap();
    forged["cert"] = sealed["cert"].clone();
    assert_eq!(hear(&on.s, near, &forged.to_string()).await.0, StatusCode::NOT_FOUND);
    // Dite à une autre Station.
    assert_eq!(hear(&on.s, near, &testing::sealed(&asleep.s, &stranger.s, true).await).await.0, StatusCode::NOT_FOUND);
    // Venue d'ailleurs que du réseau local.
    let (status, v) = hear(&on.s, Ipv4Addr::new(82, 66, 39, 1), &sealed.to_string()).await;
    assert_eq!((status, v["code"].as_str()), (StatusCode::CONFLICT, Some("other_network")));
    for path in [Path::Tunnel, Path::Page] {
        let (status, v) = call(&on.s, path, &Method::POST, "/api/wake/station", &basic("trusted"), &sealed.to_string()).await;
        assert_eq!((status, v["code"].as_str()), (StatusCode::FORBIDDEN, Some("relay_forbidden")));
    }
    for junk in ["", "{}", "[]", r#"{"statement":"","cert":"","scheme":0,"signature":""}"#] {
        assert!(hear(&on.s, near, junk).await.0.is_client_error(), "{junk}");
    }
    assert_eq!(hear(&on.s, near, &"x".repeat(100_000)).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(hear(&on.s, near, &sealed.to_string()).await.0, StatusCode::OK);
}

/// La carte annoncée est celle qu'on voit à l'adresse d'où parle l'ordinateur ;
/// aucune autre n'est gardée.
#[tokio::test]
async fn la_carte_est_celle_de_qui_parle() {
    let (on, asleep) = home().await;
    let body = request(&on.s, &asleep.s, &basic("added")).await;
    let ip = Ipv4Addr::new(10, 0, 0, 9);
    for seen in [pass::parse_mac("02:4B:4E:00:00:AA"), None] {
        let mut neighbours = on.s.wake_others.neighbours.lock().unwrap();
        neighbours.clear();
        neighbours.extend(seen.map(|mac| (ip, mac)));
        drop(neighbours);
        let (status, v) = hear(&on.s, ip, &testing::sealed(&asleep.s, &on.s, true).await).await;
        assert_eq!((status, v["can"].as_bool(), v["code"].as_str()), (StatusCode::OK, Some(false), Some("card")));
        is(ask(&on.s, &basic("added"), &body).await, UNKNOWN);
    }
    assert!(sent(&on.s).is_empty());
    say(&asleep.s, &on.s, true).await;
    is(ask(&on.s, &basic("added"), &body).await, OK);
}

/// Une déclaration ne remplace jamais une plus récente, même après « Oublier ».
#[tokio::test]
async fn la_derniere_declaration_l_emporte() {
    let (on, asleep) = home().await;
    let body = request(&on.s, &asleep.s, &basic("added")).await;
    let ip = Ipv4Addr::new(10, 0, 0, 9);
    let before = testing::sealed(&asleep.s, &on.s, true).await;
    asleep.s.kyber.upsert_user("added", "un-autre-mot-de-passe").unwrap();
    say(&asleep.s, &on.s, true).await;
    let (status, v) = hear(&on.s, ip, &before).await;
    assert_eq!((status, v["code"].as_str()), (StatusCode::CONFLICT, Some("outdated")));
    is(ask(&on.s, &basic("added"), &body).await, UNKNOWN);
    let uri = format!("/api/computer/wake/computers/{}", own_id(&asleep.s).unwrap());
    call(&on.s, Path::Lan, &Method::DELETE, &uri, &basic("trusted"), "").await;
    call(&on.s, Path::Lan, &Method::PUT, &uri, &basic("trusted"), r#"{"allowed":true}"#).await;
    assert_eq!(hear(&on.s, ip, &before).await.0, StatusCode::CONFLICT);
    assert_eq!(say(&asleep.s, &on.s, true).await.0, StatusCode::OK);
}

/// Une présentation part avec le dernier appareil de confiance qui la tient.
#[tokio::test]
async fn une_presentation_suit_ses_appareils() {
    let (on, asleep) = home().await;
    let id = own_id(&asleep.s).unwrap();
    let body = request(&on.s, &asleep.s, &basic("added")).await;
    on.s.kyber.upsert_user("second", PASSWORD).unwrap();
    on.s.rights.put(&on.s, "second", Role::Trusted, "Second", Some("id-second"), "admin").unwrap();
    // Il ne la tient pas encore : son app la présente à son tour.
    assert_eq!(ticket(&on.s, Path::Lan, &basic("second")).await["computers"], json!([]));
    call(&on.s, Path::Lan, &Method::PUT, &format!("/api/computer/wake/computers/{id}"), &basic("second"), "{}").await;
    assert_eq!(ticket(&on.s, Path::Lan, &basic("second")).await["computers"], json!([id]));
    crate::api::revoke_device(&on.s, "id-trusted").await.ok().unwrap();
    testing::round(&on.s, &[]).await;
    is(ask(&on.s, &basic("added"), &body).await, OK);
    // Plus personne : tout de suite, puis l'ordinateur quitte la liste.
    on.s.rights.put(&on.s, "second", Role::Added, "Second", Some("id-second"), "admin").unwrap();
    is(ask(&on.s, &basic("added"), &body).await, UNKNOWN);
    assert_eq!(say(&asleep.s, &on.s, true).await.0, StatusCode::NOT_FOUND);
    testing::round(&on.s, &[]).await;
    assert_eq!(crate::wake_others::view(&on.s)["computers"], json!([]));
}

/// « Oublier » tient : une app qui présente encore l'ordinateur ne le ramène
/// pas, une personne si. Jamais revu, il s'oublie de lui-même.
#[tokio::test]
async fn oublier_tient() {
    let (on, asleep) = home().await;
    let id = own_id(&asleep.s).unwrap();
    let uri = format!("/api/computer/wake/computers/{id}");
    let go = |method: Method, body: &'static str| {
        let (s, uri) = (on.s.clone(), uri.clone());
        async move { call(&s, Path::Lan, &method, &uri, &basic("trusted"), body).await.1["waking"].clone() }
    };
    let v = go(Method::DELETE, "").await;
    assert_eq!((&v["computers"], &v["forgotten"][0]["id"]), (&json!([]), &json!(id)));
    // L'app le croit connu : elle ne le présente plus.
    assert_eq!(ticket(&on.s, Path::Lan, &basic("trusted")).await["computers"], json!([id]));
    assert_eq!(go(Method::PUT, r#"{"name":"PC du grenier"}"#).await["computers"], json!([]));
    assert_eq!(say(&asleep.s, &on.s, true).await.0, StatusCode::NOT_FOUND);
    let v = go(Method::PUT, r#"{"allowed":true}"#).await;
    assert_eq!((v["computers"].as_array().unwrap().len(), &v["forgotten"]), (1, &json!([])));
    assert_eq!(say(&asleep.s, &on.s, true).await.0, StatusCode::OK);
    testing::last_seen(&on.s, &id, 89);
    testing::round(&on.s, &[]).await;
    assert_eq!(view(&on.s).await["computers"].as_array().unwrap().len(), 1);
    testing::last_seen(&on.s, &id, 2);
    testing::round(&on.s, &[]).await;
    let v = view(&on.s).await;
    assert_eq!((&v["computers"], &v["forgotten"]), (&json!([]), &json!([])));
}

/// Registre des droits abîmé : ni billet, ni demande, pour personne, jusqu'à ce
/// qu'Admin y réponde ; les présentations, elles, attendent.
#[tokio::test]
async fn pas_de_billet_sans_registre_des_droits() {
    let (on, asleep) = home().await;
    let body = request(&on.s, &asleep.s, &basic("added")).await;
    let again = |st: &Station| {
        std::fs::write(st.dir.join(rights::FILE), b"{ abime").unwrap();
        let (cert, _) = crate::tls::ensure_certificate(&st.dir).unwrap();
        let s = AppState::for_tests(st.dir.clone(), Box::new(crate::service::Simulated::default())).with_tls_fingerprint(&crate::tls::fingerprint(&cert).unwrap());
        *s.settings.lock().unwrap() = st.s.settings.lock().unwrap().clone();
        s
    };
    let damaged = again(&asleep);
    place(&damaged, [10, 0, 0, 9], BOX, MAC);
    for who in ["invited", "added", "trusted"] {
        assert!(ticket(&damaged, Path::Lan, &basic(who)).await.is_null(), "{who}");
    }
    // Ce qu'il dit alors n'ouvre plus rien.
    say(&damaged, &on.s, true).await;
    is(ask(&on.s, &basic("added"), &body).await, UNKNOWN);
    let damaged = again(&on);
    place(&damaged, [10, 0, 0, 2], BOX, "02:4B:4E:00:00:02");
    is(ask(&damaged, &basic("added"), &body).await, (StatusCode::SERVICE_UNAVAILABLE, "rights_unsure"));
    testing::round(&damaged, &[]).await;
    assert_eq!(crate::wake_others::view(&damaged)["computers"].as_array().unwrap().len(), 1);
}

/// De quoi présenter les ordinateurs : l'empreinte du réseau, la même des deux
/// côtés d'une même box, et à un appareil de confiance seulement.
#[tokio::test]
async fn le_billet_dit_le_reseau() {
    let (on, asleep) = home().await;
    let elsewhere = at([10, 0, 0, 9], OTHER_BOX, MAC);
    let networks = |s: AppState, who: &'static str| async move { ticket(&s, Path::Lan, &basic(who)).await["networks"].clone() };
    let here = networks(on.s.clone(), "trusted").await;
    assert_eq!((here.as_array().unwrap().len(), &here), (1, &networks(asleep.s.clone(), "trusted").await));
    assert_ne!(here, networks(elsewhere.s.clone(), "trusted").await);
    assert!(networks(on.s.clone(), "added").await.is_null());
}

#[tokio::test]
async fn les_demandes_sont_limitees() {
    let (on, asleep) = home().await;
    let body = request(&on.s, &asleep.s, &basic("added")).await;
    let now = || async { call(&on.s, Path::Tunnel, &Method::POST, "/api/wake", &basic("added"), &body).await };
    assert_eq!(now().await.0, StatusCode::OK);
    let (status, v) = now().await;
    assert_eq!((status, v["code"].as_str()), (StatusCode::TOO_MANY_REQUESTS, Some("too_soon")));
    assert!((1..=10).contains(&v["retry_after"].as_u64().unwrap()));
    assert_eq!(sent(&on.s).len(), 6, "la seconde demande n'a rien envoyé");
    // Un autre appareil n'attend pas la fin de la pause du premier.
    let trusted = request(&on.s, &asleep.s, &basic("trusted")).await;
    assert_eq!(call(&on.s, Path::Lan, &Method::POST, "/api/wake", &basic("trusted"), &trusted).await.0, StatusCode::OK);
    // Les demandes sans suite se comptent aussi.
    let junk = json!({ "id": own_id(&asleep.s), "pass": "x" }).to_string();
    let mut last = StatusCode::OK;
    for _ in 0..61 {
        last = call(&on.s, Path::Lan, &Method::POST, "/api/wake", &basic("legacy"), &junk).await.0;
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
}

/// Le secret des billets reste au compte de la Station, copie comprise, et
/// tout revient après un redémarrage d'Admin.
#[cfg(unix)]
#[tokio::test]
async fn apres_un_redemarrage() {
    use std::os::unix::fs::PermissionsExt;
    let (on, asleep) = home().await;
    let body = request(&on.s, &asleep.s, &basic("added")).await;
    for st in [&on, &asleep] {
        let again = crate::wake_others::WakeOthers::load(&st.dir);
        drop(again);
        for file in ["wake-others.json", "wake-others.json.bak"] {
            let mode = std::fs::metadata(st.dir.join(file)).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "{file}");
        }
    }
    let fp = |st: &Station| crate::tls::fingerprint(&crate::tls::ensure_certificate(&st.dir).unwrap().0).unwrap();
    let later = AppState::for_tests(on.dir.clone(), Box::new(crate::service::Simulated::default())).with_tls_fingerprint(&fp(&on));
    *later.settings.lock().unwrap() = on.s.settings.lock().unwrap().clone();
    place(&later, [10, 0, 0, 2], BOX, "02:4B:4E:00:00:02");
    is(ask(&later, &basic("added"), &body).await, OK);
}

/// Présenter : un ordinateur, pas soi-même, et un nombre borné.
#[tokio::test]
async fn presenter_un_ordinateur() {
    let st = at([10, 0, 0, 2], BOX, "02:4B:4E:00:00:02");
    let go = |id: String, body: &'static str| {
        let s = st.s.clone();
        async move { call(&s, Path::Lan, &Method::PUT, &format!("/api/computer/wake/computers/{id}"), &basic("trusted"), body).await }
    };
    for bad in [own_id(&st.s).unwrap(), "abc".into(), "zz".repeat(32)] {
        assert_eq!(go(bad, "{}").await.0, StatusCode::NOT_FOUND);
    }
    // L'app ne dit pas la carte réseau.
    assert_eq!(go("ab".repeat(32), r#"{"name":"x","mac":"02:00:00:00:00:77"}"#).await.0, StatusCode::BAD_REQUEST);
    for i in 0..16 {
        assert_eq!(go(format!("{i:064x}"), "{}").await.0, StatusCode::OK);
    }
    let (status, v) = go("ab".repeat(32), "{}").await;
    assert_eq!((status, v["code"].as_str()), (StatusCode::CONFLICT, Some("full")));
    // Une Station sans certificat ne propose rien, et ne casse rien.
    let plain = station();
    let (_, v) = call(&plain.s, Path::Lan, &Method::GET, "/api/computer", &basic("trusted"), "").await;
    assert!(v["waking"].is_null() && v["awake"].is_object());
    assert!(ticket(&plain.s, Path::Lan, &basic("trusted")).await.is_null());
}

/// Sert cette Station en TLS, sur la boucle locale.
fn serve(st: &Station) -> (std::net::SocketAddrV4, tokio::task::JoinHandle<()>) {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let (cert, key) = crate::tls::ensure_certificate(&st.dir).unwrap();
    let app = axum::Router::new().merge(crate::api::router(st.s.clone())).with_state(st.s.clone());
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let SocketAddr::V4(addr) = listener.local_addr().unwrap() else { unreachable!() };
    let task = tokio::spawn(async move {
        let tls = axum_server::tls_rustls::RustlsConfig::from_pem_file(cert, key).await.unwrap();
        axum_server::from_tcp_rustls(listener, tls).unwrap().serve(app.into_make_service_with_connect_info::<SocketAddr>()).await.unwrap();
    });
    (addr, task)
}

/// Deux Stations de la boucle locale, présentées, qui se voient et se servent.
async fn neighbours() -> [(Station, std::net::SocketAddrV4); 2] {
    let (a, b) = (at([127, 0, 0, 2], BOX, "02:4B:4E:00:00:02"), at([127, 0, 0, 9], BOX, MAC));
    introduce(&a.s, &b.s).await;
    known_at(&a.s, Ipv4Addr::LOCALHOST, &b.s);
    known_at(&b.s, Ipv4Addr::LOCALHOST, &a.s);
    let (at_a, at_b) = (serve(&a).0, serve(&b).0);
    [(a, at_a), (b, at_b)]
}

/// Chacune son tour, comme le ferait `supervise` ; les échanges et les
/// écritures de ces passages.
async fn talk([(a, at_a), (b, at_b)]: &[(Station, std::net::SocketAddrV4); 2], turns: usize) -> (usize, usize) {
    let count = || {
        let of = |s: &AppState| (s.wake_others.said.load(Ordering::SeqCst), s.wake_others.writes.load(Ordering::SeqCst));
        let (x, y) = (of(&a.s), of(&b.s));
        (x.0 + y.0, x.1 + y.1)
    };
    let before = count();
    for _ in 0..turns {
        testing::round(&a.s, &[(&b.s, *at_b)]).await;
        testing::round(&b.s, &[(&a.s, *at_a)]).await;
    }
    let after = count();
    (after.0 - before.0, after.1 - before.1)
}

/// Aucune ne peut réveiller l'autre : chacune le dit, puis se tait.
#[tokio::test]
async fn deux_stations_se_taisent_quand_tout_est_dit() {
    // Tout va bien.
    let pair = neighbours().await;
    let (said, written) = talk(&pair, 4).await;
    assert!((2..=6).contains(&said) && written <= 4 * said + 4, "{said} échanges, {written} écritures");
    assert_eq!(talk(&pair, 5).await, (0, 0));
    assert_eq!(view(&pair[0].0.s).await["computers"][0]["wakes_this"], true);
    // Chacune a choisi un troisième ordinateur dans « Réveillé par… ».
    let pair = neighbours().await;
    let third = at([127, 0, 0, 3], BOX, "02:4B:4E:00:00:03");
    for (st, _) in &pair {
        introduce(&st.s, &third.s).await;
        crate::wake_others::set_by(&st.s, own_id(&third.s).as_deref(), None).ok().unwrap();
    }
    let (said, written) = talk(&pair, 4).await;
    assert!((2..=6).contains(&said) && written <= 4 * said + 4, "{said} échanges, {written} écritures");
    assert_eq!(talk(&pair, 5).await, (0, 0), "« Réveillé par » un troisième");
    // Aucune ne voit la carte de l'autre.
    let pair = neighbours().await;
    for (st, _) in &pair {
        st.s.wake_others.neighbours.lock().unwrap().clear();
    }
    let (said, written) = talk(&pair, 4).await;
    assert!((2..=6).contains(&said) && written <= 4 * said + 4, "{said} échanges, {written} écritures");
    assert_eq!(talk(&pair, 5).await, (0, 0), "cartes pas vérifiées");
    // Et ce qui change se dit encore : l'adresse privée du Wi-Fi, par exemple.
    let [(a, _), (b, _)] = &pair;
    known_at(&a.s, Ipv4Addr::LOCALHOST, &b.s);
    known_at(&b.s, Ipv4Addr::LOCALHOST, &a.s);
    place(&b.s, [127, 0, 0, 9], BOX, "32:6E:28:82:90:D7");
    known_at(&a.s, Ipv4Addr::LOCALHOST, &b.s);
    assert!(talk(&pair, 4).await.0 > 0);
    assert_eq!(talk(&pair, 5).await, (0, 0));
    let body = request(&a.s, &b.s, &basic("added")).await;
    is(ask(&a.s, &basic("added"), &body).await, OK);
    assert_eq!(sent(&a.s)[0].mac, pass::parse_mac("32:6E:28:82:90:D7").unwrap());
}

/// Une carte qui n'avait pas pu être vérifiée l'est de nouveau quand
/// l'ordinateur revient sur le réseau, une fois par retour.
#[tokio::test]
async fn une_carte_pas_verifiee_se_relit_au_retour() {
    let pair = neighbours().await;
    let [(a, _), (b, at_b)] = &pair;
    a.s.wake_others.neighbours.lock().unwrap().clear();
    talk(&pair, 4).await;
    assert_eq!(talk(&pair, 5).await, (0, 0));
    let body = request(&a.s, &b.s, &basic("added")).await;
    is(ask(&a.s, &basic("added"), &body).await, UNKNOWN);
    // Toujours là, à la même adresse : ce n'est pas un retour.
    testing::back(&a.s, &b.s, *at_b);
    assert_eq!(talk(&pair, 5).await, (0, 0));
    // Un retour, et la carte ne se lit toujours pas : on se tait de nouveau.
    testing::unannounced(&a.s);
    testing::back(&a.s, &b.s, *at_b);
    let (said, _) = talk(&pair, 4).await;
    assert!((1..=4).contains(&said), "{said} échanges");
    assert_eq!(talk(&pair, 5).await, (0, 0));
    is(ask(&a.s, &basic("added"), &body).await, UNKNOWN);
    // Un autre retour, et elle se lit.
    known_at(&a.s, Ipv4Addr::LOCALHOST, &b.s);
    testing::unannounced(&a.s);
    testing::back(&a.s, &b.s, *at_b);
    talk(&pair, 4).await;
    assert_eq!(talk(&pair, 5).await, (0, 0));
    is(ask(&a.s, &basic("added"), &body).await, OK);
}

/// L'autre a perdu ce qu'on lui avait dit (oublié, puis repris) : on lui redit.
#[tokio::test]
async fn une_declaration_perdue_se_redit() {
    let pair = neighbours().await;
    talk(&pair, 4).await;
    let [(a, _), (b, _)] = &pair;
    let uri = format!("/api/computer/wake/computers/{}", own_id(&b.s).unwrap());
    for (method, body) in [(Method::DELETE, ""), (Method::PUT, r#"{"allowed":true}"#)] {
        call(&a.s, Path::Lan, &method, &uri, &basic("trusted"), body).await;
    }
    talk(&pair, 4).await;
    assert_eq!(talk(&pair, 5).await, (0, 0));
    for (st, _) in &pair {
        let c = view(&st.s).await["computers"][0].clone();
        assert_eq!((&c["from_here"], &c["wakes_this"]), (&json!(true), &json!(true)), "{c}");
    }
}

/// Réveillé, mais pas encore annoncé sur le réseau : il est revenu dès qu'il
/// répond à son adresse d'avant.
#[tokio::test]
async fn revenu_avant_son_annonce() {
    let pair = neighbours().await;
    talk(&pair, 4).await;
    let [(a, _), (b, _)] = &pair;
    testing::unannounced(&a.s);
    let body = request(&a.s, &b.s, &basic("added")).await;
    is(ask(&a.s, &basic("added"), &body).await, OK);
    for _ in 0..50 {
        if view(&a.s).await["last"]["back_after"].is_u64() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    panic!("retour pas vu");
}

/// « Réveillé par… » choisi pendant la veille : il ne remplace pas un choix
/// fait ailleurs depuis, même quand on est revenu à celui d'avant.
#[tokio::test]
async fn un_choix_plus_recent_reste() {
    let (on, asleep) = home().await;
    let a = own_id(&on.s).unwrap();
    let put = |body: Value| {
        let s = asleep.s.clone();
        async move { call(&s, Path::Lan, &Method::PUT, "/api/computer/wake/by", &basic("trusted"), &body.to_string()).await }
    };
    let changes = || async { ticket(&asleep.s, Path::Lan, &basic("trusted")).await["changes"].as_u64().unwrap() };
    let before = changes().await;
    // Rien de changé depuis : pris, une fois.
    assert_eq!(put(json!({ "computer": a, "changes": before })).await.0, StatusCode::OK);
    assert_eq!(changes().await, before + 1);
    // Déjà le sien : rien à refuser, rien ne change.
    assert_eq!(put(json!({ "computer": a, "changes": before })).await.0, StatusCode::OK);
    assert_eq!(changes().await, before + 1);
    // Revenu à Auto ailleurs : le vieux choix ne revient pas.
    assert_eq!(put(json!({ "computer": null })).await.0, StatusCode::OK);
    let (status, v) = put(json!({ "computer": a, "changes": before })).await;
    assert_eq!((status, v["code"].as_str()), (StatusCode::CONFLICT, Some("changed")));
    assert!(ticket(&asleep.s, Path::Lan, &basic("trusted")).await["by"].is_null());
}

/// D'une Station à l'autre, en TLS sur la boucle locale : seulement à celle qui
/// présente le certificat attendu.
#[tokio::test]
async fn d_une_station_a_l_autre() {
    let (on, asleep) = (at([127, 0, 0, 2], BOX, "02:4B:4E:00:00:02"), at([127, 0, 0, 9], BOX, MAC));
    introduce(&on.s, &asleep.s).await;
    let _ = rustls::crypto::ring::default_provider().install_default();
    let offers = || async {
        let c = view(&asleep.s).await["computers"][0].clone();
        (c["wakes_this"].as_bool().unwrap(), c["code"].as_str().map(str::to_owned))
    };
    let refused = |code: &str| (false, Some(code.to_string()));
    assert_eq!(offers().await, refused("not_seen"));
    // Un autre ordinateur a pris son adresse : rien ne lui est dit.
    let stranger = at([127, 0, 0, 66], BOX, "02:4B:4E:00:00:66");
    testing::round(&asleep.s, &[(&on.s, serve(&stranger).0)]).await;
    assert_eq!(offers().await, refused("unreachable"));
    // La vraie.
    let (addr, task) = serve(&on);
    known_at(&on.s, Ipv4Addr::LOCALHOST, &asleep.s);
    known_at(&asleep.s, Ipv4Addr::LOCALHOST, &on.s);
    asleep.s.wake_others.retry_now();
    testing::round(&asleep.s, &[(&on.s, addr)]).await;
    assert_eq!(offers().await, (true, None));
    // Rien de nouveau : pas une connexion de plus, qui réveillerait un Mac endormi.
    task.abort();
    let _ = task.await;
    testing::round(&asleep.s, &[(&on.s, addr)]).await;
    assert_eq!(asleep.s.wake_others.failed(), 0);
    // Du nouveau, et personne au bout : un seul essai, quel que soit le temps qui passe.
    asleep.s.kyber.upsert_user("neuf", PASSWORD).unwrap();
    for _ in 0..3 {
        testing::round(&asleep.s, &[(&on.s, addr)]).await;
    }
    assert_eq!(asleep.s.wake_others.failed(), 1);
    // Un réglage coupé là-bas se dit de lui-même.
    let (back, _task) = serve(&asleep);
    crate::wake_others::set_others(&on.s, false).ok().unwrap();
    testing::round(&on.s, &[(&asleep.s, back)]).await;
    assert_eq!(offers().await, refused("off"));
    // Elle a parlé : elle est revenue, on peut lui redire.
    assert_eq!(asleep.s.wake_others.failed(), 0);
    crate::wake_others::set_others(&on.s, true).ok().unwrap();
    testing::round(&on.s, &[(&asleep.s, back)]).await;
    assert_eq!(offers().await, (true, None));
    // Réveillé : c'est sa Station qui répond, avec son certificat.
    let body = request(&on.s, &asleep.s, &basic("added")).await;
    is(ask(&on.s, &basic("added"), &body).await, OK);
    for _ in 0..50 {
        if view(&on.s).await["last"]["back_after"].is_u64() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    panic!("retour pas vu");
}
