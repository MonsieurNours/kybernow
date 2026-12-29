//! Le panneau de l'icône : une fenêtre avec une vue web qui affiche
//! `server/tray/panel`, la même page sur les trois systèmes.
//!
//! Windows : une fenêtre transparente contre la barre des tâches ; la page
//! dessine la surface, son ombre et son ouverture. Elle se ferme dès qu'elle
//! perd le focus, comme les panneaux de Windows. Linux : une petite fenêtre
//! ordinaire, avec la barre de titre du bureau.
//!
//! La vue web (60 à 100 Mo et ses processus) n'est créée qu'à la première
//! ouverture, et rendue deux minutes après la fermeture : au repos, il ne reste
//! que la fenêtre, vide et cachée.

use std::borrow::Cow;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use serde_json::{Value, json};
use tao::dpi::LogicalSize;
use tao::event::WindowEvent;
use tao::event_loop::{EventLoopProxy, EventLoopWindowTarget};
use tao::window::{Window, WindowBuilder, WindowId};
use wry::http::{Request, Response, header::CONTENT_TYPE};
use wry::{WebContext, WebView, WebViewBuilder};

use crate::app::UserEvent;
use crate::fonts::{ARCHIVO, MARTIAN};
use crate::{TITLE, os};

/// Largeur de la surface, en points ; sa hauteur suit son contenu.
const WIDTH: f64 = 392.0;
/// Autour de la surface, sous Windows : la place de son ombre (à gauche et
/// au-dessus), l'écart avec l'écran et la barre des tâches (à droite et dessous).
#[cfg(windows)]
const SHADOW: f64 = 48.0;
#[cfg(windows)]
const GAP: f64 = 12.0;
/// Fermé depuis ce temps, le panneau rend sa vue web.
const KEEP_ALIVE: Duration = Duration::from_secs(120);

pub struct Panel {
    window: Window,
    webview: Option<WebView>,
    proxy: EventLoopProxy<UserEvent>,
    context: WebContext,
    /// La page a dit « ready » : elle peut recevoir des scripts.
    ready: bool,
    /// L'état et la page à montrer dès qu'elle le sera.
    pending: Option<(Value, String)>,
    /// La page affiche déjà quelque chose : on ne l'ouvre pas deux fois.
    open: bool,
    height: f64,
    shown_at: Instant,
    hidden_at: Instant,
    refocused: bool,
    works: bool,
    #[cfg(windows)]
    anchor: Option<Anchor>,
}

/// Où Windows a mis l'icône, et de quel côté est la barre des tâches.
#[cfg(windows)]
#[derive(Clone, Copy)]
struct Anchor {
    icon: windows_sys::Win32::Foundation::RECT,
    work: windows_sys::Win32::Foundation::RECT,
    edge: &'static str,
}

/// Le bord de l'écran (gauche, haut, droite, bas) que la barre des tâches retire
/// à la place de travail. Barre masquée : en bas.
#[cfg(any(windows, test))]
fn edge(all: [i32; 4], work: [i32; 4]) -> &'static str {
    if work[1] > all[1] {
        "top"
    } else if work[0] > all[0] {
        "left"
    } else if work[2] < all[2] {
        "right"
    } else {
        "bottom"
    }
}

/// Le coin de la fenêtre, contre la barre et du côté de l'horloge.
#[cfg(any(windows, test))]
fn corner(edge: &str, work: [i32; 4], (w, h): (i32, i32)) -> (i32, i32) {
    (if edge == "left" { work[0] } else { work[2] - w }, if edge == "top" { work[1] } else { work[3] - h })
}

fn serve(request: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    const HTML: &str = "text/html; charset=utf-8";
    const CSS: &str = "text/css; charset=utf-8";
    const JS: &str = "text/javascript; charset=utf-8";
    let (body, kind): (&'static [u8], &str) = match request.uri().path() {
        "/" => (include_bytes!("../panel/index.html"), HTML),
        "/panel.css" => (include_bytes!("../panel/panel.css"), CSS),
        "/panel.js" => (include_bytes!("../panel/panel.js"), JS),
        "/kybernow.css" => (include_bytes!("../../../brand/v3/produits/web/kybernow.css"), CSS),
        "/symboles.js" => (include_bytes!("../../../brand/v3/produits/web/symboles.js"), JS),
        "/mouvement.js" => (include_bytes!("../../../brand/v3/produits/web/mouvement.js"), JS),
        "/fonts/archivo.woff2" => (ARCHIVO, "font/woff2"),
        "/fonts/martian.woff2" => (MARTIAN, "font/woff2"),
        _ => return Response::builder().status(404).body(Cow::Borrowed(&[][..])).unwrap(),
    };
    Response::builder().header(CONTENT_TYPE, kind).body(Cow::Borrowed(body)).unwrap()
}

