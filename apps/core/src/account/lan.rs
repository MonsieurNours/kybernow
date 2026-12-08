//! Un ordinateur du compte sur le réseau sans Bonjour (docs/comptes.md,
//! « Mes ordinateurs, partout », point « Sur le réseau ou « Hors de chez
//! vous » »).
//!
//! L'app trouve d'abord un ordinateur du compte par Bonjour, avec son
//! empreinte d'Admin. Quand Bonjour ne le trouve pas, ou le voit sans
//! arriver à résoudre l'annonce (le 08/12/2026, une annonce à moitié renommée
//! par un conflit faisait dire « Hors de chez vous » à un PC de la maison),
//! l'app essaie directement ses **adresses locales connues** ([`candidates`]) :
//!
//! 1. la dernière où il a répondu sur le réseau, gardée par l'app sur cet
//!    appareil pour cet ordinateur (jamais synchronisée), sous la forme
//!    d'une adresse d'Admin (`https://192.168.1.20:9443`, [`LanAddress::url`]) ;
//! 2. celles que le relais donne à qui gère l'ordinateur
//!    ([`AccountComputer::admin_lan`], `admin_lan` de `/v1/computers`).
//!
//! [`reach`] les appelle toutes en même temps à `/api/stream/info`, avec
//! l'empreinte d'Admin **épinglée** (une autre empreinte : l'adresse est
//! écartée, jamais acceptée), [`TRY_TIMEOUT`] au plus ; la première qui
//! répond fait l'ordinateur « sur le réseau » et devient l'adresse que l'app
//! garde. Toute réponse HTTP compte (Admin répond 401 sans jeton) : c'est la
//! poignée de main TLS qui prouve l'empreinte. L'app lance l'essai en même
//! temps que la présence chez le relais, et garde l'adresse à chaque
//! réussite sur le réseau, Bonjour compris ([`LanAddress::url`]). Une
//! adresse qui ne répond plus n'est pas oubliée (le PC peut être éteint) :
//! elle est remplacée par la prochaine qui répond.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::AccountComputer;

/// Le temps laissé à chaque adresse (toutes essayées en même temps).
pub const TRY_TIMEOUT: Duration = Duration::from_millis(1500);

/// Une adresse d'Admin sur le réseau de l'ordinateur : l'hôte (sans
/// crochets) et le port d'Admin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LanAddress {
    pub host: String,
    pub port: u16,
}

impl LanAddress {
    pub fn new(host: &str, port: u16) -> Self {
        Self { host: kybernow_rules::address::strip_brackets(host).to_string(), port }
    }

    /// Lit une adresse d'Admin : `https://192.168.1.20:9443`,
    /// `https://[fe80::1]:9443/`, `https://pc-salon.local:9443`, ou la même
    /// sans `https://` ; sans port, celui d'Admin ([`kybernow_rules::address::ADMIN_PORT`]).
    /// `None` : illisible, ou une autre adresse que `https`.
    pub fn parse(text: &str) -> Option<Self> {
        let t = text.trim();
        let rest = match t.split_once("://") {
            Some((scheme, rest)) if scheme.eq_ignore_ascii_case("https") => rest,
            Some(_) => return None,
            None => t,
        };
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let (host, port) = kybernow_rules::address::parse_address(authority, Some(kybernow_rules::address::ADMIN_PORT))?;
        Some(Self::new(&host, port))
    }

    /// L'adresse d'Admin à garder (`https://hôte:port`, crochets IPv6 compris),
    /// la même forme que `admin_lan`.
    pub fn url(&self) -> String {
        format!("https://{}:{}", kybernow_rules::address::host_for_url(&self.host), self.port)
    }
}

/// L'adresse à garder pour un ordinateur trouvé sur le réseau (Bonjour ou
/// [`reach`]), à `host` et `port`.
pub fn remembered_url(host: &str, port: u16) -> String {
    LanAddress::new(host, port).url()
}

