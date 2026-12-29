//! L'écran dans un navigateur, par le routeur que sert l'agent du relais (garde comprise) : les deux
//! preuves, toutes les routes, et chaque façon de couper.

use axum::body::Body;
use kybernow_tunnel::access::{Claims, Names, Signer};
use kybernow_tunnel::screen;
use kybernow_tunnel::webauthn::testing::Authenticator;
use kybernow_tunnel::{StationIdentity, StreamHeader};

use super::*;
use crate::rights_tests::fake_kyber;
use crate::routes::{Need, ROUTES};
use crate::screen_keys::{Person, Target};

const E2E: StreamKind = StreamKind::BrowserTls;
const PREPARE: &str = r#"{"width":1920,"height":1080,"refresh":60,"virtual_display":false}"#;

struct St {
    st: crate::rights_tests::Station,
    signer: Signer,
    name: String,
}

impl std::ops::Deref for St {
    type Target = AppState;
    fn deref(&self) -> &AppState {
        &self.st.s
    }
}

/// Une Station rattachée, de bout en bout, « Admin à distance » coupé.
fn station() -> St {
    let st = crate::rights_tests::station();
    let id = StationIdentity::load_or_create(&st.dir.join("relay").join("station.key")).unwrap().id().to_string();
    let name = format!("{id}.station.share.kybernow.app");
    let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
    let cert = rcgen::CertificateParams::new(vec![name.clone()]).unwrap().self_signed(&key).unwrap();
    std::fs::create_dir_all(st.dir.join("relay").join("tls")).unwrap();
    std::fs::write(st.dir.join("relay").join("tls").join("cert.pem"), format!("{}{}", key.serialize_pem(), cert.pem())).unwrap();
    let s = AppState::for_tests(st.dir.clone(), Box::new(crate::service::Simulated::default()));
    s.settings.lock().unwrap().recording.folder = Some(st.dir.join("videos"));
    s.kyber.set_jwt_secret("cle-de-test").unwrap();
    let signer = crate::accounts::attach_for_tests(&s);
    s.settings.lock().unwrap().relay.remote_access = true;
    s.relay.tls.observe(true, Some(name.clone()), true);
    assert_eq!(remote_keys::e2e_name(&s).as_deref(), Some(name.as_str()));
    let dir = st.dir.clone();
    std::mem::forget(st);
    St { st: crate::rights_tests::Station { s, dir }, signer, name }
}

struct Answer {
    status: StatusCode,
    headers: HeaderMap,
    body: String,
}

impl Answer {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or(Value::Null)
    }

    fn code(&self) -> String {
        self.json()["code"].as_str().unwrap_or_default().to_string()
    }

    /// `nom=valeur` d'un cookie posé (pas effacé).
    fn cookie(&self, name: &str) -> Option<String> {
        let all = self.headers.get_all(header::SET_COOKIE).iter().filter_map(|v| v.to_str().ok());
        all.filter(|c| c.starts_with(&format!("{name}=")) && !c.contains("Max-Age=0")).map(|c| c.split(';').next().unwrap().to_string()).next()
    }
}

struct Ask<'a> {
    kind: Option<StreamKind>,
    method: Method,
    path: &'a str,
    cookies: Vec<String>,
    body: String,
    origin: Option<String>,
    extra: HeaderMap,
    ip: [u8; 4],
}

impl St {
    fn ask<'a>(&self, method: Method, path: &'a str, cookies: &[&str], body: impl ToString) -> Ask<'a> {
        let cookies = cookies.iter().map(|c| c.to_string()).collect();
        Ask { kind: Some(E2E), method, path, cookies, body: body.to_string(), origin: Some(format!("https://{}", self.name)), extra: HeaderMap::new(), ip: [82, 1, 2, 3] }
    }

    async fn send(&self, a: Ask<'_>) -> Answer {
        let mut req = axum::http::Request::builder().method(a.method.clone()).uri(a.path).header(header::HOST, &self.name).header("x-kyber-admin", "1").header(header::CONTENT_TYPE, "application/json");
        if !a.cookies.is_empty() {
            req = req.header(header::COOKIE, a.cookies.join("; "));
        }
        if let Some(o) = a.origin.filter(|_| a.method != Method::GET) {
            // Comme un navigateur : depuis la page de la Station, il le dit aussi ainsi.
            if o == format!("https://{}", self.name) && !a.extra.contains_key("sec-fetch-site") {
                req = req.header("sec-fetch-site", "same-origin");
            }
            req = req.header(header::ORIGIN, o);
        }
        let mut req = req.body(Body::from(a.body)).unwrap();
        req.headers_mut().extend(a.extra);
        req.extensions_mut().insert(ConnectInfo(SocketAddr::from((a.ip, 50000))));
        let router = match a.kind {
            Some(kind) => {
                req.extensions_mut().insert(Via { kind, client: "c1".into() });
                crate::relay::router(self.st.s.clone())
            }
            None => axum::Router::new().merge(crate::api::router(self.st.s.clone())).fallback(crate::web).with_state(self.st.s.clone()),
        };
        let res = tower::ServiceExt::oneshot(router, req).await.unwrap();
        let (status, headers) = (res.status(), res.headers().clone());
        let body = String::from_utf8_lossy(&axum::body::to_bytes(res.into_body(), 1 << 22).await.unwrap()).into_owned();
        Answer { status, headers, body }
    }

    async fn get(&self, path: &str, cookie: &str) -> Answer {
        self.send(self.ask(Method::GET, path, &[cookie], "")).await
    }

    async fn post(&self, path: &str, cookie: &str, body: impl ToString) -> Answer {
        self.send(self.ask(Method::POST, path, &[cookie], body)).await
    }

    fn person(&self, account: &str) -> Person {
        Person { account: account.into(), name: account.into() }
    }

    /// Une clé ajoutée pour ce compte, confirmée ou non.
    fn add(&self, phone: &Authenticator, account: Option<&str>, usage: Usage, confirm: bool) -> String {
        let keys = &self.accounts.remote_keys;
        let rp = Rp { id: self.name.clone(), origin: format!("https://{}", self.name) };
        let code = keys.new_enroll(Target { person: account.map(|a| self.person(a)), usage });
        let options = keys.enroll_options(&code, &rp.id, "PC", &self.screens.keys).unwrap();
        let (client, object) = phone.create(options["challenge"].as_str().unwrap());
        let (key, target) = keys.enroll_finish(&code, &rp, &client, &object, "iPhone").unwrap();
        self.screens.keys.hold(key.clone(), target, &keys.all_ids()).unwrap();
        if confirm {
            self.screens.keys.confirm(&key.id, |k| keys.keep(k)).unwrap();
        }
        key.id
    }

    fn phone(&self) -> Authenticator {
        Authenticator::new(kybernow_tunnel::webauthn::ES256, &format!("https://{}", self.name))
    }

    fn claims(&self, account: &str, browser: &str, aim: Aim, rights: &[Right], nonce: &str) -> ScreenClaims {
        let names = Names { account: format!("Nom de {account}"), email: None, device: "Firefox".into() };
        ScreenClaims::issue("share.kybernow.app", &self.relay.id().unwrap(), account, browser, aim, &rights.iter().copied().collect(), names, nonce, now_secs())
    }

    /// Le départ : le cookie du `nonce`, et le `nonce` que lit le relais.
    async fn depart(&self) -> (String, String) {
        let r = self.get("/api/login/ecran/start?lang=fr", "").await;
        assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
        let url = r.headers[header::LOCATION].to_str().unwrap();
        assert!(url.starts_with("https://share.kybernow.app/compte/ouvrir-ecran?station="), "{url}");
        assert!(url.contains(&format!("&retour=https%3A%2F%2F{}&", self.name)));
        let nonce = url.split("nonce=").nth(1).unwrap().split('&').next().unwrap().to_string();
        (r.cookie(NONCE_COOKIE).unwrap(), nonce)
    }

    /// Jusqu'à la demande de la clé.
    async fn begin(&self, account: &str, browser: &str, rights: &[Right]) -> Answer {
        let (cookie, nonce) = self.depart().await;
        let token = screen::sign(&self.signer, &self.claims(account, browser, Aim::Open, rights, &nonce));
        self.post("/api/login/ecran", &cookie, json!({ "token": token })).await
    }

    async fn key(&self, begun: &Answer, phone: &mut Authenticator, others: &[&str]) -> Answer {
        let a = phone.get(begun.json()["challenge"].as_str().unwrap());
        let b64 = remote_keys::b64;
        let body = json!({ "id": b64(&a.credential), "client_data": b64(&a.client_data), "authenticator": b64(&a.authenticator), "signature": b64(&a.signature), "user": "" });
        let opening = begun.cookie(OPENING_COOKIE).unwrap();
        let mut cookies = vec![opening.as_str()];
        cookies.extend(others);
        self.send(self.ask(Method::POST, "/api/login/ecran/cle", &cookies, body)).await
    }

    /// Tout le parcours : le cookie de la session d'écran.
    async fn open(&self, account: &str, browser: &str, rights: &[Right], phone: &mut Authenticator) -> String {
        let begun = self.begin(account, browser, rights).await;
        assert_eq!(begun.status, StatusCode::OK, "{}", begun.body);
        let r = self.key(&begun, phone, &[]).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.body);
        r.cookie(COOKIE).unwrap()
    }

    fn id_of(&self, cookie: &str) -> String {
        self.screens.me(cookie.split_once('=').unwrap().1).expect("session").id
    }

    fn change(&self, cookie: &str, f: impl FnOnce(&mut Session)) {
        self.screens.with(&self.id_of(cookie), f).unwrap();
    }

    /// Finie, et pourquoi.
    async fn ended(&self, cookie: &str, why: &str) {
        let r = self.get("/api/ecran/session", cookie).await;
        assert_eq!((r.status, r.code().as_str()), (StatusCode::UNAUTHORIZED, why), "{}", r.body);
    }
}

/// Un passage de la veille, et tout ce qu'il a lancé.
async fn settle(s: &AppState) {
    release(s, close_due(s)).await;
}

fn ago(d: Duration) -> Instant {
    Instant::now().checked_sub(d).expect("une machine allumée depuis assez longtemps")
}

// --- Ouvrir --------------------------------------------------------------------------

#[tokio::test]
async fn deux_preuves_puis_une_session_d_ecran() {
    let s = station();
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let begun = s.begin("lea", "nav1", &[Right::Session]).await;
    assert_eq!(begun.status, StatusCode::OK, "{}", begun.body);
    assert!(begun.cookie(COOKIE).is_none(), "le jeton seul n'ouvre rien");
    assert_eq!(begun.json()["allowCredentials"].as_array().unwrap().len(), 1);
    let done = s.key(&begun, &mut phone, &[]).await;
    assert_eq!(done.status, StatusCode::OK, "{}", done.body);
    let posed = done.headers.get_all(header::SET_COOKIE).iter().map(|c| c.to_str().unwrap()).find(|c| c.starts_with(COOKIE)).unwrap().to_string();
    assert!(posed.contains("Path=/; Secure; HttpOnly; SameSite=Strict"), "{posed}");
    let cookie = done.cookie(COOKIE).unwrap();
    let v = s.get("/api/ecran/session", &cookie).await.json();
    assert_eq!((v["person"].as_str(), v["rights"][0].as_str(), v["occupant"].is_null()), (Some("Nom de lea"), Some("session"), true), "{v}");
    // Ni l'ouverture ni la clé ne servent deux fois.
    assert_eq!(s.key(&begun, &mut phone, &[]).await.code(), "expired");
    // Quitter efface tout.
    let r = s.send(s.ask(Method::DELETE, "/api/ecran/session", &[&cookie], "")).await;
    assert_eq!(r.status, StatusCode::OK);
    s.ended(&cookie, "left").await;
}

