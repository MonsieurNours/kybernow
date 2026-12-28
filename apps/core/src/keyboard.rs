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
