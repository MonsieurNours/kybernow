//! Ce que chaque appareil a le droit de faire sur cette Station
//! (docs/droits.md). Trois rôles, décidés et vérifiés ici, jamais par l'app ni
//! par le relais :
//!
//! - **par invitation** : sa session, jusqu'à l'échéance de l'invitation ;
//! - **appareil ajouté** : se connecter ;
//! - **appareil de confiance** : changer les réglages du quotidien,
//!   redémarrer et mettre à jour la Station, prêter l'ordinateur.
//!
//! Un quatrième état ne vient que de la migration, **comme avant**
//! (`legacy`) : un appareil ajouté avant les rôles garde ce qu'il pouvait
//! faire (redémarrer, mettre à jour, prêter), et rien de plus, jusqu'à ce que
//! l'administrateur réponde à l'avis d'Admin.
//!
//! Le rôle est lié au **compte Kyber** qui s'authentifie, jamais à
//! l'identifiant que l'appareil annonce : celui-ci se choisit librement
//! (`device.id` de `prepare`, d'un appairage, d'une invitation). Il est aussi
//! lié au mot de passe de ce compte (`proof`) : un compte supprimé puis recréé
//! sous le même nom, par exemple par une version plus ancienne après un retour
//! arrière, n'hérite pas du rôle.
//!
//! Tout ce qui n'est pas connu est un appareil ajouté : un compte absent du
//! registre, un rôle écrit par une version plus récente, un registre
//! illisible.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use axum::http::{HeaderMap, StatusCode, header};
use kybernow_tunnel::StreamKind;
use kybernow_tunnel::access::{Right, Use};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::AppState;
use crate::activity::Device;
use crate::api::Refusal;
use crate::cut::{self, Why};
use crate::display::now_secs;
use crate::i18n::Msg;
use crate::invites::Invite;
use crate::relay::Via;
use crate::service::ServiceState;

/// Le registre, dans le dossier de données (réservé à SYSTEM et aux Administrateurs).
pub const FILE: &str = "device-rights.json";

/// Un appareil retiré est refusé par Kyber pendant ce temps après la coupure
/// de sa session ; renouvelé tant que Kyber n'a pas relu ses comptes.
pub(crate) const BAN_SECONDS: u64 = 130;
const BAN_AGAIN: Duration = Duration::from_secs(60);

/// Un accès d'invitation jamais utilisé garde sa place ce temps : la réponse
/// est peut-être encore en route, ou l'appareil sur le point de s'en servir.
const UNUSED_KEPT: u64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "&'static str", from = "String")]
pub enum Role {
    /// Ajouté par une invitation.
    Invited,
    /// Il se connecte.
    Added,
    /// Ajouté avant les rôles, pas encore décidé : comme avant.
    Legacy,
    Trusted,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Invited => "invited",
            Role::Added => "added",
            Role::Legacy => "legacy",
            Role::Trusted => "trusted",
        }
    }
}

impl From<Role> for &'static str {
    fn from(r: Role) -> Self {
        r.as_str()
    }
}

impl From<String> for Role {
    /// Un rôle inconnu (version plus récente) n'ouvre rien.
    fn from(s: String) -> Self {
        match s.as_str() {
            "invited" => Role::Invited,
            "legacy" => Role::Legacy,
            "trusted" => Role::Trusted,
            _ => Role::Added,
        }
    }
}

/// Ce qu'un rôle permet, en plus de se connecter.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct May {
    /// Lire et changer les réglages du quotidien (`/api/computer/*`).
    pub settings: bool,
    /// Redémarrer et mettre à jour la Station.
    pub station: bool,
    /// Faire l'hôte du prêt : code, demandes, reprendre.
    pub lend: bool,
}

impl May {
    pub fn of(role: Role) -> May {
        match role {
            Role::Invited | Role::Added => May::default(),
            Role::Legacy => May { settings: false, station: true, lend: true },
            Role::Trusted => May { settings: true, station: true, lend: true },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub role: Role,
    /// Nom de l'appareil à son ajout (vide pour un compte tapé à la main).
    #[serde(default)]
    pub name: String,
    /// L'appareil pour qui ce compte a été créé (appairage, invitation).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    pub since: u64,
    /// Qui a décidé : `admin`, `installer`, `pairing`, `invite`, `migration`, `device`.
    #[serde(default)]
    pub by: String,
    /// Lie le rôle au mot de passe du compte (voir le module) ; pour un compte
    /// KyberNow, à la clé que l'appareil avait prouvée quand Admin a décidé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    proof: Option<String>,
    /// Accès donné par une invitation, dont l'appareil ne s'est encore jamais
    /// servi : sa réponse s'est peut-être perdue en route.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    unused: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Stored {
    /// La migration est faite (ou la Station est neuve).
    #[serde(default)]
    ready: bool,
    /// Reconstruit après un registre abîmé : au plus bas, jamais « comme avant ».
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    lowest: bool,
    /// Le registre d'avant était abîmé (date) : Admin le dit jusqu'à ce qu'on y réponde.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    damaged: Option<u64>,
    /// Station neuve : le premier appareil ajouté depuis l'installateur ou
    /// Admin sera de confiance.
    #[serde(default)]
    first_device: bool,
    /// Compte Kyber → rôle.
    #[serde(default)]
    accounts: BTreeMap<String, Entry>,
    /// Compte KyberNow sur un appareil (`accounts::Entry::id`) → décision d'Admin.
    #[serde(default)]
    kybernow: BTreeMap<String, Entry>,
}

pub struct Rights {
    path: PathBuf,
    /// Le registre existe mais n'a pas pu être lu : personne n'est de
    /// confiance, et rien n'est écrit par-dessus tant qu'il ne se lit pas.
    unread: AtomicBool,
    stored: Mutex<Stored>,
    /// Comptes retirés que Kyber peut encore connaître : dernière coupure ;
    /// `None` : à refaire au prochain passage.
    cuts: Mutex<HashMap<String, Option<Instant>>>,
}

/// Pourquoi une décision n'est pas prise.
enum NotDone {
    Refused(Refusal),
    NotWritten(anyhow::Error),
}

impl From<NotDone> for Refusal {
    fn from(e: NotDone) -> Self {
        match e {
            NotDone::Refused(r) => r,
            NotDone::NotWritten(e) => crate::api::ApiError::from(e).into(),
        }
    }
}

/// D'où vient l'ajout d'un appareil par un code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairedFrom {
    Admin,
    /// L'installateur (jeton lisible par un administrateur seulement).
    Installer,
    /// L'icône : jamais de confiance par là, il faut Admin.
    Tray,
}

/// Lie un rôle au mot de passe du compte, sans garder son empreinte.
fn proof(account: &str, login_hash: &str) -> String {
    let mut h = Sha256::new();
    h.update(b"kn-rights/1");
    h.update(account.as_bytes());
    h.update([0]);
    h.update(login_hash.as_bytes());
    hex::encode(&h.finalize()[..16])
}

/// `place` est-elle celle de l'appareil `id` dans une invitation : la sienne,
/// ou une prise à part (`id#…`) ?
pub fn same_device(place: &str, id: &str) -> bool {
    place.strip_prefix(id).is_some_and(|rest| rest.is_empty() || rest.starts_with('#'))
}

fn opaque(kind: &str, value: &str) -> String {
    let mut h = Sha256::new();
    h.update(b"kn-subject/1");
    h.update(kind.as_bytes());
    h.update([0]);
    h.update(value.as_bytes());
    format!("{kind}-{}", kybernow_tunnel::id::base32_lower(&h.finalize()[..10]))
}

/// Identifiant montré aux appareils à la place du compte.
pub fn account_id(account: &str) -> String {
    opaque("k", account)
}

/// Identifiant montré aux appareils à la place de celui d'un autre appareil.
pub fn device_ref(device_id: &str) -> String {
    opaque("d", device_id)
}

fn kybernow_id(entry: &str) -> String {
    format!("a-{entry}")
}

impl Rights {
    pub fn load(data_dir: &Path) -> Rights {
        let path = data_dir.join(FILE);
        let (stored, unread) = match read(&path) {
            Ok(stored) => (stored, false),
            Err(e) => {
                tracing::error!("{} illisible ({e}) : aucun appareil n'est de confiance tant qu'il ne se lit pas", path.display());
                (Stored { ready: true, ..Stored::default() }, true)
            }
        };
        Rights { path, unread: AtomicBool::new(unread), stored: Mutex::new(stored), cuts: Mutex::new(HashMap::new()) }
    }

