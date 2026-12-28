//! Une Station allumée réveille un ordinateur endormi de son réseau
//! (docs/reveil.md).
//!
//! L'ordinateur endormi ne peut plus répondre : il a tout dit d'avance, tant
//! qu'il était éveillé, à chaque Station qu'un appareil de confiance lui a
//! présentée ([`introduce`]).
//!
//! - **Ce qu'il dit** ([`Statement`]) : ses cartes réseau, le réseau où elles
//!   sont, et de quoi reconnaître les appareils qui ont le droit de se
//!   connecter à lui. Porté directement d'une Station à l'autre, sur le réseau
//!   local, dans une connexion TLS qui n'accepte que le certificat attendu, et
//!   signé de la clé du sien. Ni l'app ni le relais ne le voient ; l'app ne
//!   donne jamais une adresse MAC.
//! - **Ce que l'app présente** ([`ask`]) : son compte sur la Station allumée,
//!   et un laissez-passer que seul l'ordinateur endormi a pu lui donner
//!   (`kybernow_tunnel::wake`). Les deux droits sont donc vérifiés.
//! - **Le même réseau** : le même routeur, vu de chacun (`lan.rs`), relu au
//!   moment d'envoyer. Le paquet part en diffusion sur ce réseau-là seulement.
//!
//! Un envoi ne prouve pas un réveil : la réponse dit « envoyé », et c'est
//! l'ordinateur revenu en ligne qui le montre.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use axum::Json;
use axum::extract::{ConnectInfo, Path as UrlPath, Request, State};
use axum::http::{HeaderMap, StatusCode};
use base64::Engine;
use kybernow_tunnel::StreamKind;
use kybernow_tunnel::access::{Right, Use};
use kybernow_tunnel::wake as pass;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::AppState;
use crate::api::Refusal;
use crate::display::now_secs;
use crate::i18n::Msg;
use crate::lan::Network;
use crate::relay::Via;
use crate::rights::{self, Caller, Role, Who};

const FILE: &str = "wake-others.json";
/// Les ordinateurs qu'on peut présenter à cette Station.
const MAX_COMPUTERS: usize = 16;
const MAX_CARDS: usize = 4;
const MAX_CHECKS: usize = 400;
const MAX_STATEMENT: usize = 64 * 1024;
/// Un compte KyberNow pas revenu depuis ce temps ne réveille plus : la
/// Station ne sait plus s'il a gardé son droit chez le relais.
const ACCOUNT_FRESH: u64 = 90 * DAY;
/// Un ordinateur jamais revu sur ce réseau depuis ce temps s'oublie de lui-même.
const COMPUTER_FRESH: u64 = 90 * DAY;
const DAY: u64 = 24 * 3600;
/// Ordinateurs dont cette Station se souvient sans plus les connaître
/// (« Oublier », numéro de leur dernière déclaration).
const MAX_REMEMBERED: usize = 64;

const TICK: Duration = Duration::from_secs(15);
const SAY_WITHIN: Duration = Duration::from_secs(8);
#[cfg_attr(test, allow(dead_code))]
const NETWORKS_EVERY: Duration = Duration::from_secs(60);
/// Annonces retenues au plus : le réseau peut en envoyer autant qu'il veut.
const MAX_SEEN: usize = 256;
/// Après une demande, l'ordinateur est guetté à ce rythme, ce temps au plus.
const LOOK_EVERY: Duration = Duration::from_secs(3);
const LOOK_FOR: Duration = Duration::from_secs(3 * 60);

/// `[wake]` de kyber-admin.toml.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WakeSettings {
    /// « Peut réveiller vos autres ordinateurs » : oui au départ. Rien ne se
    /// passe tant qu'aucun ordinateur ne lui a été présenté.
    #[serde(default = "yes")]
    pub others: bool,
    /// « Réveillé par… » : une seule Station, ou toutes (Auto).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// Combien de fois `by` a changé : un choix fait pendant la veille ne
    /// remplace pas celui qu'on a fait ailleurs depuis.
    #[serde(default)]
    pub changes: u64,
}

fn yes() -> bool {
    true
}

impl Default for WakeSettings {
    fn default() -> Self {
        WakeSettings { others: true, by: None, changes: 0 }
    }
}

impl WakeSettings {
    fn choose(&mut self, by: Option<String>) {
        if self.by != by {
            (self.by, self.changes) = (by, self.changes + 1);
        }
    }
}

/// Une carte de l'ordinateur à réveiller, et le réseau où elle est.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Card {
    mac: String,
    network: String,
}

/// Ce qu'un ordinateur a dit de lui.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Target {
    at: u64,
    cards: Vec<Card>,
    /// De quoi reconnaître le laissez-passer de chaque appareil (`pass::check`).
    checks: BTreeSet<String>,
}

/// Un autre ordinateur, présenté par un appareil de confiance.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Computer {
    /// L'empreinte du certificat de sa Station (`pass::station_id`).
    id: String,
    name: String,
    /// « {n} peut être réveillé d'ici ».
    #[serde(default = "yes")]
    allowed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    target: Option<Target>,
    /// Condensé de ce que cette Station lui a dit en dernier : redit seulement
    /// si cela change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    told: Option<String>,
    /// Le numéro de cette déclaration.
    #[serde(default)]
    told_n: u64,
    /// Celui de la dernière que cet ordinateur a reçue de lui.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    holds: Option<u64>,
    /// Ce qu'il peut pour cet ordinateur, d'après lui.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    offers: Option<Offers>,
    /// Les appareils de confiance qui l'ont présenté ([`holder_key`]). Plus
    /// aucun ne l'est : la présentation part avec eux.
    #[serde(default)]
    by: BTreeSet<String>,
    /// Vu sur le réseau pour la dernière fois, au jour près.
    #[serde(default)]
    seen: u64,
    /// Et à quelle adresse : après un réveil, son annonce peut tarder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    addr: Option<SocketAddrV4>,
}

/// Ce qu'une Station peut pour une autre ; sinon, pourquoi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Offers {
    can: bool,
    #[serde(default)]
    code: Option<String>,
}

/// La dernière demande envoyée d'ici.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Last {
    id: String,
    /// Le nom de l'appareil qui l'a demandée.
    by: String,
    at: u64,
    /// L'ordinateur a redonné signe de vie après ce temps (secondes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    back_after: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Stored {
    /// Le secret des billets de cet ordinateur.
    #[serde(default)]
    secret: String,
    #[serde(default)]
    computers: Vec<Computer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last: Option<Last>,
    /// « Oublier » : identifiant → nom. Un appareil ne le présente plus de
    /// lui-même ; une personne peut le reprendre.
    #[serde(default)]
    forgotten: BTreeMap<String, String>,
    /// Le numéro de la dernière déclaration de cette Station.
    #[serde(default)]
    spoken: u64,
    /// Celui de la dernière reçue de chaque ordinateur, même oublié depuis :
    /// une déclaration plus ancienne ne remplace jamais une plus récente.
    #[serde(default)]
    heard: BTreeMap<String, u64>,
}

/// Une Station pas jointe, ou qui ne nous connaît pas encore. **Un seul essai**,
/// puis plus rien avant qu'elle ne parle, ne revienne sur le réseau, ou qu'il y
/// ait du nouveau : sur un réseau Apple, se connecter à un Mac endormi suffit à
/// le réveiller.
#[derive(Debug, Clone)]
struct Failure {
    /// Ce qu'on voulait lui dire.
    digest: String,
    code: String,
}

