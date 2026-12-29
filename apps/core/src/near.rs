//! Les appareils proches (docs/ecran-en-plus.md, « Trouver un appareil, lui
//! demander ») : la base commune de l'écran en plus et de l'envoi d'une session
//! ou d'une fenêtre.
//!
//! Tant que l'app est ouverte, [`Watch`] se présente à chacun de ses
//! ordinateurs et attend. Rien n'est ouvert ni annoncé sur le réseau : la
//! Station est le point de rendez-vous, sur place comme par le relais.
//!
//! L'app montre la demande ([`Asked`]) ou l'accepte sans la montrer, selon
//! [`Consents::covers`] ; elle garde les accords ([`Consents`]) sur l'appareil.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::console::{Answer, Console, ConsoleError, DeviceInfo};
use crate::i18n::{self, Lang, tr};
use crate::share::{ShareDisplay, ShareKyber};

/// La Station tient sa réponse 20 s au plus.
const HOLD_WITHIN: Duration = Duration::from_secs(35);
const CALL_WITHIN: Duration = Duration::from_secs(10);
/// Créer un écran prend une à huit secondes.
const OPEN_WITHIN: Duration = Duration::from_secs(25);
/// Entre deux essais d'un ordinateur qui ne répond pas.
const RETRY: [u64; 4] = [2, 5, 15, 30];
/// Une Station qui ne connaît pas la fonction : de loin en loin, elle a pu
/// être mise à jour.
const TOO_OLD_RETRY: Duration = Duration::from_secs(600);
/// Accords gardés au plus.
const MAX_CONSENTS: usize = 64;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    Left,
    #[default]
    Right,
}

/// `near` de `info` : ce que cette Station sait faire. Absent ou vide, l'app
/// ne montre rien.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NearInfo {
    #[serde(default, deserialize_with = "known")]
    pub can: Vec<What>,
}

impl NearInfo {
    pub fn can(&self, what: What) -> bool {
        self.can.contains(&if what == What::Bring { What::Session } else { what })
    }
}

/// Les mots d'une version plus récente sont laissés de côté.
fn known<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<What>, D::Error> {
    Ok(Vec::<Value>::deserialize(d)?.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect())
}

fn known_asks<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Mine>, D::Error> {
    Ok(Vec::<Value>::deserialize(d)?.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect())
}

fn known_ask<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Asked>, D::Error> {
    Ok(serde_json::from_value(Value::deserialize(d)?).ok())
}

/// L'écran de l'appareil, en pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Size {
    pub width: u32,
    pub height: u32,
    pub refresh: u32,
    #[serde(default)]
    pub hdr: bool,
}

/// Comment l'appareil se présente.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    pub device: DeviceInfoEq,
    #[serde(default)]
    pub screen: Option<Size>,
    /// Ce qu'il sait recevoir en ce moment : rien pendant une session.
    #[serde(default)]
    pub can: Vec<What>,
}

/// [`DeviceInfo`], comparable.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DeviceInfoEq(pub DeviceInfo);

impl PartialEq for DeviceInfoEq {
    fn eq(&self, o: &Self) -> bool {
        let f = |d: &DeviceInfo| (d.id.clone(), d.name.clone(), d.kind.clone(), d.os.clone(), d.app.clone());
        f(&self.0) == f(&o.0)
    }
}

/// Celui qui demande.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Who {
    pub id: String,
    pub name: String,
}

/// Une demande reçue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    pub id: String,
    pub what: What,
    #[serde(default)]
    pub place: Place,
    /// `None` : la personne devant l'ordinateur.
    #[serde(default)]
    pub from: Option<Who>,
    /// Secondes avant qu'elle expire.
    #[serde(default)]
    pub expires_in: u64,
}

impl Asked {
    /// Ce que lit la personne : la question, ce qui va se passer, qui demande.
    pub fn words(&self, lang: Lang, computer: &str) -> [String; 3] {
        let from = self.from.as_ref().map_or("", |f| f.name.as_str());
        let say = |key: &str| tr(lang, key, &[("computer", computer), ("from", from)]);
        let (title, text) = match self.what {
            What::Screen if self.place == Place::Left => ("near.ask_screen", "near.ask_screen_left"),
            What::Screen => ("near.ask_screen", "near.ask_screen_right"),
            What::Session => ("near.ask_session", "near.ask_session_text"),
            What::Bring => ("near.ask_bring", "near.ask_bring_text"),
            What::Window => ("near.ask_window", "near.ask_window_text"),
        };
        [say(title), say(text), say(if self.from.is_some() { "near.ask_from" } else { "near.ask_here" })]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Waiting,
    Accepted,
    Open,
    #[serde(other)]
    Ended,
}

/// Pourquoi une demande est finie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    Refused,
    Expired,
    Cancelled,
    Gone,
    Left,
    Stopped,
    #[serde(other)]
    Failed,
}

