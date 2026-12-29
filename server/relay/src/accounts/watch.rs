//! Un droit retiré vaut tout de suite pour la connexion directe
//! (docs/connexion-directe.md) : elle ne passe plus par le relais, qui prévient
//! donc la Station (`access_check`) dès que ce qu'il a délivré ne serait plus
//! le même. La Station la referme, et n'en rouvre une qu'avec un jeton neuf.
//!
//! En mémoire seulement, et seulement les jetons encore valables.

use std::collections::HashMap;
use std::sync::Mutex;

use kybernow_tunnel::access::Rights;
use kybernow_tunnel::msg::Msg;

use super::Accounts;

struct Given {
    account: i64,
    /// L'identifiant que la Station connaît.
    public: String,
    rights: Rights,
    until: i64,
}

/// Les accès délivrés, par (appareil, Station).
#[derive(Default)]
pub struct Watch(Mutex<HashMap<(i64, String), Given>>);

impl Accounts {
    pub(super) fn watch_access(&self, device: i64, station: &str, account: i64, rights: &Rights, until: i64) {
        let given = Given { account, public: self.public_account_id(account), rights: rights.clone(), until };
        self.watch.0.lock().unwrap_or_else(|e| e.into_inner()).insert((device, station.to_string()), given);
    }

    /// Toutes les deux secondes : ces accès valent-ils encore ? Rien à lire
    /// quand personne n'est en session.
    pub fn check_accesses(&self) {
        let now = self.now();
        let given: Vec<((i64, String), i64, Rights)> = {
            let mut w = self.watch.0.lock().unwrap_or_else(|e| e.into_inner());
            w.retain(|_, g| g.until > now);
            w.iter().map(|(k, g)| (k.clone(), g.account, g.rights.clone())).collect()
        };
        for ((device, station), account, rights) in given {
            if self.still_given(device, &station, account).as_ref() == Some(&rights) {
                continue;
            }
            let gone = self.watch.0.lock().unwrap_or_else(|e| e.into_inner()).remove(&(device, station.clone()));
            if let Some(g) = gone {
                self.stations.send(&station, Msg::AccessCheck { account: Some(g.public), at: now });
            }
        }
    }

    fn still_given(&self, device: i64, station: &str, account: i64) -> Option<Rights> {
        let (who, row) = {
            let db = self.db();
            if !db.devices_of(account).ok()?.iter().any(|d| d.id == device) {
                return None;
            }
            (db.account(account).ok()??, db.station(station).ok()??)
        };
        if who.suspended() { None } else { self.rights_on(&who, &row) }
    }
}
