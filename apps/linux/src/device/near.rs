//! Les appareils proches (docs/ecran-en-plus.md), côté appareil : l'écoute du cœur, et chaque appel hors du fil de
//! l'interface. Les règles sont dans `kybernow_ui::near`, leur effet sur l'app dans `crate::near`.

use std::cell::RefCell;
use std::sync::Mutex;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use kybernow_core::console::DeviceInfo;
use kybernow_ui::near_core::{Desk, Followed, Heard};

use super::Event;
use crate::app::{Action, App};

thread_local! {
    static DESK: RefCell<Option<(Desk, Instant)>> = const { RefCell::new(None) };
}

/// Ce que l'app présente se relit à ce rythme ; rien ne part tant que rien ne change.
const READS: Duration = Duration::from_millis(400);

pub fn start(tx: Sender<Event>) {
    let tx = Mutex::new(tx);
    let desk = Desk::new(move |h| { let _ = tx.lock().unwrap().send(Event::Near(h)); });
    DESK.set(Some((desk, Instant::now() - READS)));
}

/// À chaque tour de boucle. `unseen` : toutes les fenêtres de l'app sont cachées ou réduites.
pub fn turn(app: &mut App, unseen: bool, device: impl FnOnce(&App) -> DeviceInfo) -> Vec<Action> {
    // Une session ordinaire réduite reste un appareil occupé, que l'on peut joindre.
    let only = app.near_idle();
    let locked = super::lock::locked();
    app.near.asks = locked.is_none();
    let mut acts = app.near_hide(unseen && only || locked == Some(true) || app.screen == crate::app::Screen::Standby);
    acts.extend(app.near_turn());
    DESK.with_borrow_mut(|d| {
        let Some((desk, at)) = d.as_mut().filter(|d| d.1.elapsed() >= READS) else { return };
        *at = Instant::now();
        if app.near_hidden { return desk.leave() }
        let hosts: Vec<crate::model::Host> = app.near_computers().into_iter().cloned().collect();
        let l = hosts.into_iter().map(|h| {
            let away = app.near_far(&h.id);
            let (host, path) = (h.clone(), format!("{}:{}:{}:{:?}:{away}:{}", h.address, h.port, h.user, h.fingerprint, super::accounts::access(&h.id).is_some()));
            Followed { id: h.id.clone(), path, make: Box::new(move || if away { super::accounts::admin(&host, true) } else { super::accounts::console_of(&host) }) }
        }).collect();
        let m = &app.machine;
        desk.present(l, device(app), (m.display.0, m.display.1, m.refresh.max(30)), app.near_free(), super::session::guest_capabilities(m));
    });
    acts
}

pub fn ask(a: kybernow_ui::near::Ask) {
    DESK.with_borrow(|d| if let Some((desk, _)) = d { desk.ask(a) });
}
pub fn look(on: bool) {
    DESK.with_borrow_mut(|d| if let Some((desk, _)) = d { desk.look(on) });
}
/// L'app se ferme : ses ordinateurs ne la montrent plus.
pub fn leave() {
    DESK.with_borrow_mut(|d| if let Some((desk, _)) = d { desk.leave() });
}

/// Ce qui revient du cœur.
pub fn heard(app: &mut App, h: Heard) -> Vec<Action> {
    match h {
        Heard::News { computer, news } => app.near_heard(&computer, news.as_ref()),
        Heard::Reply { computer, then, reply } => {
            let l = app.near.answered(&computer, then, &reply);
            app.near_do(l)
        }
    }
}
