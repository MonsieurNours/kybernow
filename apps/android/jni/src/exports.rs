//! Les fonctions JNI de `fr.leslignesclaires.kybernow.core.Native` (objet
//! Kotlin, méthodes `@JvmStatic external`). Les objets du cœur passent en
//! `Long` (pointeur d'une `Box`), libérés par la fonction `…Free`
//! correspondante. Les réponses d'Admin reviennent en JSON :
//! `{"code": 0, "value": …}` ou `{"code": …, "error": "…"}` (code : 1
//! injoignable, 3 certificat changé, −401 compte refusé, −404 appel inconnu
//! de cette version d'Admin). Les appels de la Station (redémarrer, mettre à
//! jour) ont leurs propres codes de refus, 10 à 15, avec `kind`, `device` et
//! `seconds` (voir `station_envelope`). Le réveil par le réseau (`wake`)
//! rend un code simple : 0 envoyé, 1 rien n'est parti, 20 aucune cible.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use jni::objects::{JByteArray, JClass, JFloatArray, JLongArray, JObject, JString};
use jni::sys::{jboolean, jdouble, jfloat, jint, jlong, jstring, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use ndk::native_window::NativeWindow;

use kybernow_core::gamepads;
use kybernow_core::console::{Console, ConsoleError, DeviceInfo, PairStatus, StationError};
use kybernow_core::i18n::{self, Lang};
use kybernow_core::input::pad_zone::Part;
use kybernow_core::input::{keymap, MouseMode, MouseModeRules, PadAxis, PadButton, PadIdentity, PadView, PenChoice, PenMode};
use kybernow_core::kynput_rs::MouseButtonType;
use kybernow_core::station_offer;
use kybernow_core::wake;

use crate::jvm::Listener;
use crate::session::{self, Handle};

pub(crate) type Env<'a> = JNIEnv<'a>;

pub(crate) fn string(env: &mut Env, s: &JString) -> String {
    if s.is_null() {
        return String::new();
    }
    env.get_string(s).map(Into::into).unwrap_or_default()
}

pub(crate) fn optional(env: &mut Env, s: &JString) -> Option<String> {
    let v = string(env, s);
    (!v.is_empty()).then_some(v)
}

pub(crate) fn give(env: &mut Env, s: &str) -> jstring {
    env.new_string(s).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

pub(crate) fn window(env: &mut Env, surface: &JObject) -> Option<NativeWindow> {
    if surface.is_null() {
        return None;
    }
    unsafe { NativeWindow::from_surface(env.get_raw() as _, surface.as_raw() as _) }
}

pub(crate) fn jbool(b: bool) -> jboolean {
    if b { JNI_TRUE } else { JNI_FALSE }
}

// MARK: - Général

/// Journal vers logcat (étiquette `KyberNow`) et, en copie, dans `journal`
/// (dossier de l'app : `natif.log`, crochet de panique, voir `journal.rs`),
/// et langue des messages du cœur.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_init(mut env: Env, _: JClass, language: JString, journal: JString) {
    kybernow_core::ffi_guard!({
        static LOG: OnceLock<()> = OnceLock::new();
        let dir = string(&mut env, &journal);
        LOG.get_or_init(|| {
            crate::journal::init_logger();
            if !dir.is_empty() {
                crate::journal::install(std::path::Path::new(&dir));
            }
            log::info!("KyberNow Link {} : journal ouvert", env!("CARGO_PKG_VERSION"));
        });
        let tag = string(&mut env, &language);
        i18n::set_current(Lang::from_tag(&tag));
    })
}

/// Ce que l'appareil a retenu de ses décodeurs (`decoders.rs`) : `path`, le
/// fichier de l'app ; `key`, le système et l'installation de l'app (sous une
/// autre, tout est oublié). Au lancement, avant toute session.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_decoderMemory(mut env: Env, _: JClass, path: JString, key: JString) {
    kybernow_core::ffi_guard!({
        let (path, key) = (string(&mut env, &path), string(&mut env, &key));
        crate::decoders::install(path.into(), &key);
    })
}

/// « Format vidéo » choisi à la main dans les réglages d'un ordinateur : ce
/// que l'appareil avait retenu de ses décodeurs est oublié.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_decoderForget(_: Env, _: JClass) {
    kybernow_core::ffi_guard!({ crate::decoders::forget() })
}

/// PyroWave (docs/pyrowave-client-android.md) : la sonde du lancement, hors
/// du fil principal (device Vulkan, décodeur, image de test décodée et
/// relue). JSON `{"available": bool, "report": "GPU, chemin" ou la raison}`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_pyrowaveProbe(mut env: Env, _: JClass) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let (available, report) = crate::pyrowave::probe();
        log::info!("PyroWave : {} ({report})", if available { "disponible" } else { "indisponible" });
        give(&mut env, &serde_json::json!({ "available": available, "report": report }).to_string())
    })
}

/// Les balayages de l'écran, mesurés par `VsyncClock` (Android 11 et avant).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_screenVsync(_: Env, _: JClass, at: jlong, period: jdouble, television: jboolean) {
    crate::pacing::set_screen(at, period, television != JNI_FALSE);
}

// MARK: - Admin

pub(crate) fn envelope<T: serde::Serialize>(r: Result<T, ConsoleError>) -> String {
    match r {
        Ok(v) => serde_json::json!({ "code": 0, "value": v }).to_string(),
        Err(e) => {
            let code = match &e {
                ConsoleError::Http { status, .. } => -(*status as i32),
                ConsoleError::CertificateChanged { .. } => 3,
                // Par le relais : 30 relais muet, 31 ordinateur absent du relais,
                // 32 accès coupé dans Admin (`RelayError::code`).
                ConsoleError::Relay(r) => r.code(),
                // Un ordinateur d'un compte KyberNow sans jeton d'accès : 70 et
                // suivants (`AccountError::code`).
                ConsoleError::Account(a) => a.code(),
                _ => 1,
            };
            serde_json::json!({ "code": code, "error": e.to_string() }).to_string()
        }
    }
}

/// Une console rendue à Kotlin : partagée, l'attente des appareils proches (near.rs) garde la sienne.
pub(crate) fn hand_over(c: Console) -> jlong {
    Box::into_raw(Box::new(Arc::new(c))) as jlong
}

pub(crate) fn shared_console<'a>(h: jlong) -> Option<&'a Arc<Console>> {
    (h != 0).then(|| unsafe { &*(h as *const Arc<Console>) })
}

