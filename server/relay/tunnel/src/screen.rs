//! Le jeton d'écran (docs/ouvrir-dans-le-navigateur.md) : ce que le relais
//! donne à un navigateur pour ouvrir l'écran d'un ordinateur, et à la Station
//! pour continuer une session d'écran.
//!
//! Un autre jeton que [`crate::access`], signé par la même clé du relais mais
//! sur `kybernow-screen/1 ` : aucun des deux vérificateurs ne lit le jeton de
//! l'autre, dans aucune version. Il ne porte que des droits d'écran
//! ([`RIGHTS`]) : ni Administrer, ni Emprunter.

use std::collections::HashMap;
use std::fmt;
use std::sync::Mutex;

use ring::digest::{SHA256, digest};
use serde::{Deserialize, Serialize};

use crate::access::{self, AccessError, CLOCK_SKEW_SECS, LIFETIME_SECS, Names, PublicKey, Right, Rights, Signer};

const SIG_CONTEXT: &[u8] = b"kybernow-screen/1 ";
/// Version du format (`v`).
pub const VERSION: u32 = 1;
/// Les droits qu'un jeton d'écran peut porter ; tout autre est ignoré.
pub const RIGHTS: [Right; 3] = [Right::View, Right::Session, Right::Share];
/// Une ouverture se fait en 5 minutes : le `nonce` d'un jeton « ouvrir » est retenu ce temps au moins.
pub const OPENING_SECS: u64 = 5 * 60;
/// Jetons retenus au plus ; au-delà, refus (`Busy`).
const MAX_SEEN: usize = 10_000;

/// À quoi sert un jeton d'écran.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Aim {
    /// Ouvrir : porté par le navigateur ; `nonce` est celui de la Station.
    Open,
    /// Continuer : la réponse à `screen_renew` ; `nonce` est la session d'écran.
    Continue,
}

/// Ce que dit un jeton d'écran.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenClaims {
    pub v: u32,
    pub relay: String,
    pub station: String,
    pub account: String,
    /// L'identifiant du navigateur chez le relais.
    pub browser: String,
    pub aim: Aim,
    pub rights: Rights,
    pub name: Names,
    pub nonce: String,
    pub iat: u64,
    pub exp: u64,
    /// Quand finit chacun de ces droits, à l'heure du relais, pour ceux qui ont une échéance : la Station
    /// coupe à l'heure, sans attendre la demande suivante.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ends: Vec<(Right, u64)>,
}

impl ScreenClaims {
    /// Les échéances de ces droits.
    pub fn with_ends(mut self, ends: impl IntoIterator<Item = (Right, u64)>) -> ScreenClaims {
        self.ends = ends.into_iter().filter(|(r, _)| self.rights.has(*r)).collect();
        self
    }

    /// Un jeton neuf délivré à `now`. Seuls les droits d'écran sont gardés.
    #[allow(clippy::too_many_arguments)]
    pub fn issue(relay: &str, station: &str, account: &str, browser: &str, aim: Aim, rights: &Rights, name: Names, nonce: &str, now: u64) -> ScreenClaims {
        ScreenClaims {
            v: VERSION,
            relay: relay.into(),
            station: station.into(),
            account: account.into(),
            browser: browser.into(),
            aim,
            rights: screen_rights(rights),
            name,
            nonce: nonce.into(),
            iat: now,
            exp: now + LIFETIME_SECS,
            ends: Vec::new(),
        }
    }
}

/// Ceux de ces droits qui sont des droits d'écran.
pub fn screen_rights(rights: &Rights) -> Rights {
    rights.iter().filter(|r| RIGHTS.contains(r)).collect()
}

/// Signe un jeton d'écran avec la clé du relais.
pub fn sign(signer: &Signer, claims: &ScreenClaims) -> String {
    signer.sign_payload(SIG_CONTEXT, claims)
}

/// La vérification côté Station : clés épinglées, et jetons déjà acceptés.
pub struct ScreenVerifier {
    relay: String,
    station: String,
    keys: Vec<Vec<u8>>,
    seen: Mutex<HashMap<[u8; 32], u64>>,
}

impl fmt::Debug for ScreenVerifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ScreenVerifier").field("relay", &self.relay).field("station", &self.station).field("keys", &self.keys.len()).finish_non_exhaustive()
    }
}

impl ScreenVerifier {
    pub fn new(relay: &str, station: &str, keys: &[PublicKey]) -> ScreenVerifier {
        ScreenVerifier { relay: relay.into(), station: station.into(), keys: keys.iter().filter_map(PublicKey::raw).collect(), seen: Mutex::new(HashMap::new()) }
    }