#[tokio::test]
async fn un_jeton_d_ailleurs_ou_deja_servi_est_refuse() {
    let s = station();
    s.add(&s.phone(), Some("lea"), Usage::Screen, true);
    let now = now_secs();
    let send = |cookie: String, token: String| {
        let s = &s;
        async move { s.post("/api/login/ecran", &cookie, json!({ "token": token })).await }
    };
    let good = |nonce: &str| s.claims("lea", "nav1", Aim::Open, &[Right::Session], nonce);
    // Le cookie d'un autre navigateur, ou aucun, ou retouché.
    let ((c1, n1), (c2, _)) = (s.depart().await, s.depart().await);
    let token = screen::sign(&s.signer, &good(&n1));
    assert_eq!(send(c2, token.clone()).await.code(), "expired");
    assert_eq!(send(String::new(), token.clone()).await.code(), "expired");
    assert_eq!(send(c1.replacen('.', "0.", 1), token.clone()).await.code(), "expired");
    // Le bon, une fois ; pas deux, même avec un autre jeton pour le même `nonce`.
    assert_eq!(send(c1.clone(), token.clone()).await.status, StatusCode::OK);
    assert_eq!(send(c1.clone(), token).await.code(), "expired");
    assert_eq!(send(c1, screen::sign(&s.signer, &good(&n1))).await.code(), "expired");
    // « Continuer », un jeton d'app, un jeton d'Admin, une autre clé, une autre Station.
    let (c, n) = s.depart().await;
    let mut app = Claims::issue("share.kybernow.app", &s.relay.id().unwrap(), "lea", "nav1", Right::ALL.into_iter().collect(), Names::default(), now);
    app.jti = n.clone();
    let mut admin = app.clone();
    admin.via = Some("relay".into());
    let other = Signer::from_pkcs8(&Signer::generate_pkcs8().unwrap()).unwrap();
    let mut elsewhere = good(&n);
    elsewhere.station = "autre".into();
    let bad = [
        screen::sign(&s.signer, &s.claims("lea", "nav1", Aim::Continue, &[Right::Session], &n)),
        s.signer.sign(&app),
        s.signer.sign(&admin),
        screen::sign(&other, &good(&n)),
        screen::sign(&s.signer, &elsewhere),
        String::new(),
    ];
    for token in bad {
        assert_eq!(send(c.clone(), token).await.code(), "expired");
    }
    // Sans aucun droit d'écran : Administrer seul n'ouvre rien.
    assert_eq!(s.begin("lea", "nav1", &[Right::Admin, Right::Lend]).await.code(), "no_right");
}

#[tokio::test]
async fn l_horloge_decalee_se_dit_et_ne_compte_pas_comme_un_essai() {
    let s = station();
    s.add(&s.phone(), Some("lea"), Usage::Screen, true);
    for shift in [-400i64, 400] {
        for _ in 0..LOCK_AFTER + 1 {
            let (cookie, nonce) = s.depart().await;
            let mut c = s.claims("lea", "nav1", Aim::Open, &[Right::Session], &nonce);
            (c.iat, c.exp) = ((c.iat as i64 + shift) as u64, (c.exp as i64 + shift) as u64);
            let r = s.post("/api/login/ecran", &cookie, json!({ "token": screen::sign(&s.signer, &c) })).await;
            assert_eq!(r.code(), "clock", "{shift}");
        }
    }
    assert_eq!(s.begin("lea", "nav1", &[Right::Session]).await.status, StatusCode::OK);
}

#[tokio::test]
async fn trop_d_echecs_bloquent_l_adresse_jamais_le_compte() {
    let s = station();
    s.add(&s.phone(), Some("lea"), Usage::Screen, true);
    for _ in 0..LOCK_AFTER {
        let (cookie, _) = s.depart().await;
        s.post("/api/login/ecran", &cookie, json!({ "token": "faux.jeton" })).await;
    }
    assert_eq!(s.begin("lea", "nav1", &[Right::Session]).await.status, StatusCode::TOO_MANY_REQUESTS);
    // Le même compte, d'ailleurs.
    let (cookie, nonce) = s.depart().await;
    let token = screen::sign(&s.signer, &s.claims("lea", "nav1", Aim::Open, &[Right::Session], &nonce));
    let mut a = s.ask(Method::POST, "/api/login/ecran", &[&cookie], json!({ "token": token }));
    a.ip = [82, 9, 9, 9];
    assert_eq!(s.send(a).await.status, StatusCode::OK);
    // Les apps de la première adresse ne sont pas touchées.
    assert!(s.relay.locked_for().is_none());
}

/// La clé est celle de cette personne, confirmée, et pour cet usage.
#[tokio::test]
async fn la_cle_de_quelqu_un_d_autre_n_ouvre_rien() {
    let s = station();
    let (mut lea, mut max, mut admin) = (s.phone(), s.phone(), s.phone());
    // Pas de clé, puis une clé qui attend.
    assert_eq!(s.begin("lea", "nav1", &[Right::Session]).await.code(), "no_key");
    s.add(&max, Some("max"), Usage::Screen, true);
    assert_eq!(s.begin("lea", "nav1", &[Right::Session]).await.code(), "no_key", "celle de Max ne compte pas");
    let id = s.add(&lea, Some("lea"), Usage::Screen, false);
    assert_eq!(s.begin("lea", "nav1", &[Right::Session]).await.code(), "not_confirmed");
    s.screens.keys.confirm(&id, |_| Ok(())).unwrap();
    let begun = s.begin("lea", "nav1", &[Right::Session]).await;
    assert_eq!(s.key(&begun, &mut max, &[]).await.code(), "invalid");
    // L'essai manqué ne ferme pas l'ouverture : cinq au plus.
    assert_eq!(s.key(&begun, &mut lea, &[]).await.status, StatusCode::OK);
    let begun = s.begin("lea", "nav1", &[Right::Session]).await;
    for _ in 0..KEY_TRIES {
        assert_eq!(s.key(&begun, &mut max, &[]).await.code(), "invalid");
    }
    assert_eq!(s.key(&begun, &mut lea, &[]).await.code(), "expired");
    // Une clé d'Admin sans compte n'ouvre pas l'écran ; liée sur place, elle l'ouvre, à son compte seulement.
    let id = s.add(&admin, None, Usage::Admin, true);
    assert_eq!(s.begin("zoe", "nav1", &[Right::Session]).await.code(), "no_key");
    s.screens.keys.link(&id, s.person("zoe")).unwrap();
    let mut from_elsewhere = s.begin("zoe", "nav1", &[Right::Session]).await;
    from_elsewhere = s.key(&from_elsewhere, &mut admin, &[]).await;
    assert_eq!(from_elsewhere.status, StatusCode::OK, "{}", from_elsewhere.body);
}

/// Deux personnes, ou deux usages, sur le même téléphone : des identifiants différents. Admin garde celui de
/// la Station, avec ou sans compte : la version d'avant n'en accepte pas d'autre.
#[tokio::test]
async fn un_identifiant_par_compte_et_par_usage() {
    let s = station();
    let keys = &s.accounts.remote_keys;
    let mut seen = std::collections::HashSet::new();
    for target in [
        Target { person: Some(s.person("lea")), usage: Usage::Screen },
        Target { person: Some(s.person("max")), usage: Usage::Screen },
        Target { person: None, usage: Usage::Admin },
    ] {
        let user = |t: &Target| keys.enroll_options(&keys.new_enroll(t.clone()), &s.name, "PC", &s.screens.keys).unwrap()["user"]["id"].as_str().unwrap().to_string();
        assert_eq!(user(&target), user(&target), "le même à chaque fois");
        assert!(seen.insert(user(&target)), "{target:?}");
    }
    let linked = Target { person: Some(s.person("lea")), usage: Usage::Admin };
    let options = keys.enroll_options(&keys.new_enroll(linked), &s.name, "PC", &s.screens.keys).unwrap();
    let file: Value = serde_json::from_slice(&std::fs::read(s.st.dir.join(remote_keys::FILE)).unwrap_or(b"null".to_vec())).unwrap();
    assert!(!seen.insert(options["user"]["id"].as_str().unwrap().to_string()), "le même que sans compte");
    assert!(file.is_null() || file["user"] == options["user"]["id"]);
    // Et la réponse d'un téléphone qui rend cet identifiant est acceptée, comme par la version d'avant.
    let mut phone = s.phone();
    let id = s.add(&phone, Some("lea"), Usage::Admin, true);
    let file: Value = serde_json::from_slice(&std::fs::read(s.st.dir.join(remote_keys::FILE)).unwrap()).unwrap();
    let rp = Rp { id: s.name.clone(), origin: format!("https://{}", s.name) };
    let challenge: [u8; 32] = rand::random();
    let mut a = phone.get(&remote_keys::b64(&challenge));
    a.user = remote_keys::unb64(file["user"].as_str().unwrap()).unwrap();
    assert_eq!(keys.check(&id, &rp, &challenge, &a), Ok(()));
    let mut a = phone.get(&remote_keys::b64(&challenge));
    a.user = keys.user_bytes(Some(&s.person("lea")), Usage::Screen);
    assert_eq!(keys.check(&id, &rp, &challenge, &a), Err(Refusal::Invalid), "l'identifiant de l'écran");
}

/// Une clé d'écran n'ouvre pas Admin à distance ; une clé d'Admin liée à quelqu'un ne l'ouvre qu'à lui.
#[tokio::test]
async fn une_cle_d_ecran_n_ouvre_jamais_admin() {
    let s = station();
    let keys = &s.accounts.remote_keys;
    let linked = |id: &str| s.screens.keys.linked(id);
    s.add(&s.phone(), Some("lea"), Usage::Screen, true);
    let pending = keys.begin_login("lea", "Léa");
    assert_eq!(keys.login_options(&pending, &s.name, linked).unwrap_err(), Refusal::NoKey);
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Admin, true);
    let rp = Rp { id: s.name.clone(), origin: format!("https://{}", s.name) };
    let mut try_as = |account: &str| {
        let pending = keys.begin_login(account, account);
        let all = keys.login_options(&pending, &s.name, |_| None).unwrap();
        let offered = keys.login_options(&pending, &s.name, linked).is_ok();
        (offered, keys.finish_login(&pending, &rp, &phone.get(all["challenge"].as_str().unwrap()), linked).is_ok())
    };
    assert_eq!(try_as("max"), (false, false));
    assert_eq!(try_as("lea"), (true, true));
}

// --- La garde -------------------------------------------------------------------------

/// Un corps que la route sait lire : son refus est alors un refus de droit.
fn body_for(path: &str) -> &'static str {
    match path {
        "/api/stream/prepare" | "/api/ecran/prepare" => PREPARE,
        "/api/device/challenge" => r#"{"key":"x"}"#,
        _ => "{}",
    }
}

/// Refusée avant même le droit : une demande incomplète, que la route n'a pas pu lire.
fn unread(r: &Answer) -> bool {
    matches!(r.status, StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY) && r.body.starts_with("Failed to deserialize")
}

fn denied(r: &Answer) -> bool {
    matches!(r.status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN)
}

/// Toutes les routes de la Station, avec une session d'écran, par chaque voie.
#[tokio::test]
async fn une_session_d_ecran_n_ouvre_que_ses_routes() {
    let mut passed = std::collections::BTreeSet::new();
    let mut not_read = std::collections::BTreeSet::new();
    for kind in [Some(E2E), Some(StreamKind::AdminHttp), Some(StreamKind::AdminTls), None] {
        // Une Station par poignée de routes : cent refus bloqueraient tout l'accès hors de chez soi.
        for some in ROUTES.chunks(60) {
            let s = station();
            s.settings.lock().unwrap().relay.remote_admin = true;
            let mut phone = s.phone();
            s.add(&phone, Some("lea"), Usage::Screen, true);
            for (n, route) in some.iter().enumerate() {
                // Une session neuve : `quit` finit la sienne.
                let cookie = s.open("lea", "nav1", &[Right::View, Right::Session, Right::Share], &mut phone).await;
                let uri = crate::routes::tests::sample(route.path);
                let mut a = s.ask(route.method.clone(), &uri, &[&cookie], body_for(route.path));
                (a.kind, a.ip) = (kind, [82, 5, 0, n as u8]);
                let r = s.send(a).await;
                let line = format!("{kind:?} {} {} : {} {}", route.method, route.path, r.status, r.body);
                match route.need {
                    Need::Screen if kind == Some(E2E) => {
                        assert!(!denied(&r), "devait passer : {line}");
                        passed.insert(route.path);
                    }
                    // Celles que chacun peut appeler se vérifient elles-mêmes, sans cette session.
                    Need::Open => {}
                    _ if unread(&r) => {
                        not_read.insert(route.path);
                    }
                    _ => assert!(denied(&r), "ne devait pas passer : {line}"),
                }
            }
        }
    }
    assert_eq!(passed.len(), 6, "{passed:?}");
    println!("pas lues : {not_read:?}");
    assert!(not_read.iter().all(|p| p.starts_with("/api/stream/") || p.starts_with("/api/share/") || p.starts_with("/api/local/") || p.starts_with("/api/lend/")), "{not_read:?}");
}

