//! Routes des appareils proches (docs/ecran-en-plus.md) : une app ouverte se
//! présente et attend, demande, répond, gère ses accords. L'état et les
//! règles : [`crate::near`].
//!
//! - un appareil ajouté (pas par une invitation), qui prouve sa clé à chaque
//!   appel ([`crate::device_key`]) : `/api/stream/near…` ; par le relais, dans
//!   le tunnel des apps seulement ;
//! - l'appareil qui reçoit échange son jeton contre l'image (`open`), puis
//!   donne signe de vie (`beat`) ; quoi qu'il arrive, [`supervise`] retire
//!   l'écran de ce qui n'est plus ouvert ;
//! - la personne devant l'ordinateur (l'icône, jeton local) : `/api/local/near…` ;
//! - Admin voit les accords et les retire : `/api/near/consents` ; il coupe la
//!   fonction : `/api/near/settings`.

use std::net::SocketAddr;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use axum::Json;
use axum::body::Bytes;
use axum::extract::{ConnectInfo, OriginalUri, Path, State};
use axum::http::{HeaderMap, Method, StatusCode};
use serde::{Deserialize, Serialize};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::AppState;
use kybernow_tunnel::access::Right;

use crate::accounts::KYBER_USER;
use crate::activity::DeviceInfo;
use crate::api::{ApiError, Refusal, blocking, local_only};
use crate::cut::{Who, Why};
use crate::device_key::{self, Proved};
use crate::display::{Mode, extra, now_secs};
use crate::i18n::Msg;
use crate::near::{Arrival, Ask, End, HOLD, Holder, No, Party, Place, Reply, Size, What, Wish, party_id};
use crate::relay::Via;
use crate::rights::Role;

type NearResult<T> = Result<T, Refusal>;

/// Ce que signe l'app pour ces routes, et pour elles seules.
pub const CONTEXT: &str = "kn-proche/1";
const NAME_MAX: usize = 60;
/// Durée du jeton de Kyber, renouvelé à chaque signe de vie.
const TOKEN_LIFETIME: i64 = 120;
const BEAT_SECONDS: u64 = 5;
/// Une session commence : le temps laissé à l'écran en plus pour se refermer.
const LEAVE_WAIT: Duration = Duration::from_millis(1500);

/// Un texte venu d'un appareil : sans caractères de contrôle, borné.
fn clean(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(NAME_MAX).collect::<String>().trim().to_string()
}

/// Ce que cet ordinateur propose en ce moment ; rien pendant un prêt.
fn offered(s: &AppState) -> Vec<What> {
    if s.lend.borrower().is_some() {
        return Vec::new();
    }
    s.near.offered().into_iter().filter(|w| *w != What::Screen || s.display.can_extend()).collect()
}

/// Pour l'icône, avec le reste de son relevé : les appareils prêts, et toutes
/// les demandes d'écran, celle qu'un appareil a faite de lui-même comprise.
pub fn for_icon(s: &AppState) -> Value {
    let can = offered(s);
    if can.is_empty() {
        return Value::Null;
    }
    let mut v = s.near.news(None, &can, true, Instant::now());
    v["asked"] = s.near.screens(Instant::now());
    v["can"] = json!(can);
    v
}

/// `near` de `info` : ce que la Station sait faire, absent si elle ne sait rien.
pub fn info(s: &AppState) -> Value {
    let can = s.near.offered();
    if can.is_empty() {
        return Value::Null;
    }
    // `during` : ce qui marche aussi pendant une session (docs/ecran-en-plus.md).
    let during: Vec<What> = can.iter().copied().filter(|w| *w != What::Screen || !s.display.extends_alone()).collect();
    json!({ "can": can, "during": during })
}

fn refusal(no: No) -> Refusal {
    let (status, code, msg) = match no {
        No::NotThere => (StatusCode::NOT_FOUND, "not_there", Msg::new("near.notThere")),
        No::Unable => (StatusCode::CONFLICT, "unable", Msg::new("near.unable")),
        No::Busy => (StatusCode::CONFLICT, "busy", Msg::new("near.busy")),
        No::TooSoon => (StatusCode::TOO_MANY_REQUESTS, "too_soon", Msg::new("near.tooSoon")),
        No::Never => (StatusCode::CONFLICT, "never", Msg::new("near.never")),
        No::CannotAnswer(name) if name.is_empty() => (StatusCode::CONFLICT, "cannot_answer", Msg::new("near.cannotAnswerSomeone")),
        No::CannotAnswer(name) => (StatusCode::CONFLICT, "cannot_answer", Msg::new("near.cannotAnswer").with("name", name)),
        No::SeveralScreens => (StatusCode::CONFLICT, "several_screens", Msg::new("near.severalScreens")),
        No::IsDisplay(name) => (StatusCode::CONFLICT, "is_display", Msg::new("near.isDisplay").with("name", name)),
        No::NoSession => (StatusCode::CONFLICT, "no_session", Msg::new("near.noSession")),
        No::Unknown => (StatusCode::NOT_FOUND, "unknown", Msg::new("near.unknown")),
    };
    Refusal::new(status, code, msg)
}

/// L'appel d'un appareil : son compte y a droit, sa clé l'a signé.
struct Caller {
    proved: Proved,
    id: String,
    away: bool,
}

