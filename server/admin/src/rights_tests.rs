//! Essais des droits (docs/droits.md) : la table rôle × route × chemin, par les
//! vrais routeurs (réseau local et relais), la migration, le retrait.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicU32, Ordering};

use axum::body::Body;
use axum::extract::{ConnectInfo, Request};
use axum::http::{HeaderMap, Method, StatusCode, header};
use base64::Engine;
use kybernow_tunnel::StreamKind;
use kybernow_tunnel::access::{Right, Signer};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::AppState;
use crate::activity::DeviceInfo;
use crate::relay::Via;
use crate::rights::{self, Role};
use crate::routes::{Need, ROUTES, Route};

const PASSWORD: &str = "mot-de-passe-long";

struct Station {
    s: AppState,
    dir: std::path::PathBuf,
}

impl Drop for Station {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn empty_station() -> Station {
    let dir = std::env::temp_dir().join(format!("kn-droits-{}-{}", std::process::id(), rand::random::<u64>()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("kyber_config.toml"), "").unwrap();
    let s = AppState::for_tests(dir.clone(), Box::new(crate::service::Simulated::default()));
    s.kyber.set_jwt_secret("cle-de-test").unwrap();
    // Jamais les vraies vidéos de la machine qui fait les essais.
    s.settings.lock().unwrap().recording.folder = Some(dir.join("videos"));
    s.settings.lock().unwrap().relay.remote_access = true;
    Station { s, dir }
}

fn info(id: &str, name: &str) -> DeviceInfo {
    DeviceInfo { id: id.into(), name: name.into(), kind: Some("tablet".into()), os: None, app: None }
}

/// Un compte Kyber par rôle, chacun celui d'un appareil.
fn station() -> Station {
    let st = empty_station();
    rights::at_start(&st.s);
    for role in [Role::Invited, Role::Added, Role::Legacy, Role::Trusted] {
        let name = role.as_str();
        st.s.kyber.upsert_user(name, PASSWORD).unwrap();
        st.s.activity.paired(&info(&format!("id-{name}"), name), name);
        st.s.rights.put(&st.s, name, role, name, Some(&format!("id-{name}")), "test").unwrap();
    }
    st
}

fn basic(user: &str) -> HeaderMap {
    let mut h = HeaderMap::new();
    let token = base64::engine::general_purpose::STANDARD.encode(format!("{user}:{PASSWORD}"));
    h.insert(header::AUTHORIZATION, format!("Basic {token}").parse().unwrap());
    h
}

fn admin_cookie(s: &AppState) -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert(header::COOKIE, format!("{}={}", crate::auth::COOKIE, s.auth.open_session()).parse().unwrap());
    h
}

/// Par où la requête arrive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Path {
    Lan,
    /// L'app, par le tunnel du relais.
    Tunnel,
    /// Une page servie par le relais.
    Page,
}

static NEXT_IP: AtomicU32 = AtomicU32::new(1);

async fn call(s: &AppState, path: Path, method: &Method, uri: &str, headers: &HeaderMap, body: &str) -> (StatusCode, Value) {
    // Une adresse par requête : le blocage après cinq refus a ses propres essais.
    let n = NEXT_IP.fetch_add(1, Ordering::SeqCst).to_be_bytes();
    let ip = match path {
        Path::Lan => [10, n[1], n[2], n[3]],
        _ => [82, n[1], n[2], n[3]],
    };
    let mut req = Request::builder().method(method).uri(uri).header("x-kyber-admin", "1").header(header::CONTENT_TYPE, "application/json").body(Body::from(body.to_string())).unwrap();
    req.headers_mut().extend(headers.clone());
    req.extensions_mut().insert(ConnectInfo(SocketAddr::from((ip, 50000))));
    let router = match path {
        Path::Lan => axum::Router::new().merge(crate::api::router(s.clone())).fallback(crate::web).with_state(s.clone()),
        _ => {
            let kind = if path == Path::Tunnel { StreamKind::AdminTls } else { StreamKind::AdminHttp };
            req.extensions_mut().insert(Via { kind, client: "c1".into() });
            crate::relay::router(s.clone())
        }
    };
    let res = router.oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 22).await.unwrap_or_default();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

/// Qui appelle, dans la table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Who {
    Nobody,
    Invited,
    Added,
    Legacy,
    Trusted,
    /// Compte KyberNow : le bureau seulement.
    AccountSession,
    /// Compte KyberNow qui administre, sans décision d'Admin sur cet appareil.
    AccountAdmin,
    /// Le même, que l'administrateur a fait de confiance.
    AccountTrusted,
    /// Le même, à qui l'administrateur a retiré le droit.
    AccountRemoved,
    /// De confiance dans Admin, mais son compte n'administre plus chez le relais.
    AccountTrustedNoRight,
    /// L'ami d'un prêt, avec son secret.
    Borrower,
}

const WHO: [Who; 11] = [
    Who::Nobody,
    Who::Invited,
    Who::Added,
    Who::Legacy,
    Who::Trusted,
    Who::AccountSession,
    Who::AccountAdmin,
    Who::AccountTrusted,
    Who::AccountRemoved,
    Who::AccountTrustedNoRight,
    Who::Borrower,
];

fn credentials(s: &AppState, k: &Signer, who: Who) -> HeaderMap {
    let account = |device: &str, rights: &[Right]| crate::accounts::token_headers(s, k, "acc_lea", device, rights);
    let full = [Right::Session, Right::Admin];
    match who {
        Who::Nobody => HeaderMap::new(),
        Who::Invited => basic("invited"),
        Who::Added => basic("added"),
        Who::Legacy => basic("legacy"),
        Who::Trusted => basic("trusted"),
        Who::AccountSession => account("dev-session", &[Right::Session]),
        Who::AccountAdmin => account("dev-admin", &full),
        Who::AccountTrusted => account("dev-trusted", &full),
        Who::AccountRemoved => account("dev-removed", &full),
        Who::AccountTrustedNoRight => account("dev-norights", &[Right::Session]),
        Who::Borrower => {
            let mut h = HeaderMap::new();
            if let Some(loan) = s.lend.loan() {
                h.insert("x-kybernow-lend", loan.secret().parse().unwrap());
            }
            h
        }
    }
}

/// La Station rattachée, avec une décision d'Admin par appareil de compte.
fn station_with_accounts() -> (Station, Signer) {
    let st = station();
    let k = crate::accounts::attach_for_tests(&st.s);
    for (device, role) in [("dev-trusted", Role::Trusted), ("dev-removed", Role::Added), ("dev-norights", Role::Trusted)] {
        // Vu une fois avec tous ses droits, puis décidé dans Admin.
        let h = crate::accounts::token_headers(&st.s, &k, "acc_lea", device, &[Right::Session, Right::Admin]);
        crate::rights::caller(&st.s, &h).unwrap();
        let id = format!("a-{}", crate::accounts::entry_id("acc_lea", device));
        rights::set_role(&st.s, &id, role, None).unwrap();
    }
    (st, k)
}

