//! Le relais sur le web (docs/relais.md, « Le relais sur le web ») :
//!
//! - `share.<domaine>` : l'accueil de KyberNow Share et la saisie du code (`/`),
//!   `/j/{code}`, `/assets/…` (styles, polices et logo embarqués), `/v1/codes/{code}`,
//!   `/v1/health`, `/privacy`, les journaux déposés (`/v1/journal…`, `/journal/{id}`,
//!   [`crate::journal`]) ; avec les comptes (`[accounts] enabled`), `/compte/…`
//!   ([`crate::accounts`]), seules pages en POST ; avec eux aussi `/tv`,
//!   `/v1/keys` (clé de signature des jetons), l'API des appareils
//!   (`/v1/devices/…`, `/v1/computers`, `/v1/access`, en JSON) et les textes
//!   juridiques `/conditions` et `/confidentialite` ([`crate::legal`]) ;
//! - `<id>.share.<domaine>` : mandataire HTTP/1.1 (WebSocket compris) vers
//!   Admin de la Station `<id>`, par un flux `admin_http` ;
//! - `<id>.<tls_zone>` (`station.<domaine>`) : rien ici, le TLS passe tel quel
//!   jusqu'à la Station (`crate::tcp`, flux `browser_tls`).
//!
//! Les journaux ne contiennent jamais un code (pas de chemins).

use std::convert::Infallible;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::Bytes;
use http_body_util::combinators::BoxBody;
use http_body_util::{BodyExt, Full};
use hyper::body::Incoming;
use hyper::header::{self, HeaderValue};
use hyper::service::service_fn;
use hyper::{Request, Response, StatusCode};
use hyper_util::rt::{TokioIo, TokioTimer};
use kybernow_tunnel::id;
use kybernow_tunnel::lookup::is_code;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::Mutex;

use crate::accounts::devices::{self, ApiMethod, ApiRequest};
use crate::accounts::{Accounts, web as account_web};
use crate::assets;
use crate::hub::{Hub, VERSION};
use crate::journal;
use crate::pages::{self, Lang};

type Body = BoxBody<Bytes, hyper::Error>;

/// À qui s'adresse une connexion TLS du navigateur, d'après le nom demandé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Site {
    /// `share.<domaine>` : les pages du relais.
    Relay,
    /// `<id>.share.<domaine>` : Admin de cette Station, déchiffré par le relais.
    Station(String),
    /// `<id>.<tls_zone>` : cette Station, de bout en bout (le relais ne déchiffre pas).
    Passthrough(String),
}

/// Le site d'un nom (SNI), ou `None` (connexion fermée). `zone` : la zone de
/// bout en bout (`station.<domaine>`), si elle est ouverte.
pub fn site_for(sni: Option<&str>, domain: &str, zone: Option<&str>) -> Option<Site> {
    let sni = sni?.trim_end_matches('.').to_ascii_lowercase();
    if sni == domain {
        return Some(Site::Relay);
    }
    let station = |suffix: &str| sni.strip_suffix(suffix).and_then(|l| l.strip_suffix('.')).filter(|l| id::is_station_id(l)).map(str::to_string);
    if let Some(id) = zone.and_then(station) {
        return Some(Site::Passthrough(id));
    }
    station(domain).map(Site::Station)
}

fn full(body: impl Into<Bytes>) -> Body {
    Full::new(body.into()).map_err(|never| match never {}).boxed()
}

fn html(status: StatusCode, page: String) -> Response<Body> {
    let mut r = Response::new(full(page));
    *r.status_mut() = status;
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    h.insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    // La langue vient du navigateur (ou de ?lang=) : un cache ne doit pas la mélanger.
    h.insert(header::VARY, HeaderValue::from_static("accept-language"));
    h.insert("content-security-policy", HeaderValue::from_static(PAGE_POLICY));
    r
}

/// La politique de contenu des pages : tout vient du relais (styles, polices, logo, favicon) ;
/// les images `data:` sont celles de la feuille de styles. Aucun script.
pub const PAGE_POLICY: &str = "default-src 'none'; style-src 'self'; font-src 'self'; img-src 'self'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'";

/// La politique des pages de la 0.90 sans script : tout vient du relais, et rien n'est écrit en ligne.
/// Celle de l'accueil y ajoute son script (`/assets/accueil.js`, les six cases du code), et les Stations
/// de ce relais : le formulaire du code répond par une redirection vers l'une d'elles, que `form-action`
/// vérifie aussi. `zone` : celle des certificats de bout en bout.
pub fn home_policy(domain: &str, port: u16, zone: Option<&str>) -> String {
    let port = if port == 443 { String::new() } else { format!(":{port}") };
    let zone = zone.map(|z| format!(" https://*.{z}")).unwrap_or_default();
    format!("default-src 'none'; script-src 'self'; style-src 'self'; font-src 'self'; img-src 'self'; form-action 'self' https://*.{domain}{port}{zone}; base-uri 'none'; frame-ancestors 'none'")
}

/// La politique des pages des comptes : la même, plus le script des passkeys (`/assets/passkey.js`, lot 1b).
pub const ACCOUNT_POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self'; font-src 'self'; img-src 'self'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'";

/// La politique de la page d'un journal (docs/relais.md, « Dépôt d'un journal ») : celle des pages, plus
/// son script (`/assets/journal.js`) et ses requêtes vers le relais. Rien d'un autre site.
pub const JOURNAL_POLICY: &str = "default-src 'none'; script-src 'self'; connect-src 'self'; style-src 'self'; font-src 'self'; img-src 'self'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'";

/// Un fichier de `/assets/` : l'adresse porte la version des fichiers, la réponse se garde un an.
fn asset(name: &str) -> Option<Response<Body>> {
    let asset = assets::get(name)?;
    let mut r = Response::new(full(Bytes::from_static(asset.body)));
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(asset.mime));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=31536000, immutable"));
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    Some(r)
}

