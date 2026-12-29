//! L'écran de cet ordinateur dans un navigateur, ouvert depuis le relais
//! (docs/ouvrir-dans-le-navigateur.md).
//!
//! Deux preuves, données à la Station : le jeton d'écran du relais
//! ([`kybernow_tunnel::screen`]) et la clé de cette personne
//! ([`crate::screen_keys`]). Elles ouvrent une **session d'écran**, à part de
//! celle d'Admin : son cookie, en mémoire seulement, n'ouvre que
//! `/api/ecran/*`, la page `/link/` et le passage vers Kyber.
//!
//! - **De bout en bout seulement** (`browser_tls`, sur le nom de la Station).
//! - **Un nom chez Kyber par bureau ouvert** ([`KYBER_USER`]) : le couper ne
//!   touche ni l'app, ni un autre navigateur du même compte. Rendu, le bureau
//!   ferme ses connexions et ce nom ne sert plus.
//! - **Kyber ne lit que la Station** : elle pose elle-même le jeton du moment,
//!   la page n'en présente aucun ([`kyber_token`]).
//! - **Elle finit d'ici** : [`tick`], chaque seconde, relit tout ce dont elle
//!   dépend (réglages, clé, blocages, suspension, durées) et redemande au
//!   relais, toutes les 30 secondes, si l'accès vaut encore.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::Json;
use axum::body::Bytes;
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use kybernow_tunnel::StreamKind;
use kybernow_tunnel::access::{AccessError, CLOCK_SKEW_SECS, Right, Rights};
use kybernow_tunnel::msg::{SIGNED_OUT, ScreenAsk, ScreenStatus};
use kybernow_tunnel::screen::{Aim, OPENING_SECS, ScreenClaims, ScreenVerifier};
use kybernow_tunnel::webauthn::Rp;
use ring::hmac;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::watch;

use crate::AppState;
use crate::activity::DeviceInfo;
use crate::display::now_secs;
use crate::i18n::Msg;
use crate::relay::Via;
use crate::remote_keys::{self, LoginBody, Refusal, cookie_of, with_cookies};
use crate::screen_keys::{ScreenKeys, Usage};

/// Début du nom chez Kyber d'une session d'écran, une par session.
pub const KYBER_USER: &str = "kn-ecran-";
/// Le cookie de la session d'écran.
pub const COOKIE: &str = "__Host-kybernow_ecran";
/// Le `nonce` signé du départ, et l'ouverture qui attend la clé.
const NONCE_COOKIE: &str = "__Host-kybernow_ecran_n";
const OPENING_COOKIE: &str = "__Host-kybernow_ecran_o";

/// Une ouverture attend la clé ce temps, avec ce nombre d'essais.
const KEY_WITHIN: Duration = Duration::from_secs(2 * 60);
const KEY_TRIES: u8 = 5;
const MAX_OPENINGS: usize = 16;
const MAX_OPENINGS_PER_ACCOUNT: usize = 3;
const MAX_SESSIONS: usize = 16;
const MAX_SESSIONS_PER_ACCOUNT: usize = 4;
/// Une session d'écran, au plus ; sans rien toucher ; sans signe de l'onglet.
const LONGEST: Duration = Duration::from_secs(8 * 3600);
const IDLE: Duration = Duration::from_secs(30 * 60);
const SILENT: Duration = Duration::from_secs(60);
/// L'accès se redemande au relais à ce rythme ; sans réponse, la session finit après [`RENEW_WITHIN`].
const RENEW_EVERY: Duration = Duration::from_secs(30);
const RENEW_WITHIN: Duration = Duration::from_secs(2 * 60);
/// Kyber n'a pas coupé une session : nouvel essai ; coupée, le refus se redit (Kyber a pu redémarrer).
const CUT_RETRY: Duration = Duration::from_secs(5);
const CUT_AGAIN: Duration = Duration::from_secs(60);
/// La page a ce temps pour rendre le bureau quand on le lui demande ; ensuite, la Station le reprend.
const LEAVE_WITHIN: Duration = Duration::from_secs(10);
/// Pourquoi une session a fini se dit encore pendant ce temps.
const ENDED_FOR: Duration = Duration::from_secs(10 * 60);
/// Le certificat est voulu ce temps après la demande d'une première clé.
const CERTIFICATE_ASKED: Duration = Duration::from_secs(15 * 60);
/// Échecs d'une adresse avant de la bloquer, et pour combien de temps.
const LOCK_AFTER: usize = 10;
const LOCK_WINDOW: Duration = Duration::from_secs(10 * 60);

/// Pourquoi une session d'écran finit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// La personne a quitté, ou ouvert autre chose dans ce navigateur.
    Left,
    /// Plus de signe de l'onglet.
    Silent,
    Idle,
    TooLong,
    /// Le relais ne donne plus cet accès.
    Revoked,
    /// Il ne permet plus que de regarder.
    WatchOnly,
    /// Le relais ne répond plus.
    RelayLost,
    /// La session du relais qui l'avait ouvert est finie : se reconnecter là suffit.
    SignedOut,
    /// Bloqué, clé retirée, réglage coupé : décidé sur cet ordinateur.
    Here,
    Suspended,
    /// Quelqu'un d'autre a pris la place.
    Replaced,
}

impl End {
    pub fn code(self) -> &'static str {
        match self {
            End::Left => "left",
            End::Silent => "silent",
            End::Idle => "idle",
            End::TooLong => "too_long",
            End::Revoked => "revoked",
            End::WatchOnly => "watch_only",
            End::RelayLost => "relay_lost",
            End::SignedOut => "signed_out",
            End::Here => "closed_here",
            End::Suspended => "suspended",
            End::Replaced => "replaced",
        }
    }

    fn msg(self) -> Msg {
        Msg::new(match self {
            End::Idle => "screen.endIdle",
            End::TooLong => "screen.endTooLong",
            End::Revoked => "screen.endRevoked",
            End::WatchOnly => "screen.endWatchOnly",
            End::RelayLost => "screen.endRelayLost",
            End::SignedOut => "screen.endSignedOut",
            End::Here => "screen.endHere",
            End::Suspended => "screen.suspended",
            End::Replaced => "screen.endReplaced",
            End::Left | End::Silent => "screen.end",
        })
    }
}

/// Ce que la session fait en ce moment.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Doing {
    Nothing,
    /// Le bureau se prépare : l'occupant d'avant rend la main.
    Preparing,
    Desktop,
    /// Une place dans un partage : l'invité, et le droit qui l'a donnée.
    Seat(String, Right),
}

#[derive(Debug)]
struct Session {
    /// Le `nonce` du jeton qui l'a ouverte : son nom chez le relais.
    id: String,
    account: String,
    browser: String,
    person: String,
    browser_name: String,
    rights: Rights,
    /// Quand finit chaque droit qui a une échéance, à l'horloge d'ici.
    ends: Vec<(Right, Instant)>,
    /// La clé qui l'a ouverte, et si c'est une clé d'Admin.
    key: (String, Usage),
    rp: String,
    kyber_user: String,
    opened: Instant,
    beat: Instant,
    touched: Instant,
    renewed: Instant,
    doing: Doing,
    /// Échéance du dernier jeton de Kyber donné à ce nom (secondes Unix) ; zéro : aucun.
    token_until: u64,
    /// Depuis quand Admin, ou un autre appareil, demande que le bureau soit rendu.
    asked_out: Option<Instant>,
    /// `true` : ses connexions relayées vers Kyber se ferment.
    closed: watch::Sender<bool>,
}

/// Ce que les routes savent de la session qui appelle.
#[derive(Debug, Clone)]
pub struct Me {
    pub id: String,
    pub account: String,
    pub person: String,
    pub browser: String,
    pub browser_name: String,
    pub rights: Rights,
    pub kyber_user: String,
    /// Le bureau est ouvert ou s'ouvre, ou une place est prise : elle peut joindre Kyber.
    pub on_screen: bool,
    closed: watch::Receiver<bool>,
}

impl Me {
    /// L'appareil tel qu'Admin le range : le même pour toutes les sessions de ce navigateur.
    pub fn device(&self) -> DeviceInfo {
        let id = crate::accounts::entry_id(&self.account, &self.browser);
        let name = match (self.person.is_empty(), self.browser_name.is_empty()) {
            (false, false) => format!("{} · {}", self.person, self.browser_name),
            (false, true) => self.person.clone(),
            (true, _) => self.browser_name.clone(),
        };
        DeviceInfo { id: format!("ecran-{id}"), name, kind: Some("browser".into()), os: None, app: Some("KyberNow Link (web)".into()) }
    }

    /// Attend la fin de la session.
    pub async fn ended(&self) {
        let mut rx = self.closed.clone();
        // L'émetteur lâché : la session n'existe plus.
        let _ = rx.wait_for(|closed| *closed).await;
    }

    /// Sa place parmi les WebSockets relayés.
    pub fn slot(&self) -> String {
        format!("ecran {}", self.id)
    }
}

struct Opening {
    until: Instant,
    challenge: [u8; 32],
    tries: u8,
    claims: ScreenClaims,
}

/// Une session finie que Kyber doit avoir coupée.
struct Cut {
    /// Son dernier jeton ne vaut plus après cette date.
    until: u64,
    done: bool,
    tried: Option<Instant>,
}

#[derive(Default)]
struct Strikes {
    failures: Vec<Instant>,
    until: Option<Instant>,
}

