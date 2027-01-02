//! Ce que rend la fin d'une session, et ce qu'elle laisse : la base du passage
//! d'un appareil à l'autre (docs/envoyer.md). Écrits avant lui ; ils passent
//! sans changement après.

use super::*;

const PREPARE: &str = "/api/stream/prepare";
const BEAT: &str = "/api/stream/heartbeat";
const END: &str = "/api/stream/end";

/// L'écran et le son simulés, jamais ceux de cette machine.
fn safe(s: &AppState) {
    assert_eq!(s.display.status()["supported"], false, "un vrai écran virtuel : KYBERNOW_KYBER_PLIST=/dev/null");
}

fn via(client: &str) -> Via {
    Via { kind: StreamKind::AdminTls, client: client.into() }
}

/// L'appareil de ce rôle ouvre sa session, avec son écran et son son.
async fn opens(s: &AppState, who: &str) -> Value {
    safe(s);
    let body = json!({
        "device": { "id": format!("id-{who}"), "name": who, "kind": "tablet" },
        "width": 1600, "height": 900, "refresh": 60, "audio_channels": 2,
    });
    let (code, v) = call(s, Path::Lan, &Method::POST, PREPARE, &basic(who), &body.to_string()).await;
    assert_eq!(code, StatusCode::OK, "{v}");
    assert_eq!((&v["virtual_display"], &v["audio"]["routed"]), (&json!(true), &json!(true)), "{v}");
    v
}

async fn says(s: &AppState, who: &str, uri: &str) -> Value {
    let (code, v) = call(s, Path::Lan, &Method::POST, uri, &basic(who), &json!({ "device_id": format!("id-{who}") }).to_string()).await;
    assert_eq!(code, StatusCode::OK, "{v}");
    v
}

/// L'hôte partage son écran, et Léa le regarde. Rend son identifiant.
async fn shares(s: &AppState, who: &str) -> String {
    let (code, v) = call(s, Path::Lan, &Method::POST, "/api/share/open", &basic(who), &json!({ "device_id": format!("id-{who}") }).to_string()).await;
    assert_eq!(code, StatusCode::OK, "{v}");
    let join = json!({ "code": v["code"], "name": "Léa", "device": "ipad-lea", "app": "ios" }).to_string();
    let (code, v) = call(s, Path::Lan, &Method::POST, "/api/share/join", &HeaderMap::new(), &join).await;
    assert_eq!(code, StatusCode::OK, "{v}");
    v["guest"].as_str().unwrap().to_string()
}

fn screen_and_sound(s: &AppState) -> (bool, bool) {
    (!s.display.status()["session"].is_null(), !s.audio.status()["session"].is_null())
}

/// La fin que demande l'app rend tout : écran, son, partage, relais.
#[tokio::test]
async fn la_fin_ordinaire_rend_tout() {
    let st = station();
    let s = &st.s;
    let mut kyber = fake_kyber(&st).await;
    opens(s, "trusted").await;
    let guest = shares(s, "trusted").await;
    s.relay.grant_device(&via("a"), "id-trusted", "trusted");
    s.relay.grant_guest(&via("b"), &guest);
    assert_eq!(screen_and_sound(s), (true, true));
    assert!(s.display.owned_by("id-trusted") && s.share.hosted_by("id-trusted"));

    let v = says(s, "trusted", END).await;
    assert_eq!((&v["ok"], &v["display_restored"], &v["audio_restored"]), (&json!(true), &json!(true), &json!(true)), "{v}");
    assert!(v["kept_for"].is_null() && v["error"].is_null(), "{v}");
    assert_eq!(screen_and_sound(s), (false, false));
    assert!(s.activity.live().is_none() && !s.share.is_open());
    assert_eq!((s.relay.authorized("a"), s.relay.authorized("b")), (false, false));
    assert_eq!(kyber.closed().await.0, format!("kn-guest-{guest}"), "l'invité est coupé");
    assert!(kyber.closed.try_recv().is_err(), "l'hôte, lui, ferme sa connexion lui-même");
    assert_eq!(s.activity.summary()["last"]["device_id"], "id-trusted");
    // Redite, elle ne fait rien de plus.
    let v = says(s, "trusted", END).await;
    assert_eq!((&v["ok"], screen_and_sound(s)), (&json!(true), (false, false)), "{v}");
}

/// Un appareil remplacé se déconnecte après coup : rien de ce qui est au
/// nouveau ne bouge, même quand l'ancien n'avait pas répondu.
#[tokio::test]
async fn un_appareil_remplace_ne_touche_a_rien() {
    let st = station();
    let s = &st.s;
    let _kyber = fake_kyber(&st).await;
    opens(s, "trusted").await;
    shares(s, "trusted").await;
    // L'ancien se tait : le nouveau passe quand même, au bout de 7 s.
    opens(s, "added").await;
    assert!(s.display.owned_by("id-added") && !s.share.is_open(), "le partage de l'ancien s'est arrêté");
    shares(s, "added").await;
    s.relay.grant_device(&via("n"), "id-added", "added");

    let beat = says(s, "trusted", BEAT).await;
    assert_eq!((&beat["active"], &beat["end"]), (&json!(false), &json!(false)), "{beat}");
    let v = says(s, "trusted", END).await;
    assert_eq!(v["kept_for"], "added", "{v}");
    assert_eq!(screen_and_sound(s), (true, true));
    assert_eq!(s.activity.live().map(|l| l.device_id).as_deref(), Some("id-added"));
    assert!(s.share.hosted_by("id-added") && s.relay.authorized("n"));
    let beat = says(s, "added", BEAT).await;
    assert_eq!((&beat["active"], &beat["end"]), (&json!(true), &json!(false)), "{beat}");
}