fn json(status: StatusCode, value: serde_json::Value) -> Response<Body> {
    let mut r = Response::new(full(value.to_string()));
    *r.status_mut() = status;
    r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

fn redirect(location: &str) -> Response<Body> {
    let mut r = Response::new(full(Bytes::new()));
    *r.status_mut() = StatusCode::FOUND;
    if let Ok(v) = HeaderValue::from_str(location) {
        r.headers_mut().insert(header::LOCATION, v);
    }
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

fn retry_after(mut r: Response<Body>, wait: Duration) -> Response<Body> {
    let secs = wait.as_secs().max(1);
    r.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from(secs));
    r
}

/// L'origine d'une Station : `https://<id>.<domaine>[:port]`.
pub fn station_origin(id: &str, domain: &str, port: u16) -> String {
    if port == 443 { format!("https://{id}.{domain}") } else { format!("https://{id}.{domain}:{port}") }
}

/// Sert une connexion TLS du navigateur.
pub async fn serve<S>(hub: Arc<Hub>, io: S, ip: IpAddr, site: Site)
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let _guard = hub.web_guard();
    let limits = &hub.cfg.limits;
    let mut builder = hyper::server::conn::http1::Builder::new();
    builder
        .timer(TokioTimer::new())
        .header_read_timeout(Duration::from_secs(limits.header_timeout_secs))
        .max_buf_size(limits.max_header_bytes.max(8192));
    match site {
        Site::Relay => {
            let svc = service_fn(move |req| {
                let hub = hub.clone();
                async move { Ok::<_, Infallible>(with_hsts(relay_page(&hub, req, ip).await)) }
            });
            let _ = builder.serve_connection(TokioIo::new(io), svc).await;
        }
        Site::Station(station) => {
            let backend = Arc::new(Backend { station, browser: id::random_id(), ip, sender: Mutex::new(None) });
            let svc = service_fn(move |req| {
                let (hub, backend) = (hub.clone(), backend.clone());
                async move { Ok::<_, Infallible>(proxy(&hub, &backend, req).await) }
            });
            let _ = builder.serve_connection(TokioIo::new(io), svc).with_upgrades().await;
        }
        // Jamais déchiffré : `crate::tcp` fait passer ces octets tels quels jusqu'à la Station.
        Site::Passthrough(_) => {}
    }
}

/// HSTS sur les pages du relais (REL-21) : un an, sans les sous-domaines (les pages des Stations
/// passent par leur propre nom, toujours en TLS, mais ce choix-là reste à faire à part).
pub const HSTS: &str = "max-age=31536000";

fn with_hsts(mut r: Response<Body>) -> Response<Body> {
    r.headers_mut().insert(header::STRICT_TRANSPORT_SECURITY, HeaderValue::from_static(HSTS));
    r
}

async fn relay_page(hub: &Hub, req: Request<Incoming>, ip: IpAddr) -> Response<Body> {
    let lang = Lang::of_request(req.uri().query(), req.headers().get(header::ACCEPT_LANGUAGE).and_then(|v| v.to_str().ok()));
    if let Some(accounts) = &hub.accounts
        && account_web::is_account_path(req.uri().path())
    {
        return account_page(accounts.clone(), req, ip, lang).await;
    }
    // Sans les comptes : « Un autre relais… » des apps arrive ici. Une page qui le dit, et le
    // retour vers l'app avec `erreur=sans_comptes` (« Ce relais n'a pas de comptes KyberNow. »).
    if hub.accounts.is_none()
        && account_web::is_account_path(req.uri().path())
        && matches!(*req.method(), hyper::Method::GET | hyper::Method::HEAD)
    {
        let query = req.uri().query().map(account_web::parse_pairs).unwrap_or_default();
        let back = account_web::no_accounts_return(req.uri().path(), &query);
        return html(StatusCode::NOT_FOUND, pages::no_accounts(lang, back.as_deref()));
    }
    if let Some(accounts) = &hub.accounts {
        let path = req.uri().path();
        if path == kybernow_tunnel::access::KEYS_PATH && req.method() == hyper::Method::GET {
            return json(StatusCode::OK, serde_json::to_value(accounts.stations.keys.key_set()).expect("JSON"));
        }
        if devices::is_api_path(path) {
            return device_api(accounts.clone(), req, ip).await;
        }
    }
    if req.uri().path() == "/v1/journal" || req.uri().path().starts_with("/v1/journal/") {
        return journal_api(hub, req, ip).await;
    }
    if let Some(approvals) = hub.approvals.get()
        && (req.uri().path() == "/v1/appareils" || req.uri().path().starts_with("/v1/appareils/"))
    {
        return devices_api(hub, approvals.clone(), req, ip).await;
    }
    // `/gestion` : onglet « Appareils » avec les appareils approuvés, « Comptes » avec les comptes.
    if (hub.approvals.get().is_some() || hub.accounts.is_some()) && (req.uri().path() == "/gestion" || req.uri().path().starts_with("/gestion/")) {
        return gestion_page(hub, hub.approvals.get().cloned(), req, ip, lang).await;
    }
    if req.method() != hyper::Method::GET && req.method() != hyper::Method::HEAD {
        return html(StatusCode::METHOD_NOT_ALLOWED, pages::not_found(lang));
    }
    let path = req.uri().path();
    match path {
        "/" => home(StatusCode::OK, hub, lang, None, ""),
        // `accounts`, `approval`, `sso` : ce que vérifie « Un autre relais… » des apps
        // (docs/relais-prive-et-sso.md, 1).
        "/v1/health" => json(
            StatusCode::OK,
            serde_json::json!({ "ok": true, "version": VERSION, "accounts": hub.accounts.is_some(), "approval": hub.approvals.get().is_some(),
                "sso": hub.accounts.as_ref().map(|a| a.sso.names()).unwrap_or_default() }),
        ),
        // Avec les comptes, les textes juridiques du service (brouillons, lot 1b) ; sinon la page de toujours.
        "/conditions" | "/confidentialite" if hub.accounts.is_some() => {
            html(StatusCode::OK, crate::legal::page(path, lang).unwrap_or_else(|| pages::not_found(lang)))
        }
        "/privacy" | "/confidentialite" => html(StatusCode::OK, pages::privacy(lang, hub.accounts.is_some())),
        "/j" => {
            // Le formulaire de l'accueil : /j?code=123 456
            let code: String = req
                .uri()
                .query()
                .and_then(|q| q.split('&').find_map(|kv| kv.strip_prefix("code=")))
                .unwrap_or("")
                .chars()
                .filter(char::is_ascii_digit)
                .collect();
            if is_code(&code) { join(hub, &code, ip, lang) } else { home(StatusCode::BAD_REQUEST, hub, lang, Some(pages::Notice::BadCode), &code) }
        }
        _ => {
            if let Some(name) = path.strip_prefix("/assets/") {
                return asset(name).unwrap_or_else(|| html(StatusCode::NOT_FOUND, pages::not_found(lang)));
            }
            if let Some(id) = path.strip_prefix("/journal/") {
                if !journal::is_token(id) {
                    return html(StatusCode::NOT_FOUND, pages::not_found(lang));
                }
                let mut r = html(StatusCode::OK, pages::journal(lang));
                r.headers_mut().insert("content-security-policy", HeaderValue::from_static(JOURNAL_POLICY));
                return r;
            }
            if let Some(code) = path.strip_prefix("/j/") {
                let code = code.trim_end_matches('/');
                return if is_code(code) { join(hub, code, ip, lang) } else { home(StatusCode::BAD_REQUEST, hub, lang, Some(pages::Notice::BadCode), code) };
            }
            if let Some(code) = path.strip_prefix("/v1/codes/") {
                if !is_code(code) {
                    hub.metrics.lookup("bad");
                    return json(StatusCode::BAD_REQUEST, serde_json::json!({ "error": "bad_request" }));
                }
                return match hub.lookup_code(code, ip) {
                    Err(wait) => retry_after(
                        json(StatusCode::TOO_MANY_REQUESTS, serde_json::json!({ "error": "too_many", "retry_after": wait.as_secs().max(1) })),
                        wait,
                    ),
                    Ok(None) => json(StatusCode::NOT_FOUND, serde_json::json!({ "error": "unknown_code" })),
                    Ok(Some(found)) => json(StatusCode::OK, serde_json::to_value(found).expect("JSON")),
                };
            }
            html(StatusCode::NOT_FOUND, pages::not_found(lang))
        }
    }
}