/// Le contrat (docs/droits.md), écrit sans regarder le code : qui passe ?
fn allowed(who: Who, need: Need, path: Path) -> bool {
    use Who::*;
    match need {
        Need::Settings => matches!(who, Trusted | AccountTrusted) && path != Path::Page,
        Need::Station => match who {
            // Un compte Kyber ne redémarre pas la Station par le relais.
            Trusted | Legacy => path == Path::Lan,
            AccountTrusted | AccountAdmin => true,
            _ => false,
        },
        Need::Lend => matches!(who, Trusted | Legacy | AccountTrusted | AccountAdmin),
        Need::Connect => !matches!(who, Nobody | Borrower),
        Need::Admin | Need::Local | Need::Installer => false,
        Need::Open => true,
    }
}

fn refused(status: StatusCode) -> bool {
    status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN
}

async fn check(s: &AppState, k: &Signer, who: Who, route: &Route, path: Path, need: Need) {
    let uri = crate::routes::tests::sample(route.path);
    let (status, v) = call(s, path, &route.method, &uri, &credentials(s, k, who), "{}").await;
    let line = format!("{who:?} {path:?} {} {} : {status} {v}", route.method, route.path);
    if allowed(who, need, path) {
        assert!(!refused(status), "devait passer : {line}");
    } else {
        assert!(!status.is_success(), "ne devait pas passer : {line}");
        assert!(refused(status), "un refus de droit, pas une autre erreur : {line}");
    }
}

/// La table : chaque rôle, chaque route qui dépend du rôle, chaque chemin.
async fn matrix(path: Path, needs: &[Need]) {
    let (st, k) = station_with_accounts();
    let mut checked = 0;
    for route in ROUTES.iter().filter(|r| needs.contains(&r.need)) {
        for who in WHO.into_iter().filter(|w| *w != Who::Borrower) {
            check(&st.s, &k, who, route, path, route.need).await;
            checked += 1;
        }
    }
    assert!(checked >= 20, "{checked}");
}

#[tokio::test]
async fn reglages_sur_le_reseau() {
    matrix(Path::Lan, &[Need::Settings]).await;
}

#[tokio::test]
async fn reglages_par_le_relais() {
    matrix(Path::Tunnel, &[Need::Settings]).await;
}

#[tokio::test]
async fn reglages_par_une_page_du_relais() {
    matrix(Path::Page, &[Need::Settings]).await;
}

#[tokio::test]
async fn redemarrer_mettre_a_jour_preter_sur_le_reseau() {
    matrix(Path::Lan, &[Need::Station, Need::Lend]).await;
}

#[tokio::test]
async fn redemarrer_mettre_a_jour_preter_par_le_relais() {
    matrix(Path::Tunnel, &[Need::Station, Need::Lend]).await;
}

/// Ni les routes d'Admin ni celles de l'ordinateur ne s'ouvrent à un appareil,
/// quel que soit son rôle ; par le relais non plus.
#[tokio::test]
async fn admin_et_l_ordinateur_restent_fermes_aux_appareils() {
    let (st, k) = station_with_accounts();
    for route in ROUTES.iter().filter(|r| matches!(r.need, Need::Admin | Need::Local | Need::Installer)) {
        for who in [Who::Trusted, Who::AccountTrusted] {
            for path in [Path::Lan, Path::Tunnel] {
                let uri = crate::routes::tests::sample(route.path);
                let (status, v) = call(&st.s, path, &route.method, &uri, &credentials(&st.s, &k, who), "{}").await;
                assert!(status.is_client_error(), "{who:?} {path:?} {} {} : {status} {v}", route.method, route.path);
            }
        }
    }
}

/// Se connecter reste ouvert à tous les rôles : la carte de l'ordinateur, sans
/// compte rien.
#[tokio::test]
async fn se_connecter_reste_ouvert() {
    let (st, k) = station_with_accounts();
    let info = ROUTES.iter().find(|r| r.path == "/api/stream/info").unwrap();
    for who in WHO.into_iter().filter(|w| *w != Who::Borrower) {
        for path in [Path::Lan, Path::Tunnel] {
            check(&st.s, &k, who, info, path, Need::Connect).await;
        }
    }
}

fn lend_to(s: &AppState, name: &str) {
    let who = crate::lend::Who::new(name, "ipad", "ios", false, crate::lend::Kind::Code, None);
    s.lend.begin(who, None, crate::lend::Steam::default(), None).unwrap();
}

