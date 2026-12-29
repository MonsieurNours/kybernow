//! Le premier accès, pendant que l'installation se termine : le mot de passe
//! choisi (« Avec un mot de passe ») et le premier appareil, par les routes
//! locales d'Admin (jeton local et jeton de l'installateur, `account::Admin`).
//!
//! L'installation part dès « Installer », avec un mot de passe d'Admin tiré au
//! hasard : fermée en route, la Station reste protégée. Le choix de la personne
//! le remplace quand Admin a démarré.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::account::{Admin, Coordinator, Refusal};

const POLL_EVERY: Duration = Duration::from_millis(1200);
/// Un premier démarrage d'Admin sur un ordinateur lent a pris 78 s.
const PATIENCE: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum FirstEvent {
    PasswordSet,
    /// `late` : Admin n'a pas répondu à temps ; sinon il a refusé, et `message` dit pourquoi.
    PasswordFailed { message: String, late: bool },
    /// Un appareil demande l'accès ; `code` est le même que sur son écran.
    DeviceRequest { id: String, name: String, code: String },
    /// La demande affichée a expiré, ou l'appareil l'a retirée.
    DeviceGone,
    DeviceAdded { name: String },
    DeviceFailed { message: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "cmd", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum FirstCommand {
    LocalPassword { password: String },
    DeviceWatch { on: bool },
    DeviceAnswer { id: String, name: String, accept: bool, trust: bool },
}

pub type Emit = Arc<dyn Fn(FirstEvent) + Send + Sync>;

#[derive(Clone)]
pub struct First {
    emit: Emit,
    accounts: Coordinator,
    /// Le guet en cours : un autre, ou « Plus tard », le remplace.
    watch: Arc<AtomicU64>,
    /// Le dernier mot de passe choisi l'emporte.
    password: Arc<AtomicU64>,
    /// Admin a démarré et n'a pas encore pris le mot de passe choisi.
    waiting: Arc<AtomicBool>,
}

impl First {
    pub fn new(emit: Emit, accounts: Coordinator) -> First {
        First { emit, accounts, watch: Arc::default(), password: Arc::default(), waiting: Arc::default() }
    }

    /// Vrai tant que le mot de passe choisi attend Admin : la fenêtre ne se
    /// ferme pas, la Station garderait celui tiré au hasard. Au plus [`PATIENCE`].
    pub fn waiting(&self) -> Arc<AtomicBool> {
        self.waiting.clone()
    }

    pub fn handle(&self, command: FirstCommand) {
        let me = self.clone();
        match command {
            FirstCommand::LocalPassword { password } => {
                let turn = next(&self.password);
                std::thread::spawn(move || me.set_password(turn, &password));
            }
            FirstCommand::DeviceWatch { on } => {
                let turn = next(&self.watch);
                if on {
                    std::thread::spawn(move || me.follow(turn));
                }
            }
            FirstCommand::DeviceAnswer { id, name, accept, trust } => {
                std::thread::spawn(move || {
                    let sent = Admin::locate().and_then(|a| a.answer_device(&id, accept, trust));
                    match sent {
                        Ok(_) if accept => (me.emit)(FirstEvent::DeviceAdded { name }),
                        Ok(_) => {}
                        Err(e) => (me.emit)(FirstEvent::DeviceFailed { message: plain(&e) }),
                    }
                });
            }
        }
    }

    fn set_password(&self, turn: u64, password: &str) {
        let alive = || self.password.load(Ordering::SeqCst) == turn;
        while !self.accounts.is_admin_ready() {
            if !alive() {
                return;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        self.waiting.store(true, Ordering::SeqCst);
        let event = confirm(&alive, PATIENCE, Duration::from_secs(1), || Admin::locate().and_then(|a| a.set_password(password)));
        // Un choix plus récent attend à son tour.
        if let Some(event) = event {
            self.waiting.store(false, Ordering::SeqCst);
            (self.emit)(event);
        }
    }

    /// Montre la plus récente des demandes, et dit quand elle disparaît.
    fn follow(&self, turn: u64) {
        let mut shown: Option<String> = None;
        while self.watch.load(Ordering::SeqCst) == turn {
            if self.accounts.is_admin_ready()
                && let Ok(state) = Admin::locate().and_then(|a| a.station())
            {
                let ids = request_ids(&state);
                if self.watch.load(Ordering::SeqCst) != turn {
                    return;
                }
                if shown.as_ref().is_some_and(|id| !ids.contains(id)) {
                    shown = None;
                    (self.emit)(FirstEvent::DeviceGone);
                }
                if shown.is_none()
                    && let Some(event @ FirstEvent::DeviceRequest { .. }) = latest(&state)
                {
                    if let FirstEvent::DeviceRequest { id, .. } = &event {
                        shown = Some(id.clone());
                    }
                    (self.emit)(event);
                }
            }
            std::thread::sleep(POLL_EVERY);
        }
    }
}

/// Redemande jusqu'à la confirmation d'Admin, son refus, ou la fin de la patience.
fn confirm(alive: &dyn Fn() -> bool, patience: Duration, pause: Duration, mut ask: impl FnMut() -> Result<Value>) -> Option<FirstEvent> {
    let deadline = Instant::now() + patience;
    loop {
        let result = ask();
        if !alive() {
            return None;
        }
        match result {
            Ok(_) => return Some(FirstEvent::PasswordSet),
            // Un refus d'Admin (trop court) est définitif ; le reste, Admin qui démarre.
            Err(e) => {
                let refused = e.downcast_ref::<Refusal>().is_some_and(|r| r.status == 400);
                if refused || Instant::now() >= deadline {
                    return Some(FirstEvent::PasswordFailed { message: plain(&e), late: !refused });
                }
            }
        }
        std::thread::sleep(pause);
    }
}

fn next(counter: &AtomicU64) -> u64 {
    counter.fetch_add(1, Ordering::SeqCst) + 1
}

/// Un refus d'Admin en clair, sans son code.
fn plain(e: &anyhow::Error) -> String {
    e.downcast_ref::<Refusal>().map_or_else(|| format!("{e:#}"), |r| r.message.clone())
}

fn request_ids(state: &Value) -> Vec<String> {
    state["pair_requests"].as_array().into_iter().flatten().filter_map(|r| r["id"].as_str().map(str::to_string)).collect()
}

/// La demande la plus récente d'un état d'Admin (`GET /api/local/state`), avec son code.
pub fn latest(state: &Value) -> Option<FirstEvent> {
    state["pair_requests"].as_array()?.iter().find_map(|r| {
        Some(FirstEvent::DeviceRequest { id: r["id"].as_str()?.into(), name: r["name"].as_str()?.into(), code: r["code"].as_str()?.into() })
    })
}

impl Admin {
    /// L'état de la Station pour l'icône : les demandes d'accès y sont.
    pub fn station(&self) -> Result<Value> {
        self.call("GET", "/api/local/state", None, Duration::from_secs(5))
    }

    pub fn set_password(&self, password: &str) -> Result<Value> {
        self.call("PUT", "/api/local/password", Some(json!({ "password": password })), Duration::from_secs(15))
    }

    /// Répond à une demande. Avec le jeton de l'installateur, l'appareil accepté
    /// devient « de confiance » ; sans lui, il l'est comme depuis l'icône.
    pub fn answer_device(&self, id: &str, accept: bool, trust: bool) -> Result<Value> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')) {
            anyhow::bail!("demande illisible");
        }
        let path = format!("/api/local/pair/{id}/{}", if accept { "accept" } else { "refuse" });
        self.call_as("POST", &path, None, Duration::from_secs(20), trust)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_demande_la_plus_recente_avec_son_code() {
        let state = json!({ "pair_requests": [
            { "id": "b2", "name": "iPhone", "code": "418 207" },
            { "id": "a1", "name": "Télé", "code": "111 222" },
        ] });
        assert_eq!(latest(&state), Some(FirstEvent::DeviceRequest { id: "b2".into(), name: "iPhone".into(), code: "418 207".into() }));
        assert_eq!(request_ids(&state), ["b2", "a1"]);
        // Pendant un prêt, Admin tait le code : rien à comparer, rien à montrer ici.
        assert_eq!(latest(&json!({ "pair_requests": [{ "id": "c3", "name": "x" }] })), None);
        assert_eq!(latest(&json!({})), None);
    }

    #[test]
    fn le_mot_de_passe_attend_la_confirmation() {
        let ms = Duration::from_millis;
        let mut asked = 0;
        let starting = |asked: &mut u32, ok_at: u32| {
            *asked += 1;
            if *asked >= ok_at { Ok(Value::Null) } else { Err(anyhow::anyhow!("Admin démarre")) }
        };
        assert_eq!(confirm(&|| true, ms(5000), ms(1), || starting(&mut asked, 4)), Some(FirstEvent::PasswordSet));
        assert_eq!(asked, 4);
        // Rien ne vient : on le dit, et ce n'est pas un refus.
        let late = confirm(&|| true, ms(20), ms(5), || Err(anyhow::anyhow!("muet")));
        assert_eq!(late, Some(FirstEvent::PasswordFailed { message: "muet".into(), late: true }));
        // Un autre mot de passe choisi entre-temps : celui-ci se tait.
        assert_eq!(confirm(&|| false, ms(5000), ms(1), || Ok(Value::Null)), None);
    }

    #[test]
    fn messages_de_la_fenetre() {
        let c: FirstCommand = serde_json::from_str(r#"{"cmd":"deviceAnswer","id":"a1","name":"iPhone","accept":true,"trust":false}"#).unwrap();
        assert_eq!(c, FirstCommand::DeviceAnswer { id: "a1".into(), name: "iPhone".into(), accept: true, trust: false });
        assert!(serde_json::from_str::<FirstCommand>(r#"{"cmd":"runChecks"}"#).is_err());
        assert_eq!(serde_json::to_string(&FirstEvent::DeviceGone).unwrap(), r#"{"type":"deviceGone"}"#);
    }
}
