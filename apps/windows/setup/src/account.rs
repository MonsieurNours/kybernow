//! Étape facultative « Votre compte KyberNow » de l'installateur (docs/comptes.md,
//! « Dans les installateurs ») : la page de connexion du relais s'ouvre dans
//! la fenêtre de l'installateur, comme la fenêtre du système de l'app
//! (`/compte/connexion?appareil=…&retour=kybernow://compte&etat=…&code_challenge=…`) ;
//! au retour (`kybernow://compte?code=…&etat=…`), le code est échangé, avec le
//! vérificateur PKCE (RFC 7636), contre la session d'appareil
//! (`POST /v1/devices/token`), remise à l'app comme elle
//! garde ses comptes (`apps/windows/src/store.rs`, `save_account`) : le compte
//! **entier** (`{relay, token, account:{id,name,email}, device:{id,name}}`,
//! JSON en UTF-8, comme `kybernow_core::account::Account`) dans le
//! Gestionnaire d'identification de Windows, cible
//! `KyberNowCompte:<relais>|<identifiant du compte>`, utilisateur l'e-mail.
//! Rien dans un fichier : `accounts.json` est la liste des ordinateurs que
//! l'app tient elle-même.
//!
//! L'app démarre alors connectée (lot 3, `apps/core` et `apps/windows`).

use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Le relais public de KyberNow.
pub const DEFAULT_RELAY: &str = "share.kybernow.app";
/// Le retour vers l'app, intercepté par la fenêtre de l'installateur.
pub const RETURN_URI: &str = "kybernow://compte";
/// Préfixe des cibles des comptes dans le Gestionnaire d'identification :
/// celui de l'app (`store::ACCOUNT_PREFIX`), hors du filtre `KyberNow:*` des
/// mots de passe des ordinateurs.
pub const CREDENTIAL_PREFIX: &str = crate::space::apart!("KyberNowCompte:", "KyberNowEssaiCompte:");
/// Taille la plus grande d'un secret du gestionnaire (`CRED_MAX_CREDENTIAL_BLOB_SIZE`).
const MAX_BLOB: usize = 5 * 512;

// --- Adresse d'un relais ---------------------------------------------------------

/// `hôte[:port][#sha256:…]` (docs/relais.md).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayAddr {
    pub host: String,
    pub port: u16,
    pub pin: Option<[u8; 32]>,
}

impl RelayAddr {
    pub fn parse(input: &str) -> Option<RelayAddr> {
        let s = input.trim();
        let s = s.strip_prefix("https://").unwrap_or(s).trim_end_matches('/');
        let (main, pin) = match s.split_once('#') {
            Some((m, p)) => (m, Some(parse_fingerprint(p)?)),
            None => (s, None),
        };
        let (host, port) = if let Some(rest) = main.strip_prefix('[') {
            let (h, after) = rest.split_once(']')?;
            let port = match after.strip_prefix(':') {
                Some(p) => p.parse().ok()?,
                None if after.is_empty() => 443,
                None => return None,
            };
            (h.to_string(), port)
        } else {
            match main.rsplit_once(':') {
                Some((h, p)) if !h.contains(':') => (h.to_string(), p.parse().ok()?),
                Some(_) => return None,
                None => (main.to_string(), 443),
            }
        };
        let host = host.to_ascii_lowercase();
        let valid = !host.is_empty() && host.len() <= 253 && host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'));
        (valid && port != 0).then_some(RelayAddr { host, port, pin })
    }

    /// `hôte`, ou `hôte:port` hors du 443 : le nom du relais, et l'autorité de ses pages.
    pub fn web_authority(&self) -> String {
        let host = if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.clone() };
        if self.port == 443 { host } else { format!("{host}:{}", self.port) }
    }

    pub fn origin(&self) -> String {
        format!("https://{}", self.web_authority())
    }
}

impl std::fmt::Display for RelayAddr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.web_authority())?;
        if let Some(pin) = &self.pin {
            write!(f, "#sha256:{}", pin.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(":"))?;
        }
        Ok(())
    }
}

