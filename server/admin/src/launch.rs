//! App ouverte sur l'ordinateur au début de la session d'un appareil :
//! Steam Big Picture pour l'Apple TV, Playnite, Excel pour un bureau à
//! distance… Réglée dans Admin (Accès, l'appareil choisi), gardée sur l'appareil
//! (`Device.launch`, `devices.json`).
//!
//! **Catalogue.** Pour ne jamais taper de chemin, Admin propose tout ce que
//! montre le menu Démarrer de l'utilisateur (`shell:AppsFolder` : apps
//! classiques par leurs raccourcis, apps du Store, jeux ajoutés au menu), avec
//! leur icône, plus des suggestions détectées (Steam Big Picture, Playnite,
//! Xbox, GOG Galaxy, Epic, EA app, Ubisoft Connect, Battle.net) et un
//! explorateur limité à quelques dossiers (Programmes, Bureau…). Le menu
//! Démarrer et les apps du Store sont propres au compte connecté : un agent
//! (`kyber-admin display-agent apps`) les lit **avec le compte de
//! l'utilisateur** dans sa session, écrit les icônes dans son profil, et
//! Admin recopie le tout dans son dossier de données (`apps/`).
//!
//! **Lancement.** Une fois l'écran virtuel en place (l'app s'ouvre dessus, à
//! la bonne définition), `display-agent launch` tourne avec le compte de
//! l'utilisateur : `ShellExecute` d'une adresse (`steam://open/bigpicture`),
//! d'un raccourci du menu Démarrer (`shell:AppsFolder\…`) ou d'un exécutable.
//! Une app déjà ouverte est ramenée au premier plan. Session Windows
//! verrouillée : on attend le déverrouillage (2 min au plus). À la fin de la
//! session, l'app est fermée si l'appareil le demande (adresse de fermeture
//! de la suggestion, sinon `WM_CLOSE` à ses fenêtres) ; si un autre appareil
//! prend la main avec la même app, elle reste ouverte.
//!
//! Sur Mac, l'agent Swift fait le même travail ; sur une Station Linux,
//! Admin lui-même (fichiers `.desktop`, `systemd-run --user`), voir
//! `linux_apps.rs`.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::activity::Activity;
use crate::display::now_secs;
use crate::i18n::Msg;
use crate::titles::{self, book::Book, files::Go, open::{Asked, Opened}, pictures};

const DIR: &str = "apps";
/// Une icône telle que le système la donne.
const MAX_ICON: u64 = 4 * 1024 * 1024;
const CATALOGUE_FILE: &str = "catalogue.json";
const ICONS_DIR: &str = "icons";
/// Temps laissé à la session Windows pour être déverrouillée avant de renoncer.
pub const UNLOCK_WAIT: Duration = Duration::from_secs(120);
/// Reprise de main : l'app du précédent est gardée pour le suivant pendant ce délai.
const KEEP_WINDOW: Duration = Duration::from_secs(60);
/// Temps laissé aux agents (catalogue, lancement, fermeture).
#[cfg_attr(not(windows), allow(dead_code))]
const AGENT_TIMEOUT_MS: u32 = 30_000;
/// La lecture des apps et des jeux, en fond et après tout le reste : plus longue sur un ordinateur chargé.
#[cfg_attr(not(windows), allow(dead_code))]
const READ_TIMEOUT_MS: u32 = 120_000;
/// Temps passé au plus à faire des images, par lecture.
const PICTURES_WITHIN: Duration = Duration::from_secs(12);
/// Mac, Linux : une lecture plus longue est abandonnée (un disque qui ne répond pas).
#[cfg_attr(windows, allow(dead_code))]
const READ_WITHIN: Duration = Duration::from_secs(120);
/// Entre deux regards sur les dossiers des jeux, puis entre deux lectures.
const LOOK_EVERY: Duration = Duration::from_secs(60);
const READ_EVERY: Duration = Duration::from_secs(120);
/// Relue au moins une fois par jour (secondes) : une autre personne a pu
/// ouvrir l'ordinateur, une app se ranger dans un sous-dossier du menu.
const READ_AT_LEAST: u64 = 24 * 3600;
/// Tour de veille : une app encore ouverte pour un appareil qui n'est plus en session.
const TICK: Duration = Duration::from_secs(2);

/// Ce qu'on ouvre : une entrée du menu Démarrer (identifiant d'application
/// Windows, AUMID), une adresse (`steam://…`) ou un exécutable (ou raccourci).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LaunchKind {
    App,
    Uri,
    Path,
}

/// Le réglage d'un appareil.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Launch {
    pub kind: LaunchKind,
    pub target: String,
    /// Nom affiché (celui du catalogue).
    pub name: String,
    /// Fichier d'icône dans `apps/icons` (`<16 hex>.png`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Exécutable, pour reconnaître l'app déjà ouverte et la fermer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exe: Option<String>,
    /// Adresse qui ferme l'app (`steam://close/bigpicture`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub close: Option<String>,
    /// Fermer l'app à la fin de la session.
    #[serde(default)]
    pub close_at_end: bool,
    /// Ne pas l'ouvrir quand l'appareil se connecte en profil Bureau.
    #[serde(default)]
    pub skip_desktop: bool,
}

impl Launch {
    /// L'app sait-elle se fermer proprement (adresse de fermeture, ou
    /// exécutable connu dont on ferme les fenêtres) ?
    pub fn can_close(&self) -> bool {
        self.close.is_some() || self.exe.is_some() || self.kind != LaunchKind::Uri
    }
}

/// Une entrée du menu Démarrer.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppEntry {
    /// Identifiant d'application Windows (AUMID).
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exe: Option<String>,
    /// Rangée parmi les jeux par le système (Mac, Linux).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub game: bool,
    /// Mac : un jeu de GOG, son identifiant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gog: Option<String>,
}

/// Un lanceur connu, détecté sur l'ordinateur.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Suggestion {
    pub id: String,
    pub name: String,
    pub kind: LaunchKind,
    pub target: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub close: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exe: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

/// Un dossier où l'explorateur « Autre… » peut aller.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Root {
    /// `programs`, `programs86`, `desktop`, `userPrograms` (libellé dans l'interface).
    pub id: String,
    pub path: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Catalogue {
    #[serde(default)]
    pub refreshed_at: u64,
    /// Compte Windows dont c'est le menu Démarrer.
    #[serde(default)]
    pub user: Option<String>,
    #[serde(default)]
    pub apps: Vec<AppEntry>,
    #[serde(default)]
    pub suggestions: Vec<Suggestion>,
    #[serde(default)]
    pub roots: Vec<Root>,
    /// Pourquoi la dernière lecture a échoué (personne de connecté…).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Les titres de l'accueil de Link (docs/titres.md) : les jeux des
    /// lanceurs, puis les apps. `None` : catalogue d'une version d'avant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub titles: Option<Vec<titles::Title>>,
    /// Dossiers dont la date dit qu'il faut relire, et leur empreinte.
    #[serde(default)]
    pub watched: Vec<String>,
    #[serde(default)]
    pub signature: String,
    /// Des images restent à faire.
    #[serde(default)]
    pub unfinished: bool,
    /// Titres laissés de côté, au-delà de `titles::MAX_TITLES`.
    #[serde(default)]
    pub cut: usize,
    /// Mac : bibliothèques sur un disque externe, pas lues tant qu'on ne l'a
    /// pas demandé ; et si on l'a demandé.
    #[serde(default)]
    pub left_out: usize,
    #[serde(default)]
    pub outside: bool,
}

/// Ce que l'agent `apps` renvoie (écrit avec le compte de l'utilisateur).
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct AgentCatalogue {
    pub user: Option<String>,
    pub apps: Vec<AppEntry>,
    pub suggestions: Vec<Suggestion>,
    pub roots: Vec<Root>,
    /// Dossier où l'agent a écrit les icônes (dans le profil de l'utilisateur).
    pub icons_dir: String,
    /// Les jeux des lanceurs.
    #[serde(default)]
    pub library: Library,
}

/// Les jeux des lanceurs, tels que l'agent les rend.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Library {
    pub games: Vec<titles::Game>,
    /// Dossier où l'agent a fait leurs images.
    pub pictures_dir: String,
    pub unfinished: bool,
    pub watched: Vec<String>,
    pub signature: String,
    /// Jeux trouvés au-delà de `titles::MAX_FOUND`.
    #[serde(default)]
    pub cut: usize,
    #[serde(default)]
    pub left_out: usize,
}

/// Lit les bibliothèques des lanceurs, et fait leurs images dans `pictures`.
/// `go` faux : une session commence, la lecture s'arrête et ne rend rien.
#[cfg_attr(not(any(windows, target_os = "macos", target_os = "linux")), allow(dead_code))]
pub fn read_library(places: &titles::Places, pictures: &Path, program_icon: &dyn Fn(&Path) -> Option<Vec<u8>>, go: Go) -> Result<Library> {
    let watched = places.watched();
    // L'empreinte d'abord : un jeu installé pendant la lecture fera relire.
    let signature = titles::signature(&watched);
    let mut found = places.scan(go);
    // Les derniers joués d'abord : leurs images aussi.
    found.sort_by_key(|f| std::cmp::Reverse(f.played));
    let cut = found.len().saturating_sub(titles::MAX_FOUND);
    found.truncate(titles::MAX_FOUND);
    let (games, complete) = pictures::export(found, pictures, Instant::now() + PICTURES_WITHIN, program_icon, go);
    if !go() {
        bail!(STOPPED);
    }
    Ok(Library { games, pictures_dir: pictures.display().to_string(), unfinished: !complete, watched, signature, cut, left_out: places.left_out() })
}

const STOPPED: &str = "lecture arrêtée : une session commence";

/// Lit à part, après tout le reste, `within` au plus : un disque qui ne répond
/// pas ne retient que ce fil, et une seule lecture à la fois (`reading`).
#[cfg_attr(windows, allow(dead_code))]
fn apart<T: Send + 'static>(reading: &Arc<std::sync::atomic::AtomicBool>, within: Duration, go: Go, read: impl FnOnce(Go) -> Result<T> + Send + 'static) -> Result<T> {
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    struct Done(Arc<AtomicBool>);
    impl Drop for Done {
        fn drop(&mut self) {
            self.0.store(false, SeqCst);
        }
    }
    let stop = Arc::new(AtomicBool::new(false));
    let end = Instant::now() + within;
    while reading.swap(true, SeqCst) {
        if !go() {
            bail!(STOPPED);
        }
        if Instant::now() >= end {
            bail!("la lecture d'avant n'est pas finie");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let done = Done(reading.clone());
    let (tx, rx) = std::sync::mpsc::channel();
    let stopped = stop.clone();
    std::thread::Builder::new().name("lecture".into()).spawn(move || {
        let _done = done;
        step_back();
        let _ = tx.send(read(&|| !stopped.load(SeqCst)));
    })?;
    loop {
        use std::sync::mpsc::RecvTimeoutError::{Disconnected, Timeout};
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(r) => return r,
            Err(Disconnected) => bail!("lecture interrompue"),
            Err(Timeout) => {}
        }
        let late = Instant::now() >= end;
        if late || !go() {
            stop.store(true, SeqCst);
            bail!("{}", if late { "lecture trop longue" } else { STOPPED });
        }
    }
}

/// Ce fil passe après ce que fait la personne, disque compris.
#[cfg_attr(windows, allow(dead_code))]
fn step_back() {
    #[cfg(target_os = "macos")]
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_UTILITY, 0);
    }
    // Sous Linux, l'un et l'autre valent pour le seul fil qui les demande.
    #[cfg(target_os = "linux")]
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, 0, 10);
        const PROCESS: i32 = 1;
        const IDLE: i32 = 3 << 13;
        libc::syscall(libc::SYS_ioprio_set, PROCESS, 0, IDLE);
    }
}

/// L'app ouverte en ce moment par Admin, et pour qui.
#[derive(Debug, Clone)]
struct Running {
    device_id: String,
    device_name: String,
    launch: Launch,
    pid: Option<u32>,
    /// Choisi à l'accueil : le fil d'Admin ne le nomme pas.
    title: bool,
}

/// Où en est le titre choisi à l'accueil (docs/titres.md, « Lancement »).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TitleState {
    Locked,
    Starting,
    Launcher,
    Updating,
    Open,
    Front,
    Late,
    Silent,
    Gone,
    Failed,
    Unknown,
}

impl From<Asked> for TitleState {
    fn from(a: Asked) -> Self {
        match a {
            Asked::Starting => TitleState::Starting,
            Asked::Launcher => TitleState::Launcher,
            Asked::Updating => TitleState::Updating,
            Asked::Front => TitleState::Front,
            Asked::Gone => TitleState::Gone,
        }
    }
}

/// Le titre de la session en cours.
#[derive(Debug, Clone)]
struct Current {
    /// Le numéro de cette demande : une plus récente arrête celle-ci.
    turn: u64,
    id: String,
    device_id: String,
    /// Le compte de l'appareil, opaque, pour ses dernières parties.
    who: String,
    state: TitleState,
    launcher: Option<String>,
    /// Quand il a été demandé (secondes Unix), et vu ouvert.
    at: Option<u64>,
    open_since: Option<Instant>,
    /// Le dossier du jeu, une fois demandé.
    dir: Option<PathBuf>,
}

/// Un titre à ouvrir au début de la session d'un appareil.
#[derive(Debug, Clone)]
pub struct Wanted {
    pub title: titles::Title,
    /// Ce que l'on ouvre ; pour un jeu, seul son identifiant compte.
    pub launch: Launch,
    pub who: String,
}

impl Wanted {
    /// `begin` : l'app « Au début de la session » de l'appareil. Si c'est
    /// elle que l'on a choisie, elle se ferme à la fin comme d'habitude ; un
    /// autre titre reste ouvert.
    pub fn new(title: titles::Title, begin: Option<&Launch>, who: String) -> Wanted {
        let mut launch = title.launch.clone().unwrap_or_else(|| Launch {
            kind: LaunchKind::Uri,
            target: title.id.clone(),
            name: title.name.clone(),
            icon: None,
            exe: None,
            close: None,
            close_at_end: false,
            skip_desktop: false,
        });
        launch.close_at_end = begin.is_some_and(|b| b.kind == launch.kind && b.target == launch.target && b.close_at_end);
        Wanted { title, launch, who }
    }
}

