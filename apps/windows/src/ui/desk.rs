//! Les commandes en session côté app (docs/link-ui.md, « La session ») : la page de la barre, posée sur toute
//! l'image, et ce que ses panneaux lisent ou changent.
//!
//! La page est transparente. Sa fenêtre couvre l'image dès que la barre, un avis ou une question se montre, mais
//! Windows ne lui donne que ce qu'elle dessine (`SetWindowRgn`) : à côté, la souris va à l'ordinateur. Plus rien
//! à montrer : la fenêtre se cache et la page dort (`pages.rs`), rien ne se compose au-dessus de l'image.
//! Le flou du verre et les témoins sont tracés dans l'image elle-même (`overlay.rs`).

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{CombineRgn, CreateRectRgn, DeleteObject, HGDIOBJ, RGN_OR, SetWindowRgn};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{GWL_STYLE, GetWindowLongPtrW, STYLESTRUCT, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, WINDOW_STYLE, WM_DPICHANGED, WM_NCACTIVATE, WM_NCPAINT, WM_STYLECHANGING, WS_CAPTION, WS_SYSMENU, WS_THICKFRAME};

use super::{BarLabel, BarShown, GuestBar, UiState, bar_computer_list, bar_hdr, battery_choice, computer_os, displays_info, emit_computers, lend, pen, playstation, recording, relais, save_settings, session_plan, share};
use crate::floating::{Bitmap, Face};
use crate::host::Summary;
use crate::i18n::{self, t};
use crate::overlay::{Corner, Glass, Layer};
use crate::pc;
use crate::store::Settings;
use crate::sync::Locked;
use crate::window::{self, BarHold, Command};
use kybernow_core::console::Mode;
use kybernow_core::input::PadKey;

/// Où la page de la barre est posée : la fenêtre de la session (pixels de l'écran) et l'échelle.
#[derive(Clone, Copy, PartialEq)]
struct Place {
    hwnd: isize,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    scale: f64,
}

static PLACE: std::sync::Mutex<Option<Place>> = std::sync::Mutex::new(None);

fn place_of(hwnd: isize) -> Option<Place> {
    let (left, top, right, bottom) = window::client_rect(hwnd)?;
    let scale = window::scale_of(hwnd);
    (right > left && bottom > top).then_some(Place { hwnd, left, top, right, bottom, scale })
}

/// La page couvre la zone cliente de la session.
fn put(bar: &tauri::WebviewWindow, p: Place) {
    let _ = bar.set_size(tauri::PhysicalSize::new((p.right - p.left) as u32, (p.bottom - p.top) as u32));
    let _ = bar.set_position(tauri::PhysicalPosition::new(p.left, p.top));
}

/// Pose la page sur la fenêtre `hwnd`, sans rien prendre de la souris tant qu'elle n'a rien dessiné. Faux si la
/// session est réduite ou finie.
pub(super) fn lay(bar: &tauri::WebviewWindow, hwnd: isize) -> bool {
    let Some(p) = place_of(hwnd) else { return false };
    if !bar.is_visible().unwrap_or(false) {
        cut_out(bar, false, &[], p.scale);
    }
    *PLACE.locked() = Some(p);
    put(bar, p);
    true
}

/// La page se cache. Sa surface, grande comme l'écran, est rendue : toute petite tant qu'elle ne sert pas.
///
/// Montrée sans prendre le clavier (`share::show_without_focus`), Tauri la croit encore cachée et son `hide` ne fait
/// rien : elle restait là, vide, et les avis suivants la croyaient occupée. Windows la cache donc lui-même, aussi.
pub(super) fn away(bar: &tauri::WebviewWindow) {
    let _ = bar.hide();
    share::hide(bar);
    let _ = bar.set_size(tauri::PhysicalSize::new(320, 64));
}

fn view_width() -> Option<f64> {
    PLACE.locked().map(|p| f64::from(p.right - p.left) / p.scale)
}

/// La fenêtre d'une session a bougé ou changé de taille : la page la suit.
pub(super) fn follow(app: &AppHandle, hwnd: isize) {
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(bar) = app2.get_webview_window("bar").filter(|b| b.is_visible().unwrap_or(false)) else { return };
        let before = *PLACE.locked();
        if before.is_none_or(|p| p.hwnd != hwnd) {
            return;
        }
        match place_of(hwnd) {
            Some(p) if Some(p) != before => {
                *PLACE.locked() = Some(p);
                put(&bar, p);
            }
            Some(_) => {}
            // Réduite : plus rien à commander.
            None => super::bar_hide(app2.clone(), None, Some(false)),
        }
    });
}

/// Une place dans la page, en points.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Spot {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// Une surface de verre au repos, en points.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Pane {
    #[serde(flatten)]
    at: Spot,
    cut: f64,
    radii: [f64; 4],
}

