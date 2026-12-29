//! L'identité d'un appareil, pour un relais à appareils approuvés
//! (docs/relais-prive-et-sso.md, 3) : une clé Ed25519 créée par l'app et
//! gardée par elle, présentée dans le `hello` du tunnel avec une signature
//! liée au relais et au jeton du tunnel. Le relais en tire le **code de
//! l'appareil**, huit signes (« KQ7M-4XPA »), le même partout ; celui d'une
//! Station vient de la clé de son certificat.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ring::digest::{SHA256, digest};
use ring::signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey};
use serde::{Deserialize, Serialize};

/// Ce que signe l'app dans son `hello` : ce contexte, l'hôte du relais, le jeton du tunnel.
const HELLO_CONTEXT: &str = "kn-appareil/1";
/// Ce que signe l'app pour « Demander l'accès » : ce contexte, l'hôte du relais, l'heure.
const REQUEST_CONTEXT: &str = "kn-appareil-demande/1";
/// Ce que signe l'app pour une Station : ce contexte et son jeton d'accès,
/// qui porte déjà la Station, l'échéance et un identifiant unique.
const STATION_CONTEXT: &str = "kn-appareil-station/1";
/// L'en-tête qui porte cette preuve ([`local_station_proof`]).
pub const STATION_HEADER: &str = "x-kybernow-device";
/// Ce que signe l'app pour un appel à prouver un par un ([`Call`]).
const CALL_CONTEXT: &str = "kn-appareil-appel/1";
/// Les en-têtes d'un tel appel : `<clé publique>.<signature>`, et `<défi>.<numéro>`.
pub const PROOF_HEADER: &str = "x-kybernow-proof";
pub const CHALLENGE_HEADER: &str = "x-kybernow-challenge";
/// Une demande d'accès signée vaut 5 minutes autour de l'heure du relais.
pub const REQUEST_SKEW_SECS: i64 = 300;
/// Le nom d'un appareil : 64 caractères au plus.
pub const NAME_MAX: usize = 64;

/// La clé de cet appareil et son nom, réglés une fois par l'app (le cœur :
/// `relay::set_device_key`) ; le `hello` des tunnels y prend sa preuve.
static LOCAL: std::sync::RwLock<Option<(DeviceKey, String)>> = std::sync::RwLock::new(None);

/// Règle la clé de cet appareil (`seed` : sa graine de 32 octets) et son nom.
/// Faux si la graine ne se lit pas.
pub fn set_local(seed: &[u8], name: &str) -> bool {
    let Some(key) = DeviceKey::from_seed(seed) else { return false };
    *LOCAL.write().unwrap_or_else(|e| e.into_inner()) = Some((key, clean_name(name)));
    true
}

/// Le code de cet appareil, s'il a sa clé.
pub fn local_code() -> Option<String> {
    LOCAL.read().unwrap_or_else(|e| e.into_inner()).as_ref().map(|(k, _)| k.code())
}

/// La preuve du `hello` de cet appareil vers ce relais, s'il a sa clé.
pub fn local_hello(relay_host: &str, token: &str) -> Option<DeviceProof> {
    LOCAL.read().unwrap_or_else(|e| e.into_inner()).as_ref().map(|(k, name)| k.hello_proof(relay_host, token, name))
}

/// La preuve d'une demande d'accès de cet appareil, s'il a sa clé.
pub fn local_request(relay_host: &str, now: i64) -> Option<DeviceProof> {
    LOCAL.read().unwrap_or_else(|e| e.into_inner()).as_ref().map(|(k, name)| k.request_proof(relay_host, now, name))
}

/// La preuve de cet appareil pour une Station, avec ce jeton d'accès
/// (en-tête [`STATION_HEADER`]) : le relais qui signe le jeton n'a pas la clé.
pub fn local_station_proof(token: &str) -> Option<String> {
    LOCAL.read().unwrap_or_else(|e| e.into_inner()).as_ref().map(|(k, _)| k.station_proof(token))
}

/// La clé publique de cet appareil, en base64.
pub fn local_public() -> Option<String> {
    LOCAL.read().unwrap_or_else(|e| e.into_inner()).as_ref().map(|(k, _)| STANDARD.encode(k.public()))
}

/// La preuve de cet appareil pour cet appel (en-tête [`PROOF_HEADER`]).
pub fn local_call_proof(call: &Call) -> Option<String> {
    LOCAL.read().unwrap_or_else(|e| e.into_inner()).as_ref().map(|(k, _)| k.call_proof(call))
}

/// Un appel qu'un appareil signe : cette Station, ce défi, ce numéro, cette
/// route et ce corps. La signature ne vaut pour aucun autre.
#[derive(Debug, Clone, Copy)]
pub struct Call<'a> {
    /// Ce que l'appel concerne (« kn-direct/1 ») : une preuve ne passe pas d'un usage à l'autre.
    pub context: &'a str,
    /// L'empreinte du certificat d'Admin.
    pub station: &'a str,
    pub challenge: &'a str,
    pub number: u64,
    pub method: &'a str,
    /// Le chemin, avec ses paramètres (« /api/… »).
    pub path: &'a str,
    pub body: &'a [u8],
}

