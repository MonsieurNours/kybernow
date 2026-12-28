//! SSO OIDC (docs/relais-prive-et-sso.md, 2), avec un faux fournisseur.

use super::*;
use crate::accounts::sso::tests::{FakeIdp, config};
use crate::accounts::sso::{Provider, Sso};

pub(super) fn world_sso(domains: &[&str], only: bool, strict: bool, claims: serde_json::Value) -> (World, Arc<FakeIdp>) {
    let clock = Arc::new(AtomicI64::new(T0));
    let c = clock.clone();
    let clock_fn: Clock = Arc::new(move || c.load(Ordering::Relaxed));
    let outbox = Arc::new(Outbox::default());
    let mut acc = Accounts::with(Store::memory(T0).unwrap(), Keys::new(&[9u8; 32]), None, "https://share.test".into(), Hasher::fast(), clock_fn);
    let idp = FakeIdp::new(claims);
    acc.sso = Sso { providers: vec![Provider::new(config(domains, only, strict), "secret".into())], http: idp.clone() };
    (World { acc: Arc::new(acc), outbox, clock }, idp)
}

pub(super) fn claims(sub: &str, email: &str) -> serde_json::Value {
    serde_json::json!({ "iss": "https://idp.exemple.fr", "aud": "kybernow", "exp": T0 + 600, "sub": sub,
        "email": email, "email_verified": true, "name": "Léa Martin" })
}

/// Le paramètre `key` d'une adresse (décodé).
pub(super) fn param(url: &str, key: &str) -> String {
    url::Url::parse(url).unwrap().query_pairs().find(|(k, _)| k == key).map(|(_, v)| v.into_owned()).unwrap_or_default()
}

/// Le départ vers le fournisseur : l'adresse d'autorisation ; le faux fournisseur garde le `nonce`.
pub(super) fn depart(b: &mut Browser, idp: &FakeIdp, start: &str) -> String {
    let r = b.get(start);
    assert_eq!(r.status, 303, "{:?}", r.html);
    let url = location(&r).to_string();
    assert!(url.starts_with("https://idp.exemple.fr/autoriser?"), "{url}");
    *idp.nonce.lock().unwrap() = param(&url, "nonce");
    url
}

