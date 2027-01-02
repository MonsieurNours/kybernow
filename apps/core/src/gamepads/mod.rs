//! Les manettes de l'app, lues une seule fois pour toutes ses sessions
//! (plusieurs ordinateurs à la fois, docs/plusieurs-ordinateurs.md).
//!
//! SDL ne s'ouvre qu'une fois par processus : deux chaînes kynput qui liraient
//! chacune les manettes par SDL (Mac, Windows) se voleraient leurs événements,
//! et la seconde les perdrait en silence. Un seul lecteur, ici, repris de
//! celui de l'app Linux (`apps/linux/src/device/pads.rs`) :
//!
//! - **ses manettes** : quatre au plus, numérotées dans l'ordre d'arrivée
//!   (0 à 3, l'identifiant donné à kynput), avec leurs touches tenues et
//!   leurs axes ;
//! - **deux façons de le nourrir** : son propre fil SDL (Mac et Windows, où
//!   rien d'autre n'ouvre SDL : il démarre tout seul avec la première chaîne
//!   d'entrées d'une app dont la libkynput n'a pas de lecteur SDL, et se
//!   ferme 5 s après la dernière, manettes rendues ; [`start_sdl`] le garde
//!   pour toute la vie de l'app), ou les événements de l'app ([`plug`],
//!   [`unplug`], [`button`], [`axis`] : Linux, dont la boucle SDL lit déjà
//!   manettes et fenêtres dans la même file, et où un second lecteur volerait
//!   ses événements) ;
//! - **le routage** : chaque manette est branchée sur la chaîne d'entrées de
//!   chaque session (la Station garde sa manette virtuelle, un jeu ne la perd
//!   pas quand on change d'ordinateur), réannoncée quand une chaîne rejoint
//!   son ordinateur ; appuis et axes ne vont qu'aux chaînes actives
//!   ([`crate::session::Session::set_active`], que le registre
//!   [`crate::focus`] tient pour une seule session), les relâchements à
//!   toutes (un appui parti juste avant un changement de session ne reste
//!   pas tenu) ; une chaîne qui devient inactive remet elle-même ses manettes
//!   au repos (touches relâchées, axes au centre, gâchettes relâchées) ;
//! - **les vibrations** : seulement depuis la session active (une chaîne
//!   inactive les ignore, et arrête en passant derrière celles qu'elle avait
//!   lancées) ; jouées ici avec le fil SDL, par l'app sinon
//!   (`InputPlatform::rumble`, comme avant).
//!
//! Une app à une session se comporte comme avant : sa session est active.
//! Les apps qui lisent leurs manettes elles-mêmes sans passer par ici
//! (Apple TV, iPhone, iPad, Android, webOS) ne changent pas : le lecteur n'a
//! alors aucune manette.

use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use crate::input::pipeline::{GamepadRumble, InputPipeline};
use crate::input::{PadAxis, PadButton, PadId, pad_zone};

pub mod motion;
#[cfg(feature = "sdl")]
mod sdl;

use motion::{MotionTracker, PadMotion, PadTouch};

/// Manettes suivies au plus (joueurs 1 à 4).
pub const MAX_PADS: usize = 4;

/// Une manette vue par le lecteur.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PadInfo {
    /// L'identifiant donné à kynput (fil SDL : 0 à 3 ; Linux : celui de l'app).
    pub id: PadId,
    pub vendor: Option<u16>,
    pub product: Option<u16>,
    /// Le nom donné par SDL (vide quand l'app nourrit le lecteur).
    pub name: String,
    /// Ce qu'elle a au-delà de ses touches ([`crate::input::pad_extras::feature`]).
    pub features: u32,
}

struct Pad {
    info: PadInfo,
    pressed: HashSet<PadButton>,
    /// Corrigés de la zone des sticks ([`pad_zone`]).
    axes: pad_zone::Axes,
    /// Tels que la manette les donne.
    raw: pad_zone::Axes,
    /// Pavé tactile et mouvements (DualSense, DualShock 4), pour la partie
    /// sur une console PlayStation, qui lit l'état ; vers un ordinateur, ils
    /// partent à mesure (docs/dualsense.md).
    touch: PadTouch,
    motion: MotionTracker,
    /// Batterie : pour cent et charge.
    battery: Option<(u8, bool)>,
    since: std::time::Instant,
}

#[derive(Default)]
struct State {
    pads: BTreeMap<PadId, Pad>,
    /// Les chaînes d'entrées des sessions (une par démarrage de l'image).
    targets: Vec<Weak<InputPipeline>>,
}

/// Le lecteur de manettes (un par processus : [`global`] ; les tests en
/// créent d'autres).
#[derive(Default)]
pub struct Gamepads {
    state: Mutex<State>,
    /// La carte son d'une DualSense branchée en USB est ouverte
    /// ([`Self::sound_output`]).
    sound: AtomicBool,
    /// Menu ouvert par-dessus le jeu ([`Self::hold_extras`]).
    extras_held: AtomicBool,
    /// Sticks qui bougent tout seuls : la zone de chaque manette.
    zones: Arc<pad_zone::Table>,
    /// La page « Manettes » ouverte, et depuis quand.
    page: Mutex<Option<(PadId, pad_zone::Page, std::time::Instant)>>,
}

/// Temps laissé à une manette immobile pour donner sa première position.
const FIRST_POSITION: std::time::Duration = std::time::Duration::from_millis(500);

