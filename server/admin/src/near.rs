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
/// Une session qui passe (docs/envoyer.md) : le nouveau a ce temps, depuis
/// l'ouverture, pour afficher l'image et la prendre. Rien ne le prolonge.
pub const TAKE_WITHIN: Duration = Duration::from_secs(10);
/// La session est passée : son spectateur reste ce temps au plus, jusqu'à
/// l'image de sa connexion d'hôte.
pub const HANDOVER: Duration = Duration::from_secs(3);
/// Ceux qui regardent une session à la fois.
const MAX_EYES: usize = 2;
/// Sans signe de vie de qui reçoit pendant ce temps, c'est fini.
pub const BEAT_GRACE: Duration = Duration::from_secs(20);
/// Une session a commencé sans clé prouvée, sous le compte d'un écran en plus :
/// il l'attend ce temps-là, suspendu.
pub const PROOF_WAIT: Duration = Duration::from_secs(5);
/// Et celle qui se prépare, ce temps au plus.
const PREPARE_WAIT: Duration = Duration::from_secs(90);
/// Après un refus, puis deux, puis trois : le temps avant de redemander.
const REFUSED_REST: [Duration; 3] = [Duration::from_secs(15), Duration::from_secs(60), Duration::from_secs(300)];
/// Après une demande retirée, ou restée sans réponse : pareil, plus court d'abord.
const UNANSWERED_REST: [Duration; 4] = [Duration::from_secs(5), Duration::from_secs(15), Duration::from_secs(60), Duration::from_secs(300)];
/// Au bout de ce temps, un refus est oublié.
const REFUSALS_LAST: Duration = Duration::from_secs(1800);
/// Une demande finie se lit encore ce temps-là : celui qui l'a faite l'apprend.
const TOLD: Duration = Duration::from_secs(45);
/// Appareils, demandes en cours et accords gardés au plus **pour un compte** :
/// aucun ne prend la place d'un autre.
const MAX_DEVICES: usize = 16;
const MAX_LIVE_ASKS: usize = 8;
const MAX_CONSENTS: usize = 60;
/// Et les demandes de tous, finies comprises.
const MAX_ASKS: usize = 64;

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
    /// À qui est ce compte, si on le sait : dit aux appareils des autres comptes.
    pub person: Option<String>,
    pub kind: String,
    pub screen: Option<Size>,
    /// Ce qu'il sait recevoir.
    pub can: Vec<What>,
    /// En session, il sait montrer qu'on le regarde (« pas d'œil, pas d'image »).
    pub eye: bool,
}

struct Present {
    who: Arrival,
    /// Son attente en cours : une plus récente la remplace.
    turn: u64,
    seen: Instant,
    /// La dernière réponse faite, et les regards qu'elle disait ; il en a pris
    /// connaissance quand il revient avec cette réponse ([`Near::heard`]).
    told: (String, Vec<String>),
    knows: Vec<String>,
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
    pub(crate) fn id(&self) -> Option<&str> {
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

/// Un nom montré, avec le code de l'appareil et sa personne quand le nom ne suffit pas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Named {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
}

/// Un appareil d'une demande. Chacun le voit nommé selon ce qu'il en connaît
/// ([`Inner::named`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Face {
    pub id: String,
    pub name: String,
    code: String,
    shared: bool,
    user: String,
    person: Option<String>,
}

impl From<&Arrival> for Face {
    fn from(d: &Arrival) -> Face {
        Face { id: d.party.id.clone(), name: d.name.clone(), code: d.code.clone(), shared: d.shared, user: d.party.user.clone(), person: d.person.clone() }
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
    /// Un prêt commence, un accès ou un accord est retiré, l'ordinateur s'arrête.
    Stopped,
    /// Une session commence et prend les écrans, ou celle de la demande a fini.
    Session,
    /// L'appareil qui reçoit ne lit pas le format de l'image en cours.
    Format,
    /// La session est passée.
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Waiting,
    /// Acceptée par tous ceux qui devaient répondre : le jeton attend.
    Accepted,
    /// Le jeton a servi.
    Open,
    /// La session est au nouveau ; son spectateur reste un instant.
    Passed,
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
    pub from: Option<Face>,
    /// L'appareil qui reçoit l'image, et le seul à pouvoir se servir du jeton.
    pub receiver: Face,
    /// Ceux dont l'accord manque encore.
    answers: Vec<Face>,
    /// Ceux qui ont dit oui.
    said_yes: Vec<String>,
    /// L'appareil en session quand la demande a été faite.
    holder: Option<String>,
    /// Son nom, pour celui qui la reçoit.
    leaver: String,
    /// Et cette session-là, quand c'est elle qui passe.
    session: Option<String>,
    pub place: Place,
    /// La fenêtre envoyée (`What::Window`), telle que l'ordinateur la nomme.
    pub window: Option<String>,
    parties: Vec<Party>,
    state: State,
    /// Début de l'état en cours, ou dernier signe de vie.
    since: Instant,
    /// Le jeton a servi à cet instant : un signe de vie ne le change pas.
    opened: Option<Instant>,
    /// Ce que l'appareil qui reçoit doit savoir lire, connu avant l'ouverture.
    image: Value,
    /// Ce qui s'arrêtera si la session passe (`share`, `recording`).
    stops: Vec<&'static str>,
    ticket: Option<String>,
    /// Le secret de ses signes de vie, une fois ouverte.
    secret: String,
    /// Une session commence : l'appareil est prié de se refermer.
    leaving: bool,
    /// Un regard dont l'image a pu partir : Kyber connaît son jeton.
    sent: bool,
    /// Ce regard-là est fini, et Kyber ne l'a pas encore fermé : l'œil reste.
    closing: bool,
    /// Ni image ni commandes : la session qui s'ouvre est peut-être celle d'un
    /// des siens. Jusqu'à quand attendre, et si elle a commencé.
    suspended: Option<(Instant, bool)>,
}

impl Ask {
    pub fn secret(&self) -> &str {
        &self.secret
    }
    /// La session que cette demande fait passer.
    pub fn session(&self) -> Option<&str> {
        self.session.as_deref()
    }
    pub fn parties(&self) -> &[Party] {
        &self.parties
    }

