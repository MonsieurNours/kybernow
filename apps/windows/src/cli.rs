//! Ligne de commande : une session vers un ordinateur, sans l'accueil
//! (essais, dépannage). `kybernow --probe` dit ce que la carte décode.

use crate::sync::Locked;
use std::sync::{Arc, mpsc};

use kybernow_core::console::{self, Console, Mode};
use kybernow_core::profile::{Codec, Profile};
use kybernow_core::screens::DisplaysSetting;
use kybernow_core::session::SessionParams;

use crate::displays::{self, Layout, Spec};
use crate::host::{HostEvents, HostOptions, SessionHost, Summary};
use kybernow_core::plan::{Choices, plan};
use crate::{audio, decoder, render, system};

const USAGE: &str = "\
KyberNow Link pour Windows : session directe en ligne de commande (sans argument,
l'app s'ouvre sur son accueil)

Utilisation :
  kybernow <adresse>[:port] [options]

  <adresse>         adresse de l'ordinateur (celle de KyberNow Admin)
  :port             port d'Admin (affiché dans Admin, Appareils Link)

Options :
  --user <compte>           compte KyberNow de l'ordinateur
  --password <mot de passe> (ou la variable KYBERNOW_PASSWORD, sinon demandé)
  --fingerprint <empreinte> empreinte d'Admin (sha256:…), sinon retenue
                            au premier contact
  --profile jeu|bureau|max  profil (Jeu par défaut)
  --codec h264|hevc|av1|pyrowave
                            format vidéo (selon la carte graphique par défaut)
  --444 / --420             couleurs complètes ou non
  --mbps <débit>            débit fixe en Mbit/s (sinon celui du profil)
  --size <L>x<H>@<Hz>       mode de l'écran de l'ordinateur (sinon cet écran)
  --window                  en fenêtre plutôt qu'en plein écran (un seul écran)
  --screens auto|this|all   écrans de ce PC pris par la session : auto (tous en
                            Bureau et Max, un seul en Jeu), this (un seul, par
                            défaut) ou all (tous) ; la variable
                            KYBERNOW_MAX_SCREENS=4 fait comme si la Station
                            savait créer quatre écrans
  --no-vsync                présente chaque image sans attendre l'écran
  --no-hw                   décodage par le processeur
  --no-audio                son laissé sur l'ordinateur
  --physical                écrans de l'ordinateur tels quels, sans écran virtuel
  --no-station-restart      pas de redémarrage de la Station en dernier recours
                            quand l'image ne vient pas
  --probe                   affiche ce que la carte graphique décode, puis quitte
  --pyrowave-test [--help]  essai hors ligne du décodeur PyroWave, puis quitte
  --upscale-test [--help]   essai hors ligne de l'agrandissement, puis quitte

Raccourcis : Ctrl+Alt+Maj+D se déconnecter, +F plein écran, +M souris des jeux ;
dans l'app aussi +C caméra, +O ordinateur suivant, +P stylet, +R enregistrer,
+S statistiques, +V micro, +/ la liste de tous les raccourcis.
";

struct Args {
    host: String,
    port: u16,
    user: Option<String>,
    password: Option<String>,
    fingerprint: Option<String>,
    profile: Profile,
    codec: Option<Codec>,
    yuv444: Option<bool>,
    mbps: Option<u32>,
    size: Option<Mode>,
    window: bool,
    screens: DisplaysSetting,
    vsync: bool,
    hardware: bool,
    audio: bool,
    physical: bool,
    /// Dernier recours de la connexion : redémarrer la Station si l'image ne vient pas.
    station_restart: bool,
    probe: bool,
    probe_json: bool,
    /// Processus de décodage du test du profil Auto (autotest_decode.rs).
    decode_samples: bool,
    forget_all: bool,
    clear_shell: bool,
    setup_shell: bool,
    desktop: bool,
    /// Avec `--setup-shell` : « Ouvrir à l'ouverture de session », choisi dans l'installateur.
    login: Option<bool>,
}

