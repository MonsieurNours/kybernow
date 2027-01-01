//! Menu de l'icône près de l'horloge (docs/link-ui.md, « Icône près de
//! l'horloge ») : ce qu'il montre selon l'état de l'app, de haut en bas. Sans
//! rien de Windows, pour se tester sur le Mac : `ui.rs` donne l'état
//! ([`State`]), `tray.rs` en fait un menu de Windows et rend à `ui.rs` la
//! commande choisie ([`Cmd`]).

use kybernow_core::share::ShareRole;

/// Textes : clé du catalogue de l'app (`src/i18n/`) et paramètres.
pub type Tr<'a> = &'a dyn Fn(&str, &[(&str, &str)]) -> String;

/// Ce que fait une ligne du menu.
/// Les commandes d'une session portent l'ordinateur de la session : la
/// session active peut changer entre l'ouverture du menu et le choix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    Fullscreen(String),
    /// Mode de la souris de la session (`auto`, `bureau`, `jeu`), gardé pour l'ordinateur.
    Mouse(String, &'static str),
    Statistics(String),
    /// « Raccourcis » : la liste des raccourcis, sur l'image de la session.
    Shortcuts(String),
    /// « Enregistrer la session » ou « Arrêter l'enregistrement (02:14) ».
    Recording(String),
    Disconnect(String),
    /// Sa fenêtre passe devant (plusieurs ordinateurs).
    Show(String),
    /// « Garder le son » allumé ou éteint pour cette session.
    KeepSound(String),
    /// « HDR » coché ou décoché pour cette session (gardé pour l'ordinateur).
    Hdr(String),
    Connect(String),
    /// « Regarder » (droit « Regarder » d'un compte KyberNow).
    Watch(String),
    Wake(String),
    Retry(String),
    /// « Reprendre » un ordinateur prêté ; vrai : tout de suite, pendant le préavis.
    TakeBack(String, bool),
    /// Une demande d'emprunt : l'ordinateur, la demande, acceptée ou non.
    Answer(String, String, bool),
    /// Un jeu ou une app : l'ordinateur, le titre.
    Title(String, String),
    /// Ordinateur et profil (`jeu`, `bureau`, `max`).
    Profile(String, &'static str),
    Settings(String),
    Admin(String),
    Restart(String),
    Update(String),
    Open,
    Add,
    /// « Rejoindre avec un code » (KyberNow Share).
    Join,
    AppSettings,
    CheckUpdates,
    /// La version de l'app qui attend s'installe.
    Install,
    /// « Plus tard » : la mise à jour de l'app ne se propose plus dans l'icône jusqu'au prochain lancement.
    Later,
    /// Compte KyberNow (sa clé) : « Changer de compte ».
    SwitchAccount(String),
    /// « Gérer le compte » : sa page sur le relais, dans le navigateur.
    ManageAccount(String),
    /// « Se déconnecter » : confirmé dans l'accueil.
    SignOutAccount(String),
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    None,
    Check,
    /// Coche ronde : un choix parmi plusieurs (profil, souris).
    Radio,
}

/// Point de couleur devant un ordinateur (couleurs d'état de
/// brand/v2/tokens/kybernow.css) : la couleur double le texte de l'état,
/// elle ne le remplace pas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dot {
    /// En ligne : `--kn-ok`.
    Ok,
    /// Hors ligne : `--kn-bad`.
    Bad,
    /// Réveil en cours : `--kn-warn`.
    Warn,
    /// Recherche : `--kn-faint`.
    Faint,
}

impl Dot {
    /// La couleur, sur un menu sombre ou clair.
    pub fn rgb(self, dark: bool) -> [u8; 3] {
        match (self, dark) {
            (Dot::Ok, true) => [0x4c, 0xd6, 0x8a],
            (Dot::Ok, false) => [0x13, 0x8a, 0x4e],
            (Dot::Bad, true) => [0xff, 0x6b, 0x6b],
            (Dot::Bad, false) => [0xc9, 0x3a, 0x3a],
            (Dot::Warn, true) => [0xf5, 0xb8, 0x41],
            (Dot::Warn, false) => [0xa8, 0x6a, 0x00],
            (Dot::Faint, true) => [0x65, 0x73, 0x7e],
            (Dot::Faint, false) => [0x74, 0x82, 0x8d],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// Une ligne ; sans `cmd`, elle ne fait rien (en-tête, mesures, état en cours).
    Line { text: String, cmd: Option<Cmd>, enabled: bool, mark: Mark, default: bool },
    /// Un sous-menu ; `key` : l'ordinateur qu'il concerne (refait à son
    /// ouverture) ; `dot` : son état en couleur.
    Sub { text: String, key: Option<String>, checked: bool, dot: Option<Dot>, items: Vec<Item> },
    Separator,
}

impl Item {
    fn line(text: String, cmd: Option<Cmd>) -> Item {
        let enabled = cmd.is_some();
        Item::Line { text, cmd, enabled, mark: Mark::None, default: false }
    }

    /// Une ligne inactive.
    fn inactive(text: String) -> Item {
        Item::line(text, None)
    }

    pub fn text(&self) -> &str {
        match self {
            Item::Line { text, .. } | Item::Sub { text, .. } => text,
            Item::Separator => "",
        }
    }
}

/// Une session en cours.
#[derive(Debug, Clone, Default)]
pub struct Session {
    pub id: String,
    pub name: String,
    /// Mesures de la barre de session, à la seconde.
    pub latency_ms: Option<f64>,
    pub fps: Option<u64>,
    /// Débit demandé à l'ordinateur.
    pub mbps: Option<u32>,
    pub fullscreen: bool,
    /// Plusieurs écrans : les fenêtres restent en plein écran, « Plein écran »
    /// n'est pas proposé.
    pub multi: bool,
    /// Mode de la souris de l'ordinateur : `auto`, `bureau` ou `jeu`.
    pub mouse: String,
    /// « Garder le son » (plusieurs ordinateurs).
    pub keep_sound: bool,
    /// HDR (docs/hdr.md) : la ligne « HDR » cochable, quand un écran de la
    /// session est HDR et que le HDR est possible (`Some(allumé)`).
    pub hdr: Option<bool>,
    /// Session d'invité (KyberNow Share) : son rôle. `name` est alors
    /// l'ordinateur qui partage, pas un ordinateur de l'app ; ni profil ni
    /// réglages, la souris seulement avec le clavier et la souris, et
    /// « Quitter le partage » à la place de « Se déconnecter ».
    pub guest: Option<ShareRole>,
    /// Regarder avec un compte (session d'invité) : son titre (« Regarder
    /// {nom} ») et « Arrêter de regarder », mots du cœur. Sans `guest` : ce
    /// PC est un écran en plus (« Écran de droite de {nom} », « Arrêter »).
    pub watch: Option<WatchSession>,
    /// Enregistrement de la session (hôte, Station qui enregistre) : la ligne
    /// du cœur (« Enregistrer la session », « Arrêter l'enregistrement
    /// (02:14) ») et si elle est choisissable (coupé dans Admin : inactive).
    pub recording: Option<(String, bool)>,
    /// Depuis combien de secondes la session s'enregistre.
    pub recorded: Option<u64>,
    /// Sa dernière image, pour le panneau.
    pub picture: Option<String>,
    /// Session d'emprunt : l'ami qui prête, et le temps qui reste (« 1 h 20 min »).
    pub borrow: Option<Borrow>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Borrow {
    pub host: String,
    pub left: Option<String>,
}

/// Les mots d'une session de qui regarde (catalogue du cœur).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WatchSession {
    pub title: String,
    pub stop: String,
}

/// « Regarder » sur un ordinateur d'un compte (droit `view`, docs/link-ui.md,
/// « Comptes KyberNow ») : `only` (sans le droit « Ouvrir le bureau ») il
/// remplace « Se connecter » ; sinon il suit « Se connecter ». `word` :
/// « Regarder », mot du cœur.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Watch {
    pub only: bool,
    pub word: String,
}

/// Redémarrage ou mise à jour de la Station en cours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Busy {
    Restarting,
    Updating,
}

/// La Station d'un ordinateur (0.5.0 et suivantes : redémarrage et mise à
/// jour depuis l'app).
#[derive(Debug, Clone, Default)]
pub struct Station {
    pub busy: Option<Busy>,
    /// Version qui s'installe depuis un appareil.
    pub update: Option<String>,
}

