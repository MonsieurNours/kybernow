//! Les réglages du quotidien, pour un appareil de confiance
//! (docs/droits.md, « Routes ») : `/api/computer/*`. KyberNow Link y règle les
//! écrans, le son, les apps, le partage, le prêt, les enregistrements et les
//! versions reçues ; ce qui décide qui entre et par où, ou peut rendre
//! l'ordinateur injoignable, reste dans Admin.
//!
//! Aucun réglage n'est tenu ici : chaque route change celui d'Admin, avec sa
//! validation. Une seule porte, [`gate`], devant toutes les routes : elle dit
//! qui appelle, vérifie son rôle, et ferme les changements pendant un prêt.
//! Une route ajoutée à [`router`] est donc gardée d'office.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::{Component, Path as FsPath, PathBuf};
use std::time::Duration;

use axum::extract::{ConnectInfo, Path, Request, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Extension, Json, Router};
use kybernow_tunnel::StreamKind;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::AppState;
use crate::api::{ApiError, Refusal, RoleBody, blocking};
use crate::audio::Channels;
use crate::display::{DesktopGamma, HdrSetting, Mode, ModePolicy, Origin, Trigger, VdSettings};
use crate::i18n::Msg;
use crate::launch::{Launch, LaunchKind};
use crate::relay::Via;
use crate::rights::{self, Caller, Who};
use crate::titles::api as titles;
use crate::{lend, lend_api, recording, share, share_api, wake_others};

/// « Essayer 15 s ».
const TRY_FOR: Duration = Duration::from_secs(15);
/// Un corps de réglages : petit, et envoyé d'un trait.
const MAX_BODY: usize = 256 * 1024;
#[cfg(not(test))]
const BODY_WITHIN: Duration = Duration::from_secs(10);
#[cfg(test)]
const BODY_WITHIN: Duration = Duration::from_millis(600);
/// Comme les autres routes gardées par un compte : ralentit les essais.
#[cfg(not(test))]
const FAILED_TRY_DELAY: Duration = Duration::from_millis(800);
#[cfg(test)]
const FAILED_TRY_DELAY: Duration = Duration::ZERO;

type Answer = Result<Json<Value>, Refusal>;

pub fn router(state: AppState) -> Router<AppState> {
    Router::new()
        .route("/api/computer", get(overview))
        .route("/api/computer/screen", put(put_screen))
        .route("/api/computer/screen/try", post(try_screen))
        .route("/api/computer/screen/restore", post(restore_screens))
        .route("/api/computer/sound", put(put_sound))
        .route("/api/computer/awake", put(put_awake))
        .route("/api/computer/idle", put(put_idle))
        .route("/api/computer/away", put(put_away))
        .route("/api/computer/startup", put(put_startup))
        .route("/api/computer/wake/others", put(put_wake_others))
        .route("/api/computer/wake/by", put(put_wake_by))
        .route("/api/computer/wake/computers/{id}", put(put_wake_computer).delete(forget_wake_computer))
        .route("/api/computer/apps", get(apps))
        .route("/api/computer/apps/refresh", post(refresh_apps))
        .route("/api/computer/apps/icon/{name}", get(app_icon))
        .route("/api/computer/titles", get(titles::get_settings).put(titles::put_settings))
        .route("/api/computer/titles/{id}", put(titles::put_title))
        .route("/api/computer/apps/devices", get(launches))
        .route("/api/computer/apps/devices/{id}", put(put_launch))
        .route("/api/computer/share", get(get_share).put(put_share).delete(close_share))
        .route("/api/computer/share/code", post(new_share_code))
        .route("/api/computer/share/guest/{id}", post(guest_role).delete(remove_guest))
        .route("/api/computer/share/guest/{id}/{action}", post(answer_guest))
        .route("/api/computer/lend", get(get_lend).put(put_lend))
        .route("/api/computer/lend/friends", get(friends))
        .route("/api/computer/lend/friends/{id}", put(put_friend))
        .route("/api/computer/recordings", get(get_recordings).put(put_recordings))
        .route("/api/computer/recordings/files/{name}", get(recording::admin_file).delete(delete_recording))
        .route("/api/computer/update", get(get_update).put(put_update))
        .route("/api/computer/devices", get(devices))
        .route("/api/computer/devices/{id}", put(put_device))
        .route_layer(axum::middleware::from_fn_with_state(state, gate))
}

// --- La porte ------------------------------------------------------------------------