/// Ce que le lanceur demande à l'ordinateur (simulé dans les essais).
pub trait Computer: Send + Sync {
    /// `go` faux : une session commence, s'arrêter tout de suite.
    fn read(&self, work: &Path, go: Go) -> Result<AgentCatalogue>;
    fn locked(&self) -> bool;
    fn launch(&self, launch: &Launch) -> Result<Value>;
    fn close(&self, launch: &Launch, pid: Option<u32>) -> Result<Value>;
    /// Ouvre un jeu par son identifiant, relu dans sa bibliothèque.
    fn open_title(&self, id: &str) -> Result<Opened>;
    /// Un programme de ce dossier tourne, hors de ceux de `but`.
    fn runs_in(&self, dir: &Path, but: &[u32]) -> Option<u32>;
    /// Celui-là tourne encore.
    fn still_in(&self, pid: u32, dir: &Path) -> bool;
    /// Le programme de ce dossier qui a une fenêtre ; `front` : la mettre devant.
    fn window(&self, dir: &Path, front: bool) -> Option<u32>;
}

#[derive(Default)]
struct ThisComputer {
    /// Une lecture est en cours, ou bloquée sur un disque.
    #[cfg_attr(windows, allow(dead_code))]
    reading: Arc<std::sync::atomic::AtomicBool>,
}

impl Computer for ThisComputer {
    fn read(&self, work: &Path, go: Go) -> Result<AgentCatalogue> {
        #[cfg(windows)]
        return platform::read_catalogue(work, go);
        #[cfg(not(windows))]
        {
            let work = work.to_path_buf();
            apart(&self.reading, READ_WITHIN, go, move |go| platform::read_catalogue(&work, go))
        }
    }
    fn locked(&self) -> bool {
        platform::session_locked()
    }
    fn launch(&self, launch: &Launch) -> Result<Value> {
        platform::launch(launch)
    }
    fn close(&self, launch: &Launch, pid: Option<u32>) -> Result<Value> {
        platform::close(launch, pid)
    }
    fn open_title(&self, id: &str) -> Result<Opened> {
        platform::open_title(id)
    }
    fn runs_in(&self, dir: &Path, but: &[u32]) -> Option<u32> {
        titles::procs::running_in(dir).into_iter().find(|p| !but.contains(p))
    }
    fn still_in(&self, pid: u32, dir: &Path) -> bool {
        titles::procs::still_in(pid, dir)
    }
    fn window(&self, dir: &Path, front: bool) -> Option<u32> {
        platform::window(dir, front).unwrap_or_default()
    }
}

/// Les attentes d'un titre.
#[derive(Debug, Clone, Copy)]
struct Pace {
    unlock: Duration,
    /// Entre deux regards, puis au-delà duquel on dit qu'on ne le voit pas, puis qu'on renonce.
    look: Duration,
    seen_within: Duration,
    give_up: Duration,
    /// Un jeu ouvert : tourne-t-il encore ?
    still: Duration,
}

const PACE: Pace = Pace {
    unlock: UNLOCK_WAIT,
    look: Duration::from_secs(3),
    seen_within: Duration::from_secs(180),
    give_up: Duration::from_secs(3600),
    still: Duration::from_secs(20),
};

#[derive(Default)]
struct State {
    title: Option<Current>,
    turns: u64,
    /// L'app du début, et les titres choisis ensuite.
    running: Vec<Running>,
    /// Reprise de main : l'app visée par l'appareil qui arrive, avec son nom.
    keep: Option<(String, String, Instant)>,
}

/// L'ordinateur sert : une session, un partage, un prêt.
pub type Busy = Arc<dyn Fn() -> bool + Send + Sync>;

impl State {
    /// Une app ouverte ; la même, déjà là, change de main.
    fn runs(&mut self, mut r: Running) {
        if let Some(i) = self.running.iter().position(|x| x.launch.target == r.launch.target) {
            let was = self.running.remove(i);
            r.pid = r.pid.or(was.pid);
        }
        self.running.push(r);
    }
}

type EventSink = Arc<dyn Fn(&str, Msg) + Send + Sync>;

pub struct Launcher {
    dir: PathBuf,
    state: Mutex<State>,
    catalogue: Mutex<Option<Catalogue>>,
    /// Une lecture du catalogue à la fois.
    refresh_lock: Mutex<()>,
    events: Mutex<Option<EventSink>>,
    /// Favoris, cachés, dernières parties (`titles.json`).
    pub book: Arc<Book>,
    computer: Box<dyn Computer>,
    pace: Pace,
    /// Dernier regard sur les dossiers des jeux, dernière lecture essayée.
    looked: Mutex<(Option<Instant>, Option<Instant>)>,
    /// Un titre a disparu : relire, même si rien d'autre ne le dit.
    stale: std::sync::atomic::AtomicBool,
    busy: Mutex<Option<Busy>>,
}

impl Launcher {
    pub fn new(data_dir: &Path) -> Arc<Self> {
        Self::on(data_dir, Box::new(ThisComputer::default()), PACE)
    }

    fn on(data_dir: &Path, computer: Box<dyn Computer>, pace: Pace) -> Arc<Self> {
        Arc::new(Self {
            dir: data_dir.join(DIR),
            state: Mutex::new(State::default()),
            catalogue: Mutex::new(None),
            refresh_lock: Mutex::new(()),
            events: Mutex::new(None),
            book: Arc::new(Book::load(data_dir)),
            computer,
            pace,
            looked: Mutex::new((None, None)),
            stale: std::sync::atomic::AtomicBool::new(false),
            busy: Mutex::new(None),
        })
    }

    /// Fil des événements de la vue d'ensemble.
    pub fn on_event(&self, f: EventSink) {
        *self.events.lock().unwrap() = Some(f);
    }

    fn event(&self, kind: &str, msg: Msg) {
        if let Some(f) = self.events.lock().unwrap().as_ref() {
            f(kind, msg);
        } else {
            tracing::info!("{msg}");
        }
    }

    // --- Catalogue -----------------------------------------------------------

    fn icons_dir(&self) -> PathBuf {
        self.dir.join(ICONS_DIR)
    }

    /// Le catalogue tel qu'il a été lu la dernière fois (vide avant la première lecture).
    pub fn catalogue(&self) -> Catalogue {
        let mut cached = self.catalogue.lock().unwrap();
        if let Some(c) = cached.as_ref() {
            return c.clone();
        }
        let c: Catalogue = std::fs::read(self.dir.join(CATALOGUE_FILE))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        titles::files::allow_outside(c.outside);
        *cached = Some(c.clone());
        c
    }

    /// Relit le menu Démarrer et les suggestions (bloquant : l'agent tourne
    /// dans la session de l'utilisateur), et garde le résultat. Sans
    /// utilisateur connecté, le catalogue précédent reste, avec l'erreur.
    /// Demandé par quelqu'un : les disques externes du Mac sont lus aussi, et
    /// le seront ensuite ; une session qui commence arrête tout de même.
    pub fn refresh(&self) -> Catalogue {
        let busy = self.busy.lock().unwrap().clone();
        let already = busy.as_ref().is_none_or(|b| b());
        self.read_again(true, &|| already || !busy.as_ref().is_some_and(|b| b()))
    }

    fn read_again(&self, asked: bool, go: Go) -> Catalogue {
        let _one = self.refresh_lock.lock().unwrap();
        let mut previous = self.catalogue();
        let outside = previous.outside || asked;
        titles::files::allow_outside(outside);
        self.looked.lock().unwrap().1 = Some(Instant::now());
        self.stale.store(false, std::sync::atomic::Ordering::SeqCst);
        match self.computer.read(&self.dir, go) {
            Ok(agent) => {
                let icons = self.icons_dir();
                let _ = std::fs::create_dir_all(&icons);
                // L'agent dit où il a mis ses fichiers : on les lit avec les
                // droits de l'utilisateur, jamais avec ceux du service.
                let read_as_user = |path: &Path, max: u64| platform::as_user(|| titles::files::read(path, max)).flatten();
                let mut kept = Vec::new();
                for icon in agent.apps.iter().filter_map(|a| a.icon.as_deref()).chain(agent.suggestions.iter().filter_map(|s| s.icon.as_deref())) {
                    if !go() {
                        return self.read_later(previous);
                    }
                    if !icon_name_ok(icon) {
                        continue;
                    }
                    // Décodée et réécrite : l'image vient d'un autre programme.
                    let from = Path::new(&agent.icons_dir).join(icon);
                    let Some(bytes) = read_as_user(&from, MAX_ICON).and_then(|b| pictures::icon(&b)) else { continue };
                    if std::fs::write(icons.join(icon), bytes).is_err() {
                        continue;
                    }
                    kept.push(icon.to_string());
                }
                // Les icônes des apps disparues partent.
                if let Ok(entries) = std::fs::read_dir(&icons) {
                    for e in entries.flatten() {
                        let name = e.file_name().to_string_lossy().into_owned();
                        if !kept.iter().any(|k| *k == name) {
                            let _ = std::fs::remove_file(e.path());
                        }
                    }
                }
                let library = agent.library;
                let mut catalogue = Catalogue {
                    refreshed_at: now_secs(),
                    user: agent.user,
                    apps: agent
                        .apps
                        .into_iter()
                        .map(|mut a| {
                            a.icon = a.icon.filter(|i| kept.contains(i));
                            a
                        })
                        .collect(),
                    suggestions: agent
                        .suggestions
                        .into_iter()
                        .map(|mut s| {
                            s.icon = s.icon.filter(|i| kept.contains(i));
                            s
                        })
                        .collect(),
                    roots: agent.roots,
                    error: None,
                    titles: None,
                    watched: library.watched,
                    signature: library.signature,
                    unfinished: library.unfinished,
                    cut: 0,
                    left_out: library.left_out,
                    outside,
                };
                let pictures_dir = self.pictures_dir();
                let _ = std::fs::create_dir_all(&pictures_dir);
                let (mut titles, cut) = self.book.choose(titles::assemble(&catalogue, library.games));
                catalogue.cut = cut + library.cut;
                for t in &mut titles {
                    if !go() {
                        return self.read_later(previous);
                    }
                    // Un jeu de lanceur : l'image faite par l'agent ; sinon, l'icône déjà gardée.
                    let bytes = t.image.take().and_then(|name| match t.launch {
                        None => read_as_user(&pictures::made(&library.pictures_dir, &name)?, pictures::MAX_SERVED),
                        Some(_) => titles::files::read(&icons.join(name), pictures::MAX_SERVED),
                    });
                    t.image = bytes.and_then(|b| pictures::keep(&b, &pictures_dir));
                }
                pictures::clean(&pictures_dir, &titles.iter().filter_map(|t| t.image.clone()).collect::<Vec<_>>());
                catalogue.titles = Some(titles);
                let _ = std::fs::create_dir_all(&self.dir);
                if let Ok(bytes) = serde_json::to_vec_pretty(&catalogue) {
                    let _ = titles::files::write_whole(&self.dir.join(CATALOGUE_FILE), &bytes);
                }
                tracing::info!(
                    "catalogue des apps relu : {} apps, {} suggestions, {} titres ({})",
                    catalogue.apps.len(),
                    catalogue.suggestions.len(),
                    catalogue.titles.as_ref().map_or(0, Vec::len),
                    catalogue.user.as_deref().unwrap_or("?")
                );
                *self.catalogue.lock().unwrap() = Some(catalogue.clone());
                catalogue
            }
            Err(_) if !go() => self.read_later(previous),
            Err(e) => {
                tracing::warn!("catalogue des apps : {e:#}");
                previous.error = Some(format!("{e:#}"));
                *self.catalogue.lock().unwrap() = Some(previous.clone());
                previous
            }
        }
    }

    /// Une session a commencé pendant la lecture : rien n'en est gardé, la
    /// liste d'avant reste, et sera relue dès que l'ordinateur ne sert plus.
    fn read_later(&self, previous: Catalogue) -> Catalogue {
        self.stale.store(true, std::sync::atomic::Ordering::SeqCst);
        *self.looked.lock().unwrap() = (None, None);
        previous
    }

    /// Chemin d'une icône du catalogue, si le nom est sain et le fichier là.
    pub fn icon_path(&self, name: &str) -> Option<PathBuf> {
        if !icon_name_ok(name) {
            return None;
        }
        let path = self.icons_dir().join(name);
        path.is_file().then_some(path)
    }

    // --- Titres de l'accueil (docs/titres.md) ----------------------------------

    fn pictures_dir(&self) -> PathBuf {
        self.dir.join("titles")
    }

    /// Les titres trouvés ; `None` : jamais lus.
    pub fn titles(&self) -> Option<Vec<titles::Title>> {
        self.catalogue().titles
    }

    /// L'image d'un titre (`pictures::is_name`).
    pub fn picture_path(&self, name: &str) -> Option<PathBuf> {
        let path = self.pictures_dir().join(pictures::is_name(name).then_some(name)?);
        path.is_file().then_some(path)
    }

    /// Un appareil regarde l'accueil : si un jeu ou une app est arrivé ou
    /// parti, la liste est relue en fond. Rien tant que l'ordinateur sert, et
    /// une lecture commencée s'arrête dès qu'il sert.
    pub fn look(self: &Arc<Self>, busy: Busy) {
        self.busy.lock().unwrap().get_or_insert_with(|| busy.clone());
        {
            let mut looked = self.looked.lock().unwrap();
            if busy() || looked.0.is_some_and(|at| at.elapsed() < LOOK_EVERY) {
                return;
            }
            looked.0 = Some(Instant::now());
        }
        let me = self.clone();
        tokio::task::spawn_blocking(move || {
            if me.looked.lock().unwrap().1.is_some_and(|at| at.elapsed() < READ_EVERY) {
                return;
            }
            let c = me.catalogue();
            let known = c.titles.is_some() && !c.unfinished && !me.stale.load(std::sync::atomic::Ordering::SeqCst) && now_secs().saturating_sub(c.refreshed_at) < READ_AT_LEAST;
            // Ces dossiers sont ceux de l'utilisateur : regardés avec ses droits.
            // Personne d'ouvert : la liste gardée reste.
            let same = || platform::as_user(|| titles::signature(&c.watched)).is_none_or(|s| s == c.signature);
            if !known || !same() {
                me.read_again(false, &|| !busy());
            }
        });
    }

    // --- Explorateur « Autre… » ----------------------------------------------

