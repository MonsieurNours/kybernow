//! Fenêtres de session Win32 : une fenêtre plein écran sans bordure par écran
//! de la session (docs/multi-ecrans.md), clavier et souris vers l'ordinateur,
//! pointeur de l'ordinateur, raccourcis de l'app (Ctrl+Alt+Maj + lettre,
//! comme ⌃⌥⌘ sur Mac).
//!
//! Les entrées partent par le module d'entrées du cœur
//! (`kybernow_core::input::InputPipeline`, une chaîne par démarrage de
//! l'image, voir `host.rs`) ; le pointeur de l'ordinateur et le mode de la
//! souris viennent des `PointerLayer` (une par écran) et de `MouseModeRules`.
//! Les fenêtres ne font que capter les événements de Windows et dessiner le
//! pointeur.
//!
//! | Ctrl+Alt+Maj+/ | la liste des raccourcis (la touche qui écrit « / » dans la disposition du clavier) |
//! | Ctrl+Alt+Maj+C | caméra de ce PC : allumée ou éteinte (l'ordinateur la propose) |
//! | Ctrl+Alt+Maj+D | se déconnecter |
//! | Ctrl+Alt+Maj+F | plein écran ou fenêtre (un seul écran) |
//! | Ctrl+Alt+Maj+M | souris des jeux (relative) ou du bureau |
//! | Ctrl+Alt+Maj+O | ordinateur suivant (plusieurs ordinateurs) |
//! | Ctrl+Alt+Maj+P | stylet : pression ou souris |
//! | Ctrl+Alt+Maj+R | enregistrer la session, ou arrêter (Station qui enregistre, hôte) |
//! | Ctrl+Alt+Maj+S | statistiques (la barre et son panneau) |
//! | Ctrl+Alt+Maj+V | micro : envoyé ou coupé |
//!
//! À l'arrivée de la première image de la session, un avis bref en bas de
//! l'image dit comment ouvrir la liste (« Ctrl+Alt+Maj+/ : tous les
//! raccourcis », cinq secondes, réglage « Rappel à chaque session »).
//!
//! Tout vit sur le fil de la session (voir `host.rs`) : l'accueil de l'app
//! garde le fil principal. Une fenêtre invisible (« de contrôle ») reçoit ce
//! qui concerne toute la session (état, ordres de l'app, écrans) ; chaque
//! fenêtre d'écran reste cachée jusqu'à la première image de son flux.
//!
//! Plusieurs ordinateurs à la fois (docs/plusieurs-ordinateurs.md) : une
//! `App` par session, chacune sur son fil, toutes dans un registre (`APPS`,
//! dans l'ordre d'ouverture) où chaque fenêtre retrouve la sienne. La session
//! active est tenue par le registre du cœur (`kybernow_core::focus`, par
//! `focus.rs`) : une fenêtre de session qui passe au premier plan l'y active,
//! et le cœur coupe les entrées et le son des autres. Le crochet clavier (un
//! seul pour l'app, sur son propre fil) et les déplacements bruts de la souris
//! (Raw Input, réenregistré à chaque activation) suivent la fenêtre active.

use crate::sync::Locked;
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock, Weak};
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    FEEDBACK_PEN_BARRELVISUALIZATION, FEEDBACK_PEN_DOUBLETAP, FEEDBACK_PEN_PRESSANDHOLD, FEEDBACK_PEN_RIGHTTAP, FEEDBACK_PEN_TAP,
    SetWindowFeedbackSetting,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Input::*;
use windows::Win32::UI::Input::Pointer::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

use kybernow_core::focus::FocusId;
use kybernow_core::i18n::Lang;
use kybernow_core::input::{Clock, InputPipeline, MouseMode, MouseModeRules, PenInput, PointerLayer, ScreenTarget, Shape};
use kybernow_core::kynput_rs::MouseButtonType;
use kybernow_core::media::PacketHandler;
use kybernow_core::session::{Device, Session, Status, StreamScreen};

use crate::displays::{Layout, Monitor};
use crate::floating::{self, win::FloatingButton};
use crate::focus;
use crate::gpu::SessionGpu;
use crate::host::{HostEvents, Role, ScreenSet, ScreenState};
use crate::i18n::t;
use crate::render::{Renderer, video_rect};
use crate::shortcuts;
use crate::hdr::ScreenHdr;
use crate::video::{self, Discard, LateFeed, Link, Shared, VideoHandler, VideoOptions};

/// Fenêtre de contrôle : l'état de la session a changé (titre, fin).
pub const WM_APP_STATUS: u32 = WM_APP + 1;
/// Fenêtre d'un écran : le pointeur de l'ordinateur a changé.
pub const WM_APP_CURSOR: u32 = WM_APP + 2;
/// Fenêtre de contrôle : le mode de la souris est à revoir (jeu en plein écran).
pub const WM_APP_MOUSE: u32 = WM_APP + 3;
/// Fenêtre d'un écran : première image présentée (de ce flux), la fenêtre se montre.
pub const WM_APP_FIRST_IMAGE: u32 = WM_APP + 4;
/// Ordre de l'app (barre de session) : `wParam` = `Command`.
pub const WM_APP_COMMAND: u32 = WM_APP + 5;
/// Fenêtre de contrôle : les écrans de la session ont changé (envoyé par le
/// fil du cœur, qui attend que les fenêtres soient prêtes).
const WM_APP_SCREENS: u32 = WM_APP + 6;
/// Fenêtre de contrôle : les écrans de ce PC ont changé (annoncé par une fenêtre d'écran).
const WM_APP_DISPLAYS: u32 = WM_APP + 7;
/// Fenêtre de contrôle : une touche prise par le crochet clavier, à envoyer
/// (`wParam` = scancode, `lParam` = 1 enfoncée, 0 relâchée). Le crochet ne
/// fait que décider : l'envoi (verrous de la chaîne d'entrées, réseau) se fait
/// sur le fil des fenêtres de la session, jamais dans le rappel qui bloque
/// tout le clavier de Windows.
const WM_APP_HOOK_KEY: u32 = WM_APP + 8;
/// Au fil du crochet clavier : le reposer (message du fil, sans fenêtre).
const WM_APP_HOOK_REARM: u32 = WM_APP + 9;
/// Le « Bouton flottant » à remettre à jour, sur le fil des fenêtres.
const WM_APP_SIGNS: u32 = WM_APP + 9;

/// Minuterie (fenêtre de contrôle) du recontrôle du mode de la souris
/// (pointeur remontré en jeu).
const TIMER_MOUSE: usize = 1;
/// Minuterie d'une fenêtre d'écran : le pointeur reste contre le bord haut.
const TIMER_EDGE: usize = 2;
/// Minuterie d'une fenêtre d'écran : le pointeur ne bouge plus, le trait du bord haut s'efface.
const TIMER_HINT: usize = 6;
/// Le trait reste ce temps après le dernier mouvement du pointeur.
const HINT_MS: u32 = 1600;
/// Minuterie (fenêtre de contrôle) : les écrans de ce PC changent par rafales
/// (un écran qu'on branche en change plusieurs fois), on relève une fois posé.
const TIMER_DISPLAYS: usize = 3;
/// La session voilée se dévoile d'elle-même si l'accueil ne répond pas (`App::reveal`).
const TIMER_REVEAL: usize = 5;
/// L'accueil entre dans l'image en 810 ms au plus ; au-delà, elle n'attend plus.
const REVEAL_MS: u32 = 1400;
const DISPLAYS_SETTLE_MS: u32 = 800;
/// Le pointeur reste ce temps contre le bord haut avant que la barre s'ouvre
/// (un passage rapide ne l'ouvre pas).
/// Le pointeur reste ce temps contre le bord haut pour ouvrir la barre : assez
/// pour viser un onglet de l'ordinateur et cliquer sans l'ouvrir (0,25 s jusqu'à
/// la 0.11.10, signalé le 02/12/2026).
const EDGE_DWELL_MS: u32 = 600;
/// Un écran en plus : au plus un rappel de « Arrêter » par demi-seconde, et le bord haut au doigt.
const STIR_MS: u64 = 500;
const TOUCH_EDGE_POINTS: f32 = 14.0;
/// Boutons de la souris enfoncés dans le `wParam` d'un `WM_MOUSEMOVE`
/// (MK_LBUTTON, MK_RBUTTON, MK_MBUTTON, MK_XBUTTON1, MK_XBUTTON2).
const MK_BUTTONS: usize = 0x01 | 0x02 | 0x10 | 0x20 | 0x40;
/// « Contre le bord haut » : 2 points au plus, mis à l'échelle de l'écran.
const EDGE_SLACK_POINTS: f32 = 2.0;
/// Largeur de la barre de session en points, tant que son interface ne l'a
/// pas mesurée (sa largeur naturelle, à quelques points près).
const BAR_WIDTH_GUESS: u32 = 1080;
/// Largeur de la barre de session en points, telle que son interface la
/// mesure (elle change avec le texte des mesures et la langue).
static BAR_WIDTH: AtomicU32 = AtomicU32::new(BAR_WIDTH_GUESS);

/// La barre de session fait cette largeur (en points) : la zone du bord haut
/// où le pointeur l'ouvre est centrée de cette largeur.
pub fn set_bar_width(points: f64) {
    if points.is_finite() && points >= 1.0 {
        BAR_WIDTH.store(points.round() as u32, Ordering::Relaxed);
    }
}

/// La barre de session vient de se montrer pour la session `id` (une seule
/// barre : elle sert la session de la fenêtre où elle s'ouvre), ou de se
/// cacher (`None`) : le trait du bord haut de cette session s'efface pendant
/// qu'elle est là, et l'ouverture au pointeur attend.
pub fn set_bar_session(id: Option<u64>) {
    set_bar_shown(id, BarHold { open: true, keys: true, pads: false });
}

/// Ce que la page de la barre tient pendant qu'elle est là.
#[derive(Clone, Copy, Default)]
pub struct BarHold {
    /// La barre elle-même, et non la capsule d'un avis bref seule : le « Bouton flottant » s'inverse.
    pub open: bool,
    /// Le clavier : le mode immersif de la session est suspendu (docs/link-ui.md, « Mode immersif », « Quand »).
    /// Ouverte au pointeur, la barre le laisse à l'ordinateur.
    pub keys: bool,
    /// Les manettes : elles la pilotent, le jeu ne reçoit plus rien d'elles.
    pub pads: bool,
}

/// [`set_bar_session`], avec ce que la page tient.
pub fn set_bar_shown(id: Option<u64>, hold: BarHold) {
    for a in apps() {
        let mine = Some(a.id) == id;
        a.bar_visible.store(mine, Ordering::Relaxed);
        a.bar_open.store(mine && hold.open, Ordering::Relaxed);
        a.bar_keys.store(mine && hold.keys, Ordering::Relaxed);
        a.hold_pads(mine && hold.pads);
        a.refresh_hints();
        a.post(WM_APP_SIGNS);
    }
}

/// La zone cliente d'une fenêtre de session en pixels du bureau (gauche,
/// haut, droite, bas) : l'image que la liste des raccourcis couvre. Rien si
/// la fenêtre n'existe pas ou est réduite.
pub fn client_rect(hwnd: isize) -> Option<(i32, i32, i32, i32)> {
    let hwnd = HWND(hwnd as *mut _);
    unsafe {
        if hwnd.0.is_null() || IsIconic(hwnd).as_bool() {
            return None;
        }
        let mut client = RECT::default();
        GetClientRect(hwnd, &mut client).ok()?;
        let mut tl = POINT { x: client.left, y: client.top };
        let mut br = POINT { x: client.right, y: client.bottom };
        let _ = ClientToScreen(hwnd, &mut tl);
        let _ = ClientToScreen(hwnd, &mut br);
        Some((tl.x, tl.y, br.x, br.y))
    }
}

/// L'échelle de l'écran où est cette fenêtre (1,5 : 150 %).
pub fn scale_of(hwnd: isize) -> f64 {
    f64::from(dpi_scale(HWND(hwnd as *mut _)))
}

/// L'image de la fenêtre `hwnd` (session ou partie) : ce que l'app y trace, et de quoi la redessiner.
fn picture_of(hwnd: isize) -> Option<(Arc<crate::overlay::Slot>, Arc<VideoHandler>)> {
    app_of(hwnd).map(|(_, w)| (w.shared.overlay.clone(), w.video.clone())).or_else(|| crate::ps_session::picture_of(hwnd))
}

/// Le verre des commandes : l'image floutée sous ces surfaces (pixels), dans cette fenêtre seulement.
pub fn set_glass(hwnd: isize, glass: Vec<crate::overlay::Glass>, blur: f32) {
    for a in apps() {
        for w in a.windows().iter().filter(|w| w.hwnd != hwnd) {
            if w.shared.overlay.set_glass(Vec::new(), 0.0) {
                w.video.resized();
            }
        }
    }
    if let Some((slot, video)) = picture_of(hwnd)
        && slot.set_glass(glass, blur)
    {
        video.resized();
    }
}

/// Les témoins et les chiffres épinglés, tracés dans l'image de cette fenêtre.
pub fn set_layers(hwnd: isize, signs: Option<Arc<crate::overlay::Layer>>, pinned: Option<Arc<crate::overlay::Layer>>) {
    if let Some((slot, video)) = picture_of(hwnd)
        && slot.set_layers(signs, pinned)
    {
        video.resized();
    }
}

/// Le « Bouton flottant » de la session de cette fenêtre, en points dans sa zone cliente ; rien si le menu est la barre.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct ButtonSpot {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
}

/// La session de cette fenêtre a le « Bouton flottant ».
pub fn has_button(hwnd: isize) -> bool {
    app_of(hwnd).is_some_and(|(a, _)| a.menu_button.load(Ordering::Relaxed))
}

/// La barre elle-même est ouverte pour la session de cette fenêtre (pas un avis bref).
pub fn bar_is_open(hwnd: isize) -> bool {
    app_of(hwnd).is_some_and(|(a, _)| a.bar_open.load(Ordering::Relaxed))
}

pub fn button_spot(hwnd: isize) -> Option<ButtonSpot> {
    let (app, win) = app_of(hwnd)?;
    if !app.menu_button.load(Ordering::Relaxed) {
        return None;
    }
    let image = image_rect(&win)?;
    let (left, top, ..) = client_rect(hwnd)?;
    let scale = dpi_scale(win.hwnd());
    let size = floating::size_px(scale);
    let (x, y) = floating::position(image, size, scale, *app.button_at.locked());
    let points = |v: i32| f64::from(v) / f64::from(scale);
    Some(ButtonSpot { left: points(x - left), top: points(y - top), width: points(size), height: points(size) })
}

/// Le cadre extérieur d'une fenêtre (pixels du bureau) et la taille de sa
/// zone cliente : là où la connexion d'une session en fenêtre se montre de
/// nouveau quand elle reprend. Rien si la fenêtre n'existe pas ou est réduite.
pub fn window_frame(hwnd: isize) -> Option<((i32, i32), (u32, u32))> {
    let hwnd = HWND(hwnd as *mut _);
    unsafe {
        if hwnd.0.is_null() || IsIconic(hwnd).as_bool() {
            return None;
        }
        let (mut outer, mut client) = (RECT::default(), RECT::default());
        GetWindowRect(hwnd, &mut outer).ok()?;
        GetClientRect(hwnd, &mut client).ok()?;
        Some(((outer.left, outer.top), ((client.right - client.left).max(0) as u32, (client.bottom - client.top).max(0) as u32)))
    }
}

/// Échelle de l'écran de la fenêtre (1,5 : 150 %) ; 1 sans fenêtre.
fn dpi_scale(hwnd: HWND) -> f32 {
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 }
}

/// Auto : un jeu en plein écran qui cache son pointeur (comme sur Mac).
const MOUSE_RULES: MouseModeRules = MouseModeRules { needs_hidden_pointer: true };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Command {
    Disconnect = 1,
    Fullscreen = 2,
    MouseToggle = 3,
    Focus = 4,
    // Mode de la souris choisi dans le menu de l'icône.
    MouseAuto = 5,
    MouseDesktop = 6,
    MouseGame = 7,
    // Menu Touches de la barre : combinaisons que ce PC garderait pour lui.
    CtrlAltDel = 10,
    WinKey = 11,
    AltTab = 12,
    PrintScreen = 13,
    // Le même menu face à une Station Mac (docs/link-ui.md, « Face à une
    // Station Mac ») : la touche ⊞ y est ⌘.
    MacSwitchApp = 15,
    MacSpotlight = 16,
    MacLock = 17,
    MacScreenshot = 18,
    MacForceQuit = 19,
    // Les six autres du menu Touches (docs/link-ui.md, dix entrées).
    WinD = 20,
    WinL = 21,
    AltF4 = 22,
    Escape = 23,
    TaskManager = 24,
    F11 = 25,
    /// Les fenêtres de la session ferment tout de suite, sans attendre la fin
    /// du cœur (qui reçoit sa fin et finit derrière, `host::run`) : une fin
    /// demandée avant le départ du cœur, ou une session que l'app abandonne
    /// parce qu'elle ne finit pas.
    Close = 14,
    /// L'accueil est entré dans la dernière image : la fenêtre voilée se montre.
    Reveal = 26,
}

/// Codes de touche (jeu 1, `0xE000` : touche étendue).
mod sc {
    pub const CTRL: u16 = 0x1D;
    pub const ALT: u16 = 0x38;
    pub const SHIFT: u16 = 0x2A;
    pub const ESC: u16 = 0x01;
    pub const SPACE: u16 = 0x39;
    pub const Q: u16 = 0x10;
    pub const FIVE: u16 = 0x06;
    pub const TAB: u16 = 0x0F;
    pub const DEL: u16 = 0xE053;
    pub const LWIN: u16 = 0xE05B;
    pub const PRINT: u16 = 0xE037;
    pub const D: u16 = 0x20;
    pub const L: u16 = 0x26;
    pub const F4: u16 = 0x3E;
    pub const F11: u16 = 0x57;
}

/// Modificateurs (Ctrl, Alt, Maj, ⊞, gauche et droite) tels que partis à l'ordinateur.
const MODIFIERS: [u16; 8] = [0x1D, 0xE01D, 0x38, 0xE038, 0x2A, 0x36, 0xE05B, 0xE05C];

/// Retour sur la session (après Ctrl+Alt+Suppr, Win+L, le bureau sécurisé,
/// qui gardent pour eux les relâchements) : un modificateur tenu sur
/// l'ordinateur alors qu'aucun n'est enfoncé sur ce PC est relâché, sinon
/// chaque touche arriverait avec Ctrl+Alt.
fn release_stale_modifiers(app: &App) {
    let Some(input) = app.input() else { return };
    let down = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN].iter().any(|vk| unsafe { GetAsyncKeyState(vk.0 as i32) } < 0);
    if down {
        return;
    }
    let stale: Vec<u16> = {
        let held = input.held().locked();
        MODIFIERS.iter().copied().filter(|sc| held.is_held(*sc)).collect()
    };
    for sc in stale {
        log::info!("[{}] modificateur {sc:#x} resté tenu sur l'ordinateur, relâché", app.host_name);
        input.key(sc, false);
    }
}

/// Ctrl, Maj et Alt tenus sur ce PC à l'instant du message en cours, avant un
/// clic ou un cran de molette (`press_held_modifiers` du cœur). ⊞ n'y est pas :
/// le crochet le prend. AltGr tient aussi un Ctrl gauche qui n'existe pas.
fn press_held_modifiers(input: &InputPipeline) {
    let down = |vk: VIRTUAL_KEY| unsafe { GetKeyState(vk.0 as i32) } < 0;
    let altgr = down(VK_RMENU);
    let keys = [(VK_LCONTROL, 0x1D), (VK_RCONTROL, 0xE01D), (VK_LSHIFT, 0x2A), (VK_RSHIFT, 0x36), (VK_LMENU, 0x38)];
    let held: Vec<u16> = keys.into_iter().filter(|(vk, _)| down(*vk) && !(altgr && *vk == VK_LCONTROL)).map(|(_, sc)| sc).collect();
    input.press_held_modifiers(&held);
}

/// Envoie une combinaison : touches enfoncées dans l'ordre, relâchées à l'envers.
/// Une combinaison du menu Touches : ses touches partent telles quelles
/// (« ⌘ ⇥ » reste ⌘ ⇥, sans l'échange de « Ctrl agit comme ⌘ »).
fn send_combo(app: &App, keys: &[u16]) {
    for &k in keys {
        send_key_as_is(app, k, true);
    }
    for &k in keys.iter().rev() {
        send_key_as_is(app, k, false);
    }
}

/// Touche tapée sur ce PC vers l'ordinateur : face à un Mac, Ctrl et ⊞
/// échangés avec « Ctrl agit comme ⌘ » (le cœur décide, et relâche chaque
/// touche telle qu'elle est partie).
fn send_key(app: &App, scancode: u16, pressed: bool) {
    let Some(input) = app.input() else { return };
    send_key_as_is(app, input.outgoing_scancode(scancode, pressed), pressed);
}

/// Touche vers l'ordinateur. Le relâchement d'une touche dont l'appui n'est
/// pas parti (raccourci de l'app, touche tenue avant la session ou avant une
/// relance de l'image) ne part pas.
fn send_key_as_is(app: &App, scancode: u16, pressed: bool) {
    // Un invité sans le clavier et la souris : rien ne part (le cœur filtre aussi,
    // mais la page n'a pas à lui donner ces touches).
    if !app.keyboard_mouse() {
        return;
    }
    let Some(input) = app.input() else { return };
    if !pressed && !input.held().locked().is_held(scancode) {
        return;
    }
    input.key(scancode, pressed);
}