impl Panel {
    pub fn new(target: &EventLoopWindowTarget<UserEvent>, proxy: EventLoopProxy<UserEvent>) -> Result<Self> {
        let window = WindowBuilder::new().with_title(TITLE).with_inner_size(LogicalSize::new(WIDTH, 440.0)).with_resizable(false).with_visible(false);
        #[cfg(windows)]
        let window = {
            use tao::platform::windows::WindowBuilderExtWindows;
            window.with_decorations(false).with_transparent(true).with_always_on_top(true).with_skip_taskbar(true).with_undecorated_shadow(false)
        };
        let window = window.build(target).context("fenêtre du panneau")?;
        let past = Instant::now().checked_sub(Duration::from_secs(1)).unwrap_or_else(Instant::now);
        Ok(Panel {
            window,
            webview: None,
            proxy,
            context: WebContext::new(Some(os::profile().join("tray-webview"))),
            ready: false,
            pending: None,
            open: false,
            height: 0.0,
            shown_at: past,
            hidden_at: past,
            refocused: false,
            works: wry::webview_version().is_ok(),
            #[cfg(windows)]
            anchor: None,
        })
    }

    /// Faux sans vue web sur cet ordinateur : le menu fait tout.
    pub fn works(&self) -> bool {
        self.works
    }

    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    pub fn is_visible(&self) -> bool {
        self.window.is_visible()
    }

    /// Fermé à l'instant par le clic même qui voudrait le rouvrir.
    #[cfg(windows)]
    pub fn just_closed(&self) -> bool {
        self.hidden_at.elapsed() < Duration::from_millis(300)
    }

    fn ensure_webview(&mut self) -> Result<()> {
        if self.webview.is_some() {
            return Ok(());
        }
        let proxy = std::sync::Mutex::new(self.proxy.clone());
        // WebView2 sert le protocole maison en http://kn.localhost/, WebKitGTK en kn://localhost/.
        let base = if cfg!(windows) { "http://kn.localhost/" } else { "kn://localhost/" };
        let webview = WebViewBuilder::new_with_web_context(&mut self.context)
            .with_custom_protocol("kn".into(), |_id, request| serve(request))
            .with_ipc_handler(move |req: Request<String>| {
                let _ = proxy.lock().unwrap_or_else(std::sync::PoisonError::into_inner).send_event(UserEvent::Page(req.body().clone()));
            })
            // Rien d'autre que le panneau dans cette fenêtre.
            .with_navigation_handler(move |url| url.starts_with(base))
            .with_devtools(cfg!(debug_assertions))
            .with_url(base);
        #[cfg(windows)]
        let webview = {
            use wry::WebViewBuilderExtWindows;
            webview.with_transparent(true).with_browser_accelerator_keys(false).with_default_context_menus(false).build(&self.window)
        };
        #[cfg(target_os = "linux")]
        let webview = {
            use tao::platform::unix::WindowExtUnix;
            use wry::WebViewBuilderExtUnix;
            webview.build_gtk(self.window.default_vbox().context("boîte GTK de la fenêtre")?)
        };
        self.webview = Some(webview.context("vue web du panneau")?);
        self.ready = false;
        self.open = false;
        Ok(())
    }

    fn eval(&self, script: &str) {
        if let Some(webview) = self.webview.as_ref().filter(|_| self.ready) {
            let _ = webview.evaluate_script(script);
        }
    }

    /// La page est là : ses textes, puis ce qui l'attendait.
    pub fn ready(&mut self, boot: &Value) {
        self.ready = true;
        self.eval(&format!("kn.boot({boot})"));
        if let Some((state, page)) = self.pending.take() {
            self.reveal(&state, &page);
        }
    }

    fn reveal(&mut self, state: &Value, page: &str) {
        if !self.ready {
            self.pending = Some((state.clone(), page.to_owned()));
            return;
        }
        let page = json!(page);
        self.eval(&format!("kn.state({state})"));
        if self.open {
            self.eval(&format!("kn.show({page})"));
        } else {
            self.open = true;
            self.eval(&format!("kn.open({{ page: {page}, from: {} }})", self.origin()));
        }
        if let Some(webview) = &self.webview {
            let _ = webview.focus();
        }
    }

    fn present(&mut self, page: &str, state: &Value) -> bool {
        if let Err(e) = self.ensure_webview() {
            self.works = false;
            os::alert(&crate::i18n::t("tray.panelFailed", &[("error", &format!("{e:#}"))]));
            return false;
        }
        let fresh = !self.is_visible();
        if fresh {
            self.shown_at = Instant::now();
            self.refocused = false;
        }
        if let Some(webview) = &self.webview {
            let _ = webview.set_visible(true);
        }
        self.window.set_visible(true);
        self.window.set_focus();
        self.reveal(state, page);
        true
    }

