//! La fenêtre du panneau de l'icône près de l'horloge : ouverte au clic, contre la barre des tâches, fermée par un clic
//! ailleurs. Ce qu'elle montre vient de `panel.rs`. Sa page n'existe qu'à partir du premier clic, et elle est rendue
//! deux minutes après sa fermeture : l'icône ne coûte rien à qui ne s'en sert pas.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, HWND_TOPMOST, SWP_NOACTIVATE, SetForegroundWindow, SetWindowPos};

use super::{tray_command, tray_state};
use crate::i18n;
use crate::menu::{self, Cmd};
use crate::panel::{self, Confirm};
use crate::sync::Locked;

#[path = "../../../../server/tray/src/place.rs"]
mod place;

pub const WINDOW: &str = "tray";
/// Largeur de la surface, et la marge de son ombre (server/tray/panel/panel.css).
const WIDTH: f64 = 392.0;
const SHADOW: f64 = 56.0;
const GAP: f64 = 12.0;
/// La page fermée est rendue après ce délai.
const KEPT: Duration = Duration::from_secs(120);

#[derive(Clone, Copy)]
struct Anchor {
    icon: RECT,
    work: RECT,
    edge: &'static str,
}

#[derive(Default)]
struct Panel {
    anchor: Option<Anchor>,
    height: f64,
    /// La page est lue ; ce qu'elle attend pour s'ouvrir.
    ready: bool,
    pending: bool,
    open: bool,
    shown_at: Option<Instant>,
    hidden_at: Option<Instant>,
    refocused: bool,
    ask: Option<Confirm>,
    /// Le dernier état donné à la page : elle ne reçoit que du nouveau.
    told: Value,
}

static PANEL: Mutex<Panel> = Mutex::new(Panel {
    anchor: None,
    height: 0.0,
    ready: false,
    pending: false,
    open: false,
    shown_at: None,
    hidden_at: None,
    refocused: false,
    ask: None,
    told: Value::Null,
});

/// Texte des maquettes ou de l'app, selon la clé.
pub fn text(key: &str, params: &[(&str, &str)]) -> String {
    if menu::screen_key(key) { crate::screens::text(i18n::lang(), key, params) } else { i18n::t(key, params) }
}

fn view(app: &AppHandle) -> Value {
    let ask = PANEL.locked().ask.clone();
    panel::view(&tray_state(app, true), ask.as_ref(), &text)
}

fn send(app: &AppHandle, message: Value) {
    let _ = app.emit_to(WINDOW, "tray", message);
}

fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(WINDOW)
}

/// L'écran de l'icône, et le bord où est la barre des tâches.
fn anchor(icon: RECT) -> Anchor {
    let center = POINT { x: (icon.left + icon.right) / 2, y: (icon.top + icon.bottom) / 2 };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe {
        let _ = GetMonitorInfoW(MonitorFromPoint(center, MONITOR_DEFAULTTONEAREST), &mut info);
    }
    let sides = |r: RECT| [r.left, r.top, r.right, r.bottom];
    Anchor { icon, work: info.rcWork, edge: place::edge(sides(info.rcMonitor), sides(info.rcWork)) }
}

fn scale_at(work: RECT) -> f64 {
    let (mut x, mut y) = (96u32, 96u32);
    unsafe {
        let _ = GetDpiForMonitor(MonitorFromPoint(POINT { x: work.left, y: work.top }, MONITOR_DEFAULTTONEAREST), MDT_EFFECTIVE_DPI, &mut x, &mut y);
    }
    f64::from(x.max(96)) / 96.0
}

