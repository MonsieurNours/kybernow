//! Les manettes (SDL GameController) : quatre joueurs au plus, dans l'ordre
//! d'arrivée ; vibrations des deux moteurs (et des gâchettes quand la
//! manette en a) ; la manette pilote l'app hors du jeu (croix et stick :
//! flèches, A : OK, B : retour, Y : réglages de l'ordinateur, X : ajouter,
//! Select : rejoindre un partage, L1 / R1 : profil ou rubrique, Start : réglages de l'app) ;
//! manette en souris.
//! Et la conversion des touches du clavier (codes USB de SDL) en scancodes
//! de Windows, ceux qu'attend kynput.
//!
//! Plusieurs ordinateurs à la fois : le routage vers les sessions (branchements sur chacune,
//! boutons et axes à la seule session active, retour au repos, rebranchement quand une session
//! rejoint son ordinateur) est celui du lecteur unique du cœur (`kybernow_core::gamepads`), que la
//! boucle SDL nourrit (`plug`, `unplug`, `button`, `axis`). Ici reste ce que le lecteur n'a pas :
//! les manettes que SDL a ouvertes (vibrations, batterie), l'état montré par l'écran de test, la
//! navigation de l'interface et la manette en souris.

use std::sync::Arc;
use std::time::{Duration, Instant};

use kybernow_core::gamepads;
use kybernow_core::input::pad_extras::{HeldEffects, effect_color};
use kybernow_core::input::pad_view::is_dualsense;
use kybernow_core::input::pad_zone::{PadIdentity, PadZones};
use kybernow_core::input::{InputPipeline, PadAxis, PadButton};
use kybernow_core::kynput_rs::MouseButtonType;

use super::sdl;
use super::session::Shared;
use kybernow_ui::sticks::Stand;
use crate::app::{Nav, PadInfo};

struct Pad {
    ctrl: *mut sdl::SDL_GameController,
    instance: i32,
    slot: usize,
    name: String,
    rumble: bool,
    triggers: bool,
    vendor: u16,
    product: u16,
    buttons: u32,
    axes: [i16; 6],
    /// L'app a été mise de côté depuis le branchement ; les axes qui ont bougé depuis son retour.
    stale: bool,
    moved: [bool; 6],
    motors: (f32, f32),
    motors_until: Instant,
}

#[derive(Default)]
pub struct Pads {
    pads: Vec<Pad>,
    /// Direction tenue au stick (menus) et prochaine répétition.
    held: Option<(Nav, Instant)>,
    sticks_held: bool,
    /// L'app est de côté.
    behind: bool,
    /// Un stick corrigé n'a plus la zone du pointeur : gauche, droit.
    exact: (bool, bool),
    mouse: bool,
    stick: (i16, i16),
    wheel: i16,
    boost: (i16, i16),
    last_step: Option<Instant>,
    wheel_acc: f32,
    /// Celles dont un jeu de l'ordinateur tient les gâchettes ou la lumière.
    game: HeldEffects,
}

/// Boutons dans l'ordre de SDL, le même que `PadButton::ALL` du cœur.
pub fn core_button(which: u8) -> Option<PadButton> {
    PadButton::ALL.get(which as usize).copied()
}

pub fn button(which: u8) -> PadButton {
    core_button(which).unwrap_or(PadButton::ALL[0])
}

/// Axes dans l'ordre de SDL, le même que `PadAxis::ALL`.
pub fn core_axis(which: u8) -> Option<PadAxis> {
    PadAxis::ALL.get(which as usize).copied()
}

