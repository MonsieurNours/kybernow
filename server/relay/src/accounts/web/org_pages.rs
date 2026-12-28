//! La console du lot 5 (docs/comptes.md, « Flotte (organisations) ») :
//! créer une organisation, sa page (membres et rôles, invitations, groupes,
//! ordinateurs et leurs groupes, journal) et « Déployer des Stations » (jetons
//! d'enrôlement, « Ranger dans le groupe »).
//!
//! Gérer demande d'être Propriétaire ou Administrateur **avec la double
//! authentification** ; seul un Propriétaire nomme ou retire un Propriétaire,
//! et une organisation en garde toujours un.

use kybernow_tunnel::access::Right;
use serde_json::json;

use super::super::mail::Message;
use super::super::orgs::{ENROLL_MAX_DAYS, ENROLL_MAX_STATIONS, Kind, Org, Role, clean_org_name, new_enroll_token};
use super::super::pages::Notice;
use super::super::pages::console::{self, DeployView, OrgComputer, OrgView, Tab};
use super::super::people::{Resend, Subject, rights_text};
use super::super::station_groups::GroupTarget;
use super::super::stations::has_address;
use super::super::store::Account;
use super::console::{form_rights, parse_until_tz, shell, signed_in, tz_of};
use super::device_pages::sign_in_first;
use super::{Cx, Reply, lang_of, normalize_email, token_hash};
use crate::pages::{Lang, t};

/// L'organisation de la requête (`id`), et le rôle de ce compte (membre).
fn org_of(cx: &Cx<'_>, account: &Account, post: bool) -> Option<(Org, Role)> {
    let id = if post { cx.req.form("id") } else { cx.req.query("id").unwrap_or("") };
    if id.is_empty() || id.len() > 64 {
        return None;
    }
    let db = cx.acc.db();
    let org = db.org_by_public(id).ok().flatten()?;
    let role = db.org_role(org.id, account.id).ok().flatten()?;
    Some((org, role))
}

fn not_found(cx: Cx<'_>) -> Reply {
    let page = crate::pages::not_found(cx.lang);
    cx.page(404, page)
}

/// Une ligne au journal de l'organisation.
fn log(cx: &Cx<'_>, org: &Org, account: &Account, kind: &str, detail: serde_json::Value) {
    if let Err(e) = cx.acc.db().org_log(org.id, Some(account), kind, detail, Some(&cx.ip()), cx.now) {
        tracing::warn!("journal de l’organisation : {e:#}");
    }
}

/// `GET /compte/organisation?id=…&vue=…`.
pub(super) fn page(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let Some((org, role)) = org_of(&cx, &account, false) else { return not_found(cx) };
    let tab = Tab::parse(cx.req.query("vue").unwrap_or(""));
    show(cx, &account, &org, role, tab, None)
}

