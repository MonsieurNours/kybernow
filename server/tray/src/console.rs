//! Console d'administration : son adresse, et l'état qu'elle donne à l'ordinateur
//! local (`GET /api/local/state`) et ce que l'icône lui demande (partage,
//! prêt, demandes, enregistrement, mise à jour : `/api/local/…`, voir
//! `server/tray/view/src/command.rs`).
//!
//! Les routes `/api/local/*` exigent, en plus de l'adresse locale, le jeton
//! que la console tire à son démarrage et à chaque ouverture de session, et
//! qu'un agent copie dans le profil du compte (`%LOCALAPPDATA%\KyberNow\local-token`,
//! lisible par ce compte et les administrateurs) : l'icône l'envoie dans `x-kyber-local`.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::Value;

use crate::i18n::t;
use crate::http;

#[cfg(not(target_os = "linux"))]
fn env_dir(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(fallback))
}

/// `C:\Program Files\KyberNow\kybernow.json`, écrit par l'installateur et
/// complété par la console, sans secret et lisible par tous (modifiable par
/// les administrateurs seulement). L'icône ne lit rien dans
/// `C:\ProgramData\KyberNow` : ce dossier (où `kyber-admin.toml` garde
/// l'empreinte du mot de passe) est réservé à SYSTEM et aux administrateurs.
/// Relu quand il change (date et taille) : une réinstallation peut changer le
/// port ou le certificat ; sinon la copie en mémoire sert (il est demandé
/// plusieurs fois par seconde).
fn record() -> Option<Value> {
    use std::sync::Mutex;
    use std::time::SystemTime;
    static CACHE: Mutex<Option<(SystemTime, u64, Value)>> = Mutex::new(None);
    let path = record_path()?;
    let meta = std::fs::metadata(&path).ok()?;
    let stamp = (meta.modified().unwrap_or(SystemTime::UNIX_EPOCH), meta.len());
    let mut cache = CACHE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((modified, len, value)) = cache.as_ref()
        && (*modified, *len) == stamp
    {
        return Some(value.clone());
    }
    let value: Value = serde_json::from_slice(&std::fs::read(&path).ok()?).ok()?;
    *cache = Some((stamp.0, stamp.1, value.clone()));
    Some(value)
}

fn record_path() -> Option<std::path::PathBuf> {
    // Station Mac : `~/Library/Application Support/KyberNow/Station/kybernow.json`.
    #[cfg(target_os = "macos")]
    let json = env_dir("HOME", "/tmp").join("Library/Application Support/KyberNow/Station/kybernow.json");
    // Station Linux : `~/.local/share/kybernow/station/kybernow.json`
    // (posé par kybernow-station-setup, empreinte notée par Admin).
    #[cfg(target_os = "linux")]
    let json = crate::os::station_dir()?.join("kybernow.json");
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let json = env_dir("ProgramFiles", r"C:\Program Files").join(r"KyberNow\kybernow.json");
    Some(json)
}

/// Port de la console (`console_port`).
pub fn port() -> Option<u16> {
    record()?["console_port"].as_u64().and_then(|p| u16::try_from(p).ok())
}

/// Empreinte du certificat de la console (`console_fingerprint`, « sha256:… »),
/// écrite par `kyber-admin init` et par la console à chaque démarrage. Sans
/// elle (installation d'avant 0.2.6 dont la console n'a pas encore redémarré),
/// l'icône ne parle pas à la console.
pub fn fingerprint() -> Option<String> {
    record()?["console_fingerprint"].as_str().map(str::to_owned).filter(|f| !f.is_empty())
}

pub fn url(port: u16) -> String {
    format!("https://localhost:{port}/")
}

/// En-tête du jeton des routes locales.
const LOCAL_HEADER: &str = "x-kyber-local";

/// Jeton des routes locales, copié par la console dans le profil du compte.
pub fn local_token_path() -> Option<PathBuf> {
    // Station Mac : Admin tourne avec le compte de l'utilisateur, le jeton est dans ses données.
    if cfg!(target_os = "macos") {
        return std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support/KyberNow/Station/admin/local-token"));
    }
    // Station Linux : de même, dans les données d'Admin.
    #[cfg(target_os = "linux")]
    return crate::os::station_dir().map(|d| d.join("admin").join("local-token"));
    #[cfg_attr(target_os = "linux", allow(unreachable_code))]
    std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join(r"KyberNow\local-token"))
}

/// Relu à chaque appel : la console le renouvelle à chaque ouverture de
/// session et à chaque démarrage (un 403 veut dire qu'il a changé).
fn local_token() -> String {
    local_token_path().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| t.trim().to_string()).unwrap_or_default()
}

/// Admin répond, mais pas à ce compte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Locked;

/// Client épinglé sur le certificat de la console. Sans empreinte connue,
/// aucun appel n'aboutit.
pub struct Client {
    /// Empreinte sur laquelle le client est construit (relue par `watch`).
    pub fingerprint: Option<String>,
    http: Option<http::Client>,
}

impl Client {
    pub fn new() -> Self {
        let fingerprint = fingerprint();
        let http = fingerprint.as_deref().and_then(|fp| match http::Client::pinned(fp) {
            Ok(c) => Some(c),
            Err(e) => {
                eprintln!("certificat de la console : {e:#}");
                None
            }
        });
        Client { fingerprint, http }
    }

