//! L'icône de KyberNow Station près de l'horloge, sous Windows et sous Linux
//! (docs/icone-station.md).
//!
//! - Windows : clic, le panneau ; clic droit, le menu de Windows.
//! - Linux : un clic ouvre le menu (l'extension AppIndicator de GNOME et Plasma
//!   n'affichent que lui) ; le panneau y est une petite fenêtre, qu'ouvrent les
//!   entrées du menu et le lancement de KyberNow Station depuis les apps.
//!
//! Ce qui s'affiche est calculé par `station_view` ; ce que la Station devient,
//! suivi par `model`. La boucle dort tant que rien ne change.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::Result;
use serde_json::{Value, json};
use tao::event::{Event, StartCause};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tray_icon::menu::{CheckMenuItem, IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{TrayIcon, TrayIconBuilder};
#[cfg(windows)]
use tray_icon::{MouseButton, MouseButtonState, TrayIconEvent};

use crate::i18n::{lang, t};
use crate::icons::Look;
use crate::model::{self, Shared, lock};
use crate::panel::Panel;
use crate::{TITLE, os};

/// Deux « Toc toc » : trois secondes d'écart au moins (docs/sons.md).
const KNOCK_APART: Duration = Duration::from_secs(3);

/// Ce qui réveille la boucle.
pub enum UserEvent {
    /// La Station a changé.
    Changed,
    #[cfg(windows)]
    Tray(TrayIconEvent),
    Menu(MenuEvent),
    /// Un message de la page du panneau.
    Page(String),
    /// Une demande venue d'ailleurs : notification, seconde ouverture.
    Order(Value),
    /// Le panneau reprend le focus perdu à son ouverture (`Panel::focus_lost`).
    #[cfg(windows)]
    Refocus,
}

struct App {
    tray: TrayIcon,
    panel: Panel,
    toasts: os::Toasts,
    /// Le dernier « Toc toc ».
    knocked: Option<Instant>,
    shared: Shared,
    wake: Sender<()>,
    /// La dernière vue calculée.
    view: Value,
    /// Ce que l'icône montre déjà : on n'y retouche que si cela change.
    look: Option<(Look, u32, bool)>,
    tooltip: String,
    menu: BuiltMenu,
    /// Les avis en cours, et ceux qu'on ne montre qu'une fois pour toutes.
    notices: HashSet<String>,
    once: Once,
    done: bool,
}

pub fn run() -> Result<()> {
    if !os::single_instance() {
        return second_launch();
    }
    os::prepare();
    // Un prêt mal fini (agent tombé, ordinateur redémarré en plein prêt) : remis en état.
    #[cfg(windows)]
    std::thread::spawn(crate::lend::agent::repair_at_start);

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let shared = Shared::default();
    let (wake, woken) = mpsc::channel();
    {
        let (shared, send) = (shared.clone(), sender(&proxy));
        std::thread::spawn(move || model::watch(shared, woken, move || send(UserEvent::Changed)));
    }
    #[cfg(windows)]
    {
        let send = sender(&proxy);
        // Le survol n'a rien à faire faire : il ne réveille pas la boucle.
        TrayIconEvent::set_event_handler(Some(move |e| {
            if matches!(e, TrayIconEvent::Click { .. }) {
                send(UserEvent::Tray(e));
            }
        }));
    }
    let send = sender(&proxy);
    MenuEvent::set_event_handler(Some(move |e| send(UserEvent::Menu(e))));
    let send = sender(&proxy);
    let toasts = os::Toasts::new(move |order| send(UserEvent::Order(order)));
    #[cfg(target_os = "linux")]
    os::listen(sender(&proxy));

    let panel = Panel::new(&event_loop, proxy)?;
    let mut app = App {
        tray: tray(&panel)?,
        panel,
        toasts,
        knocked: None,
        shared,
        wake,
        view: Value::Null,
        look: None,
        tooltip: String::new(),
        menu: BuiltMenu::default(),
        notices: HashSet::new(),
        once: Once::load(),
        done: false,
    };
    #[cfg(target_os = "linux")]
    if std::env::args().nth(1).as_deref() != Some(crate::BACKGROUND_ARG) {
        app.order(&os::first_page());
    }

    event_loop.run(move |event, _, control_flow| {
        match event {
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => app.refresh(),
            Event::UserEvent(UserEvent::Changed) => app.refresh(),
            #[cfg(windows)]
            Event::UserEvent(UserEvent::Tray(e)) => app.on_tray(e),
            Event::UserEvent(UserEvent::Menu(e)) => {
                if let Some(cmd) = app.menu.commands.iter().find(|(id, _)| *id == *e.id()).map(|(_, c)| c.clone()) {
                    app.order(&cmd);
                }
            }
            Event::UserEvent(UserEvent::Page(text)) => app.on_page(&text),
            Event::UserEvent(UserEvent::Order(order)) => app.order(&order),
            #[cfg(windows)]
            Event::UserEvent(UserEvent::Refocus) => app.panel.refocus(),
            Event::WindowEvent { window_id, event, .. } if app.panel.id() == window_id => app.panel.on_window(&event),
            _ => {}
        }
        *control_flow = match (app.done, app.next_wake()) {
            (true, _) => ControlFlow::Exit,
            (_, Some(at)) => ControlFlow::WaitUntil(at),
            _ => ControlFlow::Wait,
        };
    });
}

/// Une copie partageable de l'entrée de la boucle.
fn sender(proxy: &EventLoopProxy<UserEvent>) -> impl Fn(UserEvent) + Send + Sync + Clone + 'static {
    let proxy = Arc::new(Mutex::new(proxy.clone()));
    move |event| {
        let _ = proxy.lock().unwrap_or_else(std::sync::PoisonError::into_inner).send_event(event);
    }
}