/// Un paquet de réveil parti (essais).
#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    pub from: Ipv4Addr,
    pub to: Ipv4Addr,
    pub mac: [u8; 6],
}

pub struct WakeOthers {
    path: PathBuf,
    stored: Mutex<Stored>,
    failures: Mutex<HashMap<String, Failure>>,
    /// Les Stations vues par leur annonce sur le réseau : adresse du moment.
    seen: Mutex<HashMap<String, SocketAddrV4>>,
    networks: Mutex<Option<(Instant, Vec<Network>)>>,
    limits: Mutex<HashMap<String, VecDeque<Instant>>>,
    /// Quelque chose a changé : le redire tout de suite.
    again: tokio::sync::Notify,
    /// Les essais ne lisent ni n'écrivent sur le vrai réseau.
    #[cfg(test)]
    pub fake: Mutex<(Vec<crate::wake::Card>, Vec<Network>)>,
    /// Les voisins simulés : adresse → carte.
    #[cfg(test)]
    pub neighbours: Mutex<HashMap<Ipv4Addr, [u8; 6]>>,
    #[cfg(test)]
    pub sent: Mutex<Vec<Sent>>,
    /// Écritures de `wake-others.json` (essais).
    #[cfg(test)]
    pub writes: std::sync::atomic::AtomicUsize,
    /// Déclarations dites à une autre Station (essais).
    #[cfg(test)]
    pub said: std::sync::atomic::AtomicUsize,
}

