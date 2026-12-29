//! SSO et comptes (docs/relais-prive-et-sso.md, 6), avec un faux fournisseur : une session SSO vaut
//! double authentification, déconnexion = KyberNow + SSO, « Lier à {fournisseur} », comptes suspendus
//! et supprimés par le gestionnaire du relais.

use kybernow_tunnel::access::{Right, Rights, Use, Verifier};
use serde_json::{Value, json};

use super::lot2::{api, attach, linked, station};
use super::sso::{claims, depart, param, world_sso};
use super::*;
use crate::accounts::sso::tests::FakeIdp;

/// Le retour du fournisseur après `depart` : la réponse du relais.
fn retour(b: &mut Browser, url: &str) -> Reply {
    b.get(&format!("/compte/sso/retour?state={}&code=bon", param(url, "state")))
}

/// Connexion par le fournisseur (`sub`, adresse) dans ce navigateur.
fn sso_sign_in(w: &World, idp: &FakeIdp, b: &mut Browser, sub: &str, email: &str) {
    let mut c = claims(sub, email);
    c["auth_time"] = json!(w.now());
    *idp.claims.lock().unwrap() = c;
    let url = depart(b, idp, "/compte/sso/0?lang=fr");
    let r = retour(b, &url);
    assert_eq!(r.status, 303, "{:?}", r.html);
}

/// L'adresse vers laquelle mène une page « Vers {fournisseur} » (rafraîchissement).
fn refresh_target(r: &Reply) -> String {
    between(html(r), "content=\"0;url=", "\"").replace("&amp;", "&")
}

/// Connecte une app depuis ce navigateur (fenêtre du système) : son jeton porteur.
pub(super) fn connect_app(w: &World, b: &mut Browser) -> String {
    let q = "?lang=fr&appareil=Mac";
    let r = b.get(&format!("/compte/connexion{q}&retour=kybernow://compte&etat=e1"));
    assert_eq!(location(&r), format!("/compte/connecter-appareil{q}&etat=e1"));
    let r = b.post(&format!("/compte/connecter-appareil{q}"), &[("action", "connecter"), ("etat", "e1")]);
    let code = between(html(&r), "kybernow://compte?code=", "&").to_string();
    let r = api(w, true, "/v1/devices/token", None, json!({ "code": code }));
    assert_eq!(r.status, 200, "{:?}", r.body);
    r.body["token"].as_str().unwrap().to_string()
}

fn rights_of(w: &World, token: &str, st: &str) -> Vec<String> {
    let r = api(w, false, "/v1/computers", Some(token), Value::Null);
    assert_eq!(r.status, 200);
    let list = r.body["computers"].as_array().unwrap().clone();
    let c = list.iter().find(|c| c["station"] == st).unwrap_or_else(|| panic!("{st} absent : {list:?}"));
    c["rights"].as_array().unwrap().iter().map(|r| r.as_str().unwrap().to_string()).collect()
}

/// Une session ouverte par le SSO vaut double authentification ; une session par mot de passe, non.
/// Les appareils approuvés depuis une session SSO aussi.
#[test]
fn une_session_sso_vaut_double_authentification() {
    let (w, idp) = world_sso(&[], false, true, Value::Null);
    let link = linked(&w);
    let st = station(61);
    link.online.lock().unwrap().insert(st.clone());
    // Ana rattache l'ordinateur et donne le droit Administrer à Léa, qui se connecte par le fournisseur.
    let ana_id = w.acc.add_verified("ana@exemple.org", "Ana", PASSWORD).unwrap();
    let mut ana = w.browser_at("192.0.2.20");
    ana.sign_in("ana@exemple.org", PASSWORD);
    attach(&w, &mut ana, &st);
    let mut lea = w.browser();
    sso_sign_in(&w, &idp, &mut lea, "s-lea", "lea@exemple.fr");
    let lea_id = w.acc.db().account_by_email("lea@exemple.fr").unwrap().unwrap().id;
    w.acc.db().grant_person(&st, lea_id, &Rights::new([Right::Session, Right::Admin]), None, ana_id, w.now()).unwrap();
    // Admin s'ouvre (sans passkey ni TOTP) ; la console ne demande rien de plus.
    let url = format!("/compte/ouvrir-admin?station={st}&nonce=abcdefghijklmnopqrstuvwxyz&retour=https%3A%2F%2F192.168.1.20%3A8443&lang=fr");
    let page = lea.get(&url);
    assert_eq!(page.status, 200, "{:?}", page.html);
    let account = html(&lea.get("/compte?lang=fr")).to_string();
    assert!(!account.contains("protégez-le avec"), "la session SSO protège le compte");
    // L'app approuvée depuis cette session : le droit Administrer aussi.
    let token = connect_app(&w, &mut lea);
    assert!(rights_of(&w, &token, &st).contains(&"admin".to_string()));
    // Avec un mot de passe, la même personne n'a pas la double authentification.
    let hash = w.acc.hasher.hash(PASSWORD);
    w.acc.db().set_password(lea_id, &hash).unwrap();
    let mut lea_pw = w.browser_at("192.0.2.30");
    lea_pw.sign_in("lea@exemple.fr", PASSWORD);
    let r = lea_pw.get(&url);
    assert_eq!(r.status, 403);
    assert!(html(&r).contains("Protégez d’abord votre compte"));
    let token = connect_app(&w, &mut lea_pw);
    assert!(!rights_of(&w, &token, &st).contains(&"admin".to_string()));
    assert!(html(&lea_pw.get("/compte?lang=fr")).contains("protégez-le avec"));
}

