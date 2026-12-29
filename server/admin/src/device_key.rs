//! La clé d'un appareil, prouvée à chaque appel (docs/droits.md, « La clé à
//! chaque appel »). Un compte de l'ordinateur peut servir à plusieurs
//! appareils, et un appareil annonce lui-même son identifiant : pour ce qui ne
//! doit valoir que pour un seul, l'app signe l'appel avec sa clé. Sans clé
//! (client web, app d'avant), ces routes sont refusées, et le reste marche.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode};
use kybernow_tunnel::device::{self, CHALLENGE_HEADER, Call, PROOF_HEADER};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::AppState;
use crate::api::{Refusal, stream_user};
use crate::i18n::Msg;
use crate::rights::{self, Who};

/// Un défi sert dix minutes ; l'app en redemande un ensuite.
const LIFE: Duration = Duration::from_secs(600);
/// Défis gardés, par clé, par compte, puis en tout : le plus ancien laisse sa
/// place. Un appareil d'un compte partagé ne chasse pas celui d'un autre.
const MAX_PER_KEY: usize = 4;
const MAX_PER_USER: usize = 64;
const MAX: usize = 512;

/// Un défi donné à cette clé, sous ce compte.
struct Challenge {
    user: String,
    key: String,
    until: Instant,
    /// Le plus grand numéro vu, et les 64 derniers : deux appels faits en
    /// même temps peuvent arriver dans le désordre, jamais deux fois.
    last: u64,
    seen: u64,
}

impl Challenge {
    /// Ce numéro sert pour la première fois.
    fn take(&mut self, number: u64) -> bool {
        if number > self.last {
            let by = number - self.last;
            self.seen = if by >= 64 { 0 } else { self.seen << by } | 1;
            self.last = number;
            return true;
        }
        let back = self.last - number;
        if number == 0 || back >= 64 || self.seen & (1 << back) != 0 {
            return false;
        }
        self.seen |= 1 << back;
        true
    }
}

#[derive(Default)]
pub struct Challenges(Mutex<HashMap<String, Challenge>>);

impl Challenges {
    fn issue(&self, user: &str, key: &str) -> String {
        let (mut all, now) = (self.0.lock().unwrap(), Instant::now());
        all.retain(|_, c| c.until > now);
        let mine = |c: &Challenge| c.user == user && c.key == key;
        keep_under(&mut all, MAX_PER_KEY, mine);
        keep_under(&mut all, MAX_PER_USER, |c| c.user == user);
        keep_under(&mut all, MAX, |_| true);
        let id = kybernow_tunnel::id::random_id();
        all.insert(id.clone(), Challenge { user: user.into(), key: key.into(), until: now + LIFE, last: 0, seen: 0 });
        id
    }

    /// Ce numéro de ce défi, pour ce compte et cette clé : une seule fois.
    fn take(&self, id: &str, number: u64, user: &str, key: &str) -> bool {
        let mut all = self.0.lock().unwrap();
        all.get_mut(id).is_some_and(|c| c.until > Instant::now() && c.user == user && c.key == key && c.take(number))
    }
}

/// Fait une place parmi ceux-là, s'ils sont déjà `max`.
fn keep_under(all: &mut HashMap<String, Challenge>, max: usize, of: impl Fn(&Challenge) -> bool) {
    while all.values().filter(|c| of(c)).count() >= max {
        let oldest = all.iter().filter(|(_, c)| of(c)).min_by_key(|(_, c)| c.until).map(|(id, _)| id.clone());
        all.remove(&oldest.unwrap_or_default());
    }
}

/// L'appareil qui fait cet appel, et lui seul.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proved {
    /// Sa clé publique, en base64 : ce qui le désigne.
    pub key: String,
    /// Le compte Kyber sous lequel il appelle.
    pub user: String,
    /// Son entrée, s'il vient avec un compte KyberNow.
    pub entry: Option<String>,
    /// Son code (« KQ7M-4XPA »), pour l'afficher ; trop court pour décider d'un droit.
    pub code: String,
}

fn no_proof() -> Refusal {
    Refusal::new(StatusCode::FORBIDDEN, "bad_proof", Msg::new("rights.noProof"))
}

/// Pas de défi, ou plus celui-là : l'app en demande un et refait l'appel.
fn challenge_wanted() -> Refusal {
    Refusal::new(StatusCode::UNAUTHORIZED, "challenge", Msg::new("rights.noProof"))
}

