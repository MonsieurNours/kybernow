//! Le compte de démonstration de l'App Review (docs/comptes.md, « Compte de démonstration ») :
//! `kybernow-relay accounts demo` le crée ou le remet à neuf ; il se connecte sans code et ne peut
//! ni activer la double authentification, ni ajouter de passkey, ni recevoir de mot de passe oublié.

use kybernow_tunnel::access::{Right, Rights};

use super::lot45::person;
use super::*;

const DEMO: &str = "review@exemple.org";

fn with_station(w: &World) -> i64 {
    person(w, "ana@exemple.org", "Ana", "192.0.2.10");
    let ana = w.acc.db().account_by_email("ana@exemple.org").unwrap().unwrap().id;
    w.acc.db().attach_station("st-demo", "PC-DEMO", ana, ana, w.now()).unwrap();
    ana
}

#[test]
fn compte_de_demo_sans_double_authentification() {
    let w = world(true);
    with_station(&w);
    assert_eq!(w.acc.make_demo(DEMO, "", PASSWORD, "pc-demo").unwrap(), "PC-DEMO", "le nom, sans tenir compte de la casse");
    let db = w.acc.db();
    let demo = db.account_by_email(DEMO).unwrap().unwrap();
    assert!(demo.verified() && db.is_demo(demo.id).unwrap());
    let st = db.station("st-demo").unwrap().unwrap();
    drop(db);
    assert_eq!(w.acc.rights_on(&demo, &st), Some(Rights::new([Right::Session])), "le bureau, pas Administrer ni le prêt");

    // Connexion sans code ; la page « Protégez votre compte » renvoie au compte.
    let mut b = w.browser_at("17.0.0.1");
    assert_eq!(location(&b.sign_in(DEMO, PASSWORD)), "/compte/ordinateurs?lang=fr");
    assert_eq!(location(&b.get("/compte/proteger?lang=fr")), "/compte?lang=fr");
    // Ni double authentification, ni passkey.
    let refused = "Ce compte de démonstration ne peut pas changer sa sécurité";
    assert!(html(&b.get("/compte/double-authentification?lang=fr")).contains(refused));
    let r = b.post("/compte/double-authentification?lang=fr", &[("code", "123456")]);
    assert!(html(&r).contains(refused));
    assert!(w.acc.db().totp(demo.id).unwrap().is_none());
    assert!(html(&b.post("/compte/passkeys/ajouter?lang=fr", &[("client_data", "x"), ("attestation", "y")])).contains(refused));
    // Mot de passe oublié : la même réponse, sans e-mail.
    let mut other = w.browser_at("17.0.0.2");
    other.post("/compte/oubli?lang=fr", &[("email", DEMO)]);
    assert!(w.outbox.last_to(DEMO).is_none());
}

#[test]
fn remise_a_neuf_et_apres_suppression() {
    let w = world(true);
    let ana = with_station(&w);
    w.acc.make_demo(DEMO, "App Review", PASSWORD, "st-demo").unwrap();
    let id = w.acc.db().account_by_email(DEMO).unwrap().unwrap().id;
    // Ce qu'un testeur aurait pu ajouter avant le marquage part à la remise à neuf.
    w.acc.db().set_pending_totp(id, b"x").unwrap();
    w.acc.db().activate_totp(id, 0, w.now()).unwrap();
    let key = crate::accounts::store::NewPasskey { credential: b"c".to_vec(), public_key: b"k".to_vec(), alg: -7, counter: 0 };
    w.acc.db().add_passkey(id, &key, "Clé", "", w.now()).unwrap();
    w.acc.make_demo(DEMO, "", "un autre mot de passe", "st-demo").unwrap();
    assert!(w.acc.db().totp(id).unwrap().is_none() && w.acc.db().passkeys(id).unwrap().is_empty());
    let mut b = w.browser_at("17.0.0.1");
    assert_eq!(location(&b.sign_in(DEMO, "un autre mot de passe")), "/compte/ordinateurs?lang=fr");
    // Supprimé (Apple essaie la suppression) : la commande le recrée.
    assert!(w.acc.db().delete_account(id).unwrap().is_some());
    w.acc.make_demo(DEMO, "", PASSWORD, "st-demo").unwrap();
    assert!(w.acc.db().account_by_email(DEMO).unwrap().is_some());
    // Refus : le propriétaire, un ordinateur inconnu, deux ordinateurs du même nom.
    assert!(w.acc.make_demo("ana@exemple.org", "", PASSWORD, "st-demo").is_err());
    assert!(w.acc.make_demo(DEMO, "", PASSWORD, "PC-INCONNU").is_err());
    w.acc.db().attach_station("st-2", "PC-DEMO", ana, ana, w.now()).unwrap();
    assert!(w.acc.make_demo(DEMO, "", PASSWORD, "PC-DEMO").is_err());
    assert!(w.acc.make_demo(DEMO, "", PASSWORD, "st-2").is_ok(), "l’identifiant lève le doute");
}

#[test]
fn un_compte_ordinaire_n_est_pas_de_demo() {
    let w = world(true);
    with_station(&w);
    let ana = w.acc.db().account_by_email("ana@exemple.org").unwrap().unwrap().id;
    assert!(!w.acc.db().is_demo(ana).unwrap());
}
