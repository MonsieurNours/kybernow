//! Entrées vers l'ordinateur (chaîne kynput) et ce qui en revient : le
//! pointeur de l'ordinateur, les vibrations des manettes, le presse-papiers.
//! Assemble les autres modules du dossier au-dessus de `kynput_rs`.
//!
//! La chaîne kynput produit déjà certaines entrées sur Mac et Windows
//! (manettes via SDL, presse-papiers sur Windows) ; l'app produit les autres
//! depuis les événements de sa plateforme et les donne ici. Ailleurs (Apple
//! TV, iPhone, iPad, Android, Linux, webOS), kynput ne produit rien lui-même :
//! manettes, clavier, souris et texte viennent de l'app
//! (`Options::gamepads_from_app`).
//!
//! Tout ce que l'app produit passe par [`PacketQueue`] : envoi à kynput,
//! refus comptés, file de secours pour les paquets qui ne se rattrapent pas.
//!
//! Fils : toutes les méthodes sont appelables de tout fil. Les minuteries
//! (réessais, axes regroupés, combinaison, presse-papiers) tournent dans
//! [`InputPipeline::poll`], que la plateforme appelle elle-même ou confie au
//! fil créé par [`InputPipeline::spawn_driver`]. Les rappels de kynput
//! (pointeur, vibrations) arrivent sur le fil réseau de kynput : le pointeur
//! va à [`PointerLayer`] (qui prévient la vue), les vibrations à
//! [`InputPlatform::rumble`] ; les paquets du presse-papiers sont copiés et
//! traités par `poll`, hors du verrou du routeur (la réponse y réentrerait).
//!
//! Multi-écrans ([`InputPipeline::set_screens`]) : une position absolue est
//! donnée avec l'index de l'écran de l'appareil ([`InputPipeline::mouse_on`])
//! et part avec l'identifiant d'écran de Kyber correspondant ; le pointeur
//! annoncé par l'ordinateur va à la couche de pointeur de l'écran dont il
//! porte l'identifiant. Clavier, souris relative et manettes ne changent pas.
//!
//! Plusieurs ordinateurs à la fois ([`InputPipeline::set_active`],
//! docs/plusieurs-ordinateurs.md) : la chaîne d'une session qui n'est pas
//! active ne laisse rien partir de l'appareil (clavier, souris, texte,
//! touches et axes des manettes), relâche ce qu'elle tenait, met son
//! presse-papiers en pause et ignore les vibrations ; les branchements de
//! manettes, les relâchements et les retours au repos passent toujours. Les
//! manettes de Mac et de Windows sont lues par le lecteur unique du cœur
//! ([`crate::gamepads`]) quand libkynput est construite sans le sien.
//!
//! KyberNow Share ([`InputPipeline::set_rights`], docs/kybernow-share.md) :
//! la chaîne d'un invité joueur ne laisse partir que ce que son rôle permet
//! (ses manettes ; le clavier et la souris quand l'hôte les donne ; jamais
//! le presse-papiers). Un droit retiré relâche ce qu'il tenait, comme une
//! session qui passe derrière. La Station l'impose aussi de son côté.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};
use std::thread::JoinHandle;
use std::time::Duration;

use kynput_rs::{
    self, Config, ConsumerInterface, ControlEvent, Cursor, CursorData, CursorFormat, GamepadControl, GamepadExtra, HandlerConsumerInterface, HandlerInterface, InputTarget, InputType,
    InputTypeMetadata, KeyboardKey, MouseButton, MouseButtonType, MouseMove, MousePosition, MouseWheel, Packet, Pipeline, RouterProcessingState, Unicode,
};
use kynput_sys as sys;

use super::clipboard::{ClipboardBridge, Pasteboard};
use super::clock::Clock;
use super::packet::{HOST, KynputSink, OwnedPacket, PacketSink};
use super::packet_queue::{Hooks, PacketQueue};
use super::gamepad_gate::{GamepadGate, GateHook};
use super::pad_combo::{PadAxis, PadButton, PadCombo, PadId, PadKey};
use super::pad_extras::{self, EFFECT_SIZE, PadExtras, PadModel, PadReport, feature};
use super::pad_view::{PadIds, PadView, XBOX};
use super::pad_zone;
use super::pointer_layer::{PointerLayer, RemoteCursor, Shape};
use super::release_all::{Release, ReleaseAll};
use crate::journal::{self, Label};

/// Vibration demandée par le jeu pour une manette (moteurs de 0 à 65535,
/// durée en millisecondes, -1 : jusqu'à nouvel ordre).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GamepadRumble {
    pub id: PadId,
    pub large_motor: u16,
    pub small_motor: u16,
    pub duration_ms: i32,
}

/// Rappels vers l'interface de l'app. Les fils sont dits à chaque méthode :
/// la plateforme repasse sur son fil principal si elle en a besoin.
///
/// Règle (interblocage de 26b937ac) : aucun rappel du cœur (`InputPlatform`,
/// `OnChanged`, `AppFeedback`) ne doit envoyer d'entrée de façon synchrone ;
/// il peut être appelé sous le verrou de la file d'envoi et du routeur de
/// kynput. Repasser par un autre fil ou une file de l'app.
pub trait InputPlatform: Send + Sync {
    /// Vibration des manettes produites par l'app (kynput ne les joue pas
    /// lui-même). Sur le fil réseau de kynput.
    /// Ne bloque jamais : appelé sous le verrou du routeur de kynput, que chaque
    /// commande prend pour partir (`un_rappel_lent_retient_les_commandes`).
    fn rumble(&self, _rumble: GamepadRumble) {}
    /// Combinaison L1 + R1 + Start + Select formée pour cette manette (sur le
    /// fil qui appelle `poll`). La suite est au contrôleur de session :
    /// prendre la manette, ou la rendre.
    fn combo_formed(&self, _pad: PadId) {}
    /// Les entrées rejoignent l'ordinateur (début de session, reconnexion) :
    /// une app qui produit ses manettes les y réannonce. Sur le fil de
    /// `network_connected`.
    fn connected(&self) {}
    /// Touche de navigation d'une manette SDL prise par l'app (barre ouverte,
    /// voir [`InputPipeline::install_gamepad_gate`]). Sur le fil qui envoie
    /// la manette (kynput, ou `kybernow-manettes` quand le cœur lit les
    /// manettes), sous le verrou de la file d'envoi et du routeur : ne rien y
    /// envoyer.
    fn navigate(&self, _key: PadKey) {}
    /// Gâchettes adaptatives, lumière et voyants demandés par un jeu à une
    /// manette produite par l'app : le rapport de sortie d'une DualSense sans
    /// son numéro (`DS5EffectsState_t` de SDL), ses drapeaux disant ce qui
    /// compte. L'état entier à chaque fois : seul le dernier importe. Mêmes
    /// règles que [`Self::rumble`] : ne jamais bloquer.
    fn pad_effect(&self, _pad: PadId, _report: &[u8; EFFECT_SIZE]) {}
    /// Les capteurs de mouvement de cette manette servent (`true`) ou ne
    /// servent plus : une app qui les allume elle-même épargne sa batterie.
    /// Sur le fil qui appelle `poll`.
    fn pad_motion_wanted(&self, _pad: PadId, _wanted: bool) {}
    /// L'ordinateur a le son des manettes (`true`, jusqu'à `false`) : une app
    /// qui sait ouvrir la carte son d'une DualSense branchée en USB l'ouvre
    /// (`playstation::dualsense::hd_haptics`). Appelé une fois à chaque
    /// changement, sur le fil qui appelle `poll` ou qui arrête la chaîne.
    fn pad_sound(&self, _wanted: bool) {}
}

pub struct Options {
    /// Écran de l'ordinateur affiché (`KyberDisplay`) et sa taille en pixels
    /// au départ de l'image (Apple TV : vitesse du pointeur rapportée à l'écran).
    pub display_id: u32,
    pub host_size: (u32, u32),
    /// Presse-papiers partagé ; `None` : désactivé dans les réglages, plateforme
    /// sans presse-papiers (tvOS), ou kynput s'en charge lui-même (Windows).
    pub clipboard: Option<Arc<dyn Pasteboard>>,
    /// Manettes produites par l'app (Apple TV, iPhone, iPad : GameController ;
    /// Android, Linux, webOS) : types annoncés à kynput, vibrations reçues.
    /// `false` (Mac, Windows) : kynput les lit via SDL et joue les
    /// vibrations ; ou, avec une libkynput construite sans son lecteur SDL,
    /// le lecteur unique du cœur ([`crate::gamepads`], démarré au besoin).
    pub gamepads_from_app: bool,
}

/// Ce que la chaîne laisse partir vers l'ordinateur (KyberNow Share) : tout
/// pour un hôte ([`Self::ALL`], par défaut) ; pour un invité, ce que son rôle
/// permet ([`crate::share::ShareRole::rights`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputRights {
    /// Touches et axes des manettes, branchements, vibrations reçues.
    pub gamepads: bool,
    /// Clavier, souris (positions, déplacements, clics, molette), texte.
    pub keyboard_mouse: bool,
    /// Presse-papiers partagé.
    pub clipboard: bool,
}

impl InputRights {
    pub const ALL: Self = Self { gamepads: true, keyboard_mouse: true, clipboard: true };
    pub const NONE: Self = Self { gamepads: false, keyboard_mouse: false, clipboard: false };
}

impl Default for InputRights {
    fn default() -> Self {
        Self::ALL
    }
}

/// Multi-écrans : un écran de l'ordinateur pris par la session
/// ([`crate::session::StreamScreen`]), vu des entrées.
#[derive(Clone)]
pub struct ScreenTarget {
    /// Index de l'écran de l'appareil (celui de [`InputPipeline::mouse_on`]).
    pub screen: usize,
    /// Identifiant d'écran de Kyber (`StreamScreen::display.id`).
    pub display_id: u32,
    /// Taille de l'écran de l'ordinateur en pixels (repère des positions).
    pub host_size: (u32, u32),
    /// Couche de pointeur de la vue de cet écran ; `None` : celle donnée à
    /// [`InputPipeline::new`] (l'écran principal).
    pub pointer: Option<Arc<PointerLayer>>,
}

/// Dernière valeur acceptée et valeurs en attente, par manette et axe.
#[derive(Default)]
struct Axes {
    last: HashMap<PadId, HashMap<PadAxis, i16>>,
    pending: HashMap<PadId, HashMap<PadAxis, i16>>,
    /// Les sticks tels que la manette les donne, pour celles qui ont une zone
    /// ([`pad_zone`]) : les deux axes d'un stick se corrigent ensemble.
    raw: HashMap<PadId, pad_zone::Axes>,
    flush_at: Option<Duration>,
}

impl Axes {
    /// Sans zone jusqu'ici, ce qui est parti est ce que la manette a donné.
    fn raw_of(&self, id: PadId) -> pad_zone::Axes {
        let last = self.last.get(&id);
        self.raw.get(&id).copied().unwrap_or_else(|| PadAxis::ALL.map(|a| last.and_then(|m| m.get(&a)).copied().unwrap_or(0)))
    }

    fn raw_with(&mut self, id: PadId, axis: PadAxis, value: i16) -> pad_zone::Axes {
        let mut raw = self.raw_of(id);
        raw[pad_zone::index(axis)] = value;
        self.raw.insert(id, raw);
        raw
    }
}

/// « Manette vue par les jeux » : les manettes de l'appareil, et les
/// identifiants annoncés à l'ordinateur.
#[derive(Default)]
struct Plugged {
    view: Option<PadView>,
    /// L'ordinateur sait créer une DualSense (dit avant la session, puis par
    /// son annonce) ; inconnu : non, une Station d'avant ne le dit jamais.
    dualsense: Option<bool>,
    pads: BTreeMap<PadId, (PadIds, PadIds)>,
    /// Celle dessinée à l'écran du téléphone ([`InputPipeline::gamepad_plug_on_screen`]).
    on_screen: Option<PadId>,
}

impl Plugged {
    /// La manette à l'écran montre A, B, X, Y : une Xbox, quel que soit le choix.
    fn ids(&self, id: PadId, real: PadIds) -> PadIds {
        if self.on_screen == Some(id) {
            return XBOX;
        }
        self.view.unwrap_or(PadView::AsIs).ids(real, self.dualsense.unwrap_or(false))
    }

    /// Les manettes dont l'annonce change : à débrancher et rebrancher.
    fn changed(&mut self) -> Vec<(PadId, PadIds)> {
        let mut out = vec![];
        let rule = Plugged { view: self.view, dualsense: self.dualsense, pads: BTreeMap::new(), on_screen: self.on_screen };
        for (id, (real, told)) in &mut self.pads {
            let ids = rule.ids(*id, *real);
            if ids != *told {
                *told = ids;
                out.push((*id, ids));
            }
        }
        out
    }
}

/// Réveil du fil des entrées.
struct Driver {
    woken: Mutex<bool>,
    cvar: Condvar,
}

pub struct InputPipeline {
    kynput: Pipeline,
    /// Sticks qui bougent tout seuls : la zone de chaque manette.
    zones: Arc<pad_zone::Table>,
    display_id: u32,
    host_size: (u32, u32),
    clock: Arc<dyn Clock>,
    platform: Arc<dyn InputPlatform>,
    packets: PacketQueue,
    pointer: Arc<PointerLayer>,
    clipboard: Option<ClipboardBridge>,
    combo: PadCombo,
    held: Mutex<ReleaseAll>,
    axes: Mutex<Axes>,
    relative: AtomicBool,
    stopped: AtomicBool,
    /// Paquets du presse-papiers reçus, à traiter hors du routeur.
    received: Mutex<VecDeque<OwnedPacket>>,
    driver: Arc<Driver>,
    /// Manettes SDL lues par kynput (Mac) : combinaison et prise.
    gate: OnceLock<GamepadGate>,
    /// Multi-écrans : les écrans de la session (vide : un écran, `display_id`).
    screens: Mutex<Vec<ScreenTarget>>,
    /// Plusieurs ordinateurs : la session est active (par défaut, oui).
    active: AtomicBool,
    /// Souris relative demandée par l'app ([`Self::set_relative`]) ; elle ne
    /// joue que pendant que la session est active.
    relative_wanted: AtomicBool,
    /// Manettes lues par le fil SDL du cœur (Mac, Windows avec une libkynput
    /// sans lecteur SDL).
    core_pads: bool,
    /// Chaîne servie par le lecteur de manettes du cœur (celle d'une session).
    reader_attached: AtomicBool,
    /// Le nom de l'ordinateur au début des lignes du journal.
    label: Arc<Label>,
    /// Passage d'active à inactive, et appuis (touches, clics, manettes) et
    /// axes de l'app : jamais en même temps. Un appui qui a vu la chaîne
    /// active part avant la mise au repos, jamais après.
    switch: Mutex<()>,
    /// La chaîne tient le fil SDL du cœur (à rendre à l'arrêt).
    sdl_held: AtomicBool,
    /// Les clics visent un champ de texte (docs/clavier-automatique.md).
    keyboard: OnceLock<Arc<crate::keyboard::KeyboardLink>>,
    /// L'écran en plus de l'ordinateur, que cette session ne montre pas (0 : aucun).
    extra_display: OnceLock<Arc<AtomicU32>>,
    /// Sessions inactives (docs/sessions-inactives.md) : la personne est là.
    presence: OnceLock<Arc<super::presence::Presence>>,
    /// « Ctrl agit comme ⌘ » (face à une Station Mac) : Ctrl et ⊞ échangés
    /// dans [`Self::outgoing_scancode`].
    control_as_command: AtomicBool,
    /// KyberNow Share : les droits de la chaîne ([`InputRights`], tous par défaut).
    kbm_allowed: AtomicBool,
    pads_allowed: AtomicBool,
    clipboard_allowed: AtomicBool,
    /// Les entrées ont rejoint l'ordinateur ([`Self::network_connected`]).
    connected: AtomicBool,
    /// Manettes que l'ordinateur fait vibrer par cette chaîne (arrêtées
    /// quand elle passe derrière).
    rumbling: Mutex<HashSet<PadId>>,
    /// Une DualSense au-delà de ses touches ([`super::pad_extras`]). Jamais
    /// pris par les touches ni les axes.
    extras: Mutex<PadExtras>,
    /// L'app a été priée d'ouvrir la carte son de la manette.
    sound_wanted: Mutex<bool>,
    /// L'ordinateur a de quoi jouer sur la carte son d'une manette.
    host_sound: AtomicBool,
    /// Effets joués et manettes rendues, l'un après l'autre : un effet qui
    /// arrive pendant qu'on rend la manette ne passe pas après. Sous le verrou
    /// du routeur de kynput : ne rien envoyer en le tenant.
    playing: Mutex<()>,
    /// Ce que l'ordinateur dit des manettes, à traiter hors du routeur.
    extras_received: Mutex<VecDeque<GamepadExtra>>,
    /// Manettes branchées et ce qu'on en annonce ([`PadView`]).
    plugged: Mutex<Plugged>,
    /// Stylet (docs/link-ui.md, « Stylet ») : l'ordinateur l'a annoncé
    /// (`PenAvailable`, à l'arrivée des entrées) ; sinon il part en souris.
    pen_available: AtomicBool,
    /// Molette horizontale : ce côté de l'ordinateur est à l'envers du
    /// protocole ([`Self::on_wheel_direction`]).
    wheel_reversed: AtomicBool,
    /// La pointe touchait au dernier envoi : ses changements partent sûrement.
    pen_contact: AtomicBool,
    /// Le stylet était près de la surface au dernier envoi : la souris de
    /// l'appareil qui reprend le fait d'abord partir.
    pen_in_range: AtomicBool,
    /// « Stylet : Souris » choisi pour l'ordinateur ([`Self::set_pen_mode`]) :
    /// le stylet part en souris même quand l'ordinateur le reçoit.
    pen_mouse: AtomicBool,
    /// Un stylet a servi dans cette session (la ligne « Stylet » de la barre).
    pen_seen: AtomicBool,
    /// Écran et position du dernier stylet envoyé : il y est levé quand
    /// « Souris » est choisi pendant qu'il est près de la surface.
    pen_last: Mutex<(u32, i16, i16)>,
}

/// Les axes d'une tranche de 4 ms partent ensemble.
pub const AXIS_SLICE: Duration = Duration::from_millis(4);

thread_local! {
    /// Chaînes créées pendant [`created_during`] sur ce fil.
    static CREATED: RefCell<Option<Vec<Weak<InputPipeline>>>> = const { RefCell::new(None) };
}

/// Appelle `f` et rend la dernière chaîne d'entrées créée sur ce fil pendant
/// l'appel : celle que la plateforme crée dans `Platform::input_pipeline`
/// (toutes les apps la créent là, sur le fil de session) et dont elle ne
/// rend que la chaîne kynput.
pub(crate) fn created_during<R>(f: impl FnOnce() -> R) -> (R, Option<Arc<InputPipeline>>) {
    let before = CREATED.with(|c| c.borrow_mut().replace(Vec::new()));
    let result = f();
    let created = CREATED.with(|c| std::mem::replace(&mut *c.borrow_mut(), before));
    let last = created.unwrap_or_default().iter().rev().find_map(Weak::upgrade);
    (result, last)
}

