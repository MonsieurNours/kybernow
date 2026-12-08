//! Comptes KyberNow, côté appareil (docs/comptes.md, lot 3) : ce qui appelle le cœur (`kybernow_core::account`) sur
//! des fils à part, et ce qui fait de l'accueil la somme des ordinateurs appairés et de ceux des comptes.
//!
//! - **Garde** : les comptes sont dans `Store::accounts` (le fichier de l'app, 0600 : webOS n'a pas de trousseau
//!   ouvert aux apps natives, c'est là que sont déjà les mots de passe des ordinateurs et des prêts) ; le JSON est
//!   celui d'`account::Account`, recopié par serde (`to_core`, `from_core`).
//! - **Connexion** : par un code (`tv_code`, puis `tv_wait` sur un fil, avec un `AtomicBool` pour « Retour » ; un code
//!   échu est remplacé de lui-même) ; « Un autre relais… » : le relais tapé est d'abord joint sur un fil (`probe`, 8 s
//!   au plus), ses textes du cœur.
//! - **Relais privé** (appareils approuvés, docs/relais-prive-et-sso.md, 3) : la clé de cet appareil est réglée au
//!   lancement (`set_device_key`), avant tout appel au relais ; sa graine est gardée à côté du fichier de l'app, dans
//!   `appareil.cle` (0600, comme lui : pas de trousseau ouvert aux apps natives), jamais écrite au journal.
//!   « Demander l'accès » (`request_access`) et ses relectures (`access_status`) passent par des fils.
//! - **Accueil** : `refresh` redemande les ordinateurs de chaque compte (au lancement, après une connexion, toutes les
//!   5 minutes) ; `sync` refait l'accueil (`merge` avec les appairés, pastilles `origin` / `origin_paired`) et le
//!   registre des ordinateurs des comptes (`console`, `access`), par lequel passent les sondes, la Station, le partage,
//!   le prêt et la session.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use kybernow_core::account::{self, AccessParams, Account, AccountComputer, AccountError, Paired, StationAccess};
use kybernow_core::console::Console;
use kybernow_core::relay::RelayRoute;

use super::Event;
use crate::accounts::{AccessRequestUi, RelayProbeUi, SignInFail, TvCodeUi};
use crate::app::App;
use crate::model::{Host, KnAccount, KnComputer};

/// Ce que le pilote renvoie à la boucle.
pub enum AccountEvent {
    /// Un code à afficher (et chaque code suivant, quand le précédent est échu), ou le refus du relais.
    Code { attempt: u32, result: Result<TvCodeUi, String> },
    /// La connexion a abouti, ou non.
    SignedIn { attempt: u32, result: Result<KnAccount, SignInFail> },
    /// « Un autre relais… » : ce que dit le relais tapé (`account::probe`), ou le texte du refus.
    Probe { seq: u32, result: Result<RelayProbeUi, String> },
    /// « Demander l'accès » ou sa relecture : la demande et son texte du cœur, ou le texte du refus.
    Access { attempt: u32, seq: u32, result: Result<(AccessRequestUi, String), String> },
    /// Les ordinateurs d'un compte (empreintes d'Admin déjà gardées), ou la session de l'appareil fermée.
    Computers { key: String, result: Result<Vec<KnComputer>, AccountError> },
    /// Un ordinateur d'un compte que la découverte ne trouve pas : joint à une adresse connue (`Some`), ou plus de
    /// réponse à celle-ci (`None`) ([`reach`], `Store::reached_account_host`).
    Reached { host: String, at: Option<(String, u16)> },
}

pub fn to_core(a: &KnAccount) -> Option<Account> {
    serde_json::to_value(a).ok().and_then(|v| serde_json::from_value(v).ok())
}

fn from_core(a: &Account) -> Option<KnAccount> {
    serde_json::to_value(a).ok().and_then(|v| serde_json::from_value(v).ok())
}

fn computer_to_core(c: &KnComputer) -> Option<AccountComputer> {
    serde_json::to_value(c).ok().and_then(|v| serde_json::from_value(v).ok())
}

