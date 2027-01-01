//! La connexion directe hors de chez soi, côté Admin
//! (docs/connexion-directe.md) : qui y a droit, et quand elle se ferme. Le
//! tunnel fait le reste ([`kybernow_tunnel::direct`]).
//!
//! - réglage `[relay] direct`, éteint d'office ;
//! - seulement l'appareil dont la session (ou la partie sur une console) est en
//!   cours, par le tunnel de l'app, avec sa clé ; ajouté par une invitation
//!   compris ; jamais un invité, l'ami d'un prêt, ni un navigateur ;
//! - aucune adresse n'est écrite nulle part.

use std::net::SocketAddr;

use axum::Json;
use axum::body::Bytes;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use kybernow_tunnel::StreamKind;
use kybernow_tunnel::direct::{Ask, DirectError};
use serde_json::{Value, json};

use crate::AppState;
use crate::i18n::Msg;
use crate::relay::Via;

fn refuse(status: StatusCode, code: &str, key: &str) -> Response {
    (status, Json(json!({ "error": Msg::new(key).text(), "code": code }))).into_response()
}

fn allowed_here(s: &AppState) -> bool {
    let st = s.settings.lock().unwrap();
    st.relay.remote_access && st.relay.direct
}

/// `direct` de `GET /api/stream/info`, de `prepare` et des signes de vie par le relais : l'app le lit avant de
/// donner ses adresses, et ne les donne pas si ce n'est pas permis. `guest` pour
/// qui ne fait que regarder ; `lent` pendant un prêt ; `relay` : le relais ne nous dit pas notre adresse (d'avant, ou
/// joint en TCP).
///
/// `client` : par qui vient la demande, chez le relais. S'il passe déjà en
/// direct, un relais qui manque ne lui retire rien : sa session continue sans lui.
pub fn info(s: &AppState, watcher: bool, client: Option<&str>) -> Value {
    let agent = s.relay.agent();
    let reason = why_not(
        watcher,
        allowed_here(s),
        crate::rights::not_lent(s).is_err(),
        agent.as_ref().is_some_and(|a| a.direct_ready() || client.is_some_and(|c| a.direct_clients().iter().any(|d| d == c))),
    );
    json!({ "allowed": reason.is_none(), "reason": reason })
}

/// `reachable` : le relais peut mettre en contact, ou ce client passe déjà en direct.
fn why_not(watcher: bool, allowed: bool, lent: bool, reachable: bool) -> Option<&'static str> {
    match (watcher, allowed, lent, reachable) {
        (true, ..) => Some("guest"),
        (_, false, ..) => Some("off"),
        (_, _, true, _) => Some("lent"),
        (.., false) => Some("relay"),
        _ => None,
    }
}

/// Ce que signe la clé de l'appareil ([`crate::device_key`]) pour demander le direct.
const CONTEXT: &str = "kn-direct/1";

/// Posée sur ce qui arrive par le canal direct, quand le relais n'est plus là.
#[derive(Debug, Clone, Copy)]
pub struct Here;

/// Par ce canal : le signe de vie de la session, et la fin du direct. Une
/// partie sur une console, elle, finit quand le relais manque 30 secondes. Un compte KyberNow ne
/// dépasse pas l'échéance de son dernier jeton, que seul le relais renouvelle.
pub fn gate(s: &AppState, req: &Request) -> Result<(), Response> {
    let ok = matches!(
        (req.method(), req.uri().path()),
        (&Method::POST, "/api/stream/heartbeat") | (&Method::DELETE, "/api/stream/direct")
    );
    if !ok {
        return Err(refuse(StatusCode::FORBIDDEN, "relay_forbidden", "relay.forbidden"));
    }
    match crate::accounts::token_left(s, req.headers()) {
        Some(0) => Err(refuse(StatusCode::UNAUTHORIZED, "token_expired", "relay.forbidden")),
        _ => Ok(()),
    }
}

/// Après un signe de vie reçu par ici : l'autorisation qu'il a renouvelée
/// s'arrête avec le jeton.
pub fn beaten(s: &AppState, client: &str, left: Option<u64>) {
    if let Some(left) = left {
        s.relay.shorten(client, std::time::Duration::from_secs(left));
    }
}

