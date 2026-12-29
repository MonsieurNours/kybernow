//! Les parcours dans la vitrine : les exemples des maquettes (`parcours.js`, `DEPART`), et ce que l'app répondrait.

use super::{Reply, Show};
use crate::i18n::english;
use crate::textes::tx;
use crate::vues::Tint;
use crate::vues::accueil::{Computer, State};
use crate::vues::parcours::{Form, RelayState, View};
use std::sync::OnceLock;

fn view(s: &str) -> Option<View> {
    use View::*;
    [B1, B2, B3, V0, V1, A1, A2, A3, A4, A5, A6, A7, A8, A9, P1, P2, C1, X1, X2, X3, X4, X5, X6, X7, J1, J2, J3, J4, F1, F2, F3, F4, K1, K2, K3, R1, D1, D2, D3, D4, G1].into_iter().find(|v| v.name() == s)
}

/// Le QR code d'exemple des maquettes.
pub(super) fn sample() -> Option<(String, u32)> {
    static Q: OnceLock<Option<(String, u32)>> = OnceLock::new();
    Q.get_or_init(|| {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/refonte-0.90/cristal");
        let t = std::fs::read_dir(root).ok()?.filter_map(|f| std::fs::read_to_string(f.ok()?.path()).ok()).find(|t| t.contains("QR={") || t.contains("QR ={"))?;
        let t = t.split("QR={").nth(1)?;
        let n = t.split("n:").nth(1)?.split([',', '}']).next()?.trim().parse().ok()?;
        let d = t.split("d:").nth(1)?;
        let q = d.chars().next()?;
        Some((d[1..].split(q).next()?.to_string(), n))
    })
    .clone()
}

fn form(s: &Show, v: View, state: &str) -> Form {
    let en = english();
    let pick = |fr: &str, e: &str| if en { e } else { fr }.to_string();
    let c = |name: String, os: &str, id: usize, state: State| Computer { id: String::new(), name, os: os.into(), display: String::new(), tint: Tint::Spectre, state, picture: s.ui.world.machines.get(id).and_then(|m| m.thumb.clone()) };
    let desk = pick("PC du bureau", "Study PC");
    let salon = pick("PC du salon", "Living room PC");
    let group = |l: [&str; 4]| l.map(String::from).to_vec();
    let mut f = Form {
        name: if matches!(v, View::A1 | View::A2 | View::A3 | View::A6 | View::A8 | View::A9 | View::V1) { salon.clone() } else if matches!(v, View::F1 | View::F2) { pick("PC de Sam", "Sam's PC") } else { desk.clone() },
        address: "192.168.1.24".into(),
        first_name: "Camille".into(),
        relay: "relais.exemple.org:9443".into(),
        account_relay: "share.kybernow.app".into(),
        found: vec![c(salon, "Windows 11", 99, State::Offline)],
        known: vec![c(desk, "Windows 11 Pro", 0, State::Online)],
        pair_code: "482 913".into(),
        account_code: "KQ7M-4XPA".into(),
        access_code: "7KD2-M9QX".into(),
        now: group(["7F3A", "09C2", "E41B", "5D60"]),
        before: group(["B21D", "6E07", "90AF", "C348"]),
        left: if v == View::K1 { "9" } else { "1:58" }.into(),
        owner: "Sam".into(),
        other: pick("Télé du salon", "The living room TV"),
        qr: sample(),
        ..Form::default()
    };
    match state {
        "j5" | "j6" => {
            f.code = "305718".into();
            f.error = tx(if state == "j5" { "link.start.join.noShareWithThisCode" } else { "link.start.join.thisShareIsFullFour" }).into();
        }
        "c1" => f.steps.at = 1,
        "c2" => (f.steps.at, f.steps.slow) = (2, true),
        "c3" => (f.steps.at, f.steps.restarting) = (2, true),
        "r1" => f.relay_state = RelayState::Ok,
        "r2" => (f.relay, f.relay_state) = ("relais-du-salon.exemple.org".into(), RelayState::NoAccounts),
        "r3" => (f.relay, f.relay_state) = ("ancien-relais.exemple.org".into(), RelayState::Silent),
        "d1" | "d2" | "d3" | "d4" => f.relay = "relais.studio-meridien.org".into(),
        "k3" | "g1" => {
            f.owner = "Camille".into();
            f.known = s.ui.world.machines.iter().take(3).map(|m| Computer { name: m.name.clone(), state: m.state.clone(), picture: m.thumb.clone(), tint: m.tint, ..Computer::default() }).collect();
            if state == "g1" { f.owner = pick("Camille · camille@exemple.org", "Camille · camille@example.org") }
        }
        _ => {}
    }
    f
}

