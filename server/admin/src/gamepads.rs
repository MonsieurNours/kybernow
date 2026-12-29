//! Manettes de la Station : `gamepads` de `GET /api/stream/info`
//! (docs/station-macos.md, « Manettes »).
//!
//! Sous Windows, les manettes passent par ViGEmBus : toujours annoncées. Sur
//! Mac, kynputserver les crée par l'aide « KyberNow Manettes » (CoreHID), que
//! macOS n'autorise qu'avec le droit d'Apple `com.apple.developer.hid.virtual.device` :
//! `kybernow-gamepads --check` le dit, une fois par lancement d'Admin (le droit
//! ne change qu'avec une mise à jour de l'app).
//!
//! `dualsense` : les jeux y voient une vraie DualSense (docs/dualsense.md) :
//! sur Mac avec ces manettes, sous Linux quand `/dev/uhid` est ouvert à cet
//! utilisateur (règle udev du paquet), pas encore sous Windows, où une manette
//! PlayStation devient une DualShock 4.
//!
//! `reason` quand elles manquent : `helper` (aide absente : Mac de
//! développement, app incomplète), `entitlement` (macOS refuse : Apple n'a
//! pas encore accordé le droit).

use serde_json::{json, Value};

pub fn info() -> Value {
    match unavailable() {
        None => json!({ "available": true, "reason": null, "dualsense": dualsense() }),
        Some(reason) => json!({ "available": false, "reason": reason, "dualsense": false }),
    }
}

/// Appelé quand les manettes sont là.
fn dualsense() -> bool {
    if cfg!(target_os = "linux") {
        std::fs::OpenOptions::new().write(true).open("/dev/uhid").is_ok()
    } else {
        cfg!(target_os = "macos")
    }
}

#[cfg(not(target_os = "macos"))]
fn unavailable() -> Option<&'static str> {
    None
}

#[cfg(target_os = "macos")]
fn unavailable() -> Option<&'static str> {
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::OnceLock;
    use std::time::Duration;

    /// Comme kynputserver (correctif Kyber Mac 0011) : `KYBERNOW_GAMEPADS_HELPER`,
    /// sinon l'aide de l'app, à côté de kyber-admin.
    fn helper() -> Option<PathBuf> {
        std::env::var_os("KYBERNOW_GAMEPADS_HELPER")
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                let exe = std::env::current_exe().ok()?;
                Some(exe.parent()?.join("../Helpers/KyberNow Manettes.app/Contents/MacOS/kybernow-gamepads"))
            })
            .filter(|p| p.is_file())
    }

    static CHECK: OnceLock<Option<&'static str>> = OnceLock::new();
    *CHECK.get_or_init(|| {
        let Some(path) = helper() else {
            tracing::info!("manettes indisponibles : aide KyberNow Manettes absente");
            return Some("helper");
        };
        let mut cmd = Command::new(&path);
        cmd.arg("--check");
        let code = match crate::proc::run(cmd, Duration::from_secs(5)) {
            Ok(out) => out.code(),
            Err(crate::proc::Failure::Spawn(e)) => {
                tracing::warn!("manettes : aide {} non lancée : {e}", path.display());
                return Some("helper");
            }
            Err(crate::proc::Failure::Timeout { .. }) => None,
        };
        match code {
            Some(0) => None,
            Some(2) => {
                tracing::info!(
                    "manettes indisponibles : macOS refuse les manettes virtuelles (droit d'Apple \
                     com.apple.developer.hid.virtual.device pas encore accordé)"
                );
                Some("entitlement")
            }
            other => {
                tracing::warn!("manettes : vérification de l'aide sans réponse claire ({other:?})");
                Some("helper")
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shape() {
        let v = info();
        let available = v["available"].as_bool().unwrap();
        assert_eq!(available, v["reason"].is_null());
        let dualsense = v["dualsense"].as_bool().unwrap();
        assert!(!dualsense || (available && !cfg!(windows)));
        if !available {
            assert!(["helper", "entitlement"].contains(&v["reason"].as_str().unwrap()));
        }
    }
}
