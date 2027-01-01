//! Les personnes et leurs droits sur un ordinateur (docs/comptes.md,
//! « Ajouter des personnes », lot 4).
//!
//! Un **droit donné** (table `grants`) ouvre une Station rattachée à quelqu'un
//! d'autre que son propriétaire : une personne (son compte), une adresse sans
//! compte encore (l'invitation), et au lot 5 une organisation entière ou l'un
//! de ses groupes ([`super::orgs`]). Il porte des droits (Session, Prêt,
//! Partage, Administrer) et, s'il le faut, une échéance.
//!
//! - Ajouter une personne par son adresse : avec un compte vérifié, le droit
//!   est à elle tout de suite (l'ordinateur apparaît dans ses apps) ; sans
//!   compte, il attend l'adresse et passe au compte quand elle est vérifiée
//!   ([`Store::claim_invitations`]). Un e-mail le dit dans les deux cas.
//! - Les droits d'un compte sur une Station ([`Accounts::rights_on`]) : tout
//!   pour son propriétaire (et, au lot 5, pour les Propriétaires et
//!   Administrateurs de l'organisation propriétaire), sinon l'union des droits
//!   donnés pas échus. **Administrer** demande la double authentification
//!   (TOTP ou passkey) : sans elle, le droit ne compte pas.
//! - Gérer les accès d'un ordinateur (« Personnes ») : son propriétaire, les
//!   Propriétaires et Administrateurs de l'organisation propriétaire, et toute
//!   personne qui a le droit Administrer ([`Accounts::can_manage`]).

use anyhow::Result;
use kybernow_tunnel::access::{Right, Rights};
use rusqlite::{OptionalExtension, params};

use super::Accounts;
use super::station_groups::GROUP_GRANT_FOR;
use super::stations::StationRow;
use super::store::{Account, Store};

/// La migration 4 de la base (`super::store`) : les droits donnés.
///
/// Pas de clé étrangère vers `stations` : la migration 5 reconstruit cette
/// table (propriétaire organisation) ; les droits d'une Station partent avec
/// son détachement ([`Store::detach_station`]).
pub const MIGRATION: &str = r#"
    CREATE TABLE grants (
        id INTEGER PRIMARY KEY,
        station TEXT NOT NULL,
        account INTEGER REFERENCES accounts(id) ON DELETE CASCADE,
        email TEXT,
        rights TEXT NOT NULL,
        expires_at INTEGER,
        invited_by INTEGER REFERENCES accounts(id) ON DELETE SET NULL,
        created_at INTEGER NOT NULL
    );
    CREATE UNIQUE INDEX grants_person ON grants(station, account) WHERE account IS NOT NULL;
    CREATE UNIQUE INDEX grants_invite ON grants(station, email) WHERE email IS NOT NULL;
    CREATE INDEX grants_account ON grants(account);
    CREATE INDEX grants_email ON grants(email);
    ALTER TABLE device_stations ADD COLUMN seen_at INTEGER NOT NULL DEFAULT 0;
"#;

/// La migration 8 de la base (`super::store`) : l'envoi des invitations
/// (docs/comptes.md, « Invitations, ajout de membres et sessions »).
///
/// `sent_at` : le dernier envoi (création, remplacement ou « Renvoyer
/// l'invitation ») ; l'invitation expire [`INVITE_SECS`] après. `resent_at` :
/// le dernier « Renvoyer l'invitation » (une fois par heure au plus). Les
/// invitations déjà en attente reçoivent l'heure de la migration : 30 jours
/// pleins à partir de la mise à jour du relais, plutôt qu'une expiration
/// soudaine de celles envoyées il y a plus d'un mois.
pub const INVITES_MIGRATION: &str = r#"
    ALTER TABLE grants ADD COLUMN sent_at INTEGER;
    ALTER TABLE grants ADD COLUMN resent_at INTEGER;
    ALTER TABLE org_invites ADD COLUMN sent_at INTEGER;
    ALTER TABLE org_invites ADD COLUMN resent_at INTEGER;
    UPDATE grants SET sent_at = CAST(strftime('%s', 'now') AS INTEGER) WHERE email IS NOT NULL;
    UPDATE org_invites SET sent_at = CAST(strftime('%s', 'now') AS INTEGER);
"#;

/// La migration 10 de la base (`super::store`) : une échéance par droit (REL-03).
///
/// `right_ends` : `session=,admin=1798000000` (vide : sans échéance). NULL : tous
/// les droits de la ligne finissent à `expires_at`. Quand elle est remplie,
/// `expires_at` est la plus lointaine de ses échéances (NULL si l'une n'en a
/// pas) : les requêtes qui ne lisent que `expires_at` voient la ligne vivante
/// tant qu'un de ses droits l'est, et le tri en Rust retire les droits échus.
///
/// Et `device_codes.challenge` : le défi PKCE (S256) d'un code de retour vers
/// l'app, quand l'app en a donné un (REL-09, voir `super::devices`).
pub const RIGHT_ENDS_MIGRATION: &str = r#"
    ALTER TABLE grants ADD COLUMN right_ends TEXT;
    ALTER TABLE device_codes ADD COLUMN challenge TEXT;
"#;

/// L'échéance de chaque droit d'une ligne de `grants`.
pub(super) fn ends_of(rights: &Rights, expires_at: Option<i64>, right_ends: Option<&str>) -> Vec<(Right, Option<i64>)> {
    match right_ends {
        None => rights.iter().map(|r| (r, expires_at)).collect(),
        Some(text) => text
            .split(',')
            .filter_map(|pair| {
                let (word, end) = pair.split_once('=')?;
                let right = Right::parse(word.trim())?;
                let end = end.trim();
                Some((right, if end.is_empty() { None } else { Some(end.parse().ok()?) }))
            })
            .collect(),
    }
}

/// Les droits pas échus à cette heure.
pub(super) fn live_rights(ends: &[(Right, Option<i64>)], now: i64) -> Rights {
    Rights::new(ends.iter().filter(|(_, e)| e.is_none_or(|e| e > now)).map(|(r, _)| *r))
}

/// Pour la base : les droits, l'échéance de la ligne, et `right_ends` s'ils ne finissent pas ensemble.
pub(super) fn ends_columns(ends: &[(Right, Option<i64>)]) -> (String, Option<i64>, Option<String>) {
    let rights = Rights::new(ends.iter().map(|(r, _)| *r));
    let line_end = if ends.iter().any(|(_, e)| e.is_none()) { None } else { ends.iter().filter_map(|(_, e)| *e).max() };
    let same = ends.windows(2).all(|w| w[0].1 == w[1].1);
    let text = (!same).then(|| {
        let mut sorted: Vec<_> = ends.to_vec();
        sorted.sort_by_key(|(r, _)| r.as_str());
        sorted.iter().map(|(r, e)| format!("{}={}", r.as_str(), e.map(|e| e.to_string()).unwrap_or_default())).collect::<Vec<_>>().join(",")
    });
    (rights_text(&rights), line_end, text)
}

