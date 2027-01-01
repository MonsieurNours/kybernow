//! « Manettes » dans les réglages de l'app (docs/manettes.md) : les manettes de ce PC en direct, et un stick qui bouge tout
//! seul corrigé. Le cœur propose, mesure et corrige ; ici, un fil le fait avancer tant que la page est ouverte.
//! Les corrections sont gardées dans `manettes.json`, sur ce PC seulement.

use super::*;
use crate::sticks::{Pages, Seen, Turn, part_of};
use kybernow_core::gamepads::{self, global};
use kybernow_core::input::PadButton;

/// Une image de la page.
const FRAME: Duration = Duration::from_millis(16);
/// Derrière une autre fenêtre, une session comprise.
const AWAY: Duration = Duration::from_millis(150);
/// Le lecteur de manettes s'arrête sans ce rappel.
const KEEP: Duration = Duration::from_millis(800);

/// De retour devant, le temps que le lecteur, arrêté entre-temps, retrouve les manettes.
const RETURN: Duration = Duration::from_millis(1500);

/// La page ouverte ; son fil s'arrête dès que ce n'est plus la sienne.
static PAGES: Mutex<Pages> = Mutex::new(Pages::new());
/// La barre a réglé une zone sans dire encore qu'on la lâchait.
static UNSAVED: AtomicBool = AtomicBool::new(false);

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

/// `page` : un numéro tiré par la page. Quittée aussitôt ouverte, sa fermeture peut arriver la première.
#[tauri::command(async)]
pub(crate) fn sticks_open(app: AppHandle, page: u32) {
    if PAGES.locked().open(page) {
        let _ = std::thread::Builder::new().name("kybernow-manettes".into()).spawn(move || run(&app, page));
    }
}

#[tauri::command(async)]
pub(crate) fn sticks_close(page: u32) {
    let mut pages = PAGES.locked();
    if pages.close(page) {
        global().page_close();
        // La barre n'a pas dit qu'on la lâchait : ce qu'elle a réglé se garde quand même.
        if UNSAVED.swap(false, Ordering::SeqCst) {
            keep();
        }
    }
}

fn run(app: &AppHandle, page: u32) {
    let started = Instant::now();
    let (mut kept, mut last): (Option<Instant>, Option<View>) = (None, None);
    let mut view = View::default();
    let mut back: Option<Instant> = None;
    loop {
        // Derrière une session ou fermée près de l'horloge : rien n'est lu pour elle, et la liste reste celle d'avant.
        let front = system::home_in_front();
        if front {
            let back = *back.get_or_insert_with(Instant::now);
            if kept.is_none_or(|t| t.elapsed() >= KEEP) {
                gamepads::keep_reading();
                kept = Some(Instant::now());
            }
            let mut pads = gamepads::pads();
            pads.sort_by_key(|p| p.id);
            if !pads.is_empty() || back.elapsed() >= RETURN {
                view.pads = pads.into_iter().map(|p| Line { id: p.id, sony: p.vendor == Some(0x054C), battery: global().battery_level(p.id).map(|b| b.0), name: p.name }).collect();
            }
        } else {
            (back, kept) = (None, None);
        }
        let ids: Vec<u32> = view.pads.iter().map(|p| p.id).collect();
        {
            // Tenu jusqu'au bout : une page qui se ferme ne laisse pas celle du cœur ouverte.
            let mut pages = PAGES.locked();
            let Some(w) = pages.watch(page) else { break };
            let next = w.turn(&ids, front, |id| global().heard(id) == Some(true), started.elapsed());
            view.pad = w.pad();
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
                    if global().touch(id).clicked {
                        down.push("pad");
                    }
                    down.sort_unstable();
                    view.down = down;
                }
                Turn::Wait => {}
            }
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
    if let Some(w) = PAGES.locked().shown() {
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
        UNSAVED.store(!done, Ordering::SeqCst);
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