    fn live(&self) -> bool {
        !matches!(self.state, State::Ended(_))
    }
    /// Une session qui passe d'un appareil à l'autre.
    pub fn moves(&self) -> bool {
        matches!(self.what, What::Session | What::Bring)
    }
    /// L'image de la session, sans rien pouvoir y faire.
    pub fn looks(&self) -> bool {
        self.moves() || self.what == What::Live
    }
    /// L'image est servie : ouverte, ou passée à l'instant.
    fn served(&self) -> bool {
        matches!(self.state, State::Open | State::Passed)
    }
    /// L'appareil que la session quitte.
    fn leaves(&self) -> Option<&str> {
        self.holder.as_deref()
    }
    /// Le nom de l'appareil que la session quitte.
    pub fn leaver_name(&self) -> &str {
        &self.leaver
    }
    fn asker(&self) -> &str {
        self.from.as_ref().map_or(HERE, |f| &f.id)
    }
    fn word(&self) -> &'static str {
        match self.state {
            State::Waiting => "waiting",
            State::Accepted => "accepted",
            State::Open => "open",
            State::Passed => "passed",
            State::Ended(_) => "ended",
        }
    }
    /// Le compte d'un appareil de cette demande ; vide : la personne devant l'ordinateur.
    fn user(&self, id: &str) -> &str {
        self.parties.iter().find(|p| p.id == id).map_or("", |p| &p.user)
    }
    /// Tous ceux à qui l'on demandait ont dit oui.
    fn agreed(&self) -> bool {
        self.answers.is_empty()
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
        // Qui est en session, et ce qu'il y fait, ne se dit qu'une fois qu'il a dit oui.
        let hidden = matches!(self.what, What::Bring | What::Live) && me == self.asker() && !self.agreed();
        let (to_id, to_name) = match self.leaves() {
            _ if hidden => ("", ""),
            // Accepté, il n'y a plus personne à qui demander : c'est l'appareil que la session quitte.
            Some(id) if matches!(self.what, What::Bring | What::Live) => (id, self.leaver_name()),
            _ => (to.id.as_str(), to.name.as_str()),
        };
        let mut v = json!({ "id": self.id, "what": self.what, "to": to_id, "to_name": to_name, "state": self.word() });
        if self.what == What::Screen {
            v["place"] = json!(self.place);
        }
        if let State::Ended(why) = self.state {
            v["end"] = json!(why);
        }
        if self.state == State::Accepted && me == self.receiver.id {
            v["ticket"] = json!(self.ticket);
            if !self.image.is_null() {
                v["image"] = self.image.clone();
            }
        }
        if !self.stops.is_empty() && !hidden {
            v["stops"] = json!(self.stops);
        }
        v
    }
}

/// Un appareil dont la session est partie ailleurs, gardé d'un démarrage d'Admin à l'autre.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moved {
    pub id: String,
    near: String,
    to: Face,
}

impl Moved {
    /// Ce passage-là, pour l'appareil que la session quitte.
    pub fn by(a: &Ask) -> Option<Moved> {
        a.leaves().map(|id| Moved { id: id.to_string(), near: a.id.clone(), to: a.receiver.clone() })
    }

