//! Un essai par commande de la session : ce que la personne choisit devient la valeur gardée, ou l'action envoyée.

use super::*;
use crate::app::{GuestUi, IdleEndUi, IdleUi, LendHostView, PadInfo, RecordingTexts, RecordingUi, ShareGuest, ShareView, WatchUi};
use crate::crystal::tests::Test;
use kybernow_ui::appli::{Event, Key, Mode};
use kybernow_ui::lend::{BorrowSessionUi, BorrowSource, LendCodeUi};
use kybernow_ui::vues::session::{Pan, Tab};

/// Une session dont l'image est là, le bloc parti.
fn playing() -> Test {
    let mut t = Test::new();
    t.open();
    t.run(300.0);
    image(&mut t);
    t
}
fn image(t: &mut Test) {
    (s(t).phase, s(t).streamed) = (Phase::Streaming, true);
    t.run(2500.0);
    assert!(t.c.gone(), "la vidéo a l'écran");
}
fn s(t: &mut Test) -> &mut SessionUi {
    t.app.session.as_mut().unwrap()
}
fn send(t: &mut Test, c: Command) -> Vec<Action> {
    t.c.ui.orders.push(Order::Session(c));
    let mut acts = t.run(32.0);
    acts.retain(|a| *a != Action::Stay);
    acts
}
fn settings(t: &Test) -> &crate::model::HostSettings {
    &t.app.store.hosts[0].settings
}
fn key(t: &mut Test, k: Key) -> Vec<Action> {
    t.c.ui.event(Event::Key { key: k, ctrl: false, shift: false, repeat: false }, &mut t.win, t.now);
    t.run(32.0)
}
fn menu(t: &mut Test) -> Vec<Action> {
    assert!(t.app.ask_menu().is_empty());
    t.run(400.0)
}
fn board(t: &Test) -> &kybernow_ui::appli::session::Board {
    t.c.ui.board.as_ref().unwrap()
}
fn panel(t: &mut Test, p: Pan) {
    t.c.ui.board.as_mut().unwrap().panel(p, true, None);
    t.run(400.0);
}
fn guest(role: ShareRole) -> GuestUi {
    GuestUi { computer: "Atelier".into(), role, quality: ShareQuality::Auto, image: None, watch: None }
}
fn recording(allowed: bool, active: bool) -> RecordingUi {
    RecordingUi { allowed, active, guest: false, elapsed: 5, since: Instant::now(), texts: RecordingTexts { disabled: "L'enregistrement est coupé dans Admin.".into(), ..Default::default() } }
}

/// Tout fermé : aucun élément, aucune minuterie, rien de redonné à l'écran, et les entrées vont à l'ordinateur.
#[test]
fn tout_ferme_rien_n_est_pose_ni_attendu() {
    let mut t = playing();
    t.run(9000.0);
    assert!(!t.c.ui.shown() && !t.c.ui.holds_input() && !t.c.live.waits());
    assert!(t.c.ui.next().is_infinite(), "aucune image n'est attendue : {}", t.c.ui.next());
    assert_eq!(t.text().trim(), "");
    assert!(!t.has(".ks-barre") && !t.has(".ks-avis") && !t.has("button"));
    let given = t.c.live.given.clone();
    assert!(t.run(500.0).is_empty(), "rien n'est demandé non plus");
    assert!(given == t.c.live.given && !t.c.live.fresh && !s(&mut t).held);
    assert!(!crate::crystal::owns(&t.app));
    // Une mesure arrive : l'état change, l'écran reste vide.
    s(&mut t).stats = Some(crate::app::Stats { fps: 60.0, mbps: 42.0, history: vec![9.0], ..Default::default() });
    t.run(50.0);
    assert!(t.c.live.given != given && !t.c.ui.shown());
}

