//! Une Station pour les essais lancés à la main face à un relais local : le vrai relais (`relay.rs`), le vrai
//! certificat (`relay_tls.rs`), la vraie page de l'écran. Ni annonce sur le réseau, ni écran, ni son touchés.
//!
//! `server/relay/tests/repetition/` s'en sert ; à la main :
//! `KN_ESSAI_DOSSIER=<dossier> KN_ESSAI_RELAIS=<domaine> cargo test station_d_essai -- --ignored`.
//!
//! - `KN_ESSAI_JOINDRE` et `KN_ESSAI_AUTORITE` : où joindre ce relais, et l'autorité de son certificat ;
//! - `KYBERNOW_ACME_DIRECTORY` : l'autorité de test qui donne le certificat de la Station (celui de l'autorité
//!   elle-même dans `KN_ESSAI_AUTORITE_ACME`) ; sans elle, un certificat signé par lui-même ;
//! - `KYBERNOW_KYBER_ADDR`, `KYBERNOW_KYBER_FINGERPRINT`, `KYBERNOW_KYBER_KEY` : un vrai Kyber, pour l'image.
//!
//! `<dossier>/etat.json` dit où elle en est ; elle s'arrête quand `<dossier>/fin` existe. Relancée sur le même
//! dossier, c'est la même Station.

use std::path::PathBuf;
use std::time::Duration;

use kybernow_tunnel::StationIdentity;
use serde_json::json;

use crate::AppState;
use crate::screen_keys::{Person, Target, Usage};

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "demande un relais local (server/relay/tests/repetition)"]
async fn station_d_essai() {
    let dir = PathBuf::from(env("KN_ESSAI_DOSSIER").expect("KN_ESSAI_DOSSIER"));
    let domain = env("KN_ESSAI_RELAIS").expect("KN_ESSAI_RELAIS");
    // Jamais le vrai relais, même par erreur : un domaine réservé aux essais (RFC 2606).
    assert!(domain.ends_with(".test"), "un relais d'essai, en « .test »");
    let _ = tracing_subscriber::fmt().with_ansi(false).try_init();
    let data = dir.join("station");
    std::fs::create_dir_all(data.join("relay").join("tls")).unwrap();
    if !data.join("kyber_config.toml").exists() {
        std::fs::write(data.join("kyber_config.toml"), "").unwrap();
    }
    let (cert, _) = crate::tls::ensure_certificate(&data).unwrap();
    let id = StationIdentity::load_or_create(&data.join("relay").join("station.key")).unwrap().id().to_string();
    if env("KYBERNOW_ACME_DIRECTORY").is_none() {
        let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
        let cert = rcgen::CertificateParams::new(vec![format!("{id}.station.{domain}")]).unwrap().self_signed(&key).unwrap();
        std::fs::write(data.join("relay").join("tls").join("cert.pem"), format!("{}{}", key.serialize_pem(), cert.pem())).unwrap();
    }
    let s = AppState::for_tests(data.clone(), Box::new(crate::service::Simulated::default())).with_tls_fingerprint(&crate::tls::fingerprint(&cert).unwrap());
    *s.settings.lock().unwrap() = crate::settings::Settings::load(&data).unwrap();
    s.update_settings(|st| {
        (st.relay.server, st.relay.remote_access) = (Some(domain.clone()), true);
        st.recording.folder = Some(dir.join("videos"));
    })
    .unwrap();
    s.kyber.set_jwt_secret(&env("KYBERNOW_KYBER_KEY").unwrap_or_else(|| "cle-d-essai".into())).unwrap();
    crate::relay::supervise(s.clone(), crate::relay::router(s.clone()));
    crate::screen::supervise(s.clone());

    let (mut attach, mut add) = (None, None);
    while !dir.join("fin").exists() {
        let account = s.settings.lock().unwrap().account.clone();
        let held = s.screens.keys.view(None);
        if !account.attached() {
            if attach.is_none() {
                attach = s.relay.attach_code("Ordinateur d'essai").await.ok().map(|c| c.url);
            }
        } else if held.as_array().is_some_and(Vec::is_empty) {
            // Comme « Ajouter une clé » dans Admin : le certificat d'abord, puis le lien.
            s.screens.want_certificate();
            if let (None, Some(name), Some(owner)) = (&add, crate::remote_keys::e2e_name(&s), &account.owner) {
                let person = Person { account: owner.id.clone(), name: owner.name.clone() };
                let code = s.accounts.remote_keys.new_enroll(Target { person: Some(person), usage: Usage::Screen });
                add = Some(format!("https://{name}/api/login/key/add#code={code}"));
            }
        }
        // Sur place, l'hôte confirme.
        for key in held.as_array().into_iter().flatten().filter(|k| k["confirmed"] == false) {
            s.screens.keys.confirm(key["id"].as_str().unwrap(), |k| s.accounts.remote_keys.keep(k)).unwrap();
        }
        let state = json!({
            "id": id,
            "joint": s.relay.joined_agent().is_some(),
            "rattachee": account.attached(),
            "rattacher": attach,
            "certificat": s.relay.tls.status(),
            "cle": add,
            "cles": held,
            "en_cours": s.activity.live().map(|l| l.user),
        });
        std::fs::write(dir.join("etat.neuf"), state.to_string()).unwrap();
        std::fs::rename(dir.join("etat.neuf"), dir.join("etat.json")).unwrap();
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}