impl Pads {
    /// Une manette branchée (index SDL) ; rend son joueur.
    pub fn add(&mut self, index: i32) -> Option<usize> {
        unsafe {
            if sdl::SDL_IsGameController(index) == 0 {
                return None;
            }
            // Déjà ouverte (ajout reçu deux fois), ou plus de place (5e manette) : rien d'ouvert, rien à refermer.
            let instance = sdl::SDL_JoystickGetDeviceInstanceID(index);
            if self.pads.iter().any(|p| p.instance == instance) {
                return None;
            }
            let slot = (0..4).find(|s| !self.pads.iter().any(|p| p.slot == *s))?;
            let ctrl = sdl::SDL_GameControllerOpen(index);
            if ctrl.is_null() {
                return None;
            }
            let joy = sdl::SDL_GameControllerGetJoystick(ctrl);
            let instance = sdl::SDL_JoystickInstanceID(joy);
            if self.pads.iter().any(|p| p.instance == instance) {
                sdl::SDL_GameControllerClose(ctrl);
                return None;
            }
            let name = sdl::pad_name(ctrl);
            let pad = Pad {
                ctrl,
                instance,
                slot,
                name: name.clone(),
                rumble: sdl::SDL_GameControllerHasRumble(ctrl) != 0,
                triggers: sdl::SDL_GameControllerHasRumbleTriggers(ctrl) != 0,
                vendor: sdl::SDL_GameControllerGetVendor(ctrl),
                product: sdl::SDL_GameControllerGetProduct(ctrl),
                buttons: 0,
                axes: [0; 6],
                stale: self.behind,
                moved: [false; 6],
                motors: (0.0, 0.0),
                motors_until: Instant::now(),
            };
            // Gyroscope et accéléromètre (DualSense, DualShock 4) : la partie sur une console les transmet.
            for kind in [sdl::SDL_SENSOR_GYRO, sdl::SDL_SENSOR_ACCEL] {
                if sdl::SDL_GameControllerHasSensor(ctrl, kind) != 0 {
                    sdl::SDL_GameControllerSetSensorEnabled(ctrl, kind, 1);
                }
            }
            log::info!("manettes : J{} {name} ({:04x}:{:04x}), vibrations {}", slot + 1, pad.vendor, pad.product, if pad.rumble { "oui" } else { "non" });
            let serial = {
                let p = sdl::SDL_GameControllerGetSerial(ctrl);
                (!p.is_null()).then(|| std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned())
            };
            gamepads::global().zones().identify(slot as u32, &PadIdentity::new(Some(pad.vendor), Some(pad.product), serial.as_deref()));
            self.pads.push(pad);
            self.pads.sort_by_key(|p| p.slot);
            Some(slot)
        }
    }

    pub fn remove(&mut self, instance: i32) -> Option<usize> {
        let i = self.pads.iter().position(|p| p.instance == instance)?;
        let p = self.pads.remove(i);
        gamepads::global().zones().forget(p.slot as u32);
        self.game.forget(p.slot as u32);
        unsafe { sdl::SDL_GameControllerClose(p.ctrl) };
        log::info!("manettes : J{} débranchée", p.slot + 1);
        Some(p.slot)
    }

    /// La manette telle que SDL la voit. Il tait un stick qui ne bouge pas : sa position se demande. De côté, il ne la suit
    /// plus : il faut alors que chaque axe ait bougé depuis le retour pour savoir où il est.
    pub fn position(&self, slot: usize) -> Option<Stand> {
        let p = self.pads.iter().find(|p| p.slot == slot)?;
        unsafe {
            let mut first = 0i16;
            let begun = !p.stale && sdl::SDL_JoystickGetAxisInitialState(sdl::SDL_GameControllerGetJoystick(p.ctrl), 0, &mut first) != 0;
            let known = |i: usize| begun || p.moved[i] && p.moved[i + 1];
            Some(Stand { who: p.instance, axes: std::array::from_fn(|i| sdl::SDL_GameControllerGetAxis(p.ctrl, i as _)), known: [known(0), known(2)] })
        }
    }

    /// L'app est devant, ou de côté : là, ce que l'on sait des sticks ne vaut plus.
    pub fn set_front(&mut self, front: bool) {
        self.behind = !front;
        if !front { for p in &mut self.pads { (p.stale, p.moved) = (true, [false; 6]) } }
    }

    /// Les axes de cette manette, ses sticks corrigés : pour les menus et la souris. Le jeu reçoit la valeur brute, que le
    /// cœur corrige une fois.
    fn corrected(&self, slot: usize) -> ([i16; 6], PadZones) {
        let zones = gamepads::global().zones().zones(slot as u32).unwrap_or_default();
        (zones.all(&self.pads.iter().find(|p| p.slot == slot).map_or([0; 6], |p| p.axes)), zones)
    }

    /// Un stick s'essaie dans la page « Manettes » : il ne pilote plus les menus, la croix si.
    pub fn hold_sticks(&mut self, on: bool) {
        self.sticks_held = on;
        if on { self.held = None }
    }

    pub fn slot_of(&self, instance: i32) -> Option<usize> {
        self.pads.iter().find(|p| p.instance == instance).map(|p| p.slot)
    }

    pub fn slots(&self) -> Vec<usize> {
        self.pads.iter().map(|p| p.slot).collect()
    }