/// Le jeton d'écran présenté comme un jeton d'app, sur toutes les routes, par chaque voie.
#[tokio::test]
async fn un_jeton_d_ecran_n_ouvre_aucune_route() {
    let routes: Vec<_> = ROUTES.iter().filter(|r| r.need != Need::Open).collect();
    for (part, some) in routes.chunks(60).enumerate() {
        let s = station();
        s.settings.lock().unwrap().relay.remote_admin = true;
        for (n, route) in some.iter().enumerate() {
            for kind in [Some(E2E), Some(StreamKind::AdminTls), None] {
                let token = screen::sign(&s.signer, &s.claims("lea", "nav1", Aim::Open, &Right::ALL, &format!("n{part}-{n}")));
                let uri = crate::routes::tests::sample(route.path);
                let mut a = s.ask(route.method.clone(), &uri, &[], body_for(route.path));
                (a.kind, a.ip) = (kind, [82, 7, 0, n as u8]);
                a.extra.insert(header::AUTHORIZATION, format!("KyberNow {token}").parse().unwrap());
                let r = s.send(a).await;
                assert!(denied(&r) || unread(&r), "{kind:?} {} {} : {} {}", route.method, route.path, r.status, r.body);
            }
        }
        assert!(s.accounts.entries().is_empty(), "aucun appareil noté");
    }
}

/// Admin et l'écran sont sur la même origine : un navigateur a l'un ou l'autre.
#[tokio::test]
async fn admin_ou_l_ecran_jamais_les_deux() {
    let s = station();
    s.settings.lock().unwrap().relay.remote_admin = true;
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let session = s.auth.open_remote_session("Léa", true);
    let admin = format!("{}={session}", crate::auth::REMOTE_COOKIE);
    assert_eq!(s.get("/api/relay", &admin).await.status, StatusCode::OK);
    // Les routes de l'écran ne lisent pas le cookie d'Admin.
    assert_eq!(s.get("/api/ecran/session", &admin).await.status, StatusCode::UNAUTHORIZED);
    let begun = s.begin("lea", "nav1", &[Right::Session]).await;
    let done = s.key(&begun, &mut phone, &[&admin]).await;
    assert_eq!(done.status, StatusCode::OK, "{}", done.body);
    assert!(done.headers.get_all(header::SET_COOKIE).iter().any(|c| c.to_str().unwrap().starts_with(&format!("{}=;", crate::auth::REMOTE_COOKIE))));
    assert_ne!(s.get("/api/relay", &admin).await.status, StatusCode::OK, "Admin s'est fermé");
    // Avec les deux cookies, la page et Kyber sont ceux de l'écran.
    let cookie = done.cookie(COOKIE).unwrap();
    let again = format!("{}={}", crate::auth::REMOTE_COOKIE, s.auth.open_remote_session("Léa", true));
    let r = s.send(s.ask(Method::POST, "/kymux/start_mux", &[&cookie, &again], "{}")).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "l'image du navigateur, en WebSocket seulement");
    // Ouvrir Admin finit l'écran de ce navigateur.
    let mut h = HeaderMap::new();
    h.insert(header::COOKIE, cookie.parse().unwrap());
    leave(&s, &h).await;
    s.ended(&cookie, "left").await;
}