impl WakeOthers {
    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join(FILE);
        let stored = crate::store::load_json(&path);
        // La copie que garde la lecture porte aussi le secret des billets.
        let backup = crate::store::backup_of(&path);
        if backup.is_file()
            && let Err(e) = crate::update::acl::secure_file(&backup)
        {
            tracing::warn!("réveil : droits de {} pas posés : {e:#}", backup.display());
        }
        WakeOthers {
            stored: Mutex::new(stored),
            path,
            failures: Mutex::default(),
            seen: Mutex::default(),
            networks: Mutex::default(),
            limits: Mutex::default(),
            again: tokio::sync::Notify::new(),
            #[cfg(test)]
            fake: Mutex::default(),
            #[cfg(test)]
            neighbours: Mutex::default(),
            #[cfg(test)]
            sent: Mutex::default(),
            #[cfg(test)]
            writes: Default::default(),
            #[cfg(test)]
            said: Default::default(),
        }
    }

    fn change<T>(&self, f: impl FnOnce(&mut Stored) -> T) -> Result<T> {
        let mut stored = self.stored.lock().unwrap();
        let mut next = stored.clone();
        let out = f(&mut next);
        let bytes = serde_json::to_vec_pretty(&next)?;
        #[cfg(test)]
        self.writes.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        crate::durable::try_write_then(&self.path, bytes, |tmp| crate::update::acl::secure_file(tmp).map_err(|e| std::io::Error::other(format!("{e:#}"))))
            .with_context(|| self.path.display().to_string())?;
        *stored = next;
        Ok(out)
    }

    /// Le secret des billets, tiré la première fois qu'on en a besoin.
    fn secret(&self) -> Result<Vec<u8>> {
        let known = |st: &Stored| hex::decode(&st.secret).ok().filter(|s| s.len() == 32);
        if let Some(secret) = known(&self.stored.lock().unwrap()) {
            return Ok(secret);
        }
        self.change(|st| {
            known(st).unwrap_or_else(|| {
                let secret: [u8; 32] = rand::random();
                st.secret = hex::encode(secret);
                secret.to_vec()
            })
        })
    }

    fn computer(&self, id: &str) -> Option<Computer> {
        self.stored.lock().unwrap().computers.iter().find(|c| c.id == id).cloned()
    }

    /// Une Station s'annonce à cette adresse. Nouvelle, ou revenue : on peut lui
    /// parler de nouveau. Si sa carte n'avait pas pu être vérifiée, on lui dit
    /// n'avoir rien reçu : elle se redira, et sa carte sera relue. Une fois par
    /// retour, jamais à intervalle régulier.
    fn announced(&self, id: &str, addr: SocketAddrV4) {
        if self.seen.lock().unwrap().insert(id.to_string(), addr) == Some(addr) {
            return;
        }
        self.failures.lock().unwrap().remove(id);
        if self.computer(id).is_some_and(|c| c.target.is_some_and(|t| t.cards.is_empty())) {
            let again = self.change(|st| {
                if let Some(c) = st.computers.iter_mut().find(|c| c.id == id) {
                    (c.told, c.holds) = (None, None);
                }
            });
            if let Err(e) = again {
                tracing::warn!("réveil : carte à revérifier pas notée : {e:#}");
            }
        }
        self.again.notify_one();
    }

    /// Les cartes et les réseaux de cet ordinateur ; `fresh` : relus maintenant.
    async fn place(&self, fresh: bool) -> (Vec<crate::wake::Card>, Vec<Network>) {
        #[cfg(test)]
        {
            let _ = fresh;
            self.fake.lock().unwrap().clone()
        }
        #[cfg(not(test))]
        {
            let kept = self.networks.lock().unwrap().as_ref().filter(|(at, n)| !fresh && !n.is_empty() && at.elapsed() < NETWORKS_EVERY).map(|(_, n)| n.clone());
            let networks = match kept {
                Some(n) => n,
                None => {
                    let read = tokio::task::spawn_blocking(crate::lan::networks).await.unwrap_or_default();
                    *self.networks.lock().unwrap() = Some((Instant::now(), read.clone()));
                    read
                }
            };
            (crate::wake::cards(), networks)
        }
    }

    /// Les réseaux de cet ordinateur, sans attendre : ceux du dernier relevé,
    /// refait à côté s'il date.
    fn networks_now(s: &AppState) -> Vec<Network> {
        #[cfg(test)]
        {
            s.wake_others.fake.lock().unwrap().1.clone()
        }
        #[cfg(not(test))]
        {
            let kept = s.wake_others.networks.lock().unwrap().clone();
            let age = kept.as_ref().map(|(at, _)| at.elapsed());
            if age.is_none_or(|a| a >= NETWORKS_EVERY) {
                let st = s.clone();
                tokio::spawn(async move { st.wake_others.place(false).await });
            }
            kept.filter(|_| age.is_some_and(|a| a < NETWORKS_EVERY * 3)).map(|(_, n)| n).unwrap_or_default()
        }
    }

    /// La carte vue à cette adresse du réseau local.
    async fn card_at(&self, ip: Ipv4Addr) -> Option<[u8; 6]> {
        #[cfg(test)]
        {
            self.neighbours.lock().unwrap().get(&ip).copied()
        }
        #[cfg(not(test))]
        {
            // Elle vient de nous parler : son adresse se résout, au pire un peu après.
            for _ in 0..3 {
                if let Some(mac) = tokio::task::spawn_blocking(move || crate::lan::neighbour(ip)).await.ok().flatten() {
                    return Some(mac);
                }
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
            None
        }
    }

    /// Un numéro plus grand que tous les précédents, même si le fichier a été
    /// perdu : la date en secondes, au moins.
    fn number(&self) -> Result<u64> {
        self.change(|st| {
            st.spoken = now_secs().max(st.spoken + 1);
            st.spoken
        })
    }

    /// Au plus `max` fois par `window` pour chaque clé ; rien n'est compté si
    /// l'une d'elles est pleine, et l'on rend l'attente.
    fn take(&self, rules: &[(String, usize, Duration)]) -> Result<(), Duration> {
        let mut limits = self.limits.lock().unwrap();
        let now = Instant::now();
        let longest = Duration::from_secs(600);
        limits.retain(|_, q| {
            while q.front().is_some_and(|t| now.saturating_duration_since(*t) >= longest) {
                q.pop_front();
            }
            !q.is_empty()
        });
        for (key, max, window) in rules {
            let Some(q) = limits.get(key) else { continue };
            let inside: Vec<&Instant> = q.iter().filter(|t| now.saturating_duration_since(**t) < *window).collect();
            if inside.len() >= *max {
                return Err(*window - now.saturating_duration_since(*inside[0]));
            }
        }
        for (key, ..) in rules {
            limits.entry(key.clone()).or_default().push_back(now);
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn forget_limits(&self) {
        self.limits.lock().unwrap().clear();
    }

    /// Essais de parler à une autre Station restés sans suite.
    #[cfg(test)]
    pub fn failed(&self) -> u32 {
        self.failures.lock().unwrap().len() as u32
    }

    #[cfg(test)]
    pub fn retry_now(&self) {
        self.failures.lock().unwrap().clear();
    }
}

/// L'identifiant de cette Station ; `None` sans certificat (développement en
/// HTTP) : rien de tout cela n'est alors possible.
pub fn own_id(s: &AppState) -> Option<String> {
    pass::station_id(s.tls_fingerprint.as_deref()?)
}

fn clean_name(name: &str) -> String {
    name.trim().chars().filter(|c| !c.is_control()).take(60).collect()
}

// --- Qui a le droit de réveiller cet ordinateur ------------------------------------------

/// Ce qui désigne un appareil dans son billet. Le mot de passe d'un compte en
/// fait partie : changé, l'ancien billet ne vaut plus rien.
fn account_holder(s: &AppState, account: &str) -> Option<[String; 3]> {
    Some(["k".into(), account.into(), s.kyber.login_hash(account)?])
}

fn kybernow_holder(entry: &str) -> [String; 3] {
    ["a".into(), entry.into(), String::new()]
}

fn ticket_of(secret: &[u8], holder: &[String; 3]) -> String {
    pass::ticket(secret, &[&holder[0], &holder[1], &holder[2]])
}

/// Tous les appareils qui peuvent se connecter ici, sauf ceux venus par une
/// invitation : ils ont leur session, pas le reste de la maison. Registre des
/// droits abîmé : on ne sait plus qui est venu par une invitation, donc personne.
fn holders(s: &AppState) -> Vec<[String; 3]> {
    let mut all: Vec<[String; 3]> = Vec::new();
    if s.rights.notice().is_some() {
        return all;
    }
    for (account, hash) in s.kyber.login_hashes().unwrap_or_default() {
        if s.rights.role(s, &account) != Role::Invited {
            all.push(["k".into(), account, hash]);
        }
    }
    let (accept, attached) = {
        let settings = s.settings.lock().unwrap();
        (settings.account.accept, settings.account.attached())
    };
    if accept && attached {
        let since = now_secs().saturating_sub(ACCOUNT_FRESH);
        for e in s.accounts.entries() {
            if e.last_seen >= since && e.rights.has(Right::Session) && !s.accounts.is_blocked(&e.account, &e.device) {
                all.push(kybernow_holder(&e.id));
            }
        }
    }
    all.truncate(MAX_CHECKS);
    all
}

/// Qui appelle, s'il a le droit de réveiller les ordinateurs de la maison :
/// tout appareil ajouté qui peut se connecter ici, sauf par une invitation.
/// La même règle que les consoles du réseau ; et personne tant que le registre
/// des droits est abîmé ou ne se lit pas.
pub fn member(s: &AppState, headers: &HeaderMap) -> Result<Caller, Refusal> {
    let sure = s.rights.notice().is_none();
    let caller = match crate::accounts::authorize(s, headers, Some(Right::Session), Use::Reusable, false) {
        Some(found) => rights::kybernow_caller(s, &found.map_err(|d| Refusal::new(d.status(), d.code(), d.msg()))?),
        None => rights::caller(s, headers)?,
    };
    if caller.role == Role::Invited {
        return Err(Refusal::new(StatusCode::FORBIDDEN, "not_trusted", Msg::new("wake.invited")));
    }
    if !sure {
        return Err(Refusal::new(StatusCode::SERVICE_UNAVAILABLE, "rights_unsure", Msg::new("wake.rightsUnsure")));
    }
    Ok(caller)
}

/// L'appareil derrière cet appelant, qui tient les présentations qu'il fait :
/// il garde le même nom quand il est appairé de nouveau.
fn holder_key(s: &AppState, who: &Who) -> String {
    match who {
        Who::Admin => "admin".into(),
        Who::Kyber(account) => s.rights.device_of(account).map_or_else(|| format!("k:{account}"), |d| format!("d:{d}")),
        Who::KyberNow { entry, .. } => format!("a:{entry}"),
    }
}

/// Les appareils de confiance d'aujourd'hui ; `None` : on ne peut pas le savoir
/// pour l'instant, donc rien ne change.
fn trusted_now(s: &AppState) -> Option<BTreeSet<String>> {
    if s.rights.notice().is_some() {
        return None;
    }
    let mut all = BTreeSet::from(["admin".to_string()]);
    for (account, _) in s.kyber.login_hashes().ok()? {
        if rights::May::of(s.rights.role(s, &account)).settings {
            all.insert(holder_key(s, &Who::Kyber(account)));
        }
    }
    let account = s.settings.lock().unwrap().account.clone();
    if account.accept && account.attached() {
        let since = now_secs().saturating_sub(ACCOUNT_FRESH);
        for e in s.accounts.entries() {
            let role = s.rights.kybernow_role(&e.id, e.rights.has(Right::Admin), e.key.as_deref());
            if e.last_seen >= since && rights::May::of(role).settings && !s.accounts.is_blocked(&e.account, &e.device) {
                all.insert(format!("a:{}", e.id));
            }
        }
    }
    Some(all)
}

/// Un ordinateur que tient encore un appareil de confiance.
fn held(s: &AppState, c: &Computer) -> bool {
    trusted_now(s).is_none_or(|t| !c.by.is_disjoint(&t))
}

/// `wake_pass` de `GET /api/stream/info` : le billet de cet appareil, à garder
/// pour le jour où cet ordinateur dormira. `null` : pas pour cet appelant, ou
/// pas par ce chemin (une page servie par le relais passe en clair chez lui).
pub fn for_info(s: &AppState, headers: &HeaderMap, via: Option<&Via>) -> Value {
    if via.is_some_and(|v| v.kind != StreamKind::AdminTls) {
        return Value::Null;
    }
    let (Some(id), Ok(caller)) = (own_id(s), member(s, headers)) else { return Value::Null };
    let holder = match &caller.who {
        Who::Admin => return Value::Null,
        Who::Kyber(account) => account_holder(s, account),
        Who::KyberNow { entry, .. } => Some(kybernow_holder(entry)),
    };
    let (Some(holder), Ok(secret)) = (holder, s.wake_others.secret()) else { return Value::Null };
    let WakeSettings { by, changes, .. } = s.settings.lock().unwrap().wake.clone();
    let mut v = json!({ "id": id, "ticket": ticket_of(&secret, &holder), "by": by, "changes": changes });
    // De quoi présenter les ordinateurs entre eux : à un appareil de confiance seulement.
    if caller.may.settings {
        // Ceux qu'il a lui-même présentés : un autre appareil les présente à
        // son tour, et la présentation survit au premier. Et ceux qu'on a oubliés.
        let me = holder_key(s, &caller.who);
        let stored = s.wake_others.stored.lock().unwrap();
        v["computers"] = stored.computers.iter().filter(|c| c.by.contains(&me)).map(|c| &c.id).chain(stored.forgotten.keys()).map(|id| json!(id)).collect();
        drop(stored);
        v["networks"] = WakeOthers::networks_now(s).into_iter().map(|n| json!(n.id)).collect();
    }
    v
}

// --- D'une Station à l'autre ----------------------------------------------------------------

/// Ce que cet ordinateur dit à une Station qui pourra le réveiller.
#[derive(Debug, Serialize, Deserialize)]
struct Statement {
    v: u32,
    /// Son numéro, toujours plus grand ([`WakeOthers::number`]) ; posé au
    /// moment de la dire.
    #[serde(default)]
    n: u64,
    /// Le numéro de la dernière reçue de `to` ; posé au même moment.
    #[serde(default)]
    holds: Option<u64>,
    /// À qui : la même déclaration ne vaut pas pour une autre Station.
    to: String,
    name: String,
    /// Faux : « ne me réveille plus », et oublie ce que je t'ai dit.
    allow: bool,
    #[serde(default)]
    cards: Vec<Card>,
    #[serde(default)]
    checks: BTreeSet<String>,
    /// Et ce que je peux pour toi.
    offers: Offers,
}

/// La déclaration, signée de la clé du certificat de la Station.
#[derive(Debug, Serialize, Deserialize)]
struct Envelope {
    statement: String,
    cert: String,
    scheme: u16,
    signature: String,
}

/// Ce qui est signé : un contexte propre à cet usage, puis le texte.
fn signed_bytes(statement: &str) -> Vec<u8> {
    let mut out = b"kn-wake-station/1\n".to_vec();
    out.extend_from_slice(&Sha256::digest(statement.as_bytes()));
    out
}

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

fn seal(data_dir: &Path, statement: String) -> Result<Envelope> {
    use rustls::SignatureScheme as S;
    let (cert, key) = crate::tls::ensure_certificate(data_dir)?;
    let cert = CertificateDer::from_pem_file(&cert).map_err(|e| anyhow::anyhow!("certificat d'Admin : {e}"))?;
    let key = PrivateKeyDer::from_pem_file(&key).map_err(|e| anyhow::anyhow!("clé d'Admin : {e}"))?;
    let key = rustls::crypto::ring::sign::any_supported_type(&key)?;
    let signer = key.choose_scheme(&[S::ECDSA_NISTP256_SHA256, S::ECDSA_NISTP384_SHA384, S::ED25519, S::RSA_PSS_SHA256]).context("clé d'Admin d'une sorte inconnue")?;
    let signature = signer.sign(&signed_bytes(&statement))?;
    Ok(Envelope { cert: B64.encode(&cert), scheme: signer.scheme().into(), signature: B64.encode(signature), statement })
}

/// L'identifiant de la Station qui a signé, si elle est de `known` et si la
/// signature est la sienne.
fn open(envelope: &Envelope, known: impl Fn(&str) -> bool) -> Option<String> {
    let cert = CertificateDer::from(B64.decode(&envelope.cert).ok()?);
    let id = Some(hex::encode(Sha256::digest(&cert))).filter(|id| known(id))?;
    let signature = B64.decode(&envelope.signature).ok()?;
    let algorithms = rustls::crypto::ring::default_provider().signature_verification_algorithms;
    let (_, candidates) = algorithms.mapping.iter().find(|(scheme, _)| u16::from(*scheme) == envelope.scheme)?;
    let entity = webpki::EndEntityCert::try_from(&cert).ok()?;
    let message = signed_bytes(&envelope.statement);
    candidates.iter().any(|a| entity.verify_signature(*a, &message, &signature).is_ok()).then_some(id)
}

/// Pourquoi cette Station ne peut pas réveiller cet ordinateur ; `None` : elle
/// le peut.
fn cannot(s: &AppState, c: &Computer, networks: &[Network]) -> Option<&'static str> {
    match &c.target {
        // Il n'a rien dit, ou il a demandé à ne plus être réveillé d'ici.
        None => Some("not_seen"),
        Some(_) if !s.settings.lock().unwrap().wake.others => Some("off"),
        Some(_) if !c.allowed => Some("not_allowed"),
        // Pas celle vue à l'adresse d'où il parle ([`hear`]).
        Some(t) if t.cards.is_empty() => Some("card"),
        Some(t) if !t.cards.iter().any(|c| networks.iter().any(|n| n.id == c.network)) => Some("other_network"),
        Some(_) => None,
    }
}

/// Ce que cet ordinateur dit à `to` en ce moment. « Réveillé par… » une autre
/// Station : rien d'autre que « ne me réveille plus ».
async fn statement(s: &AppState, to: &str, allow: bool) -> Result<Statement> {
    let (cards, networks) = s.wake_others.place(false).await;
    let code = s.wake_others.computer(to).map_or(Some("not_seen"), |c| cannot(s, &c, &networks));
    let offers = Offers { can: code.is_none(), code: code.map(Into::into) };
    let cards: Vec<Card> = cards
        .iter()
        .filter_map(|c| {
            let ip: Ipv4Addr = c.ipv4.as_deref()?.parse().ok()?;
            Some(Card { mac: c.mac.clone(), network: networks.iter().find(|n| n.ipv4 == ip)?.id.clone() })
        })
        .take(MAX_CARDS)
        .collect();
    let checks = if allow {
        let secret = s.wake_others.secret()?;
        let st = s.clone();
        // Lit la configuration de Kyber.
        let holders = tokio::task::spawn_blocking(move || holders(&st)).await?;
        holders.iter().map(|h| pass::check(&pass::pass(&ticket_of(&secret, h), to))).collect()
    } else {
        BTreeSet::new()
    };
    let name = clean_name(&crate::system::computer_name().unwrap_or_else(|| "KyberNow".into()));
    Ok(Statement { v: 1, n: 0, holds: None, to: to.into(), name, allow, cards: if allow { cards } else { Vec::new() }, checks, offers })
}

/// `POST /api/wake/station` : un ordinateur dit comment le réveiller, et qui
/// en a le droit. Sans compte : la signature et la présentation faite par un
/// appareil de confiance en tiennent lieu. Du réseau local seulement.
pub async fn hear(State(s): State<AppState>, ConnectInfo(peer): ConnectInfo<SocketAddr>, req: Request) -> Result<Json<Value>, Refusal> {
    let bad = || Refusal::new(StatusCode::BAD_REQUEST, "bad_request", Msg::new("rights.badBody"));
    let body = tokio::time::timeout(Duration::from_secs(10), axum::body::to_bytes(req.into_body(), MAX_STATEMENT)).await;
    let envelope: Envelope = body.ok().and_then(Result::ok).and_then(|b| serde_json::from_slice(&b).ok()).ok_or_else(bad)?;
    let unknown = || Refusal::new(StatusCode::NOT_FOUND, "unknown_computer", Msg::new("wake.unknown"));
    let from = open(&envelope, |id| s.wake_others.computer(id).is_some()).ok_or_else(unknown)?;
    let known = s.wake_others.computer(&from).filter(|c| held(&s, c)).ok_or_else(unknown)?;
    let said: Statement = serde_json::from_str(&envelope.statement).map_err(|_| bad())?;
    if own_id(&s).as_deref() != Some(said.to.as_str()) {
        return Err(unknown());
    }
    let (_, networks) = s.wake_others.place(false).await;
    let near = match peer.ip().to_canonical() {
        IpAddr::V4(ip) => networks.iter().any(|n| n.contains(ip)).then_some(ip),
        IpAddr::V6(_) => None,
    };
    let other_network = || Refusal::new(StatusCode::CONFLICT, "other_network", Msg::new("wake.otherNetwork").with("name", clean_name(&said.name)));
    let Some(ip) = near else { return Err(other_network()) };
    // Sa carte est celle qu'on voit à l'adresse d'où il parle, ou rien.
    let card = if said.allow { s.wake_others.card_at(ip).await } else { None };
    let target = said.allow.then(|| Target {
        at: now_secs(),
        cards: said
            .cards
            .iter()
            .filter(|c| c.network.len() <= 64)
            .filter_map(|c| Some(Card { mac: pass::format_mac(pass::parse_mac(&c.mac).filter(|m| Some(*m) == card)?), network: c.network.clone() }))
            .take(MAX_CARDS)
            .collect(),
        checks: said.checks.iter().filter(|c| c.len() == 32).take(MAX_CHECKS).cloned().collect(),
    });
    let name = clean_name(&said.name);
    // Elle n'a pas, ou plus, ce que nous lui avons dit : nous le redirons. Elle
    // l'a, et ne peut rien pour nous : le redire n'y changerait rien.
    let deaf = known.told.is_some() && said.holds.is_none_or(|n| n < known.told_n);
    let newer = s
        .wake_others
        .change(|st| {
            // Numéro déjà vu, ou d'avant : elle a dit autre chose depuis.
            if st.heard.get(&from).is_some_and(|n| said.n <= *n) {
                return false;
            }
            let Some(c) = st.computers.iter_mut().find(|c| c.id == from) else { return false };
            if !name.is_empty() {
                c.name = name.clone();
            }
            c.target = target;
            c.offers = Some(said.offers.clone());
            c.seen = now_secs();
            c.holds = Some(said.n);
            c.addr = c.addr.map(|a| SocketAddrV4::new(ip, a.port()));
            if deaf {
                c.told = None;
            }
            st.heard.insert(from.clone(), said.n);
            true
        })
        .map_err(crate::api::ApiError::from)?;
    if !newer {
        return Err(Refusal::new(StatusCode::CONFLICT, "outdated", Msg::new("wake.outdated")));
    }
    // Elle est éveillée : c'est le moment de lui répondre, s'il y a de quoi.
    s.wake_others.failures.lock().unwrap().remove(&from);
    s.wake_others.again.notify_one();
    let computer = s.wake_others.computer(&from).ok_or_else(unknown)?;
    let code = cannot(&s, &computer, &networks);
    Ok(Json(json!({ "can": code.is_none(), "code": code })))
}

/// Numérote et signe.
async fn sealed(s: &AppState, statement: &mut Statement) -> Result<Envelope> {
    statement.n = s.wake_others.number()?;
    statement.holds = s.wake_others.computer(&statement.to).and_then(|c| c.holds);
    let (dir, text) = (s.data_dir.clone(), serde_json::to_string(statement)?);
    tokio::task::spawn_blocking(move || seal(&dir, text)).await?
}

/// Dit à la Station `to` ce qu'il faut pour réveiller cet ordinateur.
/// `Err` : pas jointe (`unreachable`), trop ancienne, ou elle ne nous connaît
/// pas encore.
async fn say(s: &AppState, to: &str, addr: SocketAddrV4, statement: &mut Statement) -> Result<Result<Offers, String>> {
    use http_body_util::BodyExt;
    let fingerprint: [u8; 32] = hex::decode(to)?.try_into().map_err(|_| anyhow::anyhow!("identifiant"))?;
    let envelope = sealed(s, statement).await?;
    let request = axum::http::Request::post("/api/wake/station")
        .header("host", addr.to_string())
        .header("content-type", "application/json")
        .header(crate::auth::CSRF_HEADER, "1")
        .body(axum::body::Body::from(serde_json::to_vec(&envelope)?))?;
    #[cfg(test)]
    s.wake_others.said.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let call = async {
        // Le certificat attendu, ou rien n'est dit.
        let mut sender = crate::kyber_proxy::connect(&addr.to_string(), crate::kyber_proxy::make_connector(fingerprint)).await?;
        let response = sender.send_request(request).await?;
        let status = response.status();
        let body = http_body_util::Limited::new(response.into_body(), 16 * 1024).collect().await.map_err(|e| anyhow::anyhow!("{e}"))?.to_bytes();
        let v: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        let code = v["code"].as_str().map(str::to_owned);
        anyhow::Ok(if status.is_success() {
            Ok(Offers { can: v["can"] == true, code })
        } else {
            Err(code.unwrap_or_else(|| if status == StatusCode::NOT_FOUND { "too_old" } else { "failed" }.into()))
        })
    };
    tokio::time::timeout(SAY_WITHIN, call).await.context("pas de réponse")?
}

/// Une adresse vue par son annonce, joignable sans passer par le routeur.
fn address_of(s: &AppState, id: &str, networks: &[Network]) -> Option<SocketAddrV4> {
    let addr = *s.wake_others.seen.lock().unwrap().get(id)?;
    networks.iter().any(|n| n.contains(*addr.ip())).then_some(addr)
}

/// Retire les ordinateurs que plus aucun appareil de confiance ne tient, et
/// ceux jamais revus depuis longtemps.
async fn tidy(s: &AppState, networks: &[Network]) {
    let Some(trusted) = trusted_now(s) else { return };
    let now = now_secs();
    let old: Vec<Computer> = s.wake_others.stored.lock().unwrap().computers.clone();
    let here: HashMap<String, SocketAddrV4> = old.iter().filter_map(|c| Some((c.id.clone(), address_of(s, &c.id, networks)?))).collect();
    // Au jour près : rien à écrire à chaque passage.
    let fresh = |c: &Computer| if here.contains_key(&c.id) && now.saturating_sub(c.seen) >= DAY { now } else { c.seen };
    let addr = |c: &Computer| here.get(&c.id).copied().or(c.addr);
    if old.iter().any(|c| (fresh(c), addr(c)) != (c.seen, c.addr)) {
        let kept = s.wake_others.change(|st| st.computers.iter_mut().for_each(|c| (c.seen, c.addr) = (fresh(c), addr(c))));
        if let Err(e) = kept {
            tracing::warn!("réveil : ordinateurs vus pas notés : {e:#}");
        }
    }
    for c in old {
        if !c.by.is_disjoint(&trusted) && now.saturating_sub(fresh(&c)) < COMPUTER_FRESH {
            continue;
        }
        tracing::info!("réveil : « {} » n'est plus connu ici", c.name);
        if let Err(e) = remove(s, &c.id, networks).await {
            tracing::warn!("réveil : « {} » pas retiré : {e:#}", c.name);
        }
    }
}

/// Un passage : redit à chaque Station présentée ce qui a changé.
async fn round(s: &AppState) {
    let (_, networks) = s.wake_others.place(false).await;
    // Pas encore de réseau (sortie de veille), ou pas de droits lisibles : rien
    // de juste à dire.
    if networks.is_empty() || s.rights.notice() == Some("unread") {
        return;
    }
    tidy(s, &networks).await;
    let computers: Vec<String> = s.wake_others.stored.lock().unwrap().computers.iter().map(|c| c.id.clone()).collect();
    let by = s.settings.lock().unwrap().wake.by.clone();
    for id in computers {
        let Some(addr) = address_of(s, &id, &networks) else { continue };
        let mut what = match statement(s, &id, by.as_ref().is_none_or(|b| *b == id)).await {
            Ok(what) => what,
            Err(e) => {
                tracing::warn!("réveil : déclaration pas écrite : {e:#}");
                continue;
            }
        };
        // Sans son numéro : la même chose ne se redit pas.
        let digest = hex::encode(Sha256::digest(serde_json::to_vec(&what).unwrap_or_default()));
        if s.wake_others.computer(&id).is_none_or(|c| c.told.as_deref() == Some(digest.as_str())) {
            continue;
        }
        if s.wake_others.failures.lock().unwrap().get(&id).is_some_and(|f| f.digest == digest) {
            continue;
        }
        let failed = match say(s, &id, addr, &mut what).await {
            Ok(Ok(offers)) => {
                let kept = s.wake_others.change(|st| {
                    if let Some(c) = st.computers.iter_mut().find(|c| c.id == id) {
                        (c.told, c.told_n, c.offers) = (Some(digest.clone()), what.n, Some(offers));
                    }
                });
                if let Err(e) = kept {
                    tracing::warn!("réveil : réponse pas notée : {e:#}");
                }
                s.wake_others.failures.lock().unwrap().remove(&id);
                continue;
            }
            Ok(Err(code)) => {
                // Elle nous connaissait, et plus maintenant : ce qu'elle avait
                // dit d'elle ne vaut plus.
                if code == "unknown_computer" {
                    let gone = s.wake_others.change(|st| {
                        if let Some(c) = st.computers.iter_mut().find(|c| c.id == id && c.told.is_some()) {
                            (c.told, c.offers, c.target) = (None, None, None);
                        }
                    });
                    if let Err(e) = gone {
                        tracing::warn!("réveil : réponse pas notée : {e:#}");
                    }
                }
                code
            }
            Err(e) => {
                tracing::debug!("réveil : {addr} pas joint : {e:#}");
                "unreachable".into()
            }
        };
        s.wake_others.failures.lock().unwrap().insert(id, Failure { digest, code: failed });
    }
}

/// Suit les annonces des Stations du réseau, et leur redit ce qui change.
/// Rien n'est cherché tant qu'aucun ordinateur n'a été présenté.
pub fn supervise(s: AppState, daemon: Option<mdns_sd::ServiceDaemon>) {
    let Some(daemon) = daemon.filter(|_| own_id(&s).is_some()) else { return };
    tokio::spawn(async move {
        let mut looking = false;
        let mut before = std::time::SystemTime::now();
        loop {
            let _ = tokio::time::timeout(TICK, s.wake_others.again.notified()).await;
            // L'horloge a sauté : l'ordinateur dormait, peut-être ailleurs.
            let now = std::time::SystemTime::now();
            if now.duration_since(before).is_ok_and(|d| d > TICK * 6) {
                *s.wake_others.networks.lock().unwrap() = None;
            }
            before = now;
            if s.wake_others.stored.lock().unwrap().computers.is_empty() {
                continue;
            }
            if !looking {
                looking = watch(s.clone(), &daemon);
            }
            round(&s).await;
        }
    });
}

fn watch(s: AppState, daemon: &mdns_sd::ServiceDaemon) -> bool {
    use mdns_sd::ServiceEvent;
    let events = match daemon.browse(crate::discovery::SERVICE_TYPE) {
        Ok(events) => events,
        Err(e) => {
            tracing::warn!("réveil : annonces des autres Stations pas lues : {e}");
            return false;
        }
    };
    std::thread::spawn(move || {
        let mut names: HashMap<String, String> = HashMap::new();
        while let Ok(event) = events.recv() {
            match event {
                ServiceEvent::ServiceResolved(found) => {
                    let Some(id) = found.get_property_val_str("fp").and_then(pass::station_id) else { continue };
                    let networks = s.wake_others.networks.lock().unwrap().as_ref().map(|(_, n)| n.clone()).unwrap_or_default();
                    let mut addresses: Vec<Ipv4Addr> = found.get_addresses_v4().into_iter().collect();
                    addresses.sort_by_key(|a| (!networks.iter().any(|n| n.contains(*a)), *a));
                    let Some(ip) = addresses.first() else { continue };
                    if names.len() >= MAX_SEEN && s.wake_others.computer(&id).is_none() {
                        continue;
                    }
                    names.insert(found.fullname.clone(), id.clone());
                    let addr = SocketAddrV4::new(*ip, found.port);
                    s.wake_others.announced(&id, addr);
                }
                ServiceEvent::ServiceRemoved(_, fullname) => {
                    if let Some(id) = names.remove(&fullname) {
                        s.wake_others.seen.lock().unwrap().remove(&id);
                    }
                }
                _ => {}
            }
        }
    });
    true
}

// --- La demande d'un appareil -----------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AskBody {
    /// L'ordinateur à réveiller (`pass::station_id`).
    id: String,
    /// Le laissez-passer qu'il a donné à cet appareil pour cette Station.
    pass: String,
}

