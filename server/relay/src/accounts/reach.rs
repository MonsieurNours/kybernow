//! Ce qu'un retrait change vraiment, avant de le faire : par où une personne ouvre encore un
//! ordinateur (son rôle, son équipe, un groupe), et qui perd l'accès qu'elle avait donné.
//!
//! [`Reach`] lit tout en quelques requêtes, quel que soit le nombre d'ordinateurs et de personnes ;
//! les réponses se calculent ensuite en mémoire, avec les règles de [`super::people`] :
//! [`Accounts::standing`](super::Accounts::standing) et [`Store::drop_delegated`].

use std::collections::HashMap;

use anyhow::Result;
use kybernow_tunnel::access::{Right, Rights};

use super::orgs::{Org, Role};
use super::people::{Grant, Subject};
use super::station_groups::GroupGrant;
use super::stations::StationRow;
use super::store::Store;

/// Par où un ordinateur s'ouvre encore, sans accès donné à la personne elle-même.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Way {
    /// Elle est Propriétaire ou Administrateur de l'organisation propriétaire.
    Manages(Org),
    /// Il est ouvert à toute l'organisation.
    Org(Org),
    /// Il est ouvert à l'un de ses groupes.
    Group { org: Org, grp: i64, name: String },
    /// Il est dans un groupe d'ordinateurs ouvert à elle, à son organisation ou à son groupe.
    Computers { org: Org, sgroup: i64, name: String },
}

impl Way {
    pub fn org(&self) -> &Org {
        match self {
            Way::Manages(org) | Way::Org(org) | Way::Group { org, .. } | Way::Computers { org, .. } => org,
        }
    }
}

/// Un compte : ses organisations et ses groupes, sa double authentification.
#[derive(Debug, Clone, Default)]
struct Person {
    orgs: Vec<(Org, Role)>,
    /// `(groupe, organisation)`.
    groups: Vec<(i64, i64)>,
    two_factor: bool,
}

/// Par ordinateur : `(accès, qui l'a donné)`.
type Given = HashMap<String, Vec<(i64, Option<i64>)>>;

/// Les droits donnés sur des ordinateurs, et ce que sont ceux qui les ont reçus.
#[derive(Debug, Default)]
pub struct Reach {
    now: i64,
    grants: HashMap<String, Vec<Grant>>,
    given: Given,
    group_grants: HashMap<String, Vec<GroupGrant>>,
    /// Les organisations propriétaires de ces ordinateurs.
    owners: HashMap<i64, Org>,
    people: HashMap<i64, Person>,
}

impl Reach {
    /// Sept requêtes, ni plus ni moins.
    pub fn load(db: &Store, stations: &[StationRow], now: i64) -> Result<Reach> {
        let ids: Vec<String> = stations.iter().map(|s| s.id.clone()).collect();
        let grants = db.grants_of_many(&ids)?;
        let mut accounts: Vec<i64> = grants.values().flatten().filter_map(|g| if let Subject::Person { account, .. } = g.subject { Some(account) } else { None }).collect();
        accounts.sort_unstable();
        accounts.dedup();
        let mut owners: Vec<i64> = stations.iter().filter_map(|s| s.org).collect();
        owners.sort_unstable();
        owners.dedup();
        let mut people: HashMap<i64, Person> = accounts.iter().map(|a| (*a, Person::default())).collect();
        for (account, org, role) in db.memberships(&accounts)? {
            people.entry(account).or_default().orgs.push((org, role));
        }
        for (account, grp, org) in db.group_memberships(&accounts)? {
            people.entry(account).or_default().groups.push((grp, org));
        }
        for account in db.protected(&accounts)? {
            people.entry(account).or_default().two_factor = true;
        }
        Ok(Reach {
            now,
            given: db.given_by(&ids)?,
            group_grants: db.group_grants_on_many(&ids)?,
            owners: db.orgs_by_id(&owners)?.into_iter().map(|o| (o.id, o)).collect(),
            grants,
            people,
        })
    }

