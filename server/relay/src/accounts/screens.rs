//! L'écran d'un ordinateur dans un navigateur, côté relais (docs/ouvrir-dans-le-navigateur.md) : ce
//! que la Station dit de son écran, le jeton d'écran donné à un navigateur, et la réponse à la Station
//! qui redemande si chaque session vaut encore.
//!
//! - **Une ouverture est gardée** (table `screens`, sans numéro de version : un relais plus ancien
//!   rouvre la base) avec le compte, le navigateur et la session web qui l'a demandée. La session
//!   fermée, sa ligne le dit : l'écran finit, et la personne apprend qu'elle doit se reconnecter.
//! - **Tout est relu à chaque demande** ([`Accounts::screen_renew`]) : la session web, le compte, ses
//!   droits sur l'ordinateur, sa double authentification. Une base qui ne répond pas donne une erreur,
//!   jamais « rien » : « rien » finit la session.
//! - **La Station est prévenue** ([`Accounts::screens_watch`]) quand une réponse déjà donnée changerait,
//!   quelle qu'en soit la cause, la ligne de commande comprise. Une échéance n'écrit rien : elle est dans
//!   le jeton, et la Station coupe à l'heure.

use std::collections::HashMap;
use std::sync::Mutex;

use anyhow::Result;
use kybernow_tunnel::access::{Names, Right, Rights};
use kybernow_tunnel::msg::{ErrorCode, Msg, PersonWithRight, SIGNED_OUT, ScreenAnswer, ScreenAsk, ScreenStatus, mark_of, tell_apart};
use kybernow_tunnel::screen::{self, Aim, ScreenClaims, screen_rights};
use rusqlite::{OptionalExtension, params};
use serde_json::json;

use super::Accounts;
use super::people::live_rights;
use super::stations::StationRow;
use super::store::{Account, Store};

/// Voir `EXTRA_TABLES` de [`super::store`]. `id` : le `nonce` de la Station, qui nomme la session d'écran.
pub const TABLE: &str = r#"
    CREATE TABLE IF NOT EXISTS screens (
        id TEXT PRIMARY KEY,
        station TEXT NOT NULL,
        account INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
        session INTEGER REFERENCES sessions(id) ON DELETE SET NULL,
        browser TEXT NOT NULL,
        device TEXT NOT NULL,
        ip TEXT,
        created_at INTEGER NOT NULL,
        opened_at INTEGER
    );
    CREATE INDEX IF NOT EXISTS screens_session ON screens(session);
    CREATE INDEX IF NOT EXISTS screens_account ON screens(account);
"#;

/// Une ouverture sans suite est oubliée après ce temps : jeton et clé tiennent en moins de 5 minutes.
const UNOPENED_SECS: i64 = 15 * 60;
/// Ouvertures sans suite gardées par compte : au-delà, celles qui ne peuvent plus aboutir s'en vont.
const MAX_UNOPENED: usize = 20;
/// Une ouverture peut encore aboutir pendant ce temps : elle garde sa place, quoi qu'il en arrive d'autres.
const OPENING_SECS: i64 = 5 * 60;
/// Une session d'écran dure 8 heures au plus (la Station y veille) ; sa ligne, un peu plus.
const OPENED_SECS: i64 = 9 * 3600;
/// Une session que la Station ne redemande plus depuis ce temps est finie.
const LIVE_SECS: i64 = 3 * 60;
/// Sessions dans une demande, au plus : la Station en tient 16.
const MAX_ASKED: usize = 64;
/// Personnes données à la Station, au plus (une trame de 64 Ko).
const MAX_PEOPLE: usize = 150;
/// Personnes dont les droits sont lus pour cette liste, au plus : le propriétaire et ceux à qui
/// l'ordinateur est ouvert en propre d'abord, puis qui gère l'équipe, puis les autres, par nom.
const MAX_CANDIDATES: usize = 300;

/// Une ouverture demandée par un navigateur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenRow {
    pub id: String,
    pub station: String,
    pub account: i64,
    /// La session web qui l'a demandée ; `None` : elle est finie.
    pub session: Option<i64>,
    pub browser: String,
    pub device: String,
    pub ip: Option<String>,
    pub opened_at: Option<i64>,
}

/// Ce que ce compte voit de l'écran d'un ordinateur : jamais qui s'en sert.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenView {
    /// Le droit le plus fort : ouvrir, sinon regarder, sinon rejoindre.
    pub right: Right,
    pub status: ScreenStatus,
}