/// Une invitation en attente expire après ce temps sans être reprise ; le ménage l'efface alors
/// ([`Store::sweep_invites`]).
pub const INVITE_SECS: i64 = 30 * 86_400;
/// « Renvoyer l'invitation » : une fois par heure au plus, par invitation.
pub const RESEND_GAP_SECS: i64 = 3600;

/// Une invitation (d'ordinateur ou de famille ou d'équipe) en attente, pas expirée, en SQL :
/// `sent_at` dans les [`INVITE_SECS`] avant `now` (le paramètre donné).
pub(super) fn invite_live(alias: &str, now: &str) -> String {
    format!("COALESCE({alias}.sent_at, {alias}.created_at) > {now} - {INVITE_SECS}")
}

/// Ce qu'a donné « Renvoyer l'invitation ».
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resend {
    /// Renvoyée : son adresse (l'e-mail est à envoyer).
    Done(String),
    /// Déjà renvoyée il y a moins d'une heure.
    TooSoon,
    /// Pas d'invitation en attente sous ce numéro.
    Missing,
}

/// Les suggestions d'adresses : ce nombre au plus.
pub const KNOWN_MAX: usize = 200;

/// Une venue sur une Station après ce temps sans jeton est une nouvelle ouverture (journal de l'organisation).
pub const VISIT_GAP_SECS: i64 = 3600;

/// Des droits en texte pour la base : `session,share`.
pub fn rights_text(rights: &Rights) -> String {
    rights.iter().map(Right::as_str).collect::<Vec<_>>().join(",")
}

/// Des droits lus de la base (un mot inconnu est ignoré).
pub fn parse_rights(text: &str) -> Rights {
    text.split(',').filter_map(|w| Right::parse(w.trim())).collect()
}

/// À qui un droit est donné.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    /// Une personne, par son compte.
    Person { account: i64, name: String, email: String },
    /// Une adresse sans compte (vérifié) encore : l'invitation attend.
    Invite { email: String },
    /// Toute une organisation (lot 5).
    Org { org: i64, name: String },
    /// Un groupe d'une organisation (lot 5).
    Group { grp: i64, name: String, org_name: String },
}

/// Un droit donné sur une Station.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    pub id: i64,
    pub station: String,
    pub subject: Subject,
    pub rights: Rights,
    pub expires_at: Option<i64>,
    pub created_at: i64,
    /// Une invitation : son dernier envoi (sinon `created_at`).
    pub sent_at: i64,
}

impl Grant {
    /// Échu à cette heure.
    pub fn expired(&self, now: i64) -> bool {
        self.expires_at.is_some_and(|e| e <= now)
    }

    /// Une invitation : quand elle expire (30 jours après son dernier envoi).
    #[cfg(test)]
    pub fn invite_expires_at(&self) -> Option<i64> {
        matches!(self.subject, Subject::Invite { .. }).then_some(self.sent_at + INVITE_SECS)
    }
}

/// Un droit pas échu, vu depuis la base.
const LIVE: &str = "(g.expires_at IS NULL OR g.expires_at > ?2)";