#[derive(Debug, Deserialize)]
pub struct Shape {
    /// Un panneau ou une question : la page prend toute l'image, un clic à côté lui revient.
    full: bool,
    parts: Vec<Spot>,
    glass: Vec<Pane>,
    /// La largeur de la barre : le pointeur l'ouvre dans une zone du bord haut de cette largeur.
    bar: Option<f64>,
}

/// Ce que la page occupe : Windows ne lui donne que cela.
fn cut_out(bar: &tauri::WebviewWindow, full: bool, parts: &[Spot], scale: f64) {
    let Ok(hwnd) = bar.hwnd() else { return };
    let hwnd = HWND(hwnd.0 as *mut _);
    unsafe {
        if full {
            SetWindowRgn(hwnd, None, true);
            return;
        }
        let all = CreateRectRgn(0, 0, 0, 0);
        for p in parts {
            // Un pixel de plus : le bord adouci d'une surface reste entier.
            let edge = |v: f64, up: bool| if up { (v * scale).ceil() as i32 + 1 } else { (v * scale).floor() as i32 - 1 };
            let one = CreateRectRgn(edge(p.x, false), edge(p.y, false), edge(p.x + p.width, true), edge(p.y + p.height, true));
            CombineRgn(Some(all), Some(all), Some(one), RGN_OR);
            let _ = DeleteObject(HGDIOBJ(one.0));
        }
        // La fenêtre garde la région, à elle de la détruire.
        SetWindowRgn(hwnd, Some(all), true);
    }
}

/// La fenêtre de la barre perd sa légende : sous une région, Windows la peindrait lui-même en haut de l'image,
/// à l'ancienne. La bibliothèque de fenêtres la remet à chaque fois qu'elle montre ou cache : on la retire au passage.
pub fn bare(bar: &tauri::WebviewWindow) {
    let Ok(hwnd) = bar.hwnd() else { return };
    let hwnd = HWND(hwnd.0 as *mut _);
    unsafe {
        let _ = SetWindowSubclass(hwnd, Some(without_caption), 2, 0);
        SetWindowLongPtrW(hwnd, GWL_STYLE, GetWindowLongPtrW(hwnd, GWL_STYLE) & !(FRAME.0 as isize));
    }
}

/// Messages du thème de Windows, sans nom dans les en-têtes : « peins la légende », « peins le cadre ».
const WM_NCUAHDRAWCAPTION: u32 = 0x00AE;
const WM_NCUAHDRAWFRAME: u32 = 0x00AF;

const FRAME: WINDOW_STYLE = WINDOW_STYLE(WS_CAPTION.0 | WS_THICKFRAME.0 | WS_SYSMENU.0);

unsafe extern "system" fn without_caption(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, _data: usize) -> LRESULT {
    unsafe {
        if msg == WM_STYLECHANGING && wparam.0 as i32 == GWL_STYLE.0 {
            (*(lparam.0 as *mut STYLESTRUCT)).styleNew &= !FRAME.0;
        }
        match msg {
            // Le thème garde la légende d'avant en mémoire et la repeint quand la fenêtre devient active.
            WM_NCPAINT | WM_NCUAHDRAWCAPTION | WM_NCUAHDRAWFRAME => return LRESULT(0),
            WM_NCACTIVATE => return LRESULT(1),
            // Un écran d'une autre échelle : la bibliothèque de fenêtres garde la taille en points, la page garde
            // celle de l'image.
            WM_DPICHANGED => {
                let done = DefSubclassProc(hwnd, msg, wparam, lparam);
                if let Some(p) = *PLACE.locked() {
                    let _ = SetWindowPos(hwnd, None, p.left, p.top, p.right - p.left, p.bottom - p.top, SWP_NOZORDER | SWP_NOACTIVATE);
                }
                return done;
            }
            _ => {}
        }
        DefSubclassProc(hwnd, msg, wparam, lparam)
    }
}

/// La page s'est dessinée une fois : cachée, elle dort désormais, et rien ne se dessine pendant la session. Pas avant,
/// sinon ses horloges ne partent pas et le premier avis ne se montre jamais.
#[tauri::command]
pub fn bar_ready(app: AppHandle) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        if let Some(bar) = app.get_webview_window("bar") {
            crate::pages::follow(&bar);
        }
    });
}

#[tauri::command]
pub fn bar_shape(app: AppHandle, shape: Shape) {
    let Some(p) = *PLACE.locked() else { return };
    let Some(bar) = app.get_webview_window("bar") else { return };
    cut_out(&bar, shape.full, &shape.parts, p.scale);
    if let Some(w) = shape.bar {
        window::set_bar_width(w);
    }
    let k = p.scale as f32;
    let glass = shape
        .glass
        .iter()
        .map(|g| Glass {
            x: (g.at.x as f32 * k).round(),
            y: (g.at.y as f32 * k).round(),
            width: (g.at.width as f32 * k).round(),
            height: (g.at.height as f32 * k).round(),
            cut: g.cut as f32 * k,
            radii: g.radii.map(|r| r as f32 * k),
        })
        .collect();
    // `blur(26px)` des maquettes.
    window::set_glass(p.hwnd, glass, 26.0 * k);
}