/// « sha256:aa:bb:… », « aa:bb:… » ou 64 caractères hexadécimaux.
pub fn parse_fingerprint(text: &str) -> Option<[u8; 32]> {
    let text = text.trim();
    let text = text.strip_prefix("sha256:").or_else(|| text.strip_prefix("SHA256:")).unwrap_or(text);
    let hex: String = text.chars().filter(|c| *c != ':').collect();
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

// --- Les pages du relais ------------------------------------------------------------

/// Encodage d'une valeur de requête (`appareil=PC de Léa`).
fn pct(value: &str) -> String {
    value
        .bytes()
        .map(|b| if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn unpct(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                match u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("zz"), 16) {
                    Ok(b) => {
                        out.push(b);
                        i += 3;
                        continue;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            b'+' => out.push(b' '),
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// La page de connexion d'un appareil, pour l'app « KyberNow Link » de ce PC.
/// Seul le défi du vérificateur PKCE part dans l'adresse (comme le cœur,
/// `account::sign_in`) ; un relais d'avant PKCE ignore `code_challenge`.
pub fn login_url(relay: &RelayAddr, device: &str, state: &str, verifier: &str, lang: &str) -> String {
    format!(
        "{}/compte/connexion?appareil={}&retour={}&etat={}&code_challenge={}&code_challenge_method=S256&lang={lang}",
        relay.origin(),
        pct(device),
        pct(RETURN_URI),
        pct(state),
        pkce_challenge(verifier),
    )
}

/// La création d'un compte (sur le site : une app ne crée pas de compte,
/// mais l'installateur n'est pas une app d'un magasin).
pub fn signup_url(relay: &RelayAddr, lang: &str) -> String {
    format!("{}/compte/inscription?lang={lang}", relay.origin())
}

/// Le retour vers l'app : `(code, etat)`, ou l'erreur (`annule`).
pub fn parse_return(url: &str) -> Option<Result<(String, String), String>> {
    let rest = url.strip_prefix(RETURN_URI)?;
    let query = rest.trim_start_matches('/').strip_prefix('?').unwrap_or("");
    let mut code = None;
    let mut state = String::new();
    let mut error = None;
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        match k {
            "code" => code = Some(unpct(v)),
            "etat" => state = unpct(v),
            "erreur" => error = Some(unpct(v)),
            _ => {}
        }
    }
    Some(match (code, error) {
        (Some(c), None) if !c.is_empty() => Ok((c, state)),
        (_, e) => Err(e.unwrap_or_else(|| "sans_code".into())),
    })
}

/// Où va la page du relais dans la fenêtre : rester sur le relais, le retour
/// vers l'app (intercepté), ou le navigateur pour tout autre lien.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Navigation {
    Allow,
    Return(String),
    External,
    Block,
}

pub fn navigation(url: &str, origin: &str) -> Navigation {
    if url.starts_with(RETURN_URI) {
        return Navigation::Return(url.to_string());
    }
    if url == origin || url.starts_with(&format!("{origin}/")) || url.starts_with(&format!("{origin}?")) {
        return Navigation::Allow;
    }
    if url.starts_with("https://") || url.starts_with("http://") { Navigation::External } else { Navigation::Block }
}

/// Adresse qu'on peut confier au navigateur par défaut : `https://` suivi d'un
/// hôte, sans espace, guillemet, caractère de contrôle ni `\\`, et bornée. Ce
/// n'est jamais un chemin ni une commande (elle part par `ShellExecuteW`, mais
/// on refuse aussi ce qu'un shell interpréterait).
pub fn openable_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.is_empty()
        && url.len() <= 2048
        && !url.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\\' | '<' | '>' | '^' | '`' | '|'))
}

/// Un `etat` tiré au hasard (le retour n'est pris que s'il le porte).
pub fn new_state() -> String {
    let mut bytes = [0u8; 16];
    getrandom(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Vérificateur PKCE (RFC 7636) : 32 octets au hasard en base64url sans
/// remplissage (43 signes). Gardé avec l'`etat` de la page du relais et rendu
/// à l'échange du code : une autre app qui intercepterait le retour
/// `kybernow://compte?code=…` ne peut pas échanger le code.
pub fn new_verifier() -> String {
    let mut bytes = [0u8; 32];
    getrandom(&mut bytes);
    base64url(&bytes)
}

/// Défi PKCE (`S256`) : base64url sans remplissage du SHA-256 du vérificateur.
pub fn pkce_challenge(verifier: &str) -> String {
    base64url(&Sha256::digest(verifier.as_bytes()))
}

/// Base64url sans remplissage (RFC 4648, § 5) : la caisse n'a pas de `base64`.
fn base64url(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | ((b as u32) << (16 - 8 * i)));
        // 1 octet : 2 signes, 2 octets : 3 signes, 3 octets : 4 signes.
        for i in 0..=chunk.len() {
            out.push(ABC[((n >> (18 - 6 * i)) & 63) as usize] as char);
        }
    }
    out
}

fn getrandom(buf: &mut [u8]) {
    let _ = rustls::crypto::ring::default_provider().secure_random.fill(buf);
}

// --- HTTPS vers le relais ------------------------------------------------------------

/// Réponse : code et corps.
pub struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
}

