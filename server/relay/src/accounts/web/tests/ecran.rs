//! L'écran d'un ordinateur dans un navigateur, côté relais (docs/ouvrir-dans-le-navigateur.md) : le
//! départ, le retour, le renouvellement et ce que la Station apprend.

use kybernow_tunnel::access::{Right, Rights};
use kybernow_tunnel::msg::{ErrorCode, Msg, ScreenAnswer, ScreenAsk, ScreenStatus};
use kybernow_tunnel::screen::{Aim, ScreenClaims, ScreenVerifier};

use super::lot2::{FakeLink, linked, station};
use super::lot45::{person, with_totp};
use super::*;
use crate::accounts::orgs::{Kind, Role};
use crate::accounts::pages::console::Later;
use crate::accounts::screens::ScreenView;

const NONCE: &str = "abcdefghijklmnopqrstuvwxyz";
const LANG: &str = "lang=fr";

fn nonce(n: u8) -> String {
    kybernow_tunnel::id::base32_lower(&[n; 16])
}

fn status(open: &str, state: &str) -> ScreenStatus {
    ScreenStatus { open: open.into(), state: state.into(), since: None, until: None, accounts: None }
}

/// Une Station reliée, prête, avec son certificat ; à Ana.
fn ready(w: &World, link: &FakeLink, n: u8, owner: i64) -> String {
    let st = station(n);
    link.online.lock().unwrap().insert(st.clone());
    link.tls.lock().unwrap().insert(st.clone(), origin(&st));
    link.screen.lock().unwrap().insert(st.clone(), status("ready", "free"));
    w.acc.db().attach_station(&st, "PC du salon", owner, owner, w.now()).unwrap();
    st
}

fn origin(st: &str) -> String {
    format!("https://{st}.station.share.test")
}

fn back_url(st: &str, nonce: &str) -> String {
    format!("/compte/ouvrir-ecran?station={st}&nonce={nonce}&retour={}&{LANG}", crate::accounts::pages::pct(&origin(st)))
}

/// Le jeton d'une page qui mène à la Station.
fn token_of(page: &Reply) -> String {
    between(html(page), "/api/login/ecran#token=", "\"").to_string()
}

impl World {
    fn verifier(&self, st: &str) -> ScreenVerifier {
        ScreenVerifier::new("share.test", st, &self.acc.stations.keys.key_set().keys)
    }

    fn read(&self, st: &str, token: &str, aim: Aim, nonce: &str) -> ScreenClaims {
        self.verifier(st).verify(token, aim, nonce, self.now() as u64).unwrap()
    }

    /// Du bouton au jeton ; ce que la Station redemandera ensuite.
    fn open(&self, b: &mut Browser, st: &str, nonce: &str) -> ScreenAsk {
        let r = b.post(&format!("/compte/ecran?{LANG}"), &[("id", st)]);
        assert!(r.status == 200 && html(&r).contains(&format!("{}/api/login/ecran/start?{LANG}", origin(st))), "{:?}", r.html);
        let claims = self.read(st, &token_of(&b.get(&back_url(st, nonce))), Aim::Open, nonce);
        ScreenAsk { id: claims.nonce, account: claims.account, browser: claims.browser }
    }

    fn renew(&self, st: &str, ask: &ScreenAsk) -> Option<String> {
        match self.acc.screen_renew(st, 7, vec![ask.clone()]) {
            Msg::ScreenRenewed { req: 7, sessions } => {
                let [ScreenAnswer { id, token, .. }] = &sessions[..] else { panic!("{sessions:?}") };
                assert_eq!(*id, ask.id);
                token.clone()
            }
            other => panic!("{other:?}"),
        }
    }
}

/// Le compte, l'ordinateur et la session, puis le jeton dans le fragment, vers cette Station seulement.
#[test]
fn du_bouton_au_jeton() {
    let w = world(true);
    let link = linked(&w);
    let mut b = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let id = w.account_id("ana@exemple.org");
    let st = ready(&w, &link, 1, id);
    b.post(&format!("/compte/ecran?{LANG}"), &[("id", &st)]);
    let page = b.get(&back_url(&st, NONCE));
    let claims = w.read(&st, &token_of(&page), Aim::Open, NONCE);
    assert_eq!((claims.account, claims.nonce.as_str()), (w.acc.public_account_id(id), NONCE));
    assert_eq!(claims.rights.iter().collect::<Vec<_>>(), vec![Right::View, Right::Session, Right::Share], "ni Administrer ni Emprunter");
    assert_eq!((claims.name.account.as_str(), claims.name.email, claims.name.device.as_str()), ("Ana", None, "Firefox, Windows"));
    assert!(!html(&page).contains("?token="));
    // Le départ ne sert qu'une fois : ensuite, le relais demande.
    let r = b.get(&back_url(&st, &nonce(2)));
    assert!(html(&r).contains("Ouvrir PC du salon dans ce navigateur") && !html(&r).contains("#token="));
}

/// Un retour sans départ d'ici demande ; accordé, il ouvre ; annulé, non.
#[test]
fn un_retour_sans_depart_demande() {
    let w = world(true);
    let link = linked(&w);
    let mut b = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let id = w.account_id("ana@exemple.org");
    let (st, other) = (ready(&w, &link, 1, id), ready(&w, &link, 2, id));
    let asks = |r: &Reply| html(r).contains("dans ce navigateur") && !html(r).contains("#token=");
    assert!(asks(&b.get(&back_url(&st, NONCE))));
    // Un départ vers un autre ordinateur, ou trop ancien, ou d'une session d'avant.
    b.post(&format!("/compte/ecran?{LANG}"), &[("id", &other)]);
    assert!(asks(&b.get(&back_url(&st, NONCE))));
    b.post(&format!("/compte/ecran?{LANG}"), &[("id", &st)]);
    w.advance(301);
    assert!(asks(&b.get(&back_url(&st, NONCE))));
    b.post(&format!("/compte/ecran?{LANG}"), &[("id", &st)]);
    b.sign_in("ana@exemple.org", PASSWORD);
    assert!(asks(&b.get(&back_url(&st, NONCE))));
    let (o, url) = (origin(&st), format!("/compte/ouvrir-ecran?{LANG}"));
    let form = |action: &'static str| [("station", st.clone()), ("nonce", NONCE.to_string()), ("retour", o.clone()), ("action", action.to_string())];
    let send = |b: &mut Browser, action| {
        let f = form(action);
        b.post(&url, &f.iter().map(|(k, v)| (*k, v.as_str())).collect::<Vec<_>>())
    };
    assert!(html(&send(&mut b, "annuler")).contains("Annulé"));
    b.cross_site = true;
    assert_eq!(send(&mut b, "ouvrir").status, 403);
    b.cross_site = false;
    w.read(&st, &token_of(&send(&mut b, "ouvrir")), Aim::Open, NONCE);
    // Pas connecté : la page revient après la connexion.
    let mut new = w.browser_at("192.0.2.20");
    assert_eq!(location(&new.get(&back_url(&st, NONCE))), "/compte/connexion?lang=fr");
    assert!(location(&new.sign_in("ana@exemple.org", PASSWORD)).starts_with("/compte/ouvrir-ecran?station="));
    assert_eq!(location(&w.browser().post(&format!("/compte/ecran?{LANG}"), &[("id", &st)])), "/compte/connexion?lang=fr");
}