/// Pourquoi l'écran ne s'ouvre pas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Closed {
    /// Aucun droit d'écran, ou ordinateur inconnu : rien de plus n'est dit.
    NoRight,
    /// Ce compte gère l'équipe, mais sa double authentification manque.
    TwoFactor,
    Offline,
    /// La Station n'annonce pas cette ouverture.
    TooOld,
    /// « Accès hors de chez vous » ou les comptes sont coupés sur l'ordinateur.
    Off,
    Suspended,
    NoCertificate,
    /// Ce compte n'a pas de clé, ou personne n'en a.
    NoKey,
    /// Prêté : personne ne l'ouvre ni ne le regarde d'ici (docs/comptes.md, « Regarder »).
    Lent,
    /// La base ne répond pas.
    Failed,
}

/// L'état de la base : les écritures des autres programmes, et celles d'ici.
type Stamp = (i64, i64);
/// Quand finit chaque droit qui a une échéance.
type Ends = Vec<(Right, i64)>;

/// Ce que vaut une session d'écran.
enum Checked {
    /// Elle continue, avec ces droits.
    Good(Box<(ScreenRow, Account, Rights, Ends)>),
    /// La session web qui l'avait ouverte est finie.
    SignedOut,
    No,
}

impl Checked {
    /// Ce qu'elle permet, et jusqu'à quand.
    fn allows(&self) -> Option<(&Rights, &Ends)> {
        match self {
            Checked::Good(g) => Some((&g.2, &g.3)),
            _ => None,
        }
    }
}

/// Une Station, et la session d'écran qu'elle redemande.
type Asked = (String, ScreenAsk);

/// Les sessions d'écran en cours, d'après les demandes de la Station ; en mémoire.
#[derive(Default)]
pub struct Screens {
    live: Mutex<HashMap<String, Live>>,
    /// L'état de la base au dernier passage de [`Accounts::screens_watch`].
    stamp: Mutex<Option<Stamp>>,
}

struct Live {
    ask: ScreenAsk,
    station: String,
    /// La dernière réponse : ses droits, et leurs échéances.
    rights: Rights,
    ends: Ends,
    at: i64,
}

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<ScreenRow> {
    Ok(ScreenRow { id: r.get(0)?, station: r.get(1)?, account: r.get(2)?, session: r.get(3)?, browser: r.get(4)?, device: r.get(5)?, ip: r.get(6)?, opened_at: r.get(7)? })
}

impl Store {
    /// Garde une ouverture. Faux : ce `nonce` a déjà servi à un autre compte, une autre session ou un autre ordinateur.
    pub fn add_screen(&self, s: &ScreenRow, now: i64) -> Result<bool> {
        self.conn.execute(
            "DELETE FROM screens WHERE account = ?1 AND opened_at IS NULL AND created_at <= ?3 AND rowid NOT IN
             (SELECT rowid FROM screens WHERE account = ?1 AND opened_at IS NULL ORDER BY rowid DESC LIMIT ?2)",
            params![s.account, MAX_UNOPENED - 1, now - OPENING_SECS],
        )?;
        self.conn.execute(
            "INSERT INTO screens (id, station, account, session, browser, device, ip, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) ON CONFLICT(id) DO NOTHING",
            params![s.id, s.station, s.account, s.session, s.browser, s.device, s.ip, now],
        )?;
        let kept = self.screen(&s.id)?;
        Ok(kept.is_some_and(|k| (&k.station, k.account, k.session, &k.browser) == (&s.station, s.account, s.session, &s.browser) && k.opened_at.is_none()))
    }

    pub fn screen(&self, id: &str) -> Result<Option<ScreenRow>> {
        Ok(self.conn.query_row("SELECT id, station, account, session, browser, device, ip, opened_at FROM screens WHERE id = ?1", [id], row).optional()?)
    }

    /// Cette ouverture a abouti ; vrai la première fois.
    fn screen_opened(&self, id: &str, now: i64) -> Result<bool> {
        Ok(self.conn.execute("UPDATE screens SET opened_at = ?2 WHERE id = ?1 AND opened_at IS NULL", params![id, now])? == 1)
    }

