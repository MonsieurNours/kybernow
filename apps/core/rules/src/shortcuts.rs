//! La liste des raccourcis des apps Link (docs/link-ui.md, « Raccourcis »),
//! écrite une fois pour toutes les apps : les touches du clavier, le mode
//! immersif, la manette, la manette en souris, la télécommande, une partie
//! PlayStation et l'accueil. Chaque app la demande avec ce qu'elle est
//! ([`Context`]) et la dessine avec ses composants ; rien n'y est écrit
//! qu'une app ne fait pas.
//!
//! Les textes sont dans le catalogue du cœur (`shortcuts.*`) : les fonctions
//! reçoivent de quoi les lire (`t`, une clé → son texte dans la langue de
//! l'app), le cœur leur passe `i18n::tr`, les interfaces Linux et LG
//! `core_text`.

/// L'app qui demande la liste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Device {
    Mac,
    /// iPhone et iPad (avec un clavier ou une manette).
    Ios,
    AppleTv,
    Windows,
    /// Linux au bureau ou au salon (Steam Deck, Raspberry Pi, Link OS).
    Linux,
    /// Téléphone ou tablette Android.
    Android,
    AndroidTv,
    /// Téléviseur LG.
    Lg,
}

impl Device {
    /// `mac`, `ios`, `appletv`, `windows`, `linux`, `android`, `androidtv`, `lg`.
    pub fn parse(code: &str) -> Option<Self> {
        Some(match code {
            "mac" => Self::Mac,
            "ios" => Self::Ios,
            "appletv" => Self::AppleTv,
            "windows" => Self::Windows,
            "linux" => Self::Linux,
            "android" => Self::Android,
            "androidtv" => Self::AndroidTv,
            "lg" => Self::Lg,
            _ => return None,
        })
    }

    /// Les raccourcis s'écrivent avec ⌃⌥⌘ (Mac, iPad), sinon Ctrl+Alt+Maj.
    pub fn apple_keys(self) -> bool {
        matches!(self, Self::Mac | Self::Ios)
    }

    /// L'app a des raccourcis au clavier (⌃⌥⌘ ou Ctrl+Alt+Maj + touche).
    pub fn has_app_keys(self) -> bool {
        !matches!(self, Self::AppleTv | Self::Lg)
    }

    /// Un téléviseur, à la télécommande.
    pub fn tv(self) -> bool {
        matches!(self, Self::AppleTv | Self::AndroidTv | Self::Lg)
    }
}

/// Le réglage « Mode immersif » de l'ordinateur de la session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Immersive {
    FullScreen,
    Always,
    Never,
}

impl Immersive {
    /// `fullscreen`, `always`, `never` (les clés gardées par les apps).
    pub fn parse(code: &str) -> Option<Self> {
        Some(match code {
            "fullscreen" => Self::FullScreen,
            "always" => Self::Always,
            "never" => Self::Never,
            _ => return None,
        })
    }
}

/// Ce que l'app est au moment où elle demande la liste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Context {
    pub device: Device,
    /// Linux au salon (menu en tuiles : Steam Deck en mode Jeu, Link OS…).
    pub living_room: bool,
    /// KyberNow Link OS.
    pub link_os: bool,
    /// Un clavier est là (toujours sur Mac, Windows et Linux au bureau).
    pub keyboard: bool,
    /// Une manette est branchée.
    pub pad: bool,
    /// En session (sinon : depuis les réglages de l'app, toute la liste).
    pub session: bool,
    /// Une partie sur une console PlayStation.
    pub console: bool,
    /// Face à une Station Mac.
    pub mac_station: bool,
    /// Le réglage « Mode immersif » de l'ordinateur ; `None` hors session.
    pub immersive: Option<Immersive>,
    /// Retour ouvre le menu (réglage de l'ordinateur, téléviseurs).
    pub back_menu: bool,
    /// La combinaison de la manette ouvre le menu (réglage de l'ordinateur).
    pub combo: bool,
}

