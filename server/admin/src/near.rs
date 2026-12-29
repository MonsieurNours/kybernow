//! Les appareils proches et ce qu'on leur demande (docs/ecran-en-plus.md,
//! « Trouver un appareil, lui demander ») : la base commune de l'écran en plus
//! et de l'envoi d'une session ou d'une fenêtre.
//!
//! Une app ouverte se présente ici et attend une nouvelle. Ce module garde
//! l'état, les accords et les règles ; il ne parle ni au réseau, ni aux écrans,
//! ni à Kyber (`near_api.rs`). Le temps est passé en paramètre : les essais le
//! choisissent.
//!
//! Un appareil est ici une clé prouvée sous un compte ([`party_id`]), jamais le
//! nom ni l'identifiant qu'il annonce.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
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
/// Sans signe de vie de qui reçoit pendant ce temps, c'est fini.
pub const BEAT_GRACE: Duration = Duration::from_secs(20);
/// Après un refus, puis deux, puis trois : le temps avant de redemander.
const REFUSED_REST: [Duration; 3] = [Duration::from_secs(15), Duration::from_secs(60), Duration::from_secs(300)];
/// Au bout de ce temps, un refus est oublié.
const REFUSALS_LAST: Duration = Duration::from_secs(1800);
/// Une demande finie se lit encore ce temps-là : celui qui l'a faite l'apprend.
const TOLD: Duration = Duration::from_secs(45);
/// Appareils, demandes et accords gardés au plus.
const MAX_DEVICES: usize = 50;
const MAX_ASKS: usize = 32;
const MAX_CONSENTS: usize = 200;

const FILE: &str = "near-consents.json";
/// La personne devant l'ordinateur, dans un accord.
const HERE: &str = "here";

/// Cet appareil sous ce compte. Montré aux autres : ni la clé, ni le compte ne s'y lisent.
pub fn party_id(user: &str, key: &str) -> String {
    let mut h = Sha256::new();
    h.update((user.len() as u64).to_le_bytes());
    h.update(user.as_bytes());
    h.update(key.as_bytes());
    hex::encode(&h.finalize()[..16])
}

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
    /// Voir l'image de la session depuis l'accueil.
    Live,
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

/// Un appareil, pour décider : c'est sur lui que se fait une coupure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Party {
    pub id: String,
    /// Le compte Kyber sous lequel il vient, et son entrée s'il vient avec un compte KyberNow.
    pub user: String,
    pub entry: Option<String>,
    /// Il vient par le relais.
    pub away: bool,
}

/// Un appareil qui se présente.
#[derive(Debug, Clone, PartialEq)]
pub struct Arrival {
    pub party: Party,
    /// Le nom que la Station lui connaît, sinon celui qu'il annonce.
    pub name: String,
    /// Le code de sa clé (« KQ7M-4XPA »).
    pub code: String,
    /// Son compte peut servir à plusieurs personnes : il n'est pas montré sans accord.
    pub shared: bool,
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

/// L'appareil en session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Holder {
    Nobody,
    /// Il a prouvé sa clé ; `session` : cette session-là, et pas une suivante.
    Known { id: String, session: String },
    /// Un navigateur ou une app d'avant : il ne sait pas répondre.
    Mute { name: String },
}

impl Holder {
    fn id(&self) -> Option<&str> {
        match self {
            Holder::Known { id, .. } => Some(id),
            _ => None,
        }
    }
    fn session(&self) -> Option<&str> {
        match self {
            Holder::Known { session, .. } => Some(session),
            _ => None,
        }
    }
}

/// Un nom montré, avec le code de l'appareil quand le nom ne suffit pas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Named {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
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
    /// Un prêt commence, un accès ou un accord est retiré, l'ordinateur s'arrête.
    Stopped,
    /// Une session commence et prend les écrans.
    Session,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Waiting,
    /// Acceptée par tous ceux qui devaient répondre : le jeton attend.
    Accepted,
    /// Le jeton a servi.
    Open,
    Ended(End),
}

/// Un accord : qui le donne, à qui, pour quoi. `Display` et `Adds` sont les deux
/// accords d'un écran en plus, `Receive` et `Give` ceux d'une session qui passe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Use {
    /// Me demander de devenir un écran.
    Display,
    /// Devenir un écran pendant ma session.
    Adds,
    /// M'envoyer sa session.
    Receive,
    /// Reprendre ma session.
    Give,
    /// Regarder ma session en direct.
    Live,
    /// M'envoyer une fenêtre.
    Window,
}