/// Une image de la page posée dans celle de l'ordinateur : ses pixels (RVBA, en base 64) et ses marges au coin.
#[derive(Deserialize)]
pub struct Sign {
    width: u32,
    height: u32,
    margin: [f64; 2],
    pixels: String,
}

impl Sign {
    fn layer(self, corner: Corner, scale: f64) -> Option<std::sync::Arc<Layer>> {
        use base64::Engine;
        let pixels = base64::engine::general_purpose::STANDARD.decode(self.pixels).ok()?;
        let [x, y] = self.margin.map(|m| (m * scale).round() as i32);
        Layer::new(corner, (x, y), self.width, self.height, pixels).map(std::sync::Arc::new)
    }
}

/// Les témoins et les chiffres épinglés de la session `id`, tels que la page les a dessinés ; absents : rien.
#[tauri::command(async)]
pub fn bar_signs(app: AppHandle, id: String, signs: Option<Sign>, pinned: Option<Sign>) {
    let Some(hwnd) = main_window(&app, &id) else { return };
    let scale = window::scale_of(hwnd);
    window::set_layers(hwnd, signs.and_then(|s| s.layer(Corner::TopLeft, scale)), pinned.and_then(|s| s.layer(Corner::BottomRight, scale)));
}

/// Une image telle que la page la donne.
#[derive(Deserialize)]
pub struct Picture {
    width: u32,
    height: u32,
    pixels: String,
}

impl Picture {
    fn bitmap(self) -> Option<Bitmap> {
        use base64::Engine;
        Bitmap::new(self.width, self.height, base64::engine::general_purpose::STANDARD.decode(self.pixels).ok()?)
    }
}

/// Le « Bouton flottant » de la session `id` : ses six plaques, son symbole et ses signes, à l'échelle de son écran.
#[tauri::command(async)]
pub fn bar_button(app: AppHandle, id: String, plates: Vec<Picture>, mark: Picture, signs: Option<Picture>) {
    let Some(hwnd) = main_window(&app, &id) else { return };
    let face = Face {
        scale: window::scale_of(hwnd) as f32,
        plates: plates.into_iter().filter_map(Picture::bitmap).collect(),
        mark: mark.bitmap().unwrap_or_default(),
        signs: signs.and_then(Picture::bitmap).unwrap_or_default(),
    };
    if face.plates.len() == 6 {
        app.state::<UiState>().with_session(&id, |r| r.host.window_app().map(|a| a.set_face(face)));
    }
}

/// La fenêtre de l'écran principal d'une session ou d'une partie, et l'échelle de son écran.
fn main_window(app: &AppHandle, id: &str) -> Option<isize> {
    let state = app.state::<UiState>();
    match state.with_session(id, |r| r.host.primary_window()) {
        Some(hwnd) => Some(hwnd),
        None => playstation::window_of(app, id),
    }
    .filter(|h| *h != 0)
}

/// Où la page dessine : l'échelle de l'écran de la session (0 : pas encore de fenêtre), et si son menu est le
/// « Bouton flottant ».
#[derive(Serialize)]
pub struct Canvas {
    scale: f64,
    button: bool,
}

#[tauri::command(async)]
pub fn bar_scale(app: AppHandle, id: String) -> Canvas {
    match main_window(&app, &id) {
        Some(hwnd) => Canvas { scale: window::scale_of(hwnd), button: window::has_button(hwnd) },
        None => Canvas { scale: 0.0, button: false },
    }
}

/// Première image, menu de session changé, autre échelle : la page redessine les témoins et le bouton de `id`.
pub(super) fn again(app: &AppHandle, id: &str) {
    let _ = app.emit_to("bar", "bar-again", id);
}

/// La barre se referme (son geste finit derrière) : le clavier revient tout de suite à la session.
#[tauri::command(async)]
pub fn bar_closed(app: AppHandle, id: String, focus: bool) {
    let state = app.state::<UiState>();
    if crate::consoles::host_of(&id).is_some() {
        playstation::bar_hidden(&app, &id, focus);
        return;
    }
    let session = state.with_session(&id, |r| {
        // Ouverte au pointeur, elle ne l'avait pas pris ; et une autre app a pu passer devant.
        if focus {
            r.host.command(Command::Focus);
        }
        r.host.id()
    });
    window::set_bar_shown(session, BarHold::default());
}

// ── Ouvrir ──────────────────────────────────────────────────────────────────