/// L'adresse de retour est celle de cette Station, au caractère près ; le `nonce` a sa forme, et sert à une ouverture.
#[test]
fn le_retour_est_exactement_celui_de_la_station() {
    let w = world(true);
    let link = linked(&w);
    let mut b = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let id = w.account_id("ana@exemple.org");
    let (st, other) = (ready(&w, &link, 1, id), ready(&w, &link, 2, id));
    let o = origin(&st);
    for retour in [origin(&other), format!("https://{st}.share.test"), format!("{o}/"), format!("{o}:443"), format!("{o}.exemple.org"), o.replace("https", "http"), o.to_uppercase(), String::new()] {
        b.post(&format!("/compte/ecran?{LANG}"), &[("id", &st)]);
        let r = b.get(&format!("/compte/ouvrir-ecran?station={st}&nonce={NONCE}&retour={}&{LANG}", crate::accounts::pages::pct(&retour)));
        assert!(r.status == 400 && !html(&r).contains("#token="), "{retour}");
    }
    for bad in ["", "abc", "ABCDEFGHIJKLMNOPQRSTUVWXYZ", "abcdefghijklmnopqrstuvwxy1"] {
        assert_eq!(b.get(&back_url(&st, bad)).status, 400, "{bad}");
    }
    // Le même `nonce` pour un autre ordinateur, ou par un autre compte.
    w.open(&mut b, &st, NONCE);
    b.post(&format!("/compte/ecran?{LANG}"), &[("id", &other)]);
    assert_eq!(b.get(&back_url(&other, NONCE)).status, 409);
}

/// Chaque raison de ne pas ouvrir, dite ; sans droit, rien de plus que « pas d'accès ».
#[test]
fn chaque_refus_dit_pourquoi() {
    let w = world(true);
    let link = linked(&w);
    let mut b = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let mut lea = person(&w, "lea@exemple.org", "Léa", "192.0.2.11");
    let st = ready(&w, &link, 1, w.account_id("ana@exemple.org"));
    let start = |b: &mut Browser, id: &str| {
        let r = b.post(&format!("/compte/ecran?{LANG}"), &[("id", id)]);
        assert!(!html(&r).contains("/api/login/ecran"), "{:?}", r.html);
        (r.status, html(&r).replace('\u{202F}', " "))
    };
    // Sans droit, un ordinateur qui existe répond comme un autre.
    let (status_known, known) = start(&mut lea, &st);
    let (status_unknown, unknown) = start(&mut lea, &station(9));
    assert_eq!((status_known, status_unknown), (403, 403));
    assert!(known.contains("n’a pas accès à l’écran") && unknown.contains("n’a pas accès à l’écran") && !known.contains("PC du salon") && !known.contains("Ana"));
    assert_eq!(start(&mut b, "x").0, 403);
    for (open, words) in [("off", "coupé sur cet ordinateur"), ("suspended", "suspendue"), ("no_certificate", "réessayez dans quelques minutes"), ("no_key", "pas encore de clé")] {
        link.screen.lock().unwrap().insert(st.clone(), status(open, "free"));
        let (code, page) = start(&mut b, &st);
        assert!(code == 409 && page.contains(words), "{open} : {page}");
        assert_eq!(b.get(&back_url(&st, NONCE)).status, 409);
    }
    link.screen.lock().unwrap().insert(st.clone(), status("ready", "free"));
    link.tls.lock().unwrap().clear();
    assert!(start(&mut b, &st).1.contains("réessayez dans quelques minutes"));
    // Une Station d'avant ne dit rien de son écran.
    link.screen.lock().unwrap().clear();
    assert!(start(&mut b, &st).1.contains("à mettre à jour"));
    link.online.lock().unwrap().clear();
    assert!(start(&mut b, &st).1.contains("hors ligne"));
    assert!(link.sent.lock().unwrap().is_empty(), "rien ne lui est envoyé");
}

/// Les droits d'écran, un par un, et l'équipe avec sa double authentification.
#[test]
fn seuls_les_droits_d_ecran_ouvrent() {
    let w = world(true);
    let link = linked(&w);
    person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let mut lea = person(&w, "lea@exemple.org", "Léa", "192.0.2.11");
    let (ana, id) = (w.account_id("ana@exemple.org"), w.account_id("lea@exemple.org"));
    let st = ready(&w, &link, 1, ana);
    for (n, (right, opens)) in [(Right::View, true), (Right::Session, true), (Right::Share, true), (Right::Lend, false), (Right::Admin, false)].into_iter().enumerate() {
        w.acc.db().grant_person(&st, id, &Rights::new([right]), None, ana, w.now()).unwrap();
        let r = lea.post(&format!("/compte/ecran?{LANG}"), &[("id", &st)]);
        assert_eq!(r.status, if opens { 200 } else { 403 }, "{right:?}");
        if opens {
            let claims = w.read(&st, &token_of(&lea.get(&back_url(&st, &nonce(n as u8)))), Aim::Open, &nonce(n as u8));
            assert_eq!(claims.rights.iter().collect::<Vec<_>>(), vec![right]);
        }
    }
    // Administrateur de l'équipe : avec sa double authentification.
    let team = w.acc.db().create_org("Atelier", Kind::Team, ana, w.now()).unwrap();
    w.acc.db().set_member(team.id, id, Role::Admin, w.now()).unwrap();
    let post = ready(&w, &link, 2, ana);
    w.acc.db().attach_station_to_org(&post, "Poste 1", team.id, Some(ana), None, w.now()).unwrap();
    let r = lea.post(&format!("/compte/ecran?{LANG}"), &[("id", &post)]);
    assert!(r.status == 403 && html(&r).contains("Protégez d’abord votre compte"), "{:?}", r.html);
    with_totp(&w, &mut lea, "lea@exemple.org");
    w.open(&mut lea, &post, &nonce(40));
}