/// La touche tapée est-elle tenue sur l'ordinateur ? (Telle qu'elle y est
/// partie : face à un Mac, Ctrl et ⊞ peuvent être échangés.)
fn key_held(app: &App, scancode: u16) -> bool {
    app.input().is_some_and(|i| {
        let sent = i.outgoing_scancode(scancode, true);
        i.held().locked().is_held(sent)
    })
}

/// Le fil du crochet clavier : combien de sessions le demandent, et le fil
/// en cours (son identifiant, et s'il doit s'arrêter).
struct HookState {
    users: usize,
    thread: Option<Arc<HookThread>>,
}

struct HookThread {
    id: AtomicU32,
    quit: AtomicBool,
    generation: u64,
}

static HOOK: Mutex<HookState> = Mutex::new(HookState { users: 0, thread: None });
/// Génération du crochet en place : un crochet qui s'arrête (dernière session
/// finie, puis une nouvelle aussitôt) laisse passer les touches, jamais deux
/// crochets ne prennent la même.
static HOOK_GENERATION: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// La génération du crochet de ce fil.
    static MY_HOOK: Cell<u64> = const { Cell::new(0) };
}

/// Crochet clavier de bas niveau : en plein écran et au premier plan, les
/// raccourcis que Windows garderait pour ce PC partent à l'ordinateur (touche
/// ⊞ et ses combinaisons, Alt+Tab, Alt+Échap, Ctrl+Échap, touche Menu).
/// Ctrl+Alt+Suppr reste à Windows : menu Touches de la barre. Un seul crochet
/// pour toutes les sessions et tous leurs écrans, sur son propre fil (posé à
/// la première session, retiré à la fin de la dernière) : il regarde la
/// fenêtre qui a le clavier, donc la session active. Chaque session demande
/// le crochet au début et le rend à la fin.
pub fn keyboard_hook_acquire() {
    let mut h = HOOK.locked();
    h.users += 1;
    if h.users > 1 {
        return;
    }
    let generation = HOOK_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    SHORTCUT_LEFT.store(0, Ordering::Relaxed);
    let thread = Arc::new(HookThread { id: AtomicU32::new(0), quit: AtomicBool::new(false), generation });
    h.thread = Some(thread.clone());
    let spawned = std::thread::Builder::new().name("kybernow-clavier".into()).spawn(move || hook_thread(thread));
    if let Err(e) = spawned {
        log::warn!("raccourcis de Windows : fil du crochet refusé ({e}), ils restent à ce PC");
    }
}

pub fn keyboard_hook_release() {
    let mut h = HOOK.locked();
    h.users = h.users.saturating_sub(1);
    if h.users > 0 {
        return;
    }
    HOOK_GENERATION.fetch_add(1, Ordering::SeqCst);
    if let Some(t) = h.thread.take() {
        t.quit.store(true, Ordering::SeqCst);
        let id = t.id.load(Ordering::SeqCst);
        if id != 0 {
            unsafe {
                let _ = PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
    }
}

/// Repose le crochet clavier (sur son fil) : Windows l'a retiré sans le dire.
fn keyboard_hook_rearm() {
    let h = HOOK.locked();
    if let Some(t) = &h.thread {
        let id = t.id.load(Ordering::SeqCst);
        if id != 0 {
            unsafe {
                let _ = PostThreadMessageW(id, WM_APP_HOOK_REARM, WPARAM(0), LPARAM(0));
            }
        }
    }
}

/// Le clavier brut (`RegisterRawInputDevices`, usage 6) retiré s'il est abonné
/// dans ce processus : Windows n'appelle plus notre crochet clavier quand une
/// de nos fenêtres est au premier plan (retour du 23/12/2026). tao ne le fait
/// plus (`device_event_filter`, ui.rs) ; ceci garde d'une autre bibliothèque.
/// La souris brute des sessions ne gêne pas le crochet : elle reste.
fn drop_raw_keyboard() {
    let size = std::mem::size_of::<RAWINPUTDEVICE>() as u32;
    let mut count = 0u32;
    unsafe {
        // Sans tampon : le nombre d'abonnements.
        let _ = GetRegisteredRawInputDevices(None, &mut count, size);
        if count == 0 {
            return;
        }
        let mut devices = vec![RAWINPUTDEVICE::default(); count as usize];
        let n = GetRegisteredRawInputDevices(Some(devices.as_mut_ptr()), &mut count, size);
        if n == u32::MAX || !devices.iter().take(n as usize).any(|d| d.usUsagePage == 0x01 && d.usUsage == 0x06) {
            return;
        }
        let rid = RAWINPUTDEVICE { usUsagePage: 0x01, usUsage: 0x06, dwFlags: RIDEV_REMOVE, hwndTarget: HWND(std::ptr::null_mut()) };
        let removed = RegisterRawInputDevices(&[rid], size).is_ok();
        log::warn!("mode immersif : clavier brut abonné par une bibliothèque, il rendait le crochet muet : {}", if removed { "retiré" } else { "retrait refusé" });
    }
}

fn hook_thread(me: Arc<HookThread>) {
    MY_HOOK.with(|g| g.set(me.generation));
    unsafe {
        // La file de messages du fil existe avant qu'on lui poste WM_QUIT.
        let mut msg = MSG::default();
        let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
        me.id.store(windows::Win32::System::Threading::GetCurrentThreadId(), Ordering::SeqCst);
        if me.quit.load(Ordering::SeqCst) {
            return;
        }
        // Windows retire sans rien dire un crochet de bas niveau qui tarde à
        // répondre (LowLevelHooksTimeout) : sur un PC chargé par l'image, ce fil
        // ne doit pas attendre son tour. Le rappel ne fait que lire et poster.
        use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        let install = || {
            drop_raw_keyboard();
            GetModuleHandleW(None).ok().and_then(|m| SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard), Some(m.into()), 0).ok())
        };
        let mut hook = install();
        if hook.is_none() {
            log::warn!("raccourcis de Windows : crochet clavier refusé, ils restent à ce PC");
        }
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            // Windows a pris un raccourci malgré le mode immersif : le crochet
            // a été retiré, il est reposé (`keyboard_hook_rearm`).
            if msg.hwnd.0.is_null() && msg.message == WM_APP_HOOK_REARM {
                if let Some(h) = hook.take() {
                    let _ = UnhookWindowsHookEx(h);
                }
                hook = install();
                if hook.is_none() {
                    log::warn!("raccourcis de Windows : crochet clavier refusé en le reposant, ils restent à ce PC");
                }
                // Le journal redira si le crochet reposé voit les touches.
                SHORTCUT_LEFT.fetch_and(!(1 << 6), Ordering::Relaxed);
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if let Some(h) = hook {
            let _ = UnhookWindowsHookEx(h);
        }
    }
}

/// Rappel de Windows ou de FFmpeg : une panique ne le traverse pas (rattrapée
/// et notée au journal, `ffi_guard!` du cœur), le corps est `ll_keyboard_body`.
unsafe extern "system" fn ll_keyboard(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    kybernow_core::ffi_guard!({ unsafe { ll_keyboard_body(code, wparam, lparam) } })
}

unsafe fn ll_keyboard_body(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        let mine = MY_HOOK.with(|g| g.get()) == HOOK_GENERATION.load(Ordering::Relaxed);
        if code == HC_ACTION as i32 && mine {
            let k = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
            // Touches simulées (logiciel de souris ou de clavier, partage
            // clavier-souris, remappeur, clavier visuel) : ce sont les frappes de
            // la personne, elles sont prises comme les autres (retour du
            // 16/12/2026 : Alt+Tab restait à ce PC, le crochet ne prenait rien).
            // L'app n'en simule aucune. Le journal le dit une fois par crochet.
            if grab_key(k, wparam.0 as u32) {
                if (k.flags.0 & LLKHF_INJECTED.0) != 0 {
                    let extra = k.dwExtraInfo;
                    let lower = (k.flags.0 & LLKHF_LOWER_IL_INJECTED.0) != 0;
                    shortcut_left(7, || {
                        format!(
                            "touche simulée prise (envoyée par un autre logiciel ; dwExtraInfo {extra:#x}{})",
                            if lower { ", processus de moindre intégrité" } else { "" }
                        )
                    });
                }
                return LRESULT(1);
            }
        }
        CallNextHookEx(None, code, wparam, lparam)
    }
}

/// Vrai : la touche part à l'ordinateur et Windows ne la voit pas.
fn grab_key(k: &KBDLLHOOKSTRUCT, msg: u32) -> bool {
    let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
    let sc = (k.scanCode & 0xFF) as u16;
    let code = if (k.flags.0 & LLKHF_EXTENDED.0) != 0 { 0xE000 | sc } else { sc };
    if !down {
        // Le relâchement va à la session qui a pris l'enfoncement, active ou non.
        for app in APPS.read().unwrap().iter() {
            let mut grabbed = app.grabbed.locked();
            if let Some(i) = grabbed.iter().position(|&v| v == k.vkCode) {
                grabbed.remove(i);
                drop(grabbed);
                hook_send(app, code, false);
                return true;
            }
        }
        return false;
    }
    // Répétition d'une touche déjà prise : prise aussi, même si la session a
    // perdu le premier plan entre-temps (sinon Windows verrait l'enfoncement
    // sans le relâchement, et la touche resterait tenue sur ce PC). Les
    // répétitions de Windows ne partent pas (l'ordinateur répète lui-même).
    if APPS.read().unwrap().iter().any(|a| a.grabbed.locked().contains(&k.vkCode)) {
        return true;
    }
    // La session active au premier plan, selon son « Mode immersif » : en plein
    // écran (la règle d'avant ce réglage), toujours, ou jamais. Sans verrou d'une
    // fenêtre ici : `set_fullscreen` tient le sien pendant SetWindowPos.
    // Alt selon Windows (indicateur de la touche) ou tenu au clavier : si Windows
    // ne le signale pas sur Tab, Alt+Tab ne restait pas à ce PC pour autant.
    let alt_flag = (k.flags.0 & LLKHF_ALTDOWN.0) != 0;
    let alt_held = unsafe { GetAsyncKeyState(VK_MENU.0 as i32) } < 0;
    let alt = alt_flag || alt_held;
    let ctrl = unsafe { GetAsyncKeyState(VK_CONTROL.0 as i32) } < 0;
    let vk = VIRTUAL_KEY(k.vkCode as u16);
    // Le crochet voit-il les touches ? La première ⊞ ou Alt+Tab vue est notée une
    // fois par pose (et à chaque pose après un raccourci pris par Windows) :
    // sans cette ligne, Windows ne lui donnait pas la touche (retour du
    // 17/12/2026 : rien au journal pour le premier Alt+Tab).
    if matches!(vk, VK_LWIN | VK_RWIN) || (vk == VK_TAB && alt) {
        shortcut_left(6, || {
            let key = if vk == VK_TAB { "Alt+Tab" } else { "⊞" };
            format!("crochet : première touche {key} vue (indicateurs {:#x}, Alt selon Windows {alt_flag}, Alt tenu {alt_held})", k.flags.0)
        });
    }
    // Un raccourci que le mode immersif prendrait : s'il reste à ce PC, le journal dit
    // pourquoi (une fois par raison et par crochet ; retour du 16/12/2026).
    let shortcut = matches!(vk, VK_LWIN | VK_RWIN | VK_APPS) || (vk == VK_TAB && alt) || (vk == VK_ESCAPE && (alt || ctrl));
    let Some((app, win)) = foreground_app() else {
        if shortcut {
            shortcut_left(0, || {
                let fg = unsafe { GetForegroundWindow() };
                format!("aucune fenêtre de session au premier plan ({})", window_name(fg))
            });
        }
        return false;
    };
    if !immersive_now(&app, &win) {
        if shortcut {
            let (bit, why) = if !app.keyboard_mouse() {
                (1, "invité sans le clavier et la souris")
            } else if app.bar_keys.load(Ordering::Relaxed) {
                (2, "barre de session ouverte (mode immersif suspendu)")
            } else {
                (3, "réglage « Mode immersif » (Jamais, ou En plein écran hors plein écran)")
            };
            shortcut_left(bit, || format!("[{}] {why} ; réglage : {}", app.host_name, app.immersive.load(Ordering::Relaxed)));
        }
        return false;
    }
    // Une touche ⊞ prise et tenue : toute la combinaison part à l'ordinateur
    // (⊞+Tab, ⊞+D…), sinon Windows la complète lui-même (vue des tâches).
    // Face à un Mac, ⊞ y est ⌘ : ⊞+Tab donne ⌘⇥.
    let win_held = {
        let grabbed = app.grabbed.locked();
        grabbed.contains(&(VK_LWIN.0 as u32)) || grabbed.contains(&(VK_RWIN.0 as u32))
    };
    let grab = win_held
        || match vk {
            VK_LWIN | VK_RWIN | VK_APPS => true,
            VK_TAB => alt,
            VK_ESCAPE => alt || ctrl,
            _ => false,
        };
    if !grab {
        return false;
    }
    {
        let mut grabbed = app.grabbed.locked();
        if !grabbed.contains(&k.vkCode) {
            grabbed.push(k.vkCode);
        }
    }
    hook_send(&app, code, true);
    true
}

/// Une fenêtre pour le journal : son numéro, sa classe, son titre, et si elle
/// est de cette app. Sûr dans le rappel du crochet : `InternalGetWindowText`
/// n'envoie pas `WM_GETTEXT` (qui attendrait le fil de la fenêtre, et un
/// rappel trop lent fait retirer le crochet).
fn window_name(hwnd: HWND) -> String {
    let mut class = [0u16; 128];
    let mut title = [0u16; 128];
    let mut pid = 0u32;
    let (cn, tn) = unsafe {
        let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        (GetClassNameW(hwnd, &mut class).max(0) as usize, InternalGetWindowText(hwnd, &mut title).max(0) as usize)
    };
    let text = |buf: &[u16], n: usize| String::from_utf16_lossy(&buf[..n.min(buf.len())]);
    let ours = if pid == std::process::id() { ", de cette app" } else { "" };
    format!("fenêtre {:?}, classe « {} », titre « {} »{ours}", hwnd.0, text(&class, cn), text(&title, tn))
}

/// Raisons déjà notées depuis la pose du crochet ([`shortcut_left`]).
static SHORTCUT_LEFT: AtomicU8 = AtomicU8::new(0);

/// Un raccourci de Windows reste à ce PC alors qu'une session est ouverte
/// (bits 0 à 3), le crochet voit sa première ⊞ ou Alt+Tab (bit 6, noté à
/// nouveau à chaque pose) ou une touche simulée est prise (bit 7) : le journal
/// le dit, une fois par raison (`bit`) depuis la pose du crochet.
fn shortcut_left(bit: u8, why: impl FnOnce() -> String) {
    if SHORTCUT_LEFT.fetch_or(1 << bit, Ordering::Relaxed) & (1 << bit) == 0 {
        if bit >= 6 {
            log::info!("mode immersif : {}", why());
        } else {
            log::info!("mode immersif : raccourci de Windows laissé à ce PC : {}", why());
        }
    }
}

/// Le mode immersif vaut-il pour cette fenêtre de la session, selon son
/// réglage : en plein écran (la règle d'avant ce réglage), toujours, ou
/// jamais ? Sans verrou d'une fenêtre ici : `set_fullscreen` tient le sien
/// pendant SetWindowPos. Un invité sans le clavier et la souris : jamais, les
/// raccourcis de Windows restent à ce PC (Alt+Tab, touche ⊞). Barre de
/// session ouverte : suspendu (le clavier n'est plus à l'image), Alt+Tab
/// revient à ce PC ; il reprend quand elle se referme.
fn immersive_now(app: &App, win: &ScreenWin) -> bool {
    let on = match app.immersive.load(Ordering::Relaxed) {
        1 => true,
        2 => false,
        _ => win.fullscreen_now.load(Ordering::Relaxed),
    };
    on && app.keyboard_mouse() && !app.bar_keys.load(Ordering::Relaxed)
}

/// Bits de `WM_APP_HOOK_KEY` : la touche est enfoncée ; puis les modificateurs
/// tenus à cet instant, chacun avec la touche qu'il fait partir sur l'ordinateur.
const HOOK_PRESSED: isize = 1;
const HOOK_MODIFIERS: [(isize, VIRTUAL_KEY, u16); 4] = [(2, VK_LMENU, 0x38), (4, VK_RMENU, 0xE038), (8, VK_LCONTROL, 0x1D), (16, VK_RCONTROL, 0xE01D)];

/// Une touche prise par le crochet part par la fenêtre de contrôle de sa
/// session (`WM_APP_HOOK_KEY`) ; sans elle, directement.
fn hook_send(app: &App, code: u16, pressed: bool) {
    let mut bits = if pressed { HOOK_PRESSED } else { 0 };
    if pressed {
        for (bit, vk, _) in HOOK_MODIFIERS {
            if unsafe { GetAsyncKeyState(vk.0 as i32) } < 0 {
                bits |= bit;
            }
        }
    }
    let control = app.control_hwnd();
    let posted = control != 0 && unsafe { PostMessageW(Some(HWND(control as *mut _)), WM_APP_HOOK_KEY, WPARAM(code as usize), LPARAM(bits)) }.is_ok();
    if !posted {
        hook_key(app, code, bits);
    }
}

/// L'envoi d'une touche prise par le crochet, sur le fil de la session.
fn hook_key(app: &App, code: u16, bits: isize) {
    let pressed = bits & HOOK_PRESSED != 0;
    // Une répétition de Windows ne repart pas.
    if pressed && key_held(app, code) {
        return;
    }
    // Alt (ou Ctrl) passe par la file de la fenêtre, la touche prise par un
    // message posté, que Windows remet avant les touches en file : sur une
    // session occupée, Tab pouvait arriver avant Alt et l'ordinateur ne voyait
    // pas Alt+Tab. Le modificateur tenu à cet instant part d'abord ; son
    // enfoncement en file, arrivé après, ne repart pas (déjà tenu).
    if pressed {
        for (bit, _, sc) in HOOK_MODIFIERS {
            if bits & bit != 0 && !key_held(app, sc) {
                send_key(app, sc, true);
            }
        }
        if !app.immersive_logged.swap(true, Ordering::Relaxed) {
            log::info!("[{}] mode immersif : un raccourci de Windows part à l'ordinateur ({code:#06x})", app.host_name);
        }
    }
    send_key(app, code, pressed);
}

/// Pointeur de Windows fait de la forme annoncée par l'ordinateur.
#[derive(Default)]
struct CursorState {
    current: isize,
    /// Pixels de la forme en place et l'échelle à laquelle il a été construit :
    /// les annonces de position (jusqu'à 120 par seconde) ne le refont pas.
    built: Option<(Arc<[u32]>, f32)>,
}

/// Une fenêtre de session : un écran de ce PC.
pub struct ScreenWin {
    pub hwnd: isize,
    /// L'écran de ce PC auquel la fenêtre est destinée (nom du périphérique).
    pub key: String,
    /// Son index dans la liste d'écrans donnée au cœur.
    index: AtomicUsize,
    pub shared: Arc<Shared>,
    pub video: Arc<VideoHandler>,
    /// Pointeur de l'ordinateur sur cet écran.
    pub pointer: Arc<PointerLayer>,
    /// Écran de l'ordinateur affiché (`Display::id`) et sa taille en pixels.
    display_id: AtomicU32,
    host_size: Mutex<(u32, u32)>,
    /// Écran principal de la session.
    primary: AtomicBool,
    cursor: Mutex<CursorState>,
    saved_placement: Mutex<Option<(WINDOWPLACEMENT, isize)>>,
    /// Plein écran en ce moment (lu par le crochet clavier, sans verrou).
    fullscreen_now: AtomicBool,
    shown: AtomicBool,
    /// La fenêtre est la fenêtre active (premier plan).
    active: AtomicBool,
    /// Le pointeur est dans la zone du bord haut et la minuterie court.
    edge_armed: AtomicBool,
    /// Le pointeur vient de bouger (ms depuis le démarrage de Windows ; 0 : le trait est effacé).
    pointer_moved: AtomicU64,
    /// Un clic au bord haut (un onglet de l'ordinateur) : la barre ne s'ouvre
    /// plus avant que le pointeur ait quitté la zone.
    edge_spent: AtomicBool,
    /// Stylet : sa position dans la fenêtre pendant qu'il la survole (pour la
    /// barre au bord haut), et les gestes de Windows Ink coupés sur elle.
    pen_hover: Mutex<Option<(i32, i32)>>,
    pen_quiet: AtomicBool,
    /// HDR : l'écran de ce PC où la fenêtre se trouvait au dernier relevé
    /// (`HMONITOR`), et l'état HDR dit au cœur pour elle (docs/hdr.md).
    last_monitor: AtomicIsize,
    reported_hdr: Mutex<ScreenHdr>,
}

impl ScreenWin {
    fn hwnd(&self) -> HWND {
        HWND(self.hwnd as *mut _)
    }

    /// L'écran de l'ordinateur montré ici (0 : pas encore connu).
    pub fn display(&self) -> u32 {
        self.display_id.load(Ordering::Relaxed)
    }

    pub fn index(&self) -> usize {
        self.index.load(Ordering::Relaxed)
    }

    fn host_size(&self) -> (u32, u32) {
        *self.host_size.locked()
    }

    pub fn is_primary(&self) -> bool {
        self.primary.load(Ordering::Relaxed)
    }

    fn is_fullscreen(&self) -> bool {
        self.fullscreen_now.load(Ordering::Relaxed)
    }
}

/// Les écrans de la session, dits par le cœur (`Platform::on_screens`).
struct ScreenUpdate {
    streams: Vec<StreamScreen>,
    not_created: Vec<usize>,
}

/// Réglages de l'image pour les fenêtres créées en cours de session.
pub struct VideoSettings {
    pub hardware: bool,
    pub vsync: bool,
    /// Format demandé au départ (`media::FOURCC_*`).
    pub codec: u32,
}