pub(crate) fn console<'a>(h: jlong) -> Option<&'a Console> {
    shared_console(h).map(|c| &**c)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_consoleNew(
    mut env: Env,
    _: JClass,
    host: JString,
    port: jint,
    user: JString,
    password: JString,
    pinned: JString,
) -> jlong {
    kybernow_core::ffi_guard!({
        let (host, user, password, pinned) =
            (string(&mut env, &host), string(&mut env, &user), string(&mut env, &password), optional(&mut env, &pinned));
        hand_over(Console::new(&host, port as u16, &user, &password, pinned))
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_consoleFree(_: Env, _: JClass, h: jlong) {
    kybernow_core::ffi_guard!({
        if h != 0 {
            drop(unsafe { Box::from_raw(h as *mut Arc<Console>) });
        }
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_consoleFingerprintSeen(mut env: Env, _: JClass, h: jlong) -> jstring {
    kybernow_core::ffi_guard!(null => {
        match console(h).and_then(|c| c.fingerprint_seen()) {
            Some(fp) => give(&mut env, &fp),
            None => std::ptr::null_mut(),
        }
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_consoleInfo(mut env: Env, _: JClass, h: jlong) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let Some(c) = console(h) else { return std::ptr::null_mut() };
        let s = envelope(c.info());
        give(&mut env, &s)
    })
}

/// Premier contact : `value` nul si le compte manque (la poignée de main a
/// montré le certificat).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_consoleProbe(mut env: Env, _: JClass, h: jlong) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let Some(c) = console(h) else { return std::ptr::null_mut() };
        let s = envelope(c.probe());
        give(&mut env, &s)
    })
}

/// Aperçu JPEG de l'écran de l'ordinateur ; nul en cas d'erreur, vide si
/// Admin ne peut pas capturer.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_consolePreview<'a>(env: Env<'a>, _: JClass, h: jlong, width: jint) -> JByteArray<'a> {
    kybernow_core::ffi_guard!({
        let Some(c) = console(h) else { return JByteArray::default() };
        match c.preview(width.max(0) as u32) {
            Ok(bytes) => env.byte_array_from_slice(&bytes).unwrap_or_default(),
            Err(_) => JByteArray::default(),
        }
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_consolePairAsk(
    mut env: Env,
    _: JClass,
    h: jlong,
    device_json: JString,
    compared: jboolean,
) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let Some(c) = console(h) else { return std::ptr::null_mut() };
        let device = string(&mut env, &device_json);
        let s = match serde_json::from_str::<DeviceInfo>(&device) {
            Ok(d) => envelope(c.pair_ask(&d, compared != JNI_FALSE)),
            Err(e) => serde_json::json!({ "code": 1, "error": e.to_string() }).to_string(),
        };
        give(&mut env, &s)
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_consolePairStatus(mut env: Env, _: JClass, h: jlong, id: JString) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let Some(c) = console(h) else { return std::ptr::null_mut() };
        let id = string(&mut env, &id);
        let r = c.pair_status(&id).map(|s| match s {
            PairStatus::Pending => serde_json::json!({ "status": "pending" }),
            PairStatus::Refused => serde_json::json!({ "status": "refused" }),
            PairStatus::Expired => serde_json::json!({ "status": "expired" }),
            PairStatus::Accepted { username, password } => serde_json::json!({ "status": "accepted", "username": username, "password": password }),
        });
        let s = envelope(r);
        give(&mut env, &s)
    })
}

// MARK: - Station (rubrique « Station » des réglages d'un ordinateur)

/// Réponse d'un appel de la Station : `{"code": 0, "value": …}`, un refus
/// `{"code": 10…15, "error", "kind", "device", "seconds"}` (10 appareil en
/// session : refaire l'appel avec `force` coupe sa session ; 11 trop tôt ; 12
/// rien à installer depuis un appareil ; 13 installateur requis, sur
/// l'ordinateur ; 14 installation ou redémarrage déjà en cours ; 15 Station
/// 0.4.9 ou plus ancienne), ou les codes des autres appels.
fn station_envelope(r: Result<serde_json::Value, StationError>) -> String {
    let e = match r {
        Ok(v) => return serde_json::json!({ "code": 0, "value": v }).to_string(),
        Err(StationError::Other(e)) => return envelope::<()>(Err(e)),
        Err(StationError::NotTrusted { message }) => return envelope::<()>(Err(ConsoleError::Http { status: 403, message })),
        Err(e) => e,
    };
    let code = match &e {
        StationError::InSession { .. } => 10,
        StationError::TooSoon { .. } => 11,
        StationError::NothingToInstall { .. } => 12,
        StationError::RequiresSetup { .. } => 13,
        StationError::Busy { .. } => 14,
        StationError::Unsupported | StationError::NotTrusted { .. } | StationError::Other(_) => 15,
    };
    let mut v = e.to_json();
    v["code"] = serde_json::json!(code);
    v["error"] = serde_json::json!(e.to_string());
    v.to_string()
}

/// Redémarre la Station entière (Kyber et Admin, environ une minute) ;
/// `device_id` : cet appareil (nommé dans le fil d'Admin), `force` : même si
/// un appareil est en session. `value` : `{"ok": true}`. Bloquant (15 s au plus).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_consoleStationRestart(
    mut env: Env,
    _: JClass,
    h: jlong,
    device_id: JString,
    force: jboolean,
) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let Some(c) = console(h) else { return std::ptr::null_mut() };
        let device_id = optional(&mut env, &device_id);
        let r = c.station_restart(device_id.as_deref(), force != JNI_FALSE).map(|()| serde_json::json!({ "ok": true }));
        let s = station_envelope(r);
        give(&mut env, &s)
    })
}

/// Lance la mise à jour de la Station (comme « Installer maintenant » dans
/// Admin). `value` : `{"version": "…"}`. Bloque le temps qu'Admin télécharge
/// et vérifie le paquet (quelques minutes au plus).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_consoleStationUpdate(
    mut env: Env,
    _: JClass,
    h: jlong,
    device_id: JString,
    force: jboolean,
) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let Some(c) = console(h) else { return std::ptr::null_mut() };
        let device_id = optional(&mut env, &device_id);
        let r = c.station_update(device_id.as_deref(), force != JNI_FALSE).map(|version| serde_json::json!({ "version": version }));
        let s = station_envelope(r);
        give(&mut env, &s)
    })
}

// MARK: - Mise à jour des Stations proposée par l'app (docs/link-ui.md, « Mise à jour des Stations »)

/// `POST /api/stream/station/check` : la Station demande tout de suite la
/// dernière version. `value` : l'objet `station` (le même que celui
/// d'`info`), nul avec une Station qui ne connaît pas l'appel (avant la
/// 0.11.3). Bloquant (20 s au plus).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_consoleStationCheck(mut env: Env, _: JClass, h: jlong) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let Some(c) = console(h) else { return std::ptr::null_mut() };
        let s = envelope(c.station_check());
        give(&mut env, &s)
    })
}

/// Le bandeau, la puce, l'avis et la vérification d'un ordinateur
/// (`station_offer::evaluate_json`) : en entrée `{station, may_update,
/// online, away, in_session, now, memory, app_version}`, en sortie
/// `{banner: {kind, version}, chip, notice_version, should_check}`. Pur, sans
/// réseau.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_stationOfferEvaluate(mut env: Env, _: JClass, input: JString) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let input = string(&mut env, &input);
        let s = station_offer::evaluate_json(&input);
        give(&mut env, &s)
    })
}

/// Premier lancement après une mise à jour de l'app (`station_offer::app_updated`) :
/// jamais au tout premier lancement (`last` vide).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_stationOfferAppUpdated(mut env: Env, _: JClass, last: JString, current: JString) -> jboolean {
    kybernow_core::ffi_guard!({
        let (last, current) = (optional(&mut env, &last), string(&mut env, &current));
        jbool(station_offer::app_updated(last.as_deref(), &current))
    })
}

/// Adresse d'Admin sans connexion (`console::admin_url` du cœur) : une IPv6
/// prend ses crochets (`https://[fe80::1]:47990/`), une seule fois (TRANS-36).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_adminUrl(mut env: Env, _: JClass, host: JString, port: jint) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let host = string(&mut env, &host);
        give(&mut env, &kybernow_core::console::admin_url(&host, port.clamp(0, u16::MAX as jint) as u16))
    })
}

/// L'empreinte d'Admin telle qu'on la montre (`console::short_fingerprint`) :
/// les quatre premiers groupes, `7C41 E09B AABB CCDD` ; vide sans chiffre (TRANS-34).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_shortFingerprint(mut env: Env, _: JClass, fp: JString) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let fp = string(&mut env, &fp);
        give(&mut env, &kybernow_core::console::short_fingerprint(&fp))
    })
}

/// Deux empreintes sont la même (`console::same_fingerprint` : préfixe,
/// deux-points, espaces et casse ignorés ; une empreinte vide n'est jamais la même).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_fingerprintSame(mut env: Env, _: JClass, a: JString, b: JString) -> jboolean {
    kybernow_core::ffi_guard!({
        let (a, b) = (string(&mut env, &a), string(&mut env, &b));
        jbool(kybernow_core::console::same_fingerprint(&a, &b))
    })
}

/// Une adresse tapée (`console::parse_address`) : `{"host", "port"}`, le port
/// d'Admin quand il manque si `default_port` > 0 (sinon il est exigé) ; une
/// IPv6 nue est l'hôte entier ; nul si elle ne se lit pas.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_parseAddress(mut env: Env, _: JClass, text: JString, default_port: jint) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let text = string(&mut env, &text);
        let default = u16::try_from(default_port).ok().filter(|&p| p > 0);
        match kybernow_core::console::parse_address(&text, default) {
            Some((host, port)) => give(&mut env, &serde_json::json!({ "host": host, "port": port }).to_string()),
            None => std::ptr::null_mut(),
        }
    })
}

