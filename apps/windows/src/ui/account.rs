//! Comptes KyberNow côté Windows (docs/comptes.md, lot 3 ; textes de
//! docs/link-ui.md « Comptes KyberNow »).
//!
//! - **Connexion** (« Se connecter à un compte KyberNow », « Ajouter un
//!   compte », « Changer de compte ») : `account_sign_in` ouvre la page de
//!   connexion du relais dans une fenêtre WebView2 de l'app (étiquette
//!   `compte`, [`open_sign_in`] ; le mot de passe, la double authentification
//!   et le SSO s'y font, jamais dans l'interface de l'app) et garde la demande
//!   en mémoire ; le relais revient à `kybernow://compte?code=…&etat=…` : la
//!   fenêtre arrête cette navigation et se ferme d'elle-même, comme
//!   `ASWebAuthenticationSession` sur Mac (ouverte dans le navigateur, la page
//!   de retour ne pouvait pas fermer l'onglet, retour du 03/12/2026). Une
//!   passkey et Google passent au navigateur par défaut
//!   (`accounts::sign_in_navigation`) : le retour y arrive alors par le lien
//!   inscrit par l'app (`shell::register`), passé à l'app ouverte
//!   (`instance.rs`). [`callback`] échange le code contre la session
//!   d'appareil (`account::finish_sign_in`, sur un fil) et le dit par
//!   l'événement `account-sign-in`. Fenêtre fermée sans retour : annulée.
//! - **Comptes gardés** : chacun entier dans le gestionnaire d'identification
//!   (`store::save_account`, une cible par compte), lus une fois au lancement ;
//!   plusieurs comptes, sur plusieurs relais.
//! - **Ordinateurs des comptes** : relevés au lancement, au retour de la
//!   fenêtre (30 s au plus souvent) et après une connexion ([`sync`]) ; la
//!   liste entière est gardée dans `accounts.json` (empreintes d'Admin
//!   retenues), et ceux qui ne sont pas déjà appairés sur ce PC rejoignent
//!   `computers.json` avec `account` (un ordinateur une seule fois,
//!   `account::merge`) : mêmes cartes, mêmes réglages, même menu de l'icône.
//!   Admin y est appelé avec le jeton d'accès du relais (`Console::account`,
//!   un `StationAccess` gardé par ordinateur : un jeton toutes les 4 minutes,
//!   pas à chaque relevé), sur le réseau quand la découverte le trouve (même
//!   empreinte d'Admin), par le relais sinon.
//! - **Refus** : session d'appareil fermée (`AccountError::SignedOut`), le
//!   compte est oublié et l'accueil le dit (`account-signed-out`) ; ordinateur
//!   retiré du compte (`UnknownComputer`), il quitte l'accueil.
//! - **Se déconnecter** : `account::sign_out`, puis le compte est oublié même
//!   sans réponse du relais ; ses ordinateurs quittent l'accueil, les appairés
//!   restent.
//! - **Changer de compte** ([`switch`]) : se déconnecter sans confirmation,
//!   puis la connexion sur le même relais par `account::sign_in_switching`.
//! - **Dernier relais** (docs/relais-prive-et-sso.md, 5) : le relais de chaque
//!   connexion réussie est retenu dans `app.json` ([`remember_relay`]) ; sans
//!   compte, l'accueil le lit par `welcome_state` (`WelcomeView::last_relay`)
//!   et « Connecter un compte » devient « Se connecter à {relais} ».
//! - **« Un autre relais… »** vérifié pendant la frappe : [`account_probe`]
//!   (`account::probe` du cœur).
//! - **Clé de cet appareil** (relais à appareils approuvés,
//!   docs/relais-prive-et-sso.md, 3) : réglée au lancement ([`init_device_key`],
//!   graine gardée par `store::device_seed`) ; « Code de cet appareil » dans
//!   les réglages ([`account_device_code`]) ; « Demander l'accès » sur un relais
//!   sans comptes ([`account_request_access`], puis [`account_access_status`]
//!   relu par l'interface toutes les 5 s, 10 minutes au plus).
//!
//! Les appels au relais sont bloquants (8 s au plus chacun) : sur les fils de
//! Tauri (`#[tauri::command(async)]`) ou sur un fil à part, jamais sur celui de
//! la fenêtre. Ce qui se teste sans Windows est dans `accounts.rs`.

use crate::sync::Locked;
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;

use kybernow_core::account::{self, AccessParams, Account, AccountComputer, AccountError, Paired, SignIn, StationAccess};
use kybernow_core::console::ConsoleError;
use kybernow_core::relay::{RelayError, RelayInfo};
use kybernow_core::session::Route;

use super::*;
use crate::accounts::{self as rules, AccountView, SignInNavigation, SignInOutcome};
use crate::discovery::Found;