pub struct App {
    /// Identifiant de la session dans l'app (`APPS`, barre de session).
    pub id: u64,
    /// Son inscription au registre des sessions du cœur.
    focus: OnceLock<FocusId>,
    /// Fenêtre de contrôle (invisible).
    control: AtomicIsize,
    pub host_name: String,
    /// Les écrans de l'ordinateur : identifiant, largeur, hauteur.
    host_displays: Mutex<Vec<(u32, u32, u32)>>,
    /// Chaîne d'entrées de l'image en cours (cœur) ; aucune entre deux images.
    input: Mutex<Option<Arc<InputPipeline>>>,
    pub clock: Arc<dyn Clock>,
    /// Souris relative (jeux), appliquée à chaque nouvelle chaîne d'entrées.
    relative: AtomicBool,
    /// Ce que les écrans partagent : session du cœur, latence, format.
    pub link: Arc<Link>,
    pub session: OnceLock<Arc<Session>>,
    /// Écran principal de la session pour les entrées : id de l'écran de
    /// l'ordinateur et sa taille (`Platform::on_display`).
    primary_display: Mutex<(u32, (u32, u32))>,
    pub status: Mutex<Option<Status>>,
    pub latency: Mutex<Option<f64>>,
    pub fps: Mutex<u64>,
    /// Un jeu en plein écran sur l'ordinateur (console).
    pub game: AtomicBool,
    /// Auto, ou forcé par Ctrl+Alt+Maj+M et la barre (Jeu, Bureau).
    pub mouse_mode: Mutex<MouseMode>,
    /// Le clavier et la souris de ce PC vont à l'ordinateur. Toujours, sauf
    /// pour un invité de KyberNow Share qui n'a pas reçu le clavier et la
    /// souris (spectateur, ou manettes seules) : le crochet
    /// clavier ne prend alors aucun raccourci de Windows, la souris reste celle
    /// du bureau (jamais retenue dans la fenêtre) et ses réglages ne
    /// changent rien. La Station l'impose aussi, de son côté.
    keyboard_mouse: AtomicBool,
    /// Ce PC est un écran en plus (docs/ecran-en-plus.md) : ni barre, ni souris des jeux, ni raccourcis de session.
    as_display: AtomicBool,
    /// Le dernier geste dit à l'app (`HostEvents::stirred`).
    stirred: AtomicU64,
    /// « Ctrl agit comme ⌘ » (face à une Station Mac) : donné à chaque chaîne
    /// d'entrées, qui échange Ctrl et ⊞ des touches tapées.
    control_as_command: AtomicBool,
    /// « Mode immersif » : 0 en plein écran, 1 toujours, 2 jamais (lu par le crochet du clavier).
    immersive: AtomicU8,
    /// Le journal a déjà dit qu'un raccourci de Windows est parti à l'ordinateur (une fois par session).
    immersive_logged: AtomicBool,
    pub closing: AtomicBool,
    pub error: Mutex<Option<String>>,
    pub events: Arc<dyn HostEvents>,
    /// Plein écran quand la fenêtre se montre (une session à un écran ;
    /// plusieurs écrans : toujours).
    fullscreen: bool,
    /// Mesures dans le titre (ligne de commande) ; sinon le nom seul.
    title_stats: bool,
    /// La fenêtre de l'écran principal est prête, voilée derrière l'accueil.
    veiled: AtomicBool,
    /// L'accueil a peint la dernière image : la fenêtre gardée à la fin peut partir.
    dismissed: AtomicBool,
    /// Finie d'ailleurs : la fenêtre garde sa dernière image, sous une question, jusqu'à la réponse ([`App::hold`]).
    held: AtomicBool,
    /// La barre de session est affichée pour cette session (une seule barre).
    bar_visible: AtomicBool,
    /// … et c'est la barre elle-même, pas la capsule d'un avis seule
    /// ([`set_bar_shown`]) : mode immersif suspendu, « Bouton flottant » inversé.
    bar_open: AtomicBool,
    /// Elle a pris le clavier : mode immersif suspendu.
    bar_keys: AtomicBool,
    /// Les manettes la pilotent (combinaison L1 + R1 + Start + Select, question au centre).
    bar_pads: AtomicBool,
    /// « Menu de session » sur « Bouton flottant » (docs/link-ui.md) : la
    /// pastille sur l'image ouvre la barre, le bord haut n'ouvre plus rien.
    menu_button: AtomicBool,
    /// Place gardée de la pastille (fractions de l'image, `floating::fraction`) ;
    /// `None` : en haut à gauche.
    button_at: Mutex<Option<[f32; 2]>>,
    /// Ses pièces, dessinées par la page de la barre ; vides : pas encore.
    face: Mutex<Arc<floating::Face>>,
    /// Dernière fenêtre active (le clavier y revient quand la barre se cache).
    last_active: AtomicIsize,
    /// Toutes ses fenêtres sont réduites : session en arrière-plan (`Session::set_background`).
    hidden_cap: AtomicBool,
    /// Touches dont l'enfoncement a été pris par le crochet pour cette
    /// session (leur relâchement suit, même si elle n'est plus active).
    grabbed: Mutex<Vec<u32>>,
    /// Fin demandée par l'utilisateur (« Se déconnecter », fermeture d'une
    /// fenêtre, Ctrl+Alt+Maj+D) : pas de notification de fin.
    /// « Comme la fenêtre » : le cœur apprend chaque taille de l'image (docs/ecran-fenetre.md).
    follows: AtomicBool,
    user_ended: AtomicBool,
    /// La fenêtre de l'écran principal s'est montrée (première image).
    ever_shown: AtomicBool,
    /// Une de ses fenêtres était au premier plan quand elle s'est arrêtée :
    /// la session active qui reste reprend la place.
    was_front: AtomicBool,
    windows: Mutex<Vec<Arc<ScreenWin>>>,
    /// Les écrans de ce PC tels que le cœur les a reçus.
    layout: Mutex<Layout>,
    gpu: Arc<SessionGpu>,
    video: VideoSettings,
    /// Nombre de flux de la session.
    streams: AtomicUsize,
    /// Les écrans dits par le cœur, pas encore pris par le fil des fenêtres.
    pending: Mutex<Option<ScreenUpdate>>,
    /// Écrans dont le cœur a demandé le gestionnaire avant que leur fenêtre
    /// existe (fil des fenêtres en retard) : leur fenêtre les prend en arrivant.
    late: Mutex<Vec<(String, Arc<LateFeed>)>>,
    /// Écrans dont la fenêtre n'a pas pu se créer (dernier `apply_screens`) :
    /// traités comme des écrans que l'ordinateur n'a pas pu créer.
    failed: Mutex<Vec<String>>,
    /// Dernière image de l'écran principal, gardée à la fermeture de sa fenêtre.
    last_image: Mutex<Option<Vec<u8>>>,
    /// HDR : les écrans de ce PC (nom du périphérique) dont le flux est en
    /// HDR, d'après le cœur (`Platform::on_hdr`) ; une fenêtre créée ensuite
    /// le prend aussi.
    stream_hdr: Mutex<Vec<String>>,
}

/// Les sessions en cours, dans l'ordre d'ouverture (plusieurs ordinateurs à
/// la fois) : chaque fenêtre de session et chaque fenêtre de contrôle
/// appartient à l'une d'elles.
static APPS: RwLock<Vec<Arc<App>>> = RwLock::new(Vec::new());
/// Change à chaque session ou fenêtre d'écran ajoutée ou retirée : le cache
/// de `app_of` (un par fil) n'est valable que pour la génération où il a été
/// fait.
static REGISTRY: AtomicU64 = AtomicU64::new(1);

thread_local! {
    /// La dernière fenêtre trouvée par `app_of` sur ce fil : sa session et sa
    /// fenêtre d'écran, et la génération du registre. Les messages d'une
    /// fenêtre (souris à 4-8 kHz) ne prennent plus aucun verrou.
    static LAST_WINDOW: RefCell<Option<(u64, isize, Weak<App>, Weak<ScreenWin>)>> = const { RefCell::new(None) };
}

fn registry_changed() {
    REGISTRY.fetch_add(1, Ordering::SeqCst);
}

/// Fenêtre qui reçoit les déplacements bruts de la souris (Raw Input) : un
/// seul enregistrement pour tout le processus, celui de la session active.
static RAW_TARGET: AtomicIsize = AtomicIsize::new(0);

fn apps() -> Vec<Arc<App>> {
    APPS.read().unwrap().clone()
}

/// La session et la fenêtre d'écran de cette fenêtre (cache du fil, sans
/// verrou tant que rien n'a changé).
fn app_of(hwnd: isize) -> Option<(Arc<App>, Arc<ScreenWin>)> {
    let generation = REGISTRY.load(Ordering::SeqCst);
    let cached = LAST_WINDOW.with(|c| match &*c.borrow() {
        Some((g, h, a, w)) if *g == generation && *h == hwnd => a.upgrade().zip(w.upgrade()),
        _ => None,
    });
    if cached.is_some() {
        return cached;
    }
    let found = APPS.read().unwrap().iter().find_map(|a| a.window(hwnd).map(|w| (a.clone(), w)));
    if let Some((a, w)) = &found {
        LAST_WINDOW.with(|c| *c.borrow_mut() = Some((generation, hwnd, Arc::downgrade(a), Arc::downgrade(w))));
    }
    found
}

/// La session de cette fenêtre de contrôle.
fn app_of_control(hwnd: isize) -> Option<Arc<App>> {
    APPS.read().unwrap().iter().find(|a| a.control.load(Ordering::Relaxed) == hwnd).cloned()
}

/// La session dont une fenêtre a le clavier (le premier plan de Windows), et cette fenêtre.
fn foreground_app() -> Option<(Arc<App>, Arc<ScreenWin>)> {
    let fg = unsafe { GetForegroundWindow() };
    if fg.0.is_null() { None } else { app_of(fg.0 as isize) }
}

/// L'inscription au registre du cœur de la session dont une fenêtre est au
/// premier plan (plusieurs ordinateurs).
pub fn foreground_focus_id() -> Option<FocusId> {
    foreground_app().and_then(|(a, _)| a.focus_id())
}

/// Une session a une fenêtre au premier plan (la souris des jeux peut y être retenue).
fn any_in_front() -> bool {
    foreground_app().is_some()
}