struct Request {
    method: Method,
    uri: axum::http::Uri,
    headers: HeaderMap,
    via: Option<axum::Extension<Via>>,
    body: Bytes,
}

impl Request {
    fn caller(&self, s: &AppState) -> NearResult<Caller> {
        // Ni un appareil venu par une invitation, ni un ami, ni une page.
        crate::consoles::holder(s, &self.headers)?;
        let path = self.uri.path_and_query().map_or(self.uri.path(), |p| p.as_str());
        let proved = device_key::proved(s, &self.headers, &self.method, path, &self.body, CONTEXT)?;
        Ok(Caller { id: party_id(&proved.user, &proved.key), proved, away: self.via.is_some() })
    }

    /// Le corps, lu une fois l'appel prouvé.
    fn read<T: DeserializeOwned>(&self) -> NearResult<T> {
        let body = if self.body.is_empty() { b"{}".as_slice() } else { &self.body };
        serde_json::from_slice(body).map_err(|e| Refusal::new(StatusCode::BAD_REQUEST, "unreadable", Msg::new("api.unreadableBody").with("error", e.to_string())))
    }
}

/// Le nom que la Station connaît à cet appareil, si son compte peut servir à
/// plusieurs personnes, et à qui il est. Un compte créé pour un appareil, ou l'entrée d'un compte
/// KyberNow, est à une seule ; un compte tapé à la main, on ne sait pas.
fn known(s: &AppState, p: &Proved, claimed: &str) -> (String, bool, Option<String>) {
    if let Some(entry) = p.entry.as_deref().and_then(|id| s.accounts.entry(id)) {
        let name = if entry.device_name.is_empty() { claimed.to_string() } else { entry.device_name };
        return (clean(&name), false, Some(clean(&entry.name)).filter(|n| !n.is_empty()));
    }
    let own = s.rights.device_of(&p.user).is_some();
    let name = s.rights.name_of(&p.user).filter(|_| own).unwrap_or_else(|| claimed.to_string());
    (clean(&name), !own, (!own).then(|| clean(&p.user)))
}

/// L'appareil en session, tel que sa clé le désigne. Une fin demandée n'en est
/// pas une : jusqu'à la vraie, c'est à lui de répondre.
fn holder(s: &AppState) -> Holder {
    let Some(live) = s.activity.live() else { return Holder::Nobody };
    match &live.key {
        Some(key) => Holder::Known { id: party_id(&live.user, key), session: live.secret.clone() },
        None => Holder::Mute { name: live.name },
    }
}

#[derive(Deserialize)]
struct Hello {
    device: DeviceInfo,
    #[serde(default)]
    screen: Option<Size>,
    /// Ce que l'app sait recevoir ; les mots inconnus sont laissés de côté.
    #[serde(default)]
    can: Vec<Value>,
    /// En session, l'app sait montrer un œil et le nom de qui la regarde.
    #[serde(default)]
    eye: bool,
    /// Ce que `prepare` a donné à la session ouverte ici : c'est bien elle qui l'a.
    #[serde(default)]
    session: Option<String>,
    /// Le `tag` de la dernière réponse : tant que rien ne change, on attend.
    #[serde(default)]
    tag: Option<String>,
    /// La personne regarde la liste des appareils.
    #[serde(default)]
    list: bool,
    /// L'app se ferme ou passe à l'arrière-plan.
    #[serde(default)]
    leaving: bool,
}

/// `POST /api/stream/near` : l'app ouverte se présente ; la réponse vient
/// dès qu'il y a du nouveau pour elle, [`HOLD`] au plus.
pub async fn near(State(s): State<AppState>, method: Method, OriginalUri(uri): OriginalUri, headers: HeaderMap, via: Option<axum::Extension<Via>>, body: Bytes) -> NearResult<Json<Value>> {
    let req = Request { method, uri, headers, via, body };
    let c = req.caller(&s)?;
    let hello: Hello = req.read()?;
    if hello.leaving {
        s.near.depart(&c.id, Instant::now());
        return Ok(Json(json!({ "ok": true })));
    }
    if let Some(secret) = &hello.session {
        s.activity.prove_live(&c.proved.user, secret, &c.proved.key);
    }
    let (name, shared, person) = known(&s, &c.proved, &hello.device.name);
    let can = hello.can.into_iter().filter_map(|w| serde_json::from_value(w).ok()).collect();
    let screen = hello.screen.filter(|m| Mode { width: m.width, height: m.height, refresh: m.refresh }.validate().is_ok());
    let kind = clean(hello.device.kind.as_deref().unwrap_or("other"));
    let party = Party { id: c.id.clone(), user: c.proved.user, entry: c.proved.entry, away: c.away };
    let turn = s.near.arrive(Arrival { party, name, code: c.proved.code, shared, person, kind, screen, can, eye: hello.eye }, Instant::now());
    s.near.heard(&c.id, hello.tag.as_deref().unwrap_or_default());
    Ok(Json(wait(&s, Some((&c.id, turn)), hello.tag.as_deref(), hello.list).await))
}

