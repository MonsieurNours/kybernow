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
            match self.still_given(device, &station, account) {
                Ok(now) if now.as_ref() != Some(&rights) => {}
                Ok(_) => continue,
                // Pas lue n'est pas retiré : on relit dans deux secondes.
                Err(e) => {
                    tracing::warn!("accès pas relus : {e:#}");
                    continue;
                }
            }
            let gone = self.watch.0.lock().unwrap_or_else(|e| e.into_inner()).remove(&(device, station.clone()));
            if let Some(g) = gone {
                self.stations.send(&station, Msg::AccessCheck { account: Some(g.public), at: now });
            }
        }
    }

    /// Les droits de cet appareil en ce moment (`None` : plus aucun), comme
    /// `/v1/access` les donnerait. Une erreur : la base ne répond pas.
    fn still_given(&self, device: i64, station: &str, account: i64) -> anyhow::Result<Option<Rights>> {
        let now = self.now();
        let db = self.db();
        let Some(device) = db.devices_of(account)?.into_iter().find(|d| d.id == device) else { return Ok(None) };
        let (Some(mut who), Some(row)) = (db.account(account)?, db.station(station)?) else { return Ok(None) };
        if who.suspended() {
            return Ok(None);
        }
        // Approuvé depuis une session ouverte par le SSO : vaut double authentification.
        who.sso_session = device.origin.sso;
        Ok(db.standing(&who, &row, now)?.map(|s| s.rights))
    }
}