pub struct Screens {
    pub keys: ScreenKeys,
    /// Signe les `nonce` ; tiré à chaque démarrage.
    secret: hmac::Key,
    openings: Mutex<HashMap<String, Opening>>,
    /// Par empreinte du cookie.
    sessions: Mutex<HashMap<String, Session>>,
    ended: Mutex<HashMap<String, (End, Instant)>>,
    cuts: Mutex<HashMap<String, Cut>>,
    strikes: Mutex<HashMap<IpAddr, Strikes>>,
    verifier: Mutex<Option<(Pinned, Arc<ScreenVerifier>)>>,
    certificate_asked: Mutex<Option<Instant>>,
    /// Une demande au relais est en route, et depuis quand la dernière.
    renewing: Mutex<(bool, Option<Instant>)>,
}

/// Le relais, la Station et les clés épinglées d'un vérificateur.
type Pinned = (String, String, Vec<kybernow_tunnel::access::PublicKey>);

/// Les échéances d'un jeton, à l'horloge d'ici : comptées depuis son heure d'émission, pour qu'une horloge
/// décalée ne change rien.
fn ends_of(claims: &ScreenClaims) -> Vec<(Right, Instant)> {
    let now = Instant::now();
    claims.ends.iter().filter_map(|(r, end)| Some((*r, now.checked_add(Duration::from_secs(end.saturating_sub(claims.iat)))?))).collect()
}

/// Un nom neuf chez Kyber : un par bureau ouvert, jamais repris.
fn kyber_name() -> String {
    format!("{KYBER_USER}{}", kybernow_tunnel::id::base32_lower(&rand::random::<[u8; 10]>()))
}

fn digest(cookie: &str) -> String {
    hex::encode(ring::digest::digest(&ring::digest::SHA256, cookie.as_bytes()))
}

impl Screens {
    pub fn load(data_dir: &Path) -> Screens {
        Screens {
            keys: ScreenKeys::load(data_dir),
            secret: hmac::Key::new(hmac::HMAC_SHA256, &rand::random::<[u8; 32]>()),
            openings: Mutex::default(),
            sessions: Mutex::default(),
            ended: Mutex::default(),
            cuts: Mutex::default(),
            strikes: Mutex::default(),
            verifier: Mutex::default(),
            certificate_asked: Mutex::default(),
            renewing: Mutex::default(),
        }
    }

    // --- Certificat ---

    /// Quelqu'un ajoute une clé d'écran : le certificat sera nécessaire.
    pub fn want_certificate(&self) {
        *self.certificate_asked.lock().unwrap() = Some(Instant::now());
    }

    // --- `nonce` ---

    /// Un `nonce` neuf et son cookie : `<nonce>.<échéance>.<signature>`. Rien n'est gardé ici.
    fn new_nonce(&self, now: u64) -> (String, String) {
        let nonce = kybernow_tunnel::id::base32_lower(&rand::random::<[u8; 16]>());
        let body = format!("{nonce}.{}", now + OPENING_SECS);
        let tag = remote_keys::b64(hmac::sign(&self.secret, body.as_bytes()).as_ref());
        (nonce, format!("{body}.{tag}"))
    }

    /// Le `nonce` d'un cookie signé ici et pas échu.
    fn nonce_of(&self, cookie: &str, now: u64) -> Option<String> {
        let (body, tag) = cookie.rsplit_once('.')?;
        hmac::verify(&self.secret, body.as_bytes(), &remote_keys::unb64(tag)?).ok()?;
        let (nonce, until) = body.split_once('.')?;
        (now < until.parse::<u64>().ok()?).then(|| nonce.to_string())
    }

    // --- Trop d'essais : l'adresse seulement, jamais le compte ---

    fn locked(&self, ip: IpAddr) -> Option<Duration> {
        let now = Instant::now();
        self.strikes.lock().unwrap().get(&crate::relay::ip_key(ip)).and_then(|s| s.until).filter(|u| *u > now).map(|u| u - now)
    }

    fn strike(&self, ip: IpAddr) {
        let now = Instant::now();
        let mut all = self.strikes.lock().unwrap();
        all.retain(|_, s| {
            s.failures.retain(|t| now.duration_since(*t) < LOCK_WINDOW);
            !s.failures.is_empty() || s.until.is_some_and(|u| u > now)
        });
        let mine = all.entry(crate::relay::ip_key(ip)).or_default();
        mine.failures.push(now);
        if mine.failures.len() >= LOCK_AFTER {
            mine.failures.clear();
            mine.until = Some(now + LOCK_WINDOW);
            tracing::warn!("écran : trop d'échecs depuis {ip}, cette adresse attend 10 min");
        }
    }

    // --- Sessions ---

    /// La session de ce cookie.
    fn me(&self, cookie: &str) -> Option<Me> {
        self.sessions.lock().unwrap().get(&digest(cookie)).map(Session::me)
    }

    fn open(&self, claims: &ScreenClaims, key: (String, Usage), rp: &str) -> (String, Me) {
        let cookie = remote_keys::b64(&rand::random::<[u8; 32]>());
        let now = Instant::now();
        let session = Session {
            id: claims.nonce.clone(),
            account: claims.account.clone(),
            browser: claims.browser.clone(),
            person: claims.name.account.clone(),
            browser_name: claims.name.device.clone(),
            rights: claims.rights.clone(),
            ends: ends_of(claims),
            key,
            rp: rp.into(),
            kyber_user: kyber_name(),
            opened: now,
            beat: now,
            touched: now,
            renewed: now,
            doing: Doing::Nothing,
            token_until: 0,
            asked_out: None,
            closed: watch::channel(false).0,
        };
        let me = session.me();
        self.sessions.lock().unwrap().insert(digest(&cookie), session);
        (cookie, me)
    }

    fn with<T>(&self, id: &str, f: impl FnOnce(&mut Session) -> T) -> Option<T> {
        self.sessions.lock().unwrap().values_mut().find(|s| s.id == id).map(f)
    }

    /// Cette session vit-elle encore ?
    pub fn alive(&self, id: &str) -> bool {
        self.with(id, |_| ()).is_some()
    }

    /// Un jeton de Kyber neuf pour le bureau de cette session ; `None` : il n'est pas ouvert. Pendant qu'il
    /// se prépare, l'occupant d'avant est encore là : seul un bureau déjà ouvert sous ce nom continue.
    fn token(&self, s: &AppState, id: &str) -> Option<Value> {
        let secret = s.kyber.jwt_secret()?;
        let lifetime = crate::accounts::KYBER_TOKEN_LIFETIME;
        self.with(id, |x| {
            if !(x.doing == Doing::Desktop || (x.doing == Doing::Preparing && x.token_until > 0)) {
                return None;
            }
            x.token_until = now_secs() + lifetime as u64;
            Some(json!({ "token": crate::kyber_proxy::jwt(&secret, &x.kyber_user, lifetime), "user": x.kyber_user, "expires": lifetime }))
        })?
    }

    /// Coupe ce nom chez Kyber, et le lui fait refuser tant que son dernier jeton vaut.
    fn cut(&self, user: String, token_until: u64) {
        if token_until > 0 {
            self.cuts.lock().unwrap().insert(user, Cut { until: token_until + CLOCK_SKEW_SECS, done: false, tried: None });
        }
    }

    /// Le bureau, ou la place, est rendu et la session reste : ses connexions vers Kyber se ferment, le nom
    /// sous lequel elles étaient ouvertes ne sert plus, un neuf le remplace. Rend la session d'avant ; ce qui
    /// reste à couper suit dans [`release`].
    fn stand_down(&self, id: &str) -> Option<Me> {
        let (before, user, token_until) = self.with(id, |x| {
            let before = x.me();
            x.closed.send_replace(true);
            x.closed = watch::channel(false).0;
            (x.doing, x.asked_out) = (Doing::Nothing, None);
            (before, std::mem::replace(&mut x.kyber_user, kyber_name()), std::mem::take(&mut x.token_until))
        })?;
        self.cut(user, token_until);
        Some(before)
    }

    /// Ce nom chez Kyber ne sert plus : sa session d'écran l'a quitté.
    fn is_cut(&self, user: &str) -> bool {
        self.cuts.lock().unwrap().contains_key(user)
    }

    /// Le vérificateur des jetons d'écran, refait quand le rattachement change.
    fn verifier(&self, s: &AppState) -> Option<Arc<ScreenVerifier>> {
        let account = s.settings.lock().unwrap().account.clone();
        if !account.attached() {
            return None;
        }
        let pinned: Pinned = (account.relay.unwrap_or_default(), s.relay.id()?, account.keys);
        let mut v = self.verifier.lock().unwrap();
        // Le même tant que rien ne change : il retient les jetons déjà acceptés.
        if v.as_ref().is_none_or(|(p, _)| *p != pinned) {
            let made = Arc::new(ScreenVerifier::new(&pinned.0, &pinned.1, &pinned.2));
            *v = Some((pinned, made));
        }
        v.as_ref().map(|(_, v)| v.clone())
    }
}

impl Session {
    fn me(&self) -> Me {
        Me {
            id: self.id.clone(),
            account: self.account.clone(),
            person: self.person.clone(),
            browser: self.browser.clone(),
            browser_name: self.browser_name.clone(),
            rights: self.rights.clone(),
            kyber_user: self.kyber_user.clone(),
            on_screen: self.doing != Doing::Nothing,
            closed: self.closed.subscribe(),
        }
    }
}

// --- Ce qui permet d'ouvrir ----------------------------------------------------------

/// Une clé au moins ouvre l'écran (ou attend d'être confirmée) ?
pub fn has_keys(s: &AppState) -> bool {
    s.screens.keys.any(&s.accounts.remote_keys.all_ids())
}

