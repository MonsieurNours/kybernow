//! « L'ordinateur » pour les ponts des apps (Apple, Android) : les mêmes
//! appels et les mêmes réponses en JSON, pour que les deux ne puissent pas
//! dire autre chose que [`super`].

use serde_json::{Value, json};

use super::{Info, SettingsError, startup_off_warning};
use crate::console::Console;
use crate::i18n::Lang;

/// Ce que cet appareil peut faire, d'après la réponse d'`info` (JSON) :
/// `settings` (`open`, `lent`, `not_trusted`, `invited`, `station_too_old`),
/// `text`, la raison à montrer (vide si `open`), `restart`, `update`, `lend`,
/// et `startup_off`, à lire avant de couper « Démarrer la Station avec
/// l'ordinateur ». Illisible : rien d'ouvert.
pub fn rights_json(info_json: &str, lang: Lang) -> String {
    let info: Info = serde_json::from_str(info_json).unwrap_or_default();
    let access = info.settings_access();
    json!({
        "settings": access.kind(),
        "text": access.text(lang),
        "restart": info.can_restart(),
        "update": info.can_update(),
        "lend": info.can_lend(),
        "startup_off": startup_off_warning(lang),
    })
    .to_string()
}

/// `{"ok": true, "value": …}`, ou `{"ok": false, "kind", "text", "locked",
/// "device", "seconds"}` : `kind`, [`SettingsError::kind`] ; `text`, à montrer
/// tel quel ; `locked` : relire `info`, les rubriques se verrouillent.
pub fn reply_json(r: Result<Value, SettingsError>, lang: Lang) -> String {
    match r {
        Ok(value) => json!({ "ok": true, "value": value }),
        Err(e) => {
            let (device, seconds) = match &e {
                SettingsError::InSession { device, .. } => (device.clone(), None),
                SettingsError::TooSoon { seconds, .. } => (None, *seconds),
                _ => (None, None),
            };
            json!({ "ok": false, "kind": e.kind(), "text": e.text(lang), "locked": e.is_access(), "device": device, "seconds": seconds })
        }
    }
    .to_string()
}

impl Console {
    /// [`Console::computer_call`] pour un pont : `path` après `/api/computer/`
    /// (vide : tous les réglages), `body` en JSON ou vide. La réponse est celle
    /// de [`reply_json`].
    pub fn computer_json(&self, method: &str, path: &str, body: &str, lang: Lang) -> String {
        let body = body.trim();
        let parsed = match body.is_empty() {
            true => Ok(None),
            false => serde_json::from_str::<Value>(body).map(Some),
        };
        let r = match parsed {
            Ok(b) => self.computer_call(method, path, b.as_ref()),
            Err(e) => Err(SettingsError::Invalid { message: e.to_string() }),
        };
        reply_json(r, lang)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::console::tests::fake_admin_pinned;

    #[test]
    fn les_droits_en_json() {
        let of = |info: Value| -> Value { serde_json::from_str(&rights_json(&info.to_string(), Lang::Fr)).unwrap() };
        let v = of(json!({ "station": { "version": "0.90.0" }, "access": { "role": "trusted", "settings": true, "restart": true, "update": true, "lend": true }, "lend": { "available": true } }));
        assert_eq!((v["settings"].as_str(), v["text"].as_str(), v["update"].as_bool(), v["lend"].as_bool()), (Some("open"), Some(""), Some(true), Some(true)));
        let v = of(json!({ "station": { "version": "0.90.0" }, "access": { "role": "invited" } }));
        assert_eq!((v["settings"].as_str(), v["restart"].as_bool()), (Some("invited"), Some(false)));
        // Station 0.13.5 : aucun réglage, et ce qu'elle permettait déjà.
        let v = of(json!({ "station": { "version": "0.13.5" } }));
        assert_eq!((v["settings"].as_str(), v["restart"].as_bool(), v["update"].as_bool()), (Some("station_too_old"), Some(true), Some(true)));
        assert!(!v["text"].as_str().unwrap().is_empty() && !v["startup_off"].as_str().unwrap().is_empty());
        let v: Value = serde_json::from_str(&rights_json("illisible", Lang::En)).unwrap();
        assert_eq!((v["settings"].as_str(), v["update"].as_bool()), (Some("station_too_old"), Some(false)));
    }

    #[test]
    fn un_reglage_par_le_pont() {
        let (port, seen, fp) = fake_admin_pinned(vec![
            (200, "", r#"{"awake":{"session":false}}"#),
            (409, "", r#"{"error":"Une fois éteint…","code":"confirm"}"#),
            (403, "", r#"{"error":"Pas de confiance.","code":"not_trusted"}"#),
            (409, "", r#"{"error":"iPad est connecté.","code":"session","device":"iPad"}"#),
        ]);
        let c = Console::new("127.0.0.1", port, "ipad", "secret", Some(fp));
        let call = |method: &str, path: &str, body: &str| -> Value { serde_json::from_str(&c.computer_json(method, path, body, Lang::Fr)).unwrap() };
        assert_eq!(call("PUT", "awake", r#"{"session":false}"#), json!({ "ok": true, "value": { "awake": { "session": false } } }));
        let v = call("PUT", "startup", r#"{"with_computer":false}"#);
        assert_eq!((v["ok"].as_bool(), v["kind"].as_str(), v["text"].as_str(), v["locked"].as_bool()), (Some(false), Some("confirm"), Some("Une fois éteint…"), Some(false)));
        assert_eq!(call("GET", "", "")["locked"], true);
        assert_eq!(call("POST", "screen/try", "")["device"], "iPad");
        // Un corps illisible ne part pas.
        assert_eq!(call("PUT", "awake", "{")["kind"], "invalid");
        let lines: Vec<String> = seen.lock().unwrap().iter().map(|(l, _)| l.clone()).collect();
        assert_eq!(lines.len(), 4);
        assert!(lines[0].starts_with("PUT /api/computer/awake ") && lines[0].ends_with(r#"{"session":false}"#) && lines[2].starts_with("GET /api/computer "), "{lines:?}");
    }
}