#[test]
fn se_connecter_avec_le_fournisseur() {
    let (w, idp) = world_sso(&["leslignes.fr"], false, true, claims("s-lea", "Lea@LesLignes.fr"));
    let mut b = w.browser();
    let page = html(&b.get("/compte/connexion?lang=fr")).to_string();
    assert!(page.contains("Se connecter avec Hôtel") && page.contains(r#"href="/compte/sso/0?lang=fr""#), "{page}");
    let url = depart(&mut b, &idp, "/compte/sso/0?lang=fr");
    assert_eq!(param(&url, "redirect_uri"), "https://share.test/compte/sso/retour");
    assert_eq!(param(&url, "code_challenge_method"), "S256");
    assert!(param(&url, "prompt").is_empty());
    // Retour : compte créé, vérifié, sans mot de passe ; session entière.
    let state = param(&url, "state");
    let r = b.get(&format!("/compte/sso/retour?state={state}&code=bon"));
    assert_eq!(location(&r), "/compte/ordinateurs?lang=fr", "{:?}", r.html);
    let lea = w.acc.db().account_by_email("lea@leslignes.fr").unwrap().unwrap();
    assert!(lea.verified() && lea.name == "Léa Martin" && !w.acc.hasher.verify("!sso", Some(&lea.password)));
    assert!(html(&b.get("/compte?lang=fr")).contains("lea@leslignes.fr"));
    let token_call = idp.calls.lock().unwrap().iter().find(|c| c.starts_with("POST")).unwrap().clone();
    assert!(token_call.contains("grant_type=authorization_code") && token_call.contains("code_verifier=") && token_call.contains("client_secret=secret"));
    // Le même sujet revient : le même compte, même si l'adresse a changé chez le fournisseur.
    *idp.claims.lock().unwrap() = claims("s-lea", "lea.martin@leslignes.fr");
    let mut b2 = w.browser();
    let url = depart(&mut b2, &idp, "/compte/sso/0?lang=fr");
    b2.get(&format!("/compte/sso/retour?state={}&code=bon", param(&url, "state")));
    assert!(html(&b2.get("/compte?lang=fr")).contains("lea@leslignes.fr"));
    assert!(w.acc.db().account_by_email("lea.martin@leslignes.fr").unwrap().is_none());
}

#[test]
fn compte_existant_lie_et_refus() {
    let (w, idp) = world_sso(&["leslignes.fr"], true, true, claims("s-ana", "ana@leslignes.fr"));
    let ana = w.acc.add_verified("ana@leslignes.fr", "Ana", PASSWORD).unwrap();
    // `only` : plus de mot de passe pour ce domaine.
    let mut b = w.browser();
    let r = b.post("/compte/connexion?lang=fr", &[("email", "ana@leslignes.fr"), ("password", PASSWORD)]);
    assert!(html(&r).contains("connectez-vous avec le bouton de votre entreprise"), "{:?}", r.html);
    assert!(b.get("/compte?lang=fr").location.is_some(), "pas de session");
    // Par le fournisseur : le compte de même adresse, lié.
    let url = depart(&mut b, &idp, "/compte/sso/0?lang=fr");
    b.get(&format!("/compte/sso/retour?state={}&code=bon", param(&url, "state")));
    assert_eq!(w.acc.db().external_account("https://idp.exemple.fr", "s-ana").unwrap().unwrap().id, ana);
    // Un autre domaine, une adresse non vérifiée, un autre état, un code refusé : pas de session.
    for (claims, state_ok, code, text) in [
        (claims("s-x", "x@gmail.com"), true, "bon", "n’est pas acceptée"),
        ({ let mut c = claims("s-y", "y@leslignes.fr"); c["email_verified"] = false.into(); c }, true, "bon", "pas cette adresse vérifiée"),
        (claims("s-z", "z@leslignes.fr"), false, "bon", "n’a pas abouti"),
        (claims("s-z", "z@leslignes.fr"), true, "mauvais", "n’a pas abouti"),
    ] {
        *idp.claims.lock().unwrap() = claims;
        let mut b = w.browser();
        let url = depart(&mut b, &idp, "/compte/sso/0?lang=fr");
        let state = if state_ok { param(&url, "state") } else { "autre".into() };
        let r = b.get(&format!("/compte/sso/retour?state={state}&code={code}"));
        assert_eq!(r.status, 400);
        assert!(html(&r).contains(text), "{text} : {:?}", r.html);
        assert!(b.get("/compte?lang=fr").location.is_some(), "{text} : pas de session");
    }
    assert!(w.acc.db().account_by_email("x@gmail.com").unwrap().is_none());
    // Sans le cookie de l'échange (autre navigateur, ou plus de 10 minutes) : refusé.
    let mut b = w.browser();
    let url = depart(&mut b, &idp, "/compte/sso/0?lang=fr");
    w.advance(601);
    assert!(html(&b.get(&format!("/compte/sso/retour?state={}&code=bon", param(&url, "state")))).contains("trop de temps"));
    assert_eq!(w.browser().get("/compte/sso/7").status, 404);
}

/// `strict = false` (`SSO_STRICT=off`) : le domaine n'est plus vérifié, seule
/// compte l'adresse vérifiée par le fournisseur.
#[test]
fn strict_off_accepte_tout_domaine_verifie() {
    let (w, idp) = world_sso(&["leslignes.fr"], false, false, claims("s-x", "x@gmail.com"));
    let mut b = w.browser();
    let url = depart(&mut b, &idp, "/compte/sso/0?lang=fr");
    let r = b.get(&format!("/compte/sso/retour?state={}&code=bon", param(&url, "state")));
    assert_eq!(location(&r), "/compte/ordinateurs?lang=fr", "{:?}", r.html);
    assert!(w.acc.db().account_by_email("x@gmail.com").unwrap().is_some());
    // Une adresse non vérifiée par le fournisseur reste refusée.
    *idp.claims.lock().unwrap() = { let mut c = claims("s-y", "y@gmail.com"); c["email_verified"] = false.into(); c };
    let mut b2 = w.browser();
    let url = depart(&mut b2, &idp, "/compte/sso/0?lang=fr");
    let r = b2.get(&format!("/compte/sso/retour?state={}&code=bon", param(&url, "state")));
    assert_eq!(r.status, 400);
    assert!(html(&r).contains("pas cette adresse vérifiée"), "{:?}", r.html);
}

/// Un seul fournisseur en `only` : la page de connexion part directement chez
/// lui (303), sans bouton à cliquer ; `?motdepasse=1` garde la page entière, et les
/// pages d'erreur du SSO y mènent. Sans `only`, ou sans domaines (`only` n'y
/// interdit aucun mot de passe) : la page reste, avec le bouton.
#[test]
fn only_lance_le_sso_directement() {
    let (w, idp) = world_sso(&["leslignes.fr"], true, true, claims("s-lea", "lea@leslignes.fr"));
    let mut b = w.browser();
    let r = b.get("/compte/connexion?lang=fr");
    assert_eq!(r.status, 303, "{:?}", r.html);
    assert_eq!(location(&r), "/compte/sso/0?lang=fr", "{:?}", r.html);
    let r = b.get("/compte/connexion?lang=fr&changer=1");
    assert_eq!(location(&r), "/compte/sso/0?lang=fr&changer=1", "{:?}", r.html);
    // Depuis une app : sa demande est retenue, puis le fournisseur.
    let r = b.get("/compte/connexion?lang=fr&appareil=salon-tv");
    assert_eq!(location(&r), "/compte/sso/0?lang=fr&appareil=salon-tv", "{:?}", r.html);
    // La page entière, pour un compte hors des domaines (mot de passe, passkey).
    let page = html(&b.get("/compte/connexion?lang=fr&motdepasse=1")).to_string();
    assert!(page.contains("Se connecter avec Hôtel") && page.contains("name=\"password\""), "{page}");
    // Changer de langue la garde.
    assert!(page.contains(r#"href="/compte/connexion?lang=en&amp;motdepasse=1" hreflang="en""#), "{page}");
    // Une erreur chez le fournisseur : le retour mène à la page entière, pas tout droit chez lui.
    let url = depart(&mut b, &idp, "/compte/sso/0?lang=fr");
    let r = b.get(&format!("/compte/sso/retour?state={}&error=access_denied", param(&url, "state")));
    assert!(html(&r).contains("/compte/connexion?lang=fr&amp;motdepasse=1"), "{:?}", r.html);
    // Sans `only`, ou `only` sans domaines : la page, avec le bouton centré.
    for (domains, only) in [(&["leslignes.fr"][..], false), (&[][..], true)] {
        let (w2, _idp) = world_sso(domains, only, true, claims("s-lea", "lea@leslignes.fr"));
        let r2 = w2.browser().get("/compte/connexion?lang=fr");
        assert_eq!(r2.status, 200, "{domains:?} {only}");
        assert!(html(&r2).contains("Se connecter avec Hôtel"), "{:?}", r2.html);
        assert!(html(&r2).contains("class=\"bt gr\" href=\"/compte/sso/0?lang=fr\""), "bouton : {:?}", r2.html);
    }
}

/// Depuis une app, et pour « Changer de compte » : le fournisseur choisit le compte, et la
/// demande de l'app suit (docs/relais-prive-et-sso.md, 4).
#[test]
fn depuis_une_app_pour_changer_de_compte() {
    let (w, idp) = world_sso(&[], false, true, claims("s-lea", "lea@exemple.fr"));
    let mut b = w.browser();
    let page = html(&b.get("/compte/connexion?lang=fr&appareil=Mac&retour=kybernow://compte&etat=e1&changer=1")).to_string();
    let start = between(&page, r#"href="/compte/sso/0"#, "\"").replace("&amp;", "&");
    assert!(start.contains("appareil=Mac") && start.ends_with("&changer=1"), "{start}");
    let url = depart(&mut b, &idp, &format!("/compte/sso/0{start}"));
    assert_eq!(param(&url, "prompt"), "select_account");
    let r = b.get(&format!("/compte/sso/retour?state={}&code=bon", param(&url, "state")));
    assert_eq!(location(&r), "/compte/connecter-appareil?lang=fr&appareil=Mac&etat=e1&changer=1");
}

/// Entra ID ne dit pas `email_verified` : son adresse n'est crue que pour les domaines réglés.
#[test]
fn entra_sans_domaines_refuse() {
    use crate::accounts::sso::{Identity, Provider};
    // Sans `strict` aussi : une adresse de l'annuaire hors des domaines réglés reste refusée.
    let cases: [(&[&str], bool, &str, bool); 4] = [
        (&[], true, "ana@leslignes.fr", false),
        (&["leslignes.fr"], true, "ana@leslignes.fr", true),
        (&["leslignes.fr"], false, "ana@leslignes.fr", true),
        (&["leslignes.fr"], false, "ana@gmail.com", false),
    ];
    for (domains, strict, email, ok) in cases {
        let (w, _) = world_sso(domains, false, strict, serde_json::Value::Null);
        let p = Provider::new(config(domains, false, strict), String::new());
        let id = Identity {
            issuer: "https://login.microsoftonline.com/t/v2.0".into(),
            subject: "s".into(),
            email: email.into(),
            email_verified: false,
            directory: true,
            name: String::new(),
            auth_time: None,
            token: String::new(),
        };
        assert_eq!(w.acc.sso_account(&p, &id, "fr").is_ok(), ok, "domaines {domains:?}, strict {strict}, {email}");
    }
}

/// Le navigateur applique `form-action 'self'` à toute la suite de redirections d'un formulaire :
/// après un envoi, une page mène chez le fournisseur ; après un lien, une redirection suffit.
#[test]
fn un_formulaire_ne_finit_jamais_par_une_redirection_au_dehors() {
    let (w, idp) = world_sso(&["leslignes.fr"], true, true, claims("s-lea", "lea@leslignes.fr"));
    let mut b = w.browser();
    // Un lien : départ direct.
    let r = b.get("/compte/connexion?lang=fr");
    assert_eq!(location(&r), "/compte/sso/0?lang=fr");
    depart(&mut b, &idp, "/compte/sso/0?lang=fr");
    // Le code d'une télé (formulaire en GET), sans session.
    let r = b.get("/compte/appareil?lang=fr&code=BCDFGHJK");
    assert_eq!(location(&r), "/compte/connexion?lang=fr");
    assert_eq!(b.get("/compte/connexion?lang=fr").status, 303);
    let r = b.get("/compte/sso/0?lang=fr");
    let page = html(&r);
    assert!(r.location.is_none() && page.contains("http-equiv=\"refresh\"") && page.contains("https://idp.exemple.fr/autoriser?"), "{page}");
    // La suite est finie : le lien suivant repart directement.
    assert!(!b.jar.contains_key(FORM_COOKIE));
    depart(&mut b, &idp, "/compte/sso/0?lang=fr");
    // Un envoi dont la session est finie.
    let r = b.post("/compte/export?lang=fr", &[]);
    assert!(r.location.is_some() && b.jar.contains_key(FORM_COOKIE), "{:?}", r.html);
    assert!(b.get("/compte/sso/0?lang=fr").location.is_none());
}

/// Un formulaire en GET de plus doit être dit à `GET_FORMS`.
#[test]
fn formulaires_en_get_connus() {
    for source in [include_str!("../../pages.rs"), include_str!("../../console_pages.rs")] {
        for form in source.split("method=\\\"get\\\" action=\\\"").skip(1) {
            let action = form.split('\\').next().unwrap();
            assert!(GET_FORMS.contains(&action), "{action}");
        }
    }
}