fn show(cx: Cx<'_>, account: &Account, org: &Org, role: Role, tab: Tab, notice: Option<Notice>) -> Reply {
    let acc = cx.acc;
    let manage = acc.org_manager(account, Some(org.id));
    let view = {
        let db = acc.db();
        let stations = db.stations_of_org(org.id).unwrap_or_default();
        // Les droits de tous les ordinateurs en une requête (REL-33).
        let mut grants = db.grants_of_many(&stations.iter().map(|s| s.id.clone()).collect::<Vec<_>>()).unwrap_or_default();
        // Les ordinateurs ouverts à chaque groupe de personnes, pour l'onglet « Groupes ».
        let mut group_opens: Vec<(i64, Vec<String>)> = Vec::new();
        // Les accès donnés à une personne : `(compte, ordinateur)`.
        let mut own_grants: Vec<(i64, String)> = Vec::new();
        let computers = stations
            .into_iter()
            .map(|s| {
                let list = grants.remove(&s.id).unwrap_or_default();
                for g in list.iter().filter(|g| !g.expired(cx.now)) {
                    if let Subject::Person { account, .. } = &g.subject {
                        own_grants.push((*account, s.id.clone()));
                    }
                    if let Subject::Group { grp, .. } = &g.subject {
                        match group_opens.iter_mut().find(|(id, _)| id == grp) {
                            Some((_, names)) => names.push(s.name.clone()),
                            None => group_opens.push((*grp, vec![s.name.clone()])),
                        }
                    }
                }
                let access = opened_to(cx.lang, org, &list, cx.now);
                OrgComputer { online: acc.stations.online(&s.id), id: s.id, name: s.name, closed: access.is_none(), access: access.unwrap_or_else(|| crate::textes::text(cx.lang, "relay.space.team.ownersAndAdministratorsOnly").to_string()), admin: manage, later_web: false }
            })
            .collect();
        // Les ordinateurs ouverts à un groupe de personnes par un groupe d'ordinateurs aussi.
        let station_groups = db.station_groups(org.id).unwrap_or_default();
        for sg in &station_groups {
            for g in sg.grants.iter().filter(|g| !g.expired(cx.now)) {
                if let Subject::Group { grp, .. } = &g.subject {
                    let at = group_opens.iter().position(|(id, _)| id == grp).unwrap_or_else(|| {
                        group_opens.push((*grp, Vec::new()));
                        group_opens.len() - 1
                    });
                    for (_, name) in &sg.stations {
                        if !group_opens[at].1.contains(name) {
                            group_opens[at].1.push(name.clone());
                        }
                    }
                }
            }
        }
        group_opens.retain(|(_, names)| !names.is_empty());
        let limit = if tab == Tab::Log { 200 } else { 8 };
        let members = db.members(org.id).unwrap_or_default();
        let groups = db.groups(org.id).unwrap_or_default();
        // « Ouvrir ce groupe » : toute la famille ou l'équipe, ses groupes de personnes, ses membres.
        let mut group_targets = vec![("org".to_string(), org.everyone(cx.lang))];
        group_targets.extend(groups.iter().map(|g| (format!("grp:{}", g.id), crate::pages::t(cx.lang, &format!("Groupe {}", g.name), &format!("Group {}", g.name)))));
        group_targets.extend(members.iter().map(|m| (format!("compte:{}", m.account), crate::accounts::store::shown_name(&m.name, &m.email))));
        // Ce qu'un membre a donné part avec lui (`Store::remove_member`) : qui y perd son accès.
        let member_losses = if manage && tab == Tab::Members {
            members
                .iter()
                .filter(|m| !m.role.manages())
                .map(|m| {
                    let mut names: Vec<String> = Vec::new();
                    for id in own_grants.iter().filter(|(a, _)| *a == m.account).map(|(_, id)| id) {
                        for g in db.delegated_by(id, m.account, cx.now).unwrap_or_default() {
                            let name = match &g.subject {
                                Subject::Person { name, email, .. } => crate::accounts::store::shown_name(name, email),
                                Subject::Invite { email } => email.clone(),
                                Subject::Org { name, .. } | Subject::Group { name, .. } => name.clone(),
                            };
                            if !names.contains(&name) {
                                names.push(name);
                            }
                        }
                    }
                    (m.account, names)
                })
                .collect()
        } else {
            Vec::new()
        };
        // « Inviter un membre » : les personnes connues qui n'en font pas encore partie.
        let known = if manage {
            let inside: Vec<&String> = members.iter().map(|m| &m.email).collect();
            db.known_people(account.id).unwrap_or_default().into_iter().filter(|(_, e)| !inside.contains(&e)).collect()
        } else {
            Vec::new()
        };
        OrgView {
            id: org.public_id.clone(),
            name: org.name.clone(),
            kind: org.kind,
            role,
            manage,
            needs_2fa: role.manages() && !manage,
            tab,
            me: account.id,
            members,
            invites: db.org_invites(org.id).unwrap_or_default(),
            groups,
            group_opens,
            computers,
            station_groups,
            member_losses,
            group_targets,
            now: cx.now,
            log: if role.manages() || tab == Tab::Log { db.org_log_of(org.id, limit).unwrap_or_default() } else { Vec::new() },
            known,
            shell: Default::default(),
        }
    };
    // Le journal : les Propriétaires et Administrateurs seulement.
    let view = OrgView {
        log: if manage { view.log } else { Vec::new() },
        tab: if !manage && tab == Tab::Log { Tab::Members } else { view.tab },
        shell: shell(&cx, account),
        ..view
    };
    let page = console::org(&cx.view(), &view, notice);
    cx.page(200, page)
}

/// À qui un ordinateur est ouvert, en mots : « Ouvert au groupe Image », « Ouvert à toute l'équipe, à Inès ».
fn opened_to(lang: Lang, org: &Org, grants: &[super::super::people::Grant], now: i64) -> Option<String> {
    let to: Vec<String> = grants
        .iter()
        // Un accès terminé n'ouvre plus rien.
        .filter(|g| !g.expired(now))
        .map(|g| match (&g.subject, lang) {
            (Subject::Group { name, .. }, Lang::Fr) => format!("au groupe {name}"),
            (Subject::Group { name, .. }, Lang::En) => format!("to the {name} group"),
            (Subject::Org { org: o, .. }, Lang::Fr) if *o == org.id => format!("à {}", if org.kind == Kind::Family { "toute la famille" } else { "toute l’équipe" }),
            (Subject::Org { org: o, .. }, Lang::En) if *o == org.id => format!("to the whole {}", if org.kind == Kind::Family { "family" } else { "team" }),
            (Subject::Org { name, .. }, _) => t(lang, &format!("à {name}"), &format!("to {name}")),
            (Subject::Person { name, email, .. }, _) => {
                let name = crate::accounts::store::shown_name(name, email);
                t(lang, &format!("à {name}"), &format!("to {name}"))
            }
            (Subject::Invite { email }, _) => t(lang, &format!("à {email}"), &format!("to {email}")),
        })
        .collect();
    (!to.is_empty()).then(|| t(lang, &format!("Ouvert {}", to.join(", ")), &format!("Open {}", to.join(", "))))
}