/// `POST /api/stream/direct` : l'app donne ses adresses, la Station répond
/// avec les siennes et un secret pour cette recherche. L'appel est signé par
/// la clé de l'appareil.
pub async fn open(
    State(s): State<AppState>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    peer: Option<axum::Extension<ConnectInfo<SocketAddr>>>,
    via: Option<axum::Extension<Via>>,
    body: Bytes,
) -> Response {
    let Some(via) = via.map(|v| v.0).filter(|v| v.kind == StreamKind::AdminTls) else {
        return refuse(StatusCode::FORBIDDEN, "relay_forbidden", "relay.forbidden");
    };
    if !allowed_here(&s) {
        return refuse(StatusCode::FORBIDDEN, "direct_off", "relay.directOff");
    }
    let path = uri.path_and_query().map_or(uri.path(), |p| p.as_str());
    let device = match crate::device_key::proved(&s, &headers, &method, path, &body, CONTEXT) {
        Ok(d) => d,
        Err(e) => return e.into_response(),
    };
    let may = || {
        let live = s.activity.live().filter(|l| l.user == device.user && !l.end_requested);
        let console = device.entry.as_ref().map_or_else(|| device.user.clone(), |e| format!("kn-{e}"));
        // Pendant un prêt, tout passe par le relais.
        allowed_here(&s) && crate::rights::not_lent(&s).is_ok() && s.relay.may_go_direct(&via.client, live.as_ref().map(|l| (l.user.as_str(), l.device_id.as_str())), Some(&console)) && crate::accounts::fresh(&s, &headers)
    };
    if !may() {
        return refuse(StatusCode::FORBIDDEN, "not_authorized", "relay.forbidden");
    }
    // Permis seulement : refusées, les adresses de l'app ne sont ni lues ni transmises.
    let Ok(ask) = serde_json::from_slice::<Ask>(&body) else { return StatusCode::BAD_REQUEST.into_response() };
    let Some(agent) = s.relay.agent() else { return refuse(StatusCode::CONFLICT, "relay", "relay.directRelay") };
    let Some(seen) = peer.map(|p| p.0.0.ip()) else { return refuse(StatusCode::CONFLICT, "relay", "relay.directRelay") };
    match agent.direct_offer(&via.client, &device.key, &device.user, seen, &ask) {
        Ok(offer) => {
            tracing::info!("connexion directe : demandée par l'appareil {}", device.code);
            // Retiré pendant ces quelques lignes : l'offre ne vaut plus.
            if !may() {
                agent.direct_close(&via.client);
                return refuse(StatusCode::FORBIDDEN, "not_authorized", "relay.forbidden");
            }
            let mut r = Json(offer).into_response();
            r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            r
        }
        Err(DirectError::Refused) => refuse(StatusCode::TOO_MANY_REQUESTS, "too_many", "relay.directRelay"),
        Err(_) => refuse(StatusCode::CONFLICT, "relay", "relay.directRelay"),
    }
}

/// `DELETE /api/stream/direct` : la session de ce client revient sur le relais.
pub async fn close(State(s): State<AppState>, headers: HeaderMap, via: Option<axum::Extension<Via>>) -> Response {
    if let Err(e) = crate::api::stream_user(&s, &headers) {
        return e.into_response();
    }
    if let (Some(via), Some(agent)) = (via, s.relay.agent()) {
        agent.direct_close(&via.0.client);
    }
    Json(json!({ "ok": true })).into_response()
}

/// Le réglage change, d'Admin ou d'un appareil de confiance. Coupé : tous les
/// canaux se ferment, les sessions continuent par le relais.
pub fn set(s: &AppState, on: bool) -> anyhow::Result<bool> {
    let before = s.settings.lock().unwrap().relay.direct;
    if before == on {
        return Ok(false);
    }
    s.update_settings(|st| st.relay.direct = on)?;
    applied(s, on);
    Ok(true)
}