#[tokio::test]
async fn agir_demande_l_origine_de_la_station() {
    let s = station();
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let cookie = s.open("lea", "nav1", &[Right::Session], &mut phone).await;
    for origin in [None, Some("https://share.kybernow.app".to_string()), Some(format!("http://{}", s.name)), Some("null".into()), Some(format!("https://a.{}", s.name))] {
        let mut a = s.ask(Method::POST, "/api/ecran/beat", &[&cookie], "{}");
        a.origin = origin.clone();
        assert_eq!(s.send(a).await.status, StatusCode::UNAUTHORIZED, "{origin:?}");
    }
    let mut a = s.ask(Method::POST, "/api/ecran/beat", &[&cookie], "{}");
    a.extra.insert("sec-fetch-site", "same-site".parse().unwrap());
    assert_eq!(s.send(a).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(s.post("/api/ecran/beat", &cookie, "{}").await.status, StatusCode::OK);
    // Un autre nom que celui de bout en bout.
    let mut a = s.ask(Method::GET, "/api/ecran/session", &[&cookie], "");
    a.extra.insert(header::HOST, "abc.share.kybernow.app".parse().unwrap());
    assert_eq!(s.send(a).await.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn les_pages_ne_chargent_rien_et_ne_disent_pas_le_jeton() {
    let s = station();
    let r = s.get("/api/login/ecran", "").await;
    assert_eq!(r.status, StatusCode::OK);
    let policy = r.headers[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
    assert!(policy.contains("frame-ancestors 'none'") && policy.contains("default-src 'none'") && policy.contains("script-src 'sha256-"), "{policy}");
    for bad in ["http:", "https:", "eval(", "innerHTML", "localStorage", "sessionStorage", "document.cookie", "import "] {
        assert!(!SCRIPT.contains(bad), "{bad}");
    }
    assert!(SCRIPT.contains("history.replaceState(null,'',location.pathname)"), "le jeton quitte l'adresse");
    // Coupé, ou suspendu : dit pourquoi, sans partir au relais.
    s.settings.lock().unwrap().relay.remote_access = false;
    let r = s.get("/api/login/ecran/start", "").await;
    assert!(r.status == StatusCode::FORBIDDEN && !r.headers.contains_key(header::LOCATION) && r.body.contains("hors de chez vous"), "{}", r.body);
}

// --- Le bureau, et qui le tient ---------------------------------------------------------

#[tokio::test]
async fn ouvrir_quand_meme_vaut_pour_la_session_montree() {
    let s = station();
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let cookie = s.open("lea", "nav1", &[Right::Session], &mut phone).await;
    let ipad = |id: &str, name: &str| DeviceInfo { id: id.into(), name: name.into(), kind: None, os: None, app: None };
    s.activity.begin(Some(ipad("ipad", "iPad de Max")), "max", None, None);
    let r = s.post("/api/ecran/prepare", &cookie, PREPARE).await;
    assert_eq!((r.status, r.code().as_str()), (StatusCode::CONFLICT, "occupied"), "{}", r.body);
    let first = r.json()["occupant"]["id"].as_str().unwrap().to_string();
    assert_eq!(r.json()["occupant"]["name"], "iPad de Max");
    assert!(!s.activity.live().unwrap().end_requested, "rien n'est coupé sans accord");
    // L'occupant change entre la question et l'accord.
    s.activity.end("max", Some("ipad"), None);
    s.activity.begin(Some(ipad("mac", "Mac de Zoé")), "zoe", None, None);
    let with = |id: &str| {
        let mut v: Value = serde_json::from_str(PREPARE).unwrap();
        v["replace"] = json!(id);
        v
    };
    let r = s.post("/api/ecran/prepare", &cookie, with(&first)).await;
    assert_eq!((r.code().as_str(), r.json()["occupant"]["name"].as_str()), ("occupied", Some("Mac de Zoé")));
    assert!(!s.activity.live().unwrap().end_requested);
    let second = r.json()["occupant"]["id"].as_str().unwrap().to_string();
    // D'accord pour celle-là : elle rend la main, et l'écran s'ouvre.
    let state = s.st.s.clone();
    let gone = tokio::spawn(async move {
        while !state.activity.live().is_some_and(|l| l.end_requested) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        state.activity.end("zoe", Some("mac"), None);
    });
    let r = s.post("/api/ecran/prepare", &cookie, with(&second)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    gone.await.unwrap();
    let user = r.json()["kyber_token"]["user"].as_str().unwrap().to_string();
    assert!(user.starts_with(KYBER_USER) && s.activity.live().unwrap().user == user);
    // Le signe de vie rend un jeton neuf ; finir rend l'écran, la session reste.
    let beat = s.post("/api/ecran/beat", &cookie, "{}").await.json();
    assert_eq!((beat["kyber_token"]["user"].as_str(), beat["end"].as_bool()), (Some(user.as_str()), Some(false)), "{beat}");
    assert_eq!(s.post("/api/ecran/end", &cookie, "{}").await.status, StatusCode::OK);
    assert!(s.activity.live().is_none());
    assert_eq!(s.get("/api/ecran/session", &cookie).await.status, StatusCode::OK);
    // Un prêt ne se coupe jamais d'ici, même accepté.
    crate::rights_tests::lend_to(&s, "Max");
    let r = s.post("/api/ecran/prepare", &cookie, PREPARE).await;
    assert_eq!(r.code(), "lent");
    let id = r.json()["occupant"]["id"].as_str().unwrap().to_string();
    assert_eq!(s.post("/api/ecran/prepare", &cookie, with(&id)).await.code(), "lent");
    // Et le relais n'apprend ni le nom ni l'appareil.
    let said = serde_json::to_string(&status(&s)).unwrap();
    assert!(said.contains("\"lent\"") && !said.contains("Max"), "{said}");
}

#[tokio::test]
async fn regarder_seul_n_ouvre_pas_le_bureau() {
    let s = station();
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let cookie = s.open("lea", "nav1", &[Right::View], &mut phone).await;
    assert_eq!(s.post("/api/ecran/prepare", &cookie, PREPARE).await.status, StatusCode::FORBIDDEN);
    assert_eq!(s.post("/api/ecran/join", &cookie, "{}").await.status, StatusCode::FORBIDDEN);
    let r = s.post("/api/ecran/watch", &cookie, "{}").await;
    assert!(r.status != StatusCode::FORBIDDEN && r.status != StatusCode::UNAUTHORIZED, "{}", r.body);
    end(&s, &s.id_of(&cookie), End::Left).await;
    // Ouvert pour regarder, le partage se ferme avec son dernier spectateur, à part.
    let closed = async { while s.share.is_open() { tokio::time::sleep(Duration::from_millis(20)).await } };
    tokio::time::timeout(Duration::from_secs(10), closed).await.expect("encore ouvert");
    let cookie = s.open("lea", "nav2", &[Right::Share], &mut phone).await;
    assert_eq!(s.post("/api/ecran/join", &cookie, "{}").await.status, StatusCode::NOT_FOUND, "aucun partage ouvert");
    assert_eq!(s.post("/api/ecran/watch", &cookie, "{}").await.status, StatusCode::FORBIDDEN);
}

/// La place dans un partage part avec la session, et son cookie d'invité ne sert plus.
#[tokio::test]
async fn la_place_dans_un_partage_part_avec_la_session() {
    let s = station();
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let display = crate::share::ShareDisplay { id: 1, index: 1, width: 1920, height: 1080, refresh: 60, name: "E1".into() };
    s.share.open(crate::share::Origin::Local, display).unwrap();
    let cookie = s.open("lea", "nav1", &[Right::Share], &mut phone).await;
    let r = s.post("/api/ecran/join", &cookie, "{}").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let guest = r.cookie(crate::share::GUEST_COOKIE_RELAY).unwrap();
    let value = guest.split_once('=').unwrap().1;
    assert!(s.share.cookie_valid(value) && s.share.guests().len() == 1);
    // Sa propre place n'est pas « quelqu'un d'autre ».
    assert!(s.get("/api/ecran/session", &cookie).await.json()["occupant"].is_null());
    end(&s, &s.id_of(&cookie), End::Revoked).await;
    assert!(!s.share.cookie_valid(value) && s.share.guests().is_empty() && s.share.is_open());
}

// --- Couper ---------------------------------------------------------------------------

/// Chaque raison de finir, l'une après l'autre, avec le bureau ouvert ; Kyber reçoit chaque fois l'ordre.
#[tokio::test]
async fn chaque_raison_coupe_l_ecran() {
    let s = station();
    let mut kyber = fake_kyber(&s.st).await;
    let mut phone = s.phone();
    let mut key = s.add(&phone, Some("lea"), Usage::Screen, true);
    let changes: [(&str, fn(&St, &str, &str)); 9] = [
        ("silent", |s, c, _| s.change(c, |x| x.beat = ago(SILENT))),
        ("idle", |s, c, _| s.change(c, |x| x.touched = ago(IDLE))),
        ("too_long", |s, c, _| s.change(c, |x| x.opened = ago(LONGEST))),
        ("relay_lost", |s, c, _| s.change(c, |x| x.renewed = ago(RENEW_WITHIN))),
        ("closed_here", |s, _, _| assert_eq!(s.screens.keys.block_browser("nav1", "lea", true), Ok(true))),
        ("closed_here", |s, _, _| s.settings.lock().unwrap().relay.remote_access = false),
        ("closed_here", |s, _, _| s.settings.lock().unwrap().account.accept = false),
        ("suspended", |s, _, _| assert!(s.screens.keys.suspend("foreign", &["ab".into()]))),
        ("closed_here", |s, _, key| assert!(s.screens.keys.remove(key).is_some())),
    ];
    for (why, change) in changes {
        let cookie = s.open("lea", "nav1", &[Right::Session], &mut phone).await;
        let r = s.post("/api/ecran/prepare", &cookie, PREPARE).await;
        assert_eq!(r.status, StatusCode::OK, "{why} {}", r.body);
        let user = r.json()["kyber_token"]["user"].as_str().unwrap().to_string();
        tick(&s);
        assert_eq!(s.get("/api/ecran/session", &cookie).await.status, StatusCode::OK, "{why} : pas avant");
        let me = s.screens.me(cookie.split_once('=').unwrap().1).unwrap();
        change(&s, &cookie, &key);
        settle(&s).await;
        let (closed, ban) = kyber.closed().await;
        assert_eq!(closed, user, "{why}");
        assert!(ban > crate::accounts::KYBER_TOKEN_LIFETIME as u64);
        tokio::time::timeout(Duration::from_secs(1), me.ended()).await.expect("ses connexions se ferment ici");
        assert!(s.activity.live().is_none(), "{why} : l'écran et le son sont rendus");
        // Tout remis en place : la session finie ne revient pas, et dit pourquoi.
        {
            let mut st = s.settings.lock().unwrap();
            (st.relay.remote_access, st.account.accept) = (true, true);
        }
        let _ = s.screens.keys.block_browser("nav1", "lea", false);
        s.screens.keys.resume(&["ab".into()]).unwrap();
        s.screens.keys.stored_for_tests(|v| v["seen"] = json!([]));
        s.ended(&cookie, why).await;
        if !has_keys(&s) {
            key = s.add(&phone, Some("lea"), Usage::Screen, true);
        }
    }
}

/// La réponse du relais : l'accès vaut encore, baisse, ou n'existe plus.
#[tokio::test]
async fn le_relais_continue_ou_coupe() {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let s = station();
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let renew = |cookie: String, account: &'static str, browser: &'static str, rights: &'static [Right], doing: Doing| {
        let s = &s;
        async move {
            let id = s.id_of(&cookie);
            s.change(&cookie, |x| (x.doing, x.renewed) = (doing, ago(Duration::from_secs(60))));
            // Un jeton neuf à chaque fois, comme les donne le relais.
            let mut claims = s.claims(account, browser, Aim::Continue, rights, &id);
            let older = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            (claims.iat, claims.exp) = (claims.iat - older, claims.exp - older);
            let token = screen::sign(&s.signer, &claims);
            renewed(s, &ScreenAsk { id: id.clone(), account: "lea".into(), browser: "nav1".into() }, Some(&token)).await;
            s.screens.with(&id, |x| x.renewed.elapsed() < Duration::from_secs(30))
        }
    };
    let full: &[Right] = &[Right::Session];
    let c = s.open("lea", "nav1", full, &mut phone).await;
    assert_eq!(renew(c.clone(), "lea", "nav1", full, Doing::Desktop).await, Some(true));
    // Un jeton pour un autre compte ou un autre navigateur : comme pas de réponse.
    assert_eq!(renew(c.clone(), "max", "nav1", full, Doing::Desktop).await, Some(false));
    assert_eq!(renew(c.clone(), "lea", "nav2", full, Doing::Desktop).await, Some(false));
    // Regarder suffit à qui regarde, pas au bureau.
    assert_eq!(renew(c.clone(), "lea", "nav1", &[Right::View], Doing::Seat("x".into(), Right::View)).await, Some(true));
    assert_eq!(renew(c.clone(), "lea", "nav1", &[Right::View], Doing::Desktop).await, None);
    s.ended(&c, "watch_only").await;
    for (rights, doing) in [(&[][..], Doing::Nothing), (&[Right::Share][..], Doing::Desktop), (&[Right::Share][..], Doing::Seat("x".into(), Right::View))] {
        let c = s.open("lea", "nav1", full, &mut phone).await;
        assert_eq!(renew(c.clone(), "lea", "nav1", rights, doing).await, None);
        s.ended(&c, "revoked").await;
    }
    // Rien pour cette session : elle finit.
    let c = s.open("lea", "nav1", full, &mut phone).await;
    renewed(&s, &ScreenAsk { id: s.id_of(&c), account: "lea".into(), browser: "nav1".into() }, None).await;
    s.ended(&c, "revoked").await;
}

/// L'app du même compte, et un autre navigateur, restent ; un nom de Kyber par session.
#[tokio::test]
async fn couper_un_navigateur_ne_touche_que_lui() {
    let s = station();
    let mut kyber = fake_kyber(&s.st).await;
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let one = s.open("lea", "nav1", &[Right::Session], &mut phone).await;
    let two = s.open("lea", "nav2", &[Right::Session], &mut phone).await;
    let app = crate::accounts::kyber_user("lea");
    let r = s.post("/api/ecran/prepare", &one, PREPARE).await;
    let user = r.json()["kyber_token"]["user"].as_str().unwrap().to_string();
    assert_ne!(user, app);
    s.post("/api/ecran/end", &one, "{}").await;
    s.activity.begin(Some(DeviceInfo { id: "ipad".into(), name: "iPad".into(), kind: None, os: None, app: None }), &app, None, None);
    end(&s, &s.id_of(&one), End::Revoked).await;
    assert_eq!(kyber.closed().await.0, user);
    assert!(s.activity.live().is_some_and(|l| l.user == app && !l.end_requested), "l'app reste");
    assert_eq!(s.get("/api/ecran/session", &two).await.status, StatusCode::OK);
}

/// Un Kyber qui ne répond pas : la page est coupée quand même, et l'ordre repart jusqu'à ce qu'il soit pris.
#[tokio::test]
async fn un_kyber_muet_recoit_l_ordre_plus_tard() {
    let s = station();
    s.service.start().unwrap();
    let cert = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
    std::fs::write(s.kyber.tls_cert_path(), cert.cert.pem()).unwrap();
    // Un port ouvert qui raccroche : ni une réponse, ni « personne ».
    let mute = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = mute.local_addr().unwrap().port();
    s.kyber.apply(&std::collections::BTreeMap::from([("network.port".to_string(), Some(json!(port)))])).unwrap();
    let hang_up = tokio::spawn(async move { while mute.accept().await.is_ok() {} });
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let cookie = s.open("lea", "nav1", &[Right::Session], &mut phone).await;
    let r = s.post("/api/ecran/prepare", &cookie, PREPARE).await;
    let user = r.json()["kyber_token"]["user"].as_str().unwrap().to_string();
    end(&s, &s.id_of(&cookie), End::Revoked).await;
    assert!(s.activity.live().is_none());
    s.ended(&cookie, "revoked").await;
    // L'ordre est parti à part ; Kyber raccroche aussitôt.
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!s.screens.cuts.lock().unwrap()[&user].done);
    // Il revient : l'ordre lui parvient à l'essai suivant.
    hang_up.abort();
    let mut kyber = fake_kyber(&s.st).await;
    s.screens.cuts.lock().unwrap().get_mut(&user).unwrap().tried = Some(ago(CUT_RETRY));
    settle(&s).await;
    assert_eq!(kyber.closed().await.0, user);
    assert!(s.screens.cuts.lock().unwrap()[&user].done);
    // Redit tant que son dernier jeton vaut (Kyber a pu redémarrer), puis oublié.
    s.screens.cuts.lock().unwrap().get_mut(&user).unwrap().tried = Some(ago(CUT_AGAIN));
    settle(&s).await;
    assert_eq!(kyber.closed().await.0, user);
    s.screens.cuts.lock().unwrap().get_mut(&user).unwrap().until = now_secs();
    settle(&s).await;
    assert!(s.screens.cuts.lock().unwrap().is_empty());
}

/// Admin a redémarré pendant une session : Kyber la coupe, et ne touche pas aux autres.
#[tokio::test]
async fn une_session_orpheline_est_coupee() {
    let s = station();
    let mut kyber = fake_kyber(&s.st).await;
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let cookie = s.open("lea", "nav1", &[Right::Session], &mut phone).await;
    let mine = s.screens.with(&s.id_of(&cookie), |x| x.kyber_user.clone()).unwrap();
    kyber.connect(&crate::accounts::kyber_user("lea"), None);
    kyber.connect(&mine, None);
    kyber.connect(&format!("{KYBER_USER}ancienne"), None);
    sweep(&s).await;
    settle(&s).await;
    assert_eq!(kyber.closed().await.0, format!("{KYBER_USER}ancienne"));
    assert_eq!(s.screens.cuts.lock().unwrap().len(), 1);
}

/// Un Kyber qui accepte et ne répond jamais : aucune session ne l'attend pour se fermer, la veille non plus.
#[tokio::test]
async fn un_kyber_bloque_ne_retient_personne() {
    let s = station();
    s.service.start().unwrap();
    let cert = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
    std::fs::write(s.kyber.tls_cert_path(), cert.cert.pem()).unwrap();
    let stuck = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = stuck.local_addr().unwrap().port();
    s.kyber.apply(&std::collections::BTreeMap::from([("network.port".to_string(), Some(json!(port)))])).unwrap();
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let mut all = Vec::new();
    for browser in ["nav1", "nav2", "nav3", "nav4"] {
        let cookie = s.open("lea", browser, &[Right::Session], &mut phone).await;
        // Un jeton de Kyber donné : il y aura un ordre à lui passer.
        s.change(&cookie, |x| x.token_until = now_secs() + 120);
        all.push((s.screens.me(cookie.split_once('=').unwrap().1).unwrap(), cookie));
    }
    s.settings.lock().unwrap().relay.remote_access = false;
    // Sans une seule attente entre les deux : rien d'autre n'a pu tourner, Kyber n'a donc pas été attendu.
    tick(&s);
    assert!(s.screens.sessions.lock().unwrap().is_empty());
    for (me, _) in &all {
        tokio::time::timeout(Duration::ZERO, me.ended()).await.expect("déjà finie");
    }
    // Les quatre ordres partent à part.
    let sent = async {
        while s.screens.cuts.lock().unwrap().values().filter(|c| c.tried.is_some()).count() < 4 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(30), sent).await.expect("ordres pas partis");
    // La veille suivante ne les attend pas non plus, et n'envoie pas le même deux fois.
    tick(&s);
    let now = Instant::now();
    s.screens.cuts.lock().unwrap().values_mut().for_each(|c| c.tried = Some(now));
    assert!(due_cuts(&s).is_empty());
    assert_eq!(s.screens.cuts.lock().unwrap().values().filter(|c| !c.done).count(), 4);
}

/// Kyber ne se joint qu'avec le bureau ouvert ou une place prise ; et regarder ne donne que la place.
#[tokio::test]
async fn kyber_demande_une_place() {
    let s = station();
    let _kyber = fake_kyber(&s.st).await;
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let display = crate::share::ShareDisplay { id: 1, index: 1, width: 1920, height: 1080, refresh: 60, name: "E1".into() };
    s.share.open(crate::share::Origin::Local, display).unwrap();
    let kyber_paths = ["/session/login", "/kymux/start_ws", "/stop_streaming"];
    for (rights, take) in [(&[Right::View][..], "/api/ecran/watch"), (&[Right::Session][..], "/api/ecran/prepare")] {
        let cookie = s.open("lea", "nav1", rights, &mut phone).await;
        for path in kyber_paths {
            assert_eq!(s.post(path, &cookie, "{}").await.status, StatusCode::FORBIDDEN, "{path} sans place");
        }
        assert_eq!(s.get("/ws", &cookie).await.status, StatusCode::FORBIDDEN);
        let r = s.post(take, &cookie, PREPARE).await;
        let r = if r.code() == "occupied" {
            let mut again: Value = serde_json::from_str(PREPARE).unwrap();
            again["replace"] = r.json()["occupant"]["id"].clone();
            s.post(take, &cookie, again).await
        } else {
            r
        };
        assert_eq!(r.status, StatusCode::OK, "{take} {}", r.body);
        for path in kyber_paths {
            assert_eq!(s.post(path, &cookie, "{}").await.status, StatusCode::OK, "{path} avec sa place");
        }
        // Rendue, la porte se referme.
        assert_eq!(s.post("/api/ecran/end", &cookie, "{}").await.status, StatusCode::OK);
        assert_eq!(s.post("/session/login", &cookie, "{}").await.status, StatusCode::FORBIDDEN);
        end(&s, &s.id_of(&cookie), End::Left).await;
    }
}

/// Détacher l'ordinateur ne rend une clé liée à personne d'autre : elle attend un nouveau lien.
#[tokio::test]
async fn detacher_ne_donne_une_cle_a_personne() {
    let s = station();
    let keys = &s.accounts.remote_keys;
    let (mut linked, mut free) = (s.phone(), s.phone());
    let id = s.add(&linked, Some("lea"), Usage::Admin, true);
    s.add(&free, None, Usage::Admin, true);
    s.add(&s.phone(), Some("lea"), Usage::Screen, true);
    crate::accounts::detach(&s).unwrap();
    crate::accounts::attach_for_tests(&s);
    let rp = Rp { id: s.name.clone(), origin: format!("https://{}", s.name) };
    let admin = |phone: &mut Authenticator, account: &str| {
        let pending = keys.begin_login(account, account);
        let all = keys.login_options(&pending, &s.name, |_| None).unwrap();
        keys.finish_login(&pending, &rp, &phone.get(all["challenge"].as_str().unwrap()), |id| s.screens.keys.linked(id)).is_ok()
    };
    for account in ["lea", "max", ""] {
        assert!(!admin(&mut linked, account), "{account:?}");
        assert!(keys_of(&s, account, &s.name).is_empty(), "ni l'écran");
    }
    // Une clé jamais liée non plus : elle était pour les comptes d'avant.
    assert!(!admin(&mut free, "max") && !admin(&mut free, ""));
    let view = s.relay.status(&s)["remote_keys"].clone();
    assert!(view.as_array().unwrap().len() == 2 && view.as_array().unwrap().iter().all(|k| k["detached"] == true), "{view}");
    s.screens.keys.link(&id, s.person("max")).unwrap();
    assert!(admin(&mut linked, "max") && !admin(&mut linked, "lea"));
}

/// Un WebSocket relayé vers Kyber se ferme ici, dès que la session finit.
#[tokio::test]
async fn le_websocket_se_ferme_avec_la_session() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let s = station();
    let _kyber = fake_kyber(&s.st).await;
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let cookie = s.open("lea", "nav1", &[Right::Session], &mut phone).await;
    let connect = |origin: String, cookie: String| {
        let (mut page, station) = tokio::io::duplex(64 * 1024);
        let header = StreamHeader::new(E2E, "c1", "82.1.2.3".parse().unwrap(), Some(s.name.clone()));
        tokio::spawn(crate::relay::serve_http(station, crate::relay::router(s.st.s.clone()), header));
        let text = format!("GET /ws HTTP/1.1\r\nhost: {}\r\norigin: {origin}\r\ncookie: {cookie}\r\nconnection: Upgrade\r\nupgrade: websocket\r\nsec-websocket-version: 13\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n", s.name);
        async move {
            page.write_all(text.as_bytes()).await.unwrap();
            let mut buf = vec![0u8; 4096];
            let n = tokio::time::timeout(Duration::from_secs(5), page.read(&mut buf)).await.unwrap().unwrap();
            (page, String::from_utf8_lossy(&buf[..n]).into_owned())
        }
    };
    s.change(&cookie, |x| x.doing = Doing::Desktop);
    let own = format!("https://{}", s.name);
    // Une page du relais, ou sans cookie : pas de WebSocket.
    assert!(!connect("https://share.kybernow.app".into(), cookie.clone()).await.1.starts_with("HTTP/1.1 101"));
    assert!(!connect(own.clone(), "a=b".into()).await.1.starts_with("HTTP/1.1 101"));
    let (mut page, answer) = connect(own, cookie.clone()).await;
    assert!(answer.starts_with("HTTP/1.1 101"), "{answer}");
    end(&s, &s.id_of(&cookie), End::Here).await;
    let mut rest = Vec::new();
    tokio::time::timeout(Duration::from_secs(2), page.read_to_end(&mut rest)).await.expect("encore ouvert").unwrap();
}

/// Un autre appareil a pris la main : la session d'écran finit, sans le déranger.
#[tokio::test]
async fn un_autre_appareil_prend_la_main() {
    let s = station();
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let cookie = s.open("lea", "nav1", &[Right::Session], &mut phone).await;
    assert_eq!(s.post("/api/ecran/prepare", &cookie, PREPARE).await.status, StatusCode::OK);
    s.activity.drop_live(Msg::new("events.noSignal"));
    s.activity.begin(Some(DeviceInfo { id: "ipad".into(), name: "iPad".into(), kind: None, os: None, app: None }), "max", None, None);
    settle(&s).await;
    s.ended(&cookie, "replaced").await;
    assert!(s.activity.live().is_some_and(|l| l.user == "max" && !l.end_requested));
}

// --- Certificat, suspension, clés dans Admin ---------------------------------------------

#[tokio::test]
async fn le_certificat_et_la_suspension_ne_dependent_pas_d_admin_a_distance() {
    let s = station();
    assert!(!s.settings.lock().unwrap().relay.remote_admin);
    assert!(!needs_certificate(&s));
    assert_eq!(status(&s).open, "no_key");
    s.screens.want_certificate();
    assert!(needs_certificate(&s), "avant la première clé");
    *s.screens.certificate_asked.lock().unwrap() = None;
    let phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    assert!(needs_certificate(&s));
    assert_eq!(status(&s).open, "ready");
    // Le relais sait qui a une clé confirmée : ni celle qui attend, ni une clé d'Admin sans compte.
    s.add(&s.phone(), Some("max"), Usage::Screen, false);
    s.add(&s.phone(), None, Usage::Admin, true);
    assert_eq!(status(&s).accounts, Some(vec!["lea".to_string()]));
    s.add(&s.phone(), Some("zoe"), Usage::Admin, true);
    assert_eq!(status(&s).accounts, Some(vec!["lea".to_string(), "zoe".into()]));
    s.screens.keys.suspend("foreign", &["ab".into()]);
    assert_eq!(status(&s).open, "suspended");
    assert_eq!(s.get("/api/login/ecran/start", "").await.status, StatusCode::FORBIDDEN);
    // Rallumer « Admin à distance » ne la lève pas : seulement la reprise, sur place, avec le mot de passe.
    s.settings.lock().unwrap().relay.remote_admin = true;
    assert!(s.screens.keys.suspended().is_some());
    s.auth.set_password_for_tests("cheval agrafe");
    let admin = format!("{}={}", crate::auth::COOKIE, s.auth.open_session());
    let resume = |kind: Option<StreamKind>, password: &str, seen: &[&str]| {
        let mut a = s.ask(Method::POST, "/api/relay/screen/resume", &[&admin], json!({ "password": password, "certificates": seen }));
        a.kind = kind;
        a
    };
    assert_eq!(s.send(resume(None, "autre", &["ab"])).await.code(), "wrong_password");
    assert_eq!(s.send(resume(Some(E2E), "cheval agrafe", &["ab"])).await.status, StatusCode::FORBIDDEN);
    // La reprise ne vaut que pour les certificats montrés : un autre trouvé entre-temps la refuse.
    assert_eq!(view(&s)["certificates"], json!(["ab"]));
    s.screens.keys.suspend("foreign", &["cd".into()]);
    for seen in [&[][..], &["ab"][..]] {
        assert_eq!(s.send(resume(None, "cheval agrafe", seen)).await.code(), "changed", "{seen:?}");
        assert!(s.screens.keys.suspended().is_some());
    }
    assert_eq!(view(&s)["certificates"], json!(["ab", "cd"]));
    assert_eq!(s.send(resume(None, "cheval agrafe", &["ab", "cd"])).await.status, StatusCode::OK);
    assert!(s.screens.keys.suspended().is_none());
}

/// Ajouter, confirmer, lier : sur place, et jamais pendant que quelqu'un tient le clavier à distance.
#[tokio::test]
async fn les_cles_se_gerent_devant_l_ordinateur() {
    let s = station();
    let kyber = fake_kyber(&s.st).await;
    s.auth.set_password_for_tests("cheval agrafe");
    let admin = format!("{}={}", crate::auth::COOKIE, s.auth.open_session());
    let phone = s.phone();
    let waiting = s.add(&phone, Some("acc_owner"), Usage::Screen, false);
    let confirm = format!("/api/relay/keys/{waiting}/confirm");
    let lan = |path: &'static str, body: Value| {
        let mut a = s.ask(Method::POST, path, &[&admin], body);
        a.kind = None;
        a
    };
    let ask = json!({ "password": "cheval agrafe", "account": "acc_owner", "usage": "screen" });
    // Quelqu'un tient le clavier à distance : une session d'écran, par exemple.
    kyber.connect(&format!("{KYBER_USER}abc"), None);
    assert_eq!(s.send(lan("/api/relay/keys", ask.clone())).await.code(), "at_a_distance");
    let mut a = s.ask(Method::POST, &confirm, &[&admin], "{}");
    a.kind = None;
    assert_eq!(s.send(a).await.code(), "at_a_distance");
    kyber.nobody();
    assert_eq!(s.send(lan("/api/relay/keys", json!({ "account": "acc_owner", "usage": "screen" }))).await.code(), "wrong_password");
    assert_eq!(s.send(lan("/api/relay/keys", json!({ "password": "cheval agrafe", "account": "inconnu", "usage": "screen" }))).await.code(), "unknown_account");
    assert_eq!(s.send(lan("/api/relay/keys", json!({ "password": "cheval agrafe", "usage": "screen" }))).await.code(), "account_needed");
    let r = s.send(lan("/api/relay/keys", ask)).await;
    assert!(r.json()["url"].as_str().unwrap().contains("/api/login/key/add#code="), "{}", r.body);
    let mut a = s.ask(Method::POST, &confirm, &[&admin], "{}");
    a.kind = None;
    let r = s.send(a).await;
    assert_eq!(r.json()["screen"]["keys"][0]["confirmed"], true, "{}", r.body);
}

/// Une clé se donne à toute personne qui a un droit, même jamais venue ; le relais le dit.
#[tokio::test]
async fn une_cle_pour_quelqu_un_jamais_venu() {
    use kybernow_tunnel::msg::PersonWithRight;
    let (st, k) = crate::rights_tests::station_with_accounts();
    let s = &st.s;
    let h = crate::accounts::token_headers(s, &k, "acc_lea", "ipad", &[Right::Session]);
    assert!(crate::accounts::authorize(s, &h, None, kybernow_tunnel::access::Use::Reusable, false).unwrap().is_ok());
    let told = [("acc_nora", "Nora"), ("acc_lea", "Léa"), ("", "Personne")].map(|(a, n)| PersonWithRight { account: a.into(), name: n.into() });
    let names = |all: Vec<Person>| all.into_iter().map(|p| p.account).collect::<Vec<_>>();
    assert_eq!(names(crate::accounts::people_with(s, told.to_vec())), ["acc_owner", "acc_nora", "acc_lea"]);
    // Sans réponse du relais : celles que la Station connaît.
    let (known, partial) = crate::accounts::people(s).await;
    assert_eq!((names(known), partial), (["acc_owner", "acc_lea"].map(String::from).to_vec(), true));
    // Un compte sans nom : dit ici, jamais son adresse.
    let nameless = crate::accounts::people_with(s, vec![PersonWithRight { account: "acc_x".into(), name: " ".into() }]);
    assert_eq!(nameless.iter().find(|p| p.account == "acc_x").unwrap().name, "Sans nom");
    // Deux personnes du même nom, dont l'une seulement déjà venue : chacune son repère.
    let twins = crate::accounts::people_with(s, vec![PersonWithRight { account: "acc_x9".into(), name: "léa martin".into() }]);
    let label = |a: &str| twins.iter().find(|p| p.account == a).unwrap().name.clone();
    assert_eq!((label("acc_x9"), label("acc_lea")), ("léa martin · X9".into(), "Léa Martin · LEA".into()));
}

/// Une app garde ses droits à l'icône quand son compte a aussi un navigateur.
#[tokio::test]
async fn un_navigateur_ne_reduit_pas_les_droits_de_l_app() {
    let (st, k) = crate::rights_tests::station_with_accounts();
    let s = &st.s;
    let kyber = fake_kyber(&st).await;
    kyber.connect(&crate::accounts::kyber_user("acc_lea"), None);
    for device in ["dev-removed", "dev-norights"] {
        s.accounts.set_blocked(&crate::accounts::entry_id("acc_lea", device), true, false);
    }
    assert_eq!(crate::rights::at_the_desk(s, crate::rights::Doubt::Refuse).await.map_err(|m| m.text()), Ok(()));
    let web = crate::accounts::token_headers(s, &k, "acc_lea", crate::accounts::WEB_DEVICE, &[Right::Session]);
    assert!(crate::accounts::authorize(s, &web, None, kybernow_tunnel::access::Use::Reusable, false).unwrap().is_ok());
    assert_eq!(crate::rights::at_the_desk(s, crate::rights::Doubt::Refuse).await.map_err(|m| m.text()), Ok(()));
}

/// Rien de secret dans les journaux ni sur le disque.
#[tokio::test]
async fn ni_jeton_ni_cookie_sur_le_disque() {
    let s = station();
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let (nonce_cookie, nonce) = s.depart().await;
    let token = screen::sign(&s.signer, &s.claims("lea", "nav1", Aim::Open, &[Right::Session], &nonce));
    let begun = s.post("/api/login/ecran", &nonce_cookie, json!({ "token": token })).await;
    let done = s.key(&begun, &mut phone, &[]).await;
    let cookie = done.cookie(COOKIE).unwrap();
    s.post("/api/ecran/prepare", &cookie, PREPARE).await;
    let secrets = [token, nonce, cookie.split_once('=').unwrap().1.to_string()];
    let mut dirs = vec![s.st.dir.clone()];
    while let Some(dir) = dirs.pop() {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            if e.path().is_dir() {
                dirs.push(e.path());
                continue;
            }
            let text = String::from_utf8_lossy(&std::fs::read(e.path()).unwrap()).into_owned();
            assert!(secrets.iter().all(|x| !text.contains(x.as_str())), "{}", e.path().display());
        }
    }
}