/// Le même navigateur pour un compte, un autre pour un autre compte ou un autre navigateur.
#[test]
fn un_identifiant_par_navigateur_et_par_compte() {
    let w = world(true);
    let link = linked(&w);
    let mut b = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    person(&w, "lea@exemple.org", "Léa", "192.0.2.11");
    let st = ready(&w, &link, 1, w.account_id("ana@exemple.org"));
    let lea_st = ready(&w, &link, 2, w.account_id("lea@exemple.org"));
    let first = w.open(&mut b, &st, &nonce(1)).browser;
    let cookie = b.jar.keys().find(|k| k.contains("navigateur")).unwrap().clone();
    assert!(cookie.starts_with("__Host-") && !b.jar.values().any(|v| v.contains(&first)));
    b.sign_in("ana@exemple.org", PASSWORD);
    assert_eq!(w.open(&mut b, &st, &nonce(2)).browser, first, "après une reconnexion aussi");
    b.sign_in("lea@exemple.org", PASSWORD);
    assert_ne!(w.open(&mut b, &lea_st, &nonce(3)).browser, first);
    let mut other = w.browser_at("192.0.2.12");
    other.sign_in("ana@exemple.org", PASSWORD);
    assert_ne!(w.open(&mut other, &st, &nonce(4)).browser, first);
}

/// Tout ce dont une session d'écran dépend est relu ; chaque changement prévient aussi la Station, une fois.
#[test]
fn chaque_changement_finit_la_session() {
    type Change = fn(&World, &mut Browser, i64, &str);
    let changes: [(&str, Change); 9] = [
        ("déconnecté du relais", |_, b, _, _| drop(b.post("/compte/deconnexion?lang=fr", &[]))),
        ("toutes les sessions fermées", |w, _, id, _| assert_eq!(w.acc.db().delete_sessions(id, None).unwrap(), 1)),
        ("session échue", |w, _, _, _| w.advance(SESSION_SECS + 1)),
        ("compte suspendu", |w, _, _, _| assert!(w.acc.suspend("lea@exemple.org", true).unwrap())),
        ("compte supprimé", |w, _, _, _| w.acc.erase_by_email("lea@exemple.org").unwrap()),
        ("droit retiré", |w, _, id, st| {
            let g = w.acc.db().grants_of(st).unwrap().into_iter().find(|g| matches!(g.subject, crate::accounts::people::Subject::Person { account, .. } if account == id)).unwrap();
            assert!(w.acc.db().delete_grant(st, g.id).unwrap());
        }),
        ("droit changé pour Emprunter", |w, _, id, st| {
            let ana = w.account_id("ana@exemple.org");
            w.acc.db().grant_person(st, id, &Rights::new([Right::Lend]), None, ana, w.now()).unwrap();
        }),
        ("ordinateur détaché", |w, _, _, st| assert!(w.acc.db().detach_station(st, None).unwrap())),
        ("autre propriétaire", |w, _, _, st| {
            let max = w.acc.add_verified("max@exemple.org", "Max", PASSWORD).unwrap();
            w.acc.db().attach_station(st, "PC", max, max, w.now()).unwrap();
        }),
    ];
    for (what, change) in changes {
        let w = world(true);
        let link = linked(&w);
        person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
        let mut lea = person(&w, "lea@exemple.org", "Léa", "192.0.2.11");
        let (ana, id) = (w.account_id("ana@exemple.org"), w.account_id("lea@exemple.org"));
        let st = ready(&w, &link, 1, ana);
        w.acc.db().grant_person(&st, id, &Rights::new([Right::Session]), None, ana, w.now()).unwrap();
        let ask = w.open(&mut lea, &st, NONCE);
        let token = w.renew(&st, &ask).unwrap_or_else(|| panic!("{what} : elle valait"));
        assert_eq!(w.read(&st, &token, Aim::Continue, NONCE).rights.iter().collect::<Vec<_>>(), vec![Right::Session]);
        w.acc.screens_watch();
        // Une écriture sans effet sur elle ne prévient pas.
        w.acc.db().set_name(ana, "Ana M").unwrap();
        w.acc.screens_watch();
        assert!(link.sent.lock().unwrap().is_empty(), "{what}");
        change(&w, &mut lea, id, &st);
        let warned = || link.sent.lock().unwrap().iter().filter(|(to, m)| *to == st && matches!(m, Msg::ScreenCheck { account: Some(a) } if *a == ask.account)).count();
        // Une échéance n'écrit rien : la demande suivante la voit.
        if what != "session échue" {
            w.acc.screens_watch();
            w.acc.screens_watch();
            assert_eq!(warned(), 1, "{what}");
        }
        // La session web finie se dit autrement qu'un droit retiré : se reconnecter suffit.
        let signed_out = matches!(what, "déconnecté du relais" | "toutes les sessions fermées" | "session échue" | "compte suspendu");
        let Msg::ScreenRenewed { sessions, .. } = w.acc.screen_renew(&st, 7, vec![ask.clone()]) else { panic!("{what}") };
        assert_eq!((sessions[0].token.as_deref(), sessions[0].why.as_deref()), (None, signed_out.then_some("signed_out")), "{what}");
    }
}