fn computer_from_core(c: &AccountComputer) -> Option<KnComputer> {
    serde_json::to_value(c).ok().and_then(|v| serde_json::from_value(v).ok())
}

fn lang() -> kybernow_core::i18n::Lang {
    kybernow_core::i18n::current()
}

// MARK: - Connexion

/// L'attente en cours (un code, un seul à la fois) : « Retour » ou un autre relais la coupe.
static CANCEL: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

/// Coupe l'attente d'un code en cours.
pub fn cancel() {
    if let Some(c) = CANCEL.lock().unwrap().take() {
        c.store(true, Ordering::Relaxed);
    }
}

fn code_ui(c: &account::TvCode) -> TvCodeUi {
    TvCodeUi { code: c.code.clone(), url_label: c.url_label.clone(), url_complete: c.url_complete.clone(), relay: c.relay.clone(), expires_at: c.issued_at + c.expires }
}

/// Un code pour ce relais, et l'attente de son approbation (`tv_wait`) : un code échu est remplacé de lui-même, un
/// relais muet un moment ne coupe rien (le cœur redemande) ; refusé, annulé, ou approuvé : la réponse.
pub fn sign_in_by_code(attempt: u32, relay: String, device_name: String, tx: Sender<Event>) {
    cancel();
    let flag = Arc::new(AtomicBool::new(false));
    *CANCEL.lock().unwrap() = Some(flag.clone());
    std::thread::Builder::new()
        .name("account-code".into())
        .spawn(move || {
            let send = |e: AccountEvent| {
                let _ = tx.send(Event::Account(e));
            };
            // Une adresse tapée se lit d'abord (« Adresse du relais illisible. »).
            let relay = match account::normalize_relay(&relay) {
                Ok(r) => r,
                Err(e) => return send(AccountEvent::Code { attempt, result: Err(e.text(lang())) }),
            };
            loop {
                if flag.load(Ordering::Relaxed) {
                    return;
                }
                let code = match account::tv_code(&relay, &device_name) {
                    Ok(c) => c,
                    Err(e) => {
                        log::info!("comptes : pas de code ({})", e.kind());
                        return send(AccountEvent::Code { attempt, result: Err(e.text(lang())) });
                    }
                };
                send(AccountEvent::Code { attempt, result: Ok(code_ui(&code)) });
                match account::tv_wait(&code, &flag) {
                    Ok(a) => {
                        let result = from_core(&a).ok_or_else(|| SignInFail::Message(AccountError::Other("session illisible".into()).text(lang())));
                        return send(AccountEvent::SignedIn { attempt, result });
                    }
                    // Échu : un nouveau code s'affiche de lui-même.
                    Err(AccountError::Expired) => continue,
                    Err(AccountError::Cancelled) => return,
                    Err(AccountError::Denied) => return send(AccountEvent::SignedIn { attempt, result: Err(SignInFail::Denied) }),
                    Err(e) => return send(AccountEvent::SignedIn { attempt, result: Err(SignInFail::Message(e.text(lang()))) }),
                }
            }
        })
        .ok();
}

/// « Un autre relais… » : le relais tapé est joint (`account::probe`, bloquant, 8 s au plus), sur un fil ; la réponse
/// porte les textes du cœur (« Relais joint · version {version} · sans comptes », l'aide, ou le refus).
pub fn probe(seq: u32, relay: String, tx: Sender<Event>) {
    std::thread::Builder::new()
        .name("account-probe".into())
        .spawn(move || {
            let l = lang();
            let result = match account::probe(&relay) {
                Ok(p) => Ok(RelayProbeUi { accounts: p.accounts, approval: p.approval, status: p.status(l), help: p.help(l) }),
                Err(e) => {
                    log::info!("comptes : relais tapé non vérifié ({})", e.kind());
                    Err(e.text(l))
                }
            };
            let _ = tx.send(Event::Account(AccountEvent::Probe { seq, result }));
        })
        .ok();
}