/// La taille d'un formulaire des comptes.
pub const MAX_FORM_BYTES: usize = 16 * 1024;
/// Le corps d'une requête arrive dans ce temps, sinon 408 (REL-17).
pub const BODY_TIMEOUT: Duration = Duration::from_secs(10);
/// Une place dans la file des comptes se libère dans ce temps, sinon 503 (REL-17).
pub const GATE_TIMEOUT: Duration = Duration::from_secs(10);

/// L'envoi vient-il d'un autre site ? `Sec-Fetch-Site` (une Station, `<id>.<domaine>`,
/// est du même site mais pas de la même origine), sinon `Origin` (`null` est
/// accepté : avec `Referrer-Policy: no-referrer`, un formulaire de la page l'envoie).
pub fn cross_site(headers: &hyper::HeaderMap) -> bool {
    let get = |h: &str| headers.get(h).and_then(|v| v.to_str().ok());
    if let Some(site) = get("sec-fetch-site") {
        return !matches!(site, "same-origin" | "none");
    }
    match (get("origin"), get("host")) {
        (None | Some("null"), _) => false,
        (Some(origin), Some(host)) => origin != format!("https://{host}"),
        (Some(_), None) => true,
    }
}

/// `/compte/…` : la requête lue (formulaire de 16 Kio au plus), puis servie hors de l'exécuteur.
async fn account_page(accounts: Arc<Accounts>, req: Request<Incoming>, ip: IpAddr, lang: Lang) -> Response<Body> {
    let method = match *req.method() {
        hyper::Method::GET | hyper::Method::HEAD => account_web::Method::Get,
        hyper::Method::POST => account_web::Method::Post,
        _ => account_web::Method::Other,
    };
    let cross = cross_site(req.headers());
    let header = |h: header::HeaderName| req.headers().get(h).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let cookies: Vec<(String, String)> =
        req.headers().get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(account_web::parse_cookies).collect();
    let user_agent = header(header::USER_AGENT);
    let content_type = header(header::CONTENT_TYPE);
    let path = req.uri().path().to_string();
    let query = req.uri().query().map(account_web::parse_pairs).unwrap_or_default();
    let form = if method == account_web::Method::Post {
        if !content_type.starts_with("application/x-www-form-urlencoded") {
            return html(StatusCode::UNSUPPORTED_MEDIA_TYPE, pages::not_found(lang));
        }
        match tokio::time::timeout(BODY_TIMEOUT, http_body_util::Limited::new(req.into_body(), MAX_FORM_BYTES).collect()).await {
            Ok(Ok(body)) => account_web::parse_pairs(&String::from_utf8_lossy(&body.to_bytes())),
            Ok(Err(_)) => return html(StatusCode::PAYLOAD_TOO_LARGE, pages::not_found(lang)),
            Err(_) => return html(StatusCode::REQUEST_TIMEOUT, pages::relay_busy(lang, "/")),
        }
    } else {
        Vec::new()
    };
    let request = account_web::Request { method, path, query, cookies, form, ip, lang, user_agent, cross_site: cross };
    let Ok(Ok(_permit)) = tokio::time::timeout(GATE_TIMEOUT, accounts.gate.acquire()).await else {
        return html(StatusCode::SERVICE_UNAVAILABLE, pages::relay_busy(lang, "/"));
    };
    let worker = accounts.clone();
    let reply = match tokio::task::spawn_blocking(move || worker.handle(&request)).await {
        Ok(r) => r,
        Err(_) => return html(StatusCode::INTERNAL_SERVER_ERROR, pages::relay_busy(lang, "/")),
    };
    let status = StatusCode::from_u16(reply.status).unwrap_or(StatusCode::OK);
    let mut r = match (reply.location, reply.html, reply.download) {
        // L'export des données (lot 1b) : un fichier JSON à télécharger.
        (None, None, Some(file)) => {
            let mut r = Response::new(full(file.body));
            let h = r.headers_mut();
            h.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json; charset=utf-8"));
            h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
            if let Ok(v) = HeaderValue::from_str(&format!("attachment; filename=\"{}\"", file.filename)) {
                h.insert(header::CONTENT_DISPOSITION, v);
            }
            r
        }
        (Some(location), _, _) => {
            let mut r = redirect(&location);
            *r.status_mut() = StatusCode::SEE_OTHER;
            r
        }
        (None, page, _) => {
            let mut r = html(status, page.unwrap_or_default());
            r.headers_mut().insert("content-security-policy", HeaderValue::from_static(ACCOUNT_POLICY));
            r
        }
    };
    // Une page ouverte par une autre, ou qui en ouvre une, ne la tient pas.
    r.headers_mut().insert("cross-origin-opener-policy", HeaderValue::from_static("same-origin"));
    for c in reply.cookies {
        if let Ok(v) = HeaderValue::from_str(&c) {
            r.headers_mut().append(header::SET_COOKIE, v);
        }
    }
    if let Some(secs) = reply.retry_after {
        r.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from(secs));
    }
    r
}