/// `qPar.ajouter.poser('ordi','a1')`
pub fn pose(s: &mut Show, call: &str) -> Result<(), String> {
    let state = call.rsplit('\'').nth(1).unwrap_or("").to_string();
    if matches!(state.as_str(), "h" | "s1" | "s2" | "s3") || state.starts_with('m') {
        return home(s, &state);
    }
    let v = view(match state.as_str() { "j5" | "j6" => "j1", "c2" | "c3" => "c1", "r2" | "r3" => "r1", s => s }).ok_or(format!("vue pas encore dans la vitrine : {state}"))?;
    let mut f = form(s, v, &state);
    if matches!(v, View::A1 | View::B3) {
        f.searching = true;
        s.replies.push((s.now + 1100.0, Reply::Found(std::mem::take(&mut f.found))));
    }
    s.ui.at(s.now);
    s.ui.backdrop = match state.as_str() { "f1" | "f2" => Some("img/jeu2.webp".into()), _ => Some("img/jeu.webp".into()) };
    s.ui.set_keyboard(s.ui.place != crate::vues::Place::Desk);
    s.ui.show_step(v, f, false);
    s.ui.still_step();
    s.frame(false);
    if call.starts_with("qPar.compte.poser('ordi'") {
        // La maquette ouvre cette partie au clavier : sa première commande est choisie.
        let n = s.win.find(".q-ui button:not([disabled])");
        if n != crate::cristal::NONE { s.win.set_focus(n, true) }
        s.frame(false);
    }
    Ok(())
}