impl App {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: u64,
        host_name: String,
        clock: Arc<dyn Clock>,
        link: Arc<Link>,
        events: Arc<dyn HostEvents>,
        gpu: Arc<SessionGpu>,
        layout: Layout,
        video: VideoSettings,
        fullscreen: bool,
        title_stats: bool,
    ) -> Arc<Self> {
        let app = Arc::new(Self {
            id,
            focus: OnceLock::new(),
            control: AtomicIsize::new(0),
            host_name,
            host_displays: Mutex::new(Vec::new()),
            input: Mutex::new(None),
            clock,
            relative: AtomicBool::new(false),
            link,
            session: OnceLock::new(),
            primary_display: Mutex::new((0, (1920, 1080))),
            status: Mutex::new(None),
            latency: Mutex::new(None),
            fps: Mutex::new(0),
            game: AtomicBool::new(false),
            mouse_mode: Mutex::new(MouseMode::Auto),
            keyboard_mouse: AtomicBool::new(true),
            as_display: AtomicBool::new(false),
            stirred: AtomicU64::new(0),
            control_as_command: AtomicBool::new(false),
            immersive: AtomicU8::new(0),
            immersive_logged: AtomicBool::new(false),
            closing: AtomicBool::new(false),
            error: Mutex::new(None),
            events,
            fullscreen,
            title_stats,
            veiled: AtomicBool::new(false),
            dismissed: AtomicBool::new(false),
            held: AtomicBool::new(false),
            bar_visible: AtomicBool::new(false),
            bar_open: AtomicBool::new(false),
            bar_keys: AtomicBool::new(false),
            bar_pads: AtomicBool::new(false),
            menu_button: AtomicBool::new(false),
            button_at: Mutex::new(None),
            face: Mutex::default(),
            last_active: AtomicIsize::new(0),
            hidden_cap: AtomicBool::new(false),
            grabbed: Mutex::new(Vec::new()),
            follows: AtomicBool::new(false),
            user_ended: AtomicBool::new(false),
            ever_shown: AtomicBool::new(false),
            was_front: AtomicBool::new(false),
            windows: Mutex::new(Vec::new()),
            layout: Mutex::new(layout),
            gpu,
            video,
            streams: AtomicUsize::new(0),
            pending: Mutex::new(None),
            late: Mutex::new(Vec::new()),
            failed: Mutex::new(Vec::new()),
            last_image: Mutex::new(None),
            stream_hdr: Mutex::new(Vec::new()),
        });
        APPS.write().unwrap().push(app.clone());
        registry_changed();
        app
    }

    /// Fin de la session : ses fenêtres n'ont plus d'état, elle quitte le
    /// registre (les autres sessions continuent).
    pub fn unregister(&self) {
        APPS.write().unwrap().retain(|a| a.id != self.id);
        registry_changed();
        self.forget_raw_target();
    }

    /// Ses fenêtres partent : les déplacements bruts n'y vont plus (la
    /// prochaine fenêtre activée les reprend).
    fn forget_raw_target(&self) {
        if self.window(RAW_TARGET.load(Ordering::Relaxed)).is_some() {
            RAW_TARGET.store(0, Ordering::Relaxed);
        }
    }

    /// Son inscription au registre des sessions du cœur (une fois la session
    /// du cœur démarrée).
    pub fn set_focus_id(&self, id: FocusId) {
        let _ = self.focus.set(id);
    }

    pub fn focus_id(&self) -> Option<FocusId> {
        self.focus.get().copied()
    }

    /// Le clavier et la souris vont à l'ordinateur (voir `keyboard_mouse`).
    pub fn keyboard_mouse(&self) -> bool {
        self.keyboard_mouse.load(Ordering::Relaxed)
    }

    /// Un invité reçoit ou perd le clavier et la souris : la souris relative
    /// est relâchée s'il la tenait (le mode de la souris est revu).
    pub fn set_keyboard_mouse(&self, on: bool) {
        // Avant la fenêtre de contrôle (départ de la session), rien à revoir.
        if self.keyboard_mouse.swap(on, Ordering::Relaxed) != on && self.control_hwnd() != 0 {
            self.post(WM_APP_MOUSE);
        }
    }

    /// Ce PC est un écran en plus ; sa première image est gardée pour l'ouverture.
    /// Rien ne part à l'ordinateur avant qu'elle se voie ([`Self::set_keyboard_mouse`]).
    pub fn set_as_display(&self) {
        self.as_display.store(true, Ordering::Relaxed);
        self.set_keyboard_mouse(false);
    }

    /// À sa création, la fenêtre de l'écran en plus garde sa première image.
    pub fn keep_first_image(&self) {
        if let Some(w) = self.primary_window() {
            w.shared.early.store(true, Ordering::Relaxed);
        }
    }

    /// La première image, gardée par [`Self::keep_first_image`].
    pub fn take_first_image(&self) -> Option<Vec<u8>> {
        self.primary_window().and_then(|w| w.shared.last_image.locked().take())
    }

    /// Un geste sur l'image d'un écran en plus : « Arrêter » se remontre. Deux fois par seconde au plus.
    fn stir(&self, win: &ScreenWin) {
        let now = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
        if now.saturating_sub(self.stirred.load(Ordering::Relaxed)) >= STIR_MS {
            self.stirred.store(now, Ordering::Relaxed);
            self.events.stirred(win.hwnd);
        }
    }

    /// « Ctrl agit comme ⌘ » : pour les chaînes d'entrées à venir et celle
    /// en cours (réglage changé en session).
    pub fn set_control_as_command(&self, on: bool) {
        self.control_as_command.store(on, Ordering::Relaxed);
        if let Some(input) = self.input() {
            input.set_control_as_command(on);
        }
    }

    /// « Mode immersif » : `fullscreen`, `always`, `never` (docs/link-ui.md).
    /// Le réglage « Mode immersif » de la session : `fullscreen`, `always`, `never`.
    pub fn immersive(&self) -> &'static str {
        match self.immersive.load(Ordering::Relaxed) {
            1 => "always",
            2 => "never",
            _ => "fullscreen",
        }
    }


    pub fn set_immersive(&self, mode: &str) {
        self.immersive.store(
            match mode {
                "always" => 1,
                "never" => 2,
                _ => 0,
            },
            Ordering::Relaxed,
        );
    }

    /// « Menu de session » : `bar` (la barre en haut, ouverte au bord haut)
    /// ou `button` (le « Bouton flottant ») ; tout de suite, en session aussi.
    pub fn set_menu(&self, mode: &str) {
        let button = mode == "button";
        if self.menu_button.swap(button, Ordering::Relaxed) != button {
            log::info!("[{}] menu de session : {}", self.host_name, if button { "bouton flottant" } else { "barre en haut" });
        }
        // Le trait du bord haut se montre ou s'efface, la pastille aussi.
        self.refresh_hints();
        if self.control_hwnd() != 0 {
            self.post(WM_APP_SIGNS);
        }
    }

    /// Le « Bouton flottant » et ses signes, tels que la page les a dessinés.
    pub fn set_face(&self, face: floating::Face) {
        *self.face.locked() = Arc::new(face);
        self.post(WM_APP_SIGNS);
    }

    /// La place gardée du « Bouton flottant » (au départ de la session).
    pub fn set_button_at(&self, at: Option<[f32; 2]>) {
        *self.button_at.locked() = at;
    }

    pub fn control_as_command(&self) -> bool {
        self.control_as_command.load(Ordering::Relaxed)
    }

    /// Fin demandée par l'utilisateur.
    pub fn user_ended(&self) -> bool {
        self.user_ended.load(Ordering::Relaxed)
    }

    /// Sa fenêtre principale s'est montrée au moins une fois.
    pub fn ever_shown(&self) -> bool {
        self.ever_shown.load(Ordering::Relaxed)
    }

    /// Une de ses fenêtres était au premier plan à sa fin.
    pub fn was_front(&self) -> bool {
        self.was_front.load(Ordering::Relaxed)
    }

    /// Un ordre à la fenêtre de contrôle de cette session (tout fil).
    pub fn post_command(&self, c: Command, arg: isize) {
        unsafe {
            let _ = PostMessageW(Some(self.control()), WM_APP_COMMAND, WPARAM(c as usize), LPARAM(arg));
        }
    }

    /// La fenêtre de session où la barre s'ouvre quand l'app la demande sans
    /// geste (« Statistiques » du menu de l'icône) : celle de cette session où
    /// est le pointeur, sinon sa dernière active, sinon son écran principal.
    pub fn bar_window(&self) -> isize {
        let mut p = POINT::default();
        if unsafe { GetCursorPos(&mut p) }.is_ok() {
            if let Some(w) = self.window_at(p) {
                return w.hwnd;
            }
        }
        let last = self.last_active.load(Ordering::Relaxed);
        if last != 0 && self.window(last).is_some() {
            return last;
        }
        self.primary_window().map_or(0, |w| w.hwnd)
    }

    /// Format demandé après un changement de profil (décodeur de secours).
    pub fn set_codec(&self, fourcc: u32) {
        self.link.codec.store(fourcc, Ordering::Relaxed);
    }

    /// La session est en plein écran (menu de l'icône : « Plein écran » coché).
    pub fn fullscreen_now(&self) -> bool {
        self.primary_window().is_some_and(|w| w.fullscreen_now.load(Ordering::Relaxed))
    }

    /// Écrans de la session (flux en cours) ; avec plusieurs, pas de « Plein
    /// écran » : les fenêtres y restent.
    /// Cette fenêtre donne sa taille à l'ordinateur : le réglage, et un seul écran.
    fn follows(&self, win: &ScreenWin) -> bool {
        self.follows.load(Ordering::Relaxed) && self.streams.load(Ordering::Relaxed) <= 1 && win.is_primary()
    }

    /// La taille de l'image, en pixels. Réduite, elle est vide : le cœur l'ignore.
    fn tell_window(&self, win: &ScreenWin) {
        if let Some(s) = self.session.get().filter(|_| self.follows(win)) {
            let (w, h) = client_size(win.hwnd());
            s.window_size(w, h);
        }
    }

    fn tell_full_screen(&self, on: bool) {
        if let Some(s) = self.session.get().filter(|_| self.follows.load(Ordering::Relaxed)) {
            s.window_full_screen(on);
        }
    }

    /// Ce que l'ordinateur réserve : la taille du plus grand écran branché, et l'échelle des textes de la fenêtre (de
    /// l'écran où elle va s'ouvrir, tant qu'elle n'existe pas). Redit quand les écrans changent ; la même demande ne
    /// repart pas.
    fn ask_follow(&self, session: &Session, win: Option<&ScreenWin>) {
        let monitors = crate::displays::enumerate();
        let Some(m) = monitors.iter().max_by_key(|m| i64::from(m.width) * i64::from(m.height)) else { return };
        let dpi = match win {
            Some(w) => unsafe { GetDpiForWindow(w.hwnd()) },
            None => {
                let home = crate::system::home_monitor_key();
                monitors.iter().find(|m| Some(&m.key) == home.as_ref()).unwrap_or(m).dpi
            }
        };
        let scale = if dpi >= 144 { 2 } else { 1 };
        log::info!("écran comme la fenêtre : {}×{} au plus, échelle {scale}", m.width, m.height);
        session.follow(Some(kybernow_core::console::FollowAsk { max_width: m.width as u32, max_height: m.height as u32, scale }));
    }

    /// « Comme la fenêtre » choisi ou quitté (docs/ecran-fenetre.md). Au départ, demandé avant que les fenêtres existent.
    pub fn follow_window(&self, session: &Session, on: bool) {
        self.follows.store(on, Ordering::Relaxed);
        if !on {
            return session.follow(None);
        }
        let win = self.primary_window();
        self.ask_follow(session, win.as_deref());
        // Pas encore montrée : l'image a déjà la taille où elle s'ouvrira.
        let shown = win.filter(|_| self.ever_shown.load(Ordering::Relaxed));
        session.window_full_screen(shown.as_ref().map_or(self.fullscreen, |w| w.is_fullscreen()));
        if let Some(w) = shown.filter(|w| !w.is_fullscreen()) {
            let (w, h) = client_size(w.hwnd());
            session.window_size(w, h);
        }
    }

    /// La taille de l'image, hors plein écran et fenêtre réduite.
    pub fn windowed_size(&self) -> Option<(u32, u32)> {
        let win = self.primary_window().filter(|w| !w.is_fullscreen())?;
        Some(client_size(win.hwnd())).filter(|(w, h)| *w > 0 && *h > 0)
    }

    pub fn stream_count(&self) -> usize {
        self.streams.load(Ordering::Relaxed)
    }

    /// La session du cœur (changement de profil).
    /// Les écrans de l'ordinateur, tels que le cœur les annonce.
    pub fn set_host_displays(&self, displays: Vec<(u32, u32, u32)>) {
        *self.host_displays.locked() = displays;
    }

    pub fn host_displays(&self) -> Vec<(u32, u32, u32)> {
        self.host_displays.locked().clone()
    }

    /// « Écrans » ou la définition ont changé en session : les écrans de ce PC, vus avec ces choix.
    pub fn set_spec(&self, spec: crate::displays::Spec) -> kybernow_core::screens::Screens {
        let mut layout = self.layout.locked();
        layout.spec = spec;
        layout.screens()
    }

    pub fn current_session(&self) -> Option<Arc<Session>> {
        self.session.get().cloned()
    }

    pub fn set_mouse_mode(&self, mode: MouseMode) {
        *self.mouse_mode.locked() = mode;
    }

    fn control(&self) -> HWND {
        HWND(self.control.load(Ordering::Relaxed) as *mut _)
    }

    pub fn control_hwnd(&self) -> isize {
        self.control.load(Ordering::Relaxed)
    }

    /// Un message à la fenêtre de contrôle (tout fil).
    pub fn post(&self, msg: u32) {
        unsafe {
            let _ = PostMessageW(Some(self.control()), msg, WPARAM(0), LPARAM(0));
        }
    }

    pub fn windows(&self) -> Vec<Arc<ScreenWin>> {
        self.windows.locked().clone()
    }

    fn window(&self, hwnd: isize) -> Option<Arc<ScreenWin>> {
        self.windows.locked().iter().find(|w| w.hwnd == hwnd).cloned()
    }

    fn window_by_key(&self, key: &str) -> Option<Arc<ScreenWin>> {
        self.windows.locked().iter().find(|w| w.key == key).cloned()
    }

    /// La fenêtre de l'écran principal de la session (la première à défaut).
    pub fn primary_window(&self) -> Option<Arc<ScreenWin>> {
        let windows = self.windows.locked();
        windows.iter().find(|w| w.is_primary()).or_else(|| windows.first()).cloned()
    }

    /// La fenêtre de session qui a le clavier (le premier plan de Windows).
    fn foreground(&self) -> Option<Arc<ScreenWin>> {
        let fg = unsafe { GetForegroundWindow() };
        if fg.0.is_null() { None } else { self.window(fg.0 as isize) }
    }

    /// L'app est au premier plan : une de ses fenêtres de session a le clavier.
    fn in_front(&self) -> bool {
        self.foreground().is_some()
    }

    /// La fenêtre montrée qui contient ce point de l'écran.
    fn window_at(&self, p: POINT) -> Option<Arc<ScreenWin>> {
        self.windows
            .lock()
            .unwrap()
            .iter()
            .find(|w| unsafe {
                let mut r = RECT::default();
                IsWindowVisible(w.hwnd()).as_bool() && GetWindowRect(w.hwnd(), &mut r).is_ok() && p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom
            })
            .cloned()
    }

    pub fn shown(&self) -> bool {
        self.windows.locked().iter().any(|w| w.shown.load(Ordering::Relaxed))
    }

    /// La barre de session peut s'ouvrir au pointeur : une session montrée
    /// (la ligne de commande n'a pas de barre), la souris du bureau (en souris
    /// des jeux, le pointeur est capturé), la barre pas déjà là, et pas de
    /// « Bouton flottant » (avec lui, le bord haut n'ouvre plus rien et son
    /// trait disparaît).
    fn edge_ready(&self) -> bool {
        !self.title_stats
            && !self.as_display.load(Ordering::Relaxed)
            && self.shown()
            && !self.relative()
            && !self.bar_visible.load(Ordering::Relaxed)
            && !self.menu_button.load(Ordering::Relaxed)
    }

    /// Le trait du bord haut se montre, sur chaque écran montré, quand le
    /// geste est possible et que l'app est au premier plan ; le fil de l'image
    /// de chaque écran le trace à sa prochaine image (ou dans les 100 ms si
    /// l'écran est fixe).
    fn refresh_hints(&self) {
        let ready = self.edge_ready() && self.windows().iter().any(|w| w.active.load(Ordering::Relaxed));
        for w in self.windows() {
            let on = ready && w.shown.load(Ordering::Relaxed) && w.pointer_moved.load(Ordering::Relaxed) != 0;
            let scale = if on { (dpi_scale(w.hwnd()) * 100.0).round() as u32 } else { 0 };
            w.shared.edge_hint.store(scale, Ordering::Relaxed);
        }
    }

    /// Chaîne d'entrées de l'image en cours.
    pub fn input(&self) -> Option<Arc<InputPipeline>> {
        self.input.locked().clone()
    }

    /// Nouvelle chaîne d'entrées (début ou relance de l'image), au mode de
    /// souris en cours ; rend la précédente, à arrêter.
    pub fn attach_input(&self, input: Arc<InputPipeline>) -> Option<Arc<InputPipeline>> {
        let mut current = self.input.locked();
        input.set_relative(self.relative());
        input.set_gamepad_captured(self.bar_pads.load(Ordering::Relaxed));
        current.replace(input)
    }

    /// La session du cœur, une fois donnée.
    pub fn core(&self) -> Option<Arc<Session>> {
        self.session.get().cloned()
    }

    /// Un bouton de la barre des tâches qui clignote, tant qu'on n'est pas revenu.
    pub fn call(&self) {
        if let Some(w) = self.primary_window() {
            flash(w.hwnd());
        }
    }

    /// Les manettes vont à la barre, ou de nouveau au jeu (rien ne reste tenu d'un côté ni de l'autre).
    fn hold_pads(&self, on: bool) {
        let current = self.input.locked();
        if self.bar_pads.swap(on, Ordering::Relaxed) != on
            && let Some(input) = current.as_ref()
        {
            input.set_gamepad_captured(on);
        }
    }

    /// Une de ses fenêtres a le premier plan.
    pub fn is_front(&self) -> bool {
        self.in_front()
    }

    /// La combinaison de la manette, ou une de ses touches pendant qu'elle pilote la barre.
    pub fn pad_combo(&self) {
        self.events.pad_combo(self.bar_window());
    }

    pub fn pad_key(&self, key: kybernow_core::input::PadKey) {
        self.events.pad_key(key);
    }

    /// Image arrêtée : plus de chaîne d'entrées ; rend celle qui était là, à arrêter.
    pub fn detach_input(&self) -> Option<Arc<InputPipeline>> {
        self.input.locked().take()
    }

    /// Souris relative (jeux) en ce moment.
    pub fn relative(&self) -> bool {
        self.relative.load(Ordering::Relaxed)
    }

    fn set_relative(&self, on: bool) {
        let current = self.input.locked();
        self.relative.store(on, Ordering::Relaxed);
        if let Some(input) = current.as_ref() {
            input.set_relative(on);
        }
        drop(current);
        self.refresh_hints();
        // Le « Bouton flottant » se cache en souris des jeux, revient avec celle du bureau.
        if self.control_hwnd() != 0 {
            self.post(WM_APP_SIGNS);
        }
    }

    /// L'ordinateur cache-t-il son pointeur, et depuis combien de temps le
    /// montre-t-il, sur tous les écrans : la règle du cœur
    /// (`PointerLayer::summary`, docs/multi-ecrans.md : un écran où le
    /// pointeur n'est jamais passé ne compte pas).
    fn pointer_summary(&self) -> (bool, Duration) {
        let windows = self.windows();
        let s = PointerLayer::summary(windows.iter().map(|w| w.pointer.as_ref()));
        (s.hidden, s.visible_for)
    }

    /// Les écrans de la session et leur position pour les entrées.
    pub fn targets(&self) -> Vec<ScreenTarget> {
        let mut out: Vec<ScreenTarget> = self
            .windows()
            .iter()
            .filter(|w| w.display_id.load(Ordering::Relaxed) != 0 || w.is_primary())
            .map(|w| ScreenTarget {
                screen: w.index(),
                display_id: w.display_id.load(Ordering::Relaxed),
                host_size: w.host_size(),
                pointer: Some(w.pointer.clone()),
            })
            .collect();
        out.sort_by_key(|t| t.screen);
        out
    }

    /// Écran principal pour les entrées : l'écran de l'ordinateur et sa taille.
    pub fn set_primary_display(&self, id: u32, size: (u32, u32)) {
        *self.primary_display.locked() = (id, size);
    }

    pub fn primary_display(&self) -> (u32, (u32, u32)) {
        *self.primary_display.locked()
    }

    /// La couche de pointeur de l'écran principal (celle que `InputPipeline`
    /// reçoit à sa création).
    pub fn primary_pointer(&self) -> Option<Arc<PointerLayer>> {
        self.primary_window().map(|w| w.pointer.clone())
    }

    /// Le gestionnaire des paquets d'image de l'écran `screen` du cœur : celui
    /// de sa fenêtre (d'ordinaire déjà là : le cœur a attendu `on_screens`).
    /// Fenêtre pas encore créée (fil des fenêtres en retard) : un gestionnaire
    /// d'attente, que la fenêtre prend en arrivant (`attach_late`) ; fenêtre
    /// qui n'a pas pu se créer : ses images sont jetées.
    pub fn video_for(&self, screen: usize) -> Arc<dyn PacketHandler> {
        let key = self.layout.locked().monitors.get(screen).map(|m| m.key.clone());
        let Some(key) = key else {
            log::warn!("image : l'écran {screen} n'est plus un écran de ce PC, ses images sont jetées");
            return Arc::new(Discard);
        };
        // Sous ce verrou : une fenêtre créée au même moment trouve le
        // gestionnaire d'attente (`attach_late` le prend après l'avoir créée).
        let mut late = self.late.locked();
        if let Some(w) = self.window_by_key(&key) {
            return w.video.clone();
        }
        if self.failed.locked().contains(&key) {
            log::warn!("image : la fenêtre de l'écran {key} n'a pas pu se créer, ses images sont jetées");
            return Arc::new(Discard);
        }
        log::warn!("image : pas encore de fenêtre pour l'écran {key}, ses images attendent qu'elle arrive");
        let feed = Arc::new(LateFeed::default());
        late.push((key, feed.clone()));
        feed
    }

    /// L'image s'est arrêtée : ses gestionnaires d'attente ne servent plus (le
    /// cœur redemande ceux de chaque écran au prochain démarrage).
    pub fn stream_stopped(&self) {
        self.late.locked().clear();
    }

    /// Les fenêtres créées après que le cœur a demandé leur gestionnaire
    /// prennent leurs paquets (le fil de l'image repart d'une image clé).
    fn attach_late(&self) {
        let mut late = self.late.locked();
        late.retain(|(key, feed)| match self.window_by_key(key) {
            Some(w) => {
                log::info!("image : la fenêtre de l'écran {key} est arrivée en retard, elle reçoit maintenant son image");
                feed.attach(w.video.clone());
                false
            }
            None => true,
        });
    }

    pub fn primary_video(&self) -> Arc<dyn PacketHandler> {
        match self.primary_window() {
            Some(w) => w.video.clone(),
            None => Arc::new(Discard),
        }
    }

    pub fn primary_hwnd(&self) -> u64 {
        self.primary_window().map_or(0, |w| w.hwnd as u64)
    }

    /// Les écrans de la session, dits par le cœur (à chaque démarrage de
    /// l'image) : les fenêtres suivent, sur leur fil ; rend quand c'est fait
    /// (le cœur demande ensuite le gestionnaire de chaque écran).
    pub fn screens_changed(&self, streams: &[StreamScreen], not_created: &[usize]) {
        *self.pending.locked() = Some(ScreenUpdate { streams: streams.to_vec(), not_created: not_created.to_vec() });
        let control = self.control();
        if control.0.is_null() {
            return;
        }
        let mut result = 0usize;
        let sent = unsafe {
            SendMessageTimeoutW(control, WM_APP_SCREENS, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 5000, Some(&mut result))
        };
        if sent.0 == 0 {
            log::warn!(
                "écrans : le fil des fenêtres n'a pas répondu en 5 s ; la session continue, les écrans sans fenêtre la prendront à son arrivée (et repartiront d'une image clé)"
            );
            // Windows peut ne pas remettre le message à un fil qu'il juge
            // bloqué : posé de nouveau, il passera dès que le fil répond (sans
            // effet si les écrans ont déjà été pris).
            unsafe {
                let _ = PostMessageW(Some(control), WM_APP_SCREENS, WPARAM(0), LPARAM(0));
            }
        }
    }

    /// Arrête les fils de l'image (fin de session) et garde la dernière image
    /// de l'écran principal.
    pub fn stop_video(&self) {
        let windows = self.windows();
        // Tous arrêtés d'abord, puis attendus ensemble (2 s en tout, plus 2 s
        // par écran l'un après l'autre).
        for w in &windows {
            w.video.stop();
        }
        let until = std::time::Instant::now() + Duration::from_secs(2);
        for w in &windows {
            w.video.stop_and_wait(until.saturating_duration_since(std::time::Instant::now()));
            self.keep_last_image(w);
        }
    }

    fn keep_last_image(&self, w: &ScreenWin) {
        if w.is_primary() {
            if let Some(img) = w.shared.last_image.locked().take() {
                *self.last_image.locked() = Some(img);
            }
        }
    }

    pub fn take_last_image(&self) -> Option<Vec<u8>> {
        self.last_image.locked().take()
    }

    /// « {nom} · KyberNow Link » ; en ligne de commande, suivi de l'étape ou
    /// des mesures (latence, définition, décodeur, images par seconde). Le
    /// même titre sur toutes les fenêtres.
    fn title(&self) -> String {
        let name = format!("{} · {}", self.host_name, crate::shell::DISPLAY_NAME);
        if !self.title_stats {
            return name;
        }
        let status = self.status.locked().clone();
        let detail = match status {
            None | Some(Status::Preparing) => t("window.preparing", &[]),
            // La Station redémarre en dernier recours : l'étape reste « Connexion ».
            Some(Status::Connecting | Status::StationRestarting) => t("window.connecting", &[]),
            Some(Status::FirstImages) => t("window.first_images", &[]),
            Some(Status::Streaming) => {
                let lat = self
                    .latency
                    .lock()
                    .unwrap()
                    .map(|l| {
                        let v = format!("{:.1} ms", l);
                        // Virgule décimale en français.
                        if crate::i18n::lang() == Lang::Fr { v.replace('.', ",") } else { v }
                    })
                    .unwrap_or_else(|| "— ms".into());
                let dec = self.primary_window().map(|w| w.shared.decoder.locked().clone()).unwrap_or_default();
                let (w, h) = self.primary_window().map(|w| w.host_size()).unwrap_or((0, 0));
                let fps = self.fps.locked().to_string();
                t(
                    "window.streaming",
                    &[("latency", &lat), ("width", &w.to_string()), ("height", &h.to_string()), ("decoder", &dec), ("fps", &fps)],
                )
            }
            Some(Status::Reconnecting { attempt, max }) => {
                t("window.reconnecting", &[("attempt", &attempt.to_string()), ("max", &max.to_string())])
            }
            Some(Status::Ending) => t("window.ending", &[]),
            Some(Status::Ended { .. }) => t("window.ended", &[]),
        };
        format!("{name} · {detail}")
    }
}

/// Identifiant d'une nouvelle session dans l'app.
pub fn new_app_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Enregistre les classes de fenêtre (une fois par processus).
fn register_classes() -> windows::core::Result<()> {
    static DONE: OnceLock<()> = OnceLock::new();
    if DONE.get().is_some() {
        return Ok(());
    }
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let (icon, small) = crate::shell::window_icons(instance.into());
        let screen = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(screen_proc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
            hIcon: icon,
            hIconSm: small,
            lpszClassName: w!("KyberNowSession"),
            ..Default::default()
        };
        RegisterClassExW(&screen);
        let control = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(control_proc),
            hInstance: instance.into(),
            lpszClassName: w!("KyberNowSessionControl"),
            ..Default::default()
        };
        RegisterClassExW(&control);
    }
    let _ = DONE.set(());
    Ok(())
}

/// La fenêtre de contrôle : invisible, elle reçoit ce qui concerne toute la
/// session. À créer avant le cœur (il lui envoie les écrans).
pub fn create_control(app: &App) -> windows::core::Result<()> {
    register_classes()?;
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("KyberNowSessionControl"),
            w!("KyberNow Link"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance.into()),
            None,
        )?;
        app.control.store(hwnd.0 as isize, Ordering::Relaxed);
    }
    Ok(())
}

/// Crée la fenêtre d'un écran, cachée, avec son rendu et son fil de l'image
/// (sur le fil des fenêtres : la chaîne d'échange parle à sa fenêtre depuis
/// le même fil). `at` : où la poser (sinon Windows choisit) ; `size` : sa taille
/// tant qu'elle n'est pas en plein écran.
pub fn create_screen(app: &Arc<App>, key: &str, primary: bool, at: Option<(i32, i32)>, size: (i32, i32)) -> Result<Arc<ScreenWin>, String> {
    register_classes().map_err(|e| e.to_string())?;
    let title = to_wide(&app.title());
    let hwnd = unsafe {
        let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
        let mut rect = RECT { left: 0, top: 0, right: size.0, bottom: size.1 };
        match at {
            // Le cadre à l'échelle de l'écran où elle se pose : la zone
            // cliente a la taille demandée (celle de l'écran de l'ordinateur
            // d'une session en fenêtre).
            Some(p) => {
                let (_, _, w, h) = crate::system::session_frame(size, p);
                rect = RECT { left: 0, top: 0, right: w, bottom: h };
            }
            None => {
                let _ = AdjustWindowRectEx(&mut rect, WS_OVERLAPPEDWINDOW, false, WINDOW_EX_STYLE(0));
            }
        }
        let (x, y) = at.unwrap_or((CW_USEDEFAULT, CW_USEDEFAULT));
        // Une seule entrée dans la barre des tâches et Alt+Tab : celle de
        // l'écran principal ; les autres fenêtres de la session n'en ont pas.
        let ex = if primary { WINDOW_EX_STYLE(0) } else { WS_EX_TOOLWINDOW };
        CreateWindowExW(
            ex,
            w!("KyberNowSession"),
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPEDWINDOW,
            x,
            y,
            rect.right - rect.left,
            rect.bottom - rect.top,
            None,
            None,
            Some(instance.into()),
            None,
        )
        .map_err(|e| e.to_string())?
    };
    let shared = Shared::new(app.link.clone(), primary);
    update_size(&shared, hwnd);
    // HDR : l'écran où elle s'ouvre (le cœur a reçu le même), et le flux s'il est déjà annoncé.
    let screen = app.layout.locked().find(key).map(|(_, m)| m.screen_hdr()).unwrap_or_default();
    *shared.screen_hdr.locked() = screen;
    shared.stream_hdr.store(app.stream_hdr.locked().iter().any(|k| k.eq_ignore_ascii_case(key)), Ordering::Relaxed);
    let renderer = match Renderer::new(&app.gpu.current(), hwnd, shared.client_size(), app.video.vsync) {
        Ok(r) => r,
        Err(e) => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            return Err(format!("rendu : {e}"));
        }
    };
    let video = match video::spawn(
        renderer,
        hwnd.0 as isize,
        app.gpu.clone(),
        VideoOptions { hardware: app.video.hardware, codec: app.video.codec },
        shared.clone(),
    ) {
        Ok(v) => v,
        Err(e) => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            return Err(e);
        }
    };
    // Déplacements bruts de la souris (mode jeu) : à une seule fenêtre de
    // tout le processus, la première ; elle est reprise par une autre si elle
    // disparaît, et par la session active à chaque activation (plusieurs
    // ordinateurs). Seulement une fois la fenêtre sûre de rester (rendu et
    // fil de l'image en place) : une fenêtre détruite ne les recevrait pas,
    // et la souris des jeux ne marcherait plus.
    if RAW_TARGET.load(Ordering::Relaxed) == 0 {
        register_raw_input(hwnd);
    }
    // Verrouillage de la session de Windows (`WM_WTSSESSION_CHANGE`).
    unsafe {
        let _ = windows::Win32::System::RemoteDesktop::WTSRegisterSessionNotification(hwnd, windows::Win32::System::RemoteDesktop::NOTIFY_FOR_THIS_SESSION);
    }
    let pointer = Arc::new(PointerLayer::new(app.clock.clone(), false));
    let weak_hwnd = hwnd.0 as isize;
    pointer.set_on_changed(move |_, _| unsafe {
        // Fil de kynput : la fenêtre redessine sur son fil.
        let _ = PostMessageW(Some(HWND(weak_hwnd as *mut _)), WM_APP_CURSOR, WPARAM(0), LPARAM(0));
    });
    let index = app.layout.locked().find(key).map_or(0, |(i, _)| i);
    let win = Arc::new(ScreenWin {
        hwnd: hwnd.0 as isize,
        key: key.to_string(),
        index: AtomicUsize::new(index),
        shared,
        video,
        pointer,
        display_id: AtomicU32::new(0),
        host_size: Mutex::new((1920, 1080)),
        primary: AtomicBool::new(primary),
        cursor: Mutex::new(CursorState::default()),
        saved_placement: Mutex::new(None),
        fullscreen_now: AtomicBool::new(false),
        shown: AtomicBool::new(false),
        active: AtomicBool::new(false),
        edge_armed: AtomicBool::new(false),
        pointer_moved: AtomicU64::new(0),
        edge_spent: AtomicBool::new(false),
        pen_hover: Mutex::new(None),
        pen_quiet: AtomicBool::new(false),
        last_monitor: AtomicIsize::new(0),
        reported_hdr: Mutex::new(screen),
    });
    app.windows.locked().push(win.clone());
    registry_changed();
    log::info!("fenêtre de session : écran {key}{}", if primary { " (principal)" } else { "" });
    Ok(win)
}

