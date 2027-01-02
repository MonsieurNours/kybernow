//! Les appareils proches, avec le cœur : l'attente (`near::Watch`), et chaque appel sur son fil. Commun aux couches appareil
//! de Linux et de LG ; les règles sont dans [`crate::near`].

use std::collections::HashMap;
use std::sync::Arc;

use kybernow_core::console::{Console, DeviceInfo};
use kybernow_core::near::{self, Computer, DeviceInfoEq, Hello, Listener, News, Size, Watch, What};
use kybernow_core::profile::Capabilities;
use serde_json::{Value, json};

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
    /// Ce que cet appareil lit : le format d'une session se vérifie avant de l'ouvrir.
    reads: Capabilities,
}

impl Desk {
    pub fn new(say: impl Fn(Heard) + Send + Sync + 'static) -> Desk {
        Desk { say: Arc::new(say), watch: None, consoles: HashMap::new(), looking: false, reads: Capabilities::default() }
    }

    /// À chaque passage : ne refait rien tant que rien ne change. `free` : aucune session, l'appareil peut devenir un écran ou
    /// recevoir celle d'un autre.
    pub fn present(&mut self, l: Vec<Followed>, device: DeviceInfo, screen: (u32, u32, u32), free: bool, reads: Capabilities) {
        self.reads = reads;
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
        let hello = Hello { device: DeviceInfoEq(device), screen: Some(Size { width: screen.0, height: screen.1, refresh: screen.2, hdr: false }), can: if free { vec![What::Screen, What::Session] } else { Vec::new() } };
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
        let reads = self.reads;
        let run = move || {
            let reply = asks(&call, reads, |c| serde_json::from_str(&near::call_json(console.as_deref(), &c.to_string())).unwrap_or(Value::Null));
            say(Heard::Reply { computer, then, reply });
        };
        if let Err(e) = std::thread::Builder::new().name("near".into()).spawn(run) { log::warn!("appareils proches : fil refusé ({e})") }
    }
}

/// Un appel. Une session que cet appareil ne lirait pas ne s'ouvre pas : l'ordinateur l'apprend, et la personne aussi.
fn asks(call: &Value, reads: Capabilities, mut core: impl FnMut(&Value) -> Value) -> Value {
    let mine = serde_json::from_value::<near::Mine>(call["mine"].clone()).ok().filter(|_| call["call"] == "open");
    if let Some(m) = mine.filter(|m| !m.readable(reads)) {
        core(&json!({ "call": "unreadable", "ask": m.id }));
        return json!({ "code": 1, "kind": "format", "error": crate::near::word("take_format", &[]) });
    }
    core(call)
}

/// L'écran que la Station vient de faire, tel que la session du cœur le veut.
pub fn opened(v: &Value) -> Option<near::Opened> {
    serde_json::from_value(v.clone()).ok()
}

/// La taille à laquelle le décodeur s'ouvre : celle de l'image qui arrive. Un passage commence par l'image de l'autre appareil ;
/// la session prend la taille d'ici ensuite, et l'app l'apprend comme d'habitude.
pub fn first_mode(opened: Option<&near::Opened>, own: (u32, u32, u32)) -> (u32, u32, u32) {
    opened.map_or(own, |o| (o.display.width, o.display.height, o.display.refresh))
}

/// Ce qu'annonce une Station.
pub fn able(info: &kybernow_core::console::Info) -> crate::near::Able {
    info.near.as_ref().map_or(Default::default(), |n| crate::near::Able { screen: n.can(What::Screen), during: n.during(What::Screen), session: n.can(What::Session), passes: n.during(What::Session) })
}


#[cfg(test)]
mod tests {
    use super::*;

    /// Le format se vérifie avant d'ouvrir : illisible, le jeton n'est pas échangé et l'ordinateur l'apprend.
    #[test]
    fn une_image_illisible_n_ouvre_rien() {
        let caps = |av1| Capabilities { hevc: true, hevc444: false, av1, hdr: false, pyrowave: false };
        let call = |image: Value| json!({ "call": "open", "ticket": "t", "mine": { "id": "q", "what": "session", "state": "accepted", "image": image } });
        let run = |c: &Value, av1| {
            let mut sent = Vec::new();
            let r = asks(c, caps(av1), |c| { sent.push(c["call"].as_str().unwrap().to_string()); json!({ "code": 0 }) });
            (sent, r)
        };
        for image in [json!({ "codec": "av1" }), json!({ "codec": "hevc", "yuv444": true }), json!({ "codec": "pyrowave" })] {
            let (sent, r) = run(&call(image), false);
            assert!(sent == ["unreadable"] && r["kind"] == "format" && r["error"].as_str().unwrap().contains("Reprendre la main"), "{r}");
        }
        assert_eq!(run(&call(json!({ "codec": "av1" })), true).0, ["open"]);
        assert_eq!(run(&call(Value::Null), false).0, ["open"], "inconnu, il se regarde");
        assert_eq!(run(&json!({ "call": "open", "ticket": "t" }), false).0, ["open"], "un écran a le format de cet appareil");
    }

    /// Un passage ouvre le décodeur à la taille de l'image de l'autre appareil ; tout le reste, à celle d'ici.
    #[test]
    fn un_passage_s_ouvre_a_la_taille_de_l_image_recue() {
        let o = opened(&json!({
            "near": "q", "secret": "s", "what": "bring", "display": { "id": 101, "width": 2752, "height": 2064, "refresh": 60, "hdr": false },
            "kyber": { "port": 8080, "fingerprint": "f", "token": "t", "expires": 120 }
        })).unwrap();
        assert!(o.moves() && first_mode(Some(&o), (3840, 2160, 120)) == (2752, 2064, 60));
        assert_eq!(first_mode(None, (3840, 2160, 120)), (3840, 2160, 120));
    }
}