/// Un formulaire de gestion : l'organisation, si ce compte la gère ; sinon la page qui le dit.
macro_rules! managed {
    ($cx:ident, $account:ident, $tab:expr) => {
        match org_of(&$cx, &$account, true) {
            None => return not_found($cx),
            Some((org, role)) if !$cx.acc.org_manager(&$account, Some(org.id)) => {
                let notice = if role.manages() { Notice::NeedTwoFactor } else { Notice::NotAllowed };
                return show($cx, &$account, &org, role, $tab, Some(notice));
            }
            Some(found) => found,
        }
    };
}

/// `GET/POST /compte/organisations/creer`.
pub(super) fn create(cx: Cx<'_>, post: bool) -> Reply {
    let account = signed_in!(cx);
    let acc = cx.acc;
    let two_factor = acc.db().has_two_factor(&account);
    let nav = shell(&cx, &account);
    // Le genre : choisi sur « Familles et équipes » (`genre=famille` ou `equipe`) ; sans genre, le choix.
    let genre = if post { cx.req.form("genre").to_string() } else { cx.req.query("genre").unwrap_or("").to_string() };
    let kind = match genre.as_str() {
        "famille" | "family" => Some(Kind::Family),
        "equipe" | "team" => Some(Kind::Team),
        // Un formulaire sans genre (d'avant l'espace du compte) : une équipe.
        _ if post => Some(Kind::Team),
        _ => None,
    };
    if !post || !two_factor || kind.is_none() {
        let notice = (post && !two_factor).then_some(Notice::NeedTwoFactor);
        let page = console::create_org(&cx.view(), "", kind, two_factor, &nav, notice);
        return cx.page(200, page);
    }
    let kind = kind.unwrap_or(Kind::Team);
    let name = clean_org_name(cx.req.form("nom"));
    if name.is_empty() {
        let page = console::create_org(&cx.view(), "", Some(kind), true, &nav, Some(Notice::OrgNameMissing));
        return cx.page(200, page);
    }
    if has_address(&name) {
        let page = console::create_org(&cx.view(), &name, Some(kind), true, &nav, Some(Notice::NameAddress));
        return cx.page(200, page);
    }
    // Pas d'équipes à la chaîne (REL-13).
    let owned = acc.db().orgs_of(account.id).map(|l| l.iter().filter(|(_, r)| *r == Role::Owner).count()).unwrap_or(0);
    if owned >= super::super::MAX_OWNED_ORGS {
        let page = console::create_org(&cx.view(), "", Some(kind), true, &nav, Some(Notice::NotAllowed));
        return cx.page(429, page);
    }
    let created = acc.db().create_org(&name, kind, account.id, cx.now);
    let org = match created {
        Ok(o) => o,
        Err(e) => {
            tracing::warn!("création d’une organisation : {e:#}");
            return cx.failed();
        }
    };
    cx.audit(Some(account.id), "organisation_creee");
    log(&cx, &org, &account, "organisation_creee", json!({}));
    show(cx, &account, &org, Role::Owner, Tab::Members, Some(Notice::OrgCreated))
}

/// `POST /compte/organisation/renommer` (Propriétaires).
pub(super) fn rename(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let (org, role) = managed!(cx, account, Tab::Members);
    let name = clean_org_name(cx.req.form("nom"));
    if role != Role::Owner || name.is_empty() {
        let notice = if name.is_empty() { Notice::OrgNameMissing } else { Notice::NotAllowed };
        return show(cx, &account, &org, role, Tab::Members, Some(notice));
    }
    if has_address(&name) {
        return show(cx, &account, &org, role, Tab::Members, Some(Notice::NameAddress));
    }
    if cx.acc.db().rename_org(org.id, &name).is_err() {
        return cx.failed();
    }
    log(&cx, &org, &account, "organisation_renommee", json!({ "name": name }));
    let org = Org { name, ..org };
    show(cx, &account, &org, role, Tab::Members, Some(Notice::OrgRenamed))
}