/// `POST /api/wake` : réveiller un ordinateur de ce réseau. `200` : la
/// demande est partie, rien de plus.
pub async fn ask(State(s): State<AppState>, headers: HeaderMap, body: axum::body::Bytes) -> Result<Json<Value>, Refusal> {
    let me = member(&s, &headers)?;
    let b: AskBody = serde_json::from_slice(&body).map_err(|_| Refusal::new(StatusCode::BAD_REQUEST, "bad_request", Msg::new("rights.badBody")))?;
    let who = match &me.who {
        Who::Admin => "admin".to_string(),
        Who::Kyber(account) => format!("k-{account}"),
        Who::KyberNow { entry, .. } => format!("a-{entry}"),
    };
    limited(&s, &[(format!("essais {who}"), 60, minutes(10))])?;
    // Inconnu, ou sans laissez-passer valable : la même réponse.
    let check = pass::check(&b.pass);
    let computer = pass::station_id(&b.id)
        .and_then(|id| s.wake_others.computer(&id))
        .filter(|c| c.target.as_ref().is_some_and(|t| t.checks.contains(&check)) && held(&s, c))
        .ok_or_else(|| Refusal::new(StatusCode::NOT_FOUND, "unknown_computer", Msg::new("wake.unknown")))?;
    wake(&s, computer, &who, &me.name(&s)).await
}