/// Retour, ou la combinaison de la manette : le menu s'ouvre, puis se referme ; ce qui est tenu se relâche une fois.
#[test]
fn le_menu_s_ouvre_et_se_ferme() {
    let mut t = playing();
    let acts = menu(&mut t);
    assert!(t.has(".ks-barre") && acts == [Action::ReleaseAll], "{acts:?}");
    assert!(s(&mut t).held);
    // Retour le referme, et rien de plus.
    key(&mut t, Key::Escape);
    t.run(600.0);
    assert!(!t.c.ui.holds_input() && !t.c.ui.shown() && !s(&mut t).held);
    // Les quatre touches, tenues dans le menu, le referment ; dehors, c'est le cœur qui les reconnaît.
    menu(&mut t);
    for i in 0..4 { t.c.ui.board.as_mut().unwrap().combo(i, true) }
    t.run(800.0);
    assert!(!s(&mut t).held && !t.c.ui.shown());
    for i in 0..4 { t.c.ui.board.as_mut().unwrap().combo(i, false) }
    for i in 0..4 { t.c.ui.board.as_mut().unwrap().combo(i, true) }
    t.run(600.0);
    assert!(!t.c.ui.holds_input());
    // OK sur « Reprendre », le premier choix.
    menu(&mut t);
    key(&mut t, Key::Enter);
    t.run(600.0);
    assert!(!s(&mut t).held);
    // Avant l'image, il n'y a rien à commander.
    let mut t = Test::new();
    t.open();
    t.app.ask_menu();
    assert!(!s(&mut t).menu_asked);
}

#[test]
fn les_commandes_d_image() {
    let mut t = playing();
    t.app.tv.panel = (3840, 2160);
    let acts = send(&mut t, Command::Profile(2));
    assert_eq!(acts, [Action::SetProfile(Profile::Max), Action::Save]);
    assert_eq!((settings(&t).profile, board(&t).session.image.profile), (Profile::Max, 2));
    // Auto sans test : le profil reste, le test attend la fin de la session.
    assert!(send(&mut t, Command::Profile(3)).is_empty());
    assert_eq!((settings(&t).profile, t.app.auto_after.as_deref(), board(&t).session.image.profile), (Profile::Max, Some("a"), 2));
    assert_eq!(send(&mut t, Command::Format(Some(Codec::H264))), [Action::SetProfile(Profile::Max), Action::Save]);
    assert_eq!((settings(&t).codec.as_str(), board(&t).session.image.changed), ("h264", 1));
    // PyroWave : jamais sur une télé LG.
    assert!(send(&mut t, Command::Format(Some(Codec::PyroWave))).is_empty() && settings(&t).codec == "h264");
    send(&mut t, Command::Format(None));
    assert_eq!(settings(&t).codec, "auto");
    // Le curseur du débit ne demande qu'une fois arrêté, et s'arrête à ce que la télé décode.
    assert!(send(&mut t, Command::Bitrate(40)).is_empty() && send(&mut t, Command::Bitrate(400)).is_empty());
    assert_eq!((settings(&t).mbps, board(&t).session.image.bitrate), (0, 95));
    assert_eq!(t.run(300.0), [Action::SetProfile(Profile::Max), Action::Save]);
    assert_eq!(settings(&t).mbps, 95);
    send(&mut t, Command::BackToProfile);
    assert!(!settings(&t).is_custom());
    send(&mut t, Command::Adaptive(false));
    assert!(!settings(&t).adaptive);
    assert_eq!(send(&mut t, Command::Definition(2)), [Action::Light(false), Action::Save]);
    assert_eq!((settings(&t).resolution, board(&t).session.image.definition), (1080, 2));
    send(&mut t, Command::CustomSize(0));
    assert_eq!((settings(&t).resolution, board(&t).session.image.custom), (2160, 0));
    send(&mut t, Command::Definition(0));
    assert_eq!(send(&mut t, Command::Rate(1)), [Action::Light(false), Action::Save]);
    assert_eq!((settings(&t).resolution, settings(&t).fps, board(&t).session.image.rate), (0, 60, 1));
    assert_eq!(send(&mut t, Command::Lighten), [Action::Light(true)]);
    assert!(s(&mut t).light && board(&t).session.image.light == Some(true));
    assert_eq!(send(&mut t, Command::Whole), [Action::Light(false)]);
}