/// `POST /compte/organisation/inviter` : un membre par son adresse.
pub(super) fn invite(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let acc = cx.acc;
    let (org, role) = managed!(cx, account, Tab::Members);
    let Some(email) = normalize_email(cx.req.form("email")) else { return show(cx, &account, &org, role, Tab::Members, Some(Notice::BadEmail)) };
    let wanted = Role::parse(cx.req.form("role")).unwrap_or(Role::Member);
    // Seul un Propriétaire en nomme un autre.
    if wanted == Role::Owner && role != Role::Owner {
        return show(cx, &account, &org, role, Tab::Members, Some(Notice::NotAllowed));
    }
    if let Err(n) = cx.invite_limit(&account) {
        let mut r = show(cx, &account, &org, role, Tab::Members, Some(n));
        r.status = 429;
        return r;
    }
    let target = acc.db().account_by_email(&email).ok().flatten().filter(|a| a.verified());
    // Déjà membre : refusé, en le nommant ; une invitation en attente pour la même adresse est remplacée.
    if let Some(t) = &target
        && acc.db().org_role(org.id, t.id).ok().flatten().is_some()
    {
        let name = t.display_name();
        return show(cx, &account, &org, role, Tab::Members, Some(Notice::AlreadyMember(name)));
    }
    // Toujours une invitation, qu'un compte accepte dans son espace, et la même réponse (REL-11).
    let done = acc.db().invite_member(org.id, &email, wanted, account.id, cx.now);
    if let Err(e) = done {
        tracing::warn!("invitation dans une organisation : {e:#}");
        return cx.failed();
    }
    log(&cx, &org, &account, "membre_invite", json!({ "email": email, "role": wanted.as_str() }));
    send_invite(&cx, &account, &org, &email, target.as_ref(), wanted);
    show(cx, &account, &org, role, Tab::Members, Some(Notice::InviteSent))
}

/// L'e-mail « {nom} vous invite dans {famille ou équipe} », dans la langue de la personne (la page sinon).
fn send_invite(cx: &Cx<'_>, account: &Account, org: &Org, email: &str, target: Option<&Account>, wanted: Role) {
    if !cx.may_mail(email) {
        return;
    }
    let lang = target.map(lang_of).unwrap_or(cx.lang);
    let link = match target {
        Some(_) => cx.url(&format!("/compte/invitations?lang={}", lang.code())),
        None => cx.url(&format!("/compte/inscription?lang={}", lang.code())),
    };
    let by = account.display_name();
    let name = target.map(|a| a.name.as_str()).unwrap_or_default();
    cx.mail(email, name, lang, Message::OrgInvite { by: &by, from: &account.email, org: &org.name, kind: org.kind, role: wanted, has_account: target.is_some(), link: &link });
}

/// `POST /compte/organisation/renvoyer` : « Renvoyer l'invitation » (`invitation`), même expirée ; une fois par heure.
pub(super) fn resend(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let acc = cx.acc;
    let (org, role) = managed!(cx, account, Tab::Members);
    let Ok(id) = cx.req.form("invitation").parse::<i64>() else { return show(cx, &account, &org, role, Tab::Members, None) };
    let Some((_, wanted)) = acc.db().org_invite(org.id, id).ok().flatten() else { return show(cx, &account, &org, role, Tab::Members, None) };
    if let Err(n) = cx.invite_limit(&account) {
        let mut r = show(cx, &account, &org, role, Tab::Members, Some(n));
        r.status = 429;
        return r;
    }
    let resent = acc.db().resend_org_invite(org.id, id, cx.now);
    let email = match resent {
        Ok(Resend::Done(email)) => email,
        Ok(Resend::TooSoon) => return show(cx, &account, &org, role, Tab::Members, Some(Notice::ResentTooSoon)),
        Ok(Resend::Missing) => return show(cx, &account, &org, role, Tab::Members, None),
        Err(e) => {
            tracing::warn!("renvoi d’une invitation : {e:#}");
            return cx.failed();
        }
    };
    // L'adresse a depuis un compte vérifié : il accepte l'invitation dans son espace (REL-11).
    let target = acc.db().account_by_email(&email).ok().flatten().filter(|a| a.verified());
    log(&cx, &org, &account, "invitation_renvoyee", json!({ "email": email, "role": wanted.as_str() }));
    cx.audit(Some(account.id), "invitation_renvoyee");
    send_invite(&cx, &account, &org, &email, target.as_ref(), wanted);
    show(cx, &account, &org, role, Tab::Members, Some(Notice::InviteResent(email)))
}

