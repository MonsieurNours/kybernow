//! Une session sur son propre fil : fenêtres Win32 (une par écran, cachées
//! jusqu'à la première image de leur flux), fil de l'image de chaque écran,
//! son, entrées et session du cœur. L'app (Tauri) ou la ligne de commande la
//! lancent et en reçoivent les nouvelles par `HostEvents`.
//!
//! Entrées et son viennent du cœur : une `InputPipeline` par démarrage de
//! l'image (pour les écrans pris), arrêtée avec elle ; un `AudioEngine` pour
//! la session, joué par WASAPI (`audio.rs`). Un seul appareil Direct3D pour
//! tous les écrans (`gpu.rs`).
//!
//! Plusieurs ordinateurs à la fois : une `SessionHost` par session, chacune
//! sur son fil, inscrite au registre des sessions du cœur (`focus.rs`), qui
//! coupe les entrées et le son de celles qui ne sont pas actives.

use crate::sync::Locked;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Instant;

use serde::Serialize;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use kybernow_core::audio::AudioStats;
use kybernow_core::input::{Clock, InputPipeline, InputPlatform, MonotonicClock, MouseMode, Options, Pasteboard, PenChoice, PadView, PenMode, PointerLayer};
use kybernow_core::kynput_rs::Pipeline;
use kybernow_core::latency::Second;
use kybernow_core::micro::MicState;
use kybernow_core::media::PacketHandler;
use kybernow_core::relay::{RelayError, RouteInfo};
use kybernow_core::screens::session_plan_for;
use kybernow_core::session::{Platform, Session, SessionParams, SessionRole, Status, StreamScreen};
use kybernow_core::share::{ShareEnd, ShareImage, ShareQuality, ShareRole, ShareState};
use kybernow_core::{Display, WindowHandle};

use crate::audio::{self, AudioOutput};
use crate::displays::Layout;
use crate::focus;
use crate::gpu::SessionGpu;
use crate::video::Link;
use crate::window::{self, App, Command, VideoSettings, WM_APP_COMMAND, WM_APP_MOUSE, WM_APP_STATUS};

/// Mesures de la seconde écoulée (barre de session).
#[derive(Debug, Clone, Serialize, Default)]
pub struct Stats {
    pub latency_ms: Option<f64>,
    pub fps: u64,
    /// Définition de l'écran principal.
    pub width: u32,
    pub height: u32,
    pub decoder: String,
    pub relative: bool,
    pub rtt_ms: Option<f64>,
    /// Son : tampon avant la carte son plus latence de la sortie (ms), et
    /// trous comblés dans la seconde ; `None` sans son ou sans mesure.
    pub audio_ms: Option<f64>,
    pub audio_gaps: Option<usize>,
    /// Écrans de la session (la barre les dit avec plusieurs).
    pub screens: usize,
    /// Trajet d'une image (docs/link-ui.md « Statistiques ») : capture,
    /// encodage, envoi, réseau, décodage, affichage, médianes de la seconde en
    /// ms ; `None` pour une étape sans mesure. Sans les mesures de l'ordinateur,
    /// le décodage et l'affichage sont ceux de ce PC.
    pub chain: [Option<f64>; 6],
    /// Un écran au moins de l'image est en HDR.
    pub hdr: bool,
    /// Fréquence de l'écran principal de la session (celle que la Station a
    /// appliquée) ; 0 tant qu'elle n'est pas connue.
    pub refresh: u32,
    /// Débit de l'image dans la seconde (Mbit/s).
    pub mbps: f64,
    /// Pertes de la seconde (panneau « Statistiques ») : images jamais
    /// montrées (avec les trous du flux), paquets perdus d'après Kyber, images
    /// clés redemandées.
    pub lost_frames: u32,
    pub lost_packets: u32,
    pub keyframes: u32,
    /// Part des images montrées dont la latence a été mesurée (0 à 100), et
    /// mesures écartées ; `None` sans image montrée.
    pub measured_pct: Option<u32>,
    pub rejected: u32,
    /// Son : voies de la session (0 : son coupé), tampon et sortie (ms).
    pub audio_channels: u16,
    pub audio_buffer_ms: Option<f64>,
    pub audio_output_ms: Option<f64>,
    /// PyroWave (docs/link-ui.md) : « Définition ramenée à {l} × {h} pour
    /// tenir dans {n} Mbit/s. », ligne des Statistiques, le texte du cœur
    /// (`Lowered::text` de `Second::lowered`, dans la langue de l'app).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lowered: Option<String>,
    /// « Débit visé » sous « Débit » (docs/link-ui.md, « Statistiques »),
    /// d'après `Second::target` du cœur ; `None` avant l'image, et pour un
    /// invité sur l'image de l'hôte.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<crate::target::TargetLine>,
    /// L'agrandissement de l'image : son aide, et s'il s'est coupé tout seul ;
    /// rien quand la carte ne sait pas le faire.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upscale: Option<kybernow_core::enlarge::View>,
}

/// Bilan d'une session terminée.
#[derive(Debug, Clone, Serialize, Default)]
pub struct Summary {
    pub error: Option<String>,
    pub median_ms: Option<f64>,
    pub p95_ms: Option<f64>,
    pub seconds: u64,
    /// Ce que l'accueil sait expliquer lui-même : `remote_off`, l'accès hors de chez vous est coupé dans Admin ;
    /// `share_stopped`, `share_removed`, la fin d'un partage pour un invité.
    pub cause: Option<&'static str>,
    /// Fermée faute d'activité (`IdleEnd::ui_json`) : ni une panne, ni l'hôte.
    pub idle: Option<serde_json::Value>,
    /// Dernière image de la session (JPEG), pour l'accueil.
    #[serde(skip)]
    pub last_image: Option<Vec<u8>>,
    /// Un écran au moins a été en HDR pendant la session.
    #[serde(skip)]
    pub hdr: bool,
    /// Fin demandée par l'utilisateur (« Se déconnecter », fenêtre fermée,
    /// Ctrl+Alt+Maj+D) : pas de notification de fin.
    pub requested: bool,
    /// Sa fenêtre s'était montrée (première image).
    #[serde(skip)]
    pub shown: bool,
    /// Une de ses fenêtres était au premier plan à sa fin.
    #[serde(skip)]
    pub was_front: bool,
    /// Le trajet moyen d'une image, étape par étape (ms), si l'ordinateur donne les siennes.
    #[serde(skip)]
    pub stages: Option<[f64; 6]>,
}

/// Ce que la session fait d'un écran de ce PC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Role {
    /// Il a un flux ; `session_primary` : c'est l'écran principal de la
    /// session ; `width`, `height` et `refresh` : l'écran de l'ordinateur qui
    /// lui répond.
    Stream { session_primary: bool, width: u32, height: u32, refresh: u32 },
    /// L'ordinateur n'a pas pu créer son écran : sa fenêtre garde le fond de
    /// la connexion avec une ligne.
    NotCreated,
    /// Pas pris par la session.
    Unused,
}

/// Un écran de ce PC, tel que la session le prend.
#[derive(Debug, Clone)]
pub struct ScreenState {
    /// Nom du périphérique (`\\.\DISPLAY2`).
    pub key: String,
    /// Cadre sur le bureau de Windows, en pixels.
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub role: Role,
}

/// Les écrans de ce PC et ce qu'en fait la session, à chaque démarrage de
/// l'image.
#[derive(Debug, Clone)]
pub struct ScreenSet {
    pub screens: Vec<ScreenState>,
}

