//! Fenêtre de mise à jour (icône de la barre des menus) : ce qu'Admin sait de
//! la dernière version, puis l'installation, suivie jusqu'au retour de la
//! Station dans la nouvelle version.
//!
//! Admin fait tout le travail, comme sous Windows : recherche sur GitHub,
//! manifeste signé, téléchargement vérifié, puis son applicateur Mac
//! (`server/admin/src/update/mac.rs`) remplace l'app et relance la Station,
//! ou remet l'ancienne si la nouvelle ne répond pas. Cette fenêtre lui parle
//! par ses routes locales (`/api/local/update…`), avec le jeton local et son
//! certificat épinglé, comme l'icône.

use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde_json::Value;

use super::commands::{Emit, Event, UpdatePhase};
use super::http::Client;
use crate::i18n::t;

fn client() -> Result<(Client, u16, String)> {
    let record = super::read_record().context("KyberNow Station n'est pas installée")?;
    let fingerprint = record.console_fingerprint.context("certificat d'Admin inconnu (Admin n'a pas encore démarré)")?;
    let token = std::fs::read_to_string(super::admin_dir().join("local-token")).map(|t| t.trim().to_string()).unwrap_or_default();
    Ok((Client::pinned(&fingerprint)?, record.console_port, token))
}

fn call(method: &str, path: &str, body: Option<&[u8]>, timeout: Duration) -> Result<Value> {
    let (client, port, token) = client()?;
    let reply = client.send(method, port, path, &[("x-kyber-local", &token), ("x-kyber-admin", "1")], body, timeout)?;
    let v: Value = serde_json::from_slice(&reply.body).unwrap_or_default();
    if reply.status != 200 {
        bail!("{}", v["error"].as_str().or(v["message"].as_str()).unwrap_or("KyberNow Admin a refusé"));
    }
    Ok(v)
}

/// Points des notes de version (listes Markdown), sans leur balisage.
fn bullets(notes: &str) -> Vec<String> {
    notes
        .lines()
        .filter_map(|l| l.trim().strip_prefix("- ").or_else(|| l.trim().strip_prefix("* ")))
        .map(|l| l.replace("**", "").replace('`', "").trim().to_string())
        .filter(|l| !l.is_empty())
        .take(4)
        .collect()
}

fn info_from(status: &Value) -> Event {
    let current = status["current"].as_str().map(str::to_string).unwrap_or_else(|| crate::VERSION.into());
    let available = status["available"].as_bool() == Some(true);
    let version = available.then(|| status["latest"].as_str().map(str::to_string)).flatten();
    let refusal = (available && status["installable"].as_bool() != Some(true))
        .then(|| status["verify_error"].as_str().or(status["install_error"].as_str()).map(str::to_string))
        .flatten();
    Event::UpdateInfo {
        current,
        version,
        notes: status["notes"].as_str().map(bullets).unwrap_or_default(),
        page: status["page"].as_str().map(str::to_string),
        session: status["session"].as_str().map(str::to_string),
        refusal,
    }
}

/// Recherche la dernière version (GitHub, par Admin), puis l'état.
pub fn info() -> Event {
    let _ = call("POST", "/api/local/update/check", None, Duration::from_secs(20));
    match call("GET", "/api/local/update", None, Duration::from_secs(5)) {
        Ok(status) => info_from(&status),
        Err(e) => Event::UpdateFailed { message: format!("{e:#}") },
    }
}

/// Version d'Admin qui répond (sans compte : `/api/session`), `None` s'il est arrêté.
fn running_version() -> Option<String> {
    call("GET", "/api/session", None, Duration::from_secs(3)).ok().and_then(|v| v["version"].as_str().map(str::to_string))
}

/// Admin laisse 150 s à la nouvelle version, puis remet l'ancienne et la
/// relance (server/admin/src/update/mac.rs) : on attend la fin des deux.
const PATIENCE: Duration = Duration::from_secs(300);
/// L'ancienne version répond un peu avant que l'applicateur écrive sa raison.
const REASON: Duration = Duration::from_secs(20);