/// `POST /compte/organisation/role` : changer le rôle d'un membre.
pub(super) fn set_role(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let acc = cx.acc;
    let (org, role) = managed!(cx, account, Tab::Members);
    let (Ok(target), Some(wanted)) = (cx.req.form("compte").parse::<i64>(), Role::parse(cx.req.form("role"))) else {
        return show(cx, &account, &org, role, Tab::Members, None);
    };
    let Some(current) = acc.db().org_role(org.id, target).ok().flatten() else { return show(cx, &account, &org, role, Tab::Members, None) };
    if current == wanted {
        return show(cx, &account, &org, role, Tab::Members, None);
    }
    // Un Administrateur ne touche pas aux Propriétaires ; un Propriétaire reste au moins.
    if (current == Role::Owner || wanted == Role::Owner) && role != Role::Owner {
        return show(cx, &account, &org, role, Tab::Members, Some(Notice::NotAllowed));
    }
    // Le compte des Propriétaires et le changement sous le même verrou : deux Propriétaires qui
    // se rétrogradent en même temps n'en laissent pas zéro (REL-24).
    let changed = {
        let db = acc.db();
        if current == Role::Owner && db.owners(org.id).unwrap_or(0) <= 1 { None } else { Some(db.set_member(org.id, target, wanted, cx.now).is_ok()) }
    };
    match changed {
        None => return show(cx, &account, &org, role, Tab::Members, Some(Notice::LastOwner)),
        Some(false) => return cx.failed(),
        Some(true) => {}
    }
    let name = acc.db().account(target).ok().flatten().map(|a| a.name).unwrap_or_default();
    log(&cx, &org, &account, "role_change", json!({ "member": name, "role": wanted.as_str() }));
    // Lui-même, Propriétaire devenu Membre : son rôle change sur la page.
    let role = if target == account.id { wanted } else { role };
    show(cx, &account, &org, role, Tab::Members, Some(Notice::RoleChanged))
}

/// `POST /compte/organisation/retirer` : un membre (`compte`) ou une invitation (`invitation`).
pub(super) fn remove(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let acc = cx.acc;
    let (org, role) = managed!(cx, account, Tab::Members);
    if let Ok(invite) = cx.req.form("invitation").parse::<i64>() {
        let cancelled = acc.db().cancel_invite(org.id, invite);
        return match cancelled {
            Ok(Some(email)) => {
                log(&cx, &org, &account, "invitation_annulee", json!({ "email": email }));
                show(cx, &account, &org, role, Tab::Members, Some(Notice::InviteCancelled))
            }
            _ => show(cx, &account, &org, role, Tab::Members, None),
        };
    }
    let Ok(target) = cx.req.form("compte").parse::<i64>() else { return show(cx, &account, &org, role, Tab::Members, None) };
    let Some(current) = acc.db().org_role(org.id, target).ok().flatten() else { return show(cx, &account, &org, role, Tab::Members, None) };
    if target == account.id || (current == Role::Owner && role != Role::Owner) {
        return show(cx, &account, &org, role, Tab::Members, Some(Notice::NotAllowed));
    }
    let name = acc.db().account(target).ok().flatten().map(|a| a.name).unwrap_or_default();
    if !acc.db().remove_member(org.id, target, cx.now).unwrap_or(false) {
        return show(cx, &account, &org, role, Tab::Members, None);
    }
    log(&cx, &org, &account, "membre_retire", json!({ "member": name }));
    show(cx, &account, &org, role, Tab::Members, Some(Notice::MemberRemoved))
}

/// `POST /compte/organisation/quitter`.
pub(super) fn leave(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let acc = cx.acc;
    let Some((org, role)) = org_of(&cx, &account, true) else { return not_found(cx) };
    // Sous le même verrou que le compte des Propriétaires (REL-24).
    let left = {
        let db = acc.db();
        if role == Role::Owner && db.owners(org.id).unwrap_or(0) <= 1 { None } else { Some(db.remove_member(org.id, account.id, cx.now).unwrap_or(false)) }
    };
    match left {
        None => return show(cx, &account, &org, role, Tab::Members, Some(Notice::LastOwner)),
        Some(false) => return cx.failed(),
        Some(true) => {}
    }
    log(&cx, &org, &account, "membre_parti", json!({}));
    cx.audit(Some(account.id), "organisation_quittee");
    super::console::computers(cx, Some(Notice::OrgLeft))
}

/// `POST /compte/organisation/groupes/creer`.
pub(super) fn group_create(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let (org, role) = managed!(cx, account, Tab::Groups);
    let name = clean_org_name(cx.req.form("nom"));
    if name.is_empty() {
        return show(cx, &account, &org, role, Tab::Groups, Some(Notice::OrgNameMissing));
    }
    let created = cx.acc.db().create_group(org.id, &name, cx.now);
    match created {
        Ok(Some(_)) => {
            log(&cx, &org, &account, "groupe_cree", json!({ "group": name }));
            show(cx, &account, &org, role, Tab::Groups, Some(Notice::GroupCreated))
        }
        Ok(None) => show(cx, &account, &org, role, Tab::Groups, Some(Notice::GroupTaken)),
        Err(_) => cx.failed(),
    }
}