impl Context {
    /// Depuis les réglages de l'app : tout ce que l'app sait faire, face à
    /// un PC, avec un clavier et une manette.
    pub fn settings(device: Device) -> Self {
        Self {
            device,
            living_room: false,
            link_os: false,
            keyboard: true,
            pad: true,
            session: false,
            console: false,
            mac_station: false,
            immersive: None,
            back_menu: true,
            combo: true,
        }
    }

    /// En session : le clavier et la manette tels qu'ils sont (à régler par
    /// l'app), le reste comme depuis les réglages.
    pub fn session(device: Device) -> Self {
        Self { session: true, keyboard: matches!(device, Device::Mac | Device::Windows | Device::Linux), pad: false, ..Self::settings(device) }
    }

    fn keys(&self) -> bool {
        self.device.has_app_keys() && self.keyboard
    }

    /// Un menu en tuiles (téléviseurs, Linux au salon) plutôt qu'une barre.
    fn menu(&self) -> bool {
        self.device.tv() || self.device == Device::Linux
    }
}

/// Une ligne : les touches, ce qu'elles font, et quand ça marche.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Row {
    pub keys: String,
    pub action: String,
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub when: Option<String>,
}

/// Une rubrique de la liste.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Section {
    /// `keyboard`, `immersive`, `controller`, `pad_mouse`, `remote`, `playstation`, `home`.
    pub id: &'static str,
    pub title: String,
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub note: Option<String>,
    pub rows: Vec<Row>,
}

/// La liste : son titre, sa croix, ses rubriques (jamais vides).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Sheet {
    pub title: String,
    pub close: String,
    pub sections: Vec<Section>,
}

/// L'icône de l'avis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize), serde(rename_all = "lowercase"))]
pub enum Icon {
    Keyboard,
    Gamepad,
    Remote,
}

/// L'avis bref en bas de l'image, à l'arrivée de la première image.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Reminder {
    pub text: String,
    pub icon: Icon,
}

/// Les textes autour de la liste : l'entrée des menus, l'infobulle du
/// bouton, la rubrique des réglages.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Texts {
    /// « Raccourcis » (menus, tuiles, rubrique des réglages).
    pub entry: String,
    /// « Raccourcis (⌃⌥⌘/) » ; sans clavier : « Raccourcis ».
    pub tooltip: String,
    /// Le raccourci de la liste : « ⌃⌥⌘/ », « Ctrl+Alt+Maj+/ » ; vide sans clavier.
    pub shortcut: String,
    pub see: String,
    pub reminder: String,
    pub reminder_help: String,
    pub title: String,
    pub close: String,
}

/// Une touche avec les modificateurs des raccourcis de l'app : « ⌃⌥⌘D »
/// (Mac, iPad), « Ctrl+Alt+Maj+D » (“Ctrl+Alt+Shift+D”).
pub fn chord(device: Device, key: &str, t: &dyn Fn(&str) -> String) -> String {
    if device.apple_keys() { format!("⌃⌥⌘{key}") } else { format!("{}{key}", t("shortcuts.mod_pc")) }
}

/// La touche qui ouvre la liste : celle qui écrit « / » dans la disposition
/// du clavier, avec ou sans Maj.
pub const LIST_KEY: char = '/';

fn row(keys: String, action: String, when: Option<String>) -> Row {
    Row { keys, action, when }
}

