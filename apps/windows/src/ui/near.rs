//! Ce PC comme écran en plus d'un autre ordinateur (docs/ecran-en-plus.md), et une session qui passe d'un appareil à l'autre
//! (« Continuer sur… », « Reprendre ici », docs/envoyer.md) : la session reçue est une session d'hôte ordinaire.
//!
//! Tant que l'app tourne, elle se présente à ceux de ses ordinateurs qui savent le faire (`kybernow_core::near::Watch`)
//! et attend : une demande à montrer, ou déjà acceptée pour toujours. Un oui échange le jeton contre un écran à la
//! taille de celui-ci, montré en plein écran par une session à part (`SessionParams::near`) : ni son, ni manettes, ni
//! barre ; « Arrêter » revient au moindre geste. Les règles sont dans `crate::near`, sans rien de Windows.

use std::collections::HashMap;

use kybernow_core::near::{Asked, Computer as Watched, Consents, DeviceInfoEq, End, Hello, Listener, Mine, NearError, News, Place, Reply, Size, Watch, What};
use kybernow_core::screens::DisplaysSetting;
use kybernow_core::session::SessionParams;

use super::*;
use crate::near::{AskView, Desk, Line, Presence, Station, Todo, opens};

/// La session de l'écran en plus : une seule à la fois, et jamais un ordinateur de la liste.
pub const ID: &str = "near";
const FILE: &str = "near.json";
/// « Une session commence » se lit avant que l'écran parte.
const LEAVE_AFTER: Duration = Duration::from_millis(1100);

#[derive(Default)]
pub struct NearState {
    desk: Mutex<Desk>,
    consents: Mutex<Option<Consents>>,
    watch: Mutex<Option<Watch>>,
    /// Les ordinateurs à qui l'app se présente, leur chemin du moment et leur console.
    known: Mutex<Vec<(Station, String, Arc<Console>)>>,
    session: Mutex<Option<Arc<Display>>>,
    /// Un relevé des ordinateurs est déjà demandé.
    due: AtomicBool,
    shown: Mutex<Option<NearView>>,
    /// Ce que la page de chaque session sait déjà.
    desks: Mutex<HashMap<String, DeskView>>,
    /// La session de Windows est verrouillée.
    locked: AtomicBool,
}

/// Ce PC, tel que l'autre ordinateur s'en sert.
pub struct Display {
    pub computer: String,
    pub name: String,
    pub place: Place,
    /// La demande, pour l'arrêter.
    ask: String,
    leaving: AtomicBool,
    /// Son image est là.
    visible: AtomicBool,
    end: Mutex<Option<End>>,
}

impl Display {
    /// « Écran de droite de {nom} ».
    pub fn title(&self) -> String {
        let key = if self.place == Place::Left { "titles.useAsDisplay.shown.0" } else { "titles.useAsDisplay.shown.1" };
        crate::screens::link(i18n::lang(), key, &[("n", &self.name)])
    }

    pub fn stop() -> String {
        crate::screens::link(i18n::lang(), "titles.useAsDisplay.stop", &[])
    }

    pub fn bar(&self) -> NearBar {
        let core = |k: &str| kybernow_core::i18n::tr(i18n::lang(), k, &[("computer", &self.name)]);
        let leaving = self.leaving.load(Ordering::Relaxed);
        NearBar { text: if leaving { core("near.leaving") } else { self.title() }, stop: Self::stop(), leaving, lost: core("near.lost_text") }
    }

    /// Ce que l'accueil dit quand ce PC n'est plus un écran.
    fn said(&self, error: Option<&str>) -> String {
        match (error, *self.end.locked()) {
            (Some(e), None) => e.to_string(),
            (_, Some(End::Session)) => kybernow_core::i18n::tr(i18n::lang(), "near.session", &[]),
            _ => crate::screens::link(i18n::lang(), "titles.useAsDisplay.fin", &[("n", &self.name)]),
        }
    }
}

/// Ce que la page posée sur l'image en dit.
#[derive(Debug, Clone, Serialize)]
pub struct NearBar {
    text: String,
    stop: String,
    /// Une session commence sur l'ordinateur : il n'y a plus rien à arrêter.
    leaving: bool,
    /// Sous « La liaison est coupée ».
    lost: String,
}

/// `near` : ce que l'accueil montre.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct NearView {
    ask: Option<AskView>,
    /// Les ordinateurs à qui proposer ce PC ; vide, la commande ne se montre pas.
    computers: Vec<String>,
    /// L'ordinateur dont on attend l'écran : l'attente se voit dès l'appui, et s'annule.
    waits: Option<String>,
    /// Change à chaque attente, même pour le même ordinateur.
    rank: u64,
    /// Les ordinateurs où un autre appareil est en session.
    there: Vec<There>,
}

/// « En session sur iPad », à l'accueil.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct There {
    id: String,
    /// L'appareil, quand on peut le dire.
    name: Option<String>,
    /// Sous le nom de l'ordinateur ; vide quand on ne peut pas dire qui.
    line: String,
    /// « Reprendre ici ».
    bring: String,
    /// On attend sa réponse.
    waiting: bool,
}

/// `near-desk` : ce que la page d'une session montre des autres appareils.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct DeskView {
    /// « Continuer sur… » se montre.
    passes: bool,
    devices: Vec<Taker>,
    /// « Demande envoyée à … ».
    going: Option<Taker>,
    /// « iPad prend la suite ».
    takes: Option<Takes>,
    help: String,
    nobody: String,
    busy: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
struct Taker {
    id: String,
    name: String,
    kind: String,
    busy: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
struct Takes {
    id: String,
    title: String,
    text: String,
}

/// Où en est une session qui passe d'un appareil à l'autre.
#[derive(Debug, Default)]
pub(super) enum Passing {
    #[default]
    No,
    /// Elle est encore à l'autre appareil.
    Coming,
    /// Elle n'est pas venue, et pourquoi.
    Held(String),
    /// Elle est partie sur cet appareil.
    Moved(String),
}

/// La page d'après : la session continue ailleurs (`to`), ou n'est pas passée ici.
#[derive(Debug, Clone, Serialize)]
pub struct Aside {
    pub to: Option<String>,
    pub title: String,
    pub text: String,
}

fn say_core(key: &str, params: &[(&str, &str)]) -> String {
    kybernow_core::i18n::tr(i18n::lang(), key, params)
}

pub(super) fn aside(p: &Passing, computer: &str) -> Option<Aside> {
    match p {
        Passing::Moved(to) => Some(Aside { to: Some(to.clone()), title: crate::screens::session(i18n::lang(), "continueOn.theSessionContinuesOn", &[("n", to)]), text: say_core("near.moved_text", &[("computer", computer)]) }),
        Passing::Held(why) => Some(Aside { to: None, title: say_core("near.on_hold", &[]), text: why.clone() }),
        Passing::No | Passing::Coming => None,
    }
}

/// `near-open` : l'écran se prépare, le bloc va au bord.
#[derive(Clone, Serialize)]
struct Opening<'a> {
    id: &'a str,
    ask: &'a str,
    computer: &'a str,
    name: &'a str,
    place: Place,
    /// La session d'un autre appareil vient ici : une connexion ordinaire.
    moves: bool,
}

