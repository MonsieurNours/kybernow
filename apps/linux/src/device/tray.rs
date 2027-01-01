//! L'icône près de l'horloge (StatusNotifierItem) : le système la montre et dessine son menu ; ce qu'elle dit vient de
//! `crate::tray`. Un bureau qui n'en montre pas (GNOME sans extension, Steam Deck en mode Jeu) : pas d'icône, et l'app se
//! ferme avec sa fenêtre comme avant.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{CheckmarkItem, MenuItem, StandardItem, SubMenu};

use crate::app::App;
use crate::tray::{Act, Item, Look};

#[path = "../../../../brand/v3/produits/icones-systeme/rust/tray_icons.rs"]
#[allow(dead_code)]
mod brand;

struct Icon {
    look: Look,
    said: String,
    menu: Vec<Item>,
    acts: Sender<Act>,
}

fn state(l: Look) -> brand::State {
    use brand::State;
    match l { Look::Idle => State::Idle, Look::Update => State::Update, Look::Session => State::Session, Look::Lent => State::Lent, Look::Recording => State::Recording, Look::Attention => State::Attention, Look::Off => State::Stopped }
}

/// Le dessin installé avec l'app, que GNOME et Plasma teintent à la couleur de leur barre ; vide : pas installé.
fn themed(l: Look) -> String {
    if crate::APP_ID != "fr.leslignesclaires.kybernow" { return String::new() }
    let name = format!("{}-{}-symbolic", crate::APP_ID, l.name());
    let there = ["/app/share", "/usr/share"].iter().any(|d| std::path::Path::new(&format!("{d}/icons/hicolor/24x24/status/{name}.svg")).exists());
    if there { name } else { String::new() }
}

/// Le même en points, blanc : pour un bureau qui ne lit pas les dessins installés.
fn drawn(l: Look) -> Vec<ksni::Icon> {
    [16u32, 20, 24, 32]
        .into_iter()
        .filter_map(|n| {
            let p = crate::ui::canvas::decode_png(brand::mask(brand::Product::Link, state(l), n)?)?;
            let data = p.pixels().iter().flat_map(|c| [c.alpha(), 255, 255, 255]).collect();
            Some(ksni::Icon { width: n as i32, height: n as i32, data })
        })
        .collect()
}

fn line(i: &Item) -> MenuItem<Icon> {
    if i.line { return MenuItem::Separator }
    // Un « _ » dans un nom n'est pas un raccourci.
    let label = i.text.replace('_', "__");
    if !i.sub.is_empty() { return SubMenu { label, submenu: i.sub.iter().map(line).collect(), ..Default::default() }.into() }
    let act = i.act.clone();
    let go = Box::new(move |t: &mut Icon| { let _ = t.acts.send(act.clone()); });
    match i.on {
        Some(checked) => CheckmarkItem { label, checked, enabled: !i.off, activate: go, ..Default::default() }.into(),
        None => StandardItem { label, enabled: !i.off, activate: go, ..Default::default() }.into(),
    }
}

impl ksni::Tray for Icon {
    fn id(&self) -> String {
        crate::APP_ID.into()
    }
    fn title(&self) -> String {
        "KyberNow Link".into()
    }
    fn icon_name(&self) -> String {
        themed(self.look)
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        if themed(self.look).is_empty() { drawn(self.look) } else { Vec::new() }
    }
    fn status(&self) -> ksni::Status {
        if self.look == Look::Attention { ksni::Status::NeedsAttention } else { ksni::Status::Active }
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip { title: "KyberNow Link".into(), description: self.said.clone(), ..Default::default() }
    }
    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.acts.send(Act::Open);
    }
    fn menu(&self) -> Vec<MenuItem<Self>> {
        self.menu.iter().map(line).collect()
    }
}

/// L'icône vue de la boucle. Tout ce qui parle au bureau se fait sur un autre fil.
pub struct Tray {
    handle: Option<Handle<Icon>>,
    starting: Option<Receiver<Handle<Icon>>>,
    acts: Receiver<Act>,
    shown: Option<(Look, String, Vec<Item>)>,
    next: Instant,
}

impl Tray {
    pub fn start(app: &App) -> Tray {
        let (tx, acts) = channel();
        let (ready, starting) = channel();
        let icon = Icon { look: crate::tray::look(app), said: crate::tray::tooltip(app), menu: crate::tray::menu(app), acts: tx };
        std::thread::spawn(move || {
            // Dans un Flatpak, l'app n'a pas de nom de service à elle.
            let sandboxed = std::path::Path::new("/.flatpak-info").exists();
            match icon.disable_dbus_name(sandboxed).spawn() {
                Ok(h) => { let _ = ready.send(h); }
                Err(e) => log::info!("icône : ce bureau n'en montre pas ({e})"),
            }
        });
        Tray { handle: None, starting: Some(starting), acts, shown: None, next: Instant::now() }
    }

    /// L'icône est là : la fenêtre peut se fermer sans que l'app devienne introuvable.
    pub fn alive(&self) -> bool {
        self.handle.as_ref().is_some_and(|h| !h.is_closed())
    }

    /// Le menu suit l'app, quatre fois par seconde au plus ; rend ce qui y a été choisi.
    pub fn step(&mut self, app: &App) -> Vec<Act> {
        if let Some(h) = self.starting.as_ref().and_then(|r| r.try_recv().ok()) { (self.handle, self.starting) = (Some(h), None) }
        if self.alive() && Instant::now() >= self.next {
            self.next = Instant::now() + Duration::from_millis(250);
            let now = (crate::tray::look(app), crate::tray::tooltip(app), crate::tray::menu(app));
            if self.shown.as_ref() != Some(&now) {
                self.shown = Some(now.clone());
                let h = self.handle.clone();
                std::thread::spawn(move || h.map(|h| h.update(|t| (t.look, t.said, t.menu) = now)));
            }
        }
        self.acts.try_iter().collect()
    }
}

/// Une notification du système, par le portail du bureau.
/// L'app s'en va : son mot de fermeture ne dit plus vrai.
pub fn unsay() {
    let send = || -> zbus::Result<()> {
        let c = zbus::blocking::Connection::session()?;
        c.call_method(Some("org.freedesktop.portal.Desktop"), "/org/freedesktop/portal/desktop", Some("org.freedesktop.portal.Notification"), "RemoveNotification", &("kybernow",))?;
        Ok(())
    };
    let _ = send();
}

pub fn notify(title: String, text: String) {
    notify_then(title, text, || {});
}

/// La même ; `then` : le système l'a prise.
pub fn notify_then(title: String, text: String, then: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        let send = || -> zbus::Result<()> {
            let c = zbus::blocking::Connection::session()?;
            let mut n = std::collections::HashMap::new();
            n.insert("title", zbus::zvariant::Value::from(title.as_str()));
            n.insert("body", zbus::zvariant::Value::from(text.as_str()));
            c.call_method(Some("org.freedesktop.portal.Desktop"), "/org/freedesktop/portal/desktop", Some("org.freedesktop.portal.Notification"), "AddNotification", &("kybernow", n))?;
            Ok(())
        };
        match send() { Ok(()) => then(), Err(e) => log::info!("notification : {e}") }
    });
}