/// La rubrique 1, « Clavier ».
fn keyboard(c: &Context, t: &dyn Fn(&str) -> String) -> Vec<Row> {
    let d = c.device;
    let ch = |k: &str| chord(d, k, t);
    let full = matches!(d, Device::Mac | Device::Windows | Device::Linux);
    let android = matches!(d, Device::Android | Device::AndroidTv);
    let mut rows = vec![row(ch("/"), t("shortcuts.action.list"), None)];
    // La barre de la 0.90 : le Mac et Windows d'abord, les autres apps avec leur refonte.
    let deck = matches!(d, Device::Mac | Device::Windows);
    if deck && !c.console {
        rows.push(row(ch("B"), t("shortcuts.action.bar_toggle"), None));
    }
    rows.push(row(ch("C"), t("shortcuts.action.camera"), Some(t("shortcuts.when.camera"))));
    if android {
        rows.push(row(format!("{} {} Q", ch("D"), t("shortcuts.or")), t("shortcuts.action.disconnect"), None));
    } else {
        rows.push(row(ch("D"), t("shortcuts.action.disconnect"), None));
    }
    if full {
        rows.push(row(ch("F"), t("shortcuts.action.fullscreen"), Some(t("shortcuts.when.one_screen"))));
        rows.push(row(ch("M"), t("shortcuts.action.mouse"), None));
    }
    if android {
        rows.push(row(ch("M"), t(if d == Device::AndroidTv { "shortcuts.action.menu" } else { "shortcuts.action.bar" }), None));
    }
    if full {
        if deck {
            rows.push(row(ch("O"), t("shortcuts.action.displays"), None));
        } else {
            rows.push(row(ch("O"), t("shortcuts.action.next_computer"), Some(t("shortcuts.when.computers"))));
        }
    }
    rows.push(row(ch("P"), t("shortcuts.action.pen"), None));
    rows.push(row(ch("R"), t("shortcuts.action.record"), Some(t("shortcuts.when.recording"))));
    rows.push(row(ch("S"), t("shortcuts.action.stats"), None));
    rows.push(row(ch("V"), t("shortcuts.action.mic"), Some(t("shortcuts.when.mic"))));
    if d == Device::Linux {
        rows.push(row(t("shortcuts.keys.esc_hold"), t("shortcuts.action.release_mouse"), Some(t("shortcuts.when.game_mouse"))));
    }
    rows
}

/// La rubrique 2, « Mode immersif » (Mac, Windows, Linux).
fn immersive(c: &Context, t: &dyn Fn(&str) -> String) -> Vec<Row> {
    let d = c.device;
    let mut rows = Vec::new();
    match d {
        Device::Mac => {
            rows.push(row(t("shortcuts.keys.mac_system"), t("shortcuts.action.to_computer"), None));
            if !c.mac_station {
                rows.push(row("⌘".into(), t("shortcuts.action.win_key"), None));
            }
            rows.push(row(t("shortcuts.keys.force_quit"), t("shortcuts.action.stays_mac"), None));
        }
        Device::Windows => {
            rows.push(row(t("shortcuts.keys.pc_system"), t("shortcuts.action.to_computer"), None));
            rows.push(row(t("shortcuts.keys.cad"), t("shortcuts.action.stays_pc"), None));
        }
        Device::Linux => rows.push(row(t("shortcuts.keys.linux_system"), t("shortcuts.action.to_computer"), None)),
        _ => return rows,
    }
    rows.push(row(chord(d, "F", t), t("shortcuts.action.exit_fullscreen"), None));
    rows.push(row(t("shortcuts.keys.other_window"), t("shortcuts.action.exit"), None));
    rows
}

/// La rubrique 3, « Manette » (pas Windows : ses manettes vont au jeu).
fn controller(c: &Context, t: &dyn Fn(&str) -> String) -> Vec<Row> {
    let d = c.device;
    if d == Device::Windows {
        return Vec::new();
    }
    let open = t(if c.menu() { "shortcuts.action.menu" } else { "shortcuts.action.bar" });
    let mut rows = vec![
        row(t("shortcuts.keys.combo"), open, Some(t("shortcuts.when.computer_setting"))),
        row(t("shortcuts.keys.nav"), t("shortcuts.action.nav"), None),
    ];
    if matches!(d, Device::Android | Device::AndroidTv | Device::Linux | Device::Lg) {
        rows.push(row(t("shortcuts.keys.start_select"), t("shortcuts.action.guest_menu"), None));
    }
    let guide = match d {
        Device::AppleTv => Some("shortcuts.keys.guide_appletv"),
        Device::Android | Device::AndroidTv => Some("shortcuts.keys.guide_start"),
        _ => None,
    };
    if let Some(keys) = guide {
        rows.push(row(t(keys), t("shortcuts.action.guide"), Some(t("shortcuts.when.guide_long"))));
    }
    rows
}

