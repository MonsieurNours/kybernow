//! KyberNow Share, le partage en local (docs/kybernow-share.md) : un partage
//! ouvert, son code à six chiffres, l'écran montré et les invités (rôle,
//! prénom, appareil, dernier signe de vie).
//!
//! L'hôte reste la session d'aujourd'hui (`activity::Live`) : préparation,
//! écran virtuel, reprise de main. Un invité ne passe jamais par `prepare` ni
//! par la reprise de main : il rejoint avec le code (`join`), donne signe de
//! vie toutes les 5 s (`beat`) et part (`leave`). Ses droits sur Kyber
//! viennent d'un jeton court (120 s) qu'Admin signe à chaque signe de vie,
//! avec son rôle et son écran (correctif Kyber 0019).
//!
//! Deux origines : la session d'un appareil (l'hôte partage son écran
//! principal), ou le PC lui-même (l'icône près de l'horloge ou l'accueil
//! d'Admin, sans session, sur un écran physique choisi). Un seul partage à la
//! fois, quatre invités au plus.
//!
//! Hors de chez soi (docs/relais.md), un invité venu par le relais fait une
//! **demande** (`pending`) : il attend l'accord de l'hôte (`wait`), ne prend
//! pas de place tant qu'il n'est pas accepté (trois demandes au plus,
//! 120 s), et un appareil refusé ne redemande pas avant 10 minutes.
//!
//! Ce module ne parle ni à Kyber ni au réseau : il rend ce qu'il faut faire
//! (invités à couper, rôle à pousser), `share_api.rs` le fait.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::display::now_secs;

/// Invités au plus dans un partage.
pub const MAX_GUESTS: usize = 4;
/// Signe de vie d'un invité, en secondes (`beat` de la réponse à `join`).
pub const BEAT_SECONDS: u64 = 5;
/// Durée de vie du jeton de Kyber d'un invité, renouvelé à chaque signe de vie.
pub const TOKEN_LIFETIME: i64 = 120;
/// Sans signe de vie pendant ce temps, l'invité sort (même délai que l'hôte).
pub const GUEST_GRACE: Duration = crate::activity::HEARTBEAT_GRACE;
/// Essais de `join` par adresse et par minute, comme l'appairage.
const JOIN_TRIES_PER_MINUTE: usize = 10;
/// Un invité retiré ou un partage arrêté : la raison reste lisible ce temps-là
/// au signe de vie suivant de l'invité.
const ENDED_KEEP: Duration = Duration::from_secs(60);
/// Un changement de « Qualité de l'image » par invité au plus dans ce temps.
const QUALITY_EVERY: Duration = Duration::from_secs(1);
/// Prénom gardé, en caractères.
const MAX_NAME: usize = 40;
const MAX_DEVICE: usize = 80;
/// Apps connues ; une autre valeur devient `other`.
const APPS: &[&str] = &["mac", "windows", "linux", "ios", "tvos", "android", "webos", "web"];
/// Cookie d'un invité du navigateur (client web) : ouvre le relais vers Kyber
/// et `/api/share/*`, rien d'autre.
pub const GUEST_COOKIE: &str = "kybernow_guest";
/// Le même, posé par le relais (origine `https://<id>.share.kybernow.app`) :
/// préfixe `__Host-` (sécurisé, sans domaine, tout le site).
pub const GUEST_COOKIE_RELAY: &str = "__Host-kybernow_guest";
/// Demandes venues par le relais en attente de l'accord de l'hôte, au plus.
pub const MAX_PENDING: usize = 3;
/// Une demande sans réponse de l'hôte expire après ce temps.
pub const PENDING_TTL: Duration = Duration::from_secs(120);
/// Un appareil refusé ne redemande pas avant ce temps.
const REFUSED_FOR: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Voit et entend, n'envoie rien (aucun droit).
    Spectator,
    /// Les manettes : elles deviennent la manette suivante de Windows.
    Player,
    /// Le clavier et la souris, sans les manettes.
    Kbm,
    /// Les deux droits : manettes, clavier et souris.
    PlayerKbm,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Spectator => "spectator",
            Role::Player => "player",
            Role::Kbm => "kbm",
            Role::PlayerKbm => "player_kbm",
        }
    }

    /// Le rôle de ces deux droits, donnés ou repris l'un sans l'autre (essais).
    #[cfg(test)]
    pub fn from_rights(gamepads: bool, keyboard_mouse: bool) -> Role {
        match (gamepads, keyboard_mouse) {
            (false, false) => Role::Spectator,
            (true, false) => Role::Player,
            (false, true) => Role::Kbm,
            (true, true) => Role::PlayerKbm,
        }
    }

    /// Les manettes sont données.
    pub fn gamepads(self) -> bool {
        matches!(self, Role::Player | Role::PlayerKbm)
    }

    /// Le clavier et la souris sont donnés.
    pub fn keyboard_mouse(self) -> bool {
        matches!(self, Role::Kbm | Role::PlayerKbm)
    }

    /// Un droit au moins : l'invité « joue ».
    pub fn plays(self) -> bool {
        self != Role::Spectator
    }

    /// `next` donne un droit que `self` n'avait pas.
    pub fn gains_in(self, next: Role) -> bool {
        (next.gamepads() && !self.gamepads()) || (next.keyboard_mouse() && !self.keyboard_mouse())
    }
}

/// La « Qualité de l'image » demandée par un invité (docs/kybernow-share.md,
/// « L'image d'un invité »).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Quality {
    /// D'après l'écran de l'appareil et ce que son décodeur suit.
    #[default]
    #[serde(rename = "auto")]
    Auto,
    /// « Comme l'hôte ».
    #[serde(rename = "host")]
    Host,
    /// « 4K · 60 Hz ».
    #[serde(rename = "2160p60")]
    P2160,
    #[serde(rename = "1080p60")]
    P1080,
    #[serde(rename = "720p30")]
    P720,
}

impl Quality {
    pub fn as_str(self) -> &'static str {
        match self {
            Quality::Auto => "auto",
            Quality::Host => "host",
            Quality::P2160 => "2160p60",
            Quality::P1080 => "1080p60",
            Quality::P720 => "720p30",
        }
    }
}

/// Ce que Kyber reçoit dans le jeton (`kn_quality`) : « Auto » y est déjà
/// tranché par Admin (`share_api::resolve_auto`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Preset {
    #[default]
    #[serde(rename = "host")]
    Host,
    #[serde(rename = "2160p60")]
    P2160,
    #[serde(rename = "1080p60")]
    P1080,
    #[serde(rename = "720p30")]
    P720,
}

impl Preset {
    pub fn as_str(self) -> &'static str {
        match self {
            Preset::Host => "host",
            Preset::P2160 => "2160p60",
            Preset::P1080 => "1080p60",
            Preset::P720 => "720p30",
        }
    }
}

/// L'écran montré aux invités.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShareDisplay {
    /// Identifiant de Kyber (CRC-32 du nom GDI, comme txproto).
    pub id: u32,
    /// Rang dans la liste des écrans du PC (« Écran 1 »), 1 pour l'écran
    /// principal de l'hôte.
    pub index: u32,
    pub width: u32,
    pub height: u32,
    pub refresh: u32,
    /// Nom GDI (`\\.\DISPLAY1`), vide s'il est inconnu.
    #[serde(skip)]
    pub name: String,
}

/// D'où vient le partage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// La session d'un appareil : l'hôte.
    Host { device_id: String, user: String, name: String },
    /// Le PC lui-même (icône près de l'horloge, accueil d'Admin).
    Local,
}