/// Attend une nouvelle pour cet appareil (ou pour l'ordinateur, `None`).
async fn wait(s: &AppState, who: Option<(&str, u64)>, tag: Option<&str>, list: bool) -> Value {
    let deadline = tokio::time::Instant::now() + HOLD;
    loop {
        let changed = s.near.changed();
        tokio::pin!(changed);
        changed.as_mut().enable();
        s.near.seat(&holder(s));
        let news = s.near.news(who.map(|w| w.0), &offered(s), list, Instant::now());
        // Une attente plus récente du même appareil a pris la place, ou il n'a plus accès.
        let replaced = who.is_some_and(|(id, turn)| !s.near.current(id, turn));
        if replaced || news["tag"].as_str() != tag || tokio::time::timeout_at(deadline, changed).await.is_err() {
            return news;
        }
    }
}

#[derive(Deserialize)]
pub struct AskBody {
    /// L'appareil visé, tel que la liste le nomme ; absent : soi-même.
    #[serde(default)]
    to: Option<String>,
    what: What,
    #[serde(default)]
    place: Option<Place>,
    #[serde(default)]
    window: Option<String>,
}

/// L'image en cours se regarde-t-elle depuis un autre appareil ? Jamais en
/// HDR : Kyber en ferait une seconde, tout le temps du regard (correctif 0115).
async fn watchable(s: &AppState) -> bool {
    !s.display.display_hdr() && crate::passage::image(s).await["hdr"] != true
}

async fn ask_for(s: &AppState, from: Option<String>, body: AskBody) -> NearResult<Json<Value>> {
    if let Some(name) = s.lend.borrower() {
        return Err(Refusal::new(StatusCode::CONFLICT, "lent", Msg::new("lend.inUse").with("name", name)));
    }
    let needs = if body.what == What::Bring { What::Session } else { body.what };
    if !offered(s).contains(&needs) {
        return Err(refusal(No::Unable));
    }
    // Personne ne verrait l'avis, et le bureau est derrière l'écran verrouillé.
    if body.what == What::Screen && locked().await {
        let name = crate::system::computer_name().unwrap_or_default();
        return Err(Refusal::new(StatusCode::LOCKED, "locked", Msg::new("near.locked").with("name", name)));
    }
    let moves = needs == What::Session;
    // Le retrait des autres écrans pendant une session n'est pas encore prouvé.
    if moves && s.display.screens_in_use() > 1 {
        return Err(refusal(No::SeveralScreens));
    }
    if body.what == What::Live {
        s.near.watchable(watchable(s).await, Instant::now());
    }
    let window = body.window.map(|w| clean(&w)).filter(|w| !w.is_empty());
    if (body.what == What::Window) != window.is_some() {
        return Err(refusal(No::Unable));
    }
    let stops = if moves {
        let receiver = if body.what == What::Bring { from.as_deref() } else { body.to.as_deref() };
        crate::passage::stops(s, receiver.and_then(|id| s.near.present(id)).as_ref())
    } else {
        Vec::new()
    };
    let wish = Wish { what: body.what, from, to: body.to, place: body.place.unwrap_or(Place::Right), window, stops };
    s.near.ask(wish, &holder(s), Instant::now()).map(Json).map_err(refusal)
}

/// `POST /api/stream/near/asks` : une demande à un autre appareil, ou se
/// proposer soi-même comme écran (sans `to`).
pub async fn ask(State(s): State<AppState>, method: Method, OriginalUri(uri): OriginalUri, headers: HeaderMap, via: Option<axum::Extension<Via>>, body: Bytes) -> NearResult<Json<Value>> {
    let req = Request { method, uri, headers, via, body };
    let c = req.caller(&s)?;
    ask_for(&s, Some(c.id), req.read()?).await
}

/// L'appareil en session a-t-il lu qu'on va le regarder ? Trois secondes au plus.
async fn told(s: &AppState, id: &str) -> bool {
    let deadline = tokio::time::Instant::now() + crate::near::HANDOVER;
    loop {
        let changed = s.near.changed();
        tokio::pin!(changed);
        changed.as_mut().enable();
        if s.near.aware(id) {
            return true;
        }
        if tokio::time::timeout_at(deadline, changed).await.is_err() {
            return false;
        }
    }
}

async fn locked() -> bool {
    use crate::lend_sys::{SessionState, session_state};
    // Les essais ne dépendent pas de l'écran de la machine.
    // Une réponse qu'on n'a pas, ou une autre personne devant l'écran : verrouillé.
    !cfg!(test) && !tokio::task::spawn_blocking(session_state).await.is_ok_and(|st| st == SessionState::Open)
}

#[derive(Deserialize, Default)]
struct ReplyBody {
    /// Toujours accepter.
    #[serde(default)]
    keep: bool,
    /// Ne plus demander.
    #[serde(default)]
    never: bool,
    /// Pourquoi l'on arrête : `format`, celui de l'image n'est pas lu ici.
    #[serde(default)]
    why: Option<String>,
}