/// La rubrique 4, « Manette en souris ».
fn pad_mouse(c: &Context, t: &dyn Fn(&str) -> String) -> Vec<Row> {
    let d = c.device;
    if !matches!(d, Device::AppleTv | Device::Android | Device::AndroidTv | Device::Linux | Device::Lg) {
        return Vec::new();
    }
    let mut rows = vec![
        row(t("shortcuts.keys.left_stick"), t("shortcuts.action.pointer"), Some(t("shortcuts.when.triggers"))),
        row(t("shortcuts.keys.right_stick"), t("shortcuts.action.wheel"), None),
        row("A".into(), t("shortcuts.action.click"), None),
        row("X / B".into(), t("shortcuts.action.right_middle"), None),
    ];
    if matches!(d, Device::AppleTv | Device::Android | Device::AndroidTv) {
        let (switch, start) = match (c.session, c.mac_station) {
            (false, _) => ("shortcuts.when.alt_tab_or_mac", "shortcuts.action.start_or_mac"),
            (true, false) => ("shortcuts.when.alt_tab", "shortcuts.action.start_pc"),
            (true, true) => ("shortcuts.when.cmd_tab", "shortcuts.action.start_mac"),
        };
        rows.push(row(t("shortcuts.keys.dpad"), t("shortcuts.action.arrows"), None));
        rows.push(row("L1 / R1".into(), t("shortcuts.action.windows"), Some(t(switch))));
        rows.push(row("Start".into(), t(start), None));
        rows.push(row("Select".into(), t("shortcuts.keys.esc"), None));
    }
    rows
}

/// La rubrique 5, « Télécommande » (téléviseurs).
fn remote(c: &Context, t: &dyn Fn(&str) -> String) -> Vec<Row> {
    let mut rows = Vec::new();
    match c.device {
        Device::AppleTv => {
            rows.push(row(t("shortcuts.keys.back"), t("shortcuts.action.menu"), Some(t("shortcuts.when.computer_setting"))));
            rows.push(row(t("shortcuts.keys.appletv_mouse"), t("shortcuts.action.remote_mouse"), Some(t("shortcuts.when.touch_mouse"))));
        }
        Device::AndroidTv => {
            rows.push(row(t("shortcuts.keys.back"), t("shortcuts.action.menu"), Some(t("shortcuts.when.computer_setting"))));
            rows.push(row(t("shortcuts.keys.androidtv"), t("shortcuts.action.arrows_enter_space"), None));
            rows.push(row(t("shortcuts.keys.androidtv"), t("shortcuts.action.remote_mouse"), Some(t("shortcuts.when.remote_mouse"))));
        }
        Device::Lg => {
            rows.push(row(t("shortcuts.keys.back"), t("shortcuts.action.menu"), Some(t("shortcuts.when.computer_setting"))));
            rows.push(row(t("shortcuts.keys.back_hold_red"), t("shortcuts.action.menu"), None));
            rows.push(row(t("shortcuts.keys.green"), t("shortcuts.action.retest"), Some(t("shortcuts.when.retest"))));
            rows.push(row(t("shortcuts.keys.magic"), t("shortcuts.action.pointer_clicks"), None));
        }
        _ => {}
    }
    rows
}

/// La rubrique 6, « Partie PlayStation ».
fn playstation(c: &Context, t: &dyn Fn(&str) -> String) -> Vec<Row> {
    let d = c.device;
    let tv = d.tv() || (d == Device::Linux && c.living_room);
    let mut rows = vec![row(t("shortcuts.keys.ps_combo"), t(if tv { "shortcuts.action.menu" } else { "shortcuts.action.game_bar" }), None)];
    if d.tv() {
        let back = if d == Device::Lg { "shortcuts.keys.back_lg" } else { "shortcuts.keys.back" };
        rows.push(row(t(back), t("shortcuts.action.menu"), None));
    }
    if !c.keys() {
        return rows;
    }
    let ch = |k: &str| chord(d, k, t);
    let full = matches!(d, Device::Mac | Device::Windows | Device::Linux);
    let android = matches!(d, Device::Android | Device::AndroidTv);
    rows.push(row(ch("/"), t("shortcuts.action.list"), None));
    if android {
        rows.push(row(format!("{} {} Q", ch("D"), t("shortcuts.or")), t("shortcuts.action.disconnect"), None));
    } else {
        rows.push(row(ch("D"), t("shortcuts.action.disconnect"), None));
    }
    if full {
        rows.push(row(ch("F"), t("shortcuts.action.fullscreen"), None));
        rows.push(row(ch("M"), t("shortcuts.action.capture_mouse"), None));
    }
    if android {
        rows.push(row(ch("M"), t("shortcuts.action.ps_bar_or_mouse"), None));
    }
    if matches!(d, Device::Mac | Device::Ios | Device::Linux) {
        rows.push(row(ch("S"), t("shortcuts.action.stats"), None));
    }
    rows
}