    /// Les dossiers autorisés (sans `path`), ou le contenu d'un dossier :
    /// sous-dossiers, exécutables et raccourcis.
    pub fn browse(&self, path: Option<&str>) -> Result<Value> {
        let roots = self.catalogue().roots;
        let Some(path) = path.filter(|p| !p.trim().is_empty()) else {
            return Ok(json!({ "roots": roots }));
        };
        let (dir, root) = within_roots(path, &roots)?;
        let mut folders = Vec::new();
        let mut files = Vec::new();
        for entry in std::fs::read_dir(&dir).with_context(|| format!("lecture de {}", dir.display()))?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name.starts_with('$') {
                continue;
            }
            let Ok(kind) = entry.file_type() else { continue };
            let full = entry.path().display().to_string();
            if kind.is_dir() {
                folders.push(json!({ "name": name, "path": full }));
            } else if is_launchable(&name) {
                files.push(json!({ "name": name, "path": full }));
            }
        }
        let by_name = |a: &Value, b: &Value| {
            a["name"].as_str().unwrap_or("").to_lowercase().cmp(&b["name"].as_str().unwrap_or("").to_lowercase())
        };
        folders.sort_by(by_name);
        files.sort_by(by_name);
        let parent = if same_path(&dir, Path::new(&root.path)) {
            None
        } else {
            dir.parent().map(|p| p.display().to_string())
        };
        Ok(json!({ "path": dir.display().to_string(), "root": root.id, "parent": parent, "folders": folders, "files": files }))
    }

    /// Vérifie et normalise un réglage venu de l'interface.
    pub fn validate(&self, mut launch: Launch) -> Result<Launch> {
        launch.name = launch.name.trim().chars().take(80).collect();
        launch.target = launch.target.trim().to_string();
        if launch.name.is_empty() || launch.target.is_empty() || launch.target.len() > 400 {
            bail!("réglage d'app invalide");
        }
        launch.icon = launch.icon.filter(|i| icon_name_ok(i));
        let catalogue = self.catalogue();
        match launch.kind {
            LaunchKind::App => {
                if let Some(app) = catalogue.apps.iter().find(|a| a.id == launch.target) {
                    launch.exe = app.exe.clone();
                    if launch.icon.is_none() {
                        launch.icon = app.icon.clone();
                    }
                }
                launch.close = None;
            }
            LaunchKind::Uri => {
                // Seules les adresses des suggestions : pas d'adresse libre.
                let Some(s) = catalogue.suggestions.iter().find(|s| s.kind == LaunchKind::Uri && s.target == launch.target) else {
                    bail!("adresse inconnue : {}", launch.target);
                };
                launch.close = s.close.clone();
                launch.exe = s.exe.clone();
                if launch.icon.is_none() {
                    launch.icon = s.icon.clone();
                }
            }
            LaunchKind::Path => {
                let suggested = catalogue.suggestions.iter().find(|s| s.kind == LaunchKind::Path && s.target == launch.target);
                if suggested.is_none() {
                    let (file, _) = within_roots(&launch.target, &catalogue.roots)?;
                    let file_name = file.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                    if !file.is_file() || !is_launchable(&file_name) {
                        bail!("fichier introuvable ou non exécutable : {}", launch.target);
                    }
                    launch.target = file.display().to_string();
                }
                launch.close = suggested.and_then(|s| s.close.clone());
                launch.exe = suggested.and_then(|s| s.exe.clone()).or_else(|| {
                    launch.target.to_lowercase().ends_with(".exe").then(|| launch.target.clone())
                });
                if launch.icon.is_none() {
                    launch.icon = suggested.and_then(|s| s.icon.clone());
                }
            }
        }
        if !launch.can_close() {
            launch.close_at_end = false;
        }
        Ok(launch)
    }

    // --- Sessions ------------------------------------------------------------

    /// Un appareil ouvre une session : son app est lancée en fond (après le
    /// déverrouillage de Windows s'il le faut).
    pub fn session_started(self: &Arc<Self>, device_id: String, device_name: String, launch: Launch, profile: Option<String>) {
        if launch.skip_desktop && profile.as_deref() == Some("Bureau") {
            tracing::info!("{device_name} en profil Bureau : {} n'est pas ouvert", launch.name);
            return;
        }
        let me = self.clone();
        tokio::task::spawn_blocking(move || me.start_blocking(&device_id, &device_name, launch));
    }

    /// Les autres apps ouvertes par Admin sont fermées d'abord, sauf celles de
    /// `but` : un titre choisi pendant sa session n'emporte pas son app du
    /// début, qui se ferme à la fin.
    fn close_other(&self, launch: &Launch, but: Option<&str>) {
        let others: Vec<Running> = {
            let mut s = self.state.lock().unwrap();
            s.keep = None;
            let all = std::mem::take(&mut s.running);
            let (stay, go) = all.into_iter().partition(|r| r.launch.target == launch.target || but == Some(r.device_id.as_str()));
            s.running = stay;
            go
        };
        others.iter().for_each(|r| self.close_blocking(r));
    }

    fn start_blocking(&self, device_id: &str, device_name: &str, launch: Launch) {
        self.close_other(&launch, None);

        let started = Instant::now();
        let mut waited = false;
        while self.computer.locked() {
            if started.elapsed() >= UNLOCK_WAIT {
                self.event("warn", Msg::new("events.launchLocked").with("app", launch.name.as_str()).with("name", device_name));
                return;
            }
            waited = true;
            std::thread::sleep(Duration::from_secs(1));
        }

        match self.computer.launch(&launch) {
            Ok(v) => {
                let front = v["front"].as_bool().unwrap_or(false);
                let pid = v["pid"].as_u64().map(|p| p as u32);
                let mut s = self.state.lock().unwrap();
                s.runs(Running { device_id: device_id.to_string(), device_name: device_name.to_string(), launch: launch.clone(), pid, title: false });
                drop(s);
                let key = if front {
                    "events.launchFront"
                } else if waited {
                    "events.launchedAfterUnlock"
                } else {
                    "events.launched"
                };
                self.event("info", Msg::new(key).with("app", launch.name.as_str()).with("name", device_name));
            }
            Err(e) => {
                self.event("warn", Msg::new("events.launchFailed").with("app", launch.name.as_str()).with("name", device_name).with("error", format!("{e:#}")));
            }
        }
    }

    /// Un appareil ouvre une session en choisissant un titre : il s'ouvre en
    /// fond, à la place de l'app du début. Rend ce que l'app lit tout de suite.
    /// Le même titre, encore en route : rien de plus, où il en est. Déjà
    /// ouvert : ramené devant, et rouvert seulement s'il s'est fermé.
    pub fn title_started(self: &Arc<Self>, device_id: String, device_name: String, wanted: Wanted) -> Value {
        let (turn, open) = {
            let mut s = self.state.lock().unwrap();
            let same = s.title.as_mut().filter(|t| t.device_id == device_id && t.id == wanted.title.id);
            match same {
                Some(t) if matches!(t.state, TitleState::Locked | TitleState::Starting | TitleState::Launcher | TitleState::Updating) => {
                    drop(s);
                    return self.title_for(&device_id).unwrap_or(Value::Null);
                }
                Some(t) if t.open_since.is_some() && t.dir.is_some() => {
                    t.state = TitleState::Front;
                    (t.turn, t.dir.clone())
                }
                _ => {
                    drop(s);
                    (self.begin_title(&device_id, &wanted, None).unwrap_or_default(), None)
                }
            }
        };
        let answer = self.title_for(&device_id);
        let me = self.clone();
        let run = move || {
            let mut turn = turn;
            if let Some(dir) = open {
                if me.computer.window(&dir, true).is_some() || me.computer.runs_in(&dir, &[]).is_some() {
                    return;
                }
                match me.begin_title(&device_id, &wanted, Some(turn)) {
                    Some(t) => turn = t,
                    // Un autre choix est passé avant.
                    None => return,
                }
            }
            me.run_title(turn, &device_id, &device_name, &wanted);
        };
        if let Err(e) = std::thread::Builder::new().name("titre".into()).spawn(run) {
            tracing::error!("titre : pas de fil pour l'ouvrir : {e}");
            self.tell(turn, |t| t.state = TitleState::Failed);
        }
        answer.unwrap_or(Value::Null)
    }

    /// Une nouvelle demande ; avec `after`, seulement si celle-là est encore la
    /// dernière.
    fn begin_title(&self, device_id: &str, wanted: &Wanted, after: Option<u64>) -> Option<u64> {
        let (turn, ended) = {
            let mut s = self.state.lock().unwrap();
            if after.is_some_and(|a| s.title.as_ref().is_none_or(|t| t.turn != a)) {
                return None;
            }
            s.turns += 1;
            let turn = s.turns;
            (turn, s.title.replace(Current { turn, id: wanted.title.id.clone(), device_id: device_id.into(), who: wanted.who.clone(), state: TitleState::Starting, launcher: None, at: None, open_since: None, dir: None }))
        };
        self.note_length(ended);
        Some(turn)
    }

    /// Où en est le titre de la session de cet appareil, s'il en a un.
    pub fn title_for(&self, device_id: &str) -> Option<Value> {
        let s = self.state.lock().unwrap();
        let t = s.title.as_ref().filter(|t| t.device_id == device_id)?;
        Some(json!({ "id": t.id, "state": t.state, "launcher": t.launcher }))
    }

    /// Change le titre en cours ; faux si la session est finie, ou s'il a été remplacé.
    fn tell(&self, turn: u64, f: impl FnOnce(&mut Current)) -> bool {
        let mut s = self.state.lock().unwrap();
        match s.title.as_mut().filter(|t| t.turn == turn) {
            Some(t) => {
                f(t);
                true
            }
            None => false,
        }
    }

    /// Ouvre le titre et suit ce qu'il devient, jusqu'à ce qu'il se ferme ou
    /// que la session finisse. Le nom du titre ne va ni au fil ni au journal.
    fn run_title(&self, turn: u64, device_id: &str, device_name: &str, wanted: &Wanted) {
        self.close_other(&wanted.launch, Some(device_id));
        let started = Instant::now();
        while self.computer.locked() {
            let late = started.elapsed() >= self.pace.unlock;
            let here = self.tell(turn, |t| t.state = if late { TitleState::Late } else { TitleState::Locked });
            if late && here {
                self.event("warn", Msg::new("events.titleLocked").with("name", device_name));
            }
            if late || !here {
                return;
            }
            std::thread::sleep(self.pace.look.min(Duration::from_secs(1)));
        }
        // La session a pu finir pendant l'attente : rien ne s'ouvre.
        if !self.tell(turn, |t| t.state = TitleState::Starting) {
            return;
        }
        let mut pid = None;
        let opened = if wanted.title.launch.is_some() {
            self.computer.launch(&wanted.launch).map(|v| {
                pid = v["pid"].as_u64().map(|p| p as u32);
                let asked = if v["front"].as_bool().unwrap_or(false) { Asked::Front } else { Asked::Starting };
                Opened { asked, dir: None, launcher: None, before: Vec::new() }
            })
        } else {
            self.computer.open_title(&wanted.title.id)
        };
        let opened = match opened {
            Ok(o) => o,
            Err(_) => {
                self.tell(turn, |t| t.state = TitleState::Failed);
                self.event("warn", Msg::new("events.titleFailed").with("name", device_name));
                return;
            }
        };
        if opened.asked == Asked::Gone {
            // La liste sera relue dès la fin de la session.
            self.stale.store(true, std::sync::atomic::Ordering::SeqCst);
            *self.looked.lock().unwrap() = (None, None);
            self.tell(turn, |t| t.state = TitleState::Gone);
            self.event("warn", Msg::new("events.titleGone").with("name", device_name));
            return;
        }
        let at = now_secs();
        let dir = opened.dir.map(PathBuf::from);
        let here = {
            let mut s = self.state.lock().unwrap();
            let here = s.title.as_mut().filter(|t| t.turn == turn).map(|t| {
                // Une app est ouverte dès qu'elle est lancée ; un jeu, quand on le voit.
                t.state = if dir.is_none() && opened.asked == Asked::Starting { TitleState::Open } else { opened.asked.into() };
                t.launcher = opened.launcher.clone();
                t.at = Some(at);
                t.open_since = (opened.asked == Asked::Front && dir.is_some()).then(Instant::now);
                t.dir = dir.clone();
            });
            if here.is_some() {
                s.runs(Running { device_id: device_id.into(), device_name: device_name.into(), launch: wanted.launch.clone(), pid, title: true });
            }
            here.is_some()
        };
        self.event("info", Msg::new("events.titleOpened").with("name", device_name));
        self.book.played(&wanted.title.id, &wanted.who, at);
        match dir {
            Some(dir) if here => self.follow(turn, &dir, opened.asked, &opened.before),
            None if here => self.lose_sight(turn),
            _ => {}
        }
    }

    /// Un jeu dont on ne connaît pas le dossier : on ne le verra pas s'ouvrir.
    /// Passé le temps d'attente, plus rien n'est dit de lui, et le choisir
    /// encore le redemande.
    fn lose_sight(&self, turn: u64) {
        let started = Instant::now();
        while self.tell(turn, |_| {}) {
            if started.elapsed() >= self.pace.seen_within {
                self.tell(turn, |t| t.state = TitleState::Open);
                return;
            }
            std::thread::sleep(self.pace.look);
        }
    }

    /// Un jeu demandé : le voir ouvert, puis le voir se fermer. Un relevé des
    /// processus toutes les 3 s jusqu'à ce qu'il s'ouvre ; ensuite, un regard
    /// toutes les 20 s sur ce seul processus. `before` : ce qui tournait déjà
    /// sans fenêtre, un outil ou le jeu qui charge ; sa fenêtre dira lequel.
    fn follow(&self, turn: u64, dir: &Path, asked: Asked, before: &[u32]) {
        let started = Instant::now();
        let mut before = before.to_vec();
        let mut looks = 0u32;
        let mut pid = loop {
            if let Some(pid) = self.computer.runs_in(dir, &before) {
                break pid;
            }
            // Voir les fenêtres demande un agent : moins souvent.
            before.retain(|p| self.computer.still_in(*p, dir));
            looks += 1;
            if !before.is_empty()
                && looks % 4 == 1
                && let Some(pid) = self.computer.window(dir, false)
            {
                before.retain(|p| *p != pid);
                break pid;
            }
            // Une mise à jour peut durer : on ne dit pas « pas vu » pendant ce temps.
            let silent = asked != Asked::Updating && started.elapsed() >= self.pace.seen_within;
            let late = started.elapsed() >= self.pace.give_up;
            if !self.tell(turn, |t| if silent || late { t.state = TitleState::Silent }) || late {
                return;
            }
            std::thread::sleep(if silent { self.pace.look * 5 } else { self.pace.look });
        };
        let opened = self.tell(turn, |t| {
            if t.state != TitleState::Front {
                t.state = TitleState::Open;
            }
            t.open_since.get_or_insert_with(Instant::now);
        });
        if !opened {
            return;
        }
        loop {
            std::thread::sleep(self.pace.still);
            if !self.tell(turn, |_| {}) {
                return;
            }
            if self.computer.still_in(pid, dir) {
                continue;
            }
            // Un programme de démarrage a pu laisser la place au jeu.
            std::thread::sleep(self.pace.look);
            match self.computer.runs_in(dir, &before) {
                Some(next) => pid = next,
                None => break,
            }
        }
        let ended = self.state.lock().unwrap().title.as_mut().filter(|t| t.turn == turn).map(|t| {
            let was = t.clone();
            t.open_since = None;
            was
        });
        self.note_length(ended);
    }

    /// La partie est finie : sa durée, si on l'a vue ouverte.
    fn note_length(&self, ended: Option<Current>) {
        if let Some(t) = ended
            && let (Some(at), Some(since)) = (t.at, t.open_since)
        {
            self.book.lasted(&t.id, &t.who, at, since.elapsed().as_secs());
        }
    }

    /// Un appareil prend la main : si l'arrivant veut la même app que celui
    /// qui part, elle reste ouverte au lieu d'être fermée puis rouverte.
    pub fn expect_takeover(&self, next_name: &str, next: Option<&Launch>) {
        let mut s = self.state.lock().unwrap();
        s.keep = next.map(|l| (l.target.clone(), next_name.to_string(), Instant::now()));
    }

    /// La session passe à un autre appareil : ce qu'elle a ouvert reste ouvert,
    /// et se fermera à la fin de celle du nouveau.
    pub fn given(&self, from: &str, to: &str, to_name: &str) {
        let mut s = self.state.lock().unwrap();
        for r in s.running.iter_mut().filter(|r| r.device_id == from) {
            (r.device_id, r.device_name) = (to.to_string(), to_name.to_string());
        }
        if let Some(t) = s.title.as_mut().filter(|t| t.device_id == from) {
            t.device_id = to.to_string();
        }
    }

    /// Fin de la session d'un appareil : son app est fermée si elle le demande.
    pub fn session_ended(&self, device_id: &str) {
        let ended = self.state.lock().unwrap().title.take_if(|t| t.device_id == device_id);
        self.note_length(ended);
        let (kept, gone, next) = {
            let mut s = self.state.lock().unwrap();
            let keep = s.keep.as_ref().filter(|(_, _, since)| since.elapsed() < KEEP_WINDOW).map(|(target, next, _)| (target.clone(), next.clone()));
            let stays = |r: &Running| keep.as_ref().is_some_and(|(target, _)| *target == r.launch.target);
            let all = std::mem::take(&mut s.running);
            let (mine, mut others): (Vec<Running>, Vec<Running>) = all.into_iter().partition(|r| r.device_id == device_id);
            let (kept, gone): (Vec<Running>, Vec<Running>) = mine.into_iter().partition(stays);
            others.extend(kept.iter().cloned());
            s.running = others;
            (kept, gone, keep.map(|(_, next)| next).unwrap_or_default())
        };
        for r in kept {
            self.event("info", if r.title { Msg::new("events.titleKept") } else { Msg::new("events.launchKept").with("app", r.launch.name.as_str()) }.with("next", next.as_str()));
        }
        gone.iter().for_each(|r| self.close_blocking(r));
    }

    fn close_blocking(&self, running: &Running) {
        if !running.launch.close_at_end {
            return;
        }
        let app = running.launch.name.as_str();
        match self.computer.close(&running.launch, running.pid) {
            Ok(_) if running.title => self.event("info", Msg::new("events.titleClosed").with("name", running.device_name.as_str())),
            Err(_) if running.title => self.event("warn", Msg::new("events.titleCloseFailed").with("name", running.device_name.as_str())),
            Ok(_) => self.event("info", Msg::new("events.launchClosed").with("app", app).with("name", running.device_name.as_str())),
            Err(e) => self.event("warn", Msg::new("events.launchCloseFailed").with("app", app).with("error", format!("{e:#}"))),
        }
    }

    /// Un tour de veille : l'app encore ouverte pour un appareil qui n'est
    /// plus en session est fermée (fin sans prévenir, reprise de main sans
    /// la même app).
    fn tick(&self, activity: &Activity) {
        let owners = {
            let s = self.state.lock().unwrap();
            let mut owners: Vec<String> = s.running.iter().map(|r| r.device_id.clone()).chain(s.title.as_ref().map(|t| t.device_id.clone())).collect();
            owners.sort();
            owners.dedup();
            owners
        };
        let live = activity.live_device_id();
        for owner in owners.into_iter().filter(|o| live.as_ref() != Some(o)) {
            self.session_ended(&owner);
        }
    }

    pub fn supervise(self: Arc<Self>, activity: Arc<Activity>) {
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(TICK);
            loop {
                interval.tick().await;
                // Rien d'ouvert par Admin : pas de tour sur le fil bloquant.
                {
                    let s = self.state.lock().unwrap();
                    if s.running.is_empty() && s.title.is_none() {
                        continue;
                    }
                }
                let (me, a) = (self.clone(), activity.clone());
                let _ = tokio::task::spawn_blocking(move || me.tick(&a)).await;
            }
        });
    }

    /// Arrêt d'Admin : l'app ouverte est fermée si l'appareil le voulait.
    pub fn shutdown(&self) {
        let (running, title) = {
            let mut s = self.state.lock().unwrap();
            (std::mem::take(&mut s.running), s.title.take())
        };
        self.note_length(title);
        running.iter().for_each(|r| self.close_blocking(r));
    }
}

