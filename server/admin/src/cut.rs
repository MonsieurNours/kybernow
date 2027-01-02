//! La fin d'un accès, à un seul endroit (docs/droits.md, « Retrait »).
//!
//! Tout ce qui retire un accès passe par [`access`], qui ferme ce que cet
//! accès tenait ouvert, dans cet ordre : ses autorisations par le relais, ce
//! qu'Admin tient (session, places, prêt), puis ses sessions dans Kyber. Un
//! Kyber muet ne retarde donc rien d'autre. Une nouveauté qui garde quelque
//! chose d'ouvert pour un appareil se ferme ici aussi.

use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::AppState;
use crate::accounts::{KYBER_USER, kyber_user};
use crate::display::now_secs;
use crate::i18n::Msg;
use crate::rights;

/// Une app qui n'a pas fini à temps garde son accès : refusée seulement le
/// temps de fermer sa session, elle peut revenir aussitôt.
const SHORT: Duration = Duration::from_secs(3);
/// Un accès retiré : le temps que son dernier jeton échoie.
const REFUSED: Duration = Duration::from_secs(rights::BAN_SECONDS);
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
    /// Le numéro du dernier ordre : ce qui se finit ne vaut que pour le sien.
    last: AtomicU64,
    /// Un ordre à la fois : un refus levé ne l'est pas avant d'avoir été donné.
    turn: tokio::sync::Mutex<()>,
}

#[cfg(test)]
impl Cuts {
    pub fn closes(&self, name: &str) -> bool {
        self.names.lock().unwrap().contains_key(name)
    }
}