pub trait HostEvents: Send + Sync {
    fn status(&self, _status: &Status) {}
    fn stats(&self, _stats: &Stats) {}
    /// La fenêtre de session de l'écran principal vient de se montrer
    /// (première image) ; `foreground` : elle a obtenu le premier plan.
    fn visible(&self, _foreground: bool) {}
    /// La première image de l'écran principal est prête. Vrai : l'accueil entre d'abord dans la dernière image, la
    /// fenêtre attend voilée (`Command::Reveal`, ou 1,4 s).
    fn picture(&self) -> bool {
        false
    }
    /// À la fin, l'accueil reprend la dernière image : la fenêtre de l'écran principal l'attend (`App::dismiss`).
    fn keeps_image(&self) -> bool {
        false
    }
    /// La fenêtre gardée sous une question (`App::hold`) a été fermée ou réduite : l'accueil revient.
    fn unanswered(&self) {}
    /// Toutes les fenêtres de la session sont parties.
    fn gone(&self) {}
    /// Les écrans de la session : à chaque démarrage de l'image (fenêtres
    /// ouvertes, fermées, écrans que l'ordinateur n'a pas pu créer).
    fn screens(&self, _set: &ScreenSet) {}
    /// La fenêtre d'un écran vient de montrer l'image de son flux (la
    /// première fois, ou après une reprise de la connexion en session) :
    /// le fond de la connexion de cet écran s'efface.
    fn screen_visible(&self, _key: &str) {}
    /// Le pointeur est resté 0,25 s contre le bord haut d'une fenêtre de la
    /// session, dans la zone de la barre (app au premier plan, souris du
    /// bureau) : la barre de session s'ouvre sur cet écran.
    fn top_edge(&self, _hwnd: isize) {}
    /// Un clic sur le « Bouton flottant » de la fenêtre `hwnd` (docs/link-ui.md,
    /// « Bouton flottant ») : la barre de session s'ouvre centrée sur lui,
    /// juste dessous (au-dessus dans la moitié basse de l'image), sans sortir
    /// de l'image. `button` et `image` : en pixels de l'écran.
    fn menu_button(&self, _hwnd: isize, _button: crate::floating::Rect, _image: crate::floating::Rect) {}
    /// Le « Bouton flottant » a été glissé : sa place (fractions de l'image,
    /// `floating::fraction`) est à garder pour cet ordinateur sur ce PC.
    fn menu_button_moved(&self, _at: [f32; 2]) {}
    /// Un clic sur l'image pendant que la barre ouverte par le « Bouton
    /// flottant » est là : elle se referme.
    fn dismiss_bar(&self) {}
    /// Ctrl+Alt+Maj+B : la barre s'ouvre ou se ferme ; Ctrl+Alt+Maj+O : ses écrans et les autres ordinateurs.
    fn toggle_bar(&self, _hwnd: isize) {}
    fn computers(&self, _hwnd: isize) {}
    /// « Vous êtes toujours là ? » : à montrer, puis à confirmer (`SessionHost::idle_warned`) ; rien : à enlever.
    fn idle(&self, _notice: Option<&kybernow_core::idle::IdleNotice>) {}
    /// « Comme la fenêtre » : ce que le cœur propose, demande ou annonce (docs/ecran-fenetre.md).
    fn follow(&self, _notice: &kybernow_core::session::FollowNotice) {}
    /// L1 + R1 + Start + Select : la barre s'ouvre, conduite à la manette, ou se referme.
    fn pad_combo(&self, _hwnd: isize) {}
    /// Une touche de la manette qui pilote la barre.
    fn pad_key(&self, _key: kybernow_core::input::PadKey) {}
    /// L'écran de la session a changé d'échelle : ses témoins et son bouton se redessinent.
    fn rescaled(&self) {}
    /// Une fenêtre de la session vient de passer au premier plan.
    fn front(&self) {}
    /// Écran en plus : un geste sur l'image, et pourquoi l'ordinateur y a mis fin.
    fn stirred(&self, _hwnd: isize) {}
    /// Écran en plus : sa fenêtre est réduite, plus personne ne le regarde.
    fn hidden(&self) {}
    fn display_end(&self, _end: kybernow_core::near::End) {}
    /// La session d'un autre appareil vient ici : où elle en est (docs/envoyer.md).
    fn passage(&self, _step: &kybernow_core::passage::Step) {}
    /// La session continue sur cet appareil ; elle finit ensuite, sans échec.
    fn continues(&self, _to: &str) {}
    /// La fenêtre `_hwnd` a bougé ou changé de taille : la page de la barre la suit.
    fn moved(&self, _hwnd: isize) {}
    /// Ctrl+Alt+Maj+S sur une fenêtre de la session : la barre et son panneau
    /// « Statistiques » s'ouvrent sur cet écran, ou se referment.
    fn statistics(&self, _hwnd: isize) {}
    /// Ctrl+Alt+Maj+/ sur une fenêtre de la session : la liste des raccourcis
    /// s'ouvre sur l'image de cet écran, ou se referme.
    fn shortcuts(&self, _hwnd: isize) {}
    /// « Afficher » (ou Ctrl+Alt+Maj+O) alors que sa fenêtre n'est pas encore
    /// montrée : la session se connecte, sa fenêtre de connexion passe devant.
    fn connexion_front(&self) {}
    /// Tout est arrêté, fenêtres fermées, console prévenue.
    fn ended(&self, _summary: &Summary) {}
    /// KyberNow Share, session d'hôte : le partage ouvert et ses invités, tels
    /// que le dit le signe de vie d'Admin ; `None` : pas de partage.
    fn guests(&self, _share: Option<&ShareState>) {}
    /// KyberNow Share, session d'invité : son rôle au départ (`previous`
    /// nul), puis à chaque changement par l'hôte. Les droits du clavier et de
    /// la souris de la fenêtre sont déjà à jour.
    fn share_role(&self, _role: ShareRole, _previous: Option<ShareRole>) {}
    /// KyberNow Share, session d'invité : c'est le partage qui la finit
    /// (arrêté, retiré, format illisible), avec son texte.
    fn share_end(&self, _end: &ShareEnd, _text: &str) {}
    /// KyberNow Share, session d'invité : l'image qu'il reçoit, au départ
    /// (`previous` nul) puis à chaque changement (signe de vie, « Qualité de
    /// l'image » changée) ; `notice` : l'avis bref, dans la langue de l'app
    /// (« Image allégée pour suivre. »), quand il y en a un.
    fn share_image(&self, _image: &ShareImage, _previous: Option<&ShareImage>, _notice: Option<&str>) {}
    /// Par où passe la session (docs/relais.md) : au départ, puis quand le chemin
    /// change (par le relais : repli TCP, allers-retours, toutes les 5 s au plus).
    fn route(&self, _route: &RouteInfo) {}
    /// Prêt de l'ordinateur, session d'emprunt : le préavis de 2 minutes, une
    /// fois (`text` : celui du cœur, « {hôte} reprend l'ordinateur dans 2 min :
    /// sauvegardez votre partie. »).
    fn lend_notice(&self, _notice: &kybernow_core::lend::LendNotice, _text: &str) {}
    /// Session d'emprunt : le prêt finit la session, juste avant sa fin
    /// (`text` vide quand l'ami a rendu l'ordinateur).
    fn lend_end(&self, _end: kybernow_core::lend::LendEnd, _text: &str) {}
    /// Session d'hôte : la vue du prêt de l'ordinateur (signe de vie), quand
    /// elle change ; `None` : rien à dire.
    fn lend(&self, _lend: Option<&kybernow_core::lend::LendView>) {}
    /// Un avis bref du cœur, dans la langue de l'app (« L'ordinateur n'a pas
    /// pu passer en HDR : image en SDR. », une fois par session).
    fn notice(&self, _text: &str) {}
    /// Où en est le titre choisi à l'accueil (docs/titres.md).
    fn title(&self, _progress: &kybernow_core::titles::Progress) {}
    /// Caméra de ce PC (docs/webcam.md) : l'ordinateur la propose pour cette
    /// image, ou plus ; la puce « Caméra » de la barre apparaît ou disparaît.
    fn camera_offer(&self, _offered: bool) {}
    /// Ctrl+Alt+Maj+C : la caméra s'allume ou s'éteint.
    fn toggle_camera(&self) {}
    /// PyroWave (docs/debit-automatique.md) : le réseau sature depuis 5 s
    /// d'affilée (avis `PyroWaveStrained` du cœur, une fois par session,
    /// hôte seulement) : bandeau « Le réseau sature » avec « Passer en HEVC ».
    fn pyrowave_strained(&self) {}
    /// L'image a été refusée au départ et la session a dû redescendre à
    /// `mbps` (Mbit/s par écran, avis `EncoderCeiling` du cœur) : le plafond
    /// de l'encodeur à garder pour cet ordinateur. Rien à l'écran.
    fn encoder_ceiling(&self, _mbps: u32) {}
    /// Enregistrement de la session (docs/link-ui.md « Enregistrement de la
    /// session ») : l'état quand il change (jamais pour le temps qui passe),
    /// l'avis bref du cœur tel quel, et pour un invité le nom de l'ordinateur.
    /// Une Station qui n'enregistre pas ne le dit jamais.
    fn recording(&self, _state: &kybernow_core::recording::RecordingState, _notice: Option<&str>, _computer: Option<&str>) {}
    /// Ctrl+Alt+Maj+R sur une fenêtre de la session : l'enregistrement se
    /// lance ou s'arrête (hôte seulement).
    fn record_shortcut(&self) {}
    /// Micro (docs/micro.md) : son état, à chaque changement (`Platform::on_microphone`) ;
    /// la capture de ce PC suit déjà.
    fn microphone(&self, _state: MicState) {}
    /// Windows refuse l'accès au micro (confidentialité) : le micro est déjà
    /// coupé pour la session ; l'app le garde coupé et montre l'avis.
    fn microphone_denied(&self) {}
    /// Ctrl+Alt+Maj+V sur une fenêtre de la session : « Micro » allumé ou coupé.
    fn toggle_microphone(&self) {}
    /// Connexion directe hors de chez soi (docs/connexion-directe.md) : son état, à chaque changement ;
    /// jamais sur le réseau de l'ordinateur, ni face à une Station d'avant.
    fn direct(&self, _state: kybernow_core::direct::DirectState) {}
    /// L'avis du changement de chemin, texte du cœur, une fois par session chacun.
    fn direct_notice(&self, _text: &str) {}
    /// Ctrl+Alt+Maj+P sur une fenêtre de la session : « Stylet » bascule entre
    /// « Pression » et « Souris » (docs/link-ui.md, « Stylet »).
    fn toggle_pen(&self) {}
}