/// L'ancien répond : il finit, et c'est un écran neuf qu'a le nouveau.
#[tokio::test]
async fn l_ancien_finit_quand_on_le_lui_demande() {
    let st = station();
    let s = &st.s;
    let _kyber = fake_kyber(&st).await;
    opens(s, "trusted").await;
    let old = {
        let s = s.clone();
        tokio::spawn(async move {
            while says(&s, "trusted", BEAT).await["end"] != true {
                tokio::time::sleep(std::time::Duration::from_millis(30)).await;
            }
            says(&s, "trusted", END).await
        })
    };
    let began = std::time::Instant::now();
    opens(s, "added").await;
    assert!(began.elapsed() < std::time::Duration::from_secs(4), "sans attendre les 7 s");
    let v = old.await.unwrap();
    assert!(v["kept_for"].is_null(), "sa propre session : {v}");
    assert_eq!((s.display.owned_by("id-added"), screen_and_sound(s)), (true, (true, true)));
}

/// L'enregistrement est à l'ordinateur : Kyber l'arrête quand plus aucun hôte
/// n'est là, et Admin l'apprend. La fin de la session ne l'arrête pas d'elle-même.
#[tokio::test]
async fn un_enregistrement_finit_avec_kyber_pas_avec_l_app() {
    let st = station();
    let s = &st.s;
    let _kyber = fake_kyber(&st).await;
    opens(s, "trusted").await;
    s.recording.pretend(true);
    assert_eq!(says(s, "trusted", BEAT).await["recording"]["active"], true);
    says(s, "trusted", END).await;
    assert!(s.recording.active(), "Admin ne l'arrête pas lui-même");
    crate::recording::supervise(s.clone());
    tokio::time::timeout(std::time::Duration::from_secs(6), async {
        while s.recording.active() {
            tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        }
    })
    .await
    .expect("Kyber dit qu'il n'enregistre plus");
}

/// Une app 0.13.5 : rien de neuf dans ce qu'on lui répond tant que rien de
/// neuf n'arrive, et sa fin marche comme avant.
#[tokio::test]
async fn une_app_d_avant_ne_voit_rien_de_neuf() {
    let st = station();
    let s = &st.s;
    let _kyber = fake_kyber(&st).await;
    let keys = |v: &Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    let v = opens(s, "trusted").await;
    assert!(v["kyber_token"].is_null() && v["taken"].is_null(), "{v}");
    let beat = says(s, "trusted", BEAT).await;
    assert_eq!(keys(&beat), ["active", "displays", "end", "mode", "mode_policy", "recording"], "{beat}");
    assert_eq!(says(s, "trusted", END).await["display_restored"], true);
    // Sans corps du tout, comme les toutes premières : le compte suffit.
    let old = json!({ "width": 1280, "height": 720, "refresh": 60 }).to_string();
    let (code, v) = call(s, Path::Lan, &Method::POST, PREPARE, &basic("added"), &old).await;
    assert_eq!(code, StatusCode::OK, "{v}");
    let (code, v) = call(s, Path::Lan, &Method::POST, BEAT, &basic("added"), "").await;
    assert_eq!((code, &v["active"]), (StatusCode::OK, &json!(true)), "{v}");
    let (code, v) = call(s, Path::Lan, &Method::POST, END, &basic("added"), "").await;
    assert_eq!((code, &v["display_restored"]), (StatusCode::OK, &json!(true)), "{v}");
    assert!(s.activity.live().is_none());
}

/// L'app disparaît : sa session tombe après 20 s sans signe de vie, et son
/// partage avec elle.
#[tokio::test]
async fn une_app_disparue_ne_tient_plus_rien() {
    let st = station();
    let s = &st.s;
    let _kyber = fake_kyber(&st).await;
    opens(s, "trusted").await;
    shares(s, "trusted").await;
    s.activity.silent_since(19);
    assert!(s.activity.live().is_some());
    s.activity.silent_since(21);
    assert!(s.activity.live().is_none());
    assert_eq!(s.activity.summary()["last"]["device_id"], "id-trusted");
    crate::share_api::supervise(s.clone());
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while s.share.is_open() {
            tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        }
    })
    .await
    .expect("la veille ferme le partage");
    // Elle revient : même appareil, nouvelle session.
    opens(s, "trusted").await;
    assert!(s.display.owned_by("id-trusted"));
}