fn config(pin: Option<[u8; 32]>) -> Result<Arc<rustls::ClientConfig>> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let builder = rustls::ClientConfig::builder_with_provider(provider.clone()).with_safe_default_protocol_versions().context("versions TLS")?;
    let config = match pin {
        Some(fingerprint) => builder.dangerous().with_custom_certificate_verifier(Arc::new(Pinned { fingerprint, provider })).with_no_client_auth(),
        None => {
            let mut roots = rustls::RootCertStore::empty();
            roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            builder.with_root_certificates(roots).with_no_client_auth()
        }
    };
    Ok(Arc::new(config))
}

/// Une requête au relais (`Connection: close`, corps JSON facultatif).
pub fn request(relay: &RelayAddr, method: &str, path: &str, body: Option<&Value>, timeout: Duration) -> Result<Reply> {
    let payload = body.map(|b| b.to_string()).unwrap_or_default();
    let mut head = format!("{method} {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nContent-Length: {}\r\n", relay.web_authority(), payload.len());
    if body.is_some() {
        head.push_str("Content-Type: application/json\r\n");
    }
    head.push_str("\r\n");
    head.push_str(&payload);
    let raw = https_exchange(&relay.host, relay.port, relay.pin, head.as_bytes(), timeout)?;
    parse_reply(&raw)
}

/// Une requête HTTPS brute : la réponse entière (`Connection: close`).
fn https_exchange(host: &str, port: u16, pin: Option<[u8; 32]>, request: &[u8], timeout: Duration) -> Result<Vec<u8>> {
    let config = config(pin)?;
    let addrs: Vec<SocketAddr> = (host, port).to_socket_addrs().with_context(|| format!("{host} introuvable"))?.collect();
    let tcp = addrs.iter().find_map(|a| TcpStream::connect_timeout(a, timeout).ok()).with_context(|| format!("{host}:{port} injoignable"))?;
    tcp.set_read_timeout(Some(timeout))?;
    tcp.set_write_timeout(Some(timeout))?;
    let name = match host.parse::<IpAddr>() {
        Ok(ip) => ServerName::IpAddress(ip.into()),
        Err(_) => ServerName::try_from(host.to_string()).context("nom d'hôte invalide")?,
    };
    let conn = rustls::ClientConnection::new(config, name).context("connexion TLS")?;
    let mut tls = rustls::StreamOwned::new(conn, tcp);
    tls.write_all(request)?;
    let mut raw = Vec::new();
    match tls.read_to_end(&mut raw) {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => {}
        Err(e) => return Err(e).context(format!("lecture de la réponse de {host}")),
    }
    Ok(raw)
}

