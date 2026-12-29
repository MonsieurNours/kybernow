//! La fenêtre du premier lancement sous Linux (`kybernow::linux`), avec le
//! cadre du bureau. `KYBERNOW_ESSAI=1` : sans démarrer les services.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};

use kybernow::account::{AccountCommand, AccountEvent, Coordinator};
use kybernow::first::{First, FirstCommand, FirstEvent};
use kybernow::i18n::{self, t};
use kybernow::linux;
use serde_json::Value;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::unix::WindowExtUnix;
use tao::window::WindowBuilder;
use wry::http::Request;
use wry::{WebViewBuilder, WebViewBuilderExtUnix};

enum UserEvent {
    Js(String),
    Close,
}

/// WebKitGTK rend parfois du vide quand une toile ordinaire copie une toile
/// WebGL (vu dans la VM Ubuntu 24.04, le 29/12/2026) : le bloc du moteur commun
/// serait invisible. La page l'essaie d'abord ; si la copie échoue, elle dit
/// qu'elle n'a pas WebGL 2, et le moteur prend ses images fixes.
const BLOCK: &str = "(() => { const get = HTMLCanvasElement.prototype.getContext, canvas = () => Object.assign(document.createElement('canvas'), { width: 4, height: 4 }); let ok = false; try { const a = canvas(), g = get.call(a, 'webgl2', { alpha: false }); if (g) { g.clearColor(1, 0, 0, 1); g.clear(g.COLOR_BUFFER_BIT); const c = get.call(canvas(), '2d'); c.drawImage(a, 0, 0); ok = c.getImageData(1, 1, 1, 1).data[0] > 200; g.getExtension('WEBGL_lose_context')?.loseContext() } } catch {} if (!ok) HTMLCanvasElement.prototype.getContext = function (kind, ...rest) { return kind === 'webgl2' ? null : get.call(this, kind, ...rest) } })();";

const TRACE: &str = "for (const k of ['warn', 'error']) { const f = console[k]; console[k] = (...a) => { window.ipc.postMessage(JSON.stringify({ cmd: 'trace', text: a.map((x) => x?.stack ?? String(x)).join(' ') })); f(...a) } } addEventListener('error', (e) => console.error('page', e.message)); addEventListener('unhandledrejection', (e) => console.error('promesse', e.reason));";

pub fn main() -> wry::Result<()> {
    // Le nom que le bureau rapproche de `StartupWMClass` : l'icône de la Station dans le dock.
    gtk::glib::set_prgname(Some("kybernow-tray"));
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    // La barre de titre est celle du bureau : la page ne garde pas la place de la sienne.
    let (width, height) = (super::WIDTH, super::HEIGHT - 40.0);
    let fit = event_loop.primary_monitor().or_else(|| event_loop.available_monitors().next()).map_or(1.0, |m| {
        let size = m.size().to_logical::<f64>(m.scale_factor());
        // Le dock et les barres du bureau, en plus de la marge commune.
        super::fitted(size.width - 76.0, size.height - 28.0)
    });
    let window = WindowBuilder::new()
        .with_title(kybernow::DISPLAY_NAME)
        .with_inner_size(LogicalSize::new(width * fit, height * fit))
        .with_resizable(false)
        .build(&event_loop)
        .expect("création de la fenêtre");

    let (tx, rx) = mpsc::channel::<String>();
    let to_page = {
        let proxy = Mutex::new(proxy.clone());
        Arc::new(move |json: String| {
            let _ = proxy.lock().unwrap_or_else(std::sync::PoisonError::into_inner).send_event(UserEvent::Js(json));
        })
    };
    let webview = WebViewBuilder::new()
        .with_custom_protocol("kn".into(), |_id, request| super::serve(request))
        .with_initialization_script(format!("window.__knLang = {:?}; window.__knPlatform = 'linux'; window.__knMode = 'first';", i18n::lang().code()))
        .with_initialization_script(BLOCK)
        // En essai, les messages de la page se lisent dans le terminal.
        .with_initialization_script(if std::env::var_os("KYBERNOW_ESSAI").is_some() { TRACE } else { "" })
        .with_ipc_handler(move |request: Request<String>| {
            let _ = tx.send(request.body().clone());
        })
        .with_devtools(cfg!(debug_assertions))
        .with_url("kn://localhost/")
        .build_gtk(window.default_vbox().expect("boîte GTK de la fenêtre"))?;
    if fit < 1.0 {
        let _ = webview.zoom(fit);
    }
    let waiting = backend(rx, to_page, proxy);
    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Js(json)) => {
                let _ = webview.evaluate_script(&format!("window.__knReceive && window.__knReceive({json})"));
            }
            // Pas avant qu'Admin ait pris le mot de passe choisi (deux minutes au plus).
            Event::UserEvent(UserEvent::Close) | Event::WindowEvent { event: WindowEvent::CloseRequested, .. } if !waiting.load(Ordering::SeqCst) => *control_flow = ControlFlow::Exit,
            _ => {}
        }
    });
}

fn backend(rx: mpsc::Receiver<String>, to_page: Arc<impl Fn(String) + Send + Sync + 'static>, proxy: tao::event_loop::EventLoopProxy<UserEvent>) -> Arc<AtomicBool> {
    let dir = linux::station_dir();
    let accounts = {
        let (to_page, dir) = (to_page.clone(), dir.clone());
        Coordinator::new(Arc::new(move |event: AccountEvent| {
            if matches!(event, AccountEvent::AccountAttached { .. }) {
                linux::chosen(&dir, false);
            }
            if let Ok(json) = serde_json::to_string(&event) {
                to_page(json);
            }
        }))
    };
    let first = {
        let to_page = to_page.clone();
        First::new(
            Arc::new(move |event: FirstEvent| {
                if event == FirstEvent::PasswordSet {
                    linux::chosen(&dir, true);
                }
                if let Ok(json) = serde_json::to_string(&event) {
                    to_page(json);
                }
            }),
            accounts.clone(),
        )
    };
    let waiting = first.waiting();
    std::thread::spawn(move || {
        if std::env::var_os("KYBERNOW_ESSAI").is_none() && !linux::start_services() {
            eprintln!("{}", t("linux.servicesSilent", &[]));
        }
        // Les demandes réessaient d'elles-mêmes tant qu'Admin démarre.
        accounts.admin_ready();
        for message in rx {
            if let Ok(command) = serde_json::from_str::<AccountCommand>(&message) {
                accounts.handle(command);
            } else if let Ok(command) = serde_json::from_str::<FirstCommand>(&message) {
                first.handle(command);
            } else if let Ok(v) = serde_json::from_str::<Value>(&message) {
                match v["cmd"].as_str() {
                    Some("openUrl") => super::open_in_browser(v["url"].as_str().unwrap_or_default()),
                    Some("trace") => eprintln!("page : {}", v["text"].as_str().unwrap_or_default()),
                    Some("close") => {
                        let _ = proxy.send_event(UserEvent::Close);
                    }
                    _ => {}
                }
            }
        }
    });
    waiting
}
