//! Ajout d'un appareil par code, sans compte.
//!
//! L'appareil se présente (`POST /api/pair/start`), puis échange une valeur
//! tirée au hasard avec la Station (`POST /api/pair/start/{id}`). Chacun en
//! tire le même code à 6 chiffres (`kybernow_tunnel::pairing`) ; il ne circule
//! pas. La console montre la demande et son code (Accès, panneau de l'icône) ;
//! l'administrateur vérifie que c'est le code affiché par l'appareil, puis
//! accepte ou refuse. L'appareil interroge l'état de sa demande
//! (`GET /api/pair/request/{id}`) et reçoit, une seule fois, l'accès qui lui a
//! été créé : un compte Kyber à son nom, propre à lui et révocable.
//!
//! Les demandes ne vivent qu'en mémoire : 5 minutes pour être acceptées, puis
//! 2 minutes pour que l'appareil vienne chercher son accès. Les demandes sans
//! compte sont limitées par adresse (débit et demandes en attente) et au total.
//!
//! Les apps d'avant la 0.90 tirent leur code elles-mêmes et l'envoient
//! (`POST /api/pair/request`) : voir [`OLD_APPS_BY_CODE`].

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::activity::DeviceInfo;
use crate::display::now_secs;

/// Ajouter par code une app d'avant la 0.90 ? Non : elle est refusée, et Admin
/// dit de la mettre à jour ([`Pairing::old_apps`]). Les appareils déjà ajoutés
/// ne changent pas.
pub const OLD_APPS_BY_CODE: bool = false;
/// Combien de temps Admin montre l'avis « ancienne version », et combien à la fois.
const OLD_TTL: Duration = Duration::from_secs(5 * 60);
const OLD_TOTAL: usize = 5;
/// Entre les deux appels de l'appareil : rien n'est montré d'ici là.
const BEGUN_TTL: Duration = Duration::from_secs(30);
/// Échanges commencés en cinq minutes : par adresse, pour qu'une seule ne prenne
/// pas toutes les places, et pour toute la Station. Plusieurs appareils peuvent
/// n'avoir qu'une adresse (un second routeur, un VPN ; en IPv6, tout le réseau
/// est un seul /64) : six ajouts de suite leur suffisent.
const STARTS_PER_PEER: usize = 6;
const STARTS: usize = 20;
const STARTS_WINDOW: Duration = Duration::from_secs(5 * 60);
/// Durée de vie d'une demande en attente (celle du code sur l'appareil).
pub const REQUEST_TTL: Duration = Duration::from_secs(5 * 60);
/// Délai laissé à l'appareil pour venir chercher son accès une fois accepté.
const COLLECT_TTL: Duration = Duration::from_secs(2 * 60);
/// Demandes par adresse et par minute.
const RATE_PER_MINUTE: usize = 10;
/// Demandes en attente par adresse, et au total.
/// (Une adresse IPv6 est comptée par son /64.) Le total laisse de la place
/// aux vrais appareils quand quelques adresses du réseau remplissent les leurs.
const PENDING_PER_PEER: usize = 2;
const PENDING_TOTAL: usize = 20;
const MAX_NAME: usize = 60;