/// `POST /api/wake/computers/{id}` : « Réveiller », dans Admin. Pas de
/// laissez-passer ici : il suffit qu'un appareil de confiance des deux les ait
/// présentés, et que l'ordinateur endormi ait lui-même dit à cette Station,
/// tant qu'il était allumé, comment le réveiller.
pub async fn ask_from_admin(State(s): State<AppState>, UrlPath(id): UrlPath<String>) -> Result<Json<Value>, Refusal> {
    let computer = pass::station_id(&id).and_then(|id| s.wake_others.computer(&id)).filter(|c| c.target.is_some() && held(&s, c)).ok_or_else(unknown)?;
    wake(&s, computer, "admin", "Admin").await
}

fn limited(s: &AppState, rules: &[(String, usize, Duration)]) -> Result<(), Refusal> {
    s.wake_others.take(rules).map_err(|wait| {
        let seconds = wait.as_secs().max(1);
        Refusal::new(StatusCode::TOO_MANY_REQUESTS, "too_soon", Msg::new("wake.tooSoon").with("seconds", seconds)).retry_after(seconds)
    })
}

fn minutes(n: u64) -> Duration {
    Duration::from_secs(n * 60)
}

/// Envoie le signal à un ordinateur dont le demandeur a prouvé le droit :
/// `who`, pour les limites ; `by`, pour le fil.
async fn wake(s: &AppState, computer: Computer, who: &str, by: &str) -> Result<Json<Value>, Refusal> {
    // Le réseau d'aujourd'hui, pas celui de la dernière déclaration.
    let (_, networks) = s.wake_others.place(true).await;
    let name = computer.name.as_str();
    match cannot(s, &computer, &networks) {
        None => {}
        Some("off") => return Err(Refusal::new(StatusCode::FORBIDDEN, "off", Msg::new("wake.off"))),
        Some("not_allowed") => return Err(Refusal::new(StatusCode::FORBIDDEN, "not_allowed", Msg::new("wake.notAllowed").with("name", name))),
        Some("other_network") => return Err(Refusal::new(StatusCode::CONFLICT, "other_network", Msg::new("wake.otherNetwork").with("name", name))),
        Some(_) => return Err(unknown()),
    }
    let shots: Vec<(Network, [u8; 6])> = computer
        .target
        .iter()
        .flat_map(|t| &t.cards)
        .filter_map(|c| Some((networks.iter().find(|n| n.id == c.network)?.clone(), pass::parse_mac(&c.mac)?)))
        .collect();
    limited(
        s,
        &[
            (format!("de {who} à {}", computer.id), 1, Duration::from_secs(10)),
            (format!("de {who}"), 10, minutes(10)),
            (format!("à {}", computer.id), 20, minutes(10)),
            ("tous".into(), 60, minutes(10)),
        ],
    )?;
    let st = s.clone();
    let sent = tokio::task::spawn_blocking(move || send(&st, &shots)).await.unwrap_or(0);
    if sent == 0 {
        return Err(Refusal::new(StatusCode::SERVICE_UNAVAILABLE, "failed", Msg::new("wake.notSent")));
    }
    tracing::info!("réveil de « {name} » demandé par {by} : {sent} paquets partis");
    s.activity.event("info", Msg::new("events.wakeSent").with("computer", name).with("name", by));
    let last = Last { id: computer.id.clone(), by: by.into(), at: now_secs(), back_after: None };
    if let Err(e) = s.wake_others.change(|st| st.last = Some(last.clone())) {
        tracing::warn!("réveil : demande pas notée : {e:#}");
    }
    tokio::spawn(look_for(s.clone(), last));
    Ok(Json(json!({ "sent": true, "by": crate::system::computer_name(), "name": name })))
}

