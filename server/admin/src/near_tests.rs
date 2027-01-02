use super::*;

const ALL: [What; 5] = [What::Screen, What::Session, What::Bring, What::Live, What::Window];

fn device(id: &str, user: &str) -> Arrival {
    let party = Party { id: id.into(), user: user.into(), entry: None, away: false };
    let screen = Some(Size { width: 2752, height: 2064, refresh: 120, hdr: false });
    Arrival { party, name: format!("Nom de {id}"), code: format!("CODE-{id}"), shared: false, person: Some(format!("Personne {user}")), kind: "tablet".into(), screen, can: ALL.to_vec(), eye: true }
}

/// Un iPad et un Mac de Léa, un téléphone de Max ; leur app est ouverte.
fn home(now: Instant) -> Near {
    let n = Near::default();
    for (id, user) in [("ipad", "lea"), ("mac", "lea"), ("max", "max")] {
        n.arrive(device(id, user), now);
    }
    n
}

fn wish(what: What, from: Option<&str>, to: Option<&str>) -> Wish {
    let window = (what == What::Window).then(|| "Budget".to_string());
    Wish { what, from: from.map(Into::into), to: to.map(Into::into), place: Place::Right, window, stops: vec![] }
}
fn held(id: &str) -> Holder {
    Holder::Known { id: id.into(), session: format!("session de {id}") }
}
fn id(v: &Value) -> String {
    v["id"].as_str().unwrap().to_string()
}
fn ticket(v: &Value) -> String {
    v["ticket"].as_str().unwrap_or_default().to_string()
}
fn ids(v: &Value) -> Vec<&str> {
    v["devices"].as_array().unwrap().iter().map(|d| d["id"].as_str().unwrap()).collect()
}
fn after(t: Instant, seconds: u64) -> Instant {
    t + Duration::from_secs(seconds)
}
/// Ceux-là attendent toujours.
fn stay(n: &Near, who: &[(&str, &str)], now: Instant) {
    for (id, user) in who {
        n.arrive(device(id, user), now);
    }
}

#[test]
fn un_identifiant_ne_dit_ni_la_cle_ni_le_compte() {
    let a = party_id("lea", "CLE");
    assert_eq!(a.len(), 32);
    assert_ne!(a, party_id("max", "CLE"), "la même clé sous un autre compte est un autre appareil");
    assert_ne!(party_id("le", "aCLE"), party_id("lea", "CLE"));
}

#[test]
fn chacun_ne_voit_que_les_siens_et_ceux_deja_acceptes() {
    let t = Instant::now();
    let n = home(t);
    let list = |me: Option<&str>| ids(&n.news(me, &[What::Screen], true, t)).join(" ");
    assert_eq!((list(Some("mac")), list(Some("max")), list(None)), ("ipad".into(), "".into(), "ipad mac max".into()));
    // Demander à un appareil que l'on ne voit pas : la même réponse que s'il n'était pas là.
    assert_eq!(n.ask(wish(What::Screen, Some("max"), Some("ipad")), &Holder::Nobody, t), Err(No::NotThere));
    assert_eq!(n.ask(wish(What::Screen, Some("max"), Some("rien")), &Holder::Nobody, t), Err(No::NotThere));
    // Max se propose pendant la session de Léa, qui accepte pour toujours : ils se voient.
    let a = n.ask(wish(What::Screen, Some("max"), None), &held("mac"), t).unwrap();
    n.answer(&id(&a), "mac", Reply::Always, 1, t).unwrap();
    assert_eq!((list(Some("mac")), list(Some("max")), list(Some("ipad"))), ("ipad max".into(), "mac".into(), "mac".into()));
}

/// Un compte de l'ordinateur peut servir à plusieurs personnes : son code
/// s'affiche, et il n'apparaît qu'avec un accord, même au même compte.
#[test]
fn un_compte_partage_ne_se_montre_pas() {
    let t = Instant::now();
    let n = Near::default();
    for id in ["un", "deux"] {
        n.arrive(Arrival { shared: true, name: "iPad".into(), ..device(id, "maison") }, t);
    }
    assert!(ids(&n.news(Some("un"), &[What::Screen], true, t)).is_empty());
    let all = n.news(None, &[What::Screen], true, t);
    assert_eq!(all["devices"][0]["code"], "CODE-deux", "devant l'ordinateur, avec son code : {all}");
}

/// Le code, tant qu'aucun accord n'existe avec cet appareil ; la personne,
/// quand le compte est différent.
#[test]
fn un_appareil_pas_encore_accepte_montre_son_code() {
    let t = Instant::now();
    let n = home(t);
    let from = |to: &str| n.news(Some(to), &[], false, t)["ask"]["from"].clone();
    let a = n.ask(wish(What::Screen, Some("max"), None), &held("mac"), t).unwrap();
    assert_eq!(from("mac"), json!({ "id": "max", "name": "Nom de max", "code": "CODE-max", "person": "Personne max" }));
    n.answer(&id(&a), "mac", Reply::Always, 1, t).unwrap();
    n.stop(&id(&a), Some("max"), false, t);
    let a = n.ask(wish(What::Screen, Some("max"), None), &held("mac"), t).unwrap();
    assert_eq!(from("mac"), json!({ "id": "max", "name": "Nom de max", "person": "Personne max" }), "l'accord existe");
    n.stop(&id(&a), Some("max"), false, t);
    // Un des siens : son code la première fois, jamais la personne.
    let a = n.ask(wish(What::Screen, Some("mac"), Some("ipad")), &Holder::Nobody, t).unwrap();
    assert_eq!(from("ipad"), json!({ "id": "mac", "name": "Nom de mac", "code": "CODE-mac" }));
    n.answer(&id(&a), "ipad", Reply::Never, 1, t).unwrap();
    let list = n.news(Some("ipad"), &[What::Screen], true, t);
    assert_eq!(list["devices"][0]["code"], "CODE-mac", "« Ne plus demander » n'est pas un accord : {list}");
}

#[test]
fn demander_accepter_ouvrir_arreter() {
    let t = Instant::now();
    let n = home(t);
    let a = n.ask(wish(What::Screen, Some("mac"), Some("ipad")), &Holder::Nobody, t).unwrap();
    assert_eq!((a["state"].as_str(), a["to_name"].as_str(), a.get("ticket")), (Some("waiting"), Some("Nom de ipad"), None));
    let news = n.news(Some("ipad"), &[], false, t);
    assert_eq!((news["ask"]["from"]["id"].as_str(), &news["ask"]["adds"], &news["ask"]["known"]), (Some("mac"), &json!(false), &json!(false)));
    assert_eq!(n.answer(&id(&a), "mac", Reply::Once, 1, t), Err(No::Unknown), "on ne répond pas à sa propre demande");
    let yes = n.answer(&id(&a), "ipad", Reply::Once, 1, t).unwrap();
    assert_eq!(ticket(&yes).len(), 64);
    assert_eq!(n.news(Some("mac"), &[], false, t)["asked"][0].get("ticket"), None, "le jeton ne se montre qu'à qui reçoit");
    let yes_ticket = ticket(&yes);
    let open = |me: &str, at| n.redeem(&yes_ticket, me, &Holder::Nobody, |_| true, at).map(|_| ());
    assert_eq!(open("mac", t), Err(No::Unknown), "pas à l'autre appareil du même compte");
    assert_eq!(open("ipad", t), Ok(()));
    assert_eq!(open("ipad", t), Err(No::Unknown), "une seule fois");
    assert_eq!(n.news(Some("ipad"), &[], false, t)["receiving"], json!([id(&a)]));
    assert!(n.stop(&id(&a), Some("max"), false, t).is_none(), "pas à lui");
    assert!(n.stop(&id(&a), Some("ipad"), false, t).is_some());
    assert_eq!(n.news(Some("mac"), &[], false, t)["asked"][0]["end"], "left");
}