/// Les comptes connectés, lus une fois dans le gestionnaire d'identification
/// (`None` : pas encore lus).
static ACCOUNTS: Mutex<Option<Vec<Account>>> = Mutex::new(None);
/// Les jetons d'accès, par compte et par Station (`<compte>#<station>`) : un
/// jeton sert 4 minutes à tous les appels de l'accueil vers cet ordinateur.
static ACCESS: Mutex<Option<HashMap<String, Arc<StationAccess>>>> = Mutex::new(None);
/// La connexion en cours (en mémoire : une app relancée entre-temps écarte
/// le retour, il suffit de recommencer).
static SIGNING: Mutex<Option<SignIn>> = Mutex::new(None);
/// « Annuler » compte aussi pendant l'échange final, quand `SIGNING` est déjà vide.
static CANCELS: rules::Cancels = rules::Cancels::new();
/// La fenêtre de connexion au compte (WebView2, page du relais).
const SIGN_IN_WINDOW: &str = "compte";
/// La fenêtre de connexion se ferme parce que la connexion a abouti ou passe
/// au navigateur : sa fermeture n'annule rien.
static SIGN_IN_HANDED: AtomicBool = AtomicBool::new(false);
/// Un relevé à la fois ; le dernier, pour ne pas relever à chaque retour de la fenêtre.
static SYNCING: AtomicBool = AtomicBool::new(false);
static LAST_SYNC: Mutex<Option<Instant>> = Mutex::new(None);
/// Au retour de la fenêtre, un relevé au plus toutes les 30 s.
const SYNC_EVERY: Duration = Duration::from_secs(30);

// MARK: - Comptes gardés

/// Les comptes connectés sur ce PC (le gestionnaire d'identification, lu une fois).
pub fn list() -> Vec<Account> {
    ACCOUNTS.locked().get_or_insert_with(store::accounts).clone()
}

fn account_of(key: &str) -> Option<Account> {
    list().into_iter().find(|a| a.key() == key)
}

/// Ce que l'interface montre des comptes (réglages de l'app, « Comptes »).
fn views() -> Vec<AccountView> {
    list().iter().map(AccountView::of).collect()
}

fn emit_accounts(app: &AppHandle) {
    let _ = app.emit_to("main", "accounts", views());
}

/// Le jeton d'accès de ce compte pour cette Station, gardé d'un appel à l'autre.
fn access(account: &Account, station: &str) -> Arc<StationAccess> {
    let key = format!("{}#{station}", account.key());
    let mut cache = ACCESS.locked();
    let cache = cache.get_or_insert_with(HashMap::new);
    // Un compte reconnecté a un autre jeton d'appareil : un `StationAccess` neuf.
    if let Some(a) = cache.get(&key).filter(|a| a.account().token == account.token) {
        return a.clone();
    }
    let a = StationAccess::new(AccessParams { account: account.clone(), station: station.to_string() });
    cache.insert(key, a.clone());
    a
}

/// Oublie le compte : gestionnaire d'identification, mémoire, jetons d'accès,
/// et ses ordinateurs à l'accueil (les appairés restent). `told` : la session
/// de l'appareil a été fermée ailleurs, l'accueil le dit.
fn forget(app: &AppHandle, key: &str, told: bool) {
    store::delete_account(key);
    super::synced::forget_account(key);
    if let Some(list) = ACCOUNTS.locked().as_mut() {
        list.retain(|a| a.key() != key);
    }
    if let Some(cache) = ACCESS.locked().as_mut() {
        cache.retain(|k, _| !k.starts_with(&format!("{key}#")));
    }
    log::info!("comptes : {key} oublié{}", if told { " (session de l'appareil fermée)" } else { "" });
    let rest = app.state::<UiState>().with_store(|s| s.account_computers.iter().filter(|c| c.account != key).cloned().collect());
    apply(app, rest);
    if told {
        let _ = app.emit_to("main", "account-signed-out", AccountError::SignedOut.text(i18n::lang()));
    }
}

// MARK: - Connexion

/// « Se connecter à un compte KyberNow » (accueil, relais public) et « Ajouter
/// un compte » (réglages de l'app, le relais choisi, ou « Un autre relais… »
/// tapé) : la page de connexion du relais s'ouvre dans la fenêtre de
/// connexion, l'app attend son retour (`kybernow://compte?…`, [`callback`]).
/// Refus : « Adresse du relais illisible. », ou l'ouverture du navigateur
/// (fenêtre impossible).
#[tauri::command(async)]
pub fn account_sign_in(app: AppHandle, relay: Option<String>) -> Result<(), String> {
    let lang = i18n::lang();
    let relay = account::normalize_relay(relay.as_deref().unwrap_or_default()).map_err(|e| e.text(lang))?;
    let s = account::sign_in(&relay, &system::device_info().name).map_err(|e| e.text(lang))?;
    open_sign_in(&app, s)
}