/// Qui appelle, son rôle, et ce qui est permis en ce moment. Les refus :
/// `401 unauthorized`, `403 not_trusted` ou `no_right` (compte KyberNow sans
/// le droit Administrer), `403 relay_forbidden` (page servie par le relais),
/// `409 lent` (changement pendant un prêt), `429 locked`.
async fn gate(State(s): State<AppState>, req: Request, next: Next) -> Response {
    let via = req.extensions().get::<Via>().cloned();
    let peer = req.extensions().get::<ConnectInfo<SocketAddr>>().map(|c| c.0);
    // Le corps d'abord, entier et vite : ce qui est vérifié ensuite l'est au
    // moment d'agir, pas au moment où la requête a été ouverte.
    let (parts, body) = req.into_parts();
    let bytes = match tokio::time::timeout(BODY_WITHIN, axum::body::to_bytes(body, MAX_BODY)).await {
        Ok(Ok(bytes)) => bytes,
        Ok(Err(_)) => return Refusal::new(StatusCode::PAYLOAD_TOO_LARGE, "bad_request", Msg::new("rights.badBody")).into_response(),
        Err(_) => return Refusal::new(StatusCode::REQUEST_TIMEOUT, "bad_request", Msg::new("rights.badBody")).into_response(),
    };
    let mut req = Request::from_parts(parts, axum::body::Body::from(bytes));
    let caller = match admit(&s, req.headers(), peer, via.as_ref()).await {
        Ok(c) => c,
        Err(refusal) => return refusal.into_response(),
    };
    let write = !matches!(*req.method(), Method::GET | Method::HEAD);
    if write
        && let Err(refusal) = rights::still_open(&s, &caller)
    {
        return refusal.into_response();
    }
    req.extensions_mut().insert(caller);
    let mut res = next.run(req).await;
    // Ni le navigateur ni un mandataire ne gardent l'état de l'ordinateur.
    res.headers_mut().entry(header::CACHE_CONTROL).or_insert(header::HeaderValue::from_static("no-store"));
    res
}

async fn admit(s: &AppState, headers: &HeaderMap, peer: Option<SocketAddr>, via: Option<&Via>) -> Result<Caller, Refusal> {
    let ip = peer.map(|p| p.ip());
    // Le même blocage que la connexion d'Admin et que « Redémarrer » ; par le
    // relais, sa garde compte déjà les essais.
    if let Some(wait) = ip.filter(|_| via.is_none()).and_then(|ip| s.auth.locked_for(ip)) {
        let seconds = wait.as_secs().max(1);
        return Err(Refusal::new(StatusCode::TOO_MANY_REQUESTS, "locked", Msg::new("api.tooManyTries").with("seconds", seconds)).retry_after(seconds));
    }
    let caller = match rights::caller(s, headers) {
        Ok(c) => c,
        Err(refusal) => {
            if refusal.status == StatusCode::UNAUTHORIZED {
                if let Some(ip) = ip.filter(|_| via.is_none()) {
                    s.auth.note_failure(ip);
                }
                tokio::time::sleep(FAILED_TRY_DELAY).await;
            }
            return Err(refusal);
        }
    };
    // Le tunnel des apps seulement : une page servie par le relais passe en
    // clair chez lui (`admin_http`). Admin à distance a sa propre session.
    if !matches!(caller.who, Who::Admin) && via.is_some_and(|v| v.kind != StreamKind::AdminTls) {
        return Err(Refusal::new(StatusCode::FORBIDDEN, "relay_forbidden", Msg::new("relay.forbidden")));
    }
    if !caller.may.settings {
        return Err(caller.refusal());
    }
    Ok(caller)
}

// --- Commun -----------------------------------------------------------------------------

/// Un corps JSON ; un champ ou une valeur que cette Station ne connaît pas
/// (app plus récente) est refusé en entier, jamais ignoré.
fn body<T: serde::de::DeserializeOwned>(bytes: &axum::body::Bytes) -> Result<T, Refusal> {
    serde_json::from_slice(bytes).map_err(|e| Refusal::new(StatusCode::BAD_REQUEST, "bad_request", Msg::new("api.unreadableBody").with("error", e.to_string())))
}

fn invalid(e: impl Into<anyhow::Error>) -> Refusal {
    Refusal::from(ApiError::from(e.into())).code("bad_request")
}

/// Le fil d'Admin dit qui a changé quoi depuis un appareil.
fn changed(s: &AppState, by: &Caller, what: &str) {
    if matches!(by.who, Who::Admin) {
        return;
    }
    let msg = Msg::new("events.settingChanged").with("name", by.name(s)).with_msg("what", Msg::new(&format!("rights.what.{what}")));
    s.activity.event("info", msg);
}

