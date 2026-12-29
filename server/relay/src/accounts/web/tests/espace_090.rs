//! Ce que l'espace de la 0.90 ajoute : changer son nom, retirer tous les accès de quelqu'un, chercher
//! un ordinateur, « Votre relais » pour qui le gère.

use super::lot2::{attach, linked, station};
use super::lot45::person;
use super::sso_comptes::connect_app;
use super::*;
use crate::accounts::orgs::{Kind, Role};
use crate::accounts::reach::Reach;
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
    // Sans double authentification, ce rôle n'ouvre rien.
    assert!(!txt(&ana.get(&format!("/compte/ordinateur?id={st}&lang=fr"))).contains("par son rôle"));
    w.acc.db().set_pending_totp(lea, b"secret").unwrap();
    w.acc.db().activate_totp(lea, 1, w.now()).unwrap();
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
    let rows = w.acc.db().station(&st).unwrap().unwrap();
    let reach = Reach::load(&w.acc.db(), std::slice::from_ref(&rows), w.now()).unwrap();
    assert_eq!(reach.delegated(&rows, lea).len(), 1);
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

/// Celui qui n'est pas d'une équipe n'apprend ni son nom, ni qui en est ; d'une invitation qui attend,
/// rien n'est dit de plus que l'adresse.
#[test]
fn une_equipe_d_autrui_n_est_pas_nommee() {
    use crate::accounts::station_groups::GroupTarget;
    let w = world(true);
    let _link = linked(&w);
    let mut zoe = person(&w, "zoe@exemple.org", "Zoé", "192.0.2.12");
    let mut ana = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    super::lot45::with_totp(&w, &mut ana, "ana@exemple.org");
    super::lot45::with_totp(&w, &mut zoe, "zoe@exemple.org");
    let _ = person(&w, "lea@exemple.org", "Léa", "192.0.2.11");
    let _ = person(&w, "hugo@exemple.org", "Hugo Secret", "192.0.2.13");
    let (z, a, lea, hugo) = (w.account_id("zoe@exemple.org"), w.account_id("ana@exemple.org"), w.account_id("lea@exemple.org"), w.account_id("hugo@exemple.org"));
    let st = station(78);
    let session = Rights::new([Right::Session]);
    let org = {
        let db = w.acc.db();
        let org = db.create_org("Atelier Nord", Kind::Team, z, w.now()).unwrap();
        for m in [lea, hugo] {
            db.set_member(org.id, m, Role::Member, w.now()).unwrap();
        }
        db.attach_station_to_org(&st, "Rendu", org.id, Some(z), None, w.now()).unwrap();
        let sg = db.create_station_group(org.id, "Postes", w.now()).unwrap().unwrap();
        db.set_station_group_member(org.id, sg, &st, true).unwrap();
        db.grant_station_group(sg, GroupTarget::Org(org.id), &session, None, z, w.now()).unwrap();
        // Ana administre cet ordinateur sans être de l'équipe ; elle a ouvert à Léa, et invité Hugo.
        db.grant_person(&st, a, &Rights::new([Right::Session, Right::Admin]), None, z, w.now()).unwrap();
        db.grant_person(&st, lea, &session, None, a, w.now()).unwrap();
        db.grant_invite(&st, "hugo@exemple.org", &session, None, a, w.now()).unwrap();
        org
    };
    let page = txt(&ana.get("/compte/personnes?lang=fr"));
    assert!(page.contains("Rendu, par un accès donné à une équipe.") && !page.contains("Atelier Nord") && !page.contains("Postes"), "{page}");
    assert!(page.contains("hugo@exemple.org") && !page.contains("Hugo Secret") && page.matches("ouvre encore").count() == 1, "{page}");
    let key = format!("compte:{lea}");
    let r = txt(&ana.post("/compte/personnes/retirer?lang=fr", &[("qui", &key)]));
    assert!(r.contains("Accès direct retiré.") && r.contains("par un accès donné à une équipe") && !r.contains("Atelier Nord"), "{r}");
    let r = txt(&ana.post("/compte/personnes/retirer?lang=fr", &[("qui", "adresse:hugo@exemple.org")]));
    assert!(r.contains("Accès retiré.") && !r.contains("ouvre encore") && !r.contains("Hugo Secret"), "{r}");
    // Zoé, qui est de l'équipe, lit son nom.
    w.acc.db().grant_person(&st, lea, &session, None, z, w.now()).unwrap();
    assert!(txt(&zoe.get(&format!("/compte/ordinateur?id={st}&lang=fr"))).contains("par le groupe d’ordinateurs Postes de Atelier Nord"));
    let _ = org;
}