/// `POST /compte/organisation/groupes/supprimer` (ses droits donnés partent avec lui).
pub(super) fn group_delete(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let acc = cx.acc;
    let (org, role) = managed!(cx, account, Tab::Groups);
    let Ok(grp) = cx.req.form("groupe").parse::<i64>() else { return show(cx, &account, &org, role, Tab::Groups, None) };
    let name = acc.db().group_name(org.id, grp).ok().flatten();
    let Some(name) = name.filter(|_| acc.db().delete_group(org.id, grp).unwrap_or(false)) else {
        return show(cx, &account, &org, role, Tab::Groups, None);
    };
    log(&cx, &org, &account, "groupe_supprime", json!({ "group": name }));
    show(cx, &account, &org, role, Tab::Groups, Some(Notice::GroupDeleted))
}

/// `POST /compte/organisation/groupes/membre` : `action` `ajouter` ou `retirer`.
pub(super) fn group_member(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let acc = cx.acc;
    let (org, role) = managed!(cx, account, Tab::Groups);
    let (Ok(grp), Ok(target)) = (cx.req.form("groupe").parse::<i64>(), cx.req.form("compte").parse::<i64>()) else {
        return show(cx, &account, &org, role, Tab::Groups, None);
    };
    let inside = cx.req.form("action") == "ajouter";
    if !acc.db().set_group_member(org.id, grp, target, inside).unwrap_or(false) {
        return show(cx, &account, &org, role, Tab::Groups, None);
    }
    let group = acc.db().group_name(org.id, grp).ok().flatten().unwrap_or_default();
    let member = acc.db().account(target).ok().flatten().map(|a| a.name).unwrap_or_default();
    log(&cx, &org, &account, if inside { "groupe_membre_ajoute" } else { "groupe_membre_retire" }, json!({ "member": member, "group": group }));
    show(cx, &account, &org, role, Tab::Groups, Some(Notice::GroupChanged))
}

// --- Déployer des Stations ---------------------------------------------------------

fn deploy_page(cx: Cx<'_>, account: &Account, org: &Org, new_token: Option<(String, String)>, notice: Option<Notice>) -> Reply {
    let acc = cx.acc;
    let view = {
        let db = acc.db();
        let tokens = db
            .enroll_tokens(org.id)
            .unwrap_or_default()
            .into_iter()
            .map(|t| {
                let stations = db.enrolled_by(t.id).unwrap_or_default();
                (t, stations)
            })
            .collect();
        DeployView {
            id: org.public_id.clone(),
            name: org.name.clone(),
            role: db.org_role(org.id, account.id).ok().flatten().unwrap_or(Role::Member),
            tokens,
            groups: db.groups(org.id).unwrap_or_default().into_iter().map(|g| (g.id, g.name)).collect(),
            station_groups: db.station_group_names(org.id).unwrap_or_default(),
            new_token,
            command: format!("KyberNow-Station-Setup.exe /quiet /enroll={{token}} /relay={}", acc.relay_name()),
            now: cx.now,
            shell: Default::default(),
        }
    };
    let view = DeployView { shell: shell(&cx, account), ..view };
    let page = console::deploy(&cx.view(), &view, notice);
    cx.page(200, page)
}

/// `GET /compte/organisation/deployer?id=…`.
pub(super) fn deploy(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let Some((org, role)) = org_of(&cx, &account, false) else { return not_found(cx) };
    if !cx.acc.org_manager(&account, Some(org.id)) {
        let notice = if role.manages() { Notice::NeedTwoFactor } else { Notice::NotAllowed };
        return show(cx, &account, &org, role, Tab::Computers, Some(notice));
    }
    // Pas de jetons d'enrôlement pour une famille (REL-27) : l'interface les cache, le serveur aussi.
    if org.kind == Kind::Family {
        return show(cx, &account, &org, role, Tab::Computers, Some(Notice::NotAllowed));
    }
    deploy_page(cx, &account, &org, None, None)
}