/// Un ordinateur, dans l'ordre de l'accueil.
#[derive(Debug, Clone, Default)]
pub struct Computer {
    pub id: String,
    pub name: String,
    /// `None` : pas encore de réponse (« Recherche… »).
    pub online: Option<bool>,
    /// Joignable seulement par le relais (« Hors de chez vous », docs/relais.md) :
    /// `online` est alors vrai, on peut s'y connecter ; ni Admin dans le navigateur
    /// (l'interface d'Admin ne passe jamais par le relais), ni redémarrage de la Station.
    pub away: bool,
    /// Par le relais : l'ordinateur n'est joignable que par lui (`away`), ou une session de
    /// cet ordinateur y passe. Admin refuse alors le redémarrage et la mise à jour de la
    /// Station : le menu ne les propose pas.
    pub via_relay: bool,
    /// Par le relais : redémarrer et mettre à jour la Station, si elle l'ouvre à cet appareil par ce chemin.
    pub far: (bool, bool),
    /// `jeu`, `bureau`, `max`.
    pub profile: String,
    /// Les réglages s'écartent du profil : « Personnalisé ».
    pub custom: bool,
    /// L'app connaît ses cartes réseau : « Réveiller l'ordinateur ».
    pub can_wake: bool,
    pub waking: bool,
    /// L'ordinateur qui a envoyé la demande de réveil.
    pub waking_by: Option<String>,
    /// `None` : Station trop ancienne, ou pas encore vue.
    pub station: Option<Station>,
    /// Ordinateur d'un compte avec le droit « Regarder » : « Regarder ».
    pub watch: Option<Watch>,
    /// Prêté à un ami.
    pub lent: Option<Lent>,
    /// Sa dernière image, à l'adresse que les pages de l'app savent lire.
    pub picture: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lent {
    pub name: String,
    /// « 22:00 » ; `None` : sans fin prévue.
    pub until: Option<String>,
    /// Le préavis court déjà : « Reprendre » le finit tout de suite.
    pub ending: bool,
}

/// Une demande d'emprunt qui attend la réponse de l'hôte.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ask {
    pub computer: String,
    pub request: String,
    /// « Sam veut emprunter l'ordinateur », puis les conditions.
    pub title: String,
    pub text: String,
}

/// Un jeu ou une app ouvert récemment, sur l'un des ordinateurs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recent {
    pub computer: String,
    pub on: String,
    pub title: String,
    pub name: String,
    pub image: Option<String>,
    /// Sans image : ses initiales, et la couleur de son dessin.
    pub initials: String,
    pub tint: u8,
}

#[derive(Debug, Clone, Default)]
pub struct State {
    /// Les sessions en cours, dans l'ordre d'ouverture (plusieurs ordinateurs).
    pub sessions: Vec<Session>,
    /// L'ordinateur de la session active (celle de la fenêtre au premier plan).
    pub active: Option<String>,
    /// Quatre ordinateurs sont déjà en session (ou s'y connectent) : « Se
    /// connecter » est inactif.
    pub full: bool,
    pub computers: Vec<Computer>,
    /// Version de l'app qui attend d'être installée.
    pub app_update: Option<String>,
    /// Les comptes KyberNow connectés sur ce PC.
    pub accounts: Vec<Account>,
    /// Les ordinateurs dont la session s'ouvre.
    pub connecting: Vec<String>,
    /// « Raccourcis » (texte du cœur, `shortcuts.entry`), après « Statistiques ».
    pub shortcuts: String,
    /// Les demandes d'emprunt, et les quatre derniers jeux et apps de tous les ordinateurs.
    pub asks: Vec<Ask>,
    pub recents: Vec<Recent>,
}

/// Un compte KyberNow connecté : « Compte : {nom} ».
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Account {
    /// `Account::key` du cœur.
    pub key: String,
    /// Le nom, sinon l'e-mail.
    pub name: String,
}

impl State {
    /// La session de la fenêtre active (la première à défaut).
    pub fn active_session(&self) -> Option<&Session> {
        self.active.as_ref().and_then(|id| self.session(id)).or_else(|| self.sessions.first())
    }

    /// La session de cet ordinateur.
    pub fn session(&self, id: &str) -> Option<&Session> {
        self.sessions.iter().find(|s| s.id == id)
    }
}

/// Dans l'ordre de l'accueil ; Auto sans test gardé ouvre le panneau du test.
pub const PROFILES: [&str; 4] = ["jeu", "bureau", "max", "auto"];
/// Dans l'ordre des réglages de l'ordinateur.
const MOUSE_MODES: [&str; 3] = ["auto", "bureau", "jeu"];

/// Le menu, de haut en bas.
pub fn build(s: &State, tr: Tr) -> Vec<Item> {
    let mut out = Vec::new();
    let link = |key: &str, args: &[(&str, &str)]| tr(&format!("linkMenu.{key}"), args);
    // Avec plusieurs ordinateurs : pour la session de la fenêtre active.
    if let Some(session) = s.active_session() {
        let id = &session.id;
        out.push(Item::inactive(session_title(session, tr)));
        out.push(Item::inactive(measures(session, tr)));
        // Celle d'un invité ou d'un emprunt n'a pas d'ordinateur dans la liste : « Afficher » est ici.
        if !own(session) {
            out.push(Item::line(tr("tray.show", &[]), Some(Cmd::Show(id.clone()))));
        }
        out.push(Item::line(leave(session, tr), Some(Cmd::Disconnect(id.clone()))));
        out.push(Item::Sub { text: link("sessionControls", &[]), key: None, checked: false, dot: None, items: controls(s, session, tr) });
        out.push(Item::Separator);
    }
    for a in &s.asks {
        let answer = |yes: bool| Some(Cmd::Answer(a.computer.clone(), a.request.clone(), yes));
        let items = vec![Item::line(tr("request.accept", &[]), answer(true)), Item::line(tr("request.decline", &[]), answer(false))];
        out.push(Item::Sub { text: a.title.clone(), key: None, checked: false, dot: None, items });
    }
    if !s.asks.is_empty() {
        out.push(Item::Separator);
    }
    for c in &s.computers {
        let (state, dot) = status(c);
        let state = tr(&format!("tray.{}", state.code()), &[]);
        out.push(Item::Sub {
            text: tr("tray.computer", &[("name", &c.name), ("state", &c.lent.as_ref().map_or(state, |l| lent_text(l, tr)))]),
            key: Some(c.id.clone()),
            checked: s.session(&c.id).is_some(),
            dot: Some(dot),
            items: computer(s, c, tr),
        });
    }
    if !s.recents.is_empty() {
        let items = s.recents.iter().map(|r| Item::line(tr("tray.computer", &[("name", &r.name), ("state", &r.on)]), Some(Cmd::Title(r.computer.clone(), r.title.clone())))).collect();
        out.push(Item::Sub { text: link("recentGamesAndApps", &[]), key: None, checked: false, dot: None, items });
    }
    if !s.computers.is_empty() {
        out.push(Item::Separator);
    }
    // Avec un compte : « Compte : {nom} », les actions du bouton du compte de l'accueil ; une ligne par compte.
    for a in &s.accounts {
        let items = vec![
            Item::line(tr("tray.switch_account", &[]), Some(Cmd::SwitchAccount(a.key.clone()))),
            Item::line(tr("tray.manage_account", &[]), Some(Cmd::ManageAccount(a.key.clone()))),
            Item::line(tr("tray.sign_out", &[]), Some(Cmd::SignOutAccount(a.key.clone()))),
        ];
        out.push(Item::Sub { text: tr("tray.account", &[("name", &a.name)]), key: None, checked: false, dot: None, items });
    }
    out.push(Item::Line { text: tr("tray.open", &[]), cmd: Some(Cmd::Open), enabled: true, mark: Mark::None, default: true });
    out.push(Item::line(tr("tray.add", &[]), Some(Cmd::Add)));
    out.push(Item::line(tr("tray.join", &[]), Some(Cmd::Join)));
    out.push(Item::line(tr("linkMenu.appSettings", &[]), Some(Cmd::AppSettings)));
    out.push(match &s.app_update {
        Some(v) => Item::line(link("kybernowLinkIsReady", &[("version", v)]), Some(Cmd::AppSettings)),
        None => Item::line(tr("tray.check_updates", &[]), Some(Cmd::CheckUpdates)),
    });
    out.push(Item::Separator);
    out.push(Item::line(tr("tray.quit", &[]), Some(Cmd::Quit)));
    out
}

/// Une clé des maquettes (`screens.rs`), pas du catalogue de l'app.
pub fn screen_key(key: &str) -> bool {
    ["linkMenu.", "request.", "status.", "page.", "notification.", "linuxDownload.", "confirm."].iter().any(|p| key.starts_with(p))
}

/// Ce que cet appareil peut demander à la Station d'un ordinateur, par le chemin du moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reach {
    pub admin: bool,
    pub restart: bool,
    pub update: bool,
}