/// Le HDR : sur un écran qui n'en a pas, aucune trace ; impossible, il dit pourquoi ; possible, il s'allume et se garde.
#[test]
fn le_hdr_en_session() {
    let mut t = playing();
    panel(&mut t, Pan::Image);
    assert!(!t.has("[data-v=\"coul:2\"]") && !t.has("[data-v=\"coul:0\"]") && !t.has("[data-v=\"format:pyrowave\"]"));
    assert!(send(&mut t, Command::Colours(2)).is_empty());
    s(&mut t).hdr = Some(HdrUi { on: false, reason: Some(crate::app::HdrReason::PcDisplay) });
    t.run(400.0);
    // Ni « Texte net », que la télé ne décode pas.
    assert!(t.has("[data-v=\"coul:2\"][aria-disabled=true]") && !t.has("[data-v=\"coul:1\"]"));
    assert!(send(&mut t, Command::Colours(2)).is_empty() && t.text().contains("n'est pas en HDR"), "{}", t.text());
    s(&mut t).hdr = Some(HdrUi { on: false, reason: None });
    assert_eq!(send(&mut t, Command::Colours(2)), [Action::SetHdr(true), Action::Save]);
    assert!(settings(&t).hdr && board(&t).session.image.colours == 2);
    assert_eq!(send(&mut t, Command::Colours(0)), [Action::SetHdr(false), Action::Save]);
    assert!(!settings(&t).hdr);
}

#[test]
fn les_commandes_de_son_et_de_jeu() {
    let mut t = playing();
    t.app.pads.push(PadInfo { name: "Xbox Wireless Controller".into(), ..Default::default() });
    panel(&mut t, Pan::Sound);
    assert!(t.text().contains("5.1 Dolby") && t.text().contains("5.1 PCM") && !t.text().contains("7.1") && !t.text().contains("caméra"), "{}", t.text());
    for (i, v) in AUDIO.into_iter().enumerate().rev() {
        assert_eq!(send(&mut t, Command::Channels(i)), [Action::Save]);
        assert_eq!(settings(&t).audio, v);
    }
    assert!(t.text().contains("prochaine connexion"), "{}", t.text());
    assert_eq!(send(&mut t, Command::Mute(true)), [Action::Mute(true)]);
    assert!(s(&mut t).muted && board(&t).session.sound.muted);
    panel(&mut t, Pan::Controls);
    // Pas de quoi taper du texte ici ; la télécommande et la manette servent de souris.
    assert!(!t.has("[data-a=texte]") && t.has("[data-v=teleSouris]") && t.has("[data-v=manSouris]") && t.has("[data-a=raccourcis]"));
    assert_eq!(send(&mut t, Command::RemoteMouse(true)), [Action::RemoteMouse(true)]);
    assert_eq!(send(&mut t, Command::PadMouse(true)), [Action::PadMouse(true)]);
    assert!(s(&mut t).remote_mouse && s(&mut t).pad_mouse);
    send(&mut t, Command::Rumble(false));
    assert!(s(&mut t).no_rumble && !board(&t).session.controls.rumble);
    for (k, codes) in [("cad", &[0x1D, 0x38, 0xE053][..]), ("f11", &[0x57]), ("m1", &[0xE05B, 0x0F]), ("m5", &[0x38, 0xE05B, 0x01])] {
        assert_eq!(send(&mut t, Command::Keys(k)), [Action::Shortcut(codes.to_vec())], "{k}");
    }
    for (k, ..) in kybernow_ui::vues::session::KEYS.iter().chain(&kybernow_ui::vues::session::MAC_KEYS) { assert!(!keys(k).is_empty(), "{k}") }
    // La liste des raccourcis, et Retour au menu.
    t.choose("[data-a=raccourcis]");
    t.run(400.0);
    assert!(t.has(".ks-racc"));
    key(&mut t, Key::Escape);
    t.run(400.0);
    assert!(!t.has(".ks-racc") && s(&mut t).held);
}

/// Le mode jeu de la télé : dit au premier menu, avec de quoi ne plus le dire.
#[test]
fn le_conseil_du_mode_jeu() {
    let mut t = playing();
    s(&mut t).game_hint = true;
    menu(&mut t);
    assert!(t.text().contains("Optimiseur de jeu"), "{}", t.text());
    panel(&mut t, Pan::Image);
    let acts = t.choose("[data-v=modejeu]");
    assert!(acts.contains(&Action::Save) && !settings(&t).game_mode_hint && !s(&mut t).game_hint);
    t.run(400.0);
    assert!(!t.has("[data-v=modejeu]"));
}