/// Consoles PlayStation (`ps_session.rs`) : souris capturée, les
/// déplacements bruts vont à la fenêtre de la partie, sans prendre la place
/// gardée pour les sessions d'ordinateur.
pub fn raw_input_to(hwnd: isize) {
    let rid = RAWINPUTDEVICE { usUsagePage: 0x01, usUsage: 0x02, dwFlags: RAWINPUTDEVICE_FLAGS(0), hwndTarget: HWND(hwnd as *mut _) };
    unsafe {
        let _ = RegisterRawInputDevices(&[rid], std::mem::size_of::<RAWINPUTDEVICE>() as u32);
    }
}

/// Souris rendue par la partie sur console : les déplacements bruts reviennent
/// à la fenêtre de session d'ordinateur qui les avait, sinon à personne.
pub fn raw_input_back() {
    let target = RAW_TARGET.load(Ordering::Relaxed);
    let rid = if target != 0 {
        RAWINPUTDEVICE { usUsagePage: 0x01, usUsage: 0x02, dwFlags: RAWINPUTDEVICE_FLAGS(0), hwndTarget: HWND(target as *mut _) }
    } else {
        RAWINPUTDEVICE { usUsagePage: 0x01, usUsage: 0x02, dwFlags: RIDEV_REMOVE, hwndTarget: HWND(std::ptr::null_mut()) }
    };
    unsafe {
        let _ = RegisterRawInputDevices(&[rid], std::mem::size_of::<RAWINPUTDEVICE>() as u32);
    }
}

/// Largeur de la barre de session en points (zone du bord haut où le pointeur l'ouvre).
pub fn bar_width_points() -> u32 {
    BAR_WIDTH.load(Ordering::Relaxed)
}

/// Déplacements bruts de la souris (mode jeu) vers cette fenêtre (sur son fil).
fn register_raw_input(hwnd: HWND) {
    let rid = RAWINPUTDEVICE { usUsagePage: 0x01, usUsage: 0x02, dwFlags: RAWINPUTDEVICE_FLAGS(0), hwndTarget: hwnd };
    unsafe {
        let _ = RegisterRawInputDevices(&[rid], std::mem::size_of::<RAWINPUTDEVICE>() as u32);
    }
    RAW_TARGET.store(hwnd.0 as isize, Ordering::Relaxed);
}

pub fn run_loop() {
    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Taille de la zone cliente d'une fenêtre, dite à son fil de l'image.
fn client_size(hwnd: HWND) -> (u32, u32) {
    let mut r = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut r);
    }
    ((r.right - r.left) as u32, (r.bottom - r.top) as u32)
}

fn update_size(shared: &Shared, hwnd: HWND) {
    let (w, h) = client_size(hwnd);
    shared.set_client_size(w, h);
}

fn update_client_size(app: &App, win: &ScreenWin) {
    update_size(&win.shared, win.hwnd());
    // Le fil de l'image redessine l'image en place à la nouvelle taille.
    win.video.resized();
    if app.relative() && app.foreground().is_some_and(|f| f.hwnd == win.hwnd) {
        clip_cursor(win.hwnd(), true);
    }
    // Un changement d'écran change l'échelle du trait du bord haut.
    app.refresh_hints();
    app.tell_window(win);
}

/// Met la fenêtre au premier plan. Windows le refuse à un fil qui n'a pas
/// reçu la dernière entrée (lancement par la barre des tâches, une
/// notification, un lien, un outil à distance) : le fil se rattache alors un
/// instant à celui de la fenêtre de premier plan, la manière admise de lui
/// passer la main. Sinon, la fenêtre clignote dans la barre des tâches.
fn bring_to_front(hwnd: HWND) -> bool {
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    unsafe {
        if SetForegroundWindow(hwnd).as_bool() && GetForegroundWindow() == hwnd {
            return true;
        }
        let fg = GetForegroundWindow();
        let fg_thread = if fg.0.is_null() { 0 } else { GetWindowThreadProcessId(fg, None) };
        let me = GetCurrentThreadId();
        let attached = fg_thread != 0 && fg_thread != me && AttachThreadInput(me, fg_thread, true).as_bool();
        let _ = BringWindowToTop(hwnd);
        let _ = SetForegroundWindow(hwnd);
        if attached {
            let _ = AttachThreadInput(me, fg_thread, false);
        }
        if GetForegroundWindow() == hwnd {
            return true;
        }
        flash(hwnd);
        false
    }
}

/// Le bouton de la barre des tâches clignote jusqu'à ce que la fenêtre passe devant.
fn flash(hwnd: HWND) {
    let info = FLASHWINFO { cbSize: std::mem::size_of::<FLASHWINFO>() as u32, hwnd, dwFlags: FLASHW_ALL | FLASHW_TIMERNOFG, uCount: 0, dwTimeout: 0 };
    unsafe {
        let _ = FlashWindowEx(&info);
    }
}

/// Plein écran sans bordure sur l'écran de la fenêtre, ou retour à la fenêtre.
/// `activate` : la fenêtre prend le clavier (pas pour les écrans qui
/// viennent après le principal : ils ne lui volent pas le premier plan).
fn set_fullscreen(win: &ScreenWin, on: bool, activate: bool) {
    let hwnd = win.hwnd();
    let mut saved = win.saved_placement.locked();
    unsafe {
        if on && saved.is_none() {
            let mut wp = WINDOWPLACEMENT {
                length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                ..Default::default()
            };
            let _ = GetWindowPlacement(hwnd, &mut wp);
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            *saved = Some((wp, style));
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let _ = GetMonitorInfoW(monitor, &mut mi);
            SetWindowLongPtrW(hwnd, GWL_STYLE, (WS_POPUP | WS_VISIBLE).0 as isize);
            let r = mi.rcMonitor;
            // Sans SWP_NOOWNERZORDER : passée devant, la fenêtre emmène ses
            // fenêtres possédées (« Bouton flottant », signes barre fermée), qui
            // restent au-dessus d'elle. Avec, elle passait devant elles : après
            // plein écran, fenêtre, puis plein écran de nouveau, la pastille
            // était cachée derrière l'image (retour du 03/12/2026).
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOP),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_FRAMECHANGED | if activate { SWP_SHOWWINDOW } else { SWP_SHOWWINDOW | SWP_NOACTIVATE },
            );
        } else if !on {
            if let Some((wp, style)) = saved.take() {
                SetWindowLongPtrW(hwnd, GWL_STYLE, style);
                let _ = SetWindowPlacement(hwnd, &wp);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
                );
            }
        }
    }
    win.fullscreen_now.store(saved.is_some(), Ordering::Relaxed);
}

/// Replace une fenêtre plein écran sur son écran (qui a changé de place ou de
/// taille).
fn refit(win: &ScreenWin, monitor: &Monitor) {
    if !win.is_fullscreen() {
        return;
    }
    unsafe {
        let _ = SetWindowPos(
            win.hwnd(),
            Some(HWND_TOP),
            monitor.x,
            monitor.y,
            monitor.width,
            monitor.height,
            // Ses fenêtres possédées passent devant avec elle (voir `set_fullscreen`).
            SWP_NOACTIVATE,
        );
    }
}

fn clip_cursor(hwnd: HWND, on: bool) {
    unsafe {
        if on {
            let mut r = RECT::default();
            let _ = GetClientRect(hwnd, &mut r);
            let mut tl = POINT { x: r.left, y: r.top };
            let mut br = POINT { x: r.right, y: r.bottom };
            let _ = ClientToScreen(hwnd, &mut tl);
            let _ = ClientToScreen(hwnd, &mut br);
            let _ = ClipCursor(Some(&RECT { left: tl.x, top: tl.y, right: br.x, bottom: br.y }));
        } else {
            let _ = ClipCursor(None);
        }
    }
}

/// Souris relative quand on la force, ou (Auto) quand un jeu est en plein
/// écran sur l'ordinateur et y cache son pointeur (règles du cœur : un
/// pointeur remontré moins de 0,6 s ne fait pas quitter le mode jeu, revu
/// 0,7 s après). Plusieurs écrans : le pointeur n'est caché que s'il l'est
/// sur tous ; la souris des jeux est retenue dans la fenêtre active.
fn apply_mouse_mode(app: &Arc<App>) {
    // Sans le clavier et la souris (invité d'un partage), toujours la souris du bureau.
    let mode = if app.keyboard_mouse() { *app.mouse_mode.locked() } else { MouseMode::Desktop };
    let (remote_hidden, visible_for) = app.pointer_summary();
    let current = app.relative();
    let relative = MOUSE_RULES.wants_relative(mode, app.game.load(Ordering::Relaxed), remote_hidden, visible_for, current);
    if mode == MouseMode::Auto && current && relative && !remote_hidden {
        // Pointeur remontré depuis peu : on reste en jeu, et on revoit à 0,7 s.
        let left = MouseModeRules::RECHECK_DELAY.saturating_sub(visible_for).max(Duration::from_millis(10));
        unsafe {
            SetTimer(Some(app.control()), TIMER_MOUSE, left.as_millis() as u32, None);
        }
    }
    if relative == current {
        return;
    }
    log::info!("souris : {}", if relative { "jeu (relative)" } else { "bureau" });
    app.set_relative(relative);
    let focused = app.foreground();
    if relative {
        for w in app.windows() {
            edge_cancel(&w);
        }
    }
    // Le pointeur retenu (ClipCursor) vaut pour tout Windows : une session qui
    // n'est pas au premier plan ne touche pas à celui d'une autre.
    match &focused {
        Some(w) => clip_cursor(w.hwnd(), relative),
        None if !relative && !any_in_front() => clip_cursor(HWND::default(), false),
        None => {}
    }
    if let Some(w) = &focused {
        unsafe {
            if relative {
                SetCursor(None);
            } else {
                let cur = w.cursor.locked().current;
                SetCursor(if cur != 0 { Some(HCURSOR(cur as *mut _)) } else { LoadCursorW(None, IDC_ARROW).ok() });
            }
        }
    }
    // Pointeur visible sur l'ordinateur (menus d'un jeu) : montré tout de suite.
    if relative {
        draw_game_pointer(app);
    }
}

/// Échelle de l'image : pixels de ce PC par pixel de l'ordinateur. Le
/// pointeur la suit, pour garder sa taille par rapport à l'image (bornée).
fn image_scale(win: &ScreenWin) -> f32 {
    let host = win.host_size();
    let r = video_rect(win.shared.client_size(), host);
    let s = (r.right - r.left) as f32 / host.0.max(1) as f32;
    if s.is_finite() { s.clamp(0.5, 3.0) } else { 1.0 }
}

/// Image du pointeur agrandie ou réduite (au plus proche : il reste net).
fn scaled(px: &[u32], w: u32, h: u32, scale: f32) -> (Vec<u32>, u32, u32) {
    if (scale - 1.0).abs() < 0.05 {
        return (px.to_vec(), w, h);
    }
    let (nw, nh) = (((w as f32 * scale).round() as u32).max(1), ((h as f32 * scale).round() as u32).max(1));
    let mut out = Vec::with_capacity((nw * nh) as usize);
    for y in 0..nh {
        let sy = ((y as f32 + 0.5) / scale) as u32;
        for x in 0..nw {
            let sx = ((x as f32 + 0.5) / scale) as u32;
            out.push(px[(sy.min(h - 1) * w + sx.min(w - 1)) as usize]);
        }
    }
    (out, nw, nh)
}

/// Construit un pointeur Windows depuis l'image ARVB de l'ordinateur (alpha
/// non prémultiplié, comme dans les pointeurs de Windows), à l'échelle de
/// l'image. Les formes vides ou entièrement transparentes sont déjà écartées
/// par le cœur.
fn make_cursor(shape: &Shape, scale: f32) -> Option<HCURSOR> {
    let (width, height) = (shape.width, shape.height);
    if width == 0 || height == 0 || shape.argb.len() < (width * height) as usize {
        return None;
    }
    let (px, w, h) = scaled(&shape.argb[..(width * height) as usize], width, height, scale);
    let (w, h) = (w as i32, h as i32);
    let k = w as f32 / width as f32;
    let (xhot, yhot) = (((shape.hot_x as f32) * k) as u32, ((shape.hot_y as f32) * k) as u32);
    unsafe {
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let hdc = GetDC(None);
        let mut bits = std::ptr::null_mut();
        let color = CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok();
        ReleaseDC(None, hdc);
        let color = color?;
        std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u32, (w * h) as usize);
        let mask = CreateBitmap(w, h, 1, 1, None);
        let info = ICONINFO {
            fIcon: false.into(),
            xHotspot: xhot,
            yHotspot: yhot,
            hbmMask: mask,
            hbmColor: color,
        };
        let icon = CreateIconIndirect(&info).ok();
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
        icon.map(|i| HCURSOR(i.0))
    }
}

/// Le pointeur de l'ordinateur a changé (`PointerLayer` de cet écran, fil de
/// kynput) : nouvelle forme ou nouvelle échelle de l'image, mode de la souris.
fn update_cursor(app: &Arc<App>, win: &Arc<ScreenWin>) {
    let pointer = win.pointer.state();
    if let Some(shape) = &pointer.shape {
        let scale = image_scale(win);
        let mut st = win.cursor.locked();
        // Le cœur ne livre une forme neuve que si elle a changé : les mêmes
        // pixels sont le même tableau.
        let same = st.built.as_ref().is_some_and(|(px, s)| Arc::ptr_eq(px, &shape.argb) && (scale - s).abs() <= 0.01);
        if !same && let Some(new) = make_cursor(shape, scale) {
            st.built = Some((shape.argb.clone(), scale));
            let old = std::mem::replace(&mut st.current, new.0 as isize);
            unsafe {
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                if WindowFromPoint(p) == win.hwnd() && (!app.relative() || !pointer.remote_hidden) {
                    SetCursor(Some(new));
                }
                if old != 0 {
                    let _ = DestroyCursor(HCURSOR(old as *mut _));
                }
            }
        }
    }
    apply_mouse_mode(app);
    draw_game_pointer(app);
}

/// Mode jeu (souris relative) avec un pointeur visible sur l'ordinateur
/// (menus d'un jeu) : le pointeur de ce PC le montre là où l'ordinateur
/// l'annonce, dans la fenêtre active. Sinon, caché.
fn draw_game_pointer(app: &App) {
    let Some(win) = app.foreground() else { return };
    if !app.relative() {
        return;
    }
    let pointer = win.pointer.state();
    let st = win.cursor.locked();
    unsafe {
        let shown = pointer.remote_position.filter(|_| !pointer.remote_hidden && st.current != 0);
        let Some((x, y)) = shown else {
            SetCursor(None);
            return;
        };
        let host = win.host_size();
        let r = video_rect(win.shared.client_size(), host);
        let (vw, vh) = (f64::from(r.right - r.left), f64::from(r.bottom - r.top));
        let mut p = POINT {
            x: r.left + (x * vw / f64::from(host.0.max(1))) as i32,
            y: r.top + (y * vh / f64::from(host.1.max(1))) as i32,
        };
        let _ = ClientToScreen(win.hwnd(), &mut p);
        let _ = SetCursorPos(p.x, p.y);
        SetCursor(Some(HCURSOR(st.current as *mut _)));
    }
}

/// Ctrl+Alt+Maj+M, ou la barre : souris des jeux ou du bureau, forcée.
fn toggle_mouse(app: &Arc<App>) {
    if !app.keyboard_mouse() || app.as_display.load(Ordering::Relaxed) {
        return;
    }
    app.set_mouse_mode(if app.relative() { MouseMode::Desktop } else { MouseMode::Game });
    apply_mouse_mode(app);
}

/// Menu de l'icône : Auto, souris du bureau ou des jeux.
fn set_mouse(app: &Arc<App>, mode: MouseMode) {
    if !app.keyboard_mouse() || app.as_display.load(Ordering::Relaxed) {
        return;
    }
    app.set_mouse_mode(mode);
    apply_mouse_mode(app);
}

/// Plein écran ou fenêtre, à un seul écran : celui de l'écran principal.
fn toggle_fullscreen(app: &Arc<App>) {
    if app.streams.load(Ordering::Relaxed) > 1 {
        // Plusieurs écrans : les fenêtres restent en plein écran (pour
        // travailler dans une fenêtre, « Cet écran »).
        return;
    }
    let Some(win) = app.primary_window() else { return };
    let full = win.saved_placement.locked().is_some();
    // Plein écran : l'ordinateur garde sa taille. Dit avant de grandir, et après être revenu.
    if !full {
        app.tell_full_screen(true);
    }
    set_fullscreen(&win, !full, true);
    if full {
        app.tell_full_screen(false);
        app.tell_window(&win);
    }
}

fn shortcut_held() -> bool {
    unsafe {
        GetKeyState(VK_CONTROL.0 as i32) < 0 && GetKeyState(VK_MENU.0 as i32) < 0 && GetKeyState(VK_SHIFT.0 as i32) < 0
    }
}

/// Fin de session demandée par l'utilisateur (« Se déconnecter » de la barre
/// ou du menu de l'icône, « Annuler » de la connexion, fermeture d'une
/// fenêtre, Ctrl+Alt+Maj+D, « Quitter ») : seule cette session s'arrête, sans
/// notification de fin. De n'importe quel fil : l'app l'appelle directement
/// (`SessionHost::end`), sans attendre le fil des fenêtres, qui peut être
/// occupé. `why` : d'où vient la demande (journal).
pub fn user_close(app: &Arc<App>, why: &str) {
    log::info!("[{}] fin demandée : {why}", app.host_name);
    app.user_ended.store(true, Ordering::Relaxed);
    request_close(app);
}

/// Fin de session demandée (n'importe quelle fenêtre, la barre, l'icône ; de
/// n'importe quel fil) : le cœur la reçoit tout de suite (`Session::stop`, un
/// message sur son canal, lu même pendant la mise en route) ; sa fin ferme
/// les fenêtres. Avant le départ du cœur, le fil des fenêtres les ferme lui-même
/// (`Command::Close`), et `App::session_ready` transmet la fin au cœur.
fn request_close(app: &Arc<App>) {
    if app.closing.swap(true, Ordering::SeqCst) {
        if app.held.swap(false, Ordering::AcqRel) {
            app.events.unanswered();
        }
        log::info!("[{}] fin déjà en cours", app.host_name);
        return;
    }
    // Avec `session_ready` : l'un des deux voit toujours l'autre.
    std::sync::atomic::fence(Ordering::SeqCst);
    match app.session.get() {
        Some(s) => s.stop(),
        None if !app.control().0.is_null() => app.post_command(Command::Close, 0),
        None => log::info!("[{}] fin demandée avant ses fenêtres : transmise au départ du cœur", app.host_name),
    }
}

impl App {
    /// La session s'est montrée, et n'est plus voilée.
    fn shown_once(&self) -> bool {
        self.ever_shown.load(Ordering::Relaxed)
    }

    /// L'accueil a peint la dernière image (n'importe quel fil).
    pub fn dismiss(&self) {
        self.dismissed.store(true, Ordering::Release);
    }

    /// La session ne finit pas : ses fenêtres disparaissent tout de suite, même si leur fil ne répond plus (Windows
    /// cesse de les composer, sans rien demander à ce fil) ; elles se ferment vraiment quand il revient.
    pub fn vanish(&self) {
        self.held.store(false, Ordering::Release);
        self.dismiss();
        for w in self.windows() {
            cloak(w.hwnd(), true);
        }
        self.post_command(Command::Close, 0);
    }

    /// Une question attend sur la dernière image (`true`), ou sa réponse est là : l'accueil a de nouveau 700 ms.
    pub fn hold(&self, on: bool) {
        self.held.store(on, Ordering::Release);
    }