    pub(super) fn sweep_screens(&self, now: i64) -> Result<()> {
        self.conn.execute(
            "DELETE FROM screens WHERE (opened_at IS NULL AND created_at <= ?1) OR opened_at <= ?2",
            params![now - UNOPENED_SECS, now - OPENED_SECS],
        )?;
        Ok(())
    }

    /// Ceux qui peuvent avoir un droit sur cet ordinateur : lui-même, son équipe, et à qui il est ouvert ;
    /// un de plus que [`MAX_CANDIDATES`] quand il y en a trop.
    fn screen_candidates(&self, station: &str) -> Result<Vec<i64>> {
        let mut stmt = self.conn.prepare(
            "SELECT a.id FROM (
                 SELECT account, 0 AS rank FROM stations WHERE id = ?1 AND account IS NOT NULL
                 UNION ALL SELECT account, 0 FROM grants WHERE station = ?1 AND account IS NOT NULL
                 UNION ALL SELECT m.account, CASE m.role WHEN 'member' THEN 2 ELSE 1 END FROM org_members m JOIN stations s ON s.org = m.org WHERE s.id = ?1
                 UNION ALL SELECT m.account, 2 FROM org_members m JOIN grants g ON g.org = m.org AND g.grp IS NULL WHERE g.station = ?1
                 UNION ALL SELECT gm.account, 2 FROM group_members gm JOIN grants g ON g.grp = gm.grp WHERE g.station = ?1
                 UNION ALL SELECT gg.account, 0 FROM group_grants gg JOIN station_group_members s ON s.sgroup = gg.sgroup WHERE s.station = ?1 AND gg.account IS NOT NULL
                 UNION ALL SELECT m.account, 2 FROM org_members m JOIN group_grants gg ON gg.org = m.org JOIN station_group_members s ON s.sgroup = gg.sgroup WHERE s.station = ?1
                 UNION ALL SELECT gm.account, 2 FROM group_members gm JOIN group_grants gg ON gg.grp = gm.grp JOIN station_group_members s ON s.sgroup = gg.sgroup WHERE s.station = ?1
             ) c JOIN accounts a ON a.id = c.account
             WHERE a.verified_at IS NOT NULL AND a.suspended_at IS NULL AND a.deleted_at IS NULL
             GROUP BY a.id ORDER BY MIN(c.rank), lower(a.name), a.id LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![station, MAX_CANDIDATES + 1], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Change dès que quelque chose est écrit, ici ou par un autre programme (la ligne de commande).
    fn change_stamp(&self) -> Result<Stamp> {
        Ok((self.conn.query_row("PRAGMA data_version", [], |r| r.get(0))?, self.conn.query_row("SELECT total_changes()", [], |r| r.get(0))?))
    }
}

/// Le droit d'écran le plus fort.
pub(super) fn strongest(rights: &Rights) -> Option<Right> {
    [Right::Session, Right::View, Right::Share].into_iter().find(|r| rights.has(*r))
}

/// Ce que dit une Station de son écran, si cela se lit.
pub fn clean_status(s: Option<ScreenStatus>) -> Option<ScreenStatus> {
    s.filter(|s| s.accounts.as_ref().is_none_or(|l| l.len() <= 64 && l.iter().all(|a| a.len() <= 64)))
        .filter(|s| ["ready", "off", "suspended", "no_certificate", "no_key"].contains(&s.open.as_str()) && ["free", "busy", "lent"].contains(&s.state.as_str()))
}

impl Accounts {
    /// Ce que ce compte voit de l'écran de cet ordinateur : rien sans droit d'écran, ni d'une Station
    /// absente ou qui ne sait pas s'ouvrir ainsi.
    pub fn screen_view(&self, account: &Account, station: &StationRow) -> Option<ScreenView> {
        let right = strongest(&self.rights_on(account, station)?)?;
        let mut status = self.screen_status(account, &station.id)?;
        // Sans nom de bout en bout ici, rien ne s'ouvre, quoi que dise la Station.
        if status.open == "ready" && self.stations.tls_origin(&station.id).is_none() {
            status.open = "no_certificate".into();
        }
        Some(ScreenView { right, status })
    }

    /// L'état de l'écran, tel que ce compte peut le voir : `no_key` quand lui n'a pas de clé, et jamais qui en a.
    fn screen_status(&self, account: &Account, station: &str) -> Option<ScreenStatus> {
        let mut status = self.stations.screen(station)?;
        let keys = status.accounts.take();
        if status.open == "ready" && keys.is_some_and(|k| !k.contains(&self.public_account_id(account.id))) {
            status.open = "no_key".into();
        }
        Some(status)
    }

