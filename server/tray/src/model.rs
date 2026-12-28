//! Ce que l'icône sait de la Station, et les actions qui le changent. Commun à
//! Windows et à Linux ; ce que l'icône en montre est calculé par
//! `station_view` (server/tray/view), partagé avec le Mac.
//!
//! Un fil relève la Station toutes les deux secondes et réveille la fenêtre
//! seulement si quelque chose a changé. Une action tourne dans son propre fil.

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
            "silent": self.state.is_null() && self.since.is_some_and(|at| at.elapsed() > SILENCE),
        })
    }

    /// Ce qui, en changeant, mérite de redessiner. Ce qui ne fait qu'avancer
    /// (la durée d'un enregistrement) se lit à la prochaine minute.
    fn mark(&self) -> String {
        let mut input = self.input();
        input["now"] = (now() / 60).into();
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
        let state = port.and_then(|p| client.state(p));
        // Le mot de passe a été choisi : le code ne sert plus.
        let waiting_code = lock(&shared).setup_code.is_some();
        let configured = waiting_code && port.and_then(|p| client.configured(p)) == Some(true);
        let mark = {
            let mut m = lock(&shared);
            m.services = Some((kyber, admin));
            m.startup = startup;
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

/// Lance `job` dans son fil. `busy` occupe toute l'icône (démarrer, arrêter…) ;
/// sinon, seuls les boutons attendent. Un échec se lit dans le panneau s'il est
/// ouvert, sinon dans un message du système.
fn run(shared: &Shared, wake: &Sender<()>, busy: Option<&'static str>, visible: bool, job: impl FnOnce(&Shared) -> Result<()> + Send + 'static) {
    {
        let mut m = lock(shared);
        if m.busy.is_some() || m.waiting {
            return;
        }
        m.error = None;
        match busy {
            Some(_) => m.busy = busy,
            None => m.waiting = true,
        }
    }
    let _ = wake.send(());
    let (shared, wake) = (shared.clone(), wake.clone());
    std::thread::spawn(move || {
        let result = job(&shared);
        let failure = {
            let mut m = lock(&shared);
            m.waiting = false;
            if busy.is_some() {
                m.busy = None;
                // L'état d'avant ne vaut plus rien.
                m.answered = None;
                m.since = None;
            }
            let failure = result.err().map(|e| format!("{e:#}"));
            if visible { m.error = failure; None } else { failure }
        };
        let _ = wake.send(());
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
    run(shared, wake, None, visible, move |shared| {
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
    run(shared, wake, Some("starting"), visible, |_| os::start_server());
}

pub fn stop(shared: &Shared, wake: &Sender<()>, visible: bool) {
    run(shared, wake, Some("stopping"), visible, |_| os::stop_server());
}

pub fn restart(shared: &Shared, wake: &Sender<()>, visible: bool) {
    run(shared, wake, Some("restarting"), visible, |_| os::restart_server());
}

pub fn set_startup(shared: &Shared, wake: &Sender<()>, visible: bool, on: bool) {
    run(shared, wake, None, visible, move |_| os::set_startup(on));
}

/// Admin arrêté : il démarre, puis sa page s'ouvre.
pub fn open_admin(shared: &Shared, wake: &Sender<()>, visible: bool, page: String) {
    if lock(shared).services.is_some_and(|s| s.1 == State::Stopped) {
        run(shared, wake, Some("startingAdmin"), visible, move |_| {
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
    run(shared, wake, Some("resetting"), visible, |shared| {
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
    run(shared, wake, Some("updating"), visible, |_| {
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

    #[test]
    fn une_action_a_la_fois() {
        let shared = Shared::default();
        let (wake, _keep) = std::sync::mpsc::channel();
        lock(&shared).busy = Some("stopping");
        run(&shared, &wake, None, true, |_| panic!("ne doit pas partir"));
        assert_eq!(lock(&shared).input()["busy"], "stopping");
    }
}