    pub fn ids(&self, slot: usize) -> (u16, u16) {
        self.pads.iter().find(|p| p.slot == slot).map(|p| (p.vendor, p.product)).unwrap_or((0, 0))
    }

    /// Ce que la manette a au-delà de ses touches (docs/dualsense.md), et sa batterie, pour l'ordinateur.
    pub fn extras(&self, slot: usize) -> (u32, Option<(u8, bool)>) {
        let Some(p) = self.pads.iter().find(|p| p.slot == slot) else { return (0, None) };
        unsafe {
            let motion = sdl::SDL_GameControllerHasSensor(p.ctrl, sdl::SDL_SENSOR_GYRO) != 0;
            let touchpad = sdl::SDL_GameControllerGetNumTouchpads(p.ctrl) > 0;
            let light = sdl::SDL_GameControllerHasLED(p.ctrl) != 0;
            let level = sdl::SDL_JoystickCurrentPowerLevel(sdl::SDL_GameControllerGetJoystick(p.ctrl));
            (gamepads::features_of(Some(p.vendor), Some(p.product), motion, touchpad, light), gamepads::battery_of(level))
        }
    }

    /// Gâchettes, lumière et voyants demandés par un jeu de l'ordinateur : le rapport entier pour une DualSense, sa
    /// couleur pour une autre manette qui a une lumière.
    pub fn game_effect(&mut self, slot: usize, data: &[u8]) {
        let Some(p) = self.pads.iter().find(|p| p.slot == slot) else { return };
        self.game.played(slot as u32, data);
        if is_dualsense((Some(p.vendor), Some(p.product))) {
            self.effect(slot, data);
        } else if let Some([r, g, b]) = effect_color(data) {
            unsafe { sdl::SDL_GameControllerSetLED(p.ctrl, r, g, b) };
        }
    }

    /// L'app se quitte : elle ne lira plus ce que la session en dit. Les manettes qu'un jeu tenait sont rendues avant
    /// que SDL se ferme (il finit d'écrire ce qui attend).
    pub fn give_back(&mut self) {
        for (pad, report) in self.game.give_back() {
            self.game_effect(pad as usize, &report);
        }
    }

    pub fn name(&self, slot: usize) -> String {
        self.pads.iter().find(|p| p.slot == slot).map(|p| p.name.clone()).unwrap_or_default()
    }

    pub fn update(&mut self, slot: usize, is_button: bool, which: u8, down: bool, value: i16) {
        let Some(p) = self.pads.iter_mut().find(|p| p.slot == slot) else { return };
        if is_button {
            if which < 32 {
                if down {
                    p.buttons |= 1 << which;
                } else {
                    p.buttons &= !(1 << which);
                }
            }
        } else if (which as usize) < 6 {
            p.axes[which as usize] = value;
            p.moved[which as usize] = true;
        }
    }

    /// Pour l'écran de test et l'accueil.
    pub fn infos(&self) -> Vec<PadInfo> {
        self.pads
            .iter()
            .map(|p| {
                let on = Instant::now() < p.motors_until;
                let battery = unsafe {
                    match sdl::SDL_JoystickCurrentPowerLevel(sdl::SDL_GameControllerGetJoystick(p.ctrl)) {
                        0 => Some(crate::i18n::tr("batterie vide", "battery empty").to_string()),
                        1 => Some(crate::i18n::tr("batterie faible", "battery low").to_string()),
                        2 => Some(crate::i18n::tr("batterie moyenne", "battery medium").to_string()),
                        3 | 5 => Some(crate::i18n::tr("batterie pleine", "battery full").to_string()),
                        4 => Some(crate::i18n::tr("filaire", "wired").to_string()),
                        _ => None,
                    }
                };
                PadInfo {
                    slot: p.slot,
                    name: p.name.clone(),
                    rumble: p.rumble,
                    trigger_rumble: p.triggers,
                    buttons: p.buttons,
                    axes: p.axes,
                    battery,
                    motors: if on { p.motors } else { (0.0, 0.0) },
                }
            })
            .collect()
    }

