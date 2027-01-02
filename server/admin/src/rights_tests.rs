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
use kybernow_tunnel::device::{DeviceKey, STATION_HEADER};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::AppState;
use crate::activity::DeviceInfo;
use crate::relay::Via;
use crate::rights::{self, Role};
use crate::routes::{Need, ROUTES, Route};

#[path = "access_tests.rs"]
mod access;
#[path = "ending_tests.rs"]
mod ending;
#[path = "idle_tests.rs"]
mod idle;
#[path = "wake_tests.rs"]
mod wake;

pub(crate) const PASSWORD: &str = "mot-de-passe-long";

pub(crate) struct Station {
    pub s: AppState,
    pub dir: std::path::PathBuf,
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

pub(crate) fn info(id: &str, name: &str) -> DeviceInfo {
    DeviceInfo { id: id.into(), name: name.into(), kind: Some("tablet".into()), os: None, app: None }
}

/// Un compte Kyber par rôle, chacun celui d'un appareil.
pub(crate) fn station() -> Station {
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

pub(crate) fn basic(user: &str) -> HeaderMap {
    let mut h = HeaderMap::new();
    let token = base64::engine::general_purpose::STANDARD.encode(format!("{user}:{PASSWORD}"));
    h.insert(header::AUTHORIZATION, format!("Basic {token}").parse().unwrap());
    h
}

pub(crate) fn admin_cookie(s: &AppState) -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert(header::COOKIE, format!("{}={}", crate::auth::COOKIE, s.auth.open_session()).parse().unwrap());
    h
}

/// Par où la requête arrive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Path {
    Lan,
    /// L'app, par le tunnel du relais.
    Tunnel,
    /// Une page servie par le relais.
    Page,
}

static NEXT_IP: AtomicU32 = AtomicU32::new(1);

/// Une adresse par requête : le blocage après cinq refus a ses propres essais.
pub(crate) fn next_ip(path: Path) -> [u8; 4] {
    let n = NEXT_IP.fetch_add(1, Ordering::SeqCst).to_be_bytes();
    match path {
        Path::Lan => [10, n[1], n[2], n[3]],
        _ => [82, n[1], n[2], n[3]],
    }
}

pub(crate) async fn call(s: &AppState, path: Path, method: &Method, uri: &str, headers: &HeaderMap, body: &str) -> (StatusCode, Value) {
    call_from(s, path, next_ip(path), method, uri, headers, body).await
}

/// `ip` : l'adresse d'où la Station voit venir l'appel.
pub(crate) async fn call_from(s: &AppState, path: Path, ip: [u8; 4], method: &Method, uri: &str, headers: &HeaderMap, body: &str) -> (StatusCode, Value) {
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
pub(crate) enum Who {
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

/// Un jeton de compte, avec la preuve de la clé de cet appareil (la même à chaque fois).
pub(crate) fn account(s: &AppState, k: &Signer, device: &str, rights: &[Right]) -> HeaderMap {
    let mut seed = [7u8; 32];
    for (i, b) in device.bytes().enumerate() {
        seed[i % 32] ^= b.wrapping_add(i as u8);
    }
    proven(crate::accounts::token_headers(s, k, "acc_lea", device, rights), &DeviceKey::from_seed(&seed).unwrap())
}

pub(crate) fn proven(mut h: HeaderMap, key: &DeviceKey) -> HeaderMap {
    let proof = key.station_proof(crate::accounts::bearer(&h).unwrap());
    h.insert(STATION_HEADER, proof.parse().unwrap());
    h
}

pub(crate) fn credentials(s: &AppState, k: &Signer, who: Who) -> HeaderMap {
    let account = |device: &str, rights: &[Right]| account(s, k, device, rights);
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
pub(crate) fn station_with_accounts() -> (Station, Signer) {
    let st = station();
    let k = crate::accounts::attach_for_tests(&st.s);
    for (device, role) in [("dev-trusted", Role::Trusted), ("dev-removed", Role::Added), ("dev-norights", Role::Trusted)] {
        // Vu une fois avec tous ses droits, puis décidé dans Admin.
        let h = account(&st.s, &k, device, &[Right::Session, Right::Admin]);
        crate::rights::caller(&st.s, &h).unwrap();
        let id = format!("a-{}", crate::accounts::entry_id("acc_lea", device));
        let key = st.s.accounts.entry(id.trim_start_matches("a-")).unwrap().key;
        rights::set_role(&st.s, &id, role, None, key.as_deref()).unwrap();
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
        Need::Consoles => !matches!(who, Nobody | Borrower | Invited),
        // Le laissez-passer ne passe pas par une page que sert le relais.
        Need::Wake | Need::Near => !matches!(who, Nobody | Borrower | Invited) && path != Path::Page,
        Need::Admin | Need::Local | Need::Installer | Need::Screen => false,
        Need::Open => true,
    }
}

pub(crate) fn refused(status: StatusCode) -> bool {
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
    for route in ROUTES.iter().filter(|r| matches!(r.need, Need::Admin | Need::Local | Need::Installer | Need::Screen)) {
        for who in [Who::Nobody, Who::Invited, Who::Trusted, Who::AccountTrusted] {
            for path in [Path::Lan, Path::Tunnel] {
                let uri = crate::routes::tests::sample(route.path);
                let (status, v) = call(&st.s, path, &route.method, &uri, &credentials(&st.s, &k, who), "{}").await;
                assert!(refused(status), "{who:?} {path:?} {} {} : {status} {v}", route.method, route.path);
            }
        }
    }
}

/// Les appareils proches demandent en plus la clé de l'appareil : un compte seul
/// n'y passe jamais. Avec sa clé, chaque rôle et chaque voie : `near_api_tests.rs`.
#[tokio::test]
async fn les_appareils_proches_demandent_une_cle() {
    let (st, k) = station_with_accounts();
    for route in ROUTES.iter().filter(|r| r.need == Need::Near) {
        let uri = crate::routes::tests::sample(route.path);
        for who in WHO.into_iter().filter(|w| *w != Who::Borrower) {
            for path in [Path::Lan, Path::Tunnel, Path::Page] {
                let (status, v) = call(&st.s, path, &route.method, &uri, &credentials(&st.s, &k, who), "{}").await;
                assert!(refused(status), "{who:?} {path:?} {uri} : {status} {v}");
            }
        }
    }
}

/// Se connecter reste ouvert à tous les rôles : la carte de l'ordinateur ; les
/// consoles de son réseau, sauf à un appareil venu par une invitation ; sans
/// compte rien.
#[tokio::test]
async fn se_connecter_reste_ouvert() {
    let (st, k) = station_with_accounts();
    let routes: Vec<&Route> = ROUTES.iter().filter(|r| ["/api/stream/info", "/api/consoles", "/api/consoles/beat"].contains(&r.path)).collect();
    assert_eq!(routes.len(), 3);
    for route in routes {
        for who in WHO.into_iter().filter(|w| *w != Who::Borrower) {
            for path in [Path::Lan, Path::Tunnel] {
                check(&st.s, &k, who, route, path, route.need).await;
            }
        }
    }
}

/// Les consoles viennent du réseau simulé, jamais de celui de la machine qui
/// fait les essais ; et l'appareil retiré ne les joint plus, tout de suite.
#[tokio::test]
async fn les_consoles_d_un_appareil_retire() {
    let (st, k) = station_with_accounts();
    let s = &st.s;
    let addr = std::net::Ipv4Addr::new(192, 0, 2, 7);
    let found = crate::consoles::Found { host_id: "ESSAI".into(), name: "PS5 simulée".into(), model: crate::consoles::Model::Ps5, ready: true, standby: false, addr };
    *s.consoles.network.lock().unwrap() = vec![found];
    let beat = |h: HeaderMap| async move { call(s, Path::Tunnel, &Method::POST, "/api/consoles/beat", &h, "{}").await };
    let (status, v) = beat(basic("added")).await;
    let names: Vec<&str> = v["consoles"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!((status, names), (StatusCode::OK, vec!["PS5 simulée"]));
    assert!(s.relay.console_authorized("c1"));
    crate::api::revoke_device(s, "id-added").await.ok().unwrap();
    assert!(!s.relay.console_authorized("c1"), "retiré");
    // Un compte KyberNow bloqué de même.
    assert_eq!(beat(credentials(s, &k, Who::AccountTrusted)).await.0, StatusCode::OK);
    assert!(s.relay.console_authorized("c1"));
    let uri = format!("/api/account/access/{}/block", crate::accounts::entry_id("acc_lea", "dev-trusted"));
    call(s, Path::Lan, &Method::POST, &uri, &admin_cookie(s), r#"{"blocked":true}"#).await;
    assert!(!s.relay.console_authorized("c1"), "bloqué");
}

pub(crate) fn lend_to(s: &AppState, name: &str) {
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

/// Un faux kycontroller (TLS, certificat épinglé comme le vrai) : qui y est
/// connecté, et les ordres de coupure qu'il reçoit (le compte, le temps du refus).
pub(crate) struct FakeKyber {
    /// Combien de fois Admin a demandé les sessions.
    asked: std::sync::Arc<AtomicU32>,
    sessions: std::sync::Arc<std::sync::Mutex<Vec<Value>>>,
    closed: tokio::sync::mpsc::UnboundedReceiver<(String, u64)>,
    /// Les noms qui ont ouvert ou prolongé une session, dans l'ordre.
    pub(crate) signed: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    /// Les images en cours (`/kybernow/sessions`).
    streams: std::sync::Arc<std::sync::Mutex<Vec<Value>>>,
}

impl FakeKyber {
    pub(crate) fn connect(&self, user: &str, role: Option<&str>) {
        self.sessions.lock().unwrap().push(json!({ "user": user, "role": role, "streaming": true, "inputs": true }));
    }

    /// L'hôte a son image sur cet écran.
    pub(crate) fn shows(&self, display: u64, codec: &str, hdr: bool) {
        *self.streams.lock().unwrap() = vec![json!({ "display": display, "kind": "host", "codec": codec, "yuv444": false, "hdr": hdr })];
    }

    /// Les noms coupés depuis la dernière fois, avec leur refus.
    pub(crate) async fn cut_names(&mut self) -> Vec<(String, u64)> {
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        let mut all = Vec::new();
        while let Ok(c) = self.closed.try_recv() {
            all.push(c);
        }
        all
    }

    pub(crate) fn nobody(&self) {
        self.sessions.lock().unwrap().clear();
    }

    pub(crate) async fn closed(&mut self) -> (String, u64) {
        tokio::time::timeout(std::time::Duration::from_secs(5), self.closed.recv()).await.expect("Kyber n'a rien reçu").unwrap()
    }
}

pub(crate) async fn fake_kyber(st: &Station) -> FakeKyber {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    st.s.service.start().unwrap();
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
    let (tx, closed) = tokio::sync::mpsc::unbounded_channel();
    let sessions = std::sync::Arc::new(std::sync::Mutex::new(Vec::<Value>::new()));
    let listed = sessions.clone();
    let asked = std::sync::Arc::new(AtomicU32::new(0));
    let count = asked.clone();
    let signed: std::sync::Arc<std::sync::Mutex<Vec<String>>> = Default::default();
    let (cut, users) = (std::sync::Arc::new(std::sync::Mutex::new(Vec::new())), signed.clone());
    let streams: std::sync::Arc<std::sync::Mutex<Vec<Value>>> = Default::default();
    let shown = streams.clone();
    tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            let (acceptor, tx, listed, count) = (acceptor.clone(), tx.clone(), listed.clone(), count.clone());
            let (cut, users, streams) = (cut.clone(), users.clone(), streams.clone());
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
                    // Un WebSocket : ouvert, puis muet jusqu'à ce que l'autre bout ferme.
                    if head.starts_with("GET /ws ") {
                        let _ = tls.write_all(b"HTTP/1.1 101 Switching Protocols\r\nconnection: upgrade\r\nupgrade: websocket\r\n\r\n").await;
                        seen.clear();
                        continue;
                    }
                    let answer = if head.starts_with("GET /kybernow/sessions ") {
                        count.fetch_add(1, Ordering::SeqCst);
                        json!({ "sessions": *listed.lock().unwrap(), "streams": *streams.lock().unwrap() })
                    } else if head.starts_with("GET /kybernow/recording ") {
                        json!({ "active": false })
                    } else {
                        let Ok(body) = serde_json::from_str::<Value>(body) else { continue };
                        if head.starts_with("POST /kybernow/close ") {
                            let user = body["user"].as_str().unwrap().to_string();
                            cut.lock().unwrap().push(user.clone());
                            listed.lock().unwrap().retain(|s| s["user"] != user.as_str());
                            let _ = tx.send((user, body["ban_seconds"].as_u64().unwrap()));
                        }
                        json!({ "closed": 1 })
                    }
                    .to_string();
                    // Comme le vrai : un jeton signé ici ouvre et prolonge, rien d'autre ; un nom coupé est refusé.
                    let signs_in = ["POST /session/login ", "POST /session/renew "].iter().any(|p| head.starts_with(p));
                    let status = if !head.starts_with("GET ") && !same_origin(head) {
                        "403 Forbidden"
                    } else if signs_in { signed_in(head, &cut, &users) } else { "200 OK" };
                    let _ = tls.write_all(format!("HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{answer}", answer.len()).as_bytes()).await;
                    seen.clear();
                }
            });
        }
    });
    FakeKyber { sessions, closed, asked, signed, streams: shown }
}

