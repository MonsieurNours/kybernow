//! Les raccourcis dans l'app Linux (docs/link-ui.md, « Raccourcis ») : la liste, écrite une fois par le cœur
//! (`kybernow_ui::shortcuts`, ses textes dans le catalogue du cœur), demandée avec ce qu'est l'app à ce moment
//! (`App::shortcuts_context`) ; ses accès (Ctrl+Alt+Maj+/, le bouton « Raccourcis » de la barre et de la barre d'une
//! partie, la tuile du menu, « Voir les raccourcis » des réglages de l'app) ; l'avis bref en bas de la première image
//! de chaque session et son interrupteur « Rappel à chaque session ». Le dessin est dans `ui::shortcuts`. Sans SDL ni
//! cœur : les captures et les essais s'en servent.

use std::sync::OnceLock;
use std::time::Instant;

use kybernow_ui::shortcuts::{self as sc, Context, Device, Immersive, Sheet};

use crate::app::{Action, App, ButtonStyle, Rect, Layout, MenuItem, Nav, Phase, Row, RowKind, Screen, SessionId, SessionUi, Setting, Target};

/// Ce que le dessin de la liste a mesuré, en points, depuis le haut de son contenu : chaque ligne (haut, bas), la
/// hauteur visible et celle du contenu. Le focus de ligne en ligne et la molette font défiler d'après lui.
#[derive(Clone, Debug, Default)]
pub struct ShortcutsView {
    pub rows: Vec<(f32, f32)>,
    pub view: f32,
    pub content: f32,
    /// Le panneau à l'écran : un clic dedans ne le ferme pas.
    pub panel: Rect,
}

impl ShortcutsView {
    /// Le défilement le plus grand : la fin du contenu en bas de la partie visible.
    pub fn max(&self) -> f32 {
        (self.content - self.view).max(0.0)
    }
}

/// « Raccourcis » (le titre de la rubrique des réglages ; le même mot partout), gardé pour chaque langue.
pub fn entry_label() -> &'static str {
    static FR: OnceLock<String> = OnceLock::new();
    static EN: OnceLock<String> = OnceLock::new();
    let cell = if crate::i18n::english() { &EN } else { &FR };
    cell.get_or_init(|| sc::texts(&Context::settings(Device::Linux)).entry)
}

/// Codes de touche de SDL2 (le caractère de la touche sans Maj) et scancodes (USB HID).
const KEY_SLASH: i32 = '/' as i32;
const KEY_COLON: i32 = ':' as i32;
const KEY_SEVEN: i32 = '7' as i32;
const SC_KP_DIVIDE: i32 = 84;
/// Les touches d'un clavier où chercher celle qui écrit « / » : lettres, chiffres, ponctuation, la touche de plus des
/// claviers ISO, celles des claviers japonais.
const PROBE: [std::ops::RangeInclusive<i32>; 3] = [4..=56, 100..=100, 135..=139];

/// La touche « / » des raccourcis (docs/link-ui.md, « Raccourcis ») : celle qui écrit « / » dans la disposition du
/// clavier, avec ou sans Maj (Maj est déjà tenue) : « / ? » d'un QWERTY, « : / » d'un AZERTY, « 7 / » d'un QWERTZ ;
/// le « / » du pavé numérique aussi. SDL2 ne donne que le caractère de chaque touche sans Maj
/// (`SDL_GetKeyFromScancode`, `key_of`) : une disposition qui écrit « / » sans Maj l'a là ; sinon celle qui écrit « : »
/// sans Maj (AZERTY) le donne avec Maj ; sinon c'est Maj + 7 (QWERTZ, claviers nordiques, espagnol, italien…).
pub fn is_list_key(scancode: i32, key_of: impl Fn(i32) -> i32) -> bool {
    if scancode == SC_KP_DIVIDE {
        return true;
    }
    let key = key_of(scancode);
    let has = |k: i32| PROBE.iter().cloned().flatten().any(|s| key_of(s) == k);
    if key == KEY_SLASH {
        return true;
    }
    if has(KEY_SLASH) {
        return false;
    }
    if key == KEY_COLON {
        return true;
    }
    !has(KEY_COLON) && key == KEY_SEVEN
}

impl SessionUi {
    /// L'avis bref de la première image se voit encore (cinq secondes).
    pub fn reminder_visible(&self) -> bool {
        self.reminder.as_ref().is_some_and(|(_, t)| t.elapsed().as_secs_f32() < sc::REMINDER_SECONDS)
    }
}