/// Ce que la page montre en s'ouvrant.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Open<'a> {
    /// La barre, au pointeur : le clavier reste à l'ordinateur jusqu'à ce qu'on clique dedans.
    Pointer,
    /// La barre, par la combinaison de la manette, qui la pilote.
    Pad,
    /// Un panneau : `stats`, `shortcuts`, `share`, `lend`, `computer`.
    Panel(&'static str),
    /// La liaison est coupée : la question au centre, sans la barre.
    Cut,
    /// « Vous êtes toujours là ? » au centre. Le clavier et les manettes restent à l'ordinateur : tout geste répond.
    Idle,
    /// Ce PC est un écran en plus : « Arrêter » et de qui, un moment. La souris et le clavier restent à l'ordinateur.
    Display,
    /// Un avis bref, seul : il ne prend pas le clavier. `kind` : ce qu'il propose (`share`, `pyrowave_wifi`…).
    Notice { text: &'a str, kind: &'static str, icon: Option<&'static str> },
}

/// La page se montre pour la session `id`, sur la fenêtre `hwnd`. Une seule page : elle sert une session à la fois.
pub(super) fn open(app: &AppHandle, id: &str, hwnd: isize, what: Open) {
    let state = app.state::<UiState>();
    let Some((title, label, multi, keep_sound, session, guest, share, route, borrow, lend_view, near)) = state.with_session(id, |r| {
        (
            r.name.clone(),
            r.bar.locked().clone(),
            r.host.stream_count() > 1,
            r.host.keep_sound(),
            r.host.id(),
            r.guest.clone(),
            r.share.locked().clone(),
            r.route.locked().clone(),
            r.borrow.clone(),
            r.lend.locked().clone(),
            r.near.as_ref().map(|d| d.bar()),
        )
    }) else {
        log::warn!("barre : session {id} introuvable, rien montré");
        return;
    };
    let Some(bar) = app.get_webview_window("bar") else { return };
    if !lay(&bar, hwnd) {
        log::info!("barre : la fenêtre de {id} est réduite, rien montré");
        return;
    }
    let guest = guest.map(|g| GuestBar { role: g.role.locked().as_str(), host: g.host.clone(), quality: g.quality.locked().as_str(), image: g.image.locked().clone(), watch: g.watch.clone() });
    let host = guest.is_none() && borrow.is_none() && near.is_none();
    let mouse = match host {
        true => state.with_store(|s| s.get(id).map(|c| c.settings.mouse.clone())),
        false => None,
    }
    .unwrap_or_else(|| "auto".to_string());
    let before = state.bar_session.locked().replace(id.to_string());
    if let Some(prev) = before.filter(|p| p != id && crate::consoles::host_of(p).is_some()) {
        playstation::bar_hidden(app, &prev, false);
    }
    let open = !matches!(what, Open::Notice { .. } | Open::Idle | Open::Display);
    let keys = open && what != Open::Pointer;
    // Avant qu'elle prenne le clavier : ouverte par Ctrl+Alt+Maj, le mode immersif croirait à un Alt+Tab pris par Windows.
    window::set_bar_shown(Some(session), BarHold { open, keys, pads: matches!(what, Open::Pad | Open::Cut) });
    show(&bar, !keys);
    let (notice, notice_kind, notice_icon) = match what {
        Open::Notice { text, kind, icon } => (Some(text.to_string()), Some(kind), icon),
        _ => (None, None, None),
    };
    // Compté à part : le verrou ne tient pas pendant le reste.
    let sessions = state.sessions.locked().len();
    let shown = BarShown {
        id: id.to_string(),
        label,
        title,
        mouse,
        multi,
        keep_sound,
        sessions,
        share: host.then(|| share::view(app, id, share.as_ref())),
        lend: host.then(|| lend::panel(app, id, lend_view.as_ref())),
        guest,
        borrow: borrow.map(|b| b.bar()),
        recording: recording::bar_view(app, id),
        notice,
        notice_kind,
        notice_icon,
        route: route.map(|r| relais::RouteView::new(&r, i18n::lang())),
        hdr: bar_hdr(&state, id),
        mic: state.with_session(id, |r| r.events.bar_mic()).flatten(),
        pen: pen::bar_view(app, id),
        wired: state.with_session(id, |r| r.sent.locked().settings.wired),
        console: None,
        near,
        handle: window::button_spot(hwnd),
        panel: match what {
            Open::Panel(p) => Some(p),
            Open::Cut => Some("cut"),
            Open::Idle => Some("idle"),
            // La même barre, ouverte sans la souris : son premier bouton prend le focus.
            Open::Pad => Some("bar"),
            _ => None,
        },
        view: view_width(),
    };
    let _ = app.emit_to("bar", "bar-shown", shown);
    let _ = app.emit_to("bar", "bar-computers", bar_computer_list(app));
}

/// Un avis que la page demande d'elle-même (« Le réseau ralentit », le relais, « C'est reparti ») : elle se montre pour
/// lui. Pas pendant qu'elle sert une autre session, ni derrière une autre app.
pub(super) fn tell(app: &AppHandle, id: &str, kind: &'static str, text: String) {
    let (a, id) = (app.clone(), id.to_string());
    let _ = app.run_on_main_thread(move || {
        let state = a.state::<UiState>();
        let there = a.get_webview_window("bar").and_then(|b| b.is_visible().ok()).unwrap_or(false);
        if there {
            if is_open(&a, &id) {
                let _ = a.emit_to("bar", "share-request", Told { id: &id, text: &text, panel: kind });
            }
            return;
        }
        let Some((front, hwnd)) = state.with_session(&id, |r| (r.host.window_app().is_some_and(|w| w.is_front()), r.host.bar_window())) else { return };
        if front {
            open(&a, &id, hwnd, Open::Notice { text: &text, kind, icon: None });
        }
    });
}

/// `share-request` : un avis pour la page déjà là.
#[derive(Serialize, Clone)]
pub(super) struct Told<'a> {
    pub id: &'a str,
    pub text: &'a str,
    pub panel: &'a str,
}

