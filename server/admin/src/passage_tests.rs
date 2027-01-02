//! Une session passe d'un appareil à l'autre, face à une Station entière et à
//! un Kyber simulé (docs/envoyer.md, « Ce que les essais vérifient »).

use super::*;
use crate::rights_tests::{FakeKyber, fake_kyber};

const PREPARE: &str = "/api/stream/prepare";
const TAKE: &str = "/api/stream/near/take";

/// Le Mac (`trusted`) et l'iPad (`added`) : deux comptes ; `own` : le même.
struct Two {
    st: Station,
    kyber: FakeKyber,
    mac: Phone,
    ipad: Phone,
}

fn device_of(p: &Phone, name: &str) -> String {
    format!("id-{}", if name.is_empty() { p.user } else { name })
}

/// Le Mac est en session, avec son écran et son son, sa clé prouvée.
async fn two() -> Two {
    let st = ready();
    let kyber = fake_kyber(&st).await;
    let t = Two { st, kyber, mac: Phone::new(2, "trusted"), ipad: Phone::new(1, "added") };
    session(&t.st.s, &t.mac).await;
    let id = t.st.s.display.primary_screen().map(|(n, _)| crate::display::kyber_display_id(&n)).unwrap();
    t.kyber.shows(id.into(), "hevc", false);
    t
}