/// Ce qui est annoncé avant un retrait est ce qui arrive après : des situations tirées au sort,
/// comparées aux droits que le relais donne vraiment.
#[test]
fn l_annonce_d_un_retrait_dit_vrai() {
    use crate::accounts::people::Subject;
    use crate::accounts::station_groups::GroupTarget;

    struct Dice(u64);
    impl Dice {
        fn roll(&mut self, n: u64) -> u64 {
            self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) % n
        }
        fn rights(&mut self) -> Rights {
            let sets: [&[Right]; 4] = [&[Right::Session], &[Right::Admin], &[Right::Session, Right::Admin], &[Right::View]];
            Rights::new(sets[self.roll(4) as usize].iter().copied())
        }
        fn end(&mut self, now: i64) -> Option<i64> {
            [None, None, Some(now + 500), Some(now - 5)][self.roll(4) as usize]
        }
    }
    let scene = |seed: u64| {
        let mut d = Dice(seed);
        let w = world(false);
        let now = w.now();
        let mut people = Vec::new();
        {
            let db = w.acc.db();
            for n in 0..5 {
                let id = db.create_account(&format!("p{n}@exemple.org"), &format!("P{n}"), "h", "fr", Some(0), T0).unwrap().unwrap();
                if d.roll(2) == 0 {
                    db.set_pending_totp(id, b"secret").unwrap();
                    db.activate_totp(id, 1, now).unwrap();
                }
                people.push(id);
            }
            let orgs: Vec<_> = (0..2).map(|n| db.create_org(&format!("Org {n}"), Kind::Team, people[4], now).unwrap().id).collect();
            let mut groups = Vec::new();
            for org in &orgs {
                for p in &people[..4] {
                    if d.roll(2) == 0 {
                        db.set_member(*org, *p, [Role::Member, Role::Member, Role::Admin][d.roll(3) as usize], now).unwrap();
                    }
                }
                let grp = db.create_group(*org, "G", now).unwrap().unwrap();
                for p in &people[..4] {
                    if d.roll(2) == 0 {
                        let _ = db.set_group_member(*org, grp, *p, true);
                    }
                }
                groups.push(grp);
            }
            for (n, owner) in [None, Some(orgs[0])].into_iter().enumerate() {
                let st = station(90 + n as u8);
                match owner {
                    None => db.attach_station(&st, "PC", people[4], people[4], now).unwrap(),
                    Some(o) => {
                        db.attach_station_to_org(&st, "PC", o, Some(people[4]), None, now).unwrap();
                        let sg = db.create_station_group(o, "S", now).unwrap().unwrap();
                        db.set_station_group_member(o, sg, &st, true).unwrap();
                        let to = [GroupTarget::Org(o), GroupTarget::People(groups[0]), GroupTarget::Member(people[d.roll(4) as usize])][d.roll(3) as usize];
                        if d.roll(3) == 0 {
                            db.grant_station_group(sg, to, &d.rights(), d.end(now), people[4], now).unwrap();
                        }
                    }
                }
                for p in 0..4 {
                    if d.roll(3) > 0 {
                        let by = people[d.roll(5) as usize];
                        db.grant_person(&st, people[p], &d.rights(), d.end(now), by, now).unwrap();
                    }
                }
                if d.roll(2) == 0 {
                    db.grant_org(&st, orgs[d.roll(2) as usize], &d.rights(), people[d.roll(5) as usize], now).unwrap();
                }
                if d.roll(2) == 0 {
                    db.grant_group(&st, groups[d.roll(2) as usize], &d.rights(), people[d.roll(5) as usize], now).unwrap();
                }
            }
        }
        (w, people)
    };
    let (mut open, mut closed, mut lost) = (0, 0, 0);
    for seed in 1..=60 {
        for n in 0..2u8 {
            for p in 0..4usize {
                let (w, people) = scene(seed);
                let db = w.acc.db();
                let st = db.station(&station(90 + n)).unwrap().unwrap();
                let subject = Subject::Person { account: people[p], name: String::new(), email: String::new() };
                let Some(grant) = db.grants_of(&st.id).unwrap().into_iter().find(|g| matches!(g.subject, Subject::Person { account, .. } if account == people[p])) else { continue };
                let reach = Reach::load(&db, std::slice::from_ref(&st), w.now()).unwrap();
                let (ways, others) = (reach.ways(&subject, &st), reach.delegated(&st, people[p]).iter().map(|g| g.id).collect::<Vec<_>>());
                let live = |db: &Store| db.grants_of(&st.id).unwrap().into_iter().filter(|g| !g.expired(w.now()) && g.id != grant.id).map(|g| g.id).collect::<Vec<_>>();
                let before = live(&db);
                db.delete_grant(&st.id, grant.id).unwrap();
                db.drop_delegated(&st.id, people[p], w.now()).unwrap();
                let after = live(&db);
                assert_eq!(others, before.into_iter().filter(|id| !after.contains(id)).collect::<Vec<_>>(), "tirage {seed}, {n}, {p}");
                let account = db.account_at_rest(people[p]).unwrap().unwrap();
                drop(db);
                let really = w.acc.standing(&account, &st).is_some();
                assert_eq!(!ways.is_empty(), really, "tirage {seed}, ordinateur {n}, personne {p} : {ways:?}");
                *(if really { &mut open } else { &mut closed }) += 1;
                lost += usize::from(!others.is_empty());
            }
        }
    }
    // Les trois cas sont bien là.
    assert!(open > 30 && closed > 30 && lost > 30, "{open} {closed} {lost}");
}

