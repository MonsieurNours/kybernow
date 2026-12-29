//! Raccourcis (docs/link-ui.md, « Raccourcis ») : ce que l'app demande au
//! cœur (`kybernow_core::shortcuts`, la liste écrite une fois pour toutes les
//! apps), le contexte de cette app (« windows », un clavier, pas de manette
//! en session d'ordinateur : elles vont au jeu), et la touche « / » de la
//! disposition du clavier de ce PC.
//!
//! Sans rien de Windows sauf la touche (`is_list_key`) : se teste sur le Mac.

use kybernow_core::shortcuts::{self as core, Icon};
use serde_json::{Value, json};

/// Le contexte d'une session : d'un ordinateur (son réglage « Mode immersif »,
/// face à une Station Mac ou non) ou d'une partie PlayStation (`console`).
pub fn session_context(console: bool, mac_station: bool, immersive: Option<&str>) -> Value {
    let mut c = json!({ "device": "windows", "session": true, "keyboard": true, "pad": false, "console": console, "mac_station": mac_station });
    if let Some(i) = immersive.filter(|_| !console) {
        c["immersive"] = Value::from(i);
    }
    c
}

/// Depuis les réglages de l'app : toute la liste (face à un PC, puis la
/// partie PlayStation).
pub fn settings_context() -> Value {
    json!({ "device": "windows" })
}

/// La liste (`{"title","close","sections":[…]}`) dans la langue de l'app ;
/// `null` pour un contexte illisible.
pub fn sheet(context: &Value) -> Value {
    core::context(context).and_then(|c| serde_json::to_value(core::sheet(&c)).ok()).unwrap_or(Value::Null)
}

/// Les textes autour de la liste (`entry`, `tooltip`, `shortcut`, `see`,
/// `reminder`, `reminder_help`, `title`, `close`).
pub fn texts() -> Value {
    core::context(&settings_context()).and_then(|c| serde_json::to_value(core::texts(&c)).ok()).unwrap_or(Value::Null)
}

/// « Raccourcis » : l'entrée du menu de l'icône.
pub fn entry() -> String {
    core::context(&settings_context()).map(|c| core::texts(&c).entry).unwrap_or_default()
}

/// L'avis bref de l'arrivée de la première image (« Ctrl+Alt+Maj+/ : tous
/// les raccourcis »), avec son icône ; `None` quand il n'y en a pas.
pub fn reminder(context: &Value) -> Option<(String, Icon)> {
    core::context(context).and_then(|c| core::reminder(&c)).map(|r| (r.text, r.icon))
}

/// L'icône de l'avis dans la police des symboles de Windows (Segoe MDL2
/// Assets) : un clavier, une manette ; une télécommande n'y est pas (ce PC
/// n'en a pas), la manette la remplace.
pub fn icon_glyph(icon: Icon) -> char {
    match icon {
        Icon::Keyboard => '\u{E765}',
        Icon::Gamepad | Icon::Remote => '\u{E7FC}',
    }
}

/// L'avis tel que la capsule le montre : l'icône, puis le texte.
pub fn reminder_capsule(context: &Value) -> Option<String> {
    reminder(context).map(|(text, icon)| format!("{}{text}", icon_glyph(icon)))
}

/// La touche `vk` écrit « / » dans la disposition du clavier de la fenêtre au
/// premier plan, avec ou sans Maj (« / ? » en QWERTY, « : / » en AZERTY,
/// « 7 / » en QWERTZ), ou c'est le « / » du pavé numérique.
#[cfg(windows)]
pub fn is_list_key(vk: u16) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, VK_DIVIDE, VkKeyScanExW};
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    if vk == VK_DIVIDE.0 {
        return true;
    }
    let scan = unsafe {
        let front = GetForegroundWindow();
        let thread = if front.0.is_null() { 0 } else { GetWindowThreadProcessId(front, None) };
        VkKeyScanExW(core::LIST_KEY as u16, GetKeyboardLayout(thread))
    };
    list_key_matches(scan, vk)
}

