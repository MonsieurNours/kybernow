//! File d'envoi vers kynput, et file de secours des paquets qui ne se
//! rattrapent pas. Partagée par toutes les entrées produites par l'app ;
//! les manettes lues par SDL (Mac, Windows) n'y passent pas, kynput les
//! envoie lui-même.
//!
//! La file d'envoi de kynput tient 64 paquets et jette sans retour (le
//! protocole est en deltas : un relâchement jeté = touche collée jusqu'à la
//! fin de la session). `kynput_consumer_consume` rend -1 quand elle est
//! pleine, ou tant que le réseau n'est pas relié : on compte les refus, et
//! les paquets qui ne se rattrapent pas sont réessayés depuis une petite
//! file de secours, toutes les 3 ms, dans l'ordre, jusqu'à succès ou 200 ms.
//! Une position refusée est gardée (la dernière) : si un clic suit avant une
//! nouvelle position, elle part juste avant lui, sinon il tomberait à
//! l'ancienne place du pointeur.
//!
//! Les réessais sont faits par [`PacketQueue::poll`], à appeler quand
//! [`PacketQueue::next_deadline`] est passée (le fil des entrées de
//! [`super::pipeline::InputPipeline`] s'en charge).

use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::clock::Clock;
use super::packet::{OwnedPacket, PacketSink};

/// Un paquet qui ne se rattrape pas est réessayé pendant ce temps au plus.
pub const RETRY_WINDOW: Duration = Duration::from_millis(200);
/// Pas des réessais.
pub const RETRY_STEP: Duration = Duration::from_millis(3);
/// Texte tapé ou collé : ses caractères attendent leur tour tant que la file
/// avance ; perdus seulement si rien n'est accepté pendant ce temps (COEUR-18).
pub const TEXT_STALL: Duration = Duration::from_secs(2);
/// Caractères de texte en attente au plus dans la file de secours.
pub const TEXT_BACKLOG_MAX: usize = 8192;