fn parse_args() -> Result<Args, String> {
    let mut a = Args {
        host: String::new(),
        port: 0,
        user: None,
        password: std::env::var("KYBERNOW_PASSWORD").ok(),
        fingerprint: None,
        profile: Profile::Jeu,
        codec: None,
        yuv444: None,
        mbps: None,
        size: None,
        window: false,
        screens: DisplaysSetting::This,
        vsync: true,
        hardware: true,
        audio: true,
        physical: false,
        station_restart: true,
        probe: false,
        probe_json: false,
        decode_samples: false,
        forget_all: false,
        clear_shell: false,
        setup_shell: false,
        desktop: false,
        login: None,
    };
    let mut it = std::env::args().skip(1);
    let value = |name: &str, it: &mut dyn Iterator<Item = String>| {
        it.next().ok_or_else(|| format!("{name} : valeur manquante"))
    };
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "-h" | "--help" => return Err(String::new()),
            "--user" => a.user = Some(value("--user", &mut it)?),
            "--password" => a.password = Some(value("--password", &mut it)?),
            "--fingerprint" => a.fingerprint = Some(value("--fingerprint", &mut it)?),
            "--profile" => {
                let v = value("--profile", &mut it)?;
                a.profile = Profile::parse(&v).ok_or(format!("profil inconnu : {v}"))?;
            }
            "--codec" => {
                let v = value("--codec", &mut it)?;
                a.codec = Some(Codec::parse(&v).ok_or(format!("format inconnu : {v}"))?);
            }
            "--444" => a.yuv444 = Some(true),
            "--420" => a.yuv444 = Some(false),
            "--mbps" => {
                let v = value("--mbps", &mut it)?;
                a.mbps = Some(v.parse().map_err(|_| format!("débit invalide : {v}"))?);
            }
            "--size" => {
                let v = value("--size", &mut it)?;
                a.size = Some(parse_mode(&v).ok_or(format!("mode invalide : {v} (exemple : 1920x1080@60)"))?);
            }
            "--window" => a.window = true,
            "--screens" => {
                let v = value("--screens", &mut it)?;
                a.screens = DisplaysSetting::parse(&v).ok_or(format!("réglage d'écrans inconnu : {v} (auto, this ou all)"))?;
            }
            "--no-vsync" => a.vsync = false,
            "--no-hw" => a.hardware = false,
            "--no-audio" => a.audio = false,
            "--physical" => a.physical = true,
            "--no-station-restart" => a.station_restart = false,
            "--probe" => a.probe = true,
            // Processus de sonde lancé par l'app (pc.rs).
            "--probe-json" => a.probe_json = true,
            // Processus de décodage du test du profil Auto, lancé par l'app.
            "--decode-samples" => a.decode_samples = true,
            // Installation : lien kybernow://, notifications, raccourcis.
            "--setup-shell" => a.setup_shell = true,
            "--desktop" => a.desktop = true,
            "--login" => a.login = Some(true),
            "--no-login" => a.login = Some(false),
            // Désinstallation : mots de passe, comptes KyberNow et liste de la barre des tâches.
            "--forget-all" => a.forget_all = true,
            "--clear-shell" => a.clear_shell = true,
            s if s.starts_with('-') => return Err(format!("option inconnue : {s}")),
            // `hôte`, `hôte:port`, `[ipv6]:port`, une IPv6 nue (la règle du
            // cœur) ; sans port, celui d'Admin.
            s => {
                let (h, p) = console::parse_address(s, Some(console::ADMIN_PORT)).ok_or_else(|| format!("adresse illisible : {s}"))?;
                a.host = h;
                a.port = p;
            }
        }
    }
    if a.host.is_empty() && !a.probe && !a.probe_json && !a.decode_samples && !a.forget_all && !a.clear_shell && !a.setup_shell {
        return Err(String::new());
    }
    Ok(a)
}

fn parse_mode(s: &str) -> Option<Mode> {
    let (size, hz) = s.split_once('@').unwrap_or((s, "60"));
    let (w, h) = size.split_once(['x', '×'])?;
    Some(Mode { width: w.trim().parse().ok()?, height: h.trim().parse().ok()?, refresh: hz.trim().parse().ok()? })
}