impl Store {
    /// Donne (ou change) les droits d'une personne sur une Station ; une
    /// invitation de son adresse sur la même Station (expirée) part.
    pub fn grant_person(&self, station: &str, account: i64, rights: &Rights, expires_at: Option<i64>, by: i64, now: i64) -> Result<i64> {
        let text = rights_text(rights);
        self.conn.execute(
            "DELETE FROM grants WHERE station = ?1 AND email IS NOT NULL AND email = (SELECT email FROM accounts WHERE id = ?2)",
            params![station, account],
        )?;
        let found: Option<i64> =
            self.conn.query_row("SELECT id FROM grants WHERE station = ?1 AND account = ?2", params![station, account], |r| r.get(0)).optional()?;
        if let Some(id) = found {
            self.conn.execute(
                "UPDATE grants SET rights = ?2, expires_at = ?3, right_ends = NULL, invited_by = ?4 WHERE id = ?1",
                params![id, text, expires_at, by],
            )?;
            return Ok(id);
        }
        self.conn.execute(
            "INSERT INTO grants (station, account, rights, expires_at, invited_by, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![station, account, text, expires_at, by, now],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Invite une adresse sans compte ; une invitation en attente pour la même
    /// adresse est remplacée (droits, échéance, et envoyée de nouveau : 30 jours).
    pub fn grant_invite(&self, station: &str, email: &str, rights: &Rights, expires_at: Option<i64>, by: i64, now: i64) -> Result<i64> {
        let text = rights_text(rights);
        let found: Option<i64> =
            self.conn.query_row("SELECT id FROM grants WHERE station = ?1 AND email = ?2", params![station, email], |r| r.get(0)).optional()?;
        if let Some(id) = found {
            self.conn.execute(
                "UPDATE grants SET rights = ?2, expires_at = ?3, invited_by = ?4, sent_at = ?5 WHERE id = ?1",
                params![id, text, expires_at, by, now],
            )?;
            return Ok(id);
        }
        self.conn.execute(
            "INSERT INTO grants (station, email, rights, expires_at, invited_by, created_at, sent_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            params![station, email, text, expires_at, by, now],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// « Renvoyer l'invitation » d'un ordinateur : repart pour 30 jours (même
    /// expirée), une fois par heure au plus.
    pub fn resend_grant_invite(&self, station: &str, id: i64, now: i64) -> Result<Resend> {
        let found: Option<(Option<String>, Option<i64>)> = self
            .conn
            .query_row("SELECT email, resent_at FROM grants WHERE id = ?1 AND station = ?2", params![id, station], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        let Some((Some(email), resent_at)) = found else { return Ok(Resend::Missing) };
        if resent_at.is_some_and(|at| now - at < RESEND_GAP_SECS) {
            return Ok(Resend::TooSoon);
        }
        self.conn.execute("UPDATE grants SET sent_at = ?2, resent_at = ?2 WHERE id = ?1", params![id, now])?;
        Ok(Resend::Done(email))
    }

    /// Le ménage des invitations : 30 jours après leur dernier envoi, elles s'effacent, et l'adresse avec. Le journal
    /// des organisations garde ses lignes, sans l'adresse de qui n'a pas de compte (docs/juridique/confidentialite.md).
    /// Une ligne de droits (`to`) porte une adresse ou un nom : une adresse y est toujours en minuscules, avec un
    /// domaine à point ; un nom de compte ou d'équipe n'en est jamais une.
    pub fn sweep_invites(&self, now: i64) -> Result<()> {
        let live = invite_live("grants", "?1");
        self.conn.execute(&format!("DELETE FROM grants WHERE email IS NOT NULL AND NOT ({live})"), [now])?;
        let live = invite_live("org_invites", "?1");
        self.conn.execute(&format!("DELETE FROM org_invites WHERE NOT ({live})"), [now])?;
        for (field, kinds) in [("$.email", "'membre_invite', 'invitation_renvoyee', 'invitation_annulee'"), ("$.to", "'invitation_renvoyee', 'droits_donnes', 'droits_retires'")] {
            self.conn.execute(
                &format!(
                    "UPDATE org_log SET detail = json_set(detail, '{field}', '')
                     WHERE at <= ?1 AND kind IN ({kinds}) AND json_valid(detail)
                       AND json_extract(detail, '{field}') LIKE '%_@_%._%' AND json_extract(detail, '{field}') NOT LIKE '% %'
                       AND json_extract(detail, '{field}') = lower(json_extract(detail, '{field}'))
                       AND NOT EXISTS (SELECT 1 FROM accounts WHERE json_extract(org_log.detail, '{field}') IN (email, name))
                       AND NOT EXISTS (SELECT 1 FROM organizations WHERE name = json_extract(org_log.detail, '{field}'))
                       AND NOT EXISTS (SELECT 1 FROM grants WHERE email = json_extract(org_log.detail, '{field}'))
                       AND NOT EXISTS (SELECT 1 FROM org_invites WHERE email = json_extract(org_log.detail, '{field}'))"
                ),
                [now - INVITE_SECS],
            )?;
        }
        Ok(())
    }

    /// Les droits donnés sur une Station : personnes, invitations, organisations, groupes.
    pub fn grants_of(&self, station: &str) -> Result<Vec<Grant>> {
        Ok(self.grants_of_many(&[station.to_string()])?.remove(station).unwrap_or_default())
    }

    /// Les mêmes pour plusieurs Stations, en une requête (REL-33 : plus une requête par ordinateur).
    pub fn grants_of_many(&self, stations: &[String]) -> Result<std::collections::HashMap<String, Vec<Grant>>> {
        let mut out: std::collections::HashMap<String, Vec<Grant>> = std::collections::HashMap::new();
        if stations.is_empty() {
            return Ok(out);
        }
        let mut stmt = self.conn.prepare(
            "SELECT g.id, g.station, g.account, a.name, a.email, g.email, g.org, o.name, g.grp, gr.name, og.name, g.rights, g.expires_at, g.created_at,
                    COALESCE(g.sent_at, g.created_at)
             FROM grants g
             LEFT JOIN accounts a ON a.id = g.account
             LEFT JOIN organizations o ON o.id = g.org
             LEFT JOIN org_groups gr ON gr.id = g.grp
             LEFT JOIN organizations og ON og.id = gr.org
             WHERE g.station IN (SELECT value FROM json_each(?1))
             ORDER BY g.account IS NULL, g.created_at, g.id",
        )?;
        let ids = serde_json::to_string(stations)?;
        let rows = stmt.query_map([ids], |r| {
            let subject = match (r.get::<_, Option<i64>>(2)?, r.get::<_, Option<String>>(5)?, r.get::<_, Option<i64>>(6)?, r.get::<_, Option<i64>>(8)?) {
                (Some(account), _, _, _) => Subject::Person {
                    account,
                    name: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
                    email: r.get::<_, Option<String>>(4)?.unwrap_or_default(),
                },
                (None, Some(email), _, _) => Subject::Invite { email },
                (None, None, _, Some(grp)) => Subject::Group {
                    grp,
                    name: r.get::<_, Option<String>>(9)?.unwrap_or_default(),
                    org_name: r.get::<_, Option<String>>(10)?.unwrap_or_default(),
                },
                (None, None, Some(org), None) => Subject::Org { org, name: r.get::<_, Option<String>>(7)?.unwrap_or_default() },
                (None, None, None, None) => Subject::Invite { email: String::new() },
            };
            Ok(Grant {
                id: r.get(0)?,
                station: r.get(1)?,
                subject,
                rights: parse_rights(&r.get::<_, String>(11)?),
                expires_at: r.get(12)?,
                created_at: r.get(13)?,
                sent_at: r.get(14)?,
            })
        })?;
        for g in rows {
            let g = g?;
            out.entry(g.station.clone()).or_default().push(g);
        }
        Ok(out)
    }

    /// Un droit donné sur cette Station.
    pub fn grant(&self, station: &str, id: i64) -> Result<Option<Grant>> {
        Ok(self.grants_of(station)?.into_iter().find(|g| g.id == id))
    }

    /// Retire un droit donné sur cette Station ; faux s'il n'y est pas.
    pub fn delete_grant(&self, station: &str, id: i64) -> Result<bool> {
        Ok(self.conn.execute("DELETE FROM grants WHERE id = ?1 AND station = ?2", params![id, station])? == 1)
    }

    /// Les droits donnés à ce compte sur cette Station (à lui, à ses
    /// organisations, à ses groupes), pas échus ; et ceux donnés sur un groupe
    /// d'ordinateurs où elle est ([`super::station_groups`]).
    pub fn granted_rights(&self, account: i64, station: &str, now: i64) -> Result<Rights> {
        Ok(live_rights(&self.rights_ends(account, station, now)?, now))
    }

    /// Chaque droit de ce compte sur cette Station et son échéance la plus lointaine, toutes
    /// sources confondues (à lui, à ses organisations, à ses groupes, aux groupes d'ordinateurs) ;
    /// les droits déjà échus n'y sont pas.
    pub fn rights_ends(&self, account: i64, station: &str, now: i64) -> Result<Vec<(Right, Option<i64>)>> {
        self.rights_ends_within(account, station, now, None)
    }

    /// De même, sans ce qui vient d'une organisation hors de `orgs`.
    pub fn rights_ends_within(&self, account: i64, station: &str, now: i64, orgs: Option<&[i64]>) -> Result<Vec<(Right, Option<i64>)>> {
        let orgs = orgs.map(serde_json::to_string).transpose()?;
        let mut stmt = self.conn.prepare_cached(&format!(
            "SELECT g.rights, g.expires_at, g.right_ends FROM grants g WHERE g.station = ?3 AND {LIVE} AND (
                 g.account = ?1
                 OR (g.grp IS NULL AND g.org IN (SELECT org FROM org_members WHERE account = ?1)
                     AND (?4 IS NULL OR g.org IN (SELECT value FROM json_each(?4))))
                 OR g.grp IN (SELECT gm.grp FROM group_members gm JOIN org_groups og ON og.id = gm.grp WHERE gm.account = ?1
                     AND (?4 IS NULL OR og.org IN (SELECT value FROM json_each(?4)))))
             UNION ALL
             SELECT gg.rights, NULL, NULL FROM group_grants gg JOIN station_groups sg ON sg.id = gg.sgroup
                 JOIN station_group_members m ON m.sgroup = gg.sgroup
                 JOIN stations s ON s.id = m.station AND s.org = sg.org
             WHERE m.station = ?3 AND {GROUP_GRANT_FOR}"
        ))?;
        let rows = stmt.query_map(params![account, now, station, orgs], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?, r.get::<_, Option<String>>(2)?)))?;
        let mut best: Vec<(Right, Option<i64>)> = Vec::new();
        for row in rows {
            let (text, end, ends) = row?;
            for (right, e) in ends_of(&parse_rights(&text), end, ends.as_deref()) {
                if e.is_some_and(|e| e <= now) {
                    continue;
                }
                match best.iter_mut().find(|(r, _)| *r == right) {
                    Some(slot) => slot.1 = later(slot.1, e),
                    None => best.push((right, e)),
                }
            }
        }
        Ok(best)
    }

    /// Cette personne, et de proche en proche celles à qui elle a donné un accès sur cette Station.
    fn delegates(&self, station: &str, account: i64) -> Result<Vec<i64>> {
        let owner: Option<i64> = self.conn.query_row("SELECT account FROM stations WHERE id = ?1", [station], |r| r.get(0)).optional()?.flatten();
        let mut stmt = self.conn.prepare("SELECT account FROM grants WHERE station = ?1 AND invited_by = ?2 AND account IS NOT NULL")?;
        let mut chain = vec![account];
        let mut i = 0;
        while let Some(by) = chain.get(i).copied() {
            i += 1;
            if Some(by) == owner {
                continue;
            }
            for next in stmt.query_map(params![station, by], |r| r.get::<_, i64>(0))?.collect::<rusqlite::Result<Vec<_>>>()? {
                if !chain.contains(&next) {
                    chain.push(next);
                }
            }
        }
        chain.retain(|a| Some(*a) != owner);
        Ok(chain)
    }

    /// Ce qu'une personne a donné sur cette Station part avec son droit (REL-02) : les droits
    /// donnés par elle (puis, de proche en proche, par ceux qui les ont reçus), et ses liens
    /// d'accès en attente. Le nombre de droits retirés.
    pub fn drop_delegated(&self, station: &str, account: i64, now: i64) -> Result<usize> {
        let chain = self.delegates(station, account)?;
        let tx = self.conn.unchecked_transaction()?;
        let mut n = 0;
        for by in chain {
            n += tx.execute("DELETE FROM grants WHERE station = ?1 AND invited_by = ?2", params![station, by])?;
            tx.execute(
                "UPDATE access_links SET revoked_at = ?3 WHERE station = ?1 AND created_by = ?2 AND used_at IS NULL AND revoked_at IS NULL",
                params![station, by, now],
            )?;
        }
        tx.commit()?;
        Ok(n)
    }

    /// Les Stations qu'un compte peut voir : les siennes, celles des
    /// organisations qu'il administre, celles qu'on lui a ouvertes (une à une,
    /// ou par un groupe d'ordinateurs).
    pub fn visible_stations(&self, account: i64, now: i64) -> Result<Vec<StationRow>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {cols} FROM stations s WHERE s.account = ?1
               OR s.org IN (SELECT org FROM org_members WHERE account = ?1 AND role IN ('owner', 'admin'))
               OR s.id IN (SELECT g.station FROM grants g WHERE {LIVE} AND (
                    g.account = ?1
                    OR (g.grp IS NULL AND g.org IN (SELECT org FROM org_members WHERE account = ?1))
                    OR g.grp IN (SELECT grp FROM group_members WHERE account = ?1)))
               OR s.id IN (SELECT m.station FROM group_grants gg JOIN station_groups sg ON sg.id = gg.sgroup
                    JOIN station_group_members m ON m.sgroup = gg.sgroup
                    WHERE s.org = sg.org AND {GROUP_GRANT_FOR})
             ORDER BY s.account IS NOT ?1, s.name COLLATE NOCASE, s.id",
            cols = super::stations::STATION_COLS_S,
        ))?;
        let rows = stmt.query_map(params![account, now], super::stations::station_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// L'adresse vient d'être vérifiée : les invitations qui l'attendaient
    /// passent au compte (ordinateurs, et au lot 5 organisations). Le nombre
    /// d'invitations reprises. Une invitation expirée (30 jours) ne passe pas :
    /// elle reste dans la liste jusqu'à ce qu'on la renvoie ou la retire.
    pub fn claim_invitations(&self, account: i64, now: i64) -> Result<usize> {
        let Some(email) = self.conn.query_row("SELECT email FROM accounts WHERE id = ?1", [account], |r| r.get::<_, String>(0)).optional()? else {
            return Ok(0);
        };
        let live = invite_live("grants", "?3");
        let tx = &self.conn;
        super::store::atomic(tx, || {
            // Un droit déjà à ce compte sur la même Station : l'invitation s'y ajoute (REL-30), chaque
            // droit avec son échéance ; puis l'invitation part.
            let merge: Vec<(String, String, Option<i64>, Option<i64>)> = {
                let mut stmt = tx.prepare(&format!(
                    "SELECT station, rights, expires_at, invited_by FROM grants WHERE email = ?2 AND {live}
                     AND EXISTS (SELECT 1 FROM grants g2 WHERE g2.station = grants.station AND g2.account = ?1)"
                ))?;
                stmt.query_map(params![account, email, now], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?
            };
            for (station, rights, end, by) in &merge {
                super::links::add_person_rights(tx, station, account, &parse_rights(rights), *end, *by, now)?;
            }
            let n = tx.execute(
                &format!(
                    "UPDATE grants SET account = ?1, email = NULL WHERE email = ?2 AND {live}
                     AND NOT EXISTS (SELECT 1 FROM grants g2 WHERE g2.station = grants.station AND g2.account = ?1)"
                ),
                params![account, email, now],
            )? + merge.len();
            let live2 = invite_live("grants", "?2");
            tx.execute(&format!("DELETE FROM grants WHERE email = ?1 AND {live2}"), params![email, now])?;
            let m = super::orgs::claim_org_invites(tx, account, &email, now)?;
            Ok(n + m)
        })
    }

    /// Les personnes que ce compte connaît déjà, `(nom, adresse)` par nom
    /// (les suggestions de « Ajouter une personne » et « Inviter un membre ») :
    /// les membres de ses familles et équipes, et ceux à qui il a ouvert un
    /// ordinateur (les siens, ou par lui), comptes ou invitations. Personne
    /// d'autre : la liste ne montre jamais un inconnu.
    pub fn known_people(&self, account: i64) -> Result<Vec<(String, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT a.name, a.email FROM org_members m JOIN org_members me ON me.org = m.org AND me.account = ?1
                 JOIN accounts a ON a.id = m.account WHERE m.account <> ?1 AND a.deleted_at IS NULL
             UNION
             SELECT a.name, a.email FROM grants g JOIN accounts a ON a.id = g.account
                 WHERE g.account <> ?1 AND a.deleted_at IS NULL AND (g.invited_by = ?1 OR g.station IN (SELECT id FROM stations WHERE account = ?1))
             UNION
             SELECT '', g.email FROM grants g
                 WHERE g.email IS NOT NULL AND (g.invited_by = ?1 OR g.station IN (SELECT id FROM stations WHERE account = ?1))
             UNION
             SELECT '', i.email FROM org_invites i JOIN org_members me ON me.org = i.org AND me.account = ?1",
        )?;
        let rows: Vec<(String, String)> = stmt.query_map([account], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        // Une adresse une fois, avec son nom s'il est connu.
        let mut by_email: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
        for (name, email) in rows {
            let entry = by_email.entry(email).or_default();
            if entry.is_empty() {
                *entry = name;
            }
        }
        let mut out: Vec<(String, String)> = by_email.into_iter().map(|(email, name)| (name, email)).collect();
        out.sort_by(|a, b| (a.0.is_empty(), a.0.to_lowercase(), &a.1).cmp(&(b.0.is_empty(), b.0.to_lowercase(), &b.1)));
        out.truncate(KNOWN_MAX);
        Ok(out)
    }

    /// Note la venue d'un appareil sur une Station : `(première fois, nouvelle ouverture)`
    /// (une ouverture : plus de [`VISIT_GAP_SECS`] sans jeton depuis la précédente).
    pub fn visit(&self, device: i64, station: &str, now: i64) -> Result<(bool, bool)> {
        if self.first_visit(device, station, now)? {
            self.conn.execute("UPDATE device_stations SET seen_at = ?3 WHERE device = ?1 AND station = ?2", params![device, station, now])?;
            return Ok((true, true));
        }
        let seen: i64 =
            self.conn.query_row("SELECT seen_at FROM device_stations WHERE device = ?1 AND station = ?2", params![device, station], |r| r.get(0))?;
        self.conn.execute("UPDATE device_stations SET seen_at = ?3 WHERE device = ?1 AND station = ?2", params![device, station, now])?;
        Ok((false, now - seen > VISIT_GAP_SECS))
    }

    /// La double authentification du compte : TOTP active, ou une passkey (qui la vaut) ; pas tant
    /// qu'une passkey d'avant un mot de passe refait par e-mail est attendue ([`Store::await_passkey`]).
    pub fn two_factor(&self, account: i64) -> Result<bool> {
        let n: i64 = self.conn.prepare_cached(
            "SELECT (SELECT COUNT(*) FROM totp WHERE account = ?1 AND activated_at IS NOT NULL) + (SELECT COUNT(*) FROM passkeys WHERE account = ?1)
             WHERE NOT EXISTS (SELECT 1 FROM passkey_awaited WHERE account = ?1)",
        )?.query_row(
            [account],
            |r| r.get(0),
        ).optional()?.unwrap_or(0);
        Ok(n > 0)
    }
}

/// Une invitation qui attend la réponse d'un compte (REL-11) : un ordinateur ou une famille ou équipe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingInvite {
    /// `ordinateur` ou `organisation` (le formulaire le renvoie).
    pub kind: &'static str,
    pub id: i64,
    /// L'ordinateur, ou la famille ou l'équipe.
    pub name: String,
    /// Qui invite (son nom, sinon son adresse ; vide s'il n'est plus là).
    pub by: String,
    /// Un ordinateur : les droits et l'échéance.
    pub rights: Option<(Rights, Option<i64>)>,
    /// Une famille ou une équipe : le rôle.
    pub role: Option<super::orgs::Role>,
}

impl Store {
    /// Les invitations en attente pour cette adresse, pas expirées.
    pub fn pending_invites(&self, email: &str, now: i64) -> Result<Vec<PendingInvite>> {
        let mut out = Vec::new();
        {
            let live = invite_live("g", "?2");
            let mut stmt = self.conn.prepare(&format!(
                "SELECT g.id, s.name, COALESCE(NULLIF(a.name, ''), a.email, ''), g.rights, g.expires_at
                 FROM grants g JOIN stations s ON s.id = g.station LEFT JOIN accounts a ON a.id = g.invited_by
                 WHERE g.email = ?1 AND {live} ORDER BY g.created_at, g.id"
            ))?;
            let rows = stmt.query_map(params![email, now], |r| {
                Ok(PendingInvite {
                    kind: "ordinateur",
                    id: r.get(0)?,
                    name: r.get(1)?,
                    by: r.get(2)?,
                    rights: Some((parse_rights(&r.get::<_, String>(3)?), r.get(4)?)),
                    role: None,
                })
            })?;
            out.extend(rows.collect::<rusqlite::Result<Vec<_>>>()?);
        }
        let live = invite_live("i", "?2");
        let mut stmt = self.conn.prepare(&format!(
            "SELECT i.id, o.name, COALESCE(NULLIF(a.name, ''), a.email, ''), i.role
             FROM org_invites i JOIN organizations o ON o.id = i.org LEFT JOIN accounts a ON a.id = i.invited_by
             WHERE i.email = ?1 AND {live} ORDER BY i.created_at, i.id"
        ))?;
        let rows = stmt.query_map(params![email, now], |r| {
            Ok(PendingInvite {
                kind: "organisation",
                id: r.get(0)?,
                name: r.get(1)?,
                by: r.get(2)?,
                rights: None,
                role: super::orgs::Role::parse(&r.get::<_, String>(3)?),
            })
        })?;
        out.extend(rows.collect::<rusqlite::Result<Vec<_>>>()?);
        Ok(out)
    }