/// `near-failed` : rien ne s'est ouvert ; sans texte, la personne l'a voulu.
#[derive(Clone, Serialize)]
struct Failed<'a> {
    id: &'static str,
    /// La demande dont il s'agit : une autre, en route, continue. Rien : un mot à dire seulement.
    ask: Option<&'a str>,
    computer: Option<&'a str>,
    text: Option<String>,
    /// La session n'est pas passée ici : la page qui le dit.
    aside: Option<Aside>,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn background(name: &str, f: impl FnOnce() + Send + 'static) {
    if let Err(e) = std::thread::Builder::new().name(name.into()).spawn(f) {
        log::error!("écran en plus : fil refusé ({e})");
    }
}

// MARK: - Quelqu'un regarde

fn presence(state: &UiState) -> Presence {
    Presence { locked: state.near.locked.load(Ordering::Relaxed), seen: system::home_seen(), busy: !idle(state) }
}

/// L'accueil se montre, se cache ou se réduit, Windows se verrouille : suivi jusqu'à la fin de l'app.
pub fn watch_home(app: &AppHandle, hwnd: isize) {
    use windows::Win32::System::RemoteDesktop::{NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification};
    let kept = Box::into_raw(Box::new(app.clone())) as usize;
    unsafe {
        let _ = WTSRegisterSessionNotification(hwnd_of(hwnd), NOTIFY_FOR_THIS_SESSION);
        if !windows::Win32::UI::Shell::SetWindowSubclass(hwnd_of(hwnd), Some(home_changed), 3, kept).as_bool() {
            drop(Box::from_raw(kept as *mut AppHandle));
            log::warn!("écran en plus : l'accueil caché ne se verra pas");
        }
    }
}

unsafe extern "system" fn home_changed(hwnd: windows::Win32::Foundation::HWND, msg: u32, wparam: windows::Win32::Foundation::WPARAM, lparam: windows::Win32::Foundation::LPARAM, _id: usize, app: usize) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{WM_SHOWWINDOW, WM_SIZE, WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK, WTS_SESSION_UNLOCK};
    let done = unsafe { windows::Win32::UI::Shell::DefSubclassProc(hwnd, msg, wparam, lparam) };
    let app = unsafe { &*(app as *const AppHandle) };
    match msg {
        WM_WTSSESSION_CHANGE if [WTS_SESSION_LOCK, WTS_SESSION_UNLOCK].contains(&(wparam.0 as u32)) => {
            app.state::<UiState>().near.locked.store(wparam.0 as u32 == WTS_SESSION_LOCK, Ordering::Relaxed);
            attention(app);
        }
        WM_SIZE | WM_SHOWWINDOW => attention(app),
        _ => {}
    }
    done
}

/// Plus personne ne regarde : l'écran en cours s'arrête, ce qui attendait finit, et ce PC ne se propose plus. Tout se
/// décide hors du fil de la fenêtre, une fois Windows passé.
fn attention(app: &AppHandle) {
    let app = app.clone();
    background("kybernow-near-seen", move || {
        std::thread::sleep(Duration::from_millis(50));
        let state = app.state::<UiState>();
        let here = presence(&state);
        let display = state.near.session.locked().clone();
        if display.is_some_and(|d| !here.keeps(d.visible.load(Ordering::Relaxed))) {
            end_session(&app, ID, "écran en plus : plus personne ne le regarde");
        }
        // La session qui venait n'a pas encore pris la suite : elle reste à l'autre.
        let coming: Vec<(String, bool)> = state.sessions.locked().iter().filter(|r| matches!(*r.events.passing.locked(), Passing::Coming)).map(|r| (r.id.clone(), r.events.spot.locked().shown)).collect();
        for (id, shown) in coming {
            if !here.keeps(shown) {
                end_session(&app, &id, "passage : plus personne ne le regarde");
            }
        }
        if !here.watches() {
            state.near.desk.locked().nobody();
            unbring(&app, None, false);
            abandon(&app, false);
        }
        refresh(&app);
    });
}

/// L'écran attendu ne viendra pas ; `late` : seulement si son heure est passée. Puis l'ordinateur accepté qui attendait
/// son tour.
fn abandon(app: &AppHandle, late: bool) {
    let state = app.state::<UiState>();
    let given = state.near.desk.locked().give_up(now_ms(), late);
    if let Some((computer, ask, to)) = given {
        if let Some(ask) = ask {
            give_back(app, &computer, &ask);
        }
        if late && let Some(text) = End::Expired.text(i18n::lang(), &to) {
            say(app, text);
        }
    }
    resume(app);
}

/// Plus personne n'attend cet écran : l'ordinateur l'apprend, sur un autre fil.
fn give_back(app: &AppHandle, computer: &str, ask: &str) {
    let Some((_, console)) = console_named(&app.state::<UiState>(), computer) else { return };
    let ask = ask.to_string();
    background("kybernow-near-back", move || {
        if let Err(e) = console.near_stop(&ask) {
            log::info!("écran en plus : pas rendu ({e})");
        }
    });
}

/// Une préparation est finie : au suivant, et la page suit.
fn resume(app: &AppHandle) {
    let state = app.state::<UiState>();
    let (consents, free) = (consents(&state), presence(&state).offers());
    let next = state.near.desk.locked().resume(now_ms(), &consents, free);
    if let Some(todo) = next {
        run(app, todo);
    }
    publish(app);
}

/// Un écran se prépare : il se voit tout de suite, et l'attente a une fin même si l'ordinateur disparaît.
fn prepares(app: &AppHandle, from: &Station, ask: Option<&Asked>) -> String {
    let (key, before) = app.state::<UiState>().near.desk.locked().prepares(from, ask, now_ms());
    if let Some((computer, ask)) = before {
        give_back(app, &computer, &ask);
    }
    publish(app);
    limit(app);
    key
}

fn limit(app: &AppHandle) {
    let app = app.clone();
    background("kybernow-near-wait", move || {
        std::thread::sleep(Duration::from_millis(crate::near::WAITS_MS + 500));
        unbring(&app, None, true);
        abandon(&app, true);
    });
}