    /// L'écran peut-il s'ouvrir pour ce compte ? L'ordinateur, ses droits d'écran et l'adresse de la Station.
    pub fn screen_ready(&self, account: &Account, station: &str) -> Result<(StationRow, Rights, String), Closed> {
        let (row, rights) = {
            let db = self.db();
            let failed = |e: anyhow::Error| {
                tracing::warn!("écran : {e:#}");
                Closed::Failed
            };
            let row = db.station(station).map_err(failed)?.ok_or(Closed::NoRight)?;
            let rights = db.standing(account, &row, self.now()).map_err(failed)?.map(|s| screen_rights(&s.rights)).unwrap_or_default();
            if rights.is_empty() {
                let manages = match row.org {
                    Some(org) => db.org_role(org, account.id).map_err(failed)?.is_some_and(|r| r.manages()),
                    None => false,
                };
                return Err(if manages && !db.has_two_factor(account) { Closed::TwoFactor } else { Closed::NoRight });
            }
            (row, rights)
        };
        if !self.stations.online(station) {
            return Err(Closed::Offline);
        }
        let status = self.screen_status(account, station).ok_or(Closed::TooOld)?;
        match status.open.as_str() {
            "ready" => {}
            "suspended" => return Err(Closed::Suspended),
            "no_certificate" => return Err(Closed::NoCertificate),
            "no_key" => return Err(Closed::NoKey),
            _ => return Err(Closed::Off),
        }
        let origin = self.stations.tls_origin(station).ok_or(Closed::NoCertificate)?;
        if status.state == "lent" {
            return Err(Closed::Lent);
        }
        Ok((row, rights, origin))
    }

    fn screen_token(&self, s: &ScreenRow, account: &Account, rights: &Rights, ends: &Ends, aim: Aim) -> String {
        let names = Names { account: account.name.clone(), email: None, device: s.device.clone() };
        let claims = ScreenClaims::issue(&self.relay_name(), &s.station, &self.public_account_id(account.id), &s.browser, aim, rights, names, &s.id, self.now().max(0) as u64)
            .with_ends(ends.iter().map(|(r, end)| (*r, (*end).max(0) as u64)));
        screen::sign(self.stations.keys.signer(), &claims)
    }

    /// Garde cette ouverture et donne son jeton ; `None` : ce `nonce` a déjà servi ailleurs.
    pub fn screen_open(&self, s: &ScreenRow, account: &Account, rights: &Rights) -> Result<Option<String>> {
        let now = self.now();
        let ends = {
            let db = self.db();
            if !db.add_screen(s, now)? {
                return Ok(None);
            }
            match db.station(&s.station)? {
                Some(computer) => db.standing(account, &computer, now)?.map(|s| s.ends).unwrap_or_default(),
                None => Ends::new(),
            }
        };
        Ok(Some(self.screen_token(s, account, rights, &ends, Aim::Open)))
    }

    /// Cette session d'écran vaut-elle encore ? Tout est relu.
    fn screen_check(&self, db: &Store, station: &str, ask: &ScreenAsk) -> Result<Checked> {
        let now = self.now();
        let Some(row) = db.screen(&ask.id)? else { return Ok(Checked::No) };
        if row.station != station || row.browser != ask.browser || self.public_account_id(row.account) != ask.account {
            return Ok(Checked::No);
        }
        let session = match row.session {
            Some(id) => db.session_by_id(id, now)?.filter(|s| s.mfa_done && s.account == row.account),
            None => None,
        };
        let Some(session) = session else { return Ok(Checked::SignedOut) };
        let Some(mut account) = db.account(row.account)?.filter(|a| a.verified() && !a.suspended()) else { return Ok(Checked::No) };
        account.sso_session = session.sso.is_some();
        let Some(computer) = db.station(station)? else { return Ok(Checked::No) };
        let Some(standing) = db.standing(&account, &computer, now)? else { return Ok(Checked::No) };
        let rights = screen_rights(&standing.rights);
        if rights.is_empty() {
            return Ok(Checked::No);
        }
        let ends = standing.ends.into_iter().filter(|(r, _)| rights.has(*r)).collect();
        Ok(Checked::Good(Box::new((row, account, rights, ends))))
    }