/// Le plan d'une session (`plan::plan_json`) : `choices_json` (les choix de
/// l'ordinateur : `profile`, `codec`, `mbps`, `reliable`, `auto`, `fixed`,
/// `encoder_max`, `hevc_instead`), ce que décode l'appareil (`capabilities_json`), l'écran
/// de l'appareil ; rend `{settings, mode, mbps, label}`, nul pour un JSON
/// illisible.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_planJson(
    mut env: Env,
    _: JClass,
    choices_json: JString,
    capabilities_json: JString,
    width: jint,
    height: jint,
    refresh: jint,
) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let (choices, caps) = (string(&mut env, &choices_json), string(&mut env, &capabilities_json));
        let caps = serde_json::from_str::<kybernow_core::profile::Capabilities>(&caps).unwrap_or_default();
        let screen = kybernow_core::console::Mode { width: width.max(0) as u32, height: height.max(0) as u32, refresh: refresh.max(0) as u32 };
        match kybernow_core::plan::plan_json(&choices, caps, screen) {
            Some(v) => give(&mut env, &v.to_string()),
            None => {
                log::warn!("plan de la session : choix illisibles");
                std::ptr::null_mut()
            }
        }
    })
}

/// Les valeurs communes des apps (`plan::values_json`) pour les décodeurs de
/// l'appareil (`capabilities_json` : `{hevc, hevc444, av1, hdr, pyrowave}`) :
/// profils, bornes du débit à la main, débit en arrière-plan, maxima,
/// délais, port d'Admin. Une fois au lancement. Nul si le JSON est illisible.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_valuesJson(mut env: Env, _: JClass, capabilities_json: JString) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let caps = string(&mut env, &capabilities_json);
        match serde_json::from_str::<kybernow_core::profile::Capabilities>(&caps) {
            Ok(c) => give(&mut env, &kybernow_core::plan::values_json(c).to_string()),
            Err(e) => {
                log::warn!("valeurs communes : décodeurs illisibles ({e})");
                std::ptr::null_mut()
            }
        }
    })
}

/// Le texte ressemble à un lien d'invitation (`lend::looks_like_invite`), lisible ou non.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_looksLikeInvite(mut env: Env, _: JClass, text: JString) -> jboolean {
    kybernow_core::ffi_guard!({
        let text = string(&mut env, &text);
        jbool(kybernow_core::lend::looks_like_invite(&text))
    })
}

/// Une Station trouvée sur le réseau (`discovery::found`) : l'app résout
/// l'annonce mDNS elle-même (NsdManager, JmDNS) et donne `{"fullname",
/// "port", "addresses": ["192.168.1.20", …], "txt": {"name", "fp", "kyber"}}` ;
/// rend `{"id", "name", "host", "port", "fingerprint"}` (adresse choisie,
/// empreinte sous sa forme normale), ou nul pour une annonce à ignorer.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_discoveryFound(mut env: Env, _: JClass, json: JString) -> jstring {
    kybernow_core::ffi_guard!(null => {
        #[derive(serde::Deserialize)]
        struct Announce {
            fullname: String,
            port: u16,
            #[serde(default)]
            addresses: Vec<String>,
            #[serde(default)]
            txt: std::collections::HashMap<String, String>,
        }
        let json = string(&mut env, &json);
        let Ok(a) = serde_json::from_str::<Announce>(&json) else { return std::ptr::null_mut() };
        let addresses: Vec<std::net::IpAddr> = a.addresses.iter().filter_map(|s| s.parse().ok()).collect();
        match kybernow_core::discovery::found(&a.fullname, a.port, &addresses, |k| a.txt.get(k).cloned()) {
            Some(f) => give(&mut env, &serde_json::to_string(&f).unwrap_or_default()),
            None => std::ptr::null_mut(),
        }
    })
}

// MARK: - Réveil par le réseau

/// Une adresse MAC tapée à la main, lue par le cœur (`wake::parse_mac` :
/// séparateurs au choix, ni adresse nulle ni de groupe) : `AA:BB:CC:DD:EE:FF`,
/// ou nul si elle ne vaut rien (AND-21).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_wakeParseMac(mut env: Env, _: JClass, text: JString) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let text = string(&mut env, &text);
        match wake::parse_mac(&text) {
            Some(m) => give(&mut env, &m.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":")),
            None => std::ptr::null_mut(),
        }
    })
}

/// Réveille un ordinateur (docs/reveil.md) : `targets_json`, les cartes gardées
/// par l'app pour cet ordinateur (`wake` de `consoleInfo`, billet compris ; ou
/// une adresse saisie), son nom, et les consoles de ses autres ordinateurs
/// « Hors de chez vous » (par le relais, tenues jusqu'au retour). Un autre ordinateur allumé de son réseau
/// envoie le paquet, sinon cet appareil. Rend `{"sent", "by", "why",
/// "no_target", "text", "silent"}` : `text` pendant l'attente, `silent` si
/// l'ordinateur ne revient pas. De 8 à 24 secondes au plus, hors du fil principal.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_wake(mut env: Env, _: JClass, targets_json: JString, name: JString, away: JLongArray) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let (json, name) = (string(&mut env, &targets_json), string(&mut env, &name));
        let mut handles = vec![0; env.get_array_length(&away).unwrap_or(0) as usize];
        if env.get_long_array_region(&away, 0, &mut handles).is_err() {
            handles.clear();
        }
        let away: Vec<&Console> = handles.into_iter().filter_map(console).collect();
        let outcome = wake::run(&wake::targets_from_json(&json), &away);
        give(&mut env, &outcome.to_json(kybernow_core::i18n::current(), &name).to_string())
    })
}

/// Au lancement, pour chaque ordinateur gardé : un « Réveillé par… » choisi
/// pendant qu'il dormait attend peut-être son retour (docs/reveil.md).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_wakeRemember(mut env: Env, _: JClass, targets_json: JString) {
    kybernow_core::ffi_guard!({ wake::remember(&wake::targets_from_json(&string(&mut env, &targets_json))) })
}

/// « Réveillé par… » changé pendant que l'ordinateur dort : `by`, une Station,
/// ou vide, Auto. Rend les cartes à garder à la place des anciennes ; nul sans billet.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_wakeChoose(mut env: Env, _: JClass, targets_json: JString, by: JString) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let mut targets = wake::targets_from_json(&string(&mut env, &targets_json));
        let by = string(&mut env, &by);
        if !wake::choose(&mut targets, Some(by.as_str()).filter(|b| !b.is_empty())) {
            return std::ptr::null_mut();
        }
        give(&mut env, &serde_json::to_string(&targets).unwrap_or_default())
    })
}

/// « Réveillé par… » à montrer quand l'ordinateur dort : `{"by", "pending", "text"}`, ou `null`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_wakeChoice(mut env: Env, _: JClass, targets_json: JString, name: JString) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let (json, name) = (string(&mut env, &targets_json), string(&mut env, &name));
        give(&mut env, &wake::choice_json(&wake::targets_from_json(&json), kybernow_core::i18n::current(), &name).to_string())
    })
}

// MARK: - Session

/// Les sessions ouvertes, par numéro (`registry`, AND-10).
static SESSIONS: crate::registry::Registry<Handle> = crate::registry::Registry::new();

pub(crate) fn handle(h: jlong) -> Option<std::sync::Arc<Handle>> {
    SESSIONS.get(h)
}