/// L'ordinateur a répondu à la préparation `key`.
fn named(app: &AppHandle, key: &str, computer: &str, mine: Mine) {
    let todo = app.state::<UiState>().near.desk.locked().named(key, computer, mine, now_ms(), i18n::lang());
    match todo {
        Some(t) => run(app, t),
        None => publish(app),
    }
}

/// « Annuler » pendant l'attente : la demande s'en va aussi de l'appareil qui devait répondre.
#[tauri::command(async)]
pub fn near_cancel(app: AppHandle) {
    abandon(&app, false);
}

// MARK: - Une session passe d'un appareil à l'autre

/// « Reprendre ici » : l'appareil en session doit d'abord dire oui.
#[tauri::command(async)]
pub fn near_bring(app: AppHandle, id: String) -> Result<(), String> {
    let state = app.state::<UiState>();
    let (station, console) = console_named(&state, &id).ok_or_else(|| t("errors.unknown_computer", &[]))?;
    let Some(key) = state.near.desk.locked().bring(&id, now_ms()) else { return Ok(()) };
    publish(&app);
    limit(&app);
    match console.near_ask(None, What::Bring, Place::default(), None) {
        Ok(mine) => {
            log::info!("passage : « Reprendre ici » demandé à {} ({:?})", station.name, mine.state);
            asked(&app, &station, Some(&key), mine);
            Ok(())
        }
        Err(e) => {
            let ours = state.near.desk.locked().missed(&id, &key);
            publish(&app);
            if ours { Err(refusal(&e, &station.name)) } else { Ok(()) }
        }
    }
}

#[tauri::command(async)]
pub fn near_unbring(app: AppHandle, id: String) {
    unbring(&app, Some(&id), false);
}

fn unbring(app: &AppHandle, computer: Option<&str>, late: bool) {
    let given = app.state::<UiState>().near.desk.locked().unbring(computer, now_ms(), late);
    for (computer, ask) in given {
        if let Some(ask) = ask {
            give_back(app, &computer, &ask);
        }
        if late && let Some(text) = End::Expired.text(i18n::lang(), &say_core("near.someone", &[])) {
            tell(app, &computer, text);
        }
    }
    publish(app);
}

/// L'ordinateur a nommé une demande faite à un autre appareil.
fn asked(app: &AppHandle, station: &Station, key: Option<&str>, mine: Mine) {
    let todo = app.state::<UiState>().near.desk.locked().asked(station, key, mine, now_ms(), i18n::lang());
    for t in todo {
        run(app, t);
    }
    publish(app);
}

/// La liste des appareils se regarde, ou plus.
#[tauri::command(async)]
pub fn near_look(app: AppHandle, on: bool) {
    if let Some(w) = app.state::<UiState>().near.watch.locked().as_ref() {
        w.look(on);
    }
}

/// « Continuer sur… » : la session de cet ordinateur passe sur l'appareil `device`.
#[tauri::command(async)]
pub fn near_send(app: AppHandle, id: String, device: String) -> Result<(), String> {
    let (station, console) = console_named(&app.state::<UiState>(), &id).ok_or_else(|| t("errors.unknown_computer", &[]))?;
    let mine = console.near_ask(Some(&device), What::Session, Place::default(), None).map_err(|e| refusal(&e, &station.name))?;
    log::info!("passage : la session de {} proposée à un autre appareil ({:?})", station.name, mine.state);
    asked(&app, &station, None, mine);
    Ok(())
}

/// « Annuler » : la demande (`ask`), ou l'appareil qui prenait la suite. La session reste ici.
#[tauri::command(async)]
pub fn near_stay(app: AppHandle, id: String, ask: Option<String>) {
    let given = {
        let state = app.state::<UiState>();
        let mut desk = state.near.desk.locked();
        match ask {
            Some(a) => {
                desk.forget_ask(&id, &a);
                Some(a)
            }
            None => desk.stay(&id),
        }
    };
    if let Some(a) = given {
        give_back(&app, &id, &a);
    }
    publish(&app);
}

/// Un mot sur une demande faite d'ici : dans la session de cet ordinateur si elle est à l'écran, sinon à l'accueil.
fn tell(app: &AppHandle, computer: &str, text: String) {
    let here = app.state::<UiState>().with_session(computer, |r| r.events.spot.locked().shown).unwrap_or(false);
    if here { desk::tell(app, computer, "near_said", text) } else { say(app, text) }
}

/// La session d'un autre appareil avance vers celui-ci.
pub(super) fn passage(app: &AppHandle, id: &str, passing: &Mutex<Passing>, step: &kybernow_core::passage::Step) {
    use kybernow_core::passage::Step;
    log::info!("passage : {id}, {step:?}");
    match step {
        Step::Watching => {}
        Step::Taken => *passing.locked() = Passing::No,
        Step::Failed(why) => *passing.locked() = Passing::Held(why.clone()),
    }
    publish(app);
}

/// La session d'ici continue sur `to` : elle peut se reprendre aussitôt.
pub(super) fn moved(app: &AppHandle, id: &str, to: &str) {
    log::info!("passage : la session de {id} est partie sur un autre appareil");
    app.state::<UiState>().near.desk.locked().moved(id, to);
    publish(app);
}

/// La page d'une session, et l'avis « iPad prend la suite ».
fn publish_desks(app: &AppHandle) {
    let state = app.state::<UiState>();
    let open: Vec<String> = state.sessions.locked().iter().filter(|r| r.guest.is_none() && r.borrow.is_none() && r.near.is_none()).map(|r| r.id.clone()).collect();
    let passes: Vec<String> = {
        let live = state.live.locked();
        open.iter().filter(|id| live.get(*id).and_then(|l| l.info.as_ref()).and_then(|i| i.near.as_ref()).is_some_and(|n| n.during.contains(&What::Session))).cloned().collect()
    };
    let views: Vec<(String, DeskView)> = {
        let desk = state.near.desk.locked();
        let taker = |d: &kybernow_core::near::Device| Taker { id: d.id.clone(), name: d.code.as_ref().map_or_else(|| d.name.clone(), |c| format!("{} ({c})", d.name)), kind: d.kind.clone(), busy: d.busy };
        open.iter().map(|id| {
            let devices: Vec<Taker> = desk.takers(id).into_iter().map(taker).collect();
            let going = desk.going(id).map(|m| Taker { id: m.to.clone(), name: m.to_name.clone(), kind: devices.iter().find(|d| d.id == m.to).map_or_else(|| "laptop".into(), |d| d.kind.clone()), busy: false });
            let takes = desk.takes(id).map(|(ask, name)| Takes { id: ask.clone(), title: say_core("near.moves_title", &[("device", name)]), text: say_core("near.moves_text", &[]) });
            (id.clone(), DeskView { passes: passes.contains(id), devices, going, takes, help: say_core("near.continue_help", &[]), nobody: say_core("near.nobody_session", &[]), busy: say_core("near.busy", &[]) })
        }).collect()
    };
    let before = std::mem::replace(&mut *state.near.desks.locked(), views.iter().cloned().collect());
    for (id, v) in views {
        let old = before.get(&id);
        if old == Some(&v) {
            continue;
        }
        let was = old.and_then(|o| o.takes.as_ref());
        if was != v.takes.as_ref() {
            match &v.takes {
                Some(x) => desk::tell(app, &id, "near", serde_json::json!({ "takes": x.id, "title": x.title, "text": x.text }).to_string()),
                None => drop(app.emit_to("bar", "share-request", desk::Told { id: &id, text: "", panel: "near" })),
            }
        }
        let _ = app.emit_to("bar", "near-desk", serde_json::json!({ "id": id, "near": v }));
    }
}