impl InputPipeline {
    /// `pointer` : la couche de pointeur de la vue de session, qui reçoit les
    /// annonces de l'ordinateur ; elle survit aux relances de l'image.
    pub fn new(options: Options, pointer: Arc<PointerLayer>, platform: Arc<dyn InputPlatform>, clock: Arc<dyn Clock>) -> Arc<Self> {
        let kynput = Pipeline::new(Config::default_client());
        let sink = Arc::new(KynputSink::of(&kynput));
        Self::build(kynput, sink, pad_zone::global().clone(), options, pointer, platform, clock)
    }

    /// Même chose avec un envoi substitué (tests, bancs d'essai : un
    /// [`PacketSink`] qui note ou refuse ce qu'on lui donne), et sans les
    /// zones des manettes de l'app.
    pub fn new_with_sink(options: Options, pointer: Arc<PointerLayer>, platform: Arc<dyn InputPlatform>, clock: Arc<dyn Clock>, sink: Arc<dyn PacketSink>) -> Arc<Self> {
        let kynput = Pipeline::new(Config::default_client());
        Self::build(kynput, sink, Arc::default(), options, pointer, platform, clock)
    }

    fn build(kynput: Pipeline, sink: Arc<dyn PacketSink>, zones: Arc<pad_zone::Table>, options: Options, pointer: Arc<PointerLayer>, platform: Arc<dyn InputPlatform>, clock: Arc<dyn Clock>) -> Arc<Self> {
        crate::ffi::install_panic_hook();
        // Créée sur le fil de session (`Platform::input_pipeline`) : ses lignes
        // portent le nom de l'ordinateur de la session.
        let label = journal::current().unwrap_or_default();
        let packets = PacketQueue::new(sink, clock.clone());
        let (l1, l2) = (label.clone(), label.clone());
        packets.set_hooks(Hooks {
            on_first: Some(Box::new(move |kind, sent| log::info!("{}entrées : premier envoi {kind} ({})", l1.prefix(), if sent { "parti" } else { "refusé" }))),
            on_dropped: Some(Box::new(move |kind, final_, total| {
                if final_ {
                    log::error!("{}entrées : {kind} perdu après les réessais ({total} perdus en tout ; une ligne par rafale)", l2.prefix());
                } else {
                    log::info!("{}entrées : {kind} refusé par la file d'envoi ({total} perdus)", l2.prefix());
                }
            })),
        });
        // Mac, Windows : libkynput sans son lecteur SDL, les manettes sont lues
        // par celui du cœur (un seul pour toutes les sessions de l'app).
        let core_pads = !options.gamepads_from_app && crate::gamepads::sdl_compiled() && !kynput.produces_type(InputType::GamepadEvent);
        if core_pads {
            crate::gamepads::hold_sdl();
        }
        let app_pads = options.gamepads_from_app || core_pads;
        let clipboard = options.clipboard.map(|board| ClipboardBridge::new(board, clock.clone()));
        let combo = PadCombo::new(clock.clone());
        let this = Arc::new_cyclic(|weak: &Weak<Self>| {
            let w = weak.clone();
            combo.set_on_formed(move |id| {
                if let Some(p) = w.upgrade() {
                    log::info!("{}combinaison L1 + R1 + Start + Select (manette {id})", p.label.prefix());
                    p.platform.combo_formed(id);
                }
            });
            Self {
                kynput,
                zones,
                display_id: options.display_id,
                host_size: options.host_size,
                clock,
                platform,
                packets,
                pointer,
                clipboard,
                combo,
                held: Mutex::new(ReleaseAll::new()),
                axes: Mutex::new(Axes::default()),
                relative: AtomicBool::new(false),
                stopped: AtomicBool::new(false),
                received: Mutex::new(VecDeque::new()),
                driver: Arc::new(Driver {
                    woken: Mutex::new(false),
                    cvar: Condvar::new(),
                }),
                gate: OnceLock::new(),
                screens: Mutex::new(Vec::new()),
                active: AtomicBool::new(true),
                relative_wanted: AtomicBool::new(false),
                core_pads,
                reader_attached: AtomicBool::new(false),
                label,
                switch: Mutex::new(()),
                sdl_held: AtomicBool::new(core_pads),
                keyboard: OnceLock::new(),
                extra_display: OnceLock::new(),
                presence: OnceLock::new(),
                rumbling: Mutex::new(HashSet::new()),
                extras: Mutex::new(PadExtras::default()),
                sound_wanted: Mutex::new(false),
                host_sound: AtomicBool::new(false),
                playing: Mutex::new(()),
                extras_received: Mutex::new(VecDeque::new()),
                plugged: Mutex::new(Plugged::default()),
                control_as_command: AtomicBool::new(false),
                kbm_allowed: AtomicBool::new(true),
                pads_allowed: AtomicBool::new(true),
                clipboard_allowed: AtomicBool::new(true),
                connected: AtomicBool::new(false),
                pen_available: AtomicBool::new(false),
                wheel_reversed: AtomicBool::new(false),
                pen_mouse: AtomicBool::new(false),
                pen_seen: AtomicBool::new(false),
                pen_last: Mutex::new((0, 0, 0)),
                pen_contact: AtomicBool::new(false),
                pen_in_range: AtomicBool::new(false),
            }
        });
        // Le hook du routeur : annonces de l'ordinateur (stylet) et, une fois
        // posée, la combinaison des manettes SDL.
        if let Err(e) = this.kynput.set_hook(Box::new(GateHook { pipeline: Arc::downgrade(&this) })) {
            log::warn!("{}kynput : hook refusé ({e:?})", this.label.prefix());
        }
        let weak = Arc::downgrade(&this);
        CREATED.with(|c| {
            if let Some(list) = c.borrow_mut().as_mut() {
                list.push(weak.clone());
            }
        });

        // Pointeur de l'ordinateur.
        this.plug(kynput_rs::create_handler_consumer_instance(Arc::new(CursorHandler {
            pipeline: weak.clone(),
            last_shapes: Mutex::new(HashMap::new()),
        })));

        // Presse-papiers : reçoit les paquets de l'ordinateur, produit les nôtres.
        if this.clipboard.is_some() {
            this.plug(kynput_rs::create_handler_consumer_instance(Arc::new(ClipboardHandler { pipeline: weak.clone() })));
        }

        // Vibrations : l'ordinateur les envoie, la plateforme (ou le fil SDL
        // du cœur) les joue.
        if app_pads {
            this.plug(kynput_rs::create_handler_consumer_instance(Arc::new(RumbleHandler { pipeline: weak.clone() })));
            this.plug(kynput_rs::create_handler_consumer_instance(Arc::new(ExtraHandler { pipeline: weak.clone() })));
        }

        // Entrées que la chaîne ne produit pas elle-même : déclarées ici,
        // envoyées par l'app (ou par le lecteur de manettes du cœur).
        let mut wanted = vec![InputType::Keyboard, InputType::MousePosition, InputType::MouseMove, InputType::MouseButton, InputType::MouseWheel, InputType::Pen];
        if app_pads {
            wanted.extend([InputType::GamepadControl, InputType::GamepadEvent, InputType::GamepadExtra]);
        }
        if options.gamepads_from_app {
            wanted.push(InputType::Unicode);
        }
        let missing: Vec<InputType> = wanted.iter().copied().filter(|t| !this.kynput.produces_type(*t)).collect();
        log::info!(
            "{}entrées : {} types produits par kynput, {} par l'app (écran {}){}",
            this.label.prefix(),
            wanted.len() - missing.len(),
            missing.len(),
            options.display_id,
            if core_pads { ", manettes lues par le cœur" } else { "" }
        );
        if !missing.is_empty() {
            this.plug(kynput_rs::create_handler_instance(Arc::new(Producer { types: missing })));
        }

        // La couche de pointeur envoie ses positions par nous.
        let w = weak.clone();
        this.pointer.attach((f64::from(options.host_size.0), f64::from(options.host_size.1)), move |x, y| {
            if let Some(p) = w.upgrade() {
                p.mouse(x, y);
            }
        });

        // Souris absolue au départ : le pointeur de l'ordinateur suit celui de l'appareil.
        this.set_relative(false);
        this
    }

    fn plug(&self, handler: kynput_rs::Handler) {
        if let Err(e) = self.kynput.plug_handler(handler) {
            log::warn!("{}kynput : gestionnaire refusé ({e:?})", self.label.prefix());
        }
    }

    /// La chaîne kynput, à donner à la session (`Platform::input_pipeline`).
    pub fn kynput(&self) -> Pipeline {
        self.kynput.clone()
    }

    pub fn display_id(&self) -> u32 {
        self.display_id
    }

    /// Taille de l'écran de l'ordinateur au départ de l'image, en pixels.
    pub fn host_size(&self) -> (u32, u32) {
        self.host_size
    }

    pub fn pointer(&self) -> &Arc<PointerLayer> {
        &self.pointer
    }

    /// Multi-écrans : les écrans de la session, reçus de
    /// [`crate::session::Platform::on_screens`] (à chaque démarrage de
    /// l'image, et quand la taille de l'un d'eux change). Chaque couche de
    /// pointeur donnée est reliée à son écran (taille, envoi de la position
    /// tenue) ; le pointeur de l'ordinateur ira à celle de l'écran qu'il
    /// annonce. Une liste vide revient à un écran.
    pub fn set_screens(self: &Arc<Self>, screens: Vec<ScreenTarget>) {
        for target in &screens {
            let Some(layer) = &target.pointer else { continue };
            if Arc::ptr_eq(layer, &self.pointer) {
                continue;
            }
            let w = Arc::downgrade(self);
            let screen = target.screen;
            layer.attach((f64::from(target.host_size.0), f64::from(target.host_size.1)), move |x, y| {
                if let Some(p) = w.upgrade() {
                    p.mouse_on(screen, x, y);
                }
            });
        }
        log::info!(
            "{}entrées : {} écran(s) ({})",
            self.label.prefix(),
            screens.len().max(1),
            screens.iter().map(|s| format!("{} → {}", s.screen, s.display_id)).collect::<Vec<_>>().join(", ")
        );
        *self.screens.lock().unwrap() = screens;
    }

    /// Le pointeur de l'ordinateur pour la souris Auto, sur tous les écrans
    /// de cette chaîne (couche principale et celle de chaque écran ; voir
    /// [`PointerLayer::summary`]).
    pub fn pointer_summary(&self) -> super::pointer_layer::PointerSummary {
        let mut layers: Vec<Arc<PointerLayer>> = vec![self.pointer.clone()];
        for t in self.screens.lock().unwrap().iter() {
            if let Some(p) = &t.pointer
                && !layers.iter().any(|l| Arc::ptr_eq(l, p))
            {
                layers.push(p.clone());
            }
        }
        PointerLayer::summary(layers.iter().map(|l| l.as_ref()))
    }

    pub fn screens(&self) -> Vec<ScreenTarget> {
        self.screens.lock().unwrap().clone()
    }

    /// Identifiant d'écran de Kyber de l'écran `screen` de l'appareil.
    pub fn screen_display_id(&self, screen: usize) -> Option<u32> {
        self.screens.lock().unwrap().iter().find(|s| s.screen == screen).map(|s| s.display_id)
    }

    /// L'écran en plus de l'ordinateur ([`crate::session::Session::set_extra_display`]).
    pub(crate) fn attach_extra_display(&self, extra: Arc<AtomicU32>) {
        let _ = self.extra_display.set(extra);
    }

    /// Le pointeur annoncé là n'est plus sur l'écran de la session.
    fn is_extra(&self, display_id: u32) -> bool {
        display_id != self.display_id && self.extra_display.get().is_some_and(|e| e.load(Ordering::Relaxed) == display_id)
    }

    /// La couche de pointeur qui reçoit le pointeur annoncé sur cet écran de
    /// Kyber : celle de son écran ; sans multi-écrans, la couche principale ;
    /// `None` pour un écran que la session n'affiche pas.
    fn pointer_for(&self, display_id: u32) -> Option<Arc<PointerLayer>> {
        let screens = self.screens.lock().unwrap();
        // Un écran (session à un écran, avec ou sans écran virtuel) : tout va
        // à la couche principale, comme avant le multi-écrans, même un
        // pointeur annoncé sur un autre écran de l'ordinateur.
        if screens.len() <= 1 {
            return Some(screens.first().and_then(|t| t.pointer.clone()).unwrap_or_else(|| self.pointer.clone()));
        }
        let target = screens.iter().find(|s| s.display_id == display_id)?;
        Some(target.pointer.clone().unwrap_or_else(|| self.pointer.clone()))
    }

    /// Combinaison et touches tenues de chaque manette (l'app y passe ses
    /// touches de manette ; le hook des manettes SDL aussi, sur Mac).
    pub fn combo(&self) -> &PadCombo {
        &self.combo
    }

    /// Ce que l'appareil tient sur l'ordinateur par nous (touches, clics).
    pub fn held(&self) -> &Mutex<ReleaseAll> {
        &self.held
    }

    /// Manettes lues par kynput via SDL (Mac et Windows) :
    /// chaque paquet de manette passe par la combinaison L1 + R1 + Start + Select, et la
    /// manette peut être prise par l'app ([`Self::set_gamepad_captured`]).
    /// Une fois par chaîne ; sans effet avec `gamepads_from_app`.
    pub fn install_gamepad_gate(self: &Arc<Self>) {
        // Le hook est posé à la création de la chaîne : il lit la barrière.
        let _ = self.gate.set(GamepadGate::default());
    }

    /// L'ordinateur reçoit les stylets (`PenAvailable`).
    pub(crate) fn on_pen_available(&self) {
        if !self.pen_available.swap(true, Ordering::SeqCst) {
            log::info!("{}stylet : l'ordinateur le reçoit", self.label.prefix());
        }
    }

    /// Le sens de la molette horizontale de l'ordinateur, annoncé à l'arrivée
    /// des entrées : `reversed`, un `dx` positif y défile vers la gauche
    /// (Station Windows). Les Stations jusqu'à la 0.13.5 ne disent rien.
    pub(crate) fn on_wheel_direction(&self, reversed: bool) {
        self.wheel_reversed.store(reversed, Ordering::Relaxed);
    }

    /// Le sens à tenir face à un ordinateur qui n'annonce rien (Station
    /// jusqu'à la 0.13.5) : les apps Windows et Linux y ont toujours envoyé
    /// l'horizontale à l'envers, juste face à une Station Windows. À appeler
    /// à la création de la chaîne ; l'annonce l'emporte.
    pub fn assume_reversed_wheel(&self) {
        self.wheel_reversed.store(true, Ordering::Relaxed);
    }

    /// Le stylet part en stylet (ordinateur qui l'annonce, souris du
    /// bureau, « Stylet : Pression ») ; sinon l'app le traite en souris,
    /// comme avant.
    pub fn pen_available(&self) -> bool {
        self.pen_offered() && !self.is_relative() && !self.pen_mouse.load(Ordering::SeqCst)
    }

    /// L'ordinateur reçoit le stylet (« stylet disponible »), quel que soit
    /// le choix « Pression » / « Souris » : la ligne « Stylet » de la barre.
    pub fn pen_offered(&self) -> bool {
        self.pen_available.load(Ordering::SeqCst)
    }

    /// Un stylet a servi dans cette session (même parti en souris).
    pub fn pen_seen(&self) -> bool {
        self.pen_seen.load(Ordering::SeqCst)
    }

    /// « Stylet : Pression / Souris » de l'ordinateur (docs/link-ui.md,
    /// « Stylet »), donné au départ et à chaque changement. Passer en
    /// « Souris » pendant que le stylet est près de la surface le lève
    /// d'abord, là où il était.
    pub fn set_pen_mode(&self, mode: super::PenMode) {
        let mouse = mode == super::PenMode::Mouse;
        if self.pen_mouse.swap(mouse, Ordering::SeqCst) == mouse {
            return;
        }
        log::info!("{}stylet : {}", self.label.prefix(), mode.key());
        if mouse && self.pen_available.load(Ordering::SeqCst) {
            let (display_id, x, y) = *self.pen_last.lock().unwrap();
            self.pen_leaves(display_id, x, y);
        }
    }

    pub fn pen_mode(&self) -> super::PenMode {
        if self.pen_mouse.load(Ordering::SeqCst) { super::PenMode::Mouse } else { super::PenMode::Pressure }
    }

    pub(crate) fn gamepad_gate(&self) -> Option<&GamepadGate> {
        self.gate.get()
    }

    pub(crate) fn navigate(&self, key: PadKey) {
        self.platform.navigate(key);
    }

    /// L'app prend les manettes SDL (barre ouverte) ou les rend (barre
    /// fermée). À la prise, tout est remis à zéro sur l'ordinateur : touches
    /// tenues relâchées (les trois premières de la combinaison, une gâchette)
    /// et les six axes au repos, pour chaque manette connue ; kynput ne dit
    /// pas l'état des axes. Sans effet sans [`Self::install_gamepad_gate`].
    pub fn set_gamepad_captured(&self, captured: bool) {
        let Some(gate) = self.gate.get() else { return };
        let was = gate.captured();
        if !gate.set_captured(captured) {
            if was && !captured {
                self.gamepads_given_back();
            }
            return;
        }
        for id in self.combo.pads() {
            for button in self.combo.pressed(id) {
                self.reliably(Self::button_packet(id, button, false), "manette");
            }
            {
                // L'ordinateur a ses axes au repos : la file des axes le sait
                // aussi (sinon un stick tenu jusqu'à la fermeture de la barre
                // ne repartait pas, COEUR-11).
                let mut axes = self.axes.lock().unwrap();
                axes.pending.remove(&id);
                let last = axes.last.entry(id).or_default();
                for axis in PadAxis::ALL {
                    last.insert(axis, 0);
                }
            }
            for axis in PadAxis::ALL {
                gate.note_axis(id, axis.to_u32(), 0);
                self.reliably(Self::axis_packet(id, axis, 0), "axe de manette");
            }
        }
        self.rest_extras();
    }

    /// La barre se ferme : les axes tenus pendant la prise repartent tels que
    /// le lecteur de manettes du cœur les connaît (SDL n'émet rien pour un
    /// stick immobile).
    fn gamepads_given_back(&self) {
        for id in self.combo.pads() {
            {
                let mut axes = self.axes.lock().unwrap();
                let last = axes.last.entry(id).or_default();
                for axis in PadAxis::ALL {
                    last.insert(axis, 0);
                }
            }
            let held = crate::gamepads::global().axes(id);
            for (axis, value) in PadAxis::ALL.into_iter().zip(held) {
                if value != 0 {
                    self.axes_in(id, [(axis, value)]);
                }
            }
        }
    }

    /// Souris relative (jeux) : seuls les déplacements partent. Session pas
    /// active : retenue, elle reprendra quand la session redeviendra active.
    pub fn set_relative(&self, on: bool) {
        self.relative_wanted.store(on, Ordering::Relaxed);
        self.apply_relative();
    }

