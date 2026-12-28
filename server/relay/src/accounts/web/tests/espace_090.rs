//! Ce que l'espace de la 0.90 ajoute : changer son nom, retirer tous les accès de quelqu'un, chercher
//! un ordinateur, « Votre relais » pour qui le gère.

use super::lot2::{attach, linked, station};
use super::lot45::person;
use super::sso_comptes::connect_app;
use super::*;
use crate::accounts::orgs::{Kind, Role};
use kybernow_tunnel::access::{Right, Rights};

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

/// Une équipe gérée par Ana (protégée), Léa et Hugo membres, un ordinateur de l'équipe.
fn team(w: &World, ana: &mut Browser) -> (crate::accounts::orgs::Org, i64, i64, String) {
    let _ = person(w, "lea@exemple.org", "Léa", "192.0.2.11");
    let _ = person(w, "hugo@exemple.org", "Hugo", "192.0.2.13");
    super::lot45::with_totp(w, ana, "ana@exemple.org");
    let db = w.acc.db();
    let id = |e: &str| db.account_by_email(e).unwrap().unwrap().id;
    let (a, lea, hugo) = (id("ana@exemple.org"), id("lea@exemple.org"), id("hugo@exemple.org"));
    let org = db.create_org("Atelier", Kind::Team, a, w.now()).unwrap();
    db.set_member(org.id, lea, Role::Member, w.now()).unwrap();
    db.set_member(org.id, hugo, Role::Member, w.now()).unwrap();
    let st = station(74);
    db.attach_station_to_org(&st, "Rendu", org.id, Some(a), None, w.now()).unwrap();
    (org, lea, hugo, st)
}

/// « Retirer tous ses accès » : ce qui vient d'une équipe ou d'un groupe reste, et la page le dit,
/// avant et après, avec le lien pour le retirer là.
#[test]
fn ce_qui_reste_apres_un_retrait() {
    use crate::accounts::station_groups::GroupTarget;
    let w = world(true);
    let link = linked(&w);
    let mut ana = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let (org, lea, _, st) = team(&w, &mut ana);
    let own = station(75);
    link.online.lock().unwrap().insert(own.clone());
    attach(&w, &mut ana, &own);
    let session = Rights::new([Right::Session]);
    let (grp, sg) = {
        let db = w.acc.db();
        db.grant_person(&own, lea, &session, None, 1, w.now()).unwrap();
        db.grant_person(&st, lea, &session, None, 1, w.now()).unwrap();
        let grp = db.create_group(org.id, "Image", w.now()).unwrap().unwrap();
        db.set_group_member(org.id, grp, lea, true).unwrap();
        db.grant_group(&st, grp, &session, 1, w.now()).unwrap();
        let sg = db.create_station_group(org.id, "Postes", w.now()).unwrap().unwrap();
        db.set_station_group_member(org.id, sg, &st, true).unwrap();
        db.grant_station_group(sg, GroupTarget::Org(org.id), &session, None, 1, w.now()).unwrap();
        (grp, sg)
    };
    let page = txt(&ana.get("/compte/personnes?lang=fr"));
    assert!(page.contains("Retirer ses accès directs") && page.contains("Léa ouvre encore :"), "{page}");
    assert!(page.contains("Léa ne pourra plus ouvrir PC du salon."), "{page}");
    assert!(page.contains("Rendu, par le groupe Image de Atelier.") && page.contains(&format!("vue=groupes#groupe-{grp}")));
    assert!(page.contains("par le groupe d’ordinateurs Postes de Atelier.") && page.contains(&format!("vue=ordinateurs#ordinateurs-{sg}")));
    let key = format!("compte:{lea}");
    let r = txt(&ana.post("/compte/personnes/retirer?lang=fr", &[("qui", &key)]));
    assert!(r.contains("Accès direct retiré.") && r.contains("Rendu, par le groupe Image de Atelier.") && !r.contains("Accès retiré."), "{r}");
    let rights = |s: &str| w.acc.db().granted_rights(lea, s, w.now()).unwrap();
    assert!(rights(&own).is_empty() && !rights(&st).is_empty());
    // Les autres chemins retirés, il ne reste rien.
    {
        let db = w.acc.db();
        db.set_group_member(org.id, grp, lea, false).unwrap();
        let id = db.group_grants(sg).unwrap()[0].id;
        db.delete_group_grant(org.id, id).unwrap();
    }
    assert!(rights(&st).is_empty());
    // Son rôle ouvre aussi : dit avec les membres.
    w.acc.db().set_member(org.id, lea, Role::Admin, w.now()).unwrap();
    w.acc.db().grant_person(&st, lea, &session, None, 1, w.now()).unwrap();
    let page = txt(&ana.get(&format!("/compte/ordinateur?id={st}&lang=fr")));
    assert!(page.contains("Rendu, par son rôle dans Atelier.") && page.contains(&format!("vue=membres#membre-{lea}")), "{page}");
}

