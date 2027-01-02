//! Les appareils proches (docs/ecran-en-plus.md, « Trouver un appareil, lui
//! demander ») : la base commune de l'écran en plus et de l'envoi d'une session
//! ou d'une fenêtre.
//!
//! Tant que l'app est ouverte, [`Watch`] se présente à chacun de ses
//! ordinateurs et attend. Rien n'est ouvert ni annoncé sur le réseau : la
//! Station est le point de rendez-vous, sur place comme par le relais.
//!
//! La Station garde les accords et les vérifie. L'app montre la demande
//! ([`Asked`]), ou l'accepte sans la montrer quand la Station et elle ont toutes
//! deux gardé un « Toujours accepter » ([`Consents::covers`]).
//!
//! Chaque appel est signé avec la clé de l'appareil ([`crate::signed`]).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::console::{Answer, Console, ConsoleError, DeviceInfo};
use crate::i18n::{self, Lang, tr};
use crate::share::{ShareDisplay, ShareKyber};

/// Ce que l'app signe pour ces appels, et pour eux seuls.
const CONTEXT: &str = "kn-proche/1";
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
    /// Voir l'image de la session depuis l'accueil.
    Live,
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
    /// Ce qui marche aussi pendant une session ouverte sur cet ordinateur.
    #[serde(default, deserialize_with = "known")]
    pub during: Vec<What>,
}

impl NearInfo {
    pub fn can(&self, what: What) -> bool {
        self.can.contains(&if what == What::Bring { What::Session } else { what })
    }

    /// « Ajouter un écran » depuis une session.
    pub fn during(&self, what: What) -> bool {
        self.during.contains(&if what == What::Bring { What::Session } else { what })
    }
}

/// Les mots d'une version plus récente sont laissés de côté.
fn known<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<What>, D::Error> {
    Ok(Vec::<Value>::deserialize(d)?.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect())
}

fn known_list<'de, D: serde::Deserializer<'de>, T: serde::de::DeserializeOwned>(d: D) -> Result<Vec<T>, D::Error> {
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
    /// Le code de l'appareil, quand son nom ne suffit pas à le reconnaître.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// À qui il est, quand son compte n'est pas celui de cet appareil.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
}

impl Who {
    /// « iPad », « iPad (KQ7M-4XPA) », « iPad (Max, KQ7M-4XPA) ».
    pub fn label(&self) -> String {
        let more: Vec<&str> = [&self.person, &self.code].into_iter().flatten().map(String::as_str).collect();
        if more.is_empty() { self.name.clone() } else { format!("{} ({})", self.name, more.join(", ")) }
    }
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
    /// Un autre appareil veut devenir un écran pendant la session de celui-ci.
    #[serde(default)]
    pub adds: bool,
    /// La Station garde déjà cet accord.
    #[serde(default)]
    pub known: bool,
    /// Secondes avant qu'elle expire.
    #[serde(default)]
    pub expires_in: u64,
    /// Ce qui s'arrêtera si la session passe ([`Asked::stops_text`]).
    #[serde(default, deserialize_with = "known_list", skip_serializing_if = "Vec::is_empty")]
    pub stops: Vec<Stops>,
}

/// Ce qui ne suit pas la session chez quelqu'un d'autre (docs/envoyer.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stops {
    Share,
    Recording,
}

/// Le format de l'image en cours : de quoi savoir, avant d'ouvrir, si cet
/// appareil la lit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Image {
    #[serde(default)]
    pub codec: String,
    #[serde(default)]
    pub yuv444: bool,
    #[serde(default)]
    pub hdr: bool,
}

impl Image {
    /// Le format à demander pour partager l'encodage de l'hôte ; `None` : cet
    /// appareil ne le lit pas. Sans HDR, l'image d'une session en HDR arrive
    /// ramenée en SDR, le temps du passage.
    pub fn read_by(&self, caps: crate::profile::Capabilities) -> Option<(crate::profile::Codec, bool)> {
        use crate::profile::Codec;
        let codec = Codec::parse(&self.codec)?;
        let reads = match codec {
            Codec::H264 => true,
            Codec::Hevc => caps.hevc && (!self.yuv444 || caps.hevc444),
            Codec::Av1 => caps.av1 && !self.yuv444,
            Codec::PyroWave => caps.pyrowave,
        };
        reads.then_some((codec, self.yuv444))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Waiting,
    Accepted,
    Open,
    /// La session est chez le nouveau ; les derniers fils se coupent.
    Passed,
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
    /// Une session a commencé et a pris les écrans.
    Session,
    /// Le nouveau ne lit pas l'image en cours : il propose autre chose.
    Format,
    /// La session est passée.
    Done,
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
            End::Session => "near.session",
            End::Failed => "near.failed",
            End::Cancelled | End::Format | End::Done => return None,
        };
        // « Reprendre ici » refusé : la Station ne dit pas qui.
        let someone = tr(lang, "near.someone", &[]);
        Some(tr(lang, key, &[("device", if device.is_empty() { &someone } else { device })]))
    }
}