// MARK: - Relais privé (appareils approuvés)

/// Le fichier de la graine de la clé de cet appareil, à côté du fichier de l'app.
const DEVICE_KEY_FILE: &str = "appareil.cle";

/// La clé de cet appareil pour les relais à appareils approuvés, à régler au lancement avant tout appel au relais : la
/// graine gardée (64 signes hexadécimaux), sinon une nouvelle (`relay::new_device_seed_hex`), gardée lisible par
/// l'utilisateur de l'app seul ; puis `relay::set_device_key_hex` avec le nom du téléviseur (celui des connexions aux
/// comptes). Le code de l'appareil va à l'interface (Réglages › Comptes). La graine n'est jamais écrite au journal.
pub fn set_device_key(app: &mut App) {
    let path = crate::model::Store::dir().join(DEVICE_KEY_FILE);
    let seed = match std::fs::read_to_string(&path) {
        Ok(s) if valid_seed(s.trim()) => s.trim().to_string(),
        // Absente, ou abîmée : une nouvelle, gardée.
        Ok(_) => new_seed(&path),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => new_seed(&path),
        // Présente mais illisible (droits) : la remplacer changerait l'identité de l'appareil ; une clé pour cette fois.
        Err(e) => {
            log::warn!("clé d'appareil : {} illisible ({e}), une clé pour cette session seulement", path.display());
            kybernow_core::relay::new_device_seed_hex()
        }
    };
    if !kybernow_core::relay::set_device_key_hex(&seed, &app.device_name()) {
        log::warn!("clé d'appareil : graine refusée par le cœur");
    }
    app.accounts.device_code = kybernow_core::relay::device_code();
}

fn valid_seed(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Une graine nouvelle, écrite par un fichier temporaire renommé, en 0600.
fn new_seed(path: &std::path::Path) -> String {
    let seed = kybernow_core::relay::new_device_seed_hex();
    let tmp = path.with_extension("cle.tmp");
    let written = {
        use std::io::Write;
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp).and_then(|mut f| {
            f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
            f.write_all(seed.as_bytes())?;
            f.sync_all()
        })
    };
    match written.and_then(|()| std::fs::rename(&tmp, path)) {
        Ok(()) => log::info!("clé d'appareil : nouvelle, gardée dans {}", path.display()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            log::warn!("clé d'appareil : pas gardée ({e}), une clé pour cette session seulement");
        }
    }
    seed
}

fn access_ui(r: &account::AccessRequest) -> AccessRequestUi {
    AccessRequestUi { relay: r.relay.clone(), code: r.code.clone(), status: r.status.clone() }
}

/// « Demander l'accès » : la demande signée par la clé de cet appareil (`account::request_access`, bloquant, 8 s au
/// plus), sur un fil ; la réponse porte le texte du cœur.
pub fn request_access(attempt: u32, seq: u32, relay: String, tx: Sender<Event>) {
    std::thread::Builder::new()
        .name("account-access".into())
        .spawn(move || {
            let l = lang();
            let result = match account::request_access(&relay) {
                Ok(r) => {
                    log::info!("comptes : accès demandé à un relais privé ({})", r.status);
                    Ok((access_ui(&r), r.text(l)))
                }
                Err(e) => {
                    log::info!("comptes : demande d'accès pas envoyée ({})", e.kind());
                    Err(e.text(l))
                }
            };
            let _ = tx.send(Event::Account(AccountEvent::Access { attempt, seq, result }));
        })
        .ok();
}

/// La demande d'accès relue (`account::access_status`), sur un fil.
pub fn access_status(attempt: u32, seq: u32, request: AccessRequestUi, tx: Sender<Event>) {
    std::thread::Builder::new()
        .name("account-access".into())
        .spawn(move || {
            let l = lang();
            let before = request.status.clone();
            let core = account::AccessRequest { relay: request.relay, code: request.code, status: request.status };
            let result = match account::access_status(&core) {
                Ok(r) => {
                    if r.status != before {
                        log::info!("comptes : demande d'accès {}", r.status);
                    }
                    Ok((access_ui(&r), r.text(l)))
                }
                Err(e) => Err(e.text(l)),
            };
            let _ = tx.send(Event::Account(AccountEvent::Access { attempt, seq, result }));
        })
        .ok();
}