/// Un retrait qui fait perdre un accès à d'autres le dit et demande confirmation ; les autres ont
/// une phrase au-dessus de leur bouton.
#[test]
fn chaque_retrait_dit_ce_qu_il_fait() {
    let w = world(true);
    let _link = linked(&w);
    let mut ana = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let (org, lea, hugo, st) = team(&w, &mut ana);
    let (grant, grp) = {
        let db = w.acc.db();
        let grant = db.grant_person(&st, lea, &Rights::new([Right::Session, Right::Admin]), None, 1, w.now()).unwrap();
        db.grant_person(&st, hugo, &Rights::new([Right::Session]), None, lea, w.now()).unwrap();
        let grp = db.create_group(org.id, "Image", w.now()).unwrap().unwrap();
        db.set_group_member(org.id, grp, hugo, true).unwrap();
        (grant, grp)
    };
    // L'accès de Léa : Hugo tient le sien d'elle. Le bouton du panneau mène à la confirmation.
    let page = txt(&ana.get(&format!("/compte/ordinateur?id={st}&lang=fr")));
    assert!(page.contains("Hugo perd aussi l’accès que Léa lui a donné."), "{page}");
    assert!(page.contains(&format!("href=\"#acces-{grant}-retirer\"")) && page.contains(&format!("id=\"acces-{grant}-retirer\" role=\"dialog\"")));
    // Le membre : de même.
    let page = txt(&ana.get(&format!("/compte/organisation?id={}&vue=membres&lang=fr", org.public_id)));
    assert!(page.contains("Léa perd les accès que l’équipe lui donne") && page.contains(&format!("href=\"#membre-{lea}-retirer\"")), "{page}");
    // Hugo n'a rien donné : sa phrase, et le bouton agit.
    assert!(page.contains("Hugo perd les accès que l’équipe lui donne") && !page.contains(&format!("#membre-{hugo}-retirer")));
    // Un groupe qui n'ouvre rien, puis qui ouvre un ordinateur.
    let groups = format!("/compte/organisation?id={}&vue=groupes&lang=fr", org.public_id);
    assert!(txt(&ana.get(&groups)).contains("Personne ne perd d’accès"));
    w.acc.db().grant_group(&st, grp, &Rights::new([Right::Session]), 1, w.now()).unwrap();
    let page = txt(&ana.get(&groups));
    assert!(page.contains("Hugo perd l’accès à Rendu, sauf si cet accès vient aussi d’ailleurs.") && page.contains(&format!("#groupe-{grp}-retirer")), "{page}");
    // Un jeton : un panneau et sa phrase.
    ana.post("/compte/organisation/jetons/creer?lang=fr", &[("id", &org.public_id), ("nom", "Salle"), ("nombre", "3"), ("jours", "30"), ("session", "1")]);
    let page = txt(&ana.get(&format!("/compte/organisation/deployer?id={}&lang=fr", org.public_id)));
    assert!(page.contains("Il ne pourra plus rattacher d’ordinateur.") && page.contains("href=\"#jeton-"), "{page}");
    // Ce qui est annoncé est ce qui arrive.
    assert_eq!(w.acc.db().delegated_by(&st, lea, w.now()).unwrap().len(), 1);
    ana.post("/compte/ordinateur/retirer?lang=fr", &[("id", &st), ("acces", &grant.to_string())]);
    assert!(!w.acc.db().grants_of(&st).unwrap().iter().any(|g| matches!(&g.subject, crate::accounts::people::Subject::Person { account, .. } if *account == hugo)));
}

