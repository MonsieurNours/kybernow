//! SSO OpenID Connect par relais (docs/relais-prive-et-sso.md, 2) : le
//! gestionnaire du relais branche le fournisseur d'identité de son entreprise
//! (Entra ID, Google Workspace, Keycloak, Authentik…), et les pages de
//! connexion proposent « Se connecter avec {fournisseur} ».
//!
//! Échange : code d'autorisation avec PKCE (S256), `state` et `nonce` ;
//! découverte par `/.well-known/openid-configuration`, clés par `jwks_uri`
//! (gardées une heure, relues pour une clé inconnue) ; jeton d'identité vérifié
//! ici (RS256 ou ES256 par ring ; `iss`, `aud`, `exp`, `nonce`). Les pages
//! (départ, retour) sont dans `web/sso_pages.rs`.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail, ensure};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::signature;
use serde_json::Value;

use crate::config::SsoConfig;

/// La découverte et les clés d'un fournisseur sont gardées ce temps.
const CACHE: Duration = Duration::from_secs(3600);
/// Un jeton d'identité vaut un peu après son `exp` (horloges décalées).
const SKEW: i64 = 120;
/// Le départ vers le fournisseur et le retour : 10 minutes au plus.
pub const FLOW_SECS: i64 = 600;
/// Une réponse du fournisseur : 1 Mio au plus.
const MAX_BODY: usize = 1 << 20;

/// Le transport vers les fournisseurs : HTTPS ([`Https`]), un faux dans les essais.
pub trait SsoHttp: Send + Sync {
    /// `GET url` : le statut et le corps.
    fn get(&self, url: &str) -> Result<(u16, Vec<u8>)>;
    /// `POST url`, formulaire `application/x-www-form-urlencoded`.
    fn post_form(&self, url: &str, form: &[(&str, &str)]) -> Result<(u16, Vec<u8>)>;
}

/// La découverte d'un fournisseur (ce qui sert ici).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Discovery {
    pub issuer: String,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    pub jwks_uri: String,
    /// La déconnexion chez le fournisseur (RP-Initiated Logout), s'il en a une.
    pub end_session_endpoint: Option<String>,
}

/// Une clé publique du fournisseur.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Jwk {
    Rsa { kid: Option<String>, n: Vec<u8>, e: Vec<u8> },
    /// P-256 : le point non compressé (`04 || x || y`).
    Ec { kid: Option<String>, point: Vec<u8> },
}

impl Jwk {
    fn kid(&self) -> Option<&str> {
        match self {
            Jwk::Rsa { kid, .. } | Jwk::Ec { kid, .. } => kid.as_deref(),
        }
    }
}

/// Ce que dit un jeton d'identité vérifié.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub issuer: String,
    pub subject: String,
    /// L'adresse, en minuscules ; vide si le fournisseur n'en donne pas.
    pub email: String,
    /// Le fournisseur dit l'adresse vérifiée (`email_verified`).
    pub email_verified: bool,
    /// Entra ID, qui ne dit pas `email_verified` : son adresse vient de
    /// l'annuaire de l'entreprise, crue seulement pour les domaines réglés
    /// (sans eux, l'administrateur d'un autre annuaire pourrait se donner
    /// n'importe quelle adresse).
    pub directory: bool,
    pub name: String,
    /// Quand la personne s'est authentifiée chez le fournisseur (`auth_time`), s'il le dit.
    pub auth_time: Option<i64>,
    /// Le jeton d'identité lui-même : `id_token_hint` à la déconnexion.
    pub token: String,
}

/// Ce que le relais demande au fournisseur au départ (`prompt`, `max_age`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ask {
    /// « Changer de compte » : `prompt=select_account`.
    pub select_account: bool,
    /// Se reconnecter pour de bon (après une déconnexion, pour confirmer ou lier) : `prompt=login`.
    pub login: bool,
    /// Une authentification de moins de ce temps (`max_age`), vérifiée au retour par `auth_time`.
    pub max_age: Option<i64>,
}

/// Un fournisseur réglé, avec sa découverte et ses clés gardées.
pub struct Provider {
    pub cfg: SsoConfig,
    secret: String,
    discovery: Mutex<Option<(Instant, Discovery)>>,
    keys: Mutex<Option<(Instant, Vec<Jwk>)>>,
}

