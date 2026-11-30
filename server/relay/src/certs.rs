//! Le certificat du relais (`<domain>` et `*.<domain>`, renouvelé par lego ou
//! recopié d'un autre outil, lego.sh) :
//! relu quand le fichier change, sans redémarrer, pour TLS sur TCP comme
//! pour QUIC ; sa date d'expiration pour les métriques.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName};
use rustls::server::{ClientHello, ParsedCertificate, ResolvesServerCert};
use rustls::sign::CertifiedKey;

/// Le certificat en cours, interchangeable à chaud.
#[derive(Debug)]
pub struct CertStore {
    cert: PathBuf,
    key: PathBuf,
    domain: String,
    current: RwLock<Option<Arc<CertifiedKey>>>,
    stamp: Mutex<Option<(SystemTime, SystemTime)>>,
    expiry: AtomicI64,
}

impl ResolvesServerCert for CertStore {
    fn resolve(&self, _hello: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        self.current.read().unwrap().clone()
    }
}

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

impl CertStore {
    /// Prépare le magasin et lit le certificat s'il est déjà là (au premier
    /// lancement, lego ne l'a peut-être pas encore obtenu : le relais attend).
    pub fn new(cert: PathBuf, key: PathBuf, domain: &str) -> Arc<CertStore> {
        let store = Arc::new(CertStore { cert, key, domain: domain.to_string(), current: RwLock::new(None), stamp: Mutex::new(None), expiry: AtomicI64::new(0) });
        match store.reload_if_changed() {
            Ok(true) => {}
            Ok(false) => tracing::warn!("certificat {} absent : en attente (docker compose logs lego)", store.cert.display()),
            Err(e) => tracing::warn!("certificat illisible : {e:#}"),
        }
        store
    }

    /// Relit le certificat si l'un des deux fichiers a changé ; vrai s'il a été pris.
    pub fn reload_if_changed(&self) -> Result<bool> {
        let (Some(c), Some(k)) = (mtime(&self.cert), mtime(&self.key)) else { return Ok(false) };
        if *self.stamp.lock().unwrap() == Some((c, k)) {
            return Ok(false);
        }
        let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(&self.cert)
            .with_context(|| format!("lecture de {}", self.cert.display()))?
            .collect::<Result<_, _>>()
            .with_context(|| format!("{} illisible", self.cert.display()))?;
        anyhow::ensure!(!certs.is_empty(), "{} : aucun certificat", self.cert.display());
        let key = PrivateKeyDer::from_pem_file(&self.key).with_context(|| format!("{} illisible", self.key.display()))?;
        let signer = rustls::crypto::ring::sign::any_supported_type(&key).context("clé non prise en charge")?;
        let expiry = not_after(&certs[0]).unwrap_or(0);
        let certified = CertifiedKey::new(certs, signer);
        // Une clé d'un autre certificat (copie en plein renouvellement, mauvais
        // fichier) couperait tout le monde : on garde le certificat en cours, et
        // on relit au passage suivant. Une clé dont on ne sait rien passe.
        if let Err(rustls::Error::InconsistentKeys(rustls::InconsistentKeys::KeyMismatch)) = certified.keys_match() {
            anyhow::bail!("{} n'est pas la clé de {}", self.key.display(), self.cert.display());
        }
        for name in uncovered(&certified.cert[0], &self.domain) {
            tracing::warn!("certificat {} : il ne couvre pas {name} (README.md, « Un certificat que vous avez déjà »)", self.cert.display());
        }
        *self.current.write().unwrap() = Some(Arc::new(certified));
        *self.stamp.lock().unwrap() = Some((c, k));
        self.expiry.store(expiry, Ordering::Relaxed);
        tracing::info!("certificat {} pris (expire dans {} jours)", self.cert.display(), (expiry - unix_now()) / 86_400);
        Ok(true)
    }

    #[cfg(test)]
    pub fn is_ready(&self) -> bool {
        self.current.read().unwrap().is_some()
    }

    /// Secondes avant l'expiration (négatif : expiré ; `None` : pas de certificat).
    pub fn expires_in(&self) -> Option<i64> {
        match self.expiry.load(Ordering::Relaxed) {
            0 => None,
            t => Some(t - unix_now()),
        }
    }

    /// Relit le certificat toutes les 30 s s'il a changé.
    pub fn watch(self: &Arc<Self>) -> tokio::task::JoinHandle<()> {
        let store = self.clone();
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_secs(30));
            loop {
                tick.tick().await;
                if let Err(e) = store.reload_if_changed() {
                    tracing::warn!("certificat non relu : {e:#}");
                }
            }
        })
    }
}

/// Les noms que le certificat devrait couvrir et ne couvre pas : le relais, et
/// `*.<domain>` (le navigateur ouvre chaque Station par `<id>.<domain>`).
fn uncovered(cert: &CertificateDer<'_>, domain: &str) -> Vec<String> {
    let Ok(parsed) = ParsedCertificate::try_from(cert) else { return Vec::new() };
    let missing = |name: String| {
        ServerName::try_from(name).is_ok_and(|n| rustls::client::verify_server_name(&parsed, &n).is_err())
    };
    let mut out = Vec::new();
    if missing(domain.to_string()) {
        out.push(domain.to_string());
    }
    if missing(format!("station-essai.{domain}")) {
        out.push(format!("*.{domain}"));
    }
    out
}