    /// Accepte une invitation de cette adresse : ses droits s'ajoutent (chacun avec son échéance), ou
    /// le compte devient membre. Faux si elle n'attend plus.
    pub fn accept_invite(&self, account: i64, email: &str, kind: &str, id: i64, now: i64) -> Result<bool> {
        super::store::atomic(&self.conn, || {
            match kind {
                "ordinateur" => {
                    let live = invite_live("grants", "?3");
                    let row: Option<(String, String, Option<i64>, Option<i64>)> = self
                        .conn
                        .query_row(
                            &format!("SELECT station, rights, expires_at, invited_by FROM grants WHERE id = ?1 AND email = ?2 AND {live}"),
                            params![id, email, now],
                            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                        )
                        .optional()?;
                    let Some((station, rights, end, by)) = row else { return Ok(false) };
                    self.conn.execute("DELETE FROM grants WHERE id = ?1", [id])?;
                    super::links::add_person_rights(&self.conn, &station, account, &parse_rights(&rights), end, by, now)?;
                    Ok(true)
                }
                "organisation" => {
                    let live = invite_live("org_invites", "?3");
                    let row: Option<(i64, String)> = self
                        .conn
                        .query_row(&format!("SELECT org, role FROM org_invites WHERE id = ?1 AND email = ?2 AND {live}"), params![id, email, now], |r| {
                            Ok((r.get(0)?, r.get(1)?))
                        })
                        .optional()?;
                    let Some((org, role)) = row else { return Ok(false) };
                    self.conn.execute("DELETE FROM org_invites WHERE id = ?1", [id])?;
                    self.conn.execute("INSERT OR IGNORE INTO org_members (org, account, role, joined_at) VALUES (?1, ?2, ?3, ?4)", params![org, account, role, now])?;
                    let who = self.account(account)?;
                    let name = who.as_ref().map(|a| a.name.clone()).unwrap_or_default();
                    self.org_log(org, who.as_ref(), "membre_ajoute", serde_json::json!({ "member": name, "role": role }), None, now)?;
                    Ok(true)
                }
                _ => Ok(false),
            }
        })
    }