/// Ce qu'une manette a au-delà de ses touches, d'après ce que SDL en dit : un
/// gyroscope, un pavé tactile, une lumière. Gâchettes adaptatives, voyants et
/// touche du micro : ceux d'une DualSense. Une manette qui n'a rien de tout
/// cela rend 0 : l'ordinateur n'en apprend rien.
pub fn features_of(vendor: Option<u16>, product: Option<u16>, motion: bool, touchpad: bool, light: bool) -> u32 {
    use crate::input::pad_extras::feature;
    let mut f = 0;
    for (has, bit) in [(motion, feature::MOTION), (touchpad, feature::TOUCHPAD), (light, feature::LIGHTBAR)] {
        if has {
            f |= bit;
        }
    }
    if crate::input::pad_view::is_dualsense((vendor, product)) {
        f |= feature::TRIGGERS | feature::PLAYER_LEDS | feature::MUTE;
    }
    if f != 0 { f | feature::BATTERY } else { 0 }
}

impl State {
    /// Ce que l'ordinateur apprend d'une manette : avec `sound`, la DualSense
    /// joue aussi vibrations HD et haut-parleur. À deux DualSense, rien ne dit
    /// laquelle est la carte son : aucune, plutôt que la mauvaise.
    fn told(&self, sound: bool) -> Vec<(PadId, u32)> {
        use crate::input::pad_extras::feature;
        let dualsense = |p: &Pad| crate::input::pad_view::is_dualsense((p.info.vendor, p.info.product));
        let alone = sound && self.pads.values().filter(|p| dualsense(p)).count() == 1;
        let plays = |p: &Pad| if alone && dualsense(p) { feature::HD_HAPTICS | feature::SPEAKER } else { 0 };
        self.pads.iter().map(|(&id, p)| (id, p.info.features | plays(p))).collect()
    }
}

impl Gamepads {
    pub fn new() -> Self {
        Self::default()
    }

    /// L'app a ouvert, ou fermé, la carte son de la DualSense branchée en USB
    /// (`playstation::dualsense::HdHaptics`).
    pub(crate) fn sound_output(&self, on: bool) {
        self.sound.store(on, Ordering::SeqCst);
        self.tell();
    }

    /// Dit à chaque session ce que les manettes ont : rien ne part si rien n'a
    /// changé.
    fn tell(&self) {
        let told = self.state.lock().unwrap().told(self.sound.load(Ordering::SeqCst));
        for t in self.targets() {
            for &(id, features) in &told {
                t.gamepad_features(id, features);
            }
        }
    }

    /// Les chaînes vivantes (pas arrêtées), hors du verrou pour les appels.
    fn targets(&self) -> Vec<Arc<InputPipeline>> {
        let mut state = self.state.lock().unwrap();
        state.targets.retain(|w| w.upgrade().is_some_and(|p| !p.is_stopped()));
        state.targets.iter().filter_map(Weak::upgrade).collect()
    }

    /// La chaîne d'entrées d'une session (à chaque démarrage de l'image) :
    /// elle recevra les manettes, branchées quand elle rejoindra son
    /// ordinateur ([`Self::connected`]).
    pub fn attach(&self, input: &Arc<InputPipeline>) {
        input.set_reader_attached(true);
        let mut state = self.state.lock().unwrap();
        state.targets.retain(|w| w.upgrade().is_some_and(|p| !p.is_stopped()));
        if !state.targets.iter().any(|w| w.as_ptr() == Arc::as_ptr(input)) {
            state.targets.push(Arc::downgrade(input));
        }
    }

    /// Une chaîne rejoint son ordinateur (début de l'image, reconnexion) :
    /// les manettes présentes y sont branchées.
    pub fn connected(&self, input: &InputPipeline) {
        let (pads, told) = {
            let state = self.state.lock().unwrap();
            let pads: Vec<(PadInfo, Option<(u8, bool)>)> = state.pads.values().map(|p| (p.info.clone(), p.battery)).collect();
            (pads, state.told(self.sound.load(Ordering::SeqCst)))
        };
        for ((p, battery), (_, features)) in pads.into_iter().zip(told) {
            input.gamepad_plug(p.id, p.vendor, p.product);
            input.gamepad_features(p.id, features);
            if let Some((percent, charging)) = battery {
                input.gamepad_battery(p.id, percent, charging);
            }
        }
    }

    /// Une manette branchée : sur toutes les sessions.
    pub fn plug(&self, id: PadId, vendor: Option<u16>, product: Option<u16>) {
        self.plug_with(id, vendor, product, String::new(), 0);
    }

    /// Une manette branchée, avec ce qu'elle a au-delà de ses touches.
    pub fn plug_with(&self, id: PadId, vendor: Option<u16>, product: Option<u16>, name: String, features: u32) {
        let info = PadInfo { id, vendor, product, name, features };
        let pad = Pad { info, pressed: HashSet::new(), axes: [0; 6], raw: [0; 6], touch: PadTouch::default(), motion: MotionTracker::default(), battery: None, since: std::time::Instant::now() };
        self.state.lock().unwrap().pads.insert(id, pad);
        for t in self.targets() {
            t.gamepad_plug(id, vendor, product);
        }
        self.tell();
    }

    /// Une manette débranchée : de toutes les sessions.
    pub fn unplug(&self, id: PadId) {
        if self.state.lock().unwrap().pads.remove(&id).is_none() {
            return;
        }
        for t in self.targets() {
            t.gamepad_unplug(id);
        }
        self.tell();
    }

    /// Une touche : un appui à la session active, un relâchement à toutes
    /// (une chaîne qui n'avait rien reçu l'ignore côté ordinateur).
    pub fn button(&self, id: PadId, button: PadButton, pressed: bool) {
        {
            let mut state = self.state.lock().unwrap();
            let Some(pad) = state.pads.get_mut(&id) else { return };
            if pressed {
                pad.pressed.insert(button);
            } else {
                pad.pressed.remove(&button);
            }
        }
        for t in self.targets().into_iter().filter(|t| !pressed || t.is_active()) {
            t.gamepad_button(id, button, pressed);
        }
    }