#[tauri::command(async)]
pub fn bar_tell(app: AppHandle, id: String, kind: String, text: String) {
    let kind = match kind.as_str() {
        "relay" => "relay",
        "back" => "back",
        "direct" => "direct",
        _ => return,
    };
    tell(&app, &id, kind, text);
}

/// « Adapter l'écran », ou la réponse à la question (docs/ecran-fenetre.md).
#[tauri::command(async)]
pub fn follow_answer(app: AppHandle, id: String, yes: bool) {
    app.state::<UiState>().with_session(&id, |r| {
        r.events.follow.locked().take();
        r.host.follow_answer(yes)
    });
}

/// Pour les réglages de l'ordinateur : ce que les jeux voient des manettes, s'il est en session.
#[tauri::command(async)]
pub fn pad_choice(app: AppHandle, id: String) -> Option<serde_json::Value> {
    app.state::<UiState>().with_session(&id, |r| r.host.pad_choice()).flatten()
}

/// `bar-idle` : l'avis de la session `id` à montrer ou à recaler (`IdleNotice::ui_json`), ou à enlever.
#[derive(Serialize, Clone)]
pub(super) struct Idle<'a> {
    pub id: &'a str,
    pub notice: Option<serde_json::Value>,
}

/// L'avis de la session `id`, posé sur celle qu'on regarde (`on`).
pub(super) fn ask_idle(app: &AppHandle, id: &str, on: &str, notice: serde_json::Value) {
    if !is_open(app, on) {
        let Some(hwnd) = app.state::<UiState>().with_session(on, |r| r.host.bar_window()) else { return };
        open(app, on, hwnd, Open::Idle);
    }
    let _ = app.emit_to("bar", "bar-idle", Idle { id, notice: Some(notice) });
}

/// La page l'a vraiment dessiné : la personne est prévenue, le décompte de la Station avance.
#[tauri::command(async)]
pub fn idle_shown(app: AppHandle, id: String, notice: u64) {
    app.state::<UiState>().with_session(&id, |r| r.host.idle_warned(notice));
}

/// « Rester », ou un geste dans la page, que la session ne voit pas.
#[tauri::command(async)]
pub fn session_stay(app: AppHandle, id: String) {
    app.state::<UiState>().with_session(&id, |r| r.host.stay());
}

/// Une touche de la manette qui pilote la page.
pub(super) fn navigate(app: &AppHandle, id: &str, key: PadKey) {
    let _ = app.emit_to("bar", "ps-bar-nav", playstation::NavEvent { id, key: playstation::pad_key_name(key) });
}

/// Devant « Reprendre la main », la session est finie : ses entrées aussi. La manette conduit la question toute seule,
/// lue directement tant qu'elle attend.
fn follow_pads(app: &AppHandle, id: &str) {
    use kybernow_core::input::PadButton;
    let pads = kybernow_core::gamepads::global();
    if pads.pads().is_empty() || !kybernow_core::gamepads::start_sdl() {
        return;
    }
    const KEYS: [(PadButton, PadKey); 6] = [
        (PadButton::DpadLeft, PadKey::Left),
        (PadButton::DpadRight, PadKey::Right),
        (PadButton::DpadUp, PadKey::Up),
        (PadButton::DpadDown, PadKey::Down),
        (PadButton::A, PadKey::Accept),
        (PadButton::B, PadKey::Back),
    ];
    let (app, id) = (app.clone(), id.to_string());
    let _ = std::thread::Builder::new().name("kybernow-question".into()).spawn(move || {
        let held = || pads.pads().iter().flat_map(|p| pads.pressed(p.id)).collect::<std::collections::HashSet<_>>();
        // Ce qui était tenu en jeu ne répond pas à la question.
        let mut before = held();
        while app.state::<UiState>().held.locked().is_some() {
            std::thread::sleep(std::time::Duration::from_millis(16));
            let now = held();
            for (_, key) in KEYS.iter().filter(|(b, _)| now.contains(b) && !before.contains(b)) {
                navigate(&app, &id, *key);
            }
            before = now;
        }
    });
}