/// Guette le retour de l'ordinateur : il est là quand sa Station répond, avec
/// son certificat, à l'adresse de son annonce, ou à la dernière connue : après
/// un réveil, l'annonce peut tarder. On vient de demander son réveil : aucun
/// risque de le réveiller malgré la personne.
async fn look_for(s: AppState, asked: Last) {
    let start = Instant::now();
    while start.elapsed() < LOOK_FOR {
        let (_, networks) = s.wake_others.place(false).await;
        let last = s.wake_others.computer(&asked.id).and_then(|c| c.addr).filter(|a| networks.iter().any(|n| n.contains(*a.ip())));
        let announced = address_of(&s, &asked.id, &networks);
        let mut there = false;
        for addr in announced.into_iter().chain(last.filter(|a| Some(*a) != announced)) {
            there = there || answers(&asked.id, addr).await;
        }
        if there {
            let after = start.elapsed().as_secs();
            let back = s.wake_others.change(|st| {
                // Une demande plus récente a la sienne.
                let last = st.last.as_mut().filter(|l| l.id == asked.id && l.at == asked.at && l.back_after.is_none())?;
                last.back_after = Some(after);
                Some(st.computers.iter().find(|c| c.id == asked.id)?.name.clone())
            });
            if let Ok(Some(name)) = back {
                s.activity.event("info", Msg::new("events.wakeBack").with("computer", name));
            }
            return;
        }
        tokio::time::sleep(LOOK_EVERY).await;
        let newer = s.wake_others.stored.lock().unwrap().last.as_ref().is_none_or(|l| (&l.id, l.at) != (&asked.id, asked.at));
        if newer {
            return;
        }
    }
}