impl End {
    /// Ce que lit celui qui a demandé ; rien pour ce qu'il a arrêté lui-même.
    pub fn text(self, lang: Lang, device: &str) -> Option<String> {
        let key = match self {
            End::Refused => "near.refused",
            End::Expired => "near.expired",
            End::Gone => "near.gone",
            End::Left => "near.left",
            End::Stopped => "near.stopped",
            End::Failed => "near.failed",
            End::Cancelled => return None,
        };
        Some(tr(lang, key, &[("device", device)]))
    }
}

/// Une demande faite par cet appareil.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mine {
    pub id: String,
    pub what: What,
    pub to: String,
    #[serde(default)]
    pub to_name: String,
    pub state: Stage,
    #[serde(default)]
    pub place: Place,
    #[serde(default)]
    pub end: Option<End>,
    /// Seulement chez l'appareil qui reçoit, une fois acceptée ; sert une
    /// fois, dans les 30 s. Jamais dans un journal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticket: Option<String>,
}

/// Un appareil prêt à recevoir.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default, deserialize_with = "known")]
    pub can: Vec<What>,
    /// Il répond déjà à une demande, ou reçoit déjà quelque chose.
    #[serde(default)]
    pub busy: bool,
}

/// L'écran en plus de l'ordinateur : un appareil en session sur cet
/// ordinateur y fait passer le pointeur en poussant contre le bord de ce côté
/// ([`crate::session::Session::set_extra_display`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Extra {
    /// Son numéro chez Kyber.
    pub display: u32,
    #[serde(default)]
    pub place: Place,
}

/// Ce qu'un ordinateur a à dire à cet appareil.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct News {
    #[serde(default)]
    pub tag: String,
    #[serde(default, deserialize_with = "known_ask")]
    pub ask: Option<Asked>,
    #[serde(default, deserialize_with = "known_asks")]
    pub asked: Vec<Mine>,
    /// Les demandes dont cet appareil reçoit l'image en ce moment.
    #[serde(default)]
    pub receiving: Vec<String>,
    /// L'écran en plus de l'ordinateur en ce moment, de qui qu'il vienne.
    #[serde(default)]
    pub extra: Option<Extra>,
    /// Seulement quand la liste est regardée ([`Watch::look`]).
    #[serde(default)]
    pub devices: Option<Vec<Device>>,
}

/// Le jeton échangé : de quoi ouvrir la session de cet appareil
/// ([`crate::session::SessionParams::near`]). Le secret et le jeton de Kyber ne
/// vont jamais dans un journal.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opened {
    /// La demande ([`Mine::id`]).
    pub near: String,
    pub secret: String,
    pub what: What,
    #[serde(default)]
    pub place: Place,
    #[serde(default)]
    pub computer: String,
    pub kyber: ShareKyber,
    pub display: ShareDisplay,
    #[serde(default = "five")]
    pub beat: u64,
}

fn five() -> u64 {
    5
}

impl std::fmt::Debug for Opened {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Opened").field("near", &self.near).field("what", &self.what).field("place", &self.place).field("display", &self.display).finish_non_exhaustive()
    }
}

/// Réponse du signe de vie de l'appareil qui reçoit.
#[derive(Clone, Default, Deserialize)]
pub struct NearBeat {
    #[serde(default)]
    pub token: Option<String>,
    #[serde(default)]
    pub end: Option<End>,
}

/// Une demande qui n'est pas partie.
#[derive(Debug)]
pub enum NearError {
    /// Cette Station ne connaît pas la fonction.
    StationTooOld,
    /// `not_there`, `unable`, `busy`, `too_soon`, `unknown`, `no_session`, `lent`…
    Refused { code: String, message: String },
    Other(ConsoleError),
}