impl Provider {
    pub fn new(cfg: SsoConfig, secret: String) -> Provider {
        Provider { cfg, secret, discovery: Mutex::new(None), keys: Mutex::new(None) }
    }

    /// Cette adresse est-elle pour ce fournisseur (`domains`, vide : toutes) ?
    pub fn accepts(&self, email: &str) -> bool {
        let domain = email.rsplit_once('@').map(|(_, d)| d.to_lowercase()).unwrap_or_default();
        self.cfg.domains.is_empty() || self.cfg.domains.iter().any(|d| d.eq_ignore_ascii_case(&domain))
    }

    /// Ces adresses n'ont plus de mot de passe (`only`).
    pub fn forbids_password(&self, email: &str) -> bool {
        self.cfg.only && !self.cfg.domains.is_empty() && self.accepts(email)
    }

    pub fn discovery(&self, http: &dyn SsoHttp) -> Result<Discovery> {
        if let Some((at, d)) = self.discovery.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
            && at.elapsed() < CACHE
        {
            return Ok(d.clone());
        }
        let url = format!("{}/.well-known/openid-configuration", self.cfg.issuer.trim_end_matches('/'));
        let (status, body) = http.get(&url).with_context(|| format!("découverte {url}"))?;
        ensure!(status == 200, "découverte {url} : HTTP {status}");
        let v: Value = serde_json::from_slice(&body).context("découverte illisible")?;
        let field = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string).ok_or_else(|| anyhow!("découverte sans {k}"));
        let d = Discovery {
            issuer: field("issuer")?,
            authorization_endpoint: field("authorization_endpoint")?,
            token_endpoint: field("token_endpoint")?,
            jwks_uri: field("jwks_uri")?,
            end_session_endpoint: v.get("end_session_endpoint").and_then(Value::as_str).filter(|u| u.starts_with("https://")).map(str::to_string),
        };
        ensure!(
            d.issuer.trim_end_matches('/') == self.cfg.issuer.trim_end_matches('/'),
            "la découverte annonce un autre émetteur ({})",
            d.issuer
        );
        for u in [&d.authorization_endpoint, &d.token_endpoint, &d.jwks_uri] {
            ensure!(u.starts_with("https://"), "adresse du fournisseur hors HTTPS : {u}");
        }
        *self.discovery.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), d.clone()));
        Ok(d)
    }

    /// Les clés, relues si elles ont plus d'une heure ou si `kid` est inconnue.
    fn keys(&self, http: &dyn SsoHttp, d: &Discovery, kid: Option<&str>) -> Result<Vec<Jwk>> {
        if let Some((at, keys)) = self.keys.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
            && at.elapsed() < CACHE
            && kid.is_none_or(|k| keys.iter().any(|j| j.kid() == Some(k)))
        {
            return Ok(keys.clone());
        }
        let (status, body) = http.get(&d.jwks_uri).context("clés du fournisseur")?;
        ensure!(status == 200, "clés du fournisseur : HTTP {status}");
        let keys = parse_jwks(&body)?;
        *self.keys.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), keys.clone()));
        Ok(keys)
    }

    /// L'adresse où envoyer le navigateur.
    pub fn authorize_url(&self, d: &Discovery, redirect_uri: &str, state: &str, nonce: &str, challenge: &str, ask: Ask) -> String {
        let mut url = url::Url::parse(&d.authorization_endpoint).expect("vérifiée à la découverte");
        {
            let mut q = url.query_pairs_mut();
            q.append_pair("response_type", "code")
                .append_pair("client_id", &self.cfg.client_id)
                .append_pair("redirect_uri", redirect_uri)
                .append_pair("scope", "openid email profile")
                .append_pair("state", state)
                .append_pair("nonce", nonce)
                .append_pair("code_challenge", challenge)
                .append_pair("code_challenge_method", "S256");
            // « Changer de compte », ou après une déconnexion : le fournisseur ne reprend pas en silence
            // la personne d'avant (docs/relais-prive-et-sso.md, 4 et 6).
            let prompt: Vec<&str> = [(ask.login, "login"), (ask.select_account, "select_account")].into_iter().filter(|(on, _)| *on).map(|(_, p)| p).collect();
            if !prompt.is_empty() {
                q.append_pair("prompt", &prompt.join(" "));
            }
            if let Some(age) = ask.max_age {
                q.append_pair("max_age", &age.to_string());
            }
        }
        url.into()
    }

    /// La déconnexion chez le fournisseur, s'il en a une : `id_token_hint`, retour vers `back`
    /// (à déclarer chez lui comme adresse de retour après déconnexion).
    pub fn logout_url(&self, d: &Discovery, id_token: Option<&str>, back: &str) -> Option<String> {
        let mut url = url::Url::parse(d.end_session_endpoint.as_deref()?).ok()?;
        {
            let mut q = url.query_pairs_mut();
            if let Some(t) = id_token.filter(|t| !t.is_empty()) {
                q.append_pair("id_token_hint", t);
            }
            q.append_pair("client_id", &self.cfg.client_id).append_pair("post_logout_redirect_uri", back);
        }
        Some(url.into())
    }

    /// Le retour : le code échangé contre le jeton d'identité, vérifié.
    pub fn finish(&self, http: &dyn SsoHttp, redirect_uri: &str, code: &str, verifier: &str, nonce: &str, now: i64) -> Result<Identity> {
        let d = self.discovery(http)?;
        let form = [
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("client_id", self.cfg.client_id.as_str()),
            ("client_secret", self.secret.as_str()),
            ("code_verifier", verifier),
        ];
        let (status, body) = http.post_form(&d.token_endpoint, &form).context("échange du code")?;
        let v: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        if status != 200 {
            let why = v.get("error").and_then(Value::as_str).unwrap_or("");
            bail!("échange du code refusé : HTTP {status} {why}");
        }
        let token = v.get("id_token").and_then(Value::as_str).context("pas de jeton d'identité")?;
        let kid = header(token)?.get("kid").and_then(Value::as_str).map(str::to_string);
        let keys = self.keys(http, &d, kid.as_deref())?;
        verify(token, &keys, &d.issuer, &self.cfg.client_id, nonce, now)
    }
}