    pub fn near(&self) -> &str {
        &self.near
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
    /// Il vient de refuser, ou de voir passer une demande retirée.
    TooSoon,
    /// Il ne veut plus de demandes de cet appareil.
    Never,
    /// Cette session a plusieurs écrans : elle ne passe pas encore.
    SeveralScreens,
    /// L'appareil visé est déjà un écran de l'ordinateur.
    IsDisplay(String),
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
    /// Ce qui s'arrêtera si la session passe.
    pub stops: Vec<&'static str>,
}

/// Des demandes refusées ou retirées de suite.
struct Rest {
    times: usize,
    /// Un passage ouvert puis laissé là y compte : un « oui » ne l'efface pas,
    /// seule une session passée pour de bon le fait.
    passage: bool,
    last: Instant,
    /// Rien à redemander d'ici là.
    until: Instant,
}

/// Ce que comptent ces refus : l'appareil qui demande à cet appareil, et son
/// compte entier au compte d'en face, quand ce n'est pas le même.
fn rest_keys(asker: (&str, &str), giver: (&str, &str)) -> impl Iterator<Item = (String, String)> {
    let accounts = (!asker.1.is_empty() && asker.1 != giver.1).then(|| (format!("compte {}", asker.1), format!("compte {}", giver.1)));
    [(asker.0.to_string(), giver.0.to_string())].into_iter().chain(accounts)
}

/// « Arrêter » : dans quelle session, qui l'a dit, et à quel appareil.
struct Unseen {
    session: String,
    by: String,
    to: String,
}

#[derive(Default)]
struct Inner {
    devices: HashMap<String, Present>,
    asks: Vec<Ask>,
    turns: u64,
    consents: Consents,
    /// Refus de suite, du demandeur à celui qui répond ([`rest_keys`]).
    refusals: HashMap<(String, String), Rest>,
    /// L'écran en plus en place : sa demande, son numéro chez Kyber, son côté.
    extra: Option<(String, u32, Place)>,
    /// L'appareil en session ([`Near::seat`]).
    in_session: Option<String>,
    /// « Arrêter » tient jusqu'à la fin de la session, même si elle passe puis revient.
    unseen: Vec<Unseen>,
    /// La session née du dernier passage, tant que personne ne l'a relue en cours.
    passed: Option<String>,
    /// L'image en cours ne se regarde pas de loin : en HDR, il en faudrait une seconde.
    unwatchable: bool,
    /// Ceux dont la session est passée ailleurs, jusqu'à ce que la personne en
    /// ouvre une : de quel passage, et vers qui.
    moved: HashMap<String, (String, Face)>,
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
        self.refusals.retain(|_, r| now.saturating_duration_since(r.last) < REFUSALS_LAST);
        let (mut unanswered, mut abandoned) = (Vec::new(), Vec::new());
        for a in &mut self.asks {
            let age = now.saturating_duration_since(a.since);
            let end = match a.state {
                State::Waiting if age >= ASK_LIFE => Some(End::Expired),
                State::Waiting if a.answers.iter().any(|n| !self.devices.contains_key(&n.id)) => Some(End::Gone),
                State::Accepted if age >= TICKET_LIFE => Some(End::Expired),
                State::Open if a.moves() && a.opened.is_some_and(|at| now.saturating_duration_since(at) >= TAKE_WITHIN) => Some(End::Failed),
                State::Open if age >= BEAT_GRACE => Some(End::Gone),
                State::Passed if age >= HANDOVER => Some(End::Done),
                _ => None,
            };
            if let Some(end) = end {
                if a.state == State::Waiting && end == End::Expired {
                    unanswered.push(a.clone());
                }
                if a.state == State::Open && a.moves() {
                    abandoned.push(a.clone());
                }
                a.closing = a.sent;
                (a.state, a.since, a.ticket) = (State::Ended(end), now, None);
                moved = true;
            }
        }
        for a in &unanswered {
            self.rest(a, a.answers.iter().map(|n| n.id.as_str()), &UNANSWERED_REST, now);
        }
        for a in &abandoned {
            self.abandoned(a, now);
        }
        moved |= self.blind(now);
        self.asks.retain(|a| a.live() || a.closing || now.saturating_duration_since(a.since) < TOLD);
        moved || before != (self.devices.len(), self.asks.len())
    }

    fn end(&mut self, id: &str, why: End, now: Instant) -> Option<Ask> {
        let a = self.asks.iter_mut().find(|a| a.id == id && a.live())?;
        let was = a.clone();
        a.closing = a.sent;
        (a.state, a.since, a.ticket) = (State::Ended(why), now, None);
        Some(was)
    }

    /// Un regard ne tient que tant que l'app regardée est là et sait montrer
    /// l'œil, que celui qui regarde est sur ce réseau, et que l'image s'y prête.
    fn blind(&mut self, now: Instant) -> bool {
        let over = |a: &&Ask| {
            let seen = a.holder.as_ref().and_then(|h| self.devices.get(h)).is_some_and(|d| d.who.eye);
            let far = a.parties.iter().any(|p| p.id == a.receiver.id && p.away);
            a.live() && a.what == What::Live && (!seen || far || self.unwatchable)
        };
        let all: Vec<(String, End)> = self.asks.iter().filter(over).map(|a| (a.id.clone(), if self.unwatchable { End::Stopped } else { End::Gone })).collect();
        all.iter().for_each(|(id, why)| drop(self.end(id, *why, now)));
        !all.is_empty()
    }