impl NearError {
    fn from_reply(status: u16, body: &Value) -> Self {
        let word = |k: &str| body.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        match (status, word("code")) {
            (404, code) if code.is_empty() => NearError::StationTooOld,
            (405, _) => NearError::StationTooOld,
            (403, code) if code == "relay_forbidden" => NearError::StationTooOld,
            (_, code) if !code.is_empty() => NearError::Refused { code, message: word("error") },
            _ => NearError::Other(crate::console::http_error(status, Some(body.clone()))),
        }
    }

    pub fn text(&self, lang: Lang) -> String {
        match self {
            NearError::StationTooOld => tr(lang, "near.too_old", &[]),
            NearError::Refused { message, .. } => message.clone(),
            NearError::Other(e) => e.text(lang),
        }
    }

    pub fn kind(&self) -> &str {
        match self {
            NearError::StationTooOld => "too_old",
            NearError::Refused { code, .. } => code,
            NearError::Other(_) => "failed",
        }
    }
}

impl std::fmt::Display for NearError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text(i18n::current()))
    }
}

impl std::error::Error for NearError {}

/// Les accords donnés (« Toujours accepter »), gardés par l'app sur cet
/// appareil, en JSON. Un accord vaut pour un ordinateur, d'après son
/// empreinte, et pour celui qui demande.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Consents {
    #[serde(default)]
    given: Vec<Consent>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Consent {
    /// Empreinte d'Admin.
    pub computer: String,
    /// Le nom de l'ordinateur, pour les réglages de l'app.
    pub computer_name: String,
    /// `None` : la personne devant cet ordinateur.
    pub from: Option<Who>,
}

impl Consents {
    /// Un texte illisible : aucun accord.
    pub fn from_json(json: &str) -> Self {
        serde_json::from_str(json).unwrap_or_default()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn list(&self) -> &[Consent] {
        &self.given
    }

    fn is(c: &Consent, computer: &str, from: Option<&Who>) -> bool {
        c.computer == computer && c.from.as_ref().map(|f| &f.id) == from.map(|f| &f.id)
    }

    /// Cette demande s'accepte sans être montrée. Jamais sans empreinte connue.
    pub fn covers(&self, computer: &str, ask: &Asked) -> bool {
        !computer.is_empty() && self.given.iter().any(|c| Self::is(c, computer, ask.from.as_ref()))
    }

    /// « Toujours accepter ». La plus ancienne s'en va au-delà de 64.
    pub fn give(&mut self, computer: &str, computer_name: &str, ask: &Asked) {
        if computer.is_empty() {
            return;
        }
        self.revoke(computer, ask.from.as_ref());
        if self.given.len() >= MAX_CONSENTS {
            self.given.remove(0);
        }
        self.given.push(Consent { computer: computer.into(), computer_name: computer_name.into(), from: ask.from.clone() });
    }

    /// Un accord repris dans les réglages de l'app.
    pub fn revoke(&mut self, computer: &str, from: Option<&Who>) {
        self.given.retain(|c| !Self::is(c, computer, from));
    }

    /// L'ordinateur est retiré de l'app.
    pub fn forget(&mut self, computer: &str) {
        self.given.retain(|c| c.computer != computer);
    }
}

impl Console {
    fn near_call(&self, path: &str, body: &Value, within: Duration) -> Result<Value, NearError> {
        let call = || match self.request("POST", path, within).send_json(body) {
            Err(ureq::Error::Status(401, r)) => Err(NearError::Other(self.failure(ureq::Error::Status(401, r)))),
            sent => match self.answer(sent).map_err(NearError::Other)? {
                Answer::Ok(r) => r.into_json::<Value>().map_err(|_| NearError::StationTooOld),
                Answer::Refused(r) => Err(NearError::from_reply(r.status, &r.body)),
            },
        };
        self.retry_on_refused_token(call)
    }

    /// Se présenter, et attendre du nouveau depuis `tag` (20 s au plus).
    pub fn near(&self, hello: &Hello, tag: &str, list: bool) -> Result<News, NearError> {
        let mut body = serde_json::to_value(hello).unwrap_or_default();
        (body["tag"], body["list"]) = (json!(tag), json!(list));
        let v = self.near_call("api/stream/near", &body, HOLD_WITHIN)?;
        serde_json::from_value(v).map_err(|e| NearError::Other(ConsoleError::Invalid(e.to_string())))
    }

    /// L'app se ferme ou passe à l'arrière-plan.
    pub fn near_leave(&self, device: &DeviceInfo) -> Result<(), NearError> {
        self.near_call("api/stream/near", &json!({ "device": device, "leaving": true }), Duration::from_secs(3)).map(|_| ())
    }

