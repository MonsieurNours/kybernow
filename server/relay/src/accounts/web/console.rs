//! La console du lot 4 (docs/comptes.md, « Ajouter des personnes ») :
//! « Ordinateurs » (`/compte/ordinateurs`), la page d'un ordinateur
//! (`/compte/ordinateur?id=…`), ajouter une personne par e-mail, ouvrir à une
//! famille, une équipe ou un groupe (lot 5), retirer un accès ; et l'espace du
//! compte (« L'espace du compte ») : le menu, « Personnes », « Familles et
//! équipes », le tour d'accueil.

use kybernow_tunnel::access::{Right, Rights};
use serde_json::json;

use super::super::mail::Message;
use super::super::pages::console::{
    self, AllPeopleView, ComputerCard, ComputersView, Edit, FamiliesView, Granted, Loss, Lowered, Opened, OrgCard, PeopleView, PersonRow, Shell, Still, Start, Welcome, invite_state, people_word, rights_phrase, until_words,
};
use super::super::pages::{Notice, date};
use super::super::people::{Grant, Resend, Subject};
use super::super::reach::{Reach, Way};
use super::super::stations::StationRow;
use super::super::store::Account;
use super::device_pages::sign_in_first;
use super::{Cx, Reply, lang_of, normalize_email};
use crate::pages::{Lang, t};

/// Les ordinateurs dont ce compte gère les accès : les siens, et ceux des familles et équipes qu'il gère.
pub(super) fn managed_stations(cx: &Cx<'_>, account: &Account) -> Vec<StationRow> {
    let visible = cx.acc.db().visible_stations(account.id, cx.now).unwrap_or_default();
    visible.into_iter().filter(|s| cx.acc.can_manage(account, s)).collect()
}

/// Ce que chaque page de l'espace sait de la personne : son nom, si elle gère le relais, « Pour bien démarrer ».
pub(super) fn shell(cx: &Cx<'_>, account: &Account) -> Shell {
    // Les ordinateurs visibles une seule fois (REL-33) : leur nombre, et ceux qu'il gère.
    let visible = cx.acc.db().visible_stations(account.id, cx.now).unwrap_or_default();
    let managed: Vec<StationRow> = visible.into_iter().filter(|s| cx.acc.can_manage(account, s)).collect();
    let db = cx.acc.db();
    let orgs = db.orgs_of(account.id).unwrap_or_default();
    drop(db);
    let people = people_rows(cx, &managed).len();
    let db = cx.acc.db();
    Shell {
        name: account.name.clone(),
        email: account.email.clone(),
        manager: cx.acc.manages_relay(&account.email),
        start: Start {
            protected: db.has_two_factor(account),
            attached: !managed.is_empty(),
            opened: people > 0,
            grouped: !orgs.is_empty(),
            // Membre seulement d'une famille ou d'une équipe, sans ordinateur qu'il gère : les étapes
            // (rattacher, ouvrir, créer) ne sont pas pour lui (retours du 03/12).
            hidden: db.start_hidden(account.id).unwrap_or(false)
                || (managed.is_empty() && !orgs.is_empty() && orgs.iter().all(|(_, role)| *role == crate::accounts::orgs::Role::Member)),
        },
    }
}

/// Les droits cochés d'un formulaire (`session`, `lend`, `share`, `admin`).
pub(super) fn form_rights(cx: &Cx<'_>) -> Rights {
    Right::ALL.into_iter().filter(|r| cx.req.form(r.as_str()) == "1").collect()
}

/// Une date de fin (`2026-12-31`, ou `31/12/2026`) : la fin de ce jour (UTC), à venir ; `Some(None)` : pas de date.
#[cfg(test)]
pub(super) fn parse_until(text: &str, now: i64) -> Option<Option<i64>> {
    parse_until_tz(text, now, 0)
}

/// Le décalage du navigateur (`tz`, minutes, comme `getTimezoneOffset`), borné à [-12 h, +12 h[ ; 0 sans lui.
pub(super) fn tz_of(cx: &Cx<'_>) -> i64 {
    cx.req.form("tz").trim().parse::<i64>().map(|m| m.clamp(-720, 719)).unwrap_or(0)
}

/// La même, à minuit chez la personne (REL-29) : `tz` est son décalage (UTC − heure locale, en minutes).
pub(super) fn parse_until_tz(text: &str, now: i64, tz: i64) -> Option<Option<i64>> {
    let text = text.trim();
    if text.is_empty() {
        return Some(None);
    }
    let parts: Vec<&str> = text.split(['-', '/', '.']).collect();
    let (y, m, d) = match parts.as_slice() {
        [y, m, d] if y.len() == 4 => (y.parse::<i64>().ok()?, m.parse::<i64>().ok()?, d.parse::<i64>().ok()?),
        [d, m, y] if y.len() == 4 => (y.parse::<i64>().ok()?, m.parse::<i64>().ok()?, d.parse::<i64>().ok()?),
        _ => return None,
    };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || !(2000..=9999).contains(&y) {
        return None;
    }
    // Jours depuis 1970 (H. Hinnant, « days_from_civil »).
    let yy = if m <= 2 { y - 1 } else { y };
    let era = yy.div_euclid(400);
    let yoe = yy - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    // Pas de 31 février : la date relue doit être la même.
    if date(Lang::Fr, days * 86_400) != format!("{d:02}/{m:02}/{y}") {
        return None;
    }
    let end = (days + 1) * 86_400 + tz.clamp(-720, 719) * 60;
    (end > now).then_some(Some(end))
}

/// La personne connectée, ou la page de connexion (la page est retenue).
macro_rules! signed_in {
    ($cx:ident) => {
        match $cx.full_session() {
            Some((_, account)) => account,
            None => return sign_in_first($cx),
        }
    };
}
pub(super) use signed_in;

/// « Ouvrir dans le navigateur » et l'état de l'écran, pour qui a un droit dessus.
pub(super) fn later_of(cx: &Cx<'_>, account: &Account, station: &StationRow) -> console::Later {
    cx.acc.screen_view(account, station).map(|s| console::Later::of(cx.lang, &s, cx.now)).unwrap_or_default()
}