    /// À la toute fin, sur le fil des fenêtres : la fenêtre gardée part dès que l'accueil est prêt, au plus tard
    /// après 700 ms. Ses messages passent pendant ce temps.
    pub fn let_go(&self) {
        let Some(win) = self.primary_window().filter(|_| self.shown_once() && self.events.keeps_image()) else { return };
        let limit = Duration::from_millis(700);
        let mut until = std::time::Instant::now() + limit;
        while !self.dismissed.load(Ordering::Acquire) && std::time::Instant::now() < until {
            let held = self.held.load(Ordering::Acquire);
            if held {
                until = std::time::Instant::now() + limit;
                // Réduite depuis la barre des tâches : plus de question à l'écran, l'accueil prend la suite.
                if unsafe { IsIconic(win.hwnd()) }.as_bool() {
                    self.held.store(false, Ordering::Release);
                    self.events.unanswered();
                }
            }
            let mut msg = MSG::default();
            unsafe {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&msg);
                }
            }
            std::thread::sleep(Duration::from_millis(if held { 16 } else { 4 }));
        }
        close_window(&win);
        *win.shared.chain.locked() = None;
    }

    /// La session du cœur vient d'être donnée (`host::run`) : une fin demandée
    /// avant lui est transmise maintenant ; `asked` : l'app l'avait demandée
    /// avant que les fenêtres de la session existent (`SessionHost::end`).
    pub fn session_ready(&self, asked: bool) {
        if asked {
            self.user_ended.store(true, Ordering::Relaxed);
            self.closing.store(true, Ordering::SeqCst);
        }
        std::sync::atomic::fence(Ordering::SeqCst);
        if self.closing.load(Ordering::SeqCst)
            && let Some(s) = self.session.get()
        {
            log::info!("[{}] fin demandée pendant la mise en place : transmise au cœur", self.host_name);
            s.stop();
        }
    }
}

/// Toutes les fenêtres ferment, la boucle de messages s'arrête. `why` : la
/// raison (journal).
/// `forced` : le cœur ne finit pas, l'accueil n'attendra pas : aucune fenêtre ne reste, dernière image comprise.
fn quit(app: &Arc<App>, why: &str, forced: bool) {
    log::info!("[{}] fenêtres de la session fermées : {why}", app.host_name);
    // Avant que ses fenêtres partent (une autre session prendrait la place).
    app.was_front.store(app.in_front(), Ordering::Relaxed);
    app.forget_raw_target();
    if app.relative() && app.foreground().is_some() {
        clip_cursor(HWND::default(), false);
    }
    // Comme `remove_window`, mais les fenêtres restent au registre de la
    // session : `stop_video` y prend encore la dernière image.
    // L'écran principal reste avec sa dernière image, le temps que l'accueil la montre à son tour
    // (`App::let_go`) : ni bureau ni noir entre les deux.
    let keep = !forced && app.shown_once() && app.events.keeps_image();
    for w in app.windows() {
        if keep && w.is_primary() {
            edge_cancel(&w);
        } else {
            close_window(&w);
        }
    }
    unsafe {
        let _ = KillTimer(Some(app.control()), TIMER_REVEAL);
        let _ = KillTimer(Some(app.control()), TIMER_MOUSE);
        let _ = KillTimer(Some(app.control()), TIMER_DISPLAYS);
        PostQuitMessage(0);
    }
}

/// Le point (pixels de la zone cliente) est contre le bord haut de la fenêtre,
/// à 2 points au plus, dans la zone centrée de la largeur de la barre de
/// session : l'endroit que signale le trait.
fn in_edge_zone(win: &ScreenWin, x: i32, y: i32) -> bool {
    let scale = dpi_scale(win.hwnd());
    let width = win.shared.client_size().0 as i32;
    let half = ((BAR_WIDTH.load(Ordering::Relaxed) as f32 * scale / 2.0).round() as i32).min(width / 2);
    (0..=(EDGE_SLACK_POINTS * scale).round() as i32).contains(&y) && (x - width / 2).abs() <= half
}

/// Le pointeur est, en ce moment, sur la fenêtre de cet écran et dans la zone
/// du bord haut.
fn cursor_in_edge_zone(win: &ScreenWin) -> bool {
    unsafe {
        let mut p = POINT::default();
        if GetCursorPos(&mut p).is_err() || WindowFromPoint(p) != win.hwnd() {
            return false;
        }
        let _ = ScreenToClient(win.hwnd(), &mut p);
        in_edge_zone(win, p.x, p.y)
    }
}

/// Un bouton de la souris enfoncé : un clic au bord haut va à l'ordinateur (un
/// onglet), et la barre ne s'ouvre plus avant que le pointeur ait quitté la zone.
fn edge_click(win: &ScreenWin, lparam: LPARAM) {
    let x = (lparam.0 & 0xFFFF) as i16 as i32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
    if in_edge_zone(win, x, y) {
        win.edge_spent.store(true, Ordering::Relaxed);
        edge_cancel(win);
    }
}

/// Le pointeur ne reste plus contre le bord haut : plus d'attente.
fn edge_cancel(win: &ScreenWin) {
    if win.edge_armed.swap(false, Ordering::Relaxed) {
        unsafe {
            let _ = KillTimer(Some(win.hwnd()), TIMER_EDGE);
        }
    }
}

/// Mouvement du pointeur sur la fenêtre d'un écran : arrivé dans la zone du
/// bord haut (app au premier plan, souris du bureau, aucun bouton enfoncé :
/// un glisser vers le haut ne l'ouvre pas), il lance une attente de 0,6 s ;
/// sorti de la zone, il l'annule. Un pointeur immobile n'envoie plus rien :
/// c'est la minuterie qui décide (`edge_fired`). Après un clic au bord
/// ([`edge_click`]), rien jusqu'à ce que le pointeur ait quitté la zone.
fn edge_pointer(app: &App, win: &ScreenWin, wparam: WPARAM, lparam: LPARAM) {
    if app.as_display.load(Ordering::Relaxed) {
        // Chaque toucher va à l'ordinateur : au doigt, c'est le bord haut qui rappelle « Arrêter ».
        if !mouse_from_touch() {
            app.stir(win);
        }
        return;
    }
    hint_moved(app, win);
    let x = (lparam.0 & 0xFFFF) as i16 as i32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
    let in_zone = in_edge_zone(win, x, y);
    if !in_zone {
        win.edge_spent.store(false, Ordering::Relaxed);
    }
    let on = wparam.0 & MK_BUTTONS == 0 && app.edge_ready() && in_zone && app.in_front() && !win.edge_spent.load(Ordering::Relaxed);
    if !on {
        edge_cancel(win);
    } else if !win.edge_armed.swap(true, Ordering::Relaxed) {
        // Les petits mouvements dans la zone ne relancent pas l'attente.
        unsafe {
            SetTimer(Some(win.hwnd()), TIMER_EDGE, EDGE_DWELL_MS, None);
        }
    }
}

/// Le pointeur bouge : le trait du bord haut se montre, le temps du geste.
fn hint_moved(app: &App, win: &ScreenWin) {
    if app.menu_button.load(Ordering::Relaxed) {
        let mut p = POINT::default();
        if unsafe { GetCursorPos(&mut p) }.is_ok() {
            BUTTONS.with(|all| {
                if let Some(b) = all.borrow().get(&app.id) {
                    b.approach(p);
                }
            });
        }
        return;
    }
    let now = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() }.max(1);
    if win.pointer_moved.swap(now, Ordering::Relaxed) == 0 {
        app.refresh_hints();
        // Un écran fixe : le trait n'attend pas l'image suivante.
        win.video.resized();
        unsafe {
            SetTimer(Some(win.hwnd()), TIMER_HINT, HINT_MS, None);
        }
    }
}

/// Le pointeur s'est posé : le trait s'efface ; il a bougé entre-temps : le temps qui reste.
fn hint_rest(app: &App, win: &ScreenWin) {
    let now = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
    let still = now.saturating_sub(win.pointer_moved.load(Ordering::Relaxed));
    unsafe {
        if still < u64::from(HINT_MS) {
            SetTimer(Some(win.hwnd()), TIMER_HINT, HINT_MS - still as u32, None);
            return;
        }
        let _ = KillTimer(Some(win.hwnd()), TIMER_HINT);
    }
    win.pointer_moved.store(0, Ordering::Relaxed);
    app.refresh_hints();
    win.video.resized();
}

/// Un bouton de la souris est tenu (une fenêtre de l'ordinateur glissée contre
/// le bord haut, par exemple).
fn mouse_button_held() -> bool {
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON, VK_XBUTTON1, VK_XBUTTON2]
        .iter()
        .any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
}

/// 0,6 s contre le bord haut : la barre s'ouvre si tout tient encore (le
/// pointeur dans la zone et sur cet écran, app au premier plan, souris du
/// bureau, aucun bouton tenu), sur l'écran où le geste a lieu ; la fenêtre où
/// elle s'ouvre devient la fenêtre active (le clavier y va, la barre s'y pose).
fn edge_fired(app: &App, win: &ScreenWin) {
    edge_cancel(win);
    if app.edge_ready() && app.in_front() && !mouse_button_held() && (cursor_in_edge_zone(win) || pen_in_edge_zone(win)) {
        unsafe {
            // Une autre fenêtre de la même app : Windows l'accepte.
            let _ = SetForegroundWindow(win.hwnd());
        }
        app.events.top_edge(win.hwnd);
    }
}

/// Position de la souris sur ce PC, vers l'ordinateur : l'écran de
/// l'ordinateur de la fenêtre sous le pointeur. Pendant un glisser (bouton
/// tenu, souris capturée par la fenêtre du clic), les mouvements arrivent à
/// la fenêtre du clic même au-dessus d'une autre : l'écran qui est vraiment
/// sous le pointeur compte.
fn mouse_position(app: &App, win: &Arc<ScreenWin>, lparam: LPARAM) {
    // Plusieurs ordinateurs : sur la fenêtre d'une session inactive, rien ne
    // part (la chaîne d'entrées du cœur l'arrête, `Session::set_active`).
    if app.relative() || !app.keyboard_mouse() {
        return;
    }
    let Some(input) = app.input() else { return };
    let x = (lparam.0 & 0xFFFF) as i16 as i32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
    let mut p = POINT { x, y };
    unsafe {
        let _ = ClientToScreen(win.hwnd(), &mut p);
    }
    let (target, _, hx, hy) = host_point(app, win, p);
    input.mouse_on(target.index(), hx, hy);
}

/// Un point de ce PC (coordonnées de l'écran) vers l'ordinateur : la fenêtre
/// qui est vraiment dessous (celle de `win` si aucune), le point dans cette
/// fenêtre et en pixels de son écran de l'ordinateur.
fn host_point(app: &App, win: &Arc<ScreenWin>, screen: POINT) -> (Arc<ScreenWin>, POINT, i16, i16) {
    let target = app.window_at(screen).unwrap_or_else(|| win.clone());
    let mut p = screen;
    unsafe {
        let _ = ScreenToClient(target.hwnd(), &mut p);
    }
    let host = target.host_size();
    let r = video_rect(target.shared.client_size(), host);
    let (vw, vh) = ((r.right - r.left).max(1), (r.bottom - r.top).max(1));
    let hx = ((p.x - r.left) as i64 * host.0 as i64 / vw as i64).clamp(0, host.0 as i64 - 1);
    let hy = ((p.y - r.top) as i64 * host.1 as i64 / vh as i64).clamp(0, host.1 as i64 - 1);
    (target, p, hx.min(i16::MAX as i64) as i16, hy.min(i16::MAX as i64) as i16)
}

/// Le dernier message de stylet est parti en stylet : les messages de souris
/// que Windows tire du stylet ne repartent pas (docs/stylet.md).
static PEN_AS_PEN: AtomicBool = AtomicBool::new(false);

/// `WM_TABLET_QUERYSYSTEMGESTURESTATUS` (tpcshrd.h), hors de la partie de
/// `windows` qu'on lie.
const WM_TABLET_QUERYSYSTEMGESTURESTATUS: u32 = 0x02CC;

/// Ce message de souris vient du stylet (signature `MI_WP_SIGNATURE` de
/// `GetMessageExtraInfo`, sans le bit 0x80 du toucher) pendant que le stylet
/// part en stylet.
fn mouse_from_pen() -> bool {
    PEN_AS_PEN.load(Ordering::Relaxed) && unsafe { GetMessageExtraInfo().0 as u32 & 0xFFFF_FF80 } == 0xFF51_5700
}

/// Ce message de souris vient d'un doigt.
fn mouse_from_touch() -> bool {
    let from = unsafe { GetMessageExtraInfo().0 as u32 };
    from & 0xFFFF_FF80 == 0xFF51_5780
}

/// `WM_POINTER*` : un stylet part en stylet (pression, inclinaison, rotation,
/// gomme, bouton, survol) quand l'ordinateur l'a annoncé et en souris du
/// bureau. Rend `false` pour tout autre pointeur (toucher), face à une
/// Station d'avant, en souris des jeux ou pour un invité sans le clavier et la
/// souris : `DefWindowProc` en fait alors la souris, comme avant.
fn pen_message(app: &App, win: &Arc<ScreenWin>, msg: u32, wparam: WPARAM) -> bool {
    let id = (wparam.0 & 0xFFFF) as u32;
    let mut kind = POINTER_INPUT_TYPE::default();
    if unsafe { GetPointerType(id, &mut kind) }.is_err() || kind != PT_PEN {
        return false;
    }
    let as_pen = pen_send(app, win, msg, id);
    PEN_AS_PEN.store(as_pen, Ordering::Relaxed);
    as_pen
}

fn pen_send(app: &App, win: &Arc<ScreenWin>, msg: u32, id: u32) -> bool {
    let Some(input) = app.input() else { return false };
    if !app.keyboard_mouse() {
        return false;
    }
    if !input.pen_available() {
        // Le stylet part en souris (« Stylet : Souris », souris des jeux,
        // Station d'avant) : le cœur note seulement qu'un stylet a servi, pour
        // la ligne « Stylet » de la barre ; rien ne part (`pen_on` rend faux
        // sans rien envoyer tant que le stylet n'est pas disponible).
        let seen = PenInput { in_range: true, ..Default::default() };
        let _ = input.pen_on(None, 0, 0, &seen);
        return false;
    }
    let mut info = POINTER_PEN_INFO::default();
    if unsafe { GetPointerPenInfo(id, &mut info) }.is_err() {
        return false;
    }
    // Windows regroupe les mouvements entre deux messages : tous partent, du
    // plus ancien au plus récent (le trait suit le stylet, pas la cadence des
    // messages).
    // Tableau fixe sur la pile : rien n'est alloué par message du stylet.
    let mut history = [POINTER_PEN_INFO::default(); 64];
    history[0] = info;
    let mut len = 1usize;
    let count = info.pointerInfo.historyCount;
    if msg == WM_POINTERUPDATE && count > 1 {
        let mut n = count.min(64);
        if unsafe { GetPointerPenInfoHistory(id, &mut n, Some(history.as_mut_ptr())) }.is_ok() && n > 0 {
            len = n as usize;
            history[..len].reverse();
        } else {
            history[0] = info;
            len = 1;
        }
    }
    let states = &history[..len];
    let leaving = msg == WM_POINTERLEAVE || msg == WM_POINTERCAPTURECHANGED;
    if !win.pen_quiet.swap(true, Ordering::Relaxed) {
        quiet_pen_gestures(win.hwnd());
    }
    let mut sent = true;
    for state in states {
        let pen = pen_input(state, leaving);
        let (target, client, hx, hy) = host_point(app, win, state.pointerInfo.ptPixelLocation);
        sent = input.pen_on(Some(target.index()), hx, hy, &pen);
        // La barre au pointeur s'ouvre aussi au survol contre le bord haut.
        *target.pen_hover.locked() = (pen.in_range && !pen.contact).then_some((client.x, client.y));
        if target.hwnd != win.hwnd {
            *win.pen_hover.locked() = None;
        }
        let buttons = if pen.contact { 0x01 } else { 0 };
        if pen.in_range {
            edge_pointer(app, &target, WPARAM(buttons), LPARAM(((client.y as u16 as isize) << 16) | (client.x as u16 as isize)));
        } else {
            edge_cancel(&target);
        }
    }
    sent
}

/// Un état du stylet de Windows au format du cœur : pression 0-1024,
/// inclinaison et rotation quand le stylet les donne, gomme (`INVERTED` près
/// de la surface, `ERASER` en contact), bouton du stylet.
fn pen_input(info: &POINTER_PEN_INFO, leaving: bool) -> PenInput {
    let flags = info.pointerInfo.pointerFlags;
    let canceled = flags.0 & POINTER_FLAG_CANCELED.0 != 0;
    let in_range = !leaving && !canceled && flags.0 & (POINTER_FLAG_INRANGE.0 | POINTER_FLAG_INCONTACT.0) != 0;
    let contact = in_range && flags.0 & POINTER_FLAG_INCONTACT.0 != 0;
    let pressure = if info.penMask & PEN_MASK_PRESSURE != 0 {
        info.pressure.min(1024) as f32 / 1024.0
    } else if contact {
        // Stylet sans pression : à moitié, comme les Pointer Events.
        0.5
    } else {
        0.0
    };
    let tilt = (info.penMask & (PEN_MASK_TILT_X | PEN_MASK_TILT_Y) != 0).then_some((info.tiltX as f32, info.tiltY as f32));
    let rotation = (info.penMask & PEN_MASK_ROTATION != 0).then_some(info.rotation as f32);
    PenInput {
        in_range,
        contact,
        pressure,
        tilt,
        rotation,
        eraser: info.penFlags & (PEN_FLAG_ERASER | PEN_FLAG_INVERTED) != 0,
        barrel: info.penFlags & PEN_FLAG_BARREL != 0,
    }
}

/// Plus de gestes de Windows Ink sur la fenêtre (ondes au toucher, appui long
/// qui fait un clic droit, double toucher) : c'est l'ordinateur qui reçoit le
/// stylet. Seulement quand il part en stylet : face à une Station d'avant,
/// l'appui long reste le clic droit de Windows, comme avant.
fn quiet_pen_gestures(hwnd: HWND) {
    let off: i32 = 0;
    for feedback in [
        FEEDBACK_PEN_BARRELVISUALIZATION,
        FEEDBACK_PEN_TAP,
        FEEDBACK_PEN_DOUBLETAP,
        FEEDBACK_PEN_PRESSANDHOLD,
        FEEDBACK_PEN_RIGHTTAP,
    ] {
        unsafe {
            let _ = SetWindowFeedbackSetting(hwnd, feedback, 0, std::mem::size_of::<i32>() as u32, Some(&off as *const i32 as *const _));
        }
    }
}

/// Bits de `SM_DIGITIZER` (`NID_INTEGRATED_PEN`, `NID_EXTERNAL_PEN`) : un
/// stylet intégré (Surface, écran à stylet) ou externe (tablette graphique
/// dont le pilote passe par Windows Ink).
const DIGITIZER_PENS: i32 = 0x04 | 0x08;

/// Ce PC a un stylet, d'après Windows (`GetSystemMetrics(SM_DIGITIZER)`) :
/// la ligne « Stylet » de la barre se montre alors dès le début de la session,
/// pas seulement après un premier passage du stylet (docs/link-ui.md,
/// « Stylet »). Une tablette dont le pilote a « Windows Ink » décoché n'y est
/// pas : elle n'envoie que la souris.
pub fn device_has_pen() -> bool {
    unsafe { GetSystemMetrics(SM_DIGITIZER) & DIGITIZER_PENS != 0 }
}

/// Le stylet survole la zone du bord haut de cette fenêtre.
fn pen_in_edge_zone(win: &ScreenWin) -> bool {
    let at = *win.pen_hover.locked();
    at.is_some_and(|(x, y)| in_edge_zone(win, x, y))
}

fn mouse_button(app: &App, hwnd: HWND, button: MouseButtonType, pressed: bool) {
    // Un invité sans le clavier et la souris : la souris reste celle du bureau
    // (ni capturée par la fenêtre, ni envoyée à l'ordinateur) ; une capture prise
    // avant le retrait des droits est quand même rendue au relâchement.
    if !app.keyboard_mouse() {
        if !pressed {
            unsafe {
                let _ = ReleaseCapture();
            }
        }
        return;
    }
    unsafe {
        if pressed {
            SetCapture(hwnd);
        } else {
            let _ = ReleaseCapture();
        }
    }
    let Some(input) = app.input() else { return };
    // Relâchement d'un bouton dont l'appui n'est pas parti : rien. Un clic
    // sur la fenêtre d'une session inactive l'active d'abord (WM_ACTIVATE
    // vient avant le bouton) : il part à son ordinateur.
    if !pressed && !input.held().locked().mouse_buttons().contains(&button) {
        return;
    }
    if pressed {
        press_held_modifiers(&input);
    }
    input.mouse_button(button, pressed);
}

thread_local! {
    /// Dernière position (pixels) d'une souris absolue (VM, Bureau à distance,
    /// tablette) en mode relatif : les écarts se calculent depuis elle.
    static LAST_ABSOLUTE: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
}

/// Au plus ce nombre de `WM_INPUT` déjà en file lus d'un coup.
const RAW_BATCH: usize = 64;

/// Déplacement brut de la souris (mode relatif). Une souris à 4-8 kHz donne
/// autant de `WM_INPUT` : ceux déjà en file sont lus d'un coup et leurs écarts
/// cumulés, un seul envoi.
fn raw_input(app: &App, hwnd: HWND, lparam: LPARAM) {
    if !app.relative() || !app.keyboard_mouse() {
        return;
    }
    let Some(input) = app.input() else { return };
    let (mut dx, mut dy) = raw_delta(lparam);
    unsafe {
        let mut msg = MSG::default();
        for _ in 0..RAW_BATCH {
            if !PeekMessageW(&mut msg, Some(hwnd), WM_INPUT, WM_INPUT, PM_REMOVE).as_bool() {
                break;
            }
            let (x, y) = raw_delta(msg.lParam);
            dx += x as i64;
            dy += y as i64;
            // Le système libère les données de ce message.
            DefWindowProcW(hwnd, WM_INPUT, msg.wParam, msg.lParam);
        }
    }
    for (x, y) in crate::mouse::split_motion(dx, dy) {
        input.mouse_move(x, y);
    }
}

