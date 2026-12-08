//! Les retours du 03/12/2026 sur la console d'un relais auto-hébergé : « Pour bien
//! démarrer » qu'on peut masquer, et qui ne se montre pas à un simple Membre ;
//! « Qui peut l'ouvrir ? » quand un ordinateur arrive dans une famille ou une équipe.

use serde_json::json;

use super::lot2::{attach, linked, station};
use super::lot45::{computers, device, person, with_totp};
use super::*;
use crate::accounts::orgs::{Kind, Role};

/// La page, les apostrophes rendues (`&#39;` → `'`), les espaces fines (`\u{202F}`) en espaces.
fn txt(r: &Reply) -> String {
    html(r).replace("&#39;", "'").replace('\u{202F}', " ")
}

/// Une personne connectée, le tour d'accueil déjà vu.
fn welcomed(w: &World, email: &str, name: &str, ip: &str) -> Browser {
    let b = person(w, email, name, ip);
    let id = w.acc.db().account_by_email(email).unwrap().unwrap().id;
    let now = w.now();
    w.acc.db().set_welcomed(id, now).unwrap();
    b
}

#[test]
fn pour_bien_demarrer_se_masque_et_ne_concerne_pas_un_simple_membre() {
    let w = world(true);
    let mut ana = welcomed(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let page = txt(&ana.get("/compte/ordinateurs?lang=fr"));
    assert!(page.contains("id=\"demarrer\"") && page.contains("class=\"ka-starter\""), "{page}");
    assert!(page.contains("action=\"/compte/demarrer/masquer?lang=fr\"") && page.contains(">Masquer</button>"), "{page}");
    assert!(txt(&ana.get("/compte/ordinateurs?lang=en")).contains(">Hide</button>"));
    // « Masquer » : retenu pour le compte, dans tous les navigateurs.
    let r = ana.post("/compte/demarrer/masquer?lang=fr", &[]);
    assert_eq!(location(&r), "/compte/ordinateurs?lang=fr");
    let page = txt(&ana.get("/compte/ordinateurs?lang=fr"));
    assert!(!page.contains("id=\"demarrer\"") && !page.contains("class=\"ka-starter\""), "{page}");
    let mut ailleurs = w.browser_at("192.0.2.30");
    ailleurs.sign_in("ana@exemple.org", PASSWORD);
    assert!(!txt(&ailleurs.get("/compte/ordinateurs?lang=fr")).contains("id=\"demarrer\""));

    // Léa n'est que Membre de la famille d'Ana, sans ordinateur à elle : pas de carte.
    let mut lea = welcomed(&w, "lea@exemple.org", "Léa", "192.0.2.11");
    let ana_id = w.acc.db().account_by_email("ana@exemple.org").unwrap().unwrap().id;
    let lea_id = w.acc.db().account_by_email("lea@exemple.org").unwrap().unwrap().id;
    assert!(txt(&lea.get("/compte/ordinateurs?lang=fr")).contains("id=\"demarrer\""), "sans famille : les étapes la concernent");
    let family = w.acc.db().create_org("Famille Martin", Kind::Family, ana_id, 0).unwrap();
    let now = w.now();
    w.acc.db().set_member(family.id, lea_id, Role::Member, now).unwrap();
    let page = txt(&lea.get("/compte/ordinateurs?lang=fr"));
    assert!(!page.contains("id=\"demarrer\"") && !page.contains("class=\"ka-starter\""), "{page}");
    // Administratrice de la famille : les étapes reviennent.
    w.acc.db().set_member(family.id, lea_id, Role::Admin, now).unwrap();
    assert!(txt(&lea.get("/compte/ordinateurs?lang=fr")).contains("id=\"demarrer\""));
}
