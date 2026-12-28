//! Les titres pour les appareils, les invités et les emprunteurs
//! (docs/titres.md, « Routes ») ; leurs réglages, pour un appareil de confiance.

use axum::body::Bytes;
use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::Json;
use kybernow_tunnel::StreamKind;
use kybernow_tunnel::access::{Right, Use};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::book::{Eyes, Guests, Seen};
use super::{Title, is_id, pictures};
use crate::AppState;
use crate::api::Refusal;
use crate::i18n::Msg;
use crate::relay::Via;
use crate::rights::{self, Caller, Role, Who};

fn refused(status: StatusCode, code: &'static str, key: &str) -> Refusal {
    Refusal::new(status, code, Msg::new(key))
}

/// Une page servie par le relais passe en clair chez lui : ni noms ni images.
fn private(via: Option<&Via>) -> bool {
    via.is_none_or(|v| v.kind == StreamKind::AdminTls)
}

/// Qui regarde : l'appareil, d'après son rôle.
fn eyes(s: &AppState, headers: &HeaderMap, via: Option<&Via>) -> Result<Eyes, Refusal> {
    if !private(via) {
        return Err(refused(StatusCode::FORBIDDEN, "relay_forbidden", "relay.forbidden"));
    }
    // Un compte KyberNow qui n'a pas le droit d'ouvrir une session regarde, au mieux.
    if let Some(found) = crate::accounts::authorize(s, headers, None, Use::Reusable, false) {
        let rights = found.map_err(|d| Refusal::new(d.status(), d.code(), d.msg()))?.claims.rights;
        if !rights.has(Right::Session) {
            return if rights.has(Right::View) { Ok(Eyes::Guest) } else { Err(refused(StatusCode::FORBIDDEN, "no_right", "rights.noRight")) };
        }
    }
    Ok(eyes_of(&rights::caller(s, headers)?))
}

fn eyes_of(c: &Caller) -> Eyes {
    let id = c.id().unwrap_or_else(|| "admin".into());
    match c.role {
        Role::Trusted => Eyes::Owner(id),
        Role::Legacy | Role::Added => Eyes::Device(id),
        Role::Invited => Eyes::Guest,
    }
}

fn can_change(eyes: &Eyes) -> bool {
    matches!(eyes, Eyes::Owner(_))
}

fn one(t: &Seen) -> Value {
    json!({
        "id": t.title.id,
        "name": t.title.name,
        "kind": t.title.kind,
        "source": t.title.source,
        "image": t.title.image,
        "favourite": t.favourite,
        "opened": t.play.as_ref().map(|p| json!({ "at": p.at, "seconds": p.seconds })),
    })
}

/// L'empreinte d'une liste : elle change dès que l'app verrait autre chose.
fn version(v: &Value) -> String {
    hex::encode(&Sha256::digest(v.to_string().as_bytes())[..12])
}

/// La liste telle que `eyes` la voit.
fn list(s: &AppState, eyes: &Eyes) -> Value {
    let c = s.launcher.catalogue();
    let reading = c.titles.is_none();
    let titles = c.titles.unwrap_or_default();
    let seen = s.launcher.book.seen(&titles, eyes, false);
    // « Reprendre » : le dernier ouvert, en tête de liste.
    let resume = seen.first().filter(|t| t.recent > 0).map(|t| t.title.id.clone());
    let seen: Vec<Value> = seen.iter().map(one).collect();
    let mut v = json!({
        "show": s.launcher.book.show() && (*eyes != Eyes::Guest || s.launcher.book.guests() != Guests::None),
        "reading": reading,
        "can_launch": *eyes != Eyes::Guest,
        "can_change": can_change(eyes),
        "resume": resume,
        // Titres laissés de côté ; un invité n'a pas à savoir qu'il y en a d'autres.
        "cut": if *eyes == Eyes::Guest || !s.launcher.book.show() { 0 } else { c.cut },
        "titles": seen,
    });
    v["version"] = json!(version(&v));
    v
}

/// Un appareil regarde : relire si quelque chose a changé, sauf pendant une
/// session, un partage ou un prêt.
fn look(s: &AppState) {
    let me = s.clone();
    s.launcher.look(std::sync::Arc::new(move || busy(&me)));
}

fn busy(s: &AppState) -> bool {
    s.activity.live().is_some() || s.share.is_open() || s.lend.loan().is_some() || s.preparing.load(std::sync::atomic::Ordering::SeqCst) > 0
}