/// Démarre une session (JSON des paramètres : voir `session::start`) ; 0 si
/// les paramètres sont illisibles (l'erreur part au journal). `surface` : la
/// surface de la `SurfaceView` (nulle tant qu'elle n'existe pas),
/// `refresh` : fréquence de l'écran de l'appareil.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionStart(
    mut env: Env,
    _: JClass,
    params: JString,
    surface: JObject,
    listener: JObject,
    refresh: jint,
) -> jlong {
    kybernow_core::ffi_guard!({
        let params = string(&mut env, &params);
        let w = window(&mut env, &surface);
        let Ok(listener) = Listener::new(&mut env, &listener) else { return 0 };
        match session::start(&params, listener, w, refresh.max(0) as u32) {
            Ok(h) => SESSIONS.insert(h),
            Err(e) => {
                log::error!("session : paramètres illisibles ({e})");
                0
            }
        }
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionStop(_: Env, _: JClass, h: jlong) {
    kybernow_core::ffi_guard!({
        if let Some(h) = handle(h) {
            h.session.stop();
        }
    })
}

/// Session d'emprunt : « Rendre l'ordinateur » (le prêt finit, puis la session).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionGiveBack(_: Env, _: JClass, h: jlong) {
    kybernow_core::ffi_guard!({
        if let Some(h) = handle(h) {
            h.session.give_back();
        }
    })
}

/// Libère la session une fois son fil terminé (attente faite ici, hors du
/// fil principal de préférence).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionFree(_: Env, _: JClass, h: jlong) {
    kybernow_core::ffi_guard!({
        let Some(h) = SESSIONS.remove(h) else { return };
        h.session.stop();
        h.session.wait();
        h.shared.set_window(None);
        // La chaîne d'entrées tient `Shared` (rappels, presse-papiers) et `Shared`
        // la tient : sans ceci, une fin par panique du fil de session laissait
        // fuir `Shared` et l'activité de Kotlin (AND-16).
        h.shared.input.lock().unwrap_or_else(|e| e.into_inner()).take();
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionSetSurface(mut env: Env, _: JClass, h: jlong, surface: JObject, refresh: jint) {
    kybernow_core::ffi_guard!({
        let Some(h) = handle(h) else { return };
        let w = window(&mut env, &surface);
        if refresh > 0 {
            h.shared.set_device_refresh(refresh as u32);
        }
        h.shared.set_window(w);
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionSetSettings(mut env: Env, _: JClass, h: jlong, json: JString) -> jboolean {
    kybernow_core::ffi_guard!({
        let Some(h) = handle(h) else { return JNI_FALSE };
        let json = string(&mut env, &json);
        match session::parse_settings(&json) {
            Ok(s) => {
                h.shared.set_wanted(&s);
                h.session.set_settings(s);
                JNI_TRUE
            }
            Err(e) => {
                log::warn!("réglages illisibles ({e})");
                JNI_FALSE
            }
        }
    })
}

/// L'image n'est plus regardée (app en arrière-plan), puis l'est de nouveau
/// (docs/link-ui.md, « Image qui n'est plus regardée ») : touches et boutons
/// tenus relâchés, puis `Session::set_background` du cœur, débit plafonné
/// pour Android (`background_bitrate`, 2 Mbit/s) et image figée.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionSetBackground(_: Env, _: JClass, h: jlong, background: jboolean) {
    kybernow_core::ffi_guard!({
        let Some(h) = handle(h) else { return };
        let bg = background != 0;
        if bg && let Some(p) = h.shared.current_input() {
            p.release_all();
        }
        h.session.set_background(bg, kybernow_core::session::Device::Android);
    })
}

/// PyroWave (docs/pyrowave.md, « Définition ramenée ») : débit du lien vers
/// l'ordinateur, en Mbit/s (0 : inconnu).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionSetLinkMbps(_: Env, _: JClass, h: jlong, mbps: jint) {
    kybernow_core::ffi_guard!({
        if let Some(h) = handle(h) {
            h.session.set_link_mbps((mbps > 0).then_some(mbps as u32));
        }
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionPickDisplay(_: Env, _: JClass, h: jlong, id: jint) {
    kybernow_core::ffi_guard!({
        if let Some(h) = handle(h) {
            h.session.pick_display(id as u32);
        }
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionOpenTitle(mut env: Env, _: JClass, h: jlong, id: JString) {
    kybernow_core::ffi_guard!({
        let id = string(&mut env, &id);
        if let Some(h) = handle(h) {
            h.session.open_title(&id);
        }
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionRestoreMode(_: Env, _: JClass, h: jlong) {
    kybernow_core::ffi_guard!({
        if let Some(h) = handle(h) {
            h.session.restore_mode();
        }
    })
}

// MARK: - Micro (docs/micro.md)

/// L'appareil a un micro (téléphone, tablette ; jamais un téléviseur) : le
/// micro est proposé à chaque session, même coupé. Une fois au lancement.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_setDeviceHasMicrophone(_: Env, _: JClass, has: jboolean) {
    kybernow_core::ffi_guard!({
        kybernow_core::micro::set_device_has_microphone(has != 0);
    })
}

/// « Micro » allumé ou coupé (barre, réglage de l'ordinateur ; coupé aussi
/// quand le système en refuse l'accès) : juste après `sessionStart`, puis à
/// chaque changement. `onMicrophone` suit tout de suite (`MicUi`), puis à la
/// réponse de l'ordinateur.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionSetMicrophone(_: Env, _: JClass, h: jlong, on: jboolean) {
    kybernow_core::ffi_guard!({
        if let Some(h) = handle(h) {
            h.shared.set_microphone(on != 0);
            h.session.set_microphone(on != 0);
        }
    })
}

// MARK: - Sessions inactives (docs/sessions-inactives.md)

/// « Rester », et toute action que l'ordinateur ne reçoit pas.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionStay(_: Env, _: JClass, h: jlong) {
    kybernow_core::ffi_guard!({
        if let Some(h) = handle(h) {
            h.session.stay();
        }
    })
}

/// La personne est prévenue de l'avis `id` d'`onIdle`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionIdleWarned(_: Env, _: JClass, h: jlong, id: jlong) {
    kybernow_core::ffi_guard!({
        if let Some(h) = handle(h) {
            h.session.idle_warned(id as u64);
        }
    })
}

// MARK: - Clavier de l'appareil (docs/clavier-automatique.md)

/// L'ouverture automatique, en cours de session : clavier physique branché
/// (faux) ou débranché.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionSetAutoKeyboard(_: Env, _: JClass, h: jlong, on: jboolean) {
    kybernow_core::ffi_guard!({
        if let Some(h) = handle(h) {
            h.session.set_auto_keyboard(on != 0);
        }
    })
}

/// La personne a ouvert ou replié le clavier elle-même ; aussi un clavier
/// demandé par `onKeyboard` que l'app n'ouvre pas (faux).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionKeyboardByHand(_: Env, _: JClass, h: jlong, open: jboolean) {
    kybernow_core::ffi_guard!({
        if let Some(h) = handle(h) {
            h.session.keyboard_by_hand(open != 0);
        }
    })
}

/// Clavier ouvert, un toucher sur l'image va à l'ordinateur (vrai) ou replie
/// le clavier (faux).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionKeyboardTapGoesThrough(_: Env, _: JClass, h: jlong) -> jboolean {
    kybernow_core::ffi_guard!({ jbool(handle(h).is_some_and(|h| h.session.keyboard_tap_goes_through())) })
}

/// « ABC » sur le pavé du code PIN : vrai, passer aux touches `password`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionKeyboardLetters(_: Env, _: JClass, h: jlong) -> jboolean {
    kybernow_core::ffi_guard!({ jbool(handle(h).is_some_and(|h| h.session.keyboard_letters().is_some())) })
}

/// Les échantillons du micro, depuis le fil de capture : `n` flottants mono
/// de `samples`, à `rate` Hz (le cœur ramène à 48 kHz). Ne bloque pas.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionPushMicrophone(
    env: Env,
    _: JClass,
    h: jlong,
    samples: JFloatArray,
    n: jint,
    rate: jint,
) {
    kybernow_core::ffi_guard!({
        use std::cell::RefCell;
        thread_local! {
            static BUF: RefCell<Vec<f32>> = const { RefCell::new(Vec::new()) };
        }
        let Some(h) = handle(h) else { return };
        if n <= 0 || rate <= 0 || samples.is_null() {
            return;
        }
        let len = env.get_array_length(&samples).unwrap_or(0).min(n);
        if len <= 0 {
            return;
        }
        BUF.with(|b| {
            let mut b = b.borrow_mut();
            b.resize(len as usize, 0.0);
            if env.get_float_array_region(&samples, 0, &mut b).is_ok() {
                h.session.push_microphone(&b, rate as u32);
            }
        });
    })
}

// MARK: - Stylet (docs/link-ui.md, « Stylet » ; docs/stylet.md)

/// « Stylet : Pression / Souris » de l'ordinateur (`pressure`, `mouse` ; une
/// autre clé : « Pression ») : juste après `sessionStart`, puis à chaque
/// changement (tuile, raccourci Ctrl+Alt+Maj+P, réglage). Gardé par la
/// session et appliqué à chaque chaîne d'entrées.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionSetPenMode(mut env: Env, _: JClass, h: jlong, mode: JString) {
    kybernow_core::ffi_guard!({
        let key = string(&mut env, &mode);
        let mode = PenMode::parse(&key).unwrap_or_default();
        if let Some(h) = handle(h) {
            h.session.set_pen_mode(mode);
        }
    })
}

/// La tuile « Stylet » de cette session (`PenChoice::ui_json`) : `{shown,
/// mode, title, label, choices, help}` ; `device_has_pen` : l'appareil a un
/// stylet (`InputDevice.SOURCE_STYLUS`). Nul sans session.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionPenChoice(mut env: Env, _: JClass, h: jlong, device_has_pen: jboolean) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let Some(h) = handle(h) else { return std::ptr::null_mut() };
        let json = h.session.pen_choice(device_has_pen != 0).ui_json(i18n::current()).to_string();
        give(&mut env, &json)
    })
}

/// La ligne « Stylet » des réglages de l'ordinateur (montrée même sans
/// stylet) : le JSON de `PenChoice::ui_json` hors session (`shown` faux),
/// pour son titre, ses deux choix et son aide.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_penTexts(mut env: Env, _: JClass) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let json = PenChoice::default().ui_json(i18n::current()).to_string();
        give(&mut env, &json)
    })
}