/// Les fournisseurs du relais.
pub struct Sso {
    pub providers: Vec<Provider>,
    pub http: Arc<dyn SsoHttp>,
}

impl Sso {
    pub fn none() -> Sso {
        Sso { providers: Vec::new(), http: Arc::new(Https) }
    }

    /// Les fournisseurs réglés ; le secret de chacun lu dans son fichier.
    pub fn open(cfgs: &[SsoConfig]) -> Result<Sso> {
        let mut providers = Vec::new();
        for cfg in cfgs {
            let secret = std::fs::read_to_string(&cfg.client_secret_file)
                .with_context(|| format!("SSO {} : secret du client {}", cfg.name, cfg.client_secret_file.display()))?;
            providers.push(Provider::new(cfg.clone(), secret.trim().to_string()));
        }
        // Les parcours (`tests/parcours.mjs`) : un faux fournisseur, sans sortir de la machine.
        #[cfg(feature = "vitrine")]
        if let Ok(email) = std::env::var("KYBERNOW_VITRINE_IDP") {
            let claims = serde_json::json!({ "iss": faux::ISSUER, "aud": "kybernow", "exp": 4_102_444_800i64, "sub": email, "email": email, "email_verified": true, "name": "Nora" });
            return Ok(Sso { providers, http: faux::FakeIdp::new(claims) });
        }
        Ok(Sso { providers, http: Arc::new(Https) })
    }

    pub fn names(&self) -> Vec<String> {
        self.providers.iter().map(|p| p.cfg.name.clone()).collect()
    }

    /// Le fournisseur qui interdit le mot de passe pour cette adresse (`only`).
    pub fn password_forbidden(&self, email: &str) -> Option<&Provider> {
        self.providers.iter().find(|p| p.forbids_password(email))
    }
}

fn b64(s: &str) -> Result<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(s.trim_end_matches('=')).map_err(|_| anyhow!("base64url illisible"))
}

fn parse_jwks(body: &[u8]) -> Result<Vec<Jwk>> {
    let v: Value = serde_json::from_slice(body).context("clés illisibles")?;
    let mut out = Vec::new();
    for k in v.get("keys").and_then(Value::as_array).context("clés : pas de « keys »")? {
        let s = |f: &str| k.get(f).and_then(Value::as_str);
        // Une clé de chiffrement n'est pas une clé de signature.
        if s("use").is_some_and(|u| u != "sig") {
            continue;
        }
        let kid = s("kid").map(str::to_string);
        match s("kty") {
            Some("RSA") => {
                let (Some(n), Some(e)) = (s("n"), s("e")) else { continue };
                out.push(Jwk::Rsa { kid, n: b64(n)?, e: b64(e)? });
            }
            Some("EC") if s("crv") == Some("P-256") => {
                let (Some(x), Some(y)) = (s("x"), s("y")) else { continue };
                let (x, y) = (b64(x)?, b64(y)?);
                ensure!(x.len() == 32 && y.len() == 32, "clé P-256 de mauvaise taille");
                let mut point = vec![4u8];
                point.extend(x);
                point.extend(y);
                out.push(Jwk::Ec { kid, point });
            }
            _ => {}
        }
    }
    ensure!(!out.is_empty(), "aucune clé de signature RS256 ou ES256");
    Ok(out)
}