// MARK: - Se présenter

/// Les ordinateurs, l'écran de ce PC ou les sessions ont pu changer : l'attente suit, un instant plus tard.
pub fn refresh(app: &AppHandle) {
    let state = app.state::<UiState>();
    if state.near.due.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    background("kybernow-near-list", move || {
        std::thread::sleep(Duration::from_millis(300));
        app.state::<UiState>().near.due.store(false, Ordering::SeqCst);
        follow(&app);
    });
}

/// Cet ordinateur sait se servir d'un appareil, comme écran ou pour y continuer sa session, et ce n'est pas ce PC.
fn able(l: Option<&Live>, c: &Computer, me: &str) -> bool {
    let Some(l) = l.filter(|l| l.online == Some(true) && l.problem.is_none()) else { return false };
    let Some(i) = &l.info else { return false };
    let watches = c.account.as_ref().is_some_and(|a| a.watch_only());
    let this = (!me.is_empty() && i.hostname.eq_ignore_ascii_case(me)) || (!c.host.is_empty() && system::is_this_pc(&c.host));
    !watches && !this && i.near.as_ref().is_some_and(|n| n.can(What::Screen) || n.can(What::Session))
}

fn print_of(c: &Computer) -> Option<String> {
    c.account.as_ref().and_then(|a| a.admin_fp.clone()).or_else(|| c.fingerprint.clone()).filter(|f| !f.is_empty())
}

fn follow(app: &AppHandle) {
    let state = app.state::<UiState>();
    if state.quitting.load(Ordering::Relaxed) {
        return;
    }
    let me = std::env::var("COMPUTERNAME").unwrap_or_default();
    let computers = state.with_store(|s| s.computers.clone());
    let list = {
        let live = state.live.locked();
        computers.into_iter().filter(|c| able(live.get(&c.id), c, &me)).filter_map(|c| print_of(&c).map(|p| (c, p))).collect::<Vec<_>>()
    };
    // Le chemin du moment : celui de sa session, sinon celui du dernier relevé.
    let list: Vec<(Computer, bool, String)> = list.into_iter().map(|(c, p)| {
        let away = computer_via_relay(app, &c.id) || showing(&state, &c.id).is_some() && computer_via_relay(app, ID);
        (c, away, p)
    }).collect();
    // Une session s'est ouverte ici : on n'attend plus celle d'un autre appareil, ni un écran.
    if state.sessions.locked().iter().any(|r| r.near.is_none() && !matches!(*r.events.passing.locked(), Passing::Coming)) {
        unbring(app, None, false);
        abandon(app, false);
    }
    let hello = hello(&state);
    // Une console par ordinateur et par chemin : la même tant que rien ne change, sinon l'attente repart.
    let (known, changed) = {
        let mut known = state.near.known.locked();
        let before = std::mem::take(&mut *known);
        let mut kept = before.iter().map(|(s, p, c)| (s.id.clone(), (p.clone(), c.clone()))).collect::<HashMap<_, _>>();
        for (c, away, print) in list {
            let path = format!("{}:{}:{}:{print}:{away}:{}", c.host, c.port, c.user, c.account.as_ref().map(|a| a.account.clone()).unwrap_or_default());
            let console = match kept.remove(&c.id) {
                Some((p, console)) if p == path => console,
                _ => Arc::new(console_via(&c, away)),
            };
            known.push((Station { id: c.id, name: c.name, print }, path, console));
        }
        let paths = |l: &[(Station, String, Arc<Console>)]| l.iter().map(|(s, p, _)| (s.id.clone(), p.clone())).collect::<Vec<_>>();
        (known.clone(), paths(&before) != paths(&known))
    };
    state.near.desk.locked().keep(&known.iter().map(|k| k.0.clone()).collect::<Vec<_>>());
    {
        let mut watch = state.near.watch.locked();
        let all = || known.iter().map(|(s, _, c)| Watched { id: s.id.clone(), console: c.clone() }).collect::<Vec<_>>();
        match watch.as_ref() {
            _ if known.is_empty() || !presence(&state).watches() => {
                // La demande à l'écran n'est plus pour personne.
                state.near.desk.locked().hush();
                *watch = None;
            }
            None => {
                log::info!("écran en plus : {} ordinateur(s) savent se servir de ce PC", known.len());
                *watch = Some(Watch::start(all(), hello, Arc::new(Ear(app.clone()))));
            }
            Some(w) => {
                if changed {
                    w.computers(all());
                }
                w.present(hello);
            }
        }
    }
    publish(app);
}

fn hello(state: &UiState) -> Hello {
    let m = system::screen_mode();
    Hello {
        device: DeviceInfoEq(system::device_info()),
        screen: Some(Size { width: m.width, height: m.height, refresh: m.refresh, hdr: false }),
        // En session, ce PC ne reçoit rien : il répond seulement pour la sienne.
        can: if presence(state).offers() { vec![What::Screen, What::Session] } else { Vec::new() },
    }
}

