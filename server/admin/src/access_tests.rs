//! Essais de la fin d'un accès ([`crate::cut`]) et de la clé prouvée à chaque
//! appel ([`crate::device_key`]).

use kybernow_tunnel::device::{CHALLENGE_HEADER, Call, PROOF_HEADER};

use super::*;
use crate::cut::{self, Who as Cut, Why};
use crate::device_key::proved;

const FINGERPRINT: &str = "sha256:AB:CD";
const CONTEXT: &str = "kn-essai/1";

fn station_with_fingerprint() -> Station {
    let mut st = station();
    std::sync::Arc::get_mut(&mut st.s.0).unwrap().tls_fingerprint = Some(FINGERPRINT.into());
    st
}

fn via(client: &str) -> Via {
    Via { kind: StreamKind::AdminTls, client: client.into() }
}

/// Un client du relais tient plusieurs autorisations : en retirer une garde les autres.
#[tokio::test]
async fn une_autorisation_se_retire_seule() {
    let st = station();
    let relay = &st.s.relay;
    relay.grant_device(&via("a"), "tablette", "added");
    relay.grant_device(&via("a"), "tablette", "added");
    relay.grant_guest(&via("a"), "g1");
    relay.revoke_guest("g1");
    assert!(relay.authorized("a"), "la tablette reste");
    relay.grant_guest(&via("a"), "g1");
    cut::access(&st.s, &Cut::Account("added".into()), Why::Blocked).await;
    assert_eq!(relay.granted_guest("a").as_deref(), Some("g1"), "l'invité reste");
    relay.revoke_guest("g1");
    assert!(!relay.authorized("a"));
}

/// Chaque cas ferme ce qu'il doit fermer par le relais, et rien d'autre.
#[tokio::test]
async fn chaque_cas_ferme_les_bons_acces() {
    let st = station();
    let s = &st.s;
    let account = format!("{}abc", crate::accounts::KYBER_USER);
    // (qui, [appareil, appareil d'un compte KyberNow, invité, console d'un appareil, console d'un compte])
    let cases = [
        (Cut::Account("added".into()), [false, true, true, false, true]),
        (Cut::Account(account.clone()), [true, false, true, true, true]),
        (Cut::KyberNow, [true, false, true, true, false]),
        (Cut::Relay, [false; 5]),
        (Cut::Away, [false, false, true, false, false]),
        (Cut::Everyone, [false, false, true, true, true]),
    ];
    for (who, kept) in cases {
        s.relay.grant_device(&via("a"), "ce-qu-il-annonce", "added");
        s.relay.grant_device(&via("b"), "ce-qu-il-annonce", &account);
        s.relay.grant_guest(&via("c"), "g1");
        s.relay.grant_console(&via("a"), "added");
        s.relay.grant_console(&via("b"), "kn-entree");
        cut::access(s, &who, Why::Off).await;
        let left = [s.relay.authorized("a"), s.relay.authorized("b"), s.relay.authorized("c"), s.relay.console_authorized("a"), s.relay.console_authorized("b")];
        assert_eq!(left, kept, "{who:?}");
    }
}

/// Un appareil d'un compte KyberNow annonce l'identifiant qu'il veut : bloqué,
/// il perd quand même le relais ; la session d'un autre appareil du compte reste.
#[tokio::test]
async fn un_appareil_bloque_perd_le_relais() {
    let st = station();
    let s = &st.s;
    let k = crate::accounts::attach_for_tests(s);
    let mut kyber = fake_kyber(&st).await;
    let ids: Vec<String> = ["dev-un", "dev-deux"]
        .iter()
        .map(|d| {
            let headers = account(s, &k, d, &[Right::Session]);
            crate::accounts::session_owner(s, &headers).0.unwrap()
        })
        .collect();
    let user = s.accounts.entries().iter().find(|e| e.id == ids[0]).map(|e| crate::accounts::kyber_user(&e.account)).unwrap();
    let open = || {
        s.relay.grant_device(&via("un"), "dev-un", &user);
        s.relay.grant_device(&via("deux"), "dev-deux", &user);
    };
    // Celui qui est bloqué n'est pas en session : l'autre continue.
    s.activity.begin(Some(info("dev-deux", "deux")), &user, None, None);
    s.activity.owned_by("dev-deux", Some(ids[1].clone()), None);
    kyber.connect(&user, None);
    open();
    cut::access(s, &Cut::Entry(ids[0].clone()), Why::Blocked).await;
    assert_eq!((s.relay.authorized("un"), s.relay.authorized("deux")), (false, true));
    assert!(!s.activity.live().unwrap().end_requested);
    // Celui qui est bloqué est en session : elle finit.
    open();
    cut::access(s, &Cut::Entry(ids[1].clone()), Why::Blocked).await;
    assert!(!s.relay.authorized("deux"));
    assert!(s.activity.live().unwrap().end_requested);
    assert_eq!(kyber.closed().await.0, user);
}