pub(super) fn show(bar: &tauri::WebviewWindow, quiet: bool) {
    let _ = bar.set_always_on_top(true);
    if quiet {
        share::show_without_focus(bar);
    } else {
        let _ = bar.show();
        let _ = bar.set_focus();
    }
    // Reposée après s'être montrée : une place donnée à une fenêtre cachée peut se perdre à l'affichage.
    if let Some(p) = *PLACE.locked() {
        put(bar, p);
    }
}

/// La barre d'une partie sur une console : la même page, avec ce qui a du sens pour elle.
pub(super) fn console_shown(id: &str, name: &str, panel: Option<&'static str>, sessions: usize, route: Option<relais::RouteView>, console: playstation::BarView) -> BarShown {
    BarShown { sessions, route, console: Some(console), ..plain(id, name, panel) }
}

/// Un nom et ce qui s'ouvre, rien d'autre.
fn plain(id: &str, name: &str, panel: Option<&'static str>) -> BarShown {
    BarShown {
        id: id.to_string(),
        label: BarLabel { label: name.to_string(), profile: String::new(), custom: false },
        title: name.to_string(),
        mouse: "auto".to_string(),
        multi: false,
        keep_sound: false,
        sessions: 1,
        guest: None,
        share: None,
        lend: None,
        borrow: None,
        recording: None,
        notice: None,
        notice_kind: None,
        notice_icon: None,
        route: None,
        hdr: None,
        mic: None,
        pen: None,
        wired: None,
        console: None,
        near: None,
        handle: None,
        panel,
        view: view_width(),
    }
}

// ── Finie d'ailleurs ────────────────────────────────────────────────────────

#[derive(Serialize, Clone)]
struct Ended<'a> {
    id: &'a str,
    summary: &'a Summary,
    /// « Reprendre la main » : l'accueil enchaîne sur la connexion.
    resume: bool,
}

/// La session `id` s'est finie sans que ce PC le demande : sa dernière image reste, la page demande quoi faire.
/// Faux si sa fenêtre ne se voit pas : l'accueil dit la fin.
pub(super) fn ask_elsewhere(app: &AppHandle, id: &str, name: &str, summary: &Summary) -> bool {
    let state = app.state::<UiState>();
    let Some(window_app) = state.leaving.locked().clone() else { return false };
    let Some(hwnd) = Some(window_app.primary_hwnd() as isize).filter(|h| place_of(*h).is_some()) else { return false };
    window_app.hold(true);
    *state.held.locked() = Some((id.to_string(), summary.clone()));
    follow_pads(app, id);
    let (app2, id, name) = (app.clone(), id.to_string(), name.to_string());
    let _ = app.run_on_main_thread(move || {
        let shown = app2.get_webview_window("bar").filter(|bar| lay(bar, hwnd)).map(|bar| {
            show(&bar, false);
            app2.emit_to("bar", "bar-shown", plain(&id, &name, Some("elsewhere")))
        });
        if !matches!(shown, Some(Ok(()))) {
            answer_elsewhere(&app2, false);
        }
    });
    true
}

/// La réponse, ou ce qui en tient lieu (fenêtre fermée, autre demande) : l'accueil prend la suite. Une seule fois.
pub(super) fn answer_elsewhere(app: &AppHandle, resume: bool) {
    let state = app.state::<UiState>();
    let Some((id, summary)) = state.held.locked().take() else { return };
    if let Some(home) = app.get_webview_window("main")
        && let Ok(hwnd) = home.hwnd()
    {
        crate::system::show_behind(hwnd.0 as isize);
    }
    if let Some(a) = state.leaving.locked().as_ref() {
        a.hold(false);
    }
    let _ = app.emit("session-ended", Ended { id: &id, summary: &summary, resume });
    super::bar_hide(app.clone(), None, Some(false));
}

#[tauri::command]
pub fn session_elsewhere(app: AppHandle, resume: bool) {
    answer_elsewhere(&app, resume);
}

pub(super) fn is_open(app: &AppHandle, id: &str) -> bool {
    app.get_webview_window("bar").and_then(|b| b.is_visible().ok()).unwrap_or(false) && app.state::<UiState>().bar_session.locked().as_deref() == Some(id)
}