    /// Le fil SDL se ferme : ses manettes sont oubliées (sans les débrancher
    /// des sessions : il n'y en a plus).
    #[cfg_attr(not(feature = "sdl"), allow(dead_code))]
    pub(crate) fn forget_all(&self) {
        self.state.lock().unwrap().pads.clear();
    }

    /// Un axe, tel que la manette le donne : corrigé de la zone de son stick,
    /// puis à la session active (filtré et regroupé par sa chaîne).
    pub fn axis(&self, id: PadId, axis: PadAxis, value: i16) {
        let zones = self.zones.zones(id);
        let raw = {
            let mut state = self.state.lock().unwrap();
            let Some(pad) = state.pads.get_mut(&id) else { return };
            pad.raw[pad_zone::index(axis)] = value;
            match zones {
                None => pad.axes[pad_zone::index(axis)] = value,
                Some(z) => z.changed(&pad.raw, axis).for_each(|(a, v)| pad.axes[pad_zone::index(a)] = v),
            }
            pad.raw
        };
        for t in self.targets().into_iter().filter(|t| t.is_active()) {
            match zones {
                None => t.axes_in(id, [(axis, value)]),
                Some(z) => t.axes_in(id, z.changed(&raw, axis)),
            }
        }
    }

    /// Les zones de cette manette (page « Manettes », docs/manettes.md) :
    /// elles valent tout de suite, même pour un stick qui ne bouge plus. À
    /// l'app de garder ensuite [`pad_zone::Table::json`].
    pub fn set_zones(&self, key: &pad_zone::PadIdentity, zones: pad_zone::PadZones) {
        for id in self.zones.set(key, zones) {
            let read_here = {
                let mut state = self.state.lock().unwrap();
                state.pads.get_mut(&id).map(|pad| {
                    let now = self.zones.zones(id).unwrap_or_default().all(&pad.raw);
                    (std::mem::replace(&mut pad.axes, now), now)
                })
            };
            for t in self.targets().into_iter().filter(|t| t.is_active()) {
                match read_here {
                    Some((before, now)) => t.axes_in(id, (0..6).filter(|i| before[*i] != now[*i]).map(|i| (PadAxis::ALL[i], now[i]))),
                    // L'app lit cette manette elle-même : sa chaîne la connaît.
                    None => t.zones_changed(id),
                }
            }
        }
    }

    /// La page « Manettes » s'ouvre sur cette manette, ou en change.
    pub fn page_open(&self, id: PadId) {
        *self.page.lock().unwrap() = Some((id, pad_zone::Page::default(), std::time::Instant::now()));
    }

    pub fn page_close(&self) {
        *self.page.lock().unwrap() = None;
    }

    /// « Corriger ce stick », « Refaire la mesure ».
    pub fn page_measure(&self, part: pad_zone::Part) {
        if let Some((_, page, since)) = &mut *self.page.lock().unwrap() {
            page.measure(part, since.elapsed());
        }
    }

    /// La page de réglage est ouverte sur ce stick, ou sur la liste (`None`).
    pub fn page_adjust(&self, part: Option<pad_zone::Part>) {
        if let Some((_, page, _)) = &mut *self.page.lock().unwrap() {
            page.adjust(part);
        }
    }

    /// « Annuler », Retour.
    pub fn page_cancel(&self) {
        if let Some((_, page, _)) = &mut *self.page.lock().unwrap() {
            page.cancel();
        }
    }

    /// Une image de la page, avec la position brute de la manette : ce qu'elle
    /// montre. Une zone mesurée ou agrandie est posée ; à l'app de la garder.
    pub fn page_tick(&self, raw: &pad_zone::Axes) -> pad_zone::Shown {
        let mut open = self.page.lock().unwrap();
        let Some((id, page, since)) = &mut *open else { return Default::default() };
        let Some(key) = self.zones.identity(*id) else { return Default::default() };
        let shown = page.tick(raw, self.zones.kept(&key), since.elapsed());
        drop(open);
        if shown.changed {
            self.set_zones(&key, shown.zones);
        }
        shown
    }

    /// La barre, « Remettre comme avant » : la zone d'un stick.
    pub fn set_zone(&self, id: PadId, part: pad_zone::Part, zone: u8) {
        if let Some(key) = self.zones.identity(id) {
            self.set_zones(&key, self.zones.kept(&key).with(part, zone));
        }
    }

    /// Les zones des manettes de l'app.
    pub fn zones(&self) -> &Arc<pad_zone::Table> {
        &self.zones
    }

    /// Les six axes tels que la manette les donne : le cadran de la page
    /// « Manettes », la mesure.
    pub fn raw_axes(&self, id: PadId) -> pad_zone::Axes {
        self.state.lock().unwrap().pads.get(&id).map(|p| p.raw).unwrap_or_default()
    }

    /// La position des sticks est connue (`None` : manette absente) : l'un
    /// n'est pas à zéro, ou la manette a eu le temps de le dire.
    pub fn heard(&self, id: PadId) -> Option<bool> {
        self.state.lock().unwrap().pads.get(&id).map(|p| p.raw[..4].iter().any(|v| *v != 0) || p.since.elapsed() >= FIRST_POSITION)
    }

    /// Batterie : pour cent et charge ; `None` : inconnue.
    pub fn battery_level(&self, id: PadId) -> Option<(u8, bool)> {
        self.state.lock().unwrap().pads.get(&id)?.battery
    }

    /// Les manettes présentes.
    pub fn pads(&self) -> Vec<PadInfo> {
        self.state.lock().unwrap().pads.values().map(|p| p.info.clone()).collect()
    }

    /// L'app pilote son menu à la manette (`true`) : mouvements, doigts et
    /// clics du pavé ne vont plus à l'ordinateur, qui voit la manette posée.
    /// L'état lu par une partie sur une console suit toujours. Sans effet si
    /// rien ne change : à appeler à chaque tour de boucle.
    pub fn hold_extras(&self, held: bool) {
        if self.extras_held.swap(held, Ordering::SeqCst) == held || !held {
            return;
        }
        for t in self.targets() {
            t.gamepad_extras_rest();
        }
    }