    /// `screen_renew` d'une Station : un jeton « continuer » pour chaque session qui vaut encore, rien pour
    /// les autres. Une seule erreur de lecture, et toute la réponse est une erreur : la Station redemandera.
    pub fn screen_renew(&self, station: &str, req: u32, sessions: Vec<ScreenAsk>) -> Msg {
        if sessions.len() > MAX_ASKED {
            return Msg::error(Some(req), ErrorCode::BadRequest, None);
        }
        let mut checked = Vec::new();
        {
            let db = self.db();
            for ask in sessions {
                match self.screen_check(&db, station, &ask) {
                    Ok(found) => checked.push((ask, found)),
                    Err(e) => {
                        tracing::warn!("écran : accès pas relus : {e:#}");
                        return Msg::error(Some(req), ErrorCode::Other, None);
                    }
                }
            }
        }
        let now = self.now();
        let mut answers = Vec::new();
        for (ask, found) in checked {
            let mut live = self.screens.live.lock().unwrap_or_else(|e| e.into_inner());
            let (token, why) = match found {
                Checked::Good(good) => {
                    let (row, account, rights, ends) = *good;
                    live.insert(ask.id.clone(), Live { ask: ask.clone(), station: station.into(), rights: rights.clone(), ends: ends.clone(), at: now });
                    drop(live);
                    self.note_opened(&row, &account);
                    (Some(self.screen_token(&row, &account, &rights, &ends, Aim::Continue)), None)
                }
                over => {
                    live.remove(&ask.id);
                    (None, matches!(over, Checked::SignedOut).then(|| SIGNED_OUT.to_string()))
                }
            };
            answers.push(ScreenAnswer { id: ask.id, token, why });
        }
        Msg::ScreenRenewed { req, sessions: answers }
    }

    /// `screen_opened` d'une Station : la clé a servi, l'écran est ouvert.
    pub fn screen_opened(&self, station: &str, ask: ScreenAsk) {
        let found = self.screen_check(&self.db(), station, &ask);
        match found {
            Ok(Checked::Good(good)) => {
                let (row, account, rights, ends) = *good;
                let live = Live { station: station.into(), rights, ends, at: self.now(), ask };
                self.screens.live.lock().unwrap_or_else(|e| e.into_inner()).insert(live.ask.id.clone(), live);
                self.note_opened(&row, &account);
            }
            // Le droit a changé depuis le jeton : la Station redemande tout de suite, et l'écran finit.
            Ok(_) => {
                tracing::info!(station, "écran : ouverture inconnue, ou qui ne vaut plus");
                self.stations.send(station, Msg::ScreenCheck { account: Some(ask.account) });
            }
            Err(e) => tracing::warn!("écran : ouverture pas notée : {e:#}"),
        }
    }

    /// « Écran ouvert », une fois, au journal du compte et de l'équipe. L'adresse en part après sept
    /// jours, comme les autres ([`Store::sweep`]).
    fn note_opened(&self, s: &ScreenRow, account: &Account) {
        if s.opened_at.is_some() {
            return;
        }
        let now = self.now();
        let db = self.db();
        let note = || -> Result<()> {
            if !db.screen_opened(&s.id, now)? {
                return Ok(());
            }
            db.audit(Some(account.id), "ecran_ouvert", s.ip.as_deref(), now)?;
            if let Some(station) = db.station(&s.station)?
                && let Some(org) = station.org
            {
                db.org_log(org, Some(account), "ecran_ouvert", json!({ "station": station.name, "device": s.device }), s.ip.as_deref(), now)?;
            }
            Ok(())
        };
        if let Err(e) = note() {
            tracing::warn!("écran : ouverture pas notée : {e:#}");
        }
    }