/// `<16 hex>.png`, rien d'autre : le nom vient de l'interface.
fn icon_name_ok(name: &str) -> bool {
    name.len() == 20 && name.ends_with(".png") && name[..16].bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// Nom d'icône d'une entrée (les 16 premiers caractères du SHA-256 de son identifiant).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn icon_name(id: &str) -> String {
    use sha2::{Digest, Sha256};
    let digest = hex::encode(Sha256::digest(id.as_bytes()));
    format!("{}.png", &digest[..16])
}

fn is_launchable(name: &str) -> bool {
    let lower = name.to_lowercase();
    // Station Linux : fichiers .desktop, AppImage et scripts de lancement.
    let linux = cfg!(target_os = "linux") && [".desktop", ".appimage", ".sh", ".x86_64"].iter().any(|x| lower.ends_with(x));
    lower.ends_with(".exe") || lower.ends_with(".lnk") || linux
}

fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.display().to_string().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    if cfg!(windows) { norm(a) == norm(b) } else { a == b }
}

/// Le chemin, s'il est dans un des dossiers autorisés (sans remonter avec `..`).
fn within_roots(path: &str, roots: &[Root]) -> Result<(PathBuf, Root)> {
    let path = path.trim();
    if path.is_empty() || path.contains('\0') {
        bail!("chemin vide");
    }
    let candidate = PathBuf::from(path);
    if candidate.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        bail!("chemin refusé : {path}");
    }
    let norm = |s: &str| {
        let s = if cfg!(windows) { s.replace('/', "\\") } else { s.to_string() };
        let s = s.trim_end_matches(['\\', '/']).to_string();
        if cfg!(windows) { s.to_lowercase() } else { s }
    };
    let wanted = norm(path);
    for root in roots {
        let r = norm(&root.path);
        if r.is_empty() {
            continue;
        }
        let sep = if cfg!(windows) { '\\' } else { '/' };
        if wanted == r || wanted.starts_with(&format!("{r}{sep}")) {
            return Ok((candidate, root.clone()));
        }
    }
    bail!("dossier hors des emplacements autorisés : {path}")
}

/// Encode une image RGBA (8 bits par voie, lignes de haut en bas) en PNG.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let stride = width as usize * 4;
    let mut raw = Vec::with_capacity((stride + 1) * height as usize);
    for row in rgba.chunks(stride).take(height as usize) {
        raw.push(0); // filtre « aucun »
        raw.extend_from_slice(row);
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    let _ = z.write_all(&raw);
    let idat = z.finish().unwrap_or_default();
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8 bits, RGBA, deflate, filtre, pas d'entrelacement
    png_chunk(&mut out, b"IHDR", &ihdr);
    png_chunk(&mut out, b"IDAT", &idat);
    png_chunk(&mut out, b"IEND", &[]);
    out
}

#[cfg_attr(not(windows), allow(dead_code))]
fn png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