/// KyberNow Station ouverte une seconde fois : Admin sous Windows (menu
/// Démarrer) ; sous Linux, la fenêtre de l'icône déjà là.
fn second_launch() -> Result<()> {
    #[cfg(target_os = "linux")]
    return os::ask_first(std::env::args().nth(1).as_deref());
    #[cfg(windows)]
    model::open_page("")
}

fn tray(panel: &Panel) -> Result<TrayIcon> {
    let _ = panel;
    let tray = TrayIconBuilder::new().with_id("kybernow-station").with_tooltip(TITLE);
    // Linux : le menu fait l'icône ; il se remplit au premier relevé.
    #[cfg(target_os = "linux")]
    let tray = {
        let tray = tray.with_menu(Box::new(Menu::new()));
        // Sans titre ici : GNOME l'écrirait en toutes lettres à côté de l'icône (vu le 29/12/2026).
        // Le dossier « temporaire » de tray-icon est celui où le bureau cherche les
        // dessins ; rien n'y est écrit, l'icône n'est donnée que par son nom.
        match os::icon_folder() {
            Some(folder) => tray.with_temp_dir_path(folder),
            None => tray,
        }
    };
    Ok(tray.build()?)
}

impl App {
    /// La boucle se réveille d'elle-même pour un décompte, et pour rendre la
    /// mémoire du panneau quelque temps après sa fermeture.
    fn next_wake(&mut self) -> Option<Instant> {
        let second = (self.view["ticking"] == true && !self.panel.is_visible()).then(|| Instant::now() + Duration::from_secs(1));
        [second, self.panel.expiry()].into_iter().flatten().min()
    }

    fn input(&self) -> Value {
        let mut input = lock(&self.shared).input();
        input["no_panel"] = (!self.panel.works()).into();
        input
    }

    fn refresh(&mut self) {
        self.panel.expire();
        if !lock(&self.shared).known() {
            return;
        }
        let input = self.input();
        // Panneau fermé : ni pages ni QR codes à préparer.
        self.view = if self.panel.is_visible() { station_view::view(&input) } else { station_view::summary(&input) };
        self.show_icon();
        self.show_notices();
        #[cfg(target_os = "linux")]
        self.menu.show(&self.tray, &self.view["menu"]);
        self.panel.push(&self.view["panel"]);
    }

    fn show_icon(&mut self) {
        let look = Look::from_name(self.view["icon"].as_str().unwrap_or_default());
        #[cfg(windows)]
        {
            let (size, dark) = (os::icon_size(), os::light_bar());
            if self.look != Some((look, size, dark)) && crate::icons::icon(look, size, dark).is_ok_and(|i| self.tray.set_icon(Some(i)).is_ok()) {
                self.look = Some((look, size, dark));
            }
        }
        #[cfg(target_os = "linux")]
        if self.look != Some((look, 0, false)) {
            os::set_icon(&self.tray, look);
            self.look = Some((look, 0, false));
        }
        let tooltip = self.view["tooltip"].as_str().unwrap_or(TITLE);
        if self.tooltip != tooltip {
            // Linux : pas d'infobulle, mais un titre que Plasma montre au survol.
            #[cfg(target_os = "linux")]
            os::set_title(&self.tray, &tooltip.replace('\n', " · "));
            #[cfg(windows)]
            let _ = self.tray.set_tooltip(Some(clip(tooltip)));
            self.tooltip = tooltip.to_owned();
        }
    }

