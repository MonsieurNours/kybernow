//! kyber-admin : interface web d'administration d'un serveur Kyber.

mod access;
mod accounts;
mod acme;
mod activity;
mod api;
mod assets;
mod camera_setup;
mod store;
mod audio;
mod auth;
mod autostart;
mod awake;
mod computer_api;
mod consoles;
mod cut;
mod device_key;
mod direct;
mod discovery;
mod display;
mod encoder;
mod durable;
mod foreground;
mod gamepads;
mod gpu;
mod i18n;
mod idle;
mod input_service;
mod invites;
mod invites_api;
mod kyber_config;
mod kyber_proxy;
mod kyber_repair;
mod lan;
mod launch;
mod lend;
mod lend_api;
mod lend_last;
mod lend_steam;
mod lend_sys;
mod local_token;
mod logs;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod linux;
mod linux_apps;
mod linux_gpu;
mod linux_input;
mod linux_net;
mod linux_screen;
#[cfg(not(windows))]
mod mac;
mod micro;
mod migrate;
mod near;
mod near_api;
mod pairing;
mod passage;
mod preview;
mod probe;
mod proc;
mod pyrowave;
/// Enregistrement des sessions (docs/enregistrement.md).
mod recording;
mod relay;
mod relay_tls;
mod remote_keys;
mod screen;
mod screen_keys;
mod schema;
mod service;
mod settings;
mod rights;
// Le service simulé n'existe pas sous Windows (comme les essais de `relay.rs`).
#[cfg(all(test, not(windows)))]
mod rights_tests;
#[cfg(all(test, not(windows)))]
mod station_essai;
mod routes;
mod share;
mod share_api;
mod start_report;
mod station;
mod system;
mod titles;
mod tls;
mod update;
mod wake;
mod wake_others;
#[cfg(windows)]
mod winproc;
#[cfg(windows)]
mod winsvc;

use std::future::Future;
use std::net::SocketAddr;
use std::ops::Deref;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, Result};
use axum::Router;
use clap::{Args, Parser, Subcommand};

use crate::kyber_config::KyberConfig;
use crate::settings::Settings;

/// `kyber-admin input …` (docs/station-linux.md, « Prêt de l'ordinateur »).
#[derive(Subcommand)]
enum InputAction {
    /// Prend l'entrée physique pour l'agent de console qui l'a demandée, le
    /// temps de sa connexion (`kybernow-station-input@.service`)
    Serve,
}

/// `kyber-admin gamepad …` (docs/dualsense.md, « Son de la manette »).
#[derive(Subcommand)]
enum GamepadAction {
    /// Tient une DualSense USB pour la Station qui l'a demandée, le temps de
    /// sa connexion (`kybernow-station-gamepad@.service`)
    Serve,
}

#[derive(Parser)]
#[command(version, about = "KyberNow Admin : interface web d'administration de KyberNow Station et de son serveur Kyber")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    #[command(flatten)]
    run: RunArgs,
}

#[derive(Args, Clone, Default)]
pub struct RunArgs {
    /// Dossier des données de kyber-admin (réglages, certificat, sauvegardes)
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,
    /// Dossier d'installation de Kyber (contient kyber_config.toml)
    #[arg(long, global = true)]
    kyber_dir: Option<PathBuf>,
    /// Adresse d'écoute, par défaut 0.0.0.0:9443
    #[arg(long, global = true)]
    listen: Option<String>,
    /// HTTP sans TLS, réservé au développement local
    #[arg(long)]
    http: bool,
    /// Annonce Bonjour avec `kyber=1` même sans serveur Kyber (développement :
    /// tester l'ajout et l'appairage depuis les apps)
    #[arg(long)]
    announce_kyber: bool,
    /// Ne pas s'annoncer sur le réseau local : un Admin d'essai n'est pas un
    /// ordinateur de la maison (aussi `KYBERNOW_NO_ANNOUNCE=1`)
    #[arg(long, conflicts_with = "announce_kyber")]
    no_announce: bool,
}

#[derive(Subcommand)]
enum Command {
    /// Configuration initiale, utilisée par l'installateur de KyberNow Station.
    /// Le mot de passe (Kyber et Admin) est lu dans la variable KYBERNOW_PASSWORD.
    Init {
        /// Identifiant du compte Kyber (connexion Basic)
        #[arg(long)]
        user: String,
        /// Port d'écoute du serveur Kyber (TCP et UDP)
        #[arg(long)]
        kyber_port: u16,
        /// Encodeur vidéo (nvenc, x264, amf, qsv, videotoolbox)
        #[arg(long)]
        encoder: Option<String>,
        /// Écran virtuel : `off` si l'installation ne le veut pas (Mac : option décochée)
        #[arg(long)]
        virtual_display: Option<crate::display::Trigger>,
        /// Son sur les appareils : `off` si l'installation ne le veut pas
        #[arg(long)]
        virtual_audio: Option<crate::display::Trigger>,
    },
    /// Amène kyber-admin.toml au format de cette version (fait aussi à chaque démarrage)
    Migrate {
        /// Affiche ce qui serait changé sans rien écrire
        #[arg(long)]
        dry_run: bool,
    },
    /// Mode d'essai des comptes KyberNow (KYBERNOW_ACCOUNT_TEST=1) : écrit un
    /// jeton d'accès signé par la clé d'essai, pour cette Station
    #[command(hide = true)]
    AccountToken {
        /// Droits, séparés par des virgules : session, lend, share, admin
        #[arg(long, default_value = "session")]
        rights: String,
        /// Identifiant du compte
        #[arg(long, default_value = "essai-compte")]
        account: String,
        /// Identifiant de l'appareil
        #[arg(long, default_value = "essai-appareil")]
        device: String,
        /// Nom de la personne
        #[arg(long, default_value = "Essai")]
        name: String,
        /// Nom de l'appareil
        #[arg(long, default_value = "Appareil d'essai")]
        device_name: String,
    },
    /// Efface le mot de passe administrateur : Admin émet un nouveau code d'initialisation à son redémarrage
    ResetPassword,
    /// Agent d'affichage, lancé par le service dans la session de l'écran
    #[command(hide = true)]
    DisplayAgent {
        #[command(subcommand)]
        action: AgentAction,
    },
    /// Mise à jour de KyberNow Station, lancée par Admin (SYSTEM)
    #[command(hide = true)]
    Update {
        #[command(subcommand)]
        action: update::apply::Action,
    },
    /// Redémarrage de KyberNow Station (Kyber et Admin), lancé par Admin (SYSTEM)
    #[command(hide = true)]
    RestartStation,
    /// Entrée physique d'une Station Linux pendant un prêt (aide root lancée par systemd)
    #[command(hide = true)]
    Input {
        #[command(subcommand)]
        action: InputAction,
    },
    /// Manette USB virtuelle d'une Station Linux (aide root lancée par systemd)
    #[command(hide = true)]
    Gamepad {
        #[command(subcommand)]
        action: GamepadAction,
    },
    /// Gestion du service Windows kyber-admin
    #[cfg(windows)]
    Service {
        #[command(subcommand)]
        action: winsvc::Action,
    },
    /// Point d'entrée utilisé par le gestionnaire de services Windows
    #[cfg(windows)]
    #[command(hide = true)]
    ServiceRun,
}