/// Hors de toute session, se proposer ne demande rien à personne ; pendant
/// celle d'un autre, c'est à lui de dire oui.
#[test]
fn se_proposer_pendant_la_session_d_un_autre() {
    let t = Instant::now();
    let n = home(t);
    let mine = |holder: &Holder| n.ask(wish(What::Screen, Some("max"), None), holder, t);
    let free = mine(&Holder::Nobody).unwrap();
    assert_eq!((free["state"].as_str(), ticket(&free).len()), (Some("accepted"), 64));
    n.stop(&id(&free), Some("max"), false, t);
    let own = mine(&held("max")).unwrap();
    assert_eq!(own["state"], "accepted", "sa propre session");
    n.stop(&id(&own), Some("max"), false, t);
    // Un navigateur, une app d'avant, une app qui n'attend pas : jamais d'office.
    assert_eq!(mine(&Holder::Mute { name: "Navigateur".into() }), Err(No::CannotAnswer("Navigateur".into())));
    assert_eq!(mine(&held("absent")), Err(No::CannotAnswer(String::new())));
    let a = mine(&held("mac")).unwrap();
    assert_eq!((a["state"].as_str(), a["to"].as_str(), a.get("ticket")), (Some("waiting"), Some("mac"), None));
    let news = n.news(Some("mac"), &[], false, t);
    assert_eq!((&news["ask"]["adds"], news["ask"]["receiver"]["id"].as_str()), (&json!(true), Some("max")));
    n.answer(&id(&a), "mac", Reply::Once, 1, t).unwrap();
    let ready = n.news(Some("max"), &[], false, t);
    assert_eq!(ticket(ready["asked"].as_array().unwrap().last().unwrap()).len(), 64, "{ready}");
}

/// Un écran demandé à un autre appareil pendant la session d'un troisième : les
/// deux accords, dans n'importe quel ordre.
#[test]
fn deux_accords_quand_une_session_est_a_un_troisieme() {
    let t = Instant::now();
    for order in [["ipad", "max"], ["max", "ipad"]] {
        let n = home(t);
        let a = n.ask(wish(What::Screen, Some("mac"), Some("ipad")), &held("max"), t).unwrap();
        let half = n.answer(&id(&a), order[0], Reply::Once, 1, t).unwrap();
        assert_eq!((half["state"].as_str(), half.get("ticket")), (Some("waiting"), None));
        n.answer(&id(&a), order[1], Reply::Once, 1, t).unwrap();
        assert_eq!(ticket(&n.news(Some("ipad"), &[], false, t)["asked"][0]).len(), 64);
        // Et un seul refus suffit.
        let n = home(t);
        let a = n.ask(wish(What::Screen, None, Some("ipad")), &held("max"), t).unwrap();
        n.answer(&id(&a), order[0], Reply::No, 1, t).unwrap();
        assert_eq!(n.answer(&id(&a), order[1], Reply::Once, 1, t), Err(No::Unknown));
        assert_eq!(n.news(None, &[], false, t)["asked"][0]["end"], "refused");
    }
}

/// Seul celui qui a la session l'envoie, et c'est à lui qu'on la reprend.
#[test]
fn la_session_ne_s_envoie_que_par_celui_qui_l_a() {
    let t = Instant::now();
    let n = home(t);
    let ask = |what, from, to, holder: &Holder| n.ask(wish(what, from, to), holder, t);
    for what in [What::Session, What::Window, What::Bring, What::Live] {
        for holder in [Holder::Nobody, held("max"), Holder::Mute { name: "Navigateur".into() }] {
            assert_eq!(ask(what, Some("mac"), Some("ipad"), &holder), Err(No::NoSession), "{what:?} {holder:?}");
        }
    }
    assert_eq!(ask(What::Session, None, Some("ipad"), &held("mac")), Err(No::Unable), "la personne devant l'ordinateur n'a pas de session à envoyer");
    let sent = ask(What::Session, Some("mac"), Some("ipad"), &held("mac")).unwrap();
    n.stop(&id(&sent), Some("mac"), false, t);
    // Reprendre : la demande va à celui qui l'a, même s'il n'est pas dans la liste.
    let a = ask(What::Bring, Some("max"), Some("mac"), &held("mac")).unwrap();
    n.answer(&id(&a), "mac", Reply::Once, 1, t).unwrap();
    let given = ticket(&n.news(Some("max"), &[], false, t)["asked"][0]);
    let next = Holder::Known { id: "mac".into(), session: "une autre session".into() };
    assert_eq!(n.redeem(&given, "max", &next, |_| true, t).map(|_| ()), Err(No::NoSession), "la session a changé entre-temps");
    assert_eq!(n.news(Some("max"), &[], false, t)["asked"][0]["end"], "stopped");
}

/// Entre l'accord et l'échange, tout peut changer : tout est relu.
#[test]
fn le_jeton_relit_les_droits_et_la_session() {
    let t = Instant::now();
    let given = |n: &Near| {
        let a = n.ask(wish(What::Screen, Some("mac"), Some("ipad")), &Holder::Nobody, t).unwrap();
        ticket(&n.answer(&id(&a), "ipad", Reply::Once, 1, t).unwrap())
    };
    let (n, k) = { let n = home(t); let k = given(&n); (n, k) };
    assert_eq!(n.redeem(&k, "ipad", &Holder::Nobody, |p| p.id != "mac", t).map(|_| ()), Err(No::NoSession), "le demandeur n'a plus le droit");
    let (n, k) = { let n = home(t); let k = given(&n); (n, k) };
    assert_eq!(n.redeem(&k, "ipad", &held("max"), |_| true, t).map(|_| ()), Err(No::NoSession), "une session a commencé sans son accord");
    let (n, k) = { let n = home(t); let k = given(&n); (n, k) };
    assert_eq!(n.redeem(&k, "ipad", &Holder::Nobody, |_| true, after(t, 30)).map(|_| ()), Err(No::Unknown), "échu");
    let n = home(t);
    assert!(n.redeem("", "ipad", &Holder::Nobody, |_| true, t).is_err());
}

#[test]
fn apres_un_refus_on_attend_de_plus_en_plus() {
    let t = Instant::now();
    let n = home(t);
    let all = [("ipad", "lea"), ("mac", "lea")];
    let (mut now, ask) = (t, |now| n.ask(wish(What::Screen, Some("mac"), Some("ipad")), &Holder::Nobody, now));
    for rest in [15, 60, 300, 300] {
        let a = ask(now).unwrap();
        n.answer(&id(&a), "ipad", Reply::No, 1, now).unwrap();
        now = after(now, rest - 1);
        stay(&n, &all, now);
        assert_eq!(ask(now), Err(No::TooSoon), "{rest} s");
        now = after(now, 1);
        stay(&n, &all, now);
    }
    // Un oui efface les refus.
    let a = ask(now).unwrap();
    n.answer(&id(&a), "ipad", Reply::Once, 1, now).unwrap();
    n.stop(&id(&a), Some("mac"), false, now);
    let a = ask(now).unwrap();
    n.answer(&id(&a), "ipad", Reply::No, 1, now).unwrap();
    now = after(now, 15);
    stay(&n, &all, now);
    assert!(ask(now).is_ok());
}