/// Lance l'installation et la suit : téléchargement et vérification par
/// Admin, arrêt de la Station, retour dans la nouvelle version, sinon la
/// raison écrite par l'applicateur (`update/resultat.json`).
pub fn start(emit: &Emit) {
    let progress = |phase, percent| emit(Event::UpdateProgress { phase, percent });
    progress(UpdatePhase::Download, 5.0);
    let before = running_version();
    let version = match call("POST", "/api/local/update/install", Some(br#"{"force":true}"#), Duration::from_secs(600)) {
        Ok(v) => v["version"].as_str().unwrap_or_default().to_string(),
        Err(e) => return emit(Event::UpdateFailed { message: format!("{e:#}") }),
    };
    progress(UpdatePhase::Install, 55.0);
    let start = Instant::now();
    let end = follow(&version, before.as_deref(), running_version, failure, || progress(UpdatePhase::Restart, 75.0), || {
        std::thread::sleep(Duration::from_secs(2));
        start.elapsed()
    });
    emit(match end {
        Ok(()) => Event::UpdateDone { version },
        Err(message) => Event::UpdateFailed { message },
    });
}

/// Suit la Station jusqu'à la nouvelle version, ou dit pourquoi elle n'y est
/// pas. `pause` attend un peu, puis rend le temps passé depuis le début.
fn follow(
    version: &str,
    before: Option<&str>,
    running: impl Fn() -> Option<String>,
    failure: impl Fn() -> Option<Value>,
    restarting: impl Fn(),
    mut pause: impl FnMut() -> Duration,
) -> Result<(), String> {
    let (mut down, mut back) = (false, None);
    loop {
        let elapsed = pause();
        let now = running();
        if now.as_deref() == Some(version) {
            return Ok(());
        }
        // Admin efface la raison précédente avant de commencer : celle-ci est la bonne.
        if let Some(failure) = failure() {
            return Err(explain(&failure, before));
        }
        match now {
            None if !down => {
                down = true;
                restarting();
            }
            Some(v) if down && Some(v.as_str()) == before && elapsed >= *back.get_or_insert(elapsed) + REASON => {
                return Err(t("mac.update.back", &[("version", &v)]));
            }
            _ => {}
        }
        if elapsed >= PATIENCE {
            return Err(t("mac.update.silent", &[]));
        }
    }
}

/// Ce que la Station est devenue, puis la raison de l'applicateur (en
/// français, comme son journal).
fn explain(failure: &Value, before: Option<&str>) -> String {
    let yes = |key: &str| failure[key].as_bool() == Some(true);
    let version = before.unwrap_or(crate::VERSION);
    let state = if yes("undo_failed") {
        t("mac.update.stuck", &[])
    } else {
        t(if yes("rolled_back") { "mac.update.back" } else { "mac.update.kept" }, &[("version", &version)])
    };
    let reason = failure["message"].as_str().unwrap_or_default();
    let reason = reason.strip_prefix("version remise en place: ").or_else(|| reason.strip_prefix("retour arrière: ")).unwrap_or(reason);
    if reason.is_empty() { state } else { format!("{state} {}", t("mac.update.reason", &[("reason", &reason)])) }
}

/// L'échec écrit par l'applicateur.
fn failure() -> Option<Value> {
    let v: Value = serde_json::from_slice(&std::fs::read(super::admin_dir().join("update").join("resultat.json")).ok()?).ok()?;
    (v["ok"].as_bool() == Some(false)).then_some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_become_bullets() {
        let notes = "## 1.0.1\n\n- **Écrans** du Mac éteints plus vite\n* Son `7.1` vers le téléviseur\nTexte libre\n";
        assert_eq!(bullets(notes), vec!["Écrans du Mac éteints plus vite", "Son 7.1 vers le téléviseur"]);
    }

    #[test]
    fn a_refused_version_says_why() {
        let status = serde_json::json!({ "current": "1.0.0", "available": true, "latest": "1.0.1", "installable": false, "verify_error": "réinstallez", "session": "iPhone" });
        match info_from(&status) {
            Event::UpdateInfo { version, refusal, session, .. } => {
                assert_eq!(version.as_deref(), Some("1.0.1"));
                assert_eq!(refusal.as_deref(), Some("réinstallez"));
                assert_eq!(session.as_deref(), Some("iPhone"));
            }
            other => panic!("{other:?}"),
        }
    }

    /// Joue une mise à jour : à chaque pas de 2 s, la version qui répond et la raison écrite.
    fn play(running: impl Fn(u64) -> Option<&'static str>, reason: impl Fn(u64) -> Option<Value>) -> (Result<(), String>, u64) {
        let now = std::cell::Cell::new(0);
        let end = follow("1.0.1", Some("1.0.0"), || running(now.get()).map(str::to_string), || reason(now.get()), || {}, || {
            now.set(now.get() + 2);
            Duration::from_secs(now.get())
        });
        (end, now.get())
    }

    #[test]
    fn une_station_qui_revient_en_arriere_dit_pourquoi() {
        let why = || Some(serde_json::json!({ "ok": false, "rolled_back": true, "message": "version remise en place: Admin muet" }));
        // Nouvelle version muette 150 s, ancienne relancée, raison écrite 4 s plus tard.
        let (end, at) = play(|s| if s < 4 || s >= 190 { Some("1.0.0") } else { None }, |s| (s >= 194).then(why).flatten());
        let message = end.unwrap_err();
        assert!(message.contains("1.0.0") && message.contains("Admin muet") && !message.contains("remise en place"), "{message}");
        assert_eq!(at, 194);
        // Une nouvelle version lente, mais dans le temps laissé par Admin.
        assert_eq!(play(|s| (s >= 230).then_some("1.0.1"), |_| None), (Ok(()), 230));
        // Sans raison écrite, on dit quand même où en est la Station.
        let (end, at) = play(|s| if s < 4 || s >= 100 { Some("1.0.0") } else { None }, |_| None);
        assert!(end.unwrap_err().contains("1.0.0"));
        assert_eq!(at, 120);
        // Plus rien ne répond : 5 minutes, pas 3.
        assert_eq!(play(|_| None, |_| None).1, PATIENCE.as_secs());
    }

    #[test]
    fn chaque_echec_a_sa_phrase() {
        let say = |v: Value| explain(&v, Some("1.0.0"));
        let kept = say(serde_json::json!({ "message": "signature invalide" }));
        let stuck = say(serde_json::json!({ "undo_failed": true, "message": "retour arrière: disque" }));
        assert!(kept.contains("1.0.0") && kept.contains("signature invalide"));
        assert!(!stuck.contains("1.0.0") && stuck.ends_with("disque"));
    }
}
