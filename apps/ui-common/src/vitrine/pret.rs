//! Le prêt dans la vitrine : les exemples des maquettes (`suite.js`), et ce que l'app répondrait.

use super::{Show, machine};
use crate::appli::{Entry, LoanAsk, Titles};
use crate::i18n::english;
use crate::textes::txv;
use crate::vues::Place;
use crate::vues::accueil::Title;
use crate::vues::pret::{App, Loan, View, slot_cancelled};

fn loan(s: &Show, v: View) -> Loan {
    let en = english();
    let pick = |fr: &str, e: &str| if en { e } else { fr }.to_string();
    let main = machine(&s.data["ordinateurs"][0], s.data, 0);
    let entries: Vec<Entry> = if let Titles::Ready(l) = main.titles { l } else { Vec::new() };
    let steam = App { title: Title { id: "steam".into(), name: "Steam".into(), app: true, ..Title::default() }, big: None };
    let mut apps: Vec<App> = ["cap", "quin", "col", "cita", "potager"].iter().filter_map(|k| entries.iter().find(|e| e.title.id == *k)).map(|e| App { title: e.title.clone(), big: e.big.clone() }).collect();
    // Chez l'ami, la dernière partie passe en tête.
    apps.insert(if v.host() { 0 } else { 1 }, steam);
    let entry = matches!(v, View::Code | View::Link | View::Add | View::Invitation);
    let picture = if v.over_video() || matches!(v, View::TakenBack | View::GivenBack | View::Dropped) { apps.iter().find(|a| a.title.id == "cap").and_then(|a| a.big.clone()) } else { Some(if entry { "img/jeu2.webp" } else { "img/jeu.webp" }.into()) };
    let slot = Some(pick("samedi, de 14\u{a0}h à 18\u{a0}h", "Saturday, 14:00 to 18:00"));
    let mut l = Loan {
        host: "Camille".into(),
        friend: "Sam".into(),
        computer: pick("PC du bureau", "Study PC"),
        os: "Windows 11 Pro".into(),
        picture,
        mine: pick("PC de Sam", "Sam’s PC"),
        thumb: Some("img/v-jeu2.webp".into()),
        slot,
        until: pick("18\u{a0}h", "18:00"),
        remains: txv("settings.lend.left", &[("duree", "1\u{a0}h\u{a0}20")]),
        share: 0.66,
        clock: "16:40".into(),
        // Un créneau et un préavis se montrent à 1:58.
        ends: Some(s.now + if matches!(v, View::Preparing | View::Slot | View::NoticeSlot | View::Playing | View::TakingBack) { 118.0 } else { v.lasts() } * 1000.0),
        from: txv("settings.lend.awayFromHome", &[("d", "Mac")]),
        apps,
        code: "724 056".into(),
        qr: super::parcours::sample(),
        duration: 1,
        login: "sam".into(),
        password: if v == View::Invitation { "" } else { "meridien" }.into(),
        address: "192.168.1.24:8080".into(),
        typed: "724056".into(),
        remember: true,
        screens: vec![(Some("img/v-jeu.webp".into()), "2560 × 1440".into()), (Some("img/v-pro.webp".into()), "1920 × 1080".into())],
        ..Loan::default()
    };
    if v == View::NoticeCancelled { l.said = slot_cancelled(&l) }
    l
}

fn show(s: &mut Show, v: View, change: impl FnOnce(&mut Loan)) {
    let mut l = loan(s, v);
    change(&mut l);
    s.ui.at(s.now);
    s.video = v.over_video().then(|| if v == View::Playing { l.picture.clone() } else { Some("img/jeu.webp".into()) }).flatten();
    // La maquette laisse voir le foyer sur ces deux fenêtres-là.
    s.ui.set_keyboard(s.place != Place::Desk || matches!(v, View::Link | View::NewCode));
    s.ui.show_loan(v, l);
    s.ui.still_step();
    s.frame(false);
}

/// `Object.assign(PRET.s,{vue:'ami',ami:'ordi'});PRET.dessine();PRET.va('libre')`, `PRET.s.faux=true;…`
pub fn pose(s: &mut Show, call: &str) -> Result<(), String> {
    use View::*;
    let v = s.ui.loan_view().unwrap_or_default();
    if call.contains("s.rendre=true") { s.ui.loan_ask("rendre"); s.frame(false); return Ok(()) }
    if call.contains("s.faux=true") { show(s, v, |l| l.wrong = true); return Ok(()) }
    if call.contains("s.cree=false") { show(s, NewCode, |_| {}); return Ok(()) }
    let m = call.rsplit('\'').nth(1).unwrap_or("");
    let side = if call.contains("hote:'app'") { "app" } else if call.contains("hote:'session'") { "session" } else if call.contains("ami:'ordi'") || call.contains("ami:'tele'") { "ami" } else { return Err("autre appareil".into()) };
    let v = match (side, m) {
        ("ami", "libre") => Free, ("ami", "code") => Code, ("ami", "motdepasse") => Password, ("ami", "demande") => Waiting, ("ami", "refus") => Declined, ("ami", "muet") => Silent,
        ("ami", "creneau") => Preparing, ("ami", "annule") => Cancelled, ("ami", "arrivee") => Arriving, ("ami", "lanceur") => Launcher, ("ami", "jeu" | "preavis") => Playing,
        ("ami", "fin") => TakenBack, ("ami", "rendu") => GivenBack, ("ami", "coupure") => Dropped, ("ami", "occupe") => Busy, ("ami", "ailleurs") => Elsewhere, ("ami", "verrou") => Locked,
        ("ami", "off") => Off, ("ami", "hors") => Offline, ("ami", "lien") => Link, ("ami", "compte") => Add, ("ami", "invitation") => Invitation, ("ami", "regarder") => Watch, ("ami", "regarde") => Watching,
        ("app", "libre") => Home, ("app", "code") => HasCode, ("app", "demande") => Request, ("app", "creneau") => Slot, ("app", "arrivee") => GettingReady, ("app", "lanceur") => Lent,
        ("app", "preavis") => TakingBack, ("app", "fin") => Yours, ("app", "coupure") => Lost, ("app", "hors") => Asleep,
        ("session", "demande") => NoticeRequest, ("session", "creneau") => NoticeSlot, ("session", "annule") => NoticeCancelled,
        // Rien à dire : la session a tout l'écran.
        ("session", "occupe") => { show(s, NoticeCancelled, |_| {}); s.ui.leave_loan(); s.frame(false); s.replies.retain(|r| !matches!(r.1, super::Reply::Live(super::session::Event::Arrival))); return Ok(()) }
        _ => return Err(format!("moment inconnu : {m}")),
    };
    show(s, v, |l| l.notice = m == "preavis");
    Ok(())
}

pub fn place(id: &str) -> Option<Place> {
    let mut p = id.split('.').skip(1);
    match (p.next()?, p.next()?) { ("ami", "ordi") | ("hote", _) => Some(Place::Desk), ("ami", "tele") => Some(Place::Tv), _ => None }
}

pub fn obey(_: &mut Show, _: LoanAsk) {}
