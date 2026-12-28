//! Ce que l'espace de la 0.90 ajoute : changer son nom, retirer tous les accès de quelqu'un, chercher
//! un ordinateur, « Votre relais » pour qui le gère.

use super::lot2::{attach, linked, station};
use super::lot45::person;
use super::*;

fn txt(r: &Reply) -> String {
    html(r).replace('\u{202F}', " ")
}

#[test]
fn changer_son_nom() {
    let w = world(true);
    let mut ana = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let r = ana.post("/compte/nom?lang=fr", &[("nom", "  Ana <b>\u{202E}Martin ")]);
    assert!(txt(&r).contains("Votre nom est changé.") && txt(&r).contains("Ana &lt;b&gt;Martin") && !txt(&r).contains("Ana <b>"), "{}", txt(&r));
    assert_eq!(w.acc.db().account_by_email("ana@exemple.org").unwrap().unwrap().name, "Ana <b>Martin");
    assert!(txt(&ana.post("/compte/nom?lang=fr", &[("nom", "   ")])).contains("Entrez votre nom."));
    assert_eq!(w.acc.db().account_by_email("ana@exemple.org").unwrap().unwrap().name, "Ana <b>Martin");
    // Sans session, ou sans le jeton du formulaire : rien.
    let mut other = w.browser_at("192.0.2.99");
    other.post("/compte/nom?lang=fr", &[("nom", "Pirate")]);
    assert_eq!(w.acc.db().account_by_email("ana@exemple.org").unwrap().unwrap().name, "Ana <b>Martin");
}

#[test]
fn retirer_tous_les_acces_de_quelqu_un() {
    let w = world(true);
    let link = linked(&w);
    let (one, two, other) = (station(71), station(72), station(73));
    for s in [&one, &two, &other] {
        link.online.lock().unwrap().insert(s.clone());
    }
    let mut ana = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let mut zoe = person(&w, "zoe@exemple.org", "Zoé", "192.0.2.12");
    let _lea = person(&w, "lea@exemple.org", "Léa", "192.0.2.11");
    attach(&w, &mut ana, &one);
    attach(&w, &mut ana, &two);
    attach(&w, &mut zoe, &other);
    for s in [&one, &two, &other] {
        let b = if s == &other { &mut zoe } else { &mut ana };
        b.post("/compte/ordinateur/ajouter?lang=fr", &[("id", s), ("email", "lea@exemple.org"), ("session", "1")]);
        w.accept_invites("lea@exemple.org");
    }
    ana.post("/compte/ordinateur/ajouter?lang=fr", &[("id", &one), ("email", "sam@exemple.org"), ("session", "1")]);
    let lea = w.acc.db().account_by_email("lea@exemple.org").unwrap().unwrap();
    let page = txt(&ana.get("/compte/personnes?lang=fr"));
    let key = format!("compte:{}", lea.id);
    assert!(page.contains(&format!("name=\"qui\" value=\"{key}\"")) && page.contains("Léa") && page.contains("sam@exemple.org"), "{page}");
    let opened = |s: &str| w.acc.db().granted_rights(lea.id, s, w.now()).unwrap_or_default();
    assert!(!opened(&one).is_empty() && !opened(&two).is_empty() && !opened(&other).is_empty());
    let r = ana.post("/compte/personnes/retirer?lang=fr", &[("qui", &key)]);
    assert!(txt(&r).contains("Accès retiré."));
    // Ses deux ordinateurs à elle ; celui de Zoé n'a pas bougé, ni l'invitation de Sam.
    assert!(opened(&one).is_empty() && opened(&two).is_empty() && !opened(&other).is_empty());
    assert!(txt(&ana.get("/compte/personnes?lang=fr")).contains("sam@exemple.org"));
    // Une clé inconnue, ou celle d'une personne d'un autre : rien ne change.
    for qui in ["", "compte:999", "org:1", &key] {
        assert!(!txt(&ana.post("/compte/personnes/retirer?lang=fr", &[("qui", qui)])).contains("Accès retiré."), "{qui}");
    }
    assert!(!opened(&other).is_empty());
}

#[test]
fn chercher_un_ordinateur_et_votre_relais() {
    let mut w = world(true);
    Arc::get_mut(&mut w.acc).expect("seul").managers = vec!["Ana@exemple.org".into()];
    let link = linked(&w);
    let mut ana = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let mut lea = person(&w, "lea@exemple.org", "Léa", "192.0.2.11");
    for b in [&mut ana, &mut lea] {
        b.post("/compte/bienvenue?lang=fr", &[]);
    }
    for n in 81..91 {
        let s = station(n);
        link.online.lock().unwrap().insert(s.clone());
        attach(&w, &mut ana, &s);
        w.acc.db().attach_station(&s, &format!("Poste {n}"), 1, 1, w.now()).unwrap();
    }
    let page = txt(&ana.get("/compte/ordinateurs?lang=fr"));
    assert!(page.contains("name=\"nom\" type=\"search\"") && page.contains("href=\"/gestion?lang=fr\""));
    let found = txt(&ana.get("/compte/ordinateurs?lang=fr&nom=poste%2085"));
    assert!(found.contains("Poste 85") && !found.contains("Poste 86"));
    let none = txt(&ana.get("/compte/ordinateurs?lang=fr&nom=%22%3E%3Cb%3E"));
    assert!(none.contains("Aucun ordinateur à ce nom.") && none.contains("value=\"&quot;&gt;&lt;b&gt;\""), "{none}");
    // « Votre relais » : pour qui le gère seulement ; rien de ce que le lot suivant montrera.
    let hers = txt(&lea.get("/compte/ordinateurs?lang=fr"));
    assert!(!hers.contains("/gestion") && hers.contains("Rattachez votre ordinateur"));
    for page in [&page, &found, &hers] {
        assert!(!page.contains("Ouvrir dans le navigateur") && !page.contains("Réveiller"));
    }
}