/// `titles` de `info` : `null` pour qui ne voit rien.
pub fn info(s: &AppState, headers: &HeaderMap, via: Option<&Via>) -> Value {
    let Ok(eyes) = eyes(s, headers, via) else { return Value::Null };
    look(s);
    let v = list(s, &eyes);
    if v["show"] == json!(true) || eyes != Eyes::Guest { json!({ "show": v["show"], "version": v["version"] }) } else { Value::Null }
}

/// `GET /api/titles`.
pub async fn titles(State(s): State<AppState>, headers: HeaderMap, via: Option<Extension<Via>>) -> Result<Response, Refusal> {
    let eyes = eyes(&s, &headers, via.as_ref().map(|v| &v.0))?;
    look(&s);
    let v = list(&s, &eyes);
    let tag = format!("\"{}\"", v["version"].as_str().unwrap_or_default());
    let same = headers.get(header::IF_NONE_MATCH).and_then(|h| h.to_str().ok()) == Some(tag.as_str());
    let head = [(header::ETAG, tag), (header::CACHE_CONTROL, "private, no-cache".into())];
    Ok(if same { (StatusCode::NOT_MODIFIED, head).into_response() } else { (head, Json(v)).into_response() })
}

/// `GET /api/titles/image/{name}` : une image de la liste de cet appareil.
/// Un appareil de confiance voit aussi celles des titres cachés (réglages).
pub async fn image(State(s): State<AppState>, headers: HeaderMap, via: Option<Extension<Via>>, Path(name): Path<String>) -> Result<Response, Refusal> {
    let eyes = eyes(&s, &headers, via.as_ref().map(|v| &v.0))?;
    picture(&s, &eyes, &name).await
}

async fn picture(s: &AppState, eyes: &Eyes, name: &str) -> Result<Response, Refusal> {
    let gone = || refused(StatusCode::NOT_FOUND, "unknown_image", "titles.noImage");
    let titles = s.launcher.titles().unwrap_or_default();
    let all = can_change(eyes);
    if !pictures::is_name(name) || !s.launcher.book.seen(&titles, eyes, all).iter().any(|t| t.title.image.as_deref() == Some(name)) {
        return Err(gone());
    }
    let path = s.launcher.picture_path(name).ok_or_else(gone)?;
    let bytes = tokio::fs::read(path).await.map_err(|_| gone())?;
    // Le nom suit le contenu : l'app la garde sans la redemander.
    Ok(([(header::CONTENT_TYPE, pictures::mime(name)), (header::CACHE_CONTROL, "private, max-age=31536000, immutable")], bytes).into_response())
}

/// Le titre que demande un appareil au début de sa session, s'il a le droit de
/// le voir et de le lancer. `Err` : rien ne dit s'il existe.
pub fn wanted(s: &AppState, headers: &HeaderMap, via: Option<&Via>, id: &str) -> Result<(Title, String), ()> {
    let eyes = eyes(s, headers, via).map_err(|_| ())?;
    let (Eyes::Owner(who) | Eyes::Device(who)) = &eyes else { return Err(()) };
    if !is_id(id) {
        return Err(());
    }
    let titles = s.launcher.titles().unwrap_or_default();
    let seen = s.launcher.book.seen(&titles, &eyes, false);
    seen.iter().find(|t| t.title.id == id).map(|t| (t.title.clone(), who.clone())).ok_or(())
}

// --- Invités et emprunteurs --------------------------------------------------------

#[derive(Deserialize)]
pub struct GuestBody {
    guest: String,
    /// Une image de la liste, au lieu de la liste.
    #[serde(default)]
    image: Option<String>,
}

/// `POST /api/share/titles` : ce que l'hôte laisse voir à ses invités.
pub async fn guest(State(s): State<AppState>, headers: HeaderMap, via: Option<Extension<Via>>, Json(body): Json<GuestBody>) -> Result<Response, Refusal> {
    if !private(via.as_ref().map(|v| &v.0)) {
        return Err(refused(StatusCode::FORBIDDEN, "relay_forbidden", "relay.forbidden"));
    }
    if !s.share.knows(&body.guest, &crate::share_api::guest_secret(&headers)) {
        return Err(refused(StatusCode::NOT_FOUND, "unknown_guest", "share.noShare"));
    }
    match body.image {
        Some(name) => picture(&s, &Eyes::Guest, &name).await,
        None => Ok(([(header::CACHE_CONTROL, "no-store")], Json(list(&s, &Eyes::Guest))).into_response()),
    }
}