    fn extras_go(&self) -> bool {
        !self.extras_held.load(Ordering::SeqCst)
    }

    /// Clic du pavé tactile : comme une touche, un appui à la session active,
    /// un relâchement à toutes.
    pub fn touch_click(&self, id: PadId, pressed: bool) {
        match self.state.lock().unwrap().pads.get_mut(&id) {
            Some(pad) => pad.touch.clicked = pressed,
            None => return,
        }
        for t in self.targets().into_iter().filter(|t| !pressed || (t.is_active() && self.extras_go())) {
            t.gamepad_touch_click(id, pressed);
        }
    }

    /// Un doigt (0 ou 1) posé à `(x, y)` (de 0 à 1), ou levé.
    pub fn touch_finger(&self, id: PadId, finger: usize, at: Option<(f32, f32)>) {
        match self.state.lock().unwrap().pads.get_mut(&id).and_then(|p| p.touch.fingers.get_mut(finger)) {
            Some(f) => *f = at,
            None => return,
        }
        for t in self.targets().into_iter().filter(|t| at.is_none() || (t.is_active() && self.extras_go())) {
            t.gamepad_finger(id, finger, at);
        }
    }

    /// La touche du micro de la manette (DualSense).
    pub fn mute(&self, id: PadId, pressed: bool) {
        for t in self.targets().into_iter().filter(|t| !pressed || (t.is_active() && self.extras_go())) {
            t.gamepad_mute(id, pressed);
        }
    }

    /// Batterie de la manette : 0 à 100 et charge.
    pub fn battery(&self, id: PadId, percent: u8, charging: bool) {
        match self.state.lock().unwrap().pads.get_mut(&id) {
            Some(pad) if pad.battery != Some((percent, charging)) => pad.battery = Some((percent, charging)),
            _ => return,
        }
        for t in self.targets() {
            t.gamepad_battery(id, percent, charging);
        }
    }

    /// Mesure du gyroscope (rad/s) ou de l'accéléromètre (m/s²).
    pub fn sensor(&self, id: PadId, gyro: bool, data: [f32; 3], timestamp_us: u64) {
        if let Some(pad) = self.state.lock().unwrap().pads.get_mut(&id) {
            if gyro {
                pad.motion.gyro(data, timestamp_us);
            } else {
                pad.motion.accel(data, timestamp_us);
            }
        }
        if !self.extras_go() {
            return;
        }
        for t in self.targets().into_iter().filter(|t| t.is_active()) {
            t.gamepad_sensor(id, gyro, data, timestamp_us);
        }
    }

    /// Un ordinateur se sert des mouvements d'une manette.
    #[cfg_attr(not(feature = "sdl"), allow(dead_code))]
    pub(crate) fn motion_wanted(&self) -> bool {
        self.targets().iter().any(|t| t.is_active() && t.pad_reports().iter().any(|p| p.works & crate::input::pad_extras::feature::MOTION != 0))
    }

    /// Le pavé tactile d'une manette.
    pub fn touch(&self, id: PadId) -> PadTouch {
        self.state.lock().unwrap().pads.get(&id).map(|p| p.touch).unwrap_or_default()
    }

    /// Les mouvements d'une manette, si elle en mesure.
    pub fn motion(&self, id: PadId) -> Option<PadMotion> {
        self.state.lock().unwrap().pads.get(&id).filter(|p| p.motion.active()).map(|p| p.motion.motion())
    }

    /// Touches tenues d'une manette.
    pub fn pressed(&self, id: PadId) -> HashSet<PadButton> {
        self.state.lock().unwrap().pads.get(&id).map(|p| p.pressed.clone()).unwrap_or_default()
    }

    /// Les six axes d'une manette, corrigés de ses zones, dans l'ordre de
    /// [`PadAxis::ALL`].
    pub fn axes(&self, id: PadId) -> [i16; 6] {
        self.state.lock().unwrap().pads.get(&id).map(|p| p.axes).unwrap_or_default()
    }
}

/// Niveau de batterie de SDL (`SDL_JoystickPowerLevel`) en pour cent et
/// charge ; `None` : inconnu.
pub fn battery_of(level: i32) -> Option<(u8, bool)> {
    match level {
        0 => Some((5, false)),
        1 => Some((20, false)),
        2 => Some((70, false)),
        3 => Some((100, false)),
        // Branchée.
        4 => Some((100, true)),
        _ => None,
    }
}

/// Le lecteur du processus.
pub fn global() -> &'static Gamepads {
    static GLOBAL: OnceLock<Gamepads> = OnceLock::new();
    GLOBAL.get_or_init(|| Gamepads { zones: pad_zone::global().clone(), ..Gamepads::default() })
}

/// Le fil SDL du lecteur (Mac, Windows), gardé pour toute la vie de l'app :
/// les manettes sont lues par SDL (GameController) sur un fil du cœur,
/// `kybernow-manettes`, et routées vers les sessions ; les vibrations de la
/// session active y sont jouées. Inutile d'ordinaire : le fil démarre tout
/// seul avec la première chaîne d'entrées et se ferme 5 s après la dernière
/// (SDL garde les manettes qu'il a ouvertes : diode de joueur, mode HIDAPI
/// des manettes Sony et Nintendo) ; ne l'appeler que pour lire les manettes
/// hors session. Seulement si rien d'autre n'ouvre SDL dans l'app (pas sous
/// Linux) et avec une libkynput construite sans son lecteur SDL. `false` :
/// cœur construit sans SDL (feature `sdl`), libkynput qui a encore son
/// lecteur SDL (les deux se voleraient leurs événements : ses manettes
/// restent alors celles de kynput), ou SDL n'a pas pu s'ouvrir.
pub fn start_sdl() -> bool {
    #[cfg(feature = "sdl")]
    {
        let probe = kynput_rs::Pipeline::new(kynput_rs::Config::default_client());
        if probe.produces_type(kynput_rs::InputType::GamepadEvent) {
            log::warn!("manettes : libkynput a encore son lecteur SDL, celui du cœur ne démarre pas (construire libkynput sans SDL)");
            return false;
        }
        drop(probe);
        sdl::start(true)
    }
    #[cfg(not(feature = "sdl"))]
    {
        log::warn!("manettes : cœur construit sans SDL, aucun lecteur");
        false
    }
}

