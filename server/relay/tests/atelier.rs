//! KYBERNOW_VITRINE : un relais local pour jouer les parcours dans un vrai navigateur, avec des
//! données fabriquées : deux Stations, les e-mails écrits dans un dossier au lieu de partir.
//! `tests/parcours.mjs` le lance ; à la main :
//! `KN_ATELIER=<dossier> cargo test --features vitrine --test atelier -- --ignored`.
//! Il s'arrête quand `<dossier>/fin` existe, ou au bout de dix minutes. Rien ne sort de la machine.
#![cfg(feature = "vitrine")]

mod common;

use std::path::PathBuf;
use std::time::Duration;

use common::*;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore]
async fn atelier() {
    let dir = PathBuf::from(std::env::var("KN_ATELIER").expect("KN_ATELIER"));
    std::fs::create_dir_all(dir.join("mails")).unwrap();
    // Un seul essai dans ce programme : personne d'autre ne lit l'environnement.
    unsafe { std::env::set_var("KYBERNOW_VITRINE_MAILS", dir.join("mails")) };
    let pki = pki();
    let data = dir.join("data");
    std::fs::write(dir.join("gestion"), "cheval agrafe pile").unwrap();
    let gestion = dir.join("gestion");
    let relay = relay(&pki, |cfg| {
        cfg.accounts.enabled = true;
        cfg.accounts.database = data.join("accounts.db");
        cfg.accounts.secret_key = data.join("secret.key");
        cfg.access.password_file = Some(gestion);
        cfg.limits.lookups_per_minute = 1000;
    })
    .await;
    let stations: Vec<FakeStation> = (0..2).map(|_| fake_station(relay_addr(&relay), pki.roots.clone(), false, Policy::default())).collect();
    let mut urls = Vec::new();
    for (station, name) in stations.iter().zip(["PC du bureau", "Station 3D"]) {
        station.joined().await;
        urls.push(station.agent.attach_code(name).await.unwrap().url);
    }
    let code = stations[0].agent.reserve(Some("305718")).await.unwrap();
    let state = serde_json::json!({ "domaine": DOMAIN, "port": relay.addr.port(), "rattacher": urls, "partage": code });
    std::fs::write(dir.join("etat.json"), state.to_string()).unwrap();
    for _ in 0..600 {
        if dir.join("fin").exists() {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}