/// Les comptes dont une clé confirmée ouvre l'écran, pour le nom du moment.
fn key_accounts(s: &AppState) -> Vec<String> {
    let Some(rp) = remote_keys::e2e_name(s) else { return Vec::new() };
    s.screens.keys.accounts(&rp, &s.accounts.remote_keys.ids(&rp))
}

/// L'écran a-t-il besoin du certificat de bout en bout ?
pub fn needs_certificate(s: &AppState) -> bool {
    has_keys(s) || s.screens.certificate_asked.lock().unwrap().is_some_and(|t| t.elapsed() < CERTIFICATE_ASKED)
}

/// L'écran s'ouvre-t-il de loin ? Sinon, le code et le texte du refus.
pub fn possible(s: &AppState) -> Result<(), (&'static str, Msg)> {
    if s.screens.keys.suspended().is_some() {
        return Err(("suspended", Msg::new("screen.suspended")));
    }
    let remote = s.settings.lock().unwrap().relay.remote_access;
    if !remote || !crate::accounts::web_login_available(s) {
        return Err(("off", Msg::new("screen.off")));
    }
    Ok(())
}

/// Les clés de ce compte qui ouvrent l'écran, pour ce nom.
fn keys_of(s: &AppState, account: &str, rp: &str) -> Vec<(String, Usage)> {
    let mut all: Vec<(String, Usage)> = s.screens.keys.ids_of(account, rp).into_iter().map(|id| (id, Usage::Screen)).collect();
    let mine = |id: &String| s.screens.keys.linked(id).is_some_and(|p| !p.is_nobody() && p.account == account);
    all.extend(s.accounts.remote_keys.ids(rp).into_iter().filter(mine).map(|id| (id, Usage::Admin)));
    all
}

/// Ce que la Station dit de son écran au relais : jamais qui s'en sert.
pub fn status(s: &AppState) -> ScreenStatus {
    let open = match possible(s) {
        Err((code, _)) => code,
        Ok(()) if !has_keys(s) => "no_key",
        Ok(()) if remote_keys::e2e_name(s).is_none() => "no_certificate",
        Ok(()) => "ready",
    };
    let (state, since, until) = match occupant(s, "", None) {
        Some(o) if o.lent => ("lent", Some(o.since), o.until),
        Some(o) => ("busy", Some(o.since), None),
        None => ("free", None, None),
    };
    ScreenStatus { open: open.into(), state: state.into(), since, until, accounts: Some(key_accounts(s)) }
}

// --- Qui s'en sert -------------------------------------------------------------------

/// Qui tient l'écran en ce moment. `id` change avec la session : un accord ne vaut que pour elle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occupant {
    pub id: String,
    pub name: String,
    pub since: u64,
    pub lent: bool,
    pub until: Option<u64>,
}

impl Occupant {
    fn view(&self) -> Value {
        json!({ "id": self.id, "name": self.name, "since": self.since, "lent": self.lent, "until": self.until })
    }
}

/// L'occupant que `me` (un nom chez Kyber, et sa place dans un partage) couperait en ouvrant le bureau.
fn occupant(s: &AppState, me: &str, seat: Option<&str>) -> Option<Occupant> {
    let id = |parts: &str| digest(parts)[..24].to_string();
    if let Some(loan) = s.lend.loan() {
        return Some(Occupant { id: id(&format!("prêt {}", loan.id)), name: loan.who.name.clone(), since: loan.since, lent: true, until: loan.until });
    }
    // Un bureau d'écran déjà coupé, que la Station finit de rendre, n'est plus à personne : la même personne
    // qui rouvre aussitôt ne se voit pas répondre qu'elle s'en sert.
    if let Some(live) = s.activity.live().filter(|l| !s.screens.is_cut(&l.user)) {
        if live.user == me {
            return None;
        }
        return Some(Occupant { id: id(&format!("session {} {} {}", live.user, live.device_id, live.started_at)), name: live.name, since: live.started_at, lent: false, until: None });
    }
    // Un partage ouvert depuis l'ordinateur : ouvrir le bureau l'arrête.
    let mut guests: Vec<_> = s.share.guests().into_iter().filter(|g| !g.pending && Some(g.id.as_str()) != seat).collect();
    if guests.is_empty() {
        return None;
    }
    guests.sort_by(|a, b| a.id.cmp(&b.id));
    let since = s.share.snapshot()?.opened_at;
    let (names, all): (Vec<String>, Vec<String>) = guests.into_iter().map(|g| (g.name, g.id)).unzip();
    let name = crate::i18n::list(crate::i18n::current(), &names);
    Some(Occupant { id: id(&format!("partage {}", all.join(" "))), name, since, lent: false, until: None })
}

/// Sa place dans un partage, si elle en a une.
fn seat_of(s: &AppState, me: &Me) -> Option<String> {
    s.screens.with(&me.id, |x| match &x.doing {
        Doing::Seat(guest, _) => Some(guest.clone()),
        _ => None,
    })?
}

/// Le bureau peut-il s'ouvrir maintenant ? `agreed` : l'occupant que la personne a accepté de couper.
pub fn may_take(s: &AppState, me: &Me, agreed: Option<&str>) -> Result<(), Response> {
    let Some(o) = occupant(s, &me.kyber_user, seat_of(s, me).as_deref()) else { return Ok(()) };
    if !o.lent && agreed == Some(o.id.as_str()) {
        return Ok(());
    }
    let (code, key) = if o.lent { ("lent", "screen.lent") } else { ("occupied", "screen.occupied") };
    let body = json!({ "error": Msg::new(key).with("name", o.name.as_str()).text(), "code": code, "occupant": o.view() });
    Err((StatusCode::CONFLICT, no_store(), Json(body)).into_response())
}

// --- Fin -----------------------------------------------------------------------------

/// Ferme cette session ici, sans rien attendre : elle n'existe plus, ses connexions tombent, et Kyber est
/// à prévenir. Le reste (l'écran, le son, sa place, Kyber) suit dans [`release`].
fn close(s: &AppState, id: &str, why: End) -> Option<Closed> {
    let session = {
        let mut all = s.screens.sessions.lock().unwrap();
        let cookie = all.iter().find(|(_, x)| x.id == id).map(|(c, _)| c.clone())?;
        let session = all.remove(&cookie)?;
        let mut ended = s.screens.ended.lock().unwrap();
        ended.retain(|_, (_, at)| at.elapsed() < ENDED_FOR);
        ended.insert(cookie, (why, Instant::now()));
        session
    };
    session.closed.send_replace(true);
    // Sa place aussi, tout de suite : son cookie d'invité ne sert plus.
    let guest = match &session.doing {
        Doing::Seat(guest, _) => s.share.remove(guest),
        _ => None,
    };
    tracing::info!("écran : session de {} finie ({})", session.browser_name, why.code());
    s.screens.cut(session.kyber_user.clone(), session.token_until);
    if !matches!(why, End::Left | End::Silent) {
        s.activity.event("info", Msg::new("events.screenEnded").with("name", session.me().device().name).with_msg("reason", why.msg()));
    }
    Some(Closed { me: session.me(), guest })
}

/// Une session fermée, et ce qu'il reste à rendre.
struct Closed {
    me: Me,
    guest: Option<crate::share::Guest>,
}

/// Ce que ces sessions tenaient est rendu, et Kyber les coupe ; chacune à part, un Kyber muet n'en retient aucune.
async fn release(s: &AppState, sessions: Vec<Closed>) {
    let mut tasks = tokio::task::JoinSet::new();
    for user in due_cuts(s) {
        let s = s.clone();
        tasks.spawn(async move { cut_one(&s, user).await });
    }
    for Closed { me, guest } in sessions {
        let s = s.clone();
        tasks.spawn(async move {
            if let Some(guest) = guest {
                crate::share_api::guest_removed(&s, &guest).await;
            }
            give_back(&s, &me).await;
        });
    }
    while tasks.join_next().await.is_some() {}
}

/// Finit cette session : fermée tout de suite ; son écran et son son rendus quand cette fonction rend la main.
/// Kyber est prévenu à part.
pub async fn end(s: &AppState, id: &str, why: End) {
    let Some(Closed { me, guest }) = close(s, id, why) else { return };
    release_soon(s, guest.map(|g| Closed { me: me.clone(), guest: Some(g) }).into_iter().collect());
    give_back(s, &me).await;
}

fn release_soon(s: &AppState, sessions: Vec<Closed>) {
    let s = s.clone();
    tokio::spawn(async move { release(&s, sessions).await });
}

/// Rend l'écran et le son, si c'est cette session qui les tient.
async fn give_back(s: &AppState, me: &Me) {
    if s.activity.live().is_some_and(|l| l.user == me.kyber_user)
        && let Err(e) = crate::api::end_stream(s, &me.kyber_user, Some(me.device().id), None).await
    {
        tracing::warn!("écran : fin de la session : {}", e.1);
    }
}

/// Les sessions finies que Kyber n'a pas encore coupées, à essayer maintenant ; et celles dont le refus se redit.
fn due_cuts(s: &AppState) -> Vec<String> {
    let now = now_secs();
    let mut cuts = s.screens.cuts.lock().unwrap();
    cuts.retain(|_, c| !(c.done && now >= c.until));
    cuts.iter_mut()
        .filter(|(_, c)| c.tried.is_none_or(|t| t.elapsed() >= if c.done { CUT_AGAIN } else { CUT_RETRY }))
        .map(|(user, c)| {
            // Noté avant l'appel : le même ordre ne part pas deux fois en même temps.
            c.tried = Some(Instant::now());
            user.clone()
        })
        .collect()
}

