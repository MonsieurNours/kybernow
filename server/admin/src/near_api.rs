//! Routes des appareils proches (docs/ecran-en-plus.md) : une app ouverte se
//! présente et attend, demande, répond. L'état et les règles : [`crate::near`].
//!
//! - un appareil ajouté (pas par une invitation) : `/api/stream/near…` ; par
//!   le relais, dans le tunnel des apps seulement ;
//! - l'appareil qui reçoit échange son jeton contre l'image (`open`), puis
//!   donne signe de vie (`beat`) ; quoi qu'il arrive, [`supervise`] retire
//!   l'écran de ce qui n'est plus ouvert ;
//! - la personne devant l'ordinateur (l'icône, jeton local) : `/api/local/near…`.

use std::net::SocketAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::Json;
use axum::extract::{ConnectInfo, Path, State};
use axum::http::{HeaderMap, Method, StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::AppState;
use crate::activity::{self, DeviceInfo};
use crate::api::{ApiError, ApiResult, Refusal, blocking, local_only, stream_user};
use crate::display::extra;
use crate::display::Mode;
use crate::i18n::Msg;
use crate::near::{Arrival, Ask, Asker, End, HOLD, No, Place, Size, What, Wish};
use crate::relay::Via;
use crate::rights;

type NearResult<T> = Result<T, Refusal>;

const NAME_MAX: usize = 60;
/// Durée du jeton de Kyber, renouvelé à chaque signe de vie.
const TOKEN_LIFETIME: i64 = 120;
const BEAT_SECONDS: u64 = 5;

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

/// `near` de `info` : ce que la Station sait faire, absent si elle ne sait rien.
pub fn info(s: &AppState) -> Value {
    let can = s.near.offered();
    if can.is_empty() { Value::Null } else { json!({ "can": can }) }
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

fn refusal(no: No) -> Refusal {
    let (status, code, key) = match no {
        No::NotThere => (StatusCode::NOT_FOUND, "not_there", "near.notThere"),
        No::Unable => (StatusCode::CONFLICT, "unable", "near.unable"),
        No::Busy => (StatusCode::CONFLICT, "busy", "near.busy"),
        No::TooSoon => (StatusCode::TOO_MANY_REQUESTS, "too_soon", "near.tooSoon"),
        No::Unknown => (StatusCode::NOT_FOUND, "unknown", "near.unknown"),
    };
    Refusal::new(status, code, Msg::new(key))
}

/// L'appareil qui appelle : son compte, puis son identifiant chez Admin.
fn device(s: &AppState, headers: &HeaderMap, claimed: Option<&DeviceInfo>) -> ApiResult<(String, String, String)> {
    crate::consoles::holder(s, headers)?;
    let user = stream_user(s, headers)?;
    let (id, name) = activity::identity(claimed, &user);
    Ok((rights::device_key(s, &user, &id), clean(&name), user))
}

#[derive(Deserialize)]
pub struct NearBody {
    device: DeviceInfo,
    #[serde(default)]
    screen: Option<Size>,
    /// Ce que l'app sait recevoir ; les mots inconnus sont laissés de côté.
    #[serde(default)]
    can: Vec<Value>,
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
pub async fn near(State(s): State<AppState>, headers: HeaderMap, Json(body): Json<NearBody>) -> NearResult<Json<Value>> {
    let (key, name, user) = device(&s, &headers, Some(&body.device))?;
    if body.leaving {
        s.near.depart(&key, Instant::now());
        return Ok(Json(json!({ "ok": true })));
    }
    let can = body.can.into_iter().filter_map(|w| serde_json::from_value(w).ok()).collect();
    let screen = body.screen.filter(|m| Mode { width: m.width, height: m.height, refresh: m.refresh }.validate().is_ok());
    let kind = clean(body.device.kind.as_deref().unwrap_or("other"));
    let turn = s.near.arrive(Arrival { key: key.clone(), user, name, kind, screen, can }, Instant::now());
    Ok(Json(wait(&s, Some((&key, turn)), body.tag.as_deref(), body.list).await))
}

/// Attend une nouvelle pour cet appareil (ou pour l'ordinateur, `None`).
async fn wait(s: &AppState, who: Option<(&str, u64)>, tag: Option<&str>, list: bool) -> Value {
    let deadline = tokio::time::Instant::now() + HOLD;
    loop {
        let changed = s.near.changed();
        tokio::pin!(changed);
        changed.as_mut().enable();
        let news = s.near.news(who.map(|w| w.0), &offered(s), list, Instant::now());
        // Une attente plus récente du même appareil a pris la place.
        let replaced = who.is_some_and(|(key, turn)| !s.near.current(key, turn));
        if replaced || news["tag"].as_str() != tag || tokio::time::timeout_at(deadline, changed).await.is_err() {
            return news;
        }
    }
}

#[derive(Deserialize)]
pub struct AskBody {
    /// L'appareil qui demande (absent depuis l'ordinateur).
    #[serde(default)]
    device: Option<DeviceInfo>,
    /// L'appareil visé, tel que la liste le nomme ; absent : soi-même.
    #[serde(default)]
    to: Option<String>,
    what: What,
    #[serde(default)]
    place: Option<Place>,
    #[serde(default)]
    window: Option<String>,
}

fn ask_for(s: &AppState, from: Asker, to: Option<String>, body: AskBody) -> NearResult<Json<Value>> {
    if let Some(name) = s.lend.borrower() {
        return Err(Refusal::new(StatusCode::CONFLICT, "lent", Msg::new("lend.inUse").with("name", name)));
    }
    let needs = if body.what == What::Bring { What::Session } else { body.what };
    if !offered(s).contains(&needs) {
        return Err(refusal(No::Unable));
    }
    // Envoyer sa session demande d'en avoir une ; la reprendre, que l'autre l'ait.
    let live = s.activity.live().filter(|l| !l.end_requested).map(|l| l.device_id);
    let holder = match (body.what, &from) {
        (What::Session, Asker::Device { key, .. }) => Some(key.clone()),
        (What::Session, Asker::Here) => return Err(refusal(No::Unable)),
        (What::Bring, _) => to.clone(),
        _ => None,
    };
    if holder.is_some() && holder != live {
        return Err(Refusal::new(StatusCode::CONFLICT, "no_session", Msg::new("near.noSession")));
    }
    let to = to.ok_or_else(|| refusal(No::NotThere))?;
    let window = body.window.map(|w| clean(&w)).filter(|w| !w.is_empty());
    if (body.what == What::Window) != window.is_some() {
        return Err(refusal(No::Unable));
    }
    let wish = Wish { what: body.what, from, to, place: body.place.unwrap_or(Place::Right), window };
    s.near.ask(wish, Instant::now()).map(Json).map_err(refusal)
}

/// `POST /api/stream/near/asks` : une demande à un autre appareil, ou se
/// proposer soi-même (sans `to`).
pub async fn ask(State(s): State<AppState>, headers: HeaderMap, Json(body): Json<AskBody>) -> NearResult<Json<Value>> {
    let (key, name, _) = device(&s, &headers, body.device.as_ref())?;
    let to = body.to.clone().unwrap_or_else(|| key.clone());
    ask_for(&s, Asker::Device { key, name }, Some(to), body)
}

#[derive(Deserialize, Default)]
pub struct WhoBody {
    #[serde(default)]
    device_id: Option<String>,
}

/// L'appareil d'après `device_id` seul (réponses, arrêts).
fn named(s: &AppState, headers: &HeaderMap, body: &WhoBody) -> ApiResult<String> {
    crate::consoles::holder(s, headers)?;
    let user = stream_user(s, headers)?;
    let id = body.device_id.clone().unwrap_or_else(|| activity::identity(None, &user).0);
    Ok(rights::device_key(s, &user, &id))
}

/// `POST /api/stream/near/asks/{id}/{action}` : `accept`, `refuse` (l'appareil
/// visé), `stop` (celui qui a demandé, ou celui qui reçoit).
pub async fn act(State(s): State<AppState>, headers: HeaderMap, Path((id, action)): Path<(String, String)>, body: Option<Json<WhoBody>>) -> NearResult<Json<Value>> {
    let key = named(&s, &headers, &body.map(|b| b.0).unwrap_or_default())?;
    let now = Instant::now();
    match action.as_str() {
        "accept" | "refuse" => s.near.answer(&id, &key, action == "accept", now).map(Json).map_err(refusal),
        "stop" => s.near.stop(&id, Some(&key), now).map(|_| Json(json!({ "ok": true }))).ok_or_else(|| refusal(No::Unknown)),
        _ => Err(refusal(No::Unknown)),
    }
}

/// Ce que la Station montre à un appareil en ce moment.
struct Serving {
    ask: Ask,
    /// L'écran chez Kyber.
    display: u32,
}

static SERVING: Mutex<Vec<Serving>> = Mutex::new(Vec::new());

fn kyber_user(ask: &str) -> String {
    format!("kn-near-{ask}")
}

/// Le jeton de Kyber de qui reçoit : son écran, le clavier et la souris, sans
/// manettes ni presse-papiers.
fn kyber_token(s: &AppState, ask: &str, display: u32) -> Option<String> {
    let secret = s.kyber.jwt_secret()?;
    let claims = json!({ "kn_role": "kbm", "kn_display": display, "kn_rev": 1 });
    Some(crate::kyber_proxy::jwt_with(&secret, &kyber_user(ask), TOKEN_LIFETIME, claims))
}

#[derive(Deserialize)]
pub struct OpenBody {
    #[serde(default)]
    device_id: Option<String>,
    #[serde(default)]
    ticket: String,
}

/// `POST /api/stream/near/open` : le jeton, une fois, contre l'image.
pub async fn open(State(s): State<AppState>, headers: HeaderMap, via: Option<axum::Extension<Via>>, Json(body): Json<OpenBody>) -> NearResult<Json<Value>> {
    let key = named(&s, &headers, &WhoBody { device_id: body.device_id })?;
    let (ask, who) = s.near.redeem(&body.ticket, &key, Instant::now()).map_err(refusal)?;
    let opened = match ask.what {
        What::Screen => open_screen(&s, &ask, &who).await,
        // Pas encore proposés (`near::Near::offer`).
        What::Session | What::Bring | What::Window => Err(refusal(No::Unable)),
    };
    let (display, mode) = match opened {
        Ok(d) => d,
        Err(e) => {
            s.near.end(&ask.id, End::Failed, Instant::now());
            return Err(e);
        }
    };
    SERVING.lock().unwrap().push(Serving { ask: ask.clone(), display });
    if ask.what == What::Screen {
        s.near.placed(&ask.id, display, ask.place);
    }
    // Arrêtée pendant que l'écran se créait : `supervise` le retire.
    if !s.near.is_open(&ask.id) {
        return Err(refusal(No::Unknown));
    }
    let Some(token) = kyber_token(&s, &ask.id, display) else {
        s.near.end(&ask.id, End::Failed, Instant::now());
        return Err(Refusal::new(StatusCode::SERVICE_UNAVAILABLE, "failed", Msg::new("near.failed")));
    };
    if let Some(axum::Extension(via)) = &via {
        s.relay.grant_guest(via, &kyber_user(&ask.id));
    }
    Ok(Json(json!({
        "near": ask.id,
        "secret": ask.secret(),
        "what": ask.what,
        "place": ask.place,
        "computer": crate::system::computer_name().unwrap_or_default(),
        "kyber": {
            "port": s.kyber.port(),
            "fingerprint": crate::kyber_proxy::kyber_fingerprint(&s),
            "token": token,
            "expires": TOKEN_LIFETIME,
        },
        "display": { "id": display, "width": mode.width, "height": mode.height, "refresh": mode.refresh, "hdr": false },
        "beat": BEAT_SECONDS,
        "relay": via.is_some(),
    })))
}

/// L'écran en plus, à la taille de l'appareil, connu de Kyber.
async fn open_screen(s: &AppState, ask: &Ask, who: &Arrival) -> NearResult<(u32, Mode)> {
    let size = who.screen.ok_or_else(|| refusal(No::Unable))?;
    let mode = Mode { width: size.width, height: size.height, refresh: size.refresh };
    let wanted = extra::Ask::new(mode, ask.place == Place::Left, &who.name, &who.key);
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
pub struct BeatBody {
    #[serde(default)]
    device_id: Option<String>,
    #[serde(default)]
    near: String,
    #[serde(default)]
    secret: String,
}

/// `POST /api/stream/near/beat` : jeton de Kyber renouvelé, ou la fin.
pub async fn beat(State(s): State<AppState>, headers: HeaderMap, via: Option<axum::Extension<Via>>, Json(body): Json<BeatBody>) -> NearResult<Json<Value>> {
    let key = named(&s, &headers, &WhoBody { device_id: body.device_id })?;
    match s.near.beat(&body.near, &key, &body.secret, Instant::now()) {
        Ok(()) => {}
        Err(Some(why)) => return Ok(Json(json!({ "end": why }))),
        Err(None) => return Err(refusal(No::Unknown)),
    }
    let display = SERVING.lock().unwrap().iter().find(|x| x.ask.id == body.near).map(|x| x.display);
    if let Some(axum::Extension(via)) = &via {
        s.relay.grant_guest(via, &kyber_user(&body.near));
    }
    let token = display.and_then(|d| kyber_token(&s, &body.near, d));
    Ok(Json(json!({ "token": token, "expires": TOKEN_LIFETIME, "end": null })))
}

/// Ce qui n'est plus ouvert se ferme : Kyber d'abord, puis l'écran. Et un
/// écran que le système a perdu finit sa demande.
async fn settle(s: &AppState) {
    let gone: Vec<Serving> = {
        let mut serving = SERVING.lock().unwrap();
        let (open, gone) = serving.drain(..).partition(|x| s.near.is_open(&x.ask.id));
        *serving = open;
        gone
    };
    for x in &gone {
        let user = kyber_user(&x.ask.id);
        let body = json!({ "user": user, "ban_seconds": TOKEN_LIFETIME + 10 });
        if let Err(e) = crate::kyber_proxy::kyber_call(s, Method::POST, "/kybernow/close", Some(body)).await {
            tracing::warn!("appareils proches : image non coupée : {e:#}");
        }
        s.relay.revoke_guest(&user);
    }
    let screen = SERVING.lock().unwrap().iter().find(|x| x.ask.what == What::Screen).map(|x| x.ask.id.clone());
    match screen {
        None if gone.iter().any(|x| x.ask.what == What::Screen) => {
            let d = s.display.clone();
            let _ = tokio::task::spawn_blocking(move || d.retract("plus personne ne s'en sert")).await;
        }
        Some(id) if s.display.extra().is_none() => {
            s.near.end(&id, End::Stopped, Instant::now());
        }
        _ => {}
    }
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

/// `POST /api/local/near/asks`
pub async fn local_ask(State(s): State<AppState>, ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap, Json(body): Json<AskBody>) -> NearResult<Json<Value>> {
    local_only(&s, peer, &headers)?;
    let to = body.to.clone();
    ask_for(&s, Asker::Here, to, body)
}

/// `DELETE /api/local/near/asks/{id}` : annuler, ou retirer l'écran.
pub async fn local_stop(State(s): State<AppState>, ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap, Path(id): Path<String>) -> NearResult<Json<Value>> {
    local_only(&s, peer, &headers)?;
    s.near.stop(&id, None, Instant::now()).map(|_| Json(json!({ "ok": true }))).ok_or_else(|| refusal(No::Unknown))
}

/// Ce que le temps finit (demandes sans réponse, appareils partis), et ce qui
/// se ferme avec : tout de suite quand quelque chose change, chaque seconde sinon.
pub fn supervise(s: AppState) {
    if s.display.extends() {
        s.near.offer(vec![What::Screen]);
    }
    tokio::spawn(async move {
        loop {
            let _ = tokio::time::timeout(Duration::from_secs(1), s.near.changed()).await;
            s.near.tick(Instant::now());
            settle(&s).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use axum::http::Method;

    use super::*;
    use crate::rights_tests::{Path as Way, basic, call, station};

    /// Les demandes ouvertes sont communes au processus : un essai à la fois.
    static ALONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    #[tokio::test]
    async fn un_ipad_devient_un_ecran_puis_s_arrete() {
        let _alone = ALONE.lock().await;
        let st = station();
        let s = &st.s;
        s.near.offer(vec![What::Screen]);
        let added = basic("added");
        call(s, Way::Lan, &Method::POST, "/api/stream/near", &added, &body("id-added", "iPad", "")).await;
        let me = r#"{"device":{"id":"id-added","name":"iPad"},"what":"screen","place":"left"}"#;
        let (_, own) = call(s, Way::Lan, &Method::POST, "/api/stream/near/asks", &added, me).await;
        let open = format!(r#"{{"device_id":"id-added","ticket":{}}}"#, own["ticket"]);
        let (code, _) = call(s, Way::Lan, &Method::POST, "/api/stream/near/open", &basic("trusted"), &open.replace("id-added", "id-trusted")).await;
        assert_eq!(code, StatusCode::NOT_FOUND, "le jeton d'un autre");
        let (code, v) = call(s, Way::Lan, &Method::POST, "/api/stream/near/open", &added, &open).await;
        assert_eq!((code, v["display"]["width"].as_u64(), v["place"].as_str()), (StatusCode::OK, Some(2752), Some("left")), "{v}");
        assert!(s.display.extra().is_some_and(|e| u64::from(e.display_id()) == v["display"]["id"].as_u64().unwrap()));
        let claims = v["kyber"]["token"].as_str().unwrap().split('.').nth(1).unwrap();
        let claims = base64::Engine::decode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, claims).unwrap();
        let claims: Value = serde_json::from_slice(&claims).unwrap();
        assert_eq!((claims["kn_role"].as_str(), &claims["kn_display"]), (Some("kbm"), &v["display"]["id"]));
        let beat = format!(r#"{{"device_id":"id-added","near":{},"secret":{}}}"#, v["near"], v["secret"]);
        let (_, b) = call(s, Way::Lan, &Method::POST, "/api/stream/near/beat", &added, &beat).await;
        assert!(b["token"].is_string() && b["end"].is_null(), "{b}");
        settle(s).await;
        assert!(s.display.extra().is_some());
        let news = s.near.news(Some("autre"), &[], false, Instant::now());
        assert_eq!(news["extra"], json!({ "display": v["display"]["id"], "place": "left" }), "un appareil en session sait où pousser le pointeur");
        let stop = format!("/api/stream/near/asks/{}/stop", v["near"].as_str().unwrap());
        call(s, Way::Lan, &Method::POST, &stop, &added, r#"{"device_id":"id-added"}"#).await;
        settle(s).await;
        assert!(s.display.extra().is_none(), "l'écran s'en va avec lui");
        assert!(s.near.news(Some("autre"), &[], false, Instant::now())["extra"].is_null());
        let (_, b) = call(s, Way::Lan, &Method::POST, "/api/stream/near/beat", &added, &beat).await;
        assert_eq!(b["end"], "cancelled");
    }

    /// L'écran perdu (une session l'a pris, l'ordinateur l'a retiré) le dit à l'appareil.
    #[tokio::test]
    async fn un_ecran_perdu_finit_la_demande() {
        let _alone = ALONE.lock().await;
        let st = station();
        let s = &st.s;
        s.near.offer(vec![What::Screen]);
        let added = basic("added");
        call(s, Way::Lan, &Method::POST, "/api/stream/near", &added, &body("id-added", "iPad", "")).await;
        let (_, own) = call(s, Way::Lan, &Method::POST, "/api/stream/near/asks", &added, r#"{"device":{"id":"id-added","name":"iPad"},"what":"screen"}"#).await;
        let open = format!(r#"{{"device_id":"id-added","ticket":{}}}"#, own["ticket"]);
        let (_, v) = call(s, Way::Lan, &Method::POST, "/api/stream/near/open", &added, &open).await;
        s.display.retract("essai");
        settle(s).await;
        let beat = format!(r#"{{"device_id":"id-added","near":{},"secret":{}}}"#, v["near"], v["secret"]);
        let (_, b) = call(s, Way::Lan, &Method::POST, "/api/stream/near/beat", &added, &beat).await;
        assert_eq!(b["end"], "stopped", "{b}");
        settle(s).await;
    }

    const SCREEN: &str = r#""screen":{"width":2752,"height":2064,"refresh":120},"can":["screen","session","hologramme"]"#;

    fn body(id: &str, name: &str, more: &str) -> String {
        format!(r#"{{"device":{{"id":"{id}","name":"{name}","kind":"tablet"}},{SCREEN}{more}}}"#)
    }

    #[tokio::test]
    async fn se_presenter_demander_repondre() {
        let st = station();
        let s = &st.s;
        s.near.offer(vec![What::Screen]);
        let near = "/api/stream/near";
        let (code, first) = call(s, Way::Lan, &Method::POST, near, &basic("added"), &body("id-added", "iPad", "")).await;
        assert_eq!((code, &first["ask"]), (StatusCode::OK, &Value::Null), "{first}");
        // L'autre appareil le voit, par le relais aussi.
        let (_, seen) = call(s, Way::Tunnel, &Method::POST, near, &basic("trusted"), &body("id-trusted", "Mac", r#","list":true"#)).await;
        assert_eq!((seen["devices"][0]["name"].as_str(), &seen["devices"][0]["can"]), (Some("iPad"), &json!(["screen"])), "{seen}");
        // L'attente de l'iPad répond dès que la demande arrive.
        let tag = format!(r#","tag":{}"#, first["tag"]);
        let waiting = body("id-added", "iPad", &tag);
        let headers = basic("added");
        let hold = call(s, Way::Lan, &Method::POST, near, &headers, &waiting);
        let ask = async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            let to = seen["devices"][0]["id"].as_str().unwrap();
            let b = format!(r#"{{"device":{{"id":"id-trusted","name":"Mac"}},"to":"{to}","what":"screen","place":"left"}}"#);
            call(s, Way::Lan, &Method::POST, "/api/stream/near/asks", &basic("trusted"), &b).await
        };
        let started = Instant::now();
        let ((_, news), (code, asked)) = tokio::join!(hold, ask);
        assert!(started.elapsed() < Duration::from_secs(3), "sans attendre la fin");
        assert_eq!((code, news["ask"]["from"]["name"].as_str(), news["ask"]["place"].as_str()), (StatusCode::OK, Some("Mac"), Some("left")), "{news} {asked}");
        let uri = format!("/api/stream/near/asks/{}/accept", asked["id"].as_str().unwrap());
        let (code, v) = call(s, Way::Lan, &Method::POST, &uri, &basic("trusted"), r#"{"device_id":"id-trusted"}"#).await;
        assert_eq!((code, v["code"].as_str()), (StatusCode::NOT_FOUND, Some("unknown")), "on ne répond pas à sa propre demande");
        let (code, yes) = call(s, Way::Lan, &Method::POST, &uri, &basic("added"), r#"{"device_id":"id-added"}"#).await;
        assert_eq!((code, yes["ticket"].as_str().map(str::len)), (StatusCode::OK, Some(64)), "{yes}");
    }

    /// L'identifiant annoncé ne suffit pas : c'est le compte qui compte.
    #[tokio::test]
    async fn on_ne_repond_pas_a_la_place_d_un_autre() {
        let st = station();
        let s = &st.s;
        s.near.offer(vec![What::Screen]);
        call(s, Way::Lan, &Method::POST, "/api/stream/near", &basic("added"), &body("id-added", "iPad", "")).await;
        let asked = s.near.ask(Wish { what: What::Screen, from: Asker::Here, to: "id-added".into(), place: Place::Right, window: None }, Instant::now()).unwrap();
        let uri = format!("/api/stream/near/asks/{}/accept", asked["id"].as_str().unwrap());
        let (code, _) = call(s, Way::Lan, &Method::POST, &uri, &basic("trusted"), r#"{"device_id":"id-added"}"#).await;
        assert_eq!(code, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn rien_quand_l_ordinateur_ne_sait_pas_ou_sans_session() {
        let st = station();
        let s = &st.s;
        assert_eq!(info(s), Value::Null);
        call(s, Way::Lan, &Method::POST, "/api/stream/near", &basic("added"), &body("id-added", "iPad", "")).await;
        let ask = |what: &str| format!(r#"{{"device":{{"id":"id-trusted","name":"Mac"}},"to":"id-added","what":"{what}"}}"#);
        let asks = "/api/stream/near/asks";
        let (_, v) = call(s, Way::Lan, &Method::POST, asks, &basic("trusted"), &ask("screen")).await;
        assert_eq!(v["code"], "unable");
        s.near.offer(vec![What::Screen, What::Session]);
        assert_eq!(info(s), json!({ "can": ["screen", "session"] }));
        let (_, v) = call(s, Way::Lan, &Method::POST, asks, &basic("trusted"), &ask("session")).await;
        assert_eq!(v["code"], "no_session", "il n'y a rien à envoyer");
        let (_, v) = call(s, Way::Lan, &Method::POST, asks, &basic("trusted"), &ask("bring")).await;
        assert_eq!(v["code"], "no_session");
    }

    #[tokio::test]
    async fn partir_se_dit() {
        let st = station();
        let s = &st.s;
        s.near.offer(vec![What::Screen]);
        call(s, Way::Lan, &Method::POST, "/api/stream/near", &basic("added"), &body("id-added", "iPad", "")).await;
        call(s, Way::Lan, &Method::POST, "/api/stream/near", &basic("added"), &body("id-added", "iPad", r#","leaving":true"#)).await;
        assert_eq!(s.near.news(None, &[What::Screen], true, Instant::now())["devices"], json!([]));
    }
}
