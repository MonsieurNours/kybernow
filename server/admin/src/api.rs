//! Routes JSON de l'interface (`/api/*`).

use std::collections::{BTreeMap, HashMap};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::audio::AudioSettings;
use crate::display::hdr::ScreenLuminance;
use crate::display::{Ability, HdrSetting, HdrWish, Mode, Origin, PolicyChoice, Resize, Screen, Trigger, VdSettings};
use crate::access::PendingAccess;
use crate::activity::{self, DeviceInfo, ModeInfo};
use crate::i18n::{self, Msg};
use crate::launch::{Launch, TitleState, Wanted};
use crate::pairing::{self, RequestError};
use crate::rights::{self, PairedFrom, Role};
use kybernow_tunnel::access::{Right, Use};
use crate::{AppState, auth, gpu, lend_api, logs, preview, schema, service, share_api, station};

pub fn router(state: AppState) -> Router<AppState> {
    Router::new()
        .route("/api/session", get(session))
        .route("/api/setup", post(setup))
        .route("/api/login", post(login))
        // Comptes KyberNow, lot 4 : « Se connecter avec KyberNow », sur le réseau seulement.
        .route("/api/login/kybernow", post(crate::accounts::web_login_start).get(crate::accounts::web_login_return))
        .route("/api/login/kybernow/start", get(crate::accounts::web_login_begin))
        .route("/api/login/kybernow/return", post(crate::accounts::web_login_post))
        // La clé d'Admin à distance (STWIN-17) : ajoutée et demandée de bout en bout, sur le nom de la Station.
        .route("/api/login/key", post(crate::remote_keys::login))
        .route("/api/login/key/options", post(crate::remote_keys::login_options))
        .route("/api/login/key/add", get(crate::remote_keys::add_page).post(crate::remote_keys::add))
        .route("/api/login/key/add/options", post(crate::remote_keys::add_options))
        // L'écran dans un navigateur, depuis le relais (docs/ouvrir-dans-le-navigateur.md).
        .route("/api/login/ecran", get(crate::screen::return_page).post(crate::screen::begin))
        .route("/api/login/ecran/start", get(crate::screen::start))
        .route("/api/login/ecran/cle", post(crate::screen::finish))
        .route("/api/ecran/session", get(crate::screen::session).delete(crate::screen::quit))
        .route("/api/ecran/prepare", post(crate::screen::prepare))
        .route("/api/ecran/beat", post(crate::screen::beat))
        .route("/api/ecran/end", post(crate::screen::stop))
        .route("/api/ecran/watch", post(crate::screen::watch_screen))
        .route("/api/ecran/join", post(crate::screen::join))
        .route("/api/logout", post(logout))
        .route("/api/password", post(change_password))
        .route("/api/status", get(status))
        .route("/api/local/state", get(local_state))
        .route("/api/local/end", post(local_end))
        .route("/api/local/recording/stop", post(local_recording_stop))
        .route("/api/local/startup", post(local_startup))
        .route("/api/local/pair/{id}/{action}", post(local_pair_answer))
        .route("/api/local/update", get(local_update))
        .route("/api/local/update/check", post(local_update_check))
        .route("/api/local/update/install", post(local_update_install))
        .route("/api/local/station/restart", post(local_station_restart))
        // Comptes KyberNow depuis l'installateur de la Station (docs/comptes.md, « Dans les installateurs »).
        .route("/api/local/account", get(crate::accounts::local_get))
        .route("/api/local/account/relay", put(crate::accounts::local_relay))
        .route("/api/local/password", put(crate::accounts::local_password))
        .route("/api/local/account/attach", post(crate::accounts::local_attach).delete(crate::accounts::local_cancel))
        .route("/api/local/account/enroll", post(crate::accounts::local_enroll))
        // KyberNow Share depuis le PC (icône près de l'horloge, ou accueil d'Admin avec sa session).
        .route("/api/local/displays", get(share_api::local_displays))
        .route("/api/local/share", get(share_api::local_get).delete(share_api::local_close))
        .route("/api/local/share/open", post(share_api::local_open))
        .route("/api/local/share/code", post(share_api::local_code))
        .route("/api/local/share/speak", post(share_api::local_speak))
        .route("/api/local/share/guest/{id}", post(share_api::local_guest_role).delete(share_api::local_guest_remove))
        .route("/api/local/share/guest/{id}/{action}", post(share_api::local_guest_answer))
        // Prêt de l'ordinateur depuis le PC (icône, ou Admin avec sa session).
        .route("/api/local/lend", get(lend_api::local_get))
        .route("/api/local/lend/code", post(lend_api::local_code).delete(lend_api::local_code_cancel))
        .route("/api/local/lend/requests/{id}", post(lend_api::local_answer))
        .route("/api/local/lend/take-back", post(lend_api::local_take_back))
        // L'agent de console du prêt (`kybernow-tray.exe --console`).
        .route("/api/local/lend/console", get(lend_api::console_get))
        .route("/api/local/lend/console/ready", post(lend_api::console_ready))
        .route("/api/local/lend/console/beat", post(lend_api::console_beat))
        .route("/api/local/lend/console/launch", post(lend_api::console_launch))
        .route("/api/local/lend/console/played", post(lend_api::console_played))
        .route("/api/local/lend/console/give-back", post(lend_api::console_give_back))
        .route("/api/local/lend/console/take-back", post(lend_api::console_take_back))
        .route("/api/local/lend/console/ended", post(lend_api::console_ended))
        // Les comptes Steam de l'hôte, gardés par Admin pendant le prêt (Windows, STWIN-14).
        .route(
            "/api/local/lend/console/steam/keep",
            post(lend_api::console_steam_keep).layer(axum::extract::DefaultBodyLimit::max(4 * crate::lend_steam::MAX_BYTES)),
        )
        .route("/api/local/lend/console/steam/back", post(lend_api::console_steam_back))
        .route("/api/local/lend/console/steam/restored", post(lend_api::console_steam_restored))
        .route("/api/local/lend/icons/{name}", get(lend_api::console_icon))
        .route("/api/schema", get(schema_route))
        .route("/api/config", get(config).put(update_config))
        .route("/api/config/raw", get(raw_config).put(update_raw_config))
        .route("/api/users", get(users))
        .route("/api/users/{username}", put(upsert_user).delete(delete_user))
        .route("/api/service/{action}", post(service_action))
        .route("/api/logs", get(log_list))
        .route("/api/logs/{name}", get(log_tail))
        .route("/api/display", get(display_status))
        .route("/api/display/settings", put(display_settings))
        .route("/api/display/test", post(display_test))
        .route("/api/display/stop", post(display_stop))
        .route("/api/audio", get(audio_status))
        .route("/api/audio/settings", put(audio_settings))
        .route("/api/update", get(update_status).put(update_channel))
        .route("/api/update/check", post(update_check))
        .route("/api/update/install", post(update_install))
        .route("/api/update/rollback", post(update_rollback))
        // La Station entière (Kyber et Admin), depuis Admin.
        .route("/api/station/restart", post(admin_station_restart))
        .route("/api/devices", get(devices))
        .route("/api/devices/{id}", axum::routing::delete(forget_device))
        .route("/api/devices/{id}/launch", put(set_launch))
        // Ce que chaque appareil peut faire (docs/droits.md) : rôles et avis d'après la mise à jour.
        .route("/api/rights", get(get_rights))
        .route("/api/near/consents", get(crate::near_api::all_consents))
        .route("/api/near/consents/{id}", axum::routing::delete(crate::near_api::admin_revoke))
        .route("/api/near/settings", put(crate::near_api::admin_settings))
        .route("/api/rights/review", post(review_rights))
        .route("/api/rights/{id}", put(put_right))
        // App ouverte au début des sessions : catalogue du menu Démarrer,
        // icônes, explorateur limité aux dossiers autorisés.
        .route("/api/apps", get(apps))
        .route("/api/apps/refresh", post(apps_refresh))
        .route("/api/apps/icon/{name}", get(app_icon))
        .route("/api/apps/browse", get(apps_browse))
        // Appairage par code (app Apple TV) : la demande et son état sans compte,
        // la réponse depuis la console.
        .route("/api/pair/start", post(pair_start))
        .route("/api/pair/start/{id}", post(pair_finish))
        .route("/api/pair/request", post(pair_request))
        .route("/api/pair/request/{id}", get(pair_status))
        .route("/api/pair/accept/{id}", post(pair_accept))
        .route("/api/pair/refuse/{id}", post(pair_refuse))
        // Invitations (docs/invitations.md) : Admin, et l'appareil qui entre.
        .route("/api/invites", get(crate::invites_api::list).post(crate::invites_api::create))
        .route("/api/invites/{id}", axum::routing::delete(crate::invites_api::delete))
        .route("/api/invites/{id}/password", post(crate::invites_api::new_password))
        .route("/api/pair/invite", post(crate::invites_api::redeem))
        .route("/api/events", get(events))
        .route("/api/session/end", post(end_session))
        .route("/api/preview", get(admin_preview))
        .route("/api/micro", get(crate::micro::get))
        .route("/api/micro/install", post(crate::micro::install))
        // Client web (/link) : jeton Kyber pour la session de la console.
        .route("/api/web/ticket", get(web_ticket))
        // Lien d'appairage (QR code de la page Accès, session de la console).
        .route("/api/pairing", get(pairing))
        // Hors de chez vous (docs/relais.md) : adresse du relais, accès des
        // appareils, état (session d'Admin, jamais par le relais).
        .route("/api/relay", get(crate::relay::get_relay).put(crate::relay::put_relay))
        .route("/api/relay/keys", post(crate::remote_keys::create))
        .route("/api/relay/keys/{id}", axum::routing::delete(crate::remote_keys::delete))
        .route("/api/relay/keys/{id}/confirm", post(crate::remote_keys::confirm))
        .route("/api/relay/keys/{id}/account", put(crate::remote_keys::link))
        .route("/api/relay/people", get(crate::accounts::people_view))
        .route("/api/relay/screen/resume", post(crate::screen::resume))
        .route("/api/relay/screen/block", post(crate::screen::block))
        // Compte KyberNow (docs/comptes.md) : compte rattaché, interrupteur,
        // accès entrés par un jeton et leur blocage (session d'Admin, jamais par le relais).
        .route("/api/account", get(crate::accounts::get).put(crate::accounts::put))
        .route("/api/account/attach", post(crate::accounts::attach))
        .route("/api/account/access", get(crate::accounts::get_access))
        .route("/api/account/access/{id}/block", post(crate::accounts::block))
        // Appels des appareils (apps KyberNow), authentifiés par un compte Kyber,
        // ou par le jeton d'un compte KyberNow qui a le droit Session.
        .route("/api/stream/info", get(stream_info))
        // Test du profil Auto des apps (docs/profil-auto.md) : la rafale.
        .route("/api/stream/probe", get(crate::probe::stream_probe))
        .route("/api/stream/ping", get(crate::probe::ping))
        // L'encodeur de l'ordinateur (docs/profil-auto.md) : accepte-t-il ce débit ?
        .route("/api/stream/encoder", get(crate::encoder::stream_encoder))
        .route("/api/stream/prepare", post(stream_prepare))
        .route("/api/stream/heartbeat", post(stream_heartbeat))
        .route("/api/stream/hdr", post(stream_hdr))
        .route("/api/stream/resize", post(stream_resize))
        .route("/api/stream/foreground", get(stream_foreground))
        .route("/api/stream/preview", get(stream_preview))
        .route("/api/stream/end", post(stream_end))
        .route("/api/stream/direct", post(crate::direct::open).delete(crate::direct::close))
        // Enregistrement de la session (docs/enregistrement.md) : l'appareil en session.
        .route("/api/stream/recording", post(crate::recording::stream_recording))
        // Enregistrements, depuis Admin : réglages, lancer, fichiers.
        .route("/api/recording", get(crate::recording::admin_get).post(crate::recording::admin_record))
        .route("/api/recording/settings", put(crate::recording::admin_settings))
        .route("/api/recording/files/{name}", get(crate::recording::admin_file).delete(crate::recording::admin_delete))
        // Réglages « Station » des apps : redémarrer, mettre à jour.
        .route("/api/stream/station/restart", post(stream_station_restart))
        .route("/api/stream/station/update", post(stream_station_update))
        .route("/api/stream/station/check", post(stream_station_check))
        // Consoles PlayStation du réseau (docs/relais.md, « Consoles
        // PlayStation ») : la liste, et le signe de vie par le relais.
        .route("/api/wake", post(crate::wake_others::ask))
        .route("/api/wake/station", post(crate::wake_others::hear))
        .route("/api/wake/computers/{id}", post(crate::wake_others::ask_from_admin))
        // Les appareils proches (docs/ecran-en-plus.md) : se présenter, demander, répondre.
        .route("/api/stream/near", post(crate::near_api::near))
        .route("/api/stream/near/asks", post(crate::near_api::ask))
        .route("/api/stream/near/asks/{id}/{action}", post(crate::near_api::act))
        .route("/api/stream/near/open", post(crate::near_api::open))
        .route("/api/stream/near/take", post(crate::near_api::take))
        .route("/api/stream/near/beat", post(crate::near_api::beat))
        .route("/api/stream/near/consents", get(crate::near_api::consents))
        .route("/api/stream/near/consents/{id}", axum::routing::delete(crate::near_api::revoke))
        .route("/api/local/near", post(crate::near_api::local_near))
        .route("/api/local/near/asks", post(crate::near_api::local_ask))
        .route("/api/local/near/asks/{id}", axum::routing::delete(crate::near_api::local_stop))
        .route("/api/consoles", get(crate::consoles::get))
        .route("/api/consoles/beat", post(crate::consoles::beat))
        // KyberNow Share (docs/kybernow-share.md) : l'hôte (compte de
        // l'appareil en session), puis l'invité (sans compte).
        .route("/api/share", get(share_api::host_get).delete(share_api::host_close))
        .route("/api/share/open", post(share_api::host_open))
        .route("/api/share/code", post(share_api::host_code))
        .route("/api/share/speak", post(share_api::host_speak))
        .route("/api/share/guest/{id}", post(share_api::host_guest_role).delete(share_api::host_guest_remove))
        .route("/api/share/guest/{id}/{action}", post(share_api::host_guest_answer))
        .route("/api/share/join", post(share_api::join))
        .route("/api/share/wait", post(share_api::wait))
        // Regarder (docs/comptes.md) : un compte KyberNow qui a le droit
        // « Regarder », puis « Écran » de sa barre (secret de l'invité).
        .route("/api/share/watch", post(share_api::watch))
        .route("/api/share/watch/display", post(share_api::watch_display))
        // Prêt de l'ordinateur (docs/pret.md) : l'ami, l'hôte, les réglages.
        .route("/api/device/challenge", post(crate::device_key::challenge))
        .route("/api/titles", get(crate::titles::api::titles))
        .route("/api/titles/image/{name}", get(crate::titles::api::image))
        .route("/api/titles/{id}/open", post(open_title))
        .route("/api/share/titles", post(crate::titles::api::guest))
        .route("/api/lend/titles", post(lend_api::titles))
        .route("/api/lend/status", post(lend_api::status))
        .route("/api/lend/borrow", post(lend_api::borrow))
        .route("/api/lend/wait", post(lend_api::wait))
        .route("/api/lend/beat", post(lend_api::beat))
        .route("/api/lend/leave", post(lend_api::leave))
        .route("/api/lend", get(lend_api::host_get))
        .route("/api/lend/code", post(lend_api::host_code).delete(lend_api::host_code_cancel))
        .route("/api/lend/requests/{id}", post(lend_api::host_answer))
        .route("/api/lend/take-back", post(lend_api::host_take_back))
        .route("/api/lend/settings", get(lend_api::get_settings).put(lend_api::put_settings))
        .route("/api/lend/history", get(lend_api::history))
        .route("/api/lend/friends", get(lend_api::friends).post(lend_api::friend_create))
        .route("/api/lend/friends/{id}", put(lend_api::friend_update).delete(lend_api::friend_delete))
        .route("/api/lend/friends/{id}/invite", get(lend_api::friend_invite))
        .route("/api/share/beat", post(share_api::beat))
        .route("/api/share/quality", post(share_api::quality))
        .route("/api/share/leave", post(share_api::leave))
        // Les réglages du quotidien, pour un appareil de confiance (docs/droits.md) :
        // une seule porte, `computer_api::gate`.
        .merge(crate::computer_api::router(state.clone()))
        .layer(axum::middleware::from_fn_with_state(state, auth::require_session))
        // La langue des réponses (`Accept-Language`, français sans en-tête),
        // posée avant tout le reste : les refus de `require_session` aussi.
        .layer(axum::middleware::from_fn(i18n::scope))
}

pub struct ApiError(pub(crate) StatusCode, pub(crate) String);