/// La liste d'un emprunteur : les apps permises dans Prêt (`lend_api`), dans
/// la même forme, icône comprise.
pub fn lent(apps: Vec<(String, String, Option<std::path::PathBuf>)>) -> Value {
    let mut used = 0;
    let titles: Vec<Value> = apps
        .into_iter()
        .map(|(id, name, icon)| json!({ "id": id, "name": name, "kind": "app", "source": "app", "image": null, "data": icon.map(|p| pictures::inline(&p, &mut used)), "favourite": false, "opened": null }))
        .collect();
    let mut v = json!({ "show": true, "reading": false, "can_launch": true, "can_change": false, "titles": titles });
    v["version"] = json!(version(&v));
    v
}

// --- Réglages ----------------------------------------------------------------------

/// `titles` de `GET /api/computer`.
pub fn settings(s: &AppState) -> Value {
    let titles = s.launcher.titles();
    let found = titles.as_ref().map_or(0, Vec::len);
    let shown = s.launcher.book.seen(&titles.unwrap_or_default(), &Eyes::Owner(String::new()), true).iter().filter(|t| t.shown).count();
    json!({ "show": s.launcher.book.show(), "guests": s.launcher.book.guests(), "found": found, "shown": shown })
}

fn settings_list(s: &AppState, me: &Caller) -> Value {
    let c = s.launcher.catalogue();
    let mut v = settings(s);
    v["reading"] = json!(c.titles.is_none());
    v["cut"] = json!(c.cut);
    v["left_out"] = json!(c.left_out);
    let titles = c.titles.unwrap_or_default();
    v["titles"] = s
        .launcher
        .book
        .seen(&titles, &eyes_of(me), true)
        .iter()
        .map(|t| {
            let mut v = one(t);
            v["shown"] = json!(t.shown);
            v
        })
        .collect();
    v
}

pub async fn get_settings(State(s): State<AppState>, Extension(me): Extension<Caller>) -> Json<Value> {
    look(&s);
    Json(settings_list(&s, &me))
}

fn body<T: serde::de::DeserializeOwned>(bytes: &Bytes) -> Result<T, Refusal> {
    serde_json::from_slice(bytes).map_err(|e| Refusal::new(StatusCode::BAD_REQUEST, "bad_request", Msg::new("api.unreadableBody").with("error", e.to_string())))
}

fn bad() -> Refusal {
    refused(StatusCode::BAD_REQUEST, "bad_request", "rights.badBody")
}

/// Le fil d'Admin dit qu'un appareil a changé ce réglage, jamais quel titre.
fn changed(s: &AppState, me: &Caller) {
    if !matches!(me.who, Who::Admin) {
        s.activity.event("info", Msg::new("events.settingChanged").with("name", me.name(s)).with_msg("what", Msg::new("rights.what.titles")));
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SettingsBody {
    show: Option<bool>,
    guests: Option<String>,
}

/// `PUT /api/computer/titles`.
pub async fn put_settings(State(s): State<AppState>, Extension(me): Extension<Caller>, bytes: Bytes) -> Result<Json<Value>, Refusal> {
    let b: SettingsBody = body(&bytes)?;
    let guests = b.guests.map(|g| Guests::parse(&g).ok_or_else(bad)).transpose()?;
    s.launcher.book.set(b.show, guests).map_err(crate::api::ApiError::from)?;
    changed(&s, &me);
    Ok(Json(settings_list(&s, &me)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TitleBody {
    favourite: Option<bool>,
    shown: Option<bool>,
}

/// `PUT /api/computer/titles/{id}` : un titre de cet ordinateur.
pub async fn put_title(State(s): State<AppState>, Extension(me): Extension<Caller>, Path(id): Path<String>, bytes: Bytes) -> Result<Json<Value>, Refusal> {
    let b: TitleBody = body(&bytes)?;
    let titles = s.launcher.titles().unwrap_or_default();
    let title = titles.iter().find(|t| t.id == id).ok_or_else(|| refused(StatusCode::NOT_FOUND, "unknown_title", "titles.unknown"))?;
    s.launcher.book.set_title(title, b.favourite, b.shown).map_err(crate::api::ApiError::from)?;
    Ok(Json(settings_list(&s, &me)))
}