impl Origin {
    pub fn kind(&self) -> &'static str {
        match self {
            Origin::Host { .. } => "host",
            Origin::Local => "local",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Guest {
    pub id: String,
    /// Jeton de l'invité (`x-kybernow-guest`), comparé à temps constant.
    secret: String,
    /// Cookie d'un invité du navigateur.
    cookie: Option<String>,
    pub name: String,
    pub device: String,
    pub app: String,
    pub role: Role,
    /// Monte à chaque changement de rôle (`kn_rev` du jeton de Kyber) : un
    /// vieux jeton encore valide ne rend jamais un droit retiré.
    pub rev: u64,
    pub since: u64,
    pub last_beat_secs: u64,
    last_beat: Instant,
    /// La qualité demandée, et le préréglage que Kyber reçoit pour elle.
    pub quality: Quality,
    pub preset: Preset,
    /// Monte à chaque changement de préréglage (`kn_qrev` du jeton de Kyber,
    /// `rev` de `POST /kybernow/quality`, correctif 0020) : une qualité
    /// retenue par Kyber (poussée, ou baissée pour retard) cède à un jeton
    /// plus récent, jamais à un vieux jeton encore valide.
    pub qrev: u64,
    /// Dernier changement de qualité demandé (un par seconde au plus).
    last_quality: Option<Instant>,
    /// Une demande venue par le relais, pas encore acceptée par l'hôte.
    pub pending: bool,
    /// Venu par le relais (`via` : `relay`), sinon par le réseau (`lan`).
    pub via_relay: bool,
    /// Heure de la demande (son expiration).
    requested: Instant,
    /// Ce qui est bloqué 10 minutes s'il est refusé : l'appareil, sinon l'adresse.
    refuse_key: String,
}

impl Guest {
    /// Le sujet des jetons de Kyber de cet invité.
    pub fn kyber_user(&self) -> String {
        kyber_user(&self.id)
    }

    pub fn secret(&self) -> &str {
        &self.secret
    }

    pub fn cookie(&self) -> Option<&str> {
        self.cookie.as_deref()
    }

    pub fn via(&self) -> &'static str {
        if self.via_relay { "relay" } else { "lan" }
    }
}

/// Le sujet des jetons de Kyber d'un invité.
pub fn kyber_user(guest_id: &str) -> String {
    format!("kn-guest-{guest_id}")
}

/// Pourquoi un invité est sorti, tel que son signe de vie suivant l'apprend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    /// L'hôte (ou le PC) a arrêté le partage.
    Stopped,
    /// L'hôte l'a retiré.
    Removed,
    /// L'hôte a refusé sa demande (par le relais).
    Refused,
    /// Sa demande est restée sans réponse (120 s).
    Expired,
    /// Parti faute d'activité (docs/sessions-inactives.md).
    Idle,
}

struct Ended {
    secret: String,
    end: End,
    role: Role,
    at: Instant,
}

/// Le partage ouvert, tel que les routes l'affichent.
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub code: String,
    pub origin: Origin,
    pub display: ShareDisplay,
    pub opened_at: u64,
    pub guests: Vec<Guest>,
    /// Ouvert pour regarder (droit « Regarder » d'un compte, docs/comptes.md) :
    /// le prénom de qui l'a fait ouvrir. Pas de code à montrer (il ne fait
    /// entrer personne) ; il se ferme quand son dernier invité part.
    pub watch: Option<String>,
    /// « Laisser les invités parler » (docs/micro.md) : leur micro arrive sur
    /// l'ordinateur. Coupé à chaque nouveau partage.
    pub guests_speak: bool,
}

struct Open {
    code: String,
    origin: Origin,
    display: ShareDisplay,
    opened_at: u64,
    guests: Vec<Guest>,
    watch: Option<String>,
    guests_speak: bool,
}

impl Open {
    fn snapshot(&self) -> Snapshot {
        Snapshot {
            code: self.code.clone(),
            origin: self.origin.clone(),
            display: self.display.clone(),
            opened_at: self.opened_at,
            guests: self.guests.clone(),
            watch: self.watch.clone(),
            guests_speak: self.guests_speak,
        }
    }

    fn seated(&self) -> usize {
        self.guests.iter().filter(|g| !g.pending).count()
    }
}

#[derive(Default)]
struct State {
    open: Option<Open>,
    /// Invités sortis sur décision de l'hôte, par identifiant.
    ended: HashMap<String, Ended>,
    /// Heures des derniers essais de `join`, par adresse.
    tries: HashMap<IpAddr, Vec<Instant>>,
    /// Appareils (ou adresses) refusés, et quand.
    refused: HashMap<String, Instant>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum OpenError {
    /// Un autre partage est ouvert (l'autre origine).
    Other,
}

#[derive(Debug, PartialEq, Eq)]
pub enum JoinError {
    /// Code ou prénom invalide.
    BadRequest,
    /// Aucun partage avec ce code.
    NoShare,
    /// Quatre invités déjà.
    Full,
    /// Trop d'essais depuis cette adresse : attendre ce nombre de secondes.
    TooMany(u64),
    /// Par le relais : trois demandes attendent déjà l'hôte.
    PendingFull,
    /// Par le relais : cet appareil a été refusé il y a moins de 10 minutes.
    Refused,
}

/// Accepter une demande.
#[derive(Debug, PartialEq, Eq)]
pub enum AcceptError {
    /// Pas une demande en cours (déjà acceptée, partie, expirée).
    Unknown,
    /// Quatre invités déjà.
    Full,
}

/// Où en est une demande (`POST /api/share/wait`).
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)] // rendue une fois par attente, jamais gardée
pub enum Wait {
    Pending,
    Admitted { guest: Guest, snapshot: Snapshot },
    Refused,
    Expired,
    /// Le partage est arrêté.
    NoShare,
    /// Inconnue (jamais venue, mauvais secret, ou sortie depuis plus d'une minute).
    Unknown,
}

/// Ce qu'un invité reçoit en rejoignant.
#[derive(Debug, Clone)]
pub struct Joined {
    pub guest: Guest,
    pub snapshot: Snapshot,
    /// Faux si le même appareil était déjà là (il revient après une coupure).
    pub new: bool,
}

/// Réponse au signe de vie d'un invité.
#[derive(Debug, Clone)]
pub enum Beat {
    Live { guest: Guest, display: ShareDisplay },
    Ended { end: End, role: Role },
    /// Une demande pas encore acceptée.
    Pending,
}

/// Ce que devient un invité qui part de lui-même (`leave`).
#[derive(Debug)]
pub enum Leave {
    /// Il était dans le partage : à couper de Kyber.
    Left(Guest),
    /// Il annule sa demande (jamais entré dans Kyber).
    Cancelled(Guest),
    /// Déjà sorti (retiré, partage arrêté) depuis moins d'une minute : sa
    /// raison est oubliée.
    Ended,
    /// Inconnu : jamais venu, parti, sorti sans nouvelles ou depuis plus
    /// d'une minute, ou mauvais secret.
    Unknown,
}

/// Un changement de rôle : l'invité tel qu'il est maintenant, et son rôle d'avant.
#[derive(Debug, Clone)]
pub struct RoleChange {
    pub guest: Guest,
    pub before: Role,
}

/// Changer l'écran d'un partage ouvert pour regarder (« Écran » de la barre).
#[derive(Debug, PartialEq, Eq)]
pub enum WatchDisplayError {
    /// Invité inconnu (ou mauvais secret).
    Unknown,
    /// L'écran de ce partage ne se change pas d'ici : ouvert par l'hôte, par
    /// le PC (« Partager un écran… »), ou depuis une session.
    Fixed,
}

#[derive(Default)]
pub struct Share {
    state: Mutex<State>,
    /// Réveille les attentes (`wait`) : demande acceptée, refusée, expirée,
    /// partage arrêté.
    changed: tokio::sync::Notify,
}

fn random_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    rand::rng().fill(&mut buf[..]);
    hex::encode(buf)
}

fn new_code() -> String {
    format!("{:06}", rand::rng().random_range(0..1_000_000u32))
}

/// Par le relais : ce qui prouve qu'une demande vient d'un invité déjà dans
/// le partage, et le laisse reprendre sa place sans l'accord de l'hôte : son
/// secret (`x-kybernow-guest`), le cookie de son navigateur
/// (`__Host-kybernow_guest`), ou le client du relais qui tient son
/// autorisation vers Kyber (la même app, le même tunnel). Le `device` seul,
/// choisi par l'appareil, ne prouve rien.
#[derive(Debug, Clone, Default)]
pub struct Proof {
    pub secret: Option<String>,
    pub cookie: Option<String>,
    /// L'invité dont ce client du relais tient l'autorisation.
    pub granted: Option<String>,
}

impl Proof {
    fn proves(&self, g: &Guest) -> bool {
        self.secret.as_deref().is_some_and(|s| same(s, &g.secret))
            || self.cookie.as_deref().zip(g.cookie.as_deref()).is_some_and(|(a, b)| same(a, b))
            || self.granted.as_deref() == Some(g.id.as_str())
    }
}

/// Comparaison à temps constant.
fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    !b.is_empty() && a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn clean(text: &str, max: usize) -> String {
    text.trim().chars().filter(|c| !c.is_control()).take(max).collect::<String>().trim().to_string()
}

impl Share {
    pub fn new() -> Self {
        Self::default()
    }

    /// Le partage ouvert, s'il y en a un.
    pub fn snapshot(&self) -> Option<Snapshot> {
        self.state.lock().unwrap().open.as_ref().map(Open::snapshot)
    }

