//! Un appel qu'Admin n'accepte que de cet appareil-ci (docs/droits.md, « La
//! clé à chaque appel ») : signé avec sa clé, pour cette Station, ce défi, cette
//! route et ce corps. Le défi est demandé au premier appel, gardé par la
//! console, et redemandé quand la Station n'en veut plus.

use std::time::Duration;

use kybernow_tunnel::device::{self, CHALLENGE_HEADER, Call, PROOF_HEADER};
use serde_json::{Value, json};

use crate::account::Reply;
use crate::console::{Answer, Console, ConsoleError};

type Result<T> = std::result::Result<T, ConsoleError>;

/// Le défi en cours et le dernier numéro signé avec lui.
#[derive(Default)]
pub(crate) struct Challenge {
    id: Option<String>,
    number: u64,
}

impl Console {
    /// `path` : sans la barre du début (« api/… »), comme pour les autres appels.
    #[cfg_attr(not(test), expect(dead_code, reason = "servira à la connexion directe et aux appareils proches"))]
    pub(crate) fn signed_call(&self, context: &str, method: &str, path: &str, body: Option<&Value>, within: Duration) -> Result<Answer> {
        let body = body.map(|b| b.to_string().into_bytes()).unwrap_or_default();
        let once = || self.retry_on_refused_token(|| self.signed_once(context, method, path, &body, within));
        match once()? {
            // Rien n'a été fait : la preuve est vérifiée avant tout.
            Answer::Refused(r) if wants_challenge(&r) => {
                self.challenge.lock().unwrap().id = None;
                once()
            }
            answer => Ok(answer),
        }
    }

    fn signed_once(&self, context: &str, method: &str, path: &str, body: &[u8], within: Duration) -> Result<Answer> {
        let (challenge, number) = self.next_number(within)?;
        let station = self.fingerprint_seen().unwrap_or_default();
        let route = format!("/{path}");
        let call = Call { context, station: &station, challenge: &challenge, number, method, path: &route, body };
        let proof = device::local_call_proof(&call).ok_or_else(no_key)?;
        let request = self.request(method, path, within).set(PROOF_HEADER, &proof).set(CHALLENGE_HEADER, &format!("{challenge}.{number}"));
        let sent = if body.is_empty() { request.call() } else { request.set("Content-Type", "application/json").send_bytes(body) };
        match self.answer(sent)? {
            // Le jeton du compte, ou le mot de passe : comme pour tout appel.
            Answer::Refused(r) if r.status == 401 && !wants_challenge(&r) => Err(self.refused(r.status, Some(r.body))),
            answer => Ok(answer),
        }
    }

    /// Le défi et un numéro neuf ; un seul fil demande le défi, les autres l'attendent.
    fn next_number(&self, within: Duration) -> Result<(String, u64)> {
        let mut c = self.challenge.lock().unwrap();
        if c.id.is_none() {
            let key = device::local_public().ok_or_else(no_key)?;
            let sent = self.request("POST", "api/device/challenge", within).send_json(json!({ "key": key }));
            let answer: Value = self.read(sent)?;
            let id = answer["challenge"].as_str().ok_or_else(|| ConsoleError::Invalid("défi absent".into()))?;
            *c = Challenge { id: Some(id.to_string()), number: 0 };
        }
        c.number += 1;
        Ok((c.id.clone().unwrap_or_default(), c.number))
    }
}

fn wants_challenge(r: &Reply) -> bool {
    r.status == 401 && r.body.get("code").and_then(Value::as_str) == Some("challenge")
}

fn no_key() -> ConsoleError {
    ConsoleError::Invalid("cet appareil n'a pas de clé".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::console::tests::fake_admin_pinned;

    const WITHIN: Duration = Duration::from_secs(5);

    #[test]
    fn un_defi_refuse_est_redemande_une_fois() {
        device::set_local(&[3; 32], "essai");
        let given = |id| (200, "", id);
        let (port, seen, fp) = fake_admin_pinned(vec![
            given(r#"{"challenge":"un"}"#),
            (200, "", "{}"),
            (200, "", "{}"),
            (401, "", r#"{"code":"challenge"}"#),
            given(r#"{"challenge":"deux"}"#),
            (200, "", "{}"),
            (403, "", r#"{"code":"bad_proof"}"#),
        ]);
        let c = Console::new("127.0.0.1", port, "lea", "secret", Some(fp));
        let call = || c.signed_call("kn-essai/1", "POST", "api/x", Some(&json!({ "a": 1 })), WITHIN).unwrap();
        for _ in 0..3 {
            assert!(matches!(call(), Answer::Ok(_)));
        }
        assert!(matches!(call(), Answer::Refused(r) if r.status == 403), "un autre refus ne se rejoue pas");
        let paths: Vec<bool> = seen.lock().unwrap().iter().map(|(line, _)| line.contains("/api/device/challenge")).collect();
        assert_eq!(paths, [true, false, false, false, true, false, false]);
        assert_eq!((c.challenge.lock().unwrap().id.as_deref(), c.challenge.lock().unwrap().number), (Some("deux"), 2));
    }
}
