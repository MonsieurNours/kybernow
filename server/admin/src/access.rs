//! Accès en attente : comptes d'appareils (appairage par code) écrits dans la
//! configuration de Kyber, mais que Kyber en marche ne connaît pas encore.
//!
//! Kyber ne lit ses comptes qu'à son démarrage. Quand un appareil reçoit (ou
//! perd) son accès pendant la session d'un autre, la console ne peut pas
//! redémarrer Kyber tout de suite sans couper cette session : le compte est
//! noté ici, et Kyber redémarre dès qu'il redevient libre (voir
//! `api::supervise_access`).

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::i18n::Msg;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Compte Kyber de l'appareil.
    pub account: String,
    /// Nom de l'appareil.
    pub device: String,
    /// Vrai : accès donné ; faux : accès retiré.
    pub grant: bool,
    /// Le Kyber qui tournait alors (`ServiceControl::run_id`) : un autre, lancé
    /// depuis, a lu ce compte en démarrant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kyber: Option<String>,
    /// Accès donné à un compte recréé sous le nom d'un compte retiré : Kyber
    /// connaît encore l'ancien mot de passe, et refuse ce nom jusqu'à ce qu'il
    /// ait relu ses comptes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub held: bool,
}

/// Gardés sur le disque : un redémarrage d'Admin seul n'apprend rien à Kyber.
/// Une entrée ne part qu'une fois Kyber redémarré ([`PendingAccess::applied`]).
pub const FILE: &str = "pending-access.json";
/// Posé à côté quand la liste a été perdue.
const LOST: &str = "pending-access.perdu";

/// Kyber en marche mais muet : qui il sert ne se sait pas. On attend ce temps
/// avant de le redémarrer quand même.
const SILENT_FOR: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct PendingAccess {
    entries: Mutex<Vec<Entry>>,
    /// La liste était illisible, sans copie : on ne sait plus qui attendait.
    /// Kyber relit tous ses comptes dès qu'il est libre.
    lost: AtomicBool,
    /// Depuis quand Kyber ne dit pas qui il sert.
    silent: Mutex<Option<Instant>>,
    /// Absent dans les essais de ce module.
    path: Option<PathBuf>,
}

