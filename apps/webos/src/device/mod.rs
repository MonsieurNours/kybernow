//! L'app sur le téléviseur : la fenêtre SDL (plan graphique), la boucle des
//! événements (Magic Remote, clavier, souris, manettes), l'interface, les
//! tâches de fond et la session.
//!
//! Pendant la session, l'image de l'ordinateur est sur le plan vidéo (NDL) ;
//! la fenêtre est effacée en transparent et ne montre que le menu, les
//! capsules et le pointeur de l'ordinateur.

mod accounts;
mod autotest;
mod computer;
mod crystal;
mod dl;
mod jobs;
mod near;
mod log_send;
mod link;
mod log_file;
mod luna;
mod eac3;
mod esplayer;
mod media;
mod mires;
mod offer;
#[cfg(not(feature = "store"))]
mod starfish;
mod ndl;
mod pads;
mod playstation;
pub mod sdl;
mod sounds;
mod session;
mod system;
mod titles;

use kybernow_ui::sons::Around;
use std::ffi::CString;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use kybernow_core::console::{DeviceInfo, Mode};
use kybernow_rules::limits::Device;
use kybernow_core::gamepads;
use kybernow_core::input::pad_extras::EFFECT_SIZE;
use kybernow_core::input::{GamepadRumble, InputPipeline, PadId};
use kybernow_core::kynput_rs::MouseButtonType;
use kybernow_core::lend;
use kybernow_core::session::Status;
use kybernow_core::share::{self, JoinRequest, JoinTarget, ShareTarget};

use crate::app::{Action, AddStep, App, Found, Nav, Online, Phase, Polled, Screen, SessionUi, ShareRole, StationOp, StationRefusal, Stats};
use crate::i18n::{self, tr};
use crate::model::{now_secs, LastSession, Store};
use crate::ui::{self, canvas::Canvas, Assets};

/// Ce qui revient à la boucle principale (fils de fond, rappels du cœur).
pub enum Event {
    /// Un appareil proche, ou la réponse à un appel.
    Near(kybernow_ui::near_core::Heard),
    Polled { id: String, polled: Polled },
    /// Les titres d'un ordinateur ont changé (docs/titres.md).
    Titles { id: String },
    /// Le prêt d'un ordinateur réveillé, relu (`Err` : il ne répond pas).
    Reread { id: String, lent: Result<Option<crate::app::LendHostView>, ()> },
    /// Où en est l'ouverture du titre choisi, dans une phrase.
    Title(String),
    /// « Réveiller l'ordinateur » : les textes de l'attente et de l'ordinateur qui ne revient pas, ou pourquoi rien
    /// n'est parti.
    Woken { id: String, result: Result<(String, String), String> },
    /// Réponse d'Admin à un redémarrage ou une mise à jour de la Station
    /// (la version visée pour une mise à jour).
    Station { id: String, op: StationOp, result: Result<Option<String>, StationRefusal> },
    /// Mise à jour des Stations : la vérification demandée à la Station est faite (`Console::station_check`) ; ce
    /// qu'elle annonce (`None` : Station d'avant la 0.11.3, ou pas de réponse).
    StationChecked { id: String, station: Option<crate::app::StationLive> },
    StationAway { id: String, found: kybernow_core::station_offer::Away },
    Preview { id: String, jpeg: Vec<u8>, image: tiny_skia::Pixmap },
    Found(Vec<Found>),
    /// Comptes KyberNow : un code, une connexion, les ordinateurs d'un compte (`accounts.rs`).
    Account(accounts::AccountEvent),
    /// « Envoyer le journal » (`log_send.rs`) : il part au relais ; déposé ou refusé ; l'état du dépôt.
    LogUploading { attempt: u32 },
    LogSent { attempt: u32, result: Result<crate::log_send::LogDeposit, crate::log_send::LogFail> },
    LogState { attempt: u32, remote: crate::log_send::LogRemote },
    Probed { address: String, port: u16, fingerprint: Result<String, String> },
    /// La demande est faite : le code à montrer. `cancel` : elle peut avoir été abandonnée entre-temps.
    PairAsked { address: String, code: String, cancel: Arc<AtomicBool> },
    /// Une Station d'avant la 0.90 : son empreinte se compare d'abord.
    PairCompare { address: String, port: u16, fingerprint: String, cancel: Arc<AtomicBool> },
    PairAccepted(crate::model::Host),
    /// Invitations : la réponse au mot de passe (numéro de l'essai) : l'ordinateur à garder, ou le texte du refus
    /// (`InviteError::text`).
    Invited { attempt: u32, result: Result<crate::model::Host, String> },
    /// Invitations : l'empreinte d'Admin, avant le mot de passe.
    InviteLooked { attempt: u32, seen: crate::app::InviteSeen },
    PairFailed(crate::app::PairEnd),
    Status(Status),
    /// Mode de l'écran de la session (pour la dernière session).
    Mode(Mode),
    /// `hdr` : le décodeur a mis la dalle en HDR pour cette image.
    /// `counts` : images perdues, paquets perdus, images clés demandées ; `aim` : le débit demandé, celui du profil, et s'il a baissé.
    Second { latency_ms: Option<f64>, fps: f64, mbps: f64, lost: u32, codec: String, hdr: bool, path: [Option<f64>; 6], counts: (u32, u32, u32), aim: Option<(u32, u32, bool)>, rtt_ms: Option<f64>, measured: Option<f64> },
    /// Les réglages d'un ordinateur : une réponse de sa Station.
    Computer { host: String, reply: crate::computer::Reply },
    /// Une session que personne n'utilise : l'avis (`None` : il n'a plus lieu d'être), puis la fin.
    Idle(Option<crate::app::IdleUi>),
    IdleEnd(crate::app::IdleEndUi),
    Notice(String),
    /// La session a trouvé le plafond de l'encodeur de son ordinateur (Mbit/s par écran) : à garder.
    EncoderCeiling(u32),
    Pointer { position: Option<(f64, f64)>, hidden: bool, shape: Option<(u32, u32, u32, u32, Vec<u32>)> },
    Rumble(GamepadRumble),
    /// Gâchettes, lumière et voyants d'une manette (`InputPlatform::pad_effect`).
    PadEffect(PadId, [u8; EFFECT_SIZE]),
    Combo,
    InputReady,
    GameFullscreen(bool),
    DecoderFailed(String),
    Update(Result<Option<kybernow_core::update::Available>, String>),
    /// KyberNow Share, invité : la réponse de « Rejoindre » (numéro de la recherche), ou son refus.
    ShareJoined { attempt: u32, result: Result<share::Found, share::ShareError> },
    /// Regarder (droit « Regarder » d'un compte) : la réponse de `share::watch_account` pour cet ordinateur de
    /// l'accueil, ou son refus.
    ShareWatched { host: String, result: Result<share::Found, share::ShareError> },
    /// KyberNow Share, invité : la demande est partie par le relais, l'hôte ne l'a pas encore acceptée
    /// (« En attente de l'accord de l'hôte… »).
    SharePending { attempt: u32 },
    /// KyberNow Share, hôte : le partage de la session après une demande à Admin (`None` : fermé), ou ce
    /// qu'Admin a refusé.
    ShareHost(Result<Option<crate::app::ShareView>, String>),
    /// KyberNow Share, hôte : le partage et ses invités, au signe de vie (`None` : pas de partage).
    Guests(Option<crate::app::ShareView>),
    /// KyberNow Share, invité : son rôle (`previous` nul au départ), puis chaque changement de l'hôte.
    ShareRole { role: ShareRole, previous: Option<ShareRole> },
    /// KyberNow Share, invité : l'image qu'il reçoit (`label` : sa qualité, nulle tant que Kyber n'en sait pas la taille)
    /// et l'avis bref de la Station, s'il y en a un.
    ShareImage { label: Option<String>, notice: Option<String> },
    /// KyberNow Share, invité : le partage a fini la session (`kind` : stopped, removed, unreadable) avec ce texte.
    ShareEnd(String, String),
    /// Par où passe la session : au départ, puis quand le chemin change (tuile « Par le relais », ligne « Chemin »).
    Route(crate::app::RouteUi),
    /// Où en est la connexion directe hors de chez soi.
    Direct(kybernow_core::direct::DirectState),
    /// Par le relais : la session finit parce que l'ordinateur n'est pas joignable hors de chez soi (accès coupé dans
    /// Admin, éteint ou en veille, relais muet), juste avant `Status::Ended`. Le texte se choisit par cette erreur.
    RelayError(kybernow_core::relay::RelayError),
    /// La session continue sur cet appareil.
    Moved(String),
    /// Celle d'un autre appareil est à celui-ci, ou n'est pas venue.
    Passage { failed: bool },
    /// Prêt de l'ordinateur, ami : l'emprunt attend l'accord de l'hôte (son prénom).
    BorrowPending { source: crate::app::BorrowSource, host: String },
    /// Prêt de l'ordinateur, ami : le prêt accordé, ou le texte du refus.
    Borrowed { source: crate::app::BorrowSource, result: Result<Box<lend::Loan>, String> },
    /// Prêt de l'ordinateur, ami : l'état de l'ordinateur emprunté `id`.
    /// `refused` : le mot de passe que la Station refuse.
    LendStatus { id: String, live: crate::app::LendLive, refused: Option<String> },
    /// L'emprunt coupé de cet ordinateur : le prêt a fini.
    LoanOver(String),
    /// « Avec un compte d'ami » : l'empreinte que présente la Station (`None` : pas de réponse).
    FriendProbed { address: String, port: u16, fingerprint: Option<String> },
    AwayProbed { address: String, port: u16, fingerprint: Option<String> },
    SignedIn { attempt: u32, answer: crate::away::SignedIn },
    /// La vue du prêt, relue hors session.
    LendSeen { host: String, asked: u32, view: crate::app::LendHostView },
    /// « Avec un compte d'ami » : l'ordinateur vérifié (à garder, son état, le mot de passe donné), ou le refus.
    FriendAdded(Result<Box<(crate::model::Borrowed, crate::app::LendLive, String)>, String>),
    /// Prêt de l'ordinateur, hôte : la vue du prêt après une demande à Admin (en session, sur l'accueil), ou le refus.
    LendHost(Result<crate::app::LendHostView, String>),
    LendHome { host: String, result: Result<crate::app::LendHostView, String> },
    /// Prêt de l'ordinateur, hôte : la vue du prêt du signe de vie, quand elle change.
    Lend(Option<crate::app::LendHostView>),
    /// Enregistrement de la session : l'état quand il change, et l'avis bref à montrer.
    Recording { state: crate::app::RecordingUi, notice: Option<String> },
    /// Enregistrement de la session, hôte : la réponse d'Admin (l'état, ou le texte du refus).
    RecordingReply(Result<Option<crate::app::RecordingUi>, String>),
    /// Prêt de l'ordinateur, emprunt : le préavis de 2 minutes (son texte, l'heure de la fin).
    LendNotice { text: String, at: u64 },
    /// Prêt de l'ordinateur, emprunt : le prêt finit la session (son texte).
    LendEnd(String),
    /// Consoles PlayStation (`playstation.rs`).
    Ps(playstation::PsEvent),
    /// Profil Auto : l'avancement et la fin du test (`autotest.rs`).
    Auto(autotest::AutoEvent),
    /// Le nom du réseau du moment (« Ethernet », le nom du Wi-Fi), lu sur un fil à part.
    NetName(Option<String>),
}

/// Le nom du réseau du moment, lu sur un fil à part (le Wi-Fi le demande à webOS) ; revient en `Event::NetName`.
fn net_name(kind: crate::app::NetKind, tx: Sender<Event>) {
    std::thread::Builder::new()
        .name("kybernow-reseau".into())
        .spawn(move || {
            let _ = tx.send(Event::NetName(system::network_name(kind)));
        })
        .ok();
}

struct Video {
    renderer: *mut sdl::SDL_Renderer,
    ui: *mut sdl::SDL_Texture,
    cursor: *mut sdl::SDL_Texture,
    cursor_size: (u32, u32, u32, u32),
}

/// État de la session en cours (le cœur, le pointeur de l'ordinateur).
struct Live {
    handle: session::Handle,
    /// Une session d'invité (KyberNow Share) : rien n'en est gardé (ni dernière session, ni aperçu), l'invité
    /// n'est jamais dans la liste des ordinateurs.
    guest: bool,
    pointer: Option<(f64, f64)>,
    pointer_hidden: bool,
    started: Instant,
    latencies: Vec<f64>,
    mbps: Vec<f64>,
    /// Mode de l'écran de la session : définition et fréquence.
    mode: (u32, u32, u32),
    /// Dernière position du pointeur de la Magic Remote (souris).
    remote: Option<(f32, f32)>,
    game_fullscreen: bool,
    /// Par où passe la session (`Platform::on_route`) : gardé pour la dernière session.
    path: crate::app::PathKind,
    /// Par le relais : pourquoi la session a fini quand l'ordinateur n'est pas joignable hors de chez soi
    /// (`Platform::on_relay_error`, juste avant la fin) ; le texte de la fin s'en tire.
    relay_error: Option<kybernow_core::relay::RelayError>,
    /// L'image a été en HDR (pour la dernière session).
    hdr: bool,
}

pub const UI_W: i32 = 1920;
pub const UI_H: i32 = 1080;

fn device_info(store: &Store, tv: &crate::app::TvInfo) -> DeviceInfo {
    DeviceInfo {
        id: store.device_id.clone(),
        name: format!("LG {}", tv.model),
        kind: "tv".into(),
        os: if tv.webos.is_empty() { "webOS".into() } else { format!("webOS {}", tv.webos) },
        app: format!("KyberNow Link {} (webOS)", env!("CARGO_PKG_VERSION")),
    }
}