/// L'accueil montre la demande et la commande ; rien ne part si rien ne change.
fn publish(app: &AppHandle) {
    let state = app.state::<UiState>();
    let (waits, rank) = {
        let desk = state.near.desk.locked();
        (desk.waits_for(), desk.rank())
    };
    // Une session d'ici le dit elle-même.
    let (screens, there) = {
        let live = state.live.locked();
        let desk = state.near.desk.locked();
        let known = state.near.known.locked();
        let screens: Vec<String> = known.iter().filter(|k| live.get(&k.0.id).and_then(|l| l.info.as_ref()).and_then(|i| i.near.as_ref()).is_some_and(|n| n.can(What::Screen))).map(|k| k.0.id.clone()).collect();
        let there: Vec<There> = known.iter().filter_map(|(s, _, _)| {
            let waiting = desk.bringing(&s.id);
            let who = desk.in_session(&s.id);
            if who.is_none() && !waiting {
                return None;
            }
            let line = match who.flatten() {
                Some(n) if waiting => crate::screens::session(i18n::lang(), "addDisplay.requestSentTo", &[("n", n)]),
                Some(n) => say_core("near.on", &[("device", n)]),
                None if waiting => say_core("near.bring_sent", &[]),
                None => String::new(),
            };
            Some(There { id: s.id.clone(), name: who.flatten().map(str::to_string), line, bring: say_core("near.bring", &[]), waiting })
        }).collect();
        (screens, there)
    };
    let view = NearView {
        there,
        waits,
        rank,
        ask: state.near.desk.locked().request.as_ref().map(|r| AskView::new(r, i18n::lang())),
        computers: if presence(&state).offers() { screens } else { Vec::new() },
    };
    publish_desks(app);
    let before = state.near.shown.locked().replace(view.clone());
    if before.as_ref() == Some(&view) {
        return;
    }
    let asks = view.ask.clone().filter(|a| before.as_ref().and_then(|b| b.ask.as_ref()).is_none_or(|b| b.id != a.id));
    let gone = before.and_then(|b| b.ask).filter(|b| view.ask.as_ref().is_none_or(|a| a.id != b.id));
    let _ = app.emit_to("main", "near", view);
    if let Some(a) = gone {
        let _ = app.emit_to("bar", "share-request", desk::Told { id: &a.computer, text: "", panel: "near" });
    }
    if let Some(a) = asks {
        ask(app, a);
    }
}

/// La demande se pose là où est la personne : sur l'image de sa session, sinon à l'accueil, qui revient devant.
fn ask(app: &AppHandle, a: AskView) {
    log::info!("écran en plus : demande de {} ({})", a.name, a.id);
    let state = app.state::<UiState>();
    let front = state.with_session(&a.computer, |r| r.host.window_app().is_some_and(|w| w.is_front()));
    if front.is_some() {
        sounds::knock(app);
        desk::tell(app, &a.computer, "near", serde_json::to_string(&a).unwrap_or_default());
    }
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || {
        if front.is_none() && idle(&app2.state::<UiState>()) && let Some(home) = app2.get_webview_window("main") {
            let _ = home.unminimize();
            let _ = home.show();
            let _ = home.set_focus();
        }
        // Windows a refusé le premier plan, ou la session est derrière une autre app : une notification le dit.
        if front != Some(true) && !system::home_in_front() {
            shell::notify_to(&format!("kybernow://open?id={}", a.computer), &a.title, &a.text, None);
        }
    });
}

struct Ear(AppHandle);

impl Listener for Ear {
    /// Sur un fil du cœur : rien n'y attend le réseau.
    fn on_near(&self, computer: &str, news: Option<News>) {
        let state = self.0.state::<UiState>();
        let Some(station) = state.near.known.locked().iter().find(|k| k.0.id == computer).map(|k| k.0.clone()) else { return };
        let consents = consents(&state);
        let todo = state.near.desk.locked().heard(&station, news, &consents, now_ms(), i18n::lang());
        for t in todo {
            run(&self.0, t);
        }
        publish(&self.0);
    }
}

/// Ce que demandent les nouvelles ; rien n'attend le réseau ici.
fn run(app: &AppHandle, todo: Todo) {
    let state = app.state::<UiState>();
    let a = app.clone();
    match todo {
        Todo::Accept(id, ask) => {
            if opens(&ask) {
                limit(app);
            }
            background("kybernow-near-yes", move || {
                if let Err(e) = reply(&a, &id, &ask, Reply::Always) {
                    say(&a, e);
                }
            });
        }
        Todo::Open { computer, ask, ticket, place, what, image } => background("kybernow-near-open", move || receive(&a, &computer, &ask, &ticket, place, what, image)),
        Todo::End(id) => {
            if showing(&state, &id).is_some() {
                end_session(app, ID, "écran en plus : l'ordinateur y a mis fin");
            }
        }
        Todo::Leave(id) => {
            if let Some(d) = showing(&state, &id) {
                withdraw(app, &d);
            }
        }
        Todo::Said(text) => {
            if let Some(text) = text {
                say(app, text);
            }
            background("kybernow-near-next", move || resume(&a));
        }
        Todo::Told { computer, text } => tell(app, &computer, text),
        Todo::GiveBack { computer, ask } => give_back(app, &computer, &ask),
    }
}

fn say(app: &AppHandle, text: String) {
    let _ = app.emit_to("main", "near-failed", Failed { id: ID, ask: None, computer: None, text: Some(text), aside: None });
}

/// Ce PC est l'écran de cet ordinateur.
fn showing(state: &UiState, computer: &str) -> Option<Arc<Display>> {
    state.near.session.locked().clone().filter(|d| d.computer == computer)
}

/// La souris, le clavier, le doigt et le stylet vont à l'ordinateur, ou nulle part.
fn hands(state: &UiState, on: bool) {
    if let Some(w) = state.with_session(ID, |r| r.host.window_app()).flatten() {
        w.set_keyboard_mouse(on);
    }
}

/// Une session commence sur l'ordinateur : l'écran l'annonce, puis se retire.
fn withdraw(app: &AppHandle, d: &Arc<Display>) {
    d.leaving.store(true, Ordering::Relaxed);
    hands(&app.state::<UiState>(), false);
    *d.end.locked() = Some(End::Session);
    let (a, hwnd) = (app.clone(), app.state::<UiState>().with_session(ID, |r| r.host.bar_window()));
    if let Some(hwnd) = hwnd {
        let _ = app.run_on_main_thread(move || desk::open(&a, ID, hwnd, desk::Open::Display));
    }
    let app = app.clone();
    background("kybernow-near-leave", move || {
        std::thread::sleep(LEAVE_AFTER);
        end_session(&app, ID, "écran en plus : une session commence sur l'ordinateur");
    });
}

// MARK: - Les accords

fn consents(state: &UiState) -> Consents {
    state.near.consents.locked().get_or_insert_with(|| crate::files::load_json(&crate::files::app_file(FILE)).unwrap_or_default()).clone()
}

fn change_consents(state: &UiState, f: impl FnOnce(&mut Consents)) {
    let mut c = consents(state);
    f(&mut c);
    crate::files::save_json(&crate::files::app_file(FILE), &c);
    *state.near.consents.locked() = Some(c);
}

/// Les empreintes des ordinateurs de l'app, telles que leurs accords les gardent.
pub fn prints(computers: &[Computer]) -> Vec<String> {
    computers.iter().filter_map(print_of).collect()
}