#[derive(Clone)]
struct Cut {
    number: u64,
    /// Le lancement de Kyber quand on l'a demandé.
    asked: Option<String>,
    until: Instant,
    /// Le lancement de Kyber qui l'a fait (`None` : pas encore fait).
    done: Option<Option<String>>,
    /// Kyber ne tourne pas : plus aucune session, il ne reste que le refus.
    gone: bool,
    /// Pour un prêt : levé à sa fin.
    loan: bool,
    /// Sa session est passée à un autre appareil : levé quand la personne en
    /// ouvre une sous ce compte.
    left: bool,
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
    // Ses demandes et ce qu'il a ouvert d'un autre appareil (docs/ecran-en-plus.md).
    crate::near_api::cut(s, who, why);
    if why == Why::RightLost {
        // Sa session continue : les réglages relisent le rôle à chaque requête.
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
            // Un appareil peut prendre la main pendant qu'on attend : chaque nom vu compte.
            let mut names: BTreeSet<String> = live.map(|l| l.kyber_name).into_iter().collect();
            let begun = Instant::now();
            while let Some(now) = s.activity.live() {
                if !now.end_requested {
                    s.activity.request_end();
                }
                names.insert(now.kyber_name);
                if begun.elapsed() >= LOAN_WAIT {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            // Parties d'elles-mêmes ou non, leur dernier jeton ne les ramène pas
            // pendant le prêt ; de même pour tout ce que Kyber voit, sauf l'ami.
            s.relay.revoke_sessions(None);
            for name in &names {
                order(s, name, REFUSED, true);
            }
            let friend = s.lend.loan().map(|l| l.kyber_user());
            for (name, _) in rights::kyber_sessions(s).await.unwrap_or_default() {
                if Some(&name) != friend.as_ref() && names.insert(name.clone()) {
                    order(s, &name, REFUSED, true);
                }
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
    let names = names_of(&live);
    for name in &names {
        order(s, name, SHORT, false);
    }
    for name in &names {
        say(s, name).await;
    }
    // Kyber a pu mettre 4 s à répondre : un autre a peut-être pris la main.
    if s.activity.live().is_some_and(|l| l.device_id == live.device_id && l.started_at == live.started_at) {
        s.activity.drop_live(Msg::new("events.noSignal"));
    }
}

/// Un appareil prend la main et l'autre n'a pas répondu : sa session se ferme
/// dans Kyber, sans refus, le nouveau pouvant venir avec le même compte.
pub async fn replaced(s: &AppState, live: &crate::activity::Live, by: &str) {
    s.relay.revoke_device(&live.device_id);
    for name in names_of(live) {
        let turn = s.cuts.turn.lock().await;
        let done = rights::cut_in_kyber(s, &name, ban_for(s, &name, Duration::ZERO)).await;
        drop(turn);
        // Redit seulement si cela ne peut pas fermer celle du nouveau.
        if !done && name != by {
            order(s, &name, SHORT, false);
        }
    }
}

/// Les noms sous lesquels Kyber peut connaître cette session : le sien, et celui
/// de son compte. Passée d'un appareil à l'autre, elle porte un nom à elle, et
/// un jeton au nom du compte peut encore valoir.
fn names_of(live: &crate::activity::Live) -> Vec<String> {
    let mut names = vec![live.kyber_name.clone()];
    if live.user != live.kyber_name {
        names.push(live.user.clone());
    }
    names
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
    order(s, user, REFUSED, false);
    if let Some(name) = named {
        order(s, &name, REFUSED, false);
    }
}

/// Ce qu'un appareil recevait sous ce nom à lui (`kn-near-…`) est fini : Kyber
/// le ferme, et son dernier jeton ne le rouvre pas. Redit tant qu'il le faut.
pub fn name(s: &AppState, name: &str) {
    order(s, name, REFUSED, false);
}

/// Sa session est passée à un autre appareil (docs/envoyer.md) : son dernier
/// jeton n'y rouvre rien, mais la personne peut revenir ([`welcome`]).
pub fn left(s: &AppState, name: &str) {
    let fresh = !s.cuts.names.lock().unwrap().get(name).is_some_and(|c| c.until > Instant::now());
    order(s, name, REFUSED, false);
    // Un refus déjà donné pour une autre raison reste ce qu'il est.
    if fresh && let Some(c) = s.cuts.names.lock().unwrap().get_mut(name) {
        c.left = true;
    }
}

/// Ferme ses sessions dans Kyber, sans l'en tenir dehors : il revient aussitôt.
pub async fn once(s: &AppState, user: &str) {
    let _turn = s.cuts.turn.lock().await;
    for refuse in [Duration::from_secs(1), Duration::ZERO] {
        rights::cut_in_kyber(s, user, ban_for(s, user, refuse)).await;
    }
}

/// Kyber a fermé les sessions de ce nom, ou ne tourne plus.
pub fn done(s: &AppState, name: &str) -> bool {
    s.cuts.names.lock().unwrap().get(name).is_some_and(|c| c.done.is_some() || c.gone)
}

/// Un appareil de ce compte ouvre une session : le refus laissé par un passage
/// est levé. Un accès retiré, lui, le reste.
pub async fn welcome(s: &AppState, user: &str) {
    // Presque toujours rien : une connexion ordinaire n'attend jamais Kyber ici.
    if !s.cuts.names.lock().unwrap().get(user).is_some_and(|c| c.left) {
        return;
    }
    let _turn = s.cuts.turn.lock().await;
    let lifted = {
        let mut cuts = s.cuts.names.lock().unwrap();
        let mine = cuts.get(user).is_some_and(|c| c.left);
        mine && cuts.remove(user).is_some()
    };
    if lifted && ban_for(s, user, Duration::ZERO) == 0 {
        rights::cut_in_kyber(s, user, 0).await;
    }
}

/// Suspendu : fermé dans Kyber comme à sa fin, et refusé, mais son écran reste
/// en place. [`resume`] le rouvre.
pub fn pause(s: &AppState, name: &str) {
    order(s, name, REFUSED, false);
}

/// Il peut revenir tout de suite. Faux : Kyber n'a pas levé son refus.
pub async fn resume(s: &AppState, name: &str) -> bool {
    let _turn = s.cuts.turn.lock().await;
    s.cuts.names.lock().unwrap().remove(name);
    rights::cut_in_kyber(s, name, 0).await
}

/// Coupe ce nom dans Kyber, et l'y refuse pendant ce temps. Un refus plus long
/// déjà donné n'est jamais raccourci, et un retrait ne se lève pas avec le prêt.
fn order(s: &AppState, name: &str, refuse: Duration, loan: bool) {
    {
        let mut cuts = s.cuts.names.lock().unwrap();
        let now = Instant::now();
        let old = cuts.get(name).filter(|c| c.until > now);
        let loan = loan && old.is_none_or(|c| c.loan);
        let until = old.map_or(now, |c| c.until).max(now + refuse);
        cuts.insert(name.to_string(), Cut { number: s.cuts.last.fetch_add(1, Ordering::Relaxed), asked: s.service.run_id(), until, done: None, gone: false, loan, left: false });
    }
    let (s, name) = (s.clone(), name.to_string());
    tokio::spawn(async move { say(&s, &name).await });
}

/// Le refus à demander, en secondes : au moins ce que ce nom doit déjà
/// attendre, d'où que vienne l'ordre. Kyber, lui, ne garde que le dernier dit.
fn ban_for(s: &AppState, name: &str, want: Duration) -> u64 {
    if s.pending_access.refused().iter().any(|n| n == name) {
        return rights::BAN_SECONDS;
    }
    let left = s.cuts.names.lock().unwrap().get(name).map_or(Duration::ZERO, |c| c.until.saturating_duration_since(Instant::now()));
    want.max(left).as_secs_f64().ceil().max(crate::screen::refused_for(s, name) as f64) as u64
}

async fn say(s: &AppState, name: &str) {
    say_to(s, name, s.service.run_id()).await;
}

/// `run` : le lancement de Kyber en ce moment (le lire coûte un programme sur Mac).
async fn say_to(s: &AppState, name: &str, run: Option<String>) {
    let _turn = s.cuts.turn.lock().await;
    // Fait entre-temps, ou levé.
    let Some(number) = s.cuts.names.lock().unwrap().get(name).filter(|c| c.due(&run)).map(|c| c.number) else { return };
    // Une seconde au moins : le temps que la session se ferme.
    let done = rights::cut_in_kyber(s, name, ban_for(s, name, Duration::from_secs(1))).await;
    let gone = !done && matches!(rights::who_is_there(s).await, rights::There::Nobody);
    // Un ordre donné pendant ce temps reste à faire.
    if let Some(c) = s.cuts.names.lock().unwrap().get_mut(name).filter(|c| c.number == number) {
        c.gone = gone;
        if done {
            c.done = Some(run);
        }
    }
}

impl Cut {
    /// À dire, ou à redire : pas fait, ou Kyber a redémarré et l'a oublié (on
    /// ne sait pas toujours s'il l'a fait).
    fn due(&self, run: &Option<String>) -> bool {
        match &self.done {
            // Le refus passé, il ne reste qu'une session à fermer ; elle est partie
            // avec le Kyber d'alors s'il a redémarré.
            None => self.until > Instant::now() || self.asked == *run,
            Some(by) => self.until > Instant::now() && (run.is_none() || by != run),
        }
    }
}

/// Toutes les 5 s : ce que Kyber n'a pas encore fait, aussi longtemps qu'il le
/// faut, ou qu'il a oublié en redémarrant.
pub async fn repeat(s: &AppState) {
    if s.cuts.names.lock().unwrap().is_empty() {
        return;
    }
    let run = s.service.run_id();
    let due: Vec<String> = {
        let mut cuts = s.cuts.names.lock().unwrap();
        // Un prêt dure : ce qu'il tient dehors l'est jusqu'à sa fin, même un
        // compte qui se reconnecterait avec son mot de passe.
        let lent = s.lend.loan().is_some();
        for c in cuts.values_mut().filter(|c| lent && c.loan && c.until.saturating_duration_since(Instant::now()) < REFUSED / 2) {
            (c.until, c.done) = (Instant::now() + REFUSED, None);
        }
        cuts.retain(|_, c| c.until > Instant::now() || (c.done.is_none() && !c.gone && c.due(&run)));
        cuts.iter().filter(|(_, c)| c.due(&run)).map(|(name, _)| name.clone()).collect()
    };
    for name in due {
        say_to(s, &name, run.clone()).await;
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
        // Refusé aussi pour une autre raison : ce refus-là reste.
        if ban_for(s, &name, Duration::ZERO) == 0 {
            rights::cut_in_kyber(s, &name, 0).await;
        }
    }
}

/// Pour les essais : tous les refus arrivent à ce qu'il leur reste.
#[cfg(test)]
pub fn left_for_tests(s: &AppState, left: Duration) {
    for c in s.cuts.names.lock().unwrap().values_mut() {
        c.until = Instant::now() + left;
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
    // La session en cours peut porter un nom à elle : sous celui du compte, il
    // n'y a alors que celle qu'on retire.
    let own = s.activity.live().filter(|l| l.user == user && l.kyber_name != user).is_some();
    rights::kyber_sessions(s).await.is_some_and(|l| l.iter().filter(|(u, _)| u == user).count() <= usize::from(!own))
}