impl ApiError {
    /// Un refus, écrit dans la langue de la requête.
    pub(crate) fn msg(status: StatusCode, msg: Msg) -> Self {
        ApiError(status, msg.text())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(e: anyhow::Error) -> Self {
        // Message lisible pour l'interface (dans la langue de la requête),
        // chaîne complète dans le journal (en français).
        tracing::warn!("{e:#}");
        ApiError(StatusCode::BAD_REQUEST, i18n::error_text(i18n::current(), &e))
    }
}

pub(crate) type ApiResult<T> = Result<T, ApiError>;

async fn session(State(s): State<AppState>, headers: HeaderMap, via: Option<axum::Extension<crate::relay::Via>>) -> Json<Value> {
    // Par le relais : un invité du navigateur. Ni nom de l'ordinateur (connu
    // seulement après l'accord de l'hôte), ni fichier du code d'initialisation ;
    // l'image passera en WebSocket.
    // À distance (« Admin depuis KyberNow Share ») : la garde a remis la session à distance en cookie de session.
    let remote = via.is_some() && auth::session_token(&headers).is_some_and(|t| s.auth.session_valid(&t)) && crate::accounts::remote_admin_on(&s);
    if remote {
        return Json(json!({
            "configured": true,
            "authenticated": true,
            "relay": true,
            "remote_admin": true,
            "kybernow_login": false,
            "hostname": crate::system::computer_name(),
            "version": crate::update::current(),
            "platform": crate::i18n::PLATFORM,
        }));
    }
    if via.is_some() {
        return Json(json!({
            "configured": s.auth.is_configured(),
            "authenticated": false,
            "relay": true,
            "kybernow_login": false,
            "version": crate::update::current(),
            "platform": crate::i18n::PLATFORM,
        }));
    }
    let authenticated = auth::session_token(&headers).is_some_and(|t| s.auth.session_valid(&t));
    Json(json!({
        "configured": s.auth.is_configured(),
        "authenticated": authenticated,
        // Lot 4 : « Se connecter avec KyberNow » (rattachée, comptes acceptés), sur le réseau.
        "kybernow_login": crate::accounts::web_login_available(&s),
        "setup_code_file": s.data_dir.join(auth::SETUP_TOKEN_FILE),
        // Déjà annoncé sur le réseau (Bonjour) : l'écran de connexion le nomme.
        "hostname": crate::system::computer_name(),
        // Contrôle de santé de l'applicateur de mises à jour (sans compte).
        "version": crate::update::current(),
        // Système de la Station : les textes propres à Windows ont leur version Mac.
        "platform": crate::i18n::PLATFORM,
        // Session d'Admin ouverte : le compte de Kyber sous lequel le client
        // web se connecte, pour l'afficher sans signer de jeton
        // (`/api/web/ticket` reste pour les clients d'avant).
        "stream_user": authenticated.then(|| web_user(&s)),
    }))
}

#[derive(Deserialize)]
struct SetupBody {
    code: String,
    password: String,
}

/// Trop d'essais manqués depuis cette adresse : 429, avec le temps d'attente (`seconds`), que la page compte.
fn entry_lockout(s: &AppState, peer: SocketAddr) -> Option<Response> {
    let seconds = s.auth.locked_for(peer.ip())?.as_secs().max(1);
    let error = Msg::new("api.tooManyTries").with("seconds", seconds).text();
    Some((StatusCode::TOO_MANY_REQUESTS, Json(json!({ "error": error, "seconds": seconds }))).into_response())
}

async fn setup(
    State(s): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Json(body): Json<SetupBody>,
) -> ApiResult<Response> {
    if let Some(wait) = entry_lockout(&s, peer) {
        return Ok(wait);
    }
    let auth = s.auth.clone();
    let hash = auth.clone().hash_limited(move || auth.setup(&body.code, &body.password)).await;
    let hash = match hash {
        Ok(hash) => hash,
        Err(e) => {
            s.auth.note_failure(peer.ip());
            return Err(e.into());
        }
    };
    s.auth.note_success(peer.ip());
    s.save_password(hash)?;
    tracing::info!("mot de passe administrateur défini");
    Ok(with_new_session(&s))
}

#[derive(Deserialize)]
struct LoginBody {
    password: String,
}

async fn login(
    State(s): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Json(body): Json<LoginBody>,
) -> ApiResult<Response> {
    if let Some(wait) = entry_lockout(&s, peer) {
        return Ok(wait);
    }
    // argon2 est volontairement coûteux : hors du fil d'exécution asynchrone,
    // et quelques vérifications à la fois seulement (voir `Auth::hash_limited`).
    let auth = s.auth.clone();
    let ok = auth.clone().hash_limited(move || Ok(auth.verify(&body.password))).await.unwrap_or(false);
    if !ok {
        let left = s.auth.note_failure(peer.ip());
        // Ralentit les essais répétés.
        tokio::time::sleep(Duration::from_millis(800)).await;
        // `left` : ce qu'il reste avant l'attente ; `seconds` : l'attente, quand c'était le dernier essai.
        let seconds = s.auth.locked_for(peer.ip()).map(|wait| wait.as_secs().max(1));
        let body = json!({ "error": Msg::new("api.wrongPassword").text(), "left": left, "seconds": seconds });
        return Ok((StatusCode::UNAUTHORIZED, Json(body)).into_response());
    }
    s.auth.note_success(peer.ip());
    Ok(with_new_session(&s))
}

fn with_new_session(s: &AppState) -> Response {
    let token = s.auth.open_session();
    (
        [(header::SET_COOKIE, auth::session_cookie(&token, s.secure_cookies))],
        Json(json!({ "ok": true })),
    )
        .into_response()
}

async fn logout(State(s): State<AppState>, headers: HeaderMap) -> Response {
    if let Some(t) = auth::session_token(&headers) {
        s.auth.close_session(&t);
    }
    ([(header::SET_COOKIE, auth::clear_cookie(s.secure_cookies))], Json(json!({ "ok": true })))
        .into_response()
}

#[derive(Deserialize)]
struct PasswordBody {
    current: String,
    new: String,
}

async fn change_password(State(s): State<AppState>, ConnectInfo(peer): ConnectInfo<SocketAddr>, Json(body): Json<PasswordBody>) -> ApiResult<Response> {
    // Le mot de passe actuel se devine ici aussi : mêmes limites que la connexion.
    if let Some(wait) = entry_lockout(&s, peer) {
        return Ok(wait);
    }
    let auth = s.auth.clone();
    let hash = match auth.clone().hash_limited(move || auth.change_password(&body.current, &body.new)).await {
        Ok(hash) => hash,
        Err(e) => {
            s.auth.note_failure(peer.ip());
            return Err(e.into());
        }
    };
    s.auth.note_success(peer.ip());
    s.save_password(hash)?;
    Ok(with_new_session(&s))
}

async fn status(State(s): State<AppState>) -> ApiResult<Json<Value>> {
    // `launchctl`, `systemctl --user`, `scutil` : jamais sur le fil asynchrone.
    let st = s.clone();
    let (service_state, hostname) =
        blocking(move || Ok((st.service.state().unwrap_or(service::ServiceState::Unknown), crate::system::computer_name()))).await?;
    let port = s.kyber.port().unwrap_or(8080);
    let reachable = tokio::time::timeout(
        Duration::from_millis(500),
        tokio::net::TcpStream::connect(("127.0.0.1", port)),
    )
    .await
    .is_ok_and(|r| r.is_ok());
    let gpu = tokio::task::spawn_blocking(gpu::status).await.ok().flatten();

    Ok(Json(json!({
        "hostname": hostname,
        "os": crate::system::os_name(),
        "lan_ip": crate::tls::lan_ip(),
        "admin_version": env!("CARGO_PKG_VERSION"),
        "kyber_dir": s.kyber_dir,
        "config_path": s.kyber.path(),
        "config_found": s.kyber.path().exists(),
        "service": { "state": service_state, "simulated": s.service.is_simulated() },
        "controller": { "port": port, "reachable": reachable },
        "restart_pending": s.restart_pending.load(Ordering::Relaxed),
        "pending_access": s.pending_access.snapshot(),
        "gpu": gpu,
        "activity": s.activity.summary(),
        "update_available": s.updater.available(),
        "pair_requests": s.pairing.pending(),
        "pair_old_apps": s.pairing.old_apps(),
        // Ligne « Réveil par le réseau » de la page Système.
        "wake": crate::wake::cards(),
        // KyberNow Share : le partage ouvert (ou null), et s'il est possible.
        "share": share_api::status(&s),
        "share_enabled": share_api::enabled(&s),
        // Appareils ajoutés avant les rôles, à décider (page Accès).
        "rights_review": s.rights.review(),
        // Le registre des droits, abîmé (`damaged`) ou illisible pour l'instant (`unread`).
        "rights_notice": s.rights.notice(),
    })))
}

/// Les routes `/api/local/*` : depuis l'ordinateur lui-même (loopback, aussi
/// en IPv4 projeté en IPv6) **et** avec le jeton local de la session de
/// l'utilisateur (`x-kyber-local`, voir `local_token.rs`).
/// Comme [`local_only`], mais refusé pendant un prêt (il se fait dans la
/// session de l'hôte) et quand un appareil sans ce droit tient le clavier de
/// l'ordinateur ([`rights::at_the_desk`]) : ces actions restent à Admin.
async fn local_at_the_desk(s: &AppState, peer: SocketAddr, headers: &HeaderMap, doubt: rights::Doubt) -> ApiResult<()> {
    local_only(s, peer, headers)?;
    rights::at_the_desk(s, doubt).await.map_err(|msg| ApiError::msg(StatusCode::FORBIDDEN, msg))
}

pub(crate) fn local_only(s: &AppState, peer: SocketAddr, headers: &HeaderMap) -> ApiResult<()> {
    if !peer.ip().to_canonical().is_loopback() {
        return Err(ApiError::msg(StatusCode::FORBIDDEN, Msg::new("api.localOnly")));
    }
    if !s.local_token.accepts(headers) {
        return Err(ApiError::msg(StatusCode::FORBIDDEN, Msg::new("api.localToken")));
    }
    Ok(())
}

/// État résumé pour l'icône de la zone de notification, réservé à l'ordinateur
/// lui-même : serveur en marche ou non, session d'un appareil en cours ou non.
/// Les demandes d'appairage y sont avec leur code, à comparer à celui que
/// montre l'appareil ; on ne l'accepte que dans la console. Sans leur code
/// pendant un prêt : c'est l'ami qui a l'ordinateur.
async fn local_state(
    State(s): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    local_only(&s, peer, &headers)?;
    let st = s.clone();
    let (service_state, hostname, display, audio) = blocking(move || {
        Ok((
            st.service.state().unwrap_or(service::ServiceState::Unknown),
            crate::system::computer_name(),
            st.display.status()["session"].clone(),
            st.audio.status()["session"].clone(),
        ))
    })
    .await?;
    let user = display["user"].as_str().map(str::to_owned);
    let lent = s.lend.loan().is_some();
    let requests: Vec<Value> = s
        .pairing
        .pending()
        .into_iter()
        .map(|r| {
            let mut request = json!({ "id": r.id, "name": r.name, "kind": r.kind, "expires_at": r.expires_at });
            if !lent {
                request["code"] = json!(r.code);
            }
            request
        })
        .collect();
    Ok(Json(json!({
        "service": service_state,
        "session": !display.is_null() || !audio.is_null(),
        "user": user,
        "hostname": hostname,
        "address": crate::tls::lan_ip(),
        "console_port": s.listen_port,
        "activity": s.activity.summary(),
        "restart_pending": s.restart_pending.load(Ordering::Relaxed),
        "pending_access": s.pending_access.snapshot(),
        "update_available": s.updater.available(),
        "version": crate::update::current(),
        "pair_old_apps": s.pairing.old_apps(),
        "pair_requests_count": requests.len(),
        "pair_requests": requests,
        // « Admin depuis KyberNow Share » : qui a Admin ouvert à distance (l'icône le dit).
        "remote_admin_sessions": s.auth.remote_names(),
        "share": share_api::status(&s),
        "share_enabled": share_api::enabled(&s),
        // Prêt de l'ordinateur : la vue du prêt (icône).
        "lend": lend_api::view(&s),
        "recording": crate::recording::for_icon(&s),
        // Écran en plus (docs/ecran-en-plus.md) : les appareils prêts, les demandes ; absent si la Station ne sait pas.
        "near": crate::near_api::for_icon(&s),
        // Hors de chez vous : adresse du relais, accès, état (icône).
        "relay": s.relay.brief(&s, &s.settings.lock().unwrap().relay.clone()),
    })))
}

/// Fin de la session en cours, depuis l'icône de la zone de notification
/// (réservé à l'ordinateur lui-même : la personne devant l'écran).
async fn local_end(
    State(s): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    local_only(&s, peer, &headers)?;
    end_session(State(s)).await
}

#[derive(Deserialize)]
struct StartupBody {
    on: bool,
}

/// « Démarrer avec l'ordinateur », depuis l'icône (Station Linux : Admin tient
/// ce réglage ; sous Windows et sur Mac, l'icône le change elle-même).
async fn local_startup(
    State(s): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<StartupBody>,
) -> ApiResult<Json<Value>> {
    local_at_the_desk(&s, peer, &headers, rights::Doubt::Allow).await?;
    blocking(move || {
        s.autostart.set(body.on)?;
        Ok(Json(json!({ "with_computer": s.autostart.state() })))
    })
    .await
}

/// « Arrêter l'enregistrement », depuis l'icône : la personne devant l'écran
/// peut toujours faire cesser l'enregistrement de son ordinateur.
async fn local_recording_stop(
    State(s): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    local_only(&s, peer, &headers)?;
    crate::recording::stop(&s, crate::recording::EndReason::Stopped).await;
    Ok(Json(crate::recording::for_icon(&s)))
}

/// État de la mise à jour pour la fenêtre de l'icône (Station Mac), avec
/// l'appareil en session, que l'installation couperait. Réservé à
/// l'ordinateur lui-même, comme les autres routes locales.
async fn local_update(
    State(s): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    local_only(&s, peer, &headers)?;
    let mut status = s.updater.status();
    status["session"] = s.activity.summary()["live"]["name"].clone();
    Ok(Json(status))
}

async fn local_update_check(
    State(s): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    local_only(&s, peer, &headers)?;
    update_check(State(s)).await
}

/// Installation depuis la fenêtre de l'icône : comme depuis Admin (409 en
/// session sauf `{"force": true}`).
async fn local_update_install(
    State(s): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, Refusal> {
    local_at_the_desk(&s, peer, &headers, rights::Doubt::Allow).await?;
    update_install(State(s), body).await
}

/// Réponse à une demande d'appairage depuis le panneau de l'icône (réservé à
/// l'ordinateur lui-même : la personne devant l'écran).
async fn local_pair_answer(
    State(s): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path((id, action)): Path<(String, String)>,
) -> ApiResult<Json<Value>> {
    local_only(&s, peer, &headers)?;
    match action.as_str() {
        "accept" => {
            let from = if s.local_token.accepts_installer(&headers) { PairedFrom::Installer } else { PairedFrom::Tray };
            // L'installateur passe avant que Kyber ne réponde.
            let doubt = if from == PairedFrom::Installer { rights::Doubt::Allow } else { rights::Doubt::Refuse };
            local_at_the_desk(&s, peer, &headers, doubt).await?;
            accept_pairing(&s, &id, from, None).await
        }
        "refuse" => pair_refuse(State(s), Path(id)).await,
        _ => Err(ApiError::msg(StatusCode::NOT_FOUND, Msg::new("api.unknownAction").with("action", action))),
    }
}

async fn update_status(State(s): State<AppState>) -> Json<Value> {
    Json(s.updater.status())
}

async fn update_check(State(s): State<AppState>) -> ApiResult<Json<Value>> {
    let u = s.updater.clone();
    Ok(Json(blocking(move || Ok(u.check())).await?))
}

#[derive(Deserialize)]
struct UpdateChannelBody {
    channel: crate::update::Channel,
}

/// Canal des mises à jour (`stable` ou `beta`) : enregistré, puis la
/// dernière version de ce canal est recherchée.
async fn update_channel(State(s): State<AppState>, Json(body): Json<UpdateChannelBody>) -> ApiResult<Json<Value>> {
    s.update_settings(|st| st.update_channel = body.channel)?;
    s.updater.set_channel(body.channel);
    s.activity.event("info", Msg::new("events.channel").with("channel", body.channel.as_str()));
    let u = s.updater.clone();
    Ok(Json(blocking(move || Ok(u.check())).await?))
}

#[derive(Deserialize, Default)]
struct UpdateRunBody {
    /// Installer même si un appareil est en session (sa session sera coupée).
    #[serde(default)]
    force: bool,
}

/// 409 si un appareil est en session, sauf `{"force": true}` : la mise à
/// jour arrête le serveur et coupe sa session.
fn session_guard(s: &AppState, body: &Bytes) -> Result<(), Refusal> {
    let body: UpdateRunBody = if body.iter().all(u8::is_ascii_whitespace) {
        UpdateRunBody::default()
    } else {
        serde_json::from_slice(body)
            .map_err(|e| ApiError::msg(StatusCode::BAD_REQUEST, Msg::new("api.unreadableBody").with("error", e.to_string())))?
    };
    // L'appareil en session, ou les invités d'un partage. `session` : le seul refus que `force` lève.
    let Some(who) = share_api::occupant(s).filter(|_| !body.force) else { return Ok(()) };
    let message = match &who {
        share_api::Occupant::Guests(names) => Msg::new("update.sessionConflictShare").with("name", names.as_str()),
        share_api::Occupant::Borrower(name) => Msg::new("update.sessionConflictLend").with("name", name.as_str()),
        share_api::Occupant::Host(name) => {
            crate::update::session_conflict(&json!({ "name": name }), false).unwrap_or_else(|| Msg::new("update.sessionConflict"))
        }
    };
    Err(Refusal::new(StatusCode::CONFLICT, "session", message).device(who.name()))
}

/// Télécharge, vérifie et lance l'installation de la dernière version : le
/// même chemin pour Admin (`/api/update/install`) et pour les apps
/// (`/api/stream/station/update`). Rend la version installée.
async fn launch_install(s: &AppState) -> Result<String, Refusal> {
    // Pendant un redémarrage aussi : l'assistant tourne depuis le dossier qu'une mise à jour renomme.
    station_busy(s, s.updater.installing())?;
    let u = s.updater.clone();
    let version = blocking(move || u.install()).await?;
    tracing::info!("mise à jour {version} lancée");
    Ok(version)
}

/// Télécharge et lance l'installation : la console s'arrête dans la minute
/// et revient dans la nouvelle version. 409 pendant une session, sauf
/// `{"force": true}`.
async fn update_install(State(s): State<AppState>, body: Bytes) -> Result<Json<Value>, Refusal> {
    session_guard(&s, &body)?;
    let version = launch_install(&s).await?;
    share_api::close_share(&s).await;
    s.activity.event("info", Msg::new("events.installing").with("version", version.as_str()));
    Ok(Json(json!({ "ok": true, "version": version })))
}

/// Remet la version précédente (dossiers `.prev`) : la console s'arrête dans
/// la minute et revient dans cette version. 409 pendant une session, comme
/// l'installation.
async fn update_rollback(State(s): State<AppState>, body: Bytes) -> Result<Json<Value>, Refusal> {
    session_guard(&s, &body)?;
    station_busy(&s, s.updater.installing())?;
    let u = s.updater.clone();
    let version = blocking(move || u.rollback()).await?;
    share_api::close_share(&s).await;
    tracing::info!("retour à la version {version} lancé");
    s.activity.event("info", Msg::new("events.rollingBack").with("version", version.as_str()));
    Ok(Json(json!({ "ok": true, "version": version })))
}

/// Les réglages de Kyber exposés, avec leurs textes dans la langue de la requête.
async fn schema_route() -> Json<Value> {
    let (groups, fields) = i18n::localize_schema(i18n::current(), json!(schema::GROUPS), json!(schema::fields()));
    Json(json!({ "groups": groups, "fields": fields }))
}

async fn config(State(s): State<AppState>) -> ApiResult<Json<Value>> {
    Ok(Json(json!({ "values": s.kyber.values()? })))
}

#[derive(Deserialize)]
struct ConfigBody {
    changes: BTreeMap<String, Option<Value>>,
}

async fn update_config(State(s): State<AppState>, Json(body): Json<ConfigBody>) -> ApiResult<Json<Value>> {
    s.kyber.apply(&body.changes)?;
    s.restart_pending.store(true, Ordering::Relaxed);
    Ok(Json(json!({ "values": s.kyber.values()?, "restart_pending": true })))
}

async fn raw_config(State(s): State<AppState>) -> ApiResult<Json<Value>> {
    Ok(Json(json!({ "text": s.kyber.read_raw()? })))
}

#[derive(Deserialize)]
struct RawBody {
    text: String,
}

async fn update_raw_config(State(s): State<AppState>, Json(body): Json<RawBody>) -> ApiResult<Json<Value>> {
    s.kyber.write_raw(&body.text)?;
    s.restart_pending.store(true, Ordering::Relaxed);
    Ok(Json(json!({ "ok": true, "restart_pending": true })))
}

/// Les comptes Kyber, avec pour chacun l'appareil appairé dont c'est l'accès propre.
fn users_json(s: &AppState) -> ApiResult<Value> {
    let own: HashMap<String, String> = s.activity.own_accounts().into_iter().collect();
    Ok(s.kyber
        .users()?
        .into_iter()
        .map(|u| json!({ "device": own.get(&u.username), "username": u.username, "insecure_default": u.insecure_default }))
        .collect())
}

async fn users(State(s): State<AppState>) -> ApiResult<Json<Value>> {
    Ok(Json(json!({ "users": users_json(&s)? })))
}

#[derive(Deserialize)]
struct UserBody {
    password: String,
}

async fn upsert_user(
    State(s): State<AppState>,
    Path(username): Path<String>,
    Json(body): Json<UserBody>,
) -> ApiResult<Json<Value>> {
    let existed = s.kyber.users()?.iter().any(|u| u.username == username);
    let role = s.rights.role(&s, &username);
    s.kyber.upsert_user(&username, &body.password)?;
    // Un compte tapé à la main se connecte, rien de plus ; un nouveau mot de passe ne change pas son rôle.
    if existed {
        s.rights.password_changed(&s, &username, role)?;
    } else {
        s.rights.put(&s, &username, Role::Added, "", None, "admin")?;
        // Un compte de ce nom, retiré, attendait encore : celui-ci prend sa place.
        if s.pending_access.has(&username) {
            s.pending_access.add(&username, &username, true, s.service.run_id());
        }
    }
    s.restart_pending.store(true, Ordering::Relaxed);
    let key = if existed { "events.passwordChanged" } else { "events.accountAdded" };
    s.activity.event("info", Msg::new(key).with("username", username.as_str()));
    Ok(Json(json!({ "users": users_json(&s)?, "restart_pending": true })))
}

async fn delete_user(State(s): State<AppState>, Path(username): Path<String>) -> ApiResult<Json<Value>> {
    if s.kyber.users()?.len() <= 1 {
        return Err(ApiError::msg(StatusCode::BAD_REQUEST, Msg::new("api.lastUser")));
    }
    rights::drop_account(&s, &username, &username).await?;
    // Kyber l'oublie à son redémarrage, dès qu'il ne sert personne ; d'ici là, il le refuse.
    apply_accounts(&s, &username, &username, false).await;
    s.restart_pending.store(true, Ordering::Relaxed);
    s.activity.event("info", Msg::new("events.accountDeleted").with("username", username.as_str()));
    Ok(Json(json!({ "users": users_json(&s)?, "restart_pending": true })))
}

async fn service_action(State(s): State<AppState>, Path(action): Path<String>) -> ApiResult<Json<Value>> {
    let taken = s.pending_access.snapshot();
    let was = s.service.state().ok();
    match action.as_str() {
        "start" => s.service.start()?,
        "stop" => s.service.stop()?,
        "restart" => service::restart(s.service.as_ref()).await?,
        _ => return Err(ApiError::msg(StatusCode::NOT_FOUND, Msg::new("api.unknownAction").with("action", action))),
    }
    // « Démarrer » un Kyber déjà en marche ne lui apprend rien.
    let read_again = action == "restart" || (action == "start" && matches!(was, Some(service::ServiceState::Stopped)));
    if read_again {
        // Kyber relit sa configuration en démarrant : comptes compris.
        s.restart_pending.store(false, Ordering::Relaxed);
        s.pending_access.read_again(&taken);
    }
    tracing::info!("service kyber : {action}");
    s.activity.event("info", Msg::new(match action.as_str() {
        "start" => "events.serverStarted",
        "stop" => "events.serverStopped",
        _ => "events.serverRestarted",
    }));
    Ok(Json(json!({ "state": s.service.state()? })))
}

async fn log_list(State(s): State<AppState>) -> ApiResult<Json<Value>> {
    Ok(Json(json!({ "files": logs::list(&s.log_sources())? })))
}

#[derive(Deserialize)]
struct TailQuery {
    lines: Option<usize>,
}

async fn log_tail(
    State(s): State<AppState>,
    Path(name): Path<String>,
    Query(q): Query<TailQuery>,
) -> ApiResult<Json<Value>> {
    let lines = q.lines.unwrap_or(500).min(5000);
    let sources = s.log_sources();
    let text = tokio::task::spawn_blocking(move || logs::tail(&sources, &name, lines))
        .await
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))??;
    Ok(Json(json!({ "text": text })))
}

/// `f` dans un fil à part, avec la langue de la requête (textes écrits par `f`).
pub(crate) async fn blocking<T: Send + 'static>(f: impl FnOnce() -> anyhow::Result<T> + Send + 'static) -> ApiResult<T> {
    let lang = i18n::current();
    tokio::task::spawn_blocking(move || i18n::with_lang(lang, f))
        .await
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .map_err(ApiError::from)
}

async fn display_status(State(s): State<AppState>) -> ApiResult<Json<Value>> {
    let d = s.display.clone();
    let mut status = blocking(move || Ok(d.status())).await?;
    // HDR proposé ou non (page Image et son), comme `GET /api/stream/info`.
    let gpu = tokio::task::spawn_blocking(gpu::status).await.ok().flatten();
    let available = status["driver"]["available"].as_bool().unwrap_or(false);
    let trigger = s.display.settings.lock().unwrap().trigger;
    status["hdr"] = hdr_offer(&s, gpu.as_ref(), max_screens(available, trigger) > 1).await?;
    Ok(Json(status))
}

async fn display_settings(State(s): State<AppState>, Json(body): Json<VdSettings>) -> ApiResult<Json<Value>> {
    Mode { width: body.width, height: body.height, refresh: body.refresh }.validate()?;
    s.update_settings(|st| st.virtual_display = body.clone())?;
    *s.display.settings.lock().unwrap() = body.clone();
    if body.trigger == Trigger::Off {
        let d = s.display.clone();
        blocking(move || {
            d.stop("écran virtuel désactivé");
            Ok(())
        })
        .await?;
    }
    display_status(State(s)).await
}

#[derive(Deserialize)]
struct TestBody {
    width: u32,
    height: u32,
    refresh: u32,
    seconds: Option<u64>,
}

async fn display_test(State(s): State<AppState>, Json(body): Json<TestBody>) -> ApiResult<Json<Value>> {
    let mode = Mode { width: body.width, height: body.height, refresh: body.refresh };
    let seconds = body.seconds.unwrap_or(20).clamp(5, 300);
    let d = s.display.clone();
    blocking(move || d.start(Origin::Test, mode, None, None, Some(Duration::from_secs(seconds)), None)).await?;
    display_status(State(s)).await
}

async fn display_stop(State(s): State<AppState>) -> ApiResult<Json<Value>> {
    let d = s.display.clone();
    blocking(move || {
        d.stop("arrêt demandé depuis la console");
        Ok(())
    })
    .await?;
    display_status(State(s)).await
}

async fn audio_status(State(s): State<AppState>) -> ApiResult<Json<Value>> {
    let a = s.audio.clone();
    Ok(Json(blocking(move || Ok(a.status())).await?))
}

async fn audio_settings(State(s): State<AppState>, Json(body): Json<AudioSettings>) -> ApiResult<Json<Value>> {
    s.update_settings(|st| st.virtual_audio = body.clone())?;
    *s.audio.settings.lock().unwrap() = body.clone();
    if body.trigger == Trigger::Off {
        let a = s.audio.clone();
        blocking(move || {
            a.stop("sortie audio virtuelle désactivée");
            Ok(())
        })
        .await?;
    }
    audio_status(State(s)).await
}