/// « Se déconnecter » : la session d'appareil fermée chez le relais ; le compte est déjà oublié de l'app, même si le
/// relais ne répond pas.
pub fn sign_out(a: KnAccount) {
    let Some(a) = to_core(&a) else { return };
    std::thread::Builder::new()
        .name("account-sign-out".into())
        .spawn(move || {
            if let Err(e) = account::sign_out(&a) {
                log::info!("comptes : déconnexion sans réponse du relais ({}), compte oublié quand même", e.kind());
            }
        })
        .ok();
}

// MARK: - Ordinateurs des comptes

/// Redemande les ordinateurs de chaque compte (`GET /v1/computers`) ; les empreintes d'Admin déjà vues restent
/// (`remember_fingerprints`).
pub fn refresh(app: &App, tx: &Sender<Event>) {
    for a in &app.store.accounts {
        let Some(core) = to_core(a) else { continue };
        let key = a.key();
        let known: Vec<AccountComputer> = app.store.account_computers.iter().filter(|c| c.account == key).filter_map(computer_to_core).collect();
        let tx = tx.clone();
        std::thread::Builder::new()
            .name("account-computers".into())
            .spawn(move || {
                let result = account::computers(&core).map(|mut list| {
                    account::remember_fingerprints(&mut list, &known);
                    list.iter().filter_map(computer_from_core).collect()
                });
                if let Err(e) = &result {
                    log::info!("comptes : ordinateurs de {} non reçus ({})", core.account.id, e.kind());
                }
                let _ = tx.send(Event::Account(AccountEvent::Computers { key, result }));
            })
            .ok();
    }
}

/// Un ordinateur d'un compte, tel que le pilote le joint : le jeton d'accès (gardé 4 minutes, partagé par les sondes,
/// la Station, le partage et le prêt) et sa route par le relais du compte.
struct Entry {
    params: AccessParams,
    access: Arc<StationAccess>,
    route: Option<RelayRoute>,
    /// L'ordinateur du compte (ses `admin_lan`) et sa dernière adresse sur le réseau ([`reach`]).
    computer: AccountComputer,
    lan: String,
}

static REGISTRY: Mutex<Option<HashMap<String, Entry>>> = Mutex::new(None);