/// `POST /api/stream/near/asks/{id}/{action}` : `accept`, `refuse` (un appareil
/// à qui l'on demande), `stop` (ceux que la demande concerne).
pub async fn act(State(s): State<AppState>, Path((id, action)): Path<(String, String)>, method: Method, OriginalUri(uri): OriginalUri, headers: HeaderMap, via: Option<axum::Extension<Via>>, body: Bytes) -> NearResult<Json<Value>> {
    let req = Request { method, uri, headers, via, body };
    let c = req.caller(&s)?;
    let how: ReplyBody = req.read()?;
    let now = Instant::now();
    let reply = match action.as_str() {
        "accept" if how.keep => Reply::Always,
        "accept" => Reply::Once,
        "refuse" if how.never => Reply::Never,
        "refuse" => Reply::No,
        "stop" => return s.near.stop(&id, Some(&c.id), how.why.as_deref() == Some("format"), now).map(|_| Json(json!({ "ok": true }))).ok_or_else(|| refusal(No::Unknown)),
        _ => return Err(refusal(No::Unknown)),
    };
    // Connu avant que le jeton le soit : l'app n'ouvre rien qu'elle ne saurait lire.
    if matches!(reply, Reply::Once | Reply::Always) && s.near.looks(&id) {
        s.near.describe(&id, crate::passage::image(&s).await);
    }
    s.near.answer(&id, &c.id, reply, now_secs(), now).map(Json).map_err(refusal)
}

/// Le nom d'un appareil qui reçoit, dans Kyber : à cette demande seule.
const NEAR_USER: &str = "kn-near-";
fn kyber_user(ask: &str) -> String {
    format!("{NEAR_USER}{ask}")
}

/// Le jeton de Kyber de qui reçoit : son écran, le clavier et la souris, sans
/// manettes ni presse-papiers.
fn kyber_token(s: &AppState, ask: &str, display: u32) -> Option<String> {
    let secret = s.kyber.jwt_secret()?;
    // `kn_held` : le pointeur et le clavier restent dans cet écran (correctif 0100).
    let claims = json!({ "kn_role": "kbm", "kn_display": display, "kn_rev": 1, "kn_held": true });
    Some(crate::kyber_proxy::jwt_with(&secret, &kyber_user(ask), TOKEN_LIFETIME, claims))
}

/// Le jeton de ce que cette demande montre : un écran à soi, ou un regard tenu.
fn token_for(s: &AppState, ask: &Ask, display: u32) -> Option<String> {
    if ask.what == What::Screen { kyber_token(s, &ask.id, display) } else { crate::passage::spectator_token(s, &kyber_user(&ask.id), display, TOKEN_LIFETIME) }
}

/// Cet appareil aurait-il encore le droit d'appeler ces routes ? Relu à
/// l'échange et à chaque signe de vie, pour tous ceux que la demande concerne ;
/// un retrait, lui, coupe tout de suite ([`cut`]).
fn still(s: &AppState, p: &Party) -> bool {
    match &p.entry {
        Some(id) => {
            let accepted = { let set = s.settings.lock().unwrap(); set.account.accept && set.account.attached() };
            accepted && s.accounts.entry(id).is_some_and(|e| e.rights.has(Right::Session) && !s.accounts.is_blocked(&e.account, &e.device))
        }
        None => s.kyber.login_hash(&p.user).is_some() && s.rights.notice().is_none() && s.rights.role(s, &p.user) != Role::Invited,
    }
}

/// Ce que ce nom tenait ouvert se ferme : ses flux par le relais, et sa session
/// dans Kyber. Sans attendre : un Kyber muet ne retient rien d'autre.
fn close(s: &AppState, ask: &str) {
    let user = kyber_user(ask);
    s.relay.revoke_near(&user);
    crate::cut::name(s, &user);
}

/// Admin a redémarré : Kyber garde peut-être des sessions d'avant, que plus
/// personne ne tient.
async fn close_leftovers(s: &AppState) {
    use crate::rights::{There, who_is_there};
    loop {
        match who_is_there(s).await {
            There::Sessions(list) => {
                let kept: Vec<String> = s.near.serving.lock().unwrap().iter().map(|x| kyber_user(&x.0.id)).collect();
                for x in list.iter().filter(|x| x.user.starts_with(NEAR_USER) && !kept.contains(&x.user)) {
                    crate::cut::name(s, &x.user);
                }
                return;
            }
            // Kyber démarrera sans aucune session.
            There::Nobody => return,
            There::Unknown => tokio::time::sleep(Duration::from_secs(5)).await,
        }
    }
}

/// Admin s'arrête : ce qui est ouvert finit dans Kyber aussi, s'il répond.
pub async fn shutdown(s: &AppState) {
    let open: Vec<String> = s.near.serving.lock().unwrap().drain(..).map(|x| kyber_user(&x.0.id)).collect();
    for user in open {
        let _ = tokio::time::timeout(Duration::from_secs(1), crate::rights::cut_in_kyber(s, &user, crate::rights::BAN_SECONDS)).await;
    }
}

#[derive(Deserialize)]
struct OpenBody {
    #[serde(default)]
    ticket: String,
}