pub fn run(args: &[String]) {
    log_file::init();
    log::info!("KyberNow Link {} (webOS) démarre", env!("CARGO_PKG_VERSION"));

    // Réglages de SDL-webOS : la touche Retour et l'appui long (Quitter) vont
    // à l'app ; les manettes restent des manettes (pas des flèches).
    sdl::hint("SDL_WEBOS_ACCESS_POLICY_KEYS_BACK", "true");
    sdl::hint("SDL_WEBOS_ACCESS_POLICY_KEYS_EXIT", "true");
    sdl::hint("SDL_WEBOS_CLOUDGAME_ACTIVE", "true");
    sdl::hint("SDL_WEBOS_CURSOR_SLEEP_TIME", "5000");
    sdl::hint("SDL_RENDER_SCALE_QUALITY", "1");
    unsafe {
        if sdl::SDL_Init(sdl::SDL_INIT_VIDEO | sdl::SDL_INIT_AUDIO | sdl::SDL_INIT_GAMECONTROLLER | sdl::SDL_INIT_EVENTS) != 0 {
            log::error!("SDL : {}", sdl::error());
            return;
        }
    }
    sdl::register_wake();
    let title = CString::new("KyberNow Link").unwrap();
    let window = unsafe {
        sdl::SDL_CreateWindow(title.as_ptr(), sdl::SDL_WINDOWPOS_UNDEFINED, sdl::SDL_WINDOWPOS_UNDEFINED, UI_W, UI_H, sdl::SDL_WINDOW_SHOWN | sdl::SDL_WINDOW_FULLSCREEN)
    };
    if window.is_null() {
        log::error!("SDL : fenêtre impossible ({})", sdl::error());
        return;
    }
    let renderer = unsafe { sdl::SDL_CreateRenderer(window, -1, sdl::SDL_RENDERER_ACCELERATED | sdl::SDL_RENDERER_PRESENTVSYNC) };
    if renderer.is_null() {
        log::error!("SDL : rendu impossible ({})", sdl::error());
        return;
    }
    unsafe {
        sdl::SDL_RenderSetLogicalSize(renderer, UI_W, UI_H);
        sdl::SDL_SetRenderDrawBlendMode(renderer, sdl::SDL_BLENDMODE_NONE);
    }
    let ui_tex = unsafe { sdl::SDL_CreateTexture(renderer, sdl::SDL_PIXELFORMAT_ABGR8888, sdl::SDL_TEXTUREACCESS_STREAMING, UI_W, UI_H) };
    unsafe { sdl::SDL_SetTextureBlendMode(ui_tex, sdl::SDL_BLENDMODE_NONE) };
    let mut video = Video { renderer, ui: ui_tex, cursor: std::ptr::null_mut(), cursor_size: (0, 0, 0, 0) };

    // L'app.
    let store = Store::load();
    jobs::remember_wake(&store.hosts);
    i18n::set_english(kybernow_ui::i18n::resolve(&store.app.language, &sdl::locale()));
    kybernow_core::i18n::set_current(if i18n::english() { kybernow_core::i18n::Lang::En } else { kybernow_core::i18n::Lang::Fr });
    let damaged = store.damaged.clone();
    let mut app = App::new(store);
    // Fichier de l'app illisible (WEBOS-01) : mis de côté, pas effacé ; l'utilisateur est prévenu.
    match damaged.as_deref() {
        Some("") => app.toast(tr(
            "Fichier de l'app illisible : rien ne sera enregistré pour ne pas l'effacer",
            "App file unreadable: nothing will be saved so it is not erased",
        )),
        Some(name) => app.toast(format!("{} {name}", tr("Fichier de l'app illisible, mis de côté :", "App file unreadable, set aside:"))),
        None => {}
    }
    let (panel, refresh) = sdl::panel();
    let decoder = ndl::available();
    app.tv = system::tv(panel, refresh, decoder, ndl::hdr_capable());
    app.net = system::net();
    for h in app.store.hosts.clone() {
        if let Some(img) = std::fs::read(Store::image_path(&h.id)).ok().and_then(|b| ui::canvas::decode_jpeg(&b)) {
            app.images.insert(h.id.clone(), img);
        }
    }
    titles::keep_only(&app.store.hosts);
    for h in app.store.hosts.clone() {
        titles::show(&mut app, &h.id);
    }
    app.go(Screen::Home);
    // L'accueil au premier lancement, et une fois après la mise à jour qui l'apporte, sans compte (crate::welcome).
    let _ = app.welcome_at_launch();
    // Un lien `kybernow://` dans les paramètres de lancement : il s'ouvre sur l'accueil.
    if let Some(l) = link::from_args(args).as_deref().and_then(link::parse) {
        log::info!("liens : lien reçu au lancement");
        app.pending_link = Some(l);
    }

    let (tx, rx) = channel::<Event>();
    net_name(app.net.kind, tx.clone());
    jobs::discover(tx.clone());
    near::start(tx.clone());
    // Relais privé : la clé de ce téléviseur, avant tout appel au relais (docs/relais-prive-et-sso.md, 3).
    accounts::set_device_key(&mut app);
    // Comptes KyberNow : l'accueil d'après la liste gardée, puis les listes à jour du relais.
    accounts::sync(&mut app);
    accounts::refresh(&app, &tx);
    let mut last_accounts = Instant::now();
    // Mise à jour des Stations : la version lancée gardée ; l'avis attendu au premier lancement d'une nouvelle version
    // (l'app ne se met pas à jour elle-même sur le téléviseur : c'est son lancement qui compte).
    let mut offers = offer::Offers::start(&mut app);
    let mut last_update = Instant::now();
    // Version du store : c'est le LG Content Store qui la met à jour (docs/lg-content-store.md).
    if !cfg!(feature = "store") {
        app.update = crate::app::UpdateState::Checking;
        jobs::check_update(app.store.app.beta, tx.clone());
    }
    let mut pads = pads::Pads::default();
    gamepads::global().zones().load(&app.store.app.stick_zones);
    let mut sticks = kybernow_ui::sticks::Follow::default();
    // Consoles PlayStation : la recherche (en pause pendant une partie) et la partie en cours.
    let search = playstation::Search::start(tx.clone());
    search.set_direct(&app.store.playstation);
    let mut playing: Option<playstation::Playing> = None;
    let mut last_consoles = Instant::now() - Duration::from_secs(50);
    let mut front = crystal::Front::new(&app, renderer);
    let mut cv = Canvas::new();
    let assets = Assets::load();
    let mut live: Option<Live> = None;
    let mut pairing: Vec<Arc<AtomicBool>> = Vec::new();
    let mut last_poll = Instant::now() - Duration::from_secs(60);
    let mut last_fast_poll = Instant::now();
    let mut last_net = Instant::now();
    let mut last_multichannel = Instant::now() - Duration::from_secs(60);
    let mut dirty = true;
    let mut present = true;
    let mut ui_shown = true;
    // L'ancienne texture n'est plus à jour depuis qu'un écran de la 0.90 a la fenêtre.
    let mut ui_stale = false;
    // Ce que l'écran de la 0.90 a demandé en se mettant à jour : fait au tour suivant.
    let mut asked: Vec<Action> = Vec::new();
    let mut cursor_shown = true;
    let mut pads_played = false;
    let mut quit = false;
    let mut rec_tick: Option<u64> = None;
    // Redessin lent (curseur qui clignote, minute du code) et calcul des mises à jour des Stations : à leur rythme,
    // pas à chaque tour de boucle (WEBOS-20).
    let mut last_slow_draw = Instant::now();
    let mut last_offers = Instant::now() - Duration::from_secs(60);

    let mut interface = sounds::start();

    while !quit {
        let mut said = front.sounds();
        if std::mem::take(&mut app.clap) { said.push("clap") }
        // Rien ne dit qu'un téléviseur accepte deux sorties : dès la connexion, la sienne est à la session.
        // À la fin, elle revient quand la session l'a vraiment rendue.
        let phase = app.session.as_ref().map(|s| &s.phase);
        let taken = media::sounding() || phase.is_some_and(|p| !matches!(p, Phase::Ending | Phase::Ended { .. }));
        interface.around(Around { on: app.store.app.sounds, session: matches!(phase, Some(Phase::Streaming | Phase::Reconnecting { .. })), microphone: false, taken });
        said.into_iter().for_each(|s| interface.say(s));
        // Animations : l'arrivée en session, les capsules, les vibrations d'essai. La session d'un ordinateur a ses commandes de
        // la 0.90 : elles disent elles-mêmes quand il leur faut une autre image, et rien ne se relit tant que rien ne change.
        let commands = app.screen == Screen::Session && app.session.as_ref().is_some_and(|s| s.ps.is_none());
        let animating = app.session.as_ref().is_some_and(|s| matches!(s.phase, Phase::Preparing | Phase::Connecting | Phase::StationRestarting | Phase::FirstImages))
            || app.toast.as_ref().is_some_and(|(_, t)| t.elapsed().as_secs_f32() < 4.2)
            || app.session.as_ref().and_then(|s| s.notice.as_ref()).is_some_and(|(_, t)| t.elapsed().as_secs_f32() < 4.2)
            // Profil Auto : la roue du test, et le bandeau de la session qui s'efface.
            || (app.screen == Screen::AutoTest && app.auto.as_ref().is_some_and(|a| a.phase == crate::autotest::AutoPhase::Running))
            || app.auto_banner_visible()
            || app.session.as_ref().is_some_and(|s| s.share_busy)
            // Le lien du relais en préparation : l'indicateur d'attente bat, et l'écran se redessine à la fin de l'attente.
            || app.session.as_ref().and_then(|s| s.share.as_ref()).is_some_and(crate::app::ShareView::relay_wait_redraw)
            || app.session.as_ref().and_then(|s| s.lend.as_ref()).is_some_and(crate::app::LendHostView::relay_wait_redraw)
            || pads.mouse_active()
            // Mise à jour des Stations : l'attente du bandeau et de l'avis.
            || (app.screen == Screen::Home && app.station.as_ref().is_some_and(|s| s.phase != crate::app::StationPhase::Idle));
        // Rejoindre (curseur qui clignote toutes les 530 ms), manettes, comptes et accueil (l'attente du code, à la minute) :
        // un dessin toutes les 250 ms suffit, au lieu de 60 par seconde (1920 × 1080 au processeur à chaque fois).
        // Manettes : leur état (batterie, branchement) relu à chaque dessin, au même rythme.
        let slow = app.screen == Screen::Join || app.screen == Screen::Account || app.screen == Screen::Gamepads || app.welcome_code_shown();
        if slow && last_slow_draw.elapsed() >= Duration::from_millis(250) {
            last_slow_draw = Instant::now();
            dirty = true;
        }
        // L'écran de la 0.90 dit lui-même quand il lui faut une autre image ; la synchro verticale donne la cadence.
        let timeout = if front.on || commands { front.wait().min(if pads.mouse_active() { 16 } else { 50 }) } else if animating { 16 } else { 50 };
        let animating = animating && !front.on && !commands;
        let mut ev = sdl::SDL_Event::default();
        let mut actions: Vec<Action> = std::mem::take(&mut asked);
        actions.extend(near::turn(&mut app, |a| device_info(&a.store, &a.tv)));
        if unsafe { sdl::SDL_WaitEventTimeout(&mut ev, timeout) } != 0 {
            loop {
                // Une partie sur une console : ses entrées d'abord (manettes au lecteur du cœur, clavier et Magic Remote
                // traduits en manette) ; la barre et le clavier de la console se pilotent comme les menus de l'app.
                let ps_done = playing.as_mut().is_some_and(|p| playstation::handle_sdl(&ev, &mut app, &mut pads, p, &mut front, &mut actions, &mut dirty));
                if !ps_done {
                    handle_sdl(&ev, &mut app, &mut pads, live.as_mut(), &mut front, &mut actions, &mut dirty, &mut present, &mut quit);
                }
                if unsafe { sdl::SDL_PollEvent(&mut ev) } == 0 {
                    break;
                }
            }
        }
        // Manette en souris : déplacement continu.
        if let Some(l) = live.as_ref()
            && app.session.as_ref().is_some_and(|s| s.pad_mouse && !s.menu && !s.held)
            && pads.mouse_step(&l.handle.shared)
        {
            present = true;
        }
        if let Some(l) = live.as_ref() {
            dirty |= sync_pads(&mut app, &l.handle.session);
            l.handle.session.set_extra_display(app.session.as_ref().filter(|_| !l.guest).and_then(|s| app.near.extras.get(&s.host)).map_or(0, |x| x.display));
        }
        // Menu ouvert, ou manette en souris : la manette est posée pour le jeu, doigts levés.
        let playing_pads = app.pads_play();
        if pads_played && !playing_pads
            && let Some(p) = live.as_ref().and_then(|l| l.handle.shared.current_input())
        {
            p.gamepad_extras_rest();
        }
        pads_played = playing_pads;
        // Flèches répétées au stick (menus) ; en jeu, les axes vont à l'ordinateur : une direction tenue au moment de
        // « Reprendre » est oubliée, sans quoi elle serait rejouée dans les menus toutes les 130 ms (WEBOS-09).
        if in_game(&app) {
            pads.clear_held();
        } else if let Some(n) = pads.repeat_nav() {
            actions.extend(nav(&mut app, &mut front, n));
            dirty = true;
        }

        let mut events_seen = false;
        while let Ok(e) = rx.try_recv() {
            // Le pointeur de l'ordinateur bouge : la fenêtre seule est recomposée.
            if matches!(e, Event::Pointer { .. }) {
                present = true;
            } else {
                dirty = true;
                events_seen = true;
            }
            if let Event::Ps(e) = e {
                playstation::handle(e, &mut app, &mut actions, &search, &mut playing, &mut pads);
                continue;
            }
            handle_event(e, &mut app, &mut pads, &mut live, &mut video, &mut actions, &mut pairing, &tx);
        }

        // Le lien du lancement : il s'ouvre quand l'app est sur ses écrans, sans session.
        if app.pending_link.is_some() {
            actions.extend(app.poll_link());
            dirty |= app.pending_link.is_none();
        }
        // Relais privé : la demande d'accès relue toutes les 5 s, tant que l'écran « Un autre relais » reste ouvert.
        actions.extend(app.poll_access());
        // Mise à jour des Stations : le calcul du cœur pour chaque ordinateur, les vérifications en arrière-plan, l'avis ;
        // une fois par seconde, ou tout de suite après une réponse (WEBOS-20).
        if events_seen || last_offers.elapsed() >= Duration::from_secs(1) {
            last_offers = Instant::now();
            let (acts, changed) = offers.tick(&mut app, &tx);
            actions.extend(acts);
            dirty |= changed;
        }
        // Le bandeau après un appairage, à l'écran : compté comme vu (crate::welcome).
        if app.paired_banner_seen() {
            actions.push(Action::Save);
        }
        for a in actions {
            match a {
                Action::Ps(a) => {
                    let start = playing.is_none();
                    playstation::perform(a, &mut app, &tx, &search, &mut playing);
                    if start && let Some(p) = playing.as_mut() {
                        p.plug_all(&pads);
                    }
                }
                // Une partie sur une console : « Annuler » et « Se déconnecter » l'arrêtent.
                Action::CancelConnect | Action::Disconnect if playing.is_some() => {
                    if let Some(p) = playing.as_ref() {
                        p.stop();
                    }
                    if let Some(s) = app.session.as_mut() {
                        (s.menu, s.quit) = (false, true);
                        s.phase = Phase::Ending;
                    }
                }
                Action::ReleaseAll | Action::Connect { .. } if playing.is_some() => {}
                a => perform(a, &mut app, &mut pads, &mut live, &tx, &mut pairing, &mut quit),
            }
            dirty = true;
        }
        // Une partie sur une console : la console reçoit une manette au repos quand la barre ou son clavier sont
        // ouverts ; à la fin, manettes et recherche reviennent.
        if let Some(p) = playing.as_mut() {
            p.set_captured(playstation::want_captured(&app));
        }
        if playing.is_some() && matches!(app.session.as_ref().map(|s| &s.phase), Some(Phase::Ended { .. }) | None) {
            playing.take().unwrap().finish(&mut pads, &search);
            dirty = true;
        }
        // Les Stations qui voient chaque console (hors de chez soi) : une fois par minute au plus.
        if live.is_none() && playing.is_none() && last_consoles.elapsed() > Duration::from_secs(60) {
            last_consoles = Instant::now();
            for h in &app.store.hosts {
                match app.live.get(&h.id).map(|l| l.online) {
                    Some(Online::Online) => playstation::station_consoles(h.clone(), false, tx.clone()),
                    Some(Online::Away) => playstation::station_consoles(h.clone(), true, tx.clone()),
                    _ => {}
                }
            }
        }

        // Retour au premier plan (WEBOS-14) : rien n'a tourné pendant la veille. L'accueil se sonde et le réseau, les
        // comptes se relisent tout de suite ; en session, le décodeur du téléviseur est rechargé à l'image clé
        // suivante (le téléviseur a pu le décharger sans le dire : l'image resterait figée).
        if FOREGROUND.swap(false, Ordering::AcqRel) {
            log::info!("premier plan : reprise");
            last_poll = Instant::now() - Duration::from_secs(60);
            last_net = Instant::now() - Duration::from_secs(60);
            perform(Action::AccountsRefresh, &mut app, &mut pads, &mut live, &tx, &mut pairing, &mut quit);
            if let Some(l) = live.as_ref() {
                esplayer::suspend();
                ndl::unload();
                if let Some(s) = l.handle.shared.session() {
                    s.set_background(false, Device::LgTv);
                    s.request_keyframe();
                }
            }
            dirty = true;
        }

        // Fin de session : l'accueil, la dernière session enregistrée.
        if live.is_some() && matches!(app.session.as_ref().map(|s| &s.phase), Some(Phase::Ended { .. }) | None) {
            let l = live.take().unwrap();
            finish(&mut app, l);
            last_poll = Instant::now() - Duration::from_secs(60);
            dirty = true;
        }
        // Profil Auto : le test demandé pendant la session (« Refaire le test » du bandeau) s'ouvre une fois revenu à
        // l'accueil.
        if live.is_none() && app.auto_after.is_some() {
            for a in app.auto_after_session() {
                perform(a, &mut app, &mut pads, &mut live, &tx, &mut pairing, &mut quit);
                dirty = true;
            }
        }

        // Sondage d'Admin toutes les 8 s, hors session ; le réseau toutes les 5 s.
        if live.is_none() && last_poll.elapsed() > Duration::from_secs(8) && matches!(app.screen, Screen::Home | Screen::Settings) {
            last_poll = Instant::now();
            for h in &app.store.hosts {
                jobs::poll(h.clone(), !app.images.contains_key(&h.id), tx.clone());
            }
            // Les ordinateurs empruntés : leur état (« Disponible », « Occupé »…), avec le mot de passe connu.
            for b in &app.store.borrowed {
                if let Some(password) = app.lend_password(b).filter(|_| !(app.borrow.busy && app.borrow.id == b.id)) {
                    jobs::lend_poll(b.clone(), password, tx.clone());
                }
            }
        }
        // La Station redémarre ou se met à jour, ou l'ordinateur se réveille :
        // sondé toutes les 2 s jusqu'à son retour.
        if live.is_none() && last_fast_poll.elapsed() > Duration::from_secs(2) {
            last_fast_poll = Instant::now();
            for id in app.fast_poll() {
                if let Some(h) = app.store.host(&id) {
                    jobs::poll(h.clone(), false, tx.clone());
                }
            }
        }
        // Sortie multicanal du téléviseur (réglages de son, ampli) : relue
        // toutes les 2 s pendant que la rubrique Son est ouverte (aussi
        // depuis le menu de session).
        if app.screen == Screen::Settings
            && (front.on && (app.settings_global || front.settings_section() == Some("son")) || !front.on && !app.settings_global && app.current_section() == crate::app::Section::Sound)
            && last_multichannel.elapsed() > Duration::from_secs(2)
        {
            last_multichannel = Instant::now();
            let m = match ndl::multichannel() {
                ndl::Multichannel::Unknown => 0,
                ndl::Multichannel::Unsupported => 1,
                ndl::Multichannel::NoDevice => 2,
                ndl::Multichannel::NotPassthrough => 3,
                ndl::Multichannel::Ready => 4,
            };
            if m != app.tv.multichannel {
                log::info!("son : sortie multicanal du téléviseur {:?}", ndl::multichannel());
                app.tv.multichannel = m;
                dirty = true;
            }
        }
        // Comptes KyberNow : les ordinateurs des comptes redemandés toutes les 5 minutes, hors session.
        if live.is_none() && !app.store.accounts.is_empty() && last_accounts.elapsed() > Duration::from_secs(300) {
            last_accounts = Instant::now();
            accounts::refresh(&app, &tx);
        }
        // Mises à jour : au lancement, puis toutes les 6 heures (hors session).
        if !cfg!(feature = "store") && live.is_none() && last_update.elapsed() > Duration::from_secs(6 * 3600) {
            last_update = Instant::now();
            jobs::check_update(app.store.app.beta, tx.clone());
        }
        if last_net.elapsed() > Duration::from_secs(5) && live.is_none() {
            last_net = Instant::now();
            let n = system::net();
            if n.kind != app.net.kind || n.link_mbps != app.net.link_mbps {
                // Le nom du réseau suit (Wi-Fi : demandé à webOS, sur un fil à part).
                if n.kind != app.net.kind {
                    net_name(n.kind, tx.clone());
                }
                app.net = crate::app::NetInfo { name: app.net.name.take(), ..n };
                dirty = true;
            }
        }

        if animating {
            dirty = true;
        }
        // « Envoyer le journal » : le dépôt relu toutes les 2 s, son expiration vue sans le relais.
        let log_before = app.log.as_ref().map(|l| l.step.clone());
        for a in app.log_tick(Instant::now()) {
            perform(a, &mut app, &mut pads, &mut live, &tx, &mut pairing, &mut quit);
        }
        if app.log.as_ref().map(|l| l.step.clone()) != log_before {
            dirty = true;
        }
        // L'enregistrement en cours, menu ouvert : la tuile se redessine à chaque seconde de son temps.
        let tick = app.recording_tick();
        if tick.is_some() && tick != rec_tick {
            dirty = true;
        }
        rec_tick = tick;
        // L'écran de la 0.90 : il suit l'app, se dessine s'il a changé, et dit ce qu'il demande.
        titles::hold(live.is_some());
        if dirty {
            app.pads = pads.infos();
        }
        // La première image : la session est ouverte, le bloc s'écarte, et l'avis des raccourcis passe (une fois par
        // session, `App::first_image`).
        if live.as_ref().is_some_and(|l| l.handle.shared.shown.load(Ordering::Relaxed)) && app.session.as_ref().is_some_and(|s| !s.streamed && s.phase == Phase::Streaming) {
            if let Some(s) = app.session.as_mut() { s.streamed = true }
            app.first_image();
            dirty = true;
        }
        // La page « Manettes » suit les sticks de la manette montrée ; un réglage changé se garde.
        {
            let ahead = sticks.in_front(pads.in_front());
            if !ahead { pads.forget_positions() }
            let ui = Some(&mut front.crystal.ui).filter(|u| u.on_pads());
            pads.hold_sticks(ui.as_ref().is_some_and(|u| u.holds_sticks()));
            if let Some(zones) = sticks.turn(ui, ahead, |s| pads.position(s)) {
                app.store.app.stick_zones = zones;
                app.store.save();
            }
        }
        let commands = app.screen == Screen::Session && app.session.as_ref().is_some_and(|s| s.ps.is_none());
        let mut shown = front.shows(&app);
        if if commands && front.in_session() { front.due(dirty) } else { shown } {
            front.on |= shown;
            asked.extend(front.follow(&mut app, dirty));
            shown = front.shows(&app);
            front.on |= shown;
        }
        if !shown && front.on {
            front.rest();
            (dirty, present) = (true, true);
        }
        // L'ancien dessin par-dessus l'image : une partie sur une console, une confirmation.
        let overlay = if commands { app.dialog.is_some() } else { ui::session_overlay_visible(&app) };
        let show_ui = shown || app.screen != Screen::Session || overlay;
        if shown {
            if front.paint() {
                present = true;
            }
            present |= dirty;
            (dirty, ui_stale) = (false, true);
            app.hits.clear();
            app.hits_for = None;
        } else if dirty || (show_ui && std::mem::take(&mut ui_stale)) {
            if show_ui {
                app.pads = pads.infos();
                app.hits = ui::draw(&app, &mut cv, &assets);
                app.hits_for = Some((app.screen, app.dialog.is_some()));
                unsafe {
                    sdl::SDL_UpdateTexture(video.ui, std::ptr::null(), cv.bytes().as_ptr() as *const _, UI_W * 4);
                }
            } else {
                app.hits.clear();
                app.hits_for = None;
            }
            dirty = false;
            // Rien n'était montré, rien ne l'est : la vidéo passe seule, dans son plan.
            present |= show_ui || ui_shown;
        }
        if show_ui != ui_shown {
            ui_shown = show_ui;
            present = true;
        }
        // Le pointeur de la Magic Remote : caché pendant le jeu (sauf en souris,
        // où l'app dessine celui de l'ordinateur), montré ailleurs.
        let in_game = app.screen == Screen::Session && app.session.as_ref().is_some_and(|s| !s.menu && !s.keys && !s.held && matches!(s.phase, Phase::Streaming) && (s.remote_mouse || !front.answerable()));
        if cursor_shown == in_game {
            cursor_shown = !in_game;
            sdl::system_cursor(cursor_shown);
        }
        if present {
            draw_frame(&video, show_ui, front.on.then_some(&mut front), live.as_ref(), &app);
            present = false;
        }
    }

    if let Some(l) = live.take() {
        l.handle.session.stop();
    }
    pads.give_back();
    if let Some(p) = playing.take() {
        p.finish(&mut pads, &search);
    }
    for c in pairing.drain(..) {
        c.store(true, Ordering::Relaxed);
    }
    jobs::cancel_on_quit();
    app.store.save();
    mires::show(None);
    esplayer::quit();
    ndl::quit();
    front.destroy();
    unsafe { sdl::SDL_Quit() };
    log::info!("KyberNow Link s'arrête");
}