/// L'un des deux d'un accord ; sans compte : la personne devant l'ordinateur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Side {
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    code: String,
    #[serde(default)]
    user: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    entry: Option<String>,
}

impl Side {
    fn of(d: &Arrival) -> Side {
        Side { id: d.party.id.clone(), name: d.name.clone(), code: d.code.clone(), user: d.party.user.clone(), entry: d.party.entry.clone() }
    }
    fn here() -> Side {
        Side { id: HERE.into(), name: String::new(), code: String::new(), user: String::new(), entry: None }
    }
    fn party(&self) -> Party {
        Party { id: self.id.clone(), user: self.user.clone(), entry: self.entry.clone(), away: false }
    }
    fn view(&self) -> Value {
        if self.id == HERE { Value::Null } else { json!({ "id": self.id, "name": self.name, "code": self.code }) }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Consent {
    /// Celui qui l'a donné, puis celui qui s'en sert.
    giver: Side,
    other: Side,
    #[serde(rename = "use")]
    use_: Use,
    since: u64,
    /// Au contraire : « Ne plus demander », quoi que ce soit.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    never: bool,
}

impl Consent {
    fn id(&self) -> String {
        let text = format!("{}|{}|{:?}|{}", self.giver.id, self.other.id, self.use_, self.never);
        hex::encode(&Sha256::digest(text.as_bytes())[..8])
    }
    fn is(&self, giver: &str, other: &str) -> bool {
        self.giver.id == giver && self.other.id == other
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Consents {
    #[serde(default)]
    list: Vec<Consent>,
}

/// Une réponse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    Once,
    Always,
    No,
    Never,
}

#[derive(Debug, Clone)]
pub struct Ask {
    pub id: String,
    pub what: What,
    /// Celui qui demande ; `None` : la personne devant l'ordinateur.
    pub from: Option<Named>,
    /// L'appareil qui reçoit l'image, et le seul à pouvoir se servir du jeton.
    pub receiver: Named,
    /// Ceux dont l'accord manque encore.
    answers: Vec<Named>,
    /// Ceux qui ont dit oui.
    said_yes: Vec<String>,
    /// L'appareil en session quand la demande a été faite.
    holder: Option<String>,
    /// Et cette session-là, quand c'est elle qui passe.
    session: Option<String>,
    pub place: Place,
    /// La fenêtre envoyée (`What::Window`), telle que l'ordinateur la nomme.
    pub window: Option<String>,
    parties: Vec<Party>,
    state: State,
    /// Début de l'état en cours.
    since: Instant,
    ticket: Option<String>,
    /// Le secret de ses signes de vie, une fois ouverte.
    secret: String,
    /// Une session commence : l'appareil est prié de se refermer.
    leaving: bool,
}

impl Ask {
    pub fn secret(&self) -> &str {
        &self.secret
    }

    fn live(&self) -> bool {
        !matches!(self.state, State::Ended(_))
    }
    fn asker(&self) -> &str {
        self.from.as_ref().map_or(HERE, |f| &f.id)
    }
    fn word(&self) -> &'static str {
        match self.state {
            State::Waiting => "waiting",
            State::Accepted => "accepted",
            State::Open => "open",
            State::Ended(_) => "ended",
        }
    }
    /// L'accord que `giver` donne en disant oui.
    fn use_for(&self, giver: &str) -> Use {
        match self.what {
            What::Screen if giver == self.receiver.id => Use::Display,
            What::Screen => Use::Adds,
            What::Session => Use::Receive,
            What::Bring => Use::Give,
            What::Live => Use::Live,
            What::Window => Use::Window,
        }
    }
    /// Ce qu'en voit l'appareil `me`. Le jeton ne se montre qu'à qui reçoit.
    fn view(&self, me: &str) -> Value {
        // Celui d'en face : qui reçoit, sinon celui qui doit répondre.
        let to = if self.receiver.id != self.asker() { Some(&self.receiver) } else { self.answers.first() }.unwrap_or(&self.receiver);
        let mut v = json!({ "id": self.id, "what": self.what, "to": to.id, "to_name": to.name, "state": self.word() });
        if self.what == What::Screen {
            v["place"] = json!(self.place);
        }
        if let State::Ended(why) = self.state {
            v["end"] = json!(why);
        }
        if self.state == State::Accepted && me == self.receiver.id {
            v["ticket"] = json!(self.ticket);
        }
        v
    }
}

/// Une demande refusée d'emblée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum No {
    /// L'app n'est pas ouverte sur cet appareil.
    NotThere,
    /// Il ne sait pas le faire.
    Unable,
    /// Il répond déjà à une demande, ou reçoit déjà quelque chose.
    Busy,
    /// Il vient de refuser.
    TooSoon,
    /// Il ne veut plus de demandes de cet appareil.
    Never,
    /// L'appareil en session ne sait pas répondre : jamais d'accord d'office.
    CannotAnswer(String),
    /// La session n'est plus la même, ou n'est pas à lui.
    NoSession,
    Unknown,
}

/// Une nouvelle demande.
pub struct Wish {
    pub what: What,
    /// `None` : la personne devant l'ordinateur.
    pub from: Option<String>,
    /// L'appareil visé ; `None` : soi-même, comme écran.
    pub to: Option<String>,
    pub place: Place,
    pub window: Option<String>,
}

#[derive(Default)]
struct Inner {
    devices: HashMap<String, Present>,
    asks: Vec<Ask>,
    turns: u64,
    consents: Consents,
    /// Refus de suite, du demandeur à celui qui répond.
    refusals: HashMap<(String, String), (usize, Instant)>,
    /// L'écran en plus en place : sa demande, son numéro chez Kyber, son côté.
    extra: Option<(String, u32, Place)>,
}

#[derive(Default)]
pub struct Near {
    inner: Mutex<Inner>,
    changed: tokio::sync::Notify,
    /// Ce que cet ordinateur sait faire ; vide : la fonction ne se montre pas.
    offered: Mutex<Vec<What>>,
    file: Option<PathBuf>,
    /// Ce que la Station montre en ce moment, et l'écran chez Kyber.
    pub serving: Mutex<Vec<(Ask, u32)>>,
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
        self.refusals.retain(|_, (_, at)| now.saturating_duration_since(*at) < REFUSALS_LAST);
        for a in &mut self.asks {
            let age = now.saturating_duration_since(a.since);
            let end = match a.state {
                State::Waiting if age >= ASK_LIFE => Some(End::Expired),
                State::Waiting if a.answers.iter().any(|n| !self.devices.contains_key(&n.id)) => Some(End::Gone),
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

    /// Le nom à montrer. Le code s'y joint pour un compte partagé, et quand
    /// deux appareils présents portent le même nom.
    fn named(&self, d: &Arrival) -> Named {
        let twin = self.devices.values().any(|o| o.who.party.id != d.party.id && o.who.name.eq_ignore_ascii_case(&d.name));
        Named { id: d.party.id.clone(), name: d.name.clone(), code: (d.shared || twin).then(|| d.code.clone()) }
    }

    fn granted(&self, giver: &str, other: &str, use_: Use) -> bool {
        self.consents.list.iter().any(|c| !c.never && c.use_ == use_ && c.is(giver, other))
    }

    /// `me` voit-il cet appareil ? Les siens, et ceux avec qui un accord existe
    /// déjà ; un appareil dont on ne sait pas à qui il est n'est pas montré.
    fn shows(&self, me: &Arrival, other: &Arrival) -> bool {
        let (a, b) = (&me.party, &other.party);
        let own = a.user == b.user && !me.shared && !other.shared;
        own || self.consents.list.iter().any(|c| !c.never && (c.is(&a.id, &b.id) || c.is(&b.id, &a.id)))
    }

    /// Les appareils à qui `me` (`None` : la personne devant l'ordinateur) peut
    /// demander `offered`, sans lui-même.
    fn list(&self, me: Option<&str>, offered: &[What]) -> Value {
        let me = me.map(|id| self.devices.get(id).map(|d| &d.who));
        let shown = |d: &&Present| match me {
            None => true,
            Some(Some(m)) => m.party.id != d.who.party.id && self.shows(m, &d.who),
            Some(None) => false,
        };
        let mut list: Vec<&Present> = self.devices.values().filter(shown).collect();
        list.sort_by(|a, b| (&a.who.name, &a.who.party.id).cmp(&(&b.who.name, &b.who.party.id)));
        let rows = list.into_iter().map(|d| {
            let can: Vec<What> = d.who.can.iter().copied().filter(|w| offered.contains(w)).collect();
            let mut v = json!(self.named(&d.who));
            (v["kind"], v["can"], v["busy"]) = (json!(d.who.kind), json!(can), json!(self.busy(&d.who.party.id)));
            v
        });
        rows.filter(|d| d["can"].as_array().is_some_and(|c| !c.is_empty())).collect()
    }

    fn busy(&self, id: &str) -> bool {
        self.asks.iter().any(|a| a.live() && (a.receiver.id == id || a.answers.iter().any(|n| n.id == id)))
    }
}

impl Near {
    /// Les accords gardés dans le dossier de données. Un fichier illisible est
    /// mis de côté : aucun accord, chacun sera redemandé.
    pub fn open(data_dir: &Path) -> Near {
        let file = data_dir.join(FILE);
        let consents = match std::fs::read(&file) {
            Ok(b) => serde_json::from_slice(&b).unwrap_or_else(|e| {
                tracing::warn!("appareils proches : accords illisibles, mis de côté ({e})");
                let _ = std::fs::rename(&file, file.with_extension("json.illisible"));
                Consents::default()
            }),
            Err(_) => Consents::default(),
        };
        Near { inner: Mutex::new(Inner { consents, ..Default::default() }), file: Some(file), ..Default::default() }
    }

    fn save(&self, i: &Inner) {
        let Some(file) = &self.file else { return };
        let written = serde_json::to_vec_pretty(&i.consents).map_err(std::io::Error::other).and_then(|b| crate::durable::write(file, b));
        if let Err(e) = written {
            tracing::warn!("appareils proches : accords non enregistrés : {e}");
        }
    }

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
            let (turn, id) = (i.turns, who.party.id.clone());
            let news = i.devices.get(&id).is_none_or(|d| d.who != who);
            if news && !i.devices.contains_key(&id) && i.devices.len() >= MAX_DEVICES {
                let oldest = i.devices.iter().min_by_key(|(_, d)| d.seen).map(|(k, _)| k.clone());
                oldest.map(|k| i.devices.remove(&k));
            }
            i.devices.insert(id, Present { who, turn, seen: now });
            (turn, news)
        });
        if news {
            self.changed.notify_waiters();
        }
        turn
    }