#[derive(Subcommand)]
enum AgentAction {
    Isolate {
        #[arg(long, allow_hyphen_values = true)]
        luid_low: u32,
        #[arg(long, allow_hyphen_values = true)]
        luid_high: i32,
        #[arg(long)]
        target: u32,
        #[arg(long)]
        width: u32,
        #[arg(long)]
        height: u32,
        #[arg(long)]
        refresh: u32,
        #[arg(long)]
        out: PathBuf,
    },
    /// Multi-écrans : ne garde actifs que ces écrans virtuels, le principal
    /// en premier (`luid_low,luid_high,target,width,height,refresh,x,y`).
    IsolateMany {
        #[arg(long = "screen", allow_hyphen_values = true, required = true)]
        screens: Vec<String>,
        /// Prêt : les écrans physiques restent allumés, à droite.
        #[arg(long)]
        keep_others: bool,
        #[arg(long)]
        out: PathBuf,
    },
    Restore {
        #[arg(long)]
        out: PathBuf,
    },
    /// Les écrans actifs (nom GDI, cadre, fréquence), pour le partage depuis le PC.
    Displays {
        #[arg(long)]
        out: PathBuf,
    },
    /// HDR des écrans virtuels (demande JSON, `display::hdr::HdrRequest`) :
    /// chacun passé à l'état voulu, confirmé par Windows en 2 s au plus, avec
    /// son profil de couleur et son blanc du bureau posés ou remis.
    Hdr {
        #[arg(long)]
        request: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Lancé avec le compte de l'utilisateur : notre profil HDR associé (ou
    /// retiré) dans la portée de son compte (demande JSON
    /// `display::hdr::UserRequest`, en hexadécimal : le dossier des données
    /// d'Admin lui est fermé).
    HdrUser {
        #[arg(long)]
        request_hex: String,
        #[arg(long)]
        out: PathBuf,
    },
    /// HDR de l'écran principal du PC, lu sans rien changer (session sans écran virtuel).
    HdrPrimary {
        #[arg(long)]
        out: PathBuf,
    },
    /// Remet un mode sur l'écran `gdi_name` (politique « restore »).
    SetMode {
        #[arg(long)]
        gdi_name: String,
        #[arg(long)]
        width: u32,
        #[arg(long)]
        height: u32,
        #[arg(long)]
        refresh: u32,
        #[arg(long)]
        out: PathBuf,
    },
    /// Son vers les haut-parleurs virtuels, à `channels` canaux.
    AudioRoute {
        #[arg(long)]
        channels: u16,
        #[arg(long)]
        out: PathBuf,
    },
    /// Veille de l'écran virtuel (mode courant, écrans actifs) pendant une session.
    Watch {
        #[arg(long)]
        dir: PathBuf,
        /// Jeton de la session : l'agent s'arrête quand `run` en porte un autre.
        #[arg(long)]
        token: String,
        #[arg(long, allow_hyphen_values = true)]
        luid_low: u32,
        #[arg(long, allow_hyphen_values = true)]
        luid_high: i32,
        #[arg(long)]
        target: u32,
        /// Les autres écrans d'une session multi-écrans
        /// (`luid_low,luid_high,target`, l'un après l'autre).
        #[arg(long = "extra", allow_hyphen_values = true)]
        extra: Vec<String>,
    },
    /// L'écran en plus (docs/ecran-en-plus.md) : le place, puis garde les
    /// fenêtres à leur place jusqu'à son retrait.
    Beside {
        #[arg(long)]
        dir: PathBuf,
        #[arg(long)]
        token: String,
        #[arg(long)]
        left: bool,
    },
    /// Veille de l'app au premier plan (plein écran, jeu) pendant une session.
    Foreground {
        #[arg(long)]
        dir: PathBuf,
    },
    /// Pointeur de Windows agrandi au cran `step` (base `base` px), avec le
    /// compte de l'utilisateur (session à plusieurs écrans, voir display/cursor.rs).
    PointerSize {
        #[arg(long)]
        step: u32,
        #[arg(long)]
        base: u32,
        #[arg(long)]
        out: PathBuf,
    },
    /// Taille du pointeur en ce moment et SID du compte (avant de l'agrandir).
    PointerRead {
        #[arg(long)]
        out: PathBuf,
    },
    /// Taille du pointeur d'avant la session (valeur absente si non donnée),
    /// pour le compte `sid` seulement.
    PointerRestore {
        #[arg(long)]
        sid: Option<String>,
        #[arg(long)]
        base: Option<u32>,
        #[arg(long)]
        size: Option<u32>,
        #[arg(long)]
        out: PathBuf,
    },
    /// Capture WGC d'un écran secondaire (session à plusieurs écrans), avec
    /// le compte de l'utilisateur ; voir display/wgc.rs.
    WgcCapture {
        #[arg(long)]
        gdi_name: String,
        #[arg(long)]
        run_file: PathBuf,
        #[arg(long)]
        token: String,
        #[arg(long)]
        status: PathBuf,
        #[arg(long, default_value_t = 60)]
        refresh: u32,
    },
    /// Copie le jeton des routes locales dans le profil de l'utilisateur de la session.
    LocalToken {
        #[arg(long)]
        dir: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Aperçu de l'écran principal en JPEG, `width` pixels de large.
    Preview {
        #[arg(long)]
        width: u32,
        #[arg(long)]
        jpeg: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Rétablit la sortie audio d'avant la session.
    AudioRestore {
        #[arg(long, allow_hyphen_values = true)]
        previous: String,
        #[arg(long)]
        previous_format: Option<String>,
        #[arg(long, allow_hyphen_values = true)]
        speakers: String,
        #[arg(long)]
        out: PathBuf,
    },
    /// Menu Démarrer, lanceurs détectés et dossiers de l'explorateur, pour le
    /// compte qui lance l'agent ; icônes écrites dans `icons`.
    Apps {
        #[arg(long)]
        icons: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Ouvre une app sur l'ordinateur, ou la ramène au premier plan.
    Launch {
        /// `app` (menu Démarrer), `uri` (adresse) ou `path` (exécutable)
        #[arg(long)]
        kind: String,
        #[arg(long, allow_hyphen_values = true)]
        target: String,
        #[arg(long, allow_hyphen_values = true)]
        exe: Option<String>,
        #[arg(long)]
        out: PathBuf,
    },
    /// Ouvre un jeu choisi à l'accueil de Link, relu dans sa bibliothèque.
    Title {
        #[arg(long)]
        id: String,
        #[arg(long)]
        out: PathBuf,
    },
    /// Le programme d'un dossier de jeu qui a une fenêtre.
    Window {
        #[arg(long)]
        dir: PathBuf,
        /// La mettre devant.
        #[arg(long)]
        front: bool,
        #[arg(long)]
        out: PathBuf,
    },
    /// Prêt : secondes depuis la dernière entrée sur l'ordinateur (`GetLastInputInfo`).
    Idle {
        #[arg(long)]
        out: PathBuf,
    },
    /// Prêt : verrouille la session à la fin (`LockWorkStation`).
    Lock {
        #[arg(long)]
        out: PathBuf,
    },
    /// Prêt : le nom complet du compte de la session (prénom de l'hôte).
    Whoami {
        #[arg(long)]
        out: PathBuf,
    },
    /// Ferme une app ouverte par Admin.
    Close {
        #[arg(long, allow_hyphen_values = true)]
        uri: Option<String>,
        #[arg(long)]
        pid: Option<u32>,
        #[arg(long, allow_hyphen_values = true)]
        exe: Option<String>,
        #[arg(long)]
        out: PathBuf,
    },
}

/// Le prêt, côté agent (compte de l'utilisateur, dans sa session).
#[cfg(windows)]
mod lend_agent {
    use anyhow::{Result, bail};
    use serde_json::{Value, json};

    pub fn idle() -> Result<Value> {
        use windows_sys::Win32::System::SystemInformation::GetTickCount;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
        let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if unsafe { GetLastInputInfo(&mut info) } == 0 {
            bail!("GetLastInputInfo : {}", std::io::Error::last_os_error());
        }
        let idle = unsafe { GetTickCount() }.wrapping_sub(info.dwTime);
        Ok(json!({ "idle_ms": idle }))
    }

    pub fn lock() -> Result<Value> {
        use windows_sys::Win32::System::Shutdown::LockWorkStation;
        if unsafe { LockWorkStation() } == 0 {
            bail!("LockWorkStation : {}", std::io::Error::last_os_error());
        }
        Ok(json!({ "ok": true }))
    }

    pub fn whoami() -> Result<Value> {
        use windows_sys::Win32::Security::Authentication::Identity::{GetUserNameExW, NameDisplay};
        let mut buf = [0u16; 256];
        let mut len = buf.len() as u32;
        let name = if unsafe { GetUserNameExW(NameDisplay, buf.as_mut_ptr(), &mut len) } {
            String::from_utf16_lossy(&buf[..len as usize])
        } else {
            std::env::var("USERNAME").unwrap_or_default()
        };
        // « Matthieu Dupont » : le prénom suffit.
        let first = name.split_whitespace().next().unwrap_or("").to_string();
        Ok(json!({ "name": first, "full": name }))
    }
}

fn launch_kind(kind: &str) -> Result<launch::LaunchKind> {
    match kind {
        "app" => Ok(launch::LaunchKind::App),
        "uri" => Ok(launch::LaunchKind::Uri),
        "path" => Ok(launch::LaunchKind::Path),
        other => anyhow::bail!("sorte d'app inconnue : {other}"),
    }
}

/// Dossier de travail de l'agent (celui de son fichier de résultat).
#[cfg(windows)]
fn agent_dir(out: &std::path::Path) -> &std::path::Path {
    out.parent().unwrap_or(std::path::Path::new("."))
}

/// Exécute une opération d'affichage et écrit son résultat (JSON) dans `out`.
fn display_agent(action: AgentAction) -> Result<()> {
    // Boucle de veille : pas de résultat unique à écrire.
    if let AgentAction::Foreground { dir } = &action {
        return foreground::run_agent(dir);
    }
    // Capture WGC : tourne jusqu'à ce qu'Admin n'en veuille plus.
    if let AgentAction::WgcCapture { gdi_name, run_file, token, status, refresh } = &action {
        #[cfg(windows)]
        return display::wgc::run_agent(gdi_name, run_file, token, status, *refresh);
        #[cfg(not(windows))]
        {
            let _ = (gdi_name, run_file, token, status, refresh);
            anyhow::bail!("réservé à Windows");
        }
    }
    if let AgentAction::Watch { dir, token, luid_low, luid_high, target, extra } = &action {
        let primary = display::Created { luid_low: *luid_low, luid_high: *luid_high, target: *target };
        let mut targets = vec![primary];
        for arg in extra {
            targets.push(display::Created::parse(arg)?);
        }
        #[cfg(windows)]
        return display::watch::run_agent(dir, token, &targets);
        #[cfg(not(windows))]
        {
            let _ = (dir, token, targets);
            anyhow::bail!("réservé à Windows");
        }
    }
    if let AgentAction::Beside { dir, token, left } = &action {
        #[cfg(windows)]
        return display::beside::run_agent(dir, token, *left);
        #[cfg(not(windows))]
        {
            let _ = (dir, token, left);
            anyhow::bail!("réservé à Windows");
        }
    }
    #[cfg(windows)]
    let (out, result) = match action {
        AgentAction::Isolate { luid_low, luid_high, target, width, height, refresh, out } => {
            display::pointer::begin(agent_dir(&out));
            let r = display::topology::isolate(luid_low, luid_high, target, width, height, refresh)
                .and_then(|a| Ok(serde_json::to_value(a)?));
            (out, r)
        }
        AgentAction::IsolateMany { screens, keep_others, out } => {
            display::pointer::begin(agent_dir(&out));
            let r = screens
                .iter()
                .map(|s| display::Placement::parse(s))
                .collect::<Result<Vec<_>>>()
                .and_then(|placed| display::topology::isolate_many(&placed, keep_others));
            (out, r)
        }
        AgentAction::Restore { out } => {
            display::pointer::end(agent_dir(&out));
            (out, display::topology::restore().map(|_| serde_json::json!({ "ok": true })))
        }
        AgentAction::SetMode { gdi_name, width, height, refresh, out } => {
            let (w, h, hz) = display::topology::set_mode(&gdi_name, width, height, refresh);
            (out, Ok(serde_json::json!({ "width": w, "height": h, "refresh": hz })))
        }
        AgentAction::Displays { out } => (out, display::topology::physical_displays().map(|d| serde_json::json!({ "displays": d }))),
        AgentAction::Hdr { request, out } => {
            let r = std::fs::read(&request)
                .map_err(anyhow::Error::from)
                .and_then(|b| Ok(serde_json::from_slice::<display::hdr::HdrRequest>(&b)?))
                .and_then(|req| display::hdr::agent_set(&req.screens));
            (out, r)
        }
        AgentAction::HdrUser { request_hex, out } => {
            let r = hex::decode(&request_hex)
                .map_err(anyhow::Error::from)
                .and_then(|b| Ok(serde_json::from_slice::<display::hdr::UserRequest>(&b)?))
                .and_then(|req| display::hdr::agent_user(&req.screens, req.wait_ms));
            (out, r)
        }
        AgentAction::HdrPrimary { out } => (out, display::hdr::agent_primary()),
        AgentAction::AudioRoute { channels, out } => {
            display::pointer::begin(agent_dir(&out));
            (out, audio::endpoint::route(channels).and_then(|r| Ok(serde_json::to_value(r)?)))
        }
        AgentAction::AudioRestore { previous, previous_format, speakers, out } => {
            display::pointer::end(agent_dir(&out));
            let r = audio::endpoint::restore(&previous, previous_format.as_deref(), &speakers)
                .map(|_| serde_json::json!({ "ok": true }));
            (out, r)
        }
        AgentAction::Preview { width, jpeg, out } => (out, preview::capture_to(&jpeg, width).map(|_| serde_json::json!({ "ok": true }))),
        AgentAction::LocalToken { dir, out } => (out, local_token::hand_over(&dir)),
        AgentAction::PointerSize { step, base, out } => (out, display::cursor::enlarge(step, base)),
        AgentAction::PointerRead { out } => (out, display::cursor::read()),
        AgentAction::PointerRestore { sid, base, size, out } => (out, display::cursor::restore(sid.as_deref(), base, size)),
        AgentAction::Apps { icons, out } => (out, launch::agent_apps(&icons)),
        AgentAction::Launch { kind, target, exe, out } => {
            (out, launch_kind(&kind).and_then(|k| launch::agent_launch(k, &target, exe.as_deref())))
        }
        AgentAction::Close { uri, pid, exe, out } => (out, launch::agent_close(uri.as_deref(), pid, exe.as_deref())),
        AgentAction::Title { id, out } => (out, launch::agent_title(&id)),
        AgentAction::Window { dir, front, out } => (out, launch::agent_window(&dir, front)),
        AgentAction::Idle { out } => (out, lend_agent::idle()),
        AgentAction::Lock { out } => (out, lend_agent::lock()),
        AgentAction::Whoami { out } => (out, lend_agent::whoami()),
        AgentAction::Foreground { .. } | AgentAction::Watch { .. } | AgentAction::Beside { .. } | AgentAction::WgcCapture { .. } => unreachable!(),
    };
    #[cfg(not(windows))]
    let (out, result): (PathBuf, Result<serde_json::Value>) = match action {
        AgentAction::Isolate { out, .. }
        | AgentAction::IsolateMany { out, .. }
        | AgentAction::PointerSize { out, .. }
        | AgentAction::PointerRead { out }
        | AgentAction::PointerRestore { out, .. }
        | AgentAction::Restore { out }
        | AgentAction::SetMode { out, .. }
        | AgentAction::Displays { out }
        | AgentAction::Hdr { out, .. }
        | AgentAction::HdrUser { out, .. }
        | AgentAction::HdrPrimary { out }
        | AgentAction::AudioRoute { out, .. }
        | AgentAction::AudioRestore { out, .. }
        | AgentAction::LocalToken { out, .. }
        | AgentAction::Idle { out }
        | AgentAction::Lock { out }
        | AgentAction::Whoami { out } => (out, Err(anyhow::anyhow!("réservé à Windows"))),
        AgentAction::Preview { width, jpeg, out } => (out, preview::capture_to(&jpeg, width).map(|_| serde_json::json!({ "ok": true }))),
        AgentAction::Apps { icons, out } => (out, launch::agent_apps(&icons)),
        AgentAction::Launch { kind, target, exe, out } => {
            (out, launch_kind(&kind).and_then(|k| launch::agent_launch(k, &target, exe.as_deref())))
        }
        AgentAction::Close { uri, pid, exe, out } => (out, launch::agent_close(uri.as_deref(), pid, exe.as_deref())),
        AgentAction::Title { id, out } => (out, launch::agent_title(&id)),
        AgentAction::Window { dir, front, out } => (out, launch::agent_window(&dir, front)),
        AgentAction::Foreground { .. } | AgentAction::Watch { .. } | AgentAction::Beside { .. } | AgentAction::WgcCapture { .. } => unreachable!(),
    };
    let value = match result {
        Ok(v) => v,
        Err(e) => serde_json::json!({ "error": format!("{e:#}") }),
    };
    std::fs::write(out, serde_json::to_vec(&value)?)?;
    Ok(())
}

pub struct Inner {
    pub auth: Arc<auth::Auth>,
    pub kyber: KyberConfig,
    pub display: Arc<display::Manager>,
    pub audio: Arc<audio::Router>,
    /// App au premier plan pendant une session (plein écran, jeu).
    pub foreground: foreground::Watcher,
    /// Aperçu de l'écran pour l'accueil des apps et la console.
    pub preview: preview::Preview,
    /// Appareils connus, session en cours, fil des événements.
    pub activity: Arc<activity::Activity>,
    /// App ouverte au début de la session de chaque appareil, et son catalogue.
    pub launcher: Arc<launch::Launcher>,
    /// Demandes d'appairage par code (app Apple TV), en mémoire.
    pub pairing: pairing::Pairing,
    /// KyberNow Share : le partage ouvert et ses invités, en mémoire.
    pub share: share::Share,
    /// Le relais de KyberNow (docs/relais.md) : agent, autorisations, blocage.
    pub relay: relay::Relay,
    /// Consoles PlayStation du réseau, annoncées aux appareils et jointes par le relais.
    pub consoles: consoles::Consoles,
    /// Les appareils dont l'app est ouverte, et ce qu'on leur demande (docs/ecran-en-plus.md).
    pub near: near::Near,
    pub passage: passage::Passage,
    pub wake_others: wake_others::WakeOthers,
    /// Prêt de l'ordinateur (docs/pret.md) : code, demandes, prêt en cours.
    pub lend: lend::Lending,
    /// Les comptes d'amis du prêt (`lend-friends.json`).
    pub friends: lend::Friends,
    /// Les invitations (`invites.json`, docs/invitations.md).
    pub invites: invites::Invites,
    /// Ce que chaque appareil peut faire (`device-rights.json`, docs/droits.md).
    pub rights: rights::Rights,
    /// Comptes KyberNow (docs/comptes.md) : liste locale, vérification des jetons.
    pub accounts: accounts::Accounts,
    /// Les défis que les appareils signent à chaque appel (docs/droits.md).
    pub challenges: device_key::Challenges,
    /// Les coupures à redire à Kyber.
    pub cuts: cut::Cuts,
    /// L'écran ouvert dans un navigateur, depuis le relais.
    pub screens: screen::Screens,
    /// La dernière partie de chaque ami (`lend-last.json`).
    pub last_played: lend_last::LastPlayed,
    /// Les derniers prêts (`lend-history.json`).
    pub lend_history: lend::History,
    /// L'enregistrement de la session en cours (docs/enregistrement.md).
    pub recording: recording::Recorder,
    pub idle: idle::Idle,
    /// Jeton des routes locales (icône de la zone de notification).
    pub local_token: Arc<local_token::LocalToken>,
    /// Mises à jour depuis les versions publiées sur GitHub.
    pub updater: Arc<update::Updater>,
    /// Redémarrage de la Station entière (Kyber et Admin).
    pub station: station::Restarter,
    pub service: Box<dyn service::ServiceControl>,
    /// « Démarrer la Station avec l'ordinateur ».
    pub autostart: Box<dyn autostart::Autostart>,
    pub data_dir: PathBuf,
    pub kyber_dir: PathBuf,
    pub settings: Mutex<Settings>,
    /// Écriture des réglages : génération de la dernière copie mise sur le
    /// disque (une plus ancienne n'écrase jamais une plus récente).
    pub settings_saved: Mutex<u64>,
    pub settings_gen: std::sync::atomic::AtomicU64,
    /// Réglages de Kyber modifiés, en attente d'un redémarrage (manuel).
    pub restart_pending: AtomicBool,
    /// Comptes d'appareils que Kyber en marche ne connaît pas encore : il
    /// redémarre de lui-même pour eux dès qu'il est libre.
    pub pending_access: access::PendingAccess,
    /// Un seul redémarrage de Kyber à la fois (comptes en attente).
    pub kyber_restart: tokio::sync::Mutex<()>,
    /// Préparations de session (`/api/stream/prepare`) en cours.
    pub preparing: AtomicUsize,
    /// Fins de session en cours : écran, son et partage pas encore rendus.
    pub ending: AtomicUsize,
    pub secure_cookies: bool,
    /// Empreinte du certificat de la console (appairage des apps).
    pub tls_fingerprint: Option<String>,
    /// Port d'écoute de la console.
    pub listen_port: u16,
}

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

impl Deref for AppState {
    type Target = Inner;
    fn deref(&self) -> &Inner {
        &self.0
    }
}

/// Station Linux : ce que `kybernow-station-setup` laisse à la première
/// initialisation. Un mot de passe choisi, où que ce soit, rend caducs celui
/// tiré au hasard et la fenêtre du premier lancement (server/installer/src/linux.rs).
fn end_first_launch(data_dir: &std::path::Path) {
    let _ = std::fs::remove_file(data_dir.join("mot-de-passe"));
    if let Some(station) = data_dir.parent() {
        let _ = std::fs::remove_file(station.join("premier-lancement"));
    }
}

impl AppState {
    /// Le mot de passe d'Admin, choisi par la personne.
    pub fn save_password(&self, hash: String) -> anyhow::Result<()> {
        self.update_settings(|st| st.admin_password_hash = Some(hash))?;
        if cfg!(any(target_os = "linux", test)) {
            end_first_launch(&self.data_dir);
        }
        Ok(())
    }
}

#[cfg(test)]
impl AppState {
    /// Console de test : dossier de données donné, réglages par défaut, service Kyber fourni.
    pub fn for_tests(data_dir: PathBuf, service: Box<dyn service::ServiceControl>) -> Self {
        let settings = Settings::default();
        AppState(Arc::new(Inner {
            auth: auth::Auth::new(data_dir.clone(), None),
            kyber: KyberConfig::new(data_dir.join("kyber_config.toml"), data_dir.join("backups")),
            display: display::Manager::new(data_dir.clone(), settings.virtual_display.clone()),
            audio: audio::Router::new(data_dir.clone(), settings.virtual_audio.clone()),
            foreground: foreground::Watcher::new(&data_dir),
            preview: preview::Preview::new(&data_dir),
            activity: Arc::new(activity::Activity::new(&data_dir)),
            launcher: launch::Launcher::new(&data_dir),
            pairing: pairing::Pairing::new(),
            share: share::Share::new(),
            relay: relay::Relay::new(&data_dir),
            consoles: consoles::Consoles::default(),
            near: near::Near::open(&data_dir),
            passage: passage::Passage::open(&data_dir),
            wake_others: wake_others::WakeOthers::load(&data_dir),
            lend: lend::Lending::new(),
            friends: lend::Friends::load(&data_dir),
            invites: invites::Invites::load(&data_dir),
            rights: rights::Rights::load(&data_dir),
            accounts: accounts::Accounts::load(&data_dir),
            challenges: Default::default(),
            cuts: Default::default(),
            screens: screen::Screens::load(&data_dir),
            last_played: lend_last::LastPlayed::load(&data_dir),
            lend_history: lend::History::load(&data_dir),
            recording: recording::Recorder::new(),
            idle: idle::Idle::default(),
            local_token: local_token::LocalToken::new(&data_dir),
            updater: Arc::new(update::Updater::new(&data_dir).checked_for_tests()),
            // L'assistant n'est jamais lancé : un redémarrage accepté est seulement noté.
            station: station::Restarter::with_launcher(&data_dir, Box::new(|_| Ok(None))),
            service,
            autostart: autostart::platform(),
            data_dir: data_dir.clone(),
            kyber_dir: data_dir.clone(),
            settings: Mutex::new(settings),
            settings_saved: Mutex::new(0),
            settings_gen: std::sync::atomic::AtomicU64::new(0),
            restart_pending: AtomicBool::new(false),
            pending_access: access::PendingAccess::load(&data_dir),
            kyber_restart: tokio::sync::Mutex::new(()),
            preparing: AtomicUsize::new(0),
            ending: AtomicUsize::new(0),
            secure_cookies: false,
            tls_fingerprint: None,
            listen_port: 0,
        }))
    }

    /// Avec une empreinte d'Admin : l'agent du relais peut alors démarrer (essais du relais simulé).
    pub fn with_tls_fingerprint(mut self, fingerprint: &str) -> Self {
        Arc::get_mut(&mut self.0).expect("état neuf").tls_fingerprint = Some(fingerprint.to_string());
        self
    }
}

impl AppState {
    /// Dossiers de journaux : Kyber 0.30 écrit dans `%ProgramData%\\Kyber\\logs`
    /// (les versions précédentes à côté de l'exécutable), la console dans son
    /// dossier de données.
    pub fn log_sources(&self) -> Vec<logs::Source> {
        let mut sources = Vec::new();
        if let Some(pd) = std::env::var_os("ProgramData") {
            sources.push(logs::Source { prefix: "kyber", dir: PathBuf::from(pd).join("Kyber").join("logs") });
        }
        sources.push(logs::Source { prefix: "kyber", dir: self.kyber_dir.join("log") });
        sources.push(logs::Source { prefix: "kybernow", dir: self.data_dir.clone() });
        sources
    }

    /// Change les réglages puis les écrit (forcés sur le disque) hors du
    /// verrou des réglages : les autres requêtes qui les lisent n'attendent
    /// pas `FlushFileBuffers`.
    pub fn update_settings(&self, f: impl FnOnce(&mut Settings)) -> Result<()> {
        let (copy, generation) = {
            let mut settings = self.settings.lock().unwrap();
            f(&mut settings);
            (settings.clone(), self.settings_gen.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1)
        };
        let mut saved = self.settings_saved.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if generation > *saved {
            copy.save(&self.data_dir)?;
            *saved = generation;
        }
        Ok(())
    }
}

/// Une panique laisse des verrous empoisonnés : Admin resterait vivant mais
/// inutilisable. Elle est écrite dans le journal (`kyber-admin.log`, pas
/// seulement sur la sortie d'erreur), puis Admin s'arrête en échec : le
/// gestionnaire de services le relance (Windows : actions de relance du
/// service ; Linux : `Restart=on-failure` ; Mac : `KeepAlive`).
fn panic_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let place = info.location().map(|l| format!(" ({}:{})", l.file(), l.line())).unwrap_or_default();
        let what = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        let thread = std::thread::current().name().unwrap_or("sans nom").to_string();
        tracing::error!("panique dans le fil {thread}{place} : {what} ; KyberNow Admin s'arrête pour être relancé");
        default(info);
        // Sans « Démarrer avec l'ordinateur », launchd ne relance qu'après un plantage (`autostart`).
        #[cfg(target_os = "macos")]
        std::process::abort();
        #[cfg(not(target_os = "macos"))]
        std::process::exit(101);
    }));
}