/// Compose la fenêtre : transparent (le plan vidéo dessous), l'interface si
/// elle est montrée, le pointeur de l'ordinateur pendant la session.
fn draw_frame(video: &Video, show_ui: bool, front: Option<&mut crystal::Front>, live: Option<&Live>, app: &App) {
    unsafe {
        sdl::SDL_SetRenderDrawColor(video.renderer, 0, 0, 0, 0);
        sdl::SDL_RenderClear(video.renderer);
        if let Some(f) = front {
            f.draw();
        } else if show_ui {
            sdl::SDL_RenderCopy(video.renderer, video.ui, std::ptr::null(), std::ptr::null());
        }
        // Manette ou Magic Remote en souris : le pointeur est toujours dessiné.
        // Sans souris branchée, Windows cache le sien par intermittence
        // (annonces « caché » / « visible » plusieurs fois par seconde),
        // comme sur Android.
        let forced = app.session.as_ref().is_some_and(|s| s.remote_mouse || s.pad_mouse);
        if let Some(l) = live
            && !video.cursor.is_null()
            && (!l.pointer_hidden || forced)
            && app.screen == Screen::Session
            && app.session.as_ref().is_some_and(|s| !s.menu && !s.held && matches!(s.phase, Phase::Streaming))
            && let Some((x, y)) = l.pointer
        {
            let (hw, hh) = l.handle.shared.host_size();
            let (cw, ch, hx, hy) = video.cursor_size;
            let sx = UI_W as f64 / hw.max(1) as f64;
            let sy = UI_H as f64 / hh.max(1) as f64;
            // Le pointeur à sa taille sur l'écran de l'ordinateur, ramené à 1080p.
            let dst = sdl::SDL_Rect {
                x: ((x - hx as f64) * sx) as i32,
                y: ((y - hy as f64) * sy) as i32,
                w: ((cw as f64 * sx).max(12.0)) as i32,
                h: ((ch as f64 * sy).max(12.0)) as i32,
            };
            sdl::SDL_RenderCopy(video.renderer, video.cursor, std::ptr::null(), &dst);
        }
        sdl::SDL_RenderPresent(video.renderer);
    }
}

/// Les entrées vont à l'ordinateur (session à l'image, sans menu ni question ni confirmation par-dessus). Une partie
/// sur une console n'est jamais « en jeu » ici : ses entrées passent par `playstation::handle_sdl`.
fn in_game(app: &App) -> bool {
    app.in_game()
}

/// Une touche de navigation : à l'écran de la 0.90 s'il a la fenêtre, sinon à l'ancienne interface.
fn nav(app: &mut App, front: &mut crystal::Front, n: Nav) -> Vec<Action> {
    if front.on { front.nav(app, n) } else { app.nav(n) }
}