pub fn unix_now() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Un élément DER : (étiquette, contenu, reste).
fn der(input: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = input.split_first()?;
    let (&first, mut rest) = rest.split_first()?;
    let len = if first < 0x80 {
        first as usize
    } else {
        let n = (first & 0x7f) as usize;
        if n == 0 || n > 4 || rest.len() < n {
            return None;
        }
        let len = rest[..n].iter().fold(0usize, |acc, b| (acc << 8) | *b as usize);
        rest = &rest[n..];
        len
    };
    (rest.len() >= len).then(|| (tag, &rest[..len], &rest[len..]))
}

/// La fin de validité d'un certificat, en secondes Unix.
pub fn not_after(cert: &[u8]) -> Option<i64> {
    let (_, cert, _) = der(cert)?;
    let (_, tbs, _) = der(cert)?;
    let mut rest = tbs;
    let (tag, _, r) = der(rest)?;
    if tag == 0xa0 {
        rest = r; // version
    }
    let (_, _, r) = der(rest)?; // numéro de série
    let (_, _, r) = der(r)?; // algorithme de signature
    let (_, _, r) = der(r)?; // émetteur
    let (_, validity, _) = der(r)?;
    let (_, _, r) = der(validity)?; // début
    let (tag, time, _) = der(r)?;
    parse_time(tag, std::str::from_utf8(time).ok()?)
}

fn parse_time(tag: u8, s: &str) -> Option<i64> {
    let s = s.strip_suffix('Z')?;
    let (year, rest) = match tag {
        0x17 if s.len() >= 12 => {
            let y: i64 = s[..2].parse().ok()?;
            (if y >= 50 { 1900 + y } else { 2000 + y }, &s[2..])
        }
        0x18 if s.len() >= 14 => (s[..4].parse().ok()?, &s[4..]),
        _ => return None,
    };
    let n = |i: usize| -> Option<i64> { rest.get(i..i + 2)?.parse().ok() };
    let (month, day, hour, min, sec) = (n(0)?, n(2)?, n(4)?, n(6)?, n(8)?);
    Some(days_from_civil(year, month, day) * 86_400 + hour * 3600 + min * 60 + sec)
}

/// Jours depuis le 1er janvier 1970 (algorithme de Howard Hinnant).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(parse_time(0x17, "260131120000Z"), Some(1_769_860_800));
        assert_eq!(parse_time(0x18, "20491231235959Z"), Some(2_524_607_999));
    }

    #[test]
    fn expiration_d_un_certificat() {
        let key = rcgen::KeyPair::generate().unwrap();
        let mut params = rcgen::CertificateParams::new(vec!["share.test".into()]).unwrap();
        params.not_after = rcgen::date_time_ymd(2031, 3, 4);
        let cert = params.self_signed(&key).unwrap();
        assert_eq!(not_after(cert.der()), Some(days_from_civil(2031, 3, 4) * 86_400));
    }

    #[test]
    fn rechargement_a_chaud() {
        let dir = std::env::temp_dir().join(format!("kn-relay-certs-{}", kybernow_tunnel::id::random_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (c, k) = (dir.join("c.pem"), dir.join("k.pem"));
        let store = CertStore::new(c.clone(), k.clone(), "share.test");
        assert!(!store.is_ready());
        let key = rcgen::KeyPair::generate().unwrap();
        let cert = rcgen::CertificateParams::new(vec!["share.test".into()]).unwrap().self_signed(&key).unwrap();
        std::fs::write(&c, cert.pem()).unwrap();
        std::fs::write(&k, key.serialize_pem()).unwrap();
        assert!(store.reload_if_changed().unwrap());
        assert!(store.is_ready());
        assert!(!store.reload_if_changed().unwrap(), "rien n'a changé");
        assert!(store.expires_in().unwrap() > 0);
        // Une clé qui ne va pas avec le certificat : l'ancien reste, puis la bonne est prise.
        let before = store.current.read().unwrap().clone().unwrap();
        let key2 = rcgen::KeyPair::generate().unwrap();
        let cert2 = rcgen::CertificateParams::new(vec!["share.test".into()]).unwrap().self_signed(&key2).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(&c, cert2.pem()).unwrap();
        assert!(store.reload_if_changed().unwrap_err().to_string().contains("n'est pas la clé"));
        assert!(Arc::ptr_eq(&before, store.current.read().unwrap().as_ref().unwrap()));
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(&k, key2.serialize_pem()).unwrap();
        assert!(store.reload_if_changed().unwrap());
        assert!(!Arc::ptr_eq(&before, store.current.read().unwrap().as_ref().unwrap()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn noms_couverts() {
        let covers = |names: &[&str]| {
            let key = rcgen::KeyPair::generate().unwrap();
            let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
            let cert = rcgen::CertificateParams::new(names).unwrap().self_signed(&key).unwrap();
            uncovered(cert.der(), "relais.exemple.org")
        };
        assert!(covers(&["relais.exemple.org", "*.relais.exemple.org"]).is_empty());
        assert_eq!(covers(&["relais.exemple.org"]), ["*.relais.exemple.org"]);
        // Un générique du domaine couvre le relais, pas ses Stations.
        assert_eq!(covers(&["*.exemple.org"]), ["*.relais.exemple.org"]);
        assert_eq!(covers(&["*.relais.exemple.org"]), ["relais.exemple.org"]);
    }
}
