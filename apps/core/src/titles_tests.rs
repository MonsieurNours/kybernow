use super::*;
use crate::console::tests::fake_admin_replies;

const NB: char = '\u{a0}';

fn wire() -> Value {
    json!({
        "version": "v1", "show": true, "reading": false, "can_launch": true, "can_change": true, "resume": "steam-101",
        "titles": [
            { "id": "steam-101", "name": "Valrouge", "kind": "game", "source": "steam", "image": format!("{}.jpg", "a1".repeat(16)), "favourite": false, "opened": { "at": 1_766_900_000u64, "seconds": 4800 } },
            { "id": "epic-Potager", "name": "Potager & Cie", "kind": "game", "source": "epic", "image": null, "favourite": true, "opened": null },
            { "id": "steam-102", "name": "Épée d’Été", "kind": "game", "source": "steam", "favourite": false },
            { "id": "app-1", "name": "Navigateur", "kind": "app", "source": "app", "favourite": false }
        ]
    })
}

fn ids(list: &[&Title]) -> Vec<String> {
    list.iter().map(|t| t.id.clone()).collect()
}

fn temp() -> PathBuf {
    let mut r = [0u8; 8];
    getrandom::getrandom(&mut r).unwrap();
    std::env::temp_dir().join(format!("kn-coeur-titres-{}", u64::from_ne_bytes(r)))
}

fn info(v: Value) -> Info {
    serde_json::from_value(json!({ "titles": v })).unwrap()
}

#[test]
fn une_station_d_avant_ne_montre_pas_de_rangee() {
    let old: Info = serde_json::from_value(json!({ "station": { "version": "0.13.5" } })).unwrap();
    assert_eq!(old.titles, None);
    // `null` (un invité), ou une forme qu'on ne connaît pas : rien non plus, et `info` se lit.
    assert_eq!(info(Value::Null).titles, None);
    assert_eq!(info(json!("bientôt")).titles, None);
    assert_eq!(info(json!({ "show": true, "version": "v1", "plus": 1 })).titles, Some(TitlesInfo { show: true, version: "v1".into() }));
    assert_eq!(shelf(None, 6), Shelf::Hidden);
}

#[test]
fn la_rangee_dans_l_ordre_de_l_accueil() {
    let t = Titles::read(&wire());
    let Shelf::Ready { resume, others } = shelf(Some(&t), 2) else { panic!() };
    assert_eq!((resume.unwrap().id.as_str(), ids(&others)), ("steam-101", vec!["epic-Potager".into(), "steam-102".into()]));
    // Jamais rien ouvert : pas de « Reprendre ».
    let mut v = wire();
    v["resume"] = Value::Null;
    let t = Titles::read(&v);
    assert!(matches!(shelf(Some(&t), 9), Shelf::Ready { resume: None, others } if others.len() == 4));
    // Coupés, en lecture, ou aucun.
    let of = |show: bool, reading: bool, can_change: bool| Titles { show, reading, can_change, ..Default::default() };
    assert_eq!(shelf(Some(&Titles { show: false, ..t.clone() }), 9), Shelf::Hidden);
    assert_eq!((shelf(Some(&of(true, true, false)), 9), shelf(Some(&of(true, false, true)), 9), shelf(Some(&of(true, false, false)), 9)), (Shelf::Reading, Shelf::Empty, Shelf::Hidden));
    assert_eq!((t.heading(Lang::Fr).as_str(), t.heading(Lang::En).as_str()), ("Jeux et apps", "Games and apps"));
    let apps = Titles { titles: t.titles.iter().filter(|t| !t.game).cloned().collect(), ..t };
    assert_eq!((apps.heading(Lang::Fr).as_str(), apps.sources().len()), ("Apps", 0));
}

