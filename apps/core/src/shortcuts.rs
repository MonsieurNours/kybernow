//! La liste des raccourcis des apps Link (docs/link-ui.md, « Raccourcis ») :
//! les règles sont dans `kybernow_rules::shortcuts`, les textes dans le
//! catalogue du cœur (`shortcuts.*`). Ici, ce que les ponts donnent aux
//! apps : la liste, l'avis de début de session et les textes autour, en
//! JSON, d'après un contexte en JSON.
//!
//! Le contexte (champs absents : ceux des réglages de l'app, face à un PC) :
//! `{"device": "mac|ios|appletv|windows|linux|android|androidtv|lg",
//! "session": bool, "keyboard": bool, "pad": bool, "console": bool,
//! "mac_station": bool, "immersive": "fullscreen|always|never",
//! "back_menu": bool, "combo": bool, "living_room": bool, "link_os": bool}`.

use serde_json::Value;

use crate::i18n::{self, Lang};
pub use kybernow_rules::shortcuts::{Context, Device, Icon, Immersive, LIST_KEY, Reminder, Row, Section, Sheet, Texts};
use kybernow_rules::shortcuts as rules;

/// Le contexte lu dans un JSON ; un appareil inconnu ou absent : `None`.
pub fn context(json: &Value) -> Option<Context> {
    let device = Device::parse(json.get("device")?.as_str()?)?;
    let flag = |name: &str, default: bool| json.get(name).and_then(Value::as_bool).unwrap_or(default);
    let session = flag("session", false);
    let base = if session { Context::session(device) } else { Context::settings(device) };
    Some(Context {
        device,
        session,
        living_room: flag("living_room", base.living_room),
        link_os: flag("link_os", base.link_os),
        keyboard: flag("keyboard", base.keyboard),
        pad: flag("pad", base.pad),
        console: flag("console", false),
        mac_station: flag("mac_station", false),
        immersive: json.get("immersive").and_then(Value::as_str).and_then(Immersive::parse),
        back_menu: flag("back_menu", true),
        combo: flag("combo", true),
    })
}

fn text(lang: Lang) -> impl Fn(&str) -> String {
    move |key: &str| i18n::tr(lang, key, &[])
}

/// Une touche avec les modificateurs des raccourcis de l'app, dans la
/// langue en cours : « ⌃⌥⌘V », « Ctrl+Alt+Maj+V ».
pub fn chord(device: Device, key: &str) -> String {
    rules::chord(device, key, &text(i18n::current()))
}

/// La liste, dans la langue en cours.
pub fn sheet(c: &Context) -> Sheet {
    rules::sheet(c, &text(i18n::current()))
}

/// L'avis bref de l'arrivée de la première image.
pub fn reminder(c: &Context) -> Option<Reminder> {
    rules::reminder(c, &text(i18n::current()))
}

/// Les textes autour de la liste.
pub fn texts(c: &Context) -> Texts {
    rules::texts(c, &text(i18n::current()))
}

/// La liste en JSON (`{"title", "close", "sections": [{"id", "title",
/// "note"?, "rows": [{"keys", "action", "when"?}]}]}`) ; `null` pour un
/// contexte illisible.
pub fn sheet_json(context_json: &str) -> String {
    sheet_json_in(i18n::current(), context_json)
}

/// L'avis en JSON (`{"text", "icon": "keyboard|gamepad|remote"}`), `null` s'il n'y en a pas.
pub fn reminder_json(context_json: &str) -> String {
    reminder_json_in(i18n::current(), context_json)
}

/// Les textes en JSON (`{"entry", "tooltip", "shortcut", "see", "reminder",
/// "reminder_help", "title", "close"}`), `null` pour un contexte illisible.
pub fn texts_json(context_json: &str) -> String {
    texts_json_in(i18n::current(), context_json)
}

fn to_json<T: serde::Serialize>(v: Option<T>) -> String {
    v.and_then(|v| serde_json::to_string(&v).ok()).unwrap_or_else(|| "null".into())
}

fn sheet_json_in(lang: Lang, json: &str) -> String {
    to_json(parse(json).map(|c| rules::sheet(&c, &text(lang))))
}

fn reminder_json_in(lang: Lang, json: &str) -> String {
    to_json(parse(json).and_then(|c| rules::reminder(&c, &text(lang))))
}

fn texts_json_in(lang: Lang, json: &str) -> String {
    to_json(parse(json).map(|c| rules::texts(&c, &text(lang))))
}

fn parse(json: &str) -> Option<Context> {
    context(&serde_json::from_str(json).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Toute clé lue par les règles existe dans les deux langues (pas de
    /// clé rendue telle quelle).
    #[test]
    fn chaque_texte_existe() {
        for lang in [Lang::Fr, Lang::En] {
            let check = |key: &str| {
                let t = i18n::tr(lang, key, &[]);
                assert_ne!(t, key, "clé absente du catalogue : {key}");
                t
            };
            for device in ["mac", "ios", "appletv", "windows", "linux", "android", "androidtv", "lg"] {
                for extra in ["", r#","session":true,"keyboard":true,"pad":true"#, r#","session":true,"console":true,"keyboard":true"#, r#","link_os":true"#] {
                    let c = context(&serde_json::from_str(&format!(r#"{{"device":"{device}"{extra}}}"#)).unwrap()).unwrap();
                    rules::sheet(&c, &check);
                    rules::reminder(&c, &check);
                    rules::texts(&c, &check);
                    let mut s = c;
                    s.session = true;
                    for i in [Immersive::FullScreen, Immersive::Always, Immersive::Never] {
                        s.immersive = Some(i);
                        rules::sheet(&s, &check);
                    }
                    s.mac_station = true;
                    s.back_menu = false;
                    rules::sheet(&s, &check);
                    rules::reminder(&s, &check);
                }
            }
        }
    }

    #[test]
    fn json_des_ponts() {
        let fr = Lang::Fr;
        let v: Value = serde_json::from_str(&sheet_json_in(fr, r#"{"device":"windows","session":true,"immersive":"never"}"#)).unwrap();
        assert_eq!(v["title"], "Raccourcis");
        assert_eq!(v["sections"][0]["id"], "keyboard");
        assert_eq!(v["sections"][0]["rows"][0]["keys"], "Ctrl+Alt+Maj+/");
        assert_eq!(v["sections"][0]["rows"][0]["action"], "Tous les raccourcis");
        assert!(v["sections"][0]["rows"][0].get("when").is_none());
        assert_eq!(v["sections"][1]["note"], "Jamais\u{202F}: les raccourcis du système restent à cet appareil.");
        let r: Value = serde_json::from_str(&reminder_json_in(fr, r#"{"device":"mac","session":true}"#)).unwrap();
        assert_eq!(r["text"], "⌃⌥⌘/\u{202F}: tous les raccourcis");
        assert_eq!(r["icon"], "keyboard");
        assert_eq!(reminder_json_in(fr, r#"{"device":"ios","session":true}"#), "null");
        assert_eq!(sheet_json_in(fr, r#"{"device":"grille-pain"}"#), "null");
        let t: Value = serde_json::from_str(&texts_json_in(fr, r#"{"device":"linux"}"#)).unwrap();
        assert_eq!(t["tooltip"], "Raccourcis (Ctrl+Alt+Maj+/)");
        let t: Value = serde_json::from_str(&texts_json_in(Lang::En, r#"{"device":"linux"}"#)).unwrap();
        assert_eq!(t["shortcut"], "Ctrl+Alt+Shift+/");
        assert_eq!(rules::chord(Device::Windows, "V", &text(Lang::En)), "Ctrl+Alt+Shift+V");
    }
}