    /// Le registre ; relu d'abord s'il n'a pas pu l'être jusqu'ici.
    fn stored(&self) -> MutexGuard<'_, Stored> {
        let mut stored = self.stored.lock().unwrap();
        if self.unread.load(Ordering::SeqCst)
            && let Ok(read) = read(&self.path)
        {
            tracing::info!("{} se lit de nouveau", self.path.display());
            *stored = read;
            self.unread.store(false, Ordering::SeqCst);
        }
        stored
    }

    /// Station neuve (`kyber-admin init`) : le compte de l'installation peut
    /// se connecter, et le premier appareil ajouté sera de confiance.
    pub fn write_fresh(data_dir: &Path, account: &str, login_hash: Option<&str>) -> Result<()> {
        let entry = Entry {
            role: Role::Added,
            name: String::new(),
            device: None,
            since: now_secs(),
            by: "installer".into(),
            proof: login_hash.map(|h| proof(account, h)),
            unused: false,
        };
        let stored = Stored { ready: true, lowest: false, damaged: None, first_device: true, accounts: BTreeMap::from([(account.to_string(), entry)]), kybernow: BTreeMap::new() };
        write(&data_dir.join(FILE), &stored)
    }

    /// Change le registre puis l'écrit. Écriture impossible : un retrait vaut
    /// quand même tout de suite (`keep`), un droit donné, non.
    fn change<T>(&self, keep: bool, f: impl FnOnce(&mut Stored) -> T) -> Result<T> {
        self.decide(keep, |st| Ok(f(st))).map_err(|e| match e {
            NotDone::Refused(r) => anyhow::anyhow!(r.error),
            NotDone::NotWritten(e) => e,
        })
    }

    /// Comme [`Self::change`], quand la décision se vérifie sur le registre
    /// lui-même : `f` le voit sous son verrou, et son refus ne change rien.
    fn decide<T>(&self, keep: bool, f: impl FnOnce(&mut Stored) -> Result<T, Refusal>) -> Result<T, NotDone> {
        let mut stored = self.stored();
        if self.unread.load(Ordering::SeqCst) {
            return Err(NotDone::NotWritten(anyhow::anyhow!(Msg::new("rights.unread"))));
        }
        let mut next = stored.clone();
        let out = f(&mut next).map_err(NotDone::Refused)?;
        let written = write(&self.path, &next);
        if written.is_ok() || keep {
            *stored = next;
        }
        written.map(|()| out).map_err(NotDone::NotWritten)
    }

    /// Note un compte créé pour un appareil, avec son rôle.
    pub fn put(&self, s: &AppState, account: &str, role: Role, name: &str, device: Option<&str>, by: &str) -> Result<()> {
        let entry = Entry {
            role,
            name: name.to_string(),
            device: device.map(str::to_owned),
            since: now_secs(),
            by: by.into(),
            proof: s.kyber.login_hash(account).map(|h| proof(account, &h)),
            unused: role == Role::Invited,
        };
        self.change(false, |st| st.accounts.insert(account.to_string(), entry)).map(|_| ())
    }

    /// Ce compte vient de servir.
    pub fn note_used(&self, account: &str) {
        if self.stored().accounts.get(account).is_some_and(|e| e.unused)
            && let Err(e) = self.change(true, |st| {
                if let Some(e) = st.accounts.get_mut(account) {
                    e.unused = false;
                }
            })
        {
            tracing::warn!("droits : premier usage de {account} pas écrit : {e:#}");
        }
    }

    /// Parmi `devices`, ceux d'une invitation, les places dont l'accès n'a
    /// jamais servi, et depuis combien de secondes il est donné.
    fn unused_places(&self, devices: &[String]) -> Vec<(String, u64)> {
        let stored = self.stored();
        let now = now_secs();
        devices
            .iter()
            .filter_map(|d| {
                let accounts: Vec<&Entry> = stored.accounts.values().filter(|e| e.device.as_deref() == Some(d.as_str())).collect();
                let given = accounts.iter().map(|e| e.since).max()?;
                accounts.iter().all(|e| e.role == Role::Invited && e.unused).then(|| (d.clone(), now.saturating_sub(given)))
            })
            .collect()
    }

    /// Une place à reprendre, donnée depuis plus d'une minute sans avoir servi :
    /// celle de l'appareil `id` (`id`, ou `id#…` s'il était entré à part), ou,
    /// sans `id`, de n'importe lequel.
    pub fn unused_place(&self, devices: &[String], id: Option<&str>) -> Option<String> {
        self.unused_places(devices).into_iter().find(|(d, age)| *age >= UNUSED_KEPT && id.is_none_or(|id| same_device(d, id))).map(|(d, _)| d)
    }