    /// La manette pilote l'app (menus, écrans) : une touche de navigation.
    pub fn nav(&mut self, slot: usize, is_button: bool, which: u8, down: bool, value: i16) -> Option<Nav> {
        if is_button {
            if !down {
                return None;
            }
            return match which {
                0 => Some(Nav::Ok),
                1 => Some(Nav::Back),
                2 => Some(Nav::Add),
                3 => Some(Nav::Options),
                // Select (⧉) : « Rejoindre avec un code » (accueil).
                4 => Some(Nav::Join),
                6 => Some(Nav::Menu),
                9 => Some(Nav::PrevTab),
                10 => Some(Nav::NextTab),
                11 => Some(Nav::Up),
                12 => Some(Nav::Down),
                13 => Some(Nav::Left),
                14 => Some(Nav::Right),
                _ => None,
            };
        }
        // Stick gauche : une direction tenue, répétée.
        if which > 1 || self.sticks_held {
            return None;
        }
        let value = self.corrected(slot).0[which as usize];
        let dir = match (which, value) {
            (0, v) if v > 20000 => Some(Nav::Right),
            (0, v) if v < -20000 => Some(Nav::Left),
            (1, v) if v > 20000 => Some(Nav::Down),
            (1, v) if v < -20000 => Some(Nav::Up),
            _ => None,
        };
        match dir {
            Some(d) if self.held.map(|(h, _)| h) != Some(d) => {
                self.held = Some((d, Instant::now() + Duration::from_millis(420)));
                Some(d)
            }
            Some(_) => None,
            None => {
                let axis_dir = |d: Nav| matches!((which, d), (0, Nav::Left | Nav::Right) | (1, Nav::Up | Nav::Down));
                if self.held.is_some_and(|(h, _)| axis_dir(h)) && value.unsigned_abs() < 12000 {
                    self.held = None;
                }
                None
            }
        }
    }

    pub fn repeat_nav(&mut self) -> Option<Nav> {
        let (d, at) = self.held?;
        if Instant::now() >= at {
            self.held = Some((d, Instant::now() + Duration::from_millis(130)));
            return Some(d);
        }
        None
    }

    /// Vibration demandée par le jeu (cœur) : moteurs gros et petit.
    pub fn rumble(&mut self, slot: usize, large: u16, small: u16, duration_ms: i32) {
        let Some(p) = self.pads.iter_mut().find(|p| p.slot == slot) else { return };
        let ms = if duration_ms <= 0 { 5000 } else { duration_ms.min(5000) as u32 };
        unsafe {
            sdl::SDL_GameControllerRumble(p.ctrl, large, small, ms);
        }
        p.motors = (large as f32 / 65535.0, small as f32 / 65535.0);
        p.motors_until = Instant::now() + Duration::from_millis(ms as u64);
    }

    /// Vibration d'une partie sur une console : tenue `duration_ms` (la console envoie 0 et 0 pour arrêter).
    pub fn rumble_exact(&mut self, slot: usize, large: u16, small: u16, duration_ms: i32) {
        let Some(p) = self.pads.iter_mut().find(|p| p.slot == slot) else { return };
        let ms = duration_ms.clamp(0, 60_000) as u32;
        unsafe {
            sdl::SDL_GameControllerRumble(p.ctrl, large, small, ms);
        }
        p.motors = (large as f32 / 65535.0, small as f32 / 65535.0);
        p.motors_until = Instant::now() + Duration::from_millis(ms as u64);
    }

    /// Rapport d'effets de la DualSense (gâchettes adaptatives), par le pilote HIDAPI de SDL.
    pub fn effect(&mut self, slot: usize, data: &[u8]) {
        let Some(p) = self.pads.iter().find(|p| p.slot == slot) else { return };
        let r = unsafe { sdl::SDL_GameControllerSendEffect(p.ctrl, data.as_ptr() as *const std::ffi::c_void, data.len() as std::ffi::c_int) };
        if r != 0 {
            log::debug!("manettes : effet refusé par SDL ({})", sdl::error());
        }
    }

    /// Une DualSense (ou DualSense Edge) branchée par un câble : sa carte son porte les vibrations HD.
    pub fn dualsense_usb(&self) -> bool {
        self.pads.iter().any(|p| {
            p.vendor == 0x054c && matches!(p.product, 0x0ce6 | 0x0df2) && unsafe { sdl::SDL_JoystickCurrentPowerLevel(sdl::SDL_GameControllerGetJoystick(p.ctrl)) } == sdl::SDL_JOYSTICK_POWER_WIRED
        })
    }

    /// Le nombre de manettes ouvertes.
    pub fn count(&self) -> usize {
        self.pads.len()
    }