// --- Kyber, le jeton du moment, et chaque fin de bureau ------------------------------------

/// Un WebSocket de la page vers Kyber, et la première réponse.
async fn socket(s: &St, cookie: &str) -> (tokio::io::DuplexStream, String) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let (mut page, station) = tokio::io::duplex(64 * 1024);
    let header = StreamHeader::new(E2E, "c1", "82.1.2.3".parse().unwrap(), Some(s.name.clone()));
    tokio::spawn(crate::relay::serve_http(station, crate::relay::router(s.st.s.clone()), header));
    let text = format!("GET /ws HTTP/1.1\r\nhost: {0}\r\norigin: https://{0}\r\ncookie: {cookie}\r\nconnection: Upgrade\r\nupgrade: websocket\r\nsec-websocket-version: 13\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n", s.name);
    page.write_all(text.as_bytes()).await.unwrap();
    let mut buf = vec![0u8; 4096];
    let n = tokio::time::timeout(Duration::from_secs(5), page.read(&mut buf)).await.unwrap().unwrap();
    (page, String::from_utf8_lossy(&buf[..n]).into_owned())
}

/// Fermé par la Station, vite.
async fn closed(page: &mut tokio::io::DuplexStream) -> bool {
    let mut rest = Vec::new();
    tokio::time::timeout(Duration::from_secs(3), tokio::io::AsyncReadExt::read_to_end(page, &mut rest)).await.is_ok()
}

