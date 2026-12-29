//! La fin d'un accès, à un seul endroit (docs/droits.md, « Retrait »).
//!
//! Tout ce qui retire un accès passe par [`access`], qui ferme ce que cet
//! accès tenait ouvert, dans cet ordre : ses autorisations par le relais, ce
//! qu'Admin tient (session, places, prêt), puis ses sessions dans Kyber. Un
//! Kyber muet ne retarde donc rien d'autre. Une nouveauté qui garde quelque
//! chose d'ouvert pour un appareil se ferme ici aussi.

use std::time::Duration;

use crate::AppState;
use crate::accounts::{KYBER_USER, kyber_user};
use crate::display::now_secs;
use crate::i18n::Msg;
use crate::rights;

/// Un compte refusé seulement le temps de fermer sa session : il garde son
/// accès, et peut revenir aussitôt.
const SHORT_BAN: u64 = 3;
/// Une app à qui l'on a demandé de finir a ce temps pour le faire (un signe de
/// vie toutes les 5 s) ; ensuite, on la coupe.
const OVERDUE: u64 = 20;
/// Kyber n'a pas répondu : on le lui redit, sans dépasser la vie de ses jetons.
const AGAIN: Duration = Duration::from_secs(5);
const TRIES: u32 = 24;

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
    /// L'appareil en session, quel qu'il soit : un ami prend l'ordinateur.
    Everyone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// Compte supprimé : appareil retiré, invitation échue ou supprimée.
    Removed,
    Blocked,
    /// « Accepter les comptes KyberNow » ou « Accès hors de chez vous » coupé.
    Off,
    RelayChanged,
    Detached,
    Lent,
}

/// Coupe cet accès maintenant.
pub async fn access(s: &AppState, who: &Who, why: Why) {
    tracing::debug!("accès coupé : {who:?} ({why:?})");
    by_relay(s, who);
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
            let live = s.activity.live().map(|l| l.user).filter(|u| u.starts_with(KYBER_USER));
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
            if let Some(live) = s.activity.live() {
                rights::cut_in_kyber(s, &live.user, SHORT_BAN).await;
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
    rights::cut_in_kyber(s, &live.user, SHORT_BAN).await;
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
        Who::Everyone => s.relay.revoke_sessions(),
    }
}

/// Sa session finit : dans Admin tout de suite, dans Kyber sans faire attendre
/// la requête (arrêté, il met 4 s à ne pas répondre). Un compte supprimé y est
/// refusé jusqu'à ce que Kyber ait relu ses comptes ([`rights::hold_cuts`]).
async fn session(s: &AppState, user: &str, why: Why) {
    rights::end_here(s, user).await;
    let held = why == Why::Removed;
    if held {
        rights::hold(s, user, true);
    }
    let (s, user) = (s.clone(), user.to_string());
    tokio::spawn(async move {
        for _ in 0..TRIES {
            if rights::cut_in_kyber(&s, &user, rights::BAN_SECONDS).await {
                return;
            }
            if held {
                return rights::hold(&s, &user, false);
            }
            if matches!(rights::who_is_there(&s).await, rights::There::Nobody) {
                return;
            }
            tokio::time::sleep(AGAIN).await;
        }
    });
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
    s.accounts.entry_in_session(&live.device_id).filter(|e| e != entry).map(|_| live.device_id)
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