/// La page de connexion du relais s'ouvre dans la fenêtre de connexion
/// (WebView2, dans l'app) ; l'app attend son retour ([`callback`]). Déjà
/// ouverte (une connexion recommencée) : elle charge la nouvelle page et
/// passe devant. Sans fenêtre possible : le navigateur par défaut, comme avant.
fn open_sign_in(app: &AppHandle, s: SignIn) -> Result<(), String> {
    let label = account::relay_label(&s.relay);
    let url = s.url.clone();
    *SIGNING.locked() = Some(s);
    SIGN_IN_HANDED.store(false, std::sync::atomic::Ordering::SeqCst);
    let Ok(parsed) = url.parse::<tauri::Url>() else {
        return to_browser(&url, &label, "adresse illisible pour la fenêtre");
    };
    if let Some(w) = app.get_webview_window(SIGN_IN_WINDOW) {
        let _ = w.navigate(parsed);
        let _ = w.unminimize();
        let _ = w.set_focus();
        log::info!("comptes : connexion recommencée dans sa fenêtre ({label})");
        return Ok(());
    }
    let nav_app = app.clone();
    let built = WebviewWindowBuilder::new(app, SIGN_IN_WINDOW, WebviewUrl::External(parsed))
        .title(t("account.window_title", &[("relay", &label)]))
        .inner_size(520.0, 720.0)
        .min_inner_size(400.0, 500.0)
        .center()
        // Rien de gardé une fois fermée : ni cookie du relais ni du fournisseur SSO
        // (comme `ASWebAuthenticationSession` en session éphémère sur Mac).
        .incognito(true)
        .initialization_script(rules::SIGN_IN_SCRIPT)
        .on_navigation(move |u| sign_in_navigation(&nav_app, u.as_str()))
        .build();
    match built {
        Ok(w) => {
            let app = app.clone();
            w.on_window_event(move |e| {
                if matches!(e, tauri::WindowEvent::Destroyed) {
                    sign_in_window_closed(&app);
                }
            });
            log::info!("comptes : connexion ouverte dans sa fenêtre ({label})");
            Ok(())
        }
        Err(e) => to_browser(&url, &label, &e.to_string()),
    }
}

/// La connexion dans le navigateur par défaut : l'app attend le même retour,
/// par le lien `kybernow://` de Windows.
fn to_browser(url: &str, label: &str, why: &str) -> Result<(), String> {
    shell::open_url(url)?;
    log::info!("comptes : connexion ouverte dans le navigateur ({label} ; {why})");
    Ok(())
}

/// Une navigation de la fenêtre de connexion (`accounts::sign_in_navigation`) :
/// `true` la laisse se faire. Le retour du relais et le passage au navigateur
/// ferment la fenêtre (après coup : pas depuis la navigation elle-même).
fn sign_in_navigation(app: &AppHandle, url: &str) -> bool {
    match rules::sign_in_navigation(url) {
        SignInNavigation::Allow => true,
        SignInNavigation::Callback => {
            SIGN_IN_HANDED.store(true, std::sync::atomic::Ordering::SeqCst);
            callback(app, url);
            false
        }
        SignInNavigation::Browser => {
            SIGN_IN_HANDED.store(true, std::sync::atomic::Ordering::SeqCst);
            // La page de connexion depuis le début : celle de la fenêtre tient à
            // ses cookies, que le navigateur n'a pas ; la demande reste la même.
            let page = SIGNING.locked().as_ref().map(|s| (s.url.clone(), account::relay_label(&s.relay)));
            if let Some((page, label)) = page {
                let why = if url.starts_with("kybernow:") { "passkey" } else { "fournisseur qui refuse les fenêtres intégrées" };
                if let Err(e) = to_browser(&page, &label, why) {
                    log::warn!("comptes : navigateur pas ouvert ({e})");
                }
            }
            close_sign_in_window(app);
            false
        }
        SignInNavigation::Block => {
            log::info!("comptes : la fenêtre de connexion n'ouvre pas {}", url.split([':', '?']).next().unwrap_or_default());
            false
        }
    }
}

/// La fenêtre de connexion se ferme (si elle est là), sans rien annuler.
fn close_sign_in_window(app: &AppHandle) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(w) = a.get_webview_window(SIGN_IN_WINDOW) {
            SIGN_IN_HANDED.store(true, std::sync::atomic::Ordering::SeqCst);
            let _ = w.destroy();
        }
    });
}

