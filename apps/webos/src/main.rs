//! KyberNow Link pour les téléviseurs LG (webOS), voir apps/webos/README.md.

// Sans le téléviseur (captures), une partie de l'état ne sert pas.
#![cfg_attr(not(feature = "device"), allow(dead_code))]

mod accounts;
mod av_clock;
mod app;
mod away;
mod autotest;
mod crystal;
mod crystal_lend;
mod crystal_pads;
mod crystal_ps;
mod crystal_session;
mod crystal_settings;
mod crystal_steps;
mod hdr;
#[cfg(feature = "device")]
mod device;
mod i18n;
mod journal;
mod log_send;
mod mires;
mod model;
mod near;
mod shortcuts;
// Le générateur de captures (scripts/preview.sh) : sur l'ordinateur seulement, pas dans le binaire du téléviseur
// (WEBOS-23).
#[cfg(not(feature = "device"))]
mod preview;
mod ps;
mod station_offer;
mod ui;
mod welcome;

use kybernow_ui::computer;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // Les écrans de la 0.90 demandés par le banc (tests/maquettes/vitrine/CONTRAT.md).
    #[cfg(feature = "vitrine")]
    if let Ok(list) = std::env::var("KYBERNOW_VITRINE_LISTE") {
        println!("{} écrans", kybernow_ui::vitrine::run(std::path::Path::new(&list)));
        return;
    }
    #[cfg(not(feature = "device"))]
    if let Some(i) = args.iter().position(|a| a == "--preview") {
        let dir = args.get(i + 1).cloned().unwrap_or_else(|| "preview".into());
        let lang = args.get(i + 2).cloned().unwrap_or_else(|| "fr".into());
        preview::run(std::path::Path::new(&dir), &lang);
        return;
    }
    #[cfg(feature = "device")]
    device::run(&args);
}

/// Identifiant de l'app sur webOS (appinfo.json).
pub const APP_ID: &str = match option_env!("KYBERNOW_APP_ID") {
    // L'app d'essai (`scripts/build.sh --essai`), à côté de la vraie.
    Some(id) => id,
    None => "fr.leslignesclaires.kybernow",
};
/// Où ses réglages se gardent : sous `HOME`, en mode développeur, sinon ici. L'app d'essai a les siens et ne lit pas ceux de la
/// vraie.
pub const FOLDERS: [&str; 3] = match option_env!("KYBERNOW_APP_ID") {
    Some(_) => ["kybernow-essai", "/media/developer/temp/kybernow-essai", "/tmp/kybernow-essai"],
    None => ["conf", "/media/developer/temp/kybernow", "/tmp/kybernow"],
};