#[test]
fn partager_de_la_demande_au_depart() {
    let mut t = playing();
    // Admin n'a pas encore dit ce que l'ordinateur permet : la demande attend sa réponse.
    assert_eq!(send(&mut t, Command::ShareCode), [Action::Poll("a".into())]);
    t.app.live.get_mut("a").unwrap().share = Some(ShareAvail::Available);
    assert_eq!(t.app.share_known("a"), [Action::Share(ShareOp::Open)]);
    assert!(send(&mut t, Command::ShareCode).is_empty(), "une demande à la fois");
    let g = |id: &str, name: &str, pending| ShareGuest { id: id.into(), name: name.into(), app: "android".into(), pending, ..Default::default() };
    let view = ShareView { code: "482913".into(), link: "kybernow://join?c=482913".into(), guests: vec![g("1", "Léa", false)], ..Default::default() };
    t.app.share_reply(Ok(Some(view.clone())));
    t.run(50.0);
    let h = &board(&t).session.share;
    assert!(h.code == "482913" && h.qr.is_some() && h.guests.len() == 1 && h.silent);
    t.c.ui.board.as_mut().unwrap().act("droit", "0:m", None);
    let acts = t.run(32.0);
    assert!(matches!(&acts[0], Action::Share(ShareOp::Role(g, ShareRole::Player)) if g == "1"), "{acts:?}");
    assert!(board(&t).session.share.guests[0].pad, "montré avant la réponse");
    t.app.share_reply(Ok(Some(view.clone())));
    assert_eq!(send(&mut t, Command::ShareCode), [Action::Share(ShareOp::NewCode)]);
    t.app.share_reply(Ok(Some(view.clone())));
    // Quelqu'un demande : l'avis a ses réponses, une seule fois, et le jeu garde la manette.
    t.app.share_guests(Some(ShareView { guests: vec![g("1", "Léa", false), g("2", "Noé", true)], ..view.clone() }));
    t.run(400.0);
    assert!(t.text().contains("Noé demande à rejoindre") && !t.c.ui.holds_input());
    let acts = t.choose("[data-a=accepte]");
    assert!(acts.contains(&Action::Share(ShareOp::Accept("2".into()))), "{acts:?}");
    t.app.share_reply(Ok(Some(view.clone())));
    assert_eq!(send(&mut t, Command::Remove(0)), [Action::Share(ShareOp::Kick("1".into()))]);
    t.app.share_reply(Ok(Some(view)));
    assert_eq!(send(&mut t, Command::StopShare), [Action::Share(ShareOp::Close)]);
    // Partage coupé : la raison, sans bouton.
    t.app.share_reply(Ok(None));
    t.app.live.get_mut("a").unwrap().share = Some(ShareAvail::Disabled);
    panel(&mut t, Pan::Share);
    assert!(t.text().contains("Le partage est coupé") && !t.has("[data-a=codePartage]"), "{}", t.text());
}

#[test]
fn preter_et_enregistrer() {
    let mut t = playing();
    assert_eq!(send(&mut t, Command::LendCode { duration: 3, own_steam: true }), [Action::Lend(LendOp::Code(None, LendSteam::Host)), Action::Save]);
    t.app.lend_reply(Ok(LendHostView { enabled: true, code: Some(LendCodeUi { code: "305718".into(), link: "kybernow://borrow?c=305718".into(), ..Default::default() }), ..Default::default() }));
    t.run(50.0);
    assert!(board(&t).session.share.lend_code == "305718" && board(&t).session.share.lend_qr.is_some());
    assert_eq!(send(&mut t, Command::CancelLend), [Action::Lend(LendOp::CancelCode)]);
    // Une Station qui n'enregistre pas : l'onglet le dit.
    assert!(send(&mut t, Command::Record(true)).is_empty());
    panel(&mut t, Pan::Share);
    t.c.ui.board.as_mut().unwrap().view.tab = Tab::Record;
    t.run(400.0);
    assert!(!t.has("[data-a=enreg]"), "{}", t.text());
    s(&mut t).recording = Some(recording(false, false));
    t.run(400.0);
    assert!(!t.has("[data-a=enreg]") && t.text().contains("coupé dans Admin"), "{}", t.text());
    s(&mut t).recording = Some(recording(true, false));
    t.run(400.0);
    assert!(t.choose("[data-a=enreg]").contains(&Action::Recording(true)));
    assert!(board(&t).session.recording.is_some(), "en route");
    t.app.recording_reply(Ok(Some(recording(true, true))));
    t.run(50.0);
    assert_eq!(board(&t).session.recording, Some(5));
    assert_eq!(send(&mut t, Command::Record(false)), [Action::Recording(false)]);
}