/// Une chaîne d'entrées lit ses manettes par le fil SDL (elle a vu que
/// libkynput n'a pas de lecteur SDL) : il démarre s'il ne tourne pas.
pub(crate) fn hold_sdl() {
    #[cfg(feature = "sdl")]
    sdl::acquire();
}

/// Cette chaîne s'arrête : sans plus aucune, le fil SDL se ferme 5 s après.
pub(crate) fn release_sdl() {
    #[cfg(feature = "sdl")]
    sdl::release();
}

/// Une page montre les manettes hors session : le fil SDL tourne, et relit la
/// position des sticks à chaque tour ([`sdl::watch`]). À rappeler au moins
/// toutes les deux secondes, hors du fil de l'interface (SDL peut avoir à
/// s'ouvrir). Faux : pas de lecteur SDL ici.
pub fn keep_reading() -> bool {
    #[cfg(feature = "sdl")]
    {
        sdl::watch()
    }
    #[cfg(not(feature = "sdl"))]
    {
        false
    }
}

/// « Faire vibrer », hors session, par le fil SDL.
pub fn shake(id: PadId, large_motor: u16, small_motor: u16, ms: u32) {
    #[cfg(feature = "sdl")]
    sdl::rumble(GamepadRumble { id, large_motor, small_motor, duration_ms: ms.min(5_000) as i32 });
    #[cfg(not(feature = "sdl"))]
    let _ = (id, large_motor, small_motor, ms);
}

/// Le cœur sait lire les manettes par SDL (feature `sdl` : Mac, Windows).
pub fn sdl_compiled() -> bool {
    cfg!(feature = "sdl")
}

/// Le fil SDL du lecteur tourne.
pub fn sdl_running() -> bool {
    #[cfg(feature = "sdl")]
    {
        sdl::running()
    }
    #[cfg(not(feature = "sdl"))]
    {
        false
    }
}

/// Manette branchée (Linux : l'app nourrit le lecteur).
pub fn plug(id: PadId, vendor: Option<u16>, product: Option<u16>) {
    global().plug(id, vendor, product);
}

/// Manette débranchée (Linux).
pub fn unplug(id: PadId) {
    global().unplug(id);
}

/// Manette branchée, avec ce qu'elle a au-delà de ses touches (Linux) :
/// [`crate::input::pad_extras::feature`].
pub fn plug_with_features(id: PadId, vendor: Option<u16>, product: Option<u16>, features: u32) {
    global().plug_with(id, vendor, product, String::new(), features);
}

/// Touche de manette (Linux), à la session active.
pub fn button(id: PadId, button: PadButton, pressed: bool) {
    global().button(id, button, pressed);
}

/// Axe de manette (Linux), à la session active.
pub fn axis(id: PadId, axis: PadAxis, value: i16) {
    global().axis(id, axis, value);
}

/// Les manettes présentes.
pub fn pads() -> Vec<PadInfo> {
    global().pads()
}

/// Le retour des manettes joué par l'app elle-même (webOS, Linux, Android… :
/// les apps qui nourrissent le lecteur par [`plug`], [`button`], [`axis`]).
/// Sans fil SDL dans le cœur, la partie sur une console PlayStation n'a pas
/// d'`InputPlatform` à qui donner ses vibrations et les gâchettes adaptatives
/// de la DualSense : elle les donne ici ([`set_app_feedback`]).
pub trait AppFeedback: Send + Sync {
    /// Vibration des deux moteurs (`duration_ms` 0 : arrêt).
    fn rumble(&self, r: GamepadRumble);
    /// Rapport d'effets de la DualSense (`DS5EffectsState_t` de SDL, 47
    /// octets : gâchettes adaptatives), pour `SDL_GameControllerSendEffect`.
    fn effect(&self, _id: PadId, _data: &[u8]) {}
}

fn app_feedback() -> &'static Mutex<Option<Arc<dyn AppFeedback>>> {
    static FEEDBACK: OnceLock<Mutex<Option<Arc<dyn AppFeedback>>>> = OnceLock::new();
    FEEDBACK.get_or_init(|| Mutex::new(None))
}

/// Pose (ou retire) ce qui joue le retour des manettes quand le fil SDL du
/// cœur ne tourne pas. À poser le temps d'une partie sur une console
/// seulement : pendant une session d'ordinateur, l'app joue déjà les
/// vibrations par `InputPlatform::rumble`, et les recevrait deux fois.
pub fn set_app_feedback(f: Option<Arc<dyn AppFeedback>>) {
    *app_feedback().lock().unwrap() = f;
}

fn to_app() -> Option<Arc<dyn AppFeedback>> {
    if sdl_running() {
        return None;
    }
    app_feedback().lock().unwrap().clone()
}

/// Effet propre à la manette `id` (rapport d'effets de la DualSense :
/// gâchettes adaptatives), joué par le fil SDL s'il tourne, sinon par l'app
/// ([`set_app_feedback`]).
pub(crate) fn effect(id: PadId, data: Vec<u8>) {
    if let Some(f) = to_app() {
        f.effect(id, &data);
        return;
    }
    #[cfg(feature = "sdl")]
    sdl::effect(id, data);
    #[cfg(not(feature = "sdl"))]
    let _ = (id, data);
}