    pub fn grants(&self, station: &str) -> &[Grant] {
        self.grants.get(station).map(Vec::as_slice).unwrap_or_default()
    }

    /// Un accès donné à la personne elle-même sur cet ordinateur (pas une invitation qui attend).
    pub fn direct(&self, station: &str, subject: &Subject) -> bool {
        self.grants(station).iter().any(|g| same(&g.subject, subject))
    }

    /// Ce qui partirait avec le droit de cette personne ([`Store::drop_delegated`]), échu ou non.
    fn dropped(&self, station: &StationRow, account: i64) -> Vec<i64> {
        let given = self.given.get(&station.id).map(Vec::as_slice).unwrap_or_default();
        let grants = self.grants(&station.id);
        let mut chain = vec![account];
        let mut out = Vec::new();
        let mut i = 0;
        while let Some(by) = chain.get(i).copied() {
            i += 1;
            if station.account == Some(by) {
                continue;
            }
            for (id, _) in given.iter().filter(|(_, b)| *b == Some(by)) {
                out.push(*id);
                if let Some(Subject::Person { account: next, .. }) = grants.iter().find(|g| g.id == *id).map(|g| &g.subject)
                    && !chain.contains(next)
                {
                    chain.push(*next);
                }
            }
        }
        out
    }

    /// Les accès que d'autres perdraient avec le sien.
    pub fn delegated(&self, station: &StationRow, account: i64) -> Vec<&Grant> {
        let dropped = self.dropped(station, account);
        let own = |g: &Grant| matches!(g.subject, Subject::Person { account: a, .. } if a == account);
        self.grants(&station.id).iter().filter(|g| dropped.contains(&g.id) && !g.expired(self.now) && !own(g)).collect()
    }

    /// Par où il ouvrira encore cet ordinateur, son accès retiré et ce qu'il avait donné avec. Seul
    /// compte ce qui ouvre vraiment : pas échu, et sans Administrer pour un compte pas protégé.
    pub fn ways(&self, subject: &Subject, station: &StationRow) -> Vec<Way> {
        let owner = station.org.and_then(|o| self.owners.get(&o));
        let group_grants = self.group_grants.get(&station.id).map(Vec::as_slice).unwrap_or_default().iter().filter(|g| !g.expired(self.now));
        let through = |g: &GroupGrant, org: &Org| Way::Computers { org: org.clone(), sgroup: g.sgroup, name: g.group_name.clone() };
        let mut ways = Vec::new();
        let Subject::Person { account, .. } = subject else {
            if let Some(org) = owner {
                ways.extend(group_grants.filter(|g| same(&g.subject, subject)).map(|g| through(g, org)));
            }
            return ways;
        };
        let nobody = Person::default();
        let person = self.people.get(account).unwrap_or(&nobody);
        let opens = |rights: &Rights| rights.iter().any(|r| r != Right::Admin || person.two_factor);
        let member = |org: i64| person.orgs.iter().find(|(o, _)| o.id == org);
        if let Some((org, role)) = station.org.and_then(member)
            && role.manages()
            && person.two_factor
        {
            ways.push(Way::Manages(org.clone()));
        }
        let dropped = self.dropped(station, *account);
        for g in self.grants(&station.id).iter().filter(|g| !g.expired(self.now) && !dropped.contains(&g.id) && opens(&g.rights)) {
            match &g.subject {
                Subject::Org { org, .. } => ways.extend(member(*org).map(|(o, _)| Way::Org(o.clone()))),
                Subject::Group { grp, name, .. } => {
                    let org = person.groups.iter().find(|(id, _)| id == grp).and_then(|(_, org)| member(*org));
                    ways.extend(org.map(|(o, _)| Way::Group { org: o.clone(), grp: *grp, name: name.clone() }));
                }
                _ => {}
            }
        }
        if let Some(org) = owner {
            for g in group_grants.filter(|g| opens(&g.rights)) {
                let inside = match &g.subject {
                    // Un droit donné à un membre ne vaut que tant qu'il l'est.
                    Subject::Person { account: a, .. } => a == account && member(org.id).is_some(),
                    Subject::Org { org, .. } => member(*org).is_some(),
                    Subject::Group { grp, .. } => person.groups.iter().any(|(id, _)| id == grp),
                    Subject::Invite { .. } => false,
                };
                let way = through(g, org);
                if inside && !ways.contains(&way) {
                    ways.push(way);
                }
            }
        }
        ways
    }
}

