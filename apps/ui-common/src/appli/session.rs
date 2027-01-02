//! Les commandes en session : ce qui est ouvert, ce que chaque geste change, et ce qui est demandé à l'app ([`Command`]).
//!
//! L'app donne l'état de la session ([`Board::set`]) chaque fois qu'il change ; les avis qu'elle devrait en tirer (le réseau
//! ralentit, la connexion est revenue, quelqu'un demande à rejoindre…) viennent d'ici, d'après ce qui a changé. Tout fermé,
//! rien n'est posé sur l'image et aucune image de l'interface n'est attendue.

use super::{Event, Key};
use crate::cristal::{Html, Id, NONE, Window};
use crate::textes::{tx, txv};
use crate::vues::Place;
use crate::vues::session::{
    self as vue, Apparatus, ButtonLook, Codec, Link, Modal, Move, Pan, Reply, Restart, Role, SIZES, Session, Sub, Swap, Tab, Toast, Tone, View, allowed, bitrate_at, bitrate_of, percent_of,
};

/// Ce que la personne demande. L'app s'en charge, puis rend l'état de la session.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Se déconnecter, ou quitter le partage. `give_back` : rendre l'ordinateur prêté.
    Leave { give_back: bool },
    // Image
    Profile(usize),
    BackToProfile,
    /// `None` : Auto.
    Format(Option<Codec>),
    Colours(usize),
    /// En Mbit/s ; 0 : celui que choisit le profil.
    Bitrate(u32),
    Adaptive(bool),
    Definition(usize),
    CustomSize(usize),
    Rate(usize),
    Displays(usize),
    Upscale(bool),
    Sharpness(u32),
    /// L'image d'un invité.
    Quality(usize),
    /// 1080p à 60 Hz, pour cette session ; ou l'image entière de nouveau.
    Lighten,
    Whole,
    /// La fenêtre a changé de taille : l'écran de l'ordinateur la suit, ou garde la sienne.
    MatchWindow(bool),
    // Son
    Channels(usize),
    Mute(bool),
    KeepSound(bool),
    Mic(bool),
    Camera(bool),
    CameraSource(usize),
    // Commandes
    Keys(&'static str),
    Mouse(usize),
    Pen(usize),
    Immersive(usize),
    /// Vrai : un bouton flottant ; faux : la barre du haut. À retenir pour cet ordinateur.
    FloatingMenu(bool),
    ButtonAt(f32, f32),
    Clipboard(bool),
    CtrlCommand(bool),
    PadSeen { pad: usize, seen: usize },
    /// La page qui essaie les manettes.
    OpenPads,
    Rumble(bool),
    RemoteMouse(bool),
    PadMouse(bool),
    TypeText,
    // Partager, prêter, enregistrer
    ShareCode,
    CopyShare,
    StopShare,
    Admit(bool),
    Right { guest: usize, pad: bool, keyboard: bool },
    Remove(usize),
    Speak(bool),
    /// Durée (1, 2, 4 heures, sans fin) ; vrai : son propre compte Steam.
    LendCode { duration: usize, own_steam: bool },
    CopyLend,
    CancelLend,
    Record(bool),
    // Ordinateur
    Display(usize),
    AddDisplay(String),
    CancelDisplay,
    RemoveDisplay,
    DisplayLeft(bool),
    /// Toute la session, ou cette fenêtre, continue sur cet appareil.
    Continue { device: String, window: Option<usize> },
    CancelContinue,
    BringBack,
    OpenComputer(String),
    WakeComputer(String),
    Settings,
    // Statistiques
    Direct(bool),
    Pin(bool),
    FullScreen,
    // Questions
    Retry,
    TakeOver,
    Home,
    Stay,
    // Partie sur une console
    ConsoleRest,
    CaptureMouse(bool),
    ConsoleKeys,
    ConsoleDefinition(usize),
    ConsoleRate(usize),
    ConsoleFormat(usize),
    ConsoleRumble(u32),
    ConsoleTriggers(u32),
    /// La réponse à un avis de l'app ([`Reply::act`] : `app`), telle qu'elle l'a nommée.
    Answer(String),
}

impl Command {
    /// L'image s'arrête un instant pour l'appliquer.
    pub fn restarts(&self) -> bool {
        use Command::*;
        matches!(self, Profile(_) | BackToProfile | Format(_) | Colours(_) | Definition(_) | CustomSize(_) | Rate(_) | Displays(_) | Quality(_) | Lighten | Whole | Display(_))
    }
}