/// « Personnes » lit les droits, les équipes et les groupes une fois, pas une fois par ordinateur.
#[test]
fn personnes_ne_relit_pas_par_ordinateur() {
    use std::cell::Cell;
    thread_local!(static READS: Cell<usize> = const { Cell::new(0) });
    fn read(_: rusqlite::trace::TraceEvent<'_>) {
        READS.with(|r| r.set(r.get() + 1));
    }
    let count = |stations: usize, people: usize| {
        let w = world(false);
        let id = w.acc.add_verified("ana@exemple.org", "Ana", PASSWORD).unwrap();
        let mut ana = w.browser();
        ana.sign_in("ana@exemple.org", PASSWORD);
        {
            let db = w.acc.db();
            let org = db.create_org("Atelier", Kind::Team, id, w.now()).unwrap();
            let accounts: Vec<i64> = (0..people).map(|n| db.create_account(&format!("p{n}@exemple.org"), &format!("P{n}"), "h", "fr", Some(0), T0).unwrap().unwrap()).collect();
            for a in &accounts {
                db.set_member(org.id, *a, Role::Member, w.now()).unwrap();
            }
            for n in 0..stations {
                let st = format!("st{n}");
                db.attach_station(&st, "PC", id, id, w.now()).unwrap();
                db.grant_org(&st, org.id, &Rights::new([Right::Session]), id, w.now()).unwrap();
                for a in &accounts {
                    db.grant_person(&st, *a, &Rights::new([Right::Session]), None, id, w.now()).unwrap();
                }
            }
            db.conn.trace_v2(rusqlite::trace::TraceEventCodes::SQLITE_TRACE_STMT, Some(read));
        }
        READS.with(|r| r.set(0));
        let page = txt(&ana.get("/compte/personnes?lang=fr"));
        assert!(page.matches("ouvre encore").count() == people, "{page}");
        let page_reads = READS.with(Cell::take);
        let all = w.acc.db().stations_of(id).unwrap();
        READS.with(|r| r.set(0));
        Reach::load(&w.acc.db(), &all, w.now()).unwrap();
        (page_reads, READS.with(Cell::take))
    };
    let ((few, a), (many, b), (crowd, _)) = (count(5, 2), count(100, 2), count(100, 12));
    assert_eq!((a, b), (7, 7), "le calcul ne lit pas plus avec cent ordinateurs");
    // La page demande encore, par ordinateur, s'il est géré : rien de plus, et rien par personne.
    assert!(many - few <= 95 * 4, "{few} lectures pour 5 ordinateurs, {many} pour 100");
    assert_eq!(crowd, many, "douze personnes ne coûtent pas plus que deux");
}

/// Décocher Administrer retire aussi les accès que cette personne a donnés : dit, puis confirmé.
#[test]
fn retirer_administrer_se_confirme() {
    let w = world(true);
    let link = linked(&w);
    let mut ana = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let _ = person(&w, "lea@exemple.org", "Léa", "192.0.2.11");
    let _ = person(&w, "hugo@exemple.org", "Hugo", "192.0.2.13");
    let st = station(79);
    link.online.lock().unwrap().insert(st.clone());
    attach(&w, &mut ana, &st);
    let (lea, hugo) = (w.account_id("lea@exemple.org"), w.account_id("hugo@exemple.org"));
    let admin = Rights::new([Right::Session, Right::Admin]);
    w.acc.db().grant_person(&st, lea, &admin, None, 1, w.now()).unwrap();
    w.acc.db().grant_person(&st, hugo, &Rights::new([Right::Session]), None, lea, w.now()).unwrap();
    let rights = |a: i64| w.acc.db().granted_rights(a, &st, w.now()).unwrap();
    let page = txt(&ana.get(&format!("/compte/ordinateur?id={st}&lang=fr")));
    assert!(page.contains("Sans Administrer : Hugo perd aussi l’accès que Léa lui a donné."), "{page}");
    let form = [("id", st.as_str()), ("email", "lea@exemple.org"), ("session", "1"), ("fin", "2030-01-31")];
    let page = txt(&ana.post("/compte/ordinateur/ajouter?lang=fr", &form));
    assert!(page.contains("class=\"w-pan ouvert\" id=\"sans-administrer\"") && page.contains("Hugo perd aussi l’accès que Léa lui a donné."), "{page}");
    assert!(page.contains("name=\"confirme\" value=\"1\"") && page.contains("name=\"fin\" value=\"2030-01-31\"") && page.contains("name=\"session\" value=\"1\""));
    assert!(rights(lea) == admin && !rights(hugo).is_empty(), "rien n'a changé avant la confirmation");
    let mut sure = form.to_vec();
    sure.push(("confirme", "1"));
    assert!(txt(&ana.post("/compte/ordinateur/ajouter?lang=fr", &sure)).contains("ses droits sont mis à jour"));
    assert!(rights(lea) == Rights::new([Right::Session]) && rights(hugo).is_empty());
    // Sans accès donné à d'autres : aussitôt.
    w.acc.db().grant_person(&st, lea, &admin, None, 1, w.now()).unwrap();
    assert!(txt(&ana.post("/compte/ordinateur/ajouter?lang=fr", &form)).contains("ses droits sont mis à jour"));
}