/// L'app se déconnecte : la session web qui l'avait approuvée se ferme, et la connexion suivante de
/// ce navigateur n'est pas une reprise silencieuse (formulaire, `prompt=login`).
#[test]
fn la_deconnexion_de_l_app_ferme_la_session_web() {
    let (w, idp) = world_sso(&[], false, true, Value::Null);
    let mut b = w.browser();
    sso_sign_in(&w, &idp, &mut b, "s-lea", "lea@exemple.fr");
    let token = connect_app(&w, &mut b);
    // Avant : « Se connecter à relais » de l'app reprenait le compte.
    assert_eq!(b.get("/compte/connexion?lang=fr&appareil=Mac&retour=kybernow://compte&etat=e2").status, 303);
    assert_eq!(api(&w, true, "/v1/devices/revoke", Some(&token), Value::Null).status, 200);
    assert_eq!(api(&w, false, "/v1/computers", Some(&token), Value::Null).status, 401);
    // Le navigateur n'a plus de session : le formulaire, avec « Se connecter avec Hôtel ».
    let r = b.get("/compte/connexion?lang=fr&appareil=Mac&retour=kybernow://compte&etat=e3");
    assert_eq!(r.status, 200);
    assert!(html(&r).contains("Se connecter avec Hôtel"));
    assert!(!b.jar.contains_key(SESSION_COOKIE) && b.jar.contains_key(RELOGIN_COOKIE));
    // Le fournisseur redemande la connexion…
    let url = depart(&mut b, &idp, "/compte/sso/0?lang=fr");
    assert_eq!(param(&url, "prompt"), "login");
    retour(&mut b, &url);
    // … une fois : la connexion faite, le rappel tombe.
    assert!(!b.jar.contains_key(RELOGIN_COOKIE));
    let url = depart(&mut w.browser(), &idp, "/compte/sso/0?lang=fr");
    assert!(param(&url, "prompt").is_empty());
    // Une session ouverte depuis, sans lien avec l'app déconnectée, reste ouverte.
    assert!(html(&b.get("/compte?lang=fr")).contains("lea@exemple.fr"));
    let lea = w.acc.db().account_by_email("lea@exemple.fr").unwrap().unwrap().id;
    let kinds: Vec<String> = w.acc.db().audit_of(lea).unwrap().into_iter().map(|(k, _)| k).collect();
    assert!(kinds.iter().any(|k| k == "session_fermee_par_l_app"));
}

/// « Se déconnecter » : la session se ferme ; ouverte par le SSO, la déconnexion passe aussi chez le
/// fournisseur (`end_session_endpoint`, `id_token_hint`, retour vers la page de connexion).
#[test]
fn se_deconnecter_passe_chez_le_fournisseur() {
    let (w, idp) = world_sso(&[], false, true, Value::Null);
    let mut b = w.browser();
    sso_sign_in(&w, &idp, &mut b, "s-lea", "lea@exemple.fr");
    let r = b.post("/compte/deconnexion?lang=fr", &[]);
    assert_eq!(r.status, 200);
    let target = refresh_target(&r);
    assert!(target.starts_with("https://idp.exemple.fr/deconnexion?id_token_hint=ey"), "{target}");
    assert_eq!(param(&target, "post_logout_redirect_uri"), "https://share.test/compte/connexion?lang=fr");
    assert_eq!(param(&target, "client_id"), "kybernow");
    assert!(b.get("/compte?lang=fr").location.is_some(), "plus de session");
    assert_eq!(param(&depart(&mut b, &idp, "/compte/sso/0?lang=fr"), "prompt"), "login");
    // Par mot de passe : la page de connexion du relais, directement.
    w.acc.add_verified("ana@exemple.org", "Ana", PASSWORD).unwrap();
    let mut ana = w.browser_at("192.0.2.20");
    ana.sign_in("ana@exemple.org", PASSWORD);
    assert_eq!(location(&ana.post("/compte/deconnexion?lang=fr", &[])), "/compte/connexion?lang=fr");
}