fn prompt(label: &str) -> String {
    use std::io::Write;
    eprint!("{label} : ");
    let _ = std::io::stderr().flush();
    let mut s = String::new();
    let _ = std::io::stdin().read_line(&mut s);
    s.trim().to_string()
}

struct CliEvents(std::sync::Mutex<mpsc::Sender<Summary>>);

impl HostEvents for CliEvents {
    fn ended(&self, s: &Summary) {
        let _ = self.0.locked().send(s.clone());
    }
}

/// Désinstallation : chaque compte KyberNow est d'abord déconnecté chez son
/// relais (sur des fils, 6 s au plus en tout : le désinstalleur n'attend que
/// 15 s), puis oublié du gestionnaire d'identification, même sans réponse.
/// Rend le nombre de comptes oubliés.
fn forget_accounts() -> usize {
    use std::time::{Duration, Instant};
    let accounts = crate::store::accounts();
    let (tx, rx) = mpsc::channel();
    for a in accounts.iter().cloned() {
        let tx = tx.clone();
        std::thread::spawn(move || {
            if let Err(e) = kybernow_core::account::sign_out(&a) {
                log::info!("désinstallation : {} pas déconnecté chez le relais ({})", a.key(), e.kind());
            }
            let _ = tx.send(());
        });
    }
    drop(tx);
    let deadline = Instant::now() + Duration::from_secs(6);
    for _ in 0..accounts.len() {
        if rx.recv_timeout(deadline.saturating_duration_since(Instant::now())).is_err() {
            break;
        }
    }
    crate::store::delete_all_accounts()
}

