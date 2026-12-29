//! La connexion directe hors de chez soi, côté Admin
//! (docs/connexion-directe.md) : qui y a droit, et quand elle se ferme. Le
//! tunnel fait le reste ([`kybernow_tunnel::direct`]).
//!
//! - réglage `[relay] direct`, éteint d'office ;
//! - seulement un appareil que la Station laisse déjà joindre Kyber (ou ses
//!   consoles) par le relais ; jamais un invité, l'ami d'un prêt, ni un navigateur ;
//! - aucune adresse n'est écrite nulle part.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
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

/// `direct` de `GET /api/stream/info` : `guest` pour qui ne fait que
/// regarder ; `relay` : le relais ne nous dit pas notre adresse (d'avant, ou
/// joint en TCP).
pub fn info(s: &AppState, watcher: bool) -> Value {
    let reason = if watcher {
        Some("guest")
    } else if !allowed_here(s) {
        Some("off")
    } else if !s.relay.agent().is_some_and(|a| a.direct_ready()) {
        Some("relay")
    } else {
        None
    };
    json!({ "allowed": reason.is_none(), "reason": reason })
}

/// `POST /api/stream/direct` : l'app donne ses adresses, la Station répond
/// avec les siennes et un secret pour cette recherche.
pub async fn open(State(s): State<AppState>, headers: HeaderMap, via: Option<axum::Extension<Via>>, Json(ask): Json<Ask>) -> Response {
    // Le compte, et pour un compte KyberNow un jeton délivré depuis le dernier changement de droits.
    let user = match crate::api::stream_user(&s, &headers) {
        Ok(user) => user,
        Err(e) => return e.into_response(),
    };
    let Some(via) = via.map(|v| v.0).filter(|v| v.kind == StreamKind::AdminTls) else {
        return refuse(StatusCode::FORBIDDEN, "relay_forbidden", "relay.forbidden");
    };
    if !allowed_here(&s) {
        return refuse(StatusCode::FORBIDDEN, "direct_off", "relay.directOff");
    }
    if !s.relay.may_go_direct(&via.client) || !crate::accounts::fresh(&s, &headers) {
        return refuse(StatusCode::FORBIDDEN, "not_authorized", "relay.forbidden");
    }
    let Some(agent) = s.relay.agent() else { return refuse(StatusCode::CONFLICT, "relay", "relay.directRelay") };
    match agent.direct_offer(&via.client, &ask) {
        Ok(offer) => {
            tracing::info!("connexion directe : {user} la demande");
            // Retiré pendant ces quelques lignes : l'offre ne vaut plus.
            if !allowed_here(&s) || !s.relay.may_go_direct(&via.client) {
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
    if !on && let Some(agent) = s.relay.agent() {
        agent.direct_close_all();
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use std::time::Duration;

    use axum::http::Method;
    use kybernow_tunnel::access::Right;
    use kybernow_tunnel::msg::Msg as Wire;
    use kybernow_tunnel::testing::FakeRelay;

    use super::*;
    use crate::rights_tests::{Path, basic, call, station};

    const ASK: &str = r#"{"v":1,"addresses":["82.64.1.2:40000"]}"#;

    fn via() -> Via {
        Via { kind: StreamKind::AdminTls, client: "c1".into() }
    }

    /// Une Station reliée à un relais simulé qui lui dit son adresse.
    async fn linked() -> (crate::rights_tests::Station, FakeRelay) {
        let relay = FakeRelay::start(|m| matches!(m, Wire::AdminStatus { .. }).then(|| Wire::Observed { ip: "90.2.2.2".parse().unwrap(), port: 41_000 })).await;
        let mut st = station();
        let empty = AppState::for_tests(st.dir.join("vide"), Box::new(crate::service::Simulated::default()));
        st.s = std::mem::replace(&mut st.s, empty).with_tls_fingerprint(&format!("sha256:{}", ["ab"; 32].join(":")));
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

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn eteinte_d_office_et_jamais_pour_un_invite() {
        let (st, _relay) = linked().await;
        let s = &st.s;
        let added = basic("added");
        let open = |path| call(s, path, &Method::POST, "/api/stream/direct", &added, ASK);
        let info = || async { call(s, Path::Tunnel, &Method::GET, "/api/stream/info", &added, "").await.1["direct"].clone() };
        // Éteinte au départ, même pour un appareil en session.
        s.relay.grant_device(&via(), "id-added");
        assert_eq!(info().await, json!({ "allowed": false, "reason": "off" }));
        assert_eq!(open(Path::Tunnel).await.1["code"], "direct_off");
        assert!(set(s, true).unwrap());
        assert_eq!(info().await, json!({ "allowed": true, "reason": null }));
        // Par le tunnel de l'app seulement, avec son compte.
        assert_eq!(open(Path::Page).await.0, StatusCode::FORBIDDEN);
        assert_eq!(open(Path::Lan).await.0, StatusCode::FORBIDDEN);
        assert_eq!(call(s, Path::Tunnel, &Method::POST, "/api/stream/direct", &HeaderMap::new(), ASK).await.0, StatusCode::UNAUTHORIZED);
        // Un invité de partage, l'ami d'un prêt : jamais, même s'ils tiennent un compte.
        s.relay.grant_guest(&via(), "invite");
        assert_eq!(open(Path::Tunnel).await.1["code"], "not_authorized");
        s.relay.revoke_guest("invite");
        assert_eq!(open(Path::Tunnel).await.1["code"], "not_authorized", "sans session");
        // En session, ou sur une console.
        s.relay.grant_device(&via(), "id-added");
        let (status, offer) = open(Path::Tunnel).await;
        assert_eq!(status, StatusCode::OK, "{offer}");
        assert_eq!(offer["addresses"][0], "90.2.2.2:41000");
        assert_eq!((offer["id"].as_str().unwrap().len(), offer["secret"].as_str().unwrap().len()), (16, 64));
        assert_eq!(open(Path::Tunnel).await.0, StatusCode::TOO_MANY_REQUESTS, "pas deux à la suite");
        s.relay.revoke_device("id-added");
        s.relay.grant_console(&via(), "added");
        assert!(s.relay.may_go_direct("c1"));
        s.relay.revoke_consoles_of(|h| h == "added");
        assert!(!s.relay.may_go_direct("c1"));
        // L'accès hors de chez vous coupé : elle aussi.
        s.settings.lock().unwrap().relay.remote_access = false;
        assert_eq!(super::info(s, false)["reason"], "off");
        // Rien d'une adresse dans le fil.
        let feed = serde_json::to_string(&call(s, Path::Lan, &Method::GET, "/api/events", &crate::rights_tests::admin_cookie(s), "").await.1).unwrap();
        assert!(!feed.contains("90.2.2.2") && !feed.contains("82.64.1.2"));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn une_adresse_privee_ne_sert_a_rien() {
        let (st, _relay) = linked().await;
        set(&st.s, true).unwrap();
        st.s.relay.grant_device(&via(), "id-added");
        let ask = r#"{"v":1,"addresses":["192.168.1.1:40000","127.0.0.1:40000","[::ffff:10.0.0.1]:40000","[fe80::1]:40000"]}"#;
        assert_eq!(call(&st.s, Path::Tunnel, &Method::POST, "/api/stream/direct", &basic("added"), ask).await.0, StatusCode::CONFLICT);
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
        assert_eq!(put("trusted", false).await.1["away"]["direct"], false);
        st.s.settings.lock().unwrap().relay.remote_access = false;
        assert_eq!(call(&st.s, Path::Lan, &Method::PUT, "/api/computer/away", &basic("trusted"), r#"{"direct":true}"#).await.1["code"], "away_off");
    }

    /// Un droit change au relais : il faut un jeton délivré depuis.
    #[tokio::test]
    async fn un_jeton_neuf_apres_un_changement() {
        let st = station();
        let s = st.s.clone();
        let signer = crate::accounts::attach_for_tests(&s);
        let old = crate::accounts::token_headers(&s, &signer, "acc_lea", "dev1", &[Right::Session]);
        assert!(crate::accounts::fresh(&s, &old));
        crate::accounts::access_changed(&s, Some("acc_autre"));
        assert!(crate::accounts::fresh(&s, &old), "un autre compte");
        crate::accounts::access_changed(&s, Some("acc_lea"));
        assert!(!crate::accounts::fresh(&s, &old));
        tokio::time::sleep(Duration::from_millis(1100)).await;
        let new = crate::accounts::token_headers(&s, &signer, "acc_lea", "dev1", &[Right::Session]);
        assert!(crate::accounts::fresh(&s, &new));
        assert!(!crate::accounts::fresh(&s, &old), "l'ancien ne revient pas");
    }
}