/// La fenêtre de connexion est fermée : par la personne (croix, Alt+F4)
/// avant le retour, la connexion est annulée (« Connexion au compte… »
/// disparaît, rien d'autre) ; par l'app, rien.
fn sign_in_window_closed(app: &AppHandle) {
    if SIGN_IN_HANDED.swap(false, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    if SIGNING.locked().take().is_some() {
        log::info!("comptes : fenêtre de connexion fermée sans retour, connexion annulée");
        let _ = app.emit_to("main", "account-sign-in", SignInOutcome::Cancelled);
    }
}

/// « Changer de compte » (bouton du compte de l'accueil, menu de l'icône ;
/// docs/relais-prive-et-sso.md, 4) : le compte est déconnecté sans
/// confirmation (l'action dit déjà ce qu'elle fait), puis la connexion s'ouvre
/// tout de suite sur le même relais, sans reprise silencieuse
/// (`account::sign_in_switching` : le relais nomme la personne encore connectée
/// dans le navigateur et propose « Utiliser un autre compte »). L'accueil passe
/// à « Connexion au compte… » (événement `account-signing-in`).
#[tauri::command(async)]
pub fn account_switch(app: AppHandle, key: String) -> Result<(), String> {
    switch(&app, &key)
}

pub fn switch(app: &AppHandle, key: &str) -> Result<(), String> {
    let lang = i18n::lang();
    let a = account_of(key).ok_or_else(|| AccountError::SignedOut.text(lang))?;
    // La demande d'abord (adresse du relais relue) : rien n'est déconnecté si elle est refusée.
    let s = account::sign_in_switching(&a.relay, &system::device_info().name).map_err(|e| e.text(lang))?;
    log::info!("comptes : changer de compte ({})", account::relay_label(&a.relay));
    account_sign_out(app.clone(), key.to_string());
    open_sign_in(app, s)?;
    let _ = app.emit_to("main", "account-signing-in", ());
    Ok(())
}

/// « Un autre relais… » vérifié pendant la frappe (docs/relais-prive-et-sso.md,
/// 1) : ce que le relais dit de lui (`RelayProbe::to_json`, ses textes dans la
/// langue de l'app), ou le refus du cœur (« Adresse du relais illisible. »,
/// « Le relais ne répond pas. », « Ce n'est pas un relais KyberNow. »).
/// Bloquant (8 s au plus) : sur un fil de Tauri.
#[tauri::command(async)]
pub fn account_probe(relay: String) -> Result<serde_json::Value, String> {
    let lang = i18n::lang();
    account::probe(&relay).map(|p| p.to_json(lang)).map_err(|e| {
        log::info!("comptes : relais {relay:?} vérifié, refusé ({})", e.kind());
        e.text(lang)
    })
}

// MARK: - Clé de cet appareil

/// Au lancement, avant tout appel au relais : la clé de cet appareil, gardée
/// dans le gestionnaire d'identification (créée la première fois), et le nom
/// de connexion (`system::device_info().name`) ; le `hello` de chaque tunnel en
/// porte la preuve. Le journal dit le code, jamais la graine.
pub fn init_device_key() {
    let (seed, fresh) = rules::device_seed(store::device_seed());
    if fresh && !store::save_device_seed(&seed) {
        log::warn!("appareil : clé pas gardée dans le gestionnaire d'identification (un nouveau code au prochain lancement)");
    }
    if kybernow_core::relay::set_device_key_hex(&seed, &system::device_info().name) {
        let code = kybernow_core::relay::device_code().unwrap_or_default();
        log::info!("appareil : clé {} réglée (code {code})", if fresh { "nouvelle" } else { "gardée" });
    } else {
        log::error!("appareil : clé illisible, pas réglée");
    }
}

/// Réglages de l'app › Comptes, en bas : « Code de cet appareil : {code} » et
/// son aide (textes du cœur) ; `None` sans clé.
#[tauri::command(async)]
pub fn account_device_code() -> Option<rules::DeviceCodeView> {
    rules::device_code_view(i18n::lang())
}

/// « Demander l'accès » (le libellé du bouton, texte du cœur).
#[tauri::command(async)]
pub fn account_access_label() -> String {
    account::request_access_label(i18n::lang())
}

/// « Demander l'accès » à un relais sans comptes à appareils approuvés :
/// `{relay, code, status, text}` (« En attente de l'accord du gestionnaire…
/// Code de l'appareil : {code}. »), ou le refus du cœur. Bloquant (8 s au plus).
#[tauri::command(async)]
pub fn account_request_access(relay: String) -> Result<serde_json::Value, String> {
    let lang = i18n::lang();
    match account::request_access(&relay) {
        Ok(r) => {
            log::info!("appareil : accès demandé à {} ({}, code {})", account::relay_label(&r.relay), r.status, r.code);
            Ok(r.to_json(lang))
        }
        Err(e) => {
            log::info!("appareil : accès à {relay:?} pas demandé ({})", e.kind());
            Err(e.text(lang))
        }
    }
}

/// La décision du gestionnaire pour une demande (`pending`, `accepted`,
/// `denied`) et son texte ; relue par l'interface toutes les 5 s, 10 minutes
/// au plus, tant que les réglages sont ouverts.
#[tauri::command(async)]
pub fn account_access_status(request: account::AccessRequest) -> Result<serde_json::Value, String> {
    let lang = i18n::lang();
    let r = account::access_status(&request).map_err(|e| e.text(lang))?;
    if r.status != request.status {
        log::info!("appareil : accès à {} : {}", account::relay_label(&r.relay), r.status);
    }
    Ok(r.to_json(lang))
}

/// « Vérification… », le temps de [`account_probe`] (texte du cœur).
#[tauri::command(async)]
pub fn account_probe_checking() -> String {
    account::probe_checking_text(i18n::lang())
}

/// « Annuler » pendant « Connexion au compte… » (la page fermée sans revenir) :
/// un retour arrivé ensuite est écarté, la fenêtre de connexion se ferme.
#[tauri::command(async)]
pub fn account_sign_in_cancel(app: AppHandle) {
    CANCELS.cancel();
    *SIGNING.locked() = None;
    close_sign_in_window(&app);
}

/// Le relais revient à `kybernow://compte?code=…&etat=…` (ou `?erreur=annule`) :
/// le code est échangé contre la session d'appareil, sur un fil (8 s au plus).
/// Connecté : le compte est gardé, ses ordinateurs relevés, et l'accueil dit
/// « Connecté à {compte}. » ; « Annuler » sur la page : rien.
pub fn callback(app: &AppHandle, url: &str) {
    // Arrivé par le lien de Windows (navigateur, ou une fenêtre qui ne l'aurait
    // pas arrêté) : la fenêtre de connexion n'a plus rien à faire.
    close_sign_in_window(app);
    // Lu avant de vider `SIGNING` : un « Annuler » entre les deux compte aussi.
    let turn = CANCELS.turn();
    let Some(sign_in) = SIGNING.locked().take() else {
        log::warn!("comptes : retour de la page de connexion sans connexion en cours, écarté");
        return;
    };
    let (app, url) = (app.clone(), url.to_string());
    std::thread::spawn(move || {
        let lang = i18n::lang();
        let r = account::finish_sign_in(&sign_in, &url);
        // Annulée pendant l'échange : la session d'appareil ouverte entre-temps se referme, rien n'est gardé ni dit.
        if CANCELS.since(turn) {
            log::info!("comptes : connexion annulée pendant l'échange");
            if let Ok(a) = &r
                && let Err(e) = account::sign_out(a)
            {
                log::warn!("comptes : session d'appareil pas refermée ({})", e.kind());
            }
            return;
        }
        let outcome = match &r {
            Ok(a) if store::save_account(a) => {
                remember_relay(&app, &a.relay);
                keep(&app, a.clone());
                SignInOutcome::of(&r, lang)
            }
            // Pas gardé : la session d'appareil ne servirait qu'à ce lancement.
            Ok(_) => SignInOutcome::Failed { message: t("errors.password_store", &[]) },
            Err(AccountError::Cancelled) => {
                log::info!("comptes : connexion annulée sur la page du relais");
                SignInOutcome::Cancelled
            }
            Err(e) => {
                log::info!("comptes : connexion refusée ({})", e.kind());
                // Le retour d'une demande plus ancienne (autre `etat`) : celle en cours attend toujours le sien.
                if *e == AccountError::BadCode {
                    SIGNING.locked().get_or_insert(sign_in);
                }
                SignInOutcome::of(&r, lang)
            }
        };
        let signed_in = matches!(outcome, SignInOutcome::SignedIn { .. });
        let _ = app.emit_to("main", "account-sign-in", outcome);
        if signed_in {
            sync(&app);
        }
    });
}

/// « Dernier relais » (docs/relais-prive-et-sso.md, 5) : le relais du compte
/// qui vient de se connecter, gardé dans `app.json` (`Prefs::last_relay`, sur
/// ce PC seulement, jamais synchronisé), quel que soit le relais : sur
/// share.kybernow.app, il remplace l'autre et le bouton redevient « Connecter
/// un compte ». Écrit avant que l'accueil ne relise son état (`accounts`).
fn remember_relay(app: &AppHandle, relay: &str) {
    let changed = update_prefs(&app.state::<UiState>(), |p| {
        let changed = p.last_relay.as_deref() != Some(relay);
        p.last_relay = Some(relay.to_string());
        changed
    });
    if changed {
        log::info!("comptes : relais retenu pour la prochaine connexion ({})", account::relay_label(relay));
    }
}

/// Un compte connecté : il remplace le même compte déjà là (son ancienne
/// session d'appareil est fermée chez le relais, sans attendre).
fn keep(app: &AppHandle, a: Account) {
    let old = {
        let mut guard = ACCOUNTS.locked();
        let list = guard.get_or_insert_with(store::accounts);
        let old = list.iter().position(|o| o.key() == a.key()).map(|i| list.remove(i));
        list.push(a.clone());
        list.sort_by_key(|x| x.key());
        old
    };
    if let Some(old) = old.filter(|o| o.token != a.token) {
        std::thread::spawn(move || {
            let _ = account::sign_out(&old);
        });
    }
    emit_accounts(app);
}

// MARK: - Réglages de l'app

/// Les comptes connectés (réglages de l'app, « Comptes »).
#[tauri::command(async)]
pub fn account_list() -> Vec<AccountView> {
    views()
}

/// « Gérer le compte » : la page du compte sur son relais, dans le navigateur.
#[tauri::command(async)]
pub fn account_manage(key: String) -> Result<(), String> {
    let a = account_of(&key).ok_or_else(|| AccountError::SignedOut.text(i18n::lang()))?;
    shell::open_url(&a.summary().console)
}

/// « Se déconnecter » (confirmé dans l'interface) : la session de l'appareil
/// est fermée chez le relais, puis le compte est oublié, même si le relais ne
/// répond pas. Ses ordinateurs quittent l'accueil ; les appairés restent.
#[tauri::command(async)]
pub fn account_sign_out(app: AppHandle, key: String) {
    let Some(a) = account_of(&key) else { return };
    if let Err(e) = account::sign_out(&a) {
        log::warn!("comptes : déconnexion de {key} sans réponse du relais ({}), oublié quand même", e.kind());
    }
    forget(&app, &key, false);
    emit_accounts(&app);
}

// MARK: - Ordinateurs des comptes

/// Relève les ordinateurs de chaque compte (bloquant : un appel au relais par
/// compte), les garde et met l'accueil à jour. Une session d'appareil fermée
/// oublie son compte ; un relais muet garde ce qu'on savait.
pub fn sync(app: &AppHandle) {
    if SYNCING.swap(true, Ordering::AcqRel) {
        return;
    }
    *LAST_SYNC.locked() = Some(Instant::now());
    let accounts = list();
    let known = app.state::<UiState>().with_store(|s| s.account_computers.clone());
    let fetched = accounts.iter().map(|a| (a.key(), account::computers(a))).collect();
    let (fresh, signed_out) = rules::gather(&known, fetched);
    for key in &signed_out {
        forget(app, key, true);
    }
    apply(app, fresh);
    emit_accounts(app);
    // Les réglages synchronisés, en même temps que les ordinateurs.
    super::synced::fetch_all(app);
    SYNCING.store(false, Ordering::Release);
}

/// Un relevé sur un fil : au lancement (`force`), et au retour de la fenêtre
/// (30 s au plus souvent).
pub fn sync_soon(app: &AppHandle, force: bool) {
    let recent = LAST_SYNC.locked().is_some_and(|t| t.elapsed() < SYNC_EVERY);
    if (!force && recent) || (!force && list().is_empty()) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || sync(&app));
}