/// L'écart d'un `WM_INPUT` de souris, en pixels.
fn raw_delta(lparam: LPARAM) -> (i64, i64) {
    unsafe {
        let mut raw = RAWINPUT::default();
        let mut size = std::mem::size_of::<RAWINPUT>() as u32;
        let n = GetRawInputData(
            HRAWINPUT(lparam.0 as *mut _),
            RID_INPUT,
            Some(&mut raw as *mut _ as *mut _),
            &mut size,
            std::mem::size_of::<RAWINPUTHEADER>() as u32,
        );
        if n == u32::MAX || raw.header.dwType != RIM_TYPEMOUSE.0 {
            return (0, 0);
        }
        let m = raw.data.mouse;
        if (m.usFlags.0 & MOUSE_MOVE_ABSOLUTE.0) == 0 {
            LAST_ABSOLUTE.with(|l| l.set(None));
            return (m.lLastX as i64, m.lLastY as i64);
        }
        // Souris absolue (0-65535 sur le bureau virtuel ou l'écran principal) :
        // l'écart depuis la position précédente, sinon le pointeur ne bougerait
        // plus dès qu'un jeu le cache.
        let virtual_desktop = (m.usFlags.0 & MOUSE_VIRTUAL_DESKTOP.0) != 0;
        let (w, h) = if virtual_desktop {
            (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN))
        } else {
            (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
        };
        let now = crate::mouse::absolute_to_pixels(m.lLastX, m.lLastY, w, h);
        let last = LAST_ABSOLUTE.with(|l| l.replace(Some(now)));
        crate::mouse::absolute_delta(last, now)
    }
}


/// Toutes les fenêtres de la session réduites : l'image n'est plus regardée
/// (TRANS-40, docs/link-ui.md « Image qui n'est plus regardée ») ; le cœur
/// plafonne le débit à celui d'un ordinateur (`background_bitrate`, 20 Mbit/s,
/// comme sur Mac et Linux) et sait l'image figée (la veille « aucune image »
/// attend) ; une fenêtre rouverte rend les deux. Les Statistiques le disent
/// (« fenêtre cachée »).
fn follow_minimized(app: &App) {
    let windows = app.windows();
    let hidden = !windows.is_empty() && windows.iter().all(|w| unsafe { IsIconic(w.hwnd()).as_bool() });
    if app.hidden_cap.swap(hidden, Ordering::Relaxed) == hidden {
        return;
    }
    if let Some(s) = app.link.session.get().and_then(Weak::upgrade) {
        log::info!("[{}] fenêtres {} : image {}", app.host_name, if hidden { "réduites" } else { "rouvertes" }, if hidden { "en arrière-plan, débit plafonné" } else { "regardée, débit rendu" });
        s.set_background(hidden, Device::Computer);
    }
}

/// Ferme une fenêtre d'écran (`remove_window` et `quit`) : son fil de l'image
/// s'arrête d'abord (il ne présente plus sur une fenêtre détruite), puis la
/// fenêtre part, et le pointeur fait de la forme de l'ordinateur est libéré.
fn close_window(win: &Arc<ScreenWin>) {
    edge_cancel(win);
    // Sans attendre son fil de l'image (DXGI peut avoir besoin de ce fil-ci
    // pendant ce temps) : il s'arrête de lui-même et lâche sa chaîne d'échange.
    win.video.stop();
    unsafe {
        let _ = windows::Win32::System::RemoteDesktop::WTSUnRegisterSessionNotification(win.hwnd());
        let _ = DestroyWindow(win.hwnd());
    }
    let mut cur = win.cursor.locked();
    if cur.current != 0 {
        unsafe {
            let _ = DestroyCursor(HCURSOR(cur.current as *mut _));
        }
        cur.current = 0;
    }
}

/// Une fenêtre d'écran ferme : son fil de l'image s'arrête, la fenêtre part
/// (la souris relative et les déplacements bruts passent à une autre).
fn remove_window(app: &Arc<App>, win: &Arc<ScreenWin>) {
    log::info!("fenêtre de session fermée : écran {}", win.key);
    app.windows.locked().retain(|w| w.hwnd != win.hwnd);
    registry_changed();
    if app.relative() && !any_in_front() {
        unsafe {
            let _ = ClipCursor(None);
        }
    }
    close_window(win);
    if RAW_TARGET.load(Ordering::Relaxed) == win.hwnd {
        match app.windows().first() {
            Some(other) => register_raw_input(other.hwnd()),
            None => RAW_TARGET.store(0, Ordering::Relaxed),
        }
    }
    if app.last_active.load(Ordering::Relaxed) == win.hwnd {
        app.last_active.store(0, Ordering::Relaxed);
    }
}

/// Les écrans de la session, dits par le cœur : une fenêtre par flux (celles
/// des écrans qui n'en ont plus ferment, les nouvelles se créent cachées), et
/// l'état de chacune donné à l'app (son interface montre le fond de la
/// connexion sur les écrans sans image).
fn apply_screens(app: &Arc<App>) {
    let Some(update) = app.pending.locked().take() else { return };
    let layout = app.layout.locked().clone();
    // Chaque flux avec l'écran de ce PC où il va.
    let streams: Vec<(Monitor, StreamScreen)> =
        update.streams.iter().filter_map(|s| layout.monitors.get(s.screen).map(|m| (m.clone(), s.clone()))).collect();
    if streams.len() != update.streams.len() {
        log::warn!("écrans : la liste du cœur ne correspond plus aux écrans de ce PC, flux ignorés");
    }
    // Les fenêtres des écrans qui n'ont plus de flux ferment.
    for w in app.windows() {
        if !streams.iter().any(|(m, _)| m.key == w.key) {
            remove_window(app, &w);
        }
    }
    // Les fenêtres des nouveaux écrans, cachées jusqu'à leur première image.
    let mut failed: Vec<String> = Vec::new();
    for (m, s) in &streams {
        if app.window_by_key(&m.key).is_some() {
            continue;
        }
        let size = (((m.width as f32) * 0.8) as i32, ((m.height as f32) * 0.8) as i32);
        if let Err(e) = create_screen(app, &m.key, s.primary, Some((m.x + 60, m.y + 60)), size) {
            log::error!("fenêtre de l'écran {} : {e}", m.key);
            if s.primary {
                // Sans la fenêtre de l'écran principal, ni image ni fin de la
                // connexion : la session s'arrête avec la raison.
                *app.error.locked() = Some(t("errors.session_window", &[("error", &e)]));
                request_close(app);
                return;
            }
            failed.push(m.key.clone());
        }
    }
    // Une fenêtre qui n'a pas pu se créer : l'écran est traité comme un écran
    // que l'ordinateur n'a pas pu créer (le fond de la connexion avec sa
    // ligne, docs/link-ui.md), ses images sont jetées.
    *app.failed.locked() = failed.clone();
    app.attach_late();
    let taken = streams.len() - failed.len();
    let multi = taken > 1;
    app.streams.store(taken, Ordering::Relaxed);
    for (m, s) in &streams {
        let Some(w) = app.window_by_key(&m.key) else { continue };
        w.index.store(s.screen, Ordering::Relaxed);
        w.primary.store(s.primary, Ordering::Relaxed);
        w.shared.primary.store(s.primary, Ordering::Relaxed);
        w.display_id.store(s.display.id, Ordering::Relaxed);
        let size = (s.display.width.max(1) as u32, s.display.height.max(1) as u32);
        *w.host_size.locked() = size;
        w.pointer.set_host_size((f64::from(size.0), f64::from(size.1)));
        if s.primary {
            app.set_primary_display(s.display.id, size);
        }
        if multi {
            // Plusieurs écrans : toujours en plein écran, chacun sur le sien
            // (le principal garde le clavier).
            if w.shown.load(Ordering::Relaxed) {
                if w.is_fullscreen() {
                    refit(&w, m);
                } else {
                    unsafe {
                        let _ = SetWindowPos(w.hwnd(), None, m.x + 60, m.y + 60, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                    }
                    set_fullscreen(&w, true, false);
                }
            }
        }
    }
    // L'écran principal est la référence des mesures.
    let set = ScreenSet {
        screens: layout
            .monitors
            .iter()
            .enumerate()
            .map(|(i, m)| ScreenState {
                key: m.key.clone(),
                x: m.x,
                y: m.y,
                width: m.width.max(0) as u32,
                height: m.height.max(0) as u32,
                role: match streams.iter().find(|(sm, _)| sm.key == m.key) {
                    Some(_) if failed.contains(&m.key) => Role::NotCreated,
                    Some((_, s)) => Role::Stream {
                        session_primary: s.primary,
                        width: s.display.width.max(0) as u32,
                        height: s.display.height.max(0) as u32,
                        refresh: s.refresh,
                    },
                    None if update.not_created.contains(&i) => Role::NotCreated,
                    None => Role::Unused,
                },
            })
            .collect(),
    };
    app.refresh_hints();
    // L'image a pu changer de taille (définition de l'ordinateur) ou d'écran
    // principal : le « Bouton flottant » suit.
    app.post(WM_APP_SIGNS);
    app.events.screens(&set);
}

/// Les écrans de ce PC ont changé (branché, débranché, disposition, échelle,
/// recopie) : le cœur refait la session avec les nouveaux écrans, sans
/// revenir à l'accueil, et les fenêtres se replacent.
fn displays_changed(app: &Arc<App>) {
    let now = crate::displays::enumerate();
    let screens = {
        let mut layout = app.layout.locked();
        if layout.monitors == now {
            return;
        }
        log::info!(
            "écrans de ce PC : {} → {}",
            layout.monitors.iter().map(|m| format!("{} {}×{}+{}+{}", m.key, m.width, m.height, m.x, m.y)).collect::<Vec<_>>().join(", "),
            now.iter().map(|m| format!("{} {}×{}+{}+{}", m.key, m.width, m.height, m.x, m.y)).collect::<Vec<_>>().join(", ")
        );
        layout.monitors = now.clone();
        layout.screens()
    };
    for w in app.windows() {
        if let Some(m) = now.iter().find(|m| m.key == w.key) {
            refit(&w, m);
        }
    }
    if let Some(s) = app.session.get() {
        s.set_screens(screens);
        // Un plus grand écran branché : la fenêtre peut grandir davantage.
        if let Some(w) = app.primary_window().filter(|w| app.follows(w)) {
            app.ask_follow(s, Some(&w));
        }
    }
    // HDR allumé ou coupé, luminosités changées : chaque fenêtre relit son écran.
    for w in app.windows() {
        follow_monitor(app, &w, true);
    }
}

/// HDR (docs/hdr.md) : l'écran de ce PC où se trouve la fenêtre et son état
/// HDR. S'il a changé (fenêtre glissée sur un autre écran, ou `force` : les
/// écrans de ce PC viennent de changer), le rendu le prend à l'image suivante
/// et le cœur l'apprend (`screen_hdr_changed` : l'image de cet écran repasse
/// en SDR ou en HDR, sans message). Seulement d'après les écrans relevés
/// (`layout`) : pas de DXGI ici, le message arrive à chaque déplacement.
fn follow_monitor(app: &Arc<App>, win: &Arc<ScreenWin>, force: bool) {
    let monitor = unsafe { MonitorFromWindow(win.hwnd(), MONITOR_DEFAULTTONEAREST) }.0 as isize;
    if win.last_monitor.swap(monitor, Ordering::Relaxed) == monitor && !force {
        return;
    }
    let Some(key) = crate::system::monitor_key_of(win.hwnd) else { return };
    let Some(state) = app.layout.locked().find(&key).map(|(_, m)| m.screen_hdr()) else { return };
    *win.shared.screen_hdr.locked() = state;
    let changed = {
        let mut reported = win.reported_hdr.locked();
        std::mem::replace(&mut *reported, state) != state
    };
    if changed {
        log::info!("HDR : la fenêtre de l'écran {} est maintenant sur {key}, en {}", win.key, if state.hdr { "HDR" } else { "SDR" });
        if let Some(s) = app.session.get() {
            s.screen_hdr_changed(win.index(), state.hdr, state.luminance);
        }
    }
}

impl App {
    /// HDR : une fenêtre de la session au moins est sur un écran HDR.
    pub fn any_hdr_screen(&self) -> bool {
        self.windows().iter().any(|w| w.shared.screen_hdr.locked().hdr)
    }

    /// HDR : les écrans dont le flux est en HDR, dans l'ordre des écrans du
    /// flux (`Platform::on_hdr`, `screens` : les écrans de ce PC de ces flux).
    pub fn set_stream_hdr(&self, screens: &[usize], hdr: &[bool]) {
        let keys: Vec<String> = {
            let layout = self.layout.locked();
            screens.iter().zip(hdr).filter(|(_, h)| **h).filter_map(|(i, _)| layout.monitors.get(*i).map(|m| m.key.clone())).collect()
        };
        for w in self.windows() {
            w.shared.stream_hdr.store(keys.iter().any(|k| k.eq_ignore_ascii_case(&w.key)), Ordering::Relaxed);
        }
        *self.stream_hdr.locked() = keys;
    }
}

/// Rappel de Windows ou de FFmpeg : une panique ne le traverse pas (rattrapée
/// et notée au journal, `ffi_guard!` du cœur), le corps est `control_proc_body`.
unsafe extern "system" fn control_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    kybernow_core::ffi_guard!({ unsafe { control_proc_body(hwnd, msg, wparam, lparam) } })
}