/// Se reconnecter dans le même navigateur finit l'écran, et le dit ; rouvrir suffit.
#[test]
fn une_reconnexion_se_dit() {
    let w = world(true);
    let link = linked(&w);
    let mut b = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let st = ready(&w, &link, 1, w.account_id("ana@exemple.org"));
    let ask = w.open(&mut b, &st, NONCE);
    w.renew(&st, &ask).unwrap();
    b.sign_in("ana@exemple.org", PASSWORD);
    let why = |ask: &ScreenAsk| match w.acc.screen_renew(&st, 1, vec![ask.clone()]) {
        Msg::ScreenRenewed { sessions, .. } => sessions[0].why.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(why(&ask).as_deref(), Some("signed_out"));
    // Seulement pour qui a vraiment ouvert cet écran.
    assert_eq!(why(&ScreenAsk { browser: "nav_autre".into(), ..ask.clone() }), None);
    assert_eq!(why(&ScreenAsk { id: nonce(9), ..ask }), None);
    assert!(w.renew(&st, &w.open(&mut b, &st, &nonce(2))).is_some());
}

/// Dix ouvertures en un quart d'heure, par compte et par réseau ; la page dit quand réessayer.
#[test]
fn la_limite_des_ouvertures() {
    let w = world(true);
    let link = linked(&w);
    let mut b = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let mut lea = person(&w, "lea@exemple.org", "Léa", "192.0.2.10");
    let (ana, id) = (w.account_id("ana@exemple.org"), w.account_id("lea@exemple.org"));
    let st = ready(&w, &link, 1, ana);
    w.acc.db().grant_person(&st, id, &Rights::new([Right::View]), None, ana, w.now()).unwrap();
    // Partir sans revenir ne compte pas.
    for _ in 0..12 {
        assert_eq!(b.post(&format!("/compte/ecran?{LANG}"), &[("id", &st)]).status, 200);
    }
    for n in 0..10 {
        w.open(&mut b, &st, &nonce(n));
    }
    let refused = |r: &Reply| r.status == 429 && r.retry_after.is_some_and(|s| s > 0 && s <= 15 * 60) && html(r).contains("réessayez dans") && !html(r).contains("/api/login/ecran");
    let r = b.post(&format!("/compte/ecran?{LANG}"), &[("id", &st)]);
    assert!(refused(&r), "{} {:?}", r.status, r.html);
    // Le retour non plus, demandé ou non d'ici.
    let form = [("station", st.as_str()), ("nonce", NONCE), ("retour", &origin(&st)), ("action", "ouvrir")];
    assert!(refused(&b.post(&format!("/compte/ouvrir-ecran?{LANG}"), &form)));
    // Un autre compte du même réseau, et le même compte d'ailleurs, ouvrent.
    w.open(&mut lea, &st, &nonce(20));
    let mut away = w.browser_at("198.51.100.7");
    away.sign_in("ana@exemple.org", PASSWORD);
    w.open(&mut away, &st, &nonce(21));
}

/// L'échéance d'un droit est dans le jeton, et une échéance changée prévient la Station.
#[test]
fn l_echeance_est_dans_le_jeton() {
    let w = world(true);
    let link = linked(&w);
    person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let mut lea = person(&w, "lea@exemple.org", "Léa", "192.0.2.11");
    let (ana, id) = (w.account_id("ana@exemple.org"), w.account_id("lea@exemple.org"));
    let st = ready(&w, &link, 1, ana);
    let give = |end: Option<i64>| w.acc.db().grant_person(&st, id, &Rights::new([Right::Session, Right::Lend]), end, ana, w.now()).unwrap();
    let end = w.now() + 600;
    give(Some(end));
    lea.post(&format!("/compte/ecran?{LANG}"), &[("id", &st)]);
    let claims = w.read(&st, &token_of(&lea.get(&back_url(&st, NONCE))), Aim::Open, NONCE);
    assert_eq!(claims.ends, vec![(Right::Session, end as u64)], "les droits d'écran seulement");
    let ask = ScreenAsk { id: claims.nonce, account: claims.account, browser: claims.browser };
    let ends = || w.read(&st, &w.renew(&st, &ask).unwrap(), Aim::Continue, NONCE).ends;
    assert_eq!(ends(), vec![(Right::Session, end as u64)]);
    w.acc.screens_watch();
    assert!(link.sent.lock().unwrap().is_empty());
    give(Some(w.now() + 60));
    w.acc.screens_watch();
    assert!(matches!(link.last(), Some((_, Msg::ScreenCheck { .. }))), "raccourcie : à redemander");
    give(None);
    assert!(ends().is_empty());
}

/// Un droit qui baisse se dit dans le jeton suivant, et la Station l'apprend tout de suite.
#[test]
fn un_droit_qui_baisse_suit() {
    let w = world(true);
    let link = linked(&w);
    person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let mut lea = person(&w, "lea@exemple.org", "Léa", "192.0.2.11");
    let (ana, id) = (w.account_id("ana@exemple.org"), w.account_id("lea@exemple.org"));
    let st = ready(&w, &link, 1, ana);
    let give = |rights: &[Right]| w.acc.db().grant_person(&st, id, &Rights::new(rights.iter().copied()), Some(w.now() + 600), ana, w.now()).unwrap();
    give(&[Right::Session, Right::View]);
    let ask = w.open(&mut lea, &st, NONCE);
    w.renew(&st, &ask).unwrap();
    give(&[Right::View]);
    w.acc.screens_watch();
    assert!(matches!(link.last(), Some((to, Msg::ScreenCheck { .. })) if to == st));
    let token = w.renew(&st, &ask).unwrap();
    assert_eq!(w.read(&st, &token, Aim::Continue, NONCE).rights.iter().collect::<Vec<_>>(), vec![Right::View]);
    // Échu : plus rien.
    w.advance(601);
    assert_eq!(w.renew(&st, &ask), None);
}

/// Une équipe : le membre retiré, le groupe quitté, la double authentification ôtée ou attendue.
#[test]
fn l_equipe_est_relue() {
    let w = world(true);
    let link = linked(&w);
    person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let mut lea = person(&w, "lea@exemple.org", "Léa", "192.0.2.11");
    let (ana, id) = (w.account_id("ana@exemple.org"), w.account_id("lea@exemple.org"));
    let team = w.acc.db().create_org("Atelier", Kind::Team, ana, w.now()).unwrap();
    let st = ready(&w, &link, 1, ana);
    w.acc.db().attach_station_to_org(&st, "Poste 1", team.id, Some(ana), None, w.now()).unwrap();
    w.acc.db().set_member(team.id, id, Role::Member, w.now()).unwrap();
    let grp = w.acc.db().create_group(team.id, "Image", w.now()).unwrap().unwrap();
    w.acc.db().grant_group(&st, grp, &Rights::new([Right::Session]), ana, w.now()).unwrap();
    w.acc.db().set_group_member(team.id, grp, id, true).unwrap();
    let ask = w.open(&mut lea, &st, &nonce(1));
    assert!(w.renew(&st, &ask).is_some());
    w.acc.db().set_group_member(team.id, grp, id, false).unwrap();
    assert_eq!(w.renew(&st, &ask), None, "groupe quitté");
    // Administratrice : tant que sa double authentification vaut.
    w.acc.db().set_member(team.id, id, Role::Admin, w.now()).unwrap();
    let key = crate::accounts::store::NewPasskey { credential: b"cle".to_vec(), public_key: b"k".to_vec(), alg: -7, counter: 0 };
    w.acc.db().add_passkey(id, &key, "Clé", "", w.now()).unwrap();
    assert!(w.renew(&st, &ask).is_some());
    w.acc.db().await_passkey(id, w.now() + 1).unwrap();
    assert_eq!(w.renew(&st, &ask), None, "sa passkey d'avant est attendue");
    w.acc.db().stop_awaiting_passkey(id).unwrap();
    assert!(w.renew(&st, &ask).is_some());
    w.acc.db().remove_member(team.id, id, w.now()).unwrap();
    assert_eq!(w.renew(&st, &ask), None, "équipe quittée");
}

/// Une session du SSO vaut double authentification, et finit avec elle.
#[test]
fn une_session_du_sso_est_relue_aussi() {
    let (w, _idp) = super::sso::world_sso(&[], false, true, serde_json::Value::Null);
    let link = linked(&w);
    let ana = w.acc.add_verified("ana@exemple.org", "Ana", PASSWORD).unwrap();
    let team = w.acc.db().create_org("Atelier", Kind::Team, ana, w.now()).unwrap();
    let st = ready(&w, &link, 1, ana);
    w.acc.db().attach_station_to_org(&st, "Poste 1", team.id, Some(ana), None, w.now()).unwrap();
    let mut b = w.browser();
    b.sign_in("ana@exemple.org", PASSWORD);
    let session = w.acc.db().sessions(ana, w.now()).unwrap()[0].id;
    w.acc.db().set_session_sso(session, "https://idp.exemple.fr", "jeton").unwrap();
    let ask = w.open(&mut b, &st, NONCE);
    assert!(w.renew(&st, &ask).is_some());
    // L'app qu'elle avait connectée se déconnecte : la session web est fermée avec elle.
    assert!(w.acc.db().end_session(session).unwrap());
    assert_eq!(w.renew(&st, &ask), None);
}

/// Chaque demande est comparée à l'ouverture : l'ordinateur, le compte, le navigateur.
#[test]
fn une_demande_d_une_autre_ouverture_n_a_rien() {
    let w = world(true);
    let link = linked(&w);
    let mut b = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let id = w.account_id("ana@exemple.org");
    let (st, other) = (ready(&w, &link, 1, id), ready(&w, &link, 2, id));
    let ask = w.open(&mut b, &st, NONCE);
    assert_eq!(w.renew(&other, &ask), None);
    assert_eq!(w.renew(&st, &ScreenAsk { browser: "nav_autre".into(), ..ask.clone() }), None);
    assert_eq!(w.renew(&st, &ScreenAsk { account: "acc_autre".into(), ..ask.clone() }), None);
    assert_eq!(w.renew(&st, &ScreenAsk { id: nonce(9), ..ask.clone() }), None);
    // Une réponse pour chacune, dans la même demande.
    let Msg::ScreenRenewed { sessions, .. } = w.acc.screen_renew(&st, 1, vec![ask.clone(), ScreenAsk { id: nonce(9), ..ask.clone() }]) else { panic!() };
    assert_eq!(sessions.iter().map(|s| s.token.is_some()).collect::<Vec<_>>(), vec![true, false]);
    assert!(matches!(w.acc.screen_renew(&st, 1, vec![ask; 65]), Msg::Error(e) if e.code == ErrorCode::BadRequest));
}

/// Après un redémarrage, une session d'écran vaut encore ; une base qui ne répond pas donne une erreur.
#[test]
fn un_redemarrage_ne_finit_rien() {
    let dir = std::env::temp_dir().join(format!("kn-ecran-{}", kybernow_tunnel::id::random_id()));
    let path = dir.join("accounts.db");
    let clock: Clock = Arc::new(|| T0);
    let start = || Accounts::with(Store::open(&path, T0).unwrap(), Keys::new(&[9u8; 32]), None, "https://share.test".into(), Hasher::fast(), clock.clone());
    let as_world = |acc: Accounts| World { acc: Arc::new(acc), outbox: Arc::new(Outbox::default()), clock: Arc::new(AtomicI64::new(T0)) };
    let w = as_world(start());
    let link = linked(&w);
    let mut b = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let st = ready(&w, &link, 1, w.account_id("ana@exemple.org"));
    let ask = w.open(&mut b, &st, NONCE);
    w.renew(&st, &ask).unwrap();
    drop((b, w));
    let w = as_world(start());
    assert!(w.renew(&st, &ask).is_some());
    // La table ne se lit plus : une erreur, jamais « rien ».
    rusqlite::Connection::open(&path).unwrap().execute_batch("ALTER TABLE stations RENAME TO ailleurs").unwrap();
    assert!(matches!(w.acc.screen_renew(&st, 3, vec![ask.clone()]), Msg::Error(e) if e.req == Some(3) && e.code == ErrorCode::Other));
    assert!(matches!(w.acc.screen_people(&st, 4), Msg::Error(e) if e.req == Some(4)));
    rusqlite::Connection::open(&path).unwrap().execute_batch("ALTER TABLE ailleurs RENAME TO stations").unwrap();
    assert!(w.renew(&st, &ask).is_some());
    // Un changement fait par la ligne de commande, à côté du relais, se voit aussi.
    let link = linked(&w);
    link.online.lock().unwrap().insert(st.clone());
    w.acc.screens_watch();
    start().suspend("ana@exemple.org", true).unwrap();
    w.acc.screens_watch();
    assert!(matches!(link.last(), Some((_, Msg::ScreenCheck { .. }))));
    std::fs::remove_dir_all(dir).ok();
}

/// « Écran ouvert » une fois, au journal du compte et de l'équipe ; l'adresse en part après sept jours.
#[test]
fn ecran_ouvert_au_journal() {
    let w = world(true);
    let link = linked(&w);
    let mut b = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let id = w.account_id("ana@exemple.org");
    with_totp(&w, &mut b, "ana@exemple.org");
    let team = w.acc.db().create_org("Atelier", Kind::Team, id, w.now()).unwrap();
    let st = ready(&w, &link, 1, id);
    w.acc.db().attach_station_to_org(&st, "Poste 1", team.id, Some(id), None, w.now()).unwrap();
    let ask = w.open(&mut b, &st, NONCE);
    let lines = || {
        let db = w.acc.db();
        (db.audit_of(id).unwrap().iter().filter(|(k, _)| k == "ecran_ouvert").count(), db.org_log_of(team.id, 50).unwrap().into_iter().filter(|l| l.kind == "ecran_ouvert").collect::<Vec<_>>())
    };
    assert_eq!(lines().0, 0, "un jeton donné n'est pas une ouverture");
    w.acc.screen_opened(&st, ScreenAsk { browser: "nav_autre".into(), ..ask.clone() });
    assert_eq!(lines().0, 0);
    w.acc.screen_opened(&st, ask.clone());
    w.acc.screen_opened(&st, ask.clone());
    w.renew(&st, &ask).unwrap();
    let (account, org) = lines();
    assert_eq!((account, org.len(), org[0].ip.as_deref()), (1, 1, Some("192.0.2.10")));
    let page = b.get(&format!("/compte/organisation?id={}&{LANG}&vue=journal", team.public_id));
    assert!(html(&page).contains("a ouvert l’écran de Poste 1 dans un navigateur (Firefox, Windows)"), "{:?}", page.html);
    w.advance(7 * 86_400 + 1);
    w.acc.sweep();
    assert_eq!(lines().1[0].ip, None);
    // Perdue en route, l'ouverture se note à la première demande.
    let ask = w.open(&mut b, &st, &nonce(3));
    w.renew(&st, &ask).unwrap();
    assert_eq!(lines().0, 2);
}

/// Une ouverture sans suite s'oublie vite ; une session, après sa durée la plus longue.
#[test]
fn les_ouvertures_finies_s_oublient() {
    let w = world(true);
    let link = linked(&w);
    let mut b = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let st = ready(&w, &link, 1, w.account_id("ana@exemple.org"));
    let (idle, used) = (w.open(&mut b, &st, &nonce(1)), w.open(&mut b, &st, &nonce(2)));
    w.acc.screen_opened(&st, used.clone());
    w.advance(16 * 60);
    w.acc.sweep();
    let known = |a: &ScreenAsk| w.acc.db().screen(&a.id).unwrap().is_some();
    assert!(!known(&idle) && known(&used));
    w.advance(8 * 3600);
    w.acc.sweep();
    assert!(known(&used), "huit heures, et sa marge");
    // Les ouvertures sans suite d'un compte se remplacent ; la session en cours reste. Un quart d'heure
    // passe entre deux séries : la limite des ouvertures n'est pas l'objet de cet essai.
    let first = w.open(&mut b, &st, &nonce(10));
    for n in 11..31 {
        *w.acc.limits.lock().unwrap() = crate::accounts::Limiter::default();
        w.open(&mut b, &st, &nonce(n));
    }
    assert!(known(&first), "elle peut encore aboutir");
    w.advance(6 * 60);
    w.open(&mut b, &st, &nonce(31));
    assert!(!known(&first) && known(&used) && w.acc.db().screen(&nonce(30)).unwrap().is_some());
    w.advance(3600);
    w.acc.sweep();
    assert!(!known(&used));
}

/// Tous ceux qui ont un droit, même jamais venus, et personne d'autre.
#[test]
fn les_personnes_qui_ont_un_droit() {
    let w = world(true);
    linked(&w);
    let add = |name: &str| w.acc.add_verified(&format!("{name}@exemple.org"), name, PASSWORD).unwrap();
    let (ana, lea, max, zoe, tom, sam) = (add("ana"), add("lea"), add("max"), add("zoe"), add("tom"), add("sam"));
    let (st, now) = (station(1), w.now());
    let db = || w.acc.db();
    let team = db().create_org("Atelier", Kind::Team, ana, now).unwrap();
    db().attach_station_to_org(&st, "Poste 1", team.id, Some(ana), None, now).unwrap();
    for id in [lea, max, zoe, tom] {
        db().set_member(team.id, id, Role::Member, now).unwrap();
    }
    let grp = db().create_group(team.id, "Image", now).unwrap().unwrap();
    db().set_group_member(team.id, grp, max, true).unwrap();
    db().grant_group(&st, grp, &Rights::new([Right::Session]), ana, now).unwrap();
    db().grant_person(&st, lea, &Rights::new([Right::View]), None, ana, now).unwrap();
    db().grant_person(&st, zoe, &Rights::new([Right::View]), Some(now + 10), ana, now).unwrap();
    db().grant_person(&st, tom, &Rights::new([Right::Session]), None, ana, now).unwrap();
    w.acc.suspend("tom@exemple.org", true).unwrap();
    w.advance(20);
    let names = || match w.acc.screen_people(&st, 5) {
        Msg::PeopleList { req: 5, people, partial: false } => people.into_iter().map(|p| (p.name, p.account)).collect::<Vec<_>>(),
        other => panic!("{other:?}"),
    };
    // Ana gère l'équipe, mais sans double authentification elle n'a aucun droit sur ses ordinateurs.
    assert_eq!(names(), vec![("lea".to_string(), w.acc.public_account_id(lea)), ("max".to_string(), w.acc.public_account_id(max))]);
    let key = crate::accounts::store::NewPasskey { credential: b"cle".to_vec(), public_key: b"k".to_vec(), alg: -7, counter: 0 };
    db().add_passkey(ana, &key, "Clé", "", w.now()).unwrap();
    assert_eq!(names()[0].0, "ana");
    assert!(matches!(w.acc.screen_people(&station(8), 5), Msg::PeopleList { people, .. } if people.is_empty()));
    // Un droit qui n'ouvre pas l'écran ne compte pas.
    for right in [Right::Lend, Right::Admin] {
        db().grant_person(&st, lea, &Rights::new([right]), None, ana, w.now()).unwrap();
        assert!(!names().iter().any(|(n, _)| n == "lea"), "{right:?}");
    }
    // Un droit donné par un groupe d'ordinateurs compte aussi.
    db().set_member(team.id, sam, Role::Member, now).unwrap();
    let posts = db().create_station_group(team.id, "Postes", now).unwrap().unwrap();
    assert!(db().set_station_group_member(team.id, posts, &st, true).unwrap());
    db().grant_station_group(posts, crate::accounts::station_groups::GroupTarget::Member(sam), &Rights::new([Right::View]), None, ana, now).unwrap();
    assert!(names().iter().any(|(n, _)| n == "sam"));
    // Un compte sans nom reste sans nom : jamais son adresse.
    db().set_name(max, "").unwrap();
    assert_eq!(names()[0], (String::new(), w.acc.public_account_id(max)));
}

/// L'ordinateur d'une personne ouvert à une équipe : la liste ne nomme ses membres que si l'hôte en est.
#[test]
fn une_equipe_n_est_pas_nommee_a_qui_n_en_est_pas() {
    let w = world(true);
    linked(&w);
    let add = |name: &str| w.acc.add_verified(&format!("{name}@exemple.org"), name, PASSWORD).unwrap();
    let (host, chef, lea, max) = (add("hote"), add("chef"), add("lea"), add("max"));
    let (st, now) = (station(1), w.now());
    let db = || w.acc.db();
    db().attach_station(&st, "PC", host, host, now).unwrap();
    let team = db().create_org("Atelier Nord", Kind::Team, chef, now).unwrap();
    for id in [lea, max] {
        db().set_member(team.id, id, Role::Member, now).unwrap();
    }
    let grp = db().create_group(team.id, "Image", now).unwrap().unwrap();
    db().set_group_member(team.id, grp, lea, true).unwrap();
    db().grant_group(&st, grp, &Rights::new([Right::Session]), host, now).unwrap();
    let list = || match w.acc.screen_people(&st, 5) {
        Msg::PeopleList { people, partial, .. } => (people.into_iter().map(|p| p.name).collect::<Vec<_>>(), partial),
        other => panic!("{other:?}"),
    };
    assert_eq!(list(), (vec!["hote".to_string()], true));
    db().grant_org(&st, team.id, &Rights::new([Right::View]), host, now).unwrap();
    assert_eq!(list(), (vec!["hote".to_string()], true));
    // À qui l'hôte a donné l'accès en propre : nommé, même membre de cette équipe.
    db().grant_person(&st, max, &Rights::new([Right::View]), None, host, now).unwrap();
    assert_eq!(list(), (vec!["hote".to_string(), "max".into()], true));
    // L'hôte entre dans l'équipe : il en voit les membres, comme sur le relais.
    db().set_member(team.id, host, Role::Member, now).unwrap();
    assert_eq!(list(), (["chef", "hote", "lea", "max"].map(String::from).to_vec(), false));
}

/// Libre, occupé ou prêté : à qui a un droit d'écran, sans nom.
#[test]
fn l_etat_se_montre_a_qui_a_un_droit() {
    let w = world(true);
    let link = linked(&w);
    person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    person(&w, "lea@exemple.org", "Léa", "192.0.2.11");
    let (ana, lea) = (w.account_id("ana@exemple.org"), w.account_id("lea@exemple.org"));
    let st = ready(&w, &link, 1, ana);
    let now = w.now();
    let view = |id: i64| {
        let account = w.acc.db().account(id).unwrap().unwrap();
        let row = w.acc.db().station(&st).unwrap().unwrap();
        w.acc.screen_view(&account, &row)
    };
    assert_eq!(view(lea), None);
    w.acc.db().grant_person(&st, lea, &Rights::new([Right::Admin, Right::Lend]), None, ana, now).unwrap();
    assert_eq!(view(lea), None, "ni Administrer ni Emprunter");
    w.acc.db().grant_person(&st, lea, &Rights::new([Right::View]), None, ana, now).unwrap();
    assert_eq!(view(lea).unwrap().right, Right::View);
    let say = |right: Right, s: ScreenStatus| {
        let l = Later::of(Lang::Fr, &ScreenView { right, status: s }, now);
        (l.web, l.state.map(|(_, words)| words))
    };
    let at = |s: i64| Some((now + s) as u64);
    let busy = ScreenStatus { since: at(-720), ..status("ready", "busy") };
    let lent = ScreenStatus { since: at(-60), until: at(3600), ..status("ready", "lent") };
    assert_eq!(say(Right::Session, status("ready", "free")), (Some(Right::Session), None));
    assert_eq!(say(Right::Session, busy), (Some(Right::Session), Some("Occupé depuis 12 minutes".into())));
    assert_eq!(say(Right::Session, lent.clone()), (None, Some("Prêté, encore 1 heure".into())));
    assert_eq!(say(Right::View, lent).0, None, "un ordinateur prêté ne se regarde pas");
    assert_eq!(say(Right::Session, status("no_key", "free")), (None, None));
}

/// Le bouton, partout où l'ordinateur se montre, dans un nouvel onglet ; avec les mots de son droit, et
/// la raison à sa place quand il manque. La page de l'ordinateur reste à portée.
#[test]
fn le_bouton_est_partout_ou_dit_pourquoi() {
    let w = world(true);
    let link = linked(&w);
    let mut b = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let mut l = person(&w, "lea@exemple.org", "Léa", "192.0.2.11");
    let (ana, lea, now) = (w.account_id("ana@exemple.org"), w.account_id("lea@exemple.org"), w.now());
    for a in [ana, lea] {
        w.acc.db().set_welcomed(a, now).unwrap();
    }
    let st = ready(&w, &link, 1, ana);
    let (list, sheet) = (format!("/compte/ordinateurs?{LANG}"), format!("/compte/ordinateur?id={st}&{LANG}"));
    let button = |page: &str| page.contains("action=\"/compte/ecran?lang=fr\" target=\"_blank\"") && page.contains(&format!("name=\"id\" value=\"{st}\""));
    for page in [&list, &sheet] {
        let shown = html(&b.get(page)).to_string();
        assert!(button(&shown) && shown.contains("Ouvrir dans le navigateur"), "{page} : {shown}");
    }
    let shown = html(&b.get(&list)).to_string();
    assert!(shown.contains(&format!("/compte/ordinateur?lang=fr&amp;id={st}")) && shown.contains("Rattacher un ordinateur"), "{shown}");
    // Regarder, rejoindre : leurs mots ; Administrer seul : rien.
    for (right, words) in [(Right::View, Some("Regarder dans le navigateur")), (Right::Share, Some("Rejoindre dans le navigateur")), (Right::Admin, None)] {
        w.acc.db().grant_person(&st, lea, &Rights::new([right]), None, ana, now).unwrap();
        let shown = html(&l.get(&list)).to_string();
        assert_eq!(button(&shown), words.is_some(), "{right:?}");
        assert!(words.is_none_or(|w| shown.contains(w)), "{right:?} : {shown}");
        let r = l.get(&format!("/compte/ecran?id={st}&{LANG}"));
        assert_eq!(r.status, if words.is_some() { 200 } else { 403 });
    }
    // Occupé : l'ordinateur le dit, sans nom, et le bouton reste.
    link.screen.lock().unwrap().insert(st.clone(), status("ready", "busy"));
    let shown = html(&b.get(&list)).to_string();
    assert!(button(&shown) && shown.contains("Occupé"), "{shown}");
    // Chaque raison, à la place du bouton, sur sa page ; à qui a le droit seulement.
    for (open, words) in [("off", "coupé sur cet ordinateur"), ("suspended", "suspendue"), ("no_certificate", "réessayez dans quelques minutes"), ("no_key", "pas encore de clé")] {
        link.screen.lock().unwrap().insert(st.clone(), status(open, "free"));
        let shown = html(&b.get(&sheet)).replace('\u{202F}', " ");
        assert!(!button(&shown) && shown.contains(words), "{open} : {shown}");
        assert!(!button(html(&b.get(&list))));
        assert!(!html(&l.get(&sheet)).contains(words), "{open}");
    }
    // Prêté : la raison à la place du bouton, et aucun départ.
    link.screen.lock().unwrap().insert(st.clone(), status("ready", "lent"));
    let shown = html(&b.get(&sheet)).to_string();
    assert!(!button(&shown) && shown.contains("prêté en ce moment"), "{shown}");
    assert!(!button(html(&b.get(&list))));
    let r = b.post(&format!("/compte/ecran?{LANG}"), &[("id", &st)]);
    assert!(r.status == 409 && html(&r).contains("prêté en ce moment"));
    // La clé est celle de quelqu'un d'autre : pas de bouton, et rien qui le dise.
    let key_of = |id: i64| ScreenStatus { accounts: Some(vec![w.acc.public_account_id(id)]), ..status("ready", "free") };
    link.screen.lock().unwrap().insert(st.clone(), key_of(lea));
    let shown = html(&b.get(&sheet)).to_string();
    assert!(!button(&shown) && shown.contains("pas encore de clé") && !shown.contains("Léa") && !shown.contains("acc_"), "{shown}");
    assert!(!button(html(&b.get(&list))));
    assert_eq!(b.post(&format!("/compte/ecran?{LANG}"), &[("id", &st)]).status, 409);
    link.screen.lock().unwrap().insert(st.clone(), key_of(ana));
    assert!(button(html(&b.get(&list))), "la sienne");
    link.screen.lock().unwrap().insert(st.clone(), status("ready", "free"));
    link.tls.lock().unwrap().clear();
    assert!(!button(html(&b.get(&list))), "sans adresse de bout en bout");
    link.screen.lock().unwrap().clear();
    assert!(html(&b.get(&sheet)).contains("à mettre à jour"));
    link.online.lock().unwrap().clear();
    let shown = html(&b.get(&sheet)).to_string();
    assert!(shown.contains("ors ligne") && !shown.contains("à mettre à jour"), "hors ligne, rien d'autre à dire");
}

/// Dans une équipe, sur son onglet « Ordinateurs » : à qui l'a, et à côté du reste.
#[test]
fn le_bouton_dans_l_equipe() {
    let w = world(true);
    let link = linked(&w);
    person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let mut l = person(&w, "lea@exemple.org", "Léa", "192.0.2.11");
    let (ana, lea, now) = (w.account_id("ana@exemple.org"), w.account_id("lea@exemple.org"), w.now());
    w.acc.db().set_welcomed(lea, now).unwrap();
    let st = ready(&w, &link, 1, ana);
    let team = w.acc.db().create_org("Atelier", Kind::Team, ana, now).unwrap();
    w.acc.db().attach_station_to_org(&st, "Poste 1", team.id, Some(ana), None, now).unwrap();
    w.acc.db().set_member(team.id, lea, Role::Member, now).unwrap();
    let shown = |b: &mut Browser| html(&b.get(&format!("/compte/organisation?id={}&vue=ordinateurs&{LANG}", team.public_id))).to_string();
    let before = shown(&mut l);
    assert!(before.contains("Poste 1") && !before.contains("/compte/ecran"), "{before}");
    w.acc.db().grant_person(&st, lea, &Rights::new([Right::Session]), None, ana, now).unwrap();
    let after = shown(&mut l);
    assert!(after.contains("action=\"/compte/ecran?lang=fr\"") && after.contains("Ouvrir dans le navigateur") && after.contains(&format!("/compte/ordinateur?lang=fr&amp;id={st}")), "{after}");
}

/// Un compte effacé emporte son identité : le suivant n'a ni son identifiant, ni ses droits.
#[test]
fn l_identite_d_un_compte_ne_sert_qu_une_fois() {
    let w = world(true);
    let link = linked(&w);
    person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let ana = w.account_id("ana@exemple.org");
    let st = ready(&w, &link, 1, ana);
    let lea = w.acc.add_verified("lea@exemple.org", "Léa", PASSWORD).unwrap();
    let id = w.acc.public_account_id(lea);
    w.acc.db().grant_person(&st, lea, &Rights::new([Right::Session]), None, ana, w.now()).unwrap();
    w.acc.erase_by_email("lea@exemple.org").unwrap();
    let next = w.acc.add_verified("max@exemple.org", "Max", PASSWORD).unwrap();
    assert_ne!(w.acc.public_account_id(next), id);
}

/// Une ouverture qui peut encore aboutir garde sa place ; les plus vieilles laissent la leur.
#[test]
fn une_ouverture_en_cours_garde_sa_place() {
    let w = world(true);
    let link = linked(&w);
    let mut b = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let id = w.account_id("ana@exemple.org");
    let st = ready(&w, &link, 1, id);
    let ask = w.open(&mut b, &st, NONCE);
    let row = w.acc.db().screen(NONCE).unwrap().unwrap();
    let add = |n: u8| w.acc.db().add_screen(&crate::accounts::screens::ScreenRow { id: nonce(n), ..row.clone() }, w.now()).unwrap();
    assert!((100..140).all(add));
    w.advance(10);
    w.acc.screen_opened(&st, ask.clone());
    assert!(w.renew(&st, &ask).is_some());
    w.advance(5 * 60);
    assert!(add(200));
    let kept = (100..140).filter(|n| w.acc.db().screen(&nonce(*n)).unwrap().is_some()).count();
    assert_eq!(kept, 19, "avec la nouvelle, vingt");
}

/// Le droit a changé entre le jeton et l'ouverture : la Station est prévenue aussitôt.
#[test]
fn une_ouverture_qui_ne_vaut_plus_se_redemande() {
    let w = world(true);
    let link = linked(&w);
    let mut b = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let id = w.account_id("ana@exemple.org");
    let st = ready(&w, &link, 1, id);
    let ask = w.open(&mut b, &st, NONCE);
    w.acc.db().delete_sessions(id, None).unwrap();
    assert!(link.sent.lock().unwrap().is_empty());
    w.acc.screen_opened(&st, ask.clone());
    let sent = link.sent.lock().unwrap().clone();
    assert!(matches!(&sent[..], [(to, Msg::ScreenCheck { account: Some(a) })] if *to == st && *a == ask.account), "{sent:?}");
    assert_eq!(w.renew(&st, &ask), None);
}

/// Deux personnes du même nom ont chacune leur repère, le même dans Admin et sur les pages du relais.
#[test]
fn les_homonymes_ont_leur_repere() {
    let w = world(true);
    let link = linked(&w);
    let mut b = person(&w, "ana@exemple.org", "Ana", "192.0.2.10");
    let (ana, now) = (w.account_id("ana@exemple.org"), w.now());
    let st = ready(&w, &link, 1, ana);
    let add = |mail: &str, name: &str| {
        let id = w.acc.add_verified(mail, name, PASSWORD).unwrap();
        w.acc.db().grant_person(&st, id, &Rights::new([Right::View]), None, ana, now).unwrap();
        id
    };
    let (other, lea) = (add("ana2@exemple.org", "ana"), add("lea@exemple.org", "Léa · 1234"));
    let Msg::PeopleList { people, .. } = w.acc.screen_people(&st, 1) else { panic!() };
    let name = |id: i64| people.iter().find(|p| p.account == w.acc.public_account_id(id)).unwrap().name.clone();
    let mark = |id: i64| kybernow_tunnel::msg::account_mark(&w.acc.public_account_id(id), 4);
    assert_eq!((name(ana), name(other), name(lea)), (format!("Ana · {}", mark(ana)), format!("ana · {}", mark(other)), "Léa - 1234".into()));
    assert!(!people.iter().any(|p| p.name.contains('@')));
    let page = html(&b.get(&format!("/compte/ordinateur?id={st}&{LANG}"))).to_string();
    assert!(page.contains(&mark(ana)) && page.contains(&mark(other)) && !page.contains(&mark(lea)), "{page}");
}

/// Dans une grande équipe, la liste nomme d'abord ceux à qui l'ordinateur est ouvert en propre, et dit
/// qu'elle n'est pas entière.
#[test]
fn une_grande_equipe_est_lue_en_partie() {
    let w = world(true);
    let ana = w.acc.add_verified("ana@exemple.org", "Ana", PASSWORD).unwrap();
    let (st, now) = (station(7), w.now());
    let db = w.acc.db();
    let team = db.create_org("Grande", Kind::Team, ana, now).unwrap();
    db.attach_station_to_org(&st, "Poste", team.id, Some(ana), None, now).unwrap();
    for i in 0..400 {
        let id = db.create_account(&format!("p{i}@exemple.org"), &format!("P {i}"), "x", "fr", Some(1), 1).unwrap().unwrap();
        db.set_member(team.id, id, Role::Member, 1).unwrap();
    }
    db.grant_org(&st, team.id, &Rights::new([Right::View]), ana, now).unwrap();
    let last = db.create_account("z@exemple.org", "A Zoé", "x", "fr", Some(1), 1).unwrap().unwrap();
    db.grant_person(&st, last, &Rights::new([Right::Session]), None, ana, now).unwrap();
    drop(db);
    let Msg::PeopleList { people, partial, .. } = w.acc.screen_people(&st, 1) else { panic!() };
    assert_eq!((people.len(), partial), (150, true));
    assert_eq!(people[0].name, "A Zoé");
}