/// Un prêt commence : la session finit, et son dernier jeton ne la ramène pas
/// pendant le prêt ; à la fin, l'hôte revient sans attendre.
#[tokio::test]
async fn un_pret_ferme_tout_puis_rend_la_place() {
    let st = station();
    let s = &st.s;
    // Personne en session : ce que les appareils tiennent d'autre finit aussi.
    s.relay.grant_near(&via("b"), "kn-near-1", "added");
    s.relay.grant_guest(&via("c"), "g1");
    cut::access(s, &Cut::Everyone, Why::Lent).await;
    assert_eq!((s.relay.authorized("b"), s.relay.authorized("c")), (false, true), "l'ami du prêt, lui, est un invité");
    let mut kyber = fake_kyber(&st).await;
    s.activity.begin(Some(info("id-trusted", "trusted")), "trusted", None, None);
    s.relay.grant_device(&via("a"), "id-trusted", "trusted");
    let ends = {
        let s = s.clone();
        tokio::spawn(async move {
            while !s.activity.live().is_some_and(|l| l.end_requested) {
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
            assert!(s.relay.authorized("a"), "le temps de finir");
            s.activity.end("trusted", Some("id-trusted"), None)
        })
    };
    cut::access(s, &Cut::Everyone, Why::Lent).await;
    assert!(ends.await.unwrap());
    assert!(!s.relay.authorized("a"));
    let (user, ban) = kyber.closed().await;
    assert!(user == "trusted" && ban > 100, "{user} {ban}");
    cut::lift_loan(s).await;
    assert_eq!(kyber.closed().await, ("trusted".to_string(), 0));
    // Un appareil retiré pendant le prêt ne revient pas avec sa fin.
    cut::access(s, &Cut::Account("trusted".into()), Why::Blocked).await;
    assert_eq!(kyber.closed().await.0, "trusted");
    s.activity.begin(Some(info("id-trusted", "trusted")), "trusted", None, None);
    s.activity.end("trusted", Some("id-trusted"), None);
    cut::access(s, &Cut::Everyone, Why::Lent).await;
    cut::lift_loan(s).await;
    assert!(kyber.closed.try_recv().is_err());
}

/// Kyber muet, puis redémarré : l'ordre lui est redit tant qu'un jeton vaut.
#[tokio::test]
async fn kyber_reentend_ce_qu_il_a_manque_ou_oublie() {
    let st = station();
    let s = &st.s;
    cut::access(s, &Cut::Account("added".into()), Why::Blocked).await;
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    let mut kyber = fake_kyber(&st).await;
    cut::repeat(s).await;
    assert_eq!(kyber.closed().await.0, "added", "muet au premier ordre");
    cut::repeat(s).await;
    assert!(kyber.closed.try_recv().is_err(), "fait, et Kyber n'a pas bougé");
    s.service.stop().unwrap();
    s.service.start().unwrap();
    cut::repeat(s).await;
    let (user, ban) = kyber.closed().await;
    assert!(user == "added" && ban > 100, "il a oublié ses refus : {ban}");
    cut::forget(s, "added");
    s.service.stop().unwrap();
    s.service.start().unwrap();
    cut::repeat(s).await;
    assert!(kyber.closed.try_recv().is_err(), "débloqué");
}

/// Une session passée d'un appareil à l'autre porte un autre nom dans Kyber :
/// on décide sur le compte et l'entrée, on ferme ce nom-là.
#[tokio::test]
async fn une_session_renommee_se_coupe_aussi() {
    let st = station();
    let s = &st.s;
    let k = crate::accounts::attach_for_tests(s);
    let entry = crate::accounts::session_owner(s, &account(s, &k, "dev-un", &[Right::Session])).0.unwrap();
    let user = s.accounts.entries().iter().find(|e| e.id == entry).map(|e| crate::accounts::kyber_user(&e.account)).unwrap();
    let mut kyber = fake_kyber(&st).await;
    let cases = [
        (Cut::Entry(entry.clone()), Why::Blocked),
        (Cut::Account(user.clone()), Why::Blocked),
        (Cut::Account(user.clone()), Why::Removed),
        (Cut::KyberNow, Why::Detached),
    ];
    for (who, why) in cases {
        s.activity.begin(Some(info("dev-un", "un")), &user, None, None);
        s.activity.owned_by("dev-un", Some(entry.clone()), None);
        s.activity.renamed("dev-un", "kn-near-7");
        cut::access(s, &who, why).await;
        assert!(s.activity.live().unwrap().end_requested, "{who:?}");
        let closed = [kyber.closed().await.0, kyber.closed().await.0];
        assert!(closed.contains(&"kn-near-7".to_string()) && closed.contains(&user), "{who:?} : {closed:?}");
        s.activity.end(&user, Some("dev-un"), None);
    }
    // Une app qui n'écoute pas, sous ce nom-là aussi.
    s.activity.begin(Some(info("dev-un", "un")), &user, None, None);
    s.activity.renamed("dev-un", "kn-near-7");
    s.activity.request_end();
    s.activity.end_asked_long_ago();
    cut::overdue(s).await;
    let closed = [kyber.closed().await.0, kyber.closed().await.0];
    assert!(closed.contains(&"kn-near-7".to_string()) && closed.contains(&user), "{closed:?}");
}

/// Une session passée d'un appareil à l'autre, puis reprise par un troisième :
/// son nom et son compte se ferment. Le même compte peut revenir aussitôt, et
/// l'ordre ne se redit pas sur lui.
#[tokio::test]
async fn la_reprise_ferme_le_nom_et_le_compte() {
    let st = station();
    let s = &st.s;
    let mut kyber = fake_kyber(&st).await;
    let passed = || {
        s.activity.begin(Some(info("id-trusted", "trusted")), "trusted", None, None);
        s.activity.renamed("id-trusted", "kn-near-7");
        s.activity.live().unwrap()
    };
    for by in ["added", "trusted"] {
        cut::replaced(s, &passed(), by).await;
        let closed = [kyber.closed().await, kyber.closed().await];
        assert_eq!(closed, [("kn-near-7".to_string(), 0), ("trusted".to_string(), 0)], "par {by}");
    }
    // Kyber muet : redit pour le nom seulement, jamais pour le compte de celui qui arrive.
    let port = |p: u16| s.kyber.apply(&std::collections::BTreeMap::from([("network.port".to_string(), Some(json!(p)))])).unwrap();
    let mute = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    port(mute.local_addr().unwrap().port());
    cut::replaced(s, &passed(), "trusted").await;
    drop(mute);
    let mut kyber = fake_kyber(&st).await;
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    cut::repeat(s).await;
    assert_eq!(kyber.closed().await.0, "kn-near-7");
    cut::repeat(s).await;
    assert!(kyber.closed.try_recv().is_err(), "rien pour le compte du nouveau");
}

/// Plus de confiance : la session continue.
#[tokio::test]
async fn un_droit_baisse_ne_ferme_pas_la_session() {
    let st = station();
    let s = &st.s;
    s.relay.grant_device(&via("a"), "id-trusted", "trusted");
    s.activity.begin(Some(info("id-trusted", "trusted")), "trusted", None, None);
    cut::access(s, &Cut::Account("trusted".into()), Why::RightLost).await;
    assert!(s.relay.authorized("a") && !s.activity.live().unwrap().end_requested);
}

/// Une app à qui l'on demande de finir et qui n'écoute pas : plus
/// d'autorisation renouvelée, puis coupée.
#[tokio::test]
async fn une_app_qui_n_ecoute_pas_est_coupee() {
    let st = station();
    let s = &st.s;
    let mut kyber = fake_kyber(&st).await;
    s.activity.begin(Some(info("id-trusted", "trusted")), "trusted", None, None);
    s.activity.request_end();
    cut::overdue(s).await;
    assert!(s.activity.live().is_some(), "elle a le temps de finir");
    let beat = json!({ "device_id": "id-trusted" }).to_string();
    crate::api::beat_stream(s, "trusted", Some("id-trusted".into()), Some(via("a")), beat.as_bytes());
    assert!(!s.relay.authorized("a"), "un signe de vie ne prolonge plus rien");
    s.activity.end_asked_long_ago();
    cut::overdue(s).await;
    assert!(s.activity.live().is_none());
    assert_eq!(kyber.closed().await.0, "trusted");
}

fn signed(mut h: HeaderMap, key: &DeviceKey, call: &Call) -> HeaderMap {
    h.insert(PROOF_HEADER, key.call_proof(call).parse().unwrap());
    h.insert(CHALLENGE_HEADER, format!("{}.{}", call.challenge, call.number).parse().unwrap());
    h
}

async fn ask_challenge(s: &AppState, path: Path, h: &HeaderMap, key: &DeviceKey) -> String {
    let body = json!({ "key": base64::engine::general_purpose::STANDARD.encode(key.public()) }).to_string();
    let (status, answer) = call(s, path, &Method::POST, "/api/device/challenge", h, &body).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    answer["challenge"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn un_appel_se_prouve_avec_la_cle_de_l_appareil() {
    let st = station_with_fingerprint();
    let s = &st.s;
    let key = DeviceKey::from_seed(&DeviceKey::new_seed()).unwrap();
    let other = DeviceKey::from_seed(&DeviceKey::new_seed()).unwrap();
    let h = basic("added");
    let check = |h: &HeaderMap, path: &str| proved(s, h, &Method::POST, path, b"{}", CONTEXT).map_err(|r| (r.status.as_u16(), r.code));
    let bad = Err((403, "bad_proof"));
    let again = Err((401, "challenge"));
    for path in [Path::Lan, Path::Tunnel] {
        let challenge = ask_challenge(s, path, &h, &key).await;
        let c = Call { context: CONTEXT, station: FINGERPRINT, challenge: &challenge, number: 1, method: "POST", path: "/api/x", body: b"{}" };
        assert_eq!(check(&h, "/api/x"), again, "sans preuve");
        assert_eq!(check(&signed(h.clone(), &key, &Call { station: "sha256:EF", ..c }), "/api/x"), bad, "faite pour une autre Station");
        assert_eq!(check(&signed(h.clone(), &key, &c), "/api/y"), bad, "faite pour une autre route");
        assert_eq!(check(&signed(h.clone(), &other, &c), "/api/x"), again, "le défi d'une autre clé");
        assert_eq!(check(&signed(basic("legacy"), &key, &c), "/api/x"), again, "le défi d'un autre compte");
        let ok = check(&signed(h.clone(), &key, &c), "/api/x").unwrap();
        assert_eq!((ok.user.as_str(), ok.code, ok.entry), ("added", key.code(), None));
        assert_eq!(check(&signed(h.clone(), &key, &c), "/api/x"), again, "rejouée");
        assert!(check(&signed(h.clone(), &key, &Call { number: 2, ..c }), "/api/x").is_ok());
    }
    // Une page d'Admin n'a pas de clé.
    let body = json!({ "key": "x" }).to_string();
    let (status, _) = call(s, Path::Lan, &Method::POST, "/api/device/challenge", &admin_cookie(s), &body).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

/// Un compte KyberNow : la clé de l'appel est celle de son jeton.
#[tokio::test]
async fn un_compte_kybernow_garde_sa_cle() {
    let st = station_with_fingerprint();
    let s = &st.s;
    let k = crate::accounts::attach_for_tests(s);
    let key = DeviceKey::from_seed(&DeviceKey::new_seed()).unwrap();
    let other = DeviceKey::from_seed(&DeviceKey::new_seed()).unwrap();
    let h = proven(crate::accounts::token_headers(s, &k, "acc_lea", "dev-un", &[Right::Session]), &key);
    for (signer, ok) in [(&key, true), (&other, false)] {
        let challenge = ask_challenge(s, Path::Tunnel, &h, signer).await;
        let c = Call { context: CONTEXT, station: FINGERPRINT, challenge: &challenge, number: 1, method: "GET", path: "/api/x", body: b"" };
        let got = proved(s, &signed(h.clone(), signer, &c), &Method::GET, "/api/x", b"", CONTEXT);
        assert_eq!(got.is_ok(), ok);
        if let Ok(p) = got {
            assert!(p.entry.is_some() && p.user.starts_with(crate::accounts::KYBER_USER));
        }
    }
}

/// Un appareil prend la main pendant qu'un prêt commence : il est coupé aussi,
/// comme tout ce que Kyber voit, sauf l'ami.
#[tokio::test]
async fn un_pret_coupe_aussi_qui_arrive_pendant_ce_temps() {
    let st = station();
    let s = &st.s;
    let who = crate::lend::Who::new("Léa", "ipad", "ios", false, crate::lend::Kind::Code, None);
    let loan = s.lend.begin(who, None, crate::lend::Steam::Friend, None).unwrap();
    let mut kyber = fake_kyber(&st).await;
    kyber.connect("legacy", None);
    kyber.connect(&loan.kyber_user(), None);
    s.activity.begin(Some(info("id-trusted", "trusted")), "trusted", None, None);
    let swap = {
        let s = s.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            s.activity.end("trusted", Some("id-trusted"), None);
            s.activity.begin(Some(info("id-added", "added")), "added", None, None);
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            assert!(s.activity.live().unwrap().end_requested, "à lui aussi");
            s.activity.end("added", Some("id-added"), None);
        })
    };
    cut::access(s, &Cut::Everyone, Why::Lent).await;
    swap.await.unwrap();
    let mut closed = [kyber.closed().await.0, kyber.closed().await.0, kyber.closed().await.0];
    closed.sort();
    assert_eq!(closed, ["added", "legacy", "trusted"]);
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert!(kyber.closed.try_recv().is_err(), "pas l'ami");
}

/// Reprise de main : l'app muette est fermée dans Kyber, sans refus ; un prêt
/// commencé pendant l'attente ferme la porte à l'arrivant.
#[tokio::test]
async fn la_reprise_de_main_ferme_l_app_muette() {
    let body = json!({ "device": { "id": "id-added", "name": "added" }, "virtual_display": false, "width": 1280, "height": 720, "refresh": 60 }).to_string();
    let both = [false, true].map(|lent| {
        let body = body.clone();
        async move {
            let st = station();
            let s = &st.s;
            let mut kyber = fake_kyber(&st).await;
            s.activity.begin(Some(info("id-trusted", "trusted")), "trusted", None, None);
            if lent {
                let s = s.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                    let who = crate::lend::Who::new("Léa", "ipad", "ios", false, crate::lend::Kind::Code, None);
                    s.lend.begin(who, None, crate::lend::Steam::Friend, None).unwrap();
                });
            }
            let (status, answer) = call(s, Path::Lan, &Method::POST, "/api/stream/prepare", &basic("added"), &body).await;
            assert_eq!(kyber.closed().await, ("trusted".to_string(), 0));
            if lent {
                assert_eq!(status, StatusCode::CONFLICT, "{answer}");
            }
            assert_eq!(s.activity.live().is_some_and(|l| l.user == "added"), !lent, "{answer}");
        }
    });
    let [a, b] = both;
    tokio::join!(a, b);
}