/// L'API des appareils (`/v1/devices/…`, `/v1/computers`, `/v1/access`, `/v1/settings`) :
/// JSON de 16 Kio au plus, jeton porteur, servie hors de l'exécuteur.
async fn device_api(accounts: Arc<Accounts>, req: Request<Incoming>, ip: IpAddr) -> Response<Body> {
    let method = match *req.method() {
        hyper::Method::GET => ApiMethod::Get,
        hyper::Method::POST => ApiMethod::Post,
        hyper::Method::PUT => ApiMethod::Put,
        _ => return json(StatusCode::METHOD_NOT_ALLOWED, serde_json::json!({ "error": "method_not_allowed" })),
    };
    let bearer = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().split_once(' '))
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
        .map(|(_, token)| token.trim().to_string());
    let path = req.uri().path().to_string();
    let body = if method != ApiMethod::Get {
        match tokio::time::timeout(BODY_TIMEOUT, http_body_util::Limited::new(req.into_body(), MAX_FORM_BYTES).collect()).await {
            Err(_) => return json(StatusCode::REQUEST_TIMEOUT, serde_json::json!({ "error": "timeout" })),
            Ok(Ok(b)) => {
                let bytes = b.to_bytes();
                if bytes.iter().all(u8::is_ascii_whitespace) {
                    serde_json::Value::Null
                } else {
                    match serde_json::from_slice(&bytes) {
                        Ok(v) => v,
                        Err(_) => return json(StatusCode::BAD_REQUEST, serde_json::json!({ "error": "bad_request" })),
                    }
                }
            }
            Ok(Err(_)) => return json(StatusCode::PAYLOAD_TOO_LARGE, serde_json::json!({ "error": "too_large" })),
        }
    } else {
        serde_json::Value::Null
    };
    let request = ApiRequest { method, path, bearer, body, ip };
    // Sa propre file : les pages (et leurs calculs d'Argon2) ne retiennent pas `/v1/access` (REL-17).
    let Ok(Ok(_permit)) = tokio::time::timeout(GATE_TIMEOUT, accounts.api_gate.acquire()).await else {
        return json(StatusCode::SERVICE_UNAVAILABLE, serde_json::json!({ "error": "unavailable" }));
    };
    let worker = accounts.clone();
    let reply = match tokio::task::spawn_blocking(move || worker.api(&request)).await {
        Ok(r) => r,
        Err(_) => return json(StatusCode::INTERNAL_SERVER_ERROR, serde_json::json!({ "error": "unavailable" })),
    };
    let mut r = json(StatusCode::from_u16(reply.status).unwrap_or(StatusCode::OK), reply.body);
    if let Some(secs) = reply.retry_after {
        r.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from(secs));
    }
    r
}