/// Les adresses à essayer, dans l'ordre et sans doublon : `remembered` (la
/// dernière où l'ordinateur a répondu sur le réseau, gardée par l'app), puis
/// `admin_lan` (donné par le relais). Les illisibles sont laissées.
pub fn candidates(remembered: Option<&str>, admin_lan: &[String]) -> Vec<LanAddress> {
    let mut out: Vec<LanAddress> = Vec::new();
    for a in remembered.into_iter().chain(admin_lan.iter().map(String::as_str)).filter_map(LanAddress::parse) {
        if !out.iter().any(|o| o.host.eq_ignore_ascii_case(&a.host) && o.port == a.port) {
            out.push(a);
        }
    }
    out
}

/// Essaie `candidates` en même temps, [`TRY_TIMEOUT`] au plus, avec
/// l'empreinte d'Admin `fingerprint` épinglée : la première qui répond.
/// `None` : aucune ne répond, ou pas d'empreinte (jamais de premier contact).
/// Bloquant ([`TRY_TIMEOUT`] au plus).
pub fn reach(fingerprint: &str, candidates: &[LanAddress]) -> Option<LanAddress> {
    reach_within(fingerprint, candidates, TRY_TIMEOUT)
}

/// [`reach`] avec un autre délai (essais).
pub fn reach_within(fingerprint: &str, candidates: &[LanAddress], timeout: Duration) -> Option<LanAddress> {
    if fingerprint.trim().is_empty() || candidates.is_empty() {
        return None;
    }
    let deadline = Instant::now() + timeout;
    let (tx, rx) = mpsc::channel::<Option<LanAddress>>();
    for a in candidates {
        let (sender, a, fp) = (tx.clone(), a.clone(), fingerprint.to_string());
        // Un fil par adresse : un nom `.local` que le système met du temps à
        // résoudre ne retient pas les autres (le fil finit seul, sans
        // qu'on l'attende).
        let spawned = std::thread::Builder::new().name("kybernow-adresse".into()).spawn(move || {
            let ok = crate::console::Console::guest(&a.host, a.port, Some(fp)).answers_within(timeout);
            let _ = sender.send(ok.then_some(a));
        });
        if spawned.is_err() {
            let _ = tx.send(None);
        }
    }
    drop(tx);
    let mut left = candidates.len();
    while left > 0 {
        let wait = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(wait) {
            Ok(Some(a)) => {
                log::info!("comptes : ordinateur du compte joint sur le réseau à {} (adresse connue)", a.url());
                return Some(a);
            }
            Ok(None) => left -= 1,
            Err(_) => break,
        }
    }
    None
}

