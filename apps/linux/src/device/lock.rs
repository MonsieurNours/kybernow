//! L'écran de ce bureau est-il verrouillé ? GNOME et KDE le disent. Ailleurs, on ne le sait pas, et l'app pose ses questions au
//! lieu d'y répondre par un accord gardé (`kybernow_ui::near`).

use std::sync::atomic::{AtomicU8, Ordering};

/// 0 : on ne sait pas ; 1 : ouvert ; 2 : verrouillé.
static STATE: AtomicU8 = AtomicU8::new(0);

/// KDE, puis GNOME : le nom, l'objet et l'interface. Celui de KDE existe aussi sous GNOME, sans cette question.
const DESKS: [(&str, &str); 2] = [("org.freedesktop.ScreenSaver", "/ScreenSaver"), ("org.gnome.ScreenSaver", "/org/gnome/ScreenSaver")];

pub fn locked() -> Option<bool> {
    match STATE.load(Ordering::Relaxed) { 0 => None, n => Some(n == 2) }
}

/// Lit l'état, puis le suit. `never` : KyberNow Link OS n'a pas de verrouillage.
pub fn start(never: bool) {
    if never { return STATE.store(1, Ordering::Relaxed) }
    let take = |on: bool| {
        let now = 1 + u8::from(on);
        if STATE.swap(now, Ordering::Relaxed) != now { log::info!("bureau {}", if on { "verrouillé" } else { "ouvert" }) }
    };
    let follow = move || -> zbus::Result<()> {
        let c = zbus::blocking::Connection::session()?;
        let mut last = Ok(());
        for (name, path) in DESKS {
            let p = zbus::blocking::Proxy::new(&c, name, path, name)?;
            // Les changements d'abord : aucun ne se perd entre la lecture et le suivi.
            let changes = p.receive_signal("ActiveChanged")?;
            match p.call::<_, _, bool>("GetActive", &()) {
                Ok(on) => take(on),
                Err(e) => { last = Err(e); continue }
            }
            for m in changes { if let Ok(on) = m.body().deserialize::<bool>() { take(on) } }
            return Ok(());
        }
        last
    };
    std::thread::spawn(move || {
        if let Err(e) = follow() { log::info!("verrouillage du bureau : inconnu ({e})") }
        STATE.store(0, Ordering::Relaxed);
    });
}
