//! Les appareils proches et ce qu'on leur demande (docs/ecran-en-plus.md,
//! « Trouver un appareil, lui demander ») : la base commune de l'écran en plus
//! et de l'envoi d'une session ou d'une fenêtre.
//!
//! Une app ouverte se présente ici et attend une nouvelle. Ce module garde
//! l'état et les règles ; il ne parle ni au réseau, ni aux écrans, ni à Kyber
//! (`near_api.rs`). Le temps est passé en paramètre : les essais le choisissent.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::lend::same;

/// Une app attend une nouvelle ce temps au plus, puis redemande.
pub const HOLD: Duration = Duration::from_secs(20);
/// Sans nouvelle demande de sa part pendant ce temps, elle n'est plus là.
const GONE_AFTER: Duration = Duration::from_secs(30);
/// Une demande sans réponse expire.
pub const ASK_LIFE: Duration = Duration::from_secs(60);
/// Le jeton d'une demande acceptée ne vaut plus ensuite.
pub const TICKET_LIFE: Duration = Duration::from_secs(30);
/// Après un refus, le même appareil ne se redemande pas tout de suite.
const REFUSED_REST: Duration = Duration::from_secs(15);
/// Sans signe de vie de qui reçoit pendant ce temps, c'est fini.
pub const BEAT_GRACE: Duration = Duration::from_secs(20);
/// Une demande finie se lit encore ce temps-là : celui qui l'a faite l'apprend.
const TOLD: Duration = Duration::from_secs(45);
/// Appareils et demandes gardés au plus.
const MAX_DEVICES: usize = 50;
const MAX_ASKS: usize = 32;

/// Ce qui est demandé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum What {
    /// Devenir un écran de plus de l'ordinateur.
    Screen,
    /// Recevoir la session de celui qui demande.
    Session,
    /// Rendre la session à celui qui demande (« Reprendre ici »).
    Bring,
    /// Recevoir une seule fenêtre.
    Window,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    Left,
    Right,
}

/// L'écran d'un appareil, en pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Size {
    pub width: u32,
    pub height: u32,
    pub refresh: u32,
    #[serde(default)]
    pub hdr: bool,
}

/// Un appareil qui se présente.
#[derive(Debug, Clone, PartialEq)]
pub struct Arrival {
    /// Son identifiant chez Admin (`rights::device_key`), jamais celui qu'il annonce.
    pub key: String,
    /// Le compte Kyber avec lequel il s'authentifie.
    pub user: String,
    pub name: String,
    pub kind: String,
    pub screen: Option<Size>,
    /// Ce qu'il sait recevoir.
    pub can: Vec<What>,
}

struct Present {
    who: Arrival,
    /// Son attente en cours : une plus récente la remplace.
    turn: u64,
    seen: Instant,
}

/// Qui demande.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asker {
    /// La personne devant l'ordinateur (l'icône, Admin).
    Here,
    Device { key: String, name: String },
}

impl Asker {
    fn key(&self) -> Option<&str> {
        match self {
            Asker::Here => None,
            Asker::Device { key, .. } => Some(key),
        }
    }
}

/// Pourquoi une demande est finie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    Refused,
    /// Personne n'a répondu, ou le jeton n'a pas servi.
    Expired,
    /// Annulée ou arrêtée par celui qui l'a faite.
    Cancelled,
    /// L'appareil visé est parti.
    Gone,
    /// Arrêtée sur l'appareil qui recevait.
    Left,
    /// L'ordinateur n'a pas pu.
    Failed,
    /// Un prêt commence, ou l'ordinateur s'arrête.
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Waiting,
    /// Acceptée : le jeton attend.
    Accepted,
    /// Le jeton a servi.
    Open,
    Ended(End),
}

#[derive(Debug, Clone)]
pub struct Ask {
    pub id: String,
    pub what: What,
    pub from: Asker,
    /// L'appareil qui répond.
    pub to: String,
    to_name: String,
    /// L'appareil qui reçoit l'image, et le seul à pouvoir se servir du jeton.
    pub receiver: String,
    pub place: Place,
    /// La fenêtre envoyée (`What::Window`), telle que l'ordinateur la nomme.
    pub window: Option<String>,
    state: State,
    /// Début de l'état en cours.
    since: Instant,
    ticket: Option<String>,
    /// Le secret de ses signes de vie, une fois ouverte.
    secret: String,
}