/// La preuve d'un appareil : sa clé publique, une signature, son nom (« PC de l'accueil »).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceProof {
    /// La clé publique Ed25519 brute (32 octets), en base64.
    pub key: String,
    /// La signature, en base64.
    pub sig: String,
    #[serde(default)]
    pub name: String,
}

/// La clé d'un appareil (la graine de 32 octets, gardée par l'app).
pub struct DeviceKey {
    pair: Ed25519KeyPair,
}

impl DeviceKey {
    /// Une graine nouvelle, à garder par l'app (trousseau du système).
    pub fn new_seed() -> [u8; 32] {
        crate::id::random_bytes::<32>()
    }

    pub fn from_seed(seed: &[u8]) -> Option<DeviceKey> {
        Ed25519KeyPair::from_seed_unchecked(seed).ok().map(|pair| DeviceKey { pair })
    }

    pub fn public(&self) -> &[u8] {
        self.pair.public_key().as_ref()
    }

    /// Le code de l'appareil (« KQ7M-4XPA »).
    pub fn code(&self) -> String {
        code(self.public())
    }

    fn proof(&self, message: &[u8], name: &str) -> DeviceProof {
        DeviceProof {
            key: STANDARD.encode(self.public()),
            sig: STANDARD.encode(self.pair.sign(message).as_ref()),
            name: clean_name(name),
        }
    }

    /// La preuve du `hello` d'un tunnel vers ce relais, avec ce jeton.
    pub fn hello_proof(&self, relay_host: &str, token: &str, name: &str) -> DeviceProof {
        self.proof(&hello_message(relay_host, token), name)
    }

    /// La preuve pour une Station : `<clé publique>.<signature>`, en base64.
    pub fn station_proof(&self, token: &str) -> String {
        let p = self.proof(&station_message(token), "");
        format!("{}.{}", p.key, p.sig)
    }

    /// La preuve d'un appel : `<clé publique>.<signature>`, en base64.
    pub fn call_proof(&self, call: &Call) -> String {
        let p = self.proof(&call_message(call), "");
        format!("{}.{}", p.key, p.sig)
    }

    /// La preuve d'une demande d'accès (`POST /v1/appareils`), à l'heure `now` (secondes Unix).
    pub fn request_proof(&self, relay_host: &str, now: i64, name: &str) -> DeviceProof {
        self.proof(&request_message(relay_host, now), name)
    }
}

/// Le nom d'un appareil, sans retours à la ligne, 64 caractères au plus.
pub fn clean_name(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).take(NAME_MAX).collect::<String>().trim().to_string()
}

fn hello_message(relay_host: &str, token: &str) -> Vec<u8> {
    format!("{HELLO_CONTEXT}\n{}\n{token}", relay_host.to_ascii_lowercase()).into_bytes()
}

fn request_message(relay_host: &str, now: i64) -> Vec<u8> {
    format!("{REQUEST_CONTEXT}\n{}\n{now}", relay_host.to_ascii_lowercase()).into_bytes()
}

fn station_message(token: &str) -> Vec<u8> {
    format!("{STATION_CONTEXT}\n{token}").into_bytes()
}

/// Vérifie la preuve d'un appareil pour une Station : sa clé publique
/// (base64), ou `None`. La clé entière, pas son code : il est trop court pour
/// décider d'un droit.
pub fn verify_station(proof: &str, token: &str) -> Option<String> {
    verify_pair(proof, &station_message(token))
}

/// Vérifie la preuve d'un appel : la clé publique de l'appareil (base64), ou `None`.
pub fn verify_call(proof: &str, call: &Call) -> Option<String> {
    verify_pair(proof, &call_message(call))
}

fn call_message(c: &Call) -> Vec<u8> {
    let body = crate::id::hex(digest(&SHA256, c.body).as_ref());
    let Call { context, challenge, number, method, path, .. } = c;
    // Une seule écriture de l'empreinte : l'app et la Station la gardent chacune à leur façon.
    let station = c.station.trim().to_ascii_lowercase().trim_start_matches("sha256:").replace(':', "");
    format!("{CALL_CONTEXT}\n{context}\n{station}\n{challenge}\n{number}\n{method}\n{path}\n{body}").into_bytes()
}

fn verify_pair(proof: &str, message: &[u8]) -> Option<String> {
    let (key, sig) = proof.trim().split_once('.')?;
    let proof = DeviceProof { key: key.into(), sig: sig.into(), name: String::new() };
    verify(&proof, message)?;
    // Une seule écriture par clé.
    Some(STANDARD.encode(STANDARD.decode(key).ok()?))
}

/// Le code d'une clé publique en base64 ([`verify_station`]).
pub fn code_of(key: &str) -> Option<String> {
    STANDARD.decode(key).ok().filter(|k| k.len() == 32).map(|k| code(&k))
}

/// Le code d'un appareil d'après sa clé publique brute : les 40 premiers bits
/// du SHA-256, huit signes en base32 majuscule (« KQ7M-4XPA »).
pub fn code(public_key: &[u8]) -> String {
    let b32 = crate::id::base32_lower(&digest(&SHA256, public_key).as_ref()[..5]).to_ascii_uppercase();
    format!("{}-{}", &b32[..4], &b32[4..8])
}