    /// Cette attente est-elle encore la dernière de l'appareil ?
    pub fn current(&self, id: &str, turn: u64) -> bool {
        self.inner.lock().unwrap().devices.get(id).is_some_and(|d| d.turn == turn)
    }

    /// L'app se ferme, ou passe à l'arrière-plan. Ce qu'elle recevait continue.
    pub fn depart(&self, id: &str, now: Instant) {
        self.with(now, |i| i.devices.remove(id));
        self.with(now, |_| ());
        self.changed.notify_waiters();
    }

    /// Ce que l'appareil `me` a à savoir : la demande qu'on lui fait, les
    /// siennes, et la liste s'il la regarde. `tag` ne change que si le reste
    /// change ; `expires_in` n'y compte pas.
    pub fn news(&self, me: Option<&str>, offered: &[What], list: bool, now: Instant) -> Value {
        let who = me.unwrap_or(HERE);
        self.with(now, |i| {
            let to_me = i.asks.iter().find(|a| a.state == State::Waiting && a.answers.iter().any(|n| n.id == who));
            let mine: Vec<Value> = i.asks.iter().filter(|a| a.asker() == who).map(|a| a.view(who)).collect();
            // Une demande que d'autres ont acceptée pour lui : son jeton l'attend.
            let ready: Vec<Value> = i.asks.iter().filter(|a| a.asker() != who && a.receiver.id == who && a.state == State::Accepted).map(|a| a.view(who)).collect();
            let receiving: Vec<&str> = i.asks.iter().filter(|a| a.state == State::Open && a.receiver.id == who).map(|a| a.id.as_str()).collect();
            let watched: Vec<Value> = i
                .asks
                .iter()
                .filter(|a| a.state == State::Open && a.what != What::Screen && a.receiver.id != who && a.holder.as_deref() == Some(who))
                .map(|a| json!({ "id": a.id, "what": a.what, "name": a.receiver.name, "code": a.receiver.code }))
                .collect();
            let mut v = json!({
                "ask": to_me.map(|a| json!({
                    "id": a.id, "what": a.what, "place": a.place, "from": a.from,
                    // Un autre appareil veut devenir un écran pendant ma session.
                    "adds": a.use_for(who) == Use::Adds,
                    "receiver": a.receiver,
                    // L'accord est déjà gardé ici : l'app peut répondre sans rien montrer, si elle l'a gardé aussi.
                    "known": i.granted(who, a.asker(), a.use_for(who)),
                })),
                "asked": mine.into_iter().chain(ready).collect::<Vec<_>>(),
                "receiving": receiving,
                "watched": watched,
            });
            let leaving: Vec<&str> = i.asks.iter().filter(|a| a.leaving && a.live() && a.receiver.id == who).map(|a| a.id.as_str()).collect();
            if !leaving.is_empty() {
                v["leaving"] = json!(leaving);
            }
            if let Some((id, display, place)) = &i.extra
                && i.asks.iter().any(|a| a.id == *id && a.state == State::Open)
            {
                v["extra"] = json!({ "display": display, "place": place });
            }
            if list {
                v["devices"] = i.list(me, offered);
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
    /// `here` : c'est de lui que vient la demande.
    pub fn screens(&self, now: Instant) -> Value {
        self.with(now, |i| {
            let row = |a: &Ask| {
                let mut v = a.view(HERE);
                (v["to"], v["to_name"], v["here"]) = (json!(a.receiver.id), json!(a.receiver.name), json!(a.from.is_none()));
                v
            };
            i.asks.iter().filter(|a| a.what == What::Screen).map(row).collect()
        })
    }

    /// Une demande. Sans personne à qui la poser (se proposer soi-même, hors de
    /// toute session), elle est acceptée d'emblée.
    pub fn ask(&self, w: Wish, holder: &Holder, now: Instant) -> Result<Value, No> {
        let made = self.with(now, |i| {
            let from = match &w.from {
                Some(id) => Some(i.devices.get(id).map(|d| d.who.clone()).ok_or(No::NotThere)?),
                None => None,
            };
            let me = w.from.as_deref();
            // L'appareil visé, seulement parmi ceux que l'on voit.
            let target = match w.to.as_deref().filter(|to| Some(*to) != me) {
                Some(to) => {
                    let d = i.devices.get(to).map(|d| d.who.clone()).ok_or(No::NotThere)?;
                    if from.as_ref().is_some_and(|m| !i.shows(m, &d) && holder.id() != Some(to)) {
                        return Err(No::NotThere);
                    }
                    Some(d)
                }
                None => None,
            };
            let in_session = |i: &Inner| match holder {
                Holder::Nobody => Ok(None),
                Holder::Mute { name } => Err(No::CannotAnswer(name.clone())),
                // Il a une clé, mais son app n'attend pas ici : une app d'avant, ou fermée.
                Holder::Known { id, .. } => i.devices.get(id).map(|d| Some(d.who.clone())).ok_or(No::CannotAnswer(String::new())),
            };
            let (receiver, mut answers) = match (w.what, from.clone(), target) {
                (What::Screen, me, Some(t)) => {
                    let mut all = vec![t.clone()];
                    all.extend(in_session(i)?.filter(|h| h.party.id != t.party.id && me.as_ref().is_none_or(|m| m.party.id != h.party.id)));
                    (t, all)
                }
                (What::Screen, Some(m), None) => {
                    let h = in_session(i)?.filter(|h| h.party.id != m.party.id);
                    (m, h.into_iter().collect())
                }
                // Envoyer sa session, ou une de ses fenêtres.
                (What::Session, Some(m), Some(t)) if holder.id() == Some(m.party.id.as_str()) => (t.clone(), vec![t]),
                (What::Window, m, Some(t)) if m.as_ref().is_none_or(|m| holder.id() == Some(m.party.id.as_str())) => (t.clone(), vec![t]),
                // La reprendre, ou la regarder : à celui qui l'a de le dire.
                (What::Bring | What::Live, Some(m), Some(t)) if holder.id() == Some(t.party.id.as_str()) => (m, vec![t]),
                (What::Session | What::Bring | What::Live | What::Window, Some(_), Some(_)) => return Err(No::NoSession),
                _ => return Err(No::Unable),
            };
            let needs = if w.what == What::Bring { What::Session } else { w.what };
            if !receiver.can.contains(&needs) || (needs == What::Screen && receiver.screen.is_none()) {
                return Err(No::Unable);
            }
            let asker = me.unwrap_or(HERE);
            for a in &answers {
                if i.consents.list.iter().any(|c| c.never && c.is(&a.party.id, asker)) {
                    return Err(No::Never);
                }
                if let Some((times, at)) = i.refusals.get(&(asker.to_string(), a.party.id.clone()))
                    && now.saturating_duration_since(*at) < REFUSED_REST[(*times).clamp(1, REFUSED_REST.len()) - 1]
                {
                    return Err(No::TooSoon);
                }
            }
            if i.busy(&receiver.party.id) || answers.iter().any(|a| i.busy(&a.party.id)) {
                return Err(No::Busy);
            }
            if i.asks.len() >= MAX_ASKS {
                // Les finies d'abord ; que des demandes en cours : pas une de plus.
                let old = i.asks.iter().position(|a| !a.live()).ok_or(No::Busy)?;
                i.asks.remove(old);
            }
            answers.dedup_by(|a, b| a.party.id == b.party.id);
            let mut parties: Vec<Party> = from.iter().chain([&receiver]).chain(&answers).map(|d| d.party.clone()).collect();
            parties.sort_by(|a, b| a.id.cmp(&b.id));
            parties.dedup();
            let (state, ticket) = if answers.is_empty() { (State::Accepted, Some(secret())) } else { (State::Waiting, None) };
            let a = Ask {
                id: hex::encode(rand::random::<[u8; 8]>()),
                what: w.what,
                from: from.as_ref().map(|d| i.named(d)),
                receiver: i.named(&receiver),
                answers: answers.iter().map(|d| i.named(d)).collect(),
                said_yes: vec![],
                holder: holder.id().map(str::to_string),
                session: (w.what != What::Screen).then(|| holder.session().map(str::to_string)).flatten(),
                place: w.place,
                window: w.window,
                parties,
                state,
                since: now,
                ticket,
                secret: String::new(),
                leaving: false,
            };
            let v = a.view(asker);
            i.asks.push(a);
            Ok(v)
        });
        if made.is_ok() {
            self.changed.notify_waiters();
        }
        made
    }

    /// La réponse d'un appareil à qui l'on demandait. Acceptée par tous, elle
    /// donne son jeton à celui qui reçoit.
    pub fn answer(&self, id: &str, me: &str, reply: Reply, at: u64, now: Instant) -> Result<Value, No> {
        let done = self.with(now, |i| {
            let mine = |a: &&mut Ask| a.id == id && a.state == State::Waiting && a.answers.iter().any(|n| n.id == me);
            let a = i.asks.iter_mut().find(mine).ok_or(No::Unknown)?;
            let (asker, use_) = (a.asker().to_string(), a.use_for(me));
            let yes = matches!(reply, Reply::Once | Reply::Always);
            if yes {
                a.answers.retain(|n| n.id != me);
                a.said_yes.push(me.to_string());
                if a.answers.is_empty() {
                    (a.state, a.since, a.ticket) = (State::Accepted, now, Some(secret()));
                }
            } else {
                (a.state, a.since) = (State::Ended(End::Refused), now);
            }
            let view = a.view(me);
            let pair = (asker.clone(), me.to_string());
            if yes {
                i.refusals.remove(&pair);
            } else {
                let times = i.refusals.get(&pair).map_or(0, |r| r.0) + 1;
                i.refusals.insert(pair, (times, now));
            }
            if matches!(reply, Reply::Always | Reply::Never) {
                let side = |id: &str| if id == HERE { Some(Side::here()) } else { i.devices.get(id).map(|d| Side::of(&d.who)) };
                if let (Some(giver), Some(other)) = (side(me), side(&asker)) {
                    let c = Consent { giver, other, use_, since: at, never: reply == Reply::Never };
                    // Un oui efface « Ne plus demander », et l'inverse efface tous les oui.
                    i.consents.list.retain(|o| !o.is(me, &asker) || (o.use_ != use_ && !o.never && !c.never));
                    if i.consents.list.len() >= MAX_CONSENTS {
                        i.consents.list.remove(0);
                    }
                    i.consents.list.push(c);
                    self.save(i);
                }
            }
            Ok(view)
        });
        if done.is_ok() {
            self.changed.notify_waiters();
        }
        done
    }

    /// Le jeton sert, une seule fois, à l'appareil qui reçoit. `still` : cet
    /// appareil a-t-il encore le droit, relu maintenant.
    pub fn redeem(&self, ticket: &str, me: &str, holder: &Holder, still: impl Fn(&Party) -> bool, now: Instant) -> Result<(Ask, Arrival), No> {
        let done = self.with(now, |i| {
            let given = |a: &&Ask| a.state == State::Accepted && a.receiver.id == me && a.ticket.as_deref().is_some_and(|t| same(ticket, t));
            let a = i.asks.iter().find(given).cloned().ok_or(No::Unknown)?;
            let who = i.devices.get(me).map(|d| d.who.clone()).ok_or(No::NotThere)?;
            // Une session a commencé depuis, ou ce n'est plus la même : son accord manque.
            let same_holder = a.holder.as_deref() == holder.id() && !matches!(holder, Holder::Mute { .. });
            let same_session = a.session.is_none() || a.session.as_deref() == holder.session();
            if !same_holder || !same_session || !a.parties.iter().all(still) {
                i.end(&a.id, End::Stopped, now);
                return Err(No::NoSession);
            }
            let open = i.asks.iter_mut().find(|o| o.id == a.id).ok_or(No::Unknown)?;
            (open.state, open.since, open.ticket, open.secret) = (State::Open, now, None, secret());
            Ok((open.clone(), who))
        });
        // Un refus aussi a pu finir la demande.
        self.changed.notify_waiters();
        done
    }

    /// Signe de vie de qui reçoit ; `Err` : pourquoi c'est fini, `None` si
    /// l'ordinateur ne connaît plus cette demande.
    pub fn beat(&self, id: &str, me: &str, secret: &str, now: Instant) -> Result<(), Option<End>> {
        self.with(now, |i| {
            let a = i.asks.iter_mut().find(|a| a.id == id && a.receiver.id == me && !a.secret.is_empty() && same(secret, &a.secret)).ok_or(None)?;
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

    /// Les comptes que cette demande concerne ont-ils tous encore le droit ?
    pub fn allowed(&self, id: &str, still: impl Fn(&Party) -> bool) -> bool {
        self.inner.lock().unwrap().asks.iter().find(|a| a.id == id).is_some_and(|a| a.parties.iter().all(still))
    }

    /// L'écran de cette demande est en place : les appareils l'apprennent.
    pub fn placed(&self, id: &str, display: u32, place: Place) {
        self.inner.lock().unwrap().extra = Some((id.to_string(), display, place));
        self.changed.notify_waiters();
    }

    /// Un écran en plus est en place, ou se crée.
    pub fn displaying(&self) -> bool {
        self.inner.lock().unwrap().asks.iter().any(|a| a.what == What::Screen && a.state == State::Open)
    }

    pub fn is_open(&self, id: &str) -> bool {
        self.inner.lock().unwrap().asks.iter().any(|a| a.id == id && a.state == State::Open)
    }

    /// Une session commence : les écrans en plus qui doivent partir. Leurs
    /// appareils sont priés de se refermer. `keeps` : ceux que cette session
    /// connaît restent. Rend leurs demandes.
    pub fn ask_to_leave(&self, keeps: impl Fn(&Party) -> bool, now: Instant) -> Vec<String> {
        let ids = self.with(now, |i| {
            let goes = |a: &&mut Ask| a.live() && a.what == What::Screen && !a.parties.iter().any(&keeps);
            i.asks.iter_mut().filter(goes).map(|a| { a.leaving = true; a.id.clone() }).collect::<Vec<_>>()
        });
        if !ids.is_empty() {
            self.changed.notify_waiters();
        }
        ids
    }

    /// Un écran demandé depuis une session s'arrête avec elle. Une app qui n'a
    /// pas encore reprouvé sa clé (`Mute`) n'est pas une fin.
    pub fn follow(&self, holder: &Holder, now: Instant) {
        let over = |id: &str| match holder {
            Holder::Nobody => true,
            Holder::Known { id: now, .. } => now != id,
            Holder::Mute { .. } => false,
        };
        let gone: Vec<String> = self.with(now, |i| {
            let from_session = |a: &&Ask| a.live() && a.what == What::Screen && a.holder.as_deref().is_some_and(|h| a.from.as_ref().is_some_and(|f| f.id == h) && a.receiver.id != h && over(h));
            i.asks.iter().filter(from_session).map(|a| a.id.clone()).collect()
        });
        for id in gone {
            self.end(&id, End::Stopped, now);
        }
    }

    /// Celui qui a demandé annule ou arrête ; celui qui reçoit s'arrête ; celui
    /// dont l'accord compte aussi. `None` : pas à lui, ou déjà finie.
    pub fn stop(&self, id: &str, me: Option<&str>, now: Instant) -> Option<Ask> {
        let who = me.unwrap_or(HERE);
        let was = self.with(now, |i| {
            let a = i.asks.iter().find(|a| a.id == id && a.live())?;
            let why = if a.asker() == who {
                End::Cancelled
            } else if a.receiver.id == who {
                End::Left
            } else if a.said_yes.iter().any(|y| y == who) {
                End::Stopped
            } else if me.is_none() && a.state == State::Open {
                // La personne devant l'ordinateur arrête ce qui s'y passe.
                End::Cancelled
            } else {
                return None;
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

    /// Ces appareils n'ont plus accès : leur attente, leurs demandes, leurs
    /// jetons et ce qu'ils avaient ouvert finissent. `forget` : leurs accords
    /// aussi, pour de bon. Rend combien de demandes ont fini.
    pub fn cut(&self, who: impl Fn(&Party) -> bool, forget: bool, now: Instant) -> usize {
        let ended = self.with(now, |i| {
            i.devices.retain(|_, d| !who(&d.who.party));
            let ids: Vec<String> = i.asks.iter().filter(|a| a.live() && a.parties.iter().any(&who)).map(|a| a.id.clone()).collect();
            for id in &ids {
                i.end(id, End::Stopped, now);
            }
            let kept = i.consents.list.len();
            if forget {
                i.consents.list.retain(|c| ![&c.giver, &c.other].iter().any(|s| s.id != HERE && who(&s.party())));
            }
            if i.consents.list.len() != kept {
                self.save(i);
            }
            ids.len()
        });
        self.changed.notify_waiters();
        ended
    }

    /// Les accords où est cet appareil ; tous, pour Admin (`None`).
    pub fn consents(&self, me: Option<&str>) -> Value {
        let i = self.inner.lock().unwrap();
        let mine = |c: &&Consent| me.is_none_or(|m| c.giver.id == m || c.other.id == m);
        let row = |c: &Consent| {
            let mut v = json!({ "id": c.id(), "use": c.use_, "since": c.since, "never": c.never });
            match me {
                Some(m) if c.giver.id == m => (v["given"], v["other"]) = (json!(true), c.other.view()),
                Some(_) => (v["given"], v["other"]) = (json!(false), c.giver.view()),
                None => (v["giver"], v["other"]) = (c.giver.view(), c.other.view()),
            }
            v
        };
        i.consents.list.iter().filter(mine).map(row).collect()
    }

    /// Un accord retiré, par l'un des deux ou par Admin : ce qu'il permettait
    /// s'arrête. « Ne plus demander » ne se lève que par celui qui l'a dit, ou Admin.
    pub fn revoke(&self, id: &str, me: Option<&str>, now: Instant) -> bool {
        let done = self.with(now, |i| {
            let mine = |c: &Consent| me.is_none_or(|m| c.giver.id == m || c.other.id == m && !c.never);
            let Some(at) = i.consents.list.iter().position(|c| c.id() == id && mine(c)) else { return false };
            let c = i.consents.list.remove(at);
            self.save(i);
            let over = |a: &&Ask| {
                a.live() && a.asker() == c.other.id && a.use_for(&c.giver.id) == c.use_ && (a.said_yes.contains(&c.giver.id) || a.answers.iter().any(|n| n.id == c.giver.id))
            };
            let ids: Vec<String> = i.asks.iter().filter(over).map(|a| a.id.clone()).collect();
            for id in ids {
                i.end(&id, End::Stopped, now);
            }
            true
        });
        if done {
            self.changed.notify_waiters();
        }
        done
    }

    /// Ce que le temps a fini sans que personne n'appelle : à passer chaque seconde.
    pub fn tick(&self, now: Instant) {
        self.with(now, |_| ());
    }
}

#[cfg(test)]
#[path = "near_tests.rs"]
mod tests;