/// Un ordinateur appairé tel que `account::merge` le compare.
pub(super) fn paired_of(c: &Computer) -> Paired {
    Paired { id: c.id.clone(), fingerprint: c.fingerprint.clone(), station: c.relay.as_ref().map(|r| r.id.clone()).filter(|s| !s.is_empty()) }
}

/// L'ordinateur que la découverte voit sur le réseau avec la même empreinte d'Admin.
fn seen_on_network(app: &AppHandle, fingerprint: Option<&str>) -> Option<Found> {
    let fp = fingerprint?;
    let found = app.state::<UiState>().discovery.get()?.list();
    found.into_iter().find(|f| kybernow_core::console::same_fingerprint_opt(f.fingerprint.as_deref(), Some(fp)))
}

/// La découverte voit cet ordinateur d'un compte (même empreinte d'Admin).
pub fn seen(app: &AppHandle, c: &Computer) -> bool {
    seen_on_network(app, c.fingerprint.as_deref()).is_some()
}

/// Admin d'un ordinateur d'un compte sur le réseau : là où la découverte le
/// voit, sinon à son adresse gardée quand Admin vient d'y répondre
/// (`answered`, dernier relevé de l'accueil, [`reach`] compris) ; `None` :
/// par le relais seulement.
fn network_address(found: Option<Found>, answered: bool, c: &Computer) -> Option<(String, u16)> {
    match found {
        Some(f) => Some((f.host, f.port)),
        None if answered && !c.host.is_empty() && c.port != 0 => Some((c.host.clone(), c.port)),
        None => None,
    }
}