#[cfg_attr(not(windows), allow(dead_code))]
fn crc32(bytes: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in bytes {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

// --- Ce que les agents font, dans la session de l'utilisateur ---------------

/// `display-agent apps --icons <dossier>` : le menu Démarrer, les suggestions
/// et les dossiers de l'explorateur, pour le compte qui lance l'agent.
pub fn agent_apps(icons: &Path) -> Result<Value> {
    let catalogue = platform::enumerate(icons)?;
    Ok(serde_json::to_value(catalogue)?)
}

/// `display-agent title --id …` : ouvre un jeu, relu dans sa bibliothèque.
pub fn agent_title(id: &str) -> Result<Value> {
    if !titles::is_id(id) {
        bail!("identifiant de titre refusé");
    }
    Ok(serde_json::to_value(platform::agent_title(id)?)?)
}

/// `display-agent window --dir …` : le programme de ce dossier qui a une
/// fenêtre, mise devant avec `--front`.
pub fn agent_window(dir: &Path, front: bool) -> Result<Value> {
    Ok(json!({ "pid": platform::agent_window(dir, front) }))
}

/// `display-agent launch …` : ouvre l'app (ou la ramène au premier plan).
/// Ouvre une app maintenant, dans la session de l'utilisateur (le lanceur du prêt).
pub fn launch_now(launch: &Launch) -> Result<Value> {
    platform::launch(launch)
}

pub fn agent_launch(kind: LaunchKind, target: &str, exe: Option<&str>) -> Result<Value> {
    platform::agent_launch(kind, target, exe)
}

/// `display-agent close …` : ferme l'app.
pub fn agent_close(uri: Option<&str>, pid: Option<u32>, exe: Option<&str>) -> Result<Value> {
    platform::agent_close(uri, pid, exe)
}


/// Le dossier de Steam du compte de l'agent.
#[cfg(windows)]
pub fn own_steam_dir() -> Option<PathBuf> {
    platform::own_steam_dir()
}

/// La session de l'utilisateur est-elle verrouillée ? (Prêt de l'ordinateur sur Mac.)
#[cfg_attr(any(not(target_os = "macos"), test), allow(dead_code))]
pub fn platform_session_locked() -> bool {
    platform::session_locked()
}

#[cfg(windows)]
mod platform {
    //! Windows : agents avec le compte de l'utilisateur, API du shell.

    use super::*;
    use crate::display::agent;

    /// Lit le catalogue par l'agent, dans la session de l'utilisateur.
    pub fn read_catalogue(_work: &Path, go: Go) -> Result<AgentCatalogue> {
        let icons = agent::user_local_app_data()?.join("KyberNow").join(DIR).join(ICONS_DIR);
        let args = vec!["apps".to_string(), "--icons".into(), icons.display().to_string()];
        let value = agent::run_as_user_while(&args, READ_TIMEOUT_MS, go)?;
        Ok(serde_json::from_value(value)?)
    }

    pub fn launch(launch: &Launch) -> Result<Value> {
        let kind = match launch.kind {
            LaunchKind::App => "app",
            LaunchKind::Uri => "uri",
            LaunchKind::Path => "path",
        };
        let mut args = vec!["launch".to_string(), "--kind".into(), kind.into(), "--target".into(), launch.target.clone()];
        if let Some(exe) = &launch.exe {
            args.push("--exe".into());
            args.push(exe.clone());
        }
        agent::run_as_user(&args, AGENT_TIMEOUT_MS)
    }

    /// Avec les droits de l'utilisateur de la session ; `None` : personne.
    pub fn as_user<T>(f: impl FnOnce() -> T) -> Option<T> {
        agent::ConsoleUser::open().ok()?.act(f).ok()
    }

    /// L'agent relit la bibliothèque avec le compte de l'utilisateur.
    pub fn open_title(id: &str) -> Result<Opened> {
        let args = ["title".to_string(), "--id".into(), id.into()];
        Ok(serde_json::from_value(agent::run_as_user(&args, AGENT_TIMEOUT_MS)?)?)
    }

    /// Les fenêtres sont dans la session de l'utilisateur : l'agent les voit.
    pub fn window(dir: &Path, front: bool) -> Result<Option<u32>> {
        let mut args = vec!["window".to_string(), "--dir".into(), dir.display().to_string()];
        args.extend(front.then(|| "--front".to_string()));
        Ok(agent::run_as_user(&args, AGENT_TIMEOUT_MS)?["pid"].as_u64().map(|p| p as u32))
    }

    pub fn agent_window(dir: &Path, front: bool) -> Option<u32> {
        titles::procs::running_in(dir).into_iter().find(|pid| if front { bring_to_front(*pid) } else { !top_windows(*pid).is_empty() })
    }

    pub fn close(launch: &Launch, pid: Option<u32>) -> Result<Value> {
        let mut args = vec!["close".to_string()];
        if let Some(uri) = &launch.close {
            args.push("--uri".into());
            args.push(uri.clone());
        }
        if let Some(pid) = pid {
            args.push("--pid".into());
            args.push(pid.to_string());
        }
        if let Some(exe) = &launch.exe {
            args.push("--exe".into());
            args.push(exe.clone());
        }
        agent::run_as_user(&args, AGENT_TIMEOUT_MS)
    }

    /// La session console de Windows est-elle verrouillée ? (Depuis le service.)
    pub fn session_locked() -> bool {
        use std::ffi::c_void;
        use windows_sys::Win32::System::RemoteDesktop::{
            WTS_CURRENT_SERVER_HANDLE, WTS_SESSIONSTATE_LOCK, WTSFreeMemory, WTSGetActiveConsoleSessionId, WTSINFOEXW,
            WTSQuerySessionInformationW, WTSSessionInfoEx,
        };
        unsafe {
            let session = WTSGetActiveConsoleSessionId();
            if session == 0xFFFF_FFFF {
                return false;
            }
            let mut buf: *mut u16 = std::ptr::null_mut();
            let mut len = 0u32;
            if WTSQuerySessionInformationW(WTS_CURRENT_SERVER_HANDLE, session, WTSSessionInfoEx, &mut buf, &mut len) == 0 || buf.is_null() {
                return false;
            }
            let info = &*(buf as *const WTSINFOEXW);
            let flags = if info.Level == 1 { info.Data.WTSInfoExLevel1.SessionFlags } else { -1 };
            WTSFreeMemory(buf as *mut c_void);
            flags == WTS_SESSIONSTATE_LOCK as i32
        }
    }

    // --- Côté agent (compte de l'utilisateur) ------------------------------

    use std::ffi::c_void;
    use std::ptr::null_mut;

    use windows::Win32::Foundation::{PROPERTYKEY, SIZE};
    use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_Link_TargetParsingPath};
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree};
    use windows::Win32::UI::Shell::{
        BHID_EnumItems, FOLDERID_AppsFolder, FOLDERID_Desktop, IEnumShellItems, IShellItem, IShellItem2, IShellItemImageFactory,
        KF_FLAG_DEFAULT, SHCreateItemFromParsingName, SHGetKnownFolderItem, SHGetKnownFolderPath, SIGDN_NORMALDISPLAY, SIIGBF,
        SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
    };
    use windows::core::{Interface, PCWSTR, PWSTR};
    use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDIBits, GetObjectW,
    };
    use windows_sys::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    use windows_sys::Win32::System::Threading::GetProcessId;
    use windows_sys::Win32::UI::Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GW_OWNER, GetWindow, GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW, SW_RESTORE, SW_SHOWNORMAL,
        SetForegroundWindow, ShowWindow, SwitchToThisWindow, WM_CLOSE,
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn take_pwstr(p: PWSTR) -> Option<String> {
        if p.is_null() {
            return None;
        }
        let s = unsafe { p.to_string() }.ok();
        unsafe { CoTaskMemFree(Some(p.0 as *const c_void)) };
        s
    }

    fn display_name(item: &IShellItem) -> Option<String> {
        take_pwstr(unsafe { item.GetDisplayName(SIGDN_NORMALDISPLAY) }.ok()?)
    }

    fn string_prop(item: &IShellItem2, key: &PROPERTYKEY) -> Option<String> {
        take_pwstr(unsafe { item.GetString(key) }.ok()?)
    }

    /// L'icône d'un élément du shell, en PNG de 64 pixels dans `icons`.
    fn save_icon(item: &IShellItem, icons: &Path, id: &str) -> Option<String> {
        let factory: IShellItemImageFactory = item.cast().ok()?;
        let bitmap = unsafe { factory.GetImage(SIZE { cx: 64, cy: 64 }, SIIGBF(SIIGBF_ICONONLY.0 | SIIGBF_BIGGERSIZEOK.0)) }.ok()?;
        let (w, h, rgba) = bitmap_rgba(bitmap.0)?;
        let name = icon_name(id);
        std::fs::write(icons.join(&name), encode_png(w, h, &rgba)).ok()?;
        Some(name)
    }

    /// Les pixels d'un HBITMAP 32 bits (BGRA prémultiplié) en RGBA ; libère le bitmap.
    fn bitmap_rgba(hbm: *mut c_void) -> Option<(u32, u32, Vec<u8>)> {
        unsafe {
            let mut bm: BITMAP = std::mem::zeroed();
            if GetObjectW(hbm, size_of::<BITMAP>() as i32, &mut bm as *mut _ as *mut c_void) == 0 || bm.bmWidth <= 0 || bm.bmHeight <= 0 {
                DeleteObject(hbm);
                return None;
            }
            let (w, h) = (bm.bmWidth as u32, bm.bmHeight as u32);
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32), // de haut en bas
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            let mut bgra = vec![0u8; (w * h * 4) as usize];
            let hdc = CreateCompatibleDC(null_mut());
            let lines = GetDIBits(hdc, hbm, 0, h, bgra.as_mut_ptr() as *mut c_void, &mut info, DIB_RGB_COLORS);
            DeleteDC(hdc);
            DeleteObject(hbm);
            if lines == 0 {
                return None;
            }
            let opaque = bgra.chunks(4).all(|p| p[3] == 0);
            let mut rgba = Vec::with_capacity(bgra.len());
            for p in bgra.chunks(4) {
                let a = if opaque { 255 } else { p[3] };
                let un = |c: u8| if opaque || a == 0 { c } else { ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8 };
                rgba.extend_from_slice(&[un(p[2]), un(p[1]), un(p[0]), a]);
            }
            Some((w, h, rgba))
        }
    }

    fn file_icon(icons: &Path, id: &str, path: &str) -> Option<String> {
        let item: IShellItem = unsafe { SHCreateItemFromParsingName(PCWSTR(wide(path).as_ptr()), None) }.ok()?;
        save_icon(&item, icons, id)
    }

    fn app_entry(item: &IShellItem, icons: &Path) -> Option<AppEntry> {
        let name = display_name(item)?;
        let item2: IShellItem2 = item.cast().ok()?;
        let id = string_prop(&item2, &PKEY_AppUserModel_ID)?;
        if id.trim().is_empty() || name.trim().is_empty() {
            return None;
        }
        let exe = string_prop(&item2, &PKEY_Link_TargetParsingPath).filter(|p| p.to_lowercase().ends_with(".exe"));
        let icon = save_icon(item, icons, &id);
        Some(AppEntry { id, name, icon, exe, ..Default::default() })
    }

    /// L'icône d'un programme, en PNG.
    fn program_icon(path: &Path) -> Option<Vec<u8>> {
        let item: IShellItem = unsafe { SHCreateItemFromParsingName(PCWSTR(wide(&path.display().to_string()).as_ptr()), None) }.ok()?;
        let factory: IShellItemImageFactory = item.cast().ok()?;
        let bitmap = unsafe { factory.GetImage(SIZE { cx: 256, cy: 256 }, SIIGBF(SIIGBF_ICONONLY.0 | SIIGBF_BIGGERSIZEOK.0)) }.ok()?;
        let (w, h, rgba) = bitmap_rgba(bitmap.0)?;
        Some(encode_png(w, h, &rgba))
    }

    /// Le dossier de Steam de ce compte.
    pub fn own_steam_dir() -> Option<PathBuf> {
        let dir = reg_string(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath")
            .or_else(|| reg_string(HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"))?;
        titles::files::local(&dir).filter(|d| d.join("steamapps").is_dir())
    }

    /// Lire passe après ce que fait la personne.
    fn step_back() {
        use windows_sys::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess, SetPriorityClass};
        unsafe { SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS) };
    }

    struct Desktop;

    impl titles::open::Shell for Desktop {
        fn running_in(&self, dir: &Path) -> Vec<u32> {
            titles::procs::running_in(dir)
        }

        fn front(&self, pids: &[u32], _dir: &Path) -> bool {
            pids.iter().any(|pid| bring_to_front(*pid))
        }

        fn any_named(&self, names: &[&str]) -> bool {
            titles::procs::any_named(names)
        }

        fn open(&self, _id: &str, open: &titles::Open) -> Result<()> {
            match open {
                titles::Open::Uri(uri) => shell_execute(uri, None, None),
                titles::Open::Program { path, args, dir } => {
                    shell_execute(&path.display().to_string(), args.as_deref(), dir.as_ref().map(|d| d.display().to_string()).as_deref())
                }
            }
            .map(|_| ())
        }
    }

    pub fn agent_title(id: &str) -> Result<Opened> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        titles::open::open(&titles::Places::here(), id, &Desktop)
    }

    /// Le menu Démarrer du compte qui lance l'agent (`shell:AppsFolder`).
    pub fn enumerate(icons: &Path) -> Result<AgentCatalogue> {
        std::fs::create_dir_all(icons).with_context(|| format!("création de {}", icons.display()))?;
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        step_back();
        let mut apps: Vec<AppEntry> = Vec::new();
        unsafe {
            let folder: IShellItem =
                SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None).context("dossier des applications de Windows")?;
            let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems).context("énumération des applications")?;
            loop {
                let mut slot: [Option<IShellItem>; 1] = [None];
                let mut fetched = 0u32;
                if items.Next(&mut slot, Some(&mut fetched)).is_err() || fetched == 0 {
                    break;
                }
                let Some(item) = slot[0].take() else { break };
                if let Some(entry) = app_entry(&item, icons) {
                    // Deux raccourcis pour la même app : le premier reste.
                    if !apps.iter().any(|a| a.id == entry.id) {
                        apps.push(entry);
                    }
                }
            }
        }
        apps.sort_by_key(|a| a.name.to_lowercase());
        let suggestions = suggestions(icons, &apps);
        Ok(AgentCatalogue {
            user: std::env::var("USERNAME").ok(),
            apps,
            suggestions,
            roots: roots(),
            icons_dir: icons.display().to_string(),
            // Admin arrête cet agent si une session commence.
            library: read_library(&titles::Places::here(), &icons.with_file_name("titles"), &program_icon, &|| true)?,
        })
    }

    fn reg_string(key: HKEY, sub: &str, value: &str) -> Option<String> {
        let (sub, value) = (wide(sub), wide(value));
        let mut buf = [0u16; 1024];
        let mut len = (buf.len() * 2) as u32;
        let ok = unsafe {
            RegGetValueW(key, sub.as_ptr(), value.as_ptr(), RRF_RT_REG_SZ, null_mut(), buf.as_mut_ptr() as *mut c_void, &mut len) == 0
        };
        if !ok {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let s = String::from_utf16_lossy(&buf[..end]);
        (!s.trim().is_empty()).then(|| s.trim().to_string())
    }

    fn existing(path: PathBuf) -> Option<String> {
        path.is_file().then(|| path.display().to_string())
    }

    fn env_dir(name: &str) -> Option<PathBuf> {
        std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_dir())
    }

    /// Un lanceur ouvert par son exécutable.
    fn path_suggestion(out: &mut Vec<Suggestion>, icons: &Path, id: &str, name: &str, exe: String) {
        out.push(Suggestion {
            id: id.into(),
            name: name.into(),
            kind: LaunchKind::Path,
            target: exe.clone(),
            close: None,
            exe: Some(exe.clone()),
            icon: file_icon(icons, id, &exe),
        });
    }

    /// Les lanceurs connus, s'ils sont installés.
    fn suggestions(icons: &Path, apps: &[AppEntry]) -> Vec<Suggestion> {
        let mut out = Vec::new();
        // Steam : Big Picture par son adresse, fermé par la sienne.
        if let Some(steam) = reg_string(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamExe")
            .map(PathBuf::from)
            .and_then(existing)
            .or_else(|| reg_string(HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath").and_then(|d| existing(PathBuf::from(d).join("steam.exe"))))
        {
            out.push(Suggestion {
                id: "steam-bigpicture".into(),
                name: "Steam Big Picture".into(),
                kind: LaunchKind::Uri,
                target: "steam://open/bigpicture".into(),
                close: Some("steam://close/bigpicture".into()),
                exe: Some(steam.clone()),
                icon: file_icon(icons, "steam-bigpicture", &steam),
            });
        }
        if let Some(p) = env_dir("LOCALAPPDATA").and_then(|d| existing(d.join("Playnite").join("Playnite.FullscreenApp.exe"))) {
            path_suggestion(&mut out, icons, "playnite", "Playnite Fullscreen", p);
        }
        if let Some(a) = apps.iter().find(|a| a.id.starts_with("Microsoft.GamingApp_")) {
            out.push(Suggestion {
                id: "xbox".into(),
                name: a.name.clone(),
                kind: LaunchKind::App,
                target: a.id.clone(),
                close: None,
                exe: None,
                icon: a.icon.clone(),
            });
        }
        if let Some(p) = reg_string(HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\GOG.com\GalaxyClient\paths", "client")
            .and_then(|d| existing(PathBuf::from(d).join("GalaxyClient.exe")))
        {
            path_suggestion(&mut out, icons, "gog", "GOG Galaxy", p);
        }
        if let Some(p) = env_dir("ProgramFiles(x86)").and_then(|d| {
            existing(d.join("Epic Games").join("Launcher").join("Portal").join("Binaries").join("Win64").join("EpicGamesLauncher.exe"))
        }) {
            path_suggestion(&mut out, icons, "epic", "Epic Games", p);
        }
        if let Some(p) = env_dir("ProgramFiles").and_then(|d| existing(d.join("Electronic Arts").join("EA Desktop").join("EA Desktop").join("EADesktop.exe"))) {
            path_suggestion(&mut out, icons, "ea", "EA app", p);
        }
        if let Some(p) = reg_string(HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Ubisoft\Launcher", "InstallDir")
            .and_then(|d| existing(PathBuf::from(&d).join("UbisoftConnect.exe")).or_else(|| existing(PathBuf::from(d).join("upc.exe"))))
        {
            path_suggestion(&mut out, icons, "ubisoft", "Ubisoft Connect", p);
        }
        if let Some(p) = env_dir("ProgramFiles(x86)").and_then(|d| existing(d.join("Battle.net").join("Battle.net Launcher.exe"))) {
            path_suggestion(&mut out, icons, "battlenet", "Battle.net", p);
        }
        out
    }

    /// Les dossiers de l'explorateur « Autre… ».
    fn roots() -> Vec<Root> {
        let mut out = Vec::new();
        if let Some(p) = env_dir("ProgramFiles") {
            out.push(Root { id: "programs".into(), path: p.display().to_string() });
        }
        if let Some(p) = env_dir("ProgramFiles(x86)") {
            out.push(Root { id: "programs86".into(), path: p.display().to_string() });
        }
        if let Some(desktop) = unsafe { SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None) }.ok().and_then(take_pwstr) {
            if Path::new(&desktop).is_dir() {
                out.push(Root { id: "desktop".into(), path: desktop });
            }
        }
        if let Some(p) = env_dir("LOCALAPPDATA").map(|d| d.join("Programs")).filter(|p| p.is_dir()) {
            out.push(Root { id: "userPrograms".into(), path: p.display().to_string() });
        }
        out
    }

    /// `ShellExecuteEx` d'un fichier, d'une adresse ou d'un `shell:AppsFolder\…`.
    fn shell_execute(file: &str, args: Option<&str>, directory: Option<&str>) -> Result<Option<u32>> {
        let (verb, file) = (wide("open"), wide(file));
        let args = args.map(wide);
        let dir = directory.map(wide);
        unsafe {
            let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
            info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
            info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
            info.lpVerb = verb.as_ptr();
            info.lpFile = file.as_ptr();
            info.lpParameters = args.as_ref().map_or(std::ptr::null(), |a| a.as_ptr());
            info.lpDirectory = dir.as_ref().map_or(std::ptr::null(), |d| d.as_ptr());
            info.nShow = SW_SHOWNORMAL;
            if ShellExecuteExW(&mut info) == 0 {
                bail!("lancement refusé : {}", std::io::Error::last_os_error());
            }
            let pid = if info.hProcess.is_null() {
                None
            } else {
                let pid = GetProcessId(info.hProcess);
                CloseHandle(info.hProcess);
                (pid != 0).then_some(pid)
            };
            Ok(pid)
        }
    }

    /// Les processus dont l'exécutable est `exe` (même chemin, sans la casse).
    fn processes_by_exe(exe: &str) -> Vec<u32> {
        let file = Path::new(exe).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
        crate::winproc::by_name(&file).into_iter().filter(|pid| crate::winproc::image_path(*pid).is_some_and(|p| p.eq_ignore_ascii_case(exe))).collect()
    }

    struct Windows {
        pid: u32,
        found: Vec<HWND>,
    }

    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> i32 {
        unsafe {
            let list = &mut *(lparam as *mut Windows);
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == list.pid && IsWindowVisible(hwnd) != 0 && GetWindow(hwnd, GW_OWNER).is_null() {
                list.found.push(hwnd);
            }
        }
        1
    }

    /// Les fenêtres principales (visibles, sans propriétaire) d'un processus.
    fn top_windows(pid: u32) -> Vec<HWND> {
        let mut list = Windows { pid, found: Vec::new() };
        unsafe { EnumWindows(Some(collect), &mut list as *mut Windows as LPARAM) };
        list.found
    }

    /// Ramène la première fenêtre de `pid` au premier plan. Faux sans fenêtre.
    fn bring_to_front(pid: u32) -> bool {
        let Some(&hwnd) = top_windows(pid).first() else { return false };
        unsafe {
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            }
            SwitchToThisWindow(hwnd, 1);
            SetForegroundWindow(hwnd);
        }
        true
    }

    pub fn agent_launch(kind: LaunchKind, target: &str, exe: Option<&str>) -> Result<Value> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        // Déjà ouverte : au premier plan (pas pour une adresse : Steam, lui,
        // doit passer en Big Picture, ce que l'adresse fait).
        if kind != LaunchKind::Uri {
            if let Some(pid) = exe.map(processes_by_exe).and_then(|p| p.into_iter().next()) {
                if bring_to_front(pid) {
                    return Ok(json!({ "front": true, "pid": pid }));
                }
            }
        }
        let (file, dir) = match kind {
            LaunchKind::App => (format!("shell:AppsFolder\\{target}"), None),
            LaunchKind::Uri => (target.to_string(), None),
            LaunchKind::Path => (target.to_string(), Path::new(target).parent().map(|p| p.display().to_string())),
        };
        let pid = shell_execute(&file, None, dir.as_deref())?;
        Ok(json!({ "front": false, "pid": pid }))
    }

    pub fn agent_close(uri: Option<&str>, pid: Option<u32>, exe: Option<&str>) -> Result<Value> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        if let Some(uri) = uri {
            shell_execute(uri, None, None)?;
            return Ok(json!({ "closed": "uri" }));
        }
        let mut pids: Vec<u32> = pid.into_iter().collect();
        if let Some(exe) = exe {
            for p in processes_by_exe(exe) {
                if !pids.contains(&p) {
                    pids.push(p);
                }
            }
        }
        let mut closed = 0;
        for pid in pids {
            for hwnd in top_windows(pid) {
                unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
                closed += 1;
            }
        }
        Ok(json!({ "closed": closed }))
    }
}

