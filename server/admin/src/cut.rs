//! La fin d'un accès, à un seul endroit (docs/droits.md, « Retrait »).
//!
//! Tout ce qui retire un accès passe par [`access`], qui ferme ce que cet
//! accès tenait ouvert, dans cet ordre : ses autorisations par le relais, ce
//! qu'Admin tient (session, places, prêt), puis ses sessions dans Kyber. Un
//! Kyber muet ne retarde donc rien d'autre. Une nouveauté qui garde quelque
//! chose d'ouvert pour un appareil se ferme ici aussi.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::AppState;
use crate::accounts::{KYBER_USER, kyber_user};
use crate::display::now_secs;
use crate::i18n::Msg;
use crate::rights;

/// Une app qui n'a pas fini à temps garde son accès : refusée seulement le
/// temps de fermer sa session, elle peut revenir aussitôt.
const SHORT_BAN: u64 = 3;
/// Une app à qui l'on a demandé de finir a ce temps pour le faire (un signe de
/// vie toutes les 5 s) ; ensuite, on la coupe. Un prêt qui commence attend moins.
const OVERDUE: u64 = 20;
const LOAN_WAIT: Duration = Duration::from_secs(7);

/// Les noms à tenir hors de Kyber tant que leur dernier jeton vaut. Il ne
/// répond pas, ou il a redémarré et oublié ses refus : l'ordre est redit
/// ([`repeat`]).
#[derive(Default)]
pub struct Cuts {
    names: Mutex<HashMap<String, Cut>>,
    /// Un ordre à la fois : un refus levé ne l'est pas avant d'avoir été donné.
    turn: tokio::sync::Mutex<()>,
}

#[derive(Clone)]
struct Cut {
    until: Instant,
    /// Le lancement de Kyber qui l'a fait (`None` : pas encore fait).
    done: Option<Option<String>>,
    /// Pour un prêt : levé à sa fin.
    loan: bool,
}

/// Qui n'a plus accès.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Who {
    /// Un compte Kyber : celui d'un appareil, ou d'un compte KyberNow entier.
    Account(String),
    /// Un seul appareil d'un compte KyberNow (son entrée dans la liste).
    Entry(String),
    /// Tous les comptes KyberNow.
    KyberNow,
    /// Tout ce qui passe par le relais, invités compris.
    Relay,
    /// Les appareils qui passent par le relais ; un partage et un prêt restent.
    Away,
    /// Tous les appareils, qu'une session soit ouverte ou non : un ami prend l'ordinateur.
    Everyone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// Compte supprimé : appareil retiré, invitation échue ou supprimée.
    Removed,
    Blocked,
    /// Il n'est plus de confiance : sa session continue, ce qui demandait ce droit finit.
    RightLost,
    /// « Accepter les comptes KyberNow » ou « Accès hors de chez vous » coupé.
    Off,
    RelayChanged,
    Detached,
    Lent,
}