/// L'adresse gardée d'un ordinateur d'un compte, sous la forme d'une adresse
/// d'Admin (`https://hôte:port`) : la dernière où il a répondu sur le réseau
/// (découverte ou [`reach`]), écrite avec lui dans `computers.json`, sur ce PC
/// seulement.
fn remembered(c: &Computer) -> Option<String> {
    (!c.host.is_empty() && c.port != 0).then(|| account::lan::remembered_url(&c.host, c.port))
}

/// Un ordinateur d'un compte que la découverte ne voit pas, ou ne résout pas
/// (docs/comptes.md, « Sur le réseau ou « Hors de chez vous » ») : ses
/// adresses locales connues (la gardée, puis `admin_lan` du relais) essayées
/// avec l'empreinte d'Admin épinglée, 1,5 s au plus. La première qui répond
/// devient son adresse (gardée) ; rend l'ordinateur à jour, ou `None` si
/// aucune ne répond. Bloquant : l'appelant demande en même temps la présence
/// chez le relais (`ui::refresh`).
pub fn reach(app: &AppHandle, c: &Computer) -> Option<Computer> {
    let ac = c.account.as_ref()?;
    let found = account::lan::reach_computer(ac, c.fingerprint.as_deref(), remembered(c).as_deref())?;
    if found.host == c.host && found.port == c.port {
        return Some(c.clone());
    }
    log::info!("comptes : {} joint sur le réseau à une adresse connue ({})", c.name, found.url());
    app.state::<UiState>().with_store(|s| {
        let m = s.get_mut(&c.id)?;
        m.host = found.host.clone();
        m.port = found.port;
        let updated = m.clone();
        s.save();
        Some(updated)
    })
}

/// Ce que le compte dit de l'ordinateur, sur son entrée de l'accueil : le nom
/// (sauf s'il a été renommé ici), l'empreinte, la route par le relais du compte.
fn update_entry(c: &mut Computer, ac: &AccountComputer) {
    let renamed = c.account.as_ref().is_some_and(|old| old.name != c.name);
    if !renamed && !ac.name.trim().is_empty() {
        c.name = ac.name.trim().to_string();
    }
    if ac.admin_fp.is_some() {
        c.fingerprint = ac.admin_fp.clone();
    }
    // La route par le relais du compte (`relais::route_of`, présence « Hors de chez vous »).
    c.relay = Some(RelayInfo { server: ac.relay.clone(), id: ac.station.clone(), remote_access: true });
    c.account = Some(ac.clone());
}

fn new_entry(id: String, ac: &AccountComputer) -> Computer {
    let mut c = Computer {
        id,
        name: if ac.name.trim().is_empty() { ac.station.clone() } else { ac.name.trim().to_string() },
        host: String::new(),
        port: 0,
        user: String::new(),
        fingerprint: ac.admin_fp.clone(),
        os: String::new(),
        gpu: None,
        settings: Settings::default(),
        last: None,
        by_code: false,
        wake: Vec::new(),
        station_notified: None,
        camera_offered: false,
        station_offer: Default::default(),
        button_at: None,
        arrivals: 0,
        relay: None,
        account: None,
        auto: None,
        encoder_max: None,
    };
    update_entry(&mut c, ac);
    c
}