/// `/v1/journal…` (docs/relais.md, « Dépôt d'un journal ») : le dépôt, l'envoi au téléphone
/// (une fois), l'état et le retrait vus par l'appareil (`x-kn-owner`). Ni identifiant ni jeton
/// dans les journaux du relais.
/// `/gestion` : la page du gestionnaire des appareils (`crate::gestion`), hors de l'exécuteur.
async fn gestion_page(hub: &Hub, approvals: Option<Arc<crate::approval::Approvals>>, req: Request<Incoming>, ip: IpAddr, lang: Lang) -> Response<Body> {
    let post = req.method() == hyper::Method::POST;
    if !post && req.method() != hyper::Method::GET && req.method() != hyper::Method::HEAD {
        return html(StatusCode::METHOD_NOT_ALLOWED, pages::not_found(lang));
    }
    let cross = cross_site(req.headers());
    let cookies: Vec<(String, String)> =
        req.headers().get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(account_web::parse_cookies).collect();
    let path = req.uri().path().to_string();
    let query = account_web::parse_pairs(req.uri().query().unwrap_or(""));
    let form = if post {
        match tokio::time::timeout(BODY_TIMEOUT, http_body_util::Limited::new(req.into_body(), MAX_FORM_BYTES).collect()).await {
            Ok(Ok(body)) => account_web::parse_pairs(&String::from_utf8_lossy(&body.to_bytes())),
            _ => return html(StatusCode::BAD_REQUEST, pages::not_found(lang)),
        }
    } else {
        Vec::new()
    };
    let cfg = hub.cfg.clone();
    let accounts = hub.accounts.clone();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or_default();
    let net = crate::gestion::Network {
        linked: hub.linked(),
        certificate: hub.certs.expires_in(),
        old_compose: crate::config::stale_compose(|k| std::env::var(k).ok()).map(|_| crate::config::COMPOSE_ONCE.to_string()),
        uptime: hub.started.elapsed().as_secs() as i64,
    };
    let reply = tokio::task::spawn_blocking(move || {
        let r = crate::gestion::Request { post, path: &path, query: &query, form: &form, cookies: &cookies, ip, lang, cross_site: cross, now };
        crate::gestion::Gestion::global().handle(&r, &cfg.access, approvals.as_deref(), accounts.as_deref(), &net)
    })
    .await;
    let Ok(reply) = reply else { return html(StatusCode::INTERNAL_SERVER_ERROR, pages::relay_busy(lang, "/")) };
    let mut r = match (reply.location, reply.html) {
        (Some(to), _) => {
            let mut r = Response::new(full(Bytes::new()));
            *r.status_mut() = StatusCode::SEE_OTHER;
            if let Ok(v) = HeaderValue::from_str(&to) {
                r.headers_mut().insert(header::LOCATION, v);
            }
            r
        }
        (None, page) => html(StatusCode::from_u16(reply.status).unwrap_or(StatusCode::OK), page.unwrap_or_default()),
    };
    // Une page ouverte par une autre, ou qui en ouvre une, ne la tient pas.
    r.headers_mut().insert("cross-origin-opener-policy", HeaderValue::from_static("same-origin"));
    for c in reply.cookies {
        if let Ok(v) = HeaderValue::from_str(&c) {
            r.headers_mut().append(header::SET_COOKIE, v);
        }
    }
    with_hsts(r)
}

/// « Demander l'accès » (docs/relais-prive-et-sso.md, 3) : `POST /v1/appareils`
/// `{"at": <heure Unix>, "proof": {key, sig, name}}` note l'appareil en attente
/// et rend `{"code", "status"}` ; `GET /v1/appareils/<code>` rend son `status`
/// (`pending`, `accepted`, `denied`). Un relais sans appareils approuvés n'a
/// pas ces routes.
async fn devices_api(hub: &Hub, approvals: Arc<crate::approval::Approvals>, req: Request<Incoming>, ip: IpAddr) -> Response<Body> {
    use crate::approval::{Arrival, Kind};
    if let Err(wait) = hub.check_lookup_limit(ip) {
        return json(StatusCode::TOO_MANY_REQUESTS, serde_json::json!({ "error": "too_many", "retry_after": wait.as_secs().max(1) }));
    }
    let bad = || json(StatusCode::BAD_REQUEST, serde_json::json!({ "error": "bad_request" }));
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or_default();
    let path = req.uri().path().to_string();
    if let Some(code) = path.strip_prefix("/v1/appareils/") {
        let Some(code) = kybernow_tunnel::device::normalize_code(code) else { return bad() };
        return match tokio::task::spawn_blocking(move || approvals.status(&code)).await {
            Ok(Ok(Some(s))) => json(StatusCode::OK, serde_json::json!({ "status": s.as_str() })),
            Ok(Ok(None)) => json(StatusCode::NOT_FOUND, serde_json::json!({ "error": "unknown_device" })),
            _ => json(StatusCode::SERVICE_UNAVAILABLE, serde_json::json!({ "error": "unavailable" })),
        };
    }
    if req.method() != hyper::Method::POST {
        return json(StatusCode::METHOD_NOT_ALLOWED, serde_json::json!({ "error": "method_not_allowed" }));
    }
    // Le nom par lequel l'app a joint le relais (sans le port).
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .map(|h| h.rsplit_once(':').filter(|(_, p)| p.bytes().all(|b| b.is_ascii_digit())).map_or(h, |(h, _)| h).to_string());
    let body = match tokio::time::timeout(BODY_TIMEOUT, http_body_util::Limited::new(req.into_body(), 4096).collect()).await {
        Ok(Ok(b)) => b.to_bytes(),
        _ => return bad(),
    };
    #[derive(serde::Deserialize)]
    struct Ask {
        at: i64,
        proof: kybernow_tunnel::device::DeviceProof,
    }
    let Ok(ask) = serde_json::from_slice::<Ask>(&body) else { return bad() };
    let verified = kybernow_tunnel::device::verify_request(&ask.proof, &hub.cfg.domain, ask.at, now)
        .or_else(|| host.as_deref().and_then(|h| kybernow_tunnel::device::verify_request(&ask.proof, h, ask.at, now)));
    let Some(code) = verified else {
        return json(StatusCode::FORBIDDEN, serde_json::json!({ "error": "bad_proof" }));
    };
    let name = kybernow_tunnel::device::clean_name(&ask.proof.name);
    let ip_text = ip.to_canonical().to_string();
    let c = code.clone();
    match tokio::task::spawn_blocking(move || approvals.arrive(&Arrival { code: &c, kind: Kind::App, name: &name, version: "", ip: &ip_text }, now)).await {
        Ok(Ok((status, new))) => {
            if new {
                tracing::info!(appareil = %code, "demande d'accès d'une app (kybernow-relay appareils accepter {code})");
            }
            json(StatusCode::OK, serde_json::json!({ "code": code, "status": status.as_str() }))
        }
        _ => json(StatusCode::SERVICE_UNAVAILABLE, serde_json::json!({ "error": "unavailable" })),
    }
}