/// Admin à distance, pour un compte lié à un SSO : une connexion refaite chez le fournisseur
/// (`prompt=login`, `max_age`, `auth_time` vérifié) vaut la passkey, pour une ouverture.
#[test]
fn admin_a_distance_confirme_par_le_fournisseur() {
    let (w, idp) = world_sso(&[], false, true, Value::Null);
    let link = linked(&w);
    let st = station(62);
    link.online.lock().unwrap().insert(st.clone());
    link.admin.lock().unwrap().insert(st.clone(), (vec!["https://192.168.1.20:8443".into()], true));
    let mut lea = w.browser();
    sso_sign_in(&w, &idp, &mut lea, "s-lea", "lea@exemple.fr");
    attach(&w, &mut lea, &st);
    let nonce = "abcdefghijklmnopqrstuvwxyz";
    let remote = format!("https://{st}.share.test");
    let remote_url = format!("/compte/ouvrir-admin?station={st}&nonce={nonce}&retour={}&lang=fr", remote.replace(':', "%3A").replace('/', "%2F"));
    let page = html(&lea.get(&remote_url)).to_string();
    assert!(page.contains("Confirmer avec Hôtel") && !page.contains("Ajoutez d"), "{page}");
    let form = [("station", st.as_str()), ("nonce", nonce), ("retour", remote.as_str()), ("action", "ouvrir")];
    assert_eq!(lea.post("/compte/ouvrir-admin?lang=fr", &form).status, 403, "sans confirmation");
    // « Confirmer avec Hôtel » : vers le fournisseur, qui redemande la connexion.
    let confirm = |lea: &mut Browser, auth_time: i64| {
        let r = lea.post("/compte/ouvrir-admin?lang=fr", &[("station", &st), ("nonce", nonce), ("retour", &remote), ("action", "sso")]);
        let url = refresh_target(&r);
        assert!(url.starts_with("https://idp.exemple.fr/autoriser?"), "{url}");
        assert_eq!((param(&url, "prompt").as_str(), param(&url, "max_age").as_str()), ("login", "300"));
        *idp.nonce.lock().unwrap() = param(&url, "nonce");
        let mut c = claims("s-lea", "lea@exemple.fr");
        c["auth_time"] = json!(auth_time);
        *idp.claims.lock().unwrap() = c;
        retour(lea, &url)
    };
    // Une connexion ancienne chez le fournisseur : refusée.
    let r = confirm(&mut lea, w.now() - 3600);
    assert_eq!(r.status, 400);
    assert!(html(&r).contains("pas redemandé la connexion"));
    assert_eq!(lea.post("/compte/ouvrir-admin?lang=fr", &form).status, 403);
    // Refaite à l'instant : retour vers l'ouverture, « Ouvrir Admin » suffit, une fois.
    let r = confirm(&mut lea, w.now());
    let back = location(&r).to_string();
    assert!(back.starts_with("/compte/ouvrir-admin?lang=fr&station="), "{back}");
    assert!(html(&lea.get(&back)).contains("Connexion confirmée avec Hôtel"));
    let r = lea.post("/compte/ouvrir-admin?lang=fr", &form);
    let target = refresh_target(&r);
    assert!(target.starts_with(&format!("{remote}/api/login/kybernow?token=")), "{target}");
    let token = Verifier::new("share.test", &st, &w.acc.stations.keys.key_set().keys).verify(target.split("token=").nth(1).unwrap(), w.now() as u64, Use::Once).unwrap();
    assert_eq!(token.via.as_deref(), Some("relay"));
    assert_eq!(lea.post("/compte/ouvrir-admin?lang=fr", &form).status, 403, "une confirmation, une ouverture");
    // Une autre identité du fournisseur ne confirme pas pour Léa.
    let r = lea.post("/compte/ouvrir-admin?lang=fr", &[("station", &st), ("nonce", nonce), ("retour", &remote), ("action", "sso")]);
    let url = refresh_target(&r);
    *idp.nonce.lock().unwrap() = param(&url, "nonce");
    let mut c = claims("s-autre", "autre@exemple.fr");
    c["auth_time"] = json!(w.now());
    *idp.claims.lock().unwrap() = c;
    assert!(html(&retour(&mut lea, &url)).contains("Ce n’est pas l’identité Hôtel") || html(&retour(&mut lea, &url)).contains("pas l&#39;identité"));
}

/// « Lier à {fournisseur} » depuis un compte à mot de passe, même d'une autre adresse ; jamais
/// l'identité d'un autre compte ; « Délier » seulement s'il reste un moyen de se connecter.
#[test]
fn lier_et_delier_le_fournisseur() {
    let (w, idp) = world_sso(&[], false, true, Value::Null);
    let ana_id = w.acc.add_verified("ana@exemple.org", "Ana", PASSWORD).unwrap();
    let mut ana = w.browser();
    ana.sign_in("ana@exemple.org", PASSWORD);
    let page = html(&ana.get("/compte?lang=fr")).to_string();
    assert!(page.contains("Relier") && page.contains("/compte/sso/lier"), "{page}");
    let link = |b: &mut Browser, sub: &str, email: &str| {
        let r = b.post("/compte/sso/lier?lang=fr", &[("p", "0")]);
        let url = refresh_target(&r);
        assert!(param(&url, "prompt").contains("login"), "{url}");
        *idp.nonce.lock().unwrap() = param(&url, "nonce");
        *idp.claims.lock().unwrap() = claims(sub, email);
        retour(b, &url)
    };
    let r = link(&mut ana, "s-ana-pro", "a.martin@entreprise.fr");
    assert!(html(&r).contains("Votre compte est lié à Hôtel"), "{:?}", r.html);
    assert_eq!(w.acc.db().external_account("https://idp.exemple.fr", "s-ana-pro").unwrap().unwrap().id, ana_id);
    assert!(html(&ana.get("/compte?lang=fr")).contains("Délier"));
    // Cette identité ouvre maintenant le compte d'Ana, d'une autre adresse.
    let mut other = w.browser_at("192.0.2.40");
    sso_sign_in(&w, &idp, &mut other, "s-ana-pro", "a.martin@entreprise.fr");
    assert!(html(&other.get("/compte?lang=fr")).contains("ana@exemple.org"));
    assert!(w.acc.db().account_by_email("a.martin@entreprise.fr").unwrap().is_none());
    // Bob ne la prend pas.
    w.acc.add_verified("bob@exemple.org", "Bob", PASSWORD).unwrap();
    let mut bob = w.browser_at("192.0.2.50");
    bob.sign_in("bob@exemple.org", PASSWORD);
    let r = link(&mut bob, "s-ana-pro", "a.martin@entreprise.fr");
    assert!(html(&r).contains("déjà liée à un autre compte"));
    assert_eq!(w.acc.db().external_account("https://idp.exemple.fr", "s-ana-pro").unwrap().unwrap().id, ana_id);
    // Délier : Ana a un mot de passe, c'est fait.
    let r = ana.post("/compte/sso/delier?lang=fr", &[("p", "0")]);
    assert!(html(&r).contains("n’est plus lié à Hôtel") || html(&r).contains("n&#39;est plus lié"), "{:?}", r.html);
    assert!(w.acc.db().external_account("https://idp.exemple.fr", "s-ana-pro").unwrap().is_none());
    // Léa, créée par le fournisseur, sans mot de passe ni passkey : délier lui fermerait la porte.
    let mut lea = w.browser_at("192.0.2.60");
    sso_sign_in(&w, &idp, &mut lea, "s-lea", "lea@exemple.fr");
    let r = lea.post("/compte/sso/delier?lang=fr", &[("p", "0")]);
    assert!(html(&r).contains("Ajoutez d"), "{:?}", r.html);
    assert!(w.acc.db().external_account("https://idp.exemple.fr", "s-lea").unwrap().is_some());
}