/// Ce que rend `VkKeyScanExW` pour « / » (touche dans l'octet bas, Maj, Ctrl
/// et Alt dans l'octet haut ; -1 sans touche) désigne `vk`, sans Ctrl ni Alt
/// (« / » écrit par AltGr ne compte pas : Ctrl+Alt sont déjà ceux du raccourci).
pub fn list_key_matches(scan: i16, vk: u16) -> bool {
    if scan == -1 {
        return false;
    }
    let scan = scan as u16;
    (scan & 0xFF) == vk && (scan >> 8) & !1 == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use kybernow_core::i18n::{self, Lang};
    use std::sync::Mutex;

    /// La langue du cœur est commune : ces essais la changent l'un après l'autre.
    static LANG: Mutex<()> = Mutex::new(());

    fn ids(v: &Value) -> Vec<String> {
        v["sections"].as_array().unwrap().iter().map(|s| s["id"].as_str().unwrap().to_string()).collect()
    }

    #[test]
    fn liste_d_une_session_et_des_reglages() {
        let _one = LANG.lock().unwrap_or_else(|e| e.into_inner());
        i18n::set_current(Lang::Fr);
        // Une session d'ordinateur : le clavier et le mode immersif, pas de manette (elles vont au jeu).
        let s = sheet(&session_context(false, false, Some("never")));
        assert_eq!(ids(&s), ["keyboard", "immersive"]);
        assert_eq!(s["sections"][0]["rows"][0]["keys"], "Ctrl+Alt+Maj+/");
        let keys: Vec<&str> = s["sections"][0]["rows"].as_array().unwrap().iter().map(|r| r["keys"].as_str().unwrap()).collect();
        assert_eq!(keys, ["Ctrl+Alt+Maj+/", "Ctrl+Alt+Maj+B", "Ctrl+Alt+Maj+C", "Ctrl+Alt+Maj+D", "Ctrl+Alt+Maj+F", "Ctrl+Alt+Maj+M", "Ctrl+Alt+Maj+O", "Ctrl+Alt+Maj+P", "Ctrl+Alt+Maj+R", "Ctrl+Alt+Maj+S", "Ctrl+Alt+Maj+V"]);
        assert_eq!(s["sections"][1]["note"], "Jamais\u{202F}: les raccourcis du système restent à cet appareil.");
        // Une partie PlayStation : sa rubrique seule.
        assert_eq!(ids(&sheet(&session_context(true, false, Some("always")))), ["playstation"]);
        // Les réglages : la liste d'une session face à un PC, puis la partie PlayStation.
        assert_eq!(ids(&sheet(&settings_context())), ["keyboard", "immersive", "playstation"]);
        i18n::set_current(Lang::En);
        assert_eq!(sheet(&settings_context())["title"], "Shortcuts");
        i18n::set_current(Lang::Fr);
    }

    #[test]
    fn avis_et_textes() {
        let _one = LANG.lock().unwrap_or_else(|e| e.into_inner());
        i18n::set_current(Lang::Fr);
        assert_eq!(reminder(&session_context(false, false, None)), Some(("Ctrl+Alt+Maj+/\u{202F}: tous les raccourcis".to_string(), Icon::Keyboard)));
        // Une partie PlayStation au clavier : la même touche.
        assert_eq!(reminder(&session_context(true, false, None)).map(|r| r.1), Some(Icon::Keyboard));
        assert!(reminder_capsule(&session_context(false, false, None)).unwrap().starts_with('\u{E765}'));
        let t = texts();
        assert_eq!(t["tooltip"], "Raccourcis (Ctrl+Alt+Maj+/)");
        assert_eq!(t["see"], "Voir les raccourcis");
        assert_eq!(entry(), "Raccourcis");
        i18n::set_current(Lang::En);
        assert_eq!(entry(), "Shortcuts");
        assert_eq!(texts()["tooltip"], "Shortcuts (Ctrl+Alt+Shift+/)");
        i18n::set_current(Lang::Fr);
    }

    #[test]
    fn touche_de_la_liste() {
        // QWERTY : « / » sur VK_OEM_2 sans Maj ; AZERTY : Maj + VK_OEM_2 ; QWERTZ : Maj + 7.
        assert!(list_key_matches(0x00BF, 0xBF));
        assert!(list_key_matches(0x01BF, 0xBF));
        assert!(list_key_matches(0x0137, 0x37));
        assert!(!list_key_matches(0x0137, 0xBF));
        // AltGr (Ctrl+Alt) : pas la touche de la liste ; pas de touche du tout.
        assert!(!list_key_matches(0x06BF, 0xBF));
        assert!(!list_key_matches(-1, 0xBF));
    }
}