/// La nouvelle liste des ordinateurs des comptes : gardée (`accounts.json`), et
/// l'accueil suit — un ordinateur déjà appairé n'est pas ajouté une seconde
/// fois, un ordinateur qui n'est plus à un compte part (sauf pendant sa
/// session : au relevé suivant).
fn apply(app: &AppHandle, fresh: Vec<AccountComputer>) {
    let state = app.state::<UiState>();
    let keys: Vec<String> = list().iter().map(|a| a.key()).collect();
    // Un compte oublié pendant le relevé ne revient pas.
    let fresh: Vec<AccountComputer> = fresh.into_iter().filter(|c| keys.contains(&c.account)).collect();
    let in_session = state.session_ids();
    let before = state.with_store(|s| super::near::prints(&s.computers));
    let removed: Vec<String> = state.with_store(|s| {
        s.account_computers = fresh.clone();
        s.save_account_computers();
        let paired: Vec<Paired> = s.computers.iter().filter(|c| c.account.is_none()).map(paired_of).collect();
        let merged = account::merge(&paired, &fresh);
        let wanted: Vec<(String, &AccountComputer)> = merged.added.iter().map(|ac| (rules::computer_id(&ac.relay, &ac.station), ac)).collect();
        let removed: Vec<String> = s
            .computers
            .iter()
            .filter(|c| c.account.is_some() && !wanted.iter().any(|(id, _)| id == &c.id) && !in_session.contains(&c.id))
            .map(|c| c.id.clone())
            .collect();
        s.computers.retain(|c| !removed.contains(&c.id));
        for (id, ac) in wanted {
            match s.computers.iter().position(|c| c.id == id) {
                Some(i) => update_entry(&mut s.computers[i], ac),
                None => s.computers.push(new_entry(id, ac)),
            }
        }
        s.save();
        removed
    });
    for id in &removed {
        state.live.locked().remove(id);
        snapshot::forget(id);
    }
    if !removed.is_empty() {
        log::info!("comptes : {} ordinateur(s) quittent l'accueil", removed.len());
    }
    super::near::forget(app, &before);
    emit_computers(app);
    poll_soon(app);
}

/// Les pastilles d'origine de l'accueil (seulement avec un compte connecté).
pub fn origins(computers: &[Computer], list_now: &[AccountComputer]) -> HashMap<String, String> {
    let accounts = list();
    if accounts.is_empty() {
        return HashMap::new();
    }
    let paired: Vec<Paired> = computers.iter().filter(|c| c.account.is_none()).map(paired_of).collect();
    let from_accounts: Vec<(String, AccountComputer)> = computers.iter().filter_map(|c| Some((c.id.clone(), c.account.clone()?))).collect();
    rules::origins(&accounts, &paired, &from_accounts, list_now, i18n::lang())
}

/// Admin d'un ordinateur d'un compte, avec le jeton d'accès du relais. Son
/// compte oublié entre-temps : sans jeton (Admin refuse, l'ordinateur part au
/// relevé suivant).
pub fn console(c: &Computer, ac: &AccountComputer) -> Console {
    match account_of(&ac.account) {
        Some(a) => Console::account(&c.host, c.port, access(&a, &ac.station), c.fingerprint.clone()),
        None => Console::new(&c.host, c.port, "", "", c.fingerprint.clone()),
    }
}

/// L'adresse sur le réseau d'un ordinateur d'un compte, d'après la découverte
/// (même empreinte d'Admin) : gardée avec lui quand elle change. Rend
/// l'ordinateur à jour, ou `None` si rien ne change.
pub fn locate(app: &AppHandle, c: &Computer) -> Option<Computer> {
    c.account.as_ref()?;
    let f = seen_on_network(app, c.fingerprint.as_deref())?;
    if f.host == c.host && f.port == c.port {
        return None;
    }
    log::info!("comptes : {} vu sur le réseau ({}:{})", c.name, f.host, f.port);
    app.state::<UiState>().with_store(|s| {
        let m = s.get_mut(&c.id)?;
        m.host = f.host.clone();
        m.port = f.port;
        let updated = m.clone();
        s.save();
        Some(updated)
    })
}

/// Un refus du relais pour un ordinateur d'un compte (jeton d'accès) : session
/// de l'appareil fermée, le compte est oublié ; ordinateur retiré du compte, il
/// quitte l'accueil. Rend vrai si l'accueil a changé.
pub fn on_error(app: &AppHandle, c: &Computer, e: &AccountError) -> bool {
    let Some(ac) = c.account.as_ref() else { return false };
    match e {
        AccountError::SignedOut => {
            forget(app, &ac.account, true);
            emit_accounts(app);
            true
        }
        AccountError::UnknownComputer => {
            log::info!("comptes : {} n'est plus au compte", c.name);
            let rest = app.state::<UiState>().with_store(|s| s.account_computers.iter().filter(|x| !(x.relay == ac.relay && x.station == ac.station)).cloned().collect());
            apply(app, rest);
            true
        }
        _ => false,
    }
}