#[derive(Debug, PartialEq)]
pub enum RequestError {
    /// Code ou présentation invalides (clé du message, voir `i18n`).
    Invalid(&'static str),
    /// Trop de demandes de cette adresse, ou au total.
    TooMany,
    /// L'échange est inconnu, échu ou déjà fini.
    Gone,
    /// Une app d'avant la 0.90 ([`OLD_APPS_BY_CODE`]).
    OldApp,
}

/// Une app d'avant la 0.90 qui a demandé l'accès par code.
#[derive(Debug, Clone, Serialize)]
pub struct OldApp {
    pub id: String,
    pub name: String,
    #[serde(skip)]
    device: String,
    #[serde(skip)]
    at: Instant,
}

/// Première réponse à l'appareil : l'identifiant de l'échange et l'engagement de la Station.
#[derive(Debug, Serialize)]
pub struct Begun {
    pub id: String,
    pub commit: String,
}

/// État d'une demande, tel que l'appareil le lit.
#[derive(Debug, PartialEq)]
pub enum Status {
    Pending,
    Refused,
    Expired,
    /// Livré une seule fois : la demande disparaît aussitôt.
    Accepted { username: String, password: String },
}

/// Une demande en attente, telle que la console l'affiche.
#[derive(Debug, Clone, Serialize)]
pub struct Pending {
    pub id: String,
    pub code: String,
    pub name: String,
    pub kind: String,
    pub os: Option<String>,
    pub app: Option<String>,
    pub address: String,
    /// Fin de validité (secondes depuis l'époque Unix).
    pub expires_at: u64,
}

enum Stage {
    /// Échange commencé : la valeur de la Station, pas encore donnée.
    Begun { nonce: kybernow_tunnel::pairing::Nonce },
    Pending,
    Refused,
    Accepted { username: String, password: String, at: Instant },
}

struct Request {
    /// Vide tant que l'échange n'est pas fini.
    code: String,
    /// L'identifiant et le nom tels que reçus : le code en dépend.
    said: (String, String),
    device: DeviceInfo,
    peer: IpAddr,
    created: Instant,
    created_secs: u64,
    stage: Stage,
}

impl Request {
    fn expired(&self, now: Instant) -> bool {
        match &self.stage {
            Stage::Begun { .. } => now.duration_since(self.created) > BEGUN_TTL,
            Stage::Accepted { at, .. } => now.duration_since(*at) > COLLECT_TTL,
            _ => now.duration_since(self.created) > REQUEST_TTL,
        }
    }
}

#[derive(Default)]
struct State {
    requests: HashMap<String, Request>,
    /// Heures des dernières demandes, par adresse.
    recent: HashMap<IpAddr, Vec<Instant>>,
    /// Les derniers échanges commencés : quand, et depuis quelle adresse.
    starts: Vec<(Instant, IpAddr)>,
    old: Vec<OldApp>,
    /// Comptes créés pour des demandes acceptées dont l'accès n'a jamais été
    /// livré : à supprimer.
    orphans: Vec<String>,
}

#[derive(Default)]
pub struct Pairing {
    state: Mutex<State>,
}

impl Pairing {
    pub fn new() -> Self {
        Self::default()
    }

    fn sweep(s: &mut State, now: Instant) {
        let mut orphans = Vec::new();
        s.requests.retain(|_, r| {
            if !r.expired(now) {
                return true;
            }
            if let Stage::Accepted { username, .. } = &r.stage {
                orphans.push(username.clone());
            }
            false
        });
        s.orphans.extend(orphans);
        s.recent.retain(|_, times| {
            times.retain(|t| now.duration_since(*t) < Duration::from_secs(60));
            !times.is_empty()
        });
        s.starts.retain(|(t, _)| now.duration_since(*t) < STARTS_WINDOW);
        s.old.retain(|o| now.duration_since(o.at) < OLD_TTL);
    }

    /// La présentation nettoyée, pour l'afficher.
    fn cleaned(mut device: DeviceInfo) -> Result<DeviceInfo, RequestError> {
        device.id = device.id.trim().chars().filter(|c| !c.is_control()).take(80).collect();
        device.name = device.name.trim().chars().filter(|c| !c.is_control()).take(MAX_NAME).collect();
        if device.id.is_empty() || device.name.is_empty() {
            return Err(RequestError::Invalid("pairing.deviceIdentity"));
        }
        Ok(device)
    }

    /// Une demande de plus de cette adresse (IPv6 : par /64).
    fn count(s: &mut State, peer: IpAddr, now: Instant) -> Result<(), RequestError> {
        let times = s.recent.entry(crate::relay::ip_key(peer)).or_default();
        if times.len() >= RATE_PER_MINUTE {
            return Err(RequestError::TooMany);
        }
        times.push(now);
        Ok(())
    }

    /// Reste-t-il une place pour cet appareil ? Ses propres demandes en attente ne comptent pas : il les remplace.
    fn room(s: &State, device: &str, peer: IpAddr) -> Result<(), RequestError> {
        let key = crate::relay::ip_key(peer);
        let others = || s.requests.values().filter(|r| matches!(r.stage, Stage::Pending) && r.device.id != device);
        if others().filter(|r| crate::relay::ip_key(r.peer) == key).count() >= PENDING_PER_PEER || others().count() >= PENDING_TOTAL {
            return Err(RequestError::TooMany);
        }
        Ok(())
    }