/// L'agrandissement au départ d'une session : le choix de la personne, le
/// profil, la netteté, et les profils où ce PC n'a pas suivi (`ui::cuts`).
pub struct UpscaleStart {
    pub choice: Option<bool>,
    pub profile: String,
    pub sharpness: u8,
    pub cuts: Arc<kybernow_core::enlarge::Cuts>,
}

pub struct HostOptions {
    /// Ce PC est un écran en plus d'un autre ordinateur (docs/ecran-en-plus.md).
    pub as_display: bool,
    pub vsync: bool,
    pub hardware: bool,
    pub fullscreen: bool,
    /// Souris forcée (`Some(true)` : jeux) ; `None` : automatique.
    pub mouse: Option<bool>,
    /// Taille de la zone cliente de la fenêtre (session à un écran, hors plein écran).
    pub window_size: (i32, i32),
    /// Où poser la fenêtre (coin haut gauche du cadre) ; sinon centrée sur
    /// « Cet écran ». Plusieurs ordinateurs : la fenêtre d'une session
    /// suivante, là où sa connexion s'est montrée.
    pub at: Option<(i32, i32)>,
    /// Mesures dans le titre de la fenêtre (ligne de commande, qui n'a pas de
    /// barre de session) ; sinon « {nom} · KyberNow Link ».
    pub title_stats: bool,
    /// Les écrans de ce PC et ce qui décide de leur nombre : ce que le cœur
    /// reçoit (`Session::start_with_screens`), et de nouveau quand les écrans
    /// changent en session. Son « Cet écran » (`Layout::this_screen`) est
    /// celui du lancement, relevé avant que l'accueil passe sur l'écran
    /// principal : la session le garde (profil Jeu choisi en session).
    pub layout: Layout,
    /// « Ctrl agit comme ⌘ » au départ (face à une Station Mac,
    /// `keymap::control_as_command`) ; ensuite [`SessionHost::set_control_as_command`].
    pub control_as_command: bool,
    /// « Mode immersif » au départ (`fullscreen`, `always`, `never`) ; ensuite [`SessionHost::set_immersive`].
    pub immersive: String,
    /// « Menu de session » au départ (`bar`, `button`) ; ensuite [`SessionHost::set_menu`].
    pub menu: String,
    /// Place gardée du « Bouton flottant » pour cet ordinateur (fractions de
    /// l'image) ; `None` : en haut à gauche.
    pub button_at: Option<[f32; 2]>,
    /// « Micro » au départ (choix retenu pour l'ordinateur, coupé par défaut) ;
    /// ensuite [`SessionHost::set_microphone`].
    pub microphone: bool,
    /// « Stylet » au départ (choix retenu pour l'ordinateur, « Pression » par
    /// défaut) ; ensuite [`SessionHost::set_pen_mode`].
    pub pen: PenMode,
    /// « Manette vue par les jeux » au départ ; ensuite [`SessionHost::set_pad_view`].
    pub pad_view: PadView,
    /// « Comme la fenêtre » : l'ordinateur prend la taille de la fenêtre ; ensuite [`SessionHost::follow_window`].
    pub follow_window: bool,
    /// Agrandissement au départ ; ensuite [`SessionHost::set_upscale`]. `None`
    /// (invité, ami, ligne de commande) : éteint.
    pub upscale: Option<UpscaleStart>,
}

pub struct SessionHost {
    /// Identifiant de la session dans l'app (fenêtres, barre).
    id: u64,
    control: Arc<AtomicIsize>,
    /// Ses fenêtres, une fois créées sur son fil.
    app: Arc<OnceLock<Arc<App>>>,
    /// L'app a demandé la fin : lu par `run` quand le cœur part, pour une fin
    /// demandée avant que les fenêtres existent (sinon elle serait perdue).
    end_asked: Arc<Mutex<bool>>,
}

impl SessionHost {
    pub fn start(host_name: String, params: SessionParams, opts: HostOptions, events: Arc<dyn HostEvents>) -> std::io::Result<Self> {
        Self::start_as(window::new_app_id(), host_name, params, opts, events)
    }

    /// [`Self::start`] avec son identifiant (`window::new_app_id`), pris
    /// avant : ce qui suit la session (sa fenêtre de connexion, sa fin) la
    /// désigne par lui, jamais par son ordinateur seul.
    ///
    /// Le fil refusé (mémoire, limite de fils) rend l'erreur au lieu de
    /// paniquer : l'appelant tient le verrou des sessions, qu'une panique
    /// empoisonnerait pour toute l'app.
    pub fn start_as(id: u64, host_name: String, params: SessionParams, opts: HostOptions, events: Arc<dyn HostEvents>) -> std::io::Result<Self> {
        let control = Arc::new(AtomicIsize::new(0));
        let app = Arc::new(OnceLock::new());
        let end_asked = Arc::new(Mutex::new(false));
        let (c, a, e) = (control.clone(), app.clone(), end_asked.clone());
        std::thread::Builder::new()
            .name("kybernow-window".into())
            .spawn(move || run(id, host_name, params, opts, events, c, a, e))?;
        Ok(Self { id, control, app, end_asked })
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    fn app(&self) -> Option<&Arc<App>> {
        self.app.get()
    }

    /// Un ordre à la fenêtre de contrôle de cette session, et à elle seule
    /// (le fil de ses fenêtres le prend) ; rien quand elle est fermée.
    fn post(&self, c: Command, arg: isize) {
        let h = self.control.load(Ordering::Relaxed);
        if h == 0 {
            if matches!(c, Command::Disconnect) {
                log::info!("session n°{} : ordre de fin ignoré, ses fenêtres sont déjà fermées", self.id);
            }
            return;
        }
        unsafe {
            let _ = PostMessageW(Some(HWND(h as *mut _)), WM_APP_COMMAND, WPARAM(c as usize), LPARAM(arg));
        }
    }

    /// De quoi laisser partir la dernière fenêtre, même une fois la session retirée de l'app.
    /// La personne est prévenue que la session va se fermer.
    pub fn idle_warned(&self, id: u64) {
        if let Some(s) = self.app().and_then(|a| a.core()) {
            s.idle_warned(id);
        }
    }

    /// Elle est là : « Rester », ou un geste dans la barre, que les entrées de la session ne voient pas.
    pub fn stay(&self) {
        if let Some(s) = self.app().and_then(|a| a.core()) {
            s.stay();
        }
    }

    pub fn window_app(&self) -> Option<Arc<App>> {
        self.app().cloned()
    }

    pub fn command(&self, c: Command) {
        match c {
            Command::Disconnect => self.end("ordre de l'app"),
            _ => self.post(c, 0),
        }
    }

    /// Fin demandée par l'app (« Annuler », « Se déconnecter », « Quitter »),
    /// à cette session seule : le cœur la reçoit tout de suite, depuis le fil
    /// qui la demande, même si celui des fenêtres est occupé ; avant que les
    /// fenêtres existent, elle est gardée et transmise au départ du cœur.
    pub fn end(&self, why: &str) {
        let app = {
            let mut asked = self.end_asked.locked();
            *asked = true;
            self.app().cloned()
        };
        match app {
            Some(app) => window::user_close(&app, why),
            None => log::info!("session n°{} : fin demandée ({why}) avant ses fenêtres, transmise à leur création", self.id),
        }
    }

    /// Ses fenêtres ferment tout de suite, sans attendre la fin du cœur (une
    /// session que l'app abandonne parce qu'elle ne finit pas).
    pub fn close_windows(&self) {
        match self.app() {
            Some(a) => a.vanish(),
            None => self.post(Command::Close, 0),
        }
    }

    /// Le clavier va à cette fenêtre de session (celle où la barre s'ouvre ;
    /// 0 : la dernière active). « Afficher » : sa fenêtre passe devant.
    pub fn focus(&self, hwnd: isize) {
        self.post(Command::Focus, hwnd);
    }

    /// La fenêtre de session où la barre s'ouvre quand l'app la demande sans
    /// geste : celle de cette session où est le pointeur, sinon sa dernière active.
    pub fn bar_window(&self) -> isize {
        self.app().map_or(0, |a| a.bar_window())
    }

    /// Le « Mode immersif » de la session (`fullscreen`, `always`, `never`) ;
    /// `None` avant ses fenêtres.
    pub fn immersive(&self) -> Option<&'static str> {
        self.app().map(|a| a.immersive())
    }