    /// Refuse une invitation de cette adresse ; faux si elle n'y était pas.
    pub fn decline_invite(&self, email: &str, kind: &str, id: i64) -> Result<bool> {
        let n = match kind {
            "ordinateur" => self.conn.execute("DELETE FROM grants WHERE id = ?1 AND email = ?2", params![id, email])?,
            "organisation" => self.conn.execute("DELETE FROM org_invites WHERE id = ?1 AND email = ?2", params![id, email])?,
            _ => 0,
        };
        Ok(n == 1)
    }
}

/// Ce qu'un compte peut faire d'un ordinateur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    /// Ses droits (Administrer seulement avec la double authentification).
    pub rights: Rights,
    /// Il en est le propriétaire (personne).
    pub mine: bool,
    /// Il gère ses accès (« Personnes ») : propriétaire, Propriétaire ou
    /// Administrateur de l'organisation propriétaire, ou droit Administrer.
    pub manage: bool,
    /// Le droit Administrer lui est donné, mais il n'a pas la double authentification.
    pub admin_needs_2fa: bool,
    /// Ceux de ses droits qui ont une échéance, et laquelle.
    pub ends: Vec<(Right, i64)>,
    /// Tout lui est ouvert par son rôle : propriétaire, ou il gère l'organisation propriétaire.
    pub by_role: bool,
}