#[test]
fn reglages_manettes_mesures_et_depart() {
    let mut t = playing();
    assert!(send(&mut t, Command::Pin(true)).is_empty() && t.has(".ks-epingle") && s(&mut t).show_stats);
    assert!(!s(&mut t).held, "les mesures ne prennent pas la manette");
    send(&mut t, Command::Pin(false));
    menu(&mut t);
    send(&mut t, Command::Settings);
    assert!(t.app.screen == Screen::Settings && t.app.back_to == Screen::Session && !crate::crystal::owns(&t.app), "en session, l'ancien dessin");
    t.run(300.0);
    t.app.back();
    t.run(100.0);
    assert!(t.app.screen == Screen::Session && !s(&mut t).held, "on revient au jeu");
    t.app.pads.push(PadInfo { name: "Manette".into(), ..Default::default() });
    send(&mut t, Command::OpenPads);
    assert!(t.app.screen == Screen::Gamepads && t.app.back_to == Screen::Session);
    t.app.back();
    assert_eq!(send(&mut t, Command::Leave { give_back: false }), [Action::Disconnect]);
}

/// Un avis à réponses, à la manette : le menu demandé lui donne d'abord le choix ; redemandé, il s'ouvre.
#[test]
fn un_avis_se_repond_a_la_manette() {
    let mut t = playing();
    let ask = |n: &str| ShareView { code: "482913".into(), guests: vec![ShareGuest { id: n.into(), name: n.into(), pending: true, ..Default::default() }], ..Default::default() };
    t.app.share_guests(Some(ask("Noé")));
    t.run(400.0);
    assert!(!t.c.ui.holds_input() && !s(&mut t).held, "le jeu garde la manette tant que personne ne demande le menu");
    menu(&mut t);
    assert!(t.c.ui.holds_input() && !t.has(".ks-barre"));
    // B : le jeu reprend, l'avis reste.
    key(&mut t, Key::Escape);
    assert!(!s(&mut t).held && t.has(".ks-avis [data-a=accepte]"));
    menu(&mut t);
    let acts = key(&mut t, Key::Enter);
    assert!(acts.contains(&Action::Share(ShareOp::Accept("Noé".into()))), "{acts:?}");
    t.app.share_reply(Ok(Some(ShareView { code: "482913".into(), ..Default::default() })));
    t.run(400.0);
    t.app.share_guests(Some(ask("Zoé")));
    t.run(100.0);
    menu(&mut t);
    menu(&mut t);
    assert!(t.has(".ks-barre") && board(&t).session.share.request.is_some());
}

#[test]
fn une_demande_de_pret_se_pose_sur_la_session() {
    let mut t = playing();
    let r = |n: &str| LendRequestUi { id: n.into(), name: n.into(), app: "ios".into(), ..Default::default() };
    t.app.lend_changed(Some(LendHostView { enabled: true, requests: vec![r("Léa")], ..Default::default() }));
    t.run(700.0);
    assert!(t.c.ui.loan_view() == Some(View::NoticeRequest) && t.has(".h-avis") && !t.has(".ks-avis") && t.c.gone());
    assert!(!t.c.ui.holds_input() && !s(&mut t).held, "le jeu continue");
    menu(&mut t);
    assert!(s(&mut t).held && !t.has(".ks-barre"));
    let yes = |acts: &[Action]| acts.iter().any(|a| matches!(a, Action::Lend(LendOp::Answer(g, true, _)) if g == "Léa"));
    assert!(yes(&key(&mut t, Key::Enter)));
    t.run(300.0);
    assert!(t.has(".h-avis [data-a=accepter][disabled]"), "la carte reste jusqu'à la réponse");
    t.app.lend_reply(Err("Admin ne répond pas.".into()));
    t.run(300.0);
    assert!(t.has(".h-avis") && t.text().contains("Admin ne répond pas."), "{}", t.text());
    assert!(yes(&key(&mut t, Key::Enter)), "on recommence");
    t.app.lend_reply(Ok(LendHostView { enabled: true, requests: vec![r("Léa")], ..Default::default() }));
    t.run(300.0);
    assert!(!t.has(".h-avis") && !s(&mut t).held && !t.c.ui.shown());
}

