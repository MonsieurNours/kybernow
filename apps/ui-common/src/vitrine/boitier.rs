//! KyberNow Link OS dans la vitrine : le boîtier des maquettes (`linkos.js`), et ce que l'app répondrait.

use super::Show;
use super::parcours::sample;
use crate::i18n::tr;
use crate::textes::txv;
use crate::vues::Tint;
use crate::vues::boitier::{Facts, Keyboard, Near, Slots, Step, Wifi};
use crate::vues::manette::Pad;

fn facts() -> Facts {
    let w = |n: &str, bars, locked| Wifi { name: n.into(), bars, locked };
    let c = |n: &str, os: &str, tint| Near { name: n.into(), os: os.into(), tint, ..Near::default() };
    Facts {
        name: tr("Salon", "Living room").into(),
        version: "0.90".into(),
        other: "0.91".into(),
        slots: Slots::Ready,
        model: "Raspberry Pi 5".into(),
        country: tr("France", "United Kingdom").into(),
        network: Some(tr("Câble, 1 Gbit/s", "Cable, 1 Gbit/s").into()),
        cable: Some(crate::textes::tx("linkos.network.n1GbitSTheBest").into()),
        address: "192.168.1.62".into(),
        wifi: vec![w("Maison-5G", 4, true), w("Maison", 3, true), w("Atelier Moreau", 2, true), w("Café du coin", 1, false)],
        by_phone: true,
        join: sample(),
        near: vec![c(tr("PC du bureau", "Study PC"), "Windows 11 Pro", Tint::Spectre), c(tr("Mac de l’atelier", "Workshop Mac"), "macOS 26", Tint::Spectre)],
        friend_code: true,
        account_code: "KQ7M-4XPA".into(),
        relay: "share.kybernow.app".into(),
        qr: sample(),
        code: "482 913".into(),
        pads: vec!["DualSense".into()],
        display: tr("4K à 60 Hz", "4K at 60 Hz").into(),
        mode: Some("Auto".into()),
        cec: Some(true),
        sound: "HDMI 5.1".into(),
        speakers: Some(tr("Auto", "Auto").into()),
        chime: Some(true),
        download: Some(true),
        updates: true,
        account: Some(("Camille".into(), tr("camille@exemple.org", "camille@example.org").into())),
        ssh: Some(false),
        ..Facts::default()
    }
}

/// `situ:wifi`. Faux : une situation que l'accueil connaît.
pub fn pose(s: &mut Show, k: &str) -> Result<(), String> {
    s.ui.at(s.now);
    (s.ui.os, s.ui.pad) = (true, Some(Pad::Ps));
    let mut f = facts();
    let ui = &mut s.ui;
    match k {
        "accueil" => ui.case = None,
        "boot" => ui.case_boot(crate::textes::tx("linkos.boot.lookingForTheNetwork").into()),
        // Au bout d'un instant, le premier réglage remplace l'image du démarrage.
        "manette" => ui.case_boot(String::new()),
        "manette.fin" => { f.pad = Some("DualSense".into()); ui.case_step(Step::Controller, f, false) }
        "langue" => ui.case_step(Step::Language, f, false),
        "cable" => ui.case_step(Step::Cable, f, false),
        "wifi" => ui.case_step(Step::Wifi, f, false),
        "mdp" => {
            ui.case_step(Step::Wifi, f, false);
            ui.case_keyboard(Keyboard { what: "mdp", title: txv("linkos.network.passwordFor", &[("n", "Maison-5G")]), secret: true, ..Keyboard::default() })
        }
        "sansreseau" => { f.network = None; ui.case_step(Step::Offline, f, false) }
        "boitier" => ui.case_step(Step::Place, f, false),
        "ordinateur" => ui.case_step(Step::Computer, f, false),
        "reglages" => ui.case_settings(f, None),
        "maj" => ui.case_settings(f, Some("maj")),
        "majok" => { (f.slots, f.version, f.other) = (Slots::Done, "0.91".into(), "0.90".into()); ui.case_settings(f, Some("maj")) }
        "majrate.fin" => { f.slots = Slots::Failed; ui.case_settings(f, Some("maj")) }
        "majrate" => ui.case_boot(txv("linkos.boot.trying", &[("v", "0.91")])),
        _ => return Err(format!("page d'un ordinateur : {k}")),
    }
    s.frame(false);
    Ok(())
}