/// `https://hôte[:port]/chemin` : l'hôte, le port (443 par défaut) et le chemin.
pub fn split_https(url: &str) -> Option<(String, u16, String)> {
    let rest = url.strip_prefix("https://")?;
    let (authority, path) = match rest.find(['/', '?']) {
        Some(i) => (&rest[..i], if rest[i..].starts_with('?') { format!("/{}", &rest[i..]) } else { rest[i..].to_string() }),
        None => (rest, "/".to_string()),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !h.contains(']') || h.ends_with(']') => (h, p.parse().ok()?),
        _ => (authority, 443),
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    (!host.is_empty() && !host.contains(['@', ' '])).then(|| (host.to_string(), port, path))
}

/// La valeur d'un en-tête d'une réponse brute (sans la casse du nom).
pub fn header(raw: &[u8], name: &str) -> Option<String> {
    let end = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&raw[..end]).ok()?;
    head.lines().skip(1).find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.trim().eq_ignore_ascii_case(name).then(|| v.trim().to_string())
    })
}

/// Télécharge `url` en HTTPS (autorités du web), en suivant au plus cinq
/// redirections, toutes en HTTPS ; le corps d'une réponse 200.
pub fn download(url: &str, timeout: Duration) -> Result<Vec<u8>> {
    let mut url = url.to_string();
    for _ in 0..6 {
        let (host, port, path) = split_https(&url).with_context(|| format!("adresse refusée : {url}"))?;
        let authority = if port == 443 { host.clone() } else { format!("{host}:{port}") };
        let head = format!("GET {path} HTTP/1.1\r\nHost: {authority}\r\nConnection: close\r\nUser-Agent: KyberNow-Link-Setup\r\nAccept: */*\r\n\r\n");
        let raw = https_exchange(&host, port, None, head.as_bytes(), timeout)?;
        let reply = parse_reply(&raw)?;
        match reply.status {
            200 => return Ok(reply.body),
            301 | 302 | 303 | 307 | 308 => {
                let to = header(&raw, "location").context("redirection sans adresse")?;
                url = if to.starts_with('/') { format!("https://{authority}{to}") } else { to };
            }
            s => bail!("réponse {s} de {host}"),
        }
    }
    bail!("trop de redirections")
}

pub fn parse_reply(raw: &[u8]) -> Result<Reply> {
    let end = raw.windows(4).position(|w| w == b"\r\n\r\n").context("réponse HTTP incomplète")?;
    let head = std::str::from_utf8(&raw[..end]).context("en-têtes illisibles")?;
    let status: u16 = head.lines().next().and_then(|l| l.split_whitespace().nth(1)).and_then(|s| s.parse().ok()).context("ligne d'état illisible")?;
    let chunked = head.lines().any(|l| {
        let l = l.to_ascii_lowercase();
        l.starts_with("transfer-encoding:") && l.contains("chunked")
    });
    let body = &raw[end + 4..];
    Ok(Reply { status, body: if chunked { dechunk(body) } else { body.to_vec() } })
}

fn dechunk(mut rest: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while let Some(line_end) = rest.windows(2).position(|w| w == b"\r\n") {
        let size = usize::from_str_radix(std::str::from_utf8(&rest[..line_end]).unwrap_or("0").split(';').next().unwrap_or("0").trim(), 16).unwrap_or(0);
        rest = &rest[line_end + 2..];
        if size == 0 || rest.len() < size {
            out.extend_from_slice(&rest[..size.min(rest.len())]);
            break;
        }
        out.extend_from_slice(&rest[..size]);
        rest = rest.get(size + 2..).unwrap_or_default();
    }
    out
}

#[derive(Debug)]
struct Pinned {
    fingerprint: [u8; 32],
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(&self, end_entity: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: &ServerName<'_>, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, rustls::Error> {
        let seen: [u8; 32] = Sha256::digest(end_entity.as_ref()).into();
        if seen == self.fingerprint { Ok(ServerCertVerified::assertion()) } else { Err(rustls::Error::General("certificat du relais inattendu".into())) }
    }

    fn verify_tls12_signature(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(message, cert, dss, &self.provider.signature_verification_algorithms)
    }