fn main() -> Result<()> {
    panic_hook();
    let cli = Cli::parse();
    let data_dir = cli.run.data_dir.clone().unwrap_or_else(settings::default_data_dir);

    match cli.command {
        Some(Command::Init { user, kyber_port, encoder, virtual_display, virtual_audio }) => {
            init(&cli.run, &data_dir, &user, kyber_port, encoder, (virtual_display, virtual_audio))
        }
        Some(Command::DisplayAgent { action }) => display_agent(action),
        Some(Command::Update { action }) => update::apply::run(action, &data_dir),
        Some(Command::RestartStation) => station::run(&data_dir),
        #[cfg(target_os = "linux")]
        Some(Command::Input { action: InputAction::Serve }) => input_service::serve(),
        Some(Command::Gamepad { action: GamepadAction::Serve }) => input_service::serve_gamepad(),
        #[cfg(not(target_os = "linux"))]
        Some(Command::Input { .. }) => anyhow::bail!("réservé à la Station Linux"),
        Some(Command::Migrate { dry_run }) => migrate::command(&data_dir, dry_run),
        Some(Command::AccountToken { rights, account, device, name, device_name }) => {
            println!("{}", accounts::test_token(&data_dir, &rights, &account, &device, &name, &device_name)?);
            Ok(())
        }
        Some(Command::ResetPassword) => {
            let mut s = Settings::load(&data_dir)?;
            s.admin_password_hash = None;
            s.save(&data_dir)?;
            println!("Mot de passe effacé. Redémarrez kyber-admin pour obtenir un code d'initialisation.");
            Ok(())
        }
        #[cfg(windows)]
        Some(Command::Service { action }) => winsvc::manage(action),
        #[cfg(windows)]
        Some(Command::ServiceRun) => winsvc::dispatch(),
        None => {
            init_logging(None);
            let runtime = tokio::runtime::Runtime::new()?;
            runtime.block_on(run(cli.run, shutdown_signal()))
        }
    }
}