/// Hors de chez vous : pas d'Admin dans le navigateur. Par le relais (une session de cet ordinateur y passe, même s'il
/// répond sur le réseau), ni redémarrage ni mise à jour, sauf si la Station les ouvre par ce chemin. Les réglages de
/// l'ordinateur en disent la raison à la place.
pub fn reach(c: &Computer) -> Reach {
    let on = c.online == Some(true);
    let direct = on && !c.away;
    let (restart, update) = if c.via_relay { (on && c.far.0, on && c.far.1) } else { (direct, direct) };
    Reach { admin: direct, restart, update }
}

/// « 18 h », « 18 h 30 » ; “6 PM”, “6:30 PM”.
pub fn clock(lang: kybernow_core::i18n::Lang, hour: u16, minute: u16) -> String {
    if lang == kybernow_core::i18n::Lang::Fr {
        return if minute == 0 { format!("{hour}\u{a0}h") } else { format!("{hour}\u{a0}h\u{a0}{minute:02}") };
    }
    let (half, h) = (if hour < 12 { "AM" } else { "PM" }, (hour + 11) % 12 + 1);
    if minute == 0 { format!("{h}\u{a0}{half}") } else { format!("{h}:{minute:02}\u{a0}{half}") }
}

/// Une session d'un ordinateur de l'app, pas celle d'un invité ni d'un emprunt.
pub fn own(session: &Session) -> bool {
    session.guest.is_none() && session.borrow.is_none() && session.watch.is_none()
}

/// Ce PC est un écran en plus d'un ordinateur : ni souris à choisir, ni statistiques, ni raccourcis.
pub fn as_display(session: &Session) -> bool {
    session.watch.is_some() && session.guest.is_none()
}

/// « En session sur {nom} », « Invité sur {nom} », « Prêté par {ami} », « Regarder {nom} ».
pub fn session_title(session: &Session, tr: Tr) -> String {
    match (&session.watch, &session.borrow, session.guest) {
        (Some(w), ..) => w.title.clone(),
        (_, Some(b), _) => tr("linkMenu.lentBy", &[("personne", &b.host)]),
        (.., Some(_)) => tr("linkMenu.guestOn", &[("ordinateur", &session.name)]),
        _ => tr("linkMenu.inSessionOn", &[("n", &session.name)]),
    }
}

/// La commande qui finit cette session.
pub fn leave(session: &Session, tr: Tr) -> String {
    match (&session.watch, &session.borrow, session.guest) {
        (Some(w), ..) => w.stop.clone(),
        (_, Some(_), _) => tr("linkMenu.giveTheComputerBack", &[]),
        (.., Some(_)) => tr("linkMenu.leaveTheShare", &[]),
        _ => tr("linkMenu.disconnect", &[]),
    }
}

/// « Prêté à {ami} jusqu'à 22:00 ».
pub fn lent_text(l: &Lent, tr: Tr) -> String {
    match &l.until {
        Some(at) => tr("linkMenu.lentToUntil", &[("personne", &l.name), ("heure", at)]),
        None => tr("tray.lent_to", &[("name", &l.name)]),
    }
}

/// « Commandes de la session » : ce qui s'y règle sans ouvrir la barre.
fn controls(s: &State, session: &Session, tr: Tr) -> Vec<Item> {
    let id = &session.id;
    let mut out = Vec::new();
    let check = |text: String, cmd: Cmd, on: bool| Item::Line { text, cmd: Some(cmd), enabled: true, mark: if on { Mark::Check } else { Mark::None }, default: false };
    if !session.multi {
        out.push(check(tr("tray.fullscreen", &[]), Cmd::Fullscreen(id.clone()), session.fullscreen));
    }
    // Un invité n'a la souris que s'il a le clavier et la souris.
    if !as_display(session) && session.guest.is_none_or(crate::sharing::has_keyboard_mouse) {
        let modes = MOUSE_MODES
            .iter()
            .map(|m| Item::Line {
                text: tr(&format!("tray.mouse_modes.{m}"), &[]),
                cmd: Some(Cmd::Mouse(id.clone(), m)),
                enabled: true,
                mark: if session.mouse == *m { Mark::Radio } else { Mark::None },
                default: false,
            })
            .collect();
        out.push(Item::Sub { text: tr("tray.mouse", &[]), key: None, checked: false, dot: None, items: modes });
    }
    // Sur un écran HDR seulement (docs/link-ui.md, « HDR »).
    if let Some(on) = session.hdr {
        out.push(check(tr("tray.hdr", &[]), Cmd::Hdr(id.clone()), on));
    }
    // À partir de deux sessions, comme dans la barre.
    if s.sessions.len() >= 2 {
        out.push(check(tr("tray.keep_sound", &[]), Cmd::KeepSound(id.clone()), session.keep_sound));
    }
    if !as_display(session) {
        out.push(Item::line(tr("tray.statistics", &[]), Some(Cmd::Statistics(id.clone()))));
        out.push(Item::line(s.shortcuts.clone(), Some(Cmd::Shortcuts(id.clone()))));
    }
    // Pour l'hôte d'une Station qui enregistre.
    if own(session)
        && let Some((text, enabled)) = &session.recording
    {
        out.push(Item::Line { text: text.clone(), cmd: Some(Cmd::Recording(id.clone())), enabled: *enabled, mark: Mark::None, default: false });
    }
    out
}

/// L'état d'un ordinateur, tel que le menu de l'icône et le menu
/// « Ordinateurs » de la barre l'écrivent (« {nom} — En ligne »…).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    Online,
    /// « Hors de chez vous » : l'ordinateur n'est joignable que par le relais.
    Away,
    Offline,
    Searching,
}

impl Seen {
    /// `online`, `away`, `offline`, `searching` : la clé du texte.
    pub fn code(self) -> &'static str {
        match self {
            Seen::Online => "online",
            Seen::Away => "away",
            Seen::Offline => "offline",
            Seen::Searching => "searching",
        }
    }
}

/// L'état d'un ordinateur et son point de couleur : ambre hors ligne pendant
/// un réveil, un redémarrage ou une mise à jour de la Station.
pub fn status(c: &Computer) -> (Seen, Dot) {
    match c.online {
        Some(true) if c.lent.is_some() => (Seen::Online, Dot::Warn),
        Some(true) if c.away => (Seen::Away, Dot::Ok),
        Some(true) => (Seen::Online, Dot::Ok),
        Some(false) if c.waking || c.station.as_ref().is_some_and(|st| st.busy.is_some()) => (Seen::Offline, Dot::Warn),
        Some(false) => (Seen::Offline, Dot::Bad),
        None => (Seen::Searching, Dot::Faint),
    }
}

/// Ce que fait un clic sur un ordinateur dans le menu « Ordinateurs » de la
/// barre (plusieurs ordinateurs) : comme le premier élément de son sous-menu
/// dans le menu de l'icône, et le bouton principal de l'accueil.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    /// En session : sa fenêtre passe devant (« Afficher »).
    Show,
    /// En ligne (ou en recherche) : sa session s'ouvre ; `false` : quatre
    /// ordinateurs sont déjà en session.
    Connect(bool),
    /// Hors ligne, adresse MAC connue : « Réveiller l'ordinateur ».
    Wake,
    /// Réveil en cours : inactif.
    Waking,
    /// Hors ligne sans adresse MAC : « Réessayer ».
    Retry,
    /// La Station redémarre ou s'installe : inactif, il revient de lui-même.
    Busy,
    /// Prêté à un ami : le reprendre ; vrai, son préavis court déjà.
    TakeBack(bool),
}

impl Pick {
    pub fn code(self) -> &'static str {
        match self {
            Pick::Show => "show",
            Pick::Connect(true) => "connect",
            Pick::Connect(false) => "full",
            Pick::Wake => "wake",
            Pick::Waking => "waking",
            Pick::Retry => "retry",
            Pick::Busy => "busy",
            Pick::TakeBack(_) => "take_back",
        }
    }
}

pub fn pick(s: &State, c: &Computer) -> Pick {
    let busy = c.station.as_ref().is_some_and(|st| st.busy.is_some());
    if s.session(&c.id).is_some() {
        Pick::Show
    } else if let (Some(l), Some(true)) = (&c.lent, c.online) {
        Pick::TakeBack(l.ending)
    } else if c.online == Some(false) && busy {
        Pick::Busy
    } else if c.online == Some(false) && c.waking {
        Pick::Waking
    } else if c.online == Some(false) && c.can_wake {
        Pick::Wake
    } else if c.online == Some(false) {
        Pick::Retry
    } else {
        Pick::Connect(!s.full)
    }
}