    /// La fenêtre de son écran principal (0 avant sa création).
    pub fn primary_window(&self) -> isize {
        self.app().map_or(0, |a| a.primary_hwnd() as isize)
    }

    /// Un titre choisi à l'accueil pendant la session (docs/titres.md).
    pub fn open_title(&self, id: &str) {
        if let Some(s) = self.app().and_then(|a| a.session.get()) {
            s.open_title(id);
        }
    }

    /// Plein écran (menu de l'icône : « Plein écran » coché).
    pub fn fullscreen_now(&self) -> bool {
        self.app().is_some_and(|a| a.fullscreen_now())
    }

    /// Écrans de la session (flux en cours).
    pub fn stream_count(&self) -> usize {
        self.app().map_or(0, |a| a.stream_count())
    }

    /// Un autre profil en session : le format qu'il demande, puis ses réglages.
    pub fn set_settings(&self, settings: kybernow_core::profile::StreamSettings) -> bool {
        let Some(app) = self.app() else { return false };
        app.set_codec(settings.codec.fourcc());
        match app.current_session() {
            Some(s) => {
                s.set_settings(settings);
                true
            }
            None => false,
        }
    }

    fn session(&self) -> Option<Arc<Session>> {
        self.app().and_then(|a| a.current_session())
    }

    /// Définition, images par seconde ou « Écrans » changés en session : l'ordinateur refait son écran.
    pub fn set_shape(&self, spec: crate::displays::Spec, mode: kybernow_core::console::Mode) -> bool {
        let (Some(app), Some(s)) = (self.app(), self.session()) else { return false };
        s.set_screens(app.set_spec(spec));
        s.set_mode(mode);
        true
    }

    /// « Comme la fenêtre » choisi ou quitté pendant la session.
    pub fn follow_window(&self, on: bool) -> bool {
        let (Some(app), Some(s)) = (self.app(), self.session()) else { return false };
        app.follow_window(&s, on);
        true
    }

    /// La taille de l'image dans sa fenêtre ; rien en plein écran.
    pub fn windowed_size(&self) -> Option<(u32, u32)> {
        self.app().and_then(|a| a.windowed_size())
    }

    /// « Adapter l'écran », ou la réponse à la question.
    pub fn follow_answer(&self, yes: bool) -> bool {
        self.session().map(|s| s.follow_answer(yes)).is_some()
    }

    /// Le mode demandé à l'ordinateur, pour cette session.
    pub fn set_mode(&self, mode: kybernow_core::console::Mode) -> bool {
        self.session().map(|s| s.set_mode(mode)).is_some()
    }

    /// « Couper le son ici ».
    pub fn silence(&self, on: bool) -> bool {
        self.session().map(|s| s.set_silent(on)).is_some()
    }

    pub fn silenced(&self) -> bool {
        self.session().is_some_and(|s| s.is_silent())
    }

    /// Les écrans de l'ordinateur (identifiant, largeur, hauteur), et celui montré.
    pub fn displays(&self) -> Vec<(u32, u32, u32)> {
        self.app().map(|a| a.host_displays()).unwrap_or_default()
    }

    pub fn display(&self) -> Option<u32> {
        self.app().and_then(|a| a.primary_window()).map(|w| w.display()).filter(|id| *id != 0)
    }

    pub fn pick_display(&self, id: u32) -> bool {
        self.session().map(|s| s.pick_display(id)).is_some()
    }

    /// La caméra de ce PC vers l'ordinateur de la session (docs/webcam.md) ;
    /// `None` tant que la session n'est pas là.
    pub fn camera_link(&self) -> Option<Arc<kybernow_core::camera::CameraLink>> {
        self.app().and_then(|a| a.current_session()).map(|s| s.camera())
    }

    /// « HDR » coché ou non en session (barre, menu de l'icône, réglages) :
    /// le cœur passe les écrans en HDR ou en SDR et relance l'image. Faux
    /// quand la session n'est pas encore là.
    pub fn set_hdr(&self, on: bool) -> bool {
        match self.app().and_then(|a| a.current_session()) {
            Some(s) => {
                s.set_hdr(on);
                true
            }
            None => false,
        }
    }

    /// Un écran de la session au moins est HDR (la puce de la barre se montre).
    pub fn screen_hdr(&self) -> bool {
        self.app().is_some_and(|a| a.any_hdr_screen())
    }

    /// KyberNow Share, session d'invité : une autre « Qualité de l'image » ;
    /// Kyber relance l'image de l'invité seulement, la session n'a rien à
    /// relancer (l'image reçue revient par `HostEvents::share_image`). Faux
    /// quand la session n'est pas encore là.
    pub fn set_share_quality(&self, quality: ShareQuality) -> bool {
        match self.app().and_then(|a| a.current_session()) {
            Some(s) => {
                s.set_share_quality(quality);
                true
            }
            None => false,
        }
    }

    /// Regarder : « Écran » de la barre (`WatchScreen::id`). Faux quand la
    /// session n'est pas encore là.
    pub fn watch_screen(&self, display: u32) -> bool {
        match self.app().and_then(|a| a.current_session()) {
            Some(s) => {
                s.watch_screen(display);
                true
            }
            None => false,
        }
    }

    /// Regarder : l'écran regardé maintenant (`None` hors d'une session de qui regarde).
    pub fn watch_display(&self) -> Option<u32> {
        self.app().and_then(|a| a.current_session()).and_then(|s| s.watch_display())
    }

    /// Prêt de l'ordinateur, session d'emprunt : « Rendre l'ordinateur » (après
    /// sa confirmation) ; le prêt finit pour de bon, puis la session. Faux quand
    /// la session n'est pas encore là.
    pub fn give_back(&self) -> bool {
        match self.app().and_then(|a| a.current_session()) {
            Some(s) => {
                s.give_back();
                true
            }
            None => false,
        }
    }

    /// « Connexion directe » allumée ou éteinte en session (statistiques, réglages) :
    /// l'image ne s'arrête pas, `HostEvents::direct` dit la suite. Faux quand la
    /// session n'est pas encore là.
    pub fn set_direct(&self, on: bool) -> bool {
        match self.app().and_then(|a| a.current_session()) {
            Some(s) => {
                s.set_direct(on);
                true
            }
            None => false,
        }
    }