    pub fn is_open(&self) -> bool {
        self.state.lock().unwrap().open.is_some()
    }

    /// Un partage lancé depuis le PC est ouvert : pas d'écran virtuel
    /// automatique, pas de changement de la sortie son.
    pub fn local_open(&self) -> bool {
        self.state.lock().unwrap().open.as_ref().is_some_and(|o| o.origin == Origin::Local)
    }

    /// Les invités du partage ouvert (pas les demandes en attente).
    pub fn guests(&self) -> Vec<Guest> {
        self.state.lock().unwrap().open.as_ref().map(|o| o.guests.iter().filter(|g| !g.pending).cloned().collect()).unwrap_or_default()
    }

    pub fn guest_count(&self) -> usize {
        self.state.lock().unwrap().open.as_ref().map_or(0, |o| o.guests.iter().filter(|g| !g.pending).count())
    }

    /// Une attente à prendre **avant** de relire l'état, pour ne manquer
    /// aucun changement (`Notified::enable`).
    pub fn changed(&self) -> tokio::sync::futures::Notified<'_> {
        self.changed.notified()
    }

    /// Ouvre un partage, ou rend celui de la même origine déjà ouvert (son
    /// écran est alors celui donné). Faux en second : déjà ouvert.
    pub fn open(&self, origin: Origin, display: ShareDisplay) -> Result<(Snapshot, bool), OpenError> {
        // Ce qui est rendu est lu sous le même verrou : un « Arrêter » qui
        // passerait entre les deux ne fait pas rendre un partage fermé.
        let mut s = self.state.lock().unwrap();
        match s.open.as_mut() {
            Some(o) if o.origin == origin => {
                // Des invités déjà là regardent l'écran du partage : il
                // ne change plus sous eux.
                if o.guests.is_empty() {
                    o.display = display;
                }
                // Un partage ouvert pour regarder devient un partage
                // ordinaire : son code se montre, il ne se ferme plus seul.
                o.watch = None;
                Ok((o.snapshot(), false))
            }
            Some(_) => Err(OpenError::Other),
            None => {
                let open = Open { code: new_code(), origin, display, opened_at: now_secs(), guests: Vec::new(), watch: None, guests_speak: false };
                let snapshot = open.snapshot();
                s.open = Some(open);
                Ok((snapshot, true))
            }
        }
    }

    /// L'écran de l'hôte a changé (son écran virtuel recréé sous un autre
    /// nom) : le partage le suit, les jetons suivants des invités le portent.
    /// Vrai s'il a changé.
    pub fn set_display(&self, display: ShareDisplay) -> bool {
        let mut s = self.state.lock().unwrap();
        match s.open.as_mut() {
            Some(o) if o.display.id != display.id => {
                o.display = display;
                true
            }
            Some(o) => {
                o.display = display;
                false
            }
            None => false,
        }
    }

    /// Arrête le partage : rend les invités à couper (leur signe de vie
    /// suivant apprend « arrêté ») et ce qu'était le partage.
    pub fn close(&self) -> Option<Snapshot> {
        // Les invités rendus (à couper de Kyber) sont exactement ceux que le
        // partage avait en se fermant : un invité qui rejoint en même temps
        // est l'un d'eux, ou trouve le partage fermé.
        let mut s = self.state.lock().unwrap();
        let open = s.open.take()?;
        let snapshot = open.snapshot();
        let now = Instant::now();
        for g in open.guests {
            s.ended.insert(g.id.clone(), Ended { secret: g.secret, end: End::Stopped, role: g.role, at: now });
        }
        drop(s);
        self.changed.notify_waiters();
        Some(snapshot)
    }

    /// Le code réservé chez le relais remplace celui du partage, s'il est
    /// toujours `old` (un « Nouveau code » ne s'est pas glissé entre-temps).
    pub fn replace_code(&self, old: &str, new: &str) -> bool {
        let mut s = self.state.lock().unwrap();
        match s.open.as_mut() {
            Some(o) if o.code == old => {
                o.code = new.to_string();
                true
            }
            _ => false,
        }
    }

    /// Nouveau code ; les invités déjà là restent.
    pub fn renew_code(&self) -> Option<Snapshot> {
        let mut s = self.state.lock().unwrap();
        let open = s.open.as_mut()?;
        let mut code = new_code();
        while code == open.code {
            code = new_code();
        }
        open.code = code;
        Some(open.snapshot())
    }

    /// Change le rôle d'un invité. `None` : invité inconnu.
    /// « Laisser les invités parler » : `None` sans partage ; sinon les
    /// invités assis, chacun à une révision de plus (Kyber n'applique un
    /// changement de droit que d'une révision plus récente), si le choix a
    /// changé, et rien sinon.
    pub fn set_guests_speak(&self, on: bool) -> Option<Vec<Guest>> {
        let mut s = self.state.lock().unwrap();
        let open = s.open.as_mut()?;
        if open.guests_speak == on {
            return Some(Vec::new());
        }
        open.guests_speak = on;
        Some(
            open.guests
                .iter_mut()
                .filter(|g| !g.pending)
                .map(|g| {
                    g.rev += 1;
                    g.clone()
                })
                .collect(),
        )
    }

    pub fn guests_speak(&self) -> bool {
        self.state.lock().unwrap().open.as_ref().is_some_and(|o| o.guests_speak)
    }

    pub fn set_role(&self, id: &str, role: Role) -> Option<RoleChange> {
        let mut s = self.state.lock().unwrap();
        let guest = s.open.as_mut()?.guests.iter_mut().find(|g| g.id == id && !g.pending)?;
        let before = guest.role;
        if before != role {
            guest.role = role;
            guest.rev += 1;
        }
        Some(RoleChange { guest: guest.clone(), before })
    }

    /// La qualité d'image d'un invité (à son arrivée, ou changée en cours).
    /// `None` : invité inconnu (ou mauvais secret, si `secret` est donné).
    /// Un changement de qualité demandé par l'invité : un par seconde au plus
    /// (chacun relance son image dans Kyber). `None` : invité inconnu ;
    /// `Some(Err(attente))` : trop tôt.
    pub fn quality_request(&self, id: &str, secret: &str) -> Option<Result<(), Duration>> {
        self.quality_request_at(id, secret, Instant::now())
    }

    fn quality_request_at(&self, id: &str, secret: &str, now: Instant) -> Option<Result<(), Duration>> {
        let mut s = self.state.lock().unwrap();
        let guest = s.open.as_mut()?.guests.iter_mut().find(|g| g.id == id && !g.pending && same(secret, &g.secret))?;
        if let Some(last) = guest.last_quality {
            let since = now.saturating_duration_since(last);
            if since < QUALITY_EVERY {
                return Some(Err(QUALITY_EVERY - since));
            }
        }
        guest.last_quality = Some(now);
        Some(Ok(()))
    }

    pub fn set_quality(&self, id: &str, secret: Option<&str>, quality: Quality, preset: Preset) -> Option<Guest> {
        let mut s = self.state.lock().unwrap();
        let guest = s.open.as_mut()?.guests.iter_mut().find(|g| g.id == id && secret.is_none_or(|sec| same(sec, &g.secret)))?;
        guest.quality = quality;
        if guest.preset != preset {
            guest.qrev += 1;
        }
        guest.preset = preset;
        Some(guest.clone())
    }

    /// Retire un invité (son signe de vie suivant apprend « retiré »).
    pub fn remove(&self, id: &str) -> Option<Guest> {
        self.remove_as(id, End::Removed)
    }

    /// L'invité part faute d'activité : lui seul, le partage continue.
    pub fn remove_idle(&self, id: &str) -> Option<Guest> {
        self.remove_as(id, End::Idle)
    }

    fn remove_as(&self, id: &str, why: End) -> Option<Guest> {
        let mut s = self.state.lock().unwrap();
        let open = s.open.as_mut()?;
        let index = open.guests.iter().position(|g| g.id == id)?;
        let guest = open.guests.remove(index);
        // Une demande retirée est une demande refusée (sans blocage de l'appareil).
        let end = if guest.pending { End::Refused } else { why };
        s.ended.insert(guest.id.clone(), Ended { secret: guest.secret.clone(), end, role: guest.role, at: Instant::now() });
        drop(s);
        self.changed.notify_waiters();
        Some(guest)
    }

    /// L'hôte accepte une demande venue par le relais : elle devient un
    /// invité (spectateur) si une place est libre.
    pub fn accept(&self, id: &str) -> Result<Guest, AcceptError> {
        let mut s = self.state.lock().unwrap();
        let open = s.open.as_mut().ok_or(AcceptError::Unknown)?;
        if !open.guests.iter().any(|g| g.id == id && g.pending) {
            return Err(AcceptError::Unknown);
        }
        if open.guests.iter().filter(|g| !g.pending).count() >= MAX_GUESTS {
            return Err(AcceptError::Full);
        }
        let now = Instant::now();
        let guest = open.guests.iter_mut().find(|g| g.id == id).ok_or(AcceptError::Unknown)?;
        guest.pending = false;
        guest.since = now_secs();
        guest.last_beat = now;
        guest.last_beat_secs = now_secs();
        let guest = guest.clone();
        drop(s);
        self.changed.notify_waiters();
        Ok(guest)
    }

    /// L'hôte refuse une demande : l'appareil (ou, sans identifiant,
    /// l'adresse) ne redemande pas avant 10 minutes.
    pub fn refuse(&self, id: &str) -> Option<Guest> {
        let mut s = self.state.lock().unwrap();
        let open = s.open.as_mut()?;
        let index = open.guests.iter().position(|g| g.id == id && g.pending)?;
        let guest = open.guests.remove(index);
        let now = Instant::now();
        s.refused.insert(guest.refuse_key.clone(), now);
        s.ended.insert(guest.id.clone(), Ended { secret: guest.secret.clone(), end: End::Refused, role: guest.role, at: now });
        drop(s);
        self.changed.notify_waiters();
        Some(guest)
    }

    /// Où en est la demande `id` (avec son secret).
    pub fn wait(&self, id: &str, secret: &str) -> Wait {
        let mut s = self.state.lock().unwrap();
        let now = Instant::now();
        s.ended.retain(|_, e| now.duration_since(e.at) < ENDED_KEEP);
        if let Some(open) = s.open.as_mut()
            && let Some(g) = open.guests.iter_mut().find(|g| g.id == id && same(secret, &g.secret))
        {
            if g.pending {
                return Wait::Pending;
            }
            // L'invité accepté qui attend sa réponse compte comme un signe de vie.
            g.last_beat = now;
            g.last_beat_secs = now_secs();
            let guest = g.clone();
            return Wait::Admitted { guest, snapshot: open.snapshot() };
        }
        match s.ended.get(id).filter(|e| same(secret, &e.secret)).map(|e| e.end) {
            Some(End::Refused | End::Removed) => Wait::Refused,
            Some(End::Expired) => Wait::Expired,
            Some(End::Stopped) => Wait::NoShare,
            None if s.open.is_none() => Wait::NoShare,
            Some(End::Idle) | None => Wait::Unknown,
        }
    }

    /// Un essai de `join` depuis `peer` : compté (comme l'appairage) avant
    /// toute vérification du code.
    fn count_try(s: &mut State, peer: IpAddr, now: Instant) -> Result<(), JoinError> {
        s.tries.retain(|_, times| {
            times.retain(|t| now.duration_since(*t) < Duration::from_secs(60));
            !times.is_empty()
        });
        let times = s.tries.entry(crate::relay::ip_key(peer)).or_default();
        if times.len() >= JOIN_TRIES_PER_MINUTE {
            let oldest = times.iter().min().copied().unwrap_or(now);
            let wait = Duration::from_secs(60).saturating_sub(now.duration_since(oldest)).as_secs().max(1);
            return Err(JoinError::TooMany(wait));
        }
        times.push(now);
        Ok(())
    }

    /// Un invité rejoint avec le code, sur le réseau, sans rien prouver d'une
    /// place qu'il aurait déjà ([`Self::join_from`]).
    #[cfg(test)]
    pub fn join(&self, code: &str, name: &str, device: &str, app: &str, peer: IpAddr, browser: bool) -> Result<Joined, JoinError> {
        self.join_from(code, name, device, app, peer, browser, false, &Proof::default())
    }

    /// Un invité rejoint avec le code, sur le réseau ou par le relais
    /// (`relay`). Un invité déjà là qui le prouve ([`Proof`]) reprend sa place
    /// (même identifiant, même rôle, nouveau secret). Sinon il arrive comme un
    /// autre : en spectateur sur le réseau ; par le relais, c'est une demande
    /// (`Joined::guest.pending`) que l'hôte accepte ou refuse.
    #[allow(clippy::too_many_arguments)]
    pub fn join_from(&self, code: &str, name: &str, device: &str, app: &str, peer: IpAddr, browser: bool, relay: bool, proof: &Proof) -> Result<Joined, JoinError> {
        let now = Instant::now();
        let mut s = self.state.lock().unwrap();
        Self::count_try(&mut s, peer, now)?;
        s.refused.retain(|_, at| now.duration_since(*at) < REFUSED_FOR);
        let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
        let name = clean(name, MAX_NAME);
        if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) || name.is_empty() {
            return Err(JoinError::BadRequest);
        }
        let device = clean(device, MAX_DEVICE);
        let app = if APPS.contains(&app) { app.to_string() } else { "other".to_string() };
        let refuse_key = if device.is_empty() { format!("ip:{}", peer.to_canonical()) } else { format!("device:{device}") };
        let refused = relay && s.refused.contains_key(&refuse_key);
        let open = match s.open.as_mut() {
            // Un partage ouvert pour regarder n'a pas de code à montrer : le
            // sien ne fait entrer personne.
            Some(o) if o.watch.is_none() && same(&code, &o.code) => o,
            _ => return Err(JoinError::NoShare),
        };
        let secret = random_hex(32);
        let cookie = browser.then(|| random_hex(32));
        // Il reprend sa place s'il prouve être cet invité ; l'identifiant de
        // l'appareil seul n'en dit rien.
        let existing = (!device.is_empty())
            .then(|| open.guests.iter_mut().find(|g| g.device == device && proof.proves(g)))
            .flatten();
        let (guest, new) = match existing {
            Some(g) => {
                g.secret = secret;
                g.cookie = cookie;
                g.name = name;
                g.app = app;
                g.last_beat = now;
                g.last_beat_secs = now_secs();
                if g.pending {
                    g.requested = now;
                } else {
                    // Revenu sur le réseau, il ne passe plus par le relais (et inversement).
                    g.via_relay = relay;
                }
                (g.clone(), false)
            }
            None if relay => {
                if refused {
                    return Err(JoinError::Refused);
                }
                if open.guests.iter().filter(|g| g.pending).count() >= MAX_PENDING {
                    return Err(JoinError::PendingFull);
                }
                let g = Guest {
                    id: random_hex(8),
                    secret,
                    cookie,
                    name,
                    device,
                    app,
                    role: Role::Spectator,
                    rev: 1,
                    since: now_secs(),
                    last_beat_secs: now_secs(),
                    last_beat: now,
                    quality: Quality::Auto,
                    preset: Preset::Host,
                    last_quality: None,
                    qrev: 0,
                    pending: true,
                    via_relay: true,
                    requested: now,
                    refuse_key,
                };
                open.guests.push(g.clone());
                (g, true)
            }
            None => {
                if open.guests.iter().filter(|g| !g.pending).count() >= MAX_GUESTS {
                    return Err(JoinError::Full);
                }
                let g = Guest {
                    id: random_hex(8),
                    secret,
                    cookie,
                    name,
                    device,
                    app,
                    role: Role::Spectator,
                    rev: 1,
                    since: now_secs(),
                    last_beat_secs: now_secs(),
                    last_beat: now,
                    quality: Quality::Auto,
                    preset: Preset::Host,
                    last_quality: None,
                    qrev: 0,
                    pending: false,
                    via_relay: false,
                    requested: now,
                    refuse_key: String::new(),
                };
                open.guests.push(g.clone());
                (g, true)
            }
        };
        // Lu sous le verrou : le partage ne se ferme pas sous l'invité.
        Ok(Joined { guest, snapshot: open.snapshot(), new })
    }

    /// Un compte KyberNow qui a le droit Partage (docs/comptes.md, « Partage
    /// avec un compte ») : il entre sans code ni accord de l'hôte, sur le
    /// réseau ou par le relais (`relay`). `device` vient du jeton vérifié : le
    /// même appareil reprend sa place. L'hôte le voit et peut le retirer
    /// comme tout invité.
    pub fn join_trusted(&self, name: &str, device: &str, app: &str, browser: bool, relay: bool) -> Result<Joined, JoinError> {
        let (name, device, app) = trusted_fields(name, device, app)?;
        let mut s = self.state.lock().unwrap();
        let Some(open) = s.open.as_mut() else { return Err(JoinError::NoShare) };
        let (guest, new) = seat_trusted(open, name, device, app, browser, relay)?;
        Ok(Joined { guest, snapshot: open.snapshot(), new })
    }

    /// Regarder (droit « Regarder » d'un compte, docs/comptes.md) : rejoint
    /// le partage ouvert comme [`Self::join_trusted`] ; sans partage, en ouvre
    /// un pour lui (`origin`, `display`), sans code à montrer, qui se ferme
    /// quand son dernier invité part ([`Self::close_empty_watch`]). Vrai en
    /// second : ce partage vient d'être ouvert.
    #[allow(clippy::too_many_arguments)]
    pub fn open_watch(&self, origin: Origin, display: ShareDisplay, name: &str, device: &str, app: &str, browser: bool, relay: bool) -> Result<(Joined, bool), JoinError> {
        let (name, device, app) = trusted_fields(name, device, app)?;
        let mut s = self.state.lock().unwrap();
        let fresh = s.open.is_none();
        if fresh {
            s.open = Some(Open { code: new_code(), origin, display, opened_at: now_secs(), guests: Vec::new(), watch: Some(name.clone()), guests_speak: false });
        }
        let open = s.open.as_mut().expect("partage ouvert");
        let (guest, new) = seat_trusted(open, name, device, app, browser, relay)?;
        Ok((Joined { guest, snapshot: open.snapshot(), new }, fresh))
    }

    /// Un partage ouvert pour regarder dont le dernier invité est parti : il
    /// se ferme (rendu comme [`Self::close`], sans invité à couper).
    pub fn close_empty_watch(&self) -> Option<Snapshot> {
        let mut s = self.state.lock().unwrap();
        if !s.open.as_ref().is_some_and(|o| o.watch.is_some() && o.seated() == 0) {
            return None;
        }
        let open = s.open.take()?;
        let now = Instant::now();
        for g in &open.guests {
            s.ended.insert(g.id.clone(), Ended { secret: g.secret.clone(), end: End::Stopped, role: g.role, at: now });
        }
        drop(s);
        self.changed.notify_waiters();
        Some(open.snapshot())
    }

    /// « Écran » de la barre de qui regarde : l'écran du partage ouvert pour
    /// regarder depuis le PC change (pour tous ses invités : leur signe de
    /// vie suivant porte le nouvel écran et son jeton). Rend l'invité et
    /// l'écran (inchangé s'il est déjà celui-là).
    pub fn set_watch_display(&self, id: &str, secret: &str, display: ShareDisplay) -> Result<(Guest, ShareDisplay), WatchDisplayError> {
        let mut s = self.state.lock().unwrap();
        let open = s.open.as_mut().ok_or(WatchDisplayError::Unknown)?;
        let guest = open.guests.iter().find(|g| g.id == id && !g.pending && same(secret, &g.secret)).cloned().ok_or(WatchDisplayError::Unknown)?;
        if open.watch.is_none() || open.origin != Origin::Local {
            return Err(WatchDisplayError::Fixed);
        }
        if open.display.id != display.id {
            open.display = display;
        }
        Ok((guest, open.display.clone()))
    }

    /// Signe de vie d'un invité. `None` : inconnu (jamais venu, parti, ou
    /// sorti depuis longtemps).
    /// Un invité accepté, avec son secret.
    pub fn knows(&self, id: &str, secret: &str) -> bool {
        let s = self.state.lock().unwrap();
        s.open.as_ref().is_some_and(|o| o.guests.iter().any(|g| g.id == id && !g.pending && same(secret, &g.secret)))
    }

    pub fn beat(&self, id: &str, secret: &str) -> Option<Beat> {
        let mut s = self.state.lock().unwrap();
        let now = Instant::now();
        s.ended.retain(|_, e| now.duration_since(e.at) < ENDED_KEEP);
        if let Some(open) = s.open.as_mut() {
            let display = open.display.clone();
            if let Some(g) = open.guests.iter_mut().find(|g| g.id == id && same(secret, &g.secret)) {
                if g.pending {
                    return Some(Beat::Pending);
                }
                g.last_beat = now;
                g.last_beat_secs = now_secs();
                return Some(Beat::Live { guest: g.clone(), display });
            }
        }
        let ended = s.ended.get(id).filter(|e| same(secret, &e.secret))?;
        Some(Beat::Ended { end: ended.end, role: ended.role })
    }

    /// L'invité part de lui-même.
    pub fn leave(&self, id: &str, secret: &str) -> Leave {
        let mut s = self.state.lock().unwrap();
        let now = Instant::now();
        s.ended.retain(|_, e| now.duration_since(e.at) < ENDED_KEEP);
        if s.ended.get(id).is_some_and(|e| same(secret, &e.secret)) {
            s.ended.remove(id);
            return Leave::Ended;
        }
        let Some(open) = s.open.as_mut() else { return Leave::Unknown };
        match open.guests.iter().position(|g| g.id == id && same(secret, &g.secret)) {
            Some(index) => {
                let guest = open.guests.remove(index);
                drop(s);
                self.changed.notify_waiters();
                if guest.pending { Leave::Cancelled(guest) } else { Leave::Left(guest) }
            }
            None => Leave::Unknown,
        }
    }

    /// Les invités sans signe de vie depuis `GUEST_GRACE` : sortis, rendus
    /// pour être coupés de Kyber.
    pub fn expire(&self) -> Vec<Guest> {
        self.expire_at(Instant::now())
    }

    fn expire_at(&self, now: Instant) -> Vec<Guest> {
        let mut s = self.state.lock().unwrap();
        s.ended.retain(|_, e| now.duration_since(e.at) < ENDED_KEEP);
        let Some(open) = s.open.as_mut() else { return Vec::new() };
        // Une demande attend l'hôte 120 s ; un invité donne signe de vie.
        let (gone, kept): (Vec<Guest>, Vec<Guest>) = open.guests.drain(..).partition(|g| {
            if g.pending { now.saturating_duration_since(g.requested) > PENDING_TTL } else { now.saturating_duration_since(g.last_beat) > GUEST_GRACE }
        });
        open.guests = kept;
        let (expired, gone): (Vec<Guest>, Vec<Guest>) = gone.into_iter().partition(|g| g.pending);
        for g in &expired {
            s.ended.insert(g.id.clone(), Ended { secret: g.secret.clone(), end: End::Expired, role: g.role, at: now });
        }
        drop(s);
        if !expired.is_empty() {
            self.changed.notify_waiters();
        }
        gone
    }

    /// Le cookie d'un invité du navigateur encore dans le partage.
    pub fn cookie_valid(&self, cookie: &str) -> bool {
        let s = self.state.lock().unwrap();
        s.open.as_ref().is_some_and(|o| o.guests.iter().any(|g| !g.pending && g.cookie.as_deref().is_some_and(|c| same(cookie, c))))
    }

    /// Le partage est-il celui de cet appareil hôte ?
    /// L'hôte devient cet appareil : ses invités et leurs demandes restent.
    pub fn given(&self, from: &str, to: Origin) -> bool {
        let mut s = self.state.lock().unwrap();
        match s.open.as_mut().filter(|o| matches!(&o.origin, Origin::Host { device_id, .. } if device_id == from)) {
            Some(o) => {
                o.origin = to;
                true
            }
            None => false,
        }
    }

    pub fn hosted_by(&self, device_id: &str) -> bool {
        let s = self.state.lock().unwrap();
        matches!(s.open.as_ref().map(|o| &o.origin), Some(Origin::Host { device_id: d, .. }) if d == device_id)
    }

    #[cfg(test)]
    fn age_guest(&self, id: &str, by: Duration) {
        let mut s = self.state.lock().unwrap();
        if let Some(g) = s.open.as_mut().and_then(|o| o.guests.iter_mut().find(|g| g.id == id)) {
            g.last_beat -= by;
        }
    }
}