/// Station Mac : les apps du Mac, ouvertes et fermées par l'agent Swift
/// (`kybernow-display apps|launch|close|locked`, server/macos/display-agent).
/// `exe` d'une app : l'identifiant de son paquet (`com.valvesoftware.steam`).
#[cfg(target_os = "macos")]
mod mac {
    use std::process::Command;

    use super::*;

    pub fn agent() -> Option<PathBuf> {
        if crate::mac::is_station() { crate::display::mac_agent_path() } else { None }
    }

    fn run(agent: &Path, args: &[&str]) -> Result<Value> {
        let out = Command::new(agent).args(args).output()?;
        answer(&String::from_utf8_lossy(&out.stdout))
    }

    /// Le catalogue des apps, après tout le reste (`nice`) ; arrêté si `go` devient faux.
    fn read_apps(agent: &Path, icons: &Path, go: Go) -> Result<Value> {
        let mut cmd = Command::new("/usr/bin/nice");
        cmd.args(["-n", "10"]).arg(agent).args(["apps", "--icons"]).arg(icons);
        match crate::proc::run_while(cmd, READ_WITHIN, go) {
            Ok(out) => answer(&out.stdout),
            Err(_) if !go() => bail!(STOPPED),
            Err(e) => bail!("agent des apps : {e}"),
        }
    }

    fn answer(text: &str) -> Result<Value> {
        let mut v: Value = serde_json::from_str(text.lines().last().unwrap_or_default())
            .with_context(|| format!("réponse de l'agent illisible : {text}"))?;
        if v["ok"] != json!(true) {
            bail!("{}", v["error"].as_str().unwrap_or("agent en échec"));
        }
        v.as_object_mut().map(|o| o.remove("ok"));
        Ok(v)
    }

    /// `public.app-category.games`, `public.app-category.puzzle-games`…
    fn is_games(category: &str) -> bool {
        category.strip_prefix("public.app-category.").is_some_and(|c| c == "games" || c.ends_with("-games"))
    }

    /// L'icône d'un programme : celle de l'app qui le contient.
    fn program_icon(agent: &Path, program: &Path) -> Option<Vec<u8>> {
        let app = program.ancestors().find(|p| p.extension().is_some_and(|x| x == "app"))?;
        let out = std::env::temp_dir().join(format!("kybernow-icone-{}.png", hex::encode(rand::random::<[u8; 8]>())));
        let made = run(agent, &["icon", "--path", &app.display().to_string(), "--out", &out.display().to_string()]).is_ok();
        let bytes = made.then(|| titles::files::read(&out, MAX_ICON)).flatten();
        let _ = std::fs::remove_file(out);
        bytes
    }

    struct Desktop<'a>(&'a Path);

    impl titles::open::Shell for Desktop<'_> {
        fn running_in(&self, dir: &Path) -> Vec<u32> {
            titles::procs::running_in(dir)
        }
        fn front(&self, _pids: &[u32], dir: &Path) -> bool {
            run(self.0, &["front", "--dir", &dir.display().to_string()]).is_ok_and(|v| v["front"] == json!(true))
        }
        fn any_named(&self, names: &[&str]) -> bool {
            titles::procs::any_named(names)
        }
        fn open(&self, _id: &str, open: &titles::Open) -> Result<()> {
            match open {
                titles::Open::Uri(uri) => run(self.0, &["launch", "--kind", "uri", "--target", uri]).map(|_| ()),
                titles::Open::Program { .. } => bail!("pas sur Mac"),
            }
        }
    }

    pub fn window(agent: &Path, dir: &Path, front: bool) -> Result<Option<u32>> {
        let v = run(agent, &[if front { "front" } else { "window" }, "--dir", &dir.display().to_string()])?;
        Ok(v["pid"].as_u64().map(|p| p as u32))
    }

    pub fn open_title(agent: &Path, id: &str) -> Result<Opened> {
        titles::open::open(&titles::Places::here(), id, &Desktop(agent))
    }

    /// Les apps du Mac, leurs icônes renommées comme Admin les garde
    /// (`icon_name` de l'identifiant), Steam Big Picture si Steam est là.
    pub fn read_catalogue(agent: &Path, work: &Path, go: Go) -> Result<AgentCatalogue> {
        let dir = std::env::temp_dir().join("kybernow-apps-mac");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir)?;
        let v = read_apps(agent, &dir, go)?;
        let rename = |file: Option<&str>, id: &str| -> Option<String> {
            let name = icon_name(id);
            std::fs::copy(dir.join(file?), dir.join(&name)).ok()?;
            Some(name)
        };
        let mut apps = Vec::new();
        let mut steam_icon = None;
        for a in v["apps"].as_array().cloned().unwrap_or_default() {
            let (Some(id), Some(name)) = (a["id"].as_str(), a["name"].as_str()) else { continue };
            if !go() {
                bail!(STOPPED);
            }
            let icon = rename(a["icon"].as_str(), id);
            if id == "com.valvesoftware.steam" {
                steam_icon = rename(a["icon"].as_str(), "steam-bigpicture");
            }
            apps.push(AppEntry {
                id: id.into(),
                name: name.into(),
                icon,
                exe: Some(id.into()),
                gog: a["path"].as_str().and_then(|p| titles::gog_of_mac_app(Path::new(p))),
                game: a["category"].as_str().is_some_and(is_games),
            });
        }
        apps.sort_by_key(|a| a.name.to_lowercase());
        let mut suggestions = Vec::new();
        if v["steam"].is_string() {
            suggestions.push(Suggestion {
                id: "steam-bigpicture".into(),
                name: "Steam Big Picture".into(),
                kind: LaunchKind::Uri,
                target: "steam://open/bigpicture".into(),
                close: Some("steam://close/bigpicture".into()),
                exe: Some("com.valvesoftware.steam".into()),
                icon: steam_icon,
            });
        }
        let home = std::env::var("HOME").unwrap_or_default();
        let roots = vec![
            Root { id: "programs".into(), path: "/Applications".into() },
            Root { id: "userPrograms".into(), path: format!("{home}/Applications") },
            Root { id: "desktop".into(), path: format!("{home}/Desktop") },
        ];
        let library = read_library(&titles::Places::here(), &work.join("faites"), &|p| program_icon(agent, p), go)?;
        Ok(AgentCatalogue { user: v["user"].as_str().map(str::to_string), apps, suggestions, roots, icons_dir: dir.display().to_string(), library })
    }

    pub fn launch(agent: &Path, launch: &Launch) -> Result<Value> {
        let kind = match launch.kind {
            LaunchKind::App => "app",
            LaunchKind::Uri => "uri",
            LaunchKind::Path => "path",
        };
        run(agent, &["launch", "--kind", kind, "--target", &launch.target])
    }

    pub fn close(agent: &Path, launch: &Launch, pid: Option<u32>) -> Result<Value> {
        let pid = pid.map(|p| p.to_string());
        let mut args = vec!["close"];
        if let Some(uri) = &launch.close {
            args.extend(["--uri", uri.as_str()]);
        } else if let Some(pid) = &pid {
            args.extend(["--pid", pid.as_str()]);
        } else if let Some(exe) = &launch.exe {
            args.extend(["--exe", exe.as_str()]);
        }
        run(agent, &args)
    }

    pub fn session_locked(agent: &Path) -> bool {
        run(agent, &["locked"]).is_ok_and(|v| v["locked"] == json!(true))
    }
}

#[cfg(not(windows))]
mod platform {
    //! Hors Windows : sur une Station Mac, les apps du Mac (module `mac`) ;
    //! sur une Station Linux, celles de la session (`linux_apps.rs`) ; sinon (Mac de développement, tests) un catalogue simulé, et des
    //! lancements qui ne font que s'écrire au journal.

    use super::*;