/// `POST /compte/organisation/jetons/creer` : un jeton, montré une seule fois.
pub(super) fn token_create(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let acc = cx.acc;
    let (org, role) = managed!(cx, account, Tab::Computers);
    if org.kind == Kind::Family {
        return show(cx, &account, &org, role, Tab::Computers, Some(Notice::NotAllowed));
    }
    let name = clean_org_name(cx.req.form("nom"));
    let days = cx.req.form("jours").trim().parse::<i64>().ok().filter(|d| (1..=ENROLL_MAX_DAYS).contains(d));
    let count = cx.req.form("nombre").trim().parse::<i64>().ok().filter(|n| (1..=ENROLL_MAX_STATIONS).contains(n));
    if name.is_empty() {
        return deploy_page(cx, &account, &org, None, Some(Notice::OrgNameMissing));
    }
    let (Some(days), Some(count)) = (days, count) else { return deploy_page(cx, &account, &org, None, Some(Notice::BadNumber)) };
    // « Qui peut l'ouvrir ? » : les Propriétaires et Administrateurs seulement (vide), toute l'équipe, ou un groupe.
    let whole_org = cx.req.form("groupe") == "org";
    let grp = match cx.req.form("groupe") {
        "" | "org" => None,
        g => match g.parse::<i64>().ok().filter(|g| acc.db().group_name(org.id, *g).ok().flatten().is_some()) {
            Some(g) => Some(g),
            None => return deploy_page(cx, &account, &org, None, Some(Notice::NotAllowed)),
        },
    };
    let opened = grp.is_some() || whole_org;
    let rights = if opened { form_rights(&cx) } else { Default::default() };
    if opened && rights.is_empty() {
        return deploy_page(cx, &account, &org, None, Some(Notice::NoRights));
    }
    // « Ranger dans le groupe » : un groupe d'ordinateurs de l'équipe.
    let sgroup = match cx.req.form("groupe_ordinateurs") {
        "" => None,
        g => match g.parse::<i64>().ok().filter(|g| acc.db().station_group_name(org.id, *g).ok().flatten().is_some()) {
            Some(g) => Some(g),
            None => return deploy_page(cx, &account, &org, None, Some(Notice::NotAllowed)),
        },
    };
    let token = new_enroll_token();
    let hint: String = token.chars().take(9).collect();
    let created = acc.db().create_enroll_token(org.id, &name, &token_hash(&token), &hint, count, grp, whole_org, &rights, sgroup, account.id, cx.now, cx.now + days * 86_400);
    if let Err(e) = created {
        tracing::warn!("jeton d’enrôlement : {e:#}");
        return cx.failed();
    }
    log(&cx, &org, &account, "jeton_cree", json!({ "token": name }));
    tracing::info!("jeton d’enrôlement créé ({count} Stations, {days} jours, droits {})", rights.iter().map(Right::as_str).collect::<Vec<_>>().join(","));
    // Qui pourra les ouvrir : relu dans la base, comme la liste des jetons.
    let who = acc.db().enroll_tokens(org.id).unwrap_or_default().into_iter().find(|t| t.hint == hint).map(|t| console::token_who(cx.lang, &t)).unwrap_or_default();
    deploy_page(cx, &account, &org, Some((token, who)), None)
}

/// `POST /compte/organisation/jetons/revoquer`.
pub(super) fn token_revoke(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let acc = cx.acc;
    let (org, _) = managed!(cx, account, Tab::Computers);
    let Ok(id) = cx.req.form("jeton").parse::<i64>() else { return deploy_page(cx, &account, &org, None, None) };
    if !acc.db().revoke_enroll_token(org.id, id, cx.now).unwrap_or(false) {
        return deploy_page(cx, &account, &org, None, None);
    }
    let name = acc.db().enroll_tokens(org.id).unwrap_or_default().into_iter().find(|t| t.id == id).map(|t| t.name).unwrap_or_default();
    log(&cx, &org, &account, "jeton_revoque", json!({ "token": name }));
    deploy_page(cx, &account, &org, None, Some(Notice::TokenRevoked))
}

// --- Groupes d'ordinateurs ---------------------------------------------------------

/// Le groupe d'ordinateurs du formulaire (`groupe`), s'il est à cette organisation : `(id, nom)`.
fn sgroup_of(cx: &Cx<'_>, org: &Org) -> Option<(i64, String)> {
    let id = cx.req.form("groupe").parse::<i64>().ok()?;
    let name = cx.acc.db().station_group_name(org.id, id).ok().flatten()?;
    Some((id, name))
}

/// `POST /compte/organisation/groupes-ordinateurs/creer` : `nom`.
pub(super) fn sgroup_create(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let (org, role) = managed!(cx, account, Tab::Computers);
    let name = clean_org_name(cx.req.form("nom"));
    if name.is_empty() {
        return show(cx, &account, &org, role, Tab::Computers, Some(Notice::OrgNameMissing));
    }
    let created = cx.acc.db().create_station_group(org.id, &name, cx.now);
    match created {
        Ok(Some(_)) => {
            log(&cx, &org, &account, "groupe_ordinateurs_cree", json!({ "group": name }));
            show(cx, &account, &org, role, Tab::Computers, Some(Notice::GroupCreated))
        }
        Ok(None) => show(cx, &account, &org, role, Tab::Computers, Some(Notice::GroupTaken)),
        Err(_) => cx.failed(),
    }
}

/// `POST /compte/organisation/groupes-ordinateurs/supprimer` : `groupe` (ses droits donnés partent avec lui).
pub(super) fn sgroup_delete(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let (org, role) = managed!(cx, account, Tab::Computers);
    let Some((id, name)) = sgroup_of(&cx, &org) else { return show(cx, &account, &org, role, Tab::Computers, None) };
    if !cx.acc.db().delete_station_group(org.id, id).unwrap_or(false) {
        return show(cx, &account, &org, role, Tab::Computers, None);
    }
    log(&cx, &org, &account, "groupe_ordinateurs_supprime", json!({ "group": name }));
    show(cx, &account, &org, role, Tab::Computers, Some(Notice::GroupDeleted))
}