/// La rubrique 7, « À l'accueil » (depuis les réglages seulement).
fn home(c: &Context, t: &dyn Fn(&str) -> String) -> Vec<Row> {
    let mut rows = Vec::new();
    match c.device {
        Device::Mac => rows.push(row("⌘,".into(), t("shortcuts.action.app_settings"), None)),
        Device::Ios if c.keyboard => {
            rows.push(row("⌘,".into(), t("shortcuts.action.app_settings"), None));
            rows.push(row("⌘N".into(), t("shortcuts.action.add_computer"), None));
            rows.push(row("← →".into(), t("shortcuts.action.prev_next_computer"), None));
        }
        Device::Linux => {
            if !c.living_room {
                rows.push(row("F11".into(), t("shortcuts.action.fullscreen"), None));
            }
            if c.link_os {
                rows.push(row(t("shortcuts.keys.start_hold"), t("shortcuts.action.mode"), None));
            }
        }
        _ => {}
    }
    rows
}

/// La liste pour ce contexte : en partie PlayStation, sa rubrique seule ;
/// en session d'ordinateur, les rubriques 1 à 5 ; depuis les réglages, toutes.
pub fn sheet(c: &Context, t: &dyn Fn(&str) -> String) -> Sheet {
    let mut sections = Vec::new();
    let mut push = |id: &'static str, title: &str, note: Option<String>, rows: Vec<Row>| {
        if !rows.is_empty() {
            sections.push(Section { id, title: t(title), note, rows });
        }
    };
    let computer = !(c.session && c.console);
    if computer {
        let immersive_app = matches!(c.device, Device::Mac | Device::Windows | Device::Linux);
        if c.keys() {
            let note = immersive_app.then(|| t("shortcuts.keyboard.note"));
            push("keyboard", "shortcuts.keyboard.title", note, keyboard(c, t));
        }
        if immersive_app && c.keys() {
            let note = match c.immersive {
                None => "shortcuts.immersive.note_settings",
                Some(Immersive::FullScreen) => "shortcuts.immersive.note_fullscreen",
                Some(Immersive::Always) => "shortcuts.immersive.note_always",
                Some(Immersive::Never) => "shortcuts.immersive.note_never",
            };
            push("immersive", "shortcuts.immersive.title", Some(t(note)), immersive(c, t));
        }
        if c.pad {
            push("controller", "shortcuts.controller.title", None, controller(c, t));
            push("pad_mouse", "shortcuts.pad_mouse.title", Some(t("shortcuts.pad_mouse.note")), pad_mouse(c, t));
        }
        if c.device.tv() {
            push("remote", "shortcuts.remote.title", None, remote(c, t));
        }
    }
    if c.console || !c.session {
        push("playstation", "shortcuts.playstation.title", None, playstation(c, t));
    }
    if !c.session {
        push("home", "shortcuts.home.title", None, home(c, t));
    }
    Sheet { title: t("shortcuts.title"), close: t("shortcuts.close"), sections }
}