/// L'accueil et ce qui s'y ajoute : bandeaux, carte du compte, avis (`maison()` de `parcours.js`).
fn home(s: &mut Show, state: &str) -> Result<(), String> {
    use crate::appli::{Titles, Ui};
    use crate::vues::accueil::{Banner, Command};
    use crate::vues::avis::{Notice, Row};
    let pick = |fr: &str, en: &str| if english() { en } else { fr }.to_string();
    let t = |k: &str| tx(&format!("link.start.{k}")).to_string();
    let v = |k: &str, n: &[(&str, &str)]| crate::textes::txv(&format!("link.start.{k}"), n);
    let cmd = |act, label: String, main| Command { act, label, main, ..Command::default() };
    let desk = s.ui.place == crate::vues::Place::Desk;
    let mut w = std::mem::take(&mut s.ui.world);
    (w.plain, w.lists, w.console) = (true, Vec::new(), None);
    w.machines.retain(|m| m.list == 0);
    if !desk { w.machines.truncate(1) }
    w.account = (state.starts_with('m') || state == "h").then(|| ("Camille".to_string(), String::new()));
    let study = pick("PC du bureau", "Study PC");
    for m in &mut w.machines {
        if let Titles::Ready(l) = &mut m.titles {
            l.truncate(7);
            l.iter_mut().for_each(|e| e.title.favourite = false);
        }
    }
    for m in w.machines.iter_mut().skip(1).filter(|m| state.starts_with('m') && !m.state.dark()) {
        m.state = State::Known(format!("{} · {}", tx("link.home.states.online"), t("update.update")));
    }
    let later = || cmd("sansban", t("common.later"), false);
    let go = || cmd("majgo", t("update.update2"), true);
    let title = || v("update.kybernowStationIsAvailable", &[("v", "0.91")]);
    let b = |kind, title: String, text: String, acts: Vec<Command>| Some(Banner { kind, title, text, acts });
    w.machines[0].banner = match state {
        "m1" | "m3" => b("dispo", title(), t("update.aboutAMinute"), vec![go(), later()]),
        "m2" => b("cours", t("update.updatingTheStation"), v("update.willBeBackInAbout", &[("n", &study)]), Vec::new()),
        "m4" => b("echec", t("update.theUpdateDidntGoThrough"), v("update.stillWorksWithThePrevious", &[("n", &study)]), vec![cmd("majgo", t("common.tryAgain"), true), cmd("admin", t("update.openAdmin"), false)]),
        "m5" => b("inst", title(), t("update.itInstallsOnTheComputer"), vec![later()]),
        "m6" => b("loin", title(), t("update.itCantBeInstalledWhile"), vec![later()]),
        "s2" => b("apres", t(if desk { "accountHint.findItAwayFromHomeAnd" } else { "accountHint.findItAwayFromHome" }), String::new(), vec![cmd("compte", t("account.connectAnAccount"), true), later()]),
        _ => None,
    };
    match state {
        "m2" => w.machines[0].state = State::Working(t("update.updatingTheStation")),
        "m6" => w.machines[0].state = State::Away,
        "m8" => w.update = Some("0.91".into()),
        "s1" => w.card = true,
        _ => {}
    }
    let notice = match state {
        "m3" => Some(Notice::Busy { title: pick("iPhone de Camille est connecté", "Camille’s iPhone is connected") }),
        "m8" => Some(Notice::Update { version: "0.91".into(), text: t("update.itInstallsInOneClick"), news: ["addingAComputerTakesA", "aFailedConnectionSaysWhy", "theTvConnectsToYour"].map(|k| t(&format!("update.{k}"))).to_vec() }),
        "s3" => Some(Notice::Away { name: pick("Mac de l’atelier", "Workshop Mac") }),
        "m7" => {
            let all = crate::vitrine::world(s.data, english(), crate::vues::Place::Desk).machines;
            let of = |id: &str| all.iter().find(|m| m.id == id).map(|m| Computer { id: m.id.clone(), name: m.name.clone(), state: m.state.clone(), picture: m.thumb.clone(), tint: m.tint, ..Computer::default() }).unwrap_or_default();
            Some(Notice::Stations {
                title: t("update.yourStationsHaveAnUpdate"),
                text: v("update.kybernowLinkIsNowUpdate", &[("v", "0.91")]),
                version: "0.91".into(),
                rows: vec![(of("main"), Row::Ready), (of("studio"), Row::Ready), (of("attic"), Row::Said(t("update.offlineToDoLater")))],
                main: Some(t("update.updateAll")),
                later: t("common.later"),
            })
        }
        _ => None,
    };
    let (size, dark, place) = (s.ui.size, s.ui.dark, s.ui.place);
    let k = s.win.screen().k;
    let mut ui = Ui::starting_at(place, size, w, 0);
    ui.dark = dark;
    ui.block.set_dark(dark);
    ui.resize(size, k);
    ui.set_keyboard(!desk);
    ui.at(s.now);
    if !desk { ui.block.set_place(crate::appli::bloc::home(place, size, false)); }
    s.ui = ui;
    s.slab = s.gl.slab();
    s.win.reset();
    s.frame(false);
    if notice.is_some() {
        let mut w = s.ui.world.clone();
        w.notice = notice;
        s.ui.set_world(w);
        s.frame(false);
    }
    Ok(())
}

/// Un champ rempli d'un coup : `…i.value='192.168.1.0';…`, puis la commande cliquée s'il y en a une.
pub fn fill(s: &mut Show, call: &str) {
    let Some(v) = call.split("i.value='").nth(1).and_then(|v| v.split('\'').next()) else { return };
    let n = s.win.find(".q-ui input");
    let Some(field) = s.win.dom.nodes.get(n).and_then(|n| n.attr("data-ch")).map(String::from) else { return };
    s.ui.fill_step(&field, v);
    if field == "rel" && let Some(f) = s.ui.step_form() {
        f.relay_state = RelayState::Checking;
        s.replies.push((s.now + 700.0, Reply::Relay));
    }
}

pub fn obey(s: &mut Show, act: &str, _value: &str) {
    let t = s.now;
    let Some(f) = s.ui.step_form() else { return };
    match act {
        "adrok" => {
            f.searching = true;
            f.error.clear();
            let ok = !f.address.ends_with(".0");
            s.replies.push((t + 1200.0, Reply::Step(if ok { Some(View::A6) } else { None }, tx("link.start.address.nothingAnswersAtThisAddress"))));
        }
        "creer" => s.ui.say("navigateur", tx("link.start.welcomeScreen2.yourBrowserIsOpeningOnce").into()),
        "lienok" => f.error = tx("link.start.scan.thisLinkIsntCompleteCopy").into(),
        "joinok" => {
            f.searching = true;
            s.replies.push((t + 900.0, Reply::Step(Some(View::J2), "")));
        }
        _ => {}
    }
}