/// Refait l'accueil d'après les comptes et leurs ordinateurs gardés : un ordinateur une fois (`merge` : un appairé
/// qui est aussi dans un compte reste l'appairé, avec la pastille du compte), les pastilles (seulement avec un compte
/// connecté ; `Compte · {relais}` quand les comptes sont sur plusieurs relais), et le registre.
pub fn sync(app: &mut App) {
    let l = lang();
    let computers: Vec<AccountComputer> = app.store.account_computers.iter().filter(|c| app.store.account(&c.account).is_some()).filter_map(computer_to_core).collect();
    // Les appairés : ceux qui ne viennent pas d'un compte, avec leur empreinte et leur Station chez le relais.
    let paired: Vec<Paired> = app.store.hosts.iter().filter(|h| app.store.account_host(&h.id).is_none()).map(|h| Paired { id: h.id.clone(), fingerprint: h.fingerprint.clone(), station: h.relay.as_ref().map(|r| r.id.clone()).filter(|s| !s.is_empty()) }).collect();
    let merged = account::merge(&paired, &computers);
    let mut relays: Vec<&str> = app.store.accounts.iter().map(|a| a.relay.as_str()).collect();
    relays.sort();
    relays.dedup();
    let several = relays.len() > 1;
    let added: Vec<KnComputer> = merged.added.iter().filter_map(computer_from_core).collect();
    // Les pastilles des appairés d'abord ; celles des ordinateurs des comptes une fois leurs identifiants connus.
    let mut origins: HashMap<String, String> = HashMap::new();
    if !app.store.accounts.is_empty() {
        for p in &paired {
            let badge = match merged.linked.iter().find(|(id, _)| *id == p.id) {
                Some((_, c)) => c.origin(l, several),
                None => account::origin_paired(l),
            };
            origins.insert(p.id.clone(), badge);
        }
    }
    app.set_account_hosts(&added, HashMap::new());
    let mut registry = REGISTRY.lock().unwrap();
    let old = registry.take().unwrap_or_default();
    let mut fresh = HashMap::new();
    for link in app.store.account_hosts.clone() {
        let Some(c) = merged.added.iter().find(|c| c.relay == link.relay && c.station == link.station) else { continue };
        if !app.store.accounts.is_empty() {
            origins.insert(link.id.clone(), c.origin(l, several));
        }
        let Some(a) = app.store.account(&c.account).and_then(to_core) else { continue };
        let params = AccessParams::new(&a, c);
        // Le même compte, la même Station : le jeton gardé sert encore.
        let access = match old.get(&link.id) {
            Some(e) if e.params == params => e.access.clone(),
            _ => StationAccess::new(params.clone()),
        };
        fresh.insert(link.id.clone(), Entry { params, access, route: c.route(), computer: c.clone(), lan: link.lan.clone() });
    }
    *registry = Some(fresh);
    drop(registry);
    app.accounts.origins = origins;
    // L'adresse sur le réseau, d'après la découverte.
    locate(app);
}

/// La découverte a changé : un ordinateur d'un compte annoncé avec la même empreinte d'Admin prend son adresse.
pub fn locate(app: &mut App) {
    let found: Vec<(String, u16, Option<String>)> = app.found.iter().map(|f| (f.address.clone(), f.port, f.fingerprint.clone())).collect();
    if app.store.locate_account_hosts(&found) {
        remember_lan(app);
        app.store.save();
    }
}

/// Les adresses gardées, recopiées dans le registre ([`reach`] les lit hors de la boucle).
fn remember_lan(app: &App) {
    if let Some(r) = REGISTRY.lock().unwrap().as_mut() {
        for a in &app.store.account_hosts {
            if let Some(e) = r.get_mut(&a.id) {
                e.lan.clone_from(&a.lan);
            }
        }
    }
}

/// Un ordinateur d'un compte que la découverte ne trouve pas, ou ne résout pas (docs/comptes.md, « Sur le réseau ou
/// « Hors de chez vous » ») : ses adresses locales connues (la dernière où il a répondu, gardée sur le téléviseur, puis
/// `admin_lan` du relais) essayées avec l'empreinte d'Admin épinglée, 1,5 s au plus ; la première qui répond.
/// Bloquant : la sonde demande en même temps la présence chez le relais (`jobs::poll`).
pub fn reach(host: &Host) -> Option<(String, u16)> {
    let (computer, lan) = {
        let registry = REGISTRY.lock().unwrap();
        let e = registry.as_ref()?.get(&host.id)?;
        (e.computer.clone(), e.lan.clone())
    };
    let remembered = (!lan.is_empty()).then_some(lan);
    account::lan::reach_computer(&computer, host.fingerprint.as_deref(), remembered.as_deref()).map(|a| (a.host, a.port))
}

/// Les paramètres de session d'un ordinateur d'un compte, et sa route par le relais ; `None` : un ordinateur appairé.
pub fn access(host: &str) -> Option<(AccessParams, Option<RelayRoute>)> {
    REGISTRY.lock().unwrap().as_ref()?.get(host).map(|e| (e.params.clone(), e.route.clone()))
}

/// Regarder : le jeton d'accès d'un ordinateur d'un compte et sa route par le relais (`share::watch_account`) ;
/// `None` : un ordinateur appairé.
pub fn watch_access(host: &str) -> Option<(Arc<StationAccess>, Option<RelayRoute>)> {
    REGISTRY.lock().unwrap().as_ref()?.get(host).map(|e| (e.access.clone(), e.route.clone()))
}