#[test]
fn ne_plus_demander_se_leve_dans_les_reglages() {
    let t = Instant::now();
    let n = home(t);
    let ask = || n.ask(wish(What::Screen, Some("mac"), Some("ipad")), &Holder::Nobody, t);
    let a = ask().unwrap();
    n.answer(&id(&a), "ipad", Reply::Never, 1, t).unwrap();
    assert_eq!(ask(), Err(No::Never));
    let row = n.consents(Some("ipad"))[0].clone();
    assert_eq!((&row["never"], &row["given"]), (&json!(true), &json!(true)));
    assert!(!n.revoke(&id(&row), Some("mac"), t), "celui qui demandait ne le lève pas");
    assert!(n.revoke(&id(&row), Some("ipad"), t));
    assert_ne!(ask(), Err(No::Never));
}

/// Un accord vaut dans un sens et pour un usage ; les deux le retirent, et ce
/// qu'il permettait s'arrête.
#[test]
fn un_accord_a_un_sens_et_un_usage() {
    let t = Instant::now();
    let n = home(t);
    let known = |to: &str, w: Wish, holder: &Holder| {
        let a = n.ask(w, holder, t).unwrap();
        let k = n.news(Some(to), &[], false, t)["ask"]["known"].clone();
        (id(&a), k)
    };
    let (a, k) = known("ipad", wish(What::Screen, Some("mac"), Some("ipad")), &Holder::Nobody);
    assert_eq!(k, false);
    n.answer(&a, "ipad", Reply::Always, 7, t).unwrap();
    n.stop(&a, Some("mac"), false, t);
    for (to, w, holder, wanted) in [
        ("ipad", wish(What::Screen, Some("mac"), Some("ipad")), Holder::Nobody, true),
        ("mac", wish(What::Screen, Some("ipad"), Some("mac")), Holder::Nobody, false),
        ("ipad", wish(What::Session, Some("mac"), Some("ipad")), held("mac"), false),
        ("ipad", wish(What::Window, Some("mac"), Some("ipad")), held("mac"), false),
        ("ipad", wish(What::Screen, None, Some("ipad")), Holder::Nobody, false),
    ] {
        let (what, from) = (w.what, w.from.clone());
        let (a, k) = known(to, w, &holder);
        assert_eq!(k, wanted, "{what:?} de {from:?} à {to}");
        n.end(&a, End::Cancelled, t);
    }
    let (open, _) = known("ipad", wish(What::Screen, Some("mac"), Some("ipad")), &Holder::Nobody);
    let k = ticket(&n.answer(&open, "ipad", Reply::Once, 8, t).unwrap());
    n.redeem(&k, "ipad", &Holder::Nobody, |_| true, t).unwrap();
    let row = n.consents(Some("mac"))[0].clone();
    assert_eq!((row["use"].as_str(), &row["given"], row["other"]["id"].as_str(), &row["since"]), (Some("display"), &json!(false), Some("ipad"), &json!(7)));
    assert!(!n.revoke(&id(&row), Some("max"), t), "pas à lui");
    assert!(n.revoke(&id(&row), Some("mac"), t), "celui qui s'en sert le retire aussi");
    assert_eq!(n.news(Some("mac"), &[], false, t)["asked"].as_array().unwrap().last().unwrap()["end"], "stopped");
    assert_eq!(n.consents(None), json!([]));
}

/// Chaque état d'une demande, quand un de ceux qu'elle concerne perd l'accès.
#[test]
fn une_coupure_finit_tout_de_suite() {
    let t = Instant::now();
    for step in ["attend", "acceptee", "ouverte"] {
        for lost in ["mac", "ipad", "max"] {
            let n = home(t);
            let a = n.ask(wish(What::Screen, Some("mac"), Some("ipad")), &held("max"), t).unwrap();
            let mut k = String::new();
            if step != "attend" {
                n.answer(&id(&a), "ipad", Reply::Always, 1, t).unwrap();
                n.answer(&id(&a), "max", Reply::Always, 1, t).unwrap();
                k = ticket(&n.news(Some("ipad"), &[], false, t)["asked"][0]);
            }
            if step == "ouverte" {
                n.redeem(&k, "ipad", &held("max"), |_| true, t).unwrap();
            }
            assert_eq!(n.cut(|p| p.id == lost, true, t), 1, "{step} {lost}");
            assert!(n.redeem(&k, "ipad", &held("max"), |_| true, t).is_err());
            let v = n.news(None, &ALL, true, t);
            assert!(!ids(&v).contains(&lost));
            let left = n.consents(None);
            assert!(!left.to_string().contains(lost), "ses accords sont effacés : {left}");
        }
    }
    // Un prêt : tout finit, les accords restent.
    let n = home(t);
    let a = n.ask(wish(What::Screen, Some("mac"), Some("ipad")), &Holder::Nobody, t).unwrap();
    n.answer(&id(&a), "ipad", Reply::Always, 1, t).unwrap();
    assert_eq!(n.cut(|_| true, false, t), 1);
    assert_eq!(n.consents(None).as_array().unwrap().len(), 1);
}

#[test]
fn le_temps_finit_ce_qui_attend() {
    let t = Instant::now();
    let n = home(t);
    let ask = |now| n.ask(wish(What::Screen, Some("mac"), Some("ipad")), &Holder::Nobody, now).unwrap();
    let first = |now| n.news(Some("mac"), &[], false, now)["asked"][0]["end"].clone();
    ask(t);
    n.arrive(device("mac", "lea"), after(t, 25));
    assert_eq!(first(after(t, 31)), "gone", "l'iPad n'attend plus");
    let n = home(t);
    n.ask(wish(What::Screen, Some("mac"), Some("ipad")), &Holder::Nobody, t).unwrap();
    for s in [20, 40, 59] {
        stay(&n, &[("ipad", "lea"), ("mac", "lea")], after(t, s));
    }
    assert_eq!(n.news(Some("mac"), &[], false, after(t, 59))["asked"][0]["state"], "waiting");
    assert_eq!(n.news(Some("mac"), &[], false, after(t, 60))["asked"][0]["end"], "expired");
}

/// Le `tag` ne bouge que s'il y a du nouveau : une attente ne se réveille pas pour rien.
#[test]
fn le_tag_ne_suit_que_les_nouvelles() {
    let t = Instant::now();
    let n = home(t);
    n.ask(wish(What::Screen, Some("mac"), Some("ipad")), &Holder::Nobody, t).unwrap();
    let a = n.news(Some("ipad"), &ALL, true, t);
    let b = n.news(Some("ipad"), &ALL, true, after(t, 9));
    assert_eq!(a["tag"], b["tag"]);
    assert_ne!(a["ask"]["expires_in"], b["ask"]["expires_in"]);
    assert_ne!(a["tag"], n.news(Some("ipad"), &ALL, false, t)["tag"]);
}