    fn read(&self, token: &str) -> Result<ScreenClaims, AccessError> {
        if self.keys.is_empty() {
            return Err(AccessError::NoKey);
        }
        // La signature avant de lire quoi que ce soit de la charge.
        let payload = access::verified_payload(SIG_CONTEXT, &self.keys, token)?;
        let value: serde_json::Value = serde_json::from_slice(&payload).map_err(|_| AccessError::Malformed)?;
        match value.get("v").and_then(serde_json::Value::as_u64) {
            Some(v) if v == u64::from(VERSION) => {}
            Some(_) => return Err(AccessError::Version),
            None => return Err(AccessError::Malformed),
        }
        let claims: ScreenClaims = serde_json::from_value(value).map_err(|_| AccessError::Malformed)?;
        if claims.relay != self.relay {
            return Err(AccessError::Relay);
        }
        if claims.station != self.station {
            return Err(AccessError::Station);
        }
        Ok(claims)
    }

    /// L'avance du relais sur cette horloge, en secondes (négative : retard), lue d'un jeton à la
    /// signature vérifiée ; pour dire « l'heure de cet ordinateur est décalée ».
    pub fn clock_offset(&self, token: &str, now: u64) -> Option<i64> {
        self.read(token).ok().map(|c| c.iat as i64 - now as i64)
    }

