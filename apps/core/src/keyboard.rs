//! Le clavier de l'appareil ouvert et refermé d'après le champ de texte de
//! l'ordinateur (docs/clavier-automatique.md). Les règles sont dans
//! [`crate::rules::keyboard`] ; ici, ce qui les relie à une session : les
//! clics de la chaîne d'entrées (toucher, Pencil, souris), ce que dit
//! l'ordinateur, et l'app par [`crate::session::Platform::on_keyboard`].
//!
//! Du champ, l'app ne reçoit que le type, jamais le contenu, et rien n'en
//! est écrit au journal.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::rules::keyboard::{AutoKeyboard, Field, Order};

/// Une par session, gardé d'un démarrage de l'image à l'autre.
pub(crate) struct KeyboardLink {
    since: Instant,
    rules: Mutex<AutoKeyboard>,
}

impl KeyboardLink {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self {
            since: Instant::now(),
            rules: Mutex::new(AutoKeyboard::new(false)),
        })
    }

    fn now(&self) -> u64 {
        self.since.elapsed().as_millis() as u64
    }

    pub(crate) fn set_enabled(&self, enabled: bool) {
        self.rules.lock().unwrap().set_enabled(enabled);
    }

    /// Un clic part vers l'ordinateur.
    pub(crate) fn aimed(&self) {
        let now = self.now();
        self.rules.lock().unwrap().aimed(now);
    }

    /// À chaque tour de la session (100 ms).
    pub(crate) fn still(&self) -> Option<Order> {
        let now = self.now();
        self.rules.lock().unwrap().still(now)
    }

    pub(crate) fn by_hand(&self, open: bool) {
        self.rules.lock().unwrap().by_hand(open);
    }

    pub(crate) fn letters(&self) -> Option<Order> {
        self.rules.lock().unwrap().letters()
    }

    pub(crate) fn tap_goes_through(&self) -> bool {
        self.rules.lock().unwrap().tap_goes_through()
    }

    pub(crate) fn hears(&self, field: &str, locked: bool, clicks: bool) -> Option<Order> {
        let now = self.now();
        self.rules
            .lock()
            .unwrap()
            .hears(Field::parse(field), locked, clicks, now)
    }
}

#[cfg(test)]
mod tests {
    use kybernow_rules::keyboard::{AutoKeyboard, Field, Order};
    use serde_json::Value;

    /// `keyboard.json`, rejoué aussi par le client web.
    #[test]
    fn scenarios() {
        let all: Vec<Value> =
            serde_json::from_str(include_str!("../rules/src/keyboard.json")).unwrap();
        assert!(all.len() > 15);
        for scenario in &all {
            let name = scenario["name"].as_str().unwrap();
            let mut k = AutoKeyboard::new(scenario["enabled"].as_bool().unwrap_or(true));
            for (i, step) in scenario["steps"].as_array().unwrap().iter().enumerate() {
                let at = step["at"].as_u64().unwrap();
                let order = match step["do"].as_str().unwrap() {
                    "aim" => {
                        k.aimed(at);
                        None
                    }
                    "still" => k.still(at),
                    "open" => {
                        k.by_hand(true);
                        None
                    }
                    "fold" => {
                        k.by_hand(false);
                        None
                    }
                    "on" | "off" => {
                        k.set_enabled(step["do"] == "on");
                        None
                    }
                    "letters" => k.letters(),
                    "hear" => k.hears(
                        Field::parse(step["field"].as_str().unwrap()),
                        step["locked"].as_bool().unwrap_or(false),
                        step["clicks"].as_bool().unwrap_or(true),
                        at,
                    ),
                    other => panic!("{name} : {other}"),
                };
                let said = match order {
                    None => "nothing".to_string(),
                    Some(Order::Close) => "close".to_string(),
                    Some(Order::Open(keys)) => keys.code().to_string(),
                };
                assert_eq!(
                    said,
                    step["then"].as_str().unwrap_or("nothing"),
                    "{name}, étape {i}"
                );
                if let Some(through) = step["through"].as_bool() {
                    assert_eq!(k.tap_goes_through(), through, "{name}, étape {i} : toucher");
                }
            }
        }
    }
}
