//! Les raccourcis (docs/link-ui.md, « Raccourcis ») des apps Linux et LG : la liste, l'avis bref à l'arrivée de la
//! première image et les textes autour (entrée, infobulle, rubrique des réglages), tels que le cœur les écrit une fois
//! pour toutes les apps (`kybernow_rules::shortcuts`), avec les textes de son catalogue (`shortcuts.*`, lus par
//! [`core_text`]) dans la langue de l'app. Chaque app dit ce qu'elle est (`Context`) et dessine le résultat avec ses
//! composants.

pub use kybernow_rules::shortcuts::{Context, Device, Icon, Immersive, Reminder, Row, Section, Sheet, Texts, LIST_KEY};

use crate::i18n::core_text;

/// L'avis bref dure cinq secondes.
pub const REMINDER_SECONDS: f32 = 5.0;

fn t(key: &str) -> String {
    core_text(key, &[])
}

/// La liste pour ce contexte : ses rubriques (jamais vides), leurs lignes.
pub fn sheet(c: &Context) -> Sheet {
    kybernow_rules::shortcuts::sheet(c, &t)
}

/// L'avis bref : comment ouvrir la liste sur cet appareil ; `None` : rien à dire.
pub fn reminder(c: &Context) -> Option<Reminder> {
    kybernow_rules::shortcuts::reminder(c, &t)
}

/// L'entrée des menus, l'infobulle du bouton, la rubrique des réglages, le titre et la croix de la liste.
pub fn texts(c: &Context) -> Texts {
    kybernow_rules::shortcuts::texts(c, &t)
}

/// Une touche avec les modificateurs de l'app : « Ctrl+Alt+Maj+D » (“Ctrl+Alt+Shift+D”).
pub fn chord(device: Device, key: &str) -> String {
    kybernow_rules::shortcuts::chord(device, key, &t)
}