    /// « Micro » allumé ou coupé en session (barre, Ctrl+Alt+Maj+V, réglages) :
    /// rien ne se relance, le cœur dit le nouvel état (`HostEvents::microphone`).
    /// Faux quand la session n'est pas encore là.
    pub fn set_microphone(&self, on: bool) -> bool {
        match self.app().and_then(|a| a.current_session()) {
            Some(s) => {
                s.set_microphone(on);
                true
            }
            None => false,
        }
    }

    /// « Stylet : Pression / Souris » changé en session (barre, Ctrl+Alt+Maj+P,
    /// réglages) : le cœur l'applique à la chaîne d'entrées en cours (le stylet
    /// près de la surface est levé en passant en « Souris ») et à chaque
    /// nouvelle. Faux quand la session n'est pas encore là.
    pub fn set_pen_mode(&self, mode: PenMode) -> bool {
        match self.app().and_then(|a| a.current_session()) {
            Some(s) => {
                s.set_pen_mode(mode);
                true
            }
            None => false,
        }
    }

    /// Agrandissement : les réglages de l'ordinateur, tout de suite sur l'image en place.
    pub fn set_upscale(&self, choice: Option<bool>, profile: &str, sharpness: u8) {
        if let Some(a) = self.app() {
            a.link.enlarge.set(choice, profile, sharpness, crate::pc::on_battery());
        }
    }

    /// Coupé tout seul, la personne le rallume.
    pub fn upscale_again(&self) {
        if let Some(a) = self.app() {
            a.link.enlarge.again();
        }
    }

    /// « Manette vue par les jeux » : les manettes branchées se reconnectent un instant.
    pub fn set_pad_view(&self, view: PadView) {
        if let Some(s) = self.app().and_then(|a| a.current_session()) {
            log::info!("manette vue par les jeux : {}", view.key());
            s.set_pad_view(view);
        }
    }

    /// Ce que les jeux voient de chaque manette, et ce qui marche ainsi (`PadChoice::ui_json`).
    pub fn pad_choice(&self) -> Option<serde_json::Value> {
        self.app().and_then(|a| a.current_session()).map(|s| s.pad_choice().ui_json())
    }

    /// Le choix « Stylet » de la session (`None` : pas encore là).
    pub fn pen_mode(&self) -> Option<PenMode> {
        self.app().and_then(|a| a.current_session()).map(|s| s.pen_mode())
    }

    /// La ligne « Stylet » du menu « Souris » de la barre (`PenChoice` du
    /// cœur : un stylet a servi ou ce PC en a un, et l'ordinateur le reçoit).
    pub fn pen_choice(&self) -> Option<PenChoice> {
        self.app().and_then(|a| a.current_session()).map(|s| s.pen_choice(window::device_has_pen()))
    }

    /// Son inscription au registre des sessions du cœur.
    fn focus_id(&self) -> Option<kybernow_core::focus::FocusId> {
        self.app().and_then(|a| a.focus_id())
    }

    /// « Garder le son » (plusieurs ordinateurs).
    pub fn keep_sound(&self) -> bool {
        self.focus_id().is_some_and(focus::keep_sound)
    }

    /// « Ctrl agit comme ⌘ » changé dans les réglages pendant la session.
    pub fn set_control_as_command(&self, on: bool) {
        if let Some(a) = self.app() {
            a.set_control_as_command(on);
        }
    }

    /// « Mode immersif » changé dans les réglages pendant la session : tout de suite.
    pub fn set_immersive(&self, mode: &str) {
        if let Some(a) = self.app() {
            a.set_immersive(mode);
        }
    }

    /// « Menu de session » changé dans les réglages pendant la session : tout de suite.
    pub fn set_menu(&self, mode: &str) {
        if let Some(a) = self.app() {
            a.set_menu(mode);
        }
    }

    pub fn set_keep_sound(&self, on: bool) {
        if let Some(id) = self.focus_id() {
            focus::set_keep_sound(id, on);
        }
    }

    /// C'est la session active (registre du cœur).
    pub fn is_active(&self) -> bool {
        self.focus_id().is_some_and(|id| focus::active() == Some(id))
    }

    /// Sa fenêtre de connexion passe au premier plan : elle devient la session
    /// active du registre, comme quand une de ses fenêtres passe devant.
    pub fn activate(&self) {
        if let Some(id) = self.focus_id() {
            focus::activate(id);
        }
    }
}

/// Rappels du module d'entrées. Les manettes sont lues, et leurs vibrations jouées, par le lecteur du cœur
/// (`kybernow_core::gamepads`) ; ici, leur combinaison et ce qu'elles font pendant qu'elles pilotent la barre.
struct WinInputs(Weak<App>);

impl InputPlatform for WinInputs {
    fn combo_formed(&self, _pad: kybernow_core::input::PadId) {
        if let Some(app) = self.0.upgrade() {
            app.pad_combo();
        }
    }

    fn navigate(&self, key: kybernow_core::input::PadKey) {
        if let Some(app) = self.0.upgrade() {
            app.pad_key(key);
        }
    }

    fn pad_sound(&self, wanted: bool) {
        if wanted { crate::ps_haptics::retain() } else { crate::ps_haptics::release() }
    }
}

/// Une chaîne d'entrées remplacée ou finie : plus rien n'en part (FlushKeys,
/// pertes au journal) et kynput arrête ses gestionnaires.
fn retire(input: Option<Arc<InputPipeline>>) {
    if let Some(old) = input {
        old.stop();
        old.shutdown();
    }
}

struct WinPlatform {
    app: Arc<App>,
    audio: Option<Arc<AudioOutput>>,
    /// Dernières mesures du son (le moteur en fait une par seconde, pas
    /// forcément calée sur celles de la latence).
    audio_stats: Mutex<Option<AudioStats>>,
    last_frames: Mutex<u64>,
    /// Fréquence de l'écran principal de la session (`on_screens`).
    refresh: AtomicU32,
    /// Les écrans de ce PC des flux, dans l'ordre du cœur (`on_screens`) :
    /// celui de `on_hdr`.
    stream_order: Mutex<Vec<usize>>,
    /// Voies du son demandées (0 : son coupé dans les réglages).
    audio_channels: u16,
    events: Arc<dyn HostEvents>,
    session: Mutex<Option<Arc<Session>>>,
    /// Presse-papiers partagé (réglage de l'ordinateur).
    clipboard: bool,
    /// Par le relais : pourquoi la session a fini quand l'ordinateur n'est pas
    /// joignable hors de chez soi (accès coupé dans Admin, éteint ou en veille,
    /// relais muet), tel que le cœur le dit juste avant la fin.
    relay_error: Mutex<Option<RelayError>>,
    /// La session s'est fermée faute d'activité : ce qu'en dit la page de fin.
    idle_end: Mutex<Option<kybernow_core::idle::IdleEnd>>,
    /// Comment le partage a fini, pour un invité.
    share_end: Mutex<Option<&'static str>>,
    /// Les secondes qui ont mesuré tout le trajet d'une image : leur nombre et la somme de chaque étape (ms).
    stages: Mutex<(u32, [f64; 6])>,
    /// La capture du micro de ce PC, tant que le cœur la demande (`on_microphone`).
    mic: Mutex<Option<crate::micro::Capture>>,
    /// La session à qui le fil du micro donne ses échantillons (posée juste
    /// après `Session::start`).
    mic_session: Arc<Mutex<Option<Weak<Session>>>>,
}

impl WinPlatform {
    /// Capte tant que l'état le demande (allumé, en attente ou pris), sinon arrête.
    fn follow_microphone(&self, state: MicState) {
        let mut capture = self.mic.locked();
        if !state.capturing() {
            if capture.take().is_some() {
                log::info!("micro : capture arrêtée ({state:?})");
            }
            return;
        }
        if capture.is_some() {
            return;
        }
        let slot = self.mic_session.clone();
        let sink: crate::micro::Sink = Arc::new(move |samples: &[f32], rate: u32| {
            let session = slot.locked().as_ref().and_then(Weak::upgrade);
            if let Some(s) = session {
                s.push_microphone(samples, rate);
            }
        });
        let (slot, events) = (self.mic_session.clone(), self.events.clone());
        let denied = Box::new(move || {
            if let Some(s) = slot.locked().as_ref().and_then(Weak::upgrade) {
                s.set_microphone(false);
            }
            events.microphone_denied();
        });
        log::info!("micro : capture ({state:?})");
        *capture = Some(crate::micro::Capture::start(sink, denied));
    }
}