    /// L'état nouveau, pour un panneau ouvert seulement.
    pub fn push(&self, state: &Value) {
        if self.is_visible() && self.open && state.is_object() {
            self.eval(&format!("kn.state({state})"));
        }
    }

    /// Se ferme avec son animation ; la page dit « hide » à la fin.
    pub fn close(&mut self) {
        if !self.is_visible() {
            return;
        }
        self.hidden_at = Instant::now();
        if self.ready && self.open { self.eval("kn.close()") } else { self.hide() }
    }

    pub fn hide(&mut self) {
        self.open = false;
        self.pending = None;
        if self.window.is_visible() {
            self.window.set_visible(false);
            self.hidden_at = Instant::now();
        }
        // Une vue cachée se croirait visible, et continuerait d'animer.
        if let Some(webview) = &self.webview {
            let _ = webview.set_visible(false);
        }
    }

    /// Quand rendre la vue web, si elle attend.
    pub fn expiry(&self) -> Option<Instant> {
        (self.webview.is_some() && !self.is_visible()).then(|| self.hidden_at + KEEP_ALIVE)
    }

    pub fn expire(&mut self) {
        if self.expiry().is_some_and(|at| at <= Instant::now()) {
            self.webview = None;
            self.ready = false;
        }
    }
}

// ---------------------------------------------------------------------------
// Linux : une fenêtre

#[cfg(target_os = "linux")]
impl Panel {
    pub fn show(&mut self, page: &str, state: &Value) {
        self.present(page, state);
    }

    fn origin(&self) -> Value {
        Value::Null
    }

    pub fn resize(&mut self, height: f64) {
        self.height = height.clamp(120.0, 900.0);
        self.window.set_inner_size(LogicalSize::new(WIDTH, self.height));
    }

    pub fn on_window(&mut self, event: &WindowEvent) {
        if matches!(event, WindowEvent::CloseRequested) {
            self.hide();
        }
    }

    pub fn copy(&self, text: &str) {
        let clipboard = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
        clipboard.set_text(text);
        clipboard.store();
    }
}

// ---------------------------------------------------------------------------
// Windows : contre la barre des tâches