/// Arrêt demandé : Ctrl+C, et sur Mac et Linux SIGTERM (launchd et systemd
/// arrêtent Admin ainsi) ou SIGHUP. Admin rend alors les écrans, le son et
/// le prêt avant de s'arrêter, comme le service Windows.
async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let (term, hup) = (signal(SignalKind::terminate()), signal(SignalKind::hangup()));
        if let (Ok(mut term), Ok(mut hup)) = (term, hup) {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = term.recv() => tracing::info!("SIGTERM : arrêt de KyberNow Admin"),
                _ = hup.recv() => tracing::info!("SIGHUP : arrêt de KyberNow Admin"),
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}

fn init(
    args: &RunArgs,
    data_dir: &std::path::Path,
    user: &str,
    kyber_port: u16,
    encoder: Option<String>,
    (virtual_display, virtual_audio): (Option<display::Trigger>, Option<display::Trigger>),
) -> Result<()> {
    let password = std::env::var("KYBERNOW_PASSWORD").context("variable KYBERNOW_PASSWORD absente")?;
    let kyber_dir = args
        .kyber_dir
        .clone()
        .or_else(settings::default_kyber_dir)
        .context("précisez le dossier de Kyber avec --kyber-dir")?;
    std::fs::create_dir_all(data_dir)?;
    let config = KyberConfig::new(kyber_dir.join("kyber_config.toml"), data_dir.join("backups"));

    let mut changes = std::collections::BTreeMap::new();
    changes.insert("network.port".to_string(), Some(serde_json::Value::from(kyber_port)));
    if let Some(encoder) = encoder {
        changes.insert("video.encoder".to_string(), Some(serde_json::Value::from(encoder)));
    }
    config.apply(&changes)?;
    config.reset_users(user, &password)?;
    // Station neuve : aucun appareil n'est encore de confiance (docs/droits.md).
    rights::Rights::write_fresh(data_dir, user, config.login_hash(user).as_deref())?;
    let secret: [u8; 32] = rand::random();
    config.set_jwt_secret_file(&data_dir.join(kyber_config::JWT_KEY_FILE), &hex::encode(secret))?;
    config.secure_secrets();

    let mut s = Settings::load(data_dir)?;
    s.admin_password_hash = Some(auth::hash_password(&password)?);
    s.install_account = Some(user.to_string());
    // Le certificat de la console existe dès l'installation : l'icône
    // l'épingle par l'empreinte notée dans kybernow.json.
    let (cert, _) = tls::ensure_certificate(data_dir)?;
    if let Some(fp) = tls::fingerprint(&cert) {
        tls::publish_fingerprint(&fp, &kyber_dir);
    }
    s.kyber_dir = Some(kyber_dir);
    if let Some(trigger) = virtual_display {
        s.virtual_display.trigger = trigger;
    }
    if let Some(trigger) = virtual_audio {
        s.virtual_audio.trigger = trigger;
    }
    if let Some(listen) = &args.listen {
        listen.parse::<SocketAddr>().context("adresse d'écoute invalide")?;
        s.listen = Some(listen.clone());
    }
    s.save(data_dir)?;
    println!("Configuration initiale terminée.");
    Ok(())
}