/// La boîte e-mail seule n'ôte jamais la double authentification : choisir un nouveau mot de passe par
/// le lien de l'e-mail laisse l'application de codes et ses codes de secours, quel que soit leur âge.
#[test]
fn un_nouveau_mot_de_passe_garde_l_application_de_codes() {
    use crate::accounts::store::NewPasskey;
    let key = |id: &[u8]| NewPasskey { credential: id.to_vec(), public_key: vec![4; 65], alg: -7, counter: 0 };
    // Ce qui protège le compte avant le nouveau mot de passe.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Case {
        Recent,
        Old,
        RecentWithOldPasskey,
        RecentWithRecentPasskey,
        TurnedOffThenOn,
    }
    for case in [Case::Recent, Case::Old, Case::RecentWithOldPasskey, Case::RecentWithRecentPasskey, Case::TurnedOffThenOn] {
        let w = world(true);
        let mut ana = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
        let id = w.account_id("ana@exemple.org");
        let day = 86_400;
        let passkey = match case {
            Case::RecentWithOldPasskey => Some(w.now() - 30 * day),
            Case::RecentWithRecentPasskey => Some(w.now()),
            _ => None,
        };
        if let Some(added) = passkey {
            w.acc.db().add_passkey(id, &key(b"cle"), "Clé", "", added).unwrap();
        }
        super::lot45::with_totp(&w, &mut ana, "ana@exemple.org");
        if case == Case::TurnedOffThenOn {
            w.advance(30 * day);
            w.acc.db().delete_totp(id).unwrap();
            let mut again = w.browser();
            again.sign_in("ana@exemple.org", PASSWORD);
            super::lot45::with_totp(&w, &mut again, "ana@exemple.org");
        }
        // Une équipe, qui demande la double authentification à qui la gère.
        let team = w.acc.db().create_org("Atelier", Kind::Team, id, w.now()).unwrap();
        w.advance(if case == Case::Old { 30 * day } else { 3_600 });
        let spare = w.acc.db().recovery_codes_left(id).unwrap();

        let mut b = w.browser_at("198.51.100.20");
        b.post("/compte/oubli?lang=fr", &[("email", "ana@exemple.org")]);
        let link = between(&w.mail("ana@exemple.org").text, "https://share.test", "\n").to_string();
        b.get(&link);
        let token = between(&link, "jeton=", "&").to_string();
        let page = txt(&b.post("/compte/nouveau-mot-de-passe?lang=fr", &[("jeton", &token), ("password", "lune verte et sel")]));
        let mail = w.mail("ana@exemple.org").text.replace('\u{202F}', " ");
        for words in [&page, &mail] {
            assert!(words.contains("Vous ne reconnaissez pas cette application ? Écrivez au gestionnaire de ce relais"), "{case:?} {words}");
        }

        assert!(w.acc.db().has_codes(id).unwrap(), "{case:?}");
        assert_eq!(w.acc.db().recovery_codes_left(id).unwrap(), spare, "{case:?}");
        // Le nouveau mot de passe seul n'ouvre rien : ni le compte, ni l'équipe.
        assert_eq!(location(&b.sign_in("ana@exemple.org", "lune verte et sel")), "/compte/code?lang=fr", "{case:?}");
        for path in ["/compte?lang=fr".to_string(), format!("/compte/organisation?id={}&lang=fr", team.id)] {
            assert!(location(&b.get(&path)).starts_with("/compte/code"), "{case:?} {path}");
        }
        w.advance(60);
        let r = b.post("/compte/code?lang=fr", &[("code", &w.totp_code("ana@exemple.org", 0))]);
        assert!(!location(&r).starts_with("/compte/code"), "{case:?} : le code ouvre toujours");
    }
}

/// Sans application de codes, ni la page ni l'e-mail n'en parlent.
#[test]
fn un_nouveau_mot_de_passe_sans_application_de_codes() {
    let w = world(true);
    person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let mut b = w.browser_at("198.51.100.20");
    b.post("/compte/oubli?lang=fr", &[("email", "ana@exemple.org")]);
    let link = between(&w.mail("ana@exemple.org").text, "https://share.test", "\n").to_string();
    b.get(&link);
    let token = between(&link, "jeton=", "&").to_string();
    let page = txt(&b.post("/compte/nouveau-mot-de-passe?lang=fr", &[("jeton", &token), ("password", "lune verte et sel")]));
    assert!(page.contains("connectez-vous avec le nouveau.") && !page.contains("gestionnaire de ce relais"), "{page}");
    assert!(!w.mail("ana@exemple.org").text.contains("gestionnaire de ce relais"));
}