#[test]
fn les_accords_survivent_a_un_redemarrage() {
    let dir = std::env::temp_dir().join(format!("kn-proches-{:016x}", rand::random::<u64>()));
    std::fs::create_dir_all(&dir).unwrap();
    let t = Instant::now();
    let filled = || {
        let n = Near::open(&dir);
        stay(&n, &[("ipad", "lea"), ("mac", "lea")], t);
        n
    };
    let n = filled();
    let a = n.ask(wish(What::Screen, Some("mac"), Some("ipad")), &Holder::Nobody, t).unwrap();
    n.answer(&id(&a), "ipad", Reply::Always, 1, t).unwrap();
    assert_eq!(Near::open(&dir).consents(None), n.consents(None));
    assert_eq!(filled().cut(|p| p.user == "lea", true, t), 0);
    assert_eq!(Near::open(&dir).consents(None), json!([]), "effacés pour de bon");
    std::fs::write(dir.join(FILE), "{ illisible").unwrap();
    assert_eq!(Near::open(&dir).consents(None), json!([]));
    assert!(dir.join("near-consents.json.illisible").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn l_etat_reste_borne() {
    let t = Instant::now();
    let n = Near::default();
    for i in 0..MAX_DEVICES + 20 {
        n.arrive(device(&format!("d{i}"), "lea"), t);
    }
    assert_eq!(n.inner.lock().unwrap().devices.len(), MAX_DEVICES);
}

#[test]
fn sans_signe_de_vie_c_est_fini() {
    let t = Instant::now();
    let n = home(t);
    let own = n.ask(wish(What::Screen, Some("ipad"), None), &Holder::Nobody, t).unwrap();
    let (a, _) = n.redeem(&ticket(&own), "ipad", &Holder::Nobody, |_| true, t).unwrap();
    assert_eq!(n.beat(&a.id, "ipad", a.secret(), after(t, 15)), Ok(()));
    assert_eq!(n.beat(&a.id, "ipad", "faux", after(t, 16)), Err(None));
    assert_eq!(n.beat(&a.id, "mac", a.secret(), after(t, 16)), Err(None), "le secret ne suffit pas");
    n.tick(after(t, 34));
    assert!(n.is_open(&a.id));
    n.tick(after(t, 35));
    assert!(!n.is_open(&a.id));
    assert_eq!(n.beat(&a.id, "ipad", a.secret(), after(t, 36)), Err(Some(End::Gone)));
    assert_eq!(n.beat(&a.id, "ipad", a.secret(), after(t, 35) + TOLD), Err(None), "puis oubliée");
}

/// Une session commence : l'appareil est prévenu, sauf si l'écran vient d'elle.
#[test]
fn une_session_qui_commence_previent() {
    let t = Instant::now();
    let n = home(t);
    let own = n.ask(wish(What::Screen, Some("ipad"), None), &Holder::Nobody, t).unwrap();
    n.redeem(&ticket(&own), "ipad", &Holder::Nobody, |_| true, t).unwrap();
    assert!(n.ask_to_leave(|p| p.user == "lea", t).is_empty());
    assert_eq!(n.ask_to_leave(|p| p.user == "max", t), [id(&own)]);
    let told = n.news(Some("ipad"), &[], false, t);
    assert_eq!((&told["leaving"], &told["receiving"]), (&json!([id(&own)]), &json!([id(&own)])), "encore là, mais prévenu");
    n.end(&id(&own), End::Session, t);
    let v = n.screens(t);
    assert_eq!((v[0]["end"].as_str(), &v[0]["here"], v[0]["to_name"].as_str()), (Some("session"), &json!(false), Some("Nom de ipad")));
}

/// L'écran demandé depuis une session s'en va avec elle ; celui qu'un appareil
/// s'est donné lui-même reste.
#[test]
fn l_ecran_suit_la_session_qui_l_a_demande() {
    let t = Instant::now();
    let n = home(t);
    let asked = n.ask(wish(What::Screen, Some("mac"), Some("ipad")), &held("mac"), t).unwrap();
    let state = |v: &Value| n.news(Some("mac"), &[], false, t)["asked"].as_array().unwrap().iter().find(|a| a["id"] == v["id"]).map(|a| a["state"].clone());
    n.follow(&held("mac"), t);
    assert_eq!(state(&asked), Some(json!("waiting")));
    n.follow(&Holder::Nobody, t);
    assert_eq!(state(&asked), Some(json!("ended")));
    let own = n.ask(wish(What::Screen, Some("ipad"), None), &Holder::Nobody, t).unwrap();
    n.follow(&Holder::Nobody, t);
    n.redeem(&ticket(&own), "ipad", &Holder::Nobody, |_| true, t).unwrap();
    n.follow(&Holder::Nobody, t);
    assert!(n.is_open(&id(&own)));
}

/// Pendant une session, un écran ne reste que si l'appareil qui l'a le connaît.
#[test]
fn un_ecran_reste_si_la_session_le_connait() {
    let t = Instant::now();
    let mute = Holder::Mute { name: "Un autre".into() };
    for (holder, stays) in [(held("ipad"), true), (held("mac"), true), (held("max"), false), (mute, false)] {
        let n = home(t);
        let a = n.ask(wish(What::Screen, Some("mac"), Some("ipad")), &Holder::Nobody, t).unwrap();
        n.answer(&id(&a), "ipad", Reply::Once, 1, t).unwrap();
        n.follow(&holder, t);
        let state = n.news(Some("mac"), &[], false, t)["asked"][0].clone();
        assert_eq!(state["state"] == "accepted", stays, "{holder:?} : {state}");
        assert!(stays || state["end"] == "session");
    }
}

/// Où est l'écran en plus ne regarde que l'appareil en session.
#[test]
fn la_place_de_l_ecran_ne_se_dit_qu_a_la_session() {
    let t = Instant::now();
    let n = home(t);
    let a = n.ask(wish(What::Screen, Some("ipad"), None), &held("mac"), t).unwrap();
    n.answer(&id(&a), "mac", Reply::Once, 1, t).unwrap();
    let k = ticket(&n.news(Some("ipad"), &[], false, t)["asked"][0]);
    n.redeem(&k, "ipad", &held("mac"), |_| true, t).unwrap();
    n.placed(&id(&a), 7, Place::Left);
    n.seat(&held("mac"));
    let extra = |me: &str| n.news(Some(me), &[], false, t).get("extra").cloned();
    assert_eq!((extra("mac"), extra("ipad"), extra("max")), (Some(json!({ "display": 7, "place": "left" })), None, None));
    n.seat(&Holder::Nobody);
    assert_eq!(extra("mac"), None);
}

/// Un compte ne prend pas la place d'un autre, et « Ne plus demander » reste.
#[test]
fn chaque_compte_garde_sa_place() {
    let t = Instant::now();
    let n = home(t);
    let a = n.ask(wish(What::Screen, Some("ipad"), Some("mac")), &Holder::Nobody, t).unwrap();
    n.answer(&id(&a), "mac", Reply::Never, 1, t).unwrap();
    let present = |id: &str| n.inner.lock().unwrap().devices.contains_key(id);
    for i in 0..60 {
        n.arrive(device(&format!("autre-{i}"), "max"), t + Duration::from_millis(1));
    }
    assert!(present("mac") && present("ipad"), "les appareils de Léa sont toujours là");
    for i in 0..201 {
        let now = t + Duration::from_millis(10 + i);
        let (x, y) = (format!("x{i}"), format!("y{i}"));
        n.arrive(device(&x, "max"), now);
        n.arrive(device(&y, "max"), now + Duration::from_micros(1));
        let a = n.ask(wish(What::Screen, Some(&x), Some(&y)), &Holder::Nobody, now).unwrap();
        n.answer(&id(&a), &y, Reply::Always, 1, now).unwrap();
        n.stop(&id(&a), Some(&x), false, now);
    }
    let kept = n.consents(Some("mac"));
    assert_eq!((kept.as_array().unwrap().len(), &kept[0]["never"]), (1, &json!(true)), "{kept}");
    assert!(n.consents(None).as_array().unwrap().len() < 100, "borné");
}

/// Un refus vaut pour tous les appareils d'un autre compte.
#[test]
fn un_refus_vaut_pour_le_compte() {
    let t = Instant::now();
    for (reply, wanted) in [(Reply::No, No::TooSoon), (Reply::Never, No::Never)] {
        let n = home(t);
        n.arrive(device("max-2", "max"), t);
        let a = n.ask(wish(What::Screen, Some("max"), None), &held("mac"), t).unwrap();
        n.answer(&id(&a), "mac", reply, 1, t).unwrap();
        assert_eq!(n.ask(wish(What::Screen, Some("max-2"), None), &held("mac"), t), Err(wanted));
        // Les siens ne sont pas concernés.
        assert!(n.ask(wish(What::Screen, Some("ipad"), None), &held("mac"), t).is_ok());
    }
}

/// Annulée ou restée sans réponse, une demande ne se refait pas tout de suite.
#[test]
fn une_demande_retiree_se_refait_apres_un_temps() {
    let t = Instant::now();
    let n = home(t);
    let ask = |now| n.ask(wish(What::Screen, Some("max"), None), &held("mac"), now);
    let mut shown = 0;
    for s in 0..30 {
        if let Ok(a) = ask(after(t, s)) {
            shown += 1;
            n.stop(&id(&a), Some("max"), false, after(t, s));
        }
        stay(&n, &[("mac", "lea"), ("max", "max")], after(t, s));
    }
    assert!((2..=3).contains(&shown), "{shown} demandes montrées en trente secondes");
    let n = home(t);
    n.ask(wish(What::Screen, Some("max"), None), &held("mac"), t).unwrap();
    for s in [20, 40, 60] {
        stay(&n, &[("mac", "lea"), ("max", "max")], after(t, s));
    }
    assert_eq!(n.ask(wish(What::Screen, Some("max"), None), &held("mac"), after(t, 60)), Err(No::TooSoon));
}

/// Un appareil passé au relais après son accord s'arrête avec l'accès de loin.
#[test]
fn une_demande_suit_le_chemin_de_l_appareil() {
    let t = Instant::now();
    let n = home(t);
    let a = n.ask(wish(What::Screen, Some("ipad"), None), &Holder::Nobody, t).unwrap();
    n.redeem(&ticket(&a), "ipad", &Holder::Nobody, |_| true, t).unwrap();
    let mut away = device("ipad", "lea");
    away.party.away = true;
    n.arrive(away, t);
    assert_eq!(n.cut(|p| p.away, false, t), 1);
}

// --- Une session passe d'un appareil à l'autre (docs/envoyer.md) --------------------

/// Le Mac l'envoie à l'iPad, qui accepte et l'ouvre. Rend la demande et son secret.
fn opened(n: &Near, t: Instant) -> (String, String) {
    let a = n.ask(wish(What::Session, Some("mac"), Some("ipad")), &held("mac"), t).unwrap();
    let yes = n.answer(&id(&a), "ipad", Reply::Once, 0, t).unwrap();
    let (ask, _) = n.redeem(&ticket(&yes), "ipad", &held("mac"), |_| true, t).unwrap();
    (ask.id.clone(), ask.secret().to_string())
}

fn end_of(n: &Near, who: &str, t: Instant) -> Value {
    n.news(Some(who), &ALL, false, t)["asked"][0]["end"].clone()
}

#[test]
fn la_session_passe_et_l_ancien_l_apprend() {
    let t = Instant::now();
    let n = home(t);
    let (a, secret) = opened(&n, t);
    // Max, lui, la regardait ; et l'iPad aussi, peu importe : tout ce qui tenait à l'ancienne finit.
    let took = n.take(&a, "ipad", &secret, t, |ask| (ask.session() == Some("session de mac")).then(|| "suivante".into()));
    assert_eq!(took, Ok(true));
    let mac = n.news(Some("mac"), &ALL, false, t);
    assert_eq!((mac["moved"]["near"].as_str(), mac["moved"]["to"]["name"].as_str()), (Some(a.as_str()), Some("Nom de ipad")), "{mac}");
    assert_eq!(mac["asked"][0]["state"], "passed");
    assert!(n.is_open(&a), "son regard reste jusqu'à l'image de sa connexion d'hôte");
    // Redemandé : déjà fait, sans rien refaire.
    assert_eq!(n.take(&a, "ipad", &secret, t, |_| panic!("une seule fois")), Ok(false));
    assert_eq!(n.settled("ipad", t).as_deref(), Some(a.as_str()));
    assert!(!n.is_open(&a) && end_of(&n, "mac", t) == "done");
    assert_eq!(n.take(&a, "ipad", &secret, t, |_| panic!("une seule fois")), Ok(false));
    // L'ancien rouvre une session : il n'est plus « parti ».
    n.came_back("mac");
    assert!(n.news(Some("mac"), &ALL, false, t)["moved"].is_null());
}

#[test]
fn rien_ne_prolonge_les_dix_secondes() {
    let t = Instant::now();
    let n = home(t);
    let (a, secret) = opened(&n, t);
    for s in 1..10 {
        stay(&n, &[("ipad", "lea"), ("mac", "lea")], after(t, s));
        assert_eq!(n.beat(&a, "ipad", &secret, after(t, s)), Ok(()), "{s} s");
    }
    assert_eq!(n.beat(&a, "ipad", &secret, after(t, 10)), Err(Some(End::Failed)));
    assert_eq!(n.take(&a, "ipad", &secret, after(t, 10), |_| panic!("trop tard")), Err(No::NoSession));
    // Laissé là : il faut attendre, et de plus en plus, dans les deux sens.
    let again = |from: &str, to: &str, s| n.ask(wish(if from == "mac" { What::Session } else { What::Bring }, Some(from), Some(to)), &held("mac"), after(t, s)).map(|_| ());
    assert_eq!(again("mac", "ipad", 11), Err(No::TooSoon));
    assert_eq!(again("ipad", "mac", 11), Err(No::TooSoon));
    assert_eq!(again("ipad", "mac", 16), Ok(()));
}

#[test]
fn dix_ouvertures_abandonnees() {
    let t = Instant::now();
    let n = home(t);
    let (mut now, mut waits) = (t, vec![]);
    for _ in 0..10 {
        let began = now;
        let (a, secret) = loop {
            stay(&n, &[("ipad", "lea"), ("mac", "lea")], now);
            match n.ask(wish(What::Session, Some("mac"), Some("ipad")), &held("mac"), now) {
                Ok(v) => {
                    let yes = n.answer(&id(&v), "ipad", Reply::Once, 0, now).unwrap();
                    let (ask, _) = n.redeem(&ticket(&yes), "ipad", &held("mac"), |_| true, now).unwrap();
                    break (ask.id.clone(), ask.secret().to_string());
                }
                Err(No::TooSoon) => now = after(now, 1),
                Err(e) => panic!("{e:?}"),
            }
        };
        waits.push((now - began).as_secs());
        now = after(now, 10);
        stay(&n, &[("ipad", "lea"), ("mac", "lea")], now);
        assert_eq!(n.beat(&a, "ipad", &secret, now), Err(Some(End::Failed)));
    }
    // Un « oui » n'efface pas l'attente : elle grandit, puis reste au plus haut.
    assert_eq!(waits, [0, 5, 15, 60, 300, 300, 300, 300, 300, 300]);
}

#[test]
fn seule_une_session_passee_efface_l_attente() {
    let t = Instant::now();
    let n = home(t);
    let asks = |what, from: &str, to: &str, at| n.ask(wish(what, Some(from), Some(to)), &held("mac"), at).map(|v| id(&v));
    // L'ancien annule : cela compte aussi, dans les deux sens.
    let (a, _) = opened(&n, t);
    assert!(n.stop(&a, Some("mac"), false, t).is_some());
    assert_eq!((asks(What::Session, "mac", "ipad", t), asks(What::Bring, "ipad", "mac", t)), (Err(No::TooSoon), Err(No::TooSoon)));
    // Un oui à autre chose n'y change rien.
    let now = after(t, 5);
    stay(&n, &[("ipad", "lea"), ("mac", "lea")], now);
    let screen = asks(What::Screen, "mac", "ipad", now).unwrap();
    n.answer(&screen, "ipad", Reply::Once, 0, now).unwrap();
    n.end(&screen, End::Cancelled, now);
    let (b, _) = opened(&n, now);
    n.stop(&b, Some("ipad"), false, now);
    assert_eq!(asks(What::Session, "mac", "ipad", after(now, 14)), Err(No::TooSoon), "la deuxième fois, quinze secondes");
    // « Je ne lis pas ce format », une fois ouvert : il a vu l'image, cela compte.
    let now = after(now, 15);
    stay(&n, &[("ipad", "lea"), ("mac", "lea")], now);
    let (f, _) = opened(&n, now);
    n.stop(&f, Some("ipad"), true, now);
    stay(&n, &[("ipad", "lea"), ("mac", "lea")], after(now, 59));
    assert_eq!(asks(What::Session, "mac", "ipad", after(now, 59)), Err(No::TooSoon));
    // Avant l'ouverture, non : il n'a rien vu.
    let now = after(now, 60);
    stay(&n, &[("ipad", "lea"), ("mac", "lea")], now);
    let g = asks(What::Session, "mac", "ipad", now).unwrap();
    n.answer(&g, "ipad", Reply::Once, 0, now).unwrap();
    n.stop(&g, Some("ipad"), true, now);
    let again = asks(What::Session, "mac", "ipad", now).unwrap();
    n.end(&again, End::Stopped, now);
    // La session passe pour de bon : tout repart de zéro.
    let now = after(now, 15);
    stay(&n, &[("ipad", "lea"), ("mac", "lea")], now);
    let (c, secret) = opened(&n, now);
    assert_eq!(n.take(&c, "ipad", &secret, now, |_| Some("suivante".into())), Ok(true));
    n.settled("ipad", now);
    let back = n.ask(wish(What::Bring, Some("mac"), Some("ipad")), &held("ipad"), now);
    assert!(back.is_ok(), "{back:?}");
}

#[test]
fn reprendre_ici_ne_dit_rien_avant_le_oui() {
    let t = Instant::now();
    let n = home(t);
    let bring = || Wish { stops: vec!["share", "recording"], ..wish(What::Bring, Some("max"), None) };
    let a = n.ask(bring(), &held("mac"), t).unwrap();
    let hidden = |v: &Value| (v["to"] == json!("")) && (v["to_name"] == json!("")) && v.get("stops").is_none();
    assert!(hidden(&a) && hidden(&n.news(Some("max"), &ALL, false, t)["asked"][0]), "{a}");
    assert_eq!(n.news(Some("mac"), &ALL, false, t)["ask"]["stops"], json!(["share", "recording"]), "celui qui répond, lui, le sait");
    // Refusé : toujours rien.
    n.answer(&id(&a), "mac", Reply::No, 0, t).unwrap();
    assert!(hidden(&n.news(Some("max"), &ALL, false, t)["asked"][0]));
    // Accepté : il sait d'où vient la session.
    let now = after(t, 15);
    stay(&n, &[("max", "max"), ("mac", "lea")], now);
    let a = n.ask(bring(), &held("mac"), now).unwrap();
    n.answer(&id(&a), "mac", Reply::Once, 0, now).unwrap();
    let seen = n.news(Some("max"), &ALL, false, now)["asked"].as_array().unwrap().iter().find(|v| v["id"] == a["id"]).unwrap().clone();
    assert_eq!((seen["to"].as_str(), seen["to_name"].as_str()), (Some("mac"), Some("Nom de mac")), "l'autre appareil, pas lui-même : {seen}");
    assert!(seen["ticket"].is_string() && seen["stops"].is_array(), "{seen}");
}

#[test]
fn un_seul_passage_a_la_fois() {
    let t = Instant::now();
    let n = home(t);
    n.arrive(device("tele", "lea"), t);
    let (a, _) = opened(&n, t);
    let other = |what, from: &str, to: &str| n.ask(wish(what, Some(from), Some(to)), &held("mac"), t).map(|_| ());
    assert_eq!(other(What::Session, "mac", "tele"), Err(No::Busy));
    assert_eq!(other(What::Bring, "tele", "mac"), Err(No::Busy));
    n.stop(&a, Some("mac"), false, t);
    assert_eq!(other(What::Bring, "tele", "mac"), Ok(()));
}

#[test]
fn reprendre_ici_sans_connaitre_l_autre() {
    let t = Instant::now();
    let n = home(t);
    n.seat(&held("mac"));
    // Max ne voit pas le Mac de Léa : il sait seulement qu'il peut demander.
    assert_eq!(n.news(Some("max"), &ALL, false, t)["session"], json!({ "can_ask": true }));
    let seen = n.news(Some("ipad"), &ALL, false, t)["session"].clone();
    assert_eq!((seen["name"].as_str(), &seen["gives"], &seen["live"]), (Some("Nom de mac"), &json!(false), &json!(false)), "{seen}");
    assert!(n.news(Some("mac"), &ALL, false, t)["session"].is_null(), "pas à lui-même");
    assert!(n.news(Some("ipad"), &[What::Screen], false, t)["session"].is_null(), "la fonction n'est pas proposée");
    let a = n.ask(wish(What::Bring, Some("max"), None), &held("mac"), t).unwrap();
    let asked = n.news(Some("mac"), &ALL, false, t)["ask"].clone();
    assert_eq!((asked["id"].as_str(), asked["from"]["person"].as_str()), (a["id"].as_str(), Some("Personne max")), "{asked}");
    // Personne en session : personne à qui demander.
    assert_eq!(n.ask(wish(What::Bring, Some("ipad"), None), &Holder::Nobody, t).unwrap_err(), No::Unable);
}

#[test]
fn les_mots_de_la_fin_dans_les_deux_sens() {
    let t = Instant::now();
    for (what, from, to) in [(What::Session, "mac", "ipad"), (What::Bring, "ipad", "mac")] {
        for (who, format, said) in [("mac", false, "cancelled"), ("ipad", false, "cancelled"), ("ipad", true, "format"), ("mac", true, "cancelled")] {
            let n = home(t);
            let a = n.ask(wish(what, Some(from), Some(to)), &held("mac"), t).unwrap();
            n.answer(&id(&a), to, Reply::Once, 0, t).unwrap();
            assert!(n.stop(&id(&a), Some(who), format, t).is_some());
            assert_eq!(end_of(&n, from, t), said, "{what:?}, arrêtée par {who}");
        }
    }
}

#[test]
fn une_autre_session_finit_ce_qui_tenait_a_celle_d_avant() {
    let t = Instant::now();
    let n = home(t);
    let (a, secret) = opened(&n, t);
    n.follow(&held("mac"), t);
    assert!(n.is_open(&a), "toujours la même");
    n.follow(&Holder::Known { id: "mac".into(), session: "une autre".into() }, t);
    assert_eq!(n.beat(&a, "ipad", &secret, t), Err(Some(End::Session)));
    // Et le direct d'un tiers, accordé par l'ancien, ne suit pas chez le nouveau.
    let n = home(t);
    n.arrive(device("tele", "lea"), t);
    let live = n.ask(wish(What::Live, Some("tele"), Some("mac")), &held("mac"), t).unwrap();
    let yes = n.answer(&id(&live), "mac", Reply::Once, 0, t).unwrap();
    assert!(yes["ticket"].is_null());
    let given = ticket(&n.news(Some("tele"), &ALL, false, t)["asked"][0]);
    n.redeem(&given, "tele", &held("mac"), |_| true, t).unwrap();
    assert_eq!(n.news(Some("mac"), &ALL, false, t)["watched"][0]["name"], "Nom de tele");
    let (a, secret) = opened(&n, t);
    assert_eq!(n.take(&a, "ipad", &secret, t, |_| Some("suivante".into())), Ok(true));
    assert_eq!(end_of(&n, "tele", t), "session");
}

#[test]
fn celui_qui_sert_d_ecran_ne_recoit_pas_la_session() {
    let t = Instant::now();
    let n = home(t);
    let s = n.ask(wish(What::Screen, Some("mac"), Some("ipad")), &held("mac"), t).unwrap();
    n.answer(&id(&s), "ipad", Reply::Once, 0, t).unwrap();
    assert_eq!(n.ask(wish(What::Session, Some("mac"), Some("ipad")), &held("mac"), t).unwrap_err(), No::IsDisplay("Nom de ipad".into()));
}

#[test]
fn rien_ne_change_si_la_session_ne_passe_pas() {
    let t = Instant::now();
    let n = home(t);
    let (a, secret) = opened(&n, t);
    assert_eq!(n.take(&a, "max", &secret, t, |_| panic!("pas à lui")), Err(No::Unknown));
    assert_eq!(n.take(&a, "ipad", "faux", t, |_| panic!("pas le bon secret")), Err(No::Unknown));
    assert_eq!(n.take(&a, "ipad", &secret, t, |_| None), Err(No::NoSession));
    assert!(n.is_open(&a) && n.news(Some("mac"), &ALL, false, t)["moved"].is_null());
    assert_eq!(n.take(&a, "ipad", &secret, t, |_| Some("suivante".into())), Ok(true), "elle peut encore passer");
}

/// Passée, mais l'image d'hôte ne vient pas : le regard se ferme quand même.
#[test]
fn le_regard_ne_reste_que_trois_secondes() {
    let t = Instant::now();
    let n = home(t);
    let (a, secret) = opened(&n, t);
    n.take(&a, "ipad", &secret, t, |_| Some("suivante".into())).unwrap();
    n.tick(after(t, 2));
    assert!(n.is_open(&a));
    n.tick(after(t, 3));
    assert!(!n.is_open(&a) && end_of(&n, "mac", after(t, 3)) == "done");
}

// --- L'image en direct, depuis l'accueil (docs/envoyer.md) -------------------------

/// `who` regarde la session du Mac, qui a accepté. Rend la demande et son secret.
fn watching(n: &Near, who: &str, t: Instant) -> (String, String) {
    let a = n.ask(wish(What::Live, Some(who), Some("mac")), &held("mac"), t).unwrap();
    n.answer(&id(&a), "mac", Reply::Once, 0, t).unwrap();
    let asked = n.news(Some(who), &ALL, false, t)["asked"].clone();
    let given = asked.as_array().unwrap().iter().find(|x| x["id"] == a["id"]).unwrap();
    let (ask, _) = n.redeem(&ticket(given), who, &held("mac"), |_| true, t).unwrap();
    assert!(n.sends(&ask.id));
    (ask.id.clone(), ask.secret().to_string())
}

fn eyes(n: &Near, t: Instant) -> Vec<String> {
    n.news(Some("mac"), &ALL, false, t)["watched"].as_array().unwrap().iter().map(|w| w["name"].as_str().unwrap().to_string()).collect()
}

#[test]
fn pas_d_oeil_pas_d_image() {
    let t = Instant::now();
    let n = home(t);
    // Son app ne sait pas montrer l'œil : personne ne la regarde.
    n.arrive(Arrival { eye: false, ..device("mac", "lea") }, t);
    assert_eq!(n.ask(wish(What::Live, Some("ipad"), Some("mac")), &held("mac"), t).unwrap_err(), No::Unable);
    n.arrive(device("mac", "lea"), t);
    let a = n.ask(wish(What::Live, Some("ipad"), Some("mac")), &held("mac"), t).unwrap();
    assert!(eyes(&n, t).is_empty(), "pas encore accepté");
    n.answer(&id(&a), "mac", Reply::Once, 0, t).unwrap();
    // L'œil se montre dès l'accord, avant toute image ; il ne compte que lu.
    let news = n.news(Some("mac"), &ALL, false, t);
    assert_eq!(news["watched"][0]["id"], a["id"]);
    assert!(!n.aware(&id(&a)));
    n.heard("mac", "une vieille réponse");
    assert!(!n.aware(&id(&a)));
    n.heard("mac", news["tag"].as_str().unwrap());
    assert!(n.aware(&id(&a)));
    // Se présenter de nouveau ne le fait pas oublier.
    n.arrive(device("mac", "lea"), t);
    assert!(n.aware(&id(&a)));
}

#[test]
fn l_oeil_reste_jusqu_a_la_fermeture_confirmee() {
    let t = Instant::now();
    let n = home(t);
    let (a, secret) = watching(&n, "ipad", t);
    assert_eq!((eyes(&n, t), n.beat(&a, "ipad", &secret, t)), (vec!["Nom de ipad".to_string()], Ok(())));
    // Sans signe de vie, la Station coupe d'elle-même.
    let late = after(t, 60);
    stay(&n, &[("mac", "lea"), ("ipad", "lea")], late);
    assert_eq!(n.beat(&a, "ipad", &secret, late), Err(Some(End::Gone)));
    assert_eq!((eyes(&n, late).len(), n.closing()), (1, vec![a.clone()]), "demandée, pas confirmée");
    n.closed(&[a]);
    assert!(eyes(&n, late).is_empty() && n.closing().is_empty());
    // Kyber ne répond pas : rien ne prouve que l'image est partie, l'œil reste.
    let (b, _) = watching(&n, "ipad", late);
    n.stop(&b, Some("ipad"), false, late);
    let end = after(t, 900);
    stay(&n, &[("mac", "lea"), ("ipad", "lea")], end);
    assert_eq!(eyes(&n, end).len(), 1);
    n.closed(&[b]);
    assert!(eyes(&n, end).is_empty());
}

#[test]
fn arreter_vaut_pour_toute_la_session() {
    let t = Instant::now();
    let n = home(t);
    n.arrive(device("tele", "lea"), t);
    n.seat(&held("mac"));
    assert_eq!(n.news(Some("ipad"), &ALL, false, t)["session"]["sees"], true);
    let (a, _) = watching(&n, "ipad", t);
    assert!(n.stop(&a, Some("mac"), false, t).is_some());
    n.closed(&n.closing());
    // Même avec un accord gardé.
    assert_eq!(n.ask(wish(What::Live, Some("ipad"), Some("mac")), &held("mac"), t).unwrap_err(), No::Unable);
    let seen = n.news(Some("ipad"), &ALL, false, t)["session"].clone();
    assert!(seen["sees"] == false && seen["live"] == false, "{seen}");
    // Cet appareil seulement ; et la session suivante repart de zéro.
    watching(&n, "tele", t);
    n.follow(&Holder::Known { id: "mac".into(), session: "une autre".into() }, t);
    assert_eq!(n.news(Some("ipad"), &ALL, false, t)["session"]["sees"], true);
}

/// Elle passe à l'iPad, puis revient au Mac : ce que le Mac a arrêté le reste.
#[test]
fn arreter_survit_a_un_aller_et_retour() {
    let t = Instant::now();
    let n = home(t);
    n.arrive(device("tele", "lea"), t);
    n.seat(&held("mac"));
    let (look, _) = watching(&n, "tele", t);
    n.stop(&look, Some("mac"), false, t);
    n.closed(&[look]);
    let on = |id: &str, session: &str| Holder::Known { id: id.into(), session: session.into() };
    let sees = |now| n.news(Some("tele"), &ALL, false, now)["session"]["sees"].clone();
    let passes = |from: &Holder, to: &str, next: &'static str, now| {
        let a = n.ask(wish(What::Bring, Some(to), None), from, now).unwrap();
        n.answer(&id(&a), from.id().unwrap(), Reply::Once, 0, now).unwrap();
        let asked = n.news(Some(to), &ALL, false, now)["asked"].clone();
        let given = asked.as_array().unwrap().iter().find(|x| x["id"] == a["id"]).unwrap().clone();
        let (ask, _) = n.redeem(&ticket(&given), to, from, |_| true, now).unwrap();
        assert_eq!(n.take(&ask.id, to, ask.secret(), now, |_| Some(next.into())), Ok(true));
        // La boucle peut encore tenir l'ancienne : rien ne se perd.
        n.follow(from, now);
        n.follow(&on(to, next), now);
        n.settled(to, now);
    };
    let first = held("mac");
    passes(&first, "ipad", "deux", t);
    assert_eq!(sees(t), true, "l'iPad, lui, n'a rien dit");
    passes(&on("ipad", "deux"), "mac", "trois", t);
    assert_eq!(sees(t), false, "le Mac l'avait dit");
    assert_eq!(n.ask(wish(What::Live, Some("tele"), Some("mac")), &on("mac", "trois"), t).unwrap_err(), No::Unable);
    n.follow(&on("mac", "une autre"), t);
    assert_eq!(sees(t), true, "une autre session repart de zéro");
}

/// L'app regardée se ferme, se verrouille, ou revient sans savoir montrer l'œil.
#[test]
fn l_image_s_arrete_quand_l_oeil_ne_se_montre_plus() {
    let t = Instant::now();
    let n = home(t);
    let (a, secret) = watching(&n, "ipad", t);
    n.depart("mac", t);
    assert_eq!(n.beat(&a, "ipad", &secret, t), Err(Some(End::Gone)));
    n.closed(&[a]);
    n.arrive(device("mac", "lea"), t);
    let (b, secret) = watching(&n, "ipad", t);
    n.arrive(Arrival { eye: false, ..device("mac", "lea") }, t);
    assert!(!n.is_open(&b));
    assert_eq!(n.beat(&b, "ipad", &secret, t), Err(Some(End::Gone)));
}

#[test]
fn jamais_par_le_relais_ni_en_hdr() {
    let t = Instant::now();
    let n = home(t);
    n.seat(&held("mac"));
    let far = || { let mut d = device("ipad", "lea"); d.party.away = true; d };
    let asks = || n.ask(wish(What::Live, Some("ipad"), Some("mac")), &held("mac"), t).map(|_| ());
    let sees = || n.news(Some("ipad"), &ALL, false, t)["session"]["sees"].clone();
    n.arrive(far(), t);
    assert_eq!((asks(), sees()), (Err(No::Unable), json!(false)));
    // Parti de chez lui pendant qu'il regardait.
    n.arrive(device("ipad", "lea"), t);
    let (a, _) = watching(&n, "ipad", t);
    n.arrive(far(), t);
    assert!(!n.is_open(&a));
    n.closed(&[a]);
    // La session passe en HDR.
    n.arrive(device("ipad", "lea"), t);
    let (b, secret) = watching(&n, "ipad", t);
    n.watchable(false, t);
    assert_eq!(n.beat(&b, "ipad", &secret, t), Err(Some(End::Stopped)));
    n.closed(&[b]);
    assert_eq!((asks(), sees()), (Err(No::Unable), json!(false)));
    n.watchable(true, t);
    assert_eq!((asks(), sees()), (Ok(()), json!(true)));
}

/// L'œil dit vrai : rien quand aucune image n'est partie ; et qui prend la
/// session voit encore ce que Kyber n'a pas fermé.
#[test]
fn l_oeil_dit_vrai() {
    let t = Instant::now();
    let n = home(t);
    n.arrive(device("tele", "lea"), t);
    let a = n.ask(wish(What::Live, Some("tele"), Some("mac")), &held("mac"), t).unwrap();
    n.answer(&id(&a), "mac", Reply::Once, 0, t).unwrap();
    let given = n.news(Some("tele"), &ALL, false, t)["asked"][0].clone();
    n.redeem(&ticket(&given), "tele", &held("mac"), |_| true, t).unwrap();
    n.end(&id(&a), End::Failed, t);
    assert!(eyes(&n, t).is_empty() && n.closing().is_empty(), "rien n'est parti");
    assert!(!n.sends(&id(&a)), "et rien ne partira");
    let (look, _) = watching(&n, "tele", t);
    let (b, secret) = opened(&n, t);
    assert_eq!(n.take(&b, "ipad", &secret, t, |_| Some("suivante".into())), Ok(true));
    let seen = n.news(Some("ipad"), &ALL, false, t)["watched"].clone();
    assert!(seen.as_array().unwrap().iter().any(|w| w["id"] == look.as_str()), "{seen}");
    n.closed(&[look]);
    assert_eq!(n.news(Some("ipad"), &ALL, false, t)["watched"], json!([]));
}

#[test]
fn ne_plus_demander_arrete_le_regard_ouvert() {
    let t = Instant::now();
    let n = home(t);
    let (look, _) = watching(&n, "ipad", t);
    let a = n.ask(wish(What::Bring, Some("ipad"), None), &held("mac"), t).unwrap();
    n.answer(&id(&a), "mac", Reply::Never, 0, t).unwrap();
    assert!(!n.is_open(&look));
}

/// « Voir en direct » ne s'adresse qu'à un appareil que l'on voit, et ne dit rien de plus.
#[test]
fn regarder_ne_revele_personne() {
    let t = Instant::now();
    let n = home(t);
    n.seat(&held("mac"));
    assert_eq!(n.ask(wish(What::Live, Some("max"), Some("mac")), &held("mac"), t).unwrap_err(), No::NotThere);
    let a = n.ask(wish(What::Live, Some("ipad"), Some("mac")), &held("mac"), t).unwrap();
    assert_eq!((a["to"].as_str(), a["to_name"].as_str()), (Some(""), Some("")));
}

#[test]
fn deux_regards_au_plus_et_un_seul_par_appareil() {
    let t = Instant::now();
    let n = home(t);
    for id in ["tele", "phone"] {
        n.arrive(device(id, "lea"), t);
    }
    watching(&n, "ipad", t);
    let asks = |who: &str| n.ask(wish(What::Live, Some(who), Some("mac")), &held("mac"), t).map(|_| ());
    assert_eq!(asks("ipad"), Err(No::Busy));
    watching(&n, "tele", t);
    assert_eq!(asks("phone"), Err(No::Busy));
    // Regarder n'occupe pas : la session peut y aller.
    let list = n.news(Some("mac"), &ALL, true, t)["devices"].clone();
    assert!(list.as_array().unwrap().iter().all(|d| d["busy"] == false), "{list}");
}

/// « Reprendre ici » pendant qu'on regarde : la session passe, et tous les regards finissent.
#[test]
fn un_passage_termine_tous_les_regards() {
    let t = Instant::now();
    let n = home(t);
    n.arrive(device("tele", "lea"), t);
    let looks = [watching(&n, "ipad", t).0, watching(&n, "tele", t).0];
    let a = n.ask(wish(What::Bring, Some("ipad"), None), &held("mac"), t).unwrap();
    n.answer(&id(&a), "mac", Reply::Once, 0, t).unwrap();
    let asked = n.news(Some("ipad"), &ALL, false, t)["asked"].clone();
    let given = asked.as_array().unwrap().iter().find(|x| x["id"] == a["id"]).unwrap();
    let (ask, _) = n.redeem(&ticket(given), "ipad", &held("mac"), |_| true, t).unwrap();
    assert!(looks.iter().all(|l| n.is_open(l)), "pas avant qu'elle passe");
    assert_eq!(n.take(&ask.id, "ipad", ask.secret(), t, |_| Some("suivante".into())), Ok(true));
    assert!(looks.iter().all(|l| !n.is_open(l)));
}