/// Un ordinateur a quitté l'app, retiré ou parti avec son compte : ses accords aussi, sauf s'il y est encore autrement.
pub fn forget(app: &AppHandle, before: &[String]) {
    let state = app.state::<UiState>();
    let gone = crate::near::gone(before, &state.with_store(|s| prints(&s.computers)));
    if gone.iter().any(|p| consents(&state).list().iter().any(|c| c.computer == *p)) {
        change_consents(&state, |c| gone.iter().for_each(|p| c.forget(p)));
    }
}

fn console_named(state: &UiState, id: &str) -> Option<(Station, Arc<Console>)> {
    state.near.known.locked().iter().find(|k| k.0.id == id).map(|k| (k.0.clone(), k.2.clone()))
}

/// « Appareils acceptés » et ses mots.
#[derive(Serialize)]
pub struct Accepted {
    title: String,
    help: String,
    drop: String,
    lines: Vec<Line>,
}

impl Accepted {
    fn new(lines: Vec<Line>) -> Self {
        let core = |k: &str| kybernow_core::i18n::tr(i18n::lang(), k, &[]);
        Self { title: core("near.accepted"), help: core("near.accepted_help"), drop: core("near.accepted_drop"), lines }
    }
}

/// « Appareils acceptés » ; relit d'abord ce que gardent les Stations qui répondent.
#[tauri::command(async)]
pub fn near_accepted(app: AppHandle) -> Accepted {
    let state = app.state::<UiState>();
    let known = state.near.known.locked().clone();
    std::thread::scope(|s| {
        for (station, _, console) in &known {
            let desk = &state.near.desk;
            s.spawn(move || match console.near_consents() {
                Ok(list) => desk.locked().agreed(&station.id, list),
                Err(e) => log::info!("écran en plus : accords de {} pas lus ({e})", station.name),
            });
        }
    });
    Accepted::new(lines(&state))
}

fn lines(state: &UiState) -> Vec<Line> {
    let stations: Vec<Station> = state.near.known.locked().iter().map(|k| k.0.clone()).collect();
    let consents = consents(state);
    state.near.desk.locked().accepted(&stations, &consents, i18n::lang())
}

/// Retiré des deux côtés : l'app l'oublie, la Station arrête ce qu'il permettait.
#[tauri::command(async)]
pub fn near_drop(app: AppHandle, key: String) -> Result<Accepted, String> {
    let state = app.state::<UiState>();
    let Some(line) = lines(&state).into_iter().find(|l| l.key == key) else { return Ok(Accepted::new(lines(&state))) };
    if let Some(id) = &line.agreement {
        let (_, console) = console_named(&state, &line.computer).ok_or_else(|| t("errors.unknown_computer", &[]))?;
        console.near_revoke(id).map_err(|e| e.text(i18n::lang()))?;
    }
    change_consents(&state, |c| c.revoke(&line.print, line.from.as_ref(), &line.use_));
    Ok(near_accepted(app.clone()))
}

// MARK: - Demander, répondre

#[tauri::command]
pub fn near_state(state: tauri::State<'_, UiState>) -> NearView {
    state.near.shown.locked().clone().unwrap_or_default()
}

/// « Ajouter cet écran ». L'attente se voit aussitôt (`NearView::waits`) ; un appareil en session doit d'abord dire oui, et
/// la suite arrive par les nouvelles de l'ordinateur.
#[tauri::command(async)]
pub fn near_offer(app: AppHandle, id: String, place: Place) -> Result<(), String> {
    let state = app.state::<UiState>();
    let (station, console) = console_named(&state, &id).ok_or_else(|| t("errors.unknown_computer", &[]))?;
    let key = prepares(&app, &station, None);
    match console.near_ask(None, What::Screen, place, None) {
        Ok(mine) => {
            log::info!("écran en plus : ce PC proposé à {} ({:?})", station.name, mine.state);
            named(&app, &key, &id, mine);
            Ok(())
        }
        Err(e) => missed(&app, &key, refusal(&e, &station.name)),
    }
}

/// La demande n'a pas abouti ; annulée entre-temps, il n'y a rien à en dire.
fn missed(app: &AppHandle, key: &str, why: String) -> Result<(), String> {
    let ours = app.state::<UiState>().near.desk.locked().settle(key);
    resume(app);
    if ours { Err(why) } else { Ok(()) }
}

/// « {ordinateur} est verrouillé » se dit avec son nom ; le reste, tel que la Station l'écrit.
fn refusal(e: &NearError, computer: &str) -> String {
    match e.kind() {
        "locked" => kybernow_core::i18n::tr(i18n::lang(), "near.locked", &[("computer", computer)]),
        _ => e.text(i18n::lang()),
    }
}

/// La réponse de la personne à la demande `ask`.
#[tauri::command(async)]
pub fn near_answer(app: AppHandle, ask: String, answer: Reply) -> Result<(), String> {
    let state = app.state::<UiState>();
    let Some(r) = state.near.desk.locked().answer(&ask) else { return Ok(()) };
    if matches!(answer, Reply::Always | Reply::Once) && opens(&r.ask) {
        prepares(&app, &r.from, Some(&r.ask));
    } else {
        publish(&app);
    }
    reply(&app, &r.from.id, &r.ask, answer)
}

fn reply(app: &AppHandle, computer: &str, ask: &Asked, answer: Reply) -> Result<(), String> {
    let state = app.state::<UiState>();
    let yes = matches!(answer, Reply::Always | Reply::Once);
    let opens = yes && opens(ask);
    let Some((station, console)) = console_named(&state, computer) else {
        state.near.desk.locked().settle(&ask.id);
        resume(app);
        return Ok(());
    };
    log::info!("écran en plus : réponse à {} : {}", station.name, if yes { "oui" } else { "non" });
    match console.near_answer(&ask.id, answer) {
        Ok(mine) => {
            // Gardé, et dit, une fois la réponse arrivée là-bas.
            if answer == Reply::Always && !consents(&state).covers(&station.print, &Asked { known: true, ..ask.clone() }) {
                change_consents(&state, |c| c.give(&station.print, &station.name, ask));
                let _ = app.emit_to("main", "near-kept", crate::near::asker(&station.name, ask));
            }
            // Sinon, un autre appareil devient l'écran : rien ne s'ouvre ici.
            if opens {
                named(app, &ask.id, computer, mine);
            }
            Ok(())
        }
        Err(e) if opens => missed(app, &ask.id, refusal(&e, &station.name)),
        Err(e) if yes => Err(refusal(&e, &station.name)),
        Err(e) => {
            log::info!("écran en plus : refus pas dit ({e})");
            Ok(())
        }
    }
}

// MARK: - L'écran