/// La liste des raccourcis (docs/link-ui.md, « Raccourcis ») d'après un
/// contexte en JSON (`kybernow_core::shortcuts`) : `{"title", "close",
/// "sections": […]}`, `null` pour un contexte illisible.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_shortcutsSheet(mut env: Env, _: JClass, context: JString) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let json = kybernow_core::shortcuts::sheet_json(&string(&mut env, &context));
        give(&mut env, &json)
    })
}

/// L'avis de l'arrivée de la première image : `{"text", "icon"}` ou `null`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_shortcutsReminder(mut env: Env, _: JClass, context: JString) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let json = kybernow_core::shortcuts::reminder_json(&string(&mut env, &context));
        give(&mut env, &json)
    })
}

/// Les textes autour de la liste (entrée, infobulle, réglages).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_shortcutsTexts(mut env: Env, _: JClass, context: JString) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let json = kybernow_core::shortcuts::texts_json(&string(&mut env, &context));
        give(&mut env, &json)
    })
}

/// L'avis bref du raccourci : « Stylet : souris » / « Stylet : pression »
/// (`PenMode::notice` ; une clé inconnue : « Pression »).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_penNotice(mut env: Env, _: JClass, mode: JString) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let key = string(&mut env, &mode);
        let text = PenMode::parse(&key).unwrap_or_default().notice(i18n::current());
        give(&mut env, &text)
    })
}

// MARK: - HDR (docs/hdr.md)

/// Le choix « HDR » changé en session (barre, menu du téléviseur) : la
/// Station passe l'écran virtuel en HDR ou en SDR, puis l'image est relancée
/// (« Premières images ») et `onHdr` suit. Sans effet pour un invité.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionSetHdr(_: Env, _: JClass, h: jlong, hdr: jboolean) {
    kybernow_core::ffi_guard!({
        if let Some(h) = handle(h) {
            h.session.set_hdr(hdr != 0);
        }
    })
}

/// « Couper le son ici » : l'appareil se tait, l'ordinateur continue de jouer.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionSetSilent(_: Env, _: JClass, h: jlong, on: jboolean) {
    kybernow_core::ffi_guard!({
        if let Some(h) = handle(h) {
            h.session.set_silent(on != 0);
        }
    })
}

/// « Alléger l'image » : l'écran de la session refait à ce mode, l'image relancée.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionSetMode(_: Env, _: JClass, h: jlong, width: jint, height: jint, refresh: jint) {
    kybernow_core::ffi_guard!({
        if let (Some(h), true) = (handle(h), width > 0 && height > 0 && refresh > 0) {
            h.session.set_mode(kybernow_core::console::Mode { width: width as u32, height: height as u32, refresh: refresh as u32 });
        }
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionSetDirect(_: Env, _: JClass, h: jlong, on: jboolean) {
    kybernow_core::ffi_guard!({
        if let Some(h) = handle(h) {
            h.session.set_direct(on != 0);
        }
    })
}

/// L'écran de l'appareil gagne ou perd le HDR (téléviseur qui coupe le HDR,
/// sortie HDMI changée), ou ses valeurs changent. `luminance_json` :
/// `{max, full_frame, min, sdr_white}` en nits (nul : par défaut). L'image
/// repasse en SDR, puis en HDR quand l'écran le redevient, sans message.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionScreenHdrChanged(
    mut env: Env,
    _: JClass,
    h: jlong,
    hdr: jboolean,
    luminance_json: JString,
) {
    kybernow_core::ffi_guard!({
        let Some(h) = handle(h) else { return };
        let json = optional(&mut env, &luminance_json);
        let luminance = crate::hdr::luminance(json.as_deref());
        h.shared.set_luminance(if hdr != 0 { luminance } else { None });
        h.session.screen_hdr_changed(0, hdr != 0, luminance);
    })
}

/// Un écran au moins a été en HDR pendant la session (« HDR » de la dernière session).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionHdrUsed(_: Env, _: JClass, h: jlong) -> jboolean {
    kybernow_core::ffi_guard!({
        jbool(handle(h).is_some_and(|h| h.session.hdr_used()))
    })
}

/// La ligne « Débit visé » des Statistiques (valeurs 22 à 24 de `onSecond` :
/// débit demandé et du profil en bit/s, raison), dans la langue de l'app ;
/// `null` pour une raison inconnue.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_targetBitrateText(mut env: Env, _: JClass, bitrate: jlong, profile: jlong, reason: jint) -> jstring {
    kybernow_core::ffi_guard!(null => {
        use kybernow_core::adaptive::{TargetBitrate, TargetReason};
        let clamp = |v: jlong| v.clamp(0, u32::MAX as jlong) as u32;
        match TargetReason::from_code(reason.max(0) as u32) {
            Some(reason) => give(&mut env, &TargetBitrate { bitrate: clamp(bitrate), profile: clamp(profile), reason }.text(i18n::current())),
            None => std::ptr::null_mut(),
        }
    })
}

/// Le libellé de la ligne : « Débit visé » / “Target bitrate”.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_targetBitrateLabel(mut env: Env, _: JClass) -> jstring {
    kybernow_core::ffi_guard!(null => {
        give(&mut env, &kybernow_core::adaptive::TargetBitrate::label(i18n::current()))
    })
}

/// La puce « HDR » de l'accueil, la ligne de Réglages › Image et celle de la
/// barre (`profile::hdr_state`) : `{"shown", "available", "reason", "kind"}`
/// (`reason` : le texte de link-ui dans la langue de l'app). `info_json` :
/// l'info de l'ordinateur (vide : pas encore jointe) ; `settings_json` : les
/// réglages de la session (seuls `codec` et `profile` comptent) ;
/// `capabilities_json` : `{hevc, hevc444, av1, hdr}`. Nul si un JSON est illisible.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_hdrState(
    mut env: Env,
    _: JClass,
    info_json: JString,
    settings_json: JString,
    capabilities_json: JString,
    screen_hdr: jboolean,
) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let (info, settings, caps) = (string(&mut env, &info_json), string(&mut env, &settings_json), string(&mut env, &capabilities_json));
        match crate::hdr::state_json(&info, &settings, &caps, screen_hdr != 0) {
            Some(json) => give(&mut env, &json),
            None => std::ptr::null_mut(),
        }
    })
}