/// `GET /compte/ordinateurs` : les siens, ceux qu'on lui a ouverts, ceux de ses organisations.
pub(super) fn computers(cx: Cx<'_>, notice: Option<Notice>) -> Reply {
    let account = signed_in!(cx);
    let acc = cx.acc;
    // La première fois, le tour d'accueil d'abord.
    if notice.is_none() && !acc.db().welcomed(account.id).unwrap_or(true) {
        let q = cx.q();
        return cx.redirect(format!("/compte/bienvenue{q}"));
    }
    let stations = acc.db().visible_stations(account.id, cx.now).unwrap_or_default();
    let invites = acc.db().pending_invites(&account.email, cx.now).map(|l| l.len()).unwrap_or(0);
    let counts = acc.db().grants_of_many(&stations.iter().map(|s| s.id.clone()).collect::<Vec<_>>()).unwrap_or_default();
    // Les siens d'abord, puis ceux de ses familles et équipes, puis ceux qu'on lui a ouverts ; ceux qui sont en ligne avant.
    let mut cards = Vec::new();
    for s in &stations {
        let Some(standing) = acc.standing(&account, s) else { continue };
        let people = counts.get(&s.id).map(Vec::len).unwrap_or(0);
        let owner = if standing.mine { None } else { owner_name(acc, s) };
        let detail = if standing.manage {
            let access = match (people, cx.lang) {
                (0, _) if standing.mine => cx.tr("Vous seul y avez accès", "Only you have access"),
                (0, _) => cx.tr("Ceux qui gèrent seulement", "Only those who manage it"),
                (n, Lang::Fr) => format!("{n} accès donné{}", if n > 1 { "s" } else { "" }),
                (n, Lang::En) => format!("{n} access{} given", if n > 1 { "es" } else { "" }),
            };
            owner.map(|o| format!("{o} · {access}")).unwrap_or(access)
        } else {
            let words = rights_phrase(cx.lang, &standing.rights, true);
            owner.map(|n| t(cx.lang, &format!("De {n} · {words}"), &format!("From {n} · {words}"))).unwrap_or(words)
        };
        let online = acc.stations.online(&s.id);
        let rank = (!online, if standing.mine { 0 } else if s.org.is_some() { 1 } else { 2 });
        cards.push((rank, ComputerCard { id: s.id.clone(), name: s.name.clone(), online, detail, manage: standing.manage, admin: standing.rights.has(Right::Admin), later: later_of(&cx, &account, s) }));
    }
    cards.sort_by_key(|(rank, _)| *rank);
    let mut list: Vec<ComputerCard> = cards.into_iter().map(|(_, card)| card).collect();
    let total = list.len();
    let search: String = cx.req.query("nom").unwrap_or("").trim().chars().take(64).collect();
    if !search.is_empty() {
        let wanted = search.to_lowercase();
        list.retain(|card| format!("{} {}", card.name, card.detail).to_lowercase().contains(&wanted));
    }
    let view = ComputersView { invites, list, total, search, drawn: false, shell: shell(&cx, &account) };
    let page = console::computers(&cx.view(), &view, notice);
    cx.page(200, page)
}

/// À qui un accès est donné : la clé de « Retirer tous ses accès », le picto, le nom, le détail.
fn subject_words(cx: &Cx<'_>, subject: &Subject, sent_at: i64) -> (String, &'static str, String, String) {
    match subject {
        Subject::Person { account, name, email } => (format!("compte:{account}"), "", super::super::store::shown_name(name, email), String::new()),
        Subject::Invite { email } => (format!("adresse:{email}"), "lettre", email.clone(), invite_state(cx.lang, sent_at, cx.now)),
        Subject::Org { org, name, .. } => (format!("org:{org}"), "teams", name.clone(), String::new()),
        Subject::Group { grp, name, org_name, .. } => (format!("groupe:{grp}"), "guests", format!("{org_name} › {name}"), String::new()),
    }
}

/// La clé d'un accès. Une invitation va avec la personne de même adresse qui a déjà un accès à l'un de
/// ces ordinateurs (`people`) ; sinon elle reste à son adresse : la page ne dit pas qu'un compte existe
/// (REL-11).
fn subject_key(cx: &Cx<'_>, people: &[(String, Subject)], g: &Grant) -> (String, &'static str, String, String) {
    if let Subject::Invite { email } = &g.subject
        && let Some((_, person)) = people.iter().find(|(e, _)| e == email)
    {
        return subject_words(cx, person, 0);
    }
    subject_words(cx, &g.subject, g.sent_at)
}

/// Les personnes qui ont un accès, par adresse.
fn known_people<'a>(grants: impl Iterator<Item = &'a Grant>) -> Vec<(String, Subject)> {
    let mut out: Vec<(String, Subject)> = Vec::new();
    for g in grants {
        if let Subject::Person { email, .. } = &g.subject
            && !out.iter().any(|(e, _)| e == email)
        {
            out.push((email.clone(), g.subject.clone()));
        }
    }
    out
}

/// Ceux à qui ces ordinateurs sont ouverts, chacun une fois (« Personnes ») :
/// une personne par son compte, ou par son adresse tant qu'elle n'a pas de
/// compte vérifié ; une famille, une équipe, un groupe.
pub(super) fn people_rows(cx: &Cx<'_>, stations: &[StationRow]) -> Vec<Granted> {
    rows_of(cx, stations, &Reach::load(&cx.acc.db(), stations, cx.now).unwrap_or_default())
}

fn rows_of(cx: &Cx<'_>, stations: &[StationRow], reach: &Reach) -> Vec<Granted> {
    let people = known_people(stations.iter().flat_map(|s| reach.grants(&s.id)));
    let mut rows: Vec<Granted> = Vec::new();
    for s in stations {
        for g in reach.grants(&s.id) {
            let (key, icon, name, detail) = subject_key(cx, &people, g);
            let mut words = rights_phrase(cx.lang, &g.rights, false);
            if g.expired(cx.now) {
                words.push_str(&cx.tr(", terminé", ", ended"));
            } else if let Some(end) = g.expires_at {
                words.push_str(&format!(", {}", until_words(cx.lang, end, cx.now)));
            }
            let computer = Opened { id: s.id.clone(), name: s.name.clone(), words };
            match rows.iter_mut().find(|r| r.key == key) {
                Some(row) if row.computers.iter().any(|c| c.id == computer.id) => {}
                Some(row) => row.computers.push(computer),
                None => rows.push(Granted { key, name, icon, detail, computers: vec![computer], loss: Loss::default() }),
            }
        }
    }
    rows
}

