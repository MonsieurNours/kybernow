//! Les appareils proches, avec le cœur : l'attente (`near::Watch`), et chaque appel sur son fil. Commun aux couches appareil
//! de Linux et de LG ; les règles sont dans [`crate::near`].

use std::collections::HashMap;
use std::sync::Arc;

use kybernow_core::console::{Console, DeviceInfo};
use kybernow_core::near::{self, Computer, DeviceInfoEq, Hello, Listener, News, Size, Watch, What};
use serde_json::Value;

use crate::near::{Ask, Then};

/// Ce qui revient à l'app.
#[derive(Debug)]
pub enum Heard {
    News { computer: String, news: Option<Value> },
    Reply { computer: String, then: Then, reply: Value },
}

type Say = Arc<dyn Fn(Heard) + Send + Sync>;

struct Ears(Say);

impl Listener for Ears {
    fn on_near(&self, computer: &str, news: Option<News>) {
        (self.0)(Heard::News { computer: computer.into(), news: news.and_then(|n| serde_json::to_value(n).ok()) });
    }
}

/// Un ordinateur à suivre ; `path` : ce qui, changé, demande une autre console (adresse, compte, relais).
pub struct Followed {
    pub id: String,
    pub path: String,
    pub make: Box<dyn FnOnce() -> Console>,
}

/// L'attente de l'app, et les consoles qu'elle garde.
pub struct Desk {
    say: Say,
    watch: Option<Watch>,
    consoles: HashMap<String, (String, Arc<Console>)>,
    looking: bool,
}

impl Desk {
    pub fn new(say: impl Fn(Heard) + Send + Sync + 'static) -> Desk {
        Desk { say: Arc::new(say), watch: None, consoles: HashMap::new(), looking: false }
    }

    /// À chaque passage : ne refait rien tant que rien ne change. `free` : aucune session, l'appareil peut devenir un écran.
    pub fn present(&mut self, l: Vec<Followed>, device: DeviceInfo, screen: (u32, u32, u32), free: bool) {
        let mut changed = self.consoles.len() != l.len();
        let mut kept = HashMap::new();
        for f in l {
            let same = self.consoles.remove(&f.id).filter(|c| c.0 == f.path);
            changed |= same.is_none();
            kept.insert(f.id, same.unwrap_or_else(|| (f.path, Arc::new((f.make)()))));
        }
        self.consoles = kept;
        if self.consoles.is_empty() {
            self.watch = None;
            return;
        }
        let hello = Hello { device: DeviceInfoEq(device), screen: Some(Size { width: screen.0, height: screen.1, refresh: screen.2, hdr: false }), can: if free { vec![What::Screen] } else { Vec::new() } };
        let computers = || self.consoles.iter().map(|(id, c)| Computer { id: id.clone(), console: c.1.clone() }).collect();
        match &self.watch {
            Some(w) => {
                if changed { w.computers(computers()) }
                w.present(hello);
            }
            None => {
                let w = Watch::start(computers(), hello, Arc::new(Ears(self.say.clone())));
                if self.looking { w.look(true) }
                self.watch = Some(w);
            }
        }
    }

    /// L'app n'est plus devant : elle le dit à ses ordinateurs.
    pub fn leave(&mut self) {
        self.watch = None;
    }

    /// La liste des appareils prêts ne se demande que pendant qu'on la regarde.
    pub fn look(&mut self, on: bool) {
        if std::mem::replace(&mut self.looking, on) != on && let Some(w) = &self.watch { w.look(on) }
    }

    /// Un appel, hors du fil de l'interface.
    pub fn ask(&self, ask: Ask) {
        let Ask::Call { computer, call, then } = ask;
        let (say, console) = (self.say.clone(), self.consoles.get(&computer).map(|c| c.1.clone()));
        let run = move || {
            let reply = serde_json::from_str(&near::call_json(console.as_deref(), &call.to_string())).unwrap_or(Value::Null);
            say(Heard::Reply { computer, then, reply });
        };
        if let Err(e) = std::thread::Builder::new().name("near".into()).spawn(run) { log::warn!("appareils proches : fil refusé ({e})") }
    }
}

/// L'écran que la Station vient de faire, tel que la session du cœur le veut.
pub fn opened(v: &Value) -> Option<near::Opened> {
    serde_json::from_value(v.clone()).ok()
}

/// Ce qu'annonce une Station.
pub fn able(info: &kybernow_core::console::Info) -> crate::near::Able {
    info.near.as_ref().map_or(Default::default(), |n| crate::near::Able { screen: n.can(What::Screen), during: n.during(What::Screen) })
}