/// Premier envoi d'une sorte (`"touche"`, `"clic"`…) et s'il est parti.
pub type FirstHook = Box<dyn Fn(&'static str, bool) + Send + Sync>;
/// Un refus (`final` : perdu après les réessais), avec le total des pertes.
pub type DroppedHook = Box<dyn Fn(&'static str, bool, usize) + Send + Sync>;

/// Journal d'un premier envoi par sorte, et des refus.
pub struct Hooks {
    pub on_first: Option<FirstHook>,
    pub on_dropped: Option<DroppedHook>,
}

struct Pending {
    kind: &'static str,
    packet: OwnedPacket,
    deadline: Duration,
    /// Texte : attend tant que la file avance (voir [`TEXT_STALL`]).
    patient: bool,
}

struct Inner {
    backlog: VecDeque<Pending>,
    /// Prochain réessai prévu (`None` : rien n'attend).
    retry_at: Option<Duration>,
    dropped: usize,
    logged: HashSet<&'static str>,
    stopped: bool,
    /// Dernier paquet accepté par kynput depuis la file de secours.
    progress_at: Duration,
    /// Pertes définitives d'affilée : une seule ligne de journal par rafale
    /// (plus une ligne par caractère d'un long texte perdu).
    final_burst: usize,
    /// Caractères de texte dans la file de secours.
    text_pending: usize,
    /// La dernière position refusée, tant qu'aucune plus récente n'est partie.
    position: Option<OwnedPacket>,
}

pub struct PacketQueue {
    sink: Arc<dyn PacketSink>,
    clock: Arc<dyn Clock>,
    inner: Mutex<Inner>,
    hooks: Mutex<Hooks>,
}

impl PacketQueue {
    pub fn new(sink: Arc<dyn PacketSink>, clock: Arc<dyn Clock>) -> Self {
        Self {
            sink,
            clock,
            inner: Mutex::new(Inner {
                backlog: VecDeque::new(),
                retry_at: None,
                dropped: 0,
                logged: HashSet::new(),
                stopped: false,
                progress_at: Duration::ZERO,
                final_burst: 0,
                text_pending: 0,
                position: None,
            }),
            hooks: Mutex::new(Hooks {
                on_first: None,
                on_dropped: None,
            }),
        }
    }

    pub fn set_hooks(&self, hooks: Hooks) {
        *self.hooks.lock().unwrap() = hooks;
    }

    /// Plus rien ne part ; la file de secours est vidée. Rend le total des
    /// paquets perdus pendant la session.
    pub fn stop(&self) -> usize {
        let mut inner = self.inner.lock().unwrap();
        inner.stopped = true;
        inner.backlog.clear();
        inner.text_pending = 0;
        inner.position = None;
        inner.retry_at = None;
        inner.dropped
    }

    /// Des paquets attendent encore un réessai.
    pub fn has_backlog(&self) -> bool {
        !self.inner.lock().unwrap().backlog.is_empty()
    }

    /// Paquets refusés par kynput, jamais arrivés.
    pub fn dropped(&self) -> usize {
        self.inner.lock().unwrap().dropped
    }

    /// Quand appeler [`Self::poll`] au plus tard (`None` : rien n'attend).
    pub fn next_deadline(&self) -> Option<Duration> {
        self.inner.lock().unwrap().retry_at
    }

    /// Paquet qui se rattrape tout seul au suivant (position, déplacement,
    /// molette, axe en mouvement) : envoyé une fois, perdu s'il est refusé.
    /// Derrière une file de secours non vide, il n'est pas envoyé non plus :
    /// il doublerait ce qui attend (le retour au repos d'un axe, puis sa
    /// nouvelle valeur). `false` : perdu. Appelable de tout fil.
    pub fn send(&self, packet: OwnedPacket, kind: &'static str) -> bool {
        self.send_locked(&mut self.inner.lock().unwrap(), packet, kind)
    }

    /// Mouvement d'une manette (jusqu'à 250 par seconde) : comme
    /// [`Self::send`], sans compter ni noter un refus. Réseau coupé, le
    /// journal n'aurait plus que cela.
    pub fn send_quietly(&self, packet: OwnedPacket) -> bool {
        let inner = self.inner.lock().unwrap();
        !inner.stopped && inner.backlog.is_empty() && self.sink.consume(packet)
    }

    fn send_locked(&self, inner: &mut Inner, packet: OwnedPacket, kind: &'static str) -> bool {
        if inner.stopped || !inner.backlog.is_empty() {
            drop(packet);
            if !inner.stopped {
                self.count_dropped(inner, kind, false);
            }
            return false;
        }
        let sent = self.sink.consume(packet);
        self.log_first(inner, kind, sent);
        if !sent {
            self.count_dropped(inner, kind, false);
        }
        sent
    }

    /// Position absolue du pointeur : comme [`Self::send`], mais gardée si elle
    /// est refusée, pour le clic qui suivrait ([`Self::send_click`]).
    pub fn send_position(&self, packet: OwnedPacket) -> bool {
        let mut inner = self.inner.lock().unwrap();
        let held = packet.clone_ref();
        let sent = self.send_locked(&mut inner, packet, "position");
        inner.position = (!sent && !inner.stopped).then_some(held);
        sent
    }

    /// La position gardée ne vaut plus : la souris est relative, ou le stylet
    /// a pris le pointeur.
    pub fn forget_position(&self) {
        self.inner.lock().unwrap().position = None;
    }

    /// Clic ou relâchement : comme [`Self::send_reliably`], précédé de la
    /// dernière position si elle avait été refusée. Rien n'attend de plus :
    /// elle prend la place juste devant lui.
    pub fn send_click(&self, packet: OwnedPacket) {
        let mut inner = self.inner.lock().unwrap();
        if let Some(position) = inner.position.take() {
            self.enqueue(&mut inner, position, "position", false);
        }
        self.enqueue(&mut inner, packet, "clic", false);
    }

    /// Paquet qui ne se rattrape pas (touche, clic, bouton, branchement,
    /// retour au repos d'un axe, FlushKeys) : réessayé toutes les 3 ms, dans
    /// l'ordre, jusqu'à succès ou 200 ms. Tant que la file de secours n'est
    /// pas vide, tout y passe : un relâchement ne doit pas doubler son appui.
    pub fn send_reliably(&self, packet: OwnedPacket, kind: &'static str) {
        self.enqueue(&mut self.inner.lock().unwrap(), packet, kind, false);
    }

    /// Un caractère de texte tapé ou collé : comme [`Self::send_reliably`],
    /// mais il attend son tour tant que la file avance, au lieu d'être perdu
    /// au bout de 200 ms (un long collage dépasse de loin les 64 places de
    /// kynput). Au-delà de [`TEXT_BACKLOG_MAX`] caractères en attente, perdu.
    pub fn send_text(&self, packet: OwnedPacket, kind: &'static str) {
        self.enqueue(&mut self.inner.lock().unwrap(), packet, kind, true);
    }

    fn enqueue(&self, inner: &mut Inner, packet: OwnedPacket, kind: &'static str, patient: bool) {
        if inner.stopped {
            return;
        }
        if patient && inner.text_pending >= TEXT_BACKLOG_MAX {
            self.count_dropped(inner, kind, true);
            return;
        }
        if inner.backlog.is_empty() {
            let sent = self.sink.consume(packet.clone_ref());
            self.log_first(inner, kind, sent);
            if sent {
                inner.final_burst = 0;
                return;
            }
        }
        let now = self.clock.now();
        if inner.backlog.is_empty() {
            inner.progress_at = now;
        }
        if patient {
            inner.text_pending += 1;
        }
        inner.backlog.push_back(Pending {
            kind,
            packet,
            deadline: now + RETRY_WINDOW,
            patient,
        });
        self.schedule_retry(inner);
    }

    /// Réessaie ce qui attend, dans l'ordre, jusqu'au premier refus.
    pub fn poll(&self) {
        let mut inner = self.inner.lock().unwrap();
        let Some(at) = inner.retry_at else { return };
        let now = self.clock.now();
        if now < at {
            return;
        }
        inner.retry_at = None;
        if inner.stopped {
            inner.backlog.clear();
            return;
        }
        while let Some(next) = inner.backlog.front() {
            let patient = next.patient;
            if self.sink.consume(next.packet.clone_ref()) {
                inner.backlog.pop_front();
                inner.progress_at = now;
                inner.final_burst = 0;
                if patient {
                    inner.text_pending -= 1;
                }
                continue;
            }
            let expired = if patient { now > next.deadline && now > inner.progress_at + TEXT_STALL } else { now > next.deadline };
            if expired {
                let kind = next.kind;
                inner.backlog.pop_front();
                if patient {
                    inner.text_pending -= 1;
                }
                self.count_dropped(&mut inner, kind, true);
                continue;
            }
            self.schedule_retry(&mut inner);
            return;
        }
    }

    // Sous le verrou.
    fn schedule_retry(&self, inner: &mut Inner) {
        if inner.retry_at.is_none() {
            inner.retry_at = Some(self.clock.now() + RETRY_STEP);
        }
    }

    // Sous le verrou.
    fn log_first(&self, inner: &mut Inner, kind: &'static str, sent: bool) {
        if inner.logged.insert(kind)
            && let Some(hook) = &self.hooks.lock().unwrap().on_first
        {
            hook(kind, sent);
        }
    }

    // Sous le verrou.
    fn count_dropped(&self, inner: &mut Inner, kind: &'static str, final_: bool) {
        inner.dropped += 1;
        if final_ {
            inner.final_burst += 1;
        }
        let first_final = final_ && inner.final_burst == 1;
        if (first_final || inner.dropped == 1 || inner.dropped.is_multiple_of(100))
            && let Some(hook) = &self.hooks.lock().unwrap().on_dropped
        {
            hook(kind, final_, inner.dropped);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Mutex;

    use kynput_rs::{InputTarget, KeyboardKey, MousePosition};

    use super::*;
    use crate::input::clock::ManualClock;

    /// Un ordinateur qui refuse à volonté et note ce qu'il reçoit.
    #[derive(Default)]
    pub(crate) struct Host {
        /// Refus restants avant d'accepter.
        pub refuse: Mutex<usize>,
        pub refuse_all: Mutex<bool>,
        pub received: Mutex<Vec<String>>,
        pub consumed: Mutex<usize>,
    }

    impl Host {
        pub fn received(&self) -> Vec<String> {
            self.received.lock().unwrap().clone()
        }

        pub fn clear(&self) {
            self.received.lock().unwrap().clear();
        }

        pub fn refuse(&self, n: usize) {
            *self.refuse.lock().unwrap() = n;
        }

        pub fn refuse_all(&self, on: bool) {
            *self.refuse_all.lock().unwrap() = on;
        }
    }

    impl PacketSink for Host {
        fn consume(&self, packet: OwnedPacket) -> bool {
            *self.consumed.lock().unwrap() += 1;
            let mut refuse = self.refuse.lock().unwrap();
            if *self.refuse_all.lock().unwrap() || *refuse > 0 {
                *refuse = refuse.saturating_sub(1);
                return false;
            }
            self.received.lock().unwrap().push(describe(&packet));
            true
        }
    }

    /// Ce que dit un paquet, en clair.
    pub(crate) fn describe(packet: &OwnedPacket) -> String {
        use kynput_rs::{GamepadEvent, InputType, MouseButton, Unicode};
        use kynput_sys as sys;
        let p = packet.borrow();
        let state = |pressed: bool, f: &str, m: &str| if pressed { format!("appuyé{f}") } else { format!("relâché{m}") };
        match p.get_type() {
            InputType::Keyboard => {
                let key = KeyboardKey::from_packet(&p).unwrap();
                format!("touche {:#x} {}", key.scancode, state(key.pressed, "e", "e"))
            }
            InputType::MousePosition => {
                let m = MousePosition::from_packet(p).unwrap();
                if m.display_id == 1 { format!("position {}", m.x) } else { format!("position {} sur {}", m.x, m.display_id) }
            }
            InputType::MouseButton => {
                let b = MouseButton::from_packet(&p).unwrap();
                format!("clic {:?} {}", b.button, state(b.pressed, "", ""))
            }
            InputType::MouseWheel => {
                let w = kynput_rs::MouseWheel::from_packet(p).unwrap();
                format!("molette {} {}", w.dx, w.dy)
            }
            InputType::Unicode => format!("texte {}", Unicode::from_packet(&p).unwrap().character),
            InputType::Pen => {
                let pen = kynput_rs::Pen::from_packet(&p).unwrap();
                let state = if pen.has(kynput_rs::Pen::CONTACT) {
                    format!("posé {}", pen.pressure)
                } else if pen.has(kynput_rs::Pen::IN_RANGE) {
                    "survol".into()
                } else {
                    "parti".into()
                };
                format!("stylet {} sur {} {state}", pen.x, pen.display_id)
            }
            InputType::ControlEvent => "relâchement général".into(),
            // L'API C de kynput ne relit que le numéro d'un branchement : les
            // identifiants se lisent dans le paquet lui-même.
            InputType::GamepadControl => {
                let whole = format!("{p:?}");
                let inside = whole.split_once("GamepadControl(").and_then(|(_, r)| r.rsplit_once(") }")).map(|(r, _)| r.to_string());
                inside.unwrap_or(whole)
            }
            InputType::GamepadEvent => {
                if let Some(GamepadEvent::Button { id, type_, pressed }) = GamepadEvent::from_packet(&p) {
                    return format!("manette {id} {type_:?} {}", state(pressed, "e", "e"));
                }
                let mut a = sys::kynput_GamepadEventAxis { id: 0, type_: 0, value: 0 };
                assert!(unsafe { sys::kynput_gamepad_axis_from_packet(p.to_ptr(), &mut a) });
                format!("axe {} {} {}", a.id, a.type_, a.value)
            }
            InputType::GamepadExtra => format!("{:?}", kynput_rs::GamepadExtra::from_packet(&p).unwrap()),
            other => format!("{other:?}"),
        }
    }

    pub(crate) fn key(scancode: u16, pressed: bool) -> OwnedPacket {
        OwnedPacket::from_packet(KeyboardKey { pressed, scancode }.to_packet(InputTarget::Host)).unwrap()
    }

    pub(crate) fn position(x: i16) -> OwnedPacket {
        OwnedPacket::from_packet(
            MousePosition {
                display_id: 1,
                x,
                y: 0,
            }
            .to_packet(InputTarget::Host),
        )
        .unwrap()
    }

    struct Bench {
        host: Arc<Host>,
        clock: Arc<ManualClock>,
        queue: PacketQueue,
        firsts: Arc<Mutex<Vec<&'static str>>>,
        finals: Arc<Mutex<Vec<&'static str>>>,
    }

    impl Bench {
        fn new() -> Self {
            let host = Arc::new(Host::default());
            let clock = Arc::new(ManualClock::new());
            let queue = PacketQueue::new(host.clone(), clock.clone());
            let firsts = Arc::new(Mutex::new(Vec::new()));
            let finals = Arc::new(Mutex::new(Vec::new()));
            let (f, d) = (firsts.clone(), finals.clone());
            queue.set_hooks(Hooks {
                on_first: Some(Box::new(move |kind, _| f.lock().unwrap().push(kind))),
                on_dropped: Some(Box::new(move |kind, final_, _| {
                    if final_ {
                        d.lock().unwrap().push(kind)
                    }
                })),
            });
            Self {
                host,
                clock,
                queue,
                firsts,
                finals,
            }
        }

        /// Fait passer le temps par pas de 1 ms en appelant `poll` à chaque pas.
        fn elapse(&self, ms: u64) {
            for _ in 0..ms {
                self.clock.advance(Duration::from_millis(1));
                self.queue.poll();
            }
        }
    }

    #[test]
    fn paquet_accepte_part_tout_de_suite() {
        let b = Bench::new();
        b.queue.send_reliably(key(0x1E, true), "touche");
        assert_eq!(b.host.received(), ["touche 0x1e appuyée"]);
        assert!(!b.queue.has_backlog());
        assert_eq!(b.queue.dropped(), 0);
        assert!(b.queue.send(position(10), "position"));
        assert_eq!(b.host.received().last().unwrap(), "position 10");
        assert_eq!(*b.firsts.lock().unwrap(), ["touche", "position"], "premier envoi de chaque sorte journalisé une fois");
        b.queue.send_reliably(key(0x1E, false), "touche");
        assert_eq!(b.firsts.lock().unwrap().len(), 2);
    }

    fn click(pressed: bool) -> OwnedPacket {
        use kynput_rs::{MouseButton, MouseButtonType};
        OwnedPacket::from_packet(MouseButton { button: MouseButtonType::Left, pressed }.to_packet(InputTarget::Host)).unwrap()
    }

    /// File de kynput pleine : la position est refusée, le clic réessayé. Il
    /// ne part pas à l'ancienne place.
    #[test]
    fn la_derniere_position_refusee_part_avec_le_clic() {
        let b = Bench::new();
        b.host.refuse_all(true);
        assert!(!b.queue.send_position(position(10)));
        assert!(!b.queue.send_position(position(20)));
        b.queue.send_click(click(true));
        // Derrière ce qui attend, la suite du glisser ne part pas non plus.
        assert!(!b.queue.send_position(position(30)));
        b.queue.send_click(click(false));
        b.host.refuse_all(false);
        b.elapse(3);
        assert_eq!(b.host.received(), ["position 20", "clic Left appuyé", "position 30", "clic Left relâché"]);
        // Rien à rattraper : le clic part seul, tout de suite.
        b.host.clear();
        assert!(b.queue.send_position(position(40)));
        b.queue.send_click(click(true));
        assert_eq!(b.host.received(), ["position 40", "clic Left appuyé"]);
    }

    #[test]
    fn une_position_perimee_ne_part_pas() {
        let b = Bench::new();
        // Une plus récente est partie.
        b.host.refuse(1);
        b.queue.send_position(position(10));
        b.queue.send_position(position(20));
        b.queue.send_click(click(true));
        assert_eq!(b.host.received(), ["position 20", "clic Left appuyé"]);
        // La souris est devenue relative, ou le stylet a pris le pointeur.
        b.host.clear();
        b.host.refuse(1);
        b.queue.send_position(position(30));
        b.queue.forget_position();
        b.queue.send_click(click(false));
        assert_eq!(b.host.received(), ["clic Left relâché"]);
    }

    #[test]
    fn refuse_deux_fois_puis_parti_dans_l_ordre() {
        let b = Bench::new();
        b.host.refuse(2);
        b.queue.send_reliably(key(0x1E, false), "touche");
        assert!(b.host.received().is_empty() && b.queue.has_backlog(), "refusé : en file de secours");
        b.queue.send_reliably(key(0x2C, true), "clic");
        assert_eq!(*b.host.consumed.lock().unwrap(), 1, "derrière la file de secours, le suivant n'est pas tenté : il attend son tour");
        assert!(!b.queue.send(position(20), "position"), "une position derrière la file de secours est perdue");
        assert_eq!(b.queue.dropped(), 1);
        assert_eq!(b.queue.next_deadline(), Some(Duration::from_millis(3)));
        b.elapse(2);
        assert!(b.host.received().is_empty(), "pas de réessai avant 3 ms");
        b.elapse(1);
        assert!(b.host.received().is_empty(), "premier réessai à 3 ms : second refus");
        assert_eq!(*b.host.consumed.lock().unwrap(), 2);
        assert_eq!(b.queue.next_deadline(), Some(Duration::from_millis(6)), "réessai suivant 3 ms plus tard");
        b.elapse(3);
        assert_eq!(b.host.received(), ["touche 0x1e relâchée", "touche 0x2c appuyée"], "les deux paquets sont partis dans l'ordre");
        assert!(!b.queue.has_backlog());
        assert_eq!(*b.host.consumed.lock().unwrap(), 4, "le paquet refusé est représenté à chaque essai");
        assert!(b.queue.send(position(30), "position") && b.host.received().last().unwrap() == "position 30", "file vide : les positions repartent");
    }

    #[test]
    fn refuse_sans_fin_abandonne_apres_200_ms() {
        let b = Bench::new();
        b.host.refuse_all(true);
        b.queue.send_reliably(key(0x10, true), "touche");
        b.elapse(120);
        assert!(b.queue.has_backlog() && b.finals.lock().unwrap().is_empty(), "toujours réessayé à 120 ms");
        b.elapse(90);
        assert!(!b.queue.has_backlog(), "perdu après 200 ms de réessais");
        assert_eq!(*b.finals.lock().unwrap(), ["touche"], "journalisé comme perdu");
        assert_eq!(b.queue.dropped(), 1);
        assert_eq!(b.queue.next_deadline(), None);
        b.host.refuse_all(false);
    }

    fn text(c: char) -> OwnedPacket {
        kynput_rs::Unicode { character: c }.to_packet(InputTarget::Host).and_then(OwnedPacket::from_packet).unwrap()
    }

    /// COEUR-18 : un long texte attend son tour tant que la file avance,
    /// et une rafale de pertes ne fait qu'une ligne de journal.
    #[test]
    fn long_texte_attend_son_tour() {
        let b = Bench::new();
        b.host.refuse_all(true);
        for _ in 0..300 {
            b.queue.send_text(text('a'), "texte");
        }
        b.elapse(1000);
        assert!(b.queue.has_backlog() && b.finals.lock().unwrap().is_empty(), "rien de perdu après 1 s sans avancer");
        b.host.refuse_all(false);
        b.elapse(5);
        assert_eq!(b.host.received().len(), 300);
        assert_eq!(b.queue.dropped(), 0);
        // Plus rien n'avance pendant plus de 2 s : perdu, une seule ligne.
        b.host.clear();
        b.host.refuse_all(true);
        for _ in 0..50 {
            b.queue.send_text(text('b'), "texte");
        }
        b.elapse(2100);
        assert!(!b.queue.has_backlog());
        assert_eq!(b.queue.dropped(), 50);
        assert_eq!(b.finals.lock().unwrap().len(), 1, "une ligne pour la rafale");
        b.host.refuse_all(false);
    }

    #[test]
    fn arret_plus_rien_ne_part() {
        let b = Bench::new();
        b.host.refuse_all(true);
        b.queue.send_reliably(key(0x11, true), "touche");
        b.host.refuse_all(false);
        b.host.clear();
        assert_eq!(b.queue.stop(), 0, "l'arrêt rend le total des paquets perdus");
        b.queue.send_reliably(key(0x12, true), "touche");
        assert!(!b.queue.send(position(40), "position"));
        b.elapse(10);
        assert!(b.host.received().is_empty() && !b.queue.has_backlog(), "arrêtée : rien n'est envoyé ni gardé");
    }
}