fn header_of<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    head.lines().filter_map(|l| l.split_once(':')).find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim())
}

/// La règle d'origine de Kyber : une page le dit par `Sec-Fetch-Site`, Admin lui-même n'envoie ni l'un ni l'autre.
fn same_origin(head: &str) -> bool {
    match header_of(head, "sec-fetch-site") {
        Some(site) => matches!(site, "same-origin" | "none"),
        None => header_of(head, "origin").is_none(),
    }
}

/// Ce que Kyber répond à qui veut ouvrir ou prolonger une session, d'après `Authorization` seulement.
fn signed_in(head: &str, cut: &std::sync::Mutex<Vec<String>>, users: &std::sync::Mutex<Vec<String>>) -> &'static str {
    let bearer = header_of(head, "authorization").and_then(|v| v.strip_prefix("Bearer "));
    let Some((signed, tag)) = bearer.and_then(|t| t.rsplit_once('.')) else { return "400 Bad Request" };
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, b"cle-de-test");
    if crate::remote_keys::unb64(tag).is_none_or(|tag| ring::hmac::verify(&key, signed.as_bytes(), &tag).is_err()) {
        return "401 Unauthorized";
    }
    let claims: Value = signed.split_once('.').and_then(|(_, c)| crate::remote_keys::unb64(c)).and_then(|c| serde_json::from_slice(&c).ok()).unwrap();
    let user = claims["sub"].as_str().unwrap().to_string();
    if cut.lock().unwrap().contains(&user) {
        return "401 Unauthorized";
    }
    users.lock().unwrap().push(user);
    "200 OK"
}