    fn verify_tls13_signature(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(message, cert, dss, &self.provider.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}

// --- « Autre relais… » ----------------------------------------------------------------

/// Ce que l'installateur sait d'un relais saisi (`/v1/health`, `/v1/keys`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayProbe {
    pub address: String,
    pub ok: bool,
    pub version: Option<String>,
    pub accounts: bool,
    pub error: Option<String>,
}

pub fn probe(input: &str) -> RelayProbe {
    let Some(relay) = RelayAddr::parse(input) else {
        return RelayProbe { address: String::new(), ok: false, version: None, accounts: false, error: Some("bad_address".into()) };
    };
    let address = relay.to_string();
    let timeout = Duration::from_secs(6);
    let fail = |e: String| RelayProbe { address: address.clone(), ok: false, version: None, accounts: false, error: Some(e) };
    let health: Value = match request(&relay, "GET", "/v1/health", None, timeout) {
        Ok(r) if r.status == 200 => serde_json::from_slice(&r.body).unwrap_or_default(),
        Ok(r) => return fail(format!("HTTP {}", r.status)),
        Err(e) => return fail(format!("{e:#}")),
    };
    if health["ok"].as_bool() != Some(true) {
        return fail("ce n'est pas un relais KyberNow".into());
    }
    let accounts = request(&relay, "GET", "/v1/keys", None, timeout)
        .ok()
        .filter(|r| r.status == 200)
        .and_then(|r| serde_json::from_slice::<Value>(&r.body).ok())
        .is_some_and(|v| v["keys"].as_array().is_some_and(|k| !k.is_empty()));
    RelayProbe { address, ok: true, version: health["version"].as_str().map(str::to_string), accounts, error: None }
}

// --- La session d'appareil -------------------------------------------------------------

/// Ce que rend `POST /v1/devices/token`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DeviceSession {
    pub token: String,
    pub device: Named,
    pub account: AccountInfo,
    /// Le nom du relais (celui de ses jetons).
    #[serde(default)]
    pub relay: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Named {
    pub id: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountInfo {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub email: String,
}

/// Le corps de `POST /v1/devices/token` : le code du retour et le
/// vérificateur PKCE (un relais d'avant PKCE ignore `code_verifier`).
pub fn token_body(code: &str, verifier: &str) -> Value {
    json!({ "code": code, "code_verifier": verifier })
}

/// Échange le code du retour contre la session d'appareil.
pub fn exchange(relay: &RelayAddr, code: &str, verifier: &str) -> Result<DeviceSession> {
    let reply = request(relay, "POST", "/v1/devices/token", Some(&token_body(code, verifier)), Duration::from_secs(15))?;
    if reply.status != 200 {
        let v: Value = serde_json::from_slice(&reply.body).unwrap_or_default();
        bail!("le relais refuse le code ({}, {})", reply.status, v["error"].as_str().unwrap_or("?"));
    }
    let mut session: DeviceSession = serde_json::from_slice(&reply.body).context("réponse du relais illisible")?;
    if session.token.is_empty() {
        bail!("le relais n'a pas donné de session");
    }
    if session.relay.is_empty() {
        session.relay = relay.web_authority();
    }
    Ok(session)
}

/// Le compte tel que l'app le garde (`kybernow_core::account::Account`,
/// JSON) : le relais sous sa forme normale, le jeton, le compte, l'appareil.
pub fn app_account(relay: &RelayAddr, session: &DeviceSession) -> Value {
    json!({
        "relay": relay.to_string(),
        "token": session.token,
        "account": session.account,
        "device": session.device,
    })
}

/// La cible du Gestionnaire d'identification d'un compte : celle de l'app
/// (`Account::key`, `<relais>|<identifiant du compte>`).
pub fn credential_target(relay: &RelayAddr, session: &DeviceSession) -> String {
    format!("{CREDENTIAL_PREFIX}{relay}|{}", session.account.id)
}

/// Remet la session à l'app : le compte entier dans le Gestionnaire
/// d'identification, sous la cible de l'app (un compte déjà là est remplacé).
#[cfg(windows)]
pub fn store(relay: &RelayAddr, session: &DeviceSession) -> Result<()> {
    let blob = serde_json::to_vec(&app_account(relay, session))?;
    if blob.len() > MAX_BLOB {
        bail!("compte trop long pour le Gestionnaire d'identification ({} octets)", blob.len());
    }
    let shown = if session.account.email.is_empty() { &session.account.id } else { &session.account.email };
    write_credential(&credential_target(relay, session), shown, &blob)
}

#[cfg(windows)]
fn write_credential(target: &str, user: &str, blob: &[u8]) -> Result<()> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::Security::Credentials::{CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredWriteW};
    let mut target = crate::sys::wide(target);
    let mut user = crate::sys::wide(user);
    let cred = CREDENTIALW {
        Flags: 0,
        Type: CRED_TYPE_GENERIC,
        TargetName: target.as_mut_ptr(),
        Comment: std::ptr::null_mut(),
        LastWritten: FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 },
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_ptr() as *mut u8,
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        AttributeCount: 0,
        Attributes: std::ptr::null_mut(),
        TargetAlias: std::ptr::null_mut(),
        UserName: user.as_mut_ptr(),
    };
    if unsafe { CredWriteW(&cred, 0) } == 0 {
        bail!("compte non enregistré dans le Gestionnaire d'identification ({})", std::io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telechargement_adresses() {
        assert_eq!(split_https("https://go.microsoft.com/fwlink/p/?LinkId=2124703"), Some(("go.microsoft.com".into(), 443, "/fwlink/p/?LinkId=2124703".into())));
        assert_eq!(split_https("https://exemple.org:8443"), Some(("exemple.org".into(), 8443, "/".into())));
        assert_eq!(split_https("https://exemple.org?a=1"), Some(("exemple.org".into(), 443, "/?a=1".into())));
        assert_eq!(split_https("http://exemple.org/"), None);
        assert_eq!(split_https("https://moi@exemple.org/"), None);
        let raw = b"HTTP/1.1 302 Found\r\nLocation: https://cdn.exemple/x.exe\r\nContent-Length: 0\r\n\r\n";
        assert_eq!(header(raw, "location").as_deref(), Some("https://cdn.exemple/x.exe"));
        assert_eq!(header(raw, "set-cookie"), None);
    }

    #[test]
    fn adresses_ouvrables() {
        assert!(openable_url("https://share.kybernow.app/aide?a=1&b=2"));
        assert!(openable_url("https://x/?a&calc.exe"));
        for bad in ["http://x", "https://", "https:///a", "file:///c:/x", "https://x/a b", "https://x/\"a", "https://x/|calc", "https://x/^", "https://x\\y"] {
            assert!(!openable_url(bad), "{bad}");
        }
        assert!(!openable_url(&format!("https://x/{}", "a".repeat(3000))));
    }

    #[test]
    fn adresses() {
        let r = RelayAddr::parse("share.kybernow.app").unwrap();
        assert_eq!(r.origin(), "https://share.kybernow.app");
        let p = RelayAddr::parse(&format!("relais.exemple.org:9443#sha256:{}", ["AB"; 32].join(":"))).unwrap();
        assert_eq!(p.web_authority(), "relais.exemple.org:9443");
        assert_eq!(p.pin, Some([0xab; 32]));
        assert!(p.to_string().ends_with(&["ab"; 32].join(":")));
        for bad in ["", "a b", "relais:x", "relais#sha256:12"] {
            assert!(RelayAddr::parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn pages_et_retour() {
        let r = RelayAddr::parse("share.kybernow.app").unwrap();
        assert_eq!(
            login_url(&r, "PC de Léa", "abc", "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk", "fr"),
            "https://share.kybernow.app/compte/connexion?appareil=PC%20de%20L%C3%A9a&retour=kybernow%3A%2F%2Fcompte&etat=abc\
             &code_challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM&code_challenge_method=S256&lang=fr"
        );
        assert_eq!(parse_return("kybernow://compte?code=XYZ&etat=abc"), Some(Ok(("XYZ".into(), "abc".into()))));
        // Windows écrit parfois une barre avant le « ? ».
        assert_eq!(parse_return("kybernow://compte/?code=X%2BY&etat=a"), Some(Ok(("X+Y".into(), "a".into()))));
        assert_eq!(parse_return("kybernow://compte?erreur=annule&etat=abc"), Some(Err("annule".into())));
        assert_eq!(parse_return("https://share.kybernow.app/"), None);
        let origin = r.origin();
        assert_eq!(navigation("https://share.kybernow.app/compte/connexion", &origin), Navigation::Allow);
        assert!(matches!(navigation("kybernow://compte?code=1", &origin), Navigation::Return(_)));
        assert_eq!(navigation("https://share.kybernow.app.exemple.org/", &origin), Navigation::External);
        assert_eq!(navigation("file:///C:/", &origin), Navigation::Block);
        assert_eq!(new_state().len(), 32);
        assert_ne!(new_state(), new_state());
    }

    #[test]
    fn pkce() {
        // Vecteur de la RFC 7636 (annexe B).
        assert_eq!(pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        // Base64url sans remplissage (RFC 4648, § 10, en alphabet d'adresse).
        let rfc4648: [(&[u8], &str); 7] =
            [(b"", ""), (b"f", "Zg"), (b"fo", "Zm8"), (b"foo", "Zm9v"), (b"foob", "Zm9vYg"), (b"fooba", "Zm9vYmE"), (b"foobar", "Zm9vYmFy")];
        for (bytes, text) in rfc4648 {
            assert_eq!(base64url(bytes), text);
        }
        assert_eq!(base64url(&[0xfb, 0xff, 0xbf]), "-_-_");
        // Le vérificateur : 43 signes base64url, un par demande.
        let v = new_verifier();
        assert_eq!(v.len(), 43);
        assert!(v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'), "{v}");
        assert_ne!(v, new_verifier());
        // L'adresse porte le défi, jamais le vérificateur ; le corps porte le vérificateur.
        let r = RelayAddr::parse("share.kybernow.app").unwrap();
        let url = login_url(&r, "PC", "abc", &v, "en");
        assert!(url.contains(&format!("&code_challenge={}&code_challenge_method=S256&", pkce_challenge(&v))), "{url}");
        assert!(!url.contains(&v));
        assert_eq!(token_body("c0de/+x", &v), json!({ "code": "c0de/+x", "code_verifier": v }));
    }

    #[test]
    fn session_remise_a_l_app() {
        let s: DeviceSession = serde_json::from_str(
            r#"{"token":"t0k","device":{"id":"dev_1","name":"PC-BUREAU"},"account":{"id":"acc_1","name":"Léa","email":"lea@exemple.fr"},"relay":"share.kybernow.app"}"#,
        )
        .unwrap();
        let r = RelayAddr::parse("share.kybernow.app").unwrap();
        // La cible et le contenu de `store::save_account` de l'app (`Account::key`, `Account` en JSON).
        assert_eq!(credential_target(&r, &s), "KyberNowCompte:share.kybernow.app|acc_1");
        assert_eq!(
            app_account(&r, &s),
            json!({"relay":"share.kybernow.app","token":"t0k","account":{"id":"acc_1","name":"Léa","email":"lea@exemple.fr"},"device":{"id":"dev_1","name":"PC-BUREAU"}})
        );
        let p = RelayAddr::parse(&format!("relais.exemple.org:9443#SHA256:{}", ["AB"; 32].join(""))).unwrap();
        assert_eq!(credential_target(&p, &s), format!("KyberNowCompte:relais.exemple.org:9443#sha256:{}|acc_1", ["ab"; 32].join(":")));
    }

    #[test]
    fn reponse_decoupee() {
        let r = parse_reply(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\n{\"a\r\n3\r\n\":1\r\n1\r\n}\r\n0\r\n\r\n").unwrap();
        assert_eq!(r.body, b"{\"a\":1}");
    }
}
