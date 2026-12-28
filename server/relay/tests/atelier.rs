//! KYBERNOW_VITRINE : un relais local pour jouer les parcours dans un vrai navigateur, avec des
//! données fabriquées : deux Stations, les e-mails écrits dans un dossier au lieu de partir.
//! `tests/parcours.mjs` le lance ; à la main :
//! `KN_ATELIER=<dossier> cargo test --features vitrine --test atelier -- --ignored`.
//! Il s'arrête quand `<dossier>/fin` existe, ou au bout de dix minutes. Rien ne sort de la machine.
#![cfg(feature = "vitrine")]

mod common;

use std::path::PathBuf;
use std::time::Duration;

use common::{relay as relay_with, *};
use kybernow_relay::approval::{Approvals, Arrival, Kind, Status};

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
    let relay = relay_with(&pki, |cfg| {
        cfg.accounts.enabled = true;
        cfg.accounts.database = data.join("accounts.db");
        cfg.accounts.secret_key = data.join("secret.key");
        cfg.access.password_file = Some(gestion);
        cfg.access.managers = vec!["camille@exemple.org".into()];
        cfg.access.approval = true;
        cfg.access.database = data.join("appareils.db");
        cfg.limits.lookups_per_minute = 1000;
    })
    .await;
    // Relais à appareils approuvés : les deux premières Stations sont acceptées d'office ; une
    // troisième et une app attendent dans la gestion.
    let approvals = Approvals::open(&data.join("appareils.db")).unwrap();
    let stations: Vec<FakeStation> = (0..3).map(|_| fake_station(relay_addr(&relay), pki.roots.clone(), false, Policy::default())).collect();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let mut accepted = 0;
    while accepted < 2 {
        for d in approvals.list().unwrap().into_iter().filter(|d| d.status == Status::Pending) {
            approvals.decide(&d.code, Status::Accepted, now).unwrap();
            accepted += 1;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let mut urls = Vec::new();
    for (station, name) in stations.iter().zip(["PC du bureau", "Station 3D", "PC d’Olga"]) {
        station.joined().await;
        urls.push(station.agent.attach_code(name).await.unwrap().url);
    }
    let _waiting = fake_station(relay_addr(&relay), pki.roots.clone(), false, Policy::default());
    approvals.arrive(&Arrival { code: "KQ7M-4XPA", kind: Kind::App, name: "Portable de <Nadia>", version: "0.90", ip: "192.0.2.7" }, now - 240).unwrap();
    // « Ouvrir Admin » mène à l'ordinateur lui-même : Admin à distance est allumé sur le troisième.
    stations[2].agent.admin_status(kybernow_tunnel::AdminInfo { remote_admin: true, ..Default::default() });
    // Un second relais, où l'on se connecte seulement par un fournisseur d'identité (faux, dans ce programme).
    unsafe { std::env::set_var("KYBERNOW_VITRINE_IDP", "nora@leslignes.fr") };
    let data = dir.join("sso");
    let strict = relay_with(&pki, |cfg| {
        cfg.accounts.enabled = true;
        cfg.accounts.database = data.join("accounts.db");
        cfg.accounts.secret_key = data.join("secret.key");
        cfg.accounts.sso = vec![kybernow_relay::accounts::sso::faux::config(&["leslignes.fr"], true, true)];
    })
    .await;
    let code = stations[0].agent.reserve(Some("305718")).await.unwrap();
    let state = serde_json::json!({ "domaine": DOMAIN, "port": relay.addr.port(), "rattacher": urls, "partage": code, "admin": stations[2].id(), "sso": strict.addr.port() });
    std::fs::write(dir.join("etat.json"), state.to_string()).unwrap();
    for _ in 0..600 {
        if dir.join("fin").exists() {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}