    /// Premier appel de l'appareil. Rien n'est montré avant le second.
    pub fn start(&self, device: DeviceInfo, peer: IpAddr) -> Result<Begun, RequestError> {
        let said = (device.id.clone(), device.name.clone());
        let device = Self::cleaned(device)?;
        let now = Instant::now();
        let mut s = self.state.lock().unwrap();
        Self::sweep(&mut s, now);
        Self::count(&mut s, peer, now)?;
        let key = crate::relay::ip_key(peer);
        if s.starts.len() >= STARTS || s.starts.iter().filter(|(_, from)| *from == key).count() >= STARTS_PER_PEER {
            return Err(RequestError::TooMany);
        }
        Self::room(&s, &device.id, peer)?;
        s.starts.push((now, key));
        let nonce = kybernow_tunnel::pairing::nonce();
        let id = hex::encode(rand::random::<[u8; 16]>());
        s.requests.insert(
            id.clone(),
            Request { code: String::new(), said, device, peer, created: now, created_secs: now_secs(), stage: Stage::Begun { nonce } },
        );
        Ok(Begun { id, commit: kybernow_tunnel::pairing::commitment(&nonce) })
    }

    /// Second appel : la valeur de l'appareil contre celle de la Station, une seule fois. La demande est montrée.
    /// `fingerprint` : celle du certificat de cette Station.
    pub fn finish(&self, id: &str, app: &str, fingerprint: &str) -> Result<String, RequestError> {
        let app = kybernow_tunnel::pairing::from_hex(app).ok_or(RequestError::Invalid("pairing.nonce"))?;
        let now = Instant::now();
        let mut s = self.state.lock().unwrap();
        Self::sweep(&mut s, now);
        let Some((nonce, device, peer, code)) = s.requests.get(id).and_then(|r| match r.stage {
            Stage::Begun { nonce } => Some((nonce, r.device.id.clone(), r.peer, kybernow_tunnel::pairing::code(fingerprint, &app, &nonce, &r.said.0, &r.said.1)?)),
            _ => None,
        }) else {
            return Err(RequestError::Gone);
        };
        if let Err(e) = Self::room(&s, &device, peer) {
            s.requests.remove(id);
            return Err(e);
        }
        // Une nouvelle demande du même appareil remplace la précédente.
        s.requests.retain(|_, r| !(matches!(r.stage, Stage::Pending) && r.device.id == device));
        if let Some(r) = s.requests.get_mut(id) {
            (r.code, r.created, r.created_secs, r.stage) = (code, now, now_secs(), Stage::Pending);
        }
        Ok(kybernow_tunnel::pairing::to_hex(&nonce))
    }

    /// Demande d'une app d'avant la 0.90, avec le code qu'elle a tiré. Refusée
    /// ([`OLD_APPS_BY_CODE`]) et signalée ; sinon, rend son identifiant.
    pub fn request(&self, code: &str, device: DeviceInfo, peer: IpAddr) -> Result<String, RequestError> {
        self.request_from_old(code, device, peer, OLD_APPS_BY_CODE)
    }

    fn request_from_old(&self, code: &str, device: DeviceInfo, peer: IpAddr, allowed: bool) -> Result<String, RequestError> {
        if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
            return Err(RequestError::Invalid("pairing.codeDigits"));
        }
        let said = (device.id.clone(), device.name.clone());
        let device = Self::cleaned(device)?;
        let now = Instant::now();
        let mut s = self.state.lock().unwrap();
        Self::sweep(&mut s, now);
        Self::count(&mut s, peer, now)?;
        if !allowed {
            let id = s.old.iter().find(|o| o.device == device.id).map_or_else(|| hex::encode(rand::random::<[u8; 8]>()), |o| o.id.clone());
            s.old.retain(|o| o.device != device.id);
            s.old.insert(0, OldApp { id, name: device.name, device: device.id, at: now });
            s.old.truncate(OLD_TOTAL);
            return Err(RequestError::OldApp);
        }
        Self::room(&s, &device.id, peer)?;
        s.requests.retain(|_, r| !(matches!(r.stage, Stage::Pending) && r.device.id == device.id));
        let id = hex::encode(rand::random::<[u8; 16]>());
        s.requests.insert(
            id.clone(),
            Request { code: code.to_string(), said, device, peer, created: now, created_secs: now_secs(), stage: Stage::Pending },
        );
        Ok(id)
    }

    /// Les apps d'avant la 0.90 refusées il y a peu, la dernière d'abord.
    pub fn old_apps(&self) -> Vec<OldApp> {
        let mut s = self.state.lock().unwrap();
        Self::sweep(&mut s, Instant::now());
        s.old.clone()
    }