async fn answers(id: &str, addr: SocketAddrV4) -> bool {
    let Some(fingerprint) = hex::decode(id).ok().and_then(|b| b.try_into().ok()) else { return false };
    let connector = crate::kyber_proxy::make_connector(fingerprint);
    matches!(tokio::time::timeout(LOOK_EVERY, crate::kyber_proxy::connect(&addr.to_string(), connector)).await, Ok(Ok(_)))
}

/// Trois fois chaque paquet, en diffusion sur le réseau de la carte visée et
/// depuis l'adresse de cet ordinateur sur ce réseau : il ne sort pas ailleurs.
fn send(s: &AppState, shots: &[(Network, [u8; 6])]) -> usize {
    let mut sent = 0;
    for round in 0..3 {
        if round > 0 && !cfg!(test) {
            std::thread::sleep(Duration::from_millis(100));
        }
        for (network, mac) in shots {
            for to in [network.broadcast(), Ipv4Addr::BROADCAST] {
                sent += shoot(s, network.ipv4, to, *mac);
            }
        }
    }
    sent
}

#[cfg(not(test))]
fn shoot(_: &AppState, from: Ipv4Addr, to: Ipv4Addr, mac: [u8; 6]) -> usize {
    let packet = pass::magic_packet(mac);
    let Ok(socket) = std::net::UdpSocket::bind((from, 0)) else { return 0 };
    let _ = socket.set_broadcast(true);
    pass::PORTS.iter().filter(|port| socket.send_to(&packet, (to, **port)).is_ok()).count()
}

#[cfg(test)]
fn shoot(s: &AppState, from: Ipv4Addr, to: Ipv4Addr, mac: [u8; 6]) -> usize {
    s.wake_others.sent.lock().unwrap().push(Sent { from, to, mac });
    1
}

// --- Les réglages (`computer_api`, docs/droits.md) ----------------------------------------------

/// `waking` de `GET /api/computer` ; `null` : cette Station ne peut rien de
/// tout cela.
pub fn view(s: &AppState) -> Value {
    let Some(id) = own_id(s) else { return Value::Null };
    let settings = s.settings.lock().unwrap().wake.clone();
    let stored = s.wake_others.stored.lock().unwrap().clone();
    let failures = s.wake_others.failures.lock().unwrap();
    let computers: Vec<Value> = stored
        .computers
        .iter()
        .map(|c| {
            let offers = c.offers.as_ref().filter(|_| settings.by.as_ref().is_none_or(|by| *by == c.id));
            let code = match (&settings.by, offers, failures.get(&c.id)) {
                // « Réveillé par » : un autre.
                (Some(by), ..) if *by != c.id => Some("other_chosen"),
                (_, Some(o), _) => o.code.as_deref(),
                (_, None, Some(f)) => Some(f.code.as_str()),
                (_, None, None) => Some("not_seen"),
            };
            json!({
                "id": c.id,
                "name": c.name,
                // « {n} peut être réveillé d'ici ».
                "allowed": c.allowed,
                // Il a dit à cette Station comment le réveiller.
                "from_here": c.target.is_some(),
                // Et dans l'autre sens : il peut réveiller cet ordinateur ; sinon, pourquoi.
                "wakes_this": offers.is_some_and(|o| o.can),
                "code": code,
            })
        })
        .collect();
    let last = stored.last.as_ref().and_then(|l| {
        let name = &stored.computers.iter().find(|c| c.id == l.id)?.name;
        Some(json!({ "id": l.id, "name": name, "by": l.by, "at": l.at, "back_after": l.back_after }))
    });
    // « Oublier » : une personne peut les reprendre.
    let forgotten: Vec<Value> = stored.forgotten.iter().map(|(id, name)| json!({ "id": id, "name": name })).collect();
    json!({ "id": id, "others": settings.others, "by": settings.by, "computers": computers, "forgotten": forgotten, "last": last })
}

