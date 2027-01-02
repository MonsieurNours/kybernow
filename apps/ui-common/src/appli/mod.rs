//! L'app à l'écran, commune à Linux et LG : ce qui est montré, ce que chaque geste change, et ce qui est demandé à la
//! couche appareil ([`Order`]). Elle ne connaît ni le réseau, ni SDL : l'app remplit [`World`], joue les ordres, et rend
//! compte ([`Ui::stage`], [`Ui::first_image`], [`Ui::answered`]…). La vitrine et les essais jouent les mêmes gestes.

pub mod bloc;
pub mod boitier;
mod clavier;
mod consoles;
mod en_plus;
pub use en_plus::NearSeen;
#[cfg(test)]
mod essais;
#[cfg(test)]
mod essais_pret;
#[cfg(test)]
mod essais_session;
mod manettes;
mod parcours;
mod pret;
mod recherche;
pub mod session;
mod reglages;
mod reglages_salon;
mod reglages_tele;

pub use consoles::{At as ConsoleAt, ConsoleAsk, ConsolePage};
pub use manettes::Pads;
pub use parcours::Journey;
pub use pret::{LoanAsk, LoanPage};
pub use recherche::{Found, Pal};
pub use session::Board;
pub use reglages::{Change, Page, Value};

use crate::cristal::{Frame, Html, Id, NONE, Window};
use crate::html;
use crate::textes::{tx, txv};
use crate::vues::accueil::{self as vue, All, Banner, Command, Computer, Home, Layer, Menu, Role, Shelf, State, Title};
use crate::vues::avis::{Notice, notice};
use crate::vues::manette::{self, Pad};
use crate::vues::parcours::{Form, View};
use crate::vues::reglages::{AppSettings, ComputerSettings};
use crate::vues::boitier::Keyboard;
use crate::vues::reglages_salon::Handheld;
use crate::vues::{self, Place, Stage, Tint};
use kybernow_rules::block::Block;
use kybernow_rules::steps::{Route, Stage as Step, Steps};

/// Où en est un réveil demandé d'ici.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Wake {
    #[default]
    None,
    Asked,
    Silent,
}

/// Un titre et d'où il vient.
#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub title: Title,
    /// La clé de son origine : `steam`, `epic`, `app`…
    pub source: String,
    /// Sa grande image.
    pub big: Option<String>,
    /// Déjà ouvert d'ici.
    pub opened: bool,
    /// Sa place sans les favoris : du plus récent au plus ancien.
    pub rank: usize,
}

#[derive(Clone, Debug, Default)]
pub enum Titles {
    #[default]
    Hidden,
    Reading,
    Empty,
    /// Le premier est celui que l'on reprend s'il a déjà été ouvert ; puis les favoris, puis les récents.
    Ready(Vec<Entry>),
}

/// Un ordinateur connu.
#[derive(Clone, Debug, Default)]
pub struct Machine {
    pub id: String,
    pub name: String,
    pub os: String,
    pub display: String,
    /// La phrase sous le nom, quand il est prêté ou partagé.
    pub note: String,
    pub tint: Tint,
    pub state: State,
    pub role: Role,
    pub list: usize,
    pub profile: Option<usize>,
    /// Sa vignette, et la dernière image vue.
    pub thumb: Option<String>,
    pub picture: Option<String>,
    /// L'ordinateur qui peut l'allumer, s'il y en a un.
    pub waker: Option<String>,
    pub titles: Titles,
    /// Ses titres se regardent, sans s'ouvrir : la phrase qui le dit (« {nom} vous montre ses jeux et ses apps. »).
    pub looks: Option<String>,
    /// À la place de son nom, et de sa ligne : il revient d'un prêt (« L'ordinateur est à vous »), sa rangée dessous.
    pub said: Option<(String, String)>,
    /// À la place de ce que l'état propose d'habitude.
    pub commands: Vec<Command>,
    /// Avec ces commandes, les profils restent.
    pub keeps_profiles: bool,
    /// Pas encore à soi : sa tuile n'ouvre pas l'accueil de l'ordinateur mais une page (`ouvrir`).
    pub door: bool,
    /// Ce qui ne va pas, et que l'on peut régler : la phrase s'ouvre.
    pub problem: Option<String>,
    pub banner: Option<Banner>,
    /// Une console : sa stèle au lieu du bloc.
    pub console: bool,
    /// Il prend cet appareil comme écran (docs/ecran-en-plus.md), maintenant.
    pub takes_display: bool,
}

impl Machine {
    /// Ses titres se regardent sans s'ouvrir, et pourquoi : montrés à un invité, ou l'ordinateur est prêté.
    pub(super) fn locked(&self) -> Option<String> {
        self.looks.clone().or_else(|| matches!(self.state, State::Lent(_)).then(|| tx("link.titles.prete").to_string()))
    }
    fn off(&self, w: Wake) -> bool {
        self.state.dark() || w != Wake::None
    }
    fn seen(&self, w: Wake) -> State {
        match w {
            Wake::None => self.state.clone(),
            Wake::Asked => State::Waking(self.waker.clone()),
            Wake::Silent => State::Silent(self.waker.clone()),
        }
    }
    fn card(&self) -> Computer {
        Computer { id: self.id.clone(), name: self.name.clone(), os: self.os.clone(), display: self.display.clone(), tint: self.tint, state: self.state.clone(), picture: self.thumb.clone() }
    }
    /// « Se connecter » lui convient : ni un voisin à ajouter, ni une console, ni un ordinateur à emprunter ou en session.
    fn connects(&self) -> bool {
        !self.door && (self.commands.is_empty() || self.commands.iter().any(|c| c.act == "connecter"))
    }
    pub fn entries(&self) -> &[Entry] {
        if let Titles::Ready(l) = &self.titles { l } else { &[] }
    }
    fn only_apps(&self) -> bool {
        kybernow_rules::titles::only_apps(self.entries().iter().map(|e| !e.title.app))
    }
}