fn header(token: &str) -> Result<Value> {
    let h = token.split('.').next().context("jeton vide")?;
    serde_json::from_slice(&b64(h)?).context("en-tête du jeton illisible")
}

/// Vérifie un jeton d'identité : signature (RS256 ou ES256), émetteur,
/// destinataire, échéance, `nonce`.
fn verify(token: &str, keys: &[Jwk], issuer: &str, client_id: &str, nonce: &str, now: i64) -> Result<Identity> {
    let mut parts = token.split('.');
    let (Some(h), Some(p), Some(s), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
        bail!("jeton mal formé");
    };
    let head: Value = serde_json::from_slice(&b64(h)?).context("en-tête du jeton illisible")?;
    let alg = head.get("alg").and_then(Value::as_str).unwrap_or("");
    let kid = head.get("kid").and_then(Value::as_str);
    let message = format!("{h}.{p}");
    let sig = b64(s)?;
    let candidates = keys.iter().filter(|k| kid.is_none() || k.kid().is_none() || k.kid() == kid);
    let mut ok = false;
    for k in candidates {
        ok = match (alg, k) {
            ("RS256", Jwk::Rsa { n, e, .. }) => signature::RsaPublicKeyComponents { n, e }
                .verify(&signature::RSA_PKCS1_2048_8192_SHA256, message.as_bytes(), &sig)
                .is_ok(),
            ("ES256", Jwk::Ec { point, .. }) => signature::UnparsedPublicKey::new(&signature::ECDSA_P256_SHA256_FIXED, point)
                .verify(message.as_bytes(), &sig)
                .is_ok(),
            _ => false,
        };
        if ok {
            break;
        }
    }
    ensure!(ok, "signature du jeton refusée (alg {alg})");
    let c: Value = serde_json::from_slice(&b64(p)?).context("charge du jeton illisible")?;
    let str_claim = |k: &str| c.get(k).and_then(Value::as_str).unwrap_or("");
    ensure!(str_claim("iss").trim_end_matches('/') == issuer.trim_end_matches('/'), "jeton d'un autre émetteur");
    let aud_ok = match c.get("aud") {
        Some(Value::String(a)) => a == client_id,
        Some(Value::Array(a)) => a.iter().any(|x| x.as_str() == Some(client_id)),
        _ => false,
    };
    ensure!(aud_ok, "jeton pour un autre client");
    let exp = c.get("exp").and_then(Value::as_i64).context("jeton sans échéance")?;
    ensure!(now <= exp + SKEW, "jeton échu");
    ensure!(!nonce.is_empty() && str_claim("nonce") == nonce, "nonce du jeton refusé");
    let subject = str_claim("sub").to_string();
    ensure!(!subject.is_empty() && subject.len() <= 255, "jeton sans sujet");
    // Entra ID ne dit pas `email_verified` : son adresse vient de l'annuaire de l'entreprise.
    let entra = issuer.starts_with("https://login.microsoftonline.com/");
    let mut email = str_claim("email").to_string();
    if email.is_empty() && entra {
        email = str_claim("preferred_username").to_string();
    }
    let email_verified = match c.get("email_verified") {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s == "true",
        _ => false,
    };
    Ok(Identity {
        issuer: issuer.trim_end_matches('/').to_string(),
        subject,
        email: email.trim().to_lowercase(),
        email_verified,
        directory: entra && c.get("email_verified").is_none(),
        name: str_claim("name").trim().chars().take(80).collect(),
        auth_time: c.get("auth_time").and_then(Value::as_i64),
        token: token.to_string(),
    })
}

/// HTTPS vers les fournisseurs, depuis un fil des pages (hors de l'exécuteur) :
/// autorités de webpki-roots, 10 s au plus, 1 Mio au plus.
pub struct Https;