    /// Demander à `to` ([`Device::id`]) ; `None` : cet appareil lui-même
    /// (« Utiliser cet appareil comme écran »), accepté d'emblée.
    pub fn near_ask(&self, device: &DeviceInfo, to: Option<&str>, what: What, place: Place, window: Option<&str>) -> Result<Mine, NearError> {
        let mut body = json!({ "device": device, "what": what, "place": place });
        if let Some(to) = to {
            body["to"] = json!(to);
        }
        if let Some(window) = window {
            body["window"] = json!(window);
        }
        self.mine("api/stream/near/asks", &body)
    }

    fn mine(&self, path: &str, body: &Value) -> Result<Mine, NearError> {
        let v = self.near_call(path, body, CALL_WITHIN)?;
        serde_json::from_value(v).map_err(|e| NearError::Other(ConsoleError::Invalid(e.to_string())))
    }

    /// Répondre à une demande reçue. Acceptée par l'appareil qui reçoit, elle
    /// porte son jeton ([`Mine::ticket`]).
    pub fn near_answer(&self, device_id: &str, ask: &str, yes: bool) -> Result<Mine, NearError> {
        let path = format!("api/stream/near/asks/{}/{}", crate::console::path_segment(ask), if yes { "accept" } else { "refuse" });
        self.mine(&path, &json!({ "device_id": device_id }))
    }

    /// Échanger le jeton ([`Mine::ticket`]) contre l'image. L'écran se crée
    /// pendant l'appel.
    pub fn near_open(&self, device_id: &str, ticket: &str) -> Result<Opened, NearError> {
        let v = self.near_call("api/stream/near/open", &json!({ "device_id": device_id, "ticket": ticket }), OPEN_WITHIN)?;
        serde_json::from_value(v).map_err(|e| NearError::Other(ConsoleError::Invalid(e.to_string())))
    }

    /// Signe de vie de l'appareil qui reçoit : jeton de Kyber, ou la fin.
    pub(crate) fn near_beat(&self, device_id: &str, opened: &Opened, within: Duration) -> Result<NearBeat, NearError> {
        let v = self.near_call("api/stream/near/beat", &json!({ "device_id": device_id, "near": opened.near, "secret": opened.secret }), within)?;
        serde_json::from_value(v).map_err(|e| NearError::Other(ConsoleError::Invalid(e.to_string())))
    }

    /// Annuler sa demande, retirer l'écran, ou arrêter de recevoir.
    pub fn near_stop(&self, device_id: &str, ask: &str) -> Result<(), NearError> {
        let path = format!("api/stream/near/asks/{}/stop", crate::console::path_segment(ask));
        self.near_call(&path, &json!({ "device_id": device_id }), CALL_WITHIN).map(|_| ())
    }
}

/// Un ordinateur à qui se présenter.
#[derive(Clone)]
pub struct Computer {
    /// L'identifiant que l'app lui donne, rendu tel quel.
    pub id: String,
    pub console: Arc<Console>,
}

/// Ce que l'app apprend, sur un fil du cœur.
pub trait Listener: Send + Sync {
    /// Du nouveau de cet ordinateur ; `None` : il ne répond plus, ou ne connaît
    /// pas la fonction. Tout ce que l'app montrait de lui s'enlève.
    fn on_near(&self, computer: &str, news: Option<News>);
}

struct Shared {
    hello: Mutex<Hello>,
    list: AtomicBool,
    computers: Mutex<HashMap<String, Computer>>,
    /// Une attente d'un tour passé se tait et s'arrête.
    turn: AtomicU64,
    stopped: AtomicBool,
    nap: Mutex<()>,
    wake: Condvar,
    listener: Arc<dyn Listener>,
}

impl Shared {
    fn current(&self, turn: u64) -> bool {
        !self.stopped.load(Ordering::SeqCst) && self.turn.load(Ordering::SeqCst) == turn
    }

    /// Attend `how_long`, ou qu'un tour nouveau commence.
    fn rest(&self, turn: u64, how_long: Duration) {
        let guard = self.nap.lock().unwrap();
        let _ = self.wake.wait_timeout_while(guard, how_long, |_| self.current(turn));
    }