/// « 11,6 ms · 60 i/s · 80 Mbit/s » (la latence comme dans la barre de session, au dixième) ; « — » pour ce qui n'est
/// pas encore mesuré. Un invité a son rôle, un emprunt le temps qui reste : pas de débit, l'image est celle de l'hôte.
pub fn measures(s: &Session, tr: Tr) -> String {
    let dash = || "—".to_string();
    let decimal = tr("tray.decimal", &[]);
    let latency = s.latency_ms.map(|v| format!("{v:.1}").replace('.', &decimal)).unwrap_or_else(dash);
    let fps = s.fps.map(|v| v.to_string()).unwrap_or_else(dash);
    let first = match (&s.borrow, s.guest) {
        (Some(b), _) => b.left.as_ref().map(|left| tr("tray.left", &[("duration", left)])),
        (None, Some(role)) => Some(tr(crate::sharing::role_label(role), &[])),
        (None, None) if s.watch.is_some() => None,
        (None, None) => {
            let mbps = s.mbps.map(|v| v.to_string()).unwrap_or_else(dash);
            return tr("tray.measures", &[("latency", &latency), ("fps", &fps), ("mbps", &mbps)]);
        }
    };
    let numbers = tr("tray.measures_guest", &[("latency", &latency), ("fps", &fps)]);
    first.map_or(numbers.clone(), |f| format!("{f} · {numbers}"))
}

/// Le sous-menu d'un ordinateur.
pub fn computer(s: &State, c: &Computer, tr: Tr) -> Vec<Item> {
    let mut out = Vec::new();
    let busy = c.station.as_ref().and_then(|st| st.busy);
    let profile_name = |p: &str| tr(&format!("tray.profiles.{p}"), &[]);
    let profile = if c.custom { profile_name("custom") } else { profile_name(&c.profile) };
    let connect = |enabled: bool| Item::Line {
        text: tr("tray.connect", &[("profile", &profile)]),
        cmd: Some(Cmd::Connect(c.id.clone())),
        enabled,
        mark: Mark::None,
        default: false,
    };
    let watch = |enabled: bool| Item::Line {
        text: c.watch.as_ref().map(|w| w.word.clone()).unwrap_or_default(),
        cmd: Some(Cmd::Watch(c.id.clone())),
        enabled,
        mark: Mark::None,
        default: false,
    };
    let pick = pick(s, c);
    match pick {
        Pick::Show => {
            out.push(Item::line(tr("tray.show", &[]), Some(Cmd::Show(c.id.clone()))));
            // Une autre session que celle du haut : son son se garde ici.
            if s.sessions.len() >= 2 && s.active_session().is_some_and(|a| a.id != c.id) {
                let keep = s.session(&c.id).is_some_and(|x| x.keep_sound);
                out.push(Item::Line { text: tr("tray.keep_sound", &[]), cmd: Some(Cmd::KeepSound(c.id.clone())), enabled: true, mark: if keep { Mark::Check } else { Mark::None }, default: false });
            }
            out.push(Item::line(tr("tray.disconnect", &[]), Some(Cmd::Disconnect(c.id.clone()))));
        }
        Pick::TakeBack(now) => out.push(Item::line(tr("linkMenu.takeBack", &[]), Some(Cmd::TakeBack(c.id.clone(), now)))),
        Pick::Waking => out.push(Item::inactive(tr("tray.waking", &[]))),
        Pick::Wake => out.push(Item::line(tr("tray.wake", &[]), Some(Cmd::Wake(c.id.clone())))),
        Pick::Retry => out.push(Item::line(tr("tray.retry", &[]), Some(Cmd::Retry(c.id.clone())))),
        // Droit « Regarder » seul : « Regarder » à la place de « Se connecter ».
        Pick::Busy | Pick::Connect(_) if c.watch.as_ref().is_some_and(|w| w.only) => {
            let enabled = matches!(pick, Pick::Connect(true));
            out.push(watch(enabled));
        }
        // La Station redémarre ou s'installe : l'ordinateur revient de lui-même.
        Pick::Busy => out.push(connect(false)),
        // Quatre ordinateurs au plus en même temps.
        Pick::Connect(enabled) => {
            out.push(connect(enabled));
            // Avec les deux droits, « Regarder » suit « Se connecter ».
            if c.watch.is_some() {
                out.push(watch(enabled));
            }
        }
    }

    out.push(Item::Separator);
    let mut profiles: Vec<Item> = PROFILES
        .iter()
        .map(|p| Item::Line {
            text: profile_name(p),
            cmd: Some(Cmd::Profile(c.id.clone(), p)),
            enabled: true,
            mark: if !c.custom && c.profile == *p { Mark::Radio } else { Mark::None },
            default: false,
        })
        .collect();
    if c.custom {
        profiles.push(Item::Line { text: profile_name("custom"), cmd: None, enabled: false, mark: Mark::Radio, default: false });
    }
    out.push(Item::Sub { text: tr("tray.profile", &[]), key: None, checked: false, dot: None, items: profiles });
    out.push(Item::line(tr("tray.settings", &[]), Some(Cmd::Settings(c.id.clone()))));

    let Reach { admin: online, restart, update } = reach(c);
    let station = c.station.as_ref().filter(|_| restart || update || busy.is_some());
    if online || station.is_some() {
        out.push(Item::Separator);
    }
    if online {
        out.push(Item::line(tr("tray.open_admin", &[]), Some(Cmd::Admin(c.id.clone()))));
    }
    if let Some(st) = station {
        if restart || busy.is_some() {
            out.push(match busy {
            Some(Busy::Restarting) => Item::inactive(tr("tray.restarting", &[])),
            _ => Item::Line {
                text: tr("tray.restart", &[]),
                cmd: Some(Cmd::Restart(c.id.clone())),
                enabled: busy.is_none() && restart,
                mark: Mark::None,
                default: false,
            },
            });
        }
        if busy == Some(Busy::Updating) {
            out.push(Item::inactive(tr("tray.updating", &[])));
        } else if let Some(v) = st.update.as_ref().filter(|_| update || busy.is_some()) {
            out.push(Item::Line {
                text: tr("tray.update", &[("version", v)]),
                cmd: Some(Cmd::Update(c.id.clone())),
                enabled: busy.is_none() && update,
                mark: Mark::None,
                default: false,
            });
        }
    }
    out
}

/// L'état que l'icône montre : un seul signe à la fois (docs/refonte-0.90/SYSTEME.md). Dans l'ordre des tracés de la marque.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Idle,
    Session,
    /// L'ordinateur prêté à un ami, ou celui qu'un ami prête.
    Lent,
    Recording,
    Update,
    /// Une demande attend une réponse.
    Attention,
    /// Aucun ordinateur en ligne.
    Stopped,
}

impl Look {
    #[cfg(test)]
    pub const ALL: [Look; 7] = [Look::Idle, Look::Session, Look::Lent, Look::Recording, Look::Update, Look::Attention, Look::Stopped];
}

/// S'ils se cumulent : attention, enregistrement, prêté, session, mise à jour, aucun en ligne, repos.
pub fn look(s: &State) -> Look {
    if !s.asks.is_empty() {
        Look::Attention
    } else if s.sessions.iter().any(|x| x.recorded.is_some()) {
        Look::Recording
    } else if s.sessions.iter().any(|x| x.borrow.is_some()) || s.computers.iter().any(|c| c.lent.is_some() && c.online == Some(true)) {
        Look::Lent
    } else if !s.sessions.is_empty() {
        Look::Session
    } else if s.app_update.is_some() {
        Look::Update
    } else if !s.computers.is_empty() && s.computers.iter().all(|c| c.online == Some(false)) {
        Look::Stopped
    } else {
        Look::Idle
    }
}