/// Kyber ne garde que le dernier refus dit : un plus court n'écourte jamais un
/// plus long, d'où qu'il vienne. Et un ordre jamais fait n'est pas abandonné.
#[tokio::test]
async fn un_refus_court_n_ecourte_pas_un_long() {
    let st = station();
    let s = &st.s;
    let mut kyber = fake_kyber(&st).await;
    cut::access(s, &Cut::Account("trusted".into()), Why::Blocked).await;
    assert!(kyber.closed().await.1 > 100);
    s.activity.begin(Some(info("id-trusted", "trusted")), "trusted", None, None);
    let live = s.activity.live().unwrap();
    cut::replaced(s, &live, "added").await;
    assert!(kyber.closed().await.1 > 100, "reprise de main");
    s.activity.request_end();
    s.activity.end_asked_long_ago();
    cut::overdue(s).await;
    assert!(kyber.closed().await.1 > 100, "app qui n'écoute pas");
    // Débloqué : le suivant est court de nouveau.
    cut::forget(s, "trusted");
    cut::replaced(s, &live, "added").await;
    assert_eq!(kyber.closed().await.1, 0);
}

/// Le réseau d'un appareil coupe pendant qu'un autre voulait la main, puis
/// l'autre renonce : revenu, le premier n'est plus prié de finir.
#[tokio::test]
async fn qui_revient_apres_un_renoncement_continue() {
    let st = station();
    let a = &st.s.activity;
    let begin = || a.begin(Some(info("id-trusted", "trusted")), "trusted", None, None);
    begin();
    {
        let _other = a.waits();
        a.claim("id-added", "added", "Tablette");
        begin();
        let live = a.live().unwrap();
        assert!(live.end_requested && live.taking_over.is_some(), "l'autre attend toujours");
    }
    assert!(a.live().unwrap().end_requested, "il n'est pas encore revenu");
    begin();
    let live = a.live().unwrap();
    assert!(!live.end_requested && live.end_since.is_none() && live.taking_over.is_none());
}