    fn follow(self: &Arc<Self>, computer: Computer, turn: u64) {
        let (mut tag, mut failures) = (String::new(), 0usize);
        let mut said = None;
        while self.current(turn) {
            let hello = self.hello.lock().unwrap().clone();
            let answer = computer.console.near(&hello, &tag, self.list.load(Ordering::SeqCst));
            if !self.current(turn) {
                return;
            }
            let (news, pause) = match answer {
                Ok(n) => {
                    // La même réponse deux fois de suite sans attendre : une
                    // Station en faute ne doit pas faire tourner l'app.
                    let pause = if n.tag == tag { Duration::from_millis(200) } else { Duration::ZERO };
                    (tag, failures) = (n.tag.clone(), 0);
                    (Some(n), pause)
                }
                Err(e) => {
                    let pause = match e {
                        NearError::StationTooOld => TOO_OLD_RETRY,
                        _ => Duration::from_secs(RETRY[failures.min(RETRY.len() - 1)]),
                    };
                    (tag, failures) = (String::new(), failures + 1);
                    (None, pause)
                }
            };
            if said.as_ref() != Some(&news) {
                self.listener.on_near(&computer.id, news.clone());
                said = Some(news);
            }
            if !pause.is_zero() {
                self.rest(turn, pause);
            }
        }
    }
}

/// Se présente à tous les ordinateurs de l'app et attend, tant qu'il existe.
/// À créer quand l'app est au premier plan, à lâcher quand elle n'y est plus.
pub struct Watch(Arc<Shared>);

impl Watch {
    pub fn start(computers: Vec<Computer>, hello: Hello, listener: Arc<dyn Listener>) -> Self {
        let w = Watch(Arc::new(Shared {
            hello: Mutex::new(hello),
            list: AtomicBool::new(false),
            computers: Mutex::new(computers.into_iter().map(|c| (c.id.clone(), c)).collect()),
            turn: AtomicU64::new(0),
            stopped: AtomicBool::new(false),
            nap: Mutex::new(()),
            wake: Condvar::new(),
            listener,
        }));
        w.again();
        w
    }

    /// Un nouveau tour : chaque ordinateur répond tout de suite, et l'attente
    /// d'avant s'arrête d'elle-même (la Station ne garde que la dernière).
    fn again(&self) {
        let turn = {
            let _nap = self.0.nap.lock().unwrap();
            self.0.turn.fetch_add(1, Ordering::SeqCst) + 1
        };
        self.0.wake.notify_all();
        for c in self.0.computers.lock().unwrap().values().cloned() {
            let shared = self.0.clone();
            let spawned = std::thread::Builder::new().name("kybernow-near".into()).spawn(move || shared.follow(c, turn));
            if let Err(e) = spawned {
                log::warn!("appareils proches : fil refusé ({e})");
            }
        }
    }

    /// L'appareil a changé : son écran, son nom, une session ouverte ou finie.
    pub fn present(&self, hello: Hello) {
        let same = std::mem::replace(&mut *self.0.hello.lock().unwrap(), hello.clone()) == hello;
        if !same {
            self.again();
        }
    }

    /// La personne regarde la liste des appareils, ou ne la regarde plus.
    pub fn look(&self, on: bool) {
        if self.0.list.swap(on, Ordering::SeqCst) != on {
            self.again();
        }
    }