impl Https {
    fn send(&self, method: &str, url: &str, form: Option<String>) -> Result<(u16, Vec<u8>)> {
        use http_body_util::{BodyExt, Full, Limited};
        use hyper::body::Bytes;

        let url = url::Url::parse(url).context("adresse illisible")?;
        ensure!(url.scheme() == "https", "HTTPS seulement");
        let host = url.host_str().context("adresse sans hôte")?.to_string();
        let port = url.port_or_known_default().unwrap_or(443);
        let authority = match url.port() {
            Some(p) => format!("{host}:{p}"),
            None => host.clone(),
        };
        let target = match url.query() {
            Some(q) => format!("{}?{q}", url.path()),
            None => url.path().to_string(),
        };
        let method = hyper::Method::from_bytes(method.as_bytes())?;
        let handle = tokio::runtime::Handle::try_current().context("pas d'exécuteur")?;
        handle.block_on(async move {
            tokio::time::timeout(Duration::from_secs(10), async move {
                let tcp = tokio::net::TcpStream::connect((host.as_str(), port)).await?;
                let mut roots = rustls::RootCertStore::empty();
                roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
                let cfg = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
                    .with_safe_default_protocol_versions()?
                    .with_root_certificates(roots)
                    .with_no_client_auth();
                let name = rustls::pki_types::ServerName::try_from(host.clone())?;
                let tls = tokio_rustls::TlsConnector::from(Arc::new(cfg)).connect(name, tcp).await?;
                let (mut sender, conn) = hyper::client::conn::http1::handshake(hyper_util::rt::TokioIo::new(tls)).await?;
                tokio::spawn(conn);
                let mut req = hyper::Request::builder()
                    .method(method)
                    .uri(target)
                    .header(hyper::header::HOST, authority)
                    .header(hyper::header::USER_AGENT, concat!("kybernow-relay/", env!("CARGO_PKG_VERSION")))
                    .header(hyper::header::ACCEPT, "application/json");
                if form.is_some() {
                    req = req.header(hyper::header::CONTENT_TYPE, "application/x-www-form-urlencoded");
                }
                let req = req.body(Full::new(Bytes::from(form.unwrap_or_default())))?;
                let resp = sender.send_request(req).await?;
                let status = resp.status().as_u16();
                let body = Limited::new(resp.into_body(), MAX_BODY).collect().await.map_err(|e| anyhow!("réponse : {e}"))?.to_bytes();
                anyhow::Ok((status, body.to_vec()))
            })
            .await
            .map_err(|_| anyhow!("le fournisseur ne répond pas en 10 s"))?
        })
    }
}

impl SsoHttp for Https {
    fn get(&self, url: &str) -> Result<(u16, Vec<u8>)> {
        self.send("GET", url, None)
    }

    fn post_form(&self, url: &str, form: &[(&str, &str)]) -> Result<(u16, Vec<u8>)> {
        let body = url::form_urlencoded::Serializer::new(String::new()).extend_pairs(form).finish();
        self.send("POST", url, Some(body))
    }
}

