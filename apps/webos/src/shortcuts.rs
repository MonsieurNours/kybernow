//! Les raccourcis sur le téléviseur LG (docs/link-ui.md, « Raccourcis ») : la liste, écrite une fois par le cœur
//! (`kybernow_ui::shortcuts`, ses textes dans le catalogue du cœur), demandée avec ce qu'est l'app à ce moment
//! (`App::shortcuts_context`) ; ses accès (la tuile « Raccourcis » du menu, après « Touches », et « Voir les
//! raccourcis » des réglages de l'app : pas de raccourci clavier sur le téléviseur) ; l'avis bref en bas de la première
//! image de chaque session et son interrupteur « Rappel à chaque session ». Le dessin est dans `ui::shortcuts`. Sans
//! SDL ni cœur : les captures et les essais s'en servent.

use std::sync::OnceLock;
use std::time::Instant;

use kybernow_ui::shortcuts::{self as sc, Context, Device, Sheet};

use crate::app::{Action, App, MenuItem, Nav, Rect, Screen, SessionUi, Setting, Target};

/// Ce que le dessin de la liste a mesuré, depuis le haut de son contenu : chaque ligne (haut, bas), la hauteur visible
/// et celle du contenu, et le panneau à l'écran (un clic du pointeur à côté le ferme).
#[derive(Clone, Debug, Default)]
pub struct ShortcutsView {
    pub rows: Vec<(f32, f32)>,
    pub view: f32,
    pub content: f32,
    pub panel: Rect,
}

impl ShortcutsView {
    pub fn max(&self) -> f32 {
        (self.content - self.view).max(0.0)
    }
}

/// « Raccourcis » (le titre de la rubrique des réglages), gardé pour chaque langue.
pub fn entry_label() -> &'static str {
    static FR: OnceLock<String> = OnceLock::new();
    static EN: OnceLock<String> = OnceLock::new();
    let cell = if crate::i18n::english() { &EN } else { &FR };
    cell.get_or_init(|| sc::texts(&Context::settings(Device::Lg)).entry)
}

impl SessionUi {
    /// L'avis bref de la première image se voit encore (cinq secondes).
    pub fn reminder_visible(&self) -> bool {
        self.reminder.as_ref().is_some_and(|(_, t)| t.elapsed().as_secs_f32() < sc::REMINDER_SECONDS)
    }
}

impl App {
    /// Ce qu'est l'app pour la liste : depuis les réglages (`None`), tout ; en session, une manette branchée, une partie
    /// PlayStation, face à une Station Mac, et les réglages de l'ordinateur « Retour de la Magic Remote : menu » et
    /// « L1 + R1 + Start + Select : menu ».
    pub fn shortcuts_context(&self, s: Option<&SessionUi>) -> Context {
        let Some(s) = s else { return Context::settings(Device::Lg) };
        let host = self.store.host(&s.host);
        Context {
            pad: !self.pads.is_empty(),
            console: s.ps.is_some(),
            mac_station: self.session_mac(),
            back_menu: host.is_none_or(|h| h.settings.back_opens_menu),
            combo: host.is_none_or(|h| h.settings.combo),
            ..Context::session(Device::Lg)
        }
    }

    /// La liste ouverte : depuis les réglages, ou dans la session.
    pub fn shortcuts_sheet(&self) -> Sheet {
        if self.shortcuts_settings {
            return sc::sheet(&self.shortcuts_context(None));
        }
        sc::sheet(&self.shortcuts_context(self.session.as_ref()))
    }

    /// Les textes de la tuile et de la rubrique.
    pub fn shortcuts_texts(&self, s: Option<&SessionUi>) -> sc::Texts {
        sc::texts(&self.shortcuts_context(s))
    }

    /// La liste se voit : depuis les réglages, ou dans la session (par-dessus le menu).
    pub fn shortcuts_open(&self) -> bool {
        if self.shortcuts_settings {
            return self.screen == Screen::Settings;
        }
        self.screen == Screen::Session && self.session.as_ref().is_some_and(|s| s.shortcuts)
    }

    /// Ferme la liste : le focus revient sur « Voir les raccourcis », ou sur la tuile.
    pub fn close_shortcuts(&mut self) {
        if self.shortcuts_settings {
            self.shortcuts_settings = false;
            self.focus = Target::Setting(Setting::ShortcutsSee);
            return;
        }
        if let Some(s) = self.session.as_mut() {
            s.shortcuts = false;
            self.focus = Target::Menu(MenuItem::Shortcuts);
        }
    }

    /// La première image de la session : l'avis bref, une fois par session, si « Rappel à chaque session » est
    /// allumé et qu'il y a quelque chose à dire.
    pub fn first_image(&mut self) {
        let ctx = self.session.as_ref().map(|s| self.shortcuts_context(Some(s)));
        let on = self.store.app.shortcuts_reminder;
        let Some(s) = self.session.as_mut() else { return };
        if s.shortcuts_reminded {
            return;
        }
        s.shortcuts_reminded = true;
        if on && let Some(c) = ctx {
            s.reminder = sc::reminder(&c).map(|r| (r, Instant::now()));
        }
    }

