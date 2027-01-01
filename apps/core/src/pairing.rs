//! Ajouter un ordinateur par code (docs/link-ui.md, « Ajouter un ordinateur ») : l'app et la Station calculent chacune le
//! code, à partir du certificat et de deux valeurs tirées au hasard ([`kybernow_tunnel::pairing`]). Il ne circule pas.
//!
//! Une Station d'avant la 0.90 ne sait pas le faire : la personne compare d'abord l'empreinte de l'ordinateur, puis une
//! console épinglée sur elle envoie un code tiré ici.

use std::time::Duration;

use kybernow_tunnel::pairing as common;
use serde::Serialize;

use crate::console::{Console, ConsoleError, DeviceInfo, Result};

/// Une demande faite : son identifiant ([`Console::pair_status`]), le code à montrer, et l'empreinte de l'ordinateur, à
/// épingler pour toute la suite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PairAsked {
    pub id: String,
    pub code: String,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum PairBegin {
    Ready(PairAsked),
    /// L'échange n'a pas abouti (une Station d'avant la 0.90) : faire comparer cette empreinte, puis demander de nouveau,
    /// épinglé sur elle, avec `compared`.
    Old { fingerprint: String },
}

const TIMEOUT: Duration = Duration::from_secs(6);

impl Console {
    /// Demande l'accès à cet ordinateur, sans compte, avec un code à comparer. `compared` : la personne a comparé
    /// l'empreinte attendue par cette console, ou l'a lue sur l'écran de l'ordinateur ; une annonce du réseau ou un lien
    /// ne comptent pas. Une erreur : pas de réponse, un autre certificat que celui attendu, trop de demandes (429), ou le
    /// refus d'une Station d'avant la 0.90.
    pub fn pair_ask(&self, device: &DeviceInfo, compared: bool) -> Result<PairBegin> {
        match self.pair_begin(device)? {
            PairBegin::Old { .. } if compared && self.pinned().is_some() => self.pair_old(device).map(PairBegin::Ready),
            other => Ok(other),
        }
    }

    /// L'échange. Tout ce qui n'aboutit pas mène à [`PairBegin::Old`], jamais à un code sans comparaison.
    fn pair_begin(&self, device: &DeviceInfo) -> Result<PairBegin> {
        let begun = self.pair_step("api/pair/start", serde_json::json!({ "device": device }))?;
        let fingerprint = self.fingerprint_seen().ok_or_else(|| ConsoleError::Network("certificat absent".into()))?;
        let old = PairBegin::Old { fingerprint: fingerprint.clone() };
        let field = |v: &serde_json::Value, k: &str| v.get(k).and_then(|x| x.as_str()).map(str::to_owned);
        let Some((id, commit)) = begun.and_then(|v| Some((field(&v, "id").filter(|i| is_id(i))?, field(&v, "commit")?))) else {
            return Ok(old);
        };
        let app = common::nonce();
        let answer = self.pair_step(&format!("api/pair/start/{id}"), serde_json::json!({ "nonce": common::to_hex(&app) }))?;
        let station = answer.and_then(|v| common::from_hex(&field(&v, "nonce")?)).filter(|n| common::opens(&commit, n));
        let code = station.and_then(|n| common::code(&fingerprint, &app, &n, &device.id, &device.name));
        Ok(match code {
            Some(code) => PairBegin::Ready(PairAsked { id, code, fingerprint }),
            None => old,
        })
    }

    /// Un des deux appels. `None` : une réponse qui n'en est pas une.
    fn pair_step(&self, path: &str, body: serde_json::Value) -> Result<Option<serde_json::Value>> {
        match self.request("POST", path, TIMEOUT).send_json(body) {
            Ok(r) => Ok(r.into_json().ok()),
            Err(ureq::Error::Status(status, _)) if status != 429 => Ok(None),
            Err(e) => Err(self.failure(e)),
        }
    }

    /// La demande à une Station d'avant la 0.90, avec un code tiré ici. Refusée sans empreinte attendue.
    fn pair_old(&self, device: &DeviceInfo) -> Result<PairAsked> {
        let Some(fingerprint) = self.pinned().map(str::to_owned) else {
            return Err(ConsoleError::Invalid("empreinte pas comparée".into()));
        };
        let code = format!("{:06}", u64::from_be_bytes(common::nonce()[..8].try_into().expect("huit octets")) % 1_000_000);
        let r = self.request("POST", "api/pair/request", TIMEOUT).send_json(serde_json::json!({ "code": code, "device": device }));
        let v: serde_json::Value = self.read(r)?;
        let id = v.get("id").and_then(|i| i.as_str()).map(str::to_owned);
        let id = id.ok_or_else(|| ConsoleError::Invalid(crate::i18n::tr(crate::i18n::current(), "console.no_request_id", &[])))?;
        Ok(PairAsked { id, code, fingerprint })
    }
}

/// Un identifiant d'échange, qui finit dans une adresse.
fn is_id(s: &str) -> bool {
    (1..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

#[cfg(test)]
#[path = "pairing_tests.rs"]
mod tests;