#[cfg(any(test, feature = "vitrine"))]
pub mod faux {
    //! Un faux fournisseur : découverte, clés (P-256), jetons signés ici. Pour les essais et les
    //! parcours (`--features vitrine`), jamais dans le relais livré.
    use super::*;
    use ring::rand::SystemRandom;
    use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};

    pub const ISSUER: &str = "https://idp.exemple.fr";

    pub struct FakeIdp {
        key: EcdsaKeyPair,
        /// Les revendications du prochain jeton (sans `nonce` : mis à la demande).
        pub claims: Mutex<Value>,
        /// Le dernier `nonce` vu dans une adresse d'autorisation (posé par l'essai).
        pub nonce: Mutex<String>,
        pub calls: Mutex<Vec<String>>,
    }

    impl FakeIdp {
        pub fn new(claims: Value) -> Arc<FakeIdp> {
            let rng = SystemRandom::new();
            let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng).unwrap();
            let key = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8.as_ref(), &rng).unwrap();
            Arc::new(FakeIdp { key, claims: Mutex::new(claims), nonce: Mutex::new(String::new()), calls: Mutex::new(Vec::new()) })
        }

        pub fn token(&self, claims: &Value) -> String {
            let h = URL_SAFE_NO_PAD.encode(serde_json::json!({ "alg": "ES256", "kid": "k1", "typ": "JWT" }).to_string());
            let p = URL_SAFE_NO_PAD.encode(claims.to_string());
            let sig = self.key.sign(&SystemRandom::new(), format!("{h}.{p}").as_bytes()).unwrap();
            format!("{h}.{p}.{}", URL_SAFE_NO_PAD.encode(sig.as_ref()))
        }

        pub fn jwks(&self) -> Value {
            let pk = self.key.public_key().as_ref();
            serde_json::json!({ "keys": [
                { "kty": "RSA", "use": "enc", "kid": "chiffrement", "n": "AQAB", "e": "AQAB" },
                { "kty": "EC", "crv": "P-256", "kid": "k1", "use": "sig",
                  "x": URL_SAFE_NO_PAD.encode(&pk[1..33]), "y": URL_SAFE_NO_PAD.encode(&pk[33..65]) }
            ] })
        }
    }

    impl SsoHttp for FakeIdp {
        fn get(&self, url: &str) -> Result<(u16, Vec<u8>)> {
            self.calls.lock().unwrap().push(format!("GET {url}"));
            let body = match url {
                "https://idp.exemple.fr/.well-known/openid-configuration" => serde_json::json!({
                    "issuer": ISSUER,
                    "authorization_endpoint": "https://idp.exemple.fr/autoriser",
                    "token_endpoint": "https://idp.exemple.fr/jeton",
                    "jwks_uri": "https://idp.exemple.fr/cles",
                    "end_session_endpoint": "https://idp.exemple.fr/deconnexion",
                }),
                "https://idp.exemple.fr/cles" => self.jwks(),
                _ => return Ok((404, Vec::new())),
            };
            Ok((200, body.to_string().into_bytes()))
        }

        fn post_form(&self, url: &str, form: &[(&str, &str)]) -> Result<(u16, Vec<u8>)> {
            self.calls.lock().unwrap().push(format!("POST {url} {}", form.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("&")));
            if form.iter().any(|(k, v)| *k == "code" && *v == "mauvais") {
                return Ok((400, br#"{"error":"invalid_grant"}"#.to_vec()));
            }
            let mut claims = self.claims.lock().unwrap().clone();
            let nonce = self.nonce.lock().unwrap().clone();
            // Dans un vrai navigateur, la page du faux fournisseur rend le `nonce` à la place du code.
            let code = form.iter().find(|(k, _)| *k == "code").map(|(_, v)| v.to_string()).unwrap_or_default();
            claims["nonce"] = Value::String(if nonce.is_empty() { code } else { nonce });
            Ok((200, serde_json::json!({ "id_token": self.token(&claims), "token_type": "Bearer" }).to_string().into_bytes()))
        }
    }

    pub fn config(domains: &[&str], only: bool, strict: bool) -> SsoConfig {
        SsoConfig {
            name: "Hôtel".into(),
            issuer: ISSUER.into(),
            client_id: "kybernow".into(),
            client_secret_file: "/dev/null".into(),
            domains: domains.iter().map(|d| d.to_string()).collect(),
            only,
            strict,
        }
    }
}

#[cfg(test)]
pub mod tests {
    pub use super::faux::*;
    use super::*;

    #[test]
    fn jeton_verifie() {
        let idp = FakeIdp::new(Value::Null);
        let keys = parse_jwks(idp.jwks().to_string().as_bytes()).unwrap();
        assert_eq!(keys.len(), 1, "la clé de chiffrement est écartée");
        let good = serde_json::json!({ "iss": ISSUER, "aud": "kybernow", "exp": 2000, "nonce": "n1", "sub": "abc",
            "email": "Lea@Leslignes.fr", "email_verified": true, "name": "Léa" });
        let id = verify(&idp.token(&good), &keys, ISSUER, "kybernow", "n1", 1000).unwrap();
        assert_eq!((id.subject.as_str(), id.email.as_str(), id.email_verified, id.name.as_str()), ("abc", "lea@leslignes.fr", true, "Léa"));
        // Chaque contrôle refuse le jeton.
        let bad = |patch: Value, nonce: &str, now: i64| {
            let mut c = good.clone();
            for (k, v) in patch.as_object().unwrap() {
                c[k] = v.clone();
            }
            verify(&idp.token(&c), &keys, ISSUER, "kybernow", nonce, now).unwrap_err().to_string()
        };
        assert!(bad(serde_json::json!({ "iss": "https://autre.fr" }), "n1", 1000).contains("émetteur"));
        assert!(bad(serde_json::json!({ "aud": "autre" }), "n1", 1000).contains("client"));
        let mut multi = good.clone();
        multi["aud"] = serde_json::json!(["autre", "kybernow"]);
        assert!(verify(&idp.token(&multi), &keys, ISSUER, "kybernow", "n1", 1000).is_ok(), "aud en liste");
        assert!(bad(serde_json::json!({}), "n2", 1000).contains("nonce"));
        assert!(bad(serde_json::json!({}), "n1", 2000 + SKEW + 1).contains("échu"));
        assert!(bad(serde_json::json!({ "sub": "" }), "n1", 1000).contains("sujet"));
        // Un jeton touché, une autre clé : signature refusée.
        let t = idp.token(&good);
        let (hp, s) = t.rsplit_once('.').unwrap();
        let forged = format!("{}.{s}", hp.replace(&URL_SAFE_NO_PAD.encode(good.to_string()), &URL_SAFE_NO_PAD.encode(serde_json::json!({ "sub": "x" }).to_string())));
        assert!(verify(&forged, &keys, ISSUER, "kybernow", "n1", 1000).is_err());
        let other = FakeIdp::new(Value::Null);
        assert!(verify(&other.token(&good), &keys, ISSUER, "kybernow", "n1", 1000).unwrap_err().to_string().contains("signature"));
        // `alg: none` ou HS256 : jamais.
        let none = format!("{}.{}.", URL_SAFE_NO_PAD.encode(r#"{"alg":"none"}"#), URL_SAFE_NO_PAD.encode(good.to_string()));
        assert!(verify(&none, &keys, ISSUER, "kybernow", "n1", 1000).is_err());
        // Entra ID : pas d'`email_verified`, l'adresse de l'annuaire.
        let entra = "https://login.microsoftonline.com/t/v2.0";
        let c = serde_json::json!({ "iss": entra, "aud": "kybernow", "exp": 2000, "nonce": "n1", "sub": "s", "preferred_username": "ana@leslignes.fr" });
        let id = verify(&idp.token(&c), &keys, entra, "kybernow", "n1", 1000).unwrap();
        assert_eq!((id.email.as_str(), id.email_verified, id.directory), ("ana@leslignes.fr", false, true));
    }

    #[test]
    fn fournisseur_et_domaines() {
        let idp = FakeIdp::new(Value::Null);
        let p = Provider::new(config(&["leslignes.fr"], true, true), "secret".into());
        assert!(p.accepts("lea@LesLignes.fr") && !p.accepts("lea@gmail.com"));
        assert!(p.forbids_password("lea@leslignes.fr") && !p.forbids_password("lea@gmail.com"));
        assert!(!Provider::new(config(&[], true, true), String::new()).forbids_password("x@y.fr"), "only sans domaines : rien d'interdit");
        let d = p.discovery(&*idp).unwrap();
        assert_eq!(d.token_endpoint, "https://idp.exemple.fr/jeton");
        p.discovery(&*idp).unwrap();
        assert_eq!(idp.calls.lock().unwrap().len(), 1, "découverte gardée");
        let url = p.authorize_url(&d, "https://relais.fr/compte/sso/retour", "st", "no", "ch", Ask { select_account: true, ..Ask::default() });
        assert!(url.starts_with("https://idp.exemple.fr/autoriser?response_type=code&client_id=kybernow&redirect_uri=https%3A%2F%2Frelais.fr%2Fcompte%2Fsso%2Fretour&scope=openid+email+profile&state=st&nonce=no&code_challenge=ch&code_challenge_method=S256&prompt=select_account"), "{url}");
        assert!(!p.authorize_url(&d, "r", "s", "n", "c", Ask::default()).contains("prompt"));
        let url = p.authorize_url(&d, "r", "s", "n", "c", Ask { login: true, select_account: true, max_age: Some(300) });
        assert!(url.ends_with("&prompt=login+select_account&max_age=300"), "{url}");
        // La déconnexion chez le fournisseur.
        let out = p.logout_url(&d, Some("jeton"), "https://relais.fr/compte/connexion?lang=fr").unwrap();
        assert_eq!(out, "https://idp.exemple.fr/deconnexion?id_token_hint=jeton&client_id=kybernow&post_logout_redirect_uri=https%3A%2F%2Frelais.fr%2Fcompte%2Fconnexion%3Flang%3Dfr");
    }
}