/// `POST /api/stream/near/open` : le jeton, une fois, contre l'image.
pub async fn open(State(s): State<AppState>, method: Method, OriginalUri(uri): OriginalUri, headers: HeaderMap, via: Option<axum::Extension<Via>>, body: Bytes) -> NearResult<Json<Value>> {
    let req = Request { method, uri, headers, via, body };
    let c = req.caller(&s)?;
    let given: OpenBody = req.read()?;
    // Un prêt a pu commencer depuis l'accord, ou une session se préparer : cela
    // se relit dans le même geste que les droits. Un écran ouvert juste avant
    // qu'elle se prépare est de ceux que `make_room` retire.
    let preparing = || s.preparing.load(Ordering::SeqCst) > 0;
    let now_allowed = |p: &Party| !preparing() && s.lend.borrower().is_none() && still(&s, p);
    let (ask, who) = s.near.redeem(&given.ticket, &c.id, &holder(&s), now_allowed, Instant::now()).map_err(|no| {
        if preparing() { Refusal::new(StatusCode::CONFLICT, "busy", Msg::new("near.failed")) } else { refusal(no) }
    })?;
    let opened = match ask.what {
        What::Screen => open_screen(&s, &ask, &who).await,
        // L'écran de la session, tel qu'il est : rien ne se crée.
        What::Session | What::Bring => crate::passage::watch(&s).await.ok_or_else(|| refusal(No::NoSession)),
        // Jamais par le relais : il est venu autrement depuis sa demande.
        What::Live if c.away => Err(refusal(No::Unable)),
        // Pas d'image avant que l'appareil regardé sache qu'il l'est.
        What::Live if !told(&s, &ask.id).await => Err(Refusal::new(StatusCode::CONFLICT, "unable", Msg::new("near.failed"))),
        What::Live => crate::passage::watch(&s).await.ok_or_else(|| refusal(No::NoSession)),
        // Pas encore proposé ([`crate::near::Near::offer`]).
        What::Window => Err(refusal(No::Unable)),
    };
    let (display, mode) = match opened {
        Ok(d) => d,
        Err(e) => {
            s.near.end(&ask.id, End::Failed, Instant::now());
            return Err(e);
        }
    };
    s.near.serving.lock().unwrap().push((ask.clone(), display));
    if ask.what == What::Screen {
        s.near.placed(&ask.id, display, ask.place);
    }
    // Arrêtée pendant que l'écran se créait : `supervise` le retire.
    if !s.near.sends(&ask.id) {
        return Err(refusal(No::Unknown));
    }
    let Some(token) = token_for(&s, &ask, display) else {
        s.near.end(&ask.id, End::Failed, Instant::now());
        return Err(Refusal::new(StatusCode::SERVICE_UNAVAILABLE, "failed", Msg::new("near.failed")));
    };
    let holder = req.via.as_ref().and_then(|axum::Extension(via)| s.relay.grant_near(via, &kyber_user(&ask.id), &c.proved.user));
    // Finie pendant ce temps : ni autorisation ni jeton n'en restent.
    if !s.near.is_open(&ask.id) {
        close(&s, &ask.id);
        return Err(refusal(No::Unknown));
    }
    let take_within = ask.moves().then_some(crate::near::TAKE_WITHIN.as_secs());
    // Ce que l'hôte encode : le nouveau demande le même format, puis garde le même encodage.
    let image = if ask.looks() { crate::passage::image(&s).await } else { Value::Null };
    Ok(Json(json!({
        "near": ask.id,
        "secret": ask.secret(),
        "take_within": take_within,
        "what": ask.what,
        "place": ask.place,
        "computer": crate::system::computer_name().unwrap_or_default(),
        "kyber": {
            "port": s.kyber.port(),
            "fingerprint": crate::kyber_proxy::kyber_fingerprint(&s),
            "token": token,
            "expires": TOKEN_LIFETIME,
            "holder": holder,
        },
        "display": { "id": display, "width": mode.width, "height": mode.height, "refresh": mode.refresh, "hdr": ask.looks() && s.display.display_hdr() },
        "image": image,
        "from": ask.leaver_name(),
        "beat": BEAT_SECONDS,
        "relay": req.via.is_some(),
    })))
}