    /// Un avis nouveau, une fois chacun ; retiré quand il n'a plus lieu d'être.
    fn show_notices(&mut self) {
        // Admin muet un instant : ses avis reviendraient comme neufs.
        if lock(&self.shared).state().is_null() {
            return;
        }
        let all = self.view["notices"].as_array().cloned().unwrap_or_default();
        let ids: HashSet<String> = all.iter().filter_map(|n| n["id"].as_str().map(str::to_owned)).collect();
        for gone in self.notices.difference(&ids) {
            self.toasts.hide(gone);
        }
        let known = std::mem::replace(&mut self.notices, ids);
        for mut notice in all {
            let id = notice["id"].as_str().unwrap_or_default().to_owned();
            if known.contains(&id) || (notice["once"] == true && !self.once.first(&id)) || self.panel.is_visible() {
                continue;
            }
            // Windows ouvre le panneau pour ce qui se lit tout de suite (un code à
            // comparer), ou quand ses notifications sont coupées.
            let panel = cfg!(windows) && notice["reveal"] == true;
            // « Toc toc » une fois par demande, trois secondes d'écart au moins (docs/sons.md).
            let knock = notice["knock"] == true && self.knocked.is_none_or(|at| at.elapsed() >= KNOCK_APART);
            notice["knock"] = knock.into();
            if knock {
                self.knocked = Some(Instant::now());
                #[cfg(windows)]
                os::knock();
            }
            if (panel || !self.toasts.show(&notice)) && cfg!(windows) && notice["once"] != true {
                self.reveal(notice["open"]["page"].as_str().unwrap_or("home"));
            }
        }
    }

    /// Le panneau, sur une page.
    fn reveal(&mut self, page: &str) {
        let input = self.input();
        self.view = station_view::view(&input);
        #[cfg(windows)]
        self.panel.show(self.tray.rect(), page, &self.view["panel"]);
        #[cfg(target_os = "linux")]
        self.panel.show(page, &self.view["panel"]);
        let _ = self.wake.send(());
    }

