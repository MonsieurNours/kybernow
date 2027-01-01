use super::*;
use crate::console::tests::fake_admin_saying;

const STATION: common::Nonce = [2; 32];

fn device() -> DeviceInfo {
    DeviceInfo { id: "appareil-1".into(), name: "Télé du salon".into(), kind: "tv".into(), os: "".into(), app: "".into() }
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn begun() -> (u16, &'static str, &'static str) {
    (200, "", leak(format!(r#"{{"id":"ab12","commit":"{}"}}"#, common::commitment(&STATION))))
}

fn given(nonce: &common::Nonce) -> (u16, &'static str, &'static str) {
    (200, "", leak(format!(r#"{{"nonce":"{}","expires_in":300}}"#, common::to_hex(nonce))))
}

fn console(port: u16) -> Console {
    Console::guest("127.0.0.1", port, None)
}

/// La valeur que l'app a envoyée, d'après les requêtes reçues.
fn sent(seen: &std::sync::Mutex<Vec<(String, String)>>) -> common::Nonce {
    let seen = seen.lock().unwrap();
    assert!(seen[0].0.starts_with("POST /api/pair/start HTTP"), "{}", seen[0].0);
    assert!(seen[1].0.starts_with("POST /api/pair/start/ab12 HTTP"), "{}", seen[1].0);
    let body: serde_json::Value = serde_json::from_str(seen[1].0.split_once('\n').unwrap().1).unwrap();
    common::from_hex(body["nonce"].as_str().unwrap()).unwrap()
}

#[test]
fn le_code_vient_de_l_empreinte_vue() {
    let (port, seen, fp) = fake_admin_saying(|_| vec![begun(), given(&STATION)]);
    let PairBegin::Ready(asked) = console(port).pair_ask(&device(), false).unwrap() else { panic!("échange réussi") };
    assert_eq!((asked.id.as_str(), &asked.fingerprint), ("ab12", &fp));
    let app = sent(&seen);
    assert_eq!(asked.code, common::code(&fp, &app, &STATION, "appareil-1", "Télé du salon").unwrap());
    // Un autre ordinateur, avec les mêmes valeurs, calcule un autre code.
    let other = kybernow_tunnel::id::fingerprint(b"autre");
    assert_ne!(asked.code, common::code(&other, &app, &STATION, "appareil-1", "Télé du salon").unwrap());
}

/// Tout ce qui n'est pas un échange réussi mène à la comparaison de l'empreinte, sans qu'aucun code parte.
#[test]
fn sinon_on_compare_l_empreinte() {
    for answers in [
        vec![(404, "", "{}")],
        vec![(401, "", "{}")],
        vec![(426, "", "{}")],
        vec![(500, "", "")],
        vec![(200, "", "<html>")],
        vec![(200, "", r#"{"id":"../x","commit":"00"}"#)],
        vec![begun(), (410, "", "{}")],
        vec![begun(), (200, "", r#"{"nonce":"00"}"#)],
        vec![begun(), given(&[3; 32])],
    ] {
        let calls = answers.len();
        let (port, seen, fp) = fake_admin_saying(|_| answers);
        assert_eq!(console(port).pair_ask(&device(), false).unwrap(), PairBegin::Old { fingerprint: fp });
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), calls);
        assert!(seen.iter().all(|(r, _)| !r.contains("/api/pair/request") && !r.contains("\"code\"")));
    }
}

#[test]
fn trop_de_demandes_ou_pas_de_reponse_restent_des_erreurs() {
    let (port, _, _) = fake_admin_saying(|_| vec![(429, "", r#"{"error":"trop"}"#)]);
    assert!(matches!(console(port).pair_ask(&device(), false), Err(ConsoleError::Http { status: 429, .. })));
    let (port, _, _) = fake_admin_saying(|_| vec![begun(), (0, "", "")]);
    assert!(matches!(console(port).pair_ask(&device(), false), Err(ConsoleError::Network(_))));
    // L'empreinte annoncée n'est pas celle présentée.
    let (port, _, _) = fake_admin_saying(|_| vec![begun()]);
    let wrong = Console::guest("127.0.0.1", port, Some(kybernow_tunnel::id::fingerprint(b"autre")));
    assert!(matches!(wrong.pair_ask(&device(), false), Err(ConsoleError::CertificateChanged { .. })));
}

/// L'ancien code ne part que vers une empreinte comparée.
#[test]
fn ancienne_station() {
    let old = PairBegin::Old { fingerprint: String::new() };
    let same = |b: &PairBegin| std::mem::discriminant(b) == std::mem::discriminant(&old);
    let (port, seen, fp) = fake_admin_saying(|_| vec![(404, "", "{}"), (404, "", "{}"), (404, "", "{}"), (200, "", r#"{"id":"vieux"}"#)]);
    // « Comparée » sans empreinte attendue, ou une empreinte seulement annoncée : rien ne part.
    assert!(same(&console(port).pair_ask(&device(), true).unwrap()));
    let pinned = Console::guest("127.0.0.1", port, Some(fp.clone()));
    assert!(same(&pinned.pair_ask(&device(), false).unwrap()));
    assert!(seen.lock().unwrap().iter().all(|(r, _)| !r.contains("/api/pair/request")));
    let PairBegin::Ready(asked) = pinned.pair_ask(&device(), true).unwrap() else { panic!("demande faite") };
    assert_eq!((asked.id.as_str(), &asked.fingerprint, asked.code.len()), ("vieux", &fp, 6));
    assert!(seen.lock().unwrap()[3].0.contains(&format!("\"code\":\"{}\"", asked.code)));
}

/// Comparée ou non, une Station à jour calcule le code.
#[test]
fn comparee_et_a_jour() {
    let (port, _, fp) = fake_admin_saying(|_| vec![begun(), given(&STATION)]);
    let pinned = Console::guest("127.0.0.1", port, Some(fp));
    assert!(matches!(pinned.pair_ask(&device(), true).unwrap(), PairBegin::Ready(a) if a.id == "ab12"));
}