#[test]
fn pas_cette_fois_annule_le_creneau_pendant_la_session() {
    let mut t = playing();
    let view = |id: &str| LendHostView { enabled: true, requests: vec![LendRequestUi { id: id.into(), name: "Sam".into(), app: "ios".into(), slot: true, ..Default::default() }], notice: Some((LendNoticeKind::SlotStart, now_secs() + 90)), ..Default::default() };
    for id in ["r1", "r2"] {
        t.app.lend_changed(Some(view(id)));
        t.run(900.0);
        assert!(t.c.ui.loan_view() == Some(View::NoticeSlot) && t.text().contains("1:"), "{}", t.text());
        let acts = t.choose(".h-avis [data-a=pasfois]");
        assert!(acts.iter().any(|a| matches!(a, Action::Lend(LendOp::Answer(g, false, _)) if g == id)), "{acts:?}");
        t.app.lend_reply(Ok(view(id)));
        t.run(300.0);
        assert!(t.c.ui.loan_view() == Some(View::NoticeCancelled) && t.text().contains("Créneau annulé"), "{}", t.text());
    }
    t.run(6500.0);
    assert!(t.c.ui.loan_view().is_none() && !t.has(".h-avis"), "il s'en va seul");
}

#[test]
fn un_emprunt_dit_le_temps_et_la_reprise() {
    let mut t = Test::new();
    t.app.session = Some(SessionUi::borrower("code:1", BorrowSessionUi::new("Camille", "PC du bureau", Some(now_secs() + 4790), BorrowSource::Code { attempt: 1 })));
    t.app.go(Screen::Session);
    t.run(300.0);
    image(&mut t);
    assert!(board(&t).session.friend() && board(&t).session.left == "1 h 20", "{:?}", board(&t).session.left);
    t.app.lend_notice("Camille reprend l'ordinateur dans 2 min.".into(), now_secs() + 120);
    t.run(400.0);
    assert!(t.text().contains("Camille reprend") && !t.has(".ks-avis") && !s(&mut t).held, "{}", t.text());
    menu(&mut t);
    assert!(t.has(".ks-barre"));
    assert_eq!(send(&mut t, Command::Leave { give_back: true }), [Action::GiveBack]);
}

#[test]
fn un_invite_a_ses_commandes_et_ses_ecrans() {
    let mut t = playing();
    s(&mut t).guest = Some(GuestUi { watch: Some(WatchUi { host: "a".into(), screens: vec![(7, "Écran 1 — 3840 × 2160".into()), (9, "Écran 2 — 1920 × 1080".into())], menu: true, display: 7 }), ..guest(ShareRole::Spectator) });
    t.run(50.0);
    let c = &board(&t).session;
    assert!(c.watching() && c.computer.displays == [(3840, 2160), (1920, 1080)] && c.name == "Atelier");
    panel(&mut t, Pan::Image);
    assert!(t.choose("[data-v=\"ecran:2\"]").contains(&Action::WatchScreen(9)));
    assert_eq!(send(&mut t, Command::Quality(4)), [Action::ShareQuality(ShareQuality::P720_30), Action::Save]);
    let before = settings(&t).clone();
    for c in [Command::Profile(1), Command::Format(None), Command::Bitrate(90), Command::Rate(1), Command::ShareCode, Command::Keys("win"), Command::RemoteMouse(true), Command::PadMouse(true)] {
        assert!(send(&mut t, c.clone()).is_empty(), "{c:?}");
    }
    t.run(400.0);
    assert!(*settings(&t) == before, "rien de l'ordinateur d'un autre ne change ici");
    // Un joueur a ses manettes, pas les touches.
    s(&mut t).guest = Some(guest(ShareRole::Player));
    t.run(50.0);
    panel(&mut t, Pan::Controls);
    assert!(!t.has("[data-a=touche]") && !t.has("[data-v=teleSouris]") && !t.has("[data-v=manSouris]") && t.has("[data-v=vib]"));
}