/// Tout ce que l'app sait faire au clavier et à la manette, pour les réglages.
pub fn whole(app: &App) -> Sheet {
    sc::sheet(&app.shortcuts_context(None))
}

impl App {
    /// Ce qu'est l'app pour la liste : depuis les réglages (`None`), tout ce qu'elle sait faire (l'accueil du salon
    /// ou du bureau, KyberNow Link OS) ; en session, le clavier (toujours au bureau, au salon quand il a servi), une
    /// manette branchée, une partie PlayStation, face à une Station Mac, le mode immersif et la combinaison de
    /// l'ordinateur.
    pub fn shortcuts_context(&self, s: Option<&SessionUi>) -> Context {
        let living_room = self.layout.console();
        let Some(s) = s else {
            return Context { living_room, link_os: self.is_os(), ..Context::settings(Device::Linux) };
        };
        let host = self.store.host(&s.host);
        Context {
            living_room,
            link_os: self.is_os(),
            keyboard: self.layout == Layout::Desktop || self.keyboard_used,
            pad: !self.pads.is_empty(),
            console: s.console.is_some(),
            mac_station: self.session_mac(s),
            immersive: Immersive::parse(self.immersive_of(s.id)).or(Some(Immersive::FullScreen)),
            back_menu: false,
            combo: host.is_none_or(|h| h.settings.combo),
            ..Context::session(Device::Linux)
        }
    }

    /// La liste ouverte : depuis les réglages, ou dans la session active.
    pub fn shortcuts_sheet(&self) -> Sheet {
        if self.shortcuts_settings {
            return sc::sheet(&self.shortcuts_context(None));
        }
        sc::sheet(&self.shortcuts_context(self.session()))
    }

    /// Les textes du bouton, de la tuile et de la rubrique, pour la session (`None` : les réglages).
    pub fn shortcuts_texts(&self, s: Option<&SessionUi>) -> sc::Texts {
        sc::texts(&self.shortcuts_context(s))
    }

    /// La liste se voit : depuis les réglages (de l'app, de l'appareil sur Link OS), ou sur l'image de la session active.
    pub fn shortcuts_open(&self) -> bool {
        if self.shortcuts_settings {
            return matches!(self.screen, Screen::Settings | Screen::Device);
        }
        self.screen == Screen::Session && self.session().is_some_and(|s| s.shortcuts)
    }

    /// Ctrl+Alt+Maj+/, le bouton de la barre, « Raccourcis » du menu « Plus » : ouvre ou ferme la liste sur l'image
    /// (pendant l'image seulement). Ouverte, elle garde le clavier et la manette (`ui_owns_input`) : ce qui est tenu
    /// est relâché chez l'ordinateur.
    pub fn toggle_shortcuts(&mut self, id: SessionId) -> Vec<Action> {
        let Some(s) = self.session_by_mut(id) else { return Vec::new() };
        if s.shortcuts {
            s.shortcuts = false;
            if s.menu {
                self.focus = Target::Menu(MenuItem::Shortcuts);
            }
            return Vec::new();
        }
        if !matches!(s.phase, Phase::Streaming | Phase::Reconnecting { .. }) {
            return Vec::new();
        }
        s.shortcuts = true;
        s.keys = false;
        s.bar_menu = None;
        self.shortcuts_scroll = 0.0;
        self.focus = Target::ShortcutsRow(0);
        vec![Action::ReleaseAll(id)]
    }

    /// Ferme la liste : depuis les réglages, le focus revient sur « Voir les raccourcis » ; ouverte depuis la tuile, sur
    /// la tuile (le menu est dessous).
    pub fn close_shortcuts(&mut self) {
        if self.shortcuts_settings {
            self.shortcuts_settings = false;
            self.focus = Target::Setting(Setting::ShortcutsSee);
            return;
        }
        let id = self.active;
        if let Some(s) = id.and_then(|id| self.session_by_mut(id)) {
            s.shortcuts = false;
            if s.menu {
                self.focus = Target::Menu(MenuItem::Shortcuts);
            }
        }
    }

    /// La première image d'une session (`Phase::Streaming` pour la première fois) : l'avis bref, une fois par session,
    /// si « Rappel à chaque session » est allumé et qu'il y a quelque chose à dire (docs/link-ui.md, « Avis à chaque
    /// session »).
    pub fn first_image(&mut self, id: SessionId) {
        let ctx = self.session_by(id).map(|s| self.shortcuts_context(Some(s)));
        let on = self.store.app.shortcuts_reminder;
        let Some(s) = self.session_by_mut(id) else { return };
        if s.shortcuts_reminded {
            return;
        }
        s.shortcuts_reminded = true;
        if on && let Some(c) = ctx {
            s.reminder = sc::reminder(&c).map(|r| (r, Instant::now()));
        }
    }