/// Échange le jeton contre l'écran, et le montre. L'accueil va au bord dès maintenant : créer l'écran prend une à huit
/// secondes.
/// Une session qui vient (`what`) s'ouvre comme une session ordinaire de cet ordinateur.
fn receive(app: &AppHandle, computer: &str, ask: &str, ticket: &str, place: Place, what: What, image: Option<kybernow_core::near::Image>) {
    let state = app.state::<UiState>();
    // La place est au suivant une fois cette préparation finie.
    let end = |text: Option<String>, aside: Option<Aside>| {
        state.near.desk.locked().settle(ask);
        let _ = app.emit_to("main", "near-failed", Failed { id: ID, ask: Some(ask), computer: Some(computer), text, aside });
        resume(app);
    };
    let over = |text: Option<String>| end(text, None);
    let moves = what != What::Screen;
    let place_id = if moves { computer } else { ID };
    let Some((station, console)) = console_named(&state, computer) else { return over(None) };
    let give_up = |why: &str| {
        log::info!("écran en plus : {why}, rendu");
        if let Err(e) = console.near_stop(ask) {
            log::info!("écran en plus : pas rendu ({e})");
        }
    };
    {
        // Une session a pu partir entre-temps : elle garde la place.
        let sessions = state.sessions.locked();
        let mut launching = state.launching.locked();
        if !sessions.is_empty() || !launching.is_empty() || state.ps.playing() || state.quitting.load(Ordering::Relaxed) {
            drop(launching);
            drop(sessions);
            give_up("ce PC est déjà en session");
            return over(Some(kybernow_core::i18n::tr(i18n::lang(), "near.failed", &[("device", &station.name)])));
        }
        launching.push(place_id.to_string());
    }
    let launching = Launching { app, id: place_id.to_string() };
    // Un format que ce PC ne lit pas : rien ne s'ouvre, et rien ne change chez l'autre.
    if moves && image.is_some_and(|i| i.read_by(capabilities(&share::this_pc_of(&state))).is_none()) {
        log::info!("passage : ce PC ne lit pas l'image en cours");
        let _ = console.near_unreadable(ask);
        drop(launching);
        return end(None, Some(Aside { to: None, title: say_core("near.on_hold", &[]), text: say_core("near.take_format", &[]) }));
    }
    let _ = app.emit_to("main", "near-open", Opening { id: place_id, ask, computer, name: &station.name, place, moves });
    publish(app);
    let opened = match console.near_open(ticket) {
        Ok(o) => o,
        Err(e) => {
            log::warn!("écran en plus : pas ouvert ({e})");
            // Sans réponse à temps, l'ordinateur a pu créer l'écran quand même : il ne doit pas rester ouvert là-bas.
            give_up("rien ne s'est ouvert ici");
            drop(launching);
            return over(Some(refusal(&e, &station.name)));
        }
    };
    if moves {
        // Partie ou annulée pendant la préparation : la session reste à l'autre.
        if !state.near.desk.locked().awaits(ask) || !presence(&state).keeps(false) || take_cancelled_launch(&state, computer) || state.quitting.load(Ordering::Relaxed) {
            give_up("passage annulé pendant sa préparation");
            drop(launching);
            return over(None);
        }
        state.near.desk.locked().came(computer, &opened.near);
        if let Err(e) = open_session(app, computer.to_string(), None, Some((opened, launching))) {
            give_up(&e);
            return over(Some(e));
        }
        state.near.desk.locked().settle(ask);
        // Cachée ou verrouillée juste avant : `attention` n'avait pas encore de session à arrêter.
        attention(app);
        return resume(app);
    }
    state.near.desk.locked().opened(computer, &opened.near);
    let display = Arc::new(Display { computer: computer.to_string(), name: station.name.clone(), place, ask: opened.near.clone(), leaving: AtomicBool::new(false), visible: AtomicBool::new(false), end: Mutex::new(None) });
    *state.near.session.locked() = Some(display.clone());
    // Cachée, réduite ou verrouillée pendant la préparation : plus personne n'attend cet écran. Regardé une fois
    // l'écran inscrit : un départ plus tardif le trouve, et l'arrête.
    if !state.near.desk.locked().awaits(ask) || !presence(&state).keeps(false) || take_cancelled_launch(&state, ID) || state.quitting.load(Ordering::Relaxed) {
        *state.near.session.locked() = None;
        state.near.desk.locked().stopped(computer);
        give_up("annulé pendant sa préparation");
        drop(launching);
        return over(None);
    }
    // Le seul endroit où l'usage choisit la suite (docs/envoyer.md) : une session reçue s'ouvrira ici, comme celle d'un hôte.
    let started = match opened.what {
        What::Screen => start(app, opened, &display, launching),
        other => {
            drop(launching);
            log::warn!("écran en plus : {other:?} pas demandé par cette version");
            Err(kybernow_core::i18n::tr(i18n::lang(), "near.failed", &[("device", &station.name)]))
        }
    };
    if let Err(e) = started {
        *state.near.session.locked() = None;
        state.near.desk.locked().stopped(computer);
        give_up(&e);
        return over(Some(e));
    }
    state.near.desk.locked().settle(ask);
    resume(app);
}