#[test]
fn une_coupure_se_dit_puis_se_rattrape() {
    let mut t = playing();
    s(&mut t).phase = Phase::Reconnecting { attempt: 1, max: 5 };
    t.run(50.0);
    assert!(!t.has(".ks-modal") && t.c.live.waits(), "une coupure brève ne demande rien");
    std::thread::sleep(CUT);
    t.run(400.0);
    assert!(t.has(".ks-modal") && s(&mut t).held);
    t.run(600.0);
    assert!(t.choose("[data-a=reessayer]").contains(&Action::Disconnect));
    // La session d'avant se ferme, puis la même connexion repart.
    (s(&mut t).phase, s(&mut t).quit) = (Phase::Ending, true);
    assert!(t.run(100.0).is_empty());
    t.app.session = None;
    t.app.go(Screen::Home);
    let acts = t.run(200.0);
    assert!(acts.iter().any(|a| matches!(a, Action::Connect { host, .. } if host == "a")), "{acts:?}");
    let mut t = playing();
    s(&mut t).phase = Phase::Reconnecting { attempt: 1, max: 5 };
    t.run(50.0);
    std::thread::sleep(CUT);
    t.run(400.0);
    s(&mut t).phase = Phase::Streaming;
    t.run(400.0);
    assert!(!s(&mut t).held && t.text().contains("C’est reparti"), "{}", t.text());
}

#[test]
fn les_avis_de_l_app_se_disent_une_fois() {
    let mut t = playing();
    s(&mut t).notice = Some(("Écran virtuel : 2560 × 1440".into(), Instant::now()));
    t.run(200.0);
    assert!(t.text().contains("Écran virtuel : 2560 × 1440") && !s(&mut t).held);
    t.run(6000.0);
    assert!(!t.c.ui.shown());
    // Un autre réseau que celui du test Auto : le test attend la fin de la session.
    s(&mut t).auto_banner = Some(Instant::now());
    t.run(300.0);
    t.choose("[data-a=app]");
    assert_eq!(t.app.auto_after.as_deref(), Some("a"));
    t.run(6000.0);
    // À l'arrivée : comment ouvrir le menu, une seconde après l'image, si le rappel est allumé.
    t.app.first_image();
    t.run(1500.0);
    assert!(t.has(".ks-avis"), "{}", t.text());
    let mut t = playing();
    t.app.store.app.shortcuts_reminder = false;
    t.app.first_image();
    t.run(1500.0);
    assert!(!t.has(".ks-avis"));
}

#[test]
fn une_session_inactive_previent_et_se_garde() {
    let mut t = playing();
    let quiet = |id| IdleUi { id, title: "Vous êtes toujours là ?".into(), text: "Rien n'a bougé depuis 28 minutes.".into(), stay: "Rester".into(), left: "Il reste {time}".into(), ends_in: Some(118), of: 118, at: Instant::now(), warned: false };
    s(&mut t).idle = Some(quiet(4));
    let acts = t.run(400.0);
    assert_eq!(acts.iter().filter(|a| **a == Action::IdleWarned(4)).count(), 1, "{acts:?}");
    assert!(t.text().contains("28 minutes") && t.text().contains("Il reste 1:5"), "{}", t.text());
    assert!(key(&mut t, Key::Enter).contains(&Action::Stay));
    t.run(600.0);
    assert!(!t.c.ui.shown() && !s(&mut t).held);
    // Sa fin n'est pas une panne.
    let text = "Session fermée après 30 minutes sans activité.";
    s(&mut t).idle_end = Some(IdleEndUi { text: text.into(), come_back: Some("Revenir".into()) });
    s(&mut t).phase = Phase::Ended { error: Some(text.into()) };
    t.run(600.0);
    assert!(t.text().contains("Session fermée après 30 minutes") && !t.has("[data-a=journal]"), "{}", t.text());
    assert!(t.choose("[data-a=relier]").iter().any(|a| matches!(a, Action::Connect { .. })));
}