/// « Terminer » dans Admin : l'appareil a beau se préparer de nouveau, la fin
/// tient, et il est coupé à l'heure ; même si un autre voulait aussi la main.
#[tokio::test]
async fn une_fin_demandee_par_admin_tient() {
    for other in [false, true] {
        let st = station();
        let s = &st.s;
        let mut kyber = fake_kyber(&st).await;
        let begin = || s.activity.begin(Some(info("id-trusted", "trusted")), "trusted", None, None);
        begin();
        if other {
            // Il a demandé la main, puis renoncé.
            let _waits = s.activity.waits();
            s.activity.claim("id-added", "added", "Tablette");
        }
        assert!(s.activity.request_end());
        s.activity.end_asked_long_ago();
        for _ in 0..3 {
            begin();
        }
        let live = s.activity.live().unwrap();
        assert!(live.end_requested && live.end_since == Some(0) && live.taking_over.is_none(), "{other}");
        cut::overdue(s).await;
        assert!(s.activity.live().is_none());
        assert_eq!(kyber.closed().await.0, "trusted");
    }
}

/// Un refus tient pendant tout le prêt ; hors d'un prêt, il passe.
#[tokio::test]
async fn un_refus_dure_autant_que_le_pret() {
    let st = station();
    let s = &st.s;
    let mut kyber = fake_kyber(&st).await;
    let who = crate::lend::Who::new("Léa", "ipad", "ios", false, crate::lend::Kind::Code, None);
    s.lend.begin(who, None, crate::lend::Steam::Friend, None).unwrap();
    kyber.connect("added", None);
    cut::access(s, &Cut::Everyone, Why::Lent).await;
    cut::access(s, &Cut::Account("legacy".into()), Why::Blocked).await;
    kyber.closed().await;
    kyber.closed().await;
    for _ in 0..2 {
        cut::left_for_tests(s, std::time::Duration::from_secs(20));
        cut::repeat(s).await;
        let (user, ban) = kyber.closed().await;
        assert!(user == "added" && ban > 100, "{user} {ban}");
        assert!(kyber.closed.try_recv().is_err(), "un compte bloqué n'est pas tenu par le prêt");
    }
}

