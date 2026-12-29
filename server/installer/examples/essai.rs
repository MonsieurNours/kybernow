//! Joue une vraie installation de la Station, sans fenêtre et avec des options
//! choisies : pour les essais dans une machine virtuelle, jamais livré.
//!
//! ```text
//! essai.exe <Setup.exe> [garder] [ecran] [manettes] [son]
//! essai.exe ouvre <adresse>
//! ```
//!
//! Sans option, aucun pilote : une machine virtuelle ARM n'a pas ceux du PC.
//! Écrit chaque événement sur une ligne JSON ; code 0 : installée, 1 : échec.

use std::sync::Arc;

use kybernow::events::{Emit, InstallRequest};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(setup) = args.first().map(std::path::PathBuf::from) else {
        eprintln!("usage : essai <Setup.exe> [garder] [ecran] [manettes] [son]");
        std::process::exit(2);
    };
    // `essai.exe ouvre <adresse>` : le navigateur, comme l'ouvre la fenêtre.
    if args[0] == "ouvre" {
        return kybernow::sys::open_url(args.get(1).map_or("", String::as_str));
    }
    let has = |name: &str| args.iter().any(|a| a == name);
    let emit: Emit = Arc::new(|event| println!("{}", serde_json::to_string(&event).unwrap_or_default()));
    let info = kybernow::checks::run(&emit);
    let keep = has("garder");
    let ports = info.existing.as_ref().filter(|_| keep).map_or((info.stream_port, info.console_port), |e| (e.stream_port, e.console_port));
    let request = InstallRequest {
        user: "kybernow".into(),
        password: if keep { String::new() } else { kybernow::quiet::random_password() },
        stream_port: ports.0,
        console_port: ports.1,
        virtual_display: has("ecran"),
        gamepads: has("manettes"),
        virtual_audio: has("son"),
        microphone: false,
        max_performance: false,
        start_with_windows: true,
        keep_settings: keep,
    };
    let result = kybernow::install::run_install(&request, &info, &setup, &emit);
    println!("{}", match &result { Ok(reboot) => format!("installée, redémarrage : {reboot}"), Err(e) => format!("échec : {e:#}") });
    std::process::exit(i32::from(result.is_err()));
}