/// Le gestionnaire retire une application de codes : confirmation, e-mail au compte, ligne au journal ;
/// jamais la sienne, jamais sans le jeton du formulaire.
#[test]
fn le_gestionnaire_retire_une_application_de_codes() {
    use crate::config::AccessConfig;
    use crate::gestion::{Gestion, Network, Request as GReq};
    let w = world(true);
    let mut chef = person(&w, "chef@exemple.org", "Chef", "192.0.2.9");
    super::lot45::with_totp(&w, &mut chef, "chef@exemple.org");
    let mut ana = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    super::lot45::with_totp(&w, &mut ana, "ana@exemple.org");
    person(&w, "leo@exemple.org", "Léo", "192.0.2.11");
    let (chef_id, id) = (w.account_id("chef@exemple.org"), w.account_id("ana@exemple.org"));
    let cfg = AccessConfig { managers: vec!["chef@exemple.org".into()], ..AccessConfig::default() };
    let g = Gestion::new();
    let pairs = |p: &[(&str, &str)]| p.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>();
    let cookies: Vec<(String, String)> = chef.jar.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    let call = |post: bool, query: &[(String, String)], form: &[(String, String)]| {
        let r = GReq { post, path: "/gestion/comptes", query, form, cookies: &cookies, ip: "192.0.2.9".parse().unwrap(), lang: Lang::Fr, cross_site: false, now: w.now() };
        g.handle(&r, &cfg, None, Some(&w.acc), &Network::default())
    };
    let page = call(false, &[], &[]).html.unwrap().replace('\u{202F}', " ");
    assert!(page.contains("Retirer l’application de codes : Ana"), "{page}");
    assert!(!page.contains("application de codes : Léo") && !page.contains("application de codes : Chef"));
    let csrf = between(&page, "name=\"csrf\" value=\"", "\"").to_string();
    // La page demande d'abord, et ne change rien.
    let ask = call(false, &pairs(&[("codes", "ana@exemple.org")]), &[]).html.unwrap();
    assert!(ask.contains("Vérifiez d’abord, autrement que par e-mail") && w.acc.db().has_codes(id).unwrap());
    assert!(!call(false, &pairs(&[("codes", "leo@exemple.org")]), &[]).html.unwrap().contains("Vérifiez d’abord"));
    let act = |email: &str, csrf: &str| call(true, &[], &pairs(&[("csrf", csrf), ("action", "retirer-codes"), ("email", email)]));
    assert_eq!(act("ana@exemple.org", "").status, 403);
    assert!(w.acc.db().has_codes(id).unwrap());
    // Le sien, de quelque façon que l'adresse soit écrite.
    for mine in ["chef@exemple.org", " chef@exemple.org", "CHEF@Exemple.ORG ", "\tchef@exemple.org\n"] {
        assert_eq!(act(mine, &csrf).location.as_deref(), Some("/gestion/comptes?lang=fr&avis=soi"), "{mine:?}");
    }
    assert_eq!(act("inconnu@exemple.org", &csrf).location.as_deref(), Some("/gestion/comptes?lang=fr&avis=erreur"));
    assert!(w.acc.db().has_codes(chef_id).unwrap());
    assert_eq!(act("leo@exemple.org", &csrf).location.as_deref(), Some("/gestion/comptes?lang=fr&avis=sans-codes"));
    assert_eq!(act("ana@exemple.org", &csrf).location.as_deref(), Some("/gestion/comptes?lang=fr&avis=codes"));
    assert!(!w.acc.db().has_codes(id).unwrap());
    assert_eq!(w.acc.db().recovery_codes_left(id).unwrap(), 0);
    assert!(w.acc.db().audit_of(id).unwrap().iter().any(|(k, _)| k == "double_authentification_retiree_par_le_gestionnaire"));
    let mail = w.mail("ana@exemple.org");
    assert!(mail.subject.contains("est retirée") && mail.text.contains("https://share.test/compte?lang=fr") && mail.text.contains("Le gestionnaire de ce relais l’a retirée"), "{}", mail.text);
    // Le journal du relais dit quel compte, par son numéro.
    assert_eq!(crate::gestion::decide_account(&w.acc, "retirer-codes", "ana@exemple.org", "chef@exemple.org"), ("sans-codes", Some(id)));
    let mut b = w.browser_at("198.51.100.21");
    assert!(!location(&b.sign_in("ana@exemple.org", PASSWORD)).starts_with("/compte/code"));
}