/// Un code tapé (« kq7m4xpa », « KQ7M-4XPA ») sous sa forme normale.
pub fn normalize_code(typed: &str) -> Option<String> {
    let s: String = typed.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_uppercase();
    (s.len() == 8 && s.bytes().all(|b| b.is_ascii_uppercase() || (b'2'..=b'7').contains(&b))).then(|| format!("{}-{}", &s[..4], &s[4..]))
}

fn verify(proof: &DeviceProof, message: &[u8]) -> Option<String> {
    let key = STANDARD.decode(&proof.key).ok().filter(|k| k.len() == 32)?;
    let sig = STANDARD.decode(&proof.sig).ok()?;
    UnparsedPublicKey::new(&ED25519, &key).verify(message, &sig).ok()?;
    Some(code(&key))
}

/// Vérifie la preuve d'un `hello` : le code de l'appareil, ou `None`.
pub fn verify_hello(proof: &DeviceProof, relay_host: &str, token: &str) -> Option<String> {
    verify(proof, &hello_message(relay_host, token))
}

/// Vérifie une demande d'accès signée à l'heure `at`, reçue à l'heure `now`.
pub fn verify_request(proof: &DeviceProof, relay_host: &str, at: i64, now: i64) -> Option<String> {
    ((now - at).abs() <= REQUEST_SKEW_SECS).then_some(())?;
    verify(proof, &request_message(relay_host, at))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preuve_et_code() {
        let seed = DeviceKey::new_seed();
        let key = DeviceKey::from_seed(&seed).unwrap();
        assert_eq!(DeviceKey::from_seed(&seed).unwrap().public(), key.public(), "la graine redonne la même clé");
        let c = key.code();
        assert_eq!(c.len(), 9);
        assert_eq!(normalize_code(&c.to_lowercase().replace('-', "")), Some(c.clone()));
        assert_eq!(normalize_code("KQ7M-4XP"), None);
        assert_eq!(normalize_code("KQ1M-4XPA"), None, "1 n'est pas dans l'alphabet");
        let p = key.hello_proof("Relais.Exemple.fr", "jeton", "PC de l'accueil\n");
        assert_eq!(p.name, "PC de l'accueil");
        assert_eq!(verify_hello(&p, "relais.exemple.fr", "jeton"), Some(c.clone()));
        assert_eq!(verify_hello(&p, "autre.exemple.fr", "jeton"), None, "un autre relais");
        assert_eq!(verify_hello(&p, "relais.exemple.fr", "autre"), None, "un autre tunnel");
        let mut forged = p.clone();
        forged.key = STANDARD.encode(DeviceKey::from_seed(&DeviceKey::new_seed()).unwrap().public());
        assert_eq!(verify_hello(&forged, "relais.exemple.fr", "jeton"), None);
        let r = key.request_proof("relais.exemple.fr", 1000, "PC");
        assert_eq!(verify_request(&r, "relais.exemple.fr", 1000, 1200), Some(c));
        assert_eq!(verify_request(&r, "relais.exemple.fr", 1000, 1301), None, "trop vieille");
        assert_eq!(verify_request(&r, "relais.exemple.fr", 999, 1000), None, "une autre heure");
        assert!(verify_hello(&r, "relais.exemple.fr", "1000").is_none(), "une demande ne vaut pas un hello");
        let s = key.station_proof("kn1.jeton.signe");
        let public = verify_station(&s, "kn1.jeton.signe").unwrap();
        assert_eq!(code_of(&public), Some(key.code()));
        assert_eq!(verify_station(&s, "kn1.autre.signe"), None, "un autre jeton");
        assert_eq!(verify_station(&format!("{}.{}", p.key, p.sig), "jeton"), None, "un hello ne vaut pas pour une Station");
        assert_eq!(verify_station("rien", "jeton"), None);
    }

    #[test]
    fn une_preuve_ne_vaut_que_pour_son_appel() {
        let key = DeviceKey::from_seed(&DeviceKey::new_seed()).unwrap();
        let call = Call { context: "kn-essai/1", station: "sha256:AB", challenge: "defi", number: 1, method: "POST", path: "/api/x?a=1", body: b"{}" };
        let proof = key.call_proof(&call);
        assert_eq!(verify_call(&proof, &call), Some(STANDARD.encode(key.public())));
        assert!(verify_call(&proof, &Call { station: "ab", ..call }).is_some(), "la même empreinte, écrite autrement");
        let others = [
            Call { context: "kn-autre/1", ..call },
            Call { station: "sha256:CD", ..call },
            Call { challenge: "autre", ..call },
            Call { number: 2, ..call },
            Call { method: "DELETE", ..call },
            Call { path: "/api/x", ..call },
            Call { body: b"{ }", ..call },
        ];
        for other in others {
            assert_eq!(verify_call(&proof, &other), None, "{other:?}");
        }
        assert_eq!(verify_station(&proof, "defi"), None, "un appel ne vaut pas un jeton");
    }
}