impl Ask {
    pub fn secret(&self) -> &str {
        &self.secret
    }

    fn live(&self) -> bool {
        !matches!(self.state, State::Ended(_))
    }
    fn word(&self) -> &'static str {
        match self.state {
            State::Waiting => "waiting",
            State::Accepted => "accepted",
            State::Open => "open",
            State::Ended(_) => "ended",
        }
    }
    /// Ce qu'en voit l'appareil `key`. Le jeton ne se montre qu'à qui reçoit.
    fn view(&self, key: Option<&str>) -> Value {
        let mut v = json!({ "id": self.id, "what": self.what, "to": self.to, "to_name": self.to_name, "state": self.word() });
        if matches!(self.what, What::Screen) {
            v["place"] = json!(self.place);
        }
        if let State::Ended(why) = self.state {
            v["end"] = json!(why);
        }
        if self.state == State::Accepted && key == Some(self.receiver.as_str()) {
            v["ticket"] = json!(self.ticket);
        }
        v
    }
}

/// Une demande refusée d'emblée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum No {
    /// L'app n'est pas ouverte sur cet appareil.
    NotThere,
    /// Il ne sait pas le faire.
    Unable,
    /// Il répond déjà à une demande, ou reçoit déjà quelque chose.
    Busy,
    /// Il vient de refuser.
    TooSoon,
    Unknown,
}

/// Une nouvelle demande.
pub struct Wish {
    pub what: What,
    pub from: Asker,
    /// L'appareil visé ; soi-même : rien à accepter.
    pub to: String,
    pub place: Place,
    pub window: Option<String>,
}

#[derive(Default)]
struct Inner {
    /// L'écran en plus en place : sa demande, son numéro chez Kyber, son côté.
    extra: Option<(String, u32, Place)>,
    devices: HashMap<String, Present>,
    asks: Vec<Ask>,
    turns: u64,
}

#[derive(Default)]
pub struct Near {
    inner: Mutex<Inner>,
    changed: tokio::sync::Notify,
    /// Ce que cet ordinateur sait faire ; vide : la fonction ne se montre pas.
    offered: Mutex<Vec<What>>,
}

fn secret() -> String {
    hex::encode(rand::random::<[u8; 32]>())
}

impl Inner {
    /// Ce que le temps a changé ; vrai si quelqu'un doit l'apprendre.
    fn tick(&mut self, now: Instant) -> bool {
        let before = (self.devices.len(), self.asks.len());
        let mut moved = false;
        self.devices.retain(|_, d| now.saturating_duration_since(d.seen) < GONE_AFTER);
        for a in &mut self.asks {
            let age = now.saturating_duration_since(a.since);
            let end = match a.state {
                State::Waiting if age >= ASK_LIFE => Some(End::Expired),
                State::Waiting if !self.devices.contains_key(&a.to) => Some(End::Gone),
                State::Accepted if age >= TICKET_LIFE => Some(End::Expired),
                State::Open if age >= BEAT_GRACE => Some(End::Gone),
                _ => None,
            };
            if let Some(end) = end {
                (a.state, a.since, a.ticket) = (State::Ended(end), now, None);
                moved = true;
            }
        }
        self.asks.retain(|a| a.live() || now.saturating_duration_since(a.since) < TOLD);
        moved || before != (self.devices.len(), self.asks.len())
    }

    fn end(&mut self, id: &str, why: End, now: Instant) -> Option<Ask> {
        let a = self.asks.iter_mut().find(|a| a.id == id && a.live())?;
        let was = a.clone();
        (a.state, a.since, a.ticket) = (State::Ended(why), now, None);
        Some(was)
    }
}

impl Near {
    pub fn offered(&self) -> Vec<What> {
        self.offered.lock().unwrap().clone()
    }

    pub fn offer(&self, can: Vec<What>) {
        *self.offered.lock().unwrap() = can;
    }