/// Un mot de passe refait par e-mail, sur un compte que seule une passkey protège : il ouvre le compte,
/// jamais ses équipes, tant que cette passkey n'a pas servi. Rien d'ajouté depuis ne la remplace.
#[test]
fn une_vieille_passkey_doit_servir_avant_de_gerer_une_equipe() {
    let w = world(true);
    let link = linked(&w);
    let mut ana = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let id = w.account_id("ana@exemple.org");
    let mut old = Authenticator::new(ES256, "https://share.test");
    old.user = w.acc.db().webauthn_user(id).unwrap();
    ana.add_passkey(&old);
    let team = w.acc.db().create_org("Atelier", Kind::Team, id, w.now()).unwrap();
    let st = station(21);
    link.online.lock().unwrap().insert(st.clone());
    w.acc.db().attach_station_to_org(&st, "Poste 1", team.id, Some(id), None, w.now()).unwrap();
    let account = || w.acc.db().account(id).unwrap().unwrap();
    let manages = || w.acc.org_manager(&account(), Some(team.id));
    let opens = || {
        let row = w.acc.db().station(&st).unwrap().unwrap();
        w.acc.rights_on(&account(), &row).is_some()
    };
    assert!(manages() && opens());
    w.advance(30 * 86_400);

    let reset = |ip: &str| {
        let mut b = w.browser_at(ip);
        b.post("/compte/oubli?lang=fr", &[("email", "ana@exemple.org")]);
        let link = between(&w.mail("ana@exemple.org").text, "https://share.test", "\n").to_string();
        b.get(&link);
        let token = between(&link, "jeton=", "&").to_string();
        let page = txt(&b.post("/compte/nouveau-mot-de-passe?lang=fr", &[("jeton", &token), ("password", "lune verte et sel")]));
        (b, page)
    };
    let (mut b, page) = reset("198.51.100.20");
    let mail = w.mail("ana@exemple.org").text.replace('\u{202F}', " ");
    for words in [&page, &mail] {
        assert!(words.contains("connectez-vous une fois avec la passkey que vous aviez déjà"), "{words}");
    }
    assert_eq!(location(&b.sign_in("ana@exemple.org", "lune verte et sel")), "/compte/ordinateurs?lang=fr");
    assert!(!manages() && !opens());
    let page = txt(&b.post("/compte/organisation/inviter?lang=fr", &[("id", &team.public_id), ("email", "x@exemple.org"), ("role", "admin")]));
    assert!(page.contains("connectez-vous d’abord avec la passkey que vous aviez déjà"), "{page}");
    // Ni une passkey neuve, même huit jours plus tard et après un autre mot de passe refait, ni une application de codes.
    let mut fresh = Authenticator::new(ES256, "https://share.test");
    fresh.user = old.user.clone();
    b.add_passkey(&fresh);
    w.browser_at("198.51.100.21").passkey("/compte/connexion?lang=fr", "/compte/connexion/passkey?lang=fr", &mut fresh, &[]);
    assert!(!manages() && !opens(), "une passkey ajoutée depuis");
    w.advance(8 * 86_400);
    let (mut b, _) = reset("198.51.100.22");
    w.browser_at("198.51.100.23").passkey("/compte/connexion?lang=fr", "/compte/connexion/passkey?lang=fr", &mut fresh, &[]);
    assert!(!manages(), "elle n'est toujours pas « d'avant »");
    b.sign_in("ana@exemple.org", "lune verte et sel");
    super::lot45::with_totp(&w, &mut b, "ana@exemple.org");
    assert!(!manages() && !opens(), "une application de codes ajoutée depuis");
    // La passkey d'avant sert : tout revient.
    w.browser_at("198.51.100.24").passkey("/compte/connexion?lang=fr", "/compte/connexion/passkey?lang=fr", &mut old, &[]);
    assert!(manages() && opens());
}

/// La passkey d'avant est perdue : le gestionnaire du relais vérifie la personne, et lui rend ses équipes.
#[test]
fn le_gestionnaire_verifie_la_personne() {
    let w = world(true);
    person(&w, "chef@exemple.org", "Chef", "192.0.2.9");
    person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let id = w.account_id("ana@exemple.org");
    let key = crate::accounts::store::NewPasskey { credential: b"cle".to_vec(), public_key: b"k".to_vec(), alg: -7, counter: 0 };
    w.acc.db().add_passkey(id, &key, "Clé", "", w.now()).unwrap();
    w.advance(10);
    let act = |email: &str| crate::gestion::decide_account(&w.acc, "verifier", email, "chef@exemple.org").0;
    assert_eq!(act("ana@exemple.org"), "sans-attente");
    assert!(w.acc.db().await_passkey(id, w.now()).unwrap() && !w.acc.db().two_factor(id).unwrap());
    assert_eq!(act(" CHEF@exemple.org"), "soi");
    assert_eq!(act("ana@exemple.org"), "verifie");
    assert!(w.acc.db().two_factor(id).unwrap());
    assert!(w.acc.db().audit_of(id).unwrap().iter().any(|(k, _)| k == "personne_verifiee_par_le_gestionnaire"));
    assert_eq!(w.mail("ana@exemple.org").subject, "Vous gérez de nouveau vos équipes");
}