/// Latence de la session : [médiane, p95] en ms, ou nul sans mesure.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionLatency<'a>(env: Env<'a>, _: JClass, h: jlong) -> jni::objects::JDoubleArray<'a> {
    kybernow_core::ffi_guard!({
        let Some(h) = handle(h) else { return Default::default() };
        let (Some(med), p95) = h.session.latency().session() else { return Default::default() };
        let v = [med, p95.unwrap_or(med)];
        match env.new_double_array(2) {
            Ok(a) => {
                let _ = env.set_double_array_region(&a, 0, &v);
                a
            }
            Err(_) => Default::default(),
        }
    })
}

// MARK: - Entrées

fn input(h: jlong, f: impl FnOnce(&kybernow_core::input::InputPipeline)) {
    if let Some(p) = handle(h).and_then(|h| h.shared.current_input()) {
        f(&p);
    }
}

unsafe extern "C" {
    /// libkynput (Android) : code de touche Linux (evdev, `KeyEvent.getScanCode()`) → scancode Windows.
    fn kynput_keycode_evdev_to_kyber(keycode: u16, out_scancode: *mut u16) -> bool;
}

/// Scancode Windows d'un code de touche Linux ; −1 : inconnu.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_scancode(_: Env, _: JClass, evdev: jint) -> jint {
    kybernow_core::ffi_guard!(-1 => {
        let mut sc: u16 = 0;
        if evdev > 0 && evdev < 0xFFFF && unsafe { kynput_keycode_evdev_to_kyber(evdev as u16, &mut sc) } { sc as jint } else { -1 }
    })
}

/// Touche envoyée telle quelle (combinaisons des menus, rangée du clavier de l'écran).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_inputKey(_: Env, _: JClass, h: jlong, scancode: jint, pressed: jboolean) {
    kybernow_core::ffi_guard!({
        input(h, |p| p.key(scancode as u16, pressed != 0));
    })
}

/// Touche tapée sur un clavier physique : face à une Station Mac, Ctrl et ⊞
/// échangés avec « Ctrl agit comme ⌘ » (`outgoing_scancode` du cœur, qui
/// relâche chaque touche telle qu'elle est partie).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_inputKeyTyped(_: Env, _: JClass, h: jlong, scancode: jint, pressed: jboolean) {
    kybernow_core::ffi_guard!({
        let pressed = pressed != 0;
        input(h, |p| p.key(p.outgoing_scancode(scancode as u16, pressed), pressed));
    })
}

/// Avant un clic ou un cran de molette : les modificateurs de `meta`
/// (`MotionEvent.metaState`) que l'ordinateur n'a pas encore partent
/// (`press_held_modifiers` du cœur). Alt droit (AltGr) n'y est pas.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_inputModifiers(_: Env, _: JClass, h: jlong, meta: jint) {
    kybernow_core::ffi_guard!({
        // META_SHIFT_LEFT_ON, META_SHIFT_RIGHT_ON, META_CTRL_LEFT_ON, META_CTRL_RIGHT_ON, META_ALT_LEFT_ON.
        let keys = [(0x40, 0x2A), (0x80, 0x36), (0x2000, 0x1D), (0x4000, 0xE01D), (0x10, 0x38)];
        let held: Vec<u16> = keys.into_iter().filter(|(bit, _)| meta & bit != 0).map(|(_, sc)| sc).collect();
        input(h, |p| p.press_held_modifiers(&held));
    })
}

/// « Ctrl agit comme ⌘ » changé pendant la session : tout de suite, et pour
/// les chaînes d'entrées suivantes (relance, reconnexion).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_inputSetControlAsCommand(_: Env, _: JClass, h: jlong, on: jboolean) {
    kybernow_core::ffi_guard!({
        if let Some(h) = handle(h) {
            h.shared.set_control_as_command(on != 0);
        }
    })
}

/// La Station est un Mac (`keymap::station_is_mac` : son système commence par « macOS »).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_stationIsMac(mut env: Env, _: JClass, os: JString) -> jboolean {
    kybernow_core::ffi_guard!({
        jbool(keymap::station_is_mac(&string(&mut env, &os)))
    })
}

/// L'avertissement du panneau « Prêter » selon le système de la Station
/// (`os` de son info ; `lend::warning`).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_lendWarning(mut env: Env, _: JClass, os: JString) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let os = string(&mut env, &os);
        give(&mut env, &kybernow_core::lend::warning(&os, kybernow_core::i18n::current()))
    })
}

/// « Ctrl agit comme ⌘ » pour cet ordinateur (`keymap::control_as_command`) ;
/// `setting` : −1 jamais changé, 0 éteint, 1 allumé.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_controlAsCommand(mut env: Env, _: JClass, setting: jint, os: JString) -> jboolean {
    kybernow_core::ffi_guard!({
        let setting = (setting >= 0).then_some(setting != 0);
        jbool(keymap::control_as_command(setting, &string(&mut env, &os)))
    })
}

/// L'ordinateur crée les manettes de l'appareil (`Info::gamepads_available`,
/// d'après le JSON de `consoleInfo`) : vrai sans le champ (Stations d'avant).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_gamepadsAvailable(mut env: Env, _: JClass, info: JString) -> jboolean {
    kybernow_core::ffi_guard!({
        let info: kybernow_core::console::Info = serde_json::from_str(&string(&mut env, &info)).unwrap_or_default();
        jbool(info.gamepads_available())
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_inputText(mut env: Env, _: JClass, h: jlong, text: JString) {
    kybernow_core::ffi_guard!({
        let s = string(&mut env, &text);
        input(h, |p| p.type_text(&s));
    })
}

/// Pointeur tenu par l'appareil déplacé (pixels de l'écran de l'ordinateur).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_pointerMoveBy(_: Env, _: JClass, h: jlong, dx: jdouble, dy: jdouble) {
    kybernow_core::ffi_guard!({
        if let Some(h) = handle(h) {
            h.shared.pointer.move_by(dx, dy);
        }
    })
}

/// Pointeur placé à un endroit de l'écran de l'ordinateur (toucher direct).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_pointerMoveTo(_: Env, _: JClass, h: jlong, x: jdouble, y: jdouble) {
    kybernow_core::ffi_guard!({
        let Some(h) = handle(h) else { return };
        let host = h.shared.pointer.host_size();
        let (cx, cy) = h.shared.pointer.state().position().unwrap_or((host.0 / 2.0, host.1 / 2.0));
        h.shared.pointer.move_by(x - cx, y - cy);
    })
}

/// Stylet (docs/link-ui.md, « Stylet » ; docs/stylet.md) à (`x`, `y`) de
/// l'écran de l'ordinateur, état complet. `tilt` et `orientation` : axes
/// `AXIS_TILT` (0 debout, π/2 à plat) et `AXIS_ORIENTATION` (direction de la
/// pointe, 0 vers le haut, sens horaire) d'Android, en radians, lus seulement
/// si `has_tilt`. Rend `false` quand le stylet doit partir en souris
/// (Station d'avant, souris des jeux) : l'app envoie alors la position et le
/// clic gauche, comme avant.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_inputPen(
    _: Env,
    _: JClass,
    h: jlong,
    x: jdouble,
    y: jdouble,
    in_range: jboolean,
    contact: jboolean,
    pressure: jfloat,
    has_tilt: jboolean,
    tilt: jfloat,
    orientation: jfloat,
    eraser: jboolean,
    barrel: jboolean,
) -> jboolean {
    kybernow_core::ffi_guard!({
        let clamp = |v: jdouble| v.round().clamp(i16::MIN as f64, i16::MAX as f64) as i16;
        let pen = kybernow_core::input::PenInput {
            in_range: in_range != 0,
            contact: contact != 0,
            pressure: if pressure.is_finite() { pressure.clamp(0.0, 1.0) } else { 1.0 },
            // La pointe vers `orientation` : le stylet penche à l'opposé.
            // Azimut du cœur : 0 vers la droite, sens horaire, d'où + π/2.
            tilt: (has_tilt != 0 && tilt.is_finite() && orientation.is_finite()).then(|| {
                kybernow_core::input::tilt_from_altitude_azimuth(std::f32::consts::FRAC_PI_2 - tilt, orientation + std::f32::consts::FRAC_PI_2)
            }),
            rotation: None,
            eraser: eraser != 0,
            barrel: barrel != 0,
        };
        let mut sent = false;
        input(h, |p| sent = p.pen_on(None, clamp(x), clamp(y), &pen));
        jbool(sent)
    })
}