impl St {
    /// Le bureau ouvert : le nom chez Kyber.
    async fn desk(&self, cookie: &str) -> String {
        let r = self.post("/api/ecran/prepare", cookie, PREPARE).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.body);
        r.json()["kyber_token"]["user"].as_str().unwrap().to_string()
    }

    fn user_of(&self, cookie: &str) -> String {
        self.screens.with(&self.id_of(cookie), |x| x.kyber_user.clone()).unwrap()
    }

    fn share_a_screen(&self) {
        let display = crate::share::ShareDisplay { id: 1, index: 1, width: 1920, height: 1080, refresh: 60, name: "E1".into() };
        self.share.open(crate::share::Origin::Local, display).unwrap();
    }
}

/// Kyber n'ouvre qu'avec un jeton : la Station pose celui du moment, et rien de ce que la page envoie n'y arrive.
#[tokio::test]
async fn la_station_presente_le_jeton_du_moment() {
    let s = station();
    let kyber = fake_kyber(&s.st).await;
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let cookie = s.open("lea", "nav1", &[Right::Session, Right::Share], &mut phone).await;
    let user = s.desk(&cookie).await;
    let other = crate::kyber_proxy::jwt("cle-de-test", "max", 120);
    for path in ["/session/login", "/session/renew"] {
        for sent in [None, Some(format!("Bearer {other}")), Some("Basic bWF4Om1heA==".into())] {
            let mut a = s.ask(Method::POST, path, &[&cookie], "{}");
            if let Some(sent) = &sent {
                a.extra.insert(header::AUTHORIZATION, sent.parse().unwrap());
            }
            assert_eq!(s.send(a).await.status, StatusCode::OK, "{path} {sent:?}");
        }
    }
    assert_eq!(*kyber.signed.lock().unwrap(), vec![user.clone(); 6]);
    // Pendant qu'un premier bureau se prépare, l'occupant d'avant est encore là : pas de jeton.
    s.change(&cookie, |x| (x.doing, x.token_until) = (Doing::Preparing, 0));
    assert_eq!(s.post("/session/login", &cookie, "{}").await.status, StatusCode::FORBIDDEN);
    s.change(&cookie, |x| x.doing = Doing::Desktop);
    s.post("/api/ecran/end", &cookie, "{}").await;
    // Une place dans un partage : le jeton de l'invité, avec son rôle.
    s.share_a_screen();
    assert_eq!(s.post("/api/ecran/join", &cookie, "{}").await.status, StatusCode::OK);
    assert_eq!(s.post("/session/login", &cookie, "{}").await.status, StatusCode::OK);
    assert_eq!(kyber.signed.lock().unwrap().last(), Some(&s.share.guests()[0].kyber_user()));
}

/// Rendre le bureau ferme ses connexions, coupe son nom chez Kyber, et le suivant en a un autre.
#[tokio::test]
async fn chaque_fin_de_bureau_ferme_et_change_de_nom() {
    type Change = fn(&St, &str);
    let ends: [(&str, Change); 4] = [
        ("rendu par la page", |_, _| ()),
        ("plus de signe de l'app", |s, _| s.activity.drop_live(Msg::new("events.noSignal"))),
        ("Admin demande la fin, la page ne répond pas", |s, c| {
            assert!(s.activity.request_end());
            tick(s);
            s.change(c, |x| x.asked_out = Some(ago(LEAVE_WITHIN)));
        }),
        ("la préparation suivante échoue", |s, _| s.activity.drop_live(Msg::new("events.noSignal"))),
    ];
    for (n, (what, change)) in ends.into_iter().enumerate() {
        let s = station();
        let mut kyber = fake_kyber(&s.st).await;
        let mut phone = s.phone();
        s.add(&phone, Some("lea"), Usage::Screen, true);
        let cookie = s.open("lea", "nav1", &[Right::Session, Right::View], &mut phone).await;
        let user = s.desk(&cookie).await;
        assert_eq!(s.user_of(&cookie), user);
        let (mut page, answer) = socket(&s, &cookie).await;
        assert!(answer.starts_with("HTTP/1.1 101"), "{answer}");
        change(&s, &cookie);
        match n {
            0 => assert_eq!(s.post("/api/ecran/end", &cookie, "{}").await.status, StatusCode::OK),
            3 => {
                crate::rights_tests::lend_to(&s, "Max");
                // Le refus d'avant toute préparation ne change rien ; la veille voit que le bureau est fini.
                assert_eq!(s.post("/api/ecran/prepare", &cookie, PREPARE).await.code(), "lent");
                settle(&s).await;
            }
            _ => settle(&s).await,
        }
        assert!(closed(&mut page).await, "{what} : la connexion tient encore");
        assert_eq!(kyber.closed().await.0, user, "{what}");
        assert_ne!(s.user_of(&cookie), user, "{what} : le même nom");
        assert!(s.activity.live().is_none(), "{what}");
        // La session reste, sans rien qui joigne Kyber ; le jeton d'avant est refusé, le bureau suivant s'ouvre.
        assert_eq!(s.get("/api/ecran/session", &cookie).await.status, StatusCode::OK, "{what}");
        assert_eq!(s.post("/session/login", &cookie, "{}").await.status, StatusCode::FORBIDDEN, "{what}");
        if n < 3 {
            assert_ne!(s.desk(&cookie).await, user);
            assert_eq!(s.post("/session/login", &cookie, "{}").await.status, StatusCode::OK, "{what}");
        }
    }
}

/// Rouvrir après une coupure : la personne n'est jamais prise pour quelqu'un d'autre. Bureau encore tenu,
/// déjà coupé mais pas encore rendu, puis après une nouvelle clé.
#[tokio::test]
async fn rouvrir_apres_une_coupure_ne_demande_rien() {
    let s = station();
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let cookie = s.open("lea", "nav1", &[Right::Session], &mut phone).await;
    let user = s.desk(&cookie).await;
    // La page n'a rien rendu : le même bureau.
    assert_eq!(s.desk(&cookie).await, user);
    // Coupé, et Admin le compte encore.
    s.screens.stand_down(&s.id_of(&cookie));
    assert_eq!(s.activity.live().unwrap().user, user);
    assert!(s.get("/api/ecran/session", &cookie).await.json()["occupant"].is_null());
    let at = Instant::now();
    let next = s.desk(&cookie).await;
    assert!(next != user && s.activity.live().unwrap().user == next);
    assert!(at.elapsed() < Duration::from_secs(10), "{:?}", at.elapsed());
    // La session s'est tue, et une nouvelle clé en ouvre une autre avant que tout soit rendu.
    let gone = close(&s, &s.id_of(&cookie), End::Silent).unwrap();
    assert_eq!(s.activity.live().unwrap().user, next);
    let again = s.open("lea", "nav1", &[Right::Session], &mut phone).await;
    let last = s.desk(&again).await;
    release_soon(&s, vec![gone]);
    settle(&s).await;
    assert_eq!(s.activity.live().unwrap().user, last, "la fin de l'ancienne ne touche pas la nouvelle");
}

/// Le droit baisse après un bureau rendu, et quelqu'un d'autre s'installe : rien d'avant ne reste ouvert.
#[tokio::test]
async fn rien_du_bureau_ne_reste_a_qui_regarde() {
    let s = station();
    let mut kyber = fake_kyber(&s.st).await;
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let cookie = s.open("lea", "nav1", &[Right::Session], &mut phone).await;
    let user = s.desk(&cookie).await;
    let (mut page, _) = socket(&s, &cookie).await;
    s.post("/api/ecran/end", &cookie, "{}").await;
    assert_eq!(kyber.closed().await.0, user);
    let id = s.id_of(&cookie);
    let ask = ScreenAsk { id: id.clone(), account: "lea".into(), browser: "nav1".into() };
    let token = screen::sign(&s.signer, &s.claims("lea", "nav1", Aim::Continue, &[Right::View], &id));
    renewed(&s, &ask, Some(&token)).await;
    s.share_a_screen();
    let r = s.post("/api/ecran/watch", &cookie, "{}").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert!(closed(&mut page).await);
    let me = s.screens.me(cookie.split_once('=').unwrap().1).unwrap();
    // Et rendre la place ferme aussi ses connexions.
    s.post("/api/ecran/end", &cookie, "{}").await;
    tokio::time::timeout(Duration::from_secs(1), me.ended()).await.expect("la place aussi");
}

