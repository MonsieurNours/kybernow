//! Le thème du bureau, clair ou sombre, par le portail (`org.freedesktop.appearance`) : lu au lancement, puis suivi. Un
//! bureau qui ne le dit pas : sombre, comme avant la 0.90.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static LIGHT: AtomicBool = AtomicBool::new(false);

const TO: &str = "org.freedesktop.portal.Desktop";
const AT: &str = "/org/freedesktop/portal/desktop";
const WHAT: &str = "org.freedesktop.portal.Settings";

/// Le bureau est en clair.
pub fn light() -> bool {
    LIGHT.load(Ordering::Relaxed)
}

/// Le nombre, d'une valeur rangée dans une ou deux enveloppes.
fn number(v: &zbus::zvariant::Value) -> Option<u32> {
    match v { zbus::zvariant::Value::Value(v) => number(v), zbus::zvariant::Value::U32(n) => Some(*n), _ => None }
}

/// Lit le thème, le temps d'un instant au plus pour ne pas ouvrir la fenêtre dans le mauvais, puis le suit sur un fil.
pub fn start() {
    let (ready, first) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let follow = || -> zbus::Result<()> {
            let c = zbus::blocking::Connection::session()?;
            let p = zbus::blocking::Proxy::new(&c, TO, AT, WHAT)?;
            // 1 : sombre, 2 : clair, 0 : pas de préférence, soit clair sur un bureau.
            let v: zbus::zvariant::OwnedValue = p.call("Read", &("org.freedesktop.appearance", "color-scheme"))?;
            LIGHT.store(number(&v).is_some_and(|n| n != 1), Ordering::Relaxed);
            let _ = ready.send(());
            for m in p.receive_signal("SettingChanged")? {
                let Ok((space, key, v)) = m.body().deserialize::<(String, String, zbus::zvariant::OwnedValue)>() else { continue };
                if space == "org.freedesktop.appearance" && key == "color-scheme" { LIGHT.store(number(&v).is_some_and(|n| n != 1), Ordering::Relaxed) }
            }
            Ok(())
        };
        if let Err(e) = follow() { log::info!("thème du bureau : inconnu ({e})") }
    });
    let _ = first.recv_timeout(Duration::from_millis(400));
}