#[cfg(windows)]
mod windows {
    use tao::platform::windows::WindowExtWindows;
    use tray_icon::menu::{ContextMenu, Menu};
    use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint};
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetForegroundWindow, HWND_TOPMOST, SWP_NOACTIVATE, SetWindowPos};

    use super::*;

    impl Panel {
        fn hwnd(&self) -> HWND {
            self.window.hwnd() as HWND
        }

        /// Ouvre contre la barre des tâches de l'écran où est l'icône.
        pub fn show(&mut self, icon: Option<tray_icon::Rect>, page: &str, state: &Value) {
            if !self.is_visible() {
                let icon = icon.map_or(RECT { left: 0, top: 0, right: 0, bottom: 0 }, |r| {
                    let (x, y) = (r.position.x as i32, r.position.y as i32);
                    RECT { left: x, top: y, right: x + r.size.width as i32, bottom: y + r.size.height as i32 }
                });
                self.anchor = Some(anchor(icon));
                self.place();
            }
            self.present(page, state);
        }

        /// L'icône dans le repère de la page, d'où naît le panneau.
        pub(super) fn origin(&self) -> Value {
            let Some(a) = self.anchor else { return Value::Null };
            let (scale, at) = (self.window.scale_factor(), self.window.outer_position().unwrap_or_default());
            json!({
                "x": f64::from(a.icon.left - at.x) / scale, "y": f64::from(a.icon.top - at.y) / scale,
                "width": f64::from(a.icon.right - a.icon.left) / scale, "height": f64::from(a.icon.bottom - a.icon.top) / scale,
            })
        }

        /// La page dit la hauteur de sa surface.
        pub fn resize(&mut self, height: f64) {
            self.height = height;
            self.place();
        }

        /// Place et taille d'un seul geste : le bord posé contre la barre ne bouge pas.
        fn place(&self) {
            let Some(Anchor { work, edge, .. }) = self.anchor else { return };
            let px = |v: f64| (v * self.window.scale_factor()).round() as i32;
            let (w, all) = (px(SHADOW + WIDTH + GAP), work.bottom - work.top);
            let h = px(SHADOW + self.height.max(120.0) + GAP).min(all);
            let (x, y) = corner(edge, [work.left, work.top, work.right, work.bottom], (w, h));
            unsafe { SetWindowPos(self.hwnd(), HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE) };
            self.eval(&format!("document.documentElement.dataset.edge = {:?}", edge));
        }

        pub fn on_window(&mut self, event: &WindowEvent) {
            match event {
                WindowEvent::Focused(false) => self.focus_lost(),
                WindowEvent::ScaleFactorChanged { .. } => self.place(),
                _ => {}
            }
        }

        /// Un clic ailleurs ferme le panneau. Sauf juste après son ouverture :
        /// ouvert depuis la zone des icônes cachées (le ^ de la barre des
        /// tâches), Windows referme cette zone après le clic et lui reprend le
        /// focus aussitôt (retour du 16/12/2026). Il le reprend alors une fois.
        fn focus_lost(&mut self) {
            if !self.is_visible() {
                return;
            }
            // Le clavier passé de la fenêtre à sa vue web n'est pas un départ.
            let ahead = unsafe { GetForegroundWindow() };
            if ahead == self.hwnd() {
                return;
            }
            if !self.refocused && self.shown_at.elapsed() < Duration::from_millis(600) {
                self.refocused = true;
                let proxy = self.proxy.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(150));
                    let _ = proxy.send_event(UserEvent::Refocus);
                });
                return;
            }
            self.close();
        }

        /// Refusé par Windows, le focus ne reviendra pas : sans lui, un clic
        /// ailleurs ne fermerait plus le panneau.
        pub fn refocus(&mut self) {
            if !self.is_visible() {
                return;
            }
            self.window.set_focus();
            if unsafe { GetForegroundWindow() } != self.hwnd() {
                self.close();
            } else if let Some(webview) = &self.webview {
                let _ = webview.focus();
            }
        }

        /// Le menu de Windows, sous le pointeur ; au clavier, contre l'icône.
        pub fn popup(&self, menu: &Menu, icon: Option<tray_icon::Rect>) {
            let mut at = POINT { x: 0, y: 0 };
            unsafe { GetCursorPos(&mut at) };
            let away = icon.filter(|r| {
                let (x, y) = (r.position.x as i32, r.position.y as i32);
                !(x..=x + r.size.width as i32).contains(&at.x) || !(y..=y + r.size.height as i32).contains(&at.y)
            });
            // La position demandée part du coin de la fenêtre.
            let position = away.map(|r| {
                let origin = self.window.inner_position().unwrap_or_default();
                tray_icon::menu::dpi::Position::Physical(tray_icon::menu::dpi::PhysicalPosition::new(r.position.x as i32 - origin.x, r.position.y as i32 - origin.y))
            });
            unsafe { menu.show_context_menu_for_hwnd(self.window.hwnd(), position) };
        }

        pub fn copy(&self, text: &str) {
            const CF_UNICODETEXT: u32 = 13;
            let data = crate::wide(text);
            unsafe {
                if OpenClipboard(self.hwnd()) == 0 {
                    return;
                }
                EmptyClipboard();
                let memory = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
                let to = GlobalLock(memory);
                if !to.is_null() {
                    std::ptr::copy_nonoverlapping(data.as_ptr(), to.cast(), data.len());
                    GlobalUnlock(memory);
                    // La mémoire est au presse-papiers, qui la rendra.
                    SetClipboardData(CF_UNICODETEXT, memory);
                }
                CloseClipboard();
            }
        }
    }

    /// L'écran de l'icône ; sans elle (cachée derrière le ^), l'écran principal.
    fn anchor(icon: RECT) -> Anchor {
        let center = POINT { x: (icon.left + icon.right) / 2, y: (icon.top + icon.bottom) / 2 };
        let info = unsafe {
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(MonitorFromPoint(center, MONITOR_DEFAULTTONEAREST), &mut info);
            info
        };
        let (all, work) = (info.rcMonitor, info.rcWork);
        let sides = |r: RECT| [r.left, r.top, r.right, r.bottom];
        Anchor { icon, work, edge: super::edge(sides(all), sides(work)) }
    }
}

#[cfg(test)]
mod tests {
    use super::{corner, edge};

    /// La barre de chaque côté (Windows 10), sur un écran à gauche du principal :
    /// le panneau la touche, du côté de l'horloge, sans jamais sortir.
    #[test]
    fn contre_la_barre_des_quatre_cotes() {
        let all = [-1920, 0, 0, 1080];
        for (work, side, at) in [
            ([-1920, 0, 0, 1032], "bottom", (-400, 532)),
            ([-1920, 48, 0, 1080], "top", (-400, 48)),
            ([-1858, 0, 0, 1080], "left", (-1858, 580)),
            ([-1920, 0, -62, 1080], "right", (-462, 580)),
            (all, "bottom", (-400, 580)),
        ] {
            assert_eq!(edge(all, work), side);
            assert_eq!(corner(side, work, (400, 500)), at, "{side}");
        }
    }
}