/// Prénom, appareil et app d'un compte qui entre sans code (nettoyés).
fn trusted_fields(name: &str, device: &str, app: &str) -> Result<(String, String, String), JoinError> {
    let name = clean(name, MAX_NAME);
    let device = clean(device, MAX_DEVICE);
    if name.is_empty() || device.is_empty() {
        return Err(JoinError::BadRequest);
    }
    let app = if APPS.contains(&app) { app.to_string() } else { "other".to_string() };
    Ok((name, device, app))
}

/// Fait entrer un compte (sans code ni accord de l'hôte) : le même appareil
/// reprend sa place, sinon un spectateur de plus s'il reste une place.
fn seat_trusted(open: &mut Open, name: String, device: String, app: String, browser: bool, relay: bool) -> Result<(Guest, bool), JoinError> {
    let now = Instant::now();
    let secret = random_hex(32);
    let cookie = browser.then(|| random_hex(32));
    if let Some(g) = open.guests.iter_mut().find(|g| g.device == device) {
        g.secret = secret;
        g.cookie = cookie;
        g.name = name;
        g.app = app;
        g.last_beat = now;
        g.last_beat_secs = now_secs();
        // Une demande en attente du même appareil : le compte la vaut.
        g.pending = false;
        g.via_relay = relay;
        return Ok((g.clone(), false));
    }
    if open.seated() >= MAX_GUESTS {
        return Err(JoinError::Full);
    }
    let g = Guest {
        id: random_hex(8),
        secret,
        cookie,
        name,
        device,
        app,
        role: Role::Spectator,
        rev: 1,
        since: now_secs(),
        last_beat_secs: now_secs(),
        last_beat: now,
        quality: Quality::Auto,
        preset: Preset::Host,
        last_quality: None,
        qrev: 0,
        pending: false,
        via_relay: relay,
        requested: now,
        refuse_key: String::new(),
    };
    open.guests.push(g.clone());
    Ok((g, true))
}