/// Le contexte d'une liste ouverte depuis les réglages de l'app : tout ce que l'app sait faire.
pub fn settings(device: Device) -> Context {
    Context::settings(device)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::force_english;

    /// Aucun texte n'est resté une clé du catalogue.
    fn all_texts(s: &Sheet) -> Vec<String> {
        let mut v = vec![s.title.clone(), s.close.clone()];
        for sec in &s.sections {
            v.push(sec.title.clone());
            v.extend(sec.note.clone());
            for r in &sec.rows {
                v.push(r.keys.clone());
                v.push(r.action.clone());
                v.extend(r.when.clone());
            }
        }
        v
    }

    fn ids(s: &Sheet) -> Vec<&'static str> {
        s.sections.iter().map(|s| s.id).collect()
    }

    fn linux_session() -> Context {
        let mut c = Context::session(Device::Linux);
        c.immersive = Some(Immersive::FullScreen);
        c.back_menu = false;
        c
    }

    #[test]
    fn linux_en_francais() {
        force_english(false);
        let s = sheet(&linux_session());
        assert_eq!(s.title, "Raccourcis");
        assert_eq!(s.close, "Fermer les raccourcis");
        assert_eq!(ids(&s), ["keyboard", "immersive"]);
        let kb = &s.sections[0];
        assert_eq!(kb.title, "Clavier");
        assert_eq!(kb.rows[0].keys, "Ctrl+Alt+Maj+/");
        assert_eq!(kb.rows[0].action, "Tous les raccourcis");
        assert!(kb.rows.iter().any(|r| r.keys == "Échap tenu 1 s" && r.when.as_deref() == Some("En souris des jeux")));
        let im = &s.sections[1];
        assert_eq!(im.note.as_deref(), Some("En plein écran\u{202F}: tout le clavier va à l'ordinateur, raccourcis du système compris."));
        assert!(im.rows.iter().any(|r| r.keys.starts_with("Windows, Windows + touche")));
        let r = reminder(&linux_session()).unwrap();
        assert_eq!((r.text.as_str(), r.icon), ("Ctrl+Alt+Maj+/\u{202F}: tous les raccourcis", Icon::Keyboard));
        let x = texts(&linux_session());
        assert_eq!((x.entry.as_str(), x.tooltip.as_str(), x.see.as_str()), ("Raccourcis", "Raccourcis (Ctrl+Alt+Maj+/)", "Voir les raccourcis"));
        assert_eq!(x.reminder, "Rappel à chaque session");
        assert_eq!(chord(Device::Linux, "D"), "Ctrl+Alt+Maj+D");
    }

    #[test]
    fn linux_in_english() {
        force_english(true);
        let s = sheet(&linux_session());
        assert_eq!((s.title.as_str(), s.close.as_str()), ("Shortcuts", "Close shortcuts"));
        assert_eq!(s.sections[0].rows[0].keys, "Ctrl+Alt+Shift+/");
        let r = reminder(&linux_session()).unwrap();
        assert_eq!(r.text, "Ctrl+Alt+Shift+/: all shortcuts");
        let x = texts(&linux_session());
        assert_eq!((x.tooltip.as_str(), x.see.as_str(), x.reminder.as_str()), ("Shortcuts (Ctrl+Alt+Shift+/)", "See shortcuts", "Reminder in each session"));
        force_english(false);
    }

    /// Au salon sans clavier : la manette seule, son avis ; avec la manette en souris alignée (X droit, B milieu).
    #[test]
    fn linux_au_salon() {
        for en in [false, true] {
            force_english(en);
            let mut c = linux_session();
            c.living_room = true;
            c.keyboard = false;
            c.pad = true;
            let s = sheet(&c);
            assert_eq!(ids(&s), ["controller", "pad_mouse"]);
            assert_eq!(s.sections[0].rows[0].action, "Menu");
            assert!(s.sections[1].rows.iter().any(|r| r.keys == "X / B" && r.action == if en { "Right click / middle click" } else { "Clic droit / clic du milieu" }));
            let r = reminder(&c).unwrap();
            assert_eq!(r.icon, Icon::Gamepad);
            assert_eq!(r.text, if en { "L1 + R1 + Start + Select: menu and shortcuts" } else { "L1 + R1 + Start + Select\u{202F}: menu et raccourcis" });
            // Combinaison coupée, pas de clavier : pas d'avis.
            c.combo = false;
            assert_eq!(reminder(&c), None);
        }
        force_english(false);
    }

    /// Depuis les réglages : toute la liste de l'app, sans clé restée telle quelle ni signe ⊞ (la police de Linux et
    /// de LG ne l'a pas).
    #[test]
    fn depuis_les_reglages() {
        for en in [false, true] {
            force_english(en);
            let s = sheet(&settings(Device::Linux));
            assert_eq!(ids(&s), ["keyboard", "immersive", "controller", "pad_mouse", "playstation", "home"]);
            let mut lg_ctx = settings(Device::Lg);
            lg_ctx.link_os = false;
            let lg = sheet(&lg_ctx);
            assert_eq!(ids(&lg), ["controller", "pad_mouse", "remote", "playstation"]);
            for text in all_texts(&s).iter().chain(all_texts(&lg).iter()) {
                assert!(!text.starts_with("shortcuts."), "{text}");
                assert!(!text.contains('⊞'), "{text}");
            }
            let mut os = settings(Device::Linux);
            os.link_os = true;
            let home = sheet(&os).sections.into_iter().find(|s| s.id == "home").unwrap();
            assert_eq!(home.rows.len(), 2, "F11 et Start tenu 3 s");
        }
        force_english(false);
    }

    #[test]
    fn televiseur_lg() {
        force_english(false);
        let mut c = Context::session(Device::Lg);
        c.pad = false;
        let s = sheet(&c);
        assert_eq!(ids(&s), ["remote"]);
        assert_eq!(s.sections[0].title, "Télécommande");
        assert!(s.sections[0].rows.iter().any(|r| r.keys == "Touche verte" && r.action == "Refaire le test"));
        let r = reminder(&c).unwrap();
        assert_eq!((r.text.as_str(), r.icon), ("Retour\u{202F}: menu et raccourcis", Icon::Remote));
        assert_eq!(texts(&c).tooltip, "Raccourcis");
        assert!(texts(&c).shortcut.is_empty());
        c.back_menu = false;
        c.pad = true;
        assert_eq!(reminder(&c).unwrap().text, "L1 + R1 + Start + Select\u{202F}: menu et raccourcis");
        c.console = true;
        let s = sheet(&c);
        assert_eq!(ids(&s), ["playstation"]);
        assert_eq!(s.sections[0].rows[1].keys, "Retour, Retour tenu, touche rouge");
        assert_eq!(reminder(&c).unwrap().text, "Options + Create + L1 + R1\u{202F}: menu et raccourcis");
        force_english(true);
        c.console = false;
        c.back_menu = true;
        assert_eq!(reminder(&c).unwrap().text, "Back: menu and shortcuts");
        force_english(false);
    }
}