/// Finie d'ailleurs : la page le dit et propose de revenir ; un ordinateur prêté ramène l'accueil.
#[test]
fn finie_par_un_autre_appareil() {
    let mut t = playing();
    s(&mut t).quit = true;
    assert_eq!(t.app.ended_elsewhere(), None, "quittée d'ici");
    s(&mut t).quit = false;
    let why = t.app.ended_elsewhere().unwrap();
    s(&mut t).phase = Phase::Ended { error: Some(why) };
    t.run(900.0);
    assert!(t.text().contains("Un autre appareil a pris la main") && t.text().contains("Reprendre la main"), "{}", t.text());
    assert_eq!(t.app.fast_poll(), ["a"], "prêté, peut-être : la Station le dira");
    t.app.polled("a", crate::app::Polled { online: true, lend_view: Some(LendHostView { state: crate::app::LendHostState::Lent, ..Default::default() }), ..Default::default() });
    assert!(t.app.session.is_none() && t.app.screen == Screen::Home, "l'accueil le dit");
    // Le premier signe de la fin ne referme rien : la raison arrive après. Après « Annuler », seule la fin compte.
    let mut t = playing();
    assert!(s(&mut t).deaf_to(true, false) && !s(&mut t).deaf_to(false, true) && !s(&mut t).deaf_to(false, false));
    s(&mut t).quit = true;
    assert!(s(&mut t).deaf_to(false, false) && !s(&mut t).deaf_to(true, false));
    // Un ordinateur qui se prête : la page attend la réponse de la Station, et n'arrive qu'après.
    let mut t = playing();
    t.app.live.get_mut("a").unwrap().lend = Some(crate::app::LendAvail::Available);
    let why = t.app.ended_elsewhere().unwrap();
    s(&mut t).phase = Phase::Ended { error: Some(why) };
    t.run(900.0);
    // Un A parti dans le jeu, puis un autre : rien ne repart, et l'accueil n'est pas là.
    assert!(t.key(Key::Enter).is_empty() && t.key(Key::Escape).is_empty());
    assert!(!t.has("[data-a=relier]") && t.c.ui.mode == Mode::Session, "{}", t.text());
    t.app.polled("a", crate::app::Polled { online: true, ..Default::default() });
    assert!(s(&mut t).lend_wait.is_some(), "ce sondage était parti avant la fin");
    s(&mut t).elsewhere = Some(std::time::Instant::now() - std::time::Duration::from_secs(1));
    t.app.polled("a", crate::app::Polled { online: true, ..Default::default() });
    t.run(50.0);
    assert!(t.has("[data-a=relier]") && t.key(Key::Enter).is_empty(), "trop tôt : {}", t.text());
    t.run(900.0);
    // Reprendre la main refait la même connexion.
    let mut t = playing();
    let why = t.app.ended_elsewhere().unwrap();
    s(&mut t).phase = Phase::Ended { error: Some(why) };
    t.run(900.0);
    assert!(t.choose("[data-a=relier]").iter().any(|a| matches!(a, Action::Connect { host, .. } if host == "a")));
}

#[test]
fn ce_que_dit_la_barre_vient_de_l_app() {
    let mut t = playing();
    t.app.pads.push(PadInfo { name: "DualSense".into(), ..Default::default() });
    t.app.live.get_mut("a").unwrap().pads_unavailable = true;
    let one = |ms| crate::app::Stats { latency_ms: Some(ms), fps: 119.6, mbps: 61.2, codec: "HEVC".into(), mode: "2560 × 1440".into(), path: [Some(1.0); 6], aim: Some((50, 90, true)), rtt_ms: Some(2.5), ..Default::default() };
    let st = one(8.0).after(None, (1, 20, 1));
    s(&mut t).stats = Some(one(8.4).after(Some(&st), (2, 20, 0)));
    t.c.live.slowing = kybernow_ui::appli::session::Slowing::WEAK;
    t.run(50.0);
    let c = &board(&t).session;
    assert_eq!((c.image.codec, c.image.size, c.image.fps, c.image.now, c.image.aim, c.image.bitrate, c.link), (Codec::Hevc, (2560, 1440), 120, 61, 50, 90, Link::Weak));
    assert_eq!((c.stats.lost_frames, c.stats.lost_packets, c.stats.keyframes, c.stats.latency.clone(), c.controls.pads.len(), c.controls.pads_refused), (3, 40, 1, vec![8.0, 8.4], 1, true));
    assert!(t.text().contains("Le réseau ralentit"), "{}", t.text());
}

/// Hors de chez soi, « Connexion directe » se garde et vaut tout de suite ; un invité n'en voit rien.
#[test]
fn la_connexion_directe_en_session() {
    let mut t = playing();
    s(&mut t).route = Some(crate::app::RouteUi { kind: crate::app::PathKind::DirectAway, ..Default::default() });
    s(&mut t).direct = Some(("En direct.".into(), true));
    menu(&mut t);
    assert!(board(&t).session.away && !board(&t).session.relay && board(&t).session.direct_said.is_some());
    assert!(matches!(&send(&mut t, Command::Direct(true))[..], [Action::Direct(h, true), Action::Save] if h == "a") && settings(&t).direct);
    s(&mut t).guest = Some(guest(ShareRole::Player));
    assert!(send(&mut t, Command::Direct(false)).is_empty() && settings(&t).direct);
    assert!(board(&t).session.direct_said.is_none());
}