/// `GET /compte/personnes` : ceux à qui il a ouvert ses ordinateurs, chacun une fois.
pub(super) fn all_people(cx: Cx<'_>, notice: Option<Notice>) -> Reply {
    let account = signed_in!(cx);
    let mine = managed_stations(&cx, &account);
    // Les droits, les équipes et les groupes une seule fois, quel que soit le nombre d'ordinateurs.
    let reach = Reach::load(&cx.acc.db(), &mine, cx.now).unwrap_or_default();
    let viewer = Viewer::new(&cx, &account);
    let mut rows = rows_of(&cx, &mine, &reach);
    for row in &mut rows {
        let Some(subject) = subject_of(&row.key, &row.name) else { continue };
        for s in mine.iter().filter(|s| row.computers.iter().any(|c| c.id == s.id)) {
            let loss = loss(&cx, &viewer, &reach, &subject, s);
            row.loss.still.extend(loss.still);
            let others: Vec<String> = loss.others.into_iter().filter(|o| !row.loss.others.contains(o)).collect();
            row.loss.others.extend(others);
        }
    }
    let view = AllPeopleView { rows, computers: mine.into_iter().map(|s| (s.id, s.name)).collect(), shell: shell(&cx, &account) };
    let page = console::all_people(&cx.view(), &view, notice);
    cx.page(200, page)
}

/// À qui va une ligne de « Personnes », d'après sa clé ; une invitation n'ouvre rien : `None`.
fn subject_of(key: &str, name: &str) -> Option<Subject> {
    let (kind, id) = key.split_once(':')?;
    let id: i64 = id.parse().ok()?;
    match kind {
        "compte" => Some(Subject::Person { account: id, name: name.into(), email: String::new() }),
        "org" => Some(Subject::Org { org: id, name: name.into() }),
        "groupe" => Some(Subject::Group { grp: id, name: name.into(), org_name: String::new() }),
        _ => None,
    }
}

/// Celui qui regarde : les organisations dont il est membre, et celles qu'il gère.
struct Viewer {
    member: Vec<i64>,
    manages: Vec<i64>,
}

impl Viewer {
    fn new(cx: &Cx<'_>, account: &Account) -> Viewer {
        let member = cx.acc.db().orgs_of(account.id).unwrap_or_default().into_iter().map(|(o, _)| o.id).collect();
        Viewer { member, manages: cx.acc.managed_orgs(account).into_iter().map(|o| o.id).collect() }
    }
}

/// Par où il ouvre encore cet ordinateur sans accès donné à lui-même, et où le retirer. Une équipe
/// dont celui qui regarde n'est pas membre n'est jamais nommée.
fn still_open(cx: &Cx<'_>, viewer: &Viewer, reach: &Reach, subject: &Subject, station: &StationRow) -> Vec<Still> {
    let q = cx.q();
    let mut out: Vec<Still> = Vec::new();
    for way in reach.ways(subject, station) {
        let org = way.org();
        let member = if let Subject::Person { account, .. } = subject { format!("vue=membres#membre-{account}") } else { "vue=membres".into() };
        let (how, at) = match &way {
            _ if !viewer.member.contains(&org.id) => (cx.tr("par un accès donné à une équipe", "through access given to a team"), String::new()),
            Way::Manages(org) => (t(cx.lang, &format!("par son rôle dans {}", org.name), &format!("through their role in {}", org.name)), member),
            Way::Org(org) => (t(cx.lang, &format!("ouvert à tous les membres de {}", org.name), &format!("open to every member of {}", org.name)), member),
            Way::Group { org, grp, name } => (t(cx.lang, &format!("par le groupe {name} de {}", org.name), &format!("through the {name} group of {}", org.name)), format!("vue=groupes#groupe-{grp}")),
            Way::Computers { org, sgroup, name } => (
                t(cx.lang, &format!("par le groupe d’ordinateurs {name} de {}", org.name), &format!("through the {name} computer group of {}", org.name)),
                format!("vue=ordinateurs#ordinateurs-{sgroup}"),
            ),
        };
        let href = if viewer.manages.contains(&org.id) { format!("/compte/organisation{q}&id={}&{at}", org.public_id) } else { String::new() };
        let still = Still { id: station.id.clone(), computer: station.name.clone(), how, href };
        if !out.contains(&still) {
            out.push(still);
        }
    }
    out
}