    #[cfg(windows)]
    fn on_tray(&mut self, event: TrayIconEvent) {
        match event {
            TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } => {
                if self.panel.is_visible() {
                    self.panel.close();
                } else if !self.panel.just_closed() {
                    if self.panel.works() { self.reveal("home") } else { self.open_menu(None) }
                }
            }
            TrayIconEvent::Click { button: MouseButton::Right, button_state: MouseButtonState::Up, rect, .. } => self.open_menu(Some(rect)),
            _ => {}
        }
    }

    /// Le menu de Windows, fait au moment de l'ouvrir.
    #[cfg(windows)]
    fn open_menu(&mut self, rect: Option<tray_icon::Rect>) {
        let input = self.input();
        self.view = station_view::summary(&input);
        let menu = self.menu.build(&self.view["menu"]);
        self.panel.close();
        self.panel.popup(&menu, rect);
    }

    fn on_page(&mut self, text: &str) {
        let Ok(message) = serde_json::from_str::<Value>(text) else { return };
        match message["cmd"].as_str() {
            Some("ready") => {
                let texts = json!({ "texts": station_view::panel_texts(lang()), "os": os::NAME, "lang": lang().code(), "theme": os::theme() });
                self.panel.ready(&texts);
            }
            Some("size") => self.panel.resize(message["height"].as_f64().unwrap_or_default()),
            Some("hide") => {
                self.panel.hide();
                lock(&self.shared).clear_error();
            }
            _ => self.order(&message),
        }
    }

    /// Une demande de la personne : du panneau, du menu ou d'une notification.
    fn order(&mut self, message: &Value) {
        if let (Some(page), None) = (message["page"].as_str(), message["cmd"].as_str()) {
            let page = page.to_owned();
            if self.panel.works() { self.reveal(&page) } else { self.without_panel(&page) }
            return;
        }
        let order = station_view::command(message);
        let visible = self.panel.is_visible();
        let (shared, wake) = (&self.shared, &self.wake);
        if order["admin"].is_object() {
            return model::ask_admin(shared, wake, visible, &order);
        }
        match order["system"].as_str().unwrap_or_default() {
            "start" => model::start(shared, wake, visible),
            "stop" => model::stop(shared, wake, visible),
            "restart" => model::restart(shared, wake, visible),
            "update" => model::update(shared, wake, visible),
            "startup" => model::set_startup(shared, wake, visible, order["on"] == true),
            "resetPassword" => model::reset_password(shared, wake, visible),
            "openAdmin" => {
                let page = order["page"].as_str().unwrap_or_default().to_owned();
                model::open_admin(shared, wake, visible, page);
                self.panel.close();
            }
            "whatsNew" => {
                model::open_admin(shared, wake, visible, "systeme".into());
                self.panel.close();
            }
            "openWeb" => {
                if let Some(url) = self.view["panel"]["web"]["url"].as_str() {
                    os::open(url);
                }
                self.panel.close();
            }
            "openVideos" => self.open_video(false),
            "openVideo" => self.open_video(true),
            "copy" => self.panel.copy(order["text"].as_str().unwrap_or_default()),
            "quit" => self.done = true,
            "stopAndQuit" => {
                if let Err(e) = os::stop_server() {
                    os::alert(&format!("{e:#}"));
                }
                self.done = true;
            }
            _ => {}
        }
    }

    /// Le dossier des vidéos, ou la dernière : rien d'autre ne s'ouvre d'ici.
    fn open_video(&mut self, last: bool) {
        let recording = lock(&self.shared).state()["recording"].clone();
        let Some(folder) = recording["folder"].as_str().map(PathBuf::from) else { return };
        let file = recording["last"]["file"].as_str().filter(|_| last).map(PathBuf::from).and_then(|f| Some(folder.join(f.file_name()?)));
        match file.filter(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp4")) && f.is_file()) {
            Some(file) => os::open_file(&file),
            None if folder.is_dir() => os::open_file(&folder),
            // Rien d'enregistré encore : le dossier n'existe pas.
            None => os::alert(&t("tray.errors.noVideos", &[("path", &folder.display())])),
        }
        self.panel.close();
    }

    /// Sans vue web : la question dans un message, et Admin pour le reste.
    fn without_panel(&mut self, page: &str) {
        let input = self.input();
        let ask = station_view::view(&input)["panel"]["asks"][page].clone();
        if ask.is_object() {
            if os::confirm(&format!("{}\n\n{}", ask["title"].as_str().unwrap_or_default(), ask["text"].as_str().unwrap_or_default())) {
                self.order(&ask["cmd"]);
            }
            return;
        }
        let page = match page {
            "lend" => "pret",
            "station" => "systeme",
            _ => "",
        };
        model::open_admin(&self.shared, &self.wake, false, page.into());
    }
}

/// Windows coupe une infobulle à 127 signes : mieux vaut finir par « … ».
#[cfg(windows)]
fn clip(text: &str) -> String {
    if text.encode_utf16().count() <= 127 {
        return text.to_owned();
    }
    let mut out = String::new();
    for c in text.chars() {
        if out.encode_utf16().count() >= 125 {
            break;
        }
        out.push(c);
    }
    out + "…"
}

// ---------------------------------------------------------------------------
// Menu du système

/// Le menu tel qu'il est affiché, et ce que demande chacune de ses entrées.
#[derive(Default)]
struct BuiltMenu {
    commands: Vec<(tray_icon::menu::MenuId, Value)>,
    /// Linux garde un menu en place : ce qu'il contient, pour ne changer que
    /// les textes tant que ses entrées restent les mêmes.
    #[cfg(target_os = "linux")]
    shape: String,
    #[cfg(target_os = "linux")]
    items: Vec<Text>,
}

/// Une entrée dont le texte peut changer sans refaire le menu.
#[cfg(target_os = "linux")]
enum Text {
    Item(MenuItem),
    Check(CheckMenuItem),
    Sub(Submenu),
}

impl BuiltMenu {
    fn build(&mut self, entries: &Value) -> Menu {
        self.commands.clear();
        #[cfg(target_os = "linux")]
        self.items.clear();
        let menu = Menu::new();
        self.fill(entries, &|item| menu.append(item));
        menu
    }