async fn journal_api(hub: &Hub, req: Request<Incoming>, ip: IpAddr) -> Response<Body> {
    let gone = || json(StatusCode::NOT_FOUND, serde_json::json!({ "error": "gone" }));
    let not_allowed = || json(StatusCode::METHOD_NOT_ALLOWED, serde_json::json!({ "error": "method_not_allowed" }));
    let path = req.uri().path().to_string();
    if path == "/v1/journal" {
        return if req.method() == hyper::Method::POST { journal_upload(hub, req, ip).await } else { not_allowed() };
    }
    let rest = &path["/v1/journal/".len()..];
    let (id, state) = match rest.strip_suffix("/state") {
        Some(id) => (id, true),
        None => (rest, false),
    };
    if !journal::is_token(id) {
        return gone();
    }
    let owner = req.headers().get("x-kn-owner").and_then(|v| v.to_str().ok()).unwrap_or("").trim().to_string();
    let now = Instant::now();
    match (req.method().clone(), state) {
        (hyper::Method::GET, false) => {
            let Some(body) = hub.journals.open(id, now) else { return gone() };
            hub.metrics.journal("opened");
            let mut r = Response::new(body.map_err(|never| match never {}).boxed());
            let h = r.headers_mut();
            h.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/octet-stream"));
            h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
            r
        }
        (hyper::Method::GET, true) => match hub.journals.state(id, &owner, now) {
            Some(s) => json(StatusCode::OK, serde_json::json!({ "state": s.as_str() })),
            None => gone(),
        },
        (hyper::Method::DELETE, false) => {
            if !hub.journals.remove(id, &owner, now) {
                return gone();
            }
            let mut r = Response::new(full(Bytes::new()));
            *r.status_mut() = StatusCode::NO_CONTENT;
            r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            r
        }
        _ => not_allowed(),
    }
}

/// `POST /v1/journal` : un dépôt `KNJ1` de 2 Mio et 64 octets au plus, 6 par heure et par adresse.
async fn journal_upload(hub: &Hub, req: Request<Incoming>, ip: IpAddr) -> Response<Body> {
    let refuse = |status: StatusCode, error: &str| json(status, serde_json::json!({ "error": error }));
    let key = crate::hub::ip_key(ip);
    let now = Instant::now();
    if let Err(wait) = hub.journals.admit(key, now) {
        hub.metrics.journal("too_many");
        return retry_after(json(StatusCode::TOO_MANY_REQUESTS, serde_json::json!({ "error": "too_many", "retry_after": wait.as_secs().max(1) })), wait);
    }
    let declared = req.headers().get(header::CONTENT_LENGTH).and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok());
    if declared.is_some_and(|n| n > journal::MAX_BYTES as u64) {
        hub.metrics.journal("too_large");
        return refuse(StatusCode::PAYLOAD_TOO_LARGE, "too_large");
    }
    let body = match tokio::time::timeout(journal::UPLOAD_TIMEOUT, http_body_util::Limited::new(req.into_body(), journal::MAX_BYTES).collect()).await {
        Err(_) => return refuse(StatusCode::REQUEST_TIMEOUT, "timeout"),
        Ok(Err(e)) if e.downcast_ref::<http_body_util::LengthLimitError>().is_some() => {
            hub.metrics.journal("too_large");
            return refuse(StatusCode::PAYLOAD_TOO_LARGE, "too_large");
        }
        Ok(Err(_)) => return refuse(StatusCode::BAD_REQUEST, "bad_request"),
        Ok(Ok(b)) => b.to_bytes(),
    };
    let len = body.len();
    match hub.journals.put(body, now) {
        Ok((id, owner)) => {
            hub.metrics.journal("stored");
            tracing::info!(taille = len, "journal déposé");
            json(StatusCode::CREATED, serde_json::json!({ "id": id, "owner": owner, "expires_in": journal::TTL.as_secs() }))
        }
        Err(journal::Refused::Full) => {
            hub.journals.refund(key, now);
            hub.metrics.journal("full");
            tracing::warn!(taille = len, "journal refusé : le relais en garde déjà autant qu'il peut");
            refuse(StatusCode::SERVICE_UNAVAILABLE, "full")
        }
        Err(journal::Refused::TooLarge) => {
            hub.metrics.journal("too_large");
            refuse(StatusCode::PAYLOAD_TOO_LARGE, "too_large")
        }
        Err(journal::Refused::BadRequest) => {
            hub.metrics.journal("bad");
            refuse(StatusCode::BAD_REQUEST, "bad_request")
        }
    }
}

/// L'accueil, avec ce que ce relais propose.
fn home(status: StatusCode, hub: &Hub, lang: Lang, notice: Option<pages::Notice>, typed: &str) -> Response<Body> {
    let offer = match &hub.accounts {
        None => pages::Home::default(),
        Some(a) => pages::Home {
            accounts: true,
            sign_up: a.mailer.is_some(),
            sso: a.sso.names().into_iter().enumerate().map(|(n, name)| (name, format!("/compte/sso/{n}?lang={}", lang.code()))).collect(),
        },
    };
    let mut r = html(status, pages::home(lang, notice, typed, &offer));
    let policy = home_policy(&hub.cfg.domain, hub.browser_port(), hub.tls_zone().as_deref());
    // Le domaine et la zone sont vérifiés au lancement (lettres, chiffres, tirets et points).
    r.headers_mut().insert("content-security-policy", HeaderValue::from_str(&policy).unwrap_or(HeaderValue::from_static(PAGE_POLICY)));
    r
}

/// Une adresse de ce site seulement : `//ailleurs` ou `/\\ailleurs` sortirait du relais.
pub fn own_path(path: &str) -> &str {
    let outside = !path.starts_with('/') || path[1..].starts_with(['/', '\\']);
    if outside { "/" } else { path }
}