    /// `people` d'une Station : ceux dont le droit ouvre son écran, par nom. La liste se lit devant
    /// l'ordinateur : elle ne nomme que ceux que son propriétaire connaît déjà, ceux à qui l'accès est donné
    /// en propre, et les membres des équipes et familles dont il est. Un accès donné à une autre équipe ne
    /// dit pas qui en fait partie (`partial`). Un compte sans nom reste sans nom : jamais son adresse. Deux
    /// personnes du même nom ont chacune leur repère ([`tell_apart`]), que la page de l'ordinateur montre aussi.
    pub fn screen_people(&self, station: &str, req: u32) -> Msg {
        let list = || -> Result<(Vec<PersonWithRight>, bool)> {
            let now = self.now();
            let db = self.db();
            let Some(computer) = db.station(station)? else { return Ok((Vec::new(), false)) };
            let known: Vec<i64> = match (computer.org, computer.account) {
                (Some(org), _) => vec![org],
                (None, Some(owner)) => db.orgs_of(owner)?.into_iter().map(|(o, _)| o.id).collect(),
                (None, None) => Vec::new(),
            };
            let (mut people, mut candidates) = (Vec::new(), db.screen_candidates(station)?);
            let mut partial = candidates.len() > MAX_CANDIDATES;
            candidates.truncate(MAX_CANDIDATES);
            drop(db);
            for id in candidates {
                // Une personne à la fois : le reste du relais passe entre deux.
                let db = self.db();
                let Some(account) = db.account_at_rest(id)?.filter(|a| a.verified() && !a.suspended()) else { continue };
                let Some(standing) = db.standing(&account, &computer, now)?.filter(|s| !screen_rights(&s.rights).is_empty()) else { continue };
                let shown = standing.by_role || !screen_rights(&live_rights(&db.rights_ends_within(id, station, now, Some(&known))?, now)).is_empty();
                if shown {
                    people.push(PersonWithRight { account: self.public_account_id(id), name: account.name.trim().replace('·', "-") });
                } else {
                    partial = true;
                }
            }
            tell_apart(&mut people);
            people.sort_by_cached_key(|p| p.name.to_lowercase());
            if people.len() > MAX_PEOPLE {
                tracing::info!(station, personnes = people.len(), "écran : liste des personnes écourtée");
                people.truncate(MAX_PEOPLE);
                partial = true;
            }
            Ok((people, partial))
        };
        match list() {
            Ok((people, partial)) => Msg::PeopleList { req, people, partial },
            Err(e) => {
                tracing::warn!("écran : personnes pas lues : {e:#}");
                Msg::error(Some(req), ErrorCode::Other, None)
            }
        }
    }

    /// Le repère de ceux qui ont un homonyme dans cette liste, par identifiant public.
    pub fn screen_marks(&self, station: &str) -> HashMap<String, String> {
        let Msg::PeopleList { people, .. } = self.screen_people(station, 0) else { return HashMap::new() };
        people.into_iter().filter_map(|p| Some((p.account, mark_of(&p.name)?.to_string()))).collect()
    }

    /// Chaque seconde : si la base a changé, une session d'écran dont la réponse ne serait plus la même est
    /// à redemander tout de suite (`screen_check`). Rien à lire quand aucun écran n'est ouvert.
    pub fn screens_watch(&self) {
        let now = self.now();
        let asks: Vec<(String, ScreenAsk, Rights, Ends)> = {
            let mut live = self.screens.live.lock().unwrap_or_else(|e| e.into_inner());
            live.retain(|_, l| now - l.at < LIVE_SECS);
            live.values().map(|l| (l.station.clone(), l.ask.clone(), l.rights.clone(), l.ends.clone())).collect()
        };
        let mut stamp = self.screens.stamp.lock().unwrap_or_else(|e| e.into_inner());
        if asks.is_empty() {
            *stamp = None;
            return;
        }
        let look = || -> Result<Option<(Stamp, Vec<Asked>)>> {
            let db = self.db();
            let current = db.change_stamp()?;
            if *stamp == Some(current) {
                return Ok(None);
            }
            let mut changed = Vec::new();
            for (station, ask, rights, ends) in &asks {
                if self.screen_check(&db, station, ask)?.allows() != Some((rights, ends)) {
                    changed.push((station.clone(), ask.clone()));
                }
            }
            Ok(Some((current, changed)))
        };
        let changed = match look() {
            Ok(Some((current, changed))) => {
                *stamp = Some(current);
                changed
            }
            Ok(None) => return,
            // Pas lu : la Station redemandera d'elle-même ; ici, de nouveau dans une seconde.
            Err(e) => return tracing::warn!("écran : changements pas lus : {e:#}"),
        };
        drop(stamp);
        for (station, ask) in changed {
            // La prochaine demande de la Station la remet, si elle vaut encore.
            self.screens.live.lock().unwrap_or_else(|e| e.into_inner()).remove(&ask.id);
            self.stations.send(&station, Msg::ScreenCheck { account: Some(ask.account) });
        }
    }
}