/// Ce que l'app sait. L'accueil n'en montre jamais plus.
#[derive(Clone, Debug, Default)]
pub struct World {
    pub machines: Vec<Machine>,
    pub lists: Vec<String>,
    /// Une console PlayStation : nom, état, image.
    pub console: Option<(String, String, Option<String>)>,
    /// Toutes les consoles, leurs comptes, et les appareils qui attendent un envoi.
    pub playstation: crate::vues::consoles::Consoles,
    /// Le compte : nom, adresse.
    pub account: Option<(String, String)>,
    /// Les autres comptes de cet appareil, après le premier : nom et adresse, ou relais.
    pub more_accounts: Vec<(String, String)>,
    /// Les derniers choix de la recherche.
    pub recent: Vec<String>,
    /// Une version de l'app est prête.
    pub update: Option<String>,
    /// La carte du compte, tant qu'on ne l'a pas fermée.
    pub card: bool,
    /// Un avis attend une réponse ([`Order::Notice`]).
    pub notice: Option<Notice>,
    /// La variante de l'accueil des maquettes de bandeaux (vitrine).
    pub plain: bool,
    /// Les réglages que l'app sait ouvrir : page (`computer`, `settings`), rubrique, nom.
    pub settings: Vec<(&'static str, &'static str, &'static str)>,
    /// Les réglages de chaque ordinateur, par son identifiant, et ceux de l'app. Une page absente s'ouvre ailleurs
    /// ([`Order::Page`]).
    pub sheets: Vec<(String, ComputerSettings)>,
    pub app: AppSettings,
    /// Les réglages propres à une console portable.
    pub handheld: Handheld,
    /// Les manettes allumées, à leur place de joueur (quatre au plus).
    pub pads: Vec<Option<crate::vues::manettes::Pad>>,
}

impl World {
    /// Un nom dont aucune lettre ne peut se montrer ici (un émoji seul, une écriture sans police) laisserait un vide :
    /// « Ordinateur 2 », « Jeu 5 » se lisent, et se distinguent.
    fn legible(&mut self) {
        use crate::i18n::tr;
        let name = |n: &mut String, other: &str, rank: usize| if !crate::cristal::readable(n) { *n = format!("{other} {}", rank + 1) };
        for (i, m) in self.machines.iter_mut().enumerate() {
            name(&mut m.name, if m.console { "Console" } else { tr("Ordinateur", "Computer") }, i);
            if let Titles::Ready(l) = &mut m.titles {
                for (i, e) in l.iter_mut().enumerate() { name(&mut e.title.name, if e.title.app { tr("Application", "App") } else { tr("Jeu", "Game") }, i) }
            }
        }
        for (i, a) in self.account.iter_mut().chain(&mut self.more_accounts).enumerate() {
            if !crate::cristal::readable(&a.0) { a.0 = if a.1.is_empty() { format!("{} {}", tr("Compte", "Account"), i + 1) } else { a.1.clone() } }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Home,
    Connecting,
    Session,
    /// Cet appareil est un écran de l'ordinateur.
    Display,
    /// Un parcours : ajout, échec, fin d'un partage, compte.
    Journey,
    /// La page d'une console.
    Console,
    /// Un moment du prêt, chez l'ami ou chez l'hôte.
    Lend,
    /// Une page de réglages.
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Enter,
    Escape,
    Tab,
    Back,
    Delete,
    Space,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Char(char),
}

/// Un geste. Places en pixels réels.
#[derive(Clone, Debug)]
pub enum Event {
    Move(f32, f32),
    Leave,
    Down(f32, f32),
    Up(f32, f32),
    /// Clic droit, ou appui long du doigt.
    Second(f32, f32),
    Wheel { x: f32, y: f32, dx: f32, dy: f32 },
    /// Un doigt : posé, il glisse et fait défiler, ou il touche et choisit ; tenu sur un titre, il le met en favori.
    Finger(Touch, f32, f32),
    /// `ctrl`, `shift` ; `repeat` : la touche est tenue.
    Key { key: Key, ctrl: bool, shift: bool, repeat: bool },
    KeyUp(Key),
    Text(String),
    /// L'élément que vise ce sélecteur est validé, sans pointeur (lecteur d'écran, essais).
    Choose(String),
}

/// Assez de titres pour remplir l'écran, et pas plus d'une image à la fois.
/// Un titre demandé sur un ordinateur éteint s'ouvre au réveil, pas plus tard que cela.
const PLANNED: f64 = 120_000.0;
const PIECE: usize = 60;

/// Un glissement en cours sur l'accueil d'une télé ou d'une console.
#[derive(Clone, Debug)]
struct Slide {
    row: bool,
    /// Où il a commencé, en hauteur ; la dernière fois qu'il a bougé ; sa vitesse, en points par milliseconde.
    y: f32,
    at: f64,
    speed: f32,
    up: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    Down,
    Move,
    Up,
    /// Le système reprend le geste.
    Lost,
}

/// De combien un doigt bouge avant de faire défiler, en points.
const SLIP: f32 = 12.0;

/// Ce que l'écran demande à l'app.
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// KyberNow Link OS : ce qui se choisit au premier réglage et dans les réglages du boîtier. `value` : `+` ou `-` pour une
    /// valeur, le texte tapé pour un clavier.
    Case { act: String, value: String },
    Connect { machine: String, title: Option<String> },
    /// Réveillé, un titre l'attend : a-t-il été prêté entre-temps ? La réponse : [`Ui::reread`].
    Reread { machine: String },
    Cancel,
    Wake { machine: String },
    StopWaking,
    Profile { machine: String, profile: usize },
    Favourite { machine: String, title: String, on: bool },
    TakeBack { machine: String },
    /// La réponse à un avis : `compte`, `creer`, `majforce`, `majtout`, `majun` (et l'ordinateur), `ferme`, ou une commande de
    /// [`Notice::Question`].
    Notice { act: String, value: String },
    /// Les commandes de la fenêtre : `reduire`, `agrandir`, `fermerfen`.
    Window(String),
    /// Un autre ordinateur est montré.
    Shown { machine: String },
    /// Une commande de [`Machine::commands`] ou de son bandeau, ou `probleme`.
    Command { machine: String, act: String },
    GiveBack { machine: String },
    /// Devenir l'écran d'un ordinateur ; ne plus l'être.
    BecomeDisplay { machine: String, right: bool },
    StopDisplay,
    /// Retour à l'accueil d'une télé ou d'une console portable, plus rien à remonter : quitter l'app.
    Leave,
    /// Répondre à une demande.
    /// Une demande lue, par son numéro, et sa réponse.
    Answer(String, crate::near::Reply),
    /// Une page d'une autre partie de l'app : `reglages`, `ordinateur`, `ajouter`, `rejoindre`, `compte`, `console`…
    Page { name: &'static str, value: String },
    /// Se déconnecter du compte à ce rang.
    SignOut(usize),
    /// Dans un parcours : la commande choisie et sa valeur.
    Step { act: String, value: String },
    /// Dans un parcours : ce champ vient de changer ([`Journey::form`]).
    Typed(&'static str),
    Console(ConsoleAsk),
    Lend(LoanAsk),
    Recent(Vec<String>),
    /// Une commande de la session en cours.
    Session(session::Command),
    /// Une sélection bouge : le bruit bref de l'app.
    Sound(&'static str),
    /// Dans les réglages : ce qui change, ou ce qui est demandé.
    Settings(Change),
    /// Ce qui a été tapé au clavier à l'écran.
    Keys { what: &'static str, text: String },
    /// Dans la page des manettes, du HDR et du test.
    Pads(Pads),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Account,
    Add,
    All,
    Search,
    AsDisplay,
    Request,
    /// Le clavier à l'écran d'une console portable.
    Keys,
    Notice,
    /// Associer une console, ses comptes, envoyer, recevoir.
    Sheet,
    /// Le compte de la partie.
    Player,
}

/// Une surface ouverte.
#[derive(Clone, Debug)]
struct Open {
    kind: Kind,
    since: f64,
    /// Fermée depuis : elle finit son mouvement.
    closing: Option<f64>,
    /// La commande dont elle naît.
    from: &'static str,
}

#[derive(Clone, Debug)]
struct Toast {
    icon: &'static str,
    text: String,
    since: f64,
    closing: Option<f64>,
}

/// Une demande d'un autre appareil.
#[derive(Clone, Debug)]
pub struct Ask {
    /// Le numéro de la demande : la réponse ne vaut que pour elle.
    pub id: String,
    pub display: bool,
    pub computer: String,
    pub from: String,
    /// Une vraie demande : sa place, ses mots, et ce qu'il lui reste ; `None` dans la vitrine.
    pub told: Option<(bool, [String; 3], u32)>,
    /// Ce qui s'arrêtera si elle est acceptée.
    pub stops: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
enum Later {
    ToastEnds,
    /// L'écran se regarde de nouveau : quelque chose y paraît avec le temps.
    Look,
    /// L'app s'est ouverte : le trait se repose.
    Dawn,
    Launch(String),
    Say(&'static str, String),
    Countdown,
    Backdrop(String),
    /// L'image de l'emprunt prend l'écran.
    Session,
    /// L'Entrée tapée trop tôt dans la recherche.
    Chosen,
}

/// À l'ouverture, l'interface paraît quand le trait a fini de passer.
const DAWN: f64 = 330.0;
/// La place du bloc quand « Se connecter » a le foyer : l'image du système l'y montre déjà, rien ne bouge.
const TV_SPOT: kybernow_rules::block::Place = kybernow_rules::block::Place { x: 384.0, y: 322.0, side: 457.6 };

/// La jaquette d'un titre, en vol vers le cristal.
#[derive(Clone, Debug)]
struct Flight {
    cover: String,
    from: [f32; 4],
    /// Centre et côté.
    to: [f32; 3],
    since: f64,
    /// Annulée en plein vol, elle s'efface où elle est.
    dropped: Option<f64>,
}

const FLIGHT: f64 = 430.0;
const LANDED: f64 = 220.0;

/// Une demande arrive sans prévenir : un appui déjà parti ne l'accepte pas.
const ASK_GUARD: f64 = 700.0;
const ASK_SECONDS: u32 = 60;
const TOAST: f64 = 3400.0;
const HOLD: f64 = 560.0;
const CLOSING: f64 = 170.0;

pub struct Ui {
    pub place: Place,
    pub dark: bool,
    pub reduced: bool,
    /// La manette en main : ses boutons s'annoncent en bas. Sans elle, une télécommande.
    pub pad: Option<Pad>,
    /// KyberNow Link OS : l'appareil entier est à l'app, il se règle et se met en veille d'ici.
    pub os: bool,
    /// Un appareil modeste (Raspberry Pi, télé LG) : les dessins des réglages ne bougent pas.
    pub small: bool,
    /// L'app s'ouvre : `Some(None)`, le bloc éteint attend d'être prêt ; `Some(Some(t))`, il s'allume depuis `t`.
    dawn: Option<Option<f64>>,
    /// Le clavier à l'écran, ouvert pour un champ.
    typing: Option<clavier::Typing>,
    /// KyberNow Link OS a l'écran : démarrage, premier réglage, réglages du boîtier.
    pub case: Option<boitier::Case>,
    /// La taille de l'écran, en points.
    pub size: (f32, f32),
    /// Pixels réels par point.
    pub scale: f64,
    pub world: World,
    pub mode: Mode,
    pub orders: Vec<Order>,
    /// L'ordinateur montré, et le dernier de chaque liste.
    at: usize,
    last: Vec<usize>,
    wake: Wake,
    planned: Option<String>,
    planned_at: f64,
    /// Le titre qui attend que son ordinateur soit relu.
    reading: Option<(String, String)>,
    /// L'ordinateur montré est-il prêté ; rendu, depuis quand : « Reprendre » laisse sa place à « Se connecter ».
    lent: (String, bool),
    back_since: f64,
    suspended: bool,
    over_since: f64,
    /// Les titres montrés, dans l'ordre, et depuis quand : un appui parti avant n'en ouvre aucun.
    titles_seen: (Vec<String>, f64),
    /// De même pour ce que montre « Tout voir » : l'origine et la recherche changent ce qui est sous le doigt.
    all_seen: (Vec<String>, f64),
    /// Le titre que l'on ouvre.
    title: Option<String>,
    /// Le nom de ce que l'on joint, quand ce n'est pas l'ordinateur montré.
    called: Option<String>,
    steps: Steps,
    step: usize,
    slow: bool,
    restarting: bool,
    layers: Vec<Open>,
    toast: Option<Toast>,
    query: String,
    source: String,
    pal: Pal,
    display: (String, bool),
    /// L'écran de quel ordinateur, et de quel côté.
    screen_of: Option<(String, bool)>,
    screen_since: f64,
    /// L'image est là depuis.
    screen_from: f64,
    /// Le pointeur est sur les mots ; un doigt tire depuis le bord haut ; l'écran se retire, et pourquoi.
    screen_over: bool,
    screen_pull: Option<f32>,
    screen_leaves: Option<String>,
    /// Le bloc se referme : à la fin, l'ordinateur montré reprend sa place, et un mot le dit.
    landing: Option<String>,
    ask: Option<Ask>,
    ask_since: f64,
    ask_left: u32,
    pub block: Block,
    /// L'image derrière le bloc : l'app la charge quand ce nom change.
    pub backdrop: Option<String>,
    grown: Option<([f32; 4], String, f64)>,
    /// Où était la jaquette que l'on vient de choisir.
    taken: Option<[f32; 4]>,
    flight: Option<Flight>,
    timers: Vec<(f64, Later)>,
    /// Le contenu d'avant, qui s'efface.
    ghost: Option<(Html, f64)>,
    /// Le contenu entre en cascade depuis.
    entered: Option<f64>,
    body: Html,
    journey: Option<Journey>,
    ps: ConsolePage,
    loan: Option<LoanPage>,
    /// Les commandes de la session, dès que l'app en donne l'état.
    pub board: Option<Board>,
    /// La manette choisit la réponse d'un avis du prêt posé sur la session.
    loan_held: bool,
    /// Ce qui est dessiné sous elles (vitrine : l'image de l'ordinateur).
    pub under: Html,
    pages: Option<reglages::Pages>,
    tele: Option<reglages_tele::TvPages>,
    pads: Option<manettes::PadPage>,
    salon: Option<reglages_salon::SalonPages>,
    /// La page de droite doit revenir en haut.
    salon_top: bool,
    keys: Option<Keyboard>,
    /// Un parcours change de vue depuis ; vrai : en revenant en arrière.
    passing: Option<(f64, bool)>,
    want: Option<String>,
    /// La réponse choisie au clavier doit se voir.
    show_choice: bool,
    keyboard: bool,
    /// La dernière touche vient d'une manette ou d'une télécommande ; l'app le dit.
    pub remote: bool,
    /// Télé : l'élément choisi, celui de la rangée des titres, le glissement de la rangée, la page descendue.
    focus: String,
    layer_focus: String,
    last_ask: Option<Ask>,
    last_notice: Option<Notice>,
    in_row: Option<String>,
    shift: f32,
    /// La rangée des autres ordinateurs.
    aside: f32,
    /// Un glissement sur l'accueil d'une télé ou d'une console : dans la longueur d'une rangée ou non, la vitesse, le chemin
    /// fait vers le haut.
    slide: Option<Slide>,
    /// « Tout voir » arrive par morceaux : combien de titres sont là, et pour quelle recherche.
    poured: usize,
    pour: String,
    low: bool,
    /// Le bloc est fermé, à sa place.
    closed: bool,
    held: Option<(String, f64)>,
    /// L'action sous le doigt ou la souris quand l'appui a commencé.
    pressed: Option<(String, String)>,
    /// Où est le doigt, et s'il a déjà glissé.
    finger: Option<((f32, f32), bool)>,
    /// L'ordinateur que la page montre, et la liste dont elle a tiré les autres.
    drawn: Option<(String, Vec<String>)>,
    now: f64,
}

/// Où est la jaquette d'un titre à l'écran.
fn cover_of(win: &Window, n: Id) -> Option<[f32; 4]> {
    win.all(".jq", n).first().and_then(|j| win.rect(*j))
}

fn m_titles(m: &Machine) -> bool {
    matches!(m.titles, Titles::Hidden)
}

impl Ui {
    pub fn new(place: Place, size: (f32, f32), mut world: World) -> Ui {
        world.legible();
        let lists = world.lists.len().max(1);
        let mut u = Ui {
            place,
            dark: true,
            reduced: false,
            pad: (place == Place::Deck).then_some(Pad::Deck),
            os: false,
            small: false,
            case: None,
            dawn: None,
            typing: None,
            scale: 1.0,
            size,
            world,
            mode: Mode::Home,
            orders: Vec::new(),
            at: 0,
            last: vec![0; lists],
            wake: Wake::None,
            planned: None,
            planned_at: 0.0,
            reading: None,
            lent: (String::new(), false),
            back_since: f64::NEG_INFINITY,
            suspended: false,
            over_since: f64::NEG_INFINITY,
            titles_seen: (Vec::new(), f64::NEG_INFINITY),
            all_seen: (Vec::new(), f64::NEG_INFINITY),
            title: None,
            called: None,
            steps: Steps::new(Route::Computer, false),
            step: 0,
            slow: false,
            restarting: false,
            layers: Vec::new(),
            toast: None,
            query: String::new(),
            source: "tout".into(),
            pal: Pal::default(),
            display: (String::new(), true),
            screen_of: None,
            screen_since: 0.0,
            screen_from: 0.0,
            screen_over: false,
            screen_pull: None,
            screen_leaves: None,
            landing: None,
            ask: None,
            ask_since: 0.0,
            ask_left: ASK_SECONDS,
            block: bloc::new(place, size),
            backdrop: None,
            grown: None,
            taken: None,
            flight: None,
            timers: Vec::new(),
            ghost: None,
            entered: None,
            body: Html::default(),
            journey: None,
            ps: ConsolePage::default(),
            loan: None,
            board: None,
            loan_held: false,
            under: Html::default(),
            pages: None,
            tele: None,
            pads: None,
            salon: None,
            salon_top: false,
            keys: None,
            passing: None,
            want: None,
            show_choice: false,
            keyboard: true,
            remote: place != Place::Desk,
            focus: "connect".into(),
            layer_focus: String::new(),
            last_ask: None,
            last_notice: None,
            in_row: None,
            shift: 0.0,
            aside: 0.0,
            slide: None,
            poured: PIECE,
            pour: String::new(),
            low: false,
            closed: true,
            held: None,
            pressed: None,
            finger: None,
            drawn: None,
            now: 0.0,
        };
        u.block.set_dark(true);
        for i in (0..u.world.machines.len()).rev() {
            let l = u.world.machines[i].list;
            if let Some(x) = u.last.get_mut(l) { *x = i }
        }
        u.settle();
        u
    }

    /// L'app s'ouvre sur cet ordinateur.
    pub fn starting_at(place: Place, size: (f32, f32), world: World, at: usize) -> Ui {
        let mut u = Ui::new(place, size, world);
        u.at = at;
        u.settle();
        let home = bloc::home(place, size, u.wide());
        u.block.set_place(if u.desk() { home } else { bloc::near(home, true, false) });
        u
    }

    /// La fenêtre a changé de taille (en points).
    pub fn resize(&mut self, size: (f32, f32), k: f32) {
        self.scale = k as f64;
        self.block.set_surface(size.0 as f64, size.1 as f64, k as f64);
        if self.mode == Mode::Settings { self.settings_place() }
        if self.size == size { return }
        self.size = size;
        if let Some(b) = &mut self.board { b.resize(size) }
        if self.mode == Mode::Journey { self.light(false) } else if self.on_console() { self.block.set_place(self.stele()) } else if self.mode == Mode::Lend { self.block.set_place(self.loan_place()) } else if self.mode == Mode::Settings { self.settings_place() } else {
            let home = bloc::home(self.place, size, self.wide());
            let at = if self.desk() { home } else { bloc::near(home, self.focus == "connect", self.low) };
            self.block.land(at);
            self.block.set_place(at);
        }
    }

    /// Le thème : l'interface et le bloc en changent ensemble. Ailleurs qu'au bureau, toujours sombre.
    pub fn set_dark(&mut self, dark: bool) {
        let dark = dark || !self.desk();
        if self.dark != dark {
            self.dark = dark;
            self.block.set_dark(dark);
        }
    }

    /// Ce que l'app sait a changé. L'ordinateur montré le reste, même si la liste bouge.
    pub fn set_world(&mut self, world: World) {
        let before = self.machine().clone();
        self.world = world;
        self.world.legible();
        vues::dispo::becomes_display(self.world.machines.iter().any(|m| m.takes_display));
        match (&self.world.notice, self.is_open(Kind::Notice)) {
            (Some(n), open) => {
                let careful = matches!(n, Notice::Question { careful: true, .. } | Notice::Busy { .. });
                self.last_notice = Some(n.clone());
                if !open {
                    self.open(Kind::Notice, "");
                    self.want = Some(format!("{}.q-dia .pr:not([disabled])\n.q-dia button", if careful { ".q-dia [data-id=ferme]\n.q-dia [data-a=ferme]\n" } else { "" }));
                }
            }
            (None, true) => self.close(Kind::Notice),
            _ => {}
        }
        self.at = self.world.machines.iter().position(|m| m.id == before.id).unwrap_or(0);
        if self.is_open(Kind::Search) { self.look_again() }
        let lists = self.world.lists.len().max(1);
        if self.last.len() != lists { self.last = vec![self.at; lists] }
        for l in 0..lists {
            // Le dernier ordinateur choisi d'une liste a pu partir, ou changer de place.
            if self.world.machines.get(self.last[l]).is_none_or(|m| m.list != l) { self.last[l] = self.world.machines.iter().position(|m| m.list == l).unwrap_or(0) }
        }
        let other = self.machine().id != before.id;
        // Il a fini par répondre, longtemps après « Toujours pas de réponse ».
        if self.wake == Wake::Silent && !self.machine().state.dark() { self.wake = Wake::None }
        if other { (self.wake, self.planned, self.entered) = (Wake::None, None, Some(self.now)) }
        // La console montrée est partie, ou s'est éteinte, ou réveillée.
        if self.mode == Mode::Console { if self.console().is_none() { self.go_home() } else { self.settle_console(false) } }
        let m = self.machine();
        if self.mode == Mode::Home && (other || m.tint != before.tint || m.state.dark() != before.state.dark() || m.picture != before.picture || m.console != before.console) { self.settle() }
        if self.mode == Mode::Home && m_titles(&before) != self.wide() { self.block.move_to(bloc::home(self.place, self.size, self.wide()), 480.0) }
    }

    /// Montre cet ordinateur sans geste : choisi ailleurs, ou au retour d'une session.
    pub fn select(&mut self, id: &str) {
        if self.machine().id != id && let Some(i) = self.world.machines.iter().position(|m| m.id == id) { self.at = i; self.settle() }
    }

    /// Le réveil est demandé, et l'app attend encore la réponse.
    pub fn waking(&self) -> Option<&str> {
        (self.wake == Wake::Asked).then(|| self.machine().id.as_str())
    }

    /// Une connexion lancée ailleurs que sur cet écran : un lien, un raccourci, « Réessayer ».
    pub fn connecting(&mut self, id: &str, title: Option<String>) {
        self.select(id);
        if let Some(b) = self.machine().picture.clone() { self.backdrop = Some(b) }
        (self.journey, self.loan, self.ps.playing) = (None, None, false);
        self.title = title;
        self.start_steps();
    }

    /// La même, vers un ordinateur que l'accueil ne connaît pas toujours : un partage, un prêt.
    pub fn connecting_as(&mut self, id: &str, name: &str) {
        self.connecting(id, None);
        self.called = (self.machine().id != id).then(|| name.to_string());
    }

    /// La connexion n'aura pas lieu, ou un échec a été lu : l'accueil revient.
    pub fn go_home(&mut self) {
        self.board = None;
        if self.mode == Mode::Home { return }
        if let Some(f) = &mut self.flight { f.dropped = Some(self.now) }
        self.timers.retain(|t| !matches!(t.1, Later::Backdrop(_)));
        (self.journey, self.title, self.screen_of, self.called, self.loan) = (None, None, None, None, None);
        self.stop_listening();
        self.ps = ConsolePage::default();
        self.mode = Mode::Home;
        self.settle();
        self.block.set_behind(1.0, 480.0);
        self.block.close(Some(bloc::home(self.place, self.size, self.wide())));
        self.want = Some(self.main().into());
    }

    /// L'app s'ouvre : le bloc est à sa place, éteint, comme dans l'image du système ; tout s'allume quand il est prêt
    /// ([`Ui::ready`]).
    pub fn dawn(&mut self) {
        if self.reduced || self.mode != Mode::Home { return }
        self.dawn = Some(None);
        self.block.lean_to(0.0, 0.0, false);
        self.block.set_place(self.dawn_place());
        self.block.set_life(0.0, 0.0);
        self.block.set_behind(0.0, 0.0);
    }

    /// Le bloc peut se dessiner.
    pub fn ready(&mut self) {
        if self.dawn != Some(None) { return }
        self.dawn = Some(Some(self.now));
        if self.mode == Mode::Home { self.settle() }
        self.brighten();
        self.later(700.0, Later::Dawn);
    }

    /// Où le bloc attend : à sa place au bureau ; à celle de l'image du système ailleurs, quel que soit l'accueil.
    fn dawn_place(&self) -> kybernow_rules::block::Place {
        if self.desk() { bloc::home(self.place, self.size, self.wide()) } else { bloc::inside(self.place, self.size, if self.os { boitier::SPOT } else { TV_SPOT }) }
    }

    /// Où en est l'ouverture de l'app, en millisecondes : avant 0, le bloc n'est pas prêt.
    fn dawning(&self) -> Option<f64> {
        self.dawn.filter(|_| self.mode == Mode::Home && self.case.is_none()).map(|t| t.map_or(-1.0, |t| self.now - t))
    }

    /// Le bloc s'allume, le trait passe, la dernière image de l'ordinateur arrive : une heure, une image.
    fn brighten(&mut self) {
        use kybernow_rules::motion::Curve;
        let Some(t) = self.dawning().filter(|t| *t >= 0.0) else { return };
        let p = |a: f64, b: f64, c: Curve| c.at(((t - a) / (b - a)).clamp(0.0, 1.0));
        let out = Curve { x1: 0.2, y1: 0.9, x2: 0.1, y2: 1.0 };
        if !self.machine().state.dark() {
            self.block.set_life(p(0.0, 200.0, out), 0.0);
            self.block.beam(p(90.0, 330.0, Curve { x1: 0.3, y1: 0.0, x2: 0.5, y2: 1.0 }), 0.0);
        }
        self.block.set_behind(p(240.0, 600.0, out), 0.0);
        let (a, b, m) = (self.dawn_place(), bloc::home(self.place, self.size, self.wide()), p(200.0, 560.0, out));
        if a != b && t < 600.0 { self.block.set_place(kybernow_rules::block::Place { x: a.x + (b.x - a.x) * m, y: a.y + (b.y - a.y) * m, side: a.side + (b.side - a.side) * m }) }
    }

    /// L'interface par-dessus le bloc : son opacité, et de combien elle est encore plus bas, en points.
    pub fn veil(&self) -> (f32, f32) {
        // Avant, la page est le bloc éteint de l'image du système, qui s'efface.
        let Some(t) = self.dawning().filter(|t| *t >= DAWN) else { return (1.0, 0.0) };
        let e = kybernow_rules::motion::Curve { x1: 0.2, y1: 0.9, x2: 0.1, y2: 1.0 }.at(((t - DAWN) / 310.0).clamp(0.0, 1.0)) as f32;
        (e, (1.0 - e) * 10.0)
    }

    /// La page de l'ouverture : le bloc éteint, exactement celui de l'image du système.
    fn dawn_html(&mut self, t: f64) -> Html {
        let e = kybernow_rules::motion::Curve { x1: 0.2, y1: 0.9, x2: 0.1, y2: 1.0 }.at((t / 200.0).clamp(0.0, 1.0));
        let at = self.dawn_place();
        let (side, k) = (at.side as f32, self.scale as f32);
        if t < 0.0 { crate::cristal::set_picture_once("ouverture/bloc", (side * k) as u32 * 2 + self.dark as u32, || crate::eteint::off(side * k, self.dark)) }
        let pad = (side * k * crate::eteint::AROUND).ceil();
        let (whole, pad) = ((side * k + 2.0 * pad).ceil() / k, pad / k);
        let img = (e < 1.0).then(|| html!("<div class=\"aube\" style=\"opacity:{}\"><img class=\"lo-bl\" src=\"ouverture/bloc\" style=\"left:{}px;top:{}px;width:{}px;height:{}px\"></img></div>", 1.0 - e, at.x as f32 - side / 2.0 - pad, at.y as f32 - side / 2.0 - pad, whole, whole));
        vues::stage(Stage { place: self.place, dark: self.dark, tint: Default::default(), block: None, scene: if self.desk() { "link" } else { "tv" }, body: html!("{}", img), journey: None, legend: false, class: "", margin: (0.0, 0.0) })
    }

    /// La connexion a échoué, ou la session s'est arrêtée : la page qui le dit, et quoi faire.
    /// `broke` : une panne, qui joue Accroc ; une fin sans panne (inactivité, un autre appareil) joue Retour.
    pub fn failed(&mut self, view: View, form: Form, broke: bool) {
        self.board = None;
        self.timers.retain(|t| !matches!(t.1, Later::Backdrop(_)));
        (self.title, self.called, self.loan, self.ps.playing) = (None, None, None, false);
        if let Some(f) = &mut self.flight { f.dropped = Some(self.now) }
        self.block.close(None);
        self.sound(if broke { "snag" } else { "back" });
        self.show_step(view, form, false);
    }

    /// L'heure des prochains comptes rendus.
    pub fn at(&mut self, now: f64) {
        self.now = now;
        if let Some(b) = &mut self.board { b.at(now) }
    }

    /// L'état de la session : à donner dès la première image, puis à chaque changement. Les commandes reviennent par
    /// [`Order::Session`].
    pub fn set_session(&mut self, s: vues::session::Session) {
        match &mut self.board {
            Some(b) => b.set(s),
            None => {
                let mut b = Board::new(self.place, self.size, s);
                b.at(self.now);
                b.reduced = self.reduced;
                self.board = Some(b);
            }
        }
    }
    /// La session a l'écran ; un avis du prêt peut y être posé.
    pub fn in_session(&self) -> bool {
        matches!(self.mode, Mode::Session | Mode::Display) || self.posed()
    }
    /// Un avis du prêt est posé sur la session : elle garde ses commandes.
    fn posed(&self) -> bool {
        self.board.is_some() && self.loan_view().is_some_and(vues::pret::View::over_video)
    }
    /// Quelque chose se dessine : faux, la vidéo est seule à l'écran.
    pub fn shown(&self) -> bool {
        !self.in_session() || self.posed() || self.display_told() || self.board.as_ref().is_some_and(Board::shown) || !matches!(self.block.phase(), kybernow_rules::block::Phase::Gone)
    }
    /// Les commandes de la session prennent les touches et le pointeur : rien ne va à l'ordinateur.
    pub fn holds_input(&self) -> bool {
        !self.in_session() || self.loan_held && self.posed() || self.board.as_ref().is_some_and(Board::is_open)
    }
    /// Ce point est-il à l'interface ? Sinon, le geste va à l'ordinateur.
    pub fn owns(&self, win: &Window, x: f32, y: f32) -> bool {
        self.holds_input() || self.on_loan(win, x, y) || self.on_display_words(win, x, y) || self.board.as_ref().is_some_and(|b| b.owns(win, x, y))
    }
    /// Sous ce point, une commande de l'avis du prêt.
    fn on_loan(&self, win: &Window, x: f32, y: f32) -> bool {
        self.posed() && Self::loan_node(win, win.under(x, y))
    }
    fn loan_node(win: &Window, mut n: Id) -> bool {
        while n != NONE && !win.dom.nodes[n].has_class("h-ui") { n = win.dom.nodes[n].parent }
        n != NONE
    }
    /// Les quatre touches de la manette, ou ce qui en tient lieu : ouvre ou ferme le menu. Un avis qui attend une réponse
    /// prend d'abord le choix.
    pub fn toggle_menu(&mut self) {
        if self.mode == Mode::Display { return self.stir_display() }
        let ask = self.loan_view().is_some_and(|v| matches!(v, vues::pret::View::NoticeRequest | vues::pret::View::NoticeSlot | vues::pret::View::NoticeCancelled));
        if self.posed() && ask && !self.loan_held && self.board.as_ref().is_some_and(|b| !b.is_open()) {
            self.loan_held = true;
            self.keyboard = true;
            self.want = Some(".h-avis .bt.pr\n.h-avis .bt".into());
            return;
        }
        self.loan_held = false;
        if let Some(b) = &mut self.board { b.toggle() }
        self.gather();
    }
    pub fn now(&self) -> f64 {
        self.now
    }

    /// L'ordinateur montré.
    pub fn machine(&self) -> &Machine {
        static NONE: std::sync::OnceLock<Machine> = std::sync::OnceLock::new();
        self.world.machines.get(self.at).unwrap_or_else(|| NONE.get_or_init(Machine::default))
    }
    /// Où est cet ordinateur ; parti : nulle part. Une tuile le désigne par son identifiant, jamais par son rang : un autre qui
    /// s'insère ne prend ni sa place sous le foyer, ni l'appui.
    pub(super) fn place_of(&self, id: &str) -> Option<usize> {
        self.world.machines.iter().position(|m| m.id == id)
    }
    fn off(&self) -> bool {
        self.machine().off(self.wake)
    }
    /// Sans rangée de titres, le bloc prend sa place.
    fn wide(&self) -> bool {
        matches!(self.machine().titles, Titles::Hidden)
    }
    fn desk(&self) -> bool {
        self.place == Place::Desk
    }
    /// Cran ne se joue qu'à la manette et à la télécommande : ni au doigt, ni à la souris, ni au clavier.
    fn sound(&mut self, s: &'static str) {
        if s != "notch" || self.remote { self.orders.push(Order::Sound(s)) }
    }
    fn later(&mut self, ms: f64, l: Later) {
        self.timers.retain(|t| t.1 != l);
        self.timers.push((self.now + ms, l));
    }

    // MARK: Ce que l'app rapporte

    /// Le cœur annonce une étape de la connexion.
    pub fn stage(&mut self, s: Step) {
        self.steps.at(s);
        self.advance();
    }

    fn advance(&mut self) {
        if self.mode != Mode::Connecting {
            return;
        }
        let v = self.steps.tick(self.now);
        let i = v.current as usize;
        if i != self.step || self.restarting != v.restarting {
            self.block.step(i as u32 + 1, v.count as u32);
        }
        (self.step, self.restarting) = (i, v.restarting);
        self.slow = v.rows[i].note_alpha > 0.0 && !v.restarting;
        if v.next.is_finite() && v.next > 0.0 {
            self.timers.retain(|t| !matches!(t.1, Later::Countdown) || self.ask.is_some());
        }
    }

    /// La première image est là : on entre dedans.
    pub fn first_image(&mut self) {
        if self.mode != Mode::Connecting {
            return;
        }
        self.steps.picture();
        if let Some(i) = self.timers.iter().position(|t| matches!(t.1, Later::Backdrop(_))) && let Later::Backdrop(b) = self.timers.remove(i).1 {
            self.backdrop = Some(b);
        }
        self.block.open();
        self.block.video_ready();
        self.sound("pass");
    }

    /// La session a fini d'ailleurs et l'on ne sait pas encore pourquoi : l'écran reste comme il est et ne prend rien. Un appui
    /// parti dans le jeu reprendrait l'ordinateur à celui qui vient de l'avoir.
    pub fn suspend(&mut self, on: bool) {
        self.suspended = on;
    }
    /// Cet appui est parti avant que l'écran ne change : pendant l'attente, puis une demi-seconde après la fin d'une session.
    fn stray(&self, e: &Event) -> bool {
        let press = matches!(e, Event::Down(..) | Event::Second(..) | Event::Choose(_) | Event::Text(_));
        if self.suspended { return press || matches!(e, Event::Key { .. }) }
        self.now < self.over_since + parcours::GUARD && (press || matches!(e, Event::Key { key: Key::Enter | Key::Space | Key::Escape | Key::Back, .. }))
    }

    /// La session est finie, ou s'est coupée.
    pub fn session_over(&mut self) {
        self.over_since = self.now;
        if self.ps.playing { return self.console_over(false) }
        self.board = None;
        if self.mode == Mode::Display { return self.display_over() }
        self.block.close(Some(bloc::home(self.place, self.size, self.wide())));
        self.title = None;
        self.sound("back");
        // Une fin voulue revient droit à l'accueil, partout (docs/link-ui.md).
        self.mode = Mode::Home;
        (self.focus, self.low, self.shift) = ("connect".into(), false, 0.0);
        self.settle();
        self.want = Some(self.main().into());
    }

    /// L'ordinateur a répondu au réveil, ou non.
    pub fn answered(&mut self, awake: bool) {
        if self.wake != Wake::Asked {
            return;
        }
        if self.desk() { self.want = Some(self.main().into()) } else { self.focus = "connect".into() }
        if !awake {
            (self.wake, self.planned) = (Wake::Silent, None);
            self.sound("snag");
            return;
        }
        self.wake = Wake::None;
        if let Some(m) = self.world.machines.get_mut(self.at) {
            m.state = State::Online;
        }
        self.sound("lamp");
        self.settle();
        self.say("ok", txv("link.titles.wake.done", &[("n", &self.machine().name.clone())]));
        // Demandé depuis plus de deux minutes, il ne part plus tout seul.
        if let Some(t) = self.planned.take().filter(|_| self.now - self.planned_at < PLANNED) {
            self.later(900.0, Later::Launch(t));
        }
    }

    /// L'ordinateur réveillé est relu. Le titre s'ouvre, sauf s'il ne répond plus, ou s'il est prêté : il n'est pas repris.
    pub fn reread(&mut self, id: &str, answers: bool) {
        let Some((_, t)) = self.reading.take_if(|r| r.0 == id) else { return };
        if answers && self.mode == Mode::Home && self.machine().id == id && !self.off() { self.connect(Some(t)) }
    }

    /// Un autre appareil demande quelque chose.
    pub fn asked(&mut self, a: Ask) {
        self.sound("knock");
        self.last_ask = Some(a.clone());
        let left = a.told.as_ref().map_or(ASK_SECONDS, |t| t.2);
        (self.ask, self.ask_since, self.ask_left) = (Some(a), self.now, left);
        self.open(Kind::Request, "");
        self.later(1000.0, Later::Countdown);
        if !self.desk() {
            self.focus_layer("demUne");
        }
    }

    /// Un mot bref en bas de l'écran.
    pub fn say(&mut self, icon: &'static str, text: String) {
        let since = self.toast.as_ref().filter(|t| t.closing.is_none()).map_or(self.now, |t| t.since);
        self.toast = Some(Toast { icon, text, since, closing: None });
        self.later(TOAST, Later::ToastEnds);
    }

    // MARK: Les gestes de l'app

    fn main(&self) -> &'static str {
        if self.desk() { ".l-act .bt" } else { "[data-id=connect],[data-id=stop]" }
    }

    /// Le bloc et le décor suivent l'ordinateur montré.
    fn settle(&mut self) {
        let m = self.machine();
        let (tint, off, picture) = (m.tint, m.state.dark(), m.picture.clone());
        let shape = if m.console { kybernow_rules::block::Shape::Stele } else { Default::default() };
        self.block.set_look(shape, bloc::tint(tint));
        self.block.set_alive(!off && self.wake == Wake::None);
        self.backdrop = picture;
    }

    fn show(&mut self, i: usize, from: Option<[f32; 4]>) {
        let Some(m) = self.world.machines.get(i) else { return };
        if m.door {
            self.orders.push(Order::Command { machine: m.id.clone(), act: "ouvrir".into() });
            return;
        }
        if let (Some(r), Some(p), false) = (from, m.picture.clone(), self.reduced) {
            self.grown = Some((r, p, self.now));
        }
        let id = m.id.clone();
        if let Some(l) = self.last.get_mut(m.list) { *l = i }
        self.orders.push(Order::Shown { machine: id });
        self.at = i;
        (self.wake, self.planned, self.title) = (Wake::None, None, None);
        self.mode = Mode::Home;
        self.entered = Some(self.now);
        (self.focus, self.in_row, self.shift, self.low) = ("connect".into(), None, 0.0, false);
        let before = self.backdrop.take();
        self.settle();
        if !self.reduced && before.is_some() {
            // L'image d'avant s'efface à la nouvelle place du bloc : la neuve attend l'image d'après.
            if let Some(b) = std::mem::replace(&mut self.backdrop, before) { self.later(1.0, Later::Backdrop(b)) }
        }
        let home = bloc::home(self.place, self.size, self.wide());
        if !self.reduced {
            let dy = if self.desk() { 14.0 } else { 18.0 };
            self.block.set_place(kybernow_rules::block::Place { side: home.side * 0.9, y: home.y + dy, ..home });
        }
        let (to, ms) = if self.desk() { (home, 520.0) } else { (bloc::near(home, true, false), 560.0) };
        self.block.move_to(to, ms);
    }

    fn connect(&mut self, title: Option<String>) {
        let m = self.machine();
        // Un titre que l'on regarde seulement ne s'ouvre pas, et n'ouvre pas de session non plus. Prêté, il ne reprend pas
        // l'ordinateur à l'ami : « Reprendre » le demande, avec son bouton.
        if title.is_some() && m.locked().is_some() { return }
        // L'appui était pour « Reprendre ».
        if title.is_none() && self.now < self.back_since + parcours::GUARD { return }
        // Aucun ordinateur : le premier pas est d'en ajouter un.
        if m.id.is_empty() {
            self.orders.push(Order::Page { name: "ajouter", value: String::new() });
            return;
        }
        if m.off(self.wake) {
            self.close_all();
            self.wake_up(title);
            return;
        }
        let big = title.as_ref().and_then(|t| m.entries().iter().find(|e| e.title.id == *t)).and_then(|e| e.big.clone());
        let id = m.id.clone();
        if let Some(b) = big.or_else(|| m.picture.clone()) {
            self.backdrop = Some(b);
        }
        // La jaquette s'envole et devient la moitié de cristal ; le décor change quand elle y est.
        let cover = title.as_ref().and_then(|t| self.machine().entries().iter().find(|e| e.title.id == *t)).and_then(|e| e.title.cover.clone());
        let from = self.taken.take();
        self.title = title.clone();
        self.start_steps();
        self.ghost = (!self.reduced).then(|| (self.body.clone(), self.now));
        if let (Some(r), Some(c), false) = (from, cover, self.reduced) {
            let p = self.block.place();
            self.flight = Some(Flight { cover: c, from: r, to: [p.x as f32, p.y as f32, p.side as f32 * 0.9], since: self.now, dropped: None });
            if let Some(b) = self.backdrop.take() {
                self.backdrop = self.machine().picture.clone();
                self.later(FLIGHT, Later::Backdrop(b));
            }
        }
        self.orders.push(Order::Connect { machine: id, title });
    }

    fn start_steps(&mut self) {
        self.close_all();
        self.toast = None;
        self.reading = None;
        self.mode = Mode::Connecting;
        self.steps = Steps::new(self.route(), self.reduced);
        let count = self.steps.tick(self.now).count as u32;
        (self.step, self.slow, self.restarting) = (0, false, false);
        self.block.lean_to(0.0, 0.0, false);
        // Le bloc reste où il est, même s'il glissait vers une autre place.
        self.block.set_place(self.block.place());
        self.block.step(1, count);
        self.want = Some(if self.desk() { ".etapes .bt" } else { ".t-ann" }.into());
    }

    fn cancel(&mut self) {
        if self.mode != Mode::Connecting {
            return;
        }
        self.orders.push(Order::Cancel);
        self.timers.retain(|t| !matches!(t.1, Later::Backdrop(_)));
        if let Some(f) = &mut self.flight { f.dropped = Some(self.now) }
        if self.ps.playing { return self.leave_joining() }
        self.mode = Mode::Home;
        (self.title, self.screen_of) = (None, None);
        self.settle();
        self.block.close(Some(bloc::home(self.place, self.size, self.wide())));
        self.want = Some(self.main().into());
    }

    fn wake_up(&mut self, title: Option<String>) {
        (self.wake, self.planned, self.planned_at) = (Wake::Asked, title, self.now);
        let id = self.machine().id.clone();
        self.orders.push(Order::Wake { machine: id });
        if self.desk() { self.want = Some(self.main().into()) } else { self.focus = "stop".into() }
    }

    /// La liste des titres arrive ou change d'ordre ; l'ordinateur est prêté pendant qu'on la parcourt.
    fn watch_titles(&mut self) {
        let m = self.machine();
        let l: Vec<String> = std::iter::once(m.id.clone()).chain(m.entries().iter().map(|e| e.title.id.clone())).collect();
        let lent = matches!(m.state, State::Lent(_));
        if lent {
            // « Tout voir » s'en va, et ne revient pas tout seul. Le choix passe au dernier titre.
            if self.focus == "tout" {
                let last = m.entries().iter().take(8).last().map_or("connect".to_string(), |e| format!("ti-{}", e.title.id));
                self.focus = last;
            }
            if self.is_open(Kind::All) { self.close(Kind::All) }
        }
        let now = (l[0].clone(), lent);
        if self.lent == (now.0.clone(), true) && !lent { self.back_since = self.now }
        self.lent = now;
        if l != self.titles_seen.0 { self.titles_seen = (l, self.now) }
        let all: Vec<String> = if self.is_open(Kind::All) { self.wanted().iter().map(|e| e.title.id.clone()).collect() } else { Vec::new() };
        if all != self.all_seen.0 { self.all_seen = (all, self.now) }
    }
    /// Trop tôt pour avoir visé un titre : la liste, ou la fenêtre « Tout voir », vient d'arriver ou de changer.
    fn titles_fresh(&self) -> bool {
        let all = self.layers.iter().find(|l| l.kind == Kind::All && l.closing.is_none()).map_or(f64::NEG_INFINITY, |l| l.since.max(self.all_seen.1));
        self.now < self.titles_seen.1.max(all) + parcours::GUARD
    }

    fn stop_waking(&mut self) {
        (self.wake, self.planned) = (Wake::None, None);
        self.orders.push(Order::StopWaking);
        self.timers.retain(|t| !matches!(t.1, Later::Launch(_)));
        if self.desk() { self.want = Some(self.main().into()) } else { self.focus = "connect".into() }
    }

    fn favourite(&mut self, id: &str) {
        if self.machine().role != Role::Host || self.machine().locked().is_some() {
            return;
        }
        let machine = self.machine().id.clone();
        let Some(m) = self.world.machines.get_mut(self.at) else { return };
        let Titles::Ready(l) = &mut m.titles else { return };
        let Some(e) = l.iter_mut().find(|e| e.title.id == id) else { return };
        e.title.favourite = !e.title.favourite;
        let (on, name) = (e.title.favourite, e.title.name.clone());
        // Les favoris passent devant, le titre que l'on reprend reste le premier.
        if l.len() > 1 {
            l[1..].sort_by_key(|e| (!e.title.favourite, e.rank));
        }
        self.orders.push(Order::Favourite { machine, title: id.into(), on });
        self.sound("notch");
        self.say("etoile", txv(if on { "link.titles.mis" } else { "link.titles.enleve" }, &[("t", &name)]));
    }

    // MARK: Surfaces

    fn top(&self) -> Option<Kind> {
        self.layers.iter().rev().find(|l| l.closing.is_none()).map(|l| l.kind)
    }
    fn is_open(&self, k: Kind) -> bool {
        self.layers.iter().any(|l| l.kind == k && l.closing.is_none())
    }
    fn open(&mut self, kind: Kind, from: &'static str) {
        self.layers.retain(|l| l.kind != kind);
        self.layers.push(Open { kind, since: self.now, closing: None, from });
    }
    fn toggle(&mut self, kind: Kind, from: &'static str) {
        if self.is_open(kind) {
            self.close(kind);
        } else {
            self.open(kind, from);
            // « Changer de compte » déconnecte aussitôt : le foyer va à « Gérer le compte ».
            self.want = Some(if kind == Kind::Account { ".sf.menu [data-a=gerercompte]\n.sf.menu button" } else { ".sf.menu button" }.into());
        }
    }
    fn close(&mut self, kind: Kind) {
        let now = self.now;
        let Some(l) = self.layers.iter_mut().find(|l| l.kind == kind && l.closing.is_none()) else { return };
        l.closing = Some(now);
        // Le foyer revient à la commande d'où venait la surface.
        self.want = Some(match kind {
            Kind::Account => "[data-a=menu]",
            Kind::Add => "[data-a=plus]",
            Kind::All => if self.desk() { "[data-a=tout]" } else { "[data-id=tout]" },
            Kind::Search => "[data-a=palette]",
            Kind::AsDisplay => if self.desk() { "[data-a=plus]" } else { "[data-id=ecran]" },
            Kind::Request | Kind::Notice => ".l-act .bt",
            Kind::Sheet => ".l-act .bt\n.g-tl .t-it\n[data-a=plus]",
            Kind::Player => "[data-a=quel]",
            Kind::Keys => "",
        }.into());
        if !self.desk() && kind != Kind::Sheet {
            let id = self.salon.as_ref().map_or(&self.focus, |p| p.focus());
            self.want = Some(format!("[data-id=\"{id}\"]"));
        }
        if kind == Kind::Sheet { self.sheet_closed() }
        if kind == Kind::Request {
            self.ask = None;
            self.timers.retain(|t| t.1 != Later::Countdown);
        }
    }
    fn close_all(&mut self) {
        self.layers.clear();
        self.want = None;
    }
    fn focus_layer(&mut self, id: &str) {
        self.want = Some(format!(".sf [data-id=\"{id}\"]"));
    }

    pub fn open_all(&mut self) {
        if matches!(self.machine().state, State::Lent(_)) { return }
        (self.query, self.source) = (String::new(), "tout".into());
        self.open(Kind::All, if self.desk() { "a=tout" } else { "id=tout" });
        self.want = Some(if self.desk() { ".tout input" } else { ".tout .tv-g .t-it" }.into());
    }

    fn open_display(&mut self) {
        self.close(Kind::Add);
        let list = self.machine().list;
        let l: Vec<&Machine> = self.world.machines.iter().filter(|m| m.list == list && self.can_take(m)).collect();
        // Celui que l'on regarde, s'il peut.
        let here = self.machine().id.as_str();
        let id = l.iter().find(|m| m.id == here && !m.state.dark()).or(l.iter().find(|m| !m.state.dark())).or(l.first()).map_or(String::new(), |m| m.id.clone());
        if id.is_empty() { return }
        self.display.0 = id.clone();
        self.open(Kind::AsDisplay, if self.desk() { "a=plus" } else { "id=ecran" });
        self.want = Some(if self.desk() { ".sf-ordis [aria-checked=true]".into() } else { format!(".sf [data-id=\"eo-{id}\"]") });
    }

    fn answer(&mut self, reply: crate::near::Reply) {
        use crate::near::Reply;
        let Some(a) = self.ask.clone() else { return };
        let (accept, always) = (matches!(reply, Reply::Once | Reply::Always), reply == Reply::Always);
        // Un appui déjà parti quand la demande arrive n'y répond pas.
        if a.told.is_some() && self.now < self.ask_since + parcours::GUARD { return }
        self.orders.push(Order::Answer(a.id.clone(), reply));
        self.close(Kind::Request);
        if !accept {
            self.say("non", tx("link.titles.request.refus").into());
            return;
        }
        let i = self.world.machines.iter().position(|m| m.id == a.computer || m.name == a.computer).unwrap_or(0);
        self.at = i;
        self.settle();
        // Une vraie demande le dit quand l'ordinateur a gardé l'accord (`near::Do::Say`).
        if always && a.told.is_none() {
            self.later(1500.0, Later::Say("ok", txv("link.titles.request.acquis", &[("n", &self.machine().name.clone())])));
        }
        if a.display { self.start_display(self.machine().id.clone(), a.told.as_ref().is_none_or(|t| t.0)) } else if a.told.is_none() { self.connect(None) }
    }

    /// Les titres de « Tout voir » : l'origine choisie, puis ce qui est cherché.
    fn wanted(&self) -> Vec<&Entry> {
        self.machine().entries().iter().filter(|e| (self.source == "tout" || e.source == self.source) && kybernow_rules::titles::matches(&self.query, &e.title.name, &e.title.source)).collect()
    }

    // MARK: Ce qui est demandé

    fn act(&mut self, name: &str, value: &str, win: &Window, on: Id) {
        if matches!(name, "reduire" | "agrandir" | "fermerfen") {
            self.orders.push(Order::Window(name.into()));
            return;
        }
        // Une question par-dessus une page de réglages, ou celle d'un boîtier, passe avant elle.
        if (self.mode == Mode::Settings || self.case.is_some()) && self.top() == Some(Kind::Notice) { return self.notice_act(name, value) }
        if name == "ok" && self.top() == Some(Kind::Keys) { return self.keys_act(value) }
        if self.mode == Mode::Settings && self.salon.is_some() && self.pads.is_none() {
            if name == "ok" { self.salon_act(value, 1, win) } else if name == "sfFerme" && let Some(k) = self.top() { self.close(k) } else if name == "lg" && value == "B" { self.close_settings() }
            return;
        }
        if self.mode == Mode::Settings {
            if self.pads.is_some() { if name == "ok" { self.pads_act(value) } } else if self.tele.is_some() { if name == "ok" { self.choose_tv(value) } } else { self.pages_act(name, value, win, on) }
            return;
        }
        if name == "champ" && !self.desk() && self.mode != Mode::Journey && self.has_fields() {
            self.type_in(value, win);
            return;
        }
        if (self.on_console() || self.on_sheet()) && self.console_act(name, value) || self.loan_act(name, value) { return }
        // Un bouton de la légende, touché du doigt.
        if name == "lg" {
            match value {
                "A" => { let n = win.focused(); if n != NONE { self.fire(n, win) } }
                "Y" => self.act_tv("computer", win, on),
                "X" => self.orders.push(Order::Page { name: "ajouter", value: String::new() }),
                "select" => self.orders.push(Order::Page { name: "rejoindre", value: String::new() }),
                "start" => self.act_tv("settings", win, on),
                "R1" => self.next_profile(true),
                "guide" => self.orders.push(Order::Page { name: "veille", value: String::new() }),
                _ => {}
            }
            return;
        }
        // Télé : la valeur d'un élément est son nom.
        if name == "ok" {
            self.act_tv(value, win, on);
            return;
        }
        if self.top() == Some(Kind::Notice) {
            return self.notice_act(name, value);
        }
        if self.mode == Mode::Journey && self.top().is_none() {
            if name == "champ" && !self.desk() {
                self.type_in(value, win);
                return;
            }
            if self.too_soon(name, value) { return }
            if !self.step_act(name, value) {
                self.orders.push(Order::Step { act: name.into(), value: value.into() });
            }
            return;
        }
        match name {
            "connecter" => self.connect(None),
            "annuler" => self.cancel(),
            "accueil" => { self.mode = Mode::Home; self.entered = Some(self.now); self.settle() }
            "titre" | "favori" if self.titles_fresh() => {}
            "titre" => { self.taken = cover_of(win, on); self.connect(Some(value.into())) }
            "favori" => self.favourite(value),
            "tout" => self.open_all(),
            "palette" => self.search(),
            "palva" => { self.pal.on = value.parse().unwrap_or(0); self.pal.waits_no_more(); self.taken = cover_of(win, on); self.found() }
            // Sans compte, ce bouton en connecte un.
            "menu" if self.world.account.is_none() => self.orders.push(Order::Page { name: "compte", value: String::new() }),
            "menu" => self.toggle(Kind::Account, "a=menu"),
            "plus" => self.toggle(Kind::Add, "a=plus"),
            "sfFerme" => if let Some(k) = self.top() { self.close(k) },
            "ecran" => self.open_display(),
            "ecOrdi" => { self.display.0 = value.into(); self.sound("notch") }
            "ecCote" => { self.display.1 = value == "1"; self.sound("notch") }
            "ecGo" => { let (m, r) = self.display.clone(); self.start_display(m.clone(), r); self.orders.push(Order::BecomeDisplay { machine: m, right: r }) }
            "demUne" => self.answer(crate::near::Reply::Once),
            "demToujours" => self.answer(crate::near::Reply::Always),
            "demNon" => self.answer(crate::near::Reply::No),
            "demJamais" => self.answer(crate::near::Reply::Never),
            "stop" => self.stop_display(),
            "source" => if value != self.source { self.source = value.into(); self.sound("notch") },
            "efface" => { (self.query, self.source) = (String::new(), "tout".into()); self.want = Some(".tout input".into()) }
            "profil" => {
                let p = value.parse().unwrap_or(0);
                if let Some(m) = self.world.machines.get_mut(self.at) { m.profile = Some(p) }
                self.orders.push(Order::Profile { machine: self.machine().id.clone(), profile: p });
                self.sound("notch");
            }
            "pc" => {
                let Some(i) = self.place_of(value) else { return };
                let r = win.all(".vg", on).first().and_then(|v| win.rect(*v));
                self.sound("notch");
                self.show(i, r);
                self.want = Some(self.main().into());
            }
            "liste" => { let l: usize = value.parse().unwrap_or(0); self.sound("notch"); self.show(self.last.get(l).copied().unwrap_or(0), None) }
            "reveiller" => self.wake_up(None),
            "arretereveil" => self.stop_waking(),
            "reprendre" => self.orders.push(Order::TakeBack { machine: self.machine().id.clone() }),
            "rendre" => { self.orders.push(Order::GiveBack { machine: self.machine().id.clone() }); self.want = Some(self.main().into()) }
            // Ce que l'app a ajouté à cet ordinateur.
            // Éteint, un bouton ne demande rien, qu'il soit le principal ou non.
            _ if self.machine().commands.iter().any(|c| c.act == name && c.off) => {}
            _ if name == "probleme" || self.machine().commands.iter().chain(self.machine().banner.iter().flat_map(|b| &b.acts)).any(|c| c.act == name) => {
                self.orders.push(Order::Command { machine: self.machine().id.clone(), act: name.into() });
            }
            "deconnecter" => { self.close(Kind::Account); self.orders.push(Order::SignOut(value.parse().unwrap_or(0))) }
            _ => {
                // Les réglages que l'app a décrits s'ouvrent ici.
                let here = match name {
                    "reglages" => Some(Page::Computer(self.machine().id.clone(), "")),
                    "veille" => Some(Page::Computer(self.machine().id.clone(), "veille")),
                    "choisirapps" => Some(Page::Computer(self.machine().id.clone(), "apps")),
                    "reglagesapp" => Some(Page::App("")),
                    "gerercompte" => Some(Page::App("comptes")),
                    _ => None,
                };
                if self.desk() && here.is_some_and(|p| self.open_settings(p)) { return }
                let page = match name {
                    "reglages" => "ordinateur",
                    "veille" => "ordinateur.veille",
                    "choisirapps" => "ordinateur.apps",
                    "reglagesapp" => "reglages",
                    "gerercompte" => "reglages.comptes",
                    "autrecompte" | "compte" => "compte",
                    "appmaj" => "appmaj",
                    "sanscarte" => "sanscarte",
                    "ajouter" => "ajouter",
                    "rejoindre" => "rejoindre",
                    _ => return,
                };
                if let Some(k) = self.top() { self.close(k) }
                let v = if page.starts_with("ordinateur") { self.machine().id.clone() } else if matches!(page, "compte" | "reglages.comptes") { value.to_string() } else { String::new() };
                self.orders.push(Order::Page { name: page, value: v });
            }
        }
    }

    /// Le profil suivant, ou le précédent (L1 et R1).
    pub fn next_profile(&mut self, forward: bool) {
        if self.mode != Mode::Home || self.off() || !self.machine().commands.is_empty() && !self.machine().keeps_profiles { return }
        let p = self.machine().profile.map_or(0, |p| if forward { (p + 1) % 4 } else { (p + 3) % 4 });
        if let Some(m) = self.world.machines.get_mut(self.at) { m.profile = Some(p) }
        self.orders.push(Order::Profile { machine: self.machine().id.clone(), profile: p });
        self.sound("notch");
    }

    fn notice_act(&mut self, name: &str, value: &str) {
        // À la télé, la valeur d'un élément est son nom. Fermer, d'un clic à côté ou à Échap, vaut « pas maintenant ».
        let (act, value) = match name {
            "ok" => value.strip_prefix("majun-").map_or((value, ""), |v| ("majun", v)),
            "sfFerme" => ("ferme", ""),
            _ => (name, value),
        };
        // Une question, ou l'avis d'une mise à jour, arrive : un appui déjà parti n'y répond pas oui.
        let since = self.layers.iter().find(|l| l.kind == Kind::Notice && l.closing.is_none()).map_or(f64::NEG_INFINITY, |l| l.since);
        let asks = act == "oui" && matches!(self.last_notice, Some(Notice::Question { .. })) || matches!(act, "majforce" | "majtout" | "majun");
        if asks && self.now < since + parcours::GUARD { return }
        self.orders.push(Order::Notice { act: act.into(), value: value.into() });
    }

    fn act_tv(&mut self, id: &str, win: &Window, on: Id) {
        if self.ask.is_some() && self.now < self.ask_since + ASK_GUARD {
            return;
        }
        if self.mode != Mode::Home && self.mode != Mode::Display {
            return;
        }
        if self.top() == Some(Kind::Notice) {
            return self.notice_act("ok", id);
        }
        if let Some(t) = id.strip_prefix("ti-") {
            if self.top().is_none() { self.focus = id.into(); self.in_row = Some(id.into()) }
            if self.titles_fresh() { return }
            self.taken = cover_of(win, on);
            self.connect(Some(t.into()));
            return;
        }
        if let Some(s) = id.strip_prefix("src-") {
            if s != self.source { self.source = s.into() }
            self.sound("notch");
            return;
        }
        if let Some(c) = id.strip_prefix("eo-") { self.display.0 = c.into(); self.sound("notch"); self.focus_layer(id); return }
        if let Some(c) = id.strip_prefix("ep-") { self.display.1 = c == "1"; self.sound("notch"); self.focus_layer(id); return }
        if let Some(i) = id.strip_prefix("pc:") {
            let Some(i) = self.place_of(i) else { return };
            let r = win.all(".vg", on).first().and_then(|v| win.rect(*v));
            self.sound("notch");
            self.show(i, r);
            return;
        }
        if self.top().is_none() && self.mode == Mode::Home { self.focus = id.into() }
        match id {
            "p0" | "p1" | "p2" | "p3" => self.act("profil", &id[1..], win, on),
            "connect" if self.machine().commands.iter().any(|c| c.main) => {
                let c = self.machine().commands.iter().find(|c| c.main).map(|c| (c.act, c.off));
                if let Some((a, false)) = c { self.act(a, "", win, on) }
            }
            "connect" => if matches!(self.machine().state, State::Lent(_)) { self.act("reprendre", "", win, on) } else if self.off() { self.wake_up(None) } else { self.connect(None) },
            "stop" if self.mode == Mode::Display => self.stop_display(),
            "stop" => self.stop_waking(),
            "tout" => self.open_all(),
            "ecran" => self.open_display(),
            "fermer" => if let Some(k) = self.top() { self.close(k) },
            "efface" => { (self.query, self.source) = (String::new(), "tout".into()); self.want = Some(".tout .tv-g .t-it".into()) }
            "ps5" => self.orders.push(Order::Page { name: "console", value: String::new() }),
            "computer" => if !self.open_settings(Page::Computer(self.machine().id.clone(), "")) { self.orders.push(Order::Page { name: "ordinateur", value: self.machine().id.clone() }) },
            "add" => self.orders.push(Order::Page { name: "ajouter", value: String::new() }),
            "join" => self.orders.push(Order::Page { name: "rejoindre", value: String::new() }),
            // Un boîtier a sa propre page, que l'app ouvre.
            "settings" => if self.os || !self.open_settings(Page::App("")) { self.orders.push(Order::Page { name: "reglages", value: String::new() }) },
            id => self.act(id, "", win, on),
        }
    }

    // MARK: Entrées

    pub fn event(&mut self, e: Event, win: &mut Window, now: f64) {
        self.now = now;
        if matches!(e, Event::Down(..) | Event::Finger(..)) { self.remote = false }
        let e = match e { Event::Finger(t, x, y) => match self.finger(t, x, y, win) { Some(e) => e, None => return }, e => e };
        if self.stray(&e) { return }
        if self.case.is_some() && self.top() != Some(Kind::Notice) {
            self.case_event(e, win);
            return;
        }
        if self.mode == Mode::Display && self.display_event(&e, win) { return }
        if self.in_session() && self.mode != Mode::Display {
            if self.posed() && self.posed_event(&e, win) { return }
            if let Some(b) = &mut self.board { b.at(now); b.event(e, win) }
            self.gather();
            return;
        }
        if self.top() == Some(Kind::Keys) && self.layer_event(&e, win) || self.mode == Mode::Settings && self.top() != Some(Kind::Notice) && if self.pads.is_some() { self.pads_event(&e, win) } else if self.salon.is_some() { self.salon_event(&e, win) } else if self.tele.is_some() { self.tele_event(&e, win) } else { self.pages_event(&e, win) } {
            return;
        }
        if self.typing.is_some() {
            self.typing_event(e, win);
            return;
        }
        // Un geste pendant l'ouverture : l'accueil est là tout de suite.
        if self.dawning().is_some() && matches!(e, Event::Down(..) | Event::Key { .. } | Event::Choose(_) | Event::Text(_)) {
            self.dawn = None;
            self.timers.retain(|t| t.1 != Later::Dawn);
            self.settle();
            self.block.set_place(bloc::home(self.place, self.size, self.wide()));
            self.block.beam(0.0, 200.0);
            self.block.set_behind(1.0, 200.0);
            self.update(win, now);
            // Ce geste passe l'ouverture ; il ne choisit rien.
            return;
        }
        match e {
            Event::Finger(..) => {}
            Event::Move(x, y) => {
                self.drag(x, false, win);
                let moved = win.point(Some((x, y)));
                if moved { self.aim(win.hovered(), win); self.hover_launcher(win) }
                if moved && !self.desk() {
                    // Le pointeur d'une télé choisit ce qu'il survole.
                    if let Some(id) = win.dom.nodes.get(win.hovered()).and_then(|n| n.attr("data-id")).map(String::from) { self.go(&id, win) }
                }
                if let Some(i) = win.act(win.hovered()).filter(|a| a.0 == "palva").and_then(|a| a.1.parse().ok()) { self.pal.on = i }
                if self.desk() && self.top().is_none() {
                    let k = win.screen().k as f64;
                    self.block.pointer(Some((x as f64 / k, y as f64 / k)));
                }
            }
            Event::Leave => { (self.pressed, self.held) = (None, None); win.point(None); self.block.pointer(None); }
            Event::Down(x, y) => {
                self.keyboard = false;
                win.point(Some((x, y)));
                win.press(true);
                self.drag(x, true, win);
                self.pressed = win.act(win.hovered());
                // Au doigt ou à la télécommande qui pointe, un titre tenu devient un favori, comme avec OK.
                if (!self.desk() || self.finger.is_some()) && let Some(id) = self.pressed.as_ref().and_then(|a| if a.0 == "titre" { Some(a.1.as_str()) } else { a.1.strip_prefix("ti-") }) { self.held = Some((format!("ti-{id}"), now)) }
            }
            Event::Up(x, y) => {
                // Un curseur que l'on lâche garde la main, où que soit le pointeur.
                if self.dropped() { win.press(false); return }
                win.point(Some((x, y)));
                let n = win.hovered();
                win.press(false);
                // Un clic se relâche là où il a commencé, et un appui long a déjà fait son effet.
                let kept = self.held.take().is_some();
                let same = self.pressed.take() == win.act(n);
                let title = win.act(n).is_some_and(|a| a.0 == "titre" || a.1.starts_with("ti-"));
                let touched = self.finger.take().is_some();
                if same && (kept || !title || self.desk() && !touched) { self.click(n, win) }
            }
            Event::Second(x, y) => {
                (self.pressed, self.held) = (None, None);
                win.point(Some((x, y)));
                let n = win.hovered();
                let a = win.act(n);
                let id = a.and_then(|(a, v)| if a == "titre" { Some(v) } else { v.strip_prefix("ti-").map(String::from) });
                if let Some(t) = id.filter(|_| !self.titles_fresh()) { self.favourite(&t) }
            }
            Event::Wheel { x, y, dx, dy } => {
                (self.pressed, self.held) = (None, None);
                if !self.slide_home(y / win.screen().k, dx, dy, win) { win.wheel(x, y, (dx, dy), now); }
            }
            Event::Choose(q) => match win.find(&q) {
                NONE => {}
                n => {
                    if let Some(id) = win.dom.nodes[n].attr("data-id").map(String::from).filter(|_| !self.desk()) { self.go(&id, win) }
                    self.fire(n, win);
                }
            },
            Event::Text(t) => match self.step_field(win) {
                Some(f) => self.step_text(&f, |s| s.push_str(&t.chars().filter(|c| !c.is_control()).collect::<String>())),
                // Taper sans avoir choisi de champ remplit le premier.
                None if self.mode == Mode::Journey && self.top().is_none() || self.mode == Mode::Lend || self.on_sheet() => {
                    let n = win.find(".q-ui input,.h-dia .champ input,.sf .champ input");
                    if n != NONE { win.set_focus(n, true); self.event(Event::Text(t), win, now) }
                }
                None => self.typed(&t),
            },
            Event::Key { key, ctrl, shift, repeat } => { self.keyboard = true; self.key(key, ctrl, shift, repeat, win) }
            Event::KeyUp(k) => if k == Key::Enter && let Some((id, t)) = self.held.take() {
                // Maintenu, le titre est déjà en favori ; bref, il s'ouvre.
                if now - t < HOLD { let n = win.find(&format!("[data-id=\"{id}\"]")); if n != NONE { self.fire(n, win) } }
            },
        }
    }

    /// L'avis du prêt posé sur la session prend ses clics, et les touches quand la manette lui a été donnée.
    fn posed_event(&mut self, e: &Event, win: &mut Window) -> bool {
        match *e {
            Event::Down(x, y) | Event::Up(x, y) if self.on_loan(win, x, y) => {
                win.point(Some((x, y)));
                let n = win.hovered();
                let down = matches!(e, Event::Down(..));
                win.press(down);
                if !down { self.fire(n, win) }
            }
            Event::Choose(ref q) => {
                let n = win.find(q);
                if !Self::loan_node(win, n) { return false }
                self.fire(n, win);
            }
            Event::Key { key, repeat, .. } if self.loan_held => {
                let l = win.all(".h-avis .bt", 0);
                let i = l.iter().position(|n| *n == win.focused());
                let by = match key { Key::Left | Key::Up => l.len().saturating_sub(1), Key::Right | Key::Down | Key::Tab => 1, _ => 0 };
                match (key, i) {
                    // Le jeu reprend la main, l'avis attend toujours.
                    (Key::Escape | Key::Back, _) => { self.loan_held = false; win.set_focus(NONE, false) }
                    (Key::Enter | Key::Space, Some(i)) if !repeat => self.fire(l[i], win),
                    (_, _) if by > 0 && !l.is_empty() => win.set_focus(l[(i.unwrap_or(0) + by) % l.len()], true),
                    _ => {}
                }
            }
            _ => return false,
        }
        if !self.posed() { self.loan_held = false }
        true
    }

    /// Le geste d'un doigt, en geste de souris ou de molette. Rien : il ne compte pas encore, ou plus.
    fn finger(&mut self, t: Touch, x: f32, y: f32, win: &Window) -> Option<Event> {
        match (t, self.finger) {
            (Touch::Down, _) => {
                (self.finger, self.slide) = (Some(((x, y), false)), None);
                Some(Event::Down(x, y))
            }
            (Touch::Move, Some((q, slid))) => {
                // Un curseur, une image, le bouton flottant : ce que le doigt tient le suit.
                let kept = self.ps.drag.is_some() || self.pages.as_ref().is_some_and(|p| p.holds()) || self.board.as_ref().is_some_and(Board::grabs);
                if kept { return Some(Event::Move(x, y)) }
                let k = win.screen().k;
                let (dx, dy) = ((q.0 - x) / k, (q.1 - y) / k);
                if !slid && dx.hypot(dy) < SLIP { return None }
                self.finger = Some(((x, y), true));
                Some(Event::Wheel { x, y, dx, dy })
            }
            (Touch::Up, Some((_, false))) => Some(Event::Up(x, y)),
            // Après un glissement, rien n'est choisi, et rien ne reste survolé.
            (Touch::Up | Touch::Lost, Some(_)) => {
                self.finger = None;
                self.fling(win);
                Some(Event::Leave)
            }
            _ => None,
        }
    }

    /// L'accueil d'une télé et d'une console ne défile pas : ce qui glisse en travers fait avancer la rangée qui est
    /// dessous, ce qui glisse vers le haut montre les autres ordinateurs. Vrai : le geste était pour lui.
    fn slide_home(&mut self, y: f32, dx: f32, dy: f32, win: &Window) -> bool {
        if self.desk() || self.mode != Mode::Home || self.top().is_some() { return false }
        let now = self.now;
        if self.finger.is_none() && self.slide.as_ref().is_some_and(|s| now - s.at > 300.0) { self.slide = None }
        let s = self.slide.get_or_insert(Slide { row: dx.abs() > dy.abs(), y, at: now - 16.0, speed: 0.0, up: 0.0 });
        s.speed = dx / (now - s.at).clamp(4.0, 60.0) as f32 * 0.6 + s.speed * 0.4;
        s.at = now;
        if s.row {
            let y = s.y;
            self.roll_row(y, dx, win);
        } else {
            s.up += dy;
            if s.up.abs() > 60.0 {
                let low = std::mem::take(&mut s.up) > 0.0 && win.find(".t-autres") != NONE;
                if low != self.low { self.low = low; self.face_button() }
            }
        }
        true
    }

    /// Fait avancer la rangée qui est à cette hauteur, sans dépasser ses bouts.
    fn roll_row(&mut self, y: f32, dx: f32, win: &Window) {
        let under = |q: &str| Some(win.find(q)).filter(|n| *n != NONE && win.row_at(*n, y));
        // Le dernier s'arrête à la marge de la page.
        let end = |g: Id, room: f32| win.dom.elements(g).next_back().and_then(|n| win.in_row(n, g)).map_or(0.0, |r| (r.0 + r.1 - room).max(0.0));
        if let Some(g) = under(".t-gl") {
            self.shift = (self.shift + dx).clamp(0.0, end(g, self.size.0 - 110.0));
        } else if let Some(g) = under(".t-rang") {
            self.aside = (self.aside + dx).clamp(0.0, end(g, self.size.0 - 220.0));
        }
    }

    /// Le doigt se lève : la rangée finit sur sa lancée.
    fn fling(&mut self, win: &Window) {
        if let Some(s) = self.slide.take().filter(|s| s.row && self.now - s.at < 80.0) { self.roll_row(s.y, s.speed * 180.0, win) }
    }

    fn click(&mut self, n: Id, win: &mut Window) {
        if self.mode == Mode::Settings && n != win.focused() { self.pages_written() }
        // Un clic à côté referme un menu.
        if n == NONE {
            win.set_focus(NONE, false);
            return;
        }
        let input = win.dom.nodes[n].tag == "input";
        win.set_focus(n, input);
        self.fire(n, win);
    }

    fn fire(&mut self, n: Id, win: &Window) {
        // Le geste visait l'ordinateur que la page montrait : s'il vient de laisser sa place, il ne va pas à un autre.
        if self.mode == Mode::Home && self.drawn.as_ref().is_some_and(|d| d.0 != self.machine().id) { return }
        if let Some((a, v)) = win.act(n) {
            let on = { let mut m = n; while m != NONE && win.dom.nodes[m].attr("data-a").is_none() { m = win.dom.nodes[m].parent } m };
            self.act(&a, &v, win, on);
        }
    }

    fn typed(&mut self, t: &str) {
        let q = match self.top() { Some(Kind::Search) => &mut self.pal.q, Some(Kind::All) => &mut self.query, _ => return };
        for c in t.chars().filter(|c| !c.is_control()) {
            if q.chars().count() < 80 { q.push(c) }
        }
        self.pal.on = 0;
        if self.top() == Some(Kind::Search) { self.look_up() }
    }

    fn erase(&mut self) {
        match self.top() { Some(Kind::Search) => { self.pal.q.pop(); self.pal.on = 0; self.look_up() } Some(Kind::All) => { self.query.pop(); } _ => {} }
    }

    fn key(&mut self, k: Key, ctrl: bool, shift: bool, repeat: bool, win: &mut Window) {
        if !self.desk() {
            self.key_tv(k, repeat, win);
            return;
        }
        if ctrl {
            if k == Key::Char('k') && self.mode == Mode::Home { self.search() }
            return;
        }
        if k == Key::Escape {
            if self.console_back() || self.loan_back() { return }
            match self.top() { Some(Kind::Request) => self.answer(crate::near::Reply::No), Some(Kind::Notice) => self.orders.push(Order::Notice { act: "ferme".into(), value: String::new() }), Some(k) => self.close(k), None if self.mode == Mode::Connecting => self.cancel(), None if self.mode == Mode::Journey => self.step_back(win), None if self.mode == Mode::Display => self.orders.push(Order::StopDisplay), None => {} }
            return;
        }
        let here = win.focused();
        let tag = |n: Id| if n == NONE { "" } else { win.dom.nodes[n].tag.as_str() };
        let root = self.root(win);
        if self.top() == Some(Kind::Search) {
            let n = self.pal.hits.len();
            match k {
                Key::Down if n > 0 => self.pal.on = (self.pal.on + 1) % n,
                Key::Up if n > 0 => self.pal.on = (self.pal.on + n - 1) % n,
                Key::Enter => { let n = win.find(".pal [aria-selected=true]"); self.taken = if n == NONE { None } else { cover_of(win, n) }; if !repeat { self.enter() } }
                Key::Back => self.erase(),
                _ => {}
            }
            self.want = Some(".pal input".into());
            self.show_choice = true;
            return;
        }
        match k {
            Key::Tab => {
                let l = win.stops(root);
                if l.is_empty() { return }
                let i = l.iter().position(|n| *n == here);
                let j = match (i, shift) { (None, false) => 0, (None, true) => l.len() - 1, (Some(i), false) => (i + 1) % l.len(), (Some(i), true) => (i + l.len() - 1) % l.len() };
                win.set_focus(l[j], true);
                win.reveal(l[j], 8.0, 8.0, Some(self.now));
            }
            Key::Back if tag(here) == "input" => match self.step_field(win) { Some(f) => self.step_text(&f, |s| { s.pop(); }), None => self.erase() },
            // Entrée dans un champ : le bouton principal de la page.
            Key::Enter if tag(here) == "input" && win.act(here).is_some_and(|a| a.0 == "champ") && (self.on_sheet() || self.mode == Mode::Lend) => { let n = win.find(".sf .bt.pr:not([disabled]),.h-dia .bt.pr:not([disabled])"); if n != NONE { self.fire(n, win) } }
            Key::Enter if (here == NONE || tag(here) == "input") && self.mode == Mode::Journey && self.top().is_none() => { let n = win.find(".q-act .bt.pr:not([disabled])"); if n != NONE { self.fire(n, win) } }
            Key::Enter | Key::Space if here != NONE && tag(here) != "input" && !repeat => self.fire(here, win),
            Key::Up | Key::Down | Key::Left | Key::Right | Key::Home | Key::End if here != NONE => self.arrows(k, here, root, win),
            _ => {}
        }
    }

    fn arrows(&mut self, k: Key, here: Id, root: Id, win: &mut Window) {
        let (dx, dy) = match k { Key::Left => (-1, 0), Key::Right => (1, 0), Key::Up => (0, -1), _ => (0, 1) };
        if self.nudge(here, dx - dy > 0, win) || self.mode == Mode::Lend && self.walk_launcher(dx, dy, win) { return }
        let up = |mut n: Id, q: &str| { while n != NONE { if win.find_in(q, n) == n { return n } n = win.dom.nodes[n].parent } NONE };
        let go = |win: &mut Window, n: Id, now: f64| { win.set_focus(n, true); win.reveal(n, 8.0, 8.0, Some(now)); };
        let now = self.now;
        // Un menu : les flèches vont d'une ligne à l'autre, et bouclent.
        let menu = up(here, ".sf.menu");
        if menu != NONE {
            let l = win.all("button", menu);
            let i = l.iter().position(|n| *n == here).unwrap_or(0);
            let j = match k { Key::Home => 0, Key::End => l.len() - 1, _ if dy > 0 => (i + 1) % l.len(), _ if dy < 0 => (i + l.len() - 1) % l.len(), _ => i };
            go(win, l[j], now);
            return;
        }
        let group = up(here, "[role=radiogroup]");
        if group != NONE {
            let l: Vec<Id> = win.all("[role=radio]", group).into_iter().filter(|n| win.dom.nodes[*n].attr("disabled").is_none()).collect();
            let i = l.iter().position(|n| *n == here).unwrap_or(0);
            let j = if dx + dy > 0 { (i + 1) % l.len() } else { (i + l.len() - 1) % l.len() };
            go(win, l[j], now);
            self.fire(l[j], win);
            return;
        }
        if win.dom.nodes[here].tag == "input" {
            if dy > 0 { let n = win.find_in(".tv-g .ti", root); if n != NONE { go(win, n, now) } }
            return;
        }
        let grid = up(here, ".l-tr,.tv-g");
        if grid != NONE {
            let star = win.dom.nodes[here].has_class("fv");
            let m = win.neighbour(here, &win.all(if star { ".fv" } else { ".ti" }, grid), dx, dy);
            if m != NONE { go(win, m, now) } else if dy < 0 { let n = win.find_in(".tout input", root); if n != NONE { go(win, n, now) } }
        }
    }

    fn root(&self, win: &Window) -> Id {
        if self.top().is_some() { win.all(".sf", 0).last().copied().unwrap_or(0) } else if self.mode == Mode::Settings { self.pages_root(win) } else { 0 }
    }

    /// Une surface est ouverte devant l'accueil ou une console : où l'on en est (l'ordinateur, le foyer, ce qui a défilé). `None` : rien
    /// devant (essais, vitrine).
    pub fn covered(&self) -> Option<String> {
        (self.top().is_some() && matches!(self.mode, Mode::Home | Mode::Console)).then(|| format!("{:?} {} {} {} {} {} {}", self.mode, self.console().map_or("", |c| c.id.as_str()), self.machine().id, self.focus, self.shift, self.aside, self.low))
    }
    /// Le foyer est dans la surface de devant.
    pub fn holds(&self, win: &Window) -> bool {
        win.focused() != NONE && win.within(win.focused(), self.root(win))
    }

    fn key_tv(&mut self, k: Key, repeat: bool, win: &mut Window) {
        let here = win.focused();
        let typing = here != NONE && win.dom.nodes[here].tag == "input";
        let own = self.on_console() || self.on_sheet() || self.mode == Mode::Lend;
        match k {
            Key::Left | Key::Right if own && self.nudge(here, k == Key::Right, win) => {}
            Key::Left | Key::Right | Key::Up | Key::Down if own => {
                let (dx, dy) = match k { Key::Left => (-1, 0), Key::Right => (1, 0), Key::Up => (0, -1), _ => (0, 1) };
                if !(typing && dx != 0) && !(self.mode == Mode::Lend && self.walk_launcher(dx, dy, win)) { self.walk_plain(dx, dy, win) }
            }
            Key::Back if typing => match self.step_field(win) { Some(f) => self.step_text(&f, |s| { s.pop(); }), None => self.erase() },
            Key::Escape | Key::Back => self.back(win),
            // Le champ d'un parcours : son clavier, à la croix.
            Key::Enter if typing && self.has_fields() => if let Some(f) = self.step_field(win).filter(|_| !repeat) { self.type_in(&f, win) },
            // Une console n'a pas de clavier : le champ de recherche ouvre celui de l'écran.
            Key::Enter if typing && self.place == Place::Deck && self.top() == Some(Kind::All) => self.type_search(),
            Key::Enter if !typing => {
                if repeat || here == NONE { return }
                let id = win.dom.nodes[here].attr("data-id").unwrap_or("").to_string();
                // Un titre maintenu devient un favori : on attend de savoir.
                if id.starts_with("ti-") && self.machine().role == Role::Host && self.machine().locked().is_none() { self.held = Some((id, self.now)) } else { self.fire(here, win) }
            }
            Key::Left | Key::Right | Key::Up | Key::Down if matches!(self.mode, Mode::Home | Mode::Journey) => {
                let (dx, dy) = match k { Key::Left => (-1, 0), Key::Right => (1, 0), Key::Up => (0, -1), _ => (0, 1) };
                if self.mode == Mode::Journey {
                    if !(typing && dx != 0) { self.walk_step(dx, dy, win) }
                } else if typing {
                    if dy > 0 { let n = win.find(".tout .tv-g .t-it"); if n != NONE { self.land(n, win) } }
                } else {
                    self.walk(dx, dy, win);
                }
            }
            _ => {}
        }
    }

    /// Retour dans un parcours : son bouton, sinon l'app décide.
    fn step_back(&mut self, win: &mut Window) {
        let n = win.find(".q-ret");
        if n != NONE { self.fire(n, win) } else { self.orders.push(Order::Step { act: "retour".into(), value: String::new() }) }
    }

    /// Une page sans rangées : le plus proche dans la direction, dans la feuille ouverte s'il y en a une.
    fn walk_plain(&mut self, dx: i32, dy: i32, win: &mut Window) {
        let root = self.root(win);
        let q = if self.on_sheet() { ".sf button:not([disabled]),.sf input" } else if win.find(".h-dia") != NONE { ".h-dia button:not([disabled]),.h-dia input" } else { ".g-ui button:not([disabled]),.h-ui button:not([disabled])" };
        let l = win.all(q, root);
        let here = win.focused();
        let m = if here == NONE { l.first().copied().unwrap_or(NONE) } else { win.neighbour(here, &l, dx, dy) };
        if m != NONE { self.sound("notch"); win.set_focus(m, true); win.reveal(m, 40.0, 40.0, Some(self.now)); }
    }

    fn back(&mut self, win: &mut Window) {
        if self.top() == Some(Kind::Notice) { return self.notice_act("sfFerme", "") }
        if self.console_back() || self.loan_back() { return }
        match self.mode {
            Mode::Connecting => self.cancel(),
            Mode::Journey => self.step_back(win),
            Mode::Display => self.display_back(),
            _ => match self.top() {
                Some(Kind::Request) => self.answer(crate::near::Reply::No),
                Some(Kind::Notice) => self.orders.push(Order::Notice { act: "ferme".into(), value: String::new() }),
                Some(k) => self.close(k),
                None if self.low || self.focus.starts_with("ti-") || self.focus == "tout" => { self.go("connect", win); }
                // Ailleurs sur l'accueil, Retour remonte d'abord au bouton principal ; de là, il quitte.
                None if self.mode == Mode::Home && !self.desk() => {
                    let n = win.find(self.main());
                    if n == NONE || win.focused() == n || ["connect", "stop"].contains(&self.focus.as_str()) { self.orders.push(Order::Leave) } else { self.land(n, win) }
                }
                None => {}
            },
        }
    }

    fn walk(&mut self, dx: i32, dy: i32, win: &mut Window) {
        let root = self.root(win);
        let mut here = win.focused();
        if here == NONE { here = win.find_in(".t-it.vu", root) }
        let mut l = win.all(".t-it", root);
        if self.top().is_none() { l.retain(|n| { let mut n = *n; while n != NONE { if win.dom.nodes[n].has_class("sf") { return false } n = win.dom.nodes[n].parent } true }) }
        if here == NONE { if let Some(n) = l.first() { self.land(*n, win) } return }
        let row = |mut n: Id| { while n != NONE { let x = &win.dom.nodes[n]; if x.has_class("t-gl") || x.has_class("t-rang") { return n } n = x.parent } NONE };
        let r = row(here);
        if dx != 0 && r != NONE { l.retain(|n| win.within(*n, r)) }
        let mut m = win.neighbour(here, &l, dx, dy);
        if m == NONE {
            if dy < 0 && root != 0 { let q = win.find_in("input", root); if q != NONE { win.set_focus(q, true) } }
            return;
        }
        self.sound("notch");
        // Changer de rangée ramène à l'élément que l'on y avait laissé.
        let g = row(m);
        if dy != 0 && g != NONE && g != r && win.dom.nodes[g].has_class("t-gl") {
            let kept = self.in_row.as_ref().map_or(NONE, |id| win.find_in(&format!("[data-id=\"{id}\"]"), g));
            m = if kept != NONE { kept } else { win.find_in(".t-it", g) };
        }
        self.land(m, win);
    }

    /// Les commandes d'un parcours, à la télécommande : les boutons et les champs, le plus proche dans la direction.
    fn walk_step(&mut self, dx: i32, dy: i32, win: &mut Window) {
        let l: Vec<Id> = win.all(".q-ui button:not([disabled]),.q-ui input", 0).into_iter().filter(|n| !win.dom.nodes[*n].has_class("t-ann") && !win.dom.nodes[*n].has_class("q-voir")).collect();
        let here = win.focused();
        let m = if here == NONE { l.first().copied().unwrap_or(NONE) } else { win.neighbour(here, &l, dx, dy) };
        if m != NONE { self.sound("notch"); win.set_focus(m, true); win.reveal(m, 40.0, 40.0, Some(self.now)); }
    }

    fn go(&mut self, id: &str, win: &mut Window) {
        let root = self.root(win);
        let mut n = win.find_in(&format!("[data-id=\"{id}\"]"), root);
        if n == NONE { n = win.find_in("[data-id=connect],[data-id=stop]", root) }
        if n == NONE { n = win.find_in(".t-it", root) }
        if n != NONE { self.land(n, win) }
    }

    /// Le foyer d'une télé : un seul élément, grand et clair ; la page et les rangées avancent pour qu'il reste entier.
    fn land(&mut self, n: Id, win: &mut Window) {
        win.set_focus(n, true);
        let id = win.dom.nodes[n].attr("data-id").unwrap_or("").to_string();
        if self.top().is_none() && self.salon.is_some() { self.salon_land(&id) }
        if self.top().is_some() || self.mode != Mode::Home {
            win.reveal(n, 40.0, 40.0, Some(self.now));
            return;
        }
        let up = |c: &str| { let mut m = n; while m != NONE && !win.dom.nodes[m].has_class(c) { m = win.dom.nodes[m].parent } m };
        self.low = up("t-autres") != NONE;
        let gl = up("t-gl");
        if gl != NONE {
            self.in_row = Some(id.clone());
            if let Some((x, w, room, full, first)) = win.in_row(n, gl) {
                let a = self.shift;
                let mut to = if x - a < 40.0 { (x - 120.0).max(0.0) } else if x + w - a > room - 110.0 { x + w - room + 230.0 } else { a };
                to = to.min((full - room + 110.0).max(0.0));
                self.shift = if first { 0.0 } else { to };
            }
        }
        let rang = up("t-rang");
        self.aside = match (rang != NONE).then(|| win.in_row(n, rang)).flatten() {
            // Au-delà du sixième ordinateur, la rangée avance.
            Some((x, w, _, full, _)) => {
                let room = self.size.0 - 220.0;
                (if x - self.aside < 0.0 { x } else { self.aside.max(x + w - room) }).clamp(0.0, (full - room).max(0.0))
            }
            None => 0.0,
        };
        self.focus = id;
        self.face_button();
    }

    /// Le bloc se tourne vers le bouton principal quand il a le foyer.
    fn lean(&mut self) -> bool {
        let near = self.focus == "connect" && !self.world.plain;
        self.block.lean_to(if near { -13.0 / 9.0 } else { 0.0 }, if near { -2.0 / 9.0 } else { 0.0 }, false);
        near
    }

    /// Il s'y tourne, et s'en approche.
    fn face_button(&mut self) {
        let near = self.lean();
        self.block.move_to(bloc::near(bloc::home(self.place, self.size, self.wide()), near, self.low), 340.0);
    }

    /// Le bloc droit, même si le bouton principal a le foyer et l'avance (vitrine).
    #[cfg(feature = "vitrine")]
    pub fn straighten(&mut self) {
        // Elles le photographient à la fin du mouvement : il reste un peu de l’angle.
        self.block.lean_to(-13.0 / 9.0 * 0.04, -2.0 / 9.0 * 0.04, false);
        let near = self.focus == "connect" && !self.world.plain;
        self.block.set_place(bloc::near(bloc::home(self.place, self.size, self.wide()), near, self.low));
    }

    // MARK: L'heure

    /// Avance jusqu'à `now`. Vrai : quelque chose attend encore son heure.
    pub fn tick(&mut self, now: f64) -> bool {
        self.now = now;
        self.advance();
        self.brighten();
        if let Some(b) = &mut self.board { b.tick(now) }
        self.gather();
        self.pages_tick();
        self.tele_tick();
        self.pads_tick();
        self.salon_tick();
        let due: Vec<Later> = { let (a, b) = self.timers.drain(..).partition(|t| t.0 <= now); self.timers = b; let mut a: Vec<(f64, Later)> = a; a.sort_by(|x, y| x.0.total_cmp(&y.0)); a.into_iter().map(|t| t.1).collect() };
        for l in due {
            match l {
                Later::ToastEnds => if let Some(t) = &mut self.toast { t.closing = Some(now) },
                Later::Dawn => {
                    self.dawn = None;
                    if self.mode == Mode::Home { self.block.beam(0.0, 320.0) }
                }
                Later::Launch(t) => if self.mode == Mode::Home {
                    let machine = self.machine().id.clone();
                    self.reading = Some((machine.clone(), t));
                    self.orders.push(Order::Reread { machine });
                },
                Later::Say(i, t) => self.say(i, t),
                Later::Backdrop(b) => self.backdrop = Some(b),
                Later::Look => {}
                Later::Chosen => self.enter_waited(),
                Later::Session => if self.mode == Mode::Lend {
                    // On entre dans l'image, comme dans une session.
                    self.mode = Mode::Session;
                    self.block.open();
                    self.block.video_ready();
                },
                Later::Countdown => {
                    self.ask_left = self.ask_left.saturating_sub(1);
                    if self.ask_left == 0 {
                        // Une vraie demande s'éteint chez l'ordinateur : rien à lui dire.
                        if self.ask.as_ref().is_none_or(|a| a.told.is_none()) { self.orders.push(Order::Answer(String::new(), crate::near::Reply::No)) }
                        self.close(Kind::Request);
                        self.say("horloge", tx("link.titles.request.expire").into());
                    } else {
                        self.later(1000.0, Later::Countdown);
                    }
                }
            }
        }
        let ended = if self.reduced { 90.0 } else { CLOSING + 30.0 };
        self.layers.retain(|l| l.closing.is_none_or(|t| now - t < ended));
        if self.toast.as_ref().is_some_and(|t| t.closing.is_some_and(|c| now - c >= ended)) { self.toast = None }
        if self.ghost.as_ref().is_some_and(|g| now - g.1 >= 90.0) { self.ghost = None }
        if self.entered.is_some_and(|t| now - t > 500.0) { self.entered = None }
        if self.passing.is_some_and(|p| now - p.0 > 700.0) { self.passing = None }
        if self.flight.as_ref().is_some_and(|f| now - f.since >= FLIGHT + LANDED || f.dropped.is_some_and(|d| now - d >= 120.0)) { self.flight = None }
        if self.grown.as_ref().is_some_and(|g| now - g.2 >= 560.0) { self.grown = None }
        if let Some((id, t)) = self.held.clone() && now - t >= HOLD {
            self.held = None;
            self.favourite(id.trim_start_matches("ti-"));
        }
        // Le bloc est ouvert : la session a l'écran.
        use kybernow_rules::block::Phase;
        // Refermé, il retrouve le bouton choisi pendant qu'il se fermait.
        let closed = self.block.beam_and_opening().1 == 0.0;
        if closed && !std::mem::replace(&mut self.closed, closed) && !self.desk() && self.mode == Mode::Home && self.dawn.is_none() { self.lean(); }
        self.closed = closed;
        if self.block.phase() == Phase::Rest && let Some(t) = self.landing.take() {
            self.settle();
            self.say("ok", t);
        }
        if self.mode == Mode::Connecting && matches!(self.block.phase(), Phase::Inside | Phase::Handing | Phase::Gone) {
            self.mode = if self.screen_of.is_some() { Mode::Display } else { Mode::Session };
            if self.mode == Mode::Display { self.screen_from = now; self.stir_display() } else { self.want = None }
        }
        self.landing.is_some() || !self.timers.is_empty() || self.held.is_some() || !self.layers.iter().all(|l| l.closing.is_none()) || self.mode == Mode::Connecting
    }

    /// Ce que la session demande passe avec le reste.
    fn gather(&mut self) {
        let Some(b) = &mut self.board else { return };
        let remote = self.remote;
        self.orders.extend(b.sounds.drain(..).filter(|s| *s != "notch" || remote).map(Order::Sound));
        self.orders.extend(b.out.drain(..).map(Order::Session));
    }

    /// La prochaine fois que quelque chose doit changer sans geste, en millisecondes d'ici.
    pub fn next(&self) -> f64 {
        let mut t = self.timers.iter().map(|t| t.0).fold(f64::INFINITY, f64::min);
        if let Some(b) = &self.board { t = t.min(b.next()) }
        if self.pads_leaving() { t = self.now }
        if let Some((_, h)) = &self.held { t = t.min(h + HOLD) }
        // Un décompte change à chaque seconde ronde.
        if let Some(e) = self.counting() { t = t.min(self.now + (e - self.now - 1.0).rem_euclid(1000.0) + 1.0) }
        if self.pouring() { t = self.now }
        if self.mode == Mode::Connecting { t = t.min(self.now + 60.0) }
        t = t.min(self.pages_next()).min(self.tele_next());
        for l in &self.layers { if let Some(c) = l.closing { t = t.min(c + CLOSING + 30.0) } }
        if self.case_moving() || self.dawning().is_some_and(|t| t >= 0.0) { t = self.now }
        (t - self.now).max(0.0)
    }

    // MARK: L'écran

    fn home(&self) -> Home {
        let m = self.machine();
        let f = &self.focus;
        let ready = m.entries();
        let opened = m.locked().is_none() && ready.first().is_some_and(|e| e.opened);
        let shelf = match &m.titles {
            Titles::Hidden => Shelf::Hidden,
            Titles::Reading => Shelf::Reading,
            Titles::Empty => Shelf::Empty,
            Titles::Ready(l) => {
                let first = opened.then(|| (l[0].title.clone(), l[0].big.clone()));
                Shelf::Ready { titles: l.iter().skip(first.is_some() as usize).map(|e| e.title.clone()).collect(), resume: first }
            }
        };
        let legend = if self.desk() { m.note.clone() } else {
            f.strip_prefix("ti-").and_then(|t| ready.iter().find(|e| e.title.id == t)).map_or(String::new(), |e| [e.title.name.as_str(), &e.title.source, &e.title.when].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" · "))
        };
        let near = |x: &Machine| self.desk() && x.list == m.list || !self.desk();
        Home {
            computer: Computer { state: m.seen(self.wake), ..m.card() },
            role: m.role,
            looks: m.locked(),
            said: m.said.clone(),
            lent: matches!(m.state, State::Lent(_)),
            profile: m.profile,
            shelf,
            only_apps: m.only_apps(),
            planned: self.planned.as_ref().and_then(|t| ready.iter().find(|e| e.title.id == *t)).map(|e| e.title.name.clone()),
            lists: self.world.lists.clone(),
            list: m.list,
            others: self.world.machines.iter().enumerate().filter(|(i, x)| (*i != self.at || m.role != Role::Host) && x.role == Role::Host && near(x)).map(|(i, x)| (i, x.card())).collect(),
            console: self.world.console.clone(),
            account: self.world.account.as_ref().map_or_else(|| tx("link.home.connectAccount").to_string(), |a| a.0.clone()),
            menu: match self.top() { Some(Kind::Account) => Some(Menu::Account), Some(Kind::Add) => Some(Menu::Add), _ => None },
            keys: "Ctrl K".into(),
            focus: f.clone(),
            shift: self.shift,
            aside: self.aside,
            dragged: self.finger.is_some() && self.slide.as_ref().is_some_and(|s| s.row),
            legend,
            low: self.low,
            fresh: self.entered.is_some(),
            commands: if self.wake == Wake::None { m.commands.clone() } else { Vec::new() },
            keeps_profiles: m.keeps_profiles,
            update: self.world.update.clone(),
            card: self.world.card && self.world.account.is_none(),
            plain: self.world.plain,
            os: self.os,
            problem: m.problem.clone().filter(|_| self.wake == Wake::None),
            // À la télé, la carte du compte est un bandeau.
            banner: m.banner.clone().or_else(|| {
                let t = |k: &str| tx(&format!("link.start.{k}")).to_string();
                (!self.desk() && m.said.is_none() && self.world.card && self.world.account.is_none()).then(|| Banner {
                    kind: "carte",
                    title: t("accountHint.findYourComputersEverywhere"),
                    text: t("accountHint.onAllYourDevicesEven"),
                    acts: vec![Command { act: "compte", label: t("account.connectAnAccount"), main: true, ..Command::default() }, Command { act: "sanscarte", label: t("common.later"), ..Command::default() }],
                })
            }),
        }
    }

    fn all(&self) -> All {
        let m = self.machine();
        let mut sources = vec![("tout".to_string(), tx("link.titles.sources.tout").to_string())];
        for k in kybernow_rules::titles::present(m.entries().iter().map(|e| e.source.as_str())) {
            sources.push((k.into(), tx(&format!("link.titles.sources.{k}")).into()));
        }
        All { looks: m.locked().is_some(), computer: m.name.clone(), only_apps: m.only_apps(), query: self.query.clone(), sources, source: self.source.clone(), titles: self.wanted().into_iter().take(self.poured).map(|e| e.title.clone()).collect(), focus: self.layer_focus.clone() }
    }

    /// La page change : l'ancienne s'efface pendant que la neuve entre.
    fn pass(&mut self, back: bool) {
        self.ghost = (!self.reduced).then(|| (self.body.clone(), self.now));
        self.passing = Some((self.now, back));
    }

    fn layer(&self, k: Kind) -> Layer {
        let (p, f) = (self.place, self.layer_focus.as_str());
        match k {
            Kind::Account => vue::account_menu(&self.world.account.iter().chain(&self.world.more_accounts).cloned().collect::<Vec<_>>()),
            Kind::Add => vue::add_menu(),
            Kind::All => if self.desk() { vue::all_desk(&self.all()) } else { vue::all_tv(&self.all()) },
            Kind::Search => self.search_layer(),
            Kind::Notice => self.last_notice.as_ref().map_or_else(|| notice(&Notice::Busy { title: String::new() }, p, f), |n| notice(n, p, f)),
            Kind::Sheet => self.sheet_layer(),
            Kind::Player => self.player_layer(),
            Kind::AsDisplay => {
                let list = self.machine().list;
                let l: Vec<Computer> = self.world.machines.iter().filter(|m| m.list == list && self.can_take(m)).map(Machine::card).collect();
                vue::as_display(&l, &self.display.0, self.display.1, p, f)
            }
            Kind::Keys => self.keys_layer(),
            Kind::Request => {
                let a = self.ask.clone().or_else(|| self.last_ask.clone()).unwrap_or(Ask { id: String::new(), display: false, computer: String::new(), from: String::new(), stops: Vec::new(), told: None });
                // La demande connaît l'ordinateur par son identifiant ; la personne, par son nom.
                let n = self.world.machines.iter().find(|m| m.id == a.computer).map_or(a.computer.as_str(), |m| &m.name);
                vue::request(&vue::Request { display: a.display, computer: n, from: &a.from, seconds: self.ask_left, told: a.told.as_ref().map(|t| (t.0, &t.1)), stops: &a.stops }, p, f)
            }
        }
    }

    fn screen(&mut self) -> Html {
        let wide = self.wide();
        let name = || self.machine().name.clone();
        let body = match self.mode {
            Mode::Home => {
                let h = self.home();
                if self.desk() { vue::desk(&h) } else { let hint = self.focus.starts_with("ti-") && h.role == Role::Host && h.looks.is_none(); vue::tv(&h, self.pad.map_or_else(|| vue::tv_hints(hint), |p| manette::home(p, if self.off() && self.wake != Wake::Asked { "wake" } else if self.machine().commands.iter().any(|c| c.main && c.act == "reprendreici" || c.act == "stopreprend") { "select" } else { "connect" }, hint, self.os))) }
            }
            Mode::Console => self.console_body(),
            Mode::Lend => self.loan_body(),
            Mode::Connecting if self.ps.playing => self.console_body(),
            Mode::Connecting => {
                let title = self.title.as_ref().and_then(|t| self.machine().entries().iter().find(|e| e.title.id == *t)).map(|e| e.title.name.clone());
                let n = self.screen_of.as_ref().and_then(|s| self.world.machines.iter().find(|m| m.id == s.0)).map(|m| m.name.clone()).or_else(|| self.called.clone()).unwrap_or_else(name);
                vue::connecting(&n, title.as_deref(), &vue::Steps { at: self.step, slow: self.slow, restarting: self.restarting, light: None }, &vue::computer_steps(), self.place, wide)
            }
            Mode::Journey => self.step_page().zip(self.journey.as_ref()).map_or(Html::default(), |(p, j)| p.html(&j.form, self.place)),
            Mode::Settings if self.pads.is_some() => self.pads.as_ref().unwrap().board.html(self.reduced),
            Mode::Settings if self.salon.is_some() => self.salon_html(),
            Mode::Settings => if self.tele.is_some() { self.tele_html() } else { self.pages_html() },
            Mode::Session => html!("<div class=\"{}\" data-mode=\"session\"></div>", if self.desk() { "l-ui" } else { "t-ui" }),
            Mode::Display => self.display_body(),
        };
        self.body = body.clone();
        // L'ancien contenu s'efface dans l'écran même, pendant que le neuf entre.
        let mut body = body.0;
        if let Some((h, t)) = &self.ghost {
            let inner = h.0.split_once('>').map_or("", |x| x.1);
            let ghost = html!("<div class=\"m-fantome\" data-mouv=\"fantome\" data-t=\"{}\" data-sens=\"{}\">{}</div>", t, if self.passing.is_some_and(|p| p.1) { "-1" } else { "1" }, Html(inner.strip_suffix("</div>").unwrap_or(inner).to_string()));
            body.truncate(body.rfind("</div>").unwrap_or(body.len()));
            body += &ghost.0;
            body += "</div>";
        }
        if let (Mode::Journey | Mode::Console | Mode::Lend, Some((t, back))) = (self.mode, self.passing) {
            let items = match self.mode { Mode::Journey => ".q-col>*,.q-m .q-ban", Mode::Console => ".l-col>*,.l-bas>*,.g-reg nav>*,.g-pg>*", _ => ".h-col>*,.h-act>*" };
            body = body.replacen("<div ", &format!("<div data-mouv=\"passe\" data-t=\"{t}\" data-sens=\"{}\" data-items=\"{items}\" ", if back { -1 } else { 1 }), 1);
        }
        if !self.has_fields() { self.typing = None }
        let typing = self.typing_html().filter(|_| self.mode != Mode::Lend);
        let over = self.over();
        let grown = self.grown.as_ref().map(|(r, p, t)| html!("<img class=\"grandit\" src=\"{}\" data-mouv=\"grandit\" data-t=\"{}\" data-de=\"{} {} {} {}\"></img>", p, t, r[0], r[1], r[2], r[3]));
        let toast = self.toast.as_ref().map(|t| vue::toast(t.icon, &t.text, t.closing.unwrap_or(t.since), t.closing.is_some()));
        let flight = self.flight.as_ref().map(|f| {
            let (s, x, y) = (f.to[2], f.to[0] - f.to[2] / 2.0, f.to[1] - f.to[2] / 2.0);
            html!("<div class=\"envol\" style=\"left:{}px;top:{}px;width:{}px;height:{}px\" data-mouv=\"envol\" data-t=\"{}\" data-fin=\"{}\" data-de=\"{} {} {} {}\"><img src=\"{}\"></img></div>", x, y, s, s, f.since, f.dropped.map_or(String::new(), |d| d.to_string()), f.from[0], f.from[1], f.from[2], f.from[3], f.cover)
        });
        // Une feuille des consoles par-dessus une autre page de la télé garde ses tailles.
        let over = if !self.desk() && self.on_sheet() && !self.on_console() { over.map(|o| html!("<div class=\"g-tele\">{}</div>", o)) } else { over };
        html!("{}{}{}{}{}{}", Html(body), grown, flight, over, typing, toast)
    }

    /// Ce qui est ouvert par-dessus.
    pub(super) fn over(&self) -> Option<Html> {
        let layers: Vec<vue::Shown> = self.layers.iter().map(|l| vue::Shown { layer: self.layer(l.kind), since: l.closing.unwrap_or(l.since), closing: l.closing.is_some(), from: l.from }).collect();
        vue::layers(layers, if !self.desk() && self.last_notice.is_some() && self.layers.iter().any(|l| l.kind == Kind::Notice) { "tele" } else { "" })
    }

    /// Le gabarit de l'écran, à cette heure.
    pub fn html(&mut self) -> Html {
        if self.case.is_some() { return self.case_html() }
        if let Some(t) = self.dawning().filter(|t| *t < DAWN) { return self.dawn_html(t) }
        if self.mode == Mode::Session && (self.board.is_some() || !self.under.is_empty()) {
            let h = html!("<div class=\"ecran nuit\">{}{}</div>", self.under, self.board.as_ref().map(Board::html));
            let h = if self.place == Place::Deck { html!("<div class=\"dk-w\">{}</div>", h) } else { h };
            return html!("<html class=\"sombre\"><body><section class=\"scene on\" data-scene=\"session-app\">{}</section></body></html>", h);
        }
        let body = self.screen();
        let open = self.block.beam_and_opening().1 > 0.0 && !self.block.joining();
        let margin = bloc::margin(self.place, self.size);
        if self.on_console() { return crate::vues::consoles::stage(self.place, self.dark, margin, self.console_mode(), open, body) }
        if self.posed() {
            let h = html!("<div class=\"ecran nuit\">{}</div>", self.board.as_ref().map(Board::html));
            return self.loan_stage(open, body, Some(if self.place == Place::Deck { html!("<div class=\"dk-w\">{}</div>", h) } else { h }));
        }
        if self.mode == Mode::Lend { return self.loan_stage(open, body, None) }
        if let (Mode::Journey, Some(p)) = (self.mode, self.step_page()) {
            return vues::stage(Stage { place: self.place, dark: self.dark, tint: self.machine().tint, block: Some(open), scene: "ajouter", body, journey: Some(p.shell_class()), legend: false, class: "", margin });
        }
        if self.mode == Mode::Settings && self.pads.is_none() && self.salon.is_some() {
            return vues::stage(Stage { place: self.place, dark: true, tint: self.machine().tint, block: None, scene: "tv", body, journey: None, legend: true, class: "", margin });
        }
        if self.mode == Mode::Settings && self.pads.is_some() {
            // Dessinée pour la télé ; au bureau, la fenêtre prend son échelle ([`Ui::on_pads`]).
            let (place, margin) = if self.desk() { (Place::Tv, bloc::margin(Place::Tv, self.size)) } else { (self.place, margin) };
            return vues::stage(Stage { place, dark: true, tint: Tint::Spectre, block: None, scene: "manettes", body, journey: None, legend: false, class: "", margin });
        }
        if let (Mode::Settings, Some(p)) = (self.mode, &self.tele) {
            let tint = if p.on.app { Tint::Spectre } else { self.machine().tint };
            return vues::stage(Stage { place: self.place, dark: true, tint, block: None, scene: "tvset", body, journey: None, legend: false, class: if self.small { "fige" } else { "" }, margin });
        }
        if let (Mode::Settings, Some(p)) = (self.mode, &self.pages) {
            let tint = if p.on.app { Tint::Spectre } else { self.machine().tint };
            return vues::stage(Stage { place: self.place, dark: self.dark, tint, block: None, scene: if p.on.app { "settings" } else { "computer" }, body, journey: None, legend: false, class: match (p.on.app, self.small) { (true, _) => "rg rg-app", (_, true) => "rg fige", _ => "rg" }, margin });
        }
        vues::stage(Stage { place: self.place, dark: self.dark, tint: self.machine().tint, block: Some(open), scene: if self.desk() { "link" } else { "tv" }, body, journey: None, legend: self.pad.is_some(), class: "", margin })
    }

    /// Met l'écran à jour et le dessine ; rend les cadres redessinés.
    pub fn frame(&mut self, win: &mut Window, now: f64) -> Vec<Frame> {
        self.update(win, now);
        win.paint(now)
    }

    /// Met l'écran à jour, sans dessiner.
    pub fn update(&mut self, win: &mut Window, now: f64) {
        self.tick(now);
        self.watch_list();
        self.watch_titles();
        self.watch_loan();
        let all = if self.is_open(Kind::All) { format!("{}|{}|{}", self.machine().id, self.source, self.query) } else { String::new() };
        if self.pour != all { (self.pour, self.poured) = (all, PIECE) } else if self.pouring() { self.poured += PIECE }
        win.mark_focus = self.pads.is_some() || !self.desk() && (self.mode == Mode::Journey || self.case.is_some() || self.typing.is_some() || self.pads.is_some() || self.salon.is_some() || self.top() == Some(Kind::Keys)) || self.loan_view() == Some(crate::vues::pret::View::Launcher);
        if self.in_session() && self.board.is_some() {
            // Un avis arrivé sans qu'on l'ait demandé ne prend pas le foyer.
            let want = self.want.take().filter(|_| self.loan_held);
            // La barre se mesure, puis le panneau se place : quelques mises en page de suite, seulement quand quelque chose change.
            for _ in 0..8 {
                let h = self.html();
                win.lay(&h, now);
                if !self.board.as_mut().is_some_and(|b| b.settle(win)) { break }
            }
            if let Some(n) = want.and_then(|q| q.lines().find_map(|q| win.all(q, 0).into_iter().next())) {
                win.set_focus(n, true);
                let h = self.html();
                win.lay(&h, now);
            }
            self.gather();
            return;
        }
        self.pages_pictures();
        self.tele_pictures();
        for _ in 0..3 {
            let h = self.html();
            win.lay(&h, now);
            let before = self.chosen();
            self.drawn = Some((self.machine().id.clone(), self.world.machines.iter().map(|m| m.id.clone()).collect()));
            self.pages_scroll(win);
            if self.pads.is_none() { self.tele_follow(win) }
            self.salon_follow(win);
            let chosen = win.focused();
            // Un élément vient d'apparaître : il prend le foyer.
            // Plusieurs souhaits, un par ligne : le premier qui existe.
            if let Some(q) = self.want.take() {
                // L'ancienne page, qui s'efface encore, ne compte pas.
                let old = |win: &Window, mut n: Id| { while n != NONE && !win.dom.nodes[n].has_class("m-fantome") { n = win.dom.nodes[n].parent } n != NONE };
                if let Some(first) = q.lines().find_map(|q| win.all(q, 0).into_iter().find(|n| !old(win, *n))) {
                    if self.desk() { win.set_focus(first, self.keyboard || self.top() == Some(Kind::Notice) || win.dom.nodes[first].tag == "input") } else if self.case.is_some() { win.set_focus(first, true) } else { self.land(first, win) }
                }
            } else if !self.desk() && win.focused() == NONE && self.mode == Mode::Home && self.top().is_none() && self.case.is_none() {
                let id = self.focus.clone();
                self.go(&id, win);
            }
            // À la télé, une page garde toujours un choix : la télécommande n'aurait plus rien à presser.
            if !self.desk() && self.mode == Mode::Journey && self.case.is_none() && self.top().is_none() && win.focused() == NONE && let Some(n) = parcours::FIRST.lines().find_map(|q| win.all(q, 0).into_iter().next()) {
                self.land(n, win);
            }
            // De même sur la page des manettes : un bouton peut partir pendant qu'on le montre.
            if self.on_pads() && self.top().is_none() && win.focused() == NONE && let Some(n) = win.all(manettes::FIRST, 0).into_iter().next() {
                win.set_focus(n, true);
            }
            if std::mem::take(&mut self.show_choice) {
                let n = win.find(".pal [aria-selected=true]");
                if n != NONE { win.reveal(n, if self.pal.on == 0 { 44.0 } else { 4.0 }, 6.0, None); }
            }
            if self.top().is_some() {
                let n = win.focused();
                self.layer_focus = if n == NONE { String::new() } else { win.dom.nodes[n].attr("data-id").unwrap_or("").to_string() };
            }
            // Un choix qui vient de changer se voit dès cette image ; sinon le gabarit ne se refait pas : avec trois cents
            // titres, c'est le plus long.
            // Une page de réglages, elle, se replace en se dessinant.
            let pages = self.pages.is_some() || self.tele.is_some() || self.salon.is_some() || self.pads.is_some();
            if win.focused() == chosen && (!pages && self.chosen() == before || self.html().0 == h.0) { break }
        }
    }

    /// Des titres de « Tout voir » attendent leur tour.
    fn pouring(&self) -> bool {
        self.is_open(Kind::All) && self.poured < self.machine().entries().len() && self.poured < self.wanted().len()
    }

    /// Ce que la mise en page peut changer du gabarit : ce qui est choisi, et ce qui avance pour le montrer.
    fn chosen(&self) -> (String, String, [f32; 2], bool) {
        (self.focus.clone(), self.layer_focus.clone(), [self.shift, self.aside], self.low)
    }
}