pub fn applied(s: &AppState, on: bool) {
    tracing::info!("relais : connexion directe {}", if on { "autorisée" } else { "coupée" });
    s.activity.event("info", Msg::new(if on { "events.directOn" } else { "events.directOff" }));
    if !on {
        s.relay.close_direct();
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use std::time::Duration;

    use kybernow_tunnel::access::Right;
    use kybernow_tunnel::device::{CHALLENGE_HEADER, Call, DeviceKey, PROOF_HEADER};
    use kybernow_tunnel::msg::Msg as Wire;
    use kybernow_tunnel::testing::FakeRelay;

    use super::*;
    use crate::cut::{self, Who, Why};
    use crate::rights_tests::{Path, basic, call, call_from, info as device, next_ip, proven, station};

    const FINGERPRINT: &str = "sha256:ab:cd";

    fn via() -> Via {
        Via { kind: StreamKind::AdminTls, client: "c1".into() }
    }

    /// Une Station reliée à un relais simulé qui lui dit son adresse.
    async fn linked() -> (crate::rights_tests::Station, FakeRelay) {
        let relay = FakeRelay::start(|m| matches!(m, Wire::AdminStatus { .. }).then(|| Wire::Observed { ip: "90.2.2.2".parse().unwrap(), port: 41_000 })).await;
        let mut st = station();
        let empty = AppState::for_tests(st.dir.join("vide"), Box::new(crate::service::Simulated::default()));
        st.s = std::mem::replace(&mut st.s, empty).with_tls_fingerprint(FINGERPRINT);
        st.s.settings.lock().unwrap().relay.server = Some(relay.addr.to_string());
        crate::relay::supervise(st.s.clone(), axum::Router::new());
        for _ in 0..500 {
            if st.s.relay.agent().is_some_and(|a| a.direct_ready()) {
                return (st, relay);
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("relais simulé pas joint");
    }

    /// Une demande signée, avec les adresses d'une vraie app : en IPv4 celle que le relais lui voit, et une en
    /// IPv6. La première suffit quand la machine de l'essai n'a pas d'IPv6.
    async fn ask(s: &AppState, path: Path, headers: &HeaderMap, key: &DeviceKey) -> (StatusCode, Value) {
        let ip = next_ip(Path::Tunnel);
        let seen = format!("{}:40000", std::net::Ipv4Addr::from(ip));
        ask_from(s, path, ip, headers, key, &[&seen, V6]).await
    }

    /// `ip` : celle que le relais voit à l'app ; `addresses` : celles qu'elle donne.
    async fn ask_from(s: &AppState, path: Path, ip: [u8; 4], headers: &HeaderMap, key: &DeviceKey, addresses: &[&str]) -> (StatusCode, Value) {
        let public = json!({ "key": base64::Engine::encode(&base64::engine::general_purpose::STANDARD, key.public()) }).to_string();
        let (_, given) = call(s, Path::Tunnel, &Method::POST, "/api/device/challenge", headers, &public).await;
        let body = json!({ "v": 1, "addresses": addresses }).to_string();
        let mut h = headers.clone();
        if let Some(challenge) = given["challenge"].as_str() {
            let c = Call { context: CONTEXT, station: FINGERPRINT, challenge, number: 1, method: "POST", path: "/api/stream/direct", body: body.as_bytes() };
            h.insert(PROOF_HEADER, key.call_proof(&c).parse().unwrap());
            h.insert(CHALLENGE_HEADER, format!("{challenge}.1").parse().unwrap());
        }
        call_from(s, path, ip, &Method::POST, "/api/stream/direct", &h, &body).await
    }

    const V6: &str = "[2a01:e0a:77::1234]:40000";

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn eteinte_d_office_et_seulement_pour_la_session_en_cours() {
        let (st, _relay) = linked().await;
        let s = &st.s;
        let key = DeviceKey::from_seed(&DeviceKey::new_seed()).unwrap();
        // Ajouté par une invitation : il y a droit comme un autre (choix du 29/12).
        let added = basic("invited");
        let open = |path| ask(s, path, &added, &key);
        let offered = || async { call(s, Path::Tunnel, &Method::GET, "/api/stream/info", &added, "").await.1["direct"].clone() };
        let begin = || {
            s.activity.begin(Some(device("id-invited", "invited")), "invited", None, None);
            s.relay.grant_device(&via(), "id-invited", "invited");
        };
        begin();
        assert_eq!(offered().await, json!({ "allowed": false, "reason": "off" }));
        assert_eq!(open(Path::Tunnel).await.1["code"], "direct_off");
        assert!(set(s, true).unwrap());
        assert_eq!(offered().await, json!({ "allowed": true, "reason": null }));
        // Par le tunnel de l'app seulement, avec son compte et sa clé.
        assert_eq!(open(Path::Page).await.0, StatusCode::FORBIDDEN);
        assert_eq!(open(Path::Lan).await.0, StatusCode::FORBIDDEN);
        assert_eq!(ask(s, Path::Tunnel, &HeaderMap::new(), &key).await.0, StatusCode::UNAUTHORIZED);
        assert_eq!(call(s, Path::Tunnel, &Method::POST, "/api/stream/direct", &added, "{}").await.1["code"], "challenge");
        // Un autre appareil par le même client du relais, un invité, l'ami d'un prêt.
        assert_eq!(ask(s, Path::Tunnel, &basic("added"), &key).await.1["code"], "not_authorized");
        s.relay.revoke_device("id-invited");
        s.relay.grant_guest(&via(), "invite");
        assert_eq!(open(Path::Tunnel).await.1["code"], "not_authorized");
        // Une fin demandée : plus de nouveau chemin.
        begin();
        s.activity.request_end();
        assert_eq!(open(Path::Tunnel).await.1["code"], "not_authorized");
        s.activity.drop_live(Msg::new("events.noSignal"));
        begin();
        let (status, offer) = open(Path::Tunnel).await;
        assert_eq!(status, StatusCode::OK, "{offer}");
        assert_eq!(offer["addresses"][0], "90.2.2.2:41000");
        assert_eq!((offer["id"].as_str().unwrap().len(), offer["secret"].as_str().unwrap().len()), (16, 64));
        assert_eq!(open(Path::Tunnel).await.0, StatusCode::TOO_MANY_REQUESTS, "une recherche toutes les 30 secondes");
        // Rien d'une adresse dans le fil.
        let feed = serde_json::to_string(&call(s, Path::Lan, &Method::GET, "/api/events", &crate::rights_tests::admin_cookie(s), "").await.1).unwrap();
        assert!(!feed.contains("90.2.2.2") && !feed.contains(":40000") && !feed.contains("2a01:"));
    }

    #[test]
    fn une_console_suffit() {
        let st = station();
        let r = &st.s.relay;
        r.grant_console(&via(), "added");
        assert!(r.may_go_direct("c1", None, Some("added")));
        assert!(!r.may_go_direct("c1", None, Some("legacy")) && !r.may_go_direct("c2", None, Some("added")));
        r.revoke_consoles_of(|h| h == "added");
        assert!(!r.may_go_direct("c1", None, Some("added")));
    }

    /// Un client en direct garde son chemin quand le relais manque ; l'accord retiré,
    /// un prêt ou un simple spectateur le coupent toujours.
    #[test]
    fn ce_qui_retire_le_direct() {
        assert_eq!(why_not(false, true, false, true), None);
        assert_eq!(why_not(false, true, false, false), Some("relay"));
        for reachable in [true, false] {
            assert_eq!(why_not(false, false, false, reachable), Some("off"));
            assert_eq!(why_not(false, true, true, reachable), Some("lent"));
            assert_eq!(why_not(true, true, false, reachable), Some("guest"));
        }
    }

    /// Seuls la session d'un appareil et une console prennent le direct, et le
    /// gardent ouvert ; à côté d'eux, chacun garde son chemin.
    #[tokio::test]
    async fn qui_prend_le_direct_et_qui_le_garde() {
        let st = station();
        let r = &st.s.relay;
        let held = || r.holds_direct("c1");
        // Un invité qui joue, un autre qui regarde, l'emprunteur d'un prêt.
        for guest in ["invite", "regarde", "pret-1"] {
            r.grant_guest(&via(), guest);
            assert!(r.authorized("c1") && !held() && !r.flow_may_go_direct("c1", 1), "{guest}");
        }
        // Un écran en plus, un envoi entre appareils.
        r.grant_near(&via(), "kn-near-1", "added");
        assert!(!held() && !r.flow_may_go_direct("c1", 2));
        assert!(!r.may_go_direct("c1", Some(("added", "id-added")), None));
        // La session de l'appareil : elle, et ses flux seulement.
        r.note_session(&via(), "id-added", "added", "iPad");
        assert!(held() && r.flow_may_go_direct("c1", 3));
        assert!(!r.flow_may_go_direct("c1", 2), "l'écran en plus garde son chemin");
        // Elle finit : les autres places ne gardent pas le canal ouvert.
        r.revoke_device("id-added");
        assert!(r.authorized("c1") && !held());
        // Une console seule, puis plus rien.
        r.grant_console(&via(), "added");
        assert!(held());
        r.revoke_consoles_of(|h| h == "added");
        assert!(r.authorized("c1") && !held());
    }

    /// Le relais ne répond plus : l'autorisation s'arrête avec le jeton.
    #[tokio::test]
    async fn sans_relais_l_autorisation_finit_avec_le_jeton() {
        let st = station();
        let r = &st.s.relay;
        let live = Some(("added", "id-added"));
        let both = || {
            r.grant_device(&via(), "id-added", "added");
            r.grant_console(&via(), "added");
            (r.may_go_direct("c1", live, None), r.console_authorized("c1"))
        };
        // Un compte de la Station n'a pas de jeton.
        r.dated("c1", None);
        assert_eq!(both(), (true, true));
        r.keep_to_tokens(Duration::from_secs(60), &[]);
        assert!(r.may_go_direct("c1", live, None));
        // Une courte coupure, sans direct : un jeton déjà fini ne coupe rien.
        r.dated("c1", Some(0));
        r.keep_to_tokens(Duration::from_secs(5), &["c2".into()]);
        assert_eq!(both(), (true, true));
        r.dated("c1", Some(1));
        r.keep_to_tokens(Duration::ZERO, &["c1".into()]);
        assert!(r.may_go_direct("c1", live, None), "il vaut encore une seconde");
        tokio::time::sleep(Duration::from_millis(1100)).await;
        assert!(!r.may_go_direct("c1", live, None) && !r.console_authorized("c1"));
        // Sans direct, une longue absence finit de même.
        both();
        r.dated("c1", Some(0));
        r.keep_to_tokens(Duration::from_secs(25), &[]);
        assert!(!r.authorized("c1"));
    }

    /// Une partie sur une console et une session par le même client du relais :
    /// chacune a son autorisation, et en couper une laisse l'autre.
    #[tokio::test]
    async fn une_partie_et_une_session_se_coupent_a_part() {
        let st = station();
        let s = &st.s;
        let live = Some(("trusted", "id-trusted"));
        let both = || {
            s.relay.grant_device(&via(), "id-trusted", "trusted");
            s.relay.grant_console(&via(), "trusted");
        };
        let may = || (s.relay.may_go_direct("c1", live, None), s.relay.may_go_direct("c1", None, Some("trusted")));
        both();
        assert_eq!(may(), (true, true));
        s.relay.revoke_device("id-trusted");
        assert_eq!(may(), (false, true), "la partie continue");
        both();
        s.relay.revoke_consoles_of(|h| h == "trusted");
        assert_eq!(may(), (true, false), "la session continue");
        // Un prêt : la partie reste, mais plus rien n'ouvre de canal.
        both();
        cut::access(s, &Who::Everyone, Why::Lent).await;
        assert_eq!(may(), (false, true));
        assert!(s.relay.console_authorized("c1"));
        // L'appareil retiré : les deux.
        both();
        cut::access(s, &Who::Account("trusted".into()), Why::Removed).await;
        assert_eq!(may(), (false, false));
    }

    /// Un appareil d'invitation ne joint aucune console, par aucun chemin, et
    /// son accès tombe à l'échéance.
    #[tokio::test]
    async fn un_appareil_d_invitation() {
        let st = station();
        let s = &st.s;
        for path in [Path::Lan, Path::Tunnel] {
            assert_eq!(call(s, path, &Method::POST, "/api/consoles/beat", &basic("invited"), "{}").await.0, StatusCode::FORBIDDEN);
        }
        assert!(!s.relay.console_authorized("c1"));
        s.activity.begin(Some(device("id-invited", "invited")), "invited", None, None);
        s.relay.grant_device(&via(), "id-invited", "invited");
        let live = Some(("invited", "id-invited"));
        assert!(s.relay.may_go_direct("c1", live, None));
        crate::api::revoke_device(s, "id-invited").await.ok().unwrap();
        assert!(!s.relay.may_go_direct("c1", live, None) && !s.relay.authorized("c1"));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn une_adresse_qui_n_est_pas_la_sienne_ne_sert_a_rien() {
        let (st, _relay) = linked().await;
        let s = &st.s;
        set(s, true).unwrap();
        s.activity.begin(Some(device("id-added", "added")), "added", None, None);
        s.relay.grant_device(&via(), "id-added", "added");
        let key = DeviceKey::from_seed(&DeviceKey::new_seed()).unwrap();
        // Privées, d'ici, déguisées, et celle d'un tiers que le relais ne voit pas à l'app.
        let list = ["192.168.1.1:40000", "127.0.0.1:40000", "[::ffff:10.0.0.1]:40000", "[fe80::1]:40000", "5.6.7.8:40000"];
        assert_eq!(ask_from(s, Path::Tunnel, next_ip(Path::Tunnel), &basic("added"), &key, &list).await.0, StatusCode::CONFLICT);
    }

    /// Par le canal direct, rien d'autre que le signe de vie de la session et la fin.
    #[tokio::test]
    async fn presque_rien_par_ce_canal() {
        let st = station();
        for route in crate::routes::ROUTES {
            let path = crate::routes::tests::sample(route.path);
            let req = axum::http::Request::builder().method(&route.method).uri(&path).body(axum::body::Body::empty()).unwrap();
            let open = path == "/api/stream/heartbeat" || (path == "/api/stream/direct" && route.method == Method::DELETE);
            assert_eq!(gate(&st.s, &req).is_ok(), open, "{} {path}", route.method);
        }
    }

    /// Depuis Link : un appareil de confiance, et seulement l'accès allumé.
    #[tokio::test]
    async fn regle_depuis_un_appareil_de_confiance() {
        let st = station();
        let put = |who: &'static str, on: bool| {
            let s = st.s.clone();
            async move { call(&s, Path::Tunnel, &Method::PUT, "/api/computer/away", &basic(who), &json!({ "direct": on }).to_string()).await }
        };
        assert_eq!(put("added", true).await.1["code"], "not_trusted");
        let (status, v) = put("trusted", true).await;
        assert_eq!((status, &v["away"]["direct"]), (StatusCode::OK, &json!(true)));
        assert!(st.s.settings.lock().unwrap().relay.direct);
        // Un autre relais : l'accord ne le suit pas.
        let (status, _) = call(&st.s, Path::Lan, &Method::PUT, "/api/relay", &crate::rights_tests::admin_cookie(&st.s), r#"{"server":"relais.exemple.org"}"#).await;
        assert_eq!(status, StatusCode::OK);
        assert!(!st.s.settings.lock().unwrap().relay.direct);
        assert_eq!(put("trusted", false).await.1["away"]["direct"], false);
        st.s.settings.lock().unwrap().relay.remote_access = false;
        assert_eq!(call(&st.s, Path::Lan, &Method::PUT, "/api/computer/away", &basic("trusted"), r#"{"direct":true}"#).await.1["code"], "away_off");
    }

    /// Un droit change au relais : un jeton d'avant ne vaut plus, à l'heure du relais.
    #[tokio::test]
    async fn un_jeton_neuf_apres_un_changement() {
        let st = station();
        let s = st.s.clone();
        let signer = crate::accounts::attach_for_tests(&s);
        let key = DeviceKey::from_seed(&DeviceKey::new_seed()).unwrap();
        let token = proven(crate::accounts::token_headers(&s, &signer, "acc_lea", "dev1", &[Right::Session]), &key);
        let now = i64::try_from(crate::display::now_secs()).unwrap();
        assert!(crate::accounts::fresh(&s, &token));
        crate::accounts::access_changed(&s, Some("acc_autre"), now + 5);
        assert!(crate::accounts::fresh(&s, &token), "un autre compte");
        crate::accounts::access_changed(&s, Some("acc_lea"), now - 60);
        assert!(crate::accounts::fresh(&s, &token), "délivré depuis");
        crate::accounts::access_changed(&s, Some("acc_lea"), now + 5);
        assert!(!crate::accounts::fresh(&s, &token));
        assert!(crate::accounts::token_left(&s, &token).is_some_and(|left| left > 0));
        assert_eq!(crate::accounts::token_left(&s, &basic("added")), None);
        cut::access(&s, &Who::KyberNow, Why::Off).await;
    }
}