    /// La liste ouverte prend la télécommande : ↑ ↓ de ligne en ligne (au-dessus de la première, la croix), Retour la
    /// ferme, comme OK sur la croix.
    pub fn shortcuts_nav(&mut self, n: Nav) -> Option<Vec<Action>> {
        if !self.shortcuts_open() {
            return None;
        }
        let count = self.shortcuts_view.borrow().rows.len();
        match n {
            Nav::Back => self.close_shortcuts(),
            Nav::Ok if self.focus == Target::ShortcutsClose => self.close_shortcuts(),
            Nav::Up | Nav::Down | Nav::Left | Nav::Right => {
                let down = matches!(n, Nav::Down | Nav::Right);
                self.focus = match (self.focus, down) {
                    (Target::ShortcutsRow(0), false) => Target::ShortcutsClose,
                    (Target::ShortcutsRow(i), false) => Target::ShortcutsRow(i - 1),
                    (Target::ShortcutsRow(i), true) => Target::ShortcutsRow((i + 1).min(count.saturating_sub(1))),
                    (_, true) => Target::ShortcutsRow(0),
                    (_, false) => Target::ShortcutsClose,
                };
                self.shortcuts_follow_focus();
            }
            _ => {}
        }
        Some(Vec::new())
    }

    fn shortcuts_follow_focus(&mut self) {
        let v = self.shortcuts_view.borrow().clone();
        let margin = 18.0;
        match self.focus {
            Target::ShortcutsRow(i) => {
                let Some(&(top, bottom)) = v.rows.get(i) else { return };
                let mut s = self.shortcuts_scroll;
                if top - margin < s {
                    s = top - margin;
                } else if bottom + margin > s + v.view {
                    s = bottom + margin - v.view;
                }
                if i == 0 {
                    s = 0.0;
                }
                self.shortcuts_scroll = s.clamp(0.0, v.max());
            }
            _ => self.shortcuts_scroll = 0.0,
        }
    }

    /// La croix et les lignes (rien à faire : elles se lisent).
    pub fn shortcuts_activate(&mut self, t: Target) -> Option<Vec<Action>> {
        Some(match t {
            Target::ShortcutsClose => {
                self.close_shortcuts();
                Vec::new()
            }
            Target::ShortcutsRow(_) => Vec::new(),
            _ => return None,
        })
    }

    /// Réglages de l'app › Raccourcis : « Voir les raccourcis » ouvre la liste, l'interrupteur bascule.
    pub fn shortcuts_adjust(&mut self, s: Setting) -> Option<Vec<Action>> {
        Some(match s {
            Setting::ShortcutsSee => {
                self.shortcuts_settings = true;
                self.shortcuts_scroll = 0.0;
                self.focus = Target::ShortcutsRow(0);
                Vec::new()
            }
            Setting::ShortcutsReminder => {
                self.store.app.shortcuts_reminder = !self.store.app.shortcuts_reminder;
                vec![Action::Save]
            }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Phase;
    use crate::i18n::force_english;
    use crate::model::{Profile, Store};

    fn in_session() -> App {
        let mut app = App::new(Store::default());
        let mut s = SessionUi::new("pc", "PC", Profile::Jeu, false);
        s.phase = Phase::Streaming;
        app.session = Some(s);
        app.screen = Screen::Session;
        app
    }

    /// La tuile ouvre la liste par-dessus le menu ; Retour y revient, le focus sur la tuile.
    #[test]
    fn tile_opens_and_back_returns_to_the_menu() {
        let mut app = in_session();
        app.session.as_mut().unwrap().menu = true;
        app.activate(Target::Menu(MenuItem::Shortcuts));
        assert!(app.shortcuts_open());
        app.nav(Nav::Back);
        let s = app.session.as_ref().unwrap();
        assert!(s.menu && !s.shortcuts);
        assert_eq!(app.focus, Target::Menu(MenuItem::Shortcuts));
    }

    /// L'avis de la première image : Retour (réglage de l'ordinateur), une fois ; coupé par le réglage de l'app.
    #[test]
    fn reminder_once_and_setting() {
        force_english(false);
        let mut app = in_session();
        app.first_image();
        let (r, _) = app.session.as_ref().unwrap().reminder.clone().unwrap();
        assert_eq!((r.text.as_str(), r.icon), ("Retour\u{202F}: menu et raccourcis", sc::Icon::Remote));
        app.session.as_mut().unwrap().reminder = None;
        app.first_image();
        assert!(app.session.as_ref().unwrap().reminder.is_none(), "une fois par session");
        let mut app = in_session();
        app.store.app.shortcuts_reminder = false;
        app.first_image();
        assert!(app.session.as_ref().unwrap().reminder.is_none());
    }

    /// Réglages de l'app › Raccourcis : la rubrique, « Voir les raccourcis », Retour sur le bouton.
    #[test]
    fn settings_section() {
        let mut app = App::new(Store::default());
        app.open_settings(true, Screen::Home);
        let i = crate::app::APP_SECTIONS.iter().position(|s| *s == crate::app::Section::Shortcuts).unwrap();
        assert_eq!(crate::app::APP_SECTIONS.last(), Some(&crate::app::Section::About), "À propos reste en dernier");
        app.section = i;
        app.activate(Target::Setting(Setting::ShortcutsSee));
        assert!(app.shortcuts_open());
        let ids: Vec<&str> = app.shortcuts_sheet().sections.iter().map(|s| s.id).collect();
        assert_eq!(ids, ["controller", "pad_mouse", "remote", "playstation"]);
        app.nav(Nav::Back);
        assert!(!app.shortcuts_open() && app.screen == Screen::Settings);
        assert_eq!(app.activate(Target::Setting(Setting::ShortcutsReminder)), vec![Action::Save]);
        assert!(!app.store.app.shortcuts_reminder);
    }
}