    /// Ces appareils attendent avant qu'on leur redemande, de plus en plus.
    fn rest<'a>(&mut self, a: &Ask, givers: impl Iterator<Item = &'a str>, after: &[Duration], now: Instant) {
        for giver in givers {
            for key in rest_keys((a.asker(), a.user(a.asker())), (giver, a.user(giver))) {
                let r = self.refusals.entry(key).or_insert(Rest { times: 0, passage: false, last: now, until: now });
                r.times += 1;
                r.last = now;
                r.until = r.until.max(now + after[r.times.min(after.len()) - 1]);
            }
        }
    }

    /// Un passage ouvert puis laissé là compte comme une demande sans réponse,
    /// dans les deux sens : celui qui reçoit en est toujours l'auteur.
    fn abandoned(&mut self, a: &Ask, now: Instant) {
        let from = a.leaves().unwrap_or(HERE).to_string();
        let (receiver, account) = (a.receiver.id.clone(), a.receiver.user.clone());
        for (asker, giver) in [((receiver.as_str(), account.as_str()), (from.as_str(), a.user(&from))), ((from.as_str(), a.user(&from)), (receiver.as_str(), account.as_str()))] {
            for key in rest_keys(asker, giver) {
                let r = self.refusals.entry(key).or_insert(Rest { times: 0, passage: false, last: now, until: now });
                r.passage = true;
                r.times += 1;
                r.last = now;
                r.until = r.until.max(now + UNANSWERED_REST[r.times.min(UNANSWERED_REST.len()) - 1]);
            }
        }
    }

    /// Ce que cet appareil peut savoir de la session en cours (docs/envoyer.md) :
    /// son nom s'il a le droit de le voir, sinon seulement qu'il peut demander.
    fn session_for(&self, me: &Arrival) -> Value {
        let Some(id) = self.in_session.as_deref().filter(|id| *id != me.party.id) else { return Value::Null };
        match self.devices.get(id) {
            Some(d) if self.shows(me, &d.who) => {
                let n = self.named(&me.party.id, &Face::from(&d.who));
                json!({
                    "id": n.id, "name": n.name, "code": n.code, "person": n.person, "kind": d.who.kind,
                    "gives": self.granted(id, &me.party.id, Use::Give), "live": self.granted(id, &me.party.id, Use::Live) && !self.hidden(me),
                    // Cet appareil peut le demander : l'autre saura montrer qu'on le regarde.
                    "sees": d.who.eye && !self.hidden(me),
                })
            }
            Some(_) => json!({ "can_ask": true }),
            // Un navigateur, une app d'avant, ou fermée : elle ne répondrait pas.
            None => Value::Null,
        }
    }

    /// Cet appareil ne regarde pas la session en cours : il vient par le relais,
    /// l'image ne s'y prête pas, ou on lui a répondu « Arrêter ».
    fn hidden(&self, me: &Arrival) -> bool {
        let stopped = |u: &Unseen| u.to == me.party.id && (u.by == HERE || Some(u.by.as_str()) == self.in_session.as_deref());
        me.party.away || self.unwatchable || self.unseen.iter().any(stopped)
    }

    /// Le nom à montrer à l'appareil `to`. Le code s'y joint tant qu'aucun
    /// accord n'existe entre eux, pour un compte partagé, et quand deux
    /// appareils présents portent le même nom ; la personne, quand le compte
    /// n'est pas le sien.
    fn named(&self, to: &str, d: &Face) -> Named {
        let me = to == d.id;
        let met = me || self.consents.list.iter().any(|c| !c.never && (c.is(to, &d.id) || c.is(&d.id, to)));
        let twin = self.devices.values().any(|o| o.who.party.id != d.id && o.who.name.eq_ignore_ascii_case(&d.name));
        let same = me || self.devices.get(to).is_some_and(|o| o.who.party.user == d.user);
        Named {
            id: d.id.clone(),
            name: d.name.clone(),
            code: (d.shared || twin || !met).then(|| d.code.clone()),
            person: d.person.clone().filter(|_| !same),
        }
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
        let to = me.unwrap_or(HERE);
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
            let mut v = json!(self.named(to, &Face::from(&d.who)));
            (v["kind"], v["can"], v["busy"]) = (json!(d.who.kind), json!(can), json!(self.busy(&d.who.party.id)));
            v
        });
        rows.filter(|d| d["can"].as_array().is_some_and(|c| !c.is_empty())).collect()
    }

    fn busy(&self, id: &str) -> bool {
        // Regarder n'occupe pas : on peut y recevoir la session, ou devenir un écran.
        self.asks.iter().any(|a| a.live() && ((a.receiver.id == id && a.what != What::Live) || a.answers.iter().any(|n| n.id == id)))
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
            let theirs = || i.devices.iter().filter(|(_, d)| d.who.party.user == who.party.user);
            if !i.devices.contains_key(&id) && theirs().count() >= MAX_DEVICES {
                let oldest = theirs().min_by_key(|(_, d)| d.seen).map(|(k, _)| k.clone());
                oldest.map(|k| i.devices.remove(&k));
            }
            // Ses demandes savent par où il vient maintenant.
            for p in i.asks.iter_mut().flat_map(|a| &mut a.parties).filter(|p| p.id == id) {
                p.away = who.party.away;
            }
            let knows = i.devices.get(&id).map(|d| (d.told.clone(), d.knows.clone())).unwrap_or_default();
            i.devices.insert(id, Present { who, turn, seen: now, told: knows.0, knows: knows.1 });
            // Revenu sans savoir montrer l'œil, ou par le relais : plus de regard.
            let blind = i.blind(now);
            (turn, news || blind)
        });
        if news {
            self.changed.notify_waiters();
        }
        turn
    }

    /// Il revient avec cette réponse : il l'a lue.
    pub fn heard(&self, id: &str, tag: &str) {
        let mut i = self.inner.lock().unwrap();
        let Some(d) = i.devices.get_mut(id).filter(|d| !tag.is_empty() && d.told.0 == tag && d.knows != d.told.1) else { return };
        d.knows = d.told.1.clone();
        drop(i);
        self.changed.notify_waiters();
    }

    /// L'appareil en session sait-il qu'on va le regarder par cette demande ?
    pub fn aware(&self, id: &str) -> bool {
        let i = self.inner.lock().unwrap();
        let holder = i.asks.iter().find(|a| a.id == id).and_then(|a| a.holder.clone());
        holder.and_then(|h| i.devices.get(&h)).is_some_and(|d| d.knows.iter().any(|k| k == id))
    }

    /// L'image de la session se regarde-t-elle de loin ? Non : les regards finissent.
    pub fn watchable(&self, yes: bool, now: Instant) {
        let changed = self.with(now, |i| {
            let changed = std::mem::replace(&mut i.unwatchable, !yes) == yes;
            i.blind(now) || changed
        });
        if changed {
            self.changed.notify_waiters();
        }
    }

    /// Quelqu'un d'autre que l'appareil en session est là : l'image l'intéresse peut-être.
    pub fn onlookers(&self) -> bool {
        let i = self.inner.lock().unwrap();
        i.in_session.is_some() && i.devices.keys().any(|d| Some(d.as_str()) != i.in_session.as_deref())
    }

    /// Le jeton de ce regard va partir : à sa fin, l'œil attendra Kyber. Faux :
    /// il est déjà fini, et rien ne doit partir.
    pub fn sends(&self, id: &str) -> bool {
        let mut i = self.inner.lock().unwrap();
        let Some(a) = i.asks.iter_mut().find(|a| a.id == id && a.served()) else { return false };
        a.sent = a.what == What::Live;
        true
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
            let receiving: Vec<&str> = i.asks.iter().filter(|a| a.served() && a.receiver.id == who).map(|a| a.id.as_str()).collect();
            let watched: Vec<Value> = i
                .asks
                .iter()
                // Un regard se dit avant que l'image parte, et jusqu'à ce que Kyber l'ait fermé.
                .filter(|a| a.served() || a.closing || (a.what == What::Live && a.state == State::Accepted))
                // Pas encore fermé, il se montre aussi à qui vient de prendre la session.
                .filter(|a| a.what != What::Screen && a.receiver.id != who)
                .filter(|a| who == HERE || a.holder.as_deref() == Some(who) || (a.closing && i.in_session.as_deref() == Some(who)))
                .map(|a| {
                    let n = i.named(who, &a.receiver);
                    json!({ "id": a.id, "what": a.what, "name": n.name, "code": n.code, "person": n.person })
                })
                .collect();
            let mut v = json!({
                "ask": to_me.map(|a| json!({
                    "id": a.id, "what": a.what, "place": a.place, "from": a.from.as_ref().map(|f| i.named(who, f)),
                    // Un autre appareil veut devenir un écran pendant ma session.
                    "adds": a.use_for(who) == Use::Adds,
                    "receiver": i.named(who, &a.receiver),
                    // L'accord est déjà gardé ici : l'app peut répondre sans rien montrer, si elle l'a gardé aussi.
                    "known": i.granted(who, a.asker(), a.use_for(who)),
                    "stops": a.stops,
                })),
                "asked": mine.into_iter().chain(ready).collect::<Vec<_>>(),
                "receiving": receiving,
                "watched": watched,
            });
            let leaving: Vec<&str> = i.asks.iter().filter(|a| a.leaving && a.live() && a.receiver.id == who).map(|a| a.id.as_str()).collect();
            if !leaving.is_empty() {
                v["leaving"] = json!(leaving);
            }
            // Où pousser le pointeur : cela ne regarde que l'appareil en session.
            if i.in_session.as_deref() == Some(who)
                && let Some((id, display, place)) = &i.extra
                && i.asks.iter().any(|a| a.id == *id && a.state == State::Open)
            {
                v["extra"] = json!({ "display": display, "place": place });
            }
            if list {
                v["devices"] = i.list(me, offered);
            }
            if offered.contains(&What::Session)
                && let Some(d) = me.and_then(|id| i.devices.get(id))
            {
                let session = i.session_for(&d.who);
                if !session.is_null() {
                    v["session"] = session;
                }
            }
            if let Some((near, to)) = i.moved.get(who) {
                v["moved"] = json!({ "near": near, "to": i.named(who, to) });
            }
            let tag = hex::encode(&Sha256::digest(v.to_string().as_bytes())[..8]);
            v["tag"] = json!(tag);
            if let Some(d) = i.devices.get_mut(who) {
                let eyes = v["watched"].as_array().into_iter().flatten().filter_map(|w| w["id"].as_str().map(str::to_string)).collect();
                d.told = (tag, eyes);
            }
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
            // « Reprendre ici » sans dire à qui : à l'appareil en session.
            let to = w.to.as_deref().or(if w.what == What::Bring { holder.id() } else { None });
            // L'appareil visé, seulement parmi ceux que l'on voit.
            let target = match to.filter(|to| Some(*to) != me) {
                Some(to) => {
                    let d = i.devices.get(to).map(|d| d.who.clone()).ok_or(No::NotThere)?;
                    // « Reprendre ici » seul s'adresse à un appareil que l'on ne connaît pas.
                    let brings = w.what == What::Bring && holder.id() == Some(to);
                    if from.as_ref().is_some_and(|m| !i.shows(m, &d) && !brings) {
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
            if w.what == What::Live {
                let asks = |own: bool| i.asks.iter().filter(|a| a.what == What::Live && (a.live() || a.closing) && (!own || a.receiver.id == receiver.party.id)).count();
                if !answers.iter().all(|a| a.eye) || i.hidden(&receiver) {
                    return Err(No::Unable);
                }
                if asks(true) > 0 || asks(false) >= MAX_EYES {
                    return Err(No::Busy);
                }
            }
            let asker = me.unwrap_or(HERE);
            let account = from.as_ref().map_or("", |d| &d.party.user);
            for a in &answers {
                let (giver, user) = (a.party.id.as_str(), a.party.user.as_str());
                // « Ne plus demander » vaut pour tous les appareils d'un autre compte.
                let other = |o: &Side| o.id == asker || (!account.is_empty() && account != user && o.user == account);
                if i.consents.list.iter().any(|c| c.never && c.giver.id == giver && other(&c.other)) {
                    return Err(No::Never);
                }
                if rest_keys((asker, account), (giver, user)).any(|k| i.refusals.get(&k).is_some_and(|r| now < r.until)) {
                    return Err(No::TooSoon);
                }
            }
            let moves = matches!(w.what, What::Session | What::Bring);
            if moves && i.asks.iter().any(|a| a.live() && a.what == What::Screen && a.receiver.id == receiver.party.id) {
                return Err(No::IsDisplay(receiver.name.clone()));
            }
            // Une session ne passe qu'à un appareil à la fois. Celui qui la regarde
            // déjà peut la reprendre : son image devient le passage.
            if moves && i.asks.iter().any(|a| a.live() && a.moves()) {
                return Err(No::Busy);
            }
            if i.busy(&receiver.party.id) || answers.iter().any(|a| i.busy(&a.party.id)) {
                return Err(No::Busy);
            }
            if i.asks.iter().filter(|a| a.live() && a.from.is_some() && a.user(a.asker()) == account).count() >= MAX_LIVE_ASKS {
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
                from: from.as_ref().map(Face::from),
                receiver: Face::from(&receiver),
                answers: answers.iter().map(Face::from).collect(),
                said_yes: vec![],
                holder: holder.id().map(str::to_string),
                leaver: holder.id().and_then(|h| i.devices.get(h)).map(|d| d.who.name.clone()).unwrap_or_default(),
                session: (w.what != What::Screen).then(|| holder.session().map(str::to_string)).flatten(),
                place: w.place,
                window: w.window,
                parties,
                state,
                since: now,
                opened: None,
                image: Value::Null,
                stops: if moves { w.stops } else { vec![] },
                ticket,
                secret: String::new(),
                leaving: false,
                sent: false,
                closing: false,
                suspended: None,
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
            let (view, a) = (a.view(me), a.clone());
            if yes {
                // Pour un passage, c'est la session passée qui efface l'attente ([`Near::take`]).
                let keys = rest_keys((&asker, a.user(&asker)), (me, a.user(me)));
                for k in keys.filter(|_| !a.moves()) {
                    if i.refusals.get(&k).is_some_and(|r| !r.passage) {
                        i.refusals.remove(&k);
                    }
                }
            } else {
                i.rest(&a, [me].into_iter(), &REFUSED_REST, now);
            }
            if matches!(reply, Reply::Always | Reply::Never) {
                let side = |id: &str| if id == HERE { Some(Side::here()) } else { i.devices.get(id).map(|d| Side::of(&d.who)) };
                if let (Some(giver), Some(other)) = (side(me), side(&asker)) {
                    let c = Consent { giver, other, use_, since: at, never: reply == Reply::Never };
                    // Un oui efface « Ne plus demander », et l'inverse efface tous les oui.
                    i.consents.list.retain(|o| !o.is(me, &asker) || (o.use_ != use_ && !o.never && !c.never));
                    // Pleins pour ce compte : le plus ancien oui s'en va. Un « Ne plus
                    // demander » reste ; un de trop n'est qu'un refus.
                    let theirs = |o: &Consent| o.giver.user == c.giver.user && o.never == c.never;
                    let full = i.consents.list.iter().filter(|o| theirs(o)).count() >= MAX_CONSENTS;
                    if full && !c.never {
                        let oldest = i.consents.list.iter().position(theirs);
                        oldest.map(|at| i.consents.list.remove(at));
                    }
                    if !(full && c.never) {
                        i.consents.list.push(c);
                    }
                    self.save(i);
                }
            }
            if reply == Reply::Never {
                // Ce qu'il regardait encore ici s'arrête aussi, lui ou un autre appareil de ce compte.
                let (mine, theirs) = (a.user(me).to_string(), a.user(&asker).to_string());
                let over = |o: &&Ask| o.live() && o.what == What::Live && o.leaves() == Some(me) && (o.receiver.id == asker || (!theirs.is_empty() && theirs != mine && o.receiver.user == theirs));
                let looks: Vec<String> = i.asks.iter().filter(over).map(|o| o.id.clone()).collect();
                looks.iter().for_each(|o| drop(i.end(o, End::Stopped, now)));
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
            open.opened = Some(now);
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
                // Passée : le signe de vie de la session a pris la suite.
                State::Passed => Ok(()),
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
        self.inner.lock().unwrap().asks.iter().any(|a| a.id == id && a.served())
    }

    /// Un regard depuis l'accueil, encore en cours.
    pub fn is_live(&self, id: &str) -> bool {
        self.inner.lock().unwrap().asks.iter().any(|a| a.id == id && a.live() && a.what == What::Live)
    }

    /// Les regards finis que Kyber n'a pas encore fermés.
    pub fn closing(&self) -> Vec<String> {
        self.inner.lock().unwrap().asks.iter().filter(|a| a.closing).map(|a| a.id.clone()).collect()
    }

    /// Kyber les a fermés : l'œil s'en va.
    pub fn closed(&self, ids: &[String]) {
        if ids.is_empty() {
            return;
        }
        self.inner.lock().unwrap().asks.iter_mut().filter(|a| ids.contains(&a.id)).for_each(|a| a.closing = false);
        self.changed.notify_waiters();
    }

    /// Cette demande montre la session.
    pub fn looks(&self, id: &str) -> bool {
        self.inner.lock().unwrap().asks.iter().any(|a| a.id == id && a.live() && a.looks())
    }

    /// Cette demande fait passer une session.
    #[cfg(test)]
    pub fn moves(&self, id: &str) -> bool {
        self.inner.lock().unwrap().asks.iter().any(|a| a.id == id && a.live() && a.moves())
    }

    /// La fonction est coupée dans Admin : ce qui s'en servait finit. Une
    /// session déjà passée continue.
    pub fn switch_off(&self, screens: bool, now: Instant) {
        self.with(now, |i| {
            let ids: Vec<String> = i.asks.iter().filter(|a| a.live() && a.state != State::Passed && (a.what == What::Screen) == screens).map(|a| a.id.clone()).collect();
            for id in ids {
                i.end(&id, End::Stopped, now);
            }
        });
        self.changed.notify_waiters();
    }

    /// Ce que l'appareil qui reçoit devra savoir lire : dit avec son jeton.
    pub fn describe(&self, id: &str, image: Value) {
        if let Some(a) = self.inner.lock().unwrap().asks.iter_mut().find(|a| a.id == id && a.live()) {
            a.image = image;
        }
    }

    /// Le nouveau prend la session. `pass` la fait passer, sous le verrou des
    /// demandes : vrai, et la demande est passée, toute autre liée à la session
    /// d'avant finit, et l'ancien est prévenu. Elle rend le secret de la
    /// session née de là ; rien, et rien ne change.
    ///
    /// Redemandé, `Ok(false)` : c'est déjà fait.
    pub fn take(&self, id: &str, me: &str, secret: &str, now: Instant, pass: impl FnOnce(&Ask) -> Option<String>) -> Result<bool, No> {
        let done = self.with(now, |i| {
            let given = |a: &&Ask| a.id == id && a.moves() && a.receiver.id == me && !a.secret.is_empty() && same(secret, &a.secret);
            let a = i.asks.iter().find(given).cloned().ok_or(No::Unknown)?;
            match a.state {
                State::Open => {}
                State::Passed | State::Ended(End::Done) => return Ok(false),
                _ => return Err(No::NoSession),
            }
            let Some(next) = pass(&a) else { return Err(No::NoSession) };
            if let Some(t) = i.asks.iter_mut().find(|t| t.id == a.id) {
                (t.state, t.since) = (State::Passed, now);
            }
            let others: Vec<String> = i.asks.iter().filter(|o| o.live() && o.id != a.id && o.what != What::Screen && o.session.is_some()).map(|o| o.id.clone()).collect();
            for o in others {
                i.end(&o, End::Session, now);
            }
            i.moved.remove(me);
            i.unseen.iter_mut().filter(|u| Some(u.session.as_str()) == a.session()).for_each(|u| u.session.clone_from(&next));
            i.passed = Some(next);
            if let Some(old) = a.leaves() {
                for (asker, giver) in [(me, old), (old, me)] {
                    rest_keys((asker, a.user(asker)), (giver, a.user(giver))).for_each(|k| drop(i.refusals.remove(&k)));
                }
                i.moved.insert(old.to_string(), (a.id.clone(), a.receiver.clone()));
            }
            i.in_session = Some(me.to_string());
            Ok(true)
        });
        self.changed.notify_waiters();
        done
    }

    /// L'image de la connexion d'hôte est là : le spectateur a fini son travail.
    pub fn settled(&self, me: &str, now: Instant) -> Option<String> {
        let id = self.with(now, |i| {
            let id = i.asks.iter().find(|a| a.state == State::Passed && a.receiver.id == me)?.id.clone();
            i.end(&id, End::Done, now);
            Some(id)
        });
        if id.is_some() {
            self.changed.notify_waiters();
        }
        id
    }

    /// Aucune session ne passe pendant `f`. Rien d'ici ne s'y appelle : ce
    /// verrou est le même.
    pub fn held<T>(&self, f: impl FnOnce() -> T) -> T {
        let _held = self.inner.lock().unwrap();
        f()
    }

    /// Où est passée la session de cet appareil ; `None` : nulle part, ou la
    /// personne en a ouvert une depuis.
    pub fn moved(&self, me: &str) -> Option<Value> {
        let i = self.inner.lock().unwrap();
        i.moved.get(me).map(|(near, to)| json!({ "near": near, "to": i.named(me, to) }))
    }

    pub fn all_moved(&self) -> Vec<Moved> {
        let i = self.inner.lock().unwrap();
        i.moved.iter().map(|(id, (near, to))| Moved { id: id.clone(), near: near.clone(), to: to.clone() }).collect()
    }

    pub fn restore_moved(&self, all: Vec<Moved>) {
        self.inner.lock().unwrap().moved = all.into_iter().map(|m| (m.id, (m.near, m.to))).collect();
    }

    /// L'appareil qui reçoit, tel qu'il s'est présenté.
    pub fn receiver(&self, id: &str) -> Option<Arrival> {
        let i = self.inner.lock().unwrap();
        let a = i.asks.iter().find(|a| a.id == id)?;
        i.devices.get(&a.receiver.id).map(|d| d.who.clone())
    }

    pub fn receiver_name(&self, id: &str) -> Option<String> {
        self.inner.lock().unwrap().asks.iter().find(|a| a.id == id).map(|a| a.receiver.name.clone())
    }

    /// Un appareil présent, d'après son numéro.
    pub fn present(&self, id: &str) -> Option<Arrival> {
        self.inner.lock().unwrap().devices.get(id).map(|d| d.who.clone())
    }

    /// La personne ouvre une session sur cet appareil : il n'est plus « parti ».
    pub fn came_back(&self, me: &str) {
        if self.inner.lock().unwrap().moved.remove(me).is_some() {
            self.changed.notify_waiters();
        }
    }

    /// Une session commence : les écrans en plus qui doivent partir. Leurs
    /// appareils sont priés de se refermer. `keeps` : ceux que cette session
    /// connaît restent. Rend leurs demandes.
    pub fn ask_to_leave(&self, keeps: impl Fn(&Party) -> bool, now: Instant) -> Vec<String> {
        let ids = self.with(now, |i| {
            let goes = |a: &&mut Ask| a.live() && a.what == What::Screen && a.suspended.is_none() && !a.parties.iter().any(&keeps);
            i.asks.iter_mut().filter(goes).map(|a| { a.leaving = true; a.id.clone() }).collect::<Vec<_>>()
        });
        if !ids.is_empty() {
            self.changed.notify_waiters();
        }
        ids
    }

    /// Un écran en plus ne reste pendant une session que si l'appareil qui l'a
    /// est l'un de ceux de la demande : il l'a faite, ou l'a acceptée. Session
    /// commencée sans lui : l'écran se retire. Demandé depuis une session, il
    /// s'arrête avec elle. Suspendu, il attend que l'app prouve sa clé.
    ///
    /// Rend ceux qui reprennent leur place : à rouvrir ([`crate::cut::resume`]).
    pub fn follow(&self, holder: &Holder, now: Instant) -> Vec<String> {
        self.seat(holder);
        let (gone, back) = self.with(now, |i| {
            let (mut gone, mut back) = (Vec::new(), Vec::new());
            // Liée à une session qui n'est plus celle en cours : autre passage, direct.
            let (now_on, passed) = (holder.session(), i.passed.take());
            i.unseen.retain(|u| Some(u.session.as_str()) == now_on || Some(&u.session) == passed.as_ref());
            // Lue avant le passage, `holder` est peut-être encore l'ancienne.
            i.passed = passed.filter(|p| Some(p.as_str()) != now_on);
            let over = |a: &&Ask| a.live() && a.state != State::Passed && a.what != What::Screen && a.session.is_some() && a.session.as_deref() != holder.session();
            gone.extend(i.asks.iter().filter(over).map(|a| (a.id.clone(), End::Session)));
            for a in i.asks.iter_mut().filter(|a| a.live() && a.what == What::Screen) {
                let theirs = |id: &str| a.parties.iter().any(|p| p.id == id);
                match (holder, a.suspended) {
                    // Elle se prépare encore : rien n'est décidé.
                    (_, Some((until, false))) if now < until => {}
                    (Holder::Mute { .. }, Some((until, true))) if now < until => {}
                    (Holder::Known { id, .. }, Some((_, true))) if theirs(id) => back.push(a.id.clone()),
                    // Elle n'a pas commencé, ou s'est déjà finie.
                    (Holder::Nobody, Some((until, true))) if now < until => back.push(a.id.clone()),
                    (_, Some(_)) => gone.push((a.id.clone(), End::Session)),
                    (Holder::Nobody, None) => {
                        let asked_from = a.from.as_ref().map(|f| f.id.as_str());
                        if a.holder.is_some() && a.holder.as_deref() == asked_from && a.holder.as_deref() != Some(a.receiver.id.as_str()) {
                            gone.push((a.id.clone(), End::Stopped));
                        }
                    }
                    (Holder::Known { id, .. }, None) if theirs(id) => {}
                    (Holder::Known { .. } | Holder::Mute { .. }, None) => gone.push((a.id.clone(), End::Session)),
                }
                if back.last() == Some(&a.id) {
                    a.suspended = None;
                }
            }
            (gone, back)
        });
        for (id, why) in gone {
            self.end(&id, why, now);
        }
        back
    }

    /// Une session s'ouvre sans clé prouvée : les écrans en plus ouverts sous
    /// ce compte sont suspendus, le temps de savoir si c'est quelqu'un des leurs.
    pub fn suspend(&self, user: &str, now: Instant) -> Vec<String> {
        self.with(now, |i| {
            let same = |a: &&mut Ask| a.state == State::Open && a.what == What::Screen && a.parties.iter().any(|p| p.user == user);
            i.asks.iter_mut().filter(same).map(|a| { a.suspended = Some((now + PREPARE_WAIT, false)); a.id.clone() }).collect()
        })
    }

    /// Plus rien ne se prépare : la session a commencé, ou n'aura pas lieu.
    pub fn prepared(&self, now: Instant) {
        self.with(now, |i| {
            for s in i.asks.iter_mut().filter_map(|a| a.suspended.as_mut()).filter(|s| !s.1) {
                *s = (now + PROOF_WAIT, true);
            }
        });
    }

    #[cfg(test)]
    pub fn wait_is_over(&self) {
        self.inner.lock().unwrap().asks.iter_mut().filter_map(|a| a.suspended.as_mut()).for_each(|s| s.0 = Instant::now());
    }

    pub fn is_suspended(&self, id: &str) -> bool {
        self.inner.lock().unwrap().asks.iter().any(|a| a.id == id && a.live() && a.suspended.is_some())
    }

    /// L'appareil en session : lui seul apprend où est l'écran en plus.
    pub fn seat(&self, holder: &Holder) {
        let id = holder.id().map(str::to_string);
        let changed = std::mem::replace(&mut self.inner.lock().unwrap().in_session, id.clone()) != id;
        if changed {
            self.changed.notify_waiters();
        }
    }

    /// Celui qui a demandé annule ou arrête ; celui qui reçoit s'arrête ; celui
    /// dont l'accord compte aussi. `None` : pas à lui, ou déjà finie.
    pub fn stop(&self, id: &str, me: Option<&str>, format: bool, now: Instant) -> Option<Ask> {
        let who = me.unwrap_or(HERE);
        let was = self.with(now, |i| {
            let a = i.asks.iter().find(|a| a.id == id && a.live() && a.state != State::Passed)?;
            let both = a.asker() == who || a.receiver.id == who || a.leaves() == Some(who);
            let why = if format && a.receiver.id == who {
                End::Format
            } else if a.moves() && both {
                // Un passage s'annule des deux côtés, et dans les deux sens.
                End::Cancelled
            } else if a.asker() == who {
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
            let was = i.end(id, why, now)?;
            // Celui qu'on regarde a dit non : cela vaut pour toute sa session.
            if was.what == What::Live && (me.is_none() || was.leaves() == Some(who)) && let Some(session) = was.session.clone() {
                i.unseen.push(Unseen { session, by: who.to_string(), to: was.receiver.id.clone() });
            }
            // Retirée avant la réponse : on ne la remontre pas aussitôt.
            if was.state == State::Waiting {
                i.rest(&was, was.answers.iter().map(|n| n.id.as_str()), &UNANSWERED_REST, now);
            } else if was.moves() && was.state == State::Open {
                // Ouvert, il a vu l'image : même « je ne lis pas ce format » compte.
                i.abandoned(&was, now);
            }
            Some(was)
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