/// Ce qui se voit tout de suite, sans attendre l'app.
fn apply(s: &mut Session, c: &Command) {
    use Command::*;
    let i = &mut s.image;
    match c {
        Profile(p) => (i.profile, i.changed, i.chosen, i.by_hand) = (*p, 0, None, false),
        BackToProfile => (i.changed, i.chosen, i.by_hand) = (0, None, false),
        Format(f) => i.chosen = *f,
        Colours(v) => i.colours = *v,
        Bitrate(0) => i.by_hand = false,
        Bitrate(v) => (i.bitrate, i.by_hand) = (*v, true),
        Adaptive(v) => i.adaptive = *v,
        Definition(v) => i.definition = *v,
        CustomSize(v) => i.custom = *v,
        Rate(v) => i.rate = *v,
        Displays(v) => i.displays = *v,
        Upscale(v) => (i.upscale, i.upscale_failed) = (*v, false),
        Sharpness(v) => i.sharpness = *v,
        Quality(v) => i.quality = *v,
        Lighten | Whole => i.light = i.light.map(|_| *c == Lighten),
        Channels(v) => s.sound.channels = *v,
        Mute(v) => s.sound.muted = *v,
        KeepSound(v) => s.sound.keep = *v,
        Mic(v) => s.sound.mic = *v,
        Camera(v) => s.sound.camera = *v,
        CameraSource(v) => s.sound.camera_at = *v,
        Mouse(v) => s.controls.mouse = *v,
        Pen(v) => s.controls.pen = *v,
        Immersive(v) => s.controls.immersive = *v,
        FloatingMenu(v) => s.floating = *v,
        ButtonAt(x, y) => s.button = (*x, *y),
        Clipboard(v) => s.controls.clipboard = *v,
        CtrlCommand(v) => s.controls.ctrl_command = *v,
        PadSeen { pad, seen } => if let Some(p) = s.controls.pads.get_mut(*pad) { p.seen = *seen },
        Rumble(v) => s.controls.rumble = *v,
        RemoteMouse(v) => s.controls.remote_mouse = *v,
        PadMouse(v) => s.controls.pad_mouse = *v,
        StopShare => (s.share.code, s.share.request, s.share.guests) = (String::new(), None, Vec::new()),
        Admit(_) => s.share.request = None,
        Right { guest, pad, keyboard } => if let Some(g) = s.share.guests.get_mut(*guest) { (g.pad, g.keyboard) = (*pad, *keyboard) },
        Remove(g) => if *g < s.share.guests.len() { s.share.guests.remove(*g); },
        Speak(v) => s.share.speak = *v,
        CancelLend => s.share.lend_code.clear(),
        Record(on) => s.recording = on.then_some(0),
        Display(n) => s.computer.shown = *n,
        AddDisplay(id) => s.computer.added = s.computer.devices.iter().find(|d| d.id == *id).map(|d| (d.clone(), true)),
        CancelDisplay | RemoveDisplay => s.computer.added = None,
        DisplayLeft(v) => s.computer.added_left = *v,
        Continue { device, .. } => s.computer.going = s.computer.devices.iter().find(|d| d.id == *device).cloned(),
        CancelContinue => s.computer.going = None,
        BringBack => s.computer.elsewhere = None,
        WakeComputer(id) => if let Some(o) = s.computer.others.iter_mut().find(|o| o.id == *id) { o.waking = true },
        Direct(v) => s.direct = *v,
        Pin(v) => s.pinned = *v,
        _ => if let Some(k) = &mut s.console {
            match c {
                CaptureMouse(v) => k.captured = *v,
                ConsoleDefinition(v) => k.definition = *v,
                ConsoleRate(v) => k.rate = *v,
                ConsoleFormat(v) => k.format = *v,
                ConsoleRumble(v) => k.rumble = *v,
                ConsoleTriggers(v) => k.triggers = *v,
                _ => {}
            }
        },
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Later {
    ToastEnds,
    ToastGone,
    BarGone,
    PanelGone,
    ModalGone,
    SwapOver,
    PageOver,
    ToastSwapped,
    /// Ce qui a été remplacé a fini de s'effacer.
    Faded,
    /// Le pointeur reste au bord ; il s'est éloigné ; il ne bouge plus.
    Opens,
    Closes,
    Edge,
    Rests,
    Combo,
    Say(&'static str, String),
}

/// Le bouton flottant sous le doigt.
struct Drag {
    from: (f32, f32),
    at: (f32, f32),
    moved: bool,
    trail: Vec<(f64, f32, f32)>,
}

const CLOSING: f64 = 170.0;
const TOAST: f64 = 4200.0;
/// « Adapter l'écran » reste ce temps sur l'image, puis dans le panneau Image.
const OFFER: f64 = 12000.0;
/// Un avis arrive quand la souris vient de lâcher la fenêtre : ce qui le touche avant ne compte pas.
const GATE: f64 = 500.0;
/// Le bouton flottant : son côté, sa marge.
pub const PT: f32 = 48.0;
pub const PM: f32 = 12.0;
const THROW: f64 = 560.0;

/// Le réseau peine : le débit visé reste sous les deux tiers de celui voulu pendant trois secondes. Il en sort de même, pour
/// ne pas clignoter autour de la limite (docs/link-ui.md).
#[derive(Clone, Copy, Debug, Default)]
pub struct Slowing {
    weak: bool,
    since: Option<std::time::Instant>,
}

impl Slowing {
    /// Il peine déjà.
    pub const WEAK: Slowing = Slowing { weak: true, since: None };

    /// `aim` : le débit visé et celui voulu ; `None` : pas encore connus.
    pub fn see(&mut self, aim: Option<(u32, u32)>, now: std::time::Instant) -> bool {
        let low = aim.is_some_and(|(aim, full)| aim * 3 < full * 2);
        if low == self.weak {
            self.since = None;
        } else if now.duration_since(*self.since.get_or_insert(now)).as_secs() >= 3 {
            (self.weak, self.since) = (low, None);
        }
        self.weak
    }
}

pub struct Board {
    pub session: Session,
    pub view: View,
    pub out: Vec<Command>,
    pub sounds: Vec<&'static str>,
    pub reduced: bool,
    /// Le clavier a servi en dernier : ce qui est choisi se voit.
    pub keyboard: bool,
    /// Rien ne s'efface ni ne se referme tout seul (vitrine).
    pub still: bool,
    /// Tout fermé, c'est l'app qui reconnaît les quatre touches de la manette ; ici, elles ne font que se remplir.
    pub outside: bool,
    /// La manette ou la télécommande choisit la réponse de l'avis, menu fermé.
    answering: bool,
    /// Un clic est parti à l'ordinateur au bord haut : la barre attend que le pointeur le quitte.
    spent: bool,
    now: f64,
    timers: Vec<(f64, Later)>,
    /// Ce qui doit prendre le foyer ; vrai : sans ouvrir son panneau.
    want: Option<(String, bool)>,
    /// Une question se referme : le foyer revient là.
    back_to: Option<String>,
    /// Ce qui dit la largeur de la barre ; elle se mesure de nouveau quand il change.
    shape: String,
    drag: Option<Drag>,
    slide: Option<String>,
    /// Le bouton lâché rejoint sa place : l'écart au départ, et depuis quand.
    thrown: Option<((f32, f32), f64)>,
    lost: Option<f64>,
    /// Quand « Le réseau ralentit » s'est dit.
    slowed: Option<f64>,
    /// L'agrandissement coupé tout seul : dit une fois par session.
    upscale_told: bool,
    asked: f64,
    /// Les réponses de l'avis sur la taille comptent à partir d'ici.
    gate: f64,
    /// La demande d'un autre appareil est à l'écran depuis.
    asked_at: f64,
    /// Une page vient d'arriver par-dessus l'image : ce qui était déjà parti n'y répond pas.
    fresh: f64,
    reveal: Option<(&'static str, &'static str)>,
    formed: bool,
}

impl Board {
    pub fn new(place: Place, size: (f32, f32), session: Session) -> Board {
        let mut b = Board {
            session,
            view: View::new(place, size),
            out: Vec::new(),
            sounds: Vec::new(),
            reduced: false,
            keyboard: place != Place::Desk,
            still: false,
            outside: false,
            answering: false,
            spent: false,
            now: 0.0,
            timers: Vec::new(),
            want: None,
            back_to: None,
            shape: String::new(),
            drag: None,
            slide: None,
            thrown: None,
            lost: None,
            slowed: None, upscale_told: false,
            asked: f64::NEG_INFINITY,
            gate: f64::NEG_INFINITY,
            asked_at: f64::MIN,
            fresh: f64::NEG_INFINITY,
            reveal: None,
            formed: false,
        };
        b.park();
        if let Some(q) = b.session.question.clone() { b.ask(q) }
        b
    }

    pub fn at(&mut self, now: f64) {
        self.now = now;
    }
    pub fn resize(&mut self, size: (f32, f32)) {
        if self.view.size != size {
            self.view.size = size;
            self.shape.clear();
            self.park();
        }
    }
    fn tv(&self) -> bool {
        self.view.tv()
    }
    fn floating(&self) -> bool {
        !self.tv() && self.session.floating
    }
    fn sound(&mut self, s: &'static str) {
        self.sounds.push(s);
    }
    fn later(&mut self, ms: f64, l: Later) {
        self.timers.retain(|t| t.1 != l);
        self.timers.push((self.now + ms, l));
    }
    fn never(&mut self, l: Later) {
        self.timers.retain(|t| t.1 != l);
    }
    fn waits(&self, l: Later) -> bool {
        self.timers.iter().any(|t| t.1 == l)
    }
    fn gone(&self) -> f64 {
        if self.reduced { 100.0 } else { CLOSING + 30.0 }
    }
    fn send(&mut self, c: Command) {
        apply(&mut self.session, &c);
        if c.restarts() && self.session.console.is_none() {
            self.session.image.restarting = Restart::Asked;
            self.asked = self.now;
        }
        self.out.push(c);
    }

    // MARK: Ce que l'app rapporte

    /// L'état de la session a changé.
    pub fn set(&mut self, s: Session) {
        let old = std::mem::replace(&mut self.session, s);
        let s = &mut self.session;
        // La relance est demandée : l'app n'a pas encore eu le temps de le dire.
        if s.image.restarting == Restart::No && old.image.restarting == Restart::Asked && self.now - self.asked < 900.0 { s.image.restarting = Restart::Asked }
        if s.floating != old.floating && self.view.open { self.reshape() }
        if self.session.button != old.button && self.drag.is_none() { self.park() }
        self.told(&old);
        match (old.question, self.session.question.clone()) {
            (_, Some(q)) => {
                if let Some((m, mv)) = &mut self.view.modal && m.same(&q) && !mv.closing { *m = q } else { self.ask(q) }
            }
            (Some(_), None) => self.unask(),
            _ => {}
        }
    }

    /// Ce qui a changé et mérite un mot.
    fn told(&mut self, old: &Session) {
        let s = self.session.clone();
        if s.link == Link::Lost && old.link != Link::Lost { self.lost = Some(self.now) }
        if old.link == Link::Lost && s.link != Link::Lost {
            if let Some(t) = self.lost.take().filter(|_| matches!(old.question, Some(Modal::Lost(_)))) {
                let n = s.outage.unwrap_or(((self.now - t) / 1000.0).round().max(1.0) as u32);
                self.say("ok", txv("session.connectionLost.youreBackAfterAS", &[("n", &n.to_string())]));
            }
        } else if s.link == Link::Weak && old.link == Link::Ok {
            // Rien à régler pour un invité ni un ami ; dit une fois, il ne se répète pas avant dix minutes.
            if s.host() && self.slowed.is_none_or(|t| self.now - t > 600_000.0) {
                self.slowed = Some(self.now);
                self.weak();
            }
        } else if s.relay != old.relay && s.question.is_none() {
            let gain = (old.stats.last() - s.stats.last()).max(1.0).round();
            if s.relay { self.say("globe", tx("session.path.theSessionGoesThroughThe").into()) } else { self.say("vite", txv("session.path.directConnectionThePictureArrives", &[("n", &format!("{gain}"))])) }
        }
        if let Some((who, about)) = s.share.request.clone().filter(|_| old.share.request.is_none()) {
            self.sound("knock");
            if self.view.pan != Some(Pan::Share) {
                self.toast(Toast { title: txv("session.share.wantsToJoin", &[("n", &who)]), replies: vec![reply(tx("session.common.decline"), "refuse", false), reply(tx("session.common.accept"), "accepte", true)], ..plain("partage", about) }, 9000.0);
            }
        }
        if let (Some((_, true)), Some((a, false))) = (&old.computer.added, &s.computer.added) {
            self.sound("key");
            self.say(a.kind, txv("session.displays.isNowADisplayOf", &[("n", &a.name)]));
            if self.view.sub == Some(Sub::Display) { self.panel(Pan::Computer, true, None) }
        }
        if let (None, Some((w, a))) = (&old.computer.elsewhere, &s.computer.elsewhere) {
            self.sound("key");
            if self.view.sub.is_some() { self.panel(Pan::Computer, true, None) }
            self.say(a.kind, txv("session.continueOn.continuesOn", &[("n", w), ("m", &a.name)]));
        }
        if s.image.upscale_failed && !old.image.upscale_failed && !std::mem::replace(&mut self.upscale_told, true) && self.view.pan != Some(Pan::Image) {
            self.toast(Toast { tone: Tone::Warning, replies: vec![reply(tx("session.common.show"), "voir", false)], ..plain("image", tx("session.upscaling.upscalingTurnedItselfOffThis").into()) }, 9000.0);
        }
        if let (Role::Guest(vue::Right::Watch), Role::Guest(r)) = (old.role, s.role) && matches!(r, vue::Right::Play | vue::Right::Both) { self.say("pad", tx("session.guest.youCanPlayWithA").into()) }
        // PyroWave et AV1 ne s'enregistrent pas.
        if s.recording.is_some() && s.host() && !s.image.codec.records() { self.send(Command::Record(false)); self.unrecordable() }
    }

    /// Le réseau ralentit : pourquoi, et quoi faire.
    pub fn weak(&mut self) {
        let i = &self.session.image;
        let text = txv("session.weakNetwork.theBitrateWentFromTo", &[("n", &i.bitrate.to_string()), ("m", &self.session.aim().to_string())]);
        // Un nombre ne se sépare pas de son unité.
        let text = text.replace(" Mbit/s", "\u{a0}Mbit/s");
        self.toast(Toast { title: tx("session.weakNetwork.theNetworkIsSlowingDown").into(), tone: Tone::Warning, replies: vec![reply(tx("session.weakNetwork.seeWhy"), "pourquoi", false), reply(tx("session.weakNetwork.lightenThePicture"), "alleger", true)], ..plain("stats", text) }, 14000.0);
    }

    /// À l'arrivée : où est le menu, sur cet appareil, avec ce qui est branché ; ou `instead`, le rappel des raccourcis.
    pub fn arrival(&mut self, instead: Option<String>) {
        if self.view.open || self.view.modal.is_some() { return }
        let s = &self.session;
        if s.guest() && s.recording.is_some() { let t = txv("session.recording.isRecordingTheSession", &[("n", &s.host)]); return self.toast(plain("oeil", t), 5000.0) }
        if s.relay && s.away { return self.say("globe", tx("session.relayNotice.awayFromHomeThePicture").into()) }
        if let Some(t) = instead { return self.say("", t) }
        let col = self.floating();
        let combo = |k| Toast { combo: Some(k), ..plain("pad", String::new()) };
        if self.view.place == Place::Deck { self.toast(combo("linkos.docking.orTheTopOfThe"), 6000.0) }
        else if self.tv() { self.toast(combo("session.arrival.backOrMenuAndShortcuts"), 6000.0) }
        else if self.session.pad { self.toast(combo(if col { "session.arrival.menuAndShortcuts" } else { "session.arrival.barAndShortcuts" }), 6000.0) }
        else if self.session.console.is_some() { self.toast(Toast { place: "pied", ..plain("souris", tx("session.playstation.clickThePictureToPlay").into()) }, 7000.0) }
        else { self.say("", tx(if col { "session.arrival.theMenuIsInThis" } else { "session.arrival.theMenuIsAtThe" }).into()) }
    }

    /// L'avis du moment n'a plus lieu d'être.
    pub fn quiet(&mut self) {
        self.hush();
    }
    /// La demande d'un autre appareil arrive à l'écran.
    pub(super) fn asks_now(&mut self) {
        self.asked_at = self.now;
    }
    /// L'avis qui se lit en ce moment, titre ou texte.
    pub fn told_now(&self) -> &str {
        self.view.toast.as_ref().filter(|t| !t.motion.closing).map_or("", |t| if t.title.is_empty() { &t.text } else { &t.title })
    }
    /// Un mot bref de l'app, avec le dessin et le ton voulus.
    pub fn say(&mut self, icon: &'static str, text: String) {
        self.toast(plain(icon, text), TOAST);
    }
    pub fn toast(&mut self, mut t: Toast, ms: f64) {
        self.answering &= !t.replies.is_empty();
        self.wake_button();
        if t.place.is_empty() {
            let (x, y) = self.session.button;
            t.place = if self.view.open && !self.tv() { if self.view.pan.is_some() { "pied" } else if self.floating() { "" } else { "sous" } } else if self.floating() && y < 0.02 && (x - 0.5).abs() < 0.45 { "pied" } else { "" };
        }
        t.motion = Move { since: self.now, closing: false };
        if let Some(o) = self.view.toast.as_ref().filter(|o| !o.motion.closing) {
            t.motion.since = o.motion.since;
            t.swap = (!self.reduced).then(|| Swap { since: self.now, back: false, old: vue::avis::toast_content(&self.session, &self.view, o) });
            self.later(700.0, Later::ToastSwapped);
            self.later(100.0, Later::Faded);
        }
        self.view.toast = Some(t);
        self.never(Later::ToastGone);
        self.later(ms, Later::ToastEnds);
    }
    fn hush(&mut self) {
        self.never(Later::ToastEnds);
        self.answering = false;
        let (now, ms) = (self.now, self.gone());
        if let Some(t) = self.view.toast.as_mut().filter(|t| !t.motion.closing) {
            t.motion = Move { since: now, closing: true };
            t.swap = None;
            self.later(ms, Later::ToastGone);
        }
    }
    fn unrecordable(&mut self) {
        self.toast(Toast { tone: Tone::Warning, ..plain("rond", tx("session.recording.pyrowaveAndAv1CantBe").into()) }, TOAST);
    }

    // MARK: Ouvrir, fermer

    pub fn is_open(&self) -> bool {
        self.view.open || self.asking() || self.answering
    }
    /// Quelque chose est posé sur l'image. Faux : rien à dessiner, la vidéo est seule.
    pub fn shown(&self) -> bool {
        let (s, v) = (&self.session, &self.view);
        v.bar.is_some() || v.panel.is_some() || v.toast.is_some() || v.modal.is_some() || v.edge || v.sizing.is_some() || self.floating() || s.link == Link::Lost || s.image.restarting == Restart::Now || s.pinned || s.wall || s.recorded().is_some() || s.sound.camera || s.sound.mic
    }
    /// Une réponse est attendue par l'avis du moment.
    fn answerable(&self) -> bool {
        self.view.toast.as_ref().is_some_and(|t| !t.motion.closing && !t.replies.is_empty())
    }
    /// Le menu est demandé alors qu'un avis attend une réponse : le choix va d'abord à l'avis. Redemandé, le menu s'ouvre.
    fn answer(&mut self) -> bool {
        if self.view.open || self.answering || !self.answerable() { return false }
        self.answering = true;
        self.keyboard = true;
        self.never(Later::ToastEnds);
        self.want = Some((".ks-avis .ks-bt.pr\n.ks-avis button".into(), true));
        true
    }
    /// Le jeu reprend la main ; l'avis reste encore un moment.
    fn unanswer(&mut self) {
        self.answering = false;
        self.want = Some((String::new(), true));
        self.later(TOAST, Later::ToastEnds);
    }
    /// Un clic part à l'ordinateur : au bord haut, il ne doit pas ouvrir la barre ensuite.
    pub fn passed(&mut self) {
        self.spent = true;
        self.never(Later::Opens);
    }
    fn asking(&self) -> bool {
        self.view.modal.as_ref().is_some_and(|m| !m.1.closing)
    }

    pub fn open(&mut self, pan: Option<Pan>) {
        if self.session.link == Link::Lost && pan.is_none() || self.asking() { return }
        self.never(Later::Closes);
        if !self.view.open {
            self.view.open = true;
            (self.view.pan, self.view.sub) = (None, None);
            self.view.bar = Some(Move { since: self.now, closing: false });
            self.never(Later::BarGone);
            self.wake_button();
            self.hush();
            if self.tv() { self.want = Some((".ks-barre .ks-rep".into(), false)) }
        }
        if let Some(p) = pan { self.panel(p, true, None) }
    }

    pub fn close(&mut self) {
        if !self.view.open { return }
        let gone = self.gone();
        self.view.open = false;
        self.leave_panel();
        (self.view.pan, self.view.sub, self.view.inside, self.view.probe) = (None, None, false, None);
        self.view.bar = Some(Move { since: self.now, closing: true });
        self.later(gone, Later::BarGone);
        self.never(Later::Closes);
        self.wake_button();
        self.want = Some((if self.floating() && self.keyboard { ".ks-bouton" } else { "" }.into(), true));
    }

    fn leave_panel(&mut self) {
        let (now, gone) = (self.now, self.gone());
        (self.view.swap, self.view.page) = (None, None);
        if let Some(p) = self.view.panel.as_mut().filter(|p| !p.2.closing) {
            p.2 = Move { since: now, closing: true };
            self.later(gone, Later::PanelGone);
        }
    }

    /// Montre un panneau, ou une page de celui de l'ordinateur. `enter` : le foyer y entre.
    pub fn panel(&mut self, pan: Pan, enter: bool, sub: Option<Sub>) {
        if !self.view.open { self.open(None) }
        if !self.view.open { return }
        let (before, was) = (self.view.pan, self.view.sub);
        let shown = self.view.panel.filter(|p| !p.2.closing);
        if let Some(t) = self.view.toast.as_mut().filter(|_| self.view.place == Place::Desk) { t.place = "pied" }
        self.view.probe = None;
        if before != Some(pan) || was != sub {
            if let Some((p, s, m)) = shown {
                let back = if before == Some(pan) { sub.is_none() } else { Some(pan) < before };
                let old = vue::body(&self.session, &self.view, p, s);
                self.view.panel = Some((pan, sub, m));
                if !self.reduced {
                    self.view.swap = Some(Swap { since: self.now, back, old });
                    self.later(700.0, Later::SwapOver);
                    self.later(100.0, Later::Faded);
                }
            } else {
                self.view.panel = Some((pan, sub, Move { since: self.now, closing: false }));
                self.view.panel_at = None;
                self.never(Later::PanelGone);
            }
            self.view.page = None;
        }
        (self.view.pan, self.view.sub) = (Some(pan), sub);
        if enter { self.want = Some((FIRST.into(), true)) }
    }

    fn close_panel(&mut self) {
        let Some(p) = self.view.pan else { return self.close() };
        if let Some(sub) = self.view.sub {
            self.panel(p, false, None);
            self.want = Some((format!(".ks-pan [data-a=sous][data-v={}]\n.ks-pan .ks-corps button", if sub == Sub::Display { "ecran" } else { "suite" }), true));
            return;
        }
        self.leave_panel();
        (self.view.pan, self.view.inside) = (None, false);
        self.want = Some((of_pan(p), true));
    }

    fn ask(&mut self, m: Modal) {
        self.close();
        self.hush();
        self.never(Later::ModalGone);
        // « Vous êtes toujours là ? » répond tout de suite.
        self.fresh = if matches!(m, Modal::Lost(_) | Modal::Elsewhere | Modal::ConsoleStopped) { self.now + GATE } else { f64::NEG_INFINITY };
        self.view.modal = Some((m, Move { since: self.now, closing: false }));
        self.want = Some((".ks-modal .ks-bt.pr\n.ks-modal .ks-x\n.ks-modal .ks-bt".into(), true));
    }
    fn shortcuts(&mut self, from: Option<String>) {
        self.hush();
        self.back_to = from;
        self.never(Later::ModalGone);
        self.view.modal = Some((Modal::Shortcuts, Move { since: self.now, closing: false }));
        self.want = Some((".ks-modal .ks-x".into(), true));
    }
    fn unask(&mut self) {
        let (now, gone) = (self.now, self.gone());
        let Some(m) = self.view.modal.as_mut().filter(|m| !m.1.closing) else { return };
        m.1 = Move { since: now, closing: true };
        self.later(gone, Later::ModalGone);
        self.want = Some((self.back_to.take().unwrap_or_default(), true));
    }

    /// La barre devient un bouton, ou l'inverse : la commande change de forme sous les yeux, le panneau reste ouvert.
    fn reshape(&mut self) {
        self.shape.clear();
        self.park();
        self.wake_button();
        if self.view.open { self.view.bar = Some(Move { since: self.now, closing: false }) }
    }

    /// Retour remonte d'un niveau. Vrai si quelque chose a répondu.
    pub fn back(&mut self) -> bool {
        if let Some((m, mv)) = self.view.modal.clone() && !mv.closing {
            match m { Modal::Shortcuts => self.unask(), Modal::Still(_) => self.act("reste", "", None), _ => {} }
        } else if self.view.pan.is_some() && !(self.tv() && !self.view.inside) {
            self.close_panel()
        } else if self.view.open {
            self.close()
        } else if self.answering {
            self.unanswer()
        } else if self.tv() {
            if !self.answer() { self.open(None) }
        } else {
            return false;
        }
        true
    }

    /// Fait voir un élément du panneau ouvert, ou celui de ses parents que dit `up`.
    pub fn reveal(&mut self, q: &'static str, up: &'static str) {
        self.reveal = Some((q, up));
    }
    /// L'avis du moment attend une réponse aussi longtemps qu'il faut.
    pub fn stay(&mut self) {
        self.never(Later::ToastEnds);
    }
    /// Un élément est validé sans pointeur ; le foyer ne bouge pas.
    pub fn press(&mut self, n: Id, win: &Window) {
        self.fire(n, win);
    }

    /// L1 + R1 + Start + Select : ouvre le menu, ou revient droit au jeu, d'où que l'on soit. Une question, elle, attend sa
    /// réponse.
    pub fn toggle(&mut self) {
        self.sound("notch");
        if self.asking() && !matches!(self.view.modal, Some((Modal::Shortcuts, _))) { return }
        if self.answer() { return }
        if self.answering { self.answering = false; self.open(None); return }
        if self.view.open || self.asking() {
            self.back_to = None;
            self.unask();
            self.close();
            self.want = Some((String::new(), true));
        } else {
            self.keyboard = true;
            self.open(None);
            if !self.tv() { self.want = Some((".ks-barre button".into(), true)) }
        }
    }
    /// Une des quatre touches s'enfonce ou se relâche ; tenues 250 ms ensemble, elles font [`Board::toggle`].
    pub fn combo(&mut self, i: usize, on: bool) {
        if self.view.combo[i] == on { return }
        self.view.combo[i] = on;
        if self.view.combo == [true; 4] { if !self.formed && (self.is_open() || !self.outside) { self.later(250.0, Later::Combo) } } else { self.never(Later::Combo); self.formed = false }
    }

    /// Ctrl + Alt + Maj et une lettre. Vrai si ce raccourci est à nous.
    pub fn shortcut(&mut self, k: char) -> bool {
        let k = k.to_ascii_uppercase();
        if !"/BCDFMOPRSV".contains(k) || !allowed(&self.session, self.tv(), k) || k == 'B' && self.tv() { return false }
        self.keyboard = true;
        let toggle = |b: &mut Board, p: Pan| if b.view.pan == Some(p) { b.close_panel() } else { b.panel(p, true, None) };
        match k {
            '/' => if self.asking() { if matches!(self.view.modal, Some((Modal::Shortcuts, _))) { self.unask() } } else { self.shortcuts(None) },
            'B' => if self.view.open { self.close() } else { self.open(None) },
            'O' => toggle(self, Pan::Computer),
            'S' => toggle(self, Pan::Stats),
            'D' => self.act("fin", "", None),
            'F' => self.act("plein", "", None),
            'R' => self.act(if self.session.recording.is_some() { "stopEnreg" } else { "enreg" }, "", None),
            'V' => self.act("bascule", "micro", None),
            'C' => self.act("bascule", "cam", None),
            'M' if self.session.console.is_some() => self.act("prendSouris", "", None),
            'M' => {
                let v = if self.session.controls.mouse == 2 { 1 } else { 2 };
                self.send(Command::Mouse(v));
                self.say("commandes", tx(if v == 2 { "session.mouse.gameMouse" } else { "session.mouse.desktopMouse" }).into());
            }
            _ => {
                let v = 1 - self.session.controls.pen.min(1);
                self.send(Command::Pen(v));
                self.say("commandes", format!("{} : {}", tx("session.common.pen"), if v == 0 { tx("session.statistics.pressure") } else { tx("session.statistics.mouse") }));
            }
        }
        true
    }

    // MARK: Ce qui est demandé

    /// Une page en remplace une autre dans son panneau.
    fn turn(&mut self, back: bool) {
        if self.reduced { return }
        let Some((p, s, _)) = self.view.panel else { return };
        let h = vue::body(&self.session, &self.view, p, s).0;
        let old = h.find("class=\"ks-pg\"").and_then(|i| h[i..].find('>').map(|j| i + j + 1)).map(|i| h[i..].trim_end_matches("</div></div>").to_string());
        self.view.page = old.map(|o| Swap { since: self.now, back, old: Html(o) });
        self.later(700.0, Later::PageOver);
        self.later(100.0, Later::Faded);
    }

    fn choose(&mut self, k: &str, v: &str) {
        let n = v.parse::<usize>().unwrap_or(0);
        self.sound("notch");
        match k {
            "menu" => { if self.session.floating != (v == "bouton") { self.send(Command::FloatingMenu(v == "bouton")); self.reshape() } return }
            "cote" => return self.send(Command::DisplayLeft(v == "g")),
            "duree" => return self.view.duration = n,
            "steam" => return self.view.steam = n,
            "quoi" => return self.view.one_window = v == "fen",
            "fen" => return self.view.window = n,
            "format" => self.send(Command::Format(Codec::of(v))),
            "coul" => self.send(Command::Colours(n)),
            "prof" => { self.send(Command::Profile(n)); if n == 3 && !self.session.image.tested { self.say("auto", tx("session.common.theTestWillRunWhen").into()) } }
            "def" => self.send(Command::Definition(n)),
            "sur" => self.send(Command::CustomSize(n.min(SIZES.len() - 1))),
            "hz" => self.send(Command::Rate(n)),
            "vus" => self.send(Command::Displays(n)),
            "qualite" => self.send(Command::Quality(n)),
            "ecran" => self.send(Command::Display(n.saturating_sub(1))),
            "voies" => self.send(Command::Channels(n)),
            "camSrc" => self.send(Command::CameraSource(n)),
            "souris" => self.send(Command::Mouse(n)),
            "stylet" => self.send(Command::Pen(n)),
            "immersif" => self.send(Command::Immersive(n)),
            "manVue" => { let seen = ["auto", "ds", "xbox"].iter().position(|k| *k == v).unwrap_or(0); self.send(Command::PadSeen { pad: self.view.pad.saturating_sub(1), seen }); self.toast(plain("pad", tx("session.gamepadView.theControllerReconnectsForA").into()), 2400.0) }
            "cdef" => self.send(Command::ConsoleDefinition(n)),
            "chz" => self.send(Command::ConsoleRate(n)),
            "cfmt" => self.send(Command::ConsoleFormat(n)),
            _ => {}
        }
    }

    fn switch(&mut self, k: &str) {
        self.sound("notch");
        let s = &self.session;
        let c = match k {
            "hdr" => Command::Colours(if s.image.colours == 2 { 0 } else { 2 }),
            "adapt" => Command::Adaptive(!s.image.adaptive),
            "leger" => if s.image.light == Some(true) { Command::Whole } else { Command::Lighten },
            "agr" => Command::Upscale(!s.image.upscale),
            "muet" => Command::Mute(!s.sound.muted),
            "garder" => Command::KeepSound(!s.sound.keep),
            "micro" => Command::Mic(!s.sound.mic),
            "cam" => Command::Camera(!s.sound.camera),
            "presse" => Command::Clipboard(!s.controls.clipboard),
            "ctrlCmd" => Command::CtrlCommand(!s.controls.ctrl_command),
            "vib" => Command::Rumble(!s.controls.rumble),
            "teleSouris" => Command::RemoteMouse(!s.controls.remote_mouse),
            "manSouris" => Command::PadMouse(!s.controls.pad_mouse),
            "parler" => Command::Speak(!s.share.speak),
            "directe" => Command::Direct(!s.direct),
            "epingle" => Command::Pin(!s.pinned),
            _ => return,
        };
        let mic = c == Command::Mic(true);
        self.send(c);
        if mic { self.say("micro", txv("session.micro.microphoneSentTo", &[("n", &self.session.name.clone())])) }
    }

    /// Une commande d'un élément. `win` : pour savoir d'où elle vient.
    pub fn act(&mut self, name: &str, value: &str, win: Option<&Window>) {
        let from = win.and_then(|w| { let n = w.focused(); (n != NONE).then(|| w.act(n)).flatten() }).map(|(a, v)| if v.is_empty() { format!("[data-a={a}]") } else { format!("[data-a={a}][data-v=\"{v}\"]") });
        let index = value.parse::<usize>().unwrap_or(0);
        match name {
            "ouvrir" => self.open(None),
            "fermer" => self.close(),
            "bouton" => if self.view.open { self.close() } else { self.open(None) },
            "fermerPan" | "retour" => self.close_panel(),
            "fermeModal" => self.unask(),
            "pan" => if let Some(p) = Pan::of(value) {
                if p == Pan::Computer && (self.session.console.is_some() || !self.session.host()) { return }
                if self.view.pan == Some(p) && !self.tv() { self.close_panel() } else { self.panel(p, true, None) }
            },
            "sous" => self.panel(Pan::Computer, true, Some(if value == "ecran" { Sub::Display } else { Sub::Continue })),
            "regle" => if let Some((k, v)) = value.split_once(':') { self.choose(k, v) },
            "bascule" => self.switch(value),
            "onglet" => {
                let t = match value { "preter" => Tab::Lend, "enreg" => Tab::Record, _ => Tab::Share };
                if t == self.view.tab { return }
                self.sound("notch");
                self.turn(t < self.view.tab);
                self.view.tab = t;
            }
            "debAuto" => self.send(Command::Bitrate(0)),
            "debPas" => { let i = &self.session.image; let v = (i.bitrate as i32 + value.parse::<i32>().unwrap_or(0)).clamp(5, i.max_bitrate as i32); self.send(Command::Bitrate(v as u32)) }
            "nettePas" => { let v = percent_of(self.session.image.sharpness, value); self.send(Command::Sharpness(v)) }
            "revenir" => { self.send(Command::BackToProfile); self.want = Some((".ks-profils [aria-checked=true]".into(), true)) }
            "manOuv" => { self.sound("notch"); self.view.pad = if self.view.pad == index { 0 } else { index }; self.reveal = Some((".ks-man", "")) }
            "touche" => if let Some((k, t, _)) = vue::KEYS.iter().chain(&vue::MAC_KEYS).find(|k| k.0 == value) {
                self.sound("notch");
                self.send(Command::Keys(k));
                self.toast(plain("clavier", txv("session.common.sent", &[("n", tx(t))])), 1800.0);
            },
            "texte" => { self.close(); self.send(Command::TypeText) }
            "raccourcis" => self.shortcuts(from),
            // Partager
            "codePartage" => self.send(Command::ShareCode),
            "lien" => { self.send(if self.view.tab == Tab::Lend { Command::CopyLend } else { Command::CopyShare }); self.toast(plain("ok", tx("session.share.linkCopied").into()), 2000.0) }
            "accepte" | "refuse" => { self.hush(); self.send(Command::Admit(name == "accepte")) }
            "droit" => if let Some((g, k)) = value.split_once(':') && let Ok(guest) = g.parse::<usize>() && let Some(g) = self.session.share.guests.get(guest) {
                let (pad, keyboard) = if k == "m" { (!g.pad, g.keyboard) } else { (g.pad, !g.keyboard) };
                self.sound("notch");
                self.send(Command::Right { guest, pad, keyboard });
            },
            "retire" => self.send(Command::Remove(index)),
            "arrete" => { self.send(Command::StopShare); self.say("partage", tx("session.share.sharingStopped").into()) }
            "codePret" => { self.send(Command::LendCode { duration: self.view.duration, own_steam: self.view.steam == 1 }) }
            "annulePret" => self.send(Command::CancelLend),
            "enreg" if self.session.share.record_refused.is_some() => { let w = self.session.share.record_refused.clone().unwrap_or_default(); self.say("aide", w) }
            "enreg" => if self.session.image.codec.records() { self.send(Command::Record(true)); self.toast(Toast { tone: Tone::Recording, ..plain("rond", tx("session.recording.recordingStartedOnTheComputer").into()) }, TOAST) } else { self.unrecordable() },
            "stopEnreg" => { self.send(Command::Record(false)); self.say("ok", tx("session.recording.recordingSavedFindItIn").into()) }
            // Ordinateur
            "demandeEcran" => { self.turn(false); self.send(Command::AddDisplay(value.into())); self.want = Some((PAGE.into(), true)) }
            "annuleEcran" => { self.turn(true); self.send(Command::CancelDisplay); self.want = Some((PAGE.into(), true)) }
            "retireEcran" => {
                let n = self.session.computer.added.as_ref().map(|a| a.0.name.clone()).unwrap_or_default();
                self.send(Command::RemoveDisplay);
                self.say("ordi", txv("session.displays.isNoLongerADisplay", &[("n", &n)]));
            }
            "envoie" => { self.turn(false); self.send(Command::Continue { device: value.into(), window: self.view.one_window.then_some(self.view.window) }); self.want = Some((PAGE.into(), true)) }
            "annuleEnvoi" => { self.turn(true); self.send(Command::CancelContinue); self.want = Some((PAGE.into(), true)) }
            "reprendFen" => {
                let w = self.session.computer.elsewhere.as_ref().map(|e| e.0.clone()).unwrap_or_default();
                self.send(Command::BringBack);
                self.say("ordi", txv("session.continueOn.isBackHere", &[("n", &w)]));
            }
            "ouvreOrdi" => {
                let n = self.session.computer.others.iter().find(|o| o.id == value).map(|o| o.name.clone()).unwrap_or_default();
                self.send(Command::OpenComputer(value.into()));
                self.say("ordi", txv("session.displays.opensInAnotherWindow", &[("n", &n)]));
            }
            "reveille" => self.send(Command::WakeComputer(value.into())),
            "reglages" => self.send(Command::Settings),
            "manettes" => self.send(Command::OpenPads),
            "plein" => { self.toast(plain("plein", tx(if self.session.full_screen { "session.plein.exitFullScreen" } else { "session.common.fullScreen" }).into()), 1500.0); self.send(Command::FullScreen) }
            // Partir
            "fin" => {
                let s = &self.session;
                if s.friend() || s.recording.is_some() && s.host() || !s.share.guests.is_empty() { self.panel(Pan::Leave, true, None) } else { self.act("part", "", None) }
            }
            // Une question qui vient d'arriver : l'appui était pour le jeu.
            "part" | "reessayer" | "main" | "accueil" if self.view.modal.is_some() && self.now < self.fresh => {}
            "part" => { self.close(); self.unask(); self.send(Command::Leave { give_back: value == "rend" }) }
            // Questions et avis
            "alleger" => { self.hush(); self.send(Command::Lighten); self.later(1300.0, Later::Say("ok", tx("session.weakNetwork.pictureAt19201080And").into())) }
            "pourquoi" => { self.hush(); self.panel(Pan::Stats, true, None) }
            "voir" => { self.hush(); self.panel(Pan::Image, true, None) }
            "garderTaille" | "adapter" if value.is_empty() && self.now < self.gate => {}
            "garderTaille" | "adapter" => { self.hush(); self.send(Command::MatchWindow(name == "adapter")) }
            "reessayer" => self.send(Command::Retry),
            "main" => { self.unask(); self.send(Command::TakeOver); self.toast(plain("relance", tx("session.connectionLost.reconnecting").into()), 900.0) }
            "accueil" => { self.unask(); self.send(Command::Home) }
            // La demande d'un autre appareil vient d'arriver : l'appui était pour la session.
            "app" if value.starts_with("ecran") && self.now < self.asked_at + super::parcours::GUARD => {}
            "app" => { self.hush(); self.send(Command::Answer(value.into())) }
            "reste" => { self.unask(); self.send(Command::Stay) }
            "stopAbsent" => { self.unask(); self.send(Command::Stay); self.act("stopEnreg", "", None) }
            // Partie sur une console
            "veille" => { self.say("lune", tx("session.playstation.theConsoleIsGoingInto").into()); self.send(Command::ConsoleRest) }
            "prendSouris" => {
                let on = !self.session.console.as_ref().is_some_and(|c| c.captured);
                self.send(Command::CaptureMouse(on));
                self.close();
                if on { self.say("souris", tx("session.playstation.ctrlAltShiftMTo").into()) }
            }
            "consoleR" => self.send(Command::ConsoleKeys),
            "cPas" => if let Some((k, d)) = value.split_once(':') && let Some(c) = &self.session.console {
                let v = percent_of(if k == "cvib" { c.rumble } else { c.triggers }, d);
                self.send(if k == "cvib" { Command::ConsoleRumble(v) } else { Command::ConsoleTriggers(v) });
            },
            _ => {}
        }
    }

    /// La fenêtre change de taille : la nouvelle, en pixels, se lit pendant le geste.
    pub fn resizing(&mut self, pixels: Option<(u32, u32)>) {
        self.view.sizing = pixels;
    }
    /// La fenêtre a changé de taille en jeu : l'écran de l'ordinateur la suit-il ?
    pub fn ask_size(&mut self) {
        self.toast(Toast { title: tx("session.taille.matchTheDisplayToThis").into(), replies: vec![reply(tx("session.taille.keep"), "garderTaille", false), reply(tx("session.taille.match"), "adapter", true)], ..plain("image", tx("session.taille.theGameChangesResolutionIt").into()) }, 20000.0);
    }

    /// L'écran de l'ordinateur et la fenêtre n'ont plus la même taille, avec les mots de l'app. Un seul bouton : une
    /// proposition. Deux : une question. Les deux s'effacent sans répondre, le panneau Image garde la commande. Le dernier
    /// bouton accepte.
    pub fn fit(&mut self, title: &str, text: &str, buttons: &[String]) {
        let last = buttons.len().saturating_sub(1);
        let replies = buttons.iter().enumerate().map(|(i, t)| reply(t, if i == last { "adapter" } else { "garderTaille" }, i == last)).collect();
        self.toast(Toast { title: title.into(), replies, ..plain("image", text.into()) }, if last > 0 { 10_000.0 } else { OFFER });
        self.gate = self.now + GATE;
    }
    /// Cet avis est à l'écran.
    pub fn fitting(&self) -> bool {
        self.view.toast.as_ref().is_some_and(|t| !t.motion.closing && t.replies.iter().any(|r| r.act == "adapter"))
    }

    // MARK: Entrées

    fn fire(&mut self, n: Id, win: &Window) {
        let Some((a, v)) = win.act(n) else { return };
        let mut m = n;
        while m != NONE && win.dom.nodes[m].attr("data-a").is_none() { m = win.dom.nodes[m].parent }
        if m != NONE && win.dom.nodes[m].attr("aria-disabled") == Some("true") {
            if let Some(w) = win.dom.nodes[m].attr("data-non") { self.say("aide", w.to_string()) }
            return;
        }
        self.act(&a, &v, Some(win));
    }

    /// Un point en points de l'écran.
    fn pt(win: &Window, x: f32, y: f32) -> (f32, f32) {
        let k = win.screen().k;
        (x / k, y / k)
    }

    /// Une console portable a un écran tactile : le toucher en haut ouvre le menu.
    fn top_edge(&self, y: f32) -> bool {
        self.view.place == Place::Deck && !self.is_open() && y < self.view.size.1 * 0.05
    }

    /// Ce point est-il à nous ? Sinon, le geste va à l'ordinateur.
    pub fn owns(&self, win: &Window, x: f32, y: f32) -> bool {
        self.is_open() || self.drag.is_some() || self.top_edge(Self::pt(win, x, y).1) || win.act(win.under(x, y)).is_some_and(|a| a.0 != "ouvrir")
    }

    pub fn event(&mut self, e: Event, win: &mut Window) {
        match e {
            Event::Move(x, y) => {
                let p = Self::pt(win, x, y);
                if self.drag.is_some() { return self.dragged(p) }
                if let Some(q) = self.slide.clone() { return self.slid(&q, p.0, win) }
                let was = win.hovered();
                win.point(Some((x, y)));
                if self.tv() { if win.hovered() != was { let n = win.hovered(); if n != NONE && self.reachable(n, win) { self.keyboard = true; self.focus(n, false, win) } } } else { self.near(p, win) }
                self.probe(p, win);
            }
            // Le doigt arrive déjà en gestes de souris (`Ui::event`).
            Event::Finger(..) => {}
            Event::Leave => { win.point(None); self.never(Later::Opens); self.view.probe = None }
            Event::Down(x, y) => {
                win.point(Some((x, y)));
                win.press(true);
                let n = win.hovered();
                // Cliquer ce qui était déjà choisi au clavier ne l'efface pas.
                self.keyboard = self.tv() || n != NONE && n == win.focused() && win.ring();
                let p = Self::pt(win, x, y);
                if self.top_edge(p.1) { return self.open(None) }
                if n == NONE { return }
                if win.act(n).is_some_and(|a| a.0 == "bouton") {
                    let at = self.view.button_at;
                    self.thrown = None;
                    self.drag = Some(Drag { from: (p.0 - at.0, p.1 - at.1), at: p, moved: false, trail: vec![(self.now, p.0, p.1)] });
                    self.wake_button();
                } else if let Some(r) = win.dom.nodes[n].attr("data-r") {
                    let q = format!("[data-r={r}]");
                    self.slide = Some(q.clone());
                    win.set_focus(n, false);
                    self.slid(&q, p.0, win);
                }
            }
            Event::Up(x, y) => {
                let slid = self.slide.take().is_some();
                let drag = self.drag.take();
                win.point(Some((x, y)));
                win.press(false);
                if slid || drag.is_some_and(|d| self.dropped(d)) { return }
                let n = win.hovered();
                if n != NONE { win.set_focus(n, self.keyboard); self.fire(n, win) }
            }
            Event::Second(..) | Event::Text(_) | Event::KeyUp(_) => {}
            Event::Wheel { x, y, dx, dy } => { win.wheel(x, y, (dx, dy), self.now); }
            Event::Choose(q) => {
                let n = win.find(&q);
                if n == NONE { return }
                if self.tv() { self.keyboard = true; self.focus(n, false, win) }
                self.fire(n, win);
            }
            Event::Key { key, ctrl, shift, repeat } => if !ctrl {
                self.keyboard = true;
                if self.tv() { self.key_tv(key, repeat, win) } else { self.key(key, shift, repeat, win) }
            },
        }
    }

    /// Le pointeur au bord haut ouvre la barre ; parti plus bas, il la referme, jamais si un panneau est ouvert.
    fn near(&mut self, (x, y): (f32, f32), win: &Window) {
        let (w, h) = self.view.size;
        if self.floating() {
            let b = self.view.button_at;
            if (x - b.0 - PT / 2.0).hypot(y - b.1 - PT / 2.0) < 150.0 { self.wake_button() }
            return;
        }
        if y < 60.0 && y >= 0.0 && x < w && y < h { self.view.edge = true; self.later(1600.0, Later::Edge) }
        let at = (0.0..=8.0).contains(&y) && (x - w / 2.0).abs() < (w / 2.0).min(520.0);
        if !at { self.spent = false }
        if at && !self.spent && !self.view.open && self.session.link != Link::Lost && !self.asking() {
            if !self.waits(Later::Opens) { self.later(420.0, Later::Opens) }
        } else if !at {
            self.never(Later::Opens);
        }
        if self.view.open && self.view.pan.is_none() && !self.still {
            if y > 84.0 && !(win.ring() && win.focused() != NONE) { if !self.waits(Later::Closes) { self.later(400.0, Later::Closes) } } else { self.never(Later::Closes) }
        }
    }

    /// Une mesure se lit sous le pointeur.
    fn probe(&mut self, (x, _): (f32, f32), win: &Window) {
        self.view.probe = None;
        let mut n = win.hovered();
        while n != NONE && !win.dom.nodes[n].has_class("ks-tr2") { n = win.dom.nodes[n].parent }
        if n == NONE { return }
        let (Some(r), Some(g)) = (win.rect(n), win.dom.nodes[win.dom.nodes[n].parent].attr("data-g")) else { return };
        let l = self.session.stats.latency.len().max(2) - 1;
        self.view.probe = Some((g == "lat", (((x - r[0]) / r[2]).clamp(0.0, 1.0) * l as f32).round() as usize));
    }

    fn slid(&mut self, q: &str, x: f32, win: &Window) {
        let n = win.find(q);
        let Some(r) = win.rect(n) else { return };
        let g = |a: &str, d: f32| win.dom.nodes[n].attr(a).and_then(|v| v.parse::<f32>().ok()).unwrap_or(d);
        let (max, step) = (g("max", 100.0), g("step", 1.0));
        // Le bouton du curseur garde sa largeur : sa course est plus courte que la piste.
        let part = ((x - r[0] - 9.0) / (r[2] - 18.0).max(1.0)).clamp(0.0, 1.0);
        let v = ((part * max / step).round() * step) as u32;
        self.slide_to(win.dom.nodes[n].attr("data-r").unwrap_or(""), v);
    }
    fn slide_to(&mut self, key: &str, v: u32) {
        let i = &self.session.image;
        let c = match key {
            "debit" => { let b = bitrate_of(v, i.max_bitrate); if b == i.bitrate && i.by_hand { return } Command::Bitrate(b) }
            "nette" => { if v == i.sharpness { return } Command::Sharpness(v) }
            "cvib" => { if self.session.console.as_ref().is_some_and(|c| c.rumble == v) { return } Command::ConsoleRumble(v) }
            "cgach" => { if self.session.console.as_ref().is_some_and(|c| c.triggers == v) { return } Command::ConsoleTriggers(v) }
            _ => return,
        };
        self.send(c);
    }

    fn key(&mut self, k: Key, shift: bool, repeat: bool, win: &mut Window) {
        if k == Key::Escape { self.back(); return }
        if self.answering { return self.answer_toast(match k { Key::Left | Key::Up => -1, Key::Right | Key::Down | Key::Tab => 1, _ => 0 }, matches!(k, Key::Enter | Key::Space) && !repeat, win) }
        let here = win.focused();
        let root = self.root(win);
        if k == Key::Tab {
            let l = win.stops(root);
            if l.is_empty() { return }
            let i = l.iter().position(|n| *n == here);
            let j = match (i, shift) { (Some(i), false) => (i + 1) % l.len(), (Some(i), true) => (i + l.len() - 1) % l.len(), (None, false) => 0, (None, true) => l.len() - 1 };
            win.set_focus(l[j], true);
            win.reveal(l[j], 8.0, 8.0, Some(self.now));
            return;
        }
        if here == NONE { return }
        let (dx, dy) = match k { Key::Left => (-1, 0), Key::Right => (1, 0), Key::Up => (0, -1), Key::Down => (0, 1), _ => (0, 0) };
        match k {
            Key::Enter | Key::Space if !repeat => self.fire(here, win),
            Key::Left | Key::Right | Key::Up | Key::Down => {
                let up = |q: &str| { let mut n = here; while n != NONE { if win.find_in(q, n) == n { return n } n = win.dom.nodes[n].parent } NONE };
                if win.dom.nodes[here].has_class("ks-bouton") { return self.nudge(dx, dy) }
                if let Some(r) = win.dom.nodes[here].attr("data-r").map(String::from) {
                    let up = dx + -dy > 0;
                    let i = &self.session.image;
                    let v = match &*r { "debit" => bitrate_at(if up { (i.bitrate + 5).min(i.max_bitrate) } else { i.bitrate.saturating_sub(5).max(5) }, i.max_bitrate), "nette" => percent_of(i.sharpness, if up { "5" } else { "-5" }), "cvib" | "cgach" => { let c = self.session.console.clone().unwrap_or_default(); percent_of(if r == "cvib" { c.rumble } else { c.triggers }, if up { "10" } else { "-10" }) } _ => return };
                    return self.slide_to(&r, v);
                }
                let group = up("[role=radiogroup]");
                if group != NONE {
                    let l: Vec<Id> = win.all("[role=radio]", group).into_iter().filter(|n| win.dom.nodes[*n].attr("aria-disabled").is_none()).collect();
                    let i = l.iter().position(|n| *n == here).unwrap_or(0);
                    let j = (i as i32 + dx + dy).rem_euclid(l.len().max(1) as i32) as usize;
                    win.set_focus(l[j], true);
                    win.reveal(l[j], 8.0, 8.0, Some(self.now));
                    return self.fire(l[j], win);
                }
                let bar = up(".ks-barre");
                if bar != NONE && (dx != 0 || self.floating()) {
                    let l: Vec<Id> = win.all("button", bar).into_iter().filter(|n| win.dom.nodes[*n].attr("aria-disabled").is_none()).collect();
                    let i = l.iter().position(|n| *n == here).unwrap_or(0);
                    win.set_focus(l[(i as i32 + dx + dy).rem_euclid(l.len() as i32) as usize], true);
                } else if bar != NONE && dy > 0 && self.view.pan.is_some() {
                    self.want = Some((FIRST.into(), true));
                }
            }
            _ => {}
        }
    }

    fn root(&self, win: &Window) -> Id {
        if self.asking() { let n = win.find(".ks-modal"); if n != NONE { return n } }
        0
    }

    // MARK: Télécommande et manette

    fn key_tv(&mut self, k: Key, repeat: bool, win: &mut Window) {
        let d = match k { Key::Left => (-1, 0), Key::Right => (1, 0), Key::Up => (0, -1), Key::Down => (0, 1), _ => (0, 0) };
        match k {
            Key::Escape | Key::Back => { self.back(); }
            _ if self.answering => self.answer_toast(d.0 + d.1, k == Key::Enter && !repeat, win),
            _ if !self.is_open() => if (d != (0, 0) || k == Key::Enter) && self.view.toast.as_ref().is_none_or(|t| t.replies.is_empty()) { self.open(None) } else if d != (0, 0) || k == Key::Enter { self.answer_toast(d.0, k == Key::Enter, win) },
            Key::Enter if !repeat => { let n = win.focused(); if n != NONE { self.fire(n, win) } }
            _ if d != (0, 0) => self.step(d.0, d.1, win),
            _ => {}
        }
    }
    /// Un avis propose de répondre, tout fermé : les flèches vont d'une réponse à l'autre.
    fn answer_toast(&mut self, dx: i32, enter: bool, win: &mut Window) {
        let l = win.all(".ks-avis button", 0);
        let here = l.iter().position(|n| *n == win.focused());
        match here { Some(i) if enter => self.fire(l[i], win), Some(_) if dx == 0 => {} Some(i) => win.set_focus(l[(i as i32 + dx).rem_euclid(l.len() as i32) as usize], true), None => if let Some(n) = l.last() { win.set_focus(*n, true) } }
    }

    /// Ce que le foyer de la télé peut atteindre.
    fn reachable(&self, n: Id, win: &Window) -> bool {
        let mut m = n;
        let asks = self.asking();
        while m != NONE {
            let x = &win.dom.nodes[m];
            if x.has_class("m-fantome") { return false }
            if if asks { x.has_class("ks-modal") } else { x.has_class("ks-barre") || x.has_class("ks-pan") } { return win.dom.nodes[n].tag == "button" }
            m = x.parent;
        }
        false
    }

    /// Le voisin dans cette direction, d'après la place des choses : dans le panneau tant qu'on y est, le long de la barre
    /// sinon.
    fn step(&mut self, dx: i32, dy: i32, win: &mut Window) {
        let here = win.focused();
        let l: Vec<Id> = win.all("button", 0).into_iter().filter(|n| self.reachable(*n, win)).collect();
        if here == NONE || !l.contains(&here) { if let Some(n) = l.first() { self.focus(*n, false, win) } return }
        let within = |n: Id| { let mut m = n; while m != NONE { if win.dom.nodes[m].has_class("ks-pan") { return true } m = win.dom.nodes[m].parent } false };
        let inside = within(here);
        let free = self.asking();
        let Some(c) = win.rect(here) else { return };
        let (mut best, mut d0) = (NONE, 1e9f32);
        for &n in l.iter().filter(|n| **n != here) {
            let p = within(n);
            if !free && (!inside && dx != 0 && p || inside && dx != 0 && !p || !inside && dy > 0) { continue }
            let Some(r) = win.rect(n).filter(|r| r[2] > 0.0) else { continue };
            let (cr, cb, rr, rb) = (c[0] + c[2], c[1] + c[3], r[0] + r[2], r[1] + r[3]);
            let ahead = if dx > 0 { r[0] - cr } else if dx < 0 { c[0] - rr } else if dy > 0 { r[1] - cb } else { c[1] - rb };
            if ahead < -3.0 { continue }
            let aside = if dx != 0 { (r[1] - cb).max(c[1] - rb).max(0.0) } else { (r[0] - cr).max(c[0] - rr).max(0.0) };
            if dx != 0 && aside > 2.0 { continue }
            let slip = if dx != 0 { r[1] + r[3] / 2.0 - c[1] - c[3] / 2.0 } else { r[0] - c[0] };
            let d = ahead + aside * if dy != 0 { 0.6 } else { 3.0 } + slip.abs() * 0.04;
            if d < d0 { (best, d0) = (n, d) }
        }
        let bar = |b: &Board| b.view.pan.map(of_pan);
        if best == NONE { if inside && dy > 0 && let Some(q) = bar(self) { self.view.inside = false; self.want = Some((q, true)) } return }
        self.sound("notch");
        if inside && !within(best) { if let Some(q) = bar(self) { self.view.inside = false; self.want = Some((q, true)) } return }
        self.focus(best, false, win);
    }

    /// Le foyer d'une télé. Sur la barre, il montre le panneau de ce qu'il choisit ; `quiet` : sans rien ouvrir.
    fn focus(&mut self, n: Id, quiet: bool, win: &mut Window) {
        win.set_focus(n, true);
        win.reveal(n, 16.0, 16.0, Some(self.now));
        let mut m = n;
        while m != NONE && !win.dom.nodes[m].has_class("ks-barre") && !win.dom.nodes[m].has_class("ks-pan") { m = win.dom.nodes[m].parent }
        let bar = m != NONE && win.dom.nodes[m].has_class("ks-barre");
        self.view.inside = m != NONE && !bar;
        if !bar || quiet { return }
        let x = &win.dom.nodes[n];
        let pan = x.attr("data-v").filter(|_| x.attr("data-a") == Some("pan") && x.attr("aria-disabled").is_none()).and_then(Pan::of);
        if pan == self.view.pan { return }
        match pan { Some(p) => self.panel(p, false, None), None => { self.leave_panel(); (self.view.pan, self.view.sub) = (None, None) } }
    }

    // MARK: Le bouton flottant

    fn room(&self) -> (f32, f32) {
        ((self.view.size.0 - 2.0 * PM - PT).max(1.0), (self.view.size.1 - 2.0 * PM - PT).max(1.0))
    }
    fn parked(&self) -> (f32, f32) {
        let (w, h) = self.room();
        (PM + self.session.button.0 * w, PM + self.session.button.1 * h)
    }
    fn park(&mut self) {
        self.view.button_at = self.parked();
        self.thrown = None;
    }
    fn wake_button(&mut self) {
        if !self.floating() { return }
        if self.view.button == ButtonLook::Resting { self.view.button = ButtonLook::Awake }
        if !self.still { self.later(2800.0, Later::Rests) }
    }
    fn dragged(&mut self, p: (f32, f32)) {
        let (w, h) = self.view.size;
        let Some(d) = &mut self.drag else { return };
        if !d.moved && (p.0 - d.at.0).hypot(p.1 - d.at.1) < 5.0 { return }
        let first = !std::mem::replace(&mut d.moved, true);
        if d.trail.len() > 5 { d.trail.remove(0); }
        d.trail.push((self.now, p.0, p.1));
        let at = ((p.0 - d.from.0).clamp(4.0, w - PT - 4.0), (p.1 - d.from.1).clamp(4.0, h - PT - 4.0));
        if first && self.view.open { self.close() }
        self.view.button_at = at;
        self.view.button = ButtonLook::Held;
        self.wake_button();
    }
    /// Lâché avec de l'élan, il va plus loin ; il se range contre le bord le plus proche, ou dans le coin s'il est tout près.
    /// Le bouton flottant ou un curseur est tenu : le doigt le déplace au lieu de faire défiler.
    pub fn grabs(&self) -> bool {
        self.drag.is_some() || self.slide.is_some()
    }

    fn dropped(&mut self, d: Drag) -> bool {
        self.view.button = ButtonLook::Awake;
        if !d.moved { return false }
        let (a, z) = (d.trail[0], *d.trail.last().unwrap());
        let dt = (z.0 - a.0).max(16.0) as f32;
        let quick = self.now - z.0 < 80.0;
        let v = if quick { ((z.1 - a.1) / dt, (z.2 - a.2) / dt) } else { (0.0, 0.0) };
        let (w, h) = self.room();
        let (x, y) = ((self.view.button_at.0 - PM + v.0 * 140.0).clamp(0.0, w), (self.view.button_at.1 - PM + v.1 * 140.0).clamp(0.0, h));
        let mut at = (x / w, y / h);
        let edges = [(x, 0, 0.0), (w - x, 0, 1.0), (y, 1, 0.0), (h - y, 1, 1.0)];
        let e = edges.iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        let corner = |v: f32, n: f32| if v * n < 84.0 { 0.0 } else if (1.0 - v) * n < 84.0 { 1.0 } else { v };
        if e.1 == 0 { at = (e.2, corner(at.1, h)) } else { at = (corner(at.0, w), e.2) }
        self.settle_button(at);
        true
    }
    fn settle_button(&mut self, at: (f32, f32)) {
        let from = self.view.button_at;
        self.send(Command::ButtonAt(at.0, at.1));
        let to = self.parked();
        self.thrown = (!self.reduced).then_some(((from.0 - to.0, from.1 - to.1), self.now));
        if self.thrown.is_none() { self.view.button_at = to }
        self.wake_button();
    }
    /// Au clavier : de place en place, coins et milieux des bords.
    fn nudge(&mut self, dx: i32, dy: i32) {
        if self.view.open { self.close() }
        let near = |v: f32| if v < 0.25 { 0.0 } else if v > 0.75 { 1.0 } else { 0.5 };
        let (x, y) = self.session.button;
        let mut a = ((near(x) + dx as f32 * 0.5).clamp(0.0, 1.0), (near(y) + dy as f32 * 0.5).clamp(0.0, 1.0));
        if a == (0.5, 0.5) { if dx != 0 { a.0 += dx as f32 * 0.5 } else { a.1 += dy as f32 * 0.5 } }
        self.settle_button(a);
        self.want = Some((".ks-bouton".into(), true));
    }

    // MARK: L'heure

    pub fn tick(&mut self, now: f64) {
        self.now = now;
        let (mut due, wait): (Vec<_>, Vec<_>) = self.timers.drain(..).partition(|t| t.0 <= now);
        self.timers = wait;
        due.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, l) in due {
            match l {
                Later::ToastEnds => self.hush(),
                Later::ToastGone => self.view.toast = None,
                Later::BarGone => if !self.view.open { self.view.bar = None },
                Later::PanelGone => if self.view.panel.is_some_and(|p| p.2.closing) { self.view.panel = None },
                Later::ModalGone => if !self.asking() { self.view.modal = None },
                Later::SwapOver => self.view.swap = None,
                Later::PageOver => self.view.page = None,
                Later::ToastSwapped => if let Some(t) = &mut self.view.toast { t.swap = None },
                Later::Faded => {
                    let v = &mut self.view;
                    [v.swap.as_mut(), v.page.as_mut(), v.toast.as_mut().and_then(|t| t.swap.as_mut())].into_iter().flatten().for_each(|s| s.old = Html::default());
                }
                Later::Opens => self.open(None),
                Later::Closes => if self.view.pan.is_none() { self.close() },
                Later::Edge => self.view.edge = false,
                Later::Rests => if !self.view.open && self.drag.is_none() { self.view.button = ButtonLook::Resting },
                Later::Combo => { self.formed = true; self.toggle() }
                Later::Say(i, t) => self.say(i, t),
            }
        }
        // Le bouton lancé se range sans rebondir : un ressort amorti.
        if let Some(((dx, dy), t0)) = self.thrown {
            let x = (now - t0) / THROW * 7.2;
            let (z, w) = (0.8f64, 0.6f64);
            let r = if now - t0 >= THROW { 0.0 } else { ((-z * x).exp() * ((w * x).cos() + z / w * (w * x).sin())) as f32 };
            let p = self.parked();
            self.view.button_at = (p.0 + dx * r, p.1 + dy * r);
            if r == 0.0 { self.thrown = None }
        }
    }

    /// La prochaine heure où quelque chose change tout seul.
    pub fn next(&self) -> f64 {
        if self.thrown.is_some() { self.now } else { self.timers.iter().map(|t| t.0).fold(f64::INFINITY, f64::min) }
    }

    // MARK: Mesures

    pub fn html(&self) -> Html {
        vue::session(&self.session, &self.view)
    }

    /// L'écran vient d'être mis en page : la barre se resserre si elle ne tient pas, la colonne et le panneau trouvent leur
    /// place, ce qui a été demandé prend le foyer. Vrai : quelque chose a bougé, il faut recommencer.
    pub fn settle(&mut self, win: &mut Window) -> bool {
        let mut again = false;
        let (w, h) = self.view.size;
        let tv = self.tv();
        let bar = win.find(".ks-barre");
        if bar != NONE && self.view.open {
            let shape = vue::barre::shape(&self.session, tv);
            if shape != self.shape.trim_end_matches('!') { (self.shape, again) = (shape, self.view.tight != 0); self.view.tight = 0 }
            if again { return true }
            if self.floating() {
                again |= self.place_column(bar, win);
            } else {
                let over = if tv { self.view.tight < 2 && win.all(".ks-barre .ks-2>*", 0).into_iter().any(|n| win.overflows(n)) } else { self.view.tight < 3 && win.laid(bar).is_some_and(|r| r[2].round() > w) };
                if over && !self.shape.ends_with('!') { self.view.tight += 1; return true }
                // Mesurée : elle ne bouge plus tant que rien d'autre ne change.
                if !self.shape.ends_with('!') { self.shape.push('!') }
            }
        }
        if let (Some((p, _, m)), true) = (self.view.panel, self.view.open) && !m.closing {
            again |= self.place_panel(p, bar, win, (w, h));
        }
        if tv && self.asking() {
            // La liste des raccourcis se partage en deux colonnes de hauteurs proches.
            let l: Vec<f32> = win.all(".ks-racc section", 0).into_iter().filter_map(|n| win.laid(n)).map(|r| r[3]).collect();
            if let [a, _, c] = l[..] { again |= std::mem::replace(&mut self.view.first_long, a <= c + 0.5) != self.view.first_long }
        }
        if again { return true }
        if let Some((q, up)) = self.reveal.take() { let mut n = win.find(q); while !up.is_empty() && n != NONE && win.find_in(up, n) != n { n = win.dom.nodes[n].parent } if n != NONE { win.reveal(n, 8.0, 20.0, (!self.still && !self.reduced).then_some(self.now)); } }
        if let Some((q, quiet)) = self.want.take() {
            if q.is_empty() { win.set_focus(NONE, false); return true }
            if let Some(n) = q.lines().find_map(|q| win.all(q, 0).into_iter().find(|n| !self.ghosted(*n, win))) {
                if tv { self.focus(n, quiet, win) } else { win.set_focus(n, self.keyboard) }
                return true;
            }
        }
        false
    }

    fn ghosted(&self, mut n: Id, win: &Window) -> bool {
        while n != NONE { if win.dom.nodes[n].has_class("m-fantome") { return true } n = win.dom.nodes[n].parent }
        false
    }

    /// La colonne s'ouvre du côté libre : à côté si le bouton tient un bord gauche ou droit, dessous ou dessus sinon.
    fn place_column(&mut self, bar: Id, win: &Window) -> bool {
        let Some(r) = win.laid(bar) else { return false };
        let ((sw, sh), (w, h)) = (self.view.size, (r[2].round(), r[3].round()));
        let ((x, y), (px, py)) = (self.parked(), self.session.button);
        let (x, y) = (x.round(), y.round());
        const PANEL: f32 = 28.0 * 15.0 + 8.0 + 12.0;
        let below = py < 0.5;
        let side = px < 0.02 || px > 0.98;
        let (l, t) = if !side && h <= if below { sh - y - PT - 8.0 } else { y - 8.0 } - 12.0 {
            let l = x + PT / 2.0 - w / 2.0;
            (if x + PT / 2.0 < sw / 2.0 { l.min(sw - w - PANEL) } else { l.max(PANEL) }, if below { y + PT + 8.0 } else { y - h - 8.0 })
        } else {
            let right = px < 0.02 || !side && x < sw / 2.0;
            (if right { x + PT + 8.0 } else { x - w - 8.0 }, if py > 0.5 { y + PT - h } else { y })
        };
        let at = (bound(l, 12.0, sw - w - 12.0), bound(t, 12.0, (sh - h - 12.0).max(12.0)));
        std::mem::replace(&mut self.view.column_at, at) != at
    }

    /// Le panneau se tient sous son bouton, sans sortir de l'image.
    fn place_panel(&mut self, p: Pan, bar: Id, win: &Window, (w, h): (f32, f32)) -> bool {
        let pan = win.find(".ks-pan");
        let b = of_pan(p).lines().map(|q| win.find(q)).find(|n| *n != NONE).unwrap_or(NONE);
        let (Some(n), Some(b), Some(c)) = (win.laid(pan), win.laid(b), win.laid(bar)) else { return false };
        let (pw, ph) = (n[2].round(), n[3].round());
        let m = if self.tv() { 64.0 } else { 12.0 };
        let at = if self.floating() {
            let (l, cw) = (self.view.column_at.0, c[2].round());
            let free = w - l - cw - 8.0 - m;
            let x = if free >= pw || free >= l - 8.0 - m { l + cw + 8.0 } else { l - pw - 8.0 };
            let y = (b[1] - c[1]).round() + self.view.column_at.1 - win.scrolled_down(bar);
            (bound(x, m, (w - pw - m).max(m)), Some(bound((y - 10.0).max(self.view.column_at.1), m, (h - ph - m).max(m))))
        } else {
            // Comme les maquettes : la barre du bureau compte depuis le milieu de l'image, sans son recul de moitié.
            let middle = b[2].round() / 2.0 + (b[0] - c[0]).round() + c[0].round();
            let x = if self.tv() && p == Pan::Image { w - pw - m } else { middle - pw / 2.0 };
            (bound(x, m, (w - pw - m).max(m)), None)
        };
        self.view.panel_at.replace(at) != Some(at)
    }
}

const FIRST: &str = ".ks-pan .ks-corps [aria-checked=true],.ks-pan .ks-corps button,.ks-pan .ks-corps input";
const PAGE: &str = ".ks-pan .ks-pg button";

fn of_pan(p: Pan) -> String {
    format!(".ks-barre [data-a=pan][data-v={}]\n.ks-barre .ks-fin", p.name())
}
fn bound(v: f32, a: f32, b: f32) -> f32 {
    v.min(b).max(a)
}
fn plain(icon: &'static str, text: String) -> Toast {
    Toast { icon, title: String::new(), text, combo: None, replies: Vec::new(), tone: Tone::Plain, place: "", motion: Move::default(), swap: None }
}
/// Un avis à composer : son dessin et son texte.
pub fn note(icon: &'static str, text: String) -> Toast {
    plain(icon, text)
}
pub fn reply(text: &str, act: &'static str, main: bool) -> Reply {
    Reply { text: text.into(), act, value: String::new(), main }
}

/// Un appareil de la personne.
pub fn device(id: &str, name: &str, kind: &'static str) -> Apparatus {
    Apparatus { id: id.into(), name: name.into(), kind, busy: false }
}