/// À l'arrivée de la première image (« Avis à chaque session ») : les trois premières sessions d'un ordinateur sur
/// ce PC, où est le menu ; ensuite, le rappel des raccourcis. Jamais les deux.
pub(super) fn arrival(app: &AppHandle, id: &str, own: bool) {
    let state = app.state::<UiState>();
    let Some(text) = super::shortcuts::session_reminder(&state) else { return };
    // Une manette branchée, ou la souris des jeux : le pointeur n'ouvre rien, le rappel dit comment faire.
    let pads = !kybernow_core::gamepads::pads().is_empty();
    let captured = state.with_store(|s| s.get(id).is_some_and(|c| c.settings.mouse == "jeu"));
    let told = own
        && !pads
        && !captured
        && state
            .with_store(|s| {
                let c = s.get_mut(id).filter(|c| c.arrivals < 3)?;
                c.arrivals += 1;
                s.save();
                Some(())
            })
            .is_some();
    let (a, id) = (app.clone(), id.to_string());
    let _ = app.run_on_main_thread(move || {
        let state = a.state::<UiState>();
        let Some(hwnd) = state.with_session(&id, |r| r.host.bar_window()) else { return };
        if is_open(&a, &id) || !crate::shell::app_in_front() {
            return;
        }
        let kind = match (told, pads) {
            (true, false) => "arrival",
            (false, false) => "reminder",
            _ => "reminder_pad",
        };
        open(&a, &id, hwnd, Open::Notice { text: &text, kind, icon: None });
    });
}

// ── Ce que les panneaux lisent ──────────────────────────────────────────────

#[derive(Serialize)]
pub struct BarInfo {
    settings: Settings,
    screen: Mode,
    pc: Option<pc::ThisPc>,
    av1: bool,
    pyrowave: bool,
    mac: bool,
    plan: super::DisplaysInfo,
    started: Started,
    displays: Vec<DisplayView>,
    shown: Option<u32>,
    monitors: usize,
    pads: Vec<PadLine>,
    /// Ce que les jeux voient de chaque manette (`PadChoice::ui_json`).
    pad_choice: Option<serde_json::Value>,
    /// Le choix à cocher : `auto`, `dualsense`, `xbox`.
    pad_view: &'static str,
    pads_ok: bool,
    muted: bool,
    /// La phrase du cœur sous « Connexion directe » ; absente : pas d'interrupteur.
    direct: Option<String>,
    /// « Comme la fenêtre » : la proposition ou la question qui attend.
    follow: Option<serde_json::Value>,
}

/// Les réglages lus au départ de la session, qu'elle garde jusqu'à sa fin.
#[derive(Clone, Default, Serialize)]
pub(super) struct Started {
    pub audio: String,
    pub clipboard: bool,
    pub gamepad: String,
}

#[derive(Serialize)]
struct DisplayView {
    id: u32,
    width: u32,
    height: u32,
}

#[derive(Serialize)]
struct PadLine {
    id: u32,
    name: String,
}

/// Ce que les panneaux d'une session d'hôte montrent ; rien pour un invité, un ami ou une partie.
#[tauri::command(async)]
pub fn bar_info(app: AppHandle, id: String) -> Result<Option<BarInfo>, String> {
    let state = app.state::<UiState>();
    let Some((host, displays, shown, muted)) = state.with_session(&id, |r| (r.guest.is_none() && r.borrow.is_none(), r.host.displays(), r.host.display(), r.host.silenced())) else {
        return Ok(None);
    };
    let Some(settings) = state.with_store(|s| s.get(&id).map(|c| c.settings.clone())).filter(|_| host) else { return Ok(None) };
    let info = state.live.locked().get(&id).and_then(|l| l.info.clone());
    let started = state.with_session(&id, |r| r.started.clone()).unwrap_or_default();
    let name = state.with_store(|s| s.get(&id).map(|c| c.name.clone())).unwrap_or_default();
    let direct = state.with_session(&id, |r| *r.events.direct.locked()).flatten().map(|d| d.text(i18n::lang(), &name));
    let virtual_display = info.as_ref().is_none_or(|i| i.virtual_display.available) && settings.virtual_display;
    let pc = state.this_pc.locked().clone();
    Ok(Some(BarInfo {
        plan: displays_info(app.clone(), id.clone(), settings.clone())?,
        screen: crate::system::screen_mode(),
        av1: info.as_ref().is_some_and(|i| i.av1),
        pyrowave: info.as_ref().is_some_and(|i| i.pyrowave.as_ref().is_some_and(|p| p.available)),
        mac: kybernow_core::input::keymap::station_is_mac(&computer_os(&state, &id)),
        started,
        displays: if virtual_display { Vec::new() } else { displays.into_iter().map(|(id, width, height)| DisplayView { id, width, height }).collect() },
        shown,
        monitors: crate::displays::enumerate().len(),
        pads: kybernow_core::gamepads::pads().into_iter().map(|p| PadLine { id: p.id, name: p.name }).collect(),
        pad_choice: state.with_session(&id, |r| r.host.pad_choice()).flatten(),
        pad_view: settings.pad_view().shown().key(),
        pads_ok: info.as_ref().is_none_or(|i| i.gamepads_available()),
        muted,
        direct,
        follow: state.with_session(&id, |r| r.events.follow.locked().clone()).flatten(),
        pc,
        settings,
    }))
}