/// Cet appareil ouvre une session, puis prouve que c'est la sienne.
async fn session(s: &AppState, p: &Phone) -> Value {
    assert_eq!(s.display.status()["supported"], false, "un vrai écran virtuel : KYBERNOW_KYBER_PLIST=/dev/null");
    let body = json!({ "device": { "id": device_of(p, ""), "name": p.user, "kind": "laptop" }, "width": 2560, "height": 1440, "refresh": 120, "audio_channels": 2 });
    let (code, v) = call(s, Way::Lan, &Method::POST, PREPARE, &basic(p.user), &body.to_string()).await;
    assert_eq!(code, StatusCode::OK, "{v}");
    p.hello(s, &format!(r#","session":{}"#, v["near_session"])).await;
    v
}

async fn beats(s: &AppState, p: &Phone, more: Value) -> Value {
    let mut body = json!({ "device_id": device_of(p, "") });
    body.as_object_mut().unwrap().extend(more.as_object().cloned().unwrap_or_default());
    call(s, Way::Lan, &Method::POST, "/api/stream/heartbeat", &basic(p.user), &body.to_string()).await.1
}

/// `from` demande, `to` accepte ; l'iPad reçoit et ouvre. Rend la réponse d'`open`.
async fn opens(t: &Two, what: &str) -> Value {
    let s = &t.st.s;
    t.ipad.hello(s, "").await;
    let (from, to) = if what == "session" { (&t.mac, &t.ipad) } else { (&t.ipad, &t.mac) };
    let target = if what == "session" { json!(t.ipad.id()) } else { Value::Null };
    // Deux comptes qui ne se connaissent pas : « Continuer sur… » demande un premier accord.
    let (code, asked) = from.ask(s, json!({ "what": what, "to": target })).await;
    assert_eq!(code, StatusCode::OK, "{asked}");
    let (code, yes) = to.call(s, Method::POST, &format!("{ASKS}/{}/accept", asked["id"].as_str().unwrap()), "{}").await;
    assert_eq!(code, StatusCode::OK, "{yes}");
    let ready = if what == "session" { yes } else { mine(&t.ipad.hello(s, "").await, &asked["id"]) };
    assert_eq!(ready["image"], json!({ "codec": "hevc", "yuv444": false, "hdr": false }), "connu avant l'ouverture : {ready}");
    let (code, v) = t.ipad.call(s, Method::POST, "/api/stream/near/open", &json!({ "ticket": ready["ticket"] }).to_string()).await;
    assert_eq!(code, StatusCode::OK, "{v}");
    v
}

/// Cette demande-là, parmi celles de l'appareil : les finies y restent un moment.
fn mine(news: &Value, id: &Value) -> Value {
    news["asked"].as_array().unwrap().iter().find(|a| a["id"] == *id).cloned().unwrap_or_default()
}

fn take_body(v: &Value) -> String {
    json!({ "near": v["near"], "secret": v["secret"], "session": { "device": { "id": "id-added", "name": "Un autre nom", "kind": "tablet" }, "width": 2752, "height": 2064, "refresh": 120, "title": "jeu", "virtual_display": false } }).to_string()
}

async fn takes(s: &AppState, p: &Phone, v: &Value) -> (StatusCode, Value) {
    p.call(s, Method::POST, TAKE, &take_body(v)).await
}

fn claims(token: &Value) -> Value {
    let part = token.as_str().unwrap().split('.').nth(1).unwrap().to_string();
    serde_json::from_slice(&base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(part).unwrap()).unwrap()
}

/// L'iPad reprend la session du Mac : rien ne se ferme, et tout est à lui.
#[tokio::test]
async fn reprendre_ici_sans_rien_fermer() {
    let mut t = two().await;
    let v = opens(&t, "bring").await;
    let s = &t.st.s;
    assert_eq!(v["take_within"], 10);
    assert_eq!((v["from"].as_str(), &v["image"]["codec"]), (Some(s.activity.live().unwrap().name.as_str()), &json!("hevc")), "{v}");
    let look = claims(&v["kyber"]["token"]);
    assert_eq!((look["kn_role"].as_str(), &look["kn_held"], &look["kn_only_host"]), (Some("spectator"), &json!(true), &json!(true)), "{look}");
    let screen = s.display.primary_screen();
    let (code, got) = takes(s, &t.ipad, &v).await;
    assert_eq!((code, &got["taken"]), (StatusCode::OK, &json!(true)), "{got}");
    // Le même écran, le même son, à un autre.
    assert_eq!((s.display.primary_screen(), s.display.owned_by("id-added")), (screen, true));
    assert_eq!((&got["virtual_display"], &got["audio"]["routed"]), (&json!(true), &json!(true)), "{got}");
    assert_eq!(got["applied"]["width"], 2560, "{got}");
    let live = s.activity.live().unwrap();
    assert_eq!((live.device_id.as_str(), live.user.as_str(), live.name.as_str()), ("id-added", "added", s.rights.name_of("added").unwrap().as_str()), "le nom que la Station lui connaît");
    // Son jeton d'hôte est au nom du passage.
    let host = claims(&got["kyber_token"]["token"]);
    assert_eq!(host["sub"], live.kyber_name.as_str());
    assert!(live.kyber_name.starts_with("kn-suite-") && host["kn_role"].is_null(), "{host}");
    // L'ancien l'apprend, des deux façons, et ne tient plus rien.
    let news = t.mac.hello(s, "").await;
    assert_eq!(news["moved"]["near"], v["near"], "{news}");
    let beat = beats(s, &t.mac, json!({})).await;
    assert_eq!((&beat["end"], beat["moved"]["to"]["id"].as_str()), (&json!(true), Some(t.ipad.id().as_str())), "{beat}");
    assert!(beat["kyber_token"].is_null());
    assert!(t.kyber.cut_names().await.is_empty(), "pas avant que le nouveau ait l'image");
    // Il dit sa fin : rien n'est touché.
    let (_, end) = call(s, Way::Lan, &Method::POST, "/api/stream/end", &basic("trusted"), r#"{"device_id":"id-trusted"}"#).await;
    assert!(end["kept_for"].is_string() && s.display.owned_by("id-added"), "{end}");
    // Le nouveau a l'image de sa connexion d'hôte : l'ancien et le regard se ferment.
    let beat = beats(s, &t.ipad, json!({ "picture": true })).await;
    assert_eq!((&beat["active"], &beat["end"], beat["kyber_token"]["user"].as_str()), (&json!(true), &json!(false), Some(live.kyber_name.as_str())), "{beat}");
    settle(s).await;
    let cut = t.kyber.cut_names().await;
    assert!(cut.iter().any(|(n, ban)| n == "trusted" && *ban >= 120), "{cut:?}");
    assert!(cut.iter().any(|(n, _)| n.starts_with("kn-near-")) && !cut.iter().any(|(n, _)| n.starts_with("kn-suite-")), "{cut:?}");
}

/// Le Mac l'envoie : même passage, dans l'autre sens.
#[tokio::test]
async fn continuer_sur_un_autre_appareil() {
    let t = two().await;
    let s = &t.st.s;
    // Un premier accord, pour que le Mac voie l'iPad.
    t.ipad.hello(s, "").await;
    let (_, a) = t.ipad.ask(s, json!({ "what": "bring" })).await;
    t.mac.call(s, Method::POST, &format!("{ASKS}/{}/accept", a["id"].as_str().unwrap()), r#"{"keep":true}"#).await;
    t.ipad.call(s, Method::POST, &format!("{ASKS}/{}/stop", a["id"].as_str().unwrap()), "{}").await;
    let v = opens(&t, "session").await;
    let (code, got) = takes(s, &t.ipad, &v).await;
    assert_eq!(code, StatusCode::OK, "{got}");
    assert_eq!(s.activity.live().unwrap().device_id, "id-added");
}

/// Une réponse perdue : redemandé, `take` rend la même session.
#[tokio::test]
async fn take_redemande_rend_la_meme_reponse() {
    let t = two().await;
    let v = opens(&t, "bring").await;
    let s = &t.st.s;
    let (_, one) = takes(s, &t.ipad, &v).await;
    let name = s.activity.live().unwrap().kyber_name;
    let (code, two) = takes(s, &t.ipad, &v).await;
    assert_eq!((code, &two["taken"], two["kyber_token"]["user"].as_str()), (StatusCode::OK, &json!(true), one["kyber_token"]["user"].as_str()), "{two}");
    assert_eq!(s.activity.live().unwrap().kyber_name, name, "un seul passage");
    beats(s, &t.ipad, json!({ "picture": true })).await;
    assert_eq!(takes(s, &t.ipad, &v).await.0, StatusCode::OK, "même fini");
    // Par un autre appareil, ou depuis une page web : non.
    assert_eq!(takes(s, &t.mac, &v).await.0, StatusCode::NOT_FOUND);
    for way in [Way::Lan, Way::Tunnel] {
        let (code, _) = call(s, way, &Method::POST, TAKE, &basic("added"), &take_body(&v)).await;
        assert!(refused(code), "sans clé : {code}");
    }
}

/// La même chose, sous chaque sorte de compte : d'un appareil, tapé à la main, KyberNow.
#[tokio::test]
async fn take_redemande_sous_chaque_sorte_de_compte() {
    for kind in ["appareil", "à la main", "KyberNow"] {
        let mut t = two().await;
        if kind == "à la main" {
            t.st.s.kyber.upsert_user("inconnu", crate::rights_tests::PASSWORD).unwrap();
            t.ipad = Phone::new(1, "inconnu");
        } else if kind == "KyberNow" {
            let signer = crate::accounts::attach_for_tests(&t.st.s);
            t.ipad = Phone::account(&t.st.s, &signer, 1);
        }
        let v = opens(&t, "bring").await;
        let s = &t.st.s;
        let (code, one) = takes(s, &t.ipad, &v).await;
        assert_eq!(code, StatusCode::OK, "{kind} : {one}");
        let live = s.activity.live().unwrap();
        for _ in 0..2 {
            let (code, two) = takes(s, &t.ipad, &v).await;
            assert_eq!((code, two["kyber_token"]["user"].as_str()), (StatusCode::OK, Some(live.kyber_name.as_str())), "{kind} : {two}");
        }
        assert_eq!(s.activity.live().unwrap().device_id, live.device_id, "{kind}");
    }
}

/// Le même compte personnel garde son partage ; un autre, non, et la question le dit.
#[tokio::test]
async fn le_partage_ne_passe_qu_a_la_meme_personne() {
    for own in [false, true] {
        let mut t = two().await;
        if own {
            t.ipad = Phone::new(7, "trusted");
        }
        let s = &t.st.s;
        let (code, v) = call(s, Way::Lan, &Method::POST, "/api/share/open", &basic("trusted"), r#"{"device_id":"id-trusted"}"#).await;
        assert_eq!(code, StatusCode::OK, "{v}");
        s.recording.pretend(true);
        t.ipad.hello(s, "").await;
        let (_, a) = t.ipad.ask(s, json!({ "what": "bring" })).await;
        let question = t.mac.hello(s, "").await["ask"].clone();
        assert_eq!(question["stops"], if own { json!([]) } else { json!(["share", "recording"]) }, "{question}");
        t.mac.call(s, Method::POST, &format!("{ASKS}/{}/accept", a["id"].as_str().unwrap()), "{}").await;
        let ready = t.ipad.hello(s, "").await["asked"][0].clone();
        let (_, v) = t.ipad.call(s, Method::POST, "/api/stream/near/open", &json!({ "ticket": ready["ticket"] }).to_string()).await;
        let (code, got) = takes(s, &t.ipad, &v).await;
        assert_eq!(code, StatusCode::OK, "{got}");
        let live = s.activity.live().unwrap();
        assert_ne!(live.device_id, "id-trusted", "deux clés, deux appareils");
        assert_eq!((s.share.hosted_by(&live.device_id), s.share.is_open(), s.recording.active()), (own, own, own));
    }
}

/// Un Mac et un iPad qui se servent du même compte d'appareil (accès partagés
/// entre les siens) : deux appareils, à chaque signe de vie et dans les deux sens.
#[tokio::test]
async fn deux_appareils_du_meme_compte() {
    let mut t = two().await;
    t.ipad = Phone::new(7, "trusted");
    let s = t.st.s.clone();
    let says = async |claimed: &str| {
        let body = json!({ "device_id": claimed, "picture": true }).to_string();
        call(&s, Way::Lan, &Method::POST, "/api/stream/heartbeat", &basic("trusted"), &body).await.1
    };
    for turn in 0..4 {
        let v = opens(&t, "bring").await;
        // Chacun annonce le sien : le compte n'en connaît qu'un.
        let (here, gone) = if turn % 2 == 0 { ("ipad-de-lea", "id-trusted") } else { ("id-trusted", "ipad-de-lea") };
        let body = json!({ "near": v["near"], "secret": v["secret"], "session": { "device": { "id": here, "name": here } } }).to_string();
        let (code, got) = t.ipad.call(&s, Method::POST, TAKE, &body).await;
        assert_eq!(code, StatusCode::OK, "{turn} {got}");
        for _ in 0..2 {
            let (new, old) = (says(here).await, says(gone).await);
            assert!(new["end"] == false && new["active"] == true && new["moved"].is_null(), "{turn} {new}");
            assert_eq!(new["kyber_token"]["user"], got["kyber_token"]["user"]);
            assert!(old["end"] == true && old["moved"]["near"] == v["near"] && old["kyber_token"].is_null(), "{turn} {old}");
        }
        // La fin de l'ancien ne touche à rien.
        call(&s, Way::Lan, &Method::POST, "/api/stream/end", &basic("trusted"), &json!({ "device_id": gone }).to_string()).await;
        assert!(s.activity.live().is_some() && s.display.owned_by(&s.activity.live().unwrap().device_id));
        settle(&s).await;
        std::mem::swap(&mut t.mac, &mut t.ipad);
    }
    // Un troisième appareil du même compte n'en reçoit pas le jeton.
    s.activity.renamed(&s.activity.live().unwrap().device_id.clone(), "kn-suite-essai");
    let (here, other) = (says("id-trusted").await, says("ipad-de-lea").await);
    assert!(here["kyber_token"]["user"] == "kn-suite-essai" && other["kyber_token"].is_null(), "{here} {other}");
}

/// Un compte tapé à la main, et le même identifiant des deux côtés (un
/// appareil recopié sur un autre) : refusé, et la session reste où elle est.
#[tokio::test]
async fn deux_appareils_indiscernables_ne_se_passent_rien() {
    let st = ready();
    let s = st.s.clone();
    let _kyber = fake_kyber(&st).await;
    s.kyber.upsert_user("inconnu", crate::rights_tests::PASSWORD).unwrap();
    let (mac, ipad) = (Phone::new(2, "inconnu"), Phone::new(1, "inconnu"));
    session(&s, &mac).await;
    let near = json!({ "near": "essai", "secret": "essai", "session": { "device": { "id": "id-inconnu", "name": "iPad" } } }).to_string();
    let (code, got) = ipad.call(&s, Method::POST, TAKE, &near).await;
    assert_eq!((code, got["code"].as_str()), (StatusCode::CONFLICT, Some("unable")), "{got}");
    assert_eq!(s.activity.live().unwrap().device_id, "id-inconnu");
}

/// Revenir aussitôt, avant que l'ancienne connexion soit coupée : elle l'est
/// alors, et le compte n'est pas tenu dehors ensuite.
#[tokio::test]
async fn revenir_aussitot_ne_se_fait_pas_refuser() {
    let mut t = two().await;
    let v = opens(&t, "bring").await;
    let s = t.st.s.clone();
    takes(&s, &t.ipad, &v).await;
    t.kyber.cut_names().await;
    crate::passage::opens(&s, "id-trusted", "trusted").await;
    let cut = t.kyber.cut_names().await;
    assert_eq!(cut, [("trusted".to_string(), 1), ("trusted".to_string(), 0)]);
    // Plus rien ne le coupera au bout des trois secondes.
    crate::passage::part(&s, Some("id-added"));
    assert!(t.kyber.cut_names().await.is_empty());
    assert!(crate::passage::moved(&s, "id-trusted", "trusted").is_none());
}

/// Une connexion refusée en route ne fait pas oublier que la session est partie.
#[tokio::test]
async fn une_connexion_manquee_laisse_la_session_partie() {
    let t = two().await;
    let v = opens(&t, "bring").await;
    let s = t.st.s.clone();
    takes(&s, &t.ipad, &v).await;
    let bad = json!({ "device": { "id": "id-trusted", "name": "trusted" }, "width": 2560, "height": 1440, "refresh": 120, "screens": [] }).to_string();
    let (code, _) = call(&s, Way::Lan, &Method::POST, PREPARE, &basic("trusted"), &bad).await;
    assert!(!code.is_success());
    assert!(crate::passage::moved(&s, "id-trusted", "trusted").is_some());
}

/// Un retrait, un prêt ou un troisième appareil pendant le passage : ils gagnent.
#[tokio::test]
async fn ce_qui_arrive_pendant_le_passage_gagne() {
    // Accès retiré juste avant.
    let t = two().await;
    let v = opens(&t, "bring").await;
    let s = &t.st.s;
    cut::access(s, &cut::Who::Account("added".into()), cut::Why::Removed).await;
    let (code, got) = takes(s, &t.ipad, &v).await;
    assert!(refused(code) || code == StatusCode::NOT_FOUND || code == StatusCode::CONFLICT, "{code} {got}");
    assert_eq!(s.activity.live().unwrap().device_id, "id-trusted");
    // Une autre session se prépare.
    let t = two().await;
    let v = opens(&t, "bring").await;
    let s = &t.st.s;
    s.preparing.fetch_add(1, Ordering::SeqCst);
    assert_eq!(takes(s, &t.ipad, &v).await.0, StatusCode::CONFLICT);
    s.preparing.fetch_sub(1, Ordering::SeqCst);
    assert_eq!(s.activity.live().unwrap().device_id, "id-trusted");
    // On a demandé à l'ancien de finir : c'est un troisième qui vient.
    s.activity.claim("id-tiers", "legacy", "Télé");
    assert_eq!(takes(s, &t.ipad, &v).await.0, StatusCode::CONFLICT);
    // Le réglage coupé.
    let t = two().await;
    let v = opens(&t, "bring").await;
    let s = &t.st.s;
    s.near.offer(vec![What::Screen]);
    assert_eq!(takes(s, &t.ipad, &v).await.0, StatusCode::CONFLICT);
    assert_eq!(s.activity.live().unwrap().device_id, "id-trusted");
}

/// Un retrait arrivé pendant le geste n'est pas perdu : la session passée est coupée.
#[tokio::test]
async fn un_droit_perdu_apres_le_geste_coupe_la_session() {
    let mut t = two().await;
    let v = opens(&t, "bring").await;
    let s = t.st.s.clone();
    assert_eq!(takes(&s, &t.ipad, &v).await.0, StatusCode::OK);
    let live = s.activity.live().unwrap();
    t.kyber.cut_names().await;
    crate::passage::undo(&s, &live).await;
    assert!(s.activity.live().is_none() && s.display.status()["session"].is_null() && s.audio.status()["session"].is_null());
    assert!(t.kyber.cut_names().await.iter().any(|(n, ban)| *n == live.kyber_name && *ban > 100));
    // Et par la voie ordinaire : le compte retiré ferme ce nom-là aussi.
    let mut t = two().await;
    let v = opens(&t, "bring").await;
    let s = t.st.s.clone();
    takes(&s, &t.ipad, &v).await;
    let live = s.activity.live().unwrap();
    cut::access(&s, &cut::Who::Account("added".into()), cut::Why::Blocked).await;
    assert!(s.activity.live().unwrap().end_requested);
    assert!(t.kyber.cut_names().await.iter().any(|(n, _)| *n == live.kyber_name));
}

/// L'ancien qui sort de veille ne reprend pas la session ; la personne, si.
#[tokio::test]
async fn l_ancien_ne_la_reprend_pas_tout_seul() {
    let mut t = two().await;
    let v = opens(&t, "bring").await;
    let s = t.st.s.clone();
    takes(&s, &t.ipad, &v).await;
    beats(&s, &t.ipad, json!({ "picture": true })).await;
    t.kyber.cut_names().await;
    let body = |resume: bool| json!({ "device": { "id": "id-trusted", "name": "trusted" }, "width": 2560, "height": 1440, "refresh": 120, "resume": resume }).to_string();
    let (code, no) = call(&s, Way::Lan, &Method::POST, PREPARE, &basic("trusted"), &body(true)).await;
    assert_eq!((code, no["code"].as_str(), no["moved"]["near"].as_str()), (StatusCode::CONFLICT, Some("moved"), v["near"].as_str()), "{no}");
    assert!(!s.activity.live().unwrap().end_requested, "le nouveau ne s'en aperçoit pas");
    // Admin redémarre : l'ancien l'apprend encore, et le nouveau retrouve son nom.
    let name = s.activity.live().unwrap().kyber_name;
    let again = crate::passage::Passage::open(&t.st.dir);
    assert_eq!(again.name_of("id-added", "added"), Some(name));
    // La personne ouvre une session ici : elle le peut tout de suite, et Kyber lève son refus.
    s.activity.end("added", Some("id-added"), None);
    let (code, yes) = call(&s, Way::Lan, &Method::POST, PREPARE, &basic("trusted"), &body(false)).await;
    assert_eq!(code, StatusCode::OK, "{yes}");
    assert!(t.kyber.cut_names().await.contains(&("trusted".into(), 0)));
    assert!(t.mac.hello(&s, "").await["moved"].is_null() && crate::passage::moved(&s, "id-trusted", "trusted").is_none());
}

/// Un aller et retour, dix fois : jamais deux fois le même nom, rien qui reste.
#[tokio::test]
async fn dix_allers_et_retours() {
    let mut t = two().await;
    let s = t.st.s.clone();
    let mut names = std::collections::BTreeSet::new();
    for _ in 0..5 {
        for _ in 0..2 {
            let v = opens(&t, "bring").await;
            assert_eq!(takes(&s, &t.ipad, &v).await.0, StatusCode::OK);
            beats(&s, &t.ipad, json!({ "picture": true })).await;
            settle(&s).await;
            let live = s.activity.live().unwrap();
            assert!(names.insert(live.kyber_name.clone()) && s.display.owned_by(&live.device_id));
            std::mem::swap(&mut t.mac, &mut t.ipad);
        }
    }
    assert_eq!((names.len(), s.near.serving.lock().unwrap().len()), (10, 0));
    assert!(!s.audio.status()["session"].is_null());
}

/// Par le relais, rien : ni la demande, ni l'échange du jeton, ni la suite.
#[tokio::test]
async fn regarder_ne_passe_jamais_par_le_relais() {
    let t = two().await;
    let s = &t.st.s;
    let eye = r#","eye":true"#;
    t.ipad.hello(s, "").await;
    let (_, b) = t.ipad.ask(s, json!({ "what": "bring" })).await;
    t.mac.call(s, Method::POST, &format!("{ASKS}/{}/accept", b["id"].as_str().unwrap()), r#"{"keep":true}"#).await;
    t.ipad.call(s, Method::POST, &format!("{ASKS}/{}/stop", b["id"].as_str().unwrap()), "{}").await;
    t.mac.hello(s, eye).await;
    let there = t.ipad.hello(s, "").await["session"]["id"].clone();
    let far = async |path: &str, body: String| {
        let h = t.ipad.signed(s, Way::Tunnel, Method::POST, path, &body).await;
        call(s, Way::Tunnel, &Method::POST, path, &h, &body).await
    };
    let live = json!({ "what": "live", "to": there }).to_string();
    let (_, a) = t.ipad.call(s, Method::POST, ASKS, &live).await;
    t.mac.call(s, Method::POST, &format!("{ASKS}/{}/accept", a["id"].as_str().unwrap()), "{}").await;
    let news = t.mac.hello(s, eye).await;
    let _ = tokio::time::timeout(std::time::Duration::from_secs(1), t.mac.hello(s, &format!(r#"{eye},"tag":{}"#, news["tag"]))).await;
    let ready = mine(&t.ipad.hello(s, "").await, &a["id"]);
    let (code, v) = far("/api/stream/near/open", json!({ "ticket": ready["ticket"] }).to_string()).await;
    assert_eq!((code, v["code"].as_str()), (StatusCode::CONFLICT, Some("unable")), "{v}");
    assert!(s.near.serving.lock().unwrap().is_empty());
    // Ouvert chez soi, puis continué de loin : il finit au premier signe de vie.
    let (_, a) = t.ipad.call(s, Method::POST, ASKS, &live).await;
    t.mac.call(s, Method::POST, &format!("{ASKS}/{}/accept", a["id"].as_str().unwrap()), "{}").await;
    let news = t.mac.hello(s, eye).await;
    let _ = tokio::time::timeout(std::time::Duration::from_secs(1), t.mac.hello(s, &format!(r#"{eye},"tag":{}"#, news["tag"]))).await;
    let ready = mine(&t.ipad.hello(s, "").await, &a["id"]);
    let (code, v) = t.ipad.call(s, Method::POST, "/api/stream/near/open", &json!({ "ticket": ready["ticket"] }).to_string()).await;
    assert_eq!(code, StatusCode::OK, "{v}");
    let (_, beat) = far("/api/stream/near/beat", json!({ "near": v["near"], "secret": v["secret"] }).to_string()).await;
    assert!(beat["end"] == "stopped" && beat["token"].is_null(), "{beat}");
    // Et la demande elle-même, faite de loin.
    let hello = r#"{"device":{"id":"x","name":"x"},"can":["session","live"]}"#.to_string();
    far(NEAR, hello).await;
    assert_eq!(far(ASKS, live).await.1["code"], "unable");
}

/// Le HDR se demande à Kyber, jamais à l'écran : sous Windows, ce serait un
/// programme lancé à chaque fois, chaque seconde et au moment de passer.
#[test]
fn le_hdr_ne_lance_aucun_programme() {
    for source in [include_str!("passage.rs"), include_str!("near_api.rs")] {
        assert!(!source.contains(".display_hdr"), "crate::passage::image le dit");
    }
}

/// Une session en HDR ne se regarde pas.
#[tokio::test]
async fn regarder_ne_se_propose_pas_en_hdr() {
    let t = two().await;
    let s = &t.st.s;
    t.ipad.hello(s, "").await;
    let (_, b) = t.ipad.ask(s, json!({ "what": "bring" })).await;
    t.mac.call(s, Method::POST, &format!("{ASKS}/{}/accept", b["id"].as_str().unwrap()), r#"{"keep":true}"#).await;
    t.ipad.call(s, Method::POST, &format!("{ASKS}/{}/stop", b["id"].as_str().unwrap()), "{}").await;
    t.mac.hello(s, r#","eye":true"#).await;
    let there = t.ipad.hello(s, "").await["session"]["id"].clone();
    let id = s.display.primary_screen().map(|(n, _)| crate::display::kyber_display_id(&n)).unwrap();
    t.kyber.shows(id.into(), "hevc", true);
    assert_eq!(t.ipad.ask(s, json!({ "what": "live", "to": there })).await.1["code"], "unable");
    assert_eq!(t.ipad.hello(s, "").await["session"]["sees"], false);
}

/// L'image en direct, face à une Station entière : rien ne part avant que le
/// Mac ait lu qu'on le regarde, et l'œil attend que Kyber ait fermé.
#[tokio::test]
async fn regarder_depuis_l_accueil() {
    let t = two().await;
    let s = &t.st.s;
    let eye = r#","eye":true"#;
    // Un premier accord, pour que l'iPad voie le Mac.
    t.ipad.hello(s, "").await;
    let (_, b) = t.ipad.ask(s, json!({ "what": "bring" })).await;
    t.mac.call(s, Method::POST, &format!("{ASKS}/{}/accept", b["id"].as_str().unwrap()), r#"{"keep":true}"#).await;
    t.ipad.call(s, Method::POST, &format!("{ASKS}/{}/stop", b["id"].as_str().unwrap()), "{}").await;
    t.mac.hello(s, eye).await;
    let there = t.ipad.hello(s, "").await["session"].clone();
    assert!(there["sees"] == true && there["live"] == false, "{there}");
    let (code, a) = t.ipad.ask(s, json!({ "what": "live", "to": there["id"] })).await;
    assert_eq!(code, StatusCode::OK, "{a}");
    t.mac.call(s, Method::POST, &format!("{ASKS}/{}/accept", a["id"].as_str().unwrap()), "{}").await;
    let ready = mine(&t.ipad.hello(s, "").await, &a["id"]);
    assert_eq!(ready["image"]["codec"], "hevc");
    let ticket = json!({ "ticket": ready["ticket"] }).to_string();
    let open = async || t.ipad.call(s, Method::POST, "/api/stream/near/open", &ticket).await;
    let reads = async || {
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        assert!(s.near.serving.lock().unwrap().is_empty(), "rien ne part encore");
        let news = t.mac.hello(s, eye).await;
        assert_eq!(news["watched"][0]["id"], a["id"], "{news}");
        // Il revient avec cette réponse, et attend la suite.
        let _ = tokio::time::timeout(std::time::Duration::from_secs(1), t.mac.hello(s, &format!(r#"{eye},"tag":{}"#, news["tag"]))).await;
    };
    let ((code, v), _) = tokio::join!(open(), reads());
    assert_eq!((code, &v["what"], &v["take_within"]), (StatusCode::OK, &json!("live"), &Value::Null), "{v}");
    let look = claims(&v["kyber"]["token"]);
    assert_eq!((look["kn_role"].as_str(), &look["kn_only_host"]), (Some("spectator"), &json!(true)));
    // Il ne peut pas prendre la session avec ce regard-là.
    assert_eq!(takes(s, &t.ipad, &v).await.0, StatusCode::NOT_FOUND);
    // « Arrêter », depuis le Mac : Kyber ferme, puis l'œil s'en va.
    t.mac.call(s, Method::POST, &format!("{ASKS}/{}/stop", a["id"].as_str().unwrap()), "{}").await;
    settle(s).await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    settle(s).await;
    assert_eq!(t.mac.hello(s, eye).await["watched"], json!([]));
    assert_eq!(t.ipad.ask(s, json!({ "what": "live", "to": there["id"] })).await.1["code"], "unable");
}