/// L'écran en plus, à la taille de l'appareil, connu de Kyber.
async fn open_screen(s: &AppState, ask: &Ask, who: &Arrival) -> NearResult<(u32, Mode)> {
    let size = who.screen.ok_or_else(|| refusal(No::Unable))?;
    let mode = Mode { width: size.width, height: size.height, refresh: size.refresh };
    let wanted = extra::Ask::new(mode, ask.place == Place::Left, &who.name, &who.party.id);
    let d = s.display.clone();
    let made = blocking(move || d.extend(&wanted)).await.map_err(|e: ApiError| Refusal::from(e).code("failed"))?;
    s.activity.event("info", Msg::new("events.extraScreen").with("name", who.name.as_str()));
    let id = made.display_id();
    // Kyber relit ses écrans de lui-même ; l'app attend le sien 6 s, on lui en épargne une partie.
    let until = Instant::now() + Duration::from_secs(2);
    while Instant::now() < until && !crate::share_api::kyber_display_ids(s).await.is_some_and(|l| l.contains(&id)) {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    Ok((id, made.mode))
}

#[derive(Deserialize)]
struct BeatBody {
    #[serde(default)]
    near: String,
    #[serde(default)]
    secret: String,
}

/// `POST /api/stream/near/beat` : jeton de Kyber renouvelé, ou la fin.
pub async fn beat(State(s): State<AppState>, method: Method, OriginalUri(uri): OriginalUri, headers: HeaderMap, via: Option<axum::Extension<Via>>, body: Bytes) -> NearResult<Json<Value>> {
    let req = Request { method, uri, headers, via, body };
    let c = req.caller(&s)?;
    let b: BeatBody = req.read()?;
    if !s.near.allowed(&b.near, |p| still(&s, p)) {
        s.near.end(&b.near, End::Stopped, Instant::now());
    }
    if s.near.is_live(&b.near) {
        // Un regard ne passe pas par le relais, et ne survit pas au HDR.
        if c.away {
            s.near.end(&b.near, End::Stopped, Instant::now());
        }
        s.near.watchable(watchable(&s).await, Instant::now());
    }
    match s.near.beat(&b.near, &c.id, &b.secret, Instant::now()) {
        Ok(()) => {}
        Err(Some(why)) => return Ok(Json(json!({ "end": why }))),
        Err(None) => return Err(refusal(No::Unknown)),
    }
    // Suspendu : son écran reste, sans autorisation ni jeton. L'app attend.
    if s.near.is_suspended(&b.near) {
        return Ok(Json(json!({ "token": null, "expires": TOKEN_LIFETIME, "end": null, "wait": true })));
    }
    let served = s.near.serving.lock().unwrap().iter().find(|x| x.0.id == b.near).cloned();
    if let Some(axum::Extension(via)) = &req.via {
        s.relay.grant_near(via, &kyber_user(&b.near), &c.proved.user);
    }
    let token = served.and_then(|(ask, d)| token_for(&s, &ask, d));
    // Finie ou suspendue pendant ce temps : ni autorisation ni jeton n'en restent.
    if s.near.is_suspended(&b.near) {
        s.relay.revoke_near(&kyber_user(&b.near));
        return Ok(Json(json!({ "token": null, "expires": TOKEN_LIFETIME, "end": null, "wait": true })));
    }
    if !s.near.is_open(&b.near) {
        close(&s, &b.near);
        return Err(refusal(No::Unknown));
    }
    Ok(Json(json!({ "token": token, "expires": TOKEN_LIFETIME, "end": null })))
}

#[derive(Deserialize)]
struct TakeBody {
    #[serde(default)]
    near: String,
    #[serde(default)]
    secret: String,
    #[serde(default)]
    session: crate::passage::Wanted,
}

/// `POST /api/stream/near/take` : la première image est affichée, la session
/// passe à cet appareil (docs/envoyer.md). Redemandé, la même réponse.
pub async fn take(State(s): State<AppState>, method: Method, OriginalUri(uri): OriginalUri, headers: HeaderMap, via: Option<axum::Extension<Via>>, body: Bytes) -> NearResult<Json<Value>> {
    let req = Request { method, uri, headers, via, body };
    let c = req.caller(&s)?;
    let b: TakeBody = req.read()?;
    let party = Party { id: c.id.clone(), user: c.proved.user.clone(), entry: c.proved.entry.clone(), away: c.away };
    let on = |s: &AppState| s.near.offered().contains(&What::Session);
    let hdr = b.session.hdr;
    let passed = crate::passage::take(&s, &b.near, &b.secret, (&party, &c.proved.key), b.session, |p| on(&s) && still(&s, p)).map_err(refusal)?;
    if let Some((old, together)) = &passed {
        s.near.seat(&holder(&s));
        crate::passage::after(&s, old, *together).await;
        follow(&s).await;
    }
    // Relu une fois les verrous rendus : un retrait, un prêt ou le réglage a
    // pu arriver pendant le geste. Un seul non, et cette session est coupée.
    let live = s.activity.live().filter(|l| l.user == party.user && l.key.as_deref() == Some(&c.proved.key));
    let Some(live) = live else { return Err(refusal(No::NoSession)) };
    let may = || on(&s) && s.lend.borrower().is_none() && still(&s, &party) && s.activity.live().is_some_and(|l| l.kyber_name == live.kyber_name);
    if may() {
        if passed.is_some() && !hdr {
            crate::passage::plain(&s, &live).await;
        }
        if let Some(axum::Extension(via)) = &req.via {
            s.relay.grant_device(via, &live.device_id, &live.user);
        }
    }
    // Et encore après l'attente de l'écran et l'accès au relais, donné en dernier.
    if !may() {
        crate::passage::undo(&s, &live).await;
        return Err(refusal(No::NoSession));
    }
    let holder = req.via.as_ref().and_then(|axum::Extension(via)| s.relay.device_holder(via, &live.device_id));
    Ok(Json(crate::passage::answer(&s, &live, holder)))
}

/// L'appareil en session a l'image de sa propre connexion : s'il vient de la
/// prendre, l'ancien est coupé, et le regard qui l'a précédée se ferme.
pub fn host_sees(s: &AppState, device: Option<&str>) {
    crate::passage::part(s, device);
    if let Some(id) = holder(s).id() {
        s.near.settled(id, Instant::now());
    }
}

/// Ce qui n'est plus ouvert se ferme : le relais et Kyber d'abord, puis
/// l'écran. Et un écran que le système a perdu finit sa demande.
async fn settle(s: &AppState) {
    let gone: Vec<(Ask, u32)> = {
        let mut serving = s.near.serving.lock().unwrap();
        let (open, gone) = serving.drain(..).partition(|x| s.near.is_open(&x.0.id));
        *serving = open;
        gone
    };
    for (ask, _) in &gone {
        close(s, &ask.id);
    }
    let shut: Vec<String> = s.near.closing().into_iter().filter(|id| crate::cut::done(s, &kyber_user(id))).collect();
    s.near.closed(&shut);
    let screen = s.near.serving.lock().unwrap().iter().find(|x| x.0.what == What::Screen).map(|x| x.0.id.clone());
    match screen {
        // Aussi quand l'app a coupé pendant que l'écran se créait : personne ne le tient.
        None if !s.near.displaying() && s.display.extra().is_some() => {
            let d = s.display.clone();
            let _ = tokio::task::spawn_blocking(move || d.retract("plus personne ne s'en sert")).await;
        }
        Some(id) if s.display.extra().is_none() => {
            s.near.end(&id, End::Stopped, Instant::now());
        }
        _ => {}
    }
}

/// Une session commence. Sous Windows et Linux, elle prend les écrans
/// virtuels ; sur Mac, l'écran en plus reste s'il vient de cet appareil-là.
/// Sinon, son appareil l'annonce et se referme ; sans réponse, il est retiré
/// quand même. `device` : celui qui ouvre la session, par sa clé ([`party_id`]) ;
/// un même compte ne suffit pas. Sans clé prouvée, un écran de ce compte est
/// suspendu : l'app a [`crate::near::PROOF_WAIT`] pour la prouver
/// ([`session_began`]).
pub async fn make_room(s: &AppState, user: &str, device: Option<&str>, takes_screens: bool) {
    let alone = takes_screens && s.display.extends_alone();
    if !alone && device.is_none() {
        for id in s.near.suspend(user, Instant::now()) {
            tracing::info!("écran en plus suspendu : une session s'ouvre sous son compte");
            let name = kyber_user(&id);
            s.relay.revoke_near(&name);
            crate::cut::pause(s, &name);
        }
    }
    let leaving = s.near.ask_to_leave(|p| !alone && device == Some(p.id.as_str()), Instant::now());
    if leaving.is_empty() {
        return;
    }
    let deadline = tokio::time::Instant::now() + LEAVE_WAIT;
    while leaving.iter().any(|id| s.near.is_open(id)) {
        let changed = s.near.changed();
        tokio::pin!(changed);
        changed.as_mut().enable();
        if !leaving.iter().any(|id| s.near.is_open(id)) || tokio::time::timeout_at(deadline, changed).await.is_err() {
            break;
        }
    }
    for id in &leaving {
        s.near.end(id, End::Session, Instant::now());
    }
    settle(s).await;
}

/// La session a commencé : ce qui a pu s'ouvrir pendant qu'elle se préparait
/// est relu face à elle.
pub async fn session_began(s: &AppState) {
    s.near.prepared(Instant::now());
    follow(s).await;
}

/// Les écrans en plus face à la session en cours, puis ce qui se ferme et ce
/// qui revient.
async fn follow(s: &AppState) {
    for id in s.near.follow(&holder(s), Instant::now()) {
        give_back(s, &id).await;
    }
    settle(s).await;
}

/// Un écran suspendu retrouve sa place. Suspendu de nouveau pendant que Kyber
/// répondait, il le reste.
async fn give_back(s: &AppState, id: &str) {
    let name = kyber_user(id);
    let back = crate::cut::resume(s, &name).await;
    if s.near.is_suspended(id) {
        s.relay.revoke_near(&name);
        crate::cut::pause(s, &name);
    } else if back {
        tracing::info!("écran en plus rendu à son appareil");
    } else {
        s.near.end(id, End::Failed, Instant::now());
    }
}

/// `GET /api/stream/near/consents` : les accords où est cet appareil.
pub async fn consents(State(s): State<AppState>, method: Method, OriginalUri(uri): OriginalUri, headers: HeaderMap, via: Option<axum::Extension<Via>>, body: Bytes) -> NearResult<Json<Value>> {
    let c = Request { method, uri, headers, via, body }.caller(&s)?;
    Ok(Json(json!({ "consents": s.near.consents(Some(&c.id)) })))
}

/// `DELETE /api/stream/near/consents/{id}` : l'un des deux le retire.
pub async fn revoke(State(s): State<AppState>, Path(id): Path<String>, method: Method, OriginalUri(uri): OriginalUri, headers: HeaderMap, via: Option<axum::Extension<Via>>, body: Bytes) -> NearResult<Json<Value>> {
    let c = Request { method, uri, headers, via, body }.caller(&s)?;
    revoked(&s, &id, Some(&c.id))
}

fn revoked(s: &AppState, id: &str, me: Option<&str>) -> NearResult<Json<Value>> {
    if s.near.revoke(id, me, Instant::now()) { Ok(Json(json!({ "ok": true }))) } else { Err(refusal(No::Unknown)) }
}

/// « Appareils comme écrans », dans Admin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NearSettings {
    /// Coupé, la fonction ne se montre nulle part.
    #[serde(default = "yes")]
    pub displays: bool,
    /// « Continuer sur un autre appareil » (docs/envoyer.md).
    #[serde(default = "yes")]
    pub sessions: bool,
}