/// Une demande faite par cet appareil.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mine {
    pub id: String,
    pub what: What,
    /// Vide, comme son nom : « Reprendre ici », tant que l'autre n'a pas dit oui.
    #[serde(default)]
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
    /// À côté du jeton d'un passage : le format de l'image en cours.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<Image>,
}

impl Mine {
    /// L'image de la session se lit-elle ici ? Sinon, rien ne s'ouvre : l'app
    /// le dit à la Station ([`Console::near_unreadable`]) et à la personne
    /// (`near.take_format`). Inconnue, elle se regarde.
    pub fn readable(&self, caps: crate::profile::Capabilities) -> bool {
        self.image.as_ref().is_none_or(|i| i.read_by(caps).is_some())
    }

    /// Ce que lit celui qui a demandé, une fois finie ; rien s'il n'y a rien à dire.
    pub fn end_text(&self, lang: Lang, computer: &str) -> Option<String> {
        let device = &self.to_name;
        let words = [("device", device.as_str()), ("computer", computer), ("from", device.as_str())];
        match (self.what, self.end?) {
            (What::Session, End::Failed) => Some(tr(lang, "near.take_failed", &words)),
            (What::Bring, End::Failed) => Some(tr(lang, "near.take_failed_here", &words)),
            (What::Bring, End::Session) => Some(tr(lang, "near.session_gone", &[])),
            // Sa propre session a fini : sa fin ordinaire l'a dit.
            (What::Session, End::Session) => None,
            (_, end) => end.text(lang, device),
        }
    }
}

impl Asked {
    /// Ce qui s'arrêtera, à montrer sous la question ; une phrase par chose.
    pub fn stops_text(&self, lang: Lang) -> Vec<String> {
        let key = |s: &Stops| match s {
            Stops::Share => "near.stops_share",
            Stops::Recording => "near.stops_recording",
        };
        self.stops.iter().map(|s| tr(lang, key(s), &[])).collect()
    }

    /// Ce que lit la personne : la question, ce qui va se passer, qui demande.
    pub fn words(&self, lang: Lang, computer: &str) -> [String; 3] {
        let from = self.from.as_ref().map(Who::label).unwrap_or_default();
        let say = |key: &str| tr(lang, key, &[("computer", computer), ("from", &from), ("device", &from)]);
        let (title, text) = match self.what {
            What::Screen if self.adds => ("near.adds_title", "near.adds_text"),
            What::Screen if self.place == Place::Left => ("near.ask_screen", "near.ask_screen_left"),
            What::Screen => ("near.ask_screen", "near.ask_screen_right"),
            What::Session => ("near.ask_session", "near.ask_session_text"),
            What::Bring => ("near.ask_bring", "near.ask_bring_text"),
            What::Live => ("near.ask_live", "near.ask_live_text"),
            What::Window => ("near.ask_window", "near.ask_window_text"),
        };
        [say(title), say(text), say(if self.from.is_some() { "near.ask_from" } else { "near.ask_here" })]
    }

    /// Ce que l'accord permettrait : les mots de la Station.
    pub fn usage(&self) -> &'static str {
        match self.what {
            What::Screen if self.adds => "adds",
            What::Screen => "display",
            What::Session => "receive",
            What::Bring => "give",
            What::Live => "live",
            What::Window => "window",
        }
    }
}

/// Une réponse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    Once,
    Always,
    No,
    /// Ne plus demander.
    Never,
}

/// Qui regarde la session de cet appareil, ou s'apprête à la prendre.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Watched {
    pub id: String,
    pub what: What,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub code: Option<String>,
}

/// Un accord que garde la Station, vu de cet appareil.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Agreement {
    pub id: String,
    #[serde(rename = "use")]
    pub use_: String,
    /// Donné par cet appareil ; sinon, donné à lui.
    #[serde(default)]
    pub given: bool,
    /// « Ne plus demander ».
    #[serde(default)]
    pub never: bool,
    #[serde(default)]
    pub since: u64,
    /// `None` : la personne devant l'ordinateur.
    #[serde(default)]
    pub other: Option<Who>,
}

/// Un appareil prêt à recevoir.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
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

/// La session en cours sur l'ordinateur, vue d'un autre appareil : « En
/// session sur Mac », « Reprendre ici » ([`What::Bring`]).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct InSession {
    /// Absent : cet appareil n'a pas le droit de savoir lequel, seulement de
    /// demander ([`InSession::can_ask`]).
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub kind: String,
    /// L'accord de la reprendre existe déjà.
    #[serde(default)]
    pub gives: bool,
    /// Celui d'en voir l'image aussi ([`What::Live`]).
    #[serde(default)]
    pub live: bool,
    /// Cet appareil peut demander à la voir.
    #[serde(default)]
    pub sees: bool,
    #[serde(default)]
    pub can_ask: bool,
}