/// Infobulle de l'icône.
pub fn tooltip(s: &State, tr: Tr) -> String {
    match s.sessions.as_slice() {
        [] => tr("tray.tooltip", &[]),
        // Qui regarde : « KyberNow Link · Regarder {nom} ».
        [session] if session.watch.is_some() => tr("tray.tooltip_watch", &[("title", &session.watch.as_ref().map(|w| w.title.clone()).unwrap_or_default())]),
        [session] if session.guest.is_some() => tr("tray.tooltip_guest", &[("name", &session.name)]),
        [session] => tr("tray.tooltip_session", &[("name", &session.name)]),
        many => tr("tray.tooltip_sessions", &[("count", &many.len().to_string())]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kybernow_core::i18n::{Catalog, Lang};

    static APP: Catalog = Catalog::new(include_str!("i18n/fr.json"), include_str!("i18n/en.json"));

    /// Les textes de l'app, comme `i18n::tr` (élision comprise).
    fn tr(lang: Lang) -> impl Fn(&str, &[(&str, &str)]) -> String {
        move |key, params| if screen_key(key) { crate::screens::text(lang, key, params) } else { crate::text::fill(&APP.tr(lang, key, &[]), params, lang == Lang::Fr) }
    }

    /// Le menu en lignes de texte : `[x]` coché, `(o)` choix rond, `~` inactif,
    /// `*` par défaut, `>` sous-menu (ses lignes en retrait), `{vert}` point de
    /// couleur, `---` séparateur.
    fn render(items: &[Item], depth: usize, out: &mut Vec<String>) {
        let pad = "  ".repeat(depth);
        for item in items {
            match item {
                Item::Line { text, enabled, mark, default, .. } => {
                    let mark = match mark {
                        Mark::None => "",
                        Mark::Check => "[x] ",
                        Mark::Radio => "(o) ",
                    };
                    out.push(format!("{pad}{mark}{}{text}{}", if *enabled { "" } else { "~" }, if *default { " *" } else { "" }));
                }
                Item::Sub { text, checked, dot, items, .. } => {
                    let dot = match dot {
                        Some(Dot::Ok) => "{vert} ",
                        Some(Dot::Bad) => "{rouge} ",
                        Some(Dot::Warn) => "{ambre} ",
                        Some(Dot::Faint) => "{gris} ",
                        None => "",
                    };
                    out.push(format!("{pad}{}{dot}{text} >", if *checked { "[x] " } else { "" }));
                    render(items, depth + 1, out);
                }
                Item::Separator => out.push(format!("{pad}---")),
            }
        }
    }

    /// « Raccourcis » dans `lang` (texte du cœur), comme `ui.rs` le donne au menu.
    fn shortcuts(lang: Lang) -> String {
        kybernow_core::i18n::tr(lang, "shortcuts.entry", &[])
    }

    fn lines(s: &State, lang: Lang) -> Vec<String> {
        let s = State { shortcuts: shortcuts(lang), ..s.clone() };
        let mut out = Vec::new();
        render(&build(&s, &tr(lang)), 0, &mut out);
        out
    }

    fn cmds(items: &[Item], out: &mut Vec<Cmd>) {
        for item in items {
            match item {
                Item::Line { cmd: Some(c), enabled: true, .. } => out.push(c.clone()),
                Item::Sub { items, .. } => cmds(items, out),
                _ => {}
            }
        }
    }

    fn atelier() -> Computer {
        Computer {
            id: "a".into(),
            name: "Atelier".into(),
            online: Some(true),
            profile: "jeu".into(),
            station: Some(Station { busy: None, update: Some("0.5.3".into()) }),
            ..Default::default()
        }
    }

    fn salon() -> Computer {
        Computer { id: "b".into(), name: "Bureau-Salon".into(), online: Some(false), profile: "bureau".into(), can_wake: true, ..Default::default() }
    }

    const BOTTOM_FR: [&str; 7] =
        ["Ouvrir KyberNow Link *", "Ajouter un ordinateur ou une console", "Rejoindre avec un code", "Réglages de l’app", "Rechercher des mises à jour", "---", "Quitter KyberNow Link"];

    /// Un seul signe : le plus pressant.
    #[test]
    fn un_signe_a_la_fois() {
        let off = State { computers: vec![salon()], ..Default::default() };
        assert_eq!((look(&State::default()), look(&off)), (Look::Idle, Look::Stopped));
        let mut s = State { computers: vec![atelier(), salon()], app_update: Some("0.91.0".into()), ..Default::default() };
        assert_eq!(look(&s), Look::Update);
        s.sessions.push(session_atelier());
        assert_eq!(look(&s), Look::Session);
        s.computers[0].lent = Some(Lent { name: "Sam".into(), ..Default::default() });
        assert_eq!(look(&s), Look::Lent);
        s.sessions[0].recorded = Some(3);
        assert_eq!(look(&s), Look::Recording);
        s.asks.push(Ask::default());
        assert_eq!(look(&s), Look::Attention);
    }

    /// Prêté : « Reprendre » à la place de « Se connecter », jamais une session qui le couperait.
    #[test]
    fn prete_a_un_ami() {
        let lent = Computer { lent: Some(Lent { name: "Sam".into(), until: Some("22:00".into()), ending: false }), ..atelier() };
        let l = lines(&State { computers: vec![lent.clone()], ..Default::default() }, Lang::Fr);
        assert_eq!(l[..3], ["{ambre} Atelier — Prêté à Sam jusqu’à 22:00 >", "  Reprendre", "  ---"]);
        assert!(!l.iter().any(|x| x.contains("Se connecter")), "{l:?}");
        assert_eq!(pick(&State::default(), &Computer { online: Some(false), can_wake: true, ..lent }), Pick::Wake);
    }

    #[test]
    fn sans_ordinateur() {
        assert_eq!(lines(&State::default(), Lang::Fr), BOTTOM_FR);
        let en = lines(&State { app_update: Some("0.5.3".into()), ..Default::default() }, Lang::En);
        assert_eq!(en, ["Open KyberNow Link *", "Add a computer or a console", "Join with a code", "App settings", "KyberNow Link 0.5.3 is ready", "---", "Quit KyberNow Link"]);
    }

    #[test]
    fn en_ligne_et_hors_ligne() {
        let s = State { computers: vec![atelier(), salon()], ..Default::default() };
        let mut expected = vec![
            "{vert} Atelier — En ligne >",
            "  Se connecter (Jeu)",
            "  ---",
            "  Profil >",
            "    (o) Jeu",
            "    Bureau",
            "    Max",
            "    Auto",
            "  Réglages",
            "  ---",
            "  Ouvrir Admin",
            "  Redémarrer la Station",
            "  Mettre à jour la Station (0.5.3)",
            "{rouge} Bureau-Salon — Hors ligne >",
            "  Réveiller l'ordinateur",
            "  ---",
            "  Profil >",
            "    Jeu",
            "    (o) Bureau",
            "    Max",
            "    Auto",
            "  Réglages",
            "---",
        ];
        expected.extend(BOTTOM_FR);
        assert_eq!(lines(&s, Lang::Fr), expected);
    }

    #[test]
    fn hors_ligne_sans_adresse_et_reveil() {
        let mut c = salon();
        c.can_wake = false;
        let s = State { computers: vec![c.clone()], ..Default::default() };
        assert_eq!(lines(&s, Lang::Fr)[1], "  Réessayer");
        assert_eq!(lines(&s, Lang::En)[..2], ["{rouge} Bureau-Salon — Offline >", "  Try again"]);
        c.can_wake = true;
        c.waking = true;
        let s = State { computers: vec![c], ..Default::default() };
        assert_eq!(lines(&s, Lang::Fr)[..2], ["{ambre} Bureau-Salon — Hors ligne >", "  ~Réveil de l'ordinateur…"]);
        assert_eq!(lines(&s, Lang::En)[1], "  ~Waking the computer…");
        // Pas encore de réponse : « Recherche… », et Se connecter comme sur l'accueil.
        let s = State { computers: vec![Computer { online: None, ..atelier() }], ..Default::default() };
        assert_eq!(lines(&s, Lang::Fr)[..2], ["{gris} Atelier — Recherche… >", "  Se connecter (Jeu)"]);
    }

    #[test]
    fn hors_de_chez_vous() {
        let away = Computer { away: true, ..atelier() };
        assert_eq!(status(&away), (Seen::Away, Dot::Ok));
        // On peut s'y connecter ; ni Admin dans le navigateur (son interface ne passe jamais par le relais),
        // ni redémarrage ou mise à jour de la Station.
        let s = State { computers: vec![away.clone()], ..Default::default() };
        let l = lines(&s, Lang::Fr);
        assert_eq!(l[..2], ["{vert} Atelier — Hors de chez vous >", "  Se connecter (Jeu)"]);
        assert!(!l.iter().any(|x| x.contains("Ouvrir Admin") || x.contains("Redémarrer la Station") || x.contains("Mettre à jour la Station")), "{l:?}");
        assert_eq!(lines(&s, Lang::En)[0], "{vert} Atelier — Away from home >");
        assert_eq!(pick(&s, &away), Pick::Connect(true));
        // Sur le réseau, ils y sont.
        let home = State { computers: vec![atelier()], ..Default::default() };
        let l = lines(&home, Lang::Fr);
        assert!(l.iter().any(|x| x.contains("Ouvrir Admin")) && l.iter().any(|x| x.contains("Redémarrer la Station")), "{l:?}");
        // Hors ligne et hors de chez vous n'ont pas le même état.
        assert_eq!(status(&Computer { away: true, online: Some(false), ..atelier() }), (Seen::Offline, Dot::Bad));
    }

    /// Une session de cet ordinateur passe par le relais alors qu'il répond sur le réseau : Admin reste ouvrable
    /// (il se joint directement), mais ni redémarrage ni mise à jour de la Station, qu'Admin refuse par le relais.
    #[test]
    fn par_le_relais_pas_d_action_lourde() {
        let via = Computer { via_relay: true, ..atelier() };
        let l = lines(&State { computers: vec![via], ..Default::default() }, Lang::Fr);
        assert!(l.iter().any(|x| x.contains("Ouvrir Admin")), "{l:?}");
        assert!(!l.iter().any(|x| x.contains("Redémarrer la Station") || x.contains("Mettre à jour la Station")), "{l:?}");
        // Même chose en anglais, et sans relais ils sont là.
        let en = lines(&State { computers: vec![Computer { via_relay: true, ..atelier() }], ..Default::default() }, Lang::En);
        assert!(!en.iter().any(|x| x.contains("Restart the Station") || x.contains("Update the Station")), "{en:?}");
        // Un compte qui administre peut mettre à jour d'ici, pas redémarrer.
        let far = lines(&State { computers: vec![Computer { via_relay: true, away: true, far: (false, true), ..atelier() }], ..Default::default() }, Lang::Fr);
        assert!(far.iter().any(|x| x.contains("Mettre à jour la Station")) && !far.iter().any(|x| x.contains("Ouvrir Admin")), "{far:?}");
        let l = lines(&State { computers: vec![atelier()], ..Default::default() }, Lang::Fr);
        assert!(l.iter().any(|x| x.contains("Redémarrer la Station")) && l.iter().any(|x| x.contains("Mettre à jour la Station")), "{l:?}");
    }

    fn session_atelier() -> Session {
        Session { id: "a".into(), name: "Atelier".into(), latency_ms: Some(11.6), fps: Some(60), mbps: Some(80), fullscreen: true, multi: false, mouse: "jeu".into(), ..Default::default() }
    }

    #[test]
    fn en_session() {
        let s = State {
            sessions: vec![session_atelier()],
            active: Some("a".into()),
            computers: vec![atelier(), Computer { online: Some(true), ..salon() }],
            ..Default::default()
        };
        let l = lines(&s, Lang::Fr);
        assert_eq!(
            l[..12],
            [
                "~En session sur Atelier",
                "~11,6 ms · 60 i/s · 80 Mbit/s",
                "Se déconnecter",
                "Commandes de la session >",
                "  [x] Plein écran",
                "  Souris >",
                "    Auto",
                "    Souris du bureau",
                "    (o) Souris des jeux",
                "  Statistiques",
                "  Raccourcis",
                "---"
            ]
        );
        // L'ordinateur de la session est coché, son sous-menu commence par
        // Afficher et Se déconnecter (« Garder le son » à partir de deux
        // sessions) ; l'autre se connecte (plusieurs ordinateurs à la fois).
        assert_eq!(l[12..16], ["[x] {vert} Atelier — En ligne >", "  Afficher", "  Se déconnecter", "  ---"]);
        assert!(!l.iter().any(|x| x.contains("Garder le son")));
        let other = l.iter().position(|x| x == "{vert} Bureau-Salon — En ligne >").unwrap();
        assert_eq!(l[other + 1], "  Se connecter (Bureau)");
        let en = lines(&s, Lang::En);
        assert_eq!(
            en[..11],
            ["~In session on Atelier", "~11.6 ms · 60 fps · 80 Mbit/s", "Disconnect", "Session controls >", "  [x] Full screen", "  Mouse >", "    Auto", "    Desktop mouse", "    (o) Game mouse", "  Statistics", "  Shortcuts"]
        );
        // Choisir un mode : la commande porte l'ordinateur et le mode.
        let menu = build(&s, &tr(Lang::Fr));
        let Item::Sub { items, .. } = &menu[3] else { panic!("sous-menu des commandes") };
        let Item::Sub { items, .. } = &items[1] else { panic!("sous-menu Souris") };
        assert!(matches!(&items[0], Item::Line { cmd: Some(Cmd::Mouse(id, "auto")), .. } if id == "a"));
        // Mesures pas encore arrivées.
        let mut early = s.clone();
        early.sessions[0].latency_ms = None;
        early.sessions[0].fps = None;
        early.sessions[0].fullscreen = false;
        let l = lines(&early, Lang::Fr);
        assert_eq!((l[1].as_str(), l[4].as_str()), ("~— ms · — i/s · 80 Mbit/s", "  Plein écran"));
        assert_eq!(tooltip(&s, &tr(Lang::Fr)), "KyberNow Link · en session sur Atelier");
        assert_eq!(tooltip(&s, &tr(Lang::En)), "KyberNow Link · in session on Atelier");
        assert_eq!(tooltip(&State::default(), &tr(Lang::Fr)), "KyberNow Link");
    }

    #[test]
    fn enregistrement_apres_statistiques() {
        // Station qui enregistre : la ligne du cœur suit « Statistiques » et « Raccourcis », pour l'hôte seulement.
        let lang = Lang::Fr;
        let mut state = kybernow_core::recording::RecordingState::default();
        state.available = true;
        state.allowed = true;
        let s = State { sessions: vec![Session { recording: Some((state.menu_item(lang), true)), ..session_atelier() }], ..Default::default() };
        let l = lines(&s, lang);
        let at = l.iter().position(|x| x == "  Statistiques").unwrap();
        assert_eq!(l[at + 1..at + 4], ["  Raccourcis", "  Enregistrer la session", "---"]);
        let mut c = Vec::new();
        cmds(&build(&s, &tr(lang)), &mut c);
        assert!(c.contains(&Cmd::Recording("a".into())));
        // Coupé dans Admin : inactive.
        let off = State { sessions: vec![Session { recording: Some((state.menu_item(lang), false)), ..session_atelier() }], ..Default::default() };
        assert!(lines(&off, lang).contains(&"  ~Enregistrer la session".to_string()));
        // Station qui n'enregistre pas, ou invité : rien.
        assert!(!lines(&State { sessions: vec![session_atelier()], ..Default::default() }, lang).iter().any(|x| x.contains("Enregistr")));
        let guest = State { sessions: vec![Session { recording: Some(("Enregistrer la session".into(), true)), ..guest_session(ShareRole::Spectator) }], ..Default::default() };
        assert!(!lines(&guest, lang).iter().any(|x| x.contains("Enregistr")));
    }

    #[test]
    fn plusieurs_ecrans_sans_plein_ecran() {
        // « Plein écran » n'est pas proposé : les fenêtres restent en plein écran.
        let s = State {
            sessions: vec![Session { mbps: Some(120), multi: true, mouse: "auto".into(), ..session_atelier() }],
            computers: vec![atelier()],
            ..Default::default()
        };
        let fr = lines(&s, Lang::Fr);
        assert_eq!(fr[3..6], ["Commandes de la session >", "  Souris >", "    (o) Auto"]);
        assert!(!fr.iter().any(|l| l.contains("Plein écran")));
        let en = lines(&s, Lang::En);
        assert!(!en.iter().any(|l| l.contains("Full screen")));
        // Un seul écran : comme avant.
        let mut one = s.clone();
        one.sessions[0].multi = false;
        assert!(lines(&one, Lang::Fr).iter().any(|l| l == "  [x] Plein écran"));
    }

    #[test]
    fn plusieurs_ordinateurs() {
        let salon_session = Session {
            id: "b".into(),
            name: "Bureau-Salon".into(),
            latency_ms: Some(4.2),
            fps: Some(120),
            mbps: Some(60),
            fullscreen: false,
            mouse: "auto".into(),
            keep_sound: true,
            ..Default::default()
        };
        let s = State {
            sessions: vec![session_atelier(), salon_session],
            // La fenêtre de Bureau-Salon est au premier plan.
            active: Some("b".into()),
            computers: vec![atelier(), Computer { online: Some(true), ..salon() }, Computer { id: "c".into(), name: "Studio".into(), ..atelier() }],
            ..Default::default()
        };
        let fr = lines(&s, Lang::Fr);
        // Le haut du menu : la session de la fenêtre active.
        assert_eq!(fr[..5], ["~En session sur Bureau-Salon", "~4,2 ms · 120 i/s · 60 Mbit/s", "Se déconnecter", "Commandes de la session >", "  Plein écran"]);
        assert!(fr.contains(&"  [x] Garder le son".to_string()));
        // Les deux ordinateurs en session sont cochés ; « Garder le son » de l'autre est dans son sous-menu.
        let a = fr.iter().position(|x| x == "[x] {vert} Atelier — En ligne >").unwrap();
        assert_eq!(fr[a + 1..a + 4], ["  Afficher", "  Garder le son", "  Se déconnecter"]);
        let b = fr.iter().position(|x| x == "[x] {vert} Bureau-Salon — En ligne >").unwrap();
        assert_eq!(fr[b + 1..b + 4], ["  Afficher", "  Se déconnecter", "  ---"]);
        let c = fr.iter().position(|x| x == "{vert} Studio — En ligne >").unwrap();
        assert_eq!(fr[c + 1], "  Se connecter (Jeu)");
        let en = lines(&s, Lang::En);
        let b = en.iter().position(|x| x == "[x] {vert} Bureau-Salon — Online >").unwrap();
        assert_eq!(en[b + 1..b + 3], ["  Show", "  Disconnect"]);
        // Les commandes portent l'ordinateur.
        let mut c = Vec::new();
        cmds(&build(&s, &tr(Lang::Fr)), &mut c);
        assert!(c.contains(&Cmd::Statistics("b".into())));
        assert!(c.contains(&Cmd::Show("a".into())));
        assert!(c.contains(&Cmd::KeepSound("a".into())));
        assert!(c.contains(&Cmd::Disconnect("a".into())));
        assert!(c.contains(&Cmd::Connect("c".into())));
        // Infobulle : le nombre d'ordinateurs.
        assert_eq!(tooltip(&s, &tr(Lang::Fr)), "KyberNow Link · en session sur 2 ordinateurs");
        assert_eq!(tooltip(&s, &tr(Lang::En)), "KyberNow Link · in session on 2 computers");
        // Le menu « Ordinateurs » de la barre : le même choix.
        assert_eq!(pick(&s, &s.computers[0]), Pick::Show);
        assert_eq!(pick(&s, &s.computers[2]).code(), "connect");
        assert_eq!(status(&s.computers[2]), (Seen::Online, Dot::Ok));
        let offline = salon();
        assert_eq!(pick(&State::default(), &offline).code(), "wake");
        assert_eq!(pick(&State::default(), &Computer { can_wake: false, ..offline.clone() }).code(), "retry");
        assert_eq!(pick(&State::default(), &Computer { waking: true, ..offline.clone() }).code(), "waking");
        assert_eq!(status(&Computer { waking: true, ..offline }), (Seen::Offline, Dot::Warn));
        // HDR : la ligne cochable des commandes de la session, seulement sur un écran HDR.
        assert!(!fr.iter().any(|l| l.contains("HDR")));
        let mut hdr = s.clone();
        hdr.sessions[0].hdr = Some(false);
        hdr.sessions[1].hdr = Some(true);
        let fr = lines(&hdr, Lang::Fr);
        assert_eq!(fr.iter().filter(|l| l.contains("HDR")).collect::<Vec<_>>(), ["  [x] HDR"]);
        let mut c = Vec::new();
        cmds(&build(&hdr, &tr(Lang::En)), &mut c);
        assert!(c.contains(&Cmd::Hdr("b".into())));
        // Quatre en session : Se connecter inactif.
        let full = State { full: true, ..s };
        assert_eq!(pick(&full, &full.computers[2]).code(), "full");
        let l = lines(&full, Lang::Fr);
        let c = l.iter().position(|x| x == "{vert} Studio — En ligne >").unwrap();
        assert_eq!(l[c + 1], "  ~Se connecter (Jeu)");
    }

    #[test]
    fn un_ecran_en_plus_n_a_que_de_quoi_l_arreter() {
        let screen = Session { id: "near".into(), name: "Atelier".into(), latency_ms: Some(9.0), fps: Some(60), watch: Some(WatchSession { title: "Écran de droite d’Atelier".into(), stop: "Arrêter".into() }), ..Default::default() };
        let s = State { sessions: vec![screen], active: Some("near".into()), computers: vec![atelier()], ..Default::default() };
        let fr = lines(&s, Lang::Fr);
        assert_eq!(fr[..6], ["~Écran de droite d’Atelier", "~9,0 ms · 60 i/s", "Afficher", "Arrêter", "Commandes de la session >", "  Plein écran"]);
        let mut c = Vec::new();
        cmds(&build(&s, &tr(Lang::Fr)), &mut c);
        assert!(c.contains(&Cmd::Disconnect("near".into())));
        assert!(!c.contains(&Cmd::Statistics("near".into())) && !c.contains(&Cmd::Shortcuts("near".into())) && !c.iter().any(|x| matches!(x, Cmd::Mouse(..))));
        assert!(tooltip(&s, &tr(Lang::Fr)).contains("Écran de droite"));
    }

    fn guest_session(role: ShareRole) -> Session {
        Session {
            id: "guest-7".into(),
            name: "Atelier".into(),
            latency_ms: Some(9.0),
            fps: Some(60),
            mouse: "auto".into(),
            guest: Some(role),
            ..Default::default()
        }
    }

    #[test]
    fn textes_des_avis_de_droits() {
        // Les textes de docs/link-ui.md (« Droits changés »), dans les deux langues.
        let texts = |lang| ["share.notice_play", "share.notice_pads_back", "share.notice_kbm", "share.notice_kbm_back", "share.notice_watch"].map(|k| tr(lang)(k, &[]));
        assert_eq!(
            texts(Lang::Fr),
            ["Vous pouvez jouer à la manette.", "Les manettes sont reprises.", "Vous avez le clavier et la souris.", "Le clavier et la souris sont repris.", "Vous regardez de nouveau."]
        );
        assert_eq!(
            texts(Lang::En),
            [
                "You can play with a controller.",
                "The controllers were taken back.",
                "You have the keyboard and mouse.",
                "The keyboard and mouse were taken back.",
                "You are watching again."
            ]
        );
    }

    /// Droit « Regarder » d'un compte (docs/link-ui.md, « Comptes KyberNow ») : seul, « Regarder » remplace
    /// « Se connecter » ; avec « Ouvrir le bureau », il le suit. La session de qui regarde : son titre et
    /// « Arrêter de regarder » (mots du cœur).
    #[test]
    fn regarder() {
        let word = |lang| kybernow_core::share::watch_word(lang, "action");
        let only = Computer { watch: Some(Watch { only: true, word: word(Lang::Fr) }), ..atelier() };
        let l = lines(&State { computers: vec![only.clone()], ..Default::default() }, Lang::Fr);
        assert_eq!(l[..2], ["{vert} Atelier — En ligne >", "  Regarder"]);
        assert!(!l.iter().any(|x| x.contains("Se connecter")), "{l:?}");
        let mut c = Vec::new();
        cmds(&build(&State { computers: vec![only.clone()], ..Default::default() }, &tr(Lang::Fr)), &mut c);
        assert!(c.contains(&Cmd::Watch("a".into())) && !c.contains(&Cmd::Connect("a".into())));
        // Quatre sessions : inactif, comme « Se connecter ».
        let full = lines(&State { computers: vec![only], full: true, ..Default::default() }, Lang::Fr);
        assert_eq!(full[1], "  ~Regarder");
        let both = Computer { watch: Some(Watch { only: false, word: word(Lang::En) }), ..atelier() };
        let en = lines(&State { computers: vec![both], ..Default::default() }, Lang::En);
        assert_eq!(en[1..3], ["  Connect (Game)", "  Watch"]);
        // En session : son titre à la place de « Invité sur … », « Arrêter de regarder ».
        let lang = Lang::Fr;
        let session = Session {
            watch: Some(WatchSession { title: kybernow_core::share::watch_title(lang, "Atelier"), stop: kybernow_core::share::watch_word(lang, "stop") }),
            ..guest_session(ShareRole::Spectator)
        };
        let fr = lines(&State { sessions: vec![session], computers: vec![atelier()], ..Default::default() }, lang);
        assert_eq!(fr[..5], ["~Regarder Atelier", "~Spectateur · 9,0 ms · 60 i/s", "Afficher", "Arrêter de regarder", "Commandes de la session >"]);
        let watching = State { sessions: vec![Session { watch: Some(WatchSession { title: "Regarder Atelier".into(), stop: String::new() }), ..guest_session(ShareRole::Spectator) }], ..Default::default() };
        assert_eq!(tooltip(&watching, &tr(Lang::Fr)), "KyberNow Link · Regarder Atelier");
        assert_eq!(tooltip(&State { sessions: vec![Session { watch: Some(WatchSession { title: "Watching Atelier".into(), stop: String::new() }), ..guest_session(ShareRole::Spectator) }], ..Default::default() }, &tr(Lang::En)), "KyberNow Link · Watching Atelier");
    }

    #[test]
    fn invite_d_un_partage() {
        let s = State { sessions: vec![guest_session(ShareRole::Spectator)], active: Some("guest-7".into()), computers: vec![atelier()], ..Default::default() };
        let fr = lines(&s, Lang::Fr);
        // Titre, rôle, mesures sans débit ; ni souris (rien ne part de ce PC), ni « Se déconnecter ».
        assert_eq!(fr[..9], ["~Invité sur Atelier", "~Spectateur · 9,0 ms · 60 i/s", "Afficher", "Quitter le partage", "Commandes de la session >", "  Plein écran", "  Statistiques", "  Raccourcis", "---"]);
        assert!(!fr.iter().any(|l| l.starts_with("  Souris") || l.contains("Se déconnecter")));
        // L'ordinateur de l'app du même nom n'est pas en session : son sous-menu se connecte.
        assert_eq!(fr[9..11], ["{vert} Atelier — En ligne >", "  Se connecter (Jeu)"]);
        let en = lines(&s, Lang::En);
        assert_eq!(en[..4], ["~Guest on Atelier", "~Spectator · 9.0 ms · 60 fps", "Show", "Leave the share"]);
        // Joueur : « Joueur » dès un droit ; la souris seulement avec le clavier et la souris
        // (avec ou sans les manettes : deux droits indépendants).
        let player = State { sessions: vec![guest_session(ShareRole::Player)], ..s.clone() };
        assert!(lines(&player, Lang::Fr)[1].starts_with("~Joueur · "));
        assert!(!lines(&player, Lang::Fr).iter().any(|l| l.starts_with("  Souris")));
        for role in [ShareRole::PlayerKbm, ShareRole::Kbm] {
            let kbm = State { sessions: vec![guest_session(role)], ..s.clone() };
            let l = lines(&kbm, Lang::Fr);
            assert!(l[1].starts_with("~Joueur · "), "{role:?}");
            assert_eq!(l[6..10], ["  Souris >", "    (o) Auto", "    Souris du bureau", "    Souris des jeux"], "{role:?}");
        }
        assert_eq!(lines(&State { sessions: vec![guest_session(ShareRole::Kbm)], ..s.clone() }, Lang::En)[1].split(" · ").next(), Some("~Player"));
        // La commande de sortie porte la session de l'invité.
        let mut c = Vec::new();
        cmds(&build(&s, &tr(Lang::Fr)), &mut c);
        assert!(c.contains(&Cmd::Disconnect("guest-7".into())));
        assert!(c.contains(&Cmd::Statistics("guest-7".into())));
        assert!(c.contains(&Cmd::Shortcuts("guest-7".into())));
        assert!(!c.iter().any(|c| matches!(c, Cmd::Mouse(..))));
        // « Rejoindre avec un code » est toujours là, à côté de « Ajouter un ordinateur ».
        assert!(c.contains(&Cmd::Join));
        // Infobulle : invité sur l'ordinateur ; avec une autre session, le nombre.
        assert_eq!(tooltip(&s, &tr(Lang::Fr)), "KyberNow Link · invité sur Atelier");
        assert_eq!(tooltip(&s, &tr(Lang::En)), "KyberNow Link · guest on Atelier");
        let two = State { sessions: vec![session_atelier(), guest_session(ShareRole::Spectator)], ..s };
        assert_eq!(tooltip(&two, &tr(Lang::Fr)), "KyberNow Link · en session sur 2 ordinateurs");
    }

    #[test]
    fn station_en_cours() {
        let mut c = atelier();
        c.station.as_mut().unwrap().busy = Some(Busy::Restarting);
        let s = State { computers: vec![c.clone()], ..Default::default() };
        let l = lines(&s, Lang::Fr);
        assert_eq!(l[11..13], ["  ~La Station redémarre…", "  ~Mettre à jour la Station (0.5.3)"]);
        // Partie pendant le redémarrage : elle revient d'elle-même, pas de réveil.
        c.online = Some(false);
        c.can_wake = true;
        let s = State { computers: vec![c.clone()], ..Default::default() };
        let l = lines(&s, Lang::Fr);
        assert_eq!(l[..2], ["{ambre} Atelier — Hors ligne >", "  ~Se connecter (Jeu)"]);
        assert!(l.contains(&"  ~La Station redémarre…".to_string()));
        assert!(!l.contains(&"  Ouvrir Admin".to_string()));
        c.station.as_mut().unwrap().busy = Some(Busy::Updating);
        let l = lines(&State { computers: vec![c], ..Default::default() }, Lang::En);
        assert!(l.contains(&"  ~Restart the Station".to_string()));
        assert!(l.contains(&"  ~Updating the Station…".to_string()));
    }

    #[test]
    fn l_heure_dans_chaque_langue() {
        assert_eq!(clock(Lang::Fr, 18, 0), "18\u{a0}h");
        assert_eq!(clock(Lang::Fr, 9, 5), "9\u{a0}h\u{a0}05");
        assert_eq!(clock(Lang::En, 0, 0), "12\u{a0}AM");
        assert_eq!(clock(Lang::En, 12, 30), "12:30\u{a0}PM");
        assert_eq!(clock(Lang::En, 18, 0), "6\u{a0}PM");
    }

    #[test]
    fn station_trop_ancienne_et_personnalise() {
        let c = Computer { station: None, custom: true, profile: "max".into(), ..atelier() };
        let s = State { computers: vec![c], ..Default::default() };
        let l = lines(&s, Lang::Fr);
        assert_eq!(
            l[..12],
            [
                "{vert} Atelier — En ligne >",
                "  Se connecter (Personnalisé)",
                "  ---",
                "  Profil >",
                "    Jeu",
                "    Bureau",
                "    Max",
                "    Auto",
                "    (o) ~Personnalisé",
                "  Réglages",
                "  ---",
                "  Ouvrir Admin",
            ]
        );
        assert_eq!(l[12], "---");
        // Profil Auto : coché comme les autres, « Se connecter (Auto) ».
        let c = Computer { profile: "auto".into(), ..atelier() };
        let l = lines(&State { computers: vec![c], ..Default::default() }, Lang::Fr);
        assert_eq!(l[1], "  Se connecter (Auto)");
        assert_eq!(l[7], "    (o) Auto");
    }

    #[test]
    fn commandes() {
        let s = State { computers: vec![atelier(), salon()], ..Default::default() };
        let mut c = Vec::new();
        cmds(&build(&s, &tr(Lang::Fr)), &mut c);
        assert!(c.contains(&Cmd::Connect("a".into())));
        assert!(c.contains(&Cmd::Profile("b".into(), "max")));
        assert!(c.contains(&Cmd::Update("a".into())));
        assert!(c.contains(&Cmd::Wake("b".into())));
        assert!(!c.contains(&Cmd::Admin("b".into())));
        assert_eq!(c.last(), Some(&Cmd::Quit));
    }

    #[test]
    fn comptes() {
        let lea = Account { key: "share.kybernow.app|1".into(), name: "Léa".into() };
        let s = State { accounts: vec![lea.clone(), Account { key: "relais.exemple.org|2".into(), name: "Atelier Martin".into() }], ..Default::default() };
        let fr = lines(&s, Lang::Fr);
        assert_eq!(
            fr[..9],
            [
                "Compte\u{202f}: Léa >",
                "  Changer de compte",
                "  Gérer le compte",
                "  Se déconnecter",
                "Compte\u{202f}: Atelier Martin >",
                "  Changer de compte",
                "  Gérer le compte",
                "  Se déconnecter",
                "Ouvrir KyberNow Link *"
            ]
        );
        let en = lines(&State { accounts: vec![lea.clone()], ..Default::default() }, Lang::En);
        assert_eq!(en[..4], ["Account: Léa >", "  Switch account", "  Manage account", "  Sign out"]);
        let mut c = Vec::new();
        cmds(&build(&s, &tr(Lang::Fr)), &mut c);
        assert_eq!(c[..3], [Cmd::SwitchAccount(lea.key.clone()), Cmd::ManageAccount(lea.key.clone()), Cmd::SignOutAccount(lea.key)]);
        // Sans compte : rien.
        assert!(!lines(&State::default(), Lang::Fr).iter().any(|l| l.starts_with("Compte")));
    }

    #[test]
    fn notification_elidee() {
        let t = tr(Lang::Fr);
        assert_eq!(t("notify.station_update_title", &[("name", "Atelier")]), "Mise à jour de la Station d'Atelier");
        assert_eq!(t("notify.station_update_title", &[("name", "Bureau-Salon")]), "Mise à jour de la Station de Bureau-Salon");
        assert_eq!(tr(Lang::En)("notify.station_update_title", &[("name", "Atelier")]), "Station update for Atelier");
    }

    #[test]
    fn catalogues() {
        assert_eq!(APP.mismatched_keys(), Vec::<String>::new());
    }
}