    /// Les moteurs s'arrêtent : la session qui faisait vibrer les manettes n'est plus l'active. Une
    /// vibration jouée par SDL dure jusqu'à son terme (5 s au plus quand l'ordinateur n'en donne pas) :
    /// le cœur n'envoie plus celles d'une session en arrière-plan, mais ne rattrape pas celle en cours.
    pub fn stop_rumble(&mut self) {
        for p in &mut self.pads {
            unsafe {
                sdl::SDL_GameControllerRumble(p.ctrl, 0, 0, 0);
                if p.triggers {
                    sdl::SDL_GameControllerRumbleTriggers(p.ctrl, 0, 0, 0);
                }
            }
            p.motors = (0.0, 0.0);
            p.motors_until = Instant::now();
        }
    }

    /// « Tester la vibration » (écran des manettes).
    pub fn test_rumble(&mut self, slot: usize, low: u16, high: u16, triggers: bool) {
        let Some(p) = self.pads.iter_mut().find(|p| p.slot == slot) else { return };
        unsafe {
            if triggers {
                sdl::SDL_GameControllerRumbleTriggers(p.ctrl, 0xC000, 0xC000, 600);
            } else {
                sdl::SDL_GameControllerRumble(p.ctrl, low, high, 600);
            }
        }
        p.motors = (low as f32 / 65535.0, high as f32 / 65535.0);
        p.motors_until = Instant::now() + Duration::from_millis(600);
    }

    // MARK: - Manette en souris

    pub fn set_mouse(&mut self, on: bool) {
        self.mouse = on;
        self.stick = (0, 0);
        self.wheel = 0;
        self.last_step = None;
    }

    pub fn mouse_active(&self) -> bool {
        self.mouse && (self.stick.0.unsigned_abs() > 4000 || self.stick.1.unsigned_abs() > 4000 || self.wheel.unsigned_abs() > 6000)
    }

    /// Boutons et axes en souris : stick gauche pointeur (RT plus vite, LT
    /// plus précis), stick droit molette, A clic gauche, X clic droit, B clic
    /// du milieu, comme sur l'Apple TV et Android (docs/link-ui.md,
    /// « Manette en souris », aligné le 02/12/2026 : B était le clic droit, X
    /// celui du milieu). Les boutons de SDL : 0 A, 1 B, 2 X.
    pub fn mouse_input(&mut self, p: &Arc<InputPipeline>, slot: usize, is_button: bool, which: u8, down: bool, value: i16) {
        if is_button {
            let b = match which {
                0 => MouseButtonType::Left,
                2 => MouseButtonType::Right,
                1 => MouseButtonType::Middle,
                _ => return,
            };
            p.mouse_button(b, down);
            return;
        }
        let (axes, zones) = self.corrected(slot);
        self.exact = (zones.left > 0, zones.right > 0);
        match which {
            0 | 1 => self.stick = (axes[0], axes[1]),
            2 | 3 => self.wheel = axes[3],
            4 => self.boost.0 = value,
            5 => self.boost.1 = value,
            _ => {}
        }
    }

    /// Un pas de déplacement du pointeur (à chaque tour de boucle).
    pub fn mouse_step(&mut self, shared: &Arc<Shared>) -> bool {
        let now = Instant::now();
        let dt = self.last_step.map(|t| (now - t).as_secs_f32()).unwrap_or(0.0).min(0.05);
        self.last_step = Some(now);
        if dt <= 0.0 {
            return false;
        }
        let dead = |v: i16, exact: bool| {
            let (f, zone) = (v as f32 / 32767.0, if exact { 0.0 } else { 0.15 });
            if f.abs() < zone { 0.0 } else { f.signum() * ((f.abs() - zone) / (1.0 - zone)).powi(2) }
        };
        let (vx, vy) = (dead(self.stick.0, self.exact.0), dead(self.stick.1, self.exact.0));
        let mut moved = false;
        if vx != 0.0 || vy != 0.0 {
            let (hw, _) = shared.host_size();
            let fast = 1.0 + 2.0 * (self.boost.1.max(0) as f32 / 32767.0);
            let slow = 1.0 - 0.6 * (self.boost.0.max(0) as f32 / 32767.0);
            let speed = 1500.0 * hw as f32 / 1920.0 * fast * slow;
            shared.pointer.move_by((vx * speed * dt) as f64, (vy * speed * dt) as f64);
            moved = true;
        }
        let w = dead(self.wheel, self.exact.1);
        if w != 0.0 {
            self.wheel_acc += w * dt * 12.0;
            if self.wheel_acc.abs() >= 1.0 {
                if let Some(p) = shared.current_input() {
                    p.wheel(0.0, self.wheel_acc.trunc());
                }
                self.wheel_acc = self.wheel_acc.fract();
            }
        }
        moved
    }
}