impl Platform for WinPlatform {
    fn window_handle(&self) -> WindowHandle {
        WindowHandle::Win32(self.app.primary_hwnd())
    }
    fn video_handler(&self) -> Arc<dyn PacketHandler> {
        self.app.primary_video()
    }
    fn audio_handler(&self) -> Option<Arc<dyn PacketHandler>> {
        self.audio.as_ref().map(|a| a.engine().clone() as Arc<dyn PacketHandler>)
    }
    /// Un fil de l'image par écran : celui de la fenêtre de cet écran.
    fn screen_video_handler(&self, screen: usize) -> Arc<dyn PacketHandler> {
        self.app.video_for(screen)
    }
    /// Les écrans pris par la session : les fenêtres se mettent en place (le
    /// cœur attend), avant que `screen_video_handler` soit demandé.
    fn on_screens(&self, screens: &[StreamScreen], not_created: &[usize]) {
        if let Some(main) = screens.iter().find(|s| s.primary).or_else(|| screens.first()) {
            self.refresh.store(main.refresh, Ordering::Relaxed);
        }
        *self.stream_order.locked() = screens.iter().map(|s| s.screen).collect();
        self.app.screens_changed(screens, not_created);
    }
    /// HDR (docs/hdr.md) : les écrans dont l'image part en HDR. Le rendu suit
    /// l'image elle-même (étiquetée PQ) ; ceci sert aux images sans étiquette.
    fn on_hdr(&self, hdr: &[bool]) {
        let order = self.stream_order.locked().clone();
        log::info!("HDR des écrans de la session : {hdr:?}");
        self.app.set_stream_hdr(&order, hdr);
    }
    /// Chaîne d'entrées neuve pour les écrans pris (donnés juste avant par
    /// `on_display` et `on_screens`) ; celle d'avant s'arrête. Le cœur la
    /// retrouve lui-même (état actif de la session, manettes de son lecteur).
    fn input_pipeline(&self) -> Pipeline {
        let (display_id, host_size) = self.app.primary_display();
        // Le pointeur de l'écran principal ; chaque autre écran a le sien
        // (le pointeur de l'ordinateur n'est dessiné que dans la fenêtre de son écran).
        let pointer = self.app.primary_pointer().unwrap_or_else(|| Arc::new(PointerLayer::new(self.app.clock.clone(), false)));
        let input = InputPipeline::new(
            Options {
                display_id,
                host_size,
                // Presse-papiers : le pont du cœur sur celui de Windows, un par
                // chaîne (kynput.dll du client construite sans le sien).
                clipboard: self.clipboard.then(|| Arc::new(crate::pasteboard::WinPasteboard) as Arc<dyn Pasteboard>),
                // Manettes : le lecteur du cœur (kynput.dll sans le sien).
                gamepads_from_app: false,
            },
            pointer,
            Arc::new(WinInputs(Arc::downgrade(&self.app))),
            self.app.clock.clone(),
        );
        input.set_screens(self.app.targets());
        input.set_control_as_command(self.app.control_as_command());
        input.assume_reversed_wheel();
        // La combinaison L1 + R1 + Start + Select, et la manette prise par la barre.
        input.install_gamepad_gate();
        if let Err(e) = input.spawn_driver() {
            log::error!("entrées : fil des réessais refusé ({e})");
        }
        let kynput = input.kynput();
        retire(self.app.attach_input(input));
        kynput
    }
    fn on_stream_started(&self) {
        if let Some(input) = self.app.input() {
            input.start_clipboard();
        }
    }
    fn on_stream_stopped(&self) {
        retire(self.app.detach_input());
        self.app.stream_stopped();
    }
    fn on_input_connected(&self) {
        if let Some(input) = self.app.input() {
            input.network_connected();
        }
    }
    fn on_near_end(&self, end: kybernow_core::near::End) {
        self.events.display_end(end);
    }
    fn on_passage(&self, step: &kybernow_core::passage::Step) {
        self.events.passage(step);
    }
    fn on_moved(&self, moved: &kybernow_core::near::Moved) {
        self.events.continues(&moved.to.label());
    }
    fn on_status(&self, status: &Status) {
        if let Status::Ended { error: Some(e), .. } = status {
            *self.app.error.locked() = Some(e.clone());
        }
        // Surveillance de la première image, à chaque (re)démarrage du flux.
        match status {
            Status::Streaming => self.app.windows().iter().for_each(|w| w.shared.arm_watch()),
            Status::Reconnecting { .. } | Status::StationRestarting | Status::Ending | Status::Ended { .. } => {
                self.app.windows().iter().for_each(|w| w.shared.disarm_watch())
            }
            _ => {}
        }
        *self.app.status.locked() = Some(status.clone());
        self.app.post(WM_APP_STATUS);
        self.events.status(status);
    }
    fn on_display(&self, display: &Display) {
        let size = (display.width as u32, display.height as u32);
        // L'écran principal pour les entrées ; les fenêtres reçoivent leurs
        // écrans par `on_screens`, juste après.
        self.app.set_primary_display(display.id, size);
    }
    fn on_displays(&self, displays: &[Display]) {
        self.app.set_host_displays(displays.iter().map(|d| (d.id, d.width as u32, d.height as u32)).collect());
    }