/// L'avis bref à l'arrivée de la première image : comment ouvrir la liste
/// sur cet appareil. `None` : rien à dire (téléphone sans clavier ni manette).
pub fn reminder(c: &Context, t: &dyn Fn(&str) -> String) -> Option<Reminder> {
    let d = c.device;
    if c.keys() {
        let text = t("shortcuts.reminder.keys").replace("{shortcut}", &chord(d, "/", t));
        return Some(Reminder { text, icon: Icon::Keyboard });
    }
    if d.tv() && c.back_menu {
        return Some(Reminder { text: t("shortcuts.reminder.back"), icon: Icon::Remote });
    }
    let menu = c.menu();
    if c.console && (c.pad || d.tv()) {
        let key = if menu { "shortcuts.reminder.ps_menu" } else { "shortcuts.reminder.ps_bar" };
        return Some(Reminder { text: t(key), icon: Icon::Gamepad });
    }
    if c.combo && (c.pad || d.tv()) && d != Device::Windows {
        let key = if menu { "shortcuts.reminder.combo_menu" } else { "shortcuts.reminder.combo_bar" };
        return Some(Reminder { text: t(key), icon: Icon::Gamepad });
    }
    None
}

/// Les textes autour de la liste (entrée, infobulle, réglages).
pub fn texts(c: &Context, t: &dyn Fn(&str) -> String) -> Texts {
    let shortcut = if c.keys() { chord(c.device, "/", t) } else { String::new() };
    let tooltip = if shortcut.is_empty() { t("shortcuts.entry") } else { t("shortcuts.tooltip").replace("{shortcut}", &shortcut) };
    Texts {
        entry: t("shortcuts.entry"),
        tooltip,
        shortcut,
        see: t("shortcuts.settings.see"),
        reminder: t("shortcuts.settings.reminder"),
        reminder_help: t("shortcuts.settings.reminder_help"),
        title: t("shortcuts.title"),
        close: t("shortcuts.close"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Les clés elles-mêmes (le cœur et les essais des apps vérifient les textes).
    fn key(k: &str) -> String {
        k.to_string()
    }

    fn ids(s: &Sheet) -> Vec<&'static str> {
        s.sections.iter().map(|s| s.id).collect()
    }

    fn keys_of(s: &Sheet, id: &str) -> Vec<String> {
        s.sections.iter().find(|s| s.id == id).map(|s| s.rows.iter().map(|r| r.keys.clone()).collect()).unwrap_or_default()
    }

    #[test]
    fn mac_en_session_face_a_un_pc() {
        let mut c = Context::session(Device::Mac);
        c.immersive = Some(Immersive::FullScreen);
        let s = sheet(&c, &key);
        assert_eq!(ids(&s), ["keyboard", "immersive"]);
        assert_eq!(keys_of(&s, "keyboard"), ["⌃⌥⌘/", "⌃⌥⌘B", "⌃⌥⌘C", "⌃⌥⌘D", "⌃⌥⌘F", "⌃⌥⌘M", "⌃⌥⌘O", "⌃⌥⌘P", "⌃⌥⌘R", "⌃⌥⌘S", "⌃⌥⌘V"]);
        assert!(keys_of(&s, "immersive").contains(&"⌘".to_string()));
        assert_eq!(s.sections[1].note.as_deref(), Some("shortcuts.immersive.note_fullscreen"));
        // Une manette branchée : la combinaison ouvre la barre.
        c.pad = true;
        let s = sheet(&c, &key);
        assert_eq!(ids(&s), ["keyboard", "immersive", "controller"]);
        assert_eq!(s.sections[2].rows[0].action, "shortcuts.action.bar");
    }

    #[test]
    fn face_a_une_station_mac() {
        let mut c = Context::session(Device::Mac);
        c.mac_station = true;
        assert!(!keys_of(&sheet(&c, &key), "immersive").contains(&"⌘".to_string()));
        let mut tv = Context::session(Device::AppleTv);
        tv.pad = true;
        tv.mac_station = true;
        let s = sheet(&tv, &key);
        let rows = &s.sections.iter().find(|s| s.id == "pad_mouse").unwrap().rows;
        assert!(rows.iter().any(|r| r.when.as_deref() == Some("shortcuts.when.cmd_tab")));
        assert!(rows.iter().any(|r| r.action == "shortcuts.action.start_mac"));
    }

    #[test]
    fn windows_sans_manette_et_linux_avec_echap() {
        let mut c = Context::session(Device::Windows);
        c.pad = true;
        let s = sheet(&c, &key);
        assert_eq!(ids(&s), ["keyboard", "immersive"]);
        assert_eq!(keys_of(&s, "keyboard")[..4], ["shortcuts.mod_pc/", "shortcuts.mod_pcB", "shortcuts.mod_pcC", "shortcuts.mod_pcD"]);
        let s = sheet(&Context::session(Device::Linux), &key);
        assert!(keys_of(&s, "keyboard").contains(&"shortcuts.keys.esc_hold".to_string()));
    }

    #[test]
    fn ipad_et_android() {
        let mut c = Context::session(Device::Ios);
        assert!(sheet(&c, &key).sections.is_empty());
        assert_eq!(reminder(&c, &key), None);
        c.keyboard = true;
        let s = sheet(&c, &key);
        assert_eq!(keys_of(&s, "keyboard"), ["⌃⌥⌘/", "⌃⌥⌘C", "⌃⌥⌘D", "⌃⌥⌘P", "⌃⌥⌘R", "⌃⌥⌘S", "⌃⌥⌘V"]);
        assert_eq!(s.sections[0].note, None);
        let mut a = Context::session(Device::Android);
        a.keyboard = true;
        let s = sheet(&a, &key);
        assert_eq!(keys_of(&s, "keyboard")[2], "shortcuts.mod_pcD shortcuts.or Q");
        assert!(s.sections[0].rows.iter().any(|r| r.action == "shortcuts.action.bar"));
        a.device = Device::AndroidTv;
        assert!(sheet(&a, &key).sections[0].rows.iter().any(|r| r.action == "shortcuts.action.menu"));
    }

    #[test]
    fn televiseurs() {
        let mut c = Context::session(Device::Lg);
        let s = sheet(&c, &key);
        assert_eq!(ids(&s), ["remote"]);
        c.pad = true;
        assert_eq!(ids(&sheet(&c, &key)), ["controller", "pad_mouse", "remote"]);
        let r = reminder(&c, &key).unwrap();
        assert_eq!((r.text.as_str(), r.icon), ("shortcuts.reminder.back", Icon::Remote));
        c.back_menu = false;
        assert_eq!(reminder(&c, &key).unwrap().text, "shortcuts.reminder.combo_menu");
        c.combo = false;
        assert_eq!(reminder(&c, &key), None);
    }

    #[test]
    fn partie_playstation() {
        let mut c = Context::session(Device::Windows);
        c.console = true;
        let s = sheet(&c, &key);
        assert_eq!(ids(&s), ["playstation"]);
        assert_eq!(s.sections[0].rows[0].action, "shortcuts.action.game_bar");
        let mut tv = Context::session(Device::AppleTv);
        tv.console = true;
        tv.back_menu = false;
        assert_eq!(reminder(&tv, &key).unwrap().text, "shortcuts.reminder.ps_menu");
    }

    #[test]
    fn depuis_les_reglages() {
        let s = sheet(&Context::settings(Device::Mac), &key);
        assert_eq!(ids(&s), ["keyboard", "immersive", "controller", "playstation", "home"]);
        assert_eq!(s.sections[1].note.as_deref(), Some("shortcuts.immersive.note_settings"));
        let s = sheet(&Context::settings(Device::AndroidTv), &key);
        assert_eq!(ids(&s), ["keyboard", "controller", "pad_mouse", "remote", "playstation"]);
        let rows = &s.sections[2].rows;
        assert!(rows.iter().any(|r| r.when.as_deref() == Some("shortcuts.when.alt_tab_or_mac")));
    }

    #[test]
    fn avis_et_textes() {
        let c = Context::session(Device::Windows);
        let r = reminder(&c, &key).unwrap();
        assert_eq!((r.text.as_str(), r.icon), ("shortcuts.reminder.keys", Icon::Keyboard));
        let x = texts(&c, &key);
        assert_eq!(x.shortcut, "shortcuts.mod_pc/");
        let mut phone = Context::session(Device::Ios);
        phone.pad = true;
        assert_eq!(reminder(&phone, &key).unwrap().text, "shortcuts.reminder.combo_bar");
        assert_eq!(texts(&phone, &key).tooltip, "shortcuts.entry");
        assert_eq!(chord(Device::Mac, "/", &key), "⌃⌥⌘/");
    }
}