    /// La liste ouverte prend les touches de navigation : ↑ ↓ (la croix de la manette, le stick, la molette) de ligne en
    /// ligne, au-dessus de la première la croix « Fermer les raccourcis » ; B, Retour ou Échap la ferment, comme OK sur
    /// la croix.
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

    /// Le défilement suit la ligne qui a le focus (en haut tout pour la croix).
    fn shortcuts_follow_focus(&mut self) {
        let v = self.shortcuts_view.borrow().clone();
        let margin = 12.0;
        match self.focus {
            Target::ShortcutsRow(i) => {
                let Some(&(top, bottom)) = v.rows.get(i) else { return };
                let mut s = self.shortcuts_scroll;
                if top - margin < s {
                    s = top - margin;
                } else if bottom + margin > s + v.view {
                    s = bottom + margin - v.view;
                }
                // La première ligne d'une rubrique ramène son titre.
                if i == 0 {
                    s = 0.0;
                }
                self.shortcuts_scroll = s.clamp(0.0, v.max());
            }
            _ => self.shortcuts_scroll = 0.0,
        }
    }

    /// La molette, au bureau : la liste défile.
    pub fn shortcuts_wheel(&mut self, dy: f32) {
        let max = self.shortcuts_view.borrow().max();
        self.shortcuts_scroll = (self.shortcuts_scroll - dy * 48.0).clamp(0.0, max);
    }

    /// Le bouton de la barre (et du menu « Plus »), la croix, les lignes (rien à faire : elles se lisent).
    pub fn shortcuts_activate(&mut self, t: Target) -> Option<Vec<Action>> {
        Some(match t {
            Target::BarShortcuts => match self.active_id() {
                Some(id) => self.toggle_shortcuts(id),
                None => Vec::new(),
            },
            Target::ShortcutsClose => {
                self.close_shortcuts();
                Vec::new()
            }
            Target::ShortcutsRow(_) => Vec::new(),
            _ => return None,
        })
    }

    /// Réglages de l'app › Raccourcis : « Voir les raccourcis » (le raccourci en aide, avec un clavier) et « Rappel à
    /// chaque session » (son aide du catalogue du cœur).
    pub fn shortcuts_rows(&self) -> Vec<Row> {
        let x = self.shortcuts_texts(None);
        let keys = self.layout == Layout::Desktop || self.keyboard_used;
        vec![
            Row { setting: Setting::ShortcutsSee, label: x.see.clone(), hint: if keys { x.shortcut.clone() } else { String::new() }, kind: RowKind::Button { text: x.see, style: ButtonStyle::Ghost }, enabled: true, tag: None },
            Row { setting: Setting::ShortcutsReminder, label: x.reminder, hint: x.reminder_help, kind: RowKind::Toggle(self.store.app.shortcuts_reminder), enabled: true, tag: None },
        ]
    }