/// `POST /compte/organisation/groupes-ordinateurs/ordinateur` : `groupe`, `ordinateur`, `action` (`ajouter`, `retirer`).
pub(super) fn sgroup_station(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let acc = cx.acc;
    let (org, role) = managed!(cx, account, Tab::Computers);
    let Some((id, name)) = sgroup_of(&cx, &org) else { return show(cx, &account, &org, role, Tab::Computers, None) };
    let station = cx.req.form("ordinateur").to_string();
    let inside = cx.req.form("action") == "ajouter";
    // Seulement un ordinateur de la famille ou de l'équipe (vérifié par la base aussi).
    let row = acc.db().station(&station).ok().flatten().filter(|s| s.org == Some(org.id));
    let Some(row) = row else { return show(cx, &account, &org, role, Tab::Computers, Some(Notice::NotAllowed)) };
    if !acc.db().set_station_group_member(org.id, id, &row.id, inside).unwrap_or(false) {
        return show(cx, &account, &org, role, Tab::Computers, None);
    }
    let kind = if inside { "groupe_ordinateurs_ajoute" } else { "groupe_ordinateurs_retire" };
    log(&cx, &org, &account, kind, json!({ "station": row.name, "group": name }));
    show(cx, &account, &org, role, Tab::Computers, Some(Notice::GroupChanged))
}

/// `POST /compte/organisation/groupes-ordinateurs/ouvrir` : `groupe`, `a` (`org`, `grp:<n>`, `compte:<n>`), droits, `fin`.
pub(super) fn sgroup_open(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let acc = cx.acc;
    let (org, role) = managed!(cx, account, Tab::Computers);
    let Some((id, name)) = sgroup_of(&cx, &org) else { return show(cx, &account, &org, role, Tab::Computers, None) };
    let rights = form_rights(&cx);
    if rights.is_empty() {
        return show(cx, &account, &org, role, Tab::Computers, Some(Notice::NoRights));
    }
    let Some(until) = parse_until_tz(cx.req.form("fin"), cx.now, tz_of(&cx)) else {
        return show(cx, &account, &org, role, Tab::Computers, Some(Notice::BadDate));
    };
    // À qui : toute l'organisation, un de ses groupes de personnes, un de ses membres.
    let target = cx.req.form("a").to_string();
    let found = {
        let db = acc.db();
        match target.split_once(':') {
            None if target == "org" => Some((GroupTarget::Org(org.id), org.name.clone())),
            Some(("grp", g)) => g.parse::<i64>().ok().and_then(|g| db.group_name(org.id, g).ok().flatten().map(|n| (GroupTarget::People(g), n))),
            Some(("compte", a)) => a
                .parse::<i64>()
                .ok()
                .filter(|a| db.org_role(org.id, *a).ok().flatten().is_some())
                .and_then(|a| db.account(a).ok().flatten())
                .map(|a| (GroupTarget::Member(a.id), if a.name.is_empty() { a.email } else { a.name })),
            _ => None,
        }
    };
    let Some((to, to_name)) = found else { return show(cx, &account, &org, role, Tab::Computers, Some(Notice::NotAllowed)) };
    if let Err(e) = acc.db().grant_station_group(id, to, &rights, until, account.id, cx.now) {
        tracing::warn!("ouvrir un groupe d’ordinateurs : {e:#}");
        return cx.failed();
    }
    cx.audit(Some(account.id), "groupe_ordinateurs_ouvert");
    log(&cx, &org, &account, "groupe_ordinateurs_ouvert", json!({ "group": name, "to": to_name, "rights": rights_text(&rights) }));
    show(cx, &account, &org, role, Tab::Computers, Some(Notice::AccessChanged))
}

/// `POST /compte/organisation/groupes-ordinateurs/retirer` : `groupe`, `acces`.
pub(super) fn sgroup_remove(cx: Cx<'_>) -> Reply {
    let account = signed_in!(cx);
    let acc = cx.acc;
    let (org, role) = managed!(cx, account, Tab::Computers);
    let Ok(grant) = cx.req.form("acces").parse::<i64>() else { return show(cx, &account, &org, role, Tab::Computers, None) };
    let removed = acc.db().delete_group_grant(org.id, grant).ok().flatten();
    let Some(removed) = removed else { return show(cx, &account, &org, role, Tab::Computers, None) };
    let to = match removed.subject {
        Subject::Person { name, email, .. } => if name.is_empty() { email } else { name },
        Subject::Invite { email } => email,
        Subject::Org { name, .. } => name,
        Subject::Group { name, .. } => name,
    };
    log(&cx, &org, &account, "groupe_ordinateurs_ferme", json!({ "group": removed.group_name, "to": to }));
    show(cx, &account, &org, role, Tab::Computers, Some(Notice::AccessRemoved))
}