pub fn main() -> i32 {
    // Essai hors ligne de PyroWave : ses propres options.
    let raw: Vec<String> = std::env::args().skip(1).collect();
    if raw.first().is_some_and(|a| a == "--pyrowave-test") {
        return crate::pyrowave_test::run(&raw[1..]);
    }
    if raw.first().is_some_and(|a| a == "--upscale-test") {
        return crate::upscale_test::run(&raw[1..]);
    }
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("{e}\n");
            }
            eprint!("{USAGE}");
            return 2;
        }
    };

    if args.setup_shell {
        // Choisi dans l'installateur : gardé comme s'il l'avait été dans les réglages de l'app.
        if let Some(on) = args.login {
            crate::ui::keep_open_at_login(on);
        }
        return if crate::shell::install(args.desktop) { 0 } else { 1 };
    }

    if args.clear_shell {
        crate::shell::clear_jump_list();
        crate::login::forget();
        log::info!("désinstallation : liste de la barre des tâches vidée, ouverture de session retirée");
        return 0;
    }

    if args.forget_all {
        let n = crate::store::delete_all_passwords();
        log::info!("désinstallation : {n} mots de passe effacés");
        let m = forget_accounts();
        log::info!("désinstallation : {m} comptes KyberNow oubliés");
        if crate::store::delete_device_seed() {
            log::info!("désinstallation : clé de cet appareil oubliée");
        }
        return 0;
    }

    if args.decode_samples {
        return crate::autotest_decode::serve();
    }

    if args.probe_json {
        let gpu = crate::pc::probe_gpu();
        println!("{}", serde_json::to_string(&gpu).unwrap_or_default());
        log::info!("sonde : {gpu:?}");
        return 0;
    }

    if args.probe {
        return match system::probe_only() {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("{e}");
                1
            }
        };
    }

    let port = args.port;
    let user = args.user.clone().unwrap_or_else(|| prompt("Compte KyberNow de l'ordinateur"));
    let password = args.password.clone().unwrap_or_else(|| prompt("Mot de passe"));

    // Certificat de la console : celui qu'on a retenu, sinon le premier vu.
    let key = format!("{}:{port}", args.host);
    let known = args.fingerprint.clone().or_else(|| system::known_console(&key));
    let console = Console::new(&args.host, port, &user, &password, known.clone());
    let info = match console.info() {
        Ok(i) => i,
        Err(e) => {
            system::error_box(&format!("Impossible de joindre l'ordinateur : {e}"));
            return 1;
        }
    };
    let fingerprint = known.or_else(|| console.fingerprint_seen());
    if args.fingerprint.is_none() && system::known_console(&key).is_none() {
        if let Some(fp) = &fingerprint {
            eprintln!("Empreinte d'Admin : {fp}\n(comparez avec celle affichée dans Admin, Appareils Link)");
            system::remember_console(&key, fp);
        }
    }
    let host_name = if info.hostname.is_empty() { args.host.clone() } else { info.hostname.clone() };
    log::info!("ordinateur : {host_name} ({}, {:?})", info.os, info.gpu);

    let caps = if args.hardware {
        match render::create_device() {
            Ok((device, _)) => decoder::probe(&device).caps,
            Err(_) => Default::default(),
        }
    } else {
        Default::default()
    };
    let choices = Choices {
        profile: Some(args.profile),
        codec: args.codec,
        yuv444: args.yuv444,
        mbps: args.mbps,
        size: args.size,
        ..Default::default()
    };
    let (settings, mode) = plan(&choices, caps, system::screen_mode());
    log::info!(
        "réglages : {} · {} {} · {} Mbit/s · {}×{} à {} Hz",
        settings.label(),
        settings.codec.label(),
        if settings.yuv444 { "4:4:4" } else { "4:2:0" },
        settings.mbps,
        mode.width,
        mode.height,
        mode.refresh
    );
    // Les écrans de ce PC. Une session dans une fenêtre, ou une définition sur
    // mesure, ne prend qu'un écran.
    let layout = Layout::now(Spec {
        setting: args.screens,
        limit_4k: false,
        custom_resolution: args.size.is_some() || args.window,
        max_screens: displays::max_screens(info.virtual_display.max_screens()),
        lighten: false,
        virtual_display_available: info.virtual_display.available,
        capabilities: Some(caps),
    });
    let audio_channels = if args.audio { audio::default_output_channels() } else { 0 };
    let params = SessionParams {
        console_host: args.host.clone(),
        console_port: port,
        user,
        password,
        console_fingerprint: fingerprint,
        device: system::device_info(),
        mode,
        audio_channels,
        virtual_display: !args.physical,
        settings,
        auto_reconnect: true,
        gamepad_xbox360: true,
        pad_view: None,
        clipboard: true,
        recovery: kybernow_core::session::Recovery { restart_station: args.station_restart, ..Default::default() },
        role: kybernow_core::session::SessionRole::Host,
        route: kybernow_core::session::Route::Direct,
        screen_hdr: false,
        screen_luminance: None,
        capabilities: None,
        account: None,
        title: None,
        direct: false,
    };
    let (tx, rx) = mpsc::channel();
    let _host = SessionHost::start(
        host_name,
        params,
        HostOptions {
            as_display: false,
            vsync: args.vsync,
            hardware: args.hardware,
            fullscreen: !args.window,
            mouse: None,
            window_size: system::initial_window_size(mode),
            at: None,
            title_stats: true,
            // Face à un Mac : Ctrl agit comme ⌘ (réglage par défaut du cœur).
            control_as_command: kybernow_core::input::keymap::control_as_command(None, &info.os),
            immersive: "fullscreen".into(),
            // La ligne de commande n'a pas de barre de session.
            menu: "bar".into(),
            button_at: None,
            microphone: false,
            pen: Default::default(),
            pad_view: Default::default(),
            follow_window: false,
            upscale: None,
            // Pas de barre ni de liste en ligne de commande : pas d'avis.
            layout,
        },
        Arc::new(CliEvents(std::sync::Mutex::new(tx))),
    );
    if let Err(e) = &_host {
        system::error_box(&format!("La session n'a pas pu démarrer : {e}"));
        return 1;
    }
    let summary = rx.recv().unwrap_or_default();
    match summary.error {
        Some(e) => {
            system::error_box(&format!("La session s'est arrêtée : {e}"));
            1
        }
        None => 0,
    }
}