    /// Les ordinateurs de l'app ont changé.
    pub fn computers(&self, computers: Vec<Computer>) {
        *self.0.computers.lock().unwrap() = computers.into_iter().map(|c| (c.id.clone(), c)).collect();
        self.again();
    }
}

impl Drop for Watch {
    /// L'app n'est plus au premier plan : chaque ordinateur l'apprend tout de
    /// suite, sans attendre leur réponse ici.
    fn drop(&mut self) {
        {
            let _nap = self.0.nap.lock().unwrap();
            self.0.stopped.store(true, Ordering::SeqCst);
        }
        self.0.wake.notify_all();
        let device = self.0.hello.lock().unwrap().device.0.clone();
        for c in self.0.computers.lock().unwrap().values().cloned() {
            let device = device.clone();
            let _ = std::thread::Builder::new().name("kybernow-near-end".into()).spawn(move || c.console.near_leave(&device));
        }
    }
}

/// Un appel d'un pont, en JSON (Apple, Android) : `{"call": …}`.
///
/// | `call` | Champs | `value` |
/// |---|---|---|
/// | `ask` (console) | `device`, `what`, `place`, `to`, `window` | [`Mine`] |
/// | `answer` (console) | `device_id`, `ask`, `yes` | [`Mine`] |
/// | `stop` (console) | `device_id`, `ask` | nul |
/// | `open` (console) | `device_id`, `ticket` | [`Opened`], à donner à la session (`near`) |
/// | `covers` | `consents`, `computer`, `ask` | vrai : accepter sans montrer |
/// | `give` | `consents`, `computer`, `computer_name`, `ask` | les accords à garder |
/// | `revoke` | `consents`, `computer`, `from` | les accords à garder |
/// | `forget` | `consents`, `computer` | les accords à garder |
/// | `words` | `ask`, `computer` | la question, ce qui va se passer, qui demande ([`Asked::words`]) |
/// | `end` | `end`, `device` | la phrase, ou nul |
/// | `word` | `key` | un texte du cœur (`nobody` : aucun appareil prêt) |
///
/// `consents` : le texte gardé par l'app, vide la première fois. Réponse :
/// `{"code": 0, "value"}`, ou `{"code": 1, "error", "kind"}`
/// ([`NearError::kind`]). Les appels à la console bloquent.
pub fn call_json(console: Option<&Console>, call: &str) -> String {
    let v: Value = serde_json::from_str(call).unwrap_or_default();
    match answer_call(console, &v) {
        Ok(value) => json!({ "code": 0, "value": value }).to_string(),
        Err(e) => json!({ "code": 1, "error": e.text(i18n::current()), "kind": e.kind() }).to_string(),
    }
}

fn answer_call(console: Option<&Console>, v: &Value) -> Result<Value, NearError> {
    let bad = |what: &str| NearError::Refused { code: "invalid".into(), message: format!("appareils proches : {what}") };
    let word = |k: &'static str| v.get(k).and_then(Value::as_str);
    let field = |k: &'static str| word(k).ok_or_else(|| bad(k));
    let console = || console.ok_or_else(|| bad("console"));
    fn read<T: serde::de::DeserializeOwned>(v: &Value, k: &str) -> Option<T> {
        v.get(k).and_then(|x| serde_json::from_value(x.clone()).ok())
    }
    let ask = || read::<Asked>(v, "ask").ok_or_else(|| bad("ask"));
    let mut consents = Consents::from_json(word("consents").unwrap_or_default());
    let value = |x: Mine| serde_json::to_value(x).unwrap_or_default();
    Ok(match word("call").unwrap_or_default() {
        "ask" => {
            let device: DeviceInfo = read(v, "device").ok_or_else(|| bad("device"))?;
            let what = read(v, "what").ok_or_else(|| bad("what"))?;
            value(console()?.near_ask(&device, word("to"), what, read(v, "place").unwrap_or_default(), word("window"))?)
        }
        "answer" => value(console()?.near_answer(field("device_id")?, field("ask")?, v["yes"].as_bool().unwrap_or(false))?),
        "stop" => {
            console()?.near_stop(field("device_id")?, field("ask")?)?;
            Value::Null
        }
        "open" => serde_json::to_value(console()?.near_open(field("device_id")?, field("ticket")?)?).unwrap_or_default(),
        "covers" => json!(consents.covers(field("computer")?, &ask()?)),
        "give" => {
            consents.give(field("computer")?, word("computer_name").unwrap_or_default(), &ask()?);
            json!(consents.to_json())
        }
        "revoke" => {
            consents.revoke(field("computer")?, read::<Who>(v, "from").as_ref());
            json!(consents.to_json())
        }
        "forget" => {
            consents.forget(field("computer")?);
            json!(consents.to_json())
        }
        "words" => json!(ask()?.words(i18n::current(), field("computer")?)),
        "word" => json!(tr(i18n::current(), &format!("near.{}", field("key")?), &[])),
        "end" => json!(read::<End>(v, "end").and_then(|e| e.text(i18n::current(), word("device").unwrap_or_default()))),
        other => return Err(bad(other)),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::mpsc;

    use super::*;

    fn asked(from: Option<&str>) -> Asked {
        let from = from.map(|id| Who { id: id.into(), name: format!("Nom de {id}") });
        Asked { id: "d1".into(), what: What::Screen, place: Place::Right, from, expires_in: 60 }
    }

    #[test]
    fn un_accord_vaut_pour_un_ordinateur_et_pour_qui_demande() {
        let mut c = Consents::default();
        assert!(!c.covers("sha256:aa", &asked(None)), "la première demande se montre");
        c.give("sha256:aa", "PC du salon", &asked(None));
        assert!(c.covers("sha256:aa", &asked(None)));
        assert!(!c.covers("sha256:bb", &asked(None)), "un autre ordinateur, ou réinstallé");
        assert!(!c.covers("sha256:aa", &asked(Some("mac"))), "un autre appareil");
        c.give("sha256:aa", "PC du salon", &asked(Some("mac")));
        let mut renamed = asked(Some("mac"));
        renamed.from.as_mut().unwrap().name = "Autre nom".into();
        assert!(c.covers("sha256:aa", &renamed));
        assert_eq!(Consents::from_json(&c.to_json()), c);
        c.revoke("sha256:aa", None);
        assert!(!c.covers("sha256:aa", &asked(None)) && c.covers("sha256:aa", &renamed));
        c.forget("sha256:aa");
        assert!(c.list().is_empty());
    }

    #[test]
    fn jamais_d_accord_sans_empreinte_et_nombre_borne() {
        let mut c = Consents::default();
        c.give("", "PC", &asked(None));
        assert!(c.list().is_empty() && !c.covers("", &asked(None)));
        for i in 0..MAX_CONSENTS + 3 {
            c.give(&format!("sha256:{i}"), "PC", &asked(None));
            c.give(&format!("sha256:{i}"), "PC", &asked(None));
        }
        assert_eq!(c.list().len(), MAX_CONSENTS);
        assert!(!c.covers("sha256:0", &asked(None)) && c.covers(&format!("sha256:{}", MAX_CONSENTS + 2), &asked(None)));
        assert_eq!(Consents::from_json("abîmé"), Consents::default());
    }

    #[test]
    fn une_station_plus_recente_se_lit_quand_meme() {
        let n: News = serde_json::from_str(
            r#"{"tag":"a","ask":{"id":"1","what":"hologramme"},"asked":[{"id":"2","what":"screen","to":"x","state":"open"},
                {"id":"3","what":"screen","to":"x","state":"ended","end":"tombée"},{"id":"4","what":"hologramme","to":"x","state":"open"}],
                "devices":[{"id":"x","name":"iPad","can":["screen","hologramme"]}],"plus":1}"#,
        )
        .unwrap();
        assert_eq!(n.ask, None, "une demande inconnue ne se montre pas");
        assert_eq!(n.asked.iter().map(|a| (a.state, a.end)).collect::<Vec<_>>(), [(Stage::Open, None), (Stage::Ended, Some(End::Failed))]);
        assert_eq!(n.devices.unwrap()[0].can, [What::Screen]);
        let info: NearInfo = serde_json::from_str(r#"{"can":["session","x"]}"#).unwrap();
        assert!(info.can(What::Bring) && info.can(What::Session) && !info.can(What::Screen));
    }

    #[test]
    fn refus_et_station_d_avant() {
        let too_old = |status, body: Value| matches!(NearError::from_reply(status, &body), NearError::StationTooOld);
        assert!(too_old(404, Value::Null) && too_old(405, Value::Null));
        assert!(too_old(403, json!({ "code": "relay_forbidden", "error": "x" })));
        let e = NearError::from_reply(404, &json!({ "code": "not_there", "error": "Fermé." }));
        assert_eq!((e.kind(), e.text(Lang::Fr).as_str()), ("not_there", "Fermé."));
    }

    #[test]
    fn les_fins_se_disent_dans_les_deux_langues() {
        for end in [End::Refused, End::Expired, End::Gone, End::Left, End::Stopped, End::Failed] {
            for lang in [Lang::Fr, Lang::En] {
                assert!(end.text(lang, "iPad").is_some_and(|t| t.contains("iPad") || end == End::Stopped), "{end:?} {lang:?}");
            }
        }
        assert_eq!(End::Cancelled.text(Lang::Fr, "iPad"), None);
    }

    struct Seen(Mutex<mpsc::Sender<(String, Option<News>)>>);
    impl Listener for Seen {
        fn on_near(&self, computer: &str, news: Option<News>) {
            let _ = self.0.lock().unwrap().send((computer.into(), news));
        }
    }

    fn hello() -> Hello {
        let device = DeviceInfo { id: "ipad".into(), name: "iPad".into(), kind: "tablet".into(), os: "iPadOS".into(), app: "essai".into() };
        Hello { device: DeviceInfoEq(device), screen: Some(Size { width: 2752, height: 2064, refresh: 120, hdr: false }), can: vec![What::Screen] }
    }

    /// Le fil se présente, dit ce qui est nouveau une seule fois, et prévient
    /// l'ordinateur en partant.
    #[test]
    fn l_attente_dit_ce_qui_est_nouveau_puis_s_en_va() {
        let answers = vec![
            (200, r#"{"tag":"a","asked":[]}"#),
            (200, r#"{"tag":"b","ask":{"id":"1","what":"screen","place":"left","from":{"id":"mac","name":"Mac"},"expires_in":60}}"#),
            (500, r#"{}"#),
        ];
        let (port, seen) = crate::console::tests::fake_admin_replies(answers.into_iter().map(|(s, b)| (s, b.as_bytes().to_vec())).collect());
        let (tx, rx) = mpsc::channel();
        let console = Console::new("127.0.0.1", port, "u", "p", None);
        let watch = Watch::start(vec![Computer { id: "pc".into(), console: Arc::new(console) }], hello(), Arc::new(Seen(Mutex::new(tx))));
        let next = || rx.recv_timeout(Duration::from_secs(10)).expect("du nouveau");
        assert_eq!(next().1.unwrap().ask, None);
        let ask = next().1.unwrap().ask.unwrap();
        assert_eq!((ask.place, ask.from.unwrap().name.as_str()), (Place::Left, "Mac"));
        assert_eq!(next().1, None, "il ne répond plus : tout s'enlève");
        drop(watch);
        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "plus un mot après la fin");
        assert!(seen.lock().unwrap().iter().all(|(line, _)| line.starts_with("POST /api/stream/near ")));
    }

    #[test]
    fn les_ponts_en_json() {
        let call = |c: Value| serde_json::from_str::<Value>(&call_json(None, &c.to_string())).unwrap();
        let ask = serde_json::to_value(asked(Some("mac"))).unwrap();
        let kept = call(json!({ "call": "give", "consents": "", "computer": "sha256:aa", "computer_name": "PC", "ask": ask }))["value"].clone();
        let covers = |kept: &Value| call(json!({ "call": "covers", "consents": kept, "computer": "sha256:aa", "ask": ask }))["value"].clone();
        assert_eq!(covers(&kept), true);
        let kept = call(json!({ "call": "revoke", "consents": kept, "computer": "sha256:aa", "from": { "id": "mac", "name": "" } }))["value"].clone();
        assert_eq!(covers(&kept), false);
        assert!(call(json!({ "call": "end", "end": "refused", "device": "iPad" }))["value"].as_str().unwrap().contains("iPad"));
        assert!(call(json!({ "call": "end", "end": "cancelled", "device": "iPad" }))["value"].is_null());
        assert_eq!(call(json!({ "call": "open", "device_id": "a", "ticket": "b" }))["kind"], "invalid", "sans console");
    }

    #[test]
    fn la_demande_dit_le_bon_cote_et_qui_demande() {
        let mut a = asked(Some("mac"));
        let [title, text, from] = a.words(Lang::Fr, "Atelier");
        assert!(title.starts_with("Atelier") && text.contains("droite") && from.contains("Nom de mac"));
        (a.place, a.from) = (Place::Left, None);
        let [_, text, from] = a.words(Lang::En, "Atelier");
        assert!(text.contains("left") && !from.contains('{'), "{from}");
        for what in [What::Session, What::Bring, What::Window] {
            a.what = what;
            assert!(a.words(Lang::Fr, "Atelier").iter().all(|w| !w.is_empty() && !w.contains('{')));
        }
    }

    #[test]
    fn le_secret_ne_va_pas_au_journal() {
        let o: Opened = serde_json::from_value(opened()).unwrap();
        let shown = format!("{o:?}");
        assert!(!shown.contains("SECRET") && !shown.contains("jwt") && o.place == Place::Left, "{shown}");
    }

    pub(crate) fn opened() -> Value {
        json!({ "near": "n1", "secret": "SECRET", "what": "screen", "place": "left", "computer": "Mac",
                "kyber": { "port": 24812, "fingerprint": "sha256:kk", "token": "jwt", "expires": 120 },
                "display": { "id": 9, "width": 2752, "height": 2064, "refresh": 120 }, "beat": 5 })
    }
}
