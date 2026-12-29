//! Routes des appareils proches (docs/ecran-en-plus.md) : une app ouverte se
//! présente et attend, demande, répond, gère ses accords. L'état et les
//! règles : [`crate::near`].
//!
//! - un appareil ajouté (pas par une invitation), qui prouve sa clé à chaque
//!   appel ([`crate::device_key`]) : `/api/stream/near…` ; par le relais, dans
//!   le tunnel des apps seulement ;
//! - la personne devant l'ordinateur (l'icône, jeton local) : `/api/local/near…` ;
//! - Admin voit les accords et les retire : `/api/near/consents`.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use axum::Json;
use axum::body::Bytes;
use axum::extract::{ConnectInfo, OriginalUri, Path, State};
use axum::http::{HeaderMap, Method, StatusCode};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::AppState;
use crate::accounts::KYBER_USER;
use crate::activity::DeviceInfo;
use crate::api::{Refusal, local_only};
use crate::cut::{Who, Why};
use crate::device_key::{self, Proved};
use crate::display::now_secs;
use crate::i18n::Msg;
use crate::near::{Arrival, HOLD, Holder, No, Party, Place, Reply, Size, What, Wish, party_id};
use crate::relay::Via;

type NearResult<T> = Result<T, Refusal>;

/// Ce que signe l'app pour ces routes, et pour elles seules.
pub const CONTEXT: &str = "kn-proche/1";
const NAME_MAX: usize = 60;

/// Un texte venu d'un appareil : sans caractères de contrôle, borné.
fn clean(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(NAME_MAX).collect::<String>().trim().to_string()
}

/// Ce que cet ordinateur propose en ce moment ; rien pendant un prêt.
fn offered(s: &AppState) -> Vec<What> {
    if s.lend.borrower().is_some() { Vec::new() } else { s.near.offered() }
}

/// `near` de `info` : ce que la Station sait faire, absent si elle ne sait rien.
pub fn info(s: &AppState) -> Value {
    let can = s.near.offered();
    if can.is_empty() { Value::Null } else { json!({ "can": can }) }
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
    let screen = hello.screen.filter(|m| crate::display::Mode { width: m.width, height: m.height, refresh: m.refresh }.validate().is_ok());
    let kind = clean(hello.device.kind.as_deref().unwrap_or("other"));
    let party = Party { id: c.id.clone(), user: c.proved.user, entry: c.proved.entry, away: c.away };
    let turn = s.near.arrive(Arrival { party, name, code: c.proved.code, shared, person, kind, screen, can }, Instant::now());
    Ok(Json(wait(&s, Some((&c.id, turn)), hello.tag.as_deref(), hello.list).await))
}

/// Attend une nouvelle pour cet appareil (ou pour l'ordinateur, `None`).
async fn wait(s: &AppState, who: Option<(&str, u64)>, tag: Option<&str>, list: bool) -> Value {
    let deadline = tokio::time::Instant::now() + HOLD;
    loop {
        let changed = s.near.changed();
        tokio::pin!(changed);
        changed.as_mut().enable();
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

fn ask_for(s: &AppState, from: Option<String>, body: AskBody) -> NearResult<Json<Value>> {
    if let Some(name) = s.lend.borrower() {
        return Err(Refusal::new(StatusCode::CONFLICT, "lent", Msg::new("lend.inUse").with("name", name)));
    }
    let needs = if body.what == What::Bring { What::Session } else { body.what };
    if !offered(s).contains(&needs) {
        return Err(refusal(No::Unable));
    }
    let window = body.window.map(|w| clean(&w)).filter(|w| !w.is_empty());
    if (body.what == What::Window) != window.is_some() {
        return Err(refusal(No::Unable));
    }
    let wish = Wish { what: body.what, from, to: body.to, place: body.place.unwrap_or(Place::Right), window };
    s.near.ask(wish, &holder(s), Instant::now()).map(Json).map_err(refusal)
}

/// `POST /api/stream/near/asks` : une demande à un autre appareil, ou se
/// proposer soi-même comme écran (sans `to`).
pub async fn ask(State(s): State<AppState>, method: Method, OriginalUri(uri): OriginalUri, headers: HeaderMap, via: Option<axum::Extension<Via>>, body: Bytes) -> NearResult<Json<Value>> {
    let req = Request { method, uri, headers, via, body };
    let c = req.caller(&s)?;
    ask_for(&s, Some(c.id), req.read()?)
}

#[derive(Deserialize, Default)]
struct ReplyBody {
    /// Toujours accepter.
    #[serde(default)]
    keep: bool,
    /// Ne plus demander.
    #[serde(default)]
    never: bool,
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
        "stop" => return s.near.stop(&id, Some(&c.id), now).map(|_| Json(json!({ "ok": true }))).ok_or_else(|| refusal(No::Unknown)),
        _ => return Err(refusal(No::Unknown)),
    };
    s.near.answer(&id, &c.id, reply, now_secs(), now).map(Json).map_err(refusal)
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

/// `GET /api/near/consents` : tous, pour Admin.
pub async fn all_consents(State(s): State<AppState>) -> Json<Value> {
    Json(json!({ "consents": s.near.consents(None) }))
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
    ask_for(&s, None, body)
}

/// `DELETE /api/local/near/asks/{id}` : annuler, ou retirer l'écran. Toujours possible.
pub async fn local_stop(State(s): State<AppState>, ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap, Path(id): Path<String>) -> NearResult<Json<Value>> {
    local_only(&s, peer, &headers)?;
    s.near.stop(&id, None, Instant::now()).map(|_| Json(json!({ "ok": true }))).ok_or_else(|| refusal(No::Unknown))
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

/// Ce que le temps finit : demandes sans réponse, appareils partis.
pub fn supervise(s: AppState) {
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            s.near.tick(Instant::now());
        }
    });
}

#[cfg(test)]
#[path = "near_api_tests.rs"]
mod tests;