    /// L'appareil `id` a déjà une place donnée à l'instant, pas encore servie :
    /// les secondes à attendre avant d'en demander une autre.
    pub fn place_just_given(&self, devices: &[String], id: &str) -> Option<u64> {
        self.unused_places(devices).into_iter().filter(|(d, _)| same_device(d, id)).find_map(|(_, age)| UNUSED_KEPT.checked_sub(age).filter(|left| *left > 0))
    }

    /// Le compte n'existe plus : son rôle non plus.
    pub fn forget(&self, account: &str) {
        if self.stored().accounts.contains_key(account)
            && let Err(e) = self.change(true, |st| st.accounts.remove(account))
        {
            tracing::warn!("droits : {account} oublié, mais pas sur le disque : {e:#}");
        }
    }

    /// Nouveau mot de passe donné par Admin : le compte garde son rôle.
    pub fn password_changed(&self, s: &AppState, account: &str, had: Role) -> Result<()> {
        let Some(hash) = s.kyber.login_hash(account) else { return Ok(()) };
        self.change(false, |st| {
            if let Some(e) = st.accounts.get_mut(account) {
                e.role = had;
                e.proof = Some(proof(account, &hash));
            }
        })
    }

    /// Le rôle d'un compte Kyber, tel qu'il est maintenant.
    pub fn role(&self, s: &AppState, account: &str) -> Role {
        let hash = s.kyber.login_hash(account);
        self.stored().role(account, hash.as_deref())
    }

    /// Le rôle d'un compte KyberNow sur un appareil, d'après son droit
    /// Administrer (le jeton du relais), la décision d'Admin, et la clé que
    /// l'appareil vient de prouver. Le relais seul n'ouvre jamais les réglages.
    pub fn kybernow_role(&self, entry: &str, admin: bool, key: Option<&str>) -> Role {
        self.stored().kybernow_role(entry, admin, key)
    }

    pub fn kybernow_trusted(&self, entry: &str) -> bool {
        self.stored().kybernow.get(entry).is_some_and(|e| e.role == Role::Trusted)
    }

    /// L'appareil pour qui ce compte a été créé.
    pub fn device_of(&self, account: &str) -> Option<String> {
        self.stored().accounts.get(account)?.device.clone()
    }

    /// Les comptes créés pour cet appareil.
    pub fn accounts_of(&self, device_id: &str) -> Vec<String> {
        self.stored().accounts.iter().filter(|(_, e)| e.device.as_deref() == Some(device_id)).map(|(a, _)| a.clone()).collect()
    }

    /// Les accès donnés jusqu'ici l'ont été `seconds` plus tôt.
    #[cfg(test)]
    pub fn age(&self, seconds: u64) {
        self.stored().accounts.values_mut().for_each(|e| e.since -= seconds);
    }

    /// Ce compte est-il tenu à l'écart de Kyber en ce moment ?
    #[cfg(test)]
    pub fn held(&self, account: &str) -> bool {
        self.cuts.lock().unwrap().contains_key(account)
    }

    pub fn name_of(&self, account: &str) -> Option<String> {
        self.stored().accounts.get(account).map(|e| e.name.clone()).filter(|n| !n.is_empty())
    }

    /// Le rôle d'un appareil qui vient d'être accepté. Le premier d'une
    /// Station neuve est de confiance, accepté par l'installateur ou Admin.
    pub fn role_for_new(&self, from: PairedFrom) -> Role {
        let mut stored = self.stored();
        // Compté une fois, qui que ce soit qui l'accepte.
        let first = std::mem::take(&mut stored.first_device);
        if first && from != PairedFrom::Tray { Role::Trusted } else { Role::Added }
    }

    /// Détachée de son compte : les décisions prises pour ses appareils partent.
    pub fn clear_kybernow(&self) {
        if !self.stored().kybernow.is_empty()
            && let Err(e) = self.change(true, |st| st.kybernow.clear())
        {
            tracing::warn!("droits : appareils du compte oubliés, mais pas sur le disque : {e:#}");
        }
    }

    /// Un appareil d'un compte bloqué dans Admin n'est plus de confiance,
    /// même débloqué ensuite.
    pub fn kybernow_blocked(&self, entry: &str) {
        let trusted = self.stored().kybernow.get(entry).is_some_and(|e| e.role == Role::Trusted);
        if trusted
            && let Err(e) = self.change(true, |st| {
                if let Some(e) = st.kybernow.get_mut(entry) {
                    e.role = Role::Added;
                }
            })
        {
            tracing::warn!("droits : {entry} n'est plus de confiance, mais pas sur le disque : {e:#}");
        }
    }

    /// Ce qu'Admin doit dire du registre : `damaged`, `unread`, ou rien.
    pub fn notice(&self) -> Option<&'static str> {
        let damaged = self.stored().damaged.is_some();
        if self.unread.load(Ordering::SeqCst) {
            Some("unread")
        } else {
            damaged.then_some("damaged")
        }
    }

    /// Des appareils ajoutés avant les rôles attendent une décision.
    pub fn review(&self) -> usize {
        self.stored().accounts.values().filter(|e| e.role == Role::Legacy).count()
    }
}

impl Stored {
    /// `hash` : l'empreinte actuelle du mot de passe du compte.
    fn role(&self, account: &str, hash: Option<&str>) -> Role {
        let Some(e) = self.accounts.get(account) else { return Role::Added };
        match e.role {
            Role::Invited => Role::Invited,
            role if hash.is_some_and(|h| e.proof.as_deref() == Some(proof(account, h).as_str())) => role,
            _ => Role::Added,
        }
    }

    fn kybernow_role(&self, entry: &str, admin: bool, key: Option<&str>) -> Role {
        match (admin, self.kybernow.get(entry)) {
            (false, _) => Role::Added,
            // Le droit Administrer vaut ce qu'il valait : redémarrer, mettre à jour, prêter.
            (true, None) => Role::Legacy,
            // De confiance : l'appareil qui l'était quand Admin l'a décidé, pas un autre sous son nom.
            (true, Some(e)) if e.role == Role::Trusted && (key.is_none() || e.proof.as_deref() != key) => Role::Legacy,
            (true, Some(e)) => e.role,
        }
    }
}