/// Coupe cet accès maintenant.
pub async fn access(s: &AppState, who: &Who, why: Why) {
    tracing::debug!("accès coupé : {who:?} ({why:?})");
    if why == Why::RightLost {
        // Rien d'ouvert ne le demande encore : les réglages relisent le rôle à
        // chaque requête. Ce qui en dépend s'ajoute ici.
        return;
    }
    by_relay(s, who);
    // La session en cours, avant de lui demander de finir : son nom dans Kyber.
    let live = s.activity.live();
    match who {
        Who::Account(user) => {
            session(s, user, why).await;
            for id in entries_of(s, user) {
                places(s, &id).await;
            }
        }
        Who::Entry(id) => {
            if let Some(user) = user_of(s, id)
                && !other_alone(s, &user, id).await
            {
                session(s, &user, why).await;
            }
            places(s, id).await;
        }
        Who::KyberNow => {
            // Ce qu'Admin sait d'abord, puis ce que Kyber voit.
            let live = live.map(|l| l.user).filter(|u| u.starts_with(KYBER_USER));
            if let Some(user) = &live {
                session(s, user, why).await;
            }
            for guest in s.share.guests().into_iter().filter(|g| g.device.starts_with("kn-")) {
                let _ = crate::share_api::remove_guest(s, &guest.id).await;
            }
            if let Some(id) = s.lend.loan().and_then(|l| l.who.friend).filter(|f| f.starts_with("kn-")) {
                crate::lend_api::drop_borrower(s, &id);
            }
            let mut users: Vec<String> = rights::kyber_sessions(s).await.unwrap_or_default().into_iter().map(|(u, _)| u).collect();
            users.retain(|u| u.starts_with(KYBER_USER) && Some(u) != live.as_ref());
            users.sort();
            users.dedup();
            for user in users {
                session(s, &user, why).await;
            }
        }
        Who::Relay | Who::Away => {}
        Who::Everyone => {
            s.activity.request_end();
            let begun = Instant::now();
            while s.activity.live().is_some() && begun.elapsed() < LOAN_WAIT {
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            // Partie d'elle-même ou non, son dernier jeton ne la ramène pas pendant le prêt.
            s.relay.revoke_sessions(None);
            if let Some(live) = live {
                order(s, &live.kyber_name, true);
            }
            if s.activity.live().is_some() {
                s.activity.drop_live(Msg::new("events.lendTookOver"));
            }
        }
    }
}

/// Comme [`access`], sans attendre : le relais se ferme avant de rendre la main.
pub fn soon(s: &AppState, who: Who, why: Why) {
    by_relay(s, &who);
    let Ok(runtime) = tokio::runtime::Handle::try_current() else { return };
    let s = s.clone();
    runtime.spawn(async move { access(&s, &who, why).await });
}

/// Une app à qui l'on a demandé de finir et qui reste : on ferme pour elle.
pub async fn overdue(s: &AppState) {
    let late = |l: &crate::activity::Live| l.end_since.is_some_and(|at| now_secs().saturating_sub(at) >= OVERDUE);
    let Some(live) = s.activity.live().filter(late) else { return };
    tracing::info!("{} n'a pas fini sa session quand on le lui a demandé : elle est coupée", live.name);
    s.relay.revoke_device(&live.device_id);
    rights::cut_in_kyber(s, &live.kyber_name, SHORT_BAN).await;
    // Kyber a pu mettre 4 s à répondre : un autre a peut-être pris la main.
    if s.activity.live().is_some_and(|l| l.device_id == live.device_id && l.started_at == live.started_at) {
        s.activity.drop_live(Msg::new("events.noSignal"));
    }
}

/// Ce que le relais laissait passer.
fn by_relay(s: &AppState, who: &Who) {
    match who {
        Who::Account(user) => {
            s.relay.revoke_account(user, None);
            let entries = entries_of(s, user);
            s.relay.revoke_consoles_of(|holder| holder == user || entries.iter().any(|id| holder == device(id)));
        }
        Who::Entry(id) => {
            s.relay.revoke_consoles_of(|holder| holder == device(id));
            if let Some(user) = user_of(s, id) {
                // L'appareil annonce lui-même son identifiant : seul celui qu'on sait être à un autre reste.
                s.relay.revoke_account(&user, other_live(s, &user, id).as_deref());
            }
        }
        Who::KyberNow => {
            s.relay.revoke_accounts_like(KYBER_USER);
            s.relay.revoke_consoles_of(|holder| holder.starts_with("kn-"));
        }
        Who::Relay => s.relay.revoke_all(),
        Who::Away => s.relay.revoke_devices(),
        // Celle à qui l'on demande de finir garde le relais le temps de le faire. Une
        // partie sur une console n'est pas à l'ordinateur prêté : elle continue, mais
        // par le relais seul (docs/connexion-directe.md).
        Who::Everyone => {
            s.relay.close_direct();
            s.relay.revoke_sessions(s.activity.live().map(|l| l.device_id).as_deref());
        }
    }
}

/// Sa session finit : dans Admin tout de suite, dans Kyber sans faire attendre
/// la requête (arrêté, il met 4 s à ne pas répondre). Un compte supprimé y est
/// refusé jusqu'à ce que Kyber ait relu ses comptes ([`rights::hold_cuts`]).
async fn session(s: &AppState, user: &str, why: Why) {
    // Décidé sur le compte, fermé sous le nom que Kyber connaît.
    let named = s.activity.live().filter(|l| l.user == user && l.kyber_name != user).map(|l| l.kyber_name);
    rights::end_here(s, user).await;
    if why == Why::Removed {
        rights::hold(s, user, true);
    }
    order(s, user, false);
    if let Some(name) = named {
        order(s, &name, false);
    }
}

/// Coupe ce nom dans Kyber, et l'y refuse le temps que son dernier jeton échoie.
fn order(s: &AppState, name: &str, loan: bool) {
    {
        let mut cuts = s.cuts.names.lock().unwrap();
        // Un retrait ne se lève pas avec le prêt.
        let loan = loan && cuts.get(name).is_none_or(|c| c.loan || c.until <= Instant::now());
        cuts.insert(name.to_string(), Cut { until: Instant::now() + Duration::from_secs(rights::BAN_SECONDS), done: None, loan });
    }
    let (s, name) = (s.clone(), name.to_string());
    tokio::spawn(async move { say(&s, &name).await });
}

async fn say(s: &AppState, name: &str) {
    let _turn = s.cuts.turn.lock().await;
    let Some(left) = s.cuts.names.lock().unwrap().get(name).map(|c| c.until.saturating_duration_since(Instant::now())) else { return };
    let run = s.service.run_id();
    let done = rights::cut_in_kyber(s, name, left.as_secs().max(1)).await;
    if done && let Some(c) = s.cuts.names.lock().unwrap().get_mut(name) {
        c.done = Some(run);
    }
}

/// Toutes les 5 s : ce que Kyber n'a pas encore fait, ou qu'il a oublié en
/// redémarrant.
pub async fn repeat(s: &AppState) {
    let waiting: Vec<(String, Option<Option<String>>)> = {
        let mut cuts = s.cuts.names.lock().unwrap();
        cuts.retain(|_, c| c.until > Instant::now());
        cuts.iter().map(|(name, c)| (name.clone(), c.done.clone())).collect()
    };
    if waiting.is_empty() {
        return;
    }
    // Un Kyber dont on ne sait pas s'il a redémarré : l'ordre se redit à chaque fois.
    let run = s.service.run_id();
    for (name, done) in waiting {
        if run.is_none() || done != Some(run.clone()) {
            say(s, &name).await;
        }
    }
}

/// Le prêt est fini : ceux qu'il tenait dehors peuvent revenir aussitôt.
pub async fn lift_loan(s: &AppState) {
    let _turn = s.cuts.turn.lock().await;
    let names: Vec<String> = {
        let mut cuts = s.cuts.names.lock().unwrap();
        let names = cuts.iter().filter(|(_, c)| c.loan).map(|(n, _)| n.clone()).collect();
        cuts.retain(|_, c| !c.loan);
        names
    };
    for name in names {
        rights::cut_in_kyber(s, &name, 0).await;
    }
}

/// Débloqué : Kyber finit le refus déjà demandé, sans qu'on le lui redise.
pub fn forget(s: &AppState, user: &str) {
    s.cuts.names.lock().unwrap().remove(user);
}

/// Ses places dans un partage, son prêt.
async fn places(s: &AppState, entry: &str) {
    let id = device(entry);
    for guest in s.share.guests().into_iter().filter(|g| g.device == id) {
        let _ = crate::share_api::remove_guest(s, &guest.id).await;
    }
    crate::lend_api::drop_borrower(s, &id);
}

fn device(entry: &str) -> String {
    format!("kn-{entry}")
}

/// Les appareils d'un compte KyberNow, bloqués compris ; aucun pour un autre compte.
fn entries_of(s: &AppState, user: &str) -> Vec<String> {
    s.accounts.entries().into_iter().filter(|e| kyber_user(&e.account) == user).map(|e| e.id).collect()
}

fn user_of(s: &AppState, entry: &str) -> Option<String> {
    s.accounts.entries().into_iter().find(|e| e.id == entry).map(|e| kyber_user(&e.account))
}

/// L'appareil en session sous ce compte, si l'on sait que c'en est un autre.
fn other_live(s: &AppState, user: &str, entry: &str) -> Option<String> {
    let live = s.activity.live().filter(|l| l.user == user)?;
    live.entry.is_some_and(|e| e != entry).then_some(live.device_id)
}

/// Kyber connaît le compte, pas l'appareil. Une seule session, que l'on sait
/// être celle d'un autre appareil du compte : elle reste. Sinon, tout se coupe,
/// et le dernier jeton de l'appareil ne sert plus.
async fn other_alone(s: &AppState, user: &str, entry: &str) -> bool {
    if other_live(s, user, entry).is_none() {
        return false;
    }
    rights::kyber_sessions(s).await.is_some_and(|l| l.iter().filter(|(u, _)| u == user).count() <= 1)
}