/// Un réglage à la fois : ce qui n'est pas dit reste.
#[derive(Debug, Deserialize)]
pub struct NearChange {
    #[serde(default)]
    displays: Option<bool>,
    #[serde(default)]
    sessions: Option<bool>,
}

fn yes() -> bool {
    true
}

impl Default for NearSettings {
    fn default() -> Self {
        NearSettings { displays: true, sessions: true }
    }
}

/// Ce que l'ordinateur propose, d'après ce qu'il sait faire et le réglage.
fn offer(s: &AppState) {
    let set = s.settings.lock().unwrap().near.clone();
    let mut can = Vec::new();
    if s.display.extends() && set.displays {
        can.push(What::Screen);
    }
    if set.sessions {
        can.extend([What::Session, What::Live]);
    }
    s.near.offer(can);
}

/// `GET /api/near/consents` : tous, pour Admin ; `displays` : le réglage,
/// `null` si cet ordinateur ne sait pas.
pub async fn all_consents(State(s): State<AppState>) -> Json<Value> {
    let set = s.settings.lock().unwrap().near.clone();
    let on = s.display.extends().then_some(set.displays);
    Json(json!({ "consents": s.near.consents(None), "displays": on, "sessions": set.sessions }))
}

/// `PUT /api/near/settings` : coupé, ce qui était ouvert se ferme tout de
/// suite ; les accords restent, pour le jour où on le rallume.
pub async fn admin_settings(State(s): State<AppState>, Json(asked): Json<NearChange>) -> Result<Json<Value>, ApiError> {
    let mut body = s.settings.lock().unwrap().near.clone();
    body.displays = asked.displays.unwrap_or(body.displays);
    body.sessions = asked.sessions.unwrap_or(body.sessions);
    s.update_settings(|set| set.near = body.clone())?;
    offer(&s);
    for (on, screens) in [(body.displays, true), (body.sessions, false)] {
        if !on {
            s.near.switch_off(screens, Instant::now());
        }
    }
    settle(&s).await;
    Ok(all_consents(State(s)).await)
}