/// Les noms de ceux qui perdraient l'accès que cette personne leur a donné.
fn others_of(cx: &Cx<'_>, reach: &Reach, account: i64, station: &StationRow) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for g in reach.delegated(station, account) {
        let name = subject_words(cx, &g.subject, g.sent_at).2;
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// Ceux qui perdraient un accès si ce membre quittait l'organisation à qui sont ces ordinateurs.
pub(super) fn lost_with(cx: &Cx<'_>, reach: &Reach, account: i64, stations: &[StationRow]) -> Vec<String> {
    let member = Subject::Person { account, name: String::new(), email: String::new() };
    let mut out: Vec<String> = Vec::new();
    for s in stations.iter().filter(|s| reach.direct(&s.id, &member)) {
        for name in others_of(cx, reach, account, s) {
            if !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out
}

/// Ce que retirer son accès à cet ordinateur change vraiment. Une invitation qui attend n'ouvre rien :
/// rien n'est calculé, ni dit de la personne.
fn loss(cx: &Cx<'_>, viewer: &Viewer, reach: &Reach, subject: &Subject, station: &StationRow) -> Loss {
    if !reach.direct(&station.id, subject) {
        return Loss::default();
    }
    let others = if let Subject::Person { account, .. } = subject { others_of(cx, reach, *account, station) } else { Vec::new() };
    Loss { still: still_open(cx, viewer, reach, subject, station), others }
}

/// `POST /compte/personnes/retirer` (`qui` : la clé d'une ligne de « Personnes ») : tous ses accès,
/// sur les ordinateurs que ce compte gère, et eux seulement.
pub(super) fn remove_everywhere(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let wanted = cx.req.form("qui").to_string();
    let mine = managed_stations(&cx, &account);
    let viewer = Viewer::new(&cx, &account);
    let reach = Reach::load(&cx.acc.db(), &mine, cx.now).unwrap_or_default();
    let people = known_people(mine.iter().flat_map(|s| reach.grants(&s.id)));
    let mut removed = 0;
    let mut who = String::new();
    // Les ordinateurs où il avait un accès à lui, pas seulement une invitation.
    let mut touched = Vec::new();
    for station in &mine {
        for grant in reach.grants(&station.id) {
            let (key, _, name, _) = subject_key(&cx, &people, grant);
            if key != wanted {
                continue;
            }
            who = name;
            removed += usize::from(remove_grant(&cx, &account, station, grant));
            if !matches!(grant.subject, Subject::Invite { .. }) {
                touched.push(station.clone());
            }
        }
    }
    // Ce qui vient d'une équipe ou d'un groupe reste ouvert : relu après le retrait, et dit.
    let still: Vec<Still> = match subject_of(&wanted, &who) {
        Some(s) if !touched.is_empty() => {
            // Sa double authentification et ses équipes se lisaient par son accès, qui n'est plus là.
            touched.iter().flat_map(|st| still_open(&cx, &viewer, &reach, &s, st)).collect()
        }
        _ => Vec::new(),
    };
    let notice = if still.is_empty() { Notice::AccessRemoved } else { Notice::AccessRemains(who, still) };
    all_people(cx, (removed > 0).then_some(notice))
}

/// `GET /compte/familles` : ses familles et équipes, et comment ça marche.
pub(super) fn families(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let orgs = {
        let db = cx.acc.db();
        db.orgs_of(account.id)
            .unwrap_or_default()
            .into_iter()
            .map(|(o, role)| OrgCard {
                members: db.members(o.id).map(|m| m.len()).unwrap_or(0),
                computers: db.stations_of_org(o.id).map(|s| s.len()).unwrap_or(0),
                id: o.public_id,
                name: o.name,
                kind: o.kind,
                role,
            })
            .collect()
    };
    let view = FamiliesView { orgs, shell: shell(&cx, &account) };
    let page = console::families(&cx.view(), &view);
    cx.page(200, page)
}

/// `GET /compte/bienvenue?etape=…` : le tour d'accueil.
pub(super) fn welcome(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let step = cx.req.query("etape").and_then(|s| s.parse::<u8>().ok()).unwrap_or(0).min(3);
    let computer = managed_stations(&cx, &account).into_iter().next().map(|s| s.name);
    let protected = cx.acc.db().has_two_factor(&account);
    let register = if protected { None } else { cx.registration(&account) };
    let view = Welcome { name: account.name.clone(), protected, register, computer };
    let page = console::welcome(&cx.view(), step, &view);
    cx.page(200, page)
}

/// `POST /compte/bienvenue` : le tour est vu ; `suite` : créer une famille ou une équipe, ou l'espace.
pub(super) fn welcome_done(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let _ = cx.acc.db().set_welcomed(account.id, cx.now);
    let q = cx.q();
    match cx.req.form("suite") {
        "famille" => cx.redirect(format!("/compte/organisations/creer{q}&genre=famille")),
        "equipe" => cx.redirect(format!("/compte/organisations/creer{q}&genre=equipe")),
        "creer" => cx.redirect(format!("/compte/organisations/creer{q}")),
        _ => cx.redirect(format!("/compte/ordinateurs{q}")),
    }
}

/// `POST /compte/demarrer/masquer` : « Pour bien démarrer » ne se montre plus pour ce compte.
pub(super) fn hide_start(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    if let Err(e) = cx.acc.db().hide_start(account.id, cx.now) {
        tracing::warn!("« Pour bien démarrer » : {e:#}");
    }
    let q = cx.q();
    cx.redirect(format!("/compte/ordinateurs{q}"))
}

/// Le nom du propriétaire d'une Station (la personne, ou l'organisation).
fn owner_name(acc: &super::Accounts, s: &StationRow) -> Option<String> {
    let db = acc.db();
    match (s.account, s.org) {
        (Some(a), _) => db.account(a).ok().flatten().map(|a| a.name),
        (None, Some(o)) => db.org(o).ok().flatten().map(|o| o.name),
        _ => None,
    }
}

/// La Station du formulaire ou de la requête (`id`), si ce compte y a un accès.
fn station_of(cx: &Cx<'_>, account: &Account, post: bool) -> Option<StationRow> {
    let id = if post { cx.req.form("id") } else { cx.req.query("id").unwrap_or("") };
    if !kybernow_tunnel::id::is_station_id(id) {
        return None;
    }
    let row = cx.acc.db().station(id).ok().flatten()?;
    cx.acc.standing(account, &row).map(|_| row)
}

pub(super) fn not_found(cx: Cx<'_>) -> Reply {
    let page = crate::pages::not_found(cx.lang);
    cx.page(404, page)
}

/// `GET /compte/ordinateur?id=…` : « Personnes ».
pub(super) fn people(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let Some(station) = station_of(&cx, &account, false) else { return not_found(cx) };
    // `qui=1` : après un rattachement à une famille ou une équipe, ou « Donner l'accès ».
    let ask_who = cx.req.query("qui") == Some("1");
    people_page(cx, &account, &station, None, Kept { ask_who, ..Kept::default() })
}

/// Ce que la page d'un ordinateur garde d'un formulaire : « Ajouter une personne » tel qu'envoyé,
/// le lien d'accès tout juste créé (montré une seule fois), « Créer un lien » tel qu'envoyé.
#[derive(Default)]
pub(super) struct Kept {
    pub form: Option<(String, Rights, String)>,
    /// « Qui peut l'ouvrir ? » à ouvrir d'emblée (ordinateur arrivé dans une famille ou une équipe).
    pub ask_who: bool,
    pub new_link: Option<String>,
    pub link_form: Option<(Rights, i64, String)>,
    /// Des droits à confirmer : Administrer retiré à quelqu'un qui a donné des accès.
    pub confirm: Option<Lowered>,
}

pub(super) fn people_page(cx: Cx<'_>, account: &Account, station: &StationRow, notice: Option<Notice>, kept: Kept) -> Reply {
    let acc = cx.acc;
    let Some(standing) = acc.standing(account, station) else { return not_found(cx) };
    let mut rows = Vec::new();
    let reach = Reach::load(&acc.db(), std::slice::from_ref(station), cx.now).unwrap_or_default();
    let grants = reach.grants(&station.id).to_vec();
    let viewer = Viewer::new(&cx, account);
    let mut losses: Vec<Loss> = grants.iter().map(|g| if standing.manage { loss(&cx, &viewer, &reach, &g.subject, station) } else { Loss::default() }).collect();
    // Les organisations dont il est membre : lui seul peut rouvrir l'ordinateur à elles et à leurs groupes.
    let own_orgs: Vec<super::super::orgs::Org> = acc.db().orgs_of(account.id).unwrap_or_default().into_iter().map(|(o, _)| o).collect();
    // Deux personnes du même nom : leur repère, celui qu'Admin montre en donnant une clé.
    let marks = if standing.manage { acc.screen_marks(&station.id) } else { Default::default() };
    let mark = |account: i64| marks.get(&acc.public_account_id(account)).map(|m| format!(" · {m}")).unwrap_or_default();
    {
        let db = acc.db();
        let everything = |name: String, icon: &'static str, detail: String| PersonRow { grant: None, edit: Edit::No, icon, name, detail, rights: Rights::new(Right::ALL), until: None, loss: Loss::default() };
        match (station.account, station.org) {
            (Some(owner), _) => {
                let name = if owner == account.id { account.display_name() } else { db.account(owner).ok().flatten().map(|a| a.display_name()).unwrap_or_default() };
                rows.push(everything(name, "", format!("{}{}", cx.tr("Propriétaire : tout", "Owner: everything"), mark(owner))));
            }
            (None, Some(org)) => {
                let org = db.org(org).ok().flatten();
                let icon = if org.as_ref().is_some_and(|o| o.kind == super::super::orgs::Kind::Family) { "home" } else { "teams" };
                rows.push(everything(org.map(|o| o.name).unwrap_or_default(), icon, cx.tr("Propriétaires et administrateurs : tout", "Owners and administrators: everything")));
            }
            _ => {}
        }
        let detail_of = |rights: &Rights, until: Option<i64>, expired: bool| {
            let mut words = rights_phrase(cx.lang, rights, true);
            if expired {
                words.push_str(&cx.tr(", terminé", ", ended"));
            } else if let Some(end) = until {
                words.push_str(&format!(", {}", until_words(cx.lang, end, cx.now)));
            }
            words
        };
        for (g, loss) in grants.into_iter().zip(losses.drain(..)) {
            let (_, mut icon, name, state) = subject_words(&cx, &g.subject, g.sent_at);
            let mut detail = if state.is_empty() { detail_of(&g.rights, g.expires_at, g.expired(cx.now)) } else { state };
            if let Subject::Person { account, .. } = &g.subject {
                detail.push_str(&mark(*account));
            }
            let edit = match &g.subject {
                Subject::Person { email, .. } => Edit::Person(email.clone()),
                Subject::Invite { .. } => Edit::Invite(g.sent_at + super::super::people::INVITE_SECS),
                Subject::Org { org, .. } => {
                    let row = db.org(*org).ok().flatten();
                    if row.as_ref().is_some_and(|o| o.kind == super::super::orgs::Kind::Family) {
                        icon = "home";
                    }
                    let people = db.members(*org).map(|m| m.len()).unwrap_or(0);
                    detail.push_str(&format!(" · {}", people_word(cx.lang, people)));
                    Edit::Target(own_orgs.iter().find(|o| o.id == *org).map(|o| o.public_id.clone()).unwrap_or_default())
                }
                Subject::Group { grp, .. } => {
                    let org = own_orgs.iter().find(|o| db.group_name(o.id, *grp).ok().flatten().is_some());
                    Edit::Target(org.map(|o| format!("{}:{grp}", o.public_id)).unwrap_or_default())
                }
            };
            rows.push(PersonRow { grant: Some(g.id), edit, icon, name, detail, rights: g.rights.clone(), until: g.expires_at, loss });
        }
        // Les droits venus d'un groupe d'ordinateurs : ils se changent sur le groupe.
        for g in db.group_grants_on(&station.id).unwrap_or_default() {
            let (_, icon, name, _) = subject_words(&cx, &g.subject, 0);
            let detail = format!(
                "{} · {}",
                detail_of(&g.rights, g.expires_at, g.expired(cx.now)),
                t(cx.lang, &format!("par le groupe {}", g.group_name), &format!("through the {} group", g.group_name)),
            );
            rows.push(PersonRow { grant: None, edit: Edit::No, icon, name, detail, rights: g.rights.clone(), until: g.expires_at, loss: Loss::default() });
        }
    }
    // Ouvrir à : les organisations dont il est membre, et leurs groupes.
    let targets = if standing.manage {
        let db = acc.db();
        let mut list = Vec::new();
        // Toute la famille ou l'équipe propriétaire comprise : ses Membres n'y ont accès que si on le leur
        // ouvre (docs/comptes.md, « Qui peut ouvrir un ordinateur de la famille ou de l'équipe »).
        for (org, _) in db.orgs_of(account.id).unwrap_or_default() {
            list.push((org.public_id.clone(), org.everyone(cx.lang)));
            for g in db.groups(org.id).unwrap_or_default() {
                list.push((format!("{}:{}", org.public_id, g.id), format!("{} › {}", org.name, g.name)));
            }
        }
        list
    } else {
        Vec::new()
    };
    // La base n'est pas gardée pendant la construction de la vue (`shell` la prend aussi).
    let links = if standing.manage { acc.db().access_links(&station.id, 20).unwrap_or_default() } else { Vec::new() };
    let known = if standing.manage { acc.db().known_people(account.id).unwrap_or_default() } else { Vec::new() };
    // « Déplacer… » : vers « Moi » et les familles et équipes qu'il gère (docs/comptes.md, « Déplacer un ordinateur »).
    let moves: Vec<(String, String)> = acc
        .move_destinations(account, station)
        .into_iter()
        .map(|d| match d {
            super::super::moves::Dest::Me => ("moi".to_string(), cx.tr("Moi", "Me")),
            super::super::moves::Dest::Org(o) => (o.public_id, o.name),
        })
        .collect();
    let web = later_of(&cx, account, station).web;
    // Un bouton n'est jamais mort : à sa place, pourquoi, et que faire.
    let no_web = if web.is_some() || !acc.stations.online(&station.id) { String::new() } else { super::screen_pages::why_not(&cx, account, station) };
    let view = PeopleView {
        confirm: kept.confirm,
        id: station.id.clone(),
        name: station.name.clone(),
        online: acc.stations.online(&station.id),
        rows,
        detail: if standing.manage { String::new() } else { cx.tr("Ouvert pour vous", "Opened for you") },
        manage: standing.manage,
        shared: station.org.is_some(),
        // Un Propriétaire de l'équipe seulement, pas un Administrateur (REL-12).
        can_detach: station.account == Some(account.id)
            || (acc.org_manager(account, station.org) && station.org.is_some_and(|o| acc.db().org_role(o, account.id).ok().flatten() == Some(super::super::orgs::Role::Owner))),
        my_rights: standing.rights.clone(),
        admin_needs_2fa: standing.admin_needs_2fa,
        targets,
        form: kept.form.unwrap_or_else(|| (String::new(), Rights::new([Right::Session]), String::new())),
        admin: standing.rights.has(Right::Admin),
        links,
        new_link: kept.new_link,
        link_open: kept.link_form.is_some(),
        link_form: kept.link_form.unwrap_or_else(|| (Rights::new([Right::Session]), 7, String::new())),
        known,
        moves,
        ask_who: if kept.ask_who && standing.manage {
            station.org.and_then(|o| acc.db().org(o).ok().flatten()).map(|o| (o.name, o.kind))
        } else {
            None
        },
        now: cx.now,
        shell: shell(&cx, account),
        web,
        no_web,
    };
    let page = console::people(&cx.view(), &view, notice);
    cx.page(200, page)
}

/// L'échéance de ce que ce compte donne (REL-02) : `None` s'il donne des droits qu'il n'a pas ;
/// sinon `until`, ramenée pour un délégué (droit Administrer reçu) à l'échéance de ses propres droits.
pub(super) fn bounded(cx: &Cx<'_>, account: &Account, station: &StationRow, rights: &Rights, until: Option<i64>) -> Option<Option<i64>> {
    match cx.acc.delegable(account, station) {
        None => Some(until),
        Some(own) => super::super::people::bound_delegation(&own, rights, until),
    }
}

/// `GET/POST /compte/invitations` : les invitations reçues ; `type`, `id`, `action` (`accepter`, `refuser`) (REL-11).
pub(super) fn invitations(cx: Cx<'_>, post: bool) -> Reply {
    let account = signed_in!(cx);
    let acc = cx.acc;
    let mut notice = None;
    if post {
        let (kind, id) = (cx.req.form("type").to_string(), cx.req.form("id").parse::<i64>().unwrap_or(0));
        let done = match cx.req.form("action") {
            "accepter" => acc.db().accept_invite(account.id, &account.email, &kind, id, cx.now).map(|ok| ok.then_some(Notice::InviteAccepted)),
            "refuser" => acc.db().decline_invite(&account.email, &kind, id).map(|ok| ok.then_some(Notice::InviteDeclined)),
            _ => Ok(None),
        };
        match done {
            Ok(n) => notice = n,
            Err(e) => {
                tracing::warn!("invitation : {e:#}");
                return cx.failed();
            }
        }
        if let Some(n) = &notice {
            cx.audit(Some(account.id), if *n == Notice::InviteAccepted { "invitation_acceptee" } else { "invitation_refusee" });
        }
    }
    let list = acc.db().pending_invites(&account.email, cx.now).unwrap_or_default();
    let page = super::super::pages::console::invitations(&cx.view(), &shell(&cx, &account), &list, notice);
    cx.page(200, page)
}

/// La Station d'un formulaire de gestion : il faut gérer ses accès.
pub(super) fn managed_station(cx: &Cx<'_>, account: &Account) -> Option<StationRow> {
    station_of(cx, account, true).filter(|s| cx.acc.can_manage(account, s))
}

/// Une ligne au journal de l'organisation propriétaire, s'il y en a une.
pub(super) fn log_rights(cx: &Cx<'_>, account: &Account, station: &StationRow, kind: &str, to: &str, rights: &Rights) {
    if let Some(org) = station.org {
        let detail = json!({ "station": station.name, "to": to, "rights": super::super::people::rights_text(rights) });
        let _ = cx.acc.db().org_log(org, Some(account), kind, detail, Some(&cx.ip()), cx.now);
    }
}

/// `POST /compte/ordinateur/ajouter` : ajouter une personne par son adresse.
pub(super) fn add(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let acc = cx.acc;
    let Some(station) = managed_station(&cx, &account) else { return not_found(cx) };
    let typed = cx.req.form("email").trim().to_string();
    let rights = form_rights(&cx);
    let until_text = cx.req.form("fin").to_string();
    let form = Some((typed.clone(), rights.clone(), until_text.clone()));
    let Some(email) = normalize_email(&typed) else {
        return people_page(cx, &account, &station, Some(Notice::BadEmail), Kept { form, ..Kept::default() });
    };
    if rights.is_empty() {
        return people_page(cx, &account, &station, Some(Notice::NoRights), Kept { form, ..Kept::default() });
    }
    let Some(until) = parse_until_tz(&until_text, cx.now, tz_of(&cx)) else {
        return people_page(cx, &account, &station, Some(Notice::BadDate), Kept { form, ..Kept::default() });
    };
    // Qui a reçu Administrer ne donne que ses droits, jusqu'à leur échéance (REL-02).
    let Some(until) = bounded(&cx, &account, &station, &rights, until) else {
        return people_page(cx, &account, &station, Some(Notice::NotAllowed), Kept { form, ..Kept::default() });
    };
    // Pas à soi, ni au propriétaire.
    if email == account.email {
        return people_page(cx, &account, &station, Some(Notice::NotAllowed), Kept { form, ..Kept::default() });
    }
    let target = acc.db().account_by_email(&email).ok().flatten().filter(|a| a.verified());
    if target.as_ref().is_some_and(|t| station.account == Some(t.id)) {
        return people_page(cx, &account, &station, Some(Notice::NotAllowed), Kept { form, ..Kept::default() });
    }
    if let Err(n) = cx.invite_limit(&account) {
        let mut r = people_page(cx, &account, &station, Some(n), Kept::default());
        r.status = 429;
        return r;
    }
    // Déjà là ? Une personne qui a déjà un accès à cet ordinateur : ses droits changent ; une
    // invitation en attente pour la même adresse : remplacée (docs/comptes.md, « Ajouter quelqu'un »).
    let before = target.as_ref().and_then(|t| {
        acc.db().grants_of(&station.id).unwrap_or_default().into_iter().find(|g| matches!(g.subject, Subject::Person { account, .. } if account == t.id))
    });
    let had_access = before.is_some();
    let more = before.is_some_and(|g| {
        g.expired(cx.now) || rights.iter().any(|r| !g.rights.has(r)) || g.expires_at.is_some_and(|old| until.is_none_or(|new| new > old))
    });
    // Administrer s'en va : ce qu'elle a donné aussi (REL-02). La page le dit et demande de confirmer.
    if let Some(t) = &target
        && had_access
        && !rights.has(Right::Admin)
        && cx.req.form("confirme") != "1"
    {
        let reach = Reach::load(&acc.db(), std::slice::from_ref(&station), cx.now).unwrap_or_default();
        let others = others_of(&cx, &reach, t.id, &station);
        if !others.is_empty() {
            let confirm = Some(Lowered { name: t.display_name(), email, rights, until: until_text, tz: tz_of(&cx), others });
            return people_page(cx, &account, &station, None, Kept { confirm, ..Kept::default() });
        }
    }
    // Une personne qui a déjà un accès : ses droits changent. Sinon une invitation, qu'un compte
    // accepte dans son espace, et la même réponse qu'il y ait un compte ou non (REL-11).
    let done = match &target {
        Some(t) if had_access => acc.db().grant_person(&station.id, t.id, &rights, until, account.id, cx.now),
        _ => acc.db().grant_invite(&station.id, &email, &rights, until, account.id, cx.now).map(|_| 0),
    };
    if let Err(e) = done {
        tracing::warn!("ajout d’une personne : {e:#}");
        return cx.failed();
    }
    // Ses droits changent et Administrer n'y est plus : ce qu'elle a donné part avec (REL-02).
    if let Some(t) = &target
        && had_access
        && !rights.has(kybernow_tunnel::access::Right::Admin)
    {
        let _ = acc.db().drop_delegated(&station.id, t.id, cx.now);
    }
    cx.audit(Some(account.id), if had_access { "droits_changes" } else { "personne_ajoutee" });
    let to = target.as_ref().map(|t| t.name.clone()).unwrap_or_else(|| email.clone());
    log_rights(&cx, &account, &station, "droits_donnes", &to, &rights);
    tracing::info!(station = %station.id, compte = target.is_some(), deja = had_access, "personne ajoutée à un ordinateur");
    // Des droits en moins, ou une fin plus proche : ce n'est pas une ouverture, pas d'e-mail.
    if !had_access || more {
        send_shared(&cx, &account, &station, &email, target.as_ref(), !had_access, &rights, until);
    }
    let notice = match &target {
        Some(t) if had_access => Notice::AccessUpdated(t.display_name()),
        _ => Notice::InviteSent,
    };
    people_page(cx, &account, &station, Some(notice), Kept::default())
}

/// L'e-mail « {nom} vous a ouvert {ordinateur} », dans la langue de la personne (la page sinon).
/// `pending` : une invitation, à accepter par un compte déjà là (REL-11).
#[allow(clippy::too_many_arguments)]
fn send_shared(cx: &Cx<'_>, account: &Account, station: &StationRow, email: &str, target: Option<&Account>, pending: bool, rights: &Rights, until: Option<i64>) {
    if !cx.may_mail(email) {
        return;
    }
    let lang = target.map(lang_of).unwrap_or(cx.lang);
    let link = match target {
        Some(_) if pending => cx.url(&format!("/compte/invitations?lang={}", lang.code())),
        Some(_) => cx.url(&format!("/compte/ordinateurs?lang={}", lang.code())),
        None => cx.url(&format!("/compte/inscription?lang={}", lang.code())),
    };
    let words = rights_phrase(lang, rights, true);
    let until = until.map(|e| crate::pages::long_date(lang, e - 43_200));
    let name = target.map(|a| a.name.as_str()).unwrap_or_default();
    let by = account.display_name();
    cx.mail(email, name, lang, Message::ComputerShared { by: &by, from: &account.email, computer: &station.name, rights: &words, until: until.as_deref(), has_account: target.is_some(), pending, link: &link });
}

/// `POST /compte/ordinateur/renvoyer` : « Renvoyer l'invitation » (`acces`), même expirée ; une fois par heure.
pub(super) fn resend(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let acc = cx.acc;
    let Some(station) = managed_station(&cx, &account) else { return not_found(cx) };
    let Ok(id) = cx.req.form("acces").parse::<i64>() else { return people_page(cx, &account, &station, None, Kept::default()) };
    let grant: Option<Grant> = acc.db().grant(&station.id, id).ok().flatten().filter(|g| matches!(g.subject, Subject::Invite { .. }));
    let Some(grant) = grant else { return people_page(cx, &account, &station, None, Kept::default()) };
    if let Err(n) = cx.invite_limit(&account) {
        let mut r = people_page(cx, &account, &station, Some(n), Kept::default());
        r.status = 429;
        return r;
    }
    let resent = acc.db().resend_grant_invite(&station.id, id, cx.now);
    let email = match resent {
        Ok(Resend::Done(email)) => email,
        Ok(Resend::TooSoon) => return people_page(cx, &account, &station, Some(Notice::ResentTooSoon), Kept::default()),
        Ok(Resend::Missing) => return people_page(cx, &account, &station, None, Kept::default()),
        Err(e) => {
            tracing::warn!("renvoi d’une invitation : {e:#}");
            return cx.failed();
        }
    };
    // L'adresse a depuis un compte vérifié : il accepte l'invitation dans son espace (REL-11).
    let target = acc.db().account_by_email(&email).ok().flatten().filter(|a| a.verified());
    cx.audit(Some(account.id), "invitation_renvoyee");
    if let Some(org) = station.org {
        let detail = json!({ "station": station.name, "to": email });
        let _ = acc.db().org_log(org, Some(&account), "invitation_renvoyee", detail, Some(&cx.ip()), cx.now);
    }
    send_shared(&cx, &account, &station, &email, target.as_ref(), true, &grant.rights, grant.expires_at);
    people_page(cx, &account, &station, Some(Notice::InviteResent(email)), Kept::default())
}

/// `POST /compte/ordinateur/ouvrir` : ouvrir à une organisation (`org_…`) ou à un groupe (`org_…:<n>`).
pub(super) fn open_to(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let acc = cx.acc;
    let Some(station) = managed_station(&cx, &account) else { return not_found(cx) };
    let rights = form_rights(&cx);
    if rights.is_empty() {
        return people_page(cx, &account, &station, Some(Notice::NoRights), Kept::default());
    }
    // Un droit d'équipe ou de groupe n'a pas d'échéance : seulement par qui peut donner sans borne,
    // ou par un délégué dont les droits donnés n'en ont pas non plus (REL-02).
    if bounded(&cx, &account, &station, &rights, None) != Some(None) {
        return people_page(cx, &account, &station, Some(Notice::NotAllowed), Kept::default());
    }
    let target = cx.req.form("a").to_string();
    let (org_id, grp) = match target.split_once(':') {
        Some((o, g)) => match g.parse::<i64>() {
            Ok(g) => (o.to_string(), Some(g)),
            Err(_) => return people_page(cx, &account, &station, Some(Notice::NotAllowed), Kept::default()),
        },
        None => (target.clone(), None),
    };
    // Seulement une organisation dont il est membre.
    let org = acc.db().org_by_public(&org_id).ok().flatten();
    let Some(org) = org.filter(|o| acc.db().org_role(o.id, account.id).ok().flatten().is_some()) else {
        return people_page(cx, &account, &station, Some(Notice::NotAllowed), Kept::default());
    };
    // Le nom du groupe d'abord : la base n'est pas gardée pendant le `match`.
    let group = grp.and_then(|g| acc.db().group_name(org.id, g).ok().flatten());
    let done = match grp {
        Some(g) => match group {
            Some(name) => acc.db().grant_group(&station.id, g, &rights, account.id, cx.now).map(|_| format!("{} › {name}", org.name)),
            None => return people_page(cx, &account, &station, Some(Notice::NotAllowed), Kept::default()),
        },
        None => acc.db().grant_org(&station.id, org.id, &rights, account.id, cx.now).map(|_| org.name.clone()),
    };
    let to = match done {
        Ok(to) => to,
        Err(e) => {
            tracing::warn!("ouvrir à une organisation : {e:#}");
            return cx.failed();
        }
    };
    cx.audit(Some(account.id), "ordinateur_ouvert_a_une_organisation");
    let detail = json!({ "station": station.name, "to": to, "rights": super::super::people::rights_text(&rights) });
    let _ = acc.db().org_log(org.id, Some(&account), "droits_donnes", detail, Some(&cx.ip()), cx.now);
    people_page(cx, &account, &station, Some(Notice::AccessChanged), Kept::default())
}

/// `POST /compte/ordinateur/qui` : « Qui peut l'ouvrir ? » pour un ordinateur d'une famille ou d'une
/// équipe ; `qui` : `tous` (droit Session à toute la famille ou l'équipe), `gestion` (rien de plus),
/// `choisir` (la feuille « Ajouter une personne »).
pub(super) fn who_can_open(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let acc = cx.acc;
    let Some(station) = managed_station(&cx, &account) else { return not_found(cx) };
    let org = station.org.and_then(|o| acc.db().org(o).ok().flatten());
    let Some(org) = org else { return people_page(cx, &account, &station, None, Kept::default()) };
    let q = cx.q();
    match cx.req.form("qui") {
        "tous" => {
            let rights = Rights::new([Right::Session]);
            if bounded(&cx, &account, &station, &rights, None) != Some(None) {
                return people_page(cx, &account, &station, Some(Notice::NotAllowed), Kept::default());
            }
            if let Err(e) = acc.db().grant_org(&station.id, org.id, &rights, account.id, cx.now) {
                tracing::warn!("qui peut l’ouvrir : {e:#}");
                return cx.failed();
            }
            cx.audit(Some(account.id), "ordinateur_ouvert_a_une_organisation");
            let detail = json!({ "station": station.name, "to": org.name, "rights": super::super::people::rights_text(&rights) });
            let _ = acc.db().org_log(org.id, Some(&account), "droits_donnes", detail, Some(&cx.ip()), cx.now);
            people_page(cx, &account, &station, Some(Notice::AccessChanged), Kept::default())
        }
        "choisir" => cx.redirect(format!("/compte/ordinateur{q}&id={}#ajouter", station.id)),
        _ => cx.redirect(format!("/compte/ordinateur{q}&id={}", station.id)),
    }
}

/// `POST /compte/ordinateur/retirer` : retirer un accès.
pub(super) fn remove(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let acc = cx.acc;
    let Some(station) = managed_station(&cx, &account) else { return not_found(cx) };
    let Ok(id) = cx.req.form("acces").parse::<i64>() else { return people_page(cx, &account, &station, None, Kept::default()) };
    let grant = acc.db().grant(&station.id, id).ok().flatten();
    let Some(grant) = grant else { return people_page(cx, &account, &station, None, Kept::default()) };
    let reach = Reach::load(&acc.db(), std::slice::from_ref(&station), cx.now).unwrap_or_default();
    if !remove_grant(&cx, &account, &station, &grant) {
        return people_page(cx, &account, &station, None, Kept::default());
    }
    let still = if matches!(grant.subject, Subject::Person { .. }) { still_open(&cx, &Viewer::new(&cx, &account), &reach, &grant.subject, &station) } else { Vec::new() };
    let who = subject_words(&cx, &grant.subject, grant.sent_at).2;
    let notice = if still.is_empty() { Notice::AccessRemoved } else { Notice::AccessRemains(who, still) };
    people_page(cx, &account, &station, Some(notice), Kept::default())
}

/// Retire un accès, ce que cette personne avait donné avec, et le note aux journaux.
fn remove_grant(cx: &Cx<'_>, account: &Account, station: &StationRow, grant: &Grant) -> bool {
    let acc = cx.acc;
    if !acc.db().delete_grant(&station.id, grant.id).unwrap_or(false) {
        return false;
    }
    // Ce que cette personne a donné sur l'ordinateur part avec son droit (REL-02).
    if let Subject::Person { account: gone, .. } = &grant.subject {
        let _ = acc.db().drop_delegated(&station.id, *gone, cx.now);
    }
    cx.audit(Some(account.id), "acces_retire");
    let to = match &grant.subject {
        Subject::Person { name, email, .. } => super::super::store::shown_name(name, email),
        Subject::Invite { email } => email.clone(),
        Subject::Org { name, .. } => name.clone(),
        Subject::Group { name, org_name, .. } => format!("{org_name} › {name}"),
    };
    log_rights(cx, account, station, "droits_retires", &to, &grant.rights);
    // Ouvert à une autre organisation : son journal le dit aussi.
    if let Subject::Org { org, .. } = grant.subject
        && station.org != Some(org)
    {
        let _ = acc.db().org_log(org, Some(account), "droits_retires", json!({ "station": station.name, "to": to }), Some(&cx.ip()), cx.now);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::super::super::pages::end_date;
    use super::*;

    #[test]
    fn dates_de_fin() {
        let now = 1_795_392_000; // 23/11/2026
        assert_eq!(parse_until("", now), Some(None));
        let end = parse_until("2026-12-31", now).unwrap().unwrap();
        assert_eq!(date(Lang::Fr, end - 1), "31/12/2026");
        assert_eq!(parse_until("31/12/2026", now), Some(Some(end)));
        assert_eq!(parse_until("2026-11-23", now), Some(Some(now + 86_400)), "aujourd’hui : jusqu’à ce soir");
        assert_eq!(parse_until("2026-11-22", now), None, "passée");
        assert_eq!(parse_until("2027-02-30", now), None);
        assert_eq!(parse_until("demain", now), None);
        // REL-29 : à New York (UTC−5, `getTimezoneOffset` = 300), « jusqu'au 31/12 » finit à minuit là-bas.
        let ny = parse_until_tz("2026-12-31", now, 300).unwrap().unwrap();
        assert_eq!(ny, end + 5 * 3600);
        assert_eq!(end_date(Lang::Fr, ny), "31/12/2026");
        // À Paris (UTC+1, −60) : une heure plus tôt ; même jour affiché.
        let paris = parse_until_tz("2026-12-31", now, -60).unwrap().unwrap();
        assert_eq!((paris, end_date(Lang::Fr, paris)), (end - 3600, "31/12/2026".to_string()));
        // Bornes : ±12 h, et le jour affiché reste le bon.
        for tz in [-720, -1000, 719, 1000] {
            assert_eq!(end_date(Lang::Fr, parse_until_tz("2026-12-31", now, tz).unwrap().unwrap()), "31/12/2026", "{tz}");
        }
    }
}