/// Les gestes pendant que ce téléviseur est un écran d'un ordinateur. Vrai : c'est fait.
fn near_input(ev: &sdl::SDL_Event, app: &mut App, pads: &mut pads::Pads, input: Option<&Arc<InputPipeline>>, live: Option<&Live>, front: &mut crystal::Front, actions: &mut Vec<Action>) -> bool {
    match ev.kind() {
        sdl::SDL_MOUSEMOTION => {
            let (x, y, _, _) = ev.motion();
            front.event(ev, app, actions);
            // Sur « Arrêter », le pointeur n'est plus à l'ordinateur.
            if !front.takes(x, y) && !front.grabbed() && let (Some(p), Some(l)) = (input, live) {
                let (w, h) = l.handle.shared.host_size();
                let at = |v: i32, ui: usize, host: u32| (v.clamp(0, ui as i32 - 1) as f64 / (ui - 1) as f64 * (host.max(1) - 1) as f64).round() as i16;
                p.mouse_on(0, at(x, UI_W as usize, w as u32), at(y, UI_H as usize, h as u32));
            }
            true
        }
        sdl::SDL_MOUSEBUTTONDOWN | sdl::SDL_MOUSEBUTTONUP => {
            let (_, x, y) = ev.button();
            let ours = front.grabbed() || ev.kind() == sdl::SDL_MOUSEBUTTONDOWN && front.takes(x, y);
            if ours { front.event(ev, app, actions); }
            ours
        }
        sdl::SDL_KEYDOWN | sdl::SDL_KEYUP => {
            let (sc, repeat) = ev.key();
            let n = match sc {
                sdl::SC_UP => Nav::Up,
                sdl::SC_DOWN => Nav::Down,
                sdl::SC_LEFT => Nav::Left,
                sdl::SC_RIGHT => Nav::Right,
                sdl::SC_RETURN | sdl::SC_KP_ENTER => Nav::Ok,
                sdl::SC_ESCAPE | sdl::SC_WEBOS_BACK | sdl::SC_AC_BACK | sdl::SC_WEBOS_EXIT | sdl::SC_WEBOS_RED => Nav::Back,
                _ => return false,
            };
            if ev.kind() == sdl::SDL_KEYDOWN && !repeat {
                front.key_down(sc);
                actions.extend(front.nav(app, n));
            }
            true
        }
        sdl::SDL_CONTROLLERBUTTONDOWN | sdl::SDL_CONTROLLERBUTTONUP | sdl::SDL_CONTROLLERAXISMOTION => {
            let (instance, which, _) = ev.pad();
            if ev.kind() == sdl::SDL_CONTROLLERBUTTONDOWN && let Some(slot) = pads.slot_of(instance) && let Some(n) = pads.nav(slot, true, which, true) { actions.extend(front.nav(app, n)) }
            true
        }
        sdl::SDL_CONTROLLERTOUCHPADDOWN | sdl::SDL_CONTROLLERTOUCHPADMOTION | sdl::SDL_CONTROLLERTOUCHPADUP | sdl::SDL_CONTROLLERSENSORUPDATE => true,
        _ => false,
    }
}

/// « Manette vue par les jeux » : le choix de la session, donné au cœur quand il change, et ce qu'il dit de chaque manette.
/// Rend vrai si l'interface a changé.
fn sync_pads(app: &mut App, session: &kybernow_core::session::Session) -> bool {
    let Some(s) = app.session.as_mut().filter(|s| s.ps.is_none()) else { return false };
    let mut now = session.pad_choice();
    let view = kybernow_core::input::PadView::parse(s.pads_seen).unwrap_or_default();
    if now.view != view {
        session.set_pad_view(view);
        log::info!("manettes vues par les jeux : {}", view.key());
        now = session.pad_choice();
    }
    let report = now.ui_json();
    let changed = s.pads_report != report;
    if changed { s.pads_report = report }
    changed
}

/// Une manette annoncée à l'ordinateur, avec ce qu'elle a au-delà de ses touches (docs/dualsense.md).
fn announce_pad(p: &InputPipeline, pads: &pads::Pads, slot: usize) {
    let (v, pr) = pads.ids(slot);
    p.gamepad_plug(slot as u32, Some(v), Some(pr));
    let (features, battery) = pads.extras(slot);
    p.gamepad_features(slot as u32, features);
    if let Some((percent, charging)) = battery {
        p.gamepad_battery(slot as u32, percent, charging);
    }
}

/// Retour au premier plan, vu par `handle_sdl`, traité par la boucle.
static FOREGROUND: AtomicBool = AtomicBool::new(false);