/// Le même compte, la même organisation, le même groupe.
fn same(a: &Subject, b: &Subject) -> bool {
    match (a, b) {
        (Subject::Person { account: a, .. }, Subject::Person { account: b, .. }) => a == b,
        (Subject::Org { org: a, .. }, Subject::Org { org: b, .. }) => a == b,
        (Subject::Group { grp: a, .. }, Subject::Group { grp: b, .. }) => a == b,
        _ => false,
    }
}

impl Store {
    /// Les organisations de ces comptes, et leur rôle dans chacune.
    fn memberships(&self, accounts: &[i64]) -> Result<Vec<(i64, Org, Role)>> {
        let mut stmt = self.conn.prepare(
            "SELECT m.account, m.role, o.id, o.public_id, o.name, o.created_at, o.kind FROM org_members m JOIN organizations o ON o.id = m.org
             WHERE m.account IN (SELECT value FROM json_each(?1)) ORDER BY o.name COLLATE NOCASE, o.id",
        )?;
        let rows = stmt.query_map([serde_json::to_string(accounts)?], |r| {
            let org = Org { id: r.get(2)?, public_id: r.get(3)?, name: r.get(4)?, created_at: r.get(5)?, kind: super::orgs::Kind::parse(&r.get::<_, String>(6)?) };
            Ok((r.get(0)?, org, Role::parse(&r.get::<_, String>(1)?).unwrap_or(Role::Member)))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn group_memberships(&self, accounts: &[i64]) -> Result<Vec<(i64, i64, i64)>> {
        let mut stmt = self.conn.prepare(
            "SELECT gm.account, gm.grp, g.org FROM group_members gm JOIN org_groups g ON g.id = gm.grp WHERE gm.account IN (SELECT value FROM json_each(?1))",
        )?;
        let rows = stmt.query_map([serde_json::to_string(accounts)?], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Ceux qui ont une double authentification hors de toute session ([`Store::account_at_rest`]) :
    /// une application de codes, une passkey, ou un fournisseur d'identité lié.
    fn protected(&self, accounts: &[i64]) -> Result<Vec<i64>> {
        let mut stmt = self.conn.prepare(
            "SELECT value FROM json_each(?1) WHERE (value NOT IN (SELECT id FROM accounts WHERE passkey_awaited IS NOT NULL)
             AND (value IN (SELECT account FROM totp WHERE activated_at IS NOT NULL) OR value IN (SELECT account FROM passkeys))) OR value IN (SELECT account FROM external_identities)",
        )?;
        let rows = stmt.query_map([serde_json::to_string(accounts)?], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn orgs_by_id(&self, ids: &[i64]) -> Result<Vec<Org>> {
        let mut stmt = self.conn.prepare("SELECT id, public_id, name, created_at, kind FROM organizations WHERE id IN (SELECT value FROM json_each(?1))")?;
        let rows = stmt.query_map([serde_json::to_string(ids)?], |r| {
            Ok(Org { id: r.get(0)?, public_id: r.get(1)?, name: r.get(2)?, created_at: r.get(3)?, kind: super::orgs::Kind::parse(&r.get::<_, String>(4)?) })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Qui a donné chaque accès de ces ordinateurs.
    fn given_by(&self, stations: &[String]) -> Result<Given> {
        let mut stmt = self.conn.prepare("SELECT station, id, invited_by FROM grants WHERE station IN (SELECT value FROM json_each(?1))")?;
        let mut out = Given::new();
        for row in stmt.query_map([serde_json::to_string(stations)?], |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?)))? {
            let (station, id, by) = row?;
            out.entry(station).or_default().push((id, by));
        }
        Ok(out)
    }
}