/// Identifiant Kyber si l'en-tête `Authorization: Basic` est valide, ou
/// compte Kyber d'un compte KyberNow (`Authorization: KyberNow <jeton>`, droit
/// Session : `accounts::kyber_user`, joint par un jeton de Kyber).
pub(crate) fn stream_user(s: &AppState, headers: &HeaderMap) -> ApiResult<String> {
    if let Some(found) = crate::accounts::authorize(s, headers, Some(Right::Session), Use::Reusable, false) {
        return found.map(|g| g.kyber_user()).map_err(|d| ApiError::msg(d.status(), d.msg()));
    }
    let bad = || ApiError::msg(StatusCode::UNAUTHORIZED, Msg::new("api.kyberCredentials"));
    // Le client web (/link) passe par la session de la console.
    if !headers.contains_key(header::AUTHORIZATION) && auth::session_token(headers).is_some_and(|t| s.auth.session_valid(&t)) {
        return Ok(web_user(s));
    }
    let value = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).ok_or_else(bad)?;
    let encoded = value.strip_prefix("Basic ").ok_or_else(bad)?;
    let decoded = base64_decode(encoded.trim()).ok_or_else(bad)?;
    let (user, pass) = decoded.split_once(':').ok_or_else(bad)?;
    // Les mots de passe des comptes Kyber sont vérifiés par une empreinte
    // rapide (imposée par Kyber) : les refus sont plafonnés, toutes adresses
    // confondues (le relais, lui, compte déjà par adresse).
    let now = std::time::Instant::now();
    if BASIC_FAILURES.locked(now) {
        return Err(ApiError::msg(StatusCode::TOO_MANY_REQUESTS, Msg::new("api.tooManyKyberLogins")));
    }
    if s.kyber.verify_login(user, pass) {
        s.rights.note_used(user);
        Ok(user.to_string())
    } else {
        BASIC_FAILURES.fail(now);
        Err(bad())
    }
}

/// Mots de passe de comptes Kyber refusés sur les routes des apps : au-delà
/// de [`BasicFailures::MAX`] par minute, plus aucun n'est vérifié jusqu'à ce
/// que la minute passe (une force brute depuis le réseau local tombe à
/// quelques dizaines d'essais par minute).
pub(crate) struct BasicFailures(std::sync::Mutex<std::collections::VecDeque<std::time::Instant>>);

static BASIC_FAILURES: BasicFailures = BasicFailures(std::sync::Mutex::new(std::collections::VecDeque::new()));

impl BasicFailures {
    const MAX: usize = 20;
    const WINDOW: std::time::Duration = std::time::Duration::from_secs(60);

    fn prune(q: &mut std::collections::VecDeque<std::time::Instant>, now: std::time::Instant) {
        while q.front().is_some_and(|t| now.saturating_duration_since(*t) >= Self::WINDOW) {
            q.pop_front();
        }
    }

    pub(crate) fn locked(&self, now: std::time::Instant) -> bool {
        let mut q = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        Self::prune(&mut q, now);
        q.len() >= Self::MAX
    }

    pub(crate) fn fail(&self, now: std::time::Instant) {
        let mut q = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        Self::prune(&mut q, now);
        q.push_back(now);
        if q.len() == Self::MAX {
            tracing::warn!("{} mots de passe de comptes Kyber refusés en une minute : vérifications suspendues", Self::MAX);
        }
    }
}

/// Le sujet des jetons de Kyber de la page d'Admin (`/link`), à part de tous
/// les comptes : Kyber distingue ainsi sa session de celle d'un appareil
/// connecté avec le compte de l'installation. Aucun compte ne porte ce nom
/// (`kyber_config::validate_username`).
pub(crate) const WEB_USER: &str = "kn-admin-web";

/// Le compte que montre le client web : celui créé à
/// l'installation (`install_account`, mémorisé par `init`), jamais le
/// premier de la liste (qu'un appareil appairé pourrait devenir si
/// l'administrateur retire ou réordonne les comptes).
fn web_user(s: &AppState) -> String {
    if let Some(account) = s.settings.lock().unwrap().install_account.clone() {
        return account;
    }
    s.kyber
        .users()
        .ok()
        .and_then(|users| users.into_iter().next())
        .map(|u| u.username)
        .unwrap_or_else(|| "KyberNow".into())
}

/// Ce dont le client web a besoin pour se connecter à Kyber : un jeton signé
/// avec la clé que Kyber connaît (posée à l'installation), valable le temps
/// d'une session de la console. Jamais mis en cache par le navigateur.
async fn web_ticket(State(s): State<AppState>) -> ApiResult<Response> {
    const LIFETIME: i64 = 12 * 3600;
    let secret = s.kyber.jwt_secret().ok_or_else(|| ApiError::msg(StatusCode::CONFLICT, Msg::new("api.noTokenKey")))?;
    let user = web_user(&s);
    let body = json!({
        "token": crate::kyber_proxy::jwt(&secret, WEB_USER, LIFETIME),
        "user": user,
        "expires_in": LIFETIME,
        "kyber_port": s.kyber.port(),
        "hostname": crate::system::computer_name(),
    });
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(body)).into_response())
}

fn base64_decode(input: &str) -> Option<String> {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bits = 0u32;
    let mut count = 0;
    let mut out = Vec::new();
    for c in input.bytes().filter(|c| *c != b'=') {
        let v = ALPHABET.iter().position(|a| *a == c)? as u32;
        bits = (bits << 6) | v;
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }
    String::from_utf8(out).ok()
}

#[derive(Deserialize)]
struct PrepareBody {
    width: u32,
    height: u32,
    refresh: u32,
    /// Canaux audio voulus par l'appareil : 2, 6, 8, ou 0 pour garder le son sur l'ordinateur.
    #[serde(default)]
    audio_channels: Option<u16>,
    /// `false` : l'appareil veut les écrans de l'ordinateur tels quels.
    #[serde(default)]
    virtual_display: Option<bool>,
    /// Ce que l'app dit d'elle-même (appareils de la console).
    #[serde(default)]
    device: Option<DeviceInfo>,
    /// Profil choisi dans l'app (« Jeu », « Bureau », « Max »).
    #[serde(default)]
    profile: Option<String>,
    /// Si le mode de l'écran virtuel change en session : `follow` (laisser
    /// faire, profil Jeu) ou `restore` (le remettre, profil Bureau) ;
    /// `default` ou absent : réglage `on_mode_change` de la console.
    #[serde(default)]
    mode_policy: Option<PolicyChoice>,
    /// Multi-écrans (docs/multi-ecrans.md) : un écran virtuel par entrée, de
    /// 1 à 4, placés comme demandé, le principal en (0, 0). `width`,
    /// `height` et `refresh` décrivent alors l'écran principal. Sans effet
    /// sans écran virtuel.
    #[serde(default)]
    screens: Option<Vec<PrepareScreen>>,
    /// HDR voulu pour une session à un écran (docs/hdr.md) ; avec `screens`,
    /// celui de chaque écran.
    #[serde(default)]
    hdr: bool,
    /// Valeurs de l'écran de l'appareil (nits), pour une session à un écran ;
    /// absentes : celles par défaut.
    #[serde(default)]
    luminance: Option<ScreenLuminance>,
    /// Titre choisi à l'accueil (docs/titres.md) : son identifiant, au début
    /// d'une session seulement. Il s'ouvre à la place de l'app du début.
    #[serde(default)]
    title: Option<String>,
    /// L'app redemande sa session d'elle-même (réseau revenu, veille, Admin
    /// redémarré) : si elle est passée à un autre appareil, elle ne la reprend pas.
    #[serde(default)]
    resume: bool,
    /// Reprise d'une session commencée par un titre : rien ne s'ouvre.
    #[serde(default)]
    title_opened: bool,
    /// « Comme la fenêtre » (docs/ecran-fenetre.md) : cet écran changera de
    /// taille pendant la session. La réponse dit ce qu'il sait faire (`resize`).
    #[serde(default)]
    follow: Option<crate::display::Follow>,
}

/// Un écran de `screens` de `prepare`, avec son HDR et ses valeurs.
#[derive(Deserialize, Clone, Copy)]
struct PrepareScreen {
    #[serde(flatten)]
    screen: Screen,
    #[serde(default)]
    hdr: bool,
    #[serde(default)]
    luminance: Option<ScreenLuminance>,
}

/// HDR voulu pour un écran : ses valeurs (par défaut si absentes), ou `None` en SDR.
fn wish(hdr: bool, luminance: Option<ScreenLuminance>) -> HdrWish {
    hdr.then(|| luminance.unwrap_or_default().bounded())
}

/// Lien d'appairage pour les apps (`kybernow://…`), que la console affiche en
/// lien et en QR code (session de la console requise) : adresse, port et
/// empreinte du certificat, pour une première connexion vérifiée sans question.
async fn pairing(State(s): State<AppState>) -> ApiResult<Json<Value>> {
    let hostname = crate::system::computer_name().unwrap_or_default();
    let address = crate::tls::lan_ip().unwrap_or_else(|| "localhost".into());
    let mut link = format!("kybernow://{address}:{}?name={}", s.listen_port, urlencoding::encode(&hostname));
    if let Some(fp) = &s.tls_fingerprint {
        link.push_str("&fp=");
        link.push_str(&urlencoding::encode(fp));
    }
    Ok(Json(json!({
        "link": link,
        "hostname": hostname,
        "address": address,
        "port": s.listen_port,
        "fingerprint": s.tls_fingerprint,
    })))
}

/// Ce que l'app affiche d'un ordinateur : nom, système, carte graphique,
/// possibilités, la Station, et les cartes réseau pour le réveiller.
async fn stream_info(State(s): State<AppState>, headers: HeaderMap, via: Option<axum::Extension<crate::relay::Via>>) -> ApiResult<Json<Value>> {
    // Un compte KyberNow qui a seulement le droit « Regarder » lit aussi la
    // carte de l'ordinateur (et `share.watch` : cette Station sait regarder).
    let mut watcher = false;
    let user = match crate::accounts::authorize(&s, &headers, None, Use::Reusable, false) {
        Some(Ok(g)) if g.claims.rights.has(Right::View) && !g.claims.rights.has(Right::Session) => {
            watcher = true;
            g.kyber_user()
        }
        _ => stream_user(&s, &headers)?,
    };
    // Compte créé pour un appareil par l'appairage par code : les apps
    // l'affichent comme « Accès propre à cet appareil ».
    let own_account = s.activity.own_accounts().iter().any(|(u, _)| *u == user);
    let gpu = tokio::task::spawn_blocking(gpu::status).await.ok().flatten();
    let gpu_name = gpu.as_ref().and_then(|g| g.devices.first()).map(|d| d.name.clone());
    // AV1 en NVENC : à partir des cartes Ada (RTX 40) et suivantes.
    let av1 = gpu_name.as_deref().is_some_and(|n| ["RTX 40", "RTX 50", "RTX 2000 Ada", "RTX 4000 Ada", "RTX 5000 Ada", "RTX 6000 Ada", "L4", "L40"].iter().any(|m| n.contains(m)));
    let (d, a) = (s.display.clone(), s.audio.clone());
    let (display, audio) = blocking(move || Ok((d.status(), a.status()))).await?;
    let available = display["driver"]["available"].as_bool().unwrap_or(false);
    let trigger = s.display.settings.lock().unwrap().trigger;
    let hdr = hdr_offer(&s, gpu.as_ref(), max_screens(available, trigger) > 1).await?;
    let gamepads = tokio::task::spawn_blocking(crate::gamepads::info).await.unwrap_or(Value::Null);
    let pyrowave = pyrowave_offer(&s).await;
    Ok(Json(json!({
        "hostname": crate::system::computer_name(),
        "os": crate::system::os_name(),
        "gpu": gpu_name,
        "av1": av1,
        "virtual_display": {
            "available": available,
            "trigger": display["settings"]["trigger"],
            "active": !display["session"].is_null(),
            // Écrans que cette Station sait créer pour une session (multi-écrans).
            "max_screens": max_screens(available, trigger),
        },
        "audio": {
            "speakers": !audio["devices"]["speakers"].is_null(),
            "trigger": audio["settings"]["trigger"],
        },
        "admin_version": env!("CARGO_PKG_VERSION"),
        // KyberNow Share : cette Station le connaît ; coupé avec `multi_client`.
        // `watch` : « Regarder » (droit `view` d'un compte KyberNow, `POST /api/share/watch`).
        "share": { "available": true, "enabled": share_api::enabled(&s), "watch": true },
        "account": { "own_device": own_account },
        // Ce que cet appareil peut faire ici, par ce chemin (docs/droits.md) ;
        // absent d'une Station d'avant les rôles.
        "access": rights::access(&s, &headers, via.as_ref().map(|v| &v.0)),
        "station": station_info(&s),
        // Cartes Ethernet et Wi-Fi pour le réveil par le réseau (`wake.rs`),
        // lues en mémoire ; les apps les gardent pour réveiller l'ordinateur.
        "wake": crate::wake::for_apps(crate::wake::cards()),
        // Le billet de cet appareil pour le jour où l'ordinateur dormira (docs/reveil.md).
        "wake_pass": crate::wake_others::for_info(&s, &headers, via.as_ref().map(|v| &v.0)),
        // Le relais réglé (docs/relais.md, « info ») : absent sans relais.
        "relay": s.relay.info(&s),
        // Connexion directe hors de chez soi (docs/connexion-directe.md) :
        // `reason` dit pourquoi elle n'est pas permise.
        "direct": crate::direct::info(&s, watcher, via.as_ref().map(|v| v.client.as_str())),
        // Prêt de l'ordinateur (docs/pret.md).
        "lend": lend_api::info(&s),
        // HDR (docs/hdr.md) : `reason` dit pourquoi il n'est pas proposé.
        "hdr": hdr,
        // Manettes (docs/station-macos.md) : `reason` dit pourquoi elles manquent.
        "gamepads": gamepads,
        // PyroWave (docs/pyrowave.md) : `reason` dit pourquoi il n'est pas proposé.
        "pyrowave": pyrowave,
        // L'encodeur se laisse essayer (`/api/stream/encoder`, docs/profil-auto.md).
        "encoder_check": crate::encoder::available(&s.kyber_dir),
        // Jeux et apps à l'accueil (docs/titres.md) : `null` pour qui n'en voit
        // pas, absent d'une Station d'avant. La liste : `/api/titles`.
        "titles": crate::titles::api::info(&s, &headers, via.as_ref().map(|v| &v.0)),
        // Écran en plus, envoi (docs/ecran-en-plus.md) : `null` si la Station ne sait pas.
        "near": crate::near_api::info(&s),
    })))
}

/// `pyrowave` de `info` (docs/pyrowave.md) : le réglage `video.pyrowave`
/// (oui s'il manque), puis la carte qui encode (`pyrowave.rs`, appel
/// bloquant la première fois).
async fn pyrowave_offer(s: &AppState) -> Value {
    let values = s.kyber.values().ok().unwrap_or_default();
    let value = |id: &str| values.iter().find(|f| f.id == id).map(|f| f.value.clone());
    let enabled = value("video.pyrowave").and_then(|v| v.as_bool()).unwrap_or(true);
    // « Débit maximal » (docs/pyrowave.md) : réglé, ou d'après la prise réseau.
    let setting = value("video.pyrowave_max_mbps").and_then(|v| v.as_str().map(str::to_string)).unwrap_or_else(|| "auto".into());
    let max = crate::pyrowave::max_mbps(&setting, crate::wake::link());
    let dir = s.kyber_dir.clone();
    tokio::task::spawn_blocking(move || crate::pyrowave::info(enabled, max, &dir))
        .await
        .unwrap_or(Value::Null)
}

/// Pourquoi la Station ne propose pas le HDR (docs/hdr.md, dans l'ordre du
/// tableau) : `off` (réglé sur « Jamais »), `windows` (avant Windows 11
/// 24H2), `encoder` (x264, ou carte sans HEVC 10 bits) ; `None` : proposé.
fn hdr_unavailable(s: &AppState, gpu: Option<&gpu::GpuStatus>) -> Option<&'static str> {
    if s.display.settings.lock().unwrap().hdr == HdrSetting::Never {
        return Some("off");
    }
    if cfg!(windows) && crate::system::windows_build().unwrap_or(0) < crate::system::HDR_BUILD {
        return Some("windows");
    }
    let encoder = s
        .kyber
        .values()
        .ok()
        .and_then(|v| v.into_iter().find(|f| f.id == "video.encoder"))
        .and_then(|f| f.value.as_str().map(str::to_owned))
        .unwrap_or_else(|| "nvenc".into());
    if !gpu::hdr_encoder(&encoder, gpu.map_or(&[], |g| g.devices.as_slice())) {
        return Some("encoder");
    }
    None
}

/// `hdr` de `info` et de `/api/display` : la raison `display` s'ajoute
/// sans écran virtuel utilisable, quand l'écran principal du PC est en SDR
/// (lu par l'agent, gardé 30 s).
async fn hdr_offer(s: &AppState, gpu: Option<&gpu::GpuStatus>, virtual_display: bool) -> ApiResult<Value> {
    let mut reason = hdr_unavailable(s, gpu);
    if reason.is_none() && !virtual_display {
        let d = s.display.clone();
        if !blocking(move || Ok(d.display_hdr_cached())).await? {
            reason = Some("display");
        }
    }
    Ok(match reason {
        None => json!({ "available": true }),
        Some(reason) => json!({ "available": false, "reason": reason }),
    })
}

/// Le HDR que la Station accorde : ce que l'app demande pour chaque écran,
/// rien quand il n'est pas proposé (raison au journal).
pub(crate) async fn hdr_granted(s: &AppState, wanted: Vec<HdrWish>) -> Vec<HdrWish> {
    if !wanted.iter().any(Option::is_some) {
        return wanted;
    }
    let gpu = tokio::task::spawn_blocking(gpu::status).await.ok().flatten();
    match hdr_unavailable(s, gpu.as_ref()) {
        None => wanted,
        Some(reason) => {
            tracing::info!("HDR demandé mais pas proposé par cette Station ({reason}) : image en SDR");
            vec![None; wanted.len()]
        }
    }
}

/// Écrans qu'une session peut avoir : 1 sans écran virtuel utilisable
/// (pilote absent, déclenchement coupé), comme une Station antérieure.
fn max_screens(available: bool, trigger: Trigger) -> usize {
    if available && trigger != Trigger::Off { crate::display::MAX_SCREENS } else { 1 }
}

/// La Station pour la rubrique « Station » des réglages des apps : sa
/// version, la mise à jour disponible, un redémarrage en cours. Lu en
/// mémoire seulement : les apps demandent `info` toutes les 8 s.
fn station_info(s: &AppState) -> Value {
    json!({
        "version": crate::update::current(),
        "update": s.updater.brief().json(),
        "restarting": s.station.restarting(),
    })
}

// --- La Station entière : redémarrage et mise à jour --------------------------

/// Réponse à un compte refusé sur les routes de la Station, comme à un mot de
/// passe faux à la connexion d'Admin : ralentit les essais répétés.
#[cfg(not(test))]
pub(crate) const FAILED_TRY_DELAY: Duration = Duration::from_millis(800);
#[cfg(test)]
pub(crate) const FAILED_TRY_DELAY: Duration = Duration::ZERO;

#[derive(Deserialize, Default)]
struct StationBody {
    /// Identifiant de l'appareil qui demande : son nom va au fil d'événements,
    /// il ne donne aucun droit.
    #[serde(default)]
    device_id: Option<String>,
    /// Même si un appareil est en session (sa session sera coupée).
    #[serde(default)]
    force: bool,
}

/// Corps facultatif (`{}` ou rien).
fn station_body(body: &Bytes) -> Result<StationBody, Refusal> {
    if body.iter().all(u8::is_ascii_whitespace) {
        return Ok(StationBody::default());
    }
    serde_json::from_slice(body).map_err(|e| {
        Refusal::new(StatusCode::BAD_REQUEST, "bad_request", Msg::new("api.unreadableBody").with("error", e.to_string()))
    })
}

/// Refus d'une route de la Station : le message (langue de la requête), un
/// code stable que lisent les apps (`code` : `session`, `installing`,
/// `restarting`, `up_to_date`, `requires_setup`, `not_installable`,
/// `too_soon`, `locked`, `unauthorized`, `not_trusted`, `bad_request`,
/// `failed` ; ceux des réglages : docs/droits.md) et, selon
/// le cas, l'appareil en session (`device`) ou le délai d'attente en
/// secondes (`retry_after`, aussi en en-tête `Retry-After`).
#[derive(Debug)]
pub(crate) struct Refusal {
    pub(crate) status: StatusCode,
    pub(crate) code: &'static str,
    pub(crate) error: String,
    device: Option<String>,
    retry_after: Option<u64>,
}

impl Refusal {
    /// Un autre mot pour le même refus.
    pub(crate) fn code(mut self, code: &'static str) -> Self {
        self.code = code;
        self
    }

    pub(crate) fn new(status: StatusCode, code: &'static str, msg: Msg) -> Self {
        Self::said(status, code, msg.text())
    }

    /// Avec un message déjà écrit.
    pub(crate) fn said(status: StatusCode, code: &'static str, error: String) -> Self {
        Refusal { status, code, error, device: None, retry_after: None }
    }

    pub(crate) fn device(mut self, name: &str) -> Self {
        self.device = Some(name.to_string());
        self
    }

    pub(crate) fn retry_after(mut self, seconds: u64) -> Self {
        self.retry_after = Some(seconds);
        self
    }
}

impl IntoResponse for Refusal {
    fn into_response(self) -> Response {
        let mut body = json!({ "error": self.error, "code": self.code });
        if let Some(device) = &self.device {
            body["device"] = json!(device);
        }
        if let Some(seconds) = self.retry_after {
            body["retry_after"] = json!(seconds);
        }
        let mut res = (self.status, Json(body)).into_response();
        if let Some(seconds) = self.retry_after {
            res.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from(seconds));
        }
        res
    }
}

impl From<ApiError> for Refusal {
    fn from(e: ApiError) -> Self {
        Refusal { status: e.0, code: "failed", error: e.1, device: None, retry_after: None }
    }
}

/// Qui demande un redémarrage ou une mise à jour de la Station.
enum Caller {
    /// Une app KyberNow Link : son compte Kyber.
    Device(String),
    /// Un compte KyberNow qui a le droit Administrer (son jeton, consommé) :
    /// « Léa Martin · iPad de Léa ».
    Account(String),
    /// Admin lui-même (sa session, sans `Authorization`).
    Admin,
}