/// Un ordre resté à faire tombe avec le Kyber qui avait la session.
#[tokio::test]
async fn un_kyber_redemarre_n_a_plus_rien_a_fermer() {
    let st = station();
    let s = &st.s;
    s.service.start().unwrap();
    let live = {
        s.activity.begin(Some(info("id-trusted", "trusted")), "trusted", None, None);
        s.activity.live().unwrap()
    };
    // Kyber ne répond pas comme il faut : l'ordre reste à faire.
    let mute = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    s.kyber.apply(&std::collections::BTreeMap::from([("network.port".to_string(), Some(json!(mute.local_addr().unwrap().port())))])).unwrap();
    cut::replaced(s, &live, "added").await;
    let mut kyber = fake_kyber(&st).await;
    s.service.stop().unwrap();
    s.service.start().unwrap();
    cut::left_for_tests(s, std::time::Duration::ZERO);
    cut::repeat(s).await;
    assert!(kyber.closed.try_recv().is_err(), "celui qui revient n'est pas coupé");
    drop(mute);
}

/// Un ordre court que Kyber, muet, n'a pas exécuté se redit après son délai.
#[tokio::test]
async fn un_ordre_pas_fait_reste_a_faire() {
    let st = station();
    let s = &st.s;
    // Quelqu'un écoute sur son port, sans répondre.
    let mute = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    s.kyber.apply(&std::collections::BTreeMap::from([("network.port".to_string(), Some(json!(mute.local_addr().unwrap().port())))])).unwrap();
    s.activity.begin(Some(info("id-trusted", "trusted")), "trusted", None, None);
    s.activity.request_end();
    s.activity.end_asked_long_ago();
    cut::overdue(s).await;
    assert!(s.activity.live().is_none(), "Admin n'attend pas Kyber");
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    cut::repeat(s).await;
    drop(mute);
    let mut kyber = fake_kyber(&st).await;
    cut::repeat(s).await;
    assert_eq!(kyber.closed().await.0, "trusted");
    cut::repeat(s).await;
    assert!(kyber.closed.try_recv().is_err());
}
