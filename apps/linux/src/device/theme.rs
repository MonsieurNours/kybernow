//! Ce que le bureau demande, lu au portail au lancement puis suivi : clair ou sombre, contraste fort, moins
//! d'animations, textes plus grands. Un bureau qui ne dit rien : sombre, comme avant la 0.90, et rien d'autre.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use zbus::zvariant::{OwnedValue, Value};

static LIGHT: AtomicBool = AtomicBool::new(false);
static CONTRAST: AtomicBool = AtomicBool::new(false);
static STILL: AtomicBool = AtomicBool::new(false);
/// L'agrandissement des textes, en centièmes.
static TEXT: AtomicU32 = AtomicU32::new(100);

const TO: &str = "org.freedesktop.portal.Desktop";
const AT: &str = "/org/freedesktop/portal/desktop";
const WHAT: &str = "org.freedesktop.portal.Settings";

/// Les réglages lus : ceux que tous les bureaux partagent, puis ceux de GNOME et de KDE.
const READ: [(&str, &str); 7] = [
    ("org.freedesktop.appearance", "color-scheme"),
    ("org.freedesktop.appearance", "contrast"),
    ("org.freedesktop.appearance", "reduced-motion"),
    ("org.gnome.desktop.a11y.interface", "high-contrast"),
    ("org.gnome.desktop.interface", "enable-animations"),
    ("org.gnome.desktop.interface", "text-scaling-factor"),
    ("org.kde.kdeglobals.KDE", "AnimationDurationFactor"),
];

/// Ce que le bureau préfère.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wishes {
    pub light: bool,
    pub contrast: bool,
    pub still: bool,
    pub text: f32,
}

pub fn wishes() -> Wishes {
    Wishes { light: LIGHT.load(Ordering::Relaxed), contrast: CONTRAST.load(Ordering::Relaxed), still: STILL.load(Ordering::Relaxed), text: TEXT.load(Ordering::Relaxed) as f32 / 100.0 }
}

/// Un nombre, un oui ou un non, un texte qui dit un nombre, rangé dans une ou deux enveloppes.
fn number(v: &Value) -> Option<f64> {
    Some(match v {
        Value::Value(v) => return number(v),
        Value::U32(n) => f64::from(*n),
        Value::I32(n) => f64::from(*n),
        Value::F64(n) => *n,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Str(s) => return s.parse().ok(),
        _ => return None,
    })
}

fn take(key: &str, n: f64) {
    match key {
        // 1 : sombre, 2 : clair, 0 : pas de préférence, soit clair sur un bureau.
        "color-scheme" => LIGHT.store(n != 1.0, Ordering::Relaxed),
        "contrast" | "high-contrast" => CONTRAST.store(n == 1.0, Ordering::Relaxed),
        "reduced-motion" => STILL.store(n == 1.0, Ordering::Relaxed),
        "enable-animations" | "AnimationDurationFactor" => STILL.store(n == 0.0, Ordering::Relaxed),
        "text-scaling-factor" => TEXT.store((n.clamp(1.0, 2.0) * 100.0) as u32, Ordering::Relaxed),
        _ => {}
    }
}

/// Lit les préférences, le temps d'un instant au plus pour ne pas ouvrir la fenêtre dans le mauvais thème, puis les suit.
pub fn start() {
    let (ready, first) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let follow = || -> zbus::Result<()> {
            let c = zbus::blocking::Connection::session()?;
            let p = zbus::blocking::Proxy::new(&c, TO, AT, WHAT)?;
            let changes = p.receive_signal("SettingChanged")?;
            for (space, key) in READ {
                if let Ok(v) = p.call::<_, _, OwnedValue>("Read", &(space, key))
                    && let Some(n) = number(&v)
                {
                    // Une préférence partagée absente ou neutre n'efface pas celle du bureau.
                    if key != "high-contrast" || n == 1.0 { take(key, n) }
                }
            }
            let _ = ready.send(());
            for m in changes {
                let Ok((space, key, v)) = m.body().deserialize::<(String, String, OwnedValue)>() else { continue };
                if READ.contains(&(&space, &key)) && let Some(n) = number(&v) { take(&key, n) }
            }
            Ok(())
        };
        if let Err(e) = follow() { log::info!("préférences du bureau : inconnues ({e})") }
    });
    let _ = first.recv_timeout(Duration::from_millis(400));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_preferences_du_bureau() {
        assert_eq!(number(&Value::Value(Box::new(Value::Value(Box::new(Value::U32(2)))))), Some(2.0));
        assert_eq!((number(&Value::from("0")), number(&Value::from(false))), (Some(0.0), Some(0.0)));
        take("color-scheme", 0.0);
        take("contrast", 1.0);
        take("enable-animations", 0.0);
        take("text-scaling-factor", 1.25);
        assert_eq!(wishes(), Wishes { light: true, contrast: true, still: true, text: 1.25 });
        take("color-scheme", 1.0);
        take("contrast", 0.0);
        take("enable-animations", 1.0);
        take("text-scaling-factor", 0.8);
        assert_eq!(wishes(), Wishes { light: false, contrast: false, still: false, text: 1.0 });
    }
}