/// Lit le registre. Absent : à migrer. Abîmé : mis de côté, et remplacé tout
/// de suite par un registre au plus bas, pour que rien ne revienne au
/// démarrage suivant. `Err` : il est là, mais ne se lit pas pour l'instant.
fn read(path: &Path) -> std::io::Result<Stored> {
    let lowest = || Stored { ready: true, lowest: true, damaged: Some(now_secs()), ..Stored::default() };
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // Un registre abîmé a été mis de côté sans pouvoir être remplacé.
            return Ok(if set_aside(path) { lowest() } else { Stored::default() });
        }
        Err(e) => return Err(e),
    };
    match serde_json::from_slice(&bytes) {
        Ok(stored) => Ok(stored),
        Err(e) => {
            // Pas de copie reprise, à la différence des autres fichiers : elle
            // pourrait rendre un droit retiré depuis.
            let aside = path.with_file_name(format!("{FILE}.invalide-{}", now_secs()));
            let _ = std::fs::rename(path, &aside);
            tracing::error!("{} abîmé ({e}) : mis de côté, plus aucun appareil n'est de confiance", path.display());
            if let Err(e) = write(path, &lowest()) {
                tracing::error!("droits : registre pas réécrit : {e:#}");
            }
            Ok(lowest())
        }
    }
}

fn set_aside(path: &Path) -> bool {
    let start = format!("{FILE}.invalide-");
    path.parent().and_then(|d| std::fs::read_dir(d).ok()).is_some_and(|d| d.flatten().any(|e| e.file_name().to_string_lossy().starts_with(&start)))
}

fn write(path: &Path, stored: &Stored) -> Result<()> {
    crate::durable::write(path, serde_json::to_vec_pretty(stored)?).with_context(|| format!("remplacement de {}", path.display()))
}

// --- Migration ---------------------------------------------------------------------

/// Les rôles des comptes d'une Station d'avant : ceux ajoutés par une
/// invitation le restent, les autres gardent ce qu'ils pouvaient faire. Un
/// compte qu'on ne sait rattacher à aucun appareil, alors qu'une invitation a
/// un appareil dont on ne retrouve pas le compte, est peut-être le sien : il
/// se connecte, rien de plus.
fn roles_from_before(accounts: &[(String, String)], install: Option<&str>, devices: &[Device], invites: &[Invite]) -> BTreeMap<String, Entry> {
    let invited: Vec<&String> = invites.iter().flat_map(|i| &i.devices).collect();
    let own = |id: &str| devices.iter().find(|d| d.id == id && d.own_account);
    let lost = invited.iter().any(|id| own(id).is_none());
    accounts
        .iter()
        .map(|(account, hash)| {
            let device = devices.iter().find(|d| d.own_account && &d.user == account);
            let known = device.is_some() || devices.iter().any(|d| &d.user == account) || install == Some(account.as_str());
            let role = match device {
                Some(d) if invited.contains(&&d.id) => Role::Invited,
                _ if !known && lost => Role::Added,
                _ => Role::Legacy,
            };
            let entry = Entry {
                role,
                name: device.map(|d| d.name.clone()).unwrap_or_default(),
                device: device.map(|d| d.id.clone()),
                since: now_secs(),
                by: "migration".into(),
                proof: Some(proof(account, hash)),
                unused: false,
            };
            (account.clone(), entry)
        })
        .collect()
}

/// Au démarrage : la première fois, donne leur rôle aux comptes d'avant ;
/// ensuite, oublie ceux qui n'existent plus. Configuration de Kyber illisible :
/// rien n'est décidé, nouvel essai au prochain démarrage.
pub fn at_start(s: &AppState) {
    let Ok(accounts) = s.kyber.login_hashes() else {
        tracing::warn!("droits : comptes de Kyber illisibles, rôles inchangés");
        return;
    };
    let (ready, lowest) = {
        let st = s.rights.stored();
        (st.ready, st.lowest)
    };
    if s.rights.unread.load(Ordering::SeqCst) {
        return;
    }
    let result = if ready && !lowest {
        let gone = s.rights.stored().accounts.keys().any(|a| !accounts.iter().any(|(u, _)| u == a));
        if !gone || accounts.is_empty() {
            return;
        }
        s.rights.change(true, |st| st.accounts.retain(|a, _| accounts.iter().any(|(u, _)| u == a)))
    } else {
        let install = s.settings.lock().unwrap().install_account.clone();
        let mut roles = roles_from_before(&accounts, install.as_deref(), &s.activity.devices(), &s.invites.all());
        if lowest {
            // Après un registre abîmé : à qui est chaque compte, sans rien rendre.
            for e in roles.values_mut().filter(|e| e.role == Role::Legacy) {
                e.role = Role::Added;
            }
        }
        let waiting = roles.values().filter(|e| e.role == Role::Legacy).count();
        tracing::info!("droits : {} compte(s) d'avant les rôles, {waiting} à décider dans Admin", roles.len());
        s.rights.change(true, |st| {
            st.ready = true;
            st.lowest = false;
            // Ce qui a été décidé depuis tient.
            for (account, entry) in roles {
                st.accounts.entry(account).or_insert(entry);
            }
        })
    };
    if let Err(e) = result {
        tracing::error!("droits : registre pas écrit : {e:#}");
    }
}

// --- Qui appelle -------------------------------------------------------------------

#[derive(Debug, Clone)]
pub enum Who {
    /// Admin lui-même (sa session).
    Admin,
    /// Un compte Kyber : celui d'un appareil, ou un compte tapé à la main.
    Kyber(String),
    /// Un compte KyberNow sur un appareil.
    KyberNow { entry: String, label: String, admin: bool, key: Option<String> },
}

#[derive(Debug, Clone)]
pub struct Caller {
    pub who: Who,
    pub role: Role,
    pub may: May,
}

impl Caller {
    /// Son nom, pour le fil des événements.
    pub fn name(&self, s: &AppState) -> String {
        match &self.who {
            Who::Admin => "Admin".into(),
            Who::Kyber(account) => s.rights.name_of(account).unwrap_or_else(|| account.clone()),
            Who::KyberNow { label, .. } => label.clone(),
        }
    }

    /// Identifiant de cet appelant dans [`subjects`].
    pub(crate) fn id(&self) -> Option<String> {
        match &self.who {
            Who::Admin => None,
            Who::Kyber(account) => Some(account_id(account)),
            Who::KyberNow { entry, .. } => Some(kybernow_id(entry)),
        }
    }

    /// Le refus d'une route que son rôle n'ouvre pas.
    pub fn refusal(&self) -> Refusal {
        let (code, key) = match (&self.who, self.role) {
            (Who::KyberNow { admin: false, .. }, _) => ("no_right", "rights.noRight"),
            (_, Role::Invited) => ("not_trusted", "rights.invited"),
            _ => ("not_trusted", "rights.notTrusted"),
        };
        Refusal::new(StatusCode::FORBIDDEN, code, Msg::new(key))
    }
}