impl Store {
    /// Ce qu'un compte peut faire de cette Station (`None` : rien).
    pub fn standing(&self, account: &Account, station: &StationRow, now: i64) -> Result<Option<Standing>> {
        let mine = station.account == Some(account.id);
        let two_factor = account.sso_session || self.two_factor(account.id)?;
        // Lot 5 : les Propriétaires et Administrateurs de l'organisation propriétaire ont tout, avec la double authentification.
        let role = match station.org {
            Some(org) => self.org_role(org, account.id)?,
            None => None,
        };
        let org_admin = role.is_some_and(|r| r.manages()) && two_factor;
        let given = if mine || org_admin { Vec::new() } else { self.rights_ends(account.id, &station.id, now)? };
        let mut rights = if mine || org_admin { Rights::new(Right::ALL) } else { live_rights(&given, now) };
        let admin_needs_2fa = rights.has(Right::Admin) && !two_factor;
        if admin_needs_2fa {
            rights = rights.iter().filter(|r| *r != Right::Admin).collect();
        }
        if rights.is_empty() {
            return Ok(None);
        }
        let manage = mine || org_admin || rights.has(Right::Admin);
        let ends = given.into_iter().filter_map(|(r, end)| Some((r, end?))).filter(|(r, _)| rights.has(*r)).collect();
        Ok(Some(Standing { rights, mine, manage, admin_needs_2fa, ends, by_role: mine || org_admin }))
    }
}

impl Accounts {
    /// Ce qu'un compte peut faire de cette Station (`None` : rien, ou la base ne répond pas).
    pub fn standing(&self, account: &Account, station: &StationRow) -> Option<Standing> {
        self.db().standing(account, station, self.now()).unwrap_or_else(|e| {
            tracing::warn!("droits pas lus : {e:#}");
            None
        })
    }

    /// Les droits d'un compte sur une Station rattachée.
    pub fn rights_on(&self, account: &Account, station: &StationRow) -> Option<Rights> {
        self.standing(account, station).map(|s| s.rights)
    }

    /// Ce qu'un compte qui gère les accès peut donner (REL-02). `None` : tout, sans borne (le
    /// propriétaire, les Propriétaires et Administrateurs de l'équipe propriétaire). Sinon (il a
    /// reçu Administrer) : ses propres droits, chacun jusqu'à sa propre échéance.
    pub fn delegable(&self, account: &Account, station: &StationRow) -> Option<Vec<(Right, Option<i64>)>> {
        if station.account == Some(account.id) || self.org_manager(account, station.org) {
            return None;
        }
        let rights = self.standing(account, station).map(|s| s.rights).unwrap_or_default();
        let ends = self.db().rights_ends(account.id, &station.id, self.now()).unwrap_or_default();
        Some(ends.into_iter().filter(|(r, _)| rights.has(*r)).collect())
    }

    /// Ce compte gère-t-il les accès de cette Station ?
    pub fn can_manage(&self, account: &Account, station: &StationRow) -> bool {
        self.standing(account, station).is_some_and(|s| s.manage)
    }
}

/// La plus lointaine de deux échéances (sans échéance l'emporte).
pub(super) fn later(a: Option<i64>, b: Option<i64>) -> Option<i64> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.max(b)),
        _ => None,
    }
}

/// La plus proche de deux échéances (sans échéance perd).
pub(super) fn sooner(a: Option<i64>, b: Option<i64>) -> Option<i64> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (Some(a), None) | (None, Some(a)) => Some(a),
        (None, None) => None,
    }
}