/// La dernière passkey d'un compte sans application de codes : la page dit ce qui s'arrête.
#[test]
fn retirer_sa_derniere_passkey() {
    let w = world(true);
    w.acc.add_verified("ana@exemple.org", "Ana", PASSWORD).unwrap();
    let mut b = w.browser();
    b.sign_in("ana@exemple.org", PASSWORD);
    for n in 1..=2 {
        let mut key = Authenticator::new(ES256, "https://share.test");
        let id = w.account_id("ana@exemple.org");
        key.user = w.acc.db().webauthn_user(id).unwrap();
        b.add_passkey(&key);
        let page = txt(&b.get("/compte?lang=fr"));
        assert_eq!(page.contains("C’est sa seule protection"), n == 1, "{page}");
        assert_eq!(page.matches("Elle n’ouvrira plus votre compte.").count(), n);
    }
}

#[test]
fn petits_points_du_compte_et_de_l_equipe() {
    // Sans e-mails, pas de « Changer » qui ne mènerait à rien.
    for (smtp, there) in [(true, true), (false, false)] {
        let w = world(smtp);
        w.acc.add_verified("ana@exemple.org", "Ana", PASSWORD).unwrap();
        let mut b = w.browser();
        b.sign_in("ana@exemple.org", PASSWORD);
        let page = txt(&b.get("/compte?lang=fr"));
        assert_eq!(page.contains("href=\"/compte/oubli"), there);
        assert_eq!(page.contains("Ce relais n’envoie pas d’e-mails"), !there);
    }
    // Un accès terminé n'est plus « Ouvert à… ».
    let w = world(true);
    let _link = linked(&w);
    let mut ana = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let (org, lea, _, st) = team(&w, &mut ana);
    w.acc.db().grant_person(&st, lea, &Rights::new([Right::Session]), Some(w.now() + 3600), 1, w.now()).unwrap();
    let url = format!("/compte/organisation?id={}&vue=ordinateurs&lang=fr", org.public_id);
    assert!(txt(&ana.get(&url)).contains("Ouvert à Léa"));
    w.advance(7200);
    let page = txt(&ana.get(&url));
    assert!(!page.contains("Ouvert à Léa") && page.contains("Propriétaires et administrateurs seulement"), "{page}");
    // « Voir vos appareils » mène à une partie de la page qui existe.
    connect_app(&w, &mut ana);
    assert!(txt(&ana.get("/compte?lang=fr")).contains("id=\"appareils\""));
}