/// Le cookie d'invité d'une requête, s'il y en a un : `kybernow_guest` sur le
/// réseau, `__Host-kybernow_guest` seulement par le relais. Une autre
/// Station, servie sur une origine sœur (`<id>.share.kybernow.app`), peut
/// poser un `kybernow_guest` pour tout le domaine depuis sa page ; jamais un
/// cookie `__Host-`, lié à son origine.
pub fn guest_cookie(headers: &axum::http::HeaderMap, relay: bool) -> Option<String> {
    let name = if relay { GUEST_COOKIE_RELAY } else { GUEST_COOKIE };
    headers
        .get_all(axum::http::header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|c| c.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.to_string())
}

/// En-tête `Set-Cookie` d'un invité du navigateur (12 h au plus ; il ne vaut
/// que tant que l'invité est dans le partage). Par le relais : `__Host-`,
/// toujours sécurisé.
pub fn set_cookie(value: &str, secure: bool, relay: bool) -> String {
    if relay {
        return format!("{GUEST_COOKIE_RELAY}={value}; Path=/; HttpOnly; SameSite=Strict; Secure; Max-Age=43200");
    }
    format!("{GUEST_COOKIE}={value}; Path=/; HttpOnly; SameSite=Strict; Max-Age=43200{}", if secure { "; Secure" } else { "" })
}

