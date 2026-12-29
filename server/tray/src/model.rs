//! Ce que l'icône sait de la Station, et les actions qui le changent. Commun à
//! Windows et à Linux ; ce que l'icône en montre est calculé par
//! `station_view` (server/tray/view), partagé avec le Mac.
//!
//! Un fil relève la Station toutes les deux secondes et réveille la fenêtre
//! seulement si quelque chose a changé. Une action tourne dans son propre fil.

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Result, bail};
use serde_json::{Value, json};

use crate::console::{self, Client};
use crate::i18n::{lang, t};
use crate::os;
use crate::status::State;

/// Admin peut mettre quelques secondes à revenir : son dernier état reste
/// affiché pendant ce temps.
const SILENCE: Duration = Duration::from_secs(10);
/// Une mise à jour télécharge, installe et vérifie : au-delà, on rend la main.
const UPDATE: Duration = Duration::from_secs(12 * 60);

#[derive(Default)]
pub struct Model {
    services: Option<(State, State)>,
    startup: Option<bool>,
    /// `/api/local/state`, tel quel ; nul quand Admin ne répond plus.
    state: Value,
    answered: Option<Instant>,
    /// Depuis quand l'icône attend une réponse d'Admin.
    since: Option<Instant>,
    /// Ce qui est en cours (clé de `station.busy`).
    busy: Option<&'static str>,
    setup_code: Option<String>,
    checked: bool,
    displays: Value,
    waiting: bool,
    error: Option<String>,
    /// Admin refuse le jeton de ce compte : la session est à quelqu'un d'autre.
    locked: bool,
    /// La barre des tâches est claire, et la taille de ses icônes : la nôtre se redessine avec elles.
    light: bool,
    size: u32,
    /// Ce qui est en cours, et ce qui attend son tour.
    running: Vec<String>,
    queue: VecDeque<Job>,
}

/// Une demande de la personne. `key` la reconnaît : un second clic ne la refait pas.
struct Job {
    key: String,
    busy: Option<&'static str>,
    visible: bool,
    work: Box<dyn FnOnce(&Shared) -> Result<()> + Send>,
}

pub type Shared = Arc<Mutex<Model>>;

pub fn lock(shared: &Shared) -> MutexGuard<'_, Model> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

impl Model {
    pub fn known(&self) -> bool {
        self.services.is_some()
    }

    pub fn state(&self) -> &Value {
        &self.state
    }

    pub fn clear_error(&mut self) {
        self.error = None;
    }

    /// L'entrée de `station_view::view`.
    pub fn input(&self) -> Value {
        let (kyber, admin) = self.services.unwrap_or((State::Unknown, State::Unknown));
        json!({
            "os": os::NAME, "lang": lang().code(), "now": now(), "utc_offset": os::utc_offset(),
            "kyber": kyber.name(), "admin": admin.name(), "busy": self.busy, "startup": self.startup,
            "setup_code": self.setup_code, "checked": self.checked, "displays": self.displays,
            "waiting": self.waiting, "error": self.error, "state": self.state,
            "locked": self.locked && self.state.is_null(),
            "silent": self.state.is_null() && self.since.is_some_and(|at| at.elapsed() > SILENCE),
        })
    }

    fn free_for(&self, job: &Job) -> bool {
        !self.waiting && (self.busy.is_none() || (self.busy == Some("updating") && job.busy.is_none()))
    }

    /// Ce qui, en changeant, mérite de redessiner. Ce qui ne fait qu'avancer
    /// (la durée d'un enregistrement) se lit à la prochaine minute.
    fn mark(&self) -> String {
        let mut input = self.input();
        input["now"] = (now() / 60).into();
        input["bar"] = json!([self.light, self.size]);
        if let Some(recording) = input["state"]["recording"].as_object_mut() {
            recording.remove("elapsed");
        }
        input.to_string()
    }
}