    /// Vérifie un jeton pour ce but et ce `nonce`, et le consomme : il ne sert qu'une fois, et un
    /// `nonce` d'ouverture n'accepte qu'un jeton.
    pub fn verify(&self, token: &str, aim: Aim, nonce: &str, now: u64) -> Result<ScreenClaims, AccessError> {
        let mut claims = self.read(token)?;
        if claims.exp <= claims.iat || claims.exp - claims.iat > LIFETIME_SECS || claims.iat > now + CLOCK_SKEW_SECS {
            return Err(AccessError::NotYetValid);
        }
        if claims.exp + CLOCK_SKEW_SECS <= now {
            return Err(AccessError::Expired);
        }
        let named = |s: &str| !s.is_empty() && s.len() <= 128;
        if claims.aim != aim || nonce.is_empty() || claims.nonce != nonce || !named(&claims.account) || !named(&claims.browser) {
            return Err(AccessError::Malformed);
        }
        // Un relais qui mettrait autre chose : ignoré.
        claims.rights = screen_rights(&claims.rights);
        let (once, until) = match aim {
            Aim::Open => (format!("nonce {nonce}"), claims.exp.max(now + OPENING_SECS) + CLOCK_SKEW_SECS),
            Aim::Continue => (format!("token {}", token.trim()), claims.exp + CLOCK_SKEW_SECS),
        };
        let mut key = [0u8; 32];
        key.copy_from_slice(digest(&SHA256, once.as_bytes()).as_ref());
        let mut seen = self.seen.lock().unwrap();
        seen.retain(|_, until| *until > now);
        if seen.contains_key(&key) {
            return Err(AccessError::Replayed);
        }
        if seen.len() >= MAX_SEEN {
            return Err(AccessError::Busy);
        }
        seen.insert(key, until);
        Ok(claims)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::{Claims, Use, Verifier};

    const NOW: u64 = 1_795_000_000;
    const STATION: &str = "abcdefghijklmnopqrstuvwxyz";
    const RELAY: &str = "share.kybernow.app";

    fn signer() -> Signer {
        Signer::from_pkcs8(&Signer::generate_pkcs8().unwrap()).unwrap()
    }

    fn claims(aim: Aim, nonce: &str) -> ScreenClaims {
        let rights: Rights = Right::ALL.into_iter().collect();
        ScreenClaims::issue(RELAY, STATION, "acc_1", "nav_1", aim, &rights, Names { account: "Léa".into(), email: None, device: "Firefox".into() }, nonce, NOW)
    }

    fn verifier(s: &Signer) -> ScreenVerifier {
        ScreenVerifier::new(RELAY, STATION, std::slice::from_ref(s.public_key()))
    }

    #[test]
    fn un_jeton_ne_porte_que_des_droits_d_ecran() {
        let s = signer();
        let got = verifier(&s).verify(&sign(&s, &claims(Aim::Open, "n1")), Aim::Open, "n1", NOW + 5).unwrap();
        assert_eq!(got.rights.iter().collect::<Vec<_>>(), vec![Right::View, Right::Session, Right::Share]);
        // Même si le relais en met d'autres.
        let mut more = claims(Aim::Open, "n2");
        more.rights = Right::ALL.into_iter().collect();
        let got = verifier(&s).verify(&sign(&s, &more), Aim::Open, "n2", NOW).unwrap();
        assert!(!got.rights.has(Right::Admin) && !got.rights.has(Right::Lend));
    }

    #[test]
    fn aucun_verificateur_ne_lit_le_jeton_de_l_autre() {
        let s = signer();
        let apps = Verifier::new(RELAY, STATION, std::slice::from_ref(s.public_key()));
        for aim in [Aim::Open, Aim::Continue] {
            let token = sign(&s, &claims(aim, "n"));
            for use_ in [Use::Reusable, Use::Once] {
                assert_eq!(apps.verify(&token, NOW, use_), Err(AccessError::Signature));
            }
            assert_eq!(apps.clock_offset(&token, NOW), None);
        }
        let app = Claims::issue(RELAY, STATION, "acc_1", "dev_1", Right::ALL.into_iter().collect(), Names::default(), NOW);
        assert_eq!(verifier(&s).verify(&s.sign(&app), Aim::Open, &app.jti, NOW), Err(AccessError::Signature));
        // La même charge signée comme un jeton d'app : ni l'un ni l'autre.
        let odd = s.sign_payload(b"kybernow-access/1 ", &claims(Aim::Open, "n"));
        assert_eq!(apps.verify(&odd, NOW, Use::Reusable), Err(AccessError::Malformed));
        assert_eq!(verifier(&s).verify(&odd, Aim::Open, "n", NOW), Err(AccessError::Signature));
    }

    #[test]
    fn un_but_un_nonce_une_fois() {
        let s = signer();
        let v = verifier(&s);
        let token = sign(&s, &claims(Aim::Open, "n1"));
        assert_eq!(v.verify(&token, Aim::Continue, "n1", NOW), Err(AccessError::Malformed));
        assert_eq!(v.verify(&token, Aim::Open, "n2", NOW), Err(AccessError::Malformed));
        assert_eq!(v.verify(&token, Aim::Open, "", NOW), Err(AccessError::Malformed));
        v.verify(&token, Aim::Open, "n1", NOW).unwrap();
        assert_eq!(v.verify(&token, Aim::Open, "n1", NOW), Err(AccessError::Replayed));
        // Un autre jeton pour la même ouverture, même après l'échéance du premier.
        let mut later = claims(Aim::Open, "n1");
        (later.iat, later.exp) = (NOW + 200, NOW + 320);
        assert_eq!(v.verify(&sign(&s, &later), Aim::Open, "n1", NOW + 200), Err(AccessError::Replayed));
        // Continuer : un jeton neuf à chaque fois pour la même session, chacun une fois.
        for i in 0..3 {
            let mut c = claims(Aim::Continue, "s1");
            (c.iat, c.exp) = (NOW + 30 * i, NOW + 30 * i + 120);
            let token = sign(&s, &c);
            v.verify(&token, Aim::Continue, "s1", NOW + 30 * i).unwrap();
            assert_eq!(v.verify(&token, Aim::Continue, "s1", NOW + 30 * i), Err(AccessError::Replayed));
        }
    }

    #[test]
    fn les_echeances_sont_celles_de_ses_droits() {
        let s = signer();
        let c = claims(Aim::Open, "n").with_ends([(Right::Session, NOW + 60), (Right::Admin, NOW + 5)]);
        assert_eq!(c.ends, vec![(Right::Session, NOW + 60)]);
        assert_eq!(verifier(&s).verify(&sign(&s, &c), Aim::Open, "n", NOW).unwrap().ends, c.ends);
        assert!(!serde_json::to_string(&claims(Aim::Open, "n")).unwrap().contains("ends"), "rien sans échéance");
    }

    #[test]
    fn autre_station_autre_relais_autre_cle_et_dates() {
        let s = signer();
        let token = sign(&s, &claims(Aim::Open, "n"));
        let check = |v: ScreenVerifier, at: u64| v.verify(&token, Aim::Open, "n", at);
        assert_eq!(check(ScreenVerifier::new(RELAY, "autre", std::slice::from_ref(s.public_key())), NOW), Err(AccessError::Station));
        assert_eq!(check(ScreenVerifier::new("autre.exemple.org", STATION, std::slice::from_ref(s.public_key())), NOW), Err(AccessError::Relay));
        assert_eq!(check(verifier(&signer()), NOW), Err(AccessError::Signature));
        assert_eq!(check(ScreenVerifier::new(RELAY, STATION, &[]), NOW), Err(AccessError::NoKey));
        assert_eq!(check(verifier(&s), NOW + 179), Ok(claims(Aim::Open, "n")));
        assert_eq!(check(verifier(&s), NOW + 180), Err(AccessError::Expired));
        assert_eq!(check(verifier(&s), NOW - 60), Ok(claims(Aim::Open, "n")));
        assert_eq!(check(verifier(&s), NOW - 61), Err(AccessError::NotYetValid));
        assert_eq!(verifier(&s).clock_offset(&token, NOW - 61), Some(61));
        assert_eq!(verifier(&s).clock_offset(&token, NOW + 300), Some(-300));
        // Plus long que permis.
        let mut long = claims(Aim::Open, "n");
        long.exp = NOW + LIFETIME_SECS + 1;
        assert_eq!(verifier(&s).verify(&sign(&s, &long), Aim::Open, "n", NOW), Err(AccessError::NotYetValid));
    }
}
