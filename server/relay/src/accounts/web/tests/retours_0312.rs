//! Les retours du 03/12/2026 sur la console d'un relais auto-hébergé : « Pour bien
//! démarrer » qu'on peut masquer, et qui ne se montre pas à un simple Membre ;
//! « Qui peut l'ouvrir ? » quand un ordinateur arrive dans une famille ou une équipe.

use kybernow_tunnel::msg::Msg;
use serde_json::json;

use super::lot2::{attach, linked, station};
use super::lot45::{computers, device, person, with_totp};
use super::*;
use crate::accounts::orgs::{Kind, Org, Role};
use crate::accounts::people::Subject;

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

/// Crée une famille ou une équipe depuis la console (double authentification déjà active).
fn new_org(w: &World, b: &mut Browser, email: &str, name: &str, genre: &str) -> Org {
    b.post("/compte/organisations/creer?lang=fr", &[("nom", name), ("genre", genre)]);
    let id = w.acc.db().account_by_email(email).unwrap().unwrap().id;
    w.acc.db().orgs_of(id).unwrap().into_iter().map(|(o, _)| o).find(|o| o.name == name).unwrap()
}

/// Retours du 03/12 : sa femme, Membre de la famille, ne voyait pas le PC (« Propriétaires et
/// Administrateurs seulement »). « Qui peut l'ouvrir ? » à l'arrivée dans la famille ou l'équipe, et
/// « Donner l'accès » sur la page de la famille ou de l'équipe.
#[test]
fn qui_peut_ouvrir_un_ordinateur_de_la_famille_ou_de_l_equipe() {
    let w = world(true);
    let link = linked(&w);
    let mut ana = welcomed(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    with_totp(&w, &mut ana, "ana@exemple.org");
    let family = new_org(&w, &mut ana, "ana@exemple.org", "Famille Martin", "famille");
    let _lea = welcomed(&w, "lea@exemple.org", "Léa", "192.0.2.11");
    let lea_id = w.acc.db().account_by_email("lea@exemple.org").unwrap().unwrap().id;
    let now = w.now();
    w.acc.db().set_member(family.id, lea_id, Role::Member, now).unwrap();
    let lea = device(&w, "lea@exemple.org", "iPad de Léa");

    // Rattaché à la famille : la question, « Toute la famille » cochée par défaut.
    let st = station(61);
    link.online.lock().unwrap().insert(st.clone());
    let (code, _, _) = w.acc.attach_request(&st, "PC du salon");
    let r = ana.post("/compte/rattacher?lang=fr", &[("code", &code), ("action", "rattacher"), ("proprietaire", &family.public_id)]);
    assert_eq!(location(&r), format!("/compte/ordinateur?lang=fr&id={st}&qui=1"));
    let page = txt(&ana.get(location(&r)));
    let sheet = after(&page, "id=\"qui\"").to_string();
    assert!(page.contains("ka-sheet-wrap is-open\" id=\"qui\""), "ouverte d'emblée");
    assert!(sheet.contains("Qui peut l'ouvrir ?") && sheet.contains("PC du salon est à Famille Martin. Ses Propriétaires et Administrateurs peuvent toujours l'ouvrir."), "{sheet}");
    assert!(sheet.contains(r#"value="tous" checked> Toute la famille"#) && sheet.contains("Seulement les Propriétaires et Administrateurs") && sheet.contains("Choisir des personnes"));
    assert!(sheet.contains(">Valider</button>"));
    assert_eq!(computers(&w, &lea), json!([]), "Membre : rien tant qu'on ne lui ouvre pas");
    // « Choisir des personnes » : « Ajouter une personne » ; « Seulement… » : rien de plus.
    assert_eq!(location(&ana.post("/compte/ordinateur/qui?lang=fr", &[("id", &st), ("qui", "choisir")])), format!("/compte/ordinateur?lang=fr&id={st}#ajouter"));
    assert_eq!(location(&ana.post("/compte/ordinateur/qui?lang=fr", &[("id", &st), ("qui", "gestion")])), format!("/compte/ordinateur?lang=fr&id={st}"));
    assert_eq!(computers(&w, &lea), json!([]));

    // La page de la famille : « Donner l'accès » sous « Propriétaires et Administrateurs seulement ».
    let org_page = txt(&ana.get(&format!("/compte/organisation?id={}&vue=ordinateurs&lang=fr", family.public_id)));
    assert!(org_page.contains("Propriétaires et Administrateurs seulement"), "{org_page}");
    assert!(org_page.contains(&format!("href=\"/compte/ordinateur?lang=fr&amp;id={st}&amp;qui=1\">Donner l'accès</a>")), "{org_page}");
    let mut lea_b = w.browser_at("192.0.2.31");
    lea_b.sign_in("lea@exemple.org", PASSWORD);
    let member_page = txt(&lea_b.get(&format!("/compte/organisation?id={}&vue=ordinateurs&lang=fr", family.public_id)));
    assert!(!member_page.contains("Donner l'accès"), "un Membre ne gère pas");
    assert_eq!(lea_b.post("/compte/ordinateur/qui?lang=fr", &[("id", &st), ("qui", "tous")]).status, 404);
    // « Toute la famille » : Léa le voit, avec Session.
    let r = ana.post("/compte/ordinateur/qui?lang=fr", &[("id", &st), ("qui", "tous")]);
    assert!(txt(&r).contains("Accès enregistré"));
    assert_eq!(computers(&w, &lea)[0]["rights"], json!(["session"]));
    assert!(txt(&ana.get(&format!("/compte/organisation?id={}&vue=ordinateurs&lang=fr", family.public_id))).contains("Famille Martin : Ouvrir le bureau"));
    // « Ouvrir à une famille ou une équipe » propose aussi la famille propriétaire.
    assert!(txt(&ana.get(&format!("/compte/ordinateur?id={st}&lang=fr"))).contains(&format!("<option value=\"{}\">Famille Martin (toute la famille)</option>", family.public_id)));

    // Déplacé vers une équipe : la question, « Seulement les Propriétaires et Administrateurs » par défaut.
    let team = new_org(&w, &mut ana, "ana@exemple.org", "L'atelier", "equipe");
    let mine = station(62);
    attach(&w, &mut ana, &mine);
    let r = ana.post("/compte/ordinateur/deplacer?lang=fr", &[("id", &mine), ("vers", &team.public_id), ("action", "deplacer")]);
    let page = txt(&r);
    assert!(page.contains("PC du salon est maintenant à L'atelier.") && page.contains("ka-sheet-wrap is-open\" id=\"qui\""), "{page}");
    assert!(after(&page, "id=\"qui\"").contains(r#"value="gestion" checked> Seulement les Propriétaires et Administrateurs"#));
    assert!(after(&page, "id=\"qui\"").contains("> Toute l'équipe"));

    // Jeton d'enrôlement : « Qui peut l'ouvrir ? », « Toute l'équipe ».
    let deploy = txt(&ana.get(&format!("/compte/organisation/deployer?id={}&lang=fr", team.public_id)));
    assert!(deploy.contains("Qui peut l'ouvrir ?") && deploy.contains(r#"<option value="" selected>Seulement les Propriétaires et Administrateurs</option><option value="org">Toute l'équipe</option>"#), "{deploy}");
    let r = ana.post(
        "/compte/organisation/jetons/creer?lang=fr",
        &[("id", &team.public_id), ("nom", "Postes"), ("jours", "7"), ("nombre", "2"), ("groupe", "org"), ("session", "1")],
    );
    let text = txt(&r);
    assert!(text.contains("toute l'équipe : Ouvrir le bureau"), "{text}");
    let token = between(&text, "<p class=\"token\">", "<").to_string();
    let enrolled = station(63);
    assert!(matches!(w.acc.enroll(&enrolled, &token, "POSTE-01", 1), Msg::Attached(_)));
    let grants = w.acc.db().grants_of(&enrolled).unwrap();
    assert!(matches!(&grants[..], [g] if matches!(&g.subject, Subject::Org { .. }) && g.rights == kybernow_tunnel::access::Rights::new([kybernow_tunnel::access::Right::Session])));
    // Sans choix : les Propriétaires et Administrateurs seulement, aucun droit donné.
    let r = ana.post("/compte/organisation/jetons/creer?lang=fr", &[("id", &team.public_id), ("nom", "Admins"), ("jours", "7"), ("nombre", "2"), ("session", "1")]);
    let token = between(&txt(&r), "<p class=\"token\">", "<").to_string();
    let quiet = station(64);
    assert!(matches!(w.acc.enroll(&quiet, &token, "POSTE-02", 2), Msg::Attached(_)));
    assert!(w.acc.db().grants_of(&quiet).unwrap().is_empty());
}