#[allow(clippy::too_many_arguments)]
fn handle_sdl(ev: &sdl::SDL_Event, app: &mut App, pads: &mut pads::Pads, live: Option<&mut Live>, front: &mut crystal::Front, actions: &mut Vec<Action>, dirty: &mut bool, present: &mut bool, quit: &mut bool) {
    // Une partie sur une console n'est jamais « en jeu » ici : ses entrées passent par `playstation::handle_sdl`, et sa barre
    // ou son clavier se pilotent comme les menus.
    // Une confirmation arrivée en jeu est dessinée par-dessus l'image : OK et flèches sont à elle (WEBOS-12).
    let in_game = in_game(app);
    // Un écran en plus ne reçoit rien avant sa première image, ni pendant qu'il se retire.
    let input = live.as_ref().and_then(|l| l.handle.shared.current_input()).filter(|_| app.session.as_ref().is_none_or(|s| app.near_lets(s)));
    // Une touche prise par le menu se relâche ici, même s'il s'est refermé entre-temps : l'ordinateur ne l'a jamais vue.
    let ours = ev.kind() == sdl::SDL_KEYUP && front.key_up(ev.key().0);
    if front.on && !in_game && front.event(ev, app, actions) {
        if ev.kind() == sdl::SDL_KEYDOWN {
            front.key_down(ev.key().0);
        }
        *dirty |= !actions.is_empty();
        return;
    }
    // Un avis attend une réponse, tout fermé : le pointeur de la Magic Remote la choisit, sauf quand il est à l'ordinateur.
    if in_game && matches!(ev.kind(), sdl::SDL_MOUSEBUTTONDOWN | sdl::SDL_MOUSEBUTTONUP) && app.session.as_ref().is_some_and(|s| !s.remote_mouse) {
        let (_, x, y) = ev.button();
        if front.grabbed() || ev.kind() == sdl::SDL_MOUSEBUTTONDOWN && front.takes(x, y) {
            front.event(ev, app, actions);
            *dirty = true;
            return;
        }
    }
    // Un écran en plus : le pointeur va à l'ordinateur, et montre « Arrêter » en passant ; les flèches, Retour et la manette
    // sont à l'app.
    if in_game && app.session.as_ref().is_some_and(|s| s.near.is_some()) && near_input(ev, app, pads, input.as_ref(), live.as_deref(), front, actions) {
        (*dirty, *present) = (true, true);
        return;
    }
    match ev.kind() {
        sdl::SDL_QUIT => *quit = true,
        // L'app passe en arrière-plan (autre app, veille du téléviseur) : touches relâchées, image figée et débit
        // demandé à l'ordinateur ramené à 2 Mbit/s (`set_background`, docs/link-ui.md, « Image qui n'est plus
        // regardée ») jusqu'au retour au premier plan.
        sdl::SDL_APP_WILLENTERBACKGROUND => {
            actions.extend(near::leave(app));
            pads.set_front(false);
            if let Some(p) = &input {
                p.release_all();
            }
            if let Some(s) = live.as_ref().and_then(|l| l.handle.shared.session()) {
                s.set_background(true, Device::LgTv);
            }
        }
        // Retour au premier plan (sortie de veille du téléviseur, retour depuis une autre app) : traité par la boucle
        // (`resume_foreground`, WEBOS-14).
        sdl::SDL_APP_DIDENTERFOREGROUND => {
            near::back();
            pads.set_front(true);
            FOREGROUND.store(true, Ordering::Release);
            *dirty = true;
        }
        sdl::SDL_KEYDOWN | sdl::SDL_KEYUP => {
            let down = ev.kind() == sdl::SDL_KEYDOWN;
            let (sc, repeat) = ev.key();
            // Touches propres à la télécommande.
            let remote_back = sc == sdl::SC_WEBOS_BACK || sc == sdl::SC_AC_BACK;
            if ours {
                return;
            }
            if in_game {
                let s = app.session.as_ref().unwrap();
                // Un invité n'a que le menu à ouvrir : Retour l'ouvre toujours.
                let back_menu = s.guest.is_some() || app.selected().map(|h| h.settings.back_opens_menu).unwrap_or(true);
                if (remote_back && back_menu) || sc == sdl::SC_WEBOS_EXIT || sc == sdl::SC_WEBOS_RED {
                    if down && !repeat {
                        front.key_down(sc);
                        actions.extend(app.ask_menu());
                    }
                    *dirty = true;
                    return;
                }
                // Le bandeau du profil Auto : la touche verte, c'est son « Refaire le test ».
                if sc == sdl::SC_WEBOS_GREEN && app.auto_banner_visible() {
                    if down && !repeat {
                        actions.extend(app.activate(crate::app::Target::AutoBannerAgain));
                    }
                    *dirty = true;
                    return;
                }
                let Some(p) = input else { return };
                if s.remote_mouse && (sc == sdl::SC_RETURN || sc == sdl::SC_KP_ENTER) {
                    p.mouse_button(MouseButtonType::Left, down);
                    return;
                }
                if s.remote_mouse && sc == sdl::SC_WEBOS_YELLOW {
                    p.mouse_button(MouseButtonType::Right, down);
                    return;
                }
                let sc = if remote_back { sdl::SC_ESCAPE } else { sc };
                if !repeat && let Some(win) = u16::try_from(sc).ok().and_then(kybernow_core::input::keymap::scancode_of_usage) {
                    log::debug!("clavier : touche SDL {sc} (Windows {win:#x}) {} vers l'ordinateur", if down { "appuyée" } else { "relâchée" });
                    // Face à un Mac, Ctrl et ⊞ échangés avec « Ctrl agit comme ⌘ » (le cœur décide, et relâche chaque
                    // touche telle qu'elle est partie).
                    p.key(p.outgoing_scancode(win, down), down);
                }
                return;
            }
            if !down {
                return;
            }
            let key = match sc {
                sdl::SC_UP => Some(Nav::Up),
                sdl::SC_DOWN => Some(Nav::Down),
                sdl::SC_LEFT => Some(Nav::Left),
                sdl::SC_RIGHT => Some(Nav::Right),
                sdl::SC_RETURN | sdl::SC_KP_ENTER => Some(Nav::Ok),
                sdl::SC_ESCAPE | sdl::SC_WEBOS_BACK | sdl::SC_AC_BACK => Some(Nav::Back),
                sdl::SC_WEBOS_EXIT => Some(Nav::Back),
                sdl::SC_BACKSPACE => Some(Nav::Erase),
                sdl::SC_WEBOS_YELLOW | sdl::SC_WEBOS_BLUE => Some(Nav::Options),
                // La touche verte : « Rejoindre avec un code » (accueil).
                sdl::SC_WEBOS_GREEN => Some(Nav::Join),
                sdl::SC_WEBOS_CURSOR_HIDE => {
                    app.pointer = None;
                    *dirty = true;
                    None
                }
                _ => None,
            };
            if let Some(n) = key {
                front.key_down(sc);
                actions.extend(nav(app, front, n));
                *dirty = true;
            }
        }
        sdl::SDL_TEXTINPUT => {
            if in_game {
                return;
            }
            for c in ev.text().chars() {
                // « Rejoindre un partage » : les chiffres du code, les lettres du prénom (accents compris).
                if app.screen == Screen::Join || app.typing_invitation() || app.ps_typing() || app.ps_keyboard_open() || c.is_ascii_digit() || c == '.' || c == ':' || c.is_ascii_alphabetic() || c == '-' {
                    actions.extend(app.nav(Nav::Char(c)));
                }
            }
            *dirty = true;
        }
        sdl::SDL_MOUSEMOTION => {
            let (x, y, _, _) = ev.motion();
            if in_game {
                if let Some(l) = live
                    && app.session.as_ref().is_some_and(|s| s.remote_mouse)
                {
                    let (hw, hh) = l.handle.shared.host_size();
                    let tx = x as f64 / UI_W as f64 * hw as f64;
                    let ty = y as f64 / UI_H as f64 * hh as f64;
                    let ptr = &l.handle.shared.pointer;
                    let host = ptr.host_size();
                    let (cx, cy) = ptr.state().position().unwrap_or((host.0 / 2.0, host.1 / 2.0));
                    ptr.move_by(tx - cx, ty - cy);
                    l.remote = Some((x as f32, y as f32));
                    *present = true;
                }
                return;
            }
            if app.pointer_moved(x as f32, y as f32) {
                *dirty = true;
            }
        }
        sdl::SDL_MOUSEBUTTONDOWN | sdl::SDL_MOUSEBUTTONUP => {
            let down = ev.kind() == sdl::SDL_MOUSEBUTTONDOWN;
            let (b, x, y) = ev.button();
            if in_game {
                if app.session.as_ref().is_some_and(|s| s.remote_mouse)
                    && let Some(p) = input
                {
                    let button = match b {
                        3 => MouseButtonType::Right,
                        2 => MouseButtonType::Middle,
                        _ => MouseButtonType::Left,
                    };
                    p.mouse_button(button, down);
                }
                return;
            }
            if down && b == 1 {
                actions.extend(app.pointer_click(x as f32, y as f32));
                *dirty = true;
            }
        }
        sdl::SDL_MOUSEWHEEL => {
            let (wx, wy) = ev.wheel();
            if in_game {
                if app.session.as_ref().is_some_and(|s| s.remote_mouse)
                    && let Some(p) = input
                {
                    p.wheel(wx as f32, -wy as f32);
                }
                return;
            }
            if wy != 0 {
                actions.extend(app.nav(if wy > 0 { Nav::Up } else { Nav::Down }));
                *dirty = true;
            }
        }
        sdl::SDL_CONTROLLERDEVICEADDED => {
            let (index, _, _) = ev.pad();
            if let Some(slot) = pads.add(index) {
                if let Some(p) = &input {
                    announce_pad(p, pads, slot);
                }
                if let Some(s) = app.session.as_mut() {
                    s.notice = Some((format!("{} {}{} : {}", tr("Manette", "Controller"), tr("J", "P"), slot + 1, pads.name(slot)), Instant::now()));
                }
                // L'ordinateur ne crée pas les manettes : il le dit, une fois par session, à la première branchée.
                app.pads_unavailable_notice(pads.slots().len());
                *dirty = true;
            }
        }
        sdl::SDL_CONTROLLERDEVICEREMOVED => {
            let (instance, _, _) = ev.pad();
            if let Some(slot) = pads.remove(instance) {
                if let Some(p) = &input {
                    p.gamepad_unplug(slot as u32);
                }
                *dirty = true;
            }
        }
        // Pavé tactile, capteurs et batterie : à l'ordinateur, quand les touches y vont aussi.
        sdl::SDL_CONTROLLERTOUCHPADDOWN | sdl::SDL_CONTROLLERTOUCHPADMOTION | sdl::SDL_CONTROLLERTOUCHPADUP => {
            let (instance, finger, x, y) = ev.touchpad();
            let at = (ev.kind() != sdl::SDL_CONTROLLERTOUCHPADUP).then_some((x, y));
            if let (Some(slot), Some(p)) = (pads.slot_of(instance), &input)
                && (app.pads_play() || at.is_none())
            {
                p.gamepad_finger(slot as u32, finger.max(0) as usize, at);
            }
        }
        sdl::SDL_CONTROLLERSENSORUPDATE => {
            let (instance, sensor, data, us) = ev.sensor();
            if let (true, Some(slot), Some(p)) = (app.pads_play(), pads.slot_of(instance), &input) {
                p.gamepad_sensor(slot as u32, sensor == sdl::SDL_SENSOR_GYRO, data, us);
            }
        }
        sdl::SDL_JOYBATTERYUPDATED => {
            if let (Some(slot), Some(p), Some((percent, charging))) = (pads.slot_of(ev.i32(8)), &input, gamepads::battery_of(ev.i32(12))) {
                p.gamepad_battery(slot as u32, percent, charging);
            }
        }
        sdl::SDL_CONTROLLERBUTTONDOWN | sdl::SDL_CONTROLLERBUTTONUP | sdl::SDL_CONTROLLERAXISMOTION => {
            let (instance, which, value) = ev.pad();
            let Some(slot) = pads.slot_of(instance) else { return };
            let is_button = ev.kind() != sdl::SDL_CONTROLLERAXISMOTION;
            let down = ev.kind() == sdl::SDL_CONTROLLERBUTTONDOWN;
            // Clic du pavé tactile (SDL : 20) et touche du micro (15) : pas des touches de l'interface.
            if is_button && matches!(which, 15 | 20) {
                if let Some(p) = input.as_ref().filter(|_| app.pads_play() || !down) {
                    if which == 20 { p.gamepad_touch_click(slot as u32, down) } else { p.gamepad_mute(slot as u32, down) }
                }
                return;
            }
            pads.update(slot, is_button, which, down, value);
            if app.screen == Screen::Gamepads {
                *dirty = true;
            }
            let s = app.session.as_ref();
            // Un invité sans les manettes (KyberNow Share : spectateur, ou clavier et souris seuls) n'envoie aucune
            // touche de manette, donc la combinaison du menu ne se forme pas : Start, Select ou B l'ouvrent. En
            // manette-souris (clavier et souris donnés), B est le clic du milieu : Start et Select seulement.
            if in_game
                && is_button
                && down
                && let Some((true, mouse)) = s.and_then(|s| s.role().map(|r| (!r.pads(), s.pad_mouse)))
                && (matches!(which, 4 | 6) || (which == 1 && !mouse))
            {
                actions.extend(app.ask_menu());
                *dirty = true;
                return;
            }
            // Les quatre touches : l'avis qui les montre se remplit, et menu ouvert, elles le referment.
            if is_button && app.screen == Screen::Session {
                front.combo(which, down);
            }
            if in_game && s.is_some_and(|s| s.pad_mouse) {
                if let Some(p) = &input {
                    pads.mouse_input(p, slot, is_button, which, down, value);
                }
                // Le combo reste reconnu par le cœur : les boutons vont aussi au jeu.
                if is_button && let Some(p) = &input {
                    p.gamepad_button(slot as u32, pads::button(which), down);
                }
                return;
            }
            if in_game {
                if let Some(p) = &input {
                    if is_button {
                        if let Some(b) = pads::core_button(which) {
                            log::debug!("manettes : J{} {b:?} {} vers l'ordinateur", slot + 1, if down { "appuyé" } else { "relâché" });
                            p.gamepad_button(slot as u32, b, down);
                        }
                    } else if let Some(a) = pads::core_axis(which) {
                        p.gamepad_axis(slot as u32, a, value);
                    }
                }
                return;
            }
            // Hors jeu (menu ouvert, connexion) : les relâchements vont quand même
            // au suivi de la combinaison du cœur. Sans cela, les quatre touches
            // lâchées dans le menu qu'elles ont ouvert restaient « tenues » pour
            // lui, et un simple appui long sur L1 ou R1 en jeu le rouvrait.
            if is_button
                && !down
                && let Some(p) = &input
                && let Some(b) = pads::core_button(which)
            {
                p.combo().button(slot as u32, b, false);
            }
            // Hors jeu : la manette pilote l'app.
            // Et chez l'ordinateur : rien de ce qui était tenu à l'ouverture n'y reste enfoncé.
            if is_button
                && !down
                && app.session.as_ref().is_some_and(|s| s.held)
                && let Some(p) = &input
                && let Some(b) = pads::core_button(which)
            {
                p.gamepad_button(slot as u32, b, false);
            }
            if front.on && is_button && !down && which == 0 {
                actions.extend(front.released(app));
            }
            if let Some(n) = pads.nav(slot, is_button, which, down) {
                actions.extend(nav(app, front, n));
                *dirty = true;
            }
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_event(e: Event, app: &mut App, pads: &mut pads::Pads, live: &mut Option<Live>, video: &mut Video, actions: &mut Vec<Action>, pairing: &mut Vec<Arc<AtomicBool>>, tx: &Sender<Event>) {
    match e {
        Event::Woken { id, result } => match result {
            Ok((text, silent)) => app.wake_note = Some((id, text, silent)),
            Err(e) => {
                if app.waking.as_ref().is_some_and(|(w, _)| *w == id) {
                    app.waking = None;
                }
                app.toast(e);
            }
        },
        Event::Polled { id, polled } => {
            if app.polled(&id, polled) {
                app.store.save();
            }
            // « Partager » attendait cette réponse : le partage s'ouvre, ou le panneau dit pourquoi il ne le peut pas.
            actions.extend(app.share_known(&id));
        }
        Event::Station { id, op, result } => app.station_answer(&id, op, result),
        Event::StationChecked { id, station } => offer::checked(app, &id, station),
        Event::StationAway { id, found } => offer::looked(app, &id, found),
        Event::Reread { id, lent } => app.lend_reread(&id, lent),
        Event::Near(h) => actions.extend(near::heard(app, h)),
        Event::Titles { id } => titles::show(app, &id),
        Event::Title(text) => app.toast(text),
        Event::Preview { id, jpeg, image } => {
            // Ordinateur retiré pendant la sonde : son aperçu n'est pas recréé (WEBOS-17).
            if app.store.host(&id).is_none() {
                return;
            }
            let _ = std::fs::write(Store::image_path(&id), &jpeg);
            app.images.insert(id, image);
        }
        Event::LogUploading { attempt } => app.log_uploading(attempt),
        Event::LogSent { attempt, result } => actions.extend(app.log_sent(attempt, result)),
        Event::LogState { attempt, remote } => app.log_state(attempt, remote),
        Event::Account(e) => {
            if accounts::handle(e, app, actions) {
                accounts::sync(app);
            }
        }
        Event::Found(list) => {
            app.set_found(list);
            // Un ordinateur d'un compte annoncé sur le réseau (même empreinte d'Admin) y prend son adresse.
            accounts::locate(app);
            // Ajout par code en cours : l'ordinateur choisi vient de reparaître.
            if app.screen == Screen::Add
                && app.add.step == AddStep::Code
                && !app.add.code.is_empty()
                && !app.to_ask().is_empty()
            {
                actions.push(Action::StartPairing);
            }
        }
        Event::Probed { address, port, fingerprint } => app.probed(address, port, fingerprint),
        Event::PairAsked { address, code, cancel } => {
            if !cancel.load(Ordering::Relaxed) { app.pair_asked(&address, code) }
        }
        Event::PairCompare { address, port, fingerprint, cancel } => {
            if !cancel.load(Ordering::Relaxed) { app.pair_compare(address, port, fingerprint) }
        }
        Event::PairAccepted(host) => {
            // Un autre ordinateur a été demandé depuis : sa demande continue.
            if !app.asks_another(&host) {
                for c in pairing.drain(..) {
                    c.store(true, Ordering::Relaxed);
                }
            }
            app.pair_accepted(host);
        }
        Event::PairFailed(end) => app.pair_failed(end),
        Event::Status(st) => {
            let Some(s) = app.session.as_mut() else { return };
            if s.deaf_to(matches!(st, Status::Ending), matches!(st, Status::Ended { .. })) { return }
            let mut console_shown = false;
            s.restarted |= matches!(st, Status::StationRestarting);
            s.phase = match st {
                Status::Preparing => Phase::Preparing,
                // La Station redémarre (dernier recours) : « Connexion » en attendant de le montrer.
                Status::Connecting => Phase::Connecting,
                Status::StationRestarting => Phase::StationRestarting,
                Status::FirstImages => Phase::FirstImages,
                Status::Streaming => {
                    if s.phase != Phase::Streaming && app.screen == Screen::Session {
                        app.focus = crate::app::Target::Menu(crate::app::MenuItem::Resume);
                    }
                    // Une console ne le dit qu'avec sa première image ; un ordinateur, dès le lien établi (`Shared::shown`).
                    console_shown = s.ps.is_some();
                    s.streamed |= console_shown;
                    Phase::Streaming
                }
                Status::Reconnecting { attempt, max } => Phase::Reconnecting { attempt, max },
                Status::Ending => Phase::Ending,
                Status::Ended { error, .. } => {
                    if let Some(l) = live.as_ref()
                        && let Some(p) = l.handle.shared.current_input()
                    {
                        p.release_all();
                    }
                    // Par le relais, l'échec dit le nom de l'ordinateur (docs/link-ui.md, « Hors de chez vous ») : le
                    // texte vient de l'erreur typée du cœur (`Event::RelayError`), pas de celui d'Admin.
                    let relay = live.as_mut().and_then(|l| l.relay_error.take());
                    let error = session::relay_failure_text(relay.as_ref(), error, &s.name);
                    // Fermée faute d'activité : la page attend la personne et le dit, sans parler de panne.
                    let error = s.idle_end.as_ref().map(|e| e.text.clone()).or(error);
                    Phase::Ended { error }
                }
            };
            // Un autre appareil a pris la main, ou Admin y a mis fin : la page le dit. Prêté, l'accueil le dira à la place.
            if matches!(s.phase, Phase::Ended { error: None })
                && let Some(why) = app.ended_moved().or_else(|| app.ended_elsewhere())
                && let Some(s) = app.session.as_mut()
            {
                s.phase = Phase::Ended { error: Some(why) };
            }
            let Some(s) = app.session.as_mut() else { return };
            if let Phase::Ended { error: None } = s.phase {
                // Un emprunt rendu : « Vous avez rendu l'ordinateur. », en avis sur l'accueil qui revient.
                let said = s.borrow.as_ref().and_then(|b| b.end_text.clone());
                // L'hôte n'a plus la main : un prêt commence peut-être, l'accueil le dira.
                actions.extend(app.lend_after());
                // Fin voulue : retour direct à l'accueil.
                app.session = None;
                app.go(Screen::Home);
                if let Some(t) = said {
                    app.toast(t);
                }
            } else if let Phase::Ended { .. } = s.phase {
                // Un emprunt fini sans le prêt (réseau perdu) : « Revenir » d'abord.
                let come_back = s.borrow.as_ref().is_some_and(|b| !b.ended_by_lend);
                app.screen = Screen::Session;
                app.focus = if come_back { crate::app::Target::ComeBack } else { crate::app::Target::Back };
            }
            // L'image arrive : les manettes indisponibles sur l'ordinateur se disent, si une manette est branchée ; en
            // profil Auto, le bandeau « Autre réseau que celui du test » si le réseau n'est pas celui du test.
            if app.session.as_ref().is_some_and(|s| s.phase == Phase::Streaming) {
                app.pads_unavailable_notice(pads.slots().len());
                app.auto_banner_check();
            }
            if console_shown {
                app.first_image();
            }
            // Un ordinateur d'un compte KyberNow : la session de l'appareil fermée (le compte est oublié), ou un
            // ordinateur qui n'est plus au compte (il quitte l'accueil).
            if let Some((host, Phase::Ended { error: Some(e) })) = app.session.as_ref().map(|s| (s.host.clone(), s.phase.clone())) {
                actions.extend(accounts::session_failed(app, &host, &e));
            }
        }
        Event::Moved(to) => app.near_moved(&to),
        Event::Passage { failed } => app.near_passage(failed),
        Event::Mode(m) => {
            if let Some(l) = live.as_mut() {
                let refresh = if m.refresh > 0 { m.refresh } else { l.mode.2 };
                l.mode = (m.width, m.height, refresh);
                // Regarder : un autre écran relance l'image ; la coche suit l'écran que le cœur dit regardé.
                app.watch_display(l.handle.session.watch_display());
            }
        }
        Event::Computer { host, reply } => crate::crystal_settings::replied(app, &host, reply),
        Event::Idle(notice) => {
            if let Some(s) = app.session.as_mut() {
                // Le même avis redit garde son décompte du départ.
                let of = s.idle.as_ref().map_or(0, |i| i.of);
                s.idle = notice.map(|n| crate::app::IdleUi { of: of.max(n.of), ..n });
            }
        }
        Event::IdleEnd(end) => {
            if let Some(s) = app.session.as_mut() {
                s.idle_end = Some(end);
            }
        }
        Event::Second { latency_ms, fps, mbps, lost, codec, hdr, path, counts, aim, rtt_ms, measured } => {
            if let Some(l) = live.as_mut() {
                l.hdr |= hdr;
                if let Some(v) = latency_ms {
                    l.latencies.push(v);
                }
                if fps > 0.0 {
                    l.mbps.push(mbps);
                }
                // Regarder : l'écran regardé suit aussi le choix d'un autre spectateur du même partage.
                app.watch_display(l.handle.session.watch_display());
                if let Some(s) = app.session.as_mut() {
                    let now = Stats { latency_ms, fps, mbps, lost, mode: format!("{} × {}", l.mode.0, l.mode.1), codec, hdr, path, aim, rtt_ms, measured, ..Stats::default() };
                    s.stats = Some(now.after(s.stats.as_ref(), counts));
                }
            }
        }
        Event::Notice(n) => {
            if let Some(s) = app.session.as_mut() {
                s.notice = Some((n, Instant::now()));
            }
        }
        Event::EncoderCeiling(mbps) => {
            if app.encoder_ceiling(mbps) {
                log::info!("session : plafond de l'encodeur gardé pour l'ordinateur, {mbps} Mbit/s par écran");
                actions.push(Action::Save);
            }
        }
        Event::Pointer { position, hidden, shape } => {
            if let Some(l) = live.as_mut() {
                l.pointer = position;
                l.pointer_hidden = hidden;
            }
            if let Some((w, h, hx, hy, px)) = shape
                && w > 0
                && h > 0
            {
                unsafe {
                    if !video.cursor.is_null() {
                        sdl::SDL_DestroyTexture(video.cursor);
                    }
                    video.cursor = sdl::SDL_CreateTexture(video.renderer, sdl::SDL_PIXELFORMAT_ARGB8888, sdl::SDL_TEXTUREACCESS_STREAMING, w as i32, h as i32);
                    sdl::SDL_SetTextureBlendMode(video.cursor, sdl::SDL_BLENDMODE_BLEND);
                    sdl::SDL_UpdateTexture(video.cursor, std::ptr::null(), px.as_ptr() as *const _, (w * 4) as i32);
                }
                video.cursor_size = (w, h, hx, hy);
            }
        }
        // « Vibrations » coupées dans le menu : le jeu en demande, la manette ne bouge pas.
        Event::Rumble(_) if app.session.as_ref().is_some_and(|s| s.no_rumble) => {}
        Event::Rumble(r) => pads.rumble(r.id as usize, r.large_motor, r.small_motor, r.duration_ms),
        Event::PadEffect(pad, report) => pads.game_effect(pad as usize, &report),
        Event::Combo => actions.extend(app.ask_menu()),
        Event::InputReady => {
            if let Some(l) = live.as_ref()
                && let Some(p) = l.handle.shared.current_input()
            {
                if !pads.slots().is_empty() {
                    log::info!("manettes : {} annoncée(s) à l'ordinateur", pads.slots().len());
                }
                for slot in pads.slots() {
                    announce_pad(&p, pads, slot);
                }
            }
        }
        Event::GameFullscreen(g) => {
            if let Some(l) = live.as_mut() {
                l.game_fullscreen = g;
            }
        }
        Event::DecoderFailed(e) => {
            if let Some(s) = app.session.as_mut() {
                s.notice = Some((format!("{} ({e})", tr("Décodeur du téléviseur indisponible", "TV decoder unavailable")), Instant::now()));
            }
        }
        // KyberNow Share, invité : un ordinateur a pris le code. La session s'ouvre si la recherche est encore celle
        // de l'écran ; sinon (retour, autre recherche) l'invité repart de la Station tout de suite.
        Event::ShareJoined { attempt, result } => match result {
            Ok(found) if app.join_current(attempt) => {
                app.join.busy = false;
                app.join.waiting = false;
                connect_guest(app, live, tx, found, None);
            }
            Ok(found) => jobs::share_leave(found),
            // Prêt de l'ordinateur : le code est celui d'un prêt. L'app emprunte avec la sortie du téléviseur et le prénom
            // donné (« Préparation de l'ordinateur… »).
            Err(share::ShareError::Lend(c)) => {
                if app.join_lending(attempt) {
                    let c = *c;
                    let request = jobs::borrow_request(lend::LendCredentials::Code { code: c.code.clone() }, app.join.name.trim().to_string(), app.store.device_id.clone(), borrow_screen(app), (app.borrowed_hdr_on(""), app.store.app.hdr_luminance), app.tv.av1);
                    jobs::borrow(crate::app::BorrowSource::Code { attempt }, c.target, c.route, request, tx.clone());
                }
            }
            // Invitations : le code est celui d'une invitation. Le pilote garde le code (la Station, le chemin) ;
            // l'écran « Ajouter {ordinateur} » demande le mot de passe (docs/invitations.md).
            Err(share::ShareError::Invite(c)) => {
                if app.join_invited(attempt, &c.computer) {
                    jobs::invite_keep(*c);
                }
            }
            Err(e) => {
                log::info!("partage : {e}");
                app.join_failed(attempt, e.to_string());
            }
        },
        // Regarder : la session de qui regarde s'ouvre si la demande est encore celle de l'accueil ; sinon l'invité
        // repart. Un refus : le texte du cœur en avis (un compte fermé ou un ordinateur qui n'est plus au compte, comme
        // pour une session).
        Event::ShareWatched { host, result } => match result {
            Ok(found) if app.watch_answered(&host) => connect_guest(app, live, tx, found, Some(host)),
            Ok(found) => jobs::share_leave(found),
            Err(e) => {
                let text = e.text(kybernow_core::i18n::current());
                actions.extend(accounts::session_failed(app, &host, &text));
                app.watch_failed(&host, text);
            }
        },
        // Invitations : l'ordinateur est ajouté (gardé, choisi sur l'accueil), ou le refus va sous le champ.
        Event::InviteLooked { attempt, seen } => actions.extend(app.invitation_looked(attempt, seen)),
        Event::Invited { attempt, result } => match result {
            Ok(host) => actions.extend(app.invitation_added(attempt, host)),
            Err(e) => app.invitation_failed(attempt, e),
        },
        // Prêt de l'ordinateur, ami : « En attente de {hôte}… » ; un emprunt abandonné entre-temps retire sa demande.
        Event::BorrowPending { source, host } => {
            if app.borrow_current(&source) {
                app.borrow_pending(&source, &host);
            } else {
                jobs::borrow_cancel();
            }
        }
        // Le prêt est accordé : la session d'emprunt s'ouvre si l'emprunt est toujours celui de l'écran ; sinon
        // l'ordinateur est rendu tout de suite.
        Event::Borrowed { source, result } => match result {
            Ok(loan) if app.borrow_current(&source) => {
                app.borrow_done(&source);
                connect_borrower(app, live, tx, *loan, source);
            }
            Ok(loan) => jobs::borrow_leave(*loan),
            Err(e) => actions.extend(app.borrow_failed(&source, e)),
        },
        Event::LendStatus { id, live, refused } => app.borrowed_seen(&id, live, refused),
        Event::LoanOver(id) => app.loan_checked(&id),
        Event::AwayProbed { address, port, fingerprint } => app.away_probed(address, port, fingerprint),
        Event::SignedIn { attempt, answer } => actions.extend(app.signed_in(attempt, answer)),
        Event::FriendProbed { address, port, fingerprint } => app.friend_probed(address, port, fingerprint),
        Event::LendSeen { host, asked, view } => app.lend_seen(&host, asked, view),
        Event::FriendAdded(result) => match result {
            Ok(b) => {
                let (b, l, password) = *b;
                actions.extend(app.friend_added(b, l, password));
            }
            Err(e) => app.friend_failed(e),
        },
        Event::LendHost(result) => app.lend_reply(result),
        Event::LendHome { host, result } => app.lend_home_reply(&host, result),
        Event::Lend(view) => app.lend_changed(view),
        Event::Recording { state, notice } => app.recording_changed(state, notice),
        Event::RecordingReply(result) => app.recording_reply(result),
        Event::LendNotice { text, at } => app.lend_notice(text, at),
        Event::LendEnd(text) => {
            log::info!("prêt : fin de l'emprunt ({text})");
            app.lend_ended(text);
        }
        // La demande attend l'hôte : « En attente de l'accord de l'hôte… ». Une recherche abandonnée entre-temps
        // retire sa demande aussitôt.
        Event::SharePending { attempt } => {
            if app.join_current(attempt) {
                app.join_pending(attempt);
            } else {
                jobs::share_cancel();
            }
        }
        Event::ShareHost(result) => app.share_reply(result),
        Event::Guests(view) => app.share_guests(view),
        Event::ShareRole { role, previous } => {
            app.share_role_changed(role, previous);
            // Un rôle sans clavier ni souris rend la manette en souris.
            if !role.kbm() {
                pads.set_mouse(false);
            }
        }
        Event::ShareImage { label, notice } => app.share_image(label, notice),
        Event::ShareEnd(kind, text) => log::info!("partage : {kind} ({text})"),
        // Le chemin de la session : la tuile et la ligne « Chemin » le lisent ; la dernière session le garde.
        Event::Route(route) => {
            if let Some(l) = live.as_mut() {
                l.path = route.kind;
            }
            if let Some(s) = app.session.as_mut() {
                s.route = Some(route);
            }
        }
        Event::Direct(state) => {
            if let Some(s) = app.session.as_mut() {
                let said = state.text(kybernow_core::i18n::current(), &s.name);
                s.direct = Some((said, state != kybernow_core::direct::DirectState::NotAllowed));
            }
        }
        // La session finit faute de joindre l'ordinateur par le relais : gardé pour le texte de la fin, qui suit.
        Event::RelayError(e) => {
            log::info!("relais : {}", e.kind());
            if let Some(l) = live.as_mut() {
                l.relay_error = Some(e);
            }
        }
        Event::Ps(_) => {}
        Event::Auto(autotest::AutoEvent::Progress { attempt, steps }) => {
            app.auto_progress(attempt, steps);
        }
        Event::Auto(autotest::AutoEvent::Done { attempt, result }) => {
            app.auto_finished(attempt, result);
        }
        Event::NetName(name) => {
            log::info!("réseau : {}", name.as_deref().unwrap_or("inconnu"));
            app.net.name = name;
        }
        Event::Update(r) => {
            app.update = match r {
                Ok(Some(a)) => {
                    log::info!("mise à jour : version {} ({}) disponible, {}", a.version, a.channel.as_str(), a.page);
                    crate::app::UpdateState::Available { version: a.version, channel: a.channel.as_str().into(), page: a.page }
                }
                Ok(None) => {
                    log::info!("mise à jour : à jour ({})", app.version);
                    crate::app::UpdateState::UpToDate
                }
                Err(e) => {
                    log::warn!("mise à jour : {e}");
                    crate::app::UpdateState::Failed(e)
                }
            };
        }
    }
}

fn perform(a: Action, app: &mut App, pads: &mut pads::Pads, live: &mut Option<Live>, tx: &Sender<Event>, pairing: &mut Vec<Arc<AtomicBool>>, quit: &mut bool) {
    match a {
        Action::Save => app.store.save(),
        Action::Quit => *quit = true,
        Action::Ps(_) => {}
        Action::Language => {
            i18n::set_english(kybernow_ui::i18n::resolve(&app.store.app.language, &sdl::locale()));
            kybernow_core::i18n::set_current(if i18n::english() { kybernow_core::i18n::Lang::En } else { kybernow_core::i18n::Lang::Fr });
            // Les pastilles d'origine sont dans la langue de l'app.
            accounts::sync(app);
        }
        Action::AccountCode { attempt, relay } => accounts::sign_in_by_code(attempt, relay, app.device_name(), tx.clone()),
        Action::AccountCancel => accounts::cancel(),
        Action::AccountProbe { seq, relay } => accounts::probe(seq, relay, tx.clone()),
        Action::AccountRequestAccess { attempt, seq, relay } => accounts::request_access(attempt, seq, relay, tx.clone()),
        Action::AccountAccessStatus { attempt, seq, request } => accounts::access_status(attempt, seq, request, tx.clone()),
        Action::LogSend { attempt, relay, device } => log_send::send(attempt, relay, device, tx.clone()),
        Action::LogCheck { attempt, relay, id, owner } => log_send::check(attempt, relay, id, owner, tx.clone()),
        Action::LogDiscard { relay, id, owner } => log_send::discard(relay, id, owner),
        Action::AutoTest { host, attempt } => autotest::start(app, &host, attempt, tx.clone()),
        Action::AutoCancel => autotest::cancel(),
        Action::AccountSignOut(a) => accounts::sign_out(a),
        Action::AccountsRefresh => accounts::refresh(app, tx),
        Action::AccountsSync => {
            accounts::sync(app);
            app.store.save();
        }
        Action::CheckUpdate if cfg!(feature = "store") => {}
        // L'étoile d'un titre : gardée par l'ordinateur ou par cette télé (le cœur décide), hors du fil de l'interface.
        Action::Favourite { host, title, on } => {
            if let Some(h) = app.store.host(&host).cloned() {
                let tx = tx.clone();
                std::thread::spawn(move || {
                    titles::favourite(&accounts::console_of(&h), &h.id, &title, on);
                    let _ = tx.send(Event::Titles { id: h.id });
                });
            }
        }
        Action::CheckUpdate => {
            app.update = crate::app::UpdateState::Checking;
            jobs::check_update(app.store.app.beta, tx.clone());
        }
        Action::Connect { host, profile } => connect(app, live, tx, &host, profile, None),
        Action::CancelConnect | Action::Disconnect => {
            if let Some(l) = live.as_ref() {
                if let Some(p) = l.handle.shared.current_input() {
                    p.release_all();
                }
                l.handle.session.stop();
            }
            if let Some(s) = app.session.as_mut() {
                s.menu = false;
                s.quit = true;
                s.phase = Phase::Ending;
            }
        }
        // Définition, fréquence, image allégée : les réglages et l'écran de l'ordinateur, ensemble.
        Action::Light(on) => {
            if let (Some(l), Some((profile, h))) = (live.as_ref(), app.session.as_ref().and_then(|s| Some((s.profile, app.store.host(&s.host)?)))) {
                let (w, hh, fps) = app.session_mode(h);
                // « Alléger l'image » : 1080p à 60 Hz au plus, à la forme de la dalle.
                let mode = if on && hh > 1080 { (((w as u64 * 1080 / hh as u64) as u32) & !1, 1080, fps.min(60)) } else if on { (w, hh, fps.min(60)) } else { (w, hh, fps) };
                let settings = session::settings(h, profile, app.codec_for(h), mode, app.net.cap_mbps(), session::HdrAsk::of(app, Some(h)));
                l.handle.shared.set_wanted(&settings);
                l.handle.session.set_settings(settings);
                l.handle.session.set_mode(Mode { width: mode.0, height: mode.1, refresh: mode.2 });
            }
        }
        Action::Mute(on) => media::set_muted(on),
        Action::Stay => {
            if let Some(l) = live.as_ref() {
                l.handle.session.stay();
            }
            // L'avis s'en va tout de suite, sans attendre que la Station le dise.
            if let Some(s) = app.session.as_mut() {
                s.idle = None;
            }
        }
        Action::IdleWarned(n) => {
            if let Some(l) = live.as_ref() {
                l.handle.session.idle_warned(n);
            }
        }
        Action::Computer { host, ask } => {
            if let Some(h) = app.store.host(&host).cloned() {
                let away = app.live.get(&host).is_some_and(|l| l.online == Online::Away);
                computer::ask(h, away, ask, tx.clone());
            }
        }
        Action::SetProfile(p) => {
            if let (Some(l), Some(h)) = (live.as_ref(), app.session.as_ref().and_then(|s| app.store.host(&s.host))) {
                let mode = app.session_mode(h);
                let mode = if app.session.as_ref().is_some_and(|s| s.light) { (mode.0.min(1920), mode.1.min(1080), mode.2.min(60)) } else { mode };
                let codec = app.codec_for(h);
                let hdr = session::HdrAsk::of(app, Some(h));
                let settings = session::settings(h, p, codec, mode, app.net.cap_mbps(), hdr);
                l.handle.shared.set_wanted(&settings);
                l.handle.session.set_settings(settings);
            }
        }
        Action::Mire(m) => mires::show(m),
        Action::SetHdr(on) => {
            if let Some(l) = live.as_ref() {
                let screen = app.tv.hdr;
                session::set_hdr(&l.handle, session::HdrAsk { want: on, screen, decoder: app.tv.hdr_decoder, luminance: app.store.app.hdr_luminance });
            }
        }
        Action::RemoteMouse(_) => {
            if let Some(l) = live.as_ref() {
                l.handle.shared.pointer.resend_held();
            }
        }
        Action::PadMouse(on) => pads.set_mouse(on),
        Action::ReleaseAll => {
            if let Some(l) = live.as_ref()
                && let Some(p) = l.handle.shared.current_input()
            {
                p.release_all();
                for slot in pads.slots() {
                    p.gamepad_axes_rest(slot as u32);
                }
            }
        }
        Action::Direct(host, on) => {
            kybernow_core::playstation::remote::direct_changed(&host, on);
            if let Some(l) = live.as_ref()
                && !l.guest
                && app.session.as_ref().is_some_and(|s| s.host == host && !s.visitor())
            {
                l.handle.session.set_direct(on);
            }
        }
        // « Ctrl agit comme ⌘ » changé dans les réglages : la session de cet ordinateur le prend tout de suite.
        Action::ControlAsCommand(on) => {
            if let Some(l) = live.as_ref()
                && !l.guest
            {
                l.handle.shared.set_control_as_command(on);
            }
        }
        Action::Shortcut(keys) => {
            if let Some(l) = live.as_ref()
                && let Some(p) = l.handle.shared.current_input()
            {
                for k in &keys {
                    p.key(*k, true);
                }
                for k in keys.iter().rev() {
                    p.key(*k, false);
                }
            }
        }
        Action::StartPairing => {
            // Le code ne va qu'à l'ordinateur choisi, une fois.
            let target = app.to_ask().first().map(|f| jobs::Target { name: f.name.clone(), address: f.address.clone(), port: f.port, fingerprint: f.fingerprint.clone() });
            let Some(target) = target else {
                if app.add.asked.is_empty() {
                    app.add.message = Some(tr("Aucune Station trouvée pour l'instant : le code sera présenté dès qu'elle apparaît, ou ajoutez-la par adresse.", "No Station found yet: the code is shown as soon as one appears, or add it by address.").into());
                }
                return;
            };
            app.add.asked.push((target.name.clone(), target.address.clone()));
            let cancel = Arc::new(AtomicBool::new(false));
            jobs::pair(target, false, device_info(&app.store, &app.tv), cancel.clone(), tx.clone());
            pairing.push(cancel);
        }
        Action::PairAddress { address, port, fingerprint } => {
            let cancel = Arc::new(AtomicBool::new(false));
            app.add.asked.push((app.add.name.clone(), address.clone()));
            let t = jobs::Target { name: app.add.name.clone(), address, port, fingerprint: Some(fingerprint) };
            jobs::pair(t, true, device_info(&app.store, &app.tv), cancel.clone(), tx.clone());
            pairing.push(cancel);
        }
        Action::StopPairing => {
            for c in pairing.drain(..) {
                c.store(true, Ordering::Relaxed);
            }
        }
        Action::Probe { address, port } => jobs::probe(address, port, tx.clone()),
        // KyberNow Share, invité : le code part à la Station qui l'a créé, cherchée parmi celles du réseau
        // (celles de l'ajout) ; ce téléviseur se nomme comme pour Admin.
        Action::JoinCancel => jobs::share_cancel(),
        Action::JoinShare { code, name, quality } => {
            // Les Stations annoncées, et les ordinateurs du téléviseur en ligne, avec l'empreinte gardée : ils peuvent partager sans être annoncés
            // (Tailscale, WireGuard), et reçoivent le code quand aucun relais ne répond.
            let online = app.store.hosts.iter().filter(|h| app.live.get(&h.id).is_some_and(|l| l.online == Online::Online));
            let targets: Vec<JoinTarget> = app.found.iter().map(|f| JoinTarget::announced(f.address.clone(), f.port)).chain(online.map(|h| JoinTarget::known(h.address.clone(), h.port, h.fingerprint.clone()))).collect();
            // « Auto » : la sortie du téléviseur et ce que son décodeur suit ; la Station en tire l'image de l'invité (jamais
            // au-dessus de celle de l'hôte). Envoyé quel que soit le choix : le cœur le garde pour un passage à « Auto »
            // en cours de session (sans lui, « Auto » donnerait l'image de l'hôte).
            let auto = Some(session::auto_quality(&app.tv));
            let request = JoinRequest { code, name, device: app.store.device_id.clone(), app: "webos".into(), quality: session::core_quality(quality), auto, ..JoinRequest::default() };
            // Hors de chez soi : le relais public, et ceux des ordinateurs du téléviseur (sans doublon, `KYBERNOW_RELAY=off` : aucun).
            let relays = session::join_relays(app.store.hosts.iter().filter_map(|h| h.relay.as_ref().map(|r| r.server.as_str())));
            // Ouvert par un lien de partage (et le code tapé est toujours le sien) : sa seule Station, et son relais.
            let link = app.join.link.as_ref().filter(|l| l.code == request.code).map(|l| share::JoinLink {
                host: l.address.clone(),
                port: l.port,
                fingerprint: l.fingerprint.clone(),
                code: l.code.clone(),
                relay: l.relay.clone(),
                sid: l.sid.clone(),
            });
            jobs::share_join(targets, relays, link, request, session::guest_capabilities(app.tv.av1), app.join.attempt, tx.clone());
        }
        // KyberNow Share, invité : la « Qualité de l'image » changée en session ; la Station relance l'image de l'invité
        // seulement, la session n'a rien à relancer (l'image reçue revient par `Platform::on_share_image`).
        Action::ShareQuality(q) => {
            if let Some(l) = live.as_ref() {
                l.handle.session.set_share_quality(session::core_quality(q));
            }
        }
        // Regarder : le jeton d'accès du compte et sa route ; l'ordinateur sur le réseau quand la découverte l'y voit.
        // La « Qualité de l'image » est celle de la dernière fois, « Auto » d'après la sortie du téléviseur.
        Action::Watch { host } => {
            let (Some(h), Some((access, route))) = (app.store.host(&host).cloned(), accounts::watch_access(&host)) else {
                app.watch_failed(&host, tr("Cet ordinateur n'est plus sur votre compte.", "This computer is no longer on your account.").into());
                return;
            };
            let lan = (!h.address.is_empty() && h.port != 0).then(|| ShareTarget { host: h.address.clone(), port: h.port, fingerprint: h.fingerprint.clone() });
            let quality = crate::app::ShareQuality::parse(&app.store.app.share_quality);
            let request = share::WatchRequest { app: "webos".into(), display: None, quality: session::core_quality(quality), auto: Some(session::auto_quality(&app.tv)) };
            jobs::share_watch(host, access, lan, route, request, session::guest_capabilities(app.tv.av1), tx.clone());
        }
        Action::WatchScreen(display) => {
            if let Some(l) = live.as_ref() {
                l.handle.session.watch_screen(display);
            }
        }
        Action::Share(op) => {
            let host = live.as_ref().and_then(|_| app.session.as_ref()).and_then(|s| app.store.host(&s.host)).cloned();
            match host {
                Some(h) => jobs::share_host(h, op, tx.clone()),
                None => app.share_reply(Err(tr("L'ordinateur n'est plus dans la liste de ce téléviseur.", "The computer is no longer in this TV's list.").into())),
            }
        }
        // Prêt de l'ordinateur, ami : emprunter l'ordinateur emprunté (compte d'ami), sur le réseau.
        Action::Borrow { id, password } => {
            let Some(b) = app.store.borrowed(&id).cloned() else { return };
            let target = ShareTarget { host: b.address.clone(), port: b.port, fingerprint: b.fingerprint.clone() };
            let name = if app.store.app.share_name.trim().is_empty() { app.device_name() } else { app.store.app.share_name.trim().to_string() };
            let request = jobs::borrow_request(lend::LendCredentials::Account { login: b.login.clone(), password }, name, app.store.device_id.clone(), borrow_screen(app), (app.borrowed_hdr_on(&b.id), app.store.app.hdr_luminance), app.tv.av1);
            // Ajouté par un lien d'invitation avec relais : aussi hors de chez soi (le réseau d'abord).
            let route = jobs::borrowed_route(b.relay.as_deref(), b.sid.as_deref(), b.fingerprint.as_deref());
            jobs::borrow(app.borrow_source(), target, route, request, tx.clone());
        }
        Action::BorrowCancel => jobs::borrow_cancel(),
        Action::AwayProbe { address, port } => jobs::away_probe(address, port, tx.clone()),
        Action::SignIn { attempt, name, address, port, fingerprint, user, password } => jobs::sign_in(attempt, jobs::Target { name, address, port, fingerprint: Some(fingerprint) }, user, password, tx.clone()),
        Action::FriendProbe { address, port } => jobs::friend_probe(address, port, tx.clone()),
        Action::Near(a) => near::ask(a),
        Action::NearLook(on) => near::look(on),
        // Prise entre-temps : l'arrêter la finirait pour de bon.
        Action::NearGiveUp => if live.as_ref().is_some_and(|l| !l.handle.shared.taken.load(Ordering::Acquire)) { perform(Action::Disconnect, app, pads, live, tx, pairing, quit) },
        Action::NearRelease => if let Some(p) = live.as_ref().and_then(|l| l.handle.shared.current_input()) { p.release_all() },
        Action::OpenPassage { computer, opened } => {
            app.near.opened();
            let profile = app.store.host(&computer).map(|h| h.settings.profile);
            match (kybernow_ui::near_core::opened(&opened), profile) {
                (Some(o), Some(p)) if live.is_none() && app.session.is_none() && app.tv.decoder => connect(app, live, tx, &computer, p, Some(o)),
                // Une session vient de s'ouvrir ici : l'autre garde la sienne.
                (o, _) => if let Some(o) = o { near::ask(kybernow_ui::near::Ask::Call { computer, call: serde_json::json!({ "call": "stop", "ask": o.near }), then: kybernow_ui::near::Then::Nothing }) },
            }
        }
        Action::OpenDisplay { computer, right, opened } => {
            app.near.opened();
            match kybernow_ui::near_core::opened(&opened) {
                Some(o) if live.is_none() && app.session.is_none() => open_display(app, live, tx, &computer, right, o),
                // Une session vient de s'ouvrir ici : l'écran se retire tout de suite.
                o => if let Some(o) = o { near::ask(kybernow_ui::near::Ask::Call { computer, call: serde_json::json!({ "call": "stop", "ask": o.near }), then: kybernow_ui::near::Then::Nothing }) },
            }
        }
        Action::Reread(id) => {
            let away = app.live.get(&id).is_some_and(|l| l.online == Online::Away);
            if let Some(h) = app.store.host(&id).cloned() { jobs::reread(h, away, tx.clone()) }
        }
        Action::LoanCheck(id) => {
            if let Some(b) = app.store.borrowed(&id).cloned() && let Some(password) = app.lend_password(&b) {
                jobs::loan_check(b, password, tx.clone());
            }
        }
        Action::LendLook(id) => {
            if let Some(h) = app.store.host(&id).cloned() { jobs::lend_look(h, app.lend_asked, false, tx.clone()) }
        }
        Action::LendAfter { host, expected } => {
            if let Some(h) = app.store.host(&host).cloned() { jobs::lend_look(h, app.lend_asked, expected, tx.clone()) }
        }
        Action::ComeBack(source) => jobs::come_back(source, tx.clone()),
        Action::GiveBack => {
            if let Some(s) = app.session.as_mut() {
                s.quit = true;
            }
            if let Some(l) = live.as_ref() {
                if let Some(p) = l.handle.shared.current_input() {
                    p.release_all();
                }
                l.handle.session.give_back();
            }
        }
        Action::InviteLook { attempt, hosts } => jobs::invite_look(attempt, hosts, tx.clone()),
        Action::RedeemInvite { attempt, compared, password } => jobs::invite_redeem(attempt, compared, password, device_info(&app.store, &app.tv), tx.clone()),
        Action::FriendAdd { address, port, fingerprint, relay, sid, login, password, remember, editing } => jobs::friend_add(address, port, fingerprint, relay, sid, login, password, remember, editing, tx.clone()),
        Action::Lend(op) => {
            let host = live.as_ref().and_then(|_| app.session.as_ref()).and_then(|s| app.store.host(&s.host)).cloned();
            match host {
                Some(h) => jobs::lend_host(h, op, tx.clone()),
                None => app.lend_reply(Err(tr("L'ordinateur n'est plus dans la liste de ce téléviseur.", "The computer is no longer in this TV's list.").into())),
            }
        }
        Action::Recording(record) => {
            let host = live.as_ref().and_then(|_| app.session.as_ref()).and_then(|s| app.store.host(&s.host)).cloned();
            match host {
                Some(h) => jobs::recording(h, app.store.device_id.clone(), record, tx.clone()),
                None => app.recording_reply(Err(tr("L'ordinateur n'est plus dans la liste de ce téléviseur.", "The computer is no longer in this TV's list.").into())),
            }
        }
        Action::LendHome { host, op } => {
            if let Some(h) = app.store.host(&host).cloned() {
                jobs::lend_home(h, op, tx.clone());
            } else {
                app.lend_home_busy = false;
            }
        }
        Action::Poll(id) => {
            if let Some(h) = app.store.host(&id) {
                jobs::poll(h.clone(), !app.images.contains_key(&id), tx.clone());
            }
        }
        Action::Station { host, op, force } => {
            if let Some(h) = app.store.host(&host) {
                log::info!("station : {} demandé à {}{}", if op == StationOp::Restart { "redémarrage" } else { "mise à jour" }, h.name, if force { " (quand même)" } else { "" });
                jobs::station(h.clone(), op, force, app.live.get(&host).is_some_and(|l| l.online == Online::Away), app.store.device_id.clone(), tx.clone());
            }
        }
        // « Réveil de l'ordinateur… » sur l'accueil (`App::waking`), le temps que
        // la réponse arrive (`Event::Woken`).
        Action::Wake(id) => {
            let Some(h) = app.store.host(&id) else { return };
            jobs::wake(h.clone(), app.away_hosts(&id), tx.clone());
        }
        Action::Rumble { pad, low, high, triggers } => pads.test_rumble(pad, low, high, triggers),
    }
}

/// Le « ordinateur » d'une session d'invité : une enveloppe (nom, adresse de la Station qui partage, réglages par
/// défaut) que la session lit comme celle d'un ordinateur ; elle n'est jamais dans le magasin.
fn guest_host(found: &share::Found, title: &str) -> crate::model::Host {
    crate::model::Host {
        id: format!("share:{}", found.joined.guest),
        name: title.into(),
        address: found.target.host.clone(),
        port: found.target.port,
        fingerprint: found.target.fingerprint.clone(),
        user: String::new(),
        password: String::new(),
        os: None,
        gpu: None,
        av1: false,
        mac: None,
        wake: Vec::new(),
        relay: None,
        settings: crate::model::HostSettings::default(),
        last: None,
    }
}

/// Ouvre la session d'invité d'un partage (KyberNow Share) : l'écran du partage, l'image et le son de l'hôte,
/// arrivée en spectateur (l'hôte donne la suite). Sans décodeur, ou une session déjà là, l'invité repart de la
/// Station. Qui regarde (droit « Regarder » d'un compte, `joined.watch`) entre de même, titré « Regarder {nom} » (catalogue
/// du cœur), avec les écrans de l'ordinateur (`watched` : l'ordinateur de l'accueil regardé).
fn connect_guest(app: &mut App, live: &mut Option<Live>, tx: &Sender<Event>, found: share::Found, watched: Option<String>) {
    if live.is_some() {
        jobs::share_leave(found);
        return;
    }
    if !app.tv.decoder {
        app.toast(tr("Décodeur du téléviseur introuvable : webOS 5 (2020) au moins", "TV decoder not found: webOS 5 (2020) or later required"));
        jobs::share_leave(found);
        return;
    }
    let computer = found.joined.computer.trim().to_string();
    let lang = kybernow_core::i18n::current();
    let title = if found.joined.watch.is_some() { share::watch_title(lang, &computer) } else { crate::app::guest_title(&computer) };
    let h = guest_host(&found, &title);
    let d = found.joined.display;
    let mode = (d.width, d.height, d.refresh);
    let codec = app.codec_for(&h);
    let device = device_info(&app.store, &app.tv);
    let caps = session::guest_capabilities(app.tv.av1);
    let handle = session::start(None, &h, crate::model::Profile::Jeu, codec, mode, app.tv.refresh, app.net.cap_mbps(), device, Some((&found, caps)), None, None, app.tv.av1, session::HdrAsk::guest(app), tx.clone());
    let role = session::role_of(found.joined.role);
    let mut ui = match &found.joined.watch {
        // Regarder : les écrans de l'ordinateur (libellés du cœur), « Écran » si `menu()`, l'écran regardé.
        Some(w) => {
            let screens = w.screens.iter().map(|sc| (sc.id, sc.label(lang))).collect();
            let host = watched.unwrap_or_default();
            let watch = crate::app::WatchUi { host, screens, menu: w.menu(), display: if w.display != 0 { w.display } else { d.id } };
            let mut ui = SessionUi::watcher(&h.id, &computer, role, watch);
            ui.name = title.clone();
            ui
        }
        None => SessionUi::guest(&h.id, &computer, role),
    };
    // La « Qualité de l'image » demandée (« Rejoindre », ou celle retenue pour Regarder), et l'image que la Station dit
    // déjà (`on_share_image` la suit).
    if let Some(g) = ui.guest.as_mut() {
        g.quality = if g.watch.is_some() { crate::app::ShareQuality::parse(&app.store.app.share_quality) } else { app.join.quality };
        g.image = found.joined.image.as_ref().and_then(|i| i.label());
    }
    app.session = Some(ui);
    app.screen = Screen::Session;
    app.focus = crate::app::Target::CancelConnect;
    *live = Some(Live { handle, guest: true, pointer: None, pointer_hidden: true, started: Instant::now(), latencies: Vec::new(), mbps: Vec::new(), mode, remote: None, game_fullscreen: false, path: crate::app::PathKind::Direct, relay_error: None, hdr: false });
    log::info!("session d'invité : {title} ({} × {} à {} Hz)", mode.0, mode.1, mode.2);
}

/// La sortie du téléviseur pour un emprunt : la Station fait l'écran virtuel à sa taille (le plus grand mode que le
/// décodeur suit : la dalle, 60 Hz au plus).
fn borrow_screen(app: &App) -> (u32, u32, u32) {
    (app.tv.panel.0, app.tv.panel.1, app.tv.refresh.min(60))
}

/// Ouvre la session d'un ordinateur à soi. `passage` : celle d'un autre appareil vient ici (docs/envoyer.md).
fn connect(app: &mut App, live: &mut Option<Live>, tx: &Sender<Event>, host: &str, profile: crate::model::Profile, passage: Option<kybernow_core::near::Opened>) {
    if live.is_some() {
        return;
    }
    let Some(h) = app.store.host(host).cloned() else { return };
    if !app.tv.decoder {
        app.toast(tr("Décodeur du téléviseur introuvable : webOS 5 (2020) au moins", "TV decoder not found: webOS 5 (2020) or later required"));
        return;
    }
    let mode = app.session_mode(&h);
    let codec = app.codec_for(&h);
    let device = device_info(&app.store, &app.tv);
    let hdr = session::HdrAsk::of(app, Some(&h));
    // Le titre choisi (docs/titres.md), pris ici : il ne s'ouvrira pas une autre fois.
    let title = app.take_title(host).filter(|_| passage.is_none());
    let passing = passage.is_some();
    let handle = session::start(title, &h, profile, codec, mode, app.tv.refresh, app.net.cap_mbps(), device, None, None, passage, app.tv.av1, hdr, tx.clone());
    let mut ui = SessionUi::new(&h.id, &h.name, profile, h.settings.game_mode_hint);
    (ui.hdr, ui.passing) = (app.hdr_ui(&h), passing);
    // « Manette vue par les jeux » : le choix retenu ; `sync_pads` le redonne à chaque changement.
    ui.pads_seen = h.settings.pads_seen();
    handle.session.set_pad_view(kybernow_core::input::PadView::parse(ui.pads_seen).unwrap_or_default());
    if let Some(d) = app.live.get(&h.id).and_then(|l| l.dualsense) { handle.session.set_pad_station(d) }
    app.session = Some(ui);
    app.screen = Screen::Session;
    app.focus = crate::app::Target::CancelConnect;
    // « Partager » dans le menu sait ce que l'ordinateur permet : Admin est relu une fois la session partie.
    jobs::poll(h.clone(), false, tx.clone());
    *live = Some(Live {
        handle,
        guest: false,
        pointer: None,
        pointer_hidden: true,
        started: Instant::now(),
        latencies: Vec::new(),
        mbps: Vec::new(),
        mode,
        remote: None,
        game_fullscreen: false,
        path: crate::app::PathKind::Direct,
        relay_error: None,
        hdr: false,
    });
    log::info!("session : {} ({}, {} × {} à {} Hz, {codec}, HDR {})", h.name, profile.id(), mode.0, mode.1, mode.2, if hdr.want { "demandé" } else { "non" });
}

/// Ce téléviseur devient un écran de cet ordinateur (docs/ecran-en-plus.md) : l'image et le pointeur de la Magic Remote, sans
/// son, sans manette et sans rien garder.
fn open_display(app: &mut App, live: &mut Option<Live>, tx: &Sender<Event>, computer: &str, right: bool, o: kybernow_core::near::Opened) {
    let Some(h) = app.store.host(computer).cloned() else { return };
    let profile = crate::model::Profile::Jeu;
    let mode = (o.display.width, o.display.height, o.display.refresh);
    let (codec, device, hdr) = (app.codec_for(&h), device_info(&app.store, &app.tv), session::HdrAsk::guest(app));
    let handle = session::start(None, &h, profile, codec, mode, app.tv.refresh, app.net.cap_mbps(), device, None, None, Some(o), app.tv.av1, hdr, tx.clone());
    let mut ui = SessionUi::new(&h.id, &h.name, profile, false);
    (ui.near, ui.remote_mouse) = (Some(right), true);
    app.session = Some(ui);
    app.screen = Screen::Session;
    app.focus = crate::app::Target::CancelConnect;
    *live = Some(Live { handle, guest: true, pointer: None, pointer_hidden: true, started: Instant::now(), latencies: Vec::new(), mbps: Vec::new(), mode, remote: None, game_fullscreen: false, path: crate::app::PathKind::Direct, relay_error: None, hdr: false });
    log::info!("écran en plus : {} ({} × {} à {} Hz, {codec})", h.name, mode.0, mode.1, mode.2);
}

/// Ouvre la session d'emprunt d'un prêt accordé (prêt de l'ordinateur) : l'écran virtuel que la Station a fait à la
/// taille du téléviseur, sans réglages ni presse-papiers, comme un invité. Sans décodeur, ou une session déjà là,
/// l'ordinateur est rendu.
fn connect_borrower(app: &mut App, live: &mut Option<Live>, tx: &Sender<Event>, loan: lend::Loan, source: crate::app::BorrowSource) {
    if live.is_some() || !app.tv.decoder {
        if !app.tv.decoder {
            app.toast(tr("Décodeur du téléviseur introuvable : webOS 5 (2020) au moins", "TV decoder not found: webOS 5 (2020) or later required"));
        }
        jobs::borrow_leave(loan);
        return;
    }
    let key = match &source {
        crate::app::BorrowSource::Account { id, .. } => id.clone(),
        crate::app::BorrowSource::Code { .. } => format!("lend:{}", loan.borrowed.lend),
    };
    let title = crate::model::borrowed_title(loan.borrowed.host_name());
    let h = crate::model::Host {
        id: key.clone(),
        name: title.clone(),
        address: loan.target.host.clone(),
        port: loan.target.port,
        fingerprint: loan.target.fingerprint.clone(),
        user: String::new(),
        password: String::new(),
        os: None,
        gpu: None,
        av1: false,
        mac: None,
        wake: Vec::new(),
        relay: None,
        settings: crate::model::HostSettings::default(),
        last: None,
    };
    let d = loan.borrowed.display;
    let mode = (d.width, d.height, d.refresh);
    let codec = app.codec_for(&h);
    let device = device_info(&app.store, &app.tv);
    let hdr = session::HdrAsk { want: app.borrowed_hdr_on(&key), screen: app.tv.hdr, decoder: app.tv.hdr_decoder, luminance: app.store.app.hdr_luminance };
    let handle = session::start(None, &h, crate::model::Profile::Jeu, codec, mode, app.tv.refresh, app.net.cap_mbps(), device, None, Some(&loan), None, app.tv.av1, hdr, tx.clone());
    let b = crate::app::BorrowSessionUi::new(loan.borrowed.host_name(), &loan.borrowed.computer, loan.borrowed.until, source);
    let mut ui = SessionUi::borrower(&key, b);
    ui.hdr = app.borrowed_hdr_ui(&key);
    app.session = Some(ui);
    app.screen = Screen::Session;
    app.focus = crate::app::Target::CancelConnect;
    *live = Some(Live { handle, guest: true, pointer: None, pointer_hidden: true, started: Instant::now(), latencies: Vec::new(), mbps: Vec::new(), mode, remote: None, game_fullscreen: false, path: crate::app::PathKind::Direct, relay_error: None, hdr: false });
    log::info!("session d'emprunt : {title} ({} × {} à {} Hz)", mode.0, mode.1, mode.2);
}

/// Fin de session : la dernière session (au moins 3 s), pour Statistiques.
fn finish(app: &mut App, l: Live) {
    media::set_muted(false);
    // Un invité ne laisse rien : ni dernière session, ni aperçu, ni ordinateur ajouté.
    if l.guest {
        log::info!("session d'invité : {} s", l.started.elapsed().as_secs());
        if app.session.as_ref().is_some_and(|s| !matches!(s.phase, Phase::Ended { error: Some(_) })) {
            app.session = None;
            if app.screen == Screen::Session {
                app.go(Screen::Home);
            }
        }
        return;
    }
    let host = app.session.as_ref().map(|s| s.host.clone());
    if app.session.as_ref().is_some_and(|s| !matches!(s.phase, Phase::Ended { error: Some(_) })) {
        app.session = None;
        if app.screen == Screen::Session {
            app.go(Screen::Home);
        }
    }
    let mut lat = l.latencies.clone();
    lat.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let seconds = l.started.elapsed().as_secs();
    if let (Some(id), false, true) = (host, lat.is_empty(), seconds >= 3) {
        let median = lat[lat.len() / 2];
        let p95 = lat[((lat.len() as f64 * 0.95) as usize).min(lat.len() - 1)];
        let mbps = if l.mbps.is_empty() { 0.0 } else { l.mbps.iter().sum::<f64>() / l.mbps.len() as f64 };
        let codec = l.handle.shared.codec();
        let (width, height, refresh) = l.mode;
        if let Some(h) = app.store.host_mut(&id) {
            h.last = Some(LastSession {
                median,
                p95,
                seconds,
                // Lu par la 0.4.x.
                mode: format!("{width} × {height} · {codec}"),
                mbps,
                at: now_secs(),
                width,
                height,
                refresh,
                codec,
                route: l.path.as_str().into(),
                hdr: l.hdr,
            });
        }
        app.store.save();
        // L'aperçu sera repris d'Admin (l'image de la session est sur le plan vidéo).
        app.images.remove(&id);
    }
}