/// Un compte venu seulement par un navigateur se bloque en entier depuis la liste des navigateurs, et se débloque de même.
#[tokio::test]
async fn un_compte_se_bloque_depuis_ses_navigateurs() {
    let s = station();
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let cookie = s.open("lea", "nav1", &[Right::Session], &mut phone).await;
    assert!(s.accounts.entries().is_empty(), "un navigateur ne compte pas parmi les apps du compte");
    let admin = format!("{}={}", crate::auth::COOKIE, s.auth.open_session());
    let block = |body: Value| {
        let mut a = s.ask(Method::POST, "/api/relay/screen/block", &[&admin], body);
        a.kind = None;
        s.send(a)
    };
    assert_eq!(block(json!({ "account": "max", "blocked": true, "whole": true })).await.status, StatusCode::NOT_FOUND);
    let r = block(json!({ "account": "lea", "blocked": true, "whole": true })).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.json()["screen"]["browsers"][0]["account_blocked"], true);
    settle(&s).await;
    s.ended(&cookie, "closed_here").await;
    // Un autre navigateur, et les apps du compte.
    assert_eq!(s.begin("lea", "nav2", &[Right::Session]).await.code(), "blocked");
    let app = crate::accounts::token_headers(&s, &s.signer, "lea", "ipad", &[Right::Session]);
    let mut a = s.ask(Method::GET, "/api/stream/info", &[], "");
    (a.kind, a.extra) = (Some(StreamKind::AdminTls), app.clone());
    assert_eq!(s.send(a).await.code(), "blocked");
    assert_eq!(block(json!({ "account": "lea", "blocked": false, "whole": true })).await.status, StatusCode::OK);
    assert_eq!(s.begin("lea", "nav1", &[Right::Session]).await.status, StatusCode::OK);
    // Un seul navigateur : l'autre reste.
    assert_eq!(block(json!({ "account": "lea", "browser": "nav1", "blocked": true })).await.status, StatusCode::OK);
    assert_eq!(s.begin("lea", "nav1", &[Right::Session]).await.code(), "blocked");
    assert_eq!(s.begin("lea", "nav2", &[Right::Session]).await.status, StatusCode::OK);
}

/// Seul ce que la personne touche repousse la fin des 30 minutes.
#[tokio::test]
async fn ouvrir_n_est_pas_un_geste() {
    let s = station();
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    s.share_a_screen();
    let cookie = s.open("lea", "nav1", &[Right::Session, Right::View, Right::Share], &mut phone).await;
    s.change(&cookie, |x| x.touched = ago(Duration::from_secs(29 * 60)));
    for path in ["/api/ecran/watch", "/api/ecran/join", "/api/ecran/prepare"] {
        s.post(path, &cookie, PREPARE).await;
        s.post("/api/ecran/end", &cookie, "{}").await;
        let left = s.post("/api/ecran/beat", &cookie, r#"{"idle":{"ms":1740000}}"#).await.json()["idle_in"].as_u64().unwrap();
        assert!(left <= 60, "{path} : encore {left} s");
    }
    // La page rechargée repart du temps déjà passé.
    assert!(s.get("/api/ecran/session", &cookie).await.json()["idle"].as_u64().unwrap() >= 29 * 60);
    let left = s.post("/api/ecran/beat", &cookie, r#"{"idle":{"ms":0}}"#).await.json()["idle_in"].as_u64().unwrap();
    assert!(left > 29 * 60, "toucher, si");
    assert!(s.get("/api/ecran/session", &cookie).await.json()["idle"].as_u64().unwrap() < 5);
}

/// Une clé déjà connue n'est jamais remplacée par un ajout, et le code montré est celui qu'Admin affiche.
#[tokio::test]
async fn un_ajout_ne_remplace_jamais_une_cle() {
    let s = station();
    let (lea, admin) = (s.phone(), s.phone());
    let id = s.add(&lea, Some("lea"), Usage::Screen, true);
    s.add(&admin, Some("lea"), Usage::Admin, true);
    let keys = &s.accounts.remote_keys;
    let add = |phone: Authenticator, usage: Usage| {
        let s = &s;
        async move {
            let code = keys.new_enroll(Target { person: Some(s.person("max")), usage });
            let o = s.post("/api/login/key/add/options", "", json!({ "code": code })).await.json();
            let (client, object) = phone.create(o["challenge"].as_str().unwrap());
            s.post("/api/login/key/add", "", json!({ "code": code, "client_data": remote_keys::b64(&client), "attestation": remote_keys::b64(&object) })).await
        }
    };
    for known in [&lea, &admin] {
        for usage in [Usage::Screen, Usage::Admin] {
            let mut same = s.phone();
            same.credential = known.credential.clone();
            assert_eq!(add(same, usage).await.code(), "invalid");
        }
    }
    assert_eq!((s.screens.keys.ids_of("lea", &s.name), s.screens.keys.ids_of("max", &s.name).len()), (vec![id], 0));
    let r = add(s.phone(), Usage::Screen).await;
    let shown = r.json()["code"].as_str().unwrap().to_string();
    assert!(matches!(r.json()["usage"].as_str(), Some("screen" | "admin")), "la page sait si elle ouvre Admin");
    let waiting = view(&s)["keys"].as_array().unwrap().iter().find(|k| k["confirmed"] == false).cloned().unwrap();
    assert_eq!((waiting["code"].as_str(), waiting["person"].as_str()), (Some(shown.as_str()), Some("max")));
}

/// Les routes d'Admin, avec une session d'écran et le cookie d'Admin de cette Station, par chaque voie du relais.
#[tokio::test]
async fn la_session_d_ecran_n_ajoute_rien_a_admin() {
    let s = station();
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let cookie = s.open("lea", "nav1", &[Right::Session], &mut phone).await;
    let admin = format!("{}={}", crate::auth::COOKIE, s.auth.open_session());
    for r in ROUTES.iter().filter(|r| matches!(r.need, Need::Admin | Need::Settings | Need::Station)) {
        let path = crate::routes::tests::sample(r.path);
        for kind in [E2E, StreamKind::AdminHttp, StreamKind::AdminTls] {
            let mut a = s.ask(r.method.clone(), &path, &[&cookie, &admin], "{}");
            a.kind = Some(kind);
            let got = s.send(a).await;
            assert!(!got.status.is_success(), "{} {path} {kind:?} : {}", r.method, got.status);
        }
    }
}

/// Une autre origine, un autre site, ou un chemin écrit autrement.
#[tokio::test]
async fn origines_et_chemins_voisins() {
    let s = station();
    let _kyber = fake_kyber(&s.st).await;
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let cookie = s.open("lea", "nav1", &[Right::Session], &mut phone).await;
    let n = &s.name;
    for origin in ["https://share.kybernow.app".to_string(), "null".into(), format!("http://{n}"), format!("https://{n}:443"), format!("https://{n}.exemple.org"), format!("https://x.{n}")] {
        let mut a = s.ask(Method::POST, "/api/ecran/prepare", &[&cookie], PREPARE);
        a.origin = Some(origin.clone());
        assert!(!s.send(a).await.status.is_success(), "{origin}");
    }
    for site in ["same-site", "cross-site", "none"] {
        let mut a = s.ask(Method::POST, "/api/ecran/prepare", &[&cookie], PREPARE);
        a.extra.insert("sec-fetch-site", site.parse().unwrap());
        assert!(!s.send(a).await.status.is_success(), "{site}");
    }
    for path in ["/api/ecran/../status", "/api/ecran/%2e%2e/status", "//api/status", "/link/../api/status", "/link/..%2fapi/status", "/API/status", "/api/ecran/session/../../status", "/session/../api/status"] {
        let v = s.get(path, &cookie).await.json();
        assert!(v["service"].is_null() && v["version"].is_null(), "{path}");
    }
}

/// La clé retirée, le navigateur bloqué ou l'accès coupé entre la demande et la réponse : rien ne reste ouvert.
#[tokio::test]
async fn un_retrait_pendant_l_ouverture_l_arrete() {
    for what in 0..3 {
        let s = station();
        let mut phone = s.phone();
        let id = s.add(&phone, Some("lea"), Usage::Screen, true);
        s.screens.keys.note_browser("nav1", "lea", "lea", "nav");
        let begun = s.begin("lea", "nav1", &[Right::Session]).await;
        match what {
            0 => drop(s.screens.keys.remove(&id)),
            1 => drop(s.screens.keys.block_browser("nav1", "lea", true)),
            _ => s.settings.lock().unwrap().relay.remote_access = false,
        }
        s.key(&begun, &mut phone, &[]).await;
        settle(&s).await;
        assert!(s.screens.sessions.lock().unwrap().is_empty(), "cas {what}");
    }
}

/// Vingt bonnes réponses en même temps : une seule session.
#[tokio::test(flavor = "multi_thread")]
async fn une_ouverture_une_session() {
    let s = Arc::new(station());
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let begun = s.begin("lea", "nav1", &[Right::Session]).await;
    let (challenge, opening) = (begun.json()["challenge"].as_str().unwrap().to_string(), begun.cookie(OPENING_COOKIE).unwrap());
    let b64 = remote_keys::b64;
    let mut all = tokio::task::JoinSet::new();
    for _ in 0..20 {
        let a = phone.get(&challenge);
        let body = json!({ "id": b64(&a.credential), "client_data": b64(&a.client_data), "authenticator": b64(&a.authenticator), "signature": b64(&a.signature), "user": "" });
        let (s, opening) = (s.clone(), opening.clone());
        all.spawn(async move { s.send(s.ask(Method::POST, "/api/login/ecran/cle", &[&opening], body)).await.status.is_success() });
    }
    assert_eq!(all.join_all().await.into_iter().filter(|ok| *ok).count(), 1);
    assert_eq!(s.screens.sessions.lock().unwrap().len(), 1);
}

/// Chaque raison décidée ici ferme aussi le WebSocket, tout de suite.
#[tokio::test]
async fn chaque_coupure_d_ici_ferme_le_websocket() {
    for what in 0..5 {
        let s = station();
        let _kyber = fake_kyber(&s.st).await;
        let mut phone = s.phone();
        let id = s.add(&phone, Some("lea"), Usage::Screen, true);
        let cookie = s.open("lea", "nav1", &[Right::Session], &mut phone).await;
        s.desk(&cookie).await;
        let (mut page, answer) = socket(&s, &cookie).await;
        assert!(answer.starts_with("HTTP/1.1 101"));
        match what {
            0 => drop(s.screens.keys.remove(&id)),
            1 => drop(s.screens.keys.block_browser("nav1", "lea", true)),
            2 => s.settings.lock().unwrap().relay.remote_access = false,
            3 => drop(s.screens.keys.suspend("foreign", &["ab".into()])),
            _ => crate::accounts::detach(&s).unwrap(),
        }
        tick(&s);
        assert!(closed(&mut page).await, "cas {what}");
    }
}

/// Face à un vrai Kyber (docs/ouvrir-dans-le-navigateur.md, « Essais ») : ouvrir, prolonger, recevoir ses
/// messages, rendre le bureau, rouvrir. `KYBERNOW_KYBER_ADDR`, `KYBERNOW_KYBER_FINGERPRINT` et la clé de ses
/// jetons dans `KYBERNOW_KYBER_KEY`. Aucune image n'est demandée.
#[tokio::test]
#[ignore = "demande un vrai Kyber"]
async fn avec_un_vrai_kyber() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let secret = std::env::var("KYBERNOW_KYBER_KEY").expect("KYBERNOW_KYBER_KEY").trim().to_string();
    let s = station();
    s.kyber.set_jwt_secret(&secret).unwrap();
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let cookie = s.open("lea", "nav1", &[Right::Session], &mut phone).await;
    let kyber_cookie = |r: &Answer| r.headers.get_all(header::SET_COOKIE).iter().map(|c| c.to_str().unwrap().split(';').next().unwrap().to_string()).collect::<Vec<_>>().join("; ");
    let there = || async { crate::rights::kyber_sessions(&s).await.expect("ses sessions").into_iter().map(|(user, _)| user).collect::<Vec<_>>() };
    let mut before = String::new();
    for turn in 0..2 {
        let user = s.desk(&cookie).await;
        assert_ne!(user, before);
        // Ouvrir : Kyber accepte le jeton posé par la Station.
        let r = s.post("/session/login", &cookie, "{}").await;
        assert_eq!(r.status, StatusCode::OK, "tour {turn} : {}", r.body);
        let jar = format!("{cookie}; {}", kyber_cookie(&r));
        assert!(there().await.contains(&user));
        // Prolonger, avec la session que Kyber vient de donner.
        let renewed = s.send(s.ask(Method::POST, "/session/renew", &[&jar], "{}")).await;
        assert_eq!(renewed.status, StatusCode::OK, "tour {turn} : {}", renewed.body);
        // Le WebSocket de contrôle, avec son jeton à usage unique : la liste des écrans arrive.
        let (mut page, answer) = socket(&s, &jar).await;
        assert!(answer.starts_with("HTTP/1.1 101"), "{answer}");
        let text = json!({ "token": r.json()["websocket"] }).to_string();
        let mut frame = vec![0x81, 0x80 | 126, (text.len() >> 8) as u8, text.len() as u8, 0, 0, 0, 0];
        assert!((126..65536).contains(&text.len()));
        frame.extend_from_slice(text.as_bytes());
        page.write_all(&frame).await.unwrap();
        let listed = async {
            let (mut got, mut buf) = (String::new(), vec![0u8; 16 * 1024]);
            while !got.contains("isplay") {
                let n = page.read(&mut buf).await.unwrap();
                assert!(n > 0, "fermé : {got}");
                got.push_str(&String::from_utf8_lossy(&buf[..n]));
            }
        };
        tokio::time::timeout(Duration::from_secs(5), listed).await.expect("pas de liste des écrans");
        // Rendu : la page est coupée, Kyber ne connaît plus ce nom, et refuse le jeton encore valable.
        let old = crate::kyber_proxy::jwt(&secret, &user, 60);
        assert_eq!(s.post("/api/ecran/end", &cookie, "{}").await.status, StatusCode::OK);
        assert!(closed(&mut page).await);
        let gone = async { while there().await.contains(&user) { tokio::time::sleep(Duration::from_millis(100)).await } };
        tokio::time::timeout(Duration::from_secs(5), gone).await.expect("Kyber le connaît encore");
        assert_eq!(crate::kyber_proxy::login_for_tests(&s, &old).await, StatusCode::UNAUTHORIZED);
        assert_eq!(s.send(s.ask(Method::POST, "/session/renew", &[&jar], "{}")).await.status, StatusCode::FORBIDDEN);
        before = user;
    }
}

// --- Deux appareils au même moment -----------------------------------------------------------

/// Le bureau est à elle et l'ordinateur la voit ; ou bien elle n'a aucun jeton de bureau.
fn settled_well(s: &St, cookie: &str) -> Result<(), String> {
    let id = s.id_of(cookie);
    let (doing, user) = s.screens.with(&id, |x| (x.doing.clone(), x.kyber_user.clone())).unwrap();
    let live = s.activity.live().map(|l| l.user);
    let token = s.screens.token(s, &id).is_some();
    let ok = match doing {
        Doing::Desktop => live.as_deref() == Some(user.as_str()),
        _ => !token && live.as_ref().is_none_or(|l| !l.starts_with(KYBER_USER)),
    };
    if ok { Ok(()) } else { Err(format!("{doing:?}, nom {user}, l'ordinateur voit {live:?}, jeton {token}")) }
}

/// Une app prend la main pendant que la page prépare de nouveau son bureau : la page ne garde rien d'ouvert.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn la_main_change_pendant_une_nouvelle_preparation() {
    let mut bad = Vec::new();
    for i in 0..60u64 {
        let s = Arc::new(station());
        let _kyber = fake_kyber(&s.st).await;
        let mut phone = s.phone();
        s.add(&phone, Some("lea"), Usage::Screen, true);
        let cookie = s.open("lea", "nav1", &[Right::Session], &mut phone).await;
        s.desk(&cookie).await;
        let (a, c) = (s.clone(), cookie.clone());
        let again = tokio::spawn(async move { a.post("/api/ecran/prepare", &c, PREPARE).await.status });
        tokio::time::sleep(Duration::from_micros(i * 100)).await;
        s.activity.drop_live(Msg::new("events.noSignal"));
        s.activity.begin(Some(DeviceInfo { id: "ipad".into(), name: "iPad".into(), kind: None, os: None, app: None }), "max", None, None);
        let status = again.await.unwrap();
        // La page a repris la main ensuite : pas ce cas.
        if s.activity.live().is_none_or(|l| l.user != "max") {
            continue;
        }
        settle(&s).await;
        settle(&s).await;
        if s.screens.me(cookie.split_once('=').unwrap().1).is_none() {
            continue;
        }
        if let Err(why) = settled_well(&s, &cookie) {
            bad.push(format!("{} µs, {status} : {why}", i * 100));
        }
    }
    assert!(bad.is_empty(), "{} fois sur 60 : {:#?}", bad.len(), &bad[..bad.len().min(3)]);
}