/// Qui appelle, avec son rôle : la session d'Admin, un compte Kyber (`Basic`)
/// ou un compte KyberNow (son jeton, tous droits confondus).
pub fn caller(s: &AppState, headers: &HeaderMap) -> Result<Caller, Refusal> {
    if let Some(found) = crate::accounts::authorize(s, headers, None, Use::Reusable, false) {
        let grant = found.map_err(|d| Refusal::new(d.status(), d.code(), d.msg()))?;
        return Ok(kybernow_caller(s, &grant));
    }
    let admin = !headers.contains_key(header::AUTHORIZATION) && crate::auth::session_token(headers).is_some_and(|t| s.auth.session_valid(&t));
    if admin {
        return Ok(Caller { who: Who::Admin, role: Role::Trusted, may: May::of(Role::Trusted) });
    }
    let account = crate::api::stream_user(s, headers).map_err(|e| {
        let code = if e.0 == StatusCode::TOO_MANY_REQUESTS { "locked" } else { "unauthorized" };
        Refusal::from(e).code(code)
    })?;
    Ok(kyber_caller(s, account))
}

pub fn kyber_caller(s: &AppState, account: String) -> Caller {
    let role = s.rights.role(s, &account);
    Caller { who: Who::Kyber(account), role, may: May::of(role) }
}

pub fn kybernow_caller(s: &AppState, grant: &crate::accounts::Grant) -> Caller {
    let admin = grant.claims.rights.has(Right::Admin);
    let role = s.rights.kybernow_role(&grant.entry, admin, grant.key.as_deref());
    Caller { who: Who::KyberNow { entry: grant.entry.clone(), label: grant.label(), admin, key: grant.key.clone() }, role, may: May::of(role) }
}

/// Le droit de régler l'ordinateur, tel qu'il est maintenant : relu juste
/// avant de changer quoi que ce soit, une requête pouvant durer.
pub fn still_open(s: &AppState, me: &Caller) -> Result<(), Refusal> {
    let now = match &me.who {
        Who::Admin => return Ok(()),
        Who::Kyber(account) => s.rights.role(s, account),
        Who::KyberNow { entry, admin, key, .. } => s.rights.kybernow_role(entry, *admin, key.as_deref()),
    };
    if !May::of(now).settings {
        return Err(Caller { role: now, ..me.clone() }.refusal());
    }
    not_lent(s)
}

/// Pendant un prêt, l'ami joue dans la session de l'hôte : rien ne change
/// depuis un appareil. Admin, lui, reste ouvert.
pub fn not_lent(s: &AppState) -> Result<(), Refusal> {
    match s.lend.borrower() {
        Some(name) => Err(Refusal::new(StatusCode::CONFLICT, "lent", Msg::new("rights.lent").with("name", name))),
        None => Ok(()),
    }
}

/// Que faire quand Kyber ne dit pas qui est connecté.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doubt {
    /// Faire entrer quelqu'un : non.
    Refuse,
    /// Redémarrer ou réparer la Station, justement quand Kyber ne répond plus.
    Allow,
}

/// Les routes de l'ordinateur (icône) qui font entrer quelqu'un ou touchent à
/// la Station valent pour la personne qui est devant. Tout ce qui tient le
/// clavier à distance en ce moment doit en avoir le droit lui-même ; sinon,
/// ces actions se font dans Admin. C'est Kyber qui dit qui est connecté, pas
/// ce que les appareils annoncent à Admin.
pub async fn at_the_desk(s: &AppState, doubt: Doubt) -> Result<(), Msg> {
    if s.lend.loan().is_some() {
        return Err(Msg::new("api.localDuringLoan"));
    }
    let refuse = |name: String| Err(Msg::new("rights.localDuringSession").with("name", name));
    if let Some(guest) = s.share.guests().into_iter().find(|g| g.role != crate::share::Role::Spectator) {
        return refuse(guest.name);
    }
    let There::Sessions(sessions) = who_is_there(s).await else {
        // Kyber arrêté : personne n'est connecté.
        let st = s.clone();
        let state = tokio::task::spawn_blocking(move || st.service.state().ok()).await.ok().flatten();
        let stopped = matches!(state, Some(ServiceState::Stopped | ServiceState::NotInstalled));
        return if stopped || doubt == Doubt::Allow { Ok(()) } else { Err(Msg::new("rights.localUnknown")) };
    };
    for Session { user, role, active } in &sessions {
        // Un invité de partage : seulement s'il regarde.
        let ok = match role {
            // Une connexion abandonnée avant l'image : personne n'y tient rien.
            Value::Null => !active || may_at_the_desk(s, user),
            role => role == "spectator",
        };
        if !ok {
            return refuse(s.rights.name_of(user).unwrap_or_else(|| Msg::new("rights.someone").text()));
        }
    }
    Ok(())
}

/// Qui est connecté à Kyber en ce moment : le compte, et le rôle d'un invité
/// de partage. `None` : Kyber ne le dit pas.
pub async fn kyber_sessions(s: &AppState) -> Option<Vec<(String, Value)>> {
    match who_is_there(s).await {
        There::Sessions(list) => Some(list.into_iter().map(|x| (x.user, x.role)).collect()),
        There::Nobody | There::Unknown => None,
    }
}

/// Ce que Kyber dit de ses sessions.
pub enum There {
    Sessions(Vec<Session>),
    /// Rien n'écoute sur son port : il ne sert personne.
    Nobody,
    Unknown,
}

pub struct Session {
    pub user: String,
    role: Value,
    /// L'image ou les commandes passent. Une connexion jamais allée jusque-là
    /// (app partie entre-temps) reste dans la liste de Kyber sans servir à personne.
    pub active: bool,
}

pub async fn who_is_there(s: &AppState) -> There {
    match crate::kyber_proxy::kyber_call(s, axum::http::Method::GET, "/kybernow/sessions", None).await {
        Ok((status, v)) => match v["sessions"].as_array().filter(|_| status.is_success()) {
            Some(list) => {
                let session = |x: &Value| Session {
                    user: x["user"].as_str().unwrap_or_default().to_string(),
                    role: x["role"].clone(),
                    // Un Kyber qui ne le dirait pas : dans le doute, elle sert.
                    active: x["streaming"] != false || x["inputs"] != false,
                };
                There::Sessions(list.iter().map(session).collect())
            }
            None => There::Unknown,
        },
        Err(e) if e.downcast_ref::<std::io::Error>().is_some_and(|e| e.kind() == std::io::ErrorKind::ConnectionRefused) => There::Nobody,
        Err(_) => There::Unknown,
    }
}