/// L'adresse de « Réessayer » : la page demandée, sa requête comprise (`?join=…` : le code du partage).
/// Après un envoi, l'accueil : l'adresse d'un envoi ne se rouvre pas forcément.
pub fn retry_path(method: &hyper::Method, uri: &hyper::Uri) -> String {
    if !matches!(*method, hyper::Method::GET | hyper::Method::HEAD) {
        return "/".into();
    }
    match (own_path(uri.path()), uri.query()) {
        ("/", _) if uri.path() != "/" => "/".into(),
        (path, Some(q)) => format!("{path}?{q}"),
        (path, None) => path.into(),
    }
}

/// L'accueil du relais, vu du nom d'une Station.
fn station_home(domain: &str, port: u16) -> String {
    if port == 443 { format!("https://{domain}/") } else { format!("https://{domain}:{port}/") }
}

/// `/j/{code}` : vers la page de la Station, `/link/?join=<code>`.
fn join(hub: &Hub, code: &str, ip: IpAddr, lang: Lang) -> Response<Body> {
    match hub.lookup_code(code, ip) {
        Err(wait) => retry_after(home(StatusCode::TOO_MANY_REQUESTS, hub, lang, Some(pages::Notice::TooMany), code), wait),
        Ok(None) => home(StatusCode::NOT_FOUND, hub, lang, Some(pages::Notice::Unknown), code),
        Ok(Some(found)) if !found.online => html(StatusCode::SERVICE_UNAVAILABLE, pages::offline(lang, &format!("/j/{code}?lang={}", lang.code()), "/")),
        Ok(Some(found)) => redirect(&format!("{}/link/?join={code}", hub.browser_origin(&found.station))),
    }
}

/// La connexion d'un navigateur vers sa Station : un flux `admin_http`,
/// ouvert à la première requête et gardé tant qu'il sert.
struct Backend {
    station: String,
    browser: String,
    ip: IpAddr,
    sender: Mutex<Option<hyper::client::conn::http1::SendRequest<Incoming>>>,
}

/// Retire `Domain=` d'un `Set-Cookie` : le cookie reste à l'origine de la Station.
pub fn strip_cookie_domain(value: &str) -> String {
    value
        .split(';')
        .filter(|part| !part.trim().to_ascii_lowercase().starts_with("domain="))
        .collect::<Vec<_>>()
        .join(";")
}

fn is_upgrade(req: &Request<Incoming>) -> bool {
    req.headers().get(header::CONNECTION).and_then(|v| v.to_str().ok()).is_some_and(|v| v.to_ascii_lowercase().contains("upgrade"))
        && req.headers().contains_key(header::UPGRADE)
}