/// Un réglage du fichier de Kyber, lu au démarrage de celui-ci.
fn apply_kyber(s: &AppState, id: &str, value: Value) -> Result<(), Refusal> {
    if kyber_value(s, id) == Some(value.clone()) {
        return Ok(());
    }
    s.kyber.apply(&BTreeMap::from([(id.to_string(), Some(value))])).map_err(invalid)?;
    s.restart_pending.store(true, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

fn kyber_value(s: &AppState, id: &str) -> Option<Value> {
    s.kyber.values().ok()?.into_iter().find(|f| f.id == id).map(|f| f.value)
}

/// Un appareil ou des invités se servent de l'ordinateur en ce moment.
fn in_use(s: &AppState) -> Option<Refusal> {
    let who = share_api::occupant(s)?;
    Some(Refusal::new(StatusCode::CONFLICT, "session", Msg::new("rights.inUse").with("name", who.name())).device(who.name()))
}

// --- Vue d'ensemble -----------------------------------------------------------------------

/// `GET /api/computer` : tous les réglages que cette Station ouvre. Une
/// rubrique absente n'existe pas ici : l'app ne la montre pas.
async fn overview(State(s): State<AppState>, Extension(me): Extension<Caller>, via: Option<Extension<Via>>) -> Answer {
    Ok(Json(json!({
        "access": rights::access_of(&s, &me, via.as_ref().map(|v| &v.0)),
        // Un réglage attend un redémarrage de la Station pour valoir.
        "restart_pending": s.restart_pending.load(std::sync::atomic::Ordering::Relaxed),
        "screen": screen_view(&s),
        "sound": sound_view(&s),
        "wake": crate::wake::cards(),
        "waking": wake_others::view(&s),
        "awake": awake_view(&s),
        "idle": idle_view(&s),
        "away": away_view(&s),
        "startup": startup_view(&s).await,
        "titles": titles::settings(&s),
        "share": { "enabled": share_api::enabled(&s), "open": s.share.is_open() },
        "lend": lend_view(&s).await,
        "recordings": recordings_settings(&s).await,
        "update": update_view(&s),
    })))
}

// --- Écrans et son ---------------------------------------------------------------------------

fn screen_view(s: &AppState) -> Value {
    let v = s.display.settings.lock().unwrap().clone();
    json!({
        "trigger": v.trigger,
        "width": v.width,
        "height": v.height,
        "refresh": v.refresh,
        "on_mode_change": v.on_mode_change,
        "hdr": v.hdr,
        // La courbe du bureau en HDR est celle de Windows.
        "hdr_desktop_gamma": cfg!(windows).then_some(v.hdr_desktop_gamma),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScreenBody {
    trigger: Option<Trigger>,
    width: Option<u32>,
    height: Option<u32>,
    refresh: Option<u32>,
    on_mode_change: Option<ModePolicy>,
    hdr: Option<HdrSetting>,
    hdr_desktop_gamma: Option<DesktopGamma>,
}

/// `PUT /api/computer/screen` : seuls les champs donnés changent. Une session
/// en cours garde ses écrans ; le changement vaut à la prochaine connexion.
async fn put_screen(State(s): State<AppState>, Extension(me): Extension<Caller>, bytes: axum::body::Bytes) -> Answer {
    let b: ScreenBody = body(&bytes)?;
    let now = s.display.settings.lock().unwrap().clone();
    let next = VdSettings {
        trigger: b.trigger.unwrap_or(now.trigger),
        width: b.width.unwrap_or(now.width),
        height: b.height.unwrap_or(now.height),
        refresh: b.refresh.unwrap_or(now.refresh),
        on_mode_change: b.on_mode_change.unwrap_or(now.on_mode_change),
        hdr: b.hdr.unwrap_or(now.hdr),
        hdr_desktop_gamma: b.hdr_desktop_gamma.unwrap_or(now.hdr_desktop_gamma),
    };
    Mode { width: next.width, height: next.height, refresh: next.refresh }.validate().map_err(invalid)?;
    s.update_settings(|st| st.virtual_display = next.clone()).map_err(invalid)?;
    *s.display.settings.lock().unwrap() = next;
    changed(&s, &me, "screen");
    Ok(Json(json!({ "screen": screen_view(&s) })))
}

/// `POST /api/computer/screen/try` : l'écran virtuel au mode par défaut
/// pendant 15 s, puis les écrans reviennent d'eux-mêmes.
async fn try_screen(State(s): State<AppState>, Extension(me): Extension<Caller>) -> Answer {
    if let Some(refusal) = in_use(&s) {
        return Err(refusal);
    }
    let v = s.display.settings.lock().unwrap().clone();
    let mode = Mode { width: v.width, height: v.height, refresh: v.refresh };
    // Un autre client de Kyber (sans app KyberNow) a pu prendre les écrans.
    let d = s.display.clone();
    if blocking(move || Ok(!d.status()["session"].is_null())).await? || s.preparing.load(std::sync::atomic::Ordering::SeqCst) > 0 {
        return Err(Refusal::new(StatusCode::CONFLICT, "session", Msg::new("share.busy")));
    }
    rights::still_open(&s, &me)?;
    let d = s.display.clone();
    blocking(move || d.start(Origin::Test, mode, None, None, Some(TRY_FOR), None)).await?;
    changed(&s, &me, "screenTry");
    Ok(Json(json!({ "ok": true, "seconds": TRY_FOR.as_secs() })))
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RestoreBody {
    /// Même si un appareil est en session (elle perd ses écrans).
    #[serde(default)]
    force: bool,
}

/// `POST /api/computer/screen/restore` : « Rallumer mes écrans ».
async fn restore_screens(State(s): State<AppState>, Extension(me): Extension<Caller>, bytes: axum::body::Bytes) -> Answer {
    let b: RestoreBody = if bytes.iter().all(u8::is_ascii_whitespace) { RestoreBody::default() } else { body(&bytes)? };
    if !b.force
        && let Some(refusal) = in_use(&s)
    {
        return Err(refusal);
    }
    let d = s.display.clone();
    blocking(move || {
        d.stop("écrans rallumés depuis un appareil");
        Ok(())
    })
    .await?;
    changed(&s, &me, "screenRestore");
    Ok(Json(json!({ "ok": true })))
}

fn sound_view(s: &AppState) -> Value {
    let a = s.audio.settings.lock().unwrap().clone();
    json!({ "trigger": a.trigger, "channels": a.channels, "quality": kyber_value(s, "audio.quality") })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SoundBody {
    trigger: Option<Trigger>,
    channels: Option<Channels>,
    /// `standard`, `hd`, `studio` : vaut après un redémarrage de la Station.
    quality: Option<String>,
}

async fn put_sound(State(s): State<AppState>, Extension(me): Extension<Caller>, bytes: axum::body::Bytes) -> Answer {
    let b: SoundBody = body(&bytes)?;
    // La qualité d'abord : une valeur refusée ne laisse rien à moitié fait.
    if let Some(quality) = b.quality {
        apply_kyber(&s, "audio.quality", json!(quality))?;
    }
    let mut next = s.audio.settings.lock().unwrap().clone();
    next.trigger = b.trigger.unwrap_or(next.trigger);
    next.channels = b.channels.unwrap_or(next.channels);
    s.update_settings(|st| st.virtual_audio = next.clone()).map_err(invalid)?;
    *s.audio.settings.lock().unwrap() = next;
    changed(&s, &me, "sound");
    Ok(Json(json!({ "sound": sound_view(&s), "restart_pending": s.restart_pending.load(std::sync::atomic::Ordering::Relaxed) })))
}

// --- Veille et démarrage ------------------------------------------------------------------------

fn awake_view(s: &AppState) -> Value {
    json!({ "session": s.settings.lock().unwrap().power.stay_awake })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AwakeBody {
    /// « Rester éveillé pendant une session ».
    session: bool,
}

/// `PUT /api/computer/awake` : vaut tout de suite, session en cours comprise.
/// Le prêt activé garde l'ordinateur éveillé quoi qu'il en soit.
async fn put_awake(State(s): State<AppState>, Extension(me): Extension<Caller>, bytes: axum::body::Bytes) -> Answer {
    let b: AwakeBody = body(&bytes)?;
    s.update_settings(|st| st.power.stay_awake = b.session).map_err(invalid)?;
    changed(&s, &me, "awake");
    Ok(Json(json!({ "awake": awake_view(&s) })))
}

fn idle_view(s: &AppState) -> Value {
    json!({ "minutes": crate::idle::minutes(s), "choices": crate::idle::CHOICES })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IdleBody {
    /// « Sessions inactives » : 0 (jamais), 15, 30 ou 60 minutes.
    minutes: u32,
}

/// `PUT /api/computer/idle` : vaut au signe de vie suivant, session en cours
/// comprise ; une durée raccourcie laisse toujours les deux minutes de l'avis.
async fn put_idle(State(s): State<AppState>, Extension(me): Extension<Caller>, bytes: axum::body::Bytes) -> Answer {
    let b: IdleBody = body(&bytes)?;
    if !crate::idle::CHOICES.contains(&b.minutes) {
        return Err(Refusal::new(StatusCode::BAD_REQUEST, "bad_request", Msg::new("rights.badBody")));
    }
    s.update_settings(|st| st.idle.minutes = b.minutes).map_err(invalid)?;
    changed(&s, &me, "idle");
    Ok(Json(json!({ "idle": idle_view(&s) })))
}

/// « Hors de chez vous » ; `null` sans relais réglé. L'accès lui-même se règle dans Admin.
fn away_view(s: &AppState) -> Value {
    let relay = s.settings.lock().unwrap().relay.clone();
    relay.addr().map_or(Value::Null, |_| json!({ "remote_access": relay.remote_access, "direct": relay.direct }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AwayBody {
    /// « Connexion directe » (docs/connexion-directe.md).
    direct: bool,
}

/// `PUT /api/computer/away` : tout de suite, session en cours comprise. `409
/// away_off` : il faut d'abord « Accès hors de chez vous », dans Admin.
async fn put_away(State(s): State<AppState>, Extension(me): Extension<Caller>, bytes: axum::body::Bytes) -> Answer {
    let b: AwayBody = body(&bytes)?;
    let relay = s.settings.lock().unwrap().relay.clone();
    if b.direct && !(relay.remote_access && relay.addr().is_some()) {
        return Err(Refusal::new(StatusCode::CONFLICT, "away_off", Msg::new("rights.awayOff")));
    }
    if crate::direct::set(&s, b.direct).map_err(invalid)? {
        changed(&s, &me, "direct");
    }
    Ok(Json(json!({ "away": away_view(&s) })))
}

/// Le vrai réglage du système ; `null` s'il ne se lit pas : rien à montrer.
async fn startup_view(s: &AppState) -> Value {
    let s = s.clone();
    let on = blocking(move || Ok(s.autostart.state())).await.unwrap_or(None);
    on.map_or(Value::Null, |on| json!({ "with_computer": on }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartupBody {
    /// « Démarrer la Station avec l'ordinateur ».
    with_computer: bool,
    /// La personne a lu que l'ordinateur ne sera plus joignable à distance une
    /// fois éteint puis rallumé.
    #[serde(default)]
    confirm: bool,
}

/// `PUT /api/computer/startup` : la Station en marche n'est pas touchée.
/// Couper demande `confirm` : `409 confirm`, avec ce que cela change.
async fn put_startup(State(s): State<AppState>, Extension(me): Extension<Caller>, bytes: axum::body::Bytes) -> Answer {
    let b: StartupBody = body(&bytes)?;
    if !b.with_computer && !b.confirm {
        return Err(Refusal::new(StatusCode::CONFLICT, "confirm", Msg::new("rights.startupOff")));
    }
    let st = s.clone();
    blocking(move || st.autostart.set(b.with_computer)).await?;
    changed(&s, &me, if b.with_computer { "startupOn" } else { "startupOff" });
    Ok(Json(json!({ "startup": startup_view(&s).await })))
}

// --- Réveil entre ordinateurs (docs/reveil.md) ------------------------------------------------------

fn waking(s: &AppState) -> Answer {
    Ok(Json(json!({ "waking": wake_others::view(s) })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WakeOthersBody {
    /// « Peut réveiller vos autres ordinateurs ».
    enabled: bool,
}

async fn put_wake_others(State(s): State<AppState>, Extension(me): Extension<Caller>, bytes: axum::body::Bytes) -> Answer {
    let b: WakeOthersBody = body(&bytes)?;
    wake_others::set_others(&s, b.enabled)?;
    changed(&s, &me, "wakeOthers");
    waking(&s)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WakeByBody {
    /// L'ordinateur choisi, ou `null` : Auto.
    computer: Option<String>,
    /// `wake_pass.changes`, quand ce choix a été fait pendant que l'ordinateur dormait.
    changes: Option<u64>,
}

async fn put_wake_by(State(s): State<AppState>, Extension(me): Extension<Caller>, bytes: axum::body::Bytes) -> Answer {
    let b: WakeByBody = body(&bytes)?;
    wake_others::set_by(&s, b.computer.as_deref(), b.changes)?;
    changed(&s, &me, "wakeBy");
    waking(&s)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WakeComputerBody {
    name: Option<String>,
    /// « {n} peut être réveillé d'ici ».
    allowed: Option<bool>,
}

/// `PUT /api/computer/wake/computers/{id}` : un appareil de confiance présente
/// un autre de ses ordinateurs. L'app n'en donne que l'identité : la suite se
/// dit entre les deux Stations.
async fn put_wake_computer(State(s): State<AppState>, Extension(me): Extension<Caller>, Path(id): Path<String>, bytes: axum::body::Bytes) -> Answer {
    let b: WakeComputerBody = body(&bytes)?;
    if wake_others::introduce(&s, &me, &id, b.name.as_deref(), b.allowed)? || b.allowed.is_some() {
        changed(&s, &me, "wakeComputers");
    }
    waking(&s)
}

async fn forget_wake_computer(State(s): State<AppState>, Extension(me): Extension<Caller>, Path(id): Path<String>) -> Answer {
    wake_others::forget(&s, &id).await?;
    changed(&s, &me, "wakeComputers");
    waking(&s)
}

// --- Applications --------------------------------------------------------------------------------

/// `GET /api/computer/apps` : les apps de l'ordinateur, sans leurs chemins.
async fn apps(State(s): State<AppState>) -> Answer {
    catalogue(&s, false).await
}

async fn refresh_apps(State(s): State<AppState>) -> Answer {
    catalogue(&s, true).await
}

async fn catalogue(s: &AppState, again: bool) -> Answer {
    let launcher = s.launcher.clone();
    let c = blocking(move || {
        let c = launcher.catalogue();
        Ok(if again || c.refreshed_at == 0 { launcher.refresh() } else { c })
    })
    .await?;
    Ok(Json(json!({
        "refreshed_at": c.refreshed_at,
        "suggestions": c.suggestions.iter().map(|x| json!({ "kind": x.kind, "target": x.target, "name": x.name, "icon": x.icon })).collect::<Vec<_>>(),
        "apps": c.apps.iter().map(|x| json!({ "kind": LaunchKind::App, "target": x.id, "name": x.name, "icon": x.icon })).collect::<Vec<_>>(),
        "error": c.error,
    })))
}

async fn app_icon(state: State<AppState>, name: Path<String>) -> Response {
    crate::api::app_icon(state, name).await
}

/// Une app choisie depuis un appareil : du catalogue seulement. Un fichier de
/// l'ordinateur (« Autre… ») se choisit dans Admin.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AppChoice {
    kind: LaunchKind,
    target: String,
    #[serde(default)]
    close_at_end: bool,
    #[serde(default)]
    skip_desktop: bool,
}

async fn launch_of(s: &AppState, choice: AppChoice) -> Result<Launch, Refusal> {
    let launcher = s.launcher.clone();
    let c = launcher.catalogue();
    let found = match choice.kind {
        LaunchKind::App => c.apps.iter().find(|a| a.id == choice.target).map(|a| (a.name.clone(), a.icon.clone())),
        kind => c.suggestions.iter().find(|x| x.kind == kind && x.target == choice.target).map(|x| (x.name.clone(), x.icon.clone())),
    };
    let Some((name, icon)) = found else {
        return Err(Refusal::new(StatusCode::BAD_REQUEST, "unknown_app", Msg::new("rights.unknownApp")));
    };
    let launch = Launch {
        kind: choice.kind,
        target: choice.target,
        name,
        icon,
        exe: None,
        close: None,
        close_at_end: choice.close_at_end,
        skip_desktop: choice.skip_desktop,
    };
    Ok(blocking(move || launcher.validate(launch)).await?)
}

fn launch_json(l: &Launch) -> Value {
    json!({ "kind": l.kind, "target": l.target, "name": l.name, "icon": l.icon, "close_at_end": l.close_at_end, "can_close": l.can_close(), "skip_desktop": l.skip_desktop })
}

/// `GET /api/computer/apps/devices` : l'app ouverte au début des sessions de
/// chaque appareil. `id` ne sert qu'ici : l'identifiant d'un appareil n'est
/// jamais donné à un autre.
async fn launches(State(s): State<AppState>) -> Answer {
    let list: Vec<Value> = s
        .activity
        .devices()
        .iter()
        .map(|d| json!({ "id": rights::device_ref(&d.id), "name": d.name, "kind": d.kind, "launch": d.launch.as_ref().map(launch_json) }))
        .collect();
    Ok(Json(json!({ "devices": list })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LaunchBody {
    /// L'app, ou `null` pour ne rien ouvrir.
    launch: Option<AppChoice>,
}

/// `PUT /api/computer/apps/devices/{id}` ; `{id}` : celui de la liste, ou
/// l'identifiant de l'appareil lui-même s'il est connu.
async fn put_launch(State(s): State<AppState>, Extension(me): Extension<Caller>, Path(id): Path<String>, bytes: axum::body::Bytes) -> Answer {
    let b: LaunchBody = body(&bytes)?;
    let device = s
        .activity
        .devices()
        .into_iter()
        .find(|d| rights::device_ref(&d.id) == id || d.id == id)
        .ok_or_else(|| Refusal::new(StatusCode::NOT_FOUND, "unknown_device", Msg::new("rights.unknown")))?;
    let launch = match b.launch {
        Some(choice) => Some(launch_of(&s, choice).await?),
        None => None,
    };
    rights::still_open(&s, &me)?;
    s.activity.set_launch(&device.id, launch);
    changed(&s, &me, "apps");
    launches(State(s)).await
}

// --- Invités ------------------------------------------------------------------------------------------

fn share_view(s: &AppState) -> Value {
    json!({ "enabled": share_api::enabled(s), "share": share_api::current_view(s) })
}

async fn get_share(State(s): State<AppState>) -> Answer {
    Ok(Json(share_view(&s)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShareBody {
    /// « Autoriser le partage » (`network.multi_client`).
    enabled: Option<bool>,
    /// « Laisser les invités parler », pour le partage en cours.
    guests_speak: Option<bool>,
}

async fn put_share(State(s): State<AppState>, Extension(me): Extension<Caller>, bytes: axum::body::Bytes) -> Answer {
    let b: ShareBody = body(&bytes)?;
    if let Some(on) = b.guests_speak {
        let _ = share_api::set_guests_speak(&s, on).await?;
    }
    if let Some(on) = b.enabled {
        rights::still_open(&s, &me)?;
        apply_kyber(&s, "network.multi_client", json!(on))?;
        if !on {
            share_api::close_share(&s).await;
        }
        changed(&s, &me, "share");
    }
    Ok(Json(share_view(&s)))
}

async fn close_share(State(s): State<AppState>) -> Answer {
    share_api::close_share(&s).await;
    Ok(Json(share_view(&s)))
}

async fn new_share_code(State(s): State<AppState>) -> Answer {
    let _ = share_api::new_code(&s).await?;
    Ok(Json(share_view(&s)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GuestBody {
    role: share::Role,
}

async fn guest_role(State(s): State<AppState>, Path(id): Path<String>, bytes: axum::body::Bytes) -> Answer {
    let b: GuestBody = body(&bytes)?;
    let _ = share_api::change_role(&s, &id, b.role).await?;
    Ok(Json(share_view(&s)))
}

async fn remove_guest(State(s): State<AppState>, Path(id): Path<String>) -> Answer {
    let _ = share_api::remove_guest(&s, &id).await?;
    Ok(Json(share_view(&s)))
}

async fn answer_guest(State(s): State<AppState>, Path((id, action)): Path<(String, String)>) -> Answer {
    let _ = share_api::answer_request(&s, &id, &action).await?;
    Ok(Json(share_view(&s)))
}

// --- Prêt ------------------------------------------------------------------------------------------------

/// Les réglages du prêt ; code, demandes et reprise : `/api/lend/*`.
async fn lend_view(s: &AppState) -> Value {
    let mut v = lend_api::settings_async(s).await;
    v["available"] = json!(lend_api::available());
    v["apps"] = lend_api::settings(s).apps.iter().map(launch_json).collect();
    v
}

async fn get_lend(State(s): State<AppState>) -> Answer {
    Ok(Json(lend_view(&s).await))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LendBody {
    enabled: Option<bool>,
    steam: Option<bool>,
    /// Les apps permises, du catalogue ; celles choisies dans Admin restent
    /// permises si elles sont dans la liste.
    apps: Option<Vec<AppChoice>>,
    host_name: Option<String>,
    /// « Durée proposée » : 3600, 7200, 14400, ou `null` sans limite.
    #[serde(default, deserialize_with = "lend_api::given")]
    duration: Option<Option<u64>>,
}

async fn put_lend(State(s): State<AppState>, Extension(me): Extension<Caller>, bytes: axum::body::Bytes) -> Answer {
    let b: LendBody = body(&bytes)?;
    let apps = match b.apps {
        Some(choices) => {
            let known = lend_api::settings(&s).apps;
            let mut list = Vec::new();
            for choice in choices.into_iter().take(lend_api::MAX_APPS_FROM_DEVICE) {
                match known.iter().find(|a| a.kind == choice.kind && a.target == choice.target) {
                    Some(a) => list.push(a.clone()),
                    None => list.push(launch_of(&s, choice).await?),
                }
            }
            Some(list)
        }
        None => None,
    };
    rights::still_open(&s, &me)?;
    lend_api::change_settings(&s, lend_api::Change { enabled: b.enabled, steam: b.steam, apps, host_name: b.host_name, duration: b.duration })?;
    changed(&s, &me, "lend");
    Ok(Json(lend_view(&s).await))
}

/// Les amis et leurs créneaux. Leur identifiant de connexion, leur mot de
/// passe, l'ajout et le retrait restent dans Admin : ils décident qui entre.
fn friend_json(f: &lend::Friend) -> Value {
    json!({ "id": f.id, "name": f.name, "enabled": f.enabled, "slots": f.slots, "last_used": f.last_used })
}

async fn friends(State(s): State<AppState>) -> Answer {
    Ok(Json(json!({ "friends": s.friends.all().iter().map(friend_json).collect::<Vec<_>>() })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FriendSlots {
    slots: Vec<lend::Slot>,
}

async fn put_friend(State(s): State<AppState>, Extension(me): Extension<Caller>, Path(id): Path<String>, bytes: axum::body::Bytes) -> Answer {
    let b: FriendSlots = body(&bytes)?;
    let change = lend::FriendBody { slots: Some(b.slots), ..Default::default() };
    let friend = s
        .friends
        .update(&id, &change, None)
        .map_err(invalid)?
        .ok_or_else(|| Refusal::new(StatusCode::NOT_FOUND, "unknown_friend", Msg::new("lend.unknownFriend")))?;
    changed(&s, &me, "slots");
    Ok(Json(friend_json(&friend)))
}

// --- Enregistrements ------------------------------------------------------------------------------------------

async fn recordings_settings(s: &AppState) -> Value {
    recording::admin_get(State(s.clone())).await.0["settings"].clone()
}

async fn get_recordings(State(s): State<AppState>) -> Answer {
    Ok(recording::admin_get(State(s)).await)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordingsBody {
    allowed: Option<bool>,
    keep_days: Option<u32>,
    /// Vide : Vidéos › KyberNow. Sinon un dossier de l'utilisateur de l'ordinateur.
    folder: Option<String>,
}

/// Un dossier choisi depuis un appareil : dans le dossier personnel de
/// l'utilisateur, sans lien ni chemin réseau. La Station écrit avec tous les
/// droits (service) : un partage réseau lui ferait présenter les siens
/// ailleurs, un lien écrire n'importe où. Un autre disque se choisit dans Admin.
fn folder_allowed(folder: &FsPath, home: &FsPath) -> bool {
    // Ni remontée, ni flux caché (`dossier:flux`, Windows).
    let plain = |p: &FsPath| {
        p.components().all(|c| match c {
            Component::ParentDir | Component::CurDir => false,
            Component::Normal(n) => !n.to_string_lossy().contains(':'),
            _ => true,
        })
    };
    let text = folder.to_string_lossy();
    folder.is_absolute()
        && !text.starts_with("\\\\")
        && !text.starts_with("//")
        && plain(folder)
        && folder != home
        && folder.starts_with(home)
        && folder.parent().is_some_and(FsPath::is_dir)
        && recording::no_link_in(folder)
}

async fn put_recordings(State(s): State<AppState>, Extension(me): Extension<Caller>, bytes: axum::body::Bytes) -> Answer {
    let b: RecordingsBody = body(&bytes)?;
    if let Some(folder) = b.folder.as_deref().map(str::trim).filter(|f| !f.is_empty()) {
        let folder = PathBuf::from(folder);
        let ok = blocking(move || Ok(recording::home_folder().is_some_and(|home| folder_allowed(&folder, &home)))).await?;
        if !ok {
            return Err(Refusal::new(StatusCode::BAD_REQUEST, "bad_folder", Msg::new("rights.badFolder")));
        }
    }
    rights::still_open(&s, &me)?;
    let view = recording::admin_settings(State(s.clone()), Json(recording::SettingsBody::new(b.allowed, b.folder, b.keep_days))).await?;
    changed(&s, &me, "recordings");
    Ok(view)
}

async fn delete_recording(state: State<AppState>, Extension(me): Extension<Caller>, name: Path<String>) -> Answer {
    let s = state.0.clone();
    let view = recording::admin_delete(state, name).await?;
    changed(&s, &me, "recordingDeleted");
    Ok(view)
}

// --- Mise à jour ---------------------------------------------------------------------------------------------

/// Installer et redémarrer : `/api/stream/station/*`. Revenir à la version
/// précédente reste dans Admin.
fn update_view(s: &AppState) -> Value {
    let v = s.updater.status();
    json!({
        "current": v["current"], "channel": v["channel"], "latest": v["latest"], "available": v["available"], "notes": v["notes"],
        "installable": v["installable"], "requires_setup": v["requires_setup"], "installing": v["installing"],
    })
}

async fn get_update(State(s): State<AppState>) -> Answer {
    Ok(Json(update_view(&s)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateBody {
    channel: crate::update::Channel,
}

/// « Versions reçues » : Stables, ou Bêta.
async fn put_update(State(s): State<AppState>, Extension(me): Extension<Caller>, bytes: axum::body::Bytes) -> Answer {
    let b: UpdateBody = body(&bytes)?;
    if s.settings.lock().unwrap().update_channel != b.channel {
        s.update_settings(|st| st.update_channel = b.channel).map_err(invalid)?;
        s.updater.set_channel(b.channel);
        changed(&s, &me, "channel");
        let u = s.updater.clone();
        blocking(move || Ok(u.check())).await?;
    }
    Ok(Json(update_view(&s)))
}

// --- Appareils ------------------------------------------------------------------------------------------------

/// `GET /api/computer/devices` : le nom et le rôle de chacun, jamais son compte.
async fn devices(State(s): State<AppState>, Extension(me): Extension<Caller>) -> Answer {
    Ok(Json(rights::device_view(&s, &me)))
}

/// `PUT /api/computer/devices/{id}` `{"role"}` : un appareil de confiance en
/// ajoute un autre, ou renonce à son propre droit. Sur le réseau de
/// l'ordinateur seulement : donner un droit se fait sur place.
async fn put_device(State(s): State<AppState>, Extension(me): Extension<Caller>, via: Option<Extension<Via>>, Path(id): Path<String>, bytes: axum::body::Bytes) -> Answer {
    let b: RoleBody = body(&bytes)?;
    if via.is_some() {
        return Err(Refusal::new(StatusCode::FORBIDDEN, "network_only", Msg::new("rights.networkOnly")));
    }
    let by = (!matches!(me.who, Who::Admin)).then_some(&me);
    rights::set_role(&s, &id, b.role, by, None)?;
    Ok(Json(rights::device_view(&s, &me)))
}