/// Secondes pendant lesquelles Kyber doit encore refuser ce nom, celui d'une session d'écran finie.
pub fn refused_for(s: &AppState, name: &str) -> u64 {
    s.screens.cuts.lock().unwrap().get(name).map_or(0, |c| c.until.saturating_sub(now_secs()))
}

async fn cut_one(s: &AppState, user: String) {
    // Rien n'écoute sur le port de Kyber : il ne sert personne, et le jeton échoit de lui-même.
    let done = crate::rights::cut_in_kyber(s, &user, crate::rights::BAN_SECONDS).await || matches!(crate::rights::who_is_there(s).await, crate::rights::There::Nobody);
    if let Some(c) = s.screens.cuts.lock().unwrap().get_mut(&user) {
        c.done = done;
        // Un essai qui a duré : le suivant attend son tour à partir d'ici.
        c.tried = Some(Instant::now());
    }
}

/// La session d'écran de ce navigateur finit (il ouvre Admin).
pub async fn leave(s: &AppState, headers: &HeaderMap) {
    if let Some(me) = cookie_of(headers, COOKIE).and_then(|c| s.screens.me(&c)) {
        end(s, &me.id, End::Left).await;
    }
}

/// Toutes les sessions finissent : toutes fermées d'abord, le reste ensuite et à part.
pub fn end_all(s: &AppState, why: End) {
    let ids: Vec<String> = s.screens.sessions.lock().unwrap().values().map(|x| x.id.clone()).collect();
    let closed: Vec<Closed> = ids.iter().filter_map(|id| close(s, id, why)).collect();
    release_soon(s, closed);
}

// --- Veille --------------------------------------------------------------------------