async fn proxy(hub: &Arc<Hub>, backend: &Backend, mut req: Request<Incoming>) -> Response<Body> {
    let lang = Lang::of_request(req.uri().query(), req.headers().get(header::ACCEPT_LANGUAGE).and_then(|v| v.to_str().ok()));
    // Les pages d'erreur du relais se montrent ici sous le nom de la Station : leurs fichiers, avec
    // leur version, viennent du relais ; tout le reste va à la Station.
    if let Some(name) = req.uri().path().strip_prefix("/assets/")
        && req.uri().query() == Some(&format!("v={}", assets::version()))
        && let Some(r) = asset(name)
    {
        return r;
    }
    let asked = retry_path(req.method(), req.uri());
    let home = station_home(&hub.cfg.domain, hub.browser_port());
    // L'adresse du navigateur voyage dans l'en-tête du flux, pas dans ces en-têtes.
    for h in ["x-forwarded-for", "x-forwarded-host", "x-forwarded-proto", "x-real-ip", "forwarded"] {
        req.headers_mut().remove(h);
    }
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .map(|h| h.to_string())
        .unwrap_or_else(|| format!("{}.{}", backend.station, hub.cfg.domain));
    let upgrade = is_upgrade(&req).then(|| hyper::upgrade::on(&mut req));
    let mut slot = backend.sender.lock().await;
    if slot.as_ref().is_none_or(|s| s.is_closed()) {
        *slot = None;
        let Some(stream) = hub.open_web_stream(&backend.station, &backend.browser, backend.ip, &host).await else {
            return html(StatusCode::SERVICE_UNAVAILABLE, pages::offline(lang, &asked, &home));
        };
        let counted = crate::counted::Counted::new(stream, hub.metrics.clone());
        match hyper::client::conn::http1::handshake(TokioIo::new(counted)).await {
            Ok((sender, conn)) => {
                tokio::spawn(conn.with_upgrades());
                *slot = Some(sender);
            }
            Err(_) => return html(StatusCode::BAD_GATEWAY, pages::not_answering(lang, &asked, &home)),
        }
    }
    let sender = slot.as_mut().expect("connexion à la Station");
    if sender.ready().await.is_err() {
        *slot = None;
        return html(StatusCode::BAD_GATEWAY, pages::not_answering(lang, &asked, &home));
    }
    let mut resp = match sender.send_request(req).await {
        Ok(r) => r,
        Err(_) => {
            *slot = None;
            return html(StatusCode::BAD_GATEWAY, pages::not_answering(lang, &asked, &home));
        }
    };
    let cookies: Vec<HeaderValue> = resp
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .filter_map(|v| HeaderValue::from_str(&strip_cookie_domain(v)).ok())
        .collect();
    if !cookies.is_empty() {
        resp.headers_mut().remove(header::SET_COOKIE);
        for c in cookies {
            resp.headers_mut().append(header::SET_COOKIE, c);
        }
    }
    if resp.status() == StatusCode::SWITCHING_PROTOCOLS {
        // La connexion vers la Station sert désormais au WebSocket.
        *slot = None;
        let backend_up = hyper::upgrade::on(&mut resp);
        if let Some(client_up) = upgrade {
            tokio::spawn(async move {
                if let (Ok(a), Ok(b)) = tokio::join!(client_up, backend_up) {
                    let _ = tokio::io::copy_bidirectional(&mut TokioIo::new(a), &mut TokioIo::new(b)).await;
                }
            });
        }
    }
    resp.map(|b| b.boxed())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reessayer_garde_la_requete() {
        let at = |method: hyper::Method, uri: &str| retry_path(&method, &uri.parse().unwrap());
        assert_eq!(at(hyper::Method::GET, "/link/?join=123456"), "/link/?join=123456");
        assert_eq!(at(hyper::Method::GET, "/link/"), "/link/");
        assert_eq!(at(hyper::Method::GET, "//ailleurs.test/?a=1"), "/", "jamais hors du site");
        assert_eq!(at(hyper::Method::POST, "/api/share/join?x=1"), "/", "un envoi ne se rouvre pas");
        // Échappée, et l'autre langue garde la page.
        let page = pages::offline(Lang::Fr, "/link/?join=123456&lang=fr&x=\"><img", "https://share.test/");
        assert!(page.contains("href=\"/link/?join=123456&amp;lang=fr&amp;x=&quot;&gt;&lt;img\"") && !page.contains("<img src=x") && !page.contains("\"><img"), "{page}");
        assert!(page.contains("href=\"/link/?lang=en&amp;join=123456&amp;x="), "{page}");
    }

    #[test]
    fn le_formulaire_de_l_accueil_ne_mene_qu_aux_stations() {
        let p = home_policy("share.test", 443, Some("station.share.test"));
        assert!(p.contains("form-action 'self' https://*.share.test https://*.station.share.test;"), "{p}");
        assert!(home_policy("share.test", 8443, None).contains("form-action 'self' https://*.share.test:8443;"));
    }

    #[test]
    fn hsts_sur_les_pages_du_relais() {
        let r = with_hsts(html(StatusCode::OK, String::new()));
        assert_eq!(r.headers().get(header::STRICT_TRANSPORT_SECURITY).unwrap(), "max-age=31536000");
    }

    #[test]
    fn aiguillage_par_le_nom() {
        let id = id::station_id(b"cle");
        let (d, z) = ("share.kybernow.app", Some("station.share.kybernow.app"));
        assert_eq!(site_for(Some("share.kybernow.app"), d, z), Some(Site::Relay));
        assert_eq!(site_for(Some("SHARE.kybernow.app."), d, z), Some(Site::Relay));
        assert_eq!(site_for(Some(&format!("{id}.share.kybernow.app")), d, z), Some(Site::Station(id.clone())));
        assert_eq!(site_for(Some(&format!("{id}.station.share.kybernow.app")), d, z), Some(Site::Passthrough(id.clone())));
        assert_eq!(site_for(Some(&format!("{}.Station.share.kybernow.app.", id.to_uppercase())), d, z), Some(Site::Passthrough(id.clone())));
        // Zone coupée : ce nom n'est plus servi du tout (le relais n'a pas de certificat pour lui).
        assert_eq!(site_for(Some(&format!("{id}.station.share.kybernow.app")), d, None), None);
        assert_eq!(site_for(Some("station.share.kybernow.app"), d, z), None);
        assert_eq!(site_for(Some("www.share.kybernow.app"), d, z), None);
        assert_eq!(site_for(Some(&format!("a.{id}.share.kybernow.app")), d, z), None);
        assert_eq!(site_for(Some(&format!("a.{id}.station.share.kybernow.app")), d, z), None);
        assert_eq!(site_for(Some("kybernow.app"), d, z), None);
        assert_eq!(site_for(None, d, z), None);
    }

    #[test]
    fn cookies_sans_domaine() {
        assert_eq!(
            strip_cookie_domain("kybernow_guest=abc; Path=/; Domain=share.kybernow.app; Secure; HttpOnly"),
            "kybernow_guest=abc; Path=/; Secure; HttpOnly"
        );
        assert_eq!(strip_cookie_domain("a=b;domain=.x"), "a=b");
        assert_eq!(strip_cookie_domain("a=b; SameSite=Strict"), "a=b; SameSite=Strict");
    }

    #[test]
    fn origine_d_une_station() {
        assert_eq!(station_origin("abc", "share.kybernow.app", 8443), "https://abc.share.kybernow.app:8443");
        assert_eq!(station_origin("abc", "share.kybernow.app", 443), "https://abc.share.kybernow.app");
    }

    #[test]
    fn formulaires_d_un_autre_site_refuses() {
        let headers = |pairs: &[(&'static str, &'static str)]| {
            let mut h = hyper::HeaderMap::new();
            for (k, v) in pairs {
                h.insert(*k, HeaderValue::from_static(v));
            }
            h
        };
        assert!(!cross_site(&headers(&[("sec-fetch-site", "same-origin")])));
        assert!(!cross_site(&headers(&[("sec-fetch-site", "none")])), "adresse tapée, favori");
        // Admin d'une Station (<id>.share.kybernow.app) est du même site, pas de la même origine.
        assert!(cross_site(&headers(&[("sec-fetch-site", "same-site")])));
        assert!(cross_site(&headers(&[("sec-fetch-site", "cross-site"), ("origin", "https://share.kybernow.app"), ("host", "share.kybernow.app")])));
        assert!(!cross_site(&headers(&[("origin", "https://share.kybernow.app"), ("host", "share.kybernow.app")])));
        assert!(!cross_site(&headers(&[("origin", "null"), ("host", "share.kybernow.app")])));
        assert!(cross_site(&headers(&[("origin", "https://abc.share.kybernow.app"), ("host", "share.kybernow.app")])));
        assert!(!cross_site(&headers(&[])), "sans ces en-têtes, le jeton CSRF suffit");
    }
}