    fn on_second(&self, second: &Second) {
        let ms = second.latency_ms;
        let primary = self.app.primary_window();
        let frames = primary.as_ref().map_or(0, |w| w.shared.frames.load(Ordering::Relaxed));
        let fps = {
            let mut last = self.last_frames.locked();
            // L'écran principal peut changer (écran débranché) : le compte repart.
            let fps = frames.saturating_sub(*last);
            *last = frames;
            fps
        };
        *self.app.fps.locked() = fps;
        *self.app.latency.locked() = ms;
        self.app.post(WM_APP_STATUS);
        let (_, (width, height)) = self.app.primary_display();
        let rtt_ms = self.session.locked().as_ref().and_then(|s| s.latency().rtt_ms());
        let audio = {
            let mut last = self.audio_stats.locked();
            if let Some(s) = self.audio.as_ref().and_then(|a| a.engine().take_stats()) {
                *last = Some(s);
            }
            *last
        };
        // Les temps de ce PC, toujours relevés (la seconde suivante repart de zéro).
        let (decode, display) = self.app.link.local_second();
        let chain = match second.chain {
            Some(c) => {
                let all = c.all();
                let mut sum = self.stages.locked();
                sum.0 += 1;
                sum.1.iter_mut().zip(all).for_each(|(s, v)| *s += v);
                all.map(Some)
            }
            None => [None, None, None, None, decode, display],
        };
        self.events.stats(&Stats {
            latency_ms: ms,
            fps,
            width,
            height,
            decoder: primary.map(|w| w.shared.decoder.locked().clone()).unwrap_or_default(),
            relative: self.app.relative(),
            rtt_ms,
            audio_ms: audio.map(|a| a.buffer_ms + a.output_ms),
            audio_gaps: audio.map(|a| a.gaps),
            screens: self.app.stream_count(),
            chain,
            hdr: second.hdr,
            refresh: self.refresh.load(Ordering::Relaxed),
            mbps: second.bytes as f64 * 8.0 / 1_000_000.0,
            lost_frames: second.lost_frames + second.holes,
            lost_packets: second.lost_packets,
            keyframes: second.keyframe_requests,
            measured_pct: (second.displayed > 0).then(|| (second.measured as f64 * 100.0 / second.displayed as f64).round() as u32),
            rejected: second.rejected,
            audio_channels: audio.map_or(self.audio_channels, |a| a.channels as u16),
            audio_buffer_ms: audio.map(|a| a.buffer_ms),
            audio_output_ms: audio.map(|a| a.output_ms),
            lowered: second.lowered.map(|l| l.text(crate::i18n::lang())),
            target: second.target.as_ref().map(|t| crate::target::TargetLine::new(t, crate::i18n::lang())),
            upscale: self.app.link.enlarge.view(crate::i18n::lang(), self.app.windowed_size().is_some()),
        });
    }
    fn on_notice(&self, notice: &kybernow_core::session::Notice) {
        match notice {
            kybernow_core::session::Notice::HdrRefused => {
                log::warn!("HDR : refusé par l'ordinateur, image en SDR");
                self.events.notice(&kybernow_core::profile::hdr_refused_text(crate::i18n::lang()));
            }
            // PyroWave : « Définition ramenée à {l} × {h} pour tenir dans {n} Mbit/s. »
            kybernow_core::session::Notice::ResolutionLowered { lowered: Some(l) } => {
                log::info!("PyroWave : définition ramenée à {}×{} ({} Mbit/s)", l.width, l.height, l.mbps);
                self.events.notice(&l.text(crate::i18n::lang()));
            }
            kybernow_core::session::Notice::PyroWaveStrained => {
                log::warn!("PyroWave : le réseau sature, « Passer en HEVC » proposé");
                self.events.pyrowave_strained();
            }
            kybernow_core::session::Notice::EncoderCeiling { mbps } => {
                log::warn!("encodeur : image refusée au départ, plafond de {mbps} Mbit/s par écran");
                self.events.encoder_ceiling(*mbps);
            }
            _ => {}
        }
    }
    fn on_title(&self, progress: &kybernow_core::titles::Progress) {
        self.events.title(progress);
    }
    /// PyroWave ne s'ouvre pas sur ce PC (`Session::pyrowave_failed`, dit par
    /// le fil de l'image) : l'image repart dans le format de repli pour cette
    /// session ; l'avis bref de link-ui, une fois (« Image en HEVC : PyroWave
    /// n'a pas pu démarrer sur cet appareil. »). La barre et les Statistiques
    /// disent le format reçu.
    fn on_pyrowave_fallback(&self, codec: kybernow_core::profile::Codec, text: &str) {
        log::warn!("PyroWave : pas de décodeur sur ce PC, image en {}", codec.label());
        self.events.notice(text);
    }
    fn on_stream_lost(&self, text: &str) {
        self.events.notice(text);
    }
    /// Micro (docs/micro.md) : la capture suit l'état, puis l'app (barre, avis).
    fn on_microphone(&self, state: MicState) {
        self.follow_microphone(state);
        self.events.microphone(state);
    }
    fn on_game_fullscreen(&self, game: bool) {
        self.app.game.store(game, Ordering::Relaxed);
        self.app.post(WM_APP_MOUSE);
    }
    // KyberNow Share (docs/kybernow-share.md).
    fn on_guests(&self, share: Option<&ShareState>) {
        self.events.guests(share);
    }
    /// Le clavier et la souris de ce PC ne partent que pour un invité à qui
    /// l'hôte les a donnés (un droit à part des manettes, avec ou sans elles) ;
    /// le cœur filtre de son côté (`InputRights`), la fenêtre laisse en plus
    /// ses raccourcis à ce PC.
    fn on_share_role(&self, role: ShareRole, previous: Option<ShareRole>) {
        self.app.set_keyboard_mouse(crate::sharing::has_keyboard_mouse(role));
        self.events.share_role(role, previous);
    }
    fn on_share_end(&self, end: &ShareEnd, text: &str) {
        *self.share_end.locked() = match end {
            ShareEnd::Stopped => Some("share_stopped"),
            ShareEnd::Removed => Some("share_removed"),
            _ => None,
        };
        self.events.share_end(end, text);
    }
    // Sessions inactives (docs/sessions-inactives.md) : l'avis, puis la fin avec sa raison.
    fn warns_idle(&self) -> bool {
        true
    }
    fn on_idle(&self, notice: Option<&kybernow_core::idle::IdleNotice>) {
        self.events.idle(notice);
    }
    fn on_follow(&self, notice: &kybernow_core::session::FollowNotice) {
        self.events.follow(notice);
    }
    fn on_idle_end(&self, end: &kybernow_core::idle::IdleEnd) {
        *self.idle_end.locked() = Some(end.clone());
    }
    fn on_share_image(&self, image: &ShareImage, previous: Option<&ShareImage>, notice: Option<&str>) {
        self.events.share_image(image, previous, notice);
    }
    fn on_route(&self, route: &RouteInfo) {
        self.events.route(route);
    }
    fn on_direct(&self, state: kybernow_core::direct::DirectState) {
        self.events.direct(state);
    }
    fn on_direct_notice(&self, text: &str) {
        self.events.direct_notice(text);
    }
    // Caméra de ce PC (docs/webcam.md) : demandée à l'ordinateur s'il y a une webcam.
    fn sends_camera(&self) -> bool {
        crate::camera::available()
    }
    fn on_camera_offer(&self, offered: bool) {
        self.events.camera_offer(offered);
    }
    // Prêt de l'ordinateur (docs/pret.md).
    fn on_lend_notice(&self, notice: &kybernow_core::lend::LendNotice, text: &str) {
        self.events.lend_notice(notice, text);
    }
    fn on_lend_end(&self, end: kybernow_core::lend::LendEnd, text: &str) {
        self.events.lend_end(end, text);
    }
    fn on_lend(&self, lend: Option<&kybernow_core::lend::LendView>) {
        self.events.lend(lend);
    }
    // Enregistrement de la session (docs/enregistrement.md).
    fn on_recording(&self, state: &kybernow_core::recording::RecordingState, notice: Option<&str>, computer: Option<&str>) {
        self.events.recording(state, notice, computer);
    }
    /// Par le relais, la session finit parce que l'ordinateur n'est pas joignable
    /// hors de chez soi : l'erreur typée, juste avant la fin. C'est elle qui choisit
    /// le texte (docs/link-ui.md, « Hors de chez vous »), jamais le texte d'Admin.
    fn on_relay_error(&self, error: &RelayError, _text: &str) {
        log::info!("relais : {}", error.kind());
        *self.relay_error.locked() = Some(error.clone());
    }
}