/// Le compte Kyber de cet appel, son entrée, la clé déjà prouvée avec son jeton.
fn account(s: &AppState, headers: &HeaderMap) -> Result<(String, Option<String>, Option<String>), Refusal> {
    let who = rights::caller(s, headers)?.who;
    let user = stream_user(s, headers)?;
    match who {
        Who::Kyber(_) => Ok((user, None, None)),
        Who::KyberNow { entry, key, .. } => Ok((user, Some(entry), key)),
        // Une page n'a pas de clé.
        Who::Admin => Err(no_proof()),
    }
}

/// Vérifie qu'un appareil signe bien cet appel. `path` : avec ses paramètres.
/// À faire avant tout effet : un même appel ne passe pas deux fois.
#[cfg_attr(not(test), expect(dead_code, reason = "servira à la connexion directe et aux appareils proches"))]
pub fn proved(s: &AppState, headers: &HeaderMap, method: &Method, path: &str, body: &[u8], context: &str) -> Result<Proved, Refusal> {
    let (user, entry, known) = account(s, headers)?;
    let word = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
    let (challenge, number) = word(CHALLENGE_HEADER).and_then(|v| v.split_once('.')).ok_or_else(challenge_wanted)?;
    let number: u64 = number.parse().map_err(|_| no_proof())?;
    let station = s.tls_fingerprint.as_deref().ok_or_else(no_proof)?;
    let call = Call { context, station, challenge, number, method: method.as_str(), path, body };
    let key = word(PROOF_HEADER).and_then(|p| device::verify_call(p, &call)).ok_or_else(no_proof)?;
    // Un compte KyberNow a déjà prouvé une clé avec son jeton : c'est la même.
    if entry.is_some() && known.as_ref() != Some(&key) {
        return Err(no_proof());
    }
    if !s.challenges.take(challenge, number, &user, &key) {
        return Err(challenge_wanted());
    }
    let code = device::code_of(&key).ok_or_else(no_proof)?;
    Ok(Proved { key, user, entry, code })
}

#[derive(Deserialize)]
pub struct ChallengeBody {
    /// La clé publique de l'appareil, en base64.
    key: String,
}

/// `POST /api/device/challenge` : un défi pour cette clé, sous ce compte.
pub async fn challenge(State(s): State<AppState>, headers: HeaderMap, Json(body): Json<ChallengeBody>) -> Result<Json<Value>, Refusal> {
    let (user, ..) = account(&s, &headers)?;
    device::code_of(&body.key).ok_or_else(no_proof)?;
    Ok(Json(json!({ "challenge": s.challenges.issue(&user, &body.key), "expires": LIFE.as_secs() })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_numero_ne_sert_qu_une_fois() {
        let c = Challenges::default();
        let id = c.issue("lea", "cle");
        for (number, ok) in [(0, false), (1, true), (1, false), (5, true), (3, true), (3, false), (4, true), (200, true), (136, false), (137, true), (137, false), (u64::MAX, true), (200, false)] {
            assert_eq!(c.take(&id, number, "lea", "cle"), ok, "{number}");
        }
        let id = c.issue("lea", "cle");
        assert!(!c.take(&id, 1, "autre", "cle"));
        assert!(!c.take(&id, 1, "lea", "autre"));
        assert!(!c.take("inconnu", 1, "lea", "cle"));
        assert!(c.take(&id, 1, "lea", "cle"), "un refus n'use rien");
        c.0.lock().unwrap().get_mut(&id).unwrap().until = Instant::now();
        assert!(!c.take(&id, 2, "lea", "cle"), "échu");
    }

    #[test]
    fn les_defis_gardes_sont_bornes() {
        let c = Challenges::default();
        let (kept, shared) = (c.issue("autre", "cle"), c.issue("lea", "tablette"));
        for _ in 0..100 {
            c.issue("lea", "cle");
        }
        assert_eq!(c.0.lock().unwrap().len(), MAX_PER_KEY + 2);
        assert!(c.take(&shared, 1, "lea", "tablette"), "un appareil ne chasse pas l'autre du même compte");
        for i in 0..100 {
            c.issue("lea", &format!("cle-{i}"));
        }
        assert_eq!(c.0.lock().unwrap().len(), MAX_PER_USER + 1);
        assert!(c.take(&kept, 1, "autre", "cle"), "un compte ne prend pas la place d'un autre");
        for i in 0..MAX * 2 {
            c.issue(&format!("u{i}"), "cle");
        }
        assert_eq!(c.0.lock().unwrap().len(), MAX);
    }
}