    fn get(&self, port: u16, path: &str, headers: &[(&str, &str)]) -> Option<http::Reply> {
        self.http.as_ref()?.call("GET", port, path, headers, Duration::from_secs(3)).ok()
    }

    /// La console a-t-elle un mot de passe ? (`GET /api/session`, sans compte)
    pub fn configured(&self, port: u16) -> Option<bool> {
        let reply = self.get(port, "/api/session", &[])?;
        let body: Value = serde_json::from_slice(&reply.body).ok()?;
        body["configured"].as_bool()
    }

    /// L'état de l'ordinateur, tel quel (`GET /api/local/state`) : `station_view`
    /// en tire tout ce que l'icône montre.
    /// `Err` : Admin répond, mais refuse le jeton de ce compte (la session en
    /// cours est celle d'une autre personne).
    pub fn state(&self, port: u16) -> Result<Option<Value>, Locked> {
        let token = local_token();
        let Some(reply) = self.get(port, "/api/local/state", &[(LOCAL_HEADER, &token)]) else { return Ok(None) };
        match reply.status {
            200 => Ok(serde_json::from_slice(&reply.body).ok()),
            401 | 403 => Err(Locked),
            _ => Ok(None),
        }
    }

    /// Une route locale avec le jeton local : la réponse telle quelle (code
    /// et corps), pour l'agent de console du prêt.
    pub fn local(&self, method: &str, port: u16, path: &str, body: Option<&Value>, timeout: Duration) -> anyhow::Result<http::Reply> {
        let Some(http) = self.http.as_ref() else {
            anyhow::bail!(t("tray.errors.certificateUnknown", &[]));
        };
        let token = local_token();
        let body = body.map(Value::to_string);
        http.send(method, port, path, &[("x-kyber-admin", "1"), (LOCAL_HEADER, &token)], body.as_deref().map(str::as_bytes), timeout)
    }

    /// Une demande à Admin (`station_view::command`), la réponse en JSON. Un
    /// refus (partage coupé, appareil en session…) donne son message, déjà
    /// dans la langue de l'icône.
    pub fn ask(&self, method: &str, port: u16, path: &str, body: Option<&Value>) -> anyhow::Result<Value> {
        let failed = |error: &dyn std::fmt::Display| anyhow::anyhow!(t("tray.errors.askFailed", &[("error", error)]));
        // Chercher une version peut attendre GitHub.
        let reply = self.local(method, port, path, body, Duration::from_secs(30)).map_err(|e| failed(&format!("{e:#}")))?;
        let value = serde_json::from_slice::<Value>(&reply.body).unwrap_or(Value::Null);
        if reply.status >= 400 {
            return Err(match value["error"].as_str() {
                Some(message) => anyhow::anyhow!(message.to_string()),
                None => failed(&describe(&reply)),
            });
        }
        Ok(value)
    }

    /// « Redémarrer la Station » par Admin (`POST /api/local/station/restart`,
    /// STWIN-45), après la confirmation de l'icône : `Ok(true)` lancé,
    /// `Ok(false)` Admin ne répond pas (ou n'a pas la route : avant la 0.11.8),
    /// une erreur avec son message s'il refuse (une minute entre deux, prêt
    /// en cours).
    pub fn station_restart(&self, port: u16) -> anyhow::Result<bool> {
        let Ok(reply) = self.local("POST", port, "/api/local/station/restart", Some(&serde_json::json!({ "force": true })), Duration::from_secs(10)) else {
            return Ok(false);
        };
        match reply.status {
            200..=299 => Ok(true),
            404 => Ok(false),
            _ => {
                let message = serde_json::from_slice::<Value>(&reply.body).ok().and_then(|v| v["error"].as_str().map(str::to_owned));
                anyhow::bail!(message.unwrap_or_else(|| describe(&reply)))
            }
        }
    }
}

/// « 403 : jeton local absent ou périmé », d'après le JSON d'erreur de la console.
fn describe(reply: &http::Reply) -> String {
    let message = serde_json::from_slice::<Value>(&reply.body).ok().and_then(|v| v["error"].as_str().map(str::to_owned));
    match message {
        Some(m) => format!("{} : {m}", reply.status),
        None => reply.status.to_string(),
    }
}

/// Code d'initialisation écrit par la console quand son mot de passe a été
/// effacé (lisible en administrateur seulement).
#[cfg(windows)]
pub fn data_setup_code_path() -> PathBuf {
    env_dir("ProgramData", r"C:\ProgramData").join(r"KyberNow\setup-code.txt")
}

/// Copie du code laissée par la partie élevée de « Réinitialiser le mot de
/// passe » dans le profil du compte (`%LOCALAPPDATA%\KyberNow\setup-code.txt`).
#[cfg(windows)]
pub fn handoff_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join(r"KyberNow\setup-code.txt"))
}

pub fn read_code(path: &std::path::Path) -> Option<String> {
    std::fs::read_to_string(path).ok().map(|c| c.trim().to_string()).filter(|c| !c.is_empty())
}

/// Code d'initialisation pour l'icône ordinaire : la copie laissée par la
/// partie élevée (lue puis effacée), sinon celui de ProgramData si ce compte
/// peut le lire.
#[cfg(windows)]
pub fn take_setup_code() -> Option<String> {
    if let Some(path) = handoff_path()
        && let Some(code) = read_code(&path)
    {
        let _ = std::fs::remove_file(&path);
        return Some(code);
    }
    read_code(&data_setup_code_path())
}