/// `DELETE /api/near/consents/{id}`
pub async fn admin_revoke(State(s): State<AppState>, Path(id): Path<String>) -> NearResult<Json<Value>> {
    revoked(&s, &id, None)
}

#[derive(Deserialize, Default)]
pub struct LocalBody {
    #[serde(default)]
    tag: Option<String>,
}

/// `POST /api/local/near` : la liste et ses demandes, vues de l'ordinateur.
pub async fn local_near(State(s): State<AppState>, ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap, body: Option<Json<LocalBody>>) -> NearResult<Json<Value>> {
    local_only(&s, peer, &headers)?;
    let tag = body.and_then(|b| b.0.tag);
    Ok(Json(wait(&s, None, tag.as_deref(), true).await))
}

/// `POST /api/local/near/asks` : par la personne devant l'ordinateur, pas par
/// qui en tient le clavier de loin.
pub async fn local_ask(State(s): State<AppState>, ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap, Json(body): Json<AskBody>) -> NearResult<Json<Value>> {
    local_only(&s, peer, &headers)?;
    crate::rights::at_the_desk(&s, crate::rights::Doubt::Refuse).await.map_err(|msg| Refusal::new(StatusCode::FORBIDDEN, "at_a_distance", msg))?;
    ask_for(&s, None, body).await
}

/// `DELETE /api/local/near/asks/{id}` : annuler, ou retirer l'écran. Toujours possible.
pub async fn local_stop(State(s): State<AppState>, ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap, Path(id): Path<String>) -> NearResult<Json<Value>> {
    local_only(&s, peer, &headers)?;
    s.near.stop(&id, None, false, Instant::now()).map(|_| Json(json!({ "ok": true }))).ok_or_else(|| refusal(No::Unknown))
}

/// Un accès retiré ([`crate::cut::access`]) : demandes, jetons et ce qui était
/// ouvert finissent tout de suite. Un appareil retiré ou bloqué perd aussi ses
/// accords ; un prêt, un droit baissé ou un relais coupé les laissent.
pub fn cut(s: &AppState, who: &Who, why: Why) {
    let theirs = |p: &Party| match who {
        Who::Account(user) => p.user == *user,
        Who::Entry(id) => p.entry.as_deref() == Some(id),
        Who::KyberNow => p.user.starts_with(KYBER_USER),
        Who::Relay | Who::Away => p.away,
        Who::Everyone => true,
    };
    let forget = matches!(why, Why::Removed | Why::Blocked | Why::Detached) && !matches!(who, Who::Everyone | Who::Relay | Who::Away);
    let ended = s.near.cut(theirs, forget, Instant::now());
    if ended > 0 {
        tracing::info!("appareils proches : {ended} demande(s) arrêtée(s) ({why:?})");
    }
}

/// Ce que le temps finit (demandes sans réponse, appareils partis), et ce qui
/// se ferme avec : tout de suite quand quelque chose change, chaque seconde sinon.
pub fn supervise(s: AppState) {
    offer(&s);
    let after = s.clone();
    tokio::spawn(async move { close_leftovers(&after).await });
    tokio::spawn(async move {
        let mut looked = Instant::now();
        loop {
            let _ = tokio::time::timeout(Duration::from_secs(1), s.near.changed()).await;
            s.near.tick(Instant::now());
            // Le HDR d'un écran virtuel se sait ici ; celui d'un vrai, chez Kyber, de temps en temps.
            if s.display.display_hdr() {
                s.near.watchable(false, Instant::now());
            } else if looked.elapsed() >= Duration::from_secs(5) && s.near.onlookers() {
                looked = Instant::now();
                s.near.watchable(watchable(&s).await, Instant::now());
            }
            // Une session qui n'a pas pu s'ouvrir ne tient personne suspendu.
            if s.preparing.load(Ordering::SeqCst) == 0 {
                s.near.prepared(Instant::now());
            }
            follow(&s).await;
            crate::passage::tidy(&s);
        }
    });
}

#[cfg(test)]
#[path = "near_api_tests.rs"]
mod tests;