/// Un ordinateur du compte : ses adresses connues (`remembered`, puis
/// `admin_lan`) essayées avec son empreinte d'Admin (`fingerprint`, celle
/// que l'app a épinglée, sinon `admin_fp`). `None` sans empreinte connue ou
/// si aucune ne répond. Bloquant ([`TRY_TIMEOUT`] au plus).
pub fn reach_computer(computer: &AccountComputer, fingerprint: Option<&str>, remembered: Option<&str>) -> Option<LanAddress> {
    let fp = fingerprint.map(str::trim).filter(|f| !f.is_empty()).or(computer.admin_fp.as_deref())?;
    reach(fp, &candidates(remembered, &computer.admin_lan))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::console::tests::fake_admin_pinned;

    #[test]
    fn adresses_lues_et_ordonnees() {
        assert_eq!(LanAddress::parse("https://192.168.1.20:9443"), Some(LanAddress::new("192.168.1.20", 9443)));
        assert_eq!(LanAddress::parse(" https://[fe80::1]:8443/ "), Some(LanAddress::new("fe80::1", 8443)));
        assert_eq!(LanAddress::parse("HTTPS://pc-salon.local"), Some(LanAddress::new("pc-salon.local", 9443)));
        assert_eq!(LanAddress::parse("192.168.1.20:9443"), Some(LanAddress::new("192.168.1.20", 9443)));
        assert_eq!(LanAddress::parse("http://192.168.1.20:9443"), None);
        assert_eq!(LanAddress::parse("https://"), None);
        assert_eq!(LanAddress::new("[fe80::1]", 9443).url(), "https://[fe80::1]:9443");
        assert_eq!(remembered_url("192.168.1.20", 9443), "https://192.168.1.20:9443");
        // La gardée d'abord, puis celles du relais, sans doublon ni illisible.
        let lan = vec!["https://192.168.1.21:9443".to_string(), "https://192.168.1.20:9443/".into(), "ftp://x".into(), "https://PC.local:9443".into()];
        let list = candidates(Some("https://192.168.1.20:9443"), &lan);
        let urls: Vec<String> = list.iter().map(LanAddress::url).collect();
        assert_eq!(urls, ["https://192.168.1.20:9443", "https://192.168.1.21:9443", "https://PC.local:9443"]);
        assert_eq!(candidates(None, &[]), Vec::new());
        assert_eq!(candidates(Some("illisible adresse"), &[]), Vec::new());
    }

    /// La première adresse qui répond avec l'empreinte épinglée ; une autre
    /// empreinte est écartée, une adresse muette ne retient pas les autres.
    #[test]
    fn premiere_qui_repond_avec_l_empreinte() {
        // Admin répond 401 sans jeton : il répond quand même.
        let (good, seen, fp) = fake_admin_pinned(vec![(401, "", r#"{"error":"unauthorized"}"#)]);
        let (other, _, _) = fake_admin_pinned(vec![(200, "", "{}"), (200, "", "{}")]);
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let list = [LanAddress::new("127.0.0.1", other), LanAddress::new("127.0.0.1", closed), LanAddress::new("127.0.0.1", good)];
        assert_eq!(reach(&fp, &list), Some(LanAddress::new("127.0.0.1", good)));
        assert!(seen.lock().unwrap()[0].0.starts_with("GET /api/stream/info"), "{:?}", seen.lock().unwrap());
        // Seule une autre empreinte répond : écartée.
        assert_eq!(reach(&fp, &list[..2]), None);
        // Jamais sans empreinte, rien à essayer sans adresse.
        assert_eq!(reach("", &list), None);
        assert_eq!(reach(&fp, &[]), None);
    }

    /// Une adresse qui ne répond pas (rien n'écoute, connexion qui pend) :
    /// l'essai finit au délai.
    #[test]
    fn adresse_muette_au_delai() {
        // Accepte la connexion et ne répond jamais.
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = silent.local_addr().unwrap().port();
        let start = Instant::now();
        assert_eq!(reach_within("sha256:aa", &[LanAddress::new("127.0.0.1", port)], Duration::from_millis(300)), None);
        assert!(start.elapsed() < Duration::from_secs(2), "{:?}", start.elapsed());
        drop(silent);
    }

    #[test]
    fn ordinateur_du_compte() {
        // Une réponse par connexion : celle de chaque essai ci-dessous (l'autre empreinte en prend une aussi).
        let (good, _, fp) = fake_admin_pinned(vec![(401, "", "{}"), (401, "", "{}"), (401, "", "{}")]);
        let c = AccountComputer { admin_fp: Some(fp.to_uppercase().replace("SHA256:", "")), admin_lan: vec![format!("https://127.0.0.1:{good}")], ..Default::default() };
        // L'adresse gardée muette, celle du relais répond.
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let found = reach_computer(&c, None, Some(&format!("https://127.0.0.1:{closed}")));
        assert_eq!(found.map(|a| a.url()), Some(format!("https://127.0.0.1:{good}")));
        // L'empreinte épinglée par l'app passe avant celle du relais.
        let other = AccountComputer { admin_fp: Some("sha256:aa".into()), ..c.clone() };
        assert!(reach_computer(&other, Some(&fp), None).is_some());
        assert_eq!(reach_computer(&other, None, None), None);
        // Sans empreinte connue : rien n'est essayé.
        assert_eq!(reach_computer(&AccountComputer { admin_fp: None, ..c }, Some(" "), None), None);
    }
}