/// Le relevé. `wake` : tout de suite, après une action. `changed` : appelé
/// quand il y a de quoi redessiner.
pub fn watch(shared: Shared, wake: Receiver<()>, changed: impl Fn()) {
    let mut client = Client::new();
    let mut shown = String::new();
    loop {
        // Certificat d'Admin refait ou noté depuis (kybernow.json).
        if console::fingerprint() != client.fingerprint {
            client = Client::new();
        }
        let (kyber, admin, startup) = os::services();
        let port = console::port().filter(|_| admin == State::Running);
        let answer = port.map_or(Ok(None), |p| client.state(p));
        let (locked, state) = (answer.is_err(), answer.ok().flatten());
        let (light, size) = (os::light_bar(), os::icon_size());
        // Le mot de passe a été choisi : le code ne sert plus.
        let waiting_code = lock(&shared).setup_code.is_some();
        let configured = waiting_code && port.and_then(|p| client.configured(p)) == Some(true);
        let mark = {
            let mut m = lock(&shared);
            m.services = Some((kyber, admin));
            m.startup = startup;
            m.locked = locked;
            m.light = light;
            m.size = size;
            match state {
                Some(state) => {
                    m.state = state;
                    m.answered = Some(Instant::now());
                    m.since = None;
                }
                None if m.answered.is_none_or(|at| at.elapsed() > SILENCE) => m.state = Value::Null,
                None => {}
            }
            if m.state.is_null() && m.since.is_none() {
                m.since = Some(Instant::now());
            }
            if configured {
                m.setup_code = None;
            }
            if m.state["update_available"].is_string() {
                m.checked = false;
            }
            m.mark()
        };
        if mark != shown {
            shown = mark;
            changed();
        }
        match wake.recv_timeout(Duration::from_secs(2)) {
            Ok(()) => shown.clear(),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Lance `work` dans son fil. `busy` occupe toute l'icône (démarrer, arrêter…) ;
/// sinon, seuls les boutons attendent. Une demande faite pendant une autre
/// attend son tour ; pendant une mise à jour, qui dure, Admin répond encore :
/// elle part tout de suite. Un échec se lit dans le panneau s'il est ouvert,
/// sinon dans un message du système.
fn run(shared: &Shared, wake: &Sender<()>, busy: Option<&'static str>, visible: bool, key: impl Into<String>, work: impl FnOnce(&Shared) -> Result<()> + Send + 'static) {
    let job = Job { key: key.into(), busy, visible, work: Box::new(work) };
    {
        let mut m = lock(shared);
        if m.running.contains(&job.key) || m.queue.iter().any(|j| j.key == job.key) {
            return;
        }
        if !m.free_for(&job) {
            m.queue.push_back(job);
            return;
        }
    }
    begin(shared, wake, job);
}

fn begin(shared: &Shared, wake: &Sender<()>, job: Job) {
    let Job { key, busy, visible, work } = job;
    {
        let mut m = lock(shared);
        m.error = None;
        m.running.push(key.clone());
        match busy {
            Some(_) => m.busy = busy,
            None => m.waiting = true,
        }
    }
    let _ = wake.send(());
    let (shared, wake) = (shared.clone(), wake.clone());
    std::thread::spawn(move || {
        let result = work(&shared);
        let (failure, next) = {
            let mut m = lock(&shared);
            m.running.retain(|k| *k != key);
            if busy.is_some() {
                m.busy = None;
                // L'état d'avant ne vaut plus rien.
                m.answered = None;
                m.since = None;
            } else {
                m.waiting = false;
            }
            let failure = result.err().map(|e| format!("{e:#}"));
            let failure = if visible { m.error = failure; None } else { failure };
            let ready = m.queue.front().is_some_and(|j| m.free_for(j));
            let next = if ready { m.queue.pop_front() } else { None };
            (failure, next)
        };
        let _ = wake.send(());
        if let Some(next) = next {
            begin(&shared, &wake, next);
        }
        if let Some(text) = failure {
            os::alert(&text);
        }
    });
}

fn port() -> Result<u16> {
    console::port().ok_or_else(|| anyhow::anyhow!(t("tray.consolePortMissingShort", &[])))
}

/// Un appel à Admin (`station_view::command`) ; sa réponse remplace tout de
/// suite la partie de l'état qu'elle change.
pub fn ask_admin(shared: &Shared, wake: &Sender<()>, visible: bool, order: &Value) {
    let (call, updates) = (order["admin"].clone(), order["updates"].as_str().unwrap_or_default().to_owned());
    if updates == "displays" {
        lock(shared).displays = Value::Null;
    }
    run(shared, wake, None, visible, call.to_string(), move |shared| {
        let body = Some(&call["body"]).filter(|b| !b.is_null());
        let answer = Client::new().ask(call["method"].as_str().unwrap_or("GET"), port()?, call["path"].as_str().unwrap_or_default(), body)?;
        // Les images des écrans, prises ici : Admin n'a pas d'écran.
        let displays = (updates == "displays").then(|| os::with_pictures(answer.clone()));
        let mut m = lock(shared);
        match updates.as_str() {
            "displays" => m.displays = displays.unwrap_or_default(),
            "share" if m.state.is_object() => m.state["share"] = if answer["open"] == true { answer } else { Value::Null },
            "lend" if m.state.is_object() => m.state["lend"] = answer,
            "update" => {
                if let Some(error) = answer["error"].as_str() {
                    bail!(error.to_owned());
                }
                m.checked = answer["available"] != true;
            }
            _ => {}
        }
        Ok(())
    });
}

pub fn start(shared: &Shared, wake: &Sender<()>, visible: bool) {
    run(shared, wake, Some("starting"), visible, "starting", |_| os::start_server());
}

pub fn stop(shared: &Shared, wake: &Sender<()>, visible: bool) {
    run(shared, wake, Some("stopping"), visible, "stopping", |_| os::stop_server());
}

pub fn restart(shared: &Shared, wake: &Sender<()>, visible: bool) {
    run(shared, wake, Some("restarting"), visible, "restarting", |_| os::restart_server());
}

pub fn set_startup(shared: &Shared, wake: &Sender<()>, visible: bool, on: bool) {
    run(shared, wake, None, visible, format!("startup {on}"), move |_| os::set_startup(on));
}

/// Admin arrêté : il démarre, puis sa page s'ouvre.
pub fn open_admin(shared: &Shared, wake: &Sender<()>, visible: bool, page: String) {
    if lock(shared).services.is_some_and(|s| s.1 == State::Stopped) {
        run(shared, wake, Some("startingAdmin"), visible, "startingAdmin", move |_| {
            os::start_admin()?;
            open_page(&page)
        });
    } else if let Err(e) = open_page(&page) {
        os::alert(&format!("{e:#}"));
    }
}

/// Une page d'Admin dans le navigateur ; l'accueil si vide.
pub fn open_page(page: &str) -> Result<()> {
    let port = console::port().ok_or_else(|| anyhow::anyhow!(t("tray.consolePortMissing", &[])))?;
    let url = console::url(port);
    os::open(&if page.is_empty() { url } else { format!("{url}#/{page}") });
    Ok(())
}

/// Efface le mot de passe d'Admin et montre le code pour en choisir un autre.
pub fn reset_password(shared: &Shared, wake: &Sender<()>, visible: bool) {
    run(shared, wake, Some("resetting"), visible, "resetting", |shared| {
        if let Some(code) = os::reset_password()? {
            lock(shared).setup_code = Some(code);
            open_page("")?;
        }
        Ok(())
    });
}

/// Installe la version prête. Admin fait le travail ; l'icône attend qu'il
/// revienne dans la nouvelle version (elle est souvent remplacée avant), ou
/// dise pourquoi il ne l'a pas installée.
pub fn update(shared: &Shared, wake: &Sender<()>, visible: bool) {
    run(shared, wake, Some("updating"), visible, "updating", |_| {
        let client = Client::new();
        let before = client.ask("GET", port()?, "/api/local/update", None)?["current"].clone();
        client.ask("POST", port()?, "/api/local/update/install", Some(&json!({})))?;
        let limit = Instant::now() + UPDATE;
        while Instant::now() < limit {
            std::thread::sleep(Duration::from_secs(2));
            let Ok(now) = port().and_then(|p| Client::new().ask("GET", p, "/api/local/update", None)) else { continue };
            if now["current"] != before {
                return Ok(());
            }
            if now["installing"] != true {
                let why = now["install_error"].as_str().or(now["last_failure"]["message"].as_str());
                bail!(why.map_or_else(|| t("tray.errors.updateFailed", &[]), str::to_owned));
            }
        }
        bail!(t("tray.errors.updateFailed", &[]))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redessine_seulement_ce_qui_change() {
        let mut m = Model { services: Some((State::Running, State::Running)), ..Default::default() };
        m.state = json!({ "recording": { "active": true, "elapsed": 10 } });
        let before = m.mark();
        m.state["recording"]["elapsed"] = 12.into();
        assert_eq!(m.mark(), before, "un enregistrement qui avance ne redessine rien");
        m.state["recording"]["active"] = false.into();
        assert_ne!(m.mark(), before);
    }

    fn until(done: impl Fn() -> bool) {
        let limit = Instant::now() + Duration::from_secs(5);
        while !done() {
            assert!(Instant::now() < limit, "trop long");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// « Accepter » d'une notification pendant une autre demande : fait après, jamais jeté ;
    /// un second clic sur la même chose ne la refait pas.
    #[test]
    fn une_demande_attend_son_tour() {
        let shared = Shared::default();
        let (wake, _keep) = std::sync::mpsc::channel();
        let seen: Arc<Mutex<Vec<&str>>> = Arc::default();
        let (go, gate) = std::sync::mpsc::channel::<()>();
        let push = |name: &'static str| {
            let seen = seen.clone();
            move |_: &Shared| {
                seen.lock().unwrap().push(name);
                Ok(())
            }
        };
        let first = push("premier");
        run(&shared, &wake, Some("stopping"), true, "a", move |s| {
            gate.recv().unwrap();
            first(s)
        });
        run(&shared, &wake, None, true, "accepter", push("accepter"));
        run(&shared, &wake, None, true, "accepter", push("accepter"));
        run(&shared, &wake, None, true, "refuser", push("refuser"));
        assert_eq!(lock(&shared).input()["busy"], "stopping");
        assert!(seen.lock().unwrap().is_empty());
        go.send(()).unwrap();
        until(|| seen.lock().unwrap().len() == 3);
        assert_eq!(*seen.lock().unwrap(), ["premier", "accepter", "refuser"]);
        until(|| lock(&shared).running.is_empty());
        assert_eq!(lock(&shared).input()["waiting"], false);
    }

    /// Une mise à jour dure des minutes : une demande à Admin n'attend pas sa fin.
    #[test]
    fn une_mise_a_jour_ne_retient_pas_les_demandes() {
        let shared = Shared::default();
        let (wake, _keep) = std::sync::mpsc::channel();
        lock(&shared).busy = Some("updating");
        let (done, seen) = std::sync::mpsc::channel();
        run(&shared, &wake, None, true, "accepter", move |_| Ok(done.send(())?));
        seen.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(lock(&shared).input()["busy"], "updating");
    }

    /// Le thème ou l'échelle de Windows change : de quoi redessiner tout de suite.
    #[test]
    fn la_couleur_et_l_echelle_de_la_barre_comptent() {
        let mut m = Model::default();
        let before = m.mark();
        m.light = true;
        let light = m.mark();
        assert_ne!(light, before);
        m.size = 32;
        assert_ne!(m.mark(), light);
    }
}