    fn apply_relative(&self) {
        let on = self.relative_wanted.load(Ordering::Relaxed) && self.kbm_ok();
        self.relative.store(on, Ordering::Relaxed);
        if on {
            // Une position refusée d'avant ne suit pas un clic en souris relative.
            self.packets.forget_position();
        }
        let _ = self.kynput.set_type_processing_state(InputType::MouseMove, RouterProcessingState::from_boolean(on));
    }

    /// Souris relative active : lisible de n'importe quel fil (Apple TV : la
    /// souris Bluetooth envoie ses déplacements bruts depuis la file des
    /// entrées, sans passer par le fil principal). Faux pendant que la
    /// session n'est pas active.
    pub fn is_relative(&self) -> bool {
        self.relative.load(Ordering::Relaxed)
    }

    // Plusieurs ordinateurs à la fois.

    /// La session de cette chaîne devient active (`true`) ou passe derrière
    /// une autre (`false`), docs/plusieurs-ordinateurs.md. Pas active : plus
    /// rien ne part de l'appareil (clavier, souris, molette, texte, touches et
    /// axes des manettes ; branchements, relâchements et retours au repos
    /// passent toujours), touches et clics tenus relâchés, manettes au repos
    /// (touches relâchées, axes au centre, gâchettes relâchées), souris
    /// relative coupée (reprise au retour), presse-papiers en pause (rien lu
    /// sur l'appareil, rien écrit dessus), vibrations en cours arrêtées puis
    /// ignorées (l'arrêt envoyé ensuite par le jeu le serait aussi). De
    /// nouveau active : le contenu du presse-papiers de l'appareil est
    /// annoncé à l'ordinateur. Par défaut, une chaîne est active. La session
    /// la tient d'un démarrage de l'image à l'autre
    /// ([`crate::session::Session::set_active`]).
    pub fn set_active(&self, active: bool) {
        // Aucun appui ni axe de l'app pendant le passage : ce qui a vu la
        // chaîne active est parti avant la mise au repos.
        let _switch = self.switch.lock().unwrap();
        if self.active.swap(active, Ordering::SeqCst) == active {
            return;
        }
        log::debug!("{}entrées : session {}", self.label.prefix(), if active { "active" } else { "en arrière-plan" });
        if active {
            self.apply_relative();
            // Gâchettes et lumières qu'un jeu tenait : l'ordinateur les redit
            // quand la manette se présente de nouveau.
            if self.pads_allowed() {
                let caps = self.extras.lock().unwrap().again();
                self.send_extras(caps, true);
            }
            if let Some(c) = &self.clipboard
                && self.clipboard_allowed.load(Ordering::SeqCst)
            {
                c.set_paused(false);
                self.wake();
            }
            return;
        }
        if let Some(c) = &self.clipboard {
            c.set_paused(true);
        }
        self.apply_relative();
        self.release_all();
        self.rest_gamepads();
        self.stop_rumble();
    }

    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }

    /// Clavier et souris peuvent partir : session active, et droit donné.
    fn kbm_ok(&self) -> bool {
        self.is_active() && self.kbm_allowed.load(Ordering::SeqCst)
    }

    /// Appuis et axes des manettes peuvent partir : session active, et droit donné.
    fn pads_ok(&self) -> bool {
        self.is_active() && self.pads_allowed.load(Ordering::SeqCst)
    }

    /// Les manettes sont permises (KyberNow Share), active ou non.
    pub(crate) fn pads_allowed(&self) -> bool {
        self.pads_allowed.load(Ordering::SeqCst)
    }

    // KyberNow Share.

    /// Ce que la chaîne laisse partir (KyberNow Share ; un hôte : tout). Un
    /// droit retiré se comporte comme une session qui passe derrière : le
    /// clavier et la souris retirés relâchent touches et clics tenus et
    /// coupent la souris relative ; les manettes retirées sont mises au repos
    /// (touches relâchées, axes au centre), leurs vibrations arrêtées puis
    /// ignorées, et une manette branchée ensuite n'est pas annoncée ; le
    /// presse-papiers retiré est en pause. Les manettes rendues sont
    /// réannoncées à l'ordinateur (lecteur du cœur, et
    /// [`InputPlatform::connected`] pour une app qui produit les siennes).
    /// La session de l'invité l'appelle elle-même à chaque démarrage de
    /// l'image et quand son rôle change.
    pub fn set_rights(&self, rights: InputRights) {
        let regained_pads;
        {
            let _switch = self.switch.lock().unwrap();
            let kbm = self.kbm_allowed.swap(rights.keyboard_mouse, Ordering::SeqCst);
            let pads = self.pads_allowed.swap(rights.gamepads, Ordering::SeqCst);
            let clipboard = self.clipboard_allowed.swap(rights.clipboard, Ordering::SeqCst);
            if (kbm, pads, clipboard) == (rights.keyboard_mouse, rights.gamepads, rights.clipboard) {
                return;
            }
            log::info!(
                "{}entrées : manettes {}, clavier et souris {}, presse-papiers {}",
                self.label.prefix(),
                if rights.gamepads { "permises" } else { "retenues" },
                if rights.keyboard_mouse { "permis" } else { "retenus" },
                if rights.clipboard { "permis" } else { "retenu" }
            );
            if let Some(c) = &self.clipboard {
                let paused = !(rights.clipboard && self.is_active());
                c.set_paused(paused);
                if !paused {
                    self.wake();
                }
            }
            self.apply_relative();
            if kbm && !rights.keyboard_mouse {
                self.release_all();
            }
            if pads && !rights.gamepads {
                self.rest_gamepads();
                self.stop_rumble();
            }
            regained_pads = !pads && rights.gamepads;
        }
        self.want_sound();
        if regained_pads && self.connected.load(Ordering::SeqCst) {
            self.announce_gamepads();
        }
    }

    pub fn rights(&self) -> InputRights {
        InputRights {
            gamepads: self.pads_allowed.load(Ordering::SeqCst),
            keyboard_mouse: self.kbm_allowed.load(Ordering::SeqCst),
            clipboard: self.clipboard_allowed.load(Ordering::SeqCst),
        }
    }

    /// Les manettes présentes, (ré)annoncées à l'ordinateur.
    fn announce_gamepads(&self) {
        if self.reader_attached() {
            crate::gamepads::global().connected(self);
        }
        self.platform.connected();
    }

    /// Toutes les manettes connues au repos : touches tenues relâchées, six
    /// axes au centre.
    fn rest_gamepads(&self) {
        let mut pads: HashSet<PadId> = self.combo.pads().into_iter().collect();
        pads.extend(self.axes.lock().unwrap().last.keys().copied());
        let mut pads: Vec<PadId> = pads.into_iter().collect();
        pads.sort_unstable();
        for id in pads {
            self.gamepad_axes_rest(id);
        }
        self.rest_extras();
    }

    /// Chaîne servie par le lecteur de manettes du cœur ([`crate::gamepads`]).
    pub(crate) fn set_reader_attached(&self, on: bool) {
        self.reader_attached.store(on, Ordering::Relaxed);
    }

    pub(crate) fn reader_attached(&self) -> bool {
        self.reader_attached.load(Ordering::Relaxed)
    }

    /// Le nom de l'ordinateur au début des lignes du journal de cette chaîne.
    pub(crate) fn label(&self) -> &Arc<Label> {
        &self.label
    }

    /// Vibration reçue de l'ordinateur : ignorée si la session n'est pas
    /// active ; jouée par le fil SDL du cœur s'il tourne, et donnée à la
    /// plateforme. Sur le fil réseau de kynput, sous le verrou de son routeur :
    /// pas le verrou du passage (`switch`, pris par `set_active` avant
    /// d'envoyer), celui des vibrations, que `set_active` prend après avoir
    /// basculé.
    pub(crate) fn rumble_received(&self, r: GamepadRumble) {
        let mut rumbling = self.rumbling.lock().unwrap();
        if !self.pads_ok() {
            return;
        }
        if r.large_motor != 0 || r.small_motor != 0 {
            rumbling.insert(r.id);
        } else {
            rumbling.remove(&r.id);
        }
        self.play_rumble(r);
    }

    fn play_rumble(&self, r: GamepadRumble) {
        if self.reader_attached() || self.core_pads {
            crate::gamepads::rumble(r);
        }
        self.platform.rumble(r);
    }

    /// La chaîne passe derrière : les manettes qu'elle faisait vibrer
    /// s'arrêtent (vibration nulle) ; leurs vibrations suivantes, arrêt du
    /// jeu compris, sont ignorées.
    fn stop_rumble(&self) {
        let mut rumbling = self.rumbling.lock().unwrap();
        let mut pads: Vec<PadId> = rumbling.drain().collect();
        pads.sort_unstable();
        for id in pads {
            self.play_rumble(GamepadRumble { id, large_motor: 0, small_motor: 0, duration_ms: 0 });
        }
        self.give_back_effects();
    }

    /// Paquets refusés par kynput, jamais arrivés.
    pub fn dropped_packets(&self) -> usize {
        self.packets.dropped()
    }

    /// Fin de session : plus rien ne part, l'ordinateur relâche tout.
    pub fn stop(&self) {
        if let Some(c) = &self.clipboard {
            c.stop();
        }
        {
            let mut axes = self.axes.lock().unwrap();
            axes.pending.clear();
            axes.flush_at = None;
        }
        let dropped = self.packets.stop();
        if dropped > 0 {
            log::info!("{}entrées : {dropped} paquets perdus pendant la session (file d'envoi pleine ou réseau absent)", self.label.prefix());
        }
        let _ = self.kynput.flush_keys();
        self.stopped.store(true, Ordering::Relaxed);
        // Des gâchettes laissées dures le resteraient après la session.
        self.give_back_effects();
        self.want_sound();
        self.release_sdl();
        self.wake();
    }

    /// Le fil SDL du cœur n'est plus tenu par cette chaîne (une fois).
    fn release_sdl(&self) {
        if self.sdl_held.swap(false, Ordering::SeqCst) {
            crate::gamepads::release_sdl();
        }
    }

    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
    }

    /// Arrête les gestionnaires de kynput (manettes SDL) ; sans effet s'ils le sont déjà.
    pub fn shutdown(&self) {
        let _ = self.kynput.stop();
    }

    /// À appeler une fois la chaîne branchée au réseau.
    pub fn start_clipboard(self: &Arc<Self>) {
        let Some(clipboard) = &self.clipboard else { return };
        let weak = Arc::downgrade(self);
        clipboard.set_send(move |packet| {
            if let Some(p) = weak.upgrade() {
                p.packets.send(packet, "presse-papiers");
            }
        });
        clipboard.start();
        self.wake();
    }

    /// Appelé quand les entrées rejoignent l'ordinateur (début de session,
    /// reconnexion).
    pub fn network_connected(&self) {
        log::info!("{}entrées reliées à l'ordinateur", self.label.prefix());
        self.connected.store(true, Ordering::SeqCst);
        // Les manettes du lecteur du cœur y sont branchées (l'app qui produit
        // les siennes les réannonce dans `connected`).
        self.announce_gamepads();
    }

    // Envoi.

    /// Paquet qui se rattrape tout seul au suivant : envoyé une fois, perdu
    /// s'il est refusé (voir `PacketQueue`).
    fn once(&self, packet: Option<OwnedPacket>, kind: &'static str) -> bool {
        match packet {
            Some(p) => self.packets.send(p, kind),
            None => false,
        }
    }

    /// Paquet qui ne se rattrape pas : réessayé jusqu'à succès ou 200 ms.
    fn reliably(&self, packet: Option<OwnedPacket>, kind: &'static str) {
        if let Some(p) = packet {
            self.packets.send_reliably(p, kind);
            if self.packets.has_backlog() {
                self.wake();
            }
        }
    }

    /// Un bouton, après la dernière position si la file de kynput l'avait
    /// refusée ([`PacketQueue::send_click`]).
    fn click(&self, button: MouseButtonType, pressed: bool) {
        if let Some(p) = OwnedPacket::from_packet(MouseButton { button, pressed }.to_packet(InputTarget::Host)) {
            self.packets.send_click(p);
            if self.packets.has_backlog() {
                self.wake();
            }
        }
    }

    pub fn mouse_move(&self, dx: i16, dy: i16) {
        if let Some(p) = self.presence() {
            p.moved_by(dx.into(), dy.into());
        }
        if !self.kbm_ok() {
            return;
        }
        self.packets.forget_position();
        self.once(OwnedPacket::from_packet(MouseMove { dx, dy }.to_packet(InputTarget::Host)), "déplacement relatif");
    }

    /// « Ctrl agit comme ⌘ » (docs/link-ui.md, « Face à une Station Mac ») :
    /// l'app le règle d'après [`keymap::control_as_command`], au départ et
    /// quand le réglage change en session.
    ///
    /// [`keymap::control_as_command`]: super::keymap::control_as_command
    pub fn set_control_as_command(&self, on: bool) {
        self.control_as_command.store(on, Ordering::Relaxed);
    }

    /// Le scancode à envoyer pour une touche tapée sur l'appareil (avant
    /// [`Self::key`]) : Ctrl et ⊞ échangés avec « Ctrl agit comme ⌘ ». Un
    /// relâchement suit l'appui : la touche se relâche telle qu'elle est
    /// partie, même si le réglage a changé entre-temps. Les combinaisons
    /// d'un menu (« ⌘ ⇥ ») partent telles quelles, sans passer par ici.
    pub fn outgoing_scancode(&self, scancode: u16, pressed: bool) -> u16 {
        let swapped = super::keymap::swap_control_command(scancode);
        if swapped == scancode {
            return scancode;
        }
        let on = self.control_as_command.load(Ordering::Relaxed);
        if !pressed {
            let held = self.held.lock().unwrap();
            match (held.is_held(scancode), held.is_held(swapped)) {
                (true, false) => return scancode,
                (false, true) => return swapped,
                _ => {}
            }
        }
        if on { swapped } else { scancode }
    }

    /// Touche par son scancode (Windows : tel quel ; Apple : `keymap::scancode`).
    /// Notée dans [`Self::held`] pour « tout relâcher ».
    pub fn key(&self, scancode: u16, pressed: bool) {
        if let Some(p) = self.presence() {
            p.key(scancode, pressed);
        }
        let _switch = self.switch.lock().unwrap();
        if pressed && !self.kbm_ok() {
            return;
        }
        self.held.lock().unwrap().key(scancode, pressed);
        self.reliably(OwnedPacket::from_packet(KeyboardKey { pressed, scancode }.to_packet(InputTarget::Host)), "touche");
    }

    /// Touche de modification (identifiant de la plateforme) tenue ou
    /// relâchée ; `false` : rien à envoyer, déjà dans cet état. Clavier pas
    /// encore à nous (session derrière une autre, droit pas donné) : l'appui
    /// n'est pas compté, son scancode ne partirait pas et la touche passerait
    /// ensuite pour tenue sur l'ordinateur (Ctrl + clic arrivait en clic seul).
    pub fn modifier(&self, id: u16, pressed: bool) -> bool {
        let _switch = self.switch.lock().unwrap();
        if pressed && !self.kbm_ok() {
            return false;
        }
        self.held.lock().unwrap().modifier(id, pressed)
    }

    /// Modificateurs réellement tenus → ceux à renvoyer appuyés (aucun tant
    /// que le clavier n'est pas à nous, voir [`Self::modifier`]).
    pub fn resync_modifiers(&self, held: &[u16]) -> Vec<u16> {
        let _switch = self.switch.lock().unwrap();
        let mut again = Vec::new();
        if self.kbm_ok() {
            self.held.lock().unwrap().resync_modifiers(held, |id| again.push(id));
        }
        again
    }

    /// Un clic ou un cran de molette : les modificateurs tenus sur l'appareil
    /// (`held`, leurs scancodes) partent d'abord si l'ordinateur ne les a pas,
    /// ni d'un côté ni de l'autre (docs/link-ui.md, « Modificateurs et
    /// clics »). Comme une touche tapée : [`Self::outgoing_scancode`].
    pub fn press_held_modifiers(&self, held: &[u16]) {
        for &scancode in held {
            let scancode = self.outgoing_scancode(scancode, true);
            let other = super::keymap::other_side(scancode);
            let known = {
                let held = self.held.lock().unwrap();
                held.is_held(scancode) || other.is_some_and(|o| held.is_held(o))
            };
            if !known {
                self.key(scancode, true);
            }
        }
    }

    /// Position absolue sur l'écran de l'ordinateur affiché (multi-écrans :
    /// l'écran principal).
    pub fn mouse(&self, x: i16, y: i16) {
        self.mouse_at(self.display_id, x, y);
    }

    /// Multi-écrans : position absolue sur l'écran `screen` de l'appareil,
    /// en pixels de l'écran de l'ordinateur qui lui correspond. Écran
    /// inconnu (pas de multi-écrans, Station à un écran) : l'écran principal.
    pub fn mouse_on(&self, screen: usize, x: i16, y: i16) {
        let display_id = self.screen_display_id(screen).unwrap_or(self.display_id);
        self.mouse_at(display_id, x, y);
    }

    fn mouse_at(&self, display_id: u32, x: i16, y: i16) {
        if let Some(p) = self.presence() {
            p.moved_to(display_id, x.into(), y.into());
        }
        if !self.kbm_ok() {
            return;
        }
        self.pen_leaves(display_id, x, y);
        if let Some(p) = OwnedPacket::from_packet(MousePosition { display_id, x, y }.to_packet(InputTarget::Host)) {
            self.packets.send_position(p);
        }
    }

    /// Stylet (docs/link-ui.md, « Stylet ») à (`x`, `y`) de l'écran
    /// `screen` de l'appareil (`None` : l'écran principal), en pixels de
    /// l'écran de l'ordinateur. Rend `false` quand le stylet doit partir en
    /// souris ([`Self::pen_available`] faux) : l'app envoie alors sa position
    /// et ses clics comme avant. Les changements de contact partent
    /// sûrement, les déplacements une fois (le suivant rattrape).
    pub fn pen_on(&self, screen: Option<usize>, x: i16, y: i16, pen: &super::PenInput) -> bool {
        if pen.in_range {
            self.pen_seen.store(true, Ordering::SeqCst);
        }
        if !self.pen_available() {
            return false;
        }
        let _switch = self.switch.lock().unwrap();
        let was = self.pen_contact.load(Ordering::SeqCst);
        if let Some(p) = self.presence() {
            if (pen.in_range && pen.contact) != was {
                p.act();
            } else {
                p.moved_to(self.display_id, x.into(), y.into());
            }
        }
        // Session derrière une autre, droit repris : rien ne part, sauf le
        // stylet levé s'il touchait.
        let gone = super::PenInput::default();
        let pen = if self.kbm_ok() { pen } else if was { &gone } else { return true };
        let contact = pen.in_range && pen.contact;
        let display_id = screen.and_then(|s| self.screen_display_id(s)).unwrap_or(self.display_id);
        let packet = OwnedPacket::from_packet(pen.to_kynput(display_id, x, y).to_packet(InputTarget::Host));
        *self.pen_last.lock().unwrap() = (display_id, x, y);
        self.packets.forget_position();
        if contact && !was {
            self.aims();
        }
        self.pen_contact.store(contact, Ordering::SeqCst);
        self.pen_in_range.store(pen.in_range, Ordering::SeqCst);
        if contact != was || !pen.in_range {
            self.reliably(packet, "stylet");
        } else {
            self.once(packet, "stylet");
        }
        true
    }

    /// La souris de l'appareil reprend : le stylet resté près de la surface
    /// part d'abord, là où va la souris.
    fn pen_leaves(&self, display_id: u32, x: i16, y: i16) {
        if self.pen_in_range.swap(false, Ordering::SeqCst) {
            self.pen_contact.store(false, Ordering::SeqCst);
            let gone = super::PenInput::default().to_kynput(display_id, x, y);
            self.reliably(OwnedPacket::from_packet(gone.to_packet(InputTarget::Host)), "stylet");
        }
    }

    /// La session donne à la chaîne ce qui suit les clics.
    pub(crate) fn attach_keyboard(&self, keyboard: Arc<crate::keyboard::KeyboardLink>) {
        let _ = self.keyboard.set(keyboard);
    }

    /// La session donne à la chaîne ce qui mesure l'absence.
    pub(crate) fn attach_presence(&self, presence: Arc<super::presence::Presence>) {
        let _ = self.presence.set(presence);
    }

    /// Ce que fait la personne compte pour la session qu'elle a devant elle,
    /// droit de jouer ou pas.
    pub(crate) fn presence(&self) -> Option<&super::presence::Presence> {
        self.presence.get().filter(|_| self.is_active()).map(|p| &**p)
    }

    fn aims(&self) {
        if let Some(keyboard) = self.keyboard.get() {
            keyboard.aimed();
        }
    }

    pub fn mouse_button(&self, button: MouseButtonType, pressed: bool) {
        if let Some(p) = self.presence() {
            p.act();
        }
        let _switch = self.switch.lock().unwrap();
        if pressed && !self.kbm_ok() {
            return;
        }
        if pressed && button == MouseButtonType::Left {
            self.aims();
        }
        self.held.lock().unwrap().mouse_button(button, pressed);
        self.click(button, pressed);
    }

    /// Molette, en crans : `dx` positif vers la droite, `dy` positif vers le
    /// bas, quel que soit l'ordinateur (docs/link-ui.md, « Molette »).
    pub fn wheel(&self, dx: f32, dy: f32) {
        if let Some(p) = self.presence() {
            p.wheel(dx.into(), dy.into());
        }
        if !self.kbm_ok() {
            return;
        }
        let dx = if self.wheel_reversed.load(Ordering::Relaxed) { -dx } else { dx };
        self.once(OwnedPacket::from_packet(MouseWheel { dx, dy }.to_packet(InputTarget::Host)), "molette");
    }

    /// L'ordinateur relâche tout ce qu'il tient de nous : touches, boutons de
    /// souris, boutons et axes des manettes. Même file que les autres paquets,
    /// donc réessayé s'il est refusé.
    pub fn flush_keys(&self) {
        self.reliably(OwnedPacket::from_packet(ControlEvent::FlushKeys.to_packet(InputTarget::Host)), "relâchement général");
    }

    /// Relâche sur l'ordinateur les touches et clics que nous y tenons (la
    /// fenêtre perd le clavier), sans toucher aux manettes.
    pub fn release_all(&self) {
        let mut releases = Vec::new();
        self.held.lock().unwrap().release(|r| releases.push(r));
        for r in releases {
            match r {
                Release::MouseButton(button) => self.click(button, false),
                Release::Key { scancode } => self.reliably(OwnedPacket::from_packet(KeyboardKey { pressed: false, scancode }.to_packet(InputTarget::Host)), "touche"),
            }
        }
    }

    /// Texte tapé (clavier de l'écran, de l'iPhone) : un caractère à la fois.
    pub fn type_text(&self, text: &str) {
        if let Some(p) = self.presence() {
            p.act();
        }
        if !self.kbm_ok() {
            return;
        }
        // Un caractère par paquet ; ils attendent leur tour tant que la file
        // avance (COEUR-18), au plus TEXT_MAX par appel.
        let count = text.chars().count();
        if count > TEXT_MAX {
            log::warn!("{}entrées : texte de {count} caractères, coupé à {TEXT_MAX}", self.label.prefix());
        }
        for character in text.chars().take(TEXT_MAX) {
            let packet = (Unicode { character }).to_packet(InputTarget::Host).and_then(OwnedPacket::from_packet);
            if let Some(p) = packet {
                self.packets.send_text(p, "texte");
            }
        }
        if self.packets.has_backlog() {
            self.wake();
        }
    }

    // Manettes produites par l'app (Apple TV, iPhone, iPad, Android, Linux, webOS).

    pub fn gamepad_plug(&self, id: PadId, vendor_id: Option<u16>, product_id: Option<u16>) {
        self.plug_pad(id, (vendor_id, product_id), false);
    }

    /// La manette dessinée à l'écran du téléphone ou de la tablette. Elle se dit
    /// elle-même : bien des vraies manettes ont les numéros d'une Xbox 360.
    pub fn gamepad_plug_on_screen(&self, id: PadId) {
        self.plug_pad(id, XBOX, true);
    }

    fn plug_pad(&self, id: PadId, real: PadIds, on_screen: bool) {
        self.combo.note(id);
        // Manettes retenues (KyberNow Share) : annoncée quand elles seront rendues.
        if !self.pads_allowed() {
            return;
        }
        let ids = {
            let mut plugged = self.plugged.lock().unwrap();
            if on_screen {
                plugged.on_screen = Some(id);
            } else if plugged.on_screen == Some(id) {
                plugged.on_screen = None;
            }
            let ids = plugged.ids(id, real);
            plugged.pads.insert(id, (real, ids));
            ids
        };
        // Déjà là, la liaison repart : l'ordinateur en crée une autre.
        self.give_back_effect(id);
        self.send_plug(id, ids);
    }

    fn send_plug(&self, id: PadId, (vendor_id, product_id): PadIds) {
        let packet = GamepadControl::Plug { id, vendor_id, product_id }.to_packet(InputTarget::Host).and_then(OwnedPacket::from_packet);
        self.reliably(packet, "manette branchée");
        let caps = self.extras.lock().unwrap().plugged(id);
        self.send_extras(caps, true);
    }

    fn send_unplug(&self, id: PadId) {
        let packet = GamepadControl::Unplug { id }.to_packet(InputTarget::Host).and_then(OwnedPacket::from_packet);
        self.reliably(packet, "manette débranchée");
    }

    /// « Manette vue par les jeux » ; `station` : l'ordinateur sait créer une
    /// DualSense, si on le sait déjà. Une manette dont l'annonce change se
    /// reconnecte aussitôt.
    pub fn set_pad_view(&self, view: PadView, station: Option<bool>) {
        let changed = {
            let mut plugged = self.plugged.lock().unwrap();
            plugged.view = Some(view);
            // L'annonce de l'ordinateur lui-même l'emporte.
            plugged.dualsense = self.host_dualsense().or(station).or(plugged.dualsense);
            plugged.changed()
        };
        self.reconnect_pads(changed);
    }

    fn reconnect_pads(&self, changed: Vec<(PadId, PadIds)>) {
        if !self.pads_allowed() {
            return;
        }
        for (id, ids) in changed {
            log::info!("{}manette {id} : annoncée {:04x}:{:04x}", self.label.prefix(), ids.0.unwrap_or(0), ids.1.unwrap_or(0));
            // Le jeu perd cette manette : il ne desserrera plus ses gâchettes.
            self.give_back_effect(id);
            self.gamepad_axes_rest(id);
            self.send_unplug(id);
            self.send_plug(id, ids);
        }
    }

    /// L'ordinateur sait créer une DualSense ; `None` : il ne l'a pas dit.
    pub fn host_dualsense(&self) -> Option<bool> {
        self.extras.lock().unwrap().host().map(|(model, _)| model == PadModel::DualSense)
    }

    /// Ce que les jeux voient de chaque manette, et ce qui marche ainsi.
    pub fn pad_reports(&self) -> Vec<PadReport> {
        self.extras.lock().unwrap().report()
    }

    // Une DualSense au-delà de ses touches ([`super::pad_extras`]).

    fn send_extras(&self, extras: impl IntoIterator<Item = GamepadExtra>, sure: bool) {
        for extra in extras {
            let packet = extra.to_packet(InputTarget::Host).and_then(OwnedPacket::from_packet);
            if sure {
                self.reliably(packet, "capteurs de manette");
            } else if let Some(p) = packet {
                self.packets.send_quietly(p);
            }
        }
    }

    /// Les capteurs et le pavé tactile peuvent partir : comme les touches,
    /// et pas pendant que l'app a pris la manette.
    fn extras_ok(&self) -> bool {
        self.pads_ok() && !self.gate.get().is_some_and(|g| g.captured())
    }

    /// Ce que la manette a ([`pad_extras::feature`]), avant ou après son branchement.
    pub fn gamepad_features(&self, id: PadId, features: u32) {
        let caps = self.extras.lock().unwrap().set_features(id, features);
        if self.pads_allowed() {
            self.send_extras(caps, true);
        }
    }

    /// Mesure du gyroscope (rad/s) ou de l'accéléromètre (m/s²), dans les axes
    /// de SDL ; horodatage de la manette ou de l'appareil, en microsecondes.
    /// Un mouvement ne dit pas que la personne est là : une manette posée sur
    /// une table mesure toujours quelque chose.
    pub fn gamepad_sensor(&self, id: PadId, gyro: bool, data: [f32; 3], timestamp_us: u64) {
        if self.extras_ok() && self.extras.lock().unwrap().sensor(id, gyro, data, timestamp_us, self.clock.now()) {
            self.wake();
        }
    }

    /// Un doigt (0 ou 1) sur le pavé tactile, de 0 à 1 depuis la gauche et le
    /// haut ; `None` : levé.
    pub fn gamepad_finger(&self, id: PadId, finger: usize, at: Option<(f32, f32)>) {
        self.touching(id, at.is_some(), |x, now| x.finger(id, finger, at, now));
    }

    /// Clic du pavé tactile.
    pub fn gamepad_touch_click(&self, id: PadId, pressed: bool) {
        self.touching(id, pressed, |x, _| x.click(id, pressed));
    }

    /// Touche du micro de la manette.
    pub fn gamepad_mute(&self, id: PadId, pressed: bool) {
        self.touching(id, pressed, |x, _| x.mute(id, pressed));
    }

    fn touching(&self, id: PadId, down: bool, change: impl FnOnce(&mut PadExtras, Duration) -> Option<GamepadExtra>) {
        if down && let Some(p) = self.presence() {
            p.pad_touched(id);
        }
        let _switch = self.switch.lock().unwrap();
        if down && !self.extras_ok() {
            return;
        }
        let (now_due, waits) = {
            let mut extras = self.extras.lock().unwrap();
            let due = change(&mut extras, self.clock.now());
            (due, extras.next_deadline().is_some())
        };
        self.send_extras(now_due, true);
        if waits {
            self.wake();
        }
    }

    /// Batterie de la manette (0 à 100, ou [`pad_extras::BATTERY_UNKNOWN`]).
    pub fn gamepad_battery(&self, id: PadId, percent: u8, charging: bool) {
        let packet = self.extras.lock().unwrap().battery(id, percent, charging);
        if self.pads_allowed() {
            self.send_extras(packet, false);
        }
    }

    /// L'app prend la manette pour son menu : plus de doigt posé ni de
    /// rotation pour le jeu. À elle de ne plus rien en envoyer ensuite.
    pub fn gamepad_extras_rest(&self) {
        self.rest_extras();
    }

    fn rest_extras(&self) {
        let rest = self.extras.lock().unwrap().rest();
        self.send_extras(rest, true);
    }

    fn flush_extras(&self) {
        // Ce que l'ordinateur a dit, hors de son routeur.
        loop {
            let next = self.extras_received.lock().unwrap().pop_front();
            let Some(extra) = next else { break };
            self.host_said(extra);
        }
        // Le verrou des touches n'est pris que s'il y a quelque chose à envoyer.
        let now = self.clock.now();
        if self.extras.lock().unwrap().next_deadline().is_none_or(|at| at > now) {
            return;
        }
        let _switch = self.switch.lock().unwrap();
        let due = self.extras.lock().unwrap().due(now);
        if self.extras_ok() {
            self.send_extras(due, false);
        }
    }

    fn host_said(&self, extra: GamepadExtra) {
        match extra {
            GamepadExtra::Host { model, features } => {
                log::info!("{}manettes : l'ordinateur crée une {model:?} (capacités {features:#x})", self.label.prefix());
                let caps = self.extras.lock().unwrap().announced(model, features);
                let changed = {
                    let mut plugged = self.plugged.lock().unwrap();
                    plugged.dualsense = Some(model == PadModel::DualSense);
                    plugged.changed()
                };
                if self.pads_allowed() {
                    self.send_extras(caps, true);
                }
                self.reconnect_pads(changed);
                self.host_sound.store(features & (feature::HD_HAPTICS | feature::SPEAKER) != 0, Ordering::SeqCst);
                self.want_sound();
            }
            GamepadExtra::Model { id, model, features } => {
                let (due, motion) = {
                    let mut extras = self.extras.lock().unwrap();
                    (extras.seen(id, model, features), extras.wants_motion(id))
                };
                log::info!("{}manette {id} : les jeux voient une {model:?} (capacités {features:#x})", self.label.prefix());
                if self.extras_ok() {
                    self.send_extras(due, true);
                }
                self.platform.pad_motion_wanted(id, motion);
            }
            _ => {}
        }
    }

    /// La carte son de la manette est à ouvrir ou à rendre : si l'ordinateur a
    /// de quoi y jouer, à qui a droit aux manettes, tant que la session dure.
    fn want_sound(&self) {
        let mut now = self.sound_wanted.lock().unwrap();
        let wanted = self.host_sound.load(Ordering::SeqCst) && self.pads_allowed() && !self.is_stopped();
        if std::mem::replace(&mut *now, wanted) != wanted {
            self.platform.pad_sound(wanted);
        }
    }

    /// Le son d'un jeu pour une manette : joué si elle a de quoi, et si la
    /// session est devant.
    fn play_sound(&self, extra: GamepadExtra) {
        let hd = crate::playstation::dualsense::hd_haptics();
        let plays = |id, feature, seq| self.pads_ok() && !self.is_stopped() && self.extras.lock().unwrap().sounds(id, feature, seq);
        match extra {
            GamepadExtra::Haptics { id, seq, pcm } if plays(id, feature::HD_HAPTICS, seq) => hd.play_haptics(&pcm),
            GamepadExtra::Speaker { id, seq, start, data } if plays(id, feature::SPEAKER, seq) => {
                let _playing = self.playing.lock().unwrap();
                if self.extras.lock().unwrap().speaker_on(id) {
                    self.play_effect(id, &pad_extras::speaker_effect(true));
                }
                hd.play_speaker(start, &data);
            }
            _ => {}
        }
    }

    /// Reçu de l'ordinateur, sur le fil réseau de kynput, sous le verrou de
    /// son routeur : les effets sont joués tout de suite comme les
    /// vibrations, le reste attend le fil des entrées.
    pub(crate) fn extra_received(&self, extra: GamepadExtra) {
        if let GamepadExtra::Effect { id, report } = extra {
            let _playing = self.playing.lock().unwrap();
            if self.pads_ok() && !self.is_stopped() && self.extras.lock().unwrap().effect(id) {
                self.play_effect(id, &pad_extras::safe_effect(&report));
            }
            return;
        }
        if matches!(extra, GamepadExtra::Haptics { .. } | GamepadExtra::Speaker { .. }) {
            return self.play_sound(extra);
        }
        // Les effets de cette manette suivent sa réponse de près : ils seront
        // là avant que le fil des entrées ne la traite.
        if let GamepadExtra::Model { id, .. } = extra {
            self.extras.lock().unwrap().answered(id);
        }
        let mut received = self.extras_received.lock().unwrap();
        // Une annonce et une réponse par manette : au-delà, l'ordinateur s'emballe.
        if received.len() < 64 {
            received.push_back(extra);
        }
        drop(received);
        self.wake();
    }

    fn play_effect(&self, id: PadId, report: &[u8; EFFECT_SIZE]) {
        if self.reader_attached() || self.core_pads {
            crate::gamepads::effect(id, report.to_vec());
        }
        self.platform.pad_effect(id, report);
    }

    /// Gâchettes et lumières qu'un jeu tenait : rendues à la manette.
    fn give_back_effects(&self) {
        let _playing = self.playing.lock().unwrap();
        self.give_back_speakers(None);
        let pads = self.extras.lock().unwrap().take_effects();
        for id in pads {
            self.play_effect(id, &pad_extras::reset_effect(id));
        }
    }

    /// Sous `playing`.
    fn give_back_speakers(&self, only: Option<PadId>) {
        let speakers = self.extras.lock().unwrap().take_speakers(only);
        for id in speakers {
            self.play_effect(id, &pad_extras::speaker_effect(false));
        }
    }

    /// L'ordinateur va perdre cette manette : rendue si un jeu la tenait.
    fn give_back_effect(&self, id: PadId) {
        let _playing = self.playing.lock().unwrap();
        self.give_back_speakers(Some(id));
        if self.extras.lock().unwrap().leaves(id) {
            self.play_effect(id, &pad_extras::reset_effect(id));
        }
    }

    pub fn gamepad_unplug(&self, id: PadId) {
        {
            let mut axes = self.axes.lock().unwrap();
            axes.last.remove(&id);
            axes.pending.remove(&id);
            axes.raw.remove(&id);
        }
        self.combo.forget(id);
        self.extras.lock().unwrap().unplugged(id);
        {
            let mut plugged = self.plugged.lock().unwrap();
            plugged.pads.remove(&id);
            plugged.on_screen.take_if(|p| *p == id);
        }
        self.send_unplug(id);
    }

    /// Touche de manette : envoyée tout de suite, et passée à la combinaison.
    pub fn gamepad_button(&self, id: PadId, button: PadButton, pressed: bool) {
        if let Some(p) = self.presence() {
            p.pad_button(id, button.to_u32(), pressed);
        }
        let _switch = self.switch.lock().unwrap();
        if pressed && !self.pads_ok() {
            return;
        }
        self.combo.button(id, button, pressed);
        if self.combo.next_deadline().is_some() {
            self.wake();
        }
        self.reliably(Self::button_packet(id, button, pressed), "manette");
    }

    fn button_packet(id: PadId, button: PadButton, pressed: bool) -> Option<OwnedPacket> {
        let b = sys::kynput_GamepadEventButton {
            id,
            type_: button.to_u32(),
            pressed,
        };
        unsafe { OwnedPacket::from_raw(sys::kynput_gamepad_button_to_packet(HOST, &b)) }
    }

    fn axis_packet(id: PadId, axis: PadAxis, value: i16) -> Option<OwnedPacket> {
        let a = sys::kynput_GamepadEventAxis {
            id,
            type_: axis.to_u32(),
            value,
        };
        unsafe { OwnedPacket::from_raw(sys::kynput_gamepad_axis_to_packet(HOST, &a)) }
    }

    // Axes : un axe ne part que s'il a bougé (au 1/512 de la course), et les
    // axes d'une tranche de 4 ms partent ensemble : GameController signale X et
    // Y d'un stick même si un seul a changé, et une DualSense en Bluetooth
    // produit jusqu'à ~1 500 paquets par seconde, de quoi remplir la file
    // d'envoi de kynput (64 paquets, jetés sans retour) et perdre des
    // relâchements. Un axe en mouvement se rattrape au suivant ; son retour au
    // repos, non : il part par la file de secours. Une valeur refusée (file
    // pleine, ou un retour au repos qui attend encore devant elle) reste en
    // attente de la tranche suivante. Les touches partent tout de suite, elles.

    /// Changement au 1/512 de la course ; un retour exact au repos passe toujours.
    pub fn axis_moved(last: Option<i16>, value: i16) -> bool {
        match last {
            None => true,
            Some(last) if value == 0 => last != 0,
            Some(last) => (last >> 7) != (value >> 7),
        }
    }

    /// Valeur d'un axe produit par l'app : filtrée, regroupée, envoyée (voir ci-dessus).
    /// `value` : tel que la manette le donne ; la zone de ses sticks est
    /// appliquée ici ([`pad_zone`]).
    pub fn gamepad_axis(&self, id: PadId, axis: PadAxis, value: i16) {
        let Some(zones) = self.zones.zones(id) else { return self.axes_in(id, [(axis, value)]) };
        let raw = self.axes.lock().unwrap().raw_with(id, axis, value);
        self.axes_in(id, zones.changed(&raw, axis));
    }

    /// La zone de cette manette vient de changer : ses sticks, corrigés,
    /// partent sans attendre qu'ils bougent.
    pub(crate) fn zones_changed(&self, id: PadId) {
        let (raw, known) = {
            let mut axes = self.axes.lock().unwrap();
            let Some(last) = axes.last.get(&id) else { return };
            let known = PadAxis::ALL.map(|a| last.contains_key(&a));
            let raw = axes.raw_of(id);
            match self.zones.zones(id) {
                Some(_) => axes.raw.insert(id, raw),
                None => axes.raw.remove(&id),
            };
            (raw, known)
        };
        let now = self.zones.zones(id).unwrap_or_default().all(&raw);
        self.axes_in(id, PadAxis::ALL.into_iter().zip(now).zip(known).filter(|(_, known)| *known).map(|(v, _)| v));
    }

    /// Des axes déjà corrigés, qui partent dans la même tranche.
    pub(crate) fn axes_in(&self, id: PadId, values: impl IntoIterator<Item = (PadAxis, i16), IntoIter: Clone>) {
        let values = values.into_iter();
        // Avant les verrous : la présence prévient la session.
        if let Some(p) = self.presence() {
            for (axis, value) in values.clone() {
                p.pad_axis(id, axis.to_u32(), value);
            }
        }
        let _switch = self.switch.lock().unwrap();
        let ok = self.pads_ok();
        let mut axes = self.axes.lock().unwrap();
        let mut moved = false;
        for (axis, value) in values {
            let last = axes.last.get(&id).and_then(|m| m.get(&axis)).copied();
            if (value != 0 && !ok) || !Self::axis_moved(last, value) {
                continue;
            }
            axes.last.entry(id).or_default().insert(axis, value);
            axes.pending.entry(id).or_default().insert(axis, value);
            moved = true;
        }
        if moved && axes.flush_at.is_none() {
            axes.flush_at = Some(self.clock.now() + AXIS_SLICE);
            drop(axes);
            self.wake();
        }
    }

    /// Une manette au repos : touches tenues relâchées, six axes au centre, tout
    /// de suite et sûrement (l'app prend la manette, arrière-plan, fin de
    /// session) ; ce qui attendait est oublié.
    pub fn gamepad_axes_rest(&self, id: PadId) {
        // Ses touches aussi : le menu qui s'ouvre prend leur relâchement, et
        // le jeu garderait enfoncée celle que l'on tenait.
        let mut held: Vec<PadButton> = self.combo.pressed(id).into_iter().collect();
        held.sort_by_key(|b| b.to_u32());
        for button in held {
            self.combo.button(id, button, false);
            self.reliably(Self::button_packet(id, button, false), "manette");
        }
        {
            let mut axes = self.axes.lock().unwrap();
            axes.pending.remove(&id);
            axes.raw.remove(&id);
            let last = axes.last.entry(id).or_default();
            for axis in PadAxis::ALL {
                last.insert(axis, 0);
            }
        }
        for axis in PadAxis::ALL {
            self.send_axis(id, axis, 0);
        }
    }

    fn flush_axes(&self) {
        let _switch = self.switch.lock().unwrap();
        let mut axes = self.axes.lock().unwrap();
        let Some(at) = axes.flush_at else { return };
        let now = self.clock.now();
        if now < at {
            return;
        }
        axes.flush_at = None;
        let mut pending = std::mem::take(&mut axes.pending);
        if !self.pads_ok() {
            // Passée derrière depuis (ou manettes retenues) : seuls les retours au repos partent.
            for values in pending.values_mut() {
                values.retain(|_, value| *value == 0);
            }
        }
        for (id, values) in pending.iter_mut() {
            values.retain(|axis, value| !self.send_axis(*id, *axis, *value));
        }
        pending.retain(|_, values| !values.is_empty());
        if !pending.is_empty() {
            axes.flush_at = Some(now + AXIS_SLICE);
        }
        // Ce qui est arrivé pendant l'envoi s'ajoute à ce qui reste.
        for (id, values) in axes.pending.drain().collect::<Vec<_>>() {
            pending.entry(id).or_default().extend(values);
        }
        axes.pending = pending;
    }

    /// `false` : la valeur n'est pas partie (à représenter).
    fn send_axis(&self, id: PadId, axis: PadAxis, value: i16) -> bool {
        if value == 0 {
            self.reliably(Self::axis_packet(id, axis, 0), "axe de manette");
            return true;
        }
        self.once(Self::axis_packet(id, axis, value), "axe de manette")
    }

    // Minuteries.

    /// Fait tout ce qui est dû : paquets du presse-papiers reçus, réessais,
    /// axes regroupés, combinaison, presse-papiers de l'appareil.
    pub fn poll(&self) {
        loop {
            let next = self.received.lock().unwrap().pop_front();
            match next {
                Some(packet) => {
                    if let Some(c) = &self.clipboard {
                        c.received(&packet);
                    }
                }
                None => break,
            }
        }
        self.packets.poll();
        self.flush_axes();
        self.flush_extras();
        self.combo.poll();
        if let Some(c) = &self.clipboard {
            c.poll();
        }
    }

    /// Quand appeler [`Self::poll`] au plus tard (`None` : rien n'attend).
    pub fn next_deadline(&self) -> Option<Duration> {
        if !self.received.lock().unwrap().is_empty() || !self.extras_received.lock().unwrap().is_empty() {
            return Some(self.clock.now());
        }
        [
            self.packets.next_deadline(),
            self.axes.lock().unwrap().flush_at,
            self.extras.lock().unwrap().next_deadline(),
            self.combo.next_deadline(),
            self.clipboard.as_ref().and_then(|c| c.next_deadline()),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// Réveille le fil des entrées (quelque chose attend ou vient d'arriver).
    pub fn wake(&self) {
        *self.driver.woken.lock().unwrap() = true;
        self.driver.cvar.notify_one();
    }

    /// Un fil qui appelle [`Self::poll`] à chaque échéance et à chaque réveil,
    /// jusqu'à [`Self::stop`] (ou la disparition de la chaîne). Les apps qui
    /// n'ont pas de file à elles pour cela s'en servent ; l'horloge donnée
    /// doit alors avancer avec le temps réel.
    pub fn spawn_driver(self: &Arc<Self>) -> std::io::Result<JoinHandle<()>> {
        let weak = Arc::downgrade(self);
        let driver = self.driver.clone();
        let label = self.label.clone();
        std::thread::Builder::new().name("kybernow-entrees".into()).spawn(move || {
            journal::enter(label);
            loop {
                let Some(p) = weak.upgrade() else { break };
                if p.is_stopped() {
                    break;
                }
                p.poll();
                let wait = p.next_deadline().map(|at| at.saturating_sub(p.clock.now()));
                drop(p);
                let mut woken = driver.woken.lock().unwrap();
                if !*woken {
                    woken = match wait {
                        Some(d) => driver.cvar.wait_timeout(woken, d).unwrap().0,
                        None => driver.cvar.wait(woken).unwrap(),
                    };
                }
                *woken = false;
            }
        })
    }
}

impl Drop for InputPipeline {
    fn drop(&mut self) {
        self.release_sdl();
        self.stopped.store(true, Ordering::Relaxed);
        *self.driver.woken.lock().unwrap() = true;
        self.driver.cvar.notify_all();
    }
}

// Gestionnaires kynput.

struct Producer {
    types: Vec<InputType>,
}

impl HandlerInterface for Producer {
    fn start(&self) {}
    fn stop(&self) {}
    fn produced_types(&self) -> Option<Vec<InputType>> {
        Some(self.types.clone())
    }
}

struct CursorHandler {
    pipeline: Weak<InputPipeline>,
    /// Dernière forme partie, par couche de l'appareil (adresse de la
    /// couche) : un simple déplacement renvoie la même image (kyber-patches
    /// serveur 0006), inutile de la refaire ; un pointeur qui passe sur un
    /// autre écran y arrive avec sa forme, que la couche de cet écran n'a pas
    /// encore. Par couche et non par écran de l'ordinateur : à un écran,
    /// tous les écrans du PC vont à la même couche (COEUR-17).
    last_shapes: Mutex<HashMap<usize, ShapeMemo>>,
}

impl HandlerInterface for CursorHandler {
    fn start(&self) {}
    fn stop(&self) {}
    fn query_type_metadata(&self, t: InputType) -> Option<InputTypeMetadata> {
        (t == InputType::Cursor).then_some(InputTypeMetadata::Cursor { format: CursorFormat::Raw })
    }
}

impl ConsumerInterface for CursorHandler {
    fn consume(&self, packet: Packet) {
        let Some(cursor) = Cursor::from_packet(&packet) else { return };
        let Some(pipeline) = self.pipeline.upgrade() else { return };
        let display_id = cursor.display_id;
        let Some(layer) = pipeline.pointer_for(display_id) else { return };
        if pipeline.is_extra(display_id) {
            return layer.left_screen();
        }
        let remote = {
            let mut shapes = self.last_shapes.lock().unwrap();
            decode_cursor(cursor, shapes.entry(Arc::as_ptr(&layer) as usize).or_default())
        };
        layer.remote_cursor_changed(remote);
    }
}

impl HandlerConsumerInterface for CursorHandler {
    fn handled_types(&self) -> Vec<InputType> {
        vec![InputType::Cursor]
    }
}

/// Caractères au plus d'un texte tapé ou collé d'un coup.
pub const TEXT_MAX: usize = 4096;

/// Côté le plus grand d'une forme de pointeur acceptée.
const CURSOR_MAX: u32 = 1024;

/// La dernière forme partie vers une couche : largeur, hauteur, pixels.
pub(crate) type ShapeMemo = Option<(u32, u32, Vec<u32>)>;

/// Forme ARGB du pointeur (32 bits, non prémultipliée) telle que kynput la
/// livre, dédoublonnée : `None` quand elle n'a pas changé, ou qu'elle est
/// entièrement transparente (lecteurs vidéo, certains jeux : le Mac
/// garderait un pointeur invisible ; on garde la forme précédente). La
/// comparaison est une simple comparaison de mémoire (plus d'empreinte
/// SipHash de tous les pixels sous le verrou du routeur, COEUR-36).
pub(crate) fn decode_cursor(c: Cursor, last_shape: &mut ShapeMemo) -> RemoteCursor {
    let position = (c.x, c.y);
    let visible = c.visible;
    let (width, height) = (c.width, c.height);
    let CursorData::Raw(raw) = c.data else {
        return RemoteCursor { visible, image: None, position };
    };
    // Taille contrôlée sans débordement (65537 × 65537 rebouclait à 131 073
    // et passait le contrôle, COEUR-08), et plafonnée : aucun pointeur ne
    // dépasse 1024 × 1024, même agrandi.
    let count = match width.checked_mul(height) {
        Some(n) if width > 0 && height > 0 && width <= CURSOR_MAX && height <= CURSOR_MAX => n as usize,
        _ => return RemoteCursor { visible, image: None, position },
    };
    if raw.len() < count {
        return RemoteCursor { visible, image: None, position };
    }
    let pixels = &raw[..count];
    if last_shape.as_ref().is_some_and(|(w, h, p)| (*w, *h) == (width, height) && p.as_slice() == pixels) {
        return RemoteCursor { visible, image: None, position };
    }
    match last_shape {
        Some((w, h, p)) => {
            (*w, *h) = (width, height);
            p.clear();
            p.extend_from_slice(pixels);
        }
        None => *last_shape = Some((width, height, pixels.to_vec())),
    }
    if pixels.iter().all(|p| p >> 24 == 0) {
        return RemoteCursor { visible, image: None, position };
    }
    RemoteCursor {
        visible,
        image: Some(Shape {
            width,
            height,
            argb: pixels.into(),
            hot_x: c.xhot.min(width - 1),
            hot_y: c.yhot.min(height - 1),
        }),
        position,
    }
}

struct ClipboardHandler {
    pipeline: Weak<InputPipeline>,
}

impl HandlerInterface for ClipboardHandler {
    fn start(&self) {}
    fn stop(&self) {}
    fn produced_types(&self) -> Option<Vec<InputType>> {
        Some(vec![InputType::Clipboard])
    }
}

impl ConsumerInterface for ClipboardHandler {
    /// Le routeur appelle sous son verrou : le paquet est copié et traité par
    /// `poll`, d'où la réponse repart sans réentrer dans le routeur.
    fn consume(&self, packet: Packet) {
        let Some(pipeline) = self.pipeline.upgrade() else { return };
        let copy = unsafe { OwnedPacket::from_raw(sys::kynput_packet_clone(packet.to_ptr())) };
        if let Some(copy) = copy {
            pipeline.received.lock().unwrap().push_back(copy);
            pipeline.wake();
        }
    }
}

impl HandlerConsumerInterface for ClipboardHandler {
    fn handled_types(&self) -> Vec<InputType> {
        vec![InputType::Clipboard]
    }
}

struct RumbleHandler {
    pipeline: Weak<InputPipeline>,
}

impl HandlerInterface for RumbleHandler {
    fn start(&self) {}
    fn stop(&self) {}
}

impl ConsumerInterface for RumbleHandler {
    fn consume(&self, packet: Packet) {
        let mut r = sys::kynput_GamepadEventRumble {
            id: 0,
            large_motor: 0,
            small_motor: 0,
            duration: 0,
        };
        if !unsafe { sys::kynput_gamepad_rumble_from_packet(packet.to_ptr(), &mut r) } {
            return;
        }
        let Some(pipeline) = self.pipeline.upgrade() else { return };
        pipeline.rumble_received(GamepadRumble {
            id: r.id,
            large_motor: r.large_motor,
            small_motor: r.small_motor,
            duration_ms: i32::from(r.duration),
        });
    }
}

impl HandlerConsumerInterface for RumbleHandler {
    fn handled_types(&self) -> Vec<InputType> {
        vec![InputType::GamepadEvent]
    }
}

struct ExtraHandler {
    pipeline: Weak<InputPipeline>,
}

impl HandlerInterface for ExtraHandler {
    fn start(&self) {}
    fn stop(&self) {}
}

impl ConsumerInterface for ExtraHandler {
    fn consume(&self, packet: Packet) {
        if let (Some(pipeline), Some(extra)) = (self.pipeline.upgrade(), GamepadExtra::from_packet(&packet)) {
            pipeline.extra_received(extra);
        }
    }
}

impl HandlerConsumerInterface for ExtraHandler {
    fn handled_types(&self) -> Vec<InputType> {
        vec![InputType::GamepadExtra]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::clock::ManualClock;
    use crate::input::packet_queue::tests::Host;
    use kynput_rs::RouterHook;

    struct Quiet;
    impl InputPlatform for Quiet {}

    /// Pourquoi une vibration ne se joue pas sur place : tant que kynput livre
    /// un paquet reçu, une commande de l'appareil ne part pas (Android, manettes
    /// Bluetooth : l'écriture y est lente).
    #[test]
    fn un_rappel_lent_retient_les_commandes() {
        const SLOW: Duration = Duration::from_millis(150);
        struct Slow(std::sync::mpsc::SyncSender<()>);
        impl HandlerInterface for Slow {
            fn start(&self) {}
            fn stop(&self) {}
        }
        impl ConsumerInterface for Slow {
            fn consume(&self, _: Packet) {
                let _ = self.0.send(());
                std::thread::sleep(SLOW);
            }
        }
        impl HandlerConsumerInterface for Slow {
            fn handled_types(&self) -> Vec<InputType> {
                vec![InputType::GamepadEvent]
            }
        }
        let button = |target| {
            let b = sys::kynput_GamepadEventButton { id: 0, type_: PadButton::A.to_u32(), pressed: true };
            unsafe { OwnedPacket::from_raw(sys::kynput_gamepad_button_to_packet(target, &b)) }.unwrap()
        };
        let kynput = Pipeline::new(Config::default_client());
        let (tx, entered) = std::sync::mpsc::sync_channel(1);
        let _ = kynput.plug_handler(kynput_rs::create_handler_consumer_instance(Arc::new(Slow(tx))));
        let sink = Arc::new(KynputSink::of(&kynput));
        let received = { let s = sink.clone(); let p = button(sys::kynput_InputTarget_KYNPUT_INPUT_TARGET_CLIENT); std::thread::spawn(move || s.consume(p)) };
        entered.recv_timeout(Duration::from_secs(2)).expect("paquet reçu livré");
        let t = std::time::Instant::now();
        sink.consume(button(HOST));
        assert!(t.elapsed() > SLOW / 2, "{:?}", t.elapsed());
        received.join().unwrap();
    }

    struct Bench {
        host: Arc<Host>,
        clock: Arc<ManualClock>,
        pipeline: Arc<InputPipeline>,
    }

    impl Bench {
        fn new() -> Self {
            let host = Arc::new(Host::default());
            let clock = Arc::new(ManualClock::new());
            let pointer = Arc::new(PointerLayer::new(clock.clone(), true));
            let pipeline = InputPipeline::new_with_sink(
                Options {
                    display_id: 1,
                    host_size: (1920, 1080),
                    clipboard: None,
                    gamepads_from_app: true,
                },
                pointer,
                Arc::new(Quiet),
                clock.clone(),
                host.clone(),
            );
            Self { host, clock, pipeline }
        }

        fn elapse(&self, ms: u64) {
            for _ in 0..ms {
                self.clock.advance(Duration::from_millis(1));
                self.pipeline.poll();
            }
        }
    }

    // Une DualSense au-delà de ses touches (docs/dualsense.md).

    const DUALSENSE: (Option<u16>, Option<u16>) = (Some(0x054c), Some(0x0ce6));
    const ALL_FEATURES: u32 = 0x7f;

    /// Une plateforme qui garde les effets reçus et les capteurs demandés.
    #[derive(Default)]
    struct Effects(Mutex<Vec<(PadId, [u8; EFFECT_SIZE])>>, Mutex<Vec<(PadId, bool)>>, Mutex<Vec<bool>>);
    impl InputPlatform for Effects {
        fn pad_effect(&self, pad: PadId, report: &[u8; EFFECT_SIZE]) {
            self.0.lock().unwrap().push((pad, *report));
        }
        fn pad_motion_wanted(&self, pad: PadId, wanted: bool) {
            self.1.lock().unwrap().push((pad, wanted));
        }
        fn pad_sound(&self, wanted: bool) {
            self.2.lock().unwrap().push(wanted);
        }
    }

    fn effects_bench() -> (Bench, Arc<Effects>) {
        let platform = Arc::new(Effects::default());
        let host = Arc::new(Host::default());
        let clock = Arc::new(ManualClock::new());
        let options = Options { display_id: 1, host_size: (1920, 1080), clipboard: None, gamepads_from_app: true };
        let pipeline = InputPipeline::new_with_sink(options, Arc::new(PointerLayer::new(clock.clone(), true)), platform.clone(), clock.clone(), host.clone());
        (Bench { host, clock, pipeline }, platform)
    }

    /// L'ordinateur s'annonce, et répond de la manette 0.
    fn station(b: &Bench, model: PadModel, features: u32) {
        b.pipeline.extra_received(GamepadExtra::Host { model, features });
        b.elapse(1);
        b.pipeline.extra_received(GamepadExtra::Model { id: 0, model, features });
        b.elapse(1);
    }

    fn complete_pad(b: &Bench) {
        b.pipeline.gamepad_plug(0, DUALSENSE.0, DUALSENSE.1);
        b.pipeline.gamepad_features(0, ALL_FEATURES);
    }

    /// Tout ce qu'une DualSense a de plus que ses touches.
    fn everything(b: &Bench, us: u64) {
        b.pipeline.gamepad_sensor(0, false, [0.0, 9.80665, 0.0], us);
        b.pipeline.gamepad_sensor(0, true, [1.0, 0.0, 0.0], us);
        b.pipeline.gamepad_finger(0, 0, Some((0.5, 0.5)));
        b.pipeline.gamepad_touch_click(0, true);
        b.pipeline.gamepad_battery(0, 40, false);
    }

    #[test]
    fn son_de_la_manette() {
        const SOUND: u32 = ALL_FEATURES | feature::HD_HAPTICS | feature::SPEAKER;
        let hd = crate::playstation::dualsense::hd_haptics();
        let count = std::cell::Cell::new(0);
        let speaker = || GamepadExtra::Speaker { id: 0, seq: count.replace(count.get() + 1), start: Default::default(), data: vec![0; 240] };
        let (b, e) = effects_bench();
        complete_pad(&b);
        // Une Station sans carte son : rien à ouvrir, rien de joué.
        station(&b, PadModel::DualSense, ALL_FEATURES);
        b.pipeline.extra_received(speaker());
        assert!(e.0.lock().unwrap().is_empty() && e.2.lock().unwrap().is_empty());

        station(&b, PadModel::DualSense, SOUND);
        assert_eq!(*e.2.lock().unwrap(), [true], "l'app ouvre la carte son de la manette");
        b.pipeline.extra_received(speaker());
        assert!(e.0.lock().unwrap().is_empty(), "la manette n'a pas de quoi le jouer");
        // L'app l'a ouverte : la manette se présente de nouveau.
        b.host.clear();
        b.pipeline.gamepad_features(0, SOUND);
        assert_eq!(b.host.received(), [format!("Caps {{ id: 0, features: {SOUND} }}")]);
        station(&b, PadModel::DualSense, SOUND);
        b.pipeline.extra_received(speaker());
        b.pipeline.extra_received(speaker());
        assert_eq!(std::mem::take(&mut *e.0.lock().unwrap()), [(0, pad_extras::speaker_effect(true))], "allumé une fois");
        // Le troisième arrive après le quatrième : trop tard pour lui.
        for (seq, level) in [(0, 0x40), (1, 0x40), (3, 0x40), (2, 0x10)] {
            b.pipeline.extra_received(GamepadExtra::Haptics { id: 0, seq, pcm: [0, level, 0, level].repeat(30) });
        }
        let mut out = vec![0.0; 4 * 480];
        hd.fill(&mut out, 480, 4, 2);
        hd.fill(&mut out, 480, 4, 2);
        assert_eq!(out[4 * 479 + 2..], [0.5, 0.5]);

        // La session passe derrière : haut-parleur rendu, plus rien ne joue.
        b.pipeline.set_active(false);
        assert_eq!(std::mem::take(&mut *e.0.lock().unwrap()), [(0, pad_extras::speaker_effect(false))]);
        b.pipeline.extra_received(speaker());
        assert!(e.0.lock().unwrap().is_empty());
        b.pipeline.set_active(true);
        b.pipeline.stop();
        assert_eq!(*e.2.lock().unwrap(), [true, false], "et la carte son se ferme");
        // Une annonce en retard ne la rouvre pas.
        b.pipeline.extra_received(GamepadExtra::Host { model: PadModel::DualSense, features: SOUND });
        b.pipeline.poll();
        assert_eq!(e.2.lock().unwrap().len(), 2);
    }

    /// Un invité sans les manettes n'ouvre pas la carte son de la sienne ; elle
    /// s'ouvre et se ferme avec ce droit.
    #[test]
    fn la_carte_son_suit_le_droit_aux_manettes() {
        let (b, e) = effects_bench();
        let rights = |gamepads| b.pipeline.set_rights(InputRights { gamepads, keyboard_mouse: true, clipboard: true });
        rights(false);
        complete_pad(&b);
        b.pipeline.extra_received(GamepadExtra::Host { model: PadModel::DualSense, features: ALL_FEATURES | feature::HD_HAPTICS });
        b.pipeline.poll();
        assert!(e.2.lock().unwrap().is_empty());
        rights(true);
        assert_eq!(*e.2.lock().unwrap(), [true]);
        rights(false);
        b.pipeline.stop();
        assert_eq!(*e.2.lock().unwrap(), [true, false]);
    }

    #[test]
    fn station_d_avant_la_dualsense_les_touches_seules() {
        let b = Bench::new();
        complete_pad(&b);
        everything(&b, 1000);
        b.elapse(20);
        b.pipeline.gamepad_button(0, PadButton::A, true);
        assert_eq!(b.host.received(), ["Plug { id: 0, vendor_id: Some(1356), product_id: Some(3302) }", "manette 0 A appuyée"]);
    }

    #[test]
    fn la_dualsense_entiere() {
        let (b, platform) = effects_bench();
        complete_pad(&b);
        b.host.clear();
        station(&b, PadModel::DualSense, ALL_FEATURES);
        assert_eq!(b.host.received(), ["Caps { id: 0, features: 127 }"]);
        assert_eq!(*platform.1.lock().unwrap(), [(0, true)], "les capteurs servent");
        b.host.clear();
        everything(&b, 1000);
        // Une touche part devant le mouvement, qui attend sa tranche.
        b.pipeline.gamepad_button(0, PadButton::A, true);
        b.elapse(4);
        let got = b.host.received();
        assert_eq!(got.len(), 5, "{got:?}");
        assert!(got[0].starts_with("Touch { id: 0, fingers: [Some((32768, 32768)), None], contacts: [1, 0], click: false"));
        assert!(got[1].contains("click: true"));
        assert_eq!(got[2], "Battery { id: 0, percent: 40, charging: false }");
        assert_eq!(got[3], "manette 0 A appuyée");
        assert!(got[4].starts_with("Motion { id: 0, timestamp_us: 1000, gyro: [917, 0, 0]"));
        // Derrière une autre session : doigt levé, rotation arrêtée, plus rien.
        b.host.clear();
        b.pipeline.set_active(false);
        let got = b.host.received();
        assert!(got.iter().any(|r| r.contains("fingers: [None, None], contacts: [1, 0], click: false")));
        assert!(got.iter().any(|r| r.contains("gyro: [0, 0, 0]")));
        b.host.clear();
        everything(&b, 9000);
        b.elapse(20);
        assert!(b.host.received().iter().all(|r| r.starts_with("Battery")), "{:?}", b.host.received());
        // Devant de nouveau : la manette se présente, l'ordinateur redira ses effets.
        b.host.clear();
        b.pipeline.set_active(true);
        assert_eq!(b.host.received(), ["Caps { id: 0, features: 127 }"]);
    }

    /// Un paquet refusé (file pleine) : le mouvement est perdu et le suivant
    /// rattrape ; la touche, elle, est réessayée, sans qu'il la retarde.
    #[test]
    fn un_mouvement_refuse_ne_retient_pas_une_touche() {
        let b = Bench::new();
        complete_pad(&b);
        station(&b, PadModel::DualSense, ALL_FEATURES);
        b.host.clear();
        b.pipeline.gamepad_sensor(0, true, [1.0, 0.0, 0.0], 0);
        b.host.refuse(1);
        b.elapse(4);
        assert!(b.host.received().is_empty());
        assert_eq!(b.pipeline.dropped_packets(), 0, "ni compté ni noté");
        b.pipeline.gamepad_button(0, PadButton::A, true);
        assert_eq!(b.host.received(), ["manette 0 A appuyée"], "tout de suite");
    }

    #[test]
    fn gachettes_et_lumiere_jouees_puis_rendues() {
        let (b, platform) = effects_bench();
        complete_pad(&b);
        station(&b, PadModel::DualSense, ALL_FEATURES);
        let mut report = [0u8; EFFECT_SIZE];
        (report[0], report[1], report[4], report[10], report[44]) = (0xff, 0xff, 200, 0x21, 9);
        b.pipeline.extra_received(GamepadExtra::Effect { id: 0, report });
        b.pipeline.extra_received(GamepadExtra::Effect { id: 5, report });
        {
            let played = platform.0.lock().unwrap();
            assert_eq!(played.len(), 1, "pas de manette 5");
            let r = played[0].1;
            assert_eq!((r[0], r[1], r[4], r[10], r[44]), (0x0c, 0x15, 0, 0x21, 9), "ni volume ni mise en veille");
        }
        b.pipeline.stop();
        let played = platform.0.lock().unwrap().clone();
        assert_eq!(played.len(), 2, "gâchettes rendues à la fin");
        assert_eq!((played[1].1[10], played[1].1[21]), (5, 5));
        b.pipeline.stop();
        assert_eq!(platform.0.lock().unwrap().len(), 2, "une fois");
    }

    /// Gâchettes dures, puis « Xbox » en pleine partie : la manette est rendue
    /// avant d'être débranchée, et ce qui était en route n'y revient pas.
    #[test]
    fn gachettes_rendues_en_changeant_de_vue() {
        let (b, platform) = effects_bench();
        b.pipeline.set_pad_view(PadView::Auto, Some(true));
        complete_pad(&b);
        station(&b, PadModel::DualSense, ALL_FEATURES);
        let mut report = [0u8; EFFECT_SIZE];
        (report[0], report[10]) = (0x0c, 0x21);
        let effect = || b.pipeline.extra_received(GamepadExtra::Effect { id: 0, report });
        let played = || std::mem::take(&mut *platform.0.lock().unwrap());
        effect();
        assert_eq!(played().len(), 1);
        b.pipeline.set_pad_view(PadView::Xbox, None);
        assert_eq!(played(), [(0, pad_extras::reset_effect(0))], "rendue");
        effect();
        assert!(played().is_empty(), "l'ordinateur n'a pas encore répondu de la nouvelle");
        // De nouveau tenue ; la liaison repart ; puis la session finit.
        station(&b, PadModel::DualSense, ALL_FEATURES);
        effect();
        played();
        b.pipeline.gamepad_plug(0, DUALSENSE.0, DUALSENSE.1);
        assert_eq!(played(), [(0, pad_extras::reset_effect(0))], "rendue avant l'autre liaison");
        station(&b, PadModel::DualSense, ALL_FEATURES);
        effect();
        played();
        b.pipeline.stop();
        assert_eq!(played(), [(0, pad_extras::reset_effect(0))], "rendue à la fin");
        effect();
        assert!(played().is_empty(), "plus rien après la fin");
    }

    /// Les Stations envoient la réponse et les effets l'un derrière l'autre :
    /// le fil des entrées n'a pas eu le temps de lire la première, et les
    /// effets ne seront pas redits.
    #[test]
    fn un_effet_juste_derriere_la_reponse_est_joue() {
        let (b, platform) = effects_bench();
        complete_pad(&b);
        station(&b, PadModel::DualSense, ALL_FEATURES);
        let report = [1; EFFECT_SIZE];
        let answer = || {
            b.pipeline.extra_received(GamepadExtra::Model { id: 0, model: PadModel::DualSense, features: ALL_FEATURES });
            b.pipeline.extra_received(GamepadExtra::Effect { id: 0, report });
        };
        let played = || std::mem::take(&mut *platform.0.lock().unwrap()).len();
        // La session revient devant.
        b.pipeline.set_active(false);
        b.pipeline.set_active(true);
        b.pipeline.extra_received(GamepadExtra::Effect { id: 0, report });
        assert_eq!(played(), 0, "avant la réponse : pas pour elle");
        answer();
        assert_eq!(played(), 1);
        // La manette change de forme en pleine partie.
        b.pipeline.set_pad_view(PadView::Xbox, None);
        assert_eq!(played(), 1, "rendue");
        b.pipeline.set_pad_view(PadView::DualSense, None);
        answer();
        assert_eq!(played(), 1);
    }

    /// Une app qui lit ses manettes elle-même (Android, iPhone, Apple TV, LG) :
    /// la zone est appliquée ici, une fois.
    #[test]
    fn stick_qui_bouge_tout_seul() {
        use super::super::pad_zone::{PadIdentity, PadZones, Part};
        let b = Bench::new();
        let key = PadIdentity::new(DUALSENSE.0, DUALSENSE.1, None);
        let set = |zones: PadZones| b.pipeline.zones.set(&key, zones).into_iter().for_each(|id| b.pipeline.zones_changed(id));
        let axis = |a: PadAxis, v: i16| format!("axe 0 {} {v}", a.to_u32());
        let sorted = |mut v: Vec<String>| {
            v.sort();
            v
        };
        b.pipeline.zones.identify(0, &key);
        b.pipeline.gamepad_plug(0, DUALSENSE.0, DUALSENSE.1);
        b.pipeline.gamepad_axis(0, PadAxis::LeftX, 4_500);
        b.pipeline.gamepad_axis(0, PadAxis::LeftY, -2_400);
        b.elapse(4);
        b.host.clear();
        // La zone posée, le stick immobile : le jeu reçoit le centre tout de suite.
        set(PadZones::default().with(Part::Left, 18));
        b.elapse(4);
        assert_eq!(sorted(b.host.received()), [axis(PadAxis::LeftX, 0), axis(PadAxis::LeftY, 0)]);
        b.host.clear();
        // Il tremble : rien ne part.
        for v in [4_300, 4_700, 4_100] {
            b.pipeline.gamepad_axis(0, PadAxis::LeftX, v);
            b.elapse(4);
        }
        assert!(b.host.received().is_empty(), "{:?}", b.host.received());
        // Un axe change : les deux partent, dans la même tranche, une fois corrigés.
        b.pipeline.gamepad_axis(0, PadAxis::LeftX, 20_000);
        b.elapse(4);
        let (x, y) = super::super::pad_zone::stick((20_000, -2_400), 18);
        assert!(x < 20_000 && y < 0);
        assert_eq!(sorted(b.host.received()), sorted(vec![axis(PadAxis::LeftX, x), axis(PadAxis::LeftY, y)]));
        b.host.clear();
        // Les boutons et l'autre stick : comme sans zone.
        b.pipeline.gamepad_button(0, PadButton::A, true);
        assert_eq!(b.host.received(), ["manette 0 A appuyée"], "tout de suite");
        b.pipeline.gamepad_axis(0, PadAxis::RightX, 4_500);
        b.elapse(4);
        assert_eq!(b.host.received()[1..], [axis(PadAxis::RightX, 4_500)]);
        b.host.clear();
        // « Remettre comme avant » : la vraie position repart.
        set(PadZones::default());
        b.elapse(4);
        assert_eq!(sorted(b.host.received()), [axis(PadAxis::LeftY, -2_400), axis(PadAxis::LeftX, 20_000)].into_iter().collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>());
        // Vue comme une Xbox ou une DualSense, rebranchée : la même zone.
        set(PadZones::default().with(Part::Left, 18));
        b.pipeline.set_pad_view(PadView::Xbox, None);
        b.pipeline.gamepad_unplug(0);
        b.pipeline.gamepad_plug(0, DUALSENSE.0, DUALSENSE.1);
        b.elapse(8);
        b.host.clear();
        b.pipeline.gamepad_axis(0, PadAxis::LeftX, 4_500);
        b.elapse(4);
        assert!(b.host.received().iter().all(|r| r.ends_with(" 0")), "{:?}", b.host.received());
    }

    /// Une Station d'avant ne dit rien : « Auto » y montre une Xbox, sans attendre.
    #[test]
    fn auto_sans_annonce_reste_une_xbox() {
        let b = Bench::new();
        b.pipeline.set_pad_view(PadView::Auto, None);
        complete_pad(&b);
        assert_eq!(b.host.received(), ["Plug { id: 0, vendor_id: Some(1118), product_id: Some(654) }"]);
        b.host.clear();
        b.pipeline.set_pad_view(PadView::AsIs, None);
        assert!(b.host.received().contains(&"Plug { id: 0, vendor_id: Some(1356), product_id: Some(3302) }".to_string()), "« Fidèle » ne change pas");
    }

    /// Un menu s'ouvre pendant qu'on tient une touche (Android, Linux, LG) : son
    /// relâchement ira au menu, le jeu la reçoit donc tout de suite.
    #[test]
    fn une_touche_tenue_est_relachee_quand_le_menu_prend_la_manette() {
        let b = Bench::new();
        b.pipeline.gamepad_plug(0, Some(0x045e), Some(0x0b13));
        b.pipeline.gamepad_plug(1, Some(0x045e), Some(0x0b13));
        b.pipeline.gamepad_button(0, PadButton::A, true);
        b.pipeline.gamepad_button(0, PadButton::DpadUp, true);
        b.pipeline.gamepad_button(1, PadButton::B, true);
        b.host.clear();
        b.pipeline.gamepad_axes_rest(0);
        let got = b.host.received();
        assert_eq!(got.iter().filter(|r| r.ends_with("relâchée")).count(), 2, "les deux touches de cette manette : {got:?}");
        assert!(got.contains(&"manette 0 A relâchée".to_string()), "{got:?}");
        b.host.clear();
        b.pipeline.gamepad_axes_rest(0);
        assert!(!b.host.received().iter().any(|r| r.ends_with("relâchée")), "une seule fois");
        // Le menu refermé, la même touche marche.
        b.pipeline.gamepad_button(0, PadButton::A, true);
        assert_eq!(b.host.received().last().unwrap(), "manette 0 A appuyée");
    }

    /// Elle montre A, B, X, Y : une Xbox, quels que soient le choix et l'ordinateur.
    #[test]
    fn manette_a_l_ecran_toujours_une_xbox() {
        const XBOX_360: &str = "Plug { id: 0, vendor_id: Some(1118), product_id: Some(654) }";
        const DS: &str = "Plug { id: 0, vendor_id: Some(1356), product_id: Some(3302) }";
        let views = [PadView::Auto, PadView::DualSense, PadView::Xbox, PadView::AsIs];
        for first in views {
            let b = Bench::new();
            b.pipeline.set_pad_view(first, None);
            b.pipeline.gamepad_plug_on_screen(0);
            assert_eq!(b.host.received(), [XBOX_360], "{first:?}");
            b.host.clear();
            b.pipeline.extra_received(GamepadExtra::Host { model: PadModel::DualSense, features: ALL_FEATURES });
            for then in views {
                b.pipeline.set_pad_view(then, None);
            }
            b.elapse(1);
            assert!(!b.host.received().iter().any(|r| r.contains("lug {")), "elle ne se reconnecte pas : {:?}", b.host.received());
        }
        // À côté d'elle, une vraie manette aux mêmes numéros suit le choix.
        let b = Bench::new();
        b.pipeline.set_pad_view(PadView::DualSense, None);
        b.pipeline.gamepad_plug_on_screen(1);
        b.pipeline.gamepad_plug(0, Some(0x045e), Some(0x028e));
        assert_eq!(b.host.received()[1..], [DS]);
        // Une vraie manette prend ensuite la place de celle de l'écran.
        for unplugged in [true, false] {
            let b = Bench::new();
            b.pipeline.set_pad_view(PadView::DualSense, None);
            b.pipeline.gamepad_plug_on_screen(0);
            if unplugged {
                b.pipeline.gamepad_unplug(0);
            }
            b.pipeline.gamepad_plug(0, Some(0x045e), Some(0x028e));
            assert_eq!(b.host.received().last().map(String::as_str), Some(DS));
        }
    }

    #[test]
    fn un_invite_sans_manette_ne_recoit_ni_n_envoie_rien() {
        let (b, platform) = effects_bench();
        complete_pad(&b);
        station(&b, PadModel::DualSense, ALL_FEATURES);
        b.pipeline.set_rights(InputRights { gamepads: false, ..InputRights::ALL });
        b.host.clear();
        everything(&b, 5000);
        b.elapse(20);
        b.pipeline.extra_received(GamepadExtra::Effect { id: 0, report: [1; EFFECT_SIZE] });
        assert!(b.host.received().is_empty(), "{:?}", b.host.received());
        assert!(platform.0.lock().unwrap().is_empty());
    }

    #[test]
    fn manette_vue_par_les_jeux_en_pleine_session() {
        let b = Bench::new();
        b.pipeline.set_pad_view(PadView::Auto, Some(false));
        complete_pad(&b);
        assert_eq!(b.host.received(), ["Plug { id: 0, vendor_id: Some(1118), product_id: Some(654) }"], "Auto, l'ordinateur n'en crée pas : Xbox");
        b.host.clear();
        // L'annonce de l'ordinateur l'emporte : la manette se reconnecte.
        station(&b, PadModel::DualSense, ALL_FEATURES);
        let got = b.host.received();
        assert!(got.contains(&"Unplug { id: 0 }".to_string()), "{got:?}");
        assert_eq!(got[got.len() - 2..], ["Plug { id: 0, vendor_id: Some(1356), product_id: Some(3302) }", "Caps { id: 0, features: 127 }"]);
        b.host.clear();
        b.pipeline.set_pad_view(PadView::DualSense, None);
        assert!(b.host.received().is_empty(), "rien ne change pour elle");
        b.pipeline.set_pad_view(PadView::Xbox, None);
        assert!(b.host.received().contains(&"Plug { id: 0, vendor_id: Some(1118), product_id: Some(654) }".to_string()));
        assert_eq!(b.pipeline.host_dualsense(), Some(true));
    }

    /// Face à un Mac, « Ctrl agit comme ⌘ » : Ctrl et ⊞ échangés à l'appui, et
    /// chaque touche relâchée telle qu'elle est partie, même si le réglage
    /// change pendant qu'elle est tenue.
    /// Sessions inactives : toutes les entrées de la personne comptent, droit
    /// de jouer ou pas ; une session derrière une autre, non.
    #[test]
    fn toute_entree_dit_que_la_personne_est_la() {
        use super::super::Presence;
        let b = Bench::new();
        let presence = Presence::new(b.clock.clone());
        b.pipeline.attach_presence(presence.clone());
        b.pipeline.on_pen_available();
        presence.image_shown();
        let pen = |contact| super::super::PenInput { in_range: true, contact, ..Default::default() };
        let acts: [(&str, &dyn Fn(&InputPipeline)); 9] = [
            ("touche", &|p| p.key(0x1E, true)),
            ("clic", &|p| p.mouse_button(MouseButtonType::Left, true)),
            ("souris du jeu", &|p| p.mouse_move(12, 0)),
            ("pointeur", &|p| {
                p.mouse(10, 10);
                p.mouse(40, 10);
            }),
            ("molette", &|p| p.wheel(0.0, 1.0)),
            ("texte", &|p| p.type_text("é")),
            ("stylet", &|p| {
                p.pen_on(None, 5, 5, &pen(true));
            }),
            ("bouton de manette", &|p| p.gamepad_button(0, PadButton::A, true)),
            ("stick", &|p| p.gamepad_axis(0, PadAxis::LeftX, 30_000)),
        ];
        for rights in [InputRights::default(), InputRights { gamepads: false, keyboard_mouse: false, clipboard: false }] {
            b.pipeline.set_rights(rights);
            for (name, act) in acts {
                b.clock.advance(Duration::from_secs(600));
                b.pipeline.key(0x1E, false);
                b.pipeline.gamepad_button(0, PadButton::A, false);
                b.pipeline.gamepad_axis(0, PadAxis::LeftX, 0);
                b.pipeline.pen_on(None, 5, 5, &pen(false));
                b.clock.advance(Duration::from_secs(600));
                assert!(presence.idle() >= Duration::from_secs(600), "{name}");
                act(&b.pipeline);
                assert_eq!(presence.idle(), Duration::ZERO, "{name}");
            }
        }
        b.pipeline.set_rights(InputRights::default());
        b.pipeline.set_active(false);
        b.clock.advance(Duration::from_secs(600));
        for (_, act) in acts {
            act(&b.pipeline);
        }
        assert_eq!(presence.idle(), Duration::from_secs(600), "session en arrière-plan");
    }

    #[test]
    fn controle_comme_commande() {
        use crate::input::keymap::{SC_LEFT_CONTROL as CTRL, SC_LEFT_WIN as WIN};
        let b = Bench::new();
        let p = &b.pipeline;
        let send = |sc: u16, pressed: bool| {
            let out = p.outgoing_scancode(sc, pressed);
            p.key(out, pressed);
            out
        };
        assert_eq!(p.outgoing_scancode(CTRL, true), CTRL, "éteint par défaut dans la chaîne : Ctrl reste Ctrl");
        p.set_control_as_command(true);
        assert_eq!(send(CTRL, true), WIN, "Ctrl part en ⌘ (⊞)");
        assert_eq!(send(0x2E, true), 0x2E, "C inchangée");
        p.set_control_as_command(false);
        assert_eq!(send(CTRL, false), WIN, "relâché tel qu'il est parti, réglage changé entre-temps");
        p.set_control_as_command(true);
        assert_eq!(send(WIN, true), CTRL, "⊞ part en ⌃");
        assert_eq!(send(CTRL, true), WIN, "les deux tenus");
        assert_eq!(send(CTRL, false), WIN, "Ctrl relâché en ⌘");
        assert_eq!(send(WIN, false), CTRL, "⊞ relâché en ⌃");
        assert!(!p.held().lock().unwrap().is_held(CTRL) && !p.held().lock().unwrap().is_held(WIN), "plus rien de tenu");
    }

    /// KyberNow Share : la chaîne d'un invité ne laisse partir que ses droits.
    #[test]
    fn droits_d_un_invite() {
        use crate::share::ShareRole;
        use std::sync::atomic::AtomicUsize;
        struct Announces(AtomicUsize);
        impl InputPlatform for Announces {
            fn connected(&self) {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
        }
        let host = Arc::new(Host::default());
        let clock = Arc::new(ManualClock::new());
        let platform = Arc::new(Announces(AtomicUsize::new(0)));
        let p = InputPipeline::new_with_sink(
            Options { display_id: 1, host_size: (1920, 1080), clipboard: None, gamepads_from_app: true },
            Arc::new(PointerLayer::new(clock.clone(), true)),
            platform.clone(),
            clock.clone(),
            host.clone(),
        );
        let slice = || {
            clock.advance(AXIS_SLICE);
            p.poll();
        };
        assert_eq!(p.rights(), InputRights::ALL, "un hôte : tout");
        p.network_connected();
        p.gamepad_plug(0, None, None);
        host.clear();

        // Joueur : ses manettes, ni clavier ni souris.
        p.set_rights(ShareRole::Player.rights());
        p.key(0x1E, true);
        p.mouse(10, 0);
        p.mouse_move(3, 3);
        p.mouse_button(MouseButtonType::Left, true);
        p.wheel(0.0, 1.0);
        p.type_text("a");
        p.set_relative(true);
        assert!(host.received().is_empty(), "{:?}", host.received());
        assert!(!p.is_relative(), "souris relative retenue");
        p.gamepad_button(0, PadButton::A, true);
        assert_eq!(host.received(), ["manette 0 A appuyée"]);
        host.clear();

        // Clavier et souris donnés.
        p.set_rights(ShareRole::PlayerKbm.rights());
        assert!(p.is_relative(), "la souris relative demandée reprend");
        p.key(0x1E, true);
        p.mouse_button(MouseButtonType::Left, true);
        assert_eq!(host.received(), ["touche 0x1e appuyée", "clic Left appuyé"]);
        host.clear();

        // Repris : touches et clics relâchés, puis plus rien ne part.
        p.set_rights(ShareRole::Player.rights());
        let mut got = host.received();
        got.sort();
        assert_eq!(got, ["clic Left relâché", "touche 0x1e relâchée"]);
        assert!(!p.is_relative());
        host.clear();
        p.key(0x1F, true);
        assert!(host.received().is_empty());

        // Redevenu spectateur : manettes au repos (touche relâchée, six axes au centre).
        p.gamepad_axis(0, PadAxis::LeftX, 12_000);
        slice();
        host.clear();
        p.set_rights(ShareRole::Spectator.rights());
        let got = host.received();
        assert_eq!(got[0], "manette 0 A relâchée", "{got:?}");
        assert_eq!(got.len(), 7, "{got:?}");
        assert!(got[1..].iter().all(|a| a.starts_with("axe 0 ") && a.ends_with(" 0")), "{got:?}");
        host.clear();
        p.gamepad_button(0, PadButton::B, true);
        p.gamepad_axis(0, PadAxis::LeftY, 9_000);
        slice();
        let announced = platform.0.load(Ordering::SeqCst);
        p.gamepad_plug(1, Some(0x054C), Some(0x0CE6));
        assert!(host.received().is_empty(), "aucun appui, axe ni branchement : {:?}", host.received());

        // Manettes rendues : réannoncées à l'ordinateur, puis transmises.
        p.set_rights(ShareRole::Player.rights());
        assert_eq!(platform.0.load(Ordering::SeqCst), announced + 1, "réannoncées");
        p.gamepad_button(0, PadButton::B, true);
        assert_eq!(host.received(), ["manette 0 B appuyée"]);
        // Jamais le presse-papiers pour un invité ; un hôte reprend tout.
        assert!(!p.rights().clipboard);
        p.set_rights(InputRights::ALL);
        assert_eq!(p.rights(), InputRights::ALL);
    }

    /// Les deux droits d'un invité sont indépendants : l'un donné ou repris
    /// ne touche pas à ce que l'autre tient.
    #[test]
    fn deux_droits_independants() {
        use crate::share::ShareRole;
        use std::sync::atomic::AtomicUsize;
        struct Announces(AtomicUsize);
        impl InputPlatform for Announces {
            fn connected(&self) {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
        }
        let host = Arc::new(Host::default());
        let clock = Arc::new(ManualClock::new());
        let platform = Arc::new(Announces(AtomicUsize::new(0)));
        let p = InputPipeline::new_with_sink(
            Options { display_id: 1, host_size: (1920, 1080), clipboard: None, gamepads_from_app: true },
            Arc::new(PointerLayer::new(clock.clone(), true)),
            platform.clone(),
            clock.clone(),
            host.clone(),
        );
        // Le clavier et la souris seuls : une chaîne, sans manettes.
        p.set_rights(ShareRole::Kbm.rights());
        p.network_connected();
        p.gamepad_plug(0, None, None);
        p.gamepad_button(0, PadButton::A, true);
        assert!(host.received().is_empty(), "ni branchement ni touche de manette : {:?}", host.received());
        p.key(0x1E, true);
        p.mouse_button(MouseButtonType::Left, true);
        assert_eq!(host.received(), ["touche 0x1e appuyée", "clic Left appuyé"]);
        host.clear();
        // Les manettes données en plus : réannoncées, et rien de relâché au clavier.
        let announced = platform.0.load(Ordering::SeqCst);
        p.set_rights(ShareRole::Kbm.with_pads(true).rights());
        assert_eq!(platform.0.load(Ordering::SeqCst), announced + 1);
        assert!(host.received().is_empty(), "{:?}", host.received());
        p.gamepad_button(0, PadButton::B, true);
        assert_eq!(host.received(), ["manette 0 B appuyée"]);
        host.clear();
        // Les manettes reprises : seules elles vont au repos ; touche et clic restent tenus.
        p.set_rights(ShareRole::PlayerKbm.with_pads(false).rights());
        let got = host.received();
        assert_eq!(got[0], "manette 0 B relâchée", "{got:?}");
        assert!(got[1..].iter().all(|a| a.starts_with("axe 0 ")), "{got:?}");
        assert_eq!(p.held().lock().unwrap().scancodes().len(), 1, "la touche reste tenue");
        host.clear();
        p.key(0x1F, true);
        assert_eq!(host.received(), ["touche 0x1f appuyée"], "le clavier continue");
        host.clear();
        // Le clavier et la souris repris, manettes rendues : touches et clics relâchés seulement.
        p.set_rights(ShareRole::Player.rights());
        let mut got = host.received();
        got.sort();
        assert_eq!(got, ["clic Left relâché", "touche 0x1e relâchée", "touche 0x1f relâchée"]);
    }

    #[test]
    fn filtrage_des_axes() {
        assert!(InputPipeline::axis_moved(None, 0) && InputPipeline::axis_moved(None, 5), "première valeur : passe toujours");
        assert!(!InputPipeline::axis_moved(Some(1000), 1020) && InputPipeline::axis_moved(Some(1000), 1200), "même tranche de 1/512 écartée, tranche changée gardée");
        assert!(InputPipeline::axis_moved(Some(3), 0) && !InputPipeline::axis_moved(Some(0), 0), "retour exact au repos : passe toujours, sauf s'il y était déjà");
        assert!(InputPipeline::axis_moved(Some(-200), 200) && !InputPipeline::axis_moved(Some(32000), 32100), "signe changé gardé, bruit en butée écarté");
    }

    #[test]
    fn axes_regroupes_par_4_ms() {
        let b = Bench::new();
        b.pipeline.gamepad_axis(1, PadAxis::LeftX, 1000);
        b.pipeline.gamepad_axis(1, PadAxis::LeftY, -1000);
        b.pipeline.gamepad_axis(1, PadAxis::LeftX, 1010);
        assert!(b.host.received().is_empty(), "rien ne part avant la tranche");
        assert_eq!(b.pipeline.next_deadline(), Some(AXIS_SLICE));
        b.elapse(4);
        let mut got = b.host.received();
        got.sort();
        let axis = |a: PadAxis, v: i16| format!("axe 1 {} {v}", a.to_u32());
        assert_eq!(got, [axis(PadAxis::LeftX, 1000), axis(PadAxis::LeftY, -1000)], "les deux axes partent ensemble, la valeur dans la même tranche est écartée");
        b.host.clear();
        b.pipeline.gamepad_axis(1, PadAxis::LeftX, 0);
        b.elapse(4);
        assert_eq!(b.host.received(), [axis(PadAxis::LeftX, 0)], "retour au repos envoyé");
        // Refusé : la valeur attend la tranche suivante.
        b.host.clear();
        b.host.refuse(1);
        b.pipeline.gamepad_axis(1, PadAxis::RightX, 5000);
        b.elapse(4);
        assert!(b.host.received().is_empty(), "refusé");
        b.elapse(4);
        assert_eq!(b.host.received(), [axis(PadAxis::RightX, 5000)], "représenté à la tranche suivante");
    }

    /// COEUR-11 : un stick tenu pendant que la barre est ouverte repart à sa
    /// fermeture, à la valeur que connaît le lecteur de manettes.
    #[test]
    fn stick_tenu_pendant_la_barre() {
        let b = Bench::new();
        b.pipeline.install_gamepad_gate();
        let id: PadId = 91_234;
        crate::gamepads::global().plug(id, None, None);
        b.pipeline.combo.note(id);
        crate::gamepads::global().axis(id, PadAxis::LeftX, 20_000);
        b.pipeline.gamepad_axis(id, PadAxis::LeftX, 20_000);
        b.elapse(4);
        b.pipeline.set_gamepad_captured(true);
        // Pendant la prise, le stick reste à fond (la barrière de kynput jette
        // ces paquets ; ici, rien ne bouge plus).
        b.host.clear();
        b.pipeline.set_gamepad_captured(false);
        b.elapse(4);
        let axis = format!("axe {id} {} 20000", PadAxis::LeftX.to_u32());
        assert_eq!(b.host.received(), [axis], "valeur tenue renvoyée à la fermeture");
        crate::gamepads::global().unplug(id);
    }

    #[test]
    fn remise_au_repos_et_touches() {
        let b = Bench::new();
        b.pipeline.gamepad_axis(2, PadAxis::LeftTrigger, 3000);
        b.pipeline.gamepad_axes_rest(2);
        assert_eq!(b.host.received().len(), 6, "six axes au repos, tout de suite");
        assert!(b.host.received().iter().all(|r| r.ends_with(" 0")));
        b.elapse(4);
        assert_eq!(b.host.received().len(), 6, "ce qui attendait est oublié");
        b.host.clear();
        b.pipeline.gamepad_button(2, PadButton::A, true);
        assert_eq!(b.host.received(), ["manette 2 A appuyée"], "les touches partent tout de suite");
        assert_eq!(b.pipeline.combo().pressed(2).len(), 1, "et passent par la combinaison");
        b.pipeline.gamepad_plug(3, Some(0x054C), Some(0x0CE6));
        assert!(b.pipeline.combo().pads().contains(&3));
        b.pipeline.gamepad_unplug(3);
        assert!(!b.pipeline.combo().pads().contains(&3));
    }

    #[test]
    fn tout_relacher_et_texte() {
        let b = Bench::new();
        b.pipeline.key(0x1E, true);
        b.pipeline.mouse_button(MouseButtonType::Left, true);
        b.pipeline.key(0x1E, false);
        b.pipeline.key(0x1D, true);
        b.host.clear();
        b.pipeline.release_all();
        let mut got = b.host.received();
        got.sort();
        assert_eq!(got, ["clic Left relâché", "touche 0x1d relâchée"]);
        assert!(b.pipeline.held().lock().unwrap().scancodes().is_empty());
        b.host.clear();
        b.pipeline.type_text("é!");
        assert_eq!(b.host.received(), ["texte é", "texte !"]);
        b.pipeline.flush_keys();
        assert_eq!(b.host.received().last().unwrap(), "relâchement général");
        b.pipeline.stop();
        b.pipeline.key(0x1E, true);
        assert_eq!(b.host.received().len(), 3, "arrêté : plus rien ne part");
    }

    /// File pleine, puis souris relative et clic sans bouger : le pointeur ne
    /// saute pas à la position restée en route.
    #[test]
    fn position_refusee_oubliee_en_souris_relative() {
        let b = Bench::new();
        b.host.refuse(1);
        b.pipeline.mouse(500, 0);
        b.pipeline.set_relative(true);
        b.pipeline.mouse_button(MouseButtonType::Left, true);
        assert_eq!(b.host.received(), ["clic Left appuyé"]);
        // Au bureau, elle part avec le clic.
        b.pipeline.mouse_button(MouseButtonType::Left, false);
        b.pipeline.set_relative(false);
        b.host.clear();
        b.host.refuse(1);
        b.pipeline.mouse(600, 0);
        b.pipeline.mouse_button(MouseButtonType::Left, true);
        assert_eq!(b.host.received(), ["position 600", "clic Left appuyé"]);
    }

    /// Chaque app face à chaque Station, d'avant (0.13.5) ou d'après l'annonce
    /// du sens : où défile l'ordinateur quand on défile vers la droite.
    #[test]
    fn molette_horizontale_par_couple() {
        // Ce que fait la Station d'un `dx` positif (kynput : `inject_wheel` de chaque système).
        let injected = |station: &str, dx: i32| if station == "windows" { -dx } else { dx };
        for reversed_app in [true, false] {
            for station in ["windows", "mac", "linux"] {
                for announces in [true, false] {
                    let b = Bench::new();
                    if reversed_app {
                        b.pipeline.assume_reversed_wheel();
                    }
                    if announces {
                        // Par la barrière du routeur, comme l'annonce qui arrive de la Station.
                        let direction = if station == "windows" { ControlEvent::HorizontalWheelReversed } else { ControlEvent::HorizontalWheelStraight };
                        GateHook { pipeline: Arc::downgrade(&b.pipeline) }.on_control_event(&direction);
                    }
                    b.pipeline.wheel(1.0, 2.0);
                    let sent = b.host.received();
                    let right = injected(station, if sent == ["molette 1 2"] { 1 } else { -1 });
                    assert!(sent == ["molette 1 2"] || sent == ["molette -1 2"], "{sent:?}");
                    // Station d'avant : le sens que cette app y a toujours eu.
                    let before = injected(station, if reversed_app { -1 } else { 1 });
                    assert_eq!(right, if announces { 1 } else { before }, "app {reversed_app} {station} {announces}");
                }
            }
        }
    }

    #[test]
    fn stylet() {
        use crate::input::PenInput;
        let b = Bench::new();
        let down = PenInput { in_range: true, contact: true, pressure: 1.0, ..Default::default() };
        let hover = PenInput { in_range: true, ..Default::default() };
        // Ordinateur qui ne l'a pas annoncé : l'app le traite en souris.
        assert!(!b.pipeline.pen_available());
        assert!(!b.pipeline.pen_on(None, 10, 0, &down));
        assert!(b.host.received().is_empty());
        // Annoncé : il part en stylet, sur l'écran de la fenêtre.
        b.pipeline.on_pen_available();
        assert!(b.pipeline.pen_on(None, 10, 0, &hover));
        assert!(b.pipeline.pen_on(None, 11, 0, &down));
        assert!(b.pipeline.pen_on(None, 12, 0, &down));
        assert!(b.pipeline.pen_on(None, 13, 0, &hover));
        assert!(b.pipeline.pen_on(None, 14, 0, &PenInput::default()));
        assert_eq!(
            b.host.received(),
            ["stylet 10 sur 1 survol", "stylet 11 sur 1 posé 65535", "stylet 12 sur 1 posé 65535", "stylet 13 sur 1 survol", "stylet 14 sur 1 parti"]
        );
        b.host.clear();
        b.pipeline.set_screens(vec![ScreenTarget { screen: 0, display_id: 7, host_size: (3456, 2234), pointer: None }]);
        assert!(b.pipeline.pen_on(Some(0), 20, 0, &hover));
        assert_eq!(b.host.received(), ["stylet 20 sur 7 survol"]);
        b.pipeline.set_screens(Vec::new());
        // Souris des jeux : en souris, comme avant.
        b.host.clear();
        b.pipeline.set_relative(true);
        assert!(!b.pipeline.pen_on(None, 30, 0, &down));
        b.pipeline.set_relative(false);
        // Droit repris pendant qu'il touche : levé, puis plus rien.
        assert!(b.pipeline.pen_on(None, 40, 0, &down));
        b.pipeline.set_rights(InputRights { keyboard_mouse: false, ..InputRights::ALL });
        b.host.clear();
        assert!(b.pipeline.pen_on(None, 41, 0, &down));
        assert!(b.pipeline.pen_on(None, 42, 0, &down));
        assert_eq!(b.host.received(), ["stylet 41 sur 1 parti"]);
        // La souris reprend pendant que le stylet survole : il part d'abord.
        b.pipeline.set_rights(InputRights::ALL);
        assert!(b.pipeline.pen_on(None, 50, 0, &hover));
        b.host.clear();
        b.pipeline.mouse(60, 0);
        b.pipeline.mouse(61, 0);
        assert_eq!(b.host.received(), ["stylet 60 sur 1 parti", "position 60", "position 61"]);
    }

    /// « Stylet : Souris » (docs/link-ui.md, « Stylet ») : le stylet part en
    /// souris même quand l'ordinateur le reçoit ; choisi pendant qu'il
    /// survole, il est levé d'abord ; la ligne de la barre sait qu'il a servi.
    #[test]
    fn stylet_en_souris() {
        use crate::input::{PenInput, PenMode};
        let b = Bench::new();
        let hover = PenInput { in_range: true, ..Default::default() };
        assert!(!b.pipeline.pen_seen());
        b.pipeline.on_pen_available();
        assert!(b.pipeline.pen_on(None, 10, 0, &hover));
        assert!(b.pipeline.pen_seen());
        b.host.clear();
        b.pipeline.set_pen_mode(PenMode::Mouse);
        assert_eq!(b.pipeline.pen_mode(), PenMode::Mouse);
        assert_eq!(b.host.received(), ["stylet 10 sur 1 parti"]);
        assert!(b.pipeline.pen_offered() && !b.pipeline.pen_available());
        assert!(!b.pipeline.pen_on(None, 11, 0, &hover), "en souris : l'app l'envoie comme une souris");
        b.pipeline.set_pen_mode(PenMode::Mouse);
        assert_eq!(b.host.received().len(), 1, "le même choix ne renvoie rien");
        b.pipeline.set_pen_mode(PenMode::Pressure);
        assert!(b.pipeline.pen_on(None, 12, 0, &hover));
    }

    #[test]
    fn positions_par_ecran() {
        let b = Bench::new();
        // Sans multi-écrans : l'écran de la session, quel que soit l'index.
        b.pipeline.mouse_on(2, 10, 0);
        b.pipeline.mouse(11, 0);
        assert_eq!(b.host.received(), ["position 10", "position 11"]);
        b.host.clear();
        let second = Arc::new(PointerLayer::new(b.clock.clone(), true));
        b.pipeline.set_screens(vec![
            ScreenTarget { screen: 1, display_id: 1, host_size: (1920, 1080), pointer: None },
            ScreenTarget { screen: 0, display_id: 7, host_size: (3456, 2234), pointer: Some(second.clone()) },
        ]);
        b.pipeline.mouse_on(0, 20, 0);
        b.pipeline.mouse_on(1, 30, 0);
        b.pipeline.mouse_on(5, 40, 0);
        assert_eq!(b.host.received(), ["position 20 sur 7", "position 30", "position 40"], "écran inconnu : le principal");
        assert_eq!(b.pipeline.screen_display_id(0), Some(7));
        // La couche du second écran envoie sa position tenue sur son écran, à sa taille.
        b.host.clear();
        assert_eq!(second.host_size(), (3456.0, 2234.0));
        second.move_by(5.0, 5.0);
        assert_eq!(b.host.received(), ["position 1733 sur 7"]);
        // Pointeur de l'ordinateur : à la couche de l'écran annoncé.
        assert!(Arc::ptr_eq(&b.pipeline.pointer_for(7).unwrap(), &second));
        assert!(Arc::ptr_eq(&b.pipeline.pointer_for(1).unwrap(), b.pipeline.pointer()));
        assert!(b.pipeline.pointer_for(3).is_none(), "écran que la session n'affiche pas");
        b.pipeline.set_screens(Vec::new());
        assert!(Arc::ptr_eq(&b.pipeline.pointer_for(3).unwrap(), b.pipeline.pointer()), "un écran : tout à la couche principale");
        // Session à un écran (une seule cible) : un pointeur annoncé sur un autre écran de
        // l'ordinateur (sans écran virtuel) va à la couche principale, comme avant.
        b.pipeline.set_screens(vec![ScreenTarget { screen: 0, display_id: 1, host_size: (1920, 1080), pointer: None }]);
        assert!(Arc::ptr_eq(&b.pipeline.pointer_for(5).unwrap(), b.pipeline.pointer()));
    }

    /// Une session à un écran, et un écran en plus à côté : le pointeur qui y
    /// passe disparaît d'ici, sans que ses positions de là-bas s'y mélangent.
    #[test]
    fn le_pointeur_passe_sur_l_ecran_en_plus() {
        let b = Bench::new();
        let extra = Arc::new(AtomicU32::new(0));
        b.pipeline.attach_extra_display(extra.clone());
        assert!(!b.pipeline.is_extra(9), "aucun écran en plus");
        extra.store(9, Ordering::Relaxed);
        assert!(b.pipeline.is_extra(9) && !b.pipeline.is_extra(b.pipeline.display_id));
        let layer = b.pipeline.pointer().clone();
        layer.remote_cursor_changed(RemoteCursor { visible: true, image: None, position: (1919, 500) });
        layer.left_screen();
        assert!(layer.state().remote_hidden);
        assert_eq!(layer.state().remote_position, Some((1919.0, 500.0)));
        layer.remote_cursor_changed(RemoteCursor { visible: true, image: None, position: (1900, 510) });
        assert!(!layer.state().remote_hidden, "il est revenu");
    }

    #[test]
    fn axes_en_attente_jetes_derriere() {
        let b = Bench::new();
        b.pipeline.set_active(false);
        b.host.clear();
        // Un axe arrivé juste avant le passage, encore en attente de sa tranche.
        {
            let mut axes = b.pipeline.axes.lock().unwrap();
            axes.pending.entry(4).or_default().insert(PadAxis::LeftX, 9000);
            axes.pending.entry(4).or_default().insert(PadAxis::LeftY, 0);
            axes.flush_at = Some(b.clock.now() + AXIS_SLICE);
        }
        b.elapse(4);
        assert_eq!(b.host.received(), [format!("axe 4 {} 0", PadAxis::LeftY.to_u32())], "seul le retour au repos part");
        b.pipeline.gamepad_axis(4, PadAxis::LeftX, 12_000);
        b.elapse(4);
        assert_eq!(b.host.received().len(), 1, "et rien de neuf en arrière-plan");
    }

    /// Ctrl + clic : Ctrl part avant le clic quand l'ordinateur ne l'a pas,
    /// et une seule fois.
    #[test]
    fn modificateurs_avant_le_clic() {
        let b = Bench::new();
        let p = &b.pipeline;
        p.press_held_modifiers(&[0x1D, 0x2A]);
        p.mouse_button(MouseButtonType::Left, true);
        let sent = b.host.received();
        assert_eq!(&sent[..2], ["touche 0x1d appuyée", "touche 0x2a appuyée"]);
        assert_eq!(sent.len(), 3, "puis le clic");
        b.host.clear();
        p.press_held_modifiers(&[0x1D, 0x2A]);
        p.press_held_modifiers(&[0xE01D, 0x36]);
        assert!(b.host.received().is_empty(), "déjà tenus, d'un côté ou de l'autre");
        // Face à un Mac : Ctrl y part comme la touche de l'appareil, en ⌘.
        let b = Bench::new();
        b.pipeline.set_control_as_command(true);
        b.pipeline.press_held_modifiers(&[0x1D]);
        assert_eq!(b.host.received(), ["touche 0xe05b appuyée"]);
    }

    /// Un modificateur appuyé pendant que le clavier n'est pas à nous ne
    /// compte pas : il repart quand il l'est (avant, il passait pour tenu, et
    /// Ctrl + clic arrivait en clic seul).
    #[test]
    fn modificateur_avant_l_activation() {
        const LEFT_CTRL: u16 = 0x3B; // code kVK
        let b = Bench::new();
        let p = &b.pipeline;
        p.set_active(false);
        assert!(!p.modifier(LEFT_CTRL, true), "session derrière une autre : pas compté");
        assert!(p.resync_modifiers(&[LEFT_CTRL]).is_empty());
        p.press_held_modifiers(&[0x1D]);
        assert!(b.host.received().is_empty());
        p.set_active(true);
        assert_eq!(p.resync_modifiers(&[LEFT_CTRL]), [LEFT_CTRL], "repart au retour");
        assert!(!p.modifier(LEFT_CTRL, true), "déjà tenu");
        assert!(p.modifier(LEFT_CTRL, false), "le relâchement compte toujours");
    }

    /// Un fil appuie et relâche sans arrêt pendant que la session passe
    /// derrière : une fois `set_active(false)` revenu, plus aucun appui ne
    /// part (ce qui avait vu la chaîne active est parti avant la mise au repos).
    #[test]
    fn aucun_appui_apres_le_passage_derriere() {
        for _ in 0..20 {
            let b = Bench::new();
            b.pipeline.gamepad_plug(0, None, None);
            let p = b.pipeline.clone();
            let stop = Arc::new(AtomicBool::new(false));
            let s = stop.clone();
            let presser = std::thread::spawn(move || {
                let mut i = 0u32;
                while !s.load(Ordering::Relaxed) {
                    p.gamepad_button(0, PadButton::A, true);
                    p.key(0x1E, true);
                    p.gamepad_axis(0, PadAxis::LeftX, 1000 + (i % 30) as i16 * 512);
                    p.gamepad_button(0, PadButton::A, false);
                    p.key(0x1E, false);
                    i += 1;
                }
            });
            std::thread::sleep(Duration::from_millis(2));
            b.pipeline.set_active(false);
            let after = b.host.received().len();
            std::thread::sleep(Duration::from_millis(2));
            stop.store(true, Ordering::Relaxed);
            presser.join().unwrap();
            b.elapse(8);
            let late: Vec<String> = b.host.received()[after..].to_vec();
            let pressed_or_moved = |r: &String| r.ends_with("appuyée") || (r.starts_with("axe ") && !r.ends_with(" 0"));
            assert!(!late.iter().any(pressed_or_moved), "après le passage : {late:?}");
        }
    }

    #[test]
    fn pointeur_dedoublonne() {
        let cursor = |pixels: Vec<u32>, x: i32| Cursor {
            display_id: 1,
            visible: true,
            x,
            y: 0,
            xhot: 1,
            yhot: 1,
            width: 2,
            height: 1,
            data: CursorData::Raw(pixels),
        };
        let mut last = None;
        let r = decode_cursor(cursor(vec![0xFF00_0000, 0], 1), &mut last);
        assert!(r.image.is_some() && r.position == (1, 0));
        let r = decode_cursor(cursor(vec![0xFF00_0000, 0], 2), &mut last);
        assert!(r.image.is_none(), "même forme : seule la position change");
        let r = decode_cursor(cursor(vec![0, 0], 3), &mut last);
        assert!(r.image.is_none(), "forme entièrement transparente : gardée");
        let r = decode_cursor(cursor(vec![0, 0xFF00_0000], 4), &mut last);
        assert_eq!(r.image.map(|s| (s.hot_x, s.width)), Some((1, 2)));
        // COEUR-17 : une seule couche pour deux écrans du PC (session à un
        // écran) : flèche, texte (annoncé sur l'autre écran), flèche de
        // nouveau : la flèche repart, la couche n'a plus qu'elle de connue.
        let mut layer = None;
        let arrow = || cursor(vec![0xFF00_0000, 0], 1);
        let text = || cursor(vec![0xFF00_0000, 0xFF00_0000], 1);
        assert!(decode_cursor(arrow(), &mut layer).image.is_some());
        assert!(decode_cursor(text(), &mut layer).image.is_some());
        assert!(decode_cursor(arrow(), &mut layer).image.is_some(), "retour à la flèche : forme renvoyée");
    }

    /// COEUR-08 : une taille qui déborderait est refusée, pas reprise à
    /// moitié ; le point actif reste dans la forme.
    #[test]
    fn pointeur_trop_grand_refuse() {
        let cursor = |width: u32, height: u32, n: usize| Cursor {
            display_id: 1,
            visible: true,
            x: 0,
            y: 0,
            xhot: 900,
            yhot: 900,
            width,
            height,
            data: CursorData::Raw(vec![0xFF00_0000; n]),
        };
        let mut last = None;
        assert!(decode_cursor(cursor(65537, 65537, 131_073), &mut last).image.is_none());
        assert!(decode_cursor(cursor(2048, 1, 2048), &mut last).image.is_none());
        let s = decode_cursor(cursor(32, 32, 1024), &mut last).image.unwrap();
        assert_eq!((s.hot_x, s.hot_y, s.argb.len()), (31, 31, 1024));
    }
}
