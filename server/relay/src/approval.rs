//! Appareils approuvés (docs/relais-prive-et-sso.md, 3) : un relais privé, où
//! chaque app et chaque Station attend l'accord du gestionnaire avant de passer
//! par lui. Les décisions sont dans une petite base SQLite à part
//! (`data/appareils.db`), lue à chaque arrivée : la ligne de commande
//! (`kybernow-relay appareils`) et la page `/gestion` y écrivent.

use std::path::Path;
use std::sync::Mutex;

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};

/// Au-delà, une nouvelle demande est refusée (on ne remplit pas la base de clés au hasard).
pub const MAX_PENDING: i64 = 200;

/// Ce que le gestionnaire a décidé pour un appareil.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Pending,
    Accepted,
    Denied,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Pending => "pending",
            Status::Accepted => "accepted",
            Status::Denied => "denied",
        }
    }

    fn parse(s: &str) -> Status {
        match s {
            "accepted" => Status::Accepted,
            "denied" => Status::Denied,
            _ => Status::Pending,
        }
    }
}

/// App ou Station.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    App,
    Station,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::App => "app",
            Kind::Station => "station",
        }
    }
}

/// Un appareil connu du relais.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub code: String,
    pub kind: String,
    pub name: String,
    pub version: String,
    pub ip: String,
    pub first_seen: i64,
    pub last_seen: i64,
    pub status: Status,
}

/// Une arrivée : qui, d'où.
pub struct Arrival<'a> {
    pub code: &'a str,
    pub kind: Kind,
    pub name: &'a str,
    pub version: &'a str,
    pub ip: &'a str,
}

pub struct Approvals {
    conn: Mutex<Connection>,
}

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS devices (
    code TEXT PRIMARY KEY,
    kind TEXT NOT NULL,
    name TEXT NOT NULL DEFAULT '',
    version TEXT NOT NULL DEFAULT '',
    ip TEXT NOT NULL DEFAULT '',
    first_seen INTEGER NOT NULL,
    last_seen INTEGER NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending',
    decided_at INTEGER
);";

impl Approvals {
    pub fn open(path: &Path) -> Result<Approvals> {
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).with_context(|| format!("dossier des appareils {}", dir.display()))?;
        }
        let conn = Connection::open(path).with_context(|| format!("base des appareils {}", path.display()))?;
        conn.busy_timeout(std::time::Duration::from_secs(2))?;
        crate::accounts::store::wal(&conn).with_context(|| format!("base des appareils {}", path.display()))?;
        conn.execute_batch(SCHEMA)?;
        Ok(Approvals { conn: Mutex::new(conn) })
    }

    pub fn memory() -> Approvals {
        let conn = Connection::open_in_memory().expect("base en mémoire");
        conn.execute_batch(SCHEMA).expect("schéma");
        Approvals { conn: Mutex::new(conn) }
    }

    fn conn(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Une arrivée : sa décision ; un appareil inconnu est noté en attente (`None` s'il y a déjà
    /// trop de demandes en attente : il n'est pas noté, et attend quand même).
    pub fn arrive(&self, a: &Arrival<'_>, now: i64) -> Result<(Status, bool)> {
        let conn = self.conn();
        let known: Option<String> = conn.query_row("SELECT status FROM devices WHERE code = ?1", [a.code], |r| r.get(0)).optional()?;
        match known {
            Some(status) => {
                conn.execute(
                    "UPDATE devices SET last_seen = ?2, ip = ?3, name = CASE WHEN ?4 = '' THEN name ELSE ?4 END, version = CASE WHEN ?5 = '' THEN version ELSE ?5 END WHERE code = ?1",
                    params![a.code, now, a.ip, a.name, a.version],
                )?;
                Ok((Status::parse(&status), false))
            }
            None => {
                let pending: i64 = conn.query_row("SELECT COUNT(*) FROM devices WHERE status = 'pending'", [], |r| r.get(0))?;
                if pending >= MAX_PENDING {
                    return Ok((Status::Pending, false));
                }
                conn.execute(
                    "INSERT INTO devices (code, kind, name, version, ip, first_seen, last_seen) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
                    params![a.code, a.kind.as_str(), a.name, a.version, a.ip, now],
                )?;
                Ok((Status::Pending, true))
            }
        }
    }

    pub fn status(&self, code: &str) -> Result<Option<Status>> {
        let s: Option<String> = self.conn().query_row("SELECT status FROM devices WHERE code = ?1", [code], |r| r.get(0)).optional()?;
        Ok(s.map(|s| Status::parse(&s)))
    }

    /// Accepter ou refuser ; faux si l'appareil n'est pas connu.
    pub fn decide(&self, code: &str, status: Status, now: i64) -> Result<bool> {
        Ok(self.conn().execute("UPDATE devices SET status = ?2, decided_at = ?3 WHERE code = ?1", params![code, status.as_str(), now])? == 1)
    }

    /// Oublier un appareil : il redemandera.
    pub fn remove(&self, code: &str) -> Result<bool> {
        Ok(self.conn().execute("DELETE FROM devices WHERE code = ?1", [code])? == 1)
    }

    /// Tous, les demandes en attente d'abord, puis les plus récents.
    pub fn list(&self) -> Result<Vec<Device>> {
        let conn = self.conn();
        let mut st = conn.prepare(
            "SELECT code, kind, name, version, ip, first_seen, last_seen, status FROM devices
             ORDER BY CASE status WHEN 'pending' THEN 0 WHEN 'accepted' THEN 1 ELSE 2 END, last_seen DESC",
        )?;
        let rows = st.query_map([], |r| {
            Ok(Device {
                code: r.get(0)?,
                kind: r.get(1)?,
                name: r.get(2)?,
                version: r.get(3)?,
                ip: r.get(4)?,
                first_seen: r.get(5)?,
                last_seen: r.get(6)?,
                status: Status::parse(&r.get::<_, String>(7)?),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrivees_et_decisions() {
        let a = Approvals::memory();
        let arrival = Arrival { code: "KQ7M-4XPA", kind: Kind::App, name: "PC de l'accueil", version: "0.11.11", ip: "192.0.2.1" };
        assert_eq!(a.arrive(&arrival, 10).unwrap(), (Status::Pending, true));
        assert_eq!(a.arrive(&Arrival { name: "", ip: "192.0.2.2", ..arrival }, 20).unwrap(), (Status::Pending, false));
        let d = &a.list().unwrap()[0];
        assert_eq!((d.name.as_str(), d.ip.as_str(), d.first_seen, d.last_seen), ("PC de l'accueil", "192.0.2.2", 10, 20), "le nom gardé");
        assert!(a.decide("KQ7M-4XPA", Status::Accepted, 30).unwrap());
        assert_eq!(a.status("KQ7M-4XPA").unwrap(), Some(Status::Accepted));
        assert!(!a.decide("ABCD-EFGH", Status::Accepted, 30).unwrap());
        assert!(a.remove("KQ7M-4XPA").unwrap());
        assert_eq!(a.status("KQ7M-4XPA").unwrap(), None);
        // Trop de demandes en attente : la suivante n'est pas notée.
        for n in 0..MAX_PENDING {
            let code = format!("C{n:07}");
            a.arrive(&Arrival { code: &code, kind: Kind::Station, name: "", version: "", ip: "" }, 1).unwrap();
        }
        assert_eq!(a.arrive(&Arrival { code: "ZZZZ-ZZZZ", ..arrival }, 2).unwrap(), (Status::Pending, false));
        assert_eq!(a.status("ZZZZ-ZZZZ").unwrap(), None);
    }
}