fn start(app: &AppHandle, opened: kybernow_core::near::Opened, display: &Arc<Display>, launching: Launching) -> Result<(), String> {
    let state = app.state::<UiState>();
    let c = state.with_store(|s| s.get(&display.computer).cloned()).ok_or_else(|| t("errors.unknown_computer", &[]))?;
    let path = route_params(app, &c)?;
    let pc = share::this_pc_of(&state);
    let lighten = battery_choice(&state) == "alleger" && pc::on_battery();
    let (mut settings, mode, _) = session_plan(&c, &pc, lighten, None);
    settings.wired = !path.host.is_empty() && system::wired_to(&path.host);
    let params = SessionParams::near(host_params(&c, path, settings, mode), opened);
    let (settings, mode) = (params.settings.clone(), params.mode);
    log::info!("écran en plus de {} : {}×{} à {} Hz", c.name, mode.width, mode.height, mode.refresh);
    let layout = Layout::now(Spec {
        setting: DisplaysSetting::This,
        limit_4k: false,
        custom_resolution: false,
        max_screens: 1,
        lighten: false,
        virtual_display_available: false,
        capabilities: Some(capabilities(&pc)),
    });
    let title = display.title();
    let session = window::new_app_id();
    let connexion = Arc::new(Connexion { session, name: title.clone(), ..Default::default() });
    {
        let mut view = connexion.view.locked();
        view.id = ID.to_string();
        view.phase = "preparing";
    }
    let bar = Arc::new(Mutex::new(BarLabel { label: String::new(), profile: String::new(), custom: false }));
    let sent = Arc::new(Mutex::new(Sent { settings, mode, screens: 1, pixel_rate: 0.0, virtual_display: false }));
    let (stats, share, lend, route) = (Arc::default(), Arc::default(), Arc::default(), Arc::default());
    let events = Arc::new(UiEvents {
        passing: Mutex::default(),
        app: app.clone(),
        id: ID.to_string(),
        sent: sent.clone(),
        stats: Arc::clone(&stats),
        spec: layout.spec,
        this_screen: layout.this_screen.clone(),
        spot: Arc::default(),
        first: true,
        connexion,
        guest: None,
        borrow: None,
        near: Some(display.clone()),
        share: Arc::clone(&share),
        lend: Arc::clone(&lend),
        lend_seen: AtomicBool::new(false),
        route: Arc::clone(&route),
        pads_off: false,
        pads_told: AtomicBool::new(false),
        pyrowave_told: AtomicBool::new(false),
        pyrowave_strained_pending: AtomicBool::new(false),
        gone_told: AtomicBool::new(false),
        slow: Mutex::default(),
        again: AtomicBool::new(false),
        cut_told: AtomicBool::new(false),
        idle_told: std::sync::atomic::AtomicU64::new(0),
        auto_check: None,
        auto_told: AtomicBool::new(false),
        direct: Mutex::default(),
        follow: Mutex::default(),
        title: Mutex::new(None),
        title_text: Mutex::new(None),
        recording: Mutex::new(None),
        mic: Mutex::default(),
    });
    let mut running = state.sessions.locked();
    let host = SessionHost::start_as(
        session,
        title.clone(),
        params,
        HostOptions {
            as_display: true,
            vsync: c.settings.vsync,
            hardware: true,
            fullscreen: true,
            // La Station refuse les mouvements relatifs sur un écran en plus.
            mouse: Some(false),
            window_size: system::initial_window_size(mode),
            at: None,
            title_stats: false,
            layout,
            control_as_command: kybernow_core::input::keymap::control_as_command(c.settings.ctrl_command, &computer_os(&state, &c.id)),
            // Les raccourcis de Windows restent à ce PC : l'ordinateur ne les prendrait pas.
            immersive: "never".into(),
            menu: "bar".into(),
            button_at: None,
            microphone: false,
            pen: c.settings.pen_mode(),
            pad_view: Default::default(),
            follow_window: false,
            upscale: None,
        },
        Arc::new(NearEvents(events.clone())),
    )
    .map_err(|e| t("errors.session_thread", &[("error", &e.to_string())]))?;
    running.push(Running { id: ID.to_string(), name: title, host, bar, sent, stats, guest: None, borrow: None, near: Some(display.clone()), share, lend, route, events, started: Default::default() });
    let cancelled = take_cancelled_launch(&state, ID);
    drop(running);
    drop(launching);
    after_launch(app, session, cancelled);
    emit_sessions(app);
    Ok(())
}

/// Les nouvelles de la session d'un écran en plus : son ouverture, sa fin et sa liaison, comme une autre ; ni barre, ni
/// raccourcis, ni avis d'une session d'ordinateur.
struct NearEvents(Arc<UiEvents>);

impl NearEvents {
    fn remind(&self, hwnd: isize) {
        let app = self.0.app.clone();
        let _ = self.0.app.run_on_main_thread(move || {
            if desk::is_open(&app, ID) {
                let _ = app.emit_to("bar", "near-stir", ());
            } else {
                desk::open(&app, ID, hwnd, desk::Open::Display);
            }
        });
    }
}

impl HostEvents for NearEvents {
    fn status(&self, s: &Status) {
        self.0.status(s);
    }

    /// Sa première image, pas une ancienne : le bloc s'ouvre sur ce que l'ordinateur y montre déjà.
    fn picture(&self) -> bool {
        let app = &self.0.app;
        let state = app.state::<UiState>();
        let window = state.with_session(ID, |r| r.host.window_app()).flatten();
        if let Some(jpeg) = window.and_then(|w| w.take_first_image()) {
            let image = Image::new(jpeg);
            let url = image_url(ID, &image);
            state.live.locked().entry(ID.into()).or_default().last = Some(image);
            let _ = app.emit_to("main", "near-picture", url);
        }
        self.0.picture()
    }

    fn keeps_image(&self) -> bool {
        self.0.keeps_image()
    }

    fn visible(&self, foreground: bool) {
        // Avant que l'accueil se cache : c'est lui qu'on regardait.
        if let Some(d) = &self.0.near {
            d.visible.store(true, Ordering::Relaxed);
            hands(&self.0.app.state::<UiState>(), !d.leaving.load(Ordering::Relaxed));
        }
        self.0.visible(foreground);
        if let Some(hwnd) = self.0.app.state::<UiState>().with_session(ID, |r| r.host.bar_window()) {
            self.remind(hwnd);
        }
    }

    fn screens(&self, set: &ScreenSet) {
        self.0.screens(set);
    }

    fn screen_visible(&self, key: &str) {
        self.0.screen_visible(key);
    }

    fn moved(&self, hwnd: isize) {
        self.0.moved(hwnd);
    }

    fn stirred(&self, hwnd: isize) {
        self.remind(hwnd);
    }

    fn hidden(&self) {
        let app = self.0.app.clone();
        background("kybernow-near-hidden", move || {
            end_session(&app, ID, "écran en plus : sa fenêtre est réduite");
        });
    }

    fn display_end(&self, end: End) {
        if let Some(d) = &self.0.near {
            d.end.locked().get_or_insert(end);
        }
    }

    fn gone(&self) {
        self.0.gone();
    }

    fn ended(&self, s: &Summary) {
        self.0.ended(s);
    }
}

/// Fin d'un écran en plus : ce que l'accueil en dit, sa dernière image, et le bord où le bloc se referme.
#[derive(Clone, Serialize)]
pub struct EndView {
    text: String,
    image: Option<String>,
    /// La liaison s'est perdue, ou rien ne s'est ouvert : un avertissement.
    failed: bool,
}

impl EndView {
    pub fn text(&self) -> &str {
        &self.text
    }
}

pub(super) fn ended(app: &AppHandle, d: &Display, s: &Summary) -> EndView {
    let state = app.state::<UiState>();
    *state.near.session.locked() = None;
    state.near.desk.locked().stopped(&d.computer);
    log::info!("écran en plus : fini ({}, {:?})", d.ask, d.end.locked());
    let image = s.last_image.as_ref().map(|jpeg| {
        let image = Image::new(jpeg.clone());
        let url = image_url(ID, &image);
        state.live.locked().entry(ID.into()).or_default().last = Some(image);
        url
    });
    EndView { text: d.said(s.error.as_deref()), image, failed: s.error.is_some() && d.end.locked().is_none() }
}