/// Le compte de la requête, comme `stream_user`, avec le blocage de la
/// connexion d'Admin après des essais ratés (par adresse, même compteur). Un
/// succès ne remet pas ce compteur à zéro : un compte Kyber ne doit pas
/// servir à effacer les échecs de la connexion d'Admin depuis la même adresse.
/// Le droit ne dépend que du compte et de son rôle (docs/droits.md) : un
/// appareil de confiance, ou ajouté avant les rôles ; un compte KyberNow, avec
/// le droit Administrer (y compris par le relais) que l'administrateur ne lui
/// a pas retiré ici, et un jeton qui ne sert qu'à cela.
async fn station_caller(s: &AppState, peer: SocketAddr, headers: &HeaderMap, use_: Use) -> Result<Caller, Refusal> {
    if let Some(wait) = s.auth.locked_for(peer.ip()) {
        let seconds = wait.as_secs().max(1);
        return Err(Refusal::new(StatusCode::TOO_MANY_REQUESTS, "locked", Msg::new("api.tooManyTries").with("seconds", seconds)).retry_after(seconds));
    }
    // Un compte KyberNow : le droit Administrer, et pour agir un jeton qui ne sert qu'une fois.
    if let Some(found) = crate::accounts::authorize(s, headers, Some(Right::Admin), use_, false) {
        return match found {
            Ok(grant) => {
                let who = rights::kybernow_caller(s, &grant);
                if who.may.station { Ok(Caller::Account(grant.label())) } else { Err(who.refusal()) }
            }
            Err(denied) => {
                s.auth.note_failure(peer.ip());
                tokio::time::sleep(FAILED_TRY_DELAY).await;
                Err(Refusal::new(denied.status(), denied.code(), denied.msg()))
            }
        };
    }
    let admin = !headers.contains_key(header::AUTHORIZATION) && auth::session_token(headers).is_some_and(|t| s.auth.session_valid(&t));
    match stream_user(s, headers) {
        Ok(_) if admin => Ok(Caller::Admin),
        Ok(user) => {
            let who = rights::kyber_caller(s, user.clone());
            if who.may.station { Ok(Caller::Device(user)) } else { Err(who.refusal()) }
        }
        Err(e) => {
            s.auth.note_failure(peer.ip());
            tokio::time::sleep(FAILED_TRY_DELAY).await;
            Err(Refusal { code: "unauthorized", ..e.into() })
        }
    }
}

/// La ligne du fil : l'appareil (par son identifiant, s'il utilise ce compte),
/// sinon son compte, ou Admin ; un compte KyberNow par son nom (`kyber_named`).
fn station_event(s: &AppState, caller: &Caller, device_id: Option<&str>, keys: [&str; 3], kyber_named: &str) -> Msg {
    let [named, account, admin] = keys;
    match caller {
        Caller::Admin => Msg::new(admin),
        Caller::Account(name) => Msg::new(kyber_named).with("name", name.as_str()),
        Caller::Device(user) => match device_id.and_then(|id| s.activity.device_name(id, user)) {
            Some(name) => Msg::new(named).with("name", name),
            None => Msg::new(account).with("account", user.as_str()),
        },
    }
}

/// 409 pendant une installation ou un redémarrage déjà lancés.
fn station_busy(s: &AppState, installing: bool) -> Result<(), Refusal> {
    if installing {
        return Err(Refusal::new(StatusCode::CONFLICT, "installing", Msg::new("update.alreadyInstalling")));
    }
    if s.station.restarting() {
        return Err(Refusal::new(StatusCode::CONFLICT, "restarting", Msg::new("station.alreadyRestarting")));
    }
    Ok(())
}

/// Redémarre la Station entière par l'assistant détaché (Admin et Kyber
/// s'arrêtent, puis Kyber et Admin repartent) : 409 pendant une installation,
/// un redémarrage ou une session (sauf `force`), 429 moins d'une minute après
/// le précédent. `event` : la ligne du fil, écrite si le redémarrage part.
fn restart_station(s: &AppState, force: bool, event: Msg) -> Result<(), Refusal> {
    station_busy(s, s.updater.installing())?;
    // L'appareil en session, ou les invités d'un partage (leurs prénoms).
    if !force && let Some(who) = share_api::occupant(s) {
        let key = match who {
            share_api::Occupant::Guests(_) => "station.restartConflictShare",
            share_api::Occupant::Borrower(_) => "station.restartConflictLend",
            share_api::Occupant::Host(_) => "station.restartConflict",
        };
        let msg = Msg::new(key).with("name", who.name());
        return Err(Refusal::new(StatusCode::CONFLICT, "session", msg).device(who.name()));
    }
    match s.station.restart() {
        Ok(()) => {
            tracing::info!("redémarrage de la Station lancé : {event}");
            s.activity.event("info", event);
            Ok(())
        }
        Err(station::Refused::TooSoon(wait)) => {
            let seconds = wait.as_secs().max(1);
            Err(Refusal::new(StatusCode::TOO_MANY_REQUESTS, "too_soon", Msg::new("station.tooSoon").with("seconds", seconds)).retry_after(seconds))
        }
        Err(station::Refused::Failed(e)) => {
            tracing::warn!("redémarrage de la Station : {e:#}");
            Err(Refusal { status: StatusCode::INTERNAL_SERVER_ERROR, code: "failed", error: i18n::error_text(i18n::current(), &e), device: None, retry_after: None })
        }
    }
}

fn accepted(body: Value) -> Response {
    (StatusCode::ACCEPTED, Json(body)).into_response()
}