/// Au démarrage : les secrets de Kyber réservés à SYSTEM et aux Administrateurs
/// (une mise à jour les a remplacés par des fichiers aux droits de Program
/// Files), la clé JWT déplacée de `kyber_config.toml` vers le dossier de
/// données, et le compte d'installation mémorisé s'il ne l'est pas encore
/// (installation d'avant 0.2.6 : le premier compte de la liste).
fn kyber_secrets_at_start(kyber: &KyberConfig, mut settings: Settings, data_dir: &std::path::Path) -> Settings {
    if !kyber.path().exists() {
        return settings;
    }
    match kyber.move_jwt_secret_to_file(&data_dir.join(kyber_config::JWT_KEY_FILE)) {
        Ok(true) => tracing::info!("clé JWT de Kyber déplacée dans {}", kyber_config::JWT_KEY_FILE),
        Ok(false) => {}
        Err(e) => tracing::warn!("clé JWT de Kyber non déplacée : {e:#}"),
    }
    kyber.secure_secrets();
    if settings.install_account.is_none()
        && let Some(first) = kyber.users().ok().and_then(|u| u.into_iter().next())
    {
        settings.install_account = Some(first.username.clone());
        match settings.save(data_dir) {
            Ok(()) => tracing::info!("compte d'installation mémorisé : {}", first.username),
            Err(e) => tracing::warn!("compte d'installation non mémorisé : {e:#}"),
        }
    }
    settings
}