// ── Ce qu'ils changent ──────────────────────────────────────────────────────

/// Un réglage de l'ordinateur changé depuis la session : gardé comme depuis les réglages, puis appliqué à l'image si
/// c'est d'elle qu'il s'agit.
#[tauri::command(async)]
pub fn session_settings(app: AppHandle, id: String, change: serde_json::Map<String, serde_json::Value>) -> Result<Option<BarInfo>, String> {
    let state = app.state::<UiState>();
    let kept = || state.with_store(|s| s.get(&id).map(|c| c.settings.clone())).ok_or_else(|| t("errors.unknown_computer", &[]));
    let before = kept()?;
    save_settings(app.clone(), id.clone(), change)?;
    let settings = kept()?;
    let picture = |s: &Settings| (s.profile.clone(), s.codec.clone(), s.yuv444, s.mbps, s.reliable);
    let shape = |s: &Settings| (s.max_4k, s.custom, s.displays.clone(), s.window);
    if picture(&before) != picture(&settings) {
        let c = state.with_store(|s| s.get(&id).cloned()).ok_or_else(|| t("errors.unknown_computer", &[]))?;
        super::apply_to_session(&app, &id, &c)?;
    }
    if shape(&before) != shape(&settings) {
        reshape(&app, &id)?;
    }
    emit_computers(&app);
    bar_info(app.clone(), id)
}

/// La définition, les images par seconde ou les écrans ont changé : l'ordinateur refait son écran, l'image repart.
fn reshape(app: &AppHandle, id: &str) -> Result<(), String> {
    let state = app.state::<UiState>();
    let c = state.with_store(|s| s.get(id).cloned()).ok_or_else(|| t("errors.unknown_computer", &[]))?;
    let pc = state.this_pc.locked().clone().unwrap_or_default();
    let lighten = battery_choice(&state) == "alleger" && pc::on_battery();
    let info = state.live.locked().get(id).and_then(|l| l.info.clone());
    let spec = super::displays_spec(&c.settings, info.as_ref(), lighten, &pc);
    let done = state.with_session(id, |r| {
        // « Comme la fenêtre », choisi maintenant : l'écran se refait tout de suite à sa taille, sauf en plein écran.
        let size = c.settings.window.then(|| r.host.windowed_size()).flatten();
        let refresh = crate::system::screen_mode().refresh;
        let (_, mode, _) = session_plan(&c, &pc, lighten, size.map(|(w, h)| Mode { width: w / 2 * 2, height: h / 2 * 2, refresh }));
        r.sent.locked().mode = mode;
        r.host.follow_window(c.settings.window && r.events.first);
        r.host.set_shape(spec, mode)
    });
    if done == Some(true) { Ok(()) } else { Err(t("errors.session_not_ready", &[])) }
}

/// « Alléger l'image » : 1920 × 1080 à 60 Hz, pour cette session seulement.
#[tauri::command(async)]
pub fn session_lighten(app: AppHandle, id: String) -> Result<(), String> {
    let mode = Mode { width: 1920, height: 1080, refresh: 60 };
    let done = app.state::<UiState>().with_session(&id, |r| {
        r.sent.locked().mode = mode;
        r.host.set_mode(mode)
    });
    if done == Some(true) { Ok(()) } else { Err(t("errors.session_not_ready", &[])) }
}

/// « Couper le son ici » : l'ordinateur continue de jouer, ce PC se tait, pour cette session.
#[tauri::command(async)]
pub fn session_mute(app: AppHandle, id: String, on: bool) -> Result<(), String> {
    let done = app.state::<UiState>().with_session(&id, |r| r.host.silence(on));
    if done == Some(true) { Ok(()) } else { Err(t("errors.session_not_ready", &[])) }
}

/// « Écran affiché » : un autre écran de l'ordinateur, sans écran virtuel.
#[tauri::command(async)]
pub fn session_display(app: AppHandle, id: String, display: u32) -> Result<(), String> {
    let done = app.state::<UiState>().with_session(&id, |r| r.host.pick_display(display));
    if done == Some(true) { Ok(()) } else { Err(t("errors.session_not_ready", &[])) }
}

/// « Tous les réglages » : l'accueil passe devant, sur ceux de cet ordinateur. La session continue derrière.
#[tauri::command(async)]
pub fn bar_settings(app: AppHandle, id: String) {
    super::show_action(&app, super::Action::Settings { id, rubric: None });
}