fn may_at_the_desk(s: &AppState, user: &str) -> bool {
    if user == crate::api::WEB_USER {
        // La page d'Admin, ouverte avec sa session.
        return true;
    }
    if user.starts_with(crate::passage::KYBER_USER) {
        // Une session passée d'un appareil à l'autre : les droits de celui qui l'a.
        let Some(live) = s.activity.live().filter(|l| l.kyber_name == user) else { return false };
        return match live.entry.as_deref().and_then(|id| s.accounts.entry(id)) {
            Some(e) => May::of(s.rights.kybernow_role(&e.id, e.rights.has(Right::Admin), e.key.as_deref())).station,
            None => live.user != user && may_at_the_desk(s, &live.user),
        };
    }
    if user.starts_with(crate::accounts::KYBER_USER) {
        // Kyber connaît le compte, pas l'appareil : il faut qu'ils aient tous ce droit. Un navigateur ne
        // compte pas : il n'ouvre jamais l'écran sous ce nom ([`crate::screen`]).
        let entries: Vec<_> = s.accounts.entries_of_kyber_user(user).into_iter().filter(|e| e.device != crate::accounts::WEB_DEVICE).collect();
        return !entries.is_empty() && entries.iter().all(|e| May::of(s.rights.kybernow_role(&e.id, e.rights.has(Right::Admin), e.key.as_deref())).station);
    }
    // L'ami d'un prêt (`kn-lend-…`), un inconnu : un simple appareil ajouté.
    May::of(s.rights.role(s, user)).station
}

/// L'identifiant sous lequel Admin range cet appareil. Un compte créé pour un
/// appareil est toujours celui-là, quoi qu'il annonce ; un identifiant déjà
/// pris par un autre compte ne se partage pas.
pub fn device_key(s: &AppState, user: &str, claimed: &str) -> String {
    if let Some(own) = s.rights.device_of(user) {
        // Deux appareils s'en servent (accès partagés entre les siens) : un
        // passage de l'un à l'autre les a distingués, par leurs clés.
        return s.passage.apart(user, claimed).unwrap_or(own);
    }
    let apart = format!("{claimed}#{}", account_id(user));
    // La session en cours garde le sien jusqu'au bout.
    if let Some(live) = s.activity.live().filter(|l| l.user == user && (l.device_id == claimed || l.device_id == apart)) {
        return live.device_id;
    }
    let taken = !s.rights.accounts_of(claimed).is_empty() || s.activity.devices().iter().any(|d| d.id == claimed && d.user != user);
    if taken { apart } else { claimed.to_string() }
}

/// La session en cours est-elle celle de cet appareil ([`device_key`]) ?
pub fn is_live(s: &AppState, live: &crate::activity::Live, user: &str, claimed: Option<&str>) -> bool {
    let key = claimed.map(|id| device_key(s, user, id));
    crate::activity::Activity::is_live(live, user, key.as_deref())
}

/// `access` de `GET /api/stream/info` et de `GET /api/computer` : ce que
/// l'appareil peut faire maintenant, par ce chemin (docs/droits.md). Tout ce
/// qui manque vaut non.
pub fn access(s: &AppState, headers: &HeaderMap, via: Option<&Via>) -> Value {
    match caller(s, headers) {
        Ok(c) => access_of(s, &c, via),
        Err(_) => Value::Null,
    }
}

pub fn access_of(s: &AppState, c: &Caller, via: Option<&Via>) -> Value {
    // Redémarrer et mettre à jour par le relais : un compte KyberNow seulement (relay.rs).
    let station = c.may.station && (via.is_none() || !matches!(c.who, Who::Kyber(_)));
    // Les réglages passent par le tunnel des apps, jamais par une page du relais.
    let settings = c.may.settings && (matches!(c.who, Who::Admin) || via.is_none_or(|v| v.kind == StreamKind::AdminTls));
    let mut v = json!({
        "role": c.role,
        "settings": settings,
        "restart": station,
        "update": station,
        "lend": c.may.lend,
        "trust": settings && via.is_none(),
        // Réglages lisibles, mais pas modifiables pour l'instant.
        "locked": (settings && s.lend.loan().is_some()).then_some("lent"),
    });
    if c.role == Role::Invited
        && let Who::Kyber(account) = &c.who
        && let Some(until) = invited_until(s, account)
    {
        v["until"] = json!(until);
    }
    v
}

fn invited_until(s: &AppState, account: &str) -> Option<u64> {
    let device = s.rights.stored().accounts.get(account)?.device.clone()?;
    s.invites.of_device(&device).map(|i| i.expires)
}

// --- Les appareils et leur rôle, pour Admin et pour un appareil de confiance ----------

struct Subject {
    id: String,
    target: Target,
    json: Value,
}

enum Target {
    Account(String),
    KyberNow(String),
}

fn subjects(s: &AppState) -> Vec<Subject> {
    let devices = s.activity.devices();
    let install = s.settings.lock().unwrap().install_account.clone();
    let mut list: Vec<Subject> = Vec::new();
    for (account, _) in s.kyber.login_hashes().unwrap_or_default() {
        let entry = s.rights.stored().accounts.get(&account).cloned();
        let role = s.rights.role(s, &account);
        let own = entry.as_ref().and_then(|e| e.device.clone());
        let users: Vec<&Device> = devices.iter().filter(|d| d.user == account).collect();
        let kind = match (&own, role) {
            (_, Role::Invited) => "invited",
            (Some(_), _) => "device",
            (None, _) if install.as_deref() == Some(account.as_str()) => "install",
            _ => "account",
        };
        let device = own.as_deref().and_then(|id| devices.iter().find(|d| d.id == id));
        // Le nom accepté à l'ajout, pas celui que l'appareil annonce depuis :
        // on ne donne pas un droit à qui a pris le nom d'un autre.
        let name = entry.as_ref().map(|e| e.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| account.clone());
        list.push(Subject {
            id: account_id(&account),
            json: json!({
                "id": account_id(&account),
                "kind": kind,
                "name": name,
                "device_kind": device.map(|d| d.kind.clone()),
                "account": account,
                "role": role,
                // Le même compte sert à plusieurs appareils : le rôle vaut pour tous.
                "devices": users.iter().map(|d| d.name.clone()).collect::<Vec<_>>(),
                "changeable": role != Role::Invited,
                "can_trust": role != Role::Invited,
                "until": (role == Role::Invited).then(|| invited_until(s, &account)).flatten(),
            }),
            target: Target::Account(account),
        });
    }
    for e in s.accounts.entries() {
        if s.accounts.is_blocked(&e.account, &e.device) {
            continue;
        }
        let admin = e.rights.has(Right::Admin);
        // La clé à juger : une nouvelle, sous le nom d'un appareil de confiance, d'abord.
        let key = e.new_key.as_deref().or(e.key.as_deref());
        let role = s.rights.kybernow_role(&e.id, admin, key);
        let name = if e.device_name.is_empty() { e.name.clone() } else { format!("{} · {}", e.name, e.device_name) };
        list.push(Subject {
            id: kybernow_id(&e.id),
            json: json!({
                "id": kybernow_id(&e.id),
                "kind": "kybernow",
                "name": name,
                "account": e.email.clone().unwrap_or_else(|| e.name.clone()),
                "role": role,
                "devices": [e.device_name],
                "admin": admin,
                // À comparer avec « Code de cet appareil » dans l'app ; `key`
                // revient avec la décision, qui vaut pour elle seule.
                "code": key.and_then(kybernow_tunnel::device::code_of),
                "key": key,
                // De confiance sous une autre clé : app réinstallée, ou autre appareil.
                "key_changed": e.new_key.is_some(),
                "changeable": admin,
                // Sans clé (app d'avant), rien ne lierait le droit à cet appareil.
                "can_trust": admin && key.is_some(),
            }),
            target: Target::KyberNow(e.id),
        });
    }
    list
}