/// La console d'Admin d'un ordinateur d'un compte (jeton d'accès du relais, Admin épinglé sur l'empreinte du compte),
/// sur le réseau quand la découverte l'y voit, sinon par le relais ; `None` : un ordinateur appairé.
pub fn console(host: &Host) -> Option<Console> {
    let registry = REGISTRY.lock().unwrap();
    let e = registry.as_ref()?.get(&host.id)?;
    let c = Console::account(&host.address, host.port, e.access.clone(), host.fingerprint.clone());
    Some(if host.address.is_empty() { c.with_relay(e.route.clone()) } else { c })
}

/// La console d'Admin d'un ordinateur de l'accueil, par le relais quand `relay` (« Hors de chez vous ») : celle d'un
/// compte (le relais du compte), ou celle de l'appareil appairé (le relais de sa Station).
pub fn admin(host: &Host, relay: bool) -> Console {
    if let Some(e) = REGISTRY.lock().unwrap().as_ref().and_then(|r| r.get(&host.id)) {
        let c = Console::account(&host.address, host.port, e.access.clone(), host.fingerprint.clone());
        return if relay || host.address.is_empty() { c.with_relay(e.route.clone()) } else { c };
    }
    let c = Console::new(&host.address, host.port, &host.user, &host.password, host.fingerprint.clone());
    if relay { c.with_relay(super::session::relay_route(host)) } else { c }
}

/// La console d'Admin d'un ordinateur de l'accueil : celle d'un compte, ou celle de l'appareil appairé.
pub fn console_of(host: &Host) -> Console {
    console(host).unwrap_or_else(|| Console::new(&host.address, host.port, &host.user, &host.password, host.fingerprint.clone()))
}

/// Une session qui finit sur une erreur d'un ordinateur d'un compte : la session de l'appareil fermée (le compte est
/// oublié) ou un ordinateur qui n'est plus au compte (il quitte l'accueil). Le texte de la session est celui du cœur
/// (`ConsoleError::Account`).
pub fn session_failed(app: &mut App, host: &str, error: &str) -> Vec<crate::app::Action> {
    let Some(link) = app.store.account_host(host).cloned() else { return Vec::new() };
    let l = lang();
    if error == AccountError::SignedOut.text(l) {
        return app.account_signed_out(&link.account, AccountError::SignedOut.text(l));
    }
    if error == AccountError::UnknownComputer.text(l) {
        return app.account_unknown_computer(host, AccountError::UnknownComputer.text(l));
    }
    Vec::new()
}

/// Ce que la boucle fait d'une réponse du pilote ; rend vrai quand l'accueil est à refaire (`sync`).
pub fn handle(e: AccountEvent, app: &mut App, actions: &mut Vec<crate::app::Action>) -> bool {
    match e {
        AccountEvent::Code { attempt, result } => {
            app.account_code(attempt, result);
            false
        }
        AccountEvent::SignedIn { attempt, result } => {
            actions.extend(app.account_signed_in(attempt, result));
            false
        }
        AccountEvent::Probe { seq, result } => {
            actions.extend(app.account_probed(seq, result));
            false
        }
        AccountEvent::Access { attempt, seq, result } => {
            app.account_access(attempt, seq, result);
            false
        }
        AccountEvent::Computers { key, result } => match result {
            Ok(list) => {
                app.account_computers(&key, list);
                actions.push(crate::app::Action::Save);
                true
            }
            Err(AccountError::SignedOut) => {
                actions.extend(app.account_signed_out(&key, AccountError::SignedOut.text(lang())));
                false
            }
            // Relais muet, autre refus : la liste gardée reste.
            Err(_) => false,
        },
        AccountEvent::Reached { host, at } => {
            if app.store.reached_account_host(&host, at) {
                remember_lan(app);
                actions.push(crate::app::Action::Save);
            }
            false
        }
    }
}