    /// État d'une demande ; l'accès accepté n'est livré qu'une fois.
    pub fn status(&self, id: &str) -> Status {
        let mut s = self.state.lock().unwrap();
        Self::sweep(&mut s, Instant::now());
        match s.requests.get(id).map(|r| &r.stage) {
            None | Some(Stage::Begun { .. }) => Status::Expired,
            Some(Stage::Pending) => Status::Pending,
            Some(Stage::Refused) => Status::Refused,
            Some(Stage::Accepted { .. }) => match s.requests.remove(id).map(|r| r.stage) {
                Some(Stage::Accepted { username, password, .. }) => Status::Accepted { username, password },
                _ => Status::Expired,
            },
        }
    }

    /// Demandes en attente, de la plus récente à la plus ancienne.
    pub fn pending(&self) -> Vec<Pending> {
        let mut s = self.state.lock().unwrap();
        Self::sweep(&mut s, Instant::now());
        let mut list: Vec<Pending> = s
            .requests
            .iter()
            .filter(|(_, r)| matches!(r.stage, Stage::Pending))
            .map(|(id, r)| Pending {
                id: id.clone(),
                code: r.code.clone(),
                name: r.device.name.clone(),
                kind: r.device.kind.clone().unwrap_or_else(|| "other".into()),
                os: r.device.os.clone(),
                app: r.device.app.clone(),
                address: r.peer.to_string(),
                expires_at: r.created_secs + REQUEST_TTL.as_secs(),
            })
            .collect();
        list.sort_by(|a, b| b.expires_at.cmp(&a.expires_at));
        list
    }

    /// Présentation de l'appareil d'une demande en attente.
    pub fn device(&self, id: &str) -> Option<DeviceInfo> {
        let mut s = self.state.lock().unwrap();
        Self::sweep(&mut s, Instant::now());
        s.requests.get(id).filter(|r| matches!(r.stage, Stage::Pending)).map(|r| r.device.clone())
    }

    /// Accepte une demande en attente avec l'accès créé pour elle. Faux si
    /// elle a expiré entre-temps (le compte est alors à supprimer).
    pub fn accept(&self, id: &str, username: String, password: String) -> bool {
        let mut s = self.state.lock().unwrap();
        Self::sweep(&mut s, Instant::now());
        match s.requests.get_mut(id).filter(|r| matches!(r.stage, Stage::Pending)) {
            Some(r) => {
                r.stage = Stage::Accepted { username, password, at: Instant::now() };
                true
            }
            None => false,
        }
    }

    /// Refuse une demande en attente ; rend le nom de l'appareil.
    pub fn refuse(&self, id: &str) -> Option<String> {
        let mut s = self.state.lock().unwrap();
        Self::sweep(&mut s, Instant::now());
        let r = s.requests.get_mut(id).filter(|r| matches!(r.stage, Stage::Pending))?;
        r.stage = Stage::Refused;
        Some(r.device.name.clone())
    }

    /// Comptes d'accès jamais livrés (demande expirée après acceptation).
    pub fn take_orphans(&self) -> Vec<String> {
        let mut s = self.state.lock().unwrap();
        Self::sweep(&mut s, Instant::now());
        std::mem::take(&mut s.orphans)
    }
}

/// Identifiant du compte Kyber d'un appareil appairé : son nom en ASCII
/// (lettres, chiffres, tirets), suivi de quatre caractères tirés au hasard.
pub fn account_name(device_name: &str, taken: &[String]) -> String {
    let mut slug = String::new();
    for c in device_name.chars() {
        let c = fold(c);
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
        if slug.len() >= 24 {
            break;
        }
    }
    let slug = slug.trim_end_matches('-');
    // `kn-` est réservé aux jetons d'Admin (`kyber_config::validate_username`).
    let base = if slug.is_empty() || slug.starts_with("kn-") || slug == "kn" { "appareil" } else { slug };
    loop {
        let name = format!("{base}-{}", &hex::encode(rand::random::<[u8; 2]>()));
        if !taken.iter().any(|t| t.eq_ignore_ascii_case(&name)) {
            return name;
        }
    }
}