/// Refaire son mot de passe par e-mail ; la page montrée.
fn reset_by_mail(w: &World, email: &str, ip: &str) -> String {
    let mut b = w.browser_at(ip);
    b.post("/compte/oubli?lang=fr", &[("email", email)]);
    let link = between(&w.mail(email).text, "https://share.test", "\n").to_string();
    b.get(&link);
    let token = between(&link, "jeton=", "&").to_string();
    txt(&b.post("/compte/nouveau-mot-de-passe?lang=fr", &[("jeton", &token), ("password", "lune verte et sel")]))
}

/// La seule passkey du compte a moins de sept jours : elle est retirée, et l'attente reste.
#[test]
fn une_passkey_recente_et_seule_laisse_une_attente() {
    let w = world(true);
    let mut ana = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let id = w.account_id("ana@exemple.org");
    let mut key = Authenticator::new(ES256, "https://share.test");
    key.user = w.acc.db().webauthn_user(id).unwrap();
    ana.add_passkey(&key);
    let team = w.acc.db().create_org("Atelier", Kind::Team, id, w.now()).unwrap();
    let manages = || {
        let account = w.acc.db().account(id).unwrap().unwrap();
        w.acc.org_manager(&account, Some(team.id))
    };
    let awaited = |id: i64| w.acc.db().passkey_awaited(id).unwrap();
    assert!(manages());
    w.advance(2 * 86_400);
    let page = reset_by_mail(&w, "ana@exemple.org", "198.51.100.40");
    let mail = w.mail("ana@exemple.org").text.replace('\u{202F}', " ");
    for words in [&page, &mail] {
        assert!(words.contains("écrivez au gestionnaire de ce relais") && words.contains("a été retirée"), "{words}");
    }
    let left = w.acc.db().passkeys(id).unwrap();
    assert!(left.is_empty() && awaited(id));
    // Une nouvelle passkey ne rend pas la gestion ; le gestionnaire du relais, si.
    let mut b = w.browser_at("198.51.100.41");
    b.sign_in("ana@exemple.org", "lune verte et sel");
    let mut fresh = Authenticator::new(ES256, "https://share.test");
    fresh.user = key.user.clone();
    b.add_passkey(&fresh);
    w.browser_at("198.51.100.42").passkey("/compte/connexion?lang=fr", "/compte/connexion/passkey?lang=fr", &mut fresh, &[]);
    assert!(!manages());
    assert!(w.acc.accept_person("ana@exemple.org").unwrap() && manages());
    // Un compte sans protection n'attend rien.
    person(&w, "leo@exemple.org", "Léo", "192.0.2.11");
    let page = reset_by_mail(&w, "leo@exemple.org", "198.51.100.43");
    assert!(!page.contains("gestionnaire de ce relais") && !awaited(w.account_id("leo@exemple.org")));
}