fn run(
    id: u64,
    host_name: String,
    params: SessionParams,
    opts: HostOptions,
    events: Arc<dyn HostEvents>,
    control_out: Arc<AtomicIsize>,
    app_out: Arc<OnceLock<Arc<App>>>,
    end_asked: Arc<Mutex<bool>>,
) {
    let started = Instant::now();
    let fail = |events: &Arc<dyn HostEvents>, e: String| {
        log::error!("{e}");
        events.ended(&Summary { error: Some(e), ..Default::default() });
    };

    let gpu = match SessionGpu::new() {
        Ok(g) => g,
        Err(e) => return fail(&events, format!("Direct3D 11 : {e}")),
    };
    let link = Arc::new(Link::default());
    if let Some(u) = &opts.upscale {
        link.enlarge.remember(u.cuts.clone());
        link.enlarge.set(u.choice, &u.profile, u.sharpness, crate::pc::on_battery());
        let events = events.clone();
        link.enlarge.on_cut(move || events.notice(&kybernow_core::upscale::State::cut_notice(crate::i18n::lang())));
    }
    let clock: Arc<dyn Clock> = Arc::new(MonotonicClock::new());
    let screens = opts.layout.screens();
    let layout = opts.layout.clone();
    // L'ordinateur dont on dit l'échec par le relais (« {nom} n'est pas joignable… ») : celui du
    // partage pour un invité (`host_name` est alors « Invité sur … »), celui du prêt pour l'ami qui
    // l'emprunte, sinon celui de l'app.
    let computer = match &params.role {
        SessionRole::Guest(g) => g.joined.computer.clone(),
        // L'ami qui emprunte : l'ordinateur prêté (`host_name` est « Ordinateur de {hôte} »).
        SessionRole::Borrower(b) if !b.borrowed.computer.trim().is_empty() => b.borrowed.computer.clone(),
        _ => host_name.clone(),
    };
    let app = App::new(
        id,
        host_name.clone(),
        clock.clone(),
        link,
        events.clone(),
        gpu,
        layout.clone(),
        VideoSettings { hardware: opts.hardware, vsync: opts.vsync, codec: params.settings.codec.fourcc() },
        opts.fullscreen,
        opts.title_stats,
    );
    if opts.as_display {
        app.set_as_display();
    }
    app.set_control_as_command(opts.control_as_command);
    app.set_immersive(&opts.immersive);
    log::info!("[{host_name}] mode immersif : {} (plein écran au départ : {})", opts.immersive, opts.fullscreen);
    app.set_button_at(opts.button_at);
    app.set_menu(&opts.menu);
    app.set_mouse_mode(match opts.mouse {
        None => MouseMode::Auto,
        Some(true) => MouseMode::Game,
        Some(false) => MouseMode::Desktop,
    });
    // Un invité n'a le clavier et la souris que s'ils lui sont donnés (le
    // cœur le redit à chaque changement de rôle).
    if let SessionRole::Guest(g) = &params.role {
        app.set_keyboard_mouse(crate::sharing::has_keyboard_mouse(g.joined.role));
    }

    let _ = app_out.set(app.clone());
    if let Err(e) = window::create_control(&app) {
        app.unregister();
        return fail(&events, crate::i18n::t("errors.session_window", &[("error", &e.to_string())]));
    }
    control_out.store(app.control_hwnd(), Ordering::Relaxed);

    // La fenêtre de l'écran principal, avant le cœur (cachée jusqu'à sa
    // première image). Plusieurs écrans : posée sur l'écran principal ; un
    // seul : sur « Cet écran », celui de la fenêtre de l'accueil au lancement.
    // Le même calcul que le cœur et l'accueil (`session_plan_for`).
    let plan = session_plan_for(&screens, &params.settings, params.virtual_display);
    let index = plan.as_ref().and_then(|p| p.first()).map_or(screens.current, |p| p.device);
    let (key, at, size) = match layout.monitors.get(index) {
        Some(m) if plan.is_some() => (m.key.clone(), Some((m.x + 60, m.y + 60)), (((m.width as f32) * 0.8) as i32, ((m.height as f32) * 0.8) as i32)),
        // Session suivante (plusieurs ordinateurs) : là où sa connexion s'est montrée.
        Some(m) if opts.at.is_some() => (m.key.clone(), opts.at, opts.window_size),
        Some(m) => {
            // Centrée sur « Cet écran » (les autres écrans ne prennent pas cette fenêtre).
            let (w, h) = opts.window_size;
            (m.key.clone(), Some((m.x + (m.width - w).max(0) / 2, m.y + (m.height - h).max(0) / 2)), opts.window_size)
        }
        None => (String::new(), opts.at, opts.window_size),
    };
    if let Err(e) = window::create_screen(&app, &key, true, at, size) {
        app.unregister();
        return fail(&events, crate::i18n::t("errors.session_window", &[("error", &e)]));
    }
    if opts.as_display {
        app.keep_first_image();
    }
    let audio = (params.audio_channels > 0).then(|| Arc::new(audio::spawn(clock.clone())));

    let platform = Arc::new(WinPlatform {
        app: app.clone(),
        audio: audio.clone(),
        audio_stats: Mutex::new(None),
        last_frames: Mutex::new(0),
        refresh: AtomicU32::new(0),
        stream_order: Mutex::new(Vec::new()),
        audio_channels: params.audio_channels,
        events: events.clone(),
        session: Mutex::new(None),
        clipboard: params.clipboard,
        relay_error: Mutex::new(None),
        idle_end: Mutex::new(None),
        share_end: Mutex::new(None),
        stages: Mutex::default(),
        mic: Mutex::new(None),
        mic_session: Arc::new(Mutex::new(None)),
    });
    // Le micro est proposé à l'ordinateur seulement si ce PC en a un (docs/micro.md).
    kybernow_core::micro::set_device_has_microphone(crate::micro::has_microphone());
    let session = Session::start_with_screens(params, screens, platform.clone());
    *platform.mic_session.locked() = Some(Arc::downgrade(&session));
    // Le choix retenu pour l'ordinateur, juste après le départ (coupé par défaut).
    session.set_microphone(opts.microphone);
    // « Stylet » retenu pour l'ordinateur (« Pression » par défaut) : le cœur le
    // donne à chaque chaîne d'entrées de la session.
    session.set_pen_mode(opts.pen);
    session.set_pad_view(opts.pad_view);
    log::info!("manette vue par les jeux : {} au départ", opts.pad_view.key());
    // Avant le premier `prepare`, qui réserve la plus grande taille.
    if opts.follow_window {
        app.follow_window(&session, true);
    }
    // Plusieurs ordinateurs : inscrite au registre des sessions du cœur, elle
    // devient active, comme sa fenêtre qui s'ouvre par-dessus (le cœur trouve
    // lui-même sa chaîne d'entrées et son moteur de son). Au-delà de quatre
    // (l'app le refuse avant ; ici, deux connexions au même instant), elle
    // s'arrête avec la raison.
    match focus::register(&session, &host_name) {
        Ok(fid) => {
            app.set_focus_id(fid);
            // Sa fenêtre de connexion n'a pas eu le premier plan (`--connect`
            // ou notification relayés par une autre instance, que Windows ne
            // laisse pas passer devant) : la fenêtre restée devant est celle
            // d'une autre session, qui reste active (le registre suit le
            // premier plan, sinon ses entrées seraient jetées).
            if let Some(other) = window::foreground_focus_id().filter(|o| *o != fid) {
                focus::activate(other);
            }
        }
        Err(_) => {
            *app.error.locked() = Some(crate::i18n::t("errors.four_at_most", &[]));
            session.stop();
        }
    }
    *platform.session.locked() = Some(session.clone());
    let _ = app.link.session.set(Arc::downgrade(&session));
    let _ = app.link.latency.set(session.latency());
    let _ = app.session.set(session.clone());
    // Une fin demandée pendant la mise en place (avant les fenêtres, ou avant
    // le cœur) lui est transmise maintenant.
    let asked = *end_asked.locked();
    app.session_ready(asked);

    // Raccourcis de Windows (⊞, Alt+Tab…) vers l'ordinateur en plein écran :
    // un seul crochet pour toutes les sessions, tenu tant qu'il en reste une.
    window::keyboard_hook_acquire();
    window::run_loop();
    window::keyboard_hook_release();

    // La boucle ne s'arrête que par `quit` (fin dite par le cœur, ou fin
    // demandée avant le cœur) : autrement, le journal le dit.
    if !app.closing.load(Ordering::Relaxed) && !matches!(*app.status.locked(), Some(Status::Ended { .. })) {
        log::warn!("[{host_name}] boucle de messages arrêtée sans fin demandée : la session s'arrête");
    }
    session.stop();
    session.wait();
    // La capture du micro s'arrête avec la session.
    platform.mic.locked().take();
    *platform.mic_session.locked() = None;
    // Normalement déjà fait à l'arrêt de l'image.
    retire(app.detach_input());
    // Les fils de l'image finissent (ils gardent la dernière image) avant le résumé.
    app.stop_video();
    if let Some(a) = &audio {
        a.stop();
    }
    let (median_ms, p95_ms) = session.latency().session();
    if let Some(m) = median_ms {
        log::info!("latence de la session : médiane {m:.1} ms, 95e centile {:.1} ms", p95_ms.unwrap_or(0.0));
    }
    // Par le relais, l'échec dit le nom de l'ordinateur (docs/link-ui.md, « Hors de
    // chez vous ») : le texte vient de l'erreur typée du cœur, pas de celui d'Admin.
    let error = crate::relais::failure_text(platform.relay_error.locked().as_ref(), app.error.locked().clone(), &computer, crate::i18n::lang());
    let cause = matches!(*platform.relay_error.locked(), Some(RelayError::AccessOff)).then_some("remote_off").or(*platform.share_end.locked());
    *platform.session.locked() = None;
    let last_image = app.take_last_image();
    let (requested, shown, was_front) = (app.user_ended(), app.ever_shown(), app.was_front());
    if let Some(fid) = app.focus_id() {
        focus::unregister(fid);
    }
    app.unregister();
    control_out.store(0, Ordering::Relaxed);
    events.ended(&Summary {
        error,
        median_ms,
        p95_ms,
        seconds: started.elapsed().as_secs(),
        cause,
        idle: platform.idle_end.locked().as_ref().map(|e| e.ui_json(crate::i18n::lang())),
        last_image,
        requested,
        shown,
        was_front,
        hdr: session.hdr_used(),
        stages: match *platform.stages.locked() {
            (0, _) => None,
            (n, sum) => Some(sum.map(|s| s / f64::from(n))),
        },
    });
    app.let_go();
    events.gone();
}
