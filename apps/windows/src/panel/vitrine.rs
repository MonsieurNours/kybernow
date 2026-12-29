//! Les états des maquettes, pour le banc (tests/maquettes) : ce que le vrai code en fait, panneau et menu. Écrit
//! seulement quand on le demande : `KN_PANNEAU=<fichier> cargo test -p kybernow-windows panneau_des_maquettes`, puis
//! `BANC_PANNEAU=<fichier> node banc.mjs essaie windows barre.win.link.*`.

use kybernow_core::i18n::{Catalog, Lang};
use serde_json::{Map, Value, json};

use super::{Confirm, view, words};
use crate::menu::{self, Account, Borrow, Cmd, Computer, Item, Lent, Recent, Session, State, Station};

static APP: Catalog = Catalog::new(include_str!("../i18n/fr.json"), include_str!("../i18n/en.json"));

fn text(lang: Lang) -> impl Fn(&str, &[(&str, &str)]) -> String {
    move |key, params| if menu::screen_key(key) { crate::screens::text(lang, key, params) } else { crate::text::fill(&APP.tr(lang, key, &[]), params, lang == Lang::Fr) }
}

fn states(fr: bool) -> Vec<(&'static str, State, Option<Confirm>, &'static str)> {
    let w = |a: &str, b: &str| if fr { a.to_string() } else { b.to_string() };
    let image = |n: &str| Some(format!("/maquette/v-{n}.webp"));
    let station = || Some(Station { busy: None, update: Some("0.91".into()) });
    let pc = Computer { id: "pc".into(), name: w("PC du bureau", "Study PC"), online: Some(true), profile: "jeu".into(), station: station(), picture: image("jeu"), ..Default::default() };
    let mac = Computer { id: "mac".into(), name: w("Mac de l’atelier", "Workshop Mac"), online: Some(true), profile: "jeu".into(), station: station(), picture: image("pro"), ..Default::default() };
    let attic = Computer { id: "grenier".into(), name: w("PC du grenier", "Loft PC"), online: Some(false), can_wake: true, profile: "jeu".into(), picture: image("jeu2"), ..Default::default() };
    let recent = |c: &Computer, id: &str, name: String| Recent { computer: c.id.clone(), on: c.name.clone(), title: id.into(), name, image: Some(format!("/_vitrine/jaquette-{id}.png")), ..Default::default() };
    let rest = State {
        computers: vec![pc.clone(), mac.clone(), attic.clone()],
        accounts: vec![Account { key: "camille".into(), name: "Camille".into() }],
        shortcuts: w("Raccourcis", "Shortcuts"),
        recents: vec![recent(&pc, "valrouge", "Valrouge".into()), recent(&mac, "maquette", w("Maquette 3D", "3D model")), recent(&pc, "cap", "Cap Mistral".into()), recent(&mac, "croquis", w("Croquis", "Sketch"))],
        ..Default::default()
    };
    let own = Session {
        id: "pc".into(), name: pc.name.clone(), latency_ms: Some(8.6), fps: Some(120), mbps: Some(55), fullscreen: true, mouse: "auto".into(), hdr: Some(true), picture: Some("/maquette/jeu.webp".into()),
        recording: Some((w("Enregistrer la session", "Record the session"), true)),
        ..Default::default()
    };
    let with = |x: Session| State { sessions: vec![x], active: None, ..rest.clone() };
    let two = |x: Session| State { sessions: vec![x.clone(), Session { id: "mac".into(), name: mac.name.clone(), ..own.clone() }], active: Some(x.id), ..rest.clone() };
    let recording = Session { recorded: Some(134), recording: Some((w("Arrêter l’enregistrement (02:14)", "Stop recording (02:14)"), true)), ..own.clone() };
    let far = Session { mbps: None, latency_ms: Some(11.2), fps: Some(60), recording: None, name: w("PC de Sam", "Sam’s PC"), id: "guest-1".into(), ..own.clone() };
    let guest = Session { guest: Some(kybernow_core::share::ShareRole::Spectator), ..far.clone() };
    let friend = Session { borrow: Some(Borrow { host: "Sam".into(), left: Some(w("1\u{a0}h\u{a0}12", "1\u{a0}h 12\u{a0}min")) }), ..far };
    let lent = State { computers: vec![Computer { lent: Some(Lent { name: "Sam".into(), until: Some(w("18\u{a0}h", "18:00")), ending: false }), ..pc.clone() }, mac.clone(), attic.clone()], ..rest.clone() };
    let off = State { computers: vec![pc.clone(), mac.clone(), attic.clone()].into_iter().map(|c| Computer { online: Some(false), can_wake: true, ..c }).collect(), ..rest.clone() };
    let waking = State { computers: vec![pc.clone(), mac.clone(), Computer { waking: true, waking_by: Some(mac.name.clone()), ..attic.clone() }], ..rest.clone() };
    let awake = State { computers: vec![pc.clone(), mac.clone(), Computer { online: Some(true), station: station(), ..attic.clone() }], ..rest.clone() };
    let t = text(if fr { Lang::Fr } else { Lang::En });
    let ask = Confirm {
        id: "pc".into(),
        title: t("confirm.restartRemoteStation.title", &[("n", &pc.name)]),
        text: t("confirm.restartRemoteStation.text", &[("appareil", &w("iPhone de Camille", "Camille’s iPhone"))]),
        yes: t("confirm.restartRemoteStation.confirm", &[]),
        cmd: Cmd::Restart("pc".into()),
    };
    let update = State { app_update: Some("0.91".into()), ..rest.clone() };
    let connecting = State { connecting: vec!["pc".into()], ..rest.clone() };
    vec![
        ("repos", rest.clone(), None, "home"),
        ("session", with(own.clone()), None, "home"),
        ("pret", lent, None, "home"),
        ("rec", with(recording.clone()), None, "home"),
        ("maj", update, None, "home"),
        ("arret", off, None, "home"),
        ("session.invite", with(guest), None, "home"),
        ("session.ami", with(friend), None, "home"),
        ("ordi", rest.clone(), None, "c.pc"),
        ("ajouter", rest.clone(), None, "add"),
        ("plus", rest.clone(), None, "more"),
        ("plus.session", with(own.clone()), None, "more"),
        ("q.lredem", rest.clone(), Some(ask), "q.confirm"),
        // « Garder le son » ne sert qu'avec une autre session.
        ("session.cmd", two(own.clone()), None, "session"),
        ("rec.cmd", two(recording.clone()), None, "session"),
        ("reveil", waking, None, "home"),
        ("reveil.ok", awake, None, "home"),
        ("connecte", connecting, None, "home"),
    ]
}

/// Le menu tel que la maquette le montre : sous-menus fermés.
fn closed(items: &[Item]) -> Vec<&str> {
    items
        .iter()
        .filter_map(|i| match i {
            Item::Line { text, .. } | Item::Sub { text, .. } => Some(text.as_str()),
            Item::Separator => None,
        })
        .collect()
}

#[test]
fn panneau_des_maquettes() {
    let mut all = Map::new();
    for fr in [true, false] {
        let lang = if fr { Lang::Fr } else { Lang::En };
        let tr = text(lang);
        for (id, state, ask, page) in states(fr) {
            let panel = view(&state, ask.as_ref(), &tr);
            assert!(page == "home" || !panel["pages"][page].is_null() || !panel["asks"][page].is_null(), "{id} : page {page}");
            let menu = menu::build(&state, &tr);
            let entry = all.entry(id).or_insert_with(|| Value::Object(Map::new()));
            entry[lang.code()] = json!({ "panel": panel, "page": page, "texts": words(&tr), "menu": closed(&menu) });
        }
    }
    if let Some(to) = std::env::var_os("KN_PANNEAU") {
        std::fs::write(to, Value::Object(all).to_string()).unwrap();
    }
}