/// Souris relative (jeux, pointeur capturé).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_inputMouseMove(_: Env, _: JClass, h: jlong, dx: jint, dy: jint) {
    kybernow_core::ffi_guard!({
        let clamp = |v: jint| v.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
        input(h, |p| p.mouse_move(clamp(dx), clamp(dy)));
    })
}

/// `button` : 0 gauche, 1 droit, 2 milieu, 3 précédent, 4 suivant.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_inputMouseButton(_: Env, _: JClass, h: jlong, button: jint, pressed: jboolean) {
    kybernow_core::ffi_guard!({
        let b = match button {
            1 => MouseButtonType::Right,
            2 => MouseButtonType::Middle,
            3 => MouseButtonType::Side,
            4 => MouseButtonType::Extra,
            _ => MouseButtonType::Left,
        };
        input(h, |p| p.mouse_button(b, pressed != 0));
    })
}

/// Molette, en crans (positif : vers le bas, vers la droite).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_inputWheel(_: Env, _: JClass, h: jlong, dx: jfloat, dy: jfloat) {
    kybernow_core::ffi_guard!({
        input(h, |p| p.wheel(dx, dy));
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_inputSetRelative(_: Env, _: JClass, h: jlong, on: jboolean) {
    kybernow_core::ffi_guard!({
        input(h, |p| p.set_relative(on != 0));
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_inputReleaseAll(_: Env, _: JClass, h: jlong) {
    kybernow_core::ffi_guard!({
        input(h, |p| p.release_all());
    })
}

/// Souris relative voulue (règles Auto / Bureau / Jeu, sans exiger le pointeur
/// caché de l'ordinateur, comme sur l'Apple TV). `mode` : 0 Auto, 1 Bureau, 2 Jeu.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_mouseWantsRelative(
    _: Env,
    _: JClass,
    mode: jint,
    game_fullscreen: jboolean,
    remote_hidden: jboolean,
    visible_for_ms: jdouble,
    relative_active: jboolean,
) -> jboolean {
    kybernow_core::ffi_guard!({
        let mode = match mode {
            1 => MouseMode::Desktop,
            2 => MouseMode::Game,
            _ => MouseMode::Auto,
        };
        jbool(MouseModeRules { needs_hidden_pointer: false }.wants_relative(
            mode,
            game_fullscreen != 0,
            remote_hidden != 0,
            Duration::from_secs_f64(visible_for_ms.max(0.0) / 1000.0),
            relative_active != 0,
        ))
    })
}

// MARK: - Manettes

/// Boutons dans l'ordre de `PadButton::ALL` : A, B, X, Y, Back, Guide,
/// Start, stick gauche, stick droit, L1, R1, haut, bas, gauche, droite.
fn button(i: jint) -> Option<PadButton> {
    PadButton::ALL.get(usize::try_from(i).ok()?).copied()
}

/// Axes dans l'ordre de `PadAxis::ALL` : gauche X, Y, droite X, Y, L2, R2.
fn axis(i: jint) -> Option<PadAxis> {
    PadAxis::ALL.get(usize::try_from(i).ok()?).copied()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_padPlug(_: Env, _: JClass, h: jlong, pad: jint, vendor: jint, product: jint) {
    kybernow_core::ffi_guard!({
        input(h, |p| p.gamepad_plug(pad as u32, u16::try_from(vendor).ok(), u16::try_from(product).ok()));
    })
}

/// La manette dessinée à l'écran : une Xbox pour les jeux, quel que soit « Manette vue par les jeux ».
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_padPlugOnScreen(_: Env, _: JClass, h: jlong, pad: jint) {
    kybernow_core::ffi_guard!({
        input(h, |p| p.gamepad_plug_on_screen(pad as u32));
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_padUnplug(_: Env, _: JClass, h: jlong, pad: jint) {
    kybernow_core::ffi_guard!({
        input(h, |p| p.gamepad_unplug(pad as u32));
    })
}

// Un stick qui bouge tout seul (docs/manettes.md). Le réglage de toute l'app, session ou non.

fn sticks(lx: jint, ly: jint, rx: jint, ry: jint) -> [i16; 6] {
    let v = |v: jint| v.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
    [v(lx), v(ly), v(rx), v(ry), 0, 0]
}

fn part(right: jboolean) -> Part {
    if right == JNI_TRUE { Part::Right } else { Part::Left }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_zonesLoad(mut env: Env, _: JClass, json: JString) {
    kybernow_core::ffi_guard!({
        let json = string(&mut env, &json);
        gamepads::global().zones().load(&json);
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_zonesJson(mut env: Env, _: JClass) -> jstring {
    kybernow_core::ffi_guard!(null => {
        give(&mut env, &gamepads::global().zones().json())
    })
}

/// `serial` : le `descriptor` d'Android, vide s'il ne vient d'aucun numéro.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_zonesPlug(mut env: Env, _: JClass, pad: jint, vendor: jint, product: jint, serial: JString) {
    kybernow_core::ffi_guard!({
        let serial = string(&mut env, &serial);
        let key = PadIdentity::new(u16::try_from(vendor).ok(), u16::try_from(product).ok(), Some(&serial));
        gamepads::global().zones().identify(pad as u32, &key);
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_zonesUnplug(_: Env, _: JClass, pad: jint) {
    kybernow_core::ffi_guard!({
        gamepads::global().zones().forget(pad as u32);
    })
}

/// Les zones d'une manette, en pour cent : gauche, et droite × 256.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_zonesOf(_: Env, _: JClass, pad: jint) -> jint {
    kybernow_core::ffi_guard!({
        let z = gamepads::global().zones().zones(pad as u32).unwrap_or_default();
        jint::from(z.left) | jint::from(z.right) << 8
    })
}

/// Les deux sticks corrigés, seize bits chacun, gauche X en bas.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_zonesCorrect(_: Env, _: JClass, pad: jint, lx: jint, ly: jint, rx: jint, ry: jint) -> jlong {
    kybernow_core::ffi_guard!({
        let out = gamepads::global().zones().zones(pad as u32).unwrap_or_default().all(&sticks(lx, ly, rx, ry));
        (0..4).fold(0, |all, i| all | jlong::from(out[i] as u16) << (16 * i))
    })
}

/// La barre, « Remettre comme avant ».
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_zonesSet(_: Env, _: JClass, pad: jint, right: jboolean, zone: jint) {
    kybernow_core::ffi_guard!({
        gamepads::global().set_zone(pad as u32, part(right), zone.clamp(0, 100) as u8);
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_stickPageOpen(_: Env, _: JClass, pad: jint) {
    kybernow_core::ffi_guard!({
        gamepads::global().page_open(pad as u32);
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_stickPageClose(_: Env, _: JClass) {
    kybernow_core::ffi_guard!({
        gamepads::global().page_close();
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_stickPageMeasure(_: Env, _: JClass, right: jboolean) {
    kybernow_core::ffi_guard!({
        gamepads::global().page_measure(part(right));
    })
}

/// `side` : 0 la liste, 1 le stick gauche, 2 le droit.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_stickPageAdjust(_: Env, _: JClass, side: jint) {
    kybernow_core::ffi_guard!({
        gamepads::global().page_adjust(match side {
            1 => Some(Part::Left),
            2 => Some(Part::Right),
            _ => None,
        });
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_stickPageCancel(_: Env, _: JClass) {
    kybernow_core::ffi_guard!({
        gamepads::global().page_cancel();
    })
}

/// Une image de la page : `pad_zone::Shown::packed`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_stickPageTick(_: Env, _: JClass, lx: jint, ly: jint, rx: jint, ry: jint) -> jint {
    kybernow_core::ffi_guard!({
        gamepads::global().page_tick(&sticks(lx, ly, rx, ry)).packed() as jint
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_padButton(_: Env, _: JClass, h: jlong, pad: jint, b: jint, pressed: jboolean) {
    kybernow_core::ffi_guard!({
        let Some(b) = button(b) else { return };
        input(h, |p| p.gamepad_button(pad as u32, b, pressed != 0));
    })
}

/// `value` : −32768 à 32767 pour les sticks (Y positif vers le bas), 0 à 32767 pour les gâchettes.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_padAxis(_: Env, _: JClass, h: jlong, pad: jint, a: jint, value: jint) {
    kybernow_core::ffi_guard!({
        let Some(a) = axis(a) else { return };
        input(h, |p| p.gamepad_axis(pad as u32, a, value.clamp(i16::MIN as i32, i16::MAX as i32) as i16));
    })
}

/// Manette rendue au jeu ou prise par le menu : sticks et gâchettes au repos.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_padAxesRest(_: Env, _: JClass, h: jlong, pad: jint) {
    kybernow_core::ffi_guard!({
        input(h, |p| p.gamepad_axes_rest(pad as u32));
    })
}

// Une manette au-delà de ses touches (docs/dualsense.md).

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_padFeatures(_: Env, _: JClass, h: jlong, pad: jint, features: jint) {
    kybernow_core::ffi_guard!({
        input(h, |p| p.gamepad_features(pad as u32, features as u32));
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_padSensor(
    _: Env,
    _: JClass,
    h: jlong,
    pad: jint,
    gyro: jboolean,
    x: jfloat,
    y: jfloat,
    z: jfloat,
    us: jlong,
) {
    kybernow_core::ffi_guard!({
        input(h, |p| p.gamepad_sensor(pad as u32, gyro != 0, [x, y, z], us as u64));
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_padBattery(_: Env, _: JClass, h: jlong, pad: jint, percent: jint, charging: jboolean) {
    kybernow_core::ffi_guard!({
        input(h, |p| p.gamepad_battery(pad as u32, percent.clamp(0, 100) as u8, charging != 0));
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_padExtrasRest(_: Env, _: JClass, h: jlong) {
    kybernow_core::ffi_guard!({
        input(h, |p| p.gamepad_extras_rest());
    })
}

/// « Manette vue par les jeux » ; clé inconnue : `auto`. Sans cet appel, `gamepad_xbox360` décide, comme avant.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_setPadView(mut env: Env, _: JClass, h: jlong, view: JString) {
    kybernow_core::ffi_guard!({
        let view = PadView::parse(&string(&mut env, &view)).unwrap_or_default();
        if let Some(h) = handle(h) {
            h.session.set_pad_view(view);
        }
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_padChoice(mut env: Env, _: JClass, h: jlong) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let ui = handle(h).map(|h| h.session.pad_choice().ui_json().to_string()).unwrap_or_else(|| "{}".into());
        give(&mut env, &ui)
    })
}

/// « Définition ramenée à {l} × {h} pour tenir dans {n} Mbit/s. »
/// (`pyrowave::Lowered::text`), les nombres de `onSecond` (18 à 21).
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_pyrowaveLoweredText(
    mut env: Env,
    _: JClass,
    width: jint,
    height: jint,
    refresh: jint,
    mbps: jint,
) -> jstring {
    kybernow_core::ffi_guard!(null => {
        let n = |v: jint| v.max(0) as u32;
        let l = kybernow_core::pyrowave::Lowered { width: n(width), height: n(height), refresh: n(refresh), mbps: n(mbps) };
        give(&mut env, &l.text(i18n::current()))
    })
}

// MARK: Agrandir l'image (docs/agrandissement.md)

/// Le choix de la personne : -1, rien ; 0, éteint ; 1, allumé.
pub fn upscale_choice(c: jint) -> Option<bool> {
    (c >= 0).then_some(c == 1)
}

/// Où retenir les profils où cet appareil n'a pas suivi. Au lancement, avant toute session.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_upscaleMemory(mut env: Env, _: JClass, path: JString) {
    kybernow_core::ffi_guard!({
        let path = string(&mut env, &path);
        crate::enlarge::install(path.into());
    })
}

/// Pour les réglages, session ouverte ou non : `{on, help, cut}` ; `help` dit
/// pourquoi il est éteint sans que la personne l'ait choisi, vide sinon.
/// `hdr` : la session sera en HDR, où l'image reste étirée ; la réponse le dit
/// (`hdr`). Nul : cette puce graphique ne sait pas agrandir.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_upscaleSetting<'a>(mut env: Env<'a>, _: JClass<'a>, choice: jint, profile: JString<'a>, battery: jboolean, hdr: jboolean) -> jstring {
    kybernow_core::ffi_guard!({
        let profile = string(&mut env, &profile);
        if !crate::enlarge_gl::Engine::able() {
            return std::ptr::null_mut();
        }
        if hdr != 0 && !crate::enlarge::tries_hdr() {
            return give(&mut env, &crate::enlarge::refused_hdr().to_string());
        }
        let (choice, battery) = (upscale_choice(choice), battery != 0);
        let slow = crate::enlarge::cuts().is_some_and(|c| c.has(&profile));
        let held = kybernow_core::enlarge::held(choice, &profile, battery, slow, kybernow_core::i18n::current());
        let json = serde_json::json!({
            "on": kybernow_core::enlarge::chosen(choice, &profile, battery, slow),
            "cut": held.as_ref().is_some_and(|h| h.cut),
            "help": held.map(|h| h.help).unwrap_or_default(),
        });
        give(&mut env, &json.to_string())
    })
}

/// La personne l'allume : la coupure retenue pour ce profil s'efface.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_upscaleForgive(mut env: Env, _: JClass, profile: JString) {
    kybernow_core::ffi_guard!({
        let profile = string(&mut env, &profile);
        if let Some(c) = crate::enlarge::cuts() {
            c.forgive(&profile);
        }
    })
}

/// Une image de `w` × `h` montrée dans `to_w` × `to_h` pixels vaut-elle d'être agrandie ?
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_upscaleWorth(_: Env, _: JClass, w: jint, h: jint, to_w: jint, to_h: jint) -> jboolean {
    let n = |v: jint| v.max(0) as u32;
    kybernow_core::rules::upscale::worth((n(w), n(h)), (n(to_w), n(to_h))) as jboolean
}

/// Pourquoi il n'y a rien à agrandir de `w` × `h` à `to_w` × `to_h` pixels.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_upscaleNothing(mut env: Env, _: JClass, w: jint, h: jint, to_w: jint, to_h: jint) -> jstring {
    kybernow_core::ffi_guard!({
        let n = |v: jint| v.max(0) as u32;
        give(&mut env, &crate::enlarge::nothing((n(w), n(h)), (n(to_w), n(to_h))))
    })
}

/// Les réglages de l'ordinateur, au départ puis à chaque changement ; le même
/// redonné ne fait rien. `again` : la personne vient de l'allumer.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionSetUpscale(mut env: Env, _: JClass, h: jlong, choice: jint, profile: JString, sharpness: jint, battery: jboolean, again: jboolean) {
    kybernow_core::ffi_guard!({
        let Some(h) = handle(h) else { return };
        let profile = string(&mut env, &profile);
        let rule = &h.shared.enlarged.rule;
        rule.set(upscale_choice(choice), &profile, sharpness.clamp(0, 100) as u8, battery != 0);
        if again != 0 {
            rule.again();
        }
    })
}

/// L'image occupe `w` × `h` pixels de l'écran, sans les bandes noires.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionSetPicture(_: Env, _: JClass, h: jlong, w: jint, height: jint) {
    kybernow_core::ffi_guard!({
        let Some(h) = handle(h) else { return };
        h.shared.enlarged.set_size(w.max(0) as u32, height.max(0) as u32);
    })
}

/// Ce que le panneau Image en montre : `{on, help, cut, worth}` ; nul : ne pas proposer le réglage.
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_leslignesclaires_kybernow_core_Native_sessionUpscale<'a>(mut env: Env<'a>, _: JClass<'a>, h: jlong) -> jstring {
    kybernow_core::ffi_guard!({
        match handle(h).and_then(|h| h.shared.enlarge_view()) {
            Some(v) => give(&mut env, &v.to_string()),
            None => std::ptr::null_mut(),
        }
    })
}