/// Lettres accentuées courantes vers leur lettre de base.
fn fold(c: char) -> char {
    match c {
        'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => 'a',
        'À' | 'Â' | 'Ä' | 'Á' | 'Ã' | 'Å' => 'A',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'î' | 'ï' | 'í' | 'ì' => 'i',
        'Î' | 'Ï' | 'Í' | 'Ì' => 'I',
        'ô' | 'ö' | 'ó' | 'ò' | 'õ' => 'o',
        'Ô' | 'Ö' | 'Ó' | 'Ò' | 'Õ' => 'O',
        'ù' | 'û' | 'ü' | 'ú' => 'u',
        'Ù' | 'Û' | 'Ü' | 'Ú' => 'U',
        'ç' => 'c',
        'Ç' => 'C',
        'ñ' => 'n',
        'Ñ' => 'N',
        '\u{2019}' | '\'' => ' ',
        c => c,
    }
}

/// Mot de passe de l'accès d'un appareil : 128 bits tirés au hasard.
pub fn secret() -> String {
    hex::encode(rand::random::<[u8; 16]>())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tv(id: &str) -> DeviceInfo {
        DeviceInfo { id: id.into(), name: "Apple TV".into(), kind: Some("tv".into()), os: Some("tvOS 26.0".into()), app: None }
    }

    const PEER: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(192, 168, 1, 20));

    const PRINT: &str = "sha256:0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f";
    const APP: [u8; 32] = [7; 32];

    /// L'ancienne demande, comme si elle restait permise : les règles communes aux deux.
    fn ask(p: &Pairing, code: &str, device: DeviceInfo, peer: IpAddr) -> Result<String, RequestError> {
        p.request_from_old(code, device, peer, true)
    }

    fn address(n: u8) -> IpAddr {
        IpAddr::V4(std::net::Ipv4Addr::new(10, 1, 0, n))
    }

    /// Ce que fait l'app : les deux appels, l'engagement vérifié, son code.
    fn exchange(p: &Pairing, device: DeviceInfo, peer: IpAddr, seen: &str) -> Result<(String, String), RequestError> {
        use kybernow_tunnel::pairing as k;
        let (d, n) = (device.id.clone(), device.name.clone());
        let begun = p.start(device, peer)?;
        let station = k::from_hex(&p.finish(&begun.id, &k::to_hex(&APP), PRINT)?).unwrap();
        assert!(k::opens(&begun.commit, &station));
        Ok((begun.id, k::code(seen, &APP, &station, &d, &n).unwrap()))
    }

    #[test]
    fn le_meme_code_des_deux_cotes() {
        let p = Pairing::new();
        // Un nom à nettoyer pour l'affichage : chacun calcule avec le nom envoyé.
        let mut device = tv("a");
        device.name = "  Télé\u{7} du salon ".into();
        let (id, code) = exchange(&p, device, PEER, PRINT).unwrap();
        let shown = p.pending();
        assert_eq!((shown.len(), shown[0].id.as_str(), shown[0].code.as_str(), shown[0].name.as_str()), (1, id.as_str(), code.as_str(), "Télé du salon"));
        assert!(p.accept(&id, "tv-1".into(), "secret".into()));
        assert_eq!(p.status(&id), Status::Accepted { username: "tv-1".into(), password: "secret".into() });
    }

    #[test]
    fn rien_n_est_montre_avant_le_second_appel() {
        let p = Pairing::new();
        let begun = p.start(tv("a"), PEER).unwrap();
        assert!(p.pending().is_empty());
        assert!(p.device(&begun.id).is_none());
        assert!(!p.accept(&begun.id, "x".into(), "y".into()));
        assert_eq!(p.refuse(&begun.id), None);
        assert_eq!(p.status(&begun.id), Status::Expired);
    }

    #[test]
    fn un_echange_ne_sert_qu_une_fois() {
        use kybernow_tunnel::pairing::to_hex;
        let p = Pairing::new();
        let begun = p.start(tv("a"), PEER).unwrap();
        assert_eq!(p.finish(&begun.id, "zz", PRINT), Err(RequestError::Invalid("pairing.nonce")));
        assert!(p.finish(&begun.id, &to_hex(&APP), PRINT).is_ok());
        let code = p.pending()[0].code.clone();
        assert_eq!(p.finish(&begun.id, &to_hex(&[8; 32]), PRINT), Err(RequestError::Gone));
        assert_eq!(p.pending()[0].code, code);
        assert_eq!(p.finish("inconnu", &to_hex(&APP), PRINT), Err(RequestError::Gone));
        // Échu entre les deux appels.
        let late = p.start(tv("b"), PEER).unwrap();
        p.state.lock().unwrap().requests.get_mut(&late.id).unwrap().created -= BEGUN_TTL + Duration::from_secs(1);
        assert_eq!(p.finish(&late.id, &to_hex(&APP), PRINT), Err(RequestError::Gone));
    }

    #[test]
    fn vingt_echanges_en_cinq_minutes_pour_toute_la_station() {
        let p = Pairing::new();
        for n in 0..STARTS as u8 {
            p.start(tv(&format!("d{n}")), address(n)).unwrap();
        }
        assert_eq!(p.start(tv("de-plus"), address(200)).unwrap_err(), RequestError::TooMany);
        p.state.lock().unwrap().starts[0].0 -= STARTS_WINDOW;
        assert!(p.start(tv("de-plus"), address(200)).is_ok());
    }

    #[test]
    fn six_echanges_par_adresse_les_autres_gardent_leur_place() {
        let p = Pairing::new();
        for _ in 0..STARTS_PER_PEER {
            p.start(tv("a"), PEER).unwrap();
        }
        assert_eq!(p.start(tv("a"), PEER).unwrap_err(), RequestError::TooMany);
        assert_eq!(p.start(tv("b"), PEER).unwrap_err(), RequestError::TooMany, "un autre nom n'y change rien");
        assert!(p.start(tv("b"), address(1)).is_ok());
        // Un refus ne prend pas de place, et l'adresse en retrouve une avec le temps.
        assert_eq!(p.state.lock().unwrap().starts.len(), STARTS_PER_PEER + 1);
        p.state.lock().unwrap().starts[0].0 -= STARTS_WINDOW;
        p.state.lock().unwrap().recent.clear();
        assert!(p.start(tv("a"), PEER).is_ok());
    }

    /// Une famille derrière une seule adresse : six appareils ajoutés de suite, l'un après l'autre.
    #[test]
    fn une_famille_derriere_une_seule_adresse() {
        let p = Pairing::new();
        for n in 0..STARTS_PER_PEER {
            let (id, _) = exchange(&p, tv(&format!("d{n}")), PEER, PRINT).unwrap();
            assert!(p.accept(&id, format!("compte-{n}"), "secret".into()));
        }
    }

    #[test]
    fn une_app_d_avant_est_refusee_et_signalee() {
        let p = Pairing::new();
        assert_eq!(p.request("482913", tv("a"), PEER), Err(RequestError::OldApp));
        assert_eq!(p.request("482914", tv("a"), PEER), Err(RequestError::OldApp));
        assert!(p.pending().is_empty());
        let old = p.old_apps();
        assert_eq!((old.len(), old[0].name.as_str()), (1, "Apple TV"), "une fois par appareil");
        for n in 0..8u8 {
            p.request("482913", tv(&format!("x{n}")), address(n)).unwrap_err();
        }
        assert_eq!(p.old_apps().len(), OLD_TOTAL);
        p.state.lock().unwrap().old.iter_mut().for_each(|o| o.at -= OLD_TTL);
        assert!(p.old_apps().is_empty());
    }

    #[test]
    fn accepte_et_livre_une_seule_fois() {
        let p = Pairing::new();
        let id = ask(&p, "482913", tv("a"), PEER).unwrap();
        assert_eq!(p.status(&id), Status::Pending);
        let pending = p.pending();
        assert_eq!((pending.len(), pending[0].code.as_str(), pending[0].kind.as_str()), (1, "482913", "tv"));
        assert_eq!(p.device(&id).unwrap().name, "Apple TV");
        assert!(p.accept(&id, "Apple-TV-1234".into(), "secret".into()));
        assert!(p.pending().is_empty());
        assert_eq!(p.status(&id), Status::Accepted { username: "Apple-TV-1234".into(), password: "secret".into() });
        assert_eq!(p.status(&id), Status::Expired, "l'accès n'est livré qu'une fois");
        assert!(!p.accept(&id, "x".into(), "y".into()));
        assert!(p.take_orphans().is_empty());
    }

    #[test]
    fn refus_et_demandes_inconnues() {
        let p = Pairing::new();
        let id = ask(&p, "000001", tv("a"), PEER).unwrap();
        assert_eq!(p.refuse(&id).as_deref(), Some("Apple TV"));
        assert_eq!(p.status(&id), Status::Refused);
        assert_eq!(p.refuse(&id), None);
        assert_eq!(p.status("inconnue"), Status::Expired);
    }

    #[test]
    fn codes_et_presentations_invalides() {
        let p = Pairing::new();
        assert!(matches!(ask(&p, "12345", tv("a"), PEER), Err(RequestError::Invalid(_))));
        assert!(matches!(ask(&p, "12345a", tv("a"), PEER), Err(RequestError::Invalid(_))));
        let mut nameless = tv("a");
        nameless.name = "  ".into();
        assert!(matches!(ask(&p, "123456", nameless, PEER), Err(RequestError::Invalid(_))));
    }

    /// Accepter vaut pour le code que la page a montré : l'appareil qui en change a une autre demande, et
    /// l'identifiant de la précédente n'ouvre plus rien.
    #[test]
    fn un_autre_code_demande_un_autre_accord() {
        let p = Pairing::new();
        let shown = ask(&p, "111111", tv("a"), PEER).unwrap();
        let changed = ask(&p, "222222", tv("a"), PEER).unwrap();
        assert_ne!(shown, changed);
        assert!(p.device(&shown).is_none());
        assert!(!p.accept(&shown, "tv-a".into(), "secret".into()));
        assert_eq!(p.status(&shown), Status::Expired);
        assert_eq!(p.status(&changed), Status::Pending);
    }

    #[test]
    fn limites_anti_abus() {
        let p = Pairing::new();
        // Le même appareil remplace sa demande.
        ask(&p, "111111", tv("a"), PEER).unwrap();
        ask(&p, "222222", tv("a"), PEER).unwrap();
        assert_eq!(p.pending().len(), 1);
        assert_eq!(p.pending()[0].code, "222222");
        // Deux demandes en attente au plus par adresse.
        ask(&p, "333333", tv("b"), PEER).unwrap();
        assert_eq!(ask(&p, "444444", tv("c"), PEER), Err(RequestError::TooMany));
        // Dix demandes par minute au plus par adresse.
        let other = IpAddr::V4(std::net::Ipv4Addr::new(192, 168, 1, 21));
        for i in 0..10 {
            ask(&p, "555555", tv(&format!("x{i}")), other).ok();
        }
        assert_eq!(ask(&p, "555555", tv("y"), other), Err(RequestError::TooMany));
        // Un /64 IPv6 compte comme une seule adresse.
        let v6 = |n: u16| IpAddr::V6(std::net::Ipv6Addr::new(0x2001, 0xdb8, 1, 2, 0, 0, 0, n));
        ask(&p, "777777", tv("v1"), v6(1)).unwrap();
        ask(&p, "777777", tv("v2"), v6(2)).unwrap();
        assert_eq!(ask(&p, "777777", tv("v3"), v6(3)), Err(RequestError::TooMany));
        // Un plafond en tout, au-delà de ce que trois adresses remplissent.
        for i in 0..30u8 {
            ask(&p, "666666", tv(&format!("z{i}")), IpAddr::V4(std::net::Ipv4Addr::new(10, 0, 0, i))).ok();
        }
        assert_eq!(p.pending().len(), PENDING_TOTAL);
    }

    #[test]
    fn expiration() {
        let p = Pairing::new();
        let id = ask(&p, "482913", tv("a"), PEER).unwrap();
        let accepted = ask(&p, "482914", tv("b"), PEER).unwrap();
        assert!(p.accept(&accepted, "compte-b".into(), "secret".into()));
        {
            let mut s = p.state.lock().unwrap();
            s.requests.get_mut(&id).unwrap().created -= REQUEST_TTL + Duration::from_secs(1);
            if let Stage::Accepted { at, .. } = &mut s.requests.get_mut(&accepted).unwrap().stage {
                *at -= COLLECT_TTL + Duration::from_secs(1);
            }
        }
        assert_eq!(p.status(&id), Status::Expired);
        assert_eq!(p.status(&accepted), Status::Expired);
        assert_eq!(p.take_orphans(), vec!["compte-b".to_string()], "l'accès jamais livré est à supprimer");
    }

    #[test]
    fn noms_de_compte() {
        let name = account_name("Apple TV du salon", &[]);
        assert!(name.starts_with("Apple-TV-du-salon-"), "{name}");
        assert_eq!(name.len(), "Apple-TV-du-salon-".len() + 4);
        assert!(account_name("Télé de l’étage", &[]).starts_with("Tele-de-l-etage-"));
        assert!(account_name("📺", &[]).starts_with("appareil-"));
        assert!(account_name("Une télévision au nom vraiment très long", &[]).len() <= 24 + 5);
    }
}