fn unknown() -> Refusal {
    Refusal::new(StatusCode::NOT_FOUND, "unknown_computer", Msg::new("wake.unknown"))
}

/// « Peut réveiller vos autres ordinateurs ».
pub fn set_others(s: &AppState, on: bool) -> Result<(), Refusal> {
    s.update_settings(|st| st.wake.others = on).map_err(crate::api::ApiError::from)?;
    // Les autres l'apprennent.
    s.wake_others.again.notify_one();
    Ok(())
}

/// « Réveillé par… » ; `None` : Auto. Les autres Stations oublient ce que cet
/// ordinateur leur avait dit. `since` : le nombre de changements quand ce choix
/// a été fait ; s'il y en a eu un depuis, celui-là reste.
pub fn set_by(s: &AppState, by: Option<&str>, since: Option<u64>) -> Result<(), Refusal> {
    let by = match by {
        Some(id) => Some(pass::station_id(id).filter(|id| s.wake_others.computer(id).is_some()).ok_or_else(unknown)?),
        None => None,
    };
    let mut late = false;
    s.update_settings(|st| {
        late = st.wake.by != by && since.is_some_and(|n| n != st.wake.changes);
        if !late {
            st.wake.choose(by);
        }
    })
    .map_err(crate::api::ApiError::from)?;
    if late {
        return Err(Refusal::new(StatusCode::CONFLICT, "changed", Msg::new("wake.byChanged")));
    }
    s.wake_others.again.notify_one();
    Ok(())
}

/// Présente un autre ordinateur à cette Station, ou change ce qu'elle peut
/// pour lui. Son nom et ses cartes viendront de lui ; `name` ne sert que
/// d'ici là. Rend vrai s'il est nouveau. Oublié, il ne revient que si une
/// personne le demande (`allowed`), pas parce qu'une app le présente encore.
pub fn introduce(s: &AppState, me: &Caller, id: &str, name: Option<&str>, allowed: Option<bool>) -> Result<bool, Refusal> {
    let id = pass::station_id(id).filter(|id| own_id(s).is_some_and(|own| own != *id)).ok_or_else(unknown)?;
    let name = name.map(clean_name).filter(|n| !n.is_empty());
    let full = || Refusal::new(StatusCode::CONFLICT, "full", Msg::new("wake.full").with("max", MAX_COMPUTERS));
    let key = holder_key(s, &me.who);
    let new = s
        .wake_others
        .change(|st| {
            if let Some(c) = st.computers.iter_mut().find(|c| c.id == id) {
                c.allowed = allowed.unwrap_or(c.allowed);
                // Régler un ordinateur dans Admin n'est pas le présenter.
                if !matches!(me.who, Who::Admin) {
                    c.by.insert(key);
                }
                return Some(false);
            }
            if st.forgotten.contains_key(&id) && allowed != Some(true) {
                return Some(false);
            }
            if st.computers.len() >= MAX_COMPUTERS {
                return None;
            }
            let name = st.forgotten.remove(&id).or(name).unwrap_or_else(|| id[..8].to_string());
            st.computers.push(Computer { name, id, allowed: allowed.unwrap_or(true), target: None, told: None, told_n: 0, holds: None, offers: None, by: BTreeSet::from([key]), seen: now_secs(), addr: None });
            Some(true)
        })
        .map_err(crate::api::ApiError::from)?
        .ok_or_else(full)?;
    s.wake_others.again.notify_one();
    Ok(new)
}

/// « Oublier » un ordinateur, et lui demander d'oublier celui-ci. Il ne
/// revient pas tout seul.
pub async fn forget(s: &AppState, id: &str) -> Result<(), Refusal> {
    let c = pass::station_id(id).and_then(|id| s.wake_others.computer(&id)).ok_or_else(unknown)?;
    let (_, networks) = s.wake_others.place(false).await;
    s.wake_others
        .change(|st| {
            while st.forgotten.len() >= MAX_REMEMBERED {
                st.forgotten.pop_first();
            }
            st.forgotten.insert(c.id.clone(), c.name.clone());
        })
        .map_err(crate::api::ApiError::from)?;
    remove(s, &c.id, &networks).await.map_err(crate::api::ApiError::from)?;
    Ok(())
}

/// Un ordinateur que cette Station ne connaît plus ; elle le lui dit, si elle
/// le joint.
async fn remove(s: &AppState, id: &str, networks: &[Network]) -> Result<()> {
    if let Some(addr) = address_of(s, id, networks)
        && let Ok(mut what) = statement(s, id, false).await
        && let Err(e) = say(s, id, addr, &mut what).await
    {
        tracing::debug!("réveil : {addr} pas prévenu : {e:#}");
    }
    s.wake_others.change(|st| {
        st.computers.retain(|c| c.id != id);
        st.last = st.last.take().filter(|l| l.id != id);
        // Le numéro reste, pour une présentation à venir.
        while st.heard.len() > MAX_REMEMBERED {
            let known: BTreeSet<&String> = st.computers.iter().map(|c| &c.id).collect();
            let Some(old) = st.heard.iter().filter(|(id, _)| !known.contains(id)).min_by_key(|(_, n)| **n).map(|(id, _)| id.clone()) else { break };
            st.heard.remove(&old);
        }
    })?;
    s.wake_others.failures.lock().unwrap().remove(id);
    if s.settings.lock().unwrap().wake.by.as_deref() == Some(id) {
        s.update_settings(|st| st.wake.choose(None))?;
    }
    Ok(())
}

/// Ce que cet ordinateur dirait à `to`, scellé ; et un passage (essais).
#[cfg(test)]
pub mod testing {
    use super::*;

    pub async fn sealed(s: &AppState, to: &AppState, allow: bool) -> String {
        let mut what = statement(s, &own_id(to).unwrap(), allow).await.unwrap();
        serde_json::to_string(&super::sealed(s, &mut what).await.unwrap()).unwrap()
    }

    /// Pas revu depuis ce nombre de jours.
    pub fn last_seen(s: &AppState, id: &str, days: u64) {
        s.wake_others.change(|st| st.computers.iter_mut().filter(|c| c.id == id).for_each(|c| c.seen -= days * DAY)).unwrap();
    }

    /// `other` s'annonce de nouveau à cette adresse.
    pub fn back(s: &AppState, other: &AppState, addr: SocketAddrV4) {
        s.wake_others.announced(&own_id(other).unwrap(), addr);
    }

    /// Plus aucune annonce sur le réseau.
    pub fn unannounced(s: &AppState) {
        s.wake_others.seen.lock().unwrap().clear();
    }

    pub async fn round(s: &AppState, others: &[(&AppState, SocketAddrV4)]) {
        for (o, addr) in others {
            s.wake_others.seen.lock().unwrap().insert(own_id(o).unwrap(), *addr);
        }
        super::round(s).await;
    }
}