/// De même par les vraies routes, la page redemandant son bureau sans cesse.
#[tokio::test(flavor = "multi_thread", worker_threads = 6)]
async fn la_main_change_pendant_que_la_page_insiste() {
    let mut all = tokio::task::JoinSet::new();
    for i in 0..12u64 {
        all.spawn(async move {
            let s = Arc::new(station());
            let _kyber = fake_kyber(&s.st).await;
            let mut phone = s.phone();
            s.add(&phone, Some("lea"), Usage::Screen, true);
            let cookie = s.open("lea", "nav1", &[Right::Session], &mut phone).await;
            s.desk(&cookie).await;
            let (mut page, _) = socket(&s, &cookie).await;
            let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let insist = |n: u64| {
                let (s, c, stop) = (s.clone(), cookie.clone(), stop.clone());
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(n * 2)).await;
                    while !stop.load(std::sync::atomic::Ordering::SeqCst) {
                        s.post("/api/ecran/prepare", &c, PREPARE).await;
                        tokio::time::sleep(Duration::from_millis(1 + i % 3)).await;
                    }
                })
            };
            let loops: Vec<_> = (0..4).map(insist).collect();
            let body = r#"{"width":1920,"height":1080,"refresh":60,"virtual_display":false,"device":{"id":"ipad","name":"iPad"}}"#;
            let mut a = s.ask(Method::POST, "/api/stream/prepare", &[], body);
            (a.kind, a.extra) = (Some(StreamKind::AdminTls), crate::accounts::token_headers(&s, &s.signer, "max", "ipad", &[Right::Session]));
            let took = s.send(a).await.status;
            tokio::time::sleep(Duration::from_millis(300)).await;
            stop.store(true, std::sync::atomic::Ordering::SeqCst);
            for l in loops {
                l.await.unwrap();
            }
            settle(&s).await;
            settle(&s).await;
            let live = s.activity.live().map(|l| l.user).unwrap_or_default();
            if live.starts_with(KYBER_USER) || s.screens.me(cookie.split_once('=').unwrap().1).is_none() {
                return None;
            }
            let renew = s.post("/session/renew", &cookie, "{}").await.status;
            if !closed(&mut page).await {
                return Some(format!("l'app {took} : la connexion de la page tient encore"));
            }
            settled_well(&s, &cookie).err().map(|why| format!("l'app {took} : {why} ; prolonger {renew}"))
        });
    }
    let bad: Vec<String> = all.join_all().await.into_iter().flatten().collect();
    assert!(bad.is_empty(), "{} fois sur 12 : {:#?}", bad.len(), &bad[..bad.len().min(2)]);
}

// --- Ce que dit le relais en finissant ------------------------------------------------------------

/// Un droit qui finit coupe à l'heure, sans attendre le relais ; l'heure de cet ordinateur n'y change rien.
#[tokio::test]
async fn un_droit_echu_coupe_a_l_heure() {
    let s = station();
    let mut kyber = fake_kyber(&s.st).await;
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    for (rights, why) in [(&[Right::Session][..], "revoked"), (&[Right::Session, Right::View][..], "watch_only")] {
        let cookie = s.open("lea", "nav1", rights, &mut phone).await;
        let user = s.desk(&cookie).await;
        // Le relais a cinquante secondes d'avance sur cet ordinateur ; le droit finit dans une seconde.
        let id = s.id_of(&cookie);
        let mut c = s.claims("lea", "nav1", Aim::Continue, rights, &id);
        (c.iat, c.exp) = (c.iat + 50, c.exp + 50);
        let c = c.clone().with_ends([(Right::Session, c.iat + 1)]);
        let ask = ScreenAsk { id: id.clone(), account: "lea".into(), browser: "nav1".into() };
        renewed(&s, &ask, Some(&screen::sign(&s.signer, &c))).await;
        settle(&s).await;
        assert!(s.screens.alive(&id), "{why} : pas avant");
        tokio::time::sleep(Duration::from_millis(1100)).await;
        settle(&s).await;
        s.ended(&cookie, why).await;
        assert_eq!(kyber.closed().await.0, user);
    }
}

/// La session du relais finie : dit comme telle, avec de quoi rouvrir.
#[tokio::test]
async fn la_session_du_relais_finie_se_dit() {
    let s = station();
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let cookie = s.open("lea", "nav1", &[Right::Session], &mut phone).await;
    end(&s, &s.id_of(&cookie), End::SignedOut).await;
    let r = s.get("/api/ecran/session", &cookie).await;
    let v = r.json();
    assert_eq!((r.status, r.code().as_str()), (StatusCode::UNAUTHORIZED, "signed_out"));
    assert!(v["error"].as_str().unwrap().contains("reconnectez-vous") && !v["error"].as_str().unwrap().contains("plus accès"));
    assert_eq!(v["again"], "https://share.kybernow.app/compte/ordinateurs");
}

/// La liste des personnes se lit devant l'ordinateur, comme l'ajout d'une clé.
#[tokio::test]
async fn la_liste_des_personnes_reste_sur_place() {
    let s = station();
    s.settings.lock().unwrap().relay.remote_admin = true;
    let here = format!("{}={}", crate::auth::COOKIE, s.auth.open_session());
    let away = format!("{}={}", crate::auth::REMOTE_COOKIE, s.auth.open_remote_session("Léa", true));
    let ask = |kind: Option<StreamKind>, cookie: &str| {
        let mut a = s.ask(Method::GET, "/api/relay/people", &[cookie], "");
        a.kind = kind;
        s.send(a)
    };
    let r = ask(None, &here).await;
    assert!(r.status == StatusCode::OK && r.json()["people"].is_array() && r.json()["partial"] == true, "{}", r.body);
    let r = ask(Some(E2E), &away).await;
    assert_eq!((r.status, r.code().as_str()), (StatusCode::FORBIDDEN, "network_only"), "{}", r.body);
}

// --- La page -------------------------------------------------------------------------------------

/// `/link/` s'ouvre dans son mode, qui ne garde rien ; et reste lisible juste après la fin, pour dire pourquoi.
#[tokio::test]
async fn la_page_sait_qu_elle_ne_garde_rien() {
    assert!(SCRIPT.contains(&format!("location.replace('{PAGE}')")));
    let s = station();
    let mut phone = s.phone();
    s.add(&phone, Some("lea"), Usage::Screen, true);
    let none = s.get("/link/?ecran", "").await;
    assert_eq!(none.status, StatusCode::NOT_FOUND, "sans session, rien");
    let cookie = s.open("lea", "nav1", &[Right::Session], &mut phone).await;
    for path in ["/link/", "/link", "/link/?join=123456"] {
        let r = s.get(path, &cookie).await;
        assert_eq!((r.status, r.headers.get(header::LOCATION).map(|l| l.to_str().unwrap())), (StatusCode::SEE_OTHER, Some(PAGE)), "{path}");
    }
    let page = s.get(PAGE, &cookie).await;
    assert!(page.status != StatusCode::NOT_FOUND || !page.body.contains("partage"), "{}", page.body);
    end(&s, &s.id_of(&cookie), End::Idle).await;
    s.ended(&cookie, "idle").await;
    let after = s.get(PAGE, &cookie).await;
    assert_eq!(after.status, page.status, "encore lisible");
    // Les fichiers seulement, et pas longtemps.
    assert!(!s.get("/api/ecran/session", &cookie).await.status.is_success());
    assert_eq!(s.post("/session/login", &cookie, "{}").await.status, StatusCode::NOT_FOUND);
    s.screens.ended.lock().unwrap().values_mut().for_each(|(_, at)| *at = ago(ENDED_FOR));
    assert_eq!(s.get(PAGE, &cookie).await.status, StatusCode::NOT_FOUND);
}