pub fn supervise(s: AppState) {
    tokio::spawn(async move {
        let mut swept: Option<Instant> = None;
        loop {
            tick(&s);
            renew_due(&s);
            if swept.is_none_or(|t| t.elapsed() >= RENEW_EVERY) {
                swept = Some(Instant::now());
                let s = s.clone();
                tokio::spawn(async move { sweep(&s).await });
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });
}

/// Une session de Kyber à ce nom que personne ne tient plus ici (Admin a redémarré) : à couper.
async fn sweep(s: &AppState) {
    let Some(there) = crate::rights::kyber_sessions(s).await else { return };
    let known: Vec<String> = s.screens.sessions.lock().unwrap().values().map(|x| x.kyber_user.clone()).collect();
    let until = now_secs() + crate::accounts::KYBER_TOKEN_LIFETIME as u64 + CLOCK_SKEW_SECS;
    let mut cuts = s.screens.cuts.lock().unwrap();
    for (user, _) in there {
        if user.starts_with(KYBER_USER) && !known.contains(&user) {
            cuts.entry(user).or_insert(Cut { until, done: false, tried: None });
        }
    }
}

/// Relit tout ce dont chaque session dépend, et finit celles qui ne valent plus : toutes fermées ici
/// d'abord, sans rien attendre ; Kyber et le reste suivent à part.
pub fn tick(s: &AppState) {
    release_soon(s, close_due(s));
}

fn close_due(s: &AppState) -> Vec<Closed> {
    let list: Vec<(String, Option<End>, bool)> = {
        let mut sessions = s.screens.sessions.lock().unwrap();
        let facts: Vec<_> = sessions
            .values_mut()
            .map(|x| {
                // Un droit échu s'en va à l'heure, sans attendre la réponse suivante du relais.
                let over: Vec<Right> = x.ends.extract_if(.., |(_, end)| *end <= Instant::now()).map(|(r, _)| r).collect();
                if !over.is_empty() {
                    x.rights = x.rights.iter().filter(|r| !over.contains(r)).collect();
                }
                let right = still(&x.doing, &x.rights).err();
                let holds = (x.doing == Doing::Desktop).then(|| (x.kyber_user.clone(), x.asked_out));
                (x.id.clone(), x.account.clone(), x.browser.clone(), x.key.clone(), x.rp.clone(), x.opened.elapsed(), x.touched.elapsed(), x.beat.elapsed(), x.renewed.elapsed(), holds, right)
            })
            .collect();
        drop(sessions);
        let live = s.activity.live();
        let possible = possible(s).map_err(|(code, _)| code);
        let name = remote_keys::e2e_name(s);
        facts
            .into_iter()
            .map(|(id, account, browser, key, rp, opened, touched, beat, renewed, holds, right)| {
                let why = match possible {
                    Err("suspended") => Some(End::Suspended),
                    Err(_) => Some(End::Here),
                    Ok(()) if s.accounts.account_blocked(&account).is_some() || s.screens.keys.browser_blocked(&browser, &account) => Some(End::Here),
                    Ok(()) if !keys_of(s, &account, &rp).contains(&key) => Some(End::Here),
                    // Un autre nom : un autre relais, ou une autre zone.
                    Ok(()) if name.as_ref().is_some_and(|n| *n != rp) => Some(End::Here),
                    // Un autre appareil a pris la main et tient l'écran.
                    Ok(()) if holds.as_ref().is_some_and(|(me, _)| live.as_ref().is_some_and(|l| l.user != *me)) => Some(End::Replaced),
                    Ok(()) if right.is_some() => right,
                    Ok(()) if opened >= LONGEST => Some(End::TooLong),
                    Ok(()) if touched >= IDLE => Some(End::Idle),
                    Ok(()) if beat >= SILENT => Some(End::Silent),
                    Ok(()) if renewed >= RENEW_WITHIN => Some(End::RelayLost),
                    Ok(()) => None,
                };
                let over = holds.filter(|_| why.is_none()).is_some_and(|(_, asked)| over(s, live.as_ref(), &id, asked));
                (id, why, over)
            })
            .collect()
    };
    let gone = |(id, why, over): (String, Option<End>, bool)| match why {
        Some(why) => close(s, &id, why),
        None if over => s.screens.stand_down(&id).map(|me| Closed { me, guest: None }),
        None => None,
    };
    list.into_iter().filter_map(gone).collect()
}

/// Le bureau que cette session tenait est-il fini sans qu'elle l'ait rendu ? Admin ne la voit plus en
/// session (l'onglet s'est tu), ou on lui demande de finir depuis [`LEAVE_WITHIN`].
fn over(s: &AppState, live: Option<&crate::activity::Live>, id: &str, asked: Option<Instant>) -> bool {
    let Some(live) = live else { return true };
    if live.end_requested != asked.is_some() {
        s.screens.with(id, |x| x.asked_out = live.end_requested.then(Instant::now));
    }
    live.end_requested && asked.is_some_and(|t| t.elapsed() >= LEAVE_WITHIN)
}

/// Redemande au relais, toutes les 30 secondes et en une fois, si chaque accès vaut encore.
fn renew_due(s: &AppState) {
    if s.screens.sessions.lock().unwrap().is_empty() {
        return;
    }
    {
        let mut r = s.screens.renewing.lock().unwrap();
        if r.0 || r.1.is_some_and(|t| t.elapsed() < RENEW_EVERY) {
            return;
        }
        *r = (true, Some(Instant::now()));
    }
    let s = s.clone();
    tokio::spawn(async move {
        renew(&s).await;
        s.screens.renewing.lock().unwrap().0 = false;
    });
}

/// Le relais dit que quelque chose a changé pour ce compte : la demande suivante part tout de suite.
pub fn check_now(s: &AppState, account: Option<&str>) {
    let mine = s.screens.sessions.lock().unwrap().values().any(|x| account.is_none_or(|a| x.account == a));
    if mine {
        s.screens.renewing.lock().unwrap().1 = None;
        renew_due(s);
    }
}

async fn renew(s: &AppState) {
    let Some(agent) = s.relay.agent() else { return };
    let asked: Vec<ScreenAsk> = s.screens.sessions.lock().unwrap().values().map(|x| ScreenAsk { id: x.id.clone(), account: x.account.clone(), browser: x.browser.clone() }).collect();
    match agent.screen_renew(asked.clone()).await {
        Ok(answers) => {
            for ask in asked {
                let answer = answers.iter().find(|a| a.id == ask.id);
                if answer.is_some_and(|a| a.token.is_none() && a.why.as_deref() == Some(SIGNED_OUT)) {
                    end(s, &ask.id, End::SignedOut).await;
                    continue;
                }
                renewed(s, &ask, answer.and_then(|a| a.token.as_deref())).await;
            }
        }
        // Sans réponse : la veille finit la session si cela dure.
        Err(e) => tracing::info!("écran : accès pas revérifiés au relais ({e})"),
    }
}

/// La réponse du relais pour une session : un jeton « continuer », ou rien.
async fn renewed(s: &AppState, ask: &ScreenAsk, token: Option<&str>) {
    let Some(token) = token else { return end(s, &ask.id, End::Revoked).await };
    let Some(verifier) = s.screens.verifier(s) else { return end(s, &ask.id, End::Here).await };
    match verifier.verify(token, Aim::Continue, &ask.id, now_secs()) {
        Ok(c) if c.account == ask.account && c.browser == ask.browser => {
            let keep = s.screens.with(&ask.id, |x| {
                x.renewed = Instant::now();
                (x.rights, x.ends) = (c.rights.clone(), ends_of(&c));
                still(&x.doing, &x.rights)
            });
            if let Some(Err(why)) = keep {
                end(s, &ask.id, why).await;
            }
        }
        // Un jeton qui n'est pas pour cette session : comme pas de réponse.
        other => tracing::warn!("écran : jeton « continuer » refusé ({})", other.err().map_or("autre", AccessError::code)),
    }
}

/// Ce qu'elle fait lui est-il encore permis ?
fn still(doing: &Doing, rights: &Rights) -> Result<(), End> {
    match doing {
        Doing::Nothing if rights.is_empty() => Err(End::Revoked),
        Doing::Nothing => Ok(()),
        Doing::Preparing | Doing::Desktop if rights.has(Right::Session) => Ok(()),
        Doing::Preparing | Doing::Desktop if rights.has(Right::View) => Err(End::WatchOnly),
        Doing::Seat(_, right) if allows(rights, *right) => Ok(()),
        Doing::Preparing | Doing::Desktop | Doing::Seat(..) => Err(End::Revoked),
    }
}

/// « Ouvrir le bureau » permet aussi de regarder.
fn allows(rights: &Rights, right: Right) -> bool {
    rights.has(right) || (right == Right::View && rights.has(Right::Session))
}

// --- La garde ------------------------------------------------------------------------

/// Les routes de l'écran : elles ne lisent que ses cookies.
pub fn is_screen_path(path: &str) -> bool {
    path == "/api/login/ecran" || path.starts_with("/api/login/ecran/") || path == "/api/ecran" || path.starts_with("/api/ecran/")
}

/// Ce qu'une session d'écran ouvre en plus de ses routes : la page, ses fichiers, Kyber, et sa place dans un
/// partage (le secret de l'invité fait le reste). Rejoindre avec un code et Admin restent à la garde commune.
pub fn is_page_path(path: &str, class: crate::relay::Class) -> bool {
    match class {
        crate::relay::Class::Kyber => true,
        crate::relay::Class::Guest => !path.starts_with("/api/") || matches!(path, "/api/share/beat" | "/api/share/quality" | "/api/share/leave" | "/api/share/watch/display"),
        _ => false,
    }
}

/// La page de l'écran dans son mode : elle ne garde rien dans le navigateur (`server/web/src/lib/kept.ts`), et
/// doit le savoir avant de lire quoi que ce soit.
pub const PAGE: &str = "/link/?ecran";

/// `GET /link/` sans ce mode, avec une session d'écran (l'adresse tapée, un favori) : il faut y mener.
pub fn wants_mode(method: &Method, uri: &axum::http::Uri) -> bool {
    *method == Method::GET && matches!(uri.path(), "/link" | "/link/") && !uri.query().is_some_and(|q| q.split('&').any(|p| p == "ecran" || p.starts_with("ecran=")))
}

/// Ce navigateur avait une session d'écran, finie depuis peu : la page et ses fichiers restent, pour dire
/// pourquoi elle est finie quand on recharge l'onglet. Rien d'autre.
pub fn just_ended(s: &AppState, method: &Method, kind: Option<StreamKind>, headers: &HeaderMap) -> bool {
    let Some(cookie) = cookie_of(headers, COOKIE).filter(|_| kind == Some(StreamKind::BrowserTls) && matches!(*method, Method::GET | Method::HEAD)) else { return false };
    s.screens.ended.lock().unwrap().get(&digest(&cookie)).is_some_and(|(_, at)| at.elapsed() < ENDED_FOR)
}

/// La session d'écran de cette requête, si elle arrive de bout en bout, depuis sa propre page.
pub fn session_of(s: &AppState, method: &Method, kind: Option<StreamKind>, headers: &HeaderMap) -> Option<Me> {
    if kind != Some(StreamKind::BrowserTls) {
        return None;
    }
    let me = cookie_of(headers, COOKIE).and_then(|c| s.screens.me(&c))?;
    let name = remote_keys::e2e_name(s)?;
    (host_is(headers, &name) && own_page(method, headers, &name)).then_some(me)
}

fn host_is(headers: &HeaderMap, name: &str) -> bool {
    headers.get(header::HOST).and_then(|h| h.to_str().ok()).is_some_and(|h| h.trim().eq_ignore_ascii_case(name))
}

/// Écrire et ouvrir un WebSocket demandent l'origine exacte de la Station ; lire, au moins de ne pas en
/// donner une autre. `Sec-Fetch-Site`, quand le navigateur le dit, doit le confirmer.
fn own_page(method: &Method, headers: &HeaderMap, name: &str) -> bool {
    let acts = !matches!(*method, Method::GET | Method::HEAD) || headers.contains_key(header::UPGRADE);
    let origin = headers.get(header::ORIGIN).map(|o| o.as_bytes() == format!("https://{name}").as_bytes());
    let site = headers.get("sec-fetch-site").map(|v| v.as_bytes());
    match (acts, origin) {
        (_, Some(false)) | (true, None) => false,
        (true, _) => matches!(site, None | Some(b"same-origin")),
        // Une navigation (l'onglet qui s'ouvre ou se recharge) vient de nulle part ou d'un autre site.
        (false, _) => true,
    }
}

// --- Ouvrir : `/api/login/ecran` --------------------------------------------------------

fn no_store() -> [(header::HeaderName, &'static str); 2] {
    [(header::CACHE_CONTROL, "no-store"), (header::REFERRER_POLICY, "no-referrer")]
}

fn refuse(status: StatusCode, code: &str, msg: Msg) -> Response {
    (status, no_store(), Json(json!({ "error": msg.text(), "code": code }))).into_response()
}

fn refused(r: Refusal) -> Response {
    let key = match r {
        Refusal::Expired => "screen.expired",
        Refusal::NoKey => "screen.noKey",
        Refusal::NotConfirmed => "screen.notConfirmed",
        Refusal::WrongPath => "screen.wrongPath",
        Refusal::NotSaved => "remoteKey.notSaved",
        Refusal::Invalid | Refusal::Full => "screen.badKey",
    };
    refuse(r.status(), r.code(), Msg::new(key))
}

fn set(name: &str, value: &str, same_site: &str, seconds: u64) -> String {
    format!("{name}={value}; Path=/; Secure; HttpOnly; SameSite={same_site}; Max-Age={seconds}")
}

fn unset(name: &str) -> String {
    set(name, "", "Strict", 0)
}

/// La Station, jointe de bout en bout sur son nom, et l'ouverture possible.
fn here(s: &AppState, via: Option<&Via>, headers: &HeaderMap) -> Result<Rp, Response> {
    let rp = remote_keys::e2e_rp(s, via, headers).map_err(refused)?;
    possible(s).map_err(|(code, msg)| refuse(StatusCode::FORBIDDEN, code, msg))?;
    Ok(rp)
}

#[derive(Deserialize)]
pub struct StartQuery {
    #[serde(default)]
    lang: Option<String>,
}

/// La page du relais qui liste les ordinateurs : « Recommencer ».
fn computers_url(s: &AppState) -> Option<String> {
    let relay = s.settings.lock().unwrap().account.relay.clone()?;
    crate::accounts::console_url(&relay).map(|c| format!("{c}/ordinateurs"))
}

/// `GET /api/login/ecran/start` : le départ, depuis le relais. Tire le `nonce` de ce navigateur et y retourne.
pub async fn start(State(s): State<AppState>, via: Option<axum::Extension<Via>>, headers: HeaderMap, axum::extract::Query(q): axum::extract::Query<StartQuery>) -> Response {
    let rp = match here(&s, via.as_deref(), &headers) {
        Ok(rp) => rp,
        Err(_) => return page(&s, Some(possible(&s).err().map_or(Msg::new("screen.wrongPath"), |(_, m)| m))),
    };
    let relay = s.settings.lock().unwrap().account.relay.clone().unwrap_or_default();
    let (Some(console), Some(station)) = (crate::accounts::console_url(&relay), s.relay.id()) else {
        return page(&s, Some(Msg::new("screen.off")));
    };
    let (nonce, cookie) = s.screens.new_nonce(now_secs());
    let lang = if q.lang.as_deref() == Some("en") { "en" } else { "fr" };
    let url = format!("{console}/ouvrir-ecran?station={station}&nonce={nonce}&retour={}&lang={lang}", crate::accounts::pct(&rp.origin));
    let res = (StatusCode::SEE_OTHER, no_store(), [(header::LOCATION, url)]).into_response();
    // `Lax` : le retour est une navigation depuis le relais, peut-être sur un autre domaine.
    with_cookies(res, vec![set(NONCE_COOKIE, &cookie, "Lax", OPENING_SECS)])
}

/// `GET /api/login/ecran` : le retour. Le jeton est dans le fragment ; la page l'ôte de l'adresse et l'envoie.
pub async fn return_page(State(s): State<AppState>, via: Option<axum::Extension<Via>>, headers: HeaderMap) -> Response {
    match here(&s, via.as_deref(), &headers) {
        Ok(_) => page(&s, None),
        Err(_) => page(&s, Some(possible(&s).err().map_or(Msg::new("screen.wrongPath"), |(_, m)| m))),
    }
}

#[derive(Deserialize)]
pub struct TokenBody {
    #[serde(default)]
    token: String,
}

/// `POST /api/login/ecran {token}` : vérifie le jeton d'écran, puis demande la clé (les options de la passkey).
pub async fn begin(State(s): State<AppState>, ConnectInfo(peer): ConnectInfo<SocketAddr>, via: Option<axum::Extension<Via>>, headers: HeaderMap, Json(body): Json<TokenBody>) -> Response {
    let rp = match here(&s, via.as_deref(), &headers) {
        Ok(rp) => rp,
        Err(r) => return r,
    };
    if !own_page(&Method::POST, &headers, &rp.id) {
        return refuse(StatusCode::FORBIDDEN, "origin", Msg::new("screen.expired"));
    }
    if let Some(wait) = s.screens.locked(peer.ip()) {
        return too_many(wait);
    }
    let now = now_secs();
    let clear = || vec![unset(NONCE_COOKIE)];
    let Some(nonce) = cookie_of(&headers, NONCE_COOKIE).and_then(|c| s.screens.nonce_of(&c, now)) else {
        return with_cookies(refused(Refusal::Expired), clear());
    };
    let Some(verifier) = s.screens.verifier(&s) else { return refuse(StatusCode::FORBIDDEN, "off", Msg::new("screen.off")) };
    let claims = match verifier.verify(&body.token, Aim::Open, &nonce, now) {
        Ok(c) => c,
        Err(e) => {
            tracing::info!("écran : jeton refusé ({e})");
            // L'heure de cet ordinateur est fausse : ce n'est pas un essai au hasard.
            if matches!(e, AccessError::NotYetValid | AccessError::Expired) {
                let skewed = verifier.clock_offset(&body.token, now).is_some_and(|o| o.unsigned_abs() > CLOCK_SKEW_SECS);
                if let Some(ahead) = verifier.clock_offset(&body.token, now).filter(|a| *a > CLOCK_SKEW_SECS as i64) {
                    crate::accounts::clock_behind(&s, ahead);
                }
                let r = if skewed { refuse(StatusCode::FORBIDDEN, "clock", Msg::new("screen.clock")) } else { refused(Refusal::Expired) };
                return with_cookies(r, clear());
            }
            s.screens.strike(peer.ip());
            return with_cookies(refused(Refusal::Expired), clear());
        }
    };
    if s.accounts.is_blocked(&claims.account, &claims.browser) || s.screens.keys.browser_blocked(&claims.browser, &claims.account) {
        return with_cookies(refuse(StatusCode::FORBIDDEN, "blocked", Msg::new("screen.blocked")), clear());
    }
    if claims.rights.is_empty() {
        return with_cookies(refuse(StatusCode::FORBIDDEN, "no_right", Msg::new("screen.endRevoked")), clear());
    }
    let ids: Vec<String> = keys_of(&s, &claims.account, &rp.id).into_iter().map(|(id, _)| id).collect();
    let challenge: [u8; 32] = rand::random();
    let options = match remote_keys::request_options(&rp.id, &challenge, &ids) {
        Ok(o) => o,
        Err(_) if s.screens.keys.waits(&claims.account) => return with_cookies(refused(Refusal::NotConfirmed), clear()),
        Err(r) => return with_cookies(refused(r), clear()),
    };
    let id = remote_keys::token();
    {
        let mut openings = s.screens.openings.lock().unwrap();
        openings.retain(|_, o| o.until > Instant::now());
        // La plus ancienne laisse sa place : celle de ce compte d'abord.
        let oldest = |m: &HashMap<String, Opening>, account: Option<&str>| {
            m.iter().filter(|(_, o)| account.is_none_or(|a| o.claims.account == a)).min_by_key(|(_, o)| o.until).map(|(k, _)| k.clone())
        };
        while openings.values().filter(|o| o.claims.account == claims.account).count() >= MAX_OPENINGS_PER_ACCOUNT {
            let old = oldest(&openings, Some(&claims.account)).expect("au moins une");
            openings.remove(&old);
        }
        while openings.len() >= MAX_OPENINGS {
            let old = oldest(&openings, None).expect("au moins une");
            openings.remove(&old);
        }
        openings.insert(digest(&id), Opening { until: Instant::now() + KEY_WITHIN, challenge, tries: 0, claims });
    }
    let mut cookies = clear();
    cookies.push(set(OPENING_COOKIE, &id, "Strict", KEY_WITHIN.as_secs()));
    with_cookies((no_store(), Json(options)).into_response(), cookies)
}

fn too_many(wait: Duration) -> Response {
    let seconds = wait.as_secs().max(1);
    let mut r = refuse(StatusCode::TOO_MANY_REQUESTS, "too_many", Msg::new("screen.tooMany").with("minutes", seconds.div_ceil(60)));
    r.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from(seconds));
    r
}

/// `POST /api/login/ecran/cle {id, client_data, authenticator, signature, user}` : la clé vérifiée, la session
/// d'écran s'ouvre, et celle d'Admin de ce navigateur se ferme.
pub async fn finish(State(s): State<AppState>, ConnectInfo(peer): ConnectInfo<SocketAddr>, via: Option<axum::Extension<Via>>, admin: Option<axum::Extension<AdminOfBrowser>>, headers: HeaderMap, Json(body): Json<LoginBody>) -> Response {
    let rp = match here(&s, via.as_deref(), &headers) {
        Ok(rp) => rp,
        Err(r) => return r,
    };
    if !own_page(&Method::POST, &headers, &rp.id) {
        return refuse(StatusCode::FORBIDDEN, "origin", Msg::new("screen.expired"));
    }
    if let Some(wait) = s.screens.locked(peer.ip()) {
        return too_many(wait);
    }
    let gone = || with_cookies(refused(Refusal::Expired), vec![unset(OPENING_COOKIE)]);
    let Some(id) = cookie_of(&headers, OPENING_COOKIE).map(|c| digest(&c)) else { return gone() };
    // L'essai se compte avant de vérifier : des réponses simultanées ne dépassent pas la limite.
    let (challenge, claims) = {
        let mut openings = s.screens.openings.lock().unwrap();
        let Some(o) = openings.get_mut(&id).filter(|o| o.until > Instant::now() && o.tries < KEY_TRIES) else { return gone() };
        o.tries += 1;
        (o.challenge, o.claims.clone())
    };
    let checked = body.assertion().ok_or(Refusal::Invalid).and_then(|a| {
        let key = remote_keys::b64(&a.credential);
        let usage = keys_of(&s, &claims.account, &rp.id).into_iter().find(|(k, _)| *k == key).map(|(_, u)| u).ok_or(Refusal::Invalid)?;
        match usage {
            Usage::Admin => {
                s.accounts.remote_keys.check(&key, &rp, &challenge, &a)?;
            }
            Usage::Screen => {
                let person = crate::screen_keys::Person { account: claims.account.clone(), name: String::new() };
                let user = s.accounts.remote_keys.user_bytes(Some(&person), Usage::Screen);
                s.screens.keys.check(&key, &claims.account, &rp.id, |k| remote_keys::verify(k, &rp, &challenge, &user, &a)).unwrap_or(Err(Refusal::Invalid))?;
            }
        }
        Ok((key, usage))
    });
    let key = match checked {
        Ok(k) => k,
        Err(r) => {
            tracing::warn!("écran : clé refusée ({})", r.code());
            if r == Refusal::Invalid {
                s.screens.strike(peer.ip());
            }
            return refused(r);
        }
    };
    // Une ouverture, une session : la première bonne réponse la prend.
    if s.screens.openings.lock().unwrap().remove(&id).is_none() {
        return gone();
    }
    // Ce navigateur n'a plus ni Admin, ni une autre session d'écran.
    if let Some(axum::Extension(AdminOfBrowser(token))) = admin {
        s.auth.close_session(&token);
    }
    leave(&s, &headers).await;
    make_room(&s, &claims.account).await;
    let new = s.screens.keys.note_browser(&claims.browser, &claims.account, &claims.name.account, &claims.name.device);
    let (cookie, me) = s.screens.open(&claims, key, &rp.id);
    tracing::info!("écran : session ouverte pour {}", me.browser_name);
    let event = if new { "events.screenOpenedNew" } else { "events.screenOpened" };
    s.activity.event("info", Msg::new(event).with("name", me.device().name));
    if let Some(agent) = s.relay.agent() {
        agent.screen_opened(ScreenAsk { id: me.id.clone(), account: me.account.clone(), browser: me.browser.clone() });
    }
    let cookies = vec![unset(OPENING_COOKIE), format!("{}=; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=0", crate::auth::REMOTE_COOKIE), set(COOKIE, &cookie, "Strict", LONGEST.as_secs())];
    with_cookies((no_store(), Json(json!({ "ok": true }))).into_response(), cookies)
}

/// La session d'Admin à distance que ce navigateur avait : posée par la garde, qui la retire de la requête.
#[derive(Clone)]
pub struct AdminOfBrowser(pub String);

/// Une session de plus : les plus anciennes de ce compte finissent, puis celles de tous.
async fn make_room(s: &AppState, account: &str) {
    loop {
        let old = {
            let all = s.screens.sessions.lock().unwrap();
            let mine: Vec<&Session> = all.values().filter(|x| x.account == account).collect();
            let among = if mine.len() >= MAX_SESSIONS_PER_ACCOUNT { mine } else if all.len() >= MAX_SESSIONS { all.values().collect() } else { return };
            among.into_iter().min_by_key(|x| x.beat).map(|x| x.id.clone())
        };
        let Some(id) = old else { return };
        end(s, &id, End::Replaced).await;
    }
}

// --- La session : `/api/ecran` ----------------------------------------------------------

/// La session qui appelle, ou pourquoi elle n'est plus là.
fn mine(s: &AppState, me: Option<axum::Extension<Me>>, headers: &HeaderMap) -> Result<Me, Response> {
    // Posée par la garde seule, qui a tout vérifié ; elle a pu finir depuis.
    if let Some(axum::Extension(me)) = me
        && s.screens.alive(&me.id)
    {
        return Ok(me);
    }
    let why = cookie_of(headers, COOKIE).and_then(|c| s.screens.ended.lock().unwrap().get(&digest(&c)).map(|(e, _)| *e));
    let (code, msg) = why.map_or(("ended", Msg::new("screen.end")), |e| (e.code(), e.msg()));
    // De quoi rouvrir : « Vos ordinateurs », chez le relais.
    let body = json!({ "error": msg.text(), "code": code, "again": computers_url(s) });
    Err(with_cookies((StatusCode::UNAUTHORIZED, no_store(), Json(body)).into_response(), vec![unset(COOKIE)]))
}

/// `GET /api/ecran/session` : à qui elle est, ce qu'elle permet, et qui tient l'écran.
pub async fn session(State(s): State<AppState>, me: Option<axum::Extension<Me>>, headers: HeaderMap) -> Response {
    let me = match mine(&s, me, &headers) {
        Ok(me) => me,
        Err(r) => return r,
    };
    let (left, idle) = s.screens.with(&me.id, |x| (LONGEST.saturating_sub(x.opened.elapsed()).as_secs(), x.touched.elapsed().as_secs())).unwrap_or_default();
    let body = json!({
        "computer": crate::system::computer_name(),
        "person": me.person,
        "device": me.device().id,
        "rights": me.rights,
        "occupant": occupant(&s, &me.kyber_user, seat_of(&s, &me).as_deref()).map(|o| o.view()),
        "share_open": s.share.is_open(),
        "left": left,
        "idle_after": IDLE.as_secs(),
        // Depuis quand la personne n'a rien touché : la page rechargée repart de là.
        "idle": idle,
    });
    (no_store(), Json(body)).into_response()
}

/// `DELETE /api/ecran/session` : quitter. Le cookie et tout ce que la session tenait partent.
pub async fn quit(State(s): State<AppState>, me: Option<axum::Extension<Me>>, headers: HeaderMap) -> Response {
    match mine(&s, me, &headers) {
        Ok(me) => {
            end(&s, &me.id, End::Left).await;
            with_cookies((no_store(), Json(json!({ "ok": true }))).into_response(), vec![unset(COOKIE)])
        }
        Err(r) => r,
    }
}

fn right_or_refuse(me: &Me, right: Right) -> Result<(), Response> {
    if allows(&me.rights, right) { Ok(()) } else { Err(crate::accounts::Denied::Right(right).response()) }
}

/// Rend la place que la session avait dans un partage ; ses connexions vers Kyber tombent avec elle.
async fn give_seat_back(s: &AppState, me: &Me) {
    let seat = s.screens.with(&me.id, |x| match std::mem::replace(&mut x.doing, Doing::Nothing) {
        Doing::Seat(guest, _) => Some(guest),
        other => {
            x.doing = other;
            None
        }
    });
    if let Some(Some(guest)) = seat {
        s.screens.stand_down(&me.id);
        let _ = crate::share_api::remove_guest(s, &guest).await;
    }
}

/// Ce que la Station présente à Kyber pour cette session, à la place de la page : le jeton du moment, du
/// bureau ou de sa place dans un partage. `None` : elle n'a ni l'un ni l'autre.
pub fn kyber_token(s: &AppState, me: &Me) -> Option<String> {
    match seat_of(s, me) {
        Some(guest) => crate::share_api::token_of(s, &guest),
        None => s.screens.token(s, &me.id)?["token"].as_str().map(str::to_owned),
    }
}

/// `POST /api/ecran/prepare` : le bureau, comme `POST /api/stream/prepare`. `replace` : l'occupant
/// (`occupant.id`) que la personne accepte de couper ; un autre depuis : `409 occupied` de nouveau.
pub async fn prepare(State(s): State<AppState>, ConnectInfo(peer): ConnectInfo<SocketAddr>, me: Option<axum::Extension<Me>>, via: Option<axum::Extension<Via>>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let me = match mine(&s, me, &headers) {
        Ok(me) => me,
        Err(r) => return r,
    };
    let agreed = body["replace"].as_str().map(str::to_owned);
    if let Err(r) = right_or_refuse(&me, Right::Session).and_then(|()| may_take(&s, &me, agreed.as_deref())) {
        return r;
    }
    give_seat_back(&s, &me).await;
    // Ouvrir n'est pas un geste sur l'écran : les 30 minutes sans rien toucher continuent. La session est
    // relue : son nom chez Kyber a pu changer avec la place rendue.
    let started = s.screens.with(&me.id, |x| {
        (x.doing, x.beat) = (Doing::Preparing, Instant::now());
        x.me()
    });
    let Some(me) = started else { return refuse(StatusCode::UNAUTHORIZED, "ended", Msg::new("screen.end")) };
    let answer = crate::api::prepare_screen(&s, peer, headers, via, &me, agreed.as_deref(), body).await;
    // Finie, ou le bureau rendu, pendant la préparation : ce qui vient d'être préparé est rendu.
    if s.screens.with(&me.id, |x| x.kyber_user == me.kyber_user && x.doing != Doing::Nothing) != Some(true) {
        give_back(&s, &me).await;
        let status = if s.screens.alive(&me.id) { StatusCode::CONFLICT } else { StatusCode::UNAUTHORIZED };
        return refuse(status, "ended", Msg::new("screen.end"));
    }
    // Quelqu'un a pu prendre la main au dernier moment : le bureau n'est à elle que si Admin l'y voit.
    let holds = s.activity.live().is_some_and(|l| l.user == me.kyber_user)
        && s.screens.with(&me.id, |x| {
            let same = x.kyber_user == me.kyber_user && x.doing != Doing::Nothing;
            if same {
                (x.doing, x.beat) = (Doing::Desktop, Instant::now());
            }
            same
        }) == Some(true);
    if !holds {
        // Même si la préparation a réussi : rien d'elle ne reste ouvert, ni celui d'avant.
        give_desk_back(&s, &me).await;
        return answer.err().unwrap_or_else(|| refuse(StatusCode::CONFLICT, "replaced", Msg::new("screen.endReplaced")));
    }
    match answer {
        Ok(mut v) => match s.screens.token(&s, &me.id) {
            Some(token) => {
                v["kyber_token"] = token;
                (no_store(), Json(v)).into_response()
            }
            None => {
                give_desk_back(&s, &me).await;
                refuse(StatusCode::SERVICE_UNAVAILABLE, "unavailable", Msg::new("api.noTokenKey"))
            }
        },
        Err(r) => r,
    }
}

/// Le bureau est rendu, la session reste : connexions fermées d'abord, puis l'écran et le son, et Kyber à part.
async fn give_desk_back(s: &AppState, me: &Me) {
    s.screens.stand_down(&me.id);
    release_soon(s, Vec::new());
    give_back(s, me).await;
}

#[derive(Deserialize, Default)]
struct BeatBody {
    /// Depuis quand la personne n'a rien touché dans la page (docs/sessions-inactives.md).
    #[serde(default, deserialize_with = "crate::idle::lenient")]
    idle: Option<crate::idle::Report>,
}

/// `POST /api/ecran/beat` : l'onglet vit. Avec le bureau ouvert, la réponse est celle de
/// `POST /api/stream/heartbeat`, avec un jeton de Kyber neuf.
pub async fn beat(State(s): State<AppState>, me: Option<axum::Extension<Me>>, via: Option<axum::Extension<Via>>, headers: HeaderMap, body: Bytes) -> Response {
    let me = match mine(&s, me, &headers) {
        Ok(me) => me,
        Err(r) => return r,
    };
    let said: BeatBody = serde_json::from_slice(&body).unwrap_or_default();
    let desktop = s.screens.with(&me.id, |x| {
        let now = Instant::now();
        x.beat = now;
        if let Some(at) = said.idle.and_then(|i| now.checked_sub(Duration::from_millis(i.ms))) {
            x.touched = x.touched.max(at);
        }
        x.doing == Doing::Desktop
    });
    let mut answer = json!({});
    if desktop == Some(true) {
        answer = crate::api::beat_stream(&s, &me.kyber_user, Some(me.device().id), via.map(|v| v.0), &body);
        if let Some(token) = s.screens.token(&s, &me.id) {
            answer["kyber_token"] = token;
        }
    }
    answer["rights"] = json!(me.rights);
    answer["idle_in"] = json!(s.screens.with(&me.id, |x| IDLE.saturating_sub(x.touched.elapsed()).as_secs()));
    (no_store(), Json(answer)).into_response()
}

/// `POST /api/ecran/end` : le bureau, ou la place dans un partage, est rendu ; la session reste, pour rouvrir.
pub async fn stop(State(s): State<AppState>, me: Option<axum::Extension<Me>>, headers: HeaderMap, body: Bytes) -> Response {
    let me = match mine(&s, me, &headers) {
        Ok(me) => me,
        Err(r) => return r,
    };
    give_seat_back(&s, &me).await;
    // Ses connexions d'abord : la page ne tient plus rien, même si Kyber ne répond pas.
    s.screens.stand_down(&me.id);
    release_soon(&s, Vec::new());
    let latency = serde_json::from_slice::<Value>(&body).ok().and_then(|v| v["latency_ms"].as_f64());
    match crate::api::end_stream(&s, &me.kyber_user, Some(me.device().id), latency).await {
        Ok(v) => (no_store(), Json(v)).into_response(),
        Err(e) => e.into_response(),
    }
}

/// `POST /api/ecran/watch` : regarder, comme `POST /api/share/watch`.
pub async fn watch_screen(state: State<AppState>, me: Option<axum::Extension<Me>>, via: Option<axum::Extension<Via>>, headers: HeaderMap, body: Bytes) -> Response {
    sit(state, me, via, headers, body, Right::View).await
}

/// `POST /api/ecran/join` : rejoindre le partage ouvert, sans code.
pub async fn join(state: State<AppState>, me: Option<axum::Extension<Me>>, via: Option<axum::Extension<Via>>, headers: HeaderMap, body: Bytes) -> Response {
    sit(state, me, via, headers, body, Right::Share).await
}

async fn sit(State(s): State<AppState>, me: Option<axum::Extension<Me>>, via: Option<axum::Extension<Via>>, headers: HeaderMap, body: Bytes, right: Right) -> Response {
    let me = match mine(&s, me, &headers) {
        Ok(me) => me,
        Err(r) => return r,
    };
    if let Err(r) = right_or_refuse(&me, right) {
        return r;
    }
    if s.screens.with(&me.id, |x| matches!(x.doing, Doing::Preparing | Doing::Desktop)) == Some(true) {
        return refuse(StatusCode::CONFLICT, "desktop", Msg::new("screen.occupied").with("name", me.person.as_str()));
    }
    give_seat_back(&s, &me).await;
    let who = crate::share_api::Seated { name: me.person.clone(), device: me.device().id, label: me.device().name };
    let seated = match right {
        Right::View => crate::share_api::watch_as(&s, who, via.map(|v| v.0), &body).await,
        _ => crate::share_api::join_as(&s, who, via.map(|v| v.0), &body).await,
    };
    match seated {
        Ok((guest, res)) => {
            let kept = s.screens.with(&me.id, |x| {
                // Prendre une place n'est pas un geste sur l'écran non plus.
                (x.doing, x.beat) = (Doing::Seat(guest.clone(), right), Instant::now());
            });
            // Finie entre-temps : la place est rendue.
            if kept.is_none() {
                let _ = crate::share_api::remove_guest(&s, &guest).await;
                return refuse(StatusCode::UNAUTHORIZED, "ended", Msg::new("screen.end"));
            }
            res
        }
        Err(res) => res,
    }
}

// --- Reprise, blocage : dans Admin -------------------------------------------------------

#[derive(Deserialize)]
pub struct ResumeBody {
    #[serde(default)]
    password: String,
    /// Les numéros des certificats inconnus que la page a montrés (`screen.certificates` de `GET /api/relay`).
    #[serde(default)]
    certificates: Vec<String>,
}

/// `POST /api/relay/screen/resume {password, certificates}` (session d'Admin, sur place seulement) :
/// l'ouverture reprend après une suspension. À part d'« Admin à distance ». Seuls les certificats que
/// l'hôte a vus sont acceptés : un autre trouvé depuis, `409 changed`, et rien ne reprend.
pub async fn resume(State(s): State<AppState>, ConnectInfo(peer): ConnectInfo<SocketAddr>, via: Option<axum::Extension<Via>>, Json(body): Json<ResumeBody>) -> Response {
    if let Err(r) = remote_keys::on_site(&s, via.is_some()).await {
        return r;
    }
    if let Err(r) = remote_keys::password_again(&s, peer, body.password).await {
        return r;
    }
    match s.screens.keys.resume(&body.certificates) {
        Ok(()) => {
            tracing::info!("écran : ouverture reprise sur place");
            s.activity.event("info", Msg::new("events.screenResumed"));
            Json(s.relay.status(&s)).into_response()
        }
        Err(Refusal::Expired) => refuse(StatusCode::CONFLICT, "changed", Msg::new("screen.certificatesChanged")),
        Err(r) => refused(r),
    }
}

#[derive(Deserialize)]
pub struct BlockBody {
    account: String,
    #[serde(default)]
    browser: String,
    blocked: bool,
    /// Tout le compte : ses navigateurs et ses apps, même s'il n'est venu que par un navigateur.
    #[serde(default)]
    whole: bool,
}

/// `POST /api/relay/screen/block {account, browser, blocked, whole?}` (session d'Admin) : un navigateur, et
/// lui seul, ou tout son compte.
pub async fn block(State(s): State<AppState>, Json(body): Json<BlockBody>) -> Response {
    if body.whole {
        let Some(known) = s.screens.keys.browsers().into_iter().find(|b| b.account == body.account) else {
            return refuse(StatusCode::NOT_FOUND, "unknown", Msg::new("remoteKey.unknown"));
        };
        crate::accounts::block_account(&s, &known.account, &known.person, body.blocked).await;
        return Json(s.relay.status(&s)).into_response();
    }
    match s.screens.keys.block_browser(&body.browser, &body.account, body.blocked) {
        Ok(true) => {
            tick(&s);
            Json(s.relay.status(&s)).into_response()
        }
        Ok(false) => refuse(StatusCode::NOT_FOUND, "unknown", Msg::new("remoteKey.unknown")),
        Err(r) => refused(r),
    }
}

/// Ce qu'Admin montre de l'écran, dans `GET /api/relay`.
pub fn view(s: &AppState) -> Value {
    let rp = remote_keys::e2e_name(s);
    let browsers: Vec<Value> = {
        let open = s.screens.sessions.lock().unwrap();
        s.screens.keys.browsers().into_iter().map(|b| {
            let now = open.values().any(|x| x.browser == b.id && x.account == b.account);
            let whole = s.accounts.account_blocked(&b.account).is_some();
            json!({ "id": b.id, "account": b.account, "person": b.person, "name": b.name, "last": b.last, "blocked": b.blocked.is_some(), "account_blocked": whole, "open": now })
        }).collect()
    };
    json!({ "state": status(s).open, "suspended": s.screens.keys.suspended(), "certificates": s.screens.keys.foreign(), "keys": s.screens.keys.view(rp.as_deref()), "browsers": browsers })
}

// --- La page -------------------------------------------------------------------------

/// Le jeton quitte l'adresse, part dans le corps ; puis la clé, sur un geste ; puis `/link/`.
const SCRIPT: &str = r#"(function(){var d=document.body.dataset,st=document.getElementById('st'),b=document.getElementById('go'),r=document.getElementById('again');
var t=new URLSearchParams(location.hash.slice(1)).get('token')||'';if(location.hash)history.replaceState(null,'',location.pathname);
function u8(s){s=s.replace(/-/g,'+').replace(/_/g,'/');s+='==='.slice((s.length+3)%4);var x=atob(s),o=new Uint8Array(x.length);for(var i=0;i<x.length;i++)o[i]=x.charCodeAt(i);return o;}
function s64(b){b=new Uint8Array(b);var x='';for(var i=0;i<b.length;i++)x+=String.fromCharCode(b[i]);return btoa(x).replace(/\+/g,'-').replace(/\//g,'_').replace(/=+$/,'');}
function say(m,bad){st.textContent=m;st.className=bad?'bad':'';}
function post(p,o){return fetch(p,{method:'POST',credentials:'same-origin',headers:{'content-type':'application/json','x-kyber-admin':'1'},body:JSON.stringify(o)}).then(function(x){return x.json().then(function(j){if(!x.ok){var e=new Error(j.error||d.failed);e.code=j.code;throw e;}return j;});});}
function over(m){say(m,true);b.hidden=true;r.hidden=false;}
if(!window.PublicKeyCredential)return over(d.unsupported);
if(!t)return over(d.expired);
say(d.wait,false);
post('/api/login/ecran',{token:t}).then(function(o){t='';o.challenge=u8(o.challenge);o.allowCredentials.forEach(function(c){c.id=u8(c.id);});say('',false);b.hidden=false;
b.onclick=function(){b.disabled=true;say(d.key,false);navigator.credentials.get({publicKey:o}).then(function(c){var a=c.response;
return post('/api/login/ecran/cle',{id:s64(c.rawId),client_data:s64(a.clientDataJSON),authenticator:s64(a.authenticatorData),signature:s64(a.signature),user:a.userHandle?s64(a.userHandle):''});}).then(function(){location.replace('/link/?ecran');})
.catch(function(e){b.disabled=false;if(e&&e.code&&e.code!=='invalid')return over(e.message);say(e&&e.name==='NotAllowedError'?d.cancelled:(e&&e.message)||d.failed,true);});};})
.catch(function(e){over((e&&e.message)||d.failed);});})();"#;

/// `refused` : seulement pourquoi l'écran ne s'ouvre pas.
fn page(s: &AppState, refused: Option<Msg>) -> Response {
    let t = |k: &str| remote_keys::esc(&Msg::new(k).text());
    let title = remote_keys::esc(&Msg::new("screen.title").with("computer", crate::system::computer_name().unwrap_or_default()).text());
    let again = computers_url(s).map(|u| format!("<a href=\"{}\" rel=\"noreferrer\">{}</a>", remote_keys::esc(&u), t("screen.again"))).unwrap_or_default();
    let (status, data, inner, script) = match &refused {
        Some(why) => (StatusCode::FORBIDDEN, String::new(), format!("<p>{}</p><p>{again}</p>", remote_keys::esc(&why.text())), ""),
        None => (
            StatusCode::OK,
            format!(
                " data-wait=\"{}\" data-key=\"{}\" data-expired=\"{}\" data-failed=\"{}\" data-cancelled=\"{}\" data-unsupported=\"{}\"",
                t("screen.checking"),
                t("remoteKey.waiting"),
                t("screen.expired"),
                t("screen.badKey"),
                t("remoteKey.cancelled"),
                t("remoteKey.unsupported"),
            ),
            format!("<p>{}</p><p id=\"st\" role=\"status\"></p><p><button id=\"go\" type=\"button\" hidden>{}</button></p><p id=\"again\" hidden>{again}</p>", t("screen.text"), t("remoteKey.loginButton")),
            SCRIPT,
        ),
    };
    remote_keys::small_page(&title, &data, &inner, script, status)
}

#[cfg(all(test, not(windows)))]
#[path = "screen_tests.rs"]
mod tests;