/// Le gestionnaire du relais : l'onglet « Comptes » de `/gestion` (mot de passe du gestionnaire),
/// suspendre (sessions fermées, connexion refusée, ordinateurs gardés), reprendre, supprimer.
#[test]
fn gestion_suspendre_reprendre_supprimer() {
    use crate::config::AccessConfig;
    use crate::gestion::{COOKIE, Gestion, Network, Request as GReq};

    let (w, idp) = world_sso(&[], false, true, Value::Null);
    let link = linked(&w);
    let st = station(63);
    link.online.lock().unwrap().insert(st.clone());
    let ana_id = w.acc.add_verified("ana@exemple.org", "Ana", PASSWORD).unwrap();
    let mut ana = w.browser();
    ana.sign_in("ana@exemple.org", PASSWORD);
    attach(&w, &mut ana, &st);
    let token = connect_app(&w, &mut ana);
    let mut lea = w.browser_at("192.0.2.70");
    sso_sign_in(&w, &idp, &mut lea, "s-lea", "lea@exemple.fr");

    let dir = std::env::temp_dir().join(format!("kn-gestion-comptes-{}", kybernow_tunnel::id::random_id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("gestion"), "cheval agrafe\n").unwrap();
    let cfg = AccessConfig { password_file: Some(dir.join("gestion")), ..AccessConfig::default() };
    let g = Gestion::new();
    let pairs = |p: &[(&str, &str)]| p.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>();
    let call = |post: bool, path: &str, query: &[(String, String)], form: &[(String, String)], cookies: &[(String, String)]| {
        let r = GReq { post, path, query, form, cookies, ip: "192.0.2.1".parse().unwrap(), lang: Lang::Fr, cross_site: false, now: w.now() };
        g.handle(&r, &cfg, None, Some(&w.acc), &Network::default())
    };
    // Le mot de passe d'abord, pour chaque page ; rien ne se montre avant.
    for path in ["/gestion", "/gestion/appareils", "/gestion/comptes", "/gestion/equipes", "/gestion/sso", "/gestion/sso/essai", "/gestion/version"] {
        let r = call(false, path, &[], &[], &[]);
        assert!(r.location.is_none() && r.cookies.is_empty(), "{path}");
        let page = r.html.unwrap();
        assert!(page.contains("Mot de passe du gestionnaire") && !page.contains("ana@exemple.org") && !page.contains("<nav"), "{path}");
    }
    let r = call(true, "/gestion/connexion", &[], &pairs(&[("password", "cheval agrafe")]), &[]);
    let value = r.cookies[0].split(';').next().unwrap().split_once('=').unwrap().1.to_string();
    let jar = pairs(&[(COOKIE, &value)]);
    let page = call(false, "/gestion/comptes", &[], &[], &jar).html.unwrap();
    assert!(page.contains("ana@exemple.org") && page.contains("lea@exemple.fr") && page.contains("Entreprise (SSO)") && page.contains("À l’instant"), "{page}");
    let csrf = between(&page, "name=\"csrf\" value=\"", "\"").to_string();
    let act = |action: &str, email: &str| call(true, "/gestion/comptes", &[], &pairs(&[("csrf", &csrf), ("action", action), ("email", email)]), &jar);
    // Sans jeton : refusé.
    assert_eq!(call(true, "/gestion/comptes", &[], &pairs(&[("action", "suspendre"), ("email", "ana@exemple.org")]), &jar).status, 403);
    // Suspendre Ana : sa session et son app se ferment, la connexion est refusée avec un texte clair.
    assert_eq!(act("suspendre", "ana@exemple.org").location.as_deref(), Some("/gestion/comptes?lang=fr&avis=suspendu"));
    assert!(ana.get("/compte?lang=fr").location.is_some());
    assert_eq!(api(&w, false, "/v1/computers", Some(&token), Value::Null).status, 401);
    let r = ana.sign_in("ana@exemple.org", PASSWORD);
    assert_eq!(r.status, 403);
    assert!(html(&r).contains("suspendu par le gestionnaire"));
    let page = call(false, "/gestion/comptes", &pairs(&[("avis", "suspendu")]), &[], &jar).html.unwrap();
    assert!(page.contains("Suspendu") && page.contains("Réactiver") && page.contains("Compte suspendu"));
    // Par le fournisseur aussi.
    act("suspendre", "lea@exemple.fr");
    let mut c = claims("s-lea", "lea@exemple.fr");
    c["auth_time"] = json!(w.now());
    *idp.claims.lock().unwrap() = c;
    let mut lea2 = w.browser_at("192.0.2.71");
    let url = depart(&mut lea2, &idp, "/compte/sso/0?lang=fr");
    let r = retour(&mut lea2, &url);
    assert_eq!(r.status, 403);
    assert!(html(&r).contains("suspendu"));
    // Reprendre : l'ordinateur et ses droits sont toujours là.
    act("reprendre", "ana@exemple.org");
    assert_eq!(location(&ana.sign_in("ana@exemple.org", PASSWORD)), "/compte/ordinateurs?lang=fr");
    assert_eq!(w.acc.db().station(&st).unwrap().unwrap().account, Some(ana_id));
    // Supprimer : une confirmation, puis le compte part ; la Station est prévenue, l'e-mail aussi (sans SMTP ici).
    let page = call(false, "/gestion/comptes", &pairs(&[("supprimer", "lea@exemple.fr")]), &[], &jar).html.unwrap();
    assert!(page.contains("Supprimer le compte de Lea") || page.contains("Supprimer le compte de Léa") || page.contains("Supprimer le compte de lea@exemple.fr"), "{page}");
    assert_eq!(act("supprimer", "lea@exemple.fr").location.as_deref(), Some("/gestion/comptes?lang=fr&avis=supprime"));
    assert!(w.acc.db().account_by_email("lea@exemple.fr").unwrap().is_none());
    act("supprimer", "ana@exemple.org");
    assert!(w.acc.db().station(&st).unwrap().is_none(), "détachée avec le compte");
    let _ = std::fs::remove_dir_all(dir);
}

/// Un compte de `managers` ne se suspend ni ne se supprime lui-même depuis `/gestion`.
#[test]
fn un_gestionnaire_ne_se_ferme_pas_la_porte() {
    use crate::config::AccessConfig;
    use crate::gestion::{Gestion, Network, Request as GReq};

    let w = world(false);
    w.acc.add_verified("chef@exemple.org", "Chef", PASSWORD).unwrap();
    w.acc.add_verified("bob@exemple.org", "Bob", PASSWORD).unwrap();
    let mut b = w.browser();
    b.sign_in("chef@exemple.org", PASSWORD);
    let cfg = AccessConfig { managers: vec!["chef@exemple.org".into()], ..AccessConfig::default() };
    let g = Gestion::new();
    let cookies: Vec<(String, String)> = b.jar.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    let call = |post: bool, form: Vec<(String, String)>| {
        let r = GReq { post, path: "/gestion/comptes", query: &[], form: &form, cookies: &cookies, ip: "192.0.2.1".parse().unwrap(), lang: Lang::Fr, cross_site: false, now: w.now() };
        g.handle(&r, &cfg, None, Some(&w.acc), &Network::default())
    };
    let page = call(false, Vec::new()).html.unwrap();
    assert!(page.contains("Votre compte") && page.contains("Vos ordinateurs") && !page.contains("/gestion/deconnexion"), "{page}");
    let csrf = between(&page, "name=\"csrf\" value=\"", "\"").to_string();
    let form = vec![("csrf".into(), csrf), ("action".into(), "suspendre".into()), ("email".into(), "chef@exemple.org".into())];
    assert_eq!(call(true, form).location.as_deref(), Some("/gestion/comptes?lang=fr&avis=soi"));
    assert!(!w.acc.db().account_by_email("chef@exemple.org").unwrap().unwrap().suspended());
}

/// La gestion ne montre pas le nom d'un ordinateur personnel, ni le nom d'une famille ; ceux d'une équipe, oui.
#[test]
fn la_gestion_ne_nomme_pas_les_ordinateurs_personnels() {
    use crate::accounts::orgs::Kind;
    use crate::config::AccessConfig;
    use crate::gestion::{Gestion, Network, Request as GReq};
    use crate::hub::Linked;

    let w = world(false);
    let chef = w.acc.add_verified("chef@exemple.org", "Chef", PASSWORD).unwrap();
    let ana = w.acc.add_verified("ana@exemple.org", "Ana", PASSWORD).unwrap();
    let (mine, team_pc, family_pc) = (station(41), station(42), station(43));
    {
        let db = w.acc.db();
        db.attach_station(&mine, "Journal intime d’Ana", ana, ana, 1).unwrap();
        let team = db.create_org("Atelier Nord", Kind::Team, ana, 1).unwrap();
        db.attach_station_to_org(&team_pc, "Poste 7", team.id, Some(ana), None, 1).unwrap();
        let family = db.create_org("Famille secrète", Kind::Family, ana, 1).unwrap();
        db.attach_station_to_org(&family_pc, "PC des enfants", family.id, Some(ana), None, 1).unwrap();
    }
    let mut b = w.browser();
    b.sign_in("chef@exemple.org", PASSWORD);
    let cookies: Vec<(String, String)> = b.jar.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    let cfg = AccessConfig { managers: vec!["chef@exemple.org".into()], ..AccessConfig::default() };
    let net = Network { linked: [&mine, &team_pc, &family_pc].map(|id| Linked { id: id.clone(), code: format!("KQ7M-{}", &id[..4]), session: *id == mine }).to_vec(), ..Network::default() };
    let g = Gestion::new();
    let get = |path: &str, query: &[(String, String)]| {
        let r = GReq { post: false, path, query, form: &[], cookies: &cookies, ip: "192.0.2.1".parse().unwrap(), lang: Lang::Fr, cross_site: false, now: w.now() };
        g.handle(&r, &cfg, None, Some(&w.acc), &net).html.unwrap()
    };
    for path in ["/gestion", "/gestion/appareils", "/gestion/equipes", "/gestion/comptes", "/gestion/sso", "/gestion/version"] {
        let page = get(path, &[]);
        for secret in ["Journal intime", "PC des enfants", "Famille secrète"] {
            assert!(!page.contains(secret), "{path} : {secret}");
        }
        // Ce gestionnaire n'a aucun droit sur ces ordinateurs : pas d'« Admin ».
        assert!(!page.contains("/compte/admin?"), "{path}");
        assert!(!page.contains("style=") && !page.contains("<script"), "{path}");
    }
    let page = get("/gestion", &[]);
    assert!(page.contains("3 ordinateurs reliés, 1 session en cours.") && page.contains("Poste 7") && page.contains("Ordinateur personnel KQ7M-"), "{page}");
    assert!(get("/gestion", &[("fiche".into(), mine.clone())]).contains("Une session passe par ce relais"));
    assert!(get("/gestion/equipes", &[]).contains("Atelier Nord"));
    let _ = chef;
}

/// « Essayer la connexion » : le vrai chemin chez le fournisseur, sans session ni compte au retour.
#[test]
fn essai_du_sso_sans_session() {
    use crate::config::AccessConfig;
    use crate::gestion::{Gestion, Network, Request as GReq};

    let (w, idp) = world_sso(&[], false, true, Value::Null);
    w.acc.add_verified("chef@exemple.org", "Chef", PASSWORD).unwrap();
    let mut b = w.browser();
    b.sign_in("chef@exemple.org", PASSWORD);
    let cfg = AccessConfig { managers: vec!["chef@exemple.org".into()], ..AccessConfig::default() };
    let g = Gestion::new();
    let get = |b: &Browser, path: &str| {
        let cookies: Vec<(String, String)> = b.jar.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        let r = GReq { post: false, path, query: &[], form: &[], cookies: &cookies, ip: "192.0.2.1".parse().unwrap(), lang: Lang::Fr, cross_site: false, now: w.now() };
        g.handle(&r, &cfg, None, Some(&w.acc), &Network::default())
    };
    assert!(get(&b, "/gestion/sso").html.unwrap().contains("Essayer la connexion"));
    let r = get(&b, "/gestion/sso/essai");
    let url = r.location.clone().unwrap();
    assert!(url.starts_with("https://idp.exemple.fr/"), "{url}");
    let (name, value) = r.cookies[0].split(';').next().unwrap().split_once('=').unwrap();
    b.jar.insert(name.to_string(), value.to_string());
    let nonce = url.split("nonce=").nth(1).unwrap().split('&').next().unwrap().to_string();
    *idp.nonce.lock().unwrap() = nonce;
    *idp.claims.lock().unwrap() = claims("s-inconnue", "inconnue@ailleurs.fr");
    let before = b.jar.clone();
    let back = retour(&mut b, &url);
    assert!(html(&back).contains("Aucune session n’a été ouverte"), "{:?}", back.html);
    assert_eq!(before.get(super::super::SESSION_COOKIE), b.jar.get(super::super::SESSION_COOKIE), "la session ne change pas");
    assert!(w.acc.db().account_by_email("inconnue@ailleurs.fr").unwrap().is_none(), "aucun compte créé");
    assert!(get(&b, "/gestion/sso").html.unwrap().contains("La connexion marche"));
}

/// La suppression par le gestionnaire dit ce que deviennent les équipes ; une famille n'est pas nommée.
#[test]
fn supprimer_dit_ce_que_deviennent_les_equipes() {
    use crate::accounts::orgs::{Kind, Role};
    use crate::config::AccessConfig;
    use crate::gestion::{Gestion, Network, Request as GReq};
    use crate::hub::Linked;

    let (w, _idp) = world_sso(&[], false, true, Value::Null);
    w.acc.add_verified("chef@exemple.org", "Chef", PASSWORD).unwrap();
    let nora = w.acc.add_verified("nora@exemple.org", "Nora", PASSWORD).unwrap();
    let hugo = w.acc.add_verified("hugo@exemple.org", "Hugo", PASSWORD).unwrap();
    let (on, off) = (station(64), station(65));
    {
        let db = w.acc.db();
        let family = db.create_org("Famille Secrète", Kind::Family, nora, 0).unwrap();
        db.attach_station_to_org(&station(66), "PC des enfants", family.id, Some(nora), None, 0).unwrap();
        let alone = db.create_org("Atelier Nord", Kind::Team, nora, 0).unwrap();
        db.attach_station_to_org(&on, "Poste 1", alone.id, Some(nora), None, 0).unwrap();
        db.attach_station_to_org(&off, "Poste 2", alone.id, Some(nora), None, 0).unwrap();
        let shared = db.create_org("Studio Sud", Kind::Team, nora, 0).unwrap();
        db.set_member(shared.id, hugo, Role::Member, 0).unwrap();
    }
    let mut b = w.browser();
    b.sign_in("chef@exemple.org", PASSWORD);
    let cfg = AccessConfig { managers: vec!["chef@exemple.org".into()], ..AccessConfig::default() };
    let g = Gestion::new();
    let net = Network { linked: vec![Linked { id: on.clone(), code: String::new(), session: false }], ..Network::default() };
    let get = |path: &str, query: &[(String, String)]| {
        let cookies: Vec<(String, String)> = b.jar.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        let r = GReq { post: false, path, query, form: &[], cookies: &cookies, ip: "192.0.2.1".parse().unwrap(), lang: Lang::Fr, cross_site: false, now: w.now() };
        g.handle(&r, &cfg, None, Some(&w.acc), &net).html.unwrap().replace('\u{202F}', " ")
    };
    let page = get("/gestion/comptes", &[("supprimer".into(), "nora@exemple.org".into())]);
    assert!(page.contains("Une famille est effacée aussi, avec son ordinateur : cette personne en est le seul membre."), "{page}");
    assert!(page.contains("Atelier Nord est effacée aussi, avec ses 2 ordinateurs (Poste 1, Poste 2)") && page.contains("Studio Sud garde ses ordinateurs : Hugo en devient propriétaire."));
    assert!(!page.contains("Famille Secrète") && !page.contains("PC des enfants"));
    assert!(!get("/gestion/comptes", &[]).contains("effacée aussi"));
    // Un ordinateur hors ligne est sur la carte, pas parmi ceux qui sont reliés.
    let home = get("/gestion", &[]);
    assert!(home.contains("1 ordinateur relié, 0 session en cours.") && home.contains("Poste 2"), "{home}");
}

/// Chaque fournisseur s'essaie, et l'essai dit lequel.
#[test]
fn essai_de_chaque_fournisseur() {
    use crate::accounts::sso::{Provider, tests::config};
    use crate::config::AccessConfig;
    use crate::gestion::{Gestion, Network, Request as GReq};

    let (mut w, _idp) = world_sso(&[], false, true, Value::Null);
    let mut second = config(&[], false, true);
    (second.name, second.client_id) = ("Musée <b>".into(), "autre".into());
    Arc::get_mut(&mut w.acc).expect("seul").sso.providers.push(Provider::new(second, "secret".into()));
    w.acc.add_verified("chef@exemple.org", "Chef", PASSWORD).unwrap();
    let mut b = w.browser();
    b.sign_in("chef@exemple.org", PASSWORD);
    let cfg = AccessConfig { managers: vec!["chef@exemple.org".into()], ..AccessConfig::default() };
    let g = Gestion::new();
    let get = |path: &str, query: &[(String, String)]| {
        let cookies: Vec<(String, String)> = b.jar.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        let r = GReq { post: false, path, query, form: &[], cookies: &cookies, ip: "192.0.2.1".parse().unwrap(), lang: Lang::Fr, cross_site: false, now: w.now() };
        g.handle(&r, &cfg, None, Some(&w.acc), &Network::default())
    };
    let page = get("/gestion/sso", &[]).html.unwrap();
    assert!(page.contains("Essayer Hôtel") && page.contains("Essayer Musée &lt;b&gt;") && page.contains("&amp;p=1\""), "{page}");
    let p = |n: &str| [("p".to_string(), n.to_string())];
    assert!(get("/gestion/sso/essai", &p("0")).location.unwrap().contains("client_id=kybernow"));
    assert!(get("/gestion/sso/essai", &p("1")).location.unwrap().contains("client_id=autre"));
    assert_eq!(get("/gestion/sso/essai", &p("9")).location.as_deref(), Some("/gestion/sso?lang=fr"));
}

/// Sans `strict`, un compte protégé de la même adresse ne se lie pas sur l'adresse seule : son code
/// d'abord, ou sa passkey. Le fournisseur fait foi avec `strict`, et un compte sans protection se lie.
#[test]
fn sans_strict_un_compte_protege_ne_se_lie_pas_seul() {
    let start = |w: &World, idp: &FakeIdp, b: &mut Browser| {
        let mut c = claims("s-ana", "ana@exemple.org");
        c["auth_time"] = json!(w.now());
        *idp.claims.lock().unwrap() = c;
        let url = depart(b, idp, "/compte/sso/0?lang=fr");
        retour(b, &url)
    };
    let linked = |w: &World| w.acc.db().external_account("https://idp.exemple.fr", "s-ana").unwrap().is_some();
    // Une application de codes.
    let (w, idp) = world_sso(&[], false, false, Value::Null);
    let id = w.acc.add_verified("ana@exemple.org", "Ana", PASSWORD).unwrap();
    let mut ana = w.browser();
    ana.sign_in("ana@exemple.org", PASSWORD);
    super::lot45::with_totp(&w, &mut ana, "ana@exemple.org");
    let team = w.acc.db().create_org("Atelier", crate::accounts::orgs::Kind::Team, id, w.now()).unwrap();
    let mut b = w.browser_at("198.51.100.30");
    assert_eq!(location(&start(&w, &idp, &mut b)), "/compte/code?lang=fr");
    for path in ["/compte?lang=fr".to_string(), format!("/compte/organisation?id={}&lang=fr", team.id)] {
        assert!(location(&b.get(&path)).starts_with("/compte/code"), "{path}");
    }
    assert!(html(&b.post("/compte/code?lang=fr", &[("code", "000000")])).contains("code"));
    assert!(!linked(&w), "rien n'est lié sans le code");
    // Un autre navigateur qui donne le code n'y lie rien.
    w.advance(30);
    let mut other = w.browser_at("198.51.100.31");
    other.sign_in("ana@exemple.org", PASSWORD);
    other.post("/compte/code?lang=fr", &[("code", &w.totp_code("ana@exemple.org", 0))]);
    assert!(!linked(&w));
    w.advance(30);
    let r = b.post("/compte/code?lang=fr", &[("code", &w.totp_code("ana@exemple.org", 0))]);
    assert!(!location(&r).starts_with("/compte/code") && linked(&w));
    // Ensuite, le fournisseur suffit.
    let mut c = w.browser_at("198.51.100.32");
    assert_eq!(location(&start(&w, &idp, &mut c)), "/compte/ordinateurs?lang=fr");
    // Une passkey seulement : elle d'abord.
    let (w, idp) = world_sso(&[], false, false, Value::Null);
    let id = w.acc.add_verified("ana@exemple.org", "Ana", PASSWORD).unwrap();
    let key = crate::accounts::store::NewPasskey { credential: b"cle".to_vec(), public_key: b"k".to_vec(), alg: -7, counter: 0 };
    w.acc.db().add_passkey(id, &key, "Clé", "", w.now()).unwrap();
    let mut b = w.browser();
    let r = start(&w, &idp, &mut b);
    assert!(r.status == 400 && html(&r).contains("Connectez-vous d’abord avec votre passkey") && !linked(&w), "{:?}", r.html);
    assert!(b.get("/compte?lang=fr").location.is_some(), "aucune session");
    // Son mot de passe refait par e-mail, sa passkey attendue : lier une identité ne la remplace pas.
    w.acc.db().await_passkey(id, w.now() + 1).unwrap();
    let mut b = w.browser();
    b.sign_in("ana@exemple.org", PASSWORD);
    let page = html(&b.post("/compte/sso/lier?lang=fr", &[("p", "0")])).to_string();
    assert!(page.contains("connectez-vous d’abord avec la passkey que vous aviez déjà"), "{page}");
    // Avec `strict`, ou sans protection : comme avant.
    for (strict, protect) in [(true, true), (false, false)] {
        let (w, idp) = world_sso(&[], false, strict, Value::Null);
        let id = w.acc.add_verified("ana@exemple.org", "Ana", PASSWORD).unwrap();
        if protect {
            w.acc.db().add_passkey(id, &key, "Clé", "", w.now()).unwrap();
        }
        let r = start(&w, &idp, &mut w.browser());
        // `strict` sans domaines réglés n'accepte que selon le fournisseur.
        assert_eq!(linked(&w), r.status == 303, "{strict} {protect}");
        assert!(linked(&w), "{strict} {protect} {:?}", r.html);
    }
}

/// Un fournisseur obligatoire (`only`), sans `strict` : il est la seule entrée des comptes de ses domaines,
/// une passkey ou une application de codes ne les laisse pas dehors. Hors de ces domaines, elle est demandée.
#[test]
fn obligatoire_sans_strict_seuls_les_autres_domaines_donnent_un_code() {
    let key = crate::accounts::store::NewPasskey { credential: b"cle".to_vec(), public_key: b"k".to_vec(), alg: -7, counter: 0 };
    for (only, email, links) in [(true, "ana@exemple.org", true), (true, "ana@ailleurs.org", false), (false, "ana@exemple.org", false)] {
        for codes in [true, false] {
            let (w, idp) = world_sso(&["exemple.org"], only, false, Value::Null);
            let id = w.acc.add_verified(email, "Ana", PASSWORD).unwrap();
            if codes {
                w.acc.db().set_pending_totp(id, b"secret").unwrap();
                w.acc.db().activate_totp(id, 1, w.now()).unwrap();
            } else {
                w.acc.db().add_passkey(id, &key, "Clé", "", w.now()).unwrap();
            }
            *idp.claims.lock().unwrap() = claims("s-ana", email);
            let mut b = w.browser();
            let url = depart(&mut b, &idp, "/compte/sso/0?lang=fr");
            let r = retour(&mut b, &url);
            let linked = w.acc.db().external_account("https://idp.exemple.fr", "s-ana").unwrap().is_some();
            assert_eq!(linked, links, "{only} {email} {codes} {:?} {:?}", r.location, r.html);
        }
    }
}

/// Une passkey attendue après un mot de passe refait par e-mail : aucune identité ne se lie avant qu'elle
/// ait servi, quoi qu'il reste au compte. Une identité liée avant continue d'ouvrir.
#[test]
fn une_passkey_attendue_passe_avant_le_premier_lien() {
    let day = 24 * 3600;
    let sign_in = |w: &World, idp: &FakeIdp| {
        let mut c = claims("s-ana", "ana@exemple.org");
        c["auth_time"] = json!(w.now());
        c["exp"] = json!(w.now() + 600);
        *idp.claims.lock().unwrap() = c;
        let mut b = w.browser_at("198.51.100.70");
        let url = depart(&mut b, idp, "/compte/sso/0?lang=fr");
        retour(&mut b, &url)
    };
    for (case, age) in [("récente, effacée", 2), ("ancienne, retirée ensuite", 30), ("application de codes ajoutée depuis", 30), ("liée avant", 30)] {
        let (w, idp) = world_sso(&[], false, false, Value::Null);
        let id = w.acc.add_verified("ana@exemple.org", "Ana", PASSWORD).unwrap();
        if case == "liée avant" {
            assert_eq!(sign_in(&w, &idp).status, 303);
        }
        let key = crate::accounts::store::NewPasskey { credential: b"cle".to_vec(), public_key: b"k".to_vec(), alg: -7, counter: 0 };
        let key = w.acc.db().add_passkey(id, &key, "Clé", "", w.now() - age * day).unwrap().unwrap();
        // Ce que fait la page du nouveau mot de passe (essayée dans `espace_090`).
        assert!(w.acc.db().await_passkey(id, w.now()).unwrap());
        w.acc.db().delete_passkeys_since(id, w.now() - 7 * day).unwrap();
        match case {
            "récente, effacée" => assert!(w.acc.db().passkeys(id).unwrap().is_empty()),
            "ancienne, retirée ensuite" => assert!(w.acc.db().delete_passkey(key, id).unwrap()),
            "application de codes ajoutée depuis" => {
                w.acc.db().set_pending_totp(id, b"secret").unwrap();
                w.acc.db().activate_totp(id, 1, w.now()).unwrap();
            }
            _ => {}
        }
        let r = sign_in(&w, &idp);
        let linked = w.acc.db().external_account("https://idp.exemple.fr", "s-ana").unwrap().is_some();
        if case == "liée avant" {
            assert!(r.status == 303 && linked, "{case} {:?}", r.html);
            continue;
        }
        assert!(r.status == 400 && html(&r).contains("la passkey que vous aviez déjà") && !linked, "{case} {:?} {:?}", r.location, r.html);
        // Le gestionnaire a vérifié la personne : la règle habituelle reprend.
        assert!(w.acc.accept_person("ana@exemple.org").unwrap());
        let r = sign_in(&w, &idp);
        assert!(!html_or_empty(&r).contains("la passkey que vous aviez déjà"), "{case}");
    }
}

fn html_or_empty(r: &Reply) -> String {
    r.html.clone().unwrap_or_default()
}