/// Le retrait n'attend ni le signe de vie de l'app, ni un redémarrage de Kyber :
/// Kyber reçoit l'ordre de fermer la session de ce compte, et de le refuser.
#[tokio::test]
async fn le_retrait_ferme_la_session_dans_kyber() {
    let (st, k) = station_with_accounts();
    let mut kyber = fake_kyber(&st).await;
    let s = &st.s;
    // Retiré de la liste des appareils.
    crate::api::revoke_device(s, "id-added").await.ok().unwrap();
    let (user, ban) = kyber.closed().await;
    assert_eq!(user, "added");
    assert!(ban > crate::accounts::KYBER_TOKEN_LIFETIME as u64, "plus long que le dernier jeton donné");
    // Supprimé dans Utilisateurs.
    call(s, Path::Lan, &Method::DELETE, "/api/users/legacy", &admin_cookie(s), "").await;
    assert_eq!(kyber.closed().await.0, "legacy");
    // Invitation échue ou supprimée.
    let (invited, _, invite) = redeem(s, "iphone").await;
    call(s, Path::Lan, &Method::DELETE, &format!("/api/invites/{invite}"), &admin_cookie(s), "").await;
    assert_eq!(kyber.closed().await.0, invited);
    // Compte KyberNow bloqué pendant sa session.
    let h = credentials(s, &k, Who::AccountTrusted);
    let body = r#"{"width":1920,"height":1080,"refresh":60,"virtual_display":false,"device":{"id":"ipad-1","name":"iPad"}}"#;
    assert_eq!(call(s, Path::Tunnel, &Method::POST, "/api/stream/prepare", &h, body).await.0, StatusCode::OK);
    let entry = crate::accounts::entry_id("acc_lea", "dev-trusted");
    call(s, Path::Lan, &Method::POST, &format!("/api/account/access/{entry}/block"), &admin_cookie(s), r#"{"blocked":true}"#).await;
    assert_eq!(kyber.closed().await.0, crate::accounts::kyber_user("acc_lea"));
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
    let kyber = fake_kyber(&st).await;
    kyber.connect(&crate::accounts::kyber_user("acc_lea"), None);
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
    // Chaque demande d'une autre adresse : les limites ont leurs propres essais (`pairing.rs`).
    static PEER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x0a02_0001);
    let peer = std::net::Ipv4Addr::from(PEER.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let begun = s.pairing.start(DeviceInfo { id: id.into(), name: id.into(), kind: None, os: None, app: None }, peer.into()).unwrap();
    s.pairing.finish(&begun.id, &"07".repeat(32), PRINT).unwrap();
    begun.id
}

const PRINT: &str = "sha256:0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f";

/// Par les routes : les deux appels, le même code des deux côtés ; l'ancienne demande est refusée et signalée.
#[tokio::test]
async fn ajouter_par_code() {
    use kybernow_tunnel::pairing as k;
    let st = station();
    let s = AppState::for_tests(st.dir.clone(), Box::new(crate::service::Simulated::default())).with_tls_fingerprint(PRINT);
    let post = async |path: &str, body: Value| call(&s, Path::Lan, &Method::POST, path, &HeaderMap::new(), &body.to_string()).await;
    let device = json!({ "id": "tele", "name": "Télé du salon", "kind": "tv" });

    let (status, begun) = post("/api/pair/start", json!({ "device": device })).await;
    assert_eq!(status, StatusCode::OK, "{begun}");
    let (id, app) = (begun["id"].as_str().unwrap(), k::nonce());
    let (status, answer) = post(&format!("/api/pair/start/{id}"), json!({ "nonce": k::to_hex(&app) })).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let station = k::from_hex(answer["nonce"].as_str().unwrap()).unwrap();
    assert!(k::opens(begun["commit"].as_str().unwrap(), &station));
    assert_eq!(k::code(PRINT, &app, &station, "tele", "Télé du salon").unwrap(), s.pairing.pending()[0].code);
    assert!(answer.get("code").is_none() && begun.get("code").is_none());
    assert_eq!(post(&format!("/api/pair/start/{id}"), json!({ "nonce": k::to_hex(&app) })).await.0, StatusCode::GONE);

    let shown = s.pairing.pending()[0].code.clone();
    let (status, old) = post("/api/pair/request", json!({ "code": shown, "device": { "id": "ancienne", "name": "Ancienne" } })).await;
    assert_eq!((status, old.get("id")), (StatusCode::UPGRADE_REQUIRED, None));
    assert_eq!(s.pairing.pending().len(), 1);
    let state = call(&s, Path::Lan, &Method::GET, "/api/status", &admin_cookie(&s), "").await.1;
    assert_eq!(state["pair_old_apps"][0]["name"], "Ancienne");
    assert_eq!(state["pair_old_apps"][0].as_object().unwrap().len(), 2, "ni identifiant d'appareil, ni adresse");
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

/// Veille, démarrage, durée proposée du prêt : lus et changés depuis un
/// appareil de confiance, les mêmes que dans Admin.
#[tokio::test]
async fn veille_demarrage_et_duree_proposee() {
    let st = station();
    let s = &st.s;
    let h = basic("trusted");
    let put = |uri: &'static str, body: Value| {
        let h = h.clone();
        async move { call(s, Path::Lan, &Method::PUT, uri, &h, &body.to_string()).await }
    };
    let (_, v) = call(s, Path::Lan, &Method::GET, "/api/computer", &h, "").await;
    assert_eq!((&v["awake"], &v["startup"], &v["lend"]["duration"]), (&json!({ "session": true }), &json!({ "with_computer": true }), &json!(7200)));

    assert_eq!(put("/api/computer/awake", json!({ "session": false })).await.1["awake"]["session"], false);
    assert!(!crate::settings::Settings::load(&st.dir).unwrap().power.stay_awake);

    // Couper le démarrage se confirme : l'ordinateur ne se joindrait plus de loin.
    let (status, v) = put("/api/computer/startup", json!({ "with_computer": false })).await;
    assert_eq!((status, v["code"].as_str()), (StatusCode::CONFLICT, Some("confirm")));
    assert_eq!(s.autostart.state(), Some(true));
    let (status, v) = put("/api/computer/startup", json!({ "with_computer": false, "confirm": true })).await;
    assert_eq!((status, v["startup"]["with_computer"].as_bool(), s.autostart.state()), (StatusCode::OK, Some(false), Some(false)));
    assert_eq!(put("/api/computer/startup", json!({ "with_computer": true })).await.0, StatusCode::OK);

    // Sans limite (`null`), puis reprise par la vue du prêt (Admin, icône, apps).
    assert_eq!(put("/api/computer/lend", json!({ "duration": null })).await.1["duration"], Value::Null);
    assert_eq!(crate::lend_api::view(s)["proposed_duration"], Value::Null);
    put("/api/computer/lend", json!({ "steam": false })).await;
    assert_eq!(crate::settings::Settings::load(&st.dir).unwrap().lend.proposed(), None, "un champ absent ne change rien");
    let (_, v) = call(s, Path::Lan, &Method::PUT, "/api/lend/settings", &admin_cookie(s), r#"{"duration":14400}"#).await;
    assert_eq!((v["duration"].as_u64(), crate::lend_api::view(s)["proposed_duration"].as_u64()), (Some(14400), Some(14400)));
    for (uri, body) in [
        ("/api/computer/lend", json!({ "duration": 5 })),
        ("/api/computer/lend", json!({ "duration": "2h" })),
        ("/api/computer/awake", json!({ "session": true, "ecran": true })),
        ("/api/computer/awake", json!({})),
        ("/api/computer/startup", json!({ "with_computer": "oui" })),
    ] {
        assert_eq!(put(uri, body.clone()).await.0, StatusCode::BAD_REQUEST, "{uri} {body}");
    }
    assert_eq!(crate::lend_api::settings(s).proposed(), Some(14400));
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

// --- Au moment d'agir ------------------------------------------------------------------------------------

/// Une requête ouverte tôt, dont le corps arrive tard : c'est à l'arrivée du
/// corps que le droit se vérifie.
fn slow(s: &AppState, uri: String, headers: HeaderMap) -> (tokio::sync::mpsc::UnboundedSender<&'static str>, tokio::task::JoinHandle<(StatusCode, Value)>) {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<&'static str>();
    struct Late(tokio::sync::mpsc::UnboundedReceiver<&'static str>);
    impl http_body::Body for Late {
        type Data = bytes::Bytes;
        type Error = std::convert::Infallible;
        fn poll_frame(mut self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<Option<Result<http_body::Frame<bytes::Bytes>, Self::Error>>> {
            self.0.poll_recv(cx).map(|part| part.map(|p| Ok(http_body::Frame::data(bytes::Bytes::from_static(p.as_bytes())))))
        }
    }
    let mut req = Request::builder().method(Method::PUT).uri(uri).header("x-kyber-admin", "1").body(Body::new(Late(rx))).unwrap();
    req.headers_mut().extend(headers);
    let n = NEXT_IP.fetch_add(1, Ordering::SeqCst).to_be_bytes();
    req.extensions_mut().insert(ConnectInfo(SocketAddr::from(([10, n[1], n[2], n[3]], 50000))));
    let app = crate::api::router(s.clone()).with_state(s.clone());
    let answer = tokio::spawn(async move {
        let res = app.oneshot(req).await.unwrap();
        let status = res.status();
        let bytes = axum::body::to_bytes(res.into_body(), 1 << 20).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    });
    (tx, answer)
}

#[tokio::test]
async fn un_droit_se_verifie_au_moment_d_agir() {
    let pause = || tokio::time::sleep(std::time::Duration::from_millis(100));
    // Retiré pendant que la requête arrive : elle ne se le rend pas, et ne règle rien.
    for (uri, body) in [(format!("/api/computer/devices/{}", rights::account_id("trusted")), r#"{"role":"trusted"}"#), ("/api/computer/screen".to_string(), r#"{"hdr":"never"}"#)] {
        let st = station();
        let s = &st.s;
        let (tx, answer) = slow(s, uri, basic("trusted"));
        pause().await;
        assert_eq!(call(s, Path::Lan, &Method::PUT, &format!("/api/rights/{}", rights::account_id("trusted")), &admin_cookie(s), r#"{"role":"added"}"#).await.0, StatusCode::OK);
        tx.send(body).unwrap();
        drop(tx);
        let (status, v) = answer.await.unwrap();
        assert_eq!((status, v["code"].as_str()), (StatusCode::FORBIDDEN, Some("not_trusted")));
        assert_eq!(s.rights.role(s, "trusted"), Role::Added);
        assert_eq!(s.display.settings.lock().unwrap().hdr, crate::display::HdrSetting::Auto);
    }
    // Un prêt commencé entre-temps, de même.
    let st = station();
    let (tx, answer) = slow(&st.s, "/api/computer/screen".into(), basic("trusted"));
    pause().await;
    lend_to(&st.s, "Max");
    tx.send(r#"{"hdr":"never"}"#).unwrap();
    drop(tx);
    assert_eq!(answer.await.unwrap().1["code"], "lent");
    // Un corps qui n'en finit pas, ou trop gros : refusé sans attendre.
    let (tx, answer) = slow(&st.s, "/api/computer/screen".into(), basic("trusted"));
    assert_eq!(answer.await.unwrap().0, StatusCode::REQUEST_TIMEOUT);
    drop(tx);
    let big = format!(r#"{{"hdr":"{}"}}"#, "x".repeat(300 * 1024));
    assert_eq!(call(&st.s, Path::Lan, &Method::PUT, "/api/computer/screen", &basic("trusted"), &big).await.0, StatusCode::PAYLOAD_TOO_LARGE);
}

/// Une session d'Admin fermée pendant que la requête arrive ne sert plus.
#[tokio::test]
async fn une_session_d_admin_fermee_ne_donne_plus_rien() {
    let st = station();
    let s = &st.s;
    let admin = admin_cookie(s);
    let (tx, answer) = slow(s, format!("/api/rights/{}", rights::account_id("added")), admin.clone());
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    s.auth.close_session(&crate::auth::session_token(&admin).unwrap());
    tx.send(r#"{"role":"trusted"}"#).unwrap();
    drop(tx);
    assert_eq!(answer.await.unwrap().0, StatusCode::UNAUTHORIZED);
    assert_eq!(s.rights.role(s, "added"), Role::Added);
}

/// Sous le verrou du registre aussi : l'appelant vérifié plus tôt ne suffit pas.
#[tokio::test]
async fn donner_un_droit_verifie_encore_qui_le_donne() {
    let st = station();
    let s = &st.s;
    let me = rights::kyber_caller(s, "trusted".into());
    assert_eq!(me.role, Role::Trusted);
    rights::set_role(s, &rights::account_id("trusted"), Role::Added, None, None).unwrap();
    for id in ["trusted", "added"] {
        assert_eq!(rights::set_role(s, &rights::account_id(id), Role::Trusted, Some(&me), None).unwrap_err().code, "not_trusted", "{id}");
        assert_eq!(s.rights.role(s, id), Role::Added);
    }
}

// --- Devant l'ordinateur -----------------------------------------------------------------------------------

/// Une route de l'icône, avec le jeton local.
async fn local(s: &AppState, method: Method, uri: &str, body: &str) -> (StatusCode, Value) {
    let token = match std::fs::read_to_string(s.data_dir.join(crate::local_token::FILE)) {
        Ok(t) => t,
        Err(_) => {
            s.local_token.renew();
            std::fs::read_to_string(s.data_dir.join(crate::local_token::FILE)).unwrap()
        }
    };
    let mut req = Request::builder().method(method).uri(uri).header("x-kyber-admin", "1").header(header::CONTENT_TYPE, "application/json").header(crate::local_token::HEADER, token).body(Body::from(body.to_string())).unwrap();
    req.extensions_mut().insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 50000))));
    let res = crate::api::router(s.clone()).with_state(s.clone()).oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 20).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

/// Ce que l'icône fait quand personne d'autre que son utilisateur ne tient le
/// clavier : accepter un appareil, prêter, partager, redémarrer.
async fn icon(s: &AppState) -> [bool; 5] {
    let id = ask(s, &format!("nouveau-{}", rand::random::<u32>())).await;
    s.settings.lock().unwrap().lend.enabled = true;
    let open = |r: (StatusCode, Value)| !refused(r.0);
    let accept = open(local(s, Method::POST, &format!("/api/local/pair/{id}/accept"), "").await);
    let _ = local(s, Method::POST, &format!("/api/local/pair/{id}/refuse"), "").await;
    [
        accept,
        open(local(s, Method::POST, "/api/local/lend/code", "{}").await),
        open(local(s, Method::POST, "/api/local/lend/requests/x", r#"{"accept":true}"#).await),
        s.share.is_open() || open(local(s, Method::POST, "/api/local/share/open", r#"{"display":1}"#).await),
        open(local(s, Method::POST, "/api/local/station/restart", r#"{"force":true}"#).await),
    ]
}

/// C'est Kyber qui dit qui est connecté, quoi que l'appareil annonce à Admin.
#[tokio::test]
async fn l_icone_selon_qui_tient_le_clavier() {
    let (st, k) = station_with_accounts();
    let s = &st.s;
    let kyber = fake_kyber(&st).await;
    assert_eq!(icon(s).await, [true; 5], "personne de connecté");
    let lea = crate::accounts::kyber_user("acc_lea");
    for (user, role, open) in [
        ("invited", None, false),
        ("added", None, false),
        ("trusted", None, true),
        ("legacy", None, true),
        // La page d'Admin : sa session, pas le compte de l'installation.
        (crate::api::WEB_USER, None, true),
        ("kn-lend-ab12", None, false),
        ("kn-guest-ab12", Some("spectator"), true),
        ("kn-guest-ab12", Some("player"), false),
        ("kn-guest-ab12", Some("player_kbm"), false),
        // Ce compte a un appareil à qui Admin a retiré le droit : lequel est là, Kyber ne le dit pas.
        (lea.as_str(), None, false),
        ("inconnu", None, false),
    ] {
        kyber.nobody();
        kyber.connect(user, role);
        assert_eq!(rights::at_the_desk(s, rights::Doubt::Refuse).await.is_ok(), open, "{user} {role:?}");
        // Les routes elles-mêmes, pour un appareil de chaque sorte.
        if user == "invited" || user == "trusted" {
            assert_eq!(icon(s).await, [open; 5], "{user} {role:?}");
        }
        // À côté d'un appareil qui a ce droit, de même.
        kyber.connect("trusted", None);
        assert_eq!(rights::at_the_desk(s, rights::Doubt::Refuse).await.is_ok(), open, "{user} {role:?} et un autre");
    }
    // Une connexion abandonnée avant l'image reste dans la liste de Kyber : elle
    // ne tient rien. Dès que les commandes ou l'image passent, si.
    for (streaming, inputs, open) in [(false, false, true), (false, true, false), (true, false, false)] {
        *kyber.sessions.lock().unwrap() = vec![json!({ "user": "added", "role": null, "streaming": streaming, "inputs": inputs })];
        assert_eq!(icon(s).await, [open; 5], "image {streaming}, commandes {inputs}");
    }
    // Admin, lui, accepte toujours.
    accept(s, &ask(s, "tv").await, "").await;
    let _ = k;
}

/// L'appareil dit que sa session est finie et garde celle de Kyber.
#[tokio::test]
async fn dire_sa_session_finie_ne_change_rien() {
    let st = station();
    let s = &st.s;
    let kyber = fake_kyber(&st).await;
    s.activity.begin(Some(info("id-invited", "invited")), "invited", None, None);
    kyber.connect("invited", None);
    assert_eq!(call(s, Path::Lan, &Method::POST, "/api/stream/end", &basic("invited"), r#"{"device_id":"id-invited"}"#).await.0, StatusCode::OK);
    assert!(s.activity.live().is_none());
    assert_eq!(icon(s).await, [false; 5]);
}

/// Kyber ne répond pas : personne n'entre par l'icône, mais elle redémarre la Station.
#[tokio::test]
async fn dans_le_doute_personne_n_entre() {
    let st = station();
    st.s.service.start().unwrap();
    st.s.kyber.apply(&std::collections::BTreeMap::from([("network.port".to_string(), Some(json!(1025)))])).unwrap();
    assert_eq!(icon(&st.s).await, [false, false, false, false, true]);
    // Kyber arrêté : personne n'est connecté.
    st.s.service.stop().unwrap();
    assert_eq!(icon(&st.s).await, [true; 5]);
}

/// L'hôte d'un partage dont un invité a le clavier passe par Admin.
#[tokio::test]
async fn un_invite_de_partage_au_clavier() {
    let st = station();
    let s = &st.s;
    let _kyber = fake_kyber(&st).await;
    let display = crate::share::ShareDisplay { id: 1, index: 1, width: 1920, height: 1080, refresh: 60, name: "e".into() };
    let code = s.share.open(crate::share::Origin::Local, display).unwrap().0.code;
    s.share.join(&code, "Max", "dev", "ios", "10.0.0.9".parse().unwrap(), false).ok().unwrap();
    let guest = s.share.snapshot().unwrap().guests[0].id.clone();
    let _ = s.share.accept(&guest);
    // Redémarrer arrêterait le partage : la question seule, tant qu'il regarde.
    assert!(rights::at_the_desk(s, rights::Doubt::Refuse).await.is_ok(), "il regarde");
    s.share.set_role(&guest, crate::share::Role::PlayerKbm);
    let got = icon(s).await;
    assert_eq!([got[0], got[1], got[2], got[4]], [false; 4]);
}

// --- Registre abîmé, ou illisible un moment ------------------------------------------------------------------

#[test]
fn registre_abime_rien_ne_revient_au_demarrage_suivant() {
    let mut st = station();
    std::fs::write(st.dir.join(rights::FILE), [0u8; 32]).unwrap();
    for start in 1..=3 {
        st = reopen(st);
        assert_eq!(["trusted", "legacy", "added", "invited"].map(|a| st.s.rights.role(&st.s, a)), [Role::Added; 4], "démarrage {start}");
        assert_eq!(st.s.rights.review(), 0);
        // On sait toujours à qui est chaque compte : il se retire.
        assert_eq!(st.s.rights.accounts_of("id-trusted"), ["trusted"]);
    }
    // Mis de côté, mais pas remplacé (disque plein) : le même résultat.
    std::fs::remove_file(st.dir.join(rights::FILE)).unwrap();
    let st = reopen(st);
    assert_eq!(st.s.rights.role(&st.s, "legacy"), Role::Added);
}

#[test]
fn registre_illisible_un_moment_rien_n_est_perdu() {
    use std::os::unix::fs::PermissionsExt;
    let st = station();
    let file = st.dir.join(rights::FILE);
    let mode = |m| std::fs::set_permissions(&file, std::fs::Permissions::from_mode(m)).unwrap();
    let before = std::fs::read(&file).unwrap();
    mode(0o000);
    let st = reopen(st);
    let s = &st.s;
    assert_eq!(s.rights.role(s, "trusted"), Role::Added);
    s.kyber.upsert_user("neuf", PASSWORD).unwrap();
    assert!(s.rights.put(s, "neuf", Role::Added, "neuf", None, "test").is_err());
    assert!(rights::set_role(s, &rights::account_id("added"), Role::Trusted, None, None).is_err());
    // Il se lit de nouveau : rien n'a été écrit par-dessus, tout revient sans redémarrer.
    mode(0o600);
    assert_eq!(std::fs::read(&file).unwrap(), before);
    assert_eq!(["trusted", "legacy", "invited"].map(|a| s.rights.role(s, a)), [Role::Trusted, Role::Legacy, Role::Invited]);
    s.rights.put(s, "neuf", Role::Added, "neuf", None, "test").unwrap();
    assert_eq!(reopen(st).s.rights.accounts_of("id-trusted"), ["trusted"]);
}

// --- À qui est cet appareil ------------------------------------------------------------------------------------

/// Venu par une invitation, puis ajouté avec un code : il ne dépend plus d'elle.
#[tokio::test]
async fn ajoute_avec_un_code_apres_une_invitation() {
    let st = station();
    let s = &st.s;
    let (invited, _, invite) = redeem(s, "iphone").await;
    let user = accept(s, &ask(s, "iphone").await, r#"{"trust":true}"#).await["username"].as_str().unwrap().to_string();
    assert_eq!(s.invites.get(&invite).unwrap().devices, Vec::<String>::new());
    call(s, Path::Lan, &Method::DELETE, &format!("/api/invites/{invite}"), &admin_cookie(s), "").await;
    assert_eq!(s.rights.role(s, &user), Role::Trusted);
    let users: Vec<String> = s.kyber.users().unwrap().into_iter().map(|u| u.username).collect();
    assert!(users.contains(&user) && !users.contains(&invited));
}

/// Annoncer l'identifiant d'un autre : chacun garde sa ligne, et retirer l'un
/// ne touche pas à l'autre.
#[tokio::test]
async fn chacun_sa_ligne_dans_la_liste() {
    let st = station();
    let s = &st.s;
    let prepare = r#"{"width":1920,"height":1080,"refresh":60,"virtual_display":false,"device":{"id":"id-trusted","name":"Autre nom"}}"#;
    let (user, h, _) = redeem(s, "id-trusted").await;
    assert_eq!(call(s, Path::Lan, &Method::POST, "/api/stream/prepare", &h, prepare).await.0, StatusCode::OK);
    let live = s.activity.live().unwrap();
    assert_eq!(live.user, user);
    let (_, v) = call(s, Path::Lan, &Method::GET, "/api/devices", &admin_cookie(s), "").await;
    let rows: Vec<(&str, &str, &str)> = v["devices"].as_array().unwrap().iter().map(|d| (d["id"].as_str().unwrap(), d["name"].as_str().unwrap(), d["user"].as_str().unwrap())).collect();
    assert!(rows.contains(&("id-trusted", "trusted", "trusted")), "{rows:?}");
    assert_eq!(rows.iter().filter(|r| r.2 == user).count(), 1, "{rows:?}");
    // L'app parle toujours de son identifiant : sa session suit.
    let (_, beat) = call(s, Path::Lan, &Method::POST, "/api/stream/heartbeat", &h, r#"{"device_id":"id-trusted"}"#).await;
    assert_eq!(beat["end"], false);
    let row = live.device_id.replace('#', "%23");
    assert_eq!(call(s, Path::Lan, &Method::DELETE, &format!("/api/devices/{row}"), &admin_cookie(s), "").await.0, StatusCode::OK);
    let users: Vec<String> = s.kyber.users().unwrap().into_iter().map(|u| u.username).collect();
    assert!(users.contains(&"trusted".to_string()) && !users.contains(&user));
    assert!(s.activity.live().unwrap().end_requested);
}

/// Un compte tapé à la main, sur un appareil dont l'identifiant est pris.
#[tokio::test]
async fn un_identifiant_pris_ne_se_partage_pas() {
    let st = station();
    let s = &st.s;
    s.kyber.upsert_user("lea", PASSWORD).unwrap();
    s.rights.put(s, "lea", Role::Added, "", None, "admin").unwrap();
    let key = rights::device_key(s, "lea", "id-trusted");
    assert_ne!(key, "id-trusted");
    let prepare = r#"{"width":1920,"height":1080,"refresh":60,"virtual_display":false,"device":{"id":"id-trusted","name":"PC"}}"#;
    assert_eq!(call(s, Path::Lan, &Method::POST, "/api/stream/prepare", &basic("lea"), prepare).await.0, StatusCode::OK);
    assert_eq!(s.activity.live().unwrap().device_id, key);
    assert_eq!(rights::device_key(s, "lea", "id-trusted"), key);
    assert_eq!(rights::device_key(s, "lea", "libre"), "libre");
    // Un appareil appairé reste lui-même, quoi qu'il annonce.
    assert_eq!(rights::device_key(s, "added", "id-trusted"), "id-added");
    assert_eq!(call(s, Path::Lan, &Method::POST, "/api/stream/end", &basic("lea"), r#"{"device_id":"id-trusted"}"#).await.0, StatusCode::OK);
    assert!(s.activity.live().is_none());
}

/// Appairé de nouveau : Kyber apprend aussi que l'ancien accès ne sert plus.
#[tokio::test]
async fn l_ancien_acces_d_un_appareil_reajoute() {
    let st = station();
    let s = &st.s;
    let mut kyber = fake_kyber(&st).await;
    kyber.connect("trusted", None);
    accept(s, &ask(s, "id-trusted").await, "").await;
    assert_eq!(kyber.closed().await.0, "trusted");
    assert!(s.pending_access.is_empty() || s.pending_access.snapshot().iter().any(|e| e.account == "trusted" && !e.grant));
}

#[tokio::test]
async fn accepter_avec_un_corps_illisible() {
    let st = fresh_station();
    let id = ask(&st.s, "mac").await;
    for body in [r#"{"trust":"non"}"#, r#"{"confiance":true}"#, "{"] {
        assert_eq!(call(&st.s, Path::Lan, &Method::POST, &format!("/api/pair/accept/{id}"), &admin_cookie(&st.s), body).await.0, StatusCode::BAD_REQUEST, "{body}");
    }
    assert!(st.s.rights.accounts_of("mac").is_empty());
    // La demande attend toujours, et le premier appareil reste le premier.
    assert_eq!(accept(&st.s, &id, "").await["role"], "trusted");
}

// --- La clé de l'appareil ---------------------------------------------------------------------------------------

/// Un droit donné à l'appareil d'un compte suit la clé de cet appareil, pas
/// seulement ce que dit le jeton.
#[tokio::test]
async fn la_confiance_d_un_compte_suit_la_cle_de_l_appareil() {
    let (st, k) = station_with_accounts();
    let s = &st.s;
    let full = [Right::Session, Right::Admin];
    let settings = async |h: &HeaderMap| call(s, Path::Tunnel, &Method::GET, "/api/computer", h, "").await.0;
    assert_eq!(settings(&account(s, &k, "dev-trusted", &full)).await, StatusCode::OK);
    // Le même compte et le même appareil dans le jeton : sans la clé, ou avec une autre.
    let token = || crate::accounts::token_headers(s, &k, "acc_lea", "dev-trusted", &full);
    assert_eq!(settings(&token()).await, StatusCode::FORBIDDEN);
    let other = DeviceKey::from_seed(&[1; 32]).unwrap();
    assert_eq!(settings(&proven(token(), &other)).await, StatusCode::FORBIDDEN);
    // La preuve d'un autre jeton ne se rejoue pas.
    let mut replayed = token();
    replayed.insert(STATION_HEADER, account(s, &k, "dev-trusted", &full)[STATION_HEADER].clone());
    assert_eq!(settings(&replayed).await, StatusCode::FORBIDDEN);
    // Le bon appareil passe toujours, et Admin garde sa clé à lui.
    let entry = s.accounts.entry(&crate::accounts::entry_id("acc_lea", "dev-trusted")).unwrap();
    assert_ne!(entry.key.as_deref().and_then(kybernow_tunnel::device::code_of), Some(other.code()));
    assert_eq!(settings(&account(s, &k, "dev-trusted", &full)).await, StatusCode::OK);
    // Une app d'avant, sans clé : Admin ne peut pas en faire un appareil de confiance.
    crate::rights::caller(s, &crate::accounts::token_headers(s, &k, "acc_lea", "dev-ancien", &full)).unwrap();
    let id = format!("a-{}", crate::accounts::entry_id("acc_lea", "dev-ancien"));
    assert_eq!(rights::set_role(s, &id, Role::Trusted, None, None).unwrap_err().code, "fixed");
}

/// Aucun compte ne prend le nom d'un sujet de jeton d'Admin.
#[test]
fn les_noms_des_jetons_d_admin_sont_reserves() {
    let st = station();
    for name in [crate::api::WEB_USER, "kn-guest-1", "kn-account-x", "kn-lend-1"] {
        assert!(st.s.kyber.upsert_user(name, PASSWORD).is_err(), "{name}");
    }
    assert!(crate::pairing::account_name("kn-admin-web", &[]).starts_with("appareil-"));
}

// --- Seconde relecture ------------------------------------------------------------------------------------

fn subject(v: &Value, id: &str) -> Value {
    let list = if v["subjects"].is_array() { &v["subjects"] } else { &v["devices"] };
    list.as_array().unwrap().iter().find(|x| x["id"] == id).unwrap_or_else(|| panic!("{id} : {v}")).clone()
}

fn entry_of(device: &str) -> String {
    format!("a-{}", crate::accounts::entry_id("acc_lea", device))
}

const FULL: [Right; 2] = [Right::Session, Right::Admin];

/// Le droit va à la clé dont Admin a montré le code, ou à personne.
#[tokio::test]
async fn la_cle_donnee_est_celle_montree() {
    let (st, k) = station_with_accounts();
    let s = &st.s;
    let admin = admin_cookie(s);
    let id = entry_of("dev-neuf");
    let uri = format!("/api/rights/{id}");
    let real = || account(s, &k, "dev-neuf", &FULL);
    let other = || proven(crate::accounts::token_headers(s, &k, "acc_lea", "dev-neuf", &FULL), &DeviceKey::from_seed(&[9; 32]).unwrap());
    let give = |key: Value| {
        let (admin, uri) = (admin.clone(), uri.clone());
        async move { call(s, Path::Lan, &Method::PUT, &uri, &admin, &json!({ "role": "trusted", "key": key }).to_string()).await }
    };
    let settings = async |h: HeaderMap| call(s, Path::Tunnel, &Method::GET, "/api/computer", &h, "").await.0;
    call(s, Path::Tunnel, &Method::GET, "/api/stream/info", &real(), "").await;
    let shown = subject(&call(s, Path::Lan, &Method::GET, "/api/rights", &admin, "").await.1, &id)["key"].clone();
    assert!(shown.is_string());
    call(s, Path::Tunnel, &Method::GET, "/api/stream/info", &other(), "").await;
    for key in [shown.clone(), Value::Null] {
        let (status, v) = give(key).await;
        assert_eq!((status, v["code"].as_str()), (StatusCode::CONFLICT, Some("key_changed")));
    }
    assert_eq!((settings(other()).await, settings(real()).await), (StatusCode::FORBIDDEN, StatusCode::FORBIDDEN));
    // Vue de nouveau, comparée, donnée : à elle seule.
    call(s, Path::Tunnel, &Method::GET, "/api/stream/info", &real(), "").await;
    assert_eq!(give(shown).await.0, StatusCode::OK);
    assert_eq!((settings(other()).await, settings(real()).await), (StatusCode::FORBIDDEN, StatusCode::OK));
    // Un appareil de confiance ne donne pas ce droit-là : le code se compare dans Admin.
    let id = entry_of("dev-tiers");
    call(s, Path::Tunnel, &Method::GET, "/api/stream/info", &account(s, &k, "dev-tiers", &FULL), "").await;
    let (_, v) = call(s, Path::Lan, &Method::GET, "/api/computer/devices", &basic("trusted"), "").await;
    assert_eq!(subject(&v, &id)["can_trust"], false);
    let (_, v) = call(s, Path::Lan, &Method::PUT, &format!("/api/computer/devices/{id}"), &basic("trusted"), r#"{"role":"trusted"}"#).await;
    assert_eq!(v["code"], "admin_only");
}

/// Une autre clé sous le nom d'un appareil de confiance : Admin le dit, et
/// redonner le droit vaut pour elle.
#[tokio::test]
async fn une_cle_neuve_se_dit_dans_admin() {
    let (st, k) = station_with_accounts();
    let s = &st.s;
    let admin = admin_cookie(s);
    let id = entry_of("dev-trusted");
    let again = || proven(crate::accounts::token_headers(s, &k, "acc_lea", "dev-trusted", &FULL), &DeviceKey::from_seed(&[5; 32]).unwrap());
    let view = async || subject(&call(s, Path::Lan, &Method::GET, "/api/rights", &admin, "").await.1, &id);
    let settings = async |h: HeaderMap| call(s, Path::Lan, &Method::GET, "/api/computer", &h, "").await.0;
    assert_eq!((view().await["role"].clone(), view().await["key_changed"].clone()), (json!("trusted"), json!(false)));
    assert_eq!(settings(again()).await, StatusCode::FORBIDDEN);
    let v = view().await;
    assert_eq!((v["key_changed"].clone(), v["can_trust"].clone()), (json!(true), json!(true)));
    assert_ne!(v["role"], "trusted");
    let body = json!({ "role": "trusted", "key": v["key"] }).to_string();
    assert_eq!(call(s, Path::Lan, &Method::PUT, &format!("/api/rights/{id}"), &admin, &body).await.0, StatusCode::OK);
    assert_eq!(settings(again()).await, StatusCode::OK);
    assert_eq!(settings(account(s, &k, "dev-trusted", &FULL)).await, StatusCode::FORBIDDEN);
}

/// Retirer se peut toujours, même à une app d'avant, sans clé.
#[tokio::test]
async fn retirer_sans_cle() {
    let (st, k) = station_with_accounts();
    let s = &st.s;
    let h = || crate::accounts::token_headers(s, &k, "acc_lea", "dev-ancien", &FULL);
    assert_eq!(call(s, Path::Lan, &Method::GET, "/api/lend", &h(), "").await.0, StatusCode::OK);
    let uri = format!("/api/rights/{}", entry_of("dev-ancien"));
    assert_eq!(call(s, Path::Lan, &Method::PUT, &uri, &admin_cookie(s), r#"{"role":"added"}"#).await.0, StatusCode::OK);
    assert_eq!(call(s, Path::Lan, &Method::GET, "/api/lend", &h(), "").await.0, StatusCode::FORBIDDEN);
    assert_eq!(call(s, Path::Lan, &Method::PUT, &uri, &admin_cookie(s), r#"{"role":"trusted"}"#).await.1["code"], "fixed");
}

/// Admin redémarre seul : Kyber connaît encore le compte retiré, et le refuse toujours.
#[tokio::test]
async fn un_retrait_survit_au_redemarrage_d_admin() {
    let st = station();
    let mut kyber = fake_kyber(&st).await;
    kyber.connect("added", None);
    // Kyber sert quelqu'un d'autre : il ne redémarre pas.
    st.s.activity.begin(Some(info("id-trusted", "trusted")), "trusted", None, None);
    crate::api::revoke_device(&st.s, "id-added").await.ok().unwrap();
    assert_eq!(kyber.closed().await.0, "added");
    let st = reopen(st);
    let s = &st.s;
    s.service.start().unwrap();
    s.activity.begin(Some(info("id-trusted", "trusted")), "trusted", None, None);
    rights::hold_cuts(s).await;
    assert_eq!(kyber.closed().await.0, "added");
    let admin = admin_cookie(s);
    // « Démarrer » un Kyber en marche ne compte pas ; le redémarrer, oui.
    call(s, Path::Lan, &Method::POST, "/api/service/start", &admin, "").await;
    assert!(s.pending_access.snapshot().iter().any(|e| e.account == "added" && !e.grant));
    assert_eq!(call(s, Path::Lan, &Method::POST, "/api/service/restart", &admin, "").await.0, StatusCode::OK);
    assert!(s.pending_access.is_empty());
    assert!(reopen(st).s.pending_access.is_empty());
}

/// Admin a redémarré seul : il ne sait rien de la session en cours, Kyber si.
#[tokio::test]
async fn un_retrait_en_attente_ne_coupe_pas_une_session_qu_admin_a_oubliee() {
    let st = station();
    let mut kyber = fake_kyber(&st).await;
    st.s.activity.begin(Some(info("id-trusted", "trusted")), "trusted", None, None);
    kyber.connect("trusted", None);
    crate::api::revoke_device(&st.s, "id-added").await.ok().unwrap();
    assert_eq!(kyber.closed().await.0, "added");
    let st = reopen(st);
    let s = &st.s;
    s.service.start().unwrap();
    assert!(s.activity.live().is_none());
    assert!(!crate::api::apply_pending_access(s, None, None).await, "quelqu'un joue");
    assert_eq!(s.service.run_id().as_deref(), Some("simulé-1"));
    // La session est la sienne : elle ne se gêne pas elle-même.
    assert!(!crate::api::kyber_busy(s, Some("id-trusted")).await);
    assert!(crate::api::kyber_busy(s, Some("id-legacy")).await);
    // Une connexion restée dans la liste, sans image ni commandes, ne sert à personne.
    *kyber.sessions.lock().unwrap() = vec![json!({ "user": "legacy", "role": null, "streaming": false, "inputs": false })];
    assert!(crate::api::apply_pending_access(s, None, None).await);
    assert_eq!(s.service.run_id().as_deref(), Some("simulé-2"));
    assert!(!s.pending_access.waiting());
}

/// Ordinateur redémarré : ce Kyber a déjà lu ses comptes, inutile de le relancer.
#[tokio::test]
async fn pas_de_redemarrage_en_trop_apres_celui_de_l_ordinateur() {
    let st = station();
    let _kyber = fake_kyber(&st).await;
    st.s.activity.begin(Some(info("id-trusted", "trusted")), "trusted", None, None);
    crate::api::revoke_device(&st.s, "id-added").await.ok().unwrap();
    assert!(st.s.pending_access.waiting());
    let st = reopen(st);
    let s = &st.s;
    assert!(s.pending_access.waiting());
    // Un autre lancement que celui d'alors.
    for _ in 0..2 {
        s.service.stop().unwrap();
        s.service.start().unwrap();
    }
    assert!(crate::api::apply_pending_access(s, None, None).await);
    assert_eq!(s.service.run_id().as_deref(), Some("simulé-2"), "pas relancé");
    assert!(!s.pending_access.waiting());
}

/// Liste des retraits illisible, sans copie : Kyber relit tout, dès qu'il est libre.
#[tokio::test]
async fn une_liste_d_attente_abimee_fait_relire_les_comptes() {
    let st = station();
    let kyber = fake_kyber(&st).await;
    std::fs::write(st.dir.join(crate::access::FILE), [0u8; 32]).unwrap();
    // Admin s'arrête avant d'avoir pu le faire : il s'en souvient.
    let st = reopen(reopen(st));
    let s = &st.s;
    s.service.start().unwrap();
    kyber.connect("trusted", None);
    assert!(!crate::api::apply_pending_access(s, None, None).await);
    kyber.sessions.lock().unwrap().clear();
    assert!(crate::api::apply_pending_access(s, None, None).await);
    assert_eq!(s.service.run_id().as_deref(), Some("simulé-2"));
    let st = reopen(st);
    assert!(!st.s.pending_access.waiting());
}

/// Un compte supprimé puis recréé sous le même nom attend son accès ; l'ancien
/// mot de passe reste refusé par Kyber jusque-là.
#[tokio::test]
async fn un_compte_recree_n_est_plus_note_retire() {
    let st = station();
    let s = &st.s;
    let mut kyber = fake_kyber(&st).await;
    let admin = admin_cookie(s);
    s.activity.begin(Some(info("id-trusted", "trusted")), "trusted", None, None);
    kyber.connect("trusted", None);
    call(s, Path::Lan, &Method::DELETE, "/api/users/added", &admin, "").await;
    assert_eq!(kyber.closed().await.0, "added");
    assert!(!s.pending_access.waits_for("added"));
    assert_eq!(call(s, Path::Lan, &Method::PUT, "/api/users/added", &admin, r#"{"password":"un-autre-mot-de-passe"}"#).await.0, StatusCode::OK);
    assert!(s.pending_access.waits_for("added"));
    assert_eq!(s.rights.role(s, "added"), Role::Added);
    rights::hold_cuts(s).await;
    assert!(s.rights.held("added"));
    // Kyber a relu ses comptes : plus rien ne le tient à l'écart.
    s.activity.request_end();
    call(s, Path::Lan, &Method::POST, "/api/service/restart", &admin, "").await;
    rights::hold_cuts(s).await;
    assert!(!s.rights.held("added") && !s.pending_access.waiting());
    // Un compte neuf, lui, attend « Redémarrer » comme avant.
    call(s, Path::Lan, &Method::PUT, "/api/users/nouveau", &admin, r#"{"password":"un-autre-mot-de-passe"}"#).await;
    assert!(!s.pending_access.waiting());
}

/// Bloquer un compte qui a plusieurs appareils : le compte
/// est coupé une fois, sans rien demander à Kyber d'abord.
#[tokio::test]
async fn bloquer_un_compte_le_coupe_une_fois() {
    let (st, k) = station_with_accounts();
    let s = &st.s;
    let mut kyber = fake_kyber(&st).await;
    for device in ["dev-1", "dev-2", "dev-3"] {
        call(s, Path::Lan, &Method::GET, "/api/lend", &account(s, &k, device, &FULL), "").await;
    }
    let before = kyber.asked.load(Ordering::SeqCst);
    let uri = format!("/api/account/access/{}/block", crate::accounts::entry_id("acc_lea", "dev-1"));
    assert_eq!(call(s, Path::Lan, &Method::POST, &uri, &admin_cookie(s), r#"{"blocked":true,"account":true}"#).await.0, StatusCode::OK);
    assert_eq!(kyber.asked.load(Ordering::SeqCst), before);
    assert_eq!(kyber.closed().await.0, crate::accounts::kyber_user("acc_lea"));
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert!(kyber.closed.try_recv().is_err());
}

/// Une app qui rejoue son invitation sans s'être servie de l'accès reçu
/// reprend sa place au bout d'une minute ; un accès qui a servi garde la sienne.
#[tokio::test]
async fn une_invitation_rejouee_n_epuise_pas_ses_places() {
    let st = station();
    let s = &st.s;
    let (_, c) = call(s, Path::Lan, &Method::POST, "/api/invites", &admin_cookie(s), r#"{"name":"App Review","days":7}"#).await;
    let join = |id: &str, h: HeaderMap| {
        let body = json!({ "code": c["invite"]["code"], "password": c["password"], "device": { "id": id, "name": "Appareil" } }).to_string();
        async move { call(s, Path::Tunnel, &Method::POST, "/api/pair/invite", &h, &body).await }
    };
    let own = |v: &Value| {
        let mut h = HeaderMap::new();
        let token = base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", v["username"].as_str().unwrap(), v["password"].as_str().unwrap()));
        h.insert(header::AUTHORIZATION, format!("Basic {token}").parse().unwrap());
        h
    };
    let places = || s.invites.all()[0].devices.clone();
    let works = |h: HeaderMap| async move { call(s, Path::Tunnel, &Method::GET, "/api/stream/info", &h, "").await.0 == StatusCode::OK };
    // Donné à l'instant : une seconde demande ne le reprend pas à qui va s'en servir,
    // et n'en prend pas une autre.
    let fresh = join("ipad", HeaderMap::new()).await.1;
    s.rights.age(50);
    let (status, v) = join("ipad", HeaderMap::new()).await;
    assert_eq!((status, v["error"].as_str()), (StatusCode::TOO_MANY_REQUESTS, Some("too_many")));
    assert!((1..=10).contains(&v["retry_after"].as_u64().unwrap()));
    assert_eq!(places(), ["ipad"]);
    assert!(s.kyber.users().unwrap().iter().any(|u| u.username == fresh["username"]));
    let mut last = Value::Null;
    for _ in 0..8 {
        s.rights.age(61);
        let (status, v) = join("ipad", HeaderMap::new()).await;
        assert_eq!(status, StatusCode::OK, "{v}");
        last = v;
    }
    assert_eq!(places(), ["ipad"]);
    assert!(works(own(&last)).await);
    // Servi : une demande sans preuve entre à part, et rejoue la sienne.
    let (mut other, first) = (Value::Null, last);
    for _ in 0..4 {
        s.rights.age(61);
        other = join("ipad", HeaderMap::new()).await.1;
    }
    assert_eq!(places().len(), 2);
    assert!(works(own(&first)).await && works(own(&other)).await);
    // Chacun, avec sa preuve, retrouve sa place.
    let again = join("ipad", own(&other)).await.1;
    assert_eq!(places().len(), 2);
    assert!(works(own(&first)).await && !works(own(&other)).await && works(own(&again)).await);
    // Le nom d'un autre appareil n'est pas le sien.
    join("ipad-2", HeaderMap::new()).await;
    s.rights.age(61);
    join("ipad-2", own(&first)).await;
    assert_eq!(places().len(), 3);
    assert!(works(own(&first)).await);
}

/// Des réponses perdues, coup sur coup : les autres appareils gardent leurs
/// places, et celles jamais servies leur reviennent au bout d'une minute.
#[tokio::test]
async fn des_reponses_perdues_ne_ferment_pas_l_invitation() {
    let st = station();
    let s = &st.s;
    let (_, c) = call(s, Path::Lan, &Method::POST, "/api/invites", &admin_cookie(s), r#"{"name":"App Review","days":7}"#).await;
    let join = |id: String| {
        let body = json!({ "code": c["invite"]["code"], "password": c["password"], "device": { "id": id, "name": "Appareil" } }).to_string();
        async move { call(s, Path::Tunnel, &Method::POST, "/api/pair/invite", &HeaderMap::new(), &body).await }
    };
    let places = || s.invites.all()[0].devices.clone();
    // Arrivées ensemble : une seule place.
    let (a, b, d) = tokio::join!(join("ipad".into()), join("ipad".into()), join("ipad".into()));
    assert_eq!([a.0, b.0, d.0].iter().filter(|s| **s == StatusCode::OK).count(), 1);
    for i in 0..4 {
        assert_eq!(join(format!("autre-{i}")).await.0, StatusCode::OK);
    }
    // Pleine, et tout vient d'être donné.
    assert_eq!(join("ami".into()).await.0, StatusCode::CONFLICT);
    // Une place qui a servi reste prise ; une autre se libère, une seule.
    let used = s.rights.accounts_of("autre-0").remove(0);
    s.rights.note_used(&used);
    s.rights.age(61);
    assert_eq!(join("ami".into()).await.0, StatusCode::OK);
    let now = places();
    assert!(now.len() == 5 && now.contains(&"ami".to_string()) && now.contains(&"autre-0".to_string()), "{now:?}");
}

/// Une place d'invitation ne se remplace que par qui en prouve l'accès.
#[tokio::test]
async fn dans_une_invitation_chacun_sa_place() {
    let (st, k) = station_with_accounts();
    let s = &st.s;
    let body = r#"{"width":1920,"height":1080,"refresh":60,"virtual_display":false,"device":{"id":"ipad-1","name":"iPad de Léa"}}"#;
    assert_eq!(call(s, Path::Tunnel, &Method::POST, "/api/stream/prepare", &credentials(s, &k, Who::AccountTrusted), body).await.0, StatusCode::OK);
    let (_, c) = call(s, Path::Lan, &Method::POST, "/api/invites", &admin_cookie(s), r#"{"name":"App Review","days":7}"#).await;
    let join = |id: &str, h: HeaderMap| {
        let body = json!({ "code": c["invite"]["code"], "password": c["password"], "device": { "id": id, "name": "Appareil" } }).to_string();
        async move { call(s, Path::Tunnel, &Method::POST, "/api/pair/invite", &h, &body).await }
    };
    let exists = |v: &Value| s.kyber.users().unwrap().iter().any(|u| u.username == v["username"].as_str().unwrap());
    let (_, first) = join("ipad", HeaderMap::new()).await;
    let mut mine = HeaderMap::new();
    let token = base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", first["username"].as_str().unwrap(), first["password"].as_str().unwrap()));
    mine.insert(header::AUTHORIZATION, format!("Basic {token}").parse().unwrap());
    call(s, Path::Tunnel, &Method::GET, "/api/stream/info", &mine, "").await;
    let (status, second) = join("ipad", HeaderMap::new()).await;
    assert_eq!(status, StatusCode::OK);
    assert!(exists(&first) && exists(&second));
    // Le premier revient, avec son accès : il se remplace lui-même.
    let (_, third) = join("ipad", mine).await;
    assert!(!exists(&first) && exists(&second) && exists(&third));
    // La ligne d'un appareil de compte KyberNow reste la sienne.
    join("ipad-1", HeaderMap::new()).await;
    let row = s.activity.devices().into_iter().find(|d| d.id == "ipad-1").unwrap();
    assert_eq!((row.name.as_str(), row.user), ("iPad de Léa", crate::accounts::kyber_user("acc_lea")));
}

/// Bloquer un compte se fie à Kyber, pas à la session qu'Admin croit finie.
#[tokio::test]
async fn bloquer_un_compte_hors_de_vue() {
    for body in [("/api/account/access/{id}/block", Method::POST, r#"{"blocked":true}"#), ("/api/account", Method::PUT, r#"{"accept":false}"#)] {
        let (st, k) = station_with_accounts();
        let s = &st.s;
        let mut kyber = fake_kyber(&st).await;
        let h = credentials(s, &k, Who::AccountTrusted);
        let prepare = r#"{"width":1920,"height":1080,"refresh":60,"virtual_display":false,"device":{"id":"ipad-1","name":"iPad"}}"#;
        call(s, Path::Tunnel, &Method::POST, "/api/stream/prepare", &h, prepare).await;
        kyber.connect(&crate::accounts::kyber_user("acc_lea"), None);
        assert_eq!(call(s, Path::Lan, &Method::POST, "/api/stream/end", &h, r#"{"device_id":"ipad-1"}"#).await.0, StatusCode::OK);
        assert!(s.activity.live().is_none());
        let uri = body.0.replace("{id}", &crate::accounts::entry_id("acc_lea", "dev-trusted"));
        assert_eq!(call(s, Path::Lan, &body.1, &uri, &admin_cookie(s), body.2).await.0, StatusCode::OK);
        assert_eq!(kyber.closed().await.0, crate::accounts::kyber_user("acc_lea"), "{uri}");
    }
}

/// Registre des droits abîmé ou illisible : personne ne sait plus qui est venu
/// par une invitation, donc aucun compte Kyber ne voit les consoles de la maison
/// avant la réponse d'Admin.
#[tokio::test]
async fn sans_registre_pas_de_consoles() {
    let st = station();
    let get = |s: AppState, who: &'static str| async move { call(&s, Path::Lan, &Method::GET, "/api/consoles", &basic(who), "").await.0 };
    assert_eq!(get(st.s.clone(), "added").await, StatusCode::OK);
    std::fs::write(st.dir.join(rights::FILE), b"{ abime").unwrap();
    let st = reopen(st);
    for who in ["invited", "added", "legacy", "trusted"] {
        assert_eq!(get(st.s.clone(), who).await, StatusCode::SERVICE_UNAVAILABLE, "{who}");
    }
    st.s.settings.lock().unwrap().relay.remote_access = true;
    let beat = call(&st.s, Path::Tunnel, &Method::POST, "/api/consoles/beat", &basic("invited"), "{}").await.0;
    assert_eq!((beat, st.s.relay.console_authorized("c1")), (StatusCode::SERVICE_UNAVAILABLE, false));
    call(&st.s, Path::Lan, &Method::POST, "/api/rights/review", &admin_cookie(&st.s), r#"{"trusted":[]}"#).await;
    assert_eq!(get(st.s.clone(), "added").await, StatusCode::OK);
}

/// Admin dit que le registre était abîmé, jusqu'à ce qu'on y réponde.
#[tokio::test]
async fn un_registre_abime_se_dit_dans_admin() {
    let st = station();
    std::fs::write(st.dir.join(rights::FILE), [0u8; 32]).unwrap();
    let st = reopen(reopen(st));
    let s = &st.s;
    let admin = admin_cookie(s);
    assert_eq!(call(s, Path::Lan, &Method::GET, "/api/rights", &admin, "").await.1["notice"], "damaged");
    assert_eq!(call(s, Path::Lan, &Method::POST, "/api/rights/review", &admin, r#"{"trusted":[]}"#).await.1["notice"], Value::Null);
    assert_eq!(reopen(st).s.rights.notice(), None);
}