/// Place et taille d'un seul geste : le bord posé contre la barre ne bouge pas.
fn lay(w: &WebviewWindow) {
    let (Some(Anchor { work, edge, .. }), height) = ({
        let p = PANEL.locked();
        (p.anchor, p.height)
    }) else {
        return;
    };
    let Ok(hwnd) = w.hwnd() else { return };
    // L'échelle de l'écran où est l'icône : la fenêtre, encore ailleurs, a celle de son écran d'avant.
    let scale = scale_at(work);
    let px = |v: f64| (v * scale).round() as i32;
    let size = (px(SHADOW + WIDTH + GAP), px(SHADOW + height.max(120.0) + GAP).min(work.bottom - work.top));
    let (x, y) = place::corner(edge, [work.left, work.top, work.right, work.bottom], size);
    unsafe {
        let _ = SetWindowPos(HWND(hwnd.0), Some(HWND_TOPMOST), x, y, size.0, size.1, SWP_NOACTIVATE);
    }
    let _ = w.eval(format!("document.documentElement.dataset.edge = {edge:?}"));
}

/// L'icône dans le repère de la page, d'où naît le panneau.
fn origin(w: &WebviewWindow) -> Value {
    let (Some(a), Ok(at)) = (PANEL.locked().anchor, w.outer_position()) else { return Value::Null };
    let scale = w.scale_factor().unwrap_or(1.0);
    json!({
        "x": f64::from(a.icon.left - at.x) / scale, "y": f64::from(a.icon.top - at.y) / scale,
        "width": f64::from(a.icon.right - a.icon.left) / scale, "height": f64::from(a.icon.bottom - a.icon.top) / scale,
    })
}

/// Un clic sur l'icône : le panneau s'ouvre, ou se referme.
pub fn toggle(app: &AppHandle, icon: RECT) {
    // Ce que l'app sait de chaque ordinateur se relit : le panneau suit leurs réponses.
    super::poll_soon(app);
    let app = app.clone();
    let _ = app.clone().run_on_main_thread(move || {
        let (open, just_closed) = {
            let p = PANEL.locked();
            // Le clic qui voudrait le rouvrir vient de le fermer, en prenant le premier plan.
            (p.open || p.pending, p.hidden_at.is_some_and(|t| t.elapsed() < Duration::from_millis(300)))
        };
        if open {
            return close(&app);
        }
        if just_closed {
            return;
        }
        {
            let mut p = PANEL.locked();
            p.anchor = Some(anchor(icon));
            p.shown_at = Some(Instant::now());
            p.refocused = false;
            p.pending = true;
            p.ask = None;
            p.told = Value::Null;
        }
        let w = match window(&app) {
            Some(w) => w,
            None => match build(&app) {
                Ok(w) => w,
                Err(e) => return log::error!("panneau de l'icône : {e}"),
            },
        };
        lay(&w);
        let _ = w.show();
        let _ = w.set_focus();
        if PANEL.locked().ready {
            reveal(&app, &w);
        }
    });
}

fn build(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    PANEL.locked().ready = false;
    let w = WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::App("tray.html".into()))
        .initialization_script(format!("window.__KN_LANG = '{}';", i18n::lang().code()))
        .title(crate::shell::DISPLAY_NAME)
        .inner_size(SHADOW + WIDTH + GAP, 480.0)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .visible(false)
        .build()?;
    // Cachée, elle dort (src/pages.rs).
    crate::pages::follow(&w);
    let a = app.clone();
    w.on_window_event(move |e| match e {
        WindowEvent::Focused(false) => focus_lost(&a),
        WindowEvent::ScaleFactorChanged { .. } => {
            if let Some(w) = window(&a) {
                lay(&w);
            }
        }
        _ => {}
    });
    Ok(w)
}

/// La page est là : ses textes, l'état, puis l'ouverture.
fn reveal(app: &AppHandle, w: &WebviewWindow) {
    let state = view(app);
    {
        let mut p = PANEL.locked();
        p.pending = false;
        p.open = true;
        p.told = state.clone();
    }
    let boot = json!({ "texts": panel::words(&text), "lang": i18n::lang().code() });
    send(app, json!({ "boot": boot, "state": state, "open": { "page": "home", "from": origin(w) } }));
}

/// L'app a changé : le panneau ouvert suit.
pub fn refresh(app: &AppHandle) {
    if !PANEL.locked().open {
        return;
    }
    let state = view(app);
    let mut p = PANEL.locked();
    if p.open && p.told != state {
        p.told = state.clone();
        drop(p);
        send(app, json!({ "state": state }));
    }
}

pub fn is_open() -> bool {
    PANEL.locked().open
}

