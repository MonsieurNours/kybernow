//! « Manettes » dans les réglages de l'app (docs/manettes.md) : les manettes de ce PC en direct, et un stick qui bouge tout
//! seul corrigé. Le cœur propose, mesure et corrige ; ici, un fil le fait avancer tant que la page est ouverte.
//! Les corrections sont gardées dans `manettes.json`, sur ce PC seulement.

use super::*;
use crate::sticks::{Seen, Turn, Watch, part_of};
use kybernow_core::gamepads::{self, global};
use kybernow_core::input::PadButton;
use std::sync::atomic::AtomicU64;

/// Une image de la page.
const FRAME: Duration = Duration::from_millis(16);
/// Derrière une autre fenêtre, une session comprise.
const AWAY: Duration = Duration::from_millis(150);
/// Le lecteur de manettes s'arrête sans ce rappel.
const KEEP: Duration = Duration::from_millis(800);

/// La page ouverte ; son fil s'arrête dès que ce numéro change.
static TURN: AtomicU64 = AtomicU64::new(0);
static WATCH: Mutex<Option<Watch>> = Mutex::new(None);

fn file() -> std::path::PathBuf {
    crate::files::app_file("manettes.json")
}

/// Au lancement, avant la première manette.
pub(super) fn load() {
    if let Ok(json) = std::fs::read_to_string(file()) {
        global().zones().load(&json);
    }
}

fn keep() {
    if let Err(e) = crate::files::write_atomic(&file(), global().zones().json().as_bytes()) {
        log::warn!("manettes : correction pas gardée ({e})");
    }
}

#[derive(Clone, PartialEq, Serialize)]
struct Line {
    id: u32,
    name: String,
    /// Une manette PlayStation ; les autres ont le dessin d'une Xbox.
    sony: bool,
    battery: Option<u8>,
}

#[derive(Clone, Default, PartialEq, Serialize)]
struct View {
    /// Change quand une mesure en cours a été oubliée (app quittée, autre manette).
    round: u64,
    pads: Vec<Line>,
    pad: Option<u32>,
    /// Sa position est connue.
    ready: bool,
    /// Gauche x, y, droite x, y : la valeur de la manette, de -1 à 1.
    sticks: [f32; 4],
    triggers: [f32; 2],
    down: Vec<&'static str>,
    /// Le réglage ne vaut que pour cette manette ; sinon pour toutes celles de ce modèle.
    one: bool,
    #[serde(flatten)]
    seen: Seen,
}

fn key(b: PadButton) -> &'static str {
    match b {
        PadButton::A => "a",
        PadButton::B => "b",
        PadButton::X => "x",
        PadButton::Y => "y",
        PadButton::Back => "back",
        PadButton::Guide => "guide",
        PadButton::Start => "start",
        PadButton::LeftStick => "ls",
        PadButton::RightStick => "rs",
        PadButton::LeftShoulder => "l1",
        PadButton::RightShoulder => "r1",
        PadButton::DpadUp => "up",
        PadButton::DpadDown => "down",
        PadButton::DpadLeft => "left",
        PadButton::DpadRight => "right",
    }
}

/// Au centième : un stick immobile ne renvoie rien à la page.
fn share(v: i16) -> f32 {
    (f32::from(v) / 32_767.0 * 200.0).round() / 200.0
}

#[tauri::command(async)]
pub(crate) fn sticks_open(app: AppHandle) {
    let turn = TURN.fetch_add(1, Ordering::SeqCst) + 1;
    *WATCH.locked() = Some(Watch::default());
    let _ = std::thread::Builder::new().name("kybernow-manettes".into()).spawn(move || run(&app, turn));
}

#[tauri::command(async)]
pub(crate) fn sticks_close() {
    TURN.fetch_add(1, Ordering::SeqCst);
    *WATCH.locked() = None;
    global().page_close();
}

fn run(app: &AppHandle, turn: u64) {
    let started = Instant::now();
    let (mut kept, mut last): (Option<Instant>, Option<View>) = (None, None);
    let mut view = View::default();
    while TURN.load(Ordering::SeqCst) == turn {
        if kept.is_none_or(|t| t.elapsed() >= KEEP) {
            gamepads::keep_reading();
            kept = Some(Instant::now());
        }
        let front = system::home_in_front();
        let mut pads = gamepads::pads();
        pads.sort_by_key(|p| p.id);
        let ids: Vec<u32> = pads.iter().map(|p| p.id).collect();
        let (next, pad) = {
            let mut watch = WATCH.locked();
            let Some(w) = watch.as_mut() else { break };
            (w.turn(&ids, front, |id| global().heard(id) == Some(true), started.elapsed()), w.pad())
        };
        view.pad = pad;
        view.pads = pads.into_iter().map(|p| Line { id: p.id, sony: p.vendor == Some(0x054C), battery: global().battery_level(p.id).map(|b| b.0), name: p.name }).collect();
        match next {
            Turn::Open(id) => {
                global().page_open(id);
                let zones = global().zones().zones(id).unwrap_or_default();
                view.round += 1;
                view.ready = false;
                view.seen = Seen { zones: [zones.left, zones.right], ..Seen::default() };
                view.one = global().zones().identity(id).is_some_and(|k| k.is_one_pad());
            }
            Turn::Close => {
                global().page_close();
                view = View { round: view.round + 1, ..View::default() };
            }
            Turn::Tick(id) => {
                let raw = global().raw_axes(id);
                let shown = global().page_tick(&raw);
                if shown.changed {
                    log::info!("manettes : zones {} % et {} %", shown.zones.left, shown.zones.right);
                    keep();
                }
                view.ready = true;
                view.seen = Seen::from(&shown);
                view.sticks = [share(raw[0]), share(raw[1]), share(raw[2]), share(raw[3])];
                view.triggers = [share(raw[4]), share(raw[5])];
                let mut down: Vec<_> = global().pressed(id).into_iter().map(key).collect();
                down.sort_unstable();
                view.down = down;
            }
            Turn::Wait => {}
        }
        if last.as_ref() != Some(&view) {
            let _ = app.emit_to("main", "sticks", &view);
            last = Some(view.clone());
        }
        std::thread::sleep(if front { FRAME } else { AWAY });
    }
}

#[tauri::command(async)]
pub(crate) fn sticks_pick(id: u32) {
    if let Some(w) = WATCH.locked().as_mut() {
        w.pick(id);
    }
}

/// « Corriger ce stick », « Refaire la mesure », « Mesurer quand même ».
#[tauri::command(async)]
pub(crate) fn sticks_measure(part: String) {
    if let Some(p) = part_of(&part) {
        global().page_measure(p);
    }
}

#[tauri::command(async)]
pub(crate) fn sticks_cancel() {
    global().page_cancel();
}

/// Le stick que l'on règle : lui seul voit son cercle grandir.
#[tauri::command(async)]
pub(crate) fn sticks_adjust(part: Option<String>) {
    global().page_adjust(part.as_deref().and_then(part_of));
}

/// « Taille du cercle », « Remettre comme avant » (0). `done` : la barre est lâchée, le réglage se garde.
#[tauri::command(async)]
pub(crate) fn sticks_set(id: u32, part: String, zone: u8, done: bool) {
    if let Some(p) = part_of(&part) {
        global().set_zone(id, p, zone);
        if done {
            keep();
        }
    }
}

/// « Faire vibrer ».
#[tauri::command(async)]
pub(crate) fn sticks_shake(id: u32) {
    gamepads::shake(id, 0xC000, 0x9000, 700);
}