pub fn init_logging(file: Option<PathBuf>) {
    // quinn_udp écrit l'adresse visée quand un envoi échoue : jamais dans le journal
    // (docs/connexion-directe.md).
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,quinn_udp=off"));
    let builder = tracing_subscriber::fmt().with_env_filter(filter);
    // Journal tourné à 5 Mo, cinq fichiers gardés (voir `logs::RotatingFile`).
    match file.and_then(|p| logs::RotatingFile::open(p).ok()) {
        Some(f) => builder.with_ansi(false).with_writer(Mutex::new(f)).init(),
        None => builder.init(),
    }
}

/// Tout ce qui n'est pas l'API : la console, le client web (`/link`) et les
/// appels de son moteur, relayés à Kyber.
pub(crate) async fn web(state: axum::extract::State<AppState>, req: axum::extract::Request) -> axum::response::Response {
    let path = req.uri().path();
    if kyber_proxy::is_kyber_path(path) || kyber_proxy::engine_file(path).is_some() {
        return kyber_proxy::proxy(state, req).await;
    }
    // Un appel du moteur web que la console ne relaie pas : 404, et une ligne au journal.
    if kyber_proxy::looks_like_kyber(path) {
        use axum::response::IntoResponse;
        tracing::warn!("client web : appel inconnu du moteur, pas relayé à Kyber : {path}");
        return axum::http::StatusCode::NOT_FOUND.into_response();
    }
    // Une route d'API inconnue de cette version : 404, jamais la page de
    // l'interface (une app plus récente sait ainsi que l'appel n'existe pas ici).
    if path == "/api" || path.starts_with("/api/") {
        use axum::response::IntoResponse;
        let lang = i18n::Lang::from_accept_language(req.headers().get(axum::http::header::ACCEPT_LANGUAGE).and_then(|v| v.to_str().ok()));
        let error = i18n::tr(lang, "api.unknownRoute", &[]);
        return (axum::http::StatusCode::NOT_FOUND, axum::Json(serde_json::json!({ "error": error }))).into_response();
    }
    let from = assets::From { host: accounts::browser_host(req.headers(), req.uri()), kyber_port: kyber_proxy::kyber_port(&state) };
    assets::serve(req.uri(), &from).await
}