unsafe fn control_proc_body(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        let app = || app_of_control(hwnd.0 as isize);
        match msg {
            WM_APP_SCREENS => {
                if let Some(a) = app() {
                    apply_screens(&a);
                }
                LRESULT(0)
            }
            WM_APP_DISPLAYS => {
                SetTimer(Some(hwnd), TIMER_DISPLAYS, DISPLAYS_SETTLE_MS, None);
                LRESULT(0)
            }
            WM_APP_MOUSE => {
                if let Some(a) = app() {
                    apply_mouse_mode(&a);
                }
                LRESULT(0)
            }
            WM_APP_HOOK_KEY => {
                if let Some(a) = app() {
                    hook_key(&a, wparam.0 as u16, lparam.0);
                }
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == TIMER_MOUSE => {
                let _ = KillTimer(Some(hwnd), TIMER_MOUSE);
                if let Some(a) = app() {
                    apply_mouse_mode(&a);
                }
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == TIMER_REVEAL => {
                if let Some(a) = app() {
                    log::warn!("[{}] l'accueil n'a pas répondu : la session se montre", a.host_name);
                    reveal(&a);
                }
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == TIMER_DISPLAYS => {
                let _ = KillTimer(Some(hwnd), TIMER_DISPLAYS);
                if let Some(a) = app() {
                    displays_changed(&a);
                }
                LRESULT(0)
            }
            WM_APP_STATUS => {
                if let Some(a) = app() {
                    let title = to_wide(&a.title());
                    for w in a.windows() {
                        let _ = SetWindowTextW(w.hwnd(), PCWSTR(title.as_ptr()));
                    }
                    if matches!(*a.status.locked(), Some(Status::Ended { .. })) {
                        quit(&a, "session finie", false);
                    }
                }
                LRESULT(0)
            }
            WM_APP_COMMAND => {
                if let Some(a) = app() {
                    command(&a, wparam.0, lparam.0);
                }
                LRESULT(0)
            }
            WM_APP_SIGNS => {
                if let Some(a) = app() {
                    apply_button(&a);
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

/// Un ordre de l'app (barre de session, menu de l'icône). `arg` : la fenêtre
/// visée par `Focus` (0 : la dernière active).
fn command(app: &Arc<App>, c: usize, arg: isize) {
    match c {
        // L'ordre a été posté à la fenêtre de contrôle de cette session, et à
        // elle seule (`SessionHost::post`) : l'app a dit pourquoi au journal.
        x if x == Command::Disconnect as usize => user_close(app, "ordre de l'app"),
        x if x == Command::Close as usize => {
            // Le cœur reçoit sa fin (sans effet s'il l'a déjà) et finit derrière.
            if let Some(s) = app.session.get() {
                s.stop();
            }
            quit(app, "fermeture demandée par l'app", true);
        }
        x if x == Command::Reveal as usize => reveal(app),
        x if x == Command::Fullscreen as usize => toggle_fullscreen(app),
        x if x == Command::MouseToggle as usize => toggle_mouse(app),
        x if x == Command::MouseAuto as usize => set_mouse(app, MouseMode::Auto),
        x if x == Command::MouseDesktop as usize => set_mouse(app, MouseMode::Desktop),
        x if x == Command::MouseGame as usize => set_mouse(app, MouseMode::Game),
        // Le clavier revient à la session : la fenêtre demandée (celle où la
        // barre s'est ouverte), sinon la dernière active, sinon l'écran
        // principal. Aussi « Afficher » et « Ordinateur suivant » (plusieurs
        // ordinateurs) : sa fenêtre passe devant, rouverte si elle était réduite.
        x if x == Command::Focus as usize => {
            let last = app.last_active.load(Ordering::Relaxed);
            let target = app.window(arg).or_else(|| app.window(last)).or_else(|| app.primary_window());
            match target.filter(|w| w.shown.load(Ordering::Relaxed)) {
                Some(w) => {
                    unsafe {
                        if IsIconic(w.hwnd()).as_bool() {
                            let _ = ShowWindow(w.hwnd(), SW_RESTORE);
                        }
                    }
                    bring_to_front(w.hwnd());
                }
                // Pas encore montrée (la session se connecte) : sa fenêtre de
                // connexion passe devant (plusieurs ordinateurs).
                None => app.events.connexion_front(),
            }
        }
        x if x == Command::CtrlAltDel as usize => send_combo(app, &[sc::CTRL, sc::ALT, sc::DEL]),
        x if x == Command::WinKey as usize => send_combo(app, &[sc::LWIN]),
        x if x == Command::AltTab as usize => send_combo(app, &[sc::ALT, sc::TAB]),
        x if x == Command::PrintScreen as usize => send_combo(app, &[sc::PRINT]),
        x if x == Command::WinD as usize => send_combo(app, &[sc::LWIN, sc::D]),
        x if x == Command::WinL as usize => send_combo(app, &[sc::LWIN, sc::L]),
        x if x == Command::AltF4 as usize => send_combo(app, &[sc::ALT, sc::F4]),
        x if x == Command::Escape as usize => send_combo(app, &[sc::ESC]),
        x if x == Command::TaskManager as usize => send_combo(app, &[sc::CTRL, sc::SHIFT, sc::ESC]),
        x if x == Command::F11 as usize => send_combo(app, &[sc::F11]),
        x if x == Command::MacSwitchApp as usize => send_combo(app, &[sc::LWIN, sc::TAB]),
        x if x == Command::MacSpotlight as usize => send_combo(app, &[sc::LWIN, sc::SPACE]),
        x if x == Command::MacLock as usize => send_combo(app, &[sc::CTRL, sc::LWIN, sc::Q]),
        x if x == Command::MacScreenshot as usize => send_combo(app, &[sc::SHIFT, sc::LWIN, sc::FIVE]),
        x if x == Command::MacForceQuit as usize => send_combo(app, &[sc::ALT, sc::LWIN, sc::ESC]),
        _ => {}
    }
}

/// Première image de ce flux : la fenêtre de l'écran se montre (la première
/// fois), et l'app le sait, pour le fond de la connexion de cet écran.
fn first_image(app: &Arc<App>, win: &Arc<ScreenWin>) {
    // « Annuler » pile à la première image : la session finit, sa fenêtre ne se montre pas.
    if app.closing.load(Ordering::SeqCst) {
        return;
    }
    let hwnd = win.hwnd();
    if !win.shown.swap(true, Ordering::Relaxed) {
        let multi = app.streams.load(Ordering::Relaxed) > 1;
        let primary = win.is_primary();
        // La première image de la session : l'accueil entre dans la dernière image de l'ordinateur pendant
        // que cette fenêtre se prépare, voilée (elle dessine, Windows ne la montre pas) ; elle prend ensuite
        // la place d'un coup, déjà à sa taille et avec son image, sans noir entre les deux.
        let veil = primary && !app.ever_shown.load(Ordering::Relaxed) && app.events.picture() && cloak(hwnd, true);
        unsafe {
            let _ = ShowWindow(hwnd, if primary && !veil { SW_SHOW } else { SW_SHOWNA });
        }
        if app.fullscreen || multi {
            set_fullscreen(win, true, primary && !veil);
        }
        update_client_size(app, win);
        if veil {
            app.veiled.store(true, Ordering::Relaxed);
            unsafe {
                SetTimer(Some(app.control()), TIMER_REVEAL, REVEAL_MS, None);
            }
        } else if primary {
            enter(app, win);
        } else {
            unsafe {
                let _ = SetWindowPos(hwnd, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            app.refresh_hints();
        }
    }
    app.events.screen_visible(&win.key);
}

/// Windows compose la fenêtre sans la montrer (`DWMWA_CLOAK`) : elle reçoit ses images comme une autre. Faux si
/// Windows refuse : elle se montre alors tout de suite.
pub fn cloak(hwnd: HWND, on: bool) -> bool {
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};
    let on = windows::core::BOOL::from(on);
    let set = unsafe { DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, (&raw const on).cast(), size_of_val(&on) as u32) };
    if let Err(e) = &set {
        log::warn!("voile de la fenêtre refusé : {e}");
    }
    set.is_ok()
}

/// L'accueil est entré dans l'image, ou n'a pas répondu à temps.
fn reveal(app: &Arc<App>) {
    unsafe {
        let _ = KillTimer(Some(app.control()), TIMER_REVEAL);
    }
    if !app.veiled.swap(false, Ordering::Relaxed) {
        return;
    }
    if app.closing.load(Ordering::SeqCst) {
        return;
    }
    let Some(win) = app.primary_window() else { return };
    cloak(win.hwnd(), false);
    enter(app, &win);
}

/// L'écran principal prend la place : premier plan, repères, avis des raccourcis.
fn enter(app: &Arc<App>, win: &Arc<ScreenWin>) {
    let hwnd = win.hwnd();
    app.ever_shown.store(true, Ordering::Relaxed);
    let front = bring_to_front(hwnd);
    if !front {
        log::warn!("Windows refuse le premier plan à la session : elle attend dans la barre des tâches");
    }
    app.refresh_hints();
    // L'accueil se cache dans tous les cas : laissé devant, il
    // montrait le passage ouvert sur du noir.
    app.events.visible(front);
}

/// Rappel de Windows ou de FFmpeg : une panique ne le traverse pas (rattrapée
/// et notée au journal, `ffi_guard!` du cœur), le corps est `screen_proc_body`.
unsafe extern "system" fn screen_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    kybernow_core::ffi_guard!({ unsafe { screen_proc_body(hwnd, msg, wparam, lparam) } })
}

unsafe fn screen_proc_body(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        let found = app_of(hwnd.0 as isize);
        let Some((app, win)) = found else {
            // Fenêtre en création ou déjà retirée.
            return match msg {
                WM_ERASEBKGND => LRESULT(1),
                WM_CLOSE => LRESULT(0),
                _ => DefWindowProcW(hwnd, msg, wparam, lparam),
            };
        };
        match msg {
            WM_SIZE => {
                update_client_size(&app, &win);
                if app.as_display.load(Ordering::Relaxed) && wparam.0 as u32 == windows::Win32::UI::WindowsAndMessaging::SIZE_MINIMIZED {
                    app.events.hidden();
                }
                follow_minimized(&app);
                app.post(WM_APP_SIGNS);
                LRESULT(0)
            }
            // Le bord de la fenêtre pris, puis lâché : la taille finale d'abord.
            WM_ENTERSIZEMOVE | WM_EXITSIZEMOVE => {
                app.tell_window(&win);
                if let Some(s) = app.session.get().filter(|_| app.follows(&win)) {
                    s.window_dragging(msg == WM_ENTERSIZEMOVE);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_DISPLAYCHANGE => {
                app.post(WM_APP_DISPLAYS);
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            // Fenêtre glissée vers un écran d'une autre échelle : la zone cliente
            // garde sa taille en pixels (celle de l'image de l'ordinateur), à la
            // place proposée par Windows. En plein écran, la fenêtre suit déjà
            // son écran.
            WM_DPICHANGED if !win.fullscreen_now.load(Ordering::Relaxed) => {
                let dpi = (wparam.0 & 0xFFFF) as u32;
                let suggested = *(lparam.0 as *const RECT);
                let mut r = RECT::default();
                let _ = GetClientRect(hwnd, &mut r);
                let style = WINDOW_STYLE(GetWindowLongW(hwnd, GWL_STYLE) as u32);
                let ex = WINDOW_EX_STYLE(GetWindowLongW(hwnd, GWL_EXSTYLE) as u32);
                if windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi(&mut r, style, false, ex, dpi).is_ok() {
                    let _ = SetWindowPos(hwnd, None, suggested.left, suggested.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                }
                app.events.rescaled();
                LRESULT(0)
            }
            // Plein écran : sa taille est celle de l'écran, seuls le bouton et les témoins changent d'échelle.
            WM_DPICHANGED => {
                app.events.rescaled();
                LRESULT(0)
            }
            // HDR : la fenêtre a pu passer sur un autre écran (glissée, Win+Maj+flèche).
            WM_WINDOWPOSCHANGED => {
                follow_monitor(&app, &win, false);
                // Les signes barre fermée suivent la fenêtre (déplacée, montrée, cachée), la barre aussi.
                app.post(WM_APP_SIGNS);
                if app.bar_visible.load(Ordering::Relaxed) {
                    app.events.moved(win.hwnd);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP => {
                let pressed = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
                let repeat = (lparam.0 >> 30) & 1 == 1;
                // Un écran en plus n'a que « Arrêter » (D) et le plein écran (F) : le reste n'a pas de sens, et n'ira
                // pas s'écrire sur l'ordinateur.
                if pressed && app.as_display.load(Ordering::Relaxed) && shortcut_held() && (b"OBMSRVPC".contains(&(wparam.0 as u8)) || shortcuts::is_list_key(wparam.0 as u16)) {
                    return LRESULT(0);
                }
                // Ctrl+Alt+Maj+/ : la liste des raccourcis (la touche qui écrit « / »
                // dans la disposition du clavier, avec ou sans Maj) ; Windows ne
                // la voit pas, l'ordinateur non plus.
                if pressed && shortcut_held() && shortcuts::is_list_key(wparam.0 as u16) {
                    if !repeat {
                        app.events.shortcuts(win.hwnd);
                    }
                    return LRESULT(0);
                }
                if pressed && shortcut_held() {
                    let handled = match wparam.0 as u8 {
                        b'D' => {
                            user_close(&app, "Ctrl+Alt+Maj+D");
                            true
                        }
                        // Écrans et autres ordinateurs ; la barre, ouverte ou fermée.
                        b'O' => {
                            if !repeat {
                                app.events.computers(win.hwnd);
                            }
                            true
                        }
                        b'B' => {
                            if !repeat {
                                app.events.toggle_bar(win.hwnd);
                            }
                            true
                        }
                        b'F' => {
                            if !repeat {
                                toggle_fullscreen(&app);
                            }
                            true
                        }
                        b'M' => {
                            if !repeat {
                                toggle_mouse(&app);
                            }
                            true
                        }
                        b'S' => {
                            if !repeat {
                                app.events.statistics(win.hwnd);
                            }
                            true
                        }
                        // Enregistrer, ou arrêter l'enregistrement (hôte seulement).
                        b'R' => {
                            if !repeat {
                                app.events.record_shortcut();
                            }
                            true
                        }
                        // Micro (docs/link-ui.md « Micro ») : allumé ou coupé.
                        b'V' => {
                            if !repeat {
                                app.events.toggle_microphone();
                            }
                            true
                        }
                        // « Stylet : Pression / Souris » (docs/link-ui.md, « Stylet ») : bascule.
                        b'P' => {
                            if !repeat {
                                app.events.toggle_pen();
                            }
                            true
                        }
                        // La caméra de ce PC (docs/link-ui.md, « Caméra de l'appareil »).
                        b'C' => {
                            if !repeat {
                                app.events.toggle_camera();
                            }
                            true
                        }
                        _ => false,
                    };
                    if handled {
                        return LRESULT(0);
                    }
                }
                // Un invité sans le clavier et la souris : les touches restent à ce PC
                // (Alt+F4 ferme la fenêtre, Alt+Espace ouvre son menu).
                if !app.keyboard_mouse() {
                    return DefWindowProcW(hwnd, msg, wparam, lparam);
                }
                if pressed && repeat {
                    // L'ordinateur répète lui-même les touches tenues.
                    return LRESULT(0);
                }
                let sc = ((lparam.0 >> 16) & 0xFF) as u16;
                let extended = (lparam.0 >> 24) & 1 == 1;
                let code = if extended { 0xE000 | sc } else { sc };
                // Déjà partie (Alt ou Ctrl envoyé avant une touche prise par le
                // crochet, `hook_key`) : pas deux fois.
                if pressed && sc != 0 && key_held(&app, code) {
                    return LRESULT(0);
                }
                // Impr. écran : Windows n'envoie que le relâchement ; l'appui
                // part avec lui.
                if sc != 0 && !pressed && wparam.0 as u16 == VK_SNAPSHOT.0 && !key_held(&app, code) {
                    send_key(&app, code, true);
                }
                if sc != 0 {
                    send_key(&app, code, pressed);
                }
                // Pas de menu système sur Alt ni F10 : tout part à l'ordinateur.
                LRESULT(0)
            }
            WM_SYSCHAR | WM_CHAR => LRESULT(0),
            // Stylet (docs/stylet.md) : parti en stylet, ou laissé à
            // DefWindowProc, qui en fait la souris.
            WM_POINTERUPDATE | WM_POINTERDOWN | WM_POINTERUP | WM_POINTERLEAVE | WM_POINTERCAPTURECHANGED => {
                if pen_message(&app, &win, msg, wparam) {
                    return LRESULT(0);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            // Appui long, toucher du bouton, gestes rapides de Tablet PC :
            // coupés pendant que le stylet part en stylet.
            WM_TABLET_QUERYSYSTEMGESTURESTATUS => {
                if app.keyboard_mouse() && app.input().is_some_and(|i| i.pen_available()) {
                    // TABLET_DISABLE_PRESSANDHOLD | PENTAPFEEDBACK | PENBARRELFEEDBACK | FLICKS
                    return LRESULT(0x0001_0019);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_RBUTTONUP | WM_MBUTTONDOWN | WM_MBUTTONUP
                if mouse_from_pen() =>
            {
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                *win.pen_hover.locked() = None;
                mouse_position(&app, &win, lparam);
                edge_pointer(&app, &win, wparam, lparam);
                LRESULT(0)
            }
            WM_ACTIVATE => {
                // Active, et pas réduite : le trait du bord haut se montre.
                let active = wparam.0 & 0xFFFF != WA_INACTIVE as usize && (wparam.0 >> 16) & 0xFFFF == 0;
                win.active.store(active, Ordering::Relaxed);
                if active {
                    app.last_active.store(win.hwnd, Ordering::Relaxed);
                    release_stale_modifiers(&app);
                    // Plusieurs ordinateurs : cette session devient la session
                    // active du registre du cœur (clavier, souris, manettes,
                    // presse-papiers, son) ; les déplacements bruts de la
                    // souris viennent à ses fenêtres.
                    if let Some(id) = app.focus_id() {
                        focus::activate(id);
                    }
                    app.events.front();
                    if app.window(RAW_TARGET.load(Ordering::Relaxed)).is_none() {
                        register_raw_input(hwnd);
                    }
                    // Le clic qui l'a fait passer devant va à son ordinateur
                    // (le bouton arrive après l'activation) : à l'endroit du
                    // pointeur, dont les mouvements sur une fenêtre inactive
                    // ne partaient pas.
                    if !app.relative() {
                        let mut p = POINT::default();
                        if GetCursorPos(&mut p).is_ok() && WindowFromPoint(p) == hwnd {
                            let _ = ScreenToClient(hwnd, &mut p);
                            mouse_position(&app, &win, LPARAM(((p.y as u16 as isize) << 16) | (p.x as u16 as isize)));
                        }
                    }
                } else {
                    edge_cancel(&win);
                    // Partie au premier plan vers une fenêtre d'une autre app, Alt ou
                    // ⊞ tenu, en mode immersif : Windows a pris Alt+Tab ou la touche
                    // ⊞, donc le crochet n'a pas vu la touche : retiré sans le dire
                    // (rappel trop lent, PC chargé), ou rendu muet par un clavier
                    // brut abonné (`drop_raw_keyboard`). Il est reposé pour la suite.
                    let held = |vk: VIRTUAL_KEY| GetAsyncKeyState(vk.0 as i32) < 0;
                    let to_us = lparam.0 != 0 && app_of(lparam.0).is_some();
                    if immersive_now(&app, &win) && !to_us && (held(VK_MENU) || held(VK_LWIN) || held(VK_RWIN)) {
                        log::warn!("[{}] mode immersif : Windows a pris un raccourci (Alt+Tab, ⊞), crochet clavier reposé", app.host_name);
                        keyboard_hook_rearm();
                    }
                }
                app.refresh_hints();
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_APP_FIRST_IMAGE => {
                first_image(&app, &win);
                LRESULT(0)
            }
            floating::win::WM_APP_FLOATING => {
                floating_button(&app, &win, wparam.0);
                LRESULT(0)
            }
            WM_LBUTTONDOWN | WM_LBUTTONUP => {
                if msg == WM_LBUTTONDOWN {
                    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
                    if app.as_display.load(Ordering::Relaxed) && mouse_from_touch() && y <= TOUCH_EDGE_POINTS * dpi_scale(hwnd) {
                        app.stir(&win);
                    }
                    edge_click(&win, lparam);
                    image_click(&app);
                }
                mouse_button(&app, hwnd, MouseButtonType::Left, msg == WM_LBUTTONDOWN);
                LRESULT(0)
            }
            WM_RBUTTONDOWN | WM_RBUTTONUP => {
                if msg == WM_RBUTTONDOWN {
                    edge_click(&win, lparam);
                    image_click(&app);
                }
                mouse_button(&app, hwnd, MouseButtonType::Right, msg == WM_RBUTTONDOWN);
                LRESULT(0)
            }
            WM_MBUTTONDOWN | WM_MBUTTONUP => {
                if msg == WM_MBUTTONDOWN {
                    edge_click(&win, lparam);
                    image_click(&app);
                }
                mouse_button(&app, hwnd, MouseButtonType::Middle, msg == WM_MBUTTONDOWN);
                LRESULT(0)
            }
            WM_XBUTTONDOWN | WM_XBUTTONUP => {
                let b = if (wparam.0 >> 16) & 0xFFFF == 1 { MouseButtonType::Side } else { MouseButtonType::Extra };
                mouse_button(&app, hwnd, b, msg == WM_XBUTTONDOWN);
                LRESULT(1)
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                // Windows envoie la molette à la fenêtre sous le pointeur, même
                // inactive : la chaîne d'une session inactive ne la laisse pas partir.
                // Un invité sans le clavier et la souris : rien ne part.
                if let Some(input) = app.input().filter(|_| app.keyboard_mouse()) {
                    let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as f32 / 120.0;
                    // Au premier plan seulement : ailleurs, les touches sont à une autre fenêtre.
                    if app.in_front() {
                        press_held_modifiers(&input);
                    }
                    if msg == WM_MOUSEWHEEL {
                        input.wheel(0.0, -delta);
                    } else {
                        // Positif vers la droite ; le cœur suit le sens de l'ordinateur.
                        input.wheel(delta, 0.0);
                    }
                }
                LRESULT(0)
            }
            WM_INPUT => {
                raw_input(&app, hwnd, lparam);
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_SETCURSOR => {
                if (lparam.0 & 0xFFFF) as u32 == HTCLIENT {
                    if app.relative() && win.pointer.state().remote_hidden {
                        SetCursor(None);
                    } else {
                        let cur = win.cursor.locked().current;
                        SetCursor(if cur != 0 { Some(HCURSOR(cur as *mut _)) } else { LoadCursorW(None, IDC_ARROW).ok() });
                    }
                    return LRESULT(1);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            // Session de Windows verrouillée (Win+L, Ctrl+Alt+Suppr › Verrouiller) :
            // rien ne reste enfoncé sur l'ordinateur.
            WM_WTSSESSION_CHANGE if wparam.0 as u32 == WTS_SESSION_LOCK => {
                if let Some(input) = app.input() {
                    input.release_all();
                }
                LRESULT(0)
            }
            WM_KILLFOCUS => {
                // Rien ne reste enfoncé sur l'ordinateur quand on change d'app
                // (pas quand le clavier passe à une autre fenêtre de la session).
                let to_other_screen = app.window(wparam.0 as isize).is_some();
                if !to_other_screen && let Some(input) = app.input() {
                    input.release_all();
                }
                clip_cursor(hwnd, false);
                LRESULT(0)
            }
            WM_SETFOCUS => {
                if app.relative() {
                    clip_cursor(hwnd, true);
                    // Le pointeur de l'ordinateur à montrer vient de cet écran.
                    draw_game_pointer(&app);
                }
                LRESULT(0)
            }
            WM_APP_CURSOR => {
                update_cursor(&app, &win);
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == TIMER_HINT => {
                hint_rest(&app, &win);
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == TIMER_EDGE => {
                edge_fired(&app, &win);
                LRESULT(0)
            }
            WM_SYSCOMMAND if (wparam.0 & 0xFFF0) == SC_CLOSE as usize => {
                // Fermeture par Windows : bouton de la barre des tâches, aperçu,
                // menu système (le journal le distingue d'un message direct).
                log::info!("[{}] Windows demande la fermeture d'une fenêtre de la session", app.host_name);
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_CLOSE => {
                // Fermer une fenêtre, c'est se déconnecter : toute sa session
                // s'arrête (les autres ordinateurs continuent).
                user_close(&app, "fenêtre de la session fermée");
                LRESULT(0)
            }
            WM_DESTROY => {
                if win.edge_armed.load(Ordering::Relaxed) {
                    edge_cancel(&win);
                }
                drop_button(hwnd);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

thread_local! {
    /// Le « Bouton flottant » de chaque session (`App::id`), sur le fil de ses fenêtres.
    static BUTTONS: RefCell<std::collections::HashMap<u64, FloatingButton>> = RefCell::new(std::collections::HashMap::new());
}

/// L'image de la session dans cette fenêtre, en pixels de l'écran : sa zone
/// cliente sans les bandes noires (`video_rect`). Rien si la fenêtre est
/// cachée, réduite ou vide.
fn image_rect(win: &ScreenWin) -> Option<floating::Rect> {
    let hwnd = win.hwnd();
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return None;
        }
        let mut client = RECT::default();
        GetClientRect(hwnd, &mut client).ok()?;
        let size = ((client.right - client.left).max(0) as u32, (client.bottom - client.top).max(0) as u32);
        if size.0 == 0 || size.1 == 0 {
            return None;
        }
        let host = win.host_size();
        let r = if host.0 > 0 && host.1 > 0 { video_rect(size, host) } else { RECT { left: 0, top: 0, right: size.0 as i32, bottom: size.1 as i32 } };
        let mut tl = POINT { x: r.left, y: r.top };
        let _ = ClientToScreen(hwnd, &mut tl);
        Some(floating::Rect { left: tl.x, top: tl.y, right: tl.x + (r.right - r.left), bottom: tl.y + (r.bottom - r.top) })
    }
}

/// Le « Bouton flottant » (docs/link-ui.md) : sur l'image de l'écran
/// principal de la session, au-dessus de tout, quand le réglage le demande,
/// avec la souris du bureau (caché en souris des jeux) ; ni pour la ligne de
/// commande (pas de barre), ni une session en fin. Barre ouverte, il reste
/// et s'inverse (fond clair, symbole sombre) au lieu de se cacher. Une
/// partie PlayStation n'a pas de bouton (`ps_session.rs` garde le bord haut).
fn apply_button(app: &App) {
    let owner = app.primary_window();
    // Barre ouverte : la pastille reste, inversée.
    let active = app.bar_open.load(Ordering::Relaxed);
    let ready = app.menu_button.load(Ordering::Relaxed)
        && !app.title_stats
        && !app.closing.load(Ordering::Relaxed)
        && !app.relative()
        && owner.as_ref().is_some_and(|w| w.shown.load(Ordering::Relaxed));
    let image = owner.as_ref().filter(|_| ready).and_then(|w| image_rect(w));
    let at = *app.button_at.locked();
    BUTTONS.with(|all| {
        let mut all = all.borrow_mut();
        match (&owner, image) {
            (Some(w), Some(image)) => {
                let hwnd = w.hwnd();
                let button = all.entry(app.id).or_insert_with(|| FloatingButton::new(hwnd, &t("session.menu_button_tip", &[])));
                // L'écran principal a changé de fenêtre (écrans changés en session) : une pastille neuve.
                if !button.alive() || button.owner() != hwnd {
                    button.destroy();
                    *button = FloatingButton::new(hwnd, &t("session.menu_button_tip", &[]));
                }
                button.show(Some(image), at, &app.face.locked().clone(), active);
            }
            _ => {
                if let Some(b) = all.get_mut(&app.id) {
                    b.show(None, None, &Arc::default(), false);
                }
            }
        }
    });
}

/// Le « Bouton flottant » de la fenêtre `win` a été cliqué (la barre s'ouvre
/// centrée sur lui, et cette fenêtre devient la fenêtre active) ou glissé (sa
/// place est gardée). Rien de tout cela ne part à l'ordinateur.
fn floating_button(app: &App, win: &ScreenWin, what: usize) {
    let found = BUTTONS.with(|all| all.borrow().get(&app.id).filter(|b| b.owner() == win.hwnd()).map(|b| (b.rect(), b.at())));
    let Some((rect, fraction)) = found else {
        if what == floating::win::CLICKED {
            log::warn!("[{}] bouton flottant : clic reçu mais pastille introuvable pour cette fenêtre", app.host_name);
        }
        return;
    };
    match what {
        floating::win::CLICKED => {
            let image = image_rect(win);
            let (Some(rect), Some(image)) = (rect, image) else {
                log::warn!("[{}] bouton flottant : clic reçu mais pastille ou image absente (pastille={rect:?}, image={image:?})", app.host_name);
                return;
            };
            log::info!("[{}] bouton flottant : clic (bouton {rect:?}, image {image:?})", app.host_name);
            unsafe {
                // Une autre fenêtre de la même app : Windows l'accepte.
                let _ = SetForegroundWindow(win.hwnd());
            }
            app.events.menu_button(win.hwnd, rect, image);
        }
        floating::win::MOVED => {
            let Some(at) = fraction else { return };
            *app.button_at.locked() = Some(at);
            app.events.menu_button_moved(at);
        }
        _ => {}
    }
}

/// Un clic sur l'image pendant que la barre ouverte par le « Bouton
/// flottant » est là : elle se referme (le clic part à l'ordinateur, comme
/// tout clic sur l'image).
fn image_click(app: &App) {
    if app.menu_button.load(Ordering::Relaxed) && app.bar_open.load(Ordering::Relaxed) {
        app.events.dismiss_bar();
    }
}

/// Une fenêtre de session s'en va : sa pastille avec elle (Windows la détruit
/// aussi, son état gardé part ici).
fn drop_button(hwnd: HWND) {
    BUTTONS.with(|all| {
        let mut all = all.borrow_mut();
        all.retain(|_, b| {
            let mine = b.owner() == hwnd;
            if mine {
                b.destroy();
            }
            !mine
        });
    });
}