/// `/gestion` avec un compte de `managers` dont la passkey d'avant est attendue : fermée, lecture et
/// envois. Le mot de passe du gestionnaire et la ligne de commande restent.
#[test]
fn un_gestionnaire_dont_la_passkey_est_attendue_ne_gere_pas() {
    use crate::config::AccessConfig;
    use crate::gestion::{Gestion, Network, Request as GReq};
    let w = world(true);
    let mut chef = person(&w, "chef@exemple.org", "Chef", "192.0.2.9");
    person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let id = w.account_id("chef@exemple.org");
    let mut key = Authenticator::new(ES256, "https://share.test");
    key.user = w.acc.db().webauthn_user(id).unwrap();
    chef.add_passkey(&key);
    w.advance(30 * 86_400);
    reset_by_mail(&w, "chef@exemple.org", "198.51.100.50");
    let dir = std::env::temp_dir().join(format!("kn-gestion-{}", kybernow_tunnel::id::random_id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("gestion"), "cheval agrafe\n").unwrap();
    let cfg = AccessConfig { managers: vec!["chef@exemple.org".into()], password_file: Some(dir.join("gestion")), ..AccessConfig::default() };
    let g = Gestion::new();
    let pairs = |p: &[(&str, &str)]| p.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>();
    let call = |jar: &[(String, String)], post: bool, path: &str, form: &[(String, String)]| {
        let r = GReq { post, path, query: &[], form, cookies: jar, ip: "192.0.2.9".parse().unwrap(), lang: Lang::Fr, cross_site: false, now: w.now() };
        g.handle(&r, &cfg, None, Some(&w.acc), &Network::default())
    };
    let jar = |b: &Browser| b.jar.iter().map(|(k, v)| (k.clone(), v.clone())).collect::<Vec<_>>();
    let mut b = w.browser_at("198.51.100.51");
    b.sign_in("chef@exemple.org", "lune verte et sel");
    let form = pairs(&[("action", "suspendre"), ("email", "ana@exemple.org")]);
    for path in ["/gestion", "/gestion/comptes", "/gestion/equipes", "/gestion/sso", "/gestion/version", "/gestion/appareils"] {
        let r = call(&jar(&b), false, path, &[]);
        let page = r.html.unwrap();
        assert!(r.status == 403 && page.contains("la passkey que vous aviez déjà") && !page.contains("name=\"csrf\""), "{path} {page}");
        assert_eq!(call(&jar(&b), true, path, &form).status, 403, "{path}");
    }
    let ana = w.account_id("ana@exemple.org");
    assert!(!w.acc.db().account(ana).unwrap().unwrap().suspended());
    // Entré par le fournisseur d'identité : il gère, ici comme ses équipes. Une autre de ses sessions, non.
    let team = w.acc.db().create_org("Atelier", Kind::Team, id, w.now()).unwrap();
    let mut by_sso = w.browser_at("198.51.100.52");
    by_sso.sign_in("chef@exemple.org", "lune verte et sel");
    let page = |b: &mut Browser| b.get(&format!("/compte/organisation?id={}&lang=fr", team.public_id)).status;
    let teams = |b: &mut Browser| txt(&b.post("/compte/organisation/inviter?lang=fr", &[("id", &team.public_id), ("email", "x@exemple.org"), ("role", "admin")])).contains("la passkey que vous aviez déjà");
    assert!(teams(&mut by_sso) && call(&jar(&by_sso), false, "/gestion", &[]).status == 403);
    let session = crate::accounts::token_hash(&by_sso.jar[crate::accounts::web::SESSION_COOKIE]);
    let session = w.acc.db().session(&session, w.now()).unwrap().unwrap().id;
    w.acc.db().set_session_sso(session, "https://idp.exemple.fr", "").unwrap();
    assert_eq!((call(&jar(&by_sso), false, "/gestion", &[]).status, page(&mut by_sso)), (200, 200));
    assert!(!teams(&mut by_sso));
    assert!(teams(&mut b) && call(&jar(&b), false, "/gestion", &[]).status == 403);
    // Le mot de passe du gestionnaire ouvre, et change aussi le compte du gestionnaire.
    let r = call(&[], true, "/gestion/connexion", &pairs(&[("password", "cheval agrafe")]));
    let cookie = r.cookies[0].split(';').next().unwrap().split_once('=').unwrap().1.to_string();
    let by_password = pairs(&[(crate::gestion::COOKIE, &cookie)]);
    let page = call(&by_password, false, "/gestion/comptes", &[]).html.unwrap().replace('\u{202F}', " ");
    assert!(page.contains("Rendre la gestion de ses équipes : Chef"), "{page}");
    assert_eq!(crate::gestion::decide_account(&w.acc, "verifier", "chef@exemple.org", ""), ("verifie", Some(id)));
    assert_eq!(call(&jar(&b), false, "/gestion", &[]).status, 200);
    std::fs::remove_dir_all(&dir).ok();
}

/// Attendue, puis une application de codes ajoutée : la gestion propose les deux gestes.
#[test]
fn la_gestion_montre_les_deux_gestes() {
    use crate::config::AccessConfig;
    use crate::gestion::{Gestion, Network, Request as GReq};
    let w = world(true);
    let chef = person(&w, "chef@exemple.org", "Chef", "192.0.2.9");
    let mut ana = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let id = w.account_id("ana@exemple.org");
    let key = crate::accounts::store::NewPasskey { credential: b"cle".to_vec(), public_key: b"k".to_vec(), alg: -7, counter: 0 };
    w.acc.db().add_passkey(id, &key, "Clé", "", w.now()).unwrap();
    assert!(w.acc.db().await_passkey(id, w.now() + 1).unwrap());
    super::lot45::with_totp(&w, &mut ana, "ana@exemple.org");
    let cfg = AccessConfig { managers: vec!["chef@exemple.org".into()], ..AccessConfig::default() };
    let cookies: Vec<(String, String)> = chef.jar.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    let g = Gestion::new();
    let page = |query: &str| {
        let query = [(query.to_string(), "ana@exemple.org".to_string())];
        let r = GReq { post: false, path: "/gestion/comptes", query: &query, form: &[], cookies: &cookies, ip: "192.0.2.9".parse().unwrap(), lang: Lang::Fr, cross_site: false, now: w.now() };
        g.handle(&r, &cfg, None, Some(&w.acc), &Network::default()).html.unwrap().replace('\u{202F}', " ")
    };
    let list = page("rien");
    assert!(list.contains("Retirer l’application de codes : Ana") && list.contains("Rendre la gestion de ses équipes : Ana"), "{list}");
    assert!(page("codes").contains("value=\"retirer-codes\"") && page("verifier").contains("value=\"verifier\""));
}
