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

use crate::rules::keyboard::{AutoKeyboard, Field, Order, Said};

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

    pub(crate) fn by_hand(&self, open: bool) {
        self.rules.lock().unwrap().by_hand(open);
    }

    pub(crate) fn letters(&self) -> Option<Order> {
        self.rules.lock().unwrap().letters()
    }

    pub(crate) fn tap_goes_through(&self) -> bool {
        self.rules.lock().unwrap().tap_goes_through()
    }

    pub(crate) fn hears(&self, said: Said) -> Option<Order> {
        let now = self.now();
        self.rules.lock().unwrap().hears(said, now)
    }
}

/// L'événement de Kyber, pour la règle.
pub(crate) fn said(field: &kyclient::TextField) -> Said {
    Said {
        field: Field::parse(field.kind.as_str()),
        locked: field.locked,
        clicks: field.clicks,
        clicked: field.clicked,
    }
}

#[cfg(test)]
mod tests {
    use super::said;
    use kybernow_rules::keyboard::{AutoKeyboard, Field, Keys, Order, Said};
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
                        Said {
                            field: Field::parse(step["field"].as_str().unwrap()),
                            locked: step["locked"].as_bool().unwrap_or(false),
                            clicks: step["clicks"].as_bool().unwrap_or(true),
                            clicked: step["clicked"].as_bool().unwrap_or(false),
                        },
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

    /// Les mots de la Station tels qu'elle les envoie quand l'ordinateur se
    /// verrouille en cours de session sans que personne ait cliqué (essai du
    /// même nom dans le correctif Kyber 0093, `text_field/mod.rs`) : rien ne
    /// s'ouvre avant un toucher.
    #[test]
    fn locked_later_without_a_click() {
        const SENT: &str = r#"{"kind":"unknown","locked":false,"clicks":true,"clicked":false}
{"kind":"password","locked":true,"clicks":true,"clicked":false}
{"kind":"password","locked":true,"clicks":true,"clicked":true}
{"kind":"unknown","locked":false,"clicks":true,"clicked":false}"#;
        let said: Vec<Said> = SENT
            .lines()
            .map(|line| said(&serde_json::from_str(line).unwrap()))
            .collect();
        let mut k = AutoKeyboard::new(true);
        assert_eq!(k.hears(said[0], 0), None);
        assert_eq!(k.hears(said[1], 600_000), None);
        k.aimed(700_000);
        assert_eq!(k.hears(said[2], 700_200), Some(Order::Open(Keys::Password)));
        assert_eq!(k.hears(said[3], 710_000), Some(Order::Close));
        // Verrouillé dès le début : c'est son premier mot.
        let mut k = AutoKeyboard::new(true);
        assert_eq!(k.hears(said[1], 0), Some(Order::Open(Keys::Password)));
    }
}