    /// Une icône de démonstration : une tuile de couleur aux coins arrondis.
    fn sim_icon(dir: &Path, id: &str, [r, g, b]: [u8; 3]) -> Option<String> {
        let (w, h) = (64u32, 64u32);
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let (cx, cy) = (fx.clamp(12.0, 52.0), fy.clamp(12.0, 52.0));
                let outside = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt() > 12.0;
                let inner = (16..48).contains(&x) && (16..48).contains(&y);
                let lift = |c: u8| if inner { c.saturating_add(60) } else { c };
                rgba.extend_from_slice(&[lift(r), lift(g), lift(b), if outside { 0 } else { 255 }]);
            }
        }
        let name = icon_name(id);
        std::fs::write(dir.join(&name), encode_png(w, h, &rgba)).ok()?;
        Some(name)
    }

    /// Un faux arbre de programmes pour l'explorateur « Autre… ».
    fn sim_tree(dir: &Path) -> Vec<Root> {
        let programs = dir.join("Programmes");
        let desktop = dir.join("Bureau");
        for (folder, file) in [
            ("Steam", "steam.exe"),
            ("Playnite", "Playnite.FullscreenApp.exe"),
            ("Microsoft Office/root/Office16", "EXCEL.EXE"),
            ("GOG Galaxy", "GalaxyClient.exe"),
        ] {
            let d = programs.join(folder);
            let _ = std::fs::create_dir_all(&d);
            let _ = std::fs::write(d.join(file), b"");
        }
        let _ = std::fs::create_dir_all(&desktop);
        let _ = std::fs::write(desktop.join("Jeu du moment.lnk"), b"");
        vec![
            Root { id: "programs".into(), path: programs.display().to_string() },
            Root { id: "desktop".into(), path: desktop.display().to_string() },
        ]
    }

    pub fn read_catalogue(_work: &Path, _go: Go) -> Result<AgentCatalogue> {
        #[cfg(target_os = "macos")]
        if let Some(agent) = super::mac::agent() {
            return super::mac::read_catalogue(&agent, _work, _go);
        }
        #[cfg(target_os = "linux")]
        if crate::linux::is_station() {
            return crate::linux_apps::read_catalogue(_work, _go);
        }
        let dir = _work.join("simulation");
        let icons = dir.join("icons");
        let _ = std::fs::create_dir_all(&icons);
        let app = |id: &str, name: &str, exe: Option<&str>, rgb: [u8; 3]| AppEntry {
            id: id.into(),
            name: name.into(),
            icon: sim_icon(&icons, id, rgb),
            exe: exe.map(str::to_string),
            ..Default::default()
        };
        let xbox_id = "Microsoft.GamingApp_8wekyb3d8bbwe!Microsoft.Xbox.App";
        let apps = vec![
            app("Sim.Calculator", "Calculatrice", None, [70, 80, 95]),
            app("Sim.Edge", "Microsoft Edge", Some(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"), [0, 120, 180]),
            app("Sim.Excel", "Excel", Some(r"C:\Program Files\Microsoft Office\root\Office16\EXCEL.EXE"), [29, 111, 66]),
            app("Sim.Notepad", "Bloc-notes", Some(r"C:\Windows\System32\notepad.exe"), [120, 110, 70]),
            app("Sim.Playnite", "Playnite", Some(r"C:\Users\dev\AppData\Local\Playnite\Playnite.DesktopApp.exe"), [40, 60, 120]),
            app("Sim.Steam", "Steam", Some(r"C:\Program Files (x86)\Steam\steam.exe"), [27, 40, 56]),
            app("Sim.VLC", "VLC media player", Some(r"C:\Program Files\VideoLAN\VLC\vlc.exe"), [220, 120, 20]),
            app(xbox_id, "Xbox", None, [16, 124, 16]),
        ];
        let suggestions = vec![
            Suggestion {
                id: "steam-bigpicture".into(),
                name: "Steam Big Picture".into(),
                kind: LaunchKind::Uri,
                target: "steam://open/bigpicture".into(),
                close: Some("steam://close/bigpicture".into()),
                exe: Some(r"C:\Program Files (x86)\Steam\steam.exe".into()),
                icon: sim_icon(&icons, "steam-bigpicture", [27, 40, 56]),
            },
            Suggestion {
                id: "playnite".into(),
                name: "Playnite Fullscreen".into(),
                kind: LaunchKind::Path,
                target: r"C:\Users\dev\AppData\Local\Playnite\Playnite.FullscreenApp.exe".into(),
                close: None,
                exe: Some(r"C:\Users\dev\AppData\Local\Playnite\Playnite.FullscreenApp.exe".into()),
                icon: sim_icon(&icons, "playnite", [40, 60, 120]),
            },
            Suggestion {
                id: "xbox".into(),
                name: "Xbox".into(),
                kind: LaunchKind::App,
                target: xbox_id.into(),
                close: None,
                exe: None,
                icon: sim_icon(&icons, "xbox", [16, 124, 16]),
            },
        ];
        Ok(AgentCatalogue { user: Some("dev".into()), apps, suggestions, roots: sim_tree(&dir), icons_dir: icons.display().to_string(), library: sim_library(&dir) })
    }

    /// Admin tourne déjà avec le compte de l'utilisateur.
    pub fn as_user<T>(f: impl FnOnce() -> T) -> Option<T> {
        Some(f())
    }

    /// Une bibliothèque de démonstration, aux titres inventés.
    fn sim_library(dir: &Path) -> Library {
        use titles::Source::{Epic, Gog, Steam, Ubisoft};
        let pictures = dir.join("titles");
        let _ = std::fs::create_dir_all(&pictures);
        let game = |id: &str, source, name: &str, played, [r, g, b]: [u8; 3]| {
            let (w, h) = (200u32, 300u32);
            let rgba: Vec<u8> = (0..h).flat_map(|y| (0..w).flat_map(move |x| if x + y > 260 { [r, g, b, 255] } else { [r / 3, g / 3, b / 3, 255] })).collect();
            let image = pictures::cover(&encode_png(w, h, &rgba)).and_then(|jpeg| {
                let name = pictures::accept(&jpeg)?;
                std::fs::write(pictures.join(&name), jpeg).ok().map(|()| name)
            });
            titles::Game { id: id.into(), source, name: name.into(), image, played }
        };
        let mut games = vec![
            game("steam-101", Steam, "Valrouge", Some(1_766_800_000), [200, 60, 50]),
            game("steam-102", Steam, "Cap Mistral", Some(1_766_500_000), [40, 120, 200]),
            game("epic-ColMinuit", Epic, "Col de Minuit", None, [90, 70, 190]),
            game("gog-1207", Gog, "La Veilleuse", None, [220, 170, 70]),
            game("ubisoft-635", Ubisoft, "Rue Cobalt", None, [30, 90, 140]),
        ];
        // Une jaquette absente : l'app la dessine.
        games.push(titles::Game { id: "steam-103".into(), source: Steam, name: "Quinconce".into(), image: None, played: None });
        Library { games, pictures_dir: pictures.display().to_string(), ..Default::default() }
    }

    pub fn open_title(id: &str) -> Result<Opened> {
        #[cfg(target_os = "macos")]
        if let Some(agent) = super::mac::agent() {
            return super::mac::open_title(&agent, id);
        }
        #[cfg(target_os = "linux")]
        if crate::linux::is_station() {
            return crate::linux_apps::open_title(id);
        }
        tracing::info!("(simulé) un titre s'ouvre");
        let _ = id;
        Ok(Opened { asked: Asked::Launcher, dir: None, launcher: Some("Steam".into()), before: Vec::new() })
    }

    /// Sous Linux, un programme du jeu suffit : Wayland cache les fenêtres.
    pub fn window(dir: &Path, _front: bool) -> Result<Option<u32>> {
        #[cfg(target_os = "macos")]
        if let Some(agent) = super::mac::agent() {
            return super::mac::window(&agent, dir, _front);
        }
        Ok(titles::procs::running_in(dir).first().copied())
    }

    pub fn agent_window(_dir: &Path, _front: bool) -> Option<u32> {
        None
    }

    pub fn agent_title(_id: &str) -> Result<Opened> {
        bail!("réservé à Windows")
    }

    pub fn launch(launch: &Launch) -> Result<Value> {
        #[cfg(target_os = "macos")]
        if let Some(agent) = super::mac::agent() {
            return super::mac::launch(&agent, launch);
        }
        #[cfg(target_os = "linux")]
        if crate::linux::is_station() {
            return crate::linux_apps::launch(launch);
        }
        tracing::info!("(simulé) lancement de {} ({:?} {})", launch.name, launch.kind, launch.target);
        Ok(json!({ "front": false, "pid": null }))
    }

    pub fn close(launch: &Launch, _pid: Option<u32>) -> Result<Value> {
        #[cfg(target_os = "macos")]
        if let Some(agent) = super::mac::agent() {
            return super::mac::close(&agent, launch, _pid);
        }
        #[cfg(target_os = "linux")]
        if crate::linux::is_station() {
            return crate::linux_apps::close(launch, _pid);
        }
        tracing::info!("(simulé) fermeture de {}", launch.name);
        Ok(json!({ "closed": 0 }))
    }

    pub fn session_locked() -> bool {
        #[cfg(target_os = "macos")]
        if let Some(agent) = super::mac::agent() {
            return super::mac::session_locked(&agent);
        }
        #[cfg(target_os = "linux")]
        if crate::linux::is_station() {
            return crate::linux_apps::session_locked();
        }
        false
    }

    pub fn enumerate(_icons: &Path) -> Result<AgentCatalogue> {
        bail!("réservé à Windows")
    }

    pub fn agent_launch(_kind: LaunchKind, _target: &str, _exe: Option<&str>) -> Result<Value> {
        bail!("réservé à Windows")
    }

    pub fn agent_close(_uri: Option<&str>, _pid: Option<u32>, _exe: Option<&str>) -> Result<Value> {
        bail!("réservé à Windows")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_bien_forme() {
        let png = encode_png(2, 1, &[255, 0, 0, 255, 0, 0, 255, 128]);
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(&png[16..24], &[0, 0, 0, 2, 0, 0, 0, 1]);
        assert_eq!(&png[png.len() - 8..png.len() - 4], b"IEND");
        // CRC de IEND, connu.
        assert_eq!(&png[png.len() - 4..], &[0xAE, 0x42, 0x60, 0x82]);
    }

    #[test]
    fn noms_d_icones() {
        assert!(icon_name_ok(&icon_name("steam-bigpicture")));
        assert!(!icon_name_ok("../secret.png"));
        assert!(!icon_name_ok("ABCDEF0123456789.png"));
        assert_eq!(icon_name("a").len(), 20);
    }

    #[test]
    fn dossiers_autorises() {
        let roots = vec![Root { id: "programs".into(), path: "/Applications".into() }];
        assert!(within_roots("/Applications/Utilities", &roots).is_ok());
        assert!(within_roots("/Applications", &roots).is_ok());
        assert!(within_roots("/ApplicationsX", &roots).is_err());
        assert!(within_roots("/Applications/../etc", &roots).is_err());
        assert!(within_roots("/etc", &roots).is_err());
    }

    #[test]
    fn reglage_valide_et_complete() {
        let dir = std::env::temp_dir().join(format!("kn-launch-{}", rand::random::<u64>()));
        let l = Launcher::new(&dir);
        l.refresh();
        // Une adresse qui n'est pas une suggestion est refusée.
        let bad = Launch { kind: LaunchKind::Uri, target: "http://example.com".into(), name: "X".into(), icon: None, exe: None, close: None, close_at_end: true, skip_desktop: false };
        assert!(l.validate(bad).is_err());
        // Big Picture reçoit son adresse de fermeture.
        let bp = Launch { kind: LaunchKind::Uri, target: "steam://open/bigpicture".into(), name: "Steam Big Picture".into(), icon: Some("x".into()), exe: None, close: None, close_at_end: true, skip_desktop: true };
        let v = l.validate(bp).unwrap();
        assert_eq!(v.close.as_deref(), Some("steam://close/bigpicture"));
        // L'icône vient du catalogue, jamais du client.
        assert_eq!(v.icon, Some(icon_name("steam-bigpicture")));
        assert!(v.close_at_end && v.skip_desktop);
        // Une app du catalogue prend son exécutable.
        let app = Launch { kind: LaunchKind::App, target: "Sim.Excel".into(), name: "Excel".into(), icon: None, exe: None, close: None, close_at_end: false, skip_desktop: false };
        assert!(l.validate(app).unwrap().exe.is_some());
        // Un chemin hors des dossiers autorisés est refusé.
        let path = Launch { kind: LaunchKind::Path, target: "/etc/passwd".into(), name: "passwd".into(), icon: None, exe: None, close: None, close_at_end: false, skip_desktop: false };
        assert!(l.validate(path).is_err());
    }

    #[test]
    fn reprise_de_main_garde_la_meme_app() {
        let dir = std::env::temp_dir().join(format!("kn-launch-{}", rand::random::<u64>()));
        let l = Launcher::new(&dir);
        let bp = Launch { kind: LaunchKind::Uri, target: "steam://open/bigpicture".into(), name: "Steam Big Picture".into(), icon: None, exe: None, close: Some("steam://close/bigpicture".into()), close_at_end: true, skip_desktop: false };
        l.start_blocking("tv", "Apple TV", bp.clone());
        assert_eq!(l.state.lock().unwrap().running.first().map(|r| r.device_id.clone()).as_deref(), Some("tv"));
        // Un Mac prend la main avec la même app : elle reste.
        l.expect_takeover("Mac", Some(&bp));
        l.session_ended("tv");
        assert!(!l.state.lock().unwrap().running.is_empty());
        l.start_blocking("mac", "Mac", bp);
        assert_eq!(l.state.lock().unwrap().running.first().map(|r| r.device_id.clone()).as_deref(), Some("mac"));
        // Fin sans suite : fermée.
        l.session_ended("mac");
        assert!(l.state.lock().unwrap().running.is_empty());
    }

    // --- Titres -------------------------------------------------------------------

    use std::sync::atomic::{AtomicBool, Ordering};

    /// Un ordinateur simulé, que l'essai change en cours de route.
    #[derive(Default)]
    struct Fake {
        locked: AtomicBool,
        runs: AtomicBool,
        gone: AtomicBool,
        refuses: AtomicBool,
        updating: AtomicBool,
        /// Une lecture qui ne finit que si on l'arrête.
        slow: AtomicBool,
        /// Un programme du dossier tournait déjà (pid 3) ; il a maintenant une fenêtre.
        tool: AtomicBool,
        window: AtomicBool,
        /// Le lanceur ne dit pas où est le jeu.
        unknown: AtomicBool,
        done: Mutex<Vec<String>>,
    }

    struct FakeComputer(Arc<Fake>);

    impl Computer for FakeComputer {
        fn read(&self, _: &Path, go: Go) -> Result<AgentCatalogue> {
            self.0.done.lock().unwrap().push("lecture".into());
            if self.0.slow.load(Ordering::SeqCst) {
                while go() {
                    std::thread::sleep(Duration::from_millis(2));
                }
                self.0.done.lock().unwrap().push("arrêt".into());
                bail!(STOPPED);
            }
            Ok(AgentCatalogue { library: Library { signature: titles::signature(&[]), ..Default::default() }, ..Default::default() })
        }
        fn locked(&self) -> bool {
            self.0.locked.load(Ordering::SeqCst)
        }
        fn launch(&self, launch: &Launch) -> Result<Value> {
            self.0.done.lock().unwrap().push(format!("app {}", launch.target));
            Ok(json!({ "front": false, "pid": null }))
        }
        fn close(&self, launch: &Launch, _: Option<u32>) -> Result<Value> {
            self.0.done.lock().unwrap().push(format!("ferme {}", launch.target));
            Ok(json!({}))
        }
        fn open_title(&self, id: &str) -> Result<Opened> {
            if self.0.refuses.load(Ordering::SeqCst) {
                bail!("refusé");
            }
            self.0.done.lock().unwrap().push(format!("jeu {id}"));
            let asked = match () {
                _ if self.0.gone.load(Ordering::SeqCst) => Asked::Gone,
                _ if self.0.runs.load(Ordering::SeqCst) => Asked::Front,
                _ if self.0.updating.load(Ordering::SeqCst) => Asked::Updating,
                _ => Asked::Launcher,
            };
            let dir = (!self.0.unknown.load(Ordering::SeqCst)).then(|| "/jeux/x".to_string());
            Ok(Opened { asked, dir, launcher: Some("Steam".into()), before: vec![3] })
        }
        fn runs_in(&self, _: &Path, but: &[u32]) -> Option<u32> {
            assert!(but.is_empty() || but == [3]);
            self.0.runs.load(Ordering::SeqCst).then_some(7)
        }
        fn still_in(&self, pid: u32, dir: &Path) -> bool {
            self.runs_in(dir, &[]) == Some(pid) || (pid == 3 && self.0.tool.load(Ordering::SeqCst))
        }
        fn window(&self, _: &Path, front: bool) -> Option<u32> {
            self.0.done.lock().unwrap().push(if front { "devant".into() } else { "fenêtre ?".into() });
            self.0.window.load(Ordering::SeqCst).then_some(3)
        }
    }

    const FAST: Pace = Pace {
        unlock: Duration::from_millis(400),
        look: Duration::from_millis(10),
        seen_within: Duration::from_millis(150),
        give_up: Duration::from_secs(5),
        still: Duration::from_millis(20),
    };

    fn fake() -> (Arc<Launcher>, Arc<Fake>, PathBuf) {
        let dir = std::env::temp_dir().join(format!("kn-launch-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = Arc::new(Fake::default());
        (Launcher::on(&dir, Box::new(FakeComputer(f.clone())), FAST), f, dir)
    }

    fn game(id: &str) -> Wanted {
        let title = titles::Title { id: id.into(), name: "Valrouge".into(), kind: titles::Kind::Game, source: titles::Source::Steam, image: None, minor: false, played: None, launch: None, launcher: false, also: Vec::new() };
        Wanted::new(title, None, "mac".into())
    }

    fn state(l: &Launcher) -> String {
        l.title_for("mac").map(|t| t["state"].as_str().unwrap().to_string()).unwrap_or_default()
    }

    fn until(what: &str, ok: impl Fn() -> bool) {
        let at = Instant::now();
        while !ok() {
            assert!(at.elapsed() < Duration::from_secs(5), "jamais : {what}");
            std::thread::sleep(Duration::from_millis(3));
        }
    }

    fn start(l: &Arc<Launcher>, w: Wanted) {
        assert_eq!(l.title_started("mac".into(), "Mac".into(), w)["state"], "starting");
    }

    #[test]
    fn un_jeu_du_lanceur_ferme_jusqu_a_sa_fin() {
        let (l, f, dir) = fake();
        start(&l, game("steam-101"));
        until("lanceur", || state(&l) == "launcher");
        f.runs.store(true, Ordering::SeqCst);
        until("ouvert", || state(&l) == "open");
        std::thread::sleep(Duration::from_millis(1100));
        f.runs.store(false, Ordering::SeqCst);
        let seconds = || {
            let v: Value = serde_json::from_slice(&std::fs::read(dir.join("titles.json")).unwrap_or_default()).unwrap_or_default();
            v["plays"]["steam-101"][0]["seconds"].as_u64()
        };
        until("durée", || seconds().is_some());
        assert_eq!(seconds(), Some(1));
        // Rien n'est fermé à la fin de la session.
        l.session_ended("mac");
        assert_eq!((state(&l).as_str(), f.done.lock().unwrap().join(" | ").as_str()), ("", "jeu steam-101"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn verrouille_puis_ouvert_ou_abandonne() {
        let (l, f, _) = fake();
        f.locked.store(true, Ordering::SeqCst);
        start(&l, game("steam-101"));
        until("verrouillé", || state(&l) == "locked");
        f.locked.store(false, Ordering::SeqCst);
        until("lanceur", || state(&l) == "launcher");
        // Toujours verrouillé : on renonce, sans rien lancer.
        f.locked.store(true, Ordering::SeqCst);
        start(&l, game("steam-102"));
        until("trop tard", || state(&l) == "late");
        // Session finie pendant l'attente : rien ne s'ouvre au déverrouillage.
        start(&l, game("steam-103"));
        until("verrouillé", || state(&l) == "locked");
        l.session_ended("mac");
        f.locked.store(false, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(f.done.lock().unwrap().join(" | "), "jeu steam-101");
    }

    #[test]
    fn dire_ce_qui_ne_va_pas() {
        let (l, f, _) = fake();
        start(&l, game("steam-101"));
        until("pas vu", || state(&l) == "silent");
        // Il finit par s'ouvrir : on le dit aussi.
        f.runs.store(true, Ordering::SeqCst);
        until("ouvert", || state(&l) == "open");
        l.session_ended("mac");
        start(&l, game("steam-101"));
        until("devant", || state(&l) == "front");
        f.runs.store(false, Ordering::SeqCst);
        f.updating.store(true, Ordering::SeqCst);
        l.session_ended("mac");
        start(&l, game("steam-101"));
        until("mise à jour", || state(&l) == "updating");
        std::thread::sleep(FAST.seen_within * 2);
        assert_eq!(state(&l), "updating", "une mise à jour peut durer");
        f.refuses.store(true, Ordering::SeqCst);
        l.session_ended("mac");
        start(&l, game("steam-101"));
        until("refusé", || state(&l) == "failed");
        f.refuses.store(false, Ordering::SeqCst);
        f.gone.store(true, Ordering::SeqCst);
        l.session_ended("mac");
        start(&l, game("steam-101"));
        until("parti", || state(&l) == "gone");
        assert!(l.stale.load(Ordering::SeqCst), "la liste sera relue");
    }

    #[test]
    fn une_app_choisie_a_l_accueil() {
        let (l, f, _) = fake();
        let notes = Launch { kind: LaunchKind::App, target: "notes".into(), name: "Bloc-notes".into(), icon: None, exe: Some("notes".into()), close: None, close_at_end: false, skip_desktop: false };
        let title = titles::Title { id: "app-0123456789abcdef".into(), name: "Bloc-notes".into(), kind: titles::Kind::App, source: titles::Source::App, image: None, minor: false, played: None, launch: Some(notes.clone()), launcher: false, also: Vec::new() };
        start(&l, Wanted::new(title.clone(), None, "mac".into()));
        until("ouvert", || state(&l) == "open");
        l.session_ended("mac");
        // La même que l'app du début, qui se ferme à la fin : elle se ferme.
        start(&l, Wanted::new(title, Some(&Launch { close_at_end: true, ..notes }), "mac".into()));
        until("ouvert", || state(&l) == "open");
        l.session_ended("mac");
        assert_eq!(f.done.lock().unwrap().join(" | "), "app notes | app notes | ferme notes");
    }

    /// Un jeu installé fait relire ; jamais pendant une session.
    #[tokio::test]
    async fn la_liste_est_relue_quand_il_le_faut() {
        let (l, f, dir) = fake();
        let reads = || f.done.lock().unwrap().len();
        l.look(Arc::new(|| true));
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(reads(), 0);
        l.look(Arc::new(|| false));
        for _ in 0..100 {
            if l.titles().is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!((reads(), l.titles()), (1, Some(vec![])));
        // Rien n'a changé, ou trop tôt : rien n'est relu.
        *l.looked.lock().unwrap() = (None, None);
        l.look(Arc::new(|| false));
        l.look(Arc::new(|| false));
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(reads(), 1);
        *l.looked.lock().unwrap() = (None, None);
        l.stale.store(true, Ordering::SeqCst);
        l.look(Arc::new(|| false));
        tokio::time::sleep(Duration::from_millis(80)).await;
        assert_eq!(reads(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }
    /// Une lecture commencée s'arrête à la session, ne garde rien, et reprend après.
    #[tokio::test]
    async fn une_session_arrete_la_lecture() {
        let (l, f, dir) = fake();
        let served = Arc::new(AtomicBool::new(false));
        let busy: Busy = {
            let s = served.clone();
            Arc::new(move || s.load(Ordering::SeqCst))
        };
        let done = || f.done.lock().unwrap().clone();
        let wait = |what: &'static str, ok: Box<dyn Fn() -> bool>| async move {
            for _ in 0..300 {
                if ok() {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            panic!("jamais : {what}");
        };
        f.slow.store(true, Ordering::SeqCst);
        l.look(busy.clone());
        let seen = f.clone();
        wait("lecture", Box::new(move || !seen.done.lock().unwrap().is_empty())).await;
        served.store(true, Ordering::SeqCst);
        let seen = f.clone();
        wait("arrêt", Box::new(move || seen.done.lock().unwrap().contains(&"arrêt".to_string()))).await;
        tokio::time::sleep(Duration::from_millis(20)).await;
        l.look(busy.clone());
        assert_eq!((done(), l.titles(), l.catalogue().error), (vec!["lecture".to_string(), "arrêt".into()], None, None));
        // La session finie : relue tout de suite.
        f.slow.store(false, Ordering::SeqCst);
        served.store(false, Ordering::SeqCst);
        l.look(busy.clone());
        let me = l.clone();
        wait("relecture", Box::new(move || me.titles().is_some())).await;
        // « Relire » pendant une session : quelqu'un l'a demandé.
        served.store(true, Ordering::SeqCst);
        l.refresh();
        assert_eq!(done().iter().filter(|d| *d == "lecture").count(), 3);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Un disque muet ne retient que la lecture.
    #[test]
    fn une_lecture_trop_longue_est_abandonnee() {
        let reading = Arc::default();
        let at = Instant::now();
        let r = apart(&reading, Duration::from_millis(150), &|| true, |_| {
            std::thread::sleep(Duration::from_millis(900));
            Ok(())
        });
        assert!(r.is_err() && at.elapsed() < Duration::from_millis(800), "{:?}", at.elapsed());
        // La suivante attend qu'elle ait fini.
        assert!(apart(&reading, Duration::from_millis(50), &|| true, |_| Ok(())).is_err());
        assert_eq!(apart(&reading, Duration::from_secs(5), &|| true, |_| Ok(4)).unwrap(), 4);
        assert!(apart(&reading, Duration::from_secs(5), &|| false, |go| { while go() { std::thread::sleep(Duration::from_millis(5)); } Ok(()) }).unwrap_err().to_string().contains(STOPPED));
    }

    /// Le fil d'Admin ne nomme jamais un titre choisi à l'accueil.
    #[test]
    fn le_fil_ne_nomme_pas_le_titre() {
        let (l, f, dir) = fake();
        let feed = Arc::new(Mutex::new(Vec::new()));
        let sink = feed.clone();
        l.on_event(Arc::new(move |_: &str, m: Msg| sink.lock().unwrap().push(format!("{m}"))));
        let mut wanted = game("steam-101");
        wanted.launch.close_at_end = true;
        for keep in [true, false] {
            start(&l, wanted.clone());
            until("lanceur", || state(&l) == "launcher");
            until("ouvert", || feed.lock().unwrap().last().is_some_and(|m| m.contains("s'ouvre")));
            l.expect_takeover("Tablette", keep.then_some(&wanted.launch));
            l.session_ended("mac");
        }
        let feed = feed.lock().unwrap();
        assert_eq!(feed.len(), 4, "{feed:?}");
        assert!(feed.iter().all(|m| !m.contains("Valrouge") && !m.contains("steam-")), "{feed:?}");
        assert!(feed[1].contains("reste ouvert") && feed[3].contains("fermé"), "{feed:?}");
        assert!(f.done.lock().unwrap().iter().any(|d| d.starts_with("ferme")));
        let _ = std::fs::remove_dir_all(dir);
    }
    fn titles_asked(f: &Fake) -> usize {
        f.done.lock().unwrap().iter().filter(|d| d.starts_with("jeu ")).count()
    }

    /// Un titre choisi pendant la session n'emporte pas l'app du début, même
    /// s'il n'existe plus ; elle se ferme à la fin, une fois.
    #[test]
    fn l_app_du_debut_reste_pendant_la_session() {
        for gone in [true, false] {
            let (l, f, dir) = fake();
            f.gone.store(gone, Ordering::SeqCst);
            let notes = Launch { kind: LaunchKind::App, target: "notes".into(), name: "Bloc-notes".into(), icon: None, exe: Some("notes".into()), close: None, close_at_end: true, skip_desktop: false };
            l.start_blocking("mac", "Mac", notes.clone());
            start(&l, game("steam-101"));
            until("demandé", || state(&l) == if gone { "gone" } else { "launcher" });
            let closed = |f: &Fake| f.done.lock().unwrap().iter().filter(|d| *d == "ferme notes").count();
            assert_eq!(closed(&f), 0, "{gone}");
            l.session_ended("mac");
            assert_eq!(closed(&f), 1, "{gone}");
            l.session_ended("mac");
            assert_eq!(closed(&f), 1);
            // Celle d'un autre appareil, elle, laisse la place.
            f.gone.store(false, Ordering::SeqCst);
            l.start_blocking("tv", "Télé", notes);
            start(&l, game("steam-101"));
            until("lanceur", || state(&l) == "launcher");
            assert_eq!(closed(&f), 2);
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// Le même titre choisi deux fois ne se lance qu'une.
    #[test]
    fn deux_choix_du_meme_titre() {
        let (l, f, dir) = fake();
        start(&l, game("steam-101"));
        until("lanceur", || state(&l) == "launcher");
        let again = l.title_started("mac".into(), "Mac".into(), game("steam-101"));
        assert_eq!((&again["state"], titles_asked(&f)), (&json!("launcher"), 1));
        // Ouvert : ramené devant.
        f.runs.store(true, Ordering::SeqCst);
        until("ouvert", || state(&l) == "open");
        assert_eq!(l.title_started("mac".into(), "Mac".into(), game("steam-101"))["state"], "front");
        until("devant", || f.done.lock().unwrap().iter().any(|d| d == "devant"));
        std::thread::sleep(Duration::from_millis(40));
        assert_eq!((state(&l).as_str(), titles_asked(&f)), ("front", 1));
        // Fermé entre-temps : il se rouvre. Un autre titre, lui, est demandé tout de suite.
        f.runs.store(false, Ordering::SeqCst);
        l.title_started("mac".into(), "Mac".into(), game("steam-101"));
        until("rouvert", || titles_asked(&f) == 2);
        until("lanceur", || state(&l) == "launcher");
        start(&l, game("steam-102"));
        until("un autre", || titles_asked(&f) == 3);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Un programme déjà là sans fenêtre : le jeu qui charge, dès qu'il en a une.
    #[test]
    fn un_jeu_deja_la_qui_n_avait_pas_de_fenetre() {
        let (l, f, dir) = fake();
        f.tool.store(true, Ordering::SeqCst);
        start(&l, game("steam-101"));
        // Un outil de plantage n'en a jamais : le jeu n'est pas dit ouvert.
        until("pas vu", || state(&l) == "silent");
        f.window.store(true, Ordering::SeqCst);
        until("ouvert", || state(&l) == "open");
        assert_eq!(titles_asked(&f), 1);
        let _ = std::fs::remove_dir_all(dir);
    }
    /// Sans son dossier, on ne le voit pas s'ouvrir : il se redemande au bout
    /// du délai, pas avant.
    #[test]
    fn un_jeu_sans_dossier_ne_reste_pas_en_route() {
        let (l, f, dir) = fake();
        f.unknown.store(true, Ordering::SeqCst);
        start(&l, game("steam-101"));
        until("lanceur", || state(&l) == "launcher");
        l.title_started("mac".into(), "Mac".into(), game("steam-101"));
        assert_eq!(titles_asked(&f), 1);
        until("oublié", || state(&l) == "open");
        start(&l, game("steam-101"));
        until("redemandé", || titles_asked(&f) == 2);
        // La session finie, plus rien ne l'attend.
        l.session_ended("mac");
        assert_eq!(state(&l), "");
        let _ = std::fs::remove_dir_all(dir);
    }
}