/// La session de cet appareil est passée à un autre.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moved {
    /// La demande par laquelle elle est partie.
    pub near: String,
    pub to: Who,
}

pub(crate) fn lenient_moved<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Moved>, D::Error> {
    Ok(serde_json::from_value(Value::deserialize(d)?).ok())
}

fn lenient_session<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<InSession>, D::Error> {
    Ok(serde_json::from_value(Value::deserialize(d)?).ok())
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct News {
    #[serde(default)]
    pub tag: String,
    #[serde(default, deserialize_with = "known_ask")]
    pub ask: Option<Asked>,
    #[serde(default, deserialize_with = "known_list")]
    pub asked: Vec<Mine>,
    /// Les demandes dont cet appareil reçoit l'image en ce moment.
    #[serde(default)]
    pub receiving: Vec<String>,
    #[serde(default, deserialize_with = "known_list")]
    pub watched: Vec<Watched>,
    /// Celles qui vont finir : une session commence, l'écran se retire.
    #[serde(default)]
    pub leaving: Vec<String>,
    /// L'écran en plus de l'ordinateur en ce moment, de qui qu'il vienne.
    #[serde(default)]
    pub extra: Option<Extra>,
    /// Seulement quand la liste est regardée ([`Watch::look`]).
    #[serde(default)]
    pub devices: Option<Vec<Device>>,
    /// Un autre appareil est en session sur cet ordinateur ; absent : personne,
    /// ou rien à lui demander.
    #[serde(default, deserialize_with = "lenient_session")]
    pub session: Option<InSession>,
    /// La session de cet appareil est partie ailleurs, jusqu'à ce qu'il en
    /// ouvre une autre. En session, le cœur s'en sert seul
    /// ([`crate::session::Platform::on_moved`]).
    #[serde(default, deserialize_with = "lenient_moved")]
    pub moved: Option<Moved>,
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
    /// Un passage : secondes pour afficher l'image et prendre la suite.
    #[serde(default)]
    pub take_within: Option<u64>,
    /// Un passage : le format de l'image en cours.
    #[serde(default)]
    pub image: Option<Image>,
    /// Un passage : l'appareil que la session quitte.
    #[serde(default)]
    pub from: String,
}

impl Opened {
    /// La session vient à cet appareil ([`crate::session::SessionParams::passage`]).
    pub fn moves(&self) -> bool {
        matches!(self.what, What::Session | What::Bring)
    }

    /// L'image de la session d'un autre, sans rien pouvoir y faire.
    pub(crate) fn looks(&self) -> bool {
        self.moves() || self.what == What::Live
    }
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
    /// Suspendu : une session s'ouvre sur l'ordinateur, peut-être celle de la
    /// même personne. Ni image ni commandes ; l'écran reste, on attend.
    #[serde(default)]
    pub wait: bool,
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
    /// Pour quoi ([`Asked::usage`]).
    #[serde(default, rename = "use")]
    pub use_: String,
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

    fn is(c: &Consent, computer: &str, from: Option<&Who>, use_: &str) -> bool {
        c.computer == computer && c.use_ == use_ && c.from.as_ref().map(|f| &f.id) == from.map(|f| &f.id)
    }

    /// Cette demande s'accepte sans être montrée : la Station **et** cet
    /// appareil ont gardé l'accord. Jamais sans empreinte connue.
    pub fn covers(&self, computer: &str, ask: &Asked) -> bool {
        ask.known && !computer.is_empty() && self.given.iter().any(|c| Self::is(c, computer, ask.from.as_ref(), ask.usage()))
    }

    /// « Toujours accepter ». La plus ancienne s'en va au-delà de 64.
    pub fn give(&mut self, computer: &str, computer_name: &str, ask: &Asked) {
        if computer.is_empty() {
            return;
        }
        self.revoke(computer, ask.from.as_ref(), ask.usage());
        if self.given.len() >= MAX_CONSENTS {
            self.given.remove(0);
        }
        self.given.push(Consent { computer: computer.into(), computer_name: computer_name.into(), from: ask.from.clone(), use_: ask.usage().into() });
    }

    /// Un accord repris dans les réglages de l'app.
    pub fn revoke(&mut self, computer: &str, from: Option<&Who>, use_: &str) {
        self.given.retain(|c| !Self::is(c, computer, from, use_));
    }

    /// L'ordinateur est retiré de l'app.
    pub fn forget(&mut self, computer: &str) {
        self.given.retain(|c| c.computer != computer);
    }
}

/// La session ouverte par cette app sur chaque ordinateur, d'après son
/// empreinte : ce que la Station lui a donné pour dire que c'est la sienne.
static SESSIONS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
static WATCHES: Mutex<Vec<Weak<Shared>>> = Mutex::new(Vec::new());

/// Une session s'ouvre : l'attente repart, pour que la Station sache aussitôt
/// que cet appareil peut répondre pour elle.
pub(crate) fn session_opened(fingerprint: &str, secret: &str) {
    {
        let mut all = SESSIONS.lock().unwrap();
        all.retain(|(f, _)| f != fingerprint);
        all.push((fingerprint.into(), secret.into()));
    }
    let watches: Vec<Arc<Shared>> = WATCHES.lock().unwrap().iter().filter_map(Weak::upgrade).collect();
    for w in watches {
        w.again();
    }
}

/// Une session en cours, prévenue quand une attente apprend que la sienne est
/// partie ailleurs : elle le demande aussitôt à la Station, qui tranche.
pub(crate) type Ear = dyn Fn() + Send + Sync;
static EARS: Mutex<Vec<(String, Weak<Ear>)>> = Mutex::new(Vec::new());

pub(crate) fn listen(fingerprint: &str, ear: &Arc<Ear>) {
    let mut all = EARS.lock().unwrap();
    all.retain(|(_, e)| e.strong_count() > 0);
    all.push((fingerprint.into(), Arc::downgrade(ear)));
}

fn tell(fingerprint: Option<String>) {
    let Some(f) = fingerprint else { return };
    let ears: Vec<Arc<Ear>> = EARS.lock().unwrap().iter().filter(|(k, _)| *k == f).filter_map(|(_, e)| e.upgrade()).collect();
    for ear in ears {
        ear();
    }
}

fn session_on(fingerprint: Option<String>) -> Option<String> {
    let fingerprint = fingerprint?;
    SESSIONS.lock().unwrap().iter().find(|(f, _)| *f == fingerprint).map(|(_, s)| s.clone())
}

impl Console {
    fn near_call(&self, method: &str, path: &str, body: Option<&Value>, within: Duration) -> Result<Value, NearError> {
        match self.signed_call(CONTEXT, method, path, body, within) {
            Ok(Answer::Ok(r)) => r.into_json::<Value>().map_err(|_| NearError::StationTooOld),
            Ok(Answer::Refused(r)) => Err(NearError::from_reply(r.status, &r.body)),
            // Le défi lui-même est inconnu : une Station d'avant.
            Err(ConsoleError::Http { status: 404 | 405, .. }) => Err(NearError::StationTooOld),
            Err(e) => Err(NearError::Other(e)),
        }
    }

    fn near_read<T: serde::de::DeserializeOwned>(&self, method: &str, path: &str, body: Option<&Value>, within: Duration) -> Result<T, NearError> {
        let v = self.near_call(method, path, body, within)?;
        serde_json::from_value(v).map_err(|e| NearError::Other(ConsoleError::Invalid(e.to_string())))
    }

    /// Se présenter, et attendre du nouveau depuis `tag` (20 s au plus).
    pub fn near(&self, hello: &Hello, tag: &str, list: bool) -> Result<News, NearError> {
        self.near_as(hello, tag, list, false)
    }

    /// `eye` : en session, l'app montre qui la regarde ([`Watch::shows_watchers`]).
    fn near_as(&self, hello: &Hello, tag: &str, list: bool, eye: bool) -> Result<News, NearError> {
        let mut body = serde_json::to_value(hello).unwrap_or_default();
        (body["tag"], body["list"], body["eye"]) = (json!(tag), json!(list), json!(eye));
        if let Some(secret) = session_on(self.fingerprint_seen()) {
            body["session"] = secret.into();
        }
        self.near_read("POST", "api/stream/near", Some(&body), HOLD_WITHIN)
    }

    /// L'app se ferme ou passe à l'arrière-plan.
    pub fn near_leave(&self, device: &DeviceInfo) -> Result<(), NearError> {
        self.near_call("POST", "api/stream/near", Some(&json!({ "device": device, "leaving": true })), Duration::from_secs(3)).map(|_| ())
    }

    /// Demander à `to` ([`Device::id`]) ; `None` : cet appareil lui-même
    /// (« Utiliser cet appareil comme écran »).
    pub fn near_ask(&self, to: Option<&str>, what: What, place: Place, window: Option<&str>) -> Result<Mine, NearError> {
        let mut body = json!({ "what": what, "place": place });
        if let Some(to) = to {
            body["to"] = json!(to);
        }
        if let Some(window) = window {
            body["window"] = json!(window);
        }
        self.near_read("POST", "api/stream/near/asks", Some(&body), CALL_WITHIN)
    }

    /// Répondre à une demande reçue. Acceptée par l'appareil qui reçoit, elle
    /// porte son jeton ([`Mine::ticket`]).
    pub fn near_answer(&self, ask: &str, reply: Reply) -> Result<Mine, NearError> {
        let yes = matches!(reply, Reply::Once | Reply::Always);
        let path = format!("api/stream/near/asks/{}/{}", crate::console::path_segment(ask), if yes { "accept" } else { "refuse" });
        self.near_read("POST", &path, Some(&json!({ "keep": reply == Reply::Always, "never": reply == Reply::Never })), CALL_WITHIN)
    }

    /// Échanger le jeton ([`Mine::ticket`]) contre l'image. L'écran se crée
    /// pendant l'appel.
    pub fn near_open(&self, ticket: &str) -> Result<Opened, NearError> {
        self.near_read("POST", "api/stream/near/open", Some(&json!({ "ticket": ticket })), OPEN_WITHIN)
    }

    /// Signe de vie de l'appareil qui reçoit : jeton de Kyber, ou la fin.
    pub(crate) fn near_beat(&self, opened: &Opened, within: Duration) -> Result<NearBeat, NearError> {
        self.near_read("POST", "api/stream/near/beat", Some(&json!({ "near": opened.near, "secret": opened.secret })), within)
    }

    /// Annuler sa demande, retirer l'écran, arrêter de recevoir, ou ne plus vouloir d'un accord en cours.
    pub fn near_stop(&self, ask: &str) -> Result<(), NearError> {
        let path = format!("api/stream/near/asks/{}/stop", crate::console::path_segment(ask));
        self.near_call("POST", &path, Some(&json!({})), CALL_WITHIN).map(|_| ())
    }

    /// Arrêter un passage que cet appareil ne saurait pas lire : l'autre
    /// appareil n'en lit rien, celui-ci propose « Reprendre la main ».
    pub fn near_unreadable(&self, ask: &str) -> Result<(), NearError> {
        let path = format!("api/stream/near/asks/{}/stop", crate::console::path_segment(ask));
        self.near_call("POST", &path, Some(&json!({ "why": "format" })), CALL_WITHIN).map(|_| ())
    }

    /// Prendre la suite : la session est à cet appareil. Une réponse perdue se
    /// redemande : la Station rend la même.
    pub(crate) fn near_take(&self, opened: &Opened, session: &crate::console::PrepareRequest, within: Duration) -> Result<crate::console::Prepared, NearError> {
        let body = json!({ "near": opened.near, "secret": opened.secret, "session": session });
        crate::console::taken(self.near_call("POST", "api/stream/near/take", Some(&body), within)?).map_err(NearError::Other)
    }

    /// Les accords que la Station garde, où est cet appareil.
    pub fn near_consents(&self) -> Result<Vec<Agreement>, NearError> {
        #[derive(Deserialize)]
        struct Kept {
            #[serde(default, deserialize_with = "known_list")]
            consents: Vec<Agreement>,
        }
        self.near_read::<Kept>("GET", "api/stream/near/consents", None, CALL_WITHIN).map(|k| k.consents)
    }

    /// Retirer un accord ([`Agreement::id`]) : ce qu'il permettait s'arrête.
    pub fn near_revoke(&self, id: &str) -> Result<(), NearError> {
        let path = format!("api/stream/near/consents/{}", crate::console::path_segment(id));
        self.near_call("DELETE", &path, None, CALL_WITHIN).map(|_| ())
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
    eye: AtomicBool,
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

    /// Un nouveau tour : chaque ordinateur répond tout de suite, et l'attente
    /// d'avant s'arrête d'elle-même (la Station ne garde que la dernière).
    fn again(self: &Arc<Self>) {
        let turn = {
            let _nap = self.nap.lock().unwrap();
            self.turn.fetch_add(1, Ordering::SeqCst) + 1
        };
        self.wake.notify_all();
        for c in self.computers.lock().unwrap().values().cloned() {
            let shared = self.clone();
            let spawned = std::thread::Builder::new().name("kybernow-near".into()).spawn(move || shared.follow(c, turn));
            if let Err(e) = spawned {
                log::warn!("appareils proches : fil refusé ({e})");
            }
        }
    }

    fn follow(self: &Arc<Self>, computer: Computer, turn: u64) {
        let (mut tag, mut failures) = (String::new(), 0usize);
        let (mut said, mut left) = (None, None);
        while self.current(turn) {
            let hello = self.hello.lock().unwrap().clone();
            let answer = computer.console.near_as(&hello, &tag, self.list.load(Ordering::SeqCst), self.eye.load(Ordering::SeqCst));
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
            if let Some(moved) = news.as_ref().and_then(|n| n.moved.as_ref())
                && left.as_ref() != Some(moved)
            {
                left = Some(moved.clone());
                tell(computer.console.fingerprint_seen());
            }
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
            eye: AtomicBool::new(false),
            computers: Mutex::new(computers.into_iter().map(|c| (c.id.clone(), c)).collect()),
            turn: AtomicU64::new(0),
            stopped: AtomicBool::new(false),
            nap: Mutex::new(()),
            wake: Condvar::new(),
            listener,
        }));
        let mut all = WATCHES.lock().unwrap();
        all.retain(|w| w.strong_count() > 0);
        all.push(Arc::downgrade(&w.0));
        drop(all);
        w.0.again();
        w
    }

    /// L'appareil a changé : son écran, son nom, une session ouverte ou finie.
    pub fn present(&self, hello: Hello) {
        let same = std::mem::replace(&mut *self.0.hello.lock().unwrap(), hello.clone()) == hello;
        if !same {
            self.0.again();
        }
    }

    /// L'app montre, dans la barre de sa session, un œil et le nom de qui la
    /// regarde ([`News::watched`]), avec « Arrêter ». Sans cela, la Station ne
    /// laisse personne la regarder.
    pub fn shows_watchers(&self) {
        if !self.0.eye.swap(true, Ordering::SeqCst) {
            self.0.again();
        }
    }

    /// La personne regarde la liste des appareils, ou ne la regarde plus.
    pub fn look(&self, on: bool) {
        if self.0.list.swap(on, Ordering::SeqCst) != on {
            self.0.again();
        }
    }

    /// Les ordinateurs de l'app ont changé.
    pub fn computers(&self, computers: Vec<Computer>) {
        *self.0.computers.lock().unwrap() = computers.into_iter().map(|c| (c.id.clone(), c)).collect();
        self.0.again();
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
/// | `ask` (console) | `what`, `place`, `to`, `window` | [`Mine`] |
/// | `answer` (console) | `ask`, `reply` ([`Reply`]) | [`Mine`] |
/// | `stop` (console) | `ask` | nul |
/// | `open` (console) | `ticket` | [`Opened`], à donner à la session (`near`) |
/// | `agreements` (console) | | les accords de la Station ([`Agreement`]) |
/// | `drop` (console) | `agreement` | nul |
/// | `covers` | `consents`, `computer`, `ask` | vrai : accepter sans montrer |
/// | `give` | `consents`, `computer`, `computer_name`, `ask` | les accords à garder |
/// | `revoke` | `consents`, `computer`, `from`, `use` | les accords à garder |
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
    fn value(x: impl Serialize) -> Value {
        serde_json::to_value(x).unwrap_or_default()
    }
    let ask = || read::<Asked>(v, "ask").ok_or_else(|| bad("ask"));
    let mut consents = Consents::from_json(word("consents").unwrap_or_default());
    Ok(match word("call").unwrap_or_default() {
        "ask" => {
            let what = read(v, "what").ok_or_else(|| bad("what"))?;
            value(console()?.near_ask(word("to"), what, read(v, "place").unwrap_or_default(), word("window"))?)
        }
        "answer" => value(console()?.near_answer(field("ask")?, read(v, "reply").ok_or_else(|| bad("reply"))?)?),
        "stop" => {
            console()?.near_stop(field("ask")?)?;
            Value::Null
        }
        "open" => value(console()?.near_open(field("ticket")?)?),
        "agreements" => value(console()?.near_consents()?),
        "drop" => {
            console()?.near_revoke(field("agreement")?)?;
            Value::Null
        }
        "covers" => json!(consents.covers(field("computer")?, &ask()?)),
        "give" => {
            consents.give(field("computer")?, word("computer_name").unwrap_or_default(), &ask()?);
            json!(consents.to_json())
        }
        "revoke" => {
            consents.revoke(field("computer")?, read::<Who>(v, "from").as_ref(), field("use")?);
            json!(consents.to_json())
        }
        "forget" => {
            consents.forget(field("computer")?);
            json!(consents.to_json())
        }
        "words" => json!(ask()?.words(i18n::current(), field("computer")?)),
        "word" => json!(tr(i18n::current(), &format!("near.{}", field("key")?), &[])),
        "end" => match read::<Mine>(v, "mine") {
            Some(m) => json!(m.end_text(i18n::current(), word("computer").unwrap_or_default())),
            None => json!(read::<End>(v, "end").and_then(|e| e.text(i18n::current(), word("device").unwrap_or_default()))),
        },
        "reads" => json!(read::<Mine>(v, "mine").zip(read(v, "capabilities")).is_none_or(|(m, caps)| m.readable(caps))),
        "stops" => json!(ask()?.stops_text(i18n::current())),
        "unreadable" => {
            console()?.near_unreadable(field("ask")?)?;
            Value::Null
        }
        other => return Err(bad(other)),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn un_appareil_se_nomme_avec_ce_qu_il_faut() {
        let label = |code: Option<&str>, person: Option<&str>| Who { id: "1".into(), name: "iPad".into(), code: code.map(Into::into), person: person.map(Into::into) }.label();
        assert_eq!(label(None, None), "iPad");
        assert_eq!(label(Some("KQ7M-4XPA"), None), "iPad (KQ7M-4XPA)");
        assert_eq!(label(None, Some("Max")), "iPad (Max)");
        assert_eq!(label(Some("KQ7M-4XPA"), Some("Max")), "iPad (Max, KQ7M-4XPA)");
    }

    fn asked(from: Option<&str>) -> Asked {
        let from = from.map(|id| Who { id: id.into(), name: format!("Nom de {id}"), code: None, person: None });
        Asked { id: "d1".into(), what: What::Screen, place: Place::Right, from, adds: false, known: true, expires_in: 60, stops: vec![] }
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
        let (forgotten, during) = (Asked { known: false, ..asked(None) }, Asked { adds: true, ..asked(None) });
        assert!(!c.covers("sha256:aa", &forgotten), "la Station ne garde plus l'accord : on redemande");
        assert!(!c.covers("sha256:aa", &during), "un autre usage");
        c.revoke("sha256:aa", None, "display");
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
        for end in [End::Refused, End::Expired, End::Gone, End::Left, End::Stopped, End::Session, End::Failed] {
            for lang in [Lang::Fr, Lang::En] {
                assert!(end.text(lang, "iPad").is_some_and(|t| t.contains("iPad") || matches!(end, End::Stopped | End::Session)), "{end:?} {lang:?}");
            }
        }
        assert_eq!(End::Cancelled.text(Lang::Fr, "iPad"), None);
    }

    /// Une session ouverte relance toutes les attentes de l'app : ces essais-là passent un à la fois.
    static ALONE: Mutex<()> = Mutex::new(());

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

    /// Le fil se présente avec sa clé, dit ce qui est nouveau une seule fois, et
    /// prévient l'ordinateur en partant.
    #[test]
    fn l_attente_dit_ce_qui_est_nouveau_puis_s_en_va() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        kybernow_tunnel::device::set_local(&[3; 32], "essai");
        let answers = vec![
            (200, "", r#"{"challenge":"un"}"#),
            (200, "", r#"{"tag":"a","asked":[]}"#),
            (200, "", r#"{"tag":"b","ask":{"id":"1","what":"screen","place":"left","from":{"id":"mac","name":"Mac","code":"KQ7M-4XPA"},"adds":true,"expires_in":60}}"#),
            (500, "", r#"{}"#),
        ];
        let (port, seen, print) = crate::console::tests::fake_admin_pinned(answers);
        let (tx, rx) = mpsc::channel();
        let console = Console::new("127.0.0.1", port, "u", "p", Some(print));
        let watch = Watch::start(vec![Computer { id: "pc".into(), console: Arc::new(console) }], hello(), Arc::new(Seen(Mutex::new(tx))));
        let next = || rx.recv_timeout(Duration::from_secs(10)).expect("du nouveau");
        assert_eq!(next().1.unwrap().ask, None);
        let ask = next().1.unwrap().ask.unwrap();
        assert_eq!((ask.place, ask.usage(), ask.from.unwrap().label().as_str()), (Place::Left, "adds", "Mac (KQ7M-4XPA)"));
        assert_eq!(next().1, None, "il ne répond plus : tout s'enlève");
        drop(watch);
        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "plus un mot après la fin");
        let lines: Vec<String> = seen.lock().unwrap().iter().map(|(line, _)| line.clone()).collect();
        assert!(lines[0].starts_with("POST /api/device/challenge "), "{lines:?}");
        assert!(lines[1..].iter().all(|l| l.starts_with("POST /api/stream/near ")), "{lines:?}");
    }

    /// La session ouverte par cette app se dit à la Station qui l'a ouverte, et à elle seule.
    #[test]
    fn la_session_se_dit_a_son_ordinateur() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        session_opened("sha256:essai-session", "secret");
        assert_eq!(session_on(Some("sha256:essai-session".into())).as_deref(), Some("secret"));
        session_opened("sha256:essai-session", "suivant");
        assert_eq!(session_on(Some("sha256:essai-session".into())).as_deref(), Some("suivant"));
        assert_eq!((session_on(Some("sha256:autre".into())), session_on(None)), (None, None));
    }

    #[test]
    fn les_ponts_en_json() {
        let call = |c: Value| serde_json::from_str::<Value>(&call_json(None, &c.to_string())).unwrap();
        let ask = serde_json::to_value(asked(Some("mac"))).unwrap();
        let kept = call(json!({ "call": "give", "consents": "", "computer": "sha256:aa", "computer_name": "PC", "ask": ask }))["value"].clone();
        let covers = |kept: &Value| call(json!({ "call": "covers", "consents": kept, "computer": "sha256:aa", "ask": ask }))["value"].clone();
        assert_eq!(covers(&kept), true);
        let kept = call(json!({ "call": "revoke", "consents": kept, "computer": "sha256:aa", "from": { "id": "mac", "name": "" }, "use": "display" }))["value"].clone();
        assert_eq!(covers(&kept), false);
        assert!(call(json!({ "call": "end", "end": "refused", "device": "iPad" }))["value"].as_str().unwrap().contains("iPad"));
        assert!(call(json!({ "call": "end", "end": "cancelled", "device": "iPad" }))["value"].is_null());
        assert_eq!(call(json!({ "call": "open", "ticket": "b" }))["kind"], "invalid", "sans console");
    }

    #[test]
    fn la_demande_dit_le_bon_cote_et_qui_demande() {
        let mut a = asked(Some("mac"));
        let [title, text, from] = a.words(Lang::Fr, "Atelier");
        assert!(title.starts_with("Atelier") && text.contains("droite") && from.contains("Nom de mac"));
        a.from.as_mut().unwrap().code = Some("KQ7M-4XPA".into());
        a.adds = true;
        assert!(a.words(Lang::Fr, "Atelier")[0].contains("(KQ7M-4XPA)"), "deux appareils du même nom se distinguent");
        (a.place, a.from, a.adds) = (Place::Left, None, false);
        let [_, text, from] = a.words(Lang::En, "Atelier");
        assert!(text.contains("left") && !from.contains('{'), "{from}");
        for what in [What::Session, What::Bring, What::Live, What::Window] {
            a.what = what;
            assert!(a.words(Lang::Fr, "Atelier").iter().all(|w| !w.is_empty() && !w.contains('{') && !w.starts_with("near.")));
        }
    }

    #[test]
    fn ce_que_dit_la_fin_d_un_passage() {
        let mine = |what: What, end: &str| -> Mine { serde_json::from_value(json!({ "id": "a", "what": what, "to": "x", "to_name": "iPad", "state": "ended", "end": end })).unwrap() };
        let says = |what, end| mine(what, end).end_text(Lang::Fr, "Atelier");
        assert!(says(What::Session, "failed").unwrap().contains("iPad") && says(What::Bring, "failed").unwrap().contains("Atelier"));
        assert!(says(What::Bring, "session").is_some());
        for (what, end) in [(What::Session, "session"), (What::Session, "done"), (What::Bring, "format"), (What::Bring, "cancelled")] {
            assert_eq!(says(what, end), None, "{what:?} {end}");
        }
        assert!(says(What::Session, "refused").unwrap().contains("iPad"));
        // La Station ne dit pas qui a refusé : une phrase entière quand même.
        let unnamed: Mine = serde_json::from_value(json!({ "id": "a", "what": "bring", "to": "", "to_name": "", "state": "ended", "end": "refused" })).unwrap();
        assert_eq!(unnamed.end_text(Lang::Fr, "Atelier").unwrap(), "La demande a été refusée sur l’appareil en session.");
        // Une app d'avant lit « passed » comme une demande finie, pas comme une erreur.
        assert_eq!(serde_json::from_value::<Stage>(json!("passed")).unwrap(), Stage::Passed);
    }

    #[test]
    fn la_question_dit_ce_qui_s_arretera() {
        let asked: Asked = serde_json::from_value(json!({ "id": "a", "what": "bring", "stops": ["share", "autre", "recording"] })).unwrap();
        for lang in [Lang::Fr, Lang::En] {
            let text = asked.stops_text(lang);
            assert!(text.len() == 2 && text.iter().all(|t| !t.starts_with("near.")), "{text:?}");
        }
    }

    #[test]
    fn un_format_se_lit_ou_pas() {
        use crate::profile::{Capabilities, Codec};
        let image = |codec: &str, yuv444| Image { codec: codec.into(), yuv444, hdr: false };
        let caps = Capabilities { hevc: true, ..Default::default() };
        assert_eq!(image("hevc", false).read_by(caps), Some((Codec::Hevc, false)));
        // Ce qu'une app demande avant d'ouvrir.
        let reads = |codec: &str| answer_call(None, &json!({ "call": "reads", "mine": { "id": "a", "what": "bring", "state": "accepted", "ticket": "t", "image": { "codec": codec } }, "capabilities": { "hevc": true } })).unwrap();
        assert_eq!((reads("hevc"), reads("av1"), reads("vvc")), (json!(true), json!(false), json!(false)));
        assert_eq!(image("h264", false).read_by(Capabilities::default()), Some((Codec::H264, false)));
        for (codec, yuv444) in [("hevc", true), ("av1", false), ("pyrowave", false), ("inconnu", false)] {
            assert_eq!(image(codec, yuv444).read_by(caps), None, "{codec}");
        }
    }

    #[test]
    fn qui_est_en_session_et_ce_qui_est_parti() {
        let news: News = serde_json::from_value(json!({ "session": { "can_ask": true }, "moved": { "near": "a", "to": { "id": "x", "name": "iPad" } } })).unwrap();
        assert!(news.session.as_ref().is_some_and(|s| s.can_ask && s.id.is_none()) && news.moved.unwrap().to.name == "iPad");
        let news: News = serde_json::from_value(json!({ "session": null, "moved": "autre chose" })).unwrap();
        assert!(news.session.is_none() && news.moved.is_none());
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