impl PendingAccess {
    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join(FILE);
        let (entries, how) = crate::store::load_with(&path, |b| serde_json::from_slice(b).map_err(|e| e.to_string()));
        let lost = how == crate::store::Loaded::Default || path.with_file_name(LOST).exists();
        if lost {
            // Gardé jusqu'au redémarrage de Kyber, même si Admin s'arrête avant.
            let _ = crate::durable::write(&path.with_file_name(LOST), b"");
        }
        PendingAccess { entries: Mutex::new(entries.unwrap_or_default()), lost: AtomicBool::new(lost), path: Some(path), ..Default::default() }
    }

    /// La liste a été perdue, et Kyber n'a pas relu ses comptes depuis.
    pub fn is_lost(&self) -> bool {
        self.lost.load(Ordering::SeqCst)
    }

    /// Quelque chose attend que Kyber relise ses comptes.
    pub fn waiting(&self) -> bool {
        self.is_lost() || !self.is_empty()
    }

    /// Kyber vient de relire tous ses comptes.
    pub fn read_again(&self, taken: &[Entry]) {
        if self.lost.swap(false, Ordering::SeqCst)
            && let Some(path) = &self.path
        {
            let _ = std::fs::remove_file(path.with_file_name(LOST));
        }
        self.applied(taken);
    }

    /// Kyber répond, ou non, à qui demande ses sessions. Rend vrai tant que
    /// son silence est trop récent pour en conclure qu'il ne sert personne.
    pub fn silent(&self, silent: bool) -> bool {
        let mut since = self.silent.lock().unwrap();
        if !silent {
            *since = None;
            return false;
        }
        since.get_or_insert_with(Instant::now).elapsed() < SILENT_FOR
    }

    #[cfg(test)]
    pub fn silent_since(&self, at: Instant) {
        *self.silent.lock().unwrap() = Some(at);
    }

    fn change(&self, f: impl FnOnce(&mut Vec<Entry>)) {
        let mut entries = self.entries.lock().unwrap();
        let before = entries.clone();
        f(&mut entries);
        if *entries == before {
            return;
        }
        if let Some(path) = &self.path
            && let Err(e) = serde_json::to_vec_pretty(&*entries).map_err(anyhow::Error::from).and_then(|b| Ok(crate::durable::write(path, b)?))
        {
            tracing::error!("accès en attente pas écrits dans {} : {e:#}", path.display());
        }
    }

    /// Note un accès donné ou retiré (remplace ce qui attendait pour ce compte).
    /// `kyber` : celui qui tourne ([`crate::service::ServiceControl::run_id`]).
    pub fn add(&self, account: &str, device: &str, grant: bool, kyber: Option<String>) {
        self.change(|entries| {
            let held = grant && entries.iter().any(|e| e.account == account && (!e.grant || e.held));
            entries.retain(|e| e.account != account);
            entries.push(Entry { account: account.into(), device: device.into(), grant, kyber, held });
        });
    }

    /// Ce compte attend-il, dans un sens ou dans l'autre ?
    pub fn has(&self, account: &str) -> bool {
        self.entries.lock().unwrap().iter().any(|e| e.account == account)
    }

    /// Les comptes que Kyber doit refuser d'ici là.
    pub fn refused(&self) -> Vec<String> {
        self.entries.lock().unwrap().iter().filter(|e| !e.grant || e.held).map(|e| e.account.clone()).collect()
    }

    /// Un autre Kyber que celui d'alors tourne (redémarrage de l'ordinateur,
    /// service relancé) : il connaît déjà ce qui avait été noté avant lui.
    pub fn seen_by(&self, kyber: Option<&str>) {
        let Some(now) = kyber else { return };
        self.change(|entries| entries.retain(|e| e.kyber.as_deref().is_none_or(|then| then == now)));
    }

    /// Oublie un compte (supprimé avant que Kyber l'ait jamais connu).
    pub fn forget(&self, account: &str) {
        self.change(|entries| entries.retain(|e| e.account != account));
    }

    pub fn is_empty(&self) -> bool {
        self.entries.lock().unwrap().is_empty()
    }

    /// Ce compte a-t-il reçu un accès que Kyber en marche ne connaît pas encore ?
    pub fn waits_for(&self, account: &str) -> bool {
        self.entries.lock().unwrap().iter().any(|e| e.grant && e.account == account)
    }

    pub fn snapshot(&self) -> Vec<Entry> {
        self.entries.lock().unwrap().clone()
    }

    /// Kyber a redémarré : il connaît tout ce qui attendait au moment de
    /// `taken` (ce qui est arrivé depuis attend encore).
    pub fn applied(&self, taken: &[Entry]) {
        self.change(|entries| entries.retain(|e| !taken.contains(e)));
    }

    /// « donner l'accès à Apple TV et retirer l'accès de iPad », écrit à
    /// l'affichage dans la langue de qui lit.
    pub fn reason(entries: &[Entry]) -> Msg {
        let names = |grant: bool| entries.iter().filter(|e| e.grant == grant).map(|e| e.device.clone()).collect::<Vec<_>>();
        let part = |key: &str, names: Vec<String>| (!names.is_empty()).then(|| Msg::new(key).with("names", json!({ "list": names })));
        match (part("access.grant", names(true)), part("access.revoke", names(false))) {
            (Some(grant), Some(revoke)) => Msg::new("access.both").with_msg("grant", grant).with_msg("revoke", revoke),
            (Some(one), None) | (None, Some(one)) => one,
            (None, None) => Msg::new("access.apply"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;

    #[test]
    fn grant_waits_until_applied() {
        let p = PendingAccess::default();
        p.add("apple-tv", "Apple TV", true, None);
        assert!(p.waits_for("apple-tv"));
        assert!(!p.waits_for("autre"));
        let taken = p.snapshot();
        p.add("ipad", "iPad", true, None);
        p.applied(&taken);
        assert!(!p.waits_for("apple-tv"));
        // Arrivé pendant le redémarrage : attend le suivant.
        assert!(p.waits_for("ipad"));
    }

    #[test]
    fn revoke_replaces_grant_and_does_not_wait() {
        let p = PendingAccess::default();
        p.add("apple-tv", "Apple TV", true, None);
        p.add("apple-tv", "Apple TV", false, None);
        assert_eq!(p.snapshot().len(), 1);
        assert!(!p.waits_for("apple-tv"));
        assert!(!p.is_empty());
        p.forget("apple-tv");
        assert!(p.is_empty());
    }

    /// Recréé sous le même nom : il attend son accès, l'ancien reste refusé.
    #[test]
    fn a_name_given_again_stays_refused_until_read() {
        let p = PendingAccess::default();
        p.add("lea", "lea", true, None);
        assert!(p.refused().is_empty());
        p.add("lea", "lea", false, None);
        p.add("lea", "lea", true, None);
        assert!(p.waits_for("lea"));
        assert_eq!(p.refused(), ["lea"]);
        p.applied(&p.snapshot());
        assert!(p.refused().is_empty());
    }

    /// Un Kyber lancé depuis (ordinateur redémarré) a déjà tout lu.
    #[test]
    fn another_kyber_has_already_read_them() {
        let p = PendingAccess::default();
        p.add("ipad", "iPad", false, Some("1".into()));
        p.add("tv", "TV", true, None);
        p.seen_by(None);
        p.seen_by(Some("1"));
        assert_eq!(p.snapshot().len(), 2);
        p.seen_by(Some("2"));
        assert!(p.waits_for("tv"), "noté sans savoir quel Kyber tournait : attend encore");
        assert_eq!(p.snapshot().len(), 1);
    }

    /// Kyber muet : on attend, mais pas sans fin.
    #[test]
    fn silence_does_not_last_for_ever() {
        let p = PendingAccess::default();
        assert!(p.silent(true));
        p.silent_since(Instant::now() - SILENT_FOR);
        assert!(!p.silent(true));
        assert!(!p.silent(false));
        assert!(p.silent(true), "repart de zéro");
    }

    #[test]
    fn reason_names_devices() {
        let e = |d: &str, grant| Entry { account: d.to_lowercase(), device: d.into(), grant, kyber: None, held: false };
        assert_eq!(PendingAccess::reason(&[e("Salon", true)]).to_string(), "donner l'accès à Salon");
        let both = PendingAccess::reason(&[e("Salon", true), e("Bureau", true), e("Chambre", true), e("iPad", false)]);
        assert_eq!(both.to_string(), "donner l'accès à Salon, Bureau et Chambre et retirer l'accès de iPad");
        assert_eq!(both.render(Lang::En), "give access to Salon, Bureau and Chambre and remove access from iPad");
        assert_eq!(PendingAccess::reason(&[]).to_string(), "appliquer les comptes");
    }
}