/// Pour Admin (`GET /api/rights`) : chaque appareil ou compte, son rôle, et
/// combien attendent une décision après la mise à jour.
pub fn view(s: &AppState) -> Value {
    json!({ "review": s.rights.review(), "notice": s.rights.notice(), "subjects": subjects(s).into_iter().map(|x| x.json).collect::<Vec<_>>() })
}

/// Pour un appareil de confiance : le nom et le rôle des autres, sans leur compte.
pub fn device_view(s: &AppState, me: &Caller) -> Value {
    let me = me.id();
    let list: Vec<Value> = subjects(s)
        .into_iter()
        .map(|x| {
            let mine = me.as_deref() == Some(x.id.as_str());
            let role = &x.json["role"];
            json!({
                "id": x.json["id"], "kind": x.json["kind"], "name": x.json["name"], "device_kind": x.json["device_kind"], "role": role, "you": mine,
                "can_trust": x.json["kind"] == "device" && x.json["can_trust"] == true && *role != json!(Role::Trusted),
                "can_leave": mine && *role == json!(Role::Trusted),
            })
        })
        .collect();
    json!({ "devices": list })
}

fn unknown() -> Refusal {
    Refusal::new(StatusCode::NOT_FOUND, "unknown_device", Msg::new("rights.unknown"))
}

/// Change le rôle d'un appareil. `by` : `None` pour Admin ; un appareil de
/// confiance peut en ajouter un autre, ou renoncer à son propre droit, pas
/// retirer celui d'un autre ni ouvrir un compte partagé ou l'appareil d'un
/// compte KyberNow, dont Admin compare le code. `shown` : la clé dont Admin a
/// montré ce code ; si l'appareil en prouve une autre entre-temps, rien ne change.
pub fn set_role(s: &AppState, id: &str, role: Role, by: Option<&Caller>, shown: Option<&str>) -> Result<(), Refusal> {
    let bad = |key: &str| Refusal::new(StatusCode::BAD_REQUEST, "bad_request", Msg::new(key));
    if !matches!(role, Role::Added | Role::Trusted) {
        return Err(bad("rights.badRole"));
    }
    let subject = subjects(s).into_iter().find(|x| x.id == id).ok_or_else(unknown)?;
    // Retirer se peut toujours, sauf à un appareil d'invitation (il part avec elle).
    let possible = if role == Role::Trusted { &subject.json["can_trust"] } else { &json!(subject.json["kind"] != "invited") };
    if possible != true {
        let key = match (&subject.json["kind"], &subject.json["admin"]) {
            (kind, _) if kind == "invited" => "rights.invitedFixed",
            (_, admin) if admin == true => "rights.noKeyFixed",
            _ => "rights.noRightFixed",
        };
        return Err(Refusal::new(StatusCode::CONFLICT, "fixed", Msg::new(key)));
    }
    if let Some(caller) = by {
        let mine = caller.id().as_deref() == Some(id);
        let allowed = if role == Role::Trusted { subject.json["kind"] == "device" } else { mine };
        if !allowed {
            return Err(Refusal::new(StatusCode::FORBIDDEN, "admin_only", Msg::new("rights.adminOnly")));
        }
    }
    if subject.json["role"] == json!(role) && matches!(subject.target, Target::Account(_)) {
        return Ok(());
    }
    let by_name = if by.is_some() { "device" } else { "admin" };
    let name = subject.json["name"].as_str().unwrap_or_default().to_string();
    let withdrawn = role == Role::Added;
    let hash = match &subject.target {
        Target::Account(a) => s.kyber.login_hash(a),
        Target::KyberNow(_) => None,
    };
    let caller_hash = match by.map(|c| &c.who) {
        Some(Who::Kyber(account)) => s.kyber.login_hash(account),
        _ => None,
    };
    // Tout se vérifie de nouveau sous le verrou du registre : un droit retiré
    // pendant cette requête ne sert plus, à soi-même non plus.
    s.rights.decide(withdrawn, |st| {
        if let Some(caller) = by {
            let now = match &caller.who {
                Who::Admin => Role::Trusted,
                Who::Kyber(account) => st.role(account, caller_hash.as_deref()),
                Who::KyberNow { entry, admin, key, .. } => st.kybernow_role(entry, *admin, key.as_deref()),
            };
            if now != Role::Trusted {
                return Err(Caller { role: now, ..caller.clone() }.refusal());
            }
            not_lent(s)?;
        }
        match &subject.target {
            Target::Account(account) => {
                let Some(hash) = &hash else { return Err(unknown()) };
                match st.accounts.get(account) {
                    Some(e) if e.role == Role::Invited => return Err(Refusal::new(StatusCode::CONFLICT, "fixed", Msg::new("rights.invitedFixed"))),
                    // Retiré, ou refait sous le même nom, entre-temps.
                    e if by.is_some() && role == Role::Trusted && !e.is_some_and(|e| e.device.is_some()) => return Err(unknown()),
                    _ => {}
                }
                let e = st.accounts.entry(account.clone()).or_insert_with(|| Entry { role, name: String::new(), device: None, since: 0, by: String::new(), proof: None, unused: false });
                e.role = role;
                e.since = now_secs();
                e.by = by_name.into();
                e.proof = Some(proof(account, hash));
            }
            Target::KyberNow(entry) => {
                let key = if role == Role::Trusted {
                    // Celle qu'Admin a montrée, si c'est toujours celle de l'appareil.
                    let now = s.accounts.entry(entry).and_then(|e| e.new_key.or(e.key));
                    if now.is_none() || now.as_deref() != shown {
                        return Err(Refusal::new(StatusCode::CONFLICT, "key_changed", Msg::new("rights.keyChanged")));
                    }
                    now
                } else {
                    None
                };
                let e = Entry { role, name: name.clone(), device: None, since: now_secs(), by: by_name.into(), proof: key, unused: false };
                st.kybernow.insert(entry.clone(), e);
            }
        }
        Ok(())
    })?;
    if let (Target::KyberNow(entry), Role::Trusted, Some(key)) = (&subject.target, role, shown) {
        s.accounts.adopt_key(entry, key);
    }
    if withdrawn {
        let who = match &subject.target {
            Target::Account(a) => cut::Who::Account(a.clone()),
            Target::KyberNow(entry) => cut::Who::Entry(entry.clone()),
        };
        cut::soon(s, who, Why::RightLost);
    }
    tracing::info!("droits : {name} devient {}", role.as_str());
    let who = by.map(|c| c.name(s));
    let msg = match (role, who) {
        (Role::Trusted, None) => Msg::new("events.trustGiven").with("name", name),
        (Role::Trusted, Some(by)) => Msg::new("events.trustGivenBy").with("name", name).with("by", by),
        // D'avant les rôles : il n'a jamais été de confiance.
        _ if subject.json["role"] == json!(Role::Legacy) => Msg::new("events.connectOnly").with("name", name),
        _ => Msg::new("events.trustRemoved").with("name", name),
    };
    s.activity.event("info", msg);
    Ok(())
}