/// Un compte pas encore vérifié n'est pas salué par le nom tapé, et un nom ne porte pas d'adresse web.
#[test]
fn noms_et_e_mails() {
    let w = world(true);
    let mut b = w.browser_at("192.0.2.40");
    let sign_up = |b: &mut Browser, name: &str| b.post("/compte/inscription?lang=fr", &[("name", name), ("email", "nora@exemple.org"), ("password", PASSWORD), ("conditions", "1")]);
    for name in ["Nora www.ailleurs.test", "Nora HTTPS://ailleurs.test"] {
        let page = txt(&sign_up(&mut b, name));
        assert!(page.contains("Un nom ne peut pas contenir d’adresse web") && page.contains("id=\"name-e\""), "{page}");
        assert!(w.acc.db().account_by_email("nora@exemple.org").unwrap().is_none());
    }
    assert!(sign_up(&mut b, "Nora").location.is_some());
    let mail = w.mail("nora@exemple.org");
    assert!(mail.text.contains("\n\nBonjour,\n\n") && !mail.text.contains("Nora") && !mail.html.contains("Nora"), "{}", mail.text);
    // La même adresse, reprise avant d'être vérifiée : pas de nom non plus.
    let mut c = w.browser_at("192.0.2.41");
    sign_up(&mut c, "Autre");
    assert!(!w.mail("nora@exemple.org").text.contains("Nora"));

    let link = linked(&w);
    let mut ana = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    assert!(txt(&ana.post("/compte/nom?lang=fr", &[("nom", "Ana www.x")])).contains("Un nom ne peut pas contenir d’adresse web"));
    assert_eq!(w.acc.db().account_by_email("ana@exemple.org").unwrap().unwrap().name, "Ana");
    super::lot45::with_totp(&w, &mut ana, "ana@exemple.org");
    assert!(txt(&ana.post("/compte/organisations/creer?lang=fr", &[("genre", "equipe"), ("nom", "http://x")])).contains("Un nom ne peut pas contenir d’adresse web"));
    let id = w.account_id("ana@exemple.org");
    assert!(w.acc.db().orgs_of(id).unwrap().is_empty());
    let org = w.acc.db().create_org("Atelier", Kind::Team, id, w.now()).unwrap();
    assert!(txt(&ana.post("/compte/organisation/renommer?lang=fr", &[("id", &org.public_id), ("nom", "www.x")])).contains("Un nom ne peut pas contenir d’adresse web"));
    assert_eq!(w.acc.db().org(org.id).unwrap().unwrap().name, "Atelier");
    // Un ordinateur : refusé à la page, sans user son code.
    let st = station(76);
    link.online.lock().unwrap().insert(st.clone());
    let (code, _, _) = w.acc.attach_request(&st, "PC www.ailleurs.test");
    assert!(txt(&ana.get(&format!("/compte/rattacher?lang=fr&code={code}"))).contains("Cet ordinateur doit changer de nom"));
    ana.post("/compte/rattacher?lang=fr", &[("code", &code), ("action", "rattacher"), ("proprietaire", "moi")]);
    assert!(w.acc.db().station(&st).unwrap().is_none());
    // Sans personne devant : l'adresse perd sa forme.
    assert_eq!(crate::accounts::stations::without_address("PC wWw.x http://y"), "PC www x http y");
}

/// Réduire des droits n'écrit pas « … vous ouvre … » ; en donner plus, si.
#[test]
fn reduire_des_droits_n_ecrit_rien() {
    let w = world(true);
    let link = linked(&w);
    let st = station(77);
    link.online.lock().unwrap().insert(st.clone());
    let mut ana = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let _ = person(&w, "lea@exemple.org", "Léa", "192.0.2.11");
    attach(&w, &mut ana, &st);
    let give = |b: &mut Browser, more: &[(&str, &str)]| {
        let form: Vec<(&str, &str)> = [("id", st.as_str()), ("email", "lea@exemple.org"), ("session", "1")].into_iter().chain(more.iter().copied()).collect();
        b.post("/compte/ordinateur/ajouter?lang=fr", &form)
    };
    give(&mut ana, &[("share", "1")]);
    w.accept_invites("lea@exemple.org");
    let count = || w.outbox.count_to("lea@exemple.org");
    let before = count();
    assert!(txt(&give(&mut ana, &[])).contains("ses droits sont mis à jour"));
    let end = crate::pages::t(Lang::En, "", "2030-01-31");
    give(&mut ana, &[("fin", &end)]);
    assert_eq!(count(), before, "des droits en moins, puis une fin : rien");
    give(&mut ana, &[("fin", &end), ("view", "1")]);
    assert_eq!(count(), before + 1, "un droit de plus");
    give(&mut ana, &[("view", "1")]);
    assert_eq!(count(), before + 2, "plus de fin");
}