/// Pendant un prêt : rien à l'emprunteur, aucun changement depuis un appareil,
/// et l'appareil de confiance lit encore.
#[tokio::test]
async fn pendant_un_pret() {
    let (st, k) = station_with_accounts();
    lend_to(&st.s, "Max");
    for route in ROUTES.iter().filter(|r| matches!(r.need, Need::Settings | Need::Station | Need::Lend)) {
        for path in [Path::Lan, Path::Tunnel] {
            check(&st.s, &k, Who::Borrower, route, path, route.need).await;
        }
        if route.need == Need::Settings {
            let uri = crate::routes::tests::sample(route.path);
            let (status, v) = call(&st.s, Path::Lan, &route.method, &uri, &basic("trusted"), "{}").await;
            if route.method == Method::GET {
                assert!(!refused(status) && v["code"] != "lent", "{uri} : {status} {v}");
            } else {
                assert_eq!((status, v["code"].as_str()), (StatusCode::CONFLICT, Some("lent")), "{} {uri}", route.method);
            }
        }
    }
    let (_, v) = call(&st.s, Path::Lan, &Method::GET, "/api/stream/info", &basic("trusted"), "").await;
    assert_eq!((v["access"]["settings"].as_bool(), v["access"]["locked"].as_str()), (Some(true), Some("lent")));
    // Admin, lui, règle toujours l'ordinateur.
    let (status, _) = call(&st.s, Path::Lan, &Method::PUT, "/api/computer/screen", &admin_cookie(&st.s), r#"{"hdr":"never"}"#).await;
    assert_eq!(status, StatusCode::OK);
}

/// Ce que l'app lit : `access` de la carte de l'ordinateur, par chemin.
#[tokio::test]
async fn l_app_sait_ce_qu_elle_peut_faire() {
    let (st, k) = station_with_accounts();
    let expected = [
        (Who::Invited, "invited", [false; 5], [false; 5]),
        (Who::Added, "added", [false; 5], [false; 5]),
        (Who::Legacy, "legacy", [false, true, true, true, false], [false, false, false, true, false]),
        (Who::Trusted, "trusted", [true; 5], [true, false, false, true, false]),
        (Who::AccountSession, "added", [false; 5], [false; 5]),
        (Who::AccountAdmin, "legacy", [false, true, true, true, false], [false, true, true, true, false]),
        (Who::AccountTrusted, "trusted", [true; 5], [true, true, true, true, false]),
        (Who::AccountRemoved, "added", [false; 5], [false; 5]),
    ];
    for (who, role, lan, relay) in expected {
        for (path, can) in [(Path::Lan, lan), (Path::Tunnel, relay)] {
            let (status, v) = call(&st.s, path, &Method::GET, "/api/stream/info", &credentials(&st.s, &k, who), "").await;
            assert_eq!(status, StatusCode::OK, "{who:?}");
            let a = &v["access"];
            let got = ["settings", "restart", "update", "lend", "trust"].map(|f| a[f].as_bool().unwrap());
            assert_eq!((a["role"].as_str().unwrap(), got), (role, can), "{who:?} {path:?}");
        }
    }
}

/// Une route sans droit défini est refusée, même à Admin.
#[tokio::test]
async fn une_route_hors_de_la_table_est_fermee() {
    let st = station();
    let app = axum::Router::new()
        .route("/api/oubliee", axum::routing::get(|| async { "ouverte" }))
        .layer(axum::middleware::from_fn_with_state(st.s.clone(), crate::auth::require_session))
        .with_state(st.s.clone());
    let mut req = Request::builder().uri("/api/oubliee").body(Body::empty()).unwrap();
    req.headers_mut().extend(admin_cookie(&st.s));
    assert_eq!(app.oneshot(req).await.unwrap().status(), StatusCode::FORBIDDEN);
    // Une route qu'une Station ne connaît pas (app plus récente) : 404, jamais la page d'Admin.
    let (status, v) = call(&st.s, Path::Lan, &Method::GET, "/api/computer/nouveau", &basic("trusted"), "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(v["error"].is_string());
    // Une méthode inconnue : 405.
    let (status, _) = call(&st.s, Path::Lan, &Method::PATCH, "/api/computer/screen", &basic("trusted"), "{}").await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
}

// --- Le rôle suit le compte ----------------------------------------------------------------

/// Un appareil ajouté annonce l'identifiant d'un appareil de confiance : son
/// compte ne change pas de rôle, et celui de l'autre non plus.
#[tokio::test]
async fn annoncer_l_identifiant_d_un_autre_ne_donne_rien() {
    let st = station();
    let body = r#"{"width":1920,"height":1080,"refresh":60,"virtual_display":false,"device":{"id":"id-trusted","name":"trusted"}}"#;
    let (status, v) = call(&st.s, Path::Lan, &Method::POST, "/api/stream/prepare", &basic("added"), body).await;
    assert_eq!(status, StatusCode::OK, "{v}");
    let (status, v) = call(&st.s, Path::Lan, &Method::GET, "/api/computer", &basic("added"), "").await;
    assert_eq!((status, v["code"].as_str()), (StatusCode::FORBIDDEN, Some("not_trusted")));
    let (status, _) = call(&st.s, Path::Lan, &Method::GET, "/api/computer", &basic("trusted"), "").await;
    assert_eq!(status, StatusCode::OK);
    // Et l'accès du vrai se retire toujours, même si la liste a changé de compte.
    assert!(crate::api::revoke_device(&st.s, "id-trusted").await.ok().unwrap());
    let users: Vec<String> = st.s.kyber.users().unwrap().into_iter().map(|u| u.username).collect();
    assert!(!users.contains(&"trusted".to_string()) && users.contains(&"added".to_string()));
}

/// Un compte supprimé puis recréé sous le même nom n'hérite de rien ; un
/// nouveau mot de passe donné par Admin, lui, garde le rôle.
#[tokio::test]
async fn un_compte_recree_n_herite_pas_du_role() {
    let st = station();
    let s = &st.s;
    let admin = admin_cookie(s);
    let body = json!({ "password": PASSWORD }).to_string();
    let (status, _) = call(s, Path::Lan, &Method::PUT, "/api/users/trusted", &admin, &json!({ "password": "un-autre-mot-de-passe" }).to_string()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(s.rights.role(s, "trusted"), Role::Trusted);
    assert_eq!(call(s, Path::Lan, &Method::DELETE, "/api/users/trusted", &admin, "").await.0, StatusCode::OK);
    assert_eq!(call(s, Path::Lan, &Method::PUT, "/api/users/trusted", &admin, &body).await.0, StatusCode::OK);
    assert_eq!(s.rights.role(s, "trusted"), Role::Added);
    // Changé hors de cette Admin (version d'avant, fichier modifié à la main) : le rôle tombe.
    s.kyber.upsert_user("legacy", "change-ailleurs-1").unwrap();
    assert_eq!(s.rights.role(s, "legacy"), Role::Added);
    // Un compte que le registre ne connaît pas : il se connecte, rien de plus.
    s.kyber.upsert_user("inconnu", PASSWORD).unwrap();
    assert_eq!(s.rights.role(s, "inconnu"), Role::Added);
}

// --- Retrait : effet immédiat ---------------------------------------------------------------

#[tokio::test]
async fn retirer_un_droit_vaut_a_la_requete_suivante() {
    let (st, k) = station_with_accounts();
    let s = &st.s;
    for (who, id) in [(Who::Trusted, rights::account_id("trusted")), (Who::AccountTrusted, format!("a-{}", crate::accounts::entry_id("acc_lea", "dev-trusted")))] {
        // Le même jeton, avant et après : son échéance ne compte pas.
        let h = credentials(s, &k, who);
        assert_eq!(call(s, Path::Tunnel, &Method::GET, "/api/computer", &h, "").await.0, StatusCode::OK, "{who:?}");
        let (status, _) = call(s, Path::Lan, &Method::PUT, &format!("/api/rights/{id}"), &admin_cookie(s), r#"{"role":"added"}"#).await;
        assert_eq!(status, StatusCode::OK);
        // Il se connecte toujours.
        assert_eq!(call(s, Path::Lan, &Method::GET, "/api/stream/info", &h, "").await.0, StatusCode::OK);
        // Redémarrer en dernier : le jeton d'un compte n'y sert qu'une fois.
        for (method, uri) in [(Method::GET, "/api/computer"), (Method::PUT, "/api/computer/screen"), (Method::GET, "/api/lend"), (Method::POST, "/api/stream/station/restart")] {
            let (status, v) = call(s, Path::Lan, &method, uri, &h, "{}").await;
            assert_eq!((status, v["code"].as_str()), (StatusCode::FORBIDDEN, Some("not_trusted")), "{who:?} {uri}");
        }
    }
    // Relu depuis le disque : le retrait tient.
    assert_eq!(rights::Rights::load(&st.dir).role(s, "trusted"), Role::Added);
}

#[tokio::test]
async fn retirer_un_appareil_coupe_sa_session() {
    let st = station();
    let s = &st.s;
    s.activity.begin(Some(info("id-added", "added")), "added", None, None);
    assert!(crate::api::revoke_device(s, "id-added").await.ok().unwrap());
    assert!(s.activity.live().unwrap().end_requested);
    assert_eq!(call(s, Path::Lan, &Method::POST, "/api/stream/heartbeat", &basic("added"), r#"{"device_id":"id-added"}"#).await.0, StatusCode::UNAUTHORIZED);
    // Refusé par Kyber jusqu'à ce qu'il ait relu ses comptes.
    assert!(s.rights.held("added"));
    assert_eq!(s.rights.accounts_of("id-added"), Vec::<String>::new());
}

/// Un faux kycontroller (TLS, certificat épinglé comme le vrai) qui note les
/// ordres de coupure qu'il reçoit : le compte, et le temps du refus.
async fn fake_kyber(st: &Station) -> tokio::sync::mpsc::UnboundedReceiver<(String, u64)> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let cert = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
    std::fs::write(st.s.kyber.tls_cert_path(), cert.cert.pem()).unwrap();
    let key = rustls::pki_types::PrivateKeyDer::Pkcs8(cert.key_pair.serialize_der().into());
    let config = rustls::ServerConfig::builder_with_provider(std::sync::Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert.cert.der().clone()], key)
        .unwrap();
    let acceptor = tokio_rustls::TlsAcceptor::from(std::sync::Arc::new(config));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    st.s.kyber.apply(&std::collections::BTreeMap::from([("network.port".to_string(), Some(json!(port)))])).unwrap();
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            let (acceptor, tx) = (acceptor.clone(), tx.clone());
            tokio::spawn(async move {
                let Ok(mut tls) = acceptor.accept(tcp).await else { return };
                let mut seen = Vec::new();
                let mut buf = [0u8; 4096];
                while let Ok(n) = tls.read(&mut buf).await {
                    if n == 0 {
                        return;
                    }
                    seen.extend_from_slice(&buf[..n]);
                    let text = String::from_utf8_lossy(&seen).into_owned();
                    let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
                    let Ok(body) = serde_json::from_str::<Value>(body) else { continue };
                    if head.starts_with("POST /kybernow/close ") {
                        let _ = tx.send((body["user"].as_str().unwrap().to_string(), body["ban_seconds"].as_u64().unwrap()));
                    }
                    let _ = tls.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 12\r\n\r\n{\"closed\":1}").await;
                    seen.clear();
                }
            });
        }
    });
    rx
}

/// Le retrait n'attend ni le signe de vie de l'app, ni un redémarrage de Kyber :
/// Kyber reçoit l'ordre de fermer la session de ce compte, et de le refuser.
#[tokio::test]
async fn le_retrait_ferme_la_session_dans_kyber() {
    let (st, k) = station_with_accounts();
    let mut closed = fake_kyber(&st).await;
    let s = &st.s;
    let mut next = async || tokio::time::timeout(std::time::Duration::from_secs(5), closed.recv()).await.expect("Kyber n'a rien reçu").unwrap();
    // Retiré de la liste des appareils.
    crate::api::revoke_device(s, "id-added").await.ok().unwrap();
    let (user, ban) = next().await;
    assert_eq!(user, "added");
    assert!(ban > crate::accounts::KYBER_TOKEN_LIFETIME as u64, "plus long que le dernier jeton donné");
    // Supprimé dans Utilisateurs.
    call(s, Path::Lan, &Method::DELETE, "/api/users/legacy", &admin_cookie(s), "").await;
    assert_eq!(next().await.0, "legacy");
    // Invitation échue ou supprimée.
    let (invited, _, invite) = redeem(s, "iphone").await;
    call(s, Path::Lan, &Method::DELETE, &format!("/api/invites/{invite}"), &admin_cookie(s), "").await;
    assert_eq!(next().await.0, invited);
    // Compte KyberNow bloqué pendant sa session.
    let h = credentials(s, &k, Who::AccountTrusted);
    let body = r#"{"width":1920,"height":1080,"refresh":60,"virtual_display":false,"device":{"id":"ipad-1","name":"iPad"}}"#;
    assert_eq!(call(s, Path::Tunnel, &Method::POST, "/api/stream/prepare", &h, body).await.0, StatusCode::OK);
    let entry = crate::accounts::entry_id("acc_lea", "dev-trusted");
    call(s, Path::Lan, &Method::POST, &format!("/api/account/access/{entry}/block"), &admin_cookie(s), r#"{"blocked":true}"#).await;
    assert_eq!(next().await.0, crate::accounts::kyber_user("acc_lea"));
}

/// Un compte bloqué dans Admin perd sa session, sa place et son prêt, et n'est
/// plus de confiance une fois débloqué.
#[tokio::test]
async fn bloquer_un_compte_coupe_tout() {
    let (st, k) = station_with_accounts();
    let s = &st.s;
    let h = credentials(s, &k, Who::AccountTrusted);
    let body = r#"{"width":1920,"height":1080,"refresh":60,"virtual_display":false,"device":{"id":"ipad-1","name":"iPad"}}"#;
    assert_eq!(call(s, Path::Tunnel, &Method::POST, "/api/stream/prepare", &h, body).await.0, StatusCode::OK);
    assert!(s.relay.authorized("c1"));
    let entry = crate::accounts::entry_id("acc_lea", "dev-trusted");
    // Un autre appareil du même compte bloqué : cette session reste.
    let other = crate::accounts::entry_id("acc_lea", "dev-removed");
    let admin = admin_cookie(s);
    call(s, Path::Lan, &Method::POST, &format!("/api/account/access/{other}/block"), &admin, r#"{"blocked":true}"#).await;
    assert!(!s.activity.live().unwrap().end_requested);
    call(s, Path::Lan, &Method::POST, &format!("/api/account/access/{entry}/block"), &admin, r#"{"blocked":true}"#).await;
    assert!(s.activity.live().unwrap().end_requested);
    assert!(!s.relay.authorized("c1"), "il ne joint plus Kyber par le relais");
    assert_eq!(call(s, Path::Tunnel, &Method::GET, "/api/computer", &h, "").await.1["code"], "blocked");
    call(s, Path::Lan, &Method::POST, &format!("/api/account/access/{entry}/block"), &admin, r#"{"blocked":false}"#).await;
    assert_eq!(call(s, Path::Tunnel, &Method::GET, "/api/computer", &h, "").await.1["code"], "not_trusted");
}

// --- Invitations -----------------------------------------------------------------------------

async fn redeem(s: &AppState, device: &str) -> (String, HeaderMap, String) {
    let admin = admin_cookie(s);
    let (status, created) = call(s, Path::Lan, &Method::POST, "/api/invites", &admin, r#"{"name":"App Review","days":7}"#).await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let body = json!({ "code": created["invite"]["code"], "password": created["password"], "device": { "id": device, "name": "iPhone invité" } }).to_string();
    let (status, v) = call(s, Path::Tunnel, &Method::POST, "/api/pair/invite", &HeaderMap::new(), &body).await;
    assert_eq!(status, StatusCode::OK, "{v}");
    let user = v["username"].as_str().unwrap().to_string();
    let mut h = HeaderMap::new();
    let token = base64::engine::general_purpose::STANDARD.encode(format!("{user}:{}", v["password"].as_str().unwrap()));
    h.insert(header::AUTHORIZATION, format!("Basic {token}").parse().unwrap());
    (user, h, created["invite"]["id"].as_str().unwrap().to_string())
}

#[tokio::test]
async fn un_appareil_invite_se_connecte_et_rien_de_plus() {
    let st = station();
    let s = &st.s;
    let (user, h, invite) = redeem(s, "iphone").await;
    assert_eq!(s.rights.role(s, &user), Role::Invited);
    let (_, v) = call(s, Path::Tunnel, &Method::GET, "/api/stream/info", &h, "").await;
    assert_eq!(v["access"]["role"], "invited");
    assert!(v["access"]["until"].as_u64().is_some());
    for uri in ["/api/stream/station/restart", "/api/stream/station/update", "/api/lend/code"] {
        assert_eq!(call(s, Path::Lan, &Method::POST, uri, &h, r#"{"force":true}"#).await.0, StatusCode::FORBIDDEN, "{uri}");
    }
    assert!(!s.station.restarting());
    // Même Admin n'en fait pas un appareil de confiance : il tombe avec l'invitation.
    let (status, v) = call(s, Path::Lan, &Method::PUT, &format!("/api/rights/{}", rights::account_id(&user)), &admin_cookie(s), r#"{"role":"trusted"}"#).await;
    assert_eq!((status, v["code"].as_str()), (StatusCode::CONFLICT, Some("fixed")));
    call(s, Path::Lan, &Method::DELETE, &format!("/api/invites/{invite}"), &admin_cookie(s), "").await;
    assert_eq!(call(s, Path::Lan, &Method::GET, "/api/stream/info", &h, "").await.0, StatusCode::UNAUTHORIZED);
}

/// Un invité qui annonce l'identifiant d'un autre appareil ne lui prend rien,
/// et l'échéance ne retire que son propre accès.
#[tokio::test]
async fn un_invite_ne_remplace_pas_un_autre_appareil() {
    let st = station();
    let s = &st.s;
    let (user, h, invite) = redeem(s, "id-trusted").await;
    assert_eq!((s.rights.role(s, &user), s.rights.role(s, "trusted")), (Role::Invited, Role::Trusted));
    assert_eq!(call(s, Path::Lan, &Method::GET, "/api/computer", &basic("trusted"), "").await.0, StatusCode::OK);
    call(s, Path::Lan, &Method::DELETE, &format!("/api/invites/{invite}"), &admin_cookie(s), "").await;
    assert_eq!(call(s, Path::Lan, &Method::GET, "/api/stream/info", &h, "").await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(call(s, Path::Lan, &Method::GET, "/api/computer", &basic("trusted"), "").await.0, StatusCode::OK);
}

// --- Qui devient de confiance ------------------------------------------------------------------

async fn ask(s: &AppState, id: &str) -> String {
    let body = json!({ "code": "123456", "device": { "id": id, "name": id } }).to_string();
    call(s, Path::Lan, &Method::POST, "/api/pair/request", &HeaderMap::new(), &body).await.1["id"].as_str().unwrap().to_string()
}

fn role_of_device(s: &AppState, id: &str) -> Role {
    let accounts = s.rights.accounts_of(id);
    assert_eq!(accounts.len(), 1, "{accounts:?}");
    s.rights.role(s, &accounts[0])
}

async fn accept(s: &AppState, id: &str, body: &str) -> Value {
    let (status, v) = call(s, Path::Lan, &Method::POST, &format!("/api/pair/accept/{id}"), &admin_cookie(s), body).await;
    assert_eq!(status, StatusCode::OK, "{v}");
    v
}

/// Depuis l'ordinateur, avec le jeton local, et celui de l'installateur ou non.
async fn accept_locally(s: &AppState, id: &str, installer: bool) {
    s.local_token.renew();
    let read = |f: &str| std::fs::read_to_string(s.data_dir.join(f)).unwrap();
    let mut req = Request::builder().method(Method::POST).uri(format!("/api/local/pair/{id}/accept")).header("x-kyber-admin", "1").header(crate::local_token::HEADER, read(crate::local_token::FILE)).body(Body::empty()).unwrap();
    if installer {
        req.headers_mut().insert(crate::local_token::INSTALLER_HEADER, read(crate::local_token::INSTALLER_FILE).parse().unwrap());
    }
    req.extensions_mut().insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 50000))));
    assert_eq!(crate::api::router(s.clone()).with_state(s.clone()).oneshot(req).await.unwrap().status(), StatusCode::OK);
}

/// Une Station neuve, comme la laisse `kyber-admin init`.
fn fresh_station() -> Station {
    let mut st = empty_station();
    st.s.kyber.upsert_user("KyberNow", PASSWORD).unwrap();
    rights::Rights::write_fresh(&st.dir, "KyberNow", st.s.kyber.login_hash("KyberNow").as_deref()).unwrap();
    let s = AppState::for_tests(st.dir.clone(), Box::new(crate::service::Simulated::default()));
    rights::at_start(&s);
    st.s = s;
    st
}

#[tokio::test]
async fn le_premier_appareil_est_de_confiance_les_suivants_non() {
    // Accepté par l'installateur.
    let st = fresh_station();
    assert_eq!(st.s.rights.role(&st.s, "KyberNow"), Role::Added);
    accept_locally(&st.s, &ask(&st.s, "mac").await, true).await;
    assert_eq!(role_of_device(&st.s, "mac"), Role::Trusted);
    accept_locally(&st.s, &ask(&st.s, "tv").await, true).await;
    assert_eq!(role_of_device(&st.s, "tv"), Role::Added);
    // Après un redémarrage d'Admin non plus.
    let again = AppState::for_tests(st.dir.clone(), Box::new(crate::service::Simulated::default()));
    accept(&again, &ask(&again, "ipad").await, "").await;
    assert_eq!(role_of_device(&again, "ipad"), Role::Added);

    // Accepté dans Admin.
    let st = fresh_station();
    assert_eq!(accept(&st.s, &ask(&st.s, "mac").await, "").await["role"], "trusted");
    assert_eq!(accept(&st.s, &ask(&st.s, "tv").await, "").await["role"], "added");
    assert_eq!(accept(&st.s, &ask(&st.s, "ipad").await, r#"{"trust":true}"#).await["role"], "trusted");

    // Accepté par l'icône : jamais, et le suivant n'en profite pas.
    let st = fresh_station();
    accept_locally(&st.s, &ask(&st.s, "mac").await, false).await;
    assert_eq!(role_of_device(&st.s, "mac"), Role::Added);
    accept(&st.s, &ask(&st.s, "tv").await, "").await;
    assert_eq!(role_of_device(&st.s, "tv"), Role::Added);
}

/// Pendant la session d'un appareil sans ce droit, accepter un appareil et
/// redémarrer la Station se font dans Admin.
#[tokio::test]
async fn l_icone_ne_donne_pas_ce_que_le_role_refuse() {
    let st = station();
    let s = &st.s;
    s.local_token.renew();
    let token = std::fs::read_to_string(st.dir.join(crate::local_token::FILE)).unwrap();
    let ask_id = ask(s, "complice").await;
    let local = |uri: String| {
        let (s, token) = (s.clone(), token.clone());
        async move {
            let mut req = Request::builder().method(Method::POST).uri(uri).header("x-kyber-admin", "1").header(crate::local_token::HEADER, token).body(Body::from(r#"{"force":true}"#)).unwrap();
            req.extensions_mut().insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 50000))));
            crate::api::router(s.clone()).with_state(s).oneshot(req).await.unwrap().status()
        }
    };
    for user in ["invited", "added"] {
        s.activity.begin(Some(info(&format!("id-{user}"), user)), user, None, None);
        assert_eq!(local(format!("/api/local/pair/{ask_id}/accept")).await, StatusCode::FORBIDDEN, "{user}");
        assert_eq!(local("/api/local/station/restart".into()).await, StatusCode::FORBIDDEN, "{user}");
        s.activity.end(user, None, None);
    }
    assert!(!s.station.restarting());
    // Un appareil de confiance en session, ou personne : comme avant.
    s.activity.begin(Some(info("id-trusted", "trusted")), "trusted", None, None);
    assert_eq!(local(format!("/api/local/pair/{ask_id}/accept")).await, StatusCode::OK);
}

/// Un appareil qui prend le nom d'un autre garde le sien là où l'on donne un droit.
#[tokio::test]
async fn le_nom_montre_est_celui_accepte_a_l_ajout() {
    let st = station();
    let s = &st.s;
    let body = r#"{"width":1920,"height":1080,"refresh":60,"virtual_display":false,"device":{"id":"id-added","name":"Mac de Camille"}}"#;
    assert_eq!(call(s, Path::Lan, &Method::POST, "/api/stream/prepare", &basic("added"), body).await.0, StatusCode::OK);
    let (_, v) = call(s, Path::Lan, &Method::GET, "/api/rights", &admin_cookie(s), "").await;
    let mine = v["subjects"].as_array().unwrap().iter().find(|x| x["account"] == "added").unwrap().clone();
    assert_eq!(mine["name"], "added");
}

/// Appairé de nouveau : l'ancien compte et son rôle partent.
#[tokio::test]
async fn un_appareil_appaire_de_nouveau_repart_sans_droit() {
    let st = station();
    let s = &st.s;
    accept(s, &ask(s, "id-trusted").await, "").await;
    assert_eq!(role_of_device(s, "id-trusted"), Role::Added);
    assert_eq!(call(s, Path::Lan, &Method::GET, "/api/stream/info", &basic("trusted"), "").await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn un_appareil_de_confiance_en_ajoute_un_autre_sur_place() {
    let st = station();
    let s = &st.s;
    s.kyber.upsert_user("partage", PASSWORD).unwrap();
    let h = basic("trusted");
    let (_, v) = call(s, Path::Lan, &Method::GET, "/api/computer/devices", &h, "").await;
    let text = v.to_string();
    assert!(!text.contains("id-added") && !text.contains("\"account\":"), "ni identifiant ni compte : {text}");
    let put = |path: Path, account: &'static str, role: &'static str| {
        let h = h.clone();
        async move { call(s, path, &Method::PUT, &format!("/api/computer/devices/{}", rights::account_id(account)), &h, &json!({ "role": role }).to_string()).await }
    };
    // Par le relais, non ; sur le réseau, oui.
    assert_eq!(put(Path::Tunnel, "added", "trusted").await.1["code"], "network_only");
    assert_eq!(s.rights.role(s, "added"), Role::Added);
    assert_eq!(put(Path::Lan, "added", "trusted").await.0, StatusCode::OK);
    assert_eq!(s.rights.role(s, "added"), Role::Trusted);
    // Ni retirer le droit d'un autre, ni ouvrir un compte partagé, ni un invité.
    assert_eq!(put(Path::Lan, "added", "added").await.1["code"], "admin_only");
    assert_eq!(put(Path::Lan, "partage", "trusted").await.1["code"], "admin_only");
    assert_eq!(put(Path::Lan, "invited", "trusted").await.1["code"], "fixed");
    assert_eq!(put(Path::Lan, "added", "legacy").await.1["code"], "bad_request");
    // Renoncer au sien, oui.
    assert_eq!(put(Path::Lan, "trusted", "added").await.0, StatusCode::OK);
    assert_eq!(put(Path::Lan, "added", "added").await.0, StatusCode::FORBIDDEN);
}

// --- Migration -------------------------------------------------------------------------------------

/// Une Station 0.13.5 fabriquée : compte de l'installation, deux appareils
/// appairés, un ajouté par une invitation, un compte tapé à la main, et un
/// appareil venu avec un compte KyberNow.
fn station_from_before() -> Station {
    let st = empty_station();
    for user in ["KyberNow", "Mac-0001", "Apple-TV-0002", "iPhone-0003", "lea"] {
        st.s.kyber.upsert_user(user, PASSWORD).unwrap();
    }
    let device = |id: &str, name: &str, user: &str, own: bool| {
        json!({ "id": id, "name": name, "kind": "other", "os": null, "app": "KyberNow 0.13.5", "user": user, "first_seen": 1, "last_seen": 2, "sessions": 3, "last_mode": null, "latency_ms": null, "own_account": own })
    };
    let devices = json!({ "devices": [
        device("mac", "Mac", "Mac-0001", true), device("tv", "Apple TV", "Apple-TV-0002", true), device("iphone", "iPhone de test", "iPhone-0003", true),
        device("pc", "PC portable", "KyberNow", false), device("ipad", "iPad", "kn-account-abc", false),
    ], "last": null });
    std::fs::write(st.dir.join("devices.json"), devices.to_string()).unwrap();
    let until = crate::display::now_secs() + 3600;
    let invites = json!([{ "id": "inv1", "name": "App Review", "code": "123456", "hash": "h", "created": 1, "expires": until, "devices": ["iphone"] }]);
    std::fs::write(st.dir.join("invites.json"), invites.to_string()).unwrap();
    std::fs::write(st.dir.join("kyber-admin.toml"), "schema = 1\ninstall_account = \"KyberNow\"\n").unwrap();
    reopen(st)
}

/// La même Station, rouverte par cette version.
fn reopen(mut st: Station) -> Station {
    let s = AppState::for_tests(st.dir.clone(), Box::new(crate::service::Simulated::default()));
    *s.settings.lock().unwrap() = crate::settings::Settings::load(&st.dir).unwrap();
    s.settings.lock().unwrap().recording.folder = Some(st.dir.join("videos"));
    rights::at_start(&s);
    st.s = s;
    st
}

#[tokio::test]
async fn migration_chacun_garde_ce_qu_il_a_rien_de_plus() {
    let st = station_from_before();
    let s = &st.s;
    let role = |a: &str| s.rights.role(s, a);
    assert_eq!(["Mac-0001", "Apple-TV-0002", "KyberNow", "lea"].map(role), [Role::Legacy; 4]);
    assert_eq!(role("iPhone-0003"), Role::Invited, "ajouté par une invitation");
    // Il redémarre comme avant, mais les réglages neufs ne s'ouvrent pas.
    assert!(!refused(call(s, Path::Lan, &Method::POST, "/api/stream/station/update", &basic("Mac-0001"), "").await.0));
    assert_eq!(call(s, Path::Lan, &Method::GET, "/api/computer", &basic("Mac-0001"), "").await.0, StatusCode::FORBIDDEN);
    assert_eq!(call(s, Path::Lan, &Method::POST, "/api/stream/station/update", &basic("iPhone-0003"), "").await.0, StatusCode::FORBIDDEN);

    // L'avis d'Admin, puis la réponse.
    let admin = admin_cookie(s);
    let (_, v) = call(s, Path::Lan, &Method::GET, "/api/rights", &admin, "").await;
    assert_eq!(v["review"], 4);
    let named = |n: &str| v["subjects"].as_array().unwrap().iter().find(|x| x["name"] == n).unwrap_or_else(|| panic!("{n} : {v}")).clone();
    assert_eq!((named("Mac")["kind"].as_str(), named("KyberNow")["kind"].as_str(), named("lea")["kind"].as_str()), (Some("device"), Some("install"), Some("account")));
    assert_eq!(named("KyberNow")["devices"], json!(["PC portable"]));
    // Un identifiant qui n'attend rien : rien ne change.
    let wrong = json!({ "trusted": [named("iPhone de test")["id"]] }).to_string();
    assert_eq!(call(s, Path::Lan, &Method::POST, "/api/rights/review", &admin, &wrong).await.0, StatusCode::NOT_FOUND);
    assert_eq!(s.rights.review(), 4);
    let answer = json!({ "trusted": [named("Mac")["id"]] }).to_string();
    let (_, v) = call(s, Path::Lan, &Method::POST, "/api/rights/review", &admin, &answer).await;
    assert_eq!(v["review"], 0);
    assert_eq!(["Mac-0001", "Apple-TV-0002", "KyberNow", "lea", "iPhone-0003"].map(role), [Role::Trusted, Role::Added, Role::Added, Role::Added, Role::Invited]);

    // Rouverte : la migration ne rejoue pas.
    let st = reopen(st);
    assert_eq!(st.s.rights.role(&st.s, "Mac-0001"), Role::Trusted);
    assert_eq!(st.s.rights.review(), 0);
}

/// L'appareil d'une invitation dont on ne retrouve pas le compte : un compte
/// sans appareil est peut-être le sien, il se connecte seulement.
#[test]
fn migration_dans_le_doute_se_connecter() {
    let st = station_from_before();
    let mut v: Value = serde_json::from_slice(&std::fs::read(st.dir.join("devices.json")).unwrap()).unwrap();
    v["devices"][2]["user"] = json!("kn-account-abc");
    v["devices"][2]["own_account"] = json!(false);
    std::fs::write(st.dir.join("devices.json"), v.to_string()).unwrap();
    std::fs::remove_file(st.dir.join(rights::FILE)).unwrap();
    let st = reopen(st);
    let role = |a: &str| st.s.rights.role(&st.s, a);
    assert_eq!((role("iPhone-0003"), role("Mac-0001"), role("KyberNow")), (Role::Added, Role::Legacy, Role::Legacy));
}

/// Registre abîmé, ou écrit par une version plus récente : rien ne s'ouvre.
#[test]
fn registre_abime_personne_n_est_de_confiance() {
    let st = station();
    std::fs::write(st.dir.join(rights::FILE), [0u8; 32]).unwrap();
    let st = reopen(st);
    assert_eq!(["trusted", "legacy", "added"].map(|a| st.s.rights.role(&st.s, a)), [Role::Added; 3]);
    // Le fichier d'origine est gardé de côté, et la migration ne repasse pas.
    assert_eq!(st.s.rights.review(), 0);
    let role: Role = serde_json::from_value(json!("super-admin")).unwrap();
    assert_eq!(role, Role::Added);
}

/// Un compte disparu pendant qu'une version d'avant tournait ne laisse rien.
#[test]
fn au_demarrage_les_comptes_disparus_sont_oublies() {
    let st = station();
    st.s.kyber.delete_user("trusted").unwrap();
    let st = reopen(st);
    assert!(st.s.rights.accounts_of("id-trusted").is_empty());
    assert_eq!(st.s.rights.role(&st.s, "added"), Role::Added);
}

// --- Les réglages ------------------------------------------------------------------------------------

#[tokio::test]
async fn les_reglages_changent_ceux_d_admin_et_se_valident() {
    let st = station();
    let s = &st.s;
    let h = basic("trusted");
    let put = |uri: &'static str, body: Value| {
        let h = h.clone();
        async move { call(s, Path::Lan, &Method::PUT, uri, &h, &body.to_string()).await }
    };
    let (status, v) = put("/api/computer/screen", json!({ "trigger": "all", "hdr": "never", "on_mode_change": "restore" })).await;
    assert_eq!((status, v["screen"]["trigger"].as_str(), v["screen"]["width"].as_u64()), (StatusCode::OK, Some("all"), Some(1920)));
    // Le même réglage que celui d'Admin, écrit dans le même fichier.
    let saved = crate::settings::Settings::load(&st.dir).unwrap();
    assert_eq!(saved.virtual_display.hdr, crate::display::HdrSetting::Never);
    let (status, v) = put("/api/computer/sound", json!({ "channels": "5.1", "quality": "studio" })).await;
    assert_eq!((status, v["sound"]["quality"].as_str(), v["restart_pending"].as_bool()), (StatusCode::OK, Some("studio"), Some(true)));
    assert_eq!(put("/api/computer/share", json!({ "enabled": false })).await.1["enabled"], false);
    assert_eq!(put("/api/computer/lend", json!({ "enabled": true, "host_name": "Camille" })).await.1["host_name"], "Camille");
    assert_eq!(put("/api/computer/recordings", json!({ "keep_days": 90 })).await.1["settings"]["keep_days"], 90);
    // Refusé en entier : valeur hors limites, champ ou valeur inconnus.
    for (uri, body) in [
        ("/api/computer/screen", json!({ "width": 100 })),
        ("/api/computer/screen", json!({ "hdr": "auto", "gamma": 3 })),
        ("/api/computer/screen", json!({ "trigger": "toujours" })),
        ("/api/computer/sound", json!({ "channels": "stereo", "quality": "vinyle" })),
        ("/api/computer/recordings", json!({ "keep_days": 12 })),
        ("/api/computer/recordings", json!({ "folder": "/etc" })),
        ("/api/computer/recordings", json!({ "folder": "\\\\serveur\\partage" })),
        ("/api/computer/recordings", json!({ "folder": "videos" })),
        ("/api/computer/lend", json!({ "apps": [{ "kind": "path", "target": "/bin/sh" }] })),
        ("/api/computer/lend", json!({ "apps": [{ "kind": "uri", "target": "https://exemple.invalid" }] })),
        ("/api/computer/lend", json!({ "password": "x" })),
        ("/api/computer/update", json!({ "channel": "nocturne" })),
    ] {
        let (status, v) = put(uri, body.clone()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{uri} {body} : {v}");
        assert!(v["code"].is_string() && v["error"].is_string(), "{v}");
    }
    let saved = crate::settings::Settings::load(&st.dir).unwrap();
    assert_eq!((saved.virtual_display.hdr, saved.virtual_audio.channels), (crate::display::HdrSetting::Never, crate::audio::Channels::Surround51));
    // Le fil d'Admin dit qui a changé quoi, dans les deux langues.
    let fr: Vec<String> = s.activity.events(20, crate::i18n::Lang::Fr).into_iter().map(|e| e.text).collect();
    assert!(fr.contains(&"Réglage changé depuis trusted : Écrans".to_string()), "{fr:?}");
    let en: Vec<String> = s.activity.events(20, crate::i18n::Lang::En).into_iter().map(|e| e.text).collect();
    assert!(en.contains(&"Setting changed from trusted: Displays".to_string()), "{en:?}");
}

#[tokio::test]
async fn l_app_au_debut_vient_du_catalogue() {
    let st = station();
    let s = &st.s;
    let h = basic("trusted");
    let (_, c) = call(s, Path::Lan, &Method::POST, "/api/computer/apps/refresh", &h, "").await;
    let app = &c["apps"][0];
    assert!(app["target"].is_string(), "{c}");
    let (_, list) = call(s, Path::Lan, &Method::GET, "/api/computer/apps/devices", &h, "").await;
    let tv = list["devices"].as_array().unwrap().iter().find(|d| d["name"] == "added").unwrap()["id"].as_str().unwrap().to_string();
    assert!(!list.to_string().contains("id-added"), "l'identifiant d'un autre appareil ne sort pas");
    let body = json!({ "launch": { "kind": app["kind"], "target": app["target"], "close_at_end": true } }).to_string();
    let (status, v) = call(s, Path::Lan, &Method::PUT, &format!("/api/computer/apps/devices/{tv}"), &h, &body).await;
    assert_eq!(status, StatusCode::OK, "{v}");
    assert_eq!(s.activity.launch_of("id-added").unwrap().0.name, app["name"].as_str().unwrap());
    let body = r#"{"launch":{"kind":"path","target":"/bin/sh"}}"#;
    let (status, v) = call(s, Path::Lan, &Method::PUT, &format!("/api/computer/apps/devices/{tv}"), &h, body).await;
    assert_eq!((status, v["code"].as_str()), (StatusCode::BAD_REQUEST, Some("unknown_app")));
}

/// Les amis du prêt : leurs créneaux, jamais ce qui les fait entrer.
#[tokio::test]
async fn les_creneaux_d_un_ami_pas_son_compte() {
    let st = station();
    let s = &st.s;
    let body: crate::lend::FriendBody = serde_json::from_value(json!({ "name": "Max", "login": "max", "enabled": false })).unwrap();
    let friend = s.friends.create(&body, "empreinte".into()).unwrap();
    let h = basic("trusted");
    let (_, v) = call(s, Path::Lan, &Method::GET, "/api/computer/lend/friends", &h, "").await;
    assert_eq!(v["friends"][0]["name"], "Max");
    assert!(v["friends"][0].get("login").is_none());
    for body in [json!({ "slots": [], "password": "nouveau" }), json!({ "slots": [], "enabled": true }), json!({ "login": "moi" })] {
        assert_eq!(call(s, Path::Lan, &Method::PUT, &format!("/api/computer/lend/friends/{}", friend.id), &h, &body.to_string()).await.0, StatusCode::BAD_REQUEST, "{body}");
    }
    assert_eq!(call(s, Path::Lan, &Method::PUT, &format!("/api/computer/lend/friends/{}", friend.id), &h, r#"{"slots":[]}"#).await.0, StatusCode::OK);
    assert!(!s.friends.get(&friend.id).unwrap().enabled);
}

/// Cinq mots de passe faux bloquent l'adresse, ici aussi ; un refus de rôle ne
/// compte pas pour un essai.
#[tokio::test]
async fn les_essais_rates_bloquent_l_adresse() {
    let st = station();
    let send = |h: HeaderMap| {
        let s = st.s.clone();
        async move {
            let mut req = Request::builder().uri("/api/computer").body(Body::empty()).unwrap();
            req.headers_mut().extend(h);
            req.extensions_mut().insert(ConnectInfo(SocketAddr::from(([192, 168, 1, 77], 50000))));
            crate::api::router(s.clone()).with_state(s).oneshot(req).await.unwrap().status()
        }
    };
    for _ in 0..6 {
        assert_eq!(send(basic("added")).await, StatusCode::FORBIDDEN);
    }
    for _ in 0..5 {
        assert_eq!(send(HeaderMap::new()).await, StatusCode::UNAUTHORIZED);
    }
    assert_eq!(send(basic("trusted")).await, StatusCode::TOO_MANY_REQUESTS);
}

/// Le signe de vie ne montre le code et les demandes du prêt qu'à qui prête.
#[tokio::test]
async fn le_code_du_pret_ne_sort_qu_a_qui_prete() {
    let st = station();
    let s = &st.s;
    s.settings.lock().unwrap().lend.enabled = true;
    s.lend.create_code(None, crate::lend::Steam::default(), false, |_| false);
    for (user, shown) in [("invited", false), ("added", false), ("legacy", true), ("trusted", true)] {
        let (status, v) = call(s, Path::Lan, &Method::POST, "/api/stream/heartbeat", &basic(user), "{}").await;
        assert_eq!((status, v.get("lend").is_some()), (StatusCode::OK, shown), "{user}");
    }
}