/// Vibration demandée par l'ordinateur de la session active ou par la
/// console : jouée par le fil SDL s'il tourne, sinon par l'app
/// ([`set_app_feedback`] ; pour un ordinateur, `InputPlatform::rumble`).
pub(crate) fn rumble(r: GamepadRumble) {
    if let Some(f) = to_app() {
        f.rumble(r);
        return;
    }
    #[cfg(feature = "sdl")]
    sdl::rumble(r);
    #[cfg(not(feature = "sdl"))]
    let _ = r;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::clock::ManualClock;
    use crate::input::packet_queue::tests::Host;
    use crate::input::pipeline::{InputPlatform, Options};
    use crate::input::pointer_layer::PointerLayer;
    use std::time::Duration;

    struct Quiet;
    impl InputPlatform for Quiet {}

    fn chain(clock: &Arc<ManualClock>) -> (Arc<InputPipeline>, Arc<Host>) {
        let host = Arc::new(Host::default());
        let pointer = Arc::new(PointerLayer::new(clock.clone(), true));
        let p = InputPipeline::new_with_sink(
            Options { display_id: 1, host_size: (1920, 1080), clipboard: None, gamepads_from_app: true },
            pointer,
            Arc::new(Quiet),
            clock.clone(),
            host.clone(),
        );
        (p, host)
    }

    fn elapse(clock: &ManualClock, chains: &[&Arc<InputPipeline>], ms: u64) {
        for _ in 0..ms {
            clock.advance(Duration::from_millis(1));
            for c in chains {
                c.poll();
            }
        }
    }

    #[test]
    fn branchees_partout_touches_a_la_session_active() {
        let clock = Arc::new(ManualClock::new());
        let pads = Gamepads::new();
        let (a, host_a) = chain(&clock);
        let (b, host_b) = chain(&clock);
        pads.attach(&a);
        pads.attach(&b);
        pads.attach(&a);
        b.set_active(false);
        pads.plug(0, Some(0x054C), Some(0x0CE6));
        assert_eq!(host_a.received().len(), 1, "branchée sur la session active");
        assert_eq!(host_b.received().len(), 1, "et sur l'autre : la Station garde sa manette");
        pads.button(0, PadButton::A, true);
        pads.axis(0, PadAxis::LeftX, 12_000);
        elapse(&clock, &[&a, &b], 4);
        assert_eq!(host_a.received()[1..], ["manette 0 A appuyée".to_string(), format!("axe 0 {} 12000", PadAxis::LeftX.to_u32())]);
        assert_eq!(host_b.received().len(), 1, "rien d'autre pour la session pas active");
        assert_eq!(pads.pressed(0).len(), 1);
        assert_eq!(pads.axes(0)[0], 12_000);
        // Une touche inconnue (manette jamais branchée) : rien.
        pads.button(7, PadButton::B, true);
        assert_eq!(host_a.received().len(), 3);
    }

    /// Lue par le cœur (Mac, Windows, Linux) : la zone est appliquée une fois,
    /// pour l'ordinateur comme pour une partie sur une console.
    #[test]
    fn stick_qui_bouge_tout_seul() {
        use pad_zone::{PadIdentity, PadZones, Part};
        let clock = Arc::new(ManualClock::new());
        let pads = Gamepads::new();
        let (a, host) = chain(&clock);
        pads.attach(&a);
        let key = PadIdentity::new(Some(0x054C), Some(0x0CE6), Some("a0:ab"));
        pads.zones().identify(0, &key);
        pads.plug(0, Some(0x054C), Some(0x0CE6));
        // Le dernier envoi de l'axe (ceux d'une tranche partent sans ordre).
        let axis = format!("axe 0 {}", PadAxis::LeftX.to_u32());
        let sent = || host.received().iter().filter_map(|r| r.strip_prefix(&axis).map(str::to_string)).last().unwrap();
        pads.axis(0, PadAxis::LeftX, 4_500);
        elapse(&clock, &[&a], 4);
        assert_eq!((pads.axes(0)[0], sent().as_str()), (4_500, " 4500"));
        pads.set_zones(&key, PadZones::default().with(Part::Left, 18));
        elapse(&clock, &[&a], 4);
        assert_eq!(sent(), " 0", "sans attendre que le stick bouge");
        assert_eq!((pads.axes(0)[0], pads.raw_axes(0)[0]), (0, 4_500), "console : corrigé ; cadran : la vraie position");
        pads.axis(0, PadAxis::LeftX, 20_000);
        elapse(&clock, &[&a], 4);
        let (x, _) = pad_zone::stick((20_000, 0), 18);
        assert_eq!(pads.axes(0)[0], x);
        assert_eq!(sent(), format!(" {x}"), "corrigé une fois, pas deux");
        pads.set_zones(&key, PadZones::default());
        elapse(&clock, &[&a], 4);
        assert_eq!(sent(), " 20000");
    }

    /// Ce que coûtent un bouton et un axe dans le cœur, de la manette à la file
    /// d'envoi (docs/manettes.md, « Délai ») :
    /// `cargo test --release -p kybernow-core delai_des_manettes -- --ignored --nocapture`.
    #[test]
    #[ignore = "mesure, à lancer à la main"]
    fn delai_des_manettes() {
        struct Void;
        impl crate::input::PacketSink for Void {
            fn consume(&self, _: crate::input::OwnedPacket) -> bool {
                true
            }
        }
        let clock = Arc::new(ManualClock::new());
        let pointer = Arc::new(PointerLayer::new(clock.clone(), true));
        let options = Options { display_id: 1, host_size: (1920, 1080), clipboard: None, gamepads_from_app: true };
        let input = InputPipeline::new_with_sink(options, pointer, Arc::new(Quiet), clock.clone(), Arc::new(Void));
        let pads = Gamepads::new();
        pads.attach(&input);
        pads.plug(0, Some(0x054C), Some(0x0CE6));
        // Par paquets de cent appels : l'horloge n'en voit pas un seul.
        let cost = |f: &dyn Fn(i32)| {
            let mut ns: Vec<f64> = (0..5_000)
                .map(|n| {
                    let start = std::time::Instant::now();
                    for i in 0..100 {
                        f(n * 100 + i);
                    }
                    let took = start.elapsed().as_nanos() as f64 / 100.0;
                    clock.advance(Duration::from_millis(4));
                    input.poll();
                    took
                })
                .collect();
            ns.sort_by(f64::total_cmp);
            (ns[ns.len() / 2], ns[ns.len() * 99 / 100])
        };
        let button = |i: i32| pads.button(0, PadButton::A, i % 2 == 0);
        let axis = |i: i32| pads.axis(0, PadAxis::ALL[(i % 2) as usize], ((i * 509) % 30_000) as i16);
        cost(&button);
        let show = |what: &str| {
            let (b, a) = (cost(&button), cost(&axis));
            println!("{what} : bouton {:.0} ns (99 % : {:.0}), axe {:.0} ns (99 % : {:.0})", b.0, b.1, a.0, a.1);
        };
        for _ in 0..3 {
            show("sans zone");
        }
        // AVEC-ZONE
        let key = pad_zone::PadIdentity::new(Some(0x054C), Some(0x0CE6), None);
        pads.zones().identify(0, &key);
        pads.set_zones(&key, pad_zone::PadZones::default().with(pad_zone::Part::Left, 18));
        for _ in 0..3 {
            show("zone de 18 %");
        }
        // FIN
    }

    #[test]
    fn changement_de_session_repos_puis_suite_ailleurs() {
        let clock = Arc::new(ManualClock::new());
        let pads = Gamepads::new();
        let (a, host_a) = chain(&clock);
        let (b, host_b) = chain(&clock);
        pads.attach(&a);
        pads.attach(&b);
        b.set_active(false);
        pads.plug(1, None, None);
        pads.button(1, PadButton::RightShoulder, true);
        pads.axis(1, PadAxis::RightTrigger, 30_000);
        elapse(&clock, &[&a, &b], 4);
        host_a.clear();
        host_b.clear();
        // Ordinateur suivant : l'ancienne remet tout au repos, la nouvelle reçoit la suite.
        a.set_active(false);
        b.set_active(true);
        let got = host_a.received();
        assert_eq!(got[0], "manette 1 RightShoulder relâchée", "touche tenue relâchée");
        assert_eq!(got.len(), 1 + 6, "puis les six axes au repos");
        assert!(got[1..].iter().all(|r| r.ends_with(" 0")));
        pads.axis(1, PadAxis::RightTrigger, 20_000);
        elapse(&clock, &[&a, &b], 4);
        assert_eq!(host_a.received().len(), 7, "plus rien pour l'ancienne");
        assert_eq!(host_b.received(), [format!("axe 1 {} 20000", PadAxis::RightTrigger.to_u32())]);
    }

    #[test]
    fn rebranchees_quand_la_chaine_rejoint_son_ordinateur() {
        let clock = Arc::new(ManualClock::new());
        let pads = Gamepads::new();
        pads.plug(2, Some(0x045E), Some(0x0B13));
        let (a, host_a) = chain(&clock);
        pads.attach(&a);
        assert!(host_a.received().is_empty(), "rien avant que la chaîne rejoigne l'ordinateur");
        pads.connected(&a);
        assert_eq!(host_a.received().len(), 1, "la manette présente est branchée");
        // Image relancée : chaîne neuve, l'ancienne arrêtée n'est plus servie.
        a.stop();
        let (a2, host_a2) = chain(&clock);
        pads.attach(&a2);
        pads.connected(&a2);
        pads.button(2, PadButton::X, true);
        assert_eq!(host_a2.received().len(), 2);
        assert_eq!(host_a.received().len(), 1);
        pads.unplug(2);
        assert_eq!(host_a2.received().len(), 3, "débranchée");
        assert!(pads.pads().is_empty());
    }

    /// Avec une libkynput qui a encore son lecteur SDL (celle du rootfs des
    /// tests tant que build-kyclient.sh ne l'a pas refaite), le lecteur du
    /// cœur refuse de démarrer : les deux se voleraient leurs événements.
    /// Avec une libkynput sans SDL, rien n'est essayé ici (SDL ouvrirait les
    /// manettes de la machine).
    #[cfg(feature = "sdl")]
    #[test]
    fn fil_sdl_refuse_a_cote_de_celui_de_kynput() {
        let kynput_has_sdl = kynput_rs::Pipeline::new(kynput_rs::Config::default_client()).produces_type(kynput_rs::InputType::GamepadEvent);
        if kynput_has_sdl {
            assert!(!start_sdl());
            assert!(!sdl_running());
        }
    }

    #[test]
    fn vibrations_seulement_de_la_session_active() {
        use std::sync::Mutex as M;
        #[derive(Default)]
        struct Rumbles(M<Vec<GamepadRumble>>);
        impl InputPlatform for Rumbles {
            fn rumble(&self, r: GamepadRumble) {
                self.0.lock().unwrap().push(r);
            }
        }
        let clock = Arc::new(ManualClock::new());
        let rumbles = Arc::new(Rumbles::default());
        let pointer = Arc::new(PointerLayer::new(clock.clone(), true));
        let p = InputPipeline::new_with_sink(
            Options { display_id: 1, host_size: (1920, 1080), clipboard: None, gamepads_from_app: true },
            pointer,
            rumbles.clone(),
            clock.clone(),
            Arc::new(Host::default()),
        );
        let r = GamepadRumble { id: 0, large_motor: 40_000, small_motor: 0, duration_ms: 100 };
        let quiet = GamepadRumble { id: 1, large_motor: 0, small_motor: 0, duration_ms: 0 };
        p.rumble_received(r);
        p.rumble_received(quiet);
        p.set_active(false);
        let stop = GamepadRumble { id: 0, large_motor: 0, small_motor: 0, duration_ms: 0 };
        assert_eq!(*rumbles.0.lock().unwrap(), [r, quiet, stop], "en passant derrière, la vibration lancée par cette session s'arrête");
        p.rumble_received(r);
        p.rumble_received(stop);
        assert_eq!(rumbles.0.lock().unwrap().len(), 3, "puis ses vibrations sont ignorées, arrêt du jeu compris");
        p.set_active(true);
        p.set_active(false);
        assert_eq!(rumbles.0.lock().unwrap().len(), 3, "rien ne vibrait : rien à arrêter");
    }

    /// Une DualSense entière à la session active, rien au menu de l'app.
    #[test]
    fn capteurs_a_la_session_active_et_pas_au_menu() {
        use kynput_rs::{GamepadExtra, gamepad_extra::PadModel};
        let clock = Arc::new(ManualClock::new());
        let pads = Gamepads::new();
        let (a, host_a) = chain(&clock);
        let (b, host_b) = chain(&clock);
        pads.attach(&a);
        pads.attach(&b);
        b.set_active(false);
        let (v, p) = (Some(0x054C), Some(0x0CE6));
        let features = features_of(v, p, true, true, true);
        assert_eq!(features, 0x7f);
        assert_eq!(features_of(Some(0x045E), Some(0x0B13), false, false, false), 0, "une Xbox n'a que des touches");
        pads.plug_with(0, v, p, String::new(), features);
        pads.battery(0, 70, false);
        for t in [&a, &b] {
            t.extra_received(GamepadExtra::Host { model: PadModel::DualSense, features });
            t.poll();
            t.extra_received(GamepadExtra::Model { id: 0, model: PadModel::DualSense, features });
            t.poll();
        }
        assert!(host_a.received().contains(&"Battery { id: 0, percent: 70, charging: false }".to_string()));
        assert!(pads.motion_wanted());
        host_a.clear();
        host_b.clear();
        pads.touch_finger(0, 0, Some((0.0, 0.0)));
        pads.sensor(0, true, [1.0, 0.0, 0.0], 0);
        elapse(&clock, &[&a, &b], 5);
        assert_eq!(host_a.received().len(), 2, "{:?}", host_a.received());
        assert!(host_b.received().is_empty());
        host_a.clear();
        pads.hold_extras(true);
        pads.hold_extras(true);
        assert_eq!(host_a.received().len(), 2, "doigt levé, rotation arrêtée, une fois");
        host_a.clear();
        pads.touch_click(0, true);
        pads.sensor(0, true, [1.0, 0.0, 0.0], 8_000);
        elapse(&clock, &[&a, &b], 5);
        assert!(host_a.received().is_empty());
        assert!(pads.touch(0).clicked, "la partie sur une console lit toujours l'état");
        pads.touch_click(0, false);
        pads.hold_extras(false);
        pads.touch_click(0, true);
        assert_eq!(host_a.received().len(), 1);
    }

    /// La carte son est à la seule DualSense ; à deux, à aucune.
    #[test]
    fn carte_son_d_une_seule_dualsense() {
        use crate::input::pad_extras::feature;
        use kynput_rs::{GamepadExtra, gamepad_extra::PadModel};
        let clock = Arc::new(ManualClock::new());
        let pads = Gamepads::new();
        let (a, host) = chain(&clock);
        pads.attach(&a);
        a.extra_received(GamepadExtra::Host { model: PadModel::DualSense, features: u32::MAX });
        a.poll();
        let sony = (Some(0x054C), Some(0x0CE6));
        let caps = || {
            let got: Vec<String> = host.received().into_iter().filter(|p| p.starts_with("Caps")).collect();
            host.clear();
            got
        };
        let sound = feature::HD_HAPTICS | feature::SPEAKER;
        pads.plug_with(0, sony.0, sony.1, String::new(), 0x7f);
        pads.plug(1, Some(0x045E), Some(0x0B13));
        assert_eq!(caps(), ["Caps { id: 0, features: 127 }"]);
        pads.sound_output(true);
        assert_eq!(caps(), [format!("Caps {{ id: 0, features: {} }}", 0x7f | sound)]);
        pads.plug_with(2, sony.0, sony.1, String::new(), 0x7f);
        let mut two = caps();
        two.sort();
        assert_eq!(two, ["Caps { id: 0, features: 127 }", "Caps { id: 2, features: 127 }"], "laquelle est la carte son ?");
        pads.unplug(0);
        assert_eq!(caps(), [format!("Caps {{ id: 2, features: {} }}", 0x7f | sound)]);
        pads.sound_output(false);
        assert_eq!(caps(), ["Caps { id: 2, features: 127 }"], "câble retiré");
    }

    #[test]
    fn relachement_a_toutes_les_sessions() {
        let clock = Arc::new(ManualClock::new());
        let pads = Gamepads::new();
        let (a, host_a) = chain(&clock);
        let (b, host_b) = chain(&clock);
        pads.attach(&a);
        pads.attach(&b);
        b.set_active(false);
        pads.plug(0, None, None);
        pads.button(0, PadButton::A, true);
        a.set_active(false);
        b.set_active(true);
        host_a.clear();
        host_b.clear();
        pads.button(0, PadButton::A, false);
        assert_eq!(host_a.received(), ["manette 0 A relâchée"], "un relâchement va aussi aux sessions derrière : rien ne reste tenu");
        assert_eq!(host_b.received(), ["manette 0 A relâchée"]);
        pads.button(0, PadButton::B, true);
        assert_eq!(host_a.received().len(), 1, "un appui, à l'active seule");
    }
}