/// Borne ce qu'un délégué donne (REL-02) : des droits qu'il n'a pas, `None` ; sinon l'échéance
/// ramenée à la plus proche de celles des droits donnés chez lui.
pub(super) fn bound_delegation(own: &[(Right, Option<i64>)], rights: &Rights, until: Option<i64>) -> Option<Option<i64>> {
    let mut end = until;
    for r in rights.iter() {
        let (_, e) = own.iter().find(|(o, _)| *o == r)?;
        end = sooner(end, *e);
    }
    Some(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rights(words: &[Right]) -> Rights {
        Rights::new(words.iter().copied())
    }

    #[test]
    fn droits_en_texte() {
        assert_eq!(rights_text(&rights(&[Right::Share, Right::Session])), "session,share");
        assert_eq!(parse_rights("session, admin,plus-tard"), rights(&[Right::Session, Right::Admin]));
        assert!(parse_rights("").is_empty());
    }

    #[test]
    fn personnes_invitations_et_echeances() {
        let s = Store::memory(0).unwrap();
        let a = s.create_account("a@exemple.org", "A", "h", "fr", Some(0), 0).unwrap().unwrap();
        let b = s.create_account("b@exemple.org", "B", "h", "fr", Some(0), 0).unwrap().unwrap();
        s.attach_station("st1", "PC", a, a, 10).unwrap();
        // Une personne : ses droits, changés ensuite.
        let g = s.grant_person("st1", b, &rights(&[Right::Session]), None, a, 20).unwrap();
        assert_eq!(s.grant_person("st1", b, &rights(&[Right::Share]), Some(100), a, 30).unwrap(), g, "le même droit, changé");
        assert_eq!(s.granted_rights(b, "st1", 50).unwrap(), rights(&[Right::Share]));
        assert!(s.granted_rights(b, "st1", 100).unwrap().is_empty(), "échu");
        assert_eq!(s.visible_stations(b, 50).unwrap().len(), 1);
        assert!(s.visible_stations(b, 100).unwrap().is_empty());
        assert_eq!(s.visible_stations(a, 100).unwrap().len(), 1, "la sienne");
        // Une adresse sans compte : reprise à la vérification.
        s.grant_invite("st1", "c@exemple.org", &rights(&[Right::Lend]), None, a, 40).unwrap();
        let list = s.grants_of("st1").unwrap();
        assert_eq!(list.len(), 2);
        assert!(matches!(&list[1].subject, Subject::Invite { email } if email == "c@exemple.org"));
        let c = s.create_account("c@exemple.org", "C", "h", "fr", None, 50).unwrap().unwrap();
        assert!(s.granted_rights(c, "st1", 60).unwrap().is_empty(), "pas encore vérifiée");
        assert_eq!(s.claim_invitations(c, 50).unwrap(), 1);
        assert_eq!(s.granted_rights(c, "st1", 60).unwrap(), rights(&[Right::Lend]));
        assert!(s.grants_of("st1").unwrap().iter().all(|g| !matches!(g.subject, Subject::Invite { .. })));
        // Retirer ; détacher efface les droits de la Station.
        assert!(!s.delete_grant("st2", g).unwrap(), "pas sur cette Station");
        assert!(s.delete_grant("st1", g).unwrap());
        assert!(s.granted_rights(b, "st1", 50).unwrap().is_empty());
        assert!(s.detach_station("st1", None).unwrap());
        assert!(s.grants_of("st1").unwrap().is_empty());
    }

    /// Le ménage : à 30 jours, l'invitation et son adresse s'effacent ; renvoyée, elle repart pour autant.
    #[test]
    fn invitations_sans_reponse_effacees_a_30_jours() {
        let s = Store::memory(0).unwrap();
        let a = s.create_account("a@exemple.org", "A", "h", "fr", Some(0), 0).unwrap().unwrap();
        let d = s.create_account("d@exemple.org", "D", "h", "fr", Some(0), 0).unwrap().unwrap();
        s.attach_station("st1", "PC", a, a, 10).unwrap();
        s.grant_person("st1", d, &rights(&[Right::Session]), None, a, 100).unwrap();
        let e = s.grant_invite("st1", "e@exemple.org", &rights(&[Right::Lend]), None, a, 100).unwrap();
        s.grant_invite("st1", "f@exemple.org", &rights(&[Right::Lend]), None, a, 100).unwrap();
        assert_eq!(s.resend_grant_invite("st1", e, 100 + 86_400).unwrap(), Resend::Done("e@exemple.org".into()));
        let waiting = |at: i64| {
            s.sweep(at).unwrap();
            s.conn.query_row("SELECT group_concat(email) FROM (SELECT email FROM grants WHERE email IS NOT NULL ORDER BY email)", [], |r| r.get::<_, Option<String>>(0)).unwrap()
        };
        assert_eq!(waiting(100 + INVITE_SECS - 1).as_deref(), Some("e@exemple.org,f@exemple.org"));
        assert_eq!(waiting(100 + INVITE_SECS).as_deref(), Some("e@exemple.org"));
        assert_eq!(waiting(100 + 86_400 + INVITE_SECS), None);
        assert_eq!(s.granted_rights(d, "st1", 100 + 86_400 + INVITE_SECS).unwrap(), rights(&[Right::Session]), "un droit donné à un compte reste");
    }

    #[test]
    fn invitations_expirees_et_renvoyees() {
        let s = Store::memory(0).unwrap();
        let a = s.create_account("a@exemple.org", "A", "h", "fr", Some(0), 0).unwrap().unwrap();
        s.attach_station("st1", "PC", a, a, 10).unwrap();
        s.attach_station("st2", "PC 2", a, a, 10).unwrap();
        let t0 = 1_000_000;
        let g1 = s.grant_invite("st1", "c@exemple.org", &rights(&[Right::Lend]), None, a, t0).unwrap();
        s.grant_invite("st2", "c@exemple.org", &rights(&[Right::Session]), None, a, t0 + 20 * 86_400).unwrap();
        let g = s.grant("st1", g1).unwrap().unwrap();
        assert_eq!((g.sent_at, g.invite_expires_at()), (t0, Some(t0 + INVITE_SECS)));
        // Remplacée, pas doublée : mêmes numéro et adresse, nouveaux droits, envoyée de nouveau.
        assert_eq!(s.grant_invite("st1", "c@exemple.org", &rights(&[Right::Share]), None, a, t0 + 60).unwrap(), g1);
        let g = s.grant("st1", g1).unwrap().unwrap();
        assert_eq!((g.rights.clone(), g.sent_at, s.grants_of("st1").unwrap().len()), (rights(&[Right::Share]), t0 + 60, 1));
        // 31 jours plus tard, C vérifie son adresse : seule l'invitation encore valable passe ; l'autre reste.
        let c = s.create_account("c@exemple.org", "C", "h", "fr", None, t0).unwrap().unwrap();
        let later = t0 + 31 * 86_400;
        assert_eq!(s.claim_invitations(c, later).unwrap(), 1);
        assert!(s.granted_rights(c, "st1", later).unwrap().is_empty(), "expirée : pas reprise");
        assert_eq!(s.granted_rights(c, "st2", later).unwrap(), rights(&[Right::Session]));
        assert!(matches!(&s.grant("st1", g1).unwrap().unwrap().subject, Subject::Invite { email } if email == "c@exemple.org"), "toujours listée");
        // Renvoyer : 30 jours de nouveau, une fois par heure ; une personne ne se renvoie pas.
        assert_eq!(s.resend_grant_invite("st1", g1, later).unwrap(), Resend::Done("c@exemple.org".into()));
        assert_eq!(s.resend_grant_invite("st1", g1, later + RESEND_GAP_SECS - 1).unwrap(), Resend::TooSoon);
        assert_eq!(s.resend_grant_invite("st2", g1, later + RESEND_GAP_SECS).unwrap(), Resend::Missing, "pas sur cet ordinateur");
        assert_eq!(s.resend_grant_invite("st1", g1, later + RESEND_GAP_SECS).unwrap(), Resend::Done("c@exemple.org".into()));
        assert_eq!(s.grant("st1", g1).unwrap().unwrap().sent_at, later + RESEND_GAP_SECS);
        let person = s.grants_of("st2").unwrap()[0].id;
        assert_eq!(s.resend_grant_invite("st2", person, later + 2 * RESEND_GAP_SECS).unwrap(), Resend::Missing);
        assert_eq!(s.claim_invitations(c, later + RESEND_GAP_SECS).unwrap(), 1, "renvoyée : elle passe");
        assert_eq!(s.granted_rights(c, "st1", later + RESEND_GAP_SECS).unwrap(), rights(&[Right::Share]));
        // Une invitation expirée de la même adresse part quand on donne le droit au compte.
        s.grant_invite("st1", "d@exemple.org", &rights(&[Right::Lend]), None, a, t0).unwrap();
        let d = s.create_account("d@exemple.org", "D", "h", "fr", Some(later), later).unwrap().unwrap();
        s.grant_person("st1", d, &rights(&[Right::Session]), None, a, later).unwrap();
        assert!(s.grants_of("st1").unwrap().iter().all(|g| !matches!(g.subject, Subject::Invite { .. })));
    }

    #[test]
    fn personnes_connues_et_pas_d_inconnu() {
        let s = Store::memory(0).unwrap();
        let a = s.create_account("a@exemple.org", "Ana", "h", "fr", Some(0), 0).unwrap().unwrap();
        let b = s.create_account("b@exemple.org", "Bob", "h", "fr", Some(0), 0).unwrap().unwrap();
        let c = s.create_account("c@exemple.org", "Cléo", "h", "fr", Some(0), 0).unwrap().unwrap();
        let x = s.create_account("x@exemple.org", "Inconnu", "h", "fr", Some(0), 0).unwrap().unwrap();
        let org = s.create_org("Famille", super::super::orgs::Kind::Family, a, 0).unwrap();
        s.set_member(org.id, b, super::super::orgs::Role::Member, 0).unwrap();
        s.invite_member(org.id, "paul@exemple.org", super::super::orgs::Role::Member, a, 0).unwrap();
        s.attach_station("st1", "PC", a, a, 0).unwrap();
        s.grant_person("st1", c, &rights(&[Right::Session]), None, a, 0).unwrap();
        s.grant_invite("st1", "sam@exemple.org", &rights(&[Right::Session]), None, a, 0).unwrap();
        // L'inconnu a son propre ordinateur, ouvert à Bob : Ana ne le voit pas.
        s.attach_station("st9", "Autre", x, x, 0).unwrap();
        s.grant_person("st9", b, &rights(&[Right::Session]), None, x, 0).unwrap();
        let known = s.known_people(a).unwrap();
        let emails: Vec<&str> = known.iter().map(|(_, e)| e.as_str()).collect();
        assert_eq!(emails, vec!["b@exemple.org", "c@exemple.org", "paul@exemple.org", "sam@exemple.org"], "les noms d'abord, puis les adresses seules");
        assert_eq!(known[0].0, "Bob");
        // Bob : sa famille (Ana, l'invitation de Paul), pas l'inconnu qui lui a ouvert un ordinateur.
        let emails: Vec<String> = s.known_people(b).unwrap().into_iter().map(|(_, e)| e).collect();
        assert_eq!(emails, vec!["a@exemple.org".to_string(), "paul@exemple.org".to_string()]);
        // L'inconnu connaît Bob (il le lui a ouvert), pas Ana.
        let emails: Vec<String> = s.known_people(x).unwrap().into_iter().map(|(_, e)| e).collect();
        assert_eq!(emails, vec!["b@exemple.org".to_string()]);
    }

    #[test]
    fn double_authentification_totp_ou_passkey() {
        let s = Store::memory(0).unwrap();
        let a = s.create_account("a@exemple.org", "A", "h", "fr", Some(0), 0).unwrap().unwrap();
        assert!(!s.two_factor(a).unwrap());
        s.set_pending_totp(a, b"x").unwrap();
        assert!(!s.two_factor(a).unwrap(), "en attente : pas encore");
        s.activate_totp(a, 1, 10).unwrap();
        assert!(s.two_factor(a).unwrap());
        s.delete_totp(a).unwrap();
        let key = super::super::store::NewPasskey { credential: b"c".to_vec(), public_key: b"k".to_vec(), alg: -7, counter: 0 };
        s.add_passkey(a, &key, "Clé", "", 20).unwrap();
        assert!(s.two_factor(a).unwrap());
    }

    #[test]
    fn une_invitation_s_ajoute_aux_droits_deja_la() {
        // REL-30 : Léa a Regarder ; on l'invite par adresse avec Session avant qu'elle ne la vérifie.
        let s = Store::memory(0).unwrap();
        let a = s.create_account("a@exemple.org", "A", "h", "fr", Some(0), 0).unwrap().unwrap();
        let b = s.create_account("lea@exemple.org", "Léa", "h", "fr", Some(0), 0).unwrap().unwrap();
        s.attach_station("st1", "PC", a, a, 10).unwrap();
        s.grant_person("st1", b, &rights(&[Right::View]), None, a, 10).unwrap();
        s.grant_invite("st1", "lea@exemple.org", &rights(&[Right::Session]), Some(500), a, 20).unwrap();
        assert_eq!(s.claim_invitations(b, 30).unwrap(), 1);
        assert_eq!(s.granted_rights(b, "st1", 40).unwrap(), rights(&[Right::View, Right::Session]));
        assert_eq!(s.granted_rights(b, "st1", 600).unwrap(), rights(&[Right::View]), "Session garde son échéance");
        assert!(s.grants_of("st1").unwrap().iter().all(|g| !matches!(g.subject, Subject::Invite { .. })), "l'invitation est partie");
    }
}