/// Une erreur d'Admin pour un ordinateur d'un compte : [`on_error`] quand
/// c'est le jeton d'accès qui manque.
pub fn on_console_error(app: &AppHandle, c: &Computer, e: &ConsoleError) -> bool {
    match e {
        ConsoleError::Account(e) => on_error(app, c, e),
        _ => false,
    }
}

/// Ce qu'il faut pour ouvrir la session d'un ordinateur d'un compte : le
/// compte et la Station (`SessionParams::account`), son adresse et la route —
/// sur le réseau d'abord quand la découverte le voit (même empreinte d'Admin),
/// par le relais du compte sinon. Le jeton d'accès est demandé d'abord : les
/// refus du relais (session d'appareil fermée, ordinateur retiré du compte,
/// relais muet) se disent avant toute fenêtre.
pub fn session_params(app: &AppHandle, c: &Computer, ac: &AccountComputer) -> Result<(AccessParams, Route, String, u16), String> {
    let lang = i18n::lang();
    let account = account_of(&ac.account).ok_or_else(|| AccountError::SignedOut.text(lang))?;
    if let Err(e) = access(&account, &ac.station).token() {
        on_error(app, c, &e);
        return Err(e.text(lang));
    }
    let params = AccessParams::new(&account, ac);
    let found = seen_on_network(app, ac.admin_fp.as_deref().or(c.fingerprint.as_deref()));
    match network_address(found, super::answered_on_network(app, &c.id), c) {
        Some((host, port)) => Ok((params, Route::Auto(ac.route()), host, port)),
        None => {
            // Jamais vu connecté au relais : pas d'empreinte d'Admin, pas de route.
            let route = ac.route().ok_or_else(|| RelayError::StationOffline.text(lang, Some(c.name.as_str())))?;
            Ok((params, Route::Relay(route), c.host.clone(), c.port))
        }
    }
}

/// Ce qu'il faut pour « Regarder » un ordinateur d'un compte
/// (`share::watch_account`) : le jeton d'accès de son compte pour cette Station
/// et son Admin sur le réseau quand la découverte le voit (même empreinte
/// d'Admin) ; la route par le relais est celle du compte. Le jeton est demandé
/// d'abord, comme pour une session : les refus du relais se disent avant tout.
pub fn watch_params(app: &AppHandle, c: &Computer, ac: &AccountComputer) -> Result<(Arc<StationAccess>, Option<kybernow_core::share::ShareTarget>), String> {
    let lang = i18n::lang();
    let account = account_of(&ac.account).ok_or_else(|| AccountError::SignedOut.text(lang))?;
    let access = access(&account, &ac.station);
    if let Err(e) = access.token() {
        on_error(app, c, &e);
        return Err(e.text(lang));
    }
    let found = seen_on_network(app, ac.admin_fp.as_deref().or(c.fingerprint.as_deref()));
    let lan = network_address(found, super::answered_on_network(app, &c.id), c)
        .map(|(host, port)| kybernow_core::share::ShareTarget { host, port, fingerprint: ac.admin_fp.clone().or_else(|| c.fingerprint.clone()) });
    if lan.is_none() && ac.route().is_none() {
        // Jamais vu connecté au relais : pas d'empreinte d'Admin, pas de route.
        return Err(RelayError::StationOffline.text(lang, Some(c.name.as_str())));
    }
    Ok((access, lan))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn computer(host: &str, port: u16) -> Computer {
        let ac = AccountComputer { relay: "share.kybernow.app".into(), station: "abcdefghijklmnopqrstuvwxyz".into(), admin_fp: Some("sha256:aa".into()), ..Default::default() };
        let mut c = new_entry("compte-1".into(), &ac);
        c.host = host.into();
        c.port = port;
        c
    }

    /// docs/comptes.md, « Sur le réseau ou « Hors de chez vous » » : la
    /// découverte d'abord, sinon l'adresse gardée quand Admin y a répondu ;
    /// sinon le relais.
    #[test]
    fn adresse_sur_le_reseau() {
        let c = computer("192.168.1.20", 9443);
        let found = Found { id: "PC · 3f9a._kybernow._tcp.local.".into(), name: "PC".into(), host: "192.168.1.42".into(), port: 9443, fingerprint: Some("sha256:aa".into()) };
        assert_eq!(network_address(Some(found.clone()), false, &c), Some(("192.168.1.42".into(), 9443)));
        assert_eq!(network_address(Some(found), true, &c), Some(("192.168.1.42".into(), 9443)));
        assert_eq!(network_address(None, true, &c), Some(("192.168.1.20".into(), 9443)));
        assert_eq!(network_address(None, false, &c), None, "pas de réponse au dernier relevé : par le relais");
        assert_eq!(network_address(None, true, &computer("", 0)), None, "jamais vu sur le réseau");
    }

    #[test]
    fn adresse_gardee() {
        assert_eq!(remembered(&computer("192.168.1.20", 9443)).as_deref(), Some("https://192.168.1.20:9443"));
        assert_eq!(remembered(&computer("fe80::1", 9443)).as_deref(), Some("https://[fe80::1]:9443"));
        assert_eq!(remembered(&computer("", 0)), None);
    }
}