    pub fn changed(&self) -> tokio::sync::futures::Notified<'_> {
        self.changed.notified()
    }

    fn with<T>(&self, now: Instant, f: impl FnOnce(&mut Inner) -> T) -> T {
        let mut inner = self.inner.lock().unwrap();
        let moved = inner.tick(now);
        let r = f(&mut inner);
        drop(inner);
        if moved {
            self.changed.notify_waiters();
        }
        r
    }

    /// Une app ouverte se présente. Rend le numéro de cette attente : la
    /// précédente du même appareil s'arrête là.
    pub fn arrive(&self, who: Arrival, now: Instant) -> u64 {
        let (turn, news) = self.with(now, |i| {
            i.turns += 1;
            let turn = i.turns;
            let news = i.devices.get(&who.key).is_none_or(|d| d.who != who);
            if news && !i.devices.contains_key(&who.key) && i.devices.len() >= MAX_DEVICES {
                let oldest = i.devices.iter().min_by_key(|(_, d)| d.seen).map(|(k, _)| k.clone());
                oldest.map(|k| i.devices.remove(&k));
            }
            i.devices.insert(who.key.clone(), Present { who, turn, seen: now });
            (turn, news)
        });
        if news {
            self.changed.notify_waiters();
        }
        turn
    }

    /// Cette attente est-elle encore la dernière de l'appareil ?
    pub fn current(&self, key: &str, turn: u64) -> bool {
        self.inner.lock().unwrap().devices.get(key).is_some_and(|d| d.turn == turn)
    }

    /// L'app se ferme, ou passe à l'arrière-plan. Ce qu'elle recevait continue.
    pub fn depart(&self, key: &str, now: Instant) {
        self.with(now, |i| i.devices.remove(key));
        self.with(now, |_| ());
        self.changed.notify_waiters();
    }

    /// Les appareils à qui `asker` peut demander `offered`, sans lui-même.
    fn list(i: &Inner, asker: Option<&str>, offered: &[What]) -> Value {
        let mut list: Vec<&Present> = i.devices.values().filter(|d| Some(d.who.key.as_str()) != asker).collect();
        list.sort_by(|a, b| (&a.who.name, &a.who.key).cmp(&(&b.who.name, &b.who.key)));
        let rows = list.into_iter().map(|d| {
            let can: Vec<What> = d.who.can.iter().copied().filter(|w| offered.contains(w)).collect();
            let busy = i.asks.iter().any(|a| a.live() && (a.to == d.who.key || a.receiver == d.who.key));
            json!({ "id": d.who.key, "name": d.who.name, "kind": d.who.kind, "can": can, "busy": busy })
        });
        rows.filter(|d| d["can"].as_array().is_some_and(|c| !c.is_empty())).collect()
    }

    /// Ce que l'appareil `key` a à savoir : la demande qu'on lui fait, les
    /// siennes, et la liste s'il la regarde. `tag` ne change que si le reste
    /// change ; `expires_in` n'y compte pas.
    pub fn news(&self, key: Option<&str>, offered: &[What], list: bool, now: Instant) -> Value {
        self.with(now, |i| {
            let to_me = key.and_then(|k| i.asks.iter().find(|a| a.to == k && a.state == State::Waiting && a.from.key() != Some(k)));
            let mine: Vec<Value> = i.asks.iter().filter(|a| a.from.key() == key).map(|a| a.view(key)).collect();
            let receiving: Vec<&str> = i.asks.iter().filter(|a| a.state == State::Open && Some(a.receiver.as_str()) == key).map(|a| a.id.as_str()).collect();
            let mut v = json!({
                "ask": to_me.map(|a| json!({
                    "id": a.id, "what": a.what, "place": a.place,
                    "from": match &a.from { Asker::Here => Value::Null, Asker::Device { key, name } => json!({ "id": key, "name": name }) },
                })),
                "asked": mine,
                "receiving": receiving,
            });
            if let Some((id, display, place)) = &i.extra
                && i.asks.iter().any(|a| a.id == *id && a.state == State::Open)
            {
                v["extra"] = json!({ "display": display, "place": place });
            }
            if list {
                v["devices"] = Self::list(i, key, offered);
            }
            let tag = hex::encode(&Sha256::digest(v.to_string().as_bytes())[..8]);
            v["tag"] = json!(tag);
            if let Some(a) = to_me {
                v["ask"]["expires_in"] = json!(ASK_LIFE.saturating_sub(now.saturating_duration_since(a.since)).as_secs());
            }
            v
        })
    }

    /// Les demandes d'écran, de qui qu'elles viennent, vues de l'ordinateur.
    pub fn screens(&self, now: Instant) -> Value {
        self.with(now, |i| i.asks.iter().filter(|a| a.what == What::Screen).map(|a| a.view(None)).collect())
    }

    /// Une demande. À soi-même, elle est acceptée d'emblée.
    pub fn ask(&self, w: Wish, now: Instant) -> Result<Value, No> {
        let made = self.with(now, |i| {
            let to = i.devices.get(&w.to).ok_or(No::NotThere)?;
            let to_name = to.who.name.clone();
            let own = w.from.key() == Some(w.to.as_str());
            // « Reprendre ici » : c'est celui qui demande qui reçoit.
            let receiver = match (w.what, w.from.key()) {
                (What::Bring, Some(me)) if !own => me.to_string(),
                (What::Bring, _) => return Err(No::Unable),
                _ => w.to.clone(),
            };
            let r = i.devices.get(&receiver).ok_or(No::NotThere)?;
            let needs = if w.what == What::Bring { What::Session } else { w.what };
            if !r.who.can.contains(&needs) || (needs == What::Screen && r.who.screen.is_none()) {
                return Err(No::Unable);
            }
            if i.asks.iter().any(|a| a.live() && (a.to == w.to || a.receiver == receiver)) {
                return Err(No::Busy);
            }
            let refused = |a: &Ask| a.state == State::Ended(End::Refused) && a.to == w.to && a.from == w.from;
            if i.asks.iter().any(|a| refused(a) && now.saturating_duration_since(a.since) < REFUSED_REST) {
                return Err(No::TooSoon);
            }
            if i.asks.len() >= MAX_ASKS {
                // Les finies d'abord ; que des demandes en cours : pas une de plus.
                let old = i.asks.iter().position(|a| !a.live()).ok_or(No::Busy)?;
                i.asks.remove(old);
            }
            let (state, ticket) = if own { (State::Accepted, Some(secret())) } else { (State::Waiting, None) };
            let a = Ask { id: hex::encode(rand::random::<[u8; 8]>()), what: w.what, to: w.to, to_name, receiver, place: w.place, window: w.window, state, since: now, ticket, secret: String::new(), from: w.from };
            let v = a.view(a.from.key());
            i.asks.push(a);
            Ok(v)
        });
        if made.is_ok() {
            self.changed.notify_waiters();
        }
        made
    }

    /// La réponse de l'appareil visé. Acceptée, elle rend la demande telle
    /// qu'il la voit : avec le jeton, si c'est lui qui reçoit.
    pub fn answer(&self, id: &str, key: &str, yes: bool, now: Instant) -> Result<Value, No> {
        let done = self.with(now, |i| {
            let a = i.asks.iter_mut().find(|a| a.id == id && a.to == key && a.state == State::Waiting).ok_or(No::Unknown)?;
            a.since = now;
            if yes {
                (a.state, a.ticket) = (State::Accepted, Some(secret()));
            } else {
                a.state = State::Ended(End::Refused);
            }
            Ok(a.view(Some(key)))
        });
        if done.is_ok() {
            self.changed.notify_waiters();
        }
        done
    }

    /// Le jeton sert, une seule fois, à l'appareil qui reçoit.
    pub fn redeem(&self, ticket: &str, key: &str, now: Instant) -> Result<(Ask, Arrival), No> {
        let done = self.with(now, |i| {
            let a = i
                .asks
                .iter_mut()
                .find(|a| a.state == State::Accepted && a.receiver == key && a.ticket.as_deref().is_some_and(|t| same(ticket, t)))
                .ok_or(No::Unknown)?;
            let who = i.devices.get(key).map(|d| d.who.clone()).ok_or(No::NotThere)?;
            (a.state, a.since, a.ticket, a.secret) = (State::Open, now, None, secret());
            Ok((a.clone(), who))
        });
        if done.is_ok() {
            self.changed.notify_waiters();
        }
        done
    }

    /// Signe de vie de qui reçoit ; `Err` : pourquoi c'est fini, `None` si
    /// l'ordinateur ne connaît plus cette demande.
    pub fn beat(&self, id: &str, key: &str, secret: &str, now: Instant) -> Result<(), Option<End>> {
        self.with(now, |i| {
            let a = i.asks.iter_mut().find(|a| a.id == id && a.receiver == key && same(secret, &a.secret)).ok_or(None)?;
            match a.state {
                State::Open => {
                    a.since = now;
                    Ok(())
                }
                State::Ended(why) => Err(Some(why)),
                _ => Err(None),
            }
        })
    }

    /// L'écran de cette demande est en place : les appareils l'apprennent.
    pub fn placed(&self, id: &str, display: u32, place: Place) {
        self.inner.lock().unwrap().extra = Some((id.to_string(), display, place));
        self.changed.notify_waiters();
    }

    pub fn is_open(&self, id: &str) -> bool {
        self.inner.lock().unwrap().asks.iter().any(|a| a.id == id && a.state == State::Open)
    }

    /// Celui qui a demandé annule ou arrête ; celui qui reçoit s'arrête.
    /// `None` : pas à lui, ou déjà finie. Rend la demande telle qu'elle était.
    pub fn stop(&self, id: &str, who: Option<&str>, now: Instant) -> Option<Ask> {
        let was = self.with(now, |i| {
            let a = i.asks.iter().find(|a| a.id == id && a.live())?;
            let why = match who {
                w if a.from.key() == w => End::Cancelled,
                Some(k) if a.receiver == k => End::Left,
                // La personne devant l'ordinateur arrête ce qui s'y passe.
                None if a.state == State::Open => End::Cancelled,
                _ => return None,
            };
            i.end(id, why, now)
        });
        if was.is_some() {
            self.changed.notify_waiters();
        }
        was
    }

    /// L'ordinateur arrête une demande lui-même.
    pub fn end(&self, id: &str, why: End, now: Instant) -> Option<Ask> {
        let was = self.with(now, |i| i.end(id, why, now));
        if was.is_some() {
            self.changed.notify_waiters();
        }
        was
    }

    /// Tout s'arrête (un prêt commence). Rend ce qui était ouvert.
    pub fn end_all(&self, now: Instant) -> Vec<Ask> {
        let ids: Vec<String> = self.with(now, |i| i.asks.iter().filter(|a| a.live()).map(|a| a.id.clone()).collect());
        let ended: Vec<Ask> = ids.iter().filter_map(|id| self.end(id, End::Stopped, now)).collect();
        ended.into_iter().filter(|a| a.state == State::Open).collect()
    }

    /// Un appareil retiré de l'ordinateur : ce qui le concerne s'arrête.
    /// Rend ce qui était ouvert.
    pub fn forget(&self, key: &str, now: Instant) -> Vec<Ask> {
        let ids: Vec<String> = self.with(now, |i| {
            i.devices.remove(key);
            i.asks.iter().filter(|a| a.live() && (a.to == key || a.receiver == key || a.from.key() == Some(key))).map(|a| a.id.clone()).collect()
        });
        let ended: Vec<Ask> = ids.iter().filter_map(|id| self.end(id, End::Stopped, now)).collect();
        self.changed.notify_waiters();
        ended.into_iter().filter(|a| a.state == State::Open).collect()
    }

    /// Ce que le temps a fini sans que personne n'appelle : à passer chaque seconde.
    pub fn tick(&self, now: Instant) {
        self.with(now, |_| ());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [What; 4] = [What::Screen, What::Session, What::Bring, What::Window];

    fn device(key: &str, name: &str) -> Arrival {
        let screen = Some(Size { width: 2752, height: 2064, refresh: 120, hdr: false });
        Arrival { key: key.into(), user: format!("compte-{key}"), name: name.into(), kind: "tablet".into(), screen, can: vec![What::Screen, What::Session, What::Window] }
    }
    fn from(key: &str) -> Asker {
        Asker::Device { key: key.into(), name: format!("Nom de {key}") }
    }
    fn wish(what: What, asker: Asker, to: &str) -> Wish {
        Wish { what, from: asker, to: to.into(), place: Place::Right, window: None }
    }
    /// Un ordinateur avec un iPad et un Mac dont l'app est ouverte.
    fn two(now: Instant) -> Near {
        let n = Near::default();
        n.arrive(device("ipad", "iPad"), now);
        n.arrive(device("mac", "Mac"), now);
        n
    }
    fn id(v: &Value) -> String {
        v["id"].as_str().unwrap().to_string()
    }
    fn ticket(v: &Value) -> String {
        v["ticket"].as_str().unwrap_or_default().to_string()
    }

    #[test]
    fn la_liste_montre_les_autres_et_ce_que_l_ordinateur_sait_faire() {
        let t = Instant::now();
        let n = two(t);
        let v = n.news(Some("mac"), &[What::Screen], true, t);
        assert_eq!(v["devices"].as_array().unwrap().len(), 1, "jamais soi-même : {v}");
        assert_eq!((v["devices"][0]["name"].as_str(), &v["devices"][0]["can"]), (Some("iPad"), &json!(["screen"])));
        assert_eq!(n.news(Some("mac"), &[], true, t)["devices"], json!([]), "l'ordinateur ne sait rien faire");
        assert_eq!(n.news(None, &ALL, true, t)["devices"].as_array().unwrap().len(), 2, "vue de l'ordinateur");
        assert!(n.news(Some("mac"), &ALL, false, t).get("devices").is_none());
        // Personne ne redemande : ils ne sont plus là.
        assert_eq!(n.news(None, &ALL, true, t + GONE_AFTER)["devices"], json!([]));
    }

    #[test]
    fn demander_accepter_ouvrir() {
        let t = Instant::now();
        let n = two(t);
        let tag = n.news(Some("ipad"), &ALL, false, t)["tag"].clone();
        let asked = n.ask(wish(What::Screen, from("mac"), "ipad"), t).unwrap();
        assert_eq!((asked["state"].as_str(), asked.get("ticket")), (Some("waiting"), None));
        let v = n.news(Some("ipad"), &ALL, false, t);
        assert_ne!(v["tag"], tag);
        assert_eq!((v["ask"]["what"].as_str(), v["ask"]["from"]["name"].as_str(), v["ask"]["place"].as_str()), (Some("screen"), Some("Nom de mac"), Some("right")));
        assert_eq!(v["tag"], n.news(Some("ipad"), &ALL, false, t + Duration::from_secs(5))["tag"], "le temps qui passe n'est pas une nouvelle");
        let yes = n.answer(&id(&asked), "ipad", true, t).unwrap();
        // Celui qui a demandé sait que c'est accepté, sans voir le jeton.
        let mine = n.news(Some("mac"), &ALL, false, t)["asked"][0].clone();
        assert_eq!((mine["state"].as_str(), mine.get("ticket")), (Some("accepted"), None));
        let (ask, who) = n.redeem(&ticket(&yes), "ipad", t).unwrap();
        assert_eq!((ask.what, who.user.as_str()), (What::Screen, "compte-ipad"));
        assert_eq!(n.news(Some("ipad"), &ALL, false, t)["receiving"], json!([id(&asked)]));
        assert_eq!(n.redeem(&ticket(&yes), "ipad", t).unwrap_err(), No::Unknown, "une seule fois");
    }

    #[test]
    fn le_jeton_ne_sert_qu_a_l_appareil_qui_recoit_et_ne_dure_pas() {
        let t = Instant::now();
        let n = two(t);
        let asked = n.ask(wish(What::Session, from("mac"), "ipad"), t).unwrap();
        let yes = n.answer(&id(&asked), "ipad", true, t).unwrap();
        assert_eq!(n.redeem(&ticket(&yes), "mac", t).unwrap_err(), No::Unknown);
        assert_eq!(n.redeem("", "ipad", t).unwrap_err(), No::Unknown);
        let late = t + TICKET_LIFE;
        n.arrive(device("ipad", "iPad"), late);
        assert_eq!(n.redeem(&ticket(&yes), "ipad", late).unwrap_err(), No::Unknown);
        assert_eq!(n.news(Some("mac"), &ALL, false, late)["asked"][0]["end"], "expired");
    }

    #[test]
    fn reprendre_ici_donne_le_jeton_a_celui_qui_demande() {
        let t = Instant::now();
        let n = two(t);
        let asked = n.ask(wish(What::Bring, from("ipad"), "mac"), t).unwrap();
        let yes = n.answer(&id(&asked), "mac", true, t).unwrap();
        assert!(yes.get("ticket").is_none(), "le Mac accepte, il ne reçoit pas : {yes}");
        let mine = n.news(Some("ipad"), &ALL, false, t)["asked"][0].clone();
        assert!(n.redeem(&ticket(&mine), "mac", t).is_err());
        assert_eq!(n.redeem(&ticket(&mine), "ipad", t).unwrap().0.what, What::Bring);
        // Ni à soi-même, ni depuis l'ordinateur : il n'y a personne pour recevoir.
        assert_eq!(n.ask(wish(What::Bring, from("mac"), "mac"), t).unwrap_err(), No::Unable);
        assert_eq!(n.ask(wish(What::Bring, Asker::Here, "mac"), t).unwrap_err(), No::Unable);
    }

    #[test]
    fn se_proposer_soi_meme_n_attend_personne() {
        let t = Instant::now();
        let n = two(t);
        let own = n.ask(wish(What::Screen, from("ipad"), "ipad"), t).unwrap();
        assert_eq!(own["state"], "accepted");
        assert_eq!(n.news(Some("ipad"), &ALL, false, t)["ask"], Value::Null, "rien à se demander");
        assert!(n.redeem(&ticket(&own), "ipad", t).is_ok());
    }

    #[test]
    fn seul_l_appareil_vise_repond() {
        let t = Instant::now();
        let n = two(t);
        let asked = n.ask(wish(What::Screen, Asker::Here, "ipad"), t).unwrap();
        assert_eq!(n.answer(&id(&asked), "mac", true, t).unwrap_err(), No::Unknown);
        assert_eq!(n.news(Some("ipad"), &ALL, false, t)["ask"]["from"], Value::Null, "demandé sur l'ordinateur même");
        assert_eq!(n.answer(&id(&asked), "ipad", false, t).unwrap()["end"], "refused");
        assert_eq!(n.answer(&id(&asked), "ipad", true, t).unwrap_err(), No::Unknown, "un refus ne se reprend pas");
        assert_eq!(n.ask(wish(What::Screen, Asker::Here, "ipad"), t).unwrap_err(), No::TooSoon);
        assert!(n.ask(wish(What::Screen, from("mac"), "ipad"), t).is_ok(), "un autre peut demander");
        let later = t + REFUSED_REST;
        assert_eq!(n.ask(wish(What::Screen, Asker::Here, "ipad"), later).unwrap_err(), No::Busy);
    }

    #[test]
    fn demandes_impossibles() {
        let t = Instant::now();
        let n = two(t);
        assert_eq!(n.ask(wish(What::Screen, from("mac"), "tele"), t).unwrap_err(), No::NotThere);
        let mut phone = device("tel", "Téléphone");
        phone.can = vec![What::Session];
        n.arrive(phone, t);
        assert_eq!(n.ask(wish(What::Screen, from("mac"), "tel"), t).unwrap_err(), No::Unable);
        let mut blind = device("web", "Navigateur");
        blind.screen = None;
        n.arrive(blind, t);
        assert_eq!(n.ask(wish(What::Screen, from("mac"), "web"), t).unwrap_err(), No::Unable, "sans écran connu");
    }

    #[test]
    fn sans_reponse_ou_parti() {
        let t = Instant::now();
        let n = two(t);
        n.ask(wish(What::Screen, from("mac"), "ipad"), t).unwrap();
        n.depart("ipad", t);
        assert_eq!(n.news(Some("mac"), &ALL, false, t)["asked"][0]["end"], "gone");
        n.arrive(device("ipad", "iPad"), t);
        n.ask(wish(What::Screen, from("mac"), "ipad"), t).unwrap();
        for s in [20, 40, 60] {
            n.arrive(device("ipad", "iPad"), t + Duration::from_secs(s));
            n.arrive(device("mac", "Mac"), t + Duration::from_secs(s));
        }
        let asked = n.news(Some("mac"), &ALL, false, t + ASK_LIFE)["asked"].clone();
        assert_eq!(asked.as_array().unwrap().last().unwrap()["end"], "expired");
        // Celui qui a demandé l'a lue ; elle s'oublie.
        assert_eq!(n.news(Some("mac"), &ALL, false, t + ASK_LIFE + TOLD)["asked"], json!([]));
    }

    #[test]
    fn arreter_des_deux_cotes() {
        let t = Instant::now();
        let n = two(t);
        let open = |what, asker: Asker| {
            let own = asker.key() == Some("ipad");
            let asked = n.ask(wish(what, asker, "ipad"), t).unwrap();
            let v = if own { asked } else { n.answer(&id(&asked), "ipad", true, t).unwrap() };
            n.redeem(&ticket(&v), "ipad", t).unwrap();
            id(&v)
        };
        let a = open(What::Screen, from("mac"));
        assert!(n.stop(&a, Some("tele"), t).is_none(), "pas à elle");
        assert!(n.stop(&a, Some("mac"), t).is_some());
        assert!(n.stop(&a, Some("mac"), t).is_none(), "une fois");
        let b = open(What::Screen, from("mac"));
        n.stop(&b, Some("ipad"), t).unwrap();
        assert_eq!(n.news(Some("mac"), &ALL, false, t)["asked"][1]["end"], "left");
        // Devant l'ordinateur, on arrête aussi ce qu'un appareil a commencé.
        let c = open(What::Screen, from("ipad"));
        assert!(n.stop(&c, None, t).is_some());
        // Une demande en attente d'un autre ne se retire pas depuis l'ordinateur.
        let d = id(&n.ask(wish(What::Screen, from("mac"), "ipad"), t).unwrap());
        assert!(n.stop(&d, None, t).is_none());
    }

    #[test]
    fn un_pret_ou_un_appareil_retire_arrete_tout() {
        let t = Instant::now();
        let n = two(t);
        let own = n.ask(wish(What::Screen, from("ipad"), "ipad"), t).unwrap();
        n.redeem(&ticket(&own), "ipad", t).unwrap();
        n.ask(wish(What::Session, from("ipad"), "mac"), t).unwrap();
        let ended = n.end_all(t);
        assert_eq!(ended.iter().map(|a| a.id.clone()).collect::<Vec<_>>(), [id(&own)], "seul l'écran était ouvert");
        let again = n.ask(wish(What::Screen, from("ipad"), "ipad"), t).unwrap();
        assert!(n.forget("mac", t).is_empty());
        assert_eq!(n.forget("ipad", t).len(), 0, "un jeton pas encore servi n'a rien ouvert");
        assert!(n.redeem(&ticket(&again), "ipad", t).is_err());
    }

    #[test]
    fn sans_signe_de_vie_c_est_fini() {
        let t = Instant::now();
        let n = two(t);
        let own = n.ask(wish(What::Screen, from("ipad"), "ipad"), t).unwrap();
        let (a, _) = n.redeem(&ticket(&own), "ipad", t).unwrap();
        let s = |x: u64| t + Duration::from_secs(x);
        assert_eq!(n.beat(&a.id, "ipad", a.secret(), s(15)), Ok(()));
        assert_eq!(n.beat(&a.id, "ipad", "faux", s(16)), Err(None));
        assert_eq!(n.beat(&a.id, "mac", a.secret(), s(16)), Err(None), "le secret ne suffit pas");
        n.tick(s(34));
        assert!(n.is_open(&a.id));
        n.tick(s(35));
        assert!(!n.is_open(&a.id));
        assert_eq!(n.beat(&a.id, "ipad", a.secret(), s(36)), Err(Some(End::Gone)));
        assert_eq!(n.beat(&a.id, "ipad", a.secret(), s(35) + TOLD), Err(None), "puis oubliée");
    }

    #[test]
    fn une_attente_remplace_la_precedente() {
        let t = Instant::now();
        let n = two(t);
        let first = n.arrive(device("ipad", "iPad"), t);
        let second = n.arrive(device("ipad", "iPad"), t);
        assert!(!n.current("ipad", first) && n.current("ipad", second));
    }

    #[test]
    fn le_nombre_de_demandes_est_borne() {
        let t = Instant::now();
        let n = Near::default();
        for i in 0..MAX_ASKS + 5 {
            let key = format!("d{i}");
            n.arrive(device(&key, &key), t);
            let a = n.ask(wish(What::Screen, from(&key), &key), t);
            assert_eq!(a.is_ok(), i < MAX_ASKS, "{i}");
        }
        for i in 0..MAX_DEVICES + 5 {
            n.arrive(device(&format!("e{i}"), "e"), t + Duration::from_millis(i as u64));
        }
        assert!(n.inner.lock().unwrap().devices.len() <= MAX_DEVICES);
    }
}