#[test]
fn une_reponse_abimee_ou_plus_recente() {
    let v = json!({ "show": true, "titles": [
        { "id": "xbox-1", "name": "Une autre boutique", "kind": "film", "source": "xbox", "image": "../../etc/passwd", "opened": "hier" },
        { "id": "", "name": "Sans identifiant" }, { "id": "a-1", "name": " " }, { "id": "a b", "name": "Espace" }, 5, null,
        { "id": "a-2", "name": "Un\u{7} nom\n" }, { "id": "a-2", "name": "Doublon" }
    ] });
    let t = Titles::read(&v);
    assert_eq!(t.titles.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Une autre boutique", "Un nom"]);
    assert_eq!((t.titles[0].source, t.titles[0].game, &t.titles[0].image, t.titles[0].opened), (Source::App, false, &None, None));
    let many: Vec<Value> = (0..3000).map(|i| json!({ "id": format!("a-{i}"), "name": "X" })).collect();
    assert_eq!(Titles::read(&json!({ "titles": many })).titles.len(), MAX_TITLES);
    assert_eq!(Titles::read(&Value::Null), Titles::default());
}

#[test]
fn tout_voir_cherche_sans_accents() {
    let t = Titles::read(&wire());
    let find = |q: &str, s| ids(&t.search(q, s, Lang::Fr));
    assert_eq!(find("epee D'ete", None), ["steam-102"]);
    assert_eq!(find("  STEAM ", None), ["steam-101", "steam-102"]);
    assert_eq!(find("", Some(Source::Epic)), ["epic-Potager"]);
    assert_eq!(find("valrouge", Some(Source::Epic)), Vec::<String>::new());
    assert_eq!(find("", None).len(), 4);
    assert_eq!(t.sources(), [Source::Steam, Source::Epic, Source::App]);
    assert_eq!(Source::Ubisoft.text(Lang::Fr), "Ubisoft Connect");
}

#[test]
fn la_derniere_partie_en_toutes_lettres() {
    // Lundi 28 décembre 2026, 20 h, à Paris.
    let now = 1_798_484_400;
    let ago = |hours: u64, seconds| opened_text(Some(Opened { at: now - hours * 3600, seconds }), now, 3600, Lang::Fr);
    assert_eq!(ago(1, Some(4800)), format!("Ce soir, 1{NB}h{NB}20"));
    assert_eq!(ago(10, Some(7200)), format!("Ce matin, 2{NB}h"));
    assert_eq!(ago(4, None), "Cet après-midi");
    assert_eq!(ago(24, Some(3900)), format!("Hier, 1{NB}h{NB}05"));
    assert_eq!(ago(48, Some(20)), "Samedi, moins d’une minute");
    assert_eq!(ago(24 * 6, Some(2700)), format!("Mardi, 45{NB}min"));
    assert_eq!(ago(24 * 8, None), "La semaine dernière");
    assert_eq!(ago(24 * 21, None), "Il y a 3 semaines");
    assert_eq!(ago(24 * 70, None), "Il y a 2 mois");
    assert_eq!(opened_text(None, now, 3600, Lang::Fr), "Pas encore ouvert d’ici");
    // 23 h 30 hier à Paris : hier, pas aujourd'hui comme en temps universel.
    assert_eq!(opened_text(Some(Opened { at: now - 20 * 3600 - 1800, seconds: None }), now, 3600, Lang::En), "Yesterday");
    assert_eq!(opened_text(Some(Opened { at: now - 24 * 3600, seconds: Some(3900) }), now, 3600, Lang::En), format!("Yesterday, 1{NB}h{NB}5{NB}min"));
    // Une horloge en avance sur l'autre ne donne pas un jour à venir.
    assert_eq!(opened_text(Some(Opened { at: now + 90_000, seconds: None }), now, 0, Lang::En), "This evening");
}

#[test]
fn chaque_etat_a_son_texte() {
    for lang in [Lang::Fr, Lang::En] {
        for state in State::ALL {
            for launcher in [None, Some("Steam".to_string())] {
                let text = Progress { state, launcher: launcher.clone() }.text("Valrouge", "PC du bureau", lang);
                assert_eq!(text.is_empty(), state == State::Open, "{state:?}");
                assert!(!text.contains('{') && !text.starts_with("titles."), "{state:?} {launcher:?} : {text}");
                assert!(text.is_empty() || text.contains("Valrouge"), "{text}");
            }
        }
    }
    let p = Progress { state: State::Launcher, launcher: Some("Steam".into()) };
    assert_eq!(p.text("Valrouge", "PC", Lang::Fr), "Steam s’ouvre, puis Valrouge.");
    assert!(State::Gone.is_problem() && !State::Gone.is_waiting() && State::Locked.is_waiting() && !State::Front.is_problem());
}

#[test]
fn un_etat_inconnu_n_est_pas_dit() {
    let of = |v: Value| serde_json::from_value::<crate::console::HeartbeatReply>(json!({ "title": v })).unwrap().title;
    assert_eq!(of(json!({ "id": "steam-1", "state": "front", "launcher": null })), Some(Progress { state: State::Front, launcher: None }));
    assert_eq!((of(json!({ "state": "téléportation" })), of(Value::Null), of(json!(3))), (None, None, None));
}

#[test]
fn la_jaquette_dessinee() {
    let i = |n: &str| drawn(n).initials;
    assert_eq!([i("Valrouge"), i("Col de Minuit"), i("La Veilleuse"), i("Profondeur 300"), i("Potager & Cie"), i("élan"), i("7"), i("…")], ["V", "CM", "V", "P3", "PC", "É", "7", "…"]);
    assert_eq!(drawn("Épée").tint, drawn("epee").tint);
    let tints: std::collections::BTreeSet<u8> = (0..60).map(|i| drawn(&format!("Jeu {i}")).tint).collect();
    assert!(tints.len() == 8 && tints.iter().all(|t| *t < 8), "{tints:?}");
}

const JPEG: &[u8] = &[0xff, 0xd8, 0xff, 0xe0, 1, 2, 3];

fn ok(v: &Value) -> (u16, Vec<u8>) {
    (200, v.to_string().into_bytes())
}

#[test]
fn la_copie_de_l_appareil_suit_l_ordinateur() {
    let root = temp();
    let store = Store::new(&root);
    let mut second = wire();
    second["version"] = json!("v2");
    second["titles"].as_array_mut().unwrap().remove(0);
    second["resume"] = Value::Null;
    let (port, seen) = fake_admin_replies(vec![ok(&wire()), (200, JPEG.to_vec()), ok(&second)]);
    let c = Console::new("127.0.0.1", port, "mac", "secret", None);
    let go = || true;
    let v1 = info(json!({ "show": true, "version": "v1" }));
    assert_eq!(store.load("pc"), None);
    assert_eq!(store.sync(&c, "pc", &v1, &go).unwrap(), Synced::Changed);
    let image = format!("{}.jpg", "a1".repeat(16));
    assert_eq!(std::fs::read(store.image("pc", &image).unwrap()).unwrap(), JPEG);
    assert_eq!(store.load("pc").unwrap(), Titles::read(&wire()));
    // La même version : aucun appel de plus.
    assert_eq!(store.sync(&c, "pc", &v1, &go).unwrap(), Synced::Same);
    assert_eq!(seen.lock().unwrap().len(), 2);
    // Un jeu parti emporte son image.
    assert_eq!(store.sync(&c, "pc", &info(json!({ "show": true, "version": "v2" })), &go).unwrap(), Synced::Changed);
    assert_eq!(store.image("pc", &image), None);
    assert_eq!(seen.lock().unwrap().iter().map(|(l, _)| l.clone()).collect::<Vec<_>>(), [
        "GET /api/titles HTTP/1.1".to_string(),
        format!("GET /api/titles/image/{image} HTTP/1.1"),
        "GET /api/titles HTTP/1.1".to_string(),
    ]);
    // Une Station revenue en arrière, ou des titres coupés : tout part.
    let old: Info = serde_json::from_value(json!({})).unwrap();
    assert_eq!(store.sync(&c, "pc", &old, &go).unwrap(), Synced::Gone);
    assert_eq!((store.load("pc"), std::fs::read_dir(&root).unwrap().count()), (None, 0));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn inchangee_refusee_ou_interrompue() {
    let root = temp();
    let store = Store::new(&root);
    let html = b"<!doctype html>".to_vec();
    let (port, seen) = fake_admin_replies(vec![ok(&wire()), (304, vec![]), (200, html), (403, b"{}".to_vec())]);
    let c = Console::new("127.0.0.1", port, "mac", "secret", None);
    let v1 = info(json!({ "show": true, "version": "v1" }));
    // Pendant une session : rien n'est demandé.
    assert_eq!(store.sync(&c, "pc", &v1, &|| false).unwrap(), Synced::Same);
    assert!(seen.lock().unwrap().is_empty());
    // Une session s'ouvre après la liste : les images attendront.
    let left = std::cell::Cell::new(1);
    assert_eq!(store.sync(&c, "pc", &v1, &|| left.replace(0) > 0).unwrap(), Synced::Changed);
    assert!(store.image("pc", &format!("{}.jpg", "a1".repeat(16))).is_none());
    assert_eq!(c.titles(Some("v1")).unwrap(), None);
    // Une page au lieu d'une image n'est pas gardée.
    assert!(c.title_image(&format!("{}.jpg", "a1".repeat(16))).is_err());
    assert!(c.title_image("../../api/lend").is_err(), "aucun appel");
    // Le droit retiré : effacée.
    assert_eq!(store.sync(&c, "pc", &info(json!({ "show": true, "version": "v9" })), &|| true).unwrap(), Synced::Gone);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn les_favoris_de_l_ordinateur_ou_de_l_appareil() {
    let root = temp();
    let store = Store::new(&root);
    let offline = Console::new("127.0.0.1", 1, "mac", "secret", None);
    // Un simple appareil ajouté : chez lui, sans rien demander à la Station.
    let mut v = wire();
    v["can_change"] = json!(false);
    store.save("pc", &Titles::read(&v));
    let t = store.set_favourite(&offline, "pc", "app-1", true).unwrap().unwrap();
    assert_eq!(ids(&t.titles.iter().collect::<Vec<_>>()), ["steam-101", "epic-Potager", "app-1", "steam-102"]);
    let t = store.set_favourite(&offline, "pc", "epic-Potager", false).unwrap().unwrap();
    assert_eq!(ids(&t.titles.iter().filter(|t| t.favourite).collect::<Vec<_>>()), ["app-1"]);
    // Ils restent quand la liste est relue.
    store.save("pc", &Titles::read(&v));
    assert!(store.load("pc").unwrap().find("app-1").unwrap().favourite);
    // De confiance : sur l'ordinateur ; injoignable, rien ne change.
    store.save("mac", &Titles::read(&wire()));
    assert!(store.set_favourite(&offline, "mac", "app-1", true).is_err());
    assert!(!store.load("mac").unwrap().find("app-1").unwrap().favourite);
    let (port, seen) = fake_admin_replies(vec![ok(&wire())]);
    let c = Console::new("127.0.0.1", port, "mac", "secret", None);
    assert!(store.set_favourite(&c, "mac", "app-1", true).unwrap().unwrap().find("app-1").unwrap().favourite);
    assert_eq!(seen.lock().unwrap()[0].0, "PUT /api/computer/titles/app-1 HTTP/1.1\n{\"favourite\":true}");
    // Un ordinateur retiré de l'app, ou oublié entre-temps.
    store.forget("mac");
    assert!(store.load("mac").is_none() && store.load("pc").is_some());
    store.keep_only(&["un autre"]);
    assert!(store.load("pc").is_none());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn ce_que_lisent_les_ponts() {
    let root = temp();
    let store = Store::new(&root);
    assert_eq!(view_json(&store, "pc", 0, 0, Lang::Fr)["shelf"], "hidden");
    store.save("pc", &Titles::read(&wire()));
    let v = view_json(&store, "pc", 1_766_990_000, 0, Lang::Fr);
    assert_eq!((&v["shelf"], &v["heading"], &v["resume"], v["sources"].as_array().unwrap().len()), (&json!("ready"), &json!("Jeux et apps"), &json!("steam-101"), 3));
    let first = &v["titles"][0];
    assert_eq!((&first["when"], &first["drawn"]["initials"], &first["path"]), (&json!(format!("Hier, 1{NB}h{NB}20")), &json!("V"), &Value::Null));
    // Le point d'entrée des ponts, sur le même dossier.
    crate::i18n::set_current(Lang::Fr);
    let call = |c: Option<&Console>, v: Value| serde_json::from_str::<Value>(&call_json(c, &v.to_string())).unwrap();
    assert_eq!(call(None, json!({ "call": "view", "computer": "pc" }))["code"], 1, "avant `open`");
    assert_eq!(call(None, json!({ "call": "open", "root": root })), json!({ "code": 0, "value": null }));
    assert_eq!(call(None, json!({ "call": "view", "computer": "pc" }))["value"]["titles"].as_array().unwrap().len(), 4);
    assert_eq!(call(None, json!({ "call": "search", "computer": "pc", "query": "potager" }))["value"], json!(["epic-Potager"]));
    let said = call(None, json!({ "call": "text", "progress": Progress { state: State::Gone, launcher: None }.to_json(), "title": "Valrouge", "computer": "PC" }));
    assert_eq!(said["value"], json!({ "text": "Valrouge n’est plus installé sur PC.", "problem": true, "waiting": false }));
    let (port, seen) = fake_admin_replies(vec![ok(&json!({ "guests": "home", "titles": [{ "id": "a-1", "name": "X", "shown": false }] })), (403, br#"{"error":"non","code":"not_trusted"}"#.to_vec()), ok(&wire()), (200, JPEG.to_vec())]);
    let c = Console::new("127.0.0.1", port, "mac", "secret", None);
    let set = call(Some(&c), json!({ "call": "settings", "guests": "home" }));
    assert_eq!((&set["value"]["guests"], &set["value"]["shown"]), (&json!("home"), &json!(0)));
    let refused = call(Some(&c), json!({ "call": "settings", "id": "a-1", "favourite": true }));
    assert_eq!((&refused["kind"], &refused["error"]), (&json!("not_trusted"), &json!("non")));
    let guest = call(Some(&c), json!({ "call": "guest", "guest": "g1", "secret": "s" }));
    assert_eq!(guest["value"]["titles"][0]["data"], "/9j/4AECAw==");
    assert_eq!(seen.lock().unwrap()[1].0, "PUT /api/computer/titles/a-1 HTTP/1.1\n{\"favourite\":true}");
    for bad in [json!({ "call": "settings" }), json!({ "call": "autre" }), json!({ "call": "view" }), json!(null)] {
        assert_eq!(call(None, bad.clone())["code"], 1, "{bad}");
    }
    call(None, json!({ "call": "forget", "computer": "pc" }));
    assert_eq!(call(None, json!({ "call": "view", "computer": "pc" }))["value"]["shelf"], "hidden");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn les_reglages() {
    let s = TitlesSettings::read(&json!({ "show": true, "guests": "favourites", "titles": [{ "id": "a-1", "name": "X", "shown": false }, { "id": "a-2", "name": "Y", "shown": true }] }));
    assert_eq!((s.guests, s.shown(), s.list.titles.len(), s.list.can_change), (Guests::Favourites, 1, 2, true));
    assert_eq!(Guests::parse("tout le monde"), Guests::None);
}

/// L'hôte coupe les titres, puis les rallume : les favoris d'ici reviennent.
#[test]
fn des_favoris_gardes_quand_les_titres_sont_coupes() {
    let root = temp();
    let store = Store::new(&root);
    let mut v = wire();
    v["can_change"] = json!(false);
    let (port, _) = fake_admin_replies(vec![ok(&v)]);
    let c = Console::new("127.0.0.1", port, "mac", "secret", None);
    store.save("pc", &Titles::read(&v));
    write(&store.dir("pc").join(format!("{}.jpg", "a1".repeat(16))), JPEG);
    store.set_favourite(&c, "pc", "app-1", true).unwrap();
    let off = info(json!({ "show": false, "version": "x" }));
    assert_eq!(store.sync(&c, "pc", &off, &|| true).unwrap(), Synced::Gone);
    assert_eq!(store.sync(&c, "pc", &off, &|| true).unwrap(), Synced::Same);
    // Ni liste ni image ; seulement les favoris.
    assert_eq!(std::fs::read_dir(store.dir("pc")).unwrap().flatten().map(|e| e.file_name()).collect::<Vec<_>>(), [FAVOURITES]);
    assert_eq!(store.load("pc"), None);
    let left = std::cell::Cell::new(1);
    store.sync(&c, "pc", &info(json!({ "show": true, "version": "v1" })), &|| left.replace(0) > 0).unwrap();
    assert!(store.load("pc").unwrap().find("app-1").unwrap().favourite);
    store.forget("pc");
    assert!(!store.dir("pc").exists());
    let _ = std::fs::remove_dir_all(root);
}

/// Un ordinateur lent ne bloque ni l'accueil ni l'oubli, et sa réponse tardive
/// ne fait rien revenir : retiré de l'app ([`Store::forget`]) ou absent de sa
/// liste ([`Store::keep_only`]).
#[test]
fn aucun_verrou_pendant_le_reseau() {
    for forget in [true, false] {
        let root = temp();
        let store = std::sync::Arc::new(Store::new(&root));
        let mut second = wire();
        second["version"] = json!("v2");
        let (port, _) = fake_admin_replies(vec![ok(&second)]);
        // Un relais devant la Station, qui ne transmet qu'au signal.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let front = listener.local_addr().unwrap().port();
        let (go, wait) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            let Ok((a, _)) = listener.accept() else { return };
            let _ = wait.recv_timeout(Duration::from_secs(10));
            let b = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            let (mut a2, mut b2) = (a.try_clone().unwrap(), b.try_clone().unwrap());
            std::thread::spawn(move || std::io::copy(&mut a2, &mut b2));
            let (mut a, mut b) = (a, b);
            let _ = std::io::copy(&mut b, &mut a);
        });
        store.save("lent", &Titles::read(&wire()));
        store.save("autre", &Titles { can_change: false, ..Titles::read(&wire()) });
        let syncing = {
            let store = store.clone();
            std::thread::spawn(move || {
                let c = Console::new("127.0.0.1", front, "mac", "secret", None);
                store.sync(&c, "lent", &info(json!({ "show": true, "version": "v2" })), &|| true)
            })
        };
        let at = std::time::Instant::now();
        while !store.lock().syncing.contains("lent") {
            assert!(at.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
        let offline = Console::new("127.0.0.1", 1, "mac", "secret", None);
        let at = std::time::Instant::now();
        // Une seule mise à jour de cet ordinateur ; les autres gestes passent.
        assert_eq!(store.sync(&offline, "lent", &info(json!({ "show": true, "version": "v2" })), &|| true).unwrap(), Synced::Same);
        assert!(store.set_favourite(&offline, "autre", "app-1", true).unwrap().unwrap().find("app-1").unwrap().favourite);
        if forget { store.forget("lent") } else { store.keep_only(&["autre"]) }
        assert!(at.elapsed() < Duration::from_secs(1), "{:?}", at.elapsed());
        go.send(()).unwrap();
        // La réponse arrive bien, et n'est pas gardée.
        assert_eq!(syncing.join().unwrap().unwrap(), Synced::Same, "{forget}");
        assert_eq!((store.load("lent"), store.lock().syncing.len()), (None, 0));
        assert!(store.load("autre").is_some() && !store.dir("lent").exists());
        let _ = std::fs::remove_dir_all(root);
    }
}

#[test]
fn la_pause_des_ponts() {
    let v: Value = serde_json::from_str(&call_json(None, r#"{"call":"pause","on":true}"#)).unwrap();
    assert_eq!((v["code"].as_i64(), free()), (Some(0), false));
    call_json(None, r#"{"call":"pause","on":false}"#);
    assert!(!PAUSED.load(Ordering::SeqCst));
    // Une session du cœur suffit à les retenir.
    let playing = in_session();
    assert!(!free());
    drop(playing);
}

/// Une liste d'un prêt porte ses icônes.
#[test]
fn une_longue_liste_de_pret() {
    let titles: Vec<Value> = (0..60).map(|i| json!({ "id": format!("a-{i}"), "name": format!("App {i}"), "kind": "app", "source": "app", "data": "A".repeat(80 * 1024) })).collect();
    let (port, _) = fake_admin_replies(vec![ok(&json!({ "show": true, "titles": titles }))]);
    let c = Console::new("127.0.0.1", port, "mac", "secret", None);
    let t = c.lend_titles("lea", "x").unwrap();
    assert!(t.titles.len() == 60 && t.titles.iter().all(|t| t.data.is_some()));
}

#[test]
fn ce_que_la_liste_ne_montre_pas() {
    let of = |cut: u64, left_out: u64| TitlesSettings::read(&json!({ "show": true, "guests": "none", "cut": cut, "left_out": left_out, "titles": [] }));
    assert!(of(0, 0).notes(Lang::Fr).is_empty());
    assert!(of(1, 0).notes(Lang::Fr)[0].starts_with("Un autre titre"));
    let both = of(812, 1).notes(Lang::En);
    // L'accueil le dit aussi, pas à un invité (la Station lui donne zéro).
    let mut v = wire();
    assert_eq!(Titles::read(&v).note(Lang::Fr), None);
    v["cut"] = json!(3);
    let t = Titles::read(&v);
    assert!(t.note(Lang::Fr).unwrap().starts_with("3 autres titres"));
    assert_eq!(Titles::read(&t.to_wire()).cut, 3, "gardé sur l'appareil");
    assert!(both.len() == 2 && both[0].starts_with("812 more titles") && both[1].contains("external drive"));
}

/// Un titre choisi pendant une session.
#[test]
fn ouvrir_un_titre_pendant_la_session() {
    let (port, seen) = fake_admin_replies(vec![ok(&json!({ "title": { "id": "steam-101", "state": "starting", "launcher": null } })), (404, b"{}".to_vec()), (409, b"{}".to_vec())]);
    let c = Console::new("127.0.0.1", port, "mac", "secret", None);
    let ask = || c.open_title("steam-101", "id-mac").unwrap().unwrap().state;
    assert_eq!((ask(), ask(), ask()), (State::Starting, State::Unknown, State::Unknown));
    assert_eq!(seen.lock().unwrap()[0].0, "POST /api/titles/steam-101/open HTTP/1.1\n{\"device_id\":\"id-mac\"}");
}

/// Les mêmes teintes partout : la documentation, et les apps qui les portent
/// dans leur feuille de style ou leur dessin.
#[test]
fn les_teintes_sont_les_memes_partout() {
    let read = |p: &str| std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(p)).unwrap_or_else(|e| panic!("{p} : {e}")).to_lowercase();
    let all = |f: &dyn Fn(&str, &str) -> String, by: &str| TINTS.iter().map(|(a, b)| f(a, b)).collect::<Vec<_>>().join(by).to_lowercase();
    for p in ["docs/link-ui.md", "docs/link-ui.en.md"] {
        assert!(read(p).contains(&all(&|a, b| format!("`{a}`→`{b}`"), ", ")), "{p}");
    }
    let swift: String = read("apps/macos/KyberNow/Cristal/TitleRow.swift").split_whitespace().collect();
    assert!(swift.contains(&all(&|a, b| format!("({},{})", a.replace('#', "0x"), b.replace('#', "0x")), ",")), "TitleRow.swift");
    let css = read("apps/ui-common/styles/app.css");
    for (i, (a, b)) in TINTS.iter().enumerate() {
        assert!(css.contains(&format!(".jq-i.t{i}{{background:linear-gradient(135deg,{a},{b})}}").to_lowercase()), "app.css t{i}");
    }
}