/// Réponse à l'avis d'après la mise à jour : ceux de `trusted` deviennent de
/// confiance, les autres appareils qui attendaient, de simples appareils ajoutés.
pub fn answer_review(s: &AppState, trusted: &[String]) -> Result<(), Refusal> {
    let waiting: Vec<String> = subjects(s).into_iter().filter(|x| matches!(x.target, Target::Account(_)) && x.json["role"] == json!(Role::Legacy)).map(|x| x.id).collect();
    if let Some(id) = trusted.iter().find(|id| !waiting.contains(id)) {
        tracing::warn!("droits : réponse à l'avis refusée, {id} n'attend pas de décision");
        return Err(unknown());
    }
    for id in &waiting {
        set_role(s, id, if trusted.contains(id) { Role::Trusted } else { Role::Added }, None, None)?;
    }
    if s.rights.notice() == Some("damaged") {
        s.rights.change(true, |st| st.damaged = None).map_err(|e| Refusal::from(crate::api::ApiError::from(e)))?;
    }
    // Un compte d'avant qui n'existe plus n'attend plus rien.
    if s.rights.review() > 0 {
        let _ = s.rights.change(true, |st| {
            for e in st.accounts.values_mut().filter(|e| e.role == Role::Legacy) {
                e.role = Role::Added;
            }
        });
    }
    Ok(())
}

// --- Retrait immédiat ----------------------------------------------------------------

/// Coupe tout de suite les sessions de ce compte dans Kyber, qui le refuse le
/// temps que son dernier jeton expire. Rend vrai si Kyber l'a fait.
pub async fn cut_in_kyber(s: &AppState, user: &str, ban_seconds: u64) -> bool {
    let body = json!({ "user": user, "ban_seconds": ban_seconds });
    match crate::kyber_proxy::kyber_call(s, axum::http::Method::POST, "/kybernow/close", Some(body)).await {
        Ok((status, v)) if status.is_success() => {
            let closed = v["closed"].as_u64().unwrap_or(0);
            if closed > 0 {
                tracing::info!("droits : {closed} session(s) de {user} coupée(s)");
            }
            true
        }
        Ok((status, _)) => {
            tracing::warn!("droits : Kyber n'a pas coupé {user} ({status})");
            false
        }
        Err(e) => {
            tracing::debug!("droits : {user} non coupé de Kyber : {e:#}");
            false
        }
    }
}

/// Kyber n'a pas répondu : ce compte supprimé reste à couper ([`hold_cuts`]).
pub(crate) fn hold(s: &AppState, user: &str, done: bool) {
    s.rights.cuts.lock().unwrap().insert(user.to_string(), done.then(Instant::now));
}

/// Ce qu'Admin lui-même tient ouvert pour ce compte.
pub(crate) async fn end_here(s: &AppState, user: &str) {
    s.relay.revoke_consoles_of(|holder| holder == user);
    s.relay.revoke_account(user, None);
    if let Some(live) = s.activity.live().filter(|l| l.user == user) {
        if s.share.hosted_by(&live.device_id) {
            crate::share_api::close_share(s).await;
        }
        s.activity.request_end();
    }
}

/// Toutes les 5 s (`api::supervise_access`) : les comptes supprimés que Kyber
/// n'a pas encore oubliés restent refusés.
pub async fn hold_cuts(s: &AppState) {
    // Pas pendant que Kyber redémarre : celui qui revient connaît ses comptes,
    // et l'un d'eux peut porter le nom d'un compte retiré.
    let _one = s.kyber_restart.lock().await;
    let waiting = s.pending_access.refused();
    let due: Vec<String> = {
        let mut cuts = s.rights.cuts.lock().unwrap();
        cuts.retain(|user, _| waiting.contains(user));
        // Retirés avant un redémarrage d'Admin : tenus à l'écart comme les autres.
        for user in &waiting {
            cuts.entry(user.clone()).or_insert(None);
        }
        cuts.iter().filter(|(_, at)| at.is_none_or(|at| at.elapsed() >= BAN_AGAIN)).map(|(user, _)| user.clone()).collect()
    };
    for user in due {
        end_here(s, &user).await;
        let done = cut_in_kyber(s, &user, BAN_SECONDS).await;
        hold(s, &user, done);
    }
}

/// Supprime un compte Kyber et tout ce qu'il ouvrait : rôle, session en
/// cours, jetons. Noté avant tout, pour que le retrait tienne même si Admin
/// s'arrête ici.
pub async fn drop_account(s: &AppState, account: &str, device: &str) -> Result<()> {
    s.pending_access.add(account, device, false, s.service.run_id());
    if let Err(e) = s.kyber.delete_user(account) {
        s.pending_access.forget(account);
        return Err(e);
    }
    // Kyber relancé entre les deux a encore lu ce compte.
    s.pending_access.add(account, device, false, s.service.run_id());
    s.rights.forget(account);
    cut::access(s, &cut::Who::Account(account.to_string()), Why::Removed).await;
    Ok(())
}