/// Se ferme avec son animation ; la page dit « hide » à la fin.
pub fn close(app: &AppHandle) {
    let open = {
        let mut p = PANEL.locked();
        p.hidden_at = Some(Instant::now());
        p.open || p.pending
    };
    if !open {
        return;
    }
    if PANEL.locked().open { send(app, json!({ "close": true })) } else { hide(app) }
}

fn hide(app: &AppHandle) {
    let at = Instant::now();
    {
        let mut p = PANEL.locked();
        p.open = false;
        p.pending = false;
        p.ask = None;
        p.hidden_at = Some(at);
    }
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(w) = window(&a) else { return };
        let _ = w.hide();
    });
    let a = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(KEPT);
        let _ = a.clone().run_on_main_thread(move || {
            // Rouvert entre-temps : ce délai n'est plus le sien.
            if PANEL.locked().hidden_at == Some(at)
                && let Some(w) = window(&a)
            {
                PANEL.locked().ready = false;
                let _ = w.destroy();
            }
        });
    });
}

/// Un clic ailleurs ferme le panneau. Sauf juste après son ouverture : ouvert depuis la zone des icônes cachées (le ^ de
/// la barre des tâches), Windows referme cette zone après le clic et lui reprend le focus aussitôt. Il le reprend alors
/// une fois ; refusé, le panneau se ferme : sans lui, un clic ailleurs ne le fermerait plus.
fn focus_lost(app: &AppHandle) {
    let ours = || window(app).and_then(|w| w.hwnd().ok()).is_some_and(|h| unsafe { GetForegroundWindow() }.0 == h.0);
    if ours() {
        return;
    }
    let again = {
        let mut p = PANEL.locked();
        if !p.open && !p.pending {
            return;
        }
        let again = !p.refocused && p.shown_at.is_some_and(|t| t.elapsed() < Duration::from_millis(600));
        p.refocused |= again;
        again
    };
    if !again {
        return close(app);
    }
    let a = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        let _ = a.clone().run_on_main_thread(move || {
            let Some(w) = window(&a) else { return };
            if let Ok(h) = w.hwnd() {
                unsafe {
                    let _ = SetForegroundWindow(HWND(h.0));
                }
                if unsafe { GetForegroundWindow() }.0 != h.0 {
                    close(&a);
                }
            }
        });
    });
}

/// « {appareil} est connecté. Sa session sera coupée. » : la question, sur sa page.
pub fn ask(app: &AppHandle, confirm: Confirm) {
    PANEL.locked().ask = Some(confirm);
    refresh(app);
    send(app, json!({ "show": "q.confirm" }));
}

/// Ce que la page envoie : sa taille, sa fin, ou la commande d'un bouton.
#[tauri::command(async)]
pub fn tray_page(app: AppHandle, message: Value) {
    match message["cmd"].as_str() {
        Some("ready") => {
            PANEL.locked().ready = true;
            let a = app.clone();
            let _ = app.run_on_main_thread(move || {
                if PANEL.locked().pending
                    && let Some(w) = window(&a)
                {
                    reveal(&a, &w);
                }
            });
        }
        Some("size") => {
            PANEL.locked().height = message["height"].as_f64().unwrap_or(0.0);
            let a = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(w) = window(&a) {
                    lay(&w);
                }
            });
        }
        Some("hide") => hide(&app),
        _ => {
            let Some(cmd) = panel::parse(&message) else { return };
            log::info!("panneau de l'icône : {}", message["cmd"]);
            // La réponse à la question : la même commande, cette fois sans demander.
            let sure = PANEL.locked().ask.take().is_some_and(|c| c.cmd == cmd);
            if panel::closes(&cmd) {
                close(&app);
            }
            match cmd {
                Cmd::Restart(id) => super::station_from_panel(&app, &id, crate::follow::Kind::Restart, sure),
                Cmd::Update(id) => super::station_from_panel(&app, &id, crate::follow::Kind::Update, sure),
                cmd => tray_command(&app, cmd),
            }
            let a = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(120));
                refresh(&a);
            });
        }
    }
}
