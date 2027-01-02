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

/// À chaque tour de boucle.
pub fn turn(app: &mut App, device: impl FnOnce(&App) -> DeviceInfo) -> Vec<Action> {
    let mut acts = app.near_hide(AWAY.get());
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
        desk.present(l, device(app), (app.tv.panel.0, app.tv.panel.1, app.tv.refresh.clamp(30, 120)), app.near_free() && app.tv.decoder, kybernow_core::profile::Capabilities { hdr: app.tv.hdr_decoder, ..super::session::guest_capabilities(app.tv.av1) });
    });
    acts
}

pub fn ask(a: kybernow_ui::near::Ask) {
    DESK.with_borrow(|d| if let Some((desk, _)) = d { desk.ask(a) });
}
pub fn look(on: bool) {
    DESK.with_borrow_mut(|d| if let Some((desk, _)) = d { desk.look(on) });
}
thread_local! {
    static AWAY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// L'app revient devant.
pub fn back() {
    AWAY.set(false);
}
/// Une autre app passe devant, ou la télé s'éteint : ses ordinateurs ne la montrent plus, ce qui s'ouvrait s'annule et un
/// écran en plus se retire. Tout de suite : la boucle peut s'arrêter là.
pub fn leave(app: &mut App) -> Vec<Action> {
    AWAY.set(true);
    let acts = app.near_hide(true);
    DESK.with_borrow_mut(|d| if let Some((desk, _)) = d { desk.leave() });
    acts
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
