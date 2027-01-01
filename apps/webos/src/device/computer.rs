//! Les réglages de l'ordinateur, demandés à sa Station (`kybernow_ui::computer_core`) ; ici, le chemin vers elle.

use std::sync::mpsc::Sender;

pub use kybernow_ui::computer_core::rights;

use super::Event;
use super::accounts::{admin, console_of};
use crate::computer::{Ask, Reply};
use crate::model::Host;

/// `away` : l'ordinateur n'est joignable que par le relais.
pub fn ask(host: Host, away: bool, ask: Ask, tx: Sender<Event>) {
    kybernow_ui::computer_core::queue(&ask.clone(), move || {
        let c = if away { admin(&host, true) } else { console_of(&host) };
        let say = |reply: Reply| {
            let _ = tx.send(Event::Computer { host: host.id.clone(), reply });
            super::sdl::wake_main();
        };
        kybernow_ui::computer_core::ask(&c, away, ask, &say);
    });
}