    fn fill(&mut self, entries: &Value, append: &dyn Fn(&dyn IsMenuItem) -> tray_icon::menu::Result<()>) {
        for e in entries.as_array().into_iter().flatten() {
            if e["separator"] == true {
                let _ = append(&PredefinedMenuItem::separator());
                continue;
            }
            let (text, enabled) = (label(e), e["disabled"] != true);
            if e["items"].is_array() {
                let sub = Submenu::new(&text, enabled);
                self.fill(&e["items"], &|item| sub.append(item));
                let _ = append(&sub);
                #[cfg(target_os = "linux")]
                self.items.push(Text::Sub(sub));
            } else if let Some(on) = e["checked"].as_bool() {
                let item = CheckMenuItem::new(&text, enabled, on, None);
                self.commands.push((item.id().clone(), e["cmd"].clone()));
                let _ = append(&item);
                #[cfg(target_os = "linux")]
                self.items.push(Text::Check(item));
            } else {
                let item = MenuItem::new(&text, enabled, None);
                self.commands.push((item.id().clone(), e["cmd"].clone()));
                let _ = append(&item);
                #[cfg(target_os = "linux")]
                self.items.push(Text::Item(item));
            }
        }
    }

    /// Linux : le menu en place suit la vue. Le refaire fermerait celui que la
    /// personne a ouvert ; quand seuls des textes changent, on les change sur place.
    #[cfg(target_os = "linux")]
    fn show(&mut self, tray: &TrayIcon, entries: &Value) {
        let mut texts = vec![];
        let shape = shape(entries, &mut texts);
        if shape != self.shape {
            let menu = self.build(entries);
            tray.set_menu(Some(Box::new(menu)));
            self.shape = shape;
            return;
        }
        for (item, text) in self.items.iter().zip(texts) {
            match item {
                Text::Item(i) if i.text() != text => i.set_text(text),
                Text::Check(i) if i.text() != text => i.set_text(text),
                Text::Sub(i) if i.text() != text => i.set_text(text),
                _ => {}
            }
        }
    }
}

/// « Autorisations… (2 sur 3) » : la valeur suit le texte.
fn label(entry: &Value) -> String {
    let text = entry["text"].as_str().unwrap_or_default();
    // « & » souligne la lettre suivante dans un menu : un nom peut en contenir.
    let text = text.replace('&', "&&");
    match entry["value"].as_str() {
        Some(value) => format!("{text} ({value})"),
        None => text,
    }
}

/// Le menu sans ses textes ; `texts` les reçoit dans l'ordre où
/// [`BuiltMenu::fill`] range ses entrées (un sous-menu après son contenu).
#[cfg(target_os = "linux")]
fn shape(entries: &Value, texts: &mut Vec<String>) -> String {
    let mut out = String::new();
    for e in entries.as_array().into_iter().flatten() {
        if e["separator"] == true {
            out.push('-');
            continue;
        }
        if e["items"].is_array() {
            out.push_str(&format!("[{}]", shape(&e["items"], texts)));
        }
        out.push_str(&format!("{}{}{};", e["cmd"], e["disabled"] == true, e["checked"]));
        texts.push(label(e));
    }
    out
}

// ---------------------------------------------------------------------------

/// Les avis montrés une fois pour toutes (une version prête) : gardés dans le profil.
struct Once {
    path: PathBuf,
    seen: Vec<String>,
}

impl Once {
    fn load() -> Self {
        let path = os::profile().join("avis.json");
        let seen = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Once { path, seen }
    }

    fn first(&mut self, id: &str) -> bool {
        if self.seen.iter().any(|s| s == id) {
            return false;
        }
        self.seen.push(id.to_owned());
        // Les plus anciens ne reviendront pas.
        let extra = self.seen.len().saturating_sub(20);
        self.seen.drain(..extra);
        let _ = self.path.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(&self.path, json!(self.seen).to_string());
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_nom_ne_souligne_rien() {
        assert_eq!(label(&json!({ "text": "PC de Léa & Max" })), "PC de Léa && Max");
        assert_eq!(label(&json!({ "text": "Autorisations…", "value": "2 sur 3" })), "Autorisations… (2 sur 3)");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn un_texte_qui_change_ne_refait_pas_le_menu() {
        let menu = |text: &str, off: bool| json!([{ "text": text, "cmd": { "cmd": "stopRecording" } }, { "separator": true }, { "text": "Station", "items": [{ "text": "Arrêter", "disabled": off }] }]);
        let (mut a, mut b, mut c) = (vec![], vec![], vec![]);
        let first = shape(&menu("Arrêter (02:14)", false), &mut a);
        assert_eq!(first, shape(&menu("Arrêter (02:16)", false), &mut b));
        assert_ne!(first, shape(&menu("Arrêter (02:16)", true), &mut c));
        assert_eq!(b, ["Arrêter (02:16)", "Arrêter", "Station"]);
    }
}