    pub fn shortcuts_choose(&mut self, s: Setting) -> Option<Vec<Action>> {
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
    use crate::app::{Phase, SessionUi};
    use crate::i18n::force_english;
    use crate::model::{Profile, Store};

    /// Les dispositions : la touche « / ? » d'un QWERTY, « : / » d'un AZERTY, « 7 / » d'un QWERTZ ; jamais Maj + 7 d'un
    /// QWERTY (« & »).
    #[test]
    fn list_key_of_each_layout() {
        let qwerty = |sc: i32| match sc {
            56 => '/' as i32,
            55 => '.' as i32,
            51 => ';' as i32,
            36 => '7' as i32,
            _ => 0,
        };
        let azerty = |sc: i32| match sc {
            55 => ':' as i32,
            54 => ';' as i32,
            56 => '!' as i32,
            36 => 'è' as i32,
            _ => 0,
        };
        let qwertz = |sc: i32| match sc {
            56 => '-' as i32,
            55 => '.' as i32,
            36 => '7' as i32,
            _ => 0,
        };
        assert!(is_list_key(56, qwerty) && !is_list_key(36, qwerty) && !is_list_key(55, qwerty));
        assert!(is_list_key(55, azerty) && !is_list_key(56, azerty));
        assert!(is_list_key(36, qwertz) && !is_list_key(56, qwertz));
        assert!(is_list_key(84, qwertz), "le / du pavé numérique");
    }

    fn app_in_session(layout: Layout) -> (App, SessionId) {
        let mut app = App::new(Store::default(), layout);
        let id = app.new_session_id();
        let mut s = SessionUi::new(id, "pc", "PC", Profile::Jeu, false, false, 1);
        s.phase = Phase::Streaming;
        app.open_session(s);
        app.screen = Screen::Session;
        (app, id)
    }

    /// Ctrl+Alt+Maj+/ ouvre la liste et la referme ; ouverte, elle garde le clavier ; B la ferme.
    #[test]
    fn toggle_owns_input_and_back_closes() {
        let (mut app, id) = app_in_session(Layout::Desktop);
        let acts = app.toggle_shortcuts(id);
        assert_eq!(acts, vec![Action::ReleaseAll(id)]);
        assert!(app.session_by(id).unwrap().ui_owns_input() && app.shortcuts_open());
        app.toggle_shortcuts(id);
        assert!(!app.session_by(id).unwrap().shortcuts);
        app.toggle_shortcuts(id);
        app.nav(Nav::Back);
        assert!(!app.session_by(id).unwrap().shortcuts && !app.session_by(id).unwrap().menu, "fermée sur l'image");
        // Depuis la tuile : B revient au menu.
        app.session_by_mut(id).unwrap().menu = true;
        app.activate(Target::Menu(MenuItem::Shortcuts));
        assert!(app.session_by(id).unwrap().shortcuts);
        app.nav(Nav::Back);
        assert!(app.session_by(id).unwrap().menu && !app.session_by(id).unwrap().shortcuts);
        assert_eq!(app.focus, Target::Menu(MenuItem::Shortcuts));
        // Un clic à côté la ferme.
        app.session_by_mut(id).unwrap().menu = false;
        app.activate(Target::BarShortcuts);
        app.hits.clear();
        app.pointer_click(5.0, 5.0);
        assert!(!app.session_by(id).unwrap().shortcuts);
    }

    /// L'avis de la première image : une fois par session, coupé par « Rappel à chaque session ».
    #[test]
    fn reminder_once_and_setting() {
        force_english(false);
        let (mut app, id) = app_in_session(Layout::Desktop);
        app.first_image(id);
        let r = app.session_by(id).unwrap().reminder.clone().unwrap().0;
        assert_eq!(r.text, "Ctrl+Alt+Maj+/\u{202F}: tous les raccourcis");
        assert!(app.session_by(id).unwrap().reminder_visible());
        // Après une reconnexion : rien de plus.
        app.session_by_mut(id).unwrap().reminder = None;
        app.first_image(id);
        assert!(app.session_by(id).unwrap().reminder.is_none());
        // Coupé dans les réglages.
        let (mut app, id) = app_in_session(Layout::Handheld);
        app.store.app.shortcuts_reminder = false;
        app.first_image(id);
        assert!(app.session_by(id).unwrap().reminder.is_none());
        // Au salon, avec une manette, sans clavier : la combinaison.
        let (mut app, id) = app_in_session(Layout::Tv);
        app.pads.push(Default::default());
        app.first_image(id);
        let r = app.session_by(id).unwrap().reminder.clone().unwrap().0;
        assert_eq!((r.text.as_str(), r.icon), ("L1 + R1 + Start + Select\u{202F}: menu et raccourcis", sc::Icon::Gamepad));
    }

    /// Réglages de l'app › Raccourcis : « Voir les raccourcis » ouvre la liste par-dessus, B la ferme sur le bouton ;
    /// l'interrupteur se garde.
    #[test]
    fn settings_section() {
        let mut app = App::new(Store::default(), Layout::Handheld);
        app.open_settings(true, Screen::Home);
        assert!(crate::app::APP_SECTIONS.contains(&crate::app::Section::Shortcuts));
        let rows = app.rows(crate::app::Section::Shortcuts);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].kind, RowKind::Toggle(true));
        app.activate(Target::Setting(Setting::ShortcutsSee));
        assert!(app.shortcuts_open());
        // Sur le Deck (hors Link OS), l'accueil n'a pas de raccourci (F11 est celui du bureau).
        let ids: Vec<&str> = app.shortcuts_sheet().sections.iter().map(|s| s.id).collect();
        assert_eq!(ids, ["keyboard", "immersive", "controller", "pad_mouse", "playstation"]);
        app.nav(Nav::Back);
        assert!(!app.shortcuts_open() && app.screen == Screen::Settings);
        assert_eq!(app.focus, Target::Setting(Setting::ShortcutsSee));
        let acts = app.activate(Target::Setting(Setting::ShortcutsReminder));
        assert_eq!(acts, vec![Action::Save]);
        assert!(!app.store.app.shortcuts_reminder);
    }
}