pub fn clear_cookie(secure: bool, relay: bool) -> String {
    if relay {
        return format!("{GUEST_COOKIE_RELAY}=; Path=/; HttpOnly; SameSite=Strict; Secure; Max-Age=0");
    }
    format!("{GUEST_COOKIE}=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0{}", if secure { "; Secure" } else { "" })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display(id: u32) -> ShareDisplay {
        ShareDisplay { id, index: 1, width: 1920, height: 1080, refresh: 60, name: "\\\\.\\DISPLAY1".into() }
    }

    fn peer(n: u8) -> IpAddr {
        IpAddr::from([192, 168, 1, n])
    }

    fn host() -> Origin {
        Origin::Host { device_id: "mac".into(), user: "matthieu".into(), name: "MacBook".into() }
    }

    #[test]
    fn un_partage_a_la_fois() {
        let share = Share::new();
        let (first, fresh) = share.open(Origin::Local, display(1)).unwrap();
        assert!(fresh && share.local_open());
        assert_eq!(first.code.len(), 6);
        // La même origine : le même partage, le même code.
        let (again, fresh) = share.open(Origin::Local, display(2)).unwrap();
        assert!(!fresh);
        assert_eq!((again.code.as_str(), again.display.id), (first.code.as_str(), 2));
        assert_eq!(share.open(host(), display(3)).unwrap_err(), OpenError::Other);
        assert!(share.close().is_some());
        assert!(!share.is_open());
        assert!(share.open(host(), display(3)).is_ok());
        assert!(share.hosted_by("mac") && !share.hosted_by("tv") && !share.local_open());
    }

    fn secret_of(g: &Guest) -> Proof {
        Proof { secret: Some(g.secret().to_string()), ..Proof::default() }
    }

    #[test]
    fn rejoindre_avec_le_code() {
        let share = Share::new();
        let code = share.open(Origin::Local, display(7)).unwrap().0.code;
        assert_eq!(share.join("000000x", "Léa", "ipad", "ios", peer(1), false).unwrap_err(), JoinError::BadRequest);
        assert_eq!(share.join(&code, "  ", "ipad", "ios", peer(1), false).unwrap_err(), JoinError::BadRequest);
        let wrong = if code == "111111" { "222222" } else { "111111" };
        assert_eq!(share.join(wrong, "Léa", "ipad", "ios", peer(1), false).unwrap_err(), JoinError::NoShare);
        // « 123 456 » tapé avec l'espace marche aussi.
        let spaced = format!("{} {}", &code[..3], &code[3..]);
        let lea = share.join(&spaced, " Léa\u{7} ", "ipad", "ios", peer(1), false).unwrap();
        assert!(lea.new);
        assert_eq!((lea.guest.name.as_str(), lea.guest.role, lea.guest.app.as_str()), ("Léa", Role::Spectator, "ios"));
        assert_eq!(lea.snapshot.display.id, 7);
        assert!(lea.guest.cookie().is_none());
        // Il revient avec le secret de sa place : même place, même rôle, nouveau secret.
        share.set_role(&lea.guest.id, Role::Player).unwrap();
        let back = share.join_from(&code, "Léa", "ipad", "ios", peer(1), false, false, &secret_of(&lea.guest)).unwrap();
        assert!(!back.new);
        assert_eq!((back.guest.id.as_str(), back.guest.role), (lea.guest.id.as_str(), Role::Player));
        assert_ne!(back.guest.secret(), lea.guest.secret());
        assert!(share.beat(&lea.guest.id, lea.guest.secret()).is_none(), "l'ancien secret ne vaut plus");
        assert_eq!(share.guest_count(), 1);
        // Le même identifiant d'appareil sans rien qui le prouve : un spectateur de plus, et Léa garde sa place.
        for proof in [Proof::default(), secret_of(&lea.guest), Proof { secret: Some("faux".into()), cookie: Some(String::new()), granted: None }] {
            let same = share.join_from(&code, "Léa", "ipad", "ios", peer(3), false, false, &proof).unwrap();
            assert!(same.new && same.guest.id != lea.guest.id);
            assert_eq!(same.guest.role, Role::Spectator);
            assert!(matches!(share.beat(&back.guest.id, back.guest.secret()), Some(Beat::Live { guest, .. }) if guest.role == Role::Player));
            share.leave(&same.guest.id, same.guest.secret());
        }
        // Une app inconnue devient « other ».
        assert_eq!(share.join(&code, "Max", "tv", "amiga", peer(2), false).unwrap().guest.app, "other");
    }

    #[test]
    fn quatre_invites_au_plus() {
        let share = Share::new();
        let code = share.open(Origin::Local, display(1)).unwrap().0.code;
        let first = share.join(&code, "Invité", "app-0", "mac", peer(0), false).unwrap().guest;
        for i in 1..4 {
            share.join(&code, "Invité", &format!("app-{i}"), "mac", peer(i), false).unwrap();
        }
        assert_eq!(share.join(&code, "Cinquième", "app-5", "mac", peer(9), false).unwrap_err(), JoinError::Full);
        // Un invité déjà là revient toujours.
        assert!(share.join_from(&code, "Invité", "app-0", "mac", peer(0), false, false, &secret_of(&first)).is_ok());
    }

    #[test]
    fn dix_essais_par_minute_et_par_adresse() {
        let share = Share::new();
        let code = share.open(Origin::Local, display(1)).unwrap().0.code;
        let wrong = if code == "999999" { "888888" } else { "999999" };
        for _ in 0..10 {
            assert_eq!(share.join(wrong, "x", "d", "mac", peer(3), false).unwrap_err(), JoinError::NoShare);
        }
        // Le bon code ne passe plus non plus : on ne devine pas en insistant.
        assert!(matches!(share.join(&code, "x", "d", "mac", peer(3), false), Err(JoinError::TooMany(s)) if s > 0 && s <= 60));
        // Une autre adresse n'est pas bloquée ; IPv4 projetée en IPv6 compte comme la même.
        assert!(share.join(&code, "x", "d", "mac", peer(4), false).is_ok());
        let mapped: IpAddr = "::ffff:192.168.1.3".parse().unwrap();
        assert!(matches!(share.join(&code, "x", "d", "mac", mapped, false), Err(JoinError::TooMany(_))));
    }

    #[test]
    fn roles_et_numero_de_revision() {
        let share = Share::new();
        let code = share.open(host(), display(1)).unwrap().0.code;
        let g = share.join(&code, "Léa", "ipad", "ios", peer(1), false).unwrap().guest;
        assert_eq!(g.rev, 1);
        let change = share.set_role(&g.id, Role::Player).unwrap();
        assert_eq!((change.before, change.guest.role, change.guest.rev), (Role::Spectator, Role::Player, 2));
        // Le même rôle : rien ne monte.
        assert_eq!(share.set_role(&g.id, Role::Player).unwrap().guest.rev, 2);
        assert_eq!(share.set_role(&g.id, Role::PlayerKbm).unwrap().guest.rev, 3);
        assert!(share.set_role("inconnu", Role::Player).is_none());
        match share.beat(&g.id, g.secret()).unwrap() {
            Beat::Live { guest, display } => assert_eq!((guest.role, guest.rev, display.id), (Role::PlayerKbm, 3, 1)),
            other => panic!("{other:?}"),
        }
        assert!(share.beat(&g.id, "faux").is_none());
    }

    #[test]
    fn retire_ou_arrete_le_signe_de_vie_suivant_le_dit() {
        let share = Share::new();
        let code = share.open(Origin::Local, display(1)).unwrap().0.code;
        let lea = share.join(&code, "Léa", "ipad", "ios", peer(1), false).unwrap().guest;
        let max = share.join(&code, "Max", "tv", "tvos", peer(2), false).unwrap().guest;
        assert_eq!(share.remove(&lea.id).unwrap().name, "Léa");
        assert!(matches!(share.beat(&lea.id, lea.secret()), Some(Beat::Ended { end: End::Removed, .. })));
        let closed = share.close().unwrap();
        assert_eq!(closed.guests.len(), 1);
        assert!(matches!(share.beat(&max.id, max.secret()), Some(Beat::Ended { end: End::Stopped, .. })));
        assert!(share.beat(&max.id, "faux").is_none());
        // Après la fin, `leave` oublie la raison ; ensuite, l'invité est inconnu.
        assert!(matches!(share.leave(&max.id, "faux"), Leave::Unknown));
        assert!(matches!(share.leave(&max.id, max.secret()), Leave::Ended));
        assert!(share.beat(&max.id, max.secret()).is_none());
        assert!(matches!(share.leave(&max.id, max.secret()), Leave::Unknown));
    }

    #[test]
    fn sans_signe_de_vie_l_invite_sort() {
        let share = Share::new();
        let code = share.open(Origin::Local, display(1)).unwrap().0.code;
        let lea = share.join(&code, "Léa", "ipad", "ios", peer(1), false).unwrap().guest;
        let max = share.join(&code, "Max", "tv", "tvos", peer(2), false).unwrap().guest;
        assert!(share.expire().is_empty());
        share.age_guest(&lea.id, GUEST_GRACE + Duration::from_secs(1));
        let gone = share.expire();
        assert_eq!(gone.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["Léa"]);
        assert!(share.beat(&lea.id, lea.secret()).is_none());
        assert!(share.beat(&max.id, max.secret()).is_some());
        assert!(matches!(share.leave(&max.id, max.secret()), Leave::Left(g) if g.name == "Max"));
        assert!(matches!(share.leave(&lea.id, lea.secret()), Leave::Unknown), "sortie sans nouvelles : inconnue");
        assert_eq!(share.guest_count(), 0);
    }

    #[test]
    fn un_changement_de_qualite_par_seconde() {
        let share = Share::new();
        let code = share.open(Origin::Local, display(1)).unwrap().0.code;
        let g = share.join(&code, "Léa", "ipad", "ios", peer(1), false).unwrap().guest;
        let now = Instant::now();
        assert_eq!(share.quality_request_at(&g.id, g.secret(), now), Some(Ok(())));
        let wait = share.quality_request_at(&g.id, g.secret(), now + Duration::from_millis(400)).unwrap().unwrap_err();
        assert_eq!(wait, Duration::from_millis(600));
        // Refusé ne compte pas : la seconde suivante passe.
        assert_eq!(share.quality_request_at(&g.id, g.secret(), now + Duration::from_millis(1000)), Some(Ok(())));
        // Un mauvais secret, un invité inconnu : rien.
        assert_eq!(share.quality_request_at(&g.id, "faux", now), None);
        assert_eq!(share.quality_request_at("inconnu", g.secret(), now), None);
    }

    #[test]
    fn deux_droits_independants() {
        for (gamepads, kbm, role, name) in [
            (false, false, Role::Spectator, "spectator"),
            (true, false, Role::Player, "player"),
            (false, true, Role::Kbm, "kbm"),
            (true, true, Role::PlayerKbm, "player_kbm"),
        ] {
            assert_eq!(Role::from_rights(gamepads, kbm), role);
            assert_eq!((role.gamepads(), role.keyboard_mouse(), role.as_str()), (gamepads, kbm, name));
            assert_eq!(serde_json::to_value(role).unwrap(), name);
            assert_eq!(serde_json::from_value::<Role>(serde_json::json!(name)).unwrap(), role);
        }
        // Donner l'un sans l'autre, puis le second : un droit gagné à chaque fois.
        assert!(Role::Spectator.gains_in(Role::Kbm));
        assert!(Role::Kbm.gains_in(Role::PlayerKbm));
        assert!(Role::Player.gains_in(Role::Kbm), "changer de droit en gagne un");
        // Reprendre : rien de gagné.
        assert!(!Role::PlayerKbm.gains_in(Role::Player));
        assert!(!Role::Kbm.gains_in(Role::Spectator));
    }

    #[test]
    fn l_ecran_de_l_hote_peut_changer_sous_les_invites() {
        let share = Share::new();
        let code = share.open(host(), display(1)).unwrap().0.code;
        let g = share.join(&code, "Léa", "ipad", "ios", peer(1), false).unwrap().guest;
        // `open` ne change pas l'écran sous des invités ; l'hôte qui se prépare de nouveau, si.
        share.open(host(), display(2)).unwrap();
        assert_eq!(share.snapshot().unwrap().display.id, 1);
        assert!(share.set_display(display(3)));
        assert!(!share.set_display(display(3)));
        assert!(matches!(share.beat(&g.id, g.secret()), Some(Beat::Live { display, .. }) if display.id == 3));
        share.close();
        assert!(!share.set_display(display(4)));
    }

    #[test]
    fn cookie_du_navigateur_et_nouveau_code() {
        let share = Share::new();
        let code = share.open(Origin::Local, display(1)).unwrap().0.code;
        let web = share.join(&code, "Léa", "chrome-1", "web", peer(1), true).unwrap().guest;
        let cookie = web.cookie().unwrap().to_string();
        assert!(share.cookie_valid(&cookie) && !share.cookie_valid("autre") && !share.cookie_valid(""));
        let renewed = share.renew_code().unwrap();
        assert_ne!(renewed.code, code);
        assert_eq!(renewed.guests.len(), 1, "les invités restent");
        assert_eq!(share.join(&code, "Max", "tv", "tvos", peer(2), false).unwrap_err(), JoinError::NoShare);
        share.remove(&web.id);
        assert!(!share.cookie_valid(&cookie));
        let mut headers = axum::http::HeaderMap::new();
        headers.insert(axum::http::header::COOKIE, format!("a=1; {GUEST_COOKIE}=abc").parse().unwrap());
        assert_eq!(guest_cookie(&headers, false).as_deref(), Some("abc"));
        // Par le relais, seul le cookie `__Host-` compte : un `kybernow_guest`
        // posé pour tout le domaine par la page d'une autre Station est ignoré.
        assert_eq!(guest_cookie(&headers, true), None);
        headers.insert(axum::http::header::COOKIE, format!("{GUEST_COOKIE}=pose-ailleurs; {GUEST_COOKIE_RELAY}=xyz").parse().unwrap());
        assert_eq!(guest_cookie(&headers, true).as_deref(), Some("xyz"));
        assert!(set_cookie("abc", true, false).ends_with("; Secure"));
    }

    /// « Arrêter » pendant qu'un invité rejoint : l'invité accepté est dans ce
    /// que rend `close` (il est coupé de Kyber), ou refusé ; jamais entre les
    /// deux, et `join` ne tombe pas sur un partage fermé sous lui.
    #[test]
    fn arreter_pendant_qu_un_invite_rejoint() {
        let share = std::sync::Arc::new(Share::new());
        for round in 0..3000u32 {
            let code = share.open(Origin::Local, display(1)).unwrap().0.code;
            let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
            let joiner = {
                let (share, barrier) = (share.clone(), barrier.clone());
                std::thread::spawn(move || {
                    barrier.wait();
                    // Une adresse par tour : la limite d'essais ne s'en mêle pas.
                    let peer = IpAddr::from((round + 1).to_be_bytes());
                    share.join(&code, "Léa", "ipad", "ios", peer, false)
                })
            };
            barrier.wait();
            let closed = share.close().expect("ouvert");
            match joiner.join().expect("join ne panique pas") {
                Ok(joined) => {
                    assert!(closed.guests.iter().any(|g| g.id == joined.guest.id), "tour {round} : invité accepté mais pas coupé");
                    assert!(joined.snapshot.guests.iter().any(|g| g.id == joined.guest.id));
                }
                Err(e) => assert_eq!(e, JoinError::NoShare),
            }
        }
    }

    #[test]
    fn une_demande_sans_reponse_expire() {
        let share = Share::new();
        let (snap, _) = share.open(Origin::Local, display(1)).unwrap();
        let asked = share.join_from(&snap.code, "Léa", "ipad", "ios", peer(1), false, true, &Proof::default()).unwrap();
        assert!(asked.guest.pending);
        assert!(matches!(share.wait(&asked.guest.id, asked.guest.secret()), Wait::Pending));
        // Un signe de vie manqué ne fait pas sortir une demande ; 120 s, si.
        assert!(share.expire_at(Instant::now() + GUEST_GRACE + Duration::from_secs(1)).is_empty());
        assert_eq!(share.snapshot().unwrap().guests.len(), 1);
        let gone = share.expire_at(Instant::now() + PENDING_TTL + Duration::from_secs(1));
        assert!(gone.is_empty(), "une demande n'a rien à couper dans Kyber");
        assert!(matches!(share.wait(&asked.guest.id, asked.guest.secret()), Wait::Expired));
        assert!(matches!(share.wait(&asked.guest.id, "faux"), Wait::Unknown));
        // Annuler sa demande.
        let again = share.join_from(&snap.code, "Léa", "ipad", "ios", peer(1), false, true, &Proof::default()).unwrap();
        assert!(matches!(share.leave(&again.guest.id, again.guest.secret()), Leave::Cancelled(_)));
        // Le partage arrêté pendant une demande.
        let third = share.join_from(&snap.code, "Max", "tv", "tvos", peer(2), false, true, &Proof::default()).unwrap();
        share.close();
        assert!(matches!(share.wait(&third.guest.id, third.guest.secret()), Wait::NoShare));
    }

    #[test]
    fn le_code_reserve_par_le_relais_remplace_le_code() {
        let share = Share::new();
        let (snap, _) = share.open(Origin::Local, display(1)).unwrap();
        assert!(!share.replace_code("000000", "111111") || snap.code == "000000");
        assert!(share.replace_code(&snap.code, "424242"));
        assert_eq!(share.snapshot().unwrap().code, "424242");
        assert!(share.join("424242", "Léa", "ipad", "ios", peer(1), false).is_ok());
    }

    #[test]
    fn regarder_ouvre_un_partage_sans_code_qui_se_ferme_seul() {
        let share = Share::new();
        let (lea, fresh) = share.open_watch(Origin::Local, display(5), "Léa", "kn-a", "ios", false, false).unwrap();
        assert!(fresh && lea.new && share.local_open());
        assert_eq!((lea.snapshot.watch.as_deref(), lea.guest.role, lea.snapshot.display.id), (Some("Léa"), Role::Spectator, 5));
        // Son code ne fait entrer personne.
        let code = lea.snapshot.code.clone();
        assert_eq!(share.join(&code, "Max", "tv", "tvos", peer(1), false).unwrap_err(), JoinError::NoShare);
        // Un deuxième spectateur rejoint le même partage.
        let (max, fresh) = share.open_watch(Origin::Local, display(9), "Max", "kn-b", "tvos", false, true).unwrap();
        assert!(!fresh && max.new && max.guest.via_relay);
        assert_eq!(max.snapshot.display.id, 5, "l'écran ne change pas sous Léa");
        // Le même appareil reprend sa place.
        let (again, _) = share.open_watch(Origin::Local, display(5), "Léa", "kn-a", "ios", false, false).unwrap();
        assert!(!again.new && again.guest.id == lea.guest.id);
        // Encore un invité : le partage reste.
        assert!(matches!(share.leave(&again.guest.id, again.guest.secret()), Leave::Left(_)));
        assert!(share.close_empty_watch().is_none());
        // Le dernier part : il se ferme.
        assert!(matches!(share.leave(&max.guest.id, max.guest.secret()), Leave::Left(_)));
        let closed = share.close_empty_watch().unwrap();
        assert_eq!(closed.watch.as_deref(), Some("Léa"));
        assert!(!share.is_open());
    }

    #[test]
    fn regarder_un_partage_ouvert_et_le_rendre_ordinaire() {
        let share = Share::new();
        let (snap, _) = share.open(host(), display(3)).unwrap();
        let (lea, fresh) = share.open_watch(Origin::Local, display(5), "Léa", "kn-a", "mac", false, false).unwrap();
        assert!(!fresh && lea.snapshot.watch.is_none() && lea.snapshot.display.id == 3);
        assert_eq!(lea.snapshot.code, snap.code);
        // Un partage ordinaire ne se ferme pas quand ses invités partent.
        share.leave(&lea.guest.id, lea.guest.secret());
        assert!(share.close_empty_watch().is_none() && share.is_open());
        share.close();
        // Ouvert pour regarder depuis la session de l'hôte, puis « Partager » de l'hôte : il devient ordinaire.
        let (lea, fresh) = share.open_watch(host(), display(3), "Léa", "kn-a", "mac", false, false).unwrap();
        assert!(fresh && lea.snapshot.watch.is_some());
        let (snap, fresh) = share.open(host(), display(3)).unwrap();
        assert!(!fresh && snap.watch.is_none());
        assert!(share.join(&snap.code, "Max", "tv", "tvos", peer(1), false).is_ok());
    }

    #[test]
    fn regarder_un_partage_complet() {
        let share = Share::new();
        let code = share.open(Origin::Local, display(1)).unwrap().0.code;
        for n in 0..MAX_GUESTS as u8 {
            share.join(&code, "Invité", &format!("d{n}"), "ios", peer(n), false).unwrap();
        }
        assert_eq!(share.open_watch(Origin::Local, display(1), "Léa", "kn-a", "ios", false, false).unwrap_err(), JoinError::Full);
        assert_eq!(share.open_watch(Origin::Local, display(1), " ", "kn-a", "ios", false, false).unwrap_err(), JoinError::BadRequest);
    }

    #[test]
    fn changer_l_ecran_de_qui_regarde() {
        let share = Share::new();
        let (lea, _) = share.open_watch(Origin::Local, display(5), "Léa", "kn-a", "ios", false, false).unwrap();
        assert_eq!(share.set_watch_display(&lea.guest.id, "faux", display(6)).unwrap_err(), WatchDisplayError::Unknown);
        let (_, d) = share.set_watch_display(&lea.guest.id, lea.guest.secret(), display(6)).unwrap();
        assert_eq!(d.id, 6);
        // Le signe de vie suivant porte le nouvel écran.
        match share.beat(&lea.guest.id, lea.guest.secret()) {
            Some(Beat::Live { display, .. }) => assert_eq!(display.id, 6),
            other => panic!("{other:?}"),
        }
        share.close();
        // Ouvert depuis la session d'un hôte : l'écran est le sien.
        let (lea, _) = share.open_watch(host(), display(3), "Léa", "kn-a", "ios", false, false).unwrap();
        assert_eq!(share.set_watch_display(&lea.guest.id, lea.guest.secret(), display(6)).unwrap_err(), WatchDisplayError::Fixed);
        share.close();
        // Un partage ordinaire du PC : l'écran choisi par la personne qui l'utilise.
        share.open(Origin::Local, display(1)).unwrap();
        let (lea, _) = share.open_watch(Origin::Local, display(1), "Léa", "kn-a", "ios", false, false).unwrap();
        assert_eq!(share.set_watch_display(&lea.guest.id, lea.guest.secret(), display(6)).unwrap_err(), WatchDisplayError::Fixed);
    }
}