/// « Redémarrer la Station » d'une app (compte Kyber, ou session d'Admin) :
/// `{"device_id", "force"}` facultatifs, `202 {"ok": true}` avant l'arrêt.
async fn stream_station_restart(
    State(s): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Refusal> {
    let caller = station_caller(&s, peer, &headers, Use::Once).await?;
    let body = station_body(&body)?;
    let keys = ["events.stationRestarted", "events.stationRestartedAccount", "events.stationRestartedAdmin"];
    let event = station_event(&s, &caller, body.device_id.as_deref(), keys, "events.stationRestartedNamed");
    restart_station(&s, body.force, event)?;
    // Les invités d'un partage l'apprennent (« arrêté ») avant l'arrêt.
    share_api::close_share(&s).await;
    Ok(accepted(json!({ "ok": true })))
}

/// « Redémarrer la Station » de l'icône (jeton local, hors prêt), STWIN-45 :
/// le même redémarrage que la page Système (assistant en SYSTEM, qui arrête de
/// force un service bloqué en cours d'arrêt). L'icône a déjà demandé
/// confirmation s'il y a une session ou un partage (`force`).
async fn local_station_restart(State(s): State<AppState>, ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap, body: Bytes) -> Response {
    // Le secours quand Kyber ne répond plus : dans le doute, elle redémarre.
    if let Err(e) = local_at_the_desk(&s, peer, &headers, rights::Doubt::Allow).await {
        return e.into_response();
    }
    let started = station_body(&body).and_then(|b| restart_station(&s, b.force, Msg::new("events.stationRestartedTray")));
    match started {
        Ok(()) => {
            share_api::close_share(&s).await;
            accepted(json!({ "ok": true }))
        }
        Err(refusal) => refusal.into_response(),
    }
}

/// « Redémarrer la Station » de la page Système d'Admin (sa session).
async fn admin_station_restart(State(s): State<AppState>, body: Bytes) -> Result<Response, Refusal> {
    let body = station_body(&body)?;
    restart_station(&s, body.force, Msg::new("events.stationRestartedAdmin"))?;
    share_api::close_share(&s).await;
    Ok(accepted(json!({ "ok": true })))
}

/// Vérification des mises à jour demandée par une app KyberNow Link (même
/// compte que `GET /api/stream/info`) : au premier lancement après une mise
/// à jour de l'app, ou quand la Station est plus ancienne qu'elle. Le flux
/// est interrogé au plus une fois par 10 minutes (sinon le résultat gardé) ;
/// rend `{"ok": true, "station": …}`, l'objet `station` d'`info`.
/// Même droit que « Mettre à jour » : qui ne peut pas installer n'a rien à vérifier.
async fn stream_station_check(State(s): State<AppState>, ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap) -> Result<Json<Value>, Refusal> {
    station_caller(&s, peer, &headers, Use::Reusable).await?;
    let updater = s.updater.clone();
    blocking(move || Ok(updater.check_unless_fresh(STATION_CHECK_FRESH))).await?;
    Ok(Json(json!({ "ok": true, "station": station_info(&s) })))
}

/// Une vérification demandée par une app réutilise le résultat d'une autre
/// de moins de 10 minutes.
const STATION_CHECK_FRESH: Duration = Duration::from_secs(600);

/// « Mettre à jour la Station » d'une app : la même installation
/// qu'« Installer maintenant » dans Admin. 409 sans version installable
/// depuis un appareil (à jour, installateur requis, paquet refusé), pendant
/// une installation, un redémarrage, ou une session (sauf `force`) ; sinon
/// le paquet est téléchargé et vérifié, l'applicateur lancé, puis
/// `202 {"ok": true, "version"}`.
async fn stream_station_update(
    State(s): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Refusal> {
    let caller = station_caller(&s, peer, &headers, Use::Once).await?;
    let body = station_body(&body)?;
    let brief = s.updater.brief();
    station_busy(&s, brief.installing)?;
    let Some(version) = brief.available.as_deref() else {
        let msg = Msg::new("station.upToDate").with("version", crate::update::current());
        return Err(Refusal::new(StatusCode::CONFLICT, "up_to_date", msg));
    };
    if brief.requires_setup {
        let msg = Msg::new("station.requiresSetup").with("version", version).with("setup", brief.setup);
        return Err(Refusal::new(StatusCode::CONFLICT, "requires_setup", msg));
    }
    if !brief.installable {
        let reason = brief.refusal.clone().unwrap_or_else(|| Msg::new("update.unknownReason"));
        let msg = Msg::new("station.notInstallable").with("version", version).with_msg("reason", reason);
        return Err(Refusal::new(StatusCode::CONFLICT, "not_installable", msg));
    }
    if !body.force && let Some(who) = share_api::occupant(&s) {
        let key = match who {
            share_api::Occupant::Guests(_) => "update.sessionConflictShare",
            share_api::Occupant::Borrower(_) => "update.sessionConflictLend",
            share_api::Occupant::Host(_) => "update.sessionConflictNamed",
        };
        let msg = Msg::new(key).with("name", who.name());
        return Err(Refusal::new(StatusCode::CONFLICT, "session", msg).device(who.name()));
    }
    let installed = launch_install(&s).await?;
    share_api::close_share(&s).await;
    let keys = ["events.stationUpdate", "events.stationUpdateAccount", "events.installing"];
    let event = station_event(&s, &caller, body.device_id.as_deref(), keys, "events.stationUpdateNamed").with("version", installed.as_str());
    s.activity.event("info", event);
    Ok(accepted(json!({ "ok": true, "version": installed })))
}

/// Une app annonce son écran avant de se connecter à Kyber.
/// Adresse préférée de la Station pour l'image de cet appareil
/// (`crate::mac::preferred_host`) ; l'adresse qu'il a appelée vient de
/// l'en-tête `Host`. Station Windows : rien.
fn preferred_kyber_host(peer: SocketAddr, headers: &HeaderMap) -> Option<String> {
    #[cfg(not(windows))]
    {
        let called = headers
            .get(axum::http::header::HOST)
            .and_then(|h| h.to_str().ok())
            .and_then(|h| h.parse::<SocketAddr>().ok().map(|a| a.ip()).or_else(|| h.parse().ok()));
        let host = crate::mac::preferred_host(peer.ip(), called);
        if let Some(h) = &host {
            tracing::info!("image par l'adresse {h} (appelée : {:?})", called);
        }
        host
    }
    #[cfg(windows)]
    {
        let _ = (peer, headers);
        None
    }
}

async fn stream_prepare(
    State(s): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    via: Option<axum::Extension<crate::relay::Via>>,
    Json(body): Json<PrepareBody>,
) -> ApiResult<Response> {
    let user = stream_user(&s, &headers)?;
    // L'app la redemande d'elle-même, mais la session est passée à un autre
    // appareil : elle n'y revient que si la personne le veut (docs/envoyer.md).
    if let Some(d) = body.device.as_ref().filter(|_| body.resume)
        && let Some(moved) = crate::passage::moved(&s, &rights::device_key(&s, &user, &d.id), &user)
    {
        let to = moved["to"]["name"].as_str().unwrap_or_default().to_string();
        let error = Msg::new("near.moved").with("name", to).text();
        return Ok((StatusCode::CONFLICT, Json(json!({ "error": error, "code": "moved", "moved": moved }))).into_response());
    }
    prepare_for(s, peer, headers, via, user, None, body).await.map(IntoResponse::into_response)
}

/// `prepare` d'une session d'écran ([`crate::screen`]) : l'appareil est celui de la session, pas celui que
/// la page annonce ; rien ne s'ouvre au début. `agreed` : l'occupant que la personne accepte de couper.
pub(crate) async fn prepare_screen(
    s: &AppState,
    peer: SocketAddr,
    headers: HeaderMap,
    via: Option<axum::Extension<crate::relay::Via>>,
    me: &crate::screen::Me,
    agreed: Option<&str>,
    body: Value,
) -> Result<Value, Response> {
    let mut body: PrepareBody = serde_json::from_value(body)
        .map_err(|e| ApiError::msg(StatusCode::BAD_REQUEST, Msg::new("api.unreadableBody").with("error", e.to_string())).into_response())?;
    body.device = Some(me.device());
    (body.title, body.title_opened) = (None, true);
    let refused = std::sync::Mutex::new(None);
    // Vérifié au dernier moment, juste avant de prendre la main.
    let gate = || crate::screen::may_take(s, me, agreed).map_err(|r| *refused.lock().unwrap() = Some(r)).is_ok();
    let answer = prepare_for(s.clone(), peer, headers, via, me.kyber_user.clone(), Some(&gate), body).await;
    match (refused.into_inner().unwrap(), answer) {
        (Some(r), _) => Err(r),
        (None, Ok(Json(v))) => Ok(v),
        (None, Err(e)) => Err(e.into_response()),
    }
}

/// `gate` : une session d'écran, et la dernière vérification avant de prendre la main.
async fn prepare_for(
    s: AppState,
    peer: SocketAddr,
    headers: HeaderMap,
    via: Option<axum::Extension<crate::relay::Via>>,
    user: String,
    gate: Option<&(dyn Fn() -> bool + Send + Sync)>,
    mut body: PrepareBody,
) -> ApiResult<Json<Value>> {
    // L'appareil tel qu'Admin le range, pas tel qu'il s'annonce.
    let claimed = body.device.as_ref().map(|d| d.id.clone());
    if let Some(d) = body.device.as_mut().filter(|d| gate.is_none() && !d.id.trim().is_empty()) {
        d.id = rights::device_key(&s, &user, &d.id);
    }
    // Pendant un prêt, pas de session d'un autre appareil (docs/pret.md). Relu
    // après l'attente de la main, et juste avant d'ouvrir : un prêt a pu commencer.
    let not_lent = || match s.lend.borrower() {
        Some(name) => Err(ApiError::msg(StatusCode::CONFLICT, Msg::new("lend.inUse").with("name", name))),
        None => Ok(()),
    };
    not_lent()?;
    let trigger = s.display.settings.lock().unwrap().trigger;
    // Sans écrans virtuels possibles (Station Mac pour l'instant), l'écran tel qu'il est.
    let virtual_display = trigger != Trigger::Off && body.virtual_display != Some(false) && s.display.supported();
    let screens: Option<Vec<Screen>> = body.screens.as_ref().map(|l| l.iter().map(|p| p.screen).collect());
    // Disposition refusée avant de toucher à quoi que ce soit (son, écrans,
    // session en cours d'un autre appareil).
    if let Some(screens) = screens.as_deref().filter(|_| virtual_display) {
        crate::display::validate_screens(screens)?;
    }
    // HDR voulu pour chaque écran, dans l'ordre de `screens` (docs/hdr.md).
    let hdr_wanted: Vec<HdrWish> = match &body.screens {
        Some(list) => list.iter().map(|p| wish(p.hdr, p.luminance)).collect(),
        None => vec![wish(body.hdr, body.luminance)],
    };
    let hdr_wanted = hdr_granted(&s, hdr_wanted).await;
    let _preparing = Preparing::new(&s.preparing);
    let port = s.kyber.port();
    let (device_id, device_name) = activity::identity(body.device.as_ref(), &user);
    // Comptée, cette préparation retient tout passage : il a pu avoir lieu juste avant.
    if body.resume && let Some(moved) = crate::passage::moved(&s, &device_id, &user) {
        return Err(ApiError::msg(StatusCode::CONFLICT, Msg::new("near.moved").with("name", moved["to"]["name"].as_str().unwrap_or_default())));
    }
    let (entry, key) = crate::accounts::session_owner(&s, &headers);
    // Par le relais : ce client joint Kyber, et le fil le dit une fois.
    let relay_session = via.map(|axum::Extension(v)| (v, device_id.clone(), device_name.clone()));
    // Station Mac branchée en Ethernet et en Wi-Fi : l'image par l'Ethernet.
    let kyber_host = if relay_session.is_none() { preferred_kyber_host(peer, &headers) } else { None };
    let relay_ready = |s: &AppState| {
        if let Some((via, id, name)) = &relay_session
            && s.relay.note_session(via, id, &user, name)
        {
            tracing::info!("{name} est en session par le relais");
            s.activity.event("info", Msg::new("events.relaySession").with("name", name.as_str()));
        }
    };

    // Par le relais : le nom que l'app met sur les flux de cette session.
    let name_flows = |s: &AppState, answer: &mut Value| {
        if let Some((via, id, _)) = &relay_session {
            s.relay.dated(&via.client, crate::accounts::token_left(s, &headers));
            answer["holder"] = json!(s.relay.device_holder(via, id));
            // Lu avant de donner ses adresses (docs/connexion-directe.md).
            answer["direct"] = crate::direct::info(s, false, Some(&via.client));
        }
    };

    // Un écran en plus que cette session n'a pas voulu, ou dont elle prend la place.
    let mine = s.activity.live().filter(|l| activity::Activity::is_live(l, &user, Some(&device_id))).and_then(|l| l.key);
    let mine = mine.or_else(|| key.clone()).map(|key| crate::near::party_id(&user, &key));
    crate::near_api::make_room(&s, &user, mine.as_deref(), virtual_display).await;

    // Compte accepté pendant la session d'un autre : Kyber ne le connaît pas encore.
    if s.pending_access.waits_for(&user) {
        tracing::info!("{device_name} se connecte avec un compte que Kyber n'a pas encore lu");
        // Port de Kyber : 8080 par défaut (comme `status`).
        grant_pending_access(&s, &user, &device_id, port.unwrap_or(8080)).await?;
    }

    // Reprise de main : un autre appareil est en session. La console lui
    // demande de finir (il l'apprend à son signal de vie suivant, 5 s au plus)
    // et attend qu'il ait rendu la main avant de préparer l'écran du nouveau.
    // L'app ouverte au début de ses sessions (réglée dans Admin), s'il en a une.
    let launch = s.activity.launch_of(&device_id).or_else(|| s.activity.launch_of(claimed.as_deref()?)).map(|(l, _)| l);
    // Un titre choisi à l'accueil passe avant elle.
    let title = body.title.as_deref().filter(|_| !body.title_opened).map(|id| {
        crate::titles::api::wanted(&s, &headers, relay_session.as_ref().map(|r| &r.0), id).map(|(title, who)| Wanted::new(title, launch.as_ref(), who))
    });
    let launch = if title.is_some() || body.title_opened { None } else { launch };
    if gate.is_some_and(|may| !may()) {
        return Err(ApiError::msg(StatusCode::CONFLICT, Msg::new("screen.end")));
    }
    if let activity::Claim::Waiting { previous } = s.activity.claim(&device_id, &user, &device_name) {
        tracing::info!("{device_name} prend la main : on attend que {previous} se déconnecte");
        // Si l'arrivant veut la même app que le partant, elle reste ouverte.
        let next = title.as_ref().and_then(|t| t.as_ref().ok()).map(|w| &w.launch).or(launch.as_ref());
        s.launcher.expect_takeover(&device_name, next);
        let _waits = s.activity.waits();
        let deadline = tokio::time::Instant::now() + TAKEOVER_WAIT;
        loop {
            match s.activity.live_device_id() {
                Some(id) if id != device_id => {}
                _ => break,
            }
            if tokio::time::Instant::now() >= deadline {
                // Il ne répond plus : sa session est close, ses écrans et son
                // son seront repris par la préparation qui suit.
                if let Some(live) = s.activity.live() {
                    s.activity.drop_live(Msg::new("events.noHandover").with("device", device_name.as_str()));
                    crate::cut::replaced(&s, &live, &user).await;
                }
                break;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        not_lent()?;
    }

    // Un partage qui n'est pas celui de cet appareil (lancé depuis le PC, ou
    // celui d'un appareil qui vient de rendre la main) s'arrête : l'écran
    // virtuel de l'arrivant éteindrait celui que regardent les invités.
    if s.share.is_open() && !s.share.hosted_by(&device_id) {
        share_api::close_share(&s).await;
    }

    // L'ancien a rendu la main, mais sa fin peut durer encore une seconde : elle
    // arrêterait l'écran et le son que l'on prépare ici.
    let deadline = tokio::time::Instant::now() + TAKEOVER_WAIT;
    while s.ending.load(Ordering::SeqCst) > 0 && tokio::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    // Le son d'abord : la sortie d'origine (souvent l'HDMI d'un écran)
    // disparaît quand les écrans physiques s'éteignent.
    let a = s.audio.clone();
    let channels = body.audio_channels;
    let audio = blocking(move || Ok(a.start(Origin::App, channels))).await?;
    // Veille du plein écran (mode jeu de la souris dans l'app).
    s.foreground.start(&s.data_dir);
    let mode_info = ModeInfo { width: body.width, height: body.height, refresh: body.refresh };
    let launch_name = launch.as_ref().map(|l| l.name.clone());
    if !virtual_display {
        // Sans écran virtuel, Admin ne touche pas aux écrans du PC : le HDR
        // est celui que l'écran principal a déjà.
        let hdr = match hdr_wanted.first() {
            Some(Some(_)) => {
                let d = s.display.clone();
                vec![blocking(move || Ok(d.display_hdr())).await?]
            }
            _ => vec![false],
        };
        not_lent()?;
        crate::passage::opens(&s, &device_id, &user).await;
        s.activity.begin(body.device.clone(), &user, Some(mode_info), body.profile.clone());
        s.activity.owned_by(&device_id, entry, key);
        crate::passage::resumed(&s, &device_id, &user);
        crate::near_api::session_began(&s).await;
        let title = start(&s, device_id, device_name, title, launch, body.profile.clone());
        relay_ready(&s);
        let mut answer = json!({
            "virtual_display": false, "audio": audio, "kyber_port": port, "kyber_host": kyber_host, "heartbeat_seconds": 5,
            "kyber_fingerprint": crate::kyber_proxy::kyber_fingerprint(&s),
            "launch": launch_name,
            "title": title,
            "hdr": hdr,
        });
        account_kyber_token(&s, &headers, &user, &mut answer);
        named_kyber_token(&s, &user, &mut answer);
        name_flows(&s, &mut answer);
        if gate.is_none() {
            near_session(&s, &user, &mut answer);
        }
        return Ok(Json(answer));
    }
    let d = s.display.clone();
    let follow = body.follow.filter(|_| screens.is_none());
    d.set_follow(follow);
    let (u, id, policy) = (user.clone(), device_id.clone(), body.mode_policy);
    // Le HDR des écrans est en place avant la réponse (et avant les captures WGC).
    let (applied, screens, hdr) = match screens {
        // Multi-écrans : la réponse donne les écrans en place, dans l'ordre de la demande.
        Some(screens) => {
            let started = blocking(move || d.start_screens_hdr(Origin::App, screens, &hdr_wanted, Some(u), Some(id), policy)).await?;
            (started.applied, Some(started.screens), started.hdr)
        }
        None => {
            let mode = Mode { width: body.width, height: body.height, refresh: body.refresh };
            let started =
                blocking(move || d.start_screens_hdr(Origin::App, vec![Screen::single(mode)], &hdr_wanted, Some(u), Some(id), policy)).await?;
            (started.applied, None, started.hdr)
        }
    };
    // Station Linux : Kyber apprend les écrans virtuels par le fichier que
    // tient l'agent des écrans (relu toutes les 250 ms). L'app choisit son
    // écran dans la liste de Kyber dès la réponse : on attend qu'elle les
    // ait, 2 s au plus (sinon l'app prenait l'écran d'avant, refusé).
    if cfg!(target_os = "linux") {
        let mut names: Vec<&str> = applied["gdi_name"].as_str().into_iter().collect();
        if let Some(list) = applied["screens"].as_array() {
            names.extend(list.iter().filter_map(|v| v["gdi_name"].as_str()));
        }
        let wanted: Vec<u32> = names.iter().map(|n| crate::display::kyber_display_id(n)).collect();
        if !wanted.is_empty() {
            let started = std::time::Instant::now();
            loop {
                let known = crate::share_api::kyber_display_ids(&s).await.unwrap_or_default();
                if wanted.iter().all(|id| known.contains(id)) {
                    tracing::info!("écrans de la session connus de Kyber en {} ms", started.elapsed().as_millis());
                    break;
                }
                if started.elapsed() > std::time::Duration::from_secs(2) {
                    tracing::warn!("Kyber ne liste pas encore les écrans {wanted:?} (il a {known:?})");
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
        }
    }
    // Modes des écrans pris, le principal en premier (fil d'événements).
    let taken: Vec<ModeInfo> = screens
        .iter()
        .flatten()
        .flatten()
        .map(|s| (s.primary, ModeInfo { width: s.width, height: s.height, refresh: s.refresh }))
        .fold(Vec::new(), |mut all, (primary, m)| {
            if primary { all.insert(0, m) } else { all.push(m) }
            all
        });
    let mode_info = taken.first().copied().unwrap_or(mode_info);
    // La session n'est ouverte qu'une fois l'écran en place : un échec ne
    // laisse pas un appareil « connecté » dans la vue d'ensemble.
    if let Err(lent) = not_lent() {
        // L'écran est à l'ami, sauf s'il est encore celui de cet appareil.
        if s.display.owned_by(&device_id) {
            let d = s.display.clone();
            blocking(move || Ok(d.stop("un prêt commence"))).await?;
        }
        return Err(lent);
    }
    crate::passage::opens(&s, &device_id, &user).await;
    s.activity.begin_screens(body.device.clone(), &user, Some(mode_info), taken, body.profile.clone());
    s.activity.owned_by(&device_id, entry, key);
    crate::passage::resumed(&s, &device_id, &user);
    crate::near_api::session_began(&s).await;
    // Son partage suit son écran principal (recréé, il a pu changer de nom).
    share_api::refresh_host_display(&s, &device_id).await;
    // L'app de l'appareil s'ouvre sur l'écran virtuel, en fond (elle attend
    // le déverrouillage de Windows s'il le faut).
    // Ce que l'écran sait faire de la fenêtre de l'app (docs/ecran-fenetre.md).
    let (resize, sizes) = match s.display.ability(&device_id) {
        Ability::Live => ("live", Vec::new()),
        Ability::OnRequest(sizes) => ("on_request", sizes),
        Ability::None => ("none", Vec::new()),
    };
    let title = start(&s, device_id, device_name, title, launch, body.profile.clone());
    relay_ready(&s);
    let mut answer = json!({
        "resize": resize,
        "sizes": sizes,
        // Station Mac : des écrans du Mac sont restés allumés.
        "displays_on": s.display.displays_on(),
        "virtual_display": true, "applied": applied, "audio": audio, "kyber_port": port, "kyber_host": kyber_host, "heartbeat_seconds": 5,
        "kyber_fingerprint": crate::kyber_proxy::kyber_fingerprint(&s),
        "launch": launch_name,
        // Où en est le titre choisi ; la suite vient avec le signe de vie.
        "title": title,
        // HDR obtenu pour chaque écran, dans l'ordre de `screens`.
        "hdr": hdr,
    });
    if let Some(screens) = screens {
        answer["screens"] = json!(screens);
    }
    account_kyber_token(&s, &headers, &user, &mut answer);
    named_kyber_token(&s, &user, &mut answer);
    name_flows(&s, &mut answer);
    if gate.is_none() {
        near_session(&s, &user, &mut answer);
    }
    Ok(Json(answer))
}

/// Ce que l'app montre avec sa clé pour dire que cette session est la sienne
/// (docs/ecran-en-plus.md) ; rien si la Station n'a rien à y proposer, ou si
/// une clé l'a déjà prouvé.
fn near_session(s: &AppState, user: &str, answer: &mut Value) {
    if !s.near.offered().is_empty()
        && let Some(live) = s.activity.live().filter(|l| l.user == user && l.key.is_none())
    {
        answer["near_session"] = live.secret.into();
    }
}

/// Au début d'une session : le titre choisi à l'accueil, sinon l'app de
/// l'appareil. Rend `title` de la réponse.
fn start(s: &AppState, device_id: String, device_name: String, title: Option<Result<Wanted, ()>>, launch: Option<Launch>, profile: Option<String>) -> Value {
    match (title, launch) {
        (Some(Ok(wanted)), _) => s.launcher.title_started(device_id, device_name, wanted),
        // Caché, refusé ou inconnu : la même réponse ; la session s'ouvre.
        (Some(Err(())), _) => json!({ "id": null, "state": TitleState::Unknown, "launcher": null }),
        (None, Some(l)) => {
            s.launcher.session_started(device_id, device_name, l, profile);
            Value::Null
        }
        (None, None) => Value::Null,
    }
}

/// Un compte KyberNow n'a pas de compte dans la configuration de Kyber : la
/// réponse de `prepare` lui donne un jeton de Kyber (`kyber_token`, la durée
/// d'un jeton d'accès), celle du signe de vie un neuf (l'app le donne à Kyber
/// pour ses reconnexions).
fn account_kyber_token(s: &AppState, headers: &HeaderMap, user: &str, answer: &mut Value) {
    if crate::accounts::bearer(headers).is_none() {
        return;
    }
    if let Some(secret) = s.kyber.jwt_secret() {
        let lifetime = crate::accounts::KYBER_TOKEN_LIFETIME;
        answer["kyber_token"] = json!({ "token": crate::kyber_proxy::jwt(&secret, user, lifetime), "user": user, "expires": lifetime });
    }
}

/// Une session passée d'un appareil à l'autre porte un nom à elle dans Kyber,
/// sans mot de passe : son jeton, quel que soit le compte (docs/envoyer.md).
fn named_kyber_token(s: &AppState, user: &str, answer: &mut Value) {
    if let Some(token) = s.activity.live().filter(|l| l.user == user).and_then(|l| crate::passage::kyber_token(s, &l)) {
        answer["kyber_token"] = token;
    }
}

#[derive(Deserialize)]
struct HdrBody {
    device_id: String,
    /// HDR voulu pour chaque écran, dans l'ordre de `screens` de `prepare`.
    #[serde(default)]
    hdr: Vec<bool>,
    /// Valeurs de chaque écran de l'appareil (`null` ou absentes : par défaut).
    #[serde(default)]
    luminance: Vec<Option<ScreenLuminance>>,
}

/// Bascule le HDR des écrans en cours de session (docs/hdr.md) : la puce de
/// la barre, ou un écran de l'appareil qui perd ou retrouve le HDR. Pour
/// l'appareil en session seulement (`409` sinon). Rend le HDR obtenu pour
/// chaque écran ; l'app relance ensuite l'image des écrans touchés.
async fn stream_hdr(State(s): State<AppState>, headers: HeaderMap, Json(mut body): Json<HdrBody>) -> ApiResult<Json<Value>> {
    let user = stream_user(&s, &headers)?;
    body.device_id = rights::device_key(&s, &user, &body.device_id);
    if !s.activity.live().is_some_and(|l| l.device_id == body.device_id && l.user == user) {
        return Err(ApiError::msg(StatusCode::CONFLICT, Msg::new("api.hdrNotInSession")));
    }
    let wishes = body.hdr.iter().enumerate().map(|(i, on)| wish(*on, body.luminance.get(i).copied().flatten())).collect();
    let wanted = hdr_granted(&s, wishes).await;
    let (d, id) = (s.display.clone(), body.device_id);
    let hdr = blocking(move || {
        Ok(match d.set_session_hdr(&id, &wanted) {
            Some(hdr) => hdr,
            // Sans écran virtuel : rien ne change, le HDR est celui de l'écran du PC.
            None => vec![wanted.first().is_some_and(Option::is_some) && d.display_hdr()],
        })
    })
    .await?;
    Ok(Json(json!({ "hdr": hdr })))
}

#[derive(Deserialize)]
struct ResizeBody {
    device_id: String,
    #[serde(flatten)]
    mode: Mode,
    /// La personne accepte que l'écran change sous un jeu.
    #[serde(default)]
    game: bool,
}

/// « Comme la fenêtre » (docs/ecran-fenetre.md) : l'écran virtuel de
/// l'appareil en session prend la taille de sa fenêtre, sans être refait.
/// Pour cet appareil seulement (`409` sinon : invité, ami, autre appareil).
/// `state` : `changed`, `game` (un jeu est ouvert, rien n'a changé),
/// `rebuild` (cet écran ne change pas en direct), `failed` (revenu au mode
/// d'avant) ; `applied` : le mode de l'écran ensuite. `429` : moins d'une
/// demi-seconde après le changement précédent, rien n'a changé.
async fn stream_resize(State(s): State<AppState>, headers: HeaderMap, Json(mut body): Json<ResizeBody>) -> ApiResult<Json<Value>> {
    let user = stream_user(&s, &headers)?;
    body.device_id = rights::device_key(&s, &user, &body.device_id);
    let refused = || ApiError::msg(StatusCode::CONFLICT, Msg::new("api.resizeNotInSession"));
    if !s.activity.live().is_some_and(|l| l.device_id == body.device_id && l.user == user && !l.end_requested) {
        return Err(refused());
    }
    if !body.game && s.foreground.state()["game"] == json!(true) {
        return Ok(Json(json!({ "state": "game" })));
    }
    let (d, id, mode) = (s.display.clone(), body.device_id.clone(), body.mode);
    let done = blocking(move || d.resize(&id, mode)).await?.ok_or_else(refused)?;
    Ok(Json(match done {
        Resize::Changed(mode) => {
            // Les invités regardent cet écran : son partage suit.
            share_api::refresh_host_display(&s, &body.device_id).await;
            json!({ "state": "changed", "applied": mode })
        }
        Resize::Rebuild => json!({ "state": "rebuild" }),
        Resize::TooSoon => return Err(ApiError::msg(StatusCode::TOO_MANY_REQUESTS, Msg::new("api.resizeTooSoon"))),
        Resize::Failed(mode, error) => json!({ "state": "failed", "applied": mode, "error": error }),
    }))
}

/// Temps laissé à l'appareil en session pour rendre la main (signal de vie
/// toutes les 5 s, puis sa déconnexion), avant de reprendre l'écran de force.
const TAKEOVER_WAIT: Duration = Duration::from_secs(7);

#[derive(Deserialize, Default)]
struct HeartbeatBody {
    /// L'appareil a-t-il montré une image de cette session ? Absent : l'app
    /// ne le dit pas (avant 0.90, client web, ou app cachée).
    #[serde(default)]
    picture: Option<bool>,
    /// Latence médiane des dernières secondes, en millisecondes.
    #[serde(default)]
    latency_ms: Option<f64>,
    #[serde(default)]
    profile: Option<String>,
    /// Identifiant de l'appareil (celui de `device` dans `prepare`), à partir
    /// de 0.2.5 : la console distingue ainsi deux appareils sur le même compte.
    #[serde(default)]
    device_id: Option<String>,
    /// Politique du profil choisi en ce moment (voir `PrepareBody`).
    #[serde(default)]
    mode_policy: Option<PolicyChoice>,
    /// Sessions inactives (docs/sessions-inactives.md) ; absent : l'app ne
    /// sait pas prévenir, sa session n'est jamais fermée.
    #[serde(default, deserialize_with = "crate::idle::lenient")]
    idle: Option<crate::idle::Report>,
}

#[derive(Deserialize)]
pub struct OpenTitleBody {
    /// Identifiant de l'appareil (voir `HeartbeatBody`).
    #[serde(default)]
    device_id: Option<String>,
}

/// `POST /api/titles/{id}/open` : un titre choisi à l'accueil alors que la
/// session de cet appareil est déjà ouverte (docs/titres.md). La suite vient
/// avec le signe de vie ; un titre refusé ou inconnu : `unknown`, comme dans
/// `prepare`.
pub async fn open_title(
    State(s): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    via: Option<axum::Extension<crate::relay::Via>>,
    Json(body): Json<OpenTitleBody>,
) -> ApiResult<Json<Value>> {
    let user = stream_user(&s, &headers)?;
    let device = body.device_id.map_or_else(|| activity::identity(None, &user).0, |id| rights::device_key(&s, &user, &id));
    let Some(live) = s.activity.live().filter(|l| l.device_id == device && l.user == user && !l.end_requested) else {
        return Err(ApiError::msg(StatusCode::CONFLICT, Msg::new("titles.noSession")));
    };
    let begin = s.activity.launch_of(&device).map(|(l, _)| l);
    let title = crate::titles::api::wanted(&s, &headers, via.as_ref().map(|v| &v.0), &id).map(|(title, who)| Wanted::new(title, begin.as_ref(), who));
    Ok(Json(json!({ "title": start(&s, device, live.name, Some(title), None, None) })))
}

/// Signal de vie d'une app, avec sa latence. `end` : la console demande la
/// fin (depuis la console, ou parce qu'un autre appareil prend la main) ;
/// `active` : l'écran virtuel en place est bien celui de cet appareil ;
/// `mode` : mode courant de l'écran virtuel (il a pu changer : un jeu) et
/// `displays` : écrans actifs sur l'ordinateur (null : pas encore relus) ;
/// `mode_policy` : la politique appliquée si le mode change.
async fn stream_heartbeat(
    State(s): State<AppState>,
    headers: HeaderMap,
    via: Option<axum::Extension<crate::relay::Via>>,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let user = stream_user(&s, &headers)?;
    // Corps facultatif : les apps d'avant 0.2.1 n'en envoient pas.
    let mut said: HeartbeatBody = serde_json::from_slice(&body).unwrap_or_default();
    said.device_id = said.device_id.map(|id| rights::device_key(&s, &user, &id));
    let client = via.as_ref().map(|v| v.client.clone());
    let device = said.device_id.clone();
    let mut answer = heartbeat_for(&s, &user, said, via.map(|v| v.0));
    if let Some(client) = client {
        s.relay.dated(&client, crate::accounts::token_left(&s, &headers));
        // Admin l'autorise ou la coupe en cours de session : l'app le sait avant de demander.
        answer["direct"] = crate::direct::info(&s, false, Some(&client));
    }
    // Le prêt (code, demandes, prêt en cours), absent quand il n'y a rien à
    // dire, ou pour un appareil qui ne fait pas l'hôte du prêt.
    if let Some(lend) = lend_api::for_host(&s).filter(|_| rights::caller(&s, &headers).is_ok_and(|c| c.may.lend)) {
        answer["lend"] = lend;
    }
    // Un compte KyberNow : un jeton de Kyber neuf à chaque signe de vie (Kyber
    // le relit quand il se reconnecte, après l'échéance de celui de `prepare`).
    account_kyber_token(&s, &headers, &user, &mut answer);
    if answer["moved"].is_null() {
        if s.activity.live().is_some_and(|l| activity::Activity::is_live(&l, &user, device.as_deref())) {
            named_kyber_token(&s, &user, &mut answer);
        }
    } else if let Some(v) = answer.as_object_mut() {
        v.remove("kyber_token");
    }
    Ok(Json(answer))
}

/// Le signe de vie d'une session d'écran ([`crate::screen`]), pour son appareil à elle.
pub(crate) fn beat_stream(s: &AppState, user: &str, device: Option<String>, via: Option<crate::relay::Via>, body: &[u8]) -> Value {
    let said: HeartbeatBody = serde_json::from_slice(body).unwrap_or_default();
    heartbeat_for(s, user, HeartbeatBody { device_id: device, ..said }, via)
}

fn heartbeat_for(s: &AppState, user: &str, body: HeartbeatBody, via: Option<crate::relay::Via>) -> Value {
    let device = body.device_id.as_deref();
    // Par le relais : l'appareil en session reste autorisé à joindre Kyber.
    if let Some(via) = &via {
        let id = device.map(str::to_owned).unwrap_or_else(|| activity::identity(None, user).0);
        // La fin demandée, l'autorisation ne se renouvelle plus : une app qui
        // n'écoute pas ne reste pas (le reste : `cut::overdue`).
        if s.activity.live().is_some_and(|l| l.device_id == id && l.user == user && !l.end_requested) {
            s.relay.grant_device(via, &id, user);
        }
    }
    s.audio.heartbeat();
    s.foreground.touch();
    let end = s.activity.heartbeat(user, device, body.latency_ms, body.profile);
    // Sessions inactives : seulement pour la session en cours, et jamais par-dessus
    // une fin déjà demandée (Admin, un autre appareil prend la main).
    let who = s.activity.live().filter(|l| activity::Activity::is_live(l, user, device)).map(|l| format!("host:{}:{}", l.started_at, l.device_id));
    let idle = match &who {
        Some(who) if end => s.idle.ended(who),
        Some(who) => crate::idle::beat(s, who, body.idle, crate::idle::host_hold(s)),
        None => crate::idle::Say::Nothing,
    };
    if let crate::idle::Say::Ended { minutes } = idle
        && !end
    {
        s.activity.end_idle(user, device, minutes);
    }
    let end = end || idle.ended();
    let active = s.display.heartbeat(device, body.mode_policy);
    if let (Some(device), true) = (device, active) {
        s.display.picture(device, body.picture, std::time::Instant::now());
    }
    let observed = if active { s.display.observed() } else { None };
    // Sa session vient de passer à un autre appareil : il s'arrête, sans rien rendre.
    let moved = device.filter(|_| who.is_none()).and_then(|d| crate::passage::moved(s, d, user));
    if who.is_some() && body.picture == Some(true) {
        crate::near_api::host_sees(s, device);
    }
    let end = end || moved.is_some();
    let mut answer = json!({
        "active": active,
        "end": end,
        "mode": observed.as_ref().map(|o| o.mode).filter(|m| m.width > 0),
        "displays": observed.as_ref().map(|o| o.displays),
        "mode_policy": if active { s.display.policy() } else { None },
    });
    if let Some(moved) = moved {
        answer["moved"] = moved;
    }
    // Le partage de cet appareil (KyberNow Share), absent sans partage.
    if let Some(share) = share_api::for_host(s, device) {
        answer["share"] = share;
    }
    if let Some(idle) = idle.to_json() {
        answer["idle"] = idle;
    }
    // Le titre choisi à l'accueil : ce qu'il devient, absent sans titre.
    if let Some(title) = device.and_then(|d| s.launcher.title_for(d)) {
        answer["title"] = title;
    }
    // L'enregistrement (docs/enregistrement.md) : toujours là, pour le bouton.
    answer["recording"] = crate::recording::for_session(s);
    answer
}

/// App au premier plan sur l'ordinateur : plein écran, jeu (l'app du Mac
/// l'interroge chaque seconde pour le mode de la souris).
async fn stream_foreground(State(s): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    stream_user(&s, &headers)?;
    Ok(Json(s.foreground.state()))
}

#[derive(Deserialize)]
struct PreviewQuery {
    width: Option<u32>,
}

/// Aperçu de l'écran principal en JPEG (fond de l'accueil des apps), daté
/// par `X-Captured-At`. 503 si l'écran ne peut pas être capturé.
async fn stream_preview(
    State(s): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<PreviewQuery>,
) -> ApiResult<Response> {
    stream_user(&s, &headers)?;
    let width = q.width.unwrap_or(preview::DEFAULT_WIDTH).clamp(preview::MIN_WIDTH, preview::MAX_WIDTH);
    // Pendant une session (la nôtre ou un autre client de Kyber), aucune capture.
    let (d, a) = (s.display.clone(), s.audio.clone());
    let streaming = s.foreground.active()
        || blocking(move || {
            Ok(gpu::encoding()
                || !d.status()["session"].is_null()
                || !a.status()["session"].is_null())
        })
        .await?;
    let shot = s.preview.get(width, streaming).await.map_err(|e| ApiError(StatusCode::SERVICE_UNAVAILABLE, e))?;
    let captured_at = time::OffsetDateTime::from(shot.captured_at)
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default();
    Ok((
        [
            (header::CONTENT_TYPE, "image/jpeg".to_string()),
            (header::CACHE_CONTROL, "no-store".to_string()),
            (header::HeaderName::from_static("x-captured-at"), captured_at),
        ],
        shot.jpeg,
    )
        .into_response())
}

#[derive(Deserialize, Default)]
struct EndBody {
    /// Latence médiane de toute la session, en millisecondes.
    #[serde(default)]
    latency_ms: Option<f64>,
    /// Identifiant de l'appareil (voir `HeartbeatBody`).
    #[serde(default)]
    device_id: Option<String>,
}

async fn stream_end(State(s): State<AppState>, headers: HeaderMap, body: Bytes) -> ApiResult<Json<Value>> {
    let user = stream_user(&s, &headers)?;
    let body: EndBody = serde_json::from_slice(&body).unwrap_or_default();
    let device = body.device_id.map(|id| rights::device_key(&s, &user, &id));
    end_stream(&s, &user, device, body.latency_ms).await.map(Json)
}

/// Finit la session de cet appareil : son partage, son écran, son son.
pub(crate) async fn end_stream(s: &AppState, user: &str, device_id: Option<String>, latency_ms: Option<f64>) -> ApiResult<Value> {
    // Tant que l'écran et le son ne sont pas rendus, personne ne prépare les siens.
    let _ending = Preparing::new(&s.ending);
    let owned = s.activity.end(user, device_id.as_deref(), latency_ms);
    // Un appareil qui a été remplacé par un autre se déconnecte à son tour :
    // il ne doit pas emporter l'écran et le son de celui qui a pris la main.
    if !owned {
        if let Some(live) = s.activity.live() {
            let display_is_mine = device_id.as_deref().is_some_and(|d| s.display.owned_by(d));
            if !display_is_mine {
                tracing::info!("fin de session d'un appareil remplacé : l'écran reste à {}", live.name);
                return Ok(json!({ "ok": true, "display_restored": true, "audio_restored": true, "kept_for": live.name }));
            }
        }
    }
    s.foreground.stop();
    let (ended_id, _) = activity::identity(None, user);
    let ended_id = device_id.unwrap_or(ended_id);
    // Par le relais, il ne joint plus Kyber.
    s.relay.revoke_device(&ended_id);
    // Fermer la session de l'hôte arrête son partage : ses invités sont
    // coupés avant que son écran virtuel ne disparaisse.
    if s.share.hosted_by(&ended_id) {
        share_api::close_share(s).await;
    }
    let (d, a, l) = (s.display.clone(), s.audio.clone(), s.launcher.clone());
    let report = blocking(move || {
        // L'app ouverte pour cet appareil, fermée si l'appareil le demande,
        // avant que ses fenêtres ne migrent vers les écrans d'origine.
        l.session_ended(&ended_id);
        // Les écrans d'abord : la sortie audio d'origine revient avec eux.
        d.stop("l'appareil s'est déconnecté");
        a.stop("l'appareil s'est déconnecté");
        // Ce que l'app affiche à l'utilisateur en fin de session.
        let display = d.status();
        let audio = a.status();
        Ok(json!({
            "ok": true,
            "display_restored": display["session"].is_null(),
            "audio_restored": audio["session"].is_null(),
            "error": display["last_error"].as_str().or(audio["last_error"].as_str()),
        }))
    })
    .await?;
    Ok(report)
}

async fn devices(State(s): State<AppState>) -> Json<Value> {
    Json(json!({ "devices": device_list(&s) }))
}

/// Les appareils connus. `own_account` d'après le registre des droits : la
/// liste suit l'identifiant que chacun annonce, un autre a pu le reprendre.
fn device_list(s: &AppState) -> Vec<activity::Device> {
    let mut list = s.activity.devices();
    for d in list.iter_mut().filter(|d| !d.own_account) {
        d.own_account = !s.rights.accounts_of(&d.id).is_empty();
    }
    list
}

#[derive(Deserialize)]
struct LaunchBody {
    /// Le réglage, ou `null` pour ne plus rien ouvrir.
    #[serde(default)]
    launch: Option<Launch>,
}

/// Règle l'app ouverte au début des sessions d'un appareil.
async fn set_launch(State(s): State<AppState>, Path(id): Path<String>, Json(body): Json<LaunchBody>) -> ApiResult<Json<Value>> {
    let launch = match body.launch {
        Some(l) => {
            let launcher = s.launcher.clone();
            Some(blocking(move || launcher.validate(l)).await?)
        }
        None => None,
    };
    let devices = s
        .activity
        .set_launch(&id, launch.clone())
        .ok_or_else(|| ApiError::msg(StatusCode::NOT_FOUND, Msg::new("api.unknownDevice")))?;
    let name = devices.iter().find(|d| d.id == id).map(|d| d.name.clone()).unwrap_or_default();
    match &launch {
        Some(l) => s.activity.event("info", Msg::new("events.launchSet").with("name", name).with("app", l.name.as_str())),
        None => s.activity.event("info", Msg::new("events.launchCleared").with("name", name)),
    }
    Ok(Json(json!({ "devices": devices })))
}

/// Le catalogue des apps de l'ordinateur (menu Démarrer de l'utilisateur,
/// lanceurs détectés, dossiers de l'explorateur), lu la première fois.
async fn apps(State(s): State<AppState>) -> ApiResult<Json<Value>> {
    let launcher = s.launcher.clone();
    let catalogue = blocking(move || {
        let c = launcher.catalogue();
        Ok(if c.refreshed_at == 0 { launcher.refresh() } else { c })
    })
    .await?;
    Ok(Json(serde_json::to_value(catalogue).map_err(anyhow::Error::from)?))
}

/// Relit le catalogue (l'agent tourne dans la session de l'utilisateur).
async fn apps_refresh(State(s): State<AppState>) -> ApiResult<Json<Value>> {
    let launcher = s.launcher.clone();
    let catalogue = blocking(move || Ok(launcher.refresh())).await?;
    Ok(Json(serde_json::to_value(catalogue).map_err(anyhow::Error::from)?))
}

/// L'icône d'une app du catalogue (PNG).
pub(crate) async fn app_icon(State(s): State<AppState>, Path(name): Path<String>) -> Response {
    let Some(path) = s.launcher.icon_path(&name) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match tokio::fs::read(path).await {
        Ok(bytes) => (
            [(header::CONTENT_TYPE, "image/png".to_string()), (header::CACHE_CONTROL, "private, max-age=3600".to_string())],
            bytes,
        )
            .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

#[derive(Deserialize)]
struct BrowseQuery {
    path: Option<String>,
}

/// Explorateur « Autre… » : les dossiers autorisés, ou le contenu de l'un d'eux.
async fn apps_browse(State(s): State<AppState>, Query(q): Query<BrowseQuery>) -> ApiResult<Json<Value>> {
    let launcher = s.launcher.clone();
    Ok(Json(blocking(move || launcher.browse(q.path.as_deref())).await?))
}

/// Oublie un appareil. Appairé par code, il perd aussi son accès : son compte
/// propre est supprimé (et sa session, s'il en a une, prend fin).
async fn forget_device(State(s): State<AppState>, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    let revoked = revoke_device(&s, &id).await?;
    Ok(Json(json!({
        "devices": device_list(&s),
        "revoked": revoked,
        "restart_pending": s.restart_pending.load(Ordering::Relaxed),
        "pending_access": s.pending_access.snapshot(),
    })))
}

/// Retire un appareil de la liste ; son compte propre (appairage par code,
/// invitation) est supprimé et sa session, s'il en a une, se termine. Rend
/// vrai si un compte a été supprimé.
pub(crate) async fn revoke_device(s: &AppState, id: &str) -> ApiResult<bool> {
    // Les comptes créés pour lui, d'après le registre : la liste des appareils
    // se fie à l'identifiant que chacun annonce, elle peut avoir changé de compte.
    let mut accounts = s.rights.accounts_of(id);
    let device = s.activity.devices().into_iter().find(|d| d.id == id);
    if device.is_none() && accounts.is_empty() {
        return Err(ApiError::msg(StatusCode::NOT_FOUND, Msg::new("api.unknownDevice")));
    }
    // Sa place dans une invitation se libère.
    s.invites.remove_device(id);
    if let Some(d) = device.as_ref().filter(|d| d.own_account && !accounts.contains(&d.user)) {
        accounts.push(d.user.clone());
    }
    let known: Vec<String> = s.kyber.users()?.into_iter().map(|u| u.username).collect();
    let mut revoked = false;
    for account in accounts.into_iter().filter(|a| known.contains(a)) {
        let name = device.as_ref().map_or_else(|| account.clone(), |d| d.name.clone());
        rights::drop_account(s, &account, &name).await?;
        s.activity.event("info", Msg::new("events.accessRevoked").with("name", name.as_str()).with("account", account.as_str()));
        apply_accounts(s, &account, &name, false).await;
        revoked = true;
    }
    // En dernier : un accès qui n'a pas pu être supprimé reste dans la liste.
    s.activity.forget(id);
    Ok(revoked)
}

/// Le compte Kyber propre à un appareil (appairage, invitation).
pub(crate) struct DeviceAccount {
    pub username: String,
    pub password: String,
}

/// Crée le compte propre à cet appareil, que la console et Kyber acceptent
/// tous les deux, avec son rôle ; l'ancien compte propre du même appareil ne
/// sert plus, son rôle non plus.
pub(crate) async fn create_device_account(s: &AppState, device: &DeviceInfo, role: Role, by: &str) -> ApiResult<DeviceAccount> {
    let taken: Vec<String> = s.kyber.users()?.into_iter().map(|u| u.username).collect();
    let username = pairing::account_name(&device.name, &taken);
    let password = pairing::secret();
    s.kyber.upsert_user(&username, &password)?;
    if let Err(e) = s.rights.put(s, &username, role, &device.name, Some(&device.id), by) {
        let _ = s.kyber.delete_user(&username);
        return Err(e.into());
    }
    paired_again(s, device, &username).await;
    apply_accounts(s, &username, &device.name, true).await;
    Ok(DeviceAccount { username, password })
}

/// L'appareil apparaît dans la liste avec son nouveau compte ; ceux d'avant ne servent plus.
async fn paired_again(s: &AppState, device: &DeviceInfo, account: &str) {
    let mut old = s.rights.accounts_of(&device.id);
    old.extend(s.activity.paired(device, account));
    old.sort();
    old.dedup();
    for old in old.into_iter().filter(|a| a != account) {
        // Kyber l'oublie au redémarrage qui lui apprend le nouveau ; d'ici là, il le refuse.
        if let Err(e) = rights::drop_account(s, &old, &device.name).await {
            tracing::warn!("suppression de l'ancien compte {old} : {e:#}");
        }
    }
}

/// Intervalle de la surveillance des comptes en attente.
const ACCESS_CHECK: Duration = Duration::from_secs(5);
/// Dans `prepare`, temps laissé à Kyber pour se libérer (l'encodage d'une
/// session qui vient de finir compte encore 15 s) avant d'y renoncer.
const ACCESS_FREE_WAIT: Duration = Duration::from_secs(20);
/// Puis temps laissé à Kyber redémarré pour rouvrir son port.
const KYBER_UP_WAIT: Duration = Duration::from_secs(12);

/// Kyber sert-il quelqu'un d'autre que l'appareil `except` ? Le redémarrer
/// couperait cette connexion (les invités d'un partage comptent).
pub(crate) async fn kyber_busy(s: &AppState, except: Option<&str>) -> bool {
    if s.activity.live().is_some_and(|l| Some(l.device_id.as_str()) != except) {
        return true;
    }
    // Un prêt en cours : l'ami joue.
    if s.lend.loan().is_some() {
        return true;
    }
    if s.share.guest_count() > 0 {
        return true;
    }
    // Une autre préparation en cours : son appareil va se connecter.
    if s.preparing.load(Ordering::SeqCst) > usize::from(except.is_some()) {
        return true;
    }
    // Kyber lui-même : Admin qui vient de redémarrer ne sait plus rien de la session en cours.
    let silent = match rights::who_is_there(s).await {
        rights::There::Sessions(list) => {
            let own = |user: &str| except.is_some_and(|id| s.rights.device_of(user).as_deref() == Some(id) || s.activity.live().is_some_and(|l| l.device_id == id && l.user == user));
            if list.iter().any(|x| x.active && !own(&x.user)) {
                return true;
            }
            false
        }
        rights::There::Nobody => false,
        rights::There::Unknown => true,
    };
    if s.pending_access.silent(silent) {
        return true;
    }
    let (d, a, except) = (s.display.clone(), s.audio.clone(), except.map(str::to_owned));
    blocking(move || {
        let display = !d.status()["session"].is_null() && !except.as_deref().is_some_and(|e| d.owned_by(e));
        // Le son n'a pas de propriétaire : pour `except`, ce peut être le sien
        // (tentative précédente) ; une autre connexion se voit à l'encodage.
        let audio = except.is_none() && !a.status()["session"].is_null();
        Ok(gpu::encoding() || display || audio)
    })
    .await
    .unwrap_or(true)
}

/// Redémarre Kyber pour qu'il lise les comptes en attente, s'il ne sert
/// personne d'autre que `except`. Vrai si Kyber connaît alors tous les
/// comptes qui attendaient. `context` complète l'événement du fil
/// (« , maintenant que personne n'est connecté »).
pub(crate) async fn apply_pending_access(s: &AppState, except: Option<&str>, context: Option<&str>) -> bool {
    let _one = s.kyber_restart.lock().await;
    if !s.pending_access.waiting() {
        return true;
    }
    let state = s.service.state().ok();
    if state == Some(service::ServiceState::Running) {
        // Lancé depuis (ordinateur redémarré) : il connaît déjà ces comptes.
        s.pending_access.seen_by(s.service.run_id().as_deref());
        if !s.pending_access.waiting() {
            return true;
        }
    }
    let taken = s.pending_access.snapshot();
    match state {
        Some(service::ServiceState::Running) => {}
        // Arrêté : il lira les comptes à son démarrage.
        Some(service::ServiceState::Stopped | service::ServiceState::NotInstalled) => {
            s.pending_access.read_again(&taken);
            return true;
        }
        // En train de démarrer ou de s'arrêter : on ne sait pas ce qu'il a lu.
        _ => return false,
    }
    if kyber_busy(s, except).await {
        return false;
    }
    let why = PendingAccess::reason(&taken);
    match service::restart(s.service.as_ref()).await {
        Ok(()) => {
            s.pending_access.read_again(&taken);
            s.restart_pending.store(false, Ordering::Relaxed);
            tracing::info!("Kyber redémarré pour {why}");
            let context = context.map_or(json!(""), |key| Msg::new(key).to_value());
            s.activity.event("info", Msg::new("events.restartedFor").with_msg("why", why).with("context", context));
            true
        }
        Err(e) => {
            tracing::warn!("redémarrage de Kyber pour {why} : {e:#}");
            false
        }
    }
}

/// Un compte d'appareil ajouté ou retiré ne compte pour Kyber qu'à son
/// redémarrage : tout de suite (en arrière-plan) si personne n'est connecté,
/// sinon dès que Kyber redevient libre (`supervise_access`), ou à la première
/// connexion de l'appareil (`stream_prepare`). Vrai si Kyber redémarre maintenant.
pub(crate) async fn apply_accounts(s: &AppState, account: &str, device: &str, grant: bool) -> bool {
    s.pending_access.add(account, device, grant, s.service.run_id());
    let running = s.service.state().ok() == Some(service::ServiceState::Running);
    if running && kyber_busy(s, None).await {
        let why = PendingAccess::reason(&s.pending_access.snapshot());
        s.activity.event("info", Msg::new("events.restartWaiting").with_msg("why", why));
        return false;
    }
    let s = s.clone();
    tokio::spawn(async move { apply_pending_access(&s, None, None).await });
    running
}

/// Surveillance des comptes en attente : Kyber redémarre dès qu'il ne sert
/// plus personne (fin de session, plus de signal de vie ni d'encodage).
pub fn supervise_access(s: AppState) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(ACCESS_CHECK);
        loop {
            tick.tick().await;
            crate::cut::overdue(&s).await;
            crate::cut::repeat(&s).await;
            if s.pending_access.waiting() {
                rights::hold_cuts(&s).await;
                apply_pending_access(&s, None, Some("events.contextNobody")).await;
            }
        }
    });
}

/// Compte une préparation de session en cours, le temps de sa vie.
struct Preparing<'a>(&'a AtomicUsize);

impl<'a> Preparing<'a> {
    fn new(count: &'a AtomicUsize) -> Self {
        count.fetch_add(1, Ordering::SeqCst);
        Preparing(count)
    }
}

impl Drop for Preparing<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Le compte de cet appareil attend que Kyber le lise (accepté pendant la
/// session d'un autre) : Kyber redémarre avant de répondre, si personne
/// d'autre ne s'en sert. Sinon, un message clair plutôt qu'un refus de Kyber.
async fn grant_pending_access(s: &AppState, user: &str, device_id: &str, port: u16) -> ApiResult<()> {
    let busy = |name: Option<String>| {
        let who = name.map_or_else(|| Msg::new("api.currentConnection"), |n| Msg::new("api.sessionOf").with("name", n));
        ApiError::msg(StatusCode::CONFLICT, Msg::new("api.accessPending").with_msg("who", who))
    };
    // L'appareil en session (pas celui-ci), ou les invités d'un partage.
    let other_live = || {
        s.activity
            .live()
            .filter(|l| l.device_id != device_id)
            .map(|l| l.name)
            .or_else(|| share_api::guest_names(s))
    };
    // Ne jamais couper la session d'un autre appareil (ni la lui prendre :
    // Kyber refuserait de toute façon ce compte tant qu'il n'a pas redémarré).
    if let Some(name) = other_live() {
        return Err(busy(Some(name)));
    }
    let deadline = tokio::time::Instant::now() + ACCESS_FREE_WAIT;
    while s.pending_access.waits_for(user) {
        if apply_pending_access(s, Some(device_id), Some("events.contextConnecting")).await {
            break;
        }
        if let Some(name) = other_live() {
            return Err(busy(Some(name)));
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(busy(None));
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    if s.service.state().ok() != Some(service::ServiceState::Running) {
        return Ok(());
    }
    // Kyber redémarré : son port rouvre en quelques secondes.
    let deadline = tokio::time::Instant::now() + KYBER_UP_WAIT;
    while tokio::time::Instant::now() < deadline {
        let up = tokio::time::timeout(Duration::from_millis(500), tokio::net::TcpStream::connect(("127.0.0.1", port)))
            .await
            .is_ok_and(|r| r.is_ok());
        if up {
            break;
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    Ok(())
}

/// Supprime les comptes créés pour des demandes acceptées dont l'appareil
/// n'est jamais venu chercher l'accès.
fn delete_orphans(s: &AppState) {
    for user in s.pairing.take_orphans() {
        s.pending_access.forget(&user);
        match s.kyber.delete_user(&user) {
            Ok(()) => {
                s.rights.forget(&user);
                tracing::info!("accès jamais livré, compte {user} supprimé");
            }
            Err(e) => tracing::warn!("suppression du compte {user} : {e:#}"),
        }
    }
}

#[derive(Deserialize)]
struct PairBody {
    code: String,
    device: DeviceInfo,
}

#[derive(Deserialize)]
struct StartBody {
    device: DeviceInfo,
}

#[derive(Deserialize)]
struct FinishBody {
    nonce: String,
}

fn pair_refusal(e: RequestError, peer: SocketAddr) -> ApiError {
    match e {
        RequestError::Invalid(key) => ApiError::msg(StatusCode::BAD_REQUEST, Msg::new(key)),
        RequestError::Gone => request_gone(),
        RequestError::OldApp => {
            tracing::info!("demande d'ajout par code refusée depuis {} : app d'avant la 0.90", peer.ip());
            ApiError::msg(StatusCode::UPGRADE_REQUIRED, Msg::new("pairing.oldApp"))
        }
        RequestError::TooMany => {
            tracing::warn!("demandes d'appairage refusées depuis {} : trop de demandes", peer.ip());
            ApiError::msg(StatusCode::TOO_MANY_REQUESTS, Msg::new("api.pairTooMany"))
        }
    }
}

/// Un appareil sans compte demande l'accès : la Station s'engage sur sa valeur.
async fn pair_start(State(s): State<AppState>, ConnectInfo(peer): ConnectInfo<SocketAddr>, Json(body): Json<StartBody>) -> ApiResult<Json<Value>> {
    delete_orphans(&s);
    let begun = s.pairing.start(body.device, peer.ip().to_canonical()).map_err(|e| pair_refusal(e, peer))?;
    Ok(Json(json!(begun)))
}

/// Sa valeur contre celle de la Station : la demande et son code sont montrés.
async fn pair_finish(
    State(s): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Path(id): Path<String>,
    Json(body): Json<FinishBody>,
) -> ApiResult<Json<Value>> {
    let fingerprint = s.tls_fingerprint.as_deref().ok_or_else(request_gone)?;
    let nonce = s.pairing.finish(&id, &body.nonce, fingerprint).map_err(|e| pair_refusal(e, peer))?;
    if let Some(d) = s.pairing.device(&id) {
        tracing::info!("demande d'ajout de « {} » depuis {}", d.name, peer.ip());
    }
    Ok(Json(json!({ "nonce": nonce, "expires_in": pairing::REQUEST_TTL.as_secs() })))
}

/// La demande d'une app d'avant la 0.90, avec le code qu'elle a tiré
/// ([`pairing::OLD_APPS_BY_CODE`]).
async fn pair_request(
    State(s): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Json(body): Json<PairBody>,
) -> ApiResult<Json<Value>> {
    delete_orphans(&s);
    let name = body.device.name.clone();
    match s.pairing.request(body.code.trim(), body.device, peer.ip().to_canonical()) {
        Ok(id) => {
            tracing::info!("demande d'appairage de « {} » depuis {}", name.trim(), peer.ip());
            Ok(Json(json!({ "id": id, "expires_in": pairing::REQUEST_TTL.as_secs() })))
        }
        Err(e) => Err(pair_refusal(e, peer)),
    }
}

/// État d'une demande, interrogé par l'appareil. Une demande inconnue (ou dont
/// l'accès a déjà été livré) est « expirée ».
async fn pair_status(State(s): State<AppState>, Path(id): Path<String>) -> Response {
    delete_orphans(&s);
    let body = match s.pairing.status(&id) {
        pairing::Status::Pending => json!({ "status": "pending" }),
        pairing::Status::Refused => json!({ "status": "refused" }),
        pairing::Status::Expired => json!({ "status": "expired" }),
        pairing::Status::Accepted { username, password } => {
            tracing::info!("accès du compte {username} livré à l'appareil");
            json!({ "status": "accepted", "username": username, "password": password })
        }
    };
    ([(header::CACHE_CONTROL, "no-store")], Json(body)).into_response()
}

fn request_gone() -> ApiError {
    ApiError::msg(StatusCode::GONE, Msg::new("api.requestGone"))
}

/// La console accepte : l'appareil reçoit un compte Kyber propre à lui, que
/// la console et Kyber acceptent tous les deux, révocable dans Appareils.
async fn pair_accept(State(s): State<AppState>, Path(id): Path<String>, body: Bytes) -> ApiResult<Json<Value>> {
    // Corps facultatif : `{"trust": true}` pour en faire un appareil de confiance tout de suite.
    let trust = if body.iter().all(u8::is_ascii_whitespace) {
        None
    } else {
        let body: AcceptBody = serde_json::from_slice(&body)
            .map_err(|e| ApiError::msg(StatusCode::BAD_REQUEST, Msg::new("api.unreadableBody").with("error", e.to_string())))?;
        body.trust
    };
    accept_pairing(&s, &id, PairedFrom::Admin, trust).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AcceptBody {
    #[serde(default)]
    trust: Option<bool>,
}

async fn accept_pairing(s: &AppState, id: &str, from: PairedFrom, trust: Option<bool>) -> ApiResult<Json<Value>> {
    let device = s.pairing.device(id).ok_or_else(request_gone)?;
    let taken: Vec<String> = s.kyber.users()?.into_iter().map(|u| u.username).collect();
    let username = pairing::account_name(&device.name, &taken);
    let password = pairing::secret();
    s.kyber.upsert_user(&username, &password)?;
    let undo = || {
        s.rights.forget(&username);
        let _ = s.kyber.delete_user(&username);
    };
    let first = s.rights.role_for_new(from);
    let role = match trust {
        Some(true) => Role::Trusted,
        Some(false) => Role::Added,
        None => first,
    };
    if let Err(e) = s.rights.put(s, &username, role, &device.name, Some(&device.id), "pairing") {
        undo();
        return Err(e.into());
    }
    if !s.pairing.accept(id, username.clone(), password) {
        undo();
        return Err(request_gone());
    }
    // Appairé de nouveau : l'accès précédent ne sert plus. Venu d'abord par une
    // invitation, il n'en dépend plus.
    paired_again(s, &device, &username).await;
    s.invites.remove_device(&device.id);
    if role == Role::Trusted {
        s.activity.event("info", Msg::new("events.trustGiven").with("name", device.name.as_str()));
    }
    tracing::info!("appairage de « {} » accepté : compte {username}", device.name);
    let restarted = apply_accounts(s, &username, &device.name, true).await;
    Ok(Json(json!({
        "ok": true,
        "username": username,
        "role": role,
        "restarted": restarted,
        "restart_pending": s.restart_pending.load(Ordering::Relaxed),
        "pending_access": s.pending_access.snapshot(),
        "pair_requests": s.pairing.pending(),
        "devices": device_list(s),
    })))
}

/// `GET /api/rights` : chaque appareil, son rôle, et combien attendent une décision.
async fn get_rights(State(s): State<AppState>) -> Json<Value> {
    Json(rights::view(&s))
}

#[derive(Deserialize)]
pub(crate) struct RoleBody {
    pub(crate) role: Role,
}

#[derive(Deserialize)]
struct RightBody {
    role: Role,
    /// La clé (`key` de la vue) dont Admin a montré le code, pour donner le
    /// droit à l'appareil d'un compte KyberNow.
    #[serde(default)]
    key: Option<String>,
}

/// `PUT /api/rights/{id}` `{"role": "trusted"|"added", "key"}` : effet immédiat.
async fn put_right(State(s): State<AppState>, Path(id): Path<String>, Json(body): Json<RightBody>) -> Result<Json<Value>, Refusal> {
    rights::set_role(&s, &id, body.role, None, body.key.as_deref())?;
    Ok(Json(rights::view(&s)))
}

#[derive(Deserialize)]
struct ReviewBody {
    /// Ceux qui restent de confiance ; les autres se connectent, rien de plus.
    trusted: Vec<String>,
}

/// `POST /api/rights/review` : réponse à l'avis d'après la mise à jour.
async fn review_rights(State(s): State<AppState>, Json(body): Json<ReviewBody>) -> Result<Json<Value>, Refusal> {
    rights::answer_review(&s, &body.trusted)?;
    Ok(Json(rights::view(&s)))
}

async fn pair_refuse(State(s): State<AppState>, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    let name = s.pairing.refuse(&id).ok_or_else(request_gone)?;
    s.activity.event("info", Msg::new("events.pairRefused").with("name", name));
    Ok(Json(json!({ "ok": true, "pair_requests": s.pairing.pending() })))
}

#[derive(Deserialize)]
struct EventsQuery {
    limit: Option<usize>,
}

/// Le fil, du plus récent au plus ancien, chaque phrase écrite dans la langue
/// de la requête (`text`), avec sa clé et ses paramètres (`key`, `params`).
async fn events(State(s): State<AppState>, Query(q): Query<EventsQuery>) -> Json<Value> {
    Json(json!({ "events": s.activity.events(q.limit.unwrap_or(50).min(300), i18n::current()) }))
}

/// Met fin à la session en cours. Une app KyberNow l'apprend à son signal de
/// vie suivant et se déconnecte proprement ; un autre client (navigateur,
/// ligne de commande) est coupé en redémarrant Kyber.
async fn end_session(State(s): State<AppState>) -> ApiResult<Json<Value>> {
    // Un prêt en cours : Admin reprend l'ordinateur tout de suite.
    if let Some(loan) = s.lend.loan() {
        lend_api::finish(&s, &loan.id, crate::lend::Reason::TakenBack).await;
        return Ok(Json(json!({ "ok": true, "method": "lend" })));
    }
    if s.activity.request_end() {
        // Le partage de l'hôte s'arrête avec sa session (`share_api::supervise`).
        return Ok(Json(json!({ "ok": true, "method": "app" })));
    }
    // Un partage sans session (lancé depuis le PC) : ses invités sont
    // prévenus (« arrêté ») et coupés de Kyber, jamais par un redémarrage.
    let shared = share_api::close_share(&s).await.is_some();
    let (d, a) = (s.display.clone(), s.audio.clone());
    let active = blocking(move || Ok(!d.status()["session"].is_null() || !a.status()["session"].is_null())).await?;
    if !active {
        return Ok(Json(json!({ "ok": true, "method": if shared { "share" } else { "none" } })));
    }
    let (d, a) = (s.display.clone(), s.audio.clone());
    blocking(move || {
        d.stop("session terminée depuis la console");
        a.stop("session terminée depuis la console");
        Ok(())
    })
    .await?;
    let taken = s.pending_access.snapshot();
    service::restart(s.service.as_ref()).await?;
    s.pending_access.applied(&taken);
    s.activity.event("info", Msg::new("events.connectionsCut"));
    Ok(Json(json!({ "ok": true, "method": "restart" })))
}

/// Aperçu de l'écran pour la vue d'ensemble de la console.
async fn admin_preview(State(s): State<AppState>, Query(q): Query<PreviewQuery>) -> ApiResult<Response> {
    let width = q.width.unwrap_or(preview::DEFAULT_WIDTH).clamp(preview::MIN_WIDTH, preview::MAX_WIDTH);
    let (d, a) = (s.display.clone(), s.audio.clone());
    let streaming = s.foreground.active()
        || blocking(move || {
            Ok(gpu::encoding()
                || !d.status()["session"].is_null()
                || !a.status()["session"].is_null())
        })
        .await?;
    let shot = s.preview.get(width, streaming).await.map_err(|e| ApiError(StatusCode::SERVICE_UNAVAILABLE, e))?;
    let captured_at = time::OffsetDateTime::from(shot.captured_at)
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default();
    Ok((
        [
            (header::CONTENT_TYPE, "image/jpeg".to_string()),
            (header::CACHE_CONTROL, "no-store".to_string()),
            (header::HeaderName::from_static("x-captured-at"), captured_at),
        ],
        shot.jpeg,
    )
        .into_response())
}

#[cfg(all(test, not(windows)))]
mod tests {

    #[test]
    fn kyber_passwords_are_capped_once_too_many_fail() {
        let limit = BasicFailures(std::sync::Mutex::new(std::collections::VecDeque::new()));
        let t0 = std::time::Instant::now();
        for _ in 0..BasicFailures::MAX {
            assert!(!limit.locked(t0));
            limit.fail(t0);
        }
        assert!(limit.locked(t0));
        assert!(!limit.locked(t0 + BasicFailures::WINDOW));
    }
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::service::{ServiceControl, ServiceState};

    /// Faux service Kyber, en marche, qui compte ses arrêts (redémarrages).
    struct FakeKyber {
        running: Mutex<bool>,
        stops: Arc<AtomicUsize>,
    }

    impl ServiceControl for FakeKyber {
        fn state(&self) -> anyhow::Result<ServiceState> {
            Ok(if *self.running.lock().unwrap() { ServiceState::Running } else { ServiceState::Stopped })
        }
        fn start(&self) -> anyhow::Result<()> {
            *self.running.lock().unwrap() = true;
            Ok(())
        }
        fn stop(&self) -> anyhow::Result<()> {
            *self.running.lock().unwrap() = false;
            self.stops.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    struct Console {
        s: AppState,
        restarts: Arc<AtomicUsize>,
        dir: PathBuf,
    }

    impl Drop for Console {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn console() -> Console {
        let dir = std::env::temp_dir().join(format!("kn-access-{}-{}", std::process::id(), rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        let restarts = Arc::new(AtomicUsize::new(0));
        let service = FakeKyber { running: Mutex::new(true), stops: restarts.clone() };
        let s = AppState::for_tests(dir.clone(), Box::new(service));
        // Un Kyber qui ne sert personne : rien n'écoute sur son port.
        std::fs::write(dir.join("kyber_config.toml"), "").unwrap();
        s.kyber.set_jwt_secret("cle-de-test").unwrap();
        std::fs::write(s.kyber.tls_cert_path(), rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap().cert.pem()).unwrap();
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        s.kyber.apply(&std::collections::BTreeMap::from([("network.port".to_string(), Some(json!(closed)))])).unwrap();
        Console { s, restarts, dir }
    }

    fn device(id: &str, name: &str) -> DeviceInfo {
        DeviceInfo { id: id.into(), name: name.into(), kind: None, os: None, app: None }
    }

    fn restarted_event(s: &AppState) -> Option<String> {
        s.activity.events(20, i18n::Lang::Fr).into_iter().map(|e| e.text).find(|t| t.starts_with("Serveur redémarré pour"))
    }

    #[tokio::test]
    async fn accepted_during_a_session_is_applied_when_it_ends() {
        let c = console();
        c.s.activity.begin(Some(device("mac", "Mac")), "mac", None, None);
        assert!(!apply_accounts(&c.s, "apple-tv", "Apple TV", true).await);
        assert!(c.s.pending_access.waits_for("apple-tv"));
        // Tant que le Mac est en session, personne ne redémarre Kyber.
        assert!(!apply_pending_access(&c.s, None, None).await);
        assert_eq!(c.restarts.load(Ordering::SeqCst), 0);

        c.s.activity.end("mac", Some("mac"), None);
        assert!(apply_pending_access(&c.s, None, Some("events.contextNobody")).await);
        assert_eq!(c.restarts.load(Ordering::SeqCst), 1);
        assert!(c.s.pending_access.is_empty());
        assert_eq!(
            restarted_event(&c.s).as_deref(),
            Some("Serveur redémarré pour donner l'accès à Apple TV, maintenant que personne n'est connecté")
        );
        let english = c.s.activity.events(20, i18n::Lang::En).into_iter().map(|e| e.text).find(|t| t.starts_with("Server restarted"));
        assert_eq!(english.as_deref(), Some("Server restarted to give access to Apple TV, now that nobody is connected"));
        // Plus rien n'attend : pas de second redémarrage.
        assert!(apply_pending_access(&c.s, None, None).await);
        assert_eq!(c.restarts.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn accepted_when_free_restarts_right_away() {
        let c = console();
        assert!(apply_accounts(&c.s, "apple-tv", "Apple TV", true).await);
        for _ in 0..100 {
            if c.restarts.load(Ordering::SeqCst) == 1 && c.s.pending_access.is_empty() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("Kyber n'a pas redémarré");
    }

    #[tokio::test]
    async fn another_preparation_holds_the_restart() {
        let c = console();
        c.s.pending_access.add("apple-tv", "Apple TV", true, None);
        let other = Preparing::new(&c.s.preparing);
        assert!(!apply_pending_access(&c.s, None, None).await);
        drop(other);
        assert!(apply_pending_access(&c.s, None, None).await);
        assert_eq!(c.restarts.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn prepare_restarts_kyber_for_a_pending_account() {
        let c = console();
        let kyber = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = kyber.local_addr().unwrap().port();
        c.s.pending_access.add("apple-tv", "Apple TV", true, None);
        let _me = Preparing::new(&c.s.preparing);
        if let Err(e) = grant_pending_access(&c.s, "apple-tv", "tv-1", port).await {
            panic!("{}", e.1);
        }
        assert_eq!(c.restarts.load(Ordering::SeqCst), 1);
        assert!(!c.s.pending_access.waits_for("apple-tv"));
        assert_eq!(restarted_event(&c.s).as_deref(), Some("Serveur redémarré pour donner l'accès à Apple TV, qui se connecte"));
    }

    #[tokio::test]
    async fn prepare_never_cuts_another_session() {
        let c = console();
        c.s.activity.begin(Some(device("mac", "Mac")), "mac", None, None);
        c.s.pending_access.add("apple-tv", "Apple TV", true, None);
        let _me = Preparing::new(&c.s.preparing);
        let err = grant_pending_access(&c.s, "apple-tv", "tv-1", 1).await.unwrap_err();
        assert_eq!(err.0, StatusCode::CONFLICT);
        assert!(err.1.contains("la session de Mac"), "{}", err.1);
        assert_eq!(c.restarts.load(Ordering::SeqCst), 0);
        assert!(c.s.pending_access.waits_for("apple-tv"));
        // Ni la reprise de main : le Mac reste en session.
        assert_eq!(c.s.activity.live_device_id().as_deref(), Some("mac"));
    }

    /// En-têtes d'une app : Basic du compte Kyber `user`.
    fn basic(user: &str, password: &str) -> HeaderMap {
        const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let bytes = format!("{user}:{password}").into_bytes();
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
            for i in 0..4 {
                out.push(if i <= chunk.len() { ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
            }
        }
        let mut h = HeaderMap::new();
        h.insert(header::AUTHORIZATION, format!("Basic {out}").parse().unwrap());
        h
    }

    /// Console avec un compte Kyber `mac` (mot de passe `mot-de-passe-mac`).
    fn console_with_account() -> Console {
        let c = console();
        c.s.kyber.upsert_user("mac", "mot-de-passe-mac").unwrap();
        c.s.rights.put(&c.s, "mac", Role::Trusted, "Mac", None, "admin").unwrap();
        assert!(base64_decode(basic("mac", "mot-de-passe-mac")[header::AUTHORIZATION].to_str().unwrap().strip_prefix("Basic ").unwrap()).as_deref() == Some("mac:mot-de-passe-mac"));
        c
    }

    fn peer() -> ConnectInfo<SocketAddr> {
        ConnectInfo("192.168.1.20:50000".parse().unwrap())
    }

    fn texts(s: &AppState, lang: i18n::Lang) -> Vec<String> {
        s.activity.events(20, lang).into_iter().map(|e| e.text).collect()
    }

    async fn restart_from(s: &AppState, headers: HeaderMap, body: &str) -> Result<Response, Refusal> {
        stream_station_restart(State(s.clone()), peer(), headers, Bytes::from(body.to_string())).await
    }

    fn prepare_body(screens: Value) -> Json<PrepareBody> {
        let body = json!({ "width": 3840, "height": 2160, "refresh": 160, "screens": screens, "device": { "id": "mac-1", "name": "Mac" } });
        Json(serde_json::from_value(body).unwrap())
    }

    #[tokio::test]
    async fn prepare_refuses_a_bad_layout_without_touching_anything() {
        let c = console_with_account();
        let bad = [
            // Deux écrans qui se chevauchent.
            json!([{ "width": 3840, "height": 2160, "refresh": 160, "x": 0, "y": 0, "primary": true },
                   { "width": 5120, "height": 2880, "refresh": 60, "x": 1000, "y": 0 }]),
            // Pas d'écran principal.
            json!([{ "width": 3840, "height": 2160, "refresh": 160, "x": 0, "y": 0 }]),
            // Écran séparé des autres.
            json!([{ "width": 3840, "height": 2160, "refresh": 160, "x": 0, "y": 0, "primary": true },
                   { "width": 1920, "height": 1080, "refresh": 60, "x": 5000, "y": 0 }]),
            json!([]),
        ];
        for screens in bad {
            let err = stream_prepare(State(c.s.clone()), peer(), basic("mac", "mot-de-passe-mac"), None, prepare_body(screens.clone())).await.unwrap_err();
            assert_eq!(err.0, StatusCode::BAD_REQUEST, "{screens}");
            assert!(!err.1.is_empty());
        }
        // Rien n'a bougé : ni écran virtuel, ni son, ni session.
        assert!(c.s.display.status()["session"].is_null());
        assert!(c.s.audio.status()["session"].is_null());
        assert!(c.s.activity.live().is_none());
        // Erreur dans le format de l'API, dans la langue de la requête.
        let err = i18n::with_lang(i18n::Lang::En, || crate::display::validate_screens(&[]).unwrap_err());
        assert_eq!(ApiError::from(err).into_response().status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn prepare_screens_field_is_optional() {
        // Les apps qui ne gèrent pas le multi-écrans n'envoient pas `screens`.
        let body: PrepareBody = serde_json::from_value(json!({ "width": 1920, "height": 1080, "refresh": 60 })).unwrap();
        assert!(body.screens.is_none());
        let body: PrepareBody = serde_json::from_value(json!({ "width": 3840, "height": 2160, "refresh": 160,
            "screens": [{ "width": 3840, "height": 2160, "refresh": 160, "x": 0, "y": 0, "primary": true },
                        { "width": 3456, "height": 2234, "refresh": 60, "x": -3456, "y": 400 }] })).unwrap();
        let screens: Vec<Screen> = body.screens.unwrap().iter().map(|p| p.screen).collect();
        assert!(screens[0].primary && !screens[1].primary);
        assert_eq!((screens[1].x, screens[1].y), (-3456, 400));
        // Réponse : le principal porte `primary`, les autres non.
        assert_eq!(json!(screens[1]), json!({ "width": 3456, "height": 2234, "refresh": 60, "x": -3456, "y": 400 }));
        // HDR (docs/hdr.md) : absent, il vaut `false`.
        assert!(!body.hdr);
        let body: PrepareBody = serde_json::from_value(json!({ "width": 3840, "height": 2160, "refresh": 160, "hdr": true,
            "screens": [{ "width": 3840, "height": 2160, "refresh": 160, "x": 0, "y": 0, "primary": true, "hdr": true },
                        { "width": 3456, "height": 2234, "refresh": 60, "x": -3456, "y": 400 }] })).unwrap();
        assert!(body.hdr);
        assert_eq!(body.screens.unwrap().iter().map(|p| p.hdr).collect::<Vec<_>>(), vec![true, false]);
    }

    #[tokio::test]
    async fn station_check_needs_the_right_to_update() {
        let c = console_with_account();
        for headers in [basic("mac", "faux"), HeaderMap::new()] {
            let refused = stream_station_check(State(c.s.clone()), peer(), headers).await;
            assert_eq!(refused.err().map(|e| e.status), Some(StatusCode::UNAUTHORIZED));
        }
        c.s.rights.put(&c.s, "mac", Role::Added, "Mac", None, "admin").unwrap();
        let refused = stream_station_check(State(c.s.clone()), peer(), basic("mac", "mot-de-passe-mac")).await;
        assert_eq!(refused.err().map(|e| e.code), Some("not_trusted"));
    }

    async fn info_hdr(c: &Console) -> Value {
        let Json(info) = stream_info(State(c.s.clone()), basic("mac", "mot-de-passe-mac"), None).await.ok().unwrap();
        info["hdr"].clone()
    }

    #[tokio::test]
    async fn info_says_whether_the_station_offers_hdr() {
        let c = console_with_account();
        // Hors Windows (pilote simulé), sans carte connue : proposé.
        assert_eq!(info_hdr(&c).await, json!({ "available": true }));
        // Encodeur x264 : pas de HDR.
        c.s.kyber.apply(&BTreeMap::from([("video.encoder".to_string(), Some(json!("x264")))])).unwrap();
        assert_eq!(info_hdr(&c).await, json!({ "available": false, "reason": "encoder" }));
        // Réglé sur « Jamais » : la première raison du tableau.
        c.s.display.settings.lock().unwrap().hdr = HdrSetting::Never;
        assert_eq!(info_hdr(&c).await, json!({ "available": false, "reason": "off" }));
        // Sans écran virtuel, l'écran du PC (simulé : SDR) décide.
        c.s.kyber.apply(&BTreeMap::from([("video.encoder".to_string(), None)])).unwrap();
        c.s.display.settings.lock().unwrap().hdr = HdrSetting::Auto;
        c.s.display.settings.lock().unwrap().trigger = Trigger::Off;
        assert_eq!(info_hdr(&c).await, json!({ "available": false, "reason": "display" }));
    }

    #[tokio::test]
    async fn prepare_reads_the_device_screen_values() {
        let body: PrepareBody = serde_json::from_value(json!({ "width": 3840, "height": 2160, "refresh": 120, "hdr": true,
            "luminance": { "max": 1600, "full_frame": 1000, "min": 0.005, "sdr_white": 240 } })).unwrap();
        assert_eq!(wish(body.hdr, body.luminance), Some(ScreenLuminance { max: 1600.0, full_frame: 1000.0, min: 0.005, sdr_white: 240.0 }));
        // Absentes : les valeurs par défaut ; SDR : rien.
        assert_eq!(wish(true, None), Some(ScreenLuminance::default()));
        assert_eq!(wish(false, Some(ScreenLuminance::default())), None);
        let body: PrepareBody = serde_json::from_value(json!({ "width": 3840, "height": 2160, "refresh": 160,
            "screens": [{ "width": 3840, "height": 2160, "refresh": 160, "x": 0, "y": 0, "primary": true, "hdr": true, "luminance": { "max": 600 } },
                        { "width": 1920, "height": 1080, "refresh": 60, "x": 3840, "y": 0 }] })).unwrap();
        let wishes: Vec<HdrWish> = body.screens.unwrap().iter().map(|p| wish(p.hdr, p.luminance)).collect();
        assert_eq!(wishes, vec![Some(ScreenLuminance { max: 600.0, full_frame: 600.0, ..ScreenLuminance::default() }), None]);
        // `POST /api/stream/hdr` : `luminance` à côté de `hdr`, `null` permis.
        let body: HdrBody = serde_json::from_value(json!({ "device_id": "mac-1", "hdr": [true, true], "luminance": [null, { "sdr_white": 300 }] })).unwrap();
        assert_eq!(body.luminance, vec![None, Some(ScreenLuminance { sdr_white: 300.0, ..ScreenLuminance::default() })]);
    }

    /// La réponse de la vraie route, lue comme le fait une app.
    async fn stream_prepare(s: State<AppState>, peer: ConnectInfo<SocketAddr>, headers: HeaderMap, via: Option<axum::Extension<crate::relay::Via>>, body: Json<PrepareBody>) -> ApiResult<Json<Value>> {
        let answer = super::stream_prepare(s, peer, headers, via, body).await?;
        assert_eq!(answer.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(answer.into_body(), usize::MAX).await.unwrap();
        Ok(Json(serde_json::from_slice(&bytes).unwrap()))
    }

    fn hdr_body(device: &str, hdr: Vec<bool>) -> Json<HdrBody> {
        Json(HdrBody { device_id: device.into(), hdr, luminance: Vec::new() })
    }

    #[tokio::test]
    async fn prepare_and_switch_hdr() {
        let c = console_with_account();
        let body = json!({ "width": 3840, "height": 2160, "refresh": 120, "hdr": true, "device": { "id": "tv-1", "name": "Apple TV" } });
        let Json(answer) = stream_prepare(State(c.s.clone()), peer(), basic("mac", "mot-de-passe-mac"), None, Json(serde_json::from_value(body).unwrap())).await.ok().unwrap();
        assert_eq!(answer["hdr"], json!([true]));
        assert_eq!(c.s.display.status()["session"]["hdr"], json!([true]));
        // Un autre appareil ne touche pas au HDR de la session.
        let err = stream_hdr(State(c.s.clone()), basic("mac", "mot-de-passe-mac"), hdr_body("mac-1", vec![false])).await.unwrap_err();
        assert_eq!(err.0, StatusCode::CONFLICT);
        assert_eq!(err.1, "Seul l'appareil en session peut changer le HDR de cet ordinateur.");
        // L'appareil en session, lui, le coupe et le rallume.
        let Json(v) = stream_hdr(State(c.s.clone()), basic("mac", "mot-de-passe-mac"), hdr_body("tv-1", vec![false])).await.ok().unwrap();
        assert_eq!(v, json!({ "hdr": [false] }));
        // Réglé sur « Jamais » entre-temps : la demande reste en SDR.
        c.s.display.settings.lock().unwrap().hdr = HdrSetting::Never;
        let Json(v) = stream_hdr(State(c.s.clone()), basic("mac", "mot-de-passe-mac"), hdr_body("tv-1", vec![true])).await.ok().unwrap();
        assert_eq!(v, json!({ "hdr": [false] }));
        c.s.display.settings.lock().unwrap().hdr = HdrSetting::Auto;
        let Json(v) = stream_hdr(State(c.s.clone()), basic("mac", "mot-de-passe-mac"), hdr_body("tv-1", vec![true])).await.ok().unwrap();
        assert_eq!(v, json!({ "hdr": [true] }));
        c.s.display.stop("fin du test");
    }

    #[tokio::test]
    async fn prepare_without_virtual_display_keeps_the_pc_hdr() {
        let c = console_with_account();
        let body = json!({ "width": 3840, "height": 2160, "refresh": 120, "hdr": true, "virtual_display": false, "device": { "id": "tv-1", "name": "Apple TV" } });
        let Json(answer) = stream_prepare(State(c.s.clone()), peer(), basic("mac", "mot-de-passe-mac"), None, Json(serde_json::from_value(body).unwrap())).await.ok().unwrap();
        // L'écran simulé du PC est en SDR : rien n'est changé, la réponse le dit.
        assert_eq!(answer["virtual_display"], false);
        assert_eq!(answer["hdr"], json!([false]));
        let Json(v) = stream_hdr(State(c.s.clone()), basic("mac", "mot-de-passe-mac"), hdr_body("tv-1", vec![true])).await.ok().unwrap();
        assert_eq!(v, json!({ "hdr": [false] }));
    }

    /// Un compte KyberNow fait l'hôte du prêt avec le droit Administrer, pas
    /// avec Session seulement ; un compte Kyber appairé, comme avant.
    #[tokio::test]
    async fn the_lend_host_needs_the_admin_right_for_a_kybernow_account() {
        let c = console_with_account();
        let k = crate::accounts::attach_for_tests(&c.s);
        let session = crate::accounts::token_headers(&c.s, &k, "acc_lea", "dev_1", &[Right::Session]);
        assert!(crate::lend_api::host_get(State(c.s.clone()), session).await.is_err());
        let admin = crate::accounts::token_headers(&c.s, &k, "acc_lea", "dev_1", &[Right::Admin]);
        assert!(crate::lend_api::host_get(State(c.s.clone()), admin).await.is_ok());
        assert!(crate::lend_api::host_get(State(c.s.clone()), basic("mac", "mot-de-passe-mac")).await.is_ok());
    }

    /// Un compte KyberNow (docs/comptes.md) : le droit Session ouvre les
    /// routes `/api/stream/*` (et `prepare` donne un jeton de Kyber), le droit
    /// Administrer redémarre la Station avec un jeton qui ne sert qu'une fois.
    #[tokio::test]
    async fn un_compte_kybernow_selon_ses_droits() {
        let c = console_with_account();
        c.s.kyber.set_jwt_secret("cle-de-test").unwrap();
        let k = crate::accounts::attach_for_tests(&c.s);
        let session = crate::accounts::token_headers(&c.s, &k, "acc_lea", "dev_1", &[Right::Session]);
        assert!(stream_info(State(c.s.clone()), session.clone(), None).await.is_ok());
        let body = json!({ "width": 1920, "height": 1080, "refresh": 60, "virtual_display": false, "device": { "id": "ipad-1", "name": "iPad" } });
        let Json(answer) = stream_prepare(State(c.s.clone()), peer(), session.clone(), None, Json(serde_json::from_value(body).unwrap())).await.ok().unwrap();
        let user = answer["kyber_token"]["user"].as_str().unwrap();
        assert_eq!(user, crate::accounts::kyber_user("acc_lea"));
        assert_eq!(answer["kyber_token"]["token"].as_str().unwrap().split('.').count(), 3);
        // Le signe de vie en donne un neuf (Kyber le relit à sa reconnexion).
        let Json(beat) = stream_heartbeat(State(c.s.clone()), session.clone(), None, Bytes::from(r#"{"device_id":"ipad-1"}"#)).await.ok().unwrap();
        assert_eq!(beat["kyber_token"]["user"].as_str(), Some(user));
        let Json(beat) = stream_heartbeat(State(c.s.clone()), basic("mac", "mot-de-passe-mac"), None, Bytes::from(r#"{"device_id":"mac-1"}"#)).await.ok().unwrap();
        assert!(beat.get("kyber_token").is_none(), "pas pour un compte Kyber");
        // Avec un compte Kyber, pas de jeton de Kyber dans la réponse (rien ne change).
        c.s.activity.end(user, Some("ipad-1"), None);
        // Le droit Partage seul n'ouvre pas de session.
        let share = crate::accounts::token_headers(&c.s, &k, "acc_lea", "dev_2", &[Right::Share]);
        assert_eq!(stream_info(State(c.s.clone()), share, None).await.err().unwrap().0, StatusCode::FORBIDDEN);
        // Redémarrer : pas avec Session seulement.
        let err = restart_from(&c.s, session, "{}").await.unwrap_err();
        assert_eq!((err.status, err.code), (StatusCode::FORBIDDEN, "no_right"));
        // Avec Administrer : accepté, nommé dans le fil ; le même jeton ne resservira pas.
        let admin = crate::accounts::token_headers(&c.s, &k, "acc_lea", "dev_1", &[Right::Admin]);
        let res = restart_from(&c.s, admin.clone(), "{}").await.unwrap();
        assert_eq!(res.status(), StatusCode::ACCEPTED);
        assert!(texts(&c.s, i18n::Lang::Fr).iter().any(|t| t == "Léa Martin · iPad de Léa a redémarré la Station (compte KyberNow)"));
        let err = restart_from(&c.s, admin, "{}").await.unwrap_err();
        assert_eq!((err.status, err.code), (StatusCode::UNAUTHORIZED, "bad_token"));
        // Interrupteur coupé : refusé, les comptes Kyber passent toujours.
        c.s.update_settings(|st| st.account.accept = false).unwrap();
        let session = crate::accounts::token_headers(&c.s, &k, "acc_lea", "dev_1", &[Right::Session]);
        assert_eq!(stream_info(State(c.s.clone()), session, None).await.err().unwrap().0, StatusCode::FORBIDDEN);
        assert!(stream_info(State(c.s.clone()), basic("mac", "mot-de-passe-mac"), None).await.is_ok());
    }

    #[tokio::test]
    async fn info_tells_the_apps_about_the_station() {
        let c = console();
        let info = station_info(&c.s);
        assert_eq!(info["version"], crate::update::current());
        assert_eq!(info["restarting"], false);
        assert_eq!(info["update"], json!({ "available": false, "version": null, "installable": false, "requires_setup": false, "installing": false }));
    }

    #[tokio::test]
    async fn info_says_whether_the_station_offers_pyrowave() {
        let c = console_with_account();
        let pyrowave = |c: &Console| {
            let s = c.s.clone();
            async move {
                let Json(info) = stream_info(State(s), basic("mac", "mot-de-passe-mac"), None).await.ok().unwrap();
                info["pyrowave"].clone()
            }
        };
        // Linux sans pyrowave-device-validation à côté des tests : « tool ».
        if cfg!(target_os = "linux") {
            assert_eq!(pyrowave(&c).await, json!({ "available": false, "reason": "tool" }));
            return;
        }
        // Ni Windows, ni Mac, ni Linux : jamais proposé (et pas de réglage).
        if !cfg!(windows) && !cfg!(target_os = "macos") {
            assert_eq!(pyrowave(&c).await, json!({ "available": false, "reason": "windows" }));
            return;
        }
        // Mac sans kybernow-pyrowave-check à côté des tests : « tool ».
        if cfg!(target_os = "macos") && std::env::var_os("KYBERNOW_PYROWAVE_CHECK").is_none() {
            assert_eq!(pyrowave(&c).await, json!({ "available": false, "reason": "tool" }));
        }
        // Réglé sur non : la première raison.
        c.s.kyber.apply(&BTreeMap::from([("video.pyrowave".to_string(), Some(json!(false)))])).unwrap();
        assert_eq!(pyrowave(&c).await, json!({ "available": false, "reason": "off" }));
    }

    #[tokio::test]
    async fn info_says_how_many_displays_the_station_can_create() {
        let c = console_with_account();
        let Json(info) = stream_info(State(c.s.clone()), basic("mac", "mot-de-passe-mac"), None).await.ok().unwrap();
        assert_eq!(info["virtual_display"]["max_screens"], 4);
        // Écran virtuel inutilisable : un seul écran annoncé.
        assert_eq!(max_screens(false, Trigger::Apps), 1);
        assert_eq!(max_screens(true, Trigger::Off), 1);
        assert_eq!(max_screens(true, Trigger::All), 4);
        c.s.display.settings.lock().unwrap().trigger = Trigger::Off;
        let Json(info) = stream_info(State(c.s.clone()), basic("mac", "mot-de-passe-mac"), None).await.ok().unwrap();
        assert_eq!(info["virtual_display"]["max_screens"], 1);
    }

    #[tokio::test]
    async fn info_gives_the_cards_to_wake_the_computer() {
        let c = console_with_account();
        let Json(info) = stream_info(State(c.s.clone()), basic("mac", "mot-de-passe-mac"), None).await.ok().unwrap();
        // Lu en mémoire : vide tant que la relecture de fond n'a pas tourné (jamais en test).
        assert_eq!(info["wake"], json!(crate::wake::cards()));
        assert!(info["wake"].is_array());
    }

    #[tokio::test]
    async fn a_device_restarts_the_station_after_asking_about_the_session() {
        let c = console_with_account();
        c.s.activity.begin(Some(device("mac-1", "Mac de Léa")), "mac", None, None);
        let refused = restart_from(&c.s, basic("mac", "mot-de-passe-mac"), r#"{"device_id": "mac-1"}"#).await.err().unwrap();
        assert_eq!((refused.status, refused.code, refused.device.as_deref()), (StatusCode::CONFLICT, "session", Some("Mac de Léa")));
        assert_eq!(refused.error, "Un appareil est connecté (Mac de Léa) : le redémarrage coupera sa session");
        assert!(!c.s.station.restarting());

        let ok = restart_from(&c.s, basic("mac", "mot-de-passe-mac"), r#"{"device_id": "mac-1", "force": true}"#).await.ok().unwrap();
        assert_eq!(ok.status(), StatusCode::ACCEPTED);
        assert!(c.s.station.restarting());
        assert_eq!(station_info(&c.s)["restarting"], true);
        assert_eq!(texts(&c.s, i18n::Lang::Fr)[0], "Mac de Léa a redémarré la Station");
        assert_eq!(texts(&c.s, i18n::Lang::En)[0], "Mac de Léa restarted the Station");

        // Déjà en cours : ni second redémarrage ni mise à jour.
        let again = restart_from(&c.s, basic("mac", "mot-de-passe-mac"), r#"{"force": true}"#).await.err().unwrap();
        assert_eq!((again.status, again.code), (StatusCode::CONFLICT, "restarting"));
        let update = stream_station_update(State(c.s.clone()), peer(), basic("mac", "mot-de-passe-mac"), Bytes::new()).await.err().unwrap();
        assert_eq!((update.status, update.code), (StatusCode::CONFLICT, "restarting"));
        // Admin aussi, avec la raison : seul `session` se lève avec `force`.
        for body in ["", r#"{"force": true}"#] {
            for refused in [
                update_install(State(c.s.clone()), Bytes::from(body)).await.err().unwrap(),
                update_rollback(State(c.s.clone()), Bytes::from(body)).await.err().unwrap(),
            ] {
                let expected = if body.is_empty() { "session" } else { "restarting" };
                assert_eq!((refused.status, refused.code), (StatusCode::CONFLICT, expected), "{body}");
            }
        }
    }

    #[tokio::test]
    async fn one_restart_per_minute() {
        let c = console();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        std::fs::create_dir_all(c.dir.join("station")).unwrap();
        std::fs::write(c.dir.join("station/dernier-redemarrage"), now.to_string()).unwrap();
        let refused = admin_station_restart(State(c.s.clone()), Bytes::new()).await.err().unwrap();
        assert_eq!((refused.status, refused.code), (StatusCode::TOO_MANY_REQUESTS, "too_soon"));
        let seconds = refused.retry_after.unwrap();
        assert!((55..=60).contains(&seconds), "{seconds}");
        let response = refused.into_response();
        assert_eq!(response.headers()[header::RETRY_AFTER], seconds.to_string().as_str());
        // Une minute plus tard : accepté, et noté comme venant d'Admin.
        std::fs::write(c.dir.join("station/dernier-redemarrage"), (now - 61).to_string()).unwrap();
        assert_eq!(admin_station_restart(State(c.s.clone()), Bytes::new()).await.ok().unwrap().status(), StatusCode::ACCEPTED);
        assert_eq!(texts(&c.s, i18n::Lang::Fr)[0], "Station redémarrée depuis Admin");
    }

    #[tokio::test]
    async fn a_declared_device_id_never_borrows_another_device_name() {
        let c = console_with_account();
        // L'Apple TV du salon s'est connectée avec un autre compte.
        c.s.activity.begin(Some(device("tv-1", "Apple TV du salon")), "salon", None, None);
        c.s.activity.end("salon", Some("tv-1"), None);
        let ok = restart_from(&c.s, basic("mac", "mot-de-passe-mac"), r#"{"device_id": "tv-1"}"#).await.ok().unwrap();
        assert_eq!(ok.status(), StatusCode::ACCEPTED);
        assert_eq!(texts(&c.s, i18n::Lang::Fr)[0], "Un appareil du compte mac a redémarré la Station");
        assert_eq!(texts(&c.s, i18n::Lang::En)[0], "A device on account mac restarted the Station");
    }

    /// Le client web lit son compte de Kyber dans `/api/session`, sans
    /// jeton ; personne sans session d'Admin ne l'apprend.
    #[tokio::test]
    async fn the_session_names_the_web_stream_account_only_when_signed_in() {
        let c = console();
        let Json(v) = session(State(c.s.clone()), HeaderMap::new(), None).await;
        assert!(v["stream_user"].is_null());
        let mut headers = HeaderMap::new();
        headers.insert(header::COOKIE, format!("{}={}", auth::COOKIE, c.s.auth.open_session()).parse().unwrap());
        let Json(v) = session(State(c.s.clone()), headers, None).await;
        assert_eq!(v["stream_user"].as_str(), Some(web_user(&c.s).as_str()));
    }

    #[tokio::test]
    async fn the_admin_session_also_works_on_the_device_route() {
        let c = console();
        let mut headers = HeaderMap::new();
        headers.insert(header::COOKIE, format!("{}={}", auth::COOKIE, c.s.auth.open_session()).parse().unwrap());
        assert_eq!(restart_from(&c.s, headers, "").await.ok().unwrap().status(), StatusCode::ACCEPTED);
        assert_eq!(texts(&c.s, i18n::Lang::Fr)[0], "Station redémarrée depuis Admin");
    }

    #[tokio::test]
    async fn wrong_accounts_are_locked_out_like_the_admin_login() {
        let c = console_with_account();
        let refused = restart_from(&c.s, basic("mac", "pas-le-bon"), "").await.err().unwrap();
        assert_eq!((refused.status, refused.code), (StatusCode::UNAUTHORIZED, "unauthorized"));
        // Même compteur que la connexion d'Admin, par adresse.
        for _ in 0..4 {
            c.s.auth.note_failure(peer().0.ip());
        }
        let locked = restart_from(&c.s, basic("mac", "mot-de-passe-mac"), "").await.err().unwrap();
        assert_eq!((locked.status, locked.code), (StatusCode::TOO_MANY_REQUESTS, "locked"));
        assert!(locked.retry_after.is_some_and(|s| s > 0));
        let update = stream_station_update(State(c.s.clone()), peer(), basic("mac", "mot-de-passe-mac"), Bytes::new()).await.err().unwrap();
        assert_eq!(update.code, "locked");
        assert!(!c.s.station.restarting());
        // Les autres routes des apps ne sont pas bloquées.
        assert!(stream_user(&c.s, &basic("mac", "mot-de-passe-mac")).is_ok());
    }

    #[tokio::test]
    async fn nothing_to_install_from_a_device() {
        let c = console_with_account();
        let refused = stream_station_update(State(c.s.clone()), peer(), basic("mac", "mot-de-passe-mac"), Bytes::from(r#"{"force": true}"#)).await.err().unwrap();
        assert_eq!((refused.status, refused.code), (StatusCode::CONFLICT, "up_to_date"));
        assert_eq!(refused.error, format!("KyberNow Station {} est à jour : rien à installer", crate::update::current()));
        let body = station_body(&Bytes::from("{pas du json")).err().unwrap();
        assert_eq!((body.status, body.code), (StatusCode::BAD_REQUEST, "bad_request"));
    }

    /// Un partage lancé depuis le PC, avec Léa et Max dedans.
    fn pc_share_with_guests(s: &AppState) {
        let display = crate::share::ShareDisplay { id: 1, index: 1, width: 1920, height: 1080, refresh: 60, name: "\\\\.\\DISPLAY1".into() };
        let code = s.share.open(crate::share::Origin::Local, display).unwrap().0.code;
        let ip: std::net::IpAddr = "192.168.1.30".parse().unwrap();
        s.share.join(&code, "Léa", "ipad", "ios", ip, false).unwrap();
        s.share.join(&code, "Max", "tv", "tvos", ip, false).unwrap();
    }

    #[tokio::test]
    async fn guests_hold_restarts_and_updates() {
        let c = console_with_account();
        pc_share_with_guests(&c.s);
        let refused = restart_from(&c.s, basic("mac", "mot-de-passe-mac"), "").await.err().unwrap();
        assert_eq!((refused.status, refused.code, refused.device.as_deref()), (StatusCode::CONFLICT, "session", Some("Léa et Max")));
        assert_eq!(refused.error, "Un partage est en cours avec Léa et Max : le redémarrage l'arrêtera");
        let install = update_install(State(c.s.clone()), Bytes::new()).await.err().unwrap();
        assert_eq!((install.status, install.code), (StatusCode::CONFLICT, "session"));
        assert!(install.error.contains("Léa et Max"), "{}", install.error);
        // Les comptes en attente attendent aussi.
        assert!(!apply_accounts(&c.s, "apple-tv", "Apple TV", true).await);
        assert_eq!(c.restarts.load(Ordering::SeqCst), 0);
        let err = grant_pending_access(&c.s, "apple-tv", "tv-1", 1).await.unwrap_err();
        assert!(err.1.contains("Léa et Max"), "{}", err.1);
        // Forcé : le partage s'arrête d'abord (les invités l'apprennent).
        let ok = restart_from(&c.s, basic("mac", "mot-de-passe-mac"), r#"{"force": true}"#).await.ok().unwrap();
        assert_eq!(ok.status(), StatusCode::ACCEPTED);
        assert!(!c.s.share.is_open());
    }

    #[tokio::test]
    async fn ending_a_pc_share_never_restarts_kyber() {
        let c = console();
        pc_share_with_guests(&c.s);
        let Json(v) = end_session(State(c.s.clone())).await.ok().unwrap();
        assert_eq!(v["method"], "share");
        assert!(!c.s.share.is_open());
        assert_eq!(c.restarts.load(Ordering::SeqCst), 0);
        // Rien en cours : comme avant.
        let Json(v) = end_session(State(c.s.clone())).await.ok().unwrap();
        assert_eq!(v["method"], "none");
    }

    #[tokio::test]
    async fn the_host_heartbeat_carries_its_share_and_info_announces_it() {
        let c = console_with_account();
        let Json(info) = stream_info(State(c.s.clone()), basic("mac", "mot-de-passe-mac"), None).await.ok().unwrap();
        assert_eq!(info["share"], json!({ "available": true, "enabled": true, "watch": true }));
        // Un compte qui n'a que « Regarder » lit aussi la carte ; sans droit utile, non.
        let k = crate::accounts::attach_for_tests(&c.s);
        let view = crate::accounts::token_headers(&c.s, &k, "acc_lea", "dev_1", &[Right::View]);
        let Json(info) = stream_info(State(c.s.clone()), view, None).await.ok().unwrap();
        assert_eq!(info["share"]["watch"], true);
        let lend = crate::accounts::token_headers(&c.s, &k, "acc_lea", "dev_1", &[Right::Lend]);
        assert!(stream_info(State(c.s.clone()), lend, None).await.is_err());
        c.s.activity.begin(Some(device("mac-1", "Mac")), "mac", None, None);
        let beat = || stream_heartbeat(State(c.s.clone()), basic("mac", "mot-de-passe-mac"), None, Bytes::from(r#"{"device_id":"mac-1"}"#));
        let Json(v) = beat().await.ok().unwrap();
        assert!(v.get("share").is_none(), "absent sans partage");
        let display = crate::share::ShareDisplay { id: 1, index: 1, width: 1920, height: 1080, refresh: 60, name: String::new() };
        let origin = crate::share::Origin::Host { device_id: "mac-1".into(), user: "mac".into(), name: "Mac".into() };
        c.s.share.open(origin, display).unwrap();
        let Json(v) = beat().await.ok().unwrap();
        assert_eq!((v["share"]["open"].as_bool(), v["share"]["origin"].as_str()), (Some(true), Some("host")));
        // Fermer la session de l'hôte arrête son partage.
        let Json(end) = stream_end(State(c.s.clone()), basic("mac", "mot-de-passe-mac"), Bytes::from(r#"{"device_id":"mac-1"}"#)).await.ok().unwrap();
        assert_eq!(end["ok"], true);
        assert!(!c.s.share.is_open());
    }

    #[tokio::test]
    async fn stopped_kyber_reads_accounts_at_start() {
        let c = console();
        c.s.service.stop().unwrap();
        c.restarts.store(0, Ordering::SeqCst);
        assert!(!apply_accounts(&c.s, "apple-tv", "Apple TV", true).await);
        for _ in 0..100 {
            if c.s.pending_access.is_empty() {
                assert_eq!(c.restarts.load(Ordering::SeqCst), 0);
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("l'accès attend encore alors que Kyber est arrêté");
    }
}