pub async fn run(args: RunArgs, shutdown: impl Future<Output = ()> + Send + 'static) -> Result<()> {
    let _ = rustls::crypto::ring::default_provider().install_default();

    let data_dir = args.data_dir.unwrap_or_else(settings::default_data_dir);
    std::fs::create_dir_all(&data_dir)
        .with_context(|| format!("création de {}", data_dir.display()))?;
    update::secure_data_dir(&data_dir);
    // Mise à jour interrompue pendant la bascule des dossiers (coupure, gel) :
    // finie ou défaite avant tout le reste (Windows).
    update::at_start(&data_dir);
    let settings = Settings::load(&data_dir)?;

    let kyber_dir = args
        .kyber_dir
        .or_else(|| settings.kyber_dir.clone())
        .or_else(settings::default_kyber_dir)
        .context("précisez le dossier de Kyber avec --kyber-dir")?;
    let config_path = kyber_dir.join("kyber_config.toml");
    if !config_path.exists() {
        tracing::warn!("{} introuvable : Kyber est-il installé ?", config_path.display());
    }
    let kyber = KyberConfig::new(config_path.clone(), data_dir.join("backups"));
    // Réglages, certificat ou clé de Kyber abîmés (gel du PC pendant une
    // mise à jour) : remis depuis une sauvegarde, avant tout le reste.
    let repairs = kyber_repair::repair(
        &kyber_repair::KyberFiles::of(&kyber),
        kyber_dir.parent().map(|d| d.join("kyber.prev")).filter(|d| d.is_dir()).as_deref(),
        &data_dir.join("backups"),
        &kyber_repair::cert_gen,
    );
    for r in &repairs {
        tracing::warn!("{}", r.log_line());
    }
    let settings = kyber_secrets_at_start(&kyber, settings, &data_dir);
    let listen: SocketAddr = args
        .listen
        .or_else(|| settings.listen.clone())
        .unwrap_or_else(|| settings::DEFAULT_LISTEN.to_string())
        .parse()
        .context("adresse d'écoute invalide")?;

    let service = service::platform();
    if service.is_simulated() {
        tracing::warn!("service Kyber simulé (pas sous Windows) : démarrer/arrêter ne fait rien");
    }

    // Cartes graphiques : liste et activité relevées en fond (flux en cours, console).
    gpu::start();
    // PyroWave : la carte qui encode a-t-elle un Vulkan qui convient ?
    pyrowave::warm_up(&kyber_dir);

    // Cartes réseau pour le réveil des apps : relues en fond, `info` lit la mémoire.
    wake::start();

    // Écran virtuel : nettoyage d'une session interrompue, puis surveillance.
    let display = display::Manager::new(data_dir.clone(), settings.virtual_display.clone());
    {
        let d = display.clone();
        tokio::task::spawn_blocking(move || d.recover()).await?;
    }
    display.clone().supervise();

    // Sortie audio virtuelle : même principe.
    let audio = audio::Router::new(data_dir.clone(), settings.virtual_audio.clone());
    {
        let a = audio.clone();
        tokio::task::spawn_blocking(move || a.recover()).await?;
    }
    audio.clone().supervise();

    // Certificat (créé au premier lancement) et annonce sur le réseau local.
    let (cert, key) = tls::ensure_certificate(&data_dir)?;
    let tls_fingerprint = tls::fingerprint(&cert);
    if let Some(fp) = &tls_fingerprint {
        tls::publish_fingerprint(fp, &kyber_dir);
    }
    // Les apps n'affichent que les consoles qui ont un serveur Kyber derrière.
    let kyber_ready = discovery::kyber_ready(args.announce_kyber, config_path.exists(), service.as_ref());
    let bonjour = if discovery::may_announce(args.no_announce, args.announce_kyber) {
        if !kyber_ready {
            tracing::warn!("pas de serveur Kyber utilisable : annoncée avec kyber=0, les apps ne la proposent pas");
        }
        discovery::announce(listen.port(), tls_fingerprint.as_deref(), kyber_ready)
    } else {
        tracing::info!("Admin d'essai : pas annoncé sur le réseau local");
        None
    };

    // Mises à jour : vérification de fond, et relance de l'icône après une installation.
    let updater = Arc::new(update::Updater::new(&data_dir));
    updater.clone().supervise();
    update::relaunch_tray_if_asked(&data_dir);

    // Jeton des routes locales : tiré maintenant, puis à chaque ouverture de session.
    let local_token = local_token::LocalToken::new(&data_dir);
    {
        let t = local_token.clone();
        tokio::task::spawn_blocking(move || t.renew()).await?;
    }
    local_token.clone().supervise();

    // Fil des événements : l'écran virtuel y annonce ce que la veille voit.
    let activity = Arc::new(activity::Activity::new(&data_dir));
    for r in &repairs {
        activity.event("warn", r.event());
    }
    if repairs.iter().any(kyber_repair::Repair::changed) {
        // Kyber a pu s'arrêter sur les fichiers abîmés : relancé avec les bons.
        tokio::spawn(async {
            let kyber = service::platform();
            match service::restart(kyber.as_ref()).await {
                Ok(()) => tracing::info!("Kyber relancé après la réparation de ses fichiers"),
                Err(e) => tracing::warn!("Kyber pas relancé après la réparation de ses fichiers : {e:#}"),
            }
        });
    }
    {
        let a = activity.clone();
        display.on_event(Arc::new(move |kind: &str, msg: i18n::Msg| a.event(kind, msg)));
    }

    // App ouverte au début des sessions : ses événements dans le fil, et la
    // fermeture de l'app d'un appareil qui n'est plus en session.
    let launcher = launch::Launcher::new(&data_dir);
    {
        let a = activity.clone();
        launcher.on_event(Arc::new(move |kind: &str, msg: i18n::Msg| a.event(kind, msg)));
    }
    launcher.clone().supervise(activity.clone());

    let state = AppState(Arc::new(Inner {
        auth: auth::Auth::new(data_dir.clone(), settings.admin_password_hash.clone()),
        kyber,
        display,
        audio,
        foreground: foreground::Watcher::new(&data_dir),
        preview: preview::Preview::new(&data_dir),
        activity,
        launcher,
        pairing: pairing::Pairing::new(),
        share: share::Share::new(),
        relay: relay::Relay::new(&data_dir),
        consoles: consoles::Consoles::default(),
        near: near::Near::open(&data_dir),
        passage: passage::Passage::open(&data_dir),
        wake_others: wake_others::WakeOthers::load(&data_dir),
        lend: lend::Lending::new(),
        friends: lend::Friends::load(&data_dir),
        invites: invites::Invites::load(&data_dir),
        rights: rights::Rights::load(&data_dir),
        accounts: accounts::Accounts::load(&data_dir),
        challenges: Default::default(),
        cuts: Default::default(),
            screens: screen::Screens::load(&data_dir),
        last_played: lend_last::LastPlayed::load(&data_dir),
        lend_history: lend::History::load(&data_dir),
        recording: recording::Recorder::new(),
        idle: idle::Idle::default(),
        local_token,
        updater: updater.clone(),
        station: station::Restarter::new(&data_dir),
        service,
        autostart: autostart::platform(),
        data_dir: data_dir.clone(),
        kyber_dir,
        settings: Mutex::new(settings),
        settings_saved: Mutex::new(0),
        settings_gen: std::sync::atomic::AtomicU64::new(0),
        restart_pending: AtomicBool::new(false),
        pending_access: access::PendingAccess::load(&data_dir),
        kyber_restart: tokio::sync::Mutex::new(()),
        preparing: AtomicUsize::new(0),
        ending: AtomicUsize::new(0),
        secure_cookies: !args.http,
        tls_fingerprint,
        listen_port: listen.port(),
    }));

    // Rôles des appareils : ceux d'avant la première fois, puis les comptes disparus oubliés.
    rights::at_start(&state);
    // Comptes KyberNow : clé d'essai épinglée en mode d'essai (KYBERNOW_ACCOUNT_TEST).
    accounts::start_test_mode(&state);
    // Comptes en attente : Kyber redémarre dès qu'il redevient libre.
    api::supervise_access(state.clone());
    invites_api::supervise(state.clone());
    // Partage : invités sans nouvelles, fin de la session de l'hôte.
    share_api::supervise(state.clone());
    // Relais : connecté seulement pour un partage ouvert ou l'accès hors de
    // chez soi ; ce qui en arrive est servi ici, sous sa garde.
    relay::supervise(state.clone(), relay::router(state.clone()));
    // Comptes KyberNow, lot 5 : le jeton d'enrôlement déposé par l'installateur.
    accounts::start_enroll(&state);
    // Prêt : codes et demandes échus, préavis, fins.
    lend_api::supervise(state.clone());
    screen::supervise(state.clone());
    passage::at_start(&state);
    near_api::supervise(state.clone());
    // Éveillé pendant une session, ou tant que le prêt est activé.
    awake::supervise(state.clone());
    #[cfg(target_os = "macos")]
    if mac::is_station() {
        mac::supervise();
    }
    // Consoles PlayStation du réseau : cherchées toutes les 30 s (docs/relais.md).
    consoles::supervise(state.clone());
    // Réveil entre ordinateurs : dit aux Stations présentées comment réveiller celui-ci.
    wake_others::supervise(state.clone(), bonjour.clone());
    // Enregistrement : état de Kyber, place libre, prêt, vieux fichiers effacés.
    recording::supervise(state.clone());

    let on_shutdown = state.clone();
    // Micro virtuel (docs/micro.md) : VB-CABLE installé après une mise à jour
    // qui l'apporte, s'il manque (Windows, une fois par version, sans bloquer).
    {
        let (kd, dd) = (state.kyber_dir.clone(), state.data_dir.clone());
        tokio::task::spawn_blocking(move || {
            micro::ensure_on_new_version(&kd, &dd);
            // Caméra de l'appareil : inscrite si une mise à jour ne l'a pas fait.
            camera_setup::ensure_registered(&kd, &dd);
        });
    }

    let app = Router::new()
        .merge(api::router(state.clone()))
        .fallback(web)
        .with_state(state);

    let handle = axum_server::Handle::new();
    let h = handle.clone();
    tokio::spawn(async move {
        shutdown.await;
        tracing::info!("arrêt de kyber-admin : écrans et son rendus à l'ordinateur");
        // Sans cela, un `Stop-Service` en pleine session laisserait le son sur
        // les haut-parleurs virtuels et les écrans éteints jusqu'au prochain
        // démarrage (où `recover` les rend).
        near_api::shutdown(&on_shutdown).await;
        let st = on_shutdown.clone();
        let _ = tokio::task::spawn_blocking(move || {
            awake::hold(awake::Hold::Nothing);
            st.foreground.stop();
            st.launcher.shutdown();
            st.display.shutdown();
            st.audio.shutdown();
        })
        .await;
        h.graceful_shutdown(Some(Duration::from_secs(5)));
    });

    if args.http {
        tracing::info!("kyber-admin en écoute sur http://{listen} (sans TLS)");
        axum_server::bind(listen).handle(handle).serve(app.into_make_service_with_connect_info::<SocketAddr>()).await?;
    } else {
        let tls = axum_server::tls_rustls::RustlsConfig::from_pem_file(cert, key).await?;
        tracing::info!("kyber-admin en écoute sur https://{listen}");
        axum_server::bind_rustls(listen, tls).handle(handle).serve(app.into_make_service_with_connect_info::<SocketAddr>()).await?;
    }
    Ok(())
}

#[cfg(test)]
mod first_launch_tests {
    /// Un mot de passe choisi dans Admin : la fenêtre du premier lancement ne se rouvre plus.
    #[test]
    fn le_premier_lancement_finit_avec_le_mot_de_passe() {
        let station = std::env::temp_dir().join(format!("kybernow-fin-premier-{}", std::process::id()));
        let data = station.join("admin");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(station.join("premier-lancement"), "").unwrap();
        std::fs::write(station.join("kybernow.json"), "{}").unwrap();
        std::fs::write(data.join("mot-de-passe"), "x").unwrap();
        super::end_first_launch(&data);
        assert!(!station.join("premier-lancement").exists() && !data.join("mot-de-passe").exists() && station.join("kybernow.json").exists());
        let _ = std::fs::remove_dir_all(station);
    }
}
